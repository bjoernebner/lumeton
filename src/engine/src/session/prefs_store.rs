use crate::prefs::{self, ConsoleState, Prefs, PrefsError, PrefsFile};
use crate::remote_key::RemoteKey;
use std::path::PathBuf;

/// The prefs, the console and the remote key of this computer. Only this type writes them, so memory
/// and file stay in step.
pub(super) struct PrefsStore {
    prefs: Prefs,
    console: ConsoleState,
    /// `Some` exactly while the prefs allow remote access.
    remote_key: Option<RemoteKey>,
    path: PathBuf,
    /// True while the file is behind the console.
    console_unsaved: bool,
}

impl PrefsStore {
    /// `complete_remote_key` must follow, because the file may lack the key.
    pub(super) fn new(file: PrefsFile, path: PathBuf) -> Self {
        Self {
            prefs: file.prefs,
            console: file.console,
            remote_key: file.remote_key,
            path,
            console_unsaved: false,
        }
    }

    pub(super) fn current(&self) -> &Prefs {
        &self.prefs
    }

    pub(super) fn console(&self) -> ConsoleState {
        self.console
    }

    pub(super) fn remote_key(&self) -> Option<&RemoteKey> {
        self.remote_key.as_ref()
    }

    /// Makes the key if the file allows remote access without one. If that fails, remote access is
    /// off, so nobody gets in without a code.
    pub(super) fn complete_remote_key(&mut self) -> Result<(), PrefsError> {
        if self.remote_key.is_some() == self.prefs.remote_access() {
            return Ok(());
        }
        let completed = self.put(self.prefs.clone()).map(drop);
        if completed.is_err() {
            self.prefs = self.prefs.clone().with_remote_access(false);
            self.remote_key = None;
        }
        completed
    }

    /// Writes the file first and returns the prefs before. If that fails, nothing changes. Remote
    /// access gets a new key when it is switched on.
    pub(super) fn put(&mut self, prefs: Prefs) -> Result<Prefs, PrefsError> {
        let remote_key = match (prefs.remote_access(), &self.remote_key) {
            (false, _) => None,
            (true, Some(key)) => Some(key.clone()),
            (true, None) => Some(RemoteKey::random()?),
        };
        let before = std::mem::replace(&mut self.prefs, prefs);
        let key_before = std::mem::replace(&mut self.remote_key, remote_key);
        match self.write() {
            Ok(()) => Ok(before),
            Err(error) => {
                self.prefs = before;
                self.remote_key = key_before;
                Err(error)
            }
        }
    }

    /// Takes the prefs even if the file cannot be written, because what they dropped is already
    /// gone. They must not switch remote access.
    pub(super) fn put_in_any_case(&mut self, prefs: Prefs) -> Result<(), PrefsError> {
        self.prefs = prefs;
        self.write()
    }

    /// The file follows with `save_moved_console`: for a switch at once, for a fader when its
    /// source lets go.
    pub(super) fn set_console(&mut self, change: impl FnOnce(&mut ConsoleState)) {
        change(&mut self.console);
        self.console_unsaved = true;
    }

    /// Writes the file if the console has changed.
    pub(super) fn save_moved_console(&mut self) -> Result<(), PrefsError> {
        if self.console_unsaved {
            self.write()
        } else {
            Ok(())
        }
    }

    fn write(&mut self) -> Result<(), PrefsError> {
        let file = PrefsFile {
            prefs: self.prefs.clone(),
            console: self.console,
            remote_key: self.remote_key.clone(),
        };
        prefs::write_file(&self.path, &file)?;
        self.console_unsaved = false;
        Ok(())
    }
}
