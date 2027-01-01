use crate::audio::{Decoded, Player};
use crate::dmx_output::{self, ArtNetSearch, DmxOutputEvent, DmxOutputs};
use crate::host_log::{Area, host_log, spawn_or_log};
use crate::link::LinkInput;
use crate::midi_input::{MidiInputs, MidiPorts};
use crate::outbox::OutboxWriter;
use crate::real_time_priority::RUNS_WITHOUT_REAL_TIME_PRIORITY;
use crate::server::Server;
use lumeton_engine::link::LinkBeat;
use lumeton_engine::midi::{MidiClockBeat, MidiInput, MidiMessage};
use lumeton_engine::prefs::DmxOutput;
use lumeton_engine::protocol::{HostDevices, ServerMessage, encode};
use lumeton_engine::session::{
    FixtureFileJob, HostRequest, InputSource, Outgoing, ReadFixtureFile, Recipient, Session,
};
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Instant;

/// For the Log, and in every live message while it holds.
const ENGINE_BEHIND: &str = "Lumeton does not keep up with the tick rate, so the light moves less smoothly; a lower tick rate in Settings, dmx, helps.";

/// A connected client: its number, and whether it connected from this computer. The session decides
/// what that allows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct ClientId {
    pub number: u64,
    pub on_this_computer: bool,
}

impl ClientId {
    fn input_source(self) -> InputSource {
        if self.on_this_computer {
            InputSource::LocalClient(self.number)
        } else {
            InputSource::RemoteClient(self.number)
        }
    }
}

impl fmt::Display for ClientId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.number.fmt(formatter)
    }
}

/// Everything the engine thread reacts to. It is the only thread that touches the session.
pub(crate) enum EngineEvent {
    Joined {
        client: ClientId,
        outbox: OutboxWriter,
    },
    Message {
        client: ClientId,
        text: String,
    },
    Left {
        client: ClientId,
    },
    /// The session holds the frame. `engine_behind` is true from a second of late frames until the
    /// light has kept up for a while.
    FrameRendered {
        engine_behind: bool,
    },
    AudioDecoded(Decoded),
    /// The fixture file a command of `client` waits for.
    FixtureFileRead {
        client: ClientId,
        read: Box<ReadFixtureFile>,
    },
    DmxOutput(DmxOutputEvent),
    /// The result of a look at the MIDI ports.
    MidiPorts(MidiPorts),
    MidiReceived {
        input: MidiInput,
        message: MidiMessage,
    },
    MidiClockBeat {
        input: MidiInput,
        beat: MidiClockBeat,
    },
    LinkBeat(LinkBeat),
    /// The user got no access to USB DMX interfaces, and why.
    UsbAccessNotAllowed(String),
    /// Sent once per start.
    WithoutRealTimePriority,
    /// A second of frames in a row came too late.
    FramesTooLate,
    /// `message` is the Log line; `paused` means the light rests for the rest of the run.
    LightFailed {
        message: String,
        paused: bool,
    },
    /// The show named at the start could not be opened, so a new one plays.
    ShowNotOpened(String),
    /// Closes the DMX outputs and ends the thread.
    Stop,
}

/// The devices that follow the session, besides the audio.
pub(crate) struct Devices {
    pub dmx_outputs: DmxOutputs,
    pub art_net: ArtNetSearch,
    pub midi_inputs: MidiInputs,
    pub link: LinkInput,
    pub server: Server,
}

/// Runs until the process ends. `sender` feeds the same `events`, for work that comes back.
/// `assets` is the base of relative audio paths.
pub(crate) fn run(
    session: Session,
    devices: Devices,
    assets: PathBuf,
    events: &Receiver<EngineEvent>,
    sender: Sender<EngineEvent>,
) {
    let mut engine = EngineLoop {
        session,
        clients: Clients::default(),
        audio: Player::new(assets, sender.clone()),
        dmx_outputs: devices.dmx_outputs,
        art_net: devices.art_net,
        art_net_lookers: HashSet::new(),
        midi_inputs: devices.midi_inputs,
        link: devices.link,
        server: devices.server,
        sender,
    };
    engine.follow_session();
    loop {
        let event = engine.wait(events);
        engine.run_due();
        match event {
            Some(EngineEvent::Stop) => return engine.stop(),
            Some(EngineEvent::FrameRendered { engine_behind }) => {
                engine.frame_rendered(engine_behind);
            }
            Some(event) => {
                engine.handle(event);
                engine.follow_session();
            }
            None => engine.follow_session(),
        }
    }
}

/// Every event goes through [`Self::handle`], and [`Self::follow_session`] then brings the devices
/// in line, so a new event cannot forget one.
struct EngineLoop {
    session: Session,
    clients: Clients,
    audio: Player,
    dmx_outputs: DmxOutputs,
    art_net: ArtNetSearch,
    /// The clients that show the DMX output settings.
    art_net_lookers: HashSet<ClientId>,
    midi_inputs: MidiInputs,
    link: LinkInput,
    server: Server,
    sender: Sender<EngineEvent>,
}

impl EngineLoop {
    /// The next event, or `None` when a deadline comes first. The loop holds a sender itself, so
    /// the channel never closes.
    fn wait(&self, events: &Receiver<EngineEvent>) -> Option<EngineEvent> {
        let deadline = [
            self.session.gesture_compile_deadline(),
            self.session.outside_tempo_deadline(),
            self.midi_inputs.next_quiet(),
        ]
        .into_iter()
        .flatten()
        .min();
        match deadline {
            Some(deadline) => events
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .ok(),
            None => events.recv().ok(),
        }
    }

    /// Everything with a deadline.
    fn run_due(&mut self) {
        let now = Instant::now();
        self.session.compile_gesture_due(now);
        self.clients
            .send(None, self.session.watch_outside_tempo(now));
        // A controller's gesture ends when its faders have been quiet long enough.
        for input in self.midi_inputs.quiet_controllers(now) {
            let messages = self.session.end_controller_gesture(&input, now);
            self.clients.send(None, messages);
        }
    }

    /// Every event but a rendered frame and the stop.
    fn handle(&mut self, event: EngineEvent) {
        match event {
            EngineEvent::Joined { client, outbox } => {
                let greeting = self
                    .session
                    .greeting_messages()
                    .into_iter()
                    .chain([self.audio.message()]);
                self.clients.join(client, outbox, greeting);
            }
            EngineEvent::Message { client, text } => {
                let handled =
                    self.session
                        .handle(client.input_source(), text.trim(), Instant::now());
                self.clients.send(Some(client), handled.messages);
                match handled.host {
                    Some(HostRequest::AllowUsbAccess) => {
                        let failed = self.sender.clone();
                        dmx_output::allow_usb_access(move |reason| {
                            // Fails only when the engine thread has stopped.
                            let _ = failed.send(EngineEvent::UsbAccessNotAllowed(reason));
                        });
                    }
                    Some(HostRequest::LookForArtNet { looking: true }) => {
                        self.art_net_lookers.insert(client);
                    }
                    Some(HostRequest::LookForArtNet { looking: false }) => {
                        self.art_net_lookers.remove(&client);
                    }
                    Some(HostRequest::ReadFixtureFile(job)) => self.read_fixture_file(client, job),
                    None => {}
                }
            }
            EngineEvent::Left { client } => {
                self.clients.leave(client);
                self.art_net_lookers.remove(&client);
                // A client that goes away in the middle of a drag never lets go.
                let messages = self
                    .session
                    .end_input(client.input_source(), Instant::now());
                self.clients.send(None, messages);
            }
            EngineEvent::AudioDecoded(decoded) => {
                if self.audio.finish_decoding(decoded) {
                    self.clients.broadcast(&self.audio.message());
                }
            }
            // A client that left meanwhile gets no reply, but its import still counts.
            EngineEvent::FixtureFileRead { client, read } => {
                let handled = self.session.finish_fixture_file(*read, Instant::now());
                self.clients.send(Some(client), handled.messages);
            }
            EngineEvent::DmxOutput(event) => self.dmx_outputs.handle(event),
            EngineEvent::MidiPorts(ports) => self.midi_inputs.look_at(ports),
            EngineEvent::MidiReceived { input, message } => {
                let now = Instant::now();
                let handled = self.session.handle_midi(&input, message, now);
                self.clients.send(None, handled.messages);
                if handled.controller_fader_moved {
                    self.midi_inputs.controller_fader_moved(&input, now);
                }
            }
            EngineEvent::MidiClockBeat { input, beat } => {
                let messages = self.session.follow_midi_clock(&input, beat);
                self.clients.send(None, messages);
            }
            EngineEvent::LinkBeat(beat) => {
                let messages = self.session.follow_link(beat);
                self.clients.send(None, messages);
            }
            EngineEvent::UsbAccessNotAllowed(reason) => {
                self.clients.broadcast_error(&reason);
            }
            EngineEvent::WithoutRealTimePriority => {
                let line = self
                    .clients
                    .broadcast_error(RUNS_WITHOUT_REAL_TIME_PRIORITY);
                self.clients.standing.real_time_priority = Some(line);
            }
            EngineEvent::LightFailed { message, paused } => {
                let line = self.clients.broadcast_error(&message);
                // Kept for clients that join later.
                if paused {
                    self.clients.standing.light_paused = Some(line);
                }
            }
            EngineEvent::FramesTooLate => {
                host_log(Area::Light, ENGINE_BEHIND);
                self.clients.broadcast_error(ENGINE_BEHIND);
            }
            EngineEvent::ShowNotOpened(message) => {
                let line = self.clients.broadcast_error(&message);
                self.clients.standing.show_not_opened = Some(line);
            }
            EngineEvent::FrameRendered { .. } | EngineEvent::Stop => {}
        }
    }

    /// On a thread of its own, because a large file takes a while. The result comes back as
    /// [`EngineEvent::FixtureFileRead`].
    fn read_fixture_file(&mut self, client: ClientId, job: FixtureFileJob) {
        let events = self.sender.clone();
        let cannot = "The fixture file could not be read";
        let started = spawn_or_log(Area::Library, "fixture file", cannot, move || {
            let read = Box::new(job.run());
            // Fails only when the engine thread has stopped.
            let _ = events.send(EngineEvent::FixtureFileRead { client, read });
        });
        if started.is_none() {
            self.clients.broadcast_error(&format!("{cannot}."));
        }
    }

    /// Brings every device in line with the session. Each step returns at once when nothing
    /// changed.
    fn follow_session(&mut self) {
        let session = &mut self.session;
        self.dmx_outputs.follow(
            session.dmx_outputs(),
            session.usb_converters(),
            session.stage_universes(),
        );
        let art_net_assigned = session
            .dmx_outputs()
            .iter()
            .any(|assigned| matches!(assigned.output, DmxOutput::ArtNetPort { .. }));
        self.art_net
            .want(art_net_assigned || !self.art_net_lookers.is_empty());
        // Tells the session which inputs are heard, so one that went away lets go of what it held.
        self.midi_inputs.follow(
            session.program_control().input.as_ref(),
            session.daw_input(),
            session.controllers(),
        );
        self.link.follow(session.link_bar_beats(Instant::now()));
        let midi_inputs = &self.midi_inputs;
        let listening = |input: &MidiInput| midi_inputs.listens_to(input);
        let messages = session.follow_connected_inputs(listening, Instant::now());
        self.clients.send(None, messages);
        if session.remote_key() != self.server.remote_key().as_deref() {
            self.follow_remote_access();
        }
        // At once, not only with the next frame.
        self.follow_audio();
    }

    /// Opens the host to devices that know the key, while the session has one. If the system refuses,
    /// the pref is switched off again and every client learns why, including those that join later.
    fn follow_remote_access(&mut self) {
        let line = match self.server.let_in(self.session.remote_key().cloned()) {
            Ok(()) => None,
            Err(error) => {
                host_log(Area::Server, &error);
                let line = self.clients.broadcast_error(&error.to_string());
                if self.session.remote_key().is_some() {
                    self.clients.send(None, self.session.refuse_remote_access());
                }
                Some(line)
            }
        };
        self.clients.standing.remote_access = line;
    }

    fn follow_audio(&mut self) {
        let now = Instant::now();
        if self.audio.follow(&self.session.program_audio(now), now) {
            self.clients.broadcast(&self.audio.message());
        }
    }

    fn frame_rendered(&mut self, engine_behind: bool) {
        self.session.frame_rendered();
        self.follow_audio();
        // The LEDs also show launches that waited for their beat.
        let feedback = self.session.controller_feedback(Instant::now());
        for message in self.midi_inputs.answer_controllers(&feedback) {
            self.clients.broadcast_error(&message);
        }
        // Without a client the frame is not encoded.
        if self.clients.outboxes.is_empty() {
            return;
        }
        let audio_error = self.audio.error();
        let program_control_input = self
            .midi_inputs
            .status(self.session.program_control().input.as_ref());
        let daw_input = self.midi_inputs.status(self.session.daw_input());
        let controller_inputs = self
            .midi_inputs
            .controller_views(self.session.controllers());
        let devices = HostDevices {
            audio_error: audio_error.as_deref(),
            dmx_outputs: self.dmx_outputs.views(),
            unusable_dmx_devices: self.dmx_outputs.unusable_devices(),
            midi_inputs: self.midi_inputs.choices(),
            program_control_input: &program_control_input,
            daw_input: &daw_input,
            controller_inputs: &controller_inputs,
            engine_behind: engine_behind.then_some(ENGINE_BEHIND),
        };
        // A frame can be announced twice; the second time there is nothing new.
        if let Some(live) = self.session.live_message(devices) {
            self.clients.broadcast_live(&live);
        }
    }

    /// The fixtures get no signal instead of the last frame, and the controllers go back into their
    /// own mode.
    fn stop(mut self) {
        self.dmx_outputs.close();
        self.midi_inputs.let_go_of_outputs();
    }
}

/// Log lines that hold for the rest of the run. A client that joins later gets them with its
/// greeting.
#[derive(Default)]
struct StandingLines {
    /// The threads ask for their priority before any client is there.
    real_time_priority: Option<String>,
    light_paused: Option<String>,
    /// Why the system refused remote access, until it starts.
    remote_access: Option<String>,
    /// Why another show plays than the one named at the start.
    show_not_opened: Option<String>,
}

impl StandingLines {
    fn lines(&self) -> impl Iterator<Item = String> {
        [
            &self.real_time_priority,
            &self.light_paused,
            &self.remote_access,
            &self.show_not_opened,
        ]
        .into_iter()
        .flatten()
        .cloned()
    }
}

#[derive(Default)]
struct Clients {
    outboxes: HashMap<ClientId, OutboxWriter>,
    standing: StandingLines,
}

impl Clients {
    fn join(
        &mut self,
        client: ClientId,
        outbox: OutboxWriter,
        greeting: impl IntoIterator<Item = String>,
    ) {
        for text in greeting.into_iter().chain(self.standing.lines()) {
            if outbox.send(text).is_err() {
                return;
            }
        }
        self.outboxes.insert(client, outbox);
    }

    fn leave(&mut self, client: ClientId) {
        self.outboxes.remove(&client);
    }

    /// Without a `sender`, as for MIDI or a timer, everything goes to all clients.
    fn send(&mut self, sender: Option<ClientId>, messages: Vec<Outgoing>) {
        for outgoing in messages {
            match (outgoing.recipient, sender) {
                (Recipient::Sender, Some(sender)) => {
                    let overflowed = self
                        .outboxes
                        .get(&sender)
                        .is_some_and(|outbox| outbox.send(outgoing.text).is_err());
                    if overflowed {
                        self.drop_client(sender);
                    }
                }
                (Recipient::Sender, None) => {}
                (Recipient::Everyone, _) => self.broadcast(&outgoing.text),
            }
        }
    }

    fn broadcast(&mut self, text: &str) {
        let overflowed: Vec<ClientId> = self
            .outboxes
            .iter()
            .filter(|(_, outbox)| outbox.send(text.to_string()).is_err())
            .map(|(client, _)| *client)
            .collect();
        for client in overflowed {
            self.drop_client(client);
        }
    }

    /// Returns the encoded line, to keep it for late clients.
    fn broadcast_error(&mut self, message: &str) -> String {
        let line = encode(&ServerMessage::Error {
            message,
            to_everyone: true,
        });
        self.broadcast(&line);
        line
    }

    fn broadcast_live(&self, text: &str) {
        for outbox in self.outboxes.values() {
            outbox.send_live(text.to_string());
        }
    }

    /// Dropping the outbox makes the connection thread close the socket.
    fn drop_client(&mut self, client: ClientId) {
        if self.outboxes.remove(&client).is_some() {
            host_log(
                Area::Server,
                format_args!("Client {client} fell too far behind and was disconnected."),
            );
        }
    }
}
