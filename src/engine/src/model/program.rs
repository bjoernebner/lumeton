use crate::model::NewId;
use crate::model::track::Track;
use crate::value::Bpm;
use imbl::Vector;
use serde::{Deserialize, Serialize};
use strum::VariantArray;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(try_from = "i32", into = "i32")]
#[ts(as = "i32")]
pub struct MeterNumerator {
    count: i32,
}

impl MeterNumerator {
    pub const FOUR: Self = Self { count: 4 };
    pub const MIN: i32 = 1;
    /// Longer odd bars are written as several short ones.
    pub const MAX: i32 = 99;

    pub fn count(self) -> i32 {
        self.count
    }
}

impl TryFrom<i32> for MeterNumerator {
    type Error = &'static str;

    fn try_from(count: i32) -> Result<Self, &'static str> {
        if !(Self::MIN..=Self::MAX).contains(&count) {
            return Err("meter numerator is not between 1 and 99");
        }
        Ok(Self { count })
    }
}

impl From<MeterNumerator> for i32 {
    fn from(numerator: MeterNumerator) -> Self {
        numerator.count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, VariantArray, TS)]
#[serde(try_from = "i32", into = "i32")]
#[ts(as = "i32")]
pub enum MeterDenominator {
    One,
    Two,
    Four,
    Eight,
    Sixteen,
}

impl MeterDenominator {
    pub fn value(self) -> i32 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
            Self::Eight => 8,
            Self::Sixteen => 16,
        }
    }
}

impl TryFrom<i32> for MeterDenominator {
    type Error = &'static str;

    fn try_from(value: i32) -> Result<Self, &'static str> {
        match value {
            1 => Ok(Self::One),
            2 => Ok(Self::Two),
            4 => Ok(Self::Four),
            8 => Ok(Self::Eight),
            16 => Ok(Self::Sixteen),
            _ => Err("meter denominator is not 1, 2, 4, 8 or 16"),
        }
    }
}

impl From<MeterDenominator> for i32 {
    fn from(denominator: MeterDenominator) -> Self {
        denominator.value()
    }
}

/// What a program accepts, published in the catalog for the UI.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProgramRules {
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub min_meter_numerator: i32,
    pub max_meter_numerator: i32,
    pub meter_denominators: Vec<i32>,
    pub max_tracks: u32,
    pub max_perform_rows: u32,
}

impl ProgramRules {
    pub(crate) fn allowed() -> Self {
        Self {
            min_bpm: Bpm::MIN,
            max_bpm: Bpm::MAX,
            min_meter_numerator: MeterNumerator::MIN,
            max_meter_numerator: MeterNumerator::MAX,
            meter_denominators: MeterDenominator::VARIANTS
                .iter()
                .map(|denominator| denominator.value())
                .collect(),
            max_tracks: Program::MAX_TRACKS as u32,
            max_perform_rows: Track::MAX_PERFORM_ROWS as u32,
        }
    }
}

/// A meter lays the bar grid and never moves anything in time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Meter {
    pub numerator: MeterNumerator,
    pub denominator: MeterDenominator,
}

impl Meter {
    /// A beat is a quarter note, so 6/8 has 3.
    pub(crate) fn beats_per_bar(self) -> f64 {
        f64::from(self.numerator.count()) * 4.0 / f64::from(self.denominator.value())
    }
}

/// A place in the program. Its name, tempo and meter each hold until the next marker that sets the
/// same thing; it sets at least one of them. After a tempo change clips stay on their beats and the
/// audio on its seconds. A meter always starts a new bar, even if that cuts the bar before it
/// short.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Marker {
    pub id: Uuid,
    pub beat: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub bpm: Option<Bpm>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub meter: Option<Meter>,
}

impl Marker {
    /// Whether it sets a tempo or a meter.
    fn sets_time(&self) -> bool {
        self.bpm.is_some() || self.meter.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ProgramError {
    #[error("The marker {0} is listed twice.")]
    MarkerTwice(Uuid),
    #[error("The beat of the marker {0} is not a finite number.")]
    BeatNotFinite(Uuid),
    #[error("The marker {0} lies before the start of the program.")]
    MarkerBeforeProgramStart(Uuid),
    #[error("The program has no marker at its start, 1.1.1, to carry its tempo and meter.")]
    NoStartMarker,
    #[error("The marker {0} at the start of the program sets no tempo; it always carries one.")]
    StartMarkerWithoutTempo(Uuid),
    #[error("The marker {0} at the start of the program sets no meter; it always carries one.")]
    StartMarkerWithoutMeter(Uuid),
    #[error("The name of the marker {0} is empty; a marker without a name leaves it out.")]
    EmptyName(Uuid),
    #[error("The marker {id} at {at} sets neither a name nor a tempo nor a meter.")]
    MarkerSetsNothing { id: Uuid, at: BarPosition },
    #[error("{at} already holds the marker {first}; the marker {second} cannot lie there too.")]
    SameBeat {
        first: Uuid,
        second: Uuid,
        at: BarPosition,
    },
}

/// A place as the time display shows it: bar, beat and quarter of the beat, each from 1 (`22.1.1`).
/// A beat is a quarter note.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarPosition {
    pub bar: u32,
    pub beat: u32,
    pub quarter: u32,
}

impl std::fmt::Display for BarPosition {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}.{}.{}", self.bar, self.beat, self.quarter)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Program {
    pub id: Uuid,
    pub name: String,
    /// At most one per beat, in the order given. The one at beat 0 is the start marker, which
    /// always sets tempo and meter.
    #[ts(as = "Vec<Marker>")]
    pub markers: Vector<Marker>,
    /// One per group, in the order of the groups.
    #[ts(as = "Vec<Track>")]
    pub tracks: Vector<Track>,
    pub audio_path: Option<String>,
    pub audio_offset_ms: i64,
    /// One per perform row from the top, `null` for a row without a name. The list ends with a
    /// name.
    #[ts(as = "Vec<Option<String>>")]
    pub cue_names: Vector<Option<String>>,
}

impl Program {
    /// Lets the frame thread keep the FX Chain of a program in a fixed buffer. Every group is a
    /// track, so this also limits the groups.
    pub(crate) const MAX_TRACKS: usize = 64;

    /// A program with an empty track per group and a start marker at 120 bpm in 4/4.
    pub(crate) fn blank(
        id: Uuid,
        group_ids: impl IntoIterator<Item = Uuid>,
        new_id: NewId,
    ) -> Self {
        let start = Marker {
            id: new_id(),
            beat: 0.0,
            name: None,
            bpm: Some(Bpm::default()),
            meter: Some(Meter {
                numerator: MeterNumerator::FOUR,
                denominator: MeterDenominator::Four,
            }),
        };
        Self {
            id,
            name: "Program".to_string(),
            markers: [start].into(),
            tracks: group_ids
                .into_iter()
                .map(|group_id| Track::empty(new_id(), group_id))
                .collect(),
            audio_path: None,
            audio_offset_ms: 0,
            cue_names: Vector::new(),
        }
    }

    /// As far as a track has a perform clip or a cue has a name.
    pub(crate) fn perform_rows(&self) -> usize {
        let clips = self.tracks.iter().map(|track| track.perform_clips.len());
        clips.fold(self.cue_names.len(), usize::max)
    }

    /// The tempo and meter of the start marker.
    pub(crate) fn start_values(&self) -> Result<(Bpm, Meter), ProgramError> {
        let start = self
            .markers
            .iter()
            .find(|marker| marker.beat == 0.0)
            .ok_or(ProgramError::NoStartMarker)?;
        let bpm = start
            .bpm
            .ok_or(ProgramError::StartMarkerWithoutTempo(start.id))?;
        let meter = start
            .meter
            .ok_or(ProgramError::StartMarkerWithoutMeter(start.id))?;
        Ok((bpm, meter))
    }

    /// The markers after the start that set a tempo or a meter, sorted by beat.
    pub(crate) fn time_markers(&self) -> Vec<&Marker> {
        let mut later: Vec<&Marker> = self
            .markers
            .iter()
            .filter(|marker| marker.beat > 0.0 && marker.sets_time())
            .collect();
        later.sort_by(|left, right| left.beat.total_cmp(&right.beat));
        later
    }

    /// The bar that holds `beat`: its number from 1, the beat it starts at, and its meter. A bar
    /// that a marker cuts short counts too.
    pub(crate) fn bar_holding(&self, beat: f64) -> Result<(u32, f64, Meter), ProgramError> {
        let (_, start_meter) = self.start_values()?;
        let (mut bar, mut start, mut meter) = (1u32, 0.0, start_meter);
        let meters = self
            .time_markers()
            .into_iter()
            .filter(|marker| marker.beat <= beat)
            .filter_map(|marker| Some((marker.beat, marker.meter?)));
        for (at, marker_meter) in meters {
            // `as` saturates, so a marker at an absurd beat does not overflow.
            bar = bar.saturating_add(((at - start) / meter.beats_per_bar()).ceil() as u32);
            start = at;
            meter = marker_meter;
        }
        let whole = ((beat - start) / meter.beats_per_bar()).floor().max(0.0);
        Ok((
            bar.saturating_add(whole as u32),
            start + whole * meter.beats_per_bar(),
            meter,
        ))
    }

    pub(crate) fn bar_position(&self, beat: f64) -> Result<BarPosition, ProgramError> {
        let (bar, start, _) = self.bar_holding(beat)?;
        let in_bar = (beat - start).max(0.0);
        Ok(BarPosition {
            bar,
            beat: in_bar.floor() as u32 + 1,
            quarter: (in_bar.fract() * 4.0).floor() as u32 + 1,
        })
    }

    /// Every marker sets something and has its own id and beat, and the start marker sets tempo and
    /// meter.
    pub(crate) fn check_markers(&self) -> Result<(), ProgramError> {
        let mut by_beat: Vec<(Uuid, f64)> = Vec::with_capacity(self.markers.len());
        for marker in &self.markers {
            let id = marker.id;
            if !marker.beat.is_finite() {
                return Err(ProgramError::BeatNotFinite(id));
            }
            if by_beat.iter().any(|(earlier, _)| *earlier == id) {
                return Err(ProgramError::MarkerTwice(id));
            }
            if marker.beat < 0.0 {
                return Err(ProgramError::MarkerBeforeProgramStart(id));
            }
            if marker
                .name
                .as_ref()
                .is_some_and(|name| name.trim().is_empty())
            {
                return Err(ProgramError::EmptyName(id));
            }
            by_beat.push((id, marker.beat));
        }
        self.start_values()?;
        let sets_nothing = |marker: &&Marker| marker.name.is_none() && !marker.sets_time();
        if let Some(empty) = self.markers.iter().find(sets_nothing) {
            return Err(ProgramError::MarkerSetsNothing {
                id: empty.id,
                at: self.bar_position(empty.beat)?,
            });
        }
        // A stable sort, so of two on one beat the error names the first one first.
        by_beat.sort_by(|left, right| left.1.total_cmp(&right.1));
        for pair in by_beat.windows(2) {
            if let [(first, beat), (second, same)] = pair
                && beat == same
            {
                return Err(ProgramError::SameBeat {
                    first: *first,
                    second: *second,
                    at: self.bar_position(*beat)?,
                });
            }
        }
        Ok(())
    }

    /// Changes the last marker at or before `beat` that sets a tempo.
    pub(crate) fn set_tempo_at(&mut self, beat: f64, bpm: Bpm) -> Result<(), ProgramError> {
        let holding = self.marker_holding(beat, |marker| marker.bpm.is_some())?;
        holding.bpm = Some(bpm);
        Ok(())
    }

    /// Changes the last marker at or before `beat` that sets a meter.
    pub(crate) fn set_meter_at(&mut self, beat: f64, meter: Meter) -> Result<(), ProgramError> {
        let holding = self.marker_holding(beat, |marker| marker.meter.is_some())?;
        holding.meter = Some(meter);
        Ok(())
    }

    /// The last marker at or before `beat` that `sets` a value.
    fn marker_holding(
        &mut self,
        beat: f64,
        sets: impl Fn(&Marker) -> bool,
    ) -> Result<&mut Marker, ProgramError> {
        let up_to = beat.max(0.0);
        self.markers
            .iter_mut()
            .filter(|marker| marker.beat <= up_to && sets(marker))
            .max_by(|left, right| left.beat.total_cmp(&right.beat))
            .ok_or(ProgramError::NoStartMarker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: Uuid = Uuid::from_u128(1);
    const FIRST: Uuid = Uuid::from_u128(2);
    const SECOND: Uuid = Uuid::from_u128(3);

    fn bpm(value: f64) -> Bpm {
        Bpm::try_from(value).unwrap()
    }

    fn meter(numerator: i32, denominator: i32) -> Meter {
        Meter {
            numerator: MeterNumerator::try_from(numerator).unwrap(),
            denominator: MeterDenominator::try_from(denominator).unwrap(),
        }
    }

    /// Sets nothing.
    fn marker(id: Uuid, beat: f64) -> Marker {
        Marker {
            id,
            beat,
            name: None,
            bpm: None,
            meter: None,
        }
    }

    fn named(id: Uuid, beat: f64, name: &str) -> Marker {
        Marker {
            name: Some(name.to_string()),
            ..marker(id, beat)
        }
    }

    fn with_meter(id: Uuid, beat: f64, meter: Meter) -> Marker {
        Marker {
            meter: Some(meter),
            ..marker(id, beat)
        }
    }

    /// 120 bpm in 4/4 with `later` after the start marker.
    fn program_with(later: &[Marker]) -> Program {
        let mut program = Program::blank(Uuid::from_u128(9), [], &mut Uuid::new_v4);
        program.markers[0].id = START;
        program.markers.extend(later.iter().cloned());
        program
    }

    /// A change of the start marker.
    type Change = fn(&mut Program);

    #[test]
    fn a_marker_sets_something_on_a_beat_of_its_own_and_the_start_marker_sets_tempo_and_meter() {
        let mut allowed = program_with(&[
            named(FIRST, 16.0, "Drop"),
            Marker {
                bpm: Some(bpm(90.0)),
                ..marker(SECOND, 17.25)
            },
        ]);
        allowed.markers[0].name = Some("Intro".to_string());
        assert_eq!(allowed.check_markers(), Ok(()));
        let without_start: Change = |program| program.markers[0].beat = 4.0;
        let start_without_tempo: Change = |program| program.markers[0].bpm = None;
        let start_without_meter: Change = |program| program.markers[0].meter = None;
        let leave: Change = |_| {};
        let at_bar_5 = BarPosition {
            bar: 5,
            beat: 1,
            quarter: 1,
        };
        // (the markers after the start, a change of the start marker, the expected error)
        let refused: [(Vec<Marker>, Change, ProgramError); 10] = [
            (
                vec![named(FIRST, 16.0, "A"), named(SECOND, 16.0, "B")],
                leave,
                ProgramError::SameBeat {
                    first: FIRST,
                    second: SECOND,
                    at: at_bar_5,
                },
            ),
            (
                vec![named(FIRST, 0.0, "A")],
                leave,
                ProgramError::SameBeat {
                    first: START,
                    second: FIRST,
                    at: BarPosition {
                        bar: 1,
                        beat: 1,
                        quarter: 1,
                    },
                },
            ),
            (
                vec![marker(FIRST, 16.0)],
                leave,
                ProgramError::MarkerSetsNothing {
                    id: FIRST,
                    at: at_bar_5,
                },
            ),
            (
                vec![named(FIRST, 4.0, " ")],
                leave,
                ProgramError::EmptyName(FIRST),
            ),
            (
                vec![named(FIRST, -1.0, "A")],
                leave,
                ProgramError::MarkerBeforeProgramStart(FIRST),
            ),
            (
                vec![named(FIRST, f64::NAN, "A")],
                leave,
                ProgramError::BeatNotFinite(FIRST),
            ),
            (
                vec![named(FIRST, 4.0, "A"), named(FIRST, 8.0, "B")],
                leave,
                ProgramError::MarkerTwice(FIRST),
            ),
            (vec![], without_start, ProgramError::NoStartMarker),
            (
                vec![],
                start_without_tempo,
                ProgramError::StartMarkerWithoutTempo(START),
            ),
            (
                vec![],
                start_without_meter,
                ProgramError::StartMarkerWithoutMeter(START),
            ),
        ];
        for (later, change, error) in refused {
            let mut program = program_with(&later);
            change(&mut program);
            assert_eq!(program.check_markers(), Err(error));
        }
    }

    #[test]
    fn a_rejection_names_the_place_as_bar_beat_and_quarter_of_the_program() {
        // 4/4, from beat 6 on 3/4: bar 2 is cut short, bar 3 starts at beat 6, bar 4 at beat 9.
        let mut program = program_with(&[with_meter(FIRST, 6.0, meter(3, 4))]);
        // (beat, where it lies)
        for (beat, at) in [
            (0.0, "1.1.1"),
            (5.0, "2.2.1"),
            (6.0, "3.1.1"),
            (10.75, "4.2.4"),
        ] {
            assert_eq!(
                program.bar_position(beat).unwrap().to_string(),
                at,
                "beat {beat}"
            );
        }
        program.markers.extend([
            named(SECOND, 10.75, "A"),
            named(Uuid::from_u128(4), 10.75, "B"),
        ]);
        assert_eq!(
            program.check_markers().unwrap_err().to_string(),
            format!(
                "4.2.4 already holds the marker {SECOND}; the marker {} cannot lie there too.",
                Uuid::from_u128(4)
            )
        );
    }

    #[test]
    fn a_value_set_at_a_beat_goes_to_the_last_marker_that_sets_it_at_least_the_start_marker() {
        let tempo_at = |id, beat| Marker {
            bpm: Some(bpm(90.0)),
            ..marker(id, beat)
        };
        // The list keeps the order given.
        let mut program = program_with(&[
            tempo_at(SECOND, 32.0),
            tempo_at(FIRST, 16.0),
            named(Uuid::from_u128(4), 20.0, "Drop"),
        ]);
        // (beat, new tempo, the tempos of all three markers afterwards)
        for (beat, set, tempos) in [
            (15.9, 100.0, [100.0, 90.0, 90.0]),
            (16.0, 110.0, [100.0, 110.0, 90.0]),
            (25.0, 120.0, [100.0, 120.0, 90.0]),
            (40.0, 130.0, [100.0, 120.0, 130.0]),
        ] {
            program.set_tempo_at(beat, bpm(set)).unwrap();
            let held = [0, 2, 1].map(|at| program.markers[at].bpm.unwrap().value());
            assert_eq!(held, tempos, "beat {beat}");
        }
        // No later marker sets a meter, so the start marker takes it.
        program.set_meter_at(40.0, meter(7, 8)).unwrap();
        assert_eq!(program.start_values().unwrap().1, meter(7, 8));
        assert!(
            program
                .markers
                .iter()
                .skip(1)
                .all(|marker| marker.meter.is_none())
        );
    }
}
