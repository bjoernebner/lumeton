//! Finds the USB DMX interfaces. It has a thread of its own, because reading the system's list can
//! take milliseconds that an output thread does not have.

use super::UsbDevices;
use super::art_net_discovery::ArtNetNodeLocation;
use super::img_stageline_dmx1usb::PluggedDmx1Usb;
use super::usb_serial_ports::{FTDI_VENDOR_ID, UsbSerialDevice};
use crate::host_log::{Area, spawn_or_log};
use lumeton_engine::prefs::DmxOutput;
use lumeton_engine::protocol::ArtNetPortView;
use std::thread;
use std::time::Duration;

const SCAN_INTERVAL: Duration = Duration::from_secs(1);

/// Many interfaces use FTDI's USB to serial converter and its ids. A Pro says so in its product
/// text; an Open DMX USB and a Eurolite MK2 report only the converter.
const FT232_PRODUCT_ID: u16 = 0x6001;
/// The interfaces of DMXking speak the language of the Pro. They carry one of the two texts.
const PRO_PRODUCT_TEXTS: [&str; 2] = ["DMX USB PRO", "ULTRADMX"];

const DMXIS_PRODUCT_TEXT: &str = "DMXIS";

/// The MAX series of DMXking: vendor and product id. The boards of the chip's maker have the same,
/// so the product text must name DMX, too.
const DMXKING_MAX_IDS: (u16, u16) = (0x1FC9, 0x0094);
const DMXKING_MAX_PRODUCT_TEXT: &str = "DMX";

/// What a DMXking calls itself, unless it carries the text of the Pro.
const DMXKING_PRODUCT_TEXTS: [&str; 2] = ["ULTRADMX", "EDMX"];

const EUROLITE_USB_DMX512_PRO_IDS: (u16, u16) = (0x04D8, 0xFA63);

/// Where a plugged-in output is now. It changes with the socket.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DeviceLocation {
    /// `/dev/ttyUSB0` or `COM3`, for example.
    SerialPort(String),
    /// Every interface of a kind without serial numbers, because one output sends to all of them:
    /// serial ports, or sockets as [`PluggedDmx1Usb`] names them.
    Several(Vec<String>),
    ArtNetNode(ArtNetNodeLocation),
}

impl std::fmt::Display for DeviceLocation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SerialPort(port_name) => f.write_str(port_name),
            Self::Several(places) => f.write_str(&places.join(", ")),
            Self::ArtNetNode(location) => write!(f, "the Art-Net node at {}", location.node),
        }
    }
}

/// An interface Lumeton can send to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FoundDmxOutput {
    pub output: DmxOutput,
    pub location: DeviceLocation,
    /// `None` if only opening the device tells.
    pub usb_access_denied: Option<bool>,
    /// The product text of a DMXking that gives its model, e.g. `ultraDMX MAX`.
    pub dmxking_product: Option<String>,
    /// `None` for a USB interface.
    pub art_net: Option<ArtNetPortView>,
}

/// The result of one look at the USB ports, or one round of Art-Net polls.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct DmxOutputScan {
    pub found: Vec<FoundDmxOutput>,
    /// Why an interface is not offered, one sentence each.
    pub unusable: Vec<String>,
}

/// Looks every second and calls `report` whenever the result changes.
pub(super) fn spawn(
    devices: UsbDevices,
    mut discovery: Discovery,
    report: impl Fn(DmxOutputScan) + Send + 'static,
) {
    let cannot = "USB DMX interfaces cannot be looked for";
    spawn_or_log(Area::Dmx, "usb discovery", cannot, move || {
        loop {
            if let Some(scan) = discovery.look_at(&devices) {
                report(scan);
            }
            thread::sleep(SCAN_INTERVAL);
        }
    });
}

#[derive(Default)]
pub(super) struct Discovery {
    /// `None` before the first look.
    port_names_seen: Option<Vec<String>>,
    /// From the last list that the system gave.
    serial_ports: Vec<UsbSerialDevice>,
    dmx1usb: Vec<PluggedDmx1Usb>,
    last_scan: Option<DmxOutputScan>,
}

impl Discovery {
    /// `None` if nothing changed. If the system cannot give a list, the interfaces of that kind
    /// stay as they were, and Settings says why.
    pub(super) fn look_at(&mut self, devices: &UsbDevices) -> Option<DmxOutputScan> {
        let mut unlisted = Vec::new();
        match devices.serial_ports.list() {
            Ok(found) => self.serial_ports = found,
            Err(reason) => {
                unlisted.push(format!(
                    "Lumeton cannot list the USB serial ports: {reason}"
                ));
            }
        }
        match devices.dmx1usb.list() {
            Ok(found) => self.dmx1usb = found,
            Err(reason) => {
                unlisted.push(format!(
                    "Lumeton cannot list the DMX-1USB interfaces: {reason}"
                ));
            }
        }
        let seen = &mut self.port_names_seen;
        let mut scan = settled_scan(seen, &self.serial_ports, &self.dmx1usb);
        scan.unusable.extend(unlisted);
        self.news(scan)
    }

    /// [`Self::look_at`] with given lists.
    #[cfg(test)]
    pub(super) fn look(
        &mut self,
        devices: &[UsbSerialDevice],
        dmx1usb: &[PluggedDmx1Usb],
    ) -> Option<DmxOutputScan> {
        let scan = settled_scan(&mut self.port_names_seen, devices, dmx1usb);
        self.news(scan)
    }

    /// `None` if it is like the last one.
    fn news(&mut self, scan: DmxOutputScan) -> Option<DmxOutputScan> {
        if self.last_scan.as_ref() == Some(&scan) {
            return None;
        }
        self.last_scan = Some(scan.clone());
        Some(scan)
    }
}

/// A new port without access waits for one more look, because the system creates the port first and
/// grants access a moment later. At the first look no port is new.
fn settled_scan(
    port_names_seen: &mut Option<Vec<String>>,
    devices: &[UsbSerialDevice],
    dmx1usb: &[PluggedDmx1Usb],
) -> DmxOutputScan {
    let settled: Vec<&UsbSerialDevice> = devices
        .iter()
        .filter(|device| {
            !device.access_denied
                || port_names_seen
                    .as_ref()
                    .is_none_or(|seen| seen.contains(&device.port_name))
        })
        .collect();
    *port_names_seen = Some(devices.iter().map(|d| d.port_name.clone()).collect());
    scan(&settled, dmx1usb)
}

fn scan(devices: &[&UsbSerialDevice], dmx1usb: &[PluggedDmx1Usb]) -> DmxOutputScan {
    let mut scan = DmxOutputScan::default();
    let mut eurolites = Vec::new();
    for device in devices {
        let serial_number = device.serial_number.clone().unwrap_or_default();
        let output = match DmxInterfaceKind::of(device) {
            Some(DmxInterfaceKind::EnttecDmxUsbPro) => DmxOutput::EnttecDmxUsbPro { serial_number },
            Some(DmxInterfaceKind::EnttecDmxis) => DmxOutput::EnttecDmxis { serial_number },
            Some(DmxInterfaceKind::UsbConverter) => DmxOutput::UsbConverter { serial_number },
            Some(DmxInterfaceKind::EuroliteUsbDmx512Pro) => {
                eurolites.push(*device);
                continue;
            }
            None => continue,
        };
        let port_name = &device.port_name;
        if device.serial_number.as_deref().is_none_or(str::is_empty) {
            scan.unusable.push(format!(
                "{} on {port_name} has no serial number, so Lumeton cannot tell it from others and does not offer it.",
                output.usb_name().unwrap_or_default()
            ));
            continue;
        }
        if scan.found.iter().any(|found| found.output == output) {
            scan.unusable.push(format!(
                "{output} on {port_name} has the same serial number as another device, so Lumeton does not offer it."
            ));
            continue;
        }
        scan.found.push(FoundDmxOutput {
            output,
            location: DeviceLocation::SerialPort(port_name.clone()),
            usb_access_denied: Some(device.access_denied),
            dmxking_product: dmxking_product(device),
            art_net: None,
        });
    }
    // Interfaces without a serial number are one output together.
    if !eurolites.is_empty() {
        let port_names = eurolites.iter().map(|device| device.port_name.clone());
        scan.found.push(FoundDmxOutput {
            output: DmxOutput::EuroliteUsbDmx512Pro {},
            location: DeviceLocation::Several(port_names.collect()),
            usb_access_denied: Some(eurolites.iter().any(|device| device.access_denied)),
            dmxking_product: None,
            art_net: None,
        });
    }
    if !dmx1usb.is_empty() {
        let sockets = dmx1usb.iter().map(|plugged| plugged.location.clone());
        scan.found.push(FoundDmxOutput {
            output: DmxOutput::ImgStagelineDmx1Usb {},
            location: DeviceLocation::Several(sockets.collect()),
            usb_access_denied: dmx1usb
                .iter()
                .any(|plugged| plugged.lacks_driver)
                .then_some(true),
            dmxking_product: None,
            art_net: None,
        });
    }
    scan
}

/// `None` for a text such as `DMX USB PRO`, which an Enttec carries, too.
fn dmxking_product(device: &UsbSerialDevice) -> Option<String> {
    let product = device.product.as_deref()?;
    let upper_case = product.to_uppercase();
    (DMXKING_PRODUCT_TEXTS.iter())
        .any(|text| upper_case.contains(text))
        .then(|| product.to_string())
}

#[derive(Clone, Copy)]
enum DmxInterfaceKind {
    EnttecDmxUsbPro,
    EnttecDmxis,
    UsbConverter,
    EuroliteUsbDmx512Pro,
}

impl DmxInterfaceKind {
    /// Other devices, such as a modem or an Arduino, are never touched. FTDI's converter that is no
    /// Pro may be anything, so it is only opened once the user said what it is and gave it a
    /// universe.
    fn of(device: &UsbSerialDevice) -> Option<Self> {
        let product = device.product.as_deref().unwrap_or_default().to_uppercase();
        match (device.vendor_id, device.product_id) {
            (FTDI_VENDOR_ID, FT232_PRODUCT_ID) => {
                let says_pro = PRO_PRODUCT_TEXTS.iter().any(|text| product.contains(text));
                Some(if says_pro {
                    Self::EnttecDmxUsbPro
                } else if product.contains(DMXIS_PRODUCT_TEXT) {
                    Self::EnttecDmxis
                } else {
                    Self::UsbConverter
                })
            }
            DMXKING_MAX_IDS if product.contains(DMXKING_MAX_PRODUCT_TEXT) => {
                Some(Self::EnttecDmxUsbPro)
            }
            EUROLITE_USB_DMX512_PRO_IDS => Some(Self::EuroliteUsbDmx512Pro),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::img_stageline_dmx1usb::tests::plugged;
    use super::*;

    fn device(port_name: &str, product: &str, serial_number: Option<&str>) -> UsbSerialDevice {
        UsbSerialDevice {
            port_name: port_name.into(),
            vendor_id: FTDI_VENDOR_ID,
            product_id: FT232_PRODUCT_ID,
            product: Some(product.into()),
            serial_number: serial_number.map(Into::into),
            access_denied: false,
        }
    }

    fn ultra_dmx_max(port_name: &str, product: &str) -> UsbSerialDevice {
        UsbSerialDevice {
            vendor_id: 0x1FC9,
            product_id: 0x0094,
            ..device(port_name, product, Some("6A0012"))
        }
    }

    fn pro(serial_number: &str) -> DmxOutput {
        DmxOutput::EnttecDmxUsbPro {
            serial_number: serial_number.into(),
        }
    }

    fn converter(serial_number: &str) -> DmxOutput {
        DmxOutput::UsbConverter {
            serial_number: serial_number.into(),
        }
    }

    fn found(output: DmxOutput, port_name: &str) -> FoundDmxOutput {
        FoundDmxOutput {
            output,
            location: DeviceLocation::SerialPort(port_name.into()),
            usb_access_denied: Some(false),
            dmxking_product: None,
            art_net: None,
        }
    }

    #[test]
    fn a_pro_a_dmxking_and_a_dmxis_are_known_by_their_product_text_and_any_other_ftdi_converter_is_left_open()
     {
        let scan = Discovery::default()
            .look(
                &[
                    device("/dev/ttyUSB0", "FT232R USB UART", Some("A60303S5")),
                    device("/dev/ttyUSB1", "DMX USB PRO", Some("EN213456")),
                    device("/dev/ttyUSB2", "DMX USB PRO Mk2", Some("EN300001")),
                    device("/dev/ttyUSB4", "ultraDMX Micro", Some("6AX2VATM")),
                    ultra_dmx_max("/dev/ttyACM0", "ultraDMX MAX"),
                    device("/dev/ttyUSB5", "DMXIS", Some("ENVWI8T1")),
                    // A converter without a product text.
                    UsbSerialDevice {
                        product: None,
                        ..device("/dev/ttyUSB3", "", Some("A50285BI"))
                    },
                ],
                &[],
            )
            .unwrap();
        let dmxking = |serial_number: &str, port_name: &str, product: &str| FoundDmxOutput {
            dmxking_product: Some(product.into()),
            ..found(pro(serial_number), port_name)
        };
        let dmxis = DmxOutput::EnttecDmxis {
            serial_number: "ENVWI8T1".into(),
        };
        assert_eq!(
            scan.found,
            [
                found(converter("A60303S5"), "/dev/ttyUSB0"),
                found(pro("EN213456"), "/dev/ttyUSB1"),
                found(pro("EN300001"), "/dev/ttyUSB2"),
                dmxking("6AX2VATM", "/dev/ttyUSB4", "ultraDMX Micro"),
                dmxking("6A0012", "/dev/ttyACM0", "ultraDMX MAX"),
                found(dmxis, "/dev/ttyUSB5"),
                found(converter("A50285BI"), "/dev/ttyUSB3"),
            ]
        );
        assert!(scan.unusable.is_empty());
    }

    /// An LTE modem (Dell DW5811e) with three serial ports beside the Open DMX USB. It must never
    /// be offered or opened.
    #[test]
    fn a_modem_with_serial_ports_is_no_dmx_interface() {
        let modem_port = |port_name: &str| UsbSerialDevice {
            vendor_id: 0x413C,
            product_id: 0x81B6,
            ..device(
                port_name,
                "DW5811e Snapdragon X7 LTE",
                Some("LF74963832041022"),
            )
        };
        let scan = Discovery::default()
            .look(
                &[
                    modem_port("/dev/ttyUSB0"),
                    modem_port("/dev/ttyUSB1"),
                    modem_port("/dev/ttyUSB2"),
                    device("/dev/ttyUSB3", "FT232R USB UART", Some("A60303S5")),
                    // Another device with FTDI's vendor id.
                    UsbSerialDevice {
                        product_id: 0x6010,
                        ..device("/dev/ttyUSB4", "Dual RS232", Some("FT1ABCDE"))
                    },
                    // A board with the chip of the ultraDMX MAX.
                    ultra_dmx_max("/dev/ttyACM0", "MCU VIRTUAL COM DEMO"),
                    // A product text alone makes no DMX interface.
                    UsbSerialDevice {
                        vendor_id: 0x413C,
                        ..device("/dev/ttyUSB5", "DMX USB PRO", Some("EN213456"))
                    },
                ],
                &[],
            )
            .unwrap();
        assert_eq!(scan.found, [found(converter("A60303S5"), "/dev/ttyUSB3")]);
        // Not even a sentence about them.
        assert!(scan.unusable.is_empty());
    }

    #[test]
    fn an_interface_without_a_serial_number_of_its_own_is_not_offered_and_says_why() {
        let scan = Discovery::default()
            .look(
                &[
                    device("/dev/ttyUSB0", "DMX USB PRO", None),
                    device("/dev/ttyUSB1", "DMX USB PRO", Some("")),
                    device("/dev/ttyUSB2", "DMX USB PRO", Some("EN213456")),
                    device("/dev/ttyUSB3", "DMX USB PRO", Some("EN213456")),
                    device("/dev/ttyUSB4", "FT232R USB UART", None),
                    // The same serial number on a Pro is no clash.
                    device("/dev/ttyUSB5", "FT232R USB UART", Some("EN213456")),
                    device("/dev/ttyUSB6", "FT232R USB UART", Some("EN213456")),
                ],
                &[],
            )
            .unwrap();
        assert_eq!(scan.found.len(), 2);
        assert_eq!(
            scan.unusable,
            [
                "Enttec DMX USB Pro or DMXking on /dev/ttyUSB0 has no serial number, so Lumeton cannot tell it from others and does not offer it.",
                "Enttec DMX USB Pro or DMXking on /dev/ttyUSB1 has no serial number, so Lumeton cannot tell it from others and does not offer it.",
                "Enttec DMX USB Pro or DMXking EN213456 on /dev/ttyUSB3 has the same serial number as another device, so Lumeton does not offer it.",
                "USB interface on /dev/ttyUSB4 has no serial number, so Lumeton cannot tell it from others and does not offer it.",
                "USB interface EN213456 on /dev/ttyUSB6 has the same serial number as another device, so Lumeton does not offer it.",
            ]
        );
    }

    #[test]
    fn every_first_eurolite_plugged_in_is_one_output() {
        let eurolite = |port_name: &str, access_denied: bool| UsbSerialDevice {
            vendor_id: 0x04D8,
            product_id: 0xFA63,
            access_denied,
            ..device(port_name, "Eurolite DMX512 Pro", None)
        };
        let scan = Discovery::default()
            .look(
                &[
                    eurolite("/dev/ttyACM0", false),
                    eurolite("/dev/ttyACM1", true),
                ],
                &[],
            )
            .unwrap();
        assert_eq!(
            scan.found,
            [FoundDmxOutput {
                location: DeviceLocation::Several(vec![
                    "/dev/ttyACM0".into(),
                    "/dev/ttyACM1".into()
                ]),
                usb_access_denied: Some(true),
                ..found(DmxOutput::EuroliteUsbDmx512Pro {}, "")
            }]
        );
        assert!(scan.unusable.is_empty());
    }

    #[test]
    fn a_look_reports_only_what_differs_from_the_last_one() {
        let mut discovery = Discovery::default();
        assert_eq!(discovery.look(&[], &[]), Some(DmxOutputScan::default()));
        assert_eq!(discovery.look(&[], &[]), None);
        let plugged = [device("/dev/ttyUSB0", "DMX USB PRO", Some("EN213456"))];
        assert_eq!(discovery.look(&plugged, &[]).unwrap().found.len(), 1);
        assert_eq!(discovery.look(&plugged, &[]), None);
        // The same device in another socket has another port name.
        let moved = [device("/dev/ttyUSB1", "DMX USB PRO", Some("EN213456"))];
        assert_eq!(
            discovery.look(&moved, &[]).unwrap().found[0].location,
            DeviceLocation::SerialPort("/dev/ttyUSB1".into())
        );
        assert_eq!(discovery.look(&[], &[]), Some(DmxOutputScan::default()));
    }

    /// One more DMX-1USB, or one in another socket, is news for the output.
    #[test]
    fn every_dmx1usb_plugged_in_is_the_one_img_output() {
        let mut discovery = Discovery::default();
        let pro = [device("/dev/ttyUSB0", "DMX USB PRO", Some("EN213456"))];
        let img = |sockets: &[&str]| FoundDmxOutput {
            output: DmxOutput::ImgStagelineDmx1Usb {},
            location: DeviceLocation::Several(
                sockets.iter().map(|socket| socket.to_string()).collect(),
            ),
            usb_access_denied: None,
            dmxking_product: None,
            art_net: None,
        };
        let one = [plugged("bus 1 port 2")];
        let scan = discovery.look(&pro, &one).unwrap();
        assert_eq!(
            scan.found,
            [
                found(self::pro("EN213456"), "/dev/ttyUSB0"),
                img(&["bus 1 port 2"])
            ]
        );
        assert!(scan.unusable.is_empty());
        assert_eq!(discovery.look(&pro, &one), None);

        let two = [plugged("bus 1 port 2"), plugged("bus 3 port 1")];
        let scan = discovery.look(&[], &two).unwrap();
        assert_eq!(scan.found, [img(&["bus 1 port 2", "bus 3 port 1"])]);
        let moved = [plugged("bus 3 port 4")];
        let scan = discovery.look(&[], &moved).unwrap();
        assert_eq!(scan.found, [img(&["bus 3 port 4"])]);
        assert_eq!(discovery.look(&[], &[]), Some(DmxOutputScan::default()));
    }

    #[test]
    fn a_port_that_just_appeared_without_access_waits_one_look() {
        let mut discovery = Discovery::default();
        discovery.look(&[], &[]);
        let locked = [UsbSerialDevice {
            access_denied: true,
            ..device("/dev/ttyUSB0", "DMX USB PRO", Some("EN213456"))
        }];
        // The system has not granted access yet; usually it does a moment later.
        assert_eq!(discovery.look(&locked, &[]), None);
        let scan = discovery.look(&locked, &[]).unwrap();
        assert_eq!(scan.found[0].usb_access_denied, Some(true));
    }

    #[test]
    fn a_port_without_access_that_is_there_at_the_first_look_is_offered_at_once() {
        let locked = [UsbSerialDevice {
            access_denied: true,
            ..device("/dev/ttyUSB0", "DMX USB PRO", Some("EN213456"))
        }];
        let scan = Discovery::default().look(&locked, &[]).unwrap();
        assert_eq!(scan.found[0].usb_access_denied, Some(true));
    }
}
