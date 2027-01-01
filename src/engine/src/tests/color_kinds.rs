//! How each kind of Color makes a color: a mixer mixes it, a wheel jumps to the nearest setting, a
//! Kelvin channel follows its warmth. The master `hue` acts before that.

use super::common;
use super::common::Frame;
use super::common::{STAGE, blank_show, holding};
use crate::model::LevelPlay;

use crate::dmx::MixerColor;
use crate::model::{
    CapabilityBody, ChannelRange, EffectType, FixtureType, HueShift, Setting, Show,
};
use crate::value::{Color, Percent};
use common::{TypeBuilder, ch, color_of, dmx_at, fixture_at};
use serde_json::json;
use uuid::Uuid;

const FIXTURE: Uuid = Uuid::from_u128(2);
const SPOT_TYPE: Uuid = Uuid::from_u128(10);
const WHEEL: Uuid = Uuid::from_u128(11);

/// 20 DMX values wide.
fn position(name: &str, dmx_from: u32, hue_degrees: f64, saturation: f32) -> Setting {
    Setting::new(name, dmx_from, dmx_from + 19).with_color(Color::new(
        Percent::from_percent(hue_degrees / 3.6),
        Percent::from_fraction(saturation),
    ))
}

/// On channel 1.
fn wheel(settings: Vec<Setting>) -> CapabilityBody {
    CapabilityBody::ColorWheel {
        ch: ch(1, 1),
        settings,
    }
}

/// A color wheel on address 1 (open, red, green and blue, 20 values each, then a rotation without a
/// color), a dimmer on 2, a mixer on 3 to 5.
fn spot_type() -> FixtureType {
    let settings = vec![
        position("Open", 0, 0.0, 0.0),
        position("Red", 20, 0.0, 1.0),
        position("Green", 40, 120.0, 1.0),
        position("Blue", 60, 240.0, 1.0),
        Setting::new("Rainbow", 80, 255),
    ];
    TypeBuilder::new(SPOT_TYPE, "Spot")
        .free_channel(1, 0)
        .dimmer(None, 1)
        .rgb(None)
        .capability(None, WHEEL, wheel(settings))
        .build()
}

fn spot_show() -> Show {
    blank_show().with_type(STAGE, spot_type()).with_fixture(
        STAGE,
        fixture_at(
            FIXTURE,
            Some(SPOT_TYPE),
            1,
            1,
            &[
                (Uuid::from_u128(21), WHEEL),
                (Uuid::from_u128(22), color_of(SPOT_TYPE)),
            ],
        ),
    )
}

/// Adds a Color track that holds the instance at this color.
fn colored(show: Show, instance: u128, hue_degrees: f32, saturation: f32) -> Show {
    let values = [hue_degrees / 360.0, saturation];
    let instance_id = Uuid::from_u128(instance);
    holding(
        show,
        instance * 1000,
        instance_id,
        EffectType::Color,
        &values,
    )
}

fn first_bytes(show: &Show) -> Vec<u8> {
    dmx_at(show, 0.0).bytes()[..5].to_vec()
}

#[test]
fn a_color_wheel_turns_to_the_middle_of_the_setting_nearest_the_color_and_jumps() {
    let wheel =
        |hue: f32, saturation: f32| first_bytes(&colored(spot_show(), 21, hue, saturation))[0];
    assert_eq!(wheel(0.0, 1.0), 29, "red: the middle of 20 to 39");
    assert_eq!(
        wheel(130.0, 0.9),
        49,
        "a green of its own is the green setting"
    );
    assert_eq!(wheel(240.0, 1.0), 69, "blue");
    assert_eq!(wheel(0.0, 0.1), 9, "a pale color is open");
    // Between red and green the wheel jumps.
    assert_eq!(wheel(50.0, 1.0), 29);
    assert_eq!(wheel(70.0, 1.0), 49);
}

#[test]
fn a_mixer_and_a_wheel_on_one_fixture_are_two_colors_that_play_apart() {
    let show = spot_show();
    assert_eq!(
        first_bytes(&show),
        [9, 0, 255, 255, 255],
        "nothing plays: both white, the wheel open"
    );
    let mixed = colored(show.clone(), 22, 0.0, 1.0);
    assert_eq!(first_bytes(&mixed), [9, 0, 255, 0, 0]);
    let turned = colored(show, 21, 240.0, 1.0);
    assert_eq!(first_bytes(&turned), [69, 0, 255, 255, 255]);
    let both = colored(mixed, 21, 240.0, 1.0);
    assert_eq!(first_bytes(&both), [69, 0, 255, 0, 0]);
}

#[test]
fn warm_and_cold_white_are_mixer_colors_of_a_mixer() {
    let tunable = TypeBuilder::new(SPOT_TYPE, "Tunable white")
        .mixer(None, &[MixerColor::WarmWhite, MixerColor::ColdWhite])
        .dimmer(None, 1)
        .build();
    let show = blank_show().with_type(STAGE, tunable).with_fixture(
        STAGE,
        fixture_at(
            FIXTURE,
            Some(SPOT_TYPE),
            1,
            1,
            &[(Uuid::from_u128(22), color_of(SPOT_TYPE))],
        ),
    );
    let whites = |hue: f32, saturation: f32| {
        first_bytes(&colored(show.clone(), 22, hue, saturation))[..2].to_vec()
    };
    assert_eq!(whites(0.0, 0.0), [255, 255], "white is both");
    assert_eq!(
        whites(30.0, 4.0 / 7.0),
        [255, 0],
        "the warm white's own pale orange is the warm one"
    );
    assert_eq!(
        whites(210.0, 4.0 / 7.0),
        [0, 255],
        "the cold white's own pale blue is the cold one"
    );
}

#[test]
fn a_kelvin_channel_runs_from_warm_at_the_start_of_its_range_to_cold_at_its_end() {
    const KELVIN: Uuid = Uuid::from_u128(12);
    let kelvin = |dmx_from: u32, dmx_to: u32| {
        let body = CapabilityBody::ColorTemperature(LevelPlay {
            range: ChannelRange::new(ch(1, 1), dmx_from, dmx_to),
            settings: Vec::new(),
        });
        let cct = TypeBuilder::new(SPOT_TYPE, "CCT Panel")
            .free_channel(1, 0)
            .dimmer(None, 1)
            .capability(None, KELVIN, body)
            .build();
        blank_show().with_type(STAGE, cct).with_fixture(
            STAGE,
            fixture_at(
                FIXTURE,
                Some(SPOT_TYPE),
                1,
                1,
                &[(Uuid::from_u128(23), KELVIN)],
            ),
        )
    };
    let sent = |show: &Show, hue: f32, saturation: f32| {
        first_bytes(&colored(show.clone(), 23, hue, saturation))[0]
    };
    let show = kelvin(0, 255);
    assert_eq!(sent(&show, 30.0, 4.0 / 7.0), 0, "warm");
    assert_eq!(sent(&show, 30.0, 0.0), 128, "neutral");
    assert_eq!(sent(&show, 210.0, 4.0 / 7.0), 255, "cold");
    // A range with its greater value first runs backward.
    let show = kelvin(255, 0);
    assert_eq!(sent(&show, 30.0, 4.0 / 7.0), 255, "warm");
    assert_eq!(sent(&show, 210.0, 4.0 / 7.0), 0, "cold");
}

fn hue_turned(show: Show, degrees: f64) -> Show {
    show.set_master_hue(HueShift::try_from(degrees / 360.0).unwrap())
}

#[test]
fn the_master_hue_turns_the_mixed_color_but_leaves_white() {
    let mixer = |hue: f32, saturation: f32, degrees: f64| {
        let show = hue_turned(colored(spot_show(), 22, hue, saturation), degrees);
        first_bytes(&show)[2..].to_vec()
    };
    let wheel = |hue: f32, degrees: f64| {
        first_bytes(&hue_turned(colored(spot_show(), 21, hue, 1.0), degrees))[0]
    };
    // A third of a turn either way: red becomes green or blue.
    assert_eq!(mixer(0.0, 1.0, 120.0), [0, 255, 0]);
    assert_eq!(mixer(0.0, 1.0, -120.0), [0, 0, 255]);
    // White has no hue to turn.
    assert_eq!(mixer(0.0, 0.0, 120.0), [255, 255, 255]);
    assert_eq!(mixer(60.0, 0.5, 180.0), mixer(240.0, 0.5, 0.0));
    assert_eq!(wheel(0.0, 120.0), 49, "red turned to green");
    assert_eq!(
        wheel(0.0, 40.0),
        29,
        "40 degrees from red is still nearest red"
    );
}

#[test]
fn the_fx_chain_shows_the_color_after_the_master_hue() {
    let after_master = |degrees: f64| {
        let show = hue_turned(colored(spot_show(), 22, 0.0, 1.0), degrees);
        let frame = Frame {
            focus: Some(Uuid::from_u128(22)),
            ..Frame::default()
        };
        frame.fx_chain(&show)["afterMaster"].clone()
    };
    assert_eq!(
        after_master(120.0),
        json!({"kind": "color", "r": 0.0, "g": 1.0, "b": 0.0})
    );
    assert_eq!(
        after_master(0.0),
        json!({"kind": "color", "r": 1.0, "g": 0.0, "b": 0.0})
    );
}
