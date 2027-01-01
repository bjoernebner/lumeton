use crate::input_source::InputSource;
use crate::model::PlayMode;
use crate::runtime::clip::{ClipSource, CompiledClip, PlayingClip};
use serde::Serialize;
use std::collections::BTreeMap;
use ts_rs::TS;
use uuid::Uuid;

/// A launched row and the perform beat it starts on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PerformLaunch {
    pub row: usize,
    pub start: f64,
}

/// A launch that plays only while its key is held.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Flash {
    /// Only this source can let go of it.
    source: InputSource,
    /// The row that was pressed. The row of the launch may move on, through `next` and
    /// `previous` clips or a change of the show.
    held_row: usize,
    launch: PerformLaunch,
}

/// Takes effect at the perform beat `at`. Without a row it is a stop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaunchOrStop {
    pub at: f64,
    pub row: Option<usize>,
}

/// What the perform rows of one track do, as a pure function of the perform clock: the frame thread
/// only reads it, and the session gets the same answer for any instant.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TrackPerform {
    launch: Option<PerformLaunch>,
    waiting: Option<LaunchOrStop>,
    /// In the order they were pressed. The last one that still plays has the track, while launches
    /// go on underneath.
    flashes: Vec<Flash>,
}

impl TrackPerform {
    /// The launch below the flashes. One of a `once` clip stays here after the clip has ended; the
    /// track plays the arrangement then all the same.
    pub(crate) fn launch_at(&self, perform_beat: f64) -> Option<PerformLaunch> {
        match self.waiting {
            Some(waiting) if perform_beat >= waiting.at => waiting.row.map(|row| PerformLaunch {
                row,
                start: waiting.at,
            }),
            _ => self.launch,
        }
    }

    pub(crate) fn waiting_at(&self, perform_beat: f64) -> Option<LaunchOrStop> {
        self.waiting.filter(|waiting| perform_beat < waiting.at)
    }

    /// Carries the state over a change of the show. `launch` returns how a launch or flash goes on,
    /// `None` when it is over; `row` returns the new row of a waiting launch, `None` when its clip
    /// is gone.
    fn carry_over(
        &mut self,
        perform_beat: f64,
        launch: impl Fn(PerformLaunch) -> Option<PerformLaunch>,
        row: impl FnOnce(usize) -> Option<usize>,
    ) {
        self.launch = self.launch_at(perform_beat).and_then(&launch);
        self.waiting = self
            .waiting_at(perform_beat)
            .and_then(|waiting| match waiting.row {
                Some(launched) => row(launched).map(|row| LaunchOrStop {
                    row: Some(row),
                    ..waiting
                }),
                None => Some(waiting),
            });
        self.flashes.retain_mut(|flash| {
            launch(flash.launch)
                .map(|carried| flash.launch = carried)
                .is_some()
        });
    }

    /// Replaces a press that still waits. One that is due takes effect at once, so a late press
    /// still starts on the beat that just passed.
    pub(crate) fn launch_or_stop(&mut self, press: LaunchOrStop, perform_beat: f64) {
        let launch = self.launch_at(perform_beat);
        if press.at <= perform_beat {
            self.launch = press.row.map(|row| PerformLaunch {
                row,
                start: press.at,
            });
            self.waiting = None;
        } else {
            self.launch = launch;
            self.waiting = Some(press);
        }
    }

    /// Plays `row` over everything else until `source` lets go.
    pub(crate) fn flash(&mut self, source: InputSource, row: usize, perform_beat: f64) {
        self.release(source, row);
        self.flashes.push(Flash {
            source,
            held_row: row,
            launch: PerformLaunch {
                row,
                start: perform_beat,
            },
        });
    }

    /// Ends the flash of `source` on `row`.
    pub(crate) fn release(&mut self, source: InputSource, row: usize) {
        self.flashes
            .retain(|flash| !(flash.source == source && flash.held_row == row));
    }
}

/// A launch follows its clip by id when the rows change.
pub(crate) struct CompiledPerformClip {
    pub play: PlayMode,
    pub clip: CompiledClip,
}

#[derive(Default)]
pub(crate) struct CompiledPerform {
    pub clips: Vec<Option<CompiledPerformClip>>,
}

impl CompiledPerform {
    /// The row and clip that `launch` plays now. `None` once a `once` clip has ended, or for an
    /// empty row. A `next` clip leads to the filled row below, around to the top, a `previous` clip
    /// to the one above, around to the bottom, and that clip plays by its own mode.
    pub(crate) fn playing(
        &self,
        launch: PerformLaunch,
        perform_beat: f64,
    ) -> Option<(usize, PlayingClip<'_>)> {
        let rows = self.clips.len();
        let mut row = launch.row;
        let mut clip_beat = (perform_beat - launch.start).max(0.0);
        let mut round = 0.0;
        // The row and length of the clip before.
        let mut before = (launch.row, 0.0);
        // Two rounds at most: the first finds a clip that ends the chain or measures what repeats,
        // the second walks the rest.
        for _ in 0..=2 * rows {
            let placed = self.clips.get(row)?.as_ref()?;
            let length = placed.clip.length;
            let at = |clip_beat| {
                Some((
                    row,
                    PlayingClip {
                        clip: &placed.clip,
                        clip_beat,
                        source: ClipSource::Pad,
                    },
                ))
            };
            // Both ways come to `row` itself last, for a clip without another one.
            let following = match placed.play {
                PlayMode::Loop => return at(clip_beat.rem_euclid(length)),
                _ if clip_beat < length => return at(clip_beat),
                PlayMode::Once => return None,
                PlayMode::Next => self.first_filled(row + 1..=row + rows)?,
                PlayMode::Previous => self.first_filled((row..row + rows).rev())?,
            };
            clip_beat -= length;
            round += length;
            // A clip leads only to its neighbours, so a chain that never comes back to the launched
            // row ends up going to and fro between two clips.
            if following == launch.row {
                clip_beat = clip_beat.rem_euclid(round);
            } else if following == before.0 {
                clip_beat = clip_beat.rem_euclid(before.1 + length);
            }
            before = (row, length);
            row = following;
        }
        None
    }

    /// The first of `rows` with a clip. Rows past the last one count on from the top.
    fn first_filled(&self, mut rows: impl Iterator<Item = usize>) -> Option<usize> {
        rows.find_map(|row| {
            let row = row % self.clips.len();
            self.has_clip(row).then_some(row)
        })
    }

    pub(crate) fn has_clip(&self, row: usize) -> bool {
        self.clips.get(row).is_some_and(Option::is_some)
    }

    pub(crate) fn clip_id(&self, row: usize) -> Option<Uuid> {
        self.clips.get(row)?.as_ref().map(|placed| placed.clip.id)
    }

    pub(crate) fn row_of(&self, id: Uuid) -> Option<usize> {
        self.clips
            .iter()
            .position(|row| row.as_ref().is_some_and(|placed| placed.clip.id == id))
    }
}

/// The perform state of every track. Live state, empty after a show loads and after Stop.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PerformState {
    tracks: BTreeMap<Uuid, TrackPerform>,
}

impl PerformState {
    pub(crate) fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub(crate) fn track(&self, track_id: Uuid) -> Option<&TrackPerform> {
        self.tracks.get(&track_id)
    }

    pub(crate) fn launch_or_stop(
        &mut self,
        track_id: Uuid,
        press: LaunchOrStop,
        perform_beat: f64,
    ) {
        self.tracks
            .entry(track_id)
            .or_default()
            .launch_or_stop(press, perform_beat);
    }

    pub(crate) fn flash(
        &mut self,
        track_id: Uuid,
        source: InputSource,
        row: usize,
        perform_beat: f64,
    ) {
        self.tracks
            .entry(track_id)
            .or_default()
            .flash(source, row, perform_beat);
    }

    pub(crate) fn release(&mut self, track_id: Uuid, source: InputSource, row: usize) {
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.release(source, row);
        }
        self.drop_idle_tracks();
    }

    /// Once per track that a source flashes.
    pub(crate) fn flash_sources(&self) -> impl Iterator<Item = InputSource> {
        self.tracks
            .values()
            .flat_map(|track| track.flashes.iter().map(|flash| flash.source))
    }

    /// Ends every flash of the sources for which `gone` is true.
    pub(crate) fn let_go_of(&mut self, gone: impl Fn(InputSource) -> bool) {
        for track in self.tracks.values_mut() {
            track.flashes.retain(|flash| !gone(flash.source));
        }
        self.drop_idle_tracks();
    }

    /// Tracks without launches follow the arrangement and need no entry.
    fn drop_idle_tracks(&mut self) {
        self.tracks
            .retain(|_, track| *track != TrackPerform::default());
    }

    /// See [`TrackPerform::carry_over`].
    pub(crate) fn carry_over(
        &mut self,
        perform_beat: f64,
        launch: impl Fn(Uuid, PerformLaunch) -> Option<PerformLaunch>,
        row: impl Fn(Uuid, usize) -> Option<usize>,
    ) {
        for (track_id, track) in &mut self.tracks {
            track.carry_over(
                perform_beat,
                |launched| launch(*track_id, launched),
                |launched| row(*track_id, launched),
            );
        }
        self.drop_idle_tracks();
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct PerformNow<'a> {
    pub state: &'a PerformState,
    pub beat: f64,
}

impl PerformNow<'_> {
    /// The last pressed flash that still plays, or what plays underneath.
    pub(crate) fn playing<'c>(
        &self,
        track_id: Uuid,
        rows: &'c CompiledPerform,
    ) -> Option<(usize, PlayingClip<'c>)> {
        self.state
            .track(track_id)?
            .flashes
            .iter()
            .rev()
            .find_map(|flash| rows.playing(flash.launch, self.beat))
            .or_else(|| self.playing_underneath(track_id, rows))
    }

    /// What the track would play without its flashes.
    pub(crate) fn playing_underneath<'c>(
        &self,
        track_id: Uuid,
        rows: &'c CompiledPerform,
    ) -> Option<(usize, PlayingClip<'c>)> {
        let launch = self.state.track(track_id)?.launch_at(self.beat)?;
        rows.playing(launch, self.beat)
    }

    pub(crate) fn waiting(&self, track_id: Uuid) -> Option<LaunchOrStop> {
        self.state
            .track(track_id)
            .and_then(|track| track.waiting_at(self.beat))
    }
}

/// What a track's perform rows do now. A track without an entry follows the arrangement.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
pub struct TrackPerformView {
    pub track_id: Uuid,
    pub row: Option<usize>,
    /// The row that goes on underneath a held flash.
    pub covered_row: Option<usize>,
    /// In beats.
    pub clip_beat: Option<f64>,
    pub waiting: Option<PerformWaiting>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PerformWaiting {
    Launch { row: usize },
    Stop,
}

impl From<LaunchOrStop> for PerformWaiting {
    fn from(waiting: LaunchOrStop) -> Self {
        match waiting.row {
            Some(row) => Self::Launch { row },
            None => Self::Stop,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clip(play: PlayMode, length: f64) -> Option<CompiledPerformClip> {
        Some(CompiledPerformClip {
            play,
            clip: CompiledClip::of_length(length),
        })
    }

    /// Rows of 4 and 2 beats around an empty row.
    fn rows(play: PlayMode) -> CompiledPerform {
        CompiledPerform {
            clips: vec![clip(play, 4.0), None, clip(play, 2.0)],
        }
    }

    fn playing_at(perform: &CompiledPerform, row: usize, beat: f64) -> Option<(usize, f64)> {
        perform
            .playing(PerformLaunch { row, start: 8.0 }, beat)
            .map(|(row, playing)| (row, playing.clip_beat))
    }

    #[test]
    fn a_once_clip_plays_once_and_a_loop_clip_until_stopped() {
        let once = rows(PlayMode::Once);
        assert_eq!(playing_at(&once, 0, 11.0), Some((0, 3.0)));
        assert_eq!(playing_at(&once, 0, 12.0), None);
        let looping = rows(PlayMode::Loop);
        assert_eq!(playing_at(&looping, 0, 13.0), Some((0, 1.0)));
    }

    #[test]
    fn next_and_previous_clips_play_the_rows_in_their_order_and_skip_empty_rows() {
        let next = rows(PlayMode::Next);
        assert_eq!(playing_at(&next, 2, 9.0), Some((2, 1.0)));
        assert_eq!(playing_at(&next, 2, 10.0), Some((0, 0.0)));
        assert_eq!(playing_at(&next, 2, 13.5), Some((0, 3.5)));
        assert_eq!(playing_at(&next, 2, 14.0), Some((2, 0.0)));
        assert_eq!(
            playing_at(&next, 2, 8.0 + 6.0 * 1000.0 + 3.0),
            Some((0, 1.0))
        );
        let previous = CompiledPerform {
            clips: vec![
                clip(PlayMode::Previous, 4.0),
                None,
                clip(PlayMode::Previous, 2.0),
                clip(PlayMode::Previous, 1.0),
            ],
        };
        assert_eq!(playing_at(&previous, 2, 9.0), Some((2, 1.0)));
        assert_eq!(playing_at(&previous, 2, 10.0), Some((0, 0.0)));
        assert_eq!(playing_at(&previous, 2, 14.5), Some((3, 0.5)));
        assert_eq!(
            playing_at(&previous, 2, 8.0 + 7.0 * 1000.0 + 6.5),
            Some((3, 0.5))
        );
    }

    #[test]
    fn a_chain_that_turns_around_goes_to_and_fro_without_the_rows_it_came_from() {
        let turns = CompiledPerform {
            clips: vec![
                clip(PlayMode::Next, 4.0),
                clip(PlayMode::Next, 2.0),
                None,
                clip(PlayMode::Previous, 1.0),
            ],
        };
        assert_eq!(playing_at(&turns, 0, 14.5), Some((3, 0.5)));
        assert_eq!(playing_at(&turns, 0, 15.0), Some((1, 0.0)));
        assert_eq!(playing_at(&turns, 0, 17.0), Some((3, 0.0)));
        assert_eq!(
            playing_at(&turns, 0, 12.0 + 3.0 * 100_000.0 + 1.5),
            Some((1, 1.5))
        );
    }

    #[test]
    fn a_chain_of_next_clips_ends_on_a_once_clip_and_holds_on_a_loop_clip() {
        let ends = CompiledPerform {
            clips: vec![clip(PlayMode::Next, 4.0), clip(PlayMode::Once, 2.0)],
        };
        assert_eq!(playing_at(&ends, 0, 13.0), Some((1, 1.0)));
        assert_eq!(playing_at(&ends, 0, 14.0), None);
        let holds = CompiledPerform {
            clips: vec![
                clip(PlayMode::Next, 4.0),
                None,
                clip(PlayMode::Loop, 2.0),
                clip(PlayMode::Next, 1.0),
            ],
        };
        assert_eq!(playing_at(&holds, 0, 12.5), Some((2, 0.5)));
        assert_eq!(playing_at(&holds, 0, 19.0), Some((2, 1.0)));
        assert_eq!(playing_at(&holds, 3, 9.5), Some((0, 0.5)));
        assert_eq!(playing_at(&holds, 3, 13.0), Some((2, 0.0)));
    }

    #[test]
    fn a_single_next_or_previous_clip_repeats() {
        for play in [PlayMode::Next, PlayMode::Previous] {
            let alone = CompiledPerform {
                clips: vec![None, clip(play, 4.0)],
            };
            assert_eq!(playing_at(&alone, 1, 13.0), Some((1, 1.0)), "{play:?}");
        }
    }

    #[test]
    fn an_empty_row_plays_nothing() {
        assert_eq!(playing_at(&rows(PlayMode::Loop), 1, 9.0), None);
    }

    #[test]
    fn a_launch_waits_for_its_beat_and_replaces_one_that_still_waits() {
        let mut track = TrackPerform::default();
        track.launch_or_stop(
            LaunchOrStop {
                at: 8.0,
                row: Some(0),
            },
            7.5,
        );
        assert_eq!(track.launch_at(7.9), None);
        assert_eq!(
            track.waiting_at(7.9),
            Some(LaunchOrStop {
                at: 8.0,
                row: Some(0)
            })
        );
        assert_eq!(
            track.launch_at(8.0),
            Some(PerformLaunch { row: 0, start: 8.0 })
        );

        track.launch_or_stop(
            LaunchOrStop {
                at: 12.0,
                row: Some(2),
            },
            11.5,
        );
        track.launch_or_stop(
            LaunchOrStop {
                at: 12.0,
                row: None,
            },
            11.6,
        );
        assert_eq!(
            track.launch_at(11.9),
            Some(PerformLaunch { row: 0, start: 8.0 })
        );
        assert_eq!(track.launch_at(12.0), None);
    }

    #[test]
    fn a_launch_on_a_beat_that_passed_takes_effect_at_once() {
        let mut track = TrackPerform::default();
        track.launch_or_stop(
            LaunchOrStop {
                at: 8.0,
                row: Some(2),
            },
            8.2,
        );
        assert_eq!(
            track.launch_at(8.2),
            Some(PerformLaunch { row: 2, start: 8.0 })
        );
        assert_eq!(track.waiting_at(8.2), None);
    }

    const MOUSE: InputSource = InputSource::LocalClient(1);
    const BROWSER: InputSource = InputSource::RemoteClient(2);
    const TRACK: Uuid = Uuid::from_u128(1);

    /// Row 0 of [`rows`], launched at beat 8.
    fn launched_at_8() -> PerformState {
        let mut state = PerformState::default();
        let press = LaunchOrStop {
            at: 8.0,
            row: Some(0),
        };
        state.launch_or_stop(TRACK, press, 8.0);
        state
    }

    /// The row and clip beat at each of `beats`.
    fn plays<const N: usize>(
        state: &PerformState,
        rows: &CompiledPerform,
        beats: [f64; N],
    ) -> [Option<(usize, f64)>; N] {
        beats.map(|beat| {
            PerformNow { state, beat }
                .playing(TRACK, rows)
                .map(|(row, playing)| (row, playing.clip_beat))
        })
    }

    #[test]
    fn after_a_flash_the_track_plays_what_it_would_play_without_it() {
        // (play mode, at the press, at the release two beats later)
        for (play, before, after) in [
            (PlayMode::Loop, Some((0, 3.0)), Some((0, 1.0))),
            (PlayMode::Next, Some((0, 3.0)), Some((2, 1.0))),
            (PlayMode::Once, Some((0, 3.0)), None),
        ] {
            let rows = rows(play);
            let mut state = launched_at_8();
            assert_eq!(plays(&state, &rows, [11.0]), [before], "{play:?}");
            state.flash(TRACK, MOUSE, 2, 11.0);
            assert_eq!(plays(&state, &rows, [11.0]), [Some((2, 0.0))], "{play:?}");
            state.release(TRACK, MOUSE, 2);
            assert_eq!(plays(&state, &rows, [13.0]), [after], "{play:?}");
        }
    }

    #[test]
    fn a_launch_or_stop_works_underneath_a_flash_and_leaves_it() {
        let rows = rows(PlayMode::Loop);
        // (pressed underneath, plays after the release)
        for (row, after) in [(Some(0), Some((0, 1.0))), (None, None)] {
            // The press comes before or during the flash.
            for flash_first in [true, false] {
                let mut state = launched_at_8();
                let press = LaunchOrStop { at: 10.0, row };
                if flash_first {
                    state.flash(TRACK, MOUSE, 2, 9.5);
                    state.launch_or_stop(TRACK, press, 9.6);
                } else {
                    state.launch_or_stop(TRACK, press, 9.5);
                    state.flash(TRACK, MOUSE, 2, 9.5);
                }
                assert_eq!(
                    plays(&state, &rows, [9.75, 10.75]),
                    [Some((2, 0.25)), Some((2, 1.25))]
                );
                state.release(TRACK, MOUSE, 2);
                assert_eq!(plays(&state, &rows, [11.0]), [after], "{row:?}");
            }
        }
    }

    #[test]
    fn a_once_flash_that_ends_while_held_gives_the_track_back_at_once() {
        let rows = CompiledPerform {
            clips: vec![clip(PlayMode::Loop, 4.0), None, clip(PlayMode::Once, 2.0)],
        };
        let mut state = launched_at_8();
        state.flash(TRACK, MOUSE, 2, 9.0);
        assert_eq!(
            plays(&state, &rows, [10.5, 11.0]),
            [Some((2, 1.5)), Some((0, 3.0))]
        );
    }

    #[test]
    fn a_flash_ends_only_when_the_source_that_holds_it_lets_go_of_its_row() {
        let rows = rows(PlayMode::Loop);
        let mut state = PerformState::default();
        state.flash(TRACK, MOUSE, 0, 8.0);
        state.flash(TRACK, BROWSER, 2, 8.0);
        state.release(TRACK, MOUSE, 2);
        state.release(TRACK, BROWSER, 0);
        assert_eq!(plays(&state, &rows, [9.0]), [Some((2, 1.0))]);
        state.let_go_of(|source| source == BROWSER);
        assert_eq!(plays(&state, &rows, [9.0]), [Some((0, 1.0))]);
        state.release(TRACK, MOUSE, 0);
        assert!(state.is_empty());
    }
}
