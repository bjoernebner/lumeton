use super::{
    Ack, ControllerInputView, DmxOutputView, FORMAT_VERSION, MidiInputStatus, OutsideTempoEvent,
    ProgramControlEvent,
};
use crate::library::{
    BrokenLibraryFile, FactoryTrees, LibraryKindFolder, LibraryTrees, MovedLibraryEntry,
};
use crate::midi::MidiInput;
use crate::midi::bank::BankFrame;
use crate::model::{
    BlendModeRules, Effect, FixturePatch, FixtureType, FixtureTypeRules, FixtureTypeWarning,
    GoboImage, GroupsOnStage, MeterDenominator, MeterNumerator, MissingPin, MixerKnobRules,
    PaletteControl, PaletteGradient, PaletteNode, PaletteOutput, PalettePlace, ProgramRules,
    RemovalBlock, Show, ShowRules, Stage, palette, palette_control, palette_gradient,
    palette_output, palette_place,
};
use crate::prefs::{Prefs, PrefsRules};
use crate::remote_key::RemoteCode;
use crate::runtime::{
    EffectPreviewView, FixturePreview, FxChainView, LiveMixer, ParameterSample, TempoMapSegment,
    TrackPerformView,
};
use crate::source_file::FixtureFileMode;
use crate::source_file::SourceOffer;
use crate::value::{Bpm, Percent, ValueRanges};
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

/// A message to the clients; `type` names it on the wire.
#[derive(Debug, Serialize, TS)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ServerMessage<'a> {
    Ack(&'a Ack),
    Error {
        message: &'a str,
        /// Whether all clients get it, so that only one of them writes it into their common Log.
        to_everyone: bool,
    },
    Catalog(Box<Catalog>),
    Show(Box<ShowMessage<'a>>),
    /// Both libraries as trees: `factory` ships with Lumeton and is read-only, `user` belongs to
    /// the user. Broken files of the user library and the folder of each kind come along. Also sent
    /// unasked after library changes, then without a request id. `moved` names the entries that
    /// got another id since the last such message.
    Library {
        #[serde(skip_serializing_if = "Option::is_none")]
        #[ts(optional)]
        request_id: Option<&'a str>,
        factory: &'a FactoryTrees,
        user: &'a LibraryTrees,
        broken_files: &'a [BrokenLibraryFile],
        file_errors: &'a [String],
        user_folders: &'a [LibraryKindFolder],
        moved: &'a [MovedLibraryEntry],
    },
    /// Answers `library.read` for an effect.
    LibraryEffect {
        request_id: &'a str,
        effect: &'a Effect,
    },
    /// Answers `library.read` for a fixture type.
    LibraryFixtureType {
        request_id: &'a str,
        fixture_type: &'a FixtureType,
        /// `None` for a type that was not imported.
        source_file: Option<SourceFileState>,
        /// As in [`ShowMessage`].
        factory_gobos: BTreeMap<String, GoboImage>,
    },
    /// Answers `library.read` for a stage. Its show setup is empty.
    LibraryStage {
        request_id: &'a str,
        stage: &'a Stage,
    },
    /// What the source file of a type offers beyond what the type holds.
    /// `fixtureType.addFromSource` takes them by `index`.
    FixtureTypeSourceOffers {
        request_id: &'a str,
        offers: &'a [SourceOffer],
        /// Whether the file is on this computer. Without it nothing is offered.
        present: bool,
        /// One line for each offer the type cannot take.
        log: &'a [String],
    },
    /// The DMX modes of a fixture file. An import names one by `name`.
    FixtureTypeFileModes {
        request_id: &'a str,
        modes: &'a [FixtureFileMode],
        /// One line for each mode Lumeton cannot show, with the reason.
        log: &'a [String],
    },
    Live(Box<LiveMessage<'a>>),
    ProgramControl(&'a ProgramControlEvent),
    OutsideTempo(&'a OutsideTempoEvent),
    Audio {
        path: Option<&'a str>,
        duration_seconds: Option<f64>,
        peaks: &'a [f32],
    },
}

impl ServerMessage<'_> {
    pub(crate) fn catalog() -> Self {
        Self::Catalog(Box::new(Catalog {
            value_ranges: ValueRanges::all(),
            nodes: palette(),
            place: palette_place(),
            output: palette_output(),
            gradient: palette_gradient(),
            control: palette_control(),
            fixture_type: FixtureTypeRules::allowed(),
            program: ProgramRules::allowed(),
            blend_modes: BlendModeRules::allowed(),
            show: ShowRules::allowed(),
            prefs: PrefsRules::allowed(),
            mixer_knobs: MixerKnobRules::allowed(),
        }))
    }
}

/// A message that cannot be encoded becomes an `error` message, so the client learns that something
/// is missing.
pub fn encode(message: &ServerMessage<'_>) -> String {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Versioned<'a> {
        format_version: u64,
        #[serde(flatten)]
        message: &'a ServerMessage<'a>,
    }
    serde_json::to_string(&Versioned {
        format_version: FORMAT_VERSION,
        message,
    })
    .unwrap_or_else(|error| {
        serde_json::json!({
            "formatVersion": FORMAT_VERSION,
            "type": "error",
            "message": format!("Message could not be encoded: {error}"),
            // Its recipients are not known here, and a line that is there twice is better than none.
            "toEveryone": false,
        })
        .to_string()
    })
}

/// What the engine offers and accepts, so the UI offers only that.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    value_ranges: ValueRanges,
    nodes: Vec<PaletteNode>,
    place: PalettePlace,
    output: PaletteOutput,
    gradient: PaletteGradient,
    control: PaletteControl,
    fixture_type: FixtureTypeRules,
    program: ProgramRules,
    blend_modes: BlendModeRules,
    show: ShowRules,
    prefs: PrefsRules,
    mixer_knobs: MixerKnobRules,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ShowMessage<'a> {
    pub show: &'a Show,
    /// Pins without which an effect gives no light: outputs without a wire and inputs that need
    /// one.
    pub missing_pins: Vec<MissingPin>,
    /// Where each fixture sits in its universe, and what keeps it from sending as patched.
    pub fixture_patches: Vec<FixturePatch>,
    /// What keeps a capability from playing, or plays differently than expected.
    pub fixture_type_warnings: Vec<FixtureTypeWarning>,
    /// The files the fixture types come from, each once.
    pub source_files: Vec<SourceFileState>,
    /// How many capabilities a type can still take from its source file, by the id of the type. A
    /// type is missing here when its file is not on this computer.
    pub source_offer_counts: BTreeMap<Uuid, usize>,
    /// The gobo pictures of the types without a source file, by the name in the gobo setting.
    pub factory_gobos: BTreeMap<String, GoboImage>,
    /// In the order of the show. They play without sound.
    pub programs_without_audio_file: Vec<Uuid>,
    pub removal_blocks: Vec<RemovalBlock>,
    /// The box, the members and the capabilities of each group on every stage.
    pub groups_on_stages: Vec<GroupsOnStage>,
    /// The tempo map of every program, by program id. Each segment names the beat, second and bar
    /// where it begins, so a client never adds up tempo changes itself.
    pub tempo_maps: BTreeMap<Uuid, Vec<TempoMapSegment>>,
    pub session: SessionState<'a>,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SourceFileState {
    /// The hash a type names the file by (`FixtureSource.fileHash`).
    pub file_hash: String,
    /// Whether the file is on this computer. The types play without it.
    pub present: bool,
    /// The gobo pictures by their name in the file. A gobo without one is drawn with a built-in
    /// pattern.
    pub gobo_images: BTreeMap<String, GoboImage>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct SessionState<'a> {
    pub path: Option<String>,
    pub dirty: bool,
    pub active_program_id: Uuid,
    pub active_stage_id: Uuid,
    pub beat: f64,
    pub playing: bool,
    pub prefs: &'a Prefs,
    /// What a device in the network types to get in; null while remote access is off. Every client
    /// may show it, because one on another device had to know it to connect.
    pub remote_code: Option<RemoteCode>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[expect(
    clippy::struct_excessive_bools,
    reason = "a wire message: each bool is one state the UI shows, none depends on another"
)]
pub struct LiveMessage<'a> {
    /// The program beat of the arrangement. With a tempo from outside it runs at that tempo.
    pub beat: f64,
    /// The beat that the pads, their effects and the metronome follow: that of the program, or of a
    /// tempo from outside.
    pub tempo_beat: f64,
    /// Where `beat` lies by the tempos of the program.
    pub seconds: f64,
    /// True while the transport runs. With Link `beat` may still wait for the 1.
    pub playing: bool,
    /// The tempo comes from outside, so the audio of the program and the tempos of its markers
    /// rest.
    pub audio_rests: bool,
    /// While playing, a seek waits for the next beat. This is where it lands.
    pub jump_beat: Option<f64>,
    /// The tempo Lumeton plays at: that of the program at the playhead, or that of tap or the MIDI
    /// clock.
    pub bpm: Bpm,
    pub meter_numerator: MeterNumerator,
    pub meter_denominator: MeterDenominator,
    /// How far `tempo_beat` is into its bar, for the metronome lamps. A tempo from outside counts
    /// its bars in the meter at the playhead, until the playhead passes a marker that begins a bar
    /// in the program. In 7/8 the beats of the second bar lie on 3.5, 4.5 and so on.
    pub beat_in_bar: f64,
    /// The console of this computer, kept in its prefs and not in the show.
    pub blackout: bool,
    pub audio_volume: Percent,
    pub audio_muted: bool,
    pub locked: bool,
    /// The blend and every parameter of the clip each track plays now.
    pub parameters: &'a [ParameterSample],
    /// Tracks that play or wait for a perform clip. The others follow the arrangement.
    pub performs: &'a [TrackPerformView],
    /// The stage previews, read back from the outgoing bytes.
    pub previews: &'a [FixturePreview],
    /// The previews as they would be without Blackout; null while it is off.
    pub show_previews: Option<&'a [FixturePreview]>,
    pub tick_hz: f64,
    /// In the order they appeared, so none moves in the list.
    pub dmx_outputs: &'a [DmxOutputView],
    /// One sentence for each USB DMX interface that cannot be used.
    pub unusable_dmx_devices: &'a [String],
    /// Lumeton's own input first (not on Windows), then those of the system in its order, each name
    /// once.
    pub midi_inputs: &'a [MidiInput],
    pub program_control_input: &'a MidiInputStatus,
    pub daw_input: &'a MidiInputStatus,
    /// In the order of the prefs, including inputs that are away.
    pub controller_inputs: &'a [ControllerInputView],
    /// The block of tracks and rows the controllers play; null while no controller with pads or
    /// columns is connected.
    pub bank: Option<BankFrame>,
    /// The mixer as it stands now, including a gesture that is still running.
    pub mixer: LiveMixer,
    pub audio_error: Option<&'a str>,
    /// Why the light comes too late; null while the engine keeps up with the tick rate.
    pub engine_behind: Option<&'a str>,
    pub fx_chain: Option<FxChainView<'a>>,
    /// In the order they were named. Live state, empty after a show loads.
    pub blind_group_ids: &'a [Uuid],
    /// Null while no group is blind.
    pub blind: Option<LiveBlind<'a>>,
    /// The previewed effect, never on DMX.
    pub effect_preview: Option<EffectPreviewView>,
}

/// What the blind groups alone would send through the master, ignoring Mute, Solo and Blackout.
/// Nothing of it goes out.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LiveBlind<'a> {
    pub previews: &'a [FixturePreview],
    /// Null while no instance has the focus.
    pub fx_chain: Option<FxChainView<'a>>,
}
