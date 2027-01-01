use super::{AudioError, OUTPUT_RATE};
use crate::caught_panic::catch_panic;
use std::fs::File;
use std::io;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{CodecParameters, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::{MediaSourceStream, ReadOnlySource};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// 100 peaks per second, whatever the length of the song.
const FRAMES_PER_PEAK: usize = OUTPUT_RATE as usize / 100;

/// A header with a lower rate is broken, and the samples stretched to [`OUTPUT_RATE`] would need
/// more memory than there is.
const LOWEST_SAMPLE_RATE: u32 = 8_000;

/// Encoders count their last MP3 frames (26 ms each) differently.
const TOLERATED_LOSS_SECONDS: f64 = 0.1;

/// A program that writes a WAV file into a pipe does not know its length and puts 2 or 4 GiB, less
/// a header, in its place.
const WAV_BYTES_OF_UNKNOWN_LENGTH: u64 = 0x7FFF_0000;

/// A whole audio file: interleaved stereo at [`OUTPUT_RATE`].
pub(super) struct DecodedAudio {
    pub samples: Vec<f32>,
    /// The loudest sample of every 10 ms. The last peak may cover less.
    pub peaks: Vec<f32>,
    /// Set when parts of the file could not be read, so it plays shorter than it is.
    pub damage: Option<AudioError>,
}

impl DecodedAudio {
    pub(super) fn duration_seconds(&self) -> f64 {
        self.samples.len() as f64 / 2.0 / f64::from(OUTPUT_RATE)
    }
}

/// Slow for a long song, so never call it on the engine or frame thread. `path` is the one in the
/// show, for messages; `location` is where the file lies.
pub(super) fn decode(path: &str, location: &Path) -> Result<DecodedAudio, AudioError> {
    // The decoder panics on some broken files, and the light must go on.
    catch_panic(|| decode_file(path, location)).unwrap_or_else(|panic| {
        Err(AudioError::Unreadable {
            path: path.to_string(),
            reason: format!("the file is broken: {panic}"),
        })
    })
}

fn decode_file(path: &str, location: &Path) -> Result<DecodedAudio, AudioError> {
    let failed = |reason: String| AudioError::Unreadable {
        path: path.to_string(),
        reason,
    };
    let file = File::open(location).map_err(|error| failed(error.to_string()))?;
    // Without seeking: with a source it can seek in, the MP3 reader guesses a missing length, and
    // gapless decoding would cut the song there.
    let source = MediaSourceStream::new(Box::new(ReadOnlySource::new(file)), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = Path::new(path).extension().and_then(|ext| ext.to_str()) {
        hint.with_extension(extension);
    }
    // An encoder puts silence in front of the music and pads its end. Gapless decoding cuts both,
    // so the waveform lies on the sound.
    let format_options = FormatOptions {
        enable_gapless: true,
        ..FormatOptions::default()
    };
    let probed = symphonia::default::get_probe()
        .format(&hint, source, &format_options, &MetadataOptions::default())
        .map_err(|error| failed(error.to_string()))?;
    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| failed("no audio track".into()))?;
    let channels = track
        .codec_params
        .channels
        .map(|channels| channels.count())
        .filter(|count| *count > 0)
        .ok_or_else(|| failed("unknown channel count".into()))?;
    let rate = track
        .codec_params
        .sample_rate
        .filter(|rate| *rate > 0)
        .ok_or_else(|| failed("unknown sample rate".into()))?;
    if rate < LOWEST_SAMPLE_RATE {
        return Err(failed(format!("a sample rate of {rate} Hz")));
    }
    let track_id = track.id;
    let announced_frames = announced_frames(&track.codec_params, channels);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|error| failed(error.to_string()))?;
    let mut interleaved = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error)) if error.kind() == io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(error) => return Err(failed(error.to_string())),
        };
        if packet.track_id() != track_id {
            continue;
        }
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            // A damaged frame costs a few milliseconds of sound, not the whole song.
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(error) => return Err(failed(error.to_string())),
        };
        let mut buffer = SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
        buffer.copy_interleaved_ref(decoded);
        interleaved.extend_from_slice(buffer.samples());
    }
    let samples = stereo_at_output_rate(&interleaved, channels, rate);
    if samples.is_empty() {
        return Err(failed("no samples".into()));
    }
    let peaks = peaks_of(&samples);
    let mut audio = DecodedAudio {
        samples,
        peaks,
        damage: None,
    };
    let plays = audio.duration_seconds();
    audio.damage = announced_frames
        .map(|frames| frames as f64 / f64::from(rate))
        .filter(|whole| plays + TOLERATED_LOSS_SECONDS < *whole)
        .map(|whole| AudioError::Damaged {
            path: path.to_string(),
            plays,
            whole,
        });
    Ok(audio)
}

/// `None` when the header does not say.
fn announced_frames(params: &CodecParameters, channels: usize) -> Option<u64> {
    let frames = params.n_frames?;
    // Only WAV names the bits of a sample.
    let frame_bytes = u64::from(params.bits_per_sample.unwrap_or(0)) / 8 * channels as u64;
    (frames.saturating_mul(frame_bytes) < WAV_BYTES_OF_UNKNOWN_LENGTH).then_some(frames)
}

fn peaks_of(samples: &[f32]) -> Vec<f32> {
    samples
        .chunks(FRAMES_PER_PEAK * 2)
        .map(|chunk| {
            chunk
                .iter()
                .fold(0.0_f32, |peak, sample| peak.max(sample.abs()))
                .clamp(0.0, 1.0)
        })
        .collect()
}

/// Linear resampling is good enough for programming light. The first two channels become left and
/// right; mono plays on both.
fn stereo_at_output_rate(interleaved: &[f32], channels: usize, rate: u32) -> Vec<f32> {
    let frame_count = interleaved.len() / channels;
    let Some(last) = frame_count.checked_sub(1) else {
        return Vec::new();
    };
    let step = f64::from(rate) / f64::from(OUTPUT_RATE);
    let out_frames = (frame_count as f64 / step).round() as usize;
    let right_channel = 1.min(channels - 1);
    let sample = |frame: usize, channel: usize| interleaved[frame * channels + channel];
    let mut output = Vec::with_capacity(out_frames * 2);
    for index in 0..out_frames {
        let position = index as f64 * step;
        let before = (position.floor() as usize).min(last);
        let after = (before + 1).min(last);
        let mix = (position - before as f64) as f32;
        for channel in [0, right_channel] {
            let start = sample(before, channel);
            let end = sample(after, channel);
            output.push(start + (end - start) * mix);
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_plays_on_both_sides_at_the_output_rate() {
        let mono = [0.0, 0.5, 1.0, 0.5];
        let stereo = stereo_at_output_rate(&mono, 1, 24_000);
        assert_eq!(stereo.len(), 16);
        assert_eq!(&stereo[..6], &[0.0, 0.0, 0.25, 0.25, 0.5, 0.5]);
    }

    #[test]
    fn surround_keeps_the_front_pair() {
        let surround = [0.1, 0.2, 0.9, 0.9, 0.9, 0.9];
        let stereo = stereo_at_output_rate(&surround, 6, OUTPUT_RATE);
        assert_eq!(stereo, vec![0.1, 0.2]);
    }

    #[test]
    fn peaks_hold_the_loudest_sample_of_every_10_ms() {
        let one_second = OUTPUT_RATE as usize * 2;
        let mut samples = vec![0.0; one_second + 2];
        samples[1] = -0.75;
        samples[one_second] = 2.0;
        let peaks = peaks_of(&samples);
        assert_eq!(peaks.len(), 101);
        assert_eq!(peaks[0], 0.75);
        assert_eq!(peaks[1], 0.0);
        assert_eq!(peaks[100], 1.0);
    }

    #[test]
    fn bundled_demo_audio_decodes() {
        let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
        let path = assets.join("audio/demo/lnplusmusic-sport-sports-rock-music-597971.mp3");
        let audio = decode("demo audio", &path).unwrap();
        assert!(audio.duration_seconds() > 30.0);
        assert_eq!(
            audio.peaks.len(),
            (audio.duration_seconds() * 100.0).ceil() as usize
        );
    }

    /// The first frame that reaches a third of the loudest sample.
    fn onset_frame(audio: &DecodedAudio) -> usize {
        let loudest = audio.samples.iter().fold(0.0_f32, |a, b| a.max(b.abs()));
        let onset = audio.samples.iter().position(|s| s.abs() > loudest / 3.0);
        onset.unwrap() / 2
    }

    #[test]
    fn an_mp3_plays_without_the_silence_its_encoder_put_in_front() {
        let click =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/audio/click-after-100-ms.mp3");
        let audio = decode("click", &click).unwrap();
        assert_eq!(audio.samples.len() / 2, 12_000);
        // MP3 smears a click by a few samples.
        assert!(onset_frame(&audio).abs_diff(4_800) <= 5);
    }

    /// 0.1 s of mono with a click in its middle. The header announces `announced` frames.
    fn wav_of_4800_frames(announced: u32) -> Vec<u8> {
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36 + announced * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16_u32.to_le_bytes());
        // 16 bit PCM, mono.
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&1_u16.to_le_bytes());
        wav.extend_from_slice(&OUTPUT_RATE.to_le_bytes());
        wav.extend_from_slice(&(OUTPUT_RATE * 2).to_le_bytes());
        wav.extend_from_slice(&2_u16.to_le_bytes());
        wav.extend_from_slice(&16_u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(announced * 2).to_le_bytes());
        for frame in 0..4_800 {
            let sample: i16 = if frame == 2_400 { i16::MAX } else { 0 };
            wav.extend_from_slice(&sample.to_le_bytes());
        }
        wav
    }

    #[test]
    fn a_wav_file_plays_and_one_cut_short_says_so() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("click.wav");
        let damage_of = |announced: u32| {
            std::fs::write(&path, wav_of_4800_frames(announced)).unwrap();
            let audio = decode("click.wav", &path).unwrap();
            assert_eq!(audio.samples.len() / 2, 4_800);
            assert_eq!(onset_frame(&audio), 2_400);
            audio.damage
        };
        assert!(damage_of(4_800).is_none());
        let half_a_minute = OUTPUT_RATE * 30;
        assert!(matches!(
            damage_of(half_a_minute),
            Some(AudioError::Damaged { plays, whole, .. }) if plays == 0.1 && whole == 30.0
        ));
        // Written into a pipe: the header holds the largest length.
        assert!(damage_of(0x7FFF_FFDB).is_none());
    }

    #[test]
    fn a_wav_file_that_names_a_senseless_sample_rate_is_refused() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("click.wav");
        let mut wav = wav_of_4800_frames(4_800);
        // The decoder panics on 0.
        for rate in [100_u32, 0] {
            // The rate stands behind the format and the channel count.
            wav[24..28].copy_from_slice(&rate.to_le_bytes());
            std::fs::write(&path, &wav).unwrap();
            let error = decode("click.wav", &path).err().unwrap();
            assert!(matches!(error, AudioError::Unreadable { .. }), "{error}");
        }
    }

    #[test]
    fn a_missing_file_names_the_path() {
        let error = decode("no/such/song.mp3", Path::new("/no/such/song.mp3"))
            .err()
            .unwrap();
        assert!(error.to_string().contains("no/such/song.mp3"));
    }
}
