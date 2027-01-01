use crate::model::{AxisDegrees, Fixture, Rotation};

/// Rounding tips a horizontal beam by less than this.
const HORIZONTAL: f64 = 1e-9;

/// How a fixture body, or one part of it, is turned on the stage: the fixture's rotation (about the
/// stage axes X, then Y, then Z) with those of the parts down to it. Built once at compile time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mounting {
    body_to_stage: Rotation,
}

impl Mounting {
    /// Hangs and beams straight down.
    #[cfg(test)]
    pub(crate) const UNROTATED: Self = Self {
        body_to_stage: Rotation::NONE,
    };

    pub(crate) fn of(fixture: &Fixture) -> Self {
        Self::from_degrees(
            fixture.rotation_x_deg,
            fixture.rotation_y_deg,
            fixture.rotation_z_deg,
        )
    }

    pub(crate) fn from_degrees(x_deg: f64, y_deg: f64, z_deg: f64) -> Self {
        Self {
            body_to_stage: Rotation::from_degrees(AxisDegrees::new(x_deg, y_deg, z_deg)),
        }
    }

    /// The mounting of a part turned by `part` in this body.
    pub(crate) fn of_part(self, part: Rotation) -> Self {
        Self {
            body_to_stage: self.body_to_stage.with_inner(part),
        }
    }

    /// Whether the head beams above the horizontal at home.
    pub(crate) fn beams_up(self) -> bool {
        let [_, _, climb] = self.to_stage([0.0, 0.0, -1.0]);
        climb > HORIZONTAL
    }

    pub(crate) fn to_stage(self, v: [f64; 3]) -> [f64; 3] {
        self.body_to_stage.to_outer(v)
    }

    pub(crate) fn to_body(self, v: [f64; 3]) -> [f64; 3] {
        self.body_to_stage.to_body(v)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rounded(v: [f64; 3]) -> [f64; 3] {
        v.map(|value| (value * 1e9).round() / 1e9 + 0.0)
    }

    #[test]
    fn standing_turns_the_beam_up_and_the_body_sees_the_room_upside_down() {
        let standing = Mounting::from_degrees(180.0, 0.0, 0.0);
        assert_eq!(
            rounded(standing.to_stage([0.0, 0.0, -1.0])),
            [0.0, 0.0, 1.0]
        );
        assert_eq!(rounded(standing.to_body([0.0, 1.0, 0.0])), [0.0, -1.0, 0.0]);
    }

    #[test]
    fn a_part_tipped_in_a_standing_body_sees_the_room_through_both_turns() {
        let standing = Mounting::from_degrees(180.0, 0.0, 0.0);
        let tipped = standing.of_part(Rotation::from_degrees(AxisDegrees::new(90.0, 0.0, 0.0)));
        // The part beams along its own -Z. Tipped a quarter about X that is the body's +Y, which a
        // standing body turns to the stage's -Y.
        assert_eq!(rounded(tipped.to_stage([0.0, 0.0, -1.0])), [0.0, -1.0, 0.0]);
    }
}
