use super::{Interpolate, OutOfRange};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A fraction of 1: a level, a saturation, a position, a hue or a temperature. Percent and degrees
/// exist only in the UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd, TS)]
#[ts(as = "f32")]
pub struct Percent {
    value: f32,
}

impl Percent {
    pub const ZERO: Self = Self { value: 0.0 };
    pub const HALF: Self = Self { value: 0.5 };
    pub const ONE: Self = Self { value: 1.0 };

    /// Clamps into 0..=1; NaN becomes 0.
    pub fn from_fraction(value: f32) -> Self {
        if value.is_nan() {
            return Self::ZERO;
        }
        Self {
            value: value.clamp(0.0, 1.0),
        }
    }

    /// Clamps into 0..=100; NaN becomes 0.
    pub fn from_percent(percent: f64) -> Self {
        Self::from_fraction((percent / 100.0) as f32)
    }

    pub fn fraction(self) -> f32 {
        self.value
    }

    pub fn multiply_with(self, other: Self) -> Self {
        Self::from_fraction(self.value * other.value)
    }

    /// The shortest number that gives back exactly this value, `0.15` and not `0.15000000596`, so
    /// the light never changes on a round trip.
    fn written(self) -> f64 {
        shortest_f64(self.value)
    }
}

/// The shortest number that reads back as the same `f32`.
pub(crate) fn shortest_f64(value: f32) -> f64 {
    // The text of an `f32` is already the shortest.
    match value.to_string().parse::<f64>() {
        Ok(short) if short as f32 == value => short,
        _ => f64::from(value),
    }
}

/// The text names no number, because the user sees the value in percent or degrees.
#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
#[error("the value is outside its range")]
pub struct FractionOutOfRange;

impl Serialize for Percent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f64(self.written())
    }
}

impl<'de> Deserialize<'de> for Percent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = f64::deserialize(deserializer)?;
        if (0.0..=1.0).contains(&value) {
            Ok(Self::from_fraction(value as f32))
        } else {
            Err(serde::de::Error::custom(FractionOutOfRange))
        }
    }
}

impl Interpolate for Percent {
    fn interpolate_toward(self, toward: Self, weight: Percent) -> Self {
        Self::from_fraction(self.value + weight.value * (toward.value - self.value))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(transparent)]
#[ts(as = "i32")]
pub struct Seed {
    value: i32,
}

impl Seed {
    pub fn new(value: i32) -> Self {
        Self { value }
    }

    pub fn value(self) -> i32 {
        self.value
    }
}

/// A whole number: counted cycles, or how many lights a chase lights at once. A stored one is 0 or
/// more. Counted cycles are below 0 in the part of a clip that lies before the start of its content.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS,
)]
#[serde(try_from = "i32", into = "i32")]
#[ts(as = "u32")]
pub struct Step {
    value: i32,
}

impl Step {
    pub const MIN: i32 = 0;
    pub const MAX: i32 = i32::MAX;

    pub fn new(value: i32) -> Self {
        Self { value }
    }

    pub fn of_whole(count: f64) -> Self {
        // A float cast to an integer saturates at both ends and turns NaN into 0.
        Self::new(count.floor() as i32)
    }

    pub fn value(self) -> i32 {
        self.value
    }
}

impl TryFrom<i32> for Step {
    type Error = OutOfRange;

    fn try_from(value: i32) -> Result<Self, OutOfRange> {
        OutOfRange::check("Step", value, Self::MIN, Self::MAX).map(Self::new)
    }
}

impl From<Step> for i32 {
    fn from(step: Step) -> Self {
        step.value
    }
}

impl Interpolate for Step {
    fn interpolate_toward(self, toward: Self, weight: Percent) -> Self {
        let current = f64::from(self.value);
        let mixed = current + f64::from(weight.fraction()) * (f64::from(toward.value) - current);
        Self::of_whole(mixed + 0.5)
    }
}

/// Which light of how many a light is along one axis, counted from 0. Lights at the same place
/// share the index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightIndex {
    index: u32,
    count: u32,
}

impl LightIndex {
    /// For an axis the form does not have.
    pub const ONLY: Self = Self { index: 0, count: 1 };

    /// At least one light; an index past the end becomes the last one.
    pub fn new(index: u32, count: u32) -> Self {
        let count = count.max(1);
        Self {
            index: index.min(count - 1),
            count,
        }
    }

    pub fn index(self) -> u32 {
        self.index
    }

    pub fn count(self) -> u32 {
        self.count
    }
}

impl Default for LightIndex {
    fn default() -> Self {
        Self::ONLY
    }
}

/// One raw DMX byte, as a stage assigns it to a scene of a Scene group.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[serde(try_from = "i32", into = "u8")]
#[ts(as = "u8")]
pub struct DmxValue {
    value: u8,
}

impl DmxValue {
    pub const MIN: i32 = 0;
    pub const MAX: i32 = 255;

    pub fn new(value: i32) -> Self {
        Self {
            value: value.clamp(Self::MIN, Self::MAX) as u8,
        }
    }

    pub fn value(self) -> u8 {
        self.value
    }
}

impl TryFrom<i32> for DmxValue {
    type Error = OutOfRange;

    fn try_from(value: i32) -> Result<Self, OutOfRange> {
        OutOfRange::check("DMX value", value, Self::MIN, Self::MAX).map(Self::new)
    }
}

impl From<DmxValue> for u8 {
    fn from(value: DmxValue) -> Self {
        value.value
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(try_from = "i32", into = "i32")]
#[ts(as = "i32")]
pub struct Milliseconds {
    value: u16,
}

impl Milliseconds {
    pub const MIN: i32 = 1;
    pub const MAX: i32 = 60_000;

    pub fn new(value: i32) -> Self {
        Self {
            value: value.clamp(Self::MIN, Self::MAX) as u16,
        }
    }

    pub fn value(self) -> i32 {
        i32::from(self.value)
    }
}

impl TryFrom<i32> for Milliseconds {
    type Error = OutOfRange;

    fn try_from(value: i32) -> Result<Self, OutOfRange> {
        OutOfRange::check("Duration", value, Self::MIN, Self::MAX).map(Self::new)
    }
}

impl From<Milliseconds> for i32 {
    fn from(value: Milliseconds) -> Self {
        value.value()
    }
}

impl Interpolate for Milliseconds {
    fn interpolate_toward(self, toward: Self, weight: Percent) -> Self {
        Self::new(interpolate_rounded(self.value(), toward.value(), weight))
    }
}

fn interpolate_rounded(current: i32, toward: i32, weight: Percent) -> i32 {
    let current = current as f32;
    let toward = toward as f32;
    let mixed = current + weight.fraction() * (toward - current);
    mixed.round() as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every f32 fraction from 0 to 1 in steps of a ten-thousandth, plus awkward ones.
    fn fractions() -> impl Iterator<Item = f32> {
        (0..=10_000).map(|step| step as f32 / 10_000.0).chain([
            0.13333334,
            0.000_001,
            0.583_3,
            1.0 / 3.0,
            f32::MIN_POSITIVE,
        ])
    }

    #[test]
    fn a_percent_is_written_as_its_fraction_and_comes_back_exactly() {
        for fraction in fractions() {
            let percent = Percent::from_fraction(fraction);
            let text = serde_json::to_string(&percent).unwrap();
            let back: Percent = serde_json::from_str(&text).unwrap();
            assert_eq!(back, percent, "{text}");
        }
        let written = |fraction| serde_json::to_string(&Percent::from_fraction(fraction)).unwrap();
        assert_eq!(written(0.15), "0.15");
        assert_eq!(written(0.65), "0.65");
        assert_eq!(written(1.0), "1.0");
        assert_eq!(written(0.13333334), "0.13333334");
        assert_eq!(
            serde_json::to_value(Percent::from_fraction(0.15)).unwrap(),
            serde_json::json!(0.15)
        );
        assert_eq!(
            serde_json::from_str::<Percent>("1.5")
                .err()
                .unwrap()
                .to_string(),
            "the value is outside its range"
        );
        assert!(serde_json::from_str::<Percent>("-0.1").is_err());
    }

    #[test]
    fn a_step_is_any_whole_number_from_0_and_nothing_else() {
        assert_eq!(serde_json::from_str::<Step>("0").unwrap(), Step::new(0));
        assert_eq!(
            serde_json::from_str::<Step>("2147483647").unwrap(),
            Step::new(i32::MAX)
        );
        assert_eq!(
            serde_json::to_string(&Step::new(3_600_000)).unwrap(),
            "3600000"
        );
        for text in ["-1", "1.5", "2147483648", "\"3\""] {
            assert!(serde_json::from_str::<Step>(text).is_err(), "{text}");
        }
        assert_eq!(Step::of_whole(-0.5), Step::new(-1));
        assert_eq!(Step::of_whole(7.9), Step::new(7));
        assert_eq!(Step::of_whole(1e12), Step::new(i32::MAX));
    }

    #[test]
    fn whole_numbers_interpolate_rounding_half_away_from_zero() {
        assert_eq!(
            Step::new(0)
                .interpolate_toward(Step::new(1), Percent::from_fraction(0.5))
                .value(),
            1
        );
        assert_eq!(
            Step::new(2_000_000_000)
                .interpolate_toward(Step::new(2_000_000_001), Percent::from_fraction(0.4))
                .value(),
            2_000_000_000
        );
        assert_eq!(
            Milliseconds::new(1)
                .interpolate_toward(Milliseconds::new(2), Percent::from_fraction(0.5))
                .value(),
            2
        );
    }
}
