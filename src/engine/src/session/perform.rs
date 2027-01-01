//! Launches, flashes and stops perform clips, and keeps launches on their clips when the show
//! changes.

use super::{InputSource, RendererUpdate, Session};
use crate::model::{Program, Track};
use crate::runtime::{LaunchOrStop, LiveProgram, PerformLaunch, PerformNow, PerformState};
use std::sync::Arc;
use std::time::Instant;
use uuid::Uuid;

impl Session {
    /// No row stops the track.
    pub(super) fn launch_or_stop(&mut self, track_id: Uuid, row: Option<usize>, now: Instant) {
        let press = LaunchOrStop {
            at: self.clock.launch_beat(now),
            row,
        };
        let mut perform = (*self.perform).clone();
        perform.launch_or_stop(track_id, press, self.clock.perform_beat(now));
        self.replace_perform(perform);
    }

    /// Plays the clip in `row` at once and over everything else until `source` lets go. Without a
    /// track it flashes the row in every track that has a clip there, as a cue key does.
    pub(super) fn flash(
        &mut self,
        source: InputSource,
        track_id: Option<Uuid>,
        row: usize,
        now: Instant,
    ) {
        let beat = self.clock.perform_beat(now);
        let mut perform = (*self.perform).clone();
        for track in self.active_tracks(track_id) {
            if self
                .live_program
                .track(track.id)
                .is_some_and(|live| live.perform.has_clip(row))
            {
                perform.flash(track.id, source, row, beat);
            }
        }
        self.replace_perform(perform);
    }

    /// Ends the flash of `source` on this row, without a track in every track.
    pub(super) fn release(&mut self, source: InputSource, track_id: Option<Uuid>, row: usize) {
        let mut perform = (*self.perform).clone();
        for track in self.active_tracks(track_id) {
            perform.release(track.id, source, row);
        }
        if perform != *self.perform {
            self.replace_perform(perform);
        }
    }

    /// Ends every flash of the sources for which `gone` is true.
    pub(super) fn let_go_of_flashes(&mut self, gone: impl Fn(InputSource) -> bool) {
        let mut perform = (*self.perform).clone();
        perform.let_go_of(gone);
        if perform != *self.perform {
            self.replace_perform(perform);
        }
    }

    /// One track of the active program, or all of them.
    fn active_tracks(&self, track_id: Option<Uuid>) -> impl Iterator<Item = &Track> {
        self.active_program()
            .into_iter()
            .flat_map(|program| program.tracks.iter())
            .filter(move |track| track_id.is_none_or(|id| id == track.id))
    }

    /// Launches `row` in every track on one beat, or stops the tracks that have no clip there.
    /// Tracks that are idle anyway stay as they are, so their Stop key does not blink.
    pub(super) fn launch_or_stop_all(&mut self, row: Option<usize>, now: Instant) {
        let at = self.clock.launch_beat(now);
        let beat = self.clock.perform_beat(now);
        let before = PerformNow {
            state: &self.perform,
            beat,
        };
        let mut perform = (*self.perform).clone();
        for track in self.active_tracks(None) {
            let Some(live) = self.live_program.track(track.id) else {
                continue;
            };
            let launch = row.filter(|row| live.perform.has_clip(*row));
            let busy = before.playing_underneath(track.id, &live.perform).is_some()
                || before.waiting(track.id).is_some();
            if launch.is_some() || busy {
                perform.launch_or_stop(track.id, LaunchOrStop { at, row: launch }, beat);
            }
        }
        self.replace_perform(perform);
    }

    pub(super) fn replace_perform(&mut self, perform: PerformState) {
        self.perform = Arc::new(perform);
        self.send_to_renderer(RendererUpdate::Perform(Arc::clone(&self.perform)));
    }

    pub(super) fn active_program(&self) -> Option<&Program> {
        self.current_show()
            .programs()
            .iter()
            .find(|program| program.id == self.active_program)
    }

    /// Lets launches and flashes follow their clips when the rows change, so moving a pad keeps the
    /// light as it is. A launch in a chain of `next` and `previous` clips moves on to the clip that
    /// plays now. One that plays nothing before or after the change is over, so a finished `once`
    /// clip does not come back. `None` when nothing changes.
    pub(super) fn perform_carried_over(
        &self,
        after: &LiveProgram,
        now: Instant,
    ) -> Option<PerformState> {
        if self.perform.is_empty() {
            return None;
        }
        let before = &self.live_program;
        let beat = self.clock.perform_beat(now);
        let row_after = |track_id, row| {
            let id = before.track(track_id)?.perform.clip_id(row)?;
            after.track(track_id)?.perform.row_of(id)
        };
        let mut perform = (*self.perform).clone();
        perform.carry_over(
            beat,
            |track_id, launch| {
                let (row, playing) = before.track(track_id)?.perform.playing(launch, beat)?;
                let moved = PerformLaunch {
                    row: row_after(track_id, row)?,
                    start: beat - playing.clip_beat,
                };
                let plays = after
                    .track(track_id)?
                    .perform
                    .playing(moved, beat)
                    .is_some();
                plays.then_some(moved)
            },
            row_after,
        );
        (perform != *self.perform).then_some(perform)
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::*;
    use super::*;
    use crate::model::{PerformClip, PlayMode};
    use crate::session::Reply;
    use std::time::Duration;

    /// A perform clip in row 1, row 0 empty.
    fn session_with_perform_row() -> Session {
        let mut session = session_with_percent_control();
        let mut program = session.history.present().programs()[0].clone();
        let mut drop = program.tracks[0].arrangement_clips[0].clip.clone();
        drop.id = Uuid::from_u128(30);
        drop.length = 4.0;
        program.tracks[0].perform_clips = imbl::Vector::from(vec![
            None,
            Some(PerformClip {
                play: PlayMode::Loop,
                clip: drop,
            }),
        ]);
        let body = serde_json::to_string(&program).unwrap();
        let response = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"put","op":"program.put","body":{body}}}"#
        ));
        assert!(matches!(response.reply, Reply::Ack(ack) if ack.ok));
        session
    }

    #[test]
    fn a_launch_waits_for_the_next_beat_and_stays_out_of_the_show() {
        let mut session = session_with_perform_row();
        let start = Instant::now();
        session.respond_at(UI, &console_message(r#"{"kind":"play"}"#), start);
        let map = session.clock.tempo_map().clone();
        let show_before = session.history.present().clone();
        let late = start + Duration::from_secs_f64(map.seconds_at(0.6));
        let response = session.respond_at(
            UI,
            &console_message(&format!(
                r#"{{"kind":"performLaunch","trackId":"{TRACK}","row":1,"flash":false}}"#
            )),
            late,
        );
        assert!(!response.news.show);
        assert_eq!(session.history.present(), &show_before);
        let perform_beat = session.clock.perform_beat(late);
        let track = session.perform.track(TRACK).expect("track");
        assert_eq!(
            track.waiting_at(perform_beat).map(|waiting| waiting.row),
            Some(Some(1))
        );
        let on_beat = session.clock.launch_beat(late);
        assert!((on_beat - 1.0).abs() < 1e-9);
        assert_eq!(track.launch_at(on_beat).map(|launch| launch.row), Some(1));

        session.respond_at(UI, &console_message(r#"{"kind":"stop"}"#), late);
        assert_eq!(session.perform.track(TRACK), None);
    }

    fn perform_rows(session: &Session) -> Vec<Option<PerformClip>> {
        session.history.present().programs()[0].tracks[0]
            .perform_clips
            .iter()
            .cloned()
            .collect()
    }

    fn playing_as(play: PlayMode, clips: Vec<Option<PerformClip>>) -> Vec<Option<PerformClip>> {
        clips
            .into_iter()
            .map(|row| row.map(|placed| PerformClip { play, ..placed }))
            .collect()
    }

    fn put_perform_rows(session: &mut Session, clips: Vec<Option<PerformClip>>) {
        let mut program = session.history.present().programs()[0].clone();
        program.tracks[0].perform_clips = imbl::Vector::from(clips);
        let body = serde_json::to_string(&program).unwrap();
        let response = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"put","op":"program.put","body":{body}}}"#
        ));
        assert!(matches!(response.reply, Reply::Ack(ack) if ack.ok));
    }

    /// Launches row 1 and pauses in the same instant. The perform clock stands while paused, so
    /// these tests do not depend on the wall clock.
    fn paused_with_launched_row(play: PlayMode) -> Session {
        let mut session = session_with_perform_row();
        let clips = perform_rows(&session);
        put_perform_rows(&mut session, playing_as(play, clips));
        let now = Instant::now();
        session.respond_at(
            UI,
            &console_message(&format!(
                r#"{{"kind":"performLaunch","trackId":"{TRACK}","row":1,"flash":false}}"#
            )),
            now,
        );
        session.respond_at(UI, &console_message(r#"{"kind":"pause"}"#), now);
        session
    }

    fn play_beats(session: &mut Session, beats: f64) {
        let start = Instant::now();
        let seconds = session.clock.tempo_map().seconds_at(beats);
        session.respond_at(UI, &console_message(r#"{"kind":"play"}"#), start);
        session.respond_at(
            UI,
            &console_message(r#"{"kind":"pause"}"#),
            start + Duration::from_secs_f64(seconds),
        );
    }

    fn playing_row(session: &Session) -> Option<usize> {
        playing_row_at(session, Instant::now())
    }

    fn playing_row_at(session: &Session, now: Instant) -> Option<usize> {
        let rows = &session.live_program.track(TRACK)?.perform;
        PerformNow {
            state: &session.perform,
            beat: session.clock.perform_beat(now),
        }
        .playing(TRACK, rows)
        .map(|(row, _)| row)
    }

    #[test]
    fn an_ended_once_clip_stays_ended_when_its_place_switches_to_loop() {
        let mut session = paused_with_launched_row(PlayMode::Once);
        assert_eq!(playing_row(&session), Some(1));
        play_beats(&mut session, 8.0);
        assert_eq!(playing_row(&session), None);
        let clips = perform_rows(&session);
        put_perform_rows(&mut session, playing_as(PlayMode::Loop, clips));
        assert_eq!(session.perform.track(TRACK), None);
    }

    #[test]
    fn a_launch_that_still_plays_survives_a_show_change() {
        let mut session = paused_with_launched_row(PlayMode::Loop);
        let clips = perform_rows(&session);
        put_perform_rows(&mut session, playing_as(PlayMode::Once, clips));
        assert_eq!(playing_row(&session), Some(1));
    }

    #[test]
    fn a_deleted_clip_stops_its_track_and_stays_stopped_when_it_comes_back() {
        let mut session = paused_with_launched_row(PlayMode::Loop);
        let clips = perform_rows(&session);
        put_perform_rows(&mut session, Vec::new());
        assert_eq!(session.perform.track(TRACK), None);
        put_perform_rows(&mut session, clips);
        assert_eq!(playing_row(&session), None);
    }

    /// The clip of [`session_with_perform_row`] and a second one with its own id.
    fn drop_and_other(session: &Session) -> (PerformClip, PerformClip) {
        let drop = perform_rows(session)[1].clone().expect("drop clip");
        let mut other = drop.clone();
        other.clip.id = Uuid::from_u128(31);
        (drop, other)
    }

    #[test]
    fn a_launch_follows_its_clip_to_another_row() {
        let mut session = paused_with_launched_row(PlayMode::Loop);
        let (drop, other) = drop_and_other(&session);
        put_perform_rows(&mut session, vec![Some(drop), Some(other)]);
        assert_eq!(playing_row(&session), Some(0));
    }

    #[test]
    fn a_chain_of_next_clips_goes_on_where_it_is_when_another_place_changes() {
        let mut session = session_with_perform_row();
        let (drop, other) = drop_and_other(&session);
        let chain = vec![None, Some(drop), Some(other)];
        put_perform_rows(&mut session, playing_as(PlayMode::Next, chain.clone()));
        let now = Instant::now();
        session.respond_at(
            UI,
            &console_message(&format!(
                r#"{{"kind":"performLaunch","trackId":"{TRACK}","row":1,"flash":false}}"#
            )),
            now,
        );
        session.respond_at(UI, &console_message(r#"{"kind":"pause"}"#), now);
        play_beats(&mut session, 5.0);
        let mut changed = playing_as(PlayMode::Next, chain);
        if let Some(Some(first)) = changed.get_mut(1) {
            first.play = PlayMode::Loop;
        }
        put_perform_rows(&mut session, changed);
        assert_eq!(playing_row(&session), Some(2));
    }

    #[test]
    fn a_waiting_launch_follows_its_clip_to_another_row() {
        let mut session = session_with_perform_row();
        let (drop, other) = drop_and_other(&session);
        let start = Instant::now();
        session.respond_at(UI, &console_message(r#"{"kind":"play"}"#), start);
        let map = session.clock.tempo_map().clone();
        let late = start + Duration::from_secs_f64(map.seconds_at(0.5));
        session.respond_at(
            UI,
            &console_message(&format!(
                r#"{{"kind":"performLaunch","trackId":"{TRACK}","row":1,"flash":false}}"#
            )),
            late,
        );
        put_perform_rows(&mut session, vec![Some(other), None, Some(drop)]);
        let waiting = session
            .perform
            .track(TRACK)
            .and_then(|track| track.waiting_at(session.clock.perform_beat(late)));
        assert_eq!(waiting.map(|waiting| waiting.row), Some(Some(2)));
    }

    #[test]
    fn a_flash_plays_from_the_press_until_its_pad_or_cue_key_is_let_go() {
        let pad = |flash| {
            (
                format!(
                    r#"{{"kind":"performLaunch","trackId":"{TRACK}","row":1,"flash":{flash}}}"#
                ),
                format!(r#"{{"kind":"performRelease","trackId":"{TRACK}","row":1}}"#),
            )
        };
        let cue = |flash| {
            (
                format!(r#"{{"kind":"performCueLaunch","row":1,"flash":{flash}}}"#),
                r#"{"kind":"performCueRelease","row":1}"#.to_owned(),
            )
        };
        // Pressed half a beat in: a flash plays from the press to the release, a start waits for
        // the beat and plays on.
        for (flash, at_press, after_release) in [(true, Some(1), None), (false, None, Some(1))] {
            for (launch, release) in [pad(flash), cue(flash)] {
                let mut session = session_with_perform_row();
                let start = Instant::now();
                session.respond_at(UI, &console_message(r#"{"kind":"play"}"#), start);
                let map = session.clock.tempo_map().clone();
                let at = |beats| start + Duration::from_secs_f64(map.seconds_at(beats));

                session.respond_at(UI, &console_message(&launch), at(0.5));
                assert_eq!(playing_row_at(&session, at(0.5)), at_press, "{launch}");
                session.respond_at(UI, &console_message(&release), at(0.7));
                assert_eq!(
                    playing_row_at(&session, at(1.5)),
                    after_release,
                    "{release}"
                );
            }
        }
    }

    #[test]
    fn a_held_chain_of_next_clips_ends_on_the_release_of_its_row_after_a_show_change() {
        let mut session = session_with_perform_row();
        let (drop, other) = drop_and_other(&session);
        let chain = vec![None, Some(drop), Some(other)];
        put_perform_rows(&mut session, playing_as(PlayMode::Next, chain.clone()));
        let now = Instant::now();
        session.respond_at(
            UI,
            &console_message(&format!(
                r#"{{"kind":"performLaunch","trackId":"{TRACK}","row":1,"flash":true}}"#
            )),
            now,
        );
        session.respond_at(UI, &console_message(r#"{"kind":"pause"}"#), now);
        play_beats(&mut session, 5.0);
        put_perform_rows(&mut session, playing_as(PlayMode::Loop, chain));
        assert_eq!(playing_row(&session), Some(2));

        let release = |row| {
            console_message(&format!(
                r#"{{"kind":"performRelease","trackId":"{TRACK}","row":{row}}}"#
            ))
        };
        session.respond(UI, &release(2));
        assert_eq!(playing_row(&session), Some(2));
        session.respond(UI, &release(1));
        assert_eq!(session.perform.track(TRACK), None);
    }

    #[test]
    fn an_empty_perform_row_cannot_be_launched() {
        let mut session = session_with_perform_row();
        let response = session.respond(
            UI,
            &console_message(&format!(
                r#"{{"kind":"performLaunch","trackId":"{TRACK}","row":0,"flash":false}}"#
            )),
        );
        assert!(matches!(
            &response.reply,
            Reply::Error { message } if message.contains("holds no perform clip")
        ));
        assert_eq!(session.perform.track(TRACK), None);
    }

    fn cue_message(row: usize) -> String {
        console_message(&format!(
            r#"{{"kind":"performCueLaunch","row":{row},"flash":false}}"#
        ))
    }

    #[test]
    fn a_cue_launches_its_row_and_stops_a_track_without_a_clip_there() {
        let mut session = session_with_perform_row();
        session.respond(UI, &cue_message(1));
        assert_eq!(playing_row(&session), Some(1));
        session.respond(UI, &cue_message(0));
        assert_eq!(playing_row(&session), None);
    }

    #[test]
    fn a_cue_leaves_a_track_alone_that_neither_plays_nor_waits() {
        let mut session = session_with_perform_row();
        session.respond(UI, &cue_message(5));
        assert_eq!(session.perform.track(TRACK), None);

        // A flash over an idle track gives the cue nothing to stop.
        let start = Instant::now();
        let flash = r#"{"kind":"performCueLaunch","row":1,"flash":true}"#;
        session.respond_at(UI, &console_message(flash), start);
        let between_beats =
            start + Duration::from_secs_f64(session.clock.tempo_map().seconds_at(0.5));
        session.respond_at(UI, &cue_message(5), between_beats);
        let beat = session.clock.perform_beat(between_beats);
        let track = session.perform.track(TRACK).expect("the flash is held");
        assert_eq!(track.waiting_at(beat), None);
    }

    #[test]
    fn a_cue_flash_leaves_a_track_alone_without_a_clip_in_its_row() {
        let mut session = session_with_perform_row();
        session.respond(UI, &cue_message(1));
        session.respond(
            UI,
            &console_message(r#"{"kind":"performCueLaunch","row":0,"flash":true}"#),
        );
        assert_eq!(playing_row(&session), Some(1));
    }

    #[test]
    fn a_cue_launches_only_in_the_tracks_of_the_active_program() {
        let mut session = session_with_perform_row();
        let other_track = Uuid::from_u128(41);
        let mut other = session.history.present().programs()[0].clone();
        other.id = Uuid::from_u128(40);
        for track in other.tracks.iter_mut() {
            track.id = Uuid::new_v4();
        }
        other.tracks[0].id = other_track;
        other.tracks[0].arrangement_clips.clear();
        if let Some(Some(placed)) = other.tracks[0].perform_clips.get_mut(1) {
            placed.clip.id = Uuid::from_u128(42);
        }
        let body = serde_json::to_string(&other).unwrap();
        let response = session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"put","op":"program.put","body":{body}}}"#
        ));
        assert!(
            matches!(&response.reply, Reply::Ack(ack) if ack.ok),
            "{:?}",
            response.reply
        );

        session.respond(UI, &cue_message(1));
        assert_eq!(playing_row(&session), Some(1));
        assert_eq!(session.perform.track(other_track), None);

        session.respond(UI, &console_message(r#"{"kind":"performStopAll"}"#));
        assert_eq!(playing_row(&session), None);
        assert_eq!(session.perform.track(other_track), None);
    }

    #[test]
    fn a_pad_of_a_program_that_does_not_play_is_rejected() {
        let mut session = session_with_perform_row();
        let other_track = Uuid::from_u128(41);
        let mut other = session.history.present().programs()[0].clone();
        other.id = Uuid::from_u128(40);
        for track in other.tracks.iter_mut() {
            track.id = Uuid::new_v4();
        }
        other.tracks[0].id = other_track;
        other.tracks[0].arrangement_clips.clear();
        if let Some(Some(placed)) = other.tracks[0].perform_clips.get_mut(1) {
            placed.clip.id = Uuid::from_u128(42);
        }
        let body = serde_json::to_string(&other).unwrap();
        session.respond(UI, &format!(
            r#"{{"formatVersion":1,"type":"command","requestId":"put","op":"program.put","body":{body}}}"#
        ));

        for body in [
            format!(
                r#"{{"kind":"performLaunch","trackId":"{other_track}","row":1,"flash":false}}"#
            ),
            format!(r#"{{"kind":"performStop","trackId":"{other_track}"}}"#),
        ] {
            let response = session.respond(UI, &console_message(&body));
            assert!(
                matches!(
                    &response.reply,
                    Reply::Error { message } if message.contains("is not in the program that plays")
                ),
                "{:?}",
                response.reply
            );
            assert_eq!(session.perform.track(other_track), None);
        }
    }

    #[test]
    fn a_cue_past_the_last_perform_row_is_rejected() {
        let mut session = session_with_perform_row();
        let response = session.respond(UI, &cue_message(Track::MAX_PERFORM_ROWS));
        assert!(matches!(
            &response.reply,
            Reply::Error { message } if message.contains("past the last perform row")
        ));
    }

    #[test]
    fn stop_all_waits_for_the_next_beat_while_the_transport_plays_on() {
        let mut session = paused_with_launched_row(PlayMode::Loop);
        let start = Instant::now();
        session.respond_at(UI, &console_message(r#"{"kind":"play"}"#), start);
        let map = session.clock.tempo_map().clone();
        let late = start + Duration::from_secs_f64(map.seconds_at(0.6));
        session.respond_at(UI, &console_message(r#"{"kind":"performStopAll"}"#), late);
        let perform_beat = session.clock.perform_beat(late);
        let track = session.perform.track(TRACK).expect("track");
        assert_eq!(
            track.waiting_at(perform_beat).map(|waiting| waiting.row),
            Some(None)
        );
        assert_eq!(
            track.launch_at(perform_beat).map(|launch| launch.row),
            Some(1)
        );
        assert!(session.clock.playing());
    }
}
