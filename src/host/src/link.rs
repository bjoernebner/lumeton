//! Ableton Link: the tempo and the beat of other programs in the network. Lumeton only follows.
//!
//! In Link a program that joins takes the tempo it finds, so whoever opens a session sets the tempo
//! for all who come later. Lumeton must never do that to a DJ. It listens on the port of Link
//! without a word, joins once somebody else is there, and leaves when it is alone again.

use crate::host_log::{Area, ChangedLine, spawn_or_log};
use lumeton_engine::link::LinkBeat;
use rusty_link::{AblLink, SessionState};
use socket2::{Domain, Protocol, Socket, Type};
use std::io;
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// Short enough that the light follows a beat within a frame.
const LOOK_EVERY: Duration = Duration::from_millis(10);

/// Of two sessions Link keeps the older one, but it takes sessions within half a second as equally
/// old. After this wait the one of Lumeton is always the younger.
const JOIN_AFTER: Duration = Duration::from_secs(1);

/// A program with Link announces itself about every 250 ms. After this silence it is gone.
const GONE_AFTER: Duration = Duration::from_secs(1);

/// How long Lumeton looks for the program it heard before it leaves again.
const FIND_WITHIN: Duration = Duration::from_secs(5);

/// Passes a beat to the engine thread.
pub(crate) type DeliverLinkBeat = Arc<dyn Fn(LinkBeat) + Send + Sync>;

/// Follows Link while the tempo comes from it. Until then it opens no port and sends nothing.
pub(crate) struct LinkInput {
    deliver: DeliverLinkBeat,
    running: Option<Running>,
}

struct Running {
    bar_beats: f64,
    /// Tells the thread another length of the bar. The thread ends when this goes.
    bar_changes: Sender<f64>,
}

impl LinkInput {
    pub(crate) fn new(deliver: DeliverLinkBeat) -> Self {
        Self {
            deliver,
            running: None,
        }
    }

    /// `bar_beats` is the length of the bar to count in, `None` while the tempo comes from
    /// elsewhere.
    pub(crate) fn follow(&mut self, bar_beats: Option<f64>) {
        let Some(bar_beats) = bar_beats else {
            self.running = None;
            return;
        };
        if let Some(running) = &mut self.running {
            if running.bar_beats != bar_beats {
                running.bar_beats = bar_beats;
                // Fails only when the system gave no thread.
                let _ = running.bar_changes.send(bar_beats);
            }
            return;
        }
        let (bar_changes, changes) = mpsc::channel();
        let deliver = Arc::clone(&self.deliver);
        let cannot = "Lumeton cannot follow Link";
        spawn_or_log(Area::Link, "link", cannot, move || {
            follow_link(bar_beats, &changes, &*deliver);
        });
        self.running = Some(Running {
            bar_beats,
            bar_changes,
        });
    }
}

enum Presence {
    Listening(Announcements),
    /// In the session since this instant.
    Joined(Instant),
}

/// Runs until the sender of `bar_changes` goes.
fn follow_link(mut bar_beats: f64, bar_changes: &Receiver<f64>, deliver: &dyn Fn(LinkBeat)) {
    // The tempo is never sent: Lumeton joins only sessions that have one.
    let link = AblLink::new(120.0);
    let mut state = SessionState::new();
    let mut beats = BeatReader::default();
    let mut presence = Presence::Listening(Announcements::default());
    loop {
        match bar_changes.recv_timeout(LOOK_EVERY) {
            Ok(changed) => {
                bar_beats = changed;
                beats = BeatReader::default();
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        let now = Instant::now();
        match &mut presence {
            Presence::Listening(announcements) => {
                if announcements.let_join(now) {
                    link.enable(true);
                    beats = BeatReader::default();
                    presence = Presence::Joined(now);
                }
            }
            Presence::Joined(since) => {
                if link.num_peers() > 0 {
                    let micros = link.clock_micros();
                    let now = Instant::now();
                    link.capture_app_session_state(&mut state);
                    let place = BarPlace {
                        phase: state.phase_at_time(micros, bar_beats),
                        bar_beats,
                        past_whole: state.phase_at_time(micros, 1.0),
                    };
                    if let Some(beat) = beats.read(now, state.tempo(), place) {
                        deliver(beat);
                    }
                } else if beats != BeatReader::default() || now.duration_since(*since) > FIND_WITHIN
                {
                    link.enable(false);
                    presence = Presence::Listening(Announcements::default());
                }
            }
        }
    }
}

/// Where Link is at one instant.
#[derive(Clone, Copy)]
struct BarPlace {
    /// How far into the bar, in beats.
    phase: f64,
    bar_beats: f64,
    /// How far past a whole beat of its own count.
    past_whole: f64,
}

/// Finds the beats in the position that Link gives for an instant.
#[derive(Debug, Default, PartialEq)]
struct BeatReader {
    /// How far the last look was into the bar, in beats.
    last_phase: Option<f64>,
}

impl BeatReader {
    /// Returns the last beat when it came since the last look, and at the first look.
    fn read(&mut self, now: Instant, bpm: f64, place: BarPlace) -> Option<LinkBeat> {
        let BarPlace {
            phase,
            bar_beats,
            past_whole,
        } = place;
        // Link may give the end of the bar for the start of the next one.
        let phase = if phase >= bar_beats { 0.0 } else { phase };
        let beat_in_bar = phase.floor();
        let last = self.last_phase.replace(phase);
        // In a bar of one beat the number stays, and only the phase falls back.
        let new = last.is_none_or(|last| last.floor() != beat_in_bar || phase + 0.25 < last);
        if !new {
            return None;
        }
        let past_beat = phase - beat_in_bar;
        let since = Duration::try_from_secs_f64(past_beat * 60.0 / bpm).ok()?;
        Some(LinkBeat {
            at: now.checked_sub(since)?,
            bpm,
            beat_in_bar,
            bar_beats,
            past_whole: (past_whole - past_beat).rem_euclid(1.0),
        })
    }
}

/// What a program with Link says about itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Announcement {
    Alive,
    /// It leaves, or its user switched Link off.
    Goodbye,
}

impl Announcement {
    /// The start of a message in version 1 of the protocol. The kind follows.
    const HEADER: &[u8] = b"_asdp_v\x01";

    /// `None` for an answer to another program and for anything else on the port.
    fn parse(message: &[u8]) -> Option<Self> {
        match message.strip_prefix(Self::HEADER)?.first()? {
            1 => Some(Self::Alive),
            3 => Some(Self::Goodbye),
            _ => None,
        }
    }
}

/// Says when Lumeton may join. If it joined after the others left, it would open a session itself
/// and set the tempo of whoever comes next.
#[derive(Debug, Default)]
struct JoinWait {
    present: Option<Present>,
}

/// Somebody announces themselves without a longer silence.
#[derive(Clone, Copy, Debug)]
struct Present {
    since: Instant,
    last_heard: Instant,
}

impl JoinWait {
    /// True when somebody is there now and has been for [`JOIN_AFTER`]. A goodbye begins the wait
    /// anew, even if others stay.
    fn hear(&mut self, announcement: Announcement, now: Instant) -> bool {
        if announcement == Announcement::Goodbye {
            self.present = None;
            return false;
        }
        let since = self
            .present
            .filter(|present| now.duration_since(present.last_heard) < GONE_AFTER)
            .map_or(now, |present| present.since);
        self.present = Some(Present {
            since,
            last_heard: now,
        });
        now.duration_since(since) >= JOIN_AFTER
    }
}

/// Hears whether another program with Link is there, without answering.
#[derive(Default)]
struct Announcements {
    /// Empty until the port opens.
    socket: Option<UdpSocket>,
    /// The interfaces it hears.
    interfaces: Vec<Ipv4Addr>,
    looked_at: Option<Instant>,
    fault: ChangedLine,
    join_wait: JoinWait,
}

impl Announcements {
    /// Every program with Link announces itself here several times a second.
    const GROUP: Ipv4Addr = Ipv4Addr::new(224, 76, 78, 75);
    const PORT: u16 = 20808;
    /// How often Lumeton looks for new network interfaces.
    const INTERFACES_EVERY: Duration = Duration::from_secs(2);

    /// Reads what has come since the last look and returns whether Lumeton may join now.
    fn let_join(&mut self, now: Instant) -> bool {
        let due = self
            .looked_at
            .is_none_or(|at| now.duration_since(at) >= Self::INTERFACES_EVERY);
        if due {
            self.looked_at = Some(now);
            match self.follow_interfaces() {
                Ok(()) => self.fault.clear(),
                Err(error) => self.fault.write(
                    Area::Link,
                    format_args!("Lumeton cannot listen for other programs with Link: {error}"),
                ),
            }
        }
        let Some(socket) = &self.socket else {
            return false;
        };
        let mut buffer = [0_u8; 512];
        let mut may_join = false;
        // An error is an empty queue, or an interface that went away.
        while let Ok((length, _)) = socket.recv_from(&mut buffer) {
            if let Some(announcement) = buffer.get(..length).and_then(Announcement::parse) {
                may_join = self.join_wait.hear(announcement, now);
            }
        }
        may_join
    }

    fn follow_interfaces(&mut self) -> io::Result<()> {
        let socket = match &self.socket {
            Some(socket) => socket,
            None => self.socket.insert(open_group()?),
        };
        let present: Vec<Ipv4Addr> = if_addrs::get_if_addrs()?
            .into_iter()
            .filter_map(|interface| match interface.addr {
                if_addrs::IfAddr::V4(address) => Some(address.ip),
                if_addrs::IfAddr::V6(_) => None,
            })
            .collect();
        self.interfaces.retain(|known| present.contains(known));
        for address in present {
            // An interface without multicast hears nobody; the others still do.
            if !self.interfaces.contains(&address)
                && socket.join_multicast_v4(&Self::GROUP, &address).is_ok()
            {
                self.interfaces.push(address);
            }
        }
        Ok(())
    }
}

/// Shares the port with the other programs on this computer.
fn open_group() -> io::Result<UdpSocket> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    socket.set_reuse_address(true)?;
    // Bound to the group, the socket hears nothing else. Windows cannot bind to a group.
    let address = if cfg!(windows) {
        Ipv4Addr::UNSPECIFIED
    } else {
        Announcements::GROUP
    };
    socket.bind(&SocketAddrV4::new(address, Announcements::PORT).into())?;
    socket.set_nonblocking(true)?;
    Ok(socket.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_beat_of_link_comes_once_with_its_own_time_and_place_in_the_bar() {
        let start = Instant::now();
        // 120 bpm; Link's bar began 100 ms before the start, on a whole beat of its count.
        for (bar_beats, places, past_whole) in [
            (4.0, vec![0.0, 1.0, 2.0, 3.0, 0.0, 1.0], [0.0; 6]),
            (
                3.5,
                vec![0.0, 1.0, 2.0, 3.0, 0.0, 1.0],
                [0.0, 0.0, 0.0, 0.0, 0.5, 0.5],
            ),
            (1.0, vec![0.0; 6], [0.0; 6]),
        ] {
            let mut reader = BeatReader::default();
            let mut heard = Vec::new();
            for millis in (0..2_600).step_by(10) {
                let now = start + Duration::from_millis(millis);
                let count = 0.2 + millis as f64 / 500.0;
                let place = BarPlace {
                    phase: count % bar_beats,
                    bar_beats,
                    past_whole: count % 1.0,
                };
                heard.extend(reader.read(now, 120.0, place));
            }
            let found: Vec<f64> = heard.iter().map(|beat| beat.beat_in_bar).collect();
            assert_eq!(found, places, "bar of {bar_beats}");
            for (beat, past_whole) in heard.iter().zip(past_whole) {
                let off = beat.past_whole - past_whole;
                assert!((off - off.round()).abs() < 1e-6, "bar of {bar_beats}");
            }
            // The second beat fell 400 ms after the start.
            let second = heard[1].at.duration_since(start).as_secs_f64();
            assert!((second - 0.4).abs() < 1e-6, "bar of {bar_beats}: {second}");
        }
    }

    #[test]
    fn lumeton_joins_on_an_announcement_after_a_second_with_somebody_there() {
        let alive: &[u8] = b"_asdp_v\x01\x01\x05\x00\x00";
        let goodbye: &[u8] = b"_asdp_v\x01\x03\x00\x00\x00";
        let answer: &[u8] = b"_asdp_v\x01\x02\x05\x00\x00";
        let start = Instant::now();
        // (what comes at which millisecond, when Lumeton may join)
        for (name, messages, joins) in [
            (
                "stays",
                vec![(0, alive), (250, alive), (750, alive), (1_000, alive)],
                vec![1_000],
            ),
            (
                "leaves with a goodbye",
                vec![(0, alive), (750, alive), (900, goodbye), (1_100, alive)],
                vec![],
            ),
            (
                "falls silent",
                vec![(0, alive), (250, alive), (1_300, alive), (2_300, alive)],
                vec![],
            ),
            (
                "is no announcement",
                vec![
                    (0, answer),
                    (500, &b"_asdp_v\x02\x01"[..]),
                    (1_000, b"_asdp_v\x01"),
                    (1_100, alive),
                ],
                vec![],
            ),
        ] {
            let mut wait = JoinWait::default();
            let mut joined = Vec::new();
            for (millis, message) in messages {
                let now = start + Duration::from_millis(millis);
                let heard = Announcement::parse(message);
                if heard.is_some_and(|heard| wait.hear(heard, now)) {
                    joined.push(millis);
                }
            }
            assert_eq!(joined, joins, "{name}");
        }
    }
}
