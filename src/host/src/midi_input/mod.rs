//! The MIDI inputs of this computer. A search thread lists the ports once a second. The engine
//! thread opens every input that the program control, the DAW or a controller needs, each once.
//! `midir` gives each open input a thread, which parses the messages and passes them to the engine
//! thread. The start messages and LEDs of controllers go out from the engine thread. Except on
//! Windows Lumeton also has an input of its own for other applications.

mod leds;
mod listener;
mod ports;

use crate::host_log::{Area, host_log, spawn_or_log};
use leds::LedOutput;
use listener::{CONTROLLER_PORT, DAW_PORT, Deliver, Listener, PROGRAM_CONTROL_PORT};
use lumeton_engine::midi::{MidiClockBeat, MidiInput, MidiMessage};
use lumeton_engine::prefs::ControllerAssignment;
use lumeton_engine::protocol::{ControllerInputView, MidiInputStatus};
use lumeton_engine::session::ControllerFeedback;
use midir::MidiOutputPort;
use ports::{FoundPort, PortLister, output_of_input};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

const LOOK_EVERY: Duration = Duration::from_secs(1);

/// How long the faders of a controller must be quiet before their gesture becomes an undo step. A
/// plain fader cannot say when a hand lets go.
const QUIET_ENDS_GESTURE: Duration = Duration::from_secs(1);

/// Passes a parsed message to the engine thread.
pub(crate) type DeliverMessage = Arc<dyn Fn(MidiInput, MidiMessage) + Send + Sync>;

/// Passes a beat of a MIDI clock to the engine thread.
pub(crate) type DeliverClockBeat = Arc<dyn Fn(MidiInput, MidiClockBeat) + Send + Sync>;

/// The ports from one look, in the order of the system.
#[derive(Default)]
pub(crate) struct MidiPorts {
    inputs: Vec<FoundPort>,
    outputs: Vec<FoundPort<MidiOutputPort>>,
}

/// The first look happens here, so the first client already sees the ports. Later ones go to
/// `on_look`.
pub(crate) fn start(
    on_look: impl Fn(MidiPorts) + Send + 'static,
    deliver: DeliverMessage,
    deliver_clock_beat: DeliverClockBeat,
) -> MidiInputs {
    let lister = PortLister::open();
    let (first, unlisted) = match &lister {
        Ok(lister) => (look(lister), None),
        Err(reason) => {
            let reason = format!("MIDI ports cannot be listed: {reason}");
            host_log(Area::Midi, &reason);
            (MidiPorts::default(), Some(reason))
        }
    };
    // If the system refused at the start, every look tries again.
    let mut lister = lister.ok();
    let cannot = "MIDI ports cannot be looked for";
    spawn_or_log(Area::Midi, "midi look", cannot, move || {
        loop {
            thread::sleep(LOOK_EVERY);
            if lister.is_none() {
                lister = PortLister::open().ok();
            }
            if let Some(lister) = &lister {
                on_look(look(lister));
            }
        }
    });
    MidiInputs::new(
        first,
        unlisted,
        Deliver {
            message: deliver,
            clock_beat: deliver_clock_beat,
        },
    )
}

fn look(lister: &PortLister) -> MidiPorts {
    MidiPorts {
        inputs: lister.list_inputs(),
        outputs: lister.list_outputs(),
    }
}

/// `None` for Lumeton's own input.
fn port_name(input: &MidiInput) -> Option<&str> {
    match input {
        MidiInput::Port { name } => Some(name),
        MidiInput::Lumeton {} => None,
    }
}

/// A port with its listener, or why it did not open.
struct WantedPort {
    name: String,
    listener: Result<Listener, String>,
}

/// The inputs and controller outputs, as the engine thread knows them.
pub(crate) struct MidiInputs {
    found: MidiPorts,
    /// For Settings: Lumeton's own input first, then those of the computer.
    choices: Vec<MidiInput>,
    /// `None` on Windows.
    own: Option<Result<Listener, String>>,
    /// The ports that are needed and present, each once.
    wanted_ports: Vec<WantedPort>,
    /// Why the system gives no list of ports.
    unlisted: Option<String>,
    /// By the name of the input.
    led_outputs: Vec<(String, LedOutput)>,
    /// Why the LEDs of a controller could not be lit, by the name of its input. Tried again with
    /// the next look, not with every frame.
    led_errors: Vec<(String, String)>,
    /// A look came since the last try.
    led_retry_due: bool,
    /// When the gesture of each controller ends.
    quiet_at: Vec<(MidiInput, Instant)>,
    deliver: Deliver,
}

impl MidiInputs {
    fn new(found: MidiPorts, unlisted: Option<String>, deliver: Deliver) -> Self {
        let own = Listener::open_own(deliver.clone());
        if let Some(Err(reason)) = &own {
            host_log(
                Area::Midi,
                format_args!("Lumeton's own MIDI input could not be opened: {reason}"),
            );
        }
        let mut inputs = Self {
            found: MidiPorts::default(),
            choices: Vec::new(),
            own,
            wanted_ports: Vec::new(),
            unlisted,
            led_outputs: Vec::new(),
            led_errors: Vec::new(),
            led_retry_due: false,
            quiet_at: Vec::new(),
            deliver,
        };
        inputs.take_ports(found);
        inputs
    }

    /// As on a computer without MIDI.
    #[cfg(test)]
    pub(crate) fn without_devices() -> Self {
        Self {
            found: MidiPorts::default(),
            choices: Vec::new(),
            own: None,
            wanted_ports: Vec::new(),
            unlisted: None,
            led_outputs: Vec::new(),
            led_errors: Vec::new(),
            led_retry_due: false,
            quiet_at: Vec::new(),
            deliver: Deliver {
                message: Arc::new(|_, _| {}),
                clock_beat: Arc::new(|_, _| {}),
            },
        }
    }

    /// Takes a new look of the search thread.
    pub(crate) fn look_at(&mut self, ports: MidiPorts) {
        self.unlisted = None;
        self.led_retry_due = true;
        // A port that did not open is tried again with each look.
        self.wanted_ports.retain(|port| port.listener.is_ok());
        self.take_ports(ports);
    }

    fn take_ports(&mut self, found: MidiPorts) {
        let own = matches!(self.own, Some(Ok(_))).then_some(MidiInput::Lumeton {});
        self.choices = own
            .into_iter()
            .chain(found.inputs.iter().map(|port| MidiInput::Port {
                name: port.name.clone(),
            }))
            .collect();
        self.found = found;
    }

    /// Opens every port that is needed and closes the others, after every command and every look. A
    /// port that comes back under the same name is opened again.
    pub(crate) fn follow(
        &mut self,
        program_control: Option<&MidiInput>,
        daw: Option<&MidiInput>,
        controllers: &[ControllerAssignment],
    ) {
        let program_control = program_control.map(|input| (input, PROGRAM_CONTROL_PORT));
        let daw = daw.map(|input| (input, DAW_PORT));
        let controllers = controllers
            .iter()
            .map(|assigned| (&assigned.input, CONTROLLER_PORT));
        // With the name of Lumeton's side. The first role of an input names it.
        let mut wanted: Vec<(&str, &str)> = Vec::new();
        for (input, own_port) in program_control.into_iter().chain(daw).chain(controllers) {
            if let Some(name) = port_name(input)
                && !wanted.iter().any(|(known, _)| *known == name)
            {
                wanted.push((name, own_port));
            }
        }
        let found = &self.found.inputs;
        self.wanted_ports.retain(|known| {
            wanted.iter().any(|(name, _)| *name == known.name)
                && found.iter().any(|port| {
                    port.name == known.name
                        && known
                            .listener
                            .as_ref()
                            .map_or(true, |listener| listener.listens_to(&port.port))
                })
        });
        for (name, own_port) in wanted {
            if self.wanted_ports.iter().any(|known| known.name == name) {
                continue;
            }
            let Some(port) = self.found.inputs.iter().find(|port| port.name == name) else {
                continue;
            };
            let listener = Listener::open_port(port, own_port, self.deliver.clone());
            self.wanted_ports.push(WantedPort {
                name: name.to_owned(),
                listener,
            });
        }
    }

    /// For Settings.
    pub(crate) fn choices(&self) -> &[MidiInput] {
        &self.choices
    }

    pub(crate) fn listens_to(&self, input: &MidiInput) -> bool {
        matches!(self.status(Some(input)), MidiInputStatus::Listening { .. })
    }

    /// As `follow` left it.
    pub(crate) fn status(&self, wanted: Option<&MidiInput>) -> MidiInputStatus {
        match wanted {
            None => MidiInputStatus::Off,
            Some(MidiInput::Lumeton {}) => match &self.own {
                Some(Ok(listener)) => listener.status(),
                Some(Err(reason)) => MidiInputStatus::Error {
                    reason: reason.clone(),
                },
                None => MidiInputStatus::NotFound,
            },
            Some(MidiInput::Port { name }) => {
                let known = self.wanted_ports.iter().find(|port| port.name == *name);
                match known.map(|port| &port.listener) {
                    Some(Ok(listener)) => listener.status(),
                    Some(Err(reason)) => MidiInputStatus::Error {
                        reason: reason.clone(),
                    },
                    None => match &self.unlisted {
                        Some(reason) => MidiInputStatus::Error {
                            reason: reason.clone(),
                        },
                        None => MidiInputStatus::NotFound,
                    },
                }
            }
        }
    }

    pub(crate) fn controller_views(
        &self,
        controllers: &[ControllerAssignment],
    ) -> Vec<ControllerInputView> {
        controllers
            .iter()
            .map(|assigned| ControllerInputView {
                input: assigned.input.clone(),
                status: self.status(Some(&assigned.input)),
            })
            .collect()
    }

    /// Sends each controller its start message once, then the LEDs that changed. A failed output is
    /// opened again with the next look and then gets everything anew. Returns one Log line per
    /// controller and reason.
    pub(crate) fn answer_controllers(&mut self, controllers: &[ControllerFeedback]) -> Vec<String> {
        let answered = |name: &str| {
            controllers
                .iter()
                .find(|controller| port_name(controller.input) == Some(name))
        };
        let outputs = &self.found.outputs;
        let (kept, dropped): (Vec<_>, Vec<_>) = std::mem::take(&mut self.led_outputs)
            .into_iter()
            .partition(|(name, output)| {
                answered(name)
                    .zip(output_of_input(outputs, name))
                    .is_some_and(|(controller, port)| output.serves(&port.port, controller))
            });
        for (_, output) in dropped {
            output.let_go();
        }
        self.led_outputs = kept;
        self.led_errors.retain(|(name, _)| answered(name).is_some());
        let retry = std::mem::take(&mut self.led_retry_due);
        let mut lines = Vec::new();
        for controller in controllers {
            let Some(name) = port_name(controller.input) else {
                continue;
            };
            let failed_before = self.led_errors.iter().any(|(failed, _)| failed == name);
            if failed_before && !retry {
                continue;
            }
            let lit = match self.led_outputs.iter_mut().find(|(lit, _)| lit == name) {
                Some((_, output)) => output.light(&controller.leds),
                None => {
                    let Some(port) = output_of_input(&self.found.outputs, name) else {
                        continue;
                    };
                    LedOutput::open(port, controller).and_then(|mut output| {
                        let lit = output.light(&controller.leds);
                        self.led_outputs.push((name.to_owned(), output));
                        lit
                    })
                }
            };
            match lit {
                Ok(()) => self.led_errors.retain(|(failed, _)| failed != name),
                Err(reason) => {
                    self.led_outputs.retain(|(lit, _)| lit != name);
                    let changed = !self
                        .led_errors
                        .iter()
                        .any(|(failed, before)| failed == name && *before == reason);
                    if changed {
                        let line = format!("The LEDs of {name} cannot be lit: {reason}");
                        host_log(Area::Midi, &line);
                        lines.push(line);
                        self.led_errors.retain(|(failed, _)| failed != name);
                        self.led_errors.push((name.to_owned(), reason));
                    }
                }
            }
        }
        lines
    }

    /// The LEDs go out, and each controller returns to its own mode.
    pub(crate) fn let_go_of_outputs(&mut self) {
        for (_, output) in self.led_outputs.drain(..) {
            output.let_go();
        }
    }

    /// Starts the quiet time of the gesture anew.
    pub(crate) fn controller_fader_moved(&mut self, input: &MidiInput, now: Instant) {
        self.quiet_at.retain(|(moved, _)| moved != input);
        self.quiet_at
            .push((input.clone(), now + QUIET_ENDS_GESTURE));
    }

    pub(crate) fn next_quiet(&self) -> Option<Instant> {
        self.quiet_at.iter().map(|(_, at)| *at).min()
    }

    /// Each is named once.
    pub(crate) fn quiet_controllers(&mut self, now: Instant) -> Vec<MidiInput> {
        let (quiet, moving): (Vec<_>, Vec<_>) = std::mem::take(&mut self.quiet_at)
            .into_iter()
            .partition(|(_, at)| *at <= now);
        self.quiet_at = moving;
        quiet.into_iter().map(|(input, _)| input).collect()
    }
}
