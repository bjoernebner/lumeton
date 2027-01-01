//! Checking a fixture works on a dark stage: an aimed head goes out despite Blackout and a Master
//! Dim at zero.

use super::common;

use crate::session::{FrameRenderer, Session};
use common::small::{HEAD, HEAD_CHANNELS};
use common::{first_universe, light_now, live_json, small_session};
use serde_json::Value;

fn send(session: &mut Session, body: &str) {
    common::send(session, &serde_json::from_str(body).unwrap()).unwrap();
}

fn darken(session: &mut Session) {
    send(session, r#"{"kind":"masterDim","value":0}"#);
    send(session, r#"{"kind":"blackout","on":true}"#);
}

fn bytes(renderer: &mut FrameRenderer) -> Vec<u8> {
    light_now(renderer).bytes().to_vec()
}

/// Addresses from 0.
fn differing(a: &[u8], b: &[u8]) -> Vec<usize> {
    (0..a.len())
        .filter(|index| a[*index] != b[*index])
        .collect()
}

#[test]
fn an_aimed_head_points_with_its_light_open_despite_blackout_and_master_dim() {
    let (mut session, mut renderer) = small_session();
    darken(&mut session);
    let dark = bytes(&mut renderer);
    send(
        &mut session,
        &format!(
            r#"{{"kind":"headAim","fixtureId":"{HEAD}","angles":{{"panDeg":0,"tiltDeg":0}}}}"#
        ),
    );
    let aimed = bytes(&mut renderer);
    assert_eq!(
        aimed[HEAD_CHANNELS],
        [0x80, 0x00, 0x80, 0x00, 255, 255, 255, 255]
    );
    // Only the dimmer changes, because the color is white already.
    assert_eq!(differing(&aimed, &dark), [24]);

    send(
        &mut session,
        &format!(r#"{{"kind":"headAim","fixtureId":"{HEAD}","angles":null}}"#),
    );
    assert_eq!(bytes(&mut renderer), dark);
}

#[test]
fn blackout_darkens_what_goes_out_and_keeps_the_light_of_the_show_to_look_at() {
    let (mut session, mut renderer) = small_session();
    let lit = live_json(&mut session, &mut renderer);
    assert_eq!(first_universe(renderer.dmx()).bytes()[0], 255);
    assert_eq!(lit["showPreviews"], Value::Null);

    send(&mut session, r#"{"kind":"blackout","on":true}"#);
    let dark = live_json(&mut session, &mut renderer);
    assert_eq!(first_universe(renderer.dmx()).bytes()[0], 0);
    assert_ne!(dark["previews"], lit["previews"]);
    assert_eq!(dark["showPreviews"], lit["previews"]);

    send(&mut session, r#"{"kind":"blackout","on":false}"#);
    let again = live_json(&mut session, &mut renderer);
    assert_eq!(again["previews"], lit["previews"]);
    assert_eq!(again["showPreviews"], Value::Null);
}
