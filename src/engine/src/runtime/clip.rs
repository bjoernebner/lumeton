use crate::model::{BlendMode, ClipParameterRef, Mode};
use crate::node::ClockPosition;
use crate::runtime::TempoMap;
use crate::runtime::live_parameter::{LiveParameter, LiveParameterKind};
use crate::runtime::tick::FramePosition;
use crate::value::Percent;
use serde::Serialize;
use ts_rs::TS;
use uuid::Uuid;

/// A clip in its own time, which starts at 0, with its content and the live values of its
/// parameters.
pub(crate) struct CompiledClip {
    pub id: Uuid,
    pub length: f64,
    pub offset: f64,
    pub fade_in: f64,
    pub fade_out: f64,
    /// `None` for a Scene clip, which plays fully.
    pub blend: Option<LiveParameter<Percent>>,
    pub blend_mode: BlendMode,
    /// The compiled track holds the places per mode.
    pub mode: Mode,
    /// The key in [`CompiledShow::effects`](crate::runtime::CompiledShow): the id of the effect, or
    /// of the track for a Scene clip.
    pub effect_key: Uuid,
    /// In the order in which the plan reads them. A Scene clip has one, the scene.
    pub parameters: Vec<(ClipParameterRef, LiveParameterKind)>,
}

impl CompiledClip {
    /// The beat its curves count from.
    pub(crate) fn content_beat(&self, clip_beat: f64) -> f64 {
        self.offset + clip_beat
    }

    pub(crate) fn fade(&self, clip_beat: f64) -> Percent {
        let rising = ramp(clip_beat, self.fade_in);
        let falling = ramp(self.length - clip_beat, self.fade_out);
        Percent::from_fraction(rising.min(falling) as f32)
    }

    /// The fade that holds the clip back at `clip_beat`, if any.
    pub(crate) fn fade_edge(&self, clip_beat: f64) -> Option<FadeEdge> {
        let rising = ramp(clip_beat, self.fade_in);
        let falling = ramp(self.length - clip_beat, self.fade_out);
        if rising.min(falling) >= 1.0 {
            None
        } else if rising <= falling {
            Some(FadeEdge::In)
        } else {
            Some(FadeEdge::Out)
        }
    }

    pub(crate) fn blend_at(&self, clip_beat: f64) -> Percent {
        self.blend.as_ref().map_or(Percent::ONE, |blend| {
            blend.value(self.content_beat(clip_beat))
        })
    }

    /// The blend times the fades.
    pub(crate) fn strength(&self, clip_beat: f64) -> Percent {
        self.blend_at(clip_beat).multiply_with(self.fade(clip_beat))
    }

    /// The blend is not among them.
    pub(crate) fn parameter(&self, parameter: ClipParameterRef) -> Option<&LiveParameterKind> {
        self.parameters
            .iter()
            .find(|(reference, _)| *reference == parameter)
            .map(|(_, parameter)| parameter)
    }

    /// Without fades and parameters.
    #[cfg(test)]
    pub(crate) fn of_length(length: f64) -> Self {
        use crate::runtime::live_parameter::LiveCell;
        Self {
            id: Uuid::new_v4(),
            length,
            offset: 0.0,
            fade_in: 0.0,
            fade_out: 0.0,
            blend: Some(LiveParameter::Value(LiveCell::new(Percent::ONE))),
            blend_mode: BlendMode::Override,
            mode: Mode::Point {},
            effect_key: Uuid::nil(),
            parameters: Vec::new(),
        }
    }
}

pub(crate) struct CompiledArrangedClip {
    pub start: f64,
    pub clip: CompiledClip,
}

impl CompiledArrangedClip {
    pub(crate) fn contains(&self, beat: f64) -> bool {
        self.start <= beat && beat < self.start + self.clip.length
    }
}

/// A pad launched in Perform takes the track over from the arrangement.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum ClipSource {
    Arrangement,
    Pad,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) enum FadeEdge {
    In,
    Out,
}

/// The clip a track plays now, and how far into it the track is.
#[derive(Clone, Copy)]
pub(crate) struct PlayingClip<'a> {
    pub clip: &'a CompiledClip,
    pub clip_beat: f64,
    pub source: ClipSource,
}

impl PlayingClip<'_> {
    /// The blend times the fades, now.
    pub(crate) fn strength(&self) -> Percent {
        self.clip.strength(self.clip_beat)
    }

    /// The blend without the fades, now.
    pub(crate) fn blend(&self) -> Percent {
        self.clip.blend_at(self.clip_beat)
    }

    pub(crate) fn fade(&self) -> Percent {
        self.clip.fade(self.clip_beat)
    }

    pub(crate) fn fade_edge(&self) -> Option<FadeEdge> {
        self.clip.fade_edge(self.clip_beat)
    }

    pub(crate) fn content_beat(&self) -> f64 {
        self.clip.content_beat(self.clip_beat)
    }

    /// The clock the clip's effect reads. In the arrangement it starts with the clip's content, so
    /// a clip looks the same wherever it lies. Pads all read `tempo`, so they stay on one beat
    /// whenever they are pressed.
    ///
    /// Only the tempos of the program say how many seconds of a clip have passed. With a tempo from
    /// outside its seconds are those of the pads: counted back at the current tempo, they would jump
    /// with every small change of it.
    pub(crate) fn effect_clock(
        &self,
        FramePosition {
            program_beat,
            program_tempo,
            tempo,
            ..
        }: FramePosition,
        tempo_map: &TempoMap,
    ) -> ClockPosition {
        if self.source == ClipSource::Pad {
            return tempo;
        }
        let beat = self.content_beat();
        let seconds = if program_tempo {
            tempo_map.seconds_at(program_beat) - tempo_map.seconds_at(program_beat - beat)
        } else {
            tempo.seconds
        };
        ClockPosition { beat, seconds }
    }
}

/// 0 at the edge of the clip, 1 after `fade` beats, always 1 without a fade.
fn ramp(beats_from_edge: f64, fade: f64) -> f64 {
    if fade > 0.0 {
        (beats_from_edge / fade).min(1.0)
    } else {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip() -> CompiledClip {
        CompiledClip {
            offset: 2.0,
            fade_in: 4.0,
            fade_out: 2.0,
            ..CompiledClip::of_length(16.0)
        }
    }

    #[test]
    fn a_clip_plays_its_content_once_from_the_offset() {
        assert_eq!(clip().content_beat(0.0), 2.0);
        assert_eq!(clip().content_beat(5.5), 7.5);
    }

    #[test]
    fn a_time_cycle_in_a_clip_keeps_real_time_when_the_outside_tempo_wavers() {
        let program = TempoMap::steady(crate::value::Bpm::try_from(60.0).unwrap());
        let clip = clip();
        let seconds_at = |program_tempo, program_beat: f64, seconds| {
            let playing = PlayingClip {
                clip: &clip,
                clip_beat: program_beat - 16.0,
                source: ClipSource::Arrangement,
            };
            let position = FramePosition {
                program_beat,
                program_tempo,
                tempo: ClockPosition { beat: 0.0, seconds },
                playing: true,
            };
            playing.effect_clock(position, &program).seconds
        };
        // The program's own tempo counts from the content of the clip, two beats before its start.
        assert_eq!(seconds_at(true, 20.0, 50.0), 6.0);
        // One second at about 120 bpm.
        let passed = seconds_at(false, 22.01, 51.0) - seconds_at(false, 20.0, 50.0);
        assert_eq!(passed, 1.0);
    }

    #[test]
    fn fades_rise_from_the_start_and_fall_toward_the_end() {
        let faded = clip();
        assert_eq!(faded.fade(0.0), Percent::ZERO);
        assert_eq!(faded.fade(2.0), Percent::HALF);
        assert_eq!(faded.fade(8.0), Percent::ONE);
        assert_eq!(faded.fade(15.0), Percent::HALF);
        // (beat, the fade that holds the clip back)
        for (beat, edge) in [
            (2.0, Some(FadeEdge::In)),
            (8.0, None),
            (15.0, Some(FadeEdge::Out)),
        ] {
            assert_eq!(faded.fade_edge(beat), edge, "beat {beat}");
        }
        let arranged = CompiledArrangedClip {
            start: 16.0,
            clip: faded,
        };
        assert!(arranged.contains(16.0) && !arranged.contains(32.0));
    }
}
