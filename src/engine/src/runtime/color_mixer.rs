//! What the emitters or filters of a color mixer send for a color.

use crate::dmx::{ColorSpace, DmxUniverse, MixerColor};
use crate::runtime::patched::PatchedRange;
use crate::value::{COLD_WHITE, Color, Percent, WARM_WHITE, WARM_WHITE_HUE, WHITE_SATURATION};
use strum::EnumCount;

/// Writes the color, scaled by the virtual dimmer. A CMY mixer dims toward full, where its filters
/// let nothing through.
pub(super) fn pack_color(
    color: Color,
    color_space: ColorSpace,
    mixer_colors: &[Option<PatchedRange>; MixerColor::COUNT],
    dim: Percent,
    dmx: &mut DmxUniverse,
) {
    let has = mixer_colors.map(|mixer_color| mixer_color.is_some());
    let levels = mixer_color_levels(color, color_space, &has, dim);
    for (mixer_color, level) in mixer_colors.iter().zip(levels) {
        if let Some(mixer_color) = mixer_color {
            mixer_color.write(dmx, Percent::from_fraction(level));
        }
    }
}

/// The level of each mixer color for a color. `has` says which ones the mixer has.
fn mixer_color_levels(
    color: Color,
    color_space: ColorSpace,
    has: &[bool; MixerColor::COUNT],
    dim: Percent,
) -> [f32; MixerColor::COUNT] {
    let has = |mixer_color: MixerColor| has[mixer_color.index()];
    let scale = dim.fraction();
    let (hue, sat) = (color.hue().fraction(), color.saturation().fraction());
    let (red, green, blue) = color.rgb();
    let mut levels = [0.0_f32; MixerColor::COUNT];
    if color_space == ColorSpace::Cmy {
        let filter = |light: f32| 1.0 - light * scale;
        levels[MixerColor::Cyan.index()] = filter(red);
        levels[MixerColor::Magenta.index()] = filter(green);
        levels[MixerColor::Yellow.index()] = filter(blue);
        return levels;
    }
    // Both whites are full at white; toward orange the cold one gives less, toward blue the warm
    // one.
    let (warm, cold) = white_shares(warmth(color));
    let mut whites = [
        (MixerColor::WarmWhite, warm),
        (MixerColor::ColdWhite, cold),
        (MixerColor::White, 1.0),
    ];
    for (mixer_color, share) in &mut whites {
        if !has(*mixer_color) {
            *share = 0.0;
        }
    }
    let [(_, warm_share), (_, cold_share), _] = whites;
    if has(MixerColor::Red) && has(MixerColor::Green) && has(MixerColor::Blue) {
        // The whites give the pale part of the color, and red, green and blue the rest. Warm and
        // cold white count as one light and come first, then white.
        let mut rest = [red, green, blue];
        let tinted: [f32; 3] =
            std::array::from_fn(|at| warm_share * WARM_WHITE[at] + cold_share * COLD_WHITE[at]);
        let tinted_part = rest
            .iter()
            .zip(tinted)
            .filter(|(_, light)| *light > 0.0)
            .fold(1.0_f32, |part, (color, light)| part.min(color / light));
        for (color, light) in rest.iter_mut().zip(tinted) {
            *color = (*color - tinted_part * light).max(0.0);
        }
        levels[MixerColor::WarmWhite.index()] = tinted_part * warm_share;
        levels[MixerColor::ColdWhite.index()] = tinted_part * cold_share;
        if has(MixerColor::White) {
            let white = rest.iter().fold(1.0_f32, |least, color| least.min(*color));
            for color in &mut rest {
                *color -= white;
            }
            levels[MixerColor::White.index()] = white;
        }
        levels[MixerColor::Red.index()] = rest[0];
        levels[MixerColor::Green.index()] = rest[1];
        levels[MixerColor::Blue.index()] = rest[2];
    } else {
        // Without all of red, green and blue the whites stay on, the brightest of them full.
        let brightest = whites
            .iter()
            .fold(0.0_f32, |brightest, (_, share)| brightest.max(*share));
        for (mixer_color, share) in whites {
            if has(mixer_color) {
                levels[mixer_color.index()] = if brightest > 0.0 {
                    share / brightest
                } else {
                    1.0
                };
            }
        }
        levels[MixerColor::Red.index()] = red;
        levels[MixerColor::Green.index()] = green;
        levels[MixerColor::Blue.index()] = blue;
    }
    for (mixer_color, center) in MixerColor::EXTRA_HUES {
        if has(mixer_color) {
            levels[mixer_color.index()] =
                sat * (1.0 - hue_distance(hue, center) / (1.0 / 12.0)).clamp(0.0, 1.0);
        }
    }
    for level in &mut levels {
        *level = level.clamp(0.0, 1.0) * scale;
    }
    levels
}

/// 1 is orange at least as saturated as the warm white, 0 is white or a hue in between, -1 is blue
/// at least as saturated as the cold white.
fn warmth(color: Color) -> f32 {
    let (hue, saturation) = (color.hue().fraction(), color.saturation().fraction());
    (saturation / WHITE_SATURATION).min(1.0)
        * (std::f32::consts::TAU * (hue - WARM_WHITE_HUE)).cos()
}

/// Both full at 0.
pub(crate) fn white_shares(warmth: f32) -> (f32, f32) {
    ((1.0 + warmth).min(1.0), (1.0 - warmth).min(1.0))
}

/// For a Kelvin channel: 0 warm, 0.5 neutral, 1 cold.
pub(crate) fn color_temperature_level(color: Color) -> Percent {
    Percent::from_fraction((1.0 - warmth(color)) / 2.0)
}

fn hue_distance(a: f32, b: f32) -> f32 {
    let wrapped = (a - b) - (a - b).floor();
    wrapped.min(1.0 - wrapped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::patched::tests::{bytes, range};

    fn mixer(mixer_colors: &[MixerColor]) -> [Option<PatchedRange>; MixerColor::COUNT] {
        let mut ranges = [None; MixerColor::COUNT];
        for (number, mixer_color) in (1..).zip(mixer_colors) {
            ranges[mixer_color.index()] = Some(range(&[number], 0, 255));
        }
        ranges
    }

    fn color(hue: f32, sat: f32) -> Color {
        Color::new(Percent::from_fraction(hue), Percent::from_fraction(sat))
    }

    fn mixed(
        mixer_colors: &[MixerColor],
        space: ColorSpace,
        hue: f32,
        sat: f32,
        dim: f32,
    ) -> Vec<u8> {
        let mut dmx = DmxUniverse::new();
        let dim = Percent::from_fraction(dim);
        pack_color(color(hue, sat), space, &mixer(mixer_colors), dim, &mut dmx);
        bytes(&dmx, mixer_colors.len() as i32)
    }

    /// An RGB mixer with the mixer colors `has`, undimmed.
    fn levels(hue: f32, sat: f32, has: &[bool; MixerColor::COUNT]) -> [f32; MixerColor::COUNT] {
        mixer_color_levels(color(hue, sat), ColorSpace::Rgb, has, Percent::ONE)
    }

    #[test]
    fn the_pale_part_of_a_color_comes_from_the_whites_and_the_colorful_rest_from_red_green_and_blue()
     {
        use MixerColor::{Blue, ColdWhite, Green, Red, WarmWhite, White};
        const R: MixerColor = Red;
        const G: MixerColor = Green;
        const B: MixerColor = Blue;
        const W: MixerColor = White;
        const WW: MixerColor = WarmWhite;
        const CW: MixerColor = ColdWhite;
        // Hue and saturation: warm 100 %, warm 50 %, neutral, cold 100 %, pastel violet, red.
        let colors = [
            (1.0 / 12.0, 4.0 / 7.0),
            (1.0 / 12.0, 2.0 / 7.0),
            (1.0 / 12.0, 0.0),
            (7.0 / 12.0, 4.0 / 7.0),
            (0.75, 0.4),
            (0.0, 1.0),
        ];
        // The expected percent per device and color. A mixer color not named is at 0.
        type Percents = &'static [(MixerColor, i32)];
        let devices: [(&[MixerColor], [Percents; 6]); 8] = [
            (
                &[R, G, B],
                [
                    &[(R, 100), (G, 71), (B, 43)],
                    &[(R, 100), (G, 86), (B, 71)],
                    &[(R, 100), (G, 100), (B, 100)],
                    &[(R, 43), (G, 71), (B, 100)],
                    &[(R, 80), (G, 60), (B, 100)],
                    &[(R, 100)],
                ],
            ),
            (
                &[R, G, B, W],
                [
                    &[(W, 43), (R, 57), (G, 29)],
                    &[(W, 71), (R, 29), (G, 14)],
                    &[(W, 100)],
                    &[(W, 43), (G, 29), (B, 57)],
                    &[(W, 60), (R, 20), (B, 40)],
                    &[(R, 100)],
                ],
            ),
            (
                &[R, G, B, WW],
                [
                    &[(WW, 100), (R, 30), (G, 21), (B, 13)],
                    &[(WW, 100), (R, 30), (G, 36), (B, 41)],
                    &[(WW, 100), (R, 30), (G, 50), (B, 70)],
                    &[(R, 43), (G, 71), (B, 100)],
                    &[(WW, 65), (R, 35), (G, 28), (B, 81)],
                    &[(R, 100)],
                ],
            ),
            (
                &[R, G, B, WW, CW],
                [
                    &[(WW, 100), (R, 30), (G, 21), (B, 13)],
                    &[(WW, 100), (CW, 50), (R, 15), (G, 11), (B, 6)],
                    &[(WW, 100), (CW, 100)],
                    &[(CW, 100), (R, 13), (G, 21), (B, 30)],
                    &[(WW, 47), (CW, 73), (R, 25), (B, 35)],
                    &[(R, 100)],
                ],
            ),
            (
                &[R, G, B, W, WW, CW],
                [
                    &[(WW, 100), (W, 13), (R, 17), (G, 9)],
                    &[(WW, 100), (CW, 50), (W, 6), (R, 9), (G, 4)],
                    &[(WW, 100), (CW, 100)],
                    &[(CW, 100), (W, 13), (G, 9), (B, 17)],
                    &[(WW, 47), (CW, 73), (R, 25), (B, 35)],
                    &[(R, 100)],
                ],
            ),
            (
                &[WW, CW],
                [
                    &[(WW, 100)],
                    &[(WW, 100), (CW, 50)],
                    &[(WW, 100), (CW, 100)],
                    &[(CW, 100)],
                    &[(WW, 65), (CW, 100)],
                    &[(WW, 100), (CW, 13)],
                ],
            ),
            // Without all of red, green and blue the warm white stays on.
            (
                &[R, WW],
                [
                    &[(R, 100), (WW, 100)],
                    &[(R, 100), (WW, 100)],
                    &[(R, 100), (WW, 100)],
                    &[(R, 43), (WW, 100)],
                    &[(R, 80), (WW, 100)],
                    &[(R, 100), (WW, 100)],
                ],
            ),
            (
                &[W],
                [
                    &[(W, 100)],
                    &[(W, 100)],
                    &[(W, 100)],
                    &[(W, 100)],
                    &[(W, 100)],
                    &[(W, 100)],
                ],
            ),
        ];
        for (device, expected) in devices {
            let mut has = [false; MixerColor::COUNT];
            for mixer_color in device {
                has[mixer_color.index()] = true;
            }
            for ((hue, sat), expected) in colors.into_iter().zip(expected) {
                let levels = levels(hue, sat, &has);
                // The table rounds to whole percent, and floating point may land a hair below half
                // a percent.
                for mixer_color in device {
                    let percent = levels[mixer_color.index()] * 100.0;
                    let named = expected.iter().find(|(named, _)| named == mixer_color);
                    let wanted = named.map_or(0, |(_, percent)| *percent);
                    assert!(
                        (percent - wanted as f32).abs() <= 0.501,
                        "{mixer_color:?} of {device:?} at hue {hue}, saturation {sat}: {percent} %"
                    );
                }
            }
        }
        // A Kelvin channel runs from warm at 0 % to cold at 100 %.
        let kelvin = [0, 25, 50, 100, 68, 7];
        for ((hue, sat), wanted) in colors.into_iter().zip(kelvin) {
            let percent = color_temperature_level(color(hue, sat)).fraction() * 100.0;
            assert!(
                (percent - wanted as f32).abs() <= 0.501,
                "Kelvin channel at hue {hue}, saturation {sat}: {percent} %"
            );
        }
    }

    #[test]
    fn the_mixer_glides_over_hue_and_saturation() {
        use MixerColor::{Blue, ColdWhite, Green, Pink, Red, WarmWhite, White};
        let device = [Red, Green, Blue, White, WarmWhite, ColdWhite, Pink];
        let mut has = [false; MixerColor::COUNT];
        for mixer_color in device {
            has[mixer_color.index()] = true;
        }
        let at = |hue: f32, sat: f32| levels(hue, sat, &has);
        let steps = 720;
        for sat_step in 0..=20 {
            let sat = sat_step as f32 / 20.0;
            for step in 0..steps {
                let (here, next) = (step as f32 / steps as f32, (step + 1) as f32 / steps as f32);
                for (a, b) in at(here, sat).iter().zip(at(next, sat)) {
                    assert!((a - b).abs() < 0.02, "jump at hue {here}, saturation {sat}");
                }
            }
        }
        for step in 0..steps {
            let hue = step as f32 / steps as f32;
            for sat_step in 0..200 {
                let (here, next) = (sat_step as f32 / 200.0, (sat_step + 1) as f32 / 200.0);
                for (a, b) in at(hue, here).iter().zip(at(hue, next)) {
                    assert!((a - b).abs() < 0.03, "jump at hue {hue}, saturation {here}");
                }
            }
        }
    }

    #[test]
    fn an_extra_emitter_is_full_at_its_hue_and_dark_a_twelfth_of_the_circle_away() {
        for (mixer_color, hue) in MixerColor::EXTRA_HUES {
            let mut has = [false; MixerColor::COUNT];
            has[mixer_color.index()] = true;
            let level = |hue: f32| levels(hue, 1.0, &has)[mixer_color.index()];
            let near = |level: f32, wanted: f32| (level - wanted).abs() < 1e-5;
            assert!(near(level(hue), 1.0), "{mixer_color:?}");
            assert!(near(level(hue + 1.0 / 24.0), 0.5), "{mixer_color:?}");
            assert!(near(level(hue - 1.0 / 12.0), 0.0), "{mixer_color:?}");
        }
    }

    #[test]
    fn a_virtual_dimmer_closes_the_filters_of_a_cmy_mixer() {
        use MixerColor::{Cyan, Magenta, Yellow};
        let mixer_colors = [Cyan, Magenta, Yellow];
        // Red needs cyan open. Dimmed to nothing, every filter is full in.
        assert_eq!(
            mixed(&mixer_colors, ColorSpace::Cmy, 0.0, 1.0, 1.0),
            [0, 255, 255]
        );
        assert_eq!(
            mixed(&mixer_colors, ColorSpace::Cmy, 0.0, 1.0, 0.0),
            [255, 255, 255]
        );
        assert_eq!(
            mixed(&mixer_colors, ColorSpace::Cmy, 0.0, 0.0, 0.5),
            [128, 128, 128]
        );
    }
}
