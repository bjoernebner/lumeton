//! Which stage the show plays on: a new, copied or imported stage is chosen, and nothing switches
//! it while the show plays, not even an undo. The playhead stays where it stands.

use super::common::{
    UI, active_stage, applied, console_message, put_empty_program, rejected, session_with,
    show_message_json, show_of, small_show, with_blank_stage,
};
use crate::model::Stage;
use crate::session::{Session, SessionError};
use serde_json::json;
use uuid::Uuid;

const SECOND: Uuid = Uuid::from_u128(0xb2);
const CLUB: Uuid = Uuid::from_u128(0xa1);

fn session_with_two_stages() -> Session {
    session_with(with_blank_stage(small_show(), SECOND)).0
}

fn stage_ids(session: &Session) -> Vec<Uuid> {
    show_of(session)
        .stages()
        .iter()
        .map(|stage| stage.id)
        .collect()
}

fn add_the_club(session: &mut Session) {
    applied(session, "stage.add", &json!(Stage::blank(CLUB)));
}

fn play(session: &mut Session) {
    session.respond(UI, &console_message(r#"{"kind":"play"}"#));
    assert!(session.playhead().playing);
}

fn stop(session: &mut Session) {
    session.respond(UI, &console_message(r#"{"kind":"stop"}"#));
}

#[test]
fn another_stage_leaves_the_playhead_where_it_stands() {
    let mut session = session_with_two_stages();
    session.respond(UI, &console_message(r#"{"kind":"seek","beat":4}"#));
    let choice = json!({ "stageId": SECOND });
    applied(&mut session, "session.setActiveStage", &choice);
    assert_eq!(active_stage(&session).id, SECOND);
    assert_eq!(session.playhead().beat, 4.0);
}

#[test]
fn an_undo_that_removes_the_playing_stage_waits_for_stop_and_then_plays_the_one_before_it() {
    let mut session = session_with_two_stages();
    let first = active_stage(&session).id;
    add_the_club(&mut session);
    let copy = Uuid::from_u128(0xc0);
    let duplicate = json!({ "id": first, "copyId": copy });
    applied(&mut session, "stage.duplicate", &duplicate);
    assert_eq!(stage_ids(&session), [first, copy, SECOND, CLUB]);

    play(&mut session);
    assert_eq!(
        rejected(&mut session, "session.undo", &json!({})),
        SessionError::StageChangeWhilePlaying.to_string()
    );
    assert_eq!(stage_ids(&session).len(), 4, "the copy stays");
    assert_eq!(active_stage(&session).id, copy);
    assert!(session.playhead().playing);

    stop(&mut session);
    applied(&mut session, "session.undo", &json!({}));
    assert_eq!(active_stage(&session).id, CLUB, "it played before the copy");
    applied(&mut session, "session.undo", &json!({}));
    assert_eq!(
        active_stage(&session).id,
        first,
        "it played before the club"
    );
}

#[test]
fn a_redo_that_removes_the_playing_stage_waits_for_stop() {
    let mut session = session_with_two_stages();
    add_the_club(&mut session);
    applied(&mut session, "stage.remove", &json!({ "id": CLUB }));
    // The last stage is the neighbor that takes over when the one after it goes.
    assert_eq!(active_stage(&session).id, SECOND);
    applied(&mut session, "session.undo", &json!({}));
    let choose = json!({ "stageId": CLUB });
    applied(&mut session, "session.setActiveStage", &choose);

    play(&mut session);
    assert_eq!(
        rejected(&mut session, "session.redo", &json!({})),
        SessionError::StageChangeWhilePlaying.to_string()
    );
    assert_eq!(active_stage(&session).id, CLUB);

    stop(&mut session);
    applied(&mut session, "session.redo", &json!({}));
    assert_eq!(active_stage(&session).id, SECOND);
}

#[test]
fn an_undo_that_removes_the_playing_program_waits_for_stop() {
    let mut session = session_with_two_stages();
    let active_program =
        |session: &Session| show_message_json(session)["session"]["activeProgramId"].clone();
    let added = Uuid::from_u128(0xe1);
    put_empty_program(&mut session, added);
    let choose = json!({ "programId": added });
    applied(&mut session, "session.setActiveProgram", &choose);

    play(&mut session);
    assert_eq!(
        rejected(&mut session, "session.undo", &json!({})),
        SessionError::ProgramSwitchWhilePlaying.to_string()
    );
    assert_eq!(active_program(&session), json!(added));

    stop(&mut session);
    applied(&mut session, "session.undo", &json!({}));
    assert_ne!(active_program(&session), json!(added));
}
