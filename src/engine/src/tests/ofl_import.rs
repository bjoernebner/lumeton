//! Imports from the Open Fixture Library, on small devices written here.

use crate::model::{
    Capability, CapabilityBody, FixturePart, FixtureSource, FixtureType, FixtureTypeEdit,
    SourceFormat,
};
use crate::ofl_import::OflDefinition;
use crate::source_file::{SourceFile, SourceMode, source_offers, with_source_offers};
use crate::type_proposal::{Reason, Remark, TypeHead};
use serde_json::{Value, json};
use uuid::Uuid;

/// A device of the manufacturer Acme.
struct Acme {
    file: Vec<u8>,
    definition: OflDefinition,
}

impl Acme {
    fn with(device: &Value) -> Self {
        let file = device.to_string().into_bytes();
        let definition = OflDefinition::read(&file).unwrap();
        Self { file, definition }
    }

    /// The modes Lumeton can show.
    fn modes(&self) -> Vec<&str> {
        let is_shown = |mode: &&str| self.definition.mode(mode, Uuid::new_v4).unwrap().is_ok();
        self.definition.mode_names().filter(is_shown).collect()
    }

    /// The first mode.
    fn import(&self) -> FixtureType {
        let mode = self.definition.mode_names().next().unwrap();
        let (parts, content) = self.definition.mode(mode, Uuid::new_v4).unwrap().unwrap();
        let name = "device.json".to_owned();
        let head = TypeHead {
            manufacturer: "Acme",
            device: self.definition.device(),
            mode,
            source: Some(FixtureSource::new(
                SourceFormat::Ofl,
                name,
                &self.file,
                mode.to_owned(),
            )),
        };
        content.fixture_type(head, parts, Uuid::new_v4).unwrap()
    }

    /// The type with everything the file still offers.
    fn with_the_rest(&self, fixture_type: &FixtureType) -> FixtureType {
        let source = fixture_type.source.as_ref().unwrap();
        let file = SourceFile::read(SourceFormat::Ofl, &self.file).unwrap();
        let mode = SourceMode::read(&file, source, Uuid::new_v4).unwrap();
        let offers = source_offers(fixture_type, source, &mode).offers;
        let places: Vec<usize> = offers.iter().map(|offer| offer.index).collect();
        with_source_offers(fixture_type, source, &mode, &places, Uuid::new_v4).unwrap()
    }

    /// What the file offers beyond the import.
    fn offered(&self, fixture_type: &FixtureType) -> Vec<String> {
        let source = fixture_type.source.as_ref().unwrap();
        let file = SourceFile::read(SourceFormat::Ofl, &self.file).unwrap();
        let mode = SourceMode::read(&file, source, Uuid::new_v4).unwrap();
        let offers = source_offers(fixture_type, source, &mode);
        let offers = offers.offers.iter();
        offers.map(|offer| name_of(&offer.capability)).collect()
    }
}

/// A Custom capability by its name, any other by its kind.
fn name_of(capability: &Capability) -> String {
    let value = serde_json::to_value(capability).unwrap();
    let name = if value["kind"] == "custom" {
        &value["name"]
    } else {
        &value["kind"]
    };
    name.as_str().unwrap().to_owned()
}

fn names_of(fixture_type: &FixtureType) -> Vec<String> {
    fixture_type.capabilities.iter().map(name_of).collect()
}

/// Its shutter is closed at 0, and it does not say where it rests.
fn spot() -> Value {
    json!({
        "name": "Spot", "categories": ["Moving Head"],
        "wheels": { "Gobo Wheel": { "slots": [
            { "type": "Open" },
            { "type": "Gobo", "resource": "gobos/bubbles" },
            { "type": "Gobo", "name": "Stars" },
        ] } },
        "availableChannels": {
            "Pan": {
                "fineChannelAliases": ["Pan fine"],
                "capability": { "type": "Pan", "angleStart": "0deg", "angleEnd": "540deg" },
            },
            "Tilt": { "capability": { "type": "Tilt", "angleStart": "0deg", "angleEnd": "200deg" } },
            "Dimmer": { "capability": { "type": "Intensity" } },
            "Shutter": { "capabilities": [
                { "dmxRange": [0, 9], "type": "ShutterStrobe", "shutterEffect": "Closed" },
                { "dmxRange": [10, 19], "type": "ShutterStrobe", "shutterEffect": "Open" },
                {
                    "dmxRange": [20, 255], "type": "ShutterStrobe", "shutterEffect": "Strobe",
                    "speedStart": "1Hz", "speedEnd": "20Hz",
                },
            ] },
            "Gobo Wheel": { "capabilities": [
                { "dmxRange": [0, 9], "type": "WheelSlot", "slotNumber": 1 },
                { "dmxRange": [10, 19], "type": "WheelSlot", "slotNumber": 2 },
                { "dmxRange": [20, 29], "type": "WheelSlot", "slotNumber": 3 },
                { "dmxRange": [30, 255], "type": "WheelRotation", "speed": "fast CW" },
            ] },
            "Control": { "capabilities": [
                { "dmxRange": [0, 199], "type": "NoFunction" },
                { "dmxRange": [200, 255], "type": "Maintenance", "comment": "Reset" },
            ] },
        },
        "modes": [{ "name": "Extended", "channels": [
            "Pan", "Pan fine", "Tilt", "Dimmer", "Shutter", "Gobo Wheel", "Control", null,
        ] }],
    })
}

#[test]
fn a_moving_head_comes_with_what_a_show_plays_and_offers_the_rest() {
    let acme = Acme::with(&spot());
    let fixture_type = &acme.import();
    assert_eq!(fixture_type.manufacturer, "Acme");
    // The last channel has no function but counts as an address.
    assert_eq!(fixture_type.name, "Spot 8ch Extended");
    assert_eq!(names_of(fixture_type), ["motion", "dim", "strobe", "gobo"]);
    let images: Vec<Option<&str>> = (fixture_type.capabilities[3].body.settings().iter())
        .map(|setting| setting.image.as_deref())
        .collect();
    assert_eq!(images, [None, Some("gobos/bubbles"), Some("Stars")]);
    // It rests at home with its shutter open, so a Dim is enough for light.
    assert_eq!(fixture_type.defaults, [128, 0, 128, 0, 14, 0, 0, 0]);
    assert_eq!(acme.offered(fixture_type), ["Gobo Wheel Spin", "Control"]);
}

/// Four pixels, with a mode for each list of channels.
fn bar(modes: &Value) -> Value {
    let color = |color: &str| json!({ "capability": { "type": "ColorIntensity", "color": color } });
    json!({
        "name": "Bar", "categories": ["Pixel Bar"],
        "physical": { "matrixPixels": { "dimensions": [200, 50, 50], "spacing": [50, 0, 0] } },
        "matrix": {
            "pixelCount": [4, 1, 1],
            "pixelGroups": { "Left": ["1", "2"], "Middle": ["2", "3"], "Right": ["3", "4"] },
        },
        "availableChannels": {
            "Pan": { "capability": { "type": "Pan", "angleStart": "0deg", "angleEnd": "360deg" } },
            "Strobe": { "capabilities": [
                { "dmxRange": [0, 9], "type": "ShutterStrobe", "shutterEffect": "Closed" },
                { "dmxRange": [10, 255], "type": "ShutterStrobe", "shutterEffect": "Strobe" },
            ] },
            "Dimmer": { "capability": { "type": "Intensity" } },
        },
        "templateChannels": {
            "Red $pixelKey": color("Red"),
            "Green $pixelKey": color("Green"),
            "Dimmer $pixelKey": { "capability": { "type": "Intensity" } },
            "Tilt $pixelKey": {
                "capability": { "type": "Tilt", "angleStart": "0deg", "angleEnd": "90deg" },
            },
        },
        "modes": modes,
    })
}

#[test]
fn every_pixel_a_mode_uses_is_a_part_in_its_place_with_a_color_of_its_own() {
    let each_pixel = json!({
        "insert": "matrixChannels", "repeatFor": "eachPixelXYZ", "channelOrder": "perPixel",
        "templateChannels": ["Red $pixelKey", "Green $pixelKey"],
    });
    let modes = json!([{ "name": "8-channel", "channels": [each_pixel] }]);
    let fixture_type = Acme::with(&bar(&modes)).import();
    let places: Vec<(&str, f64)> = (fixture_type.parts.iter())
        .map(|part| (part.name.as_str(), part.offset.x))
        .collect();
    // A pixel is 20 cm wide and lies 5 cm from the next.
    let expected = [
        ("Pixel 1", -0.375),
        ("Pixel 2", -0.125),
        ("Pixel 3", 0.125),
        ("Pixel 4", 0.375),
    ];
    assert_eq!(places, expected);
    for (part, first) in fixture_type.parts.iter().zip([1, 3, 5, 7]) {
        let color = fixture_type.capabilities.iter().find(|capability| {
            let is_mixer = matches!(capability.body, CapabilityBody::ColorMixer { .. });
            is_mixer && capability.part_id == Some(part.id)
        });
        let mut channels = color.unwrap().body.channels();
        channels.sort_unstable();
        assert_eq!(channels, [first, first + 1], "{}", part.name);
    }
}

#[test]
fn a_mode_lumeton_cannot_show_is_refused_but_not_one_that_rests_dark() {
    let modes = json!([
        { "name": "Crossing", "channels": ["Dimmer Left", "Dimmer Middle"] },
        { "name": "Apart", "channels": ["Dimmer Left", "Dimmer Right"] },
        { "name": "Never open", "channels": ["Dimmer", "Strobe"] },
    ]);
    let acme = Acme::with(&bar(&modes));
    assert_eq!(acme.modes(), ["Apart", "Never open"]);
    let dark = acme.definition.mode("Never open", Uuid::new_v4);
    let (_, content) = dark.unwrap().unwrap();
    let reason = Reason::RestsClosed;
    assert_eq!(content.remarks, [Remark { reason, channel: 2 }]);
}

#[test]
fn heads_on_one_pan_each_keep_their_tilt() {
    let modes = json!([{ "name": "3-channel", "channels": ["Pan", "Tilt Left", "Tilt Right"] }]);
    let fixture_type = Acme::with(&bar(&modes)).import();
    let axes: Vec<(Option<Uuid>, bool, bool)> = (fixture_type.capabilities.iter())
        .map(|capability| {
            let CapabilityBody::Motion { pan, tilt } = &capability.body else {
                panic!("{capability:?}");
            };
            (capability.part_id, pan.is_some(), tilt.is_some())
        })
        .collect();
    let part = |part: &FixturePart| Some(part.id);
    assert_eq!(
        axes,
        [
            (None, true, false),
            (part(&fixture_type.parts[0]), false, true),
            (part(&fixture_type.parts[1]), false, true),
        ]
    );
}

#[test]
fn a_color_wheel_goes_dark_at_its_black_position_when_nothing_else_dims_it() {
    let preset = |from: u32, to: u32, color: &str| json!({ "dmxRange": [from, to], "type": "ColorPreset", "colors": [color] });
    let colors = json!({ "capabilities": [
        preset(0, 9, "#000000"), preset(10, 19, "#ff0000"), preset(20, 255, "#ffffff"),
    ] });
    let channels = json!({
        "Colors": colors,
        "More colors": colors,
        "No black": { "capabilities": [preset(0, 99, "#ff0000"), preset(100, 255, "#ffffff")] },
        "Dimmer": { "capability": { "type": "Intensity" } },
        "Shutter": { "capabilities": [
            { "dmxRange": [0, 99], "type": "ShutterStrobe", "shutterEffect": "Closed" },
            { "dmxRange": [100, 255], "type": "ShutterStrobe", "shutterEffect": "Open" },
        ] },
    });
    for (channel_names, capabilities) in [
        (json!(["Colors"]), &["colorWheel", "virtualDimmer"][..]),
        (json!(["No black"]), &["colorWheel"]),
        (json!(["Colors", "Dimmer"]), &["dim", "colorWheel"]),
        (json!(["Colors", "Shutter"]), &["onOff", "colorWheel"]),
        (
            json!(["Colors", "More colors"]),
            &["colorWheel", "virtualDimmer", "colorWheel", "virtualDimmer"],
        ),
    ] {
        let par = json!({
            "name": "Par", "categories": ["Color Changer"], "availableChannels": channels,
            "modes": [{ "name": "Basic", "channels": channel_names }],
        });
        let fixture_type = Acme::with(&par).import();
        assert_eq!(names_of(&fixture_type), capabilities, "{channel_names}");
        assert_eq!(
            fixture_type.warnings().len(),
            usize::from(capabilities.len() == 1)
        );
    }
}

#[test]
fn a_color_taken_from_the_file_goes_dark_like_one_an_import_creates() {
    let red = json!({ "capability": { "type": "ColorIntensity", "color": "Red" } });
    let colors = json!({ "capabilities": [
        { "dmxRange": [0, 9], "type": "ColorPreset", "colors": ["#000000"] },
        { "dmxRange": [10, 255], "type": "ColorPreset", "colors": ["#ffffff"] },
    ] });
    let dimmer = json!({ "capability": { "type": "Intensity" } });
    let dimmed_mixer = &["colorMixer", "virtualDimmer"][..];
    for (channel_names, created, taken) in [
        (json!(["Red"]), dimmed_mixer, dimmed_mixer),
        (
            json!(["Red", "Dimmer"]),
            &["dim", "colorMixer"],
            &["dim", "colorMixer"],
        ),
        (
            json!(["Wheel"]),
            &["colorWheel", "virtualDimmer"],
            &["colorWheel", "virtualDimmer"],
        ),
        // The import does not know which colors belong together.
        (
            json!(["Red", "More red"]),
            &[],
            &["colorMixer", "virtualDimmer", "colorMixer", "virtualDimmer"],
        ),
    ] {
        let par = json!({
            "name": "Par",
            "availableChannels": { "Red": red, "More red": red, "Wheel": colors, "Dimmer": dimmer },
            "modes": [{ "name": "Basic", "channels": channel_names }],
        });
        let acme = Acme::with(&par);
        let mut fixture_type = acme.import();
        assert_eq!(names_of(&fixture_type), created, "{channel_names}");
        for name in ["colorMixer", "colorWheel"] {
            let color = (fixture_type.capabilities.iter()).find(|one| name_of(one) == name);
            if let Some(id) = color.map(|color| color.id) {
                let remove = FixtureTypeEdit::RemoveCapability(id);
                fixture_type.apply(remove, &mut Uuid::new_v4).unwrap();
            }
        }
        let whole = acme.with_the_rest(&fixture_type);
        assert_eq!(names_of(&whole), taken, "{channel_names}");
        assert_eq!(whole.warnings(), [], "{channel_names}");
    }
}

#[test]
fn a_dimmer_pack_has_a_dim_for_every_channel() {
    let pack = json!({
        "name": "Pack", "categories": ["Dimmer"],
        "availableChannels": {
            "Dimmer 1": { "capability": { "type": "Intensity" } },
            "Dimmer 2": { "capability": { "type": "Intensity" } },
        },
        "modes": [{ "name": "2-channel", "channels": ["Dimmer 1", "Dimmer 2"] }],
    });
    let fixture_type = Acme::with(&pack).import();
    let channels: Vec<Vec<u16>> = (fixture_type.capabilities.iter())
        .map(|capability| capability.body.channels())
        .collect();
    assert_eq!(names_of(&fixture_type), ["dim", "dim"]);
    assert_eq!(channels, [[1], [2]]);
}
