//! Nodes for colors.

use super::{NodeCategory, NodeDefinition, ResultDefinition, hue_input, input, result};
use crate::node::NodeResults;
use crate::value::{Color, Percent, gradient_color};

pub(super) fn color_mix() -> NodeDefinition {
    NodeDefinition::new(
        "ColorMix",
        "Color Mix",
        NodeCategory::Color,
        "Blends from color A to color B by Amount: 0 gives A, 1 gives B. The two mix like light: A goes out while B comes up, so colors far apart turn pale in between.",
        vec![
            hue_input("aHue", "A Hue", Percent::ZERO),
            input("aSaturation", "A Sat", Percent::ONE),
            hue_input("bHue", "B Hue", Percent::ZERO),
            input("bSaturation", "B Sat", Percent::ONE),
            input("amount", "Amount", Percent::ZERO),
        ],
        vec![
            ResultDefinition::hue("hue", "Hue"),
            result::<Percent>("saturation", "Sat"),
        ],
        |inputs, _| {
            let a = Color::new(inputs.get(0)?, inputs.get(1)?);
            let b = Color::new(inputs.get(2)?, inputs.get(3)?);
            let color = a.mix_toward(b, inputs.get(4)?);
            Some(NodeResults::two(color.hue(), color.saturation()))
        },
    )
}

pub(super) fn gradient() -> NodeDefinition {
    NodeDefinition::new(
        "Gradient",
        "Gradient",
        NodeCategory::Color,
        "The color at Position on the gradient, as Hue and Saturation. Between two stops their colors mix like light.",
        vec![input("position", "Position", Percent::ZERO)],
        vec![ResultDefinition::hue("hue", "Hue"), result::<Percent>("saturation", "Sat")],
        |inputs, _| {
            let position: Percent = inputs.get(0)?;
            let count = inputs.len().saturating_sub(1) / 3;
            let color = gradient_color(position, count, |index| {
                let first = 1 + 3 * index;
                let color = Color::new(inputs.get(first + 1)?, inputs.get(first + 2)?);
                Some((inputs.get(first)?, color))
            })?;
            Some(NodeResults::two(color.hue(), color.saturation()))
        },
    )
    .with_stops()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::{NodeContext, NodeInputs, ValueSource};
    use crate::value::{GradientStop, GradientStops, Value};

    /// The stops follow the input in `inputs`, as the compiler passes them.
    fn sample(stops: &GradientStops, position: f32) -> Option<Color> {
        let mut sources = vec![ValueSource::Fixed(Value::from(Percent::from_fraction(
            position,
        )))];
        for stop in stops.as_slice() {
            sources.push(ValueSource::Fixed(Value::from(stop.position())));
            sources.push(ValueSource::Fixed(Value::from(stop.color().hue())));
            sources.push(ValueSource::Fixed(Value::from(stop.color().saturation())));
        }
        let results = (gradient().evaluate)(
            &NodeInputs::new(&sources, &[], &[]),
            &NodeContext::default(),
        )?;
        Some(Color::new(results.get(0)?.to()?, results.get(1)?.to()?))
    }

    fn stop(position: f32, degrees: f32) -> GradientStop {
        GradientStop::new(
            Percent::from_fraction(position),
            Color::new(Percent::from_fraction(degrees / 360.0), Percent::ONE),
        )
    }

    fn assert_hue(color: Option<Color>, degrees: f32) {
        let found = color.unwrap().hue().fraction() * 360.0;
        assert!(
            (found - degrees).abs() < 0.01,
            "hue {found}, expected {degrees}"
        );
    }

    #[test]
    fn a_gradient_gives_the_color_of_its_stops_at_position() {
        let stops =
            GradientStops::new(&[stop(0.0, 0.0), stop(0.25, 120.0), stop(1.0, 240.0)]).unwrap();
        assert_hue(sample(&stops, 0.0), 0.0);
        assert_hue(sample(&stops, 0.125), 60.0);
        assert_hue(sample(&stops, 0.25), 120.0);
        assert_hue(sample(&stops, 0.625), 180.0);
        assert_hue(sample(&stops, 1.0), 240.0);
    }

    #[test]
    fn a_color_mix_goes_from_a_to_b_and_toward_white_keeps_its_hue() {
        let percent = |fraction| ValueSource::Fixed(Value::from(Percent::from_fraction(fraction)));
        let mixed = |a: (f32, f32), b: (f32, f32), amount: f32| {
            let sources = [
                percent(a.0 / 360.0),
                percent(a.1),
                percent(b.0 / 360.0),
                percent(b.1),
                percent(amount),
            ];
            let results = (color_mix().evaluate)(
                &NodeInputs::new(&sources, &[], &[]),
                &NodeContext::default(),
            )?;
            Some(Color::new(results.get(0)?.to()?, results.get(1)?.to()?))
        };
        let (yellow, cyan) = ((60.0, 1.0), (180.0, 1.0));
        assert_hue(mixed(yellow, cyan, 0.0), 60.0);
        assert_hue(mixed(yellow, cyan, 0.25), 80.0);
        assert_hue(mixed(yellow, cyan, 1.0), 180.0);
        // White has no hue of its own.
        let half_white = mixed((0.0, 1.0), (240.0, 0.0), 0.5);
        assert_hue(half_white, 0.0);
        assert_eq!(half_white.unwrap().saturation(), Percent::HALF);
    }
}
