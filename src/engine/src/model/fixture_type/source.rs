use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};
use std::path::{Component, Path};
use strum::{EnumIter, IntoEnumIterator};
use ts_rs::TS;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS, EnumIter)]
#[serde(rename_all = "camelCase")]
pub enum SourceFormat {
    Gdtf,
    /// The Open Fixture Library.
    Ofl,
    /// The fixture files of QLC+.
    QlcPlus,
    /// The fixture profiles of Lightkey.
    Lightkey,
}

impl SourceFormat {
    /// The ending tells a fixture file from a `.lumtype`, and one format from the other.
    pub(crate) fn of_path(path: &Path) -> Option<Self> {
        let ending = path.extension()?.to_str()?;
        Self::iter().find(|format| format.extension().eq_ignore_ascii_case(ending))
    }

    fn extension(self) -> &'static str {
        match self {
            Self::Gdtf => "gdtf",
            Self::Ofl => "json",
            Self::QlcPlus => "qxf",
            Self::Lightkey => "lightkeyfxt",
        }
    }
}

/// The file and DMX mode a fixture type was imported from. It holds only name and hash; the file
/// itself lies in the `SourceStore` of this computer. The type plays without it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FixtureSource {
    pub format: SourceFormat,
    /// Without a folder, e.g. `Robe_Robin_600.gdtf`.
    #[serde(deserialize_with = "bare_file_name")]
    pub file_name: String,
    /// The SHA-256 of the file in lowercase hex.
    #[serde(deserialize_with = "sha256_hex")]
    pub file_hash: String,
    /// The name of the DMX mode in the file, e.g. `Mode 2 Reduced RGBW Wash 16bit`.
    pub mode: String,
}

impl FixtureSource {
    pub(crate) fn new(format: SourceFormat, file_name: String, file: &[u8], mode: String) -> Self {
        Self {
            format,
            file_name,
            file_hash: Self::file_hash_of(file),
            mode,
        }
    }

    /// Whether `name` has no folder and no drive. Slash and backslash count on every system, so a
    /// document reads the same everywhere.
    pub(crate) fn is_bare_file_name(name: &str) -> bool {
        let mut components = Path::new(name).components();
        let one_name = matches!(
            (components.next(), components.next()),
            (Some(Component::Normal(only)), None) if only == name
        );
        one_name && !name.contains(['/', '\\', '\0'])
    }

    /// Whether `text` is a SHA-256 in lowercase hex.
    pub(crate) fn is_file_hash(text: &str) -> bool {
        let is_hex = |byte: u8| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte);
        text.len() == 64 && text.bytes().all(is_hex)
    }

    pub(crate) fn file_hash_of(file: &[u8]) -> String {
        let digest = Sha256::digest(file);
        let mut hex = String::with_capacity(2 * digest.len());
        for byte in digest {
            hex.push_str(&format!("{byte:02x}"));
        }
        hex
    }
}

fn bare_file_name<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let name = String::deserialize(deserializer)?;
    if FixtureSource::is_bare_file_name(&name) {
        Ok(name)
    } else {
        Err(serde::de::Error::custom(format!(
            "\"{name}\" is no file name without a folder"
        )))
    }
}

fn sha256_hex<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let hash = String::deserialize(deserializer)?;
    if FixtureSource::is_file_hash(&hash) {
        Ok(hash)
    } else {
        Err(serde::de::Error::custom(format!(
            "\"{hash}\" is no SHA-256 in lowercase hex"
        )))
    }
}
