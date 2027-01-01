use crate::dmx::{PatchAddress, UniverseNumber};
use crate::library::LibraryEntryKind;
use crate::model::{Meter, ShowEdit, StagePoint};
use crate::persistence::{PersistenceError, from_deserializer};
use crate::prefs::Prefs;
use crate::value::Bpm;
use serde::de::Error as _;
use serde::de::value::MapDeserializer;
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Command {
    Edit(Box<ShowEdit>),
    Session(SessionCommand),
}

/// A command that is no edit of the show. `op` names it on the wire, `body` carries its fields.
#[derive(Clone, Debug, PartialEq, Deserialize, TS)]
#[serde(
    tag = "op",
    content = "body",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub(crate) enum SessionCommand {
    #[serde(rename = "show.new")]
    ShowNew {},
    #[serde(rename = "show.open")]
    ShowOpen {
        #[serde(deserialize_with = "non_empty")]
        path: String,
    },
    /// The demo opens without a path, so `show.save` cannot write over it.
    #[serde(rename = "show.openDemo")]
    ShowOpenDemo {},
    #[serde(rename = "show.save")]
    ShowSave {},
    #[serde(rename = "show.saveAs")]
    ShowSaveAs {
        #[serde(deserialize_with = "non_empty")]
        path: String,
    },
    #[serde(rename = "session.undo")]
    SessionUndo {},
    #[serde(rename = "session.redo")]
    SessionRedo {},
    #[serde(rename = "session.setActiveProgram")]
    SessionSetActiveProgram { program_id: Uuid },
    #[serde(rename = "session.setActiveStage")]
    SessionSetActiveStage { stage_id: Uuid },
    /// Sets the tempo at the playhead, on the last marker at or before it that sets one. Only the
    /// engine knows where the playhead is when the command arrives.
    #[serde(rename = "session.setTempoAtPlayhead")]
    SessionSetTempoAtPlayhead { bpm: Bpm },
    /// The same for the meter.
    #[serde(rename = "session.setMeterAtPlayhead")]
    SessionSetMeterAtPlayhead(Meter),
    /// Answered with a `library` message.
    #[serde(rename = "library.list")]
    LibraryList {},
    /// The whole entry, for display. Answered with a `libraryEffect`, `libraryFixtureType` or
    /// `libraryStage` message.
    #[serde(rename = "library.read")]
    LibraryRead { kind: LibraryEntryKind, id: Uuid },
    /// Copies a library effect into the show.
    #[serde(rename = "library.importEffect")]
    LibraryImportEffect { id: Uuid, copy_id: Uuid },
    /// Copies a library fixture type onto the stage under new ids.
    #[serde(rename = "library.importFixtureType")]
    LibraryImportFixtureType {
        stage_id: Uuid,
        id: Uuid,
        copy_id: Uuid,
    },
    /// Copies a library stage into the show, which then plays on it.
    #[serde(rename = "library.importStage")]
    LibraryImportStage { id: Uuid, copy_id: Uuid },
    /// Copies an effect of the show into the library, always as a new entry on the top level. If the
    /// name is taken there, the entry gets a number.
    #[serde(rename = "library.exportEffect")]
    LibraryExportEffect { id: Uuid },
    /// Copies a fixture type of a stage into the library.
    #[serde(rename = "library.exportFixtureType")]
    LibraryExportFixtureType { id: Uuid },
    /// Copies a stage into the library, without its show setup.
    #[serde(rename = "library.exportStage")]
    LibraryExportStage { id: Uuid },
    /// Imports a file (`.lumfx`, `.lumtype`, `.lumstage`, `.lumctrl`) into the library. A
    /// fixture file of another program (`.gdtf`, `.qxf`, `.json`, `.lightkeyfxt`) holds one fixture
    /// type per DMX mode; `mode` names the one to take, as listed by `fixtureType.readFileModes`.
    #[serde(rename = "library.importFile")]
    LibraryImportFile {
        kind: LibraryEntryKind,
        #[serde(deserialize_with = "non_empty")]
        path: String,
        #[serde(default)]
        #[ts(optional)]
        mode: Option<String>,
    },
    /// Writes a library entry to a file of its own.
    #[serde(rename = "library.exportToFile")]
    LibraryExportToFile {
        kind: LibraryEntryKind,
        id: Uuid,
        #[serde(deserialize_with = "non_empty")]
        path: String,
    },
    /// Renames the file, which gives the entry another id. Characters that no disk takes become `_`,
    /// and a name that is taken gets a number.
    #[serde(rename = "library.rename")]
    LibraryRename {
        kind: LibraryEntryKind,
        id: Uuid,
        #[serde(deserialize_with = "non_empty")]
        name: String,
    },
    /// Moves the entry to the system's bin. Devices that used a deleted controller profile are left
    /// without one.
    #[serde(rename = "library.delete")]
    LibraryDelete { kind: LibraryEntryKind, id: Uuid },
    /// Moves a file that holds no entry to the system's bin, by the path the listing gives.
    #[serde(rename = "library.deleteBrokenFile")]
    LibraryDeleteBrokenFile {
        kind: LibraryEntryKind,
        #[serde(deserialize_with = "non_empty")]
        path: String,
    },
    /// A new, empty folder of the user library, a real one on the disk.
    #[serde(rename = "library.createFolder")]
    LibraryCreateFolder {
        kind: LibraryEntryKind,
        name: String,
    },
    #[serde(rename = "library.renameFolder")]
    LibraryRenameFolder {
        kind: LibraryEntryKind,
        folder: String,
        name: String,
    },
    /// Removes the folder and keeps its entries on the top level, with a number if the name is taken.
    #[serde(rename = "library.unpackFolder")]
    LibraryUnpackFolder {
        kind: LibraryEntryKind,
        folder: String,
    },
    /// Removes the folder with its entries.
    #[serde(rename = "library.deleteFolder")]
    LibraryDeleteFolder {
        kind: LibraryEntryKind,
        folder: String,
    },
    /// `null` moves the entries onto the top level. A name that is taken gets a number.
    #[serde(rename = "library.moveEntries")]
    LibraryMoveEntries {
        kind: LibraryEntryKind,
        ids: Vec<Uuid>,
        folder: Option<String>,
    },
    #[serde(rename = "prefs.put")]
    PrefsPut(Prefs),
    /// Asks the system for access to USB DMX interfaces it keeps from the user, with its own
    /// prompt. A failure arrives later as an `error` message.
    #[serde(rename = "dmxOutput.allowUsbAccess")]
    DmxOutputAllowUsbAccess {},
    /// Whether the client shows the DMX output settings. Lumeton only looks for Art-Net nodes then,
    /// or while the prefs hold an Art-Net port, so others see no network traffic.
    #[serde(rename = "dmxOutput.lookForArtNet")]
    DmxOutputLookForArtNet { looking: bool },
    /// Adds the effect of a `.lumfx` file to the show.
    #[serde(rename = "effect.importFile")]
    EffectImportFile {
        #[serde(deserialize_with = "non_empty")]
        path: String,
        copy_id: Uuid,
    },
    /// Writes an effect to a file of its own.
    #[serde(rename = "effect.exportToFile")]
    EffectExportToFile {
        id: Uuid,
        #[serde(deserialize_with = "non_empty")]
        path: String,
    },
    /// What the source file of a fixture type offers beyond what the type holds. Answered with a
    /// `fixtureTypeSourceOffers` message.
    #[serde(rename = "fixtureType.readSourceOffers")]
    FixtureTypeReadSourceOffers { fixture_type_id: Uuid },
    /// Adds the offers with these `index` values to the type, in one undo step.
    #[serde(rename = "fixtureType.addFromSource")]
    FixtureTypeAddFromSource {
        fixture_type_id: Uuid,
        offers: Vec<usize>,
    },
    /// The DMX modes of a fixture file of another program. Answered with a `fixtureTypeFileModes`
    /// message.
    #[serde(rename = "fixtureType.readFileModes")]
    FixtureTypeReadFileModes {
        #[serde(deserialize_with = "non_empty")]
        path: String,
    },
    /// Adds the type of a file to the stage: DMX mode `mode` of a fixture file of another program, or
    /// a `.lumtype` file, which has no mode.
    #[serde(rename = "fixtureType.importFile")]
    FixtureTypeImportFile {
        stage_id: Uuid,
        #[serde(deserialize_with = "non_empty")]
        path: String,
        #[serde(default)]
        #[ts(optional)]
        mode: Option<String>,
        copy_id: Uuid,
    },
    /// Writes a fixture type to a file of its own.
    #[serde(rename = "fixtureType.exportToFile")]
    FixtureTypeExportToFile {
        id: Uuid,
        #[serde(deserialize_with = "non_empty")]
        path: String,
    },
    #[serde(rename = "fixture.patch")]
    FixturePatch(NewFixture),
    /// Adds the stage of a `.lumstage` file to the show, which then plays on it.
    #[serde(rename = "stage.importFile")]
    StageImportFile {
        #[serde(deserialize_with = "non_empty")]
        path: String,
        copy_id: Uuid,
    },
    /// Writes a stage to a file of its own.
    #[serde(rename = "stage.exportToFile")]
    StageExportToFile {
        id: Uuid,
        #[serde(deserialize_with = "non_empty")]
        path: String,
    },
}

/// A new fixture, hanging unrotated at `place`. `fixture_type_id` names a type of the stage or of
/// the library; a library type is copied onto the stage.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct NewFixture {
    pub stage_id: Uuid,
    pub fixture_type_id: Uuid,
    pub start_address: NewFixtureAddress,
    pub place: StagePoint,
    pub fixture_id: Uuid,
}

#[derive(Clone, Copy, Debug, PartialEq, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase", deny_unknown_fields)]
pub(crate) enum NewFixtureAddress {
    /// Taken as given, even if other fixtures listen there.
    At { address: PatchAddress },
    /// The first address with room after every fixture in this universe. Refused when no universe
    /// of the stage has room.
    AfterLast { universe: UniverseNumber },
}

impl SessionCommand {
    /// Whether the command reads or writes a file at a path the client names, or asks for the
    /// system password. Saving the show and changing the library do not count: there the engine
    /// knows the path.
    pub(crate) fn reaches_host(&self) -> bool {
        match self {
            Self::ShowOpen { .. }
            | Self::ShowSaveAs { .. }
            | Self::LibraryImportFile { .. }
            | Self::LibraryExportToFile { .. }
            | Self::DmxOutputAllowUsbAccess {}
            | Self::EffectImportFile { .. }
            | Self::EffectExportToFile { .. }
            | Self::FixtureTypeReadFileModes { .. }
            | Self::FixtureTypeImportFile { .. }
            | Self::FixtureTypeExportToFile { .. }
            | Self::StageImportFile { .. }
            | Self::StageExportToFile { .. } => true,
            Self::ShowNew {}
            | Self::ShowOpenDemo {}
            | Self::ShowSave {}
            | Self::SessionUndo {}
            | Self::SessionRedo {}
            | Self::SessionSetActiveProgram { .. }
            | Self::SessionSetActiveStage { .. }
            | Self::SessionSetTempoAtPlayhead { .. }
            | Self::SessionSetMeterAtPlayhead(_)
            | Self::LibraryList {}
            | Self::LibraryRead { .. }
            | Self::LibraryImportEffect { .. }
            | Self::LibraryImportFixtureType { .. }
            | Self::LibraryImportStage { .. }
            | Self::LibraryExportEffect { .. }
            | Self::LibraryExportFixtureType { .. }
            | Self::LibraryExportStage { .. }
            | Self::LibraryRename { .. }
            | Self::LibraryDelete { .. }
            | Self::LibraryDeleteBrokenFile { .. }
            | Self::LibraryCreateFolder { .. }
            | Self::LibraryRenameFolder { .. }
            | Self::LibraryUnpackFolder { .. }
            | Self::LibraryDeleteFolder { .. }
            | Self::LibraryMoveEntries { .. }
            | Self::PrefsPut(_)
            | Self::DmxOutputLookForArtNet { .. }
            | Self::FixtureTypeReadSourceOffers { .. }
            | Self::FixtureTypeAddFromSource { .. }
            | Self::FixturePatch { .. } => false,
        }
    }
}

/// Reads the op first, so an error in the body can name its place.
pub(super) fn read(op: String, body: Value) -> Result<Command, PersistenceError> {
    let op = Value::String(op);
    // The op alone tells whose command it is, so the body is read only once.
    let only_op = MapDeserializer::<_, serde_json::Error>::new([("op", &op)].into_iter());
    let of_the_session = matches!(
        from_deserializer::<ShowEdit, _>(only_op),
        Err(PersistenceError::Invalid { path, .. }) if path == "op"
    );
    let fields =
        MapDeserializer::<_, serde_json::Error>::new([("op", op), ("body", body)].into_iter());
    let read = if of_the_session {
        from_deserializer(fields).map(Command::Session)
    } else {
        from_deserializer(fields).map(|edit| Command::Edit(Box::new(edit)))
    };
    read.map_err(sentence_without_place)
}

pub(super) fn non_empty<'de, D: Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let text = String::deserialize(deserializer)?;
    if text.trim().is_empty() {
        Err(D::Error::custom("must not be empty"))
    } else {
        Ok(text)
    }
}

/// Drops the place from errors that are full sentences (`Universe 7 is listed twice.`), because
/// they already say what they are about. serde's own reasons keep it.
fn sentence_without_place(error: PersistenceError) -> PersistenceError {
    match error {
        PersistenceError::Invalid { message, .. } if message.ends_with('.') => {
            PersistenceError::Invalid {
                path: ".".to_string(),
                message,
            }
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Stage;
    use serde_json::json;

    #[test]
    fn a_refusal_written_as_a_sentence_stands_without_its_place_in_the_body() {
        let stage_with = |universes: Value| {
            let mut stage = serde_json::to_value(Stage::blank(Uuid::nil())).unwrap();
            stage["universes"] = universes;
            stage
        };
        let refused = [
            (
                "stage.put",
                stage_with(json!([0])),
                "Universe 0 is outside 1 to 65535.",
            ),
            (
                "stage.put",
                stage_with(json!([1, 7, 7])),
                "Universe 7 is listed twice.",
            ),
            (
                "session.undo",
                json!({"steps": 2}),
                "body.steps: unknown field `steps`",
            ),
        ];
        for (op, body, reason) in refused {
            let Err(error) = read(op.to_string(), body) else {
                panic!("{op} was read");
            };
            assert!(error.to_string().starts_with(reason), "{error}");
        }
    }
}
