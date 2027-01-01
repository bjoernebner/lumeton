use super::listener::LUMETON;
use midir::{MidiIO, MidiInput, MidiInputPort, MidiOutput, MidiOutputPort};
use std::borrow::Cow;

/// A port with the name Settings shows. `P` is an input, or an output for the LEDs of a controller.
pub(super) struct FoundPort<P = MidiInputPort> {
    pub name: String,
    pub port: P,
}

/// Lists the ports without opening them. Of two ports with the same name only the first is listed,
/// because the name identifies a device.
pub(super) struct PortLister {
    inputs: MidiInput,
    outputs: MidiOutput,
    #[cfg(target_os = "linux")]
    names: alsa::Seq,
}

/// Every system gives both sides of a device the same name, except for its second and later ports on
/// Windows.
pub(super) fn output_of_input<'ports, P>(
    outputs: &'ports [FoundPort<P>],
    input: &str,
) -> Option<&'ports FoundPort<P>> {
    let name = if cfg!(windows) {
        windows_output_name(input)
    } else {
        Cow::Borrowed(input)
    };
    outputs.iter().find(|output| output.name == name)
}

/// The first port of a device has the plain name, a further one its number: `MIDIIN2 (LPX MIDI)`
/// and `MIDIOUT2 (LPX MIDI)`.
fn windows_output_name(input: &str) -> Cow<'_, str> {
    match input.strip_prefix("MIDIIN") {
        Some(port) if port.starts_with(|first: char| first.is_ascii_digit()) => {
            Cow::Owned(format!("MIDIOUT{port}"))
        }
        _ => Cow::Borrowed(input),
    }
}

impl PortLister {
    pub(super) fn open() -> Result<Self, String> {
        let inputs = MidiInput::new(LUMETON).map_err(|error| error.to_string())?;
        let outputs = MidiOutput::new(LUMETON).map_err(|error| error.to_string())?;
        #[cfg(target_os = "linux")]
        let names = alsa::Seq::open(None, None, false).map_err(|error| error.to_string())?;
        Ok(Self {
            inputs,
            outputs,
            #[cfg(target_os = "linux")]
            names,
        })
    }

    pub(super) fn list_inputs(&self) -> Vec<FoundPort> {
        self.list(&self.inputs, MidiInputPort::id)
    }

    pub(super) fn list_outputs(&self) -> Vec<FoundPort<MidiOutputPort>> {
        self.list(&self.outputs, MidiOutputPort::id)
    }

    fn list<S: MidiIO>(
        &self,
        system: &S,
        id_of: fn(&S::Port) -> String,
    ) -> Vec<FoundPort<S::Port>> {
        let mut found: Vec<FoundPort<S::Port>> = Vec::new();
        for port in system.ports() {
            // A port that goes away meanwhile has no name.
            let Some(name) = self.name_of(system, &port, id_of) else {
                continue;
            };
            if !found.iter().any(|listed| listed.name == name) {
                found.push(FoundPort { name, port });
            }
        }
        found
    }

    /// `midir` names an ALSA port `client:port 20:0`, so its real name (`Midi Through Port-0`) is
    /// read from ALSA. Lumeton's own ports are left out, because the one for the LEDs would look
    /// like an input.
    #[cfg(target_os = "linux")]
    fn name_of<S: MidiIO>(
        &self,
        _system: &S,
        port: &S::Port,
        id_of: fn(&S::Port) -> String,
    ) -> Option<String> {
        let address = alsa_address(&id_of(port))?;
        let client = self.names.get_any_client_info(address.client).ok()?;
        if client.get_name().ok()? == LUMETON {
            return None;
        }
        let info = self.names.get_any_port_info(address).ok()?;
        info.get_name().ok().map(str::to_string)
    }

    /// On macOS Lumeton's own input is never among these: it is listed as an output, the side other
    /// programs send to.
    #[cfg(not(target_os = "linux"))]
    fn name_of<S: MidiIO>(
        &self,
        system: &S,
        port: &S::Port,
        _id_of: fn(&S::Port) -> String,
    ) -> Option<String> {
        system.port_name(port).ok()
    }
}

/// From the id that `midir` gives, `client:port`.
#[cfg(target_os = "linux")]
fn alsa_address(id: &str) -> Option<alsa::seq::Addr> {
    let (client, port) = id.split_once(':')?;
    Some(alsa::seq::Addr {
        client: client.parse().ok()?,
        port: port.parse().ok()?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_further_port_of_a_device_has_an_output_name_of_its_own_under_windows() {
        for (input, output) in [
            ("MIDIIN2 (LPProMK3 MIDI)", "MIDIOUT2 (LPProMK3 MIDI)"),
            ("LPProMK3 MIDI", "LPProMK3 MIDI"),
            // A device whose own name starts like that is not renamed.
            ("MIDIIN Pads", "MIDIIN Pads"),
        ] {
            assert_eq!(windows_output_name(input), output);
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_alsa_address_comes_from_the_id_midir_gives_a_port() {
        let address = alsa_address("20:1").unwrap();
        assert_eq!((address.client, address.port), (20, 1));
        assert!(alsa_address("20").is_none());
        assert!(alsa_address("a:1").is_none());
    }
}
