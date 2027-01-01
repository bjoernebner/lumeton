//! A program that changes its tempo and its meter at markers. Clips stay on their beats, and a
//! meter only counts the bars anew.

use super::common;
use crate::model::ShowEdit;

use crate::model::Meter;
use crate::model::{ControlKind, Marker, MeterDenominator, MeterNumerator, PinValue, Show};
use crate::value::{Bpm, Milliseconds, NoteValue};
use common::row::{GROUP, level_is_the_phase, row_show};
use common::{
    UI, console_message, first_universe, live_json_at, put_track, session_with, show_message_json,
    track_of,
};
use serde_json::json;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// One dimmer whose level is the phase of a cycle of 8 beats. 60 bpm, from beat 4 on 120: beat 4
/// falls on second 4, beat 6 on second 5.
fn program_that_doubles_its_tempo_at_beat_4() -> Show {
    let two_bars = PinValue::NoteValue(NoteValue::new(2, 1));
    let show = row_show(1, &level_is_the_phase(ControlKind::BeatCycle, two_bars));
    let mut program = show.programs()[0].clone();
    program
        .set_tempo_at(0.0, Bpm::try_from(60.0).unwrap())
        .unwrap();
    program.markers.push_back(Marker {
        id: Uuid::from_u128(0x7e),
        beat: 4.0,
        name: None,
        bpm: Some(Bpm::try_from(120.0).unwrap()),
        meter: None,
    });
    show.edited(ShowEdit::PutProgram(program)).unwrap()
}

fn dimmer_at<const N: usize>(show: Show, seconds: [f64; N]) -> [u8; N] {
    let (mut session, mut renderer) = session_with(show);
    let start = Instant::now();
    session.respond_at(UI, &console_message(r#"{"kind":"play"}"#), start);
    seconds.map(|seconds| {
        renderer.render_frame(start + Duration::from_secs_f64(seconds));
        first_universe(renderer.dmx()).bytes()[0]
    })
}

#[test]
fn after_a_marker_with_a_tempo_a_note_value_runs_at_the_new_tempo_and_a_clip_starts_at_its_beat() {
    let show = program_that_doubles_its_tempo_at_beat_4();
    // Seconds 1 and 2 are beats 1 and 2, seconds 4.5 and 5 are beats 5 and 6.
    assert_eq!(
        dimmer_at(show.clone(), [1.0, 2.0, 4.5, 5.0]),
        [32, 64, 159, 191]
    );
    // A clip from beat 6 on starts at second 5, with its cycle. Half a second later, at beat 7, it
    // has run one beat.
    let track_id = track_of(&show, GROUP).id;
    let later = put_track(show, track_id, |track| {
        track.arrangement_clips[0].start = 6.0;
    });
    assert_eq!(dimmer_at(later, [4.9, 5.5]), [0, 32]);
}

#[test]
fn an_effect_starts_with_its_clip_and_goes_on_in_the_second_half_of_a_cut_one() {
    let show = program_that_doubles_its_tempo_at_beat_4();
    let track_id = track_of(&show, GROUP).id;
    let cut = put_track(show.clone(), track_id, |track| {
        let mut rest = track.arrangement_clips[0].clone();
        track.arrangement_clips[0].clip.length = 3.0;
        rest.start = 3.0;
        rest.clip.id = Uuid::from_u128(0xc07);
        rest.clip.offset = 3.0;
        track.arrangement_clips.push_back(rest);
    });
    assert_eq!(
        dimmer_at(cut, [1.0, 2.0, 4.5, 5.0]),
        dimmer_at(show.clone(), [1.0, 2.0, 4.5, 5.0])
    );
    // A clip drawn longer to the left keeps the look it had and shows the same pattern before it.
    let starts_at = |start: f64, offset: f64| {
        put_track(show.clone(), track_id, |track| {
            let placed = &mut track.arrangement_clips[0];
            placed.start = start;
            placed.clip.offset = offset;
        })
    };
    assert_eq!(dimmer_at(starts_at(3.0, 0.0), [2.0, 3.0, 4.5]), [0, 0, 64]);
    assert_eq!(
        dimmer_at(starts_at(1.0, -2.0), [2.0, 3.0, 4.5]),
        [223, 0, 64]
    );
    // A cycle in milliseconds starts with the clip as well: from beat 3 on it has run two of its
    // four seconds at second 5.
    let four_seconds = PinValue::Milliseconds(Milliseconds::new(4000));
    let mut late = row_show(1, &level_is_the_phase(ControlKind::TimeCycle, four_seconds));
    let mut program = late.programs()[0].clone();
    program.markers = program_that_doubles_its_tempo_at_beat_4().programs()[0]
        .markers
        .clone();
    late = late.edited(ShowEdit::PutProgram(program)).unwrap();
    let track_id = track_of(&late, GROUP).id;
    let late = put_track(late, track_id, |track| {
        track.arrangement_clips[0].start = 3.0;
    });
    assert_eq!(dimmer_at(late, [2.9, 5.0]), [0, 128]);
}

#[test]
fn the_show_message_lays_out_the_tempo_map_and_the_live_message_says_what_holds_at_the_playhead() {
    let mut show = program_that_doubles_its_tempo_at_beat_4();
    let mut program = show.programs()[0].clone();
    program.markers.push_back(Marker {
        id: Uuid::from_u128(0x3e),
        beat: 6.0,
        name: Some("Break".into()),
        bpm: None,
        meter: Some(Meter {
            numerator: MeterNumerator::try_from(3).unwrap(),
            denominator: MeterDenominator::Four,
        }),
    });
    show = show.edited(ShowEdit::PutProgram(program.clone())).unwrap();
    let (mut session, mut renderer) = session_with(show);
    let segment = |beat: f64, seconds: f64, bar: u32, bar_beat: f64, bpm: f64, numerator: u32| {
        json!({
            "beat": beat, "seconds": seconds, "bar": bar, "barBeat": bar_beat, "bpm": bpm,
            "meterNumerator": numerator, "meterDenominator": 4,
        })
    };
    // The meter at beat 6 cuts bar 2 short, and bar 3 starts there.
    assert_eq!(
        show_message_json(&session)["tempoMaps"][program.id.to_string()],
        json!([
            segment(0.0, 0.0, 1, 0.0, 60.0, 4),
            segment(4.0, 4.0, 2, 4.0, 120.0, 4),
            segment(6.0, 5.0, 3, 6.0, 120.0, 3),
        ])
    );
    // Beat 10 lies in bar 4, which starts at beat 9.
    session.respond(UI, &console_message(r#"{"kind":"seek","beat":10}"#));
    let live = live_json_at(&mut session, &mut renderer, Instant::now());
    let held = ["beat", "seconds", "bpm", "meterNumerator", "beatInBar"].map(|key| &live[key]);
    assert_eq!(json!(held), json!([10.0, 7.0, 120.0, 3, 1.0]));
}
