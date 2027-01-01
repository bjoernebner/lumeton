//! A fixed show must keep producing the same DMX output: two dimmers, an eight-cell bar and a
//! moving head with curves, fades, a grid with empty cells, a zone and two blend modes. Each
//! snapshot lists the non-zero rows of the universe, 16 channels per row.

use super::common;

use crate::session::{FrameRenderer, Session};
use common::{UI, console_message, session_start};
use std::fmt::Write;

/// Fractional beats catch phase errors, those near 4, 96 and 176 lie in fades, and the late ones
/// reach the last keys.
const BEATS: [f64; 20] = [
    0.0, 0.25, 1.33, 2.0, 4.0, 7.9, 16.5, 31.6, 48.0, 63.25, 90.0, 95.5, 100.0, 128.0, 140.75,
    159.9, 170.0, 175.0, 184.0, 191.5,
];

const CHANNELS_PER_ROW: usize = 16;

fn write_universe(text: &mut String, beat: f64, renderer: &mut FrameRenderer) {
    writeln!(text, "beat {beat}").unwrap();
    for (row, channels) in common::light_now(renderer)
        .bytes()
        .chunks(CHANNELS_PER_ROW)
        .enumerate()
    {
        if channels.iter().all(|&value| value == 0) {
            continue;
        }
        let values: Vec<String> = channels.iter().map(|value| format!("{value:>3}")).collect();
        let first_channel = row * CHANNELS_PER_ROW + 1;
        writeln!(text, "  {first_channel:>3}: {}", values.join(" ")).unwrap();
    }
}

#[test]
fn the_light_of_the_reference_show_is_stable() {
    // Cargo runs tests from the crate directory.
    let (mut session, mut renderer) =
        Session::open("src/tests/shows/light_reference.lum", session_start()).unwrap();
    let mut text = String::new();
    for beat in BEATS {
        session.respond(
            UI,
            &console_message(&format!(r#"{{"kind":"seek","beat":{beat}}}"#)),
        );
        write_universe(&mut text, beat, &mut renderer);
    }
    insta::assert_snapshot!(text);
}
