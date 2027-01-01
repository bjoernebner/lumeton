//! The program control: chooses, starts, stops and moves programs over MIDI. It listens to the
//! input and channels in the prefs. The same input may also be a controller
//! (`session/controller.rs`).

use super::{Outgoing, PreparedShow, Session, SessionError};
use crate::compile::compile;
use crate::midi::{MidiInput, MidiMessage, MidiProgram, SongPosition};
use crate::prefs::{ProgramControl, TempoSource};
use crate::protocol::{ProgramControlAction, ProgramControlEvent, ServerMessage, encode};
use std::time::Instant;
use uuid::Uuid;

/// Each command names the state afterwards and never toggles, so a lost message turns nothing
/// around.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProgramCommand {
    /// From bar 1, even if the program already plays.
    StartProgram(MidiProgram),
    StartActiveProgram,
    /// From where Stop came, else from the playhead. A program that plays already goes on.
    ContinueActiveProgram,
    Stop,
    /// The playhead of the active program goes there at once, playing or not.
    GoTo(SongPosition),
}

/// What a message means to the program control, if anything. Only a program change depends on the
/// channel. The ticks of the clock go to [`Session::follow_midi_clock`].
fn program_command(
    control: &ProgramControl,
    input: &MidiInput,
    message: MidiMessage,
) -> Option<ProgramCommand> {
    if control.input.as_ref() != Some(input) {
        return None;
    }
    match message {
        MidiMessage::ProgramChange {
            channel,
            midi_program,
        } => control
            .channels
            .hear(channel)
            .then_some(ProgramCommand::StartProgram(midi_program)),
        MidiMessage::Start => Some(ProgramCommand::StartActiveProgram),
        MidiMessage::Continue => Some(ProgramCommand::ContinueActiveProgram),
        MidiMessage::Stop => Some(ProgramCommand::Stop),
        MidiMessage::SongPosition(position) => Some(ProgramCommand::GoTo(position)),
        MidiMessage::Clock
        | MidiMessage::NoteOn { .. }
        | MidiMessage::NoteOff { .. }
        | MidiMessage::ControlChange { .. } => None,
    }
}

/// `fader_moved` is true when a controller moved a fader, whose gesture the host has to end once it
/// is quiet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MidiHandled {
    pub messages: Vec<Outgoing>,
    pub controller_fader_moved: bool,
}

impl Session {
    /// Gives a MIDI message to every role that listens to its input.
    pub fn handle_midi(
        &mut self,
        input: &MidiInput,
        message: MidiMessage,
        now: Instant,
    ) -> MidiHandled {
        self.control_program(input, message, now);
        self.play_daw_note(input, message, now);
        let controller_fader_moved = self.handle_controller(input, message, now);
        MidiHandled {
            messages: self.tell_everyone(),
            controller_fader_moved,
        }
    }

    /// Every client sees in the Log what started or stopped. A moved playhead shows by itself, and
    /// a DAW that loops moves it all the time.
    fn control_program(&mut self, input: &MidiInput, message: MidiMessage, now: Instant) {
        let control = self.prefs.current().program_control().clone();
        let Some(command) = program_command(&control, input, message) else {
            return;
        };
        let action = match command {
            ProgramCommand::StartProgram(midi_program) => {
                self.start_midi_program(midi_program, now)
            }
            ProgramCommand::StartActiveProgram => {
                let program_id = self.active_program;
                self.follow_restarted_source();
                self.start_from_bar_one(now);
                ProgramControlAction::Start { program_id }
            }
            ProgramCommand::ContinueActiveProgram => match self.continue_program(now) {
                Some(action) => action,
                None => return,
            },
            ProgramCommand::Stop => {
                self.stop_until_continue(now);
                ProgramControlAction::Stop {}
            }
            ProgramCommand::GoTo(position) => {
                self.go_to_position(position, now);
                return;
            }
        };
        let channel = match message {
            MidiMessage::ProgramChange { channel, .. } => Some(channel),
            MidiMessage::Start
            | MidiMessage::Continue
            | MidiMessage::Stop
            | MidiMessage::SongPosition(_)
            | MidiMessage::Clock
            | MidiMessage::NoteOn { .. }
            | MidiMessage::NoteOff { .. }
            | MidiMessage::ControlChange { .. } => None,
        };
        let event = ProgramControlEvent {
            input: input.clone(),
            channel,
            action,
        };
        self.news
            .lines
            .push(encode(&ServerMessage::ProgramControl(&event)));
    }

    /// `None` if the program plays already. A DAW also sends Continue when it jumps, so the perform
    /// rows stay, as with Play.
    fn continue_program(&mut self, now: Instant) -> Option<ProgramControlAction> {
        if self.clock.playing() {
            return None;
        }
        if let Some(beat) = self.midi_stopped_at.take() {
            self.go_to_beat_of_daw(beat, now);
        }
        self.change_clock(|clock, tempo_map| clock.play_at_once(tempo_map, now));
        let playhead = self.clock.playhead_beat(now);
        Some(ProgramControlAction::Continue {
            program_id: self.active_program,
            bar: self.clock.tempo_map().bar_at(playhead).number,
        })
    }

    /// Like the Stop key. But to MIDI, Stop only halts: many devices go on with a bare Continue.
    fn stop_until_continue(&mut self, now: Instant) {
        let stopped_at = if self.clock.playing() {
            Some(self.clock.playhead_beat(now))
        } else {
            self.midi_stopped_at
        };
        self.stop_transport();
        self.midi_stopped_at = stopped_at;
    }

    /// The DAW sends its position at the moment it holds, so the playhead does not wait for a beat.
    fn go_to_position(&mut self, position: SongPosition, now: Instant) {
        self.midi_stopped_at = None;
        self.go_to_beat_of_daw(position.beat(), now);
    }

    fn go_to_beat_of_daw(&mut self, beat: f64, now: Instant) {
        let tempo = self.prefs.current().tempo();
        self.change_clock(|clock, tempo_map| match tempo {
            TempoSource::MidiClock => clock.go_to_with_source(beat, tempo_map, now),
            TempoSource::Markers | TempoSource::Tap | TempoSource::Link => {
                clock.go_to(beat, tempo_map, now);
            }
        });
    }

    /// A MIDI program past the end of the list changes nothing. A running gesture ends first.
    fn start_midi_program(
        &mut self,
        midi_program: MidiProgram,
        now: Instant,
    ) -> ProgramControlAction {
        let programs = self.current_show().programs();
        let Some(program_id) = programs.get(midi_program.index()).map(|program| program.id) else {
            return ProgramControlAction::NoProgramForMidiProgram {
                midi_program: midi_program.number(),
                program_count: programs.len(),
            };
        };
        self.end_gesture(now);
        match self.start_program(program_id, now) {
            Ok(()) => ProgramControlAction::ProgramChange {
                midi_program: midi_program.number(),
                program_id,
            },
            Err(error) => ProgramControlAction::ProgramNotStarted {
                midi_program: midi_program.number(),
                reason: error.to_string(),
            },
        }
    }

    pub(super) fn switch_program(
        &mut self,
        program_id: Uuid,
        now: Instant,
    ) -> Result<(), SessionError> {
        let compiled = compile(self.history.present(), program_id, self.active_stage)?;
        self.switch_to(
            PreparedShow {
                program: program_id,
                stage: self.active_stage,
                compiled,
            },
            now,
        );
        Ok(())
    }

    /// Starts the program from bar 1, even if it already plays. Perform clips end, mixer and
    /// Blackout stay.
    pub(super) fn start_program(
        &mut self,
        program_id: Uuid,
        now: Instant,
    ) -> Result<(), SessionError> {
        if program_id != self.active_program {
            self.switch_program(program_id, now)?;
        }
        self.start_from_bar_one(now);
        self.news.show = true;
        Ok(())
    }

    /// Stop first, which also empties the perform rows.
    fn start_from_bar_one(&mut self, now: Instant) {
        self.stop_transport();
        self.play(now);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::midi::{MidiChannels, channel, midi_program, song_position};

    #[test]
    fn the_program_control_hears_its_input_and_only_program_changes_on_its_channels() {
        let loop_midi = MidiInput::Port {
            name: "loopMIDI Port".into(),
        };
        let control = ProgramControl {
            input: Some(loop_midi.clone()),
            channels: MidiChannels::One {
                channel: channel(2),
            },
        };
        let fifth_on = |channel_number: u8| MidiMessage::ProgramChange {
            channel: channel(channel_number),
            midi_program: midi_program(5),
        };
        for (input, message, command) in [
            (
                &loop_midi,
                fifth_on(2),
                Some(ProgramCommand::StartProgram(midi_program(5))),
            ),
            (&loop_midi, fifth_on(1), None),
            (
                &loop_midi,
                MidiMessage::Start,
                Some(ProgramCommand::StartActiveProgram),
            ),
            (&loop_midi, MidiMessage::Stop, Some(ProgramCommand::Stop)),
            (
                &loop_midi,
                MidiMessage::Continue,
                Some(ProgramCommand::ContinueActiveProgram),
            ),
            (
                &loop_midi,
                MidiMessage::SongPosition(song_position(64)),
                Some(ProgramCommand::GoTo(song_position(64))),
            ),
            (&loop_midi, MidiMessage::Clock, None),
            (&MidiInput::Lumeton {}, fifth_on(2), None),
            (&MidiInput::Lumeton {}, MidiMessage::Start, None),
        ] {
            assert_eq!(
                program_command(&control, input, message),
                command,
                "{message:?}"
            );
        }
        let omni = ProgramControl {
            channels: MidiChannels::Omni {},
            ..control
        };
        assert_eq!(
            program_command(&omni, &loop_midi, fifth_on(16)),
            Some(ProgramCommand::StartProgram(midi_program(5)))
        );
        let off = ProgramControl {
            input: None,
            ..omni
        };
        assert_eq!(program_command(&off, &loop_midi, MidiMessage::Start), None);
    }
}
