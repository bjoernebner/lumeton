use crate::model::{ClipParameterRef, GroupMix, HueShift, MixerMaster, Scale, Speed};
use crate::runtime::clip::{ClipSource, CompiledArrangedClip, CompiledClip, PlayingClip};
use crate::runtime::live_parameter::{LiveCell, LiveParameter, LiveParameterKind};
use crate::runtime::perform::{CompiledPerform, PerformNow, TrackPerformView};
use crate::value::Percent;
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

/// A parameter of the clip a track plays now, as one number: a percent as a fraction of 1, a note
/// value in beats (`1` for 1/4), a scene by its index in the group.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ParameterSample {
    pub track_id: Uuid,
    pub clip_id: Uuid,
    pub parameter: ClipParameterRef,
    pub value: f64,
}

/// The clips of one track, in the arrangement and in the perform rows.
pub(crate) struct TrackClips {
    pub track_id: Uuid,
    /// Sorted by start.
    pub arrangement_clips: Vec<CompiledArrangedClip>,
    pub perform: CompiledPerform,
}

impl TrackClips {
    /// A flashed or launched perform clip, otherwise the arranged clip.
    pub(crate) fn playing_clip(
        &self,
        program_beat: f64,
        perform: PerformNow<'_>,
    ) -> Option<PlayingClip<'_>> {
        perform
            .playing(self.track_id, &self.perform)
            .map(|(_, playing)| playing)
            .or_else(|| self.clip_at(program_beat))
    }

    /// Arranged clips never overlap.
    fn clip_at(&self, beat: f64) -> Option<PlayingClip<'_>> {
        self.arrangement_clips
            .iter()
            .find(|placed| placed.contains(beat))
            .map(|placed| PlayingClip {
                clip: &placed.clip,
                clip_beat: beat - placed.start,
                source: ClipSource::Arrangement,
            })
    }

    /// In the arrangement or in a perform row.
    fn clip(&self, clip_id: Uuid) -> Option<&CompiledClip> {
        let arranged = self.arrangement_clips.iter().map(|placed| &placed.clip);
        let performed = self
            .perform
            .clips
            .iter()
            .flatten()
            .map(|placed| &placed.clip);
        arranged.chain(performed).find(|clip| clip.id == clip_id)
    }
}

/// The live mixer strip of a group.
pub(crate) struct GroupStrip {
    pub mute: LiveCell<bool>,
    pub solo: LiveCell<bool>,
    /// `None` for a Scene group.
    pub mix: Option<StripMix>,
}

pub(crate) struct StripMix {
    pub blend: LiveCell<Percent>,
    pub speed: LiveCell<Speed>,
    pub scale: LiveCell<Scale>,
}

impl StripMix {
    pub(crate) fn new(mix: GroupMix) -> Self {
        Self {
            blend: LiveCell::new(mix.blend),
            speed: LiveCell::new(mix.speed),
            scale: LiveCell::new(mix.scale),
        }
    }

    pub(crate) fn value(&self) -> GroupMix {
        GroupMix {
            blend: self.blend.value(),
            speed: self.speed.value(),
            scale: self.scale.value(),
        }
    }
}

pub(crate) struct MasterStrip {
    pub master_dim: LiveCell<Percent>,
    pub speed: LiveCell<Speed>,
    pub hue: LiveCell<HueShift>,
}

impl MasterStrip {
    pub(crate) fn new(master: MixerMaster) -> Self {
        Self {
            master_dim: LiveCell::new(master.master_dim),
            speed: LiveCell::new(master.speed),
            hue: LiveCell::new(master.hue),
        }
    }

    pub(crate) fn value(&self) -> MixerMaster {
        MixerMaster {
            master_dim: self.master_dim.value(),
            speed: self.speed.value(),
            hue: self.hue.value(),
        }
    }
}

/// The live mixer, including values that a running gesture has not stored in the show yet.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LiveMixer {
    pub master: MixerMaster,
    /// By group id, ascending.
    pub groups: Vec<LiveGroupMixer>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct LiveGroupMixer {
    pub group_id: Uuid,
    #[serde(flatten)]
    pub mix: GroupMix,
}

/// The half of a compiled program that the session and the frame thread share: the clips with their
/// live values and the mixer strips. A knob stores into an atomic cell; a change of the show
/// replaces both halves. The other half is [`CompiledShow`], which only the frame thread owns.
///
/// [`CompiledShow`]: crate::runtime::CompiledShow
pub(crate) struct LiveProgram {
    /// In the order of the tracks of its `CompiledShow`.
    tracks: Vec<TrackClips>,
    /// By group id, so the mixer comes out in a fixed order.
    strips: BTreeMap<Uuid, GroupStrip>,
    master: MasterStrip,
}

impl LiveProgram {
    pub(crate) fn new(
        tracks: Vec<TrackClips>,
        strips: BTreeMap<Uuid, GroupStrip>,
        master: MasterStrip,
    ) -> Self {
        Self {
            tracks,
            strips,
            master,
        }
    }

    pub(crate) fn strip(&self, group_id: Uuid) -> Option<&GroupStrip> {
        self.strips.get(&group_id)
    }

    pub(crate) fn master(&self) -> &MasterStrip {
        &self.master
    }

    pub(crate) fn tracks(&self) -> &[TrackClips] {
        &self.tracks
    }

    pub(crate) fn track(&self, track_id: Uuid) -> Option<&TrackClips> {
        self.tracks.iter().find(|track| track.track_id == track_id)
    }

    pub(crate) fn mixer(&self) -> LiveMixer {
        LiveMixer {
            master: self.master.value(),
            groups: self
                .strips
                .iter()
                .filter_map(|(group_id, strip)| {
                    strip.mix.as_ref().map(|mix| LiveGroupMixer {
                        group_id: *group_id,
                        mix: mix.value(),
                    })
                })
                .collect(),
        }
    }

    pub(crate) fn any_soloed(&self) -> bool {
        self.strips.values().any(|strip| strip.solo.value())
    }

    /// The blend and every parameter of the clip each track plays now.
    pub(crate) fn samples(
        &self,
        program_beat: f64,
        perform: PerformNow<'_>,
    ) -> Vec<ParameterSample> {
        let mut samples = Vec::new();
        for track in &self.tracks {
            let Some(playing) = track.playing_clip(program_beat, perform) else {
                continue;
            };
            let content_beat = playing.content_beat();
            let sample = |parameter: ClipParameterRef, value: f64| ParameterSample {
                track_id: track.track_id,
                clip_id: playing.clip.id,
                parameter,
                value,
            };
            if let Some(blend) = &playing.clip.blend {
                let value = f64::from(blend.value(content_beat).fraction());
                samples.push(sample(ClipParameterRef::Blend, value));
            }
            for (reference, parameter) in &playing.clip.parameters {
                samples.push(sample(*reference, parameter.number(content_beat)));
            }
        }
        samples
    }

    pub(crate) fn performs(&self, perform: PerformNow<'_>) -> Vec<TrackPerformView> {
        self.tracks
            .iter()
            .filter_map(|track| {
                let track_id = track.track_id;
                let playing = perform.playing(track_id, &track.perform);
                let row = playing.map(|(row, _)| row);
                let underneath = perform.playing_underneath(track_id, &track.perform);
                let waiting = perform.waiting(track_id).map(Into::into);
                (playing.is_some() || waiting.is_some()).then(|| TrackPerformView {
                    track_id,
                    row,
                    covered_row: underneath
                        .map(|(row, _)| row)
                        .filter(|under| row != Some(*under)),
                    clip_beat: playing.map(|(_, clip)| clip.clip_beat),
                    waiting,
                })
            })
            .collect()
    }

    pub(crate) fn parameter(
        &self,
        track_id: Uuid,
        clip_id: Uuid,
        parameter: ClipParameterRef,
    ) -> Option<&LiveParameterKind> {
        self.track(track_id)?.clip(clip_id)?.parameter(parameter)
    }

    /// `None` for a Scene clip, which has no blend.
    pub(crate) fn clip_blend(
        &self,
        track_id: Uuid,
        clip_id: Uuid,
    ) -> Option<&LiveParameter<Percent>> {
        self.track(track_id)?.clip(clip_id)?.blend.as_ref()
    }
}
