//! The show in the form one frame computes with, and the frame itself. `compile` builds a
//! `CompiledShow`, which the frame thread owns, and a `LiveProgram`, which it shares with the
//! session through atomics. `tick` mixes the tracks, packs the DMX bytes and records the FX chain.
//! The frame thread never allocates, frees, locks or does I/O.

mod arrangement_beat;
mod automation;
mod beat_clock;
mod clip;
mod color_mixer;
mod effect;
mod effect_preview;
mod fx_chain;
mod group;
mod head_aim;
mod instance;
mod live_parameter;
mod live_program;
mod mixer_knobs;
mod motion;
mod mounting;
mod patched;
mod perform;
mod preview;
mod show;
mod tap_run;
mod target;
mod tempo_map;
mod tick;
mod track;
mod transport;

pub(crate) use beat_clock::{BeatClock, ExternalClock, Nudge};
pub(crate) use clip::{CompiledArrangedClip, CompiledClip};
pub(crate) use effect::{CompiledEffect, EffectPlan, EffectStep};
pub(crate) use effect_preview::{
    CompiledEffectPreview, EffectPreviewClock, EffectPreviewFrame, EffectPreviewSource,
    EffectPreviewView,
};
pub(crate) use fx_chain::{FxChain, FxChainHold, FxChainView};
pub(crate) use group::{CompiledGroup, CompiledGroupMember, GridPosition, SceneDmx};
pub(crate) use head_aim::{HeadAngles, aimed_bytes, fixture_bytes_at};
pub(crate) use instance::CompiledInstance;
pub(crate) use live_parameter::{LiveCell, LivePacked, LiveParameter, LiveParameterKind};
pub(crate) use live_program::{
    GroupStrip, LiveMixer, LiveProgram, MasterStrip, ParameterSample, StripMix, TrackClips,
};
pub(crate) use motion::{MotionStretch, MotionTravel};
pub(crate) use mounting::Mounting;
pub(crate) use patched::{PatchedRange, PatchedSetting};
pub(crate) use perform::{
    CompiledPerform, CompiledPerformClip, LaunchOrStop, PerformLaunch, PerformNow, PerformState,
    PerformWaiting, TrackPerformView,
};
pub(crate) use preview::{
    BeamPlan, FixturePreview, FixturePreviewPlan, GoboPreview, GoboStretch, LightPlan,
    MotionPreviewPlan, RangeOffDefault, previews_from_dmx,
};
pub(crate) use show::{CompiledShow, Mix, Mixes};
pub(crate) use tap_run::TapRun;
pub(crate) use target::{
    ChannelCapability, ColorOutput, ColorTarget, DimOutput, DimTarget, GenericTarget, MotionTarget,
    Target, WheelSetting,
};
pub(crate) use tempo_map::{Bar, TempoMap, TempoMapSegment};
pub(crate) use tick::{FrameConsole, FramePosition, HeldBytes, LiveOutput, tick};
pub(crate) use track::CompiledTrack;
pub(crate) use transport::Transport;

/// Reads an entry at an index that compile worked out. A wrong index is a bug in compile: debug
/// builds stop here, a release plays on without the entry.
fn at<T>(list: &[T], place: usize) -> Option<&T> {
    debug_assert!(place < list.len(), "no entry {place} of {}", list.len());
    list.get(place)
}

/// [`at`] for writing.
fn at_mut<T>(list: &mut [T], place: usize) -> Option<&mut T> {
    debug_assert!(place < list.len(), "no entry {place} of {}", list.len());
    list.get_mut(place)
}

// Only tests name these.
#[cfg(test)]
pub(crate) use self::{
    effect_preview::{EFFECT_PREVIEW_COLUMNS, MOTION_PREVIEW_COLUMNS},
    preview::LightPreview,
};
