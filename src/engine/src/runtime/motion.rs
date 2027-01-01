//! Turns the motion of effects into the travel of a head. Effects give angles; each track maps them
//! onto the travel as its group says, the tracks mix in travel, and one clip at the end gives the
//! DMX levels.

use crate::model::{AxisTravel, MotionInvert, MotionMapping};
use crate::runtime::mounting::Mounting;
use crate::value::{Motion, Percent};

/// Pan and tilt each span a whole turn from 0 to 1.
const FULL_TURN_DEG: f64 = 360.0;

/// Below this a direction lies on the pan axis, where any pan fits.
const ON_PAN_AXIS: f64 = 1e-9;

/// A place on one axis of the travel, 0 at the DMX start and 1 at the end. While the tracks mix it
/// may leave that range, because clipping after each track would make the result depend on where it
/// was clipped.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(crate) struct TravelLevel(f32);

impl TravelLevel {
    pub(crate) const fn new(level: f32) -> Self {
        Self(level)
    }

    pub(crate) fn value(self) -> f32 {
        self.0
    }

    pub(crate) fn interpolate_toward(self, toward: Self, weight: Percent) -> Self {
        Self(self.0 + weight.fraction() * (toward.0 - self.0))
    }

    /// The DMX level, limited to what the head can reach.
    pub(crate) fn clipped(self) -> Percent {
        Percent::from_fraction(self.0)
    }
}

/// A missing axis stands at 0 degrees.
#[derive(Clone, Copy, Debug)]
pub(crate) struct MotionTravel {
    pub pan: Option<AxisTravel>,
    pub tilt: Option<AxisTravel>,
}

/// A missing axis gives 0.
fn axis_level(travel: Option<AxisTravel>, degrees: f64) -> f32 {
    travel.map_or(0.0, |travel| travel.level_for_degrees(degrees) as f32)
}

impl MotionTravel {
    /// 0 degrees on both axes.
    pub(crate) fn home(self) -> [TravelLevel; 2] {
        self.levels_for_degrees(0.0, 0.0)
    }

    /// `pan_deg` and `tilt_deg` count from home.
    pub(crate) fn levels_for_degrees(self, pan_deg: f64, tilt_deg: f64) -> [TravelLevel; 2] {
        [
            TravelLevel::new(axis_level(self.pan, pan_deg)),
            TravelLevel::new(axis_level(self.tilt, tilt_deg)),
        ]
    }

    /// The angles from home that these DMX levels give, 0 to 1 for a whole turn. For the stage
    /// preview.
    pub(crate) fn angles_for_levels(self, pan: Option<f32>, tilt: Option<f32>) -> (f32, f32) {
        let angle = |travel: Option<AxisTravel>, level: Option<f32>| match (travel, level) {
            (Some(travel), Some(level)) => angle_for_level(travel, level),
            _ => 0.5,
        };
        (angle(self.pan, pan), angle(self.tilt, tilt))
    }

    /// How far the angles lie outside the travel, in degrees.
    fn overshoot(self, pan_deg: f64, tilt_deg: f64) -> f64 {
        axis_overshoot(self.pan, pan_deg) + axis_overshoot(self.tilt, tilt_deg)
    }
}

/// A missing axis reaches nothing but 0 degrees.
fn axis_overshoot(travel: Option<AxisTravel>, degrees: f64) -> f64 {
    let travel = travel.unwrap_or(AxisTravel::new(0.0, 0.0));
    let (low, high) = (
        travel.from_deg.min(travel.to_deg),
        travel.from_deg.max(travel.to_deg),
    );
    (low - degrees).max(0.0) + (degrees - high).max(0.0)
}

/// A travel of more than a turn wraps around: +270 degrees points where -90 does.
fn angle_for_level(travel: AxisTravel, level: f32) -> f32 {
    let degrees = travel.degrees_for_level(f64::from(level));
    (0.5 + degrees / FULL_TURN_DEG).rem_euclid(1.0) as f32
}

/// 0.5 is 0 degrees.
fn effect_degrees(angle: Percent) -> f64 {
    (f64::from(angle.fraction()) - 0.5) * FULL_TURN_DEG
}

/// How a track maps its motion onto the heads of its group, with the invert of this stage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MotionStretch {
    pub mapping: MotionMapping,
    pub invert: MotionInvert,
}

impl MotionStretch {
    /// For new motion groups, and unused in groups of other types.
    pub(crate) const REAL_DEGREES: Self = Self {
        mapping: MotionMapping::RealDegrees,
        invert: MotionInvert::NONE,
    };

    /// Where `motion` points this head, before the tracks mix.
    pub(crate) fn levels(
        self,
        motion: Motion,
        travel: MotionTravel,
        mounting: Mounting,
    ) -> [TravelLevel; 2] {
        match self.mapping {
            MotionMapping::RealDegrees => {
                let pan_deg = effect_degrees(motion.pan());
                let tilt_deg = effect_degrees(motion.tilt());
                let room = if self.invert.up_down {
                    // Leaning as far from straight up as before from straight down is the mirror
                    // at the horizontal.
                    [pan_deg, 180.0 - tilt_deg]
                } else {
                    [pan_deg, tilt_deg]
                };
                let [pan_deg, tilt_deg] = head_degrees(room, travel, mounting);
                travel.levels_for_degrees(pan_deg, tilt_deg)
            }
            MotionMapping::FullTravel => {
                let inverted = |level: Percent, invert: bool| {
                    let level = level.fraction();
                    TravelLevel::new(if invert { 1.0 - level } else { level })
                };
                [
                    inverted(motion.pan(), self.invert.pan),
                    inverted(motion.tilt(), self.invert.tilt),
                ]
            }
        }
    }

    /// `from`, moved as far as `motion` lies from the center of the effect. Real degrees turn the
    /// axes of the head: the center points straight down, which a standing head reaches equally
    /// well both ways round, so a difference of two directions would jump.
    pub(crate) fn moved(
        self,
        from: [TravelLevel; 2],
        motion: Motion,
        travel: MotionTravel,
        mounting: Mounting,
    ) -> [TravelLevel; 2] {
        let (levels, center) = match self.mapping {
            MotionMapping::RealDegrees => {
                // The same turn moves a beam that points up to the opposite side.
                let direction = if mounting.beams_up() { -1.0 } else { 1.0 };
                let [pan_deg, tilt_deg] =
                    [motion.pan(), motion.tilt()].map(|angle| direction * effect_degrees(angle));
                (travel.levels_for_degrees(pan_deg, tilt_deg), travel.home())
            }
            MotionMapping::FullTravel => (
                self.levels(motion, travel, mounting),
                self.levels(Motion::HOME, travel, mounting),
            ),
        };
        let mut moved = from;
        for ((moved, level), center) in moved.iter_mut().zip(levels).zip(center) {
            *moved = TravelLevel::new(moved.value() + level.value() - center.value());
        }
        moved
    }
}

/// The pan and tilt that point the head where the `room` pan and tilt point, as an unrotated,
/// hanging head would. Every direction has at least two solutions: half a turn of pan with the tilt
/// mirrored gives the same one. First choice is one the head can reach, then the one whose tilt
/// axis lies like the room's, so a head never flips in the middle of an effect, then the one
/// nearest home.
fn head_degrees(room: [f64; 2], travel: MotionTravel, mounting: Mounting) -> [f64; 2] {
    let [(sin_pan, cos_pan), (sin_tilt, cos_tilt)] =
        room.map(|degrees| degrees.to_radians().sin_cos());
    let [dx, dy, dz] = mounting.to_body([-sin_pan * sin_tilt, cos_pan * sin_tilt, -cos_tilt]);
    let [ax, ay, _] = mounting.to_body([cos_pan, sin_pan, 0.0]);

    let tilt_deg = (-dz).clamp(-1.0, 1.0).acos().to_degrees();
    let pan_rad = if dx.hypot(dy) > ON_PAN_AXIS {
        (-dx).atan2(dy)
    } else {
        ay.atan2(ax)
    };
    let pan_deg = pan_rad.to_degrees();
    let alignment = pan_rad.cos() * ax + pan_rad.sin() * ay;

    let mut best: Option<Candidate> = None;
    for (pan_deg, tilt_deg, alignment) in [
        (pan_deg, tilt_deg, alignment),
        (pan_deg + 180.0, -tilt_deg, -alignment),
    ] {
        for pan_turns in -2..=2 {
            for tilt_turns in -1..=1 {
                let candidate = Candidate::new(
                    pan_deg + f64::from(pan_turns) * FULL_TURN_DEG,
                    tilt_deg + f64::from(tilt_turns) * FULL_TURN_DEG,
                    alignment,
                    travel,
                );
                if best.is_none_or(|best| candidate.is_better_than(best)) {
                    best = Some(candidate);
                }
            }
        }
    }
    best.map_or([0.0, 0.0], |best| [best.pan_deg, best.tilt_deg])
}

/// One solution for the direction.
#[derive(Clone, Copy)]
struct Candidate {
    pan_deg: f64,
    tilt_deg: f64,
    overshoot: f64,
    turned_over: bool,
    from_home: f64,
}

impl Candidate {
    /// Differences below this count as equal.
    const TOLERANCE: f64 = 1e-9;

    fn new(pan_deg: f64, tilt_deg: f64, alignment: f64, travel: MotionTravel) -> Self {
        Self {
            pan_deg,
            tilt_deg,
            overshoot: travel.overshoot(pan_deg, tilt_deg),
            turned_over: alignment < -Self::TOLERANCE,
            from_home: pan_deg.abs() + tilt_deg.abs(),
        }
    }

    fn is_better_than(self, other: Self) -> bool {
        if (self.overshoot - other.overshoot).abs() > Self::TOLERANCE {
            return self.overshoot < other.overshoot;
        }
        if self.turned_over != other.turned_over {
            return !self.turned_over;
        }
        self.from_home < other.from_home - Self::TOLERANCE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HANGING: Mounting = Mounting::UNROTATED;

    fn travel(pan: AxisTravel) -> MotionTravel {
        MotionTravel {
            pan: Some(pan),
            tilt: Some(AxisTravel::new(-67.5, 202.5)),
        }
    }

    fn symmetric(travel_deg: f64) -> AxisTravel {
        AxisTravel::new(-travel_deg / 2.0, travel_deg / 2.0)
    }

    fn stretch(mapping: MotionMapping) -> MotionStretch {
        MotionStretch {
            mapping,
            ..MotionStretch::REAL_DEGREES
        }
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    fn motion(pan: f32, tilt: f32) -> Motion {
        Motion::new(Percent::from_fraction(pan), Percent::from_fraction(tilt))
    }

    /// The direction of the beam at these angles.
    fn beam(mounting: Mounting, [pan_deg, tilt_deg]: [f64; 2]) -> [f64; 3] {
        let (sin_pan, cos_pan) = pan_deg.to_radians().sin_cos();
        let (sin_tilt, cos_tilt) = tilt_deg.to_radians().sin_cos();
        mounting.to_stage([-sin_pan * sin_tilt, cos_pan * sin_tilt, -cos_tilt])
    }

    fn same_direction(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-5)
    }

    #[test]
    fn real_degrees_turn_the_same_angle_on_every_head() {
        // Pan 0.75 is +90 degrees: a quarter of 360 degrees of travel, a sixth of 540.
        let real = stretch(MotionMapping::RealDegrees);
        let [pan, _] = real.levels(motion(0.75, 0.5), travel(symmetric(360.0)), HANGING);
        assert!(close(pan.value(), 0.75));
        let [pan, _] = real.levels(motion(0.75, 0.5), travel(symmetric(540.0)), HANGING);
        assert!(close(pan.value(), 0.5 + 1.0 / 6.0));
    }

    #[test]
    fn tilt_spans_a_whole_turn_so_it_reaches_straight_up_both_ways() {
        let real = stretch(MotionMapping::RealDegrees);
        let travel = travel(symmetric(540.0));
        // Tilt 0.75 is +90 degrees.
        let [_, tilt] = real.levels(motion(0.5, 0.75), travel, HANGING);
        assert!(close(tilt.value(), (90.0 + 67.5) / 270.0));
        let [_, tilt] = real.levels(motion(0.5, 1.0), travel, HANGING);
        assert!(close(tilt.value(), (180.0 + 67.5) / 270.0));
    }

    #[test]
    fn a_hanging_head_follows_the_effect_angles_without_turning_over() {
        // The mirrored solution lies nearer home, but the head must not flip.
        let real = stretch(MotionMapping::RealDegrees);
        let travel = MotionTravel {
            pan: Some(symmetric(540.0)),
            tilt: Some(symmetric(270.0)),
        };
        for (pan, tilt) in [(0.85, 0.6), (0.85, 0.4), (0.1, 0.45), (0.5, 0.3)] {
            let [pan_level, tilt_level] = real.levels(motion(pan, tilt), travel, HANGING);
            let degrees = |axis: Option<AxisTravel>, level: TravelLevel| {
                axis.unwrap().degrees_for_level(f64::from(level.value()))
            };
            let pan_deg = degrees(travel.pan, pan_level);
            let tilt_deg = degrees(travel.tilt, tilt_level);
            assert!((pan_deg - (f64::from(pan) - 0.5) * 360.0).abs() < 1e-3);
            assert!((tilt_deg - (f64::from(tilt) - 0.5) * 360.0).abs() < 1e-3);
        }
    }

    #[test]
    fn every_mounting_points_the_head_where_the_effect_points_and_invert_mirrors_up_and_down() {
        let travel = MotionTravel {
            pan: Some(symmetric(540.0)),
            tilt: Some(symmetric(360.0)),
        };
        let hanging_beam = |pan: f32, tilt: f32| {
            beam(
                HANGING,
                [
                    (f64::from(pan) - 0.5) * 360.0,
                    (f64::from(tilt) - 0.5) * 360.0,
                ],
            )
        };
        // Where the levels point the head; f32 levels over 540 degrees lose the last digits.
        let points = |stretch: MotionStretch, motion: Motion, mounting: Mounting| {
            let [pan, tilt] = stretch.levels(motion, travel, mounting);
            let degrees = |axis: Option<AxisTravel>, level: TravelLevel| {
                axis.unwrap().degrees_for_level(f64::from(level.value()))
            };
            beam(
                mounting,
                [degrees(travel.pan, pan), degrees(travel.tilt, tilt)],
            )
        };
        let real = stretch(MotionMapping::RealDegrees);
        let inverted = MotionStretch {
            invert: MotionInvert {
                up_down: true,
                ..MotionInvert::NONE
            },
            ..real
        };
        for mounting in [
            HANGING,
            Mounting::from_degrees(180.0, 0.0, 0.0),
            Mounting::from_degrees(-90.0, 0.0, 30.0),
            Mounting::from_degrees(35.0, -80.0, 15.0),
            Mounting::from_degrees(0.0, 90.0, 0.0),
        ] {
            for (pan, tilt) in [(0.5, 0.5), (0.2, 0.7), (0.9, 0.35), (0.5, 1.0)] {
                let [x, y, z] = hanging_beam(pan, tilt);
                let motion = motion(pan, tilt);
                assert!(
                    same_direction(points(real, motion, mounting), [x, y, z]),
                    "{mounting:?} {pan} {tilt}"
                );
                assert!(
                    same_direction(points(inverted, motion, mounting), [x, y, -z]),
                    "inverted {mounting:?} {pan} {tilt}"
                );
            }
        }
    }

    #[test]
    fn a_head_on_its_side_reaches_the_audience_at_home() {
        // Turned -90 degrees about X, the body beams toward the audience, and so does an unrotated
        // head at tilt 0.25.
        let facing_audience = Mounting::from_degrees(-90.0, 0.0, 0.0);
        let travel = MotionTravel {
            pan: Some(symmetric(540.0)),
            tilt: Some(symmetric(270.0)),
        };
        let levels =
            stretch(MotionMapping::RealDegrees).levels(motion(0.5, 0.25), travel, facing_audience);
        assert_eq!(levels, travel.home());
    }

    #[test]
    fn a_standing_head_beams_up_at_home_and_clips_at_the_end_stop_for_straight_down() {
        let standing = Mounting::from_degrees(180.0, 0.0, 0.0);
        let travel = MotionTravel {
            pan: Some(symmetric(540.0)),
            tilt: Some(symmetric(270.0)),
        };
        let real = stretch(MotionMapping::RealDegrees);
        assert_eq!(
            real.levels(motion(0.5, 1.0), travel, standing),
            travel.home()
        );
        // Straight down lies 180 degrees from its home, 45 past either end stop.
        let [_, tilt] = real.levels(Motion::HOME, travel, standing);
        assert!(close(tilt.value(), 1.0 + 45.0 / 270.0) || close(tilt.value(), -45.0 / 270.0));
        assert!(tilt.clipped() == Percent::ONE || tilt.clipped() == Percent::ZERO);
    }

    #[test]
    fn an_unreachable_pan_takes_the_other_solution_the_head_reaches() {
        // 180 degrees of pan cannot reach +150, but the mirrored solution can.
        let travel = MotionTravel {
            pan: Some(symmetric(180.0)),
            tilt: Some(symmetric(180.0)),
        };
        let [pan, tilt] = stretch(MotionMapping::RealDegrees).levels(
            motion(0.5 + 150.0 / 360.0, 0.55),
            travel,
            HANGING,
        );
        assert!(close(pan.value(), 0.5 - 30.0 / 180.0));
        assert!(close(tilt.value(), 0.5 - 18.0 / 180.0));
    }

    #[test]
    fn real_degrees_start_at_home_and_leave_the_travel_until_the_clip() {
        let real = stretch(MotionMapping::RealDegrees);
        let [_, tilt] = real.levels(Motion::HOME, travel(symmetric(360.0)), HANGING);
        assert!(close(tilt.value(), 0.25));
        // Straight up is 180 degrees from home, half a travel past either end stop.
        let short_tilt = MotionTravel {
            pan: Some(symmetric(360.0)),
            tilt: Some(symmetric(180.0)),
        };
        let [_, tilt] = real.levels(motion(0.5, 1.0), short_tilt, HANGING);
        assert!(close((tilt.value() - 0.5).abs(), 1.0));
        assert!(tilt.clipped() == Percent::ONE || tilt.clipped() == Percent::ZERO);
    }

    #[test]
    fn a_head_with_a_single_axis_takes_the_direction_it_reaches_nearest() {
        let real = stretch(MotionMapping::RealDegrees);
        let tilt_only = MotionTravel {
            pan: None,
            tilt: Some(symmetric(180.0)),
        };
        // Pan 0 and tilt 45 degrees are in reach.
        let [pan, tilt] = real.levels(motion(0.5, 0.625), tilt_only, HANGING);
        assert_eq!(pan.value(), 0.0);
        assert!((tilt.value() - 0.75).abs() < 1e-6);
        // Without pan it tilts the other way instead of turning round.
        let [_, tilt] = real.levels(motion(0.0, 0.625), tilt_only, HANGING);
        assert!((tilt.value() - 0.25).abs() < 1e-6);
    }

    #[test]
    fn home_is_zero_degrees_in_the_travel() {
        let [pan, tilt] = travel(symmetric(540.0)).home();
        assert!(close(pan.value(), 0.5));
        assert!(close(tilt.value(), 0.25));
        // Home lies three quarters into this descending travel.
        let descending = travel(AxisTravel::new(405.0, -135.0));
        let [pan, _] = descending.home();
        assert!(close(pan.value(), 0.75));
        let [pan, _] =
            stretch(MotionMapping::RealDegrees).levels(motion(0.5, 0.5), descending, HANGING);
        assert!(close(pan.value(), 0.75));
    }

    #[test]
    fn full_travel_spans_the_whole_travel_whatever_the_mounting() {
        let standing = Mounting::from_degrees(180.0, 0.0, 0.0);
        let [pan, tilt] = stretch(MotionMapping::FullTravel).levels(
            motion(0.2, 0.9),
            travel(symmetric(540.0)),
            standing,
        );
        assert!(close(pan.value(), 0.2));
        assert!(close(tilt.value(), 0.9));
    }

    #[test]
    fn invert_turns_the_travel_round_per_axis() {
        let inverted = MotionStretch {
            mapping: MotionMapping::FullTravel,
            invert: MotionInvert {
                tilt: true,
                ..MotionInvert::NONE
            },
        };
        let [pan, tilt] = inverted.levels(motion(0.2, 0.9), travel(symmetric(540.0)), HANGING);
        assert!(close(pan.value(), 0.2));
        assert!(close(tilt.value(), 0.1));
    }

    #[test]
    fn a_descending_travel_turns_the_other_way_in_real_degrees_only() {
        let descending = travel(AxisTravel::new(180.0, -180.0));
        let [pan, _] =
            stretch(MotionMapping::RealDegrees).levels(motion(0.6, 0.5), descending, HANGING);
        assert!(close(pan.value(), 0.4));
        let [pan, _] =
            stretch(MotionMapping::FullTravel).levels(motion(0.6, 0.5), descending, HANGING);
        assert!(close(pan.value(), 0.6));
    }

    #[test]
    fn preview_angles_are_the_inverse_of_real_degrees() {
        let travel = travel(symmetric(540.0));
        let [pan, tilt] =
            stretch(MotionMapping::RealDegrees).levels(motion(0.7, 0.6), travel, HANGING);
        let (pan_angle, tilt_angle) =
            travel.angles_for_levels(Some(pan.value()), Some(tilt.value()));
        assert!(close(pan_angle, 0.7));
        assert!(close(tilt_angle, 0.6));
    }

    #[test]
    fn the_preview_wraps_a_head_that_travels_more_than_a_whole_turn() {
        // Full pan of 540 degrees is +270, which points where -90 does.
        let travel = travel(symmetric(540.0));
        let (pan_angle, _) = travel.angles_for_levels(Some(1.0), None);
        assert!(close(pan_angle, 0.25));
        let (pan_angle, _) = travel.angles_for_levels(Some(0.0), None);
        assert!(close(pan_angle, 0.75));
    }
}
