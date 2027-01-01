//! The tempo of this computer. It comes from the markers, from taps, from the MIDI clock or from
//! Link, as the prefs say, and all four end in the [`BeatClock`].
//!
//! A tempo typed in the transport changes the marker that holds at the playhead. The others never
//! touch the program; while they lead, the arrangement follows them, and the tempos of the markers
//! and the audio rest.

use super::response::Applied;
use super::{InputSource, Outgoing, Session, SessionError};
use crate::link::LinkBeat;
use crate::midi::{MidiClockBeat, MidiInput};
use crate::model::{Meter, Program, ProgramError, ShowEdit, ShowError};
use crate::prefs::{Prefs, TempoSource};
use crate::protocol::{
    OutsideTempoChange, OutsideTempoEvent, OutsideTempoSource, ServerMessage, encode,
};
use crate::runtime::{BeatClock, ExternalClock, Nudge, TapRun, TempoMap};
use crate::value::{Bpm, OutOfRange};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum TapError {
    #[error("Taps count only while the tempo comes from tap or the MIDI clock; it comes from {0}.")]
    TapNotUsed(TempoSource),
    #[error(
        "The beat can be nudged only while the tempo comes from tap or the MIDI clock; it comes from {0}."
    )]
    NudgeNotUsed(TempoSource),
    #[error("This tempo can be typed only while the tempo comes from tap; it comes from {0}.")]
    TempoNotTyped(TempoSource),
    #[error("The taps give a tempo that Lumeton does not play at: {0}")]
    OutOfRange(OutOfRange),
}

/// Whether the MIDI clock or the Link session that leads the tempo arrives. Each change gives one
/// Log line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum OutsideTempoWatch {
    /// Nothing has come yet.
    #[default]
    Waiting,
    Following {
        last_beat: Instant,
        bpm: Bpm,
    },
    /// No beat came in time, so Lumeton plays on at the last tempo.
    Stopped,
    /// No program takes this tempo, so Lumeton plays on at the last one.
    OutsideRange,
}

impl OutsideTempoWatch {
    /// The source counts as stopped after two beats without one, but not before this time.
    const SHORTEST_SILENCE: Duration = Duration::from_secs(1);
}

impl Session {
    /// The beat clock for `source` from `now` on. The program, pads and effects go on without a
    /// jump; back on the program's tempo the pads move by at most half a beat. From one tempo from
    /// outside to another the beat runs on.
    pub(super) fn beat_clock_for(&self, source: TempoSource, now: Instant) -> BeatClock {
        let tempo_map = self.clock.tempo_map();
        let beat_clock = self.clock.beat_clock();
        let BeatClock::Program(transport) = beat_clock else {
            return match source {
                TempoSource::Markers => beat_clock.back_on_program(tempo_map, now),
                TempoSource::Tap | TempoSource::MidiClock | TempoSource::Link => beat_clock,
            };
        };
        let bpm = match source {
            TempoSource::Markers => return beat_clock,
            TempoSource::Tap => tempo_map.bpm_at(0.0),
            TempoSource::MidiClock | TempoSource::Link => self.clock.playhead_bpm(now),
        };
        BeatClock::External(ExternalClock::from_program(bpm, &transport, tempo_map, now))
    }

    /// Follows new prefs.
    pub(super) fn follow_tempo_source(&mut self, before: &Prefs, now: Instant) {
        let input_changed =
            before.program_control().input != self.prefs.current().program_control().input;
        if before.tempo() != self.prefs.current().tempo() || input_changed {
            self.outside_tempo = OutsideTempoWatch::Waiting;
            self.tap_run = TapRun::default();
            self.end_nudge(now);
            self.follow_restarted_source();
        }
        self.set_clock(self.beat_clock_for(self.prefs.current().tempo(), now));
    }

    /// A tap from the tap keys or a controller. While the transport runs it moves the beat onto
    /// itself, never the bar. With the tempo from tap the fourth tap of a run also sets the tempo;
    /// the MIDI clock keeps its own.
    pub(crate) fn tap_tempo(&mut self, now: Instant) -> Result<(), TapError> {
        let (source, external) = self.open_beat().map_err(TapError::TapNotUsed)?;
        if source == TempoSource::MidiClock {
            self.set_external(external.on_heard_beat(now, self.clock.tempo_map()));
            return Ok(());
        }
        self.tap_run.tap(now);
        let tapped = self.tap_run.bpm().map(Bpm::try_from);
        let bpm = match tapped {
            Some(Ok(bpm)) => bpm,
            _ => external.bpm(),
        };
        self.set_external(external.on_beat(now, bpm, self.clock.tempo_map()));
        match tapped {
            Some(Err(range)) => Err(TapError::OutOfRange(range)),
            _ => Ok(()),
        }
    }

    /// Types the tempo that taps set otherwise. The next tap begins a new run.
    pub(crate) fn type_tapped_tempo(&mut self, bpm: Bpm, now: Instant) -> Result<(), TapError> {
        match self.open_beat() {
            Ok((TempoSource::Tap, external)) => {
                self.tap_run = TapRun::default();
                self.set_external(external.at_tempo(now, bpm));
                Ok(())
            }
            Ok((source, _)) | Err(source) => Err(TapError::TempoNotTyped(source)),
        }
    }

    /// Another program begins at its own tempo, also while taps set it.
    pub(super) fn take_start_tempo(&mut self, tempo_map: &TempoMap, now: Instant) {
        if let Ok((TempoSource::Tap, external)) = self.open_beat() {
            self.tap_run = TapRun::default();
            self.set_external(external.at_tempo(now, tempo_map.bpm_at(0.0)));
        }
    }

    /// The beat while the user may move it: taps and the MIDI clock do not say where it lies in the
    /// music. Otherwise where the tempo comes from.
    fn open_beat(&self) -> Result<(TempoSource, ExternalClock), TempoSource> {
        match (self.prefs.current().tempo(), self.clock.beat_clock()) {
            (
                source @ (TempoSource::Tap | TempoSource::MidiClock),
                BeatClock::External(external),
            ) => Ok((source, external)),
            (source, _) => Err(source),
        }
    }

    fn set_external(&mut self, external: ExternalClock) {
        self.set_clock(BeatClock::External(external));
    }

    /// With the tempo from tap the beat bends while the key is held: whoever pressed last holds it,
    /// and only their release ends it. The tempo of the MIDI clock is right, so there each press
    /// moves the beat and the program by a whole one.
    pub(super) fn nudge(
        &mut self,
        source: InputSource,
        nudge: Option<Nudge>,
        now: Instant,
    ) -> Result<(), TapError> {
        let Some(nudge) = nudge else {
            self.let_go_of_nudge(source, now);
            return Ok(());
        };
        let (tempo, external) = self.open_beat().map_err(TapError::NudgeNotUsed)?;
        if tempo == TempoSource::MidiClock {
            let (_, bar_beats) = self.clock.beat_in_bar(now);
            self.set_external(external.stepped(now, nudge, bar_beats));
        } else {
            self.nudged_by = Some(source);
            self.set_external(external.nudged(now, Some(nudge)));
        }
        Ok(())
    }

    pub(super) fn let_go_of_nudge(&mut self, source: InputSource, now: Instant) {
        if self.nudged_by == Some(source) {
            self.end_nudge(now);
        }
    }

    fn end_nudge(&mut self, now: Instant) {
        self.nudged_by = None;
        if let BeatClock::External(external) = self.clock.beat_clock() {
            self.set_external(external.nudged(now, None));
        }
    }

    /// The source of the tempo began anew, so what a tap put right is over.
    pub(super) fn follow_restarted_source(&mut self) {
        if let BeatClock::External(external) = self.clock.beat_clock() {
            self.set_external(external.with_restarted_source());
        }
    }

    /// Changes the marker that holds at the playhead, as one undo step.
    pub(super) fn set_tempo_at_playhead(
        &mut self,
        bpm: Bpm,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        self.put_program_at_playhead(now, |program, beat| program.set_tempo_at(beat, bpm))
    }

    /// See [`Session::set_tempo_at_playhead`].
    pub(super) fn set_meter_at_playhead(
        &mut self,
        meter: Meter,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        self.put_program_at_playhead(now, |program, beat| program.set_meter_at(beat, meter))
    }

    /// `change` gets the beat of the playhead.
    fn put_program_at_playhead(
        &mut self,
        now: Instant,
        change: impl FnOnce(&mut Program, f64) -> Result<(), ProgramError>,
    ) -> Result<Applied, SessionError> {
        let beat = self.clock.playhead_beat(now);
        let mut program = self.history.present().program(self.active_program)?.clone();
        let program_id = program.id;
        change(&mut program, beat).map_err(|error| ShowError::Program { program_id, error })?;
        self.apply_show_edit(ShowEdit::PutProgram(program), now)
    }

    /// A beat of a MIDI clock. Only that of the program control's input counts, and only while the
    /// prefs choose it. It sets the tempo, and while playing also the phase.
    pub fn follow_midi_clock(&mut self, input: &MidiInput, beat: MidiClockBeat) -> Vec<Outgoing> {
        let leads = self.prefs.current().tempo() == TempoSource::MidiClock
            && self.prefs.current().program_control().input.as_ref() == Some(input);
        if !leads {
            return Vec::new();
        }
        self.follow_outside_beat(beat.at, beat.bpm, |external, bpm, tempo_map| {
            external.on_beat(beat.at, bpm, tempo_map)
        })
    }

    /// The length of the bar in which Link counts, `None` while the tempo does not come from it.
    pub fn link_bar_beats(&self, now: Instant) -> Option<f64> {
        (self.prefs.current().tempo() == TempoSource::Link)
            .then(|| self.clock.playhead_bar_beats(now))
    }

    /// A beat of the Link session. It sets the tempo, and while playing also the phase and the place
    /// in the bar, for which a program that was started waits.
    pub fn follow_link(&mut self, beat: LinkBeat) -> Vec<Outgoing> {
        if self.prefs.current().tempo() != TempoSource::Link {
            return Vec::new();
        }
        self.follow_outside_beat(beat.at, beat.bpm, |external, bpm, tempo_map| {
            external.on_link_beat(beat, bpm, tempo_map)
        })
    }

    /// `take` puts the beat of the source at its tempo into Lumeton's own.
    fn follow_outside_beat(
        &mut self,
        at: Instant,
        source_bpm: f64,
        take: impl FnOnce(ExternalClock, Bpm, &TempoMap) -> ExternalClock,
    ) -> Vec<Outgoing> {
        let BeatClock::External(external) = self.clock.beat_clock() else {
            return Vec::new();
        };
        let change = match Bpm::try_from(source_bpm) {
            Ok(bpm) => {
                let came = !matches!(self.outside_tempo, OutsideTempoWatch::Following { .. });
                self.outside_tempo = OutsideTempoWatch::Following { last_beat: at, bpm };
                self.set_external(take(external, bpm, self.clock.tempo_map()));
                came.then_some(OutsideTempoChange::Follows { bpm: bpm.value() })
            }
            Err(_) => {
                let first = self.outside_tempo != OutsideTempoWatch::OutsideRange;
                self.outside_tempo = OutsideTempoWatch::OutsideRange;
                self.set_external(external.without_link());
                first.then_some(OutsideTempoChange::OutsideRange {
                    source_bpm,
                    bpm: external.bpm().value(),
                })
            }
        };
        self.report_outside_tempo(change);
        self.tell_everyone()
    }

    /// When the source counts as stopped if no other beat comes.
    pub fn outside_tempo_deadline(&self) -> Option<Instant> {
        let OutsideTempoWatch::Following { last_beat, bpm } = self.outside_tempo else {
            return None;
        };
        let two_beats = Duration::from_secs_f64(bpm.seconds(2.0));
        Some(last_beat + two_beats.max(OutsideTempoWatch::SHORTEST_SILENCE))
    }

    /// After the deadline Lumeton plays on at the last tempo and says so once in the Log.
    pub fn watch_outside_tempo(&mut self, now: Instant) -> Vec<Outgoing> {
        let stopped = self.outside_tempo_deadline().is_some_and(|at| at <= now);
        if let OutsideTempoWatch::Following { bpm, .. } = self.outside_tempo
            && stopped
        {
            self.outside_tempo = OutsideTempoWatch::Stopped;
            if let BeatClock::External(external) = self.clock.beat_clock() {
                self.set_external(external.without_link());
            }
            self.report_outside_tempo(Some(OutsideTempoChange::Stopped { bpm: bpm.value() }));
        }
        self.tell_everyone()
    }

    fn report_outside_tempo(&mut self, change: Option<OutsideTempoChange>) {
        let prefs = self.prefs.current();
        let source = match prefs.tempo() {
            TempoSource::Link => Some(OutsideTempoSource::Link {}),
            TempoSource::MidiClock => prefs
                .program_control()
                .input
                .clone()
                .map(|input| OutsideTempoSource::MidiClock { input }),
            TempoSource::Markers | TempoSource::Tap => None,
        };
        if let (Some(source), Some(change)) = (source, change) {
            let event = OutsideTempoEvent { source, change };
            self.news
                .lines
                .push(encode(&ServerMessage::OutsideTempo(&event)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::midi::MidiChannels;
    use crate::model::{Marker, MeterDenominator, MeterNumerator};
    use crate::prefs::ProgramControl;
    use crate::session::Reply;
    use uuid::Uuid;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    /// `None` while the program's tempo leads.
    fn outside_bpm(session: &Session) -> Option<f64> {
        match session.clock.beat_clock() {
            BeatClock::Program(_) => None,
            BeatClock::External(external) => Some(external.bpm().value()),
        }
    }

    const TAP: &str = r#"{"formatVersion":1,"type":"console","body":{"kind":"tapTempo"}}"#;

    #[test]
    fn taps_nudges_and_a_typed_tempo_count_only_with_a_source_that_leaves_them_open() {
        let mut session = session();
        let start = Instant::now();
        let bpm = Bpm::try_from(97.0).unwrap();
        // (source, whether taps and nudges count, whether the tempo can be typed)
        for (source, beat, tempo) in [
            (TempoSource::Markers, false, false),
            (TempoSource::Tap, true, true),
            (TempoSource::MidiClock, true, false),
            (TempoSource::Link, false, false),
        ] {
            put_tempo(&mut session, Some(port("loopMIDI Port")), source);
            let ok = |counts: bool, refused: fn(TempoSource) -> TapError| {
                if counts { Ok(()) } else { Err(refused(source)) }
            };
            let tapped = session.tap_tempo(start);
            assert_eq!(tapped, ok(beat, TapError::TapNotUsed));
            let nudged = session.nudge(UI, Some(Nudge::Ahead), start);
            assert_eq!(nudged, ok(beat, TapError::NudgeNotUsed));
            let typed = session.type_tapped_tempo(bpm, start);
            assert_eq!(typed, ok(tempo, TapError::TempoNotTyped));
        }
        put_tempo(&mut session, None, TempoSource::Markers);
        let refused = session.respond_at(UI, TAP, start);
        assert!(matches!(
            refused.reply,
            Reply::Error { message }
                if message == TapError::TapNotUsed(TempoSource::Markers).to_string()
        ));
    }

    #[test]
    fn a_run_of_taps_sets_the_tapped_tempo_which_is_live_state_and_never_the_program() {
        let mut session = session();
        let start = Instant::now();
        put_tempo(&mut session, None, TempoSource::Tap);
        // The tapped tempo starts at that of the program.
        assert_eq!(outside_bpm(&session), Some(120.0));
        // (time of the tap, the tempo after it)
        for (millis, bpm) in [
            (0, 120.0),
            (480, 120.0),
            (960, 120.0),
            (1_440, 125.0),
            // Four gaps over 1.94 s.
            (1_940, 123.71),
        ] {
            let response = session.respond_at(UI, TAP, at(start, millis));
            assert!(!response.news.show, "tap at {millis}");
            assert_eq!(outside_bpm(&session), Some(bpm), "tap at {millis}");
        }
        assert_eq!(session.clock.playhead_bpm(start).value(), 120.0);
        assert!(!session.dirty());
        assert!(session.history.previous().is_none());
        // A run outside the allowed tempos is refused.
        for millis in [5_000, 5_100, 5_200] {
            assert_eq!(session.tap_tempo(at(start, millis)), Ok(()));
        }
        assert!(matches!(
            session.tap_tempo(at(start, 5_300)),
            Err(TapError::OutOfRange(_))
        ));
        assert_eq!(outside_bpm(&session), Some(123.71));
        // A typed tempo is live state too, and the next taps begin anew.
        let typed =
            r#"{"formatVersion":1,"type":"console","body":{"kind":"tappedTempo","bpm":97.5}}"#;
        assert!(!session.respond_at(UI, typed, at(start, 6_000)).news.show);
        session.tap_tempo(at(start, 6_100)).unwrap();
        assert_eq!(outside_bpm(&session), Some(97.5));
        assert_eq!(session.clock.playhead_bpm(start).value(), 120.0);
        session.stop_transport();
        assert_eq!(outside_bpm(&session), Some(97.5));
        // Another program begins at its own tempo.
        let other = Uuid::from_u128(0x50);
        let slow = put_program(&session, other, |program| {
            program
                .set_tempo_at(0.0, Bpm::try_from(90.0).unwrap())
                .unwrap();
        });
        for message in [
            slow,
            command(
                "session.setActiveProgram",
                &format!(r#"{{"programId":"{other}"}}"#),
            ),
        ] {
            let response = session.respond(UI, &message);
            assert!(is_applied(&response), "{:?}", response.reply);
        }
        assert_eq!(session.active_program, other);
        assert_eq!(outside_bpm(&session), Some(90.0));
    }

    #[test]
    fn a_tap_while_playing_moves_the_beat_onto_itself_and_never_the_bar() {
        let mut session = session();
        let start = Instant::now();
        put_tempo(&mut session, None, TempoSource::Tap);
        session.play(start);
        // At 120 bpm the beat at 2.7 s is 5.4, the second of its bar.
        assert_eq!(session.tap_tempo(at(start, 2_700)), Ok(()));
        assert_eq!(session.clock.beat_in_bar(at(start, 2_700)), (1.0, 4.0));
        assert!((session.clock.perform_beat(at(start, 2_700)) - 5.0).abs() < 1e-9);
        assert!((session.playhead_at(at(start, 2_700)).beat - 5.0).abs() < 1e-9);
        // At 3.35 s it is 6.3.
        assert_eq!(session.tap_tempo(at(start, 3_350)), Ok(()));
        assert_eq!(session.clock.beat_in_bar(at(start, 3_350)), (2.0, 4.0));
    }

    #[test]
    fn with_the_midi_clock_a_tap_puts_the_beat_right_and_a_nudge_the_bar_until_it_starts_anew() {
        let mut session = session();
        let start = Instant::now();
        let loop_midi = port("loopMIDI Port");
        put_tempo(
            &mut session,
            Some(loop_midi.clone()),
            TempoSource::MidiClock,
        );
        session.play(start);
        let clock = |session: &mut Session, millis| {
            session.follow_midi_clock(&loop_midi, clock_beat(at(start, millis), 120.0));
        };
        let in_bar = |session: &Session, millis| session.clock.beat_in_bar(at(start, millis)).0;
        clock(&mut session, 2_000);
        // The music beats 200 ms after the clock.
        session.tap_tempo(at(start, 2_200)).unwrap();
        clock(&mut session, 2_500);
        assert!((in_bar(&session, 2_700) - 1.0).abs() < 1e-9);
        assert_eq!(outside_bpm(&session), Some(120.0));
        // Each press is a whole beat, also while the key stays down.
        session
            .nudge(UI, Some(Nudge::Ahead), at(start, 2_700))
            .unwrap();
        session.nudge(UI, None, at(start, 2_700)).unwrap();
        clock(&mut session, 3_000);
        assert!((in_bar(&session, 3_200) - 3.0).abs() < 1e-9);
        // Start of the clock is the 1.
        session.handle_midi(
            &loop_midi,
            crate::midi::MidiMessage::Start,
            at(start, 5_000),
        );
        clock(&mut session, 5_500);
        assert!((in_bar(&session, 5_500) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn a_nudge_ends_with_its_own_key_its_client_and_the_tap_tempo() {
        let mut session = session();
        let start = Instant::now();
        put_tempo(&mut session, None, TempoSource::Tap);
        session.play(start);
        let other = InputSource::LocalClient(77);
        // Beats in the second from `millis` on; 2 at 120 bpm.
        let beats = |session: &Session, millis| {
            session.clock.perform_beat(at(start, millis + 1_000))
                - session.clock.perform_beat(at(start, millis))
        };
        let press = |session: &mut Session, millis| {
            session
                .nudge(UI, Some(Nudge::Ahead), at(start, millis))
                .unwrap();
            assert!((beats(session, millis) - 2.2).abs() < 1e-9, "{millis}");
        };
        press(&mut session, 1_000);
        session.nudge(other, None, at(start, 2_000)).unwrap();
        assert!((beats(&session, 2_000) - 2.2).abs() < 1e-9);
        session.nudge(UI, None, at(start, 2_000)).unwrap();
        assert!((beats(&session, 2_000) - 2.0).abs() < 1e-9);
        press(&mut session, 3_000);
        session.end_input(UI, at(start, 4_000));
        assert!((beats(&session, 4_000) - 2.0).abs() < 1e-9);
        press(&mut session, 5_000);
        let input = Some(port("loopMIDI Port"));
        let before = session
            .prefs
            .put(prefs_with(input, TempoSource::MidiClock))
            .unwrap();
        session.follow_tempo_source(&before, at(start, 6_000));
        assert!((beats(&session, 6_000) - 2.0).abs() < 1e-9);
    }

    /// 120 bpm in 4/4, a marker at beat 16 with 120 bpm and 3/4, and one at beat 20 with only a
    /// name.
    fn put_markers_at_beat_16(session: &mut Session) {
        let put = put_program(session, PROGRAM, |program| {
            program.markers.push_back(Marker {
                id: Uuid::from_u128(0x7e),
                beat: 16.0,
                name: None,
                bpm: Some(Bpm::DEFAULT),
                meter: Some(Meter {
                    numerator: MeterNumerator::try_from(3).unwrap(),
                    denominator: MeterDenominator::Four,
                }),
            });
            program.markers.push_back(Marker {
                id: Uuid::from_u128(0x5e),
                beat: 20.0,
                name: Some("Drop".into()),
                bpm: None,
                meter: None,
            });
        });
        let response = session.respond(UI, &put);
        assert!(is_applied(&response), "{:?}", response.reply);
    }

    /// Of the start marker and the marker at beat 16.
    fn tempos_and_meters(session: &Session) -> ([f64; 2], [i32; 2]) {
        let program = &session.history.present().programs()[0];
        let [start, at_16] = [0, 1].map(|at| &program.markers[at]);
        let tempo = |marker: &Marker| marker.bpm.unwrap().value();
        let numerator = |marker: &Marker| marker.meter.unwrap().numerator.count();
        (
            [tempo(start), tempo(at_16)],
            [numerator(start), numerator(at_16)],
        )
    }

    /// The program decides which marker takes the value; the session adds the playhead and the undo
    /// step.
    #[test]
    fn a_typed_tempo_and_a_typed_meter_are_undo_steps_at_the_playhead_which_keeps_its_second() {
        let mut session = session();
        let start = Instant::now();
        put_markers_at_beat_16(&mut session);
        let typed = |session: &mut Session, op: &str, body: &str| {
            let response = session.respond_at(UI, &command(op, body), start);
            assert!(is_applied(&response), "{op}: {:?}", response.reply);
            assert!(response.news.show, "{op}");
        };
        let tempo = "session.setTempoAtPlayhead";
        let meter = "session.setMeterAtPlayhead";
        let seek = r#"{"formatVersion":1,"type":"console","body":{"kind":"seek","beat":22}}"#;
        session.respond_at(UI, seek, start);
        typed(&mut session, tempo, r#"{"bpm":90}"#);
        typed(&mut session, meter, r#"{"numerator":5,"denominator":4}"#);
        assert_eq!(tempos_and_meters(&session), ([120.0, 90.0], [4, 5]));
        // 3 s after beat 16 at 90 bpm is beat 20.5.
        assert_eq!(session.playhead_at(start).beat, 20.5);
        session.undo(start).unwrap();
        assert_eq!(tempos_and_meters(&session), ([120.0, 90.0], [4, 3]));
        session.undo(start).unwrap();
        assert_eq!(tempos_and_meters(&session), ([120.0, 120.0], [4, 3]));
        let refused = session.respond_at(UI, &command(tempo, r#"{"bpm":300}"#), start);
        assert!(!is_applied(&refused));
    }

    fn port(name: &str) -> MidiInput {
        MidiInput::Port { name: name.into() }
    }

    /// Puts the program control on `input` and the tempo on `tempo`.
    fn put_tempo(session: &mut Session, input: Option<MidiInput>, tempo: TempoSource) {
        let prefs = serde_json::json!({
            "tickHz": 44.0,
            "lightAheadMs": 30,
            "dmxOutputs": [],
            "programControl": ProgramControl { input, channels: MidiChannels::Omni {} },
            "tempo": tempo,
            "controllers": [],
            "remoteAccess": false,
        });
        let response = session.respond(UI, &command("prefs.put", &prefs.to_string()));
        assert!(is_applied(&response), "{:?}", response.reply);
    }

    fn says(messages: &[Outgoing], part: &str) -> bool {
        messages.iter().any(|message| message.text.contains(part))
    }

    fn clock_beat(at: Instant, bpm: f64) -> MidiClockBeat {
        MidiClockBeat { at, bpm }
    }

    #[test]
    fn the_midi_clock_of_the_program_control_leads_the_beat_while_the_tempo_comes_from_it() {
        let mut session = session();
        let loop_midi = port("loopMIDI Port");
        let start = Instant::now();
        // With the program's tempo a clock changes nothing.
        put_tempo(&mut session, Some(loop_midi.clone()), TempoSource::Markers);
        assert_eq!(
            session.follow_midi_clock(&loop_midi, clock_beat(start, 126.0)),
            []
        );
        assert_eq!(outside_bpm(&session), None);
        put_tempo(
            &mut session,
            Some(loop_midi.clone()),
            TempoSource::MidiClock,
        );
        // Until the clock comes, the program's tempo stands in.
        assert_eq!(outside_bpm(&session), Some(120.0));
        assert_eq!(
            session.follow_midi_clock(&port("Other"), clock_beat(start, 126.0)),
            []
        );
        let follows = session.follow_midi_clock(&loop_midi, clock_beat(start, 126.0));
        assert!(
            says(&follows, r#""kind":"follows","bpm":126.0"#),
            "a line when it comes"
        );
        assert_eq!(outside_bpm(&session), Some(126.0));
        assert_eq!(session.clock.playhead_bpm(start).value(), 120.0);
        assert_eq!(
            session.follow_midi_clock(&loop_midi, clock_beat(at(start, 476), 126.0)),
            []
        );
    }

    #[test]
    fn a_clock_that_stops_leaves_the_last_tempo_and_one_line_until_it_comes_again() {
        let mut session = session();
        let loop_midi = port("loopMIDI Port");
        let start = Instant::now();
        put_tempo(
            &mut session,
            Some(loop_midi.clone()),
            TempoSource::MidiClock,
        );
        session.follow_midi_clock(&loop_midi, clock_beat(start, 120.0));
        // Two beats at 120 bpm are a second.
        assert_eq!(session.outside_tempo_deadline(), Some(at(start, 1_000)));
        assert_eq!(session.watch_outside_tempo(at(start, 999)), []);
        let stopped = session.watch_outside_tempo(at(start, 1_000));
        assert!(says(&stopped, r#""kind":"stopped","bpm":120.0"#));
        assert_eq!(session.watch_outside_tempo(at(start, 5_000)), []);
        assert_eq!(outside_bpm(&session), Some(120.0));
        let back = session.follow_midi_clock(&loop_midi, clock_beat(at(start, 9_000), 124.0));
        assert!(says(&back, r#""kind":"follows""#));
        let outside = session.follow_midi_clock(&loop_midi, clock_beat(at(start, 9_500), 300.0));
        assert!(says(
            &outside,
            r#""kind":"outsideRange","sourceBpm":300.0,"bpm":124.0"#
        ));
        assert_eq!(
            session.follow_midi_clock(&loop_midi, clock_beat(at(start, 9_700), 300.0)),
            []
        );
        assert_eq!(outside_bpm(&session), Some(124.0));
    }

    #[test]
    fn link_leads_the_beat_and_the_bar_only_while_the_tempo_comes_from_it() {
        let mut session = session();
        let start = Instant::now();
        let beat = |millis, bpm, beat_in_bar| LinkBeat {
            at: at(start, millis),
            bpm,
            beat_in_bar,
            bar_beats: 4.0,
            past_whole: 0.0,
        };
        put_tempo(&mut session, None, TempoSource::Tap);
        assert_eq!(session.link_bar_beats(start), None);
        assert_eq!(session.follow_link(beat(0, 126.0, 0.0)), []);
        assert_eq!(outside_bpm(&session), Some(120.0));
        put_tempo(&mut session, None, TempoSource::Link);
        assert_eq!(session.link_bar_beats(start), Some(4.0));
        session.play(start);
        // At 1.1 s Lumeton is on beat 2.2, and Link on the last beat of its bar.
        let follows = session.follow_link(beat(1_100, 125.0, 3.0));
        assert!(says(
            &follows,
            r#""source":{"kind":"link"},"change":{"kind":"follows","bpm":125.0}"#
        ));
        assert_eq!(outside_bpm(&session), Some(125.0));
        assert_eq!(session.clock.perform_beat(at(start, 1_100)), 2.0);
        assert_eq!(session.clock.beat_in_bar(at(start, 1_100)), (3.0, 4.0));
        let effects = session
            .clock
            .beat_clock()
            .beat_at(session.clock.tempo_map(), at(start, 1_100));
        assert_eq!(effects, 3.0);
        // The other applications left, so no beat comes.
        let stopped = session.watch_outside_tempo(at(start, 2_100));
        assert!(says(&stopped, r#""kind":"stopped","bpm":125.0"#));
        assert_eq!(outside_bpm(&session), Some(125.0));
        // So a program has no 1 to wait for.
        session.stop_transport();
        session.play(at(start, 3_000));
        assert!((session.playhead_at(at(start, 3_480)).beat - 1.0).abs() < 1e-9);
    }

    fn prefs_with(input: Option<MidiInput>, tempo: TempoSource) -> Prefs {
        crate::persistence::from_json(serde_json::json!({
            "tickHz": 44.0,
            "lightAheadMs": 30,
            "dmxOutputs": [],
            "programControl": ProgramControl { input, channels: MidiChannels::Omni {} },
            "tempo": tempo,
            "controllers": [],
            "remoteAccess": false,
        }))
        .unwrap()
    }

    #[test]
    fn switching_the_tempo_source_keeps_the_program_and_the_pads_in_place_and_the_audio_to_the_program()
     {
        let mut session = session();
        let loop_midi = Some(port("loopMIDI Port"));
        let start = Instant::now();
        session.play(start);
        let switch = |session: &mut Session, tempo, now| {
            let before = session
                .prefs
                .put(prefs_with(loop_midi.clone(), tempo))
                .unwrap();
            session.follow_tempo_source(&before, now);
        };
        // (time of the switch, source, whether the audio plays)
        for (millis, tempo, audio) in [
            (1_300, TempoSource::MidiClock, false),
            (1_700, TempoSource::Tap, false),
            (2_100, TempoSource::Markers, true),
            (2_900, TempoSource::Tap, false),
        ] {
            switch(&mut session, tempo, at(start, millis));
            // All run at 120 bpm, so nothing shows the switch.
            for passed in [0, 500] {
                let now = at(start, millis + passed);
                let seconds = (millis + passed) as f64 / 1_000.0;
                let playhead = session.playhead_at(now);
                assert!((playhead.seconds - seconds).abs() < 1e-9, "{tempo:?}");
                assert!(playhead.playing, "{tempo:?}");
                let perform_beat = session.clock.perform_beat(now);
                assert!((perform_beat - seconds * 2.0).abs() < 1e-9, "{tempo:?}");
                assert_eq!(session.program_audio(now).playing, audio, "{tempo:?}");
            }
        }
        // The pads stand on beat 7, and the program goes on between two beats.
        let now = at(start, 3_500);
        session.change_clock(|clock, tempo_map| {
            clock.pause(now);
            clock.seek(16.7, tempo_map, now);
            clock.play(tempo_map, now);
        });
        switch(&mut session, TempoSource::Markers, now);
        assert!((session.playhead_at(now).beat - 16.7).abs() < 1e-9);
        assert!((session.clock.perform_beat(now) - 6.7).abs() < 1e-9);
    }
}
