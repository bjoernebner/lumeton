//! The gobo pictures of the factory library, read once each. Never on the frame thread.

use super::source_files::gobo_names;
use crate::model::{FixtureSource, FixtureType, GoboImage};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

/// A factory type names a picture by the SHA-256 of its file. The copies in shows and stages do so
/// too, so a picture stays in the folder even when the library no longer uses it.
#[derive(Debug)]
pub(super) struct FactoryGobos {
    folder: PathBuf,
    /// `None` for a name the folder has no picture for.
    known: RefCell<HashMap<String, Option<GoboImage>>>,
}

impl FactoryGobos {
    pub(super) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            known: RefCell::default(),
        }
    }

    /// The pictures of the types without a source file, by name.
    pub(super) fn pictures_of<'a>(
        &self,
        fixture_types: impl IntoIterator<Item = &'a FixtureType>,
    ) -> BTreeMap<String, GoboImage> {
        let own = (fixture_types.into_iter()).filter(|fixture_type| fixture_type.source.is_none());
        let names = own.flat_map(gobo_names);
        names
            .filter_map(|name| Some((name.to_owned(), self.picture(name)?)))
            .collect()
    }

    fn picture(&self, name: &str) -> Option<GoboImage> {
        // The name comes from a file, so it must not lead out of the folder.
        if !FixtureSource::is_file_hash(name) {
            return None;
        }
        if let Some(known) = self.known.borrow().get(name) {
            return known.clone();
        }
        let file = std::fs::read(self.folder.join(format!("{name}.png"))).ok();
        let picture = file.and_then(|png| GoboImage::from_png(&png).ok());
        self.known
            .borrow_mut()
            .insert(name.to_owned(), picture.clone());
        picture
    }
}
