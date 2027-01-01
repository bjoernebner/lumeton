//! How the knobs `speed` and `scale` of a group reach the light. `speed` scales the clock the
//! effects read, `scale` the places and indexes of the lights. The effects themselves stay as they
//! are. The master `speed` multiplies every `speed`; the master `hue` acts after the tracks
//! (`CompiledShow::turn_hues`).

use crate::model::{Direction, HueShift, Mode, ModeAxis, Scale, Speed};
use crate::node::LightPlace;
use crate::runtime::live_parameter::LivePacked;
use crate::value::{LightIndex, Percent};

impl LivePacked for Speed {
    fn pack(self) -> u32 {
        (self.factor() as f32).to_bits()
    }

    /// Only valid steps are ever packed; anything else reads as neutral.
    fn unpack(bits: u32) -> Self {
        Self::try_from(f64::from(f32::from_bits(bits))).unwrap_or_default()
    }
}

impl LivePacked for Scale {
    fn pack(self) -> u32 {
        self.factor().to_bits()
    }

    /// Only valid values are ever packed; anything else reads as neutral.
    fn unpack(bits: u32) -> Self {
        Self::try_from(f64::from(f32::from_bits(bits))).unwrap_or_default()
    }
}

impl LivePacked for HueShift {
    fn pack(self) -> u32 {
        self.turn().to_bits()
    }

    /// Only valid shifts are ever packed; anything else reads as none.
    fn unpack(bits: u32) -> Self {
        Self::try_from(f64::from(f32::from_bits(bits))).unwrap_or_default()
    }
}

/// The knob `scale` for the mode of the playing clip. It acts on the number and on the index of a
/// light separately:
///
/// - The number: the place is scaled around the middle before the direction folds it. Above 1 a
///   place that leaves 0 to 1 is mirrored at that end, so no light jumps while the knob turns.
/// - The index changes in whole steps, one every third of the way. Below 1 neighbours share a step,
///   above 1 a chase gets several runners.
#[derive(Clone, Copy)]
pub(crate) struct PlaceScale {
    factor: f32,
    /// `None` for a number the form does not have.
    x_direction: Option<Direction>,
    y_direction: Option<Direction>,
    index_steps: IndexSteps,
}

#[derive(Clone, Copy)]
enum IndexSteps {
    /// Below 1: this many neighbours share a step.
    Shared { lights: u32 },
    /// From 1 on: the lights count through their steps this many times.
    Runners { runners: u32 },
}

impl IndexSteps {
    /// At 1, and one, two and three thirds of the way down to 0.
    const SHARED_LIGHTS: [u32; 4] = [1, 2, 4, u32::MAX];

    fn new(factor: f32) -> Self {
        // A float cast saturates and turns NaN into 0.
        let thirds = |way: f32| (way * 3.0).round() as u32;
        if factor < 1.0 {
            let lights = usize::try_from(thirds(1.0 - factor))
                .ok()
                .and_then(|detent| Self::SHARED_LIGHTS.get(detent).copied())
                .unwrap_or(u32::MAX);
            Self::Shared { lights }
        } else {
            Self::Runners {
                runners: thirds(factor - 1.0).saturating_add(1),
            }
        }
    }

    fn index(self, index: LightIndex) -> LightIndex {
        let count = index.count();
        match self {
            Self::Shared { lights } => {
                let lights = lights.min(count);
                LightIndex::new(index.index() / lights, count.div_ceil(lights))
            }
            // At most half as many runners as lights, so each has a dark light behind it.
            Self::Runners { runners } => {
                let steps = count.div_ceil(runners.min((count / 2).max(1)));
                LightIndex::new(index.index() % steps, steps)
            }
        }
    }
}

impl PlaceScale {
    pub(crate) fn new(mode: Mode, factor: f32) -> Self {
        let direction = |axis: Option<ModeAxis>| axis.map(|axis| axis.direction);
        Self {
            factor,
            x_direction: direction(mode.x()),
            y_direction: direction(mode.y()),
            index_steps: IndexSteps::new(factor),
        }
    }

    /// A `scale` of 1 changes nothing.
    pub(crate) fn place(self, place: LightPlace) -> LightPlace {
        if self.factor == 1.0 {
            return place;
        }
        let number = |number: Percent, direction: Option<Direction>| {
            direction.map_or(number, |direction| self.number(number, direction))
        };
        LightPlace {
            x: number(place.x, self.x_direction),
            y: number(place.y, self.y_direction),
            x_index: self.index_steps.index(place.x_index),
            y_index: self.index_steps.index(place.y_index),
        }
    }

    fn number(self, number: Percent, direction: Direction) -> Percent {
        let place = 0.5 + (direction.place_of(number.fraction()) - 0.5) * self.factor;
        // At most 2, `scale` moves a place by no more than half a row past an end: one mirroring is
        // enough.
        let mirrored = place.abs().min(2.0 - place);
        Percent::from_fraction(direction.number_at(mirrored))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Axis;

    fn line(direction: Direction) -> Mode {
        Mode::Line {
            x: ModeAxis {
                axis: Axis::Column,
                direction,
            },
        }
    }

    #[test]
    fn scale_moves_each_place_around_the_middle_and_mirrors_it_at_the_ends() {
        use Direction::{CenterOut, EdgesIn, Forward, Reverse};
        // Four lights stand at 0.125, 0.375, 0.625 and 0.875 of their row.
        let rows: [(Direction, f32, [f32; 4]); 13] = [
            (Forward, 1.0, [0.125, 0.375, 0.625, 0.875]),
            (Forward, 0.5, [0.3125, 0.4375, 0.5625, 0.6875]),
            (Forward, 0.0, [0.5, 0.5, 0.5, 0.5]),
            // Just past the ends the outer lights are still next to them.
            (Forward, 1.36, [0.01, 0.33, 0.67, 0.99]),
            (Forward, 2.0, [0.25, 0.25, 0.75, 0.75]),
            (Reverse, 0.5, [0.6875, 0.5625, 0.4375, 0.3125]),
            (Reverse, 2.0, [0.75, 0.75, 0.25, 0.25]),
            // The place is scaled before the direction folds it.
            (CenterOut, 1.0, [0.75, 0.25, 0.25, 0.75]),
            (CenterOut, 0.5, [0.375, 0.125, 0.125, 0.375]),
            (CenterOut, 0.0, [0.0, 0.0, 0.0, 0.0]),
            (CenterOut, 2.0, [0.5, 0.5, 0.5, 0.5]),
            (EdgesIn, 0.0, [1.0, 1.0, 1.0, 1.0]),
            (EdgesIn, 2.0, [0.5, 0.5, 0.5, 0.5]),
        ];
        for (direction, scale, numbers) in rows {
            for (light, expected) in numbers.into_iter().enumerate() {
                let place = (light as f32 + 0.5) / 4.0;
                let scaled_place = PlaceScale::new(line(direction), scale).place(LightPlace {
                    x: Percent::from_fraction(direction.number_at(place)),
                    ..LightPlace::default()
                });
                let number = scaled_place.x.fraction();
                assert!(
                    (number - expected).abs() < 1e-5,
                    "{direction:?} at {scale}, light {light}: {number} is not {expected}"
                );
                // A line has no y.
                assert_eq!(scaled_place.y, Percent::ZERO);
            }
        }
    }

    #[test]
    fn scale_steps_the_index_of_a_light_in_whole_steps_every_third_of_the_way() {
        // (lights, scale, the step of each light, number of steps)
        let rows: [(u32, f32, &[u32], u32); 16] = [
            // Below 1 neighbours share a step: all of them, four, two.
            (8, 0.0, &[0, 0, 0, 0, 0, 0, 0, 0], 1),
            (8, 0.33, &[0, 0, 0, 0, 1, 1, 1, 1], 2),
            (8, 0.67, &[0, 0, 1, 1, 2, 2, 3, 3], 4),
            (8, 1.0, &[0, 1, 2, 3, 4, 5, 6, 7], 8),
            // Above 1: two, three and four runners.
            (8, 1.33, &[0, 1, 2, 3, 0, 1, 2, 3], 4),
            (8, 1.67, &[0, 1, 2, 0, 1, 2, 0, 1], 3),
            (8, 2.0, &[0, 1, 0, 1, 0, 1, 0, 1], 2),
            // Six lights take three runners, not four.
            (6, 2.0, &[0, 1, 0, 1, 0, 1], 2),
            // The steps hold between the thirds.
            (8, 0.84, &[0, 1, 2, 3, 4, 5, 6, 7], 8),
            (8, 1.16, &[0, 1, 2, 3, 4, 5, 6, 7], 8),
            (8, 1.17, &[0, 1, 2, 3, 0, 1, 2, 3], 4),
            // Three lights take one runner at most.
            (3, 0.0, &[0, 0, 0], 1),
            (3, 0.33, &[0, 0, 0], 1),
            (3, 0.67, &[0, 0, 1], 2),
            (3, 1.33, &[0, 1, 2], 3),
            (3, 2.0, &[0, 1, 2], 3),
        ];
        for (lights, scale, steps, step_count) in rows {
            let place_scale = PlaceScale::new(line(Direction::Forward), scale);
            for (light, step) in (0..lights).zip(steps) {
                let scaled_place = place_scale.place(LightPlace {
                    x_index: LightIndex::new(light, lights),
                    y_index: LightIndex::new(light, lights),
                    ..LightPlace::default()
                });
                let expected = LightIndex::new(*step, step_count);
                let case = format!("{lights} lights at {scale}, light {light}");
                assert_eq!(scaled_place.x_index, expected, "{case}");
                assert_eq!(scaled_place.y_index, expected, "{case}");
            }
            let alone = place_scale.place(LightPlace::default());
            assert_eq!(alone.x_index, LightIndex::ONLY);
        }
    }
}
