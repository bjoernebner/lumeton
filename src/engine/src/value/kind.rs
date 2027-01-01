use super::{LightIndex, Milliseconds, NoteValue, Percent, Seed, Step};
use serde::Serialize;
use strum::VariantArray;
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, TS, VariantArray)]
#[serde(rename_all = "camelCase")]
pub enum ValueKind {
    Percent,
    NoteValue,
    Step,
    Milliseconds,
    Seed,
    LightIndex,
}

/// The inclusive range a user can enter. `unit` is printed after the number (`40 ms`) where it
/// needs one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub(crate) struct ValueRange {
    pub min: f64,
    pub max: f64,
    pub integral: bool,
    pub unit: Option<&'static str>,
}

impl ValueRange {
    /// Levels, hues and temperatures are fractions of 1 in files and messages.
    const PERCENT: Self = Self {
        min: 0.0,
        max: 1.0,
        integral: false,
        unit: None,
    };

    fn whole(min: impl Into<f64>, max: impl Into<f64>) -> Self {
        Self {
            min: min.into(),
            max: max.into(),
            integral: true,
            unit: None,
        }
    }

    fn in_unit(self, unit: &'static str) -> Self {
        Self {
            unit: Some(unit),
            ..self
        }
    }
}

/// The range of every value kind a user can enter, published in the catalog for the UI. For a note
/// value it is the range of numerator and denominator. A LightIndex only travels on wires, so it
/// has none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ValueRanges {
    pub percent: ValueRange,
    pub note_value: ValueRange,
    pub step: ValueRange,
    pub milliseconds: ValueRange,
    pub seed: ValueRange,
}

impl ValueRanges {
    pub(crate) fn all() -> Self {
        Self {
            percent: ValueRange::PERCENT,
            note_value: ValueRange::whole(NoteValue::MIN_TERM, NoteValue::MAX_TERM),
            step: ValueRange::whole(Step::MIN, Step::MAX),
            milliseconds: ValueRange::whole(Milliseconds::MIN, Milliseconds::MAX).in_unit("ms"),
            seed: ValueRange::whole(i32::MIN, i32::MAX),
        }
    }
}

/// A value of any kind, as it flows through pins, wires and controls.
#[derive(Clone, Copy, Debug, PartialEq, derive_more::From, derive_more::TryInto)]
pub enum Value {
    Percent(Percent),
    NoteValue(NoteValue),
    Step(Step),
    Milliseconds(Milliseconds),
    Seed(Seed),
    LightIndex(LightIndex),
}

impl Value {
    pub fn kind(self) -> ValueKind {
        match self {
            Self::Percent(_) => ValueKind::Percent,
            Self::NoteValue(_) => ValueKind::NoteValue,
            Self::Step(_) => ValueKind::Step,
            Self::Milliseconds(_) => ValueKind::Milliseconds,
            Self::Seed(_) => ValueKind::Seed,
            Self::LightIndex(_) => ValueKind::LightIndex,
        }
    }

    /// `None` when the value is of another kind.
    pub fn to<T: TypedValue>(self) -> Option<T> {
        T::try_from(self).ok()
    }
}

/// A value type with a fixed kind, so generic code can move it in and out of [`Value`].
pub trait TypedValue: Copy + Into<Value> + TryFrom<Value> {
    const KIND: ValueKind;
}

impl TypedValue for Percent {
    const KIND: ValueKind = ValueKind::Percent;
}

impl TypedValue for NoteValue {
    const KIND: ValueKind = ValueKind::NoteValue;
}

impl TypedValue for Step {
    const KIND: ValueKind = ValueKind::Step;
}

impl TypedValue for Milliseconds {
    const KIND: ValueKind = ValueKind::Milliseconds;
}

impl TypedValue for Seed {
    const KIND: ValueKind = ValueKind::Seed;
}

impl TypedValue for LightIndex {
    const KIND: ValueKind = ValueKind::LightIndex;
}
