//! The knobs `speed` and `scale` of a group. `speed` only acts on the effects; the clip stays in
//! the program's time.

use super::common;

use crate::model::{
    Automation, Clip, ClipContent, ClipParameter, ControlKind, ControlNode, Effect, Node,
    ParameterSetting, PinValue, PlacedNode, Scale, Show, Speed,
};
use crate::node::ClockPosition;
use crate::runtime::LiveProgram;
use crate::value::{AutomationKey, Milliseconds, NoteValue, Percent, Segment};
use common::row::{
    CHASE_NODE, CYCLE, EFFECT, GROUP, chase_lights_the_first, level_is_the_phase, level_is_x,
    row_show,
};
use common::{dmx_with_knobs_turned, level_effect, put_track, track_of};
use uuid::Uuid;

/// `speed` and `scale`.
type Knobs = (f64, f64);

fn turned(show: &Show, (speed, scale): Knobs) -> Show {
    show.clone()
        .set_speed(GROUP, Speed::try_from(speed).unwrap())
        .unwrap()
        .set_scale(GROUP, Scale::try_from(scale).unwrap())
        .unwrap()
}

/// At `beat`, which is also the second.
fn lights(show: &Show, count: usize, beat: f64, knobs: Knobs) -> Vec<u8> {
    let position = ClockPosition {
        beat,
        seconds: beat,
    };
    dmx_with_knobs_turned(&turned(show, knobs), position, 0.0, |_| {}).bytes()[..count].to_vec()
}

fn light_at_speed(show: &Show, beat: f64, speed: f64) -> u8 {
    lights(show, 1, beat, (speed, 1.0))[0]
}

/// Moves on by one light per beat.
fn chase_steps_with_the_beat() -> Effect {
    let mut effect = chase_lights_the_first();
    let quarter = PinValue::NoteValue(NoteValue::new(1, 4));
    effect.push_node(PlacedNode {
        id: CYCLE,
        position: None,
        label: None,
        node: Node::control(ControlNode::holding(CYCLE, "Rate", quarter)),
    });
    effect.set_wire(CHASE_NODE, "step", CYCLE, "step").unwrap();
    effect
}

fn with_clip(show: Show, change: impl FnOnce(&mut Clip)) -> Show {
    let track_id = track_of(&show, GROUP).id;
    put_track(show, track_id, |track| {
        change(&mut track.arrangement_clips[0].clip);
    })
}

#[test]
fn speed_runs_the_clock_of_the_effect_faster_or_slower() {
    // A cycle of 8 beats, and at 120 bpm one of 4 seconds: at beat 1 an eighth has passed.
    let whole_notes = PinValue::NoteValue(NoteValue::new(2, 1));
    let beats = row_show(1, &level_is_the_phase(ControlKind::BeatCycle, whole_notes));
    let milliseconds = PinValue::Milliseconds(Milliseconds::new(4000));
    let seconds = row_show(1, &level_is_the_phase(ControlKind::TimeCycle, milliseconds));
    for show in [&beats, &seconds] {
        let levels = [0.25, 0.5, 1.0, 2.0, 4.0].map(|speed| light_at_speed(show, 1.0, speed));
        assert_eq!(levels, [8, 16, 32, 64, 128]);
    }
    // The chase runs on the same clock: after one beat it is on the second light, at twice the
    // speed on the third.
    let chase = row_show(4, &chase_steps_with_the_beat());
    let chase_at = |speed| lights(&chase, 4, 1.0, (speed, 1.0));
    assert_eq!(chase_at(1.0), [0, 255, 0, 0]);
    assert_eq!(chase_at(2.0), [0, 0, 255, 0]);
    assert_eq!(chase_at(0.5), [255, 0, 0, 0]);
}

#[test]
fn the_master_speed_multiplies_the_speed_of_every_track_within_quarter_and_four_times() {
    // At beat 1 the level is an eighth times the speed.
    let whole_notes = PinValue::NoteValue(NoteValue::new(2, 1));
    let show = row_show(1, &level_is_the_phase(ControlKind::BeatCycle, whole_notes));
    let at = |track: f64, master: f64| {
        let show = show
            .clone()
            .set_master_speed(Speed::try_from(master).unwrap());
        light_at_speed(&show, 1.0, track)
    };
    assert_eq!(at(1.0, 2.0), 64, "2x");
    assert_eq!(at(0.5, 2.0), 32, "1x");
    assert_eq!(at(2.0, 2.0), 128, "4x");
    assert_eq!(at(4.0, 2.0), 128, "8x stays at 4x");
    assert_eq!(at(0.25, 0.5), 8, "1/8x stays at 1/4x");
}

#[test]
fn speed_leaves_the_borders_the_fades_and_the_curves_of_a_clip_in_the_time_of_the_program() {
    // 8 beats long with a fade in of 4; the level follows a curve from dark to full.
    let control = Uuid::from_u128(18);
    let show = row_show(1, &level_effect(EFFECT, "Test", control, 1.0));
    let key = |beat, level| AutomationKey {
        beat,
        value: Percent::from_fraction(level),
        out_segment: Segment::Linear,
    };
    let curve = Automation::new(vec![key(0.0, 0.0), key(8.0, 1.0)]).unwrap();
    let show = with_clip(show, |clip| {
        clip.length = 8.0;
        clip.fade_in = 4.0;
        if let ClipContent::Effect(played) = &mut clip.content {
            let on_curve = ClipParameter::Percent(ParameterSetting::Curve(curve));
            played.parameters.insert(control, on_curve);
        }
    });
    for speed in [0.25, 1.0, 4.0] {
        // Half of the fade times a quarter of the curve, then the curve alone, then no clip.
        assert_eq!(light_at_speed(&show, 2.0, speed), 32, "at {speed}x");
        assert_eq!(light_at_speed(&show, 6.0, speed), 191, "at {speed}x");
        assert_eq!(light_at_speed(&show, 8.5, speed), 0, "at {speed}x");
    }
}

#[test]
fn a_new_speed_plays_at_once_between_two_beats() {
    let whole_notes = PinValue::NoteValue(NoteValue::new(2, 1));
    let show = row_show(1, &level_is_the_phase(ControlKind::BeatCycle, whole_notes));
    // Half a beat in.
    let light = |turn: &dyn Fn(&LiveProgram)| {
        let position = ClockPosition {
            beat: 0.5,
            seconds: 0.5,
        };
        dmx_with_knobs_turned(&show, position, 0.5, turn).bytes()[0]
    };
    assert_eq!(light(&|_| {}), 16);
    // A knob plays through its live cell before the show has the value.
    let twice = |live: &LiveProgram| {
        let strip = live.strip(GROUP).unwrap();
        strip.mix.as_ref().unwrap().speed.store(Speed::Double);
    };
    assert_eq!(light(&twice), 32, "the pattern jumps to its new place");
}

#[test]
fn scale_moves_the_places_of_the_lights_and_steps_their_chase() {
    // Four lights read 0.125, 0.375, 0.625 and 0.875 of their row.
    let level = row_show(4, &level_is_x());
    let chase = row_show(4, &chase_steps_with_the_beat());
    let at = |show: &Show, beat, scale| lights(show, 4, beat, (1.0, scale));
    assert_eq!(at(&level, 0.0, 1.0), [32, 96, 159, 223]);
    assert_eq!(at(&chase, 2.0, 1.0), [0, 0, 255, 0]);
    // At 0 all lights stand in the middle and share the only step of the chase.
    assert_eq!(at(&level, 0.0, 0.0), [128; 4]);
    assert_eq!(at(&chase, 1.0, 0.0), [255; 4]);
    assert_eq!(at(&chase, 2.0, 0.0), [255; 4]);
    // At 2 the outer lights are mirrored onto the inner ones, and the chase has two runners.
    assert_eq!(at(&level, 0.0, 2.0), [64, 64, 191, 191]);
    assert_eq!(at(&chase, 1.0, 2.0), [0, 255, 0, 255]);
    assert_eq!(at(&chase, 2.0, 2.0), [255, 0, 255, 0]);
}
