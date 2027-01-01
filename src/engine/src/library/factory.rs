use super::factory_types::FactoryTypes;
use super::{
    EntryFile, FactoryTrees, LibraryContent, LibraryEntry, LibraryEntryKind, LibraryError,
    LibraryFolder, LibraryTree, Named, Source, entry_files, named_folder, sort_entries,
};
use crate::model::EffectType;
use std::collections::HashMap;
use std::path::Path;
use strum::VariantArray;
use uuid::Uuid;

/// What ships with Lumeton, read from the app's assets and never written. Listed once at the start;
/// an entry is read when it is asked for.
#[derive(Clone, Debug, Default)]
pub struct FactoryLibrary {
    trees: FactoryTrees,
    files: HashMap<(LibraryEntryKind, Uuid), EntryFile>,
    /// Repeated by every listing.
    file_errors: Vec<String>,
}

impl FactoryLibrary {
    pub fn open(root: &Path) -> Self {
        let mut library = Self::default();
        library.trees.effects = library.effects(&root.join("effects"));
        let types = FactoryTypes::list(&root.join("fixtureTypes"));
        library.trees.fixture_types = types.manufacturers;
        library.file_errors.extend(types.errors);
        for file in types.files {
            library
                .files
                .insert((LibraryEntryKind::FixtureType, file.id), file);
        }
        library.trees.stages.entries =
            library.collect(LibraryEntryKind::Stage, None, &root.join("stages"));
        library.trees.controller_profiles.entries = library.collect(
            LibraryEntryKind::ControllerProfile,
            None,
            &root.join("controllerProfiles"),
        );
        library
    }

    /// The library the app ships. Opened once for all tests, because it holds many files.
    #[cfg(test)]
    pub(crate) fn shipped() -> Self {
        static SHIPPED: std::sync::LazyLock<FactoryLibrary> = std::sync::LazyLock::new(|| {
            let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/library");
            FactoryLibrary::open(&assets)
        });
        SHIPPED.clone()
    }

    pub(crate) fn trees(&self) -> &FactoryTrees {
        &self.trees
    }

    pub(crate) fn file_errors(&self) -> &[String] {
        &self.file_errors
    }

    pub(crate) fn holds(&self, kind: LibraryEntryKind, id: Uuid) -> bool {
        self.files.contains_key(&(kind, id))
    }

    pub(crate) fn read<T: LibraryContent>(&self, id: Uuid) -> Result<Named<T>, LibraryError> {
        self.files
            .get(&(T::KIND, id))
            .ok_or(LibraryError::NotFound { kind: T::KIND, id })?
            .read()
    }

    /// One folder per effect type.
    fn effects(&mut self, path: &Path) -> LibraryTree {
        let mut folder_of = |effect_type: &EffectType| {
            let name = effect_type_folder(*effect_type);
            LibraryFolder {
                entries: self.collect(LibraryEntryKind::Effect, Some(&name), &path.join(&name)),
                ..named_folder(name)
            }
        };
        LibraryTree {
            folders: EffectType::VARIANTS.iter().map(&mut folder_of).collect(),
            entries: Vec::new(),
        }
    }

    /// Sorted by name. `folder` is the name of the subfolder.
    fn collect(
        &mut self,
        kind: LibraryEntryKind,
        folder: Option<&str>,
        path: &Path,
    ) -> Vec<LibraryEntry> {
        // The app always ships this folder, so a missing one is reported too.
        let files = if path.is_dir() {
            entry_files(Source::Factory, kind, folder, path)
        } else {
            Err(LibraryError::List {
                path: path.to_path_buf(),
                source: std::io::ErrorKind::NotFound.into(),
            })
        };
        let files = match files {
            Ok(files) => files,
            Err(error) => {
                self.file_errors.push(error.to_string());
                return Vec::new();
            }
        };
        let mut entries = Vec::new();
        for file in files {
            match file.entry(kind) {
                Ok(entry) => {
                    entries.push(entry);
                    self.files.insert((kind, file.id), file);
                }
                Err(error) => self.file_errors.push(error.to_string()),
            }
        }
        sort_entries(&mut entries);
        entries
    }
}

/// The word the wire and the UI use for the type.
fn effect_type_folder(effect_type: EffectType) -> String {
    match effect_type {
        EffectType::Dim => "dim",
        EffectType::Color => "color",
        EffectType::Motion => "motion",
        EffectType::Generic => "generic",
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::LibraryEntryContent;
    use crate::model::{Show, ShowEdit, StageFile};
    use strum::VariantArray;

    #[test]
    fn the_factory_library_lists_every_shipped_file() {
        let library = FactoryLibrary::shipped();
        assert_eq!(library.file_errors(), Vec::<String>::new());
        assert!(library.trees().effects.all_entries().count() > 20);
        assert!(library.trees().fixture_types.len() > 100);
        assert!(library.trees().controller_profiles.all_entries().count() > 5);
        assert!(library.trees().stages.all_entries().count() > 5);
    }

    #[test]
    fn every_shipped_stage_patches_without_a_problem_and_its_types_play_in_full() {
        let library = FactoryLibrary::shipped();
        for entry in library.trees().stages.all_entries() {
            let file = library.read::<StageFile>(entry.id).unwrap().content;
            let id = Uuid::from_u128(1);
            let stage = file.as_new_stage(id, entry.name.clone(), &mut Uuid::new_v4);
            for fixture_type in &stage.fixture_types {
                assert_eq!(fixture_type.warnings(), [], "{}", entry.name);
            }
            let show = Show::blank(Uuid::nil(), Uuid::nil(), Uuid::nil(), &mut Uuid::new_v4)
                .edited(ShowEdit::AddStage(stage))
                .unwrap();
            for patch in show.fixture_patches() {
                assert_eq!(patch.problem, None, "{}", entry.name);
            }
        }
    }

    #[test]
    fn shipped_effects_sit_in_the_folder_of_their_type_in_the_order_of_the_types() {
        let library = FactoryLibrary::shipped();
        let effects = &library.trees().effects;
        let folders: Vec<&str> = effects.folders.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(folders, ["dim", "color", "motion", "generic"]);
        assert!(effects.entries.is_empty());
        for (folder, effect_type) in effects
            .folders
            .iter()
            .zip(EffectType::VARIANTS.iter().copied())
        {
            assert!(folder.entries.iter().all(|entry| matches!(
                entry.content,
                LibraryEntryContent::Effect { effect_type: found, .. } if found == effect_type
            )));
            let names: Vec<String> = folder
                .entries
                .iter()
                .map(|e| e.name.to_lowercase())
                .collect();
            assert!(names.is_sorted(), "{names:?}");
        }
    }

    #[test]
    fn a_factory_folder_that_is_missing_is_reported_by_the_listing() {
        let folder = tempfile::tempdir().expect("folder");
        let library = FactoryLibrary::open(&folder.path().join("no-such-assets"));
        let errors = library.file_errors();
        assert_eq!(errors.len(), 7, "{errors:?}");
        assert!(errors[0].contains("could not be listed"), "{errors:?}");
    }
}
