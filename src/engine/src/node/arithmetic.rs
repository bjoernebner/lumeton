//! Nodes that combine or reshape levels from 0 to 1.

use super::{NodeCategory, NodeDefinition, input, result};
use crate::node::NodeResults;
use crate::value::{Interpolate, Percent, Step};

pub(super) fn multiply() -> NodeDefinition {
    NodeDefinition::new(
        "Multiply",
        "Multiply",
        NodeCategory::Math,
        "A times B.",
        vec![
            input("a", "A", Percent::ZERO),
            input("b", "B", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let a: Percent = inputs.get(0)?;
            let b: Percent = inputs.get(1)?;
            Some(NodeResults::one(a.multiply_with(b)))
        },
    )
}

pub(super) fn minimum() -> NodeDefinition {
    NodeDefinition::new(
        "Minimum",
        "Minimum",
        NodeCategory::Math,
        "The smaller of A and B.",
        vec![
            input("a", "A", Percent::ZERO),
            input("b", "B", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let a = inputs.get::<Percent>(0)?.fraction();
            let b = inputs.get::<Percent>(1)?.fraction();
            Some(NodeResults::one(Percent::from_fraction(a.min(b))))
        },
    )
}

pub(super) fn maximum() -> NodeDefinition {
    NodeDefinition::new(
        "Maximum",
        "Maximum",
        NodeCategory::Math,
        "The larger of A and B.",
        vec![
            input("a", "A", Percent::ZERO),
            input("b", "B", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let a = inputs.get::<Percent>(0)?.fraction();
            let b = inputs.get::<Percent>(1)?.fraction();
            Some(NodeResults::one(Percent::from_fraction(a.max(b))))
        },
    )
}

pub(super) fn invert() -> NodeDefinition {
    NodeDefinition::new(
        "Invert",
        "Invert",
        NodeCategory::Math,
        "1 minus In.",
        vec![input("input", "In", Percent::ZERO)],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let input = inputs.get::<Percent>(0)?.fraction();
            Some(NodeResults::one(Percent::from_fraction(1.0 - input)))
        },
    )
}

pub(super) fn clamp() -> NodeDefinition {
    NodeDefinition::new(
        "Clamp",
        "Clamp",
        NodeCategory::Math,
        "Keeps In between Min and Max; if Min is above Max, the two swap.",
        vec![
            input("input", "In", Percent::ZERO),
            input("min", "Min", Percent::ZERO),
            input("max", "Max", Percent::ONE),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let input = inputs.get::<Percent>(0)?.fraction();
            let mut min = inputs.get::<Percent>(1)?.fraction();
            let mut max = inputs.get::<Percent>(2)?.fraction();
            if min > max {
                std::mem::swap(&mut min, &mut max);
            }
            Some(NodeResults::one(Percent::from_fraction(
                input.clamp(min, max),
            )))
        },
    )
}

pub(super) fn mix() -> NodeDefinition {
    NodeDefinition::new(
        "Mix",
        "Mix",
        NodeCategory::Math,
        "Blends from A to B by Amount: 0 gives A, 1 gives B.",
        vec![
            input("a", "A", Percent::ZERO),
            input("b", "B", Percent::ZERO),
            input("amount", "Amount", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let a: Percent = inputs.get(0)?;
            let b: Percent = inputs.get(1)?;
            let amount: Percent = inputs.get(2)?;
            Some(NodeResults::one(a.interpolate_toward(b, amount)))
        },
    )
}

pub(super) fn map() -> NodeDefinition {
    NodeDefinition::new(
        "Map",
        "Map",
        NodeCategory::Math,
        "Maps In from the range In min to In max onto Out min to Out max. Out stays within 0 to 1.",
        vec![
            input("input", "In", Percent::ZERO),
            input("inMin", "In min", Percent::ZERO),
            input("inMax", "In max", Percent::ONE),
            input("outMin", "Out min", Percent::ZERO),
            input("outMax", "Out max", Percent::ONE),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let in_min = inputs.get::<Percent>(1)?.fraction();
            let in_max = inputs.get::<Percent>(2)?.fraction();
            let out_min: Percent = inputs.get(3)?;
            if (in_max - in_min).abs() <= 1e-6 {
                return Some(NodeResults::one(out_min));
            }
            let input = inputs.get::<Percent>(0)?.fraction();
            let out_max = inputs.get::<Percent>(4)?.fraction();
            let t = (input - in_min) / (in_max - in_min);
            Some(NodeResults::one(Percent::from_fraction(
                out_min.fraction() + t * (out_max - out_min.fraction()),
            )))
        },
    )
}

pub(super) fn phase_shift() -> NodeDefinition {
    NodeDefinition::new(
        "PhaseShift",
        "Phase Shift",
        NodeCategory::Math,
        "Moves a phase by Shift, a part of one cycle, wrapped back into 0 to 1.",
        vec![
            input("input", "In", Percent::ZERO),
            input("shift", "Shift", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let input = inputs.get::<Percent>(0)?.fraction();
            let shift = inputs.get::<Percent>(1)?.fraction();
            let wrapped = input + shift;
            Some(NodeResults::one(Percent::from_fraction(
                wrapped - wrapped.floor(),
            )))
        },
    )
}

pub(super) fn phase_repeat() -> NodeDefinition {
    NodeDefinition::new(
        "PhaseRepeat",
        "Phase Repeat",
        NodeCategory::Math,
        "Runs a phase Count times where it ran once: In times Count, wrapped back into 0 to 1. Count 0 gives 0.",
        vec![
            input("input", "In", Percent::ZERO),
            input("count", "Count", Step::new(1)),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let input = f64::from(inputs.get::<Percent>(0)?.fraction());
            let count: Step = inputs.get(1)?;
            let repeated = input * f64::from(count.value());
            Some(NodeResults::one(Percent::from_fraction(
                (repeated - repeated.floor()) as f32,
            )))
        },
    )
}

pub(super) fn quantize() -> NodeDefinition {
    NodeDefinition::new(
        "Quantize",
        "Quantize",
        NodeCategory::Math,
        "Holds In on Steps even stairs, each at the value it starts at: 4 Steps give 0, 0.25, 0.5 and 0.75. Steps 0 gives 0.",
        vec![
            input("input", "In", Percent::ZERO),
            input("steps", "Steps", Step::new(4)),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let input = f64::from(inputs.get::<Percent>(0)?.fraction());
            let steps = f64::from(inputs.get::<Step>(1)?.value());
            if steps < 1.0 {
                return Some(NodeResults::one(Percent::ZERO));
            }
            Some(NodeResults::one(Percent::from_fraction(
                ((input * steps).floor() / steps) as f32,
            )))
        },
    )
}

/// In to the fourth at 1, its fourth root at 0.
const CURVE_FULL_BEND: f32 = 4.0;

pub(super) fn curve() -> NodeDefinition {
    NodeDefinition::new(
        "Curve",
        "Curve",
        NodeCategory::Math,
        "Bends In between 0 and 1, which stay where they are. Bend 0.5 leaves In straight; above it In stays low for longer, below it In rises early.",
        vec![
            input("input", "In", Percent::ZERO),
            input("bend", "Bend", Percent::HALF),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let input = inputs.get::<Percent>(0)?.fraction();
            let bend = inputs.get::<Percent>(1)?.fraction();
            let exponent = CURVE_FULL_BEND.powf((bend - 0.5) * 2.0);
            Some(NodeResults::one(Percent::from_fraction(
                input.powf(exponent),
            )))
        },
    )
}

pub(super) fn offset() -> NodeDefinition {
    NodeDefinition::new(
        "Offset",
        "Offset",
        NodeCategory::Math,
        "Shifts In to either side: In plus Shift minus 0.5. Out stops at 0 and 1.",
        vec![
            input("input", "In", Percent::HALF),
            input("shift", "Shift", Percent::HALF),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let input = inputs.get::<Percent>(0)?.fraction();
            let shift = inputs.get::<Percent>(1)?.fraction();
            Some(NodeResults::one(Percent::from_fraction(
                input + shift - 0.5,
            )))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{NodeContext, NodeInputs, ValueSource};
    use crate::value::Value;

    fn percent(fraction: f32) -> ValueSource {
        ValueSource::Fixed(Value::from(Percent::from_fraction(fraction)))
    }

    fn step(count: i32) -> ValueSource {
        ValueSource::Fixed(Value::from(Step::new(count)))
    }

    fn out(definition: NodeDefinition, sources: &[ValueSource]) -> f32 {
        let results =
            (definition.evaluate)(&NodeInputs::new(sources, &[], &[]), &NodeContext::default())
                .unwrap();
        results.get(0).unwrap().to::<Percent>().unwrap().fraction()
    }

    fn assert_near(found: f32, expected: f32) {
        assert!(
            (found - expected).abs() < 1e-5,
            "{found}, expected {expected}"
        );
    }

    #[test]
    fn a_phase_repeats_count_times_and_stays_between_0_and_1() {
        assert_near(out(phase_repeat(), &[percent(0.3), step(1)]), 0.3);
        assert_near(out(phase_repeat(), &[percent(0.3), step(2)]), 0.6);
        assert_near(out(phase_repeat(), &[percent(0.8), step(2)]), 0.6);
        assert_near(out(phase_repeat(), &[percent(0.3), step(4)]), 0.2);
    }

    #[test]
    fn a_phase_repeated_0_times_is_the_same_for_every_light() {
        for input in [0.0, 0.3, 0.9] {
            assert_near(out(phase_repeat(), &[percent(input), step(0)]), 0.0);
        }
    }

    #[test]
    fn quantize_holds_a_phase_on_even_stairs() {
        for (input, expected) in [
            (0.0, 0.0),
            (0.24, 0.0),
            (0.25, 0.25),
            (0.6, 0.5),
            (0.99, 0.75),
        ] {
            assert_near(out(quantize(), &[percent(input), step(4)]), expected);
        }
        assert_near(out(quantize(), &[percent(0.7), step(1)]), 0.0);
        assert_near(out(quantize(), &[percent(0.7), step(0)]), 0.0);
    }

    #[test]
    fn a_curve_at_half_bend_is_straight_and_keeps_its_ends() {
        for input in [0.0, 0.2, 0.5, 1.0] {
            assert_near(out(curve(), &[percent(input), percent(0.5)]), input);
        }
        for bend in [0.0, 0.25, 0.75, 1.0] {
            assert_near(out(curve(), &[percent(0.0), percent(bend)]), 0.0);
            assert_near(out(curve(), &[percent(1.0), percent(bend)]), 1.0);
        }
    }

    #[test]
    fn a_curve_squares_at_three_quarters_and_takes_the_fourth_at_full_bend() {
        assert_near(out(curve(), &[percent(0.5), percent(0.75)]), 0.25);
        assert_near(out(curve(), &[percent(0.5), percent(1.0)]), 0.0625);
        assert_near(out(curve(), &[percent(0.25), percent(0.25)]), 0.5);
        assert_near(out(curve(), &[percent(0.0625), percent(0.0)]), 0.5);
    }

    #[test]
    fn an_offset_of_half_shifts_nothing() {
        assert_near(out(offset(), &[percent(0.3), percent(0.5)]), 0.3);
    }

    #[test]
    fn an_offset_shifts_to_both_sides_and_stops_at_the_ends() {
        assert_near(out(offset(), &[percent(0.5), percent(0.75)]), 0.75);
        assert_near(out(offset(), &[percent(0.5), percent(0.25)]), 0.25);
        assert_near(out(offset(), &[percent(0.9), percent(0.8)]), 1.0);
        assert_near(out(offset(), &[percent(0.1), percent(0.2)]), 0.0);
    }
}
