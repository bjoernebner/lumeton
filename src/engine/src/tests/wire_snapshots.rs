//! What the messages to the clients say. The generated wire types hold their shape, but a level
//! sent as 40 instead of 0.4 has the same type. So the show here takes values that no other unit
//! would write the same way.

use super::common;

use crate::dmx::UniverseNumber;
use crate::model::{
    ArrangedClip, Automation, BlendMode, Clip, ClipContent, ClipEffect, ClipParameter, ControlKind,
    ControlNode, EditorPosition, Effect, EffectType, Fixture, Group, GroupContent, GroupHolds,
    GroupMix, HueShift, Marker, Mask, MaskShape, Meter, MeterDenominator, MeterNumerator, Mode,
    MotionMapping, Node, Parameter, ParameterSetting, PerformClip, PinValue, PlacedNode, PlayMode,
    Program, Scale, Show, ShowEdit, Speed, Stage, StagePoint, StageSize, Zone, ZoneAxis, ZoneBox,
};
use crate::prefs::{ConsoleState, DmxOutput, MacAddress, Prefs};
use crate::protocol::{ArtNetPortView, DmxOutputStatus, DmxOutputView, HostDevices};
use crate::session::{FrameRenderer, Session, SessionStart};
use crate::value::{
    AutomationKey, Bpm, Color, GradientStop, GradientStops, Milliseconds, NoteValue, Percent,
    Segment,
};
use common::{
    TypeBuilder, UI, command, console_message, dim_of, fixture_at, instance_of, patch_address,
    session_start, stage_universes,
};
use serde_json::{Value, json};
use std::fmt::Write;
use std::net::Ipv4Addr;
use std::num::NonZeroU8;
use std::time::{Duration, Instant};
use uuid::Uuid;

const PROGRAM: Uuid = Uuid::from_u128(0x10);
const STAGE: Uuid = Uuid::from_u128(0x20);
const HEAD_TYPE: Uuid = Uuid::from_u128(0x21);
const HEAD: Uuid = Uuid::from_u128(0x22);
const ZONE: Uuid = Uuid::from_u128(0x30);
const LEVEL: Uuid = Uuid::from_u128(0x40);
const LEVEL_CONTROL: Uuid = Uuid::from_u128(0x41);
const RAINBOW: Uuid = Uuid::from_u128(0x50);
const BEAT_CYCLE: Uuid = Uuid::from_u128(0x51);
const GRADIENT: Uuid = Uuid::from_u128(0x52);
const SWING: Uuid = Uuid::from_u128(0x60);
const TIME_CYCLE: Uuid = Uuid::from_u128(0x61);
const TILT_CONTROL: Uuid = Uuid::from_u128(0x62);
const LEVEL_CLIP: Uuid = Uuid::from_u128(0x70);
const RAINBOW_CLIP: Uuid = Uuid::from_u128(0x71);
const SWING_CLIP: Uuid = Uuid::from_u128(0x72);

fn percent(fraction: f32) -> Percent {
    Percent::from_fraction(fraction)
}

fn control(kind: ControlKind, id: Uuid, name: &str, default: PinValue) -> PlacedNode {
    let parameter = Parameter::new(id, name.into(), default);
    PlacedNode {
        id,
        position: None,
        label: None,
        node: Node::control(ControlNode::new(kind, vec![parameter]).unwrap()),
    }
}

/// An effect with only its Place, whose id is fixed too, so the snapshot stays the same.
fn effect(id: Uuid, name: &str, effect_type: EffectType) -> Effect {
    let mut place_id = || Uuid::from_u128(id.as_u128() + 0xf);
    Effect::new(id, name.into(), effect_type).with_fresh_ids(id, &mut place_id)
}

/// One steady level.
fn level() -> Effect {
    let mut effect = effect(LEVEL, "Level", EffectType::Dim);
    let start = PinValue::Percent(percent(0.4));
    effect.push_node(control(ControlKind::Level, LEVEL_CONTROL, "Level", start));
    effect
        .set_output_wire("level", LEVEL_CONTROL, "out")
        .unwrap();
    effect
}

/// Runs through a gradient once in three eighths.
fn rainbow() -> Effect {
    let mut effect = effect(RAINBOW, "Rainbow", EffectType::Color);
    let duration = PinValue::NoteValue(NoteValue::new(3, 8));
    effect.push_node(control(
        ControlKind::BeatCycle,
        BEAT_CYCLE,
        "Rate",
        duration,
    ));
    let stop = |position, hue, saturation| {
        GradientStop::new(
            percent(position),
            Color::new(percent(hue), percent(saturation)),
        )
    };
    let stops = GradientStops::new(&[stop(0.2, 0.6, 0.75), stop(0.9, 0.05, 0.35)]).unwrap();
    let mut gradient = Node::new("Gradient").unwrap();
    gradient.set_stops(stops).unwrap();
    effect.push_node(PlacedNode {
        id: GRADIENT,
        position: Some(EditorPosition { x: 320.0, y: 48.0 }),
        label: None,
        node: gradient,
    });
    effect
        .set_wire(GRADIENT, "position", BEAT_CYCLE, "phase")
        .unwrap();
    for pin in ["hue", "saturation"] {
        effect.set_output_wire(pin, GRADIENT, pin).unwrap();
    }
    effect
}

/// Pan turns once in 1.5 seconds, tilt stands still.
fn swing() -> Effect {
    let mut effect = effect(SWING, "Swing", EffectType::Motion);
    let duration = PinValue::Milliseconds(Milliseconds::new(1500));
    effect.push_node(control(
        ControlKind::TimeCycle,
        TIME_CYCLE,
        "Speed",
        duration,
    ));
    let tilt = PinValue::Percent(percent(0.3));
    effect.push_node(control(ControlKind::Motion, TILT_CONTROL, "Tilt", tilt));
    effect.set_output_wire("pan", TIME_CYCLE, "phase").unwrap();
    effect.set_output_wire("tilt", TILT_CONTROL, "out").unwrap();
    effect
}

fn clip(
    id: Uuid,
    effect: &Effect,
    blend: f32,
    parameters: impl IntoIterator<Item = (Uuid, ClipParameter)>,
) -> Clip {
    Clip {
        id,
        name: effect.name.clone(),
        length: 12.0,
        offset: 0.5,
        fade_in: 1.5,
        fade_out: 0.75,
        blend_mode: BlendMode::Override,
        content: ClipContent::Effect(ClipEffect {
            effect_id: effect.id,
            mode: Mode::Point {},
            blend: ParameterSetting::Value(percent(blend)),
            parameters: parameters.into_iter().collect(),
        }),
    }
}

/// `program` with a change of tempo and meter in it, and a clip on the track of each group. The one
/// on the Color track waits in the first perform row.
fn filled(mut program: Program) -> Program {
    let meter = |numerator, denominator| Meter {
        numerator: MeterNumerator::try_from(numerator).unwrap(),
        denominator,
    };
    program.audio_offset_ms = 250;
    program.markers[0].bpm = Some(Bpm::try_from(96.5).unwrap());
    program.markers[0].meter = Some(meter(3, MeterDenominator::Four));
    program.markers.push_back(Marker {
        id: Uuid::from_u128(0x11),
        beat: 9.0,
        name: Some("Chorus".into()),
        bpm: Some(Bpm::try_from(140.0).unwrap()),
        meter: Some(meter(7, MeterDenominator::Eight)),
    });
    let key = |beat, value| AutomationKey {
        beat,
        value: percent(value),
        out_segment: Segment::Linear,
    };
    let curve = Automation::new(vec![key(0.0, 0.2), key(8.0, 0.9)]).unwrap();
    let level_clip = clip(
        LEVEL_CLIP,
        &level(),
        0.85,
        [(
            LEVEL_CONTROL,
            ClipParameter::Percent(ParameterSetting::Curve(curve)),
        )],
    );
    let rainbow_clip = clip(
        RAINBOW_CLIP,
        &rainbow(),
        0.95,
        [(
            BEAT_CYCLE,
            ClipParameter::NoteValue(ParameterSetting::Value(NoteValue::new(3, 8))),
        )],
    );
    let swing_clip = clip(
        SWING_CLIP,
        &swing(),
        0.9,
        [
            (
                TIME_CYCLE,
                ClipParameter::Milliseconds(ParameterSetting::Value(Milliseconds::new(2300))),
            ),
            (
                TILT_CONTROL,
                ClipParameter::Percent(ParameterSetting::Value(percent(0.35))),
            ),
        ],
    );
    program.tracks[0].arrangement_clips.push_back(ArrangedClip {
        start: 4.5,
        clip: level_clip,
    });
    program.tracks[1].perform_clips.push_back(Some(PerformClip {
        play: PlayMode::Loop,
        clip: rainbow_clip,
    }));
    program.tracks[2].arrangement_clips.push_back(ArrangedClip {
        start: 5.25,
        clip: swing_clip,
    });
    program
}

/// One moving head in the second universe of its stage, with a Dim, a Color and a Motion clip.
fn show() -> Show {
    let mut last_id = 0x100;
    let mut new_id = || {
        last_id += 1;
        Uuid::from_u128(last_id)
    };
    let blank = Show::blank(Uuid::from_u128(0x1), PROGRAM, STAGE, &mut new_id);
    let head_type = TypeBuilder::new(HEAD_TYPE, "Head")
        .motion(None, 2, (-270.0, 270.0), (-120.0, 120.0))
        .dimmer(None, 1)
        .rgb(None)
        .build();
    let head = Fixture {
        start_address: patch_address(3, 301),
        x: -2.5,
        y: 1.25,
        z: 3.4,
        rotation_x_deg: 35.0,
        ..fixture_at(HEAD, Some(HEAD_TYPE), 7, 1, &[])
    };
    let mut stage = Stage {
        width: StageSize::new(9.5).unwrap(),
        universes: stage_universes(&[1, 3]),
        ..Stage::blank(STAGE)
    };
    stage.fixture_types.push_back(head_type);
    stage.fixtures.push_back(head);
    stage.show_setup.zone_boxes.push_back(ZoneBox {
        zone_id: ZONE,
        from: StagePoint::new(-4.5, -1.5, 0.0),
        to: StagePoint::new(-0.5, 2.0, 3.75),
    });
    let mix = GroupMix {
        blend: percent(0.7),
        speed: Speed::Half,
        scale: Scale::try_from(1.4).unwrap(),
    };
    let motion_group = Group {
        holds: GroupHolds::Zone {
            zone_id: Some(ZONE),
            mask: Some(Mask {
                axis: ZoneAxis::Depth,
                shape: MaskShape::Linear,
                reverse: false,
            }),
        },
        content: GroupContent::Motion {
            motion_mapping: MotionMapping::RealDegrees,
            mix,
        },
        ..blank.groups()[2].clone()
    };
    let zone = Zone {
        id: ZONE,
        name: "Dance Floor".into(),
    };
    let program = filled(blank.programs()[0].clone());
    [
        ShowEdit::PutZone(zone),
        ShowEdit::PutStage(stage),
        ShowEdit::PutGroup(motion_group),
        ShowEdit::PutEffect(level()),
        ShowEdit::PutEffect(rainbow()),
        ShowEdit::PutEffect(swing()),
        ShowEdit::PutProgram(program),
    ]
    .into_iter()
    .fold(blank, |show, edit| show.apply(edit, &mut new_id).unwrap())
    .set_master_dim(percent(0.8))
    .set_master_hue(HueShift::try_from(-0.15).unwrap())
}

fn session() -> (Session, FrameRenderer) {
    let start = SessionStart {
        prefs: Prefs::default().with_tick_hz(40.0).unwrap(),
        console: ConsoleState {
            audio_volume: percent(0.65),
            ..ConsoleState::default()
        },
        ..session_start()
    };
    Session::with_show(show(), start).unwrap()
}

/// The JSON of a message with every object that fits on one line on one line, so a diff shows the
/// object that changed. The ids of this show are small numbers, and their leading zeros are left
/// out.
fn readable(message: &str) -> String {
    const LINE_WIDTH: usize = 150;

    fn write_value(text: &mut String, value: &Value, depth: usize) {
        let line = value.to_string();
        let children: Vec<(String, &Value)> = match value {
            Value::Object(fields) if line.len() > LINE_WIDTH => fields
                .iter()
                .map(|(name, field)| (format!("{name:?}: "), field))
                .collect(),
            Value::Array(items) if line.len() > LINE_WIDTH => {
                items.iter().map(|item| (String::new(), item)).collect()
            }
            _ => return text.push_str(&line),
        };
        let (open, close) = if value.is_object() {
            ('{', '}')
        } else {
            ('[', ']')
        };
        text.push(open);
        for (name, child) in children {
            write!(text, "\n{}{name}", "  ".repeat(depth + 1)).unwrap();
            write_value(text, child, depth + 1);
        }
        write!(text, "\n{}{close}", "  ".repeat(depth)).unwrap();
    }

    let message = message.replace("00000000-0000-0000-0000-000000000", "");
    let mut text = String::new();
    write_value(&mut text, &serde_json::from_str(&message).unwrap(), 0);
    text
}

#[test]
fn the_show_message_says_every_value_in_its_unit() {
    let (session, _renderer) = session();
    insta::assert_snapshot!(readable(&session.show_message()));
}

/// Playing past the change of tempo, with a launched pad and a seek that waits for its beat.
#[test]
fn the_live_message_says_every_value_in_its_unit() {
    let (mut session, mut renderer) = session();
    let show = show();
    let color_track = show.programs()[0].tracks[1].id;
    let dim = instance_of(&show, HEAD, dim_of(HEAD_TYPE));
    let start = Instant::now();
    for (millis, message) in [
        (0, json!({"kind": "fxChainFocus", "instanceId": dim})),
        (0, json!({"kind": "seek", "beat": 7.5})),
        (0, json!({"kind": "play"})),
        (
            100,
            json!({"kind": "performLaunch", "trackId": color_track, "row": 0, "flash": false}),
        ),
        (2150, json!({"kind": "seek", "beat": 5.0})),
    ] {
        let at = start + Duration::from_millis(millis);
        session.respond_at(UI, &console_message(&message.to_string()), at);
    }
    renderer.render_frame(start + Duration::from_millis(2200));
    let art_net_port = DmxOutputView {
        output: DmxOutput::ArtNetPort {
            mac_address: MacAddress::new([0x00, 0x1a, 0x2b, 0x3c, 0x4d, 0x5e]).unwrap(),
            port: NonZeroU8::new(2).unwrap(),
        },
        universe: Some(UniverseNumber::try_from(3).unwrap()),
        status: DmxOutputStatus::Sending {
            frames_per_second: 39.5,
        },
        usb_name: None,
        converter_model: None,
        usb_access_denied: false,
        art_net: Some(ArtNetPortView {
            port_name: "Stage left".into(),
            node_name: "Node".into(),
            ip_address: Ipv4Addr::new(10, 0, 0, 7),
            port_address: 0x0123,
            network_interface: "eth0".into(),
        }),
    };
    let live = session.live_message(HostDevices {
        dmx_outputs: &[art_net_port],
        unusable_dmx_devices: &["Enttec DMX USB Pro on /dev/ttyUSB3 has no serial number.".into()],
        ..HostDevices::default()
    });
    insta::assert_snapshot!(readable(&live.unwrap()));
}

/// The ids in a sentence are what the UI replaces with names.
#[test]
fn the_answers_say_what_was_done_or_why_not() {
    let (mut session, _renderer) = session();
    let show = show();
    let dim_group = show.groups()[0].id;
    let dim_track = show.programs()[0].tracks[0].id;
    let new_clip = |start: f64, length: f64| {
        json!({
            "trackId": dim_track,
            "clip": {
                "clipId": Uuid::from_u128(0x73),
                "place": {"start": start},
                "length": length,
                "content": {"effect": LEVEL},
            },
        })
    };
    let new_fixture = |universe: i32, address: i32| {
        json!({
            "stageId": STAGE,
            "fixtureTypeId": HEAD_TYPE,
            "startAddress": {"kind": "at", "address": {"universe": universe, "address": address}},
            "place": {"x": 1.5, "y": 0.0, "z": 3.0},
            "fixtureId": Uuid::from_u128(0x23),
        })
    };
    let commands = [
        ("session.setTempoAtPlayhead", json!({"bpm": 1200})),
        ("clip.add", new_clip(10.0, 4.0)),
        ("clip.add", new_clip(20.0, 0.0)),
        ("fixture.patch", new_fixture(3, 513)),
        ("fixture.patch", new_fixture(2, 1)),
        ("zone.remove", json!({"id": ZONE})),
        ("program.remove", json!({"id": PROGRAM})),
        ("effect.remove", json!({"id": Uuid::from_u128(0x99)})),
        ("show.save", json!({})),
        ("group.remove", json!({"id": dim_group})),
    ]
    .map(|(op, body)| command(op, &body.to_string()));
    let too_bright = console_message(r#"{"kind":"masterDim","value":40}"#);

    let mut text = String::new();
    for message in commands.iter().chain([&too_bright]) {
        let handled = session.handle(UI, message, Instant::now());
        writeln!(text, "{}", readable(&handled.messages[0].text)).unwrap();
    }
    insta::assert_snapshot!(text);
}
