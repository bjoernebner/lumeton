//! The controller profile: what the keys, pads, faders and knobs of a MIDI controller do. It names
//! places in the bank, never a group, a clip or a program, so it works for every program. Profiles
//! are files of their own (`.lumctrl`) in the library; which device uses which profile is a setting
//! of this computer.

use super::{MidiChannel, MidiMessage, MidiNumber, MidiValue};
use crate::value::OutOfRange;
use serde::{Deserialize, Serialize};
use std::fmt;
use ts_rs::TS;

/// A key, pad, fader or knob, known by the message it sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ControllerControl {
    /// A key or pad that sends a note: down with note on, up with note off.
    Note {
        channel: MidiChannel,
        number: MidiNumber,
    },
    /// A fader or knob, or a key that sends a control change: 64 and more is down.
    ControlChange {
        channel: MidiChannel,
        number: MidiNumber,
    },
}

/// What a control sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ControlReading {
    pub control: ControllerControl,
    /// 0 to 127: a note on reads 127, a note off 0.
    pub value: u8,
}

impl ControlReading {
    /// `None` for a message that no control sends.
    pub(crate) fn of(message: MidiMessage) -> Option<Self> {
        let (control, value) = match message {
            MidiMessage::NoteOn { channel, number } => {
                (ControllerControl::Note { channel, number }, MidiValue::MAX)
            }
            MidiMessage::NoteOff { channel, number } => {
                (ControllerControl::Note { channel, number }, 0)
            }
            MidiMessage::ControlChange {
                channel,
                number,
                value,
            } => (ControllerControl::ControlChange { channel, number }, value),
            MidiMessage::ProgramChange { .. }
            | MidiMessage::Start
            | MidiMessage::Continue
            | MidiMessage::Stop
            | MidiMessage::SongPosition(_)
            | MidiMessage::Clock => {
                return None;
            }
        };
        Some(Self { control, value })
    }

    /// Down from the middle of the range on, like a sustain pedal.
    pub(crate) fn down(self) -> bool {
        self.value >= 64
    }
}

impl ControllerControl {
    /// The message that sets the LED of this control with the method `velocity`: same number, same
    /// channel.
    pub fn led_message(self, value: MidiValue) -> [u8; 3] {
        let value = value.value();
        match self {
            Self::Note { channel, number } => [0x90 | channel.on_the_cable(), number.0, value],
            Self::ControlChange { channel, number } => {
                [0xB0 | channel.on_the_cable(), number.0, value]
            }
        }
    }

    fn on_channel(self, channel: MidiChannel) -> Self {
        match self {
            Self::Note { number, .. } => Self::Note { channel, number },
            Self::ControlChange { number, .. } => Self::ControlChange { channel, number },
        }
    }
}

impl fmt::Display for ControllerControl {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Note { channel, number } => {
                write!(
                    formatter,
                    "note {} on channel {}",
                    number.0,
                    channel.number()
                )
            }
            Self::ControlChange { channel, number } => {
                write!(formatter, "CC {} on channel {}", number.0, channel.number())
            }
        }
    }
}

/// A column or a row of the bank, counted from 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "i64", into = "u8")]
#[ts(as = "u8")]
pub struct BankPlace(u8);

impl BankPlace {
    /// A program has at most 64 tracks and 64 perform rows.
    pub const LAST: u8 = 64;

    /// The place counted from 0.
    pub fn index(self) -> usize {
        usize::from(self.0) - 1
    }

    pub fn number(self) -> u8 {
        self.0
    }
}

impl TryFrom<i64> for BankPlace {
    type Error = OutOfRange;

    fn try_from(value: i64) -> Result<Self, OutOfRange> {
        OutOfRange::check("Bank place", value as f64, 1.0, f64::from(Self::LAST))?;
        Ok(Self(value as u8))
    }
}

impl From<BankPlace> for u8 {
    fn from(place: BankPlace) -> Self {
        place.0
    }
}

/// How a pad or a cue key launches: `start` on the beat, `flash` at once and only while the key is
/// held.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum LaunchGesture {
    Start,
    Flash,
}

/// What a control does. Variants without data are written `Blackout {}`: only a struct variant
/// rejects fields it does not know.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum ControllerTarget {
    /// The perform place in column and row of the bank.
    Pad {
        column: BankPlace,
        row: BankPlace,
        launch: LaunchGesture,
    },
    /// A whole perform row.
    Cue {
        row: BankPlace,
        launch: LaunchGesture,
    },
    TrackStop {
        column: BankPlace,
    },
    Blend {
        column: BankPlace,
    },
    Mute {
        column: BankPlace,
    },
    Solo {
        column: BankPlace,
    },
    /// Puts the group of the track into Blind or takes it out.
    Blind {
        column: BankPlace,
    },
    Speed {
        column: BankPlace,
    },
    Scale {
        column: BankPlace,
    },
    MasterDim {},
    /// The factor on the `speed` of every track.
    MasterSpeed {},
    /// Turns the colors of every Color group.
    MasterHue {},
    Blackout {},
    /// Every track back to the arrangement.
    StopPerform {},
    /// The knob `speed` of every track to neutral.
    ResetSpeed {},
    /// The knob `scale` of every track to neutral.
    ResetScale {},
    Play {},
    Stop {},
    /// Taps the tempo.
    Tap {},
    /// Slows the beat while the key is held, or moves it one back.
    NudgeBack {},
    NudgeAhead {},
    /// The program before the active one in the list.
    PreviousProgram {},
    NextProgram {},
    Lock {},
    /// The bank one column to the left.
    BankLeft {},
    BankRight {},
    BankUp {},
    BankDown {},
}

impl ControllerTarget {
    /// A fader or knob goes through the pick-up. Every other target is a key.
    pub(crate) fn is_fader(self) -> bool {
        matches!(
            self,
            Self::Blend { .. }
                | Self::Speed { .. }
                | Self::Scale { .. }
                | Self::MasterDim {}
                | Self::MasterSpeed {}
                | Self::MasterHue {}
        )
    }

    pub(crate) fn column(self) -> Option<BankPlace> {
        match self {
            Self::Pad { column, .. }
            | Self::TrackStop { column }
            | Self::Blend { column }
            | Self::Mute { column }
            | Self::Solo { column }
            | Self::Blind { column }
            | Self::Speed { column }
            | Self::Scale { column } => Some(column),
            _ => None,
        }
    }

    pub(crate) fn row(self) -> Option<BankPlace> {
        match self {
            Self::Pad { row, .. } | Self::Cue { row, .. } => Some(row),
            _ => None,
        }
    }

    /// Whether the LED of a control with this target has something to show.
    fn has_led(self) -> bool {
        matches!(
            self,
            Self::Pad { .. }
                | Self::Mute { .. }
                | Self::Solo { .. }
                | Self::Blind { .. }
                | Self::Blackout {}
                | Self::Lock {}
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct ControllerMapping {
    pub control: ControllerControl,
    pub target: ControllerTarget,
}

/// How Lumeton lights the controller's LEDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum ControllerLeds {
    /// For a controller without LEDs, or one that would play the messages as notes.
    None {},
    /// A value to the number the control sends, as the velocity of a note or the value of a control
    /// change. Off is 0.
    Velocity { pads: PadLeds, keys: KeyLeds },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PadState {
    /// No clip, or no track or row under the pad.
    Empty,
    /// A clip that does not play.
    Clip,
    /// The clip plays or waits for the beat to start.
    Playing,
}

/// The value of a pad's LED in each state. On many controllers the velocity picks a color or a
/// brightness, so each profile names its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct PadLeds {
    pub empty: MidiValue,
    pub clip: MidiValue,
    pub playing: MidiValue,
    /// The channel the LEDs listen on, for devices that take the brightness from the channel;
    /// `None` for the channel the pad sends on.
    pub channel: Option<MidiChannel>,
}

impl PadLeds {
    pub(crate) fn value(self, state: PadState) -> MidiValue {
        match state {
            PadState::Empty => self.empty,
            PadState::Clip => self.clip,
            PadState::Playing => self.playing,
        }
    }
}

/// The value a key's LED gets while its function is on. A profile names all five, also for targets
/// it does not map, so a key learned later lights in a color the device has.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct KeyLeds {
    pub mute: MidiValue,
    pub solo: MidiValue,
    pub blind: MidiValue,
    pub blackout: MidiValue,
    pub lock: MidiValue,
}

/// A SysEx message that switches the mode of a controller, start and end byte included. A profile
/// may come from a stranger, so the message is checked when it is read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(try_from = "Vec<u8>", into = "Vec<u8>")]
#[ts(as = "Vec<u8>")]
pub struct ModeMessage(Vec<u8>);

impl ModeMessage {
    /// Mode messages take a dozen bytes. This many still need less than a tenth of a second on a
    /// MIDI cable (31250 bits per second).
    const MAX_LENGTH: usize = 256;

    pub fn bytes(&self) -> &[u8] {
        &self.0
    }
}

impl TryFrom<Vec<u8>> for ModeMessage {
    type Error = ModeMessageError;

    fn try_from(bytes: Vec<u8>) -> Result<Self, ModeMessageError> {
        let [0xF0, data @ .., 0xF7] = bytes.as_slice() else {
            return Err(ModeMessageError::NoSysEx);
        };
        if let Some(byte) = data.iter().copied().find(|byte| *byte > MidiNumber::MAX) {
            return Err(ModeMessageError::StatusByteInside { byte });
        }
        if bytes.len() > Self::MAX_LENGTH {
            return Err(ModeMessageError::TooLong {
                length: bytes.len(),
            });
        }
        Ok(Self(bytes))
    }
}

impl From<ModeMessage> for Vec<u8> {
    fn from(message: ModeMessage) -> Self {
        message.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ModeMessageError {
    #[error("The message is no SysEx message: it must start with 240 and end with 247.")]
    NoSysEx,
    #[error("The message holds {byte} between its start and its end, where 127 is the most.")]
    StatusByteInside { byte: u8 },
    #[error(
        "The message is {length} bytes long, {} are the most.",
        ModeMessage::MAX_LENGTH
    )]
    TooLong { length: usize },
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ControllerProfileError {
    #[error("{control} is mapped twice{layer}.", layer = layer_words(*.shift))]
    ControlMappedTwice {
        control: ControllerControl,
        shift: bool,
    },
    #[error("{control} is the shift key and cannot be mapped as well.")]
    ShiftKeyMapped { control: ControllerControl },
    #[error("The profile maps controls with shift held but has no shift key.")]
    ShiftLayerWithoutShiftKey,
    #[error("{control} sends a note, which has no value for a fader or knob.")]
    FaderOnNote { control: ControllerControl },
}

fn layer_words(shift: bool) -> &'static str {
    if shift { " with shift held" } else { "" }
}

/// A controller profile: its mappings with and without the shift key, and the LED method. The size
/// of its bank follows from the places it maps. It has neither id nor name, because the place and
/// the name of its file say both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(
    rename_all = "camelCase",
    deny_unknown_fields,
    try_from = "StoredControllerProfile"
)]
pub(crate) struct ControllerProfile {
    /// Switches to the shift layer while held.
    pub shift: Option<ControllerControl>,
    /// Sent each time the controller connects, before its LEDs.
    pub start_message: Option<ModeMessage>,
    /// Sent when Lumeton lets go of the controller, after its LEDs went out.
    pub end_message: Option<ModeMessage>,
    pub leds: ControllerLeds,
    pub mappings: Vec<ControllerMapping>,
    /// The mappings while shift is held. A control not listed here does nothing then.
    pub shift_mappings: Vec<ControllerMapping>,
}

/// The profile as stored, before its rules are checked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredControllerProfile {
    shift: Option<ControllerControl>,
    start_message: Option<ModeMessage>,
    end_message: Option<ModeMessage>,
    leds: ControllerLeds,
    mappings: Vec<ControllerMapping>,
    shift_mappings: Vec<ControllerMapping>,
}

impl TryFrom<StoredControllerProfile> for ControllerProfile {
    type Error = ControllerProfileError;

    fn try_from(stored: StoredControllerProfile) -> Result<Self, Self::Error> {
        let profile = Self {
            shift: stored.shift,
            start_message: stored.start_message,
            end_message: stored.end_message,
            leds: stored.leds,
            mappings: stored.mappings,
            shift_mappings: stored.shift_mappings,
        };
        profile.check()?;
        Ok(profile)
    }
}

/// The size of the bank a profile grabs: as many columns and rows as its places reach.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct BankSize {
    pub columns: usize,
    pub rows: usize,
}

impl BankSize {
    /// The bank that several controllers share.
    pub(crate) fn union(self, other: Self) -> Self {
        Self {
            columns: self.columns.max(other.columns),
            rows: self.rows.max(other.rows),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct ControllerLed {
    pub control: ControllerControl,
    /// The control itself, or the pad's number on the channel of [`PadLeds`].
    pub address: ControllerControl,
    pub target: ControllerTarget,
}

impl ControllerProfile {
    pub(crate) fn check(&self) -> Result<(), ControllerProfileError> {
        if self.shift.is_none() && !self.shift_mappings.is_empty() {
            return Err(ControllerProfileError::ShiftLayerWithoutShiftKey);
        }
        for (shift, mappings) in [(false, &self.mappings), (true, &self.shift_mappings)] {
            for (index, mapping) in mappings.iter().enumerate() {
                let control = mapping.control;
                if Some(control) == self.shift {
                    return Err(ControllerProfileError::ShiftKeyMapped { control });
                }
                if mappings[..index]
                    .iter()
                    .any(|before| before.control == control)
                {
                    return Err(ControllerProfileError::ControlMappedTwice { control, shift });
                }
                if mapping.target.is_fader() && matches!(control, ControllerControl::Note { .. }) {
                    return Err(ControllerProfileError::FaderOnNote { control });
                }
            }
        }
        Ok(())
    }

    fn all_mappings(&self) -> impl Iterator<Item = &ControllerMapping> {
        self.mappings.iter().chain(&self.shift_mappings)
    }

    /// The columns and rows that the mapped places reach. A profile with only faders still moves
    /// its columns along the tracks.
    pub(crate) fn bank_size(&self) -> BankSize {
        let reach = |place: Option<BankPlace>| place.map_or(0, |place| place.index() + 1);
        self.all_mappings()
            .fold(BankSize::default(), |size, mapping| BankSize {
                columns: size.columns.max(reach(mapping.target.column())),
                rows: size.rows.max(reach(mapping.target.row())),
            })
    }

    pub(crate) fn target(
        &self,
        control: ControllerControl,
        shift_held: bool,
    ) -> Option<ControllerTarget> {
        let layer = if shift_held {
            &self.shift_mappings
        } else {
            &self.mappings
        };
        layer
            .iter()
            .find(|mapping| mapping.control == control)
            .map(|mapping| mapping.target)
    }

    /// The controls whose LED Lumeton lights. A control shows what it does without shift, or with
    /// shift when it does nothing without. If two LEDs share an address, the first one wins.
    pub(crate) fn leds(&self) -> Vec<ControllerLed> {
        let ControllerLeds::Velocity { pads, .. } = self.leds else {
            return Vec::new();
        };
        let mut leds: Vec<ControllerLed> = Vec::new();
        for ControllerMapping { control, target } in self.all_mappings().copied() {
            let address = match (target, pads.channel) {
                (ControllerTarget::Pad { .. }, Some(channel)) => control.on_channel(channel),
                _ => control,
            };
            let shown = leds
                .iter()
                .any(|led| led.control == control || led.address == address);
            if !shown && target.has_led() {
                leds.push(ControllerLed {
                    control,
                    address,
                    target,
                });
            }
        }
        leds
    }
}

#[cfg(test)]
pub(crate) mod test_profiles {
    use super::*;
    use crate::midi::{channel, midi_number, midi_value};

    pub(crate) fn note(number: u8) -> ControllerControl {
        ControllerControl::Note {
            channel: channel(1),
            number: midi_number(number),
        }
    }

    pub(crate) fn cc(number: u8) -> ControllerControl {
        ControllerControl::ControlChange {
            channel: channel(1),
            number: midi_number(number),
        }
    }

    pub(crate) fn place(number: u8) -> BankPlace {
        BankPlace(number)
    }

    pub(crate) fn mapping(
        control: ControllerControl,
        target: ControllerTarget,
    ) -> ControllerMapping {
        ControllerMapping { control, target }
    }

    pub(crate) fn key_leds() -> KeyLeds {
        KeyLeds {
            mute: midi_value(11),
            solo: midi_value(12),
            blind: midi_value(13),
            blackout: midi_value(14),
            lock: midi_value(15),
        }
    }

    /// A profile with LEDs and no shift key: pads 0 when empty, 1 with a clip, 5 while playing.
    pub(crate) fn profile(mappings: Vec<ControllerMapping>) -> ControllerProfile {
        ControllerProfile {
            shift: None,
            start_message: None,
            end_message: None,
            leds: ControllerLeds::Velocity {
                pads: PadLeds {
                    empty: midi_value(0),
                    clip: midi_value(1),
                    playing: midi_value(5),
                    channel: None,
                },
                keys: key_leds(),
            },
            mappings,
            shift_mappings: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_profiles::*;
    use super::*;
    use crate::midi::{channel, midi_value};
    use crate::persistence::{from_json, read_document, write_document};
    use serde_json::json;

    fn pad(column: u8, row: u8) -> ControllerTarget {
        ControllerTarget::Pad {
            column: place(column),
            row: place(row),
            launch: LaunchGesture::Start,
        }
    }

    #[test]
    fn a_profile_file_names_controls_and_targets_by_kind() {
        let text = r#"{
            "formatVersion": 1,
            "shift": {"kind": "note", "channel": 1, "number": 122},
            "startMessage": [240, 71, 127, 79, 96, 0, 4, 0, 1, 0, 0, 247],
            "leds": {"kind": "velocity", "pads": {"empty": 0, "clip": 1, "playing": 5},
                     "keys": {"mute": 11, "solo": 12, "blind": 13, "blackout": 14, "lock": 15}},
            "mappings": [
                {"control": {"kind": "note", "channel": 1, "number": 0},
                 "target": {"kind": "pad", "column": 1, "row": 5, "launch": "start"}},
                {"control": {"kind": "controlChange", "channel": 1, "number": 48},
                 "target": {"kind": "blend", "column": 1}},
                {"control": {"kind": "note", "channel": 1, "number": 98},
                 "target": {"kind": "bankRight"}}
            ],
            "shiftMappings": [
                {"control": {"kind": "note", "channel": 1, "number": 0},
                 "target": {"kind": "pad", "column": 1, "row": 5, "launch": "flash"}}
            ]
        }"#;
        let profile: ControllerProfile = read_document(text).unwrap();
        assert_eq!(profile.check(), Ok(()));
        assert_eq!(profile.shift, Some(note(122)));
        assert_eq!(
            profile.bank_size(),
            BankSize {
                columns: 1,
                rows: 5
            }
        );
        assert_eq!(
            profile.target(note(0), true),
            Some(ControllerTarget::Pad {
                column: place(1),
                row: place(5),
                launch: LaunchGesture::Flash
            })
        );
        assert_eq!(
            profile.target(cc(48), true),
            None,
            "shift is a layer of its own"
        );
        let written = write_document(&profile).unwrap();
        assert_eq!(
            read_document::<ControllerProfile>(&written).unwrap(),
            profile
        );
        assert_eq!(
            from_json::<ControllerTarget>(json!({"kind": "blackout", "on": true}))
                .unwrap_err()
                .to_string(),
            "unknown field `on`, there are no fields"
        );
        assert_eq!(
            from_json::<BankPlace>(json!(65)).unwrap_err().to_string(),
            "Bank place 65 is outside 1 to 64."
        );
    }

    #[test]
    fn a_profile_file_names_a_value_for_each_pad_state_and_key_or_sends_no_leds() {
        let pads = PadLeds {
            empty: midi_value(0),
            clip: midi_value(1),
            playing: midi_value(5),
            channel: None,
        };
        let keys = json!({"mute": 11, "solo": 12, "blind": 13, "blackout": 14, "lock": 15});
        assert_eq!(
            from_json::<ControllerLeds>(json!({
                "kind": "velocity",
                "pads": {"empty": 0, "clip": 1, "playing": 5},
                "keys": keys,
            }))
            .unwrap(),
            ControllerLeds::Velocity {
                pads,
                keys: key_leds()
            }
        );
        assert_eq!(
            from_json::<ControllerLeds>(json!({"kind": "none"})).unwrap(),
            ControllerLeds::None {}
        );
        let without_a_key = json!({
            "kind": "velocity",
            "pads": {"empty": 0, "clip": 1, "playing": 5},
            "keys": {"mute": 11, "solo": 12, "blind": 13, "lock": 15},
        });
        assert_eq!(
            from_json::<ControllerLeds>(without_a_key)
                .unwrap_err()
                .to_string(),
            "missing field `blackout`"
        );
        assert_eq!(pads.value(PadState::Empty), midi_value(0));
        assert_eq!(pads.value(PadState::Clip), midi_value(1));
        assert_eq!(pads.value(PadState::Playing), midi_value(5));
    }

    #[test]
    fn a_mode_message_is_one_whole_sysex_message_of_bounded_length() {
        let longest = |length: usize| [vec![0xF0], vec![1; length - 2], vec![0xF7]].concat();
        for (bytes, error) in [
            (vec![0x90, 12, 127], ModeMessageError::NoSysEx),
            (vec![0xF0, 0, 32, 41], ModeMessageError::NoSysEx),
            (vec![0xF0], ModeMessageError::NoSysEx),
            (
                vec![0xF0, 1, 0xF7, 0x90, 12, 127, 0xF7],
                ModeMessageError::StatusByteInside { byte: 0xF7 },
            ),
            (longest(257), ModeMessageError::TooLong { length: 257 }),
        ] {
            assert_eq!(ModeMessage::try_from(bytes), Err(error));
        }
        assert!(ModeMessage::try_from(longest(256)).is_ok());
        let mut file = serde_json::to_value(profile(Vec::new())).unwrap();
        file["startMessage"] = json!([144, 12, 127]);
        assert_eq!(
            from_json::<ControllerProfile>(file)
                .unwrap_err()
                .to_string(),
            format!("startMessage: {}", ModeMessageError::NoSysEx)
        );
    }

    #[test]
    fn a_profile_breaks_its_rules_by_kind() {
        let blend = ControllerTarget::Blend { column: place(1) };
        let shifted = |mut profile: ControllerProfile| {
            profile.shift = Some(note(122));
            profile
        };
        for (profile, error) in [
            (
                profile(vec![
                    mapping(note(1), pad(1, 1)),
                    mapping(note(1), pad(2, 1)),
                ]),
                ControllerProfileError::ControlMappedTwice {
                    control: note(1),
                    shift: false,
                },
            ),
            (
                profile(vec![mapping(note(5), blend)]),
                ControllerProfileError::FaderOnNote { control: note(5) },
            ),
            (
                shifted(profile(vec![mapping(note(122), pad(1, 1))])),
                ControllerProfileError::ShiftKeyMapped { control: note(122) },
            ),
            (
                ControllerProfile {
                    shift_mappings: vec![mapping(note(1), pad(1, 1))],
                    ..profile(Vec::new())
                },
                ControllerProfileError::ShiftLayerWithoutShiftKey,
            ),
        ] {
            assert_eq!(profile.check(), Err(error.clone()));
            let file = serde_json::to_value(&profile).unwrap();
            let read = serde_json::from_value::<ControllerProfile>(file).unwrap_err();
            assert_eq!(read.to_string(), error.to_string());
        }
        let layered = ControllerProfile {
            shift_mappings: vec![mapping(note(1), pad(1, 1))],
            ..shifted(profile(vec![mapping(note(1), pad(2, 1))]))
        };
        assert_eq!(layered.check(), Ok(()));
    }

    #[test]
    fn the_bank_reaches_as_far_as_pads_columns_and_cue_keys() {
        let profile = profile(vec![
            mapping(note(0), pad(2, 3)),
            mapping(cc(48), ControllerTarget::Speed { column: place(8) }),
            mapping(
                note(82),
                ControllerTarget::Cue {
                    row: place(5),
                    launch: LaunchGesture::Start,
                },
            ),
            mapping(note(98), ControllerTarget::BankRight {}),
        ]);
        assert_eq!(
            profile.bank_size(),
            BankSize {
                columns: 8,
                rows: 5
            }
        );
    }

    #[test]
    fn leds_light_pads_mute_solo_blind_blackout_and_lock_once_per_control() {
        let mut profile = profile(vec![
            mapping(note(0), pad(1, 1)),
            mapping(note(64), ControllerTarget::TrackStop { column: place(1) }),
            mapping(note(65), ControllerTarget::Mute { column: place(1) }),
            mapping(note(66), ControllerTarget::Lock {}),
            mapping(note(68), ControllerTarget::Blind { column: place(1) }),
        ]);
        profile.shift = Some(note(122));
        profile.shift_mappings = vec![
            mapping(note(0), ControllerTarget::Solo { column: place(1) }),
            mapping(note(67), ControllerTarget::Blackout {}),
        ];
        let lit: Vec<ControllerControl> = profile.leds().iter().map(|led| led.control).collect();
        assert_eq!(lit, [note(0), note(65), note(66), note(68), note(67)]);
        assert_eq!(profile.leds()[0].target, pad(1, 1));
        profile.leds = ControllerLeds::None {};
        assert!(profile.leds().is_empty());
    }

    #[test]
    fn only_the_leds_of_the_pads_move_to_the_channel_the_profile_names() {
        let on_channel_7 = |number: u8| note(number).on_channel(channel(7));
        let mut profile = profile(vec![
            mapping(note(0), pad(1, 1)),
            mapping(note(1), pad(2, 1)),
            mapping(note(65), ControllerTarget::Mute { column: place(1) }),
            mapping(on_channel_7(0), ControllerTarget::Lock {}),
        ]);
        let addresses = |profile: &ControllerProfile| -> Vec<ControllerControl> {
            profile.leds().iter().map(|led| led.address).collect()
        };
        assert_eq!(
            addresses(&profile),
            [note(0), note(1), note(65), on_channel_7(0)]
        );
        let ControllerLeds::Velocity { pads, .. } = &mut profile.leds else {
            panic!("the test profile lights its LEDs");
        };
        pads.channel = Some(channel(7));
        assert_eq!(
            addresses(&profile),
            [on_channel_7(0), on_channel_7(1), note(65)]
        );
    }

    #[test]
    fn an_led_gets_its_value_at_the_number_it_came_from() {
        assert_eq!(note(36).led_message(midi_value(127)), [0x90, 36, 127]);
        assert_eq!(cc(20).led_message(MidiValue::OFF), [0xB0, 20, 0]);
        assert_eq!(note(36).led_message(midi_value(5)), [0x90, 36, 5]);
        let reading = ControlReading::of(MidiMessage::NoteOff {
            channel: crate::midi::channel(1),
            number: crate::midi::midi_number(36),
        })
        .unwrap();
        assert_eq!((reading.control, reading.down()), (note(36), false));
    }
}
