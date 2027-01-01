//! The files beside the made and the cleaned types: which source file a lamp comes from, which of
//! its types are held back, and what whoever cleaned it says about them.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A device and what became of its modes. One line of `lamps.jsonl`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Lamp {
    /// Its folder: `Robe/Robin 600E Spot`. A type in it is called like the device and its own name,
    /// `25ch Mode 2`.
    pub lamp: String,
    pub file: String,
    pub sha256: String,
    /// The types that do not ship as they are, with the reason.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub held_back: BTreeMap<String, String>,
    /// The modes of the file that give no type, with the reason.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub without_type: BTreeMap<String, String>,
}

impl Lamp {
    /// `Robe/Robin 600E Spot/Robin 600E Spot 25ch Mode 2.lumtype`
    pub(super) fn path_of(lamp: &str, name: &str) -> String {
        let device = lamp.rsplit_once('/').map_or(lamp, |(_, device)| device);
        format!("{lamp}/{device} {name}.lumtype")
    }

    /// The folder and the name of the type at `path`.
    pub(super) fn of_path(path: &str) -> Option<(&str, &str)> {
        let (lamp, file) = path.rsplit_once('/')?;
        let (_, device) = lamp.rsplit_once('/')?;
        let name = file.strip_prefix(device)?.strip_prefix(' ')?;
        Some((lamp, name.strip_suffix(".lumtype")?))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Verdict {
    /// The type in `cleaned` ships.
    Cleaned,
    /// The made type ships, also when it was held back.
    Good,
    /// Nothing ships, for this reason.
    Unusable(String),
}

/// What someone says about the types of a lamp. An entry of `verdicts.json`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Judged {
    /// The source file they looked at. A run fills in both where they are missing.
    pub file: Option<String>,
    pub sha256: Option<String>,
    /// By the name of the type.
    pub types: BTreeMap<String, Verdict>,
}

/// By the folder of the lamp.
pub(super) type Verdicts = BTreeMap<String, Judged>;

/// One line of JSON for each.
pub(super) fn json_lines<T: Serialize>(rows: impl IntoIterator<Item = T>) -> String {
    let lines = rows
        .into_iter()
        .map(|row| serde_json::to_string(&row).expect("JSON") + "\n");
    lines.collect()
}
