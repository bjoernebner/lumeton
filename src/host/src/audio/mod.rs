//! Plays the active program's audio in step with the transport.
//!
//! The engine thread steers a [`Player`], a short-lived thread decodes the file, and the output
//! thread of cpal reads the shared [`Playback`].
//!
//! The system clock leads: the transport says which second of the file is due when, and the output
//! thread writes each block so that the device plays it at that instant, whatever delay the device
//! and the sound server add.

mod decode;
mod output;
mod playback;

use crate::engine_thread::EngineEvent;
use crate::host_log::{Area, host_log};
use decode::{DecodedAudio, decode};
use lumeton_engine::protocol::{ServerMessage, encode};
use lumeton_engine::session::ProgramAudio;
use output::Output;
use playback::Playback;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::thread;
use std::time::{Duration, Instant};
use thiserror::Error;

/// Everything is decoded to this rate and the device is opened with it, so nothing resamples during
/// playback.
const OUTPUT_RATE: u32 = 48_000;

/// The first wait before the output is opened again.
const REOPEN_AFTER: Duration = Duration::from_secs(1);

/// The longest wait on a computer without an output.
const LONGEST_REOPEN_WAIT: Duration = Duration::from_secs(30);

#[derive(Debug, Error)]
pub(crate) enum AudioError {
    #[error("Audio output is unavailable: {0}")]
    OutputUnavailable(String),
    #[error("Audio output stopped working.")]
    OutputStopped,
    #[error("Audio file {path} could not be read: {reason}")]
    Unreadable { path: String, reason: String },
    #[error("Audio file {path} is damaged: only {plays:.1} of its {whole:.1} seconds play.")]
    Damaged {
        path: String,
        plays: f64,
        whole: f64,
    },
}

/// The result of decoding one file, for the engine thread.
pub(crate) struct Decoded {
    path: String,
    result: Result<DecodedAudio, AudioError>,
}

pub(crate) struct Player {
    /// The base of relative audio paths in a show.
    assets: PathBuf,
    playback: Arc<Playback>,
    output: Result<Output, AudioError>,
    /// No attempt to open the output before this instant.
    reopen_from: Instant,
    /// Failures in a row.
    failed_opens: u32,
    file: Option<AudioFile>,
    events: Sender<EngineEvent>,
}

struct AudioFile {
    path: String,
    state: FileState,
}

enum FileState {
    Decoding,
    Ready(Arc<DecodedAudio>),
    Failed(AudioError),
}

impl Player {
    /// Decoded files come back as [`EngineEvent::AudioDecoded`] on `events`.
    pub(crate) fn new(assets: PathBuf, events: Sender<EngineEvent>) -> Self {
        let playback = Arc::new(Playback::new());
        let output = Output::open(Arc::clone(&playback));
        let failed_opens = u32::from(output.is_err());
        Self {
            assets,
            output,
            reopen_from: Instant::now() + reopen_wait(failed_opens),
            failed_opens,
            playback,
            file: None,
            events,
        }
    }

    /// Called once per frame and after every client message. Returns whether the audio message for
    /// clients changed.
    pub(crate) fn follow(&mut self, wanted: &ProgramAudio, now: Instant) -> bool {
        self.keep_output(now);
        let path = self.file.as_ref().map(|file| file.path.as_str());
        if path != wanted.path.as_deref() {
            let had_audio = self.ready().is_some();
            self.playback.load(None);
            self.file = wanted.path.clone().map(|path| self.start_decoding(path));
            return had_audio;
        }
        let Some(audio) = self.ready() else {
            return false;
        };
        // The output runs before the file begins, so its first frame comes on time.
        let audible =
            wanted.playing && !wanted.muted && wanted.file_seconds < audio.duration_seconds();
        if audible {
            if self.playback.is_paused() && self.output.is_ok() {
                // What the device holds back right now, for comparing sound and light.
                let delay = self.playback.output_delay();
                host_log(
                    Area::Audio,
                    format_args!("Audio starts; the output delays it by {delay:.1?}."),
                );
            }
            self.playback.set_volume(wanted.volume);
            self.playback.play(wanted.file_seconds, now);
        } else {
            self.playback.pause();
        }
        false
    }

    /// Ignores a file the program does not use any longer. Returns whether the audio message for
    /// clients changed.
    pub(crate) fn finish_decoding(&mut self, decoded: Decoded) -> bool {
        let Some(file) = self
            .file
            .as_mut()
            .filter(|file| file.path == decoded.path && matches!(file.state, FileState::Decoding))
        else {
            return false;
        };
        match decoded.result {
            Ok(audio) => {
                if let Some(damage) = &audio.damage {
                    host_log(Area::Audio, damage);
                }
                let audio = Arc::new(audio);
                self.playback.load(Some(Arc::clone(&audio)));
                file.state = FileState::Ready(audio);
                true
            }
            Err(error) => {
                host_log(Area::Audio, &error);
                file.state = FileState::Failed(error);
                false
            }
        }
    }

    pub(crate) fn error(&self) -> Option<String> {
        if let Err(error) = &self.output {
            return Some(error.to_string());
        }
        match self.file.as_ref().map(|file| &file.state) {
            Some(FileState::Failed(error)) => Some(error.to_string()),
            Some(FileState::Ready(audio)) => audio.damage.as_ref().map(ToString::to_string),
            _ => None,
        }
    }

    pub(crate) fn message(&self) -> String {
        let message = match (&self.file, self.ready()) {
            (Some(file), Some(audio)) => ServerMessage::Audio {
                path: Some(file.path.as_str()),
                duration_seconds: Some(audio.duration_seconds()),
                peaks: &audio.peaks,
            },
            _ => ServerMessage::Audio {
                path: None,
                duration_seconds: None,
                peaks: &[],
            },
        };
        encode(&message)
    }

    /// Opens the output again when its stream has ended, because the device was unplugged or the
    /// default changed. The first attempt comes at once, then the wait doubles with every failure
    /// ([`reopen_wait`]): each attempt runs on the engine thread and makes the sound library write
    /// to `host.log`.
    fn keep_output(&mut self, now: Instant) {
        if self.output.is_ok() && self.playback.output_lost() {
            host_log(Area::Audio, "Audio output was lost.");
            // Drops the stream and with it the thread that could still report.
            self.output = Err(AudioError::OutputStopped);
        }
        if self.output.is_ok() || now < self.reopen_from {
            return;
        }
        self.playback.expect_new_output();
        let opened = Output::open(Arc::clone(&self.playback));
        match (&opened, &self.output) {
            (Ok(_), _) => host_log(Area::Audio, "Audio output is open again."),
            // The same reason is written once.
            (Err(error), Err(before)) if error.to_string() != before.to_string() => {
                host_log(Area::Audio, error);
            }
            _ => {}
        }
        self.failed_opens = match opened {
            Ok(_) => 0,
            Err(_) => self.failed_opens.saturating_add(1),
        };
        self.output = opened;
        self.reopen_from = now + reopen_wait(self.failed_opens);
    }

    fn ready(&self) -> Option<&DecodedAudio> {
        match self.file.as_ref().map(|file| &file.state) {
            Some(FileState::Ready(audio)) => Some(audio),
            _ => None,
        }
    }

    fn start_decoding(&self, path: String) -> AudioFile {
        let events = self.events.clone();
        let decoding = path.clone();
        // Joining an absolute path replaces the folder, so absolute paths stay as they are.
        let location = self.assets.join(&path);
        let started = thread::Builder::new()
            .name("audio decode".into())
            .spawn(move || {
                let result = decode(&decoding, &location);
                let _ = events.send(EngineEvent::AudioDecoded(Decoded {
                    path: decoding,
                    result,
                }));
            });
        let state = match started {
            Ok(_) => FileState::Decoding,
            Err(error) => FileState::Failed(AudioError::Unreadable {
                path: path.clone(),
                reason: format!("decoding could not start: {error}"),
            }),
        };
        AudioFile { path, state }
    }
}

/// 1 s, 2 s, 4 s and so on up to [`LONGEST_REOPEN_WAIT`]. Without failures also 1 s, so an output
/// that is lost at once is not opened in a loop.
fn reopen_wait(failed_opens: u32) -> Duration {
    let doublings = failed_opens.saturating_sub(1);
    2_u32
        .checked_pow(doublings)
        .and_then(|factor| REOPEN_AFTER.checked_mul(factor))
        .map_or(LONGEST_REOPEN_WAIT, |wait| wait.min(LONGEST_REOPEN_WAIT))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wait_before_the_output_is_opened_again_doubles_up_to_half_a_minute() {
        let seconds = |failed_opens| reopen_wait(failed_opens).as_secs();
        // Without a failure.
        assert_eq!(seconds(0), 1);
        let waits: Vec<u64> = (1..=7).map(seconds).collect();
        assert_eq!(waits, [1, 2, 4, 8, 16, 30, 30]);
        // A computer without sound that runs for days.
        assert_eq!(seconds(u32::MAX), 30);
    }
}
