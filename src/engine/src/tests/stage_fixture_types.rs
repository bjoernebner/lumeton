//! Fixture types belong to their stage: a change reaches only that stage, and copies and imports
//! have types of their own.

use super::common::small::DIMMER_TYPE;
use super::common::{
    active_stage, applied, factory_mode, light_now, rejected, session_with, show_of, small_show,
    with_blank_stage,
};
use crate::library::{LibraryEntryKind, LibraryError};
use crate::model::{
    Fixture, FixturePart, FixtureType, GroupAssignment, ObjectKind, ShowError, Stage,
};
use crate::session::{FrameRenderer, Session};
use serde_json::{Value, json};
use std::collections::HashSet;
use uuid::Uuid;

/// The copy plays; a blank stage follows after it.
fn session_with_a_copied_stage() -> (Session, FrameRenderer) {
    let show = with_blank_stage(small_show(), Uuid::from_u128(0xb2));
    let (mut session, renderer) = session_with(show);
    let copy = json!({ "id": active_stage(&session).id, "copyId": Uuid::new_v4() });
    applied(&mut session, "stage.duplicate", &copy);
    (session, renderer)
}

/// Including parts, capabilities, fixtures and their instances.
fn ids_on_stage(stage: &Stage) -> HashSet<Uuid> {
    fn parts(parts_: &imbl::Vector<FixturePart>, ids: &mut HashSet<Uuid>) {
        for part in parts_ {
            ids.insert(part.id);
            parts(&part.parts, ids);
        }
    }
    let mut ids = HashSet::new();
    for fixture_type in &stage.fixture_types {
        ids.insert(fixture_type.id);
        ids.extend(
            fixture_type
                .capabilities
                .iter()
                .map(|capability| capability.id),
        );
        parts(&fixture_type.parts, &mut ids);
    }
    for fixture in &stage.fixtures {
        ids.insert(fixture.id);
        ids.extend(
            fixture
                .capability_instances
                .iter()
                .map(|instance| instance.id),
        );
    }
    ids
}

/// Names of the types, and the number of fixtures, instances and filled cells.
fn shape(stage: &Stage) -> (Vec<String>, usize, usize, usize) {
    let names = stage.fixture_types.iter().map(|found| found.name.clone());
    let instances = stage
        .fixtures
        .iter()
        .map(|found| found.capability_instances.len());
    let cells = stage
        .show_setup
        .group_assignments
        .iter()
        .map(|set| match set {
            GroupAssignment::Grid(grid) => grid.cells().iter().flatten().count(),
            GroupAssignment::Zone(_) => 0,
        });
    (
        names.collect(),
        stage.fixtures.len(),
        instances.sum(),
        cells.sum(),
    )
}

/// `Show::check` keeps a stage whole; this shows that a copy names nothing of its original.
#[test]
fn a_copied_stage_has_fixture_types_of_its_own_and_sends_the_same_light() {
    let (_session, mut original_renderer) = session_with(small_show());
    let light = light_now(&mut original_renderer).bytes().to_vec();
    let (session, mut renderer) = session_with_a_copied_stage();
    let original = show_of(&session).stages()[0].clone();
    let copy = active_stage(&session);
    assert_ne!(copy.id, original.id);
    assert_eq!(shape(&copy), shape(&original));
    assert!(shape(&copy).3 > 0, "the small show fills a grid");
    assert!(ids_on_stage(&copy).is_disjoint(&ids_on_stage(&original)));
    assert_eq!(light_now(&mut renderer).bytes().to_vec(), light);
}

#[test]
fn a_change_of_a_fixture_type_reaches_only_its_stage() {
    let (mut session, _renderer) = session_with_a_copied_stage();
    let before = show_of(&session);
    let copy = active_stage(&session);
    let bar = copy
        .fixture_types
        .iter()
        .find(|found| found.name == "RGB Bar");
    let house_bar = FixtureType {
        name: "House Bar".into(),
        ..bar.unwrap().clone()
    };
    let put = json!({ "stageId": copy.id, "fixtureType": house_bar });
    applied(&mut session, "fixtureType.put", &put);
    let changed = active_stage(&session);
    assert_eq!(changed.fixture_type(house_bar.id), Some(&house_bar));
    let show = show_of(&session);
    assert_eq!(show.stages()[0], before.stages()[0]);
    assert_eq!(show.stages()[2], before.stages()[2]);
}

/// The body of `fixture.patch`.
fn patch(stage_id: Uuid, type_id: Uuid, fixture_id: Uuid, start_address: u16) -> Value {
    json!({
        "stageId": stage_id, "fixtureTypeId": type_id,
        "startAddress": {"kind": "at", "address": {"universe": 1, "address": start_address}},
        "place": {"x": 0.0, "y": 0.0, "z": 0.0}, "fixtureId": fixture_id,
    })
}

/// A factory type that no stage of the show has.
fn library_type() -> Uuid {
    factory_mode("Generic", "RGB Fader", "3ch 8 bit")
}

#[test]
fn a_type_dragged_from_the_library_is_new_on_the_stage_and_one_of_the_stage_is_used_again() {
    let (mut session, _renderer) = session_with(small_show());
    let stage_id = active_stage(&session).id;
    let mut patched = |type_id: Uuid, fixture: u128, address: u16| {
        let fixture_id = Uuid::from_u128(fixture);
        let body = patch(stage_id, type_id, fixture_id, address);
        applied(&mut session, "fixture.patch", &body);
        let stage = active_stage(&session);
        let of_type = |fixture: &Fixture| fixture.fixture_type_id.unwrap();
        (
            stage.fixture(fixture_id).map(of_type).unwrap(),
            stage.fixture_types.len(),
        )
    };
    let (from_library, types) = patched(library_type(), 0x91, 400);
    assert_ne!(from_library, library_type());
    assert_eq!(patched(from_library, 0x92, 450), (from_library, types));
}

#[test]
fn a_stage_uses_only_its_own_fixture_types() {
    let (mut session, _renderer) = session_with_a_copied_stage();
    let before = show_of(&session);
    let original = before.stages()[0].clone();
    let copy = active_stage(&session);
    let not_on_stage = ShowError::FixtureTypeNotOnStage {
        stage_id: copy.id,
        type_id: DIMMER_TYPE,
    };
    let set_type = json!({ "fixtureId": copy.fixtures[0].id, "fixtureTypeId": DIMMER_TYPE });
    assert_eq!(
        rejected(&mut session, "fixture.setType", &set_type),
        not_on_stage.to_string()
    );
    let borrowed = original.fixture_type(DIMMER_TYPE).unwrap();
    let put = |stage_id: Uuid| json!({ "stageId": stage_id, "fixtureType": borrowed });
    let twice = ShowError::Duplicate {
        kind: ObjectKind::FixtureType,
        id: DIMMER_TYPE,
    };
    assert_eq!(
        rejected(&mut session, "fixtureType.put", &put(copy.id)),
        twice.to_string()
    );
    let unknown = Uuid::from_u128(0xa9);
    let no_stage = ShowError::NotFound {
        kind: ObjectKind::Stage,
        id: unknown,
    };
    assert_eq!(
        rejected(&mut session, "fixtureType.put", &put(unknown)),
        no_stage.to_string()
    );
    // A put of a stage cannot borrow a type either.
    let mut borrowing = copy.clone();
    borrowing.fixtures[0].fixture_type_id = Some(DIMMER_TYPE);
    assert_eq!(
        rejected(&mut session, "stage.put", &json!(borrowing)),
        not_on_stage.to_string()
    );
    // A fixture needs a type of its own stage or of the library.
    let fixture_id = Uuid::from_u128(0x91);
    let not_in_library = LibraryError::NotFound {
        kind: LibraryEntryKind::FixtureType,
        id: DIMMER_TYPE,
    };
    let from_the_original = patch(copy.id, DIMMER_TYPE, fixture_id, 400);
    assert_eq!(
        rejected(&mut session, "fixture.patch", &from_the_original),
        not_in_library.to_string()
    );
    assert_eq!(show_of(&session), before);
    let from_the_library = patch(copy.id, library_type(), fixture_id, 400);
    applied(&mut session, "fixture.patch", &from_the_library);
    assert_eq!(show_of(&session).stages()[0], original);
}
