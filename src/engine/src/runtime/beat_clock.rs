use super::arrangement_beat::{ArrangementBeat, BeatOfBar, SourceBeat};
use super::{Bar, TempoMap, Transport};
use crate::link::LinkBeat;
use crate::value::Bpm;
use serde::Deserialize;
use std::time::{Duration, Instant};
use ts_rs::TS;

/// The clock of the show: where the program is, and the beat that the pads and their effects count.
///
/// The program's own tempo counts in seconds, because the audio does, and the beat of the pads is
/// the program beat. A tempo from outside, from taps, the MIDI clock or Link, counts in beats; the
/// tempos of the program and its audio rest then.
///
/// The beats of a bar count from its start, so after a bar of 7/8 they fall in the middle of a
/// program beat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum BeatClock {
    Program(Transport),
    External(ExternalClock),
}

/// The beat of the pads and that of the program beside it. A seek moves only the program.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ExternalClock {
    beat: ExternalBeat,
    arrangement: ArrangementBeat,
    /// The last beat while Link sends them.
    link_beat: Option<LinkBeat>,
}

/// The beat of a tempo from outside. It runs and stops with Play and Stop, but a seek does not move
/// it. It also counts the seconds that time cycles read, because the seconds of the program follow
/// the tempos of its markers.
///
/// Like the program it has two counts. The effects read the beat, which jumps when the source has
/// its bar elsewhere. Launches count on the perform beat, which leaves the jumps out, so a pad that
/// plays or waits does not notice them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ExternalBeat {
    bpm: Bpm,
    /// The perform beat at `running_since`, counted back at `bpm`, or the one it stands on.
    perform_beat_then: f64,
    /// How far the beat has jumped ahead of the perform beat.
    jumped_beats: f64,
    /// The seconds of the pads at `running_since`, or those it stands on.
    seconds_then: f64,
    /// `None` while standing. Only Play and Pause move it: with `light ahead` below zero a frame is
    /// for a moment before the last beat from outside, and the beat must not stand still there.
    running_since: Option<Instant>,
    /// A beat on which a bar begins.
    bar_origin: f64,
    /// How far a tap put the beat past the beats of the source, less than one beat.
    source_offset: f64,
    nudge: Option<Nudge>,
}

/// The keys beside `tap`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum Nudge {
    Back,
    Ahead,
}

impl Nudge {
    /// A tenth of the tempo: a short press moves the beat by a few hundredths, and a hold of two
    /// seconds at 120 bpm by almost half a beat.
    fn rate(self) -> f64 {
        match self {
            Self::Back => 0.9,
            Self::Ahead => 1.1,
        }
    }

    /// In beats.
    fn step(self) -> f64 {
        match self {
            Self::Back => -1.0,
            Self::Ahead => 1.0,
        }
    }
}

impl ExternalBeat {
    /// On the first beat.
    pub(crate) fn at_start(bpm: Bpm) -> Self {
        Self {
            bpm,
            perform_beat_then: 0.0,
            jumped_beats: 0.0,
            seconds_then: 0.0,
            running_since: None,
            bar_origin: 0.0,
            source_offset: 0.0,
            nudge: None,
        }
    }

    /// Goes on where `program` leaves off at `now`.
    fn from_program(bpm: Bpm, transport: &Transport, tempo_map: &TempoMap, now: Instant) -> Self {
        let beat = tempo_map.beat_at(transport.seconds_at(now));
        let beat_in_bar = beat - tempo_map.bar_at(beat).start;
        let perform_beat = transport.perform_beat_at(now, tempo_map);
        Self {
            perform_beat_then: perform_beat,
            jumped_beats: beat - perform_beat,
            seconds_then: transport.seconds_at(now),
            bar_origin: beat - beat_in_bar,
            ..Self::at_start(bpm)
        }
        .continued(now, transport.playing())
    }

    pub(crate) fn bpm(&self) -> Bpm {
        self.bpm
    }

    /// The beat of the effects and of the bars.
    pub(crate) fn beat_at(&self, now: Instant) -> f64 {
        self.perform_beat_at(now) + self.jumped_beats
    }

    /// Before the start of the count too, as if it had run there already.
    fn perform_beat_back_to(&self, at: Instant) -> f64 {
        let before_start = self
            .running_since
            .map_or(Duration::ZERO, |since| since.saturating_duration_since(at));
        self.perform_beat_at(at) - self.bpm.beats(before_start.as_secs_f64())
    }

    fn beat_of_bar(&self, link_beat: LinkBeat) -> BeatOfBar {
        BeatOfBar {
            perform_beat: self.perform_beat_back_to(link_beat.at),
            beat_in_bar: link_beat.beat_in_bar,
            bar_beats: link_beat.bar_beats,
            past_whole: link_beat.past_whole,
        }
    }

    /// The beat on which launches count.
    fn perform_beat_at(&self, now: Instant) -> f64 {
        self.perform_beat_then + self.beats_since(now)
    }

    fn beats_since(&self, now: Instant) -> f64 {
        let rate = self.nudge.map_or(1.0, Nudge::rate);
        self.bpm.beats(self.running_seconds(now)) * rate
    }

    pub(crate) fn seconds_at(&self, now: Instant) -> f64 {
        self.seconds_then + self.running_seconds(now)
    }

    /// The bar that holds `beat`, counted from the bar origin.
    fn bar_at(&self, beat: f64, bar_beats: f64) -> Bar {
        let whole = ((beat - self.bar_origin) / bar_beats).floor();
        Bar {
            number: whole.max(0.0) as u32 + 1,
            start: self.bar_origin + whole * bar_beats,
            length: bar_beats,
        }
    }

    fn running_seconds(&self, now: Instant) -> f64 {
        self.running_since.map_or(0.0, |since| {
            now.saturating_duration_since(since).as_secs_f64()
        })
    }

    /// The same beat from `now` on, running or standing.
    pub(crate) fn continued(self, now: Instant, running: bool) -> Self {
        if running == self.running_since.is_some() {
            return self;
        }
        Self {
            perform_beat_then: self.perform_beat_at(now),
            seconds_then: self.seconds_at(now),
            running_since: running.then_some(now),
            ..self
        }
    }

    /// The beat at `at`, `None` while standing and for an instant before the last Play. Then a source
    /// sets only the tempo.
    fn running_beat_at(&self, at: Instant) -> Option<f64> {
        self.running_since
            .filter(|since| at >= *since)
            .map(|_| self.beat_at(at))
    }

    /// Changes tempo or nudge and moves the beat at `at` by `beats`.
    fn changed_at(self, at: Instant, bpm: Bpm, nudge: Option<Nudge>, beats: f64) -> Self {
        let changed = Self { bpm, nudge, ..self };
        Self {
            perform_beat_then: self.perform_beat_at(at) + beats - changed.beats_since(at),
            ..changed
        }
    }

    /// A tempo typed in: the beat goes on without a jump.
    pub(crate) fn at_tempo(self, at: Instant, bpm: Bpm) -> Self {
        self.changed_at(at, bpm, self.nudge, 0.0)
    }

    /// From `at` on the beat runs with `nudge`, without a jump. The tempo stays.
    pub(crate) fn nudged(self, at: Instant, nudge: Option<Nudge>) -> Self {
        self.changed_at(at, self.bpm, nudge, 0.0)
    }

    /// From `at` to the nearest beat on which the source falls.
    fn beats_to_nearest(&self, beat: f64, offset: f64) -> f64 {
        let past = beat - self.bar_origin - offset;
        past.round() - past
    }

    /// A beat of the outside tempo fell at `at`. While running, Lumeton's beat moves to the nearest
    /// one, so the phase follows the source; the bars stay. While standing, only the tempo changes.
    pub(crate) fn on_beat(self, at: Instant, bpm: Bpm) -> Self {
        let beats = self
            .running_beat_at(at)
            .map_or(0.0, |beat| self.beats_to_nearest(beat, self.source_offset));
        self.changed_at(at, bpm, self.nudge, beats)
    }

    /// The user heard a beat at `at`, while a source that does not say where its beats lie sets the
    /// tempo. Its next beats keep the distance.
    pub(crate) fn on_heard_beat(self, at: Instant) -> Self {
        let Some(beat) = self.running_beat_at(at) else {
            return self;
        };
        let beats = self.beats_to_nearest(beat, 0.0);
        let offset = self.source_offset + beats;
        Self {
            source_offset: offset - offset.round(),
            ..self.changed_at(at, self.bpm, self.nudge, beats)
        }
    }

    /// The source began anew, so its beats lie right again.
    pub(crate) fn with_restarted_source(self) -> Self {
        Self {
            source_offset: 0.0,
            ..self
        }
    }

    /// The effects and the bars go one beat back or ahead, at once.
    pub(crate) fn stepped(self, at: Instant, nudge: Nudge, bar_beats: f64) -> Self {
        let Some(beat) = self.running_beat_at(at) else {
            return self;
        };
        Self {
            jumped_beats: self.jumped_beats + not_before_start(beat + nudge.step(), bar_beats)
                - beat,
            ..self
        }
    }

    /// [`ExternalBeat::on_beat`] for a source that knows its bar: the beat falls `beat_in_bar` beats
    /// into a bar of `bar_beats`. The beat jumps to the same place of a bar, so effects that run
    /// over a whole bar begin on the 1 of the source.
    pub(crate) fn on_beat_of_bar(
        self,
        at: Instant,
        bpm: Bpm,
        beat_in_bar: f64,
        bar_beats: f64,
    ) -> Self {
        let Some(beat) = self.running_beat_at(at) else {
            return self.at_tempo(at, bpm);
        };
        let bars = ((beat - beat_in_bar) / bar_beats).round();
        let agreed = not_before_start(beat_in_bar + bars * bar_beats, bar_beats);
        let ahead = agreed - beat;
        // Less than half a beat is the drift between two clocks, more is another place in the bar.
        let drift = if ahead.abs() < 0.5 {
            ahead
        } else {
            self.beats_to_nearest(beat, 0.0)
        };
        Self {
            jumped_beats: self.jumped_beats + ahead - drift,
            bar_origin: 0.0,
            ..self.changed_at(at, bpm, self.nudge, drift)
        }
    }
}

/// `beat`, or the same place of a later bar when it lies before the first one.
fn not_before_start(beat: f64, bar_beats: f64) -> f64 {
    if beat < 0.0 { beat + bar_beats } else { beat }
}

impl ExternalClock {
    /// On the first beat and at the start of the program.
    pub(crate) fn at_start(bpm: Bpm) -> Self {
        Self {
            beat: ExternalBeat::at_start(bpm),
            arrangement: ArrangementBeat::default(),
            link_beat: None,
        }
    }

    /// Goes on where the program's own tempo leaves off at `now`. A waiting seek is dropped.
    pub(crate) fn from_program(
        bpm: Bpm,
        transport: &Transport,
        tempo_map: &TempoMap,
        now: Instant,
    ) -> Self {
        let beat = ExternalBeat::from_program(bpm, transport, tempo_map, now);
        let program_beat = tempo_map.beat_at(transport.seconds_at(now));
        Self {
            arrangement: ArrangementBeat::standing_at(program_beat, beat.perform_beat_at(now)),
            beat,
            link_beat: None,
        }
    }

    pub(crate) fn bpm(&self) -> Bpm {
        self.beat.bpm()
    }

    fn program_beat_at(&self, now: Instant) -> f64 {
        self.arrangement.beat_at(self.beat.perform_beat_at(now))
    }

    fn playing(&self) -> bool {
        self.beat.running_since.is_some()
    }

    /// With Link the program waits until Link is on the same beat of a bar.
    fn played(self, tempo_map: &TempoMap, now: Instant) -> Self {
        if self.playing() {
            return self;
        }
        let beat = self.beat.continued(now, true);
        let arrangement = match self.link_beat {
            None => self.arrangement,
            Some(link) => {
                let bar_beats = tempo_map
                    .meter_at(self.program_beat_at(now))
                    .beats_per_bar();
                let last = (link.bar_beats == bar_beats).then(|| beat.beat_of_bar(link));
                let pressed = beat.perform_beat_at(now);
                self.arrangement
                    .waiting_for_source(pressed, last, bar_beats, tempo_map)
            }
        };
        Self {
            beat,
            arrangement,
            ..self
        }
    }

    fn paused(self, now: Instant) -> Self {
        Self {
            beat: self.beat.continued(now, false),
            arrangement: ArrangementBeat::standing_at(
                self.program_beat_at(now),
                self.beat.perform_beat_at(now),
            ),
            ..self
        }
    }

    /// While standing, the program goes to the exact beat at once.
    fn sought(self, beat: f64, tempo_map: &TempoMap, now: Instant) -> Self {
        let perform_beat = self.beat.perform_beat_at(now);
        let arrangement = if self.playing() {
            self.arrangement.sought(beat, perform_beat, tempo_map)
        } else {
            ArrangementBeat::standing_at(beat, perform_beat)
        };
        Self {
            arrangement,
            ..self
        }
    }

    /// The program goes to `beat` at once. While standing, the pads and their bar go along, so they
    /// begin on the same beat of the bar as the program.
    fn gone_to(self, beat: f64, tempo_map: &TempoMap, now: Instant) -> Self {
        let perform_beat = self.beat.perform_beat_at(now);
        if self.playing() {
            return Self {
                arrangement: self.arrangement.jumped_to(beat, perform_beat),
                ..self
            };
        }
        Self {
            beat: ExternalBeat {
                jumped_beats: beat - perform_beat,
                bar_origin: tempo_map.last_bar_marker(beat),
                ..self.beat
            },
            arrangement: ArrangementBeat::standing_at(beat, perform_beat),
            ..self
        }
    }

    /// [`ExternalClock::gone_to`] while the source counts the beats of the program from its start.
    /// What a tap put right is over then, and the bar of the pads becomes that of the program. Pads
    /// that play keep their beat, also when the program jumps by three bars of 7/8.
    fn gone_to_with_source(self, beat: f64, tempo_map: &TempoMap, now: Instant) -> Self {
        let marker = tempo_map.last_bar_marker(beat);
        // After a single bar of 7/8 the beats of the program lie between those of the source.
        let past_whole = marker.fract();
        let pads_ahead = if self.playing() {
            let program_beat = self.program_beat_at(now);
            // Program and pads follow the same beats, so only rounding leaves them off a sixteenth.
            let ahead = ((self.beat.beat_at(now) - program_beat) * 4.0).round() / 4.0;
            ahead - Transport::beats_jumped(program_beat, beat, tempo_map)
        } else {
            0.0
        };
        let gone = self.gone_to(beat, tempo_map, now);
        Self {
            beat: ExternalBeat {
                bar_origin: marker + pads_ahead,
                source_offset: -past_whole,
                ..gone.beat
            },
            // Its beats get the same offset, so together they fall on the whole beats of the
            // program.
            arrangement: gone.arrangement.with_source_origin(past_whole),
            ..gone
        }
    }

    /// Takes over the beat of the pads after a beat of the source at `at`, and moves the program
    /// onto its own nearest beat.
    fn with_source_beat(
        self,
        at: Instant,
        beat: ExternalBeat,
        source: SourceBeat,
        tempo_map: &TempoMap,
    ) -> Self {
        if self.beat.running_beat_at(at).is_none() {
            return Self { beat, ..self };
        }
        let (before, after) = (self.beat.perform_beat_at(at), beat.perform_beat_at(at));
        Self {
            beat,
            arrangement: self
                .arrangement
                .on_source_beat(before, after, source, tempo_map),
            ..self
        }
    }

    /// See [`ExternalBeat::at_tempo`].
    pub(crate) fn at_tempo(self, at: Instant, bpm: Bpm) -> Self {
        Self {
            beat: self.beat.at_tempo(at, bpm),
            ..self
        }
    }

    /// See [`ExternalBeat::nudged`].
    pub(crate) fn nudged(self, at: Instant, nudge: Option<Nudge>) -> Self {
        Self {
            beat: self.beat.nudged(at, nudge),
            ..self
        }
    }

    /// See [`ExternalBeat::on_beat`].
    pub(crate) fn on_beat(self, at: Instant, bpm: Bpm, tempo_map: &TempoMap) -> Self {
        let offset = self.beat.source_offset;
        let source = SourceBeat {
            past_beat: offset,
            past_whole: offset,
        };
        self.with_source_beat(at, self.beat.on_beat(at, bpm), source, tempo_map)
    }

    /// See [`ExternalBeat::on_heard_beat`].
    pub(crate) fn on_heard_beat(self, at: Instant, tempo_map: &TempoMap) -> Self {
        let beat = self.beat.on_heard_beat(at);
        self.with_source_beat(at, beat, SourceBeat::default(), tempo_map)
    }

    /// See [`ExternalBeat::on_beat_of_bar`]. The program begins on the same beat of a bar as Link;
    /// after that it only keeps to its beats.
    pub(crate) fn on_link_beat(self, link_beat: LinkBeat, bpm: Bpm, tempo_map: &TempoMap) -> Self {
        let LinkBeat {
            at,
            beat_in_bar,
            bar_beats,
            ..
        } = link_beat;
        let followed = Self {
            link_beat: Some(link_beat),
            ..self
        };
        let beat = self.beat.on_beat_of_bar(at, bpm, beat_in_bar, bar_beats);
        let drift = beat.perform_beat_at(at) - self.beat.perform_beat_at(at);
        let before = self.beat.perform_beat_back_to(at);
        if self.playing()
            && let Some(arrangement) = self.arrangement.still_waiting(
                before,
                drift,
                beat.beat_of_bar(link_beat),
                tempo_map,
            )
        {
            return Self {
                beat,
                arrangement,
                ..followed
            };
        }
        let source = SourceBeat {
            past_beat: 0.0,
            past_whole: link_beat.past_whole,
        };
        followed.with_source_beat(at, beat, source, tempo_map)
    }

    /// Effects, bars and the program go one beat back or ahead, at once.
    pub(crate) fn stepped(self, at: Instant, nudge: Nudge, bar_beats: f64) -> Self {
        if self.beat.running_beat_at(at).is_none() {
            return self;
        }
        Self {
            beat: self.beat.stepped(at, nudge, bar_beats),
            arrangement: self
                .arrangement
                .stepped(self.beat.perform_beat_at(at), nudge.step()),
            ..self
        }
    }

    /// The source begins anew or is another one, so nothing is known about its beats.
    pub(crate) fn with_restarted_source(self) -> Self {
        Self {
            beat: self.beat.with_restarted_source(),
            arrangement: self.arrangement.with_restarted_source(),
            link_beat: None,
        }
    }

    /// Link sends no beats any longer, so there is none to wait for.
    pub(crate) fn without_link(self) -> Self {
        Self {
            link_beat: None,
            ..self
        }
    }

    /// The bar of the pads, in their beats. It counts from its own origin, in the meter at the
    /// playhead. Once the playhead has passed a marker that begins a bar, it is the bar of the
    /// program.
    fn bar_at(&self, tempo_map: &TempoMap, now: Instant) -> Bar {
        let perform_beat = self.beat.perform_beat_at(now);
        let (beat, program_beat) = (
            self.beat.beat_at(now),
            self.arrangement.beat_at(perform_beat),
        );
        if tempo_map.last_bar_marker(program_beat) > self.arrangement.began_at(perform_beat) {
            let bar = tempo_map.bar_at(program_beat);
            return Bar {
                start: beat - (program_beat - bar.start),
                ..bar
            };
        }
        self.beat
            .bar_at(beat, tempo_map.meter_at(program_beat).beats_per_bar())
    }
}

impl BeatClock {
    /// At the start of the program, on its own tempo.
    pub(crate) const STOPPED: Self = Self::Program(Transport::STOPPED);

    pub(crate) fn playing(&self) -> bool {
        match self {
            Self::Program(transport) => transport.playing(),
            Self::External(external) => external.playing(),
        }
    }

    /// The audio rests with a tempo from outside: whoever sets that also makes the music.
    pub(crate) fn audio_rests(&self) -> bool {
        matches!(self, Self::External(_))
    }

    /// Where the playhead is.
    pub(crate) fn program_beat_at(&self, tempo_map: &TempoMap, now: Instant) -> f64 {
        match self {
            Self::Program(transport) => tempo_map.beat_at(transport.seconds_at(now)),
            Self::External(external) => external.program_beat_at(now),
        }
    }

    /// The program second of the playhead, by the tempos of the program.
    pub(crate) fn program_seconds_at(&self, tempo_map: &TempoMap, now: Instant) -> f64 {
        match self {
            Self::Program(transport) => transport.seconds_at(now),
            Self::External(external) => tempo_map.seconds_at(external.program_beat_at(now)),
        }
    }

    /// The program beat on which a waiting seek will land.
    pub(crate) fn jump_beat_at(&self, tempo_map: &TempoMap, now: Instant) -> Option<f64> {
        match self {
            Self::Program(transport) => transport
                .pending_jump_at(now)
                .map(|seconds| tempo_map.beat_at(seconds)),
            Self::External(external) => external
                .arrangement
                .pending_jump_at(external.beat.perform_beat_at(now)),
        }
    }

    pub(crate) fn play(&mut self, tempo_map: &TempoMap, now: Instant) {
        match self {
            Self::Program(transport) => transport.play(now),
            Self::External(external) => *external = external.played(tempo_map, now),
        }
    }

    /// Play without waiting for Link: whoever says where the program is plays already.
    pub(crate) fn play_at_once(&mut self, tempo_map: &TempoMap, now: Instant) {
        if let Self::External(external) = self {
            *external = external.without_link();
        }
        self.play(tempo_map, now);
    }

    pub(crate) fn pause(&mut self, now: Instant) {
        match self {
            Self::Program(transport) => transport.pause(now),
            Self::External(external) => *external = external.paused(now),
        }
    }

    /// While standing, the playhead moves at once. While playing, it jumps on the next beat to the
    /// start of the beat that holds `beat`.
    pub(crate) fn seek(&mut self, beat: f64, tempo_map: &TempoMap, now: Instant) {
        match self {
            Self::Program(transport) => transport.seek(beat, tempo_map, now),
            Self::External(external) => *external = external.sought(beat, tempo_map, now),
        }
    }

    /// The playhead moves to `beat` at once, playing or not. Pads that play do not notice it.
    pub(crate) fn go_to(&mut self, beat: f64, tempo_map: &TempoMap, now: Instant) {
        match self {
            Self::Program(transport) => transport.go_to(beat, tempo_map, now),
            Self::External(external) => *external = external.gone_to(beat, tempo_map, now),
        }
    }

    /// [`BeatClock::go_to`] while the source of the tempo counts the beats from the start of the
    /// program.
    pub(crate) fn go_to_with_source(&mut self, beat: f64, tempo_map: &TempoMap, now: Instant) {
        match self {
            Self::Program(transport) => transport.go_to(beat, tempo_map, now),
            Self::External(external) => {
                *external = external.gone_to_with_source(beat, tempo_map, now);
            }
        }
    }

    /// Goes on over another tempo map of the program: its own tempo keeps the second, a tempo from
    /// outside the beat. A waiting jump moves onto the new grid.
    pub(crate) fn follow_tempo_map(&mut self, tempo_map: &TempoMap, now: Instant) {
        match self {
            Self::Program(transport) => transport.follow_tempo(tempo_map, now),
            Self::External(external) => {
                let perform_beat = external.beat.perform_beat_at(now);
                external.arrangement = external.arrangement.on_map(perform_beat, tempo_map);
            }
        }
    }

    /// Back at the start of the program and on the first beat. A tempo from outside keeps its
    /// tempo, a nudge that is held and what is known about the beats of its source.
    pub(crate) fn stopped(self) -> Self {
        match self {
            Self::Program(_) => Self::STOPPED,
            Self::External(external) => Self::External(ExternalClock {
                beat: ExternalBeat {
                    nudge: external.beat.nudge,
                    source_offset: external.beat.source_offset,
                    ..ExternalBeat::at_start(external.bpm())
                },
                link_beat: external.link_beat,
                ..ExternalClock::at_start(external.bpm())
            }),
        }
    }

    /// The program's own tempo from `now` on. The playhead stays, and the perform clock moves by at
    /// most half a beat.
    pub(crate) fn back_on_program(self, tempo_map: &TempoMap, now: Instant) -> Self {
        let Self::External(external) = self else {
            return self;
        };
        let mut transport = Transport::standing_at(self.program_seconds_at(tempo_map, now));
        if external.playing() {
            transport.play(now);
        }
        transport.keep_perform_beat_near(
            external.beat.perform_beat_at(now),
            self.past_beat_at(tempo_map, now),
            tempo_map,
            now,
        );
        Self::Program(transport)
    }

    /// The tempo it plays at.
    pub(crate) fn bpm_at(&self, tempo_map: &TempoMap, now: Instant) -> Bpm {
        match self {
            Self::Program(_) => tempo_map.bpm_at(self.program_beat_at(tempo_map, now)),
            Self::External(external) => external.bpm(),
        }
    }

    /// The seconds that the effects of the pads read.
    pub(crate) fn seconds_at(&self, now: Instant) -> f64 {
        match self {
            Self::Program(transport) => transport.seconds_at(now),
            Self::External(external) => external.beat.seconds_at(now),
        }
    }

    /// The beat that the pads and their effects read.
    pub(crate) fn beat_at(&self, tempo_map: &TempoMap, now: Instant) -> f64 {
        match self {
            Self::Program(_) => self.program_beat_at(tempo_map, now),
            Self::External(external) => external.beat.beat_at(now),
        }
    }

    /// The beat that the pads and their effects read, and its bar.
    fn beat_and_bar_at(&self, tempo_map: &TempoMap, now: Instant) -> (f64, Bar) {
        let beat = self.beat_at(tempo_map, now);
        let bar = match self {
            Self::Program(_) => tempo_map.bar_at(beat),
            Self::External(external) => external.bar_at(tempo_map, now),
        };
        (beat, bar)
    }

    /// How far the beat is into its bar, and the length of the bar, in beats.
    pub(crate) fn beat_in_bar_at(&self, tempo_map: &TempoMap, now: Instant) -> (f64, f64) {
        let (beat, bar) = self.beat_and_bar_at(tempo_map, now);
        (beat - bar.start, bar.length)
    }

    /// The perform clock in beats: the beat without its jumps.
    pub(crate) fn perform_beat_at(&self, tempo_map: &TempoMap, now: Instant) -> f64 {
        match self {
            Self::Program(transport) => transport.perform_beat_at(now, tempo_map),
            Self::External(external) => external.beat.perform_beat_at(now),
        }
    }

    /// The perform beat on which a launch or stop pressed at `now` takes effect: the next beat, or
    /// the last one if it passed at most [`Transport::LAUNCH_TOLERANCE_BEATS`] ago. While standing
    /// it is now.
    pub(crate) fn launch_beat_at(&self, tempo_map: &TempoMap, now: Instant) -> f64 {
        let perform_beat = self.perform_beat_at(tempo_map, now);
        if !self.playing() {
            return perform_beat;
        }
        let (beat, bar) = self.beat_and_bar_at(tempo_map, now);
        let past_beat = bar.past_grid_beat(beat);
        if past_beat <= Transport::LAUNCH_TOLERANCE_BEATS {
            perform_beat - past_beat
        } else {
            perform_beat + (bar.grid_beat_at_or_after(beat) - beat)
        }
    }

    /// How far `now` is past the last beat of its bar.
    pub(crate) fn past_beat_at(&self, tempo_map: &TempoMap, now: Instant) -> f64 {
        let (beat, bar) = self.beat_and_bar_at(tempo_map, now);
        bar.past_grid_beat(beat)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Meter, MeterDenominator, MeterNumerator};
    use crate::runtime::tempo_map::program_at_60_bpm;
    use std::time::Duration;

    fn bpm(value: f64) -> Bpm {
        Bpm::try_from(value).unwrap()
    }

    fn meter(numerator: i32, denominator: i32) -> Meter {
        Meter {
            numerator: MeterNumerator::try_from(numerator).unwrap(),
            denominator: MeterDenominator::try_from(denominator).unwrap(),
        }
    }

    fn in_7_8() -> TempoMap {
        let mut program = program_at_60_bpm(&[], &[]);
        program.markers[0].meter = Some(meter(7, 8));
        TempoMap::of(&program).unwrap()
    }

    /// 60 bpm in 4/4, 7/8 from beat 4 on: bars start at 4, 7.5 and 11.
    fn in_7_8_from_beat_4() -> TempoMap {
        TempoMap::at_60_bpm(&[], &[(4.0, meter(7, 8))])
    }

    #[test]
    fn the_metronome_counts_the_beat_from_the_start_of_its_bar() {
        let start = Instant::now();
        let mut transport = Transport::STOPPED;
        transport.play(start);
        // (map, second, beats into the bar, length of the bar)
        for (map, seconds, in_bar, length) in [
            (TempoMap::steady(bpm(60.0)), 2.3, 2.3, 4.0),
            (in_7_8_from_beat_4(), 8.2, 0.7, 3.5),
            // A meter in the middle of a beat cuts the bar before it short.
            (
                TempoMap::at_60_bpm(&[], &[(6.5, meter(3, 4))]),
                5.2,
                1.2,
                2.5,
            ),
            (
                TempoMap::at_60_bpm(&[], &[(6.5, meter(3, 4))]),
                7.0,
                0.5,
                3.0,
            ),
        ] {
            let at = start + Duration::from_secs_f64(seconds);
            let (beat_in_bar, bar_beats) = BeatClock::Program(transport).beat_in_bar_at(&map, at);
            assert!((beat_in_bar - in_bar).abs() < 1e-9, "second {seconds}");
            assert_eq!(bar_beats, length, "second {seconds}");
        }
    }

    #[test]
    fn a_press_takes_the_next_beat_of_its_bar_or_the_one_just_passed() {
        let start = Instant::now();
        let steady = &TempoMap::steady(bpm(60.0));
        let mut transport = Transport::STOPPED;
        assert_eq!(BeatClock::STOPPED.launch_beat_at(steady, start), 0.0);
        transport.play(start);
        // (map, second of the press, the beat it takes effect on)
        for (map, seconds, beat) in [
            (TempoMap::steady(bpm(60.0)), 2.2, 2.0),
            (TempoMap::steady(bpm(60.0)), 2.4, 3.0),
            // In 7/8 the beats of the second bar fall on 7.5, 8.5 and so on, and the last one ends
            // where the next bar begins.
            (in_7_8_from_beat_4(), 8.2, 8.5),
            (in_7_8_from_beat_4(), 7.6, 7.5),
            (in_7_8_from_beat_4(), 10.8, 11.0),
            // A tempo change in the middle of a beat moves no beat: 4.5 beats at 60 bpm, then 120
            // bpm.
            (TempoMap::at_60_bpm(&[(4.5, 120.0)], &[]), 4.6, 5.0),
            (TempoMap::at_60_bpm(&[(4.5, 120.0)], &[]), 5.0, 6.0),
        ] {
            let at = start + Duration::from_secs_f64(seconds);
            let launch = BeatClock::Program(transport).launch_beat_at(&map, at);
            assert!((launch - beat).abs() < 1e-9, "second {seconds}: {launch}");
        }
    }

    fn close(found: f64, wanted: f64, name: &str) {
        assert!(
            (found - wanted).abs() < 1e-6,
            "{name}: {found}, not {wanted}"
        );
    }

    /// Changes the outside clock inside.
    fn follow(clock: &mut BeatClock, change: impl FnOnce(ExternalClock) -> ExternalClock) {
        let BeatClock::External(external) = *clock else {
            panic!("the tempo comes from outside");
        };
        *clock = BeatClock::External(change(external));
    }

    #[test]
    fn with_a_tempo_from_outside_pads_and_program_run_on_it_and_a_seek_moves_only_the_program() {
        let start = Instant::now();
        let program = &TempoMap::steady(bpm(60.0));
        let mut clock = BeatClock::External(ExternalClock::at_start(bpm(120.0)));
        let at = |millis| start + Duration::from_millis(millis);
        assert_eq!(clock.beat_at(program, at(500)), 0.0);
        clock.play(program, at(1_000));
        assert_eq!(clock.beat_at(program, at(2_000)), 2.0);
        assert_eq!(clock.program_beat_at(program, at(2_000)), 2.0);
        // The program leaves on beat 3 and lands on beat 40.
        clock.seek(40.7, program, at(2_200));
        assert_eq!(clock.jump_beat_at(program, at(2_400)), Some(40.0));
        close(
            clock.program_beat_at(program, at(2_400)),
            2.8,
            "before the jump",
        );
        assert_eq!(clock.jump_beat_at(program, at(2_500)), None);
        close(
            clock.program_beat_at(program, at(4_000)),
            43.0,
            "after the jump",
        );
        assert_eq!(clock.beat_at(program, at(4_000)), 6.0);
        assert_eq!(clock.perform_beat_at(program, at(4_000)), 6.0);
        assert_eq!(clock.seconds_at(at(4_000)), 3.0);
        clock.pause(at(4_000));
        close(clock.program_beat_at(program, at(9_000)), 43.0, "paused");
        assert_eq!(clock.beat_at(program, at(9_000)), 6.0);
        assert_eq!(clock.seconds_at(at(9_000)), 3.0);
        clock.seek(16.7, program, at(9_000));
        assert_eq!(clock.program_beat_at(program, at(9_000)), 16.7);
        assert_eq!(clock.stopped().beat_at(program, at(9_000)), 0.0);
        assert_eq!(clock.stopped().program_beat_at(program, at(9_000)), 0.0);
        assert_eq!(clock.stopped().seconds_at(at(9_000)), 0.0);
    }

    #[test]
    fn a_beat_from_outside_moves_the_program_onto_its_nearest_beat_wherever_it_was_started() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        // (map, program beat of Play, millisecond of the first beat, the program beat it becomes)
        for (name, map, from, millis, beat) in [
            ("start", TempoMap::steady(bpm(60.0)), 0.0, 100, 0.0),
            ("on a beat", TempoMap::steady(bpm(60.0)), 16.0, 300, 17.0),
            ("off a beat", TempoMap::steady(bpm(60.0)), 16.7, 100, 17.0),
            // The second bar of 7/8 counts from 7.5.
            ("7/8", in_7_8_from_beat_4(), 7.5, 100, 7.5),
        ] {
            let mut clock = BeatClock::External(ExternalClock::at_start(bpm(120.0)));
            // The pads stand between two beats.
            clock.play(&map, start);
            clock.pause(at(650));
            clock.seek(from, &map, at(700));
            clock.play(&map, at(1_000));
            // Then the source beats on, through bars of any length, and the tempo wavers.
            for count in 0..20 {
                let falls = at(1_000 + millis + count * 500);
                let wavering = bpm(if count % 2 == 0 { 119.0 } else { 121.0 });
                follow(&mut clock, |external| {
                    external.on_beat(falls, wavering, &map)
                });
                close(
                    clock.program_beat_at(&map, falls),
                    beat + count as f64,
                    name,
                );
            }
        }
    }

    #[test]
    fn a_position_from_a_daw_moves_the_program_at_once_and_exactly_but_no_pad_that_plays() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let program = &TempoMap::steady(bpm(120.0));
        let outside = ExternalClock::at_start(bpm(120.0));
        for (name, mut clock) in [
            ("program", BeatClock::STOPPED),
            ("outside", BeatClock::External(outside)),
        ] {
            clock.play(program, start);
            // It takes the place of a seek that still waits.
            clock.seek(40.0, program, at(3_900));
            // (millisecond, the place there and after it half a second later)
            for (millis, beat) in [(3_990, 4.0), (5_990, 4.0), (6_040, 100.25)] {
                clock.go_to(beat, program, at(millis));
                close(clock.program_beat_at(program, at(millis)), beat, name);
                close(
                    clock.program_beat_at(program, at(millis + 500)),
                    beat + 1.0,
                    name,
                );
                assert_eq!(clock.jump_beat_at(program, at(millis)), None, "{name}");
            }
            let pads = clock.perform_beat_at(program, at(7_000));
            assert!((pads - 14.0).abs() < 0.3, "{name}: {pads}");
        }
        // Three bars of 7/8, left 10 ms before their end.
        let mut clock = BeatClock::STOPPED;
        clock.play(&in_7_8(), start);
        clock.go_to(0.0, &in_7_8(), at(10_490));
        close(clock.perform_beat_at(&in_7_8(), at(10_490)), 10.5, "7/8");
    }

    #[test]
    fn started_at_a_position_program_and_pads_keep_to_the_beats_of_the_clock_and_the_bar_of_the_program()
     {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        // (map, the position, beats of the program until the first beat of the clock, beats until
        // the DAW jumps back to the position)
        for (name, map, position, until_beat, plays) in [
            ("on the 3", TempoMap::steady(bpm(60.0)), 66.0, 0.0, 7.0),
            (
                "between two beats",
                TempoMap::steady(bpm(60.0)),
                66.5,
                0.5,
                7.0,
            ),
            // Bars start at 4, 7.5 and 11, and the clock beats on 8.
            ("7/8", in_7_8_from_beat_4(), 7.5, 0.5, 10.5),
            // Bars start at 6.5 and 9.5.
            (
                "a marker between two beats",
                TempoMap::at_60_bpm(&[], &[(6.5, meter(3, 4))]),
                9.5,
                0.5,
                6.0,
            ),
        ] {
            let mut clock = BeatClock::External(ExternalClock::at_start(bpm(120.0)));
            clock.go_to_with_source(position, &map, start);
            clock.play_at_once(&map, at(1_000));
            // The clock runs 20 ms behind, and the DAW sends its position a little early.
            for pass in 0..3 {
                let played = f64::from(pass) * plays;
                let begins = 1_020 + (played * 500.0) as u64;
                if pass > 0 {
                    clock.go_to_with_source(position, &map, at(begins - 5));
                }
                let beats = (0..).map(|count| until_beat + f64::from(count));
                for beat in beats.take_while(|beat| *beat < plays) {
                    let falls = at(begins + (beat * 500.0) as u64);
                    follow(&mut clock, |external| {
                        external.on_beat(falls, bpm(120.0), &map)
                    });
                    let program_beat = position + beat;
                    close(clock.program_beat_at(&map, falls), program_beat, name);
                    let (beat_in_bar, _) = clock.beat_in_bar_at(&map, falls);
                    close(
                        beat_in_bar,
                        program_beat - map.bar_at(program_beat).start,
                        name,
                    );
                    close(clock.perform_beat_at(&map, falls), played + beat, name);
                }
            }
        }
    }

    /// The beats of Link at 120 bpm in `bar_beats`, each with its millisecond. Its count is at 0 at
    /// millisecond 0.
    fn link_beats(start: Instant, bar_beats: f64, bars: u32) -> Vec<(u64, LinkBeat)> {
        let mut beats = Vec::new();
        for bar in 0..bars {
            let bar_start = f64::from(bar) * bar_beats;
            for beat_in_bar in (0..4).map(f64::from).filter(|beat| *beat < bar_beats) {
                let count = bar_start + beat_in_bar;
                let millis = (count * 500.0) as u64;
                let beat = LinkBeat {
                    at: start + Duration::from_millis(millis),
                    bpm: 120.0,
                    beat_in_bar,
                    bar_beats,
                    past_whole: count % 1.0,
                };
                beats.push((millis, beat));
            }
        }
        beats
    }

    #[test]
    fn a_program_started_with_link_begins_on_the_same_beat_of_a_bar_and_then_keeps_to_its_beats() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let seven = in_7_8();
        let into_seven = TempoMap::at_60_bpm(&[], &[(4.0, meter(7, 8))]);
        let steady = TempoMap::steady(bpm(60.0));
        // (map, program beat of Play, its millisecond, the program beat it begins with, the
        // millisecond of that)
        for (name, map, from, pressed, first, begins) in [
            ("before the 1", &steady, 0.0, 3_300, 0.0, 4_000),
            ("just after the 1", &steady, 0.0, 4_120, 0.0, 4_000),
            ("too late for the 1", &steady, 0.0, 4_130, 0.0, 6_000),
            ("in a later bar", &steady, 32.6, 3_300, 32.0, 4_000),
            ("before the 3", &steady, 34.6, 2_300, 34.0, 3_000),
            ("just after the 3", &steady, 34.6, 3_120, 34.0, 3_000),
            ("too late for the 3", &steady, 34.6, 3_130, 34.0, 5_000),
            ("7/8", &seven, 0.0, 3_300, 0.0, 3_500),
            ("7/8 on a half", &seven, 0.0, 3_600, 0.0, 3_500),
            ("7/8 on the 2", &seven, 5.0, 3_300, 4.5, 4_000),
            (
                "7/8 from the second bar on",
                &into_seven,
                0.0,
                3_300,
                0.0,
                4_000,
            ),
        ] {
            let bar_beats = map.meter_at(from).beats_per_bar();
            let mut clock = BeatClock::External(ExternalClock::at_start(bpm(120.0)));
            clock.seek(from, map, start);
            let mut played = false;
            for (millis, beat) in link_beats(start, bar_beats, 8) {
                if millis > pressed && !played {
                    clock.play(map, at(pressed));
                    played = true;
                }
                follow(&mut clock, |external| {
                    external.on_link_beat(beat, bpm(120.0), map)
                });
                let wanted = first + (millis.saturating_sub(begins)) as f64 / 500.0;
                if played {
                    close(clock.program_beat_at(map, at(millis)), wanted, name);
                }
            }
        }
    }

    #[test]
    fn link_that_counted_another_bar_or_sends_nothing_holds_no_program_back_for_long() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let seven = &in_7_8();
        let mut clock = BeatClock::External(ExternalClock::at_start(bpm(120.0)));
        let (_, last) = link_beats(start, 4.0, 1)[3];
        follow(&mut clock, |external| {
            external.on_link_beat(last, bpm(120.0), seven)
        });
        // A program in 7/8 starts 100 ms after the 1 of its bar, which Lumeton hears only then.
        let mut without_link = clock;
        clock.play(seven, at(1_850));
        assert_eq!(clock.program_beat_at(seven, at(1_860)), 0.0);
        let (_, one) = link_beats(start, 3.5, 2)[4];
        follow(&mut clock, |external| {
            external.on_link_beat(one, bpm(120.0), seven)
        });
        close(
            clock.program_beat_at(seven, at(2_250)),
            1.0,
            "begun on the 1",
        );

        follow(&mut without_link, ExternalClock::without_link);
        without_link.play(seven, at(1_850));
        close(
            without_link.program_beat_at(seven, at(2_350)),
            1.0,
            "without Link",
        );
    }

    #[test]
    fn another_bar_of_link_moves_the_pads_but_the_program_only_onto_the_beat() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let program = &TempoMap::steady(bpm(60.0));
        let mut clock = BeatClock::External(ExternalClock::at_start(bpm(120.0)));
        clock.play(program, start);
        // At 2.6 s all stand on 5.2, and Link is on the third beat of its bar.
        let beat = LinkBeat {
            at: at(2_600),
            bpm: 120.0,
            beat_in_bar: 2.0,
            bar_beats: 4.0,
            past_whole: 0.0,
        };
        follow(&mut clock, |external| {
            external.on_link_beat(beat, bpm(120.0), program)
        });
        close(clock.beat_at(program, at(2_600)), 6.0, "effects");
        close(clock.program_beat_at(program, at(2_600)), 5.0, "program");
    }

    #[test]
    fn a_step_moves_the_program_by_a_beat_and_before_its_start_it_stands() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let program = &TempoMap::steady(bpm(60.0));
        // (millisecond of the step, step, the program beat then and a second later)
        for (millis, nudge, then, later) in [
            (2_600, Nudge::Back, 4.2, 6.2),
            (2_600, Nudge::Ahead, 6.2, 8.2),
            (100, Nudge::Back, 0.0, 1.2),
        ] {
            let mut clock = BeatClock::External(ExternalClock::at_start(bpm(120.0)));
            clock.play(program, start);
            follow(&mut clock, |external| {
                external.stepped(at(millis), nudge, 4.0)
            });
            close(clock.program_beat_at(program, at(millis)), then, "then");
            close(
                clock.program_beat_at(program, at(millis + 1_000)),
                later,
                "later",
            );
        }
    }

    #[test]
    fn the_pads_count_the_bars_of_the_program_once_it_has_passed_a_change_of_the_meter() {
        let start = Instant::now();
        let map = &in_7_8_from_beat_4();
        let mut clock = BeatClock::External(ExternalClock::at_start(bpm(60.0)));
        clock.play(map, start);
        // (second, beats into the bar, length of the bar)
        for (seconds, in_bar, length) in [(2.3, 2.3, 4.0), (4.2, 0.2, 3.5), (8.2, 0.7, 3.5)] {
            let at = start + Duration::from_secs_f64(seconds);
            let (beat_in_bar, bar_beats) = clock.beat_in_bar_at(map, at);
            close(beat_in_bar, in_bar, "place in the bar");
            assert_eq!(bar_beats, length, "second {seconds}");
        }
    }

    #[test]
    fn a_beat_from_outside_sets_tempo_and_phase_while_running_and_only_the_tempo_while_standing() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let running = ExternalBeat::at_start(bpm(120.0)).continued(start, true);
        // The source's beat falls 20 ms after Lumeton's, at 2.04. That becomes 2, and the new tempo
        // counts from there.
        let followed = running.on_beat(at(1_020), bpm(115.0));
        assert_eq!(followed.beat_at(at(1_020)), 2.0);
        assert!((followed.beat_at(at(1_020 + 60_000 / 115)) - 3.0).abs() < 1e-2);
        // A beat from before the change of the transport only sets the tempo.
        let restarted = followed
            .continued(at(4_000), false)
            .continued(at(5_000), true);
        let late = restarted.on_beat(at(4_990), bpm(118.0));
        assert_eq!(late.bpm(), bpm(118.0));
        assert_eq!(late.beat_at(at(5_000)), restarted.beat_at(at(5_000)));
        let stood = running.continued(at(1_700), false);
        let standing = stood.on_beat(at(1_800), bpm(126.0));
        assert_eq!(standing.beat_at(at(2_000)), 3.4);
        assert_eq!(standing.bpm(), bpm(126.0));
    }

    #[test]
    fn a_source_that_knows_its_bar_moves_the_effects_and_the_one_but_no_launch() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let running = ExternalBeat::at_start(bpm(120.0)).continued(start, true);
        // (length of the bar, millisecond of the beat, its place in the bar, the beat there of the
        // effects and of the launches)
        for (bar_beats, millis, beat_in_bar, beat, perform_beat) in [
            // At 2.6 s both are on 5.2, the second beat of a bar.
            (4.0, 2_600, 1.0, 5.0, 5.0),
            (4.0, 2_600, 2.0, 6.0, 5.0),
            (4.0, 2_600, 0.0, 4.0, 5.0),
            // Never before the first bar.
            (4.0, 150, 3.0, 3.0, 0.0),
            // In 7/8 the 1 comes half a beat after the last beat.
            (3.5, 5_240, 0.0, 10.5, 10.5),
        ] {
            let followed = running.on_beat_of_bar(at(millis), bpm(120.0), beat_in_bar, bar_beats);
            let name = format!("beat {beat_in_bar} of {bar_beats} at {millis} ms");
            let close = |value: f64, beat: f64| assert!((value - beat).abs() < 1e-9, "{name}");
            close(followed.beat_at(at(millis)), beat);
            close(followed.perform_beat_at(at(millis)), perform_beat);
            close(
                followed.bar_at(beat + 1e-6, bar_beats).start,
                beat - beat_in_bar,
            );
        }
    }

    #[test]
    fn a_heard_beat_moves_the_beats_of_the_source_until_it_starts_anew() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let running = ExternalBeat::at_start(bpm(120.0)).continued(start, true);
        // The clock beats on each half second, and the user hears the beat 200 ms after it.
        let heard = running.on_heard_beat(at(2_200));
        let on_the_clock = heard.on_beat(at(2_500), bpm(120.0));
        for (name, external) in [("heard", heard), ("on the clock", on_the_clock)] {
            for (millis, beat) in [(2_200, 4.0), (4_700, 9.0)] {
                let found = external.beat_at(at(millis));
                assert!((found - beat).abs() < 1e-9, "{name}, {millis} ms: {found}");
            }
        }
        let anew = heard.with_restarted_source().on_beat(at(2_500), bpm(120.0));
        assert!((anew.beat_at(at(2_500)) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_step_moves_effects_and_bars_by_a_beat_but_no_launch() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let running = ExternalBeat::at_start(bpm(120.0)).continued(start, true);
        // (millisecond, step, the beat after it)
        for (millis, nudge, beat) in [
            (2_600, Nudge::Back, 4.2),
            (2_600, Nudge::Ahead, 6.2),
            (100, Nudge::Back, 3.2),
        ] {
            let stepped = running.stepped(at(millis), nudge, 4.0);
            assert!(
                (stepped.beat_at(at(millis)) - beat).abs() < 1e-9,
                "{nudge:?}"
            );
            assert_eq!(
                stepped.perform_beat_at(at(millis)),
                running.perform_beat_at(at(millis))
            );
            // The next beat of the clock keeps the step.
            let followed = stepped.on_beat(at(millis), bpm(120.0));
            assert!((followed.beat_at(at(millis)) - beat.round()).abs() < 1e-9);
        }
    }

    #[test]
    fn a_nudge_bends_the_beat_while_it_lasts_and_leaves_tempo_and_seconds() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let running = ExternalBeat::at_start(bpm(120.0)).continued(start, true);
        // (nudge, the beat after a second of it)
        for (nudge, beat) in [(Nudge::Back, 3.8), (Nudge::Ahead, 4.2)] {
            let held = running.nudged(at(1_000), Some(nudge));
            let close = |value: f64, beat: f64| assert!((value - beat).abs() < 1e-9, "{nudge:?}");
            close(held.beat_at(at(1_000)), 2.0);
            close(held.beat_at(at(2_000)), beat);
            assert_eq!(held.bpm(), bpm(120.0));
            assert_eq!(held.seconds_at(at(2_000)), 2.0);
            let let_go = held.nudged(at(2_000), None);
            close(let_go.beat_at(at(2_000)), beat);
            close(let_go.beat_at(at(2_500)), beat + 1.0);
            // A tap in the middle of it still lands on its beat.
            close(held.on_beat(at(1_980), bpm(120.0)).beat_at(at(1_980)), 4.0);
        }
        let standing = running.continued(at(1_700), false);
        let standing = standing.nudged(at(1_800), Some(Nudge::Ahead));
        assert_eq!(standing.beat_at(at(2_600)), 3.4);
    }

    #[test]
    fn light_behind_the_clock_runs_on_evenly_through_beats_from_outside_and_seeks() {
        let start = Instant::now();
        let at = |millis| start + Duration::from_millis(millis);
        let program = &TempoMap::steady(bpm(120.0));
        let outside = ExternalClock::at_start(bpm(120.0));
        for (name, mut clock) in [
            ("program", BeatClock::STOPPED),
            ("outside", BeatClock::External(outside)),
        ] {
            clock.play(program, start);
            let mut before = None;
            for millis in (300..6_000).step_by(10) {
                if let BeatClock::External(external) = clock
                    && millis % 500 == 0
                {
                    clock = BeatClock::External(external.on_beat(at(millis), bpm(120.0), program));
                }
                // The first jump lands at 2 s, before the second seek.
                if [1_700, 2_300, 4_300].contains(&millis) {
                    clock.seek(40.0, program, at(millis));
                }
                if millis == 5_100 {
                    clock.go_to(16.2, program, at(millis));
                }
                let light = clock.perform_beat_at(program, at(millis - 200));
                if let Some(before) = before.replace(light) {
                    let step = light - before;
                    assert!((step - 0.02).abs() < 1e-6, "{name}, {millis} ms: {step}");
                }
            }
        }
    }
}
