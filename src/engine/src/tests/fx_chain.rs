//! The FX Chain names what each track did to a capability and ends in the bytes that go out.

use super::common;
use super::common::Frame;
use super::common::{COLOR, DIM, GENERIC, STAGE, blank_show};
use super::track_light::{
    CAPABILITY, FIXTURE_TYPE, VIRTUAL_DIMMER, dim_track, dimmer_show_with_a_clip_of_16_beats,
    entry_of_the_dim_track, fx_chain_at, layered,
};
use crate::model::ShowEdit;

use crate::dmx::{ColorSpace, DmxAddress, MixerColor, PatchAddress, UniverseNumber};
use crate::model::{
    BlendMode, CapabilityBody, ChannelRange, EffectType, GroupContent, NewClipContent, Show,
};
use crate::runtime::{FxChainHold, HeldBytes};
use crate::value::Percent;
use common::{
    TypeBuilder, color_of, dim_of, dmx_at, fixture_at, play_whole_program, put_track,
    steady_effect, track_of, with_group,
};
use serde_json::{Value, json};
use uuid::Uuid;

#[test]
fn the_fx_chain_is_recorded_only_for_a_focused_capability() {
    let show = dimmer_show_with_a_clip_of_16_beats(0.0);
    assert_eq!(Frame::default().fx_chain(&show), Value::Null);
}

#[test]
fn the_fx_chain_starts_from_the_base_layer_and_names_the_clip_and_mix_of_each_track() {
    let show = dimmer_show_with_a_clip_of_16_beats(0.0);
    let darkening = layered(show.clone(), &[(1.0, BlendMode::Darken)]).unwrap();
    let half_fader = show
        .clone()
        .set_blend(Uuid::from_u128(30), Percent::HALF)
        .unwrap();
    // (show, what the effect gives, what is left after the track, case)
    for (show, played, mix, case) in [
        (&show, 1.0, 1.0, "a full level over the dark"),
        (&darkening, 1.0, 0.0, "darkening the dark leaves it dark"),
        (&half_fader, 1.0, 0.5, "the fader lets half through"),
    ] {
        let fx_chain = fx_chain_at(show, 0.0);
        assert_eq!(fx_chain["instanceId"], json!(CAPABILITY), "{case}");
        assert_eq!(
            fx_chain["base"],
            json!({"kind": "dim", "dim": 0.0}),
            "{case}"
        );
        let entry = entry_of_the_dim_track(show, &fx_chain);
        assert_eq!(entry["skipReason"], Value::Null, "{case}");
        assert_eq!(
            entry["clip"],
            json!({"id": Uuid::from_u128(50), "source": "arrangement"}),
            "{case}"
        );
        assert_eq!(
            entry["played"],
            json!({"kind": "dim", "dim": played}),
            "{case}"
        );
        let after = entry["mix"]["dim"].as_f64().unwrap();
        assert!((after - mix).abs() < 0.01, "{case}: {after}");
    }
}

#[test]
fn the_fx_chain_names_why_a_track_adds_nothing() {
    let show = dimmer_show_with_a_clip_of_16_beats(0.0);
    let group_id = Uuid::from_u128(30);
    // The clip starts at beat 4, so the program begins with a gap.
    let late = put_track(show.clone(), dim_track(&show), |track| {
        track.arrangement_clips[0].start = 4.0;
    });
    let muted = show.clone().set_mute(group_id, true).unwrap();
    let all_group = show
        .groups()
        .iter()
        .find(|group| group.id != group_id)
        .unwrap()
        .id;
    let other_soloed = show.clone().set_solo(all_group, true).unwrap();
    let silent = show.clone().set_blend(group_id, Percent::ZERO).unwrap();
    // A second program with a longer clip: the first program still ends with its own last clip.
    let mut longer = show.programs()[0].clone();
    longer.id = Uuid::new_v4();
    for track in longer.tracks.iter_mut() {
        track.id = Uuid::new_v4();
        for clip in track.clips_mut() {
            clip.id = Uuid::new_v4();
            clip.length = 64.0;
        }
    }
    let before_a_longer_program = show.clone().edited(ShowEdit::PutProgram(longer)).unwrap();
    // (show, beat, whether the transport runs, the reason)
    for (show, beat, playing, reason) in [
        (&late, 2.0, true, "noClip"),
        (&late, 2.0, false, "stopped"),
        (&show, 20.0, true, "stopped"),
        (&before_a_longer_program, 20.0, true, "stopped"),
        (&muted, 8.0, true, "muted"),
        (&other_soloed, 8.0, true, "notSoloed"),
        (&silent, 8.0, true, "blendZero"),
    ] {
        let frame = Frame {
            beat,
            stopped: !playing,
            focus: Some(CAPABILITY),
            ..Frame::default()
        };
        let entry = entry_of_the_dim_track(show, &frame.fx_chain(show));
        assert_eq!(
            entry["skipReason"], reason,
            "beat {beat}, playing {playing}"
        );
    }
}

#[test]
fn the_fx_chain_ends_in_the_bytes_that_go_out() {
    let show = dimmer_show_with_a_clip_of_16_beats(0.0);
    let address = PatchAddress {
        universe: UniverseNumber::FIRST,
        address: DmxAddress::FIRST,
    };
    let (check, aiming) = (FxChainHold::Check, FxChainHold::Aiming);
    let (by_check, by_aiming, by_none) = (json!("check"), json!("aiming"), Value::Null);
    let half_master = show.clone().set_master_dim(Percent::HALF);
    // The topmost hold counts, here over an aimed head and a highlight.
    let checked = &[(check, 255), (aiming, 60), (check, 70)][..];
    // (show, Blackout, holds from the bottom up, after the master, byte out, who holds it, case)
    for (show, blackout, holds, after_master, byte, held_by, case) in [
        (&show, false, &[][..], 1.0, 255, &by_none, "nothing after"),
        (&half_master, false, &[], 0.5, 128, &by_none, "Master Dim"),
        (&show, true, &[], 1.0, 0, &by_none, "Blackout"),
        (
            &show,
            false,
            &[(check, 50)],
            1.0,
            50,
            &by_check,
            "a channel",
        ),
        (&show, false, &[(aiming, 60)], 1.0, 60, &by_aiming, "a head"),
        (&show, false, checked, 1.0, 70, &by_check, "a capability"),
    ] {
        let mut held = HeldBytes::default();
        for (holder, byte) in holds {
            held.lay(*holder, [(address, *byte)]);
        }
        let frame = Frame {
            focus: Some(CAPABILITY),
            blackout,
            held,
            ..Frame::default()
        };
        let fx_chain = frame.fx_chain(show);
        let after = fx_chain["afterMaster"]["dim"].as_f64().unwrap();
        assert!((after - after_master).abs() < 0.01, "{case}: {after}");
        let output = &fx_chain["output"];
        assert_eq!(output["channels"][0]["byte"], byte, "{case}");
        let out = output["mix"]["dim"].as_f64().unwrap();
        assert!(
            (out - f64::from(byte) / 255.0).abs() < 0.001,
            "{case}: {out}"
        );
        assert_eq!(output["blackout"], blackout, "{case}");
        assert_eq!(&output["held"], held_by, "{case}");
        assert!(
            output["setBy"].is_null() && output["dim"].is_null(),
            "{case}"
        );
    }
}

#[test]
fn the_fx_chain_names_the_mask_when_it_lets_nothing_of_a_full_track_through() {
    let show = dimmer_show_with_a_clip_of_16_beats(0.0);
    // The fixture stands on the left face of the box, where the mask starts at nothing.
    let show =
        common::masked_to_nothing_at_the_center(show, Uuid::from_u128(30), Uuid::from_u128(31));
    let entry = entry_of_the_dim_track(&show, &fx_chain_at(&show, 0.0));
    assert_eq!(entry["skipReason"], "maskZero");
    assert_eq!(entry["mask"], 0.0);
}

/// A channel that is red up to DMX 199 and a macro from 200 on. In track order: a Generic group
/// plays the macro at half, a Color group red, a Dim group full.
fn red_written_by_three_tracks() -> (Show, [Uuid; 3]) {
    let (color, channel) = (color_of(FIXTURE_TYPE), common::ch(1, 1));
    let mixer = CapabilityBody::ColorMixer {
        color_space: ColorSpace::Rgb,
        ranges: [(MixerColor::Red, ChannelRange::new(channel, 0, 199))].into(),
    };
    let virtual_dimmer = CapabilityBody::VirtualDimmer {};
    let red_type = TypeBuilder::new(FIXTURE_TYPE, "Test")
        .free_channel(1, 0)
        .capability(None, color, mixer)
        .capability(None, dim_of(FIXTURE_TYPE), virtual_dimmer)
        .capability(
            None,
            MACRO_TYPE,
            common::custom("Macro", ChannelRange::new(channel, 200, 255)),
        )
        .build();
    let instances = [
        (CAPABILITY, color_of(FIXTURE_TYPE)),
        (VIRTUAL_DIMMER, dim_of(FIXTURE_TYPE)),
        (MACRO, MACRO_TYPE),
    ];
    let mut show = blank_show().with_type(STAGE, red_type).with_fixture(
        STAGE,
        fixture_at(Uuid::from_u128(21), Some(FIXTURE_TYPE), 1, 1, &instances),
    );
    let layers = [
        (EffectType::Generic, GENERIC, MACRO, vec![0.5]),
        (EffectType::Color, COLOR, CAPABILITY, vec![0.0, 1.0]),
        (EffectType::Dim, DIM, VIRTUAL_DIMMER, vec![1.0]),
    ];
    let mut tracks = [Uuid::nil(); 3];
    for (index, (effect_type, content, member, values)) in (0..).zip(layers) {
        let group_id = Uuid::from_u128(30 + index);
        let effect_id = Uuid::from_u128(40 + index);
        let effect = steady_effect(effect_id, "Steady", effect_type, &values);
        show = with_group(
            show.edited(ShowEdit::PutEffect(effect)).unwrap(),
            group_id,
            content,
            vec![Some(member)],
        );
        let track_id = track_of(&show, group_id).id;
        show = play_whole_program(
            show,
            track_id,
            50 + index,
            NewClipContent::Effect(effect_id),
        );
        tracks[usize::try_from(index).unwrap()] = track_id;
    }
    (show, tracks)
}

const MACRO: Uuid = Uuid::from_u128(16);
const MACRO_TYPE: Uuid = Uuid::from_u128(17);

fn chain_entries(fx_chain: &Value) -> Vec<(Value, Value)> {
    fx_chain["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| (entry["trackId"].clone(), entry["mix"]["kind"].clone()))
        .collect()
}

/// On a Generic capability the chain explains the byte of its channel: every track that can write
/// it, the Color with its virtual dimmer first, and who has it in the end.
#[test]
fn the_fx_chain_of_a_generic_capability_names_every_track_that_writes_its_channel() {
    let (show, [generic, color, dim]) = red_written_by_three_tracks();
    // The groups of the zone All hold the Color and the Dim too.
    let all_color = common::all_track(&show, EffectType::Color).id;
    let all_dim = common::all_track(&show, EffectType::Dim).id;
    let chain_of = |show: &Show, focus| {
        let frame = Frame {
            focus: Some(focus),
            ..Frame::default()
        };
        frame.fx_chain(show)
    };
    let fx_chain = chain_of(&show, MACRO);
    assert_eq!(fx_chain["instanceId"], json!(MACRO));
    // Below every track the Color sends white, but its virtual dimmer is dark.
    assert_eq!(fx_chain["base"], json!({"kind": "channel", "value": 0.0}));
    assert_eq!(
        chain_entries(&fx_chain),
        [
            (json!(all_color), json!("color")),
            (json!(color), json!("color")),
            (json!(all_dim), json!("dim")),
            (json!(dim), json!("dim")),
            (json!(generic), json!("channel")),
        ]
    );
    // The Color writes into the channel, so the master card shows it.
    assert_eq!(fx_chain["afterMaster"]["kind"], "color");
    // The Color lies above the Generic track, so it has the channel.
    let output = &fx_chain["output"];
    assert_eq!(output["channels"][0]["byte"], 199);
    assert_eq!(output["byteInstanceId"], json!(CAPABILITY));
    assert_eq!(output["setBy"], json!(CAPABILITY));
    assert_eq!(output["dim"]["instanceId"], json!(VIRTUAL_DIMMER));

    // With both muted, the Generic capability has the channel.
    let muted = show
        .clone()
        .set_mute(Uuid::from_u128(31), true)
        .and_then(|show| show.set_mute(Uuid::from_u128(32), true))
        .unwrap();
    let fx_chain = chain_of(&muted, MACRO);
    let output = &fx_chain["output"];
    assert_eq!(output["channels"][0]["byte"], 228);
    assert_eq!(output["byteInstanceId"], json!(MACRO));
    assert_eq!(output["setBy"], Value::Null);
    assert_eq!(fx_chain["tracks"][1]["skipReason"], "muted");

    let fx_chain = chain_of(&show, CAPABILITY);
    assert_eq!(
        chain_entries(&fx_chain),
        [
            (json!(all_color), json!("color")),
            (json!(color), json!("color"))
        ]
    );
}

/// On another capability of the same address the chain shows the same tracks and names the
/// capability the scene wrote.
#[test]
fn a_scene_writes_a_capability_and_the_fx_chain_names_the_one_its_value_lies_in() {
    let (open_type, gobo_type, channel) =
        (Uuid::from_u128(17), Uuid::from_u128(18), common::ch(1, 1));
    let wheel_type = TypeBuilder::new(FIXTURE_TYPE, "Test")
        .free_channel(1, 0)
        .capability(
            None,
            open_type,
            common::custom("Open", ChannelRange::new(channel, 0, 15)),
        )
        .capability(
            None,
            gobo_type,
            common::custom("Gobo", ChannelRange::new(channel, 16, 255)),
        )
        .build();
    let fixture_id = Uuid::from_u128(21);
    let show = blank_show()
        .with_type(STAGE, wheel_type)
        .with_fixture(STAGE, fixture_at(fixture_id, Some(FIXTURE_TYPE), 1, 1, &[]));
    let open = common::instance_of(&show, fixture_id, open_type);
    let gobo = common::instance_of(&show, fixture_id, gobo_type);
    // A Generic track on the open position, and above it a Scene that turns to the gobo.
    let (generic_group, scene_group, scene_id) = (
        Uuid::from_u128(30),
        Uuid::from_u128(31),
        Uuid::from_u128(32),
    );
    let effect_id = Uuid::from_u128(40);
    let show = with_group(
        show.edited(ShowEdit::PutEffect(steady_effect(
            effect_id,
            "Steady",
            EffectType::Generic,
            &[1.0],
        )))
        .unwrap(),
        generic_group,
        GENERIC,
        vec![Some(open)],
    );
    let generic = track_of(&show, generic_group).id;
    let show = play_whole_program(show, generic, 50, NewClipContent::Effect(effect_id));
    let scenes = GroupContent::Scene {
        scenes: vec![crate::model::Scene {
            id: scene_id,
            name: "Gobo".into(),
        }],
    };
    let show = with_group(show, scene_group, scenes, vec![Some(gobo)]);
    let mut grid = show.stages()[0].group_grid(scene_group).unwrap().clone();
    let by_scene = [(scene_id, crate::value::DmxValue::new(20))]
        .into_iter()
        .collect();
    grid.scene_assignments.insert(gobo, by_scene);
    let show =
        common::assigned_on_first_stage(show, crate::model::GroupAssignment::Grid(grid)).unwrap();
    let scene = track_of(&show, scene_group).id;
    let show = play_whole_program(show, scene, 51, NewClipContent::Scene {});
    assert_eq!(dmx_at(&show, 0.0).bytes()[0], 20);

    // (focus, the last writer in `output`, case)
    for (focus, set_by, case) in [
        (gobo, Value::Null, "the capability the scene wrote"),
        (open, json!(gobo), "another capability of that address"),
    ] {
        let frame = Frame {
            focus: Some(focus),
            ..Frame::default()
        };
        let fx_chain = frame.fx_chain(&show);
        assert_eq!(fx_chain["instanceId"], json!(focus), "{case}");
        assert_eq!(
            chain_entries(&fx_chain),
            [
                (json!(generic), json!("channel")),
                (json!(scene), json!("channel")),
            ],
            "{case}"
        );
        assert_eq!(fx_chain["afterMaster"], json!({"kind": "empty"}), "{case}");
        let output = &fx_chain["output"];
        assert_eq!(output["channels"][0]["byte"], 20, "{case}");
        assert_eq!(output["byteInstanceId"], json!(gobo), "{case}");
        assert_eq!(output["setBy"], set_by, "{case}");
    }
}
