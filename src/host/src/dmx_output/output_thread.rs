//! One thread per output that carries a universe. It owns the device alone, so a device that hangs
//! holds up nothing else. It sends the newest rendered frame and runs with real-time priority.

use super::UsbDevices;
use super::discovery::DeviceLocation;
use super::dmx_driver::{self, DmxDriver, DmxDriverOpenError, DmxFailure, DmxSendError, NextSend};
use super::frame_feed::DmxFrameReader;
use super::usb_serial_ports::PortOpenError;
use crate::host_log::{Area, ChangedLine};
use crate::real_time_priority::{RealTimePriority, ThreadPriority};
use lumeton_engine::dmx::DmxUniverse;
use lumeton_engine::prefs::{DmxOutput, UsbConverterModel};
use std::io;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle, Thread};
use std::time::{Duration, Instant};

/// The wait before the next try at a device that could not be used.
pub(super) const RETRY_INTERVAL: Duration = Duration::from_secs(1);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OutputThreadStatus {
    /// The thread keeps looking for the device.
    NotConnected,
    Sending {
        frames_per_second: u8,
    },
    /// The thread keeps trying.
    Error {
        reason: String,
    },
    /// The user has no access until they allow it. The thread keeps trying.
    UsbAccessDenied,
}

/// What the thread opens.
pub(super) struct Device {
    pub output: DmxOutput,
    /// Only a `UsbConverter` has one.
    pub converter_model: Option<UsbConverterModel>,
    /// For host.log.
    pub label: String,
}

enum Order {
    /// The user corrected what the interface is.
    UseDevice(Device),
    /// `None` when the last look did not find the device.
    UseLocation(Option<DeviceLocation>),
    /// Another universe, or a new buffer.
    ReadFrames(DmxFrameReader),
    Stop,
}

pub(super) struct OutputThread {
    orders: Sender<Order>,
    thread: JoinHandle<()>,
}

impl OutputThread {
    /// `report` gets every change of the status once. Fails only when the system gives no thread.
    pub(super) fn spawn(
        device: Device,
        location: Option<DeviceLocation>,
        devices: UsbDevices,
        frames: DmxFrameReader,
        real_time_priority: Arc<RealTimePriority>,
        report: impl Fn(OutputThreadStatus) + Send + 'static,
    ) -> io::Result<Self> {
        let (orders, received) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("dmx output".into())
            .spawn(move || {
                let mut priority = real_time_priority.promote_current_thread();
                OutputLoop {
                    device,
                    location,
                    devices,
                    frames,
                    orders: received,
                    report,
                    reported: None,
                    send_failure: ChangedLine::default(),
                }
                .run(&mut priority);
            })?;
        Ok(Self { orders, thread })
    }

    /// The frame thread unparks it after each frame.
    pub(super) fn thread(&self) -> &Thread {
        self.thread.thread()
    }

    pub(super) fn use_location(&self, location: Option<DeviceLocation>) {
        self.order(Order::UseLocation(location));
    }

    /// The port closes and opens again.
    pub(super) fn use_device(&self, device: Device) {
        self.order(Order::UseDevice(device));
    }

    /// The port stays open.
    pub(super) fn read_frames(&self, frames: DmxFrameReader) {
        self.order(Order::ReadFrames(frames));
    }

    /// Asks the thread to end the output and close the port. Join the handle to wait for it.
    pub(super) fn stop(self) -> JoinHandle<()> {
        self.order(Order::Stop);
        self.thread
    }

    fn order(&self, order: Order) {
        // Fails only when the thread is gone.
        let _ = self.orders.send(order);
        self.thread.thread().unpark();
    }
}

struct OpenDevice {
    driver: Box<dyn DmxDriver>,
    location: DeviceLocation,
}

impl OpenDevice {
    /// Whether the port stays open. It closes only if a look found the device elsewhere and the
    /// driver cannot follow.
    ///
    /// A look that misses the device proves nothing: the list of the system can come short, and an
    /// unplugged device fails the next write. An Art-Net node may miss polls and still take frames.
    fn stays_open(&mut self, location: &DeviceLocation) -> bool {
        if self.location == *location {
            return true;
        }
        let followed = self.driver.follow(location);
        if followed {
            self.location = location.clone();
        }
        followed
    }
}

struct OutputLoop<Report> {
    device: Device,
    /// Where to open the device.
    location: Option<DeviceLocation>,
    devices: UsbDevices,
    frames: DmxFrameReader,
    orders: Receiver<Order>,
    report: Report,
    reported: Option<OutputThreadStatus>,
    /// For host.log, because a device that hangs fails on every try.
    send_failure: ChangedLine,
}

impl<Report: Fn(OutputThreadStatus)> OutputLoop<Report> {
    /// Every pass waits at least once, for a frame, an order, the next try or the time of the next
    /// frame, so the thread stays inside the real-time budget. An early wake-up lets one `park`
    /// pass.
    fn run(mut self, priority: &mut ThreadPriority) {
        let mut open: Option<OpenDevice> = None;
        let mut open_at = Instant::now();
        let mut universe = DmxUniverse::new();
        // Nothing goes out before the first computed frame.
        let mut holds_a_frame = false;
        let mut frame_sent = None;
        loop {
            priority.keep_to_budget();
            loop {
                match self.orders.try_recv() {
                    Ok(Order::UseLocation(location)) => {
                        if let (Some(device), Some(location)) = (&mut open, &location)
                            && !device.stays_open(location)
                        {
                            open = None;
                        }
                        if location != self.location {
                            self.location = location;
                            open_at = Instant::now();
                        }
                    }
                    Ok(Order::UseDevice(device)) => {
                        if let Some(open) = open.take() {
                            open.driver.close();
                        }
                        self.device = device;
                        open_at = Instant::now();
                    }
                    Ok(Order::ReadFrames(frames)) => self.frames = frames,
                    Ok(Order::Stop) | Err(TryRecvError::Disconnected) => {
                        if let Some(open) = open {
                            open.driver.close();
                        }
                        return;
                    }
                    Err(TryRecvError::Empty) => break,
                }
            }
            let opened = match &mut open {
                Some(open) => &mut open.driver,
                None => {
                    let Some(location) = &self.location else {
                        self.set_status(OutputThreadStatus::NotConnected);
                        thread::park();
                        continue;
                    };
                    let now = Instant::now();
                    if now < open_at {
                        thread::park_timeout(open_at - now);
                        continue;
                    }
                    let Device {
                        output,
                        converter_model,
                        ..
                    } = &self.device;
                    match dmx_driver::open(output, *converter_model, &self.devices, location) {
                        Ok(driver) => {
                            // The show went on meanwhile, so the current frame goes out at once.
                            frame_sent = None;
                            // Copied once per opening, never on a pass that sends.
                            let location = location.clone();
                            &mut open.insert(OpenDevice { driver, location }).driver
                        }
                        Err(error) => {
                            self.set_status(status_of(&error));
                            open_at = Instant::now() + RETRY_INTERVAL;
                            continue;
                        }
                    }
                }
            };
            let next_send = opened.next_send();
            let repeats_the_frame = matches!(next_send, NextSend::At(_));
            if let NextSend::At(time) | NextSend::WithEachNewFrameFrom(time) = next_send {
                // Not `park`, because the frame thread's wake-ups would cut it short, and on
                // Windows only `sleep` uses the high-resolution timer. An order waits one frame at
                // most.
                thread::sleep(time.saturating_duration_since(Instant::now()));
            }
            // After the wait, to send the newest frame.
            let frame = self.frames.newest(&mut universe);
            holds_a_frame |= frame > 0;
            if !holds_a_frame {
                // No computed frame yet. The fixtures get no frame of zeros meanwhile.
                thread::park();
                continue;
            }
            if repeats_the_frame || frame_sent != Some(frame) {
                if let Err(error) = opened.send(&universe) {
                    // Unplugged or hanging: close the port and open it anew.
                    self.send_failure.write(
                        Area::Dmx,
                        format_args!("{}: a frame could not be sent: {error}", self.device.label),
                    );
                    open = None;
                    self.set_status(status_after_failed_send(&error, frame_sent.is_some()));
                    open_at = Instant::now() + RETRY_INTERVAL;
                    continue;
                }
                frame_sent = Some(frame);
                self.send_failure.clear();
            }
            // One of several devices fails while the others take frames.
            let status = match opened.failing_device() {
                Some(DmxFailure::Send(error)) => {
                    status_after_failed_send(error, frame_sent.is_some())
                }
                Some(DmxFailure::Open(error)) => status_of(error),
                None => OutputThreadStatus::Sending {
                    frames_per_second: opened.frames_per_second(),
                },
            };
            self.set_status(status);
            if !repeats_the_frame {
                // Until the next frame or order.
                thread::park();
            }
        }
    }

    fn set_status(&mut self, status: OutputThreadStatus) {
        if self.reported.as_ref() != Some(&status) {
            (self.report)(status.clone());
            self.reported = Some(status);
        }
    }
}

fn status_of(error: &DmxDriverOpenError) -> OutputThreadStatus {
    match error {
        DmxDriverOpenError::Port(PortOpenError::NotFound { .. })
        | DmxDriverOpenError::NothingPluggedIn => OutputThreadStatus::NotConnected,
        DmxDriverOpenError::Port(PortOpenError::PermissionDenied) => {
            OutputThreadStatus::UsbAccessDenied
        }
        DmxDriverOpenError::Port(error) => OutputThreadStatus::Error {
            reason: error.to_string(),
        },
        DmxDriverOpenError::WrongDevice { reason } => OutputThreadStatus::Error {
            reason: reason.clone(),
        },
        DmxDriverOpenError::Dmx1Usb(error) => status_of_dmx1usb(error),
    }
}

/// A device that took frames before is most likely unplugged, whatever error the system gives. One
/// that fails its first frame is there, so its error is shown.
fn status_after_failed_send(error: &DmxSendError, sent_since_open: bool) -> OutputThreadStatus {
    match error {
        DmxSendError::Port(_) if sent_since_open => OutputThreadStatus::NotConnected,
        DmxSendError::Port(error) => OutputThreadStatus::Error {
            reason: format!("A frame could not be sent: {error}"),
        },
        DmxSendError::Dmx1Usb(error) => status_of_dmx1usb(error),
    }
}

/// A DMX-1USB that hangs stays plugged in and needs a hand, so this is an error and not a missing
/// device.
fn status_of_dmx1usb(error: &img_dmx1usb::Error) -> OutputThreadStatus {
    match error {
        img_dmx1usb::Error::Disconnected => OutputThreadStatus::NotConnected,
        img_dmx1usb::Error::PermissionDenied => OutputThreadStatus::UsbAccessDenied,
        error => OutputThreadStatus::Error {
            reason: error.to_string(),
        },
    }
}
