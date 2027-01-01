//! The frame thread renders one light frame per tick and hands it to the DMX outputs; the session
//! reads the same frame, so preview and DMX match. A late frame still goes out, because it is newer
//! than the last one. A frame that panics is dropped and the light holds; after two in a row the
//! light pauses, while the app goes on.

use crate::caught_panic::catch_panic;
use crate::dmx_output::DmxFrameWriter;
use crate::engine_thread::EngineEvent;
use crate::real_time_priority::RealTimePriority;
use lumeton_engine::session::FrameRenderer;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread::{self, Thread};
use std::time::{Duration, Instant};

/// Runs until the light pauses, with real-time priority. A frame that works sends no event, because
/// a send may allocate. `engine_behind` tells [`announce_frames`] whether the light
/// comes too late.
pub(crate) fn run_frames(
    mut renderer: FrameRenderer,
    frame_announcer: &Thread,
    mut dmx_frames: DmxFrameWriter,
    real_time_priority: &Arc<RealTimePriority>,
    engine_behind: &AtomicBool,
    events: &Sender<EngineEvent>,
) {
    let mut priority = real_time_priority.promote_current_thread();
    let mut failures = FrameFailures::default();
    let mut late = LateFrames::default();
    let mut deadline = Instant::now();
    loop {
        priority.keep_to_budget();
        // After a panic the renderer may be left in the middle of a frame, but the next one computes
        // everything anew.
        let rendered = catch_panic(|| renderer.render_frame(renderer.light_instant(deadline)));
        let period = Duration::from_secs_f64(1.0 / renderer.tick_hz());
        let is_late = is_too_late(deadline, period, Instant::now());
        match rendered {
            Ok(()) => {
                failures.succeeded();
                dmx_frames.publish(renderer.dmx());
                frame_announcer.unpark();
                if is_late {
                    if late.too_late(renderer.tick_hz())
                        && !engine_behind.swap(true, Ordering::Relaxed)
                    {
                        // Fails only when the engine thread has stopped.
                        let _ = events.send(EngineEvent::FramesTooLate);
                    }
                } else if late.in_time(renderer.tick_hz()) {
                    engine_behind.store(false, Ordering::Relaxed);
                }
            }
            Err(reason) => {
                let after = failures.failed();
                // Fails only when the engine thread has stopped.
                let paused = after == AfterFailure::PauseTheLight;
                let _ = events.send(EngineEvent::LightFailed {
                    message: after.line(&reason),
                    paused,
                });
                if paused {
                    return;
                }
            }
        }
        deadline += Duration::from_secs_f64(1.0 / renderer.tick_hz());
        let now = Instant::now();
        deadline = next_frame_start(deadline, now);
        thread::sleep(deadline - now);
    }
}

/// Tells the engine thread of each frame. The frame thread cannot do that itself, because the
/// channel may allocate and lock. Frames in quick succession may be announced as one.
pub(crate) fn announce_frames(engine_behind: &AtomicBool, events: &Sender<EngineEvent>) {
    loop {
        thread::park();
        let rendered = EngineEvent::FrameRendered {
            engine_behind: engine_behind.load(Ordering::Relaxed),
        };
        // Fails only when the engine thread has stopped.
        if events.send(rendered).is_err() {
            return;
        }
    }
}

/// A real-time thread that never waits uses up the budget of the process, and Linux ends the host.
/// A sleep of zero would not count, because it makes no system call.
const SHORTEST_FRAME_REST: Duration = Duration::from_millis(1);

/// At the deadline, or after the shortest rest if that has passed. Missed frames are skipped.
fn next_frame_start(deadline: Instant, now: Instant) -> Instant {
    deadline.max(now + SHORTEST_FRAME_REST)
}

/// Whether the next frame is already due.
fn is_too_late(deadline: Instant, period: Duration, now: Instant) -> bool {
    now > deadline + period
}

/// Long enough that nobody misses the warning.
const SECONDS_TO_CATCH_UP: f64 = 10.0;

/// Counts frames in a row that came too late or in time. A single late one does not matter; a
/// second of them is reported once.
#[derive(Default)]
struct LateFrames {
    late_in_a_row: u32,
    in_time_in_a_row: u32,
}

impl LateFrames {
    /// True once the light has kept up for [`SECONDS_TO_CATCH_UP`].
    fn in_time(&mut self, tick_hz: f64) -> bool {
        self.late_in_a_row = 0;
        self.in_time_in_a_row = self.in_time_in_a_row.saturating_add(1);
        f64::from(self.in_time_in_a_row) >= SECONDS_TO_CATCH_UP * tick_hz
    }

    /// True for the frame that makes the run a second long.
    fn too_late(&mut self, tick_hz: f64) -> bool {
        self.in_time_in_a_row = 0;
        let before = f64::from(self.late_in_a_row);
        self.late_in_a_row = self.late_in_a_row.saturating_add(1);
        before < tick_hz && f64::from(self.late_in_a_row) >= tick_hz
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AfterFailure {
    /// The light holds, and the next frame tries again.
    TryAgain,
    /// The thread ends, and the outputs hold the last frame.
    PauseTheLight,
}

impl AfterFailure {
    fn line(self, reason: &str) -> String {
        match self {
            Self::TryAgain => format!(
                "Computing a light frame failed; the light holds and Lumeton tries again: {reason}"
            ),
            Self::PauseTheLight => format!(
                "Computing a light frame failed again; the light, the stage view and the device states stand still until Lumeton restarts, the show can still be saved: {reason}"
            ),
        }
    }
}

/// Counts failed frames in a row: the first gets a retry, the second pauses the light.
#[derive(Default)]
struct FrameFailures {
    in_a_row: u8,
}

impl FrameFailures {
    fn succeeded(&mut self) {
        self.in_a_row = 0;
    }

    fn failed(&mut self) -> AfterFailure {
        self.in_a_row = self.in_a_row.saturating_add(1);
        if self.in_a_row > 1 {
            AfterFailure::PauseTheLight
        } else {
            AfterFailure::TryAgain
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_frame_still_rests_before_it_starts() {
        let now = Instant::now();
        let missed = now - Duration::from_millis(70);
        assert_eq!(next_frame_start(missed, now), now + SHORTEST_FRAME_REST);
        assert_eq!(next_frame_start(now, now), now + SHORTEST_FRAME_REST);
    }

    #[test]
    fn a_second_of_late_frames_is_reported_once_and_a_frame_in_time_starts_anew() {
        let mut late = LateFrames::default();
        let mut reports = |frames| (0..frames).filter(|_| late.too_late(44.0)).count();
        assert_eq!(reports(43), 0);
        assert_eq!(reports(200), 1);
        late.in_time(44.0);
        assert_eq!((0..44).filter(|_| late.too_late(44.0)).count(), 1);
    }

    #[test]
    fn the_light_keeps_up_again_after_ten_seconds_without_a_late_frame() {
        let mut late = LateFrames::default();
        assert!(!(0..439).any(|_| late.in_time(44.0)));
        late.too_late(44.0);
        assert!(!(0..439).any(|_| late.in_time(44.0)));
        assert!(late.in_time(44.0));
    }

    #[test]
    fn a_failed_frame_is_tried_again_and_a_second_in_a_row_pauses_the_light() {
        let mut failures = FrameFailures::default();
        assert_eq!(failures.failed(), AfterFailure::TryAgain);
        failures.succeeded();
        assert_eq!(failures.failed(), AfterFailure::TryAgain);
        assert_eq!(failures.failed(), AfterFailure::PauseTheLight);
    }
}
