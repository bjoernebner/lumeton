//! Capabilities that Lumeton does not mix. A Generic group plays them with a level, a Scene group
//! sends a DMX value per scene. A channel that nothing plays sends its default.

use super::common;
use super::common::Frame;
use super::common::{COLOR, GENERIC, STAGE, blank_show, holding};
use crate::model::LevelPlay;
use crate::model::{ClipParameterRef, ShowEdit};

use crate::dmx::DmxUniverse;
use crate::model::{
    Automation, Capability, CapabilityBody, ChannelRange, ClipContent, ClipScene, EffectType,
    FixedValue, FixtureType, Group, GroupAssignment, GroupContent, GroupGrid, GroupHolds, GroupMix,
    NewClipContent, ParameterSetting, Scene, Setting, Show,
};
use crate::value::{AutomationKey, Color, DmxValue, Percent, Segment};
use common::{
    TypeBuilder, UI, all_group, assigned_on_first_stage, ch, console_message, dmx_at, fixture_at,
    instance_of, live_json, play_whole_program, put_track, session_with, steady_effect, track_of,
    with_group,
};
use serde_json::{Value, json};
use uuid::Uuid;

const FIXTURE: Uuid = Uuid::from_u128(2);
const ZOOM_TYPE: Uuid = Uuid::from_u128(10);
const ZOOM: Uuid = Uuid::from_u128(11);
const ZOOM_INSTANCE: Uuid = Uuid::from_u128(12);
const GOBO_GROUP: Uuid = Uuid::from_u128(200);
const GOBO_CLIP: Uuid = Uuid::from_u128(201);
const STARS: Uuid = Uuid::from_u128(210);
const CALM: Uuid = Uuid::from_u128(211);

/// 16 bit, coarse on address 1 and fine on 2, default 0.
fn zoom_type() -> FixtureType {
    zoom_type_with_default(0)
}

fn zoom_type_with_default(default: u32) -> FixtureType {
    TypeBuilder::new(ZOOM_TYPE, "Zoom")
        .channel(None, ZOOM, "Zoom", 2, default)
        .build()
}

fn zoom_show() -> Show {
    zoom_show_of(zoom_type())
}

fn zoom_show_of(fixture_type: FixtureType) -> Show {
    blank_show().with_type(STAGE, fixture_type).with_fixture(
        STAGE,
        fixture_at(FIXTURE, Some(ZOOM_TYPE), 1, 1, &[(ZOOM_INSTANCE, ZOOM)]),
    )
}

/// What one track gives the zoom: a steady level with the blend of its group, or the DMX value of a
/// scene, in a clip with this fade in.
#[derive(Clone, Copy)]
enum Layer {
    Generic { level: f32, blend: f32 },
    Exact { value: i32, fade_in: f64 },
}

fn scenes(scenes: &[(Uuid, &str)]) -> GroupContent {
    GroupContent::Scene {
        scenes: scenes
            .iter()
            .map(|(id, name)| Scene {
                id: *id,
                name: (*name).to_owned(),
            })
            .collect(),
    }
}

/// Assigns a DMX value per scene in the grid of the Scene group.
fn assigned(show: Show, group_id: Uuid, instance_id: Uuid, values: &[(Uuid, i32)]) -> Show {
    let mut grid = show.stages()[0].group_grid(group_id).unwrap().clone();
    let by_scene = values
        .iter()
        .map(|(scene_id, dmx)| (*scene_id, DmxValue::new(*dmx)))
        .collect();
    grid.scene_assignments.insert(instance_id, by_scene);
    assigned_on_first_stage(show, GroupAssignment::Grid(grid)).unwrap()
}

fn zoom_bytes(layers: &[Layer]) -> [u8; 2] {
    zoom_bytes_on(zoom_show(), layers)
}

/// One group per layer. The bytes are those of beat 1, a quarter into a fade in of 4 beats.
fn zoom_bytes_on(show: Show, layers: &[Layer]) -> [u8; 2] {
    let dmx = dmx_at(&zoom_layers(show, layers), 1.0);
    [dmx.bytes()[0], dmx.bytes()[1]]
}

fn zoom_layers(mut show: Show, layers: &[Layer]) -> Show {
    for (index, layer) in layers.iter().enumerate() {
        let number = index as u128;
        let group_id = Uuid::from_u128(200 + number);
        let content = match layer {
            Layer::Generic { level, .. } => {
                let effect_id = Uuid::from_u128(1300 + number);
                show = with_group(show, group_id, GENERIC, vec![Some(ZOOM_INSTANCE)])
                    .edited(ShowEdit::PutEffect(steady_effect(
                        effect_id,
                        "Level",
                        EffectType::Generic,
                        &[*level],
                    )))
                    .unwrap();
                NewClipContent::Effect(effect_id)
            }
            Layer::Exact { value, .. } => {
                let scene_id = Uuid::from_u128(1400 + number);
                let channel = ZOOM_INSTANCE;
                show = with_group(
                    show,
                    group_id,
                    scenes(&[(scene_id, "pick")]),
                    vec![Some(channel)],
                );
                show = assigned(show, group_id, channel, &[(scene_id, *value)]);
                NewClipContent::Scene {}
            }
        };
        let track_id = track_of(&show, group_id).id;
        show = play_whole_program(show, track_id, 1200 + number, content);
        show = match *layer {
            Layer::Generic { blend, .. } => show
                .set_blend(group_id, Percent::from_fraction(blend))
                .unwrap(),
            Layer::Exact { fade_in, .. } => put_track(show, track_id, |track| {
                track.arrangement_clips[0].clip.fade_in = fade_in;
            }),
        };
    }
    show
}

fn dmx_under_blackout(show: &Show) -> DmxUniverse {
    let frame = Frame {
        blackout: true,
        ..Frame::default()
    };
    common::first_universe(&frame.of(show).mixes.output.dmx).clone()
}

fn level(level: f32, blend: f32) -> Layer {
    Layer::Generic { level, blend }
}

fn exact(value: i32) -> Layer {
    Layer::Exact {
        value,
        fade_in: 0.0,
    }
}

/// The Scene group `GOBO_GROUP` holds the zoom with the scenes stars (DMX 40) and calm (nothing
/// assigned), and a clip picks stars.
fn gobo_show() -> (Show, Uuid) {
    let content = scenes(&[(STARS, "stars"), (CALM, "calm")]);
    let show = zoom_show();
    let channel = ZOOM_INSTANCE;
    let show = with_group(show, GOBO_GROUP, content, vec![Some(channel)]);
    let show = assigned(show, GOBO_GROUP, channel, &[(STARS, 40)]);
    let track_id = track_of(&show, GOBO_GROUP).id;
    let show = play_whole_program(
        show,
        track_id,
        GOBO_CLIP.as_u128(),
        NewClipContent::Scene {},
    );
    (show, track_id)
}

#[test]
fn a_channel_nothing_plays_sends_its_default() {
    assert_eq!(zoom_bytes(&[]), [0, 0]);
    let open = zoom_show_of(zoom_type_with_default(0x8010));
    assert_eq!(zoom_bytes_on(open.clone(), &[]), [0x80, 0x10]);
    assert_eq!(
        zoom_bytes_on(open.clone(), &[level(1.0, 0.0)]),
        [0x80, 0x10]
    );
    // The first layer blends from the default, here halfway from 0x8010 to 0xffff.
    assert_eq!(zoom_bytes_on(open, &[level(1.0, 0.5)])[0], 0xc0);
}

const SHARED_TYPE: Uuid = Uuid::from_u128(30);
const STROBE: Uuid = Uuid::from_u128(32);

/// One channel: a dimmer from 0 to 127 and a strobe from 128 (slow) to 255 (fast), as on many PARs.
/// Its default is 10.
fn dim_and_strobe_type() -> FixtureType {
    let channel = ch(1, 1);
    let dim = CapabilityBody::Dim(LevelPlay {
        range: ChannelRange::new(channel, 0, 127),
        settings: Vec::new(),
    });
    let strobe = CapabilityBody::Strobe(LevelPlay {
        range: ChannelRange::new(channel, 128, 255),
        settings: Vec::new(),
    });
    TypeBuilder::new(SHARED_TYPE, "Dim and strobe")
        .free_channel(1, 10)
        .capability(None, common::dim_of(SHARED_TYPE), dim)
        .capability(None, STROBE, strobe)
        .build()
}

fn dim_and_strobe_show() -> Show {
    blank_show()
        .with_type(STAGE, dim_and_strobe_type())
        .with_fixture(STAGE, fixture_at(FIXTURE, Some(SHARED_TYPE), 1, 1, &[]))
}

/// Adds a Dim track at `level`.
fn dimming(show: Show, level: f32) -> Show {
    let instance_id = instance_of(&show, FIXTURE, common::dim_of(SHARED_TYPE));
    holding(show, 300, instance_id, EffectType::Dim, &[level])
}

/// Adds a Generic track that holds the strobe at `level`.
fn strobing(show: Show, level: f32) -> Show {
    let instance_id = instance_of(&show, FIXTURE, STROBE);
    holding(show, 310, instance_id, EffectType::Generic, &[level])
}

fn first_byte(show: &Show) -> u8 {
    dmx_at(show, 0.0).bytes()[0]
}

#[test]
fn a_level_runs_over_the_dmx_range_of_its_capability() {
    let show = dim_and_strobe_show();
    assert_eq!(first_byte(&show), 0, "nothing plays: the Dim is dark");
    assert_eq!(first_byte(&dimming(show.clone(), 1.0)), 127);
    assert_eq!(first_byte(&dimming(show.clone(), 0.0)), 0);
    // 0 % is a slow strobe, not off.
    assert_eq!(first_byte(&strobing(show.clone(), 0.0)), 128);
    assert_eq!(first_byte(&strobing(show.clone(), 1.0)), 255);
    // A range with its greater value first runs backward.
    let mut backward = dim_and_strobe_type();
    for capability in backward.capabilities.iter_mut() {
        if let CapabilityBody::Strobe(LevelPlay { range, .. }) = &mut capability.body {
            (range.dmx_from, range.dmx_to) = (255, 128);
        }
    }
    let show = show.with_type(STAGE, backward);
    assert_eq!(first_byte(&strobing(show.clone(), 0.0)), 255);
    assert_eq!(first_byte(&strobing(show, 1.0)), 128);
}

/// Where two capabilities share DMX values a value could mean both, so neither plays and the
/// channel keeps its default.
#[test]
fn capabilities_that_share_dmx_values_play_nothing_until_they_lie_apart() {
    let mut colliding = dim_and_strobe_type();
    for capability in colliding.capabilities.iter_mut() {
        if let CapabilityBody::Dim(LevelPlay { range, .. }) = &mut capability.body {
            range.dmx_to = 200;
        }
    }
    let show = dim_and_strobe_show().with_type(STAGE, colliding);
    assert_eq!(first_byte(&show), 10);
    assert_eq!(first_byte(&dimming(show.clone(), 1.0)), 10);
    assert_eq!(first_byte(&strobing(show.clone(), 1.0)), 10);
    let apart = show.with_type(STAGE, dim_and_strobe_type());
    assert_eq!(first_byte(&dimming(apart, 1.0)), 127);
}

/// One of two capabilities that share a channel, played by a steady effect.
#[derive(Clone)]
struct SharedLayer {
    capability_id: Uuid,
    content: GroupContent,
    effect_type: EffectType,
    values: &'static [f32],
    /// The byte when the layer comes through fully.
    full: u8,
    /// The byte when the layer has the channel but comes through at nothing: its start value or the
    /// rest of the channel.
    at_nothing: u8,
}

/// What keeps the upper layer from coming through.
#[derive(Clone, Copy, Debug, PartialEq)]
enum HeldBack {
    No,
    BlendAtZero,
    /// The first frame of a fade in.
    FadeInBegins,
    MaskAtZero,
    Muted,
}

/// The shared channel at the program start, with the upper layer held back. Layer `n` has the group
/// `400 + n`.
fn shared_byte(show: &Show, layers: [&SharedLayer; 2], held_back: HeldBack) -> u8 {
    let mut show = show.clone();
    for (number, layer) in (0_u128..).zip(layers) {
        let (group_id, effect_id) = (Uuid::from_u128(400 + number), Uuid::from_u128(410 + number));
        let instance_id = instance_of(&show, FIXTURE, layer.capability_id);
        let effect = steady_effect(effect_id, "Steady", layer.effect_type, layer.values);
        show = with_group(
            show.edited(ShowEdit::PutEffect(effect)).unwrap(),
            group_id,
            layer.content.clone(),
            vec![Some(instance_id)],
        );
        let track_id = track_of(&show, group_id).id;
        show = play_whole_program(
            show,
            track_id,
            420 + number,
            NewClipContent::Effect(effect_id),
        );
    }
    let upper = Uuid::from_u128(401);
    let show = match held_back {
        HeldBack::No => show,
        HeldBack::BlendAtZero => show.set_blend(upper, Percent::ZERO).unwrap(),
        HeldBack::FadeInBegins => {
            let track_id = track_of(&show, upper).id;
            put_track(show, track_id, |track| {
                track.arrangement_clips[0].clip.fade_in = 4.0;
            })
        }
        HeldBack::MaskAtZero => {
            common::masked_to_nothing_at_the_center(show, upper, Uuid::from_u128(430))
        }
        HeldBack::Muted => show.set_mute(upper, true).unwrap(),
    };
    first_byte(&show)
}

const WHEEL: Uuid = Uuid::from_u128(40);
const WHEEL_SPIN: Uuid = Uuid::from_u128(41);

/// Open up to 19, red up to 39, spinning from 40 (slow) to 255 (fast).
fn wheel_and_spin_show() -> Show {
    let channel = ch(1, 1);
    let position = |name: &str, dmx_from: u32, saturation: f32| {
        let color = Color::new(Percent::ZERO, Percent::from_fraction(saturation));
        Setting::new(name, dmx_from, dmx_from + 19).with_color(color)
    };
    let wheel = CapabilityBody::ColorWheel {
        ch: channel,
        settings: vec![position("Open", 0, 0.0), position("Red", 20, 1.0)],
    };
    let spin = common::custom("Spin", ChannelRange::new(channel, 40, 255));
    let wheel_type = TypeBuilder::new(SHARED_TYPE, "Wheel")
        .free_channel(1, 0)
        .capability(None, WHEEL, wheel)
        .capability(None, WHEEL_SPIN, spin)
        .build();
    blank_show()
        .with_type(STAGE, wheel_type)
        .with_fixture(STAGE, fixture_at(FIXTURE, Some(SHARED_TYPE), 1, 1, &[]))
}

const PRISM: Uuid = Uuid::from_u128(50);
const PRISM_SPIN: Uuid = Uuid::from_u128(51);

/// In the beam up to 127 and spinning from 128 on, as two capabilities.
fn prism_show() -> Show {
    let channel = ch(1, 1);
    let prism_type = TypeBuilder::new(SHARED_TYPE, "Prism")
        .free_channel(1, 0)
        .capability(
            None,
            PRISM,
            common::custom("Prism", ChannelRange::new(channel, 0, 127)),
        )
        .capability(
            None,
            PRISM_SPIN,
            common::custom("Spin", ChannelRange::new(channel, 128, 255)),
        )
        .build();
    blank_show()
        .with_type(STAGE, prism_type)
        .with_fixture(STAGE, fixture_at(FIXTURE, Some(SHARED_TYPE), 1, 1, &[]))
}

/// The topmost track with a clip gets a shared channel, however faint the clip. A muted track plays
/// no clip.
#[test]
fn a_shared_channel_goes_to_the_topmost_layer_whose_clip_is_there_however_strong() {
    let mix = GroupMix::NEUTRAL;
    let generic = |capability_id, full, at_nothing| SharedLayer {
        capability_id,
        content: GroupContent::Generic { mix },
        effect_type: EffectType::Generic,
        values: &[1.0],
        full,
        at_nothing,
    };
    let dim = SharedLayer {
        capability_id: common::dim_of(SHARED_TYPE),
        content: GroupContent::Dim { mix },
        effect_type: EffectType::Dim,
        values: &[1.0],
        full: 127,
        at_nothing: 0,
    };
    let red = SharedLayer {
        capability_id: WHEEL,
        content: GroupContent::Color { mix },
        effect_type: EffectType::Color,
        values: &[0.0, 1.0],
        full: 29,
        at_nothing: 9,
    };
    // (show, the two capabilities of its shared channel, case)
    for (show, pair, case) in [
        (
            dim_and_strobe_show(),
            [dim, generic(STROBE, 255, 128)],
            "a Dim next to a strobe",
        ),
        (
            wheel_and_spin_show(),
            [red, generic(WHEEL_SPIN, 255, 40)],
            "a Color next to the spin of its wheel",
        ),
        (
            prism_show(),
            [generic(PRISM, 127, 0), generic(PRISM_SPIN, 255, 128)],
            "two Generic tracks",
        ),
    ] {
        for (lower, upper) in [(&pair[0], &pair[1]), (&pair[1], &pair[0])] {
            let byte = |held_back| shared_byte(&show, [lower, upper], held_back);
            assert_eq!(byte(HeldBack::No), upper.full, "{case}");
            assert_eq!(byte(HeldBack::BlendAtZero), upper.at_nothing, "{case}");
            assert_eq!(byte(HeldBack::FadeInBegins), upper.at_nothing, "{case}");
            assert_eq!(byte(HeldBack::Muted), lower.full, "{case}");
            // Only a Dim, Color or Motion group can have a mask.
            if upper.effect_type != EffectType::Generic {
                assert_eq!(byte(HeldBack::MaskAtZero), upper.at_nothing, "{case}");
            }
        }
    }
    let show = dim_and_strobe_show();
    let dim = instance_of(&show, FIXTURE, common::dim_of(SHARED_TYPE));
    let strobe = instance_of(&show, FIXTURE, STROBE);
    let set_by = |show: &Show, focus: Uuid| {
        let frame = Frame {
            focus: Some(focus),
            ..Frame::default()
        };
        frame.fx_chain(show)["output"]["setBy"].clone()
    };
    let strobe_above = strobing(dimming(show.clone(), 1.0), 0.5);
    assert_eq!(set_by(&strobe_above, dim), json!(strobe));
    assert_eq!(set_by(&strobe_above, strobe), Value::Null);
    let dim_above = dimming(strobing(show.clone(), 0.5), 1.0);
    assert_eq!(set_by(&dim_above, strobe), json!(dim));
    assert_eq!(set_by(&dim_above, dim), Value::Null);
    // Without a track the Dim has it.
    assert_eq!(set_by(&show, strobe), json!(dim));
}

#[test]
fn blackout_sends_what_goes_out_without_tracks_and_nothing_of_the_show() {
    let show = strobing(dimming(dim_and_strobe_show(), 1.0), 1.0);
    assert_eq!(first_byte(&show), 255);
    assert_eq!(dmx_under_blackout(&show).bytes()[0], 0, "the Dim is dark");
    let zoom = zoom_show_of(zoom_type_with_default(0x8010));
    let playing = zoom_layers(zoom, &[level(1.0, 1.0)]);
    assert_eq!(dmx_under_blackout(&playing).bytes()[..2], [0x80, 0x10]);
}

/// One channel: a dimmer up to 99, then a color wheel with white from 100 and red from 150 on. The
/// Dim comes before or after the Color in the type.
fn dim_and_wheel_show(dim_first: bool) -> Show {
    let channel = ch(1, 1);
    let dim = CapabilityBody::Dim(LevelPlay {
        range: ChannelRange::new(channel, 0, 99),
        settings: Vec::new(),
    });
    let setting = |name: &str, from: u32, to: u32, saturation: f32| {
        let color = Color::new(Percent::ZERO, Percent::from_fraction(saturation));
        Setting::new(name, from, to).with_color(color)
    };
    let wheel = CapabilityBody::ColorWheel {
        ch: channel,
        settings: vec![
            setting("White", 100, 149, 0.0),
            setting("Red", 150, 255, 1.0),
        ],
    };
    let mut capabilities = vec![(common::dim_of(SHARED_TYPE), dim), (WHEEL, wheel)];
    if !dim_first {
        capabilities.reverse();
    }
    let builder = TypeBuilder::new(SHARED_TYPE, "Dim and wheel").free_channel(1, 0);
    let fixture_type = capabilities
        .into_iter()
        .fold(builder, |builder, (id, body)| {
            builder.capability(None, id, body)
        })
        .build();
    blank_show()
        .with_type(STAGE, fixture_type)
        .with_fixture(STAGE, fixture_at(FIXTURE, Some(SHARED_TYPE), 1, 1, &[]))
}

fn in_red(show: Show) -> Show {
    let (group_id, effect_id) = (Uuid::from_u128(320), Uuid::from_u128(321));
    let instance_id = instance_of(&show, FIXTURE, WHEEL);
    let show = with_group(show, group_id, COLOR, vec![Some(instance_id)])
        .edited(ShowEdit::PutEffect(steady_effect(
            effect_id,
            "Red",
            EffectType::Color,
            &[0.0, 1.0],
        )))
        .unwrap();
    let track_id = track_of(&show, group_id).id;
    play_whole_program(show, track_id, 322, NewClipContent::Effect(effect_id))
}

#[test]
fn a_dim_that_shares_its_channel_with_a_color_is_dark_without_a_clip_and_under_blackout() {
    for dim_first in [true, false] {
        let show = dim_and_wheel_show(dim_first);
        let red = in_red(show.clone());
        let dimmed = dimming(show.clone(), 1.0);
        // (show, what goes out, under Blackout, case)
        for (show, sent, under_blackout, case) in [
            (&show, 0, 0, "no clip"),
            (&red, 202, 0, "a Color clip"),
            (&dimmed, 99, 0, "a Dim clip"),
        ] {
            let bytes = [first_byte(show), dmx_under_blackout(show).bytes()[0]];
            assert_eq!(
                bytes,
                [sent, under_blackout],
                "{case}, Dim first {dim_first}"
            );
        }
    }
}

#[test]
fn the_fx_chain_of_a_shared_channel_starts_from_the_same_base_layer_in_every_frame() {
    let show = dim_and_wheel_show(true);
    let mut fixture_type = show.stages()[0].fixture_types[0].clone();
    // A strobe takes the values above red.
    for capability in fixture_type.capabilities.iter_mut() {
        if let CapabilityBody::ColorWheel { settings, .. } = &mut capability.body {
            settings[1].dmx_to = 199;
        }
    }
    let strobe = CapabilityBody::Strobe(LevelPlay {
        range: ChannelRange::new(ch(1, 1), 200, 255),
        settings: Vec::new(),
    });
    let strobe = Capability::new(STROBE, strobe);
    fixture_type.capabilities.push_back(strobe);
    let show = show.with_type(STAGE, fixture_type);
    let strobe = instance_of(&show, FIXTURE, STROBE);
    let (mut session, mut renderer) = session_with(in_red(show));
    for message in [
        json!({"kind": "play"}),
        json!({"kind": "fxChainFocus", "instanceId": strobe}),
    ] {
        session.respond(UI, &console_message(&message.to_string()));
    }
    // The first frame puts the Color above the Dim, and the next one starts from that order.
    let mut start = || live_json(&mut session, &mut renderer)["fxChain"]["base"].clone();
    let first = start();
    assert_ne!(first, Value::Null);
    assert_eq!(start(), first);
}

#[test]
fn the_master_dim_dims_a_dim_and_no_generic_capability() {
    let half = dim_and_strobe_show().set_master_dim(Percent::HALF);
    let dimmed = dimming(half.clone(), 1.0);
    assert_eq!(first_byte(&dimmed), 64);
    let strobed = strobing(half, 1.0);
    assert_eq!(first_byte(&strobed), 255);
}

#[test]
fn a_level_blends_from_the_layer_below() {
    assert_eq!(
        zoom_bytes(&[level(0.0, 1.0), level(1.0, 0.5)]),
        [0x80, 0x00]
    );
}

/// No fade acts on a scene.
#[test]
fn a_scene_replaces_the_layer_below_as_soon_as_its_clip_is_there() {
    let fading_in = Layer::Exact {
        value: 37,
        fade_in: 4.0,
    };
    for below in [exact(200), level(0.8, 1.0)] {
        assert_eq!(zoom_bytes(&[below, exact(37)]), [37, 0]);
        // A quarter into its fade in, and in its first frame.
        assert_eq!(zoom_bytes(&[below, fading_in]), [37, 0]);
        let begins = zoom_layers(zoom_show(), &[below, fading_in]);
        assert_eq!(dmx_at(&begins, 0.0).bytes()[..2], [37, 0]);
    }
}

#[test]
fn a_scene_nothing_is_assigned_to_writes_nothing() {
    let (show, track_id) = gobo_show();
    assert_eq!(first_byte(&show), 40, "stars");
    // This stage assigns calm nothing, so the channel keeps its default.
    let calm = show
        .set_parameter_value(
            track_id,
            GOBO_CLIP,
            ClipParameterRef::Scene,
            FixedValue::SceneId(CALM),
        )
        .unwrap();
    assert_eq!(first_byte(&calm), 0);
}

#[test]
fn a_capability_nothing_is_assigned_to_keeps_what_plays_below() {
    let (group_id, effect_id) = (Uuid::from_u128(100), Uuid::from_u128(101));
    let show = with_group(zoom_show(), group_id, GENERIC, vec![Some(ZOOM_INSTANCE)])
        .edited(ShowEdit::PutEffect(steady_effect(
            effect_id,
            "Full",
            EffectType::Generic,
            &[1.0],
        )))
        .unwrap();
    let track_id = track_of(&show, group_id).id;
    let show = play_whole_program(show, track_id, 102, NewClipContent::Effect(effect_id));
    // A Scene group above holds the zoom too, but assigns nothing to its scene.
    let gobo = scenes(&[(STARS, "stars")]);
    let channel = ZOOM_INSTANCE;
    let show = with_group(show, GOBO_GROUP, gobo, vec![Some(channel)]);
    let gobo_track = track_of(&show, GOBO_GROUP).id;
    let show = play_whole_program(show, gobo_track, 201, NewClipContent::Scene {});
    assert_eq!(dmx_at(&show, 0.0).bytes()[..2], [0xff, 0xff]);
}

#[test]
fn a_curve_of_scenes_steps_from_scene_to_scene() {
    let (show, track_id) = gobo_show();
    let channel = ZOOM_INSTANCE;
    let show = assigned(show, GOBO_GROUP, channel, &[(STARS, 40), (CALM, 80)]);
    let key = |beat, scene_id| AutomationKey {
        beat,
        value: scene_id,
        out_segment: Segment::Hold,
    };
    let curve = Automation::new(vec![key(0.0, STARS), key(4.0, CALM), key(8.0, STARS)]).unwrap();
    let show = put_track(show, track_id, |track| {
        track.arrangement_clips[0].clip.content = ClipContent::Scene(ClipScene {
            scene_id: ParameterSetting::Curve(curve),
        });
    });
    let byte_at = |beat| dmx_at(&show, beat).bytes()[0];
    assert_eq!(byte_at(0.0), 40);
    assert_eq!(byte_at(3.9), 40);
    assert_eq!(byte_at(4.0), 80);
    assert_eq!(byte_at(7.9), 80);
    assert_eq!(byte_at(8.0), 40);
}

#[test]
fn a_group_that_holds_a_grid_instead_of_the_zone_all_plays_dark_until_its_grid_is_filled() {
    let show = dimming(dim_and_strobe_show(), 0.0);
    let all_dim = all_group(&show, EffectType::Dim).clone();
    let effect_id = Uuid::from_u128(401);
    let show = show
        .edited(ShowEdit::PutEffect(steady_effect(
            effect_id,
            "Full",
            EffectType::Dim,
            &[1.0],
        )))
        .unwrap();
    let all_track = track_of(&show, all_dim.id).id;
    // The All Dim track lies below the Dim track at 0 %, so move it to the top to see it.
    let top = show.groups().len() - 1;
    let show = play_whole_program(show, all_track, 402, NewClipContent::Effect(effect_id))
        .edited(ShowEdit::MoveGroup {
            id: all_dim.id,
            index: top,
        })
        .unwrap();
    let as_all = first_byte(&show);
    assert_eq!(as_all, 127);
    // The grid is empty on the stage, so the group plays dark.
    let on_grid = Group {
        holds: GroupHolds::Grid {},
        ..all_dim.clone()
    };
    let emptied = show.edited(ShowEdit::PutGroup(on_grid)).unwrap();
    assert_eq!(first_byte(&emptied), 0);
    let dim = instance_of(&emptied, FIXTURE, common::dim_of(SHARED_TYPE));
    let grid = GroupGrid::new(all_dim.id, 1, 1, [Some(dim)]).unwrap();
    let gridded = assigned_on_first_stage(emptied, GroupAssignment::Grid(grid)).unwrap();
    assert_eq!(first_byte(&gridded), as_all);
    // Back in the zone All the group plays every dimmer again.
    let back = gridded.edited(ShowEdit::PutGroup(all_dim.clone())).unwrap();
    assert_eq!(first_byte(&back), as_all);
    assert!(back.stages()[0].group_grid(all_dim.id).is_none());
    let without = back
        .edited(ShowEdit::RemoveGroup { id: all_dim.id })
        .unwrap();
    assert_eq!(first_byte(&without), 0);
}
