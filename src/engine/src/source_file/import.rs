//! Lists the DMX modes of a fixture file and makes a fixture type of one.

use super::{RejectedMode, SourceFile, SourceFileError};
use crate::model::{FixtureSource, FixtureType, SourceFormat};
use crate::type_proposal::{ContentRejection, TypeHead, log_lines};
use serde::Serialize;
use std::collections::HashSet;
use std::fs::File;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use ts_rs::TS;
use uuid::Uuid;

/// A text takes many times its size once it is read. The largest real files have 8 MB, most of it 3D
/// models, as text 0.3 MB, and 2.6 MB for a Lightkey profile with 142 modes.
fn most_bytes(format: SourceFormat) -> u64 {
    match format {
        SourceFormat::Gdtf => 64 << 20,
        SourceFormat::Ofl | SourceFormat::QlcPlus => 8 << 20,
        SourceFormat::Lightkey => 32 << 20,
    }
}

/// A DMX mode the user can choose before an import.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FixtureFileMode {
    /// An import names the mode by it.
    pub name: String,
    /// The number of DMX addresses.
    pub channels: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FixtureFileModes {
    /// In the order of the file. Of two modes with one name only the first is listed.
    pub modes: Vec<FixtureFileMode>,
    /// One line with the reason for each mode that is not listed.
    pub log_lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ImportedType {
    pub fixture_type: FixtureType,
    /// One line with the reason for each thing the mode came without.
    pub log_lines: Vec<String>,
    /// The bytes of the file, for the store.
    pub bytes: Vec<u8>,
    /// The parsed file, so it is opened only once.
    pub file: SourceFile,
}

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error(
        "{path} cannot be imported: Lumeton reads fixture files of GDTF (.gdtf), QLC+ (.qxf), the Open Fixture Library (.json) and Lightkey (.lightkeyfxt)."
    )]
    UnknownFormat { path: PathBuf },
    #[error("{path} could not be opened: {source}")]
    Open { path: PathBuf, source: io::Error },
    /// A type names its file, and documents only accept a bare name.
    #[error(
        "{path} cannot be imported under this name: it holds a backslash or letters that are no text. Rename the file."
    )]
    FileName { path: PathBuf },
    #[error("{path} cannot be imported: {source}")]
    Unreadable {
        path: PathBuf,
        source: SourceFileError,
    },
    #[error("{path} has no DMX mode \"{mode}\".")]
    NoMode { path: PathBuf, mode: String },
    #[error("{0} Choose another mode.")]
    ModeRejected(#[from] RejectedMode),
}

/// The bytes of a file whose format its ending tells.
struct FixtureFile<'a> {
    path: &'a Path,
    format: SourceFormat,
    name: &'a str,
    bytes: Vec<u8>,
}

impl<'a> FixtureFile<'a> {
    fn at(path: &'a Path) -> Result<Self, ImportError> {
        let owned = || path.to_owned();
        let format = SourceFormat::of_path(path)
            .ok_or_else(|| ImportError::UnknownFormat { path: owned() })?;
        let most = most_bytes(format);
        let mut bytes = Vec::new();
        // One byte more shows that the limit is passed.
        File::open(path)
            .and_then(|file| file.take(most + 1).read_to_end(&mut bytes))
            .map_err(|source| ImportError::Open {
                path: owned(),
                source,
            })?;
        if bytes.len() as u64 > most {
            return Err(ImportError::Unreadable {
                path: owned(),
                source: SourceFileError::TooLarge,
            });
        }
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| FixtureSource::is_bare_file_name(name))
            .ok_or_else(|| ImportError::FileName { path: owned() })?;
        Ok(Self {
            path,
            format,
            name,
            bytes,
        })
    }

    fn read_with(
        &self,
        read: fn(SourceFormat, &[u8]) -> Result<SourceFile, SourceFileError>,
    ) -> Result<SourceFile, ImportError> {
        read(self.format, &self.bytes).map_err(|source| ImportError::Unreadable {
            path: self.path.to_owned(),
            source,
        })
    }
}

/// Modes without a name or with one that is taken are left out with a Log line, and so are those
/// Lumeton cannot show.
pub(crate) fn fixture_file_modes(
    path: &Path,
    new_id: fn() -> Uuid,
) -> Result<FixtureFileModes, ImportError> {
    let source = FixtureFile::at(path)?.read_with(SourceFile::read_without_pictures)?;
    let device = source.device();
    let mut modes = Vec::new();
    let mut rejected = Vec::new();
    let mut log_lines = Vec::new();
    let mut names = HashSet::new();
    for (place, name) in (1..).zip(source.mode_names()) {
        if name.trim().is_empty() {
            log_lines.push(format!(
                "{device}: left out DMX mode {place} of the file, which has no name"
            ));
            continue;
        }
        if !names.insert(name) {
            log_lines.push(format!(
                "{device}, {name}: left out a second DMX mode of this name"
            ));
            continue;
        }
        match source.mode(name, new_id) {
            Some(Ok(read)) => modes.push(FixtureFileMode {
                name: name.to_owned(),
                channels: read.content.defaults.len(),
            }),
            Some(Err(rejection)) => rejected.push(rejection),
            None => {}
        }
    }
    let advice = if modes.is_empty() {
        "Look for another version of the file."
    } else {
        "Choose another mode."
    };
    log_lines.extend(rejected.iter().map(|mode| format!("{mode} {advice}")));
    Ok(FixtureFileModes { modes, log_lines })
}

/// Makes a fixture type of one mode.
pub(crate) fn import_fixture_file(
    path: &Path,
    mode: &str,
    new_id: fn() -> Uuid,
) -> Result<ImportedType, ImportError> {
    let file = FixtureFile::at(path)?;
    let source = file.read_with(SourceFile::read)?;
    let read = source
        .mode(mode, new_id)
        .ok_or_else(|| ImportError::NoMode {
            path: path.to_owned(),
            mode: mode.to_owned(),
        })??;
    let head = TypeHead {
        manufacturer: source.manufacturer(),
        device: source.device(),
        mode,
        source: Some(FixtureSource::new(
            file.format,
            file.name.to_owned(),
            &file.bytes,
            mode.to_owned(),
        )),
    };
    // Every part of the file comes, even an empty one. The user can delete what is not needed.
    let fixture_type = read
        .content
        .fixture_type(head, read.parts, new_id)
        .map_err(|error| source.rejected(mode, ContentRejection::from(error).into()))?;
    let not_created = log_lines(&read.content.remarks);
    let empty = fixture_type.capabilities.is_empty().then(|| {
        let offered = read.content.proposed.len();
        format!("comes without a capability; the file offers {offered}")
    });
    let device = source.device();
    let log_lines = (read.notes.iter().chain(&not_created).chain(&empty))
        .map(|note| format!("{device}, {mode}: {note}"))
        .collect();
    Ok(ImportedType {
        fixture_type,
        log_lines,
        bytes: file.bytes,
        file: source,
    })
}
