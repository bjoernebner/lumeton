//! The live console. A message is checked here, enters the show where the show keeps the value, and
//! acts on the light at once through a live cell. Its `ConsoleRole` says what it does to the show
//! and to undo.

use super::held_lights::{check_channel_test, check_head_aim, check_highlight};
use super::{InputSource, RendererUpdate, Session, TapError};
use crate::compile::ChannelTestError;
use crate::model::{ClipParameterRef, FixedValue, ObjectKind, Show, ShowError, Track};
use crate::protocol::ConsoleMessage;
use crate::runtime::TempoMap;
use crate::runtime::Transport;
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
pub enum ConsoleMessageError {
    #[error("Beat must be at least 0, not {0}.")]
    NegativeBeat(f64),
    #[error("Beat {0:e} lies more than a day into the program.")]
    SeekTooFar(f64),
    #[error("Cue row {row} lies past the last perform row {last}.", last = Track::MAX_PERFORM_ROWS - 1)]
    CueRowOutOfRange { row: usize },
    #[error("Track {0} is not in the program that plays; a pad launches and stops only there.")]
    TrackNotInActiveProgram(Uuid),
    #[error("Row {row} of track {track_id} holds no perform clip.")]
    EmptyPerformRow { track_id: Uuid, row: usize },
    #[error("Fixture {0} is not on the stage the show plays on.")]
    FixtureNotOnStage(Uuid),
    #[error("Fixture {0} is listed twice among the highlighted fixtures.")]
    HighlightedTwice(Uuid),
    #[error(transparent)]
    ChannelTest(#[from] ChannelTestError),
    #[error("Fixture {0} has no pan and tilt to aim.")]
    FixtureWithoutHead(Uuid),
    #[error(
        "Fixture {fixture_id} cannot turn its {axis} to {degrees}°; it travels from {from_deg}° to {to_deg}°."
    )]
    AimOutsideTravel {
        fixture_id: Uuid,
        axis: &'static str,
        degrees: f64,
        from_deg: f64,
        to_deg: f64,
    },
    #[error("Group {0} has no live mixer strip yet; the show that plays does not hold it.")]
    GroupNotLive(Uuid),
    #[error(
        "Clip {clip_id}, {parameter}: no live value yet; the show that plays does not hold it."
    )]
    ParameterNotLive {
        clip_id: Uuid,
        parameter: ClipParameterRef,
    },
    #[error("Library effect {id} cannot be previewed: {reason}")]
    LibraryEffectUnreadable { id: Uuid, reason: String },
    #[error("Effect {id} cannot be previewed: {reason}")]
    EffectNotCompiled { id: Uuid, reason: String },
    #[error("Clip {0} plays a scene, which has no effect to preview.")]
    SceneClipWithoutPreview(Uuid),
    #[error("No controller with pads or columns is connected, so there is no bank to move.")]
    BankWithoutController,
    #[error("Group {0} is listed twice among the blind groups.")]
    BlindGroupTwice(Uuid),
    #[error(transparent)]
    Tap(#[from] TapError),
    #[error(transparent)]
    Show(#[from] ShowError),
}

/// Checks a live-only message before it touches anything. The others are checked by
/// [`show_with_message`].
pub(super) fn check_console_message(
    show: &Show,
    active_program: Uuid,
    active_stage: Uuid,
    tempo_map: &TempoMap,
    message: &ConsoleMessage,
) -> Result<(), ConsoleMessageError> {
    match message {
        ConsoleMessage::Blackout { .. }
        | ConsoleMessage::Play {}
        | ConsoleMessage::Pause {}
        | ConsoleMessage::Stop {}
        | ConsoleMessage::FxChainFocus { .. }
        | ConsoleMessage::EffectPreview { .. }
        | ConsoleMessage::PerformStopAll {}
        | ConsoleMessage::Bank { .. }
        | ConsoleMessage::HeadAim { angles: None, .. }
        | ConsoleMessage::ChannelTest { tested: None }
        // A release without a flash does nothing, because the program may have changed while the
        // key was held.
        | ConsoleMessage::PerformRelease { .. } => Ok(()),
        ConsoleMessage::Highlight { fixture_ids } => {
            check_highlight(show, active_stage, fixture_ids)
        }
        ConsoleMessage::Blind { group_ids } => {
            for (place, group_id) in group_ids.iter().enumerate() {
                show.group(*group_id)?;
                if group_ids.iter().take(place).any(|id| id == group_id) {
                    return Err(ConsoleMessageError::BlindGroupTwice(*group_id));
                }
            }
            Ok(())
        }
        ConsoleMessage::ChannelTest {
            tested: Some(tested),
        } => check_channel_test(show, active_stage, *tested),
        ConsoleMessage::HeadAim {
            fixture_id,
            angles: Some(angles),
        } => check_head_aim(show, active_stage, *fixture_id, *angles),
        ConsoleMessage::PerformCueLaunch { row, .. }
        | ConsoleMessage::PerformCueRelease { row } => {
            if *row < Track::MAX_PERFORM_ROWS {
                Ok(())
            } else {
                Err(ConsoleMessageError::CueRowOutOfRange { row: *row })
            }
        }
        ConsoleMessage::Seek { beat } => {
            if *beat < 0.0 {
                Err(ConsoleMessageError::NegativeBeat(*beat))
            } else if tempo_map.seconds_at(*beat) > Transport::MAX_SEEK_SECONDS {
                Err(ConsoleMessageError::SeekTooFar(*beat))
            } else {
                Ok(())
            }
        }
        ConsoleMessage::PerformLaunch { track_id, row, .. } => {
            let track = active_track(show, active_program, *track_id)?;
            match track.perform_clips.get(*row) {
                Some(Some(_)) => Ok(()),
                _ => Err(ConsoleMessageError::EmptyPerformRow {
                    track_id: *track_id,
                    row: *row,
                }),
            }
        }
        ConsoleMessage::PerformStop { track_id } => {
            active_track(show, active_program, *track_id).map(|_| ())
        }
        ConsoleMessage::MasterDim { .. }
        | ConsoleMessage::MasterSpeed { .. }
        | ConsoleMessage::MasterHue { .. }
        | ConsoleMessage::Speed { .. }
        | ConsoleMessage::Scale { .. }
        | ConsoleMessage::AudioVolume { .. }
        | ConsoleMessage::AudioMute { .. }
        | ConsoleMessage::Lock { .. }
        | ConsoleMessage::Mute { .. }
        | ConsoleMessage::Solo { .. }
        | ConsoleMessage::Blend { .. }
        | ConsoleMessage::ParameterValue { .. }
        | ConsoleMessage::ParameterCurve { .. }
        | ConsoleMessage::TapTempo {}
        | ConsoleMessage::Nudge { .. }
        | ConsoleMessage::TappedTempo { .. }
        | ConsoleMessage::GestureEnd {} => Ok(()),
    }
}

/// The track of a pad. Pads of other programs have nothing to launch.
fn active_track(
    show: &Show,
    active_program: Uuid,
    track_id: Uuid,
) -> Result<&Track, ConsoleMessageError> {
    let in_active_program = show
        .programs()
        .iter()
        .filter(|program| program.id == active_program)
        .flat_map(|program| program.tracks.iter())
        .find(|track| track.id == track_id);
    match in_active_program {
        Some(track) => Ok(track),
        None if show.has_track(track_id) => {
            Err(ConsoleMessageError::TrackNotInActiveProgram(track_id))
        }
        None => Err(ShowError::NotFound {
            kind: ObjectKind::Track,
            id: track_id,
        }
        .into()),
    }
}

/// `show` with the value of the message, or the reason it breaks a rule. A live-only message
/// changes nothing.
pub(super) fn show_with_message(
    show: Show,
    message: &ConsoleMessage,
) -> Result<Show, ConsoleMessageError> {
    let show = match message {
        ConsoleMessage::Mute { group_id, on } => show.set_mute(*group_id, *on),
        ConsoleMessage::Solo { group_id, on } => show.set_solo(*group_id, *on),
        ConsoleMessage::Blend { group_id, value } => show.set_blend(*group_id, *value),
        ConsoleMessage::MasterDim { value } => Ok(show.set_master_dim(*value)),
        ConsoleMessage::MasterSpeed { value } => Ok(show.set_master_speed(*value)),
        ConsoleMessage::MasterHue { value } => Ok(show.set_master_hue(*value)),
        ConsoleMessage::Speed { group_id, value } => show.set_speed(*group_id, *value),
        ConsoleMessage::Scale { group_id, value } => show.set_scale(*group_id, *value),
        ConsoleMessage::ParameterValue {
            track_id,
            clip_id,
            parameter,
            value,
        } => show.set_parameter_value(*track_id, *clip_id, *parameter, *value),
        ConsoleMessage::ParameterCurve {
            track_id,
            clip_id,
            parameter,
            on,
        } => show.set_parameter_follows_curve(*track_id, *clip_id, *parameter, *on),
        ConsoleMessage::Play {}
        | ConsoleMessage::Pause {}
        | ConsoleMessage::Stop {}
        | ConsoleMessage::Seek { .. }
        | ConsoleMessage::ChannelTest { .. }
        | ConsoleMessage::HeadAim { .. }
        | ConsoleMessage::Highlight { .. }
        | ConsoleMessage::FxChainFocus { .. }
        | ConsoleMessage::EffectPreview { .. }
        | ConsoleMessage::Blind { .. }
        | ConsoleMessage::Blackout { .. }
        | ConsoleMessage::AudioVolume { .. }
        | ConsoleMessage::AudioMute { .. }
        | ConsoleMessage::Lock { .. }
        | ConsoleMessage::PerformLaunch { .. }
        | ConsoleMessage::PerformRelease { .. }
        | ConsoleMessage::PerformStop { .. }
        | ConsoleMessage::PerformCueLaunch { .. }
        | ConsoleMessage::PerformCueRelease { .. }
        | ConsoleMessage::PerformStopAll {}
        | ConsoleMessage::Bank { .. }
        | ConsoleMessage::TapTempo {}
        | ConsoleMessage::Nudge { .. }
        | ConsoleMessage::TappedTempo { .. }
        | ConsoleMessage::GestureEnd {} => Ok(show),
    }?;
    Ok(show)
}

impl Session {
    /// Also tells the frame thread.
    pub(super) fn set_blind_groups(&mut self, group_ids: Vec<Uuid>) {
        self.blind_group_ids = group_ids;
        self.send_to_renderer(RendererUpdate::BlindGroups(Arc::from(
            self.blind_group_ids.as_slice(),
        )));
    }

    /// Drops the groups that the show does not hold.
    pub(super) fn keep_blind_groups_of_show(&mut self) {
        let show = self.current_show();
        let kept: Vec<Uuid> = self
            .blind_group_ids
            .iter()
            .copied()
            .filter(|id| show.group(*id).is_ok())
            .collect();
        if kept != self.blind_group_ids {
            self.set_blind_groups(kept);
        }
    }

    /// Applies a checked message to the live state. Fails only if the program that plays does not
    /// hold its group or clip yet.
    pub(super) fn apply_live(
        &mut self,
        source: InputSource,
        message: &ConsoleMessage,
        now: Instant,
    ) -> Result<(), ConsoleMessageError> {
        let live = &self.live_program;
        let strip = |group_id| {
            live.strip(group_id)
                .ok_or(ConsoleMessageError::GroupNotLive(group_id))
        };
        // A Scene group has neither fader nor knobs.
        let mix = |group_id| {
            strip(group_id)?
                .mix
                .as_ref()
                .ok_or(ConsoleMessageError::GroupNotLive(group_id))
        };
        match message.clone() {
            ConsoleMessage::Mute { group_id, on } => strip(group_id)?.mute.store(on),
            ConsoleMessage::Solo { group_id, on } => strip(group_id)?.solo.store(on),
            ConsoleMessage::Blend { group_id, value } => mix(group_id)?.blend.store(value),
            ConsoleMessage::ParameterValue {
                track_id,
                clip_id,
                parameter,
                value,
            } => {
                // A clip of another program has no live value; the show holds it.
                if live.track(track_id).is_none() {
                    return Ok(());
                }
                let not_live = ConsoleMessageError::ParameterNotLive { clip_id, parameter };
                if parameter == ClipParameterRef::Blend {
                    // The show took the value, so it is a percent.
                    let FixedValue::Percent(value) = value else {
                        debug_assert!(false, "the show took a blend that is no percent");
                        return Ok(());
                    };
                    return live
                        .clip_blend(track_id, clip_id)
                        .map(|blend| blend.set_value(value))
                        .ok_or(not_live);
                }
                return live
                    .parameter(track_id, clip_id, parameter)
                    .map(|kind| kind.set_value(value))
                    .ok_or(not_live);
            }
            ConsoleMessage::Speed { group_id, value } => mix(group_id)?.speed.store(value),
            ConsoleMessage::Scale { group_id, value } => mix(group_id)?.scale.store(value),
            ConsoleMessage::MasterDim { value } => live.master().master_dim.store(value),
            ConsoleMessage::MasterSpeed { value } => live.master().speed.store(value),
            ConsoleMessage::MasterHue { value } => live.master().hue.store(value),
            ConsoleMessage::ParameterCurve { .. } => {
                debug_assert!(false, "a curve switch plays through a compile, not a cell");
            }
            ConsoleMessage::Blackout { on } => {
                self.output.blackout.store(on);
                self.prefs.set_console(|console| console.blackout = on);
            }
            ConsoleMessage::AudioVolume { value } => {
                self.prefs
                    .set_console(|console| console.audio_volume = value);
            }
            ConsoleMessage::AudioMute { on } => {
                self.prefs.set_console(|console| console.audio_muted = on);
            }
            ConsoleMessage::Lock { on } => self.prefs.set_console(|console| console.locked = on),
            // A launch starts a stopped transport and takes effect at once; a stop never starts it.
            ConsoleMessage::PerformLaunch {
                track_id,
                row,
                flash,
            } => {
                if flash {
                    self.flash(source, Some(track_id), row, now);
                } else {
                    self.launch_or_stop(track_id, Some(row), now);
                }
                self.play(now);
            }
            ConsoleMessage::PerformRelease { track_id, row } => {
                self.release(source, Some(track_id), row);
            }
            ConsoleMessage::PerformStop { track_id } => self.launch_or_stop(track_id, None, now),
            ConsoleMessage::PerformCueLaunch { row, flash } => {
                if flash {
                    self.flash(source, None, row, now);
                } else {
                    self.launch_or_stop_all(Some(row), now);
                }
                self.play(now);
            }
            ConsoleMessage::PerformCueRelease { row } => self.release(source, None, row),
            ConsoleMessage::PerformStopAll {} => self.launch_or_stop_all(None, now),
            ConsoleMessage::Bank { column, row } => self.set_bank(column, row)?,
            ConsoleMessage::Play {} => self.play(now),
            ConsoleMessage::Pause {} => self.change_clock(|clock, _| clock.pause(now)),
            ConsoleMessage::Stop {} => self.stop_transport(),
            ConsoleMessage::Seek { beat } => {
                self.midi_stopped_at = None;
                self.change_clock(|clock, tempo_map| clock.seek(beat, tempo_map, now));
            }
            ConsoleMessage::ChannelTest { tested } => {
                self.held_lights.test_channel(source, tested);
                self.send_held_bytes();
            }
            ConsoleMessage::HeadAim { fixture_id, angles } => {
                self.held_lights.aim_head(source, fixture_id, angles);
                self.send_held_bytes();
            }
            ConsoleMessage::Highlight { fixture_ids } => {
                self.held_lights.highlight(source, fixture_ids);
                self.send_held_bytes();
            }
            ConsoleMessage::FxChainFocus { instance_id } => {
                self.send_to_renderer(RendererUpdate::FxChainFocus(instance_id));
            }
            ConsoleMessage::EffectPreview { effect } => self.choose_effect_preview(effect)?,
            ConsoleMessage::Blind { group_ids } => self.set_blind_groups(group_ids),
            ConsoleMessage::TapTempo {} => self.tap_tempo(now)?,
            ConsoleMessage::Nudge { nudge } => self.nudge(source, nudge, now)?,
            ConsoleMessage::TappedTempo { bpm } => self.type_tapped_tempo(bpm, now)?,
            ConsoleMessage::GestureEnd {} => {}
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::model::{ClipContent, ClipParameter, ParameterSetting};
    use crate::model::{HueShift, MixerMaster, Scale, Speed};
    use crate::runtime;
    use crate::runtime::PerformNow;
    use crate::session::Reply;
    use crate::value::Percent;
    use std::time::Duration;
    use uuid::Uuid;

    /// A group that leaves the show is not blind any longer, and a loaded show starts without blind
    /// groups.
    #[test]
    fn blind_groups_stay_live_and_end_with_their_group_and_with_the_show() {
        let (mut session, mut renderer) = session_and_renderer();
        let group = group_id(&session);
        let blind = |ids: &[Uuid]| {
            let ids: Vec<String> = ids.iter().map(|id| format!(r#""{id}""#)).collect();
            console_message(&format!(
                r#"{{"kind":"blind","groupIds":[{}]}}"#,
                ids.join(",")
            ))
        };
        let mut live = |session: &mut Session| {
            renderer.render_frame(Instant::now());
            let message = session
                .live_message(crate::protocol::HostDevices::default())
                .expect("a frame");
            serde_json::from_str::<serde_json::Value>(&message).expect("json")
        };
        let before = live(&mut session);
        assert_eq!(before["blindGroupIds"], serde_json::json!([]));
        assert!(before["blind"].is_null());

        let response = session.respond(UI, &blind(&[group]));
        assert!(matches!(response.reply, Reply::None));
        assert!(!session.dirty());
        assert!(session.history.previous().is_none());
        let with_blind = live(&mut session);
        assert_eq!(with_blind["blindGroupIds"], serde_json::json!([group]));
        assert_eq!(
            with_blind["blind"]["previews"].as_array().map(Vec::len),
            before["previews"].as_array().map(Vec::len)
        );

        // (the list, why it is rejected)
        let unknown = Uuid::from_u128(999);
        let show = session.history.present().clone();
        let check = |group_ids: Vec<Uuid>| {
            check_console_message(
                &show,
                session.active_program,
                session.active_stage,
                session.clock.tempo_map(),
                &ConsoleMessage::Blind { group_ids },
            )
        };
        assert!(matches!(
            check(vec![group, unknown]),
            Err(ConsoleMessageError::Show(ShowError::NotFound {
                kind: ObjectKind::Group,
                id
            })) if id == unknown
        ));
        assert_eq!(
            check(vec![group, group]),
            Err(ConsoleMessageError::BlindGroupTwice(group))
        );
        assert_eq!(session.blind_group_ids, [group]);

        let removed = session.respond(
            UI,
            &command("group.remove", &format!(r#"{{"id":"{group}"}}"#)),
        );
        assert!(is_applied(&removed), "{:?}", removed.reply);
        assert!(session.blind_group_ids.is_empty());
        assert!(live(&mut session)["blind"].is_null());

        session.undo(Instant::now()).unwrap();
        session.respond(UI, &blind(&[group]));
        assert_eq!(session.blind_group_ids, [group]);
        assert!(is_applied(&session.respond(UI, &command("show.new", "{}"))));
        assert!(session.blind_group_ids.is_empty());
    }

    /// The master, then `speed` and `scale` of the group of `TRACK`, as they play.
    fn live_mixer(session: &Session) -> (MixerMaster, Speed, Scale) {
        let group = session
            .live_program
            .strip(group_id(session))
            .expect("strip of the group");
        let mix = group
            .mix
            .as_ref()
            .expect("a group that plays effects")
            .value();
        (session.live_program.master().value(), mix.speed, mix.scale)
    }

    /// The same as stored in the show.
    fn stored_mixer(session: &Session) -> (MixerMaster, Speed, Scale) {
        let show = session.history.present();
        let mix = show.groups()[0].mix().expect("a group that plays effects");
        (show.master(), mix.speed, mix.scale)
    }

    #[test]
    fn the_knobs_and_the_master_dim_of_the_mixer_play_at_once_and_enter_the_show_as_one_step() {
        let mut session = session();
        let group = format!(r#""{}""#, group_id(&session));
        let turn = |session: &mut Session, body: String| {
            session.respond(UI, &console_message(&format!("{{{body}}}")))
        };
        let neutral = (MixerMaster::NEUTRAL, Speed::One, Scale::ONE);
        let turned = (
            MixerMaster {
                master_dim: Percent::from_fraction(0.25),
                speed: Speed::Double,
                hue: HueShift::try_from(-0.25).unwrap(),
            },
            Speed::Quarter,
            Scale::try_from(2.0).unwrap(),
        );
        for body in [
            r#""kind":"masterDim","value":0.25"#.to_owned(),
            r#""kind":"masterSpeed","value":2"#.to_owned(),
            r#""kind":"masterHue","value":-0.25"#.to_owned(),
            format!(r#""kind":"speed","groupId":{group},"value":0.25"#),
            format!(r#""kind":"scale","groupId":{group},"value":2"#),
        ] {
            let response = turn(&mut session, body);
            assert!(matches!(response.reply, Reply::None));
            assert!(!response.news.show);
        }
        assert_eq!(live_mixer(&session), turned);
        assert_eq!(stored_mixer(&session), neutral);

        // An unknown group, and a speed between two steps.
        let stranger = format!(r#""{}""#, Uuid::from_u128(99));
        for body in [
            format!(r#""kind":"speed","groupId":{stranger},"value":1"#),
            format!(r#""kind":"speed","groupId":{group},"value":3"#),
            format!(r#""kind":"scale","groupId":{group},"value":2.5"#),
            r#""kind":"masterSpeed","value":8"#.to_owned(),
            r#""kind":"masterHue","value":0.75"#.to_owned(),
        ] {
            let refused = turn(&mut session, body);
            assert!(matches!(refused.reply, Reply::Error { .. }));
        }
        assert_eq!(live_mixer(&session), turned);

        let response = turn(&mut session, r#""kind":"gestureEnd""#.to_owned());
        assert!(response.news.show);
        assert_eq!(stored_mixer(&session), turned);
        assert!(session.dirty());

        // One undo step for the whole drag.
        session.undo(Instant::now()).unwrap();
        assert_eq!(stored_mixer(&session), neutral);
        assert_eq!(live_mixer(&session), neutral);
        assert!(session.history.previous().is_none());
        session.redo(Instant::now()).unwrap();
        assert_eq!(live_mixer(&session), turned);

        session.respond(UI, &command("show.new", "{}"));
        assert_eq!(live_mixer(&session), neutral);
    }

    fn parameter_message(kind: &str, parameter_id: Uuid, rest: &str) -> String {
        format!(
            r#"{{"formatVersion":1,"type":"console","body":{{"kind":"{kind}","trackId":"{TRACK}","clipId":"{CLIP}","parameter":{{"parameter":"{parameter_id}"}},{rest}}}}}"#
        )
    }

    /// `parameter_message` for the blend of the clip.
    fn clip_blend_message(kind: &str, rest: &str) -> String {
        format!(
            r#"{{"formatVersion":1,"type":"console","body":{{"kind":"{kind}","trackId":"{TRACK}","clipId":"{CLIP}","parameter":"blend",{rest}}}}}"#
        )
    }

    /// In the show.
    fn stored_blend(session: &Session) -> ParameterSetting<crate::value::Percent> {
        let clip = &session.history.present().programs()[0].tracks[0].arrangement_clips[0].clip;
        clip.blend().expect("an effect clip").clone()
    }

    /// As it plays at the start of the clip.
    fn live_blend(session: &Session) -> f32 {
        let blend = session.live_program.clip_blend(TRACK, CLIP).expect("clip");
        blend.value(0.0).fraction()
    }

    /// The parameter `CONTROL` of `CLIP` in the show.
    fn stored_parameter(session: &Session) -> ClipParameter {
        let clip = &session.history.present().programs()[0].tracks[0].arrangement_clips[0].clip;
        let ClipContent::Effect(played) = &clip.content else {
            panic!("the clip plays an effect");
        };
        played.parameters.get(&CONTROL).expect("parameter").clone()
    }

    #[test]
    fn a_control_of_a_clip_gets_a_live_value() {
        let mut session = session_with_percent_control();
        let start = Instant::now();
        let response = session.respond_at(
            UI,
            &parameter_message("parameterValue", CONTROL, r#""value":{"percent":0.4}"#),
            start,
        );
        assert!(matches!(response.reply, Reply::None));
        assert!(!response.news.show);
        let kind = session
            .live_program
            .parameter(TRACK, CLIP, ClipParameterRef::Parameter(CONTROL))
            .expect("parameter");
        match kind {
            runtime::LiveParameterKind::Percent(parameter) => {
                let value = parameter.value(0.0);
                assert!((value.fraction() - 0.4).abs() < 1e-6);
            }
            _ => panic!("expected percent parameter"),
        }
        session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"gestureEnd"}}"#,
            start + Duration::from_secs(1),
        );
        match stored_parameter(&session) {
            ClipParameter::Percent(ParameterSetting::Value(value)) => {
                assert!((value.fraction() - 0.4).abs() < 1e-6);
            }
            _ => panic!("expected a fixed percent in the show"),
        }

        // The blend of the clip works like the parameters of its effect.
        let quarter = clip_blend_message("parameterValue", r#""value":{"percent":0.25}"#);
        let response = session.respond_at(UI, &quarter, start + Duration::from_secs(2));
        assert!(!response.news.show);
        assert!((live_blend(&session) - 0.25).abs() < 1e-6);
        assert_eq!(
            stored_blend(&session),
            ParameterSetting::Value(crate::value::Percent::ONE)
        );
        session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"gestureEnd"}}"#,
            start + Duration::from_secs(3),
        );
        assert_eq!(
            stored_blend(&session),
            ParameterSetting::Value(crate::value::Percent::from_fraction(0.25))
        );
        let response = session.respond(
            UI,
            &clip_blend_message("parameterValue", r#""value":{"step":2}"#),
        );
        assert!(matches!(
            &response.reply,
            Reply::Error { message } if message.starts_with(&format!("Clip {CLIP}, blend: "))
        ));
    }

    #[test]
    fn a_rate_on_a_curve_steps_from_key_to_key_without_a_ramp() {
        let mut session = session_with_percent_control();
        let parameter_id = CONTROL;
        let response = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"effect","op":"effect.put","body":{{"id":"{EFFECT}","name":"New Effect","type":"dim","nodes":[{{"id":"00000000-0000-0000-0000-00000000000a","type":"Place","place":{{"form":"point"}}}},{{"id":"{parameter_id}","type":"Control","control": {{"kind": "beatCycle", "parameters": [{{"id": "{parameter_id}", "name":"Rate","default":{{"noteValue":{{"numerator":1,"denominator":4}}}}}}]}}}}],"output":{{}}}}}}"#
        ));
        assert!(matches!(response.reply, Reply::Ack(ack) if ack.ok));

        let put_curve = |session: &mut Session, out_segment: &str| {
            let key = |beat: f64, denominator: i32| {
                format!(
                    r#"{{"beat":{beat:?},"value":{{"numerator":1,"denominator":{denominator}}},"outSegment":"{out_segment}"}}"#
                )
            };
            let parameter = format!(
                r#"{{"kind":"noteValue","curve":{{"keys":[{},{}]}}}}"#,
                key(0.0, 4),
                key(4.0, 16),
            );
            let mut program = session.history.present().programs()[0].clone();
            let ClipContent::Effect(played) =
                &mut program.tracks[0].arrangement_clips[0].clip.content
            else {
                panic!("the clip plays an effect");
            };
            played
                .parameters
                .insert(parameter_id, serde_json::from_str(&parameter).unwrap());
            let body = serde_json::to_string(&program).unwrap();
            session.respond(UI, &format!(
                r#"{{"formatVersion":1,"type":"command","requestId":"put","op":"program.put","body":{body}}}"#
            ))
        };
        let response = put_curve(&mut session, "linear");
        assert!(matches!(
            response.reply,
            Reply::Ack(ack) if !ack.ok && ack.error.as_deref().is_some_and(|error| error.contains("may only hold from key to key"))
        ));
        let response = put_curve(&mut session, "hold");
        assert!(matches!(response.reply, Reply::Ack(ack) if ack.ok));

        let track = session.live_program.track(TRACK).expect("track");
        let perform = PerformNow {
            state: &session.perform,
            beat: 0.0,
        };
        let rate_at = |beat: f64| {
            let playing = track.playing_clip(beat, perform)?;
            playing
                .clip
                .parameter(ClipParameterRef::Parameter(parameter_id))?
                .value(playing.content_beat())
                .to::<crate::value::NoteValue>()
                .map(|rate| (rate.numerator(), rate.denominator()))
        };
        assert_eq!(rate_at(0.0), Some((1, 4)));
        assert_eq!(rate_at(3.99), Some((1, 4)));
        assert_eq!(rate_at(4.0), Some((1, 16)));
        assert_eq!(rate_at(12.0), Some((1, 16)));
    }

    #[test]
    fn a_value_switched_to_its_curve_plays_the_curve_and_takes_no_knob() {
        let mut session = session_with_percent_control();
        let switch =
            |on: bool| parameter_message("parameterCurve", CONTROL, &format!(r#""on":{on}"#));
        let response = session.respond(UI, &switch(true));
        assert!(response.news.show);
        assert!(matches!(
            stored_parameter(&session),
            ClipParameter::Percent(ParameterSetting::Curve(curve)) if curve.keys().count() == 1
        ));
        let live =
            session
                .live_program
                .parameter(TRACK, CLIP, ClipParameterRef::Parameter(CONTROL));
        assert!(matches!(
            live,
            Some(runtime::LiveParameterKind::Percent(
                runtime::LiveParameter::Curve(_)
            ))
        ));
        let response = session.respond(
            UI,
            &parameter_message("parameterValue", CONTROL, r#""value":{"percent":0.4}"#),
        );
        assert!(matches!(
            &response.reply,
            Reply::Error { message } if message.contains("follows a curve")
        ));
        // Switched back, it keeps the value the curve had at the content start.
        session.respond(UI, &switch(false));
        assert_eq!(
            stored_parameter(&session),
            ClipParameter::Percent(ParameterSetting::Value(crate::value::Percent::ZERO))
        );
        session.undo(Instant::now()).unwrap();
        assert!(matches!(
            stored_parameter(&session),
            ClipParameter::Percent(ParameterSetting::Curve(_))
        ));

        let response = session.respond(UI, &clip_blend_message("parameterCurve", r#""on":true"#));
        assert!(response.news.show);
        assert!(matches!(
            stored_blend(&session),
            ParameterSetting::Curve(curve) if curve.keys().count() == 1
        ));
        assert!(matches!(
            session.live_program.clip_blend(TRACK, CLIP),
            Some(runtime::LiveParameter::Curve(_))
        ));
        let response = session.respond(
            UI,
            &clip_blend_message("parameterValue", r#""value":{"percent":0.4}"#),
        );
        assert!(matches!(
            &response.reply,
            Reply::Error { message } if message.contains("follows a curve")
        ));
    }

    #[test]
    fn a_seek_more_than_a_day_into_the_program_is_rejected() {
        let mut session = session();
        let response = session.respond(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"seek","beat":1e308}}"#,
        );
        assert!(matches!(
            &response.reply,
            Reply::Error { message } if message.contains("more than a day")
        ));
        assert_eq!(session.playhead().beat, 0.0);
    }

    #[test]
    fn undo_restores_the_live_values_from_the_show() {
        let mut session = session();
        let request = mute(&session, true);
        session.respond(UI, &request);
        assert!(live_muted(&session));
        session.undo(Instant::now()).unwrap();
        assert!(!live_muted(&session));
        assert!(!muted(&session));
    }
}
