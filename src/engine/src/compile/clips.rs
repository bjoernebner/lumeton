use crate::model::{
    Clip, ClipContent, ClipParameter, ClipParameterRef, Group, ParameterSetting, Program, Show,
    ShowError, Track,
};
use crate::runtime::{
    CompiledArrangedClip, CompiledClip, CompiledPerform, CompiledPerformClip, GroupStrip, LiveCell,
    LivePacked, LiveParameter, LiveParameterKind, LiveProgram, MasterStrip, StripMix, TrackClips,
};
use crate::value::{Hue, Step};
use uuid::Uuid;

/// The clips of every track, in order, with the mixer strips of every group and the master.
pub(super) fn live_program(show: &Show, program: &Program) -> Result<LiveProgram, ShowError> {
    let strips = show
        .all_groups()
        .map(|group| {
            let strip = GroupStrip {
                mute: LiveCell::new(group.muted),
                solo: LiveCell::new(group.soloed),
                mix: group.mix().map(StripMix::new),
            };
            (group.id, strip)
        })
        .collect();
    let tracks = program
        .tracks
        .iter()
        .map(|track| track_clips(show, track))
        .collect::<Result<_, _>>()?;
    Ok(LiveProgram::new(
        tracks,
        strips,
        MasterStrip::new(show.master()),
    ))
}

fn track_clips(show: &Show, track: &Track) -> Result<TrackClips, ShowError> {
    let group = show.group(track.group_id)?;
    let mut arrangement_clips = track
        .arrangement_clips
        .iter()
        .map(|placed| {
            Ok(CompiledArrangedClip {
                start: placed.start,
                clip: clip(show, group, track.id, &placed.clip)?,
            })
        })
        .collect::<Result<Vec<_>, ShowError>>()?;
    arrangement_clips.sort_by(|left, right| left.start.total_cmp(&right.start));
    let perform_clips = track
        .perform_clips
        .iter()
        .map(|row| {
            row.as_ref()
                .map(|placed| {
                    Ok(CompiledPerformClip {
                        play: placed.play,
                        clip: clip(show, group, track.id, &placed.clip)?,
                    })
                })
                .transpose()
        })
        .collect::<Result<_, ShowError>>()?;
    Ok(TrackClips {
        track_id: track.id,
        arrangement_clips,
        perform: CompiledPerform {
            clips: perform_clips,
        },
    })
}

/// The live parameters come in the order in which the plan reads them. A Scene clip has one, the
/// scene, counted in the order of the group's scenes.
fn clip(
    show: &Show,
    group: &Group,
    track_id: Uuid,
    model: &Clip,
) -> Result<CompiledClip, ShowError> {
    let (effect_key, parameters) = match &model.content {
        ClipContent::Effect(played) => {
            let effect = show.effect(played.effect_id)?;
            let parameters = effect
                .parameters()
                .map(|parameter| {
                    let id = parameter.id;
                    let missing = ShowError::ParameterMissing {
                        clip_id: model.id,
                        parameter_id: id,
                    };
                    let held = played.parameters.get(&id).ok_or(missing)?;
                    Ok((ClipParameterRef::Parameter(id), kind(held, parameter.hue)))
                })
                .collect::<Result<_, ShowError>>()?;
            (played.effect_id, parameters)
        }
        ClipContent::Scene(clip_scene) => {
            let scene_ids: Vec<Uuid> = group.scenes().iter().map(|scene| scene.id).collect();
            let index = |picked: Uuid| {
                scene_ids
                    .iter()
                    .position(|id| *id == picked)
                    .and_then(|index| i32::try_from(index).ok())
                    .map(Step::new)
                    .ok_or(ShowError::SceneOfAnotherGroup {
                        clip_id: model.id,
                        scene_id: picked,
                        group_id: group.id,
                    })
            };
            let parameter = LiveParameterKind::Scene {
                picked: live_parameter(&clip_scene.scene_id.try_map_values(index)?),
                scene_ids,
            };
            (track_id, vec![(ClipParameterRef::Scene, parameter)])
        }
    };
    Ok(CompiledClip {
        id: model.id,
        length: model.length,
        offset: model.offset,
        fade_in: model.fade_in,
        fade_out: model.fade_out,
        blend: model.blend().map(live_parameter),
        blend_mode: model.blend_mode,
        mode: model.mode(),
        effect_key,
        parameters,
    })
}

fn live_parameter<T: LivePacked>(model: &ParameterSetting<T>) -> LiveParameter<T> {
    match model {
        ParameterSetting::Value(value) => LiveParameter::Value(LiveCell::new(*value)),
        ParameterSetting::Curve(curve) => LiveParameter::Curve(curve.into()),
    }
}

/// `hue` makes a curve glide the shorter way around the color circle.
fn kind(parameter: &ClipParameter, hue: bool) -> LiveParameterKind {
    match parameter {
        ClipParameter::Percent(setting) if hue => {
            LiveParameterKind::Hue(live_parameter(&setting.map_values(Hue)))
        }
        ClipParameter::Percent(setting) => LiveParameterKind::Percent(live_parameter(setting)),
        ClipParameter::Milliseconds(setting) => {
            LiveParameterKind::Milliseconds(live_parameter(setting))
        }
        ClipParameter::Step(setting) => LiveParameterKind::Step(live_parameter(setting)),
        ClipParameter::NoteValue(setting) => LiveParameterKind::NoteValue(live_parameter(setting)),
    }
}

#[cfg(test)]
mod tests {
    use super::kind;
    use crate::model::{Automation, ClipParameter, ParameterSetting};
    use crate::value::{AutomationKey, Percent, Segment, Value};

    /// From blue (0.625) at beat 0 to red (0) at beat 16.
    fn blue_to_red() -> ClipParameter {
        let key = |beat: f64, fraction: f32| AutomationKey {
            beat,
            value: Percent::from_fraction(fraction),
            out_segment: Segment::Linear,
        };
        let curve = Automation::new(vec![key(0.0, 0.625), key(16.0, 0.0)]).unwrap();
        ClipParameter::Percent(ParameterSetting::Curve(curve))
    }

    fn half_way(hue: bool) -> f32 {
        let Value::Percent(value) = kind(&blue_to_red(), hue).value(8.0) else {
            panic!("a percent curve gives a percent");
        };
        value.fraction()
    }

    #[test]
    fn only_the_curve_of_a_hue_takes_the_shorter_way_around_the_circle() {
        // A hue passes magenta on its way to red.
        assert!((half_way(true) - 0.8125).abs() < 1e-6);
        assert!((half_way(false) - 0.3125).abs() < 1e-6);
    }
}
