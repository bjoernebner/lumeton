//! Reads all modes of both sources, in a fixed order.

use super::same_device::own_manufacturer;
use crate::model::{FixturePart, FixtureSource};
use crate::ofl_import::{OflDefinition, OflFileError};
use crate::qlc_import::QlcDefinition;
use crate::type_proposal::{ModeContent, SourceChannel};
use imbl::Vector;
use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Origin {
    Ofl,
    Qlc,
}

impl fmt::Display for Origin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Ofl => "OFL",
            Self::Qlc => "QLC+",
        })
    }
}

impl Origin {
    /// The folder of its files.
    pub(super) fn folder(self) -> &'static str {
        match self {
            Self::Ofl => "ofl",
            Self::Qlc => "qlcplus",
        }
    }

    pub(super) fn of_file(file: &str) -> Self {
        if file.starts_with(Self::Ofl.folder()) {
            Self::Ofl
        } else {
            Self::Qlc
        }
    }
}

/// One mode of a device, or why Lumeton cannot show it.
pub(super) struct SourceMode {
    pub origin: Origin,
    /// From the folder that holds both sources.
    pub file: String,
    /// The SHA-256 of the file.
    pub file_hash: String,
    pub manufacturer: String,
    pub device: String,
    pub name: String,
    pub channels: Vec<SourceChannel>,
    pub content: Result<(Vector<FixturePart>, ModeContent), String>,
}

/// The modes of the OFL, then those of QLC+. `folder` holds both sources.
pub(super) fn all_modes(folder: &Path) -> Vec<SourceMode> {
    let (mut modes, manufacturers) = ofl_modes(folder);
    modes.extend(qlc_modes(folder, &manufacturers));
    modes
}

/// The modes, and all manufacturers by the name to show.
fn ofl_modes(folder: &Path) -> (Vec<SourceMode>, Vec<String>) {
    let fixtures = folder.join(Origin::Ofl.folder()).join("fixtures");
    let text = std::fs::read(fixtures.join("manufacturers.json")).expect("the manufacturers");
    let entries: BTreeMap<String, Value> = serde_json::from_slice(&text).expect("manufacturers");
    let mut modes = Vec::new();
    let mut manufacturers = Vec::new();
    for (key, entry) in entries {
        // The address of the schema has no name, and a manufacturer may have no folder.
        let Some(manufacturer) = entry["name"].as_str() else {
            continue;
        };
        manufacturers.push(manufacturer.to_owned());
        for file in files_below(&fixtures.join(key), "json") {
            let bytes = std::fs::read(&file).expect("a file");
            let definition = match OflDefinition::read(&bytes) {
                Ok(definition) => definition,
                // The device is listed under its new name.
                Err(OflFileError::Moved(_)) => continue,
                Err(error) => panic!("{}: {error}", file.display()),
            };
            let place = place_in(folder, &file);
            let file_hash = FixtureSource::file_hash_of(&bytes);
            for name in definition.mode_names() {
                let content = definition.mode(name, Uuid::new_v4).expect("the mode");
                modes.push(SourceMode {
                    origin: Origin::Ofl,
                    file: place.clone(),
                    file_hash: file_hash.clone(),
                    manufacturer: manufacturer.to_owned(),
                    device: definition.device().to_owned(),
                    name: name.to_owned(),
                    channels: definition.source_channels(name),
                    content: content.map_err(|rejection| rejection.to_string()),
                });
            }
        }
    }
    (modes, manufacturers)
}

/// `manufacturers` are those of the OFL.
fn qlc_modes(folder: &Path, manufacturers: &[String]) -> Vec<SourceMode> {
    let mut modes = Vec::new();
    let fixtures = folder.join(Origin::Qlc.folder()).join("resources/fixtures");
    for file in files_below(&fixtures, "qxf") {
        let bytes = std::fs::read(&file).expect("a file");
        let definition = QlcDefinition::read(&bytes)
            .unwrap_or_else(|error| panic!("{}: {error}", file.display()));
        let place = place_in(folder, &file);
        let file_hash = FixtureSource::file_hash_of(&bytes);
        for name in definition.mode_names() {
            let content = definition.mode(name, Uuid::new_v4).expect("the mode");
            modes.push(SourceMode {
                origin: Origin::Qlc,
                file: place.clone(),
                file_hash: file_hash.clone(),
                manufacturer: own_manufacturer(definition.manufacturer(), manufacturers).to_owned(),
                device: definition.device().to_owned(),
                name: name.to_owned(),
                channels: definition.source_channels(name),
                content: content.map_err(|rejection| rejection.to_string()),
            });
        }
    }
    modes
}

/// The path of a file from `folder`, with `/` on every system.
pub(super) fn place_in(folder: &Path, file: &Path) -> String {
    let place = file.strip_prefix(folder).expect("in the folder");
    let names = place.iter().map(|name| name.to_str().expect("text"));
    names.collect::<Vec<_>>().join("/")
}

/// Sorted by path. Without the folder there are none.
pub(super) fn files_below(folder: &Path, ending: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            files.extend(files_below(&path, ending));
        } else if path.extension().is_some_and(|found| found == ending) {
            files.push(path);
        }
    }
    files.sort();
    files
}
