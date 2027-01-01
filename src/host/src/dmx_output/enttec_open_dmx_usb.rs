//! The Enttec Open DMX USB: only a USB to serial converter (FTDI FT232R). Lumeton makes the DMX
//! signal itself: break, mark after break, start code and 512 channels, frame after frame. When
//! Lumeton stops, the signal ends.

use super::dmx_driver::{DmxDriver, DmxSendError, FrameRateMeter, NextSend};
use super::usb_serial_ports::{
    LineSettings, PortOpenError, Rts, SerialLink, StopBits, UsbSerialPorts,
};
use lumeton_engine::dmx::{DmxUniverse, UNIVERSE_SIZE};
use std::thread;
use std::time::{Duration, Instant};

/// 250000 baud, 8 data bits, 2 stop bits. RTS switches the interface between sending and receiving.
const DMX_LINE: LineSettings = LineSettings {
    baud_rate: 250_000,
    stop_bits: StopBits::Two,
    rts: Rts::Cleared,
};

/// For dimmer data; it goes before the 512 channels.
const DMX_START_CODE: u8 = 0;
const DMX_FRAME_SIZE: usize = 1 + UNIVERSE_SIZE;

/// DMX512 asks for a break of at least 92 and a mark after break of at least 12 microseconds.
/// Longer ones do no harm. `thread::sleep` is precise enough, on Windows since Rust 1.75.
const BREAK: Duration = Duration::from_micros(100);
const MARK_AFTER_BREAK: Duration = Duration::from_micros(20);

/// 40 frames per second. A full frame takes 22.6 ms on the line, and the rest is reserve.
const FRAME_PERIOD: Duration = Duration::from_millis(25);
const TARGET_FRAMES_PER_SECOND: u8 = 40;

/// The converter buffers up to 256 bytes of 44 microseconds each and may still send after the write
/// has returned. A break before that would cut the frame. Linux holds the break back by itself,
/// Windows does not.
const CONVERTER_DRAIN_TIME: Duration = Duration::from_micros(256 * 44 + 1_000);

/// One period after this frame started, but not before the converter has sent it. A late frame
/// moves the ones after it.
pub(super) fn next_frame_at(frame_start: Instant, written: Instant) -> Instant {
    (frame_start + FRAME_PERIOD).max(written + CONVERTER_DRAIN_TIME)
}

pub(super) struct EnttecOpenDmxUsb {
    port: Box<dyn SerialLink>,
    /// Kept so that sending allocates nothing.
    frame: [u8; DMX_FRAME_SIZE],
    next_frame_at: Instant,
    rate: FrameRateMeter,
}

impl EnttecOpenDmxUsb {
    /// The converter cannot say what it is, so nothing is asked.
    pub(super) fn open(ports: &dyn UsbSerialPorts, port_name: &str) -> Result<Self, PortOpenError> {
        let mut frame = [0; DMX_FRAME_SIZE];
        frame[0] = DMX_START_CODE;
        Ok(Self {
            port: ports.open(port_name, DMX_LINE)?,
            frame,
            next_frame_at: Instant::now(),
            rate: FrameRateMeter::starting_at(TARGET_FRAMES_PER_SECOND),
        })
    }
}

impl DmxDriver for EnttecOpenDmxUsb {
    fn frames_per_second(&self) -> u8 {
        self.rate.frames_per_second()
    }

    fn next_send(&self) -> NextSend {
        NextSend::At(self.next_frame_at)
    }

    fn send(&mut self, universe: &DmxUniverse) -> Result<(), DmxSendError> {
        let frame_start = Instant::now();
        self.frame[1..].copy_from_slice(universe.bytes());
        self.port.set_break()?;
        thread::sleep(BREAK);
        self.port.clear_break()?;
        thread::sleep(MARK_AFTER_BREAK);
        // No flush: on a hung device it would wait without the write timeout of the port.
        self.port.write_all(&self.frame)?;
        let written = Instant::now();
        self.next_frame_at = next_frame_at(frame_start, written);
        self.rate.count_frame(written);
        Ok(())
    }

    /// The signal ends when Lumeton stops sending.
    fn close(self: Box<Self>) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx_output::usb_serial_ports::tests::TestPorts;
    use lumeton_engine::dmx::DmxAddress;

    const PORT: &str = "/dev/ttyUSB0";

    fn milliseconds(count: u64) -> Duration {
        Duration::from_millis(count)
    }

    #[test]
    fn frames_start_one_period_apart() {
        let start = Instant::now();
        // The write returns at once, and the bytes wait in the buffers.
        let written = start + milliseconds(1);
        assert_eq!(next_frame_at(start, written), start + milliseconds(25));
    }

    #[test]
    fn a_break_never_falls_into_the_bytes_of_the_previous_frame() {
        let start = Instant::now();
        // The write returned late: the converter may still hold 256 bytes, 11.264 ms, plus one
        // millisecond of reserve.
        let written = start + milliseconds(20);
        assert_eq!(
            next_frame_at(start, written),
            written + Duration::from_micros(12_264)
        );
        // Up to here the period decides.
        let written = start + Duration::from_micros(25_000 - 12_264);
        assert_eq!(next_frame_at(start, written), start + milliseconds(25));
    }

    #[test]
    fn each_frame_is_a_break_then_start_code_and_all_512_channels() {
        let ports = TestPorts::default();
        ports.plug_open_dmx(PORT, "A60303S5");
        let mut interface = EnttecOpenDmxUsb::open(&ports, PORT).unwrap();
        let mut universe = DmxUniverse::new();
        universe.write_u8(DmxAddress::FIRST, 0x11);
        universe.write_u8(DmxAddress::LAST, 0xFF);
        let opened = Instant::now();
        // The first frame goes out at once.
        assert!(matches!(interface.next_send(), NextSend::At(at) if at <= opened));
        interface.send(&universe).unwrap();
        let written = ports.written();
        assert_eq!(written.len(), 513);
        assert_eq!(written[..2], [0x00, 0x11]);
        assert!(written[2..512].iter().all(|byte| *byte == 0));
        assert_eq!(written[512], 0xFF);
        let NextSend::At(next) = interface.next_send() else {
            panic!("an Open DMX sends in its own beat");
        };
        assert!(next >= opened + FRAME_PERIOD);
        interface.send(&universe).unwrap();
        assert_eq!(ports.breaks_after(), [0, 513]);
        assert_eq!(ports.written().len(), 2 * 513);
    }
}
