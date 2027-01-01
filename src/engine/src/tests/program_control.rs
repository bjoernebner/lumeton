//! What the session does with the program control: a program change, Start, Stop, a position
//! and Continue over MIDI. The tests in `session/program_control.rs` cover what a message means.

use super::common;
use super::common::{console_message, put_empty_program, small_session};
use super::perform_launch::session_with_pads;

use crate::midi::{MidiInput, MidiMessage};
use crate::session::{FrameRenderer, InputSource, MidiHandled, Session, publishes_show};
use common::{applied, lines_of, live_json_at, show_message_json, small};
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use uuid::Uuid;

const SECOND_PROGRAM: Uuid = Uuid::from_u128(0x5c_0002);

fn loop_midi() -> MidiInput {
    MidiInput::Port {
        name: "loopMIDI Port".into(),
    }
}

/// The program control listens on channel 1 of `loopMIDI Port`; the tempo comes from the markers.
fn session_with_two_programs() -> (Session, FrameRenderer) {
    let (mut session, renderer) = small_session();
    put_empty_program(&mut session, SECOND_PROGRAM);
    listen(&mut session, "markers");
    (session, renderer)
}

fn listen(session: &mut Session, tempo: &str) {
    applied(
        session,
        "prefs.put",
        &json!({
            "tickHz": 44.0,
            "lightAheadMs": 30,
            "dmxOutputs": [],
            "programControl": {
                "input": {"kind": "port", "name": "loopMIDI Port"},
                "channels": {"kind": "one", "channel": 1}
            },
            "tempo": tempo,
            "controllers": [],
            "remoteAccess": false
        }),
    );
}

fn receive(session: &mut Session, bytes: &[u8], at: Instant) -> MidiHandled {
    let message = MidiMessage::parse(bytes).unwrap();
    session.handle_midi(&loop_midi(), message, at)
}

/// The action in the Log line, with the input and the channel.
fn action(response: &MidiHandled) -> Value {
    let lines = lines_of(&response.messages);
    assert_eq!(lines.len(), 1);
    let line: Value = serde_json::from_str(&lines[0]).unwrap();
    assert_eq!(line["type"], "programControl");
    assert_eq!(
        line["input"],
        json!({"kind": "port", "name": "loopMIDI Port"})
    );
    let channel = match line["action"]["kind"].as_str() {
        Some("start" | "continue" | "stop") => Value::Null,
        _ => json!(1),
    };
    assert_eq!(line["channel"], channel);
    line["action"].clone()
}

fn active_program(session: &Session) -> String {
    show_message_json(session)["session"]["activeProgramId"]
        .as_str()
        .unwrap()
        .to_string()
}

/// The beat, and whether the transport plays.
fn transport_at(session: &mut Session, renderer: &mut FrameRenderer, at: Instant) -> (f64, bool) {
    let live = live_json_at(session, renderer, at);
    (
        live["seconds"].as_f64().unwrap(),
        live["playing"].as_bool().unwrap(),
    )
}

#[test]
fn a_program_change_starts_its_program_from_bar_one_and_again_while_that_program_plays() {
    let (mut session, mut renderer) = session_with_two_programs();
    let start = Instant::now();
    // Program change 2, 1 on the cable, names the second program and starts the stopped transport.
    let response = receive(&mut session, &[0xC0, 1], start);
    assert_eq!(
        action(&response),
        json!({"kind": "programChange", "midiProgram": 2, "programId": SECOND_PROGRAM.to_string()})
    );
    assert!(publishes_show(&response.messages));
    assert_eq!(active_program(&session), SECOND_PROGRAM.to_string());
    assert_eq!(
        transport_at(&mut session, &mut renderer, start + Duration::from_secs(2)),
        (2.0, true)
    );
    // Program change 1 while the second program plays starts the first one at once.
    let later = start + Duration::from_secs(3);
    receive(&mut session, &[0xC0, 0], later);
    assert_eq!(active_program(&session), small::PROGRAM.to_string());
    assert_eq!(
        transport_at(&mut session, &mut renderer, later),
        (0.0, true)
    );
    // The number of the program that plays starts it again.
    let again = later + Duration::from_secs(4);
    receive(&mut session, &[0xC0, 0], again);
    assert_eq!(
        transport_at(&mut session, &mut renderer, again),
        (0.0, true)
    );
}

#[test]
fn a_program_change_past_the_program_list_changes_nothing_and_says_why() {
    let (mut session, mut renderer) = session_with_two_programs();
    let start = Instant::now();
    receive(&mut session, &[0xFA], start);
    let later = start + Duration::from_secs(1);
    let response = receive(&mut session, &[0xC0, 6], later);
    assert_eq!(
        action(&response),
        json!({"kind": "noProgramForMidiProgram", "midiProgram": 7, "programCount": 2})
    );
    assert!(!publishes_show(&response.messages));
    assert_eq!(active_program(&session), small::PROGRAM.to_string());
    assert_eq!(
        transport_at(&mut session, &mut renderer, later),
        (1.0, true)
    );
}

#[test]
fn start_plays_the_active_program_from_bar_one_and_stop_acts_like_the_stop_key() {
    let (mut session, mut renderer) = session_with_two_programs();
    let start = Instant::now();
    let response = receive(&mut session, &[0xFA], start);
    assert_eq!(
        action(&response),
        json!({"kind": "start", "programId": small::PROGRAM.to_string()})
    );
    assert!(!publishes_show(&response.messages));
    let later = start + Duration::from_secs(5);
    receive(&mut session, &[0xFA], later);
    assert_eq!(
        transport_at(&mut session, &mut renderer, later),
        (0.0, true)
    );
    let response = receive(&mut session, &[0xFC], later + Duration::from_secs(1));
    assert_eq!(action(&response), json!({"kind": "stop"}));
    assert_eq!(
        transport_at(&mut session, &mut renderer, later + Duration::from_secs(2)),
        (0.0, false)
    );
}

/// Bar 17 is 64 beats or 256 sixteenths in.
const BAR_17: [u8; 3] = [0xF2, 0x00, 0x02];

#[test]
fn a_position_moves_the_playhead_and_continue_plays_from_there_until_the_daw_jumps() {
    for tempo in ["markers", "midiClock", "tap", "link"] {
        let (mut session, mut renderer) = session_with_two_programs();
        listen(&mut session, tempo);
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let response = receive(&mut session, &BAR_17, start);
        assert_eq!(lines_of(&response.messages), [""; 0]);
        // At 120 bpm bar 17 begins after 32 s.
        assert_eq!(
            transport_at(&mut session, &mut renderer, at(500)),
            (32.0, false),
            "{tempo}"
        );
        let response = receive(&mut session, &[0xFB], at(1_000));
        assert_eq!(
            action(&response),
            json!({"kind": "continue", "programId": small::PROGRAM.to_string(), "bar": 17})
        );
        assert_eq!(
            transport_at(&mut session, &mut renderer, at(1_500)),
            (32.5, true),
            "{tempo}"
        );
        // A loop: the program goes back at once, and Continue finds it playing.
        receive(&mut session, &BAR_17, at(1_700));
        let response = receive(&mut session, &[0xFB], at(1_700));
        assert_eq!(lines_of(&response.messages), [""; 0]);
        assert_eq!(
            transport_at(&mut session, &mut renderer, at(2_200)),
            (32.5, true),
            "{tempo}"
        );
    }
}

#[test]
fn a_continue_without_a_position_goes_on_where_stop_came_unless_the_playhead_was_moved() {
    // (what comes between Stop and Continue, the program second and bar from which it goes on)
    let seek = console_message(r#"{"kind":"seek","beat":64.0}"#);
    let stop_key = console_message(r#"{"kind":"stop"}"#);
    for tempo in ["markers", "midiClock"] {
        for (between, console, midi, seconds, bar) in [
            ("nothing", None, None, 3.0, 2),
            ("a second Stop", None, Some(&[0xFC][..]), 3.0, 2),
            ("a position", None, Some(&BAR_17[..]), 32.0, 17),
            ("a seek", Some(&seek), None, 32.0, 17),
            ("the Stop key", Some(&stop_key), None, 0.0, 1),
        ] {
            let name = format!("{tempo}, {between}");
            let (mut session, mut renderer) = session_with_two_programs();
            listen(&mut session, tempo);
            let start = Instant::now();
            let at = |millis| start + Duration::from_millis(millis);
            receive(&mut session, &[0xFA], start);
            receive(&mut session, &[0xFC], at(3_000));
            assert_eq!(
                transport_at(&mut session, &mut renderer, at(3_500)),
                (0.0, false),
                "{name}"
            );
            if let Some(message) = console {
                session.respond_at(InputSource::LocalClient(1), message, at(4_000));
            }
            if let Some(bytes) = midi {
                receive(&mut session, bytes, at(4_000));
            }
            let response = receive(&mut session, &[0xFB], at(5_000));
            assert_eq!(action(&response)["bar"], bar, "{name}");
            assert_eq!(
                transport_at(&mut session, &mut renderer, at(5_500)),
                (seconds + 0.5, true),
                "{name}"
            );
        }
    }
}

#[test]
fn pads_play_on_while_the_daw_loops() {
    for tempo in ["markers", "midiClock"] {
        let (mut session, mut renderer, dim, _) = session_with_pads();
        listen(&mut session, tempo);
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        receive(&mut session, &[0xFA], start);
        let launch = console_message(&format!(
            r#"{{"kind":"performLaunch","trackId":"{dim}","row":2,"flash":false}}"#
        ));
        session.respond_at(InputSource::LocalClient(1), &launch, start);
        // Beat 3 of the clip, which is 4 beats long.
        for bytes in [&BAR_17[..], &[0xFB]] {
            receive(&mut session, bytes, at(1_500));
        }
        let live = live_json_at(&mut session, &mut renderer, at(1_750));
        let pad = &live["performs"][0];
        assert_eq!(pad["trackId"], dim, "{tempo}");
        assert_eq!(pad["row"], 2, "{tempo}");
        assert_eq!(pad["clipBeat"], 3.5, "{tempo}");
        assert_eq!(live["beat"], 64.5, "{tempo}");
    }
}
