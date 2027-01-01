//! Launching pads and cues: a launch starts a stopped transport, and Stop returns all tracks to the
//! arrangement. Perform also works without an arrangement and without audio.

use super::common;
use crate::model::ShowEdit;

use crate::model::{AddedClip, ClipPlace, EffectType, NewClipContent};
use crate::session::{FrameRenderer, InputSource, Session};
use common::small::{LEVEL, TINT};
use common::{
    UI, all_track, applied, console_message, first_universe, light_now, live_json, session_with,
    show_json, small_show,
};
use serde_json::Value;
use std::time::Instant;
use uuid::Uuid;

/// The track of `All Dim` has a clip in each of its first four rows, that of `All Color` only in
/// row 1. Returns their ids, `All Dim` first.
pub(super) fn session_with_pads() -> (Session, FrameRenderer, String, String) {
    let mut show = small_show();
    let dim = all_track(&show, EffectType::Dim).id;
    let color = all_track(&show, EffectType::Color).id;
    let pads = [0, 1, 2, 3].map(|row| (dim, row, LEVEL));
    for (clip, (track_id, row, effect)) in
        (0x900_u128..).zip(pads.into_iter().chain([(color, 1, TINT)]))
    {
        let (place, content) = (ClipPlace::Row(row), NewClipContent::Effect(effect));
        show = show
            .edited(ShowEdit::AddClip {
                track_id,
                clip: AddedClip {
                    clip_id: Uuid::from_u128(clip),
                    place,
                    length: 4.0,
                    content,
                },
            })
            .unwrap();
    }
    let (session, renderer) = session_with(show);
    (session, renderer, dim.to_string(), color.to_string())
}

fn launch(track_id: &str, row: usize) -> String {
    console_message(&format!(
        r#"{{"kind":"performLaunch","trackId":"{track_id}","row":{row},"flash":false}}"#
    ))
}

/// The tracks that play or wait for a perform clip, with the row that plays.
fn performs(live: &Value) -> Vec<(String, Value)> {
    live["performs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|view| {
            (
                view["trackId"].as_str().unwrap().to_owned(),
                view["row"].clone(),
            )
        })
        .collect()
}

#[test]
fn a_pad_starts_the_stopped_transport_and_its_clip_begins_at_once() {
    let (mut session, mut renderer, dim, _color) = session_with_pads();
    assert_eq!(live_json(&mut session, &mut renderer)["playing"], false);

    session.respond(UI, &launch(&dim, 2));

    let live = live_json(&mut session, &mut renderer);
    assert_eq!(live["playing"], true);
    let view = &live["performs"][0];
    assert_eq!(view["trackId"], dim);
    assert_eq!(view["row"], 2);
    assert_eq!(
        view["waiting"],
        Value::Null,
        "nothing ran, so nothing waits for a beat"
    );
    assert!(view["clipBeat"].as_f64().unwrap() < 0.5);
    assert_eq!(
        performs(&live).len(),
        1,
        "every other track plays its arrangement"
    );
}

#[test]
fn a_cue_starts_the_stopped_transport_and_launches_its_row_at_once() {
    let (mut session, mut renderer, dim, color) = session_with_pads();

    session.respond(
        UI,
        &console_message(r#"{"kind":"performCueLaunch","row":1,"flash":false}"#),
    );

    let live = live_json(&mut session, &mut renderer);
    assert_eq!(live["playing"], true);
    let launched = performs(&live);
    assert!(launched.contains(&(dim, Value::from(1))));
    assert!(launched.contains(&(color, Value::from(1))));
    assert!(
        live["performs"]
            .as_array()
            .unwrap()
            .iter()
            .all(|view| view["waiting"].is_null())
    );
}

#[test]
fn a_stop_never_starts_the_transport() {
    let (mut session, mut renderer, dim, _color) = session_with_pads();

    session.respond(
        UI,
        &console_message(&format!(r#"{{"kind":"performStop","trackId":"{dim}"}}"#)),
    );
    session.respond(UI, &console_message(r#"{"kind":"performStopAll"}"#));

    assert_eq!(live_json(&mut session, &mut renderer)["playing"], false);
}

#[test]
fn stop_at_the_transport_returns_every_track_to_the_arrangement() {
    let (mut session, mut renderer, _dim, _color) = session_with_pads();
    session.respond(
        UI,
        &console_message(r#"{"kind":"performCueLaunch","row":1,"flash":false}"#),
    );
    assert!(!performs(&live_json(&mut session, &mut renderer)).is_empty());

    session.respond(UI, &console_message(r#"{"kind":"stop"}"#));

    let live = live_json(&mut session, &mut renderer);
    assert_eq!(live["playing"], false);
    assert_eq!(live["beat"], 0.0);
    assert!(performs(&live).is_empty());
}

#[test]
fn a_client_that_goes_away_lets_go_of_its_flash_and_leaves_the_others() {
    let (mut session, mut renderer, dim, color) = session_with_pads();
    let browser = InputSource::RemoteClient(7);
    let flash = |track_id: &str| {
        console_message(&format!(
            r#"{{"kind":"performLaunch","trackId":"{track_id}","row":1,"flash":true}}"#
        ))
    };
    session.respond(browser, &flash(&dim));
    session.respond(UI, &flash(&color));
    assert_eq!(performs(&live_json(&mut session, &mut renderer)).len(), 2);

    session.end_input(browser, Instant::now());

    let live = live_json(&mut session, &mut renderer);
    assert_eq!(performs(&live), [(color, Value::from(1))]);
}

#[test]
fn a_clip_under_a_held_flash_is_named_beside_the_flash_until_it_is_let_go() {
    let (mut session, mut renderer, dim, _color) = session_with_pads();
    let mut rows_after = |message: &str| {
        session.respond(UI, message);
        let live = live_json(&mut session, &mut renderer);
        let view = &live["performs"][0];
        (view["row"].clone(), view["coveredRow"].clone())
    };
    let gesture = |kind: &str, row: usize| {
        console_message(&format!(
            r#"{{"kind":"{kind}","trackId":"{dim}","row":{row}{}}}"#,
            if kind == "performLaunch" {
                r#","flash":true"#
            } else {
                ""
            }
        ))
    };

    assert_eq!(rows_after(&launch(&dim, 0)), (0.into(), Value::Null));
    // A flash of the row that already runs covers nothing.
    assert_eq!(
        rows_after(&gesture("performLaunch", 0)),
        (0.into(), Value::Null)
    );
    assert_eq!(
        rows_after(&gesture("performLaunch", 2)),
        (2.into(), 0.into())
    );
    assert_eq!(
        rows_after(&gesture("performRelease", 2)),
        (0.into(), Value::Null)
    );
}

#[test]
fn perform_runs_without_an_arrangement_and_without_program_audio() {
    let (mut session, mut renderer, dim, _color) = session_with_pads();
    let mut program = show_json(&session)["programs"][0].clone();
    program["audioPath"] = Value::Null;
    for track in program["tracks"].as_array_mut().unwrap() {
        track["arrangementClips"] = Value::Array(Vec::new());
    }
    applied(&mut session, "program.put", &program);

    let dark = *light_now(&mut renderer).bytes();
    session.respond(UI, &launch(&dim, 0));

    assert_eq!(session.program_audio(Instant::now()).path, None);
    assert!(session.program_audio(Instant::now()).playing);
    let live = live_json(&mut session, &mut renderer);
    assert_eq!(live["playing"], true);
    assert_eq!(performs(&live), vec![(dim, Value::from(0))]);
    assert_ne!(
        *first_universe(renderer.dmx()).bytes(),
        dark,
        "the pad plays light with nothing else running"
    );
}
