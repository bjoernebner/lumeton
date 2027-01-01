//! The file a fixture type comes from, whatever its format: a type is made of one of its modes
//! (`import`), and the type can take more from it later (`offers`).
//!
//! The formats differ only here and in [`SourceFormat`]: a new one is an arm in the matches of both.

mod import;
mod offers;

pub(crate) use import::{FixtureFileMode, FixtureFileModes, ImportError, ImportedType};
pub(crate) use import::{fixture_file_modes, import_fixture_file};
pub(crate) use offers::{SourceMode, SourceOffer, SourceOfferError, SourceOffers};
pub(crate) use offers::{source_offers, with_source_offers};

use crate::gdtf_import::{GdtfFileError, GdtfModeRejection, GdtfSource};
use crate::lightkey_import::{LightkeyDefinition, LightkeyFileError, LightkeyModeRejection};
use crate::model::{FixturePart, SourceFormat};
use crate::ofl_import::{OflDefinition, OflFileError, OflModeRejection};
use crate::qlc_import::{QlcDefinition, QlcFileError, QlcModeRejection};
use crate::type_proposal::{ContentRejection, FileContents, ModeContent};
use imbl::Vector;
use uuid::Uuid;

/// The parsed file of a fixture type.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum SourceFile {
    Gdtf(Box<GdtfSource>),
    Ofl(Box<OflDefinition>),
    QlcPlus(Box<QlcDefinition>),
    Lightkey(Box<LightkeyDefinition>),
}

/// Why a file cannot be read at all: what is wrong, what the user can do, then the technical reason
/// in parentheses.
#[derive(Debug, thiserror::Error)]
pub enum SourceFileError {
    #[error("it is far larger than any real fixture file. Look for another version of the file.")]
    TooLarge,
    #[error("its fixture has no name. Look for another version of the file.")]
    DeviceWithoutName,
    #[error(
        "it has no DMX mode, so there is nothing to import. Look for another version of the file."
    )]
    NoModes,
    #[error(transparent)]
    Gdtf(#[from] GdtfFileError),
    #[error(transparent)]
    Ofl(#[from] OflFileError),
    #[error(transparent)]
    QlcPlus(#[from] QlcFileError),
    #[error(transparent)]
    Lightkey(#[from] LightkeyFileError),
}

/// Why Lumeton cannot show a mode: in plain words, then what the file says in parentheses. The text
/// goes on after `cannot be imported:`.
#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error(transparent)]
pub enum ModeRejection {
    Gdtf(#[from] GdtfModeRejection),
    Ofl(#[from] OflModeRejection),
    QlcPlus(#[from] QlcModeRejection),
    Lightkey(#[from] LightkeyModeRejection),
    Content(#[from] ContentRejection),
}

/// A mode Lumeton cannot show, with its device and its name in the file.
#[derive(Clone, Debug, thiserror::Error)]
#[error("{device}, {mode} cannot be imported: {rejection}.")]
pub struct RejectedMode {
    pub device: String,
    pub mode: String,
    pub rejection: Box<ModeRejection>,
}

/// A mode as the reader of its format gives it.
struct ReadMode {
    parts: Vector<FixturePart>,
    content: ModeContent,
    /// What the mode came without, for the Log.
    notes: Vec<String>,
}

impl SourceFile {
    pub(crate) fn read(format: SourceFormat, file: &[u8]) -> Result<Self, SourceFileError> {
        let mut source = Self::read_without_pictures(format, file)?;
        match &mut source {
            Self::Gdtf(gdtf) => gdtf.read_pictures(file)?,
            // They only name their pictures.
            Self::Ofl(_) | Self::QlcPlus(_) | Self::Lightkey(_) => {}
        }
        Ok(source)
    }

    /// Faster, for a list of the modes.
    fn read_without_pictures(format: SourceFormat, file: &[u8]) -> Result<Self, SourceFileError> {
        let source = match format {
            SourceFormat::Gdtf => Self::Gdtf(Box::new(GdtfSource::read(file)?)),
            SourceFormat::Ofl => Self::Ofl(Box::new(OflDefinition::read(file)?)),
            SourceFormat::QlcPlus => Self::QlcPlus(Box::new(QlcDefinition::read(file)?)),
            SourceFormat::Lightkey => Self::Lightkey(Box::new(LightkeyDefinition::read(file)?)),
        };
        if source.device().trim().is_empty() {
            return Err(SourceFileError::DeviceWithoutName);
        }
        if source.mode_names().is_empty() {
            return Err(SourceFileError::NoModes);
        }
        Ok(source)
    }

    /// `None` for a format that only names its pictures.
    pub(crate) fn contents(&self) -> Option<&FileContents> {
        match self {
            Self::Gdtf(source) => Some(&source.contents),
            Self::Ofl(_) | Self::QlcPlus(_) | Self::Lightkey(_) => None,
        }
    }

    fn manufacturer(&self) -> &str {
        match self {
            Self::Gdtf(source) => source.manufacturer(),
            Self::Ofl(source) => source.manufacturer(),
            Self::QlcPlus(source) => source.manufacturer(),
            Self::Lightkey(source) => source.manufacturer(),
        }
    }

    fn device(&self) -> &str {
        match self {
            Self::Gdtf(source) => source.device(),
            Self::Ofl(source) => source.device(),
            Self::QlcPlus(source) => source.device(),
            Self::Lightkey(source) => source.device(),
        }
    }

    /// In the order of the file.
    fn mode_names(&self) -> Vec<&str> {
        match self {
            Self::Gdtf(source) => source.mode_names().collect(),
            Self::Ofl(source) => source.mode_names().collect(),
            Self::QlcPlus(source) => source.mode_names().collect(),
            Self::Lightkey(source) => source.mode_names().collect(),
        }
    }

    /// The first DMX mode of this name.
    fn mode(&self, name: &str, new_id: fn() -> Uuid) -> Option<Result<ReadMode, RejectedMode>> {
        let mut notes = Vec::new();
        let read: Result<_, ModeRejection> = match self {
            Self::Gdtf(source) => (source.mode(name, new_id, &mut notes)?).map_err(Into::into),
            Self::Ofl(source) => source.mode(name, new_id)?.map_err(Into::into),
            Self::QlcPlus(source) => source.mode(name, new_id)?.map_err(Into::into),
            Self::Lightkey(source) => source.mode(name, new_id)?.map_err(Into::into),
        };
        Some(match read {
            Ok((parts, content)) => Ok(ReadMode {
                parts,
                content,
                notes,
            }),
            Err(rejection) => Err(self.rejected(name, rejection)),
        })
    }

    fn rejected(&self, mode: &str, rejection: ModeRejection) -> RejectedMode {
        RejectedMode {
            device: self.device().to_owned(),
            mode: mode.to_owned(),
            rejection: Box::new(rejection),
        }
    }
}
