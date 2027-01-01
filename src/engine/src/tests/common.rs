//! What the tests share: a small show, a session, commands with their answer, and one frame of
//! light.

use crate::compile::{Compiled, compile};
use crate::dmx::{
    ColorSpace, DmxAddress, DmxUniverse, DmxUniverses, MixerColor, PatchAddress, StageUniverses,
    UniverseNumber,
};
use crate::library::{FactoryLibrary, Library, UserLibrary};
use crate::model::LevelPlay;
use crate::model::{
    AccentColor, AddedClip, AxisDegrees, AxisLengths, Capability, CapabilityBody,
    CapabilityInstance, ChannelRange, Channels, ClipPlace, ControlNode, EditorPosition, Effect,
    EffectFile, EffectType, Fixture, FixtureNumber, FixturePart, FixtureType, FixtureTypeFile,
    Form, Group, GroupAssignment, GroupContent, GroupGrid, GroupHolds, GroupMix, GroupType, Mask,
    MaskShape, MotionAxis, MotionMapping, NewClipContent, Node, PinValue, PlacedNode, Program,
    Show, ShowEdit, Stage, StagePoint, Track, Zone, ZoneAxis, ZoneBox,
};
use crate::node::ClockPosition;
use crate::prefs::{ConsoleState, Prefs};
use crate::protocol::{Ack, HostDevices};
use crate::runtime::{
    CompiledShow, FrameConsole, FramePosition, HeldBytes, LiveProgram, PerformNow, PerformState,
    tick,
};
use crate::session::Reply;
use crate::session::{FrameRenderer, InputSource, Outgoing, Session, SessionStart};
use crate::source_store::SourceStore;
use crate::value::Percent;
use imbl::Vector;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;
use tempfile::TempDir;
use uuid::Uuid;

pub(crate) const UI: InputSource = InputSource::LocalClient(1);

/// Lies in a folder that lives as long as the test's thread, so tests share nothing.
fn prefs_path_of_this_test() -> PathBuf {
    folder_of_this_test().join("prefs.json")
}

/// Lives as long as the test's thread.
fn user_library_of_this_test() -> PathBuf {
    folder_of_this_test().join("Library")
}

fn folder_of_this_test() -> PathBuf {
    thread_local! {
        static FOLDERS: RefCell<Vec<TempDir>> = const { RefCell::new(Vec::new()) };
    }
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().to_path_buf();
    FOLDERS.with_borrow_mut(|folders| folders.push(folder));
    path
}

pub(crate) fn factory_library() -> FactoryLibrary {
    FactoryLibrary::shipped()
}

/// Default prefs, the factory library and an empty user library.
pub(crate) fn session_start() -> SessionStart {
    SessionStart {
        prefs: Prefs::default(),
        console: ConsoleState::default(),
        remote_key: None,
        prefs_path: prefs_path_of_this_test(),
        library: Library::new(
            factory_library(),
            UserLibrary::new(user_library_of_this_test()),
        ),
        sources: SourceStore::new(folder_of_this_test().join("sources")),
        assets: PathBuf::from("../../assets"),
        new_id: Uuid::new_v4,
    }
}

/// On the first stage.
pub(crate) fn session_with(show: Show) -> (Session, FrameRenderer) {
    Session::with_show(show, session_start()).unwrap()
}

pub(crate) fn small_session() -> (Session, FrameRenderer) {
    session_with(small_show())
}

pub(crate) mod small {
    use uuid::Uuid;

    pub(crate) const PROGRAM: Uuid = Uuid::from_u128(0x5a_0001);
    pub(crate) const STAGE: Uuid = Uuid::from_u128(0x5a_0002);
    /// One dimmer channel.
    pub(crate) const DIMMER_TYPE: Uuid = Uuid::from_u128(0x5a_0010);
    /// Two RGB cells, each a part with a virtual dimmer: 6 channels.
    pub(crate) const BAR_TYPE: Uuid = Uuid::from_u128(0x5a_0020);
    pub(crate) const BAR_CELLS: [Uuid; 2] =
        [Uuid::from_u128(0x5a_0021), Uuid::from_u128(0x5a_0022)];
    /// Pan -270 to +270 and tilt -135 to +135 degrees in 16 bit, a dimmer, red, green and blue: 8
    /// channels.
    pub(crate) const HEAD_TYPE: Uuid = Uuid::from_u128(0x5a_0030);
    /// Fixture 1 at address 1.
    pub(crate) const DIMMER: Uuid = Uuid::from_u128(0x5a_0101);
    /// Fixture 2 at address 11.
    pub(crate) const BAR: Uuid = Uuid::from_u128(0x5a_0102);
    /// Fixture 3 at address 21.
    pub(crate) const HEAD: Uuid = Uuid::from_u128(0x5a_0103);
    /// From 0.
    pub(crate) const HEAD_CHANNELS: std::ops::Range<usize> = 20..28;
    /// The colors of its two cells, held by `BAR_GROUP`.
    pub(crate) const BAR_COLORS: [Uuid; 2] =
        [Uuid::from_u128(0x5a_0201), Uuid::from_u128(0x5a_0202)];
    /// A Color group with the two cells in one row.
    pub(crate) const BAR_GROUP: Uuid = Uuid::from_u128(0x5a_0301);
    /// A Dim effect: a point with the Control `LEVEL_CONTROL`, which starts full.
    pub(crate) const LEVEL: Uuid = Uuid::from_u128(0x5a_0401);
    pub(crate) const LEVEL_CONTROL: Uuid = Uuid::from_u128(0x5a_0402);
    /// A Color effect: steady red.
    pub(crate) const TINT: Uuid = Uuid::from_u128(0x5a_0411);
    /// A Motion effect: a steady aim off home.
    pub(crate) const AIM: Uuid = Uuid::from_u128(0x5a_0421);
    /// Plays `LEVEL` on the track of `All Dim` over the first 16 beats.
    pub(crate) const CLIP: Uuid = Uuid::from_u128(0x5a_0501);
}

/// A row of dimmers whose track plays one line effect, to see what each light reads.
pub(crate) mod row {
    use super::{
        DIM, STAGE, TypeBuilder, blank_show, dim_of, fixture_at, play_whole_program, track_of,
        with_group,
    };
    use crate::model::{
        ControlKind, ControlNode, EditorPosition, Effect, EffectEdit, EffectType, Form,
        NewClipContent, Node, Parameter, PinValue, PlacedNode, Show, ShowEdit,
    };
    use crate::value::Step;
    use uuid::Uuid;

    pub(crate) const DIMMER_TYPE: Uuid = Uuid::from_u128(8);
    pub(crate) const GROUP: Uuid = Uuid::from_u128(30);
    pub(crate) const EFFECT: Uuid = Uuid::from_u128(12);
    pub(crate) const CHASE_NODE: Uuid = Uuid::from_u128(14);
    pub(crate) const CYCLE: Uuid = Uuid::from_u128(16);

    /// A Dim effect whose level is the phase of its only cycle, which lasts `duration`.
    pub(crate) fn level_is_the_phase(kind: ControlKind, duration: PinValue) -> Effect {
        let mut effect = Effect::new(EFFECT, "Test".into(), EffectType::Dim);
        effect.push_node(PlacedNode {
            id: CYCLE,
            position: None,
            label: None,
            node: Node::control(
                ControlNode::new(kind, vec![Parameter::new(CYCLE, "Rate".into(), duration)])
                    .unwrap(),
            ),
        });
        effect.set_output_wire("level", CYCLE, "phase").unwrap();
        effect
    }

    /// A line effect whose level is the light's `x`.
    pub(crate) fn level_is_x() -> Effect {
        let (mut effect, place) = line_effect();
        effect.set_output_wire("level", place, "x").unwrap();
        effect
    }

    /// A chase that lights only the first light along `x`.
    pub(crate) fn chase_lights_the_first() -> Effect {
        let (mut effect, place) = line_effect();
        let mut chase = Node::new("ChaseStep").unwrap();
        chase.set_value("step", Step::new(0).into()).unwrap();
        chase.set_value("width", Step::new(1).into()).unwrap();
        effect.push_node(PlacedNode {
            id: CHASE_NODE,
            position: Some(EditorPosition { x: 0.0, y: 0.0 }),
            label: None,
            node: chase,
        });
        effect
            .set_wire(CHASE_NODE, "index", place, "xIndex")
            .unwrap();
        effect.set_output_wire("level", CHASE_NODE, "out").unwrap();
        effect
    }

    /// Returns the id of its Place too.
    pub(crate) fn line_effect() -> (Effect, Uuid) {
        let mut effect = Effect::new(EFFECT, "Test".into(), EffectType::Dim);
        effect
            .apply(EffectEdit::SetForm { form: Form::Line })
            .unwrap();
        let place = effect.place().unwrap().0;
        (effect, place)
    }

    /// `count` dimmers from channel 1 on, in one row of a group whose track plays `effect`.
    pub(crate) fn row_show(count: u8, effect: &Effect) -> Show {
        let mut show = blank_show().with_type(
            STAGE,
            TypeBuilder::new(DIMMER_TYPE, "Dimmer")
                .dimmer(None, 1)
                .build(),
        );
        let mut cells = Vec::new();
        for light in 0..count {
            let capability = Uuid::from_u128(100 + u128::from(light));
            let fixture = fixture_at(
                Uuid::from_u128(200 + u128::from(light)),
                Some(DIMMER_TYPE),
                i32::from(light) + 1,
                i32::from(light) + 1,
                &[(capability, dim_of(DIMMER_TYPE))],
            );
            show = show.with_fixture(STAGE, fixture);
            cells.push(Some(capability));
        }
        let show = with_group(
            show.edited(ShowEdit::PutEffect(effect.clone())).unwrap(),
            GROUP,
            DIM,
            cells,
        );
        let track_id = track_of(&show, GROUP).id;
        play_whole_program(show, track_id, 50, NewClipContent::Effect(EFFECT))
    }
}

/// A dimmer, an RGB bar and a moving head, a Dim, a Color and a Motion effect, the cells of the bar
/// in a Color group, and one clip on the track of `All Dim`.
pub(crate) fn small_show() -> Show {
    use small::*;
    let dimmer_type = TypeBuilder::new(DIMMER_TYPE, "Dimmer")
        .dimmer(None, 1)
        .build();
    let bar_type = TypeBuilder::new(BAR_TYPE, "RGB Bar")
        .part(BAR_CELLS[0])
        .part(BAR_CELLS[1])
        .rgb(Some(BAR_CELLS[0]))
        .rgb(Some(BAR_CELLS[1]))
        .build();
    let head_type = TypeBuilder::new(HEAD_TYPE, "Head")
        .motion(None, 2, (-270.0, 270.0), (-135.0, 135.0))
        .dimmer(None, 1)
        .rgb(None)
        .build();
    let bar_colors = [
        (BAR_COLORS[0], color_of(BAR_CELLS[0])),
        (BAR_COLORS[1], color_of(BAR_CELLS[1])),
    ];
    let mut show = Show::blank(
        Uuid::from_u128(0x5a_0000),
        PROGRAM,
        STAGE,
        &mut Uuid::new_v4,
    );
    for fixture_type in [dimmer_type, bar_type, head_type] {
        show = show.with_type(STAGE, fixture_type);
    }
    for fixture in [
        fixture_at(DIMMER, Some(DIMMER_TYPE), 1, 1, &[]),
        fixture_at(BAR, Some(BAR_TYPE), 2, 11, &bar_colors),
        fixture_at(HEAD, Some(HEAD_TYPE), 3, 21, &[]),
    ] {
        show = show.with_fixture(STAGE, fixture);
    }
    for effect in [
        level_effect(LEVEL, "Level", LEVEL_CONTROL, 1.0),
        steady_effect(TINT, "Tint", EffectType::Color, &[0.0, 1.0]),
        steady_effect(AIM, "Aim", EffectType::Motion, &[0.75, 0.75]),
    ] {
        show = show.edited(ShowEdit::PutEffect(effect)).unwrap();
    }
    let bar = Group {
        name: "Bar".into(),
        ..group(BAR_GROUP, COLOR)
    };
    let show = show.edited(ShowEdit::PutGroup(bar)).unwrap();
    let cells = BAR_COLORS.map(Some).to_vec();
    let grid = GroupGrid::new(BAR_GROUP, 2, 1, cells).unwrap();
    let show = assigned_on_first_stage(show, GroupAssignment::Grid(grid)).unwrap();
    let track_id = all_track(&show, EffectType::Dim).id;
    show.edited(ShowEdit::AddClip {
        track_id,
        clip: AddedClip {
            clip_id: CLIP,
            place: ClipPlace::Start(0.0),
            length: 16.0,
            content: NewClipContent::Effect(LEVEL),
        },
    })
    .unwrap()
}

pub(crate) fn with_blank_stage(show: Show, stage_id: Uuid) -> Show {
    show.edited(ShowEdit::AddStage(Stage::blank(stage_id)))
        .unwrap()
}

/// A point Dim effect with the Control `control_id`.
pub(crate) fn level_effect(id: Uuid, name: &str, control_id: Uuid, level: f32) -> Effect {
    let default = PinValue::Percent(Percent::from_fraction(level));
    let control = ControlNode::holding(control_id, "Level", default);
    let mut effect = Effect::new(id, name.into(), EffectType::Dim);
    effect.push_node(PlacedNode {
        id: control_id,
        position: None,
        label: None,
        node: Node::control(control),
    });
    effect.set_output_wire("level", control_id, "out").unwrap();
    effect
}

/// The first one of this type and form.
pub(crate) fn factory_effect(effect_type: EffectType, form: Form) -> Effect {
    factory_effect_where(|effect| effect.effect_type() == effect_type && effect.form() == form)
}

/// The first one that is `wanted`.
pub(crate) fn factory_effect_where(wanted: impl Fn(&Effect) -> bool) -> Effect {
    let library = factory_library();
    library
        .trees()
        .effects
        .all_entries()
        .map(|entry| {
            let named = library.read::<EffectFile>(entry.id).unwrap();
            named.into_effect(entry.id)
        })
        .find(wanted)
        .unwrap()
}

/// The id of a mode in the factory library, by its name there: `14ch Mode 1`.
pub(crate) fn factory_mode(manufacturer: &str, device: &str, mode: &str) -> Uuid {
    let library = factory_library();
    let manufacturers = &library.trees().fixture_types;
    let found = manufacturers.iter().find(|it| it.name == manufacturer);
    let device = found.unwrap().devices.iter().find(|it| it.name == device);
    let mode = device.unwrap().modes.iter().find(|it| it.name == mode);
    mode.unwrap().id
}

pub(crate) fn factory_fixture_type(manufacturer: &str, device: &str, mode: &str) -> FixtureType {
    let id = factory_mode(manufacturer, device, mode);
    let named = factory_library().read::<FixtureTypeFile>(id).unwrap();
    named.into_fixture_type(id)
}

/// The lines for the Log: every message but the show.
pub(crate) fn lines_of(messages: &[Outgoing]) -> Vec<String> {
    let lines = messages.iter().filter(|message| {
        let message: Value = serde_json::from_str(&message.text).unwrap();
        message["type"] != "show"
    });
    lines.map(|message| message.text.clone()).collect()
}

/// The answer to a command that reads something.
pub(crate) fn answer(reply: Reply) -> Value {
    let Reply::Answer(text) = reply else {
        panic!("{reply:?} is no answer");
    };
    serde_json::from_str(&text).unwrap()
}

pub(crate) fn log_of(answer: &Value) -> Vec<String> {
    serde_json::from_value(answer["log"].clone()).unwrap()
}

pub(crate) fn ack(session: &mut Session, op: &str, body: &Value) -> Ack {
    match session.respond(UI, &command(op, &body.to_string())).reply {
        Reply::Ack(ack) => ack,
        other => panic!("{op}: {other:?} is no ack"),
    }
}

/// Sends a command that must succeed.
pub(crate) fn applied(session: &mut Session, op: &str, body: &Value) -> Ack {
    let ack = ack(session, op, body);
    assert!(ack.ok, "{op}: {:?}", ack.error);
    ack
}

/// Sends a command that must fail, and returns the reason.
pub(crate) fn rejected(session: &mut Session, op: &str, body: &Value) -> String {
    let ack = ack(session, op, body);
    assert!(!ack.ok, "{op} was applied");
    ack.error.unwrap()
}

/// `Err` holds the reason of a refusal.
pub(crate) fn send_from(
    session: &mut Session,
    source: InputSource,
    body: &Value,
) -> Result<(), String> {
    match session
        .respond(source, &console_message(&body.to_string()))
        .reply
    {
        Reply::None => Ok(()),
        Reply::Error { message } => Err(message),
        other => Err(format!("unexpected reply {other:?}")),
    }
}

pub(crate) fn send(session: &mut Session, body: &Value) -> Result<(), String> {
    send_from(session, UI, body)
}

pub(crate) fn show_message_json(session: &Session) -> Value {
    serde_json::from_str(&session.show_message()).unwrap()
}

/// The show inside the show message.
pub(crate) fn show_json(session: &Session) -> Value {
    show_message_json(session)["show"].clone()
}

pub(crate) fn show_of(session: &Session) -> Show {
    serde_json::from_value(show_json(session)).unwrap()
}

pub(crate) fn active_stage(session: &Session) -> Stage {
    let stage_id = show_message_json(session)["session"]["activeStageId"].clone();
    let stage_id: Uuid = serde_json::from_value(stage_id).unwrap();
    show_of(session).stage(stage_id).unwrap().clone()
}

/// A program with an empty track per group, as a client makes it.
pub(crate) fn put_empty_program(session: &mut Session, program_id: Uuid) {
    let show = show_of(session);
    let groups = show.all_groups().map(|group| group.id);
    let program = Program::blank(program_id, groups, &mut Uuid::new_v4);
    applied(
        session,
        "program.put",
        &serde_json::to_value(&program).unwrap(),
    );
}

/// The live message of a frame rendered now.
pub(crate) fn live_json(session: &mut Session, renderer: &mut FrameRenderer) -> Value {
    live_json_at(session, renderer, Instant::now())
}

pub(crate) fn live_json_at(
    session: &mut Session,
    renderer: &mut FrameRenderer,
    at: Instant,
) -> Value {
    renderer.render_frame(at);
    let live = session.live_message(HostDevices::default()).unwrap();
    serde_json::from_str(&live).unwrap()
}

/// Universe 1 of a frame rendered now.
pub(crate) fn light_now(renderer: &mut FrameRenderer) -> &DmxUniverse {
    renderer.render_frame(Instant::now());
    first_universe(renderer.dmx())
}

/// One frame of the first program on the first stage, by default at beat 0 with nothing launched,
/// held or blind.
#[derive(Default)]
pub(crate) struct Frame<'a> {
    pub beat: f64,
    pub stopped: bool,
    pub perform: Option<PerformNow<'a>>,
    /// The capability whose FX Chain is recorded.
    pub focus: Option<Uuid>,
    pub blackout: bool,
    pub held: HeldBytes,
    pub blind: &'a [Uuid],
}

impl Frame<'_> {
    /// The compiled show after the frame. Effects count the program beat.
    pub(crate) fn of(self, show: &Show) -> CompiledShow {
        let nothing = PerformState::default();
        let perform = self.perform.unwrap_or(PerformNow {
            state: &nothing,
            beat: 0.0,
        });
        let position = FramePosition {
            program_beat: self.beat,
            program_tempo: true,
            tempo: ClockPosition {
                beat: self.beat,
                ..ClockPosition::default()
            },
            playing: !self.stopped,
        };
        let console = FrameConsole {
            blackout: self.blackout,
            held: &self.held,
            blind_group_ids: self.blind,
        };
        frame_turned(show, |_| {}, position, perform, self.focus, console)
    }

    /// As the live message carries it.
    pub(crate) fn fx_chain(self, show: &Show) -> Value {
        serde_json::to_value(self.of(show).mixes.output.fx_chain.view()).unwrap()
    }
}

pub(crate) fn dmx_at(show: &Show, beat: f64) -> DmxUniverse {
    let frame = Frame {
        beat,
        ..Frame::default()
    };
    first_universe(&frame.of(show).mixes.output.dmx).clone()
}

pub(crate) fn stage_universes(numbers: &[i32]) -> StageUniverses {
    let numbers: Vec<_> = numbers
        .iter()
        .map(|number| UniverseNumber::try_from(*number).unwrap())
        .collect();
    StageUniverses::try_from(numbers).unwrap()
}

/// A stage with one universe; bytes not given are 0.
pub(crate) fn one_universe(bytes: &[(i32, u8)]) -> DmxUniverses {
    let mut dmx = DmxUniverses::new(&StageUniverses::first_only());
    let universe = dmx.universe_mut(UniverseNumber::FIRST).unwrap();
    for (address, value) in bytes {
        universe.write_u8(DmxAddress::try_from(*address).unwrap(), *value);
    }
    dmx
}

pub(crate) fn first_universe(dmx: &DmxUniverses) -> &DmxUniverse {
    dmx.universe(UniverseNumber::FIRST).unwrap()
}

/// Universe 1 after one frame, once `turn` has turned the knobs of the compiled program.
pub(crate) fn dmx_with_knobs_turned(
    show: &Show,
    position: ClockPosition,
    perform_beat: f64,
    turn: impl FnOnce(&LiveProgram),
) -> DmxUniverse {
    let perform = PerformNow {
        state: &PerformState::default(),
        beat: perform_beat,
    };
    let position = FramePosition {
        program_beat: position.beat,
        program_tempo: true,
        tempo: position,
        playing: true,
    };
    let console = FrameConsole {
        blackout: false,
        held: &HeldBytes::default(),
        blind_group_ids: &[],
    };
    let compiled = frame_turned(show, turn, position, perform, None, console);
    first_universe(&compiled.mixes.output.dmx).clone()
}

/// The only place that calls `compile` and `tick`.
fn frame_turned(
    show: &Show,
    turn: impl FnOnce(&LiveProgram),
    position: FramePosition,
    perform: PerformNow<'_>,
    focus: Option<Uuid>,
    console: FrameConsole<'_>,
) -> CompiledShow {
    let Compiled {
        show: mut compiled,
        live,
    } = compile(show, show.programs()[0].id, show.stages()[0].id).unwrap();
    turn(&live);
    compiled.set_blind_groups(console.blind_group_ids);
    tick(&mut compiled, &live, position, perform, focus, console);
    compiled
}

/// Gives every light the same `values`, one per Output pin. Each comes from a node of its own,
/// because an Output only gives light through a wire.
pub(crate) fn steady_effect(
    id: Uuid,
    name: &str,
    effect_type: EffectType,
    values: &[f32],
) -> Effect {
    let mut effect = Effect::new(id, name.into(), effect_type);
    let pins = effect_type.output_pins().iter().zip(values);
    for (number, (pin, value)) in (1_u128..).zip(pins) {
        let node_id = Uuid::from_u128((id.as_u128() << 8) + number);
        let mut node = Node::new("Maximum").unwrap();
        node.set_value("a", Percent::from_fraction(*value).into())
            .unwrap();
        effect.push_node(PlacedNode {
            id: node_id,
            position: Some(EditorPosition { x: 0.0, y: 0.0 }),
            label: None,
            node,
        });
        effect.set_output_wire(pin.name, node_id, "out").unwrap();
    }
    effect
}

pub(crate) fn command(op: &str, body: &str) -> String {
    format!(
        r#"{{"formatVersion":1,"type":"command","requestId":"{op}","op":"{op}","body":{body}}}"#
    )
}

/// A path as a JSON string, because Windows paths have backslashes.
pub(crate) fn path_json(path: &Path) -> String {
    serde_json::to_string(&path.to_string_lossy()).unwrap()
}

pub(crate) fn console_message(body: &str) -> String {
    format!(r#"{{"formatVersion":1,"type":"console","body":{body}}}"#)
}

/// With a grid, neither muted nor soloed.
pub(crate) fn group(id: Uuid, content: GroupContent) -> Group {
    Group {
        id,
        name: "Group".into(),
        color: AccentColor::Cyan,
        muted: false,
        soloed: false,
        holds: GroupHolds::Grid {},
        content,
    }
}

/// Adds the zone and a group that holds it, without a box on any stage.
pub(crate) fn with_group_in_new_zone(show: Show, group: Group, zone: Zone) -> Show {
    let in_zone = Group {
        holds: GroupHolds::Zone {
            zone_id: Some(zone.id),
            mask: group.holds.mask(),
        },
        ..group
    };
    show.edited(ShowEdit::PutZone(zone))
        .unwrap()
        .edited(ShowEdit::PutGroup(in_zone))
        .unwrap()
}

/// Lets the group hold a new zone with a mask that lets nothing through at the stage center: the
/// box begins there, and the mask rises along its width.
pub(crate) fn masked_to_nothing_at_the_center(show: Show, group_id: Uuid, zone_id: Uuid) -> Show {
    let held = |show: &Show| {
        let mut groups = show.groups().iter();
        groups.find(|group| group.id == group_id).unwrap().clone()
    };
    let zone = Zone {
        id: zone_id,
        name: "Right".into(),
    };
    let show = with_group_in_new_zone(show.clone(), held(&show), zone);
    let mut stage = show.stages()[0].clone();
    stage.show_setup.zone_boxes.push_back(ZoneBox {
        zone_id,
        from: StagePoint::new(0.0, -1.0, 0.0),
        to: StagePoint::new(3.0, 1.0, 3.0),
    });
    let show = show.edited(ShowEdit::PutStage(stage)).unwrap();
    let mut masked = held(&show);
    masked.holds = GroupHolds::Zone {
        zone_id: Some(zone_id),
        mask: Some(Mask {
            axis: ZoneAxis::Width,
            shape: MaskShape::Linear,
            reverse: false,
        }),
    };
    show.edited(ShowEdit::PutGroup(masked)).unwrap()
}

/// In the first program.
pub(crate) fn track_of(show: &Show, group_id: Uuid) -> &Track {
    show.programs()[0]
        .tracks
        .iter()
        .find(|track| track.group_id == group_id)
        .unwrap()
}

/// The first group of this type with the zone `All`.
pub(crate) fn all_group(show: &Show, effect_type: EffectType) -> &Group {
    let group_type = GroupType::of_effect(effect_type);
    show.groups()
        .iter()
        .find(|group| group.holds == GroupHolds::ALL && group.group_type() == group_type)
        .unwrap()
}

/// The track of that group in the first program.
pub(crate) fn all_track(show: &Show, effect_type: EffectType) -> &Track {
    track_of(show, all_group(show, effect_type).id)
}

/// Adds a clip over the whole program, with start values and without fades.
pub(crate) fn play_whole_program(
    show: Show,
    track_id: Uuid,
    clip_id: u128,
    content: NewClipContent,
) -> Show {
    show.edited(ShowEdit::AddClip {
        track_id,
        clip: AddedClip {
            clip_id: Uuid::from_u128(clip_id),
            place: ClipPlace::Start(0.0),
            length: 1024.0,
            content,
        },
    })
    .unwrap()
}

/// Changes a track of the first program.
pub(crate) fn put_track(show: Show, track_id: Uuid, change: impl FnOnce(&mut Track)) -> Show {
    let mut program = show.programs()[0].clone();
    let track = program
        .tracks
        .iter_mut()
        .find(|track| track.id == track_id)
        .unwrap();
    change(track);
    show.edited(ShowEdit::PutProgram(program)).unwrap()
}

/// Used by `blank_show`.
pub(crate) const PROGRAM: Uuid = Uuid::from_u128(5);
pub(crate) const STAGE: Uuid = Uuid::from_u128(900);

/// One program and one empty stage.
pub(crate) fn blank_show() -> Show {
    Show::blank(Uuid::from_u128(4), PROGRAM, STAGE, &mut Uuid::new_v4)
}

pub(crate) const DIM: GroupContent = GroupContent::Dim {
    mix: GroupMix::NEUTRAL,
};
pub(crate) const COLOR: GroupContent = GroupContent::Color {
    mix: GroupMix::NEUTRAL,
};
pub(crate) const GENERIC: GroupContent = GroupContent::Generic {
    mix: GroupMix::NEUTRAL,
};

/// Adds a group over one instance whose track holds it at these steady values. Group, effect and
/// clip get the ids `number`, `number + 1` and `number + 2`.
pub(crate) fn holding(
    show: Show,
    number: u128,
    instance_id: Uuid,
    effect_type: EffectType,
    values: &[f32],
) -> Show {
    let content = match effect_type {
        EffectType::Dim => DIM,
        EffectType::Color => COLOR,
        EffectType::Motion => GroupContent::Motion {
            motion_mapping: MotionMapping::RealDegrees,
            mix: GroupMix::NEUTRAL,
        },
        EffectType::Generic => GENERIC,
    };
    let (group_id, effect_id) = (Uuid::from_u128(number), Uuid::from_u128(number + 1));
    let effect = steady_effect(effect_id, "Steady", effect_type, values);
    let show = with_group(show, group_id, content, vec![Some(instance_id)])
        .edited(ShowEdit::PutEffect(effect))
        .unwrap();
    let track_id = track_of(&show, group_id).id;
    play_whole_program(
        show,
        track_id,
        number + 2,
        NewClipContent::Effect(effect_id),
    )
}

/// Adds a group with `cells` as one row on the first stage.
pub(crate) fn with_group(
    show: Show,
    group_id: Uuid,
    content: GroupContent,
    cells: Vec<Option<Uuid>>,
) -> Show {
    let show = show
        .edited(ShowEdit::PutGroup(group(group_id, content)))
        .unwrap();
    let columns = u32::try_from(cells.len()).unwrap();
    let grid = GroupGrid::new(group_id, columns, 1, cells).unwrap();
    assigned_on_first_stage(show, GroupAssignment::Grid(grid)).unwrap()
}

/// Replaces the assignment of the group on the first stage.
pub(crate) fn assigned_on_first_stage(
    show: Show,
    assignment: GroupAssignment,
) -> Result<Show, crate::model::ShowError> {
    let mut stage = show.stages()[0].clone();
    let group_id = assignment.group_id();
    stage
        .show_setup
        .group_assignments
        .retain(|stored| stored.group_id() != group_id);
    stage.show_setup.group_assignments.push_back(assignment);
    show.edited(ShowEdit::PutStage(stage))
}

/// The Dim that `TypeBuilder` gives the type or a part.
pub(crate) fn dim_of(place: Uuid) -> Uuid {
    next(place, 0xD1 << 96)
}

/// The Color that `TypeBuilder` gives the type or a part.
pub(crate) fn color_of(place: Uuid) -> Uuid {
    next(place, 0xC0 << 96)
}

/// The Motion that `TypeBuilder` gives the type or a part.
pub(crate) fn motion_of(place: Uuid) -> Uuid {
    next(place, 0xA0 << 96)
}

fn next(id: Uuid, steps: u128) -> Uuid {
    Uuid::from_u128(id.as_u128().wrapping_add(steps))
}

/// `bytes` channels side by side from `first` on.
pub(crate) fn ch(first: u16, bytes: u16) -> Channels {
    let channels: Vec<u16> = (first..first + bytes).collect();
    Channels::of_channels(&channels).unwrap()
}

pub(crate) fn whole(ch: Channels) -> ChannelRange {
    ChannelRange::new(ch, 0, ch.full())
}

pub(crate) fn custom(name: &str, range: ChannelRange) -> CapabilityBody {
    CapabilityBody::Custom {
        name: name.to_owned(),
        range,
        settings: Vec::new(),
    }
}

/// Builds a fixture type step by step; new channels go to the end. `part` names a part made with
/// `part`, or the type itself with `None`.
pub(crate) struct TypeBuilder(FixtureType);

impl TypeBuilder {
    pub(crate) fn new(id: Uuid, name: &str) -> Self {
        Self(FixtureType {
            id,
            manufacturer: "Generic".into(),
            name: name.into(),
            source: None,
            parts: Vector::new(),
            defaults: Vec::new(),
            capabilities: Vector::new(),
        })
    }

    pub(crate) fn build(self) -> FixtureType {
        let fixture_type = self.unchecked();
        fixture_type.check().unwrap();
        fixture_type
    }

    /// For a test whose type must fail the check.
    pub(crate) fn unchecked(self) -> FixtureType {
        self.0
    }

    /// The id that `dim_of` and the others count from.
    fn place(&self, part: Option<Uuid>) -> Uuid {
        part.unwrap_or(self.0.id)
    }

    /// At the center and unrotated.
    pub(crate) fn part(mut self, id: Uuid) -> Self {
        self.0.parts.push_back(FixturePart {
            id,
            name: "Pixel".into(),
            offset: AxisLengths::ZERO,
            rotation: AxisDegrees::ZERO,
            parts: Vector::new(),
        });
        self
    }

    /// The address that the next `bytes` channels will get.
    pub(crate) fn next_ch(&self, bytes: u16) -> Channels {
        ch(self.0.defaults.len() as u16 + 1, bytes)
    }

    /// Adds channels that no capability writes. `default` counts in their resolution.
    pub(crate) fn free_channel(mut self, bytes: u16, default: u32) -> Self {
        for byte in (0..bytes).rev() {
            self.0.defaults.push(((default >> (8 * byte)) & 0xff) as u8);
        }
        self
    }

    /// Writes channels the type already has.
    pub(crate) fn capability(mut self, part: Option<Uuid>, id: Uuid, body: CapabilityBody) -> Self {
        let capability = Capability::new(id, body).in_part(part);
        self.0.capabilities.push_back(capability);
        self
    }

    /// Adds a Custom capability over new channels, as a Generic group plays it.
    pub(crate) fn channel(
        self,
        part: Option<Uuid>,
        capability_id: Uuid,
        name: &str,
        bytes: u16,
        default: u32,
    ) -> Self {
        let ch = self.next_ch(bytes);
        self.free_channel(bytes, default)
            .capability(part, capability_id, custom(name, whole(ch)))
    }

    /// Adds a dimmer. It replaces the virtual dimmer of the place.
    pub(crate) fn dimmer(mut self, part: Option<Uuid>, bytes: u16) -> Self {
        let id = dim_of(self.place(part));
        let ch = self.next_ch(bytes);
        self = self.free_channel(bytes, 0);
        self.0.capabilities.retain(|capability| capability.id != id);
        let body = CapabilityBody::Dim(LevelPlay {
            range: whole(ch),
            settings: Vec::new(),
        });
        let dim = Capability::new(id, body).in_part(part);
        self.0.capabilities.push_front(dim);
        self
    }

    /// Adds a mixer with one 8 bit channel per color, and a virtual dimmer if the place has no Dim.
    pub(crate) fn mixer(mut self, part: Option<Uuid>, mixer_colors: &[MixerColor]) -> Self {
        let place = self.place(part);
        let color_id = color_of(place);
        let mut ranges = BTreeMap::new();
        for mixer_color in mixer_colors {
            let ch = self.next_ch(1);
            self = self.free_channel(1, 0);
            ranges.insert(*mixer_color, whole(ch));
        }
        let body = CapabilityBody::ColorMixer {
            color_space: ColorSpace::Rgb,
            ranges,
        };
        self = self.capability(part, color_id, body);
        if self.0.capability(dim_of(place)).is_none() {
            self = self.capability(part, dim_of(place), CapabilityBody::VirtualDimmer {});
        }
        self
    }

    pub(crate) fn rgb(self, part: Option<Uuid>) -> Self {
        self.mixer(
            part,
            &[MixerColor::Red, MixerColor::Green, MixerColor::Blue],
        )
    }

    /// Adds pan, then tilt, `bytes` channels each, at home. The travels are in degrees from the DMX
    /// start to the DMX end.
    pub(crate) fn motion(
        mut self,
        part: Option<Uuid>,
        bytes: u16,
        pan: (f64, f64),
        tilt: (f64, f64),
    ) -> Self {
        let full = Channels::full_of(usize::from(bytes));
        let id = motion_of(self.place(part));
        let mut axes = Vec::new();
        for (from, to) in [pan, tilt] {
            let home = ((-from / (to - from)) * f64::from(full)).round() as u32;
            let ch = self.next_ch(bytes);
            self = self.free_channel(bytes, home);
            axes.push(MotionAxis {
                range: whole(ch),
                from_deg: Some(from),
                to_deg: Some(to),
            });
        }
        let body = CapabilityBody::Motion {
            pan: Some(axes[0]),
            tilt: Some(axes[1]),
        };
        self.capability(part, id, body)
    }
}

/// An unrotated fixture on the stage floor. The capabilities named in `instances` (instance id,
/// capability) keep their instance ids; the show adds the rest.
pub(crate) fn fixture_at(
    id: Uuid,
    fixture_type_id: Option<Uuid>,
    number: i32,
    start: i32,
    instances: &[(Uuid, Uuid)],
) -> Fixture {
    Fixture {
        id,
        fixture_type_id,
        capability_instances: instances
            .iter()
            .map(|(id, capability_id)| CapabilityInstance {
                id: *id,
                capability_id: *capability_id,
            })
            .collect(),
        ..Fixture::new(
            Uuid::new_v4(),
            Uuid::nil(),
            FixtureNumber::try_from(number).unwrap(),
            patch_address(1, start),
            StagePoint::new(0.0, 0.0, 0.0),
        )
    }
}

pub(crate) fn patch_address(universe: i32, address: i32) -> PatchAddress {
    PatchAddress {
        universe: UniverseNumber::try_from(universe).unwrap(),
        address: DmxAddress::try_from(address).unwrap(),
    }
}

pub(crate) fn instance_of(show: &Show, fixture_id: Uuid, capability_id: Uuid) -> Uuid {
    show.stages()
        .iter()
        .flat_map(|stage| &stage.fixtures)
        .find(|fixture| fixture.id == fixture_id)
        .unwrap()
        .capability_instances
        .iter()
        .find(|instance| instance.capability_id == capability_id)
        .unwrap()
        .id
}
