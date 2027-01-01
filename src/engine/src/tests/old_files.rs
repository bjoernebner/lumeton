//! Files as an older Lumeton wrote them, with the format version in their names. They stay as they are: whoever
//! changes a format raises its version, converts the old file here on reading and adds one of the new version.

use crate::midi::controller_profile::ControllerProfile;
use crate::model::{EffectFile, FixtureTypeFile, ShowFile, StageFile};
use crate::persistence::{Document, DocumentFileError, read_document_file};
use crate::prefs::PrefsFile;
use std::fs;
use std::path::Path;

fn open<T: Document>(path: &Path) -> Result<(), DocumentFileError> {
    read_document_file::<T>("File", path).map(drop)
}

#[test]
fn files_of_every_older_version_open() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/tests/formats");
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let opened = match path.extension().and_then(|ending| ending.to_str()) {
            Some("lum") => open::<ShowFile>(&path),
            Some("lumfx") => open::<EffectFile>(&path),
            Some("lumtype") => open::<FixtureTypeFile>(&path),
            Some("lumstage") => open::<StageFile>(&path),
            Some("lumctrl") => open::<ControllerProfile>(&path),
            Some("json") => open::<PrefsFile>(&path),
            _ => panic!("{} has an unknown ending", path.display()),
        };
        if let Err(error) = opened {
            panic!("{error}");
        }
    }
}
