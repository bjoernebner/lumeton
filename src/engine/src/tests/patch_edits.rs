//! Edits of fixtures, types and groups with consequences: free channels for new capabilities,
//! capability instances, and the cells of a group.

use super::common;

use crate::session::Session;
use common::{applied, rejected, show_json, show_message_json, small_session};
use serde_json::{Value, json};
use uuid::Uuid;

const BAR: &str = "00000000-0000-4000-8000-0000000000b1";
const CELL: &str = "00000000-0000-4000-8000-0000000000c1";
const FIXTURE: &str = "00000000-0000-4000-8000-0000000000f1";
const CELLS: &str = "00000000-0000-4000-8000-0000000000d1";

/// The active stage.
fn stage(session: &Session) -> Value {
    let message = show_message_json(session);
    let stage_id = message["session"]["activeStageId"]
        .as_str()
        .unwrap()
        .to_string();
    by_id(&message["show"]["stages"], &stage_id)
}

fn put_fixture(session: &mut Session, fixture: Value) {
    let mut stage = stage(session);
    stage["fixtures"].as_array_mut().unwrap().push(fixture);
    applied(session, "stage.put", &stage);
}

fn put_type(session: &mut Session, fixture_type: &Value) {
    let put = json!({ "stageId": stage(session)["id"], "fixtureType": fixture_type });
    applied(session, "fixtureType.put", &put);
}

fn by_id(list: &Value, id: &str) -> Value {
    list.as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == id)
        .unwrap()
        .clone()
}

fn bar(session: &Session) -> Value {
    by_id(&show_json(session)["stages"][0]["fixtureTypes"], BAR)
}

/// In the order of the type.
fn capabilities_of(fixture_type: &Value) -> Vec<Value> {
    fixture_type["capabilities"].as_array().unwrap().clone()
}

/// In the order of the type.
fn kinds(session: &Session) -> Vec<String> {
    capabilities_of(&bar(session))
        .iter()
        .map(|capability| capability["kind"].as_str().unwrap().to_string())
        .collect()
}

/// Without channels and capabilities.
fn blank_type(name: &str, parts: Value) -> Value {
    json!({
        "id": BAR, "manufacturer": "Generic", "name": name, "parts": parts,
        "defaults": [], "capabilities": [],
    })
}

/// Adds capabilities with channels counted from 1, which the engine moves to free ones. Returns
/// their ids.
fn add_capabilities(
    session: &mut Session,
    part_id: Option<&str>,
    capabilities: Vec<Value>,
) -> Vec<Value> {
    let mut ids = Vec::new();
    let capabilities: Vec<Value> = capabilities
        .into_iter()
        .map(|mut capability| {
            let id = json!(Uuid::new_v4());
            capability["id"] = id.clone();
            if let Some(part_id) = part_id {
                capability["partId"] = json!(part_id);
            }
            ids.push(id);
            capability
        })
        .collect();
    let add = json!({ "fixtureTypeId": BAR, "edit": {"addCapabilities": capabilities} });
    applied(session, "fixtureType.edit", &add);
    ids
}

fn whole(coarse: u16) -> Value {
    json!({ "ch": { "coarse": coarse }, "dmxFrom": 0, "dmxTo": 255 })
}

/// With its virtual dimmer.
fn add_rgb(session: &mut Session, part_id: &str) {
    let color = json!({
        "kind": "colorMixer", "colorSpace": "rgb",
        "ranges": { "red": whole(1), "green": whole(2), "blue": whole(3) },
    });
    let dim = json!({ "kind": "virtualDimmer" });
    add_capabilities(session, Some(part_id), vec![color, dim]);
}

/// A dimmer channel of the bar itself. Returns the id of the Dim.
fn add_dimmer(session: &mut Session) -> Value {
    let dim = json!({ "kind": "dim", "range": whole(1) });
    add_capabilities(session, None, vec![dim]).remove(0)
}

/// Fixture by fixture.
fn instances_of_kind(session: &Session, fixture_type_id: &str, kind: &str) -> Vec<Option<String>> {
    let of_kind: Vec<Value> = capabilities_of(&bar(session))
        .into_iter()
        .filter(|capability| capability["kind"] == kind)
        .map(|capability| capability["id"].clone())
        .collect();
    instances_of(session, fixture_type_id)
        .iter()
        .filter(|instance| of_kind.contains(&instance["capabilityId"]))
        .map(|instance| instance["id"].as_str().map(str::to_string))
        .collect()
}

fn instances_of(session: &Session, fixture_type_id: &str) -> Vec<Value> {
    stage(session)["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|fixture| fixture["fixtureTypeId"] == fixture_type_id)
        .flat_map(|fixture| fixture["capabilityInstances"].as_array().unwrap().clone())
        .collect()
}

fn untyped_fixture() -> Value {
    json!({
        "id": FIXTURE, "number": 100, "fixtureTypeId": null,
        "startAddress": {"universe": 1, "address": 400},
        "x": 0, "y": 0, "z": 0, "rotationXDeg": 0, "rotationYDeg": 0, "rotationZDeg": 0,
        "capabilityInstances": [],
    })
}

/// `None` while the group is empty.
fn grid(session: &Session) -> Option<Value> {
    stage(session)["showSetup"]["groupAssignments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|grid| grid["groupId"] == CELLS)
        .cloned()
}

fn cells(session: &Session) -> Vec<Option<String>> {
    grid(session).unwrap()["cells"]
        .as_array()
        .unwrap()
        .iter()
        .map(|cell| cell.as_str().map(str::to_string))
        .collect()
}

fn place(session: &mut Session, group_id: &str, cell: usize, instance_ids: &[Option<String>]) {
    let place = json!({
        "stageId": stage(session)["id"], "groupId": group_id, "cell": cell,
        "instanceIds": instance_ids,
    });
    applied(session, "group.place", &place);
}

fn copy_of(fixture_id: &Value) -> Value {
    json!({ "id": fixture_id, "copyId": Uuid::new_v4() })
}

/// Two bars with one cell each, whose colors fill an empty color group.
fn two_bars_in_a_group() -> Session {
    let (mut session, _renderer) = small_session();
    let cell = json!([{
        "id": CELL, "name": "Pixel", "offset": { "x": 0, "y": 0, "z": 0 },
        "rotation": { "x": 0, "y": 0, "z": 0 }, "parts": [],
    }]);
    put_type(&mut session, &blank_type("Bar", cell));
    add_rgb(&mut session, CELL);
    put_fixture(&mut session, untyped_fixture());
    let set_type = json!({ "fixtureId": FIXTURE, "fixtureTypeId": BAR });
    applied(&mut session, "fixture.setType", &set_type);
    applied(
        &mut session,
        "fixture.duplicate",
        &json!({ "copies": [copy_of(&json!(FIXTURE))] }),
    );
    let group = json!({ "id": CELLS, "name": "Bar Cells", "color": "cyan", "muted": false, "soloed": false, "holds": { "kind": "grid" }, "content": { "type": "color", "mix": { "blend": 1, "speed": 1, "scale": 1 } } });
    applied(&mut session, "group.put", &group);
    let colors = instances_of_kind(&session, BAR, "colorMixer");
    place(&mut session, CELLS, 1, &colors);
    session
}

/// The body of `group.resize` for the cells group.
fn resized(session: &Session, columns: u32, rows: u32) -> Value {
    json!({
        "stageId": stage(session)["id"], "groupId": CELLS, "columns": columns, "rows": rows,
    })
}

fn size(session: &Session) -> (Value, Value) {
    let grid = grid(session).unwrap();
    (grid["columns"].clone(), grid["rows"].clone())
}

#[test]
fn a_group_is_resized_on_its_stage_in_one_undo_step_and_a_refused_size_changes_nothing() {
    let mut session = two_bars_in_a_group();
    let placed = cells(&session);

    let larger = resized(&session, 3, 2);
    applied(&mut session, "group.resize", &larger);
    assert_eq!(size(&session), (json!(3), json!(2)));
    assert_eq!(cells(&session)[..2], placed);

    let cutting = resized(&session, 1, 2);
    let error = rejected(&mut session, "group.resize", &cutting);
    assert!(error.contains("would cut"), "{error}");
    assert_eq!(size(&session), (json!(3), json!(2)));

    applied(&mut session, "session.undo", &json!({}));
    assert_eq!(size(&session), (json!(2), json!(1)));
}

#[test]
fn a_matrix_in_an_empty_group_takes_its_grid_as_the_lens_view_reads_it() {
    let (mut session, _renderer) = small_session();
    // Bottom right, top left, top right, bottom left; -y is up seen from the lens side.
    let spots = [
        ("BR", 0.1, 0.1),
        ("TL", -0.1, -0.1),
        ("TR", 0.1, -0.1),
        ("BL", -0.1, 0.1),
    ];
    let part_id = |index: usize| format!("00000000-0000-4000-8000-00000000010{index}");
    let parts: Vec<Value> = spots
        .iter()
        .enumerate()
        .map(|(index, (name, x, y))| {
            json!({
                "id": part_id(index), "name": name, "offset": { "x": x, "y": y, "z": 0 },
                "rotation": { "x": 0, "y": 0, "z": 0 }, "parts": [],
            })
        })
        .collect();
    put_type(&mut session, &blank_type("Matrix", json!(parts)));
    for index in 0..spots.len() {
        add_rgb(&mut session, &part_id(index));
    }
    put_fixture(&mut session, untyped_fixture());
    let set_type = json!({ "fixtureId": FIXTURE, "fixtureTypeId": BAR });
    applied(&mut session, "fixture.setType", &set_type);
    let group = json!({ "id": CELLS, "name": "Matrix", "color": "cyan", "muted": false, "soloed": false, "holds": { "kind": "grid" }, "content": { "type": "color", "mix": { "blend": 1, "speed": 1, "scale": 1 } } });
    applied(&mut session, "group.put", &group);
    // The parts come as BR, TL, TR, BL; the grid reads TL, TR, BL, BR.
    let colors = instances_of_kind(&session, BAR, "colorMixer");
    place(&mut session, CELLS, 0, &colors);

    let grid = grid(&session).unwrap();
    assert_eq!((&grid["columns"], &grid["rows"]), (&json!(2), &json!(2)));
    assert_eq!(
        cells(&session),
        [&colors[1], &colors[2], &colors[3], &colors[0]].map(Clone::clone)
    );
}

#[test]
fn a_capability_goes_by_command_and_every_fixture_of_the_type_loses_it() {
    let mut session = two_bars_in_a_group();
    assert_eq!(kinds(&session), ["colorMixer", "virtualDimmer"]);
    assert_eq!(instances_of(&session, BAR).len(), 4);
    let dimmer = add_dimmer(&mut session);
    assert_eq!(instances_of(&session, BAR).len(), 6);
    let remove = json!({ "fixtureTypeId": BAR, "edit": {"removeCapability": dimmer} });
    applied(&mut session, "fixtureType.edit", &remove);
    assert_eq!(kinds(&session), ["colorMixer", "virtualDimmer"]);
    assert_eq!(instances_of(&session, BAR).len(), 4);
    // Its channel stays.
    assert_eq!(bar(&session)["defaults"], json!([0, 0, 0, 0]));
    let error = rejected(&mut session, "fixtureType.edit", &remove);
    assert!(error.contains("was not found"), "{error}");

    // A color takes its virtual dimmer along.
    let color = capabilities_of(&bar(&session))[0]["id"].clone();
    let remove = json!({ "fixtureTypeId": BAR, "edit": {"removeCapability": color} });
    applied(&mut session, "fixtureType.edit", &remove);
    assert_eq!(kinds(&session), Vec::<String>::new());
    assert!(instances_of(&session, BAR).is_empty());
    assert!(grid(&session).is_none());
}

#[test]
fn several_fixtures_are_duplicated_and_removed_in_one_undo_step_and_an_unknown_or_repeated_one_stops_all()
 {
    let mut session = two_bars_in_a_group();
    let numbers = |session: &Session| -> Vec<u64> {
        let fixtures = stage(session)["fixtures"].clone();
        let mut numbers: Vec<u64> = fixtures
            .as_array()
            .unwrap()
            .iter()
            .map(|fixture| fixture["number"].as_u64().unwrap())
            .collect();
        numbers.sort();
        numbers
    };
    let before = numbers(&session);
    let ids: Vec<Value> = stage(&session)["fixtures"]
        .as_array()
        .unwrap()
        .iter()
        .map(|fixture| fixture["id"].clone())
        .collect();
    assert!(ids.len() >= 2);

    let copies: Vec<Value> = ids.iter().map(copy_of).collect();
    applied(
        &mut session,
        "fixture.duplicate",
        &json!({ "copies": copies }),
    );
    assert_eq!(numbers(&session).len(), before.len() * 2);
    applied(&mut session, "session.undo", &json!({}));
    assert_eq!(numbers(&session), before);

    let unknown = "00000000-0000-4000-8000-000000000000";
    let refused = rejected(
        &mut session,
        "fixture.remove",
        &json!({ "ids": [ids[0], unknown] }),
    );
    assert!(refused.contains(unknown));
    assert_eq!(numbers(&session), before);
    rejected(&mut session, "fixture.remove", &json!({ "ids": [] }));
    let twice = rejected(
        &mut session,
        "fixture.duplicate",
        &json!({ "copies": [copy_of(&ids[0]), copy_of(&ids[0])] }),
    );
    assert!(twice.contains("twice"));
    assert_eq!(numbers(&session), before);

    applied(&mut session, "fixture.remove", &json!({ "ids": ids }));
    assert!(numbers(&session).is_empty());
    applied(&mut session, "session.undo", &json!({}));
    assert_eq!(numbers(&session), before);
}
