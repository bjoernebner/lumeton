//! MIDI: the inputs, and the few messages Lumeton acts on. The host reads the bytes; nothing here
//! owns a device.

pub(crate) mod bank;
pub mod controller_profile;
pub(crate) mod pick_up;

use crate::value::OutOfRange;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};
use ts_rs::TS;

/// A MIDI input, known by its name, because the system numbers the ports anew each time they
/// appear. `lumeton` is the virtual input that Lumeton opens itself, except on Windows.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MidiInput {
    /// Braces, because only a struct variant rejects fields it does not know.
    Lumeton {},
    Port {
        name: String,
    },
}

impl std::fmt::Display for MidiInput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Lumeton {} => formatter.write_str("Lumeton"),
            Self::Port { name } => formatter.write_str(name),
        }
    }
}

/// A MIDI channel as shown to users, 1 to 16; on the cable it is 0 to 15.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "i64", into = "u8")]
#[ts(as = "u8")]
pub struct MidiChannel(u8);

impl MidiChannel {
    pub const FIRST: Self = Self(1);
    pub const LAST: Self = Self(16);

    pub fn number(self) -> u8 {
        self.0
    }

    fn of_status(status: u8) -> Self {
        Self((status & 0x0F) + 1)
    }

    /// 0 to 15 for channels 1 to 16.
    fn on_the_cable(self) -> u8 {
        self.0 - 1
    }
}

/// The channels an input is heard on. Real-time messages such as Start carry no channel and always
/// get through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum MidiChannels {
    /// Braces, because only a struct variant rejects fields it does not know.
    Omni {},
    One {
        channel: MidiChannel,
    },
}

impl MidiChannels {
    pub(crate) fn hear(self, channel: MidiChannel) -> bool {
        match self {
            Self::Omni {} => true,
            Self::One { channel: heard } => heard == channel,
        }
    }
}

impl TryFrom<i64> for MidiChannel {
    type Error = OutOfRange;

    fn try_from(value: i64) -> Result<Self, OutOfRange> {
        OutOfRange::check(
            "MIDI channel",
            value as f64,
            f64::from(Self::FIRST.0),
            f64::from(Self::LAST.0),
        )?;
        Ok(Self(value as u8))
    }
}

impl From<MidiChannel> for u8 {
    fn from(channel: MidiChannel) -> Self {
        channel.0
    }
}

/// The number of a note or of a controller (CC), 0 to 127.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "i64", into = "u8")]
#[ts(as = "u8")]
pub struct MidiNumber(u8);

impl MidiNumber {
    pub const MAX: u8 = 127;

    pub fn number(self) -> u8 {
        self.0
    }
}

impl TryFrom<i64> for MidiNumber {
    type Error = OutOfRange;

    fn try_from(value: i64) -> Result<Self, OutOfRange> {
        OutOfRange::check("MIDI number", value as f64, 0.0, f64::from(Self::MAX))?;
        Ok(Self(value as u8))
    }
}

impl From<MidiNumber> for u8 {
    fn from(number: MidiNumber) -> Self {
        number.0
    }
}

/// The value Lumeton sends to an LED, 0 to 127.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "i64", into = "u8")]
#[ts(as = "u8")]
pub struct MidiValue(u8);

impl MidiValue {
    pub const MAX: u8 = 127;
    pub const OFF: Self = Self(0);

    pub fn value(self) -> u8 {
        self.0
    }
}

impl TryFrom<i64> for MidiValue {
    type Error = OutOfRange;

    fn try_from(value: i64) -> Result<Self, OutOfRange> {
        OutOfRange::check("MIDI value", value as f64, 0.0, f64::from(Self::MAX))?;
        Ok(Self(value as u8))
    }
}

impl From<MidiValue> for u8 {
    fn from(value: MidiValue) -> Self {
        value.0
    }
}

/// A MIDI program as shown to users, 1 to 128; on the cable it is 0 to 127.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiProgram(u8);

impl MidiProgram {
    /// The number as shown, 1 to 128.
    pub(crate) fn number(self) -> u8 {
        self.0
    }

    /// The MIDI program counted from 0.
    pub(crate) fn index(self) -> usize {
        usize::from(self.0) - 1
    }
}

/// A place in the song as a DAW sends it, in sixteenths from the start. A sixteenth is a quarter of
/// a beat.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SongPosition(u16);

impl SongPosition {
    /// Two bytes of 7 bits, the lower one first.
    fn of_data(low: u8, high: u8) -> Self {
        Self(u16::from(low) | (u16::from(high) << 7))
    }

    pub(crate) fn beat(self) -> f64 {
        f64::from(self.0) / 4.0
    }

    fn ticks_into_beat(self) -> u8 {
        (self.0 % 4) as u8 * (MidiClockFollower::TICKS_PER_BEAT / 4)
    }
}

/// A MIDI message Lumeton acts on. Every other message reads as `None`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiMessage {
    ProgramChange {
        channel: MidiChannel,
        midi_program: MidiProgram,
    },
    /// A note on with velocity 0 reads as a note off, as the MIDI standard says. The velocity is
    /// not used.
    NoteOn {
        channel: MidiChannel,
        number: MidiNumber,
    },
    NoteOff {
        channel: MidiChannel,
        number: MidiNumber,
    },
    /// A fader, a knob or a key that sends a control change.
    ControlChange {
        channel: MidiChannel,
        number: MidiNumber,
        value: u8,
    },
    /// Real-time Start (`FA`).
    Start,
    /// Real-time Continue (`FB`).
    Continue,
    /// Real-time Stop (`FC`).
    Stop,
    /// Song Position Pointer (`F2`).
    SongPosition(SongPosition),
    /// A tick of the MIDI clock (`F8`), 24 to a beat.
    Clock,
}

impl MidiMessage {
    /// Reads one complete message.
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        match *bytes {
            [0xFA] => Some(Self::Start),
            [0xFB] => Some(Self::Continue),
            [0xFC] => Some(Self::Stop),
            [0xF8] => Some(Self::Clock),
            [status, midi_program] if status & 0xF0 == 0xC0 && midi_program < 0x80 => {
                Some(Self::ProgramChange {
                    channel: MidiChannel::of_status(status),
                    midi_program: MidiProgram(midi_program + 1),
                })
            }
            [0xF2, low, high] if low < 0x80 && high < 0x80 => {
                Some(Self::SongPosition(SongPosition::of_data(low, high)))
            }
            [status, number, data] if number < 0x80 && data < 0x80 => {
                let channel = MidiChannel::of_status(status);
                let number = MidiNumber(number);
                match status & 0xF0 {
                    0x90 if data > 0 => Some(Self::NoteOn { channel, number }),
                    0x80 | 0x90 => Some(Self::NoteOff { channel, number }),
                    0xB0 => Some(Self::ControlChange {
                        channel,
                        number,
                        value: data,
                    }),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// A beat of the MIDI clock. `bpm` is the tempo of the clock, unchecked: a program may not take it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiClockBeat {
    pub at: Instant,
    pub bpm: f64,
}

/// Reads the tempo of a MIDI clock. Measuring over a whole beat of 24 ticks averages out the jitter
/// of the single ticks.
#[derive(Clone, Copy, Debug, Default)]
pub struct MidiClockFollower {
    /// Ticks since the last beat, 0 to 23.
    ticks_into_beat: u8,
    /// Where the count goes on with Continue. Many clocks tick on while the song stands, and those
    /// ticks do not count.
    continues_at: Option<u8>,
    last_beat: Option<Instant>,
    last_tick: Option<Instant>,
    /// The last tempo measured, for a beat that a jump brings before a whole one has passed.
    bpm: Option<f64>,
}

impl MidiClockFollower {
    pub(crate) const TICKS_PER_BEAT: u8 = 24;
    /// A longer pause means the clock stood still, so the next beat says nothing about the tempo.
    /// The slowest tempo, 40 bpm, ticks every 62.5 ms.
    const LONGEST_TICK_GAP: Duration = Duration::from_millis(250);

    /// The next tick is the first beat of the song.
    pub fn start(&mut self) {
        *self = Self::default();
    }

    pub fn stop(&mut self) {
        self.continues_at = Some(self.ticks_into_beat);
    }

    /// The next tick, or the first one after Continue, falls on `position`.
    pub fn go_to(&mut self, position: SongPosition) {
        let ticks = position.ticks_into_beat();
        self.continues_at = Some(ticks);
        self.count_from(ticks);
    }

    pub fn go_on(&mut self) {
        if let Some(ticks) = self.continues_at.take() {
            self.count_from(ticks);
        }
    }

    fn count_from(&mut self, ticks_into_beat: u8) {
        if ticks_into_beat != self.ticks_into_beat {
            self.ticks_into_beat = ticks_into_beat;
            self.last_beat = None;
        }
    }

    /// Returns a beat when this tick completes one.
    pub fn tick(&mut self, at: Instant) -> Option<MidiClockBeat> {
        let paused = self
            .last_tick
            .is_some_and(|last| at.saturating_duration_since(last) > Self::LONGEST_TICK_GAP);
        self.last_tick = Some(at);
        if paused {
            self.last_beat = None;
            self.bpm = None;
        }
        let on_beat = self.ticks_into_beat == 0;
        self.ticks_into_beat = (self.ticks_into_beat + 1) % Self::TICKS_PER_BEAT;
        if !on_beat {
            return None;
        }
        let measured = self
            .last_beat
            .replace(at)
            .map(|before| at.saturating_duration_since(before).as_secs_f64())
            .filter(|seconds| *seconds > 0.0)
            .map(|seconds| 60.0 / seconds);
        self.bpm = measured.or(self.bpm);
        self.bpm.map(|bpm| MidiClockBeat { at, bpm })
    }
}

/// For tests: the channel as shown, 1 to 16.
#[cfg(test)]
pub(crate) fn channel(number: u8) -> MidiChannel {
    MidiChannel(number)
}

#[cfg(test)]
pub(crate) fn midi_program(number: u8) -> MidiProgram {
    MidiProgram(number)
}

/// For tests: `sixteenths` from the start of the song.
#[cfg(test)]
pub(crate) fn song_position(sixteenths: u16) -> SongPosition {
    SongPosition(sixteenths)
}

#[cfg(test)]
pub(crate) fn midi_number(number: u8) -> MidiNumber {
    MidiNumber(number)
}

#[cfg(test)]
pub(crate) fn midi_value(value: u8) -> MidiValue {
    MidiValue(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::persistence::from_json;
    use serde_json::json;

    fn program_change(channel: u8, midi_program: u8) -> Option<MidiMessage> {
        Some(MidiMessage::ProgramChange {
            channel: MidiChannel(channel),
            midi_program: MidiProgram(midi_program),
        })
    }

    fn note_on(channel: u8, number: u8) -> Option<MidiMessage> {
        Some(MidiMessage::NoteOn {
            channel: MidiChannel(channel),
            number: MidiNumber(number),
        })
    }

    fn note_off(channel: u8, number: u8) -> Option<MidiMessage> {
        Some(MidiMessage::NoteOff {
            channel: MidiChannel(channel),
            number: MidiNumber(number),
        })
    }

    fn control_change(channel: u8, number: u8, value: u8) -> Option<MidiMessage> {
        Some(MidiMessage::ControlChange {
            channel: MidiChannel(channel),
            number: MidiNumber(number),
            value,
        })
    }

    fn song_position_at(sixteenths: u16) -> Option<MidiMessage> {
        Some(MidiMessage::SongPosition(SongPosition(sixteenths)))
    }

    #[test]
    fn a_message_counts_channel_and_program_from_1_as_daws_show_them() {
        for (bytes, parsed) in [
            (&[0xC0, 0][..], program_change(1, 1)),
            (&[0xCF, 127][..], program_change(16, 128)),
            (&[0xC2, 6][..], program_change(3, 7)),
            (&[0xFA][..], Some(MidiMessage::Start)),
            (&[0xFB][..], Some(MidiMessage::Continue)),
            (&[0xFC][..], Some(MidiMessage::Stop)),
            (&[0xF2, 0x02, 0x01][..], song_position_at(130)),
            (&[0xF2, 0x7F, 0x7F][..], song_position_at(16_383)),
            (&[0xF8][..], Some(MidiMessage::Clock)),
            (&[0x91, 60, 100][..], note_on(2, 60)),
            (&[0x81, 60, 64][..], note_off(2, 60)),
            (&[0x9F, 127, 0][..], note_off(16, 127)),
            (&[0xB0, 7, 127][..], control_change(1, 7, 127)),
            (&[0xB0, 0, 1][..], control_change(1, 0, 1)),
            // A time code quarter frame, aftertouch, a broken note and position.
            (&[0xF1, 0x10][..], None),
            (&[0xA0, 60, 10][..], None),
            (&[0x90, 60][..], None),
            (&[0x90, 0x80, 1][..], None),
            (&[0xF2, 0x80, 1][..], None),
            (&[0xC0][..], None),
            (&[0xC0, 0x80][..], None),
            (&[][..], None),
        ] {
            assert_eq!(MidiMessage::parse(bytes), parsed, "{bytes:02X?}");
        }
        assert_eq!(MidiProgram(1).index(), 0);
    }

    #[test]
    fn omni_hears_every_channel_and_one_channel_only_itself() {
        let one = MidiChannels::One {
            channel: MidiChannel(3),
        };
        for (channels, channel, heard) in [
            (MidiChannels::Omni {}, 1, true),
            (MidiChannels::Omni {}, 16, true),
            (one, 3, true),
            (one, 4, false),
        ] {
            assert_eq!(channels.hear(MidiChannel(channel)), heard, "{channels:?}");
        }
        assert_eq!(
            from_json::<MidiChannels>(json!({"kind": "one", "channel": 3})).unwrap(),
            one
        );
        assert_eq!(
            from_json::<MidiChannels>(json!({"kind": "omni"})).unwrap(),
            MidiChannels::Omni {}
        );
    }

    /// Ticks at `bpm`, from `start` on.
    fn ticks(start: Instant, bpm: f64, count: u32) -> impl Iterator<Item = Instant> {
        let tick = Duration::from_secs_f64(60.0 / bpm / 24.0);
        (0..count).map(move |index| start + tick * index)
    }

    #[test]
    fn the_clock_gives_its_tempo_once_a_beat_measured_over_the_beat_before() {
        let start = Instant::now();
        let mut follower = MidiClockFollower::default();
        follower.start();
        let beats: Vec<MidiClockBeat> = ticks(start, 128.0, 24 * 3 + 1)
            .filter_map(|at| follower.tick(at))
            .collect();
        // The first beat has none before it to measure against.
        assert_eq!(beats.len(), 3);
        for (index, beat) in beats.iter().enumerate() {
            assert!((beat.bpm - 128.0).abs() < 1e-6, "{beat:?}");
            let beat_seconds = 60.0 / 128.0 * (index + 1) as f64;
            assert!(
                (beat.at.duration_since(start).as_secs_f64() - beat_seconds).abs() < 1e-6,
                "{beat:?}"
            );
        }
    }

    #[test]
    fn a_tick_off_time_moves_the_tempo_by_a_24th_of_its_error() {
        let start = Instant::now();
        let mut follower = MidiClockFollower::default();
        let mut on_time: Vec<Instant> = ticks(start, 120.0, 25).collect();
        // The last tick of the beat comes 12 ms late, a quarter of a tick.
        on_time[24] += Duration::from_millis(12);
        let beat = on_time
            .into_iter()
            .filter_map(|at| follower.tick(at))
            .last()
            .unwrap();
        assert!((beat.bpm - 60.0 / 0.512).abs() < 1e-3, "{beat:?}");
    }

    #[test]
    fn after_the_clock_stood_still_the_first_beat_gives_no_tempo() {
        let start = Instant::now();
        let mut follower = MidiClockFollower::default();
        let before: Vec<Instant> = ticks(start, 120.0, 24).collect();
        let after: Vec<Instant> = ticks(start + Duration::from_secs(10), 120.0, 49).collect();
        let beats: Vec<MidiClockBeat> = before
            .into_iter()
            .chain(after)
            .filter_map(|at| follower.tick(at))
            .collect();
        // The beat that ends the pause measures nothing.
        assert_eq!(beats.len(), 2);
        assert!(beats.iter().all(|beat| (beat.bpm - 120.0).abs() < 1e-3));
    }

    #[test]
    fn after_a_position_or_a_stop_the_clock_counts_its_beats_from_that_place() {
        let start = Instant::now();
        let position =
            |sixteenths| move |clock: &mut MidiClockFollower| clock.go_to(SongPosition(sixteenths));
        // (what comes after the first tick of beat 1, the ticks until Continue, the ticks from it to
        // the next beat)
        type Change = Box<dyn Fn(&mut MidiClockFollower)>;
        let cases: [(&str, Change, u32, usize); 5] = [
            ("on a beat", Box::new(position(64)), 0, 0),
            ("between two beats", Box::new(position(66)), 0, 12),
            ("ticks before Continue", Box::new(position(66)), 7, 12),
            ("stopped", Box::new(MidiClockFollower::stop), 7, 23),
            ("already playing", Box::new(|_| {}), 7, 16),
        ];
        for (name, change, ticks_before, wanted) in cases {
            let mut follower = MidiClockFollower::default();
            follower.start();
            let mut ticks = ticks(start, 120.0, 200);
            for at in ticks.by_ref().take(25) {
                follower.tick(at);
            }
            change(&mut follower);
            for at in ticks.by_ref().take(ticks_before as usize) {
                follower.tick(at);
            }
            follower.go_on();
            let after: Vec<Option<MidiClockBeat>> = ticks.map(|at| follower.tick(at)).collect();
            let first = after.iter().position(Option::is_some);
            assert_eq!(first, Some(wanted), "{name}");
            let beats: Vec<MidiClockBeat> = after.into_iter().flatten().collect();
            assert!(
                beats.iter().all(|beat| (beat.bpm - 120.0).abs() < 1e-3),
                "{name}: {beats:?}"
            );
        }
    }

    #[test]
    fn a_midi_channel_is_1_to_16() {
        assert_eq!(
            from_json::<MidiChannel>(json!(16)).unwrap(),
            MidiChannel(16)
        );
        assert_eq!(
            from_json::<MidiChannel>(json!(0)).unwrap_err().to_string(),
            "MIDI channel 0 is outside 1 to 16."
        );
        assert_eq!(
            from_json::<MidiChannel>(json!(17)).unwrap_err().to_string(),
            "MIDI channel 17 is outside 1 to 16."
        );
    }
}
