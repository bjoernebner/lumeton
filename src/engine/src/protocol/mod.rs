//! Messages between the engine and its clients, as JSON over WebSocket. Clients send commands,
//! which are answered with an ack and can be undone, and console messages. The engine sends the
//! show, live frames and the replies.

mod command;
mod console;
mod host_devices;
mod message;
mod midi;
mod outside_tempo;

use crate::persistence::{PersistenceError, read_versioned};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use uuid::Uuid;

pub(crate) const FORMAT_VERSION: u64 = 1;

pub(crate) use command::{Command, NewFixture, NewFixtureAddress, SessionCommand};
pub use console::ConsoleMessage;
pub(crate) use console::ConsoleRole;
pub use host_devices::{ArtNetPortView, DmxOutputStatus, DmxOutputView, HostDevices};
pub use message::{
    LiveBlind, LiveMessage, ServerMessage, SessionState, ShowMessage, SourceFileState, encode,
};
pub use midi::{ControllerInputView, MidiInputStatus, ProgramControlAction, ProgramControlEvent};
pub use outside_tempo::{OutsideTempoChange, OutsideTempoEvent, OutsideTempoSource};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct Ack {
    pub request_id: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub error: Option<String>,
    /// A side effect for the status bar, e.g. how many clips went with a removed group.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub message: Option<String>,
    /// What the command left out and why, one line each for the Log.
    pub log: Vec<String>,
    /// The id of the entry that the command made in the library. It follows from the free file
    /// name, so only the engine knows it.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub library_entry_id: Option<Uuid>,
}

impl Ack {
    pub(crate) fn rejected(request_id: String, error: impl Into<String>) -> Self {
        Self {
            request_id,
            ok: false,
            error: Some(error.into()),
            message: None,
            log: Vec::new(),
            library_entry_id: None,
        }
    }
}

pub(crate) enum ClientMessage {
    Command {
        request_id: String,
        /// Kept for the text of a rejection.
        op: String,
        command: Command,
        /// Part of a drag: it plays at once and enters the history when the gesture ends.
        gesture: bool,
    },
    Console(ConsoleMessage),
}

#[derive(Debug)]
pub(crate) enum Unreadable {
    /// Nothing of the message is known, so the answer cannot name it.
    Message(PersistenceError),
    Command {
        request_id: String,
        error: PersistenceError,
    },
}

/// A message as it stands on the wire. The body is read in a second pass, so a command with a bad
/// body still gets an ack for its request id.
#[derive(Deserialize)]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
enum WireMessage {
    Command {
        #[serde(deserialize_with = "command::non_empty")]
        request_id: String,
        op: String,
        body: serde_json::Value,
        #[serde(default)]
        gesture: bool,
    },
    Console {
        body: ConsoleMessage,
    },
}

pub(crate) fn parse(text: &str) -> Result<ClientMessage, Unreadable> {
    match read_versioned(text, FORMAT_VERSION).map_err(Unreadable::Message)? {
        WireMessage::Command {
            request_id,
            op,
            body,
            gesture,
        } => match command::read(op.clone(), body) {
            Ok(command) => Ok(ClientMessage::Command {
                request_id,
                op,
                command,
                gesture,
            }),
            Err(error) => Err(Unreadable::Command { request_id, error }),
        },
        WireMessage::Console { body } => Ok(ClientMessage::Console(body)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ShowEdit;
    use crate::runtime::{EFFECT_PREVIEW_COLUMNS, MOTION_PREVIEW_COLUMNS};
    use std::collections::BTreeMap;
    use ts_rs::{Config, TS, TypeVisitor};

    const WIRE_TYPES: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ui/src/protocol/wireTypes.ts"
    );
    const STORY_CATALOG: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../ui/.storybook/engineCatalog.ts"
    );

    /// The TypeScript declaration of every type a message reaches, by name. Two Rust types with one
    /// name but different declarations fail the test instead of silently sharing one.
    struct Declarations {
        config: Config,
        by_name: BTreeMap<String, String>,
    }

    impl TypeVisitor for Declarations {
        fn visit<T: TS + 'static + ?Sized>(&mut self) {
            // Primitives, strings and lists have no declaration of their own.
            if T::output_path().is_none() {
                return;
            }
            let name = T::ident(&self.config);
            let docs = T::docs().unwrap_or_default();
            let declaration = format!("{docs}export {}", T::decl(&self.config));
            if let Some(known) = self.by_name.get(&name) {
                assert_eq!(
                    *known, declaration,
                    "two Rust types are called `{name}` on the wire"
                );
                return;
            }
            self.by_name.insert(name, declaration);
            T::visit_dependencies(self);
        }
    }

    fn wire_types() -> String {
        let mut declarations = Declarations {
            config: Config::new().with_large_int("number"),
            by_name: BTreeMap::new(),
        };
        declarations.visit::<ServerMessage<'static>>();
        declarations.visit::<ShowEdit>();
        declarations.visit::<SessionCommand>();
        declarations.visit::<ConsoleMessage>();
        // The UI gives all forms of a preview the same cell size, so it needs the line lengths,
        // which the view of a point does not tell.
        let mut text = format!(
            "// Generated from the engine's Rust types by `cargo test -p lumeton-engine`. Do not edit.\n\n\
             export const FORMAT_VERSION = {FORMAT_VERSION};\n\
             export const EFFECT_PREVIEW_COLUMNS = {EFFECT_PREVIEW_COLUMNS};\n\
             export const MOTION_PREVIEW_COLUMNS = {MOTION_PREVIEW_COLUMNS};\n"
        );
        for declaration in declarations.by_name.values() {
            text.push('\n');
            text.push_str(declaration);
            text.push('\n');
        }
        text
    }

    /// The engine's catalog as a TypeScript constant, for the stories.
    fn story_catalog() -> String {
        let ServerMessage::Catalog(catalog) = ServerMessage::catalog() else {
            panic!("ServerMessage::catalog() is not a catalog message");
        };
        let json = serde_json::to_string_pretty(&catalog).unwrap();
        format!(
            "// Generated from the engine's catalog by `cargo test -p lumeton-engine`. Do not edit.\n\n\
             import type {{ Catalog }} from '../src/protocol/wireTypes';\n\n\
             export const ENGINE_CATALOG: Catalog = {json};\n"
        )
    }

    fn rewrite_if_stale(path: &str, expected: &str) -> bool {
        let current = std::fs::read_to_string(path).unwrap_or_default();
        if current == expected {
            return false;
        }
        std::fs::write(path, expected).unwrap();
        true
    }

    /// Generates the wire types and the story catalog. Stale files fail the test once.
    #[test]
    fn the_ui_wire_types_and_story_catalog_match_the_engine() {
        let mut stale = Vec::new();
        for (path, expected) in [(WIRE_TYPES, wire_types()), (STORY_CATALOG, story_catalog())] {
            if rewrite_if_stale(path, &expected) {
                stale.push(path);
            }
        }
        assert!(
            stale.is_empty(),
            "{stale:?} were out of date and have been rewritten; review them and run again"
        );
    }
}
