//! The notes of a DAW hold pads: a flash that lasts as long as the note sounds. The channel is the
//! track and the note is the row, counted from the first of the active program, wherever the bank
//! of the controllers stands.

use super::{InputSource, Session};
use crate::midi::{MidiChannel, MidiInput, MidiMessage, MidiNumber};
use crate::model::Track;
use crate::protocol::ConsoleMessage;
use std::time::Instant;

/// The note of row 1, called C1 where C3 is note 60.
const FIRST_ROW_NOTE: u8 = 36;

/// All Sound Off and All Notes Off: a DAW ends its notes with them when it stops or loses track.
const ENDS_ALL_NOTES: [u8; 2] = [120, 123];

/// Plays the whole row.
const CUE_CHANNEL: MidiChannel = MidiChannel::LAST;

impl Session {
    pub(super) fn play_daw_note(&mut self, input: &MidiInput, message: MidiMessage, now: Instant) {
        if self.daw_input() != Some(input) {
            return;
        }
        match message {
            MidiMessage::NoteOn { channel, number } => {
                if let Some(launch) = self.launch_of_note(channel, number) {
                    let source = InputSource::DawNote { channel, number };
                    self.ended_daw_notes.retain(|ended| *ended != source);
                    self.play_console_message(source, &launch, now);
                }
            }
            MidiMessage::NoteOff { channel, number } => {
                self.ended_daw_notes
                    .push(InputSource::DawNote { channel, number });
            }
            MidiMessage::ControlChange {
                channel, number, ..
            } if ENDS_ALL_NOTES.contains(&number.number()) => {
                let on_channel = |source: &InputSource| matches!(source, InputSource::DawNote { channel: held, .. } if *held == channel);
                self.ended_daw_notes
                    .extend(self.perform.flash_sources().filter(on_channel));
            }
            MidiMessage::ProgramChange { .. }
            | MidiMessage::ControlChange { .. }
            | MidiMessage::Start
            | MidiMessage::Continue
            | MidiMessage::Stop
            | MidiMessage::SongPosition(_)
            | MidiMessage::Clock => {}
        }
    }

    /// `None` where there is no clip to play.
    fn launch_of_note(&self, channel: MidiChannel, number: MidiNumber) -> Option<ConsoleMessage> {
        let row = usize::from(number.number().checked_sub(FIRST_ROW_NOTE)?);
        let has_clip = |track: &Track| matches!(track.perform_clips.get(row), Some(Some(_)));
        let tracks = &self.active_program()?.tracks;
        if channel == CUE_CHANNEL {
            return tracks
                .iter()
                .any(has_clip)
                .then_some(ConsoleMessage::PerformCueLaunch { row, flash: true });
        }
        let track = tracks.get(usize::from(channel.number()) - 1)?;
        has_clip(track).then_some(ConsoleMessage::PerformLaunch {
            track_id: track.id,
            row,
            flash: true,
        })
    }

    /// Called after every frame. A looped clip ends its note and starts it again at once; a frame in
    /// between would be dark if the pad ended with the note and not with the frame.
    pub(super) fn end_daw_notes(&mut self) {
        if !self.ended_daw_notes.is_empty() {
            let ended = std::mem::take(&mut self.ended_daw_notes);
            self.let_go_of_flashes(|source| ended.contains(&source));
        }
    }

    /// For an input that went away or was changed.
    pub(super) fn let_go_of_daw_notes(&mut self) {
        self.let_go_of_flashes(|source| matches!(source, InputSource::DawNote { .. }));
    }
}
