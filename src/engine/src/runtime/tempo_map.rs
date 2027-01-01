use crate::model::{Meter, MeterDenominator, MeterNumerator, Program, ProgramError};
use crate::value::Bpm;
use serde::Serialize;
use std::sync::Arc;
use ts_rs::TS;

/// A stretch of a program with one tempo and one meter, from one marker that sets either to the
/// next. A marker with a meter may cut its last bar short.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TempoMapSegment {
    /// In beats.
    pub beat: f64,
    /// The program second of `beat`.
    pub seconds: f64,
    /// The number of the bar that holds `beat`, from 1.
    pub bar: u32,
    /// The beat at which that bar starts. It lies before `beat` when a tempo changes inside a bar.
    pub bar_beat: f64,
    pub bpm: Bpm,
    pub meter_numerator: MeterNumerator,
    pub meter_denominator: MeterDenominator,
}

impl TempoMapSegment {
    pub(crate) fn meter(&self) -> Meter {
        Meter {
            numerator: self.meter_numerator,
            denominator: self.meter_denominator,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bar {
    /// From 1.
    pub number: u32,
    /// In beats.
    pub start: f64,
    /// In beats. Shorter than the meter if a marker cuts the bar.
    pub length: f64,
}

impl Bar {
    /// The beats of a bar count from its start, which may lie in the middle of a program beat.
    pub(crate) fn grid_beat_at_or_before(&self, beat: f64) -> f64 {
        self.start + (beat - self.start).floor()
    }

    /// At the latest the end of the bar.
    pub(crate) fn grid_beat_at_or_after(&self, beat: f64) -> f64 {
        (self.start + (beat - self.start).ceil()).min(self.start + self.length)
    }

    /// Less than one beat.
    pub(crate) fn past_grid_beat(&self, beat: f64) -> f64 {
        beat - self.grid_beat_at_or_before(beat)
    }
}

/// The tempo and meter of a program as segments. Every conversion between program seconds and
/// beats, and every question about bars, goes through it.
///
/// It is built once per compiled show. A lookup is a binary search and allocates nothing, and a
/// clone shares the segments.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TempoMap {
    /// Also answers for beats before the program start.
    start: TempoMapSegment,
    /// Sorted by beat.
    later: Arc<[TempoMapSegment]>,
}

impl TempoMap {
    /// Fails only without a complete start marker, which `Show::check` refuses.
    pub(crate) fn of(program: &Program) -> Result<Self, ProgramError> {
        let (bpm, meter) = program.start_values()?;
        let start = TempoMapSegment {
            beat: 0.0,
            seconds: 0.0,
            bar: 1,
            bar_beat: 0.0,
            bpm,
            meter_numerator: meter.numerator,
            meter_denominator: meter.denominator,
        };
        let markers = program.time_markers();
        let mut later = Vec::with_capacity(markers.len());
        let mut last = start;
        for marker in markers {
            // The program counts its bars; the map only stores them for a fast lookup.
            let (bar, bar_beat, meter) = program.bar_holding(marker.beat)?;
            last = TempoMapSegment {
                beat: marker.beat,
                seconds: last.seconds + last.bpm.seconds(marker.beat - last.beat),
                bar,
                bar_beat,
                bpm: marker.bpm.unwrap_or(last.bpm),
                meter_numerator: meter.numerator,
                meter_denominator: meter.denominator,
            };
            later.push(last);
        }
        Ok(Self {
            start,
            later: later.into(),
        })
    }

    /// Sorted by beat, the first at beat 0.
    pub(crate) fn segments(&self) -> impl Iterator<Item = &TempoMapSegment> {
        std::iter::once(&self.start).chain(self.later.iter())
    }

    /// The segment that holds `beat`, and the index in `later` of the one after it.
    fn segment_at_beat(&self, beat: f64) -> (&TempoMapSegment, usize) {
        let after = self.later.partition_point(|segment| segment.beat <= beat);
        let segment = after.checked_sub(1).and_then(|at| self.later.get(at));
        (segment.unwrap_or(&self.start), after)
    }

    fn segment_at_seconds(&self, seconds: f64) -> &TempoMapSegment {
        let after = self
            .later
            .partition_point(|segment| segment.seconds <= seconds);
        let segment = after.checked_sub(1).and_then(|at| self.later.get(at));
        segment.unwrap_or(&self.start)
    }

    pub(crate) fn beat_at(&self, seconds: f64) -> f64 {
        let segment = self.segment_at_seconds(seconds);
        segment.beat + segment.bpm.beats(seconds - segment.seconds)
    }

    /// The program second of `beat`. It never reads back as an earlier beat, so a playhead at the
    /// start of a clip shows that clip and not the one before.
    pub(crate) fn seconds_at(&self, beat: f64) -> f64 {
        let (segment, _) = self.segment_at_beat(beat);
        let seconds = segment.seconds + segment.bpm.seconds(beat - segment.beat);
        // Rounding misses the beat by a few steps of an f64 at most.
        std::iter::successors(Some(seconds), |seconds| Some(seconds.next_up()))
            .take(16)
            .find(|seconds| self.beat_at(*seconds) >= beat)
            .unwrap_or(seconds)
    }

    pub(crate) fn bpm_at(&self, beat: f64) -> Bpm {
        self.segment_at_beat(beat).0.bpm
    }

    pub(crate) fn meter_at(&self, beat: f64) -> Meter {
        self.segment_at_beat(beat).0.meter()
    }

    /// The last marker at or before `beat` that begins a bar.
    pub(crate) fn last_bar_marker(&self, beat: f64) -> f64 {
        let (_, after) = self.segment_at_beat(beat);
        self.later
            .iter()
            .take(after)
            .rev()
            .find(|segment| segment.bar_beat == segment.beat)
            .map_or(self.start.beat, |segment| segment.beat)
    }

    /// Before the program start there is only bar 1.
    pub(crate) fn bar_at(&self, beat: f64) -> Bar {
        let (segment, after) = self.segment_at_beat(beat);
        let bar_beats = segment.meter().beats_per_bar();
        let whole = ((beat - segment.bar_beat) / bar_beats).floor().max(0.0);
        let start = segment.bar_beat + whole * bar_beats;
        // A later segment that begins a bar of its own inside this one cuts it short.
        let cut = self
            .later
            .iter()
            .skip(after)
            .take_while(|later| later.beat < start + bar_beats)
            .find(|later| later.bar_beat == later.beat);
        Bar {
            number: segment.bar + whole as u32,
            start,
            length: cut.map_or(bar_beats, |later| later.beat - start),
        }
    }

    /// One tempo in 4/4.
    #[cfg(test)]
    pub(crate) fn steady(bpm: Bpm) -> Self {
        let mut program = Program::blank(uuid::Uuid::nil(), [], &mut uuid::Uuid::new_v4);
        program.markers[0].bpm = Some(bpm);
        Self::of(&program).unwrap()
    }

    /// The map of [`program_at_60_bpm`].
    #[cfg(test)]
    pub(crate) fn at_60_bpm(tempos: &[(f64, f64)], meters: &[(f64, Meter)]) -> Self {
        Self::of(&program_at_60_bpm(tempos, meters)).unwrap()
    }
}

/// A program at 60 bpm in 4/4, so beats and seconds are the same up to the first tempo change. The
/// markers are given as (beat, bpm) and (beat, meter), in any order.
#[cfg(test)]
pub(crate) fn program_at_60_bpm(tempos: &[(f64, f64)], meters: &[(f64, Meter)]) -> Program {
    use crate::model::Marker;
    let mut program = Program::blank(uuid::Uuid::nil(), [], &mut uuid::Uuid::new_v4);
    program.markers[0].bpm = Bpm::try_from(60.0).ok();
    let marker = |beat: f64| Marker {
        id: uuid::Uuid::new_v4(),
        beat,
        name: None,
        bpm: None,
        meter: None,
    };
    program
        .markers
        .extend(tempos.iter().map(|(beat, tempo)| Marker {
            bpm: Bpm::try_from(*tempo).ok(),
            ..marker(*beat)
        }));
    program
        .markers
        .extend(meters.iter().map(|(beat, meter)| Marker {
            meter: Some(*meter),
            ..marker(*beat)
        }));
    program
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Marker;
    use uuid::Uuid;

    fn bpm(value: f64) -> Bpm {
        Bpm::try_from(value).unwrap()
    }

    fn meter(numerator: i32, denominator: i32) -> Meter {
        Meter {
            numerator: MeterNumerator::try_from(numerator).unwrap(),
            denominator: MeterDenominator::try_from(denominator).unwrap(),
        }
    }

    /// Has an extra marker at beat 5 that only sets a name and begins no segment.
    fn map_of(tempos: &[(f64, f64)], meters: &[(f64, Meter)]) -> TempoMap {
        let mut program = program_at_60_bpm(tempos, meters);
        program.markers.push_back(Marker {
            id: Uuid::new_v4(),
            beat: 5.0,
            name: Some("Drop".into()),
            bpm: None,
            meter: None,
        });
        TempoMap::of(&program).unwrap()
    }

    /// 60 bpm, from beat 8 on 120, from beat 12 on 40; 3/4 from beat 10 to 16.
    fn changing() -> TempoMap {
        map_of(
            &[(12.0, 40.0), (8.0, 120.0)],
            &[(16.0, meter(4, 4)), (10.0, meter(3, 4))],
        )
    }

    #[test]
    fn one_tempo_reads_exactly_as_the_tempo_itself() {
        let tempo = bpm(123.71);
        let steady = TempoMap::steady(tempo);
        for seconds in [-1.5, 0.0, 0.1, 7.3, 1234.567] {
            assert_eq!(steady.beat_at(seconds), tempo.beats(seconds));
        }
        for beat in [-2.0, 0.0, 0.3, 17.25, 4000.0] {
            assert_eq!(steady.seconds_at(beat), tempo.seconds(beat));
        }
        assert_eq!(steady.segments().count(), 1);
    }

    #[test]
    fn the_second_of_a_beat_never_reads_back_as_an_earlier_beat() {
        for tempo in 60..=180 {
            let steady = TempoMap::steady(bpm(f64::from(tempo)));
            for beat in (0..400).map(f64::from) {
                let read = steady.beat_at(steady.seconds_at(beat));
                assert!(
                    read >= beat && read - beat < 1e-9,
                    "{tempo} bpm, beat {beat}: {read}"
                );
            }
        }
    }

    #[test]
    fn a_marker_with_a_tempo_moves_only_the_seconds_after_it() {
        let map = changing();
        // (beat, second)
        for (beat, seconds) in [
            // Before the program start the first tempo goes on backwards.
            (-1.0, -1.0),
            (0.0, 0.0),
            (7.5, 7.5),
            // Exactly on a change.
            (8.0, 8.0),
            (9.0, 8.5),
            (10.0, 9.0),
            (12.0, 10.0),
            (13.0, 11.5),
            (16.0, 16.0),
            (20.0, 22.0),
        ] {
            assert_eq!(map.seconds_at(beat), seconds, "beat {beat}");
            assert_eq!(map.beat_at(seconds), beat, "second {seconds}");
        }
        // (beat, tempo)
        for (beat, tempo) in [(7.99, 60.0), (8.0, 120.0), (11.9, 120.0), (12.0, 40.0)] {
            assert_eq!(map.bpm_at(beat).value(), tempo, "beat {beat}");
        }
    }

    #[test]
    fn a_marker_with_a_meter_starts_a_new_bar_and_cuts_the_bar_before_it_short() {
        let map = changing();
        // Bar 3 runs from 8 to 10, where 3/4 begins; bars 4 and 5 have 3 beats; 4/4 again from 16
        // on. (beat, number, start and length of its bar)
        for (beat, number, start, length) in [
            (-3.0, 1, 0.0, 4.0),
            (0.0, 1, 0.0, 4.0),
            (3.99, 1, 0.0, 4.0),
            (4.0, 2, 4.0, 4.0),
            (8.0, 3, 8.0, 2.0),
            (9.5, 3, 8.0, 2.0),
            (10.0, 4, 10.0, 3.0),
            // The tempo change at 12 lies inside bar 4.
            (12.0, 4, 10.0, 3.0),
            (12.5, 4, 10.0, 3.0),
            (13.0, 5, 13.0, 3.0),
            (16.0, 6, 16.0, 4.0),
            (27.0, 8, 24.0, 4.0),
        ] {
            let bar = map.bar_at(beat);
            assert_eq!(
                (bar.number, bar.start, bar.length),
                (number, start, length),
                "beat {beat}"
            );
        }
        assert_eq!(map.meter_at(9.9), meter(4, 4));
        assert_eq!(map.meter_at(10.0), meter(3, 4));
        // A meter never moves anything in time.
        assert_eq!(
            map.seconds_at(20.0),
            map_of(&[(12.0, 40.0), (8.0, 120.0)], &[]).seconds_at(20.0)
        );
    }

    #[test]
    fn a_bar_holds_the_beats_of_its_meter_in_quarter_notes() {
        // (map, beat, number, start and length of its bar)
        for (map, beat, number, start, length) in [
            (map_of(&[], &[(8.0, meter(7, 8))]), 12.0, 4, 11.5, 3.5),
            // A meter in the middle of a beat cuts the bar there.
            (map_of(&[], &[(6.5, meter(3, 4))]), 5.0, 2, 4.0, 2.5),
            (map_of(&[], &[(6.5, meter(3, 4))]), 9.5, 4, 9.5, 3.0),
            // A tempo change between the beat and the marker that cuts the bar.
            (
                map_of(&[(5.0, 120.0)], &[(6.0, meter(4, 4))]),
                4.5,
                2,
                4.0,
                2.0,
            ),
        ] {
            let bar = map.bar_at(beat);
            assert_eq!(
                (bar.number, bar.start, bar.length),
                (number, start, length),
                "beat {beat}"
            );
        }
    }

    #[test]
    fn the_beats_of_a_bar_count_from_its_start() {
        // 7/8 from beat 4 on: bars start at 4, 7.5 and 11. A meter at 13.5 cuts the last one.
        let map = map_of(&[], &[(4.0, meter(7, 8)), (13.5, meter(4, 4))]);
        // (beat, the grid beat at or before it, the one at or after it)
        for (beat, before, after) in [
            (2.4, 2.0, 3.0),
            (4.0, 4.0, 4.0),
            (7.2, 7.0, 7.5),
            (7.5, 7.5, 7.5),
            (7.7, 7.5, 8.5),
            (10.6, 10.5, 11.0),
            (13.2, 13.0, 13.5),
        ] {
            let bar = map.bar_at(beat);
            assert_eq!(bar.grid_beat_at_or_before(beat), before, "beat {beat}");
            assert_eq!(bar.grid_beat_at_or_after(beat), after, "beat {beat}");
        }
    }

    #[test]
    fn the_segments_name_beat_second_bar_tempo_and_meter_where_each_begins() {
        let segments: Vec<_> = changing()
            .segments()
            .map(|segment| {
                (
                    segment.beat,
                    segment.seconds,
                    segment.bar,
                    segment.bar_beat,
                    segment.bpm.value(),
                    segment.meter(),
                )
            })
            .collect();
        assert_eq!(
            segments,
            [
                (0.0, 0.0, 1, 0.0, 60.0, meter(4, 4)),
                (8.0, 8.0, 3, 8.0, 120.0, meter(4, 4)),
                (10.0, 9.0, 4, 10.0, 120.0, meter(3, 4)),
                // A tempo change inside a bar, which started at beat 10.
                (12.0, 10.0, 4, 10.0, 40.0, meter(3, 4)),
                (16.0, 16.0, 6, 16.0, 40.0, meter(4, 4)),
            ]
        );
    }
}
