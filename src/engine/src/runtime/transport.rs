use super::TempoMap;
use super::arrangement_beat::nearest_grid_beat;
use std::time::{Duration, Instant};

/// Where the playhead is, in seconds of the program. Seconds are the anchor because the audio never
/// moves: a tempo change lays the beats anew over the same audio ([`TempoMap`]). While playing, the
/// position comes from the system clock and the moment playback started, never from adding up
/// frames, so a late frame does not shift the light.
///
/// Perform clips count on a perform clock: the program beat without its jumps. A jump always goes
/// from one beat of the grid to another, so the two stay in step.
///
/// Only for the program's own tempo; with one from outside the
/// [`ExternalClock`](super::ExternalClock) counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Transport {
    Paused {
        seconds: f64,
        jumped_beats: f64,
    },
    Playing {
        since: Instant,
        seconds_then: f64,
        jump: Option<Jump>,
        /// Beats the program jumped before `since`.
        jumped_beats: f64,
    },
}

/// A seek while playing waits for the next beat and lands on a beat, so the light and the perform
/// clips stay in time with the music.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Jump {
    /// The program second at which the playhead leaves.
    pub from: f64,
    /// The program second where it lands.
    pub to: f64,
    pub from_beat: f64,
    pub to_beat: f64,
}

impl Jump {
    fn beats(&self) -> f64 {
        self.to_beat - self.from_beat
    }
}

impl Transport {
    pub(crate) const STOPPED: Self = Self::standing_at(0.0);
    /// A day: far longer than any show, and short enough that the beat stays finite at every tempo.
    pub(crate) const MAX_SEEK_SECONDS: f64 = 86_400.0;
    /// How late after a beat a launch or stop still counts for it.
    pub(crate) const LAUNCH_TOLERANCE_BEATS: f64 = 0.25;

    pub(crate) const fn standing_at(seconds: f64) -> Self {
        Self::Paused {
            seconds,
            jumped_beats: 0.0,
        }
    }

    /// The whole beats a playhead moves from `from` to `to`, as the perform clock counts them. The
    /// perform clock itself moves by at most half a beat, so the grid keeps its place against it.
    fn grid_beats_between(from: f64, to: f64, tempo_map: &TempoMap) -> f64 {
        let (from_bar, to_bar) = (tempo_map.bar_at(from), tempo_map.bar_at(to));
        let past = to_bar.past_grid_beat(to) - from_bar.past_grid_beat(from);
        to_bar.grid_beat_at_or_before(to) - from_bar.grid_beat_at_or_before(from) + past.round()
    }

    /// [`Transport::grid_beats_between`] for a jump of a DAW while playing. Its message comes a
    /// little beside the beat on which it jumps, and right before the end of a bar of 7/8 the short
    /// last beat would count as a whole one.
    pub(super) fn beats_jumped(from: f64, to: f64, tempo_map: &TempoMap) -> f64 {
        let nearest = nearest_grid_beat(from, tempo_map);
        let beside = (from - nearest).abs() < 0.125;
        Self::grid_beats_between(if beside { nearest } else { from }, to, tempo_map)
    }

    pub(crate) fn seconds_at(&self, now: Instant) -> f64 {
        match *self {
            Self::Paused { seconds, .. } => seconds,
            Self::Playing {
                since,
                seconds_then,
                jump,
                ..
            } => {
                let running = seconds_then + now.saturating_duration_since(since).as_secs_f64();
                match jump {
                    Some(jump) if running >= jump.from => jump.to + (running - jump.from),
                    _ => running,
                }
            }
        }
    }

    /// Where a waiting seek will land, in program seconds.
    pub(crate) fn pending_jump_at(&self, now: Instant) -> Option<f64> {
        let Self::Playing {
            since,
            seconds_then,
            jump: Some(jump),
            ..
        } = *self
        else {
            return None;
        };
        let running = seconds_then + now.saturating_duration_since(since).as_secs_f64();
        (running < jump.from).then_some(jump.to)
    }

    fn jumped_beats_at(&self, now: Instant) -> f64 {
        match *self {
            Self::Paused { jumped_beats, .. } => jumped_beats,
            Self::Playing {
                jump, jumped_beats, ..
            } => match jump {
                Some(jump) if self.pending_jump_at(now).is_none() => jumped_beats + jump.beats(),
                _ => jumped_beats,
            },
        }
    }

    /// In beats.
    pub(crate) fn perform_beat_at(&self, now: Instant, tempo_map: &TempoMap) -> f64 {
        tempo_map.beat_at(self.seconds_at(now)) - self.jumped_beats_at(now)
    }

    pub(crate) fn playing(&self) -> bool {
        matches!(self, Self::Playing { .. })
    }

    pub(crate) fn play(&mut self, now: Instant) {
        if self.playing() {
            return;
        }
        *self = Self::Playing {
            since: now,
            seconds_then: self.seconds_at(now),
            jump: None,
            jumped_beats: self.jumped_beats_at(now),
        };
    }

    pub(crate) fn pause(&mut self, now: Instant) {
        *self = Self::Paused {
            seconds: self.seconds_at(now),
            jumped_beats: self.jumped_beats_at(now),
        };
    }

    /// While paused, the playhead moves at once, and the perform clock by at most half a
    /// beat. While playing, it jumps on the next beat to the start of the beat that holds `beat`. A
    /// later seek replaces a waiting jump.
    pub(crate) fn seek(&mut self, beat: f64, tempo_map: &TempoMap, now: Instant) {
        let beat_now = tempo_map.beat_at(self.seconds_at(now));
        let from_beat = tempo_map.bar_at(beat_now).grid_beat_at_or_after(beat_now);
        let to_beat = tempo_map.bar_at(beat).grid_beat_at_or_before(beat);
        if self.playing() {
            self.jump(now, |_| Jump {
                from: tempo_map.seconds_at(from_beat),
                to: tempo_map.seconds_at(to_beat),
                from_beat,
                to_beat,
            });
        } else {
            self.go_to(beat, tempo_map, now);
        }
    }

    /// The playhead moves to `beat` at once, playing or not, and the perform clock by at most half a
    /// beat.
    pub(crate) fn go_to(&mut self, beat: f64, tempo_map: &TempoMap, now: Instant) {
        let beat_now = tempo_map.beat_at(self.seconds_at(now));
        let seconds = tempo_map.seconds_at(beat);
        if let Self::Paused { jumped_beats, .. } = *self {
            *self = Self::Paused {
                seconds,
                jumped_beats: jumped_beats + Self::grid_beats_between(beat_now, beat, tempo_map),
            };
            return;
        }
        let jumped = Self::beats_jumped(beat_now, beat, tempo_map);
        self.jump(now, |from| Jump {
            from,
            to: seconds,
            from_beat: beat - jumped,
            to_beat: beat,
        });
    }

    /// `jump` gets the program second at `now`. It replaces a waiting one.
    fn jump(&mut self, now: Instant, jump: impl FnOnce(f64) -> Jump) {
        let jumped_beats = self.jumped_beats_at(now);
        let landed = self.pending_jump_at(now).is_none();
        let Self::Playing {
            since,
            seconds_then,
            jump: before,
            ..
        } = *self
        else {
            return;
        };
        // It runs on from where it began, not from `now`: with `light ahead` below zero a frame is
        // for a moment before `now`.
        let (since, seconds_then) =
            before
                .filter(|_| landed)
                .map_or((since, seconds_then), |before| {
                    let until_landed = (before.from - seconds_then).max(0.0);
                    (since + Duration::from_secs_f64(until_landed), before.to)
                });
        let seconds_now = seconds_then + now.saturating_duration_since(since).as_secs_f64();
        *self = Self::Playing {
            since,
            seconds_then,
            jump: Some(jump(seconds_now)),
            jumped_beats,
        };
    }

    /// Moves the perform clock as close to `perform_beat` as the grid of the program allows,
    /// `past_beat` being how far that lay past a beat. When the program's tempo leads again after
    /// one from outside, the pads keep their place within half a beat.
    pub(crate) fn keep_perform_beat_near(
        &mut self,
        perform_beat: f64,
        past_beat: f64,
        tempo_map: &TempoMap,
        now: Instant,
    ) {
        let program_beat = tempo_map.beat_at(self.seconds_at(now));
        let program_past = tempo_map.bar_at(program_beat).past_grid_beat(program_beat);
        let moved = (program_past - past_beat) - (program_past - past_beat).round();
        let ahead = self.perform_beat_at(now, tempo_map) - (perform_beat + moved);
        match self {
            Self::Paused { jumped_beats, .. } | Self::Playing { jumped_beats, .. } => {
                *jumped_beats += ahead;
            }
        }
    }

    /// The seconds stay and the beats move. A waiting jump moves onto the new grid.
    pub(crate) fn follow_tempo(&mut self, tempo_map: &TempoMap, now: Instant) {
        let Self::Playing {
            jump: Some(jump), ..
        } = *self
        else {
            return;
        };
        let on_the_grid = |beat: f64, seconds: f64| {
            tempo_map.seconds_at(beat) == seconds
                && tempo_map.bar_at(beat).grid_beat_at_or_before(beat) == beat
        };
        let on_the_grid =
            on_the_grid(jump.from_beat, jump.from) && on_the_grid(jump.to_beat, jump.to);
        if on_the_grid || self.pending_jump_at(now).is_none() {
            return;
        }
        self.seek(jump.to_beat, tempo_map, now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Meter, MeterDenominator, MeterNumerator};
    use crate::value::Bpm;

    #[test]
    fn playing_derives_the_position_from_the_clock() {
        let start = Instant::now();
        let mut transport = Transport::STOPPED;
        assert_eq!(transport.seconds_at(start + Duration::from_secs(5)), 0.0);

        transport.play(start);
        assert_eq!(
            transport.seconds_at(start + Duration::from_millis(100)),
            0.1
        );
        assert_eq!(transport.seconds_at(start + Duration::from_secs(10)), 10.0);
    }

    #[test]
    fn pause_keeps_the_position_and_play_continues_from_it() {
        let start = Instant::now();
        let mut transport = Transport::STOPPED;
        transport.play(start);
        transport.pause(start + Duration::from_secs(1));
        assert_eq!(transport.seconds_at(start + Duration::from_secs(9)), 1.0);

        transport.play(start + Duration::from_secs(10));
        assert_eq!(transport.seconds_at(start + Duration::from_secs(11)), 2.0);
    }

    fn steady(bpm: f64) -> TempoMap {
        TempoMap::steady(Bpm::try_from(bpm).unwrap())
    }

    /// Beats and seconds read the same.
    fn one_beat_per_second() -> TempoMap {
        steady(60.0)
    }

    fn meter(numerator: i32, denominator: i32) -> Meter {
        Meter {
            numerator: MeterNumerator::try_from(numerator).unwrap(),
            denominator: MeterDenominator::try_from(denominator).unwrap(),
        }
    }

    #[test]
    fn a_seek_while_playing_waits_for_the_next_beat_and_lands_on_a_beat() {
        let at = |start: Instant, seconds: f64| start + Duration::from_secs_f64(seconds);
        // (map, second of the seek, beat sought, second the jump leaves, second it lands)
        for (map, seek_at, beat, leaves, lands) in [
            (one_beat_per_second(), 2.5, 16.7, 3.0, 16.0),
            // 120 bpm from beat 8 on, so beat 16 lies at 12 s.
            (
                TempoMap::at_60_bpm(&[(8.0, 120.0)], &[]),
                2.5,
                16.7,
                3.0,
                12.0,
            ),
            // 7/8 from beat 4 on: bars start at 4, 7.5, 11 and 14.5.
            (
                TempoMap::at_60_bpm(&[], &[(4.0, meter(7, 8))]),
                7.7,
                16.2,
                8.5,
                15.5,
            ),
        ] {
            let start = Instant::now();
            let mut transport = Transport::STOPPED;
            transport.play(start);
            transport.seek(beat, &map, at(start, seek_at));
            let waiting = at(start, leaves - 0.05);
            assert!((transport.seconds_at(waiting) - (leaves - 0.05)).abs() < 1e-9);
            assert_eq!(
                transport.pending_jump_at(waiting),
                Some(lands),
                "beat {beat}"
            );
            assert_eq!(
                transport.seconds_at(at(start, leaves)),
                lands,
                "beat {beat}"
            );
            assert_eq!(transport.pending_jump_at(at(start, leaves)), None);
            let before = transport.perform_beat_at(at(start, leaves - 0.001), &map);
            let after = transport.perform_beat_at(at(start, leaves), &map);
            assert!(
                (after - before).abs() < 0.01,
                "beat {beat}: {before} to {after}"
            );
        }
    }

    #[test]
    fn a_waiting_jump_moves_onto_the_beat_grid_of_a_new_tempo() {
        let start = Instant::now();
        let mut transport = Transport::STOPPED;
        transport.play(start);
        transport.seek(
            16.0,
            &one_beat_per_second(),
            start + Duration::from_millis(200),
        );
        // (new map, second the jump leaves now, second it lands)
        for (map, leaves, lands) in [
            // At 120 bpm the jump leaves at 0.5 s and lands on beat 16, which now lies at 8 s.
            (steady(120.0), 0.5, 8.0),
            // A tempo change at beat 8, between leaving and landing.
            (TempoMap::at_60_bpm(&[(8.0, 120.0)], &[]), 1.0, 12.0),
        ] {
            let mut moved = transport;
            moved.follow_tempo(&map, start + Duration::from_millis(300));
            let waiting = start + Duration::from_secs_f64(leaves - 0.05);
            assert!((moved.seconds_at(waiting) - (leaves - 0.05)).abs() < 1e-9);
            let landed = moved.seconds_at(start + Duration::from_secs_f64(leaves));
            assert_eq!(landed, lands, "leaves at {leaves}");
        }
    }

    #[test]
    fn a_later_seek_replaces_a_waiting_jump() {
        let start = Instant::now();
        let mut transport = Transport::STOPPED;
        transport.play(start);
        transport.seek(
            16.0,
            &one_beat_per_second(),
            start + Duration::from_millis(200),
        );
        transport.seek(
            8.0,
            &one_beat_per_second(),
            start + Duration::from_millis(400),
        );
        assert_eq!(
            transport.seconds_at(start + Duration::from_millis(1_500)),
            8.5
        );
    }

    #[test]
    fn the_perform_clock_runs_on_through_a_jump() {
        let start = Instant::now();
        let map = &one_beat_per_second();
        let mut transport = Transport::STOPPED;
        transport.play(start);
        transport.seek(16.0, map, start + Duration::from_millis(2_500));
        let at = |millis| start + Duration::from_millis(millis);
        assert_eq!(transport.perform_beat_at(at(2_900), map), 2.9);
        assert_eq!(transport.perform_beat_at(at(4_500), map), 4.5);
        transport.pause(at(5_000));
        transport.play(at(6_000));
        transport.seek(40.0, map, at(6_200));
        assert_eq!(transport.perform_beat_at(at(8_000), map), 7.0);
    }

    #[test]
    fn a_seek_while_paused_keeps_the_perform_clock_on_the_beat_grid() {
        let start = Instant::now();
        // (map, the beats sought one after the other, the perform clock after them)
        for (map, beats, perform_beat) in [
            (one_beat_per_second(), [4.0, 12.3], 0.3),
            // A bar starts at 7.5, so beat 7.7 lies 0.2 past a beat.
            (
                TempoMap::at_60_bpm(&[], &[(4.0, meter(7, 8))]),
                [4.0, 7.7],
                0.2,
            ),
        ] {
            let mut transport = Transport::STOPPED;
            for beat in beats {
                transport.seek(beat, &map, start);
            }
            let read = transport.perform_beat_at(start, &map);
            assert!((read - perform_beat).abs() < 1e-9, "{beats:?}: {read}");
        }
    }

    #[test]
    fn a_seek_while_paused_goes_to_the_exact_beat_at_once() {
        let start = Instant::now();
        let mut transport = Transport::STOPPED;
        transport.seek(16.7, &one_beat_per_second(), start);
        assert_eq!(transport.seconds_at(start), 16.7);
        assert_eq!(transport.pending_jump_at(start), None);
    }
}
