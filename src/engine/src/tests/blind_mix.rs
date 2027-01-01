//! The blind mix shows what the blind groups alone would send, without sending it.

use super::common;
use super::common::Frame;
use super::common::{COLOR, DIM, GENERIC, STAGE, blank_show};
use super::track_light::{
    CAPABILITY, EFFECT, FIXTURE_TYPE, VIRTUAL_DIMMER, dimmer_type, rgb_type, show,
};
use crate::model::ShowEdit;

use crate::dmx::{ColorSpace, MixerColor};
use crate::model::{
    CapabilityBody, EffectType, FixtureType, GroupContent, GroupMix, MotionMapping, NewClipContent,
    Show,
};
use crate::runtime::CompiledShow;
use crate::value::Percent;
use common::{
    TypeBuilder, color_of, dim_of, fixture_at, play_whole_program, steady_effect, track_of,
    with_group,
};
use serde_json::{Value, json};
use uuid::Uuid;

/// One frame at beat 0.
fn frame_with_blind(show: &Show, blind: &[Uuid], focus: Uuid) -> CompiledShow {
    let frame = Frame {
        focus: Some(focus),
        blind,
        ..Frame::default()
    };
    frame.of(show)
}

#[test]
fn the_blind_mix_plays_only_the_blind_groups_through_the_master_and_leaves_the_output() {
    // The track of `full` lies below the track of `low`, which covers it in the output.
    let full = steady_effect(EFFECT, "Full", EffectType::Dim, &[1.0]);
    let low = steady_effect(Uuid::from_u128(15), "Low", EffectType::Dim, &[0.25]);
    let show = show(dimmer_type(), vec![full, low]);
    let (full_group, low_group) = (Uuid::from_u128(30), Uuid::from_u128(31));
    let half = Percent::HALF;
    // (case, show, blind groups, Blackout, byte of the blind mix)
    let cases: [(&str, Show, &[Uuid], bool, u8); 8] = [
        ("one group", show.clone(), &[full_group], false, 255),
        ("the other group", show.clone(), &[low_group], false, 64),
        (
            "both groups",
            show.clone(),
            &[full_group, low_group],
            false,
            64,
        ),
        (
            "muted",
            show.clone().set_mute(full_group, true).unwrap(),
            &[full_group],
            false,
            255,
        ),
        (
            "another group soloed",
            show.clone().set_solo(low_group, true).unwrap(),
            &[full_group],
            false,
            255,
        ),
        (
            "its blend at half",
            show.clone().set_blend(full_group, half).unwrap(),
            &[full_group],
            false,
            128,
        ),
        (
            "the Master Dim at half",
            show.clone().set_master_dim(half),
            &[full_group],
            false,
            128,
        ),
        ("Blackout", show, &[full_group], true, 255),
    ];
    for (case, show, blind, blackout, blind_byte) in cases {
        let frame = |blind| {
            let frame = Frame {
                focus: Some(CAPABILITY),
                blackout,
                blind,
                ..Frame::default()
            };
            frame.of(&show)
        };
        let compiled = frame(blind);
        let byte = |dmx| common::first_universe(dmx).bytes()[0];
        assert_eq!(byte(&compiled.mixes.blind.dmx), blind_byte, "{case}");
        let without_blind = frame(&[]);
        assert_eq!(
            byte(&compiled.mixes.output.dmx),
            byte(&without_blind.mixes.output.dmx),
            "{case}"
        );
        assert_eq!(
            serde_json::to_value(compiled.mixes.output.fx_chain.view()).unwrap(),
            serde_json::to_value(without_blind.mixes.output.fx_chain.view()).unwrap(),
            "{case}"
        );
    }
}

#[test]
fn the_fx_chain_of_the_blind_mix_explains_the_blind_groups_through_the_master() {
    let full = steady_effect(EFFECT, "Full", EffectType::Dim, &[1.0]);
    let low = steady_effect(Uuid::from_u128(15), "Low", EffectType::Dim, &[0.25]);
    let show = show(dimmer_type(), vec![full, low]).set_master_dim(Percent::HALF);
    let (full_group, low_group) = (Uuid::from_u128(30), Uuid::from_u128(31));
    let frame = Frame {
        focus: Some(CAPABILITY),
        blackout: true,
        blind: &[full_group],
        ..Frame::default()
    };
    let compiled = frame.of(&show);
    let chain = serde_json::to_value(compiled.mixes.blind.fx_chain.view()).unwrap();
    let entry = |group_id| {
        let track = json!(track_of(&show, group_id).id);
        let tracks = chain["tracks"].as_array().unwrap();
        tracks
            .iter()
            .find(|entry| entry["trackId"] == track)
            .unwrap()
            .clone()
    };
    let full_light = json!({"kind": "dim", "dim": 1.0});
    assert_eq!(entry(full_group)["skipReason"], Value::Null);
    assert_eq!(entry(full_group)["mix"], full_light);
    assert_eq!(entry(low_group)["skipReason"], "notBlind");
    // The Master Dim at half gives the byte 128.
    let half_light = json!({"kind": "dim", "dim": 128.0_f32 / 255.0});
    assert_eq!(chain["afterMaster"], half_light);
    assert_eq!(chain["output"]["mix"], half_light);
    assert_eq!(chain["output"]["blackout"], false);
    assert_eq!(chain["output"]["channels"][0]["byte"], 128);
}

/// Color group `30` plays red, Dim group `31` plays `level` on the Dim of the light.
fn red_and_dim(fixture_type: FixtureType, level: f32) -> Show {
    let red = steady_effect(EFFECT, "Red", EffectType::Color, &[0.0, 1.0]);
    let dim = steady_effect(Uuid::from_u128(15), "Level", EffectType::Dim, &[level]);
    show(fixture_type, vec![red, dim])
}

/// A blind Color group shows its colors without a Dim group, but a blind Dim group gives the Dim
/// its real value.
#[test]
fn the_blind_mix_lights_a_dim_that_no_blind_group_holds_and_leaves_the_output() {
    let (color, dim) = (Uuid::from_u128(30), Uuid::from_u128(31));
    let virtual_dimmer = || rgb_type(&[MixerColor::Red, MixerColor::Green, MixerColor::Blue]);
    let dimmer_channel = || {
        TypeBuilder::new(FIXTURE_TYPE, "Test")
            .dimmer(None, 1)
            .rgb(None)
            .build()
    };
    // (case, show, blind groups, the first bytes of the blind mix)
    let cases: [(&str, Show, &[Uuid], [u8; 4]); 10] = [
        (
            "color alone, virtual dimmer",
            red_and_dim(virtual_dimmer(), 0.25),
            &[color],
            [255, 0, 0, 0],
        ),
        (
            "color and dim, virtual dimmer",
            red_and_dim(virtual_dimmer(), 0.25),
            &[color, dim],
            [64, 0, 0, 0],
        ),
        (
            "color and a dark dim",
            red_and_dim(virtual_dimmer(), 0.0),
            &[color, dim],
            [0, 0, 0, 0],
        ),
        (
            "color and a dim at blend 0",
            red_and_dim(virtual_dimmer(), 1.0)
                .set_blend(dim, Percent::ZERO)
                .unwrap(),
            &[color, dim],
            [0, 0, 0, 0],
        ),
        (
            "dim alone lights white",
            red_and_dim(virtual_dimmer(), 0.25),
            &[dim],
            [64, 64, 64, 0],
        ),
        (
            "color alone, the Master Dim at half",
            red_and_dim(virtual_dimmer(), 0.25).set_master_dim(Percent::HALF),
            &[color],
            [128, 0, 0, 0],
        ),
        (
            "color alone, the Master Dim at 0",
            red_and_dim(virtual_dimmer(), 0.25).set_master_dim(Percent::ZERO),
            &[color],
            [0, 0, 0, 0],
        ),
        (
            "color alone, dimmer channel",
            red_and_dim(dimmer_channel(), 0.25),
            &[color],
            [255, 255, 0, 0],
        ),
        (
            "color and a dark dim, dimmer channel",
            red_and_dim(dimmer_channel(), 0.0),
            &[color, dim],
            [0, 255, 0, 0],
        ),
        (
            "color alone, the dim muted in the output",
            red_and_dim(dimmer_channel(), 0.25)
                .set_mute(dim, true)
                .unwrap(),
            &[color],
            [255, 255, 0, 0],
        ),
    ];
    for (case, show, blind, blind_bytes) in cases {
        let compiled = frame_with_blind(&show, blind, CAPABILITY);
        let bytes = |dmx| common::first_universe(dmx).bytes()[..4].to_vec();
        assert_eq!(bytes(&compiled.mixes.blind.dmx), blind_bytes, "{case}");
        let without_blind = frame_with_blind(&show, &[], CAPABILITY);
        assert_eq!(
            bytes(&compiled.mixes.output.dmx),
            bytes(&without_blind.mixes.output.dmx),
            "{case}"
        );
    }
}

#[test]
fn the_fx_chain_of_the_blind_mix_marks_a_dim_it_sets_full() {
    let show = red_and_dim(
        rgb_type(&[MixerColor::Red, MixerColor::Green, MixerColor::Blue]),
        0.25,
    );
    let (color, dim) = (Uuid::from_u128(30), Uuid::from_u128(31));
    // (blind groups, base of the virtual dimmer, whether the blind mix set it full)
    let cases: [(&[Uuid], f32, bool); 2] = [(&[color], 1.0, true), (&[color, dim], 0.0, false)];
    for (blind, base, full) in cases {
        let compiled = frame_with_blind(&show, blind, VIRTUAL_DIMMER);
        let chain = serde_json::to_value(compiled.mixes.blind.fx_chain.view()).unwrap();
        assert_eq!(
            chain["base"],
            json!({"kind": "dim", "dim": base}),
            "{blind:?}"
        );
        assert_eq!(chain["baseBlindFull"], full, "{blind:?}");
        let output = serde_json::to_value(compiled.mixes.output.fx_chain.view()).unwrap();
        assert_eq!(output["baseBlindFull"], false, "{blind:?}");
    }
}

/// One Dim lights all eight pixels, so with pixels 1 to 4 in a blind group the others shine white.
#[test]
fn a_blind_group_on_half_a_bar_lights_the_whole_bar_through_its_one_dim() {
    let pixels: Vec<Uuid> = (0..8).map(|n| Uuid::from_u128(700 + n)).collect();
    let mut builder = TypeBuilder::new(FIXTURE_TYPE, "Bar").dimmer(None, 1);
    for pixel in &pixels {
        builder = builder.part(*pixel);
    }
    for pixel in &pixels {
        let mut ranges = std::collections::BTreeMap::new();
        for mixer_color in [MixerColor::Red, MixerColor::Green, MixerColor::Blue] {
            let ch = builder.next_ch(1);
            builder = builder.free_channel(1, 0);
            ranges.insert(mixer_color, common::whole(ch));
        }
        let body = CapabilityBody::ColorMixer {
            color_space: ColorSpace::Rgb,
            ranges,
        };
        builder = builder.capability(Some(*pixel), color_of(*pixel), body);
    }
    let fixture_id = Uuid::from_u128(21);
    let show = blank_show()
        .with_type(STAGE, builder.build())
        .with_fixture(STAGE, fixture_at(fixture_id, Some(FIXTURE_TYPE), 1, 1, &[]));
    let held = pixels[..4]
        .iter()
        .map(|pixel| Some(common::instance_of(&show, fixture_id, color_of(*pixel))))
        .collect();
    let group_id = Uuid::from_u128(30);
    let content = COLOR;
    let red = steady_effect(EFFECT, "Red", EffectType::Color, &[0.0, 1.0]);
    let show = with_group(
        show.edited(ShowEdit::PutEffect(red)).unwrap(),
        group_id,
        content,
        held,
    );
    let track_id = track_of(&show, group_id).id;
    let show = play_whole_program(show, track_id, 50, NewClipContent::Effect(EFFECT));
    let compiled = frame_with_blind(&show, &[group_id], CAPABILITY);
    let bytes = common::first_universe(&compiled.mixes.blind.dmx).bytes()[..25].to_vec();
    let mut expected = vec![255];
    expected.extend([255, 0, 0].repeat(4));
    expected.extend([255, 255, 255].repeat(4));
    assert_eq!(bytes, expected);
}

#[test]
fn a_blind_motion_or_generic_group_lights_the_dim_of_its_light() {
    let head = Uuid::from_u128(800);
    let gobo = Uuid::from_u128(810);
    let fixture_type = TypeBuilder::new(FIXTURE_TYPE, "Head")
        .part(head)
        .dimmer(None, 1)
        .motion(Some(head), 1, (-270.0, 270.0), (-135.0, 135.0))
        .channel(Some(head), gobo, "Gobo", 1, 0)
        .build();
    let fixture_id = Uuid::from_u128(21);
    let base = blank_show()
        .with_type(STAGE, fixture_type)
        .with_fixture(STAGE, fixture_at(fixture_id, Some(FIXTURE_TYPE), 1, 1, &[]));
    let cells = |capability_id| vec![Some(common::instance_of(&base, fixture_id, capability_id))];
    let (motion, generic, dim) = (
        Uuid::from_u128(30),
        Uuid::from_u128(31),
        Uuid::from_u128(32),
    );
    let show = with_group(
        base.clone(),
        motion,
        GroupContent::Motion {
            motion_mapping: MotionMapping::RealDegrees,
            mix: GroupMix::NEUTRAL,
        },
        cells(common::motion_of(head)),
    );
    let show = with_group(show, generic, GENERIC, cells(gobo));
    let show = with_group(show, dim, DIM, cells(dim_of(FIXTURE_TYPE)));
    // (blind groups, byte of the Dim in the blind mix)
    let cases: [(&[Uuid], u8); 4] = [
        (&[motion], 255),
        (&[generic], 255),
        (&[motion, dim], 0),
        (&[generic, dim], 0),
    ];
    for (blind, dim_byte) in cases {
        let compiled = frame_with_blind(&show, blind, CAPABILITY);
        let blind_dmx = common::first_universe(&compiled.mixes.blind.dmx);
        assert_eq!(blind_dmx.bytes()[0], dim_byte, "{blind:?}");
        assert_eq!(
            common::first_universe(&compiled.mixes.output.dmx).bytes()[0],
            0,
            "{blind:?}"
        );
    }
}
