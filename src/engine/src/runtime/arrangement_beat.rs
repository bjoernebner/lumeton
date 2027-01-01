use super::{TempoMap, Transport};

/// Where the arrangement stands while a tempo from outside leads, in beats of the program. It
/// counts on the perform beat of the [`ExternalBeat`](super::ExternalBeat), so it runs, stands and
/// bends with the pads.
///
/// A source only moves it onto the nearest beat, never to another place in the bar: Link counts
/// bars of one length, and after a change of the meter its 1 lies elsewhere than that of the
/// program.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ArrangementBeat {
    /// The program beat it begins on. It stands there until the count gets to it.
    from: f64,
    /// How far the program beat is ahead of the perform beat.
    ahead: f64,
    jump: Option<BeatJump>,
    /// A program beat on which the source counts a whole beat. `None` until its first beat after a
    /// start or another source: that beat goes onto the grid of the program.
    source_origin: Option<f64>,
    /// The perform beat of the Play that waits for the source to get to the same place of a bar.
    waits_since: Option<f64>,
}

/// A seek while playing, in program beats.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BeatJump {
    leaves: f64,
    lands: f64,
}

/// How a beat of the source lies to the music.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct SourceBeat {
    /// How far it falls past a beat of the music.
    pub past_beat: f64,
    /// How far the source is past a whole beat of its own count. In 7/8 every second bar begins on
    /// a half.
    pub past_whole: f64,
}

/// A beat of a source that knows its bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BeatOfBar {
    /// The perform beat on which it fell.
    pub perform_beat: f64,
    pub beat_in_bar: f64,
    pub bar_beats: f64,
    /// See [`SourceBeat::past_whole`].
    pub past_whole: f64,
}

impl ArrangementBeat {
    /// Stands on `beat`.
    pub(crate) fn standing_at(beat: f64, perform_beat: f64) -> Self {
        Self {
            from: beat,
            ahead: beat - perform_beat,
            ..Self::default()
        }
    }

    /// The program beat it began on, or on which the last seek landed.
    pub(crate) fn began_at(&self, perform_beat: f64) -> f64 {
        self.landed(perform_beat).from
    }

    /// Without the jump.
    fn running_at(&self, perform_beat: f64) -> f64 {
        // `ahead` is rounded, and the start of a clip must not read as the beat before it.
        (perform_beat + self.ahead).max(self.from)
    }

    pub(crate) fn beat_at(&self, perform_beat: f64) -> f64 {
        let running = self.running_at(perform_beat);
        match self.jump {
            Some(jump) if running >= jump.leaves => jump.lands + (running - jump.leaves),
            _ => running,
        }
    }

    /// Where a waiting seek will land.
    pub(crate) fn pending_jump_at(&self, perform_beat: f64) -> Option<f64> {
        self.jump
            .filter(|jump| self.running_at(perform_beat) < jump.leaves)
            .map(|jump| jump.lands)
    }

    /// The same position, with a jump that is over left behind.
    fn landed(self, perform_beat: f64) -> Self {
        let Some(jump) = self.jump else {
            return self;
        };
        if self.pending_jump_at(perform_beat).is_some() {
            return self;
        }
        let jumped = jump.lands - jump.leaves;
        Self {
            from: jump.lands,
            ahead: self.ahead + jumped,
            jump: None,
            source_origin: self.source_origin.map(|origin| origin + jumped),
            ..self
        }
    }

    /// Jumps on the next beat to the start of the beat that holds `beat`. A later seek replaces a
    /// waiting jump.
    pub(crate) fn sought(self, beat: f64, perform_beat: f64, tempo_map: &TempoMap) -> Self {
        let landed = self.landed(perform_beat);
        let now = landed.beat_at(perform_beat);
        Self {
            jump: Some(BeatJump {
                leaves: tempo_map.bar_at(now).grid_beat_at_or_after(now),
                lands: tempo_map.bar_at(beat).grid_beat_at_or_before(beat),
            }),
            ..landed
        }
    }

    /// Jumps to `beat` at once. What is known about the beats of the source is over.
    pub(crate) fn jumped_to(self, beat: f64, perform_beat: f64) -> Self {
        let landed = self.landed(perform_beat);
        // It runs from here on, also if it still stood on its first beat.
        let running = Self {
            ahead: landed.running_at(perform_beat) - perform_beat,
            source_origin: None,
            waits_since: None,
            ..landed
        };
        Self {
            jump: Some(BeatJump {
                leaves: running.running_at(perform_beat),
                lands: beat,
            }),
            ..running
        }
    }

    /// A waiting jump moves onto the grid of another map.
    pub(crate) fn on_map(self, perform_beat: f64, tempo_map: &TempoMap) -> Self {
        match self.pending_jump_at(perform_beat) {
            Some(lands) => self.sought(lands, perform_beat, tempo_map),
            None => self,
        }
    }

    /// The source begins anew or is another one.
    pub(crate) fn with_restarted_source(self) -> Self {
        Self {
            source_origin: None,
            waits_since: None,
            ..self
        }
    }

    /// The source counts a whole beat on the program beat `origin`.
    pub(crate) fn with_source_origin(self, origin: f64) -> Self {
        Self {
            // A jump moves the origin along.
            source_origin: Some(
                self.jump
                    .map_or(origin, |jump| origin + jump.leaves - jump.lands),
            ),
            ..self
        }
    }

    /// A beat of the source fell, which moved the perform beat from `before` to `after`. The
    /// program goes to the nearest of its own beats.
    pub(crate) fn on_source_beat(
        self,
        before: f64,
        after: f64,
        source: SourceBeat,
        tempo_map: &TempoMap,
    ) -> Self {
        let landed = self.landed(before);
        // Before its start it counts too, so it begins on a beat of the source.
        let beat = before + landed.ahead;
        let nearest = match landed.source_origin {
            Some(origin) => {
                let whole = origin + source.past_whole;
                whole + (beat - whole).round()
            }
            None => nearest_grid_beat(beat - source.past_beat, tempo_map) + source.past_beat,
        };
        // Halfway between two beats, pads and program must not go to different sides.
        let drift = after - before;
        let to = if (nearest - beat - drift).abs() > 0.999 {
            beat + drift
        } else {
            nearest
        };
        Self {
            from: landed.from.min(to).max(0.0),
            ahead: to - after,
            source_origin: Some(to - source.past_whole),
            waits_since: None,
            ..landed
        }
    }

    /// The user moves the program by whole beats against the source. Before its start it stands
    /// until the count gets there.
    pub(crate) fn stepped(self, perform_beat: f64, beats: f64) -> Self {
        let landed = self.landed(perform_beat);
        let beat = perform_beat + landed.ahead + beats;
        Self {
            from: landed.from.min(beat).max(0.0),
            ahead: landed.ahead + beats,
            ..landed
        }
    }

    /// Play was pressed at `pressed`, and the source knows its bar: the program begins with the
    /// beat it stands in, and waits until the source is on the same beat of a bar. A press at most
    /// [`Transport::LAUNCH_TOLERANCE_BEATS`] after that beat still counts for it. `last` is the last
    /// beat of the source, `None` when it counted bars of another length.
    pub(crate) fn waiting_for_source(
        self,
        pressed: f64,
        last: Option<BeatOfBar>,
        bar_beats: f64,
        tempo_map: &TempoMap,
    ) -> Self {
        let from = tempo_map
            .bar_at(self.from)
            .grid_beat_at_or_before(self.from);
        let waiting = Self {
            from,
            waits_since: Some(pressed),
            ..self
        };
        match last {
            Some(last) => waiting.begun_with_source(pressed, last, tempo_map),
            // The source counts its first beat in the new length within a few milliseconds. Until
            // then the beat to wait for is at most a bar away.
            None => Self {
                ahead: from - (pressed + bar_beats),
                ..waiting
            },
        }
    }

    fn begun_with_source(self, pressed: f64, last: BeatOfBar, tempo_map: &TempoMap) -> Self {
        let beat_in_bar = self.from - tempo_map.bar_at(self.from).start;
        let earliest = pressed - Transport::LAUNCH_TOLERANCE_BEATS;
        // From the last beat of the source to the same beat of its bar, then on by whole bars.
        let to_same_beat = beat_in_bar - last.beat_in_bar;
        let bars = ((earliest - last.perform_beat - to_same_beat) / last.bar_beats).ceil();
        let beats_later = to_same_beat + bars * last.bar_beats;
        Self {
            ahead: self.from - (last.perform_beat + beats_later),
            source_origin: Some(self.from - (last.past_whole + beats_later)),
            waits_since: Some(pressed),
            ..self
        }
    }

    /// As long as the program waits, a beat of the source says anew when it begins. `drift` is how
    /// far the beat moved the perform beat. `None` once the program runs.
    pub(crate) fn still_waiting(
        self,
        before: f64,
        drift: f64,
        last: BeatOfBar,
        tempo_map: &TempoMap,
    ) -> Option<Self> {
        let pressed = self.waits_since?;
        let waiting = self.landed(before);
        // The beat it waits for comes when the program begins or a little later.
        (before + waiting.ahead < waiting.from + 0.5)
            .then(|| waiting.begun_with_source(pressed + drift, last, tempo_map))
    }
}

pub(super) fn nearest_grid_beat(beat: f64, tempo_map: &TempoMap) -> f64 {
    let bar = tempo_map.bar_at(beat);
    let (before, after) = (
        bar.grid_beat_at_or_before(beat),
        bar.grid_beat_at_or_after(beat),
    );
    if beat - before < after - beat {
        before
    } else {
        after
    }
}
