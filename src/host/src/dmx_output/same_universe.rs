//! Several interfaces of one kind that no serial number tells apart. They are one output, so all get
//! the same universe. One that fails is opened again while the others go on.

use super::discovery::DeviceLocation;
use super::dmx_driver::{DmxDriver, DmxDriverOpenError, DmxFailure, DmxSendError, NextSend};
use super::output_thread::RETRY_INTERVAL;
use crate::host_log::{Area, spawn_or_log};
use lumeton_engine::dmx::DmxUniverse;
use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::Duration;

type OpenedInterface = Result<Box<dyn DmxDriver>, DmxDriverOpenError>;

/// How the interfaces of a kind share the time of the output thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Sending {
    /// Each send blocks until the interface has the frame, so two interfaces halve the rate.
    OneAfterTheOther,
    /// A send returns at once.
    SideBySide,
}

pub(super) struct InterfaceKind {
    /// Opens the interface at a place.
    pub open: Box<dyn Fn(&str) -> OpenedInterface + Send + Sync>,
    pub sending: Sending,
}

struct Interface {
    location: String,
    state: InterfaceState,
}

enum InterfaceState {
    Open(Box<dyn DmxDriver>),
    Reopening(Reopening),
}

impl Interface {
    fn driver(&self) -> Option<&dyn DmxDriver> {
        match &self.state {
            InterfaceState::Open(driver) => Some(driver.as_ref()),
            InterfaceState::Reopening(_) => None,
        }
    }
}

/// Opens a failing interface again on a thread of its own, because opening one that hangs can block
/// for a second. Dropping this ends the tries.
struct Reopening {
    /// From the latest try. `None` for one just plugged in.
    failure: Option<DmxFailure>,
    tries: Receiver<OpenedInterface>,
    stopped: Arc<AtomicBool>,
}

impl Reopening {
    /// The first try comes after `delay`, then one every [`RETRY_INTERVAL`].
    fn start(
        kind: &Arc<InterfaceKind>,
        location: &str,
        failure: Option<DmxFailure>,
        delay: Duration,
    ) -> Self {
        let (report, tries) = mpsc::channel();
        let stopped = Arc::new(AtomicBool::new(false));
        let kind = Arc::clone(kind);
        let location = location.to_owned();
        let stop = Arc::clone(&stopped);
        let name = format!("dmx reopen {location}");
        let cannot = "A DMX interface cannot be opened again";
        spawn_or_log(Area::Dmx, name, cannot, move || {
            thread::sleep(delay);
            while !stop.load(Ordering::Relaxed) {
                let tried = (kind.open)(&location);
                let opened = tried.is_ok();
                // Nobody listens once the output is gone. An interface that was just opened is
                // dropped and stays dark.
                if report.send(tried).is_err() || opened {
                    return;
                }
                thread::sleep(RETRY_INTERVAL);
            }
        });
        Self {
            failure,
            tries,
            stopped,
        }
    }

    /// `None` until a try has worked. A failed one only renews the reason.
    fn opened(&mut self) -> Option<Box<dyn DmxDriver>> {
        while let Ok(tried) = self.tries.try_recv() {
            match tried {
                Ok(driver) => return Some(driver),
                Err(error) => self.failure = Some(DmxFailure::Open(error)),
            }
        }
        None
    }
}

impl Drop for Reopening {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
    }
}

pub(super) struct SameUniverse {
    kind: Arc<InterfaceKind>,
    interfaces: Vec<Interface>,
}

impl SameUniverse {
    /// Fails only when none opens, with the reason of the first. Without any place it fails as
    /// unplugged.
    pub(super) fn open(
        kind: InterfaceKind,
        locations: &[String],
    ) -> Result<Self, DmxDriverOpenError> {
        let mut tried: Vec<_> = locations
            .iter()
            .map(|location| (location, (kind.open)(location)))
            .collect();
        if !tried.iter().any(|(_, opened)| opened.is_ok()) {
            return Err(match tried.drain(..).next() {
                Some((_, Err(error))) => error,
                _ => DmxDriverOpenError::NothingPluggedIn,
            });
        }
        let kind = Arc::new(kind);
        let interfaces = tried
            .into_iter()
            .map(|(location, opened)| Interface {
                location: location.clone(),
                state: match opened {
                    Ok(driver) => InterfaceState::Open(driver),
                    Err(error) => InterfaceState::Reopening(Reopening::start(
                        &kind,
                        location,
                        Some(DmxFailure::Open(error)),
                        RETRY_INTERVAL,
                    )),
                },
            })
            .collect();
        Ok(Self { kind, interfaces })
    }

    fn drivers(&self) -> impl DoubleEndedIterator<Item = &dyn DmxDriver> {
        self.interfaces.iter().filter_map(Interface::driver)
    }
}

impl DmxDriver for SameUniverse {
    fn frames_per_second(&self) -> u8 {
        let slowest = self
            .drivers()
            .map(DmxDriver::frames_per_second)
            .min()
            .unwrap_or(0);
        match self.kind.sending {
            Sending::SideBySide => slowest,
            Sending::OneAfterTheOther => {
                slowest
                    / u8::try_from(self.drivers().count())
                        .unwrap_or(u8::MAX)
                        .max(1)
            }
        }
    }

    /// The last one got its frame last, so by then all are ready for the next.
    fn next_send(&self) -> NextSend {
        self.drivers()
            .next_back()
            .map_or(NextSend::WithEachNewFrame, DmxDriver::next_send)
    }

    /// Fails only when no interface takes the frame; the output then opens all of them anew.
    fn send(&mut self, universe: &DmxUniverse) -> Result<(), DmxSendError> {
        for interface in &mut self.interfaces {
            if let InterfaceState::Reopening(reopening) = &mut interface.state
                && let Some(driver) = reopening.opened()
            {
                // It gets the current frame below.
                interface.state = InterfaceState::Open(driver);
            }
            let InterfaceState::Open(driver) = &mut interface.state else {
                continue;
            };
            if let Err(error) = driver.send(universe) {
                interface.state = InterfaceState::Reopening(Reopening::start(
                    &self.kind,
                    &interface.location,
                    Some(DmxFailure::Send(error)),
                    RETRY_INTERVAL,
                ));
            }
        }
        if self.drivers().next().is_some() {
            return Ok(());
        }
        let failure = self.interfaces.iter_mut().find_map(|interface| {
            let InterfaceState::Reopening(reopening) = &mut interface.state else {
                return None;
            };
            match reopening.failure.take()? {
                DmxFailure::Send(error) => Some(error),
                DmxFailure::Open(_) => None,
            }
        });
        Err(failure.unwrap_or_else(|| io::Error::from(io::ErrorKind::NotConnected).into()))
    }

    fn failing_device(&self) -> Option<&DmxFailure> {
        self.interfaces
            .iter()
            .find_map(|interface| match &interface.state {
                InterfaceState::Reopening(reopening) => reopening.failure.as_ref(),
                InterfaceState::Open(_) => None,
            })
    }

    /// Lets go of interfaces that are gone and opens new ones. Returns false only when no open one
    /// is left.
    fn follow(&mut self, location: &DeviceLocation) -> bool {
        let DeviceLocation::Several(locations) = location else {
            return false;
        };
        self.interfaces
            .retain(|interface| locations.contains(&interface.location));
        if self.drivers().next().is_none() {
            return false;
        }
        for location in locations {
            if !self.interfaces.iter().any(|i| i.location == *location) {
                self.interfaces.push(Interface {
                    location: location.clone(),
                    state: InterfaceState::Reopening(Reopening::start(
                        &self.kind,
                        location,
                        None,
                        Duration::ZERO,
                    )),
                });
            }
        }
        true
    }

    fn close(self: Box<Self>) {
        for interface in self.interfaces {
            if let InterfaceState::Open(driver) = interface.state {
                driver.close();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx_output::img_stageline_dmx1usb::open_all;
    use crate::dmx_output::img_stageline_dmx1usb::tests::{TestDmx1Usb, universe_with};
    use img_dmx1usb::CHANNELS;
    use std::time::Instant;

    fn sockets(locations: &[&str]) -> Vec<String> {
        locations.iter().map(|&location| location.into()).collect()
    }

    fn open(interfaces: &TestDmx1Usb, locations: &[&str]) -> SameUniverse {
        open_all(Arc::new(interfaces.clone()), &sockets(locations)).unwrap()
    }

    #[test]
    fn every_interface_gets_each_frame_and_the_rate_says_how_fast_they_take_it() {
        let interfaces = TestDmx1Usb::default();
        interfaces.plug("bus 1 port 1");
        let mut one = open(&interfaces, &["bus 1 port 1"]);
        assert_eq!(one.frames_per_second(), 57);
        one.send(&universe_with(&[(1, 9)])).unwrap();
        assert_eq!(one.frames_per_second(), 57);
        // A change above channel 255 takes a second write.
        one.send(&universe_with(&[(1, 9), (256, 9)])).unwrap();
        assert_eq!(one.frames_per_second(), 29);

        interfaces.plug("bus 1 port 2");
        let mut two = open(&interfaces, &["bus 1 port 1", "bus 1 port 2"]);
        two.send(&universe_with(&[(1, 7)])).unwrap();
        // Both are sent one after the other.
        assert_eq!(two.frames_per_second(), 28);
        let sent = interfaces.sent();
        assert_eq!(sent.len(), 3);
        for (_, frames) in &sent[1..] {
            assert_eq!(frames.last().unwrap()[0], 7);
        }

        Box::new(two).close();
        assert_eq!(interfaces.sent()[2].1.last().unwrap(), &[0; CHANNELS]);
    }

    /// Sends numbered frames until `done` holds, at most five seconds.
    fn send_until(
        output: &mut SameUniverse,
        first: u8,
        done: impl Fn(&SameUniverse) -> bool,
    ) -> u8 {
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut frame = first;
        while !done(output) {
            assert!(Instant::now() < deadline, "never done");
            output.send(&universe_with(&[(1, frame)])).unwrap();
            frame = frame.wrapping_add(1);
            thread::sleep(Duration::from_millis(20));
        }
        frame
    }

    #[test]
    fn a_dmx1usb_that_fails_is_opened_again_on_its_own_while_the_others_take_every_frame() {
        let interfaces = TestDmx1Usb::default();
        interfaces.plug("bus 1 port 1");
        interfaces.plug("bus 1 port 2");
        let mut output = open(&interfaces, &["bus 1 port 1", "bus 1 port 2"]);

        interfaces.hang("bus 1 port 2", true);
        output.send(&universe_with(&[(1, 1)])).unwrap();
        assert!(matches!(
            output.failing_device(),
            Some(
                DmxFailure::Send(DmxSendError::Dmx1Usb(img_dmx1usb::Error::NotResponding))
                    | DmxFailure::Open(DmxDriverOpenError::Dmx1Usb(
                        img_dmx1usb::Error::NotResponding
                    ))
            )
        ));
        assert_eq!(output.frames_per_second(), 57);
        output.send(&universe_with(&[(1, 2)])).unwrap();

        // It works again: it is opened and gets the current frame.
        interfaces.hang("bus 1 port 2", false);
        let last = send_until(&mut output, 3, |output| output.failing_device().is_none());
        assert!(output.failing_device().is_none());
        assert_eq!(output.frames_per_second(), 28);
        let sent = interfaces.sent();
        assert_eq!(sent[2].0, "bus 1 port 2");
        assert_eq!(sent[2].1.last().unwrap()[0], last - 1);
        // The working one took every frame.
        let taken: Vec<u8> = sent[0].1.iter().map(|frame| frame[0]).collect();
        assert_eq!(taken, (0..last).collect::<Vec<_>>());

        // A new socket is opened on its own and a missing one is let go. When none is left, sending
        // fails.
        interfaces.plug("bus 2 port 1");
        assert!(output.follow(&DeviceLocation::Several(sockets(&[
            "bus 1 port 1",
            "bus 2 port 1",
        ]))));
        send_until(&mut output, last, |output| output.frames_per_second() == 28);
        assert_eq!(output.frames_per_second(), 28);
        interfaces.unplug("bus 1 port 1");
        interfaces.unplug("bus 2 port 1");
        assert!(matches!(
            output.send(&universe_with(&[(1, 99)])),
            Err(DmxSendError::Dmx1Usb(img_dmx1usb::Error::Disconnected))
        ));
    }

    #[test]
    fn opening_fails_only_when_no_dmx1usb_opens() {
        let error = open_all(Arc::new(TestDmx1Usb::default()), &[])
            .err()
            .unwrap();
        assert!(matches!(error, DmxDriverOpenError::NothingPluggedIn));

        let interfaces = TestDmx1Usb::default();
        interfaces.plug("bus 1 port 1");
        interfaces.hang("bus 1 port 1", true);
        let error = open_all(Arc::new(interfaces.clone()), &sockets(&["bus 1 port 1"]))
            .err()
            .unwrap();
        assert!(matches!(
            error,
            DmxDriverOpenError::Dmx1Usb(img_dmx1usb::Error::NotResponding)
        ));

        interfaces.plug("bus 1 port 2");
        let output = open(&interfaces, &["bus 1 port 1", "bus 1 port 2"]);
        assert!(matches!(
            output.failing_device(),
            Some(
                DmxFailure::Send(DmxSendError::Dmx1Usb(img_dmx1usb::Error::NotResponding))
                    | DmxFailure::Open(DmxDriverOpenError::Dmx1Usb(
                        img_dmx1usb::Error::NotResponding
                    ))
            )
        ));
    }
}
