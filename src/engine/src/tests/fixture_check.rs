//! The fixture check and the channel test: highlighted fixtures and tested channels go out over the
//! show without entering it. Also the change of a fixture's type, which is how it changes its DMX
//! mode, and the warnings at the types.

use super::common;
use super::common::{send, send_from};
use crate::compile::ChannelTestError;
use crate::model::LevelPlay;
use crate::model::ShowEdit;

use crate::model::{
    CapabilityBody, ChannelRange, FixtureType, GroupAssignment, GroupContent, GroupGrid, Setting,
    Stage,
};
use crate::session::{FrameRenderer, InputSource, Session};
use common::small::{HEAD, HEAD_CHANNELS, STAGE};
use common::{
    TypeBuilder, UI, applied, ch, color_of, dim_of, fixture_at, instance_of, light_now,
    session_with, show_json, show_message_json, small_show,
};
use serde_json::{Value, json};
use std::time::Instant;
use uuid::Uuid;

const SPOT_TYPE: Uuid = Uuid::from_u128(0x5c_0010);
const SPOT: Uuid = Uuid::from_u128(0x5c_0101);
const GOBO: Uuid = Uuid::from_u128(0x5c_0201);
const STROBE: Uuid = Uuid::from_u128(0x5c_0203);
/// The spot in its other DMX mode: only red, green and blue.
const RGB_TYPE: Uuid = Uuid::from_u128(0x5c_0301);
const DIM_GROUP: Uuid = Uuid::from_u128(0x5c_0401);
/// The spot at address 31, counted from 0: dimmer, gobo wheel, strobe, red, green, blue.
const SPOT_CHANNELS: std::ops::Range<usize> = 30..36;

/// The small show with the spot, whose dimmer is in a Dim group. Gobo wheel and strobe rest open.
fn spot_session() -> (Session, FrameRenderer) {
    session_with(spot_show())
}

fn spot_show() -> crate::model::Show {
    let settings = vec![
        Setting::new("Open", 0, 9),
        Setting::new("Star", 10, 19).with_image("Star"),
        Setting::new("Dots", 20, 29).with_image("Dots"),
    ];
    let strobe = CapabilityBody::Strobe(LevelPlay {
        range: ChannelRange::new(ch(3, 1), 10, 239),
        settings: vec![
            Setting::new("Closed", 0, 9).dark(),
            Setting::new("Open", 240, 255),
            Setting::new("50 Hz", 180, 180),
        ],
    });
    let spot = TypeBuilder::new(SPOT_TYPE, "Spot")
        .dimmer(None, 1)
        .free_channel(1, 0)
        .capability(
            None,
            GOBO,
            CapabilityBody::Gobo(LevelPlay {
                range: ChannelRange::new(ch(2, 1), 0, 29),
                settings,
            }),
        )
        .free_channel(1, 255)
        .capability(None, STROBE, strobe)
        .rgb(None)
        .build();
    let show = small_show()
        .with_type(STAGE, spot)
        .with_type(STAGE, rgb_type())
        .with_fixture(STAGE, fixture_at(SPOT, Some(SPOT_TYPE), 4, 31, &[]));
    let group = crate::model::Group {
        name: "Spots".into(),
        ..common::group(
            DIM_GROUP,
            GroupContent::Dim {
                mix: crate::model::GroupMix::NEUTRAL,
            },
        )
    };
    let show = show.edited(ShowEdit::PutGroup(group)).unwrap();
    let dim = instance_of(&show, SPOT, dim_of(SPOT_TYPE));
    let grid = GroupGrid::new(DIM_GROUP, 1, 1, vec![Some(dim)]).unwrap();
    common::assigned_on_first_stage(show, GroupAssignment::Grid(grid)).unwrap()
}

/// With a virtual dimmer.
fn rgb_type() -> FixtureType {
    TypeBuilder::new(RGB_TYPE, "Spot 3ch").rgb(None).build()
}

fn spot_bytes(renderer: &mut FrameRenderer) -> Vec<u8> {
    light_now(renderer).bytes()[SPOT_CHANNELS].to_vec()
}

fn blackout(session: &mut Session) {
    send(session, &json!({ "kind": "blackout", "on": true })).unwrap();
}

#[test]
fn a_highlighted_fixture_lights_up_open_and_at_home_on_a_dark_stage_until_let_go() {
    let (mut session, mut renderer) = spot_session();
    blackout(&mut session);
    let dark = light_now(&mut renderer).bytes().to_vec();
    send(
        &mut session,
        &json!({ "kind": "highlight", "fixtureIds": [HEAD, SPOT] }),
    )
    .unwrap();
    let lit = light_now(&mut renderer).bytes().to_vec();
    assert_eq!(
        lit[HEAD_CHANNELS],
        [0x80, 0x00, 0x80, 0x00, 255, 255, 255, 255],
        "the head at home, its dimmer full, its color open"
    );
    // The gobo wheel and the strobe stay on their default.
    assert_eq!(lit[SPOT_CHANNELS], [255, 0, 255, 255, 255, 255]);
    assert!(
        !show_message_json(&session)["session"]["dirty"]
            .as_bool()
            .unwrap()
    );

    send(
        &mut session,
        &json!({ "kind": "highlight", "fixtureIds": [] }),
    )
    .unwrap();
    assert_eq!(light_now(&mut renderer).bytes().to_vec(), dark);
}

#[test]
fn a_highlight_names_fixtures_of_the_stage_that_plays_each_once() {
    let (mut session, _renderer) = spot_session();
    let unknown = Uuid::from_u128(0x5c_0999);
    let highlight = |ids: Value| json!({ "kind": "highlight", "fixtureIds": ids });
    assert_eq!(
        send(&mut session, &highlight(json!([unknown]))),
        Err(format!(
            "Fixture {unknown} is not on the stage the show plays on."
        ))
    );
    assert_eq!(
        send(&mut session, &highlight(json!([SPOT, SPOT]))),
        Err(format!(
            "Fixture {SPOT} is listed twice among the highlighted fixtures."
        ))
    );
}

/// `fixture.setType` changes the mode, and the fixture keeps its id.
#[test]
fn another_type_keeps_place_address_and_number_and_lets_go_of_groups() {
    let (mut session, mut renderer) = spot_session();
    blackout(&mut session);
    send(
        &mut session,
        &json!({ "kind": "highlight", "fixtureIds": [SPOT] }),
    )
    .unwrap();
    let stage = |session: &Session| show_json(session)["stages"][0].clone();
    let spot_of = |stage: &Value| {
        let fixtures = stage["fixtures"].as_array().unwrap();
        let found = fixtures
            .iter()
            .find(|fixture| fixture["id"] == SPOT.to_string());
        found.unwrap().clone()
    };
    let before = stage(&session);

    applied(
        &mut session,
        "fixture.setType",
        &json!({ "fixtureId": SPOT, "fixtureTypeId": RGB_TYPE }),
    );
    let after = stage(&session);
    let (old, new) = (spot_of(&before), spot_of(&after));
    for key in [
        "number",
        "startAddress",
        "x",
        "y",
        "z",
        "rotationXDeg",
        "rotationYDeg",
        "rotationZDeg",
    ] {
        assert_eq!(new[key], old[key], "{key}");
    }
    let types: Vec<&Value> = new["capabilityInstances"]
        .as_array()
        .unwrap()
        .iter()
        .map(|instance| &instance["capabilityId"])
        .collect();
    assert_eq!(
        types,
        [&json!(color_of(RGB_TYPE)), &json!(dim_of(RGB_TYPE))]
    );
    let assigned = after["showSetup"]["groupAssignments"].as_array().unwrap();
    assert!(
        assigned
            .iter()
            .all(|assignment| assignment["groupId"] != DIM_GROUP.to_string()),
        "the Dim group lost the spot's dimmer and with it its only cell"
    );
    // The highlight stays with the fixture.
    assert_eq!(spot_bytes(&mut renderer)[..3], [255, 255, 255]);

    applied(&mut session, "session.undo", &json!({}));
    assert_eq!(stage(&session), before, "one undo step");
}

#[test]
fn the_show_message_names_the_warnings_at_the_types() {
    let (session, _renderer) = spot_session();
    assert_eq!(
        show_message_json(&session)["fixtureTypeWarnings"],
        json!([])
    );

    let mut show = spot_show();
    let types = &show.stage(STAGE).unwrap().fixture_types;
    let mut spot = types
        .iter()
        .find(|item| item.id == SPOT_TYPE)
        .unwrap()
        .clone();
    let dim = common::dim_of(SPOT_TYPE);
    spot.capabilities.retain(|capability| capability.id != dim);
    show = show.with_type(STAGE, spot);
    let (session, _renderer) = session_with(show);
    assert_eq!(
        show_message_json(&session)["fixtureTypeWarnings"],
        json!([{
            "fixtureTypeId": SPOT_TYPE,
            "problem": { "kind": "colorWithoutDim", "capabilityId": common::color_of(SPOT_TYPE) },
            "stopsPlay": false,
        }])
    );
}

/// A type keeps a contradiction with a warning, and what it touches sends nothing until it is
/// solved.
#[test]
fn capabilities_that_collide_are_kept_with_a_warning_and_send_nothing_highlighted_either() {
    let show = spot_show();
    let types = &show.stage(STAGE).unwrap().fixture_types;
    let spot = types.iter().find(|item| item.id == SPOT_TYPE).unwrap();
    // The strobe moves onto the channel of the dimmer.
    let mut colliding = spot.clone();
    for capability in colliding.capabilities.iter_mut() {
        if let CapabilityBody::Strobe(LevelPlay { range, .. }) = &mut capability.body {
            range.ch = ch(1, 1);
        }
    }
    let (mut session, mut renderer) = session_with(show.clone());
    let put = |fixture_type: &FixtureType| json!({ "stageId": STAGE, "fixtureType": fixture_type });
    applied(&mut session, "fixtureType.put", &put(&colliding));
    let dim = dim_of(SPOT_TYPE);
    let shared = |capability_id: Uuid, other_id: Uuid| {
        json!({
            "fixtureTypeId": SPOT_TYPE,
            "problem": {
                "kind": "channelShared", "capabilityId": capability_id, "otherId": other_id,
                "channel": 1,
            },
            "stopsPlay": true,
        })
    };
    assert_eq!(
        show_message_json(&session)["fixtureTypeWarnings"],
        json!([shared(dim, STROBE), shared(STROBE, dim)])
    );

    // The rest of the type lights up, but the Dim stays on its default.
    blackout(&mut session);
    send(
        &mut session,
        &json!({ "kind": "highlight", "fixtureIds": [SPOT] }),
    )
    .unwrap();
    assert_eq!(spot_bytes(&mut renderer), [0, 0, 255, 255, 255, 255]);
}

fn tested(channel: u16, value: u8) -> Value {
    let tested = json!({ "fixtureTypeId": SPOT_TYPE, "channel": channel, "value": value });
    json!({ "kind": "channelTest", "tested": tested })
}

#[test]
fn a_tested_channel_goes_to_every_fixture_of_the_type_with_its_dims_full_until_let_go() {
    // The third spot runs past the end of the universe, so it sends nothing at all.
    let show = spot_show()
        .with_fixture(
            STAGE,
            fixture_at(Uuid::from_u128(0x5c_0102), Some(SPOT_TYPE), 5, 101, &[]),
        )
        .with_fixture(
            STAGE,
            fixture_at(Uuid::from_u128(0x5c_0103), Some(SPOT_TYPE), 6, 508, &[]),
        );
    let (mut session, mut renderer) = session_with(show);
    let before = light_now(&mut renderer).bytes().to_vec();

    // (channel, value, bytes of each spot, case)
    for (channel, value, bytes, case) in [
        (2, 13, [255, 13, 255, 0, 0, 0], "a wheel, the mixer dark"),
        (4, 200, [255, 0, 255, 200, 0, 0], "one mixer color alone"),
        (1, 40, [40, 0, 255, 0, 0, 0], "the tested Dim itself"),
    ] {
        send(&mut session, &tested(channel, value)).unwrap();
        let mut expected = before.clone();
        expected[SPOT_CHANNELS].copy_from_slice(&bytes);
        expected[100..106].copy_from_slice(&bytes);
        assert_eq!(light_now(&mut renderer).bytes()[..], expected, "{case}");
    }
    let state = &show_message_json(&session)["session"];
    assert_eq!(state["dirty"], json!(false));

    send(
        &mut session,
        &json!({ "kind": "channelTest", "tested": null }),
    )
    .unwrap();
    assert_eq!(light_now(&mut renderer).bytes()[..], before);

    send(&mut session, &tested(2, 13)).unwrap();
    session.end_input(UI, Instant::now());
    assert_eq!(light_now(&mut renderer).bytes()[..], before);
}

#[test]
fn a_test_ends_for_good_when_its_channel_or_its_stage_goes() {
    let (mut session, mut renderer) = spot_session();
    let before = spot_bytes(&mut renderer);
    let mut short = spot_show()
        .stage(STAGE)
        .unwrap()
        .fixture_type(SPOT_TYPE)
        .unwrap()
        .clone();
    short.defaults.pop();
    let club = Stage::blank(Uuid::from_u128(0x5c_0501));
    // (op, body, op that brings the channel back, its body)
    for (op, body, back, back_body) in [
        (
            "fixtureType.put",
            json!({ "stageId": STAGE, "fixtureType": short }),
            "session.undo",
            json!({}),
        ),
        (
            "stage.add",
            json!(club),
            "session.setActiveStage",
            json!({ "stageId": STAGE }),
        ),
    ] {
        send(&mut session, &tested(6, 99)).unwrap();
        assert_eq!(spot_bytes(&mut renderer)[5], 99);
        applied(&mut session, op, &body);
        applied(&mut session, back, &back_body);
        assert_eq!(spot_bytes(&mut renderer), before, "{op}");
    }
}

#[test]
fn a_test_needs_a_type_of_the_stage_and_one_of_its_channels() {
    let (mut session, _renderer) = spot_session();
    for channel in [0, 7] {
        assert_eq!(
            send(&mut session, &tested(channel, 1)),
            Err(ChannelTestError::NoChannel {
                fixture_type_id: SPOT_TYPE,
                channel,
                channels: 6,
            }
            .to_string())
        );
    }
    let unknown = Uuid::from_u128(0x5c_0999);
    let elsewhere = json!({ "fixtureTypeId": unknown, "channel": 1, "value": 1 });
    assert_eq!(
        send(
            &mut session,
            &json!({ "kind": "channelTest", "tested": elsewhere })
        ),
        Err(ChannelTestError::TypeNotOnStage(unknown).to_string())
    );
}

#[test]
fn a_source_that_goes_away_takes_its_check_and_leaves_that_of_another_source() {
    let (mut session, mut renderer) = spot_session();
    blackout(&mut session);
    let other = InputSource::LocalClient(2);
    let highlight = json!({ "kind": "highlight", "fixtureIds": [SPOT] });
    let dark = spot_bytes(&mut renderer);
    send_from(&mut session, other, &highlight).unwrap();
    let lit = spot_bytes(&mut renderer);
    send(&mut session, &highlight).unwrap();
    session.end_input(UI, Instant::now());
    assert_eq!(spot_bytes(&mut renderer), lit);
    session.end_input(other, Instant::now());
    assert_eq!(spot_bytes(&mut renderer), dark);
}
