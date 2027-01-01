//! The mixer strips beside Mute and Solo: the Blend fader and the knobs of every group, and the
//! master.

use crate::value::{FractionOutOfRange, OutOfRange, Percent, shortest_f64};
use serde::{Deserialize, Serialize};
use strum::VariantArray;
use ts_rs::TS;

/// How fast the effects of a track run against the program. Stored as the factor, `0.5` for half
/// speed.
#[derive(
    strum::VariantArray, Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS,
)]
#[serde(try_from = "f64", into = "f64")]
#[ts(as = "f64")]
pub enum Speed {
    Quarter,
    Half,
    #[default]
    One,
    Double,
    Quadruple,
}

impl Speed {
    pub fn factor(self) -> f64 {
        match self {
            Self::Quarter => 0.25,
            Self::Half => 0.5,
            Self::One => 1.0,
            Self::Double => 2.0,
            Self::Quadruple => 4.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, thiserror::Error)]
#[error("Speed {0} is not one of the steps 0.25, 0.5, 1, 2 and 4.")]
pub struct NoSpeedStep(f64);

impl Speed {
    /// The track's own `speed` times the master `speed`, limited to the slowest and fastest step.
    pub fn with_master(self, master: Self) -> f64 {
        let slowest = Self::Quarter.factor();
        let fastest = Self::Quadruple.factor();
        (self.factor() * master.factor()).clamp(slowest, fastest)
    }
}

impl TryFrom<f64> for Speed {
    type Error = NoSpeedStep;

    fn try_from(factor: f64) -> Result<Self, NoSpeedStep> {
        Self::VARIANTS
            .iter()
            .copied()
            .find(|step| step.factor() == factor)
            .ok_or(NoSpeedStep(factor))
    }
}

impl From<Speed> for f64 {
    fn from(speed: Speed) -> Self {
        speed.factor()
    }
}

/// How far the lights of a track stand from the middle of each axis: 0 puts all of them in the
/// middle, 1 changes nothing, above 1 a place past an end is mirrored there.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(try_from = "f64", into = "f64")]
#[ts(as = "f64")]
pub struct Scale {
    factor: f32,
}

impl Scale {
    pub const MIN: f64 = 0.0;
    pub const MAX: f64 = 2.0;
    pub const ONE: Self = Self { factor: 1.0 };

    pub fn factor(self) -> f32 {
        self.factor
    }
}

impl Default for Scale {
    fn default() -> Self {
        Self::ONE
    }
}

impl TryFrom<f64> for Scale {
    type Error = OutOfRange;

    fn try_from(factor: f64) -> Result<Self, OutOfRange> {
        OutOfRange::check("Scale", factor, Self::MIN, Self::MAX).map(|factor| Self {
            factor: factor as f32,
        })
    }
}

impl From<Scale> for f64 {
    fn from(scale: Scale) -> Self {
        shortest_f64(scale.factor)
    }
}

/// How far the master `hue` turns every color, as a fraction of a turn from -0.5 to +0.5.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(try_from = "f64", into = "f64")]
#[ts(as = "f64")]
pub struct HueShift {
    turn: f32,
}

impl HueShift {
    /// Half a turn either way.
    pub const MAX: f64 = 0.5;
    pub const NONE: Self = Self { turn: 0.0 };

    pub fn turn(self) -> f32 {
        self.turn
    }

    /// `hue` turned by this shift.
    pub fn turned(self, hue: Percent) -> Percent {
        Percent::from_fraction((hue.fraction() + self.turn).rem_euclid(1.0))
    }
}

impl Default for HueShift {
    fn default() -> Self {
        Self::NONE
    }
}

/// The error names no number, because the user sees the value in degrees.
impl TryFrom<f64> for HueShift {
    type Error = FractionOutOfRange;

    fn try_from(turn: f64) -> Result<Self, FractionOutOfRange> {
        if (-Self::MAX..=Self::MAX).contains(&turn) {
            Ok(Self { turn: turn as f32 })
        } else {
            Err(FractionOutOfRange)
        }
    }
}

impl From<HueShift> for f64 {
    fn from(shift: HueShift) -> Self {
        shortest_f64(shift.turn)
    }
}

/// The strip of a group beside Mute and Solo, the same in every program. Scene groups have none,
/// because they set their DMX values as they are.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GroupMix {
    /// How strongly the track covers the ones below.
    pub blend: Percent,
    pub speed: Speed,
    pub scale: Scale,
}

impl GroupMix {
    /// Full blend, both knobs neutral.
    pub(crate) const NEUTRAL: Self = Self {
        blend: Percent::ONE,
        speed: Speed::One,
        scale: Scale::ONE,
    };
}

/// The master strip, one per show.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MixerMaster {
    pub master_dim: Percent,
    /// A factor on the `speed` of every track (`Speed::with_master`).
    pub speed: Speed,
    /// Scenes and Generic keep their values, because they are DMX values and not colors.
    pub hue: HueShift,
}

impl MixerMaster {
    /// Full light, both knobs neutral.
    pub(crate) const NEUTRAL: Self = Self {
        master_dim: Percent::ONE,
        speed: Speed::One,
        hue: HueShift::NONE,
    };
}

/// What the mixer knobs take, published in the catalog for the UI.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MixerKnobRules {
    /// Slowest first.
    pub speed_steps: &'static [Speed],
    pub max_scale: f64,
    /// In either direction, as a fraction of a turn.
    pub max_hue_shift: f64,
}

impl MixerKnobRules {
    pub(crate) fn allowed() -> Self {
        Self {
            speed_steps: Speed::VARIANTS,
            max_scale: Scale::MAX,
            max_hue_shift: HueShift::MAX,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_master_speed_multiplies_the_speed_of_a_track_within_the_steps() {
        for (track, master, factor) in [
            (Speed::One, Speed::Double, 2.0),
            (Speed::Half, Speed::Double, 1.0),
            (Speed::Double, Speed::Double, 4.0),
            (Speed::Quadruple, Speed::Double, 4.0),
            (Speed::Quarter, Speed::Half, 0.25),
            (Speed::Double, Speed::One, 2.0),
        ] {
            assert_eq!(track.with_master(master), factor, "{track:?} {master:?}");
        }
    }

    #[test]
    fn the_master_hue_turns_a_hue_around_the_circle() {
        let shift = |turn: f64| HueShift::try_from(turn).unwrap();
        let hue = Percent::from_fraction;
        for (from, by, to) in [
            (0.0, 0.25, 0.25),
            (0.9, 0.25, 0.15),
            (0.1, -0.25, 0.85),
            (0.5, 0.0, 0.5),
        ] {
            let turned = shift(by).turned(hue(from)).fraction();
            assert!((turned - to).abs() < 1e-6, "{from} by {by}: {turned}");
        }
    }

    #[test]
    fn a_knob_takes_only_the_speed_steps_and_a_scale_up_to_twice() {
        let speed = serde_json::from_str::<Speed>("0.25").unwrap();
        assert_eq!(speed, Speed::Quarter);
        assert_eq!(serde_json::to_string(&speed).unwrap(), "0.25");
        let scale = serde_json::from_str::<Scale>("0.3").unwrap();
        assert_eq!(serde_json::to_string(&scale).unwrap(), "0.3");
        let hue = serde_json::from_str::<HueShift>("-0.5").unwrap();
        assert_eq!(serde_json::to_string(&hue).unwrap(), "-0.5");
        let refusals = [
            (
                serde_json::from_str::<Speed>("3").map(|_| ()),
                "Speed 3 is not one of the steps 0.25, 0.5, 1, 2 and 4.",
            ),
            (
                serde_json::from_str::<Scale>("2.5").map(|_| ()),
                "Scale 2.5 is outside 0 to 2.",
            ),
            (
                serde_json::from_str::<HueShift>("0.6").map(|_| ()),
                "the value is outside its range",
            ),
        ];
        for (read, sentence) in refusals {
            let error = read.unwrap_err().to_string();
            assert!(error.starts_with(sentence), "{error}");
        }
    }
}
