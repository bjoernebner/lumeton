//! DMX output: everything that touches a device.
//!
//! ```text
//! frame thread --- newest frame (triple buffer), wake-up ---> one output thread per output
//! USB and Art-Net discovery threads --- what is there ---> engine thread (DmxOutputs) <--- status
//! ```

mod art_net_discovery;
mod art_net_packets;
mod art_net_port;
mod discovery;
mod dmx_driver;
mod enttec_dmx_usb_pro;
mod enttec_open_dmx_usb;
mod eurolite_usb_dmx512_pro;
mod frame_feed;
mod img_stageline_dmx1usb;
mod output_thread;
mod same_universe;
#[cfg(target_os = "linux")]
mod usb_access;
mod usb_serial_ports;
#[cfg(windows)]
mod windows_calls;
#[cfg(any(windows, test))]
mod winusb;

pub(crate) use discovery::DmxOutputScan;
pub(crate) use frame_feed::DmxFrameWriter;
#[cfg(windows)]
pub(crate) use winusb::{ASSIGN_WINUSB_ARGUMENT, assign_winusb};

use crate::host_log::{Area, host_log};
use crate::real_time_priority::RealTimePriority;
pub(crate) use art_net_discovery::ArtNetSearch;
use art_net_discovery::{ArtNetDiscovery, ArtNetPorts, SystemNetworkInterfaces};
use discovery::{Discovery, FoundDmxOutput};
use frame_feed::{DmxFrameFeed, dmx_frame_feed};
use img_stageline_dmx1usb::{Dmx1UsbInterfaces, SystemDmx1UsbInterfaces};
use lumeton_engine::dmx::{StageUniverses, UniverseNumber};
use lumeton_engine::prefs::{DmxOutput, DmxOutputAssignment, UsbConverter, UsbConverterModel};
use lumeton_engine::protocol::{ArtNetPortView, DmxOutputStatus, DmxOutputView};
use output_thread::{Device, OutputThread, OutputThreadStatus};
use std::collections::HashMap;
use std::sync::Arc;
use usb_serial_ports::{SystemUsbSerialPorts, UsbSerialPorts};

/// Serial ports (Enttec) and raw USB (the DMX-1USB). Tests put in simulated devices.
#[derive(Clone)]
struct UsbDevices {
    serial_ports: Arc<dyn UsbSerialPorts>,
    dmx1usb: Arc<dyn Dmx1UsbInterfaces>,
}

/// Events for the engine thread.
pub(crate) enum DmxOutputEvent {
    UsbScanned(DmxOutputScan),
    ArtNetScanned(DmxOutputScan),
    ThreadStatus {
        thread_number: u64,
        status: OutputThreadStatus,
    },
}

type Report = Arc<dyn Fn(DmxOutputEvent) + Send + Sync>;

/// Starts the search for USB devices. `report` carries the events to the engine thread. The first
/// look happens here, before any client connects, so the UI can tell what was plugged in at the
/// start from what appears later.
pub(crate) fn start(
    real_time_priority: Arc<RealTimePriority>,
    report: impl Fn(DmxOutputEvent) + Send + Sync + 'static,
) -> (DmxFrameWriter, DmxOutputs, ArtNetSearch) {
    let devices = UsbDevices {
        serial_ports: Arc::new(SystemUsbSerialPorts),
        dmx1usb: Arc::new(SystemDmx1UsbInterfaces),
    };
    let report: Report = Arc::new(report);
    let mut discovery = Discovery::default();
    let first_scan = discovery.look_at(&devices).unwrap_or_default();
    let (writer, outputs) = DmxOutputs::new(
        devices.clone(),
        Arc::clone(&report),
        real_time_priority,
        first_scan,
    );
    let usb_report = Arc::clone(&report);
    discovery::spawn(devices, discovery, move |scan| {
        usb_report(DmxOutputEvent::UsbScanned(scan));
    });
    let art_net = ArtNetDiscovery::new(Arc::new(SystemNetworkInterfaces), ArtNetPorts::ART_NET);
    let art_net = ArtNetSearch::new(art_net, move |scan| {
        report(DmxOutputEvent::ArtNetScanned(scan));
    });
    (writer, outputs, art_net)
}

/// Lets the user use USB DMX interfaces, after the prompt of the system: through a udev rule on
/// Linux, on Windows by assigning the DMX-1USB its driver. Does not wait; `failed` gets the reason
/// if it does not work.
#[cfg(any(target_os = "linux", windows))]
pub(crate) fn allow_usb_access(failed: impl FnOnce(String) + Send + 'static) {
    #[cfg(target_os = "linux")]
    use usb_access::allow;
    #[cfg(windows)]
    use winusb::allow;
    // If the thread does not start, only host.log hears of it.
    let cannot = "USB access cannot be asked for";
    crate::host_log::spawn_or_log(Area::Dmx, "usb access", cannot, move || {
        if let Err(error) = allow() {
            failed(error.to_string());
        }
    });
}

/// macOS lets every program use these devices.
#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) fn allow_usb_access(failed: impl FnOnce(String) + Send + 'static) {
    failed("USB DMX interfaces need no permission on this system.".to_string());
}

/// The outputs of this computer: which are plugged in, which carry a universe, and one thread for
/// each of those.
pub(crate) struct DmxOutputs {
    devices: UsbDevices,
    report: Report,
    real_time_priority: Arc<RealTimePriority>,
    frames: DmxFrameFeed,
    usb_scan: DmxOutputScan,
    art_net_scan: DmxOutputScan,
    /// The last report of each Art-Net port, so a node that goes away keeps its name in the list.
    art_net_heard: HashMap<DmxOutput, ArtNetPortView>,
    /// The product text of each DMXking found so far, so it keeps its name, too.
    dmxking_products: HashMap<DmxOutput, String>,
    unusable: Vec<String>,
    assignments: Vec<DmxOutputAssignment>,
    converters: Vec<UsbConverter>,
    /// In the order they came, so none moves.
    listed: Vec<DmxOutput>,
    running: Vec<RunningOutput>,
    threads_started: u64,
    views: Vec<DmxOutputView>,
}

struct RunningOutput {
    output: DmxOutput,
    universe: UniverseNumber,
    converter_model: Option<UsbConverterModel>,
    /// Tells the reports of this thread from those of an earlier one for the same output.
    thread_number: u64,
    thread: OutputThread,
    status: OutputThreadStatus,
}

impl DmxOutputs {
    fn new(
        devices: UsbDevices,
        report: Report,
        real_time_priority: Arc<RealTimePriority>,
        first_scan: DmxOutputScan,
    ) -> (DmxFrameWriter, Self) {
        let (writer, frames) = dmx_frame_feed();
        let mut outputs = Self {
            devices,
            report,
            real_time_priority,
            frames,
            usb_scan: first_scan,
            art_net_scan: DmxOutputScan::default(),
            art_net_heard: HashMap::new(),
            dmxking_products: HashMap::new(),
            unusable: Vec::new(),
            assignments: Vec::new(),
            converters: Vec::new(),
            listed: Vec::new(),
            running: Vec::new(),
            threads_started: 0,
            views: Vec::new(),
        };
        outputs.list();
        (writer, outputs)
    }

    /// The list in the live message.
    pub(crate) fn views(&self) -> &[DmxOutputView] {
        &self.views
    }

    /// One sentence for each interface that is not in the list.
    pub(crate) fn unusable_devices(&self) -> &[String] {
        &self.unusable
    }

    /// Runs exactly the outputs with a universe that the stage has. The others close their port,
    /// but their assignment stays. `converters` says what each `UsbConverter` is.
    pub(crate) fn follow(
        &mut self,
        assignments: &[DmxOutputAssignment],
        converters: &[UsbConverter],
        stage_universes: &StageUniverses,
    ) {
        let new_buffer = self.frames.universes() != stage_universes;
        if self.assignments == assignments && self.converters == converters && !new_buffer {
            return;
        }
        if new_buffer {
            self.frames.set_universes(stage_universes.clone());
        }
        self.assignments = assignments.to_vec();
        self.converters = converters.to_vec();
        let mut stopped = Vec::new();
        for mut running in std::mem::take(&mut self.running) {
            match self.universe_to_send(&running.output) {
                Some(universe) => {
                    if new_buffer || universe != running.universe {
                        running.universe = universe;
                        running.thread.read_frames(self.frames.reader(universe));
                    }
                    let converter_model = self.converter_model(&running.output);
                    if converter_model != running.converter_model {
                        running.converter_model = converter_model;
                        running.thread.use_device(self.device(&running.output));
                    }
                    self.running.push(running);
                }
                None => stopped.push(running),
            }
        }
        for running in stopped {
            // Not joined, so the engine thread does not wait for the port to close.
            drop(running.thread.stop());
        }
        for assignment in assignments {
            let output = &assignment.output;
            if self.on_this_stage(assignment) && !self.running.iter().any(|r| r.output == *output) {
                self.run(output.clone(), assignment.universe);
            }
        }
        self.wake_running_threads();
        self.list();
    }

    fn on_this_stage(&self, assignment: &DmxOutputAssignment) -> bool {
        self.frames.universes().holds(assignment.universe)
    }

    /// `None` if the output has no universe or the stage lacks it.
    fn universe_to_send(&self, output: &DmxOutput) -> Option<UniverseNumber> {
        self.assignments
            .iter()
            .find(|assignment| assignment.output == *output && self.on_this_stage(assignment))
            .map(|assignment| assignment.universe)
    }

    /// `None` for any output but a `UsbConverter` whose model the user chose.
    fn converter_model(&self, output: &DmxOutput) -> Option<UsbConverterModel> {
        let DmxOutput::UsbConverter { serial_number } = output else {
            return None;
        };
        let mut converters = self.converters.iter();
        converters
            .find(|converter| converter.serial_number == *serial_number)
            .map(|converter| converter.model)
    }

    /// `None` for Art-Net. An interface with the text `DMX USB PRO` may be an Enttec or a DMXking, and
    /// Windows does not tell the maker.
    fn usb_name(&self, output: &DmxOutput) -> Option<String> {
        if let Some(model) = self.converter_model(output) {
            return Some(model.to_string());
        }
        match self.dmxking_products.get(output) {
            Some(product) if product.to_uppercase().contains("DMXKING") => Some(product.clone()),
            Some(product) => Some(format!("DMXking {product}")),
            None => output.usb_name().map(str::to_string),
        }
    }

    fn device(&self, output: &DmxOutput) -> Device {
        let label = match (self.usb_name(output), output.serial_number()) {
            (Some(name), Some(serial_number)) => format!("{name} {serial_number}"),
            _ => output.to_string(),
        };
        Device {
            output: output.clone(),
            converter_model: self.converter_model(output),
            label,
        }
    }

    pub(crate) fn handle(&mut self, event: DmxOutputEvent) {
        match event {
            DmxOutputEvent::UsbScanned(scan) => {
                self.usb_scan = scan;
                self.tell_running_threads_their_location();
            }
            DmxOutputEvent::ArtNetScanned(scan) => {
                for found in &scan.found {
                    if let Some(view) = &found.art_net {
                        self.art_net_heard
                            .insert(found.output.clone(), view.clone());
                    }
                }
                self.art_net_scan = scan;
                self.tell_running_threads_their_location();
            }
            DmxOutputEvent::ThreadStatus {
                thread_number,
                status,
            } => {
                let reporting = self
                    .running
                    .iter_mut()
                    .find(|running| running.thread_number == thread_number);
                // A stopped thread may still report.
                let Some(running) = reporting else { return };
                running.status = status;
            }
        }
        self.list();
    }

    fn tell_running_threads_their_location(&self) {
        for running in &self.running {
            let location = self.found(&running.output).map(|f| f.location.clone());
            running.thread.use_location(location);
        }
    }

    /// Ends every output and waits until its port is closed, so no widget repeats the last frame
    /// after Lumeton has quit.
    pub(crate) fn close(self) {
        let stopping: Vec<_> = self
            .running
            .into_iter()
            .map(|running| running.thread.stop())
            .collect();
        for thread in stopping {
            // A thread that panicked has ended the host already.
            let _ = thread.join();
        }
    }

    fn run(&mut self, output: DmxOutput, universe: UniverseNumber) {
        self.threads_started += 1;
        let thread_number = self.threads_started;
        let report = Arc::clone(&self.report);
        let started = OutputThread::spawn(
            self.device(&output),
            self.found(&output).map(|found| found.location.clone()),
            self.devices.clone(),
            self.frames.reader(universe),
            Arc::clone(&self.real_time_priority),
            move |status| {
                report(DmxOutputEvent::ThreadStatus {
                    thread_number,
                    status,
                });
            },
        );
        let thread = match started {
            Ok(thread) => thread,
            Err(error) => {
                host_log(
                    Area::Dmx,
                    format_args!("An output got no thread to send on: {error}"),
                );
                return;
            }
        };
        self.running.push(RunningOutput {
            converter_model: self.converter_model(&output),
            output,
            universe,
            thread_number,
            thread,
            // The thread reports within milliseconds.
            status: OutputThreadStatus::NotConnected,
        });
    }

    fn wake_running_threads(&self) {
        let threads = self.running.iter().map(|r| r.thread.thread().clone());
        self.frames.wake(threads.collect());
    }

    /// Every output that is plugged in or carries a universe has a row.
    fn list(&mut self) {
        let mut listed = std::mem::take(&mut self.listed);
        let assigned = self.assignments.iter().map(|assignment| &assignment.output);
        let found = self.scans().flat_map(|scan| &scan.found);
        for output in assigned.chain(found.map(|found| &found.output)) {
            if !listed.contains(output) {
                listed.push(output.clone());
            }
        }
        listed.retain(|output| {
            self.found(output).is_some() || self.assignments.iter().any(|a| a.output == *output)
        });
        self.listed = listed;
        for found in &self.usb_scan.found {
            if let Some(product) = &found.dmxking_product {
                self.dmxking_products
                    .insert(found.output.clone(), product.clone());
            }
        }
        self.unusable = self
            .scans()
            .flat_map(|scan| scan.unusable.clone())
            .collect();
        let views = self.listed.iter().map(|output| self.view(output)).collect();
        self.views = views;
    }

    fn scans(&self) -> impl Iterator<Item = &DmxOutputScan> {
        [&self.usb_scan, &self.art_net_scan].into_iter()
    }

    fn found(&self, output: &DmxOutput) -> Option<&FoundDmxOutput> {
        let found = self.scans().flat_map(|scan| &scan.found);
        found.into_iter().find(|found| found.output == *output)
    }

    fn view(&self, output: &DmxOutput) -> DmxOutputView {
        let assignment = self.assignments.iter().find(|a| a.output == *output);
        let found = self.found(output);
        let running = self.running.iter().find(|r| r.output == *output);
        let status = match (assignment, running) {
            (None, _) => DmxOutputStatus::Off,
            (Some(assignment), _) if !self.on_this_stage(assignment) => {
                DmxOutputStatus::NotOnThisStage
            }
            // A node takes frames without answering, so only the polls show that it may be gone.
            // The frames go out to its last address all the same.
            (Some(_), Some(_))
                if found.is_none() && matches!(output, DmxOutput::ArtNetPort { .. }) =>
            {
                DmxOutputStatus::NotConnected
            }
            // The thread knows better than the last look, which may have missed the device.
            (Some(_), Some(running)) => match &running.status {
                OutputThreadStatus::NotConnected => DmxOutputStatus::NotConnected,
                OutputThreadStatus::Sending { frames_per_second } => DmxOutputStatus::Sending {
                    frames_per_second: f64::from(*frames_per_second),
                },
                OutputThreadStatus::Error { reason } => DmxOutputStatus::Error {
                    reason: reason.clone(),
                },
                OutputThreadStatus::UsbAccessDenied => DmxOutputStatus::Error {
                    reason: usb_serial_ports::PortOpenError::PermissionDenied.to_string(),
                },
            },
            (Some(_), None) => DmxOutputStatus::NotConnected,
        };
        DmxOutputView {
            output: output.clone(),
            universe: assignment.map(|assignment| assignment.universe),
            status,
            usb_name: self.usb_name(output),
            converter_model: self.converter_model(output),
            usb_access_denied: found
                .and_then(|found| found.usb_access_denied)
                .unwrap_or_else(|| {
                    running.is_some_and(|r| r.status == OutputThreadStatus::UsbAccessDenied)
                }),
            art_net: found
                .and_then(|found| found.art_net.clone())
                .or_else(|| self.art_net_heard.get(output).cloned()),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::enttec_dmx_usb_pro::{
        GET_WIDGET_PARAMETERS_REQUEST, GET_WIDGET_SERIAL_NUMBER_REQUEST, SEND_DMX_PACKET_SIZE,
    };
    use super::img_stageline_dmx1usb::tests::TestDmx1Usb;
    use super::usb_serial_ports::tests::TestPorts;
    use super::usb_serial_ports::{PortOpenError, UsbSerialDevice};
    use super::*;
    use crate::real_time_priority::tests::refused_real_time_priority;
    use art_net_discovery::tests::{DMX_OUT, MAC, SimulatedNode, poll_and_scan};
    use lumeton_engine::dmx::{DmxAddress, DmxUniverses};
    use lumeton_engine::prefs::MacAddress;
    use std::sync::Mutex;
    use std::sync::mpsc::{self, Receiver};
    use std::thread;
    use std::time::{Duration, Instant};

    const PORT: &str = "/dev/ttyUSB0";
    const SERIAL_NUMBER: &str = "EN213456";

    /// A computer with simulated ports. The test plays the frame thread (`publish`) and the
    /// discovery thread (`look`).
    struct Rig {
        ports: TestPorts,
        dmx1usb: TestDmx1Usb,
        devices: UsbDevices,
        outputs: DmxOutputs,
        writer: DmxFrameWriter,
        events: Receiver<DmxOutputEvent>,
        discovery: Discovery,
        assignments: Vec<DmxOutputAssignment>,
        converters: Vec<UsbConverter>,
        stage_universes: StageUniverses,
    }

    impl Rig {
        fn new() -> Self {
            Self::started_with(TestPorts::default())
        }

        /// Starts with what `ports` has plugged in, including the first look.
        fn started_with(ports: TestPorts) -> Self {
            let (sender, events) = mpsc::channel();
            let sender = Mutex::new(sender);
            let report: Report = Arc::new(move |event| {
                let _ = sender.lock().unwrap().send(event);
            });
            let dmx1usb = TestDmx1Usb::default();
            let devices = UsbDevices {
                serial_ports: Arc::new(ports.clone()),
                dmx1usb: Arc::new(dmx1usb.clone()),
            };
            let mut discovery = Discovery::default();
            let first_scan = discovery.look_at(&devices).unwrap_or_default();
            let (writer, outputs) = DmxOutputs::new(
                devices.clone(),
                report,
                refused_real_time_priority(),
                first_scan,
            );
            let mut rig = Self {
                ports,
                dmx1usb,
                devices,
                outputs,
                writer,
                events,
                discovery,
                assignments: Vec::new(),
                converters: vec![UsbConverter {
                    serial_number: "A60303S5".into(),
                    model: UsbConverterModel::EnttecOpenDmxUsb,
                }],
                stage_universes: StageUniverses::first_only(),
            };
            // The app has computed a frame before an output starts, too.
            rig.publish(0);
            rig
        }

        fn look(&mut self) {
            if let Some(scan) = self.discovery.look_at(&self.devices) {
                self.outputs.handle(DmxOutputEvent::UsbScanned(scan));
            }
        }

        fn give_universe(&mut self, universe: Option<u16>) {
            self.give_universe_to(pro(), universe);
        }

        fn give_universe_to(&mut self, output: DmxOutput, universe: Option<u16>) {
            let assignments: Vec<DmxOutputAssignment> = universe
                .map(|universe| DmxOutputAssignment {
                    output: output.clone(),
                    universe: UniverseNumber::try_from(i32::from(universe)).unwrap(),
                })
                .into_iter()
                .collect();
            self.assignments = assignments;
            self.follow();
        }

        fn play_on_a_stage_with(&mut self, universes: &[i32]) {
            let numbers: Vec<_> = universes
                .iter()
                .map(|universe| UniverseNumber::try_from(*universe).unwrap())
                .collect();
            self.stage_universes = StageUniverses::try_from(numbers).unwrap();
            self.follow();
        }

        fn follow(&mut self) {
            self.outputs
                .follow(&self.assignments, &self.converters, &self.stage_universes);
        }

        /// Universe 1 gets `first_channel` on its first channel, universe 2 10 more, and so on.
        fn publish(&mut self, first_channel: u8) {
            let mut universes = DmxUniverses::new(&self.stage_universes);
            for number in self.stage_universes.iter() {
                let universe = universes.universe_mut(number).unwrap();
                let byte = 10 * (number.value() as u8 - 1) + first_channel;
                universe.write_u8(DmxAddress::FIRST, byte);
            }
            self.writer.publish(&universes);
        }

        /// Handles reports until the one row shows `status`.
        fn wait_for(&mut self, status: &DmxOutputStatus) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while self.status() != *status {
                let left = deadline.saturating_duration_since(Instant::now());
                let event = self.events.recv_timeout(left).unwrap_or_else(|_| {
                    panic!("still {:?}, never {status:?}", self.status());
                });
                self.outputs.handle(event);
            }
        }

        /// Publishes a frame every 20 ms until the one row shows `status`.
        fn publish_until(&mut self, first_channel: u8, status: &DmxOutputStatus) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while self.status() != *status {
                assert!(
                    Instant::now() < deadline,
                    "still {:?}, never {status:?}",
                    self.status()
                );
                self.publish(first_channel);
                if let Ok(event) = self.events.recv_timeout(Duration::from_millis(20)) {
                    self.outputs.handle(event);
                }
            }
        }

        fn status(&self) -> DmxOutputStatus {
            self.outputs.views()[0].status.clone()
        }

        fn take_reports(&mut self) {
            while let Ok(event) = self.events.try_recv() {
                self.outputs.handle(event);
            }
        }

        /// A Pro on `PORT` that has taken its first frame.
        fn with_sending_pro() -> Self {
            let mut rig = Self::new();
            rig.ports.plug(PORT, SERIAL_NUMBER);
            rig.look();
            rig.give_universe(Some(1));
            rig.wait_for(&SENDING);
            rig.wait_for_written(GET_WIDGET_PARAMETERS_REQUEST.len() + SEND_DMX_PACKET_SIZE);
            rig.ports.forget_written();
            rig
        }

        /// Waits for `count` opened ports and returns their names.
        fn wait_for_opened(&self, count: usize) -> Vec<String> {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let opened = self.ports.opened();
                if opened.len() >= count {
                    return opened.into_iter().map(|(port_name, _)| port_name).collect();
                }
                assert!(Instant::now() < deadline, "only {} ports", opened.len());
                thread::sleep(Duration::from_millis(2));
            }
        }

        /// Waits for `count` bytes and returns them.
        fn wait_for_written(&self, count: usize) -> Vec<u8> {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let written = self.ports.written();
                if written.len() >= count {
                    return written;
                }
                assert!(Instant::now() < deadline, "only {} bytes", written.len());
                thread::sleep(Duration::from_millis(2));
            }
        }

        /// `opening` counts the opened interfaces from 0.
        fn wait_for_dmx1usb_frame(&self, opening: usize, first_channel: u8) {
            let deadline = Instant::now() + Duration::from_secs(5);
            loop {
                let sent = self.dmx1usb.sent();
                let frames = sent.get(opening).map(|(_, frames)| frames.as_slice());
                if frames.is_some_and(|frames| frames.iter().any(|f| f[0] == first_channel)) {
                    return;
                }
                assert!(
                    Instant::now() < deadline,
                    "never {first_channel}: {frames:?}"
                );
                thread::sleep(Duration::from_millis(2));
            }
        }
    }

    /// Nothing plugged in, for tests of the rest of the host.
    pub(crate) fn outputs_without_devices() -> DmxOutputs {
        DmxOutputs::new(
            UsbDevices {
                serial_ports: Arc::new(TestPorts::default()),
                dmx1usb: Arc::new(TestDmx1Usb::default()),
            },
            Arc::new(|_| {}),
            refused_real_time_priority(),
            DmxOutputScan::default(),
        )
        .1
    }

    fn pro() -> DmxOutput {
        DmxOutput::EnttecDmxUsbPro {
            serial_number: SERIAL_NUMBER.into(),
        }
    }

    fn open_dmx() -> DmxOutput {
        DmxOutput::UsbConverter {
            serial_number: "A60303S5".into(),
        }
    }

    const SENDING: DmxOutputStatus = DmxOutputStatus::Sending {
        frames_per_second: 40.0,
    };

    #[test]
    fn a_found_pro_is_off_until_it_gets_a_universe_and_then_sends_each_frame() {
        let mut rig = Rig::new();
        rig.look();
        assert!(rig.outputs.views().is_empty());
        rig.ports.plug(PORT, SERIAL_NUMBER);
        rig.look();
        assert_eq!(
            rig.outputs.views(),
            [DmxOutputView {
                output: pro(),
                universe: None,
                status: DmxOutputStatus::Off,
                usb_name: Some("Enttec DMX USB Pro or DMXking".into()),
                converter_model: None,
                usb_access_denied: false,
                art_net: None,
            }]
        );
        // Lumeton never opens a port nobody chose.
        thread::sleep(Duration::from_millis(20));
        assert!(rig.ports.written().is_empty());

        rig.publish(7);
        rig.give_universe(Some(1));
        rig.wait_for(&SENDING);
        assert_eq!(rig.outputs.views()[0].universe, Some(UniverseNumber::FIRST));
        // First the question whether it is a Pro, then the current frame.
        let request = GET_WIDGET_PARAMETERS_REQUEST.len();
        let written = rig.wait_for_written(request + SEND_DMX_PACKET_SIZE);
        assert_eq!(written[..request], GET_WIDGET_PARAMETERS_REQUEST);
        assert_eq!(
            written[request..request + 6],
            [0x7E, 0x06, 0x01, 0x02, 0x00, 7]
        );

        rig.ports.forget_written();
        rig.publish(8);
        let written = rig.wait_for_written(SEND_DMX_PACKET_SIZE);
        assert_eq!(written[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 8]);
        assert_eq!(written[SEND_DMX_PACKET_SIZE - 1], 0xE7);
        rig.outputs.close();
    }

    #[test]
    fn an_output_sends_nothing_before_the_first_computed_frame() {
        let mut rig = Rig::new();
        rig.ports.plug(PORT, SERIAL_NUMBER);
        rig.look();
        // Universe 7 has no computed frame yet.
        rig.play_on_a_stage_with(&[1, 7]);
        rig.give_universe(Some(7));
        let request = GET_WIDGET_PARAMETERS_REQUEST.len();
        rig.wait_for_written(request);
        thread::sleep(Duration::from_millis(50));
        assert_eq!(rig.ports.written(), GET_WIDGET_PARAMETERS_REQUEST);

        rig.publish(7);
        let written = rig.wait_for_written(request + SEND_DMX_PACKET_SIZE);
        // Universe 7 carries 60 more on its first channel.
        assert_eq!(written[request + 5], 67);
        rig.outputs.close();
    }

    /// The UI announces an output only if it is not in the first live frame, so one that was
    /// plugged in before the start must be there, even without access.
    #[test]
    #[cfg(target_os = "linux")]
    fn a_pro_plugged_in_before_the_start_is_listed_from_the_start() {
        let ports = TestPorts::default();
        ports.plug(PORT, SERIAL_NUMBER);
        ports.deny_access(true);
        let mut rig = Rig::started_with(ports);
        let listed = [DmxOutputView {
            output: pro(),
            universe: None,
            status: DmxOutputStatus::Off,
            usb_name: Some("Enttec DMX USB Pro or DMXking".into()),
            converter_model: None,
            usb_access_denied: true,
            art_net: None,
        }];
        assert_eq!(rig.outputs.views(), listed);
        // The first look counts, so there is nothing new to tell.
        rig.look();
        assert_eq!(rig.outputs.views(), listed);
    }

    #[test]
    fn an_unplugged_pro_stays_listed_as_not_connected_and_sends_at_once_when_plugged_in_again() {
        let mut rig = Rig::new();
        rig.ports.plug(PORT, SERIAL_NUMBER);
        rig.look();
        rig.give_universe(Some(1));
        rig.wait_for(&SENDING);

        rig.ports.unplug(PORT);
        // The write of the next frame fails before the discovery has looked.
        rig.publish(1);
        rig.wait_for(&DmxOutputStatus::NotConnected);
        rig.look();
        assert_eq!(rig.status(), DmxOutputStatus::NotConnected);
        assert_eq!(rig.outputs.views()[0].universe, Some(UniverseNumber::FIRST));

        // The show went on while it was away.
        rig.publish(99);
        rig.ports.forget_written();
        // Another socket: another port name, the same serial number.
        rig.ports.plug("/dev/ttyUSB1", SERIAL_NUMBER);
        rig.look();
        rig.wait_for(&SENDING);
        let request = GET_WIDGET_PARAMETERS_REQUEST.len();
        let written = rig.wait_for_written(request + SEND_DMX_PACKET_SIZE);
        assert_eq!(written[request + 5], 99);
        rig.outputs.close();
    }

    /// The system's list can come short, for example because of a USB hub on Windows. That must not
    /// cut the light.
    #[test]
    fn a_sending_output_goes_on_when_a_look_misses_its_device() {
        let mut rig = Rig::with_sending_pro();
        rig.ports.leave_out_of_list(PORT);
        rig.look();
        assert_eq!(rig.status(), SENDING);

        rig.publish(8);
        let written = rig.wait_for_written(SEND_DMX_PACKET_SIZE);
        assert_eq!(written[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 8]);
        rig.take_reports();
        assert_eq!(rig.status(), SENDING);
        // The port stayed open.
        assert_eq!(rig.ports.written().len(), SEND_DMX_PACKET_SIZE);
        assert_eq!(rig.ports.opened().len(), 1);
        rig.outputs.close();
    }

    #[test]
    fn an_output_a_look_missed_is_not_connected_once_a_write_fails() {
        let mut rig = Rig::with_sending_pro();
        rig.ports.leave_out_of_list(PORT);
        rig.look();
        assert_eq!(rig.status(), SENDING);

        // Now it is really gone, but the list looks the same as before.
        rig.ports.unplug(PORT);
        rig.look();
        rig.publish(8);
        rig.wait_for(&DmxOutputStatus::NotConnected);
        rig.outputs.close();
    }

    #[test]
    fn a_sending_output_a_look_finds_on_another_port_switches_to_that_port() {
        let mut rig = Rig::with_sending_pro();
        rig.publish(99);
        rig.wait_for_written(SEND_DMX_PACKET_SIZE);
        rig.ports.forget_written();
        // The first port still takes bytes, but the system names another one for the device.
        rig.ports.leave_out_of_list(PORT);
        rig.ports.plug("/dev/ttyUSB1", SERIAL_NUMBER);
        rig.look();
        assert_eq!(rig.wait_for_opened(2), [PORT, "/dev/ttyUSB1"]);
        // The new port is asked whether it is a Pro and gets the current frame.
        let request = GET_WIDGET_PARAMETERS_REQUEST.len();
        let written = rig.wait_for_written(request + SEND_DMX_PACKET_SIZE);
        assert_eq!(written[request + 5], 99);
        rig.take_reports();
        assert_eq!(rig.status(), SENDING);
        rig.outputs.close();
    }

    #[test]
    fn a_list_the_system_cannot_give_changes_nothing() {
        let mut rig = Rig::with_sending_pro();
        rig.ports.plug_open_dmx("/dev/ttyUSB1", "A60303S5");
        rig.look();
        let listed = rig.outputs.views().to_vec();
        assert_eq!(listed.len(), 2);

        rig.ports.fail_listing(true);
        rig.look();
        // An empty list would remove the Open DMX, which is off, from Settings.
        assert_eq!(rig.outputs.views(), listed);
        assert_eq!(
            rig.outputs.unusable_devices(),
            ["Lumeton cannot list the USB serial ports: the system is busy"]
        );
        rig.publish(8);
        let written = rig.wait_for_written(SEND_DMX_PACKET_SIZE);
        assert_eq!(written[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 8]);
        assert_eq!(rig.ports.opened().len(), 1);

        rig.ports.fail_listing(false);
        rig.ports.unplug("/dev/ttyUSB1");
        rig.look();
        assert_eq!(rig.outputs.views().len(), 1);
        rig.outputs.close();
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn a_pro_the_system_keeps_from_the_person_is_an_error_until_access_is_allowed() {
        let mut rig = Rig::new();
        rig.ports.plug(PORT, SERIAL_NUMBER);
        rig.ports.deny_access(true);
        // The first look gives the system a moment to grant access.
        rig.look();
        assert!(rig.outputs.views().is_empty());
        rig.look();
        assert!(rig.outputs.views()[0].usb_access_denied);
        assert_eq!(rig.status(), DmxOutputStatus::Off);

        rig.give_universe(Some(1));
        rig.wait_for(&DmxOutputStatus::Error {
            reason:
                "Lumeton may not use USB DMX interfaces yet. Allow USB access in Settings, dmx."
                    .into(),
        });
        assert!(rig.ports.written().is_empty());

        // The udev rule is in place, and the thread tries every second.
        rig.ports.deny_access(false);
        rig.look();
        assert!(!rig.outputs.views()[0].usb_access_denied);
        rig.wait_for(&SENDING);
        rig.outputs.close();
    }

    #[test]
    fn a_port_another_program_holds_and_a_device_that_is_no_pro_say_so() {
        let mut rig = Rig::new();
        rig.ports.plug(PORT, SERIAL_NUMBER);
        rig.look();
        rig.ports.fail_opening_with(Some(PortOpenError::InUse {
            port_name: PORT.into(),
        }));
        rig.give_universe(Some(1));
        rig.wait_for(&DmxOutputStatus::Error {
            reason: "/dev/ttyUSB0 is in use by another program.".into(),
        });
        rig.ports.fail_opening_with(None);
        rig.ports.answer_with(&[]);
        rig.wait_for(&DmxOutputStatus::Error {
            reason: "It does not answer as an Enttec DMX USB Pro or a DMXking.".into(),
        });
        rig.outputs.close();
    }

    #[test]
    fn switching_an_output_off_ends_the_output_of_the_widget_and_closing_does_too() {
        let mut rig = Rig::new();
        rig.ports.plug(PORT, SERIAL_NUMBER);
        rig.look();
        rig.give_universe(Some(1));
        rig.wait_for(&SENDING);
        rig.wait_for_written(GET_WIDGET_PARAMETERS_REQUEST.len() + SEND_DMX_PACKET_SIZE);
        rig.ports.forget_written();
        rig.give_universe(None);
        assert_eq!(rig.status(), DmxOutputStatus::Off);
        // This request ends the output, so the fixtures see no signal.
        let written = rig.wait_for_written(GET_WIDGET_SERIAL_NUMBER_REQUEST.len());
        assert_eq!(written, GET_WIDGET_SERIAL_NUMBER_REQUEST);

        rig.give_universe(Some(1));
        rig.wait_for(&SENDING);
        rig.wait_for_written(
            GET_WIDGET_SERIAL_NUMBER_REQUEST.len()
                + GET_WIDGET_PARAMETERS_REQUEST.len()
                + SEND_DMX_PACKET_SIZE,
        );
        rig.ports.forget_written();
        rig.outputs.close();
        assert_eq!(rig.ports.written(), GET_WIDGET_SERIAL_NUMBER_REQUEST);
    }

    #[test]
    fn an_output_sends_only_a_universe_the_stage_has_and_one_that_is_off_and_unplugged_leaves_the_list()
     {
        let mut rig = Rig::new();
        rig.ports.plug(PORT, SERIAL_NUMBER);
        rig.look();
        // The stage only has universe 1. The assignment stays, but nothing is sent.
        rig.give_universe(Some(7));
        assert_eq!(rig.status(), DmxOutputStatus::NotOnThisStage);
        thread::sleep(Duration::from_millis(20));
        assert!(rig.ports.written().is_empty());

        rig.ports.unplug(PORT);
        rig.look();
        assert_eq!(rig.outputs.views().len(), 1);

        // Universe 7 is the second of the stage, and the output must send it and not universe 1.
        rig.play_on_a_stage_with(&[1, 7]);
        rig.publish(7);
        rig.ports.plug(PORT, SERIAL_NUMBER);
        rig.look();
        rig.wait_for(&SENDING);
        let request = GET_WIDGET_PARAMETERS_REQUEST.len();
        let written = rig.wait_for_written(request + SEND_DMX_PACKET_SIZE);
        assert_eq!(written[request + 5], 67);

        // Back on a stage without it, even one with a higher universe, the port closes.
        rig.play_on_a_stage_with(&[1, 8]);
        assert_eq!(rig.status(), DmxOutputStatus::NotOnThisStage);
        rig.ports.unplug(PORT);
        rig.look();
        rig.give_universe(None);
        assert!(rig.outputs.views().is_empty());
        rig.outputs.close();
    }

    /// Start code and 512 channels.
    const DMX_FRAME_SIZE: usize = 513;

    #[test]
    fn an_open_dmx_is_opened_only_with_a_universe_and_then_repeats_the_newest_frame() {
        let mut rig = Rig::new();
        rig.ports.plug_open_dmx(PORT, "A60303S5");
        rig.look();
        assert_eq!(
            rig.outputs.views(),
            [DmxOutputView {
                output: open_dmx(),
                universe: None,
                status: DmxOutputStatus::Off,
                usb_name: Some("USB interface".into()),
                converter_model: None,
                usb_access_denied: false,
                art_net: None,
            }]
        );
        // It may be any FTDI converter, so Lumeton never opens a port nobody chose.
        thread::sleep(Duration::from_millis(20));
        assert!(rig.ports.opened().is_empty());

        rig.publish(7);
        rig.give_universe_to(open_dmx(), Some(1));
        rig.wait_for(&SENDING);
        // Without a new frame the interface gets the same one again, about 40 times per second,
        // each after a break.
        let started = Instant::now();
        let written = rig.wait_for_written(3 * DMX_FRAME_SIZE);
        assert!(started.elapsed() >= Duration::from_millis(25));
        assert_eq!(written[..2], [0x00, 7]);
        assert_eq!(written[DMX_FRAME_SIZE..DMX_FRAME_SIZE + 2], [0x00, 7]);
        assert_eq!(
            rig.ports.breaks_after()[..3],
            [0, DMX_FRAME_SIZE, 2 * DMX_FRAME_SIZE]
        );

        rig.publish(8);
        let frames_before = rig.ports.written().len() / DMX_FRAME_SIZE;
        let written = rig.wait_for_written((frames_before + 2) * DMX_FRAME_SIZE);
        let newest_frame = (frames_before + 1) * DMX_FRAME_SIZE;
        assert_eq!(written[newest_frame..newest_frame + 2], [0x00, 8]);
        rig.outputs.close();
    }

    #[test]
    fn switching_an_open_dmx_off_just_stops_sending() {
        let mut rig = Rig::new();
        rig.ports.plug_open_dmx(PORT, "A60303S5");
        rig.look();
        rig.give_universe_to(open_dmx(), Some(1));
        rig.wait_for(&SENDING);
        rig.wait_for_written(DMX_FRAME_SIZE);
        rig.give_universe_to(open_dmx(), None);
        assert_eq!(rig.status(), DmxOutputStatus::Off);
        // The current frame may still end, on a busy computer a while later; after it nothing goes out.
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut written = rig.ports.written().len();
        loop {
            thread::sleep(Duration::from_millis(200));
            let now_written = rig.ports.written().len();
            if now_written == written {
                break;
            }
            assert!(Instant::now() < deadline, "still sending");
            written = now_written;
        }
        assert_eq!(written % DMX_FRAME_SIZE, 0);
        rig.outputs.close();
    }

    #[test]
    fn an_unplugged_open_dmx_is_not_connected_and_sends_again_when_plugged_in() {
        let mut rig = Rig::new();
        rig.ports.plug_open_dmx(PORT, "A60303S5");
        rig.look();
        rig.give_universe_to(open_dmx(), Some(1));
        rig.wait_for(&SENDING);

        rig.ports.unplug(PORT);
        // The next frame fails without a new one being published.
        rig.wait_for(&DmxOutputStatus::NotConnected);
        rig.look();
        assert_eq!(rig.status(), DmxOutputStatus::NotConnected);

        rig.publish(99);
        rig.ports.forget_written();
        rig.ports.plug_open_dmx("/dev/ttyUSB1", "A60303S5");
        rig.look();
        rig.wait_for(&SENDING);
        let written = rig.wait_for_written(DMX_FRAME_SIZE);
        assert_eq!(written[..2], [0x00, 99]);
        rig.outputs.close();
    }

    /// An Open DMX and a Eurolite MK2 report the same, so the user may take one for the other.
    #[test]
    fn a_converter_with_another_model_gets_the_packets_of_that_model_and_keeps_its_universe() {
        let mut rig = Rig::new();
        rig.ports.plug_open_dmx(PORT, "A60303S5");
        rig.look();
        rig.publish(7);
        rig.give_universe_to(open_dmx(), Some(1));
        rig.wait_for(&SENDING);
        assert_eq!(
            rig.outputs.views()[0].usb_name.as_deref(),
            Some("Enttec Open DMX USB")
        );

        rig.converters[0].model = UsbConverterModel::EuroliteUsbDmx512ProMk2;
        rig.follow();
        rig.wait_for_opened(2);
        rig.ports.forget_written();
        let written = rig.wait_for_written(SEND_DMX_PACKET_SIZE);
        assert_eq!(written[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 7]);
        assert!(rig.ports.breaks_after().is_empty());
        rig.take_reports();
        let view = &rig.outputs.views()[0];
        assert_eq!(
            view.usb_name.as_deref(),
            Some("Eurolite USB-DMX512 PRO MK2")
        );
        assert_eq!(
            (view.universe, &view.status),
            (Some(UniverseNumber::FIRST), &SENDING)
        );
        rig.outputs.close();
    }

    /// The first Eurolite has no serial number to tell two of them apart.
    #[test]
    fn two_first_eurolites_get_the_same_universe_and_one_goes_on_without_the_other() {
        let mut rig = Rig::new();
        for port_name in ["/dev/ttyACM0", "/dev/ttyACM1"] {
            rig.ports.plug_device(UsbSerialDevice {
                port_name: port_name.into(),
                vendor_id: 0x04D8,
                product_id: 0xFA63,
                product: Some("Eurolite DMX512 Pro".into()),
                serial_number: None,
                access_denied: false,
            });
        }
        rig.look();
        rig.publish(7);
        rig.give_universe_to(DmxOutput::EuroliteUsbDmx512Pro {}, Some(1));
        rig.wait_for(&SENDING);
        assert_eq!(rig.wait_for_opened(2), ["/dev/ttyACM0", "/dev/ttyACM1"]);
        assert_eq!(rig.outputs.views().len(), 1);

        rig.ports.unplug("/dev/ttyACM1");
        rig.wait_for(&DmxOutputStatus::NotConnected);
        rig.look();
        rig.wait_for(&SENDING);
        rig.ports.forget_written();
        rig.publish(9);
        let written = rig.wait_for_written(2 * SEND_DMX_PACKET_SIZE);
        assert_eq!(written[SEND_DMX_PACKET_SIZE + 5], 9);
        assert_eq!(rig.ports.opened().len(), 2);
        rig.outputs.close();
    }

    #[test]
    fn a_dmxking_keeps_its_name_while_it_is_unplugged() {
        let mut rig = Rig::new();
        rig.ports.plug_device(UsbSerialDevice {
            port_name: PORT.into(),
            vendor_id: 0x1FC9,
            product_id: 0x0094,
            product: Some("ultraDMX MAX".into()),
            serial_number: Some("001A193800E2".into()),
            access_denied: false,
        });
        rig.look();
        let output = rig.outputs.views()[0].output.clone();
        rig.give_universe_to(output, Some(1));
        rig.ports.unplug(PORT);
        rig.look();
        assert_eq!(
            rig.outputs.views()[0].usb_name.as_deref(),
            Some("DMXking ultraDMX MAX")
        );
        rig.outputs.close();
    }

    fn img() -> DmxOutput {
        DmxOutput::ImgStagelineDmx1Usb {}
    }

    fn sending_at(frames_per_second: f64) -> DmxOutputStatus {
        DmxOutputStatus::Sending { frames_per_second }
    }

    #[test]
    fn the_img_output_sends_each_new_frame_to_every_dmx1usb_and_says_when_one_hangs() {
        let mut rig = Rig::new();
        rig.dmx1usb.plug("bus 1 port 2");
        rig.look();
        assert_eq!(
            rig.outputs.views(),
            [DmxOutputView {
                output: img(),
                universe: None,
                status: DmxOutputStatus::Off,
                usb_name: Some("IMG Stageline DMX-1USB".into()),
                converter_model: None,
                usb_access_denied: false,
                art_net: None,
            }]
        );
        // Lumeton never opens an interface nobody chose.
        thread::sleep(Duration::from_millis(20));
        assert!(rig.dmx1usb.sent().is_empty());

        rig.publish(7);
        rig.give_universe_to(img(), Some(1));
        rig.wait_for(&sending_at(57.0));
        rig.wait_for_dmx1usb_frame(0, 7);

        // A second one gets the same universe, one after the other in each frame.
        rig.dmx1usb.plug("bus 3 port 1");
        rig.look();
        rig.publish_until(8, &sending_at(28.0));
        rig.wait_for_dmx1usb_frame(0, 8);
        rig.wait_for_dmx1usb_frame(1, 8);
        assert_eq!(rig.dmx1usb.sent().len(), 2);
        assert_eq!(rig.dmx1usb.sent()[1].0, "bus 3 port 1");

        // One hangs: the output shows an error while the other takes every frame, and it tries the
        // hanging one until it works again.
        rig.dmx1usb.hang("bus 1 port 2", true);
        rig.publish(9);
        rig.wait_for(&DmxOutputStatus::Error {
            reason: "the DMX-1USB stopped responding; unplug it and plug it in again".into(),
        });
        rig.publish(10);
        rig.wait_for_dmx1usb_frame(1, 10);
        rig.dmx1usb.hang("bus 1 port 2", false);
        rig.publish_until(11, &sending_at(28.0));
        rig.wait_for_dmx1usb_frame(2, 11);
        assert_eq!(rig.dmx1usb.sent()[2].0, "bus 1 port 2");

        rig.dmx1usb.unplug("bus 1 port 2");
        rig.dmx1usb.unplug("bus 3 port 1");
        rig.publish(12);
        rig.wait_for(&DmxOutputStatus::NotConnected);
        rig.look();
        assert_eq!(rig.outputs.views()[0].universe, Some(UniverseNumber::FIRST));
        rig.outputs.close();
    }

    /// On Linux only opening a DMX-1USB tells that access is missing.
    #[test]
    fn a_dmx1usb_the_system_keeps_from_the_person_asks_for_usb_access_once_it_is_opened() {
        let mut rig = Rig::new();
        rig.dmx1usb.plug("bus 1 port 2");
        rig.dmx1usb.deny_access(true);
        rig.look();
        assert!(!rig.outputs.views()[0].usb_access_denied);

        rig.give_universe_to(img(), Some(1));
        rig.wait_for(&DmxOutputStatus::Error {
            reason:
                "Lumeton may not use USB DMX interfaces yet. Allow USB access in Settings, dmx."
                    .into(),
        });
        assert!(rig.outputs.views()[0].usb_access_denied);

        // The udev rule is in place, and the thread tries every second.
        rig.dmx1usb.deny_access(false);
        rig.wait_for(&sending_at(57.0));
        assert!(!rig.outputs.views()[0].usb_access_denied);
        rig.outputs.close();
    }

    #[test]
    fn a_dmx1usb_without_a_driver_asks_for_usb_access_before_it_gets_a_universe() {
        let without_driver = r"USB\VID_04D8&PID_FF86\5&2A7F1B3C&0&2";
        let mut rig = Rig::new();
        rig.dmx1usb.plug_without_driver(without_driver);
        rig.look();
        assert!(rig.outputs.views()[0].usb_access_denied);
        assert_eq!(rig.status(), DmxOutputStatus::Off);

        rig.give_universe_to(img(), Some(1));
        rig.wait_for(&DmxOutputStatus::Error {
            reason:
                "Lumeton may not use USB DMX interfaces yet. Allow USB access in Settings, dmx."
                    .into(),
        });

        // With its driver it is found at its socket.
        rig.dmx1usb.unplug(without_driver);
        rig.dmx1usb.plug("bus 1 port 2");
        rig.look();
        rig.wait_for(&sending_at(57.0));
        assert!(!rig.outputs.views()[0].usb_access_denied);

        // A second one without a driver.
        rig.dmx1usb.plug_without_driver(without_driver);
        rig.look();
        assert!(rig.outputs.views()[0].usb_access_denied);
        rig.outputs.close();
    }

    fn art_net_port(port: u8) -> DmxOutput {
        DmxOutput::ArtNetPort {
            mac_address: MacAddress::new(MAC).unwrap(),
            port: std::num::NonZeroU8::new(port).unwrap(),
        }
    }

    #[test]
    fn an_art_net_port_is_offered_like_a_usb_interface_and_gets_each_frame_at_the_address_its_node_reports()
     {
        let node = SimulatedNode::new();
        let mut discovery = node.discovery();
        let mut rig = Rig::new();
        let at_2: &[(u8, u8)] = &[(DMX_OUT, 2)];
        let at_5: &[(u8, u8)] = &[(DMX_OUT, 5)];
        let answer = |ports| [(MAC, 0, "Stage left", ports)];
        let scan = poll_and_scan(&mut discovery, &node, &answer(at_2));
        rig.outputs.handle(DmxOutputEvent::ArtNetScanned(scan));
        let found = &rig.outputs.views()[0];
        assert_eq!(
            (&found.output, &found.status, found.universe),
            (&art_net_port(1), &DmxOutputStatus::Off, None)
        );
        let view = found.art_net.clone().unwrap();
        assert_eq!(
            (
                view.port_name.as_str(),
                view.port_address,
                view.network_interface.as_str()
            ),
            ("Stage left", 0x12, "lo")
        );

        // Each frame goes to the Port-Address that the node reported.
        rig.give_universe_to(art_net_port(1), Some(1));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !matches!(rig.status(), DmxOutputStatus::Sending { .. }) {
            assert!(Instant::now() < deadline, "still {:?}", rig.status());
            rig.publish(7);
            if let Ok(event) = rig.events.recv_timeout(Duration::from_millis(20)) {
                rig.outputs.handle(event);
            }
        }
        let (port_address, first_sequence, channels) = node.receive_dmx();
        assert_eq!((port_address, channels.len()), (0x12, 512));
        rig.publish(8);
        let (_, sequence, channels) = loop {
            let dmx = node.receive_dmx();
            if dmx.2[0] == 8 {
                break dmx;
            }
        };
        assert_eq!(channels[0], 8);
        assert!(
            sequence > first_sequence,
            "{sequence} after {first_sequence}"
        );

        // The node moves to another Port-Address, and the next frame goes there.
        let scan = poll_and_scan(&mut discovery, &node, &answer(at_5));
        rig.outputs.handle(DmxOutputEvent::ArtNetScanned(scan));
        let moved = loop {
            rig.publish(9);
            let (port_address, _, _) = node.receive_dmx();
            if port_address != 0x12 {
                break port_address;
            }
        };
        assert_eq!(moved, 0x15);

        // A silent node shows as not connected and keeps its name, but still gets its frames,
        // because a network may lose only the polls.
        let silent = discovery
            .scan(Instant::now() + Duration::from_secs(6))
            .unwrap();
        rig.outputs.handle(DmxOutputEvent::ArtNetScanned(silent));
        assert_eq!(rig.status(), DmxOutputStatus::NotConnected);
        let away = &rig.outputs.views()[0];
        assert_eq!(away.art_net.as_ref().unwrap().port_address, 0x15);
        // The thread has read the new status between the two frames at the latest.
        for level in [10, 11] {
            rig.publish(level);
            while node.receive_dmx().2[0] != level {}
        }

        // It answers again and has been sending all the time.
        let scan = poll_and_scan(&mut discovery, &node, &answer(at_5));
        rig.outputs.handle(DmxOutputEvent::ArtNetScanned(scan));
        assert!(matches!(rig.status(), DmxOutputStatus::Sending { .. }));
        rig.outputs.close();
    }
}
