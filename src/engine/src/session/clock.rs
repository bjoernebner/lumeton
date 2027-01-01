use crate::runtime::{BeatClock, TempoMap};
use crate::value::Bpm;
use std::time::Instant;

/// The time of the session: the clock and the tempo map of the program that plays. Every beat the
/// session reads comes from here.
pub(super) struct ProgramClock {
    beat_clock: BeatClock,
    tempo_map: TempoMap,
}

impl ProgramClock {
    /// At the start of the program, on its own tempo.
    pub(super) fn stopped(tempo_map: TempoMap) -> Self {
        Self {
            beat_clock: BeatClock::STOPPED,
            tempo_map,
        }
    }

    pub(super) fn beat_clock(&self) -> BeatClock {
        self.beat_clock
    }

    pub(super) fn tempo_map(&self) -> &TempoMap {
        &self.tempo_map
    }

    pub(super) fn set_tempo_map(&mut self, tempo_map: TempoMap) {
        self.tempo_map = tempo_map;
    }

    /// Returns whether it changed.
    pub(super) fn set(&mut self, beat_clock: BeatClock) -> bool {
        let changed = beat_clock != self.beat_clock;
        self.beat_clock = beat_clock;
        changed
    }

    pub(super) fn playing(&self) -> bool {
        self.beat_clock.playing()
    }

    /// The program second of the playhead.
    pub(super) fn seconds(&self, now: Instant) -> f64 {
        self.beat_clock.program_seconds_at(&self.tempo_map, now)
    }

    pub(super) fn playhead_beat(&self, now: Instant) -> f64 {
        self.beat_clock.program_beat_at(&self.tempo_map, now)
    }

    /// The tempo of the program there, also while another one leads.
    pub(super) fn playhead_bpm(&self, now: Instant) -> Bpm {
        self.tempo_map.bpm_at(self.playhead_beat(now))
    }

    /// The length of a whole bar in the meter at the playhead.
    pub(super) fn playhead_bar_beats(&self, now: Instant) -> f64 {
        self.tempo_map
            .meter_at(self.playhead_beat(now))
            .beats_per_bar()
    }

    pub(super) fn perform_beat(&self, now: Instant) -> f64 {
        self.beat_clock.perform_beat_at(&self.tempo_map, now)
    }

    /// The perform beat on which a launch or stop pressed at `now` takes effect.
    pub(super) fn launch_beat(&self, now: Instant) -> f64 {
        self.beat_clock.launch_beat_at(&self.tempo_map, now)
    }

    /// The beat in its bar, and the length of that bar.
    pub(super) fn beat_in_bar(&self, now: Instant) -> (f64, f64) {
        self.beat_clock.beat_in_bar_at(&self.tempo_map, now)
    }
}
