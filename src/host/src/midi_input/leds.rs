use super::listener::LUMETON;
use super::ports::FoundPort;
use lumeton_engine::midi::MidiValue;
use lumeton_engine::midi::controller_profile::{ControllerControl, ModeMessage};
use lumeton_engine::session::{ControllerFeedback, ControllerLedState};
use midir::{MidiOutput, MidiOutputConnection, MidiOutputPort};
use uuid::Uuid;

/// The name of Lumeton's port for the LEDs of a controller.
const LEDS_PORT: &str = "Lumeton controller LEDs";

/// The output of a controller, for the start and end message of its profile and its LEDs. Runs on
/// the engine thread.
pub(super) struct LedOutput {
    port: MidiOutputPort,
    connection: MidiOutputConnection,
    profile_id: Uuid,
    /// Kept here, because the profile may be gone by the time it is needed.
    end_message: Option<ModeMessage>,
    /// What each LED was last sent, so only changes go out.
    sent: Vec<ControllerLedState>,
}

impl LedOutput {
    /// Sends the start message first, because a change of mode puts the LEDs out.
    pub(super) fn open(
        found: &FoundPort<MidiOutputPort>,
        controller: &ControllerFeedback,
    ) -> Result<Self, String> {
        let system = MidiOutput::new(LUMETON).map_err(|error| error.to_string())?;
        let mut connection = system
            .connect(&found.port, LEDS_PORT)
            .map_err(|error| error.to_string())?;
        if let Some(message) = controller.start_message {
            connection
                .send(message.bytes())
                .map_err(|error| error.to_string())?;
        }
        Ok(Self {
            port: found.port.clone(),
            connection,
            profile_id: controller.profile_id,
            end_message: controller.end_message.cloned(),
            sent: Vec::new(),
        })
    }

    /// False after the device or the profile changed; the controller then has to be started again.
    pub(super) fn serves(&self, port: &MidiOutputPort, controller: &ControllerFeedback) -> bool {
        self.port == *port && self.profile_id == controller.profile_id
    }

    /// Sends the LEDs that changed. One that is missing from `states` goes out.
    pub(super) fn light(&mut self, states: &[ControllerLedState]) -> Result<(), String> {
        for state in states {
            let last = self
                .sent
                .iter()
                .position(|sent| sent.address == state.address);
            if last.is_some_and(|index| self.sent[index].value == state.value) {
                continue;
            }
            self.send(state.address, state.value)?;
            match last {
                Some(index) => self.sent[index].value = state.value,
                None => self.sent.push(*state),
            }
        }
        let dropped: Vec<ControllerControl> = self
            .sent
            .iter()
            .filter(|sent| {
                sent.value != MidiValue::OFF
                    && !states.iter().any(|state| state.address == sent.address)
            })
            .map(|sent| sent.address)
            .collect();
        for address in dropped {
            self.send(address, MidiValue::OFF)?;
        }
        self.sent
            .retain(|sent| states.iter().any(|state| state.address == sent.address));
        Ok(())
    }

    /// Puts out every LED and then sends the end message, because the LED addresses only hold in
    /// the mode of the profile.
    pub(super) fn let_go(mut self) {
        let lit: Vec<ControllerControl> = self
            .sent
            .iter()
            .filter(|sent| sent.value != MidiValue::OFF)
            .map(|sent| sent.address)
            .collect();
        for address in lit {
            // A device that went away takes its LEDs with it.
            let _ = self.send(address, MidiValue::OFF);
        }
        if let Some(message) = &self.end_message {
            let _ = self.connection.send(message.bytes());
        }
    }

    fn send(&mut self, address: ControllerControl, value: MidiValue) -> Result<(), String> {
        self.connection
            .send(&address.led_message(value))
            .map_err(|error| error.to_string())
    }
}
