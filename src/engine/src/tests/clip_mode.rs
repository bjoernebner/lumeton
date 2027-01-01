//! The mode of a clip: which axis an effect runs along, and which way.

use super::common;
use crate::model::ShowEdit;

use crate::session::{FrameRenderer, Session};
use common::row::{GROUP, chase_lights_the_first, row_show};
use common::{applied, session_with, show_json};
use serde_json::json;

/// Two dimmers on channels 1 and 2, left and right at the same depth, and a chase that lights only
/// the first light.
fn session_with_a_chase_over_two_dimmers() -> (Session, FrameRenderer) {
    let show = row_show(2, &chase_lights_the_first());
    let mut stage = show.stages()[0].clone();
    for (fixture, x) in stage.fixtures.iter_mut().zip([-1.0, 1.0]) {
        fixture.x = x;
    }
    session_with(show.edited(ShowEdit::PutStage(stage)).unwrap())
}

/// The two dimmers while the chase runs along `axis`.
fn dimmers(
    session: &mut Session,
    renderer: &mut FrameRenderer,
    axis: &str,
    direction: &str,
) -> [u8; 2] {
    let mut program = show_json(session)["programs"][0].clone();
    let track = program["tracks"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|track| track["groupId"] == GROUP.to_string())
        .unwrap();
    for placed in track["arrangementClips"].as_array_mut().unwrap() {
        placed["clip"]["content"]["effect"]["mode"] =
            json!({"form": "line", "x": {"axis": axis, "direction": direction}});
    }
    applied(session, "program.put", &program);
    let bytes = common::light_now(renderer).bytes();
    [bytes[0], bytes[1]]
}

#[test]
fn the_axis_and_its_direction_decide_which_light_the_chase_reaches() {
    let (mut session, mut renderer) = session_with_a_chase_over_two_dimmers();
    let along_columns = dimmers(&mut session, &mut renderer, "column", "forward");
    assert_ne!(along_columns[0], along_columns[1]);
    let [first, second] = along_columns;
    assert_eq!(
        dimmers(&mut session, &mut renderer, "column", "reverse"),
        [second, first]
    );
    // The group now holds the zone All, whose box ends at the two dimmers.
    let mut group = show_json(&session)["groups"]
        .as_array()
        .unwrap()
        .iter()
        .find(|group| group["id"] == GROUP.to_string())
        .unwrap()
        .clone();
    group["holds"] = json!({"kind": "zone", "zoneId": null});
    applied(&mut session, "group.put", &group);
    assert_eq!(
        dimmers(&mut session, &mut renderer, "width", "forward"),
        along_columns
    );
    assert_eq!(
        dimmers(&mut session, &mut renderer, "width", "reverse"),
        [second, first]
    );
    // Both stand as far from the middle, so folded they light together.
    let from_middle = dimmers(&mut session, &mut renderer, "width", "centerOut");
    assert_eq!(from_middle, [first.max(second); 2]);
    // Both hang at the same depth, so along the depth they are one place.
    let along_depth = dimmers(&mut session, &mut renderer, "depth", "forward");
    assert_eq!(along_depth[0], along_depth[1]);
    assert_eq!(along_depth[0], first.max(second));
}
