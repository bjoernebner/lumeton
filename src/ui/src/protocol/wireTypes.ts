// Generated from the engine's Rust types by `cargo test -p lumeton-engine`. Do not edit.

export const FORMAT_VERSION = 1;
export const EFFECT_PREVIEW_COLUMNS = 10;
export const MOTION_PREVIEW_COLUMNS = 4;

/**
 * The color of a group and its tracks: 12 hues, each readable as a clip with dark text.
 */
export type AccentColor = "red" | "orange" | "amber" | "yellow" | "lime" | "green" | "teal" | "cyan" | "blue" | "indigo" | "violet" | "pink";

export type Ack = { requestId: string, ok: boolean, error?: string, 
/**
 * A side effect for the status bar, e.g. how many clips went with a removed group.
 */
message?: string, 
/**
 * What the command left out and why, one line each for the Log.
 */
log: Array<string>, 
/**
 * The id of the entry that the command made in the library. It follows from the free file
 * name, so only the engine knows it.
 */
libraryEntryId?: string, };

/**
 * A clip as an edit asks for it.
 */
export type AddedClip = { clipId: string, place: ClipPlace, length: number, content: NewClipContent, };

export type AddressRange = { universe: UniverseNumber, first: DmxAddress, last: DmxAddress, };

/**
 * A clip in the arrangement. Without one the track is dark.
 */
export type ArrangedClip = { 
/**
 * In beats of the program.
 */
start: number, clip: Clip, };

/**
 * An Art-Net port as its node reports it in its `ArtPollReply`.
 */
export type ArtNetPortView = { 
/**
 * The name the node gives the port, e.g. `Stage left`.
 */
portName: string, 
/**
 * The name of the node, e.g. `Enttec ODE Mk3`.
 */
nodeName: string, ipAddress: string, 
/**
 * The 15-bit Port-Address the port listens on and Lumeton sends to.
 */
portAddress: number, 
/**
 * The network interface of this computer that hears the node, e.g. `enp3s0`.
 */
networkInterface: string, };

/**
 * A curve of a clip: its keys, sorted by beat, two on one beat where it jumps. There is always at
 * least one.
 */
export type Automation<T> = { keys: Array<AutomationKey<T>>, };

export type AutomationKey<T> = { beat: number, value: T, outSegment: Segment, };

/**
 * Where a number comes from. `column` and `row` split 0 to 1 into equal fields, with the light in
 * the middle of its field. `width`, `depth` and `height` run through the box of the zone from the
 * left, front and bottom.
 */
export type Axis = "column" | "row" | "width" | "depth" | "height";

/**
 * A rotation in degrees, as in MVR and GDTF: about the axes of the parent, first X, then Y, then
 * Z, each counterclockwise seen from the positive axis.
 */
export type AxisDegrees = { x: number, y: number, z: number, };

/**
 * Lengths in meters along the fixture's own axes: +X to the right, +Y upstage, +Z up while it
 * hangs unrotated.
 */
export type AxisLengths = { x: number, y: number, z: number, };

/**
 * The bank as the clients draw it.
 */
export type BankFrame = { 
/**
 * The first track, from 0.
 */
column: number, 
/**
 * The first perform row, from 0.
 */
row: number, columns: number, rows: number, };

/**
 * How a clip combines with the mix of the tracks below. The blends of the group and the clip and
 * the fade of the clip say how far the result moves toward it.
 */
export type BlendMode = "override" | "lighten" | "darken" | "screen" | "additive" | "relative";

/**
 * The blend modes per type of group, published in the catalog for the UI.
 */
export type BlendModeRules = { dim: Array<BlendMode>, color: Array<BlendMode>, motion: Array<BlendMode>, scene: Array<BlendMode>, generic: Array<BlendMode>, };

/**
 * Tempo in beats per minute. Fractional, because recorded songs rarely sit on a whole number.
 */
export type Bpm = number;

/**
 * A file of the user library that is not valid. It is listed, so the user can see it and throw it
 * away.
 */
export type BrokenLibraryFile = { kind: LibraryEntryKind, path: string, 
/**
 * The reason, with the path and the place in the file.
 */
message: string, };

/**
 * One thing a fixture can do: the part it sits in, and the channels and DMX values it writes.
 */
export type Capability = { id: string, 
/**
 * `None` for the fixture itself.
 */
partId?: string, } & ({ "kind": "dim" } & LevelPlay | { "kind": "onOff", ch: Channels, settings: Array<Setting>, } | { "kind": "virtualDimmer", } | { "kind": "colorMixer", colorSpace: ColorSpace, ranges: { [key in MixerColor]?: ChannelRange }, } | { "kind": "colorWheel", ch: Channels, settings: Array<Setting>, } | { "kind": "colorTemperature" } & LevelPlay | { "kind": "motion", pan?: MotionAxis, tilt?: MotionAxis, } | { "kind": "strobe" } & LevelPlay | { "kind": "gobo" } & LevelPlay | { "kind": "goboRotation" } & LevelPlay | { "kind": "prism" } & LevelPlay | { "kind": "focus" } & LevelPlay | { "kind": "zoom" } & LevelPlay | { "kind": "iris" } & LevelPlay | { "kind": "frost" } & LevelPlay | { "kind": "fog" } & LevelPlay | { "kind": "haze" } & LevelPlay | { "kind": "custom", name: string, range: ChannelRange, settings: Array<Setting>, });

/**
 * The color a setting shows. Hue and saturation are fractions of 1.
 */
export type CapabilityColor = { hue: Percent, saturation: Percent, };

/**
 * A capability of one fixture on a stage. Groups hold it by this id.
 */
export type CapabilityInstance = { id: string, 
/**
 * The capability in the fixture type.
 */
capabilityId: string, };

/**
 * What the engine offers and accepts, so the UI offers only that.
 */
export type Catalog = { valueRanges: ValueRanges, nodes: Array<PaletteNode>, place: PalettePlace, output: PaletteOutput, gradient: PaletteGradient, control: PaletteControl, fixtureType: FixtureTypeRules, program: ProgramRules, blendModes: BlendModeRules, show: ShowRules, prefs: PrefsRules, mixerKnobs: MixerKnobRules, };

/**
 * The DMX values a level runs over: `dmx_from` at 0 %, `dmx_to` at 100 %. For a channel that runs
 * backward `dmx_from` is the greater one.
 */
export type ChannelRange = { ch: Channels, dmxFrom: number, dmxTo: number, };

/**
 * The channels one address of a capability uses, counted from 1 as in a manual: coarse, plus fine
 * and micro for 16 and 24 bit, wherever the fixture has them (`3`, `3+4`, `3+4+5`).
 */
export type Channels = { coarse: number, fine?: number, micro?: number, };

/**
 * A stretch of light on a track: what it plays, with which values and how it mixes. Its time
 * counts from its own start, so a copy elsewhere plays the same. After the last key of a curve the
 * value holds.
 */
export type Clip = { id: string, 
/**
 * A new clip takes the name of its effect, or of its group on a Scene group. After that only
 * the user renames it.
 */
name: string, 
/**
 * In beats.
 */
length: number, 
/**
 * Where in its content the clip begins, in beats. Dragging the left edge moves this, so the
 * content stays in place. Below 0 the clip begins before its content.
 */
offset: number, 
/**
 * In beats from the start of the clip.
 */
fadeIn: number, 
/**
 * In beats before the end of the clip.
 */
fadeOut: number, blendMode: BlendMode, content: ClipContent, };

/**
 * An effect, or on the track of a Scene group one of its scenes.
 */
export type ClipContent = { "effect": ClipEffect } | { "scene": ClipScene };

export type ClipEffect = { effectId: string, 
/**
 * Must have the form of the effect. A new clip takes the start mode of the form.
 */
mode: Mode, 
/**
 * How strongly the clip covers the tracks below, scaled by the blend of its group and its
 * fades.
 */
blend: ParameterSetting<Percent>, 
/**
 * By the id of the parameter in the effect.
 */
parameters: { [key in string]: ClipParameter }, };

/**
 * The value of one parameter, by its unit. A color has two parameters, each a `percent`. Whether a
 * percent is a hue says the effect; the curve of a hue takes the shorter way around the circle.
 */
export type ClipParameter = { "kind": "percent" } & ParameterSetting<Percent> | { "kind": "milliseconds" } & ParameterSetting<Milliseconds> | { "kind": "step" } & ParameterSetting<Step> | { "kind": "noteValue" } & ParameterSetting<NoteValue>;

/**
 * A value of a clip that a console sets and a curve can drive.
 */
export type ClipParameterRef = "blend" | "scene" | { "parameter": string };

/**
 * A beat in the arrangement, or a perform row counted from the top.
 */
export type ClipPlace = { "start": number } | { "row": number };

/**
 * What a clip of a Scene group plays: one scene, or a curve that steps from scene to scene.
 */
export type ClipScene = { sceneId: ParameterSetting<string>, };

/**
 * A pad launched in Perform takes the track over from the arrangement.
 */
export type ClipSource = "arrangement" | "pad";

export type ColorSpace = "rgb" | "cmy";

/**
 * A message of the live console, e.g. `{"kind": "mute", "groupId": "...", "on": true}`. Variants
 * without data are written `Play {}`, because serde lets unknown fields through on unit variants.
 */
export type ConsoleMessage = { "kind": "masterDim", value: Percent, } | { "kind": "masterSpeed", value: Speed, } | { "kind": "masterHue", value: HueShift, } | { "kind": "blackout", on: boolean, } | { "kind": "blind", groupIds: Array<string>, } | { "kind": "mute", groupId: string, on: boolean, } | { "kind": "solo", groupId: string, on: boolean, } | { "kind": "speed", groupId: string, value: Speed, } | { "kind": "scale", groupId: string, value: Scale, } | { "kind": "blend", groupId: string, value: Percent, } | { "kind": "parameterValue", trackId: string, clipId: string, parameter: ClipParameterRef, value: FixedValue, } | { "kind": "parameterCurve", trackId: string, clipId: string, parameter: ClipParameterRef, on: boolean, } | { "kind": "performLaunch", trackId: string, row: number, flash: boolean, } | { "kind": "performRelease", trackId: string, row: number, } | { "kind": "performStop", trackId: string, } | { "kind": "performCueLaunch", row: number, flash: boolean, } | { "kind": "performCueRelease", row: number, } | { "kind": "performStopAll", } | { "kind": "bank", column: number, row: number, } | { "kind": "play", } | { "kind": "pause", } | { "kind": "stop", } | { "kind": "seek", beat: number, } | { "kind": "tapTempo", } | { "kind": "nudge", nudge: Nudge | null, } | { "kind": "tappedTempo", bpm: Bpm, } | { "kind": "headAim", fixtureId: string, angles: HeadAngles | null, } | { "kind": "highlight", fixtureIds: Array<string>, } | { "kind": "channelTest", tested: TestedChannel | null, } | { "kind": "fxChainFocus", instanceId: string | null, } | { "kind": "effectPreview", effect: EffectPreviewSource | null, } | { "kind": "audioVolume", value: Percent, } | { "kind": "audioMute", on: boolean, } | { "kind": "lock", on: boolean, } | { "kind": "gestureEnd", };

/**
 * In menu order.
 */
export type ControlKind = "level" | "motion" | "hue" | "color" | "temperature" | "step" | "beatCycle" | "timeCycle";

/**
 * A Control: its kind and its parameters, one for every kind but a color, which has hue and
 * saturation.
 */
export type ControlSettings = { kind: ControlKind, parameters: Array<Parameter>, };

/**
 * A MIDI input and the library profile it plays with. The program control and the DAW may use the
 * same input.
 */
export type ControllerAssignment = { input: MidiInput, profileId: string, };

export type ControllerInputView = { input: MidiInput, status: MidiInputStatus, };

/**
 * Which way a number runs over its axis. `centerOut` reads 0 in the middle and 1 at both ends, so
 * the effect runs outward to both sides; `edgesIn` is the reverse. The index folds the same way:
 * with an even count both middle lights share the first index.
 */
export type Direction = "forward" | "reverse" | "centerOut" | "edgesIn";

/**
 * A DMX channel of a universe, 1 to 512.
 */
export type DmxAddress = number;

/**
 * One way out for the light. A USB interface is known by its serial number, because its port name
 * changes with the socket; an Art-Net node by its MAC address, because DHCP can change its IP
 * address.
 */
export type DmxOutput = { "kind": "enttecDmxUsbPro", serialNumber: string, } | { "kind": "enttecDmxis", serialNumber: string, } | { "kind": "usbConverter", serialNumber: string, } | { "kind": "euroliteUsbDmx512Pro", } | { "kind": "imgStagelineDmx1Usb", } | { "kind": "artNetPort", macAddress: MacAddress, port: number, };

/**
 * The universe an output carries. An output that is off has no assignment.
 */
export type DmxOutputAssignment = { output: DmxOutput, universe: UniverseNumber, };

export type DmxOutputStatus = { "state": "off" } | { "state": "sending", framesPerSecond: number, } | { "state": "notOnThisStage" } | { "state": "notConnected" } | { "state": "error", reason: string, };

/**
 * An output that is plugged in, or one the prefs give a universe while it is away.
 */
export type DmxOutputView = { output: DmxOutput, 
/**
 * `None` while the output is off.
 */
universe: UniverseNumber | null, status: DmxOutputStatus, 
/**
 * What the user calls the interface, e.g. `DMXking ultraDMX MAX`. `None` for Art-Net.
 */
usbName: string | null, 
/**
 * `None` until the user said which one a `UsbConverter` is, and for every other output.
 */
converterModel: UsbConverterModel | null, 
/**
 * The user has no access to the device until they allow it.
 */
usbAccessDenied: boolean, 
/**
 * `None` for USB, and for a port that has not answered since the start.
 */
artNet: ArtNetPortView | null, };

/**
 * One raw DMX byte, as a stage assigns it to a scene of a Scene group.
 */
export type DmxValue = number;

export type EditorPosition = { x: number, y: number, };

/**
 * Files and messages carry the stored form.
 */
export type Effect = { id: string, name: string, description?: string, type: EffectType, nodes: Array<EffectNode>, 
/**
 * The pins of the Output by name. A missing pin keeps its default.
 */
output: { [key in string]: PinSource }, };

export type EffectEdit = { "removeNodes": Array<string> } | { "connectPins": { pin: PinAddress, wire: Wire, } } | { "disconnectPin": { pin: PinAddress, } } | { "setForm": { form: Form, } };

export type EffectNode = { id: string, type: string, 
/**
 * Every node but a Control and the Place has one.
 */
position?: EditorPosition, 
/**
 * A Control has its name in `control`.
 */
label?: string, 
/**
 * A Control must have it, no other node may.
 */
control?: ControlSettings, 
/**
 * The Place must have it, no other node may.
 */
place?: PlaceSettings, 
/**
 * Node types with randomness must have it, no other node may.
 */
seed?: Seed, 
/**
 * A Gradient must have them, no other node may.
 */
stops?: Array<GradientStop>, 
/**
 * A missing pin keeps the node's default.
 */
pins?: { [key in string]: PinSource }, };

/**
 * What each cell shows: brightness, color, the aim of a head, or a plain value. Null while no wire
 * reaches the Output.
 */
export type EffectPreviewCells = { "dim": Array<Percent | null> } | { "color": Array<LightColor | null> } | { "motion": Array<Motion | null> } | { "generic": Array<Percent | null> };

/**
 * An effect of the show, an effect of the library, or the effect of a clip in the clip's mode. The
 * preview follows edits of the show.
 */
export type EffectPreviewSource = { "show": string } | { "library": string } | { "clip": string };

/**
 * The cells in reading order, top row first, `columns` to a row.
 */
export type EffectPreviewView = { effect: EffectPreviewSource, form: Form, columns: number, cells: EffectPreviewCells, };

/**
 * What an effect drives, fixed when it is created. Its Output has the pins of this type.
 */
export type EffectType = "dim" | "color" | "motion" | "generic";

/**
 * The modes are sorted by their number of channels, then by name.
 */
export type FactoryDevice = { name: string, modes: Array<FactoryMode>, };

/**
 * The devices are sorted by name.
 */
export type FactoryManufacturer = { name: string, devices: Array<FactoryDevice>, };

/**
 * `id` is the id of the fixture type in the library.
 */
export type FactoryMode = { id: string, 
/**
 * The name of the type without its device: `25ch Mode 2`.
 */
name: string, 
/**
 * The number of DMX addresses.
 */
channelCount: number, };

/**
 * The fixture types are listed by manufacturer and device.
 */
export type FactoryTrees = { effects: LibraryTree, fixtureTypes: Array<FactoryManufacturer>, stages: LibraryTree, controllerProfiles: LibraryTree, };

export type FadeEdge = "in" | "out";

/**
 * A fixed value tagged with its unit: `{"percent": 0.4}`. A Scene clip takes the id of a scene as
 * `sceneId`.
 */
export type FixedValue = { "percent": Percent } | { "milliseconds": Milliseconds } | { "step": Step } | { "noteValue": NoteValue } | { "sceneId": string };

export type Fixture = { id: string, number: FixtureNumber, 
/**
 * A type of its stage. A fixture without one sends nothing.
 */
fixtureTypeId: string | null, startAddress: PatchAddress, 
/**
 * Position in meters, in the stage coordinates of MVR: +X to the right as the audience sees
 * it, +Y upstage, +Z up from the floor.
 */
x: number, y: number, z: number, 
/**
 * Mounting in degrees, as in MVR and GDTF: unrotated, the body hangs and its beam points
 * straight down. It turns about the stage axes first by X, then Y, then Z, each
 * counterclockwise seen from the positive axis.
 */
rotationXDeg: number, rotationYDeg: number, rotationZDeg: number, capabilityInstances: Array<CapabilityInstance>, };

/**
 * A fixture to copy and the id of the copy.
 */
export type FixtureCopy = { id: string, copyId: string, };

/**
 * A DMX mode the user can choose before an import.
 */
export type FixtureFileMode = { 
/**
 * An import names the mode by it.
 */
name: string, 
/**
 * The number of DMX addresses.
 */
channels: number, };

/**
 * The number a fixture is called by, unique on its stage. It is not the DMX address, so repatching
 * keeps it.
 */
export type FixtureNumber = number;

/**
 * A part of a fixture, e.g. a cell of an LED bar. `offset` runs from the center of the parent to
 * the center of the part, `rotation` is against the parent. A part has no size: the UI derives it
 * from the distance to its neighbours.
 */
export type FixturePart = { id: string, name: string, offset: AxisLengths, rotation: AxisDegrees, parts: Array<FixturePart>, };

export type FixturePatch = { fixtureId: string, 
/**
 * `None` when the fixture sends nothing.
 */
addresses: AddressRange | null, problem: PatchProblem | null, };

/**
 * How one fixture looks on the stage, read back from the outgoing bytes.
 */
export type FixturePreview = { fixtureId: string, 
/**
 * One per lamp, in the order of the type's part tree.
 */
lights: Array<LightPreview>, pan?: number, tilt?: number, };

/**
 * The file and DMX mode a fixture type was imported from. It holds only name and hash; the file
 * itself lies in the `SourceStore` of this computer. The type plays without it.
 */
export type FixtureSource = { format: SourceFormat, 
/**
 * Without a folder, e.g. `Robe_Robin_600.gdtf`.
 */
fileName: string, 
/**
 * The SHA-256 of the file in lowercase hex.
 */
fileHash: string, 
/**
 * The name of the DMX mode in the file, e.g. `Mode 2 Reduced RGBW Wash 16bit`.
 */
mode: string, };

/**
 * A kind of fixture in one DMX mode: its channels, its parts (e.g. the cells of an LED bar) and
 * its capabilities. Another mode of the same device is another type.
 */
export type FixtureType = { id: string, manufacturer: string, name: string, 
/**
 * `None` for a type built in Lumeton.
 */
source?: FixtureSource, parts: Array<FixturePart>, 
/**
 * What each channel sends while nothing plays it. The length is the number of DMX addresses
 * the fixture takes.
 */
defaults: Array<number>, capabilities: Array<Capability>, };

/**
 * Edits of a fixture type that follow rules of the engine, so every client gets the same result.
 * New capabilities move to the first channels that no capability writes, and the type grows when
 * none is free.
 */
export type FixtureTypeEdit = { "addCapabilities": Array<Capability> } | { "addMixerColor": { capabilityId: string, mixerColor: MixerColor, } } | { "duplicatePart": string } | { "removePart": string } | { "removeCapability": string };

/**
 * What the UI offers for a fixture type.
 */
export type FixtureTypeRules = { mixerColors: Array<MixerColor>, maxChannels: number, };

export type FixtureTypeWarning = { fixtureTypeId: string, problem: TypeProblem, 
/**
 * Whether the capability does not play because of it ([`TypeProblem::stops_play`]).
 */
stopsPlay: boolean, };

/**
 * How many numbers an effect reads per light.
 */
export type Form = "point" | "line" | "area";

/**
 * How strongly a track covers what lies below, factor by factor. `blend` is the product.
 */
export type FxChainBlend = { blend: Percent, fader: Percent, clipBlend: Percent, fade: Percent, 
/**
 * The fade that holds the clip back, if any.
 */
fadeEdge?: FadeEdge, };

export type FxChainChannel = { 
/**
 * The DMX address of its coarse byte.
 */
address: number, role: FxChainChannelRole, byte: number, };

/**
 * What a channel of the capability carries.
 */
export type FxChainChannelRole = { "kind": "level" } | { "kind": "mixerColor", mixerColor: MixerColor, } | { "kind": "wheel" } | { "kind": "pan" } | { "kind": "tilt" };

export type FxChainClip = { id: string, source: ClipSource, };

/**
 * The Dim that dims a color, with the level it sends.
 */
export type FxChainDim = { instanceId: string, level: Percent, };

/**
 * What holds bytes of the capability over the show.
 */
export type FxChainHold = "aiming" | "check" | "test";

/**
 * What an instance holds at one place of the chain, each value a fraction of 1. The color comes
 * without the Dim of its light.
 */
export type FxChainMix = { "kind": "empty" } | { "kind": "dim", dim: number, } | { "kind": "color", r: number, g: number, b: number, } | { "kind": "motion", pan: number, tilt: number, } | { "kind": "channel", value: number, };

export type FxChainOutputView = { 
/**
 * Read back from the outgoing bytes.
 */
mix: FxChainMix, 
/**
 * Empty for a virtual dimmer.
 */
channels: Array<FxChainChannel>, blackout: boolean, held?: FxChainHold, 
/**
 * The capability that has the bytes, if it is not the focused one. Among those that share a
 * channel the topmost layer wins.
 */
setBy?: string, 
/**
 * The Dim that dims the color, or the virtual dimmer of a color that wrote the channel last.
 */
dim?: FxChainDim, 
/**
 * On a Generic capability: the capability of the fixture that uses the outgoing value, e.g.
 * the strobe on a shutter channel.
 */
byteInstanceId?: string, };

export type FxChainSkip = "muted" | "notSoloed" | "notBlind" | "noClip" | "stopped" | "blendZero" | "maskZero";

/**
 * What one track does to the focused instance, or on a channel to one instance that writes it.
 */
export type FxChainTrack = { trackId: string, clip?: FxChainClip, 
/**
 * `None` while the track adds something.
 */
skipReason?: FxChainSkip, blend: FxChainBlend, mask: Percent, 
/**
 * Before the mask and the blend.
 */
played: FxChainMix, 
/**
 * After this track.
 */
mix: FxChainMix, };

export type FxChainView = { instanceId: string, 
/**
 * The value below every track: for Dim, Color and Motion the start value, for a Generic
 * capability what its address sends at rest.
 */
base: FxChainMix, 
/**
 * In the blind mix this Dim stands full, because no blind group holds it but one holds what it
 * lights.
 */
baseBlindFull: boolean, 
/**
 * Every track whose group holds the instance, in track order. On a Generic capability the
 * tracks of every instance that can write its address, instance by instance.
 */
tracks: Array<FxChainTrack>, 
/**
 * The value after `hue` and the Master Dim. Empty on a channel that only Generic capabilities
 * write.
 */
afterMaster: FxChainMix, output: FxChainOutputView, };

/**
 * The picture of a gobo: 64 by 64 pixels, 8 bit grayscale, white where light passes. It comes from
 * the file of a fixture type and goes to the UI as a PNG in base64, 2 to 3 kB each.
 */
export type GoboImage = string;

/**
 * The gobo in a beam. The stage draws its picture, or a built-in pattern by `place` if the file
 * has none.
 */
export type GoboPreview = { 
/**
 * Its place among the settings with an image, from 1.
 */
place: number, capabilityId: string, };

/**
 * One stop of a gradient. Position, hue and saturation are fractions of 1.
 */
export type GradientStop = { position: Percent, hue: Percent, saturation: Percent, };

/**
 * A named selection of capabilities of one type. It is a track in every program, and carries the
 * track's name, color and mixer strip.
 */
export type Group = { id: string, name: string, color: AccentColor, muted: boolean, soloed: boolean, holds: GroupHolds, content: GroupContent, };

/**
 * What one stage sets for a group: the cells of its grid, or the changes to its zone. A group
 * without any setting has no assignment.
 */
export type GroupAssignment = { "holds": "grid" } & GroupGrid | { "holds": "zone" } & ZoneGroupAssignment;

/**
 * The type of a group with the settings of that type.
 */
export type GroupContent = { "type": "dim", mix: GroupMix, } | { "type": "color", mix: GroupMix, } | { "type": "motion", motionMapping: MotionMapping, mix: GroupMix, } | { "type": "generic", mix: GroupMix, } | { "type": "scene", 
/**
 * In the order of the UI.
 */
scenes: Array<Scene>, };

/**
 * The grid of a group on one stage: `columns` × `rows` cells in reading order, each with a
 * capability instance or empty. Empty cells count, so an effect sees the same column and row
 * whatever is patched.
 */
export type GroupGrid = { groupId: string, columns: number, rows: number, cells: Array<string | null>, 
/**
 * Only on a motion group, and only when it turns something round.
 */
invert?: MotionInvert, 
/**
 * Only on a Scene group. Without an entry a capability sends nothing for a scene.
 */
sceneAssignments?: { [key in string]: { [key in string]: DmxValue } }, };

/**
 * How a group is filled.
 */
export type GroupHolds = { "kind": "grid", } | { "kind": "zone", 
/**
 * `None` for the zone `All`, the whole stage.
 */
zoneId: string | null, 
/**
 * How strongly the track comes through across the box; fully without one.
 */
mask?: Mask, };

/**
 * The strip of a group beside Mute and Solo, the same in every program. Scene groups have none,
 * because they set their DMX values as they are.
 */
export type GroupMix = { 
/**
 * How strongly the track covers the ones below.
 */
blend: Percent, speed: Speed, scale: Scale, };

export type GroupsOnStage = { stageId: string, 
/**
 * The whole stage.
 */
allBox: StageBox, 
/**
 * The groups with an empty grid, in group order, including those the stage leaves out.
 */
notSetUp: Array<string>, 
/**
 * In group order.
 */
zoneGroups: Array<ZoneGroupCapabilities>, 
/**
 * The zone `All` first, then the zones in their order.
 */
zones: Array<ZoneCapabilities>, };

/**
 * In degrees from home, as the head counts them, before any mounting.
 */
export type HeadAngles = { panDeg: number, tiltDeg: number, };

/**
 * What the axes of a group's clips refer to: its grid or the box of its zone.
 */
export type HoldsKind = "grid" | "zone";

/**
 * How far the master `hue` turns every color, as a fraction of a turn from -0.5 to +0.5.
 */
export type HueShift = number;

export type LevelPlay = { range: ChannelRange, settings: Array<Setting>, };

export type LibraryEntry = { id: string, name: string, } & ({ "kind": "effect", type: EffectType, form: Form, 
/**
 * Empty when nobody wrote one.
 */
description: string, } | { "kind": "fixtureType", manufacturer: string, 
/**
 * The number of DMX addresses of a fixture.
 */
channelCount: number, } | { "kind": "stage", fixtureCount: number, universes: StageUniverses, } | { "kind": "controllerProfile", });

export type LibraryEntryKind = "effect" | "fixtureType" | "stage" | "controllerProfile";

/**
 * Folders hold only entries, no other folders.
 */
export type LibraryFolder = { name: string, entries: Array<LibraryEntry>, };

/**
 * The folder for the entries of a kind. It may be gone, for example with a stick that was pulled
 * out.
 */
export type LibraryKindFolder = { kind: LibraryEntryKind, path: string, found: boolean, };

/**
 * Folders first, then the entries of the top level, both by name.
 */
export type LibraryTree = { folders: Array<LibraryFolder>, entries: Array<LibraryEntry>, };

export type LibraryTrees = { effects: LibraryTree, fixtureTypes: LibraryTree, stages: LibraryTree, controllerProfiles: LibraryTree, };

/**
 * Each from 0 to 1.
 */
export type LightColor = { r: number, g: number, b: number, };

/**
 * One lamp on the stage. A field is missing when the lamp has no such capability or its channel
 * holds a value outside the range.
 */
export type LightPreview = { 
/**
 * With every Dim and Color that acts on it.
 */
color: LightColor, 
/**
 * 0 is narrow, 1 is wide.
 */
zoom?: number, 
/**
 * Missing while the wheel is open.
 */
gobo?: GoboPreview, 
/**
 * 0 is clear.
 */
frost?: number, 
/**
 * 0 is closed.
 */
iris?: number, prism: boolean, 
/**
 * 0 is slow. Missing while the light does not blink.
 */
strobe?: number, };

/**
 * What the blind groups alone would send through the master, ignoring Mute, Solo and Blackout.
 * Nothing of it goes out.
 */
export type LiveBlind = { previews: Array<FixturePreview>, 
/**
 * Null while no instance has the focus.
 */
fxChain: FxChainView | null, };

export type LiveGroupMixer = { groupId: string, 
/**
 * How strongly the track covers the ones below.
 */
blend: Percent, speed: Speed, scale: Scale, };

export type LiveMessage = { 
/**
 * The program beat of the arrangement. With a tempo from outside it runs at that tempo.
 */
beat: number, 
/**
 * The beat that the pads, their effects and the metronome follow: that of the program, or of a
 * tempo from outside.
 */
tempoBeat: number, 
/**
 * Where `beat` lies by the tempos of the program.
 */
seconds: number, 
/**
 * True while the transport runs. With Link `beat` may still wait for the 1.
 */
playing: boolean, 
/**
 * The tempo comes from outside, so the audio of the program and the tempos of its markers
 * rest.
 */
audioRests: boolean, 
/**
 * While playing, a seek waits for the next beat. This is where it lands.
 */
jumpBeat: number | null, 
/**
 * The tempo Lumeton plays at: that of the program at the playhead, or that of tap or the MIDI
 * clock.
 */
bpm: Bpm, meterNumerator: MeterNumerator, meterDenominator: MeterDenominator, 
/**
 * How far `tempo_beat` is into its bar, for the metronome lamps. A tempo from outside counts
 * its bars in the meter at the playhead, until the playhead passes a marker that begins a bar
 * in the program. In 7/8 the beats of the second bar lie on 3.5, 4.5 and so on.
 */
beatInBar: number, 
/**
 * The console of this computer, kept in its prefs and not in the show.
 */
blackout: boolean, audioVolume: Percent, audioMuted: boolean, locked: boolean, 
/**
 * The blend and every parameter of the clip each track plays now.
 */
parameters: Array<ParameterSample>, 
/**
 * Tracks that play or wait for a perform clip. The others follow the arrangement.
 */
performs: Array<TrackPerformView>, 
/**
 * The stage previews, read back from the outgoing bytes.
 */
previews: Array<FixturePreview>, 
/**
 * The previews as they would be without Blackout; null while it is off.
 */
showPreviews: Array<FixturePreview> | null, tickHz: number, 
/**
 * In the order they appeared, so none moves in the list.
 */
dmxOutputs: Array<DmxOutputView>, 
/**
 * One sentence for each USB DMX interface that cannot be used.
 */
unusableDmxDevices: Array<string>, 
/**
 * Lumeton's own input first (not on Windows), then those of the system in its order, each name
 * once.
 */
midiInputs: Array<MidiInput>, programControlInput: MidiInputStatus, dawInput: MidiInputStatus, 
/**
 * In the order of the prefs, including inputs that are away.
 */
controllerInputs: Array<ControllerInputView>, 
/**
 * The block of tracks and rows the controllers play; null while no controller with pads or
 * columns is connected.
 */
bank: BankFrame | null, 
/**
 * The mixer as it stands now, including a gesture that is still running.
 */
mixer: LiveMixer, audioError: string | null, 
/**
 * Why the light comes too late; null while the engine keeps up with the tick rate.
 */
engineBehind: string | null, fxChain: FxChainView | null, 
/**
 * In the order they were named. Live state, empty after a show loads.
 */
blindGroupIds: Array<string>, 
/**
 * Null while no group is blind.
 */
blind: LiveBlind | null, 
/**
 * The previewed effect, never on DMX.
 */
effectPreview: EffectPreviewView | null, };

/**
 * The live mixer, including values that a running gesture has not stored in the show yet.
 */
export type LiveMixer = { master: MixerMaster, 
/**
 * By group id, ascending.
 */
groups: Array<LiveGroupMixer>, };

/**
 * A MAC address, written `00:1a:2b:3c:4d:5e`. Art-Net nodes that do not know theirs report all
 * zeros.
 */
export type MacAddress = string;

/**
 * A place in the program. Its name, tempo and meter each hold until the next marker that sets the
 * same thing; it sets at least one of them. After a tempo change clips stay on their beats and the
 * audio on its seconds. A meter always starts a new bar, even if that cuts the bar before it
 * short.
 */
export type Marker = { id: string, beat: number, name?: string, bpm?: Bpm, meter?: Meter, };

/**
 * How strongly the track of a zone group comes through across the box of its zone: a soft falloff
 * along one axis.
 */
export type Mask = { axis: ZoneAxis, shape: MaskShape, 
/**
 * Full where it was nothing, and the other way round.
 */
reverse: boolean, };

export type MaskShape = "linear" | "mirrored";

/**
 * A meter lays the bar grid and never moves anything in time.
 */
export type Meter = { numerator: MeterNumerator, denominator: MeterDenominator, };

export type MeterDenominator = number;

export type MeterNumerator = number;

/**
 * A MIDI channel as shown to users, 1 to 16; on the cable it is 0 to 15.
 */
export type MidiChannel = number;

/**
 * The channels an input is heard on. Real-time messages such as Start carry no channel and always
 * get through.
 */
export type MidiChannels = { "kind": "omni", } | { "kind": "one", channel: MidiChannel, };

/**
 * A MIDI input, known by its name, because the system numbers the ports anew each time they
 * appear. `lumeton` is the virtual input that Lumeton opens itself, except on Windows.
 */
export type MidiInput = { "kind": "lumeton", } | { "kind": "port", name: string, };

/**
 * The state of the MIDI input of the program control, the DAW or a controller.
 */
export type MidiInputStatus = { "state": "off" } | { "state": "listening", received: number, } | { "state": "notFound" } | { "state": "error", reason: string, };

export type Milliseconds = number;

export type MissingPin = { effectId: string, pin: PinAddress, };

export type MixerColor = "red" | "green" | "blue" | "cyan" | "magenta" | "yellow" | "amber" | "lime" | "indigo" | "blueGreen" | "pink" | "white" | "warmWhite" | "coldWhite";

/**
 * What the mixer knobs take, published in the catalog for the UI.
 */
export type MixerKnobRules = { 
/**
 * Slowest first.
 */
speedSteps: Array<Speed>, maxScale: number, 
/**
 * In either direction, as a fraction of a turn.
 */
maxHueShift: number, };

/**
 * The master strip, one per show.
 */
export type MixerMaster = { masterDim: Percent, 
/**
 * A factor on the `speed` of every track (`Speed::with_master`).
 */
speed: Speed, 
/**
 * Scenes and Generic keep their values, because they are DMX values and not colors.
 */
hue: HueShift, };

/**
 * The axes of a clip, stored with the `form` they are for.
 */
export type Mode = { "form": "point", } | { "form": "line", x: ModeAxis, } | { "form": "area", x: ModeAxis, y: ModeAxis, 
/**
 * Whether `x` and `y` share one scale, so a ring stays round. The longer side then runs 0
 * to 1 and the shorter one is centered.
 */
linked: boolean, };

export type ModeAxis = { axis: Axis, direction: Direction, };

/**
 * Pan and tilt, each 0 to 1 for -180 to +180 degrees, so 0.5/0.5 is home. In `realDegrees` they
 * point in the room as an unrotated, hanging head would; in `fullTravel` they span the travel of
 * each head.
 */
export type Motion = { pan: Percent, tilt: Percent, };

/**
 * One axis of a Motion: where it writes, and the angles at the start and the end of its range, 0
 * degrees being home. Both angles or none; without them the head stays in home.
 */
export type MotionAxis = { range: ChannelRange, fromDeg?: number, toDeg?: number, };

/**
 * What a motion group turns round on one stage. It adapts the show to a venue whose heads hang
 * differently, so it is part of the show setup. Each motion mapping has its own switches.
 */
export type MotionInvert = { 
/**
 * Only with `fullTravel`.
 */
pan: boolean, 
/**
 * Only with `fullTravel`.
 */
tilt: boolean, 
/**
 * Only with `realDegrees`: mirrors the direction in the room at the horizontal, so left, right,
 * front and back stay.
 */
upDown: boolean, };

/**
 * How the motion of an effect maps onto the travel of each head.
 */
export type MotionMapping = "realDegrees" | "fullTravel";

/**
 * An entry whose file was renamed or moved, and with that its id.
 */
export type MovedLibraryEntry = { from: string, to: string, };

/**
 * `{"effect": id}`, or on the track of a Scene group `{"scene": {}}`.
 */
export type NewClipContent = { "effect": string } | { "scene": Record<symbol, never> };

/**
 * A new fixture, hanging unrotated at `place`. `fixture_type_id` names a type of the stage or of
 * the library; a library type is copied onto the stage.
 */
export type NewFixture = { stageId: string, fixtureTypeId: string, startAddress: NewFixtureAddress, place: StagePoint, fixtureId: string, };

export type NewFixtureAddress = { "kind": "at", address: PatchAddress, } | { "kind": "afterLast", universe: UniverseNumber, };

/**
 * In the order of the palette.
 */
export type NodeCategory = "space" | "wave" | "math" | "color";

/**
 * A length as a reduced fraction of a whole note, e.g. 1/4 is one beat.
 */
export type NoteValue = { numerator: number, denominator: number, };

/**
 * The keys beside `tap`.
 */
export type Nudge = "back" | "ahead";

export type OutsideTempoChange = { "kind": "follows", bpm: number, } | { "kind": "stopped", bpm: number, } | { "kind": "outsideRange", sourceBpm: number, bpm: number, };

/**
 * What became of the MIDI clock or the Link session that leads the tempo, for the Log. `bpm` is the
 * tempo Lumeton plays at now.
 */
export type OutsideTempoEvent = { source: OutsideTempoSource, change: OutsideTempoChange, };

export type OutsideTempoSource = { "kind": "midiClock", input: MidiInput, } | { "kind": "link", };

export type PaletteAxis = { axis: Axis, source: HoldsKind, 
/**
 * The axis in its place when the group changes between grid and zone.
 */
counterpart: Axis, description: string, };

/**
 * The Control. It has parameters instead of pins, so it is not among the node types. `kinds` is in
 * menu order.
 */
export type PaletteControl = { description: string, kinds: Array<PaletteControlKind>, 
/**
 * The most parameters the Controls of an effect may have together.
 */
maxParameters: number, };

/**
 * One kind of Control: the parameters a new one takes and what it gives the graph.
 */
export type PaletteControlKind = { kind: ControlKind, 
/**
 * The name as shown (`Beat Cycle`).
 */
label: string, description: string, parameters: Array<PaletteParameter>, results: Array<PaletteResult>, };

export type PaletteDirection = { direction: Direction, label: string, description: string, };

export type PaletteForm = { form: Form, results: Array<PaletteResult>, };

export type PaletteGradient = { minStops: number, maxStops: number, };

export type PaletteNode = { type: string, label: string, category: NodeCategory, description: string, pins: Array<PalettePin>, results: Array<PaletteResult>, 
/**
 * The Seed a new node starts with, for node types with randomness.
 */
seed?: Seed, 
/**
 * The stops a new Gradient starts with.
 */
stops?: Array<GradientStop>, };

/**
 * The Output. Every effect has exactly one, so it is not among the nodes to add.
 */
export type PaletteOutput = { description: string, types: Array<PaletteOutputPins>, };

export type PaletteOutputPins = { type: EffectType, pins: Array<PalettePin>, };

export type PaletteParameter = { name: string, default: PinValue, };

/**
 * A pin as the UI sees it. Without `assign`, its default, it only takes a wire. `hue` marks a
 * percent that the UI shows as a color and in degrees.
 */
export type PalettePin = { name: string, label: string, kind: ValueKind, hue: boolean, assign?: PinValue, };

/**
 * The Place. Every effect has exactly one, so it is not among the nodes to add. Its form decides
 * its results.
 */
export type PalettePlace = { type: string, description: string, forms: Array<PaletteForm>, 
/**
 * In menu order.
 */
axes: Array<PaletteAxis>, 
/**
 * In menu order.
 */
directions: Array<PaletteDirection>, };

/**
 * One result of a node, of a Control or of the Place.
 */
export type PaletteResult = { name: string, label: string, kind: ValueKind, 
/**
 * The percent is a hue, one turn from 0 to 1.
 */
hue: boolean, };

/**
 * Clip parameters go by this id.
 */
export type Parameter = { id: string, name: string, default: PinValue, };

/**
 * A parameter of the clip a track plays now, as one number: a percent as a fraction of 1, a note
 * value in beats (`1` for 1/4), a scene by its index in the group.
 */
export type ParameterSample = { trackId: string, clipId: string, parameter: ClipParameterRef, value: number, };

/**
 * A curve counts from the content start of the clip.
 */
export type ParameterSetting<T> = { "value": T } | { "curve": Automation<T> };

/**
 * The universe and first address of a fixture, written `2.101`.
 */
export type PatchAddress = { universe: UniverseNumber, address: DmxAddress, };

export type PatchProblem = { "kind": "noFixtureType" } | { "kind": "noChannels" } | { "kind": "pastUniverseEnd", lastAddress: number, } | { "kind": "overlap", firstAddress: DmxAddress, fixtureIds: Array<string>, };

/**
 * A fraction of 1: a level, a saturation, a position, a hue or a temperature. Percent and degrees
 * exist only in the UI.
 */
export type Percent = number;

/**
 * A clip in a perform row, launched by hand. The play mode belongs to the row, so a copy in the
 * arrangement has none.
 */
export type PerformClip = { play: PlayMode, clip: Clip, };

export type PerformWaiting = { "kind": "launch", row: number, } | { "kind": "stop" };

/**
 * A pin of a node or of the Output: `{"node": {"nodeId": …, "pin": "rate"}}` or `{"output":
 * {"pin": "hue"}}`.
 */
export type PinAddress = { "node": { nodeId: string, pin: string, } } | { "output": { pin: string, } };

/**
 * Exactly one source per pin: `{"assign": …}` or `{"wire": …}`.
 */
export type PinSource = { "assign": PinValue } | { "wire": Wire };

/**
 * A fixed pin value or Control default, tagged with its unit: `{"percent": 0.5}` for a half. A
 * light index only travels on wires and a Seed is a node setting, so neither has a form here.
 */
export type PinValue = { "percent": Percent } | { "noteValue": NoteValue } | { "step": Step } | { "milliseconds": Milliseconds };

export type PlaceSettings = { form: Form, };

/**
 * What happens when a launched clip ends.
 */
export type PlayMode = "once" | "loop" | "next" | "previous";

export type Prefs = { tickHz: number, 
/**
 * How many milliseconds ahead the light is computed, to make up for the way through tick,
 * interface and lamp. Below zero the light comes later, for sound that is itself late.
 */
lightAheadMs: number, 
/**
 * In the order they were switched on. Two outputs may carry the same universe.
 */
dmxOutputs: Array<DmxOutputAssignment>, 
/**
 * In the order the user chose their models.
 */
usbConverters: Array<UsbConverter>, programControl: ProgramControl, 
/**
 * The input whose notes hold pads. `None` is off.
 */
dawInput: MidiInput | null, tempo: TempoSource, 
/**
 * In the order they were given a profile.
 */
controllers: Array<ControllerAssignment>, 
/**
 * Whether other devices may open the UI in a browser. While off, the host answers only this
 * computer.
 */
remoteAccess: boolean, 
/**
 * Whether the user answered the tour. Until then it offers itself at the start.
 */
tourSeen: boolean, };

/**
 * What the prefs accept, published in the catalog for the UI.
 */
export type PrefsRules = { minTickHz: number, maxTickHz: number, defaultTickHz: number, minLightAheadMs: number, maxLightAheadMs: number, defaultLightAheadMs: number, firstMidiChannel: MidiChannel, lastMidiChannel: MidiChannel, };

export type Program = { id: string, name: string, 
/**
 * At most one per beat, in the order given. The one at beat 0 is the start marker, which
 * always sets tempo and meter.
 */
markers: Array<Marker>, 
/**
 * One per group, in the order of the groups.
 */
tracks: Array<Track>, audioPath: string | null, audioOffsetMs: number, 
/**
 * One per perform row from the top, `null` for a row without a name. The list ends with a
 * name.
 */
cueNames: Array<string | null>, };

/**
 * Starts programs from outside: a program change on `channels` of `input` starts its program,
 * Start and Stop drive the transport. The channels stay when the input is taken away.
 */
export type ProgramControl = { input: MidiInput | null, channels: MidiChannels, };

export type ProgramControlAction = { "kind": "programChange", midiProgram: number, programId: string, } | { "kind": "noProgramForMidiProgram", midiProgram: number, programCount: number, } | { "kind": "programNotStarted", midiProgram: number, reason: string, } | { "kind": "start", programId: string, } | { "kind": "continue", programId: string, bar: number, } | { "kind": "stop", };

/**
 * What the program control did with a message, for the Log. Only a program change has a
 * `channel`.
 */
export type ProgramControlEvent = { input: MidiInput, channel: MidiChannel | null, action: ProgramControlAction, };

/**
 * What a program accepts, published in the catalog for the UI.
 */
export type ProgramRules = { minBpm: number, maxBpm: number, minMeterNumerator: number, maxMeterNumerator: number, meterDenominators: Array<number>, maxTracks: number, maxPerformRows: number, };

/**
 * Six digits, 000000 to 999999.
 */
export type RemoteCode = string;

export type RemovalBlock = { 
/**
 * A program, stage, effect, fixture type, scene or zone. A fixture can always go.
 */
id: string, reason: RemovalReason, };

export type RemovalReason = { "kind": "lastProgram" } | { "kind": "lastStage" } | { "kind": "playedInClips", clipIds: Array<string>, } | { "kind": "usedInFixtures", fixtureIds: Array<string>, } | { "kind": "heldByGroups", groupIds: Array<string>, };

/**
 * How far the lights of a track stand from the middle of each axis: 0 puts all of them in the
 * middle, 1 changes nothing, above 1 a place past an end is mirrored there.
 */
export type Scale = number;

/**
 * Two scenes may have the same name.
 */
export type Scene = { id: string, name: string, };

export type Seed = number;

export type Segment = "linear" | "hold" | "curve";

/**
 * A message to the clients; `type` names it on the wire.
 */
export type ServerMessage = { "type": "ack" } & Ack | { "type": "error", message: string, 
/**
 * Whether all clients get it, so that only one of them writes it into their common Log.
 */
toEveryone: boolean, } | { "type": "catalog" } & Catalog | { "type": "show" } & ShowMessage | { "type": "library", requestId?: string, factory: FactoryTrees, user: LibraryTrees, brokenFiles: Array<BrokenLibraryFile>, fileErrors: Array<string>, userFolders: Array<LibraryKindFolder>, moved: Array<MovedLibraryEntry>, } | { "type": "libraryEffect", requestId: string, effect: Effect, } | { "type": "libraryFixtureType", requestId: string, fixtureType: FixtureType, 
/**
 * `None` for a type that was not imported.
 */
sourceFile: SourceFileState | null, 
/**
 * As in [`ShowMessage`].
 */
factoryGobos: { [key in string]: GoboImage }, } | { "type": "libraryStage", requestId: string, stage: Stage, } | { "type": "fixtureTypeSourceOffers", requestId: string, offers: Array<SourceOffer>, 
/**
 * Whether the file is on this computer. Without it nothing is offered.
 */
present: boolean, 
/**
 * One line for each offer the type cannot take.
 */
log: Array<string>, } | { "type": "fixtureTypeFileModes", requestId: string, modes: Array<FixtureFileMode>, 
/**
 * One line for each mode Lumeton cannot show, with the reason.
 */
log: Array<string>, } | { "type": "live" } & LiveMessage | { "type": "programControl" } & ProgramControlEvent | { "type": "outsideTempo" } & OutsideTempoEvent | { "type": "audio", path: string | null, durationSeconds: number | null, peaks: Array<number>, };

/**
 * A command that is no edit of the show. `op` names it on the wire, `body` carries its fields.
 */
export type SessionCommand = { "op": "show.new", "body": Record<symbol, never> } | { "op": "show.open", "body": { path: string, } } | { "op": "show.openDemo", "body": Record<symbol, never> } | { "op": "show.save", "body": Record<symbol, never> } | { "op": "show.saveAs", "body": { path: string, } } | { "op": "session.undo", "body": Record<symbol, never> } | { "op": "session.redo", "body": Record<symbol, never> } | { "op": "session.setActiveProgram", "body": { programId: string, } } | { "op": "session.setActiveStage", "body": { stageId: string, } } | { "op": "session.setTempoAtPlayhead", "body": { bpm: Bpm, } } | { "op": "session.setMeterAtPlayhead", "body": Meter } | { "op": "library.list", "body": Record<symbol, never> } | { "op": "library.read", "body": { kind: LibraryEntryKind, id: string, } } | { "op": "library.importEffect", "body": { id: string, copyId: string, } } | { "op": "library.importFixtureType", "body": { stageId: string, id: string, copyId: string, } } | { "op": "library.importStage", "body": { id: string, copyId: string, } } | { "op": "library.exportEffect", "body": { id: string, } } | { "op": "library.exportFixtureType", "body": { id: string, } } | { "op": "library.exportStage", "body": { id: string, } } | { "op": "library.importFile", "body": { kind: LibraryEntryKind, path: string, mode?: string, } } | { "op": "library.exportToFile", "body": { kind: LibraryEntryKind, id: string, path: string, } } | { "op": "library.rename", "body": { kind: LibraryEntryKind, id: string, name: string, } } | { "op": "library.delete", "body": { kind: LibraryEntryKind, id: string, } } | { "op": "library.deleteBrokenFile", "body": { kind: LibraryEntryKind, path: string, } } | { "op": "library.createFolder", "body": { kind: LibraryEntryKind, name: string, } } | { "op": "library.renameFolder", "body": { kind: LibraryEntryKind, folder: string, name: string, } } | { "op": "library.unpackFolder", "body": { kind: LibraryEntryKind, folder: string, } } | { "op": "library.deleteFolder", "body": { kind: LibraryEntryKind, folder: string, } } | { "op": "library.moveEntries", "body": { kind: LibraryEntryKind, ids: Array<string>, folder: string | null, } } | { "op": "prefs.put", "body": Prefs } | { "op": "dmxOutput.allowUsbAccess", "body": Record<symbol, never> } | { "op": "dmxOutput.lookForArtNet", "body": { looking: boolean, } } | { "op": "effect.importFile", "body": { path: string, copyId: string, } } | { "op": "effect.exportToFile", "body": { id: string, path: string, } } | { "op": "fixtureType.readSourceOffers", "body": { fixtureTypeId: string, } } | { "op": "fixtureType.addFromSource", "body": { fixtureTypeId: string, offers: Array<number>, } } | { "op": "fixtureType.readFileModes", "body": { path: string, } } | { "op": "fixtureType.importFile", "body": { stageId: string, path: string, mode?: string, copyId: string, } } | { "op": "fixtureType.exportToFile", "body": { id: string, path: string, } } | { "op": "fixture.patch", "body": NewFixture } | { "op": "stage.importFile", "body": { path: string, copyId: string, } } | { "op": "stage.exportToFile", "body": { id: string, path: string, } };

export type SessionState = { path: string | null, dirty: boolean, activeProgramId: string, activeStageId: string, beat: number, playing: boolean, prefs: Prefs, 
/**
 * What a device in the network types to get in; null while remote access is off. Every client
 * may show it, because one on another device had to know it to connect.
 */
remoteCode: RemoteCode | null, };

/**
 * One named stretch of DMX values, as the manual of a fixture lists them, e.g. a position of a
 * color wheel. It lies on the address of its capability and may say what the fixture shows there.
 */
export type Setting = { name: string, 
/**
 * Inclusive, in the resolution of the address.
 */
dmxFrom: number, dmxTo: number, 
/**
 * The color the setting puts into the beam.
 */
color?: CapabilityColor, 
/**
 * The picture the setting puts into the beam, by its name in the source file (GDTF
 * `MediaFileName`), or in the factory library for a type without such a file. Without a picture
 * of this name the stage draws a built-in pattern.
 */
image?: string, 
/**
 * The light is dark here, e.g. a closed shutter. A setting of a color wheel is dark or has a
 * color.
 */
dark?: boolean, };

export type Show = { id: string, programs: Array<Program>, effects: Array<Effect>, 
/**
 * Every group but the Scene groups. Their order is the order of the tracks, the first at the
 * bottom.
 */
groups: Array<Group>, 
/**
 * The Scene groups are the top tracks. They have a list of their own, so they can never mix
 * with the others.
 */
sceneGroups: Array<Group>, 
/**
 * The zone `All` is not among them.
 */
zones: Array<Zone>, stages: Array<Stage>, master: MixerMaster, };

/**
 * One change of the show: a whole object, or an edit whose consequences the engine works out. `op`
 * names it on the wire, `body` carries its fields.
 */
export type ShowEdit = { "op": "effect.put", "body": Effect } | { "op": "effect.edit", "body": { effectId: string, edit: EffectEdit, } } | { "op": "effect.remove", "body": { id: string, } } | { "op": "program.put", "body": Program } | { "op": "clip.add", "body": { trackId: string, clip: AddedClip, } } | { "op": "clip.addScene", "body": { trackId: string, clipId: string, sceneId: string, } } | { "op": "clip.setContent", "body": { trackId: string, clipId: string, content: NewClipContent, } } | { "op": "clip.place", "body": { trackId: string, placed: ArrangedClip, } } | { "op": "program.move", "body": { id: string, index: number, } } | { "op": "program.remove", "body": { id: string, } } | { "op": "fixtureType.put", "body": { stageId: string, fixtureType: FixtureType, } } | { "op": "fixtureType.edit", "body": { fixtureTypeId: string, edit: FixtureTypeEdit, } } | { "op": "fixtureType.duplicate", "body": { id: string, copyId: string, } } | { "op": "fixtureType.remove", "body": { id: string, } } | { "op": "stage.put", "body": Stage } | { "op": "stage.duplicate", "body": { id: string, copyId: string, } } | { "op": "stage.remove", "body": { id: string, } } | { "op": "stage.add", "body": Stage } | { "op": "fixture.setType", "body": { fixtureId: string, fixtureTypeId: string, } } | { "op": "fixture.duplicate", "body": { copies: Array<FixtureCopy>, } } | { "op": "fixture.remove", "body": { ids: Array<string>, } } | { "op": "group.put", "body": Group } | { "op": "group.addWithClip", "body": { group: Group, programId: string, clip: AddedClip, } } | { "op": "group.move", "body": { id: string, index: number, } } | { "op": "group.place", "body": { stageId: string, groupId: string, cell: number, instanceIds: Array<string>, } } | { "op": "group.resize", "body": { stageId: string, groupId: string, columns: number, rows: number, } } | { "op": "group.remove", "body": { id: string, } } | { "op": "zone.put", "body": Zone } | { "op": "zone.add", "body": { zone: Zone, groupId: string | null, stageId: string, around: Array<ZoneBoxItem>, } } | { "op": "zone.grow", "body": { zoneId: string, stageId: string, around: Array<ZoneBoxItem>, } } | { "op": "zone.remove", "body": { id: string, } };

export type ShowMessage = { show: Show, 
/**
 * Pins without which an effect gives no light: outputs without a wire and inputs that need
 * one.
 */
missingPins: Array<MissingPin>, 
/**
 * Where each fixture sits in its universe, and what keeps it from sending as patched.
 */
fixturePatches: Array<FixturePatch>, 
/**
 * What keeps a capability from playing, or plays differently than expected.
 */
fixtureTypeWarnings: Array<FixtureTypeWarning>, 
/**
 * The files the fixture types come from, each once.
 */
sourceFiles: Array<SourceFileState>, 
/**
 * How many capabilities a type can still take from its source file, by the id of the type. A
 * type is missing here when its file is not on this computer.
 */
sourceOfferCounts: { [key in string]: number }, 
/**
 * The gobo pictures of the types without a source file, by the name in the gobo setting.
 */
factoryGobos: { [key in string]: GoboImage }, 
/**
 * In the order of the show. They play without sound.
 */
programsWithoutAudioFile: Array<string>, removalBlocks: Array<RemovalBlock>, 
/**
 * The box, the members and the capabilities of each group on every stage.
 */
groupsOnStages: Array<GroupsOnStage>, 
/**
 * The tempo map of every program, by program id. Each segment names the beat, second and bar
 * where it begins, so a client never adds up tempo changes itself.
 */
tempoMaps: { [key in string]: Array<TempoMapSegment> }, session: SessionState, };

/**
 * What a show accepts, published in the catalog for the UI.
 */
export type ShowRules = { minStageSize: number, firstAddress: DmxAddress, lastAddress: DmxAddress, firstFixtureNumber: FixtureNumber, lastFixtureNumber: FixtureNumber, maxGroupCells: number, };

/**
 * What the show sets for a stage: where its zones lie and what each group holds there.
 */
export type ShowSetup = { 
/**
 * A zone without a box is the whole stage.
 */
zoneBoxes: Array<ZoneBox>, 
/**
 * Only for groups this stage sets something for.
 */
groupAssignments: Array<GroupAssignment>, 
/**
 * Groups the user does not need on this stage. They give no warning while they are not set up.
 */
groupsLeftOut: Array<string>, };

export type SourceFileState = { 
/**
 * The hash a type names the file by (`FixtureSource.fileHash`).
 */
fileHash: string, 
/**
 * Whether the file is on this computer. The types play without it.
 */
present: boolean, 
/**
 * The gobo pictures by their name in the file. A gobo without one is drawn with a built-in
 * pattern.
 */
goboImages: { [key in string]: GoboImage }, };

export type SourceFormat = "gdtf" | "ofl" | "qlcPlus" | "lightkey";

/**
 * A capability the user can add from the source file, on the channels of the file and in the
 * matching part of the type.
 */
export type SourceOffer = { 
/**
 * The place among everything the file offers for the mode, as `fixtureType.addFromSource`
 * takes it.
 */
index: number, capability: Capability, };

/**
 * How fast the effects of a track run against the program. Stored as the factor, `0.5` for half
 * speed.
 */
export type Speed = number;

/**
 * A venue with everything that hangs there. The show setup is how this show uses it.
 */
export type Stage = { id: string, name: string, width: StageSize, depth: StageSize, height: StageSize, universes: StageUniverses, 
/**
 * Used by the fixtures of this stage only.
 */
fixtureTypes: Array<FixtureType>, fixtures: Array<Fixture>, showSetup: ShowSetup, };

/**
 * In meters, parallel to the stage axes.
 */
export type StageBox = { from: StagePoint, to: StagePoint, };

/**
 * In meters, in the stage coordinates of MVR: `x` to the right as the audience sees it, `y`
 * upstage, both from the stage center, `z` up from the floor.
 */
export type StagePoint = { x: number, y: number, z: number, };

/**
 * The width, depth or height in meters.
 */
export type StageSize = number;

/**
 * The universes of a stage: ascending, each once, at least one. Venues leave gaps (1 and 7), so
 * this is a list and not a count.
 */
export type StageUniverses = Array<number>;

/**
 * A whole number: counted cycles, or how many lights a chase lights at once. A stored one is 0 or
 * more. Counted cycles are below 0 in the part of a clip that lies before the start of its content.
 */
export type Step = number;

/**
 * A stretch of a program with one tempo and one meter, from one marker that sets either to the
 * next. A marker with a meter may cut its last bar short.
 */
export type TempoMapSegment = { 
/**
 * In beats.
 */
beat: number, 
/**
 * The program second of `beat`.
 */
seconds: number, 
/**
 * The number of the bar that holds `beat`, from 1.
 */
bar: number, 
/**
 * The beat at which that bar starts. It lies before `beat` when a tempo changes inside a bar.
 */
barBeat: number, bpm: Bpm, meterNumerator: MeterNumerator, meterDenominator: MeterDenominator, };

/**
 * Where the tempo comes from. With `markers` everything runs on the tempo map of the program. With
 * `tap`, `midiClock` and `link` that tempo drives effects and perform while the arrangement and
 * its audio rest. The program itself never changes.
 */
export type TempoSource = "markers" | "tap" | "midiClock" | "link";

/**
 * One channel of a fixture type at a value, to see what the real fixtures do with it.
 */
export type TestedChannel = { fixtureTypeId: string, 
/**
 * Counted from 1.
 */
channel: number, value: number, };

/**
 * A group in one program. Name, color, mask and the mixer strip belong to the group.
 */
export type Track = { id: string, groupId: string, 
/**
 * Sorted by start, without overlap.
 */
arrangementClips: Array<ArrangedClip>, 
/**
 * From top to bottom, `null` for an empty row. The list ends with a clip.
 */
performClips: Array<PerformClip | null>, };

/**
 * What a track's perform rows do now. A track without an entry follows the arrangement.
 */
export type TrackPerformView = { trackId: string, row: number | null, 
/**
 * The row that goes on underneath a held flash.
 */
coveredRow: number | null, 
/**
 * In beats.
 */
clipBeat: number | null, waiting: PerformWaiting | null, };

/**
 * Without a capability the warning is about the type.
 */
export type TypeProblem = { "kind": "channelShared", capabilityId: string, otherId: string, channel: number, } | { "kind": "channelTwice", capabilityId: string, channel: number, } | { "kind": "channelBeyondType", capabilityId: string, channel: number, } | { "kind": "settingsOverlap", capabilityId: string, dmxFrom: number, dmxTo: number, } | { "kind": "settingBackward", capabilityId: string, index: number, } | { "kind": "onOffWithoutBoth", capabilityId: string, } | { "kind": "virtualDimmerWithoutColor", capabilityId: string, } | { "kind": "wheelWithoutColors", capabilityId: string, } | { "kind": "colorWithoutDim", capabilityId: string, };

/**
 * One universe of a stage, counted from 1.
 */
export type UniverseNumber = number;

/**
 * What the user said a [`DmxOutput::UsbConverter`] is. It stays while the output is off.
 */
export type UsbConverter = { serialNumber: string, model: UsbConverterModel, };

/**
 * The interfaces that report the same converter and nothing else, so only the user can tell them
 * apart.
 */
export type UsbConverterModel = "enttecOpenDmxUsb" | "euroliteUsbDmx512ProMk2";

export type ValueKind = "percent" | "noteValue" | "step" | "milliseconds" | "seed" | "lightIndex";

/**
 * The inclusive range a user can enter. `unit` is printed after the number (`40 ms`) where it
 * needs one.
 */
export type ValueRange = { min: number, max: number, integral: boolean, unit: string | null, };

/**
 * The range of every value kind a user can enter, published in the catalog for the UI. For a note
 * value it is the range of numerator and denominator. A LightIndex only travels on wires, so it
 * has none.
 */
export type ValueRanges = { percent: ValueRange, noteValue: ValueRange, step: ValueRange, milliseconds: ValueRange, seed: ValueRange, };

/**
 * A connection to the result `result` of node `node`.
 */
export type Wire = { node: string, result: string, };

/**
 * A named region. Each stage has its own box for it ([`ZoneBox`]). The zone `All`, the whole
 * stage, always exists and is not stored.
 */
export type Zone = { id: string, name: string, };

/**
 * `width` from the audience's left to right, `depth` from front to back, `height` from the bottom
 * up.
 */
export type ZoneAxis = "width" | "depth" | "height";

/**
 * From the left, front, bottom corner to the right, back, top one. It may be flat along an axis.
 */
export type ZoneBox = { zoneId: string, from: StagePoint, to: StagePoint, };

/**
 * One thing a zone box goes around. A pixel is given as its capabilities.
 */
export type ZoneBoxItem = { "kind": "fixture", fixtureId: string, } | { "kind": "capability", instanceId: string, };

/**
 * The capabilities of every kind in the box of a zone, from left to right as the audience sees
 * them.
 */
export type ZoneCapabilities = { 
/**
 * `None` for the zone `All`.
 */
zoneId: string | null, instanceIds: Array<string>, };

/**
 * The changes one stage makes to a group that holds a zone. Without any the assignment is left
 * out.
 */
export type ZoneGroupAssignment = { groupId: string, 
/**
 * Capabilities in the zone that the group leaves out here, in the order they were excluded.
 */
excluded?: Array<string>, 
/**
 * Only on a motion group, and only when it turns something round.
 */
invert?: MotionInvert, };

/**
 * The capabilities of the group's kind in its zone, in stage order, including those the stage
 * excludes.
 */
export type ZoneGroupCapabilities = { groupId: string, instanceIds: Array<string>, };
