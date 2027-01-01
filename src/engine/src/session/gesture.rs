use super::{InputSource, Outgoing, Session, SessionError};
use crate::model::{Show, ShowEdit, ShowError};
use std::time::{Duration, Instant};

/// A drag that is still going on. Its changes play at once and become one undo step when its source
/// lets go; only the input knows when that is. One gesture runs at a time: any command and any drag
/// from another source ends it.
pub(super) struct Gesture {
    /// Only its `gestureEnd` or its leaving ends the gesture.
    source: InputSource,
    /// The present with the changes of the gesture.
    show: Show,
    /// True while the renderer does not play all edits of `show`.
    stale: bool,
    /// At most one compile per frame.
    next_compile: Option<Instant>,
    last_compile: Option<Instant>,
}

impl Session {
    /// The present with the changes of a running gesture.
    pub(super) fn current_show(&self) -> &Show {
        self.gesture
            .as_ref()
            .map_or(self.history.present(), |gesture| &gesture.show)
    }

    /// Changes the gesture's show and starts a gesture if none runs. The caller has ended a gesture
    /// of another source ([`Session::end_gesture_of_another`]). A change that needs a compile asks
    /// for one with [`Session::schedule_gesture_compile`].
    pub(super) fn change_in_gesture<E>(
        &mut self,
        source: InputSource,
        change: impl FnOnce(Show) -> Result<Show, E>,
    ) -> Result<(), E> {
        let show = change(self.current_show().clone())?;
        match &mut self.gesture {
            Some(gesture) => gesture.show = show,
            None => {
                self.gesture = Some(Gesture {
                    source,
                    show,
                    stale: false,
                    next_compile: None,
                    last_compile: None,
                });
            }
        }
        Ok(())
    }

    /// Compiles at `now`, or one frame after the last compile.
    fn schedule_gesture_compile(&mut self, now: Instant) {
        let frame = Duration::from_secs_f64(1.0 / self.prefs.current().tick_hz());
        if let Some(gesture) = &mut self.gesture {
            gesture.stale = true;
            gesture.next_compile = Some(
                gesture
                    .last_compile
                    .map_or(now, |last| (last + frame).max(now)),
            );
        }
        self.compile_gesture_due(now);
    }

    pub(super) fn edit_in_gesture(
        &mut self,
        source: InputSource,
        edit: ShowEdit,
        now: Instant,
    ) -> Result<(), ShowError> {
        let mut new_id = self.new_id;
        self.change_in_gesture(source, |show| show.apply(edit, &mut new_id))?;
        self.schedule_gesture_compile(now);
        Ok(())
    }

    /// A drag must never land in the undo step of another source.
    pub(super) fn end_gesture_of_another(&mut self, source: InputSource, now: Instant) {
        if self
            .gesture
            .as_ref()
            .is_some_and(|gesture| gesture.source != source)
        {
            self.end_gesture(now);
        }
    }

    /// Leaves a gesture of another source alone.
    pub(super) fn end_own_gesture(&mut self, source: InputSource, now: Instant) {
        if self
            .gesture
            .as_ref()
            .is_some_and(|gesture| gesture.source == source)
        {
            self.end_gesture(now);
        }
    }

    /// Lets go of everything a source holds when it goes away: its gesture, its console fader, its
    /// heads, its check, its flashes and its nudge.
    pub fn end_input(&mut self, source: InputSource, now: Instant) -> Vec<Outgoing> {
        self.let_go_of_input(source, now);
        self.tell_everyone()
    }

    /// Problems go to the Log.
    pub(super) fn let_go_of_input(&mut self, source: InputSource, now: Instant) {
        if self.held_lights.let_go_of(source) {
            self.send_held_bytes();
        }
        self.let_go_of_flashes(|held_by| held_by == source);
        self.let_go_of_nudge(source, now);
        if let Err(error) = self.prefs.save_moved_console() {
            self.news.report(&error);
        }
        self.end_own_gesture(source, now);
    }

    pub fn gesture_compile_deadline(&self) -> Option<Instant> {
        self.gesture
            .as_ref()
            .and_then(|gesture| gesture.next_compile)
    }

    /// Compiles the gesture's show if its time has come. If that fails, the stage keeps the last
    /// show that worked, and the end of the gesture reports the error.
    pub fn compile_gesture_due(&mut self, now: Instant) {
        let Some(mut gesture) = self.gesture.take() else {
            return;
        };
        if gesture.next_compile.is_some_and(|at| at <= now) {
            gesture.next_compile = None;
            if let Ok(prepared) = self.prepare(&gesture.show) {
                gesture.stale = false;
                gesture.last_compile = Some(now);
                self.gesture = Some(gesture);
                self.switch_to(prepared, now);
                return;
            }
        }
        self.gesture = Some(gesture);
    }

    /// Turns the gesture into one undo step, or none if it ended where it started. A show that does
    /// not compile is discarded with a line in the Log, so what follows acts on the show as it was.
    pub(super) fn end_gesture(&mut self, now: Instant) {
        let Some(gesture) = self.gesture.take() else {
            return;
        };
        self.news.show = true;
        if !gesture.stale {
            if self.history.push(gesture.show) {
                // A knob already plays; only the preview of its clip has to follow.
                self.follow_effect_preview();
            }
            return;
        }
        let prepared = match self.prepare(&gesture.show) {
            Ok(prepared) => {
                self.history.push(gesture.show);
                Ok(prepared)
            }
            Err(error) => {
                self.news.report(&SessionError::GestureDiscarded(error));
                self.prepare(self.history.present())
            }
        };
        match prepared {
            Ok(prepared) => self.switch_to(prepared, now),
            // The present compiled when it became the present.
            Err(error) => self.news.report(&error),
        }
    }
}
