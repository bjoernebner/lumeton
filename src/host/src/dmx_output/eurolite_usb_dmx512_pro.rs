//! The Eurolite USB-DMX512 PRO, first model and MK2. Its own controller makes the DMX signal. It
//! takes the "send DMX" packet of the Enttec DMX USB Pro over a serial port, but answers no
//! questions.

use super::dmx_driver::{DmxDriver, DmxDriverOpenError, DmxSendError, FrameRateMeter, NextSend};
use super::enttec_dmx_usb_pro::{SEND_DMX_PACKET_SIZE, write_send_dmx_packet};
use super::same_universe::{InterfaceKind, SameUniverse, Sending};
use super::usb_serial_ports::{
    LineSettings, PortOpenError, Rts, SerialLink, StopBits, UsbSerialPorts,
};
use lumeton_engine::dmx::DmxUniverse;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The MK2 needs this baud rate. The first model has no serial line that it would matter for.
const LINE: LineSettings = LineSettings {
    baud_rate: 250_000,
    stop_bits: StopBits::Two,
    rts: Rts::AsOpened,
};

/// 40 frames per second. A packet takes the MK2 up to 22.8 ms on its serial line, so at 44 frames per
/// second they pile up and the light comes ever later.
const FRAME_PERIOD: Duration = Duration::from_millis(25);
const TARGET_FRAMES_PER_SECOND: u8 = 40;

/// Every Eurolite of the first model plugged in.
pub(super) fn open_all(
    ports: Arc<dyn UsbSerialPorts>,
    port_names: &[String],
) -> Result<SameUniverse, DmxDriverOpenError> {
    let kind = InterfaceKind {
        open: Box::new(move |port_name| {
            Ok(Box::new(EuroliteUsbDmx512Pro::open(
                ports.as_ref(),
                port_name,
            )?))
        }),
        sending: Sending::SideBySide,
    };
    SameUniverse::open(kind, port_names)
}

pub(super) struct EuroliteUsbDmx512Pro {
    port: Box<dyn SerialLink>,
    /// Kept so that sending allocates nothing.
    packet: [u8; SEND_DMX_PACKET_SIZE],
    next_frame_at: Instant,
    rate: FrameRateMeter,
}

impl EuroliteUsbDmx512Pro {
    pub(super) fn open(ports: &dyn UsbSerialPorts, port_name: &str) -> Result<Self, PortOpenError> {
        Ok(Self {
            port: ports.open(port_name, LINE)?,
            packet: [0; SEND_DMX_PACKET_SIZE],
            next_frame_at: Instant::now(),
            rate: FrameRateMeter::starting_at(TARGET_FRAMES_PER_SECOND),
        })
    }
}

impl DmxDriver for EuroliteUsbDmx512Pro {
    fn frames_per_second(&self) -> u8 {
        self.rate.frames_per_second()
    }

    /// Repeated, because it is not known whether the interface repeats a frame by itself.
    fn next_send(&self) -> NextSend {
        NextSend::At(self.next_frame_at)
    }

    fn send(&mut self, universe: &DmxUniverse) -> Result<(), DmxSendError> {
        let now = Instant::now();
        write_send_dmx_packet(&mut self.packet, universe);
        // No flush: on a hung device it would wait without the write timeout of the port.
        self.port.write_all(&self.packet)?;
        self.next_frame_at = now + FRAME_PERIOD;
        self.rate.count_frame(now);
        Ok(())
    }

    /// If the interface repeats its last frame, that one must be dark.
    fn close(mut self: Box<Self>) {
        write_send_dmx_packet(&mut self.packet, &DmxUniverse::new());
        let _ = self.port.write_all(&self.packet);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx_output::usb_serial_ports::tests::TestPorts;
    use lumeton_engine::dmx::DmxAddress;

    #[test]
    fn it_gets_the_packet_of_the_pro_at_40_frames_per_second_and_goes_dark_at_the_end() {
        let ports = TestPorts::default();
        ports.plug("/dev/ttyACM0", "");
        let mut interface = EuroliteUsbDmx512Pro::open(&ports, "/dev/ttyACM0").unwrap();
        // It would not answer.
        assert!(ports.written().is_empty());

        let mut universe = DmxUniverse::new();
        universe.write_u8(DmxAddress::FIRST, 200);
        let before = Instant::now();
        interface.send(&universe).unwrap();
        let written = ports.written();
        assert_eq!(written.len(), SEND_DMX_PACKET_SIZE);
        assert_eq!(written[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 200]);
        let NextSend::At(next) = interface.next_send() else {
            panic!("the frame is not repeated");
        };
        assert!(next >= before + Duration::from_millis(25));

        ports.forget_written();
        Box::new(interface).close();
        let written = ports.written();
        assert_eq!(written[..5], [0x7E, 0x06, 0x01, 0x02, 0x00]);
        assert!(
            written[5..SEND_DMX_PACKET_SIZE - 1]
                .iter()
                .all(|byte| *byte == 0)
        );
    }
}
