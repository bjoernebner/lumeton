//! The fixture types that ship with Lumeton: one file per DMX mode, in a folder for its device
//! within a folder for the manufacturer (`Robe/Robin 600E Spot/Robin 600E Spot 25ch Mode 2.lumtype`).
//! There are thousands, so a listing takes everything from the paths and opens no file.

use super::{EntryFile, LibraryEntryKind, LibraryError, Source, children, entry_files};
use serde::Serialize;
use std::path::{Path, PathBuf};
use ts_rs::TS;
use uuid::Uuid;

/// The devices are sorted by name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FactoryManufacturer {
    pub name: String,
    pub devices: Vec<FactoryDevice>,
}

/// The modes are sorted by their number of channels, then by name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FactoryDevice {
    pub name: String,
    pub modes: Vec<FactoryMode>,
}

/// `id` is the id of the fixture type in the library.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FactoryMode {
    pub id: Uuid,
    /// The name of the type without its device: `25ch Mode 2`.
    pub name: String,
    /// The number of DMX addresses.
    pub channel_count: usize,
}

#[derive(Debug, Default)]
pub(crate) struct FactoryTypes {
    pub manufacturers: Vec<FactoryManufacturer>,
    pub files: Vec<EntryFile>,
    pub errors: Vec<String>,
}

impl FactoryTypes {
    pub(crate) fn list(root: &Path) -> Self {
        let mut types = Self::default();
        for folder in types.folders_in(root) {
            let mut devices = Vec::new();
            for device in types.folders_in(&folder.path) {
                let place = format!("{}/{}", folder.name, device.name);
                match entry_files(Source::Factory, KIND, Some(&place), &device.path) {
                    Ok(files) => devices.extend(types.device_of(device.name, files)),
                    Err(error) => types.errors.push(error.to_string()),
                }
            }
            devices.sort_by_cached_key(|device| device.name.to_lowercase());
            types.manufacturers.push(FactoryManufacturer {
                name: folder.name,
                devices,
            });
        }
        types
            .manufacturers
            .sort_by_cached_key(|manufacturer| manufacturer.name.to_lowercase());
        types
    }

    fn folders_in(&mut self, path: &Path) -> Vec<Folder> {
        // The app always ships these folders, so an empty one is reported too.
        let paths = match children(path) {
            Ok(paths) if paths.is_empty() => Err(LibraryError::List {
                path: path.to_path_buf(),
                source: std::io::ErrorKind::NotFound.into(),
            }),
            paths => paths,
        };
        let paths = paths.unwrap_or_else(|error| {
            self.errors.push(error.to_string());
            Vec::new()
        });
        let folders = paths.into_iter().filter_map(|path| {
            let name = path.file_name()?.to_str()?.to_owned();
            Some(Folder { name, path })
        });
        folders.collect()
    }

    /// `None` for a device without a mode.
    fn device_of(&mut self, name: String, files: Vec<EntryFile>) -> Option<FactoryDevice> {
        let mut modes = Vec::new();
        for file in files {
            match mode_of(&name, &file) {
                Some(mode) => {
                    modes.push(mode);
                    self.files.push(file);
                }
                None => self.errors.push(format!(
                    "{} is not named by its device and its number of channels.",
                    file.path.display()
                )),
            }
        }
        modes.sort_by_cached_key(|mode| (mode.channel_count, mode.name.to_lowercase()));
        (!modes.is_empty()).then_some(FactoryDevice { name, modes })
    }
}

const KIND: LibraryEntryKind = LibraryEntryKind::FixtureType;

struct Folder {
    name: String,
    path: PathBuf,
}

/// Reads `25ch Mode 2` behind the name of the device.
fn mode_of(device: &str, file: &EntryFile) -> Option<FactoryMode> {
    let name = file.name.strip_prefix(device)?.strip_prefix(' ')?;
    let count = name.split(' ').next()?.strip_suffix("ch")?;
    Some(FactoryMode {
        id: file.id,
        name: name.to_owned(),
        channel_count: count.parse().ok()?,
    })
}
