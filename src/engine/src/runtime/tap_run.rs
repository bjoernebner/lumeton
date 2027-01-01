use std::time::{Duration, Instant};

/// The taps since the last pause.
#[derive(Debug, Default)]
pub(crate) struct TapRun {
    /// Oldest first, at most [`TapRun::MEASURED`].
    taps: Vec<Instant>,
}

impl TapRun {
    /// A tap after this pause begins a new run.
    const PAUSE: Duration = Duration::from_secs(2);
    const TAPS_FOR_TEMPO: usize = 4;
    /// The tempo is the mean over the last taps. Fewer would follow every slip, more would follow a
    /// change too late.
    const MEASURED: usize = 8;

    pub(crate) fn tap(&mut self, now: Instant) {
        let begins = self
            .taps
            .last()
            .is_none_or(|last| now.saturating_duration_since(*last) >= Self::PAUSE);
        if begins {
            self.taps.clear();
        }
        self.taps.push(now);
        if self.taps.len() > Self::MEASURED {
            self.taps.remove(0);
        }
    }

    /// In hundredths of a bpm, like a typed tempo. `None` until there are enough taps.
    pub(crate) fn bpm(&self) -> Option<f64> {
        if self.taps.len() < Self::TAPS_FOR_TEMPO {
            return None;
        }
        let (first, last) = (self.taps.first()?, self.taps.last()?);
        let between =
            last.saturating_duration_since(*first).as_secs_f64() / (self.taps.len() - 1) as f64;
        (between > 0.0).then(|| (60.0 / between * 100.0).round() / 100.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn a_run_of_taps_gives_its_tempo_from_the_fourth_tap_and_a_pause_begins_a_new_run() {
        let start = Instant::now();
        let mut run = TapRun::default();
        run.tap(start);
        for (tap, millis) in [(2, 500), (3, 1_000)] {
            run.tap(at(start, millis));
            assert_eq!(run.bpm(), None, "tap {tap}");
        }
        run.tap(at(start, 1_480));
        // Three gaps over 1.48 s are 121.62 bpm.
        assert_eq!(run.bpm(), Some(121.62));
        // Only the last eight taps count.
        for tap in 5..=12 {
            run.tap(at(start, 1_480 + (tap - 4) * 400));
        }
        assert_eq!(run.bpm(), Some(150.0));
        run.tap(at(start, 1_480 + 8 * 400 + 2_000));
        assert_eq!(run.bpm(), None);
    }
}
