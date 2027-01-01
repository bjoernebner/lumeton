//! The serial ports of USB devices, for the DMX output. Tests put in simulated ports.

use std::io::{self, Read, Write};
use std::time::Duration;

pub(super) use serialport::StopBits;

/// A longer write means the device hangs; the output thread then opens the port again.
pub(super) const PORT_TIMEOUT: Duration = Duration::from_millis(100);

/// A USB device with a serial port, as the system describes it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct UsbSerialDevice {
    /// `/dev/ttyUSB0`, `/dev/cu.usbserial-EN123456` or `COM3`. It changes with the socket.
    pub port_name: String,
    pub vendor_id: u16,
    pub product_id: u16,
    /// The text the device itself carries, e.g. `DMX USB PRO`.
    pub product: Option<String>,
    pub serial_number: Option<String>,
    /// The user may not open the port.
    pub access_denied: bool,
}

/// All drivers use 8 data bits, no parity and no flow control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LineSettings {
    pub baud_rate: u32,
    pub stop_bits: StopBits,
    pub rts: Rts,
}

/// The "request to send" line of the port.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Rts {
    /// Linux and macOS set it when they open a port, Windows clears it.
    AsOpened,
    Cleared,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum PortOpenError {
    #[error("{port_name} is not there.")]
    NotFound { port_name: String },
    /// Only Linux keeps a port from the user. The status of a DMX-1USB borrows the sentence.
    #[error("Lumeton may not use USB DMX interfaces yet. Allow USB access in Settings, dmx.")]
    PermissionDenied,
    #[error("{port_name} is in use by another program.")]
    InUse { port_name: String },
    #[error("{port_name} could not be opened: {reason}")]
    Other { port_name: String, reason: String },
}

/// Dropping it closes the port.
pub(super) trait SerialLink: Read + Write + Send {
    /// Holds the line low until `clear_break`.
    fn set_break(&mut self) -> io::Result<()>;

    fn clear_break(&mut self) -> io::Result<()>;
}

pub(super) trait UsbSerialPorts: Send + Sync {
    /// Opens no port.
    fn list(&self) -> Result<Vec<UsbSerialDevice>, String>;

    fn open(
        &self,
        port_name: &str,
        line: LineSettings,
    ) -> Result<Box<dyn SerialLink>, PortOpenError>;
}

/// The ports of this computer, through the `serialport` crate.
pub(super) struct SystemUsbSerialPorts;

impl UsbSerialPorts for SystemUsbSerialPorts {
    fn list(&self) -> Result<Vec<UsbSerialDevice>, String> {
        let mut devices = system_devices()?;
        // The order of the system varies, and the list in Settings must not jump.
        devices.sort_by(|a, b| a.port_name.cmp(&b.port_name));
        Ok(devices)
    }

    fn open(
        &self,
        port_name: &str,
        line: LineSettings,
    ) -> Result<Box<dyn SerialLink>, PortOpenError> {
        let opened = serialport::new(port_name, line.baud_rate)
            .data_bits(serialport::DataBits::Eight)
            .stop_bits(line.stop_bits)
            .parity(serialport::Parity::None)
            .flow_control(serialport::FlowControl::None)
            .timeout(PORT_TIMEOUT)
            // Only Windows leaves DTR off, and a USB device with a serial port of its own may stay
            // silent without it.
            .dtr_on_open(true)
            .open()
            .and_then(|mut port| {
                if line.rts == Rts::Cleared {
                    port.write_request_to_send(false)?;
                }
                Ok(port)
            });
        match opened {
            Ok(port) => Ok(Box::new(SystemSerialLink(port))),
            Err(error) => Err(open_error(port_name, &error)),
        }
    }
}

struct SystemSerialLink(Box<dyn serialport::SerialPort>);

impl Read for SystemSerialLink {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        self.0.read(buffer)
    }
}

impl Write for SystemSerialLink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl SerialLink for SystemSerialLink {
    fn set_break(&mut self) -> io::Result<()> {
        self.0.set_break().map_err(io::Error::from)
    }

    fn clear_break(&mut self) -> io::Result<()> {
        self.0.clear_break().map_err(io::Error::from)
    }
}

fn listed_ports() -> Result<Vec<UsbSerialDevice>, String> {
    let ports = serialport::available_ports().map_err(|error| error.to_string())?;
    let usb_ports = ports
        .into_iter()
        .filter_map(|port| match port.port_type {
            serialport::SerialPortType::UsbPort(usb) => Some(UsbSerialDevice {
                access_denied: access_denied(&port.port_name),
                port_name: port.port_name,
                vendor_id: usb.vid,
                product_id: usb.pid,
                product: usb.product,
                serial_number: usb.serial_number,
            }),
            _ => None,
        })
        .collect();
    Ok(usb_ports)
}

/// Linux gives `serialport` the product text and the serial number.
#[cfg(not(any(windows, target_os = "macos")))]
fn system_devices() -> Result<Vec<UsbSerialDevice>, String> {
    listed_ports()
}

/// macOS lists every port twice: `/dev/cu.*` to call out and `/dev/tty.*`, whose opening waits for a
/// carrier signal that no DMX interface gives.
#[cfg(target_os = "macos")]
fn system_devices() -> Result<Vec<UsbSerialDevice>, String> {
    let mut ports = listed_ports()?;
    ports.retain(|port| port.port_name.starts_with("/dev/cu."));
    Ok(ports)
}

/// Windows names a COM port after its driver (`USB Serial Port (COM3)`), so the product text comes
/// from the USB device, which `nusb` lists without opening it.
#[cfg(windows)]
fn system_devices() -> Result<Vec<UsbSerialDevice>, String> {
    use nusb::MaybeFuture;
    // Without the USB list no port would have its text, so this is an error and not an empty list.
    let usb_devices: Vec<UsbDeviceText> = nusb::list_devices()
        .wait()
        .map_err(|error| error.to_string())?
        .map(|device| UsbDeviceText {
            vendor_id: device.vendor_id(),
            product_id: device.product_id(),
            product: device.product_string().map(str::to_string),
            serial_number: device.serial_number().map(str::to_string),
        })
        .collect();
    Ok(com_ports_with_usb_text(listed_ports()?, &usb_devices))
}

/// What a USB device says about itself.
#[cfg(any(windows, test))]
#[derive(Clone, Debug, PartialEq, Eq)]
struct UsbDeviceText {
    vendor_id: u16,
    product_id: u16,
    product: Option<String>,
    serial_number: Option<String>,
}

/// FTDI's Windows driver appends the channel to the serial number of the COM port: `A60303S5`
/// becomes `A60303S5A`.
#[cfg(any(windows, test))]
const FTDI_FIRST_CHANNEL: char = 'A';

pub(super) const FTDI_VENDOR_ID: u16 = 0x0403;

/// Matches COM ports and USB devices by vendor id, product id and serial number. A port without a
/// match is left out. For a device without a serial number Windows makes one up, so there the ids
/// must do.
#[cfg(any(windows, test))]
fn com_ports_with_usb_text(
    com_ports: Vec<UsbSerialDevice>,
    usb_devices: &[UsbDeviceText],
) -> Vec<UsbSerialDevice> {
    com_ports
        .into_iter()
        .filter_map(|port| {
            let port_serial_number = port.serial_number.as_deref();
            let device = usb_devices.iter().find(|device| {
                let serial_number = device.serial_number.as_deref();
                device.vendor_id == port.vendor_id
                    && device.product_id == port.product_id
                    && if device.vendor_id == FTDI_VENDOR_ID {
                        serial_number.is_some()
                            && port_serial_number
                                .and_then(|number| number.strip_suffix(FTDI_FIRST_CHANNEL))
                                == serial_number
                    } else {
                        serial_number.is_none() || serial_number == port_serial_number
                    }
            })?;
            Some(UsbSerialDevice {
                product: device.product.clone(),
                serial_number: device.serial_number.clone(),
                ..port
            })
        })
        .collect()
}

#[cfg(target_os = "linux")]
fn open_error(port_name: &str, error: &serialport::Error) -> PortOpenError {
    open_error_by_file(port_name, error, std::path::Path::new(port_name).exists())
}

#[cfg(not(target_os = "linux"))]
fn open_error(port_name: &str, error: &serialport::Error) -> PortOpenError {
    let listed = serialport::available_ports()
        .unwrap_or_default()
        .iter()
        .any(|port| port.port_name == port_name);
    open_error_by_list(port_name, error, listed)
}

/// `serialport` says "no device" for a port that is gone and for one that another program holds.
/// Only the second still has its file.
#[cfg(target_os = "linux")]
fn open_error_by_file(
    port_name: &str,
    error: &serialport::Error,
    port_file_exists: bool,
) -> PortOpenError {
    let port_name = port_name.to_string();
    match error.kind() {
        serialport::ErrorKind::Io(io::ErrorKind::NotFound) => PortOpenError::NotFound { port_name },
        // The usual case until the udev rule is there.
        serialport::ErrorKind::Io(io::ErrorKind::PermissionDenied) => {
            PortOpenError::PermissionDenied
        }
        serialport::ErrorKind::NoDevice if port_file_exists => PortOpenError::InUse { port_name },
        serialport::ErrorKind::NoDevice => PortOpenError::NotFound { port_name },
        _ => PortOpenError::Other {
            port_name,
            reason: error.to_string(),
        },
    }
}

/// `serialport` says "no device" for a port that is gone and for one that another program holds. If
/// the system still lists it, it is held.
#[cfg(any(not(target_os = "linux"), test))]
fn open_error_by_list(port_name: &str, error: &serialport::Error, listed: bool) -> PortOpenError {
    let port_name = port_name.to_string();
    match error.kind() {
        serialport::ErrorKind::NoDevice
        | serialport::ErrorKind::Io(io::ErrorKind::NotFound | io::ErrorKind::PermissionDenied) => {
            if listed {
                PortOpenError::InUse { port_name }
            } else {
                PortOpenError::NotFound { port_name }
            }
        }
        _ => PortOpenError::Other {
            port_name,
            reason: error.to_string(),
        },
    }
}

/// Asks the system without opening the port, because opening would already talk to the device.
#[cfg(target_os = "linux")]
fn access_denied(port_name: &str) -> bool {
    use rustix::fs::{Access, access};
    matches!(
        access(port_name, Access::READ_OK | Access::WRITE_OK),
        Err(rustix::io::Errno::ACCESS)
    )
}

#[cfg(not(target_os = "linux"))]
fn access_denied(_port_name: &str) -> bool {
    false
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    /// Firmware 1.44, break and mark after break time, 40 frames per second.
    pub(crate) const WIDGET_PARAMETERS_ANSWER: [u8; 10] =
        [0x7E, 0x03, 0x05, 0x00, 0x2C, 0x01, 0x09, 0x01, 0x28, 0xE7];
    const WIDGET_PARAMETERS_REQUEST: [u8; 7] = [0x7E, 0x03, 0x02, 0x00, 0x00, 0x00, 0xE7];

    /// Simulated ports. Every one answers as a Pro unless told otherwise.
    #[derive(Clone)]
    pub(crate) struct TestPorts {
        state: Arc<Mutex<State>>,
    }

    struct State {
        devices: Vec<UsbSerialDevice>,
        /// Working ports that the list of the system leaves out.
        missing_from_list: Vec<String>,
        list_fails: bool,
        open_error: Option<PortOpenError>,
        answer: Vec<u8>,
        written: Vec<u8>,
        /// The number of bytes written before each break.
        breaks_after: Vec<usize>,
        opened: Vec<(String, LineSettings)>,
    }

    impl Default for TestPorts {
        fn default() -> Self {
            Self {
                state: Arc::new(Mutex::new(State {
                    devices: Vec::new(),
                    missing_from_list: Vec::new(),
                    list_fails: false,
                    open_error: None,
                    answer: WIDGET_PARAMETERS_ANSWER.to_vec(),
                    written: Vec::new(),
                    breaks_after: Vec::new(),
                    opened: Vec::new(),
                })),
            }
        }
    }

    impl TestPorts {
        pub(crate) fn plug(&self, port_name: &str, serial_number: &str) {
            self.plug_ftdi(port_name, "DMX USB PRO", serial_number);
        }

        pub(crate) fn plug_open_dmx(&self, port_name: &str, serial_number: &str) {
            self.plug_ftdi(port_name, "FT232R USB UART", serial_number);
        }

        fn plug_ftdi(&self, port_name: &str, product: &str, serial_number: &str) {
            self.plug_device(UsbSerialDevice {
                port_name: port_name.into(),
                vendor_id: 0x0403,
                product_id: 0x6001,
                product: Some(product.into()),
                serial_number: Some(serial_number.into()),
                access_denied: false,
            });
        }

        pub(crate) fn plug_device(&self, device: UsbSerialDevice) {
            self.state.lock().unwrap().devices.push(device);
        }

        pub(crate) fn unplug(&self, port_name: &str) {
            let mut state = self.state.lock().unwrap();
            state.devices.retain(|device| device.port_name != port_name);
        }

        /// The port itself works on.
        pub(crate) fn leave_out_of_list(&self, port_name: &str) {
            let mut state = self.state.lock().unwrap();
            state.missing_from_list.push(port_name.into());
        }

        pub(crate) fn fail_listing(&self, fails: bool) {
            self.state.lock().unwrap().list_fails = fails;
        }

        /// Whether the user has no access to any port.
        #[cfg(target_os = "linux")]
        pub(crate) fn deny_access(&self, denied: bool) {
            let mut state = self.state.lock().unwrap();
            state.open_error = denied.then_some(PortOpenError::PermissionDenied);
            for device in &mut state.devices {
                device.access_denied = denied;
            }
        }

        pub(crate) fn fail_opening_with(&self, error: Option<PortOpenError>) {
            self.state.lock().unwrap().open_error = error;
        }

        /// The answer to the widget parameters request.
        pub(crate) fn answer_with(&self, answer: &[u8]) {
            self.state.lock().unwrap().answer = answer.to_vec();
        }

        pub(crate) fn written(&self) -> Vec<u8> {
            self.state.lock().unwrap().written.clone()
        }

        pub(crate) fn forget_written(&self) {
            let mut state = self.state.lock().unwrap();
            state.written.clear();
            state.breaks_after.clear();
        }

        /// The number of bytes written when each break ended.
        pub(crate) fn breaks_after(&self) -> Vec<usize> {
            self.state.lock().unwrap().breaks_after.clone()
        }

        /// With the line settings.
        pub(crate) fn opened(&self) -> Vec<(String, LineSettings)> {
            self.state.lock().unwrap().opened.clone()
        }
    }

    impl UsbSerialPorts for TestPorts {
        fn list(&self) -> Result<Vec<UsbSerialDevice>, String> {
            let state = self.state.lock().unwrap();
            if state.list_fails {
                return Err("the system is busy".into());
            }
            let listed = state
                .devices
                .iter()
                .filter(|device| !state.missing_from_list.contains(&device.port_name))
                .cloned()
                .collect();
            Ok(listed)
        }

        fn open(
            &self,
            port_name: &str,
            line: LineSettings,
        ) -> Result<Box<dyn SerialLink>, PortOpenError> {
            let mut state = self.state.lock().unwrap();
            if let Some(error) = &state.open_error {
                return Err(error.clone());
            }
            if !state.devices.iter().any(|d| d.port_name == port_name) {
                return Err(PortOpenError::NotFound {
                    port_name: port_name.into(),
                });
            }
            state.opened.push((port_name.into(), line));
            Ok(Box::new(TestLink {
                state: Arc::clone(&self.state),
                port_name: port_name.into(),
                to_read: VecDeque::new(),
                in_break: false,
            }))
        }
    }

    struct TestLink {
        state: Arc<Mutex<State>>,
        port_name: String,
        to_read: VecDeque<u8>,
        in_break: bool,
    }

    impl TestLink {
        fn plugged(&self, state: &State) -> io::Result<()> {
            if state.devices.iter().any(|d| d.port_name == self.port_name) {
                Ok(())
            } else {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }
    }

    impl SerialLink for TestLink {
        fn set_break(&mut self) -> io::Result<()> {
            self.plugged(&self.state.lock().unwrap())?;
            self.in_break = true;
            Ok(())
        }

        fn clear_break(&mut self) -> io::Result<()> {
            let mut state = self.state.lock().unwrap();
            self.plugged(&state)?;
            assert!(self.in_break, "a break is cleared that was never set");
            self.in_break = false;
            let written = state.written.len();
            state.breaks_after.push(written);
            Ok(())
        }
    }

    impl Write for TestLink {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            let mut state = self.state.lock().unwrap();
            self.plugged(&state)?;
            assert!(!self.in_break, "bytes are written into a break");
            state.written.extend_from_slice(bytes);
            if bytes == WIDGET_PARAMETERS_REQUEST {
                self.to_read.extend(state.answer.iter());
            }
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Read for TestLink {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            match self.to_read.pop_front() {
                Some(byte) => {
                    buffer[0] = byte;
                    Ok(1)
                }
                None => {
                    // Like a real port after its timeout, only sooner.
                    std::thread::sleep(Duration::from_millis(1));
                    Err(io::ErrorKind::TimedOut.into())
                }
            }
        }
    }

    fn com_port(port_name: &str, product_id: u16, serial_number: &str) -> UsbSerialDevice {
        UsbSerialDevice {
            port_name: port_name.into(),
            vendor_id: 0x0403,
            product_id,
            // What Windows calls the port, not what the device says.
            product: Some(format!("USB Serial Port ({port_name})")),
            serial_number: Some(serial_number.into()),
            access_denied: false,
        }
    }

    fn usb_device(product_id: u16, product: &str, serial_number: Option<&str>) -> UsbDeviceText {
        UsbDeviceText {
            vendor_id: 0x0403,
            product_id,
            product: Some(product.into()),
            serial_number: serial_number.map(Into::into),
        }
    }

    #[test]
    fn on_windows_a_com_port_gets_product_text_and_serial_number_of_its_usb_device() {
        let devices = com_ports_with_usb_text(
            vec![
                com_port("COM3", 0x6001, "A60303S5A"),
                com_port("COM4", 0x6001, "EN213456A"),
            ],
            &[
                usb_device(0x6001, "DMX USB PRO", Some("EN213456")),
                usb_device(0x6001, "FT232R USB UART", Some("A60303S5")),
            ],
        );
        assert_eq!(
            devices,
            [
                UsbSerialDevice {
                    product: Some("FT232R USB UART".into()),
                    serial_number: Some("A60303S5".into()),
                    ..com_port("COM3", 0x6001, "")
                },
                UsbSerialDevice {
                    product: Some("DMX USB PRO".into()),
                    serial_number: Some("EN213456".into()),
                    ..com_port("COM4", 0x6001, "")
                },
            ]
        );
    }

    #[test]
    fn on_windows_a_com_port_without_its_usb_device_is_not_listed() {
        let usb_devices = [
            usb_device(0x6001, "FT232R USB UART", Some("A60303S5")),
            usb_device(0x6001, "FT232R USB UART", None),
        ];
        let listed =
            |port: UsbSerialDevice| !com_ports_with_usb_text(vec![port], &usb_devices).is_empty();
        assert!(listed(com_port("COM3", 0x6001, "A60303S5A")));
        // Not the bare number, not another channel, not another product id.
        assert!(!listed(com_port("COM3", 0x6001, "A60303S5")));
        assert!(!listed(com_port("COM3", 0x6001, "A60303S5B")));
        assert!(!listed(com_port("COM3", 0x6001, "A")));
        assert!(!listed(com_port("COM3", 0x6010, "A60303S5A")));
        let nameless = UsbSerialDevice {
            serial_number: None,
            ..com_port("COM3", 0x6001, "")
        };
        assert!(!listed(nameless));
    }

    /// A DMXking ultraDMX MAX and the first Eurolite use the driver of Windows, which adds no
    /// channel.
    #[test]
    fn on_windows_a_port_without_ftdi_is_matched_by_its_plain_serial_number_or_its_ids() {
        let max = UsbSerialDevice {
            vendor_id: 0x1FC9,
            ..com_port("COM5", 0x0094, "6A0012")
        };
        let eurolite = UsbSerialDevice {
            vendor_id: 0x04D8,
            // Made up by Windows.
            ..com_port("COM6", 0xFA63, "6")
        };
        let devices = com_ports_with_usb_text(
            vec![max.clone(), eurolite.clone()],
            &[
                UsbDeviceText {
                    vendor_id: 0x1FC9,
                    ..usb_device(0x0094, "ultraDMX MAX", Some("6A0012"))
                },
                UsbDeviceText {
                    vendor_id: 0x04D8,
                    ..usb_device(0xFA63, "Eurolite DMX512 Pro", None)
                },
            ],
        );
        assert_eq!(
            devices,
            [
                UsbSerialDevice {
                    product: Some("ultraDMX MAX".into()),
                    ..max
                },
                UsbSerialDevice {
                    product: Some("Eurolite DMX512 Pro".into()),
                    serial_number: None,
                    ..eurolite
                },
            ]
        );
    }

    fn no_device() -> serialport::Error {
        serialport::Error::new(serialport::ErrorKind::NoDevice, "Access is denied.")
    }

    #[test]
    fn on_windows_a_port_that_is_still_listed_but_does_not_open_is_in_use() {
        let in_use = PortOpenError::InUse {
            port_name: "COM3".into(),
        };
        assert_eq!(open_error_by_list("COM3", &no_device(), true), in_use);
        assert_eq!(in_use.to_string(), "COM3 is in use by another program.");
        let denied = serialport::Error::from(io::Error::from(io::ErrorKind::PermissionDenied));
        assert_eq!(open_error_by_list("COM3", &denied, true), in_use);
        // Unplugged between the look and the opening.
        assert_eq!(
            open_error_by_list("COM3", &no_device(), false),
            PortOpenError::NotFound {
                port_name: "COM3".into()
            }
        );
        let odd = serialport::Error::new(serialport::ErrorKind::InvalidInput, "bad line");
        assert_eq!(
            open_error_by_list("COM3", &odd, true),
            PortOpenError::Other {
                port_name: "COM3".into(),
                reason: "bad line".into()
            }
        );
    }

    #[test]
    #[cfg(target_os = "linux")]
    fn on_linux_a_port_whose_file_is_still_there_but_does_not_open_is_in_use() {
        let port = "/dev/ttyUSB0";
        assert_eq!(
            open_error_by_file(port, &no_device(), true),
            PortOpenError::InUse {
                port_name: port.into()
            }
        );
        assert_eq!(
            open_error_by_file(port, &no_device(), false),
            PortOpenError::NotFound {
                port_name: port.into()
            }
        );
        let denied = serialport::Error::from(io::Error::from(io::ErrorKind::PermissionDenied));
        assert_eq!(
            open_error_by_file(port, &denied, true),
            PortOpenError::PermissionDenied
        );
    }
}
