use super::zone::{StageBox, StagePoint, ZoneAxis};
use crate::value::Percent;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum MaskShape {
    /// From nothing at the start of the axis to full at its end.
    Linear,
    /// Full in the middle, nothing at both ends.
    Mirrored,
}

/// How strongly the track of a zone group comes through across the box of its zone: a soft falloff
/// along one axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
pub(crate) struct Mask {
    pub axis: ZoneAxis,
    pub shape: MaskShape,
    /// Full where it was nothing, and the other way round.
    pub reverse: bool,
}

impl Mask {
    pub(crate) fn factor(&self, zone_box: &StageBox, point: StagePoint) -> Percent {
        let share = zone_box.share(point, self.axis);
        let falloff = match self.shape {
            MaskShape::Linear => share,
            MaskShape::Mirrored => 1.0 - (2.0 * share - 1.0).abs(),
        };
        let amount = if self.reverse { 1.0 - falloff } else { falloff };
        Percent::from_fraction(amount as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 8 m wide from -4 m, flat along the depth.
    const BOX: StageBox = StageBox {
        from: StagePoint::new(-4.0, 0.0, 0.0),
        to: StagePoint::new(4.0, 0.0, 3.0),
    };

    fn factor(axis: ZoneAxis, shape: MaskShape, reverse: bool, x: f64) -> f32 {
        let mask = Mask {
            axis,
            shape,
            reverse,
        };
        mask.factor(&BOX, StagePoint::new(x, 0.0, 0.0)).fraction()
    }

    #[test]
    fn a_linear_mask_rises_along_its_axis_and_a_mirrored_one_peaks_in_the_middle() {
        let linear = |x| factor(ZoneAxis::Width, MaskShape::Linear, false, x);
        assert_eq!([linear(-4.0), linear(-2.0), linear(4.0)], [0.0, 0.25, 1.0]);
        let mirrored = |x| factor(ZoneAxis::Width, MaskShape::Mirrored, false, x);
        assert_eq!(
            [mirrored(-4.0), mirrored(-2.0), mirrored(0.0), mirrored(4.0)],
            [0.0, 0.5, 1.0, 0.0]
        );
    }

    #[test]
    fn reverse_turns_the_falloff_around() {
        assert_eq!(factor(ZoneAxis::Width, MaskShape::Linear, true, -2.0), 0.75);
        assert_eq!(factor(ZoneAxis::Width, MaskShape::Mirrored, true, 0.0), 0.0);
    }

    #[test]
    fn along_an_axis_the_box_is_flat_on_every_light_stands_in_the_middle() {
        assert_eq!(factor(ZoneAxis::Depth, MaskShape::Linear, false, 3.0), 0.5);
        assert_eq!(
            factor(ZoneAxis::Depth, MaskShape::Mirrored, false, 3.0),
            1.0
        );
    }
}
