use crate::dmx::{StageUniverses, UniverseNumber};
use crate::model::blend_mode::BlendMode;
use crate::model::clip::{ClipError, ClipParameterRef};
use crate::model::clip_parameter::ParameterError;
use crate::model::effect::EffectError;
use crate::model::fixture::FixtureNumber;
use crate::model::fixture_type::FixtureTypeError;
use crate::model::group::GroupType;
use crate::model::group_assignment::GroupGridError;
use crate::model::mode::{Form, HoldsKind, Mode};
use crate::model::program::ProgramError;
use crate::model::track::Track;
use std::fmt;
use std::num::NonZeroUsize;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectKind {
    Program,
    Track,
    Clip,
    Parameter,
    Effect,
    FixtureType,
    Fixture,
    Capability,
    Group,
    Scene,
    Stage,
    Zone,
}

impl fmt::Display for ObjectKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Program => "Program",
            Self::Track => "Track",
            Self::Clip => "Clip",
            Self::Parameter => "Parameter",
            Self::Effect => "Effect",
            Self::FixtureType => "Fixture type",
            Self::Fixture => "Fixture",
            Self::Capability => "Capability",
            Self::Group => "Group",
            Self::Scene => "Scene",
            Self::Stage => "Stage",
            Self::Zone => "Zone",
        })
    }
}

/// Each error names the object it is about.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ShowError {
    #[error("{kind} {id} was not found.")]
    NotFound { kind: ObjectKind, id: Uuid },
    #[error("{kind} {id} exists more than once.")]
    Duplicate { kind: ObjectKind, id: Uuid },
    #[error("{kind} {id} exists already; a new one needs an id of its own.")]
    IdTaken { kind: ObjectKind, id: Uuid },
    #[error("{kind} {id} is still in use.")]
    InUse { kind: ObjectKind, id: Uuid },
    #[error("{kind} {id} has an empty name.")]
    EmptyName { kind: ObjectKind, id: Uuid },
    #[error("{kind} {id} has a value that is not a finite number.")]
    NotFinite { kind: ObjectKind, id: Uuid },
    #[error("No fixture was given; a step on fixtures needs at least one.")]
    NoFixtures,
    #[error("Fixture {0} is given twice; a step on fixtures names each once.")]
    FixtureTwice(Uuid),
    #[error("A show needs at least one program.")]
    NoProgram,
    #[error("A show needs at least one stage.")]
    NoStage,
    #[error(
        "Group {group_id} stands in the wrong list: a Scene group stands in sceneGroups, every other group in groups."
    )]
    GroupInWrongList { group_id: Uuid },
    #[error("A show has at most {max} groups: every group is a track in every program.")]
    TooManyGroups { max: usize },
    #[error(
        "The tracks of program {program_id} are not the groups of the show in their order: every group is one track in every program, first those of groups, then those of sceneGroups."
    )]
    TracksUnlikeGroups { program_id: Uuid },
    #[error(
        "Group {group_id}, a {kind} group, holds a zone; only Dim, Color and Motion groups can, a Scene or Generic group holds a grid.",
        kind = group_type.label()
    )]
    ZoneOfGenericCapabilities {
        group_id: Uuid,
        group_type: GroupType,
    },
    #[error(
        "Group {group_id} is a Scene group: its track has only mute and solo, no blend, speed or scale."
    )]
    NoMixInSceneGroup { group_id: Uuid },
    #[error(
        "Stage {stage_id} sets a {assigned} for group {group_id}, but the group holds a {held}.",
        assigned = assigned.label(),
        held = held.label()
    )]
    AssignmentUnlikeGroup {
        stage_id: Uuid,
        group_id: Uuid,
        assigned: HoldsKind,
        held: HoldsKind,
    },
    #[error(
        "Stage {stage_id} has an assignment that sets nothing for group {group_id}; a group the stage takes nothing out of has none."
    )]
    EmptyZoneAssignment { stage_id: Uuid, group_id: Uuid },
    #[error("Stage {stage_id} excludes capability {instance_id} twice from group {group_id}.")]
    ExcludedTwice {
        stage_id: Uuid,
        group_id: Uuid,
        instance_id: Uuid,
    },
    #[error("Stage {stage_id} leaves group {group_id} out twice.")]
    LeftOutTwice { stage_id: Uuid, group_id: Uuid },
    #[error("Group {group_id} holds a grid; only a group that holds a zone takes a new zone.")]
    NewZoneForGridGroup { group_id: Uuid },
    #[error("Stage {stage_id} draws two boxes for zone {zone_id}.")]
    ZoneBoxTwice { stage_id: Uuid, zone_id: Uuid },
    #[error(
        "The box of zone {zone_id} on stage {stage_id} needs every edge to run from the smaller to the greater number."
    )]
    ZoneBoxEdges { stage_id: Uuid, zone_id: Uuid },
    #[error(
        "Clip {clip_id} runs along an axis of the {other}, but its group holds a {held}: on a grid a clip runs along column and row, in a zone along width, depth and height.",
        held = held.label(),
        other = match held {
            HoldsKind::Grid => HoldsKind::Zone.label(),
            HoldsKind::Zone => HoldsKind::Grid.label(),
        }
    )]
    ClipAxisSource { clip_id: Uuid, held: HoldsKind },
    #[error("Group {group_id} has no grid on stage {stage_id} that a size could change.")]
    NoGridToResize { stage_id: Uuid, group_id: Uuid },
    #[error(
        "The list of the group holds {count} groups; there is no place {index} among them. A Scene group moves only among the Scene groups, any other group only among the others."
    )]
    NoGroupPlace { index: usize, count: usize },
    #[error("The show has {count} programs; there is no place {index} among them.")]
    NoProgramPlace { index: usize, count: usize },
    #[error("Group {group_id} holds capability {instance_id} in more than one cell.")]
    TwiceInGroup { group_id: Uuid, instance_id: Uuid },
    #[error("Capability {instance_id} is not of the kind group {group_id} holds.")]
    GroupTypeMismatch { group_id: Uuid, instance_id: Uuid },
    #[error(
        "Group {group_id} holds capability {instance_id}, which no fixture of stage {stage_id} has."
    )]
    NotOnStage {
        stage_id: Uuid,
        group_id: Uuid,
        instance_id: Uuid,
    },
    #[error("Stage {stage_id} says more than once what it sets for group {group_id}.")]
    AssignedTwice { stage_id: Uuid, group_id: Uuid },
    #[error(
        "Stage {stage_id} has a grid without a capability for group {group_id}; an empty group has no grid."
    )]
    EmptyGrid { stage_id: Uuid, group_id: Uuid },
    #[error(
        "Stage {stage_id} inverts group {group_id} in a way its motion does not have: pan and tilt go with fullTravel, up/down with realDegrees."
    )]
    InvertUnlikeMotion { stage_id: Uuid, group_id: Uuid },
    #[error(
        "Stage {stage_id} has an invert for group {group_id} that turns nothing around; such a group has no invert."
    )]
    InvertTurnsNothing { stage_id: Uuid, group_id: Uuid },
    #[error("Group {0} keeps the kind it was made with; another kind needs a new group.")]
    GroupTypeChanged(Uuid),
    #[error(
        "Clip {clip_id} plays {content} on a track of kind {kind}; such a track plays {plays}.",
        kind = group_type.label(),
        plays = match group_type {
            GroupType::Scene => "a scene",
            _ => "effects of its kind",
        }
    )]
    ClipContentType {
        clip_id: Uuid,
        content: WrongContent,
        group_type: GroupType,
    },
    #[error(
        "Clip {clip_id} cannot mix with blend mode {mode}; a clip on a track of kind {kind} mixes with {allowed}.",
        mode = blend_mode.label(),
        kind = group_type.label(),
        allowed = BlendMode::list_labels(group_type.blend_modes())
    )]
    BlendModeType {
        clip_id: Uuid,
        blend_mode: BlendMode,
        group_type: GroupType,
    },
    #[error(
        "Clip {clip_id} has the mode of {found}, but its effect is {form}: {numbers}.",
        found = .mode.form().label(),
        form = form.label(),
        numbers = match form {
            Form::Point => "a point has neither x nor y",
            Form::Line => "a line has x",
            Form::Area => "an area has x and y",
        }
    )]
    ClipModeForm {
        clip_id: Uuid,
        mode: Mode,
        form: Form,
    },
    #[error("Fixture {number} lies outside stage {stage_id}.", number = .number.value())]
    OutsideStage {
        stage_id: Uuid,
        number: FixtureNumber,
    },
    #[error(
        "Fixture {number} is patched in universe {universe}, but stage {stage_id} has {universes}.",
        number = .number.value()
    )]
    UniverseNotOnStage {
        stage_id: Uuid,
        number: FixtureNumber,
        universe: UniverseNumber,
        universes: StageUniverses,
    },
    #[error("Fixtures {first} and {second} both have the number {number} on this stage.", number = .number.value())]
    FixtureNumberTwice {
        number: FixtureNumber,
        first: Uuid,
        second: Uuid,
    },
    #[error("Every fixture number up to {last} is taken.", last = FixtureNumber::LAST.value())]
    NoFreeFixtureNumber,
    #[error(
        "A copy of fixture {fixture_id} needs {channel_count} free addresses in a row; no universe of stage {stage_id} has them."
    )]
    NoFreeAddress {
        stage_id: Uuid,
        fixture_id: Uuid,
        channel_count: NonZeroUsize,
    },
    #[error(
        "A new fixture needs {channel_count} free addresses in a row; no universe of stage {stage_id} has them."
    )]
    NoRoomForFixture {
        stage_id: Uuid,
        channel_count: NonZeroUsize,
    },
    #[error(
        "Fixture type {type_id} is not a fixture type of stage {stage_id}; a stage uses only its own fixture types."
    )]
    FixtureTypeNotOnStage { stage_id: Uuid, type_id: Uuid },
    #[error(
        "Fixture type {type_id} would come from {file_name}; the file a type comes from changes only with an import."
    )]
    SourceChanged { type_id: Uuid, file_name: String },
    #[error("Fixture {0} has capabilities but no fixture type.")]
    InstancesWithoutType(Uuid),
    #[error("Fixture {fixture_id} has capability {capability_id}, which its fixture type lacks.")]
    ForeignCapability {
        fixture_id: Uuid,
        capability_id: Uuid,
    },
    #[error("Fixture {fixture_id} lists capability {capability_id} twice.")]
    CapabilityTwice {
        fixture_id: Uuid,
        capability_id: Uuid,
    },
    #[error("Fixture {fixture_id} is missing capability {capability_id}.")]
    MissingCapability {
        fixture_id: Uuid,
        capability_id: Uuid,
    },
    #[error("Effect {effect_id}: {error}")]
    Effect { effect_id: Uuid, error: EffectError },
    #[error("Group {group_id}: {error}")]
    Grid {
        group_id: Uuid,
        error: GroupGridError,
    },
    #[error("Fixture type {type_id}: {error}")]
    FixtureType {
        type_id: Uuid,
        error: FixtureTypeError,
    },
    #[error(
        "Clip {clip_id} has parameter {parameter_id}, which its effect has no parameter of this kind for."
    )]
    ParameterMismatch { clip_id: Uuid, parameter_id: Uuid },
    #[error("Clip {clip_id} has no clip parameter for parameter {parameter_id} of its effect.")]
    ParameterMissing { clip_id: Uuid, parameter_id: Uuid },
    #[error(
        "Clip {clip_id}: the curve of parameter {parameter_id} is a note value and may only hold from key to key."
    )]
    SteppedCurveNotHeld { clip_id: Uuid, parameter_id: Uuid },
    #[error("Clip {clip_id} of track {track_id}: {error}")]
    Clip {
        track_id: Uuid,
        clip_id: Uuid,
        error: ClipError,
    },
    #[error("Track {track_id} has more than {max} perform rows.", max = Track::MAX_PERFORM_ROWS)]
    TooManyPerformRows { track_id: Uuid },
    #[error("The perform rows of track {track_id} end with an empty row.")]
    TrailingEmptyPerformRow { track_id: Uuid },
    #[error("Program {program_id}: {error}")]
    Program {
        program_id: Uuid,
        error: ProgramError,
    },
    #[error("Program {program_id} names more than {max} cues.", max = Track::MAX_PERFORM_ROWS)]
    TooManyCueNames { program_id: Uuid },
    #[error("The cue names of program {program_id} end with a row without a name.")]
    TrailingUnnamedCue { program_id: Uuid },
    #[error("Cue {row} of program {program_id} has an empty name; a row without a name is null.", row = row + 1)]
    EmptyCueName { program_id: Uuid, row: usize },
    #[error("Clips {first} and {second} of track {track_id} overlap.")]
    ClipsOverlap {
        track_id: Uuid,
        first: Uuid,
        second: Uuid,
    },
    #[error(
        "Clip {clip_id} picks scene {scene_id}, which Scene group {group_id} does not have; a Scene clip plays only on the group whose scenes it picks."
    )]
    SceneOfAnotherGroup {
        clip_id: Uuid,
        scene_id: Uuid,
        group_id: Uuid,
    },
    #[error("Clip {clip_id}: a curve of scenes may only hold from key to key.")]
    SceneCurveNotHeld { clip_id: Uuid },
    #[error("Group {0} has no scene; a Scene clip needs one to pick.")]
    NoSceneToPick(Uuid),
    #[error(
        "Scene {scene_id} of Scene group {group_id} is picked by {clips} {noun}; a scene goes once no clip picks it.",
        noun = if *clips == 1 { "clip" } else { "clips" }
    )]
    ScenePlayed {
        group_id: Uuid,
        scene_id: Uuid,
        clips: usize,
    },
    #[error(
        "Stage {stage_id} assigns DMX values in the grid of group {group_id}, but only a Scene group has scenes to assign them to."
    )]
    AssignmentOutsideSceneGroup { stage_id: Uuid, group_id: Uuid },
    #[error(
        "Stage {stage_id} assigns DMX values to capability {instance_id}, which the grid of group {group_id} does not hold."
    )]
    AssignmentOutsideGrid {
        stage_id: Uuid,
        group_id: Uuid,
        instance_id: Uuid,
    },
    #[error(
        "Stage {stage_id} assigns a DMX value to scene {scene_id}, which Scene group {group_id} does not have."
    )]
    AssignmentOfUnknownScene {
        stage_id: Uuid,
        group_id: Uuid,
        scene_id: Uuid,
    },
    #[error(
        "Stage {stage_id} lists capability {instance_id} of group {group_id} without a DMX value for any scene; a capability nothing is assigned to has no entry."
    )]
    AssignmentWithoutScene {
        stage_id: Uuid,
        group_id: Uuid,
        instance_id: Uuid,
    },
    #[error("Clip {clip_id}, {parameter}: {error}")]
    ClipParameter {
        clip_id: Uuid,
        parameter: ClipParameterRef,
        error: ParameterError,
    },
    #[error("Clip {clip_id} has no {parameter}.")]
    ClipWithout {
        clip_id: Uuid,
        parameter: ClipParameterRef,
    },
    #[error(
        "Row {row} of track {track_id} holds a clip; a clip there takes other content, a new clip an empty row."
    )]
    PerformRowTaken { track_id: Uuid, row: usize },
    #[error("Row {row} of track {track_id} lies past the last perform row {last}.", last = Track::MAX_PERFORM_ROWS - 1)]
    PerformRowOutOfRange { track_id: Uuid, row: usize },
    #[error(
        "New clip {clip_id} on track {track_id} overlaps clip {other}; a new clip takes only free beats."
    )]
    NewClipOverlaps {
        track_id: Uuid,
        clip_id: Uuid,
        other: Uuid,
    },
}

/// What a clip plays that its track does not take.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::Display)]
pub enum WrongContent {
    #[strum(to_string = "a scene")]
    Scene,
    #[strum(to_string = "an effect")]
    Effect,
    #[strum(to_string = "an effect of another kind")]
    EffectOfAnotherType,
}
