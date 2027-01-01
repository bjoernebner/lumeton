use crate::compile::TestedChannel;
use crate::model::{ClipParameterRef, FixedValue, HueShift, Scale, Speed};
use crate::runtime::{EffectPreviewSource, HeadAngles, Nudge};
use crate::value::{Bpm, Percent};
use serde::Deserialize;
use ts_rs::TS;
use uuid::Uuid;

/// A message of the live console, e.g. `{"kind": "mute", "groupId": "...", "on": true}`. Variants
/// without data are written `Play {}`, because serde lets unknown fields through on unit variants.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum ConsoleMessage {
    /// Scales every dimmer.
    MasterDim {
        value: Percent,
    },
    /// The factor on the `speed` of every track.
    MasterSpeed {
        value: Speed,
    },
    /// Turns the color of every fixture, as a fraction of a turn.
    MasterHue {
        value: HueShift,
    },
    Blackout {
        on: bool,
    },
    /// All groups that are blind, in one list. Their look is computed beside the output and never
    /// sent. Live state, empty after a show loads.
    Blind {
        group_ids: Vec<Uuid>,
    },
    Mute {
        group_id: Uuid,
        on: bool,
    },
    Solo {
        group_id: Uuid,
        on: bool,
    },
    /// The knob `speed` of the group, in every program.
    Speed {
        group_id: Uuid,
        value: Speed,
    },
    /// The knob `scale` of the group, in every program.
    Scale {
        group_id: Uuid,
        value: Scale,
    },
    /// The blend fader of the group, in every program.
    Blend {
        group_id: Uuid,
        value: Percent,
    },
    /// The fixed value of a clip parameter; one that follows a curve takes none. The clip's blend
    /// takes a `percent`.
    ParameterValue {
        track_id: Uuid,
        clip_id: Uuid,
        parameter: ClipParameterRef,
        value: FixedValue,
    },
    /// Switches a clip parameter between a fixed value and a curve. Either way it starts from the
    /// current value at the content start of the clip.
    ParameterCurve {
        track_id: Uuid,
        clip_id: Uuid,
        parameter: ClipParameterRef,
        on: bool,
    },
    /// Launches the perform clip in `row` on the next beat. A `flash` starts at once and plays
    /// until `performRelease` or until the client goes away.
    PerformLaunch {
        track_id: Uuid,
        row: usize,
        flash: bool,
    },
    /// Ends the flash of this row; the track plays what went on underneath.
    PerformRelease {
        track_id: Uuid,
        row: usize,
    },
    /// The track follows the arrangement again from the next beat.
    PerformStop {
        track_id: Uuid,
    },
    /// Launches `row` in every track on one beat; tracks without a clip in the row stop. A `flash`
    /// starts at once, leaves those tracks alone and lasts until `performCueRelease` or until the
    /// client goes away.
    PerformCueLaunch {
        row: usize,
        flash: bool,
    },
    /// Ends every flash this client holds with the row.
    PerformCueRelease {
        row: usize,
    },
    /// Every track follows the arrangement again from the next beat; the transport plays on.
    PerformStopAll {},
    /// Moves the bank of the connected controllers, from 0. Refused while no controller with pads
    /// or columns is connected.
    Bank {
        column: usize,
        row: usize,
    },
    Play {},
    Pause {},
    Stop {},
    Seek {
        beat: f64,
    },
    /// A tap on the beat: while playing, the beat moves onto it. With the tempo from tap the fourth
    /// tap of a run also sets the tempo. Refused unless the tempo comes from tap or the MIDI clock.
    TapTempo {},
    /// With the tempo from tap the beat runs a little slower or faster until the client sends
    /// `null` or goes away; the tempo stays. With the MIDI clock each press moves the beat by a
    /// whole one. Refused with every other source.
    Nudge {
        nudge: Option<Nudge>,
    },
    /// Types the tempo that taps set otherwise. Live state, the program keeps its own. Refused
    /// unless the tempo comes from tap.
    TappedTempo {
        bpm: Bpm,
    },
    /// Points the head of a fixture at `angles` with its light open; `null` lets go. Live state.
    HeadAim {
        fixture_id: Uuid,
        angles: Option<HeadAngles>,
    },
    /// Lights up these fixtures so the user finds them: Dim full, Color open, heads at home. An
    /// empty list lets go, and so does the client when it goes away.
    Highlight {
        fixture_ids: Vec<Uuid>,
    },
    /// Tests a channel on every fixture of a type on the stage that plays: they send its value, every
    /// Dim full and the default on every other channel, over the show and every other hold. `null`
    /// lets go. One per client.
    ChannelTest {
        tested: Option<TestedChannel>,
    },
    /// The instance the FX Chain shows; `null` for none.
    FxChainFocus {
        instance_id: Option<Uuid>,
    },
    /// The effect whose preview the live frames carry, never on DMX; `null` for none.
    EffectPreview {
        effect: Option<EffectPreviewSource>,
    },
    AudioVolume {
        value: Percent,
    },
    AudioMute {
        on: bool,
    },
    /// The client's lock against slips. The engine only remembers it for the next start.
    Lock {
        on: bool,
    },
    /// The client let go: what the gesture changed becomes one undo step.
    GestureEnd {},
}

/// How a console message acts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ConsoleRole {
    /// Never enters the show.
    LiveOnly,
    /// A fader kept in the prefs, not in the show. The file takes its value when the source lets
    /// go.
    ConsoleFader,
    /// A switch kept in the prefs, not in the show.
    ConsoleSwitch,
    /// Moves in a gesture, which becomes one undo step.
    Knob,
    /// Ends the running gesture and is an undo step of its own.
    Switch,
    /// Like a switch, but it needs a compile to take effect.
    CurveSwitch,
    /// Ends the gesture of its own source only.
    GestureEnd,
}

impl ConsoleMessage {
    pub(crate) fn role(&self) -> ConsoleRole {
        match self {
            Self::Play {}
            | Self::Pause {}
            | Self::Stop {}
            | Self::Seek { .. }
            | Self::HeadAim { .. }
            | Self::Highlight { .. }
            | Self::ChannelTest { .. }
            | Self::FxChainFocus { .. }
            | Self::EffectPreview { .. }
            | Self::Blind { .. }
            | Self::PerformLaunch { .. }
            | Self::PerformRelease { .. }
            | Self::PerformStop { .. }
            | Self::PerformCueLaunch { .. }
            | Self::PerformCueRelease { .. }
            | Self::PerformStopAll {}
            | Self::Bank { .. }
            | Self::TapTempo {}
            | Self::Nudge { .. }
            | Self::TappedTempo { .. } => ConsoleRole::LiveOnly,
            Self::AudioVolume { .. } => ConsoleRole::ConsoleFader,
            Self::Blackout { .. } | Self::AudioMute { .. } | Self::Lock { .. } => {
                ConsoleRole::ConsoleSwitch
            }
            Self::MasterDim { .. }
            | Self::MasterSpeed { .. }
            | Self::MasterHue { .. }
            | Self::Speed { .. }
            | Self::Scale { .. }
            | Self::Blend { .. }
            | Self::ParameterValue { .. } => ConsoleRole::Knob,
            Self::Mute { .. } | Self::Solo { .. } => ConsoleRole::Switch,
            Self::ParameterCurve { .. } => ConsoleRole::CurveSwitch,
            Self::GestureEnd {} => ConsoleRole::GestureEnd,
        }
    }
}
