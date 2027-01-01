//! Small GDTF files for the tests of the reader and the import.

use std::io::Write;
use std::path::Path;

pub(crate) const NO_MOVE: &str = "{1,0,0,0}{0,1,0,0}{0,0,1,0}{0,0,0,1}";

/// The `description.xml` of a device "Spot 1" by "Acme".
pub(crate) fn description(version: &str, wheels: &str, geometries: &str, modes: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="no"?>
<GDTF DataVersion="{version}">
  <FixtureType Name="Spot 1" ShortName="S1" LongName="Spot One" Manufacturer="Acme" Description="" FixtureTypeID="5C1B9D4E-0F0A-4E7B-9C54-0D5F3B1C2A10">
    <AttributeDefinitions><FeatureGroups/><Attributes/></AttributeDefinitions>
    <Wheels>{wheels}</Wheels>
    <Geometries>{geometries}</Geometries>
    <DMXModes>{modes}</DMXModes>
  </FixtureType>
</GDTF>"#
    )
}

/// GDTF 1.2 with only the geometry "Base".
pub(crate) fn plain(modes: &str) -> String {
    let base = format!(r#"<Geometry Name="Base" Position="{NO_MOVE}"/>"#);
    description("1.2", "", &base, modes)
}

pub(crate) fn mode(name: &str, geometry: &str, channels: &str) -> String {
    format!(
        r#"<DMXMode Name="{name}" Geometry="{geometry}"><DMXChannels>{channels}</DMXChannels><Relations/></DMXMode>"#
    )
}

/// A channel with one logical channel; `functions` are its `ChannelFunction`s. An empty `offset`
/// means no address.
pub(crate) fn channel(geometry: &str, offset: &str, attribute: &str, functions: &str) -> String {
    format!(
        r#"<DMXChannel DMXBreak="1" Offset="{offset}" Geometry="{geometry}" Highlight="None"><LogicalChannel Attribute="{attribute}">{functions}</LogicalChannel></DMXChannel>"#
    )
}

/// Covers the whole channel. `more` adds attributes.
pub(crate) fn function(attribute: &str, more: &str) -> String {
    format!(r#"<ChannelFunction Name="{attribute}" Attribute="{attribute}" DMXFrom="0/1" {more}/>"#)
}

/// One byte with one function.
pub(crate) fn simple(geometry: &str, offset: u16, attribute: &str) -> String {
    channel(
        geometry,
        &offset.to_string(),
        attribute,
        &function(attribute, ""),
    )
}

/// Packs a file with the pictures of its wheels.
pub(crate) fn write_gdtf(path: &Path, description: &str, wheel_media: &[(&str, Vec<u8>)]) {
    let mut archive = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    archive.start_file("description.xml", options).unwrap();
    archive.write_all(description.as_bytes()).unwrap();
    for (name, png) in wheel_media {
        archive
            .start_file(format!("wheels/{name}.png"), options)
            .unwrap();
        archive.write_all(png).unwrap();
    }
    archive.finish().unwrap();
}
