//! The trait between the output thread and an opened DMX interface, one driver per kind.

use super::UsbDevices;
use super::art_net_port::ArtNetPort;
use super::discovery::DeviceLocation;
use super::enttec_dmx_usb_pro::{EnttecDmxUsbPro, EnttecDmxUsbProError};
use super::enttec_open_dmx_usb::EnttecOpenDmxUsb;
use super::eurolite_usb_dmx512_pro::{self, EuroliteUsbDmx512Pro};
use super::img_stageline_dmx1usb;
use super::usb_serial_ports::PortOpenError;
use lumeton_engine::dmx::DmxUniverse;
use lumeton_engine::prefs::{DmxOutput, UsbConverterModel};
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// When an interface takes its next frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NextSend {
    /// The interface repeats the last frame by itself, so it gets each new one once.
    WithEachNewFrame,
    /// The same, but not before this instant, to keep to the frame rate of DMX.
    WithEachNewFrameFrom(Instant),
    /// Lumeton makes the signal itself and repeats the newest frame.
    At(Instant),
}

/// The number of frames sent in the last second.
pub(super) struct FrameRateMeter {
    /// `None` before the first frame.
    window_start: Option<Instant>,
    frames: u32,
    frames_per_second: u8,
}

impl FrameRateMeter {
    const WINDOW: Duration = Duration::from_secs(1);

    /// Reports `expected` until the first second is full.
    pub(super) fn starting_at(expected: u8) -> Self {
        Self {
            window_start: None,
            frames: 0,
            frames_per_second: expected,
        }
    }

    pub(super) fn frames_per_second(&self) -> u8 {
        self.frames_per_second
    }

    pub(super) fn count_frame(&mut self, now: Instant) {
        let Some(window_start) = self.window_start else {
            self.window_start = Some(now);
            return;
        };
        self.frames += 1;
        let elapsed = now.saturating_duration_since(window_start);
        if elapsed >= Self::WINDOW {
            let micros = elapsed.as_micros();
            let rounded = (u128::from(self.frames) * 1_000_000 + micros / 2) / micros;
            self.frames_per_second = u8::try_from(rounded).unwrap_or(u8::MAX);
            self.window_start = Some(now);
            self.frames = 0;
        }
    }
}

pub(super) trait DmxDriver: Send {
    /// What the interface puts on the line.
    fn frames_per_second(&self) -> u8;

    fn next_send(&self) -> NextSend;

    fn send(&mut self, universe: &DmxUniverse) -> Result<(), DmxSendError>;

    /// Why one of several devices takes no frames while the others do. An output with one device
    /// fails `send` instead.
    fn failing_device(&self) -> Option<&DmxFailure> {
        None
    }

    /// The interface was found at another place. Returns whether the driver follows it there;
    /// otherwise the thread opens it anew.
    fn follow(&mut self, _location: &DeviceLocation) -> bool {
        false
    }

    /// Ends the signal and closes the port.
    fn close(self: Box<Self>);
}

#[derive(Debug, thiserror::Error)]
pub(super) enum DmxDriverOpenError {
    #[error(transparent)]
    Port(#[from] PortOpenError),
    /// The port opened, but another device answers.
    #[error("{reason}")]
    WrongDevice { reason: String },
    #[error(transparent)]
    Dmx1Usb(#[from] img_dmx1usb::Error),
    #[error("Nothing is plugged in.")]
    NothingPluggedIn,
}

#[derive(Debug, thiserror::Error)]
pub(super) enum DmxSendError {
    /// The device was unplugged or hangs, or the network is gone.
    #[error(transparent)]
    Port(#[from] io::Error),
    #[error(transparent)]
    Dmx1Usb(#[from] img_dmx1usb::Error),
}

/// Why a device takes no frames.
#[derive(Debug)]
pub(super) enum DmxFailure {
    Open(DmxDriverOpenError),
    Send(DmxSendError),
}

/// Opens the interface where the last look found it. `converter_model` says what a `UsbConverter`
/// is.
pub(super) fn open(
    output: &DmxOutput,
    converter_model: Option<UsbConverterModel>,
    devices: &UsbDevices,
    location: &DeviceLocation,
) -> Result<Box<dyn DmxDriver>, DmxDriverOpenError> {
    let ports = devices.serial_ports.as_ref();
    match (output, location) {
        (DmxOutput::EnttecDmxUsbPro { .. }, DeviceLocation::SerialPort(port_name)) => {
            opened_widget(EnttecDmxUsbPro::open(ports, port_name), port_name)
        }
        (DmxOutput::EnttecDmxis { .. }, DeviceLocation::SerialPort(port_name)) => {
            opened_widget(EnttecDmxUsbPro::open_dmxis(ports, port_name), port_name)
        }
        (DmxOutput::UsbConverter { .. }, DeviceLocation::SerialPort(port_name)) => {
            match converter_model {
                Some(UsbConverterModel::EnttecOpenDmxUsb) => {
                    Ok(Box::new(EnttecOpenDmxUsb::open(ports, port_name)?))
                }
                Some(UsbConverterModel::EuroliteUsbDmx512ProMk2) => {
                    Ok(Box::new(EuroliteUsbDmx512Pro::open(ports, port_name)?))
                }
                // The prefs give no universe to a converter without a model.
                None => Err(DmxDriverOpenError::WrongDevice {
                    reason: "Say which one it is in Settings, dmx.".into(),
                }),
            }
        }
        (DmxOutput::EuroliteUsbDmx512Pro {}, DeviceLocation::Several(port_names)) => Ok(Box::new(
            eurolite_usb_dmx512_pro::open_all(Arc::clone(&devices.serial_ports), port_names)?,
        )),
        (DmxOutput::ImgStagelineDmx1Usb {}, DeviceLocation::Several(sockets)) => Ok(Box::new(
            img_stageline_dmx1usb::open_all(Arc::clone(&devices.dmx1usb), sockets)?,
        )),
        (DmxOutput::ArtNetPort { .. }, DeviceLocation::ArtNetNode(location)) => {
            Ok(Box::new(ArtNetPort::open(location)))
        }
        // The discovery pairs kinds and locations, so this would be a bug.
        (output, location) => Err(DmxDriverOpenError::WrongDevice {
            reason: format!("{output} cannot be opened at {location}."),
        }),
    }
}

fn opened_widget(
    opened: Result<EnttecDmxUsbPro, EnttecDmxUsbProError>,
    port_name: &str,
) -> Result<Box<dyn DmxDriver>, DmxDriverOpenError> {
    match opened {
        Ok(widget) => Ok(Box::new(widget)),
        Err(EnttecDmxUsbProError::Open(error)) => Err(error.into()),
        Err(EnttecDmxUsbProError::NoAnswer) => Err(DmxDriverOpenError::WrongDevice {
            reason: "It does not answer as an Enttec DMX USB Pro or a DMXking.".into(),
        }),
        Err(EnttecDmxUsbProError::Io(error)) => Err(PortOpenError::Other {
            port_name: port_name.into(),
            reason: error.to_string(),
        }
        .into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rate_is_what_went_out_in_the_last_second() {
        let milliseconds = Duration::from_millis;
        let mut meter = FrameRateMeter::starting_at(40);
        let start = Instant::now();
        // Every 27 ms: the 38th frame after the first fills the second, so 37 per second.
        for frame in 0..=38 {
            assert_eq!(meter.frames_per_second(), 40);
            meter.count_frame(start + milliseconds(27) * frame);
        }
        assert_eq!(meter.frames_per_second(), 37);
        // Then every 25 ms.
        let start = start + milliseconds(27 * 38);
        for frame in 1..=40 {
            meter.count_frame(start + milliseconds(25) * frame);
        }
        assert_eq!(meter.frames_per_second(), 40);
    }
}
