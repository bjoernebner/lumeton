//! The library: effects, fixture types, stages and controller profiles, one file per entry. The
//! [`FactoryLibrary`] ships with the app and is read-only; the [`UserLibrary`] is the user's own
//! folder. An entry is its file: the file name is its name, and its id is computed from where the
//! file lies, so it changes when the file is renamed or moved. Shows hold copies; nothing in the
//! library is edited in place.

use crate::dmx::StageUniverses;
use crate::midi::controller_profile::ControllerProfile;
use crate::model::{Effect, EffectFile, EffectType, FixtureType, FixtureTypeFile, Form, StageFile};
use crate::persistence::{Document, DocumentFileError, read_document_file};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::{fmt, fs, io};
use ts_rs::TS;
use uuid::Uuid;

mod factory;
mod factory_types;
mod user;

pub use factory::FactoryLibrary;
pub use factory_types::{FactoryDevice, FactoryManufacturer, FactoryMode};
pub use user::UserLibrary;
#[cfg(test)]
pub(crate) use {factory_types::FactoryTypes, user::file_stem};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum LibraryEntryKind {
    Effect,
    FixtureType,
    Stage,
    ControllerProfile,
}

impl LibraryEntryKind {
    pub(crate) const ALL: [Self; 4] = [
        Self::Effect,
        Self::FixtureType,
        Self::Stage,
        Self::ControllerProfile,
    ];

    /// The same ending as for files that users pass on, e.g. `Bounce.lumfx`.
    pub(crate) fn file_extension(self) -> &'static str {
        match self {
            Self::Effect => "lumfx",
            Self::FixtureType => "lumtype",
            Self::Stage => "lumstage",
            Self::ControllerProfile => "lumctrl",
        }
    }

    /// The words for such a file in a message.
    pub(crate) fn file_words(self) -> &'static str {
        match self {
            Self::Effect => "Effect file",
            Self::FixtureType => "Fixture type file",
            Self::Stage => "Stage file",
            Self::ControllerProfile => "Controller profile file",
        }
    }
}

impl fmt::Display for LibraryEntryKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Effect => "Effect",
            Self::FixtureType => "Fixture type",
            Self::Stage => "Stage",
            Self::ControllerProfile => "Controller profile",
        })
    }
}

/// What a file of the library holds.
pub(crate) trait LibraryContent: Document {
    const KIND: LibraryEntryKind;
    fn summary(&self) -> LibraryEntryContent;
}

impl LibraryContent for EffectFile {
    const KIND: LibraryEntryKind = LibraryEntryKind::Effect;

    fn summary(&self) -> LibraryEntryContent {
        LibraryEntryContent::Effect {
            effect_type: self.effect_type(),
            form: self.form(),
            description: self.description().to_owned(),
        }
    }
}

impl LibraryContent for FixtureTypeFile {
    const KIND: LibraryEntryKind = LibraryEntryKind::FixtureType;

    fn summary(&self) -> LibraryEntryContent {
        LibraryEntryContent::FixtureType {
            manufacturer: self.manufacturer().to_owned(),
            channel_count: self.channel_count(),
        }
    }
}

impl LibraryContent for StageFile {
    const KIND: LibraryEntryKind = LibraryEntryKind::Stage;

    fn summary(&self) -> LibraryEntryContent {
        LibraryEntryContent::Stage {
            fixture_count: self.fixtures.len(),
            universes: self.universes.clone(),
        }
    }
}

impl LibraryContent for ControllerProfile {
    const KIND: LibraryEntryKind = LibraryEntryKind::ControllerProfile;

    fn summary(&self) -> LibraryEntryContent {
        LibraryEntryContent::ControllerProfile {}
    }
}

/// The content of a file with the name of the file, which is the name of what it holds.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Named<T> {
    pub name: String,
    pub content: T,
}

impl Named<EffectFile> {
    pub(crate) fn into_effect(self, id: Uuid) -> Effect {
        self.content.into_effect(id, self.name)
    }
}

impl Named<FixtureTypeFile> {
    pub(crate) fn into_fixture_type(self, id: Uuid) -> FixtureType {
        self.content.into_fixture_type(id, self.name)
    }
}

/// `what` names the file in an error, e.g. `Effect file`.
pub(crate) fn read_named_file<T: LibraryContent>(
    what: &'static str,
    path: &Path,
) -> Result<Named<T>, DocumentFileError> {
    let name = path.file_stem().unwrap_or_default();
    Ok(Named {
        name: name.to_string_lossy().into_owned(),
        content: read_document_file(what, path)?,
    })
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryError {
    #[error("{kind} {id} is not in the library.")]
    NotFound { kind: LibraryEntryKind, id: Uuid },
    #[error("{kind} {id} ships with Lumeton and stays as it is.")]
    ShipsWithLumeton { kind: LibraryEntryKind, id: Uuid },
    #[error("Library folder {path} could not be listed: {source}")]
    List { path: PathBuf, source: io::Error },
    #[error(transparent)]
    File(#[from] DocumentFileError),
    #[error("{path} could not be moved to the {TRASH}: {source}")]
    Trash { path: PathBuf, source: trash::Error },
    #[error("{path} is no broken {kind} file of the library.")]
    NotABrokenFile {
        path: PathBuf,
        kind: LibraryEntryKind,
    },
    #[error("{from} could not be moved to {to}: {source}")]
    Move {
        from: PathBuf,
        to: PathBuf,
        source: io::Error,
    },
    #[error("A folder cannot be named \"{name}\": {reason}.")]
    FolderName { name: String, reason: &'static str },
    #[error("The library has a folder \"{name}\" already.")]
    FolderExists { name: String },
    #[error("The library has no folder \"{name}\".")]
    FolderNotFound { name: String },
    #[error("Library folder {path} could not be created: {source}")]
    CreateFolder { path: PathBuf, source: io::Error },
    #[error("Library folder {path} could not be deleted: {source}")]
    DeleteFolder { path: PathBuf, source: io::Error },
}

/// Several entries were to move, and one could not. Those in `moved` have moved and stay there, so
/// their ids have changed.
#[derive(Debug, thiserror::Error)]
#[error("{error}")]
pub(crate) struct MoveStopped {
    pub moved: Vec<MovedLibraryEntry>,
    pub error: Box<LibraryError>,
}

impl From<LibraryError> for MoveStopped {
    fn from(error: LibraryError) -> Self {
        Self {
            moved: Vec::new(),
            error: error.into(),
        }
    }
}

/// The name of the system's bin.
pub(crate) const TRASH: &str = if cfg!(windows) {
    "Recycle Bin"
} else {
    "Trash"
};

/// What a listing shows of an entry, by its kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum LibraryEntryContent {
    Effect {
        #[serde(rename = "type")]
        effect_type: EffectType,
        form: Form,
        /// Empty when nobody wrote one.
        description: String,
    },
    FixtureType {
        manufacturer: String,
        /// The number of DMX addresses of a fixture.
        channel_count: usize,
    },
    Stage {
        fixture_count: usize,
        universes: StageUniverses,
    },
    ControllerProfile {},
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
pub struct LibraryEntry {
    pub id: Uuid,
    pub name: String,
    #[serde(flatten)]
    pub content: LibraryEntryContent,
}

/// An entry whose file was renamed or moved, and with that its id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
pub struct MovedLibraryEntry {
    pub from: Uuid,
    pub to: Uuid,
}

/// Folders hold only entries, no other folders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
pub struct LibraryFolder {
    pub name: String,
    pub entries: Vec<LibraryEntry>,
}

/// Folders first, then the entries of the top level, both by name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
pub struct LibraryTree {
    pub folders: Vec<LibraryFolder>,
    pub entries: Vec<LibraryEntry>,
}

impl LibraryTree {
    /// Those in folders first.
    #[cfg(test)]
    pub(crate) fn all_entries(&self) -> impl Iterator<Item = &LibraryEntry> {
        let in_folders = self.folders.iter().flat_map(|folder| &folder.entries);
        in_folders.chain(&self.entries)
    }

    fn sort(&mut self) {
        self.folders
            .sort_by_cached_key(|folder| by_alphabet(&folder.name));
        for folder in &mut self.folders {
            sort_entries(&mut folder.entries);
        }
        sort_entries(&mut self.entries);
    }
}

fn sort_entries(entries: &mut [LibraryEntry]) {
    entries.sort_by_cached_key(|entry| by_alphabet(&entry.name));
}

/// Sorts `band` beside `Band`, in one fixed order.
fn by_alphabet(name: &str) -> (String, String) {
    (name.to_lowercase(), name.to_string())
}

/// The fixture types are listed by manufacturer and device.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct FactoryTrees {
    pub effects: LibraryTree,
    pub fixture_types: Vec<FactoryManufacturer>,
    pub stages: LibraryTree,
    pub controller_profiles: LibraryTree,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LibraryTrees {
    pub effects: LibraryTree,
    pub fixture_types: LibraryTree,
    pub stages: LibraryTree,
    pub controller_profiles: LibraryTree,
}

impl LibraryTrees {
    fn of_mut(&mut self, kind: LibraryEntryKind) -> &mut LibraryTree {
        match kind {
            LibraryEntryKind::Effect => &mut self.effects,
            LibraryEntryKind::FixtureType => &mut self.fixture_types,
            LibraryEntryKind::Stage => &mut self.stages,
            LibraryEntryKind::ControllerProfile => &mut self.controller_profiles,
        }
    }

    #[cfg(test)]
    pub(crate) fn all_entries(&self) -> impl Iterator<Item = &LibraryEntry> {
        let effects = self.effects.all_entries();
        effects
            .chain(self.fixture_types.all_entries())
            .chain(self.stages.all_entries())
            .chain(self.controller_profiles.all_entries())
    }
}

/// A file of the user library that is not valid. It is listed, so the user can see it and throw it
/// away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct BrokenLibraryFile {
    pub kind: LibraryEntryKind,
    pub path: String,
    /// The reason, with the path and the place in the file.
    pub message: String,
}

/// The folder for the entries of a kind. It may be gone, for example with a stick that was pulled
/// out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LibraryKindFolder {
    pub kind: LibraryEntryKind,
    pub path: String,
    pub found: bool,
}

/// Both libraries with everything in them that could not be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryListing {
    pub factory: FactoryTrees,
    pub user: LibraryTrees,
    pub broken_files: Vec<BrokenLibraryFile>,
    pub file_errors: Vec<String>,
    pub user_folders: Vec<LibraryKindFolder>,
}

/// Both libraries. Reading looks in the factory library first; changes go to the user library.
#[derive(Clone, Debug)]
pub struct Library {
    factory: FactoryLibrary,
    user: UserLibrary,
}

impl Library {
    pub fn new(factory: FactoryLibrary, user: UserLibrary) -> Self {
        Self { factory, user }
    }

    #[cfg(test)]
    pub(crate) fn with_factory(self, factory: FactoryLibrary) -> Self {
        Self { factory, ..self }
    }

    pub(crate) fn list(&self) -> LibraryListing {
        let user = self.user.list();
        let mut file_errors = self.factory.file_errors().to_vec();
        file_errors.extend(user.folder_errors);
        LibraryListing {
            factory: self.factory.trees().clone(),
            user: user.trees,
            broken_files: user.broken_files,
            file_errors,
            user_folders: self.user.kind_folders(),
        }
    }

    pub(crate) fn read<T: LibraryContent>(&self, id: Uuid) -> Result<Named<T>, LibraryError> {
        if self.factory.holds(T::KIND, id) {
            self.factory.read(id)
        } else {
            self.user.read(id)
        }
    }

    /// A new entry on the top level of the user library. If the name is taken there, it gets a
    /// number. Returns the id.
    pub(crate) fn create<T: LibraryContent>(
        &self,
        name: &str,
        content: &T,
    ) -> Result<Uuid, LibraryError> {
        self.user.create(name, content)
    }

    pub(crate) fn rename(
        &self,
        kind: LibraryEntryKind,
        id: Uuid,
        name: &str,
    ) -> Result<Vec<MovedLibraryEntry>, LibraryError> {
        self.only_of_the_user(kind, id)?;
        self.user.rename(kind, id, name)
    }

    /// Moves the file to the system's bin and returns the name of the entry.
    pub(crate) fn delete(&self, kind: LibraryEntryKind, id: Uuid) -> Result<String, LibraryError> {
        self.only_of_the_user(kind, id)?;
        self.user.delete(kind, id)
    }

    pub(crate) fn create_folder(
        &self,
        kind: LibraryEntryKind,
        name: &str,
    ) -> Result<(), LibraryError> {
        self.user.create_folder(kind, name)
    }

    pub(crate) fn rename_folder(
        &self,
        kind: LibraryEntryKind,
        folder: &str,
        name: &str,
    ) -> Result<Vec<MovedLibraryEntry>, LibraryError> {
        self.user.rename_folder(kind, folder, name)
    }

    /// Moves the content onto the top level and removes the folder.
    pub(crate) fn unpack_folder(
        &self,
        kind: LibraryEntryKind,
        folder: &str,
    ) -> Result<Vec<MovedLibraryEntry>, MoveStopped> {
        self.user.unpack_folder(kind, folder)
    }

    /// Moves the folder with its content to the system's bin.
    pub(crate) fn delete_folder(
        &self,
        kind: LibraryEntryKind,
        folder: &str,
    ) -> Result<(), LibraryError> {
        self.user.delete_folder(kind, folder)
    }

    /// Moves a broken file to the system's bin. It must be in the listing, so a path can never lead
    /// out of the library.
    pub(crate) fn delete_broken_file(
        &self,
        kind: LibraryEntryKind,
        path: &str,
    ) -> Result<(), LibraryError> {
        let listing = self.user.list();
        let is_broken =
            (listing.broken_files.iter()).any(|broken| broken.kind == kind && broken.path == path);
        if !is_broken {
            return Err(LibraryError::NotABrokenFile {
                path: PathBuf::from(path),
                kind,
            });
        }
        user::move_to_trash(Path::new(path))
    }

    /// Without a folder they move onto the top level.
    pub(crate) fn move_entries(
        &self,
        kind: LibraryEntryKind,
        ids: &[Uuid],
        folder: Option<&str>,
    ) -> Result<Vec<MovedLibraryEntry>, MoveStopped> {
        for id in ids {
            self.only_of_the_user(kind, *id)?;
        }
        self.user.move_entries(kind, ids, folder)
    }

    fn only_of_the_user(&self, kind: LibraryEntryKind, id: Uuid) -> Result<(), LibraryError> {
        if self.factory.holds(kind, id) {
            return Err(LibraryError::ShipsWithLumeton { kind, id });
        }
        Ok(())
    }
}

fn named_folder(name: String) -> LibraryFolder {
    LibraryFolder {
        name,
        entries: Vec::new(),
    }
}

/// The namespace for the ids of entries.
const NAMESPACE: Uuid = Uuid::from_u128(0x3d5b_9c1e_7a42_4f86_b0e7_61d2_8f4a_c593);

#[derive(Clone, Copy, Debug)]
enum Source {
    Factory,
    User,
}

/// `folder` is the way from the folder of the kind to that of the file, `None` on the top level.
fn entry_id(source: Source, folder: Option<&str>, file_name: &str) -> Uuid {
    let source = match source {
        Source::Factory => "factory",
        Source::User => "user",
    };
    // The ending of the file says the kind.
    let place = [source, folder.unwrap_or_default(), file_name].join("/");
    Uuid::new_v5(&NAMESPACE, place.as_bytes())
}

/// A file that by its ending holds an entry. The content is not read yet, so it may be broken.
#[derive(Clone, Debug)]
pub(crate) struct EntryFile {
    id: Uuid,
    /// The file name without its ending.
    name: String,
    file_name: String,
    pub path: PathBuf,
}

impl EntryFile {
    /// Returns `None` for another kind of file. A file name that is no Unicode text cannot be shown
    /// and is left out.
    fn at(
        source: Source,
        kind: LibraryEntryKind,
        folder: Option<&str>,
        path: PathBuf,
    ) -> Option<Self> {
        let is_of_kind = path
            .extension()?
            .eq_ignore_ascii_case(kind.file_extension());
        let file_name = path.file_name()?.to_str()?.to_owned();
        let name = path.file_stem()?.to_str()?.to_owned();
        is_of_kind.then(|| Self {
            id: entry_id(source, folder, &file_name),
            name,
            file_name,
            path,
        })
    }

    fn entry(&self, kind: LibraryEntryKind) -> Result<LibraryEntry, LibraryError> {
        let content = match kind {
            LibraryEntryKind::Effect => self.summary::<EffectFile>(),
            LibraryEntryKind::FixtureType => self.summary::<FixtureTypeFile>(),
            LibraryEntryKind::Stage => self.summary::<StageFile>(),
            LibraryEntryKind::ControllerProfile => self.summary::<ControllerProfile>(),
        };
        Ok(LibraryEntry {
            id: self.id,
            name: self.name.clone(),
            content: content?,
        })
    }

    fn summary<T: LibraryContent>(&self) -> Result<LibraryEntryContent, LibraryError> {
        Ok(self.read::<T>()?.content.summary())
    }

    fn read<T: LibraryContent>(&self) -> Result<Named<T>, LibraryError> {
        Ok(read_named_file(LIBRARY_FILE, &self.path)?)
    }
}

/// Sorted by path. A missing folder holds no files.
fn entry_files(
    source: Source,
    kind: LibraryEntryKind,
    folder: Option<&str>,
    path: &Path,
) -> Result<Vec<EntryFile>, LibraryError> {
    let files = dir_entries(path)?.into_iter().filter(is_file);
    Ok(files
        .filter_map(|file| EntryFile::at(source, kind, folder, file.path()))
        .collect())
}

/// The listing of the folder already tells files from folders. Only a link needs another look at the
/// disk, which over the thousands of factory files would take a good part of the start.
fn is_file(entry: &fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(kind) if !kind.is_symlink() => kind.is_file(),
        _ => entry.path().is_file(),
    }
}

/// Sorted by path. A missing folder holds nothing.
fn children(folder: &Path) -> Result<Vec<PathBuf>, LibraryError> {
    let entries = dir_entries(folder)?;
    Ok(entries.iter().map(fs::DirEntry::path).collect())
}

/// Sorted by path. A missing folder holds nothing.
fn dir_entries(folder: &Path) -> Result<Vec<fs::DirEntry>, LibraryError> {
    let list_error = |source| LibraryError::List {
        path: folder.to_path_buf(),
        source,
    };
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(source) if source.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => return Err(list_error(source)),
    };
    let mut entries = entries.collect::<Result<Vec<_>, _>>().map_err(list_error)?;
    entries.sort_by_cached_key(fs::DirEntry::path);
    Ok(entries)
}

/// The words for a library file in a message.
const LIBRARY_FILE: &str = "Library file";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::test_types;
    use crate::model::{CapabilityBody, LevelPlay};
    use crate::persistence::write_document;

    fn effect() -> EffectFile {
        EffectFile::of(Effect::new(Uuid::nil(), String::new(), EffectType::Dim))
    }

    fn par() -> FixtureType {
        test_types::dimmer_type(Uuid::nil(), "PAR")
    }

    fn library(root: &Path) -> Library {
        Library::new(
            FactoryLibrary::default(),
            UserLibrary::new(root.to_path_buf()),
        )
    }

    #[test]
    fn written_entries_list_rename_read_and_delete() {
        let folder = tempfile::tempdir().expect("folder");
        let library = library(folder.path());
        let strobe = library.create("Strobe", &effect()).expect("effect");
        let type_file = FixtureTypeFile::of(par());
        let type_id = library.create("PAR", &type_file).expect("type");
        assert!(folder.path().join("Effects/Strobe.lumfx").is_file());

        let moved = library
            .rename(LibraryEntryKind::Effect, strobe, "Flash")
            .expect("rename");
        assert!(folder.path().join("Effects/Flash.lumfx").is_file());
        assert!(!folder.path().join("Effects/Strobe.lumfx").exists());
        let listing = library.list();
        let entries: Vec<LibraryEntry> = listing.user.all_entries().cloned().collect();
        let flash = entries[0].id;
        assert_eq!(
            moved,
            [MovedLibraryEntry {
                from: strobe,
                to: flash
            }]
        );
        assert_eq!(
            entries,
            [
                LibraryEntry {
                    id: flash,
                    name: "Flash".into(),
                    content: LibraryEntryContent::Effect {
                        effect_type: EffectType::Dim,
                        form: Form::Point,
                        description: String::new(),
                    }
                },
                LibraryEntry {
                    id: type_id,
                    name: "PAR".into(),
                    content: LibraryEntryContent::FixtureType {
                        manufacturer: par().manufacturer,
                        channel_count: 1,
                    }
                },
            ]
        );

        let read = library.read::<FixtureTypeFile>(type_id).expect("read");
        assert_eq!(read.into_fixture_type(Uuid::nil()), par());

        let deleted = library.delete(LibraryEntryKind::Effect, flash);
        assert_eq!(deleted.expect("delete"), "Flash", "the name it had");
        assert!(!folder.path().join("Effects/Flash.lumfx").exists());
        assert!(matches!(
            library.read::<EffectFile>(flash),
            Err(LibraryError::NotFound { .. })
        ));
    }

    #[test]
    fn broken_files_are_reported_by_the_listing_and_a_copied_file_is_an_entry() {
        let root = tempfile::tempdir().expect("folder");
        let library = library(root.path());
        let folder = root.path().join("Effects");
        fs::create_dir_all(&folder).expect("folder");
        let text = write_document(&effect()).expect("effect");
        fs::write(folder.join("a wash.lumfx"), &text).expect("first");
        fs::write(folder.join("b copy.lumfx"), &text).expect("copy");
        fs::write(folder.join("c broken.lumfx"), "{").expect("broken");
        // A file says its name only by its file name.
        let named = text.replacen('{', "{\n  \"name\": \"Wash\",", 1);
        fs::write(folder.join("d named.lumfx"), named).expect("with a name in it");
        fs::write(folder.join("notes.txt"), "not an effect").expect("another file");

        let listing = library.list();
        let entries: Vec<&LibraryEntry> = listing.user.all_entries().collect();
        let names: Vec<&str> = entries.iter().map(|entry| entry.name.as_str()).collect();
        assert_eq!(names, ["a wash", "b copy"]);
        assert_ne!(entries[0].id, entries[1].id);
        assert_eq!(listing.file_errors, Vec::<String>::new());
        let broken = listing.broken_files;
        let files: Vec<(LibraryEntryKind, String)> = broken
            .iter()
            .map(|file| (file.kind, file.path.clone()))
            .collect();
        let path_of = |name: &str| folder.join(name).display().to_string();
        assert_eq!(
            files,
            [
                (LibraryEntryKind::Effect, path_of("c broken.lumfx")),
                (LibraryEntryKind::Effect, path_of("d named.lumfx")),
            ]
        );
        assert!(
            broken[0].message.contains("is not valid: no JSON"),
            "{broken:?}"
        );
        assert!(
            broken[1].message.contains("name: unknown field `name`"),
            "{broken:?}"
        );

        // Only a file that is listed as broken can go, and only by its kind.
        for (kind, name) in [
            (LibraryEntryKind::Effect, "a wash.lumfx"),
            (LibraryEntryKind::Effect, "notes.txt"),
            (LibraryEntryKind::FixtureType, "c broken.lumfx"),
        ] {
            assert!(
                matches!(
                    library.delete_broken_file(kind, &path_of(name)),
                    Err(LibraryError::NotABrokenFile { .. })
                ),
                "{name}"
            );
        }
        library
            .delete_broken_file(LibraryEntryKind::Effect, &path_of("c broken.lumfx"))
            .expect("broken file to the bin");
        assert!(!folder.join("c broken.lumfx").exists());
        assert_eq!(library.list().broken_files.len(), 1);
    }

    #[test]
    fn a_fixture_type_that_is_not_valid_is_reported_and_never_imported() {
        let root = tempfile::tempdir().expect("folder");
        let library = library(root.path());
        let mut broken = par();
        if let CapabilityBody::Dim(LevelPlay { range, .. }) = &mut broken.capabilities[0].body {
            range.dmx_to = 256;
        }
        let id = library
            .create("PAR", &FixtureTypeFile::of(broken))
            .expect("broken");

        let listing = library.list();
        assert_eq!(listing.user.all_entries().count(), 0);
        assert!(
            listing.broken_files[0].message.contains("beyond the 255"),
            "{listing:?}"
        );
        assert!(matches!(
            library.read::<FixtureTypeFile>(id),
            Err(LibraryError::File(_))
        ));
    }
}
