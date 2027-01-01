//! Fixture files of other programs, the way the user brings them in: list the modes, take one, and
//! take more from the file later. The readers have their own tests.

use crate::gdtf_import::test_files as gdtf;
use crate::lightkey_import::test_files::{
    file as lightkey_file, light, mode, profile, single, text, whole,
};
use crate::session::{Reply, Session, test_start};
use crate::tests::common::{self, UI, answer, applied, command, log_of, rejected};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use uuid::Uuid;

/// A PAR with a dimmer, a color and a channel nobody reads, as the website of the OFL gives it.
fn ofl_par() -> String {
    let color = |color: &str| json!({ "capability": { "type": "ColorIntensity", "color": color } });
    let par = json!({
        "name": "PAR", "manufacturerKey": "acme-light", "categories": ["Color Changer"],
        "availableChannels": {
            "Dimmer": { "capability": { "type": "Intensity" } },
            "Red": color("Red"),
            "Green": color("Green"),
            "Programs": { "capability": { "type": "Effect", "effectName": "Rainbow" } },
        },
        "modes": [{ "name": "4ch", "channels": ["Dimmer", "Red", "Green", "Programs"] }],
    });
    par.to_string()
}

/// The same PAR from the fixture editor of QLC+.
fn qlc_par() -> String {
    let channels = [
        ("Dimmer", "IntensityDimmer"),
        ("Red", "IntensityRed"),
        ("Green", "IntensityGreen"),
    ];
    let preset =
        |(name, preset): (&str, &str)| format!(r#"<Channel Name="{name}" Preset="{preset}"/>"#);
    let channels: String = channels.into_iter().map(preset).collect();
    qlc_fixture(&format!(
        r#"{channels}<Channel Name="Programs"><Group Byte="0">Effect</Group><Capability Min="0" Max="255">Rainbow</Capability></Channel>
        <Mode Name="4ch"><Channel Number="0">Dimmer</Channel><Channel Number="1">Red</Channel><Channel Number="2">Green</Channel><Channel Number="3">Programs</Channel></Mode>"#
    ))
}

fn qlc_fixture(content: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE FixtureDefinition>
<FixtureDefinition xmlns="http://www.qlcplus.org/FixtureDefinition">
 <Manufacturer>Acme</Manufacturer><Model>PAR</Model><Type>Color Changer</Type>{content}
</FixtureDefinition>"#
    )
}

/// The same PAR from Lightkey.
fn lightkey_par() -> Vec<u8> {
    let capabilities = vec![
        whole("LXIntensityCapability", 1),
        light(2, "Red"),
        light(3, "Green"),
        whole("LXCustomCapability", 4).with("customName", text("Programs")),
    ];
    let par = profile(single(), vec![mode(4, capabilities)]);
    lightkey_file(par.with("name", text("PAR")))
}

struct Desk {
    folder: TempDir,
    session: Session,
}

impl Desk {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let (session, _) = Session::new(test_start(folder.path())).unwrap();
        Self { folder, session }
    }

    fn file(&self, name: &str, content: impl AsRef<[u8]>) -> PathBuf {
        let path = self.folder.path().join(name);
        std::fs::write(&path, content).unwrap();
        path
    }

    /// The answer with the modes, or why there is none.
    fn modes(&mut self, path: &Path) -> Result<Value, String> {
        let body = json!({ "path": path }).to_string();
        let read = command("fixtureType.readFileModes", &body);
        match self.session.respond(UI, &read).reply {
            Reply::Ack(ack) => Err(ack.error.unwrap()),
            reply => Ok(answer(reply)),
        }
    }

    /// Why the file gives nothing, without its path.
    fn refusal(&mut self, name: &str, text: &str) -> String {
        let path = self.file(name, text);
        let reason = self.modes(&path).unwrap_err();
        reason.replace(path.to_str().unwrap(), "<path>")
    }

    /// The only Log line, for a file with one mode that Lumeton cannot show.
    fn left_out(&mut self, name: &str, text: &str) -> String {
        let path = self.file(name, text);
        let answer = self.modes(&path).unwrap();
        assert_eq!(answer["modes"], json!([]));
        let [line] = log_of(&answer).try_into().unwrap();
        line
    }
}

#[test]
fn a_file_of_every_program_becomes_a_type_and_offers_the_rest() {
    for (name, content, format, manufacturer) in [
        ("par.json", ofl_par().into_bytes(), "ofl", "acme-light"),
        ("PAR.QXF", qlc_par().into_bytes(), "qlcPlus", "Acme"),
        ("par.lightkeyfxt", lightkey_par(), "lightkey", "Acme"),
    ] {
        let mut desk = Desk::new();
        let path = desk.file(name, &content);
        let modes = desk.modes(&path).unwrap();
        assert_eq!(modes["modes"], json!([{ "name": "4ch", "channels": 4 }]));
        assert_eq!(log_of(&modes), Vec::<String>::new());
        let programs =
            "PAR, 4ch: no function on channel 4: Lumeton cannot tell from the file what is there";

        let stage_id = common::show_json(&desk.session)["stages"][0]["id"].clone();
        let copy_id = Uuid::new_v4();
        let body = json!({ "stageId": stage_id, "path": path, "mode": "4ch", "copyId": copy_id });
        let ack = applied(&mut desk.session, "fixtureType.importFile", &body);
        assert_eq!(ack.log, [programs]);
        let message = common::show_message_json(&desk.session);
        let made = message["show"]["stages"][0]["fixtureTypes"][0].clone();
        assert_eq!(made["name"], "PAR 4ch");
        assert_eq!(made["manufacturer"], manufacturer);
        assert_eq!(made["source"]["format"], format);
        assert_eq!(made["source"]["fileName"], name);
        let kinds: Vec<&Value> = (made["capabilities"].as_array().unwrap().iter())
            .map(|capability| &capability["kind"])
            .collect();
        assert_eq!(kinds, ["dim", "colorMixer"], "{format}");
        // The programs stay in the file, which lies in the store now.
        let counts = json!({ copy_id.to_string(): 1 });
        assert_eq!(message["sourceOfferCounts"], counts, "{format}");
        let body = json!({ "fixtureTypeId": copy_id, "offers": [2] });
        applied(&mut desk.session, "fixtureType.addFromSource", &body);

        let body = json!({ "kind": "fixtureType", "path": path, "mode": "4ch" });
        let ack = applied(&mut desk.session, "library.importFile", &body);
        assert!(ack.library_entry_id.is_some());
    }
}

#[test]
fn a_file_that_gives_no_type_says_what_is_wrong_and_what_to_do() {
    let mut desk = Desk::new();
    let manufacturers = json!({ "acme": { "name": "Acme", "website": "https://acme.example" } });
    assert_eq!(
        desk.refusal("manufacturers.json", &manufacturers.to_string()),
        "<path> cannot be imported: it is no fixture of the Open Fixture Library. Download the fixture there, as Open Fixture Library JSON. (it has no name or no modes)"
    );
    let moved =
        json!({ "name": "ts60", "redirectTo": "cameo/ts-60-rgbw", "reason": "FixtureRenamed" });
    assert_eq!(
        desk.refusal("ts60.json", &moved.to_string()),
        "<path> cannot be imported: the fixture has another name in the Open Fixture Library. Download cameo/ts-60-rgbw there."
    );
    let reason = desk.refusal("list.json", "[1, 2]");
    assert!(reason.contains("it is no fixture of the Open Fixture Library, or it is damaged."));
    let reason = desk.refusal(
        "page.qxf",
        "<!DOCTYPE html><html><body>Log in</body></html>",
    );
    assert!(reason.starts_with(
        "<path> cannot be imported: it is no fixture file of QLC+, or it is damaged. Look for another version of the file. ("
    ), "{reason}");
    assert_eq!(
        desk.refusal("page.lightkeyfxt", "<!DOCTYPE html>"),
        "<path> cannot be imported: it is no fixture profile of Lightkey, maybe a web page saved in its place. Download it again. (it holds no property list)"
    );
    assert_eq!(
        desk.refusal("empty.qxf", &qlc_fixture("")),
        "<path> cannot be imported: it has no DMX mode, so there is nothing to import. Look for another version of the file."
    );
    assert_eq!(
        desk.refusal("notes.txt", "PAR"),
        "<path> cannot be imported: Lumeton reads fixture files of GDTF (.gdtf), QLC+ (.qxf), the Open Fixture Library (.json) and Lightkey (.lightkeyfxt)."
    );
    // A mode repeats a text for every channel and part.
    let endless = "x".repeat(1001);
    let reason = desk.refusal("endless.json", &ofl_par().replace("PAR", &endless));
    assert!(reason.contains("it holds a text far longer than any in a real fixture"));
    let reason = desk.refusal("endless.qxf", &qlc_par().replace("Programs", &endless));
    assert!(reason.contains("it holds a text far longer than any in a real fixture"));
    let endless = gdtf::simple("Base", 1, &endless);
    let endless = gdtf::plain(&gdtf::mode("1ch", "Base", &endless));
    let namespaces: String = (0..101)
        .map(|at| format!(r#" xmlns:n{at}="{at}""#))
        .collect();
    let namespaces = gdtf::plain("").replace("<Wheels", &format!("<Wheels{namespaces}"));
    for description in [endless, namespaces] {
        let path = desk.folder.path().join("endless.gdtf");
        gdtf::write_gdtf(&path, &description, &[]);
        let reason = desk.modes(&path).unwrap_err();
        assert!(
            reason.contains("it unpacks to far more than any real GDTF file"),
            "{reason}"
        );
    }
    let unnamed = desk.file("par.json", ofl_par());
    let body = json!({ "kind": "fixtureType", "path": unnamed });
    let reason = rejected(&mut desk.session, "library.importFile", &body);
    assert!(reason.contains("one DMX mode at a time"), "{reason}");
}

/// Each file is small and stands for far more than any real fixture.
#[test]
fn a_file_that_multiplies_itself_leaves_out_its_mode() {
    let mut desk = Desk::new();
    let device = |more: Value, channel: Value| {
        let mut device = json!({
            "name": "Wall", "availableChannels": {},
            "modes": [{ "name": "m", "channels": [channel] }],
        });
        let fields = device.as_object_mut().unwrap();
        fields.extend(more.as_object().unwrap().clone());
        device.to_string()
    };
    let numbered = |count: usize| (0..count).map(|number| number.to_string());
    let templates: serde_json::Map<String, Value> = numbered(1000)
        .map(|name| {
            (
                format!("{name} $pixelKey"),
                json!({ "capability": { "type": "Intensity" } }),
            )
        })
        .collect();
    let too_big = "its fixture has far more pixels or pixel groups than any real one";
    let matrix = json!({ "matrix": { "pixelCount": [1000, 1000, 1] } });
    let line = desk.left_out("pixels.json", &device(matrix, Value::Null));
    assert!(line.contains(too_big), "{line}");
    let matrix = json!({ "matrix": { "pixelCount": [64, 64, 1] }, "templateChannels": templates });
    let line = desk.left_out("templates.json", &device(matrix, Value::Null));
    assert!(line.contains(too_big), "{line}");

    let aliases: Vec<String> = numbered(5)
        .map(|byte| format!("Fine {byte} $pixelKey"))
        .collect();
    let template = json!({ "fineChannelAliases": aliases, "capability": { "type": "Intensity" } });
    let matrix = json!({
        "matrix": { "pixelCount": [64, 64, 1] }, "templateChannels": { "Dim $pixelKey": template },
    });
    let line = desk.left_out("aliases.json", &device(matrix, Value::Null));
    assert!(line.contains(too_big), "{line}");

    let ranges: Vec<Value> = (0..200)
        .map(|value| json!({ "dmxRange": [value, value], "type": "Generic" }))
        .collect();
    let functions = json!({
        "matrix": { "pixelCount": [100, 1, 1] },
        "templateChannels": { "Program $pixelKey": { "capabilities": ranges } },
    });
    let repeated = json!({
        "insert": "matrixChannels", "repeatFor": "eachPixelXYZ", "channelOrder": "perPixel",
        "templateChannels": ["Program $pixelKey"],
    });
    let line = desk.left_out("functions.json", &device(functions, repeated));
    assert!(
        line.contains("far more functions than those of any real fixture"),
        "{line}"
    );

    let beyond = "it needs more than the 512 channels of a universe";
    let names: Vec<String> = numbered(20_000).collect();
    let repeated = json!({
        "insert": "matrixChannels", "repeatFor": names, "channelOrder": "perPixel",
        "templateChannels": names,
    });
    let line = desk.left_out("repeated.json", &device(json!({}), repeated));
    assert!(line.contains(beyond), "{line}");
    let same = r#"<Channel Number="0">Dimmer</Channel>"#.repeat(600);
    let same =
        format!(r#"<Channel Name="Dimmer" Preset="IntensityDimmer"/><Mode Name="m">{same}</Mode>"#);
    let line = desk.left_out("same.qxf", &qlc_fixture(&same));
    assert!(line.contains(beyond), "{line}");

    // Only the channel stays unread, as with every mistake of a GDTF file.
    let cells: String = (1..=200)
        .map(|at| {
            format!(
                r#"<GeometryReference Name="Cell {at}" Geometry="Cell"><Break DMXOffset="{at}"/></GeometryReference>"#
            )
        })
        .collect();
    let geometries = format!(r#"<Geometry Name="Base">{cells}</Geometry><Geometry Name="Cell"/>"#);
    let sets: String = (0..100)
        .map(|at| format!(r#"<ChannelSet Name="Set" DMXFrom="{at}/1"/>"#))
        .collect();
    let zoom =
        format!(r#"<ChannelFunction Attribute="Zoom" DMXFrom="0/1">{sets}</ChannelFunction>"#);
    let modes = gdtf::mode("200ch", "Base", &gdtf::channel("Cell", "1", "Zoom", &zoom));
    let path = desk.folder.path().join("cells.gdtf");
    gdtf::write_gdtf(
        &path,
        &gdtf::description("1.2", "", &geometries, &modes),
        &[],
    );
    let body = json!({ "kind": "fixtureType", "path": path, "mode": "200ch" });
    let ack = applied(&mut desk.session, "library.importFile", &body);
    let line = &ack.log[0];
    assert!(
        line.ends_with("the file lists far more there than any real fixture has"),
        "{line}"
    );

    // A type with parts nested this deep could be saved, but not opened again.
    let groups: serde_json::Map<String, Value> = (1..=80)
        .map(|size| {
            (
                format!("first {size}"),
                json!({ "x": [format!("<={size}")] }),
            )
        })
        .collect();
    let channels: Vec<String> = groups.keys().cloned().collect();
    let nested = json!({
        "matrix": { "pixelCount": [100, 1, 1], "pixelGroups": groups },
        "templateChannels": { "Dim $pixelKey": { "capability": { "type": "Intensity" } } },
    });
    let repeated = json!({
        "insert": "matrixChannels", "repeatFor": channels, "channelOrder": "perPixel",
        "templateChannels": ["Dim $pixelKey"],
    });
    let line = desk.left_out("nested.json", &device(nested, repeated));
    assert!(line.contains("Parts nest more than 50 deep."), "{line}");
}
