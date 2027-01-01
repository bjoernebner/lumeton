//! The ways a fixture type gets its Dim: a dimmer channel, a virtual dimmer on a color mixer or a
//! color wheel, or an On/Off.

use super::common;
use super::common::Frame;
use super::common::{STAGE, blank_show, holding};

use crate::dmx::{DmxAddress, PatchAddress, UniverseNumber};
use crate::model::{
    CapabilityBody, CapabilityInstance, EffectType, Fixture, FixtureType, Setting, Show,
};
use crate::runtime::{FxChainHold, HeldBytes};
use crate::value::{Color, Percent};
use common::{TypeBuilder, ch, color_of, dim_of, dmx_at, first_universe, fixture_at, instance_of};
use serde_json::json;
use uuid::Uuid;

const FIXTURE: Uuid = Uuid::from_u128(2);
const RGB_TYPE: Uuid = Uuid::from_u128(10);
const BAR_TYPE: Uuid = Uuid::from_u128(20);
const BAR_CELL: Uuid = Uuid::from_u128(201);

/// Without a dimmer channel, so its color gets a virtual dimmer.
fn rgb_type() -> FixtureType {
    TypeBuilder::new(RGB_TYPE, "RGB").rgb(None).build()
}

/// A master dimmer on the body and the color in a cell below it.
fn bar_type() -> FixtureType {
    TypeBuilder::new(BAR_TYPE, "Bar")
        .part(BAR_CELL)
        .dimmer(None, 1)
        .rgb(Some(BAR_CELL))
        .build()
}

fn fixture(fixture_type_id: Option<Uuid>) -> Fixture {
    fixture_at(FIXTURE, fixture_type_id, 1, 1, &[])
}

fn show_with(fixture: Fixture) -> Show {
    blank_show()
        .with_type(STAGE, rgb_type())
        .with_type(STAGE, bar_type())
        .with_fixture(STAGE, fixture)
}

fn instances(show: &Show) -> Vec<CapabilityInstance> {
    show.stages()[0].fixtures[0]
        .capability_instances
        .iter()
        .copied()
        .collect()
}

fn first_bytes(show: &Show) -> Vec<u8> {
    dmx_at(show, 0.0).bytes()[..4].to_vec()
}

/// Adds a track that holds the capability at `value`: a level, or a hue at full saturation.
fn playing(show: Show, capability_id: Uuid, effect_type: EffectType, value: f32) -> Show {
    let instance_id = instance_of(&show, FIXTURE, capability_id);
    let values = match effect_type {
        EffectType::Color => &[value, 1.0][..],
        _ => &[value],
    };
    let number = capability_id.as_u128().wrapping_add(1000);
    holding(show, number, instance_id, effect_type, values)
}

#[test]
fn a_virtual_dimmer_scales_what_its_mixer_sends() {
    let show = show_with(fixture(Some(RGB_TYPE)));
    // The color alone is dark; the virtual dimmer alone dims white.
    let red = playing(show.clone(), color_of(RGB_TYPE), EffectType::Color, 0.0);
    assert_eq!(first_bytes(&red), [0, 0, 0, 0]);
    let half = playing(show, dim_of(RGB_TYPE), EffectType::Dim, 0.5);
    assert_eq!(first_bytes(&half), [128, 128, 128, 0]);
    let half_red = playing(red, dim_of(RGB_TYPE), EffectType::Dim, 0.5);
    assert_eq!(first_bytes(&half_red), [128, 0, 0, 0]);
}

#[test]
fn a_color_below_a_dimmer_channel_keeps_a_dim_of_its_own_and_the_dimmer_dims_the_device() {
    let show = show_with(fixture(Some(BAR_TYPE)));
    let kinds = instances(&show).len();
    assert_eq!(kinds, 3, "the Dim of the bar, Color and Dim of its cell");
    // The cell gets a virtual dimmer, so the bar has two Dims.
    let red = playing(show, color_of(BAR_CELL), EffectType::Color, 0.0);
    assert_eq!(first_bytes(&red), [0, 0, 0, 0]);
    let lit_red = playing(red, dim_of(BAR_CELL), EffectType::Dim, 1.0);
    assert_eq!(first_bytes(&lit_red), [0, 255, 0, 0]);
    let half_red = playing(lit_red, dim_of(BAR_TYPE), EffectType::Dim, 0.5);
    assert_eq!(first_bytes(&half_red), [128, 255, 0, 0]);
}

#[test]
fn a_fixture_without_a_type_compiles_and_sends_nothing() {
    let show = show_with(fixture(None));
    assert!(instances(&show).is_empty());
    assert_eq!(first_bytes(&show), [0, 0, 0, 0]);
}

const SPOT_TYPE: Uuid = Uuid::from_u128(50);

/// Its Dim is an On/Off on the shutter. `closed` and `open` are ranges of DMX values.
fn shutter_spot_type(closed: (u32, u32), open: (u32, u32), default: u32) -> FixtureType {
    let body = CapabilityBody::OnOff {
        ch: ch(1, 1),
        settings: vec![
            Setting::new("Open", open.0, open.1),
            Setting::new("Closed", closed.0, closed.1).dark(),
        ],
    };
    TypeBuilder::new(SPOT_TYPE, "Spot")
        .free_channel(1, default)
        .capability(None, dim_of(SPOT_TYPE), body)
        .build()
}

#[test]
fn an_on_off_picks_its_dark_setting_at_zero_and_the_other_above() {
    let spot_show = |spot_type: FixtureType| {
        blank_show()
            .with_type(STAGE, spot_type)
            .with_fixture(STAGE, fixture(Some(SPOT_TYPE)))
    };
    // A setting of one value sends that value.
    let show = spot_show(shutter_spot_type((0, 0), (255, 255), 255));
    assert_eq!(first_bytes(&show)[0], 0, "nothing plays: the Dim is dark");
    let dark = playing(show.clone(), dim_of(SPOT_TYPE), EffectType::Dim, 0.0);
    assert_eq!(first_bytes(&dark)[0], 0);
    let faint = playing(show, dim_of(SPOT_TYPE), EffectType::Dim, 0.01);
    assert_eq!(first_bytes(&faint)[0], 255);

    // Open from 0 to 9, closed from 10 to 19: a setting sends the middle of its values.
    let show = spot_show(shutter_spot_type((10, 19), (0, 9), 0));
    let dark = playing(show.clone(), dim_of(SPOT_TYPE), EffectType::Dim, 0.0);
    assert_eq!(first_bytes(&dark)[0], 14);
    let faint = playing(show, dim_of(SPOT_TYPE), EffectType::Dim, 0.01);
    assert_eq!(first_bytes(&faint)[0], 4);
}

/// For example a shutter that is closed at both ends of its channel.
#[test]
fn an_on_off_is_dark_in_each_of_its_dark_settings() {
    let body = CapabilityBody::OnOff {
        ch: ch(1, 1),
        settings: vec![
            Setting::new("Closed", 0, 7).dark(),
            Setting::new("Open", 8, 247),
            Setting::new("Closed", 248, 255).dark(),
        ],
    };
    let spot_type = TypeBuilder::new(SPOT_TYPE, "Spot")
        .free_channel(1, 0)
        .capability(None, dim_of(SPOT_TYPE), body)
        .build();
    let show = blank_show()
        .with_type(STAGE, spot_type)
        .with_fixture(STAGE, fixture(Some(SPOT_TYPE)));
    let dim = instance_of(&show, FIXTURE, dim_of(SPOT_TYPE));
    let address = PatchAddress {
        universe: UniverseNumber::FIRST,
        address: DmxAddress::FIRST,
    };
    // The check holds the shutter at each byte, and the FX Chain reads the level that goes out.
    for (byte, level) in [(3, 0.0), (100, 1.0), (250, 0.0)] {
        let mut held = HeldBytes::default();
        held.lay(FxChainHold::Check, [(address, byte)]);
        let frame = Frame {
            focus: Some(dim),
            held,
            ..Frame::default()
        };
        let fx_chain = frame.fx_chain(&show);
        assert_eq!(
            fx_chain["output"]["mix"]["dim"].as_f64(),
            Some(level),
            "shutter at {byte}"
        );
    }
}

const WHEEL_TYPE: Uuid = Uuid::from_u128(60);

/// Channel 1 is a color wheel: dark up to 9, red up to 19, white up to 29, dark again up to 39.
fn wheel_type() -> TypeBuilder {
    let color = |saturation| Color::new(Percent::ZERO, saturation);
    let wheel = CapabilityBody::ColorWheel {
        ch: ch(1, 1),
        settings: vec![
            Setting::new("Off", 0, 9).dark(),
            Setting::new("Red", 10, 19).with_color(color(Percent::ONE)),
            Setting::new("White", 20, 29).with_color(color(Percent::ZERO)),
            Setting::new("Off", 30, 39).dark(),
        ],
    };
    TypeBuilder::new(WHEEL_TYPE, "Wheel")
        .free_channel(1, 0)
        .capability(None, color_of(WHEEL_TYPE), wheel)
}

fn wheel_show(wheel_type: FixtureType) -> Show {
    blank_show()
        .with_type(STAGE, wheel_type)
        .with_fixture(STAGE, fixture(Some(WHEEL_TYPE)))
}

const DARK: u8 = 4;
const RED: u8 = 14;
const WHITE: u8 = 24;

#[test]
fn a_virtual_dimmer_turns_its_wheel_dark_at_zero_and_lets_the_color_through_above() {
    let virtual_dimmer = CapabilityBody::VirtualDimmer {};
    let show = wheel_show(
        wheel_type()
            .capability(None, dim_of(WHEEL_TYPE), virtual_dimmer)
            .build(),
    );
    let red = |show| playing(show, color_of(WHEEL_TYPE), EffectType::Color, 0.0);
    let dim = |show, level| playing(show, dim_of(WHEEL_TYPE), EffectType::Dim, level);
    let lit = dim(red(show.clone()), 1.0);
    for (case, show, byte) in [
        ("nothing plays", show.clone(), DARK),
        ("only a color", red(show.clone()), DARK),
        ("only a faint Dim", dim(show.clone(), 0.01), WHITE),
        ("a faint Dim over red", dim(red(show.clone()), 0.01), RED),
        ("red over a faint Dim", red(dim(show.clone(), 0.01)), RED),
        ("a Dim at zero over red", dim(red(show), 0.0), DARK),
        (
            "Master Dim at zero",
            lit.clone().set_master_dim(Percent::ZERO),
            DARK,
        ),
    ] {
        assert_eq!(first_bytes(&show)[0], byte, "{case}");
    }

    // Blackout turns the wheel dark, and the FX Chain says so instead of a color.
    let frame = |blackout| Frame {
        blackout,
        focus: Some(instance_of(&lit, FIXTURE, color_of(WHEEL_TYPE))),
        ..Frame::default()
    };
    let dark = frame(true).of(&lit).mixes.output.dmx;
    assert_eq!(first_universe(&dark).bytes()[0], DARK);
    for (blackout, red) in [(false, 1.0), (true, 0.0)] {
        assert_eq!(
            frame(blackout).fx_chain(&lit)["output"]["mix"],
            json!({"kind": "color", "r": red, "g": 0.0, "b": 0.0})
        );
    }
}

#[test]
fn a_wheel_beside_a_dimmer_channel_never_turns_dark() {
    let show = wheel_show(wheel_type().dimmer(None, 1).build());
    assert_eq!(first_bytes(&show)[..2], [WHITE, 0]);
    let blackout = Frame {
        blackout: true,
        ..Frame::default()
    };
    let dark = blackout.of(&show).mixes.output.dmx;
    assert_eq!(first_universe(&dark).bytes()[..2], [WHITE, 0]);
}
