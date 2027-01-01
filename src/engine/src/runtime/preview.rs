use crate::dmx::{ColorSpace, DmxUniverse, DmxUniverses, MixerColor, UniverseNumber};
use crate::model::DmxRange;
use crate::runtime::color_mixer::white_shares;
use crate::runtime::motion::MotionTravel;
use crate::runtime::patched::{PatchedRange, PatchedSetting, read_value};
use crate::runtime::target::{ColorOutput, DimOutput, dark_holds};
use crate::value::{COLD_WHITE, Color, Percent, WARM_WHITE};
use serde::Serialize;
use strum::EnumCount;
use ts_rs::TS;
use uuid::Uuid;

/// How to read the preview of one fixture from a packed universe, worked out at compile time.
#[derive(Clone, Debug)]
pub(crate) struct FixturePreviewPlan {
    pub fixture_id: Uuid,
    pub universe: UniverseNumber,
    /// One per lamp, in the order of the type's part tree.
    pub lights: Vec<LightPlan>,
    /// The first one of the fixture.
    pub motion: Option<MotionPreviewPlan>,
}

/// A lamp: a lowest part of the type that has a Dim or a Color.
#[derive(Clone, Debug)]
pub(crate) struct LightPlan {
    /// Every Color from the lamp's part up to the fixture, and every other capability there whose
    /// settings name a color. Each acts like a filter. Without any the lamp is white.
    pub colors: Vec<ColorOutput>,
    /// Every Dim with its own bytes from the lamp's part up to the fixture. A virtual dimmer is
    /// already in the bytes of its color.
    pub dimmers: Vec<DimOutput>,
    /// From the lamp's part up to the fixture.
    pub beam: BeamPlan,
}

/// The capabilities that shape the beam. Each is read only while its channel holds a value in its
/// range.
#[derive(Clone, Debug, Default)]
pub(crate) struct BeamPlan {
    /// 0 % is the narrow end.
    pub zooms: Vec<PatchedRange>,
    /// 0 % is the clear end.
    pub frosts: Vec<PatchedRange>,
    /// 0 % is the closed end.
    pub irises: Vec<PatchedRange>,
    pub gobos: Vec<GoboStretch>,
    pub prisms: Vec<RangeOffDefault>,
    /// 0 % is the slow end.
    pub strobes: Vec<RangeOffDefault>,
    /// The settings in which the light is dark, e.g. a closed shutter.
    pub dark_settings: Vec<PatchedSetting>,
}

/// A setting of a gobo wheel and its gobo. A setting without an image is open.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GoboStretch {
    pub stretch: PatchedSetting,
    pub gobo: GoboPreview,
}

/// The gobo in a beam. The stage draws its picture, or a built-in pattern by `place` if the file
/// has none.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct GoboPreview {
    /// Its place among the settings with an image, from 1.
    pub place: u32,
    pub capability_id: Uuid,
}

/// A range that shows nothing on the default of its channel: there a strobe does not blink and a
/// prism is out.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RangeOffDefault {
    pub range: PatchedRange,
    /// The values that count as the default, the smaller first.
    pub default: DmxRange,
}

impl RangeOffDefault {
    /// `None` outside the range and on the default.
    fn level(self, dmx: &DmxUniverse) -> Option<f32> {
        let value = read_value(dmx, self.range.address)?;
        if (self.default.from..=self.default.to).contains(&value) {
            return None;
        }
        level_inside(self.range, dmx)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct MotionPreviewPlan {
    pub pan: Option<PatchedRange>,
    pub tilt: Option<PatchedRange>,
    pub travel: MotionTravel,
}

/// How one fixture looks on the stage, read back from the outgoing bytes.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FixturePreview {
    pub fixture_id: Uuid,
    /// One per lamp, in the order of the type's part tree.
    pub lights: Vec<LightPreview>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub pan: Option<f32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub tilt: Option<f32>,
}

/// One lamp on the stage. A field is missing when the lamp has no such capability or its channel
/// holds a value outside the range.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LightPreview {
    /// With every Dim and Color that acts on it.
    pub color: LightColor,
    /// 0 is narrow, 1 is wide.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub zoom: Option<f32>,
    /// Missing while the wheel is open.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub gobo: Option<GoboPreview>,
    /// 0 is clear.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub frost: Option<f32>,
    /// 0 is closed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub iris: Option<f32>,
    pub prism: bool,
    /// 0 is slow. Missing while the light does not blink.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub strobe: Option<f32>,
}

/// Each from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
pub struct LightColor {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

pub(crate) fn previews_from_dmx(
    plans: &[FixturePreviewPlan],
    dmx: &DmxUniverses,
) -> Vec<FixturePreview> {
    plans
        .iter()
        .filter_map(|plan| Some(unpack_fixture(plan, dmx.universe(plan.universe)?)))
        .collect()
}

pub(super) fn unpack_fixture(plan: &FixturePreviewPlan, dmx: &DmxUniverse) -> FixturePreview {
    let (pan, tilt) = match plan.motion {
        Some(motion) => {
            let read = |axis: Option<PatchedRange>| axis.and_then(|axis| axis.read(dmx));
            let (pan, tilt) = motion
                .travel
                .angles_for_levels(read(motion.pan), read(motion.tilt));
            (Some(pan), Some(tilt))
        }
        None => (None, None),
    };
    FixturePreview {
        fixture_id: plan.fixture_id,
        lights: plan
            .lights
            .iter()
            .map(|light| unpack_light(light, dmx))
            .collect(),
        pan,
        tilt,
    }
}

fn unpack_light(plan: &LightPlan, dmx: &DmxUniverse) -> LightPreview {
    let beam = &plan.beam;
    let dark = beam.dark_settings.iter().any(|dark| dark.holds(dmx));
    let level: f32 = if dark {
        0.0
    } else {
        plan.dimmers
            .iter()
            .filter_map(|dimmer| dimmer.read(dmx))
            .product()
    };
    let (mut r, mut g, mut b) = (1.0, 1.0, 1.0);
    for color in &plan.colors {
        let (red, green, blue) = color_rgb(color, dmx);
        r *= red;
        g *= green;
        b *= blue;
    }
    LightPreview {
        color: LightColor {
            r: (r * level).clamp(0.0, 1.0),
            g: (g * level).clamp(0.0, 1.0),
            b: (b * level).clamp(0.0, 1.0),
        },
        zoom: first_level(&beam.zooms, dmx),
        gobo: beam
            .gobos
            .iter()
            .find(|gobo| gobo.stretch.holds(dmx))
            .map(|gobo| gobo.gobo),
        frost: first_level(&beam.frosts, dmx),
        iris: first_level(&beam.irises, dmx),
        prism: beam.prisms.iter().any(|prism| prism.level(dmx).is_some()),
        strobe: beam.strobes.iter().find_map(|strobe| strobe.level(dmx)),
    }
}

/// The level of the first range that holds the value of its channel.
fn first_level(ranges: &[PatchedRange], dmx: &DmxUniverse) -> Option<f32> {
    ranges.iter().find_map(|range| level_inside(*range, dmx))
}

/// `None` while the bytes lie outside the range.
fn level_inside(range: PatchedRange, dmx: &DmxUniverse) -> Option<f32> {
    let value = read_value(dmx, range.address)?;
    let (low, high) = (
        range.dmx.from.min(range.dmx.to),
        range.dmx.from.max(range.dmx.to),
    );
    (low..=high)
        .contains(&value)
        .then(|| range.level_of(value).fraction())
}

pub(crate) fn color_rgb(color: &ColorOutput, dmx: &DmxUniverse) -> (f32, f32, f32) {
    match color {
        ColorOutput::Mixer {
            mixer_colors,
            color_space,
        } => compose_rgb(&read_mixer_levels(dmx, mixer_colors), *color_space),
        ColorOutput::Wheel { settings, dark } => match dark_holds(dark, dmx) {
            Some(false) => settings
                .iter()
                .find(|wheel| wheel.setting.holds(dmx))
                .map_or((1.0, 1.0, 1.0), |wheel| wheel.rgb),
            _ => (0.0, 0.0, 0.0),
        },
        ColorOutput::Temperature(range) => temperature_rgb(range.read(dmx).unwrap_or(0.5)),
    }
}

/// The light of a Kelvin channel, 0 warm and 1 cold. Always as bright as it goes, because the
/// channel changes only the tint.
fn temperature_rgb(level: f32) -> (f32, f32, f32) {
    let (warm, cold) = white_shares(1.0 - 2.0 * level.clamp(0.0, 1.0));
    let [r, g, b]: [f32; 3] =
        std::array::from_fn(|at| warm * WARM_WHITE[at] + cold * COLD_WHITE[at]);
    let brightest = r.max(g).max(b);
    if brightest <= 0.0 {
        return (1.0, 1.0, 1.0);
    }
    (r / brightest, g / brightest, b / brightest)
}

/// `None` for a mixer color the light lacks or that has no address.
fn read_mixer_levels(
    dmx: &DmxUniverse,
    mixer_colors: &[Option<PatchedRange>; MixerColor::COUNT],
) -> [Option<f32>; MixerColor::COUNT] {
    mixer_colors.map(|mixer_color| mixer_color.and_then(|mixer_color| mixer_color.read(dmx)))
}

/// The reverse of `mixer_color_levels`. Whites add the pale part, other emitters their own hue.
/// Light past full keeps its hue.
fn compose_rgb(
    levels: &[Option<f32>; MixerColor::COUNT],
    color_space: ColorSpace,
) -> (f32, f32, f32) {
    let value = |mixer_color: MixerColor| levels[mixer_color.index()].unwrap_or(0.0);
    if color_space == ColorSpace::Cmy {
        return (
            1.0 - value(MixerColor::Cyan),
            1.0 - value(MixerColor::Magenta),
            1.0 - value(MixerColor::Yellow),
        );
    }
    let white = value(MixerColor::White);
    let mut r = value(MixerColor::Red) + white;
    let mut g = value(MixerColor::Green) + white;
    let mut b = value(MixerColor::Blue) + white;

    // A warm white is a pale orange, a cold white a pale blue; both together are white.
    let warm = value(MixerColor::WarmWhite);
    let cold = value(MixerColor::ColdWhite);
    r += warm * WARM_WHITE[0] + cold * COLD_WHITE[0];
    g += warm * WARM_WHITE[1] + cold * COLD_WHITE[1];
    b += warm * WARM_WHITE[2] + cold * COLD_WHITE[2];

    for (mixer_color, hue) in MixerColor::EXTRA_HUES {
        let level = value(mixer_color);
        if level <= 0.0 {
            continue;
        }
        let tint = Color::new(Percent::from_fraction(hue), Percent::ONE).rgb();
        r += level * tint.0;
        g += level * tint.1;
        b += level * tint.2;
    }

    // Dims the light as a whole. Capping each channel alone would turn orange with amber into
    // yellow.
    let brightest = r.max(g).max(b);
    if brightest > 1.0 {
        (r / brightest, g / brightest, b / brightest)
    } else {
        (r, g, b)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx::{ChannelAddress, DmxAddress};
    use crate::runtime::color_mixer::pack_color;
    use crate::runtime::target::WheelSetting;
    use crate::value::{Color, Percent};

    fn channel(value: i32) -> PatchedRange {
        PatchedRange {
            address: ChannelAddress {
                coarse: Some(DmxAddress::try_from(value).unwrap()),
                fine: None,
                micro: None,
            },
            dmx: DmxRange::new(0, 255),
        }
    }

    fn universe(levels: &[(i32, f32)]) -> DmxUniverse {
        let mut dmx = DmxUniverse::new();
        for (address, level) in levels {
            channel(*address).write(&mut dmx, Percent::from_fraction(*level));
        }
        dmx
    }

    /// On channels 1 to 4.
    fn rgbw_channels() -> [Option<PatchedRange>; MixerColor::COUNT] {
        let mut mixer_colors = [None; MixerColor::COUNT];
        for (number, mixer_color) in [
            MixerColor::Red,
            MixerColor::Green,
            MixerColor::Blue,
            MixerColor::White,
        ]
        .into_iter()
        .enumerate()
        {
            mixer_colors[mixer_color.index()] = Some(channel(number as i32 + 1));
        }
        mixer_colors
    }

    fn rgbw() -> ColorOutput {
        ColorOutput::Mixer {
            color_space: ColorSpace::Rgb,
            mixer_colors: rgbw_channels(),
        }
    }

    fn close(light: LightPreview, rgb: (f32, f32, f32)) -> bool {
        let color = light.color;
        [(color.r, rgb.0), (color.g, rgb.1), (color.b, rgb.2)]
            .iter()
            .all(|(shown, expected)| (shown - expected).abs() < 0.01)
    }

    /// The output splits a color between white and red, green and blue; the stage has to put it
    /// together again.
    #[test]
    fn a_pale_color_on_a_light_with_white_shows_as_picked() {
        for saturation in [0.0, 0.4, 0.5, 1.0] {
            let picked = Color::new(
                Percent::from_fraction(30.0 / 360.0),
                Percent::from_fraction(saturation),
            );
            let mut dmx = DmxUniverse::new();
            pack_color(
                picked,
                ColorSpace::Rgb,
                &rgbw_channels(),
                Percent::ONE,
                &mut dmx,
            );
            let light = LightPlan {
                colors: vec![rgbw()],
                dimmers: Vec::new(),
                beam: BeamPlan::default(),
            };
            let shown = unpack_light(&light, &dmx);
            assert!(
                close(shown, picked.rgb()),
                "saturation {saturation}: {:?} instead of {:?}",
                shown.color,
                picked.rgb()
            );
        }
    }

    /// The stage paints an emitter in the hue the output uses it for, also when the sum goes past
    /// full.
    #[test]
    fn an_extra_emitter_shows_in_the_hue_the_output_lights_it_up_at() {
        for (mixer_color, hue) in MixerColor::EXTRA_HUES {
            let sent = Color::new(Percent::from_fraction(hue), Percent::ONE).rgb();
            for base in [(0.0, 0.0, 0.0), sent] {
                let mut levels = [None; MixerColor::COUNT];
                levels[MixerColor::Red.index()] = Some(base.0);
                levels[MixerColor::Green.index()] = Some(base.1);
                levels[MixerColor::Blue.index()] = Some(base.2);
                levels[mixer_color.index()] = Some(1.0);
                let shown = compose_rgb(&levels, ColorSpace::Rgb);
                let near = |shown: f32, sent: f32| (shown - sent).abs() < 1e-6;
                assert!(
                    near(shown.0, sent.0) && near(shown.1, sent.1) && near(shown.2, sent.2),
                    "{mixer_color:?} on {base:?}: {shown:?}"
                );
            }
        }
    }

    #[test]
    fn every_dimmer_above_a_light_dims_it() {
        let dmx = universe(&[(1, 1.0), (10, 0.5), (11, 0.5)]);
        let light = LightPlan {
            colors: vec![rgbw()],
            dimmers: vec![
                DimOutput::Channel(channel(10)),
                DimOutput::Channel(channel(11)),
            ],
            beam: BeamPlan::default(),
        };
        assert!(close(unpack_light(&light, &dmx), (0.25, 0.0, 0.0)));
    }

    #[test]
    fn a_plain_lamp_shines_white_at_its_dimmer_level() {
        let dmx = universe(&[(10, 0.5)]);
        let light = LightPlan {
            colors: Vec::new(),
            dimmers: vec![DimOutput::Channel(channel(10))],
            beam: BeamPlan::default(),
        };
        assert!(close(unpack_light(&light, &dmx), (0.5, 0.5, 0.5)));
    }

    #[test]
    fn a_kelvin_channel_shows_warm_and_cold_white_as_bright_as_it_goes() {
        let light = LightPlan {
            colors: vec![ColorOutput::Temperature(channel(1))],
            dimmers: Vec::new(),
            beam: BeamPlan::default(),
        };
        let at = |level: f32| unpack_light(&light, &universe(&[(1, level)]));
        assert!(close(at(0.0), (1.0, 5.0 / 7.0, 3.0 / 7.0)));
        assert!(close(at(0.5), (1.0, 1.0, 1.0)));
        assert!(close(at(1.0), (3.0 / 7.0, 5.0 / 7.0, 1.0)));
    }

    fn setting(address: i32, dmx_from: u32, dmx_to: u32) -> PatchedSetting {
        PatchedSetting {
            address: channel(address).address,
            dmx_from,
            dmx_to,
            sent: dmx_from + (dmx_to - dmx_from) / 2,
        }
    }

    /// Values 20 to 39 are red.
    fn wheel(address: i32) -> ColorOutput {
        ColorOutput::Wheel {
            settings: vec![WheelSetting::new(
                setting(address, 20, 39),
                Color::new(Percent::ZERO, Percent::ONE),
            )],
            dark: Vec::new(),
        }
    }

    fn write(dmx: &mut DmxUniverse, address: i32, value: u8) {
        dmx.write_u8(DmxAddress::try_from(address).unwrap(), value);
    }

    #[test]
    fn a_wheel_shows_the_setting_its_byte_turns_in_and_an_on_off_is_dark_in_its_dark_setting() {
        // The shutter is closed from 0 to 7.
        let on_off = DimOutput::OnOff {
            dark: vec![setting(2, 0, 7)],
            light: setting(2, 248, 255),
        };
        let mut light = LightPlan {
            colors: vec![wheel(1)],
            dimmers: vec![on_off],
            beam: BeamPlan::default(),
        };
        let mut dmx = DmxUniverse::new();
        write(&mut dmx, 1, 20);
        write(&mut dmx, 2, 7);
        assert!(close(unpack_light(&light, &dmx), (0.0, 0.0, 0.0)));
        write(&mut dmx, 2, 32);
        assert!(close(unpack_light(&light, &dmx), (1.0, 0.0, 0.0)));
        // A value without a color lets the light through.
        write(&mut dmx, 1, 5);
        assert!(close(unpack_light(&light, &dmx), (1.0, 1.0, 1.0)));
        // In a dark setting of the wheel nothing comes through.
        if let ColorOutput::Wheel { dark, .. } = &mut light.colors[0] {
            dark.push(setting(1, 0, 9));
        }
        assert!(close(unpack_light(&light, &dmx), (0.0, 0.0, 0.0)));
        write(&mut dmx, 1, 20);
        assert!(close(unpack_light(&light, &dmx), (1.0, 0.0, 0.0)));
    }

    #[test]
    fn every_color_that_acts_on_a_lamp_tints_it_and_a_dark_setting_makes_it_dark() {
        let mut beam = BeamPlan::default();
        beam.dark_settings.push(setting(6, 0, 9));
        let light = LightPlan {
            colors: vec![rgbw(), wheel(5)],
            dimmers: Vec::new(),
            beam,
        };
        // The mixer makes yellow; wheel and shutter are open.
        let mut dmx = universe(&[(1, 1.0), (2, 1.0), (6, 1.0)]);
        assert!(close(unpack_light(&light, &dmx), (1.0, 1.0, 0.0)));
        // The red of the wheel lets only the red through.
        write(&mut dmx, 5, 30);
        assert!(close(unpack_light(&light, &dmx), (1.0, 0.0, 0.0)));
        write(&mut dmx, 6, 4);
        assert!(close(unpack_light(&light, &dmx), (0.0, 0.0, 0.0)));
    }
}
