use super::{
    BrokenLibraryFile, EntryFile, LibraryContent, LibraryEntryKind, LibraryError,
    LibraryKindFolder, LibraryTrees, MoveStopped, MovedLibraryEntry, Named, Source, children,
    entry_files, entry_id, named_folder,
};
use crate::flatpak;
use crate::persistence::write_document_file;
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::{fs, io};
use uuid::Uuid;

/// The user's library: a visible folder with one folder per kind, each with entries on the top
/// level or in one level of subfolders (`Effects/Band X/Intro Swell.lumfx`). The user may sort it
/// in a file manager, so it is read anew for every command.
#[derive(Clone, Debug)]
pub struct UserLibrary {
    root: PathBuf,
}

/// Everything of one kind, including empty folders.
#[derive(Default)]
struct Found {
    folders: Vec<String>,
    /// With the name of the folder, `None` on the top level. The top level comes first.
    files: Vec<(Option<String>, EntryFile)>,
    folder_errors: Vec<LibraryError>,
}

pub(crate) struct UserListing {
    pub trees: LibraryTrees,
    pub broken_files: Vec<BrokenLibraryFile>,
    /// One message for each folder that could not be made or listed.
    pub folder_errors: Vec<String>,
}

impl UserLibrary {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    /// Lists everything and creates missing folders, so the user finds the library from the first
    /// start on.
    pub(crate) fn list(&self) -> UserListing {
        let mut listing = UserListing {
            trees: LibraryTrees::default(),
            broken_files: Vec::new(),
            folder_errors: Vec::new(),
        };
        let mut folder_errors = Vec::new();
        for kind in LibraryEntryKind::ALL {
            let kind_folder = self.kind_folder(kind);
            if let Err(source) = fs::create_dir_all(&kind_folder) {
                let path = kind_folder;
                folder_errors.push(LibraryError::CreateFolder { path, source });
            }
            let found = self.find_all(kind);
            folder_errors.extend(found.folder_errors);
            let tree = listing.trees.of_mut(kind);
            tree.folders = found.folders.into_iter().map(named_folder).collect();
            for (folder, file) in found.files {
                let entry = match file.entry(kind) {
                    Ok(entry) => entry,
                    Err(error) => {
                        listing.broken_files.push(BrokenLibraryFile {
                            kind,
                            path: file.path.display().to_string(),
                            message: error.to_string(),
                        });
                        continue;
                    }
                };
                let folder =
                    folder.and_then(|name| tree.folders.iter_mut().find(|f| f.name == name));
                match folder {
                    Some(folder) => folder.entries.push(entry),
                    None => tree.entries.push(entry),
                }
            }
            tree.sort();
        }
        listing.folder_errors = if folder_errors.iter().any(is_denied_by_macos) {
            vec![format!(
                "macOS does not let Lumeton use {}. Allow it in System Settings, Privacy & Security, Files & Folders.",
                self.root.display()
            )]
        } else {
            folder_errors.iter().map(ToString::to_string).collect()
        };
        listing
    }

    pub(crate) fn kind_folders(&self) -> Vec<LibraryKindFolder> {
        LibraryEntryKind::ALL
            .into_iter()
            .map(|kind| {
                let path = self.kind_folder(kind);
                LibraryKindFolder {
                    kind,
                    found: path.is_dir(),
                    path: path.display().to_string(),
                }
            })
            .collect()
    }

    pub(crate) fn read<T: LibraryContent>(&self, id: Uuid) -> Result<Named<T>, LibraryError> {
        self.locate(T::KIND, id)?.1.read()
    }

    /// A new file on the top level. Returns the id of the entry.
    pub(crate) fn create<T: LibraryContent>(
        &self,
        name: &str,
        content: &T,
    ) -> Result<Uuid, LibraryError> {
        let folder = self.kind_folder(T::KIND);
        fs::create_dir_all(&folder).map_err(|source| LibraryError::CreateFolder {
            path: folder.clone(),
            source,
        })?;
        let file_name = free_name(&folder, &file_name(name, T::KIND), None);
        write_document_file(super::LIBRARY_FILE, &folder.join(&file_name), content)?;
        Ok(entry_id(Source::User, None, &file_name))
    }

    /// The file stays in its folder.
    pub(crate) fn rename(
        &self,
        kind: LibraryEntryKind,
        id: Uuid,
        name: &str,
    ) -> Result<Vec<MovedLibraryEntry>, LibraryError> {
        let (folder, file) = self.locate(kind, id)?;
        let place = self.place(kind, folder.as_deref());
        let file_name = free_name(&place, &file_name(name, kind), Some(&file.path));
        if file_name == file.file_name {
            return Ok(Vec::new());
        }
        move_path(&file.path, &place.join(&file_name))?;
        Ok(vec![MovedLibraryEntry {
            from: file.id,
            to: entry_id(Source::User, folder.as_deref(), &file_name),
        }])
    }

    /// Moves the file to the system's bin and returns the name of the entry.
    pub(crate) fn delete(&self, kind: LibraryEntryKind, id: Uuid) -> Result<String, LibraryError> {
        let (_, file) = self.locate(kind, id)?;
        move_to_trash(&file.path)?;
        Ok(file.name)
    }

    /// Folders are real ones, so two cannot share a name.
    pub(crate) fn create_folder(
        &self,
        kind: LibraryEntryKind,
        name: &str,
    ) -> Result<(), LibraryError> {
        check_folder_name(name)?;
        let path = self.kind_folder(kind).join(name);
        let create_error = |path: &Path, source| LibraryError::CreateFolder {
            path: path.to_path_buf(),
            source,
        };
        if path.exists() {
            return Err(LibraryError::FolderExists { name: name.into() });
        }
        let kind_folder = self.kind_folder(kind);
        fs::create_dir_all(&kind_folder).map_err(|source| create_error(&kind_folder, source))?;
        fs::create_dir(&path).map_err(|source| match source.kind() {
            io::ErrorKind::AlreadyExists => LibraryError::FolderExists { name: name.into() },
            _ => create_error(&path, source),
        })
    }

    pub(crate) fn rename_folder(
        &self,
        kind: LibraryEntryKind,
        folder: &str,
        name: &str,
    ) -> Result<Vec<MovedLibraryEntry>, LibraryError> {
        let from = self.folder_path(kind, folder)?;
        check_folder_name(name)?;
        if name == folder {
            return Ok(Vec::new());
        }
        let to = self.kind_folder(kind).join(name);
        if is_taken(&to, Some(&from)) {
            return Err(LibraryError::FolderExists { name: name.into() });
        }
        let entries = entry_files(Source::User, kind, Some(folder), &from)?;
        move_path(&from, &to)?;
        let moved = entries.into_iter().map(|file| MovedLibraryEntry {
            from: file.id,
            to: entry_id(Source::User, Some(name), &file.file_name),
        });
        Ok(moved.collect())
    }

    /// Moves the content onto the top level and removes the folder. A name that is taken there gets
    /// a number.
    pub(crate) fn unpack_folder(
        &self,
        kind: LibraryEntryKind,
        folder: &str,
    ) -> Result<Vec<MovedLibraryEntry>, MoveStopped> {
        let path = self.folder_path(kind, folder)?;
        let top_level = self.kind_folder(kind);
        let mut moved = Vec::new();
        for child in children(&path)? {
            let Some(name) = child.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let free = free_name(&top_level, name, None);
            if let Err(error) = move_path(&child, &top_level.join(&free)) {
                let error = error.into();
                return Err(MoveStopped { moved, error });
            }
            // Of another kind of file this is an id that nobody has.
            moved.push(MovedLibraryEntry {
                from: entry_id(Source::User, Some(folder), name),
                to: entry_id(Source::User, None, &free),
            });
        }
        match fs::remove_dir(&path) {
            Ok(()) => Ok(moved),
            Err(source) => Err(MoveStopped {
                moved,
                error: LibraryError::DeleteFolder { path, source }.into(),
            }),
        }
    }

    /// Moves the folder with its content to the system's bin.
    pub(crate) fn delete_folder(
        &self,
        kind: LibraryEntryKind,
        folder: &str,
    ) -> Result<(), LibraryError> {
        let path = self.folder_path(kind, folder)?;
        move_to_trash(&path)
    }

    /// `None` is the top level. Nothing moves when one of the entries or the folder is missing. A
    /// name that is taken there gets a number.
    pub(crate) fn move_entries(
        &self,
        kind: LibraryEntryKind,
        ids: &[Uuid],
        folder: Option<&str>,
    ) -> Result<Vec<MovedLibraryEntry>, MoveStopped> {
        let target = match folder {
            Some(folder) => self.folder_path(kind, folder)?,
            None => self.kind_folder(kind),
        };
        let files: Vec<_> = ids
            .iter()
            .map(|id| self.locate(kind, *id))
            .collect::<Result<_, _>>()?;
        let mut moved = Vec::new();
        for (from, file) in files {
            if from.as_deref() == folder {
                continue;
            }
            let file_name = free_name(&target, &file.file_name, None);
            if let Err(error) = move_path(&file.path, &target.join(&file_name)) {
                let error = error.into();
                return Err(MoveStopped { moved, error });
            }
            moved.push(MovedLibraryEntry {
                from: file.id,
                to: entry_id(Source::User, folder, &file_name),
            });
        }
        Ok(moved)
    }

    fn kind_folder(&self, kind: LibraryEntryKind) -> PathBuf {
        self.root.join(match kind {
            LibraryEntryKind::Effect => "Effects",
            LibraryEntryKind::FixtureType => "Fixture Types",
            LibraryEntryKind::Stage => "Stages",
            LibraryEntryKind::ControllerProfile => "Controller Profiles",
        })
    }

    /// The user may have made the folder in a file manager, so any name goes that cannot lead out
    /// of the library.
    fn folder_path(&self, kind: LibraryEntryKind, folder: &str) -> Result<PathBuf, LibraryError> {
        check_names_one_folder(folder)?;
        let path = self.kind_folder(kind).join(folder);
        if !path.is_dir() {
            return Err(LibraryError::FolderNotFound {
                name: folder.into(),
            });
        }
        Ok(path)
    }

    /// The top level without a folder.
    fn place(&self, kind: LibraryEntryKind, folder: Option<&str>) -> PathBuf {
        let top_level = self.kind_folder(kind);
        folder.map_or_else(|| top_level.clone(), |folder| top_level.join(folder))
    }

    /// The file of the entry and the name of its folder.
    fn locate(
        &self,
        kind: LibraryEntryKind,
        id: Uuid,
    ) -> Result<(Option<String>, EntryFile), LibraryError> {
        let mut files = self.find_all(kind).files.into_iter();
        files
            .find(|(_, file)| file.id == id)
            .ok_or(LibraryError::NotFound { kind, id })
    }

    fn find_all(&self, kind: LibraryEntryKind) -> Found {
        let mut found = Found::default();
        match children(&self.kind_folder(kind)) {
            Ok(paths) => {
                let folders = paths.iter().filter(|path| path.is_dir());
                let names = folders.filter_map(|path| path.file_name()?.to_str());
                let shown = names.filter(|name| !name.starts_with('.'));
                found.folders = shown.map(str::to_owned).collect();
            }
            Err(error) => found.folder_errors.push(error),
        }
        let folders = found.folders.iter().cloned().map(Some);
        for folder in std::iter::once(None).chain(folders) {
            let place = self.place(kind, folder.as_deref());
            match entry_files(Source::User, kind, folder.as_deref(), &place) {
                Ok(files) => {
                    let files = files.into_iter().map(|file| (folder.clone(), file));
                    found.files.extend(files);
                }
                Err(error) => found.folder_errors.push(error),
            }
        }
        found
    }
}

/// macOS asks the user whether a program may use the Documents folder. After a No every access fails
/// with `EPERM`, while a folder that belongs to somebody else gives `EACCES`.
fn is_denied_by_macos(error: &LibraryError) -> bool {
    const EPERM: i32 = 1;
    let (LibraryError::CreateFolder { source, .. } | LibraryError::List { source, .. }) = error
    else {
        return false;
    };
    cfg!(target_os = "macos") && source.raw_os_error() == Some(EPERM)
}

pub(super) fn move_to_trash(path: &Path) -> Result<(), LibraryError> {
    let moved = if flatpak::is_inside() {
        ask_system_to_trash(path)
    } else {
        system_trash().delete(path)
    };
    moved.map_err(|source| LibraryError::Trash {
        path: path.to_path_buf(),
        source,
    })
}

#[cfg(not(target_os = "macos"))]
fn system_trash() -> trash::TrashContext {
    trash::TrashContext::new()
}

/// By default `trash` asks the Finder to delete, and macOS then asks the user whether Lumeton may
/// control the Finder.
#[cfg(target_os = "macos")]
fn system_trash() -> trash::TrashContext {
    use trash::macos::{DeleteMethod, TrashContextExtMacos};
    let mut trash = trash::TrashContext::new();
    trash.set_delete_method(DeleteMethod::NsFileManager);
    trash
}

/// Inside a Flatpak the library looks like a disk of its own, and `trash` would use a hidden folder
/// there. `gio` hands the file to the system's own trash.
fn ask_system_to_trash(path: &Path) -> Result<(), trash::Error> {
    let failed = |description| trash::Error::Unknown { description };
    let output = Command::new("gio")
        .arg("trash")
        .arg(path)
        .output()
        .map_err(|error| failed(error.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    Err(failed(
        String::from_utf8_lossy(&output.stderr).trim().to_string(),
    ))
}

fn move_path(from: &Path, to: &Path) -> Result<(), LibraryError> {
    fs::rename(from, to).map_err(|source| LibraryError::Move {
        from: from.to_path_buf(),
        to: to.to_path_buf(),
        source,
    })
}

/// Not allowed in names on Windows. Checked on every system, so a library can move between
/// computers.
const FORBIDDEN_IN_NAMES: [char; 9] = ['/', '\\', '<', '>', ':', '"', '|', '?', '*'];

fn is_forbidden(character: char) -> bool {
    FORBIDDEN_IN_NAMES.contains(&character) || character.is_control()
}

/// Whether something other than `own` has this path, even a link that leads nowhere. Where the disk
/// takes `strobe` and `Strobe` for the same name, the path also finds `own` under its old spelling.
/// The names in the folder tell that apart from another entry. The files cannot, because a link is
/// the same file as the one it leads to.
fn is_taken(path: &Path, own: Option<&Path>) -> bool {
    if fs::symlink_metadata(path).is_err() {
        return false;
    }
    let is_own = |own: &Path| {
        let small = |path: &Path| path.to_string_lossy().to_lowercase();
        let folder = path.parent().unwrap_or(path);
        own == path
            || small(own) == small(path)
                && children(folder).is_ok_and(|names| !names.iter().any(|name| name == path))
    };
    !own.is_some_and(is_own)
}

/// Windows keeps these names for devices, whatever follows the first dot.
fn is_device_name(name: &str) -> bool {
    let stem = before_first_dot(name).trim_end().to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|rest| matches!(rest.as_bytes(), [b'1'..=b'9']))
    };
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
}

fn before_first_dot(name: &str) -> &str {
    name.split_once('.').map_or(name, |(before, _)| before)
}

/// The name must not lead to any other place than one folder.
fn check_names_one_folder(name: &str) -> Result<(), LibraryError> {
    let mut components = Path::new(name).components();
    let one_name = matches!(
        (components.next(), components.next()),
        (Some(Component::Normal(only)), None) if only.to_str() == Some(name)
    );
    if one_name {
        return Ok(());
    }
    Err(LibraryError::FolderName {
        name: name.into(),
        reason: "it is not the name of one folder",
    })
}

/// A new folder needs a name that works on Linux and Windows. Others are refused, never changed.
fn check_folder_name(name: &str) -> Result<(), LibraryError> {
    let reason = if name.trim().is_empty() {
        "it is empty"
    } else if name.chars().any(is_forbidden) {
        "it holds one of / \\ < > : \" | ? * or a control character"
    } else if name.starts_with('.') {
        "it starts with a dot"
    } else if name.starts_with(' ') || name.ends_with(' ') || name.ends_with('.') {
        "it starts with a space or ends with a space or a dot"
    } else if is_device_name(name) {
        "Windows keeps this name for a device"
    } else {
        return Ok(());
    };
    Err(LibraryError::FolderName {
        name: name.into(),
        reason,
    })
}

/// In characters.
const LONGEST_FILE_STEM: usize = 100;

/// In bytes of UTF-8. A disk takes 255, and this leaves room for the ending and a number.
const LONGEST_FILE_STEM_BYTES: usize = 200;

/// The name of the entry as far as a disk takes it, with the ending of its kind.
fn file_name(entry_name: &str, kind: LibraryEntryKind) -> String {
    let stem = file_stem(entry_name).unwrap_or_else(|| kind.to_string());
    format!("{stem}.{}", kind.file_extension())
}

/// The name as far as a disk takes it. `None` when nothing is left of it.
pub(crate) fn file_stem(entry_name: &str) -> Option<String> {
    let mut stem: String = entry_name
        .chars()
        .map(|character| {
            if is_forbidden(character) {
                '_'
            } else {
                character
            }
        })
        .take(LONGEST_FILE_STEM)
        .collect();
    while stem.len() > LONGEST_FILE_STEM_BYTES {
        stem.pop();
    }
    match stem.trim_matches([' ', '.']) {
        "" => None,
        // The device name ends at the first dot, so it has to change there.
        device if is_device_name(device) => {
            let name = before_first_dot(device);
            Some(format!("{name}_{}", &device[name.len()..]))
        }
        other => Some(other.to_owned()),
    }
}

/// `name`, or `name (2)`, `name (3)` and so on if it is taken in the folder. The name of the file
/// `own` is free for it: where `strobe` and `Strobe` are the same name, that lets it change its
/// spelling.
fn free_name(folder: &Path, name: &str, own: Option<&Path>) -> String {
    let is_free = |name: &str| !is_taken(&folder.join(name), own);
    if is_free(name) {
        return name.to_owned();
    }
    let as_path = Path::new(name);
    let stem = as_path.file_stem().and_then(|stem| stem.to_str());
    let extension = as_path.extension().and_then(|extension| extension.to_str());
    let mut number = 2_u32;
    loop {
        let numbered = match (stem, extension) {
            (Some(stem), Some(extension)) => format!("{stem} ({number}).{extension}"),
            _ => format!("{name} ({number})"),
        };
        if is_free(&numbered) {
            return numbered;
        }
        number = number.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Effect, EffectFile, EffectType};

    const EFFECT: LibraryEntryKind = LibraryEntryKind::Effect;

    fn library() -> (tempfile::TempDir, UserLibrary) {
        let folder = tempfile::tempdir().expect("folder");
        let library = UserLibrary::new(folder.path().join("Library"));
        (folder, library)
    }

    #[test]
    fn the_first_listing_makes_a_folder_for_each_kind() {
        let (folder, library) = library();
        let listing = library.list();
        assert!(
            listing.folder_errors.is_empty(),
            "{:?}",
            listing.folder_errors
        );
        for kind in ["Effects", "Fixture Types", "Stages", "Controller Profiles"] {
            assert!(folder.path().join("Library").join(kind).is_dir(), "{kind}");
        }
        assert!(library.kind_folders().iter().all(|folder| folder.found));
    }

    fn effect(library: &UserLibrary, name: &str) -> Uuid {
        let effect = Effect::new(Uuid::nil(), String::new(), EffectType::Dim);
        library
            .create(name, &EffectFile::of(effect))
            .expect("effect")
    }

    /// The name of the entry, `None` when there is none with this id.
    fn name_of(library: &UserLibrary, id: Uuid) -> Option<String> {
        Some(library.read::<EffectFile>(id).ok()?.name)
    }

    /// The effects of a listing: `Folder/Name`, `Name` on the top level, `Folder/` for the folder
    /// itself.
    fn listed(library: &UserLibrary) -> Vec<String> {
        let UserListing {
            trees,
            broken_files,
            folder_errors,
        } = library.list();
        assert_eq!(folder_errors, Vec::<String>::new());
        assert_eq!(broken_files, Vec::new());
        let mut rows = Vec::new();
        for folder in &trees.effects.folders {
            rows.push(format!("{}/", folder.name));
            rows.extend(
                folder
                    .entries
                    .iter()
                    .map(|e| format!("{}/{}", folder.name, e.name)),
            );
        }
        rows.extend(trees.effects.entries.iter().map(|entry| entry.name.clone()));
        rows
    }

    #[test]
    fn folders_come_first_and_both_folders_and_entries_stand_by_the_alphabet() {
        let (_folder, library) = library();
        let zebra = effect(&library, "zebra");
        effect(&library, "Apple");
        effect(&library, "mango");
        library.create_folder(EFFECT, "club").expect("folder");
        library.create_folder(EFFECT, "Band X").expect("folder");
        library
            .move_entries(EFFECT, &[zebra], Some("club"))
            .expect("move");
        assert_eq!(
            listed(&library),
            ["Band X/", "club/", "club/zebra", "Apple", "mango"]
        );
    }

    #[test]
    fn entries_move_into_a_folder_and_back_onto_the_top_level_with_their_files() {
        let (folder, library) = library();
        let swell = effect(&library, "Intro Swell");
        let blink = effect(&library, "Outro Blink");
        library.create_folder(EFFECT, "Band X").expect("folder");
        let moved = library
            .move_entries(EFFECT, &[swell, blink], Some("Band X"))
            .expect("move in");
        let effects = folder.path().join("Library/Effects");
        assert!(effects.join("Band X/Intro Swell.lumfx").is_file());
        assert!(!effects.join("Intro Swell.lumfx").exists());
        assert_eq!(
            listed(&library),
            ["Band X/", "Band X/Intro Swell", "Band X/Outro Blink"]
        );
        assert_eq!(name_of(&library, swell), None);
        assert_eq!(moved[0].from, swell);
        let swell = moved[0].to;
        assert_eq!(name_of(&library, swell).as_deref(), Some("Intro Swell"));

        library
            .move_entries(EFFECT, &[swell], None)
            .expect("move out");
        assert_eq!(
            listed(&library),
            ["Band X/", "Band X/Outro Blink", "Intro Swell"]
        );
    }

    #[test]
    fn nothing_moves_when_an_entry_or_the_folder_is_not_there() {
        let (_folder, library) = library();
        let swell = effect(&library, "Intro Swell");
        library.create_folder(EFFECT, "Band X").expect("folder");
        let missing = Uuid::from_u128(99);
        let refused = |ids: &[Uuid], folder| {
            let stopped = library.move_entries(EFFECT, ids, Some(folder));
            *stopped.expect_err("refused").error
        };
        assert!(matches!(
            refused(&[swell, missing], "Band X"),
            LibraryError::NotFound { id, .. } if id == missing
        ));
        assert!(matches!(
            refused(&[swell], "Club"),
            LibraryError::FolderNotFound { .. }
        ));
        assert_eq!(listed(&library), ["Band X/", "Intro Swell"]);
    }

    #[test]
    fn a_folder_is_renamed_with_everything_in_it() {
        let (_folder, library) = library();
        let swell = effect(&library, "Intro Swell");
        library.create_folder(EFFECT, "Band X").expect("folder");
        library.create_folder(EFFECT, "Club").expect("folder");
        library
            .move_entries(EFFECT, &[swell], Some("Band X"))
            .expect("move");
        let moved = library
            .rename_folder(EFFECT, "Band X", "Band Y")
            .expect("rename");
        assert_eq!(listed(&library), ["Band Y/", "Band Y/Intro Swell", "Club/"]);
        assert_eq!(
            name_of(&library, moved[0].to).as_deref(),
            Some("Intro Swell")
        );
        assert_eq!(
            library
                .rename_folder(EFFECT, "Band Y", "Club")
                .expect_err("taken")
                .to_string(),
            "The library has a folder \"Club\" already."
        );
        assert_eq!(
            library
                .rename_folder(EFFECT, "Band X", "Tour")
                .expect_err("gone")
                .to_string(),
            "The library has no folder \"Band X\"."
        );
    }

    #[test]
    fn a_second_folder_of_a_name_is_rejected_and_the_first_stays() {
        let (_folder, library) = library();
        library.create_folder(EFFECT, "Folder").expect("folder");
        assert_eq!(
            library
                .create_folder(EFFECT, "Folder")
                .expect_err("taken")
                .to_string(),
            "The library has a folder \"Folder\" already."
        );
        library
            .create_folder(LibraryEntryKind::FixtureType, "Folder")
            .expect("folder of another kind");
        assert_eq!(listed(&library), ["Folder/"]);
    }

    #[test]
    fn a_folder_name_no_disk_takes_is_rejected_with_the_reason() {
        let (folder, library) = library();
        let rejection = |name: &str| {
            library
                .create_folder(EFFECT, name)
                .expect_err("rejected")
                .to_string()
        };
        assert_eq!(
            rejection(" "),
            "A folder cannot be named \" \": it is empty."
        );
        assert_eq!(
            rejection("../outside"),
            "A folder cannot be named \"../outside\": it holds one of / \\ < > : \" | ? * or a control character."
        );
        assert_eq!(
            rejection(".."),
            "A folder cannot be named \"..\": it starts with a dot."
        );
        assert_eq!(
            rejection("Tour."),
            "A folder cannot be named \"Tour.\": it starts with a space or ends with a space or a dot."
        );
        assert_eq!(
            rejection("nul"),
            "A folder cannot be named \"nul\": Windows keeps this name for a device."
        );
        assert!(folder.path().exists());
    }

    #[test]
    fn a_folder_the_user_made_in_a_file_manager_is_used_whatever_it_is_called() {
        let (folder, library) = library();
        let swell = effect(&library, "Intro Swell");
        let effects = folder.path().join("Library/Effects");
        // Lumeton would refuse this name for a new folder, because it starts with a space.
        fs::create_dir(effects.join(" Old Tour")).expect("folder");
        library
            .move_entries(EFFECT, &[swell], Some(" Old Tour"))
            .expect("move in");
        assert_eq!(listed(&library), [" Old Tour/", " Old Tour/Intro Swell"]);
        assert_eq!(
            library
                .rename_folder(EFFECT, " Old Tour", "nul")
                .expect_err("new name")
                .to_string(),
            "A folder cannot be named \"nul\": Windows keeps this name for a device."
        );
        library
            .rename_folder(EFFECT, " Old Tour", "Tour")
            .expect("rename");
        library.unpack_folder(EFFECT, "Tour").expect("unpack");
        assert_eq!(listed(&library), ["Intro Swell"]);
        fs::create_dir(effects.join(" Old")).expect("folder");
        library.delete_folder(EFFECT, " Old").expect("delete");
        assert_eq!(listed(&library), ["Intro Swell"]);
    }

    #[test]
    fn a_folder_name_that_leads_elsewhere_is_rejected_by_every_command() {
        let (folder, library) = library();
        effect(&library, "Intro Swell");
        fs::create_dir(folder.path().join("Library/Effects/Band X")).expect("folder");
        for name in ["..", ".", "", "Band X/", "Band X/..", "../Effects", "/"] {
            let rejected = |result: Result<(), LibraryError>| {
                assert!(
                    matches!(result, Err(LibraryError::FolderName { .. })),
                    "{name:?}: {result:?}"
                );
            };
            let nothing_moved = |stopped: MoveStopped| *stopped.error;
            rejected(library.delete_folder(EFFECT, name));
            let unpacked = library.unpack_folder(EFFECT, name);
            rejected(unpacked.map(drop).map_err(nothing_moved));
            rejected(library.rename_folder(EFFECT, name, "Tour").map(drop));
            let moved = library.move_entries(EFFECT, &[], Some(name));
            rejected(moved.map(drop).map_err(nothing_moved));
        }
        assert_eq!(
            library
                .delete_folder(EFFECT, "..")
                .expect_err("rejected")
                .to_string(),
            "A folder cannot be named \"..\": it is not the name of one folder."
        );
        assert_eq!(listed(&library), ["Band X/", "Intro Swell"]);
    }

    #[test]
    fn unpacking_a_folder_puts_its_entries_on_the_top_level_and_a_taken_name_gets_a_number() {
        let (folder, library) = library();
        let in_folder = effect(&library, "Strobe");
        library.create_folder(EFFECT, "Club").expect("folder");
        let moved = library
            .move_entries(EFFECT, &[in_folder], Some("Club"))
            .expect("move");
        let in_folder = moved[0].to;
        let on_top = effect(&library, "Strobe");

        let moved = library.unpack_folder(EFFECT, "Club").expect("unpack");
        assert_eq!(listed(&library), ["Strobe", "Strobe (2)"]);
        assert!(!folder.path().join("Library/Effects/Club").exists());
        assert_eq!(moved[0].from, in_folder);
        assert_eq!(
            name_of(&library, moved[0].to).as_deref(),
            Some("Strobe (2)")
        );
        assert_eq!(name_of(&library, on_top).as_deref(), Some("Strobe"));
    }

    #[test]
    fn deleting_a_folder_takes_its_entries_along() {
        let (_folder, library) = library();
        let swell = effect(&library, "Intro Swell");
        effect(&library, "My Strobe");
        library.create_folder(EFFECT, "Band X").expect("folder");
        library
            .move_entries(EFFECT, &[swell], Some("Band X"))
            .expect("move");
        library.delete_folder(EFFECT, "Band X").expect("delete");
        assert_eq!(listed(&library), ["My Strobe"]);
    }

    #[test]
    fn a_renamed_entry_keeps_its_folder_and_is_called_what_its_file_can_be_called() {
        let (_folder, library) = library();
        let swell = effect(&library, "Intro Swell");
        library.create_folder(EFFECT, "Band X").expect("folder");
        let moved = library
            .move_entries(EFFECT, &[swell], Some("Band X"))
            .expect("move");
        library
            .rename(EFFECT, moved[0].to, "Intro: Rise?")
            .expect("rename");
        assert_eq!(listed(&library), ["Band X/", "Band X/Intro_ Rise_"]);
    }

    #[test]
    fn a_taken_name_gets_a_number_but_never_because_of_the_entry_itself() {
        let (_folder, library) = library();
        effect(&library, "Strobe");
        let second = effect(&library, "Strobe");
        assert_eq!(listed(&library), ["Strobe", "Strobe (2)"]);
        let moved = library.rename(EFFECT, second, "Strobe").expect("rename");
        assert_eq!(moved, []);
        assert_eq!(listed(&library), ["Strobe", "Strobe (2)"]);
    }

    /// Where the disk tells `strobe` and `Strobe` apart, the other file stays. Where it does not,
    /// there cannot be another file.
    #[test]
    fn renaming_an_entry_to_another_spelling_keeps_the_file_of_another_entry() {
        let (_folder, library) = library();
        let lower = effect(&library, "strobe");
        library.rename(EFFECT, lower, "Strobe").expect("respell");
        assert_eq!(listed(&library), ["Strobe"]);

        let other = effect(&library, "strobe");
        if name_of(&library, other).as_deref() == Some("strobe") {
            library
                .rename(EFFECT, other, "Strobe")
                .expect("respell onto a taken name");
            assert_eq!(listed(&library), ["Strobe", "Strobe (2)"]);
        }
    }

    #[cfg(unix)]
    #[test]
    fn renaming_an_entry_overwrites_neither_a_link_nor_the_file_it_leads_to() {
        // (name of a link, the file it leads to, the entry to rename, its new name)
        for (link, leads_to, renamed, name) in [
            ("Link", "Strobe", "Link", "Strobe"),
            ("strobe", "Strobe", "strobe", "Strobe"),
            ("Link", "Gone", "Strobe", "Link"),
        ] {
            let (folder, library) = library();
            effect(&library, "Strobe");
            let effects = folder.path().join("Library/Effects");
            let file = |name: &str| effects.join(file_name(name, EFFECT));
            // A disk that takes `strobe` and `Strobe` for one name has no room for that link.
            if file(link).exists() {
                continue;
            }
            std::os::unix::fs::symlink(file(leads_to), file(link)).expect("link");
            let id = entry_id(Source::User, None, &file_name(renamed, EFFECT));
            library.rename(EFFECT, id, name).expect("rename");
            let is_link: Vec<bool> = children(&effects)
                .expect("files")
                .iter()
                .map(|path| fs::symlink_metadata(path).expect("file").is_symlink())
                .collect();
            let case = format!("{link} leads to {leads_to}, {renamed} becomes {name}");
            assert_eq!(is_link.len(), 2, "{case}");
            assert!(
                is_link.contains(&true) && is_link.contains(&false),
                "{case}"
            );
        }
    }

    #[test]
    fn renaming_a_folder_to_another_spelling_never_takes_the_place_of_another_folder() {
        let (folder, library) = library();
        let effects = folder.path().join("Library/Effects");
        library.create_folder(EFFECT, "band").expect("folder");
        library
            .rename_folder(EFFECT, "band", "Band")
            .expect("respell");
        assert_eq!(listed(&library), ["Band/"]);

        // Only where the disk tells the two spellings apart.
        if fs::create_dir(effects.join("band")).is_ok() {
            assert_eq!(
                library
                    .rename_folder(EFFECT, "band", "Band")
                    .expect_err("taken")
                    .to_string(),
                "The library has a folder \"Band\" already."
            );
            assert_eq!(listed(&library), ["Band/", "band/"]);
        }
    }

    #[test]
    fn an_entry_renamed_and_moved_in_a_file_manager_has_the_name_and_the_id_of_its_new_place() {
        let (folder, library) = library();
        let swell = effect(&library, "Intro Swell");
        let effects = folder.path().join("Library/Effects");
        fs::create_dir(effects.join("From Tom")).expect("folder");
        let renamed = effects.join("From Tom/Big Swell.lumfx");
        fs::rename(effects.join("Intro Swell.lumfx"), &renamed).expect("move");
        assert_eq!(listed(&library), ["From Tom/", "From Tom/Big Swell"]);
        assert_eq!(name_of(&library, swell), None);
        // Another entry at the old place is found where the first one was.
        assert_eq!(effect(&library, "Intro Swell"), swell);
    }

    #[test]
    fn a_file_name_is_the_entry_name_as_far_as_a_disk_takes_it() {
        assert_eq!(file_name("My Strobe", EFFECT), "My Strobe.lumfx");
        assert_eq!(file_name("a/b: c?", EFFECT), "a_b_ c_.lumfx");
        assert_eq!(file_name(" ... ", EFFECT), "Effect.lumfx");
        assert_eq!(
            file_name("con", LibraryEntryKind::FixtureType),
            "con_.lumtype"
        );
        assert_eq!(file_name("con.backup", EFFECT), "con_.backup.lumfx");
        assert_eq!(file_name("LPT1.a.b", EFFECT), "LPT1_.a.b.lumfx");
        assert_eq!(file_name("console.backup", EFFECT), "console.backup.lumfx");
        assert_eq!(
            file_name(&"x".repeat(300), LibraryEntryKind::FixtureType).len(),
            LONGEST_FILE_STEM + ".lumtype".len()
        );
        // Letters of three bytes each reach the limit in bytes first.
        assert!(file_name(&"\u{65e5}".repeat(300), EFFECT).len() <= 255);
    }
}
