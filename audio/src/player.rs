use anyhow::{Result, anyhow, bail};

use core::default::Default;
use ebur128::{EbuR128, Mode};
use log::debug;
use std::fs::File;
use std::io::ErrorKind::UnexpectedEof;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use crate::AtomicF64;
use crate::audio::{AudioSpecification, get_output};
use symphonia::core::audio::{Layout, SampleBuffer, SignalSpec};
use symphonia::core::errors::Error;
use symphonia::core::formats::{SeekMode, SeekTo};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::probe::{Hint, ProbeResult};
use symphonia::default::get_codecs;

pub struct Player {
    file: PathBuf,
    probe: ProbeResult,

    volume: f32,

    // I should really introduce messaging for this..
    stopping: Arc<AtomicBool>,
    force_stop: Arc<AtomicBool>,
    restart_track: Arc<AtomicBool>,

    device: Option<String>,
    fade_duration: Option<u32>,
    start_pct: Option<f64>,
    stop_pct: Option<f64>,
    gain: Option<f64>,

    progress: Arc<AtomicU8>,
    error: Arc<Mutex<Option<String>>>,

    // Used for processing Gain..
    process_only: bool,
    normalized_gain: Arc<AtomicF64>,
}

impl Player {
    /// Load up the Player, and prepare for playback..
    pub fn new(
        file: &PathBuf,
        device: Option<String>,
        fade_duration: Option<u32>,
        start_pct: Option<f64>,
        stop_pct: Option<f64>,
        gain: Option<f64>,
    ) -> Result<Self> {
        let probe_result = Player::load_file(file);
        if probe_result.is_err() {
            return Err(anyhow!("Unable to Probe Audio File"));
        }

        Ok(Self {
            file: file.clone(),

            probe: probe_result.unwrap(),
            volume: 1.0_f32,
            stopping: Arc::new(AtomicBool::new(false)),
            force_stop: Arc::new(AtomicBool::new(false)),
            restart_track: Arc::new(AtomicBool::new(false)),

            progress: Arc::new(AtomicU8::new(0)),
            error: Arc::new(Mutex::new(None)),

            device,
            fade_duration,
            start_pct,
            stop_pct,
            gain,

            process_only: false,
            normalized_gain: Arc::new(AtomicF64::new(1.0)),
        })
    }

    fn load_file(file: &PathBuf) -> symphonia::core::errors::Result<ProbeResult> {
        // Use the file extension to get a type hint..
        let mut hint = Hint::new();
        if let Some(extension) = file.extension()
            && let Some(extension_str) = extension.to_str()
        {
            hint.with_extension(extension_str);
        }

        let media_source = Box::new(File::open(file)?);
        let stream = MediaSourceStream::new(media_source, Default::default());

        let format_options = Default::default();
        let metadata_options = Default::default();

        symphonia::default::get_probe().format(&hint, stream, &format_options, &metadata_options)
    }

    pub fn calculate_gain(&mut self) {
        self.process_only = true;

        let result = self.play();
        if let Err(error) = result {
            let mut res = self.error.lock().unwrap();
            *res = Some(error.to_string());
        }
    }

    pub fn play_loop(&mut self) -> Result<()> {
        self.play_internal(true)
    }

    pub fn play(&mut self) -> Result<()> {
        self.play_internal(false)
    }

    fn play_internal(&mut self, looping: bool) -> Result<()> {
        let reader = &mut self.probe.format;

        // Grab the Track and it's ID
        let track = match reader.default_track() {
            Some(track) => track,
            None => bail!("Unable to find Default Track"),
        };
        let track_id = track.id;

        // The per-sample volume change when fading.
        let mut fade_amount: Option<f32> = None;

        // Sample Start and Stop positions..
        let mut first_frame: Option<u64> = None;
        let mut stop_sample: Option<u64> = None;

        let sample_rate = track.codec_params.sample_rate;
        let frames = track.codec_params.n_frames;

        let mut ebu_r128 = None;

        let channels = match track.codec_params.channels {
            None => bail!("Unable to obtain channel count"),
            Some(channels) => channels.count(),
        };

        if channels == 0 || channels > 2 {
            bail!("The Sample Player only Supports Mono and Stereo Samples");
        }

        if let Some(rate) = sample_rate {
            if self.process_only {
                ebu_r128 = Some(EbuR128::new(channels as u32, rate, Mode::I)?);
            } else {
                if let Some(fade_duration) = self.fade_duration
                    && fade_duration > 0
                {
                    // Fade runs on stereo output samples (mono is duplicated to 2 channels).
                    fade_amount =
                        Some(1.0 / ((rate as f32 * (fade_duration as f32 / 1000f32)) * 2.0));
                }

                if let Some(frames) = frames {
                    if let Some(start_pct) = self.start_pct {
                        // Calculate the first frame based on the percent..
                        first_frame = Some(((frames as f64 / 100.0) * start_pct).round() as u64);
                        debug!(
                            "Starting Sample: {}",
                            first_frame.unwrap() * channels as u64
                        );
                    }

                    if let Some(stop_pct) = self.stop_pct {
                        stop_sample = Some(
                            ((frames as f64 / 100.0) * stop_pct).round() as u64 * channels as u64,
                        );
                        debug!("Stop Sample: {}", stop_sample.unwrap());
                    }
                }
            }
        } else {
            bail!("Unable to Determine the Audio File's Sample Rate");
        }

        // Audio Output Device..
        let mut audio_output = None;

        // Create a Decoder..
        let decoder_opts = Default::default();
        let mut decoder = get_codecs().make(&track.codec_params, &decoder_opts)?;

        // Prepare the Sample Buffer..
        let mut sample_buffer = None;

        // Start the Processed Sample Count..
        let mut samples_processed = if let Some(frame) = first_frame {
            let seek_time = SeekTo::TimeStamp {
                ts: frame,
                track_id,
            };

            match reader.seek(SeekMode::Accurate, seek_time) {
                Ok(seeked_to) => seeked_to.actual_ts * channels as u64,
                Err(_) => 0,
            }
        } else {
            0
        };

        let mut mono_playback = false;
        let mut samples_scratch: Vec<f32> = Vec::new();

        // Keep the decoder and output stream alive when looping or restarting. Re-opening either
        // at EOF leaves the output callback without data and drops rapid restarts during flush.
        let loop_start = first_frame.unwrap_or_default();

        let result = 'playback: loop {
            let decode_result = 'main: loop {
                let packet = match reader.next_packet() {
                    Ok(packet) => packet,
                    Err(err) => {
                        let is_eof =
                            matches!(&err, Error::IoError(error) if error.kind() == UnexpectedEof);
                        if is_eof
                            && !self.stopping.load(Ordering::Relaxed)
                            && (looping || self.restart_track.swap(false, Ordering::AcqRel))
                        {
                            let seek_time = SeekTo::TimeStamp {
                                ts: loop_start,
                                track_id,
                            };

                            match reader.seek(SeekMode::Accurate, seek_time) {
                                Ok(seeked_to) => {
                                    decoder.reset();
                                    samples_processed = seeked_to.actual_ts * channels as u64;
                                    continue;
                                }
                                Err(seek_error) => break Err(seek_error),
                            }
                        }
                        break Err(err);
                    }
                };

                if packet.track_id() != track_id {
                    // Doesn't belong to us.
                    continue;
                }

                match decoder.decode(&packet) {
                    Ok(decoded) => {
                        // Is this the first decoded packet?
                        if audio_output.is_none() && sample_buffer.is_none() {
                            let spec = *decoded.spec();
                            let mut output_spec = spec;

                            // This is a mono audio file, we need to replace the spec with a Stereo
                            // spec, then during processing, duplicate and interlace the samples.
                            if spec.channels.count() == 1 {
                                mono_playback = true;
                                output_spec =
                                    SignalSpec::new_with_layout(spec.rate, Layout::Stereo);
                            }

                            let capacity = decoded.capacity() as u64;
                            sample_buffer = Some(SampleBuffer::<f32>::new(capacity, spec));

                            if !self.process_only {
                                let audio_spec = AudioSpecification {
                                    device: self.device.clone(),
                                    spec: output_spec,
                                    buffer: capacity as usize,
                                };

                                audio_output.replace(get_output(audio_spec)?);
                            }
                        }

                        let decoded_spec = *decoded.spec();
                        let decoded_frames = decoded.frames();
                        let needed_samples = decoded_frames * decoded_spec.channels.count();
                        if let Some(ref buf) = sample_buffer
                            && buf.capacity() < needed_samples
                        {
                            sample_buffer = Some(SampleBuffer::<f32>::new(
                                decoded.capacity().max(decoded_frames) as u64,
                                decoded_spec,
                            ));
                        }

                        if let Some(ref mut buf) = sample_buffer {
                            // Grab out the samples..
                            buf.copy_interleaved_ref(decoded);
                            let decoded_samples = buf.samples();
                            let input_samples_count = (decoded_frames * channels) as u64;

                            // Run EBU R128 on native channel count before stereo duplication.
                            if let Some(ref mut ebu_r128) = ebu_r128 {
                                ebu_r128.add_frames_f32(decoded_samples)?;
                                samples_processed += input_samples_count;

                                let progress =
                                    Player::processed(frames, samples_processed, channels);
                                if self.progress.load(Ordering::Relaxed) != progress {
                                    self.progress.store(progress, Ordering::Relaxed);
                                }

                                // Skip straight to the next packet..
                                continue;
                            }

                            samples_scratch.clear();
                            if mono_playback {
                                samples_scratch.reserve(decoded_samples.len() * 2);
                                for &s in decoded_samples {
                                    samples_scratch.push(s);
                                    samples_scratch.push(s);
                                }
                            } else {
                                samples_scratch.extend_from_slice(decoded_samples);
                            }

                            let mut input_samples_count = decoded_samples.len() as u64;
                            if let Some(stop_sample) = stop_sample {
                                input_samples_count = trim_block_for_stop_sample(
                                    &mut samples_scratch,
                                    samples_processed,
                                    input_samples_count,
                                    stop_sample,
                                    mono_playback,
                                    channels,
                                );
                            }

                            // Apply any gain to the samples..
                            if let Some(gain) = self.gain {
                                for sample in samples_scratch.iter_mut() {
                                    *sample *= gain as f32;
                                }
                            }

                            let mut fade_finished = false;
                            if self.stopping.load(Ordering::Relaxed) {
                                if self.force_stop.load(Ordering::Relaxed) {
                                    // Don't care about the buffer, just end it.
                                    debug!("Force Stop Requested, terminating.");
                                    break 'main Ok(());
                                }

                                if let Some(fade_amount) = fade_amount {
                                    fade_finished = apply_fade_out_block(
                                        &mut samples_scratch,
                                        &mut self.volume,
                                        fade_amount,
                                        if mono_playback { 2 } else { channels },
                                    );
                                } else {
                                    // No fade duration, clear out sample buffer and end.
                                    debug!("Stop Requested, No Fade Out set, Stopping Playback.");
                                    break 'main Ok(());
                                }
                            }

                            // Flush the samples to the Audio Stream without panicking on closed output.
                            if !samples_scratch.is_empty()
                                && let Some(audio_output) = &mut audio_output
                            {
                                audio_output.write(&samples_scratch)?;
                            }

                            if fade_finished {
                                break 'main Ok(());
                            }

                            samples_processed += input_samples_count;

                            // Calculate the Current Processing Percent..
                            let progress = Player::processed(frames, samples_processed, channels);
                            if self.progress.load(Ordering::Relaxed) != progress {
                                self.progress.store(progress, Ordering::Relaxed);
                            }

                            if !self.stopping.load(Ordering::Relaxed)
                                && self.restart_track.swap(false, Ordering::AcqRel)
                            {
                                let seek_time = SeekTo::TimeStamp {
                                    ts: loop_start,
                                    track_id,
                                };
                                samples_processed = match reader.seek(SeekMode::Accurate, seek_time)
                                {
                                    Ok(seeked_to) => {
                                        decoder.reset();
                                        seeked_to.actual_ts * channels as u64
                                    }
                                    Err(e) => {
                                        debug!("Error Seeking: {}", e);
                                        0
                                    }
                                };
                                continue 'main;
                            }

                            if let Some(stop_sample) = stop_sample
                                && samples_processed >= stop_sample
                            {
                                if !self.stopping.load(Ordering::Relaxed)
                                    && (looping || self.restart_track.swap(false, Ordering::AcqRel))
                                {
                                    let seek_time = SeekTo::TimeStamp {
                                        ts: loop_start,
                                        track_id,
                                    };

                                    match reader.seek(SeekMode::Accurate, seek_time) {
                                        Ok(seeked_to) => {
                                            decoder.reset();
                                            samples_processed =
                                                seeked_to.actual_ts * channels as u64;
                                            continue 'main;
                                        }
                                        Err(error) => break 'main Err(error),
                                    }
                                }
                                break 'main Ok(());
                            }
                        }
                    }
                    Err(err) => break Err(err),
                }
            };

            if !self.force_stop.load(Ordering::Relaxed)
                && let Some(ref mut audio_output) = audio_output
            {
                // Flush the remaining ring-buffer samples unless forced to stop.
                audio_output.flush();
            }

            // Catch rapid PlayNext presses that arrived while draining the playback ring buffer.
            let ended_cleanly = match &decode_result {
                Ok(()) => true,
                Err(Error::IoError(err)) if err.kind() == UnexpectedEof => true,
                Err(_) => false,
            };
            if ended_cleanly
                && !self.process_only
                && !self.stopping.load(Ordering::Relaxed)
                && !self.force_stop.load(Ordering::Relaxed)
                && self.restart_track.swap(false, Ordering::AcqRel)
            {
                let seek_time = SeekTo::TimeStamp {
                    ts: loop_start,
                    track_id,
                };
                match reader.seek(SeekMode::Accurate, seek_time) {
                    Ok(seeked_to) => {
                        decoder.reset();
                        samples_processed = seeked_to.actual_ts * channels as u64;
                        // Re-open the output stream cleanly if flush paused it.
                        if let Some(mut output) = audio_output.take() {
                            output.stop();
                        }
                        sample_buffer = None;
                        continue 'playback;
                    }
                    Err(seek_error) => break 'playback Err(seek_error),
                }
            }

            break 'playback decode_result;
        };

        // Stop the playback handler..
        if let Some(mut audio_output) = audio_output {
            audio_output.stop();
        }

        if let Some(ebu_r128) = ebu_r128 {
            // Calculate Gain..
            let mut loudness = ebu_r128.loudness_global()?;
            if loudness == f64::NEG_INFINITY {
                debug!("Unable to Obtain loudness in Mode I, trying M..");
                loudness = ebu_r128.loudness_momentary()?;
            }

            if loudness == f64::NEG_INFINITY {
                debug!("Unable to Obtain loudness in Mode M, Setting Default..");
                self.normalized_gain.store(1.0, Ordering::Relaxed);
            } else {
                let target = -23.0;
                let gain_db = target - loudness;
                let value = f64::powf(10., gain_db / 20.);

                self.normalized_gain.store(value, Ordering::Relaxed);
            }
        }
        decoder.finalize();

        // Symphonia's reader doesn't seem to have a way to check whether we've finished reading
        // bytes for the file, so will continue to try until it hits and EoF then drop an error.
        //
        // We're going to suppress that error here, with the assumption that if it's reached, the
        // file has ended, and playback is complete. It's not ideal, but we'll work with it.
        if let Err(error) = result {
            if let Error::IoError(ref error) = error
                && error.kind() == UnexpectedEof
            {
                return Ok(());
            }

            // Otherwise, throw this error up.
            bail!(error)
        }
        Ok(())
    }

    fn processed(total_frames: Option<u64>, current_frame: u64, channels: usize) -> u8 {
        // Calculate the Current Processing Percent..
        if let Some(frames) = total_frames
            && frames > 0
            && channels > 0
        {
            let frames_processed = current_frame / channels as u64;
            let processed_ratio = (frames_processed as f64 / frames as f64).clamp(0.0, 1.0);
            return (processed_ratio * 100.0) as u8;
        }
        0
    }

    pub fn get_state(&self) -> PlayerState {
        PlayerState {
            playing_file: self.file.clone(),
            stopping: self.stopping.clone(),
            force_stop: self.force_stop.clone(),
            restart_track: self.restart_track.clone(),
            progress: self.progress.clone(),
            error: self.error.clone(),
            calculated_gain: self.normalized_gain.clone(),
        }
    }
}

#[derive(Debug)]
pub struct PlayerState {
    // Note the file being played..
    pub playing_file: PathBuf,

    pub stopping: Arc<AtomicBool>,
    pub force_stop: Arc<AtomicBool>,

    // This is used for triggering a seek back the the beginning
    pub restart_track: Arc<AtomicBool>,

    // These are generally read only from the outside..
    pub progress: Arc<AtomicU8>,
    pub error: Arc<Mutex<Option<String>>>,

    // Specifically for calculating the gain..
    pub calculated_gain: Arc<AtomicF64>,
}

/// Truncates `samples_scratch` before `audio_output.write` so playback stops on the exact
/// `stop_sample` boundary instead of overshooting by up to one full decoded packet.
fn trim_block_for_stop_sample(
    samples_scratch: &mut Vec<f32>,
    samples_processed: u64,
    input_samples_count: u64,
    stop_sample: u64,
    mono_playback: bool,
    channels: usize,
) -> u64 {
    if samples_processed + input_samples_count <= stop_sample {
        return input_samples_count;
    }

    let remaining = stop_sample.saturating_sub(samples_processed) as usize;
    let aligned_input = if channels > 1 {
        remaining - (remaining % channels)
    } else {
        remaining
    };
    let out_len = if mono_playback {
        aligned_input.saturating_mul(2)
    } else {
        aligned_input
    };
    samples_scratch.truncate(out_len.min(samples_scratch.len()));
    aligned_input as u64
}

/// Applies linear fade-out to `samples_scratch` and truncates cleanly at the frame where
/// `volume` reaches 0.0 so the computed tail is written before stopping. Returns `true` when
/// fade-out completed within this block.
fn apply_fade_out_block(
    samples_scratch: &mut Vec<f32>,
    volume: &mut f32,
    fade_amount: f32,
    output_channels: usize,
) -> bool {
    let ch = output_channels.max(1);
    for (idx, sample) in samples_scratch.iter_mut().enumerate() {
        *sample *= volume.max(0.0);
        *volume -= fade_amount;
        if *volume <= 0.0 {
            let mut end = idx + 1;
            let rem = end % ch;
            if rem != 0 {
                let pad = ch - rem;
                for extra in samples_scratch.iter_mut().skip(end).take(pad) {
                    *extra = 0.0;
                }
                end = (end + pad).min(samples_scratch.len());
            }
            samples_scratch.truncate(end);
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{Player, apply_fade_out_block, trim_block_for_stop_sample};
    use std::path::PathBuf;

    #[test]
    fn new_returns_err_instead_of_panicking_for_missing_file() {
        let missing = PathBuf::from("nonexistent_goxlr_sample_file_12345.wav");
        assert!(Player::new(&missing, None, None, None, None, None).is_err());
    }

    #[test]
    fn trim_block_truncates_mono_and_stereo_at_exact_stop_sample() {
        // Stereo: 4 frames (8 samples), stop at sample 4 (2 frames).
        let mut stereo = vec![1.0_f32; 8];
        let used = trim_block_for_stop_sample(&mut stereo, 0, 8, 4, false, 2);
        assert_eq!(used, 4);
        assert_eq!(stereo.len(), 4);

        // Mono expanded to stereo: 4 native samples -> 8 output samples, stop at native sample 3.
        let mut mono_expanded = vec![0.5_f32; 8];
        let used_mono = trim_block_for_stop_sample(&mut mono_expanded, 10, 4, 13, true, 1);
        assert_eq!(used_mono, 3);
        assert_eq!(mono_expanded.len(), 6);
    }

    #[test]
    fn apply_fade_out_preserves_computed_tail_aligned_to_frame() {
        let mut block = vec![1.0_f32; 8];
        let mut volume = 0.5_f32;
        let finished = apply_fade_out_block(&mut block, &mut volume, 0.2_f32, 2);
        assert!(finished);
        // Volume hits <=0 at idx 2 (0.5 -> 0.3 -> 0.1 -> -0.1); aligned to stereo frame -> 4 samples, 4th zeroed.
        assert_eq!(block.len(), 4);
        assert!((block[0] - 0.5).abs() < 1e-5);
        assert!((block[1] - 0.3).abs() < 1e-5);
        assert!((block[2] - 0.1).abs() < 1e-5);
        assert_eq!(block[3], 0.0);
    }
}
