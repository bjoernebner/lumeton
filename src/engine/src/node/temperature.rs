//! The temperature control: gives the graph the `hue` and `saturation` of a white, from warm at 0
//! over neutral at a half to cold at 1. The ends are the mixer's warm and cold white, so white LEDs
//! and a Kelvin channel follow the knob in even steps.

use crate::node::{NodeContext, NodeInputs, NodeResults};
use crate::value::{Color, Percent, WARM_WHITE_HUE, WHITE_SATURATION};

pub(crate) fn temperature(inputs: &NodeInputs, _: &NodeContext) -> Option<NodeResults> {
    let temperature: Percent = inputs.get(0)?;
    let color = color_of(temperature);
    Some(NodeResults::two(color.hue(), color.saturation()))
}

/// The hue jumps from warm to cold at neutral, where the saturation is 0.
fn color_of(temperature: Percent) -> Color {
    // 1 at either end, 0 at neutral.
    let offset = 2.0 * temperature.fraction() - 1.0;
    let hue = if offset > 0.0 {
        WARM_WHITE_HUE + 0.5
    } else {
        WARM_WHITE_HUE
    };
    Color::new(
        Percent::from_fraction(hue),
        Percent::from_fraction(offset.abs() * WHITE_SATURATION),
    )
}

#[cfg(test)]
mod tests {
    use super::color_of;

    use crate::value::Percent;

    #[test]
    fn the_knob_runs_from_the_warm_white_over_white_to_the_cold_white() {
        // Position, then hue in degrees and saturation in percent.
        let rows = [
            ("Warm 100 %", 0.0, 30.0, 4.0 / 7.0 * 100.0),
            ("Warm 50 %", 0.25, 30.0, 2.0 / 7.0 * 100.0),
            ("Neutral", 0.5, 30.0, 0.0),
            ("Cold 100 %", 1.0, 210.0, 4.0 / 7.0 * 100.0),
            ("Cold 40 %", 0.7, 210.0, 0.4 * 4.0 / 7.0 * 100.0),
        ];
        for (name, position, hue, saturation) in rows {
            let color = color_of(Percent::from_fraction(position));
            let degrees = f64::from(color.hue().fraction()) * 360.0;
            let percent = f64::from(color.saturation().fraction()) * 100.0;
            assert!((degrees - hue).abs() < 1e-3, "{name}: hue {degrees}");
            assert!(
                (percent - saturation).abs() < 1e-3,
                "{name}: saturation {percent}"
            );
        }
    }
}
