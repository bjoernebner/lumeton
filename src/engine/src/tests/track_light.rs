//! How the clips of a track become light: blends, blend modes, fades, Mute and Solo, and perform
//! clips.

use super::common;
use super::common::Frame;
use super::common::{COLOR, DIM, GENERIC, STAGE, blank_show};
use crate::model::ShowEdit;

use crate::dmx::MixerColor;
use crate::model::{
    Automation, BlendMode, Clip, ClipContent, Effect, EffectType, Fixture, FixtureType, Group,
    GroupContent, GroupMix, GroupType, MotionMapping, NewClipContent, ParameterSetting,
    PerformClip, PlayMode, Show, ShowError,
};
use crate::runtime::{LaunchOrStop, PerformNow, PerformState};
use crate::value::{AutomationKey, Percent, Segment};
use common::{
    TypeBuilder, color_of, dim_of, dmx_at, fixture_at, play_whole_program, put_track,
    steady_effect, track_of, with_group,
};
use imbl::Vector;
use serde_json::{Value, json};
use uuid::Uuid;

pub(super) const FIXTURE_TYPE: Uuid = Uuid::from_u128(8);
pub(super) const CAPABILITY: Uuid = Uuid::from_u128(10);
pub(super) const EFFECT: Uuid = Uuid::from_u128(12);
pub(super) const VIRTUAL_DIMMER: Uuid = Uuid::from_u128(14);

/// One dimmer channel.
pub(super) fn dimmer_type() -> FixtureType {
    TypeBuilder::new(FIXTURE_TYPE, "Test")
        .dimmer(None, 1)
        .build()
}

/// With its virtual dimmer.
pub(super) fn rgb_type(mixer_colors: &[MixerColor]) -> FixtureType {
    TypeBuilder::new(FIXTURE_TYPE, "Test")
        .mixer(None, mixer_colors)
        .build()
}

/// With the Dim, or with the Color and its virtual dimmer.
pub(super) fn fixture_of(fixture_type: &FixtureType) -> Fixture {
    let color = (CAPABILITY, color_of(FIXTURE_TYPE));
    let dim = |id| (id, dim_of(FIXTURE_TYPE));
    let instances = match fixture_type.capability(color.1) {
        Some(_) => vec![color, dim(VIRTUAL_DIMMER)],
        None => vec![dim(CAPABILITY)],
    };
    fixture_at(Uuid::from_u128(21), Some(FIXTURE_TYPE), 1, 1, &instances)
}

/// One group per effect, whose track plays it for the whole program. The clip of effect `n` has the
/// id `50 + n`.
pub(super) fn show(fixture_type: FixtureType, effects: Vec<Effect>) -> Show {
    let fixture = fixture_of(&fixture_type);
    let has_virtual_dimmer = fixture.capability_instances.len() > 1;
    let mut show = blank_show()
        .with_type(STAGE, fixture_type)
        .with_fixture(STAGE, fixture);
    for (index, effect) in (0..).zip(effects) {
        let (content, capability) = match effect.effect_type() {
            EffectType::Dim if has_virtual_dimmer => (DIM, VIRTUAL_DIMMER),
            EffectType::Dim => (DIM, CAPABILITY),
            EffectType::Color => (COLOR, CAPABILITY),
            EffectType::Motion => (
                GroupContent::Motion {
                    motion_mapping: MotionMapping::RealDegrees,
                    mix: GroupMix::NEUTRAL,
                },
                CAPABILITY,
            ),
            EffectType::Generic => (GENERIC, CAPABILITY),
        };
        let group_id = Uuid::from_u128(30 + index);
        let effect_id = effect.id;
        show = with_group(
            show.edited(ShowEdit::PutEffect(effect)).unwrap(),
            group_id,
            content,
            vec![Some(capability)],
        );
        let track_id = track_of(&show, group_id).id;
        show = play_whole_program(
            show,
            track_id,
            50 + index,
            NewClipContent::Effect(effect_id),
        );
    }
    show
}

fn first_bytes(show: &Show) -> Vec<u8> {
    dmx_at(show, 0.0).bytes()[..3].to_vec()
}

#[test]
fn the_master_dim_scales_a_dimmer_on_its_channel_and_a_virtual_one() {
    let effect = steady_effect(EFFECT, "Look", EffectType::Dim, &[1.0]);
    let half = show(dimmer_type(), vec![effect]).set_master_dim(Percent::HALF);
    assert_eq!(first_bytes(&half)[0], 128);

    let color = steady_effect(EFFECT, "Red", EffectType::Color, &[0.0, 1.0]);
    let dim = steady_effect(Uuid::from_u128(15), "Full", EffectType::Dim, &[1.0]);
    let half = show(
        rgb_type(&[MixerColor::Red, MixerColor::Green, MixerColor::Blue]),
        vec![color, dim],
    )
    .set_master_dim(Percent::HALF);
    assert_eq!(first_bytes(&half), [128, 0, 0]);
}

/// The FX Chain shows the mixed color, and `output` the dark bytes and the Dim behind them.
#[test]
fn color_without_dimmer_output_stays_dark() {
    let effect = steady_effect(EFFECT, "Solid Color", EffectType::Color, &[0.0, 1.0]);
    let show = show(rgb_type(&[MixerColor::Red]), vec![effect]);
    assert_eq!(first_bytes(&show)[0], 0);
    let fx_chain = fx_chain_at(&show, 0.0);
    let red = json!({"kind": "color", "r": 1.0, "g": 0.0, "b": 0.0});
    let color_track = json!(track_of(&show, Uuid::from_u128(30)).id);
    let tracks = fx_chain["tracks"].as_array().unwrap();
    let entry = tracks.iter().find(|entry| entry["trackId"] == color_track);
    assert_eq!(entry.unwrap()["mix"], red);
    assert_eq!(fx_chain["afterMaster"], red);
    let output = &fx_chain["output"];
    assert_eq!(
        output["mix"],
        json!({"kind": "color", "r": 0.0, "g": 0.0, "b": 0.0})
    );
    assert_eq!(
        output["channels"],
        json!([{"address": 1, "role": {"kind": "mixerColor", "mixerColor": "red"}, "byte": 0}])
    );
    assert_eq!(
        output["dim"],
        json!({"instanceId": VIRTUAL_DIMMER, "level": 0.0})
    );
}

/// Sets blend and blend mode of the clip of each track. The tracks of the zone `All` come first and
/// play nothing.
pub(super) fn layered(show: Show, layers: &[(f32, BlendMode)]) -> Result<Show, ShowError> {
    let mut program = show.programs()[0].clone();
    let playing = program
        .tracks
        .iter_mut()
        .filter(|track| !track.arrangement_clips.is_empty());
    for (track, (blend, blend_mode)) in playing.zip(layers) {
        let clip = &mut track.arrangement_clips[0].clip;
        *blend_of(clip) = ParameterSetting::Value(Percent::from_fraction(*blend));
        clip.blend_mode = *blend_mode;
    }
    show.edited(ShowEdit::PutProgram(program))
}

fn blend_of(clip: &mut Clip) -> &mut ParameterSetting<Percent> {
    match &mut clip.content {
        ClipContent::Effect(played) => &mut played.blend,
        ClipContent::Scene(_) => panic!("a scene has no blend"),
    }
}

/// One Dim track per layer (level, blend, mode), the first at the bottom.
fn dimmer_byte(layers: &[(f32, f32, BlendMode)]) -> u8 {
    let effects = (0..)
        .zip(layers)
        .map(|(index, (level, _, _))| {
            steady_effect(
                Uuid::from_u128(60 + index),
                "Level",
                EffectType::Dim,
                &[*level],
            )
        })
        .collect();
    let show = show(dimmer_type(), effects);
    let modes: Vec<_> = layers
        .iter()
        .map(|(_, blend, mode)| (*blend, *mode))
        .collect();
    first_bytes(&layered(show, &modes).unwrap())[0]
}

#[test]
fn a_dim_clip_mixes_over_the_track_below_by_its_blend_mode() {
    use BlendMode::{Darken, Lighten, Override, Screen};
    assert_eq!(
        dimmer_byte(&[(0.8, 1.0, Override), (0.4, 1.0, Override)]),
        102
    );
    assert_eq!(
        dimmer_byte(&[(0.8, 1.0, Override), (0.4, 1.0, Lighten)]),
        204
    );
    assert_eq!(
        dimmer_byte(&[(0.4, 1.0, Override), (0.8, 1.0, Lighten)]),
        204
    );
    assert_eq!(
        dimmer_byte(&[(0.8, 1.0, Override), (0.4, 1.0, Darken)]),
        102
    );
    assert_eq!(
        dimmer_byte(&[(0.4, 1.0, Override), (0.8, 1.0, Darken)]),
        102
    );
    assert_eq!(
        dimmer_byte(&[(0.5, 1.0, Override), (0.5, 1.0, Screen)]),
        191
    );
}

#[test]
fn the_blend_moves_from_the_mix_below_toward_what_the_mode_makes_of_it() {
    // Halfway from 0.4 toward the brighter 1.0.
    assert_eq!(
        dimmer_byte(&[
            (0.4, 1.0, BlendMode::Override),
            (1.0, 0.5, BlendMode::Lighten)
        ]),
        179
    );
}

#[test]
fn the_lowest_track_mixes_from_dark() {
    assert_eq!(dimmer_byte(&[(0.8, 1.0, BlendMode::Darken)]), 0);
    assert_eq!(dimmer_byte(&[(0.8, 1.0, BlendMode::Lighten)]), 204);
}

/// The lower track plays 0.8, the upper one covers it with 0.4.
#[test]
fn a_muted_group_gives_no_light_and_a_soloed_group_plays_alone() {
    const LOWER: Uuid = Uuid::from_u128(30);
    const UPPER: Uuid = Uuid::from_u128(31);
    let level = |id: u128, level: f32| {
        steady_effect(Uuid::from_u128(id), "Level", EffectType::Dim, &[level])
    };
    let both = show(dimmer_type(), vec![level(60, 0.8), level(61, 0.4)]);
    let byte = |muted: &[Uuid], soloed: &[Uuid]| {
        let mut show = both.clone();
        for mut group in both.groups().iter().cloned() {
            group.muted = muted.contains(&group.id);
            group.soloed = soloed.contains(&group.id);
            show = show.edited(ShowEdit::PutGroup(group)).unwrap();
        }
        first_bytes(&show)[0]
    };
    for (muted, soloed, sent, case) in [
        (&[][..], &[][..], 102, "the upper track covers the lower"),
        (&[UPPER][..], &[][..], 204, "the upper is muted"),
        (&[LOWER][..], &[][..], 102, "the lower is muted"),
        (&[LOWER, UPPER][..], &[][..], 0, "both are muted"),
        (&[][..], &[LOWER][..], 204, "the lower plays alone"),
        (&[][..], &[UPPER][..], 102, "the upper plays alone"),
        (&[][..], &[LOWER, UPPER][..], 102, "both are soloed"),
    ] {
        assert_eq!(byte(muted, soloed), sent, "{case}");
    }
}

/// One Color track per layer at full saturation, lit by a full Dim track on top.
fn rgb_bytes(layers: &[(f32, BlendMode)]) -> Vec<u8> {
    let mut effects: Vec<_> = (0..)
        .zip(layers)
        .map(|(index, (hue, _))| {
            steady_effect(
                Uuid::from_u128(60 + index),
                "Hue",
                EffectType::Color,
                &[*hue, 1.0],
            )
        })
        .collect();
    let full = steady_effect(Uuid::from_u128(15), "Full", EffectType::Dim, &[1.0]);
    effects.push(full);
    let show = show(
        rgb_type(&[MixerColor::Red, MixerColor::Green, MixerColor::Blue]),
        effects,
    );
    let modes: Vec<_> = layers.iter().map(|(_, mode)| (1.0, *mode)).collect();
    first_bytes(&layered(show, &modes).unwrap())
}

#[test]
fn additive_colors_add_up_like_two_beams_on_one_wall() {
    const RED: f32 = 0.0;
    const GREEN: f32 = 1.0 / 3.0;
    const BLUE: f32 = 2.0 / 3.0;
    assert_eq!(
        rgb_bytes(&[(RED, BlendMode::Override), (GREEN, BlendMode::Additive)]),
        [255, 255, 0]
    );
    assert_eq!(
        rgb_bytes(&[(RED, BlendMode::Override), (BLUE, BlendMode::Additive)]),
        [255, 0, 255]
    );
    assert_eq!(
        rgb_bytes(&[(RED, BlendMode::Override), (GREEN, BlendMode::Override)]),
        [0, 255, 0]
    );
    // The mix starts at white, and light added to white stays white.
    assert_eq!(rgb_bytes(&[(RED, BlendMode::Additive)]), [255, 255, 255]);
}

#[test]
fn a_blend_mode_of_another_kind_is_rejected() {
    let effect = steady_effect(EFFECT, "Look", EffectType::Dim, &[1.0]);
    let show = show(dimmer_type(), vec![effect]);
    for mode in [BlendMode::Additive, BlendMode::Relative] {
        assert_eq!(
            layered(show.clone(), &[(1.0, mode)]).unwrap_err(),
            ShowError::BlendModeType {
                clip_id: Uuid::from_u128(50),
                blend_mode: mode,
                group_type: GroupType::Dim,
            }
        );
    }
    let error = layered(show, &[(1.0, BlendMode::Additive)]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "Clip 00000000-0000-0000-0000-000000000032 cannot mix with blend mode Additive; a clip on \
         a track of kind Dim mixes with Override, Lighten, Darken or Screen."
    );
}

#[test]
fn two_clips_of_one_track_mix_each_by_its_own_blend_mode() {
    let level = |id: u128, level: f32| {
        steady_effect(Uuid::from_u128(id), "Level", EffectType::Dim, &[level])
    };
    let show = show(dimmer_type(), vec![level(60, 0.8), level(61, 0.4)]);
    // The upper track plays 0.4 over 0.8: first a clip that covers, then one that lightens.
    let upper = track_of(&show, Uuid::from_u128(31)).id;
    let mut program = show.programs()[0].clone();
    let track = program
        .tracks
        .iter_mut()
        .find(|track| track.id == upper)
        .unwrap();
    let mut covering = track.arrangement_clips[0].clone();
    covering.clip.length = 4.0;
    let mut lightening = covering.clone();
    lightening.start = 4.0;
    lightening.clip.id = Uuid::from_u128(52);
    lightening.clip.blend_mode = BlendMode::Lighten;
    track.arrangement_clips = Vector::from(vec![covering, lightening]);
    let show = show.edited(ShowEdit::PutProgram(program)).unwrap();

    let byte_at = |beat: f64| dmx_at(&show, beat).bytes()[0];
    assert_eq!(byte_at(1.0), 102);
    assert_eq!(byte_at(5.0), 204);
    // Past its clips the upper track is dark.
    assert_eq!(byte_at(9.0), 204);
}

/// A Dim track plays a full level in a clip of 16 beats from the program start.
pub(super) fn dimmer_show_with_a_clip_of_16_beats(fade_in: f64) -> Show {
    let effect = steady_effect(EFFECT, "Full", EffectType::Dim, &[1.0]);
    let show = show(dimmer_type(), vec![effect]);
    let track_id = dim_track(&show);
    put_track(show, track_id, |track| {
        let clip = &mut track.arrangement_clips[0].clip;
        clip.length = 16.0;
        clip.fade_in = fade_in;
    })
}

/// The track that plays the clip.
pub(super) fn dim_track(show: &Show) -> Uuid {
    track_of(show, Uuid::from_u128(30)).id
}

pub(super) fn fx_chain_at(show: &Show, beat: f64) -> Value {
    let frame = Frame {
        beat,
        focus: Some(CAPABILITY),
        ..Frame::default()
    };
    frame.fx_chain(show)
}

/// The track of the group for all dimmers comes before it and plays nothing.
pub(super) fn entry_of_the_dim_track(show: &Show, fx_chain: &Value) -> Value {
    let track_id = json!(dim_track(show));
    let tracks = fx_chain["tracks"].as_array().unwrap();
    let mut of_track = tracks.iter().filter(|entry| entry["trackId"] == track_id);
    let entry = of_track.next().unwrap().clone();
    assert!(of_track.next().is_none(), "one entry per track");
    entry
}

#[test]
fn a_track_is_dark_outside_its_clips_and_fades_with_them() {
    let show = dimmer_show_with_a_clip_of_16_beats(0.0);
    assert_eq!(dmx_at(&show, 20.0).bytes()[0], 0);

    let fading = dimmer_show_with_a_clip_of_16_beats(4.0);
    assert_eq!(dmx_at(&fading, 2.0).bytes()[0], 128);
}

/// Every channel rests at 0, so pan and tilt rest away from home. A Dim track plays full, a Color
/// track fades into red over 4 beats.
fn head_show_fading_into_red() -> Show {
    let mut head = TypeBuilder::new(FIXTURE_TYPE, "Head")
        .dimmer(None, 1)
        .rgb(None)
        .motion(None, 1, (-135.0, 405.0), (-90.0, 90.0))
        .build();
    head.defaults.fill(0);
    let (dim, color) = (Uuid::from_u128(10), Uuid::from_u128(11));
    let instances = [(dim, dim_of(FIXTURE_TYPE)), (color, color_of(FIXTURE_TYPE))];
    let fixture = fixture_at(Uuid::from_u128(21), Some(FIXTURE_TYPE), 1, 1, &instances);
    let mut show = blank_show()
        .with_type(STAGE, head)
        .with_fixture(STAGE, fixture);
    let mix = GroupMix::NEUTRAL;
    let layers = [
        (GroupContent::Dim { mix }, dim, EffectType::Dim, [1.0, 0.0]),
        (
            GroupContent::Color { mix },
            color,
            EffectType::Color,
            [0.0, 1.0],
        ),
    ];
    for (number, (content, cell, effect_type, values)) in (0..).zip(layers) {
        let effect = steady_effect(Uuid::from_u128(60 + number), "Steady", effect_type, &values);
        let (group_id, effect_id) = (Uuid::from_u128(30 + number), effect.id);
        show = with_group(
            show.edited(ShowEdit::PutEffect(effect)).unwrap(),
            group_id,
            content,
            vec![Some(cell)],
        );
        let track_id = track_of(&show, group_id).id;
        let content = NewClipContent::Effect(effect_id);
        show = play_whole_program(show, track_id, 50 + number, content);
    }
    let color_track = track_of(&show, Uuid::from_u128(31)).id;
    put_track(show, color_track, |track| {
        track.arrangement_clips[0].clip.fade_in = 4.0;
    })
}

/// Below every track lie the start values, not the defaults of the type. So a Dim alone gives white
/// light, and a color fades in from white.
#[test]
fn below_every_track_lies_dark_white_and_home_whatever_the_channels_rest_at() {
    let playing = head_show_fading_into_red();
    let muted = |show: &Show, group: u128| {
        let held = |held: &&Group| held.id == Uuid::from_u128(group);
        let mut group = show.groups().iter().find(held).unwrap().clone();
        group.muted = true;
        show.clone().edited(ShowEdit::PutGroup(group)).unwrap()
    };
    let dim_alone = muted(&playing, 31);
    let nothing = muted(&dim_alone, 30);
    let home = [64, 128];
    // (show, beat, Blackout, dimmer, red, green and blue, case)
    for (show, beat, blackout, dimmer, rgb, case) in [
        (&nothing, 0.0, false, 0, [255; 3], "nothing plays"),
        (&dim_alone, 0.0, false, 255, [255; 3], "a Dim alone"),
        (&playing, 0.0, false, 255, [255; 3], "the fade in begins"),
        (&playing, 2.0, false, 255, [255, 128, 128], "half faded in"),
        (&playing, 4.0, false, 255, [255, 0, 0], "faded in"),
        (&playing, 4.0, true, 0, [255; 3], "Blackout"),
    ] {
        let frame = Frame {
            beat,
            blackout,
            ..Frame::default()
        };
        let compiled = frame.of(show);
        let bytes = common::first_universe(&compiled.mixes.output.dmx).bytes();
        assert_eq!(bytes[0], dimmer, "{case}");
        assert_eq!(bytes[1..4], rgb, "{case}");
        assert_eq!(bytes[4..6], home, "{case}");
    }
}

#[test]
fn the_blend_of_the_group_times_that_of_the_clip_times_the_fade_says_how_strongly_a_clip_covers() {
    let half = ParameterSetting::Value(Percent::HALF);
    let key = |beat, blend| AutomationKey {
        beat,
        value: Percent::from_fraction(blend),
        out_segment: Segment::Linear,
    };
    // From nothing to full over the 16 beats of the clip.
    let rising =
        ParameterSetting::Curve(Automation::new(vec![key(0.0, 0.0), key(16.0, 1.0)]).unwrap());
    let full = ParameterSetting::Value(Percent::ONE);
    for (group_blend, clip_blend, fade_in, beat, byte) in [
        (1.0, &full, 0.0, 8.0, 255),
        (0.5, &full, 0.0, 8.0, 128),
        (1.0, &half, 0.0, 8.0, 128),
        (0.5, &half, 0.0, 8.0, 64),
        (0.5, &half, 4.0, 2.0, 32),
        (1.0, &rising, 0.0, 4.0, 64),
        (1.0, &rising, 0.0, 12.0, 191),
        (0.5, &rising, 16.0, 8.0, 32),
        (0.0, &full, 0.0, 8.0, 0),
    ] {
        let show = dimmer_show_with_a_clip_of_16_beats(fade_in);
        let track_id = dim_track(&show);
        let show = put_track(show, track_id, |track| {
            *blend_of(&mut track.arrangement_clips[0].clip) = clip_blend.clone();
        })
        .set_blend(Uuid::from_u128(30), Percent::from_fraction(group_blend))
        .unwrap();
        let case =
            format!("group {group_blend}, clip {clip_blend:?}, fade in {fade_in}, beat {beat}");
        assert_eq!(dmx_at(&show, beat).bytes()[0], byte, "{case}");
        // The product of the factors is the blend.
        let blend = &entry_of_the_dim_track(&show, &fx_chain_at(&show, beat))["blend"];
        let factor = |key: &str| blend[key].as_f64().unwrap();
        assert!(
            (factor("fader") - f64::from(group_blend)).abs() < 0.001,
            "{case}"
        );
        let product = factor("fader") * factor("clipBlend") * factor("fade");
        assert!((product - factor("blend")).abs() < 0.001, "{case}");
        assert!(
            (factor("blend") * 255.0 - f64::from(byte)).abs() <= 1.0,
            "{case}"
        );
        let fading = fade_in > 0.0 && beat < fade_in;
        assert_eq!(
            blend["fadeEdge"],
            if fading { json!("in") } else { Value::Null },
            "{case}"
        );
    }
}

/// While the arrangement rests, the track is dark once the perform clip ends.
#[test]
fn a_perform_clip_takes_the_track_over_until_a_once_clip_ends() {
    let show = dimmer_show_with_a_clip_of_16_beats(0.0);
    let track_id = dim_track(&show);
    // Row 1 holds the same level for 4 beats and fades in over all of them.
    let show = put_track(show, track_id, |track| {
        let mut clip = track.arrangement_clips[0].clip.clone();
        clip.id = Uuid::from_u128(70);
        clip.length = 4.0;
        clip.fade_in = 4.0;
        track.place_perform_clip(
            0,
            PerformClip {
                play: PlayMode::Once,
                clip,
            },
        );
    });
    let mut state = PerformState::default();
    state.launch_or_stop(
        track_id,
        LaunchOrStop {
            at: 8.0,
            row: Some(0),
        },
        8.0,
    );
    let frame = |perform_beat| Frame {
        beat: 4.0,
        perform: Some(PerformNow {
            state: &state,
            beat: perform_beat,
        }),
        focus: Some(CAPABILITY),
        ..Frame::default()
    };
    let light_at = |perform_beat| {
        let compiled = frame(perform_beat).of(&show);
        common::first_universe(&compiled.mixes.output.dmx).bytes()[0]
    };
    let fx_chain = frame(10.0).fx_chain(&show);
    assert_eq!(
        entry_of_the_dim_track(&show, &fx_chain)["clip"],
        json!({"id": Uuid::from_u128(70), "source": "pad"})
    );
    assert_eq!(light_at(10.0), 128);
    assert_eq!(light_at(11.9), 249);
    assert_eq!(light_at(13.0), 255);
}
