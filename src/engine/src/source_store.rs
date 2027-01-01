//! The original files that fixture types were imported from, on this computer:
//! `<store>/{sha256}/{file name}`. A fixture type names its file by name and hash (`FixtureSource`)
//! and never carries its bytes, so a shared show holds no file of a manufacturer. On another
//! computer the user can put the file into its folder. A file whose hash does not match its folder
//! counts as missing.

use crate::model::FixtureSource;
use crate::persistence::write_file;
use std::io;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceStore {
    folder: PathBuf,
}

impl SourceStore {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    pub(crate) fn folder_of(&self, source: &FixtureSource) -> PathBuf {
        self.folder.join(&source.file_hash)
    }

    /// Keeps the file under its hash, unless it is there already.
    pub(crate) fn keep(&self, source: &FixtureSource, file: &[u8]) -> io::Result<()> {
        if self.find(source).is_ok() {
            return Ok(());
        }
        let folder = self.folder_of(source);
        std::fs::create_dir_all(&folder)?;
        write_file(&folder.join(&source.file_name), file)
    }

    /// The file by its name, else any other file in the folder with the right hash, in case the
    /// user renamed it.
    pub(crate) fn find(&self, source: &FixtureSource) -> Result<Vec<u8>, SourceMissing> {
        let folder = self.folder_of(source);
        let named = folder.join(&source.file_name);
        let mut candidates = vec![named.clone()];
        if let Ok(entries) = std::fs::read_dir(&folder) {
            let mut others: Vec<PathBuf> = entries
                .filter_map(|entry| Some(entry.ok()?.path()))
                .filter(|path| path.is_file() && *path != named)
                .collect();
            others.sort();
            candidates.extend(others);
        }
        let file_name = source.file_name.clone();
        let mut first_wrong = None;
        let mut first_unread = None;
        for path in candidates {
            match std::fs::read(&path) {
                Ok(bytes) if FixtureSource::file_hash_of(&bytes) == source.file_hash => {
                    return Ok(bytes);
                }
                Ok(_) => {
                    first_wrong.get_or_insert(path);
                }
                // The usual case on another computer.
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => {
                    first_unread.get_or_insert(error);
                }
            }
        }
        Err(match (first_wrong, first_unread) {
            (Some(path), _) => SourceMissing::WrongBytes { file_name, path },
            (None, Some(error)) => SourceMissing::Unreadable {
                file_name,
                reason: error.to_string(),
            },
            (None, None) => SourceMissing::NotHere { file_name, folder },
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SourceMissing {
    /// The usual case on another computer.
    #[error("{file_name} is not on this computer; Lumeton reads it from {}.", folder.display())]
    NotHere { file_name: String, folder: PathBuf },
    #[error(
        "{} is not {file_name}: its bytes have another hash than its folder, so Lumeton does not read it.",
        path.display()
    )]
    WrongBytes { file_name: String, path: PathBuf },
    /// The disk refuses the file, or it is not of its format. The reason is text, because the
    /// session keeps it and repeats it.
    #[error("{file_name} cannot be read: {reason}")]
    Unreadable { file_name: String, reason: String },
}

impl SourceMissing {
    /// A wrong file is worth a line in the Log, a missing one is not.
    pub(crate) fn is_wrong_file(&self) -> bool {
        !matches!(self, Self::NotHere { .. })
    }
}
