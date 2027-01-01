use super::fixture_file::ImportInto;
use super::response::Applied;
use super::show_file::absolute_path;
use super::{Session, SessionError};
use crate::library::{
    LibraryContent, LibraryEntryKind, MoveStopped, MovedLibraryEntry, Named, TRASH, read_named_file,
};
use crate::midi::controller_profile::ControllerProfile;
use crate::model::ShowEdit;
use crate::model::{
    Effect, EffectFile, Fixture, FixtureSource, FixtureType, FixtureTypeFile, ObjectKind,
    ShowError, SourceFormat, Stage, StageFile,
};
use crate::persistence::write_document_file;
use crate::protocol::{NewFixture, NewFixtureAddress, ServerMessage, encode};
use crate::source_file::{SourceOfferError, SourceOffers, source_offers, with_source_offers};
use std::num::NonZeroUsize;
use std::path::Path;
use std::time::Instant;
use uuid::Uuid;

impl Session {
    /// Reads both libraries anew. The controllers follow, because a profile may have changed on the
    /// disk.
    pub(super) fn list_library(
        &mut self,
        request_id: &str,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        self.load_controllers(now);
        Ok(Applied::answered(
            self.library_message(Some(request_id), &[]),
        ))
    }

    /// The whole entry, for display. No client shows controller profiles, so they are not handed
    /// out.
    pub(super) fn read_library_entry(
        &self,
        request_id: &str,
        kind: LibraryEntryKind,
        id: Uuid,
    ) -> Result<Applied, SessionError> {
        let answer = match kind {
            LibraryEntryKind::Effect => encode(&ServerMessage::LibraryEffect {
                request_id,
                effect: &self.library.read::<EffectFile>(id)?.into_effect(id),
            }),
            LibraryEntryKind::FixtureType => {
                let fixture_type = self.library_fixture_type(id)?;
                encode(&ServerMessage::LibraryFixtureType {
                    request_id,
                    fixture_type: &fixture_type,
                    source_file: self.source_files.states([&fixture_type]).pop(),
                    factory_gobos: self.factory_gobos.pictures_of([&fixture_type]),
                })
            }
            LibraryEntryKind::Stage => {
                let Named { name, content } = self.library.read::<StageFile>(id)?;
                encode(&ServerMessage::LibraryStage {
                    request_id,
                    stage: &content.stage(id, name),
                })
            }
            LibraryEntryKind::ControllerProfile => {
                return Err(SessionError::NotHandedOut { kind });
            }
        };
        Ok(Applied::answered(answer))
    }

    /// Every client gets the new list, and the controllers read their profiles again.
    pub(super) fn library_changed(&mut self, now: Instant) -> Applied {
        self.news.library = true;
        self.load_controllers(now);
        Applied::default()
    }

    /// The controllers keep the profiles that got another id, even if the prefs file cannot be
    /// written.
    pub(super) fn library_entries_moved(
        &mut self,
        moved: Vec<MovedLibraryEntry>,
        now: Instant,
    ) -> Applied {
        let mut log = Vec::new();
        if let Some(prefs) = self.prefs.current().with_moved_profiles(&moved) {
            let written = self.prefs.put_in_any_case(prefs);
            self.news.show = true;
            log.extend(written.err().map(|error| error.to_string()));
        }
        self.news.moved.extend(moved);
        self.library_changed(now).with_log(log)
    }

    /// For a command that may stop halfway: everyone also hears of what moved before that.
    pub(super) fn library_entries_moved_or_stopped(
        &mut self,
        moved: Result<Vec<MovedLibraryEntry>, MoveStopped>,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let MoveStopped { moved, error } = match moved {
            Ok(moved) => return Ok(self.library_entries_moved(moved, now)),
            Err(stopped) => stopped,
        };
        if !moved.is_empty() {
            for line in self.library_entries_moved(moved, now).log {
                self.news.report(&line);
            }
        }
        Err((*error).into())
    }

    /// Moves the entry's file to the system's bin. Devices with a deleted controller profile are
    /// left without one, even if the prefs file cannot be written.
    pub(super) fn delete_library_entry(
        &mut self,
        kind: LibraryEntryKind,
        id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let name = self.library.delete(kind, id)?;
        let mut line = vec![moved_to_trash(&name)];
        if kind == LibraryEntryKind::ControllerProfile {
            let (prefs, freed) = self.prefs.current().without_profile(id);
            if !freed.is_empty() {
                let written = self.prefs.put_in_any_case(prefs);
                self.news.show = true;
                line.extend(
                    freed
                        .iter()
                        .map(|input| format!("{input} now has no profile.")),
                );
                line.extend(written.err().map(|error| error.to_string()));
            }
        }
        Ok(self.library_changed(now).with_log(vec![line.join(" ")]))
    }

    pub(super) fn delete_broken_library_file(
        &mut self,
        kind: LibraryEntryKind,
        path: &str,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        self.library.delete_broken_file(kind, path)?;
        let name = Path::new(path).file_name().map_or_else(
            || path.to_string(),
            |name| name.to_string_lossy().into_owned(),
        );
        Ok(self
            .library_changed(now)
            .with_log(vec![moved_to_trash(&name)]))
    }

    pub(super) fn show_effect(&self, id: Uuid) -> Result<Effect, ShowError> {
        let effects = self.history.present().effects();
        let effect = effects.iter().find(|effect| effect.id == id);
        effect.cloned().ok_or(ShowError::NotFound {
            kind: ObjectKind::Effect,
            id,
        })
    }

    pub(super) fn import_library_effect(
        &mut self,
        id: Uuid,
        copy_id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let effect = self.library.read::<EffectFile>(id)?;
        self.add_effect_copy(effect, copy_id, now)
    }

    pub(super) fn import_effect_file(
        &mut self,
        path: String,
        copy_id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        self.add_effect_copy(read_file::<EffectFile>(path)?, copy_id, now)
    }

    /// With fresh ids, so it never collides with an earlier copy.
    fn add_effect_copy(
        &mut self,
        effect: Named<EffectFile>,
        copy_id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let copy = effect
            .into_effect(copy_id)
            .with_fresh_ids(copy_id, &mut self.new_id);
        self.apply_show_edit(ShowEdit::AddEffect(copy), now)
    }

    /// Always a new type of the stage. Whether two types describe the same device is up to the
    /// user.
    pub(super) fn import_library_fixture_type(
        &mut self,
        stage_id: Uuid,
        id: Uuid,
        copy_id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let fixture_type = self.library_fixture_type(id)?;
        let copy = fixture_type.with_fresh_ids(copy_id, &mut self.new_id);
        self.add_fixture_type(stage_id, copy, now)
    }

    fn library_fixture_type(&self, id: Uuid) -> Result<FixtureType, SessionError> {
        let named = self.library.read::<FixtureTypeFile>(id)?;
        Ok(named.into_fixture_type(id))
    }

    /// A file of another program comes in once the host has read it.
    pub(super) fn import_fixture_type_file(
        &mut self,
        request_id: &str,
        stage_id: Uuid,
        path: String,
        mode: Option<String>,
        copy_id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        if is_foreign_file(&path) {
            let into = ImportInto::Stage { stage_id, copy_id };
            return self.import_mode_of_file(request_id, path, mode, into);
        }
        let copy = read_file::<FixtureTypeFile>(path)?
            .into_fixture_type(copy_id)
            .with_fresh_ids(copy_id, &mut self.new_id);
        self.add_fixture_type(stage_id, copy, now)
    }

    /// The type must be new: `fixtureType.put` would replace one with the same id.
    pub(super) fn add_fixture_type(
        &mut self,
        stage_id: Uuid,
        fixture_type: FixtureType,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let edit = ShowEdit::AddFixtureType {
            stage_id,
            fixture_type,
        };
        self.apply_show_edit(edit, now)
    }

    pub(super) fn import_library_stage(
        &mut self,
        id: Uuid,
        copy_id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let stage_file = self.library.read::<StageFile>(id)?;
        self.add_stage_copy(stage_file, copy_id, now)
    }

    pub(super) fn import_stage_file(
        &mut self,
        path: String,
        copy_id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let stage_file = read_file::<StageFile>(path)?;
        self.add_stage_copy(stage_file, copy_id, now)
    }

    /// The new stage plays at once, so this is refused while the show plays.
    fn add_stage_copy(
        &mut self,
        stage_file: Named<StageFile>,
        copy_id: Uuid,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let Named { name, content } = stage_file;
        let stage = content.as_new_stage(copy_id, name, &mut self.new_id);
        let applied = self.apply_show_edit(ShowEdit::AddStage(stage), now)?;
        let log = self.source_files.look_again_in(self.history.present());
        Ok(applied.with_log(log))
    }

    /// A type of the stage, or a copy of a library type that comes onto the stage with the fixture.
    fn type_for_patch(
        &self,
        stage: &Stage,
        fixture_type_id: Uuid,
    ) -> Result<PatchType, SessionError> {
        if stage.fixture_type(fixture_type_id).is_some() {
            return Ok(PatchType {
                id: fixture_type_id,
                imported: None,
            });
        }
        let mut new_id = self.new_id;
        let fixture_type = self.library_fixture_type(fixture_type_id)?;
        let copy = fixture_type.with_fresh_ids(new_id(), &mut new_id);
        Ok(PatchType {
            id: copy.id,
            imported: Some(copy),
        })
    }

    /// The fixture gets the lowest free number of its stage.
    pub(super) fn patch_fixture(
        &mut self,
        NewFixture {
            stage_id,
            fixture_type_id,
            start_address,
            place,
            fixture_id,
        }: NewFixture,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let show = self.history.present();
        let PatchType {
            id: fixture_type_id,
            imported: imported_type,
        } = self.type_for_patch(show.stage(stage_id)?, fixture_type_id)?;
        let number = show.free_fixture_number(stage_id)?;
        let start_address = match start_address {
            NewFixtureAddress::At { address } => address,
            NewFixtureAddress::AfterLast { universe } => {
                let stage = show.stage(stage_id)?;
                let fixture_type = imported_type
                    .as_ref()
                    .or_else(|| stage.fixture_type(fixture_type_id));
                // A type without channels counts as one address here.
                let channel_count = fixture_type
                    .and_then(|fixture_type| NonZeroUsize::new(fixture_type.channel_count()))
                    .unwrap_or(NonZeroUsize::MIN);
                stage
                    .free_address_after_last(universe, channel_count)
                    .ok_or(ShowError::NoRoomForFixture {
                        stage_id,
                        channel_count,
                    })?
            }
        };
        let fixture = Fixture::new(fixture_id, fixture_type_id, number, start_address, place);
        let edit = ShowEdit::PatchFixture {
            stage_id,
            imported_type,
            fixture,
        };
        self.apply_show_edit(edit, now)
    }

    /// Of a fixture file of another program the DMX mode `mode` is imported, once the host has read
    /// it.
    pub(super) fn import_file_into_library(
        &mut self,
        request_id: &str,
        kind: LibraryEntryKind,
        path: String,
        mode: Option<String>,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        match kind {
            LibraryEntryKind::Effect => self.add_file_to_library::<EffectFile>(path, now),
            LibraryEntryKind::FixtureType if is_foreign_file(&path) => {
                self.import_mode_of_file(request_id, path, mode, ImportInto::Library)
            }
            LibraryEntryKind::FixtureType => self.add_file_to_library::<FixtureTypeFile>(path, now),
            LibraryEntryKind::Stage => self.add_file_to_library::<StageFile>(path, now),
            LibraryEntryKind::ControllerProfile => {
                self.add_file_to_library::<ControllerProfile>(path, now)
            }
        }
    }

    fn add_file_to_library<T: LibraryContent>(
        &mut self,
        path: String,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let Named { name, content } = read_file::<T>(path)?;
        self.add_to_library(&name, &content, now)
    }

    pub(super) fn export_library_entry_to_file(
        &self,
        kind: LibraryEntryKind,
        id: Uuid,
        path: String,
    ) -> Result<Applied, SessionError> {
        let library = &self.library;
        match kind {
            LibraryEntryKind::Effect => {
                Self::write_to_file(&library.read::<EffectFile>(id)?.content, path)
            }
            LibraryEntryKind::FixtureType => {
                Self::write_to_file(&library.read::<FixtureTypeFile>(id)?.content, path)
            }
            LibraryEntryKind::Stage => {
                Self::write_to_file(&library.read::<StageFile>(id)?.content, path)
            }
            LibraryEntryKind::ControllerProfile => {
                Self::write_to_file(&library.read::<ControllerProfile>(id)?.content, path)
            }
        }
    }

    pub(super) fn write_to_file<T: LibraryContent>(
        document: &T,
        path: String,
    ) -> Result<Applied, SessionError> {
        write_document_file(T::KIND.file_words(), &absolute_path(path)?, document)?;
        Ok(Applied::default())
    }

    /// Looks for the file in the store again, because the user may have put it there. Without the
    /// file nothing is offered, and a Log line says where it belongs.
    pub(super) fn read_source_offers(
        &mut self,
        request_id: &str,
        fixture_type_id: Uuid,
    ) -> Result<Applied, SessionError> {
        let fixture_type = self.history.present().fixture_type(fixture_type_id)?;
        let source = source_of(fixture_type)?;
        let changed = self.source_files.look_again(source);
        let (offers, present, log) = match self.source_files.file(source) {
            Ok(file) => {
                let mode = self.source_files.mode(source, &file)?;
                let SourceOffers { offers, log_lines } = source_offers(fixture_type, source, &mode);
                (offers, true, log_lines)
            }
            Err(missing) => (Vec::new(), false, vec![missing.to_string()]),
        };
        let answer = encode(&ServerMessage::FixtureTypeSourceOffers {
            request_id,
            offers: &offers,
            present,
            log: &log,
        });
        self.news.show |= changed;
        Ok(Applied::answered(answer))
    }

    /// One undo step. Refused without the file.
    pub(super) fn add_from_source(
        &mut self,
        fixture_type_id: Uuid,
        offers: &[usize],
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let show = self.history.present();
        let fixture_type = show.fixture_type(fixture_type_id)?;
        let stage_id = show.stage_of_fixture_type(fixture_type_id)?.id;
        let source = source_of(fixture_type)?;
        let file = self
            .source_files
            .file(source)
            .map_err(SessionError::SourceMissing)?;
        let mode = self.source_files.mode(source, &file)?;
        let fixture_type = with_source_offers(fixture_type, source, &mode, offers, self.new_id)?;
        self.apply_show_edit(put_on_stage(stage_id, fixture_type), now)
    }

    /// Always as an entry of its own on the top level of the user library.
    pub(super) fn add_to_library<T: LibraryContent>(
        &mut self,
        name: &str,
        content: &T,
        now: Instant,
    ) -> Result<Applied, SessionError> {
        let id = self.library.create(name, content)?;
        Ok(Applied {
            library_entry_id: Some(id),
            ..self.library_changed(now)
        })
    }
}

/// The type a new fixture gets.
struct PatchType {
    id: Uuid,
    /// Set when it comes from the library.
    imported: Option<FixtureType>,
}

/// Whether the file is a fixture file of another program. Everything else is read as a `.lumtype`.
fn is_foreign_file(path: &str) -> bool {
    SourceFormat::of_path(Path::new(path)).is_some()
}

fn put_on_stage(stage_id: Uuid, fixture_type: FixtureType) -> ShowEdit {
    ShowEdit::PutFixtureType {
        stage_id,
        fixture_type,
    }
}

/// A type built in Lumeton has none.
fn source_of(fixture_type: &FixtureType) -> Result<&FixtureSource, SourceOfferError> {
    let type_id = fixture_type.id;
    fixture_type
        .source
        .as_ref()
        .ok_or(SourceOfferError::NoSource { type_id })
}

/// `"Strobe" moved to the Trash.`
fn moved_to_trash(name: &str) -> String {
    format!("\"{name}\" moved to the {TRASH}.")
}

fn read_file<T: LibraryContent>(path: String) -> Result<Named<T>, SessionError> {
    Ok(read_named_file(
        T::KIND.file_words(),
        &absolute_path(path)?,
    )?)
}

#[cfg(test)]
mod tests {
    use crate::library::{Library, LibraryEntry, LibraryEntryContent, TRASH};
    use crate::midi::controller_profile::ControllerProfile;
    use crate::model::{
        Effect, EffectFile, EffectType, FixtureType, FixtureTypeFile, ShowError, StageFile,
        test_types,
    };
    use crate::protocol::Ack;
    use crate::session::tests::{EFFECT, session_with_percent_control};
    use crate::session::{InputSource, Session, test_start};
    use crate::session::{Recipient, Reply};
    use crate::tests::common::path_json;
    use std::time::Instant;

    const UI: InputSource = InputSource::LocalClient(1);
    use tempfile::TempDir;
    use uuid::Uuid;

    /// The folder is deleted when the test drops it.
    fn session_with_library() -> (TempDir, Library, Session) {
        let folder = tempfile::tempdir().expect("folder");
        let env = test_start(folder.path());
        let library = env.library.clone();
        let session = Session::new(env).expect("session").0;
        (folder, library, session)
    }

    fn user_entries(library: &Library) -> Vec<LibraryEntry> {
        let listing = library.list();
        assert_eq!(listing.file_errors, Vec::<String>::new());
        listing.user.all_entries().cloned().collect()
    }

    fn command(session: &mut Session, op: &str, body: &str) -> Reply {
        session
            .respond(UI, &format!(
                r#"{{"formatVersion":1,"type":"command","requestId":"r","op":"{op}","body":{body}}}"#
            ))
            .reply
    }

    fn applied(log: Vec<String>) -> Reply {
        Reply::Ack(Ack {
            request_id: "r".into(),
            ok: true,
            error: None,
            message: None,
            log,
            library_entry_id: None,
        })
    }

    /// Puts an effect into the library and returns its id there.
    fn effect_in(library: &Library, name: &str) -> Uuid {
        let effect = Effect::new(Uuid::nil(), String::new(), EffectType::Dim);
        let added = library.create(name, &EffectFile::of(effect));
        added.expect("effect")
    }

    fn type_in(library: &Library, fixture_type: FixtureType) -> Uuid {
        let name = fixture_type.name.clone();
        let added = library.create(&name, &FixtureTypeFile::of(fixture_type));
        added.expect("type")
    }

    /// Sends a command that adds an entry to the library and returns its id.
    fn added(session: &mut Session, op: &str, body: &str) -> Uuid {
        match command(session, op, body) {
            Reply::Ack(Ack {
                library_entry_id: Some(id),
                ..
            }) => id,
            other => panic!("{other:?}"),
        }
    }

    /// The only ids that changed.
    fn moved_to(session: &mut Session, op: &str, body: &str) -> Vec<Uuid> {
        let response = session.respond(UI, &super::super::tests::command(op, body));
        assert!(
            matches!(response.reply, Reply::Ack(Ack { ok: true, .. })),
            "{op}: {response:?}"
        );
        assert!(response.news.library && !response.news.show, "{op}");
        response.news.moved.iter().map(|entry| entry.to).collect()
    }

    /// Sends a command with a new `copyId` and returns that id.
    fn created(session: &mut Session, op: &str, body: &str) -> Uuid {
        let body = with_copy_id(body);
        let reply = command(session, op, &body);
        assert!(
            matches!(reply, Reply::Ack(Ack { ok: true, .. })),
            "{reply:?}"
        );
        let body: serde_json::Value = serde_json::from_str(&body).expect("body");
        serde_json::from_value(body["copyId"].clone()).expect("id")
    }

    #[test]
    fn importing_a_library_effect_adds_a_copy_to_the_show() {
        let (_folder, library, mut session) = session_with_library();
        let effect_id = effect_in(&library, "Wash");

        let copy = created(
            &mut session,
            "library.importEffect",
            &format!(r#"{{"id":"{effect_id}"}}"#),
        );
        assert_ne!(copy, effect_id);
        assert!(session.dirty());
        let in_show = session
            .history
            .present()
            .effects()
            .iter()
            .find(|e| e.id == copy);
        assert_eq!(in_show.expect("copy").name, "Wash");
    }

    #[test]
    fn a_library_effect_goes_into_a_file_and_a_file_comes_into_the_library() {
        let (folder, library, mut session) = session_with_library();
        let effect_id = effect_in(&library, "Wash");
        let path = folder.path().join("wash from Tom.lumfx");
        let file = format!(
            r#"{{"kind":"effect","id":"{effect_id}","path":{}}}"#,
            path_json(&path)
        );
        assert!(matches!(
            command(&mut session, "library.exportToFile", &file),
            Reply::Ack(Ack { ok: true, .. })
        ));
        let read = format!(r#"{{"kind":"effect","path":{}}}"#, path_json(&path));
        let imported = added(&mut session, "library.importFile", &read);
        let entries = user_entries(&library);
        let names: Vec<(Uuid, &str)> = entries
            .iter()
            .map(|entry| (entry.id, entry.name.as_str()))
            .collect();
        // The entry has the name of the file.
        assert_eq!(names, [(effect_id, "Wash"), (imported, "wash from Tom")]);
        assert!(!session.dirty());

        let unknown = format!(
            r#"{{"kind":"effect","id":"{}","path":{}}}"#,
            Uuid::from_u128(99),
            path_json(&path)
        );
        assert_eq!(
            command(&mut session, "library.exportToFile", &unknown),
            Reply::Ack(Ack::rejected(
                "r".into(),
                format!("Effect {} is not in the library.", Uuid::from_u128(99))
            ))
        );
    }

    #[test]
    fn every_export_from_the_show_is_a_library_entry_of_its_own() {
        let (_folder, library, mut session) = session_with_library();
        let show_effect = Effect::new(Uuid::from_u128(23), "Wash 1/2".into(), EffectType::Dim);
        let put = serde_json::to_string(&show_effect).expect("json");
        command(&mut session, "effect.put", &put);
        let body = format!(r#"{{"id":"{}"}}"#, show_effect.id);
        let first = added(&mut session, "library.exportEffect", &body);
        let second = added(&mut session, "library.exportEffect", &body);
        let entries = user_entries(&library);
        let names: Vec<(Uuid, &str)> = entries
            .iter()
            .map(|entry| (entry.id, entry.name.as_str()))
            .collect();
        assert_eq!(names, [(first, "Wash 1_2"), (second, "Wash 1_2 (2)")]);
        assert_eq!(session.history.present().effects()[0].name, "Wash 1/2");
    }

    #[test]
    fn rename_and_delete_change_the_library_and_publish_its_list() {
        let (_folder, library, mut session) = session_with_library();
        let effect_id = effect_in(&library, "Wash");
        let rename = format!(r#"{{"kind":"effect","id":"{effect_id}","name":"Flood"}}"#);
        let [effect_id] = moved_to(&mut session, "library.rename", &rename)[..] else {
            panic!("one entry has another id");
        };
        assert_eq!(
            library.read::<EffectFile>(effect_id).expect("read").name,
            "Flood"
        );

        let deleted = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"r","op":"library.delete","body":{{"kind":"effect","id":"{effect_id}"}}}}"#
        ));
        assert!(deleted.news.library);
        assert!(!deleted.news.show);
        assert_eq!(
            deleted.reply,
            applied(vec![format!("\"Flood\" moved to the {TRASH}.")])
        );
        assert!(user_entries(&library).is_empty());

        let again = command(
            &mut session,
            "library.delete",
            &format!(r#"{{"kind":"effect","id":"{effect_id}"}}"#),
        );
        assert_eq!(
            again,
            Reply::Ack(Ack::rejected(
                "r".into(),
                format!("Effect {effect_id} is not in the library.")
            ))
        );
    }

    /// The library holds the profile `Pads`, and the input `APC mini mk2` plays with it.
    fn session_with_controller() -> (TempDir, Session, Uuid) {
        let (folder, library, mut session) = session_with_library();
        let profile = crate::midi::controller_profile::test_profiles::profile(Vec::new());
        let profile_id = library.create("Pads", &profile).expect("profile");
        let prefs = format!(
            r#"{{"tickHz":44.0,"lightAheadMs":30,"dmxOutputs":[],"programControl":{{"input":null,"channels":{{"kind":"omni"}}}},"tempo":"markers","controllers":[{{"input":{{"kind":"port","name":"APC mini mk2"}},"profileId":"{profile_id}"}}],"remoteAccess":false}}"#
        );
        command(&mut session, "prefs.put", &prefs);
        assert_eq!(session.controllers().len(), 1);
        (folder, session, profile_id)
    }

    /// The profiles in the prefs file.
    fn written_profiles(folder: &TempDir) -> Vec<Uuid> {
        let written = crate::prefs::read_file(&folder.path().join("prefs.json"));
        let written = written.expect("prefs file").expect("written");
        let controllers = written.prefs.controllers().iter();
        controllers.map(|assigned| assigned.profile_id).collect()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn unpacking_that_stops_halfway_publishes_what_has_moved() {
        use std::os::unix::ffi::OsStrExt;
        let (folder, mut session, profile_id) = session_with_controller();
        let kind = "controllerProfile";
        for (op, body) in [
            (
                "library.createFolder",
                format!(r#"{{"kind":"{kind}","name":"Tour"}}"#),
            ),
            (
                "library.moveEntries",
                format!(r#"{{"kind":"{kind}","ids":["{profile_id}"],"folder":"Tour"}}"#),
            ),
        ] {
            command(&mut session, op, &body);
        }
        // A name that is no UTF-8 stays where it is, and with it the folder.
        let tour = folder.path().join("library/Controller Profiles/Tour");
        let foreign = std::ffi::OsStr::from_bytes(b"\xff.txt");
        std::fs::write(tour.join(foreign), "").expect("file");
        let unpack = super::super::tests::command(
            "library.unpackFolder",
            &format!(r#"{{"kind":"{kind}","folder":"Tour"}}"#),
        );
        let response = session.respond(UI, &unpack);
        assert!(matches!(response.reply, Reply::Ack(Ack { ok: false, .. })));
        assert!(response.news.library && response.news.show);
        assert_eq!(session.controllers()[0].profile_id, profile_id);
        assert_eq!(written_profiles(&folder), [profile_id]);
    }

    #[test]
    fn a_device_keeps_its_controller_profile_when_that_is_renamed_or_moved() {
        let (folder, mut session, profile_id) = session_with_controller();
        let kind = "controllerProfile";
        for (op, body) in [
            (
                "library.rename",
                format!(r#"{{"kind":"{kind}","id":"{profile_id}","name":"Left Pads"}}"#),
            ),
            (
                "library.createFolder",
                format!(r#"{{"kind":"{kind}","name":"Tour"}}"#),
            ),
        ] {
            let reply = command(&mut session, op, &body);
            assert_eq!(reply, applied(Vec::new()), "{op}");
        }
        let id = session.controllers()[0].profile_id;
        assert_ne!(id, profile_id);
        for (op, body) in [
            (
                "library.moveEntries",
                format!(r#"{{"kind":"{kind}","ids":["{id}"],"folder":"Tour"}}"#),
            ),
            (
                "library.renameFolder",
                format!(r#"{{"kind":"{kind}","folder":"Tour","name":"Club"}}"#),
            ),
            (
                "library.unpackFolder",
                format!(r#"{{"kind":"{kind}","folder":"Club"}}"#),
            ),
        ] {
            let before = session.controllers()[0].profile_id;
            let response = session.respond(UI, &super::super::tests::command(op, &body));
            assert!(response.news.show, "{op}: the prefs changed");
            let now = session.controllers()[0].profile_id;
            assert_ne!(now, before, "{op}");
            assert_eq!(written_profiles(&folder), [now], "{op}");
            assert!(
                session.library.read::<ControllerProfile>(now).is_ok(),
                "{op}"
            );
        }
        assert_eq!(session.controllers()[0].profile_id, id, "back on top");
    }

    #[test]
    fn deleting_a_controller_profile_leaves_the_devices_that_played_with_it_without_one() {
        let (folder, mut session, profile_id) = session_with_controller();
        let deleted = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"r","op":"library.delete","body":{{"kind":"controllerProfile","id":"{profile_id}"}}}}"#
        ));
        assert_eq!(
            deleted.reply,
            applied(vec![format!(
                "\"Pads\" moved to the {TRASH}. APC mini mk2 now has no profile."
            )])
        );
        assert!(deleted.news.show, "the prefs changed");
        assert!(deleted.news.library);
        assert_eq!(session.controllers(), []);
        assert_eq!(written_profiles(&folder), Vec::<Uuid>::new());
    }

    fn dimmer_type() -> FixtureType {
        test_types::dimmer_type(Uuid::nil(), "Dimmer")
    }

    /// Patches a fixture and returns its id with the reply.
    fn patch(session: &mut Session, type_id: Uuid, start_address: u16) -> (Uuid, Reply) {
        let stage_id = session.active_stage;
        let fixture_id = Uuid::new_v4();
        let body = serde_json::json!({
            "stageId": stage_id,
            "fixtureTypeId": type_id,
            "startAddress": {"kind": "at", "address": {"universe": 1, "address": start_address}},
            "place": {"x": f64::from(start_address) / 4.0, "y": 1.0, "z": 4.0},
            "fixtureId": fixture_id,
        });
        let reply = command(session, "fixture.patch", &body.to_string());
        (fixture_id, reply)
    }

    /// [`patch`] that must succeed.
    fn patched(session: &mut Session, type_id: Uuid, start_address: u16) -> Uuid {
        let (fixture_id, reply) = patch(session, type_id, start_address);
        assert!(
            matches!(reply, Reply::Ack(Ack { ok: true, .. })),
            "{reply:?}"
        );
        fixture_id
    }

    fn fixtures(session: &Session) -> &imbl::Vector<crate::model::Fixture> {
        &session.history.present().stages()[0].fixtures
    }

    /// Of the first stage.
    fn stage_types(session: &Session) -> &imbl::Vector<FixtureType> {
        &session.history.present().stages()[0].fixture_types
    }

    fn import_type(session: &mut Session, type_id: Uuid) -> Uuid {
        let stage_id = session.active_stage;
        created(
            session,
            "library.importFixtureType",
            &format!(r#"{{"stageId":"{stage_id}","id":"{type_id}"}}"#),
        )
    }

    #[test]
    fn what_a_command_makes_new_never_takes_the_id_of_what_is_there() {
        let (_folder, library, mut session) = session_with_rig();
        let fixture = fixtures(&session)[0].id;
        let stage_type = stage_types(&session)[0].id;
        let stage_id = session.active_stage;
        let library_type = user_entries(&library)[0].id;
        let effect = effect_in(&library, "Wash");
        let in_show = created(
            &mut session,
            "library.importEffect",
            &format!(r#"{{"id":"{effect}"}}"#),
        );
        let show_before = session.history.present().clone();

        let taken = [
            (
                "library.importEffect",
                format!(r#"{{"id":"{effect}","copyId":"{in_show}"}}"#),
                format!("Effect {in_show} exists already"),
            ),
            (
                "library.importFixtureType",
                format!(
                    r#"{{"stageId":"{stage_id}","id":"{library_type}","copyId":"{stage_type}"}}"#
                ),
                format!("Fixture type {stage_type} exists already"),
            ),
            (
                "fixture.patch",
                format!(
                    r#"{{"stageId":"{stage_id}","fixtureTypeId":"{stage_type}","startAddress":{{"kind":"at","address":{{"universe":1,"address":9}}}},"place":{{"x":0,"y":0,"z":0}},"fixtureId":"{fixture}"}}"#
                ),
                format!("Fixture {fixture} exists already"),
            ),
        ];
        for (op, body, reason) in taken {
            let reply = command(&mut session, op, &body);
            let Reply::Ack(Ack {
                ok: false,
                error: Some(error),
                ..
            }) = reply
            else {
                panic!("{op}: {reply:?}");
            };
            assert!(error.starts_with(&reason), "{op}: {error}");
        }
        assert_eq!(*session.history.present(), show_before);
    }

    #[test]
    fn a_new_fixture_gets_the_lowest_number_no_fixture_has() {
        let (_folder, library, mut session) = session_with_library();
        let type_id = type_in(&library, dimmer_type());
        let first = patched(&mut session, type_id, 1);
        let second = patched(&mut session, type_id, 2);
        patched(&mut session, type_id, 3);
        command(
            &mut session,
            "fixture.remove",
            &format!(r#"{{"ids":["{second}"]}}"#),
        );

        let refilled = patched(&mut session, type_id, 4);
        command(
            &mut session,
            "fixture.duplicate",
            &format!(
                r#"{{"copies":[{{"id":"{first}","copyId":"{}"}}]}}"#,
                Uuid::from_u128(40)
            ),
        );

        let numbers: Vec<(bool, u32, u16)> = fixtures(&session)
            .iter()
            .map(|f| {
                (
                    f.id == refilled,
                    f.number.value(),
                    f.start_address.address.value(),
                )
            })
            .collect();
        assert_eq!(
            numbers,
            [(false, 1, 1), (false, 3, 3), (true, 2, 4), (false, 4, 2)]
        );
    }

    #[test]
    fn a_new_fixture_hangs_where_the_client_puts_it() {
        let (_folder, library, mut session) = session_with_library();
        let type_id = type_in(&library, dimmer_type());
        patched(&mut session, type_id, 5);
        let fixture = &fixtures(&session)[0];
        assert_eq!((fixture.x, fixture.y, fixture.z), (1.25, 1.0, 4.0));
    }

    #[test]
    fn one_undo_takes_back_a_patched_fixture_with_the_type_it_brought() {
        let (_folder, library, mut session) = session_with_library();
        let type_id = type_in(&library, dimmer_type());
        patched(&mut session, type_id, 1);

        command(&mut session, "session.undo", "{}");

        assert!(fixtures(&session).is_empty());
        assert!(stage_types(&session).is_empty());
    }

    #[test]
    fn a_fixture_type_neither_in_the_show_nor_in_the_library_patches_nothing() {
        let (_folder, _library, mut session) = session_with_library();
        let type_id = Uuid::from_u128(30);
        assert_eq!(
            patch(&mut session, type_id, 1).1,
            Reply::Ack(Ack::rejected(
                "r".into(),
                format!("Fixture type {type_id} is not in the library.")
            ))
        );
    }

    #[test]
    fn a_library_fixture_type_comes_onto_a_stage_as_often_as_it_is_imported() {
        let (_folder, library, mut session) = session_with_library();
        let type_id = type_in(&library, dimmer_type());
        let first = import_type(&mut session, type_id);
        let second = import_type(&mut session, type_id);
        assert!(first != second && ![first, second].contains(&type_id));

        let types = stage_types(&session);
        assert_eq!(types.len(), 2);
        assert!(types[0].same_definition(&types[1]));
        assert_eq!(types[0].name, types[1].name);

        let mut changed = types[0].clone();
        changed.defaults[0] = 255;
        let stage_id = session.active_stage;
        let put = format!(
            r#"{{"stageId":"{stage_id}","fixtureType":{}}}"#,
            serde_json::to_string(&changed).expect("json")
        );
        command(&mut session, "fixtureType.put", &put);
        let types = stage_types(&session);
        assert_eq!(types[0], changed);
        assert!(types[1].same_definition(&dimmer_type()));
        let in_library = library.read::<FixtureTypeFile>(type_id);
        let in_library = in_library.expect("library type");
        assert_eq!(in_library.into_fixture_type(Uuid::nil()), dimmer_type());
    }

    fn rgb_type(id: Uuid, name: &str) -> FixtureType {
        test_types::rgb_type(id, name)
    }

    /// A "Dimmer" type, three fixtures and a group that holds all of them.
    fn session_with_rig() -> (TempDir, Library, Session) {
        let (folder, library, mut session) = session_with_library();
        let type_id = type_in(&library, dimmer_type());
        patched(&mut session, type_id, 1);
        let stage_type = stage_types(&session)[0].id;
        for address in 2..=3 {
            patched(&mut session, stage_type, address);
        }
        let group_id = Uuid::from_u128(50);
        command(
            &mut session,
            "group.put",
            &format!(r#"{{"id":"{group_id}","name":"All","type":"dim"}}"#),
        );
        let instance_id = fixtures(&session)[0].capability_instances[0].id;
        let stage_id = session.active_stage;
        command(
            &mut session,
            "group.place",
            &format!(
                r#"{{"stageId":"{stage_id}","groupId":"{group_id}","cell":0,"instanceIds":["{instance_id}"]}}"#
            ),
        );
        (folder, library, session)
    }

    /// Writes the stage into a `.lumstage` file and returns the body of `stage.importFile` for it.
    fn stage_file_body(folder: &TempDir, stage_file: &StageFile) -> String {
        let path = folder.path().join("venue.lumstage");
        let text = crate::persistence::write_document(stage_file).expect("stage file");
        std::fs::write(&path, text).expect("written");
        format!(r#"{{"path":{}}}"#, path_json(&path))
    }

    fn with_copy_id(body: &str) -> String {
        let mut body: serde_json::Value = serde_json::from_str(body).expect("body");
        body["copyId"] = serde_json::json!(Uuid::new_v4());
        body.to_string()
    }

    #[test]
    fn a_library_type_dropped_onto_the_stage_never_runs_past_the_end_of_its_universe() {
        let (_folder, library, mut session) = session_with_rig();
        let mut wide = dimmer_type();
        test_types::add_channel(&mut wide);
        let wide_type = type_in(&library, wide);
        let stage_type = stage_types(&session)[0].id;
        let mut address_of = |type_id: Uuid, start_address: serde_json::Value| {
            let (stage_id, fixture_id) = (session.active_stage, Uuid::new_v4());
            let body = serde_json::json!({
                "stageId": stage_id,
                "fixtureTypeId": type_id,
                "startAddress": start_address,
                "place": {"x": 0.0, "y": 0.0, "z": 0.0},
                "fixtureId": fixture_id,
            });
            command(&mut session, "fixture.patch", &body.to_string());
            let new = fixtures(&session).iter().find(|item| item.id == fixture_id);
            new.expect("fixture").start_address.address.value()
        };
        let last = serde_json::json!({"kind": "at", "address": {"universe": 1, "address": 511}});
        address_of(stage_type, last);

        let behind_the_last = serde_json::json!({"kind": "afterLast", "universe": 1});

        // Behind 511 a type of two channels has no room; the rig takes 1 to 3.
        assert_eq!(address_of(wide_type, behind_the_last), 4);
    }

    #[test]
    fn an_exported_stage_takes_its_fixtures_and_types_and_leaves_the_show_setup() {
        let (folder, _library, mut session) = session_with_rig();
        let stage_id = session.active_stage;
        let path = folder.path().join("exported.lumstage");
        let body = format!(r#"{{"id":"{stage_id}","path":{}}}"#, path_json(&path));
        assert!(matches!(
            command(&mut session, "stage.exportToFile", &body),
            Reply::Ack(Ack { ok: true, .. })
        ));
        let text = std::fs::read_to_string(&path).expect("file");
        let stage_file: StageFile = crate::persistence::read_document(&text).expect("stage");
        assert_eq!(stage_file.fixture_types.len(), 1);
        assert_eq!(
            stage_file.fixtures,
            session.history.present().stages()[0].fixtures
        );
        assert!(
            !text.contains("showSetup"),
            "the show setup stays in the show"
        );
    }

    #[test]
    fn reading_a_library_entry_hands_it_out_whole_to_the_sender_alone_and_changes_nothing() {
        let (_folder, library, mut session) = session_with_library();
        let effect = Effect::new(Uuid::nil(), "Wash".into(), EffectType::Dim);
        let effect_id = library.create("Wash", &EffectFile::of(effect.clone()));
        let effect_id = effect_id.expect("effect");
        let type_id = type_in(&library, dimmer_type());
        let show_before = session.history.present().clone();
        let stage_file = show_before.stage_file(session.active_stage).expect("stage");
        let stage_id = library.create("Hall", &stage_file).expect("stage");
        let effect = EffectFile::of(effect).into_effect(effect_id, "Wash".into());
        let fixture_type = FixtureType {
            id: type_id,
            ..dimmer_type()
        };
        let stage = stage_file.stage(stage_id, "Hall".into());
        for (kind, id, stored) in [
            ("effect", effect_id, serde_json::to_value(&effect)),
            ("fixtureType", type_id, serde_json::to_value(&fixture_type)),
            ("stage", stage_id, serde_json::to_value(&stage)),
        ] {
            let mut read = |id: Uuid| {
                let body = format!(r#"{{"kind":"{kind}","id":"{id}"}}"#);
                let text = super::super::tests::command("library.read", &body);
                let handled = session.handle(UI, &text, Instant::now());
                let [answer] = handled.messages.as_slice() else {
                    panic!("{kind}: one answer, not {}", handled.messages.len());
                };
                assert_eq!(answer.recipient, Recipient::Sender, "{kind}");
                serde_json::from_str::<serde_json::Value>(&answer.text).expect("JSON")
            };
            assert_eq!(read(id)[kind], stored.expect("JSON"), "{kind}");
            // An id of another kind counts as unknown.
            let other = if id == effect_id { type_id } else { effect_id };
            for unknown in [Uuid::from_u128(0x0bad), other] {
                assert_eq!(read(unknown)["ok"], false, "{kind}");
            }
        }
        assert_eq!(*session.history.present(), show_before);
        assert!(session.history.previous().is_none(), "nothing to undo");
    }

    #[test]
    fn a_stage_goes_into_the_library_and_from_there_into_the_show_and_into_a_file() {
        let (folder, library, mut session) = session_with_rig();
        let stage_id = session.active_stage;
        let entry_id = added(
            &mut session,
            "library.exportStage",
            &format!(r#"{{"id":"{stage_id}"}}"#),
        );
        let entries = user_entries(&library);
        let stage = entries.iter().find(|entry| entry.id == entry_id);
        assert_eq!(
            stage.map(|entry| (entry.name.as_str(), &entry.content)),
            Some((
                "Stage",
                &LibraryEntryContent::Stage {
                    fixture_count: 3,
                    universes: crate::dmx::StageUniverses::first_only(),
                }
            ))
        );
        let in_library = library.read::<StageFile>(entry_id).expect("stage");
        assert_eq!(in_library.content.fixtures.len(), 3);

        let imported = created(
            &mut session,
            "library.importStage",
            &format!(r#"{{"id":"{entry_id}"}}"#),
        );
        assert_eq!(session.active_stage, imported);
        let stage = session.history.present().stage(imported).expect("stage");
        assert_eq!(stage.name, "Stage");
        assert_eq!(stage.fixtures.len(), 3);

        // Out into a file and back into the library.
        let path = folder.path().join("library stage.lumstage");
        let body = format!(
            r#"{{"kind":"stage","id":"{entry_id}","path":{}}}"#,
            path_json(&path)
        );
        assert!(matches!(
            command(&mut session, "library.exportToFile", &body),
            Reply::Ack(Ack { ok: true, .. })
        ));
        let again = added(
            &mut session,
            "library.importFile",
            &format!(r#"{{"kind":"stage","path":{}}}"#, path_json(&path)),
        );
        assert_ne!(again, entry_id);
        assert_eq!(
            user_entries(&library).len(),
            3,
            "the type, the stage and its copy"
        );
    }

    #[test]
    fn an_imported_stage_brings_its_own_fixture_types_each_time_and_plays_at_once() {
        let (folder, _library, mut session) = session_with_rig();
        let first_stage = session.history.present().stages()[0].clone();
        let mut stage_file = session
            .history
            .present()
            .stage_file(session.active_stage)
            .expect("stage");
        // A type that no fixture uses comes along too.
        stage_file
            .fixture_types
            .push_back(rgb_type(Uuid::from_u128(70), "Wash"));
        let body = stage_file_body(&folder, &stage_file);

        let before = session.history.present().clone();
        let once = created(&mut session, "stage.importFile", &body);
        assert_eq!(session.active_stage, once);
        let twice = created(&mut session, "stage.importFile", &body);
        assert_eq!(session.active_stage, twice);

        let show = session.history.present();
        let stage_names: Vec<&str> = show.stages().iter().map(|s| s.name.as_str()).collect();
        assert_eq!(stage_names, ["Stage", "venue", "venue"]);
        assert_eq!(show.stages()[0], first_stage);
        let mut type_ids = std::collections::HashSet::new();
        for stage_id in [once, twice] {
            let stage = show.stage(stage_id).expect("imported stage");
            assert!(stage.show_setup.group_assignments.is_empty());
            let names: Vec<&str> = stage
                .fixture_types
                .iter()
                .map(|fixture_type| fixture_type.name.as_str())
                .collect();
            assert_eq!(names, ["Dimmer", "Wash"]);
            for (imported, original) in stage.fixture_types.iter().zip(&stage_file.fixture_types) {
                assert!(imported.same_definition(original));
            }
            let dimmer = &stage.fixture_types[0];
            assert_eq!(stage.fixtures.len(), 3);
            for (fixture, original) in stage.fixtures.iter().zip(&stage_file.fixtures) {
                assert_ne!(fixture.id, original.id);
                assert_eq!(fixture.fixture_type_id, Some(dimmer.id));
                assert_eq!(fixture.start_address, original.start_address);
                let capability_ids: Vec<Uuid> = fixture
                    .capability_instances
                    .iter()
                    .map(|instance| instance.capability_id)
                    .collect();
                assert_eq!(capability_ids, dimmer.capability_ids());
            }
            type_ids.extend(
                stage
                    .fixture_types
                    .iter()
                    .map(|fixture_type| fixture_type.id),
            );
        }
        type_ids.extend(first_stage.fixture_types.iter().map(|t| t.id));
        type_ids.extend(stage_file.fixture_types.iter().map(|t| t.id));
        assert_eq!(type_ids.len(), 6, "every import has ids of its own");
        // The stages must not share a single id.
        let mut ids = std::collections::HashSet::new();
        let mut count = 0;
        for stage in show.stages() {
            let of_types = stage
                .fixture_types
                .iter()
                .flat_map(FixtureType::capability_ids);
            let of_fixtures = stage.fixtures.iter().flat_map(|fixture| {
                let instances = fixture.capability_instances.iter().map(|i| i.id);
                instances.chain([fixture.id])
            });
            for id in of_types.chain(of_fixtures) {
                ids.insert(id);
                count += 1;
            }
        }
        assert_eq!(ids.len(), count);

        command(&mut session, "session.undo", "{}");
        assert_eq!(session.history.present().stages().len(), 2);
        command(&mut session, "session.undo", "{}");
        assert_eq!(*session.history.present(), before);

        // The file lacks the type of its fixtures.
        let type_id = stage_file.fixture_types[0].id;
        stage_file.fixture_types.clear();
        assert_eq!(
            stage_file.check(),
            Err(ShowError::FixtureTypeNotOnStage {
                stage_id: Uuid::nil(),
                type_id,
            })
        );
    }

    #[test]
    fn a_stage_is_imported_only_while_the_transport_stands() {
        let (folder, library, mut session) = session_with_rig();
        let stage_file = session
            .history
            .present()
            .stage_file(session.active_stage)
            .expect("stage");
        let body = stage_file_body(&folder, &stage_file);
        session.respond(
            UI,
            r#"{"formatVersion":1,"type":"console","body":{"kind":"play"}}"#,
        );

        let stop_first = Reply::Ack(Ack::rejected(
            "r".into(),
            "Stop playback first: this changes the stage the show plays on.",
        ));
        let import = with_copy_id(&body);
        assert_eq!(
            command(&mut session, "stage.importFile", &import),
            stop_first
        );
        let entry_id = library.create("Venue", &stage_file).expect("library stage");
        let from_library = with_copy_id(&format!(r#"{{"id":"{entry_id}"}}"#));
        assert_eq!(
            command(&mut session, "library.importStage", &from_library),
            stop_first
        );
    }

    #[test]
    fn the_folder_commands_change_the_user_library_and_publish_its_list_alone() {
        let (_folder, library, mut session) = session_with_library();
        let swell = effect_in(&library, "Intro Swell");
        let blink = effect_in(&library, "Outro Blink");
        let folder_body = r#"{"kind":"effect","name":"Folder"}"#;
        moved_to(&mut session, "library.createFolder", folder_body);
        assert_eq!(
            command(&mut session, "library.createFolder", folder_body),
            Reply::Ack(Ack::rejected(
                "r".into(),
                "The library has a folder \"Folder\" already."
            ))
        );
        let rename = r#"{"kind":"effect","folder":"Folder","name":"Band X"}"#;
        moved_to(&mut session, "library.renameFolder", rename);
        let both = format!(r#"{{"kind":"effect","ids":["{swell}","{blink}"],"folder":"Band X"}}"#);
        let in_folder = moved_to(&mut session, "library.moveEntries", &both);
        assert_ne!(in_folder, [swell, blink]);
        let band = r#"{"kind":"effect","folder":"Band X"}"#;
        let on_top = moved_to(&mut session, "library.unpackFolder", band);
        assert_eq!(on_top, [swell, blink]);
        moved_to(&mut session, "library.createFolder", folder_body);
        let into = format!(r#"{{"kind":"effect","ids":["{swell}"],"folder":"Folder"}}"#);
        moved_to(&mut session, "library.moveEntries", &into);
        let delete = r#"{"kind":"effect","folder":"Folder"}"#;
        moved_to(&mut session, "library.deleteFolder", delete);

        // Renamed, filled, unpacked and deleted with its content: one effect is left.
        let effects = library.list().user.effects;
        assert!(effects.folders.is_empty());
        let names: Vec<_> = effects.entries.into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["Outro Blink"]);
        assert!(!session.dirty());
    }

    #[test]
    fn a_fixture_type_goes_into_a_file_of_its_own_and_comes_back_onto_a_stage_and_into_the_library()
    {
        let (folder, library, mut session) = session_with_library();
        let type_id = type_in(&library, dimmer_type());
        let path = folder.path().join("from Tom.lumtype");
        let file = format!(
            r#"{{"kind":"fixtureType","id":"{type_id}","path":{}}}"#,
            path_json(&path)
        );
        assert_eq!(
            command(&mut session, "library.exportToFile", &file),
            applied(Vec::new())
        );
        let text = std::fs::read_to_string(&path).expect("file");
        assert!(text.starts_with("{\n  \"formatVersion\": 1,\n  \"manufacturer\": "));

        let read = format!(r#"{{"kind":"fixtureType","path":{}}}"#, path_json(&path));
        let in_library = added(&mut session, "library.importFile", &read);
        assert_ne!(in_library, type_id);
        assert_eq!(user_entries(&library).len(), 2);

        let stage_id = session.active_stage;
        let onto_stage = format!(r#"{{"stageId":"{stage_id}","path":{}}}"#, path_json(&path));
        let on_stage = created(&mut session, "fixtureType.importFile", &onto_stage);
        assert_ne!(on_stage, type_id);
        assert_eq!(stage_types(&session).len(), 1);
        assert_eq!(stage_types(&session)[0].name, "from Tom");

        let own = folder.path().join("own.lumtype");
        let file = format!(r#"{{"id":"{on_stage}","path":{}}}"#, path_json(&own));
        assert_eq!(
            command(&mut session, "fixtureType.exportToFile", &file),
            applied(Vec::new())
        );
        assert!(own.is_file());
    }

    #[test]
    fn what_ships_with_lumeton_is_imported_but_never_renamed_deleted_or_moved() {
        let folder = tempfile::tempdir().expect("folder");
        let mut env = test_start(folder.path());
        let factory = crate::library::FactoryLibrary::shipped();
        env.library = env.library.with_factory(factory);
        let listing = env.library.list();
        let shipped = listing.factory.effects.all_entries().next();
        let shipped = shipped.expect("an effect").clone();
        let mut session = Session::new(env).expect("session").0;

        let id = shipped.id;
        let copy = created(
            &mut session,
            "library.importEffect",
            &format!(r#"{{"id":"{id}"}}"#),
        );
        assert_ne!(copy, id);
        let stays = Reply::Ack(Ack::rejected(
            "r".into(),
            format!("Effect {id} ships with Lumeton and stays as it is."),
        ));
        let rename = format!(r#"{{"kind":"effect","id":"{id}","name":"Mine"}}"#);
        assert_eq!(command(&mut session, "library.rename", &rename), stays);
        let delete = format!(r#"{{"kind":"effect","id":"{id}"}}"#);
        assert_eq!(command(&mut session, "library.delete", &delete), stays);
        let moved = format!(r#"{{"kind":"effect","ids":["{id}"],"folder":null}}"#);
        assert_eq!(command(&mut session, "library.moveEntries", &moved), stays);

        let exported = added(
            &mut session,
            "library.exportEffect",
            &format!(r#"{{"id":"{copy}"}}"#),
        );
        let listing = session.library_listing();
        assert_eq!(listing.file_errors, Vec::<String>::new());
        assert_eq!(listing.user.effects.entries.len(), 1);
        assert_eq!(listing.user.effects.entries[0].id, exported);
        assert_eq!(listing.user.effects.entries[0].name, shipped.name);
        assert!(listing.user.effects.folders.is_empty());
    }

    #[test]
    fn an_effect_exported_to_a_file_comes_back_as_a_new_effect_of_the_show() {
        let folder = tempfile::tempdir().expect("folder");
        let path = folder.path().join("effect.lumfx");
        let mut session = session_with_percent_control();
        let export = format!(r#"{{"id":"{EFFECT}","path":{}}}"#, path_json(&path));
        assert_eq!(
            command(&mut session, "effect.exportToFile", &export),
            applied(Vec::new())
        );
        assert!(
            !session.dirty(),
            "exporting a copy leaves the show as it is"
        );
        let text = std::fs::read_to_string(&path).expect("file");
        assert!(text.starts_with("{\n  \"formatVersion\": 1,\n  \"type\": "));

        let copy_id = Uuid::new_v4();
        let import = format!(r#"{{"path":{},"copyId":"{copy_id}"}}"#, path_json(&path));
        assert_eq!(
            command(&mut session, "effect.importFile", &import),
            applied(Vec::new())
        );
        let effects = session.history.present().effects();
        assert_eq!(effects.len(), 2);
        let (original, copy) = (&effects[0], &effects[1]);
        assert_eq!(copy.id, copy_id);
        assert_ne!(copy.id, original.id);
        // The copy has the name of the file and the parameter, but its own ids.
        assert_eq!(copy.name, "effect");
        let level = |effect: &Effect| effect.parameters().next().unwrap().clone();
        assert_eq!(level(copy).name, "Level");
        assert_ne!(level(copy).id, level(original).id);

        command(&mut session, "session.undo", "{}");
        assert_eq!(session.history.present().effects().len(), 1);
    }

    #[test]
    fn a_file_that_is_no_effect_is_rejected_with_its_path_and_the_place_in_it() {
        let folder = tempfile::tempdir().expect("folder");
        let mut session = session_with_percent_control();
        let rejection = |session: &mut Session, name: &str, text: Option<String>| {
            let path = folder.path().join(name);
            if let Some(text) = text {
                std::fs::write(&path, text).expect("file");
            }
            let import = format!(
                r#"{{"path":{},"copyId":"{}"}}"#,
                path_json(&path),
                Uuid::new_v4()
            );
            match command(session, "effect.importFile", &import) {
                Reply::Ack(Ack {
                    ok: false,
                    error: Some(message),
                    ..
                }) => message.replace(&path.display().to_string(), "<path>"),
                other => panic!("{other:?}"),
            }
        };
        let stage = session.active_stage;
        let export = format!(
            r#"{{"id":"{stage}","path":{}}}"#,
            path_json(&folder.path().join("stage.lumstage"))
        );
        assert_eq!(
            command(&mut session, "stage.exportToFile", &export),
            applied(Vec::new())
        );
        assert_eq!(
            rejection(&mut session, "stage.lumstage", None),
            "Effect file <path> is not valid: depth: unknown field `depth`, expected one of `description`, `type`, `nodes`, `output`"
        );
        let effect = EffectFile::of(session.history.present().effects()[0].clone());
        let effect = serde_json::to_string(&effect).expect("json");
        let versioned =
            |version: u32| effect.replacen('{', &format!("{{\"formatVersion\":{version},"), 1);
        assert_eq!(
            rejection(&mut session, "newer.lumfx", Some(versioned(2))),
            "Effect file <path> was made with a newer Lumeton. Update Lumeton to open it."
        );
        let wrong_type = versioned(1).replace("\"type\":\"dim\"", "\"type\":\"laser\"");
        assert!(
            rejection(&mut session, "laser.lumfx", Some(wrong_type))
                .starts_with("Effect file <path> is not valid: type: unknown variant `laser`")
        );
        std::fs::write(folder.path().join("archive.gdtf"), [0x50, 0x4b, 0xff, 0xfe]).expect("file");
        assert_eq!(
            rejection(&mut session, "archive.gdtf", None),
            "Effect file <path> is not valid: not text in UTF-8"
        );
        // Each system has its own words for a missing file.
        let not_there = std::io::Error::from_raw_os_error(2);
        assert_eq!(
            rejection(&mut session, "missing.lumfx", None),
            format!("Effect file <path> could not be read: {not_there}")
        );
        assert_eq!(session.history.present().effects().len(), 1);
    }
}
