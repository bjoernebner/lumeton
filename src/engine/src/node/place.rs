//! Nodes that work on a light's place, as the mode of the playing clip gives it.

use super::{NodeCategory, NodeDefinition, input, result, wire_input};
use crate::node::{NodeContext, NodeInputs, NodeResults};
use crate::value::{LightIndex, Percent, Step};

/// Per axis the light's place and its index, `x` before `y`. A line reads only the first two
/// results and a point none.
pub(crate) fn light_place(_: &NodeInputs, context: &NodeContext) -> Option<NodeResults> {
    let place = context.place;
    Some(NodeResults::four(
        place.x,
        place.x_index,
        place.y,
        place.y_index,
    ))
}

pub(super) fn angle() -> NodeDefinition {
    NodeDefinition::new(
        "Angle",
        "Angle",
        NodeCategory::Space,
        "The direction of the place X, Y from the center (0.5, 0.5), one full turn from 0 to 1. Straight toward Y 1 and the center itself give 0.5.",
        vec![
            input("x", "X", Percent::HALF),
            input("y", "Y", Percent::HALF),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let (x, y) = from_center(inputs)?;
            if x.abs() <= 1e-6 && y.abs() <= 1e-6 {
                return Some(NodeResults::one(Percent::HALF));
            }
            let turns = (x.atan2(y) + std::f32::consts::PI) / std::f32::consts::TAU;
            Some(NodeResults::one(Percent::from_fraction(turns)))
        },
    )
}

pub(super) fn radius() -> NodeDefinition {
    NodeDefinition::new(
        "Radius",
        "Radius",
        NodeCategory::Space,
        "The distance of the place X, Y from the center (0.5, 0.5): 0 in the center, 1 at the middle of each edge and beyond.",
        vec![
            input("x", "X", Percent::HALF),
            input("y", "Y", Percent::HALF),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let (x, y) = from_center(inputs)?;
            Some(NodeResults::one(Percent::from_fraction(x.hypot(y) * 2.0)))
        },
    )
}

/// A light further along the axis runs behind, so an effect travels from the start of the axis to
/// its end.
pub(super) fn spread() -> NodeDefinition {
    NodeDefinition::new(
        "Spread",
        "Spread",
        NodeCategory::Space,
        "The phase of each light, so the lights follow one after another: at Position 1 it runs behind Phase by Spread, a part of one cycle. Spread 0 gives every light the same phase.",
        vec![
            input("phase", "Phase", Percent::ZERO),
            input("position", "Position", Percent::ZERO),
            input("spread", "Spread", Percent::ONE),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let phase = inputs.get::<Percent>(0)?.fraction();
            let position: Percent = inputs.get(1)?;
            let behind = position.multiply_with(inputs.get(2)?).fraction();
            let shifted = phase + (1.0 - behind);
            Some(NodeResults::one(Percent::from_fraction(
                shifted - shifted.floor(),
            )))
        },
    )
}

pub(super) fn chase_window() -> NodeDefinition {
    NodeDefinition::new(
        "ChaseWindow",
        "Chase Window",
        NodeCategory::Space,
        "A window of Width neighboring lights that sweeps over all lights once per Phase cycle: Out is 1 inside it, 0 outside. Index says which light of how many each one is and needs a wire. The window wraps around the end.",
        vec![
            wire_input::<LightIndex>("index", "Index"),
            input("phase", "Phase", Percent::ZERO),
            input("width", "Width", Step::new(1)),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let light: LightIndex = inputs.get(0)?;
            let width: Step = inputs.get(2)?;
            let start = chase_start(inputs.get(1)?, light.count());
            Some(NodeResults::one(lit(light, start, width)))
        },
    )
}

pub(super) fn chase_step() -> NodeDefinition {
    NodeDefinition::new(
        "ChaseStep",
        "Chase Step",
        NodeCategory::Space,
        "A window of Width neighboring lights that moves on by one light per Step: Out is 1 inside it, 0 outside. Index says which light of how many each one is and needs a wire. The window wraps around the end.",
        vec![
            wire_input::<LightIndex>("index", "Index"),
            input("step", "Step", Step::new(0)),
            input("width", "Width", Step::new(1)),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let light: LightIndex = inputs.get(0)?;
            let step: Step = inputs.get(1)?;
            let width: Step = inputs.get(2)?;
            let start = i64::from(step.value()).rem_euclid(i64::from(light.count()));
            Some(NodeResults::one(lit(light, start as u32, width)))
        },
    )
}

/// X and Y as offsets from the center (0.5, 0.5).
fn from_center(inputs: &NodeInputs) -> Option<(f32, f32)> {
    let x: Percent = inputs.get(0)?;
    let y: Percent = inputs.get(1)?;
    Some((x.fraction() - 0.5, y.fraction() - 0.5))
}

/// The first light of the window at `phase`.
fn chase_start(phase: Percent, count: u32) -> u32 {
    ((phase.fraction() * count as f32) as u32).min(count - 1)
}

/// Full inside the window of `width` lights from `start` on, which wraps around the end.
fn lit(light: LightIndex, start: u32, width: Step) -> Percent {
    let count = light.count();
    let after_start = (light.index() + count - start % count) % count;
    if i64::from(after_start) < i64::from(width.value()) {
        Percent::ONE
    } else {
        Percent::ZERO
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{LightPlace, ValueSource};
    use crate::value::Value;

    fn fixed(value: impl Into<Value>) -> ValueSource {
        ValueSource::Fixed(value.into())
    }

    fn out(definition: &NodeDefinition, inputs: &[ValueSource]) -> Option<Percent> {
        let context = NodeContext::default();
        let results = (definition.evaluate)(&NodeInputs::new(inputs, &[], &[]), &context)?;
        results.get(0)?.to()
    }

    fn is_lit(definition: &NodeDefinition, inputs: &[ValueSource]) -> u8 {
        u8::from(out(definition, inputs) == Some(Percent::ONE))
    }

    fn lit_lights(phase: f32, width: i32) -> Vec<u8> {
        (0..5)
            .map(|light| {
                let inputs = [
                    fixed(LightIndex::new(light, 5)),
                    fixed(Percent::from_fraction(phase)),
                    fixed(Step::new(width)),
                ];
                is_lit(&chase_window(), &inputs)
            })
            .collect()
    }

    #[test]
    fn a_light_further_along_the_line_runs_behind_by_its_share_of_spread() {
        for (phase, position, amount, expected) in [
            (0.5, 0.0, 1.0, 0.5),
            (0.5, 0.25, 1.0, 0.25),
            (0.5, 0.5, 0.5, 0.25),
            // A light that has not started this cycle still plays the end of the last one.
            (0.25, 0.5, 1.0, 0.75),
            (0.25, 0.75, 0.0, 0.25),
        ] {
            let inputs =
                [phase, position, amount].map(|value| fixed(Percent::from_fraction(value)));
            assert_eq!(
                out(&spread(), &inputs),
                Some(Percent::from_fraction(expected)),
                "phase {phase}, position {position}, spread {amount}"
            );
        }
    }

    #[test]
    fn a_chase_window_sweeps_the_lights_of_its_index_and_wraps() {
        assert_eq!(lit_lights(0.0, 1), [1, 0, 0, 0, 0]);
        assert_eq!(lit_lights(0.5, 1), [0, 0, 1, 0, 0]);
        assert_eq!(lit_lights(0.8, 2), [1, 0, 0, 0, 1]);
        assert_eq!(lit_lights(1.0, 1), [0, 0, 0, 0, 1]);
    }

    #[test]
    fn no_width_is_dark_and_a_width_beyond_the_lights_lights_all() {
        assert_eq!(lit_lights(0.5, 0), [0, 0, 0, 0, 0]);
        assert_eq!(lit_lights(0.5, 4), [1, 0, 1, 1, 1]);
        assert_eq!(lit_lights(0.5, 5), [1, 1, 1, 1, 1]);
        assert_eq!(lit_lights(0.5, i32::MAX), [1, 1, 1, 1, 1]);
    }

    #[test]
    fn a_chase_step_moves_on_by_one_light_per_step() {
        let lit_at = |step: i32| -> Vec<u8> {
            (0..4)
                .map(|light| {
                    let inputs = [
                        fixed(LightIndex::new(light, 4)),
                        fixed(Step::new(step)),
                        fixed(Step::new(1)),
                    ];
                    is_lit(&chase_step(), &inputs)
                })
                .collect()
        };
        assert_eq!(lit_at(0), [1, 0, 0, 0]);
        assert_eq!(lit_at(5), [0, 1, 0, 0]);
        assert_eq!(lit_at(-1), [0, 0, 0, 1]);
        assert_eq!(lit_at(-5), [0, 0, 0, 1]);
    }

    #[test]
    fn the_place_gives_the_place_and_the_index_along_x_and_then_along_y() {
        let context = NodeContext {
            place: LightPlace {
                x: Percent::from_fraction(0.25),
                y: Percent::from_fraction(0.75),
                x_index: LightIndex::new(1, 4),
                y_index: LightIndex::new(2, 3),
            },
            ..NodeContext::default()
        };
        let results = light_place(&NodeInputs::new(&[], &[], &[]), &context).unwrap();
        assert_eq!(results.get(0), Some(Percent::from_fraction(0.25).into()));
        assert_eq!(results.get(1), Some(LightIndex::new(1, 4).into()));
        assert_eq!(results.get(2), Some(Percent::from_fraction(0.75).into()));
        assert_eq!(results.get(3), Some(LightIndex::new(2, 3).into()));
    }

    fn place(definition: &NodeDefinition, x: f32, y: f32) -> f32 {
        let inputs = [
            fixed(Percent::from_fraction(x)),
            fixed(Percent::from_fraction(y)),
        ];
        out(definition, &inputs).unwrap().fraction()
    }

    #[test]
    fn the_radius_is_0_in_the_center_and_1_at_the_middle_of_an_edge() {
        assert_eq!(place(&radius(), 0.5, 0.5), 0.0);
        assert!((place(&radius(), 1.0, 0.5) - 1.0).abs() < 1e-6);
        assert!((place(&radius(), 0.5, 0.25) - 0.5).abs() < 1e-6);
        assert_eq!(place(&radius(), 0.0, 0.0), 1.0);
    }

    #[test]
    fn the_angle_turns_once_around_the_center() {
        assert_eq!(place(&angle(), 0.5, 0.5), 0.5);
        assert!((place(&angle(), 0.5, 1.0) - 0.5).abs() < 1e-6);
        assert!((place(&angle(), 1.0, 0.5) - 0.75).abs() < 1e-6);
        assert!((place(&angle(), 0.0, 0.5) - 0.25).abs() < 1e-6);
    }
}
