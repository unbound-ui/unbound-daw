use rtrb::{Consumer, Producer, RingBuffer};
use thiserror::Error;
use triple_buffer::{Input, Output, triple_buffer};
use unbound_daw_core::timebase::SampleRate;

use crate::snapshot::MAX_METER_TRACKS;
use crate::telemetry_fft::fft_analyzer::{FftSize, FftSpectrumAnalyzer};
use crate::telemetry_fft::loudness::LoudnessAndCorrelationMeter;
use crate::telemetry_fft::snapshot::{TelemetryFftSnapshot, TrackGainReductionSnapshot};

pub const DEFAULT_TELEMETRY_TARGET_FPS: f32 = 60.0;
pub const DEFAULT_SPECTRUM_SMOOTHING_ALPHA: f32 = 0.65;
pub const DEFAULT_PEAK_HOLD_DECAY_DB_PER_SEC: f32 = 0.0;
pub const DEFAULT_CORRELATION_TIME_CONSTANT_SEC: f32 = 0.3;
pub const DEFAULT_RAW_TAP_CAPACITY_FRAMES: usize = 4096;
const CONTROL_RING_CAPACITY: usize = 32;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum TelemetryFftError {
    #[error("target_fps must be finite and in (0.0, 240.0], got {0}")]
    InvalidTargetFps(f32),
    #[error("smoothing_alpha must be finite and in [0.0, 1.0), got {0}")]
    InvalidSmoothingAlpha(f32),
    #[error("peak_hold_decay_db_per_sec must be finite and >= 0.0, got {0}")]
    InvalidPeakHoldDecay(f32),
    #[error("correlation_time_constant_sec must be finite and > 0.0, got {0}")]
    InvalidCorrelationTimeConstant(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TelemetryFftConfig {
    pub sample_rate: SampleRate,
    pub fft_size: FftSize,
    pub target_fps: f32,
    pub smoothing_alpha: f32,
    pub peak_hold_decay_db_per_sec: f32,
    pub correlation_time_constant_sec: f32,
    pub raw_tap_capacity_frames: usize,
}

impl TelemetryFftConfig {
    pub const fn new(sample_rate: SampleRate) -> Self {
        Self {
            sample_rate,
            fft_size: FftSize::Fft2048,
            target_fps: DEFAULT_TELEMETRY_TARGET_FPS,
            smoothing_alpha: DEFAULT_SPECTRUM_SMOOTHING_ALPHA,
            peak_hold_decay_db_per_sec: DEFAULT_PEAK_HOLD_DECAY_DB_PER_SEC,
            correlation_time_constant_sec: DEFAULT_CORRELATION_TIME_CONSTANT_SEC,
            raw_tap_capacity_frames: DEFAULT_RAW_TAP_CAPACITY_FRAMES,
        }
    }

    pub fn validate(&self) -> Result<(), TelemetryFftError> {
        if !self.target_fps.is_finite() || self.target_fps <= 0.0 || self.target_fps > 240.0 {
            return Err(TelemetryFftError::InvalidTargetFps(self.target_fps));
        }
        if !self.smoothing_alpha.is_finite()
            || self.smoothing_alpha < 0.0
            || self.smoothing_alpha >= 1.0
        {
            return Err(TelemetryFftError::InvalidSmoothingAlpha(
                self.smoothing_alpha,
            ));
        }
        if !self.peak_hold_decay_db_per_sec.is_finite() || self.peak_hold_decay_db_per_sec < 0.0 {
            return Err(TelemetryFftError::InvalidPeakHoldDecay(
                self.peak_hold_decay_db_per_sec,
            ));
        }
        if !self.correlation_time_constant_sec.is_finite()
            || self.correlation_time_constant_sec <= 0.0
        {
            return Err(TelemetryFftError::InvalidCorrelationTimeConstant(
                self.correlation_time_constant_sec,
            ));
        }
        Ok(())
    }

    pub fn publish_interval_frames(&self) -> usize {
        ((f64::from(self.sample_rate.get()) / f64::from(self.target_fps)).round() as usize).max(1)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TelemetryControlCommand {
    ResetIntegrated,
    ResetPeakHold,
    ResetAll,
}

pub struct TelemetryFftProducer {
    sample_rate_hz: u32,
    fft_size: usize,
    bin_count: usize,
    publish_interval_frames: usize,
    frames_since_publish: usize,
    total_frames_processed: u64,
    dropped_raw_tap_frames: u64,
    sequence: u64,
    fft: FftSpectrumAnalyzer,
    loudness: LoudnessAndCorrelationMeter,
    track_gr_count: u8,
    track_gain_reductions: [TrackGainReductionSnapshot; MAX_METER_TRACKS],
    snapshot_input: Input<TelemetryFftSnapshot>,
    control_rx: Consumer<TelemetryControlCommand>,
    raw_tap_tx: Option<Producer<[f32; 2]>>,
}

impl TelemetryFftProducer {
    pub fn push_stereo_frame(&mut self, left: f32, right: f32) -> bool {
        self.drain_control_commands();

        let clean_l = sanitize_sample_f32(left);
        let clean_r = sanitize_sample_f32(right);

        if let Some(ref mut tap) = self.raw_tap_tx
            && tap.push([clean_l, clean_r]).is_err()
        {
            self.dropped_raw_tap_frames = self.dropped_raw_tap_frames.saturating_add(1);
        }

        let dl = f64::from(clean_l);
        let dr = f64::from(clean_r);
        self.fft.push_mono((dl + dr) * 0.5);
        self.loudness.process_frame(dl, dr);

        self.total_frames_processed = self.total_frames_processed.saturating_add(1);
        self.frames_since_publish = self.frames_since_publish.saturating_add(1);

        if self.frames_since_publish >= self.publish_interval_frames {
            self.frames_since_publish = 0;
            self.publish_snapshot_internal();
            true
        } else {
            false
        }
    }

    pub fn push_stereo_slices(&mut self, left: &[f32], right: &[f32]) -> usize {
        self.drain_control_commands();

        let mut published = 0_usize;
        for (&l, &r) in left.iter().zip(right.iter()) {
            let clean_l = sanitize_sample_f32(l);
            let clean_r = sanitize_sample_f32(r);

            if let Some(ref mut tap) = self.raw_tap_tx
                && tap.push([clean_l, clean_r]).is_err()
            {
                self.dropped_raw_tap_frames = self.dropped_raw_tap_frames.saturating_add(1);
            }

            let dl = f64::from(clean_l);
            let dr = f64::from(clean_r);
            self.fft.push_mono((dl + dr) * 0.5);
            self.loudness.process_frame(dl, dr);

            self.total_frames_processed = self.total_frames_processed.saturating_add(1);
            self.frames_since_publish = self.frames_since_publish.saturating_add(1);

            if self.frames_since_publish >= self.publish_interval_frames {
                self.frames_since_publish = 0;
                self.publish_snapshot_internal();
                published += 1;
            }
        }
        published
    }

    pub fn push_interleaved_stereo(&mut self, interleaved: &[f32]) -> usize {
        self.drain_control_commands();

        let mut published = 0_usize;
        for pair in interleaved.chunks_exact(2) {
            let clean_l = sanitize_sample_f32(pair[0]);
            let clean_r = sanitize_sample_f32(pair[1]);

            if let Some(ref mut tap) = self.raw_tap_tx
                && tap.push([clean_l, clean_r]).is_err()
            {
                self.dropped_raw_tap_frames = self.dropped_raw_tap_frames.saturating_add(1);
            }

            let dl = f64::from(clean_l);
            let dr = f64::from(clean_r);
            self.fft.push_mono((dl + dr) * 0.5);
            self.loudness.process_frame(dl, dr);

            self.total_frames_processed = self.total_frames_processed.saturating_add(1);
            self.frames_since_publish = self.frames_since_publish.saturating_add(1);

            if self.frames_since_publish >= self.publish_interval_frames {
                self.frames_since_publish = 0;
                self.publish_snapshot_internal();
                published += 1;
            }
        }
        published
    }

    pub fn report_track_gain_reduction(&mut self, track_id: u64, gain_reduction_db: f32) -> bool {
        self.drain_control_commands();

        let gr = if gain_reduction_db.is_finite() {
            gain_reduction_db.min(0.0)
        } else {
            0.0
        };
        let count = usize::from(self.track_gr_count).min(MAX_METER_TRACKS);
        for entry in &mut self.track_gain_reductions[..count] {
            if entry.active && entry.track_id == track_id {
                entry.gain_reduction_db = gr;
                entry.peak_hold_db = entry.peak_hold_db.min(gr);
                return true;
            }
        }
        if count >= MAX_METER_TRACKS {
            return false;
        }
        self.track_gain_reductions[count] = TrackGainReductionSnapshot {
            track_id,
            gain_reduction_db: gr,
            peak_hold_db: gr,
            active: true,
        };
        self.track_gr_count = (count + 1) as u8;
        true
    }

    pub fn clear_track_gain_reductions(&mut self) {
        self.track_gr_count = 0;
        self.track_gain_reductions = [TrackGainReductionSnapshot::empty(); MAX_METER_TRACKS];
    }

    pub fn publish_now(&mut self) {
        self.drain_control_commands();
        self.frames_since_publish = 0;
        self.publish_snapshot_internal();
    }

    pub fn reset_integrated(&mut self) {
        self.loudness.reset_integrated();
    }

    pub fn reset_peak_hold(&mut self) {
        self.fft.reset_peak_hold();
        self.loudness.reset_peak_hold();
        let count = usize::from(self.track_gr_count).min(MAX_METER_TRACKS);
        for entry in &mut self.track_gain_reductions[..count] {
            entry.peak_hold_db = entry.gain_reduction_db;
        }
    }

    pub fn reset_all(&mut self) {
        self.fft.reset_all();
        self.loudness.reset_all();
        self.clear_track_gain_reductions();
        self.frames_since_publish = 0;
    }

    pub const fn publish_interval_frames(&self) -> usize {
        self.publish_interval_frames
    }

    pub const fn total_frames_processed(&self) -> u64 {
        self.total_frames_processed
    }

    pub const fn published_snapshots(&self) -> u64 {
        self.sequence
    }

    pub const fn dropped_raw_tap_frames(&self) -> u64 {
        self.dropped_raw_tap_frames
    }

    fn drain_control_commands(&mut self) {
        while let Ok(cmd) = self.control_rx.pop() {
            match cmd {
                TelemetryControlCommand::ResetIntegrated => self.reset_integrated(),
                TelemetryControlCommand::ResetPeakHold => self.reset_peak_hold(),
                TelemetryControlCommand::ResetAll => self.reset_all(),
            }
        }
    }

    fn publish_snapshot_internal(&mut self) {
        self.fft.compute_and_update();
        let loudness = self.loudness.take_snapshot();
        let phase_correlation = self.loudness.phase_correlation();
        self.sequence = self.sequence.saturating_add(1);

        let dst = self.snapshot_input.input_buffer_mut();
        dst.sample_rate_hz = self.sample_rate_hz;
        dst.fft_size = self.fft_size;
        dst.bin_count = self.bin_count;
        self.fft
            .write_into_snapshot(&mut dst.spectrum_dbfs, &mut dst.spectrum_peak_hold_dbfs);
        dst.phase_correlation = phase_correlation;
        dst.loudness = loudness;
        dst.track_gr_count = self.track_gr_count;
        dst.track_gain_reductions = self.track_gain_reductions;
        dst.total_frames_processed = self.total_frames_processed;
        dst.dropped_raw_tap_frames = self.dropped_raw_tap_frames;
        dst.sequence = self.sequence;
        self.snapshot_input.publish();
    }
}

pub struct TelemetryFftConsumer {
    snapshot_output: Output<TelemetryFftSnapshot>,
    control_tx: Producer<TelemetryControlCommand>,
    raw_tap_rx: Option<Consumer<[f32; 2]>>,
}

impl TelemetryFftConsumer {
    pub fn latest(&mut self) -> TelemetryFftSnapshot {
        *self.snapshot_output.read()
    }

    pub fn latest_ref(&mut self) -> &TelemetryFftSnapshot {
        self.snapshot_output.read()
    }

    pub fn updated(&self) -> bool {
        self.snapshot_output.updated()
    }

    pub fn request_reset_integrated(&mut self) -> bool {
        self.control_tx
            .push(TelemetryControlCommand::ResetIntegrated)
            .is_ok()
    }

    pub fn request_reset_peak_hold(&mut self) -> bool {
        self.control_tx
            .push(TelemetryControlCommand::ResetPeakHold)
            .is_ok()
    }

    pub fn request_reset_all(&mut self) -> bool {
        self.control_tx
            .push(TelemetryControlCommand::ResetAll)
            .is_ok()
    }

    pub fn try_pop_raw_stereo_frame(&mut self) -> Option<[f32; 2]> {
        self.raw_tap_rx.as_mut().and_then(|rx| rx.pop().ok())
    }

    pub fn drain_raw_stereo_frames(&mut self, out: &mut [[f32; 2]]) -> usize {
        let Some(ref mut rx) = self.raw_tap_rx else {
            return 0;
        };
        let mut drained = 0_usize;
        for slot in out.iter_mut() {
            match rx.pop() {
                Ok(frame) => {
                    *slot = frame;
                    drained += 1;
                }
                Err(_) => break,
            }
        }
        drained
    }
}

pub fn create_telemetry_fft_channel(
    config: TelemetryFftConfig,
) -> Result<(TelemetryFftProducer, TelemetryFftConsumer), TelemetryFftError> {
    config.validate()?;

    let sample_rate_hz = config.sample_rate.get();
    let fft_size = config.fft_size.len();
    let bin_count = config.fft_size.bin_count();
    let publish_interval_frames = config.publish_interval_frames();
    let publish_interval_sec = (publish_interval_frames as f32) / (sample_rate_hz as f32);

    let initial = TelemetryFftSnapshot::initial(sample_rate_hz, fft_size);
    let (snapshot_input, snapshot_output) = triple_buffer(&initial);
    let (control_tx, control_rx) = RingBuffer::<TelemetryControlCommand>::new(CONTROL_RING_CAPACITY);
    let (raw_tap_tx, raw_tap_rx) = if config.raw_tap_capacity_frames > 0 {
        let (tx, rx) = RingBuffer::<[f32; 2]>::new(config.raw_tap_capacity_frames);
        (Some(tx), Some(rx))
    } else {
        (None, None)
    };

    let producer = TelemetryFftProducer {
        sample_rate_hz,
        fft_size,
        bin_count,
        publish_interval_frames,
        frames_since_publish: 0,
        total_frames_processed: 0,
        dropped_raw_tap_frames: 0,
        sequence: 0,
        fft: FftSpectrumAnalyzer::new(
            config.fft_size,
            config.smoothing_alpha,
            config.peak_hold_decay_db_per_sec,
            publish_interval_sec,
        ),
        loudness: LoudnessAndCorrelationMeter::new(
            config.sample_rate,
            config.correlation_time_constant_sec,
        ),
        track_gr_count: 0,
        track_gain_reductions: [TrackGainReductionSnapshot::empty(); MAX_METER_TRACKS],
        snapshot_input,
        control_rx,
        raw_tap_tx,
    };

    let consumer = TelemetryFftConsumer {
        snapshot_output,
        control_tx,
        raw_tap_rx,
    };

    Ok((producer, consumer))
}

#[inline]
fn sanitize_sample_f32(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}
