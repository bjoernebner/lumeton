use super::response::Applied;
use super::{Session, SessionError, blank_show_file, program_audio_files};
use crate::model::ShowFile;
use crate::persistence::{read_document_file, write_document_file};
use std::path::{Path, PathBuf};
use std::time::Instant;

impl Session {
    pub(super) fn new_show(&mut self, now: Instant) -> Result<Applied, SessionError> {
        self.install_show(blank_show_file(self.new_id), None, now)?;
        Ok(Applied::default())
    }

    /// Looks for the source files of the fixture types again, because the user may have put one
    /// into the store.
    pub(super) fn open_show(
        &mut self,
        path: String,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let path = absolute_path(path)?;
        let file = read_show_file(&path)?;
        self.open_file(file, Some(path), now)
    }

    pub(super) fn open_demo_show(&mut self, now: Instant) -> Result<Applied, SessionError> {
        let file = read_show_file(&self.demo_show)?;
        self.open_file(file, None, now)
    }

    fn open_file(
        &mut self,
        file: ShowFile,
        path: Option<PathBuf>,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        self.install_show(file, path, now)?;
        let log = self.source_files.look_again_in(self.history.present());
        Ok(Applied::default().with_log(log))
    }

    /// Without a path it goes where the show came from.
    pub(super) fn save_show(&mut self, path: Option<String>) -> Result<Applied, SessionError> {
        let path = path.map(absolute_path).transpose()?;
        self.write_to_path(path)?;
        Ok(Applied::default())
    }

    fn write_to_path(&mut self, path: Option<PathBuf>) -> Result<(), SessionError> {
        let path = match path {
            Some(path) => path,
            None => self.path.clone().ok_or(SessionError::ShowHasNoPath)?,
        };
        let show = self.history.present().clone();
        let file = ShowFile {
            active_stage_id: self.active_stage,
            relative_audio_paths: program_audio_files::relative_audio_paths(&show, &path),
            show,
        };
        write_document_file(SHOW_FILE, &path, &file)?;
        self.path = Some(path);
        self.mark_saved();
        self.news.show = true;
        Ok(())
    }
}

const SHOW_FILE: &str = "Show file";

/// The programs already have the paths of the audio files that moved along with the show.
pub(super) fn read_show_file(path: &Path) -> Result<ShowFile, SessionError> {
    let mut file: ShowFile = read_document_file(SHOW_FILE, path)?;
    let moved = program_audio_files::moved_with_show(&file, path);
    file.show = file.show.with_audio_paths(moved)?;
    Ok(file)
}

/// A relative path would depend on the folder the host was started in.
pub(super) fn absolute_path(path: String) -> Result<PathBuf, SessionError> {
    let path = PathBuf::from(path);
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(SessionError::PathNotAbsolute { path })
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::prefs::Prefs;
    use crate::protocol::Ack;
    use crate::session::{Reply, Response, SessionStart, test_start};
    use crate::tests::common::path_json;

    #[test]
    fn document_new_replaces_the_session() {
        let mut session = session();
        let request = mute(&session, true);
        session.respond(UI, &request);
        assert!(session.dirty());
        let response = session.respond(
            UI,
            r#"{"formatVersion":1,"type":"command","requestId":"new","op":"show.new","body":{}}"#,
        );
        assert!(matches!(response.reply, Reply::Ack(ack) if ack.ok));
        assert!(response.news.show);
        assert!(!session.dirty());
        assert!(session.path.is_none());
    }

    #[test]
    fn a_relative_show_path_is_rejected() {
        let mut session = session();
        for op in ["show.open", "show.saveAs"] {
            let response = session.respond(UI, &command(op, r#"{"path":"show.lum"}"#));
            assert!(matches!(
                response.reply,
                Reply::Ack(Ack {
                    ok: false,
                    error: Some(message),
                    ..
                }) if message == "Path show.lum is not absolute."
            ));
        }
    }

    #[test]
    fn the_demo_opens_as_a_show_without_a_file() {
        let folder = tempfile::tempdir().expect("folder");
        let mut session = Session::new(test_start(folder.path())).expect("session").0;
        let request = mute(&session, true);
        session.respond(UI, &request);
        let demo = session.history.present().clone();
        std::fs::create_dir(folder.path().join("shows")).expect("folder");
        let path = folder.path().join("shows").join("demo.lum");
        let save_as = format!(r#"{{"path":{}}}"#, path_json(&path));
        assert!(is_applied(
            &session.respond(UI, &command("show.saveAs", &save_as))
        ));

        session.respond(UI, &command("show.new", "{}"));
        assert!(is_applied(
            &session.respond(UI, &command("show.openDemo", "{}"))
        ));
        assert_eq!(session.history.present(), &demo);
        assert!(session.path.is_none());
    }

    #[test]
    fn document_new_keeps_prefs() {
        let folder = tempfile::tempdir().expect("folder");
        let mut session = Session::new(SessionStart {
            prefs: Prefs::default().with_tick_hz(25.0).expect("tick"),
            ..test_start(folder.path())
        })
        .expect("session")
        .0;
        session.respond(
            UI,
            r#"{"formatVersion":1,"type":"command","requestId":"new","op":"show.new","body":{}}"#,
        );
        assert_eq!(session.prefs.current().tick_hz(), 25.0);
    }

    #[test]
    fn only_undo_or_redo_back_to_the_saved_state_makes_the_show_clean() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("show.lum");
        let mut session = session();
        let request = mute(&session, true);
        session.respond(UI, &request);
        let save_as = format!(r#"{{"path":{}}}"#, path_json(&path));
        assert!(is_applied(
            &session.respond(UI, &command("show.saveAs", &save_as))
        ));
        assert!(!session.dirty());

        session.respond(UI, &command("session.undo", "{}"));
        assert!(session.dirty(), "undo leaves the saved state");
        session.respond(UI, &command("session.redo", "{}"));
        assert!(!session.dirty(), "redo returns to it");

        let request = mute(&session, false);
        session.respond(UI, &request);
        let request = mute(&session, true);
        session.respond(UI, &request);
        assert!(
            session.dirty(),
            "a value set back by hand is still an unsaved change"
        );
        session.respond(UI, &command("session.undo", "{}"));
        session.respond(UI, &command("session.undo", "{}"));
        assert!(!session.dirty());

        session.respond(UI, &command("session.undo", "{}"));
        let request = mute(&session, true);
        session.respond(UI, &request);
        assert!(
            session.dirty(),
            "a new branch never reaches the saved state"
        );
    }
    fn rejection(response: &Response) -> String {
        match &response.reply {
            Reply::Ack(Ack {
                ok: false,
                error: Some(message),
                ..
            }) => message.clone(),
            other => panic!("expected a rejection, got {other:?}"),
        }
    }

    #[test]
    fn a_saved_show_opens_again_as_it_was_and_a_file_that_cannot_be_opened_leaves_the_running_show()
    {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("show.lum");
        let open =
            |path: &Path| command("show.open", &format!(r#"{{"path":{}}}"#, path_json(path)));
        let mut session = session_with_percent_control();
        let request = mute(&session, true);
        session.respond(UI, &request);
        let saved = session.history.present().clone();
        let stage = session.active_stage;
        let save_as = format!(r#"{{"path":{}}}"#, path_json(&path));
        assert!(is_applied(
            &session.respond(UI, &command("show.saveAs", &save_as))
        ));

        session.respond(UI, &command("show.new", "{}"));
        assert_ne!(session.history.present(), &saved);
        let response = session.respond(UI, &open(&path));
        assert!(is_applied(&response));
        assert!(response.news.show);
        assert_eq!(session.history.present(), &saved);
        assert_eq!(session.active_stage, stage);
        assert_eq!(session.path.as_deref(), Some(path.as_path()));
        assert!(!session.dirty());

        // The running show has an unsaved change when a file fails to open.
        let request = mute(&session, false);
        session.respond(UI, &request);
        let running = session.history.present().clone();
        let text = std::fs::read_to_string(&path).expect("file");
        for (name, content, reason) in [
            (
                "field.lum",
                text.replacen("\"programs\":", "\"programms\":", 1),
                "is not valid: show.programms: unknown field `programms`",
            ),
            (
                "version.lum",
                text.replacen("\"formatVersion\": 1", "\"formatVersion\": 2", 1),
                "was made with a newer Lumeton. Update Lumeton to open it.",
            ),
            (
                "cut.lum",
                text[..text.len() / 2].to_owned(),
                "is not valid: ",
            ),
            ("missing.lum", String::new(), "could not be read: "),
        ] {
            let broken = folder.path().join(name);
            if name != "missing.lum" {
                std::fs::write(&broken, content).expect("write");
            }
            let response = session.respond(UI, &open(&broken));
            let error = rejection(&response);
            let start = format!("Show file {} {reason}", broken.display());
            assert!(error.starts_with(&start), "{name}: {error}");
            assert!(!response.news.show, "{name}");
            assert_eq!(session.history.present(), &running, "{name}");
            assert_eq!(session.path.as_deref(), Some(path.as_path()), "{name}");
            assert!(session.dirty(), "{name}");
        }
        // The change can still be undone.
        session.respond(UI, &command("session.undo", "{}"));
        assert_eq!(session.history.present(), &saved);
    }
}
