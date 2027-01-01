//! What the host tells the engine about an Ableton Link session.

use std::time::Instant;

/// A beat of the Link session. `bpm` is its tempo, unchecked: a program may not take it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LinkBeat {
    pub at: Instant,
    pub bpm: f64,
    /// Whole beats since the start of its bar.
    pub beat_in_bar: f64,
    /// The length of that bar. After a change of the meter one more beat may come in the old one.
    pub bar_beats: f64,
    /// How far Link is past a whole beat of its own count, less than one beat. In 7/8 every second
    /// bar begins on a half.
    pub past_whole: f64,
}
