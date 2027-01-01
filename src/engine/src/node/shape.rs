//! Nodes that shape a phase or position into brightness.

use super::{NodeCategory, NodeDefinition, input, result};
use crate::node::NodeResults;
use crate::value::Percent;

pub(super) fn window() -> NodeDefinition {
    NodeDefinition::new(
        "Window",
        "Window",
        NodeCategory::Math,
        "1 inside a window of Width around Center, 0 outside. Feather is the part of the window its soft edge takes: 0 gives a hard edge, 1 a straight slope from the center. The width stays.",
        vec![
            input("center", "Center", Percent::from_fraction(0.5)),
            input("pos", "Position", Percent::from_fraction(0.5)),
            input("width", "Width", Percent::from_fraction(0.5)),
            input("feather", "Feather", Percent::ZERO),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let width: Percent = inputs.get(2)?;
            if width <= Percent::ZERO {
                return Some(NodeResults::one(Percent::ZERO));
            }
            let pos: Percent = inputs.get(1)?;
            let center: Percent = inputs.get(0)?;
            let distance = (pos.fraction() - center.fraction()).abs();
            let half_width = width.fraction() / 2.0;
            let feather: Percent = inputs.get(3)?;
            if feather <= Percent::ZERO {
                let inside = distance <= half_width;
                return Some(NodeResults::one(if inside {
                    Percent::ONE
                } else {
                    Percent::ZERO
                }));
            }
            let inward = 1.0 - distance / half_width;
            Some(NodeResults::one(Percent::from_fraction(
                inward / feather.fraction(),
            )))
        },
    )
}

pub(super) fn sine() -> NodeDefinition {
    NodeDefinition::new(
        "Sine",
        "Sine",
        NodeCategory::Wave,
        "A sine wave over one Phase cycle, from 0.5 up to 1, down to 0 and back.",
        vec![input("phase", "Phase", Percent::ZERO)],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let phase = inputs.get::<Percent>(0)?.fraction();
            let wave = 0.5 + 0.5 * (phase * std::f32::consts::TAU).sin();
            Some(NodeResults::one(Percent::from_fraction(wave)))
        },
    )
}

pub(super) fn triangle() -> NodeDefinition {
    NodeDefinition::new(
        "Triangle",
        "Triangle",
        NodeCategory::Wave,
        "A triangle wave: rises from 0 to 1 over the first half of Phase and falls back over the second.",
        vec![input("phase", "Phase", Percent::ZERO)],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let phase = inputs.get::<Percent>(0)?.fraction();
            let wave = if phase < 0.5 {
                2.0 * phase
            } else {
                2.0 - 2.0 * phase
            };
            Some(NodeResults::one(Percent::from_fraction(wave)))
        },
    )
}

pub(super) fn square() -> NodeDefinition {
    NodeDefinition::new(
        "Square",
        "Square",
        NodeCategory::Wave,
        "A square wave: 1 while Phase is below Duty, else 0.",
        vec![
            input("phase", "Phase", Percent::ZERO),
            input("duty", "Duty", Percent::from_fraction(0.5)),
        ],
        vec![result::<Percent>("out", "Out")],
        |inputs, _| {
            let phase: Percent = inputs.get(0)?;
            let duty: Percent = inputs.get(1)?;
            Some(NodeResults::one(if phase < duty {
                Percent::ONE
            } else {
                Percent::ZERO
            }))
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{NodeContext, NodeInputs, ValueSource};
    use crate::value::Value;

    fn out(definition: NodeDefinition, inputs: &[f32]) -> f32 {
        let sources: Vec<ValueSource> = inputs
            .iter()
            .map(|fraction| ValueSource::Fixed(Value::from(Percent::from_fraction(*fraction))))
            .collect();
        let results = (definition.evaluate)(
            &NodeInputs::new(&sources, &[], &[]),
            &NodeContext::default(),
        )
        .unwrap();
        results.get(0).unwrap().to::<Percent>().unwrap().fraction()
    }

    fn assert_near(found: f32, expected: f32, case: &str) {
        assert!(
            (found - expected).abs() < 1e-5,
            "{case}: {found}, expected {expected}"
        );
    }

    #[test]
    fn a_sine_starts_in_the_middle_peaks_after_a_quarter_and_is_dark_after_three() {
        for (phase, level) in [(0.0, 0.5), (0.25, 1.0), (0.5, 0.5), (0.75, 0.0)] {
            assert_near(out(sine(), &[phase]), level, &format!("phase {phase}"));
        }
    }

    #[test]
    fn a_triangle_starts_dark_and_peaks_at_half_the_phase() {
        for (phase, level) in [(0.0, 0.0), (0.25, 0.5), (0.5, 1.0), (0.75, 0.5), (1.0, 0.0)] {
            assert_near(out(triangle(), &[phase]), level, &format!("phase {phase}"));
        }
    }

    #[test]
    fn a_square_is_full_while_the_phase_is_below_its_duty() {
        for (phase, duty, level) in [
            (0.0, 0.5, 1.0),
            (0.25, 0.5, 1.0),
            (0.5, 0.5, 0.0),
            (0.75, 0.5, 0.0),
            (0.2, 0.25, 1.0),
            (0.25, 0.25, 0.0),
            (0.0, 0.0, 0.0),
        ] {
            let case = format!("phase {phase}, duty {duty}");
            assert_near(out(square(), &[phase, duty]), level, &case);
        }
    }

    #[test]
    fn a_window_is_full_inside_its_width_and_its_feather_slopes_the_edge() {
        // Center, position, width, feather.
        for (inputs, level) in [
            ([0.5, 0.5, 0.5, 0.0], 1.0),
            ([0.5, 0.25, 0.5, 0.0], 1.0),
            ([0.5, 0.75, 0.5, 0.0], 1.0),
            ([0.5, 0.2, 0.5, 0.0], 0.0),
            ([0.2, 0.3, 0.5, 0.0], 1.0),
            ([0.5, 0.5, 0.0, 0.0], 0.0),
            ([0.5, 0.5, 0.0, 1.0], 0.0),
            // A full feather slopes from the center to the edge.
            ([0.5, 0.5, 0.5, 1.0], 1.0),
            ([0.5, 0.375, 0.5, 1.0], 0.5),
            ([0.5, 0.25, 0.5, 1.0], 0.0),
            ([0.5, 0.1, 0.5, 1.0], 0.0),
            // Half a feather slopes over the outer half.
            ([0.5, 0.3125, 0.5, 0.5], 0.5),
            ([0.5, 0.375, 0.5, 0.5], 1.0),
            ([0.5, 0.25, 0.5, 0.5], 0.0),
            ([0.5, 0.26, 0.5, 0.01], 1.0),
        ] {
            assert_near(out(window(), &inputs), level, &format!("{inputs:?}"));
        }
    }
}
