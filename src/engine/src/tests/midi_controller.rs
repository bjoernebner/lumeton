//! What the session does with a MIDI controller and its profile: pads, faders, the bank, the shift
//! key and the LEDs. The tests in `midi/` cover profiles and messages.

use super::common;
use crate::model::ShowEdit;

use crate::midi::{MidiInput, MidiMessage};
use crate::model::{AddedClip, ClipPlace, GroupType, NewClipContent};
use crate::prefs::Prefs;
use crate::session::Reply;
use crate::session::{
    ConsoleMessageError, FrameRenderer, MidiHandled, Session, SessionStart, publishes_show,
};
use common::lines_of;
use common::session_start;
use common::small::{AIM, LEVEL, TINT};
use common::{
    UI, applied, command, console_message, live_json, live_json_at, session_with, show_json,
    show_message_json, small_show,
};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use uuid::Uuid;

fn pads() -> MidiInput {
    MidiInput::Port {
        name: "Pads".into(),
    }
}

fn note(number: u8) -> Value {
    json!({"kind": "note", "channel": 1, "number": number})
}

fn cc(number: u8) -> Value {
    json!({"kind": "controlChange", "channel": 1, "number": number})
}

fn mapping(control: Value, target: Value) -> Value {
    json!({"control": control, "target": target})
}

/// Pads 0 to 3 are columns 1 and 2 of rows 1 and 2. For column 1 note 64 is Mute, 65 Blind, 72 Solo
/// and CC 48 the blend. Notes 98 and 99 move the bank right and left, 70 locks, 71 taps the tempo,
/// 73 is Blackout, 74 and 75 nudge the beat. With shift (note 122) pad 0 flashes. LEDs: 1 empty, 3 clip, 5 playing; Mute 11,
/// Solo 12, Blind 13, Blackout 14, lock 15.
fn profile_text() -> String {
    let pad = |column: u8, row: u8, launch: &str| json!({"kind": "pad", "column": column, "row": row, "launch": launch});
    let profile = json!({
        "formatVersion": 1,
        "shift": note(122),
        "leds": {
            "kind": "velocity",
            "pads": {"empty": 1, "clip": 3, "playing": 5},
            "keys": {"mute": 11, "solo": 12, "blind": 13, "blackout": 14, "lock": 15},
        },
        "mappings": [
            mapping(note(0), pad(1, 1, "start")),
            mapping(note(1), pad(2, 1, "start")),
            mapping(note(2), pad(1, 2, "start")),
            mapping(note(3), pad(2, 2, "start")),
            mapping(note(64), json!({"kind": "mute", "column": 1})),
            mapping(note(65), json!({"kind": "blind", "column": 1})),
            mapping(cc(48), json!({"kind": "blend", "column": 1})),
            mapping(note(98), json!({"kind": "bankRight"})),
            mapping(note(99), json!({"kind": "bankLeft"})),
            mapping(note(70), json!({"kind": "lock"})),
            mapping(note(71), json!({"kind": "tap"})),
            mapping(note(72), json!({"kind": "solo", "column": 1})),
            mapping(note(73), json!({"kind": "blackout"})),
            mapping(note(74), json!({"kind": "nudgeBack"})),
            mapping(note(75), json!({"kind": "nudgeAhead"})),
        ],
        "shiftMappings": [mapping(note(0), pad(1, 1, "flash"))],
    });
    serde_json::to_string_pretty(&profile).unwrap()
}

/// The small show with a perform clip in rows 0 and 1 of every track, and the controller connected.
/// Returns the ids of the tracks too, in the order of the program.
fn session_with_controller() -> (Session, FrameRenderer, Vec<String>) {
    let mut show = small_show();
    let tracks: Vec<(Uuid, GroupType)> = show.programs()[0]
        .tracks
        .iter()
        .map(|track| {
            let group = show
                .groups()
                .iter()
                .find(|group| group.id == track.group_id);
            (track.id, group.unwrap().group_type())
        })
        .collect();
    let mut clip = 0x900_u128;
    for (track_id, group_type) in &tracks {
        for row in [0, 1] {
            let content = match group_type {
                GroupType::Dim => NewClipContent::Effect(LEVEL),
                GroupType::Color => NewClipContent::Effect(TINT),
                GroupType::Motion => NewClipContent::Effect(AIM),
                GroupType::Scene | GroupType::Generic => NewClipContent::Scene {},
            };
            clip += 1;
            show = show
                .edited(ShowEdit::AddClip {
                    track_id: *track_id,
                    clip: AddedClip {
                        clip_id: Uuid::from_u128(clip),
                        place: ClipPlace::Row(row),
                        length: 4.0,
                        content,
                    },
                })
                .unwrap();
        }
    }
    let (mut session, renderer) = session_with(show);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Pads.lumctrl");
    std::fs::write(&path, profile_text()).unwrap();
    let imported = applied(
        &mut session,
        "library.importFile",
        &json!({"kind": "controllerProfile", "path": path}),
    );
    let profile_id = imported.library_entry_id.unwrap();
    applied(
        &mut session,
        "prefs.put",
        &json!({
            "tickHz": 44.0,
            "lightAheadMs": 30,
            "dmxOutputs": [],
            "programControl": {"input": null, "channels": {"kind": "omni"}},
            "tempo": "markers",
            "controllers": [{"input": {"kind": "port", "name": "Pads"}, "profileId": profile_id}],
            "remoteAccess": false
        }),
    );
    session.follow_connected_inputs(|input| *input == pads(), Instant::now());
    let tracks = tracks.iter().map(|(id, _)| id.to_string()).collect();
    (session, renderer, tracks)
}

fn send(session: &mut Session, bytes: &[u8]) -> MidiHandled {
    let message = MidiMessage::parse(bytes).unwrap();
    session.handle_midi(&pads(), message, Instant::now())
}

fn down(session: &mut Session, number: u8) -> MidiHandled {
    send(session, &[0x90, number, 100])
}

fn up(session: &mut Session, number: u8) -> MidiHandled {
    send(session, &[0x80, number, 0])
}

/// Each with its row.
fn performs(live: &Value) -> Vec<(String, u64)> {
    live["performs"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|view| Some((view["trackId"].as_str()?.to_owned(), view["row"].as_u64()?)))
        .collect()
}

fn group_of(session: &Session, track_index: usize) -> Value {
    let show = show_json(session);
    let group_id = show["programs"][0]["tracks"][track_index]["groupId"].clone();
    show["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["id"] == group_id)
        .unwrap()
        .clone()
}

fn switch_to_an_empty_program(session: &mut Session) {
    let program_id = Uuid::from_u128(0x5b0);
    common::put_empty_program(session, program_id);
    let choose = json!({"programId": program_id});
    applied(session, "session.setActiveProgram", &choose);
}

#[test]
fn a_pad_launches_the_place_of_the_bank_and_a_flash_ends_when_its_key_comes_up() {
    let (mut session, mut renderer, tracks) = session_with_controller();
    down(&mut session, 3);
    up(&mut session, 3);
    let live = live_json(&mut session, &mut renderer);
    assert_eq!(performs(&live), [(tracks[1].clone(), 1)], "column 2, row 2");

    // The flash ends when the pad comes up, even if the shift key went up first.
    down(&mut session, 122);
    down(&mut session, 0);
    up(&mut session, 122);
    let live = live_json(&mut session, &mut renderer);
    assert!(performs(&live).contains(&(tracks[0].clone(), 0)));
    up(&mut session, 0);
    let live = live_json(&mut session, &mut renderer);
    assert!(!performs(&live).contains(&(tracks[0].clone(), 0)));

    // One step to the right, so pad 0 is column 2.
    down(&mut session, 98);
    down(&mut session, 0);
    let live = live_json(&mut session, &mut renderer);
    assert!(performs(&live).contains(&(tracks[1].clone(), 0)));
}

#[test]
fn the_mini_grid_sets_the_bank_inside_the_show_as_live_state_without_an_undo_step() {
    let (mut session, mut renderer, tracks) = session_with_controller();
    let set_bank = |session: &mut Session, column: usize, row: usize| {
        let body = json!({"kind": "bank", "column": column, "row": row});
        session
            .respond(UI, &console_message(&body.to_string()))
            .reply
    };
    let reply = set_bank(&mut session, 2, 0);
    assert!(matches!(reply, Reply::None), "{reply:?}");
    assert_eq!(
        live_json(&mut session, &mut renderer)["bank"],
        json!({"column": 2, "row": 0, "columns": 2, "rows": 2})
    );
    down(&mut session, 0);
    let live = live_json(&mut session, &mut renderer);
    assert!(performs(&live).contains(&(tracks[2].clone(), 0)));

    // The bank stays inside the show.
    set_bank(&mut session, 99, 99);
    assert_eq!(
        live_json(&mut session, &mut renderer)["bank"],
        json!({"column": tracks.len() - 2, "row": 0, "columns": 2, "rows": 2})
    );
    // The left key leaves the edge by one column.
    down(&mut session, 99);
    let bank = live_json(&mut session, &mut renderer)["bank"].clone();
    assert_eq!(bank["column"], tracks.len() - 3);
    assert!(!session.dirty());

    // Without a connected controller there is no bank.
    session.follow_connected_inputs(|_| false, Instant::now());
    assert!(live_json(&mut session, &mut renderer)["bank"].is_null());
    let Reply::Error { message } = set_bank(&mut session, 0, 0) else {
        panic!("a bank without a controller is refused");
    };
    assert_eq!(
        message,
        ConsoleMessageError::BankWithoutController.to_string()
    );
}

#[test]
fn a_fader_moves_the_blend_once_it_picks_up_and_its_quiet_end_is_one_undo_step() {
    let (mut session, mut renderer, _tracks) = session_with_controller();
    let blend_live = |session: &mut Session, renderer: &mut FrameRenderer| {
        let group_id = group_of(session, 0)["id"].clone();
        let live = live_json(session, renderer);
        let groups = live["mixer"]["groups"].as_array().unwrap().clone();
        let group = groups
            .into_iter()
            .find(|group| group["groupId"] == group_id);
        group.unwrap()["blend"].as_f64().unwrap()
    };
    // The blend stands at 100 %, so a fader at 50 % does nothing until it reaches the top.
    let response = send(&mut session, &[0xB0, 48, 64]);
    assert!(!response.controller_fader_moved);
    assert_eq!(blend_live(&mut session, &mut renderer), 1.0);
    let response = send(&mut session, &[0xB0, 48, 127]);
    assert!(response.controller_fader_moved);
    send(&mut session, &[0xB0, 48, 0]);
    assert_eq!(blend_live(&mut session, &mut renderer), 0.0);
    assert_eq!(
        group_of(&session, 0)["content"]["mix"]["blend"],
        1.0,
        "the show takes it at the end"
    );

    assert!(publishes_show(
        &session.end_controller_gesture(&pads(), Instant::now())
    ));
    assert_eq!(group_of(&session, 0)["content"]["mix"]["blend"], 0.0);
    applied(&mut session, "session.undo", &json!({}));
    assert_eq!(group_of(&session, 0)["content"]["mix"]["blend"], 1.0);
}

/// By the number of the note.
fn leds_at(session: &Session, at: Instant) -> Vec<(u64, u8)> {
    let feedback = session.controller_feedback(at);
    assert_eq!(feedback.len(), 1);
    assert_eq!(*feedback[0].input, pads());
    feedback[0]
        .leds
        .iter()
        .map(|led| {
            let control = serde_json::to_value(led.address).unwrap();
            (control["number"].as_u64().unwrap(), led.value.value())
        })
        .collect()
}

fn leds(session: &Session) -> Vec<(u64, u8)> {
    leds_at(session, Instant::now())
}

/// Notes 0 to 3.
fn pad_leds(session: &Session, at: Instant) -> Vec<u8> {
    leds_at(session, at)
        .into_iter()
        .filter(|(number, _)| *number < 4)
        .map(|(_, value)| value)
        .collect()
}

#[test]
fn a_key_led_gets_the_value_of_its_own_target_while_that_is_on_and_0_while_it_is_off() {
    let (mut session, mut renderer, _tracks) = session_with_controller();
    assert_eq!(
        leds(&session),
        [
            (0, 3),
            (1, 3),
            (2, 3),
            (3, 3),
            (64, 0),
            (65, 0),
            (70, 0),
            (72, 0),
            (73, 0)
        ]
    );
    for key in [64, 65, 70, 72, 73] {
        down(&mut session, key);
    }
    assert_eq!(
        &leds(&session)[4..],
        [(64, 11), (65, 13), (70, 15), (72, 12), (73, 14)]
    );
    assert_eq!(group_of(&session, 0)["muted"], true);
    let blind = |session: &mut Session, renderer: &mut FrameRenderer| {
        live_json(session, renderer)["blindGroupIds"].clone()
    };
    assert_eq!(
        blind(&mut session, &mut renderer),
        json!([group_of(&session, 0)["id"]])
    );
    // The lock holds mouse and keyboard, but not MIDI.
    down(&mut session, 1);
    assert_eq!(pad_leds(&session, Instant::now()), [3, 5, 3, 3]);
    for key in [64, 65, 72, 73] {
        down(&mut session, key);
    }
    assert_eq!(group_of(&session, 0)["muted"], false);
    assert_eq!(blind(&mut session, &mut renderer), json!([]));
    assert_eq!(
        &leds(&session)[4..],
        [(64, 0), (65, 0), (70, 15), (72, 0), (73, 0)]
    );
}

#[test]
fn a_pad_led_shows_an_empty_place_a_clip_and_what_plays_or_waits_wherever_the_bank_stands() {
    let (mut session, mut renderer, tracks) = session_with_controller();
    let start = Instant::now();
    // Half a beat at 120 bpm, too late to count for the last beat, and a bit later.
    let (press, look) = (
        start + Duration::from_millis(250),
        start + Duration::from_millis(300),
    );
    assert_eq!(
        pad_leds(&session, start),
        [3, 3, 3, 3],
        "every place has a clip"
    );

    // The first pad starts the transport and plays at once; the next one waits for the beat and
    // already shows as playing.
    session.handle_midi(&pads(), MidiMessage::parse(&[0x90, 0, 100]).unwrap(), start);
    session.handle_midi(&pads(), MidiMessage::parse(&[0x90, 3, 100]).unwrap(), press);
    let live = live_json_at(&mut session, &mut renderer, look);
    let waiting = live["performs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|view| view["trackId"] == tracks[1].as_str())
        .unwrap()["waiting"]
        .clone();
    assert_eq!(waiting, json!({"kind": "launch", "row": 1}));
    assert_eq!(pad_leds(&session, look), [5, 3, 3, 5]);

    // One step to the right: the pads show columns 2 and 3.
    down(&mut session, 98);
    assert_eq!(pad_leds(&session, look), [3, 3, 5, 3]);

    // The clip under pad 1 goes, then a new one takes its place.
    let mut program = show_json(&session)["programs"][0].clone();
    let removed = program["tracks"][2]["performClips"][0].take();
    applied(&mut session, "program.put", &program);
    assert_eq!(pad_leds(&session, look), [3, 1, 5, 3]);
    let content = &removed["clip"]["content"];
    let content = match content.get("effect") {
        Some(effect) => json!({"effect": effect["effectId"]}),
        None => json!({"scene": {}}),
    };
    applied(
        &mut session,
        "clip.add",
        &json!({
            "trackId": tracks[2],
            "clip": {"clipId": Uuid::from_u128(0x9ff), "place": {"row": 0}, "length": 4.0, "content": content},
        }),
    );
    assert_eq!(pad_leds(&session, look), [3, 3, 5, 3]);

    switch_to_an_empty_program(&mut session);
    assert_eq!(pad_leds(&session, look), [1, 1, 1, 1]);
}

#[test]
fn a_controller_that_goes_away_lets_go_of_its_flash() {
    let (mut session, mut renderer, tracks) = session_with_controller();
    down(&mut session, 122);
    down(&mut session, 0);
    let live = live_json(&mut session, &mut renderer);
    assert!(performs(&live).contains(&(tracks[0].clone(), 0)));

    session.follow_connected_inputs(|_| false, Instant::now());
    let live = live_json(&mut session, &mut renderer);
    assert!(!performs(&live).contains(&(tracks[0].clone(), 0)));
    assert!(session.controller_feedback(Instant::now()).is_empty());
}

#[test]
fn a_flash_key_that_comes_up_after_a_program_change_writes_no_line_for_the_log() {
    let (mut session, _renderer, _tracks) = session_with_controller();
    down(&mut session, 122);
    down(&mut session, 0);
    switch_to_an_empty_program(&mut session);
    assert_eq!(
        lines_of(&up(&mut session, 0).messages),
        Vec::<String>::new()
    );
}

#[test]
fn the_tap_key_taps_the_tempo_only_while_the_tempo_comes_from_tap() {
    let (mut session, mut renderer, _tracks) = session_with_controller();
    let start = Instant::now();
    let four_taps = |session: &mut Session| {
        let taps = (0..4).map(|tap| {
            let message = MidiMessage::parse(&[0x90, 71, 100]).unwrap();
            session.handle_midi(&pads(), message, start + Duration::from_millis(400 * tap))
        });
        taps.flat_map(|response| lines_of(&response.messages))
            .collect::<Vec<_>>()
    };
    // With the program's tempo each tap is refused.
    let refused = four_taps(&mut session);
    assert_eq!(refused.len(), 4);
    assert!(
        refused[0].contains("only while the tempo comes from tap"),
        "{refused:?}"
    );
    assert_eq!(live_json(&mut session, &mut renderer)["bpm"], 120.0);
    // With the tempo from tap the fourth tap sets it, and the program keeps its own.
    let mut prefs = show_message_json(&session)["session"]["prefs"].clone();
    prefs["tempo"] = json!("tap");
    applied(&mut session, "prefs.put", &prefs);
    assert!(four_taps(&mut session).is_empty());
    assert_eq!(live_json(&mut session, &mut renderer)["bpm"], 150.0);
    assert_eq!(
        show_json(&session)["programs"][0]["markers"][0]["bpm"],
        120.0
    );
}

#[test]
fn a_nudge_key_bends_the_beat_until_it_comes_up() {
    let (mut session, mut renderer, _tracks) = session_with_controller();
    let mut prefs = show_message_json(&session)["session"]["prefs"].clone();
    prefs["tempo"] = json!("tap");
    prefs["lightAheadMs"] = json!(0);
    applied(&mut session, "prefs.put", &prefs);
    let start = Instant::now();
    let at = |millis| start + Duration::from_millis(millis);
    let send = |session: &mut Session, bytes: [u8; 3], now| {
        session.handle_midi(&pads(), MidiMessage::parse(&bytes).unwrap(), now);
    };
    let play = r#"{"formatVersion":1,"type":"console","body":{"kind":"play"}}"#;
    session.respond_at(UI, play, start);
    let mut assert_beat = |session: &mut Session, now, beat: f64| {
        let shown = live_json_at(session, &mut renderer, now)["tempoBeat"].clone();
        assert!((shown.as_f64().unwrap() - beat).abs() < 1e-6, "{shown}");
    };
    let mut beat = 0.0;
    // (second of the press, key, beats in the second it is held at 120 bpm)
    for (second, key, beats) in [(0, 74, 1.8), (2, 75, 2.2)] {
        send(&mut session, [0x90, key, 100], at(second * 1_000));
        beat += beats;
        assert_beat(&mut session, at(second * 1_000 + 1_000), beat);
        send(&mut session, [0x80, key, 0], at(second * 1_000 + 1_000));
        beat += 2.0;
        assert_beat(&mut session, at(second * 1_000 + 2_000), beat);
    }
}

#[test]
fn a_controller_without_its_profile_at_the_start_tells_the_first_client_once() {
    let unknown = Uuid::from_u128(0x404);
    let mut prefs = serde_json::to_value(Prefs::default()).unwrap();
    prefs["controllers"] =
        json!([{"input": {"kind": "port", "name": "Pads"}, "profileId": unknown}]);
    let start = SessionStart {
        prefs: serde_json::from_value(prefs).unwrap(),
        ..session_start()
    };
    let (mut session, _renderer) = Session::new(start).unwrap();
    // The host follows the MIDI inputs before any client joins.
    session.follow_connected_inputs(|_| false, Instant::now());
    // The show message names the profile too, so only errors count.
    let names_the_profile = |messages: &[String]| {
        messages.iter().any(|message| {
            message.contains(r#""type":"error""#) && message.contains(&unknown.to_string())
        })
    };
    assert!(names_the_profile(&session.greeting_messages()));
    assert!(!names_the_profile(&session.greeting_messages()));
    let listed = session.respond(UI, &command("library.list", "{}"));
    assert!(!names_the_profile(&listed.news.lines));
}
