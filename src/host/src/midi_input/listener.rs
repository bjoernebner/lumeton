use super::ports::FoundPort;
use super::{DeliverClockBeat, DeliverMessage};
use lumeton_engine::midi::{MidiClockFollower, MidiInput, MidiMessage};
use lumeton_engine::protocol::MidiInputStatus;
use midir::{Ignore, MidiInputConnection, MidiInputPort};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Instant;

/// Lumeton's name in the MIDI system, also that of its own input.
pub(super) const LUMETON: &str = "Lumeton";

/// Other applications list this port as a destination beside `Lumeton`, so the name says what it
/// is for.
pub(super) const PROGRAM_CONTROL_PORT: &str = "Lumeton program control";

/// For a DAW whose input is not also the program control.
pub(super) const DAW_PORT: &str = "Lumeton DAW";

/// For a controller whose input has no other role.
pub(super) const CONTROLLER_PORT: &str = "Lumeton controller";

/// An open input. `midir` calls back on a thread of its own; dropping the listener ends it.
pub(super) struct Listener {
    /// `None` for Lumeton's own input.
    port: Option<MidiInputPort>,
    received: Arc<AtomicU32>,
    _connection: MidiInputConnection<()>,
}

impl Listener {
    /// `own_port` is the name of Lumeton's side of the connection.
    pub(super) fn open_port(
        found: &FoundPort,
        own_port: &str,
        deliver: Deliver,
    ) -> Result<Self, String> {
        let input = MidiInput::Port {
            name: found.name.clone(),
        };
        let received = Arc::new(AtomicU32::new(0));
        let callback = on_message(input, Arc::clone(&received), deliver);
        let connection = system_input()?
            .connect(&found.port, own_port, callback, ())
            .map_err(|error| error.to_string())?;
        Ok(Self {
            port: Some(found.port.clone()),
            received,
            _connection: connection,
        })
    }

    /// Opens the port `Lumeton`, which other applications can choose as their destination. It is
    /// open all the time, so they find it before it is used. Windows does not support this.
    #[cfg(unix)]
    pub(super) fn open_own(deliver: Deliver) -> Option<Result<Self, String>> {
        use midir::os::unix::VirtualInput;
        let input = MidiInput::Lumeton {};
        let received = Arc::new(AtomicU32::new(0));
        let callback = on_message(input, Arc::clone(&received), deliver);
        let opened = system_input().and_then(|system| {
            system
                .create_virtual(LUMETON, callback, ())
                .map_err(|error| error.to_string())
        });
        Some(opened.map(|connection| Self {
            port: None,
            received,
            _connection: connection,
        }))
    }

    #[cfg(not(unix))]
    pub(super) fn open_own(_deliver: Deliver) -> Option<Result<Self, String>> {
        None
    }

    pub(super) fn listens_to(&self, port: &MidiInputPort) -> bool {
        self.port.as_ref() == Some(port)
    }

    pub(super) fn status(&self) -> MidiInputStatus {
        MidiInputStatus::Listening {
            received: self.received.load(Ordering::Relaxed),
        }
    }
}

/// Time code quarter frames and timing ticks come many times a second, like the clock.
const TIME_CODE: u8 = 0xF1;
const TIMING_TICK: u8 = 0xF9;

/// Where an input sends its messages and clock beats.
#[derive(Clone)]
pub(super) struct Deliver {
    pub(super) message: DeliverMessage,
    pub(super) clock_beat: DeliverClockBeat,
}

/// Skips SysEx and active sensing.
fn system_input() -> Result<midir::MidiInput, String> {
    let mut system = midir::MidiInput::new(LUMETON).map_err(|error| error.to_string())?;
    system.ignore(Ignore::SysexAndActiveSense);
    Ok(system)
}

/// Counts every message but the clock for the lamp and passes on what the session acts on. The
/// clock ticks stay here and only whole beats go on, so the engine thread is not woken 50 times a
/// second, and each tick is timed as it arrives. Not on the frame thread, so allocating is fine.
fn on_message(
    input: MidiInput,
    received: Arc<AtomicU32>,
    deliver: Deliver,
) -> impl FnMut(u64, &[u8], &mut ()) + Send + 'static {
    let mut clock = MidiClockFollower::default();
    move |_timestamp, bytes, _| {
        let Some(message) = MidiMessage::parse(bytes) else {
            // Time code comes as steadily as the clock.
            if !matches!(bytes.first(), Some(&(TIME_CODE | TIMING_TICK))) {
                // The lamp only looks for a change, so wrapping around is fine.
                received.fetch_add(1, Ordering::Relaxed);
            }
            return;
        };
        match message {
            MidiMessage::Clock => {
                if let Some(beat) = clock.tick(Instant::now()) {
                    (deliver.clock_beat)(input.clone(), beat);
                }
                // The clock would keep the lamp lit and hide other messages.
                return;
            }
            MidiMessage::Start => clock.start(),
            MidiMessage::Continue => clock.go_on(),
            MidiMessage::Stop => clock.stop(),
            MidiMessage::SongPosition(position) => clock.go_to(position),
            MidiMessage::ProgramChange { .. }
            | MidiMessage::NoteOn { .. }
            | MidiMessage::NoteOff { .. }
            | MidiMessage::ControlChange { .. } => {}
        }
        received.fetch_add(1, Ordering::Relaxed);
        (deliver.message)(input.clone(), message);
    }
}
