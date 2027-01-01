//! The commands that read a fixture file (GDTF, QLC+, OFL, Lightkey). A large one takes a while, and
//! pads, transport and MIDI must go on, so the command only makes a [`FixtureFileJob`]. The host runs
//! it on a thread of its own and brings back a [`ReadFixtureFile`], with which the session finishes
//! the command.

use super::response::{Applied, Handled, HostRequest, Response};
use super::show_file::absolute_path;
use super::{Session, SessionError};
use crate::model::{FixtureType, FixtureTypeFile};
use crate::protocol::{ServerMessage, encode};
use crate::source_file::{
    FixtureFileModes, ImportError, ImportedType, SourceFile, SourceMode, fixture_file_modes,
    import_fixture_file,
};
use crate::source_store::SourceStore;
use std::io;
use std::path::PathBuf;
use std::time::Instant;
use uuid::Uuid;

/// A fixture file to read for a command, away from the engine thread.
#[derive(Debug)]
pub struct FixtureFileJob {
    request_id: String,
    path: PathBuf,
    wanted: Wanted,
    store: SourceStore,
    new_id: fn() -> Uuid,
}

#[derive(Debug)]
pub(super) enum Wanted {
    Modes,
    Import { mode: String, into: ImportInto },
}

#[derive(Clone, Copy, Debug)]
pub(super) enum ImportInto {
    Library,
    Stage { stage_id: Uuid, copy_id: Uuid },
}

/// What a [`FixtureFileJob`] read, for the session.
#[derive(Debug)]
pub struct ReadFixtureFile {
    request_id: String,
    result: Result<Read, ImportError>,
}

#[derive(Debug)]
enum Read {
    Modes(FixtureFileModes),
    Import(Box<Import>),
}

/// Everything that takes long is done, also what the next show message needs: the file is in the store,
/// and the mode is read once more for what it still offers.
#[derive(Debug)]
struct Import {
    fixture_type: FixtureType,
    log_lines: Vec<String>,
    file: SourceFile,
    offered: Option<SourceMode>,
    kept: io::Result<()>,
    into: ImportInto,
}

impl Import {
    fn of(
        imported: ImportedType,
        into: ImportInto,
        store: &SourceStore,
        new_id: fn() -> Uuid,
    ) -> Self {
        let ImportedType {
            fixture_type,
            log_lines,
            bytes,
            file,
        } = imported;
        let source = fixture_type.source.as_ref();
        let offered = source.and_then(|source| SourceMode::read(&file, source, new_id).ok());
        let kept = source.map_or(Ok(()), |source| store.keep(source, &bytes));
        Self {
            fixture_type,
            log_lines,
            file,
            offered,
            kept,
            into,
        }
    }
}

impl FixtureFileJob {
    pub fn run(self) -> ReadFixtureFile {
        let (path, new_id) = (self.path.as_path(), self.new_id);
        let result = match self.wanted {
            Wanted::Modes => fixture_file_modes(path, new_id).map(Read::Modes),
            Wanted::Import { mode, into } => {
                import_fixture_file(path, &mode, new_id).map(|imported| {
                    Read::Import(Box::new(Import::of(imported, into, &self.store, new_id)))
                })
            }
        };
        ReadFixtureFile {
            request_id: self.request_id,
            result,
        }
    }
}

impl Session {
    pub(super) fn read_file_modes(
        &self,
        request_id: &str,
        path: String,
    ) -> Result<Applied, SessionError> {
        self.fixture_file_job(request_id, absolute_path(path)?, Wanted::Modes)
    }

    pub(super) fn import_mode_of_file(
        &self,
        request_id: &str,
        path: String,
        mode: Option<String>,
        into: ImportInto,
    ) -> Result<Applied, SessionError> {
        let path = absolute_path(path)?;
        let mode = mode.ok_or_else(|| SessionError::ModeNotNamed { path: path.clone() })?;
        self.fixture_file_job(request_id, path, Wanted::Import { mode, into })
    }

    fn fixture_file_job(
        &self,
        request_id: &str,
        path: PathBuf,
        wanted: Wanted,
    ) -> Result<Applied, SessionError> {
        Ok(Applied {
            host: Some(HostRequest::ReadFixtureFile(FixtureFileJob {
                request_id: request_id.to_owned(),
                path,
                wanted,
                store: self.source_files.store().clone(),
                new_id: self.new_id,
            })),
            ..Applied::default()
        })
    }

    /// Answers the command the file was read for, like [`Session::handle`].
    pub fn finish_fixture_file(&mut self, read: ReadFixtureFile, now: Instant) -> Handled {
        let response = self.respond_to_fixture_file(read, now);
        self.handled(response)
    }

    /// [`Session::finish_fixture_file`] before encoding.
    pub(super) fn respond_to_fixture_file(
        &mut self,
        read: ReadFixtureFile,
        now: Instant,
    ) -> Response {
        self.compile_gesture_due(now);
        let ReadFixtureFile { request_id, result } = read;
        let applied = match result {
            Ok(Read::Modes(FixtureFileModes { modes, log_lines })) => Ok(Applied::answered(
                encode(&ServerMessage::FixtureTypeFileModes {
                    request_id: &request_id,
                    modes: &modes,
                    log: &log_lines,
                }),
            )),
            Ok(Read::Import(import)) => self.bring_in(*import, now),
            Err(error) => Err(error.into()),
        };
        self.response_to(request_id, applied)
    }

    /// The show may be another one than when the command came; without its stage the import is
    /// rejected. The lines for the Log name what the DMX mode came without.
    fn bring_in(&mut self, import: Import, now: Instant) -> Result<Applied, SessionError> {
        let Import {
            mut fixture_type,
            mut log_lines,
            file,
            offered,
            kept,
            into,
        } = import;
        if let Some(source) = &fixture_type.source {
            // Without a place in the store the type comes all the same.
            log_lines.extend(self.source_files.learn(source, file, offered, kept));
        }
        let applied = match into {
            ImportInto::Library => {
                let name = fixture_type.name.clone();
                self.add_to_library(&name, &FixtureTypeFile::of(fixture_type), now)?
            }
            ImportInto::Stage { stage_id, copy_id } => {
                self.end_gesture(now);
                fixture_type.id = copy_id;
                self.add_fixture_type(stage_id, fixture_type, now)?
            }
        };
        Ok(applied.with_log(log_lines))
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::gdtf_import::test_files::{mode, plain, simple, write_gdtf};
    use crate::session::{Outgoing, Reply};
    use crate::tests::common::path_json;

    /// Sends an import onto the stage and returns the job the host gets.
    fn job_for(session: &mut Session, folder: &tempfile::TempDir) -> FixtureFileJob {
        let path = folder.path().join("spot.gdtf");
        let description = plain(&mode("1ch", "Base", &simple("Base", 1, "Dimmer")));
        write_gdtf(&path, &description, &[]);
        let stage_id = session.history.present().stages()[0].id;
        let copy_id = Uuid::new_v4();
        let body = format!(
            r#"{{"stageId":"{stage_id}","path":{},"mode":"1ch","copyId":"{copy_id}"}}"#,
            path_json(&path)
        );
        let import = command("fixtureType.importFile", &body);
        let response = session.respond_at(UI, &import, Instant::now());
        assert_eq!(response.reply, Reply::None);
        match response.host {
            Some(HostRequest::ReadFixtureFile(job)) => job,
            other => panic!("{other:?}"),
        }
    }

    fn stage_types(session: &Session) -> usize {
        let stage = &session.history.present().stages()[0];
        stage.fixture_types.len()
    }

    #[test]
    fn an_import_that_is_read_during_a_drag_keeps_what_the_drag_did() {
        let folder = tempfile::tempdir().unwrap();
        let mut session = session();
        let job = job_for(&mut session, &folder);
        session.respond(UI, &blend_message(&session, 0.25));
        let response = session.respond_to_fixture_file(job.run(), Instant::now());
        assert!(is_applied(&response), "{response:?}");
        session.respond(UI, &console_message(r#"{"kind":"gestureEnd"}"#));
        assert_eq!(stage_types(&session), 1);
        assert!((committed_blend(&session) - 0.25).abs() < 1e-6);
    }

    /// On the engine thread a slow disk would hold up pads and MIDI.
    #[test]
    fn the_file_lies_in_the_store_before_the_session_hears_of_it() {
        let folder = tempfile::tempdir().unwrap();
        let mut session = session();
        let job = job_for(&mut session, &folder);
        let store = job.store.clone();
        let Ok(Read::Import(import)) = job.run().result else {
            panic!("no import");
        };
        let source = import.fixture_type.source.unwrap();
        assert!(store.find(&source).is_ok());
    }

    #[test]
    fn an_import_whose_stage_is_gone_when_the_file_is_read_is_rejected() {
        let folder = tempfile::tempdir().unwrap();
        let mut session = session();
        let job = job_for(&mut session, &folder);
        session.respond(UI, &command("show.new", "{}"));
        let handled = session.finish_fixture_file(job.run(), Instant::now());
        let [Outgoing { text, .. }] = &handled.messages[..] else {
            panic!("{:?}", handled.messages);
        };
        assert!(text.contains(r#""ok":false"#), "{text}");
        assert_eq!(stage_types(&session), 0);
    }
}
