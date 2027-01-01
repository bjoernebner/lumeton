//! The Enttec DMX USB Pro. Its own controller makes the DMX signal and repeats the last frame.
//! Lumeton sends one packet per frame over the serial port (Enttec "DMX USB Pro Widget API",
//! version 1.44). The DMXIS takes the same packets.

use super::dmx_driver::{DmxDriver, DmxSendError, NextSend};
use super::usb_serial_ports::{
    LineSettings, PortOpenError, Rts, SerialLink, StopBits, UsbSerialPorts,
};
use lumeton_engine::dmx::{DmxUniverse, UNIVERSE_SIZE};
use std::io::{self, ErrorKind};
use std::time::{Duration, Instant};

const START_OF_MESSAGE: u8 = 0x7E;
const END_OF_MESSAGE: u8 = 0xE7;
const LABEL_GET_WIDGET_PARAMETERS: u8 = 3;
const LABEL_SEND_DMX: u8 = 6;
const LABEL_GET_WIDGET_SERIAL_NUMBER: u8 = 10;
/// For dimmer data; it goes before the 512 channels.
const DMX_START_CODE: u8 = 0;

/// Start, label, two length bytes, start code, the channels, end.
pub(super) const SEND_DMX_PACKET_SIZE: usize = 5 + UNIVERSE_SIZE + 1;

/// Asks for the widget's parameters, without user configuration. Only a Pro answers.
pub(super) const GET_WIDGET_PARAMETERS_REQUEST: [u8; 7] = [
    START_OF_MESSAGE,
    LABEL_GET_WIDGET_PARAMETERS,
    2,
    0,
    0,
    0,
    END_OF_MESSAGE,
];

/// Asks for the serial number. By the API this ends the output of the widget, which is all it is
/// used for here.
pub(super) const GET_WIDGET_SERIAL_NUMBER_REQUEST: [u8; 5] = [
    START_OF_MESSAGE,
    LABEL_GET_WIDGET_SERIAL_NUMBER,
    0,
    0,
    END_OF_MESSAGE,
];

/// The widget ignores the baud rate.
const WIDGET_LINE: LineSettings = LineSettings {
    baud_rate: 57_600,
    stop_bits: StopBits::One,
    rts: Rts::AsOpened,
};

/// After this the device counts as something else.
const ANSWER_TIMEOUT: Duration = Duration::from_millis(500);

/// The rate the API calls "fastest" (0): what a full universe allows.
const FASTEST_FRAMES_PER_SECOND: u8 = 40;

#[derive(Debug, thiserror::Error)]
pub(super) enum EnttecDmxUsbProError {
    #[error(transparent)]
    Open(#[from] PortOpenError),
    #[error("The device does not answer as an Enttec DMX USB Pro.")]
    NoAnswer,
    #[error(transparent)]
    Io(#[from] io::Error),
}

/// The "send DMX" packet: `7E 06 01 02`, start code, 512 channels, `E7`.
pub(super) fn write_send_dmx_packet(
    packet: &mut [u8; SEND_DMX_PACKET_SIZE],
    universe: &DmxUniverse,
) {
    let data_size = (UNIVERSE_SIZE + 1) as u16;
    let [size_low, size_high] = data_size.to_le_bytes();
    packet[0] = START_OF_MESSAGE;
    packet[1] = LABEL_SEND_DMX;
    packet[2] = size_low;
    packet[3] = size_high;
    packet[4] = DMX_START_CODE;
    packet[5..5 + UNIVERSE_SIZE].copy_from_slice(universe.bytes());
    packet[5 + UNIVERSE_SIZE] = END_OF_MESSAGE;
}

/// Reads the parameters: firmware (two bytes), break time, mark after break time, rate.
fn frames_per_second(widget_parameters: &[u8]) -> Option<u8> {
    match widget_parameters.get(4).copied()? {
        0 => Some(FASTEST_FRAMES_PER_SECOND),
        rate => Some(rate),
    }
}

/// A device that answered as a Pro, or a DMXIS.
pub(super) struct EnttecDmxUsbPro {
    port: Box<dyn SerialLink>,
    frames_per_second: u8,
    /// A DMXIS may ignore the request that ends the output and repeat the last frame.
    goes_dark_before_the_end: bool,
    /// Kept so that sending allocates nothing.
    packet: [u8; SEND_DMX_PACKET_SIZE],
}

impl EnttecDmxUsbPro {
    pub(super) fn open(
        ports: &dyn UsbSerialPorts,
        port_name: &str,
    ) -> Result<Self, EnttecDmxUsbProError> {
        let mut port = ports.open(port_name, WIDGET_LINE)?;
        let frames_per_second = ask_frames_per_second(port.as_mut())?;
        Ok(Self {
            port,
            frames_per_second,
            goes_dark_before_the_end: false,
            packet: [0; SEND_DMX_PACKET_SIZE],
        })
    }

    /// Its product text already says what it is, so it may stay silent.
    pub(super) fn open_dmxis(
        ports: &dyn UsbSerialPorts,
        port_name: &str,
    ) -> Result<Self, EnttecDmxUsbProError> {
        let mut port = ports.open(port_name, WIDGET_LINE)?;
        let frames_per_second = match ask_frames_per_second(port.as_mut()) {
            Err(EnttecDmxUsbProError::NoAnswer) => FASTEST_FRAMES_PER_SECOND,
            answer => answer?,
        };
        Ok(Self {
            port,
            frames_per_second,
            goes_dark_before_the_end: true,
            packet: [0; SEND_DMX_PACKET_SIZE],
        })
    }
}

impl DmxDriver for EnttecDmxUsbPro {
    fn frames_per_second(&self) -> u8 {
        self.frames_per_second
    }

    fn next_send(&self) -> NextSend {
        NextSend::WithEachNewFrame
    }

    fn send(&mut self, universe: &DmxUniverse) -> Result<(), DmxSendError> {
        write_send_dmx_packet(&mut self.packet, universe);
        // No flush: on a hung device it would wait without the write timeout of the port.
        Ok(self.port.write_all(&self.packet)?)
    }

    /// Ends the output, so the fixtures see no signal instead of the last frame forever. A widget
    /// that is gone cannot be told. No flush, as in `send`.
    fn close(mut self: Box<Self>) {
        if self.goes_dark_before_the_end {
            let _ = self.send(&DmxUniverse::new());
        }
        let _ = self.port.write_all(&GET_WIDGET_SERIAL_NUMBER_REQUEST);
    }
}

fn ask_frames_per_second(port: &mut dyn SerialLink) -> Result<u8, EnttecDmxUsbProError> {
    // No flush, as in `send`: it could wait past the deadline.
    port.write_all(&GET_WIDGET_PARAMETERS_REQUEST)?;
    let deadline = Instant::now() + ANSWER_TIMEOUT;
    // A widget that was receiving DMX may send other messages first.
    loop {
        let (label, data) = read_message(port, deadline)?;
        if label == LABEL_GET_WIDGET_PARAMETERS {
            return frames_per_second(&data).ok_or(EnttecDmxUsbProError::NoAnswer);
        }
    }
}

/// Start, label, data size, data, end. `NoAnswer` after `deadline` or for anything else.
fn read_message(
    port: &mut dyn SerialLink,
    deadline: Instant,
) -> Result<(u8, Vec<u8>), EnttecDmxUsbProError> {
    while read_byte(port, deadline)? != START_OF_MESSAGE {}
    let label = read_byte(port, deadline)?;
    let size = u16::from_le_bytes([read_byte(port, deadline)?, read_byte(port, deadline)?]);
    let mut data = Vec::with_capacity(usize::from(size));
    for _ in 0..size {
        data.push(read_byte(port, deadline)?);
    }
    if read_byte(port, deadline)? == END_OF_MESSAGE {
        Ok((label, data))
    } else {
        Err(EnttecDmxUsbProError::NoAnswer)
    }
}

fn read_byte(port: &mut dyn SerialLink, deadline: Instant) -> Result<u8, EnttecDmxUsbProError> {
    let mut byte = [0_u8];
    loop {
        match port.read(&mut byte) {
            Ok(1) => return Ok(byte[0]),
            // The timeout of the port passed, but the answer may still come.
            Ok(_) => {}
            Err(error)
                if matches!(
                    error.kind(),
                    ErrorKind::TimedOut | ErrorKind::WouldBlock | ErrorKind::Interrupted
                ) => {}
            Err(error) => return Err(error.into()),
        }
        if Instant::now() >= deadline {
            return Err(EnttecDmxUsbProError::NoAnswer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx_output::usb_serial_ports::tests::{TestPorts, WIDGET_PARAMETERS_ANSWER};
    use lumeton_engine::dmx::DmxAddress;

    #[test]
    fn the_send_dmx_packet_frames_start_code_and_all_512_channels() {
        let mut universe = DmxUniverse::new();
        universe.write_u8(DmxAddress::FIRST, 0x11);
        universe.write_u8(DmxAddress::LAST, 0xFF);
        let mut packet = [0xAA; SEND_DMX_PACKET_SIZE];
        write_send_dmx_packet(&mut packet, &universe);
        assert_eq!(packet.len(), 518);
        // Label 6, 513 data bytes (low byte first), start code 0, then channel 1.
        assert_eq!(packet[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 0x11]);
        assert!(packet[6..516].iter().all(|byte| *byte == 0));
        assert_eq!(packet[516..], [0xFF, 0xE7]);
    }

    #[test]
    fn opening_asks_for_the_widget_parameters_and_reads_the_rate() {
        let ports = TestPorts::default();
        ports.plug("/dev/ttyUSB0", "EN213456");
        let widget = EnttecDmxUsbPro::open(&ports, "/dev/ttyUSB0").unwrap();
        assert_eq!(widget.frames_per_second(), 40);
        assert_eq!(ports.written(), [0x7E, 0x03, 0x02, 0x00, 0x00, 0x00, 0xE7]);
        assert_eq!(ports.opened(), [("/dev/ttyUSB0".to_string(), WIDGET_LINE)]);
    }

    #[test]
    fn a_rate_of_zero_means_the_fastest_the_widget_sends() {
        let ports = TestPorts::default();
        ports.plug("/dev/ttyUSB0", "EN213456");
        // A received DMX packet (label 5) comes first, then the answer with rate 0.
        ports.answer_with(&[
            0x7E, 0x05, 0x02, 0x00, 0x00, 0x00, 0xE7, 0x7E, 0x03, 0x05, 0x00, 0x2C, 0x01, 0x09,
            0x01, 0x00, 0xE7,
        ]);
        let widget = EnttecDmxUsbPro::open(&ports, "/dev/ttyUSB0").unwrap();
        assert_eq!(widget.frames_per_second(), 40);
    }

    #[test]
    fn a_device_that_does_not_answer_is_no_pro() {
        let ports = TestPorts::default();
        ports.plug("/dev/ttyUSB0", "EN213456");
        ports.answer_with(&[]);
        let started = Instant::now();
        let error = EnttecDmxUsbPro::open(&ports, "/dev/ttyUSB0").err().unwrap();
        assert!(matches!(error, EnttecDmxUsbProError::NoAnswer));
        assert!(started.elapsed() >= ANSWER_TIMEOUT);
        // An answer cut off in the middle does not count.
        ports.answer_with(&WIDGET_PARAMETERS_ANSWER[..6]);
        assert!(EnttecDmxUsbPro::open(&ports, "/dev/ttyUSB0").is_err());
    }

    #[test]
    fn a_dmxis_that_does_not_answer_sends_all_the_same_and_goes_dark_at_the_end() {
        let ports = TestPorts::default();
        ports.plug("/dev/ttyUSB0", "ENVWI8T1");
        ports.answer_with(&[]);
        let mut widget = EnttecDmxUsbPro::open_dmxis(&ports, "/dev/ttyUSB0").unwrap();
        assert_eq!(widget.frames_per_second(), 40);
        ports.forget_written();
        let mut universe = DmxUniverse::new();
        universe.write_u8(DmxAddress::FIRST, 200);
        widget.send(&universe).unwrap();
        assert_eq!(ports.written()[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 200]);
        ports.forget_written();
        Box::new(widget).close();
        let mut dark = [0; SEND_DMX_PACKET_SIZE];
        write_send_dmx_packet(&mut dark, &DmxUniverse::new());
        assert_eq!(
            ports.written(),
            [&dark[..], &GET_WIDGET_SERIAL_NUMBER_REQUEST].concat()
        );
    }

    #[test]
    fn sending_writes_one_packet_and_closing_ends_the_output_of_the_widget() {
        let ports = TestPorts::default();
        ports.plug("/dev/ttyUSB0", "EN213456");
        let mut widget = EnttecDmxUsbPro::open(&ports, "/dev/ttyUSB0").unwrap();
        ports.forget_written();
        let mut universe = DmxUniverse::new();
        universe.write_u8(DmxAddress::FIRST, 200);
        widget.send(&universe).unwrap();
        let written = ports.written();
        assert_eq!(written.len(), SEND_DMX_PACKET_SIZE);
        assert_eq!(written[..6], [0x7E, 0x06, 0x01, 0x02, 0x00, 200]);
        ports.forget_written();
        Box::new(widget).close();
        assert_eq!(ports.written(), [0x7E, 0x0A, 0x00, 0x00, 0xE7]);
    }
}
