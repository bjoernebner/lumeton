//! The IMG Stageline DMX-1USB. Its own controller makes the DMX signal and repeats the last frame.
//! It is a raw USB device, reaches channels 1 to 510 and has no serial number, so one output sends
//! to every DMX-1USB plugged in. The protocol lives in the driver crate `img-dmx1usb`.

use super::dmx_driver::{DmxDriver, DmxDriverOpenError, DmxSendError, NextSend};
use super::same_universe::{InterfaceKind, SameUniverse, Sending};
#[cfg(windows)]
use super::winusb::locations_without_driver;
use img_dmx1usb::{CHANNELS, Dmx1Usb};
use lumeton_engine::dmx::DmxUniverse;
use std::ops::Range;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// While only channels 1 to 255 change: the driver sends only the half that changed, each in one
/// USB write.
const LOW_HALF_FRAMES_PER_SECOND: u8 = 57;
/// While channels above 255 change too: two writes per frame.
const BOTH_HALVES_FRAMES_PER_SECOND: u8 = 29;
/// Channels 256 to 510.
const HIGH_HALF: Range<usize> = CHANNELS / 2..CHANNELS;
/// How long the status keeps the lower rate after a change above channel 255, so it does not jump
/// back and forth.
const RATE_HOLD: Duration = Duration::from_secs(1);

/// A DMX-1USB that is plugged in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct PluggedDmx1Usb {
    /// Its socket, e.g. `bus 1 port 2`. Without a driver, the id Windows gives it in that socket.
    pub location: String,
    /// True only on Windows, because no other system needs a driver for it.
    pub lacks_driver: bool,
}

/// The interfaces of this computer; tests put in their own.
pub(super) trait Dmx1UsbInterfaces: Send + Sync {
    /// In a fixed order. Asks no device.
    fn list(&self) -> Result<Vec<PluggedDmx1Usb>, String>;

    /// Fails with `Disconnected` when the socket is empty and with `PermissionDenied` when the
    /// driver is missing. The interface starts dark, because the driver crate sends a frame of
    /// zeros first.
    fn open(&self, location: &str) -> Result<Box<dyn Dmx1UsbLink>, img_dmx1usb::Error>;
}

/// Dropping it closes the interface.
pub(super) trait Dmx1UsbLink: Send {
    /// Blocks until the device has taken the frame, up to about 40 ms.
    fn send(&mut self, channels: &[u8; CHANNELS]) -> Result<(), img_dmx1usb::Error>;
}

pub(super) struct SystemDmx1UsbInterfaces;

impl Dmx1UsbInterfaces for SystemDmx1UsbInterfaces {
    fn list(&self) -> Result<Vec<PluggedDmx1Usb>, String> {
        let with_driver = img_dmx1usb::list().map_err(|error| error.to_string())?;
        let mut plugged: Vec<PluggedDmx1Usb> = with_driver
            .iter()
            .map(|device| PluggedDmx1Usb {
                location: device.location(),
                lacks_driver: false,
            })
            .chain(
                locations_without_driver()
                    .into_iter()
                    .map(|location| PluggedDmx1Usb {
                        location,
                        lacks_driver: true,
                    }),
            )
            .collect();
        // The order of the system varies, and a change of order would look like news.
        plugged.sort();
        Ok(plugged)
    }

    fn open(&self, location: &str) -> Result<Box<dyn Dmx1UsbLink>, img_dmx1usb::Error> {
        let devices = img_dmx1usb::list()?;
        let device = devices
            .iter()
            .find(|device| device.location() == location)
            .ok_or_else(|| {
                if locations_without_driver().iter().any(|id| id == location) {
                    img_dmx1usb::Error::PermissionDenied
                } else {
                    img_dmx1usb::Error::Disconnected
                }
            })?;
        Ok(Box::new(Dmx1Usb::open(device)?))
    }
}

/// Only Windows needs a driver for it.
#[cfg(not(windows))]
fn locations_without_driver() -> Vec<String> {
    Vec::new()
}

impl Dmx1UsbLink for Dmx1Usb {
    fn send(&mut self, channels: &[u8; CHANNELS]) -> Result<(), img_dmx1usb::Error> {
        Dmx1Usb::send(self, channels)
    }
}

/// The interface cannot reach 511 and 512.
fn write_reachable_channels(channels: &mut [u8; CHANNELS], universe: &DmxUniverse) {
    channels.copy_from_slice(&universe.bytes()[..CHANNELS]);
}

/// Every DMX-1USB plugged in.
pub(super) fn open_all(
    devices: Arc<dyn Dmx1UsbInterfaces>,
    sockets: &[String],
) -> Result<SameUniverse, DmxDriverOpenError> {
    let kind = InterfaceKind {
        open: Box::new(move |socket| {
            Ok(Box::new(ImgStagelineDmx1Usb {
                link: devices.open(socket)?,
                channels: [0; CHANNELS],
                high_half_changed_at: None,
            }))
        }),
        sending: Sending::OneAfterTheOther,
    };
    SameUniverse::open(kind, sockets)
}

struct ImgStagelineDmx1Usb {
    link: Box<dyn Dmx1UsbLink>,
    /// The frame sent last, all zeros at first, as the driver sent it.
    channels: [u8; CHANNELS],
    high_half_changed_at: Option<Instant>,
}

impl DmxDriver for ImgStagelineDmx1Usb {
    fn frames_per_second(&self) -> u8 {
        let high_half_changing = self
            .high_half_changed_at
            .is_some_and(|changed_at| changed_at.elapsed() < RATE_HOLD);
        if high_half_changing {
            BOTH_HALVES_FRAMES_PER_SECOND
        } else {
            LOW_HALF_FRAMES_PER_SECOND
        }
    }

    fn next_send(&self) -> NextSend {
        NextSend::WithEachNewFrame
    }

    fn send(&mut self, universe: &DmxUniverse) -> Result<(), DmxSendError> {
        if self.channels[HIGH_HALF] != universe.bytes()[HIGH_HALF] {
            self.high_half_changed_at = Some(Instant::now());
        }
        write_reachable_channels(&mut self.channels, universe);
        Ok(self.link.send(&self.channels)?)
    }

    /// The interface would repeat its last frame forever, so it gets a frame of zeros.
    fn close(mut self: Box<Self>) {
        let _ = self.link.send(&[0; CHANNELS]);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use lumeton_engine::dmx::DmxAddress;
    use std::sync::Mutex;

    pub(crate) fn plugged(location: &str) -> PluggedDmx1Usb {
        PluggedDmx1Usb {
            location: location.into(),
            lacks_driver: false,
        }
    }

    /// Simulated interfaces. A test plugs them in, lets them hang and reads the frames each took.
    #[derive(Clone, Default)]
    pub(crate) struct TestDmx1Usb {
        state: Arc<Mutex<State>>,
    }

    #[derive(Default)]
    struct State {
        plugged: Vec<PluggedDmx1Usb>,
        /// Interfaces whose firmware hangs.
        hanging: Vec<String>,
        access_denied: bool,
        /// Per interface ever opened: its location and every frame.
        sent: Vec<(String, Vec<[u8; CHANNELS]>)>,
    }

    impl TestDmx1Usb {
        pub(crate) fn plug(&self, location: &str) {
            self.state.lock().unwrap().plugged.push(plugged(location));
        }

        pub(crate) fn plug_without_driver(&self, location: &str) {
            self.state.lock().unwrap().plugged.push(PluggedDmx1Usb {
                lacks_driver: true,
                ..plugged(location)
            });
        }

        pub(crate) fn unplug(&self, location: &str) {
            let mut state = self.state.lock().unwrap();
            state.plugged.retain(|plugged| plugged.location != location);
        }

        /// Every write times out while the firmware hangs.
        pub(crate) fn hang(&self, location: &str, hanging: bool) {
            let mut state = self.state.lock().unwrap();
            state.hanging.retain(|hanging| hanging != location);
            if hanging {
                state.hanging.push(location.into());
            }
        }

        /// Whether the user has no access to any DMX-1USB.
        pub(crate) fn deny_access(&self, denied: bool) {
            self.state.lock().unwrap().access_denied = denied;
        }

        /// In the order they were opened.
        pub(crate) fn sent(&self) -> Vec<(String, Vec<[u8; CHANNELS]>)> {
            self.state.lock().unwrap().sent.clone()
        }
    }

    impl Dmx1UsbInterfaces for TestDmx1Usb {
        fn list(&self) -> Result<Vec<PluggedDmx1Usb>, String> {
            Ok(self.state.lock().unwrap().plugged.clone())
        }

        fn open(&self, location: &str) -> Result<Box<dyn Dmx1UsbLink>, img_dmx1usb::Error> {
            let mut state = self.state.lock().unwrap();
            let plugged = state.plugged.iter().find(|p| p.location == location);
            let lacks_driver = plugged.is_some_and(|plugged| plugged.lacks_driver);
            if state.access_denied || lacks_driver {
                return Err(img_dmx1usb::Error::PermissionDenied);
            }
            if plugged.is_none() {
                return Err(img_dmx1usb::Error::Disconnected);
            }
            if state.hanging.iter().any(|hanging| hanging == location) {
                return Err(img_dmx1usb::Error::NotResponding);
            }
            state.sent.push((location.into(), vec![[0; CHANNELS]]));
            Ok(Box::new(TestLink {
                state: Arc::clone(&self.state),
                location: location.into(),
                index: state.sent.len() - 1,
            }))
        }
    }

    struct TestLink {
        state: Arc<Mutex<State>>,
        location: String,
        index: usize,
    }

    impl Dmx1UsbLink for TestLink {
        fn send(&mut self, channels: &[u8; CHANNELS]) -> Result<(), img_dmx1usb::Error> {
            let mut state = self.state.lock().unwrap();
            if !state.plugged.contains(&plugged(&self.location)) {
                return Err(img_dmx1usb::Error::Disconnected);
            }
            if state.hanging.contains(&self.location) {
                return Err(img_dmx1usb::Error::NotResponding);
            }
            state.sent[self.index].1.push(*channels);
            Ok(())
        }
    }

    pub(crate) fn universe_with(channels: &[(u16, u8)]) -> DmxUniverse {
        let mut universe = DmxUniverse::new();
        for (channel, byte) in channels {
            let address = DmxAddress::FIRST.offset(usize::from(channel - 1)).unwrap();
            universe.write_u8(address, *byte);
        }
        universe
    }

    #[test]
    fn the_interface_gets_channels_1_to_510_and_511_and_512_stay_behind() {
        let mut channels = [0; CHANNELS];
        write_reachable_channels(
            &mut channels,
            &universe_with(&[(1, 1), (510, 2), (511, 3), (512, 4)]),
        );
        assert_eq!(channels[0], 1);
        assert_eq!(channels[509], 2);
        assert_eq!(channels.iter().map(|&byte| u32::from(byte)).sum::<u32>(), 3);
    }
}
