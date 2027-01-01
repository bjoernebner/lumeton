//! The audio output through cpal: ALSA on Linux, WASAPI on Windows and CoreAudio on macOS.
//!
//! The stream runs all the time and plays silence in between, so the delay the device reports holds
//! for the next frame.

use super::playback::{Feed, Playback};
use super::{AudioError, OUTPUT_RATE};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, ErrorKind, OutputCallbackInfo, Stream, StreamConfig};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// After this wait the output thread checks whether the device is still there, because not every
/// device reports that it has gone. Only ALSA uses it; elsewhere the system reports a lost device.
const DEVICE_CHECK: Duration = Duration::from_secs(1);

/// Plays a [`Feed`] until it is dropped.
pub(super) struct Output {
    _stream: Stream,
}

impl Output {
    /// Opens the default device. A stream that ends reports it through [`Playback::output_lost`].
    pub(super) fn open(playback: Arc<Playback>) -> Result<Self, AudioError> {
        let unavailable = |error: cpal::Error| AudioError::OutputUnavailable(error.to_string());
        let host = cpal::available_hosts()
            .first()
            .ok_or_else(|| AudioError::OutputUnavailable("no audio system".into()))
            .and_then(|id| cpal::host_from_id(*id).map_err(unavailable))?;
        let device = host
            .default_output_device()
            .ok_or_else(|| AudioError::OutputUnavailable("no output device".into()))?;
        let config = StreamConfig {
            channels: 2,
            sample_rate: OUTPUT_RATE,
            // The system chooses, because the playback takes blocks of any length.
            buffer_size: BufferSize::Default,
        };
        let mut feed = Feed::new(Arc::clone(&playback));
        #[cfg(windows)]
        let mut promoted = false;
        let stream = device
            .build_output_stream(
                config,
                // Runs on the output thread of cpal, so it must not allocate or lock. The one
                // exception is the first block on Windows.
                move |block: &mut [f32], info: &OutputCallbackInfo| {
                    // The only place where code runs on that thread. Asking MMCSS may wait and
                    // allocate, but the first block plays silence or the very start of the sound.
                    #[cfg(windows)]
                    if !std::mem::replace(&mut promoted, true) {
                        crate::real_time_priority::promote_audio_output_thread();
                    }
                    let now = Instant::now();
                    // Both instants count on a clock of the stream, so only their distance means
                    // anything to the system clock.
                    let timestamp = info.timestamp();
                    let output_delay = timestamp
                        .playback
                        .saturating_duration_since(timestamp.callback);
                    feed.fill(block, now, output_delay);
                },
                move |error: cpal::Error| {
                    if ends_the_stream(error.kind()) {
                        playback.mark_output_lost();
                    }
                },
                Some(DEVICE_CHECK),
            )
            .map_err(unavailable)?;
        stream.play().map_err(unavailable)?;
        Ok(Self { _stream: stream })
    }
}

/// Whether the stream has to be opened again. An underrun or a refused thread priority costs a
/// moment of sound at most, and a stream that moved to another device plays on.
fn ends_the_stream(error: ErrorKind) -> bool {
    !matches!(
        error,
        ErrorKind::Xrun | ErrorKind::RealtimeDenied | ErrorKind::DeviceChanged
    )
}
