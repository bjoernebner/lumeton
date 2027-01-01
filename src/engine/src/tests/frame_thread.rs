//! Rendering a frame neither allocates nor frees memory, also while the show changes. What an edit
//! replaces is freed on the engine thread.

use super::common::{
    UI, applied, console_message, factory_effect, live_json_at, session_start, show_json,
};
use super::counting_allocator::{ALLOCATIONS, FREES};
use crate::model::{EffectType, Form};
use crate::protocol::HostDevices;
use crate::session::{FrameRenderer, Reply, Session};
use serde_json::{Value, json};
use std::cell::Cell;
use std::time::{Duration, Instant};

/// The demo show, for the load of a real show. Cargo runs tests from the crate directory.
fn open_demo() -> (Session, FrameRenderer) {
    Session::open("../../assets/shows/demo.lum", session_start()).unwrap()
}

/// Returns the number of allocations and frees.
fn render_counted(renderer: &mut FrameRenderer) -> (usize, usize) {
    render_counted_at(renderer, Instant::now())
}

/// Returns the number of allocations and frees.
fn render_counted_at(renderer: &mut FrameRenderer, at: Instant) -> (usize, usize) {
    let allocations = ALLOCATIONS.with(Cell::get);
    let frees = FREES.with(Cell::get);
    renderer.render_frame(at);
    (
        ALLOCATIONS.with(Cell::get) - allocations,
        FREES.with(Cell::get) - frees,
    )
}

#[test]
fn a_playing_frame_with_fx_chain_neither_allocates_nor_frees() {
    let (mut session, mut renderer) = open_demo();
    session.respond(UI, &console_message(r#"{"kind":"play"}"#));
    // The first capability of the first fixture, a dimmer.
    let fixture = show_json(&session)["stages"][0]["fixtures"][0].clone();
    let capability = fixture["capabilityInstances"][0]["id"].clone();
    let focus = json!({"kind": "fxChainFocus", "instanceId": capability});
    session.respond(UI, &console_message(&focus.to_string()));
    renderer.render_frame(Instant::now());
    for _ in 0..20 {
        assert_eq!(render_counted(&mut renderer), (0, 0));
    }
    // Each of these hands the frame thread new bytes and takes the old ones back.
    let fixture_id = &fixture["id"];
    let tested = json!({"fixtureTypeId": fixture["fixtureTypeId"], "channel": 1, "value": 9});
    for message in [
        json!({"kind": "channelTest", "tested": tested}),
        json!({"kind": "highlight", "fixtureIds": [fixture_id]}),
        json!({"kind": "blackout", "on": true}),
        json!({"kind": "channelTest", "tested": null}),
    ] {
        let response = session.respond(UI, &console_message(&message.to_string()));
        assert!(matches!(response.reply, Reply::None), "{message}");
        for _ in 0..3 {
            assert_eq!(render_counted(&mut renderer), (0, 0), "{message}");
        }
    }
}

/// The blind mix is a second pass of the same frame.
#[test]
fn a_playing_frame_with_blind_groups_neither_allocates_nor_frees() {
    let (mut session, mut renderer) = open_demo();
    session.respond(UI, &console_message(r#"{"kind":"play"}"#));
    let show = show_json(&session);
    let capability = show["stages"][0]["fixtures"][0]["capabilityInstances"][0]["id"].clone();
    let focus = json!({"kind": "fxChainFocus", "instanceId": capability});
    session.respond(UI, &console_message(&focus.to_string()));
    let groups = show["groups"].as_array().unwrap().iter();
    let group_ids: Vec<&Value> = groups
        .chain(show["sceneGroups"].as_array().unwrap())
        .map(|group| &group["id"])
        .collect();
    // Each list replaces the one before.
    for blind in [&group_ids[..1], &group_ids[..], &[]] {
        let blind = json!({"kind": "blind", "groupIds": blind});
        session.respond(UI, &console_message(&blind.to_string()));
        assert_eq!(render_counted(&mut renderer), (0, 0));
        for _ in 0..20 {
            assert_eq!(render_counted(&mut renderer), (0, 0));
        }
    }
}

/// The channel has a fixed size. Updates beyond it wait in the session and follow with the next
/// frames.
#[test]
fn more_updates_than_the_channel_holds_all_arrive_in_their_order() {
    let (mut session, mut renderer) = open_demo();
    let show = show_json(&session);
    let blind = |session: &mut Session, group_ids: &[&Value]| {
        let blind = json!({"kind": "blind", "groupIds": group_ids});
        session.respond(UI, &console_message(&blind.to_string()));
    };
    // Far more lists than the channel holds.
    for turn in 0..300 {
        blind(&mut session, &[&show["groups"][turn % 2]["id"]]);
    }
    blind(&mut session, &[]);
    let mut frame_is_blind = |session: &mut Session| {
        assert_eq!(render_counted(&mut renderer), (0, 0));
        session.frame_rendered();
        let live = session.live_message(HostDevices::default()).unwrap();
        let live: Value = serde_json::from_str(&live).unwrap();
        !live["blind"].is_null()
    };
    assert!(frame_is_blind(&mut session), "the first frame takes a part");
    let later: Vec<bool> = (0..8).map(|_| frame_is_blind(&mut session)).collect();
    assert_eq!(later.last(), Some(&false), "{later:?}");
}

/// Every edit replaces the show and its preview plans, and another list of universes also the
/// buffer of the live frames. Old frames still share what was replaced, and the frame thread must
/// overwrite them without freeing it.
#[test]
fn frames_after_edits_neither_allocate_nor_free() {
    for session_reads in [true, false] {
        let (mut session, mut renderer) = open_demo();
        let mut stage = show_json(&session)["stages"][0].clone();
        let mut render = |session: &mut Session, universes: &[u16]| {
            let counted = render_counted(&mut renderer);
            assert_eq!(counted, (0, 0), "session reads: {session_reads}");
            if session_reads {
                assert!(session.live_message(HostDevices::default()).is_some());
                assert_eq!(json!(session.stage_universes()), json!(universes));
            }
        };
        // One frame per edit, so the frames in the buffer come from different edits.
        let edits: [(i32, &[u16]); 6] = [
            (11, &[1]),
            (12, &[1]),
            (13, &[1, 7]),
            (14, &[1, 7]),
            (15, &[1, 8]),
            (16, &[1]),
        ];
        for (width, universes) in edits {
            stage["width"] = width.into();
            stage["universes"] = json!(universes);
            applied(&mut session, "stage.put", &stage);
            render(&mut session, universes);
        }
        for _ in 0..5 {
            render(&mut session, &[1]);
        }
    }
}

#[test]
fn a_frame_with_an_effect_preview_neither_allocates_nor_frees() {
    let (mut session, mut renderer) = open_demo();
    let preview = |effect_type, form| {
        let effect = factory_effect(effect_type, form);
        console_message(
            &json!({"kind": "effectPreview", "effect": {"library": effect.id}}).to_string(),
        )
    };
    // An area, so all 100 cells are filled.
    session.respond(UI, &preview(EffectType::Dim, Form::Area));
    renderer.render_frame(Instant::now());
    for _ in 0..20 {
        assert_eq!(render_counted(&mut renderer), (0, 0));
    }
    session.respond(UI, &preview(EffectType::Dim, Form::Line));
    assert_eq!(render_counted(&mut renderer), (0, 0));
}

/// A moment at which the tick changes what plays.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Moment {
    ClipBoundary,
    PerformLaunch,
    Seek,
}

/// Starts the transport shortly before the moment and returns a beat after it.
fn play_toward(moment: Moment, session: &mut Session, program: &Value) -> f64 {
    let mut send = |body: Value| {
        session.respond(UI, &console_message(&body.to_string()));
    };
    match moment {
        Moment::ClipBoundary => {
            let first = &program["tracks"][0]["arrangementClips"][0];
            let end = first["start"].as_f64().unwrap() + first["clip"]["length"].as_f64().unwrap();
            send(json!({"kind": "seek", "beat": end - 0.5}));
            send(json!({"kind": "play"}));
            end
        }
        Moment::PerformLaunch => {
            let tracks = program["tracks"].as_array().unwrap();
            let (track, row) = tracks
                .iter()
                .find_map(|track| {
                    let rows = track["performClips"].as_array().unwrap();
                    let row = rows.iter().position(|clip| !clip.is_null())?;
                    Some((track["id"].clone(), row))
                })
                .unwrap();
            // Between two beats, so the pad waits for the next one.
            send(json!({"kind": "seek", "beat": 8.5}));
            send(json!({"kind": "play"}));
            send(json!({"kind": "performLaunch", "trackId": track, "row": row, "flash": false}));
            9.0
        }
        Moment::Seek => {
            // While playing, a seek waits for the next beat.
            send(json!({"kind": "play"}));
            send(json!({"kind": "seek", "beat": 33.5}));
            33.5
        }
    }
}

/// Each case plays 3 beats of the demo at 25 frames a second.
#[test]
fn frames_across_a_clip_boundary_a_perform_launch_and_a_seek_neither_allocate_nor_free() {
    for moment in [Moment::ClipBoundary, Moment::PerformLaunch, Moment::Seek] {
        let (mut session, mut renderer) = open_demo();
        let program = show_json(&session)["programs"][0].clone();
        let passed_beat = play_toward(moment, &mut session, &program);
        let seconds = 3.0 * 60.0 / program["markers"][0]["bpm"].as_f64().unwrap();
        let frames = (seconds * 25.0).ceil() as u32;
        // This frame hands the old state back to the session.
        let start = Instant::now();
        let first = live_json_at(&mut session, &mut renderer, start);
        assert!(first["beat"].as_f64().unwrap() < passed_beat, "{moment:?}");
        let performs = first["performs"].as_array().unwrap();
        if moment == Moment::PerformLaunch {
            assert!(
                !performs[0]["waiting"].is_null(),
                "the pad waits for its beat"
            );
        }
        for frame in 1..=frames {
            let at = start + Duration::from_millis(40) * frame;
            let counted = render_counted_at(&mut renderer, at);
            assert_eq!(counted, (0, 0), "{moment:?}, frame {frame}");
        }
        let at = start + Duration::from_millis(40) * (frames + 1);
        let last = live_json_at(&mut session, &mut renderer, at);
        let beat = last["beat"].as_f64().unwrap();
        assert!(beat > passed_beat, "{moment:?}: ended at beat {beat}");
        let performs = last["performs"].as_array().unwrap();
        if moment == Moment::PerformLaunch {
            assert_eq!(performs.len(), 1);
            assert!(performs[0]["waiting"].is_null(), "{performs:?}");
        } else {
            assert!(performs.is_empty());
        }
    }
}

#[test]
fn frames_across_tempo_and_meter_markers_neither_allocate_nor_free() {
    let (mut session, mut renderer) = open_demo();
    let mut program = show_json(&session)["programs"][0].clone();
    let markers = program["markers"].as_array_mut().unwrap();
    markers.extend([
        json!({"id": "00000000-0000-0000-0000-0000000007e1", "beat": 9.0, "bpm": 140.0}),
        json!({"id": "00000000-0000-0000-0000-0000000007e2", "beat": 11.0, "bpm": 90.0}),
        json!({
            "id": "00000000-0000-0000-0000-0000000003e1", "beat": 10.0,
            "meter": { "numerator": 3, "denominator": 4 },
        }),
    ]);
    applied(&mut session, "program.put", &program);
    session.respond(UI, &console_message(r#"{"kind":"seek","beat":8.5}"#));
    session.respond(UI, &console_message(r#"{"kind":"play"}"#));
    // This frame hands the old state back to the session.
    let start = Instant::now();
    let first = live_json_at(&mut session, &mut renderer, start);
    assert!(first["beat"].as_f64().unwrap() < 9.0);
    // Three seconds at 25 frames a second; the markers lie within the first two.
    for frame in 1..=75 {
        let at = start + Duration::from_millis(40) * frame;
        assert_eq!(
            render_counted_at(&mut renderer, at),
            (0, 0),
            "frame {frame}"
        );
    }
    let last = live_json_at(
        &mut session,
        &mut renderer,
        start + Duration::from_millis(3_040),
    );
    assert!(last["beat"].as_f64().unwrap() > 11.0);
    assert_eq!(
        json!([last["bpm"], last["meterNumerator"]]),
        json!([90.0, 3])
    );
}
