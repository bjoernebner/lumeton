//! The stage shows one look per lamp, read back from the bytes that went out.

use super::common;
use super::common::{PROGRAM, STAGE, blank_show};
use crate::model::LevelPlay;

use crate::compile::compile;
use crate::model::{CapabilityBody, ChannelRange, Channels, Fixture, FixtureType, Setting};
use crate::runtime::{LightPreview, previews_from_dmx};
use crate::value::{Color, Percent};
use common::{TypeBuilder, ch, dim_of, dmx_at, fixture_at, one_universe};
use uuid::Uuid;

const BAR_TYPE: Uuid = Uuid::from_u128(10);
const LAMP_TYPE: Uuid = Uuid::from_u128(20);

/// A master dimmer on channel 1 and two RGB cells on 2 to 7.
fn bar_type() -> FixtureType {
    let (first, second) = (Uuid::from_u128(101), Uuid::from_u128(102));
    TypeBuilder::new(BAR_TYPE, "Bar")
        .part(first)
        .part(second)
        .dimmer(None, 1)
        .rgb(Some(first))
        .rgb(Some(second))
        .build()
}

fn fixture(id: u128, fixture_type_id: Option<Uuid>, start_address: i32) -> Fixture {
    fixture_at(
        Uuid::from_u128(id),
        fixture_type_id,
        start_address,
        start_address,
        &[],
    )
}

#[test]
fn each_cell_of_a_bar_shows_its_own_color_dimmed_by_the_master() {
    let lights = lights_of(bar_type(), &[(1, 255), (2, 255), (7, 255)]);
    assert_eq!(rgbs(&lights), [(255, 0, 0), (0, 0, 255)]);
    let lights = lights_of(bar_type(), &[(1, 0), (2, 255), (7, 255)]);
    assert_eq!(rgbs(&lights), [DARK, DARK]);
}

#[test]
fn a_fixture_without_a_type_has_no_lights() {
    let show = blank_show().with_fixture(STAGE, fixture(30, None, 1));
    let compiled = compile(&show, PROGRAM, STAGE).unwrap().show;
    let previews = previews_from_dmx(&compiled.preview_plans, &one_universe(&[]));
    assert!(previews[0].lights.is_empty());
}

const SPOT_TYPE: Uuid = Uuid::from_u128(0x5000);

/// The channels of the spot, as its manual counts them.
const COLOR_WHEEL: u16 = 6;
const GOBO_WHEEL: u16 = 7;
const PRISM: u16 = 9;
const DIMMER: u16 = 11;
const SHUTTER: u16 = 12;
const ZOOM: u16 = 15;
const FROST: u16 = 16;
const IRIS: u16 = 17;

const GOBOS: Uuid = Uuid::from_u128(0x5007);

/// By the number in the manual.
fn spot_channel(number: u16) -> Channels {
    ch(number, 1)
}

/// 8 DMX values wide.
fn colored(name: &str, dmx_from: u32, hue_deg: f32, saturation: f32) -> Setting {
    let color = Color::new(
        Percent::from_fraction(hue_deg / 360.0),
        Percent::from_fraction(saturation),
    );
    Setting::new(name, dmx_from, dmx_from + 7).with_color(color)
}

fn strobe(ch: Channels, dmx_from: u32, dmx_to: u32) -> CapabilityBody {
    CapabilityBody::Strobe(LevelPlay {
        range: ChannelRange::new(ch, dmx_from, dmx_to),
        settings: Vec::new(),
    })
}

/// Follows the 15 channel mode of the Chauvet Intimidator Spot 375ZX, with a frost and an iris
/// added: a color wheel outside of a Color, a gobo wheel that also shakes and spins, a prism, a
/// shutter with strobes, and a zoom that starts wide.
fn zoom_spot_type() -> FixtureType {
    let colors = vec![
        colored("Open", 0, 0.0, 0.0),
        colored("Red", 8, 0.0, 1.0),
        colored("Yellow", 16, 60.0, 1.0),
        colored("Green", 24, 120.0, 1.0),
        colored("Blue", 32, 240.0, 1.0),
        colored("CTO", 40, 30.0, 0.4),
        colored("Cyan", 48, 180.0, 1.0),
        colored("Magenta", 56, 300.0, 1.0),
    ];
    let gobo_wheel = spot_channel(GOBO_WHEEL);
    let mut gobos = vec![Setting::new("Open", 0, 7)];
    gobos.extend((1..8).map(|place| {
        let name = format!("Gobo {place}");
        Setting::new(&name, 8 * place, 8 * place + 7).with_image(&name)
    }));
    let prism = spot_channel(PRISM);
    let prisms = vec![
        Setting::new("Open", 0, 2),
        Setting::new("6-facet prism", 3, 127),
        Setting::new("Open", 128, 131),
        Setting::new("5-facet prism", 132, 255),
    ];
    let shutter = spot_channel(SHUTTER);
    let first_strobe = CapabilityBody::Strobe(LevelPlay {
        range: ChannelRange::new(shutter, 8, 76),
        settings: vec![
            Setting::new("Closed", 0, 3).dark(),
            Setting::new("Open", 4, 7),
        ],
    });
    let id = |number: u128| Uuid::from_u128(0x5000 + number);
    let mut spot =
        TypeBuilder::new(SPOT_TYPE, "Zoom Spot").motion(None, 2, (-270.0, 270.0), (-135.0, 135.0));
    // Channels 5 to 10, the dimmer on 11, then 12 to 17.
    for default in [0, 0, 0, 0, 0, 128] {
        spot = spot.free_channel(1, default);
    }
    spot = spot.dimmer(None, 1);
    for default in [7, 0, 0, 127, 0, 0] {
        spot = spot.free_channel(1, default);
    }
    let wheel = CapabilityBody::Custom {
        name: "Color Wheel".into(),
        range: ChannelRange::new(spot_channel(COLOR_WHEEL), 0, 63),
        settings: colors,
    };
    spot.capability(None, id(6), wheel)
        .capability(
            None,
            GOBOS,
            CapabilityBody::Gobo(LevelPlay {
                range: ChannelRange::new(gobo_wheel, 0, 63),
                settings: gobos,
            }),
        )
        .capability(
            None,
            id(9),
            CapabilityBody::Prism(LevelPlay {
                range: ChannelRange::new(prism, 0, 255),
                settings: prisms,
            }),
        )
        .capability(None, id(12), first_strobe)
        .capability(None, id(13), strobe(shutter, 77, 145))
        .capability(None, id(14), strobe(shutter, 146, 215))
        .capability(
            None,
            id(15),
            CapabilityBody::Zoom(LevelPlay {
                range: ChannelRange::new(spot_channel(ZOOM), 255, 0),
                settings: Vec::new(),
            }),
        )
        .capability(
            None,
            id(16),
            CapabilityBody::Frost(LevelPlay {
                range: ChannelRange::new(spot_channel(FROST), 0, 255),
                settings: Vec::new(),
            }),
        )
        // The iris is open on 0, as on most fixtures.
        .capability(
            None,
            id(17),
            CapabilityBody::Iris(LevelPlay {
                range: ChannelRange::new(spot_channel(IRIS), 255, 0),
                settings: Vec::new(),
            }),
        )
        .build()
}

/// At address 1, for the given bytes by channel number.
fn lights_of(fixture_type: FixtureType, bytes: &[(u16, u8)]) -> Vec<LightPreview> {
    let type_id = fixture_type.id;
    let show = blank_show()
        .with_type(STAGE, fixture_type)
        .with_fixture(STAGE, fixture(30, Some(type_id), 1));
    let compiled = compile(&show, PROGRAM, STAGE).unwrap().show;
    let bytes: Vec<(i32, u8)> = bytes
        .iter()
        .map(|(channel, value)| (i32::from(*channel), *value))
        .collect();
    previews_from_dmx(&compiled.preview_plans, &one_universe(&bytes))[0]
        .lights
        .clone()
}

/// With its dimmer full and its shutter open; `bytes` come on top.
fn spot_light(bytes: &[(u16, u8)]) -> LightPreview {
    let mut all = vec![(DIMMER, 255), (SHUTTER, 7), (ZOOM, 127)];
    all.extend_from_slice(bytes);
    let lights = lights_of(zoom_spot_type(), &all);
    assert_eq!(lights.len(), 1);
    lights[0]
}

fn rgb(light: LightPreview) -> (u8, u8, u8) {
    let byte = |level: f32| (level * 255.0).round() as u8;
    (
        byte(light.color.r),
        byte(light.color.g),
        byte(light.color.b),
    )
}

fn rgbs(lights: &[LightPreview]) -> Vec<(u8, u8, u8)> {
    lights.iter().map(|light| rgb(*light)).collect()
}

const WHITE: (u8, u8, u8) = (255, 255, 255);
const DARK: (u8, u8, u8) = (0, 0, 0);

/// A dimmer on channel 1 and this capability on a second channel that rests on 0.
fn lamp_with(body: impl FnOnce(Channels) -> CapabilityBody) -> FixtureType {
    TypeBuilder::new(LAMP_TYPE, "Lamp")
        .dimmer(None, 1)
        .free_channel(1, 0)
        .capability(None, Uuid::from_u128(23), body(ch(2, 1)))
        .build()
}

/// The Dim and the strobe share DMX values, so neither plays and the channel sends its default 255.
/// The lamp shines without blinking.
#[test]
fn a_dim_that_does_not_play_shows_the_default_its_channel_sends() {
    let silent = TypeBuilder::new(LAMP_TYPE, "Lamp")
        .free_channel(1, 255)
        .capability(
            None,
            dim_of(LAMP_TYPE),
            CapabilityBody::Dim(LevelPlay {
                range: ChannelRange::new(ch(1, 1), 0, 255),
                settings: Vec::new(),
            }),
        )
        .capability(None, Uuid::from_u128(23), strobe(ch(1, 1), 0, 255))
        .build();
    assert_eq!(silent.silent_capabilities().len(), 2);
    let show = blank_show()
        .with_type(STAGE, silent.clone())
        .with_fixture(STAGE, fixture(30, Some(LAMP_TYPE), 1));
    assert_eq!(dmx_at(&show, 0.0).bytes()[0], 255);
    let light = lights_of(silent, &[(1, 255)])[0];
    assert_eq!(rgb(light), WHITE);
    assert_eq!(light.strobe, None);
}

#[test]
fn zoom_runs_from_narrow_at_the_start_of_its_range_to_wide_at_its_end() {
    // Wide on 0, narrow on 255.
    assert_eq!(spot_light(&[(ZOOM, 0)]).zoom, Some(1.0));
    assert_eq!(spot_light(&[(ZOOM, 255)]).zoom, Some(0.0));

    let narrow_first = lamp_with(|channel| {
        CapabilityBody::Zoom(LevelPlay {
            range: ChannelRange::new(channel, 0, 255),
            settings: Vec::new(),
        })
    });
    assert_eq!(lights_of(narrow_first, &[(2, 255)])[0].zoom, Some(1.0));
}

#[test]
fn each_setting_of_a_gobo_wheel_with_an_image_puts_its_gobo_into_the_beam() {
    let gobo = |dmx: u8| spot_light(&[(GOBO_WHEEL, dmx)]).gobo;
    let place = |dmx: u8| gobo(dmx).map(|gobo| gobo.place);
    assert_eq!(place(0), None);
    assert_eq!(place(7), None);
    assert_eq!(place(8), Some(1));
    assert_eq!(place(63), Some(7));
    // The stage finds the picture through the capability and the place.
    assert_eq!(gobo(16).unwrap().capability_id, GOBOS);
    // Where the wheel shakes or spins it has no setting.
    assert_eq!(place(64), None);
    assert_eq!(place(200), None);
}

#[test]
fn frost_and_iris_run_from_the_start_of_their_range_to_its_end() {
    assert_eq!(spot_light(&[]).frost, Some(0.0));
    assert_eq!(spot_light(&[(FROST, 255)]).frost, Some(1.0));
    assert_eq!(spot_light(&[]).iris, Some(1.0));
    assert_eq!(spot_light(&[(IRIS, 255)]).iris, Some(0.0));
}

#[test]
fn a_prism_is_in_the_beam_anywhere_but_in_the_setting_its_channel_rests_in() {
    // Rests on 0, in the setting from 0 to 2 that sends 1.
    assert!(!spot_light(&[(PRISM, 0)]).prism);
    assert!(!spot_light(&[(PRISM, 1)]).prism);
    assert!(!spot_light(&[(PRISM, 2)]).prism);
    assert!(spot_light(&[(PRISM, 3)]).prism);
    assert!(spot_light(&[(PRISM, 200)]).prism);
    // Without a setting on the default value, that value alone takes the prism out.
    let prism_lamp = || {
        lamp_with(|channel| {
            CapabilityBody::Prism(LevelPlay {
                range: ChannelRange::new(channel, 0, 255),
                settings: vec![Setting::new("Prism", 1, 255)],
            })
        })
    };
    assert!(!lights_of(prism_lamp(), &[(2, 0)])[0].prism);
    assert!(lights_of(prism_lamp(), &[(2, 1)])[0].prism);
}

#[test]
fn every_strobe_blinks_from_slow_to_fast_and_an_open_shutter_does_not() {
    assert_eq!(spot_light(&[(SHUTTER, 7)]).strobe, None);
    assert_eq!(spot_light(&[(SHUTTER, 8)]).strobe, Some(0.0));
    assert_eq!(spot_light(&[(SHUTTER, 76)]).strobe, Some(1.0));
    // Pulse and random strobes each start slow again.
    assert_eq!(spot_light(&[(SHUTTER, 77)]).strobe, Some(0.0));
    assert_eq!(spot_light(&[(SHUTTER, 215)]).strobe, Some(1.0));
    assert_eq!(spot_light(&[(SHUTTER, 216)]).strobe, None);
    assert_eq!(rgb(spot_light(&[(SHUTTER, 100)])), WHITE);
}

/// The second channel only strobes and rests on 0.
#[test]
fn a_strobe_channel_on_its_default_value_does_not_blink() {
    let strobe_lamp = || lamp_with(|channel| strobe(channel, 0, 255));
    let resting = lights_of(strobe_lamp(), &[(1, 255), (2, 0)])[0];
    assert_eq!(resting.strobe, None);
    assert_eq!(rgb(resting), WHITE);
    assert_eq!(
        lights_of(strobe_lamp(), &[(1, 255), (2, 255)])[0].strobe,
        Some(1.0)
    );
}

#[test]
fn a_shutter_makes_the_light_dark_only_in_a_setting_of_its_strobe_that_is_dark() {
    // Closed from 0 to 3, open from 4 to 7.
    assert_eq!(rgb(spot_light(&[(SHUTTER, 0)])), DARK);
    assert_eq!(rgb(spot_light(&[(SHUTTER, 3)])), DARK);
    assert_eq!(rgb(spot_light(&[(SHUTTER, 4)])), WHITE);
    assert_eq!(rgb(spot_light(&[(SHUTTER, 255)])), WHITE);
    // A strobe from 8 on without a dark setting lets the light through below it.
    let par = lamp_with(|channel| strobe(channel, 8, 255));
    let light = lights_of(par, &[(1, 255), (2, 0)])[0];
    assert_eq!(rgb(light), WHITE);
    assert_eq!(light.strobe, None);
}

#[test]
fn an_on_off_that_is_the_dim_of_its_lamp_is_dark_in_its_dark_setting_alone() {
    let shutter_lamp = || {
        let body = CapabilityBody::OnOff {
            ch: ch(1, 1),
            settings: vec![
                Setting::new("Off", 0, 7).dark(),
                Setting::new("On", 248, 255),
            ],
        };
        TypeBuilder::new(LAMP_TYPE, "Shutter Dim")
            .free_channel(1, 0)
            .capability(None, dim_of(LAMP_TYPE), body)
            .build()
    };
    assert_eq!(rgb(lights_of(shutter_lamp(), &[(1, 0)])[0]), DARK);
    assert_eq!(rgb(lights_of(shutter_lamp(), &[(1, 7)])[0]), DARK);
    assert_eq!(rgb(lights_of(shutter_lamp(), &[(1, 100)])[0]), WHITE);
}

#[test]
fn a_setting_with_a_color_that_no_color_plays_tints_the_light() {
    assert_eq!(rgb(spot_light(&[(COLOR_WHEEL, 0)])), WHITE);
    assert_eq!(rgb(spot_light(&[(COLOR_WHEEL, 8)])), (255, 0, 0));
    assert_eq!(rgb(spot_light(&[(COLOR_WHEEL, 32)])), (0, 0, 255));
    // Beyond the settings there is no tint.
    assert_eq!(rgb(spot_light(&[(COLOR_WHEEL, 100)])), WHITE);
    assert_eq!(rgb(spot_light(&[(COLOR_WHEEL, 8), (DIMMER, 0)])), DARK);
}

#[test]
fn a_capability_on_a_part_shapes_the_lights_of_that_part_and_not_its_siblings() {
    let (first, second) = (Uuid::from_u128(101), Uuid::from_u128(102));
    let range = |number: u16| ChannelRange::new(ch(number, 1), 0, 255);
    let two_heads = TypeBuilder::new(BAR_TYPE, "Two Heads")
        .part(first)
        .part(second)
        .rgb(Some(first))
        .rgb(Some(second))
        .free_channel(3, 0)
        .capability(
            Some(first),
            Uuid::from_u128(22),
            CapabilityBody::Zoom(LevelPlay {
                range: range(7),
                settings: Vec::new(),
            }),
        )
        .capability(
            Some(first),
            Uuid::from_u128(23),
            CapabilityBody::Prism(LevelPlay {
                range: range(8),
                settings: Vec::new(),
            }),
        )
        .capability(
            None,
            Uuid::from_u128(24),
            CapabilityBody::Frost(LevelPlay {
                range: range(9),
                settings: Vec::new(),
            }),
        )
        .build();
    let lights = lights_of(two_heads, &[(7, 255), (8, 255), (9, 255)]);
    assert_eq!(lights.len(), 2);
    assert_eq!((lights[0].zoom, lights[0].prism), (Some(1.0), true));
    assert_eq!((lights[1].zoom, lights[1].prism), (None, false));
    // The frost sits on the fixture itself and softens both.
    assert_eq!((lights[0].frost, lights[1].frost), (Some(1.0), Some(1.0)));
}

const HEAD: Uuid = Uuid::from_u128(201);
const ZONES: [Uuid; 3] = [
    Uuid::from_u128(202),
    Uuid::from_u128(203),
    Uuid::from_u128(204),
];
const PIGTAIL: Uuid = Uuid::from_u128(205);
const HEAD_WHEEL: Uuid = Uuid::from_u128(210);

/// A head with a dimmer on channel 1 and a color wheel on 2 (open up to 9, red from 10 to 19),
/// three RGB zones on 3 to 11 below it, and an empty part beside it.
fn zone_wash_type() -> FixtureType {
    use crate::model::{AxisDegrees, AxisLengths, FixturePart};
    let part = |id: Uuid, parts: Vec<FixturePart>| FixturePart {
        id,
        name: "Part".into(),
        offset: AxisLengths::ZERO,
        rotation: AxisDegrees::ZERO,
        parts: parts.into(),
    };
    let red = Color::new(Percent::ZERO, Percent::ONE);
    let body = CapabilityBody::ColorWheel {
        ch: ch(2, 1),
        settings: vec![
            Setting::new("Open", 0, 9),
            Setting::new("Red", 10, 19).with_color(red),
        ],
    };
    let mut wash = TypeBuilder::new(BAR_TYPE, "Zone Wash")
        .dimmer(Some(HEAD), 1)
        .free_channel(1, 0)
        .capability(Some(HEAD), HEAD_WHEEL, body)
        .rgb(Some(ZONES[0]))
        .rgb(Some(ZONES[1]))
        .rgb(Some(ZONES[2]))
        .unchecked();
    let zones = ZONES.map(|zone| part(zone, Vec::new())).to_vec();
    wash.parts = vec![part(HEAD, zones), part(PIGTAIL, Vec::new())].into();
    wash.check().unwrap();
    wash
}

#[test]
fn the_lamps_are_the_lowest_parts_with_a_dim_or_a_color_and_what_sits_above_acts_on_them() {
    // Every zone mixes yellow; the wheel is open.
    let yellow = [
        (1, 255),
        (3, 255),
        (4, 255),
        (6, 255),
        (7, 255),
        (9, 255),
        (10, 255),
    ];
    let lights = lights_of(zone_wash_type(), &yellow);
    // The three zones are the lamps, neither the head nor the empty part.
    assert_eq!(lights.len(), 3);
    assert_eq!(rgbs(&lights), [(255, 255, 0); 3]);
    // The wheel above acts like a filter, so only the red comes through.
    let mut tinted = yellow.to_vec();
    tinted.push((2, 15));
    assert_eq!(
        rgbs(&lights_of(zone_wash_type(), &tinted)),
        [(255, 0, 0); 3]
    );
    let mut dimmed = yellow.to_vec();
    dimmed[0] = (1, 0);
    assert_eq!(rgbs(&lights_of(zone_wash_type(), &dimmed)), [DARK; 3]);
}

#[test]
fn a_part_is_one_lamp_however_many_dims_and_colors_it_has() {
    let red = Color::new(Percent::ZERO, Percent::ONE);
    let body = CapabilityBody::ColorWheel {
        ch: ch(5, 1),
        settings: vec![Setting::new("Red", 10, 19).with_color(red)],
    };
    let spot = TypeBuilder::new(LAMP_TYPE, "Spot")
        .dimmer(None, 1)
        .rgb(None)
        .free_channel(1, 0)
        .capability(None, HEAD_WHEEL, body)
        .build();
    let lights = lights_of(spot.clone(), &[(1, 255), (2, 255), (3, 255)]);
    assert_eq!(rgbs(&lights), [(255, 255, 0)]);
    let lights = lights_of(spot, &[(1, 255), (2, 255), (3, 255), (5, 12)]);
    assert_eq!(rgbs(&lights), [(255, 0, 0)]);
}
