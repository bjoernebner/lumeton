//! The show as the user edits it and the files store it. Every edit goes through `Show` and its
//! checks (`show/edit/`, `show/check.rs`), so a show in memory is always valid. Nothing here plays:
//! `compile` turns a show into the form `runtime` computes with.

mod blend_mode;
mod clip;
mod clip_parameter;
mod effect;
mod fixture;
mod fixture_patch;
mod fixture_type;
mod gobo_image;
mod group;
mod group_assignment;
mod history;
mod mask;
mod mixer;
mod mode;
mod program;
mod removal_block;
mod rotation;
mod scene;
mod show;
mod stage;
mod track;
mod zone;

pub(crate) use blend_mode::{BlendMode, BlendModeRules};
pub(crate) use clip::{Automation, Clip, ClipContent, ClipParameterRef, PlayMode};
pub(crate) use clip_parameter::{ClipParameter, FixedValue, ParameterSetting};
pub(crate) use effect::{
    ControlNode, EditorPosition, Effect, EffectError, EffectFile, EffectType, MissingPin, Node,
    PaletteControl, PaletteGradient, PaletteNode, PaletteOutput, PalettePlace, Parameter, Pin,
    PinSource, PlaceNode, PlacedNode, Wire, palette, palette_control, palette_gradient,
    palette_output, palette_place,
};
pub(crate) use fixture::{CapabilityInstance, Fixture};
pub(crate) use fixture_patch::FixturePatch;
pub(crate) use fixture_type::{FixtureSource, SourceFormat};

// Production code reads these from files and messages and never names them.
#[cfg(test)]
pub(crate) use self::{
    clip::{ArrangedClip, ClipEffect, PerformClip},
    effect::{ControlKind, EffectEdit, PinAddress, PinValue},
    fixture::FixtureNumber,
    fixture_patch::PatchProblem,
    fixture_type::FixtureTypeEdit,
    group::{GroupContent, GroupHolds},
    group_assignment::{GroupAssignment, ZoneGroupAssignment},
    mask::MaskShape,
    program::Marker,
    scene::{ClipScene, Scene},
    show::{AddedClip, ClipPlace, NewClipContent},
    stage::{ShowSetup, StageSize},
    zone::{Zone, ZoneAxis, ZoneBox},
};
#[cfg(test)]
pub(crate) use fixture_type::test_types;
pub(crate) use fixture_type::{
    AxisLengths, AxisTravel, Capability, CapabilityBody, CapabilityColor, ChannelRange, Channels,
    DmxRange, FixturePart, FixtureType, FixtureTypeError, FixtureTypeFile, FixtureTypeRules,
    HeldBy, LevelPlay, MotionAxis, PartPose, Setting, UsedSpan, find_part,
};
pub(crate) use fixture_type::{FixtureTypeWarning, TypeProblem};
pub(crate) use gobo_image::GoboImage;
pub(crate) use group::{Group, GroupType, MotionMapping};
pub(crate) use group_assignment::{GroupGrid, MotionInvert};
pub(crate) use history::History;
pub(crate) use mask::Mask;
pub(crate) use mixer::{GroupMix, HueShift, MixerKnobRules, MixerMaster, Scale, Speed};
pub(crate) use mode::{Axis, Direction, Form, HoldsKind, Mode, ModeAxis};
pub(crate) use program::{
    Meter, MeterDenominator, MeterNumerator, Program, ProgramError, ProgramRules,
};
pub(crate) use removal_block::RemovalBlock;
pub(crate) use rotation::{AxisDegrees, Rotation};
#[cfg(test)]
pub(crate) use show::WrongContent;
pub(crate) use show::{
    GroupsOnStage, ObjectKind, Show, ShowEdit, ShowError, ShowFile, ShowRules, StageFile,
};
pub(crate) use stage::Stage;
pub(crate) use track::Track;
pub(crate) use zone::{StageBox, StagePoint};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Where the engine takes new ids from. The session hands in random ones, a test a counter, so it
/// can compare results.
pub(crate) type NewId<'a> = &'a mut dyn FnMut() -> uuid::Uuid;

/// The color of a group and its tracks: 12 hues, each readable as a clip with dark text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum AccentColor {
    Red,
    Orange,
    Amber,
    Yellow,
    Lime,
    Green,
    Teal,
    Cyan,
    Blue,
    Indigo,
    Violet,
    Pink,
}
