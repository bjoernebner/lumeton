//! The parameters of a clip: one per parameter of its effect, either a fixed value or a curve.

use super::clip::Automation;
use super::effect::PinValue;
use crate::value::{Interpolate, Milliseconds, NoteValue, Percent, Segment, Step};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

/// A curve counts from the content start of the clip.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[serde(bound(deserialize = "T: Deserialize<'de> + Copy"))]
pub(crate) enum ParameterSetting<T> {
    Value(T),
    Curve(Automation<T>),
}

impl<T: Copy> ParameterSetting<T> {
    pub(crate) fn curve(&self) -> Option<&Automation<T>> {
        match self {
            Self::Value(_) => None,
            Self::Curve(curve) => Some(curve),
        }
    }

    pub(crate) fn map_values<U: Copy>(&self, map: impl Fn(T) -> U) -> ParameterSetting<U> {
        match self {
            Self::Value(value) => ParameterSetting::Value(map(*value)),
            Self::Curve(curve) => ParameterSetting::Curve(curve.map_values(map)),
        }
    }

    /// [`ParameterSetting::map_values`] with a `map` that can fail.
    pub(crate) fn try_map_values<U: Copy, E>(
        &self,
        map: impl Fn(T) -> Result<U, E>,
    ) -> Result<ParameterSetting<U>, E> {
        Ok(match self {
            Self::Value(value) => ParameterSetting::Value(map(*value)?),
            Self::Curve(curve) => ParameterSetting::Curve(curve.try_map_values(map)?),
        })
    }

    /// The fixed value, or that of each key.
    pub(crate) fn values(&self) -> Vec<T> {
        match self {
            Self::Value(value) => vec![*value],
            Self::Curve(curve) => curve.keys().map(|key| key.value).collect(),
        }
    }

    /// Whether each key holds until the next one.
    pub(crate) fn keys_hold(&self) -> bool {
        self.curve()
            .is_none_or(|curve| curve.keys().all(|key| key.out_segment == Segment::Hold))
    }

    pub(super) fn set_value(&mut self, value: T) -> Result<(), ParameterError> {
        match self {
            Self::Value(found) => {
                *found = value;
                Ok(())
            }
            Self::Curve(_) => Err(ParameterError::FollowsCurve),
        }
    }
}

impl<T: Interpolate> ParameterSetting<T> {
    /// The fixed value, or the one a curve has at the content start.
    pub(crate) fn fixed_value(&self) -> T {
        match self {
            Self::Value(value) => *value,
            Self::Curve(curve) => curve.value_at(0.0),
        }
    }

    /// The light does not change: the new curve gets one key with the fixed value, and a curve
    /// leaves its value at the content start.
    pub(super) fn set_follows_curve(&mut self, follows_curve: bool) {
        match (&*self, follows_curve) {
            (Self::Value(value), true) => *self = Self::Curve(Automation::holding(*value)),
            (Self::Curve(_), false) => *self = Self::Value(self.fixed_value()),
            _ => {}
        }
    }
}

/// The value of one parameter, by its unit. A color has two parameters, each a `percent`. Whether a
/// percent is a hue says the effect; the curve of a hue takes the shorter way around the circle.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(crate) enum ClipParameter {
    Percent(ParameterSetting<Percent>),
    Milliseconds(ParameterSetting<Milliseconds>),
    Step(ParameterSetting<Step>),
    /// Every key holds until the next one.
    NoteValue(ParameterSetting<NoteValue>),
}

/// A fixed value tagged with its unit: `{"percent": 0.4}`. A Scene clip takes the id of a scene as
/// `sceneId`.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum FixedValue {
    Percent(Percent),
    Milliseconds(Milliseconds),
    Step(Step),
    NoteValue(NoteValue),
    SceneId(Uuid),
}

impl ClipParameter {
    /// The parameter of a new clip, from the default of the Control.
    pub(crate) fn holding(default: PinValue) -> Self {
        match default {
            PinValue::Percent(value) => Self::Percent(ParameterSetting::Value(value)),
            PinValue::NoteValue(value) => Self::NoteValue(ParameterSetting::Value(value)),
            PinValue::Step(value) => Self::Step(ParameterSetting::Value(value)),
            PinValue::Milliseconds(value) => Self::Milliseconds(ParameterSetting::Value(value)),
        }
    }

    pub(crate) fn same_kind(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }

    /// See [`ParameterSetting::fixed_value`].
    pub(crate) fn fixed_value(&self) -> PinValue {
        match self {
            Self::Percent(setting) => PinValue::Percent(setting.fixed_value()),
            Self::Milliseconds(setting) => PinValue::Milliseconds(setting.fixed_value()),
            Self::Step(setting) => PinValue::Step(setting.fixed_value()),
            Self::NoteValue(setting) => PinValue::NoteValue(setting.fixed_value()),
        }
    }

    /// See [`ParameterSetting::set_follows_curve`].
    pub(crate) fn set_follows_curve(&mut self, follows_curve: bool) {
        match self {
            Self::Percent(setting) => setting.set_follows_curve(follows_curve),
            Self::Milliseconds(setting) => setting.set_follows_curve(follows_curve),
            Self::Step(setting) => setting.set_follows_curve(follows_curve),
            Self::NoteValue(setting) => setting.set_follows_curve(follows_curve),
        }
    }

    /// Refused while the parameter follows a curve.
    pub(crate) fn set_value(&mut self, value: FixedValue) -> Result<(), ParameterError> {
        match (self, value) {
            (Self::Percent(setting), FixedValue::Percent(value)) => setting.set_value(value),
            (Self::Milliseconds(setting), FixedValue::Milliseconds(value)) => {
                setting.set_value(value)
            }
            (Self::Step(setting), FixedValue::Step(value)) => setting.set_value(value),
            (Self::NoteValue(setting), FixedValue::NoteValue(value)) => setting.set_value(value),
            _ => Err(ParameterError::KindMismatch),
        }
    }

    /// Whether every key of a note value holds until the next one, since nothing lies between two
    /// note values. Other kinds always pass.
    pub(crate) fn stepped_keys_hold(&self) -> bool {
        match self {
            Self::NoteValue(setting) => setting.keys_hold(),
            Self::Percent(_) | Self::Milliseconds(_) | Self::Step(_) => true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ParameterError {
    #[error("Value does not fit the kind of this parameter.")]
    KindMismatch,
    #[error("The value follows a curve in this clip; a curve takes no fixed value.")]
    FollowsCurve,
}

#[cfg(test)]
mod tests {
    use super::{ClipParameter, FixedValue, ParameterError, ParameterSetting};
    use crate::model::PinValue;
    use crate::persistence::from_json;
    use crate::value::Percent;
    use serde_json::json;

    fn level(fraction: f32) -> ClipParameter {
        ClipParameter::holding(PinValue::Percent(Percent::from_fraction(fraction)))
    }

    #[test]
    fn a_percent_is_stored_as_its_fraction_whether_it_is_a_level_or_a_hue() {
        let mut parameter = level(0.5833);
        let stored = serde_json::to_value(&parameter).unwrap();
        assert_eq!(stored, json!({"kind": "percent", "value": 0.5833}));
        assert_eq!(from_json::<ClipParameter>(stored).unwrap(), parameter);
        parameter.set_follows_curve(true);
        let stored = serde_json::to_value(&parameter).unwrap();
        assert_eq!(stored["curve"]["keys"][0]["value"], 0.5833);
        assert_eq!(from_json::<ClipParameter>(stored).unwrap(), parameter);
        assert!(from_json::<ClipParameter>(json!({"kind": "percent", "value": 1.5})).is_err());
        assert!(from_json::<ClipParameter>(json!({"kind": "hue", "value": 0.5})).is_err());
    }

    #[test]
    fn a_parameter_takes_a_value_of_its_unit() {
        let percent: FixedValue = serde_json::from_str(r#"{"percent": 0.4}"#).unwrap();
        let step: FixedValue = serde_json::from_str(r#"{"step": 4}"#).unwrap();
        let mut parameter = level(0.0);
        assert_eq!(parameter.set_value(step), Err(ParameterError::KindMismatch));
        parameter.set_value(percent).unwrap();
        assert_eq!(parameter, level(0.4));
        assert!(serde_json::from_str::<FixedValue>(r#"{"percent": 40}"#).is_err());
        assert!(serde_json::from_str::<FixedValue>(r#"{"hue": 0.4}"#).is_err());
    }

    #[test]
    fn a_control_is_a_value_or_a_curve_never_both() {
        let both = json!({
            "kind": "percent",
            "value": 0.4,
            "curve": { "keys": [] },
        });
        assert!(from_json::<ClipParameter>(both).is_err());
        assert_eq!(
            from_json::<ClipParameter>(json!({"kind": "percent", "value": 0.4})).unwrap(),
            ClipParameter::Percent(ParameterSetting::Value(Percent::from_fraction(0.4)))
        );
    }
}
