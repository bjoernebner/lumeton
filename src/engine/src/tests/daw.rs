//! What the notes of a DAW do: each holds its pad or cue for as long as it sounds.

use super::common;
use super::perform_launch::session_with_pads;

use crate::midi::{MidiInput, MidiMessage};
use crate::session::{FrameRenderer, Session};
use common::{applied, live_json, show_json};
use serde_json::{Value, json};
use std::time::Instant;

/// Row 2 as DAWs with C3 = 60 call it.
const C_SHARP_1: u8 = 37;
const CUE_CHANNEL: u8 = 16;

fn daw() -> MidiInput {
    MidiInput::Port {
        name: "loopMIDI Port".into(),
    }
}

fn choose_daw(session: &mut Session, input: &Value) {
    applied(
        session,
        "prefs.put",
        &json!({
            "tickHz": 44.0,
            "lightAheadMs": 30,
            "dmxOutputs": [],
            "programControl": {"input": null, "channels": {"kind": "omni"}},
            "dawInput": input,
            "tempo": "markers",
            "controllers": [],
            "remoteAccess": false
        }),
    );
}

/// The pads of [`session_with_pads`] with the channels of their tracks, `All Dim` first.
struct Daw {
    session: Session,
    renderer: FrameRenderer,
    dim: String,
    dim_channel: u8,
    color: String,
    color_channel: u8,
}

impl Daw {
    fn new() -> Self {
        let (mut session, renderer, dim, color) = session_with_pads();
        choose_daw(
            &mut session,
            &json!({"kind": "port", "name": "loopMIDI Port"}),
        );
        let show = show_json(&session);
        let tracks = show["programs"][0]["tracks"].as_array().unwrap();
        let channel_of = |id: &str| {
            let place = tracks.iter().position(|track| track["id"] == id).unwrap();
            u8::try_from(place + 1).unwrap()
        };
        Self {
            dim_channel: channel_of(&dim),
            color_channel: channel_of(&color),
            session,
            renderer,
            dim,
            color,
        }
    }

    fn send(&mut self, bytes: &[u8]) {
        let message = MidiMessage::parse(bytes).unwrap();
        self.session.handle_midi(&daw(), message, Instant::now());
    }

    fn note_on(&mut self, channel: u8, note: u8) {
        self.send(&[0x90 + channel - 1, note, 100]);
    }

    fn note_off(&mut self, channel: u8, note: u8) {
        self.send(&[0x80 + channel - 1, note, 0]);
    }

    /// [`Self::played`] after a frame has gone out.
    fn held(&mut self) -> Vec<(String, u64)> {
        self.session.frame_rendered();
        self.played()
    }

    /// The tracks that play a pad in a frame now, with its row counted from 0, sorted.
    fn played(&mut self) -> Vec<(String, u64)> {
        let live = live_json(&mut self.session, &mut self.renderer);
        let mut held: Vec<(String, u64)> = live["performs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|view| {
                let track = view["trackId"].as_str().unwrap().to_owned();
                (track, view["row"].as_u64().unwrap())
            })
            .collect();
        held.sort();
        held
    }

    fn both_in_row_2(&self) -> Vec<(String, u64)> {
        let mut both = vec![(self.dim.clone(), 1), (self.color.clone(), 1)];
        both.sort();
        both
    }
}

#[test]
fn a_note_holds_the_pad_of_its_channel_and_row_and_channel_16_the_whole_row() {
    let mut daw = Daw::new();
    daw.note_on(daw.dim_channel, C_SHARP_1);
    assert_eq!(daw.held(), [(daw.dim.clone(), 1)]);
    daw.note_off(daw.dim_channel, C_SHARP_1);
    assert_eq!(daw.held(), []);

    daw.note_on(CUE_CHANNEL, C_SHARP_1);
    assert_eq!(daw.held(), daw.both_in_row_2());
    daw.note_off(CUE_CHANNEL, C_SHARP_1);
    assert_eq!(daw.held(), []);
}

#[test]
fn a_looped_note_shows_no_frame_without_its_pad() {
    let mut daw = Daw::new();
    daw.note_on(daw.dim_channel, C_SHARP_1);
    daw.note_off(daw.dim_channel, C_SHARP_1);
    assert_eq!(daw.played(), [(daw.dim.clone(), 1)]);
    daw.note_on(daw.dim_channel, C_SHARP_1);
    assert_eq!(daw.held(), [(daw.dim.clone(), 1)]);
}

#[test]
fn all_notes_off_ends_the_notes_of_its_channel_with_the_next_frame() {
    for controller in [120, 123] {
        let mut daw = Daw::new();
        daw.note_on(daw.dim_channel, C_SHARP_1);
        daw.note_on(daw.color_channel, C_SHARP_1);
        let status = 0xB0 + daw.dim_channel - 1;
        // Reset All Controllers ends no note.
        daw.send(&[status, 121, 0]);
        assert_eq!(daw.held(), daw.both_in_row_2());
        daw.send(&[status, controller, 0]);
        assert_eq!(daw.played(), daw.both_in_row_2());
        assert_eq!(daw.held(), [(daw.color.clone(), 1)], "{controller}");
    }
}

#[test]
fn a_note_without_a_clip_does_nothing_and_leaves_the_transport_stopped() {
    let mut daw = Daw::new();
    // An empty place, a row below the first, a row and a track past the show.
    for (channel, note) in [
        (daw.color_channel, 36),
        (daw.dim_channel, 35),
        (daw.dim_channel, 127),
        (15, C_SHARP_1),
        (CUE_CHANNEL, 90),
    ] {
        daw.note_on(channel, note);
        let live = live_json(&mut daw.session, &mut daw.renderer);
        assert_eq!(live["playing"], false, "channel {channel}, note {note}");
        assert_eq!(live["performs"], json!([]));
    }
}

#[test]
fn a_cue_note_and_a_pad_note_on_the_same_row_end_each_on_their_own() {
    let mut daw = Daw::new();
    daw.note_on(daw.dim_channel, C_SHARP_1);
    daw.note_on(CUE_CHANNEL, C_SHARP_1);
    daw.note_off(CUE_CHANNEL, C_SHARP_1);
    assert_eq!(daw.held(), [(daw.dim.clone(), 1)]);

    daw.note_on(CUE_CHANNEL, C_SHARP_1);
    daw.note_off(daw.dim_channel, C_SHARP_1);
    assert_eq!(daw.held(), daw.both_in_row_2());
}

#[test]
fn a_note_ends_its_pad_even_after_the_track_moved_to_another_channel() {
    let mut daw = Daw::new();
    daw.note_on(daw.dim_channel, C_SHARP_1);
    let show = show_json(&daw.session);
    let groups = show["groups"].as_array().unwrap();
    let (dim_group, last) = (&groups[usize::from(daw.dim_channel) - 1], groups.len() - 1);
    let body = json!({"id": dim_group["id"], "index": last});
    applied(&mut daw.session, "group.move", &body);
    assert_eq!(daw.held(), [(daw.dim.clone(), 1)]);
    daw.note_off(daw.dim_channel, C_SHARP_1);
    assert_eq!(daw.held(), []);
}

#[test]
fn what_the_notes_hold_ends_when_the_input_goes_away_or_is_changed() {
    let mut daw = Daw::new();
    daw.note_on(daw.dim_channel, C_SHARP_1);
    daw.session
        .follow_connected_inputs(|input| *input == self::daw(), Instant::now());
    assert_eq!(daw.held(), [(daw.dim.clone(), 1)]);
    daw.session
        .follow_connected_inputs(|_| false, Instant::now());
    assert_eq!(daw.held(), []);

    daw.note_on(daw.dim_channel, C_SHARP_1);
    choose_daw(&mut daw.session, &Value::Null);
    assert_eq!(daw.held(), []);
}
