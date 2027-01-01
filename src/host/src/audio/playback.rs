use super::OUTPUT_RATE;
use super::decode::DecodedAudio;
use arc_swap::ArcSwapOption;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicU32, Ordering};
use std::time::{Duration, Instant};

// The blocks of the output vary in length, so every bound below counts frames or seconds, never
// blocks.

/// About 21 ms. If the audio is further off, the transport has jumped or the device lost time, and
/// the audio jumps too. Anything closer slips into place unheard.
const JUMP_FRAMES: f64 = 1024.0;
/// A third of a second. The device reports its delay with some jitter, and a single reading must
/// not bend the sound.
const SMOOTHING_FRAMES: f64 = OUTPUT_RATE as f64 / 3.0;
/// Half a millisecond. Below this the audio plays untouched.
const SLIP_ABOVE_FRAMES: f64 = 24.0;
/// One second.
const SLIP_OVER_FRAMES: f64 = OUTPUT_RATE as f64;
/// 0.4 %, a pitch change nobody hears.
const MOST_SLIP_PER_FRAME: f64 = 1.0 / 256.0;

const NANOS_PER_FRAME: f64 = 1e9 / OUTPUT_RATE as f64;
const PAUSED: i64 = i64::MIN;

/// What the output device plays. The engine thread says when which part of the file is due, the
/// output thread reads it through a [`Feed`]. Both only use atomics, so neither waits.
pub(super) struct Playback {
    audio: ArcSwapOption<DecodedAudio>,
    /// Instants are stored as nanoseconds since this one, to fit an atomic.
    epoch: Instant,
    /// When the first frame of the file is or was heard. It only moves with a seek or a pause.
    /// [`PAUSED`] while nothing plays.
    file_start_nanos: AtomicI64,
    volume: AtomicU32,
    /// The delay that the device reported at the latest block.
    output_delay_micros: AtomicU32,
    output_lost: AtomicBool,
}

impl Playback {
    pub(super) fn new() -> Self {
        Self {
            audio: ArcSwapOption::empty(),
            epoch: Instant::now(),
            file_start_nanos: AtomicI64::new(PAUSED),
            volume: AtomicU32::new(1.0_f32.to_bits()),
            output_delay_micros: AtomicU32::new(0),
            output_lost: AtomicBool::new(false),
        }
    }

    /// Silences the output and takes `audio`; [`Playback::play`] starts it.
    pub(super) fn load(&self, audio: Option<Arc<DecodedAudio>>) {
        self.pause();
        self.audio.store(audio);
    }

    /// The listener hears `file_seconds` at `now`, and the file runs on from there. Called every
    /// frame while the program plays.
    pub(super) fn play(&self, file_seconds: f64, now: Instant) {
        let file_nanos = (file_seconds * 1e9).round() as i64;
        self.file_start_nanos
            .store(self.nanos(now) - file_nanos, Ordering::Relaxed);
    }

    pub(super) fn pause(&self) {
        self.file_start_nanos.store(PAUSED, Ordering::Relaxed);
    }

    pub(super) fn is_paused(&self) -> bool {
        self.file_start_nanos() == PAUSED
    }

    pub(super) fn set_volume(&self, volume: f32) {
        self.volume.store(volume.to_bits(), Ordering::Relaxed);
    }

    pub(super) fn output_delay(&self) -> Duration {
        Duration::from_micros(u64::from(self.output_delay_micros.load(Ordering::Relaxed)))
    }

    /// Since the last [`Playback::expect_new_output`].
    pub(super) fn output_lost(&self) -> bool {
        self.output_lost.load(Ordering::Relaxed)
    }

    /// Forgets what the previous stream reported.
    pub(super) fn expect_new_output(&self) {
        self.output_lost.store(false, Ordering::Relaxed);
    }

    // The side of the output thread. Nothing below allocates or blocks.

    pub(super) fn mark_output_lost(&self) {
        self.output_lost.store(true, Ordering::Relaxed);
    }

    fn file_start_nanos(&self) -> i64 {
        self.file_start_nanos.load(Ordering::Relaxed)
    }

    fn nanos(&self, at: Instant) -> i64 {
        i64::try_from(at.saturating_duration_since(self.epoch).as_nanos()).unwrap_or(i64::MAX)
    }
}

/// The position of the output thread in the file. The device says how long a frame written now
/// waits until it is heard, and the feed writes the frame that is due then.
pub(super) struct Feed {
    playback: Arc<Playback>,
    /// The next file frame to write, negative before the file begins.
    cursor: i64,
    /// False until the first block after a pause has set the cursor.
    aimed: bool,
    /// How far the cursor is ahead of the transport, in frames, averaged.
    error: f64,
    /// Short blocks slip less than one frame each, so the rest is carried on.
    slip_owed: f64,
}

impl Feed {
    pub(super) fn new(playback: Arc<Playback>) -> Self {
        Self {
            playback,
            cursor: 0,
            aimed: false,
            error: 0.0,
            slip_owed: 0.0,
        }
    }

    /// Writes the next block of interleaved stereo frames, whose first one is heard `output_delay`
    /// after `now`.
    pub(super) fn fill(&mut self, block: &mut [f32], now: Instant, output_delay: Duration) {
        let delay_micros = u32::try_from(output_delay.as_micros()).unwrap_or(u32::MAX);
        self.playback
            .output_delay_micros
            .store(delay_micros, Ordering::Relaxed);
        let file_start_nanos = self.playback.file_start_nanos();
        let audio = self.playback.audio.load();
        let Some(audio) = audio.as_ref().filter(|_| file_start_nanos != PAUSED) else {
            block.fill(0.0);
            self.aimed = false;
            return;
        };
        let (block, _) = block.as_chunks_mut::<2>();
        let frames = block.len() as i64;
        let heard_nanos = self.playback.nanos(now) as f64 + output_delay.as_nanos() as f64;
        let due = (heard_nanos - file_start_nanos as f64) / NANOS_PER_FRAME;
        if self.aimed {
            let ahead = self.cursor as f64 - due;
            if ahead.abs() > JUMP_FRAMES {
                self.aimed = false;
            } else {
                let weight = (frames as f64 / SMOOTHING_FRAMES).min(1.0);
                self.error += (ahead - self.error) * weight;
            }
        }
        if !self.aimed {
            self.cursor = due.round() as i64;
            self.error = 0.0;
            self.slip_owed = 0.0;
            self.aimed = true;
        }
        let slip = self.slip_frames(frames);
        let volume = f32::from_bits(self.playback.volume.load(Ordering::Relaxed));
        if slip == 0 {
            for (frame, out) in (self.cursor..).zip(block.iter_mut()) {
                let [left, right] = frame_at(&audio.samples, frame);
                out[0] = left * volume;
                out[1] = right * volume;
            }
        } else {
            // The block covers a few frames more or fewer than it holds, read in between.
            let step = (frames + slip) as f64 / frames as f64;
            for (index, out) in block.iter_mut().enumerate() {
                let position = index as f64 * step;
                let before = position.floor();
                let mix = (position - before) as f32;
                let frame = self.cursor + before as i64;
                let [left, right] = frame_at(&audio.samples, frame);
                let [next_left, next_right] = frame_at(&audio.samples, frame + 1);
                out[0] = (left + (next_left - left) * mix) * volume;
                out[1] = (right + (next_right - right) * mix) * volume;
            }
        }
        self.cursor += frames + slip;
        self.error += slip as f64;
    }

    /// How many frames the block covers beyond its own length, to close the error.
    fn slip_frames(&mut self, frames: i64) -> i64 {
        if self.error.abs() <= SLIP_ABOVE_FRAMES {
            self.slip_owed = 0.0;
            return 0;
        }
        let per_frame =
            (self.error / SLIP_OVER_FRAMES).clamp(-MOST_SLIP_PER_FRAME, MOST_SLIP_PER_FRAME);
        self.slip_owed -= per_frame * frames as f64;
        let slip = self.slip_owed.trunc();
        self.slip_owed -= slip;
        // A block never runs backward through the file.
        (slip as i64).max(-frames)
    }
}

/// Silence before the file begins and after it ends.
fn frame_at(samples: &[f32], frame: i64) -> [f32; 2] {
    usize::try_from(frame)
        .ok()
        .and_then(|frame| samples.get(frame.checked_mul(2)?..)?.first_chunk().copied())
        .unwrap_or([0.0; 2])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A block of a typical ALSA device.
    const BLOCK_FRAMES: usize = 1024;

    /// Left and right of every frame hold its number.
    fn counting(frames: usize) -> Arc<DecodedAudio> {
        Arc::new(DecodedAudio {
            samples: (0..frames).flat_map(|frame| [frame as f32; 2]).collect(),
            peaks: Vec::new(),
            damage: None,
        })
    }

    fn feed_of(frames: usize) -> (Arc<Playback>, Feed, Instant) {
        let playback = Arc::new(Playback::new());
        playback.load(Some(counting(frames)));
        let now = playback.epoch + Duration::from_secs(1);
        (Arc::clone(&playback), Feed::new(playback), now)
    }

    fn frames(count: u64) -> Duration {
        Duration::from_nanos(count * 1_000_000_000 / u64::from(OUTPUT_RATE))
    }

    #[test]
    fn plays_blocks_in_order_at_the_set_volume() {
        let (playback, mut feed, now) = feed_of(8);
        playback.set_volume(0.5);
        playback.play(0.0, now);
        let mut block = [9.0; 4];
        feed.fill(&mut block, now, frames(0));
        assert_eq!(block, [0.0, 0.0, 0.5, 0.5]);
        feed.fill(&mut block, now + frames(2), frames(0));
        assert_eq!(block, [1.0, 1.0, 1.5, 1.5]);
    }

    #[test]
    fn silence_while_paused_before_the_file_and_after_its_end() {
        let (playback, mut feed, now) = feed_of(2);
        let mut block = [9.0; 4];
        feed.fill(&mut block, now, frames(0));
        assert_eq!(block, [0.0; 4]);
        // One frame before the file begins.
        playback.play(0.0, now + frames(1));
        feed.fill(&mut block, now, frames(0));
        assert_eq!(block, [0.0, 0.0, 0.0, 0.0]);
        feed.fill(&mut block, now + frames(2), frames(0));
        assert_eq!(block, [1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn the_first_block_is_the_one_due_after_the_output_delay() {
        let (playback, mut feed, now) = feed_of(OUTPUT_RATE as usize);
        playback.play(0.5, now);
        let mut block = [0.0; 2];
        feed.fill(&mut block, now, frames(4_800));
        assert_eq!(block, [28_800.0; 2]);
        assert_eq!(playback.output_delay(), Duration::from_millis(100));
    }

    #[test]
    fn resuming_plays_where_the_transport_is_not_where_the_sound_stopped() {
        let (playback, mut feed, now) = feed_of(OUTPUT_RATE as usize);
        playback.play(0.0, now);
        let mut block = [0.0; 2];
        feed.fill(&mut block, now, frames(4_800));
        playback.pause();
        feed.fill(&mut block, now + frames(1), frames(4_800));
        let later = now + Duration::from_secs(5);
        playback.play(0.25, later);
        feed.fill(&mut block, later, frames(2_400));
        assert_eq!(block, [14_400.0; 2]);
    }

    #[test]
    fn a_seek_jumps_to_the_new_place() {
        let (playback, mut feed, now) = feed_of(OUTPUT_RATE as usize);
        playback.play(0.0, now);
        let mut block = [0.0; 2];
        feed.fill(&mut block, now, frames(0));
        playback.play(0.5, now);
        feed.fill(&mut block, now + frames(1), frames(0));
        assert_eq!(block, [24_001.0; 2]);
    }

    #[test]
    fn in_step_the_file_plays_sample_for_sample() {
        let (playback, mut feed, now) = feed_of(OUTPUT_RATE as usize);
        playback.play(0.0, now);
        let mut block = [0.0; BLOCK_FRAMES * 2];
        for index in 0..100 {
            // The device reports its delay a little differently every time.
            let jitter = [0, 7, 3, 12, 5][index % 5];
            let at = now + frames((index * BLOCK_FRAMES) as u64);
            feed.fill(&mut block, at, frames(6_000 + jitter));
        }
        assert_eq!(feed.cursor, 6_000 + 100 * BLOCK_FRAMES as i64);
    }

    /// Plays on a device that delays 10 ms more than it reported for the first block. Returns how
    /// far the cursor ends from where it is due.
    fn off_after(seconds: f64, block_frames: usize) -> i64 {
        let (playback, mut feed, now) = feed_of(OUTPUT_RATE as usize * 10);
        playback.play(0.0, now);
        let mut block = vec![0.0; block_frames * 2];
        feed.fill(&mut block, now, frames(0));
        let blocks = (seconds * f64::from(OUTPUT_RATE)) as usize / block_frames;
        for index in 1..blocks {
            let at = now + frames((index * block_frames) as u64);
            feed.fill(&mut block, at, frames(480));
        }
        (blocks * block_frames) as i64 + 480 - feed.cursor
    }

    #[test]
    fn a_small_error_is_slipped_away_without_a_jump() {
        assert!(off_after(4.0, BLOCK_FRAMES) <= SLIP_ABOVE_FRAMES as i64);
    }

    #[test]
    fn short_and_long_blocks_slip_equally_fast() {
        // After one second the average has taken in the error and the slip is at its most.
        let long = off_after(1.0, BLOCK_FRAMES);
        assert!(long > 300 && long < 440, "{long}");
        for block_frames in [64, 128, 480, 4096] {
            let off = off_after(1.0, block_frames);
            assert!(
                (off - long).abs() <= 24,
                "{block_frames}: {off} against {long}"
            );
            assert!(off_after(4.0, block_frames) <= SLIP_ABOVE_FRAMES as i64);
        }
    }

    #[test]
    fn a_slipping_block_reads_between_the_frames() {
        let (playback, mut feed, now) = feed_of(OUTPUT_RATE as usize);
        playback.play(0.0, now);
        feed.fill(&mut [0.0; 2], now, frames(0));
        feed.error = -1_000.0;
        let mut block = [0.0; BLOCK_FRAMES * 2];
        feed.fill(&mut block, now + frames(1), frames(0));
        assert_eq!(feed.cursor, 1 + (BLOCK_FRAMES + BLOCK_FRAMES / 256) as i64);
        assert_eq!(block[0], 1.0);
        assert!(block[2] > 2.0 && block[2] < 2.01);
        let last = block[BLOCK_FRAMES * 2 - 1];
        assert!(last > 1_027.0 && last < 1_028.0);
    }
}
