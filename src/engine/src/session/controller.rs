//! The MIDI controllers. The profile says what a control does, and the session acts as if a client
//! had sent the console message. A fader moves in a gesture of its own input source, which the host
//! ends after a quiet time. The bank, the shift key, held flashes and the pick-ups are live state,
//! never saved.

use super::{ConsoleMessageError, InputSource, Outgoing, Session};
use crate::midi::bank::{BankFrame, BankOffset, BankStep, ShowSize};
use crate::midi::controller_profile::{
    BankPlace, BankSize, ControlReading, ControllerControl, ControllerLeds, ControllerProfile,
    ControllerTarget, KeyLeds, LaunchGesture, ModeMessage, PadLeds, PadState,
};
use crate::midi::pick_up::{FaderMapping, FaderPickUp};
use crate::midi::{MidiInput, MidiMessage, MidiValue};
use crate::model::{Group, GroupMix, HueShift, Program, Scale, Speed, Track};
use crate::protocol::ConsoleMessage;
use crate::runtime::{Nudge, PerformNow, PerformWaiting, TrackPerformView};
use crate::value::Percent;
use std::time::Instant;
use uuid::Uuid;

#[derive(Default)]
pub(super) struct Controllers {
    devices: Vec<ControllerDevice>,
    /// One bank for all controllers, so they play the same tracks.
    bank: BankOffset,
    /// Kept while the same controllers are connected, so it never changes while one of them plays.
    bank_size: BankSize,
    /// Every input that has been a controller since the start, so each keeps its number when the
    /// prefs change.
    sources: Vec<MidiInput>,
}

/// What a fader moves. When it changes, the pick-up starts over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FaderTarget {
    Blend(Uuid),
    Speed(Uuid),
    Scale(Uuid),
    MasterDim,
    MasterSpeed,
    MasterHue,
}

struct ControllerDevice {
    input: MidiInput,
    source: InputSource,
    profile_id: Uuid,
    /// Without a readable profile the controller does nothing.
    profile: Result<ControllerProfile, String>,
    /// True while the host listens to the input.
    connected: bool,
    shift_held: bool,
    /// Held keys and what they release when they come up. Fixed when the key goes down, so neither
    /// the bank nor the shift key can change it.
    held: Vec<(ControllerControl, ConsoleMessage)>,
    pick_ups: Vec<(ControllerControl, FaderPickUp<FaderTarget>)>,
}

/// The value an LED should show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ControllerLedState {
    pub address: ControllerControl,
    pub value: MidiValue,
}

#[derive(Debug)]
pub struct ControllerFeedback<'session> {
    pub input: &'session MidiInput,
    pub profile_id: Uuid,
    /// Sent once, when the controller connects or gets another profile.
    pub start_message: Option<&'session ModeMessage>,
    /// Sent last, when Lumeton lets go of the controller.
    pub end_message: Option<&'session ModeMessage>,
    pub leds: Vec<ControllerLedState>,
}

impl Controllers {
    fn source_of(&mut self, input: &MidiInput) -> InputSource {
        let number = match self.sources.iter().position(|known| known == input) {
            Some(number) => number,
            None => {
                self.sources.push(input.clone());
                self.sources.len() - 1
            }
        };
        InputSource::Controller(number as u64)
    }

    fn bank_size(&self) -> BankSize {
        self.bank_size
    }

    fn measure_bank(&mut self) {
        self.bank_size = self
            .devices
            .iter()
            .filter(|device| device.connected)
            .filter_map(|device| device.profile.as_ref().ok())
            .fold(BankSize::default(), |size, profile| {
                size.union(profile.bank_size())
            });
    }
}

impl Session {
    /// Reads the profile of every controller from the library. A controller with the same input and
    /// profile keeps its live state; one that goes lets go of what it holds. A profile that cannot
    /// be read gives one Log line per reason.
    pub(super) fn load_controllers(&mut self, now: Instant) {
        let assignments = self.prefs.current().controllers().to_vec();
        let mut before = std::mem::take(&mut self.controllers.devices);
        for assignment in assignments {
            let profile = self
                .library
                .read::<ControllerProfile>(assignment.profile_id)
                .map(|named| named.content)
                .map_err(|error| error.to_string());
            let kept = before
                .iter()
                .position(|device| {
                    device.input == assignment.input && device.profile_id == assignment.profile_id
                })
                .map(|index| before.remove(index));
            if let Err(reason) = &profile {
                let known = kept
                    .as_ref()
                    .is_some_and(|device| device.profile.as_ref().err() == Some(reason));
                if !known {
                    self.news
                        .report(&format!("Controller {}: {reason}", assignment.input));
                }
            }
            let device = match kept {
                Some(device) => ControllerDevice { profile, ..device },
                None => ControllerDevice {
                    source: self.controllers.source_of(&assignment.input),
                    input: assignment.input,
                    profile_id: assignment.profile_id,
                    profile,
                    connected: false,
                    shift_held: false,
                    held: Vec::new(),
                    pick_ups: Vec::new(),
                },
            };
            self.controllers.devices.push(device);
        }
        self.controllers.measure_bank();
        for gone in &mut before {
            self.let_go_of_controller(gone, now);
        }
    }

    /// Tells the session which inputs the host listens to. A controller or a DAW that is gone lets
    /// go of what it holds.
    pub fn follow_connected_inputs(
        &mut self,
        listening: impl Fn(&MidiInput) -> bool,
        now: Instant,
    ) -> Vec<Outgoing> {
        let mut devices = std::mem::take(&mut self.controllers.devices);
        for device in &mut devices {
            let connected = listening(&device.input);
            if device.connected && !connected {
                self.let_go_of_controller(device, now);
            }
            device.connected = connected;
        }
        self.controllers.devices = devices;
        self.controllers.measure_bank();
        if self.daw_input().is_some_and(|input| !listening(input)) {
            self.let_go_of_daw_notes();
        }
        self.tell_everyone()
    }

    /// Ends its flashes and its gesture and forgets its keys and pick-ups.
    fn let_go_of_controller(&mut self, device: &mut ControllerDevice, now: Instant) {
        device.held.clear();
        device.shift_held = false;
        device.pick_ups.clear();
        self.let_go_of_input(device.source, now);
    }

    /// Called by the host when the faders have been quiet long enough.
    pub fn end_controller_gesture(&mut self, input: &MidiInput, now: Instant) -> Vec<Outgoing> {
        let devices = &self.controllers.devices;
        if let Some(device) = devices.iter().find(|device| device.input == *input) {
            self.end_own_gesture(device.source, now);
        }
        self.tell_everyone()
    }

    /// A MIDI input cannot get an answer, so a refused message becomes a Log line.
    pub(super) fn play_console_message(
        &mut self,
        source: InputSource,
        message: &ConsoleMessage,
        now: Instant,
    ) {
        if let Err(error) = self.accept_console_message(source, message, now) {
            self.news.report(&error);
        }
    }

    /// Returns true when a fader moved in the controller's gesture.
    pub(super) fn handle_controller(
        &mut self,
        input: &MidiInput,
        message: MidiMessage,
        now: Instant,
    ) -> bool {
        let Some(reading) = ControlReading::of(message) else {
            return false;
        };
        let Some(index) = self
            .controllers
            .devices
            .iter()
            .position(|device| device.input == *input)
        else {
            return false;
        };
        // Taken out of the list while it plays, so the session can be borrowed.
        let mut device = self.controllers.devices.remove(index);
        let fader_moved = self.play_controller(&mut device, reading, now);
        self.controllers.devices.insert(index, device);
        fader_moved
    }

    fn play_controller(
        &mut self,
        device: &mut ControllerDevice,
        reading: ControlReading,
        now: Instant,
    ) -> bool {
        let Ok(profile) = &device.profile else {
            return false;
        };
        if profile.shift == Some(reading.control) {
            device.shift_held = reading.down();
            return false;
        }
        let target = profile.target(reading.control, device.shift_held);
        let Some(target) = target else {
            if !reading.down() {
                self.release_key(device, reading.control, now);
            }
            return false;
        };
        if target.is_fader() {
            return self.move_fader(device, reading, target, now);
        }
        if reading.down() {
            self.press_key(device, reading.control, target, now);
        } else {
            self.release_key(device, reading.control, now);
        }
        false
    }

    /// Ends the flash this key started, wherever the bank stands now.
    fn release_key(
        &mut self,
        device: &mut ControllerDevice,
        control: ControllerControl,
        now: Instant,
    ) {
        let Some(index) = device.held.iter().position(|(held, _)| *held == control) else {
            return;
        };
        let (_, release) = device.held.remove(index);
        self.play_console_message(device.source, &release, now);
    }

    fn press_key(
        &mut self,
        device: &mut ControllerDevice,
        control: ControllerControl,
        target: ControllerTarget,
        now: Instant,
    ) {
        let source = device.source;
        let show = self.current_show();
        let group = |column: BankPlace| self.group_in_column(column).cloned();
        let message = match target {
            ControllerTarget::Pad {
                column,
                row,
                launch,
            } => {
                let Some((track_id, row)) = self.place_with_clip(column, row) else {
                    return;
                };
                if launch == LaunchGesture::Flash {
                    let release = ConsoleMessage::PerformRelease { track_id, row };
                    device.held.push((control, release));
                }
                ConsoleMessage::PerformLaunch {
                    track_id,
                    row,
                    flash: launch == LaunchGesture::Flash,
                }
            }
            ControllerTarget::Cue { row, launch } => {
                let Some(row) = self.row_in_bank(row) else {
                    return;
                };
                if launch == LaunchGesture::Flash {
                    device
                        .held
                        .push((control, ConsoleMessage::PerformCueRelease { row }));
                }
                ConsoleMessage::PerformCueLaunch {
                    row,
                    flash: launch == LaunchGesture::Flash,
                }
            }
            ControllerTarget::TrackStop { column } => {
                let Some(track) = self.track_in_column(column) else {
                    return;
                };
                ConsoleMessage::PerformStop { track_id: track.id }
            }
            ControllerTarget::Mute { column } => {
                let Some(group) = group(column) else { return };
                ConsoleMessage::Mute {
                    group_id: group.id,
                    on: !group.muted,
                }
            }
            ControllerTarget::Solo { column } => {
                let Some(group) = group(column) else { return };
                ConsoleMessage::Solo {
                    group_id: group.id,
                    on: !group.soloed,
                }
            }
            ControllerTarget::Blind { column } => {
                let Some(group) = group(column) else { return };
                let mut group_ids = self.blind_group_ids.clone();
                if group_ids.contains(&group.id) {
                    group_ids.retain(|id| *id != group.id);
                } else {
                    group_ids.push(group.id);
                }
                ConsoleMessage::Blind { group_ids }
            }
            ControllerTarget::Blackout {} => ConsoleMessage::Blackout {
                on: !self.prefs.console().blackout,
            },
            ControllerTarget::Lock {} => ConsoleMessage::Lock {
                on: !self.prefs.console().locked,
            },
            ControllerTarget::StopPerform {} => ConsoleMessage::PerformStopAll {},
            ControllerTarget::Play {} => ConsoleMessage::Play {},
            ControllerTarget::Stop {} => ConsoleMessage::Stop {},
            ControllerTarget::Tap {} => ConsoleMessage::TapTempo {},
            ControllerTarget::NudgeBack {} | ControllerTarget::NudgeAhead {} => {
                device
                    .held
                    .push((control, ConsoleMessage::Nudge { nudge: None }));
                ConsoleMessage::Nudge {
                    nudge: Some(if target == (ControllerTarget::NudgeAhead {}) {
                        Nudge::Ahead
                    } else {
                        Nudge::Back
                    }),
                }
            }
            ControllerTarget::ResetSpeed {} | ControllerTarget::ResetScale {} => {
                let turned: Vec<ConsoleMessage> = show
                    .all_groups()
                    .filter_map(|group| neutral_knob(target, group))
                    .collect();
                if turned.is_empty() {
                    return;
                }
                for message in turned {
                    self.play_console_message(source, &message, now);
                }
                ConsoleMessage::GestureEnd {}
            }
            ControllerTarget::PreviousProgram {} | ControllerTarget::NextProgram {} => {
                let forward = target == ControllerTarget::NextProgram {};
                self.step_program(forward, now);
                return;
            }
            ControllerTarget::BankLeft {} => return self.step_bank(BankStep::Left),
            ControllerTarget::BankRight {} => return self.step_bank(BankStep::Right),
            ControllerTarget::BankUp {} => return self.step_bank(BankStep::Up),
            ControllerTarget::BankDown {} => return self.step_bank(BankStep::Down),
            ControllerTarget::Blend { .. }
            | ControllerTarget::Speed { .. }
            | ControllerTarget::Scale { .. }
            | ControllerTarget::MasterDim {}
            | ControllerTarget::MasterSpeed {}
            | ControllerTarget::MasterHue {} => return,
        };
        self.play_console_message(source, &message, now);
    }

    /// Moves the target only once the fader has caught its value.
    fn move_fader(
        &mut self,
        device: &mut ControllerDevice,
        reading: ControlReading,
        target: ControllerTarget,
        now: Instant,
    ) -> bool {
        let master = self.current_show().master();
        let (fader, mapping, current) = match target {
            ControllerTarget::Blend { column } => {
                let Some((group_id, mix)) = self.mix_in_column(column) else {
                    return false;
                };
                let blend = f64::from(mix.blend.fraction());
                (FaderTarget::Blend(group_id), FaderMapping::Percent, blend)
            }
            ControllerTarget::Speed { column } => {
                let Some((group_id, mix)) = self.mix_in_column(column) else {
                    return false;
                };
                let speed = mix.speed.factor();
                (FaderTarget::Speed(group_id), FaderMapping::Speed, speed)
            }
            ControllerTarget::Scale { column } => {
                let Some((group_id, mix)) = self.mix_in_column(column) else {
                    return false;
                };
                let scale = f64::from(mix.scale.factor());
                (FaderTarget::Scale(group_id), FaderMapping::Scale, scale)
            }
            ControllerTarget::MasterDim {} => (
                FaderTarget::MasterDim,
                FaderMapping::Percent,
                f64::from(master.master_dim.fraction()),
            ),
            ControllerTarget::MasterSpeed {} => (
                FaderTarget::MasterSpeed,
                FaderMapping::Speed,
                master.speed.factor(),
            ),
            ControllerTarget::MasterHue {} => (
                FaderTarget::MasterHue,
                FaderMapping::HueShift,
                f64::from(master.hue.turn()),
            ),
            _ => return false,
        };
        let index = match device
            .pick_ups
            .iter()
            .position(|(control, _)| *control == reading.control)
        {
            Some(index) => index,
            None => {
                device
                    .pick_ups
                    .push((reading.control, FaderPickUp::new(fader)));
                device.pick_ups.len() - 1
            }
        };
        let pick_up = &mut device.pick_ups[index].1;
        let Some(value) = pick_up.take(fader, mapping, reading.value, current) else {
            return false;
        };
        let message = match fader {
            FaderTarget::Blend(group_id) => ConsoleMessage::Blend {
                group_id,
                value: Percent::from_fraction(value as f32),
            },
            FaderTarget::MasterDim => ConsoleMessage::MasterDim {
                value: Percent::from_fraction(value as f32),
            },
            FaderTarget::Speed(group_id) => match Speed::try_from(value) {
                Ok(value) => ConsoleMessage::Speed { group_id, value },
                Err(_) => return false,
            },
            FaderTarget::Scale(group_id) => match Scale::try_from(value) {
                Ok(value) => ConsoleMessage::Scale { group_id, value },
                Err(_) => return false,
            },
            FaderTarget::MasterSpeed => match Speed::try_from(value) {
                Ok(value) => ConsoleMessage::MasterSpeed { value },
                Err(_) => return false,
            },
            FaderTarget::MasterHue => match HueShift::try_from(value) {
                Ok(value) => ConsoleMessage::MasterHue { value },
                Err(_) => return false,
            },
        };
        self.play_console_message(device.source, &message, now);
        true
    }

    /// Goes to the program before or after. While playing it starts from bar 1. Nothing happens at
    /// the ends of the list.
    fn step_program(&mut self, forward: bool, now: Instant) {
        let programs = self.current_show().programs();
        let Some(place) = programs
            .iter()
            .position(|program| program.id == self.active_program)
        else {
            return;
        };
        let next = if forward {
            place.checked_add(1)
        } else {
            place.checked_sub(1)
        };
        let Some(program_id) = next
            .and_then(|next| programs.get(next))
            .map(|program| program.id)
        else {
            return;
        };
        self.end_gesture(now);
        if let Err(error) = self.set_active_program(program_id, now) {
            self.news.report(&error);
        }
    }

    fn step_bank(&mut self, step: BankStep) {
        let (size, show) = (self.controllers.bank_size(), self.show_size());
        self.controllers.bank = self.controllers.bank.stepped(step, size, show);
    }

    /// Moves the bank, held inside the show. Fails while no controller with pads or columns is
    /// connected.
    pub(super) fn set_bank(
        &mut self,
        column: usize,
        row: usize,
    ) -> Result<(), ConsoleMessageError> {
        let size = self.controllers.bank_size();
        if size == BankSize::default() {
            return Err(ConsoleMessageError::BankWithoutController);
        }
        self.controllers.bank = BankOffset { column, row }.held(size, self.show_size());
        Ok(())
    }

    fn show_size(&self) -> ShowSize {
        self.active_program()
            .map_or(ShowSize { tracks: 0, rows: 0 }, |program| ShowSize {
                tracks: program.tracks.len(),
                rows: program.perform_rows(),
            })
    }

    fn bank_offset(&self) -> BankOffset {
        let size = self.controllers.bank_size();
        self.controllers.bank.held(size, self.show_size())
    }

    /// `None` while no controller with pads or columns is connected.
    pub(super) fn bank_frame(&self) -> Option<BankFrame> {
        let size = self.controllers.bank_size();
        if size == BankSize::default() {
            return None;
        }
        let offset = self.bank_offset();
        Some(BankFrame {
            column: offset.column,
            row: offset.row,
            columns: size.columns,
            rows: size.rows,
        })
    }

    fn track_in_column(&self, column: BankPlace) -> Option<&Track> {
        let index = self.bank_offset().column + column.index();
        self.active_program()?.tracks.get(index)
    }

    fn group_in_column(&self, column: BankPlace) -> Option<&Group> {
        let track = self.track_in_column(column)?;
        let group = self.current_show().group(track.group_id);
        // Every track of a checked show plays a group.
        debug_assert!(
            group.is_ok(),
            "track {} plays no group of the show",
            track.id
        );
        group.ok()
    }

    /// `None` for a Scene group, which has no fader and no knobs.
    fn mix_in_column(&self, column: BankPlace) -> Option<(Uuid, GroupMix)> {
        let group = self.group_in_column(column)?;
        Some((group.id, group.mix()?))
    }

    /// `None` past the rows of the active program.
    fn row_in_bank(&self, row: BankPlace) -> Option<usize> {
        let index = self.bank_offset().row + row.index();
        let rows = self.active_program().map_or(0, Program::perform_rows);
        (index < rows).then_some(index)
    }

    /// `None` for a pad on an empty place.
    fn place_with_clip(&self, column: BankPlace, row: BankPlace) -> Option<(Uuid, usize)> {
        let track = self.track_in_column(column)?;
        let row = self.bank_offset().row + row.index();
        matches!(track.perform_clips.get(row), Some(Some(_))).then_some((track.id, row))
    }

    /// A clip under a held flash counts as playing too.
    fn pad_state(
        &self,
        column: BankPlace,
        row: BankPlace,
        performs: &[TrackPerformView],
    ) -> PadState {
        let Some((track_id, row)) = self.place_with_clip(column, row) else {
            return PadState::Empty;
        };
        let plays = performs.iter().any(|view| {
            view.track_id == track_id
                && ([view.row, view.covered_row].contains(&Some(row))
                    || view.waiting == Some(PerformWaiting::Launch { row }))
        });
        if plays {
            PadState::Playing
        } else {
            PadState::Clip
        }
    }

    /// Every LED as it should stand now, for each connected controller whose profile has LEDs or a
    /// start message. The host sends only what changed.
    pub fn controller_feedback(&self, now: Instant) -> Vec<ControllerFeedback<'_>> {
        let answered: Vec<(&ControllerDevice, &ControllerProfile)> = self
            .controllers
            .devices
            .iter()
            .filter(|device| device.connected)
            .filter_map(|device| Some((device, device.profile.as_ref().ok()?)))
            .filter(|(_, profile)| {
                profile.start_message.is_some() || profile.leds != ControllerLeds::None {}
            })
            .collect();
        if answered.is_empty() {
            return Vec::new();
        }
        let beat = self.clock.perform_beat(now);
        let performs = self.live_program.performs(PerformNow {
            state: &self.perform,
            beat,
        });
        let lit = |on: bool, value: MidiValue| if on { value } else { MidiValue::OFF };
        let value = |target: ControllerTarget, pads: PadLeds, keys: KeyLeds| match target {
            ControllerTarget::Pad { column, row, .. } => {
                pads.value(self.pad_state(column, row, &performs))
            }
            ControllerTarget::Mute { column } => lit(
                self.group_in_column(column)
                    .is_some_and(|group| group.muted),
                keys.mute,
            ),
            ControllerTarget::Solo { column } => lit(
                self.group_in_column(column)
                    .is_some_and(|group| group.soloed),
                keys.solo,
            ),
            ControllerTarget::Blind { column } => lit(
                self.group_in_column(column)
                    .is_some_and(|group| self.blind_group_ids.contains(&group.id)),
                keys.blind,
            ),
            ControllerTarget::Blackout {} => lit(self.prefs.console().blackout, keys.blackout),
            ControllerTarget::Lock {} => lit(self.prefs.console().locked, keys.lock),
            _ => MidiValue::OFF,
        };
        answered
            .into_iter()
            .map(|(device, profile)| ControllerFeedback {
                input: &device.input,
                profile_id: device.profile_id,
                start_message: profile.start_message.as_ref(),
                end_message: profile.end_message.as_ref(),
                leds: match profile.leds {
                    ControllerLeds::None {} => Vec::new(),
                    ControllerLeds::Velocity { pads, keys } => profile
                        .leds()
                        .into_iter()
                        .map(|led| ControllerLedState {
                            address: led.address,
                            value: value(led.target, pads, keys),
                        })
                        .collect(),
                },
            })
            .collect()
    }
}

/// The message that sets the knob to neutral; `None` if it already is.
fn neutral_knob(target: ControllerTarget, group: &Group) -> Option<ConsoleMessage> {
    let mix = group.mix()?;
    match target {
        ControllerTarget::ResetSpeed {} if mix.speed != Speed::default() => {
            Some(ConsoleMessage::Speed {
                group_id: group.id,
                value: Speed::default(),
            })
        }
        ControllerTarget::ResetScale {} if mix.scale != Scale::default() => {
            Some(ConsoleMessage::Scale {
                group_id: group.id,
                value: Scale::default(),
            })
        }
        _ => None,
    }
}
