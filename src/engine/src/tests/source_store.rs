//! The store of imported files, `<store>/{sha256}/{file name}`. A type names its file by name and
//! hash and plays without it.

use super::common::{
    UI, answer, applied, console_message, light_now, log_of, rejected, session_start, show_json,
    show_message_json,
};
use crate::model::{FixtureTypeFile, ShowFile, StageFile};
use crate::persistence::{read_document, write_document};
use crate::session::{FrameRenderer, Session, SessionStart};
use crate::source_store::SourceStore;
use serde_json::{Value, json};
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use uuid::Uuid;

/// A one-channel dimmer in two modes.
fn definition() -> String {
    let mode = |name: &str| {
        format!(
            r#"<DMXMode Name="{name}" Geometry="Base"><DMXChannels><DMXChannel DMXBreak="1" Offset="1" Geometry="Base" Highlight="None"><LogicalChannel Attribute="Dimmer"><ChannelFunction Name="Dimmer" Attribute="Dimmer" DMXFrom="0/1"/></LogicalChannel></DMXChannel></DMXChannels><Relations/></DMXMode>"#
        )
    };
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<GDTF DataVersion="1.2">
  <FixtureType Name="Spot 1" ShortName="S1" LongName="Spot One" Manufacturer="Acme" Description="" FixtureTypeID="5C1B9D4E-0F0A-4E7B-9C54-0D5F3B1C2A10">
    <AttributeDefinitions><FeatureGroups/><Attributes/></AttributeDefinitions>
    <Wheels/>
    <Geometries><Geometry Name="Base" Position="{{1,0,0,0}}{{0,1,0,0}}{{0,0,1,0}}{{0,0,0,1}}"/></Geometries>
    <DMXModes>{}{}</DMXModes>
  </FixtureType>
</GDTF>"#,
        mode("A"),
        mode("B"),
    )
}

/// With a 3D model `model`, so different bytes give another hash.
fn gdtf_file(model: &[u8]) -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("Acme Spot 1.gdtf");
    let mut archive = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    archive.start_file("description.xml", options).unwrap();
    archive.write_all(definition().as_bytes()).unwrap();
    archive.start_file("models/3ds/Base.3ds", options).unwrap();
    archive.write_all(model).unwrap();
    archive.finish().unwrap();
    (folder, path)
}

/// Computed without the engine.
fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn session_with_store(store: &Path) -> (Session, FrameRenderer) {
    Session::new(SessionStart {
        sources: SourceStore::new(store.to_path_buf()),
        ..session_start()
    })
    .unwrap()
}

fn first_stage(session: &Session) -> Value {
    show_json(session)["stages"][0].clone()
}

/// Imports mode `A` onto the first stage and returns the new type.
fn import_onto_stage(session: &mut Session, path: &Path) -> Value {
    let stage_id = first_stage(session)["id"].clone();
    let copy_id = json!(Uuid::new_v4());
    let body = json!({ "stageId": stage_id, "path": path, "mode": "A", "copyId": copy_id });
    applied(session, "fixtureType.importFile", &body);
    let types = first_stage(session)["fixtureTypes"].clone();
    let mut types = types.as_array().unwrap().iter();
    let found = types.find(|fixture_type| fixture_type["id"] == copy_id);
    found.unwrap().clone()
}

fn source_files(session: &Session) -> Value {
    show_message_json(session)["sourceFiles"].clone()
}

/// The number of offers, whether the file is there, the Log lines, and whether the show goes out
/// again.
fn offers(session: &mut Session, fixture_type: &Value) -> (usize, bool, Vec<String>, bool) {
    let body = json!({ "fixtureTypeId": fixture_type["id"] });
    let response = session.respond(
        UI,
        &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"r","op":"fixtureType.readSourceOffers","body":{body}}}"#
        ),
    );
    let answer = answer(response.reply);
    let offers = answer["offers"].as_array().unwrap();
    let present = answer["present"].as_bool().unwrap();
    let log = log_of(&answer);
    (offers.len(), present, log, response.news.show)
}

/// Returns the Log lines of the ack.
fn open(session: &mut Session, path: &Path) -> Vec<String> {
    applied(session, "show.open", &json!({ "path": path })).log
}

#[test]
fn an_import_keeps_the_whole_file_in_the_store_under_its_hash() {
    let (_folder, path) = gdtf_file(b"a model");
    let file = std::fs::read(&path).unwrap();
    let store = tempfile::tempdir().unwrap();
    let (mut session, _renderer) = session_with_store(store.path());

    let fixture_type = import_onto_stage(&mut session, &path);
    let hash = sha256_hex(&file);
    assert_eq!(
        fixture_type["source"],
        json!({
            "format": "gdtf", "fileName": "Acme Spot 1.gdtf", "fileHash": hash, "mode": "A",
        })
    );
    let kept = store.path().join(&hash).join("Acme Spot 1.gdtf");
    assert_eq!(std::fs::read(&kept).unwrap(), file);
    assert_eq!(
        source_files(&session),
        json!([{ "fileHash": hash, "present": true, "goboImages": {} }])
    );
    // A second import finds the file there.
    import_onto_stage(&mut session, &path);
    assert_eq!(std::fs::read_dir(store.path()).unwrap().count(), 1);

    // A name that no document accepts is refused.
    #[cfg(unix)]
    {
        let odd = path.with_file_name("Acme\\Spot.gdtf");
        std::fs::copy(&path, &odd).unwrap();
        let stage_id = first_stage(&session)["id"].clone();
        let body = json!({
            "stageId": stage_id, "path": odd, "mode": "A", "copyId": Uuid::new_v4(),
        });
        let reason = rejected(&mut session, "fixtureType.importFile", &body);
        assert!(reason.contains("it holds a backslash"), "{reason}");
    }
}

#[test]
fn documents_name_the_file_and_carry_none_of_its_bytes() {
    let (_folder, path) = gdtf_file(b"a model");
    let store = tempfile::tempdir().unwrap();
    let (mut session, _renderer) = session_with_store(store.path());
    import_onto_stage(&mut session, &path);
    let show_path = store.path().join("show.lum");
    applied(&mut session, "show.saveAs", &json!({ "path": show_path }));

    let text = std::fs::read_to_string(&show_path).unwrap();
    assert!(!text.contains("<GDTF"));
    let show_file: ShowFile = read_document(&text).unwrap();
    assert_eq!(
        read_document::<ShowFile>(&write_document(&show_file).unwrap()).unwrap(),
        show_file
    );
    let stage = show_file.show.stages()[0].id;
    let stage_file = show_file.show.stage_file(stage).unwrap();
    let written = write_document(&stage_file).unwrap();
    assert_eq!(read_document::<StageFile>(&written).unwrap(), stage_file);
    let fixture_type = FixtureTypeFile::of(stage_file.fixture_types[0].clone());
    let written = write_document(&fixture_type).unwrap();
    assert_eq!(
        read_document::<FixtureTypeFile>(&written).unwrap(),
        fixture_type
    );

    // A file name with a folder and an invalid hash are refused.
    let mut value: Value = serde_json::from_str(&written).unwrap();
    value["source"]["fileName"] = json!("../Acme Spot 1.gdtf");
    let error = read_document::<FixtureTypeFile>(&value.to_string()).unwrap_err();
    assert!(
        error.to_string().starts_with("source.fileName: "),
        "{error}"
    );
    let mut value: Value = serde_json::from_str(&written).unwrap();
    value["source"]["fileHash"] = json!("ABC");
    let error = read_document::<FixtureTypeFile>(&value.to_string()).unwrap_err();
    assert!(
        error.to_string().starts_with("source.fileHash: "),
        "{error}"
    );
}

#[test]
fn without_its_file_a_type_plays_and_offers_nothing() {
    let (_folder, path) = gdtf_file(b"a model");
    let store = tempfile::tempdir().unwrap();
    let (mut session, _renderer) = session_with_store(store.path());
    let fixture_type = import_onto_stage(&mut session, &path);
    let show_path = store.path().join("show.lum");
    applied(&mut session, "show.saveAs", &json!({ "path": show_path }));
    let (count, present, _, _) = offers(&mut session, &fixture_type);
    assert_eq!((count, present), (0, true));

    // Another computer: the store has no such folder.
    let hash = fixture_type["source"]["fileHash"]
        .as_str()
        .unwrap()
        .to_owned();
    let elsewhere = tempfile::tempdir().unwrap();
    let (mut session, mut renderer) = session_with_store(elsewhere.path());
    assert_eq!(open(&mut session, &show_path), Vec::<String>::new());
    assert_eq!(
        source_files(&session),
        json!([{ "fileHash": hash, "present": false, "goboImages": {} }])
    );
    // No number is not the same as nothing more to add.
    let counts = show_message_json(&session)["sourceOfferCounts"].clone();
    assert_eq!(counts, json!({}));
    let (count, present, log, published) = offers(&mut session, &fixture_type);
    assert_eq!((count, present, published), (0, false, false));
    let folder = elsewhere.path().join(&hash);
    assert_eq!(
        log,
        [format!(
            "Acme Spot 1.gdtf is not on this computer; Lumeton reads it from {}.",
            folder.display()
        )]
    );
    let body = json!({ "fixtureTypeId": fixture_type["id"], "offers": [0] });
    let reason = rejected(&mut session, "fixtureType.addFromSource", &body);
    assert!(
        reason.starts_with("Acme Spot 1.gdtf is not on this computer"),
        "{reason}"
    );

    // The type plays without its file.
    let stage_id = first_stage(&session)["id"].clone();
    let patch = json!({
        "stageId": stage_id, "fixtureTypeId": fixture_type["id"],
        "startAddress": { "kind": "at", "address": { "universe": 1, "address": 1 } },
        "place": { "x": 0.0, "y": 0.0, "z": 0.0 }, "fixtureId": Uuid::new_v4(),
    });
    let fixture_id = patch["fixtureId"].clone();
    applied(&mut session, "fixture.patch", &patch);
    assert_eq!(light_now(&mut renderer).bytes()[0], 0);
    let highlight = json!({ "kind": "highlight", "fixtureIds": [fixture_id] });
    session.respond(UI, &console_message(&highlight.to_string()));
    assert_eq!(light_now(&mut renderer).bytes()[0], 255);
}

#[test]
fn a_file_put_into_or_taken_from_the_folder_of_its_hash_is_seen_and_one_with_other_bytes_is_not() {
    let (_folder, path) = gdtf_file(b"a model");
    let file = std::fs::read(&path).unwrap();
    let store = tempfile::tempdir().unwrap();
    let (mut session, _renderer) = session_with_store(store.path());
    let fixture_type = import_onto_stage(&mut session, &path);
    let show_path = store.path().join("show.lum");
    applied(&mut session, "show.saveAs", &json!({ "path": show_path }));
    let hash = fixture_type["source"]["fileHash"]
        .as_str()
        .unwrap()
        .to_owned();

    let elsewhere = tempfile::tempdir().unwrap();
    let (mut session, _renderer) = session_with_store(elsewhere.path());
    open(&mut session, &show_path);
    assert_eq!(source_files(&session)[0]["present"], false);

    // Another file under the right name is not the file.
    let folder = elsewhere.path().join(&hash);
    std::fs::create_dir_all(&folder).unwrap();
    let wrong = folder.join("Acme Spot 1.gdtf");
    std::fs::write(&wrong, b"other bytes").unwrap();
    let wrong_line = format!(
        "{} is not Acme Spot 1.gdtf: its bytes have another hash than its folder, so Lumeton does not read it.",
        wrong.display()
    );
    let (count, present, log, published) = offers(&mut session, &fixture_type);
    assert_eq!((count, present, published), (0, false, false));
    assert_eq!(log, std::slice::from_ref(&wrong_line));
    assert_eq!(open(&mut session, &show_path), [wrong_line]);

    // The right file under another name is found when the user asks for its offers, and the show
    // goes out again.
    std::fs::remove_file(&wrong).unwrap();
    std::fs::write(folder.join("downloaded.gdtf"), &file).unwrap();
    let (count, present, log, published) = offers(&mut session, &fixture_type);
    assert_eq!((count, present, published), (0, true, true));
    assert_eq!(log, Vec::<String>::new());
    assert_eq!(source_files(&session)[0]["present"], true);

    // The next show that opens looks once more.
    std::fs::remove_dir_all(&folder).unwrap();
    open(&mut session, &show_path);
    assert_eq!(source_files(&session)[0]["present"], false);
}

#[test]
fn a_put_keeps_the_file_a_type_came_from() {
    let (_folder, path) = gdtf_file(b"a model");
    let store = tempfile::tempdir().unwrap();
    let (mut session, _renderer) = session_with_store(store.path());
    let wire_type = import_onto_stage(&mut session, &path);
    let stage_id = first_stage(&session)["id"].clone();

    // The type keeps its source even if the client leaves it out.
    applied(
        &mut session,
        "fixtureType.put",
        &json!({ "stageId": stage_id, "fixtureType": wire_type }),
    );
    let mut unnamed = wire_type.clone();
    unnamed.as_object_mut().unwrap().remove("source");
    unnamed["name"] = json!("Renamed");
    applied(
        &mut session,
        "fixtureType.put",
        &json!({ "stageId": stage_id, "fixtureType": unnamed }),
    );
    let kept = first_stage(&session)["fixtureTypes"][0].clone();
    assert_eq!(kept["name"], "Renamed");
    assert_eq!(kept["source"], wire_type["source"]);

    // Only an import can bring another file.
    let mut other = wire_type;
    other["source"]["fileHash"] = json!("0".repeat(64));
    let reason = rejected(
        &mut session,
        "fixtureType.put",
        &json!({ "stageId": stage_id, "fixtureType": other }),
    );
    assert!(
        reason.ends_with("the file a type comes from changes only with an import."),
        "{reason}"
    );

    // The same for a put of the whole stage.
    let mut stage = first_stage(&session);
    stage["fixtureTypes"][0]
        .as_object_mut()
        .unwrap()
        .remove("source");
    applied(&mut session, "stage.put", &stage);
    let kept = first_stage(&session)["fixtureTypes"][0].clone();
    assert_eq!(
        kept["source"]["fileHash"],
        sha256_hex(&std::fs::read(&path).unwrap())
    );
    let mut stage = first_stage(&session);
    stage["fixtureTypes"][0]["source"]["fileHash"] = json!("0".repeat(64));
    let reason = rejected(&mut session, "stage.put", &stage);
    assert!(
        reason.ends_with("the file a type comes from changes only with an import."),
        "{reason}"
    );
}
