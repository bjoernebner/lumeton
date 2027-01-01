//! The effect preview: it follows one effect or clip, runs on while the transport stands and never
//! reaches the DMX output.

use super::common;

use crate::model::{EffectType, Form};
use crate::session::Reply;
use crate::session::{FrameRenderer, Session};
use common::small::{CLIP, LEVEL, LEVEL_CONTROL};
use common::{
    UI, applied, console_message, factory_effect, first_universe, live_json_at, show_json,
    small_session,
};
use serde_json::{Value, json};
use std::time::Instant;
use uuid::Uuid;

/// The first one of this type and form.
fn library_effect(effect_type: EffectType, form: Form) -> Uuid {
    factory_effect(effect_type, form).id
}

fn preview(session: &mut Session, effect: &Value) {
    let body = json!({"kind": "effectPreview", "effect": effect});
    common::send(session, &body).unwrap();
}

fn preview_library(session: &mut Session, id: Uuid) {
    preview(session, &json!({"library": id}));
}

fn effect_preview_at(session: &mut Session, renderer: &mut FrameRenderer, at: Instant) -> Value {
    live_json_at(session, renderer, at)["effectPreview"].clone()
}

fn cells<'a>(preview: &'a Value, kind: &str) -> &'a Vec<Value> {
    preview["cells"][kind].as_array().unwrap()
}

#[test]
fn an_area_shows_ten_by_ten_cells_a_line_ten_and_a_point_one_and_a_motion_larger_ones() {
    let (mut session, mut renderer) = small_session();
    let now = Instant::now();
    for (effect_type, kind, form, columns, count) in [
        (EffectType::Dim, "dim", Form::Area, 10, 100),
        (EffectType::Dim, "dim", Form::Line, 10, 10),
        (EffectType::Dim, "dim", Form::Point, 1, 1),
        (EffectType::Generic, "generic", Form::Line, 10, 10),
        // A motion shows fewer, larger cells.
        (EffectType::Motion, "motion", Form::Area, 4, 16),
        (EffectType::Motion, "motion", Form::Line, 4, 4),
        (EffectType::Motion, "motion", Form::Point, 1, 1),
    ] {
        let id = library_effect(effect_type, form);
        preview_library(&mut session, id);
        let preview = effect_preview_at(&mut session, &mut renderer, now);
        assert_eq!(preview["effect"], json!({"library": id}));
        assert_eq!(preview["form"], serde_json::to_value(form).unwrap());
        assert_eq!(preview["columns"], columns, "{kind} {form:?}");
        assert_eq!(cells(&preview, kind).len(), count, "{kind} {form:?}");
    }
}

#[test]
fn the_preview_never_reaches_the_dmx_output() {
    let (mut session, mut renderer) = small_session();
    let at = Instant::now();
    renderer.render_frame(at);
    let without = first_universe(renderer.dmx()).bytes().to_vec();
    preview_library(&mut session, library_effect(EffectType::Dim, Form::Area));
    let message = live_json_at(&mut session, &mut renderer, at);
    assert_eq!(first_universe(renderer.dmx()).bytes(), without.as_slice());
    assert!(message["effectPreview"].is_object());
}

#[test]
fn no_preview_is_computed_until_one_is_chosen_and_none_after_it_ends() {
    let (mut session, mut renderer) = small_session();
    let now = Instant::now();
    assert!(effect_preview_at(&mut session, &mut renderer, now).is_null());
    preview_library(&mut session, library_effect(EffectType::Dim, Form::Point));
    assert!(effect_preview_at(&mut session, &mut renderer, now).is_object());
    preview(&mut session, &Value::Null);
    assert!(effect_preview_at(&mut session, &mut renderer, now).is_null());
}

#[test]
fn a_show_effect_preview_follows_its_edits_and_an_unknown_effect_is_refused() {
    let (mut session, mut renderer) = small_session();
    // `Level` of the small show, whose level is a Control.
    let show = show_json(&session);
    let effects = show["effects"].as_array().unwrap();
    let level = effects
        .iter()
        .find(|effect| effect["id"] == LEVEL.to_string())
        .unwrap()
        .clone();
    let id = LEVEL.to_string();
    preview(&mut session, &json!({"show": id}));
    let now = Instant::now();
    assert_eq!(
        effect_preview_at(&mut session, &mut renderer, now)["effect"],
        json!({"show": id})
    );

    // With a fixed level every cell shows it.
    let steady = "00000000-0000-4000-8000-00000000beef";
    let mut edited = level;
    edited["nodes"].as_array_mut().unwrap().push(json!({
        "id": steady,
        "type": "Maximum",
        "position": {"x": 0.0, "y": 0.0},
        "pins": {"a": {"assign": {"percent": 0.25}}}
    }));
    edited["output"]["level"] = json!({"wire": {"node": steady, "result": "out"}});
    applied(&mut session, "effect.put", &edited);
    let after_edit = effect_preview_at(&mut session, &mut renderer, now);
    assert!(
        cells(&after_edit, "dim")
            .iter()
            .all(|cell| *cell == json!(0.25))
    );

    let unknown = json!({"show": "00000000-0000-4000-8000-00000000abcd"});
    let body = json!({"kind": "effectPreview", "effect": unknown});
    let response = session.respond(UI, &console_message(&body.to_string()));
    assert!(matches!(response.reply, Reply::Error { .. }));
}

#[test]
fn a_clips_preview_plays_its_effect_in_the_clips_mode_and_follows_it() {
    let (mut session, mut renderer) = small_session();
    // A line whose level is `x`, in a clip that runs along the width.
    let effect_id = json!("00000000-0000-4000-8000-0000000000d0");
    let place = "00000000-0000-4000-8000-0000000000d1";
    let effect = json!({
        "id": effect_id,
        "name": "Ramp",
        "type": "dim",
        "nodes": [{"id": place, "type": "Place", "place": {"form": "line"}}],
        "output": {"level": {"wire": {"node": place, "result": "x"}}},
    });
    applied(&mut session, "effect.put", &effect);
    let clip_id = "00000000-0000-4000-8000-0000000000d2".to_owned();
    let track_id = all_track_id(&session);
    let add = json!({
        "trackId": track_id,
        "clip": {"clipId": clip_id, "place": {"start": 32.0}, "length": 16.0, "content": {"effect": effect_id}},
    });
    applied(&mut session, "clip.add", &add);
    let mut program = show_json(&session)["programs"][0].clone();
    let track_index = program["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .position(|track| track["id"] == track_id)
        .unwrap();
    let clip_index = program["tracks"][track_index]["arrangementClips"]
        .as_array()
        .unwrap()
        .iter()
        .position(|placed| placed["clip"]["id"] == clip_id)
        .unwrap();
    program["tracks"][track_index]["arrangementClips"][clip_index]["clip"]["content"]["effect"]["mode"] =
        json!({"form": "line", "x": {"axis": "width", "direction": "forward"}});
    applied(&mut session, "program.put", &program);
    let now = Instant::now();
    // Four places, because a reversed place may differ in the last bit.
    let cells_of = |preview: &Value| -> Vec<String> {
        let cells = preview["cells"].as_object().unwrap();
        let cells = cells.values().next().unwrap().as_array().unwrap();
        cells.iter().map(rounded).collect()
    };

    // Along the width, forward, the clip looks like the effect's own preview.
    preview(&mut session, &json!({"show": effect_id}));
    let own = cells_of(&effect_preview_at(&mut session, &mut renderer, now));
    preview(&mut session, &json!({"clip": clip_id}));
    let forward = effect_preview_at(&mut session, &mut renderer, now);
    assert_eq!(forward["effect"], json!({"clip": clip_id}));
    assert_eq!(cells_of(&forward), own);

    program["tracks"][track_index]["arrangementClips"][clip_index]["clip"]["content"]["effect"]["mode"]
        ["x"]["direction"] = json!("reverse");
    applied(&mut session, "program.put", &program);
    let reversed = cells_of(&effect_preview_at(&mut session, &mut renderer, now));
    let mut turned = own;
    turned.reverse();
    assert_eq!(reversed, turned);

    // Along an axis that runs up, the line stands upright.
    program["tracks"][track_index]["arrangementClips"][clip_index]["clip"]["content"]["effect"]["mode"]
        ["x"]["axis"] = json!("height");
    applied(&mut session, "program.put", &program);
    assert_eq!(
        effect_preview_at(&mut session, &mut renderer, now)["columns"],
        1
    );
}

#[test]
fn a_clips_preview_plays_its_parameter_values_a_curve_by_its_value_at_the_start() {
    let (mut session, mut renderer) = small_session();
    let now = Instant::now();
    let clip_id = CLIP.to_string();
    preview(&mut session, &json!({"clip": clip_id}));
    let level = |session: &mut Session, renderer: &mut FrameRenderer| -> Vec<String> {
        let preview = effect_preview_at(session, renderer, now);
        cells(&preview, "dim").iter().map(rounded).collect()
    };
    assert_eq!(level(&mut session, &mut renderer), ["1.0000"]);

    // A knob plays on the stage at once; the preview follows when it is let go.
    let knob = json!({
        "kind": "parameterValue",
        "trackId": all_track_id(&session),
        "clipId": clip_id,
        "parameter": {"parameter": LEVEL_CONTROL},
        "value": {"percent": 0.4},
    });
    session.respond(UI, &console_message(&knob.to_string()));
    assert_eq!(level(&mut session, &mut renderer), ["1.0000"]);
    session.respond(UI, &console_message(r#"{"kind":"gestureEnd"}"#));
    assert_eq!(level(&mut session, &mut renderer), ["0.4000"]);

    // With a curve the preview shows the value at the content start.
    let track_id = all_track_id(&session);
    let track = show_json(&session)["programs"][0]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|track| track["id"] == track_id)
        .unwrap()
        .clone();
    let mut placed = track["arrangementClips"][0].clone();
    placed["clip"]["content"]["effect"]["parameters"][LEVEL_CONTROL.to_string()] = json!({
        "kind": "percent",
        "curve": {"keys": [
            {"beat": 0.0, "value": 0.25, "outSegment": "linear"},
            {"beat": 8.0, "value": 0.75, "outSegment": "linear"},
        ]},
    });
    let place = json!({"trackId": track_id, "placed": placed});
    applied(&mut session, "clip.place", &place);
    assert_eq!(level(&mut session, &mut renderer), ["0.2500"]);
}

fn all_track_id(session: &Session) -> Value {
    let show = show_json(session);
    let all_dim = show["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["name"] == "All Dim")
        .unwrap()["id"]
        .clone();
    show["programs"][0]["tracks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|track| track["groupId"] == all_dim)
        .unwrap()["id"]
        .clone()
}

fn rounded(value: &Value) -> String {
    match value {
        Value::Number(number) => format!("{:.4}", number.as_f64().unwrap()),
        Value::Object(fields) => fields
            .iter()
            .map(|(name, field)| format!("{name}:{}", rounded(field)))
            .collect::<Vec<_>>()
            .join(","),
        other => other.to_string(),
    }
}
