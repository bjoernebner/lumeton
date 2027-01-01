//! The way of every client message into the session. The rules for undo, gestures and what the
//! other clients hear are all here.

use super::console::{check_console_message, show_with_message};
use super::frame_renderer::FramePace;
use super::program_audio_files::found_beside_line;
use super::response::{Applied, Handled, HostRequest, Reply, Response};
use super::{InputSource, RendererUpdate, Session, SessionError};
use crate::model::{EffectFile, FixtureTypeFile, ShowEdit};
use crate::prefs::Prefs;
use crate::protocol::{
    self, Ack, ClientMessage, Command, ConsoleMessage, ConsoleRole, SessionCommand, Unreadable,
};
use std::time::Instant;
use uuid::Uuid;

impl Session {
    /// The reply to the sender comes first, then what every client has to hear.
    pub fn handle(&mut self, source: InputSource, text: &str, now: Instant) -> Handled {
        let response = self.respond_at(source, text, now);
        self.handled(response)
    }

    /// With a file read at once instead of by the host.
    #[cfg(test)]
    pub(crate) fn respond(&mut self, source: InputSource, text: &str) -> Response {
        let response = self.respond_at(source, text, Instant::now());
        match response.host {
            Some(HostRequest::ReadFixtureFile(job)) => {
                self.respond_to_fixture_file(job.run(), Instant::now())
            }
            _ => response,
        }
    }

    /// [`Session::handle`] before encoding.
    pub(crate) fn respond_at(&mut self, source: InputSource, text: &str, now: Instant) -> Response {
        self.compile_gesture_due(now);
        let error_reply = |message: String| Reply::Error { message };
        match protocol::parse(text) {
            Err(Unreadable::Message(error)) => self.response(error_reply(error.to_string()), None),
            Err(Unreadable::Command { request_id, error }) => {
                let rejected = Ack::rejected(request_id, error.to_string());
                self.response(Reply::Ack(rejected), None)
            }
            Ok(ClientMessage::Command {
                request_id,
                op,
                command,
                gesture,
            }) => {
                let applied = self.apply_command(source, &request_id, &op, command, gesture, now);
                self.response_to(request_id, applied)
            }
            Ok(ClientMessage::Console(message)) => {
                let reply = match self.accept_console_message(source, &message, now) {
                    Ok(()) => Reply::None,
                    Err(error) => error_reply(error.to_string()),
                };
                self.response(reply, None)
            }
        }
    }

    /// Whether the command reads or writes a file at a path the client names, or asks for the
    /// system password. A program counts only when it links an audio file that is new to the show.
    fn reaches_host(&self, command: &Command) -> bool {
        match command {
            Command::Session(command) => command.reaches_host(),
            Command::Edit(edit) => edit.named_path().is_some_and(|path| {
                let programs = self.current_show().programs();
                !programs
                    .iter()
                    .any(|other| other.audio_path.as_deref() == Some(path))
            }),
        }
    }

    /// An edit that is part of a drag plays at once and is published when the gesture ends. Every
    /// other command ends the running gesture first, so it acts on the show the client sees.
    fn apply_command(
        &mut self,
        source: InputSource,
        request_id: &str,
        op: &str,
        command: Command,
        gesture: bool,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        if !source.may_reach_host() && self.reaches_host(&command) {
            return Err(SessionError::DesktopOnly { op: op.to_string() });
        }
        match command {
            Command::Edit(edit) if gesture && edit.fits_a_gesture() => {
                self.end_gesture_of_another(source, now);
                self.edit_in_gesture(source, *edit, now)?;
                Ok(Applied::default())
            }
            _ if gesture => Err(SessionError::NotAGestureEdit { op: op.to_string() }),
            Command::Edit(edit) => {
                self.end_gesture(now);
                self.apply_show_edit(*edit, now)
            }
            Command::Session(command) => {
                self.end_gesture(now);
                self.apply_session_command(request_id, command, now)
            }
        }
    }

    /// The commands that are no edit of the show. The library holds saved states: a show takes
    /// copies out and puts copies in, and entries are never edited in place.
    fn apply_session_command(
        &mut self,
        request_id: &str,
        command: SessionCommand,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        match command {
            SessionCommand::ShowNew {} => self.new_show(now),
            SessionCommand::ShowOpen { path } => self.open_show(path, now),
            SessionCommand::ShowOpenDemo {} => self.open_demo_show(now),
            SessionCommand::ShowSave {} => self.save_show(None),
            SessionCommand::ShowSaveAs { path } => self.save_show(Some(path)),
            SessionCommand::SessionUndo {} => self.undo(now).map(|()| Applied::default()),
            SessionCommand::SessionRedo {} => self.redo(now).map(|()| Applied::default()),
            SessionCommand::SessionSetActiveProgram { program_id } => {
                self.set_active_program(program_id, now)?;
                Ok(Applied::default())
            }
            SessionCommand::SessionSetActiveStage { stage_id } => {
                self.set_active_stage(stage_id, now)?;
                Ok(Applied::default())
            }
            SessionCommand::SessionSetTempoAtPlayhead { bpm } => {
                self.set_tempo_at_playhead(bpm, now)
            }
            SessionCommand::SessionSetMeterAtPlayhead(meter) => {
                self.set_meter_at_playhead(meter, now)
            }
            SessionCommand::PrefsPut(prefs) => self.put_prefs(prefs, now),
            SessionCommand::DmxOutputAllowUsbAccess {} => Ok(Applied {
                host: Some(HostRequest::AllowUsbAccess),
                ..Applied::default()
            }),
            SessionCommand::DmxOutputLookForArtNet { looking } => Ok(Applied {
                host: Some(HostRequest::LookForArtNet { looking }),
                ..Applied::default()
            }),
            SessionCommand::LibraryList {} => self.list_library(request_id, now),
            SessionCommand::LibraryRead { kind, id } => {
                self.read_library_entry(request_id, kind, id)
            }
            SessionCommand::LibraryImportEffect { id, copy_id } => {
                self.import_library_effect(id, copy_id, now)
            }
            SessionCommand::LibraryImportFixtureType {
                stage_id,
                id,
                copy_id,
            } => self.import_library_fixture_type(stage_id, id, copy_id, now),
            SessionCommand::LibraryImportStage { id, copy_id } => {
                self.import_library_stage(id, copy_id, now)
            }
            SessionCommand::LibraryExportEffect { id } => {
                let effect = self.show_effect(id)?;
                let name = effect.name.clone();
                self.add_to_library(&name, &EffectFile::of(effect), now)
            }
            SessionCommand::LibraryExportFixtureType { id } => {
                let fixture_type = self.history.present().fixture_type(id)?.clone();
                let name = fixture_type.name.clone();
                self.add_to_library(&name, &FixtureTypeFile::of(fixture_type), now)
            }
            SessionCommand::LibraryExportStage { id } => {
                let show = self.history.present();
                let name = show.stage(id)?.name.clone();
                let stage_file = show.stage_file(id)?;
                self.add_to_library(&name, &stage_file, now)
            }
            SessionCommand::LibraryImportFile { kind, path, mode } => {
                self.import_file_into_library(request_id, kind, path, mode, now)
            }
            SessionCommand::LibraryExportToFile { kind, id, path } => {
                self.export_library_entry_to_file(kind, id, path)
            }
            SessionCommand::LibraryRename { kind, id, name } => {
                let moved = self.library.rename(kind, id, &name)?;
                Ok(self.library_entries_moved(moved, now))
            }
            SessionCommand::LibraryDelete { kind, id } => self.delete_library_entry(kind, id, now),
            SessionCommand::LibraryDeleteBrokenFile { kind, path } => {
                self.delete_broken_library_file(kind, &path, now)
            }
            SessionCommand::LibraryCreateFolder { kind, name } => {
                self.library.create_folder(kind, &name)?;
                Ok(self.library_changed(now))
            }
            SessionCommand::LibraryRenameFolder { kind, folder, name } => {
                let moved = self.library.rename_folder(kind, &folder, &name)?;
                Ok(self.library_entries_moved(moved, now))
            }
            SessionCommand::LibraryUnpackFolder { kind, folder } => {
                let moved = self.library.unpack_folder(kind, &folder);
                self.library_entries_moved_or_stopped(moved, now)
            }
            SessionCommand::LibraryDeleteFolder { kind, folder } => {
                self.library.delete_folder(kind, &folder)?;
                Ok(self.library_changed(now))
            }
            SessionCommand::LibraryMoveEntries { kind, ids, folder } => {
                let moved = self.library.move_entries(kind, &ids, folder.as_deref());
                self.library_entries_moved_or_stopped(moved, now)
            }
            SessionCommand::EffectImportFile { path, copy_id } => {
                self.import_effect_file(path, copy_id, now)
            }
            SessionCommand::EffectExportToFile { id, path } => {
                Self::write_to_file(&EffectFile::of(self.show_effect(id)?), path)
            }
            SessionCommand::FixtureTypeReadSourceOffers { fixture_type_id } => {
                self.read_source_offers(request_id, fixture_type_id)
            }
            SessionCommand::FixtureTypeAddFromSource {
                fixture_type_id,
                offers,
            } => self.add_from_source(fixture_type_id, &offers, now),
            SessionCommand::FixtureTypeReadFileModes { path } => {
                self.read_file_modes(request_id, path)
            }
            SessionCommand::FixtureTypeImportFile {
                stage_id,
                path,
                mode,
                copy_id,
            } => self.import_fixture_type_file(request_id, stage_id, path, mode, copy_id, now),
            SessionCommand::FixtureTypeExportToFile { id, path } => {
                let fixture_type = self.history.present().fixture_type(id)?.clone();
                Self::write_to_file(&FixtureTypeFile::of(fixture_type), path)
            }
            SessionCommand::FixturePatch(fixture) => self.patch_fixture(fixture, now),
            SessionCommand::StageImportFile { path, copy_id } => {
                self.import_stage_file(path, copy_id, now)
            }
            SessionCommand::StageExportToFile { id, path } => {
                Self::write_to_file(&self.history.present().stage_file(id)?, path)
            }
        }
    }

    /// A new tempo source leads from `now` on.
    fn put_prefs(&mut self, prefs: Prefs, now: Instant) -> Result<Applied, SessionError> {
        let pace = FramePace::of(&prefs);
        let before = self.prefs.put(prefs)?;
        self.send_to_renderer(RendererUpdate::Pace(pace));
        self.follow_tempo_source(&before, now);
        self.load_controllers(now);
        if before.daw_input() != self.daw_input() {
            self.let_go_of_daw_notes();
        }
        self.news.show = true;
        Ok(Applied::default())
    }

    /// The ack carries the side effects.
    pub(super) fn apply_show_edit(
        &mut self,
        edit: ShowEdit,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let present = self.history.present();
        let message = present.result_message(&edit);
        let found_beside = self.program_audio_files.missing_beside(present, &edit);
        let log = found_beside_line(found_beside.len()).into_iter().collect();
        self.edit_show(edit, found_beside, now)?;
        Ok(Applied {
            message,
            log,
            ..Applied::default()
        })
    }

    /// The show enters the history only after it compiled, so a rejected edit changes nothing. An
    /// edit without effect makes no undo step, but the show is still sent, so the client drops what
    /// it showed meanwhile. The audio paths of other programs go into the same undo step.
    fn edit_show(
        &mut self,
        edit: ShowEdit,
        audio_paths: Vec<(Uuid, String)>,
        now: Instant,
    ) -> Result<(), SessionError> {
        let chosen = chosen_stage(&edit);
        let show = self
            .history
            .present()
            .clone()
            .apply(edit, &mut self.new_id)?
            .with_audio_paths(audio_paths)?;
        if show == *self.history.present() {
            self.news.show = true;
            return Ok(());
        }
        let stage = chosen.unwrap_or_else(|| self.stage_kept(&show));
        let prepared = self.prepare_on(&show, stage)?;
        self.refuse_while_playing(&prepared)?;
        if let Some(added) = chosen {
            self.stage_before.insert(added, self.active_stage);
        }
        self.history.push(show);
        self.step_to(prepared, now);
        Ok(())
    }

    /// Handles a message by its [`ConsoleRole`]. If the prefs file cannot be written, the message
    /// still acts and the error is reported afterwards: the light never waits for the disk.
    pub(super) fn accept_console_message(
        &mut self,
        source: InputSource,
        message: &ConsoleMessage,
        now: Instant,
    ) -> Result<(), SessionError> {
        match message.role() {
            ConsoleRole::GestureEnd => {
                let saved = self.prefs.save_moved_console();
                self.end_own_gesture(source, now);
                saved?;
            }
            role @ (ConsoleRole::LiveOnly
            | ConsoleRole::ConsoleFader
            | ConsoleRole::ConsoleSwitch) => {
                // Checked against the show that plays, including a running gesture.
                check_console_message(
                    self.current_show(),
                    self.active_program,
                    self.active_stage,
                    self.clock.tempo_map(),
                    message,
                )?;
                self.apply_live(source, message, now)?;
                if role == ConsoleRole::ConsoleSwitch {
                    self.prefs.save_moved_console()?;
                }
            }
            ConsoleRole::Knob => {
                self.end_gesture_of_another(source, now);
                // Not the present, because a knob may turn a control that the gesture just made.
                self.change_in_gesture(source, |show| show_with_message(show, message))?;
                self.apply_live(source, message, now)?;
            }
            ConsoleRole::Switch => {
                self.end_gesture(now);
                let show = show_with_message(self.history.present().clone(), message)?;
                self.apply_live(source, message, now)?;
                self.history.push(show);
                self.news.show = true;
            }
            ConsoleRole::CurveSwitch => {
                self.end_gesture(now);
                let show = show_with_message(self.history.present().clone(), message)?;
                let prepared = self.prepare(&show)?;
                self.history.push(show);
                self.step_to(prepared, now);
            }
        }
        Ok(())
    }

    /// While stopped, the program waits on bar 1; while playing, it starts there.
    pub(super) fn set_active_program(
        &mut self,
        program_id: Uuid,
        now: Instant,
    ) -> Result<(), SessionError> {
        if self.clock.playing() {
            return self.start_program(program_id, now);
        }
        self.switch_program(program_id, now)?;
        self.stop_transport();
        self.news.show = true;
        Ok(())
    }

    /// No undo step, so an undo never takes back the choice.
    pub(super) fn set_active_stage(
        &mut self,
        stage_id: Uuid,
        now: Instant,
    ) -> Result<(), SessionError> {
        self.history.present().stage(stage_id)?;
        let prepared = self.prepare_on(self.history.present(), stage_id)?;
        self.refuse_while_playing(&prepared)?;
        self.step_to(prepared, now);
        Ok(())
    }
}

/// An added or copied stage plays at once. Any other edit goes by [`Session::stage_kept`].
fn chosen_stage(edit: &ShowEdit) -> Option<Uuid> {
    match edit {
        ShowEdit::DuplicateStage { copy_id, .. } => Some(*copy_id),
        ShowEdit::AddStage(stage) => Some(stage.id),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::model::{ClipContent, ClipParameter, Effect, EffectType, ParameterSetting};
    use crate::prefs::{ConsoleState, PrefsFile};
    use crate::protocol::HostDevices;
    use crate::session::client_messages::{LiveFrame, Recipient};
    use crate::session::{FrameRenderer, SessionStart, publishes_show, test_start};
    use crate::tests::common::path_json;
    use crate::value::Percent;
    use std::time::Duration;

    fn frame_at(session: &mut Session, renderer: &mut FrameRenderer, at: Instant) -> LiveFrame {
        renderer.render_frame(at);
        session.live_frames.read().clone()
    }

    #[test]
    fn the_session_reads_the_newest_frame_once_however_many_it_missed() {
        let (mut session, mut renderer) = session_and_renderer();
        assert_eq!(session.live_message(HostDevices::default()), None);
        let start = Instant::now();
        session.respond_at(UI, PLAY, start);
        // At 120 BPM the last frame lies at beat 2.
        for millis in [0, 250, 500, 750, 1000] {
            renderer.render_frame(start + Duration::from_millis(millis));
        }
        let live = session.live_message(HostDevices::default()).expect("frame");
        let live: serde_json::Value = serde_json::from_str(&live).expect("JSON");
        assert_eq!(live["beat"], 2.0);
        assert_eq!(session.live_message(HostDevices::default()), None);
    }

    #[test]
    fn a_mute_switch_commits_to_the_show_and_publishes_it() {
        let mut session = session();
        let request = mute(&session, true);
        let response = session.respond(UI, &request);
        assert!(matches!(response.reply, Reply::None));
        assert!(response.news.show);
        assert!(live_muted(&session));
        assert!(muted(&session));
        assert!(session.dirty());
    }

    const GESTURE_END: &str =
        r#"{"formatVersion":1,"type":"console","body":{"kind":"gestureEnd"}}"#;

    fn gesture_command(op: &str, body: &str) -> String {
        format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"{op}","op":"{op}","body":{body},"gesture":true}}"#
        )
    }

    fn renamed_effect(name: &str) -> String {
        serde_json::to_string(&Effect::new(EFFECT, name.to_string(), EffectType::Dim)).unwrap()
    }

    fn effect_name(session: &Session) -> String {
        session.history.present().effects()[0].name.clone()
    }

    #[test]
    fn a_knob_plays_at_once_and_commits_when_the_gesture_ends() {
        let mut session = session();
        let start = Instant::now();
        let response = session.respond_at(UI, &blend_message(&session, 0.25), start);
        assert!(!response.news.show);
        assert!(
            (session
                .live_program
                .strip(group_id(&session))
                .expect("group")
                .mix
                .as_ref()
                .expect("a group that plays effects")
                .blend
                .value()
                .fraction()
                - 0.25)
                .abs()
                < 1e-6
        );
        assert_eq!(committed_blend(&session), 1.0);
        session.respond_at(
            UI,
            &blend_message(&session, 0.5),
            start + Duration::from_secs(5),
        );
        assert_eq!(committed_blend(&session), 1.0);

        let response = session.respond_at(UI, GESTURE_END, start + Duration::from_secs(6));
        assert!(response.news.show);
        assert!((committed_blend(&session) - 0.5).abs() < 1e-6);
        session.undo(Instant::now()).unwrap();
        assert_eq!(committed_blend(&session), 1.0);
        assert!(session.history.previous().is_none());
    }

    #[test]
    fn every_knob_of_one_drag_is_one_undo_step() {
        let mut session = session_with_percent_control();
        let level = |session: &Session| {
            let clip = &session.history.present().programs()[0].tracks[0].arrangement_clips[0].clip;
            match &clip.content {
                ClipContent::Effect(played) => played.parameters.get(&CONTROL).cloned(),
                ClipContent::Scene(_) => None,
            }
        };
        let level_before = level(&session);
        session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"console","body":{{"kind":"parameterValue","trackId":"{TRACK}","clipId":"{CLIP}","parameter":{{"parameter":"{CONTROL}"}},"value":{{"percent":0.2}}}}}}"#
        ));
        session.respond(UI, &blend_message(&session, 0.5));
        session.respond(UI, GESTURE_END);
        assert_eq!(
            level(&session),
            Some(ClipParameter::Percent(ParameterSetting::Value(
                Percent::from_percent(20.0)
            )))
        );
        assert!((committed_blend(&session) - 0.5).abs() < 1e-6);
        session.undo(Instant::now()).unwrap();
        assert_eq!(level(&session), level_before);
        assert_eq!(committed_blend(&session), 1.0);
        assert!(session.history.previous().is_none());
    }

    #[test]
    fn a_drag_that_ends_where_it_started_leaves_no_undo_step() {
        let mut session = session();
        session.respond(UI, &blend_message(&session, 0.25));
        session.respond(UI, &blend_message(&session, 1.0));
        let response = session.respond(UI, GESTURE_END);
        assert!(response.news.show);
        assert!(!session.dirty());
        assert!(session.history.previous().is_none());

        // Nothing to undo is no error, so the Log stays quiet.
        let response = session.respond(UI, &command("session.undo", "{}"));
        assert!(is_applied(&response));
        assert!(!response.news.show);
    }

    #[test]
    fn a_command_ends_the_gesture_before_it_runs() {
        let mut session = session();
        session.respond(UI, &blend_message(&session, 0.25));
        let response = session.respond(
            UI,
            &command("program.remove", &format!(r#"{{"id":"{PROGRAM}"}}"#)),
        );
        assert!(matches!(response.reply, Reply::Ack(ack) if !ack.ok));
        assert!(response.news.show);
        assert!((committed_blend(&session) - 0.25).abs() < 1e-6);

        // A command of any source ends the drag.
        session.respond(UI, &blend_message(&session, 0.5));
        let request = mute(&session, true);
        let response = session.respond(OTHER, &request);
        assert!(response.news.show);
        assert!((committed_blend(&session) - 0.5).abs() < 1e-6);
        assert!(muted(&session));
    }

    #[test]
    fn transport_controls_leave_the_gesture_running() {
        let mut session = session();
        session.respond(UI, &blend_message(&session, 0.25));
        let response = session.respond(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"play"}}"#,
        );
        assert!(!response.news.show);
        assert_eq!(committed_blend(&session), 1.0);
        session.respond(UI, GESTURE_END);
        assert!((committed_blend(&session) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn a_gesture_edit_plays_at_once_and_is_one_undo_step_on_release() {
        let mut session = session();
        let start = Instant::now();
        let response = session.respond_at(
            UI,
            &gesture_command("effect.put", &renamed_effect("A")),
            start,
        );
        assert!(is_applied(&response));
        assert!(!response.news.show);
        assert_eq!(session.current_show().effects()[0].name, "A");
        assert_eq!(effect_name(&session), "New Effect");

        session.respond_at(
            UI,
            &gesture_command("effect.put", &renamed_effect("B")),
            start,
        );
        session.respond_at(UI, GESTURE_END, start + Duration::from_millis(5));
        assert_eq!(effect_name(&session), "B");
        session.undo(Instant::now()).unwrap();
        assert_eq!(effect_name(&session), "New Effect");
    }

    #[test]
    fn a_gesture_compiles_at_most_once_per_frame() {
        let mut session = session();
        let start = Instant::now();
        let frame = Duration::from_secs_f64(1.0 / session.prefs.current().tick_hz());
        session.respond_at(
            UI,
            &gesture_command("effect.put", &renamed_effect("A")),
            start,
        );
        assert_eq!(session.gesture_compile_deadline(), None);

        let soon = start + frame / 4;
        session.respond_at(
            UI,
            &gesture_command("effect.put", &renamed_effect("B")),
            soon,
        );
        assert_eq!(session.gesture_compile_deadline(), Some(start + frame));
        session.compile_gesture_due(start + frame / 2);
        assert_eq!(session.gesture_compile_deadline(), Some(start + frame));
        session.compile_gesture_due(start + frame);
        assert_eq!(session.gesture_compile_deadline(), None);
    }

    #[test]
    fn a_slow_drag_is_one_undo_step() {
        let mut session = session();
        let start = Instant::now();
        for (step, name) in ["A", "B", "C", "D"].into_iter().enumerate() {
            let at = start + Duration::from_millis(30 * step as u64);
            session.compile_gesture_due(at);
            session.respond_at(
                UI,
                &gesture_command("effect.put", &renamed_effect(name)),
                at,
            );
        }
        session.respond_at(UI, GESTURE_END, start + Duration::from_millis(200));
        assert_eq!(effect_name(&session), "D");
        session.undo(Instant::now()).unwrap();
        assert_eq!(effect_name(&session), "New Effect");
    }

    #[test]
    fn a_gesture_takes_only_edits_that_neither_step_back_nor_choose_a_stage() {
        let mut session = session();
        let stage = crate::model::Stage::blank(Uuid::from_u128(0xa1));
        let stage = serde_json::to_string(&stage).unwrap();
        for (op, body) in [("session.undo", "{}"), ("stage.add", &stage)] {
            let Reply::Ack(ack) = session.respond(UI, &gesture_command(op, body)).reply else {
                panic!("{op}: no ack");
            };
            assert_eq!(ack.error, Some(format!("{op} is not a gesture edit.")));
        }
    }

    #[test]
    fn a_client_on_another_device_reaches_no_file_or_system_prompt_of_this_computer() {
        let mut session = session();
        let refusal = |op: &str| {
            let error = SessionError::DesktopOnly { op: op.to_string() };
            Some(error.to_string())
        };
        let error_of = |response: Response| match response.reply {
            Reply::Ack(ack) => ack.error,
            _ => panic!("an ack"),
        };
        let remote = InputSource::RemoteClient(2);
        let folder = tempfile::tempdir().unwrap();
        for (op, id) in [
            ("show.open", String::new()),
            ("show.saveAs", String::new()),
            ("effect.exportToFile", format!(r#""id":"{EFFECT}","#)),
            ("library.importFile", r#""kind":"stage","#.to_owned()),
        ] {
            // Each its own file, because some of them are really written.
            let file = folder.path().join(op);
            let request = command(op, &format!(r#"{{{id}"path":{}}}"#, path_json(&file)));
            assert_eq!(error_of(session.respond(remote, &request)), refusal(op));
            assert!(!file.exists(), "{op}");
            assert_ne!(error_of(session.respond(UI, &request)), refusal(op));
        }

        // The password prompt opens on this computer.
        let usb = command("dmxOutput.allowUsbAccess", "{}");
        assert_eq!(
            error_of(session.respond(remote, &usb)),
            refusal("dmxOutput.allowUsbAccess")
        );
        assert_eq!(error_of(session.respond(UI, &usb)), None);

        // Linking audio makes the host read the file, keeping it does not.
        let mut program = session.history.present().programs()[0].clone();
        program.audio_path = Some("/music/song.flac".to_string());
        let put = |program: &crate::model::Program| {
            command("program.put", &serde_json::to_string(program).unwrap())
        };
        assert_eq!(error_of(session.respond(UI, &put(&program))), None);
        program.name = "Renamed".to_string();
        assert_eq!(error_of(session.respond(remote, &put(&program))), None);
        program.audio_path = Some("/music/other.flac".to_string());
        assert_eq!(
            error_of(session.respond(remote, &put(&program))),
            refusal("program.put")
        );
    }

    #[test]
    fn a_client_that_leaves_mid_drag_ends_the_gesture() {
        let mut session = session();
        session.respond(UI, &blend_message(&session, 0.25));
        assert!(publishes_show(&session.end_input(UI, Instant::now())));
        assert!((committed_blend(&session) - 0.25).abs() < 1e-6);
        assert!(!publishes_show(&session.end_input(UI, Instant::now())));
    }

    const OTHER: InputSource = InputSource::LocalClient(2);

    #[test]
    fn another_source_letting_go_or_leaving_keeps_the_drag_running() {
        let mut session = session();
        session.respond(UI, &blend_message(&session, 0.25));
        let response = session.respond(OTHER, GESTURE_END);
        assert!(!response.news.show);
        assert!(!publishes_show(&session.end_input(OTHER, Instant::now())));
        assert_eq!(committed_blend(&session), 1.0);

        let response = session.respond(UI, GESTURE_END);
        assert!(response.news.show);
        assert!((committed_blend(&session) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn a_drag_of_another_source_ends_the_running_drag_as_its_own_undo_step() {
        let mut session = session();
        session.respond(UI, &blend_message(&session, 0.25));
        let response = session.respond(OTHER, &blend_message(&session, 0.2));
        assert!(response.news.show, "the ended drag reaches every client");
        assert!((committed_blend(&session) - 0.25).abs() < 1e-6);

        // Only the source that drags can end its gesture.
        session.respond(UI, GESTURE_END);
        assert!((committed_blend(&session) - 0.25).abs() < 1e-6);
        session.respond(OTHER, GESTURE_END);
        assert!((committed_blend(&session) - 0.2).abs() < 1e-6);

        session.undo(Instant::now()).unwrap();
        assert!((committed_blend(&session) - 0.25).abs() < 1e-6);
    }

    #[test]
    fn a_show_put_marks_dirty_and_leaves_the_live_console_alone() {
        let mut session = session();
        session.respond(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"blackout","on":true}}"#,
        );
        let stage = session.active_stage;
        let response = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"stage","op":"stage.put","body":{{"id":"{stage}","name":"Club","width":8,"depth":5,"height":3,"universes":[1],"fixtureTypes":[],"fixtures":[],"showSetup":{{"zoneBoxes":[],"groupAssignments":[],"groupsLeftOut":[]}}}}}}"#
        ));
        assert!(matches!(response.reply, Reply::Ack(ack) if ack.ok));
        assert!(response.news.show);
        assert!(session.dirty());
        assert!(session.output.blackout.value());
        session.undo(Instant::now()).unwrap();
        assert!(session.output.blackout.value());
    }

    #[test]
    fn play_moves_the_beat_with_the_clock_and_stop_returns_it_to_zero() {
        let (mut session, mut renderer) = session_and_renderer();
        let start = Instant::now();
        let later = start + Duration::from_millis(100);
        let response = session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"play"}}"#,
            start,
        );
        assert!(matches!(response.reply, Reply::None));
        assert!(!response.news.show);
        assert!(!session.dirty());
        assert!(session.playhead().playing);
        assert!((session.playhead_at(later).beat - 0.2).abs() < 1e-9);
        assert!((frame_at(&mut session, &mut renderer, later).beat - 0.2).abs() < 1e-9);
        let response = session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"stop"}}"#,
            later,
        );
        assert!(matches!(response.reply, Reply::None));
        assert!(!session.playhead().playing);
        assert_eq!(session.playhead().beat, 0.0);
        let stopped = frame_at(&mut session, &mut renderer, later + Duration::from_secs(1));
        assert_eq!(stopped.beat, 0.0);
    }

    #[test]
    fn pause_and_seek_move_the_playhead_without_dirty() {
        let (mut session, _renderer) = session_and_renderer();
        let start = Instant::now();
        let later = start + Duration::from_millis(100);
        session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"play"}}"#,
            start,
        );
        session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"pause"}}"#,
            later,
        );
        assert!(!session.playhead().playing);
        assert!((session.playhead().beat - 0.2).abs() < 1e-9);
        session.respond(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"seek","beat":4}}"#,
        );
        assert_eq!(session.playhead().beat, 4.0);
        assert!(!session.dirty());
    }

    #[test]
    fn a_seek_while_playing_waits_for_the_next_beat() {
        let (mut session, mut renderer) = session_and_renderer();
        let start = Instant::now();
        session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"play"}}"#,
            start,
        );
        // At 120 BPM the seek at 0.1 s waits until 0.5 s.
        session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"seek","beat":8.6}}"#,
            start + Duration::from_millis(100),
        );
        let waiting = frame_at(
            &mut session,
            &mut renderer,
            start + Duration::from_millis(400),
        );
        assert!((waiting.beat - 0.8).abs() < 1e-9);
        assert_eq!(waiting.jump_beat, Some(8.0));
        let landed = frame_at(
            &mut session,
            &mut renderer,
            start + Duration::from_millis(750),
        );
        assert!((landed.beat - 8.5).abs() < 1e-9);
        assert_eq!(landed.jump_beat, None);
    }

    #[test]
    fn a_tempo_change_keeps_the_audio_and_moves_the_beat_grid() {
        let (mut session, mut renderer) = session_and_renderer();
        session.respond(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"seek","beat":4}}"#,
        );
        assert_eq!(session.playhead().seconds, 2.0);
        let slower = put_program(&session, PROGRAM, |program| {
            let slow = crate::value::Bpm::try_from(60.0).expect("bpm");
            program.set_tempo_at(0.0, slow).expect("start marker");
        });
        let response = session.respond(UI, &slower);
        assert!(matches!(response.reply, Reply::Ack(Ack { ok: true, .. })));
        assert_eq!(session.playhead().seconds, 2.0);
        assert_eq!(session.program_audio(Instant::now()).file_seconds, 2.0);
        assert_eq!(session.playhead().beat, 2.0);
        assert_eq!(
            frame_at(&mut session, &mut renderer, Instant::now()).beat,
            2.0
        );
    }

    #[test]
    fn undo_and_redo_commands_restore_the_show() {
        let mut session = session();
        let request = mute(&session, true);
        session.respond(UI, &request);
        assert!(session.dirty());
        let response = session.respond(
            UI,
            r#"{"formatVersion":1,"type":"command","requestId":"u","op":"session.undo","body":{}}"#,
        );
        assert!(matches!(response.reply, Reply::Ack(Ack { ok: true, .. })));
        assert!(response.news.show);
        let response = session.respond(
            UI,
            r#"{"formatVersion":1,"type":"command","requestId":"r","op":"session.redo","body":{}}"#,
        );
        assert!(matches!(response.reply, Reply::Ack(Ack { ok: true, .. })));
    }

    #[test]
    fn a_program_chosen_while_playing_starts_from_bar_one_and_the_playing_program_stays() {
        let mut session = session();
        let other = Uuid::from_u128(9);
        let second = put_program(&session, other, |program| program.name = "B".into());
        session.respond(UI, &second);
        let start = Instant::now();
        session.respond_at(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"play"}}"#,
            start,
        );
        let chosen_at = start + Duration::from_secs(5);
        let response = session.respond_at(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"a","op":"session.setActiveProgram","body":{{"programId":"{other}"}}}}"#
        ), chosen_at);
        assert!(is_applied(&response));
        assert_eq!(session.active_program, other);
        assert!(session.clock.playing());
        assert_eq!(session.clock.seconds(chosen_at), 0.0);
        // The program that plays cannot be removed.
        let response = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"rm","op":"program.remove","body":{{"id":"{other}"}}}}"#
        ));
        assert!(!is_applied(&response));
        assert!(session.history.present().program(other).is_ok());
        session.respond(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"stop"}}"#,
        );
        let first = session.history.present().programs()[0].id;
        let response = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"b","op":"session.setActiveProgram","body":{{"programId":"{first}"}}}}"#
        ));
        assert!(is_applied(&response));
        assert_eq!(session.active_program, first);
        assert!(!session.clock.playing());
    }

    /// The prefs file lies in `folder`.
    fn session_on_console(folder: &std::path::Path, console: ConsoleState) -> Session {
        Session::new(SessionStart {
            console,
            ..test_start(folder)
        })
        .expect("session")
        .0
    }

    fn console_in_file(folder: &std::path::Path) -> Option<ConsoleState> {
        crate::prefs::read_file(&folder.join("prefs.json"))
            .expect("prefs file")
            .map(|file| file.console)
    }

    #[test]
    fn a_console_switch_reaches_the_prefs_file_at_once_and_never_the_show() {
        let folder = tempfile::tempdir().expect("folder");
        let mut session = session_on_console(folder.path(), ConsoleState::default());
        for switch in [
            r#"{"kind":"blackout","on":true}"#,
            r#"{"kind":"audioMute","on":true}"#,
            r#"{"kind":"lock","on":true}"#,
        ] {
            let response = session.respond(UI, &console_message(switch));
            assert!(matches!(response.reply, Reply::None));
            assert!(!response.news.show);
        }
        assert_eq!(
            console_in_file(folder.path()),
            Some(ConsoleState {
                blackout: true,
                audio_muted: true,
                locked: true,
                ..ConsoleState::default()
            })
        );
        assert!(session.output.blackout.value());
        assert!(session.program_audio(Instant::now()).muted);
        assert!(!session.dirty());
        assert!(session.history.previous().is_none());
    }

    #[test]
    fn a_console_fader_reaches_the_prefs_file_when_its_source_lets_go() {
        let folder = tempfile::tempdir().expect("folder");
        let mut session = session_on_console(folder.path(), ConsoleState::default());
        session.respond(
            UI,
            &console_message(r#"{"kind":"audioVolume","value":0.4}"#),
        );
        assert_eq!(session.program_audio(Instant::now()).volume, 0.4);
        assert_eq!(console_in_file(folder.path()), None);

        let response = session.respond(UI, GESTURE_END);
        assert!(matches!(response.reply, Reply::None));
        assert_eq!(
            console_in_file(folder.path()),
            Some(ConsoleState {
                audio_volume: Percent::from_percent(40.0),
                ..ConsoleState::default()
            })
        );
        assert!(!session.dirty());
        assert!(session.history.previous().is_none());

        // A source that leaves lets go as well.
        session.respond(
            UI,
            &console_message(r#"{"kind":"audioVolume","value":0.25}"#),
        );
        session.end_input(UI, Instant::now());
        let console = console_in_file(folder.path()).expect("console");
        assert_eq!(console.audio_volume, Percent::from_percent(25.0));
    }

    #[test]
    fn a_session_starts_with_the_console_of_its_prefs_file() {
        let folder = tempfile::tempdir().expect("folder");
        let left = ConsoleState {
            blackout: true,
            audio_volume: Percent::from_percent(40.0),
            audio_muted: true,
            locked: true,
        };
        let session = session_on_console(folder.path(), left);
        assert!(session.output.blackout.value());
        let audio = session.program_audio(Instant::now());
        assert_eq!(audio.volume, 0.4);
        assert!(audio.muted);
        assert_eq!(session.prefs.console(), left);
    }

    #[test]
    fn the_console_stays_as_it_is_whichever_program_and_show_plays() {
        let folder = tempfile::tempdir().expect("folder");
        let left = ConsoleState {
            blackout: true,
            audio_volume: Percent::from_percent(40.0),
            audio_muted: true,
            locked: true,
        };
        let mut session = session_on_console(folder.path(), left);
        let other = Uuid::from_u128(9);
        let second = put_program(&session, other, |program| program.name = "B".into());
        session.respond(UI, &second);
        session.respond(
            UI,
            &command(
                "session.setActiveProgram",
                &format!(r#"{{"programId":"{other}"}}"#),
            ),
        );
        assert_eq!(session.active_program, other);
        assert_eq!(session.prefs.console(), left);
        let response = session.respond(UI, &command("show.new", "{}"));
        assert!(is_applied(&response));
        assert_eq!(session.prefs.console(), left);
        assert!(session.output.blackout.value());
    }

    #[test]
    fn a_console_switch_acts_and_reports_a_prefs_file_that_cannot_be_written() {
        let folder = tempfile::tempdir().expect("folder");
        // A file where the folder of the prefs file should be.
        let blocked = folder.path().join("blocked");
        std::fs::write(&blocked, "").expect("file");
        let mut session = session_on_console(&blocked, ConsoleState::default());
        let response = session.respond(UI, &console_message(r#"{"kind":"blackout","on":true}"#));
        assert!(matches!(
            &response.reply,
            Reply::Error { message } if message.starts_with("Prefs file ")
                && message.contains("could not be written")
        ));
        assert!(session.output.blackout.value());
    }

    #[test]
    fn an_error_message_says_whether_everyone_gets_it() {
        let mut session = session();
        session.news.report(&"A controller profile is missing.");
        let refused = Reply::Error {
            message: "No such clip.".into(),
        };
        let response = session.response(refused, None);
        let sent: Vec<(Recipient, bool)> = session
            .handled(response)
            .messages
            .iter()
            .map(|outgoing| {
                let message: serde_json::Value = serde_json::from_str(&outgoing.text).unwrap();
                (outgoing.recipient, message["toEveryone"] == true)
            })
            .collect();
        assert_eq!(
            sent,
            [(Recipient::Sender, false), (Recipient::Everyone, true)]
        );
    }

    #[test]
    fn prefs_put_writes_disk_and_publishes_without_dirty_show() {
        let folder = tempfile::tempdir().expect("folder");
        let prefs_path = folder.path().join("prefs.json");
        let (mut session, mut renderer) = Session::new(test_start(folder.path())).expect("session");
        let response = session.respond(UI,
            r#"{"formatVersion":1,"type":"command","requestId":"p","op":"prefs.put","body":{"tickHz":30,"lightAheadMs":-20,"dmxOutputs":[{"output":{"kind":"enttecDmxUsbPro","serialNumber":"EN213456"},"universe":1}],"programControl":{"input":null,"channels":{"kind":"omni"}},"tempo":"markers","controllers":[],"remoteAccess":false}}"#,
        );
        assert!(matches!(response.reply, Reply::Ack(ack) if ack.ok));
        assert!(response.news.show);
        assert!(!session.dirty());
        assert_eq!(session.prefs.current().tick_hz(), 30.0);
        renderer.render_frame(Instant::now());
        assert_eq!(renderer.tick_hz(), 30.0);
        let frame_start = Instant::now();
        assert_eq!(
            frame_start - renderer.light_instant(frame_start),
            Duration::from_millis(20)
        );
        assert_eq!(session.dmx_outputs().len(), 1);
        let loaded = crate::prefs::read_file(&prefs_path)
            .expect("prefs file")
            .expect("prefs exist");
        assert_eq!(&loaded.prefs, session.prefs.current());
        assert_eq!(loaded.console, ConsoleState::default());
    }

    fn prefs_in_file(folder: &std::path::Path) -> PrefsFile {
        crate::prefs::read_file(&folder.join("prefs.json"))
            .expect("prefs file")
            .expect("prefs exist")
    }

    /// The messages it sends, as one text.
    fn put_remote_access(session: &mut Session, on: bool) -> String {
        let command = format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"p","op":"prefs.put","body":{{"tickHz":44,"lightAheadMs":30,"dmxOutputs":[],"programControl":{{"input":null,"channels":{{"kind":"omni"}}}},"tempo":"markers","controllers":[],"remoteAccess":{on}}}}}"#
        );
        let handled = session.handle(UI, &command, Instant::now());
        handled.messages.into_iter().map(|sent| sent.text).collect()
    }

    #[test]
    fn remote_access_the_host_refuses_is_off_in_the_prefs_and_their_file() {
        let folder = tempfile::tempdir().expect("folder");
        let (mut session, _renderer) = Session::new(test_start(folder.path())).expect("session");
        put_remote_access(&mut session, true);
        assert!(session.remote_key().is_some());
        session.refuse_remote_access();
        assert_eq!(session.remote_key(), None);
        let loaded = prefs_in_file(folder.path());
        assert!(!loaded.prefs.remote_access());
        assert_eq!(loaded.remote_key, None);
    }

    #[test]
    fn remote_access_keeps_its_key_until_it_is_switched_on_anew() {
        let folder = tempfile::tempdir().expect("folder");
        let (mut session, _renderer) = Session::new(test_start(folder.path())).expect("session");
        put_remote_access(&mut session, true);
        let first = session.remote_key().cloned().expect("key");
        // Any other change of the prefs, and a restart.
        put_remote_access(&mut session, true);
        assert_eq!(session.remote_key(), Some(&first));
        let PrefsFile {
            prefs, remote_key, ..
        } = prefs_in_file(folder.path());
        let start = SessionStart {
            prefs,
            remote_key,
            ..test_start(folder.path())
        };
        let (mut session, _renderer) = Session::new(start).expect("session");
        assert_eq!(session.remote_key(), Some(&first));

        put_remote_access(&mut session, false);
        assert_eq!(session.remote_key(), None);
        put_remote_access(&mut session, true);
        let second = session.remote_key().expect("key");
        assert_ne!(second.token(), first.token());
    }

    #[test]
    fn remote_access_without_a_key_gets_one_at_the_start() {
        let folder = tempfile::tempdir().expect("folder");
        let old: PrefsFile = crate::persistence::read_document(
            r#"{"formatVersion":1,"prefs":{"tickHz":44.0,"lightAheadMs":30,"dmxOutputs":[],"programControl":{"input":null,"channels":{"kind":"omni"}},"tempo":"markers","controllers":[],"remoteAccess":true},"console":{"blackout":false,"audioVolume":1.0,"audioMuted":false,"locked":false}}"#,
        )
        .expect("prefs file without a key");
        let started_in = |folder: &std::path::Path| {
            let start = SessionStart {
                prefs: old.prefs.clone(),
                remote_key: old.remote_key.clone(),
                ..test_start(folder)
            };
            Session::new(start).expect("session").0
        };
        let session = started_in(folder.path());
        assert!(session.remote_key().is_some());
        assert_eq!(
            prefs_in_file(folder.path()).remote_key.as_ref(),
            session.remote_key()
        );

        // Without a key that lasts nobody gets in. A file stands where the folder should be.
        let blocked = folder.path().join("blocked");
        std::fs::write(&blocked, "").expect("file");
        let session = started_in(&blocked);
        assert_eq!(session.remote_key(), None);
        assert!(!session.prefs.current().remote_access());
    }

    #[test]
    fn clients_get_the_code_and_never_the_token() {
        let folder = tempfile::tempdir().expect("folder");
        let (mut session, _renderer) = Session::new(test_start(folder.path())).expect("session");
        let switched_on = put_remote_access(&mut session, true);
        let greeting = session.greeting_messages().concat();
        let key = session.remote_key().expect("key");
        let code = format!(r#""remoteCode":"{}""#, String::from(key.code()));
        for messages in [&switched_on, &greeting] {
            assert!(messages.contains(&code));
            assert!(!messages.contains(key.token().as_str()));
        }
        let printed = format!("{key:?}");
        assert!(!printed.contains(key.token().as_str()), "{printed}");
        assert!(!printed.contains(&String::from(key.code())), "{printed}");
    }

    const PLAY: &str = r#"{"formatVersion":1,"type":"console","body":{"kind":"play"}}"#;
    const STOP: &str = r#"{"formatVersion":1,"type":"console","body":{"kind":"stop"}}"#;

    fn stage_ids(session: &Session) -> Vec<Uuid> {
        session
            .history
            .present()
            .stages()
            .iter()
            .map(|stage| stage.id)
            .collect()
    }

    #[test]
    fn choosing_a_stage_is_no_undo_step_makes_the_show_unsaved_and_waits_for_stop() {
        let mut session = session();
        let first = session.active_stage;
        let response = session.respond(
            UI,
            &command(
                "stage.duplicate",
                &format!(r#"{{"id":"{first}","copyId":"{}"}}"#, Uuid::new_v4()),
            ),
        );
        assert!(is_applied(&response));
        let copy = stage_ids(&session)[1];
        assert_eq!(session.active_stage, copy, "the copy is chosen");
        session.mark_saved();
        session.respond(UI, PLAY);
        let choose = |stage: Uuid| {
            command(
                "session.setActiveStage",
                &format!(r#"{{"stageId":"{stage}"}}"#),
            )
        };
        assert!(!is_applied(&session.respond(UI, &choose(first))));
        session.respond(UI, STOP);
        assert!(is_applied(&session.respond(UI, &choose(first))));
        assert_eq!(session.active_stage, first);
        assert!(session.dirty());
        assert!(is_applied(&session.respond(UI, &choose(copy))));
        assert!(!session.dirty(), "back on the saved stage");
        assert!(!is_applied(
            &session.respond(UI, &choose(Uuid::from_u128(77)))
        ));
    }

    #[test]
    fn the_stage_changes_while_playing_as_one_undo_step() {
        let mut session = session();
        let stage = session.active_stage;
        let named = |name: &str| {
            command(
                "stage.put",
                &format!(
                    r#"{{"id":"{stage}","name":"{name}","width":6,"depth":4,"height":4,"universes":[1],"fixtureTypes":[],"fixtures":[],"showSetup":{{"zoneBoxes":[],"groupAssignments":[],"groupsLeftOut":[]}}}}"#
                ),
            )
        };
        let name = |session: &Session| session.history.present().stages()[0].name.clone();
        session.respond(UI, PLAY);
        assert!(is_applied(&session.respond(UI, &named("Club"))));
        assert!(is_applied(&session.respond(UI, &named("Hall"))));
        assert_eq!(name(&session), "Hall");
        assert!(session.playhead().playing);
        session.undo(Instant::now()).unwrap();
        assert_eq!(name(&session), "Club");
    }

    #[test]
    fn removing_the_chosen_stage_chooses_its_neighbor_and_waits_for_stop() {
        let mut session = session();
        let first = session.active_stage;
        let duplicate = |id: Uuid| {
            command(
                "stage.duplicate",
                &format!(r#"{{"id":"{id}","copyId":"{}"}}"#, Uuid::new_v4()),
            )
        };
        let remove = |id: Uuid| command("stage.remove", &format!(r#"{{"id":"{id}"}}"#));
        session.respond(UI, &duplicate(first));
        session.respond(UI, &duplicate(first));
        let [_, second, third] = stage_ids(&session)[..] else {
            panic!("three stages");
        };
        assert_eq!(
            session.active_stage, second,
            "the newer copy sits right after the original"
        );
        session.respond(UI, PLAY);
        assert!(!is_applied(&session.respond(UI, &duplicate(first))));
        let blank = serde_json::to_string(&crate::model::Stage::blank(Uuid::from_u128(78)));
        let add = command("stage.add", &blank.expect("json"));
        assert!(
            !is_applied(&session.respond(UI, &add)),
            "a new stage would be chosen too"
        );
        assert!(!is_applied(&session.respond(UI, &remove(second))));
        assert!(
            is_applied(&session.respond(UI, &remove(first))),
            "another stage goes also while playing"
        );
        session.respond(UI, STOP);
        assert!(is_applied(&session.respond(UI, &remove(second))));
        assert_eq!(session.active_stage, third);
        assert!(
            !is_applied(&session.respond(UI, &remove(third))),
            "the last stage stays"
        );
        assert!(is_applied(
            &session.respond(UI, &command("session.undo", "{}"))
        ));
        assert_eq!(
            session.active_stage, third,
            "an undo never switches the stage back"
        );
    }
}
