//! Finds the audio files of the show. All are looked for when a show opens, missing ones again
//! whenever the show is sent, because the user may have plugged in a drive. A found file is not
//! checked again, so a complete show needs no disk access while it plays. Never on the frame
//! thread.
//!
//! A program holds one full path. Only the show file also has the way from its folder to the audio
//! file, so the music is found after the folder of both has moved.

use crate::model::{Program, Show, ShowEdit, ShowFile};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::iter;
use std::path::{self, Path, PathBuf};
use uuid::Uuid;

/// By the path in the program.
#[derive(Debug)]
pub(super) struct ProgramAudioFiles {
    /// The base of relative audio paths.
    assets: PathBuf,
    missing: RefCell<HashSet<String>>,
    found: RefCell<HashSet<String>>,
}

impl ProgramAudioFiles {
    pub(super) fn new(assets: PathBuf) -> Self {
        Self {
            assets,
            missing: RefCell::default(),
            found: RefCell::default(),
        }
    }

    /// Looks for every file anew.
    pub(super) fn look_again_in(&self, show: &Show) {
        self.found.borrow_mut().clear();
        self.programs_without_file(show);
    }

    /// In the order of the show. Looks again for each missing file.
    pub(super) fn programs_without_file(&self, show: &Show) -> Vec<Uuid> {
        let mut found = self.found.borrow_mut();
        let mut missing = self.missing.borrow_mut();
        missing.clear();
        let mut programs = Vec::new();
        for program in show.programs() {
            let Some(path) = &program.audio_path else {
                continue;
            };
            // Joining an absolute path replaces the folder, so absolute paths stay as they are.
            if found.contains(path) || self.assets.join(path).is_file() {
                found.insert(path.clone());
            } else {
                missing.insert(path.clone());
                programs.push(program.id);
            }
        }
        programs
    }

    /// As of the last look.
    pub(super) fn is_missing(&self, path: &str) -> bool {
        self.missing.borrow().contains(path)
    }

    /// When `edit` links another file to a program whose own is missing: the files of the other
    /// missing programs that lie in the same folder under their old name.
    pub(super) fn missing_beside(&self, show: &Show, edit: &ShowEdit) -> Vec<(Uuid, String)> {
        let ShowEdit::PutProgram(Program {
            id,
            audio_path: Some(audio),
            ..
        }) = edit
        else {
            return Vec::new();
        };
        let before = show
            .program(*id)
            .ok()
            .and_then(|program| program.audio_path.as_ref());
        if before.is_none_or(|before| before == audio) {
            return Vec::new();
        }
        let missing = self.programs_without_file(show);
        if !missing.contains(id) {
            return Vec::new();
        }
        let audio = self.assets.join(audio);
        show.programs()
            .iter()
            .filter(|program| program.id != *id && missing.contains(&program.id))
            .filter_map(|program| {
                let beside = audio.with_file_name(file_name(program.audio_path.as_deref()?)?);
                let found = beside.is_file().then_some(beside)?;
                Some((program.id, found.to_str()?.to_owned()))
            })
            .collect()
    }
}

/// The path may come from another system, so both separators count.
fn file_name(path: &str) -> Option<&str> {
    path.rsplit(['/', '\\']).next()
}

/// For the Log, `None` if no other program was found.
pub(super) fn found_beside_line(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("Found the audio file of 1 more program in the same folder.".to_string()),
        _ => Some(format!(
            "Found the audio files of {count} more programs in the same folder."
        )),
    }
}

/// What a show file at `show_file` says about where its audio lies. Audio from the assets is left
/// out, because it moves with the app and not with the show.
pub(super) fn relative_audio_paths(show: &Show, show_file: &Path) -> BTreeMap<Uuid, String> {
    show.programs()
        .iter()
        .filter_map(|program| {
            let audio = program.audio_path.as_deref()?;
            if !Path::new(audio).is_absolute() {
                return None;
            }
            let relative = relative_path(show_file.to_str()?, audio, path::is_separator)?;
            Some((program.id, relative))
        })
        .collect()
}

/// The programs whose audio lies where the relative path leads from `show_file`, and not where the
/// program says.
pub(super) fn moved_with_show(file: &ShowFile, show_file: &Path) -> Vec<(Uuid, String)> {
    file.show
        .programs()
        .iter()
        .filter_map(|program| {
            let full = program.audio_path.as_deref()?;
            let relative = file.relative_audio_paths.get(&program.id)?;
            let audio = follow(show_file, relative)?;
            // Looking for an unmoved file here too would double the wait for a network drive that
            // is gone.
            let moved = audio != Path::new(full) && audio.is_file();
            moved.then_some((program.id, audio.to_str()?.to_owned()))
        })
        .collect()
}

/// The way from the folder of `from_file` to `to_file`, written with `/` so that every system
/// reads it. `None` if there is none, as between two drives of Windows.
fn relative_path(
    from_file: &str,
    to_file: &str,
    is_separator: impl Fn(char) -> bool + Copy,
) -> Option<String> {
    let mut folder: Vec<&str> = from_file.split(is_separator).collect();
    folder.pop();
    let target: Vec<&str> = to_file.split(is_separator).collect();
    // `C:` or the empty text before the first `/`; `\\server\share` splits into four.
    let root = if folder.starts_with(&["", ""]) { 4 } else { 1 };
    let shared = iter::zip(&folder, &target)
        .take_while(|(from, to)| from == to)
        .count();
    if shared < root {
        return None;
    }
    let up = iter::repeat_n("..", folder.len() - shared);
    let steps: Vec<&str> = up.chain(target.into_iter().skip(shared)).collect();
    Some(steps.join("/"))
}

/// The other way round, without `..` in the result, because the program keeps it as its full path.
fn follow(from_file: &Path, relative: &str) -> Option<PathBuf> {
    let mut path = from_file.parent()?.to_path_buf();
    for step in relative.split('/') {
        if step != ".." {
            path.push(step);
        } else if !path.pop() {
            return None;
        }
    }
    Some(path)
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::relative_path;
    use crate::session::{Reply, Session};
    use crate::tests::common::path_json;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::time::Instant;
    use uuid::Uuid;

    fn programs_without_audio_file(session: &Session) -> serde_json::Value {
        let show: serde_json::Value = serde_json::from_str(&session.show_message()).unwrap();
        show["programsWithoutAudioFile"].clone()
    }

    fn audio_to_play(session: &Session) -> Option<String> {
        session.program_audio(Instant::now()).path
    }

    fn with_path(op: &str, path: &Path) -> String {
        command(op, &format!(r#"{{"path":{}}}"#, path_json(path)))
    }

    fn link_audio(session: &Session, program: Uuid, file: &Path) -> String {
        put_program(session, program, |program| {
            program.audio_path = Some(file.to_string_lossy().into_owned());
        })
    }

    #[test]
    fn a_show_that_opens_names_its_missing_audio_and_plays_it_once_it_is_back() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("song.wav");
        let audio = file.to_string_lossy().into_owned();
        let show = path_json(&folder.path().join("show.lum"));
        let none = serde_json::json!([]);
        fs::write(&file, "audio").unwrap();

        let mut session = session();
        let link = put_program(&session, PROGRAM, |program| {
            program.audio_path = Some(audio.clone());
            program.audio_offset_ms = 40;
        });
        assert!(is_applied(&session.respond(UI, &link)));
        assert_eq!(programs_without_audio_file(&session), none);
        let path = format!(r#"{{"path":{show}}}"#);
        session.respond(UI, &command("show.saveAs", &path));

        fs::remove_file(&file).unwrap();
        assert!(is_applied(
            &session.respond(UI, &command("show.open", &path))
        ));
        assert_eq!(
            programs_without_audio_file(&session),
            serde_json::json!([PROGRAM])
        );
        assert_eq!(audio_to_play(&session), None);

        // The file is back, and picking it again leaves the show as it is.
        fs::write(&file, "audio").unwrap();
        session.respond(UI, &link);
        assert_eq!(programs_without_audio_file(&session), none);
        assert_eq!(audio_to_play(&session), Some(audio));
    }

    #[test]
    fn a_show_plays_the_music_that_moved_with_it_and_otherwise_the_one_it_was_linked_to() {
        let disk = tempfile::tempdir().unwrap();
        let at = |path: &str| disk.path().join(path);
        for folder in ["tour/music", "tour/2027", "copy/music", "copy/2027"] {
            fs::create_dir_all(at(folder)).unwrap();
        }
        fs::write(at("tour/music/song.wav"), "audio").unwrap();
        let mut session = session();
        let link = link_audio(&session, PROGRAM, &at("tour/music/song.wav"));
        assert!(is_applied(&session.respond(UI, &link)));
        for show in ["tour/show.lum", "tour/2027/show.lum"] {
            let save_as = with_path("show.saveAs", &at(show));
            assert!(is_applied(&session.respond(UI, &save_as)));
        }

        // The music of the tour is still there, but a copied folder has its own.
        for file in ["music/song.wav", "show.lum", "2027/show.lum"] {
            fs::copy(at("tour").join(file), at("copy").join(file)).unwrap();
        }
        fs::copy(at("tour/show.lum"), at("show.lum")).unwrap();
        for (show, audio) in [
            ("copy/show.lum", "copy/music/song.wav"),
            ("copy/2027/show.lum", "copy/music/song.wav"),
            ("show.lum", "tour/music/song.wav"),
        ] {
            let open = with_path("show.open", &at(show));
            assert!(is_applied(&session.respond(UI, &open)), "{show}");
            let plays = audio_to_play(&session).map(PathBuf::from);
            assert_eq!(plays, Some(at(audio)), "{show}");
            assert!(!session.dirty(), "{show}");
        }
    }

    #[test]
    fn locating_a_missing_file_brings_the_other_missing_ones_of_its_folder_in_one_undo_step() {
        let disk = tempfile::tempdir().unwrap();
        let at = |path: &str| disk.path().join(path);
        let [beside, elsewhere, present] = [0x51, 0x52, 0x53].map(Uuid::from_u128);
        fs::create_dir(at("old")).unwrap();
        fs::create_dir(at("new")).unwrap();
        for file in [
            "old/present.wav",
            "new/present.wav",
            "new/renamed.wav",
            "new/beside.wav",
        ] {
            fs::write(at(file), "audio").unwrap();
        }
        let mut session = session();
        for (program, file) in [
            (PROGRAM, "old/located.wav"),
            (beside, "old/beside.wav"),
            (elsewhere, "old/elsewhere.wav"),
            (present, "old/present.wav"),
        ] {
            let link = link_audio(&session, program, &at(file));
            assert!(is_applied(&session.respond(UI, &link)));
        }
        let linked = |session: &Session| -> Vec<PathBuf> {
            let programs = session.history.present().programs().iter();
            programs
                .filter_map(|program| program.audio_path.as_ref().map(PathBuf::from))
                .collect()
        };
        let before = linked(&session);

        // Another file for a program that has its own is no search.
        let change = link_audio(&session, present, &at("new/present.wav"));
        assert!(is_applied(&session.respond(UI, &change)));
        assert_eq!(linked(&session)[..3], before[..3]);
        session.respond(UI, &command("session.undo", "{}"));

        let locate = link_audio(&session, PROGRAM, &at("new/renamed.wav"));
        let Reply::Ack(ack) = session.respond(UI, &locate).reply else {
            panic!("no ack");
        };
        assert_eq!(
            linked(&session),
            [
                "new/renamed.wav",
                "new/beside.wav",
                "old/elsewhere.wav",
                "old/present.wav",
            ]
            .map(at)
        );
        assert_eq!(ack.log.len(), 1);
        session.respond(UI, &command("session.undo", "{}"));
        assert_eq!(linked(&session), before);
    }

    #[test]
    fn a_relative_path_reads_the_same_on_every_system() {
        let windows = |c: char| c == '/' || c == '\\';
        for (show, audio, relative) in [
            (
                r"C:\Tour\show.lum",
                r"C:\Tour\Music\a.wav",
                Some("Music/a.wav"),
            ),
            (
                r"C:\Tour\2027\show.lum",
                r"C:\Music\a.wav",
                Some("../../Music/a.wav"),
            ),
            (r"C:\show.lum", r"C:\a.wav", Some("a.wav")),
            (r"C:\Tour\show.lum", r"D:\Music\a.wav", None),
            (
                r"\\nas\band\Tour\show.lum",
                r"\\nas\band\Music\a.wav",
                Some("../Music/a.wav"),
            ),
            (r"\\nas\band\show.lum", r"\\nas\music\a.wav", None),
        ] {
            assert_eq!(
                relative_path(show, audio, windows).as_deref(),
                relative,
                "{audio} from {show}"
            );
        }
        // On Linux a backslash belongs to the name.
        assert_eq!(
            relative_path("/show.lum", r"/home/AC\DC.wav", |c| c == '/').as_deref(),
            Some(r"home/AC\DC.wav")
        );
    }
}
