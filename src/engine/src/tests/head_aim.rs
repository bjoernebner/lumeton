//! Aiming a real head: the client names a fixture with pan and tilt in degrees, and the engine
//! sends the bytes with the light open.

use super::common;
use crate::model::Stage;
use crate::session::ConsoleMessageError;

use crate::session::{FrameRenderer, InputSource, Session};
use common::small::{DIMMER, HEAD, HEAD_CHANNELS};
use common::{UI, applied, show_json, show_message_json, small_session};
use serde_json::{Value, json};
use std::time::Instant;
use uuid::Uuid;

/// The head patched at address 300: pan and tilt in 16 bit, the dimmer, red, green and blue.
const MOVED_HEAD_CHANNELS: std::ops::Range<usize> = 299..307;
const CENTER: [u8; 8] = [0x80, 0x00, 0x80, 0x00, 255, 255, 255, 255];
/// Pan +135 of -270 to +270 and tilt +67.5 of -135 to +135 are both three quarters: 0xbfff.
const THREE_QUARTERS: [u8; 8] = [0xbf, 0xff, 0xbf, 0xff, 255, 255, 255, 255];

fn aim(session: &mut Session, fixture_id: Uuid, angles: &Value) -> Result<(), String> {
    aim_from(session, UI, fixture_id, angles)
}

fn aim_from(
    session: &mut Session,
    source: InputSource,
    fixture_id: Uuid,
    angles: &Value,
) -> Result<(), String> {
    let body = json!({ "kind": "headAim", "fixtureId": fixture_id, "angles": angles });
    common::send_from(session, source, &body)
}

fn head_bytes(renderer: &mut FrameRenderer) -> Vec<u8> {
    common::light_now(renderer).bytes()[HEAD_CHANNELS].to_vec()
}

#[test]
fn an_aimed_head_points_at_the_angles_with_its_light_open_until_it_is_let_go() {
    let (mut session, mut renderer) = small_session();
    let before = head_bytes(&mut renderer);

    aim(
        &mut session,
        HEAD,
        &json!({ "panDeg": 135, "tiltDeg": 67.5 }),
    )
    .unwrap();
    assert_eq!(head_bytes(&mut renderer), THREE_QUARTERS);
    assert!(
        !show_message_json(&session)["session"]["dirty"]
            .as_bool()
            .unwrap()
    );

    aim(&mut session, HEAD, &Value::Null).unwrap();
    assert_eq!(head_bytes(&mut renderer), before);
}

#[test]
fn an_aimed_head_follows_its_new_address_and_ends_when_its_fixture_leaves_the_stage() {
    let (mut session, mut renderer) = small_session();
    aim(
        &mut session,
        HEAD,
        &json!({ "panDeg": 135, "tiltDeg": 67.5 }),
    )
    .unwrap();
    let mut stage = show_json(&session)["stages"][0].clone();
    let fixtures = stage["fixtures"].as_array_mut().unwrap();
    let head = fixtures
        .iter_mut()
        .find(|fixture| fixture["id"] == HEAD.to_string())
        .unwrap();
    head["startAddress"]["address"] = json!(300);
    applied(&mut session, "stage.put", &stage);
    assert_eq!(
        common::light_now(&mut renderer).bytes()[MOVED_HEAD_CHANNELS],
        THREE_QUARTERS
    );

    let first = stage["id"].as_str().unwrap().to_string();
    let club = Stage::blank(Uuid::from_u128(0xa1));
    applied(&mut session, "stage.add", &json!(club));
    assert_eq!(
        common::light_now(&mut renderer).bytes()[MOVED_HEAD_CHANNELS],
        [0; 8],
        "the club has no fixtures"
    );
    let back = json!({ "stageId": first });
    applied(&mut session, "session.setActiveStage", &back);
    assert_ne!(
        common::light_now(&mut renderer).bytes()[MOVED_HEAD_CHANNELS],
        THREE_QUARTERS,
        "the aim ended when its fixture left the stage that plays"
    );
}

#[test]
fn an_aim_needs_a_head_on_the_stage_that_reaches_the_angles() {
    let (mut session, _renderer) = small_session();
    assert_eq!(
        aim(&mut session, HEAD, &json!({ "panDeg": 300, "tiltDeg": 0 })),
        Err(ConsoleMessageError::AimOutsideTravel {
            fixture_id: HEAD,
            axis: "pan",
            degrees: 300.0,
            from_deg: -270.0,
            to_deg: 270.0,
        }
        .to_string())
    );
    assert_eq!(
        aim(&mut session, DIMMER, &json!({ "panDeg": 0, "tiltDeg": 0 })),
        Err(ConsoleMessageError::FixtureWithoutHead(DIMMER).to_string())
    );
    let elsewhere = Uuid::from_u128(0x99);
    assert_eq!(
        aim(
            &mut session,
            elsewhere,
            &json!({ "panDeg": 0, "tiltDeg": 0 })
        ),
        Err(ConsoleMessageError::FixtureNotOnStage(elsewhere).to_string())
    );
    assert_eq!(aim(&mut session, elsewhere, &Value::Null), Ok(()));
}

#[test]
fn the_last_aim_points_a_head_and_letting_go_returns_it_to_the_aim_before() {
    let (mut session, mut renderer) = small_session();
    let before = head_bytes(&mut renderer);
    let other = InputSource::LocalClient(2);

    aim(
        &mut session,
        HEAD,
        &json!({ "panDeg": 135, "tiltDeg": 67.5 }),
    )
    .unwrap();
    aim_from(
        &mut session,
        other,
        HEAD,
        &json!({ "panDeg": 0, "tiltDeg": 0 }),
    )
    .unwrap();
    assert_eq!(head_bytes(&mut renderer), CENTER);

    aim_from(&mut session, other, HEAD, &Value::Null).unwrap();
    assert_eq!(head_bytes(&mut renderer), THREE_QUARTERS);

    aim_from(
        &mut session,
        other,
        HEAD,
        &json!({ "panDeg": 0, "tiltDeg": 0 }),
    )
    .unwrap();
    session.end_input(other, Instant::now());
    assert_eq!(
        head_bytes(&mut renderer),
        THREE_QUARTERS,
        "a source that leaves lets go of its own aims only"
    );

    session.end_input(UI, Instant::now());
    assert_eq!(head_bytes(&mut renderer), before);
}
