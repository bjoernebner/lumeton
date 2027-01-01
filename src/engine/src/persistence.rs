//! Reads and writes documents as JSON: show, library and prefs files, and the messages of the wire.
//! The serde attributes of the model define the shape; this module adds the format version, error
//! messages with the place in the text, and writes that never leave half a file.

use crate::midi::controller_profile::ControllerProfile;
use crate::model::{EffectFile, FixtureTypeFile, ShowFile, StageFile};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::Value;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// A type that is written as a file of its own.
pub(crate) trait Document: Serialize + DeserializeOwned {
    /// A file with another version is rejected.
    const FORMAT_VERSION: u64;
}

impl Document for ShowFile {
    const FORMAT_VERSION: u64 = 1;
}

impl Document for EffectFile {
    const FORMAT_VERSION: u64 = 1;
}

impl Document for FixtureTypeFile {
    const FORMAT_VERSION: u64 = 1;
}

impl Document for StageFile {
    const FORMAT_VERSION: u64 = 1;
}

impl Document for ControllerProfile {
    const FORMAT_VERSION: u64 = 1;
}

#[derive(Debug, thiserror::Error)]
pub enum PersistenceError {
    #[error("not text in UTF-8")]
    NotText,
    #[error("no JSON: {0}")]
    Syntax(#[source] serde_json::Error),
    #[error("not a JSON object")]
    NotAnObject,
    #[error("formatVersion is missing")]
    MissingVersion,
    #[error("format version {found} is of another Lumeton, this one reads version {expected}")]
    UnsupportedVersion { found: Value, expected: u64 },
    #[error("{}", at_path(.path, .message))]
    Invalid { path: String, message: String },
    #[error("could not write JSON: {0}")]
    Write(#[source] serde_json::Error),
}

impl PersistenceError {
    fn is_of_a_newer_version(&self) -> bool {
        matches!(self, Self::UnsupportedVersion { found, expected }
            if found.as_u64().is_some_and(|found| found > *expected))
    }
}

/// serde_path_to_error writes the root as `.`; an error there needs no location.
fn at_path(path: &str, message: &str) -> String {
    if path == "." {
        message.to_string()
    } else {
        format!("{path}: {message}")
    }
}

/// `what` names the file as the user knows it, e.g. `Show file`.
#[derive(Debug, thiserror::Error)]
pub enum DocumentFileError {
    #[error("{what} {path} could not be read: {source}")]
    Read {
        what: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    #[error("{what} {path} was made with a newer Lumeton. Update Lumeton to open it.")]
    Newer { what: &'static str, path: PathBuf },
    #[error("{what} {path} is not valid: {source}")]
    Invalid {
        what: &'static str,
        path: PathBuf,
        source: PersistenceError,
    },
    #[error("{what} {path} could not be encoded: {source}")]
    Encode {
        what: &'static str,
        path: PathBuf,
        source: PersistenceError,
    },
    #[error("{what} {path} could not be written: {source}")]
    Write {
        what: &'static str,
        path: PathBuf,
        source: io::Error,
    },
}

impl DocumentFileError {
    pub(crate) fn is_not_found(&self) -> bool {
        matches!(self, Self::Read { source, .. } if source.kind() == io::ErrorKind::NotFound)
    }
}

pub(crate) fn read_document_file<T: Document>(
    what: &'static str,
    path: &Path,
) -> Result<T, DocumentFileError> {
    let bytes = std::fs::read(path).map_err(|source| DocumentFileError::Read {
        what,
        path: path.to_owned(),
        source,
    })?;
    // A file of another kind, such as a GDTF archive, is often not text.
    String::from_utf8(bytes)
        .map_err(|_| PersistenceError::NotText)
        .and_then(|text| read_document(&text))
        .map_err(|source| {
            let path = path.to_owned();
            if source.is_of_a_newer_version() {
                DocumentFileError::Newer { what, path }
            } else {
                DocumentFileError::Invalid { what, path, source }
            }
        })
}

pub(crate) fn write_document_file<T: Document>(
    what: &'static str,
    path: &Path,
    document: &T,
) -> Result<(), DocumentFileError> {
    let text = write_document(document).map_err(|source| DocumentFileError::Encode {
        what,
        path: path.to_owned(),
        source,
    })?;
    write_file(path, text.as_bytes()).map_err(|source| DocumentFileError::Write {
        what,
        path: path.to_owned(),
        source,
    })
}

pub(crate) fn read_document<T: Document>(text: &str) -> Result<T, PersistenceError> {
    from_json(versioned_value(text, T::FORMAT_VERSION)?)
}

/// Reads a JSON object whose `formatVersion` must be `expected`; the other fields form `T`.
pub(crate) fn read_versioned<T: DeserializeOwned>(
    text: &str,
    expected: u64,
) -> Result<T, PersistenceError> {
    from_json(versioned_value(text, expected)?)
}

/// The JSON object of `text` without its `formatVersion`.
fn versioned_value(text: &str, expected: u64) -> Result<Value, PersistenceError> {
    let mut value: Value = serde_json::from_str(text).map_err(PersistenceError::Syntax)?;
    let object = value.as_object_mut().ok_or(PersistenceError::NotAnObject)?;
    let version = object
        .remove("formatVersion")
        .ok_or(PersistenceError::MissingVersion)?;
    if version.as_u64() != Some(expected) {
        return Err(PersistenceError::UnsupportedVersion {
            found: version,
            expected,
        });
    }
    Ok(value)
}

pub(crate) fn write_document<T: Document>(document: &T) -> Result<String, PersistenceError> {
    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Versioned<'a, T> {
        format_version: u64,
        #[serde(flatten)]
        document: &'a T,
    }
    serde_json::to_string_pretty(&Versioned {
        format_version: T::FORMAT_VERSION,
        document,
    })
    .map_err(PersistenceError::Write)
}

/// Reads a value from JSON that is already parsed.
pub(crate) fn from_json<T: DeserializeOwned>(value: Value) -> Result<T, PersistenceError> {
    from_deserializer(value)
}

/// Reads `T` and names the place of an error, e.g. `groups[0].blend: ...`.
pub(crate) fn from_deserializer<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, PersistenceError>
where
    D::Error: std::fmt::Display,
{
    serde_path_to_error::deserialize(deserializer).map_err(|error| PersistenceError::Invalid {
        path: error.path().to_string(),
        message: error.inner().to_string(),
    })
}

/// Writes the content to a temporary file in the same folder, which then replaces the old one, so a
/// crash leaves either the old or the new content. Symbolic links and file permissions are kept.
pub(crate) fn write_file(path: &Path, contents: &[u8]) -> io::Result<()> {
    let is_link = fs::symlink_metadata(path).is_ok_and(|found| found.is_symlink());
    let target = if is_link {
        fs::canonicalize(path)?
    } else {
        path.to_path_buf()
    };
    // Replacing a file only needs write access to its folder. Opening it first keeps a read-only
    // file from being replaced.
    match OpenOptions::new().write(true).open(&target) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let folder = match target.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    let mut file = temporary_file_for(&target, folder)?;
    file.write_all(contents)?;
    file.as_file().sync_all()?;
    file.persist(&target).map_err(|error| error.error)?;
    Ok(())
}

/// The temporary file that will replace `target`. By default only its owner could read it, and so
/// the final file.
#[cfg(unix)]
fn temporary_file_for(target: &Path, folder: &Path) -> io::Result<tempfile::NamedTempFile> {
    use std::os::unix::fs::PermissionsExt;
    // The umask still applies.
    let file = tempfile::Builder::new()
        .permissions(fs::Permissions::from_mode(0o666))
        .tempfile_in(folder)?;
    if let Ok(found) = fs::metadata(target) {
        // A network drive may refuse this; the show is saved all the same.
        let _ = file.as_file().set_permissions(found.permissions());
    }
    Ok(file)
}

#[cfg(not(unix))]
fn temporary_file_for(_target: &Path, folder: &Path) -> io::Result<tempfile::NamedTempFile> {
    tempfile::NamedTempFile::new_in(folder)
}

#[cfg(test)]
mod tests {
    use super::{PersistenceError, read_document, write_document, write_file};
    use crate::midi::controller_profile::ControllerProfile;
    use crate::model::{
        EffectFile, HueShift, MixerMaster, Scale, Show, ShowFile, Speed, StageFile,
    };
    use crate::value::{FractionOutOfRange, Percent};
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::{fs, io};
    use uuid::Uuid;

    fn assets() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets")
    }

    fn files(folder: impl AsRef<Path>) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = fs::read_dir(assets().join(folder))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        paths.sort();
        paths
    }

    /// Reads a file and checks that writing it gives the same text, so the bundled assets stay in
    /// the engine's format.
    fn check_canonical<T: super::Document>(path: &PathBuf) -> T {
        let text = fs::read_to_string(path).unwrap();
        let document: T =
            read_document(&text).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
        let written = write_document(&document).unwrap();
        if std::env::var_os("LUMETON_REWRITE_ASSETS").is_some() {
            fs::write(path, format!("{written}\n")).unwrap();
        } else {
            assert_eq!(
                text.trim_end(),
                written,
                "{} is not canonical",
                path.display()
            );
        }
        document
    }

    #[test]
    fn the_factory_library_and_demo_show_load_and_are_canonical() {
        for folder in files("library/effects") {
            for path in files(folder) {
                let effect = check_canonical::<EffectFile>(&path);
                assert!(
                    !effect.description().is_empty(),
                    "{}: a factory effect says what one sees",
                    path.display()
                );
            }
        }
        for path in files("library/controllerProfiles") {
            check_canonical::<ControllerProfile>(&path);
        }
        for path in files("library/stages") {
            check_canonical::<StageFile>(&path);
        }
        let file = check_canonical::<ShowFile>(&assets().join("shows/demo.lum"));
        for program in file.show.programs() {
            crate::compile::compile(&file.show, program.id, file.active_stage_id).unwrap_or_else(
                |error| {
                    panic!("{}: {error}", program.name);
                },
            );
        }
    }

    const STAGE: Uuid = Uuid::from_u128(3);

    fn blank_show_text() -> String {
        let file = ShowFile {
            active_stage_id: STAGE,
            relative_audio_paths: BTreeMap::new(),
            show: Show::blank(
                Uuid::from_u128(1),
                Uuid::from_u128(2),
                STAGE,
                &mut Uuid::new_v4,
            ),
        };
        write_document(&file).unwrap()
    }

    #[test]
    fn the_mixer_of_a_show_comes_back_from_its_file() {
        let show = Show::blank(
            Uuid::from_u128(1),
            Uuid::from_u128(2),
            STAGE,
            &mut Uuid::new_v4,
        );
        let group_id = show.groups()[0].id;
        let quarter = Speed::try_from(0.25).unwrap();
        let wide = Scale::try_from(1.5).unwrap();
        let hue = HueShift::try_from(-0.125).unwrap();
        let show = show
            .set_master_dim(Percent::from_fraction(0.4))
            .set_master_speed(Speed::Half)
            .set_master_hue(hue)
            .set_speed(group_id, quarter)
            .and_then(|show| show.set_scale(group_id, wide))
            .unwrap();
        let file = ShowFile {
            active_stage_id: STAGE,
            relative_audio_paths: BTreeMap::new(),
            show,
        };
        let text = write_document(&file).unwrap();
        let read = read_document::<ShowFile>(&text).unwrap();
        assert_eq!(read, file);
        assert_eq!(
            read.show.master(),
            MixerMaster {
                master_dim: Percent::from_fraction(0.4),
                speed: Speed::Half,
                hue,
            }
        );
        let mix = read.show.groups()[0].mix().unwrap();
        assert_eq!((mix.speed, mix.scale), (quarter, wide));
    }

    #[test]
    fn a_master_knob_outside_its_range_is_rejected_with_its_place() {
        let text = blank_show_text();
        for (field, written, refusal) in [
            ("speed", "3", Speed::try_from(3.0).unwrap_err().to_string()),
            ("hue", "0.75", FractionOutOfRange.to_string()),
            ("hue", "-0.5001", FractionOutOfRange.to_string()),
        ] {
            let neutral = format!(
                "\"{field}\": {}",
                if field == "speed" { "1.0" } else { "0.0" }
            );
            let master = text.rfind(&neutral).expect("the master writes the field");
            let mut broken = text.clone();
            broken.replace_range(
                master..master + neutral.len(),
                &format!("\"{field}\": {written}"),
            );
            let error = read_document::<ShowFile>(&broken).unwrap_err();
            let PersistenceError::Invalid { path, message } = error else {
                panic!("{field} {written}: {error}");
            };
            assert_eq!(path, format!("show.master.{field}"));
            assert_eq!(message, refusal);
        }
    }

    #[test]
    fn errors_say_where_in_the_file_the_problem_is() {
        // `All Motion` is the only cyan group.
        let text = blank_show_text();
        let broken = text.replacen("\"color\": \"cyan\"", "\"color\": \"magenta\"", 1);
        let error = read_document::<ShowFile>(&broken).unwrap_err().to_string();
        assert!(
            error.starts_with("show.groups[2].color: unknown variant `magenta`"),
            "{error}"
        );
    }

    #[test]
    fn a_scene_group_stands_only_in_scene_groups_and_every_other_type_only_in_groups() {
        let blank: serde_json::Value = serde_json::from_str(&blank_show_text()).unwrap();
        let mut scene_in_groups = blank.clone();
        let mut scene_group = blank["show"]["groups"][0].clone();
        scene_group["id"] = Uuid::from_u128(9).to_string().into();
        scene_group["holds"] = serde_json::json!({ "kind": "grid" });
        scene_group["content"] = serde_json::json!({ "type": "scene", "scenes": [] });
        scene_in_groups["show"]["groups"]
            .as_array_mut()
            .unwrap()
            .push(scene_group);
        let mut typed_in_scene_groups = blank;
        let all_motion = typed_in_scene_groups["show"]["groups"]
            .as_array_mut()
            .unwrap()
            .pop()
            .unwrap();
        typed_in_scene_groups["show"]["sceneGroups"] = serde_json::json!([all_motion]);
        for file in [scene_in_groups, typed_in_scene_groups] {
            let text = serde_json::to_string(&file).unwrap();
            let read = read_document::<ShowFile>(&text).unwrap_err().to_string();
            assert!(read.contains("stands in the wrong list"), "{read}");
        }
    }

    #[test]
    fn unknown_fields_are_rejected() {
        let text = blank_show_text();
        let broken = text.replacen("\"muted\":", "\"mutedd\": false, \"muted\":", 1);
        let error = read_document::<ShowFile>(&broken).unwrap_err().to_string();
        assert!(
            error.starts_with("show.groups[0].mutedd: unknown field `mutedd`"),
            "{error}"
        );
    }

    #[test]
    fn the_active_stage_must_be_a_stage_of_the_show() {
        let text = blank_show_text();
        let unknown = Uuid::from_u128(4);
        let broken = text.replacen(&STAGE.to_string(), &unknown.to_string(), 1);
        let error = read_document::<ShowFile>(&broken).unwrap_err().to_string();
        assert_eq!(error, format!("Stage {unknown} was not found."));
    }

    #[test]
    fn another_format_version_is_rejected() {
        let text = blank_show_text();
        let other = text.replacen("\"formatVersion\": 1", "\"formatVersion\": 2", 1);
        assert_eq!(
            read_document::<ShowFile>(&other).unwrap_err().to_string(),
            "format version 2 is of another Lumeton, this one reads version 1"
        );
    }

    #[test]
    fn writing_a_file_replaces_it_whole_and_leaves_nothing_else_behind() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("show.lum");
        fs::write(&path, "old content that is longer").unwrap();
        write_file(&path, b"new").unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
        assert_eq!(fs::read_dir(folder.path()).unwrap().count(), 1);
    }

    #[test]
    fn a_write_protected_file_stays_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("show.lum");
        fs::write(&path, "old").unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_readonly(true);
        fs::set_permissions(&path, permissions).unwrap();
        let error = write_file(&path, b"new").unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::PermissionDenied);
        assert_eq!(fs::read_to_string(&path).unwrap(), "old");
    }

    #[cfg(unix)]
    #[test]
    fn a_link_stays_and_the_file_it_leads_to_takes_the_content() {
        let folder = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        let file = elsewhere.path().join("band.lum");
        let link = folder.path().join("show.lum");
        fs::write(&file, "old").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();
        write_file(&link, b"new").unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
        assert_eq!(fs::read_to_string(&file).unwrap(), "new");
    }

    #[cfg(unix)]
    #[test]
    fn a_file_keeps_its_rights_and_a_new_one_gets_those_of_any_new_file() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let rights = |name: &str| {
            let found = fs::metadata(folder.path().join(name)).unwrap();
            found.permissions().mode() & 0o777
        };
        fs::write(folder.path().join("of another program.txt"), "").unwrap();
        write_file(&folder.path().join("new.lum"), b"new").unwrap();
        assert_eq!(rights("new.lum"), rights("of another program.txt"));
        for mode in [0o600, 0o664] {
            let path = folder.path().join("show.lum");
            fs::write(&path, "old").unwrap();
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
            write_file(&path, b"new").unwrap();
            assert_eq!(rights("show.lum"), mode, "{mode:o}");
        }
    }
}
