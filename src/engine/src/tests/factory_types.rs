//! The fixture types of the factory library on a stage.

use super::common::{applied, factory_mode, session_start, show_json, show_message_json};
use crate::session::Session;
use serde_json::{Value, json};
use uuid::Uuid;

#[test]
fn a_factory_type_shows_its_gobos_in_every_show_and_stage_and_has_no_source_file() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Tour.lumstage");
    let mut session = Session::new(session_start()).unwrap().0;
    let stage_id = show_json(&session)["stages"][0]["id"].clone();
    let mode = factory_mode("Eurolite", "LED TMH-17", "11ch");
    let import = json!({ "stageId": stage_id, "id": mode, "copyId": Uuid::new_v4() });
    applied(&mut session, "library.importFixtureType", &import);
    let export = json!({ "id": stage_id, "path": path });
    applied(&mut session, "stage.exportToFile", &export);

    // The computer of someone else.
    let mut theirs = Session::new(session_start()).unwrap().0;
    let import = json!({ "path": path, "copyId": Uuid::new_v4() });
    applied(&mut theirs, "stage.importFile", &import);
    for session in [&session, &theirs] {
        let message = show_message_json(session);
        assert_eq!(message["sourceFiles"], json!([]));
        let types = message["show"]["stages"].as_array().unwrap().iter();
        let types = types.flat_map(|stage| stage["fixtureTypes"].as_array().unwrap());
        let capabilities = types.flat_map(|one| one["capabilities"].as_array().unwrap());
        let gobos: Vec<&Value> = capabilities
            .filter(|capability| capability["kind"] == "gobo")
            .flat_map(|gobo| gobo["settings"].as_array().unwrap())
            .filter_map(|setting| setting.get("image"))
            .collect();
        assert!(!gobos.is_empty());
        for gobo in gobos {
            assert!(message["factoryGobos"][gobo.as_str().unwrap()].is_string());
        }
    }
}
