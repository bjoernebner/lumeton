use crate::midi::MidiInput;
use serde::Serialize;
use ts_rs::TS;

/// What became of the MIDI clock or the Link session that leads the tempo, for the Log. `bpm` is the
/// tempo Lumeton plays at now.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct OutsideTempoEvent {
    pub source: OutsideTempoSource,
    pub change: OutsideTempoChange,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum OutsideTempoSource {
    MidiClock { input: MidiInput },
    Link {},
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum OutsideTempoChange {
    Follows {
        bpm: f64,
    },
    /// No beat for two beats; Lumeton plays on at the last tempo.
    Stopped {
        bpm: f64,
    },
    /// `source_bpm` lies outside the tempos a program takes; Lumeton plays on at the last one it
    /// followed.
    OutsideRange {
        source_bpm: f64,
        bpm: f64,
    },
}
