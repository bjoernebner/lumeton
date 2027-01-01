use super::{ControllerInputView, MidiInputStatus};
use crate::dmx::UniverseNumber;
use crate::midi::MidiInput;
use crate::prefs::{DmxOutput, UsbConverterModel};
use serde::Serialize;
use std::net::Ipv4Addr;
use ts_rs::TS;

/// What the host knows about this computer and its devices. The engine touches no device and does
/// not see how long a frame took, so the host hands this in with every frame.
#[derive(Clone, Copy, Debug)]
pub struct HostDevices<'a> {
    pub audio_error: Option<&'a str>,
    pub dmx_outputs: &'a [DmxOutputView],
    pub unusable_dmx_devices: &'a [String],
    pub midi_inputs: &'a [MidiInput],
    pub program_control_input: &'a MidiInputStatus,
    pub daw_input: &'a MidiInputStatus,
    pub controller_inputs: &'a [ControllerInputView],
    pub engine_behind: Option<&'a str>,
}

impl Default for HostDevices<'_> {
    fn default() -> Self {
        static OFF: MidiInputStatus = MidiInputStatus::Off;
        Self {
            audio_error: None,
            dmx_outputs: &[],
            unusable_dmx_devices: &[],
            midi_inputs: &[],
            program_control_input: &OFF,
            daw_input: &OFF,
            controller_inputs: &[],
            engine_behind: None,
        }
    }
}

/// An output that is plugged in, or one the prefs give a universe while it is away.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct DmxOutputView {
    pub output: DmxOutput,
    /// `None` while the output is off.
    pub universe: Option<UniverseNumber>,
    pub status: DmxOutputStatus,
    /// What the user calls the interface, e.g. `DMXking ultraDMX MAX`. `None` for Art-Net.
    pub usb_name: Option<String>,
    /// `None` until the user said which one a `UsbConverter` is, and for every other output.
    pub converter_model: Option<UsbConverterModel>,
    /// The user has no access to the device until they allow it.
    pub usb_access_denied: bool,
    /// `None` for USB, and for a port that has not answered since the start.
    pub art_net: Option<ArtNetPortView>,
}

/// An Art-Net port as its node reports it in its `ArtPollReply`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct ArtNetPortView {
    /// The name the node gives the port, e.g. `Stage left`.
    pub port_name: String,
    /// The name of the node, e.g. `Enttec ODE Mk3`.
    pub node_name: String,
    #[ts(type = "string")]
    pub ip_address: Ipv4Addr,
    /// The 15-bit Port-Address the port listens on and Lumeton sends to.
    pub port_address: u16,
    /// The network interface of this computer that hears the node, e.g. `enp3s0`.
    pub network_interface: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(
    tag = "state",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum DmxOutputStatus {
    /// Lumeton never sends to an output by itself.
    Off,
    /// The rate is what the interface puts on the line.
    Sending {
        frames_per_second: f64,
    },
    /// The active stage has no such universe. The choice stays.
    NotOnThisStage,
    NotConnected,
    /// Lumeton keeps trying.
    Error {
        reason: String,
    },
}
