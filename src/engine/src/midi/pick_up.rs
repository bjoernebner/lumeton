//! The pick-up of faders and knobs without a motor: a control acts only once it reaches the current
//! value, so the light never jumps.

use crate::model::{HueShift, Scale, Speed};
use strum::VariantArray;

/// How a fader's 0 to 127 maps onto its target.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FaderMapping {
    /// Blend and Master Dim, 0 to 1.
    Percent,
    /// The five steps of `speed`, each a fifth of the travel, 1x in the middle.
    Speed,
    /// 0 to 2, with 1 in the middle, where a knob has its detent.
    Scale,
    /// Half a turn back to half a turn on.
    HueShift,
}

const TOP: f64 = 127.0;
const LAST_SPEED_STEP: usize = Speed::VARIANTS.len() - 1;
const MIDDLE: f64 = 64.0;
const HALF_TURN: f64 = HueShift::MAX;
const ABOVE_ONE: f64 = Scale::MAX - 1.0;

/// The show and the live values store `f32`, so values this close count as equal.
const SAME: f64 = 1e-4;

impl FaderMapping {
    pub(crate) fn value(self, raw: u8) -> f64 {
        let raw = f64::from(raw);
        match self {
            Self::Percent => raw / TOP,
            Self::Speed => {
                let step = (raw * LAST_SPEED_STEP as f64 / TOP).round() as usize;
                Speed::VARIANTS[step.min(LAST_SPEED_STEP)].factor()
            }
            Self::Scale if raw <= MIDDLE => raw / MIDDLE,
            Self::Scale => 1.0 + ABOVE_ONE * (raw - MIDDLE) / (TOP - MIDDLE),
            Self::HueShift if raw <= MIDDLE => HALF_TURN * (raw / MIDDLE - 1.0),
            Self::HueShift => HALF_TURN * (raw - MIDDLE) / (TOP - MIDDLE),
        }
    }

    /// Where on the travel, 0 to 127, the value lies. `None` for a `speed` between two steps, which
    /// no fader reaches.
    fn position(self, value: f64) -> Option<f64> {
        Some(match self {
            Self::Percent => value * TOP,
            Self::Speed => {
                let step = Speed::VARIANTS
                    .iter()
                    .position(|speed| (speed.factor() - value).abs() < SAME)?;
                step as f64 * TOP / LAST_SPEED_STEP as f64
            }
            Self::Scale if value <= 1.0 => value * MIDDLE,
            Self::Scale => MIDDLE + (value - 1.0) / ABOVE_ONE * (TOP - MIDDLE),
            Self::HueShift if value <= 0.0 => (value / HALF_TURN + 1.0) * MIDDLE,
            Self::HueShift => MIDDLE + value / HALF_TURN * (TOP - MIDDLE),
        })
    }
}

/// The pick-up of one control. `T` names what it moves; when that changes, the control has to catch
/// the new value first.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct FaderPickUp<T> {
    target: T,
    last_raw: Option<u8>,
    /// The value the control last set. It keeps hold as long as the target still has it.
    set: Option<f64>,
}

impl<T: PartialEq + Copy> FaderPickUp<T> {
    pub(crate) fn new(target: T) -> Self {
        Self {
            target,
            last_raw: None,
            set: None,
        }
    }

    /// The value to set, or `None` while the control has not caught the current one. It catches it
    /// by reaching or passing it, and keeps it until something else moves the target.
    pub(crate) fn take(
        &mut self,
        target: T,
        mapping: FaderMapping,
        raw: u8,
        current: f64,
    ) -> Option<f64> {
        if self.target != target {
            *self = Self::new(target);
        }
        let value = mapping.value(raw);
        let at = mapping.position(current)?;
        let holds = self.set.is_some_and(|set| (set - current).abs() < SAME);
        let stands_on = (value - current).abs() < SAME;
        let passes = self
            .last_raw
            .is_some_and(|last| (f64::from(last) - at) * (f64::from(raw) - at) <= 0.0);
        self.last_raw = Some(raw);
        let caught = holds || stands_on || passes;
        self.set = caught.then_some(value);
        self.set
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fader_maps_its_travel_onto_the_value_of_its_target() {
        for (mapping, raw, value) in [
            (FaderMapping::Percent, 0, 0.0),
            (FaderMapping::Percent, 127, 1.0),
            (FaderMapping::Speed, 0, 0.25),
            (FaderMapping::Speed, 64, 1.0),
            (FaderMapping::Speed, 127, 4.0),
            (FaderMapping::Scale, 64, 1.0),
            (FaderMapping::Scale, 32, 0.5),
            (FaderMapping::Scale, 127, 2.0),
            (FaderMapping::HueShift, 0, -0.5),
            (FaderMapping::HueShift, 64, 0.0),
            (FaderMapping::HueShift, 127, 0.5),
        ] {
            assert!(
                (mapping.value(raw) - value).abs() < 1e-9,
                "{mapping:?} {raw}"
            );
        }
    }

    #[test]
    fn a_fader_acts_only_after_it_reaches_the_value_lumeton_has() {
        let mut pick_up = FaderPickUp::new(1);
        let percent = FaderMapping::Percent;
        assert_eq!(pick_up.take(1, percent, 10, 0.5), None);
        assert_eq!(pick_up.take(1, percent, 40, 0.5), None);
        let caught = pick_up.take(1, percent, 70, 0.5).unwrap();
        assert!(
            (caught - 70.0 / 127.0).abs() < 1e-9,
            "passing the value catches it"
        );
        assert!(pick_up.take(1, percent, 20, caught).is_some());
        // Something else moves the value, so the fader has to catch it again.
        assert_eq!(pick_up.take(1, percent, 30, 0.9), None);
        // The same after a change of target.
        let mut moved = FaderPickUp::new(1);
        assert!(
            moved.take(1, percent, 127, 1.0).is_some(),
            "standing on it catches it"
        );
        assert_eq!(moved.take(2, percent, 120, 0.2), None);
        let mut knob = FaderPickUp::new(1);
        assert_eq!(knob.take(1, FaderMapping::Speed, 64, 1.0), Some(1.0));
    }
}
