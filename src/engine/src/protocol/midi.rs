use crate::midi::{MidiChannel, MidiInput};
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

/// The state of the MIDI input of the program control, the DAW or a controller.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum MidiInputStatus {
    Off,
    /// `received` counts the messages since the input was opened, so a client sees data arrive. It
    /// wraps around.
    Listening {
        received: u32,
    },
    /// Lumeton opens the input as soon as it appears.
    NotFound,
    /// Lumeton keeps trying.
    Error {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ControllerInputView {
    pub input: MidiInput,
    pub status: MidiInputStatus,
}

/// What the program control did with a message, for the Log. Only a program change has a
/// `channel`.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ProgramControlEvent {
    pub input: MidiInput,
    pub channel: Option<MidiChannel>,
    pub action: ProgramControlAction,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum ProgramControlAction {
    /// `midi_program` counts from 1.
    ProgramChange {
        midi_program: u8,
        program_id: Uuid,
    },
    /// The MIDI program lies past the end of the program list; nothing changed.
    NoProgramForMidiProgram {
        midi_program: u8,
        program_count: usize,
    },
    ProgramNotStarted {
        midi_program: u8,
        reason: String,
    },
    Start {
        program_id: Uuid,
    },
    /// The program went on from the playhead, which stood in `bar`.
    Continue {
        program_id: Uuid,
        bar: u32,
    },
    Stop {},
}
