//! The Controls `color`, with the parameters hue and saturation, and `temperature`, in the effect
//! preview, in clips and as live values.

use super::common;

use crate::session::Reply;
use crate::session::{FrameRenderer, Session};
use common::{UI, applied, console_message, live_json, show_json, small_session};
use serde_json::{Value, json};

const TINT: &str = "ffffffff-0000-0000-0000-000000000010";
const WHITE: &str = "ffffffff-0000-0000-0000-000000000020";
const COLOR_NODE: &str = "ffffffff-0000-0000-0000-000000000011";
const HUE_PARAMETER: &str = "ffffffff-0000-0000-0000-0000000000a1";
const SATURATION_PARAMETER: &str = "ffffffff-0000-0000-0000-0000000000a2";
const TEMPERATURE: &str = "ffffffff-0000-0000-0000-000000000021";
/// A third of the circle, as files write it.
const HUE_GREEN: f64 = 0.33333334;
const GROUP: &str = "ffffffff-0000-0000-0000-000000000004";
const CLIP: &str = "ffffffff-0000-0000-0000-000000000005";

/// A point Color effect whose Output follows `control`.
fn color_effect(id: &str, name: &str, control: &Value) -> Value {
    let node = control["id"].clone();
    json!({
        "id": id,
        "name": name,
        "type": "color",
        "nodes": [
            {"id": format!("{}f", &id[..35]), "type": "Place", "place": {"form": "point"}},
            control,
        ],
        "output": {
            "hue": {"wire": {"node": node, "result": "hue"}},
            "saturation": {"wire": {"node": node, "result": "saturation"}},
        },
    })
}

/// A color that starts green at half saturation.
fn tint() -> Value {
    let control = json!({
        "id": COLOR_NODE,
        "type": "Control",
        "control": {
            "kind": "color",
            "parameters": [{"id": HUE_PARAMETER, "name": "Key", "default": {"percent": HUE_GREEN}}, {"id": SATURATION_PARAMETER, "name": "Paleness", "default": {"percent": 0.5}}]
        },
    });
    color_effect(TINT, "Tint", &control)
}

/// A temperature that starts at `position`, 0 warm to 1 cold.
fn white(position: f64) -> Value {
    let control = json!({
        "id": TEMPERATURE,
        "type": "Control",
        "control": {"kind": "temperature", "parameters": [{"id": TEMPERATURE, "name": "Temperature", "default": {"percent": position}}]},
    });
    color_effect(WHITE, "White", &control)
}

/// The small show with Tint, White and one more Color group, whose track plays `effect`.
fn session_playing(effect: &str) -> (Session, FrameRenderer, Value) {
    let (mut session, renderer) = small_session();
    applied(&mut session, "effect.put", &tint());
    applied(&mut session, "effect.put", &white(0.25));
    let group = json!({
        "id": GROUP,
        "name": "Solid",
        "color": "lime",
        "muted": false,
        "soloed": false,
        "holds": {"kind": "grid"},
        "content": {"type": "color", "mix": {"blend": 1, "speed": 1, "scale": 1}},
    });
    applied(&mut session, "group.put", &group);
    let track_id = track(&session)["id"].clone();
    let add = json!({
        "trackId": track_id,
        "clip": {"clipId": CLIP, "place": {"start": 0.0}, "length": 16.0, "content": {"effect": effect}},
    });
    applied(&mut session, "clip.add", &add);
    (session, renderer, track_id)
}

fn track(session: &Session) -> Value {
    show_json(session)["programs"][0]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|track| track["groupId"] == GROUP)
        .unwrap()
        .clone()
}

fn clip_parameters(session: &Session) -> Value {
    track(session)["arrangementClips"][0]["clip"]["content"]["effect"]["parameters"].clone()
}

fn sample(session: &mut Session, renderer: &mut FrameRenderer, parameter: &str) -> f64 {
    live_json(session, renderer)["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|sample| sample["clipId"] == CLIP && sample["parameter"]["parameter"] == parameter)
        .unwrap()["value"]
        .as_f64()
        .unwrap()
}

/// The only cell of the preview, as red, green and blue.
fn previewed(session: &mut Session, renderer: &mut FrameRenderer, id: &str) -> [f64; 3] {
    let body = json!({"kind": "effectPreview", "effect": {"show": id}});
    let response = session.respond(UI, &console_message(&body.to_string()));
    assert!(matches!(response.reply, Reply::None));
    let cell = live_json(session, renderer)["effectPreview"]["cells"]["color"][0].clone();
    ["r", "g", "b"].map(|part| (cell[part].as_f64().unwrap() * 100.0).round() / 100.0)
}

fn turn(session: &mut Session, track_id: &Value, parameter: &str, value: &Value) -> Reply {
    let body = json!({"kind": "parameterValue", "trackId": track_id, "clipId": CLIP,
        "parameter": {"parameter": parameter}, "value": value});
    session
        .respond(UI, &console_message(&body.to_string()))
        .reply
}

#[test]
fn the_effect_preview_plays_the_start_values_of_a_color_and_a_temperature() {
    let (mut session, mut renderer) = small_session();
    applied(&mut session, "effect.put", &tint());
    assert_eq!(
        previewed(&mut session, &mut renderer, TINT),
        [0.5, 1.0, 0.5],
        "green at half saturation"
    );
    // Neutral is white, the ends are the warm and the cold white.
    for (position, light) in [
        (0.5, [1.0, 1.0, 1.0]),
        (0.0, [1.0, 0.71, 0.43]),
        (1.0, [0.43, 0.71, 1.0]),
    ] {
        applied(&mut session, "effect.put", &white(position));
        assert_eq!(
            previewed(&mut session, &mut renderer, WHITE),
            light,
            "{position}"
        );
    }
}

#[test]
fn a_clip_holds_a_clip_parameter_per_parameter_of_a_color_and_each_reports_its_live_value() {
    let (mut session, mut renderer, track_id) = session_playing(TINT);
    assert_eq!(
        clip_parameters(&session),
        json!({
            HUE_PARAMETER: {"kind": "percent", "value": HUE_GREEN},
            SATURATION_PARAMETER: {"kind": "percent", "value": 0.5},
        })
    );
    assert!((sample(&mut session, &mut renderer, HUE_PARAMETER) - HUE_GREEN).abs() < 1e-6);
    assert!((sample(&mut session, &mut renderer, SATURATION_PARAMETER) - 0.5).abs() < 1e-6);

    let reply = turn(
        &mut session,
        &track_id,
        SATURATION_PARAMETER,
        &json!({"percent": 0.2}),
    );
    assert!(matches!(reply, Reply::None), "{reply:?}");
    assert!((sample(&mut session, &mut renderer, SATURATION_PARAMETER) - 0.2).abs() < 1e-6);
    assert!((sample(&mut session, &mut renderer, HUE_PARAMETER) - HUE_GREEN).abs() < 1e-6);
}

#[test]
fn a_temperature_is_one_parameter_from_warm_to_cold_that_a_knob_turns_live() {
    let (mut session, mut renderer, track_id) = session_playing(WHITE);
    assert_eq!(
        clip_parameters(&session),
        json!({TEMPERATURE: {"kind": "percent", "value": 0.25}})
    );
    assert!((sample(&mut session, &mut renderer, TEMPERATURE) - 0.25).abs() < 1e-6);

    let reply = turn(
        &mut session,
        &track_id,
        TEMPERATURE,
        &json!({"percent": 0.7}),
    );
    assert!(matches!(reply, Reply::None), "{reply:?}");
    assert!((sample(&mut session, &mut renderer, TEMPERATURE) - 0.7).abs() < 1e-6);
}

#[test]
fn a_hue_curve_takes_the_shorter_way_around_the_color_circle() {
    let (mut session, mut renderer, track_id) = session_playing(TINT);
    let mut placed = track(&session)["arrangementClips"][0].clone();
    placed["clip"]["content"]["effect"]["parameters"][HUE_PARAMETER] = json!({
        "kind": "percent",
        "curve": {"keys": [
            {"beat": 0.0, "value": 0.625, "outSegment": "linear"},
            {"beat": 16.0, "value": 0.0, "outSegment": "linear"},
        ]},
    });
    let place = json!({"trackId": track_id, "placed": placed});
    applied(&mut session, "clip.place", &place);

    // Blue at 225 degrees reaches red through magenta, not through green.
    for (beat, degrees) in [(0.0, 225.0), (4.0, 258.75), (8.0, 292.5), (12.0, 326.25)] {
        let hue = degrees / 360.0;
        session.respond(
            UI,
            &console_message(&json!({"kind": "seek", "beat": beat}).to_string()),
        );
        let played = sample(&mut session, &mut renderer, HUE_PARAMETER);
        assert!((played - hue).abs() < 1e-5, "beat {beat}: {played}");
    }
}
