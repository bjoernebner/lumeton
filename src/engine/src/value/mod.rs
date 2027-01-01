//! The value types a show works with. Each kind is its own type, so milliseconds can never be wired
//! where a percent is expected.

mod automation;
mod bpm;
mod color;
mod gradient;
mod kind;
mod motion;
mod note_value;
mod range;
mod scalar;

pub(crate) use automation::{AutomationKey, Segment, sample_keys, sorted_keys};
pub(crate) use bpm::Bpm;
pub(crate) use color::{COLD_WHITE, Color, Hue, WARM_WHITE, WARM_WHITE_HUE, WHITE_SATURATION};
pub(crate) use gradient::{GradientError, GradientStop, GradientStops, gradient_color};
pub(crate) use kind::{TypedValue, Value, ValueKind, ValueRanges};
pub(crate) use motion::Motion;
pub(crate) use note_value::NoteValue;
pub(crate) use range::OutOfRange;
pub(crate) use scalar::{
    DmxValue, FractionOutOfRange, LightIndex, Milliseconds, Percent, Seed, Step, shortest_f64,
};

/// Values that can glide from one to another.
pub(crate) trait Interpolate: Copy {
    /// `weight` 0 keeps `self`, 1 reaches `toward`.
    fn interpolate_toward(self, toward: Self, weight: Percent) -> Self;
}
