//! Imports of whole GDTF files, built here. The tests in `gdtf_import/mod.rs` cover the reader.

use crate::dmx::{ColorSpace, MixerColor};
use crate::gdtf_import::GdtfFileError;
use crate::gdtf_import::test_files::{
    NO_MOVE, channel, description, function, mode, plain, simple, write_gdtf,
};
use crate::library::{Library, LibraryEntryContent};
use crate::model::LevelPlay;
use crate::model::{
    AxisDegrees, AxisLengths, Capability, CapabilityBody, ChannelRange, Channels, FixturePart,
    FixtureType, MotionAxis, Setting, SourceFormat,
};
use crate::protocol::Ack;
use crate::session::Reply;
use crate::session::{Session, test_start};
use crate::source_file::{
    FixtureFileMode, FixtureFileModes, ImportError, ImportedType, SourceFile, SourceFileError,
    SourceMode, fixture_file_modes, import_fixture_file, source_offers,
};
use crate::tests::common::{self, UI, answer, log_of, path_json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use uuid::Uuid;

/// With the pictures of its wheels. The folder lives as long as the test.
fn gdtf_file(description: &str, wheel_media: &[(&str, Vec<u8>)]) -> (TempDir, PathBuf) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("spot.gdtf");
    write_gdtf(&path, description, wheel_media);
    (folder, path)
}

/// The first mode that Lumeton can show.
fn import(description: &str) -> ImportedType {
    let (_folder, path) = gdtf_file(description, &[]);
    let modes = fixture_file_modes(&path, Uuid::new_v4).unwrap().modes;
    import_mode(&path, &modes[0].name)
}

/// Also keeps the file for [`file_of`].
fn import_mode(path: &Path, mode: &str) -> ImportedType {
    let import = import_fixture_file(path, mode, Uuid::new_v4).unwrap();
    let hash = import
        .fixture_type
        .source
        .as_ref()
        .unwrap()
        .file_hash
        .clone();
    FILES.with_borrow_mut(|files| files.insert(hash, import.bytes.clone()));
    import
}

thread_local! {
    /// The imported files by hash, in place of a store.
    static FILES: RefCell<HashMap<String, Vec<u8>>> = RefCell::default();
}

fn file_of(fixture_type: &FixtureType) -> SourceFile {
    let hash = &fixture_type.source.as_ref().unwrap().file_hash;
    let bytes = FILES.with_borrow(|files| files[hash].clone());
    read_gdtf(&bytes).unwrap()
}

fn read_gdtf(file: &[u8]) -> Result<SourceFile, SourceFileError> {
    SourceFile::read(SourceFormat::Gdtf, file)
}

/// The type of the first mode. The import must give no Log line.
fn imported(description: &str) -> FixtureType {
    let ImportedType {
        fixture_type,
        log_lines,
        ..
    } = import(description);
    assert_eq!(log_lines, Vec::<String>::new());
    fixture_type
}

/// The only Log line, for a file with one mode that Lumeton cannot show.
fn rejection(description: &str) -> String {
    let (_folder, path) = gdtf_file(description, &[]);
    let FixtureFileModes {
        modes,
        mut log_lines,
    } = fixture_file_modes(&path, Uuid::new_v4).unwrap();
    assert_eq!(modes, []);
    assert_eq!(log_lines.len(), 1, "{log_lines:?}");
    log_lines.remove(0)
}

/// What the stored file offers beyond the import, in the order of the file.
fn offered(fixture_type: &FixtureType) -> Vec<Capability> {
    let source = fixture_type.source.as_ref().unwrap();
    let mode = SourceMode::read(&file_of(fixture_type), source, Uuid::new_v4).unwrap();
    let offers = source_offers(fixture_type, source, &mode);
    assert_eq!(offers.log_lines, Vec::<String>::new());
    let offered = offers.offers.into_iter();
    offered.map(|offer| offer.capability).collect()
}

/// A Custom one by its name, any other by its kind.
fn capability<'a>(fixture_type: &'a FixtureType, name: &str) -> &'a Capability {
    fixture_type
        .capabilities
        .iter()
        .find(|item| item.shown_name() == name)
        .unwrap()
}

/// The channel at this place in the file, from 1.
fn ch_of(fixture_type: &FixtureType, place: usize) -> Channels {
    let SourceFile::Gdtf(file) = file_of(fixture_type) else {
        panic!("a GDTF file");
    };
    let mode = &fixture_type.source.as_ref().unwrap().mode;
    let (_, content) = file
        .mode(mode, Uuid::new_v4, &mut Vec::new())
        .unwrap()
        .unwrap();
    Channels::of_channels(&content.channels[place - 1].offsets).unwrap()
}

/// The whole range of the channel at this place in the file, from 1.
fn whole(fixture_type: &FixtureType, place: usize) -> ChannelRange {
    let ch = ch_of(fixture_type, place);
    ChannelRange::new(ch, 0, ch.full())
}

fn part<'a>(fixture_type: &'a FixtureType, name: &str) -> &'a FixturePart {
    fn find<'a>(parts: &'a imbl::Vector<FixturePart>, name: &str) -> Option<&'a FixturePart> {
        parts.iter().find_map(|part| {
            if part.name == name {
                Some(part)
            } else {
                find(&part.parts, name)
            }
        })
    }
    find(&fixture_type.parts, name).unwrap()
}

/// In the order of the type.
fn bodies<'a>(fixture_type: &'a FixtureType, part: &FixturePart) -> Vec<&'a CapabilityBody> {
    fixture_type
        .capabilities
        .iter()
        .filter(|capability| capability.part_id == Some(part.id))
        .map(|capability| &capability.body)
        .collect()
}

/// Those of the fixture itself.
fn own_bodies(fixture_type: &FixtureType) -> Vec<&CapabilityBody> {
    fixture_type
        .capabilities
        .iter()
        .filter(|capability| capability.part_id.is_none())
        .map(|capability| &capability.body)
        .collect()
}

#[test]
fn every_mode_of_a_file_is_a_fixture_type_of_its_own() {
    let modes = [
        mode("3 Channel", "Base", &simple("Base", 1, "Dimmer")),
        mode(
            "Extended",
            "Base",
            &[simple("Base", 1, "Dimmer"), simple("Base", 2, "Zoom")].concat(),
        ),
    ]
    .concat();
    let (_folder, path) = gdtf_file(&plain(&modes), &[]);
    let listed = fixture_file_modes(&path, Uuid::new_v4).unwrap();
    assert_eq!(listed.log_lines, Vec::<String>::new());
    let mode_of = |name: &str, channels: usize| FixtureFileMode {
        name: name.to_owned(),
        channels,
    };
    assert_eq!(
        listed.modes,
        [mode_of("3 Channel", 1), mode_of("Extended", 2)]
    );
    // Each mode is a type of its own, named by device and number of channels, and keeps the name of
    // the mode.
    let types: Vec<FixtureType> = listed
        .modes
        .iter()
        .map(|mode| import_mode(&path, &mode.name).fixture_type)
        .collect();
    let told: Vec<_> = types
        .iter()
        .map(|fixture_type| {
            let kinds: Vec<_> = fixture_type
                .capabilities
                .iter()
                .map(Capability::shown_name)
                .collect();
            let source = fixture_type.source.as_ref().unwrap();
            (
                fixture_type.manufacturer.as_str(),
                fixture_type.name.as_str(),
                source.mode.as_str(),
                fixture_type.channel_count(),
                kinds,
            )
        })
        .collect();
    assert_eq!(
        told,
        [
            ("Acme", "Spot 1 1ch 3 Channel", "3 Channel", 1, vec!["Dim"]),
            (
                "Acme",
                "Spot 1 2ch Extended",
                "Extended",
                2,
                vec!["Dim", "Zoom"]
            )
        ]
    );
    assert_ne!(types[0].id, types[1].id);
    assert_ne!(types[0].capabilities[0].id, types[1].capabilities[0].id);
    let source = types[0].source.as_ref().unwrap();
    assert_eq!(source.file_name, "spot.gdtf");
    assert_eq!(source.file_hash.len(), 64);
    assert_eq!(
        source.file_hash,
        types[1].source.as_ref().unwrap().file_hash
    );
    let error = import_fixture_file(&path, "Nope", Uuid::new_v4)
        .unwrap_err()
        .to_string();
    assert!(error.ends_with("has no DMX mode \"Nope\"."), "{error}");
}

#[test]
fn a_channel_without_an_address_is_no_channel() {
    let channels = [
        channel(
            "Base",
            "",
            "Pan",
            &function("Pan", r#"PhysicalFrom="-270" PhysicalTo="270""#),
        ),
        simple("Base", 1, "ColorAdd_R"),
    ]
    .concat();
    let fixture_type = imported(&plain(&mode("1ch", "Base", &channels)));
    assert_eq!(fixture_type.channel_count(), 1);
    // No Motion without an address; the color has its virtual dimmer.
    assert!(matches!(
        own_bodies(&fixture_type)[..],
        [
            CapabilityBody::ColorMixer { .. },
            CapabilityBody::VirtualDimmer { .. }
        ]
    ));
}

#[test]
fn an_address_without_a_channel_is_a_channel_that_rests_at_0() {
    let bright =
        r#"<ChannelFunction Name="Dimmer" Attribute="Dimmer" DMXFrom="0/1" Default="255/1"/>"#;
    let channels = [
        channel("Base", "1", "Dimmer", bright),
        simple("Base", 4, "Zoom"),
    ]
    .concat();
    let fixture_type = imported(&plain(&mode("m", "Base", &channels)));
    assert_eq!(fixture_type.defaults, [255, 0, 0, 0]);
    let zoom = ch_of(&fixture_type, 2);
    assert_eq!(zoom.channels().collect::<Vec<_>>(), [4]);
}

#[test]
fn a_dimmer_without_an_address_scales_the_default_of_the_channels_it_multiplies() {
    let red =
        r#"<ChannelFunction Name="Red" Attribute="ColorAdd_R" DMXFrom="0/1" Default="255/1"/>"#;
    let green =
        r#"<ChannelFunction Name="Green" Attribute="ColorAdd_G" DMXFrom="0/1" Default="255/1"/>"#;
    let dimmer =
        r#"<ChannelFunction Name="Dimmer" Attribute="Dimmer" DMXFrom="0/1" Default="0/1"/>"#;
    let channels = [
        channel("Base", "", "Dimmer", dimmer),
        channel("Base", "1", "ColorAdd_R", red),
        channel("Base", "2", "ColorAdd_G", green),
    ]
    .concat();
    let relation = r#"<Relation Name="Dim Red" Master="Base_Dimmer" Follower="Base_ColorAdd_R.ColorAdd_R.Red" Type="Multiply"/>"#;
    let modes = format!(
        r#"<DMXMode Name="2ch" Geometry="Base"><DMXChannels>{channels}</DMXChannels><Relations>{relation}</Relations></DMXMode>"#
    );
    let fixture_type = imported(&plain(&modes));
    // Red rests at its default times that of the dimmer; green has no relation.
    assert_eq!(fixture_type.defaults, [0, 255]);
}

#[test]
fn a_mode_with_a_channel_of_four_bytes_is_not_offered_and_the_other_modes_are() {
    let modes = [
        mode(
            "Fine",
            "Base",
            &channel("Base", "1,2,3,4", "Pan", &function("Pan", "")),
        ),
        mode("Coarse", "Base", &simple("Base", 1, "Pan")),
    ]
    .concat();
    let (_folder, path) = gdtf_file(&plain(&modes), &[]);
    let listed = fixture_file_modes(&path, Uuid::new_v4).unwrap();
    let left_out = "Spot 1, Fine cannot be imported: one of its channels uses 4 DMX addresses, and Lumeton plays up to 3 (channel \"Pan\" on \"Base\"). Choose another mode.";
    assert_eq!(listed.log_lines, [left_out]);
    let names: Vec<&str> = listed.modes.iter().map(|mode| mode.name.as_str()).collect();
    assert_eq!(names, ["Coarse"]);
    let error = import_fixture_file(&path, "Fine", Uuid::new_v4)
        .unwrap_err()
        .to_string();
    assert_eq!(error, left_out);
}

#[test]
fn a_mode_without_a_name_and_a_second_mode_of_a_name_are_left_out_with_a_line() {
    let one = simple("Base", 1, "Dimmer");
    let two = [simple("Base", 1, "Dimmer"), simple("Base", 2, "Zoom")].concat();
    let modes = [
        mode("", "Base", &one),
        mode("A", "Base", &one),
        mode("A", "Base", &two),
    ]
    .concat();
    let (_folder, path) = gdtf_file(&plain(&modes), &[]);
    let listed = fixture_file_modes(&path, Uuid::new_v4).unwrap();
    let first = FixtureFileMode {
        name: "A".to_owned(),
        channels: 1,
    };
    assert_eq!(listed.modes, [first]);
    assert_eq!(
        listed.log_lines,
        [
            "Spot 1: left out DMX mode 1 of the file, which has no name",
            "Spot 1, A: left out a second DMX mode of this name",
        ]
    );
    // The type is named by the device, so a device without a name gives nothing.
    let no_device = plain(&mode("A", "Base", &one)).replace(r#"Name="Spot 1""#, r#"Name="""#);
    let (_folder, path) = gdtf_file(&no_device, &[]);
    let error = fixture_file_modes(&path, Uuid::new_v4).unwrap_err();
    assert!(
        matches!(
            error,
            ImportError::Unreadable {
                source: SourceFileError::DeviceWithoutName,
                ..
            }
        ),
        "{error}"
    );
}

/// "Base" with a geometry reference for each address, to a "Cell" that holds `inside`.
fn repeated_cell(addresses: &[&str], inside: &str) -> String {
    let cells = addresses.iter().map(|address| {
        format!(
            r#"<GeometryReference Name="Cell {address}" Geometry="Cell"><Break DMXOffset="{address}"/></GeometryReference>"#
        )
    });
    let cells: String = cells.collect();
    format!(r#"<Geometry Name="Base">{cells}</Geometry><Geometry Name="Cell">{inside}</Geometry>"#)
}

#[test]
fn a_mode_lumeton_cannot_patch_is_left_out_with_the_reason() {
    let rejected = |root: &str, channels: &str| {
        let geometries = repeated_cell(&["2", "1.4"], "");
        let rejection = rejection(&description(
            "1.2",
            "",
            &geometries,
            &mode("m", root, channels),
        ));
        let reason = rejection.strip_prefix("Spot 1, m cannot be imported: ");
        let reason =
            reason.and_then(|text| text.strip_suffix(" Look for another version of the file."));
        reason.unwrap_or(&rejection).to_owned()
    };
    let dimmer = simple("Base", 1, "Dimmer");
    let same_address = [dimmer, simple("Base", 1, "Zoom")].concat();
    assert_eq!(
        rejected("Base", &same_address),
        "two of its channels share DMX address 1 (channel \"Dimmer\" on \"Base\" and channel \"Zoom\" on \"Base\")."
    );
    let second_break = same_address.replace(
        r#"DMXBreak="1" Offset="1" Geometry="Base" Highlight="None"><LogicalChannel Attribute="Zoom">"#,
        r#"DMXBreak="2" Offset="1" Geometry="Base" Highlight="None"><LogicalChannel Attribute="Zoom">"#,
    );
    assert_eq!(
        rejected("Base", &second_break),
        "it needs several start addresses, and a fixture in Lumeton has one (DMX breaks 1 and 2)."
    );
    assert_eq!(
        rejected("Base", &simple("Cell", 1, "Dimmer")),
        "it writes a DMX address in a form Lumeton does not read (\"1.4\" for channel \"Dimmer\" on \"Cell 1_4\")."
    );
    assert_eq!(
        rejected("Base", &simple("Base", 513, "Dimmer")),
        "it needs more than the 512 channels of a universe (channel \"Dimmer\" on \"Base\" is at 513)."
    );
    assert_eq!(
        rejected("Base", &channel("Base", "", "Pan", &function("Pan", ""))),
        "none of its channels has a DMX address."
    );
    assert_eq!(
        rejected("Top", &simple("Top", 1, "Dimmer")),
        "its parts are missing in the file (geometry \"Top\")."
    );
}

fn file_error(description: &str) -> SourceFileError {
    let (_folder, path) = gdtf_file(description, &[]);
    match fixture_file_modes(&path, Uuid::new_v4).unwrap_err() {
        ImportError::Unreadable { source, .. } => source,
        other => panic!("{other}"),
    }
}

#[test]
fn a_file_the_reader_cannot_read_is_rejected_as_a_whole() {
    let folder = tempfile::tempdir().unwrap();
    let no_archive = folder.path().join("text.gdtf");
    std::fs::write(&no_archive, "not a zip archive").unwrap();
    let error = fixture_file_modes(&no_archive, Uuid::new_v4)
        .unwrap_err()
        .to_string();
    let said = format!(
        "{} cannot be imported: it is no GDTF file, maybe a web page saved in its place. Download it again. (",
        no_archive.display()
    );
    assert!(error.starts_with(&said), "{error}");

    let missing = folder.path().join("missing.gdtf");
    let error = import_fixture_file(&missing, "1ch", Uuid::new_v4)
        .unwrap_err()
        .to_string();
    assert!(error.contains("could not be opened"), "{error}");

    assert!(matches!(file_error(&plain("")), SourceFileError::NoModes));
    let one = mode("1ch", "Base", &simple("Base", 1, "Dimmer"));
    let cut_off = plain(&one).replace("</GDTF>", "");
    assert!(matches!(
        file_error(&cut_off),
        SourceFileError::Gdtf(GdtfFileError::Damaged(_))
    ));
}

#[test]
fn a_file_built_to_grow_without_end_is_rejected() {
    let one = mode("1ch", "Base", &simple("Base", 1, "Dimmer"));
    let nested = |levels: usize| {
        let inside = [
            r#"<Geometry Name="Deep">"#.repeat(levels),
            "</Geometry>".repeat(levels),
        ];
        format!(r#"<Geometry Name="Base">{}</Geometry>"#, inside.concat())
    };
    let of = |geometries: &str| description("1.2", "", geometries, &one);
    assert!(matches!(
        file_error(&of(&nested(100_000))),
        SourceFileError::Gdtf(GdtfFileError::TooDeep)
    ));
    // Each of the 200 references brings its own 100 parts.
    let many = repeated_cell(&["1"; 200], &r#"<Beam Name="Lens"/>"#.repeat(100));
    let rejection = rejection(&of(&many));
    assert!(rejection.contains("more than 10000 parts"), "{rejection}");
}

#[test]
fn a_slot_color_that_is_none_costs_only_the_color_of_its_position() {
    let colors = COLOR_WHEEL.replace("0.6401,0.3300,21.26", "-nan(ind),0.3300,21.26");
    let wheel = channel("Base", "1", "Color1", &wheel_function("Color1"));
    let import = import(&description(
        "1.2",
        &colors,
        r#"<Geometry Name="Base"/>"#,
        &mode("1ch", "Base", &wheel),
    ));
    let CapabilityBody::ColorWheel { settings, .. } = &import.fixture_type.capabilities[0].body
    else {
        panic!("{:?}", import.fixture_type.capabilities);
    };
    let has_color: Vec<_> = (settings.iter())
        .map(|setting| (setting.name.as_str(), setting.color.is_some()))
        .collect();
    assert_eq!(
        has_color,
        [
            ("Open", true),
            ("Red", false),
            ("Blue", true),
            ("Spin", false)
        ],
        "{settings:?}"
    );
    assert_eq!(
        import.log_lines,
        [
            "Spot 1, 1ch: channel \"Color1\" on \"Base\": \"Red\" has no color, because \"-nan(ind),0.3300,21.26\" is none"
        ]
    );
}

const COLOR_WHEEL: &str = r#"<Wheel Name="Colors">
      <Slot Name="Open" Color="0.3127,0.3290,100"/>
      <Slot Name="Red" Color="0.6401,0.3300,21.26"/>
      <Slot Name="Blue" Color="0.1500,0.0600,7.2"/>
    </Wheel>"#;

fn wheel_function(attribute: &str) -> String {
    format!(
        r#"<ChannelFunction Name="Color" Attribute="{attribute}" DMXFrom="0/1" Wheel="Colors">
          <ChannelSet Name="Open" DMXFrom="0/1" WheelSlotIndex="1"/>
          <ChannelSet Name="Red" DMXFrom="10/1" WheelSlotIndex="2"/>
          <ChannelSet Name="Blue" DMXFrom="20/1" WheelSlotIndex="3"/>
          <ChannelSet Name="Spin" DMXFrom="30/1" WheelSlotIndex="0"/>
        </ChannelFunction>"#
    )
}

/// Name, DMX values and color (hue in degrees, saturation in percent) of a setting.
type Position<'a> = (&'a str, u32, u32, Option<(f32, f64)>);

fn positions(settings: &[Setting]) -> Vec<Position<'_>> {
    settings
        .iter()
        .map(|slot| {
            let color = slot.color.map(|color| color.color());
            let color = color.map(|color| {
                (
                    (color.hue().fraction() * 360.0).round(),
                    (f64::from(color.saturation().fraction()) * 100.0).round(),
                )
            });
            (slot.name.as_str(), slot.dmx_from, slot.dmx_to, color)
        })
        .collect()
}

const WHEEL_POSITIONS: [Position<'static>; 4] = [
    ("Open", 0, 9, Some((0.0, 0.0))),
    ("Red", 10, 19, Some((0.0, 100.0))),
    ("Blue", 20, 29, Some((240.0, 100.0))),
    ("Spin", 30, 255, None),
];

#[test]
fn a_color_wheel_is_a_color_with_its_positions_as_settings() {
    let base = format!(r#"<Geometry Name="Base" Position="{NO_MOVE}"/>"#);
    let channels = channel("Base", "1", "Color1", &wheel_function("Color1"));
    let fixture_type = imported(&description(
        "1.2",
        COLOR_WHEEL,
        &base,
        &mode("1ch", "Base", &channels),
    ));
    // Nothing else to dim, so no Dim.
    let [CapabilityBody::ColorWheel { ch, settings }] = own_bodies(&fixture_type)[..] else {
        panic!("{:?}", own_bodies(&fixture_type));
    };
    assert_eq!(*ch, Channels::of_8_bit(1));
    assert_eq!(positions(settings), WHEEL_POSITIONS);
}

/// Black has no luminance. A file that names none at any slot leaves it out, so there it says
/// nothing.
#[test]
fn a_slot_without_luminance_is_dark_when_another_slot_of_its_wheel_has_some() {
    let base = format!(r#"<Geometry Name="Base" Position="{NO_MOVE}"/>"#);
    let channels = channel("Base", "1", "Color1", &wheel_function("Color1"));
    let dark_settings = |open: &str, red: &str| {
        let wheel = COLOR_WHEEL
            .replace("0.3127,0.3290,100", open)
            .replace("0.6401,0.3300,21.26", red)
            .replace("0.1500,0.0600,7.2", "0.1500,0.0600,0");
        let mode = mode("1ch", "Base", &channels);
        let fixture_type = imported(&description("1.2", &wheel, &base, &mode));
        let bodies = own_bodies(&fixture_type);
        let settings = bodies[0].settings().iter();
        let dark = settings.filter(|setting| setting.dark && setting.color.is_none());
        let names: Vec<String> = dark.map(|setting| setting.name.clone()).collect();
        let is_dimmed = bodies.contains(&&CapabilityBody::VirtualDimmer {});
        assert_eq!(is_dimmed, !names.is_empty());
        names
    };
    assert_eq!(
        dark_settings("0,0,0", "0.6401,0.3300,21.26"),
        ["Open", "Blue"]
    );
    assert!(dark_settings("0.3127,0.3290,0", "0.6401,0.3300,0").is_empty());
}

#[test]
fn a_wheel_that_is_no_color_wheel_keeps_its_colors_and_makes_no_color() {
    let base = format!(r#"<Geometry Name="Base" Position="{NO_MOVE}"/>"#);
    let channels = channel("Base", "1", "ColorMacro1", &wheel_function("ColorMacro1"));
    let mode = mode("1ch", "Base", &channels);
    let ImportedType {
        fixture_type,
        log_lines,
        ..
    } = import(&description("1.2", COLOR_WHEEL, &base, &mode));
    // The import creates nothing, but the file offers a Custom capability with the positions as
    // settings.
    assert_eq!(
        log_lines,
        ["Spot 1, 1ch: comes without a capability; the file offers 1"]
    );
    assert_eq!(own_bodies(&fixture_type), Vec::<&CapabilityBody>::new());
    let offered = offered(&fixture_type);
    let [offer] = &offered[..] else {
        panic!("{offered:?}");
    };
    let CapabilityBody::Custom {
        range, settings, ..
    } = &offer.body
    else {
        panic!("{offer:?}");
    };
    assert_eq!(*range, whole(&fixture_type, 1));
    assert_eq!(positions(settings), WHEEL_POSITIONS);
    assert_eq!(offer.shown_name(), "Color");
    assert_eq!(offer.held_by().to_string(), "Generic");
}

#[test]
fn the_default_of_a_channel_is_that_of_its_initial_function() {
    let two = r#"<ChannelFunction Name="Closed" Attribute="Shutter1" DMXFrom="0/1" Default="3/1"/>
        <ChannelFunction Name="Strobe" Attribute="Shutter1Strobe" DMXFrom="10/1" Default="20/1"/>"#;
    let named = channel("Base", "1", "Shutter1", two).replace(
        "<DMXChannel ",
        r#"<DMXChannel InitialFunction="Base_Shutter1.Shutter1.Strobe" "#,
    );
    let fine = r#"<ChannelFunction Name="Pan" Attribute="Pan" DMXFrom="0/1" Default="128/1"/>"#;
    let channels = [
        named,
        channel("Base", "2", "Shutter2", two),
        channel("Base", "3,4", "Pan", fine),
        simple("Base", 5, "Zoom"),
    ]
    .concat();
    let fixture_type = imported(&plain(&mode("5ch", "Base", &channels)));
    // The initial function, or the first one, in the resolution of the channel. 0 where the file
    // names none.
    assert_eq!(fixture_type.defaults, [20, 3, 0x80, 0x80, 0]);
}

#[test]
fn gdtf_1_0_names_the_default_on_the_channel() {
    let with_default =
        simple("Base", 1, "Dimmer").replace("<DMXChannel ", r#"<DMXChannel Default="128/1" "#);
    let channels = [with_default, simple("Base", 2, "Zoom")].concat();
    let base = format!(r#"<Geometry Name="Base" Position="{NO_MOVE}"/>"#);
    let fixture_type = imported(&description(
        "1.0",
        "",
        &base,
        &mode("2ch", "Base", &channels),
    ));
    assert_eq!(fixture_type.defaults, [128, 0]);
}

#[test]
fn every_geometry_of_the_file_is_a_part_with_its_offset_and_rotation() {
    // The head hangs 30 cm below the yoke and is turned a quarter about Z.
    let geometries = r#"<Geometry Name="Base" Position="{1,0,0,0.5}{0,1,0,0}{0,0,1,0}{0,0,0,1}">
          <Axis Name="Yoke" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.087}{0,0,0,1}">
            <Axis Name="Head" Position="{0,-1,0,0.01}{1,0,0,0.02}{0,0,1,-0.3}{0,0,0,1}">
              <Beam Name="Beam" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.194}{0,0,0,1}"/>
            </Axis>
          </Axis>
          <Geometry Name="Handle" Position="{1,0,0,0}{0,1,0,0.1}{0,0,1,0}{0,0,0,1}"/>
        </Geometry>"#;
    let fixture_type = imported(&description(
        "1.2",
        "",
        geometries,
        &mode("1ch", "Base", &simple("Beam", 1, "Zoom")),
    ));
    // The root is the type itself. Every geometry below is a part, even the empty handle.
    let names: Vec<_> = fixture_type
        .parts
        .iter()
        .map(|part| part.name.as_str())
        .collect();
    assert_eq!(names, ["Yoke", "Handle"]);
    let yoke = part(&fixture_type, "Yoke");
    assert_eq!(yoke.offset, AxisLengths::new(0.0, 0.0, -0.087));
    assert_eq!(yoke.rotation, AxisDegrees::ZERO);
    let head = &yoke.parts[0];
    assert_eq!(head.name, "Head");
    assert_eq!(head.offset, AxisLengths::new(0.01, 0.02, -0.3));
    assert_eq!(head.rotation, AxisDegrees::new(0.0, 0.0, 90.0));
    let beam = &head.parts[0];
    assert_eq!(beam.offset, AxisLengths::new(0.0, 0.0, -0.194));
    assert_eq!(capability(&fixture_type, "Zoom").part_id, Some(beam.id));
}

#[test]
fn a_geometry_that_is_scaled_rejects_its_mode() {
    let geometries = r#"<Geometry Name="Base" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">
          <Beam Name="Lens" Position="{2,0,0,0}{0,2,0,0}{0,0,2,0}{0,0,0,1}"/>
        </Geometry>"#;
    assert_eq!(
        rejection(&description(
            "1.2",
            "",
            geometries,
            &mode("1ch", "Base", &simple("Lens", 1, "Dimmer")),
        )),
        "Spot 1, 1ch cannot be imported: one of its parts is scaled, mirrored or has a broken position (geometry \"Lens\"). Look for another version of the file."
    );
}

const MOVING_HEAD: &str = r#"<Geometry Name="Base" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">
      <Axis Name="Yoke" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.1}{0,0,0,1}">
        <Axis Name="Head" Position="{1,0,0,0}{0,1,0,0}{0,0,1,-0.3}{0,0,0,1}"/>
      </Axis>
    </Geometry>"#;

fn axis(geometry: &str, offset: &str, attribute: &str, from: f64, to: f64) -> String {
    let ends = format!(r#"PhysicalFrom="{from}" PhysicalTo="{to}""#);
    channel(geometry, offset, attribute, &function(attribute, &ends))
}

#[test]
fn pan_and_tilt_are_one_motion_on_the_part_of_the_lower_axis() {
    let channels = [
        axis("Yoke", "1,2", "Pan", 270.0, -270.0),
        axis("Head", "3,4", "Tilt", -135.0, 135.0),
    ]
    .concat();
    let fixture_type = imported(&description(
        "1.2",
        "",
        MOVING_HEAD,
        &mode("4ch", "Base", &channels),
    ));
    assert_eq!(
        bodies(&fixture_type, part(&fixture_type, "Yoke")),
        Vec::<&CapabilityBody>::new()
    );
    // Each axis runs from its DMX start to its DMX end.
    assert_eq!(
        bodies(&fixture_type, part(&fixture_type, "Head")),
        [&CapabilityBody::Motion {
            pan: Some(MotionAxis {
                range: whole(&fixture_type, 1),
                from_deg: Some(270.0),
                to_deg: Some(-270.0),
            }),
            tilt: Some(MotionAxis {
                range: whole(&fixture_type, 2),
                from_deg: Some(-135.0),
                to_deg: Some(135.0),
            }),
        }]
    );
}

#[test]
fn a_single_axis_is_a_motion_of_its_own_part() {
    let fixture_type = imported(&description(
        "1.2",
        "",
        MOVING_HEAD,
        &mode("1ch", "Base", &axis("Yoke", "1", "Pan", -180.0, 180.0)),
    ));
    assert_eq!(
        bodies(&fixture_type, part(&fixture_type, "Yoke")),
        [&CapabilityBody::Motion {
            pan: Some(MotionAxis {
                range: whole(&fixture_type, 1),
                from_deg: Some(-180.0),
                to_deg: Some(180.0),
            }),
            tilt: None,
        }]
    );
}

#[test]
fn an_axis_without_a_travel_in_the_file_stays_without_one() {
    let fixture_type = imported(&description(
        "1.2",
        "",
        MOVING_HEAD,
        &mode("1ch", "Base", &simple("Head", 1, "Tilt")),
    ));
    assert_eq!(
        bodies(&fixture_type, part(&fixture_type, "Head")),
        [&CapabilityBody::Motion {
            pan: None,
            tilt: Some(MotionAxis {
                range: whole(&fixture_type, 1),
                from_deg: None,
                to_deg: None,
            }),
        }]
    );
}

#[test]
fn a_travel_lumeton_cannot_turn_along_rejects_the_mode() {
    assert_eq!(
        rejection(&description(
            "1.2",
            "",
            MOVING_HEAD,
            &mode("1ch", "Base", &axis("Yoke", "1", "Pan", 10.0, 540.0)),
        )),
        "Spot 1, 1ch cannot be imported: \"Pan\" on \"Yoke\" travels from 10° to 540°; Lumeton reads a travel that holds 0° and is at least 1° long. Look for another version of the file."
    );
}

#[test]
fn a_dimmer_channel_is_the_dim_and_mixer_colors_mix_the_color() {
    let channels = [
        simple("Base", 1, "Dimmer"),
        simple("Base", 2, "ColorAdd_R"),
        simple("Base", 3, "ColorAdd_G"),
        simple("Base", 4, "ColorAdd_B"),
        simple("Base", 5, "ColorAdd_RY"),
        simple("Base", 6, "ColorAdd_WW"),
        simple("Base", 7, "ColorAdd_UV"),
        simple("Base", 8, "CTO"),
    ]
    .concat();
    let fixture_type = imported(&plain(&mode("8ch", "Base", &channels)));
    let mixer_colors = [
        (MixerColor::Red, whole(&fixture_type, 2)),
        (MixerColor::Green, whole(&fixture_type, 3)),
        (MixerColor::Blue, whole(&fixture_type, 4)),
        (MixerColor::Amber, whole(&fixture_type, 5)),
        (MixerColor::WarmWhite, whole(&fixture_type, 6)),
    ];
    let custom = |name: &str, place: usize| CapabilityBody::Custom {
        name: name.to_owned(),
        range: whole(&fixture_type, place),
        settings: Vec::new(),
    };
    assert_eq!(
        own_bodies(&fixture_type),
        [
            &CapabilityBody::Dim(LevelPlay {
                range: whole(&fixture_type, 1),
                settings: Vec::new(),
            }),
            &CapabilityBody::ColorMixer {
                color_space: ColorSpace::Rgb,
                ranges: mixer_colors.into_iter().collect(),
            },
            // Lumeton does not mix UV, so it is played beside the color.
            &custom("UV", 7),
        ]
    );
    // An attribute without a capability is offered under its name.
    let offered = offered(&fixture_type);
    let bodies: Vec<_> = offered.iter().map(|offer| &offer.body).collect();
    assert_eq!(bodies, [&custom("CTO", 8)]);
}

#[test]
fn ultraviolet_rests_dark_beside_a_color_and_is_dimmed_as_the_only_light() {
    let resting_at_255 =
        r#"<ChannelFunction Attribute="ColorAdd_UV" Name="UV" DMXFrom="0/1" Default="255/1"/>"#;
    let ultraviolet = channel("Base", "2", "ColorAdd_UV", resting_at_255);
    let with = |other: &str| {
        let channels = simple("Base", 1, other) + &ultraviolet;
        let fixture_type = imported(&plain(&mode("2ch", "Base", &channels)));
        let bodies = fixture_type.capabilities.iter().map(|one| &one.body);
        let kinds: Vec<&str> = bodies.map(CapabilityBody::kind_name).collect();
        (kinds, fixture_type.defaults[1])
    };
    assert_eq!(
        with("ColorAdd_W"),
        (vec!["Color Mixer", "Virtual Dimmer", "Custom"], 0)
    );
    // A dimmer over the whole lamp is no light of its own.
    assert_eq!(with("Dimmer").0, ["Dim", "Dim"]);
}

#[test]
fn what_an_import_cannot_create_is_one_log_line_for_each_reason() {
    let closed = r#"<ChannelFunction Name="Closed" Attribute="Shutter1" DMXFrom="0/1" PhysicalFrom="0" PhysicalTo="0"/>
        <ChannelFunction Name="Open" Attribute="Shutter1" DMXFrom="10/1" PhysicalFrom="1" PhysicalTo="1"/>"#;
    let channels = [
        simple("Base", 1, "ColorAdd_R"),
        simple("Base", 2, "ColorAdd_G"),
        simple("Base", 3, "ColorAdd_R"),
        axis("Base", "4", "Tilt", -90.0, 90.0),
        axis("Base", "5", "Tilt", -90.0, 90.0),
        simple("Base", 6, "Dimmer"),
        channel("Base", "7", "Shutter1", closed),
        channel("Base", "8", "Zoom", &function("Zoom", "").repeat(2)),
    ]
    .concat();
    let import = import(&plain(&mode("8ch", "Base", &channels)));
    let kinds: Vec<&str> = own_bodies(&import.fixture_type)
        .into_iter()
        .map(CapabilityBody::kind_name)
        .collect();
    assert_eq!(kinds, ["Motion", "Dim"]);
    assert_eq!(
        import.log_lines,
        [
            "Spot 1, 8ch: no Color on channels 1, 2, 3: the file does not say which of these colors belong together",
            "Spot 1, 8ch: no Motion on channel 5: the same part has another Pan or Tilt",
            "Spot 1, 8ch: no light at rest on channel 7: the file closes the shutter",
            "Spot 1, 8ch: no function on channel 8: the file starts two functions at the same DMX value",
        ]
    );
    // The user can still take the colors from the file.
    let offered = offered(&import.fixture_type);
    let mixers = offered
        .iter()
        .filter(|offer| matches!(offer.body, CapabilityBody::ColorMixer { .. }));
    let channels: Vec<Vec<u16>> = mixers.map(|mixer| mixer.body.channels()).collect();
    assert_eq!(channels, [vec![1, 2], vec![3]]);
}

#[test]
fn a_kelvin_channel_plays_its_continuous_range_and_not_the_fixed_steps_before_it() {
    let functions = r#"<ChannelFunction Name="3200 K" Attribute="CTC" DMXFrom="0/1" PhysicalFrom="3200" PhysicalTo="3200"/>
        <ChannelFunction Name="5600 K" Attribute="CTC" DMXFrom="150/1" PhysicalFrom="5600" PhysicalTo="5600"/>
        <ChannelFunction Name="Warm to cold" Attribute="CTC" DMXFrom="200/1" PhysicalFrom="2700" PhysicalTo="6500"/>"#;
    let channels = channel("Base", "1", "CTC", functions);
    let fixture_type = imported(&plain(&mode("1ch", "Base", &channels)));
    assert_eq!(
        own_bodies(&fixture_type),
        [&CapabilityBody::ColorTemperature(LevelPlay {
            range: ChannelRange::new(ch_of(&fixture_type, 1), 200, 255),
            settings: Vec::new(),
        })]
    );
}

#[test]
fn a_part_with_a_mixer_and_no_dimmer_gets_a_virtual_dimmer() {
    let geometries = format!(
        r#"<Geometry Name="Base" Position="{NO_MOVE}">
             <Beam Name="Cell 1" Position="{NO_MOVE}"/>
             <Beam Name="Cell 2" Position="{NO_MOVE}"/>
           </Geometry>"#
    );
    let channels = [
        simple("Base", 1, "Dimmer"),
        simple("Cell 1", 2, "ColorSub_C"),
        simple("Cell 1", 3, "ColorSub_M"),
        simple("Cell 1", 4, "ColorSub_Y"),
        simple("Cell 2", 5, "ColorAdd_R"),
        simple("Cell 2", 6, "Dimmer"),
    ]
    .concat();
    let fixture_type = imported(&description(
        "1.2",
        "",
        &geometries,
        &mode("6ch", "Base", &channels),
    ));
    // The dimmer of the type and the virtual dimmer of the cell.
    assert!(matches!(
        own_bodies(&fixture_type)[..],
        [CapabilityBody::Dim(_)]
    ));
    let cell = part(&fixture_type, "Cell 1");
    let in_cell: Vec<&Capability> = fixture_type
        .capabilities
        .iter()
        .filter(|capability| capability.part_id == Some(cell.id))
        .collect();
    assert!(matches!(
        &in_cell[0].body,
        CapabilityBody::ColorMixer { color_space: ColorSpace::Cmy, ranges } if ranges.len() == 3
    ));
    assert_eq!(in_cell[1].body, CapabilityBody::VirtualDimmer {});
    assert_eq!(
        fixture_type
            .dimmed_color(in_cell[1].id)
            .map(|color| color.id),
        Some(in_cell[0].id)
    );
    // A cell with a dimmer of its own has no virtual one.
    assert!(matches!(
        bodies(&fixture_type, part(&fixture_type, "Cell 2"))[..],
        [CapabilityBody::Dim(_), CapabilityBody::ColorMixer { .. }]
    ));
}

#[test]
fn a_part_with_only_a_shutter_is_an_on_off_on_the_shutter_and_its_strobe_is_a_strobe() {
    let functions = r#"<ChannelFunction Name="Shutter" Attribute="Shutter1" DMXFrom="0/1"/>
        <ChannelFunction Name="Strobe" Attribute="Shutter1Strobe" DMXFrom="10/1" PhysicalFrom="1" PhysicalTo="12"/>"#;
    let fixture_type = imported(&plain(&mode(
        "1ch",
        "Base",
        &channel("Base", "1", "Shutter1", functions),
    )));
    let ch = Channels::of_8_bit(1);
    // The shutter runs from closed on 0 to open on 9 in one stretch, so the On/Off takes its two
    // ends.
    assert_eq!(
        own_bodies(&fixture_type),
        [
            &CapabilityBody::OnOff {
                ch,
                settings: vec![
                    Setting::new("Closed", 0, 0).dark(),
                    Setting::new("Open", 9, 9),
                ],
            },
            &CapabilityBody::Strobe(LevelPlay {
                range: ChannelRange::new(ch, 10, 255),
                settings: Vec::new(),
            }),
        ]
    );
    // A file that splits the shutter into closed and open gives two settings.
    let split = r#"<ChannelFunction Name="Shutter" Attribute="Shutter1" DMXFrom="0/1">
          <ChannelSet Name="Closed" DMXFrom="0/1" PhysicalFrom="0" PhysicalTo="0"/>
          <ChannelSet Name="Open" DMXFrom="8/1" PhysicalFrom="1" PhysicalTo="1"/>
        </ChannelFunction>"#;
    let fixture_type = imported(&plain(&mode(
        "1ch",
        "Base",
        &channel("Base", "1", "Shutter1", split),
    )));
    assert_eq!(
        own_bodies(&fixture_type),
        [&CapabilityBody::OnOff {
            ch,
            settings: vec![
                Setting::new("Closed", 0, 7).dark(),
                Setting::new("Open", 8, 255),
            ],
        }]
    );
    // One that never closes cannot turn the light off.
    let open = r#"<ChannelFunction Name="Open" Attribute="Shutter1" DMXFrom="0/1" PhysicalFrom="1" PhysicalTo="1"/>"#;
    let shutter = channel("Base", "1", "Shutter1", open);
    let ImportedType {
        fixture_type,
        log_lines,
        ..
    } = import(&plain(&mode("1ch", "Base", &shutter)));
    assert!(fixture_type.capabilities.is_empty());
    assert_eq!(
        log_lines,
        [
            "Spot 1, 1ch: no Dim on channel 1: the file gives the shutter no closed position",
            "Spot 1, 1ch: comes without a capability; the file offers 1",
        ]
    );
    // Beside a color that does not matter.
    let with_color = [shutter, simple("Base", 2, "ColorAdd_R")].concat();
    let import = import(&plain(&mode("2ch", "Base", &with_color)));
    assert_eq!(import.log_lines, Vec::<String>::new());
}

/// The shutter channel of the Robe Robin 600 LEDWash: closed, two plain strobes, a pulse and a
/// random strobe, open. Its channel sets label single values of each run.
const WASH_SHUTTER: &str = r#"<ChannelFunction Name="Closed" Attribute="Shutter1" DMXFrom="0/1" PhysicalFrom="0" PhysicalTo="0">
          <ChannelSet Name="Shutter closed" DMXFrom="0/1"/>
        </ChannelFunction>
        <ChannelFunction Name="StrobeZone 3" Attribute="Shutter1Strobe" DMXFrom="32/1" PhysicalFrom="0.3" PhysicalTo="20">
          <ChannelSet Name="Slow to fast - Slow" DMXFrom="32/1"/>
          <ChannelSet Name="" DMXFrom="35/1"/>
          <ChannelSet Name="Slow to fast - Fast" DMXFrom="63/1"/>
        </ChannelFunction>
        <ChannelFunction Name="StrobeAllZones 1" Attribute="Shutter1Strobe" DMXFrom="64/1" PhysicalFrom="0.3" PhysicalTo="20"/>
        <ChannelFunction Name="Shutter1StrobePulseOpen" Attribute="Shutter1StrobePulseOpen" DMXFrom="128/1" PhysicalFrom="0.1" PhysicalTo="0.5"/>
        <ChannelFunction Name="StrobeRandom" Attribute="Shutter1StrobeRandom" DMXFrom="160/1" PhysicalFrom="0.1" PhysicalTo="17">
          <ChannelSet Name="Random zone effect slow to fast" DMXFrom="160/1"/>
          <ChannelSet Name="Random strobe slow to fast" DMXFrom="192/1"/>
        </ChannelFunction>
        <ChannelFunction Name="Open" Attribute="Shutter1" DMXFrom="240/1" PhysicalFrom="1" PhysicalTo="1">
          <ChannelSet Name="Shutter open" DMXFrom="240/1"/>
        </ChannelFunction>"#;

/// Kind, name and DMX values.
type Played<'a> = (&'static str, &'a str, Vec<(u32, u32)>);

fn played(capabilities: &[Capability]) -> Vec<Played<'_>> {
    capabilities
        .iter()
        .map(|capability| {
            let spans = capability.body.used_spans();
            (
                capability.body.kind_name(),
                capability.shown_name(),
                spans
                    .iter()
                    .map(|span| (span.dmx_from, span.dmx_to))
                    .collect(),
            )
        })
        .collect()
}

#[test]
fn an_import_creates_the_plain_strobes_and_offers_the_other_ways_to_strobe() {
    let channels = [
        simple("Base", 1, "Dimmer"),
        channel("Base", "2", "Shutter1", WASH_SHUTTER),
    ]
    .concat();
    let fixture_type = import(&plain(&mode("2ch", "Base", &channels))).fixture_type;
    let created: Vec<Capability> = fixture_type.capabilities.iter().cloned().collect();
    // Two plain strobes on a channel are two Strobes. The first takes the stretches of the shutter
    // as settings.
    assert_eq!(
        played(&created),
        [
            ("Dim", "Dim", vec![(0, 255)]),
            (
                "Strobe",
                "Strobe",
                vec![(32, 63), (32, 34), (63, 63), (0, 31), (240, 255)]
            ),
            ("Strobe", "Strobe", vec![(64, 127)]),
        ]
    );
    let settings: Vec<(&str, bool)> = created[1]
        .body
        .settings()
        .iter()
        .map(|setting| (setting.name.as_str(), setting.dark))
        .collect();
    assert_eq!(
        settings,
        [
            ("Slow to fast - Slow", false),
            ("Slow to fast - Fast", false),
            ("Shutter closed", true),
            ("Shutter open", false),
        ]
    );
    // Pulse and random strobes stay in the file and are offered as Custom. A name that only repeats
    // the attribute is replaced.
    assert_eq!(
        played(&offered(&fixture_type)),
        [
            ("Custom", "Shutter 1 Strobe Pulse Open", vec![(128, 159)]),
            (
                "Custom",
                "StrobeRandom",
                vec![(160, 239), (160, 191), (192, 239)]
            ),
        ]
    );
}

/// The Martin Atomic 3000 DMX in its mode "4 Channel", as its GDTF file writes it.
const STROBE_CHANNELS: &str = r#"<DMXChannel DMXBreak="1" Geometry="Base" Highlight="255/1" Offset="1">
          <LogicalChannel Attribute="Dimmer">
            <ChannelFunction Attribute="Dimmer" DMXFrom="0/1" Name="Dimmer 1" PhysicalFrom="0" PhysicalTo="1">
              <ChannelSet DMXFrom="0/1" Name="Closed" PhysicalFrom="0" PhysicalTo="0"/>
              <ChannelSet DMXFrom="6/1" Name="Open" PhysicalFrom="0.01" PhysicalTo="1"/>
            </ChannelFunction>
          </LogicalChannel>
        </DMXChannel>
        <DMXChannel DMXBreak="1" Geometry="Lamp" Highlight="None" Offset="2">
          <LogicalChannel Attribute="StrobeDuration">
            <ChannelFunction Attribute="StrobeDuration" DMXFrom="0/1" Name="StrobeDuration 1" PhysicalFrom="0" PhysicalTo="0.65">
              <ChannelSet DMXFrom="0/1" Name="0 ms"/>
              <ChannelSet DMXFrom="1/1" Name=""/>
              <ChannelSet DMXFrom="255/1" Name="650 ms"/>
            </ChannelFunction>
          </LogicalChannel>
        </DMXChannel>
        <DMXChannel DMXBreak="1" Geometry="Base" Highlight="None" Offset="3">
          <LogicalChannel Attribute="Shutter1Strobe">
            <ChannelFunction Attribute="Shutter1Strobe" DMXFrom="0/1" Name="StrobeRate 1" PhysicalFrom="0" PhysicalTo="25">
              <ChannelSet DMXFrom="0/1" Name="No flash" PhysicalFrom="0" PhysicalTo="0"/>
              <ChannelSet DMXFrom="6/1" Name="5 dHz" PhysicalFrom="0.5" PhysicalTo="0.5"/>
              <ChannelSet DMXFrom="7/1" Name=""/>
              <ChannelSet DMXFrom="255/1" Name="25 Hz" PhysicalFrom="25" PhysicalTo="25"/>
            </ChannelFunction>
          </LogicalChannel>
        </DMXChannel>
        <DMXChannel DMXBreak="1" Geometry="Base" Highlight="None" Offset="4">
          <LogicalChannel Attribute="Effects1">
            <ChannelFunction Attribute="Effects1" DMXFrom="0/1" Name="No Macro">
              <ChannelSet DMXFrom="0/1" Name="Macros off"/>
            </ChannelFunction>
            <ChannelFunction Attribute="Shutter1StrobeRandom" DMXFrom="129/1" Name="StrobeRandom" PhysicalFrom="0.5" PhysicalTo="25"/>
            <ChannelFunction Attribute="Effects1" DMXFrom="172/1" Name="Lightning">
              <ChannelSet DMXFrom="172/1" Name="Slow"/>
              <ChannelSet DMXFrom="200/1" Name="Fast"/>
            </ChannelFunction>
          </LogicalChannel>
        </DMXChannel>"#;

const STROBE_GEOMETRIES: &str = r#"<Geometry Name="Base" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}">
      <Beam Name="Lamp" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}"/>
      <Geometry Name="Bracket" Position="{1,0,0,0}{0,1,0,0}{0,0,1,0.2}{0,0,0,1}"/>
    </Geometry>"#;

fn strobe_description() -> String {
    description(
        "1.2",
        "",
        STROBE_GEOMETRIES,
        &mode("4 Channel", "Base", STROBE_CHANNELS),
    )
}

#[test]
fn a_strobe_light_comes_as_dim_and_strobe_and_offers_its_duration_and_macros() {
    let fixture_type = imported(&strobe_description());
    let created: Vec<Capability> = fixture_type.capabilities.iter().cloned().collect();
    assert_eq!(
        played(&created),
        [
            ("Dim", "Dim", vec![(0, 255), (0, 5), (6, 255)]),
            (
                "Strobe",
                "Strobe",
                vec![(0, 255), (0, 5), (6, 6), (255, 255)]
            ),
        ]
    );
    // Every named set is a setting; the hertz stay in the file.
    assert_eq!(
        capability(&fixture_type, "Strobe").body,
        CapabilityBody::Strobe(LevelPlay {
            range: whole(&fixture_type, 3),
            settings: vec![
                Setting::new("No flash", 0, 5),
                Setting::new("5 dHz", 6, 6),
                Setting::new("25 Hz", 255, 255),
            ],
        })
    );
    // The duration is offered as Custom. The macros of one attribute are one capability, whose
    // range ends where the random strobe lies between them.
    let offered = offered(&fixture_type);
    assert_eq!(
        played(&offered),
        [
            (
                "Custom",
                "Strobe Duration",
                vec![(0, 255), (0, 0), (255, 255)]
            ),
            ("Custom", "StrobeRandom", vec![(129, 171)]),
            (
                "Custom",
                "Effect",
                vec![(0, 128), (0, 128), (172, 199), (200, 255)]
            ),
        ]
    );
    let names: Vec<&str> = offered[2]
        .body
        .settings()
        .iter()
        .map(|setting| setting.name.as_str())
        .collect();
    assert_eq!(names, ["Macros off", "Slow", "Fast"]);
    // Even the bracket is a part, although nothing sits in it.
    let lamp = part(&fixture_type, "Lamp");
    let parts: Vec<&str> = fixture_type
        .parts
        .iter()
        .map(|part| part.name.as_str())
        .collect();
    assert_eq!(parts, ["Lamp", "Bracket"]);
    assert_eq!(offered[0].part_id, Some(lamp.id));
}

#[test]
fn a_type_has_the_parts_of_the_root_geometry_its_mode_stands_on() {
    let geometries = format!(
        r#"<Geometry Name="Base" Position="{NO_MOVE}"><Beam Name="Lens" Position="{NO_MOVE}"/></Geometry>
           <Geometry Name="Base Cells" Position="{NO_MOVE}">
             <Beam Name="Cell 1" Position="{NO_MOVE}"/>
             <Beam Name="Cell 2" Position="{NO_MOVE}"/>
           </Geometry>"#
    );
    let cells = [simple("Cell 1", 1, "Dimmer"), simple("Cell 2", 2, "Dimmer")].concat();
    let modes = [
        mode(
            "2ch",
            "Base",
            &[simple("Lens", 1, "Dimmer"), simple("Lens", 2, "Zoom")].concat(),
        ),
        mode("Cells", "Base Cells", &cells),
    ]
    .concat();
    let (_folder, path) = gdtf_file(&description("1.2", "", &geometries, &modes), &[]);
    let parts_of = |mode: &str| -> (Vec<String>, Vec<Option<String>>) {
        let fixture_type = import_mode(&path, mode).fixture_type;
        let names = fixture_type.parts.iter().map(|part| part.name.clone());
        let name_of = |part_id: Option<Uuid>| {
            let part = fixture_type
                .parts
                .iter()
                .find(|part| Some(part.id) == part_id);
            part.map(|part| part.name.clone())
        };
        let places = fixture_type.capabilities.iter();
        (
            names.collect(),
            places
                .map(|capability| name_of(capability.part_id))
                .collect(),
        )
    };
    let named =
        |names: &[&str]| -> Vec<String> { names.iter().map(|name| (*name).into()).collect() };
    let lens = Some("Lens".to_owned());
    assert_eq!(
        parts_of("2ch"),
        (named(&["Lens"]), vec![lens.clone(), lens])
    );
    assert_eq!(
        parts_of("Cells"),
        (
            named(&["Cell 1", "Cell 2"]),
            vec![Some("Cell 1".to_owned()), Some("Cell 2".to_owned())]
        )
    );
}

fn gobo_png() -> Vec<u8> {
    let picture = image::RgbaImage::from_fn(128, 128, |x, _| {
        image::Rgba(if x < 64 {
            [255, 255, 255, 255]
        } else {
            [0, 0, 0, 255]
        })
    });
    let mut png = Vec::new();
    picture
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    png
}

fn gobo_description() -> String {
    let wheels = r#"<Wheel Name="Gobos">
          <Slot Name="Open" Color="0.3127,0.3290,100"/>
          <Slot Name="Stripes" Color="0.3127,0.3290,100" MediaFileName="stripes"/>
          <Slot Name="Dots" Color="0.3127,0.3290,100" MediaFileName="dots"/>
        </Wheel>"#;
    let functions = r#"<ChannelFunction Name="Gobo" Attribute="Gobo1" DMXFrom="0/1" Wheel="Gobos">
          <ChannelSet Name="Open" DMXFrom="0/1" WheelSlotIndex="1"/>
          <ChannelSet Name="Stripes" DMXFrom="10/1" WheelSlotIndex="2"/>
          <ChannelSet Name="Dots" DMXFrom="20/1" WheelSlotIndex="3"/>
        </ChannelFunction>"#;
    let base = format!(r#"<Geometry Name="Base" Position="{NO_MOVE}"/>"#);
    description(
        "1.2",
        wheels,
        &base,
        &mode("1ch", "Base", &channel("Base", "1", "Gobo1", functions)),
    )
}

#[test]
fn a_gobo_setting_names_its_picture_and_the_file_gives_it_as_64_px_grayscale() {
    let (_folder, path) = gdtf_file(&gobo_description(), &[("stripes", gobo_png())]);
    let import = import_mode(&path, "1ch");
    assert_eq!(import.log_lines, Vec::<String>::new());
    let fixture_type = import.fixture_type;
    let gobo = &capability(&fixture_type, "Gobo").body;
    let CapabilityBody::Gobo(LevelPlay {
        range,
        settings: gobos,
    }) = gobo
    else {
        panic!("the wheel is a Gobo");
    };
    assert_eq!(*range, whole(&fixture_type, 1));
    // The type holds only the name of the picture. The open position has none.
    assert_eq!(gobos[0].image, None);
    assert_eq!(gobos[1].name, "Stripes");
    assert_eq!(gobos[1].image.as_deref(), Some("stripes"));
    assert_eq!(gobos[2].image.as_deref(), Some("dots"));

    // The file names "dots" but does not hold it.
    let file = read_gdtf(&import.bytes).unwrap();
    assert_eq!(file.contents().unwrap().images.len(), 1);
    let text = file.contents().unwrap().images["stripes"].png_base64();
    use base64::Engine;
    let png = base64::engine::general_purpose::STANDARD
        .decode(text)
        .unwrap();
    let picture = image::load_from_memory(&png).unwrap();
    assert!(matches!(picture, image::DynamicImage::ImageLuma8(_)));
    let gray = picture.into_luma8();
    assert_eq!((gray.width(), gray.height()), (64, 64));
    assert_eq!(
        (gray.get_pixel(8, 32).0, gray.get_pixel(56, 32).0),
        ([255], [0])
    );
}

#[test]
fn a_wheel_plays_from_its_first_setting_to_its_last_as_far_as_no_other_function_lies_between() {
    let gobo = |name: &str, from: u32| {
        format!(
            r#"<ChannelFunction Name="{name}" Attribute="Gobo1" DMXFrom="{from}/1">
                 <ChannelSet Name="{name} A" DMXFrom="{from}/1"/>
                 <ChannelSet Name="" DMXFrom="{}/1"/>
               </ChannelFunction>"#,
            from + 10
        )
    };
    let shake = r#"<ChannelFunction Name="Shake" Attribute="Gobo1WheelShake" DMXFrom="100/1"/>"#;
    let wheel_of = |functions: &str| {
        let channels = channel("Base", "1", "Gobo1", functions);
        let fixture_type = imported(&plain(&mode("1ch", "Base", &channels)));
        let gobo = capability(&fixture_type, "Gobo").body.clone();
        let spans: Vec<(u32, u32)> = gobo
            .settings()
            .iter()
            .map(|setting| (setting.dmx_from, setting.dmx_to))
            .collect();
        (gobo.played_range().map(ChannelRange::span), spans)
    };
    // Two functions of the wheel side by side are one range, and every set is a setting, named or
    // not.
    let (range, settings) = wheel_of(&[gobo("Gobos", 0), gobo("More", 50)].concat());
    assert_eq!(range, Some((0, 255)));
    assert_eq!(settings, [(0, 9), (10, 49), (50, 59), (60, 255)]);
    // The range ends where the wheel shakes, but the settings beyond stay.
    let (range, settings) = wheel_of(&[&gobo("Gobos", 0), shake, &gobo("More", 150)].concat());
    assert_eq!(range, Some((0, 99)));
    assert_eq!(settings, [(0, 9), (10, 99), (150, 159), (160, 255)]);
    // It runs on where the wheel is turned by hand from one position to the next.
    let by_hand =
        r#"<ChannelFunction Name="By hand" Attribute="Gobo1WheelIndex" DMXFrom="100/1"/>"#;
    let functions = [&gobo("Gobos", 0), by_hand, &gobo("More", 150)].concat();
    let (range, settings) = wheel_of(&functions);
    assert_eq!(range, Some((0, 255)));
    assert_eq!(settings, [(0, 9), (10, 99), (150, 159), (160, 255)]);
    let channels = channel("Base", "1", "Gobo1", &functions);
    assert_eq!(
        offered(&imported(&plain(&mode("1ch", "Base", &channels)))),
        []
    );
}

#[test]
fn an_offer_of_several_functions_plays_its_widest_range_across_values_without_a_function() {
    let functions = [
        ("Slow", "Effects1", 0),
        ("Reset", "Control1", 10),
        ("Fade", "Effects1", 20),
        ("Unused", "NoFeature", 100),
        ("Chase", "Effects1", 150),
    ];
    let functions = functions.map(|(name, attribute, from)| {
        format!(r#"<ChannelFunction Name="{name}" Attribute="{attribute}" DMXFrom="{from}/1"/>"#)
    });
    let channels = channel("Base", "1", "Effects1", &functions.concat());
    let import = import(&plain(&mode("1ch", "Base", &channels)));
    let offers = offered(&import.fixture_type);
    let effect = offers.iter().find(|offer| offer.shown_name() == "Effect");
    let effect = &effect.unwrap().body;
    assert_eq!(
        effect.played_range().map(ChannelRange::span),
        Some((20, 255))
    );
    let settings = effect.settings().iter();
    let settings: Vec<&str> = settings.map(|setting| setting.name.as_str()).collect();
    assert_eq!(settings, ["Slow", "Fade", "Chase"]);
}

#[test]
fn values_no_function_names_stay_unused() {
    let late = r#"<ChannelFunction Name="Zoom" Attribute="Zoom" DMXFrom="10/1"/>"#;
    let channels = simple("Base", 1, "Dimmer") + &channel("Base", "2", "Zoom", late);
    let fixture_type = imported(&plain(&mode("2ch", "Base", &channels)));
    assert_eq!(fixture_type.channel_count(), 2);
    let zoom = capability(&fixture_type, "Zoom").body.played_range();
    assert_eq!(zoom.map(ChannelRange::span), Some((10, 255)));
}

/// Its library is the folder `library` inside `folder`.
fn session_in(folder: &Path) -> (Session, Library) {
    let start = test_start(folder);
    let library = start.library.clone();
    (Session::new(start).unwrap().0, library)
}

fn import_command(session: &mut Session, path: &Path, mode: Option<&str>) -> (Ack, bool) {
    let mut body = serde_json::json!({
        "kind": "fixtureType", "path": path.to_string_lossy(),
    });
    if let Some(mode) = mode {
        body["mode"] = serde_json::json!(mode);
    }
    let response = session.respond(
        UI,
        &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"r","op":"library.importFile","body":{body}}}"#
        ),
    );
    match response.reply {
        Reply::Ack(ack) => (ack, response.news.library),
        other => panic!("{other:?}"),
    }
}

/// Name and number of channels.
fn library_types(library: &Library) -> Vec<(String, usize)> {
    let listing = library.list();
    assert_eq!(listing.file_errors, Vec::<String>::new());
    let mut types: Vec<_> = listing
        .user
        .fixture_types
        .entries
        .into_iter()
        .filter_map(|entry| match entry.content {
            LibraryEntryContent::FixtureType { channel_count, .. } => {
                Some((entry.name, channel_count))
            }
            _ => None,
        })
        .collect();
    types.sort();
    types
}

/// "Fine" has a channel with more bytes than Lumeton reads.
fn file_with_a_mode_lumeton_cannot_show() -> (TempDir, PathBuf) {
    let modes = [
        mode(
            "Fine",
            "Base",
            &channel("Base", "1,2,3,4", "Pan", &function("Pan", "")),
        ),
        mode("Coarse", "Base", &simple("Base", 1, "Pan")),
        mode(
            "Dimmed",
            "Base",
            &[simple("Base", 1, "Dimmer"), simple("Base", 2, "Zoom")].concat(),
        ),
    ]
    .concat();
    gdtf_file(&plain(&modes), &[])
}

#[test]
fn the_command_puts_one_mode_of_the_file_into_the_library_as_a_fixture_type() {
    let (folder, path) = file_with_a_mode_lumeton_cannot_show();
    let (mut session, library) = session_in(folder.path());
    let (ack, publish_library) = import_command(&mut session, &path, Some("Dimmed"));
    assert!(ack.ok, "{ack:?}");
    assert!(publish_library);
    assert_eq!(ack.log, Vec::<String>::new());
    assert_eq!(library_types(&library), [("Spot 1 2ch Dimmed".into(), 2)]);
    // Another mode of the file is another type.
    assert!(import_command(&mut session, &path, Some("Coarse")).0.ok);
    assert_eq!(
        library_types(&library),
        [
            ("Spot 1 1ch Coarse".into(), 1),
            ("Spot 1 2ch Dimmed".into(), 2)
        ]
    );
    assert!(!session.dirty(), "the show stays as it is");
}

fn ack(session: &mut Session, op: &str, body: &str) -> Ack {
    common::ack(session, op, &serde_json::from_str(body).unwrap())
}

fn first_stage(session: &Session) -> serde_json::Value {
    common::show_json(session)["stages"][0].clone()
}

fn first_stage_id(session: &Session) -> Uuid {
    first_stage(session)["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

/// A device "Blinder" with one dimmer channel per mode, given by the mode's name and the offsets of
/// its bytes.
fn blinder_file(path: &Path, modes: &[(&str, &str)]) {
    let modes = modes.iter().map(|(name, offset)| {
        let dimmer = channel("Base", offset, "Dimmer", &function("Dimmer", ""));
        mode(name, "Base", &dimmer)
    });
    let description = plain(&modes.collect::<String>());
    let description = description
        .replace("Spot 1", "Blinder")
        .replace("Spot One", "Blinder");
    write_gdtf(path, &description, &[]);
}

/// "Coarse" with 1 channel, "Fine" with 2, and "Extra Fine", which has more bytes than Lumeton
/// reads.
fn three_mode_file(path: &Path) {
    blinder_file(
        path,
        &[("Coarse", "1"), ("Fine", "1,2"), ("Extra Fine", "1,2,3,4")],
    );
}

const EXTRA_FINE_LEFT_OUT: &str = "Blinder, Extra Fine cannot be imported: one of its channels uses 4 DMX addresses, and Lumeton plays up to 3 (channel \"Dimmer\" on \"Base\"). Choose another mode.";

fn onto_stage(stage_id: Uuid, path: &Path, mode: &str) -> String {
    onto_stage_as(Uuid::new_v4(), stage_id, path, mode)
}

/// [`onto_stage`] with the id for the new type.
fn onto_stage_as(copy_id: Uuid, stage_id: Uuid, path: &Path, mode: &str) -> String {
    format!(
        r#"{{"stageId":"{stage_id}","path":{},"mode":"{mode}","copyId":"{copy_id}"}}"#,
        path_json(path)
    )
}

/// Name, mode and number of channels, on the first stage.
fn stage_types(session: &Session) -> Vec<(String, String, usize)> {
    first_stage(session)["fixtureTypes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|fixture_type| {
            let text = |value: &serde_json::Value| value.as_str().unwrap().to_owned();
            (
                text(&fixture_type["name"]),
                text(&fixture_type["source"]["mode"]),
                fixture_type["defaults"].as_array().unwrap().len(),
            )
        })
        .collect()
}

#[test]
fn the_modes_of_a_gdtf_file_are_listed_and_one_comes_onto_the_stage_as_a_fixture_type() {
    let folder = tempfile::tempdir().unwrap();
    let (mut session, library) = session_in(folder.path());
    let stage_id = first_stage_id(&session);
    let path = folder.path().join("blinder.gdtf");
    three_mode_file(&path);

    // The mode Lumeton cannot show is a line for the Log.
    let response = session.respond(
        UI,
        &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"r","op":"fixtureType.readFileModes","body":{{"path":{}}}}}"#,
            path_json(&path)
        ),
    );
    assert!(!response.news.show && !response.news.library);
    let answer = answer(response.reply);
    assert_eq!(answer["type"], "fixtureTypeFileModes");
    assert_eq!(
        answer["modes"],
        serde_json::json!([
            {"name": "Coarse", "channels": 1},
            {"name": "Fine", "channels": 2},
        ])
    );
    assert_eq!(log_of(&answer), [EXTRA_FINE_LEFT_OUT]);
    assert!(!session.dirty());

    let fine = ("Blinder 2ch Fine".to_owned(), "Fine".to_owned(), 2);
    let fine_id = Uuid::new_v4();
    let imported = ack(
        &mut session,
        "fixtureType.importFile",
        &onto_stage_as(fine_id, stage_id, &path, "Fine"),
    );
    assert!(imported.ok, "{imported:?}");
    assert_eq!(imported.log, Vec::<String>::new());
    assert_eq!(stage_types(&session), std::slice::from_ref(&fine));
    let fixture_type = &first_stage(&session)["fixtureTypes"][0];
    assert_eq!(fixture_type["source"]["fileName"], "blinder.gdtf");
    assert_eq!(
        fixture_type["id"],
        fine_id.to_string(),
        "the type has the id the client gave it"
    );
    assert!(
        library.list().user.fixture_types.entries.is_empty(),
        "the library stays as it is"
    );

    // A second import brings the type again; nothing is matched with what the stage has.
    let coarse = ("Blinder 1ch Coarse".to_owned(), "Coarse".to_owned(), 1);
    let other = onto_stage(stage_id, &path, "Coarse");
    assert!(ack(&mut session, "fixtureType.importFile", &other).ok);
    let again = onto_stage(stage_id, &path, "Fine");
    assert!(ack(&mut session, "fixtureType.importFile", &again).ok);
    assert_eq!(
        stage_types(&session),
        [fine.clone(), coarse.clone(), fine.clone()]
    );
    assert!(ack(&mut session, "session.undo", "{}").ok);
    assert_eq!(stage_types(&session), [fine, coarse]);
    assert!(ack(&mut session, "session.undo", "{}").ok);
    assert!(ack(&mut session, "session.undo", "{}").ok);
    assert_eq!(stage_types(&session), []);
}

#[test]
fn a_file_or_mode_that_gives_no_fixture_type_comes_onto_no_stage() {
    let folder = tempfile::tempdir().unwrap();
    let (mut session, _library) = session_in(folder.path());
    let stage_id = first_stage_id(&session);
    let path = folder.path().join("blinder.gdtf");
    three_mode_file(&path);
    let refused = |session: &mut Session, body: &str| {
        let rejected = ack(session, "fixtureType.importFile", body);
        assert!(!rejected.ok);
        assert_eq!(stage_types(session), []);
        assert!(!session.dirty());
        assert_eq!(rejected.log, Vec::<String>::new());
        rejected.error.unwrap()
    };

    let no_stage = onto_stage(Uuid::from_u128(999), &path, "Coarse");
    let error = refused(&mut session, &no_stage);
    assert!(error.contains(&Uuid::from_u128(999).to_string()));

    let no_gdtf = folder.path().join("no.gdtf");
    std::fs::write(&no_gdtf, "no archive").unwrap();
    let not_gdtf = format!(
        "{} cannot be imported: it is no GDTF file",
        no_gdtf.display()
    );
    let error = refused(&mut session, &onto_stage(stage_id, &no_gdtf, "Coarse"));
    assert!(error.starts_with(&not_gdtf));

    // The mode must be one Lumeton can show, and it must be named.
    assert_eq!(
        refused(&mut session, &onto_stage(stage_id, &path, "Extra Fine")),
        EXTRA_FINE_LEFT_OUT
    );
    let unnamed = format!(
        r#"{{"stageId":"{stage_id}","path":{},"copyId":"{}"}}"#,
        path_json(&path),
        Uuid::new_v4()
    );
    let error = refused(&mut session, &unnamed);
    assert!(error.contains("one DMX mode at a time"), "{error}");

    // A relative path depends on where the host started.
    let relative = onto_stage(stage_id, Path::new("spot.gdtf"), "Coarse");
    assert_eq!(
        refused(&mut session, &relative),
        "Path spot.gdtf is not absolute."
    );
}

/// Index, kind and name. The show message must count as many.
fn source_offers_reply(session: &mut Session, type_id: &str) -> Vec<(u64, String, String)> {
    let response = session.respond(
        UI,
        &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"r","op":"fixtureType.readSourceOffers","body":{{"fixtureTypeId":"{type_id}"}}}}"#
        ),
    );
    assert!(!response.news.show && !response.news.library);
    let answer = answer(response.reply);
    assert_eq!(answer["type"], "fixtureTypeSourceOffers");
    assert_eq!(log_of(&answer), Vec::<String>::new());
    let offers = answer["offers"].as_array().unwrap();
    let counts = common::show_message_json(session)["sourceOfferCounts"].clone();
    assert_eq!(counts[type_id], offers.len());
    offers
        .iter()
        .map(|offer| {
            let capability: Capability =
                serde_json::from_value(offer["capability"].clone()).unwrap();
            (
                offer["index"].as_u64().unwrap(),
                capability.body.kind_name().to_owned(),
                capability.shown_name().to_owned(),
            )
        })
        .collect()
}

/// Kind and name, on the first type of the stage.
fn stage_capabilities(session: &Session) -> Vec<(String, String)> {
    let fixture_type = first_stage(session)["fixtureTypes"][0].clone();
    fixture_type["capabilities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|capability| {
            let text = |field: &str| capability[field].as_str().unwrap_or("").to_owned();
            (text("kind"), text("name"))
        })
        .collect()
}

#[test]
fn what_an_import_left_in_the_file_is_offered_and_added_on_request() {
    let (folder, path) = gdtf_file(&strobe_description(), &[]);
    let (mut session, _library) = session_in(folder.path());
    let stage_id = first_stage_id(&session);
    assert!(
        ack(
            &mut session,
            "fixtureType.importFile",
            &onto_stage(stage_id, &path, "4 Channel")
        )
        .ok
    );
    let stage = first_stage(&session);
    let type_id = stage["fixtureTypes"][0]["id"].as_str().unwrap().to_owned();
    let text = |pairs: &[(&str, &str)]| -> Vec<(String, String)> {
        let pairs = pairs.iter();
        pairs
            .map(|(kind, name)| ((*kind).to_owned(), (*name).to_owned()))
            .collect()
    };
    assert_eq!(
        stage_capabilities(&session),
        text(&[("dim", ""), ("strobe", "")])
    );

    // The index counts all that the file offers, including what the type holds.
    let offers = source_offers_reply(&mut session, &type_id);
    let named: Vec<_> = offers
        .iter()
        .map(|(index, kind, name)| (*index, kind.as_str(), name.as_str()))
        .collect();
    assert_eq!(
        named,
        [
            (1, "Custom", "Strobe Duration"),
            (3, "Custom", "StrobeRandom"),
            (4, "Custom", "Effect")
        ]
    );

    // The offers go into the part the file names, in one undo step.
    let add = |offers: &str| format!(r#"{{"fixtureTypeId":"{type_id}","offers":{offers}}}"#);
    let added = ack(&mut session, "fixtureType.addFromSource", &add("[1,4]"));
    assert!(added.ok, "{added:?}");
    assert_eq!(
        stage_capabilities(&session),
        text(&[
            ("dim", ""),
            ("strobe", ""),
            ("custom", "Strobe Duration"),
            ("custom", "Effect")
        ])
    );
    let fixture_type = first_stage(&session)["fixtureTypes"][0].clone();
    assert_eq!(
        fixture_type["capabilities"][2]["partId"],
        fixture_type["parts"][0]["id"]
    );
    let left = source_offers_reply(&mut session, &type_id);
    assert_eq!(left, [(3, "Custom".to_owned(), "StrobeRandom".to_owned())]);
    let twice = ack(&mut session, "fixtureType.addFromSource", &add("[1]"));
    assert_eq!(
        twice.error,
        Some(format!(
            "spot.gdtf does not offer entry 1 for fixture type {type_id}."
        ))
    );

    // A removed capability is offered again.
    let dim_id = fixture_type["capabilities"][0]["id"].as_str().unwrap();
    let remove =
        format!(r#"{{"fixtureTypeId":"{type_id}","edit":{{"removeCapability":"{dim_id}"}}}}"#);
    assert!(ack(&mut session, "fixtureType.edit", &remove).ok);
    let again = source_offers_reply(&mut session, &type_id);
    assert_eq!(
        again,
        [
            (0, "Dim".to_owned(), "Dim".to_owned()),
            (3, "Custom".to_owned(), "StrobeRandom".to_owned())
        ]
    );
    assert!(ack(&mut session, "session.undo", "{}").ok);
    assert!(ack(&mut session, "session.undo", "{}").ok);
    assert_eq!(
        stage_capabilities(&session),
        text(&[("dim", ""), ("strobe", "")])
    );
    assert_eq!(source_offers_reply(&mut session, &type_id), offers);

    // Two types that take the same offer do not share its capability.
    let again = onto_stage(stage_id, &path, "4 Channel");
    assert!(ack(&mut session, "fixtureType.importFile", &again).ok);
    let types = || first_stage(&session)["fixtureTypes"].clone();
    let ids = [types()[0]["id"].clone(), types()[1]["id"].clone()];
    for id in ids {
        let body = format!(r#"{{"fixtureTypeId":{id},"offers":[4]}}"#);
        assert!(ack(&mut session, "fixtureType.addFromSource", &body).ok);
    }
    let types = first_stage(&session)["fixtureTypes"].clone();
    let effect = |at: usize| types[at]["capabilities"][2].clone();
    assert_eq!(effect(0)["name"], effect(1)["name"]);
    assert_ne!(effect(0)["id"], effect(1)["id"]);
}

#[test]
fn only_a_type_from_a_file_has_offers() {
    let folder = tempfile::tempdir().unwrap();
    let (mut session, _library) = session_in(folder.path());
    let stage_id = first_stage_id(&session);
    let type_id = Uuid::from_u128(71);
    let own = format!(
        r#"{{"stageId":"{stage_id}","fixtureType":{{"id":"{type_id}","manufacturer":"Acme","name":"Own","parts":[],"defaults":[0],"capabilities":[]}}}}"#
    );
    let put = ack(&mut session, "fixtureType.put", &own);
    assert!(put.ok, "{put:?}");
    let body = format!(r#"{{"fixtureTypeId":"{type_id}"}}"#);
    assert_eq!(
        ack(&mut session, "fixtureType.readSourceOffers", &body).error,
        Some(format!("Fixture type {type_id} comes from no file."))
    );
}

/// Prints what the import makes of every GDTF file in the folder `LUMETON_GDTF_FOLDER`, an absolute
/// path. Runs on request: `LUMETON_GDTF_FOLDER=... cargo test -p lumeton-engine --lib every_gdtf_file --
/// --ignored --nocapture`. `LUMETON_GDTF_DETAIL` names a part of a file name to print those files in
/// detail.
#[test]
#[ignore = "a tool run on request, not a check: it prints what the import makes of the files in LUMETON_GDTF_FOLDER"]
fn every_gdtf_file_of_a_folder_imports_or_says_why_not() {
    fn gdtf_files(folder: &Path, found: &mut Vec<PathBuf>) {
        let Ok(entries) = std::fs::read_dir(folder) else {
            return;
        };
        for path in entries.filter_map(|entry| Some(entry.ok()?.path())) {
            if path.is_dir() {
                gdtf_files(&path, found);
            } else if path
                .extension()
                .is_some_and(|extension| extension == "gdtf")
            {
                found.push(path);
            }
        }
    }
    fn line(capability: &Capability) -> String {
        let spans: Vec<String> = capability
            .body
            .used_spans()
            .iter()
            .map(|span| format!("{}..{}", span.dmx_from, span.dmx_to))
            .take(4)
            .collect();
        format!(
            "{} \"{}\" {}",
            capability.body.kind_name(),
            capability.shown_name(),
            spans.join(" ")
        )
    }
    fn part_names(parts: &imbl::Vector<FixturePart>, names: &mut Vec<String>) {
        for part in parts {
            names.push(part.name.clone());
            part_names(&part.parts, names);
        }
    }
    let folder =
        std::env::var_os("LUMETON_GDTF_FOLDER").expect("LUMETON_GDTF_FOLDER names the folder");
    let detail = std::env::var("LUMETON_GDTF_DETAIL").ok();
    let mut paths = Vec::new();
    gdtf_files(Path::new(&folder), &mut paths);
    paths.sort();
    for path in paths {
        let file_name = path.file_name().unwrap().to_string_lossy().into_owned();
        println!("{file_name}");
        let detailed = detail.as_ref().is_some_and(|part| file_name.contains(part));
        let listed = match fixture_file_modes(&path, Uuid::new_v4) {
            Err(error) => {
                println!("  file rejected: {error}");
                continue;
            }
            Ok(listed) => listed,
        };
        for line in &listed.log_lines {
            println!("  log: {line}");
        }
        for mode in &listed.modes {
            let ImportedType {
                fixture_type,
                log_lines,
                bytes,
                ..
            } = match import_fixture_file(&path, &mode.name, Uuid::new_v4) {
                Err(error) => {
                    println!("  {}: rejected: {error}", mode.name);
                    continue;
                }
                Ok(import) => import,
            };
            let mut names = Vec::new();
            part_names(&fixture_type.parts, &mut names);
            let started = std::time::Instant::now();
            let source = read_gdtf(&bytes).unwrap();
            let read = started.elapsed();
            let warnings = fixture_type.warnings();
            let problems: Vec<_> = warnings.iter().map(|warning| &warning.problem).collect();
            let named = fixture_type.source.as_ref().unwrap();
            let read_mode = SourceMode::read(&source, named, Uuid::new_v4).unwrap();
            let offers = source_offers(&fixture_type, named, &read_mode);
            println!(
                "  {}: {} ({} capabilities, {} more offered, {} parts: {})",
                mode.name,
                fixture_type.name,
                fixture_type.capabilities.len(),
                offers.offers.len(),
                names.len(),
                names.join(", ")
            );
            println!("    warnings (file read in {read:.0?}): {problems:?}");
            if detailed {
                for capability in &fixture_type.capabilities {
                    println!("      {}", line(capability));
                }
                for offer in &offers.offers {
                    println!("      offered: {}", line(&offer.capability));
                }
                for said in &offers.log_lines {
                    println!("      offer log: {said}");
                }
            }
            for line in log_lines {
                println!("    log: {line}");
            }
        }
    }
}
