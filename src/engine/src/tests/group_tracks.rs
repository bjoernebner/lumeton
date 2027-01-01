//! Every group is a track in every program: tracks come, move and go with their group. Also clips
//! made from dropped effects.

use super::common::small::{BAR_GROUP, LEVEL, TINT};
use super::common::{
    DIM, UI, all_group, applied, console_message, group, play_whole_program, put_empty_program,
    rejected, session_with, show_of, small_show, track_of,
};
use crate::model::{
    BlendMode, Clip, ClipContent, ClipScene, EffectType, Group, GroupContent, NewClipContent,
    ObjectKind, Scene, ShowEdit, ShowError,
};
use crate::session::{Reply, Session};
use serde_json::{Value, json};
use uuid::Uuid;

const NEW_GROUP: Uuid = Uuid::from_u128(0xaa);
const NEW_CLIP: Uuid = Uuid::from_u128(0xab);
const SECOND_PROGRAM: Uuid = Uuid::from_u128(0xb0);
const STARS: Uuid = Uuid::from_u128(0xc1);
const CALM: Uuid = Uuid::from_u128(0xc2);

fn session_with_two_clips_on_the_bar() -> Session {
    let show = small_show();
    let track_id = track_of(&show, BAR_GROUP).id;
    let show = play_whole_program(show, track_id, 0x601, NewClipContent::Effect(TINT));
    // The first clip ends at beat 16, where the second begins.
    let mut program = show.programs()[0].clone();
    let track = program
        .tracks
        .iter_mut()
        .find(|track| track.id == track_id)
        .unwrap();
    let mut first = track.arrangement_clips[0].clone();
    first.clip.length = 16.0;
    let mut second = first.clone();
    second.clip.id = Uuid::from_u128(0x602);
    second.start = 16.0;
    track.arrangement_clips = [first, second].into_iter().collect();
    session_with(show.edited(ShowEdit::PutProgram(program)).unwrap()).0
}

fn new_group() -> Group {
    Group {
        name: "Dim Group".into(),
        ..group(NEW_GROUP, DIM)
    }
}

#[test]
fn removing_a_group_says_how_many_clips_go_with_it() {
    let mut session = session_with_two_clips_on_the_bar();
    applied(&mut session, "group.put", &json!(new_group()));
    // All Color has no clip in the small show.
    let all_color = all_group(&show_of(&session), EffectType::Color).id;
    for (id, message) in [
        (BAR_GROUP, "Deleted \"Bar\" with 2 clips in 1 program"),
        (NEW_GROUP, "Deleted \"Dim Group\""),
        (all_color, "Deleted \"All Color\""),
    ] {
        let ack = applied(&mut session, "group.remove", &json!({"id": id}));
        assert_eq!(ack.message.as_deref(), Some(message));
        assert!(show_of(&session).group(id).is_err());
    }
}

#[test]
fn a_clip_onto_the_track_of_a_scene_group_picks_a_scene_and_a_knob_picks_another() {
    let mut session = session_with_two_clips_on_the_bar();
    let scenes = [(STARS, "stars"), (CALM, "calm")].map(|(id, name)| Scene {
        id,
        name: name.into(),
    });
    let gobo = Group {
        name: "Gobo".into(),
        ..group(
            NEW_GROUP,
            GroupContent::Scene {
                scenes: scenes.into(),
            },
        )
    };
    applied(&mut session, "group.put", &json!(gobo));
    let track_id = track_of(&show_of(&session), NEW_GROUP).id;
    applied(
        &mut session,
        "clip.add",
        &json!({
            "trackId": track_id,
            "clip": {"clipId": NEW_CLIP, "place": {"start": 0.0}, "length": 16.0, "content": {"scene": {}}},
        }),
    );
    let clip_of = |session: &Session| -> Clip {
        track_of(&show_of(session), NEW_GROUP).arrangement_clips[0]
            .clip
            .clone()
    };
    let clip = clip_of(&session);
    assert_eq!(clip.name, "Gobo");
    assert_eq!(clip.blend_mode, BlendMode::Override);
    assert_eq!(clip.content, ClipContent::Scene(ClipScene::holding(STARS)));
    let knob = |scene_id: Uuid| {
        console_message(
            &json!({
                "kind": "parameterValue",
                "trackId": track_id,
                "clipId": NEW_CLIP,
                "parameter": "scene",
                "value": {"sceneId": scene_id},
            })
            .to_string(),
        )
    };
    session.respond(UI, &knob(CALM));
    session.respond(UI, &console_message(r#"{"kind":"gestureEnd"}"#));
    assert_eq!(
        clip_of(&session).content,
        ClipContent::Scene(ClipScene::holding(CALM))
    );
    let unknown_scene = Uuid::from_u128(0xad);
    let refused = session.respond(UI, &knob(unknown_scene));
    let Reply::Error { message } = refused.reply else {
        panic!("a scene of no group is refused");
    };
    assert!(message.contains("plays only on the group"), "{message}");
}

#[test]
fn an_effect_onto_the_ghost_track_adds_a_group_with_its_clip_in_one_undo_step() {
    let mut session = session_with_two_clips_on_the_bar();
    put_empty_program(&mut session, SECOND_PROGRAM);
    let before = show_of(&session);
    let level = Group {
        name: "Level".into(),
        ..new_group()
    };
    let with_clip = |place: Value, effect_id: Uuid| {
        json!({
            "group": level,
            "programId": SECOND_PROGRAM,
            "clip": {"clipId": NEW_CLIP, "place": place, "length": 4.0, "content": {"effect": effect_id}},
        })
    };
    let on_a_pad = with_clip(json!({"row": 2}), LEVEL);
    applied(&mut session, "group.addWithClip", &on_a_pad);
    let after = show_of(&session);
    assert_eq!(after.groups().last().unwrap().id, NEW_GROUP);
    for (program, program_before) in after.programs().iter().zip(before.programs()) {
        assert_eq!(program.tracks.len(), program_before.tracks.len() + 1);
    }
    let pads = |program: usize| {
        let track = after.programs()[program].tracks.last().unwrap();
        assert_eq!(track.group_id, NEW_GROUP);
        track.perform_clips.clone()
    };
    let performed = pads(1)[2].clone().unwrap().clip;
    assert_eq!((performed.id, &*performed.name), (NEW_CLIP, "Level"));
    assert!(pads(0).is_empty());
    // The new group is empty on every stage.
    let set = |stage: &crate::model::Stage| {
        let assignments = &stage.show_setup.group_assignments;
        assignments.iter().any(|set| set.group_id() == NEW_GROUP)
    };
    assert!(!after.stages().iter().any(set));

    applied(&mut session, "session.undo", &json!({}));
    assert_eq!(show_of(&session), before);

    // The group must be new, and its type must play the effect; a refusal changes nothing.
    applied(&mut session, "group.put", &json!(new_group()));
    let taken = ShowError::IdTaken {
        kind: ObjectKind::Group,
        id: NEW_GROUP,
    };
    let at_the_start = with_clip(json!({"start": 0.0}), LEVEL);
    assert_eq!(
        rejected(&mut session, "group.addWithClip", &at_the_start),
        taken.to_string()
    );
    applied(&mut session, "session.undo", &json!({}));
    let a_color = with_clip(json!({"start": 0.0}), TINT);
    rejected(&mut session, "group.addWithClip", &a_color);
    assert_eq!(show_of(&session), before);
}
