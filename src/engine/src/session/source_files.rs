//! The source files of the fixture types, read once per hash and looked for again when a show or
//! stage opens, and what their modes still offer. Never on the frame thread.

use crate::model::LevelPlay;
use crate::model::{CapabilityBody, FixtureSource, FixtureType, Show};
use crate::protocol::SourceFileState;
use crate::source_file::{SourceFile, SourceMode, SourceOfferError};
use crate::source_store::{SourceMissing, SourceStore};
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io;
use std::sync::Arc;
use uuid::Uuid;

/// The hash of a file and the name of a mode in it.
type ModeKey = (String, String);

#[derive(Debug)]
pub(super) struct SourceFiles {
    store: SourceStore,
    /// By hash.
    known: RefCell<HashMap<String, Result<Arc<SourceFile>, SourceMissing>>>,
    modes: RefCell<HashMap<ModeKey, Result<Arc<SourceMode>, SourceOfferError>>>,
    new_id: fn() -> Uuid,
}

impl SourceFiles {
    pub(super) fn new(store: SourceStore, new_id: fn() -> Uuid) -> Self {
        Self {
            store,
            known: RefCell::default(),
            modes: RefCell::default(),
            new_id,
        }
    }

    /// Read on first need.
    pub(super) fn file(&self, source: &FixtureSource) -> Result<Arc<SourceFile>, SourceMissing> {
        if let Some(known) = self.known.borrow().get(&source.file_hash) {
            return known.clone();
        }
        self.read(source)
    }

    fn read(&self, source: &FixtureSource) -> Result<Arc<SourceFile>, SourceMissing> {
        let read = self.store.find(source).and_then(|bytes| {
            SourceFile::read(source.format, &bytes)
                .map(Arc::new)
                .map_err(|error| SourceMissing::Unreadable {
                    file_name: source.file_name.clone(),
                    reason: error.to_string(),
                })
        });
        self.known
            .borrow_mut()
            .insert(source.file_hash.clone(), read.clone());
        read
    }

    /// The mode of a type in its `file`, read on first need.
    pub(super) fn mode(
        &self,
        source: &FixtureSource,
        file: &SourceFile,
    ) -> Result<Arc<SourceMode>, SourceOfferError> {
        let read = || SourceMode::read(file, source, self.new_id).map(Arc::new);
        let mut modes = self.modes.borrow_mut();
        modes.entry(mode_key(source)).or_insert_with(read).clone()
    }

    /// How many capabilities each type can still take from its file, without the types whose file or
    /// mode cannot be read.
    pub(super) fn offer_counts<'a>(
        &self,
        fixture_types: impl IntoIterator<Item = &'a FixtureType>,
    ) -> BTreeMap<Uuid, usize> {
        let counts = fixture_types.into_iter().filter_map(|fixture_type| {
            let source = fixture_type.source.as_ref()?;
            let file = self.file(source).ok()?;
            let mode = self.mode(source, &file).ok()?;
            Some((fixture_type.id, mode.count_offers(fixture_type)))
        });
        counts.collect()
    }

    /// Looks again for a missing file. Returns true when that changed anything.
    pub(super) fn look_again(&self, source: &FixtureSource) -> bool {
        let was_missing = match self.known.borrow().get(&source.file_hash) {
            Some(known) => known.is_err(),
            None => return false,
        };
        if !was_missing {
            return false;
        }
        self.known.borrow_mut().remove(&source.file_hash);
        self.file(source).is_ok()
    }

    /// Looks again for every file of the show. Returns a Log line for each wrong file and each
    /// missing picture.
    pub(super) fn look_again_in(&self, show: &Show) -> Vec<String> {
        self.known.borrow_mut().clear();
        self.modes.borrow_mut().clear();
        let mut lines = Vec::new();
        for source in sources_of(show).into_values() {
            match self.read(source) {
                Ok(file) => {
                    let contents = file.contents().into_iter();
                    lines.extend(contents.flat_map(|contents| contents.log_lines.iter().cloned()));
                }
                Err(missing) if missing.is_wrong_file() => lines.push(missing.to_string()),
                Err(_) => {}
            }
        }
        lines
    }

    /// Where an import keeps its file.
    pub(super) fn store(&self) -> &SourceStore {
        &self.store
    }

    /// Takes over what an import read, so the file need not be read again. `kept` says whether it is
    /// in the store. A file the store refuses counts as missing, and a line for the Log is returned.
    pub(super) fn learn(
        &self,
        source: &FixtureSource,
        read: SourceFile,
        mode: Option<SourceMode>,
        kept: io::Result<()>,
    ) -> Option<String> {
        let mut known = self.known.borrow_mut();
        if let Err(error) = kept {
            known.remove(&source.file_hash);
            return Some(format!(
                "{} could not be kept in the store of this computer: {error}",
                source.file_name
            ));
        }
        known.insert(source.file_hash.clone(), Ok(Arc::new(read)));
        if let Some(mode) = mode {
            let mode = Ok(Arc::new(mode));
            self.modes.borrow_mut().insert(mode_key(source), mode);
        }
        None
    }

    /// Each file once, with the pictures of the gobo settings that use it.
    pub(super) fn states<'a>(
        &self,
        fixture_types: impl IntoIterator<Item = &'a FixtureType>,
    ) -> Vec<SourceFileState> {
        let mut files: BTreeMap<&str, (&FixtureSource, BTreeSet<&str>)> = BTreeMap::new();
        for fixture_type in fixture_types {
            let Some(source) = &fixture_type.source else {
                continue;
            };
            let (_, names) = files
                .entry(&source.file_hash)
                .or_insert_with(|| (source, BTreeSet::new()));
            names.extend(gobo_names(fixture_type));
        }
        files
            .into_iter()
            .map(|(hash, (source, names))| {
                let file = self.file(source).ok();
                let mut gobo_images = BTreeMap::new();
                if let Some(contents) = file.as_ref().and_then(|file| file.contents()) {
                    for name in names {
                        if let Some(image) = contents.images.get(name) {
                            gobo_images.insert(name.to_owned(), image.clone());
                        }
                    }
                }
                SourceFileState {
                    file_hash: hash.to_owned(),
                    present: file.is_some(),
                    gobo_images,
                }
            })
            .collect()
    }
}

fn mode_key(source: &FixtureSource) -> ModeKey {
    (source.file_hash.clone(), source.mode.clone())
}

/// The names of the pictures on its gobo wheels.
pub(super) fn gobo_names(fixture_type: &FixtureType) -> impl Iterator<Item = &str> {
    let settings = (fixture_type.capabilities.iter())
        .filter_map(|capability| match &capability.body {
            CapabilityBody::Gobo(LevelPlay { settings, .. }) => Some(settings),
            _ => None,
        })
        .flatten();
    settings.filter_map(|setting| setting.image.as_deref())
}

/// By hash, each once.
fn sources_of(show: &Show) -> BTreeMap<String, &FixtureSource> {
    show.all_fixture_types()
        .filter_map(|fixture_type| fixture_type.source.as_ref())
        .map(|source| (source.file_hash.clone(), source))
        .collect()
}
