//! Messages the protocol cannot read are rejected with a reason and change nothing.

use super::common;

use crate::session::Reply;
use common::{UI, command, console_message, small_session};

/// A command is rejected by an ack with its request id, anything else by an error.
enum Rejection {
    Ack,
    Error,
}

#[test]
fn a_message_the_protocol_cannot_read_is_rejected_with_the_reason_and_changes_nothing() {
    let (mut session, mut renderer) = small_session();
    let show_before = session.show_message();
    let light_before = common::light_now(&mut renderer).bytes().to_vec();
    assert_eq!(light_before[0], 255, "the dimmer of the small show plays");

    for (case, message, rejection, reason) in [
        (
            "an unknown op",
            command("show.explode", "{}"),
            Rejection::Ack,
            "op: unknown variant `show.explode`",
        ),
        (
            "an unknown control",
            console_message(r#"{"kind":"explode"}"#),
            Rejection::Error,
            "unknown variant `explode`",
        ),
        (
            "a body field the op does not know",
            command("session.undo", r#"{"steps":2}"#),
            Rejection::Ack,
            "body.steps: unknown field `steps`",
        ),
        (
            "another wire version",
            r#"{"formatVersion":2,"type":"console","body":{"kind":"play"}}"#.to_string(),
            Rejection::Error,
            "format version 2 is of another Lumeton",
        ),
        ("not JSON", "{".to_string(), Rejection::Error, "no JSON"),
        (
            "a master dim above 1",
            console_message(r#"{"kind":"masterDim","value":1.5}"#),
            Rejection::Error,
            "outside its range",
        ),
        (
            "a master hue beyond half a turn",
            console_message(r#"{"kind":"masterHue","value":-0.6}"#),
            Rejection::Error,
            "outside its range",
        ),
    ] {
        let response = session.respond(UI, &message);
        let said = match (&response.reply, rejection) {
            (Reply::Ack(ack), Rejection::Ack) => {
                assert!(!ack.ok, "{case}");
                assert!(message.contains(&format!(r#""requestId":"{}""#, ack.request_id)));
                ack.error.clone().unwrap()
            }
            (Reply::Error { message }, Rejection::Error) => message.clone(),
            (other, _) => panic!("{case}: {other:?}"),
        };
        assert!(said.contains(reason), "{case}: {said}");
        assert!(!response.news.show, "{case}");
        assert_eq!(session.show_message(), show_before, "{case}");
        assert!(!session.dirty(), "{case}");
        assert!(!session.playhead().playing, "{case}");
        let light = common::light_now(&mut renderer).bytes().to_vec();
        assert_eq!(light, light_before, "{case}");
    }
}
