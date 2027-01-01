use crate::dmx::UniverseNumber;
use crate::library::MovedLibraryEntry;
use crate::midi::{MidiChannel, MidiChannels, MidiInput};
use crate::persistence::{Document, DocumentFileError, read_document_file, write_document_file};
use crate::remote_key::RemoteKey;
use crate::value::Percent;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs;
use std::num::NonZeroU8;
use std::path::Path;
use ts_rs::TS;
use uuid::Uuid;

#[derive(Debug, thiserror::Error)]
pub enum PrefsError {
    #[error("Tick rate must be between {min} and {max}, not {0}.", min = Prefs::MIN_TICK_HZ, max = Prefs::MAX_TICK_HZ)]
    TickRate(f64),
    #[error("Light ahead must be between {min} and {max} ms, not {0}.", min = Prefs::MIN_LIGHT_AHEAD_MS, max = Prefs::MAX_LIGHT_AHEAD_MS)]
    LightAhead(i32),
    #[error("A DMX output has an empty serial number.")]
    EmptySerialNumber,
    #[error("DMX output {0} is listed twice.")]
    DmxOutputTwice(DmxOutput),
    #[error("USB interface {0} has two models.")]
    UsbConverterTwice(String),
    #[error("Say which one the USB interface {0} is before it gets a universe.")]
    UsbConverterWithoutModel(String),
    #[error("A MIDI input has an empty name.")]
    EmptyMidiInputName,
    #[error("MIDI input {0} has two controller profiles.")]
    ControllerTwice(MidiInput),
    #[error("The tempo can come from the MIDI clock only while the program control has an input.")]
    MidiClockWithoutInput,
    #[error("Lumeton could not make a code for remote access: {0}")]
    RemoteKey(#[from] getrandom::Error),
    #[error(transparent)]
    File(#[from] DocumentFileError),
}

/// One way out for the light. A USB interface is known by its serial number, because its port name
/// changes with the socket; an Art-Net node by its MAC address, because DHCP can change its IP
/// address.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum DmxOutput {
    /// Or a DMXking, which takes the same packets.
    EnttecDmxUsbPro { serial_number: String },
    /// Takes the packets of the Pro, but may not answer its questions.
    EnttecDmxis { serial_number: String },
    /// It reports only the name of its USB to serial converter. [`UsbConverter`] says which
    /// interface it is.
    UsbConverter { serial_number: String },
    /// The first model. It has no serial number, so all of them count as one output and send the
    /// same universe. Braces, because only a struct variant rejects fields it does not know.
    EuroliteUsbDmx512Pro {},
    /// As the Eurolite, without a serial number.
    ImgStagelineDmx1Usb {},
    /// A DMX output port of an Art-Net node, counted from 1 in the order the node reports them.
    ArtNetPort {
        mac_address: MacAddress,
        #[ts(type = "number")]
        port: NonZeroU8,
    },
}

impl DmxOutput {
    pub fn serial_number(&self) -> Option<&str> {
        match self {
            Self::EnttecDmxUsbPro { serial_number }
            | Self::EnttecDmxis { serial_number }
            | Self::UsbConverter { serial_number } => Some(serial_number),
            Self::EuroliteUsbDmx512Pro {}
            | Self::ImgStagelineDmx1Usb {}
            | Self::ArtNetPort { .. } => None,
        }
    }

    /// As far as the kind alone tells. `None` for Art-Net, where the node has a name of its own.
    pub fn usb_name(&self) -> Option<&'static str> {
        match self {
            Self::EnttecDmxUsbPro { .. } => Some("Enttec DMX USB Pro or DMXking"),
            Self::EnttecDmxis { .. } => Some("Enttec DMXIS"),
            Self::UsbConverter { .. } => Some("USB interface"),
            Self::EuroliteUsbDmx512Pro {} => Some("Eurolite USB-DMX512 PRO"),
            Self::ImgStagelineDmx1Usb {} => Some("IMG Stageline DMX-1USB"),
            Self::ArtNetPort { .. } => None,
        }
    }
}

impl std::fmt::Display for DmxOutput {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Self::ArtNetPort { mac_address, port } = self {
            return write!(formatter, "Art-Net node {mac_address} port {port}");
        }
        formatter.write_str(self.usb_name().unwrap_or_default())?;
        match self.serial_number() {
            Some(serial_number) => write!(formatter, " {serial_number}"),
            None => Ok(()),
        }
    }
}

/// The interfaces that report the same converter and nothing else, so only the user can tell them
/// apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum UsbConverterModel {
    /// Only the converter; Lumeton makes break and timing itself.
    EnttecOpenDmxUsb,
    /// Takes the packets of the Enttec DMX USB Pro. The Cable Interface of Eurolite does, too.
    EuroliteUsbDmx512ProMk2,
}

impl std::fmt::Display for UsbConverterModel {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::EnttecOpenDmxUsb => "Enttec Open DMX USB",
            Self::EuroliteUsbDmx512ProMk2 => "Eurolite USB-DMX512 PRO MK2",
        })
    }
}

/// What the user said a [`DmxOutput::UsbConverter`] is. It stays while the output is off.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UsbConverter {
    pub serial_number: String,
    pub model: UsbConverterModel,
}

/// A MAC address, written `00:1a:2b:3c:4d:5e`. Art-Net nodes that do not know theirs report all
/// zeros.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(try_from = "String", into = "String")]
#[ts(type = "string")]
pub struct MacAddress([u8; 6]);

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
#[error(
    "MAC address {0:?} is not six pairs of hex digits like 00:1a:2b:3c:4d:5e, other than all zeros."
)]
pub struct InvalidMacAddress(String);

impl MacAddress {
    /// `None` for all zeros.
    pub fn new(bytes: [u8; 6]) -> Option<Self> {
        (bytes != [0; 6]).then_some(Self(bytes))
    }
}

impl std::fmt::Display for MacAddress {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let [a, b, c, d, e, f] = self.0;
        write!(formatter, "{a:02x}:{b:02x}:{c:02x}:{d:02x}:{e:02x}:{f:02x}")
    }
}

impl TryFrom<String> for MacAddress {
    type Error = InvalidMacAddress;

    fn try_from(text: String) -> Result<Self, InvalidMacAddress> {
        let mut bytes = [0; 6];
        let mut pairs = text.split(':');
        for byte in &mut bytes {
            let pair = pairs.next().filter(|pair| pair.len() == 2);
            match pair.and_then(|pair| u8::from_str_radix(pair, 16).ok()) {
                Some(value) => *byte = value,
                None => return Err(InvalidMacAddress(text)),
            }
        }
        match pairs.next() {
            None => Self::new(bytes).ok_or(InvalidMacAddress(text)),
            Some(_) => Err(InvalidMacAddress(text)),
        }
    }
}

impl From<MacAddress> for String {
    fn from(mac_address: MacAddress) -> Self {
        mac_address.to_string()
    }
}

/// The universe an output carries. An output that is off has no assignment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct DmxOutputAssignment {
    pub output: DmxOutput,
    pub universe: UniverseNumber,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", try_from = "StoredPrefs")]
pub struct Prefs {
    tick_hz: f64,
    /// How many milliseconds ahead the light is computed, to make up for the way through tick,
    /// interface and lamp. Below zero the light comes later, for sound that is itself late.
    light_ahead_ms: i32,
    /// In the order they were switched on. Two outputs may carry the same universe.
    dmx_outputs: Vec<DmxOutputAssignment>,
    /// In the order the user chose their models.
    usb_converters: Vec<UsbConverter>,
    program_control: ProgramControl,
    /// The input whose notes hold pads. `None` is off.
    daw_input: Option<MidiInput>,
    tempo: TempoSource,
    /// In the order they were given a profile.
    controllers: Vec<ControllerAssignment>,
    /// Whether other devices may open the UI in a browser. While off, the host answers only this
    /// computer.
    remote_access: bool,
    /// Whether the user answered the tour. Until then it offers itself at the start.
    tour_seen: bool,
}

/// A MIDI input and the library profile it plays with. The program control and the DAW may use the
/// same input.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ControllerAssignment {
    pub input: MidiInput,
    pub profile_id: Uuid,
}

/// Starts programs from outside: a program change on `channels` of `input` starts its program,
/// Start and Stop drive the transport. The channels stay when the input is taken away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProgramControl {
    pub input: Option<MidiInput>,
    pub channels: MidiChannels,
}

impl Default for ProgramControl {
    /// Every channel, so it works whichever channel the sender uses.
    fn default() -> Self {
        Self {
            input: None,
            channels: MidiChannels::Omni {},
        }
    }
}

/// Where the tempo comes from. With `markers` everything runs on the tempo map of the program. With
/// `tap`, `midiClock` and `link` that tempo drives effects and perform while the arrangement and
/// its audio rest. The program itself never changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
pub enum TempoSource {
    #[default]
    Markers,
    Tap,
    MidiClock,
    Link,
}

impl fmt::Display for TempoSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Markers => "the markers",
            Self::Tap => "tap",
            Self::MidiClock => "the MIDI clock",
            Self::Link => "Link",
        })
    }
}

/// Prefs as stored, before they are checked.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct StoredPrefs {
    tick_hz: f64,
    light_ahead_ms: i32,
    dmx_outputs: Vec<DmxOutputAssignment>,
    /// The file may lack it; then no model was chosen yet.
    #[serde(default)]
    usb_converters: Vec<UsbConverter>,
    program_control: ProgramControl,
    daw_input: Option<MidiInput>,
    tempo: TempoSource,
    controllers: Vec<ControllerAssignment>,
    remote_access: bool,
    /// The file may lack it; the tour then offers itself.
    #[serde(default)]
    tour_seen: bool,
}

impl TryFrom<StoredPrefs> for Prefs {
    type Error = PrefsError;

    fn try_from(stored: StoredPrefs) -> Result<Self, PrefsError> {
        validate_tick_hz(stored.tick_hz)?;
        if !(Self::MIN_LIGHT_AHEAD_MS..=Self::MAX_LIGHT_AHEAD_MS).contains(&stored.light_ahead_ms) {
            return Err(PrefsError::LightAhead(stored.light_ahead_ms));
        }
        for (index, assignment) in stored.dmx_outputs.iter().enumerate() {
            if assignment.output.serial_number() == Some("") {
                return Err(PrefsError::EmptySerialNumber);
            }
            let listed_before = stored.dmx_outputs[..index]
                .iter()
                .any(|earlier| earlier.output == assignment.output);
            if listed_before {
                return Err(PrefsError::DmxOutputTwice(assignment.output.clone()));
            }
            if let DmxOutput::UsbConverter { serial_number } = &assignment.output
                && !(stored.usb_converters.iter())
                    .any(|converter| converter.serial_number == *serial_number)
            {
                return Err(PrefsError::UsbConverterWithoutModel(serial_number.clone()));
            }
        }
        for (index, converter) in stored.usb_converters.iter().enumerate() {
            let serial_number = &converter.serial_number;
            if serial_number.is_empty() {
                return Err(PrefsError::EmptySerialNumber);
            }
            let listed_before = stored.usb_converters[..index]
                .iter()
                .any(|earlier| earlier.serial_number == *serial_number);
            if listed_before {
                return Err(PrefsError::UsbConverterTwice(serial_number.clone()));
            }
        }
        let inputs = stored.program_control.input.iter().chain(&stored.daw_input);
        let mut inputs = inputs.chain(stored.controllers.iter().map(|assigned| &assigned.input));
        if inputs.any(|input| matches!(input, MidiInput::Port { name } if name.is_empty())) {
            return Err(PrefsError::EmptyMidiInputName);
        }
        for (index, assigned) in stored.controllers.iter().enumerate() {
            let listed_before = stored.controllers[..index]
                .iter()
                .any(|earlier| earlier.input == assigned.input);
            if listed_before {
                return Err(PrefsError::ControllerTwice(assigned.input.clone()));
            }
        }
        if stored.tempo == TempoSource::MidiClock && stored.program_control.input.is_none() {
            return Err(PrefsError::MidiClockWithoutInput);
        }
        Ok(Self {
            tick_hz: stored.tick_hz,
            light_ahead_ms: stored.light_ahead_ms,
            dmx_outputs: stored.dmx_outputs,
            usb_converters: stored.usb_converters,
            program_control: stored.program_control,
            daw_input: stored.daw_input,
            tempo: stored.tempo,
            controllers: stored.controllers,
            remote_access: stored.remote_access,
            tour_seen: stored.tour_seen,
        })
    }
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            tick_hz: Self::DEFAULT_TICK_HZ,
            light_ahead_ms: Self::DEFAULT_LIGHT_AHEAD_MS,
            dmx_outputs: Vec::new(),
            usb_converters: Vec::new(),
            program_control: ProgramControl::default(),
            daw_input: None,
            tempo: TempoSource::Markers,
            controllers: Vec::new(),
            remote_access: false,
            tour_seen: false,
        }
    }
}

/// The console as it was left on this computer. It belongs to no show and to no undo step.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ConsoleState {
    pub blackout: bool,
    pub audio_volume: Percent,
    pub audio_muted: bool,
    /// The client's lock against slips; the engine only remembers it.
    pub locked: bool,
}

impl Default for ConsoleState {
    fn default() -> Self {
        Self {
            blackout: false,
            audio_volume: Percent::ONE,
            audio_muted: false,
            locked: false,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PrefsFile {
    pub prefs: Prefs,
    pub console: ConsoleState,
    /// Beside the prefs and not in them, because every client reads and writes those. `None` while
    /// remote access is off, and when the file lacks it.
    #[serde(default)]
    pub remote_key: Option<RemoteKey>,
}

impl Document for PrefsFile {
    const FORMAT_VERSION: u64 = 1;
}

impl Prefs {
    pub(crate) const DEFAULT_TICK_HZ: f64 = 44.0;
    pub(crate) const MIN_TICK_HZ: f64 = 1.0;
    pub(crate) const MAX_TICK_HZ: f64 = 60.0;
    /// Half a tick, a DMX frame on the cable and a little for the interface.
    pub(crate) const DEFAULT_LIGHT_AHEAD_MS: i32 = 30;
    pub(crate) const MIN_LIGHT_AHEAD_MS: i32 = -300;
    pub(crate) const MAX_LIGHT_AHEAD_MS: i32 = 300;

    pub(crate) fn tick_hz(&self) -> f64 {
        self.tick_hz
    }

    pub(crate) fn light_ahead_ms(&self) -> i32 {
        self.light_ahead_ms
    }

    pub(crate) fn dmx_outputs(&self) -> &[DmxOutputAssignment] {
        &self.dmx_outputs
    }

    pub(crate) fn usb_converters(&self) -> &[UsbConverter] {
        &self.usb_converters
    }

    pub(crate) fn program_control(&self) -> &ProgramControl {
        &self.program_control
    }

    pub(crate) fn daw_input(&self) -> Option<&MidiInput> {
        self.daw_input.as_ref()
    }

    pub(crate) fn tempo(&self) -> TempoSource {
        self.tempo
    }

    pub(crate) fn controllers(&self) -> &[ControllerAssignment] {
        &self.controllers
    }

    /// The prefs without the controllers that use this profile, and the inputs of those
    /// controllers.
    pub(crate) fn without_profile(&self, profile_id: Uuid) -> (Self, Vec<MidiInput>) {
        let (freed, kept) = (self.controllers.iter().cloned())
            .partition::<Vec<_>, _>(|assigned| assigned.profile_id == profile_id);
        let prefs = Self {
            controllers: kept,
            ..self.clone()
        };
        (
            prefs,
            freed.into_iter().map(|assigned| assigned.input).collect(),
        )
    }

    /// The prefs with the new ids of renamed or moved profiles. `None` when no controller uses one
    /// of them.
    pub(crate) fn with_moved_profiles(&self, moved: &[MovedLibraryEntry]) -> Option<Self> {
        let mut prefs = self.clone();
        for assigned in &mut prefs.controllers {
            if let Some(entry) = moved.iter().find(|entry| entry.from == assigned.profile_id) {
                assigned.profile_id = entry.to;
            }
        }
        (prefs != *self).then_some(prefs)
    }

    pub(crate) fn remote_access(&self) -> bool {
        self.remote_access
    }

    pub(crate) fn with_remote_access(mut self, remote_access: bool) -> Self {
        self.remote_access = remote_access;
        self
    }

    #[cfg(test)]
    pub(crate) fn with_tick_hz(mut self, tick_hz: f64) -> Result<Self, PrefsError> {
        validate_tick_hz(tick_hz)?;
        self.tick_hz = tick_hz;
        Ok(self)
    }
}

/// What the prefs accept, published in the catalog for the UI.
#[derive(Clone, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrefsRules {
    pub min_tick_hz: f64,
    pub max_tick_hz: f64,
    pub default_tick_hz: f64,
    pub min_light_ahead_ms: i32,
    pub max_light_ahead_ms: i32,
    pub default_light_ahead_ms: i32,
    pub first_midi_channel: MidiChannel,
    pub last_midi_channel: MidiChannel,
}

impl PrefsRules {
    pub(crate) fn allowed() -> Self {
        Self {
            min_tick_hz: Prefs::MIN_TICK_HZ,
            max_tick_hz: Prefs::MAX_TICK_HZ,
            default_tick_hz: Prefs::DEFAULT_TICK_HZ,
            min_light_ahead_ms: Prefs::MIN_LIGHT_AHEAD_MS,
            max_light_ahead_ms: Prefs::MAX_LIGHT_AHEAD_MS,
            default_light_ahead_ms: Prefs::DEFAULT_LIGHT_AHEAD_MS,
            first_midi_channel: MidiChannel::FIRST,
            last_midi_channel: MidiChannel::LAST,
        }
    }
}

const PREFS_FILE: &str = "Prefs file";

/// `None` when there is no file.
pub fn read_file(path: &Path) -> Result<Option<PrefsFile>, PrefsError> {
    match read_document_file(PREFS_FILE, path) {
        Ok(file) => Ok(Some(file)),
        Err(error) if error.is_not_found() => Ok(None),
        Err(error) => Err(error.into()),
    }
}

/// Writes the prefs file and creates its folder if needed.
pub(crate) fn write_file(path: &Path, file: &PrefsFile) -> Result<(), PrefsError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|source| DocumentFileError::Write {
            what: PREFS_FILE,
            path: path.to_path_buf(),
            source,
        })?;
    }
    Ok(write_document_file(PREFS_FILE, path, file)?)
}

fn validate_tick_hz(tick_hz: f64) -> Result<(), PrefsError> {
    if !tick_hz.is_finite() || !(Prefs::MIN_TICK_HZ..=Prefs::MAX_TICK_HZ).contains(&tick_hz) {
        return Err(PrefsError::TickRate(tick_hz));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dmx::UniverseNumber;
    use crate::persistence::{from_json, read_document, write_document};
    use serde_json::json;

    #[test]
    fn a_missing_prefs_file_means_defaults_but_a_broken_one_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("prefs.json");
        assert!(read_file(&path).unwrap().is_none());
        fs::write(&path, "{").unwrap();
        let error = read_file(&path).unwrap_err().to_string();
        assert!(error.starts_with("Prefs file "), "{error}");
        assert!(error.contains("prefs.json is not valid"), "{error}");
    }

    #[test]
    fn a_prefs_file_without_the_console_is_rejected() {
        let error = read_document::<PrefsFile>(
            r#"{"formatVersion":1,"prefs":{"tickHz":44.0,"lightAheadMs":30,"dmxOutputs":[],"programControl":{"input":null,"channels":{"kind":"omni"}},"tempo":"markers","controllers":[],"remoteAccess":false}}"#,
        )
        .unwrap_err()
        .to_string();
        assert_eq!(error, "missing field `console`");
    }

    #[test]
    fn a_console_value_outside_its_range_is_rejected_with_its_place() {
        let error = read_document::<PrefsFile>(
            r#"{"formatVersion":1,"prefs":{"tickHz":44.0,"lightAheadMs":30,"dmxOutputs":[],"programControl":{"input":null,"channels":{"kind":"omni"}},"tempo":"markers","controllers":[],"remoteAccess":false},"console":{"blackout":false,"audioVolume":1.5,"audioMuted":false,"locked":false}}"#,
        )
        .unwrap_err()
        .to_string();
        assert_eq!(error, "console.audioVolume: the value is outside its range");
    }

    fn prefs_with_outputs(outputs: serde_json::Value) -> Result<Prefs, String> {
        from_json::<Prefs>(json!({
            "tickHz": 44.0,
            "lightAheadMs": 30,
            "dmxOutputs": outputs,
            "programControl": {"input": null, "channels": {"kind": "omni"}},
            "tempo": "markers",
            "controllers": [],
            "remoteAccess": false
        }))
        .map_err(|error| error.to_string())
    }

    #[test]
    fn a_dmx_output_needs_a_serial_number_a_universe_from_1_and_stands_once() {
        let pro = json!({"kind": "enttecDmxUsbPro", "serialNumber": "EN213456"});
        let prefs = prefs_with_outputs(json!([{"output": pro, "universe": 1}])).unwrap();
        assert_eq!(
            prefs.dmx_outputs(),
            [DmxOutputAssignment {
                output: DmxOutput::EnttecDmxUsbPro {
                    serial_number: "EN213456".into()
                },
                universe: UniverseNumber::FIRST,
            }]
        );
        assert_eq!(
            prefs_with_outputs(json!([{"output": pro, "universe": 0}])).unwrap_err(),
            "dmxOutputs[0].universe: Universe 0 is outside 1 to 65535."
        );
        assert_eq!(
            prefs_with_outputs(json!([
                {"output": pro, "universe": 1},
                {"output": pro, "universe": 2}
            ]))
            .unwrap_err(),
            "DMX output Enttec DMX USB Pro or DMXking EN213456 is listed twice."
        );
        assert_eq!(
            prefs_with_outputs(json!([
                {"output": {"kind": "enttecDmxUsbPro", "serialNumber": ""}, "universe": 1}
            ]))
            .unwrap_err(),
            "A DMX output has an empty serial number."
        );
        let img = json!({"kind": "imgStagelineDmx1Usb"});
        let with_img = prefs_with_outputs(json!([{"output": img, "universe": 2}])).unwrap();
        assert_eq!(
            with_img.dmx_outputs()[0].output,
            DmxOutput::ImgStagelineDmx1Usb {}
        );
        assert_eq!(
            with_img.dmx_outputs()[0].output.to_string(),
            "IMG Stageline DMX-1USB"
        );
        assert_eq!(
            prefs_with_outputs(json!([
                {"output": img, "universe": 1},
                {"output": img, "universe": 2}
            ]))
            .unwrap_err(),
            "DMX output IMG Stageline DMX-1USB is listed twice."
        );
        let with_serial_number = prefs_with_outputs(json!([
            {"output": {"kind": "imgStagelineDmx1Usb", "serialNumber": "x"}, "universe": 1}
        ]))
        .unwrap_err();
        assert!(
            with_serial_number.contains("serialNumber"),
            "{with_serial_number}"
        );
        let art_net = |mac_address: &str, port: u8| json!({"kind": "artNetPort", "macAddress": mac_address, "port": port});
        let with_node = prefs_with_outputs(json!([
            {"output": art_net("00:1A:2b:3c:4d:5e", 2), "universe": 3}
        ]))
        .unwrap();
        assert_eq!(
            with_node.dmx_outputs()[0].output.to_string(),
            "Art-Net node 00:1a:2b:3c:4d:5e port 2"
        );
        assert_eq!(
            serde_json::to_value(&with_node.dmx_outputs()[0].output).unwrap(),
            art_net("00:1a:2b:3c:4d:5e", 2)
        );
        for mac_address in [
            "00:00:00:00:00:00",
            "00:1a:2b:3c:4d",
            "00:1a:2b:3c:4d:5e:6f",
            "0:1a:2b:3c:4d:5e",
            "00:1a:2b:3c:4d:xx",
        ] {
            let error = prefs_with_outputs(json!([
                {"output": art_net(mac_address, 1), "universe": 1}
            ]))
            .unwrap_err();
            assert!(error.contains("is not six pairs of hex digits"), "{error}");
        }
        let port_zero = prefs_with_outputs(json!([
            {"output": art_net("00:1a:2b:3c:4d:5e", 0), "universe": 1}
        ]))
        .unwrap_err();
        assert!(port_zero.contains("nonzero"), "{port_zero}");
        let unknown = prefs_with_outputs(json!([
            {"output": {"kind": "sacn", "serialNumber": "x"}, "universe": 1}
        ]))
        .unwrap_err();
        assert!(unknown.contains("unknown variant `sacn`"), "{unknown}");
    }

    #[test]
    fn a_usb_converter_gets_a_universe_only_once_the_user_said_what_it_is() {
        let prefs = |converters: serde_json::Value, outputs: serde_json::Value| {
            let mut stored = serde_json::to_value(Prefs::default()).unwrap();
            stored["usbConverters"] = converters;
            stored["dmxOutputs"] = outputs;
            from_json::<Prefs>(stored).map_err(|error| error.to_string())
        };
        let mk2 = json!({"serialNumber": "AK069R3T", "model": "euroliteUsbDmx512ProMk2"});
        let on = json!([
            {"output": {"kind": "usbConverter", "serialNumber": "AK069R3T"}, "universe": 1}
        ]);
        // The choice stays while the output is off.
        assert!(prefs(json!([mk2]), json!([])).is_ok());
        assert!(prefs(json!([mk2]), on.clone()).is_ok());
        assert_eq!(
            prefs(json!([]), on).unwrap_err(),
            "Say which one the USB interface AK069R3T is before it gets a universe."
        );
        assert_eq!(
            prefs(json!([mk2, mk2]), json!([])).unwrap_err(),
            "USB interface AK069R3T has two models."
        );
    }

    #[test]
    fn a_profile_that_leaves_the_library_takes_its_controllers_along() {
        let profile = |number: u128| Uuid::from_u128(number);
        let prefs = from_json::<Prefs>(json!({
            "tickHz": 44.0,
            "lightAheadMs": 30,
            "dmxOutputs": [],
            "programControl": {"input": null, "channels": {"kind": "omni"}},
            "tempo": "markers",
            "controllers": [
                {"input": {"kind": "port", "name": "A"}, "profileId": profile(1)},
                {"input": {"kind": "port", "name": "B"}, "profileId": profile(2)},
                {"input": {"kind": "lumeton"}, "profileId": profile(1)}
            ],
            "remoteAccess": false
        }))
        .unwrap();
        let (kept, freed) = prefs.without_profile(profile(1));
        let port = |name: &str| MidiInput::Port { name: name.into() };
        assert_eq!(freed, [port("A"), MidiInput::Lumeton {}]);
        let left: Vec<&MidiInput> = kept.controllers().iter().map(|c| &c.input).collect();
        assert_eq!(left, [&port("B")]);
        assert_eq!(prefs.without_profile(profile(3)).0, prefs);
    }

    #[test]
    fn prefs_roundtrip_and_reject_bad_tick() {
        let file = PrefsFile {
            prefs: from_json::<Prefs>(json!({
                "tickHz": 30.0,
                "lightAheadMs": 30,
                "dmxOutputs": [{
                    "output": {"kind": "enttecDmxUsbPro", "serialNumber": "EN213456"},
                    "universe": 1
                }],
                "programControl": {
                    "input": {"kind": "port", "name": "loopMIDI Port"},
                    "channels": {"kind": "one", "channel": 3}
                },
                "tempo": "midiClock",
                "controllers": [{
                    "input": {"kind": "port", "name": "APC mini mk2"},
                    "profileId": "00000000-0000-0000-0000-0000000000c0"
                }],
                "remoteAccess": true
            }))
            .unwrap(),
            console: ConsoleState {
                blackout: true,
                audio_volume: Percent::from_percent(20.0),
                audio_muted: true,
                locked: true,
            },
            remote_key: Some(RemoteKey::random().unwrap()),
        };
        let text = write_document(&file).unwrap();
        assert_eq!(read_document::<PrefsFile>(&text).unwrap(), file);
        assert_eq!(
            Prefs::default().with_tick_hz(0.0).unwrap_err().to_string(),
            "Tick rate must be between 1 and 60, not 0."
        );
        let mut too_far_ahead = serde_json::to_value(Prefs::default()).unwrap();
        too_far_ahead["lightAheadMs"] = json!(301);
        let too_far_ahead: StoredPrefs = serde_json::from_value(too_far_ahead).unwrap();
        assert!(matches!(
            Prefs::try_from(too_far_ahead),
            Err(PrefsError::LightAhead(301))
        ));
    }

    #[test]
    fn midi_prefs_name_their_inputs_take_the_clock_from_the_program_control_and_one_profile_each() {
        let prefs = |input: Option<MidiInput>, tempo: TempoSource, controllers: Vec<MidiInput>| {
            Prefs::try_from(StoredPrefs {
                tick_hz: Prefs::DEFAULT_TICK_HZ,
                light_ahead_ms: Prefs::DEFAULT_LIGHT_AHEAD_MS,
                dmx_outputs: Vec::new(),
                usb_converters: Vec::new(),
                program_control: ProgramControl {
                    input,
                    channels: MidiChannels::Omni {},
                },
                daw_input: None,
                tempo,
                controllers: controllers
                    .into_iter()
                    .map(|input| ControllerAssignment {
                        input,
                        profile_id: Uuid::from_u128(1),
                    })
                    .collect(),
                remote_access: false,
                tour_seen: false,
            })
        };
        let port = |name: &str| MidiInput::Port { name: name.into() };
        assert!(prefs(None, TempoSource::Markers, Vec::new()).is_ok());
        assert!(
            prefs(
                Some(MidiInput::Lumeton {}),
                TempoSource::MidiClock,
                Vec::new()
            )
            .is_ok()
        );
        let both = vec![port("APC"), port("nanoKONTROL")];
        assert!(prefs(Some(port("APC")), TempoSource::Markers, both).is_ok());
        for (input, tempo, controllers, error) in [
            (
                Some(port("")),
                TempoSource::Markers,
                Vec::new(),
                PrefsError::EmptyMidiInputName,
            ),
            (
                None,
                TempoSource::Markers,
                vec![port("")],
                PrefsError::EmptyMidiInputName,
            ),
            (
                None,
                TempoSource::MidiClock,
                Vec::new(),
                PrefsError::MidiClockWithoutInput,
            ),
            (
                None,
                TempoSource::Markers,
                vec![port("APC"), port("APC")],
                PrefsError::ControllerTwice(port("APC")),
            ),
        ] {
            let rejected = prefs(input, tempo, controllers).unwrap_err();
            assert_eq!(
                std::mem::discriminant(&rejected),
                std::mem::discriminant(&error)
            );
        }
    }
}
