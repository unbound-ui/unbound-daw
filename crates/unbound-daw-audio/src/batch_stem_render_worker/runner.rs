use core::f32::consts::FRAC_PI_2;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{
    BATCH_STEM_RENDER_WORKER_KEY, BATCH_STEM_WORKER_SCHEMA_VERSION, BatchQueueProgressSummary,
    BatchQueueStatus, BatchRenderProgressEvent, BatchRenderSummary, BatchRenderWorkerConfig,
    BatchStemRenderWorkerError, CancelReason, CancelToken, DENORMAL_FLOOR_F32, FadeCurve,
    MAX_BATCH_STEM_SLOTS, MAX_CHANNELS, MAX_PROGRESS_BPS, MAX_SAMPLE_RATE_HZ, MIN_DB_FLOOR,
    MIN_LINEAR_DB_FLOOR, MIN_SAMPLE_RATE_HZ, NormalizeGainPlan, OVERSAMPLE_TAPS,
    OfflineNormalizeStats, SILENCE_ENERGY_FLOOR_F64, StemNormalizeConfig, StemRenderJobSpec,
    StemRenderSource, StemTaskRenderReport, StemTaskStatus, WorkerStemTask,
};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

const OVERSAMPLE_PHASE_0: [f32; OVERSAMPLE_TAPS] =
    [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];

const OVERSAMPLE_PHASE_1: [f32; OVERSAMPLE_TAPS] = [
    0.000592, -0.003382, 0.012476, -0.036924, 0.114612, 0.899848, 0.181623, -0.068089, 0.025814,
    -0.008568, 0.002016, -0.000018,
];

const OVERSAMPLE_PHASE_2: [f32; OVERSAMPLE_TAPS] = [
    0.000842, -0.006127, 0.024184, -0.069546, 0.193204, 0.629098, 0.629098, 0.193204, -0.069546,
    0.024184, -0.006127, 0.000842,
];

const OVERSAMPLE_PHASE_3: [f32; OVERSAMPLE_TAPS] = [
    -0.000018, 0.002016, -0.008568, 0.025814, -0.068089, 0.181623, 0.899848, 0.114612, -0.036924,
    0.012476, -0.003382, 0.000592,
];

const OVERSAMPLE_PHASE_2_SUM: f32 = 1.54331;
const OVERSAMPLE_PHASE_1_SUM: f32 = 1.12000;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SanitizeOutcome {
    pub value: f32,
    pub was_sanitized: bool,
}

#[inline]
pub fn sanitize_sample(sample: f32) -> SanitizeOutcome {
    if !sample.is_finite() {
        return SanitizeOutcome {
            value: 0.0,
            was_sanitized: true,
        };
    }
    if sample == 0.0 {
        return SanitizeOutcome {
            value: 0.0,
            was_sanitized: false,
        };
    }
    if sample.is_subnormal() || sample.abs() < DENORMAL_FLOOR_F32 {
        return SanitizeOutcome {
            value: 0.0,
            was_sanitized: true,
        };
    }
    SanitizeOutcome {
        value: sample,
        was_sanitized: false,
    }
}

#[inline]
pub fn sanitize_sample_value(sample: f32) -> f32 {
    sanitize_sample(sample).value
}

pub fn sanitize_buffer_in_place(buffer: &mut [f32]) -> u64 {
    let mut sanitized_count = 0_u64;
    for sample in buffer.iter_mut() {
        let out = sanitize_sample(*sample);
        *sample = out.value;
        if out.was_sanitized {
            sanitized_count = sanitized_count.saturating_add(1);
        }
    }
    sanitized_count
}

#[inline]
pub fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 0.0;
    }
    let clamped = db.clamp(-144.0, 48.0);
    let linear = (10.0_f32).powf(clamped * 0.05);
    sanitize_sample_value(linear)
}

#[inline]
pub fn linear_to_db(linear: f32) -> f32 {
    let mag = sanitize_sample_value(linear).abs();
    if mag <= MIN_LINEAR_DB_FLOOR {
        return MIN_DB_FLOOR;
    }
    let db = 20.0 * mag.log10();
    if db.is_finite() { db } else { MIN_DB_FLOOR }
}

pub fn compute_normalize_gain_plan(
    measured_lufs: f32,
    config: &StemNormalizeConfig,
) -> NormalizeGainPlan {
    let cfg = config.sanitized();
    if !measured_lufs.is_finite() {
        return NormalizeGainPlan {
            target_lufs: cfg.target_lufs,
            measured_lufs: MIN_DB_FLOOR,
            raw_delta_db: 0.0,
            applied_gain_db: 0.0,
            applied_gain_linear: 1.0,
            clamped_high: false,
            clamped_low: false,
            silence_bypassed: true,
            input_non_finite: true,
        };
    }

    if measured_lufs <= cfg.silence_gate_lufs {
        return NormalizeGainPlan {
            target_lufs: cfg.target_lufs,
            measured_lufs,
            raw_delta_db: 0.0,
            applied_gain_db: 0.0,
            applied_gain_linear: 1.0,
            clamped_high: false,
            clamped_low: false,
            silence_bypassed: true,
            input_non_finite: false,
        };
    }

    let raw_delta_db = cfg.target_lufs - measured_lufs;
    let min_gain = -cfg.max_gain_cut_db;
    let max_gain = cfg.max_gain_boost_db;
    let clamped_high = raw_delta_db > max_gain;
    let clamped_low = raw_delta_db < min_gain;
    let applied_gain_db = raw_delta_db.clamp(min_gain, max_gain);
    let applied_gain_linear = db_to_linear(applied_gain_db);

    NormalizeGainPlan {
        target_lufs: cfg.target_lufs,
        measured_lufs,
        raw_delta_db: if raw_delta_db == 0.0 {
            0.0
        } else {
            raw_delta_db
        },
        applied_gain_db: if applied_gain_db == 0.0 {
            0.0
        } else {
            applied_gain_db
        },
        applied_gain_linear,
        clamped_high,
        clamped_low,
        silence_bypassed: false,
        input_non_finite: false,
    }
}

#[inline]
pub fn evaluate_fade_curve(progress: f32, curve: FadeCurve) -> f32 {
    if !progress.is_finite() {
        return 0.0;
    }
    let t = progress.clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let shaped = match curve {
        FadeCurve::Linear => t,
        FadeCurve::EqualPower => (t * FRAC_PI_2).sin(),
        FadeCurve::SCurve => t * t * (3.0 - 2.0 * t),
    };
    shaped.clamp(0.0, 1.0)
}

#[inline]
pub fn compute_fade_gain(
    frame_index: u64,
    total_frames: u64,
    fade_in_samples: u64,
    fade_out_samples: u64,
    curve: FadeCurve,
) -> f32 {
    let fade_in = if fade_in_samples > 0 && frame_index < fade_in_samples {
        let p = (frame_index as f64 / fade_in_samples as f64) as f32;
        evaluate_fade_curve(p, curve)
    } else {
        1.0
    };

    let fade_out = if total_frames > 0 && fade_out_samples > 0 {
        let fade_out_start = total_frames.saturating_sub(fade_out_samples);
        if frame_index >= fade_out_start {
            let remaining = total_frames.saturating_sub(frame_index);
            let p = (remaining as f64 / fade_out_samples as f64) as f32;
            evaluate_fade_curve(p, curve)
        } else {
            1.0
        }
    } else {
        1.0
    };

    sanitize_sample_value((fade_in * fade_out).clamp(0.0, 1.0))
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        let next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let next_z2 = c.b2 * input - c.a2 * out;
        self.z1 = if next_z1.is_finite() && next_z1.abs() >= 1.0e-30 {
            next_z1
        } else {
            0.0
        };
        self.z2 = if next_z2.is_finite() && next_z2.abs() >= 1.0e-30 {
            next_z2
        } else {
            0.0
        };
        if out.is_finite() { out } else { 0.0 }
    }
}

fn k_weight_shelf_coeffs(sample_rate_hz: f64) -> BiquadCoeffs {
    let f0 = 1681.974_450_955_533;
    let g_db = 3.999_843_853_973_347;
    let q = 0.707_175_236_955_419_6;
    let k = (core::f64::consts::PI * f0 / sample_rate_hz).tan();
    let vh = (10.0_f64).powf(g_db / 20.0);
    let vb = vh.powf(0.499_666_774_154_541_6);
    let a0 = 1.0 + k / q + k * k;
    BiquadCoeffs {
        b0: (vh + vb * k / q + k * k) / a0,
        b1: 2.0 * (k * k - vh) / a0,
        b2: (vh - vb * k / q + k * k) / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    }
}

fn k_weight_highpass_coeffs(sample_rate_hz: f64) -> BiquadCoeffs {
    let f0 = 38.135_470_876_024_44;
    let q = 0.500_327_037_323_877_3;
    let k = (core::f64::consts::PI * f0 / sample_rate_hz).tan();
    let a0 = 1.0 + k / q + k * k;
    BiquadCoeffs {
        b0: 1.0 / a0,
        b1: -2.0 / a0,
        b2: 1.0 / a0,
        a1: 2.0 * (k * k - 1.0) / a0,
        a2: (1.0 - k / q + k * k) / a0,
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OfflineLufsMeter {
    channels: usize,
    sample_rate_hz: f32,
    shelf_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    shelf_state: [BiquadState; MAX_CHANNELS],
    hp_state: [BiquadState; MAX_CHANNELS],
    channel_energy: [f64; MAX_CHANNELS],
    frames_measured: u64,
    sanitized_samples: u64,
}

impl OfflineLufsMeter {
    pub fn new(sample_rate_hz: f32, channels: usize) -> Result<Self, BatchStemRenderWorkerError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(BatchStemRenderWorkerError::InvalidChannelCount { channels });
        }
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(BatchStemRenderWorkerError::InvalidSampleRate {
                task_id: 0,
                sample_rate_hz: if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
                    sample_rate_hz as u32
                } else {
                    0
                },
            });
        }
        let sr = sample_rate_hz as f64;
        Ok(Self {
            channels,
            sample_rate_hz,
            shelf_coeffs: k_weight_shelf_coeffs(sr),
            hp_coeffs: k_weight_highpass_coeffs(sr),
            shelf_state: [BiquadState::default(); MAX_CHANNELS],
            hp_state: [BiquadState::default(); MAX_CHANNELS],
            channel_energy: [0.0; MAX_CHANNELS],
            frames_measured: 0,
            sanitized_samples: 0,
        })
    }

    pub fn reset(&mut self) {
        for ch in 0..MAX_CHANNELS {
            self.shelf_state[ch].reset();
            self.hp_state[ch].reset();
            self.channel_energy[ch] = 0.0;
        }
        self.frames_measured = 0;
        self.sanitized_samples = 0;
    }

    #[inline]
    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    #[inline]
    pub fn channels(&self) -> usize {
        self.channels
    }

    #[inline]
    pub fn frames_measured(&self) -> u64 {
        self.frames_measured
    }

    #[inline]
    pub fn sanitized_samples(&self) -> u64 {
        self.sanitized_samples
    }

    pub fn push_interleaved(&mut self, samples: &[f32]) -> Result<(), BatchStemRenderWorkerError> {
        if !samples.len().is_multiple_of(self.channels) {
            return Err(BatchStemRenderWorkerError::BufferAlignmentMismatch {
                samples: samples.len(),
                channels: self.channels,
            });
        }
        let mut offset = 0;
        while offset < samples.len() {
            for ch in 0..self.channels {
                let clean = sanitize_sample(samples[offset + ch]);
                if clean.was_sanitized {
                    self.sanitized_samples = self.sanitized_samples.saturating_add(1);
                }
                let s = self.shelf_state[ch].process(clean.value as f64, self.shelf_coeffs);
                let y = self.hp_state[ch].process(s, self.hp_coeffs);
                self.channel_energy[ch] += y * y;
            }
            self.frames_measured = self.frames_measured.saturating_add(1);
            offset += self.channels;
        }
        Ok(())
    }

    pub fn measured_lufs(&self) -> f32 {
        if self.frames_measured == 0 {
            return MIN_DB_FLOOR;
        }
        let denom = self.frames_measured as f64;
        let mut mean_square = 0.0_f64;
        for ch in 0..self.channels {
            let weight = if self.channels >= 5 && ch == 3 {
                0.0
            } else if self.channels >= 5 && (ch == 4 || ch == 5) {
                1.412_537_544_622_754_4
            } else {
                1.0
            };
            mean_square += weight * (self.channel_energy[ch] / denom);
        }
        if !mean_square.is_finite() || mean_square <= SILENCE_ENERGY_FLOOR_F64 {
            return MIN_DB_FLOOR;
        }
        let lufs = -0.691 + 10.0 * mean_square.log10();
        if lufs.is_finite() {
            (lufs as f32).clamp(MIN_DB_FLOOR, 24.0)
        } else {
            MIN_DB_FLOOR
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct TruePeakHistory {
    ring: [f32; OVERSAMPLE_TAPS],
    write_pos: usize,
}

impl Default for TruePeakHistory {
    fn default() -> Self {
        Self {
            ring: [0.0; OVERSAMPLE_TAPS],
            write_pos: 0,
        }
    }
}

impl TruePeakHistory {
    #[inline]
    fn reset(&mut self) {
        self.ring = [0.0; OVERSAMPLE_TAPS];
        self.write_pos = 0;
    }

    #[inline]
    fn push_and_estimate_peak(&mut self, sample: f32) -> f32 {
        self.ring[self.write_pos] = sample;
        let mut max_abs = sample.abs();
        let mut p0 = 0.0_f32;
        let mut p1 = 0.0_f32;
        let mut p2 = 0.0_f32;
        let mut p3 = 0.0_f32;
        for tap in 0..OVERSAMPLE_TAPS {
            let idx = (self.write_pos + OVERSAMPLE_TAPS - tap) % OVERSAMPLE_TAPS;
            let x = self.ring[idx];
            p0 += x * OVERSAMPLE_PHASE_0[tap];
            p1 += x * OVERSAMPLE_PHASE_1[tap];
            p2 += x * OVERSAMPLE_PHASE_2[tap];
            p3 += x * OVERSAMPLE_PHASE_3[tap];
        }
        let a0 = p0.abs();
        let a1 = (p1 / OVERSAMPLE_PHASE_1_SUM).abs();
        let a2 = (p2 / OVERSAMPLE_PHASE_2_SUM).abs();
        let a3 = p3.abs() / OVERSAMPLE_PHASE_1_SUM;
        if a0 > max_abs {
            max_abs = a0;
        }
        if a1 > max_abs {
            max_abs = a1;
        }
        if a2 > max_abs {
            max_abs = a2;
        }
        if a3 > max_abs {
            max_abs = a3;
        }
        self.write_pos = (self.write_pos + 1) % OVERSAMPLE_TAPS;
        sanitize_sample_value(max_abs)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OfflineNormalizeProcessor {
    channels: usize,
    config: StemNormalizeConfig,
    gain_plan: NormalizeGainPlan,
    ceiling_linear: f32,
    attack_coeff: f32,
    release_coeff: f32,
    total_frames: u64,
    frame_index: u64,
    envelope_gain: f32,
    history: [TruePeakHistory; MAX_CHANNELS],
    stats: OfflineNormalizeStats,
}

impl OfflineNormalizeProcessor {
    pub fn new(
        channels: usize,
        config: StemNormalizeConfig,
        measured_lufs: f32,
        total_frames: u64,
    ) -> Result<Self, BatchStemRenderWorkerError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(BatchStemRenderWorkerError::InvalidChannelCount { channels });
        }
        if !config.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz)
        {
            return Err(BatchStemRenderWorkerError::InvalidSampleRate {
                task_id: 0,
                sample_rate_hz: if config.sample_rate_hz.is_finite() && config.sample_rate_hz > 0.0
                {
                    config.sample_rate_hz as u32
                } else {
                    0
                },
            });
        }
        let cfg = config.sanitized();
        let gain_plan = compute_normalize_gain_plan(measured_lufs, &cfg);
        let ceiling_linear = db_to_linear(cfg.true_peak_ceiling_dbtp).clamp(0.0, 1.0);
        let attack_coeff = time_ms_to_coeff(cfg.limiter_attack_ms, cfg.sample_rate_hz);
        let release_coeff = time_ms_to_coeff(cfg.limiter_release_ms, cfg.sample_rate_hz);

        Ok(Self {
            channels,
            config: cfg,
            gain_plan,
            ceiling_linear,
            attack_coeff,
            release_coeff,
            total_frames,
            frame_index: 0,
            envelope_gain: 1.0,
            history: [TruePeakHistory::default(); MAX_CHANNELS],
            stats: OfflineNormalizeStats::default(),
        })
    }

    pub fn reset(&mut self) {
        self.frame_index = 0;
        self.envelope_gain = 1.0;
        for ch in 0..MAX_CHANNELS {
            self.history[ch].reset();
        }
        self.stats = OfflineNormalizeStats::default();
    }

    #[inline]
    pub fn channels(&self) -> usize {
        self.channels
    }

    #[inline]
    pub fn gain_plan(&self) -> NormalizeGainPlan {
        self.gain_plan
    }

    #[inline]
    pub fn ceiling_linear(&self) -> f32 {
        self.ceiling_linear
    }

    #[inline]
    pub fn frame_index(&self) -> u64 {
        self.frame_index
    }

    #[inline]
    pub fn stats(&self) -> OfflineNormalizeStats {
        self.stats
    }

    pub fn process_interleaved(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), BatchStemRenderWorkerError> {
        if !buffer.len().is_multiple_of(self.channels) {
            return Err(BatchStemRenderWorkerError::BufferAlignmentMismatch {
                samples: buffer.len(),
                channels: self.channels,
            });
        }
        let mut frame = [0.0_f32; MAX_CHANNELS];
        let mut offset = 0;
        while offset < buffer.len() {
            for ch in 0..self.channels {
                frame[ch] = buffer[offset + ch];
            }
            self.process_frame_internal(&mut frame[..self.channels]);
            for ch in 0..self.channels {
                buffer[offset + ch] = frame[ch];
            }
            offset += self.channels;
        }
        Ok(())
    }

    pub fn process_planar(
        &mut self,
        channels_buf: &mut [&mut [f32]],
    ) -> Result<(), BatchStemRenderWorkerError> {
        if channels_buf.len() != self.channels {
            return Err(BatchStemRenderWorkerError::PlanarChannelCountMismatch {
                expected: self.channels,
                actual: channels_buf.len(),
            });
        }
        let frames = if let Some(first) = channels_buf.first() {
            first.len()
        } else {
            return Ok(());
        };
        for ch_slice in channels_buf.iter() {
            if ch_slice.len() != frames {
                return Err(BatchStemRenderWorkerError::PlanarLengthMismatch {
                    expected: frames,
                    actual: ch_slice.len(),
                });
            }
        }
        let mut frame = [0.0_f32; MAX_CHANNELS];
        for i in 0..frames {
            for ch in 0..self.channels {
                frame[ch] = channels_buf[ch][i];
            }
            self.process_frame_internal(&mut frame[..self.channels]);
            for ch in 0..self.channels {
                channels_buf[ch][i] = frame[ch];
            }
        }
        Ok(())
    }

    #[inline]
    fn process_frame_internal(&mut self, frame: &mut [f32]) {
        let fade_gain = compute_fade_gain(
            self.frame_index,
            self.total_frames,
            self.config.fade_in_samples,
            self.config.fade_out_samples,
            self.config.fade_curve,
        );
        let static_gain = self.gain_plan.applied_gain_linear * fade_gain;

        let mut linked_true_peak = 0.0_f32;
        for ch in 0..self.channels {
            let clean = sanitize_sample(frame[ch]);
            if clean.was_sanitized {
                self.stats.sanitized_samples = self.stats.sanitized_samples.saturating_add(1);
            }
            let raw_abs = clean.value.abs();
            if raw_abs > self.stats.input_peak_linear {
                self.stats.input_peak_linear = raw_abs;
            }
            let gained = sanitize_sample_value(clean.value * static_gain);
            frame[ch] = gained;

            let est_tp = self.history[ch].push_and_estimate_peak(gained);
            if est_tp > linked_true_peak {
                linked_true_peak = est_tp;
            }
        }

        if linked_true_peak > self.stats.input_true_peak_linear {
            self.stats.input_true_peak_linear = linked_true_peak;
        }

        let target_gain = if linked_true_peak > self.ceiling_linear && linked_true_peak > 0.0 {
            (self.ceiling_linear / linked_true_peak).clamp(0.0, 1.0)
        } else {
            1.0
        };

        let coeff = if target_gain < self.envelope_gain {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next_env = target_gain + coeff * (self.envelope_gain - target_gain);
        self.envelope_gain = sanitize_sample_value(next_env.clamp(0.0, 1.0));

        if self.envelope_gain > target_gain {
            self.envelope_gain = target_gain;
        }

        if self.envelope_gain < 0.999_999 {
            self.stats.limited_frames = self.stats.limited_frames.saturating_add(1);
            if self.envelope_gain < self.stats.min_gain_applied {
                self.stats.min_gain_applied = self.envelope_gain;
                let gr_db = (-linear_to_db(self.envelope_gain)).max(0.0);
                if gr_db > self.stats.peak_gain_reduction_db {
                    self.stats.peak_gain_reduction_db = gr_db;
                }
            }
        }

        for sample in frame.iter_mut() {
            let scaled = sanitize_sample_value(*sample * self.envelope_gain);
            let clamped = scaled.clamp(-self.ceiling_linear, self.ceiling_linear);
            let out = sanitize_sample_value(clamped);
            *sample = out;
            let out_abs = out.abs();
            if out_abs > self.stats.output_peak_linear {
                self.stats.output_peak_linear = out_abs;
            }
        }

        self.frame_index = self.frame_index.saturating_add(1);
        self.stats.frames_processed = self.stats.frames_processed.saturating_add(1);
    }
}

#[inline]
fn time_ms_to_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let time_s = time_ms.max(0.001) * 0.001;
    let sr = sample_rate_hz.max(MIN_SAMPLE_RATE_HZ);
    let coeff = (-1.0_f32 / (time_s * sr)).exp();
    if coeff.is_finite() {
        coeff.clamp(0.0, 0.999_999)
    } else {
        0.0
    }
}

#[derive(Debug, Clone)]
pub struct BatchStemRenderWorker {
    schema_version: u32,
    queue_name: String,
    config: BatchRenderWorkerConfig,
    slots: [Option<WorkerStemTask>; MAX_BATCH_STEM_SLOTS],
}

impl BatchStemRenderWorker {
    pub fn new(
        queue_name: impl Into<String>,
        config: BatchRenderWorkerConfig,
    ) -> Result<Self, BatchStemRenderWorkerError> {
        let trimmed = queue_name.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(BatchStemRenderWorkerError::EmptyField {
                field: "队列名称"
            });
        }
        config.validate()?;
        Ok(Self {
            schema_version: BATCH_STEM_WORKER_SCHEMA_VERSION,
            queue_name: trimmed,
            config,
            slots: core::array::from_fn(|_| None),
        })
    }

    pub fn schema_version(&self) -> u32 {
        self.schema_version
    }

    pub fn queue_name(&self) -> &str {
        &self.queue_name
    }

    pub fn config(&self) -> BatchRenderWorkerConfig {
        self.config
    }

    pub const fn slot_capacity(&self) -> usize {
        MAX_BATCH_STEM_SLOTS
    }

    pub fn task_count(&self) -> usize {
        self.slots.iter().filter(|slot| slot.is_some()).count()
    }

    pub fn free_slot_count(&self) -> usize {
        MAX_BATCH_STEM_SLOTS.saturating_sub(self.task_count())
    }

    pub fn get_task(&self, task_id: u64) -> Option<&WorkerStemTask> {
        self.slots
            .iter()
            .filter_map(Option::as_ref)
            .find(|task| task.spec.id == task_id)
    }

    pub fn get_slot(
        &self,
        slot_index: usize,
    ) -> Result<Option<&WorkerStemTask>, BatchStemRenderWorkerError> {
        let slot =
            self.slots
                .get(slot_index)
                .ok_or(BatchStemRenderWorkerError::SlotIndexOutOfBounds {
                    slot_index,
                    capacity: MAX_BATCH_STEM_SLOTS,
                })?;
        Ok(slot.as_ref())
    }

    pub fn enqueue(
        &mut self,
        spec: StemRenderJobSpec,
    ) -> Result<usize, BatchStemRenderWorkerError> {
        let free_index = self.slots.iter().position(Option::is_none).ok_or(
            BatchStemRenderWorkerError::QueueFull {
                capacity: MAX_BATCH_STEM_SLOTS,
            },
        )?;
        self.enqueue_at(free_index, spec)?;
        Ok(free_index)
    }

    pub fn enqueue_at(
        &mut self,
        slot_index: usize,
        spec: StemRenderJobSpec,
    ) -> Result<(), BatchStemRenderWorkerError> {
        if slot_index >= MAX_BATCH_STEM_SLOTS {
            return Err(BatchStemRenderWorkerError::SlotIndexOutOfBounds {
                slot_index,
                capacity: MAX_BATCH_STEM_SLOTS,
            });
        }
        if let Some(existing) = self.slots[slot_index].as_ref() {
            return Err(BatchStemRenderWorkerError::SlotAlreadyOccupied {
                slot_index,
                existing_task_id: existing.spec.id,
            });
        }
        spec.validate()?;
        if self.get_task(spec.id).is_some() {
            return Err(BatchStemRenderWorkerError::DuplicateTaskId { task_id: spec.id });
        }
        let normalized = spec.normalized();
        self.slots[slot_index] = Some(WorkerStemTask {
            slot_index,
            spec: normalized,
            status: StemTaskStatus::Pending,
            progress_bps: 0,
            attempts: 0,
            last_error: None,
            rendered_bytes: 0,
            completed_digest: None,
            measured_lufs: None,
            applied_gain_db: None,
            normalize_stats: None,
        });
        Ok(())
    }

    pub fn remove_task(
        &mut self,
        task_id: u64,
    ) -> Result<WorkerStemTask, BatchStemRenderWorkerError> {
        let slot_index = self.find_slot_index(task_id)?;
        if let Some(task) = self.slots[slot_index].as_ref()
            && task.status == StemTaskStatus::Running
        {
            return Err(BatchStemRenderWorkerError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: "已移除",
            });
        }
        if let Some(dependent_id) = self
            .slots
            .iter()
            .filter_map(Option::as_ref)
            .find(|task| task.spec.dependencies.contains(&task_id))
            .map(|task| task.spec.id)
        {
            return Err(BatchStemRenderWorkerError::TaskHasDependents {
                task_id,
                dependent_id,
            });
        }
        self.slots[slot_index]
            .take()
            .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id })
    }

    pub fn validate_dependencies(&self) -> Result<Vec<u64>, BatchStemRenderWorkerError> {
        let mut by_id: BTreeMap<u64, &WorkerStemTask> = BTreeMap::new();
        for (slot_index, slot) in self.slots.iter().enumerate() {
            if let Some(task) = slot.as_ref() {
                if task.slot_index != slot_index {
                    return Err(BatchStemRenderWorkerError::SlotIndexMismatch {
                        slot_index,
                        task_id: task.spec.id,
                        recorded_slot: task.slot_index,
                    });
                }
                task.spec.validate()?;
                if by_id.insert(task.spec.id, task).is_some() {
                    return Err(BatchStemRenderWorkerError::DuplicateTaskId {
                        task_id: task.spec.id,
                    });
                }
            }
        }

        let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
        let mut dependents: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (&task_id, task) in &by_id {
            indegree.entry(task_id).or_insert(0);
            for &dep_id in &task.spec.dependencies {
                if !by_id.contains_key(&dep_id) {
                    return Err(BatchStemRenderWorkerError::MissingDependency {
                        task_id,
                        dependency_id: dep_id,
                    });
                }
                *indegree.entry(task_id).or_insert(0) += 1;
                dependents.entry(dep_id).or_default().push(task_id);
            }
        }

        let mut ready: BTreeSet<(u8, usize, u64)> = BTreeSet::new();
        for (&task_id, &deg) in &indegree {
            if deg == 0
                && let Some(task) = by_id.get(&task_id)
            {
                ready.insert((task.spec.priority.rank(), task.slot_index, task_id));
            }
        }

        let mut order: Vec<u64> = Vec::with_capacity(by_id.len());
        while let Some((_, _, current_id)) = ready.pop_first() {
            order.push(current_id);
            if let Some(next_ids) = dependents.get(&current_id) {
                for &next_id in next_ids {
                    if let Some(deg) = indegree.get_mut(&next_id) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0
                            && let Some(next_task) = by_id.get(&next_id)
                        {
                            ready.insert((
                                next_task.spec.priority.rank(),
                                next_task.slot_index,
                                next_id,
                            ));
                        }
                    }
                }
            }
        }

        if order.len() != by_id.len() {
            let mut cycle_task_ids: Vec<u64> = indegree
                .into_iter()
                .filter_map(|(task_id, deg)| if deg > 0 { Some(task_id) } else { None })
                .collect();
            cycle_task_ids.sort_unstable();
            return Err(BatchStemRenderWorkerError::CyclicDependency { cycle_task_ids });
        }

        Ok(order)
    }

    pub fn execution_order(&self) -> Result<Vec<u64>, BatchStemRenderWorkerError> {
        self.validate_dependencies()
    }

    pub fn validate_integrity(&self) -> Result<(), BatchStemRenderWorkerError> {
        if self.queue_name.trim().is_empty() {
            return Err(BatchStemRenderWorkerError::EmptyField {
                field: "队列名称"
            });
        }
        self.config.validate()?;
        for (slot_index, slot) in self.slots.iter().enumerate() {
            if let Some(task) = slot.as_ref() {
                if task.slot_index != slot_index {
                    return Err(BatchStemRenderWorkerError::SlotIndexMismatch {
                        slot_index,
                        task_id: task.spec.id,
                        recorded_slot: task.slot_index,
                    });
                }
                task.spec.validate()?;
                if task.progress_bps > MAX_PROGRESS_BPS {
                    return Err(BatchStemRenderWorkerError::InvalidProgressBps {
                        task_id: task.spec.id,
                        progress_bps: task.progress_bps,
                        max_bps: MAX_PROGRESS_BPS,
                    });
                }
                if task.attempts > task.spec.max_attempts {
                    return Err(BatchStemRenderWorkerError::AttemptCountOutOfRange {
                        task_id: task.spec.id,
                        attempts: task.attempts,
                        max_attempts: task.spec.max_attempts,
                    });
                }
                if task.status == StemTaskStatus::Completed && task.progress_bps != MAX_PROGRESS_BPS
                {
                    return Err(BatchStemRenderWorkerError::InconsistentTaskState {
                        task_id: task.spec.id,
                        status: task.status.label_zh(),
                        progress_bps: task.progress_bps,
                    });
                }
                if task.status == StemTaskStatus::Pending && task.progress_bps != 0 {
                    return Err(BatchStemRenderWorkerError::InconsistentTaskState {
                        task_id: task.spec.id,
                        status: task.status.label_zh(),
                        progress_bps: task.progress_bps,
                    });
                }
            }
        }
        let _ = self.validate_dependencies()?;
        Ok(())
    }

    pub fn cancel_task(&mut self, task_id: u64) -> Result<(), BatchStemRenderWorkerError> {
        let slot_index = self.find_slot_index(task_id)?;
        let task = self.slots[slot_index]
            .as_mut()
            .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id })?;
        if !task.status.is_active() {
            return Err(BatchStemRenderWorkerError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: StemTaskStatus::Cancelled.label_zh(),
            });
        }
        rollback_task_to_cancelled(task, "任务已由用户或调度器取消".to_string());
        Ok(())
    }

    pub fn cancel_task_cascade(
        &mut self,
        task_id: u64,
    ) -> Result<Vec<u64>, BatchStemRenderWorkerError> {
        let _ = self.find_slot_index(task_id)?;
        self.cancel_dependents_internal(task_id, true, "前置任务已取消，级联取消")
    }

    pub fn cancel_all_active(&mut self) -> Vec<u64> {
        let mut cancelled_ids = Vec::new();
        for task in self.slots.iter_mut().filter_map(Option::as_mut) {
            if task.status.is_active() {
                rollback_task_to_cancelled(task, "批量渲染队列执行全局取消".to_string());
                cancelled_ids.push(task.spec.id);
            }
        }
        cancelled_ids.sort_unstable();
        cancelled_ids
    }

    pub fn retry_task(&mut self, task_id: u64) -> Result<(), BatchStemRenderWorkerError> {
        let slot_index = self.find_slot_index(task_id)?;
        let task = self.slots[slot_index]
            .as_mut()
            .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id })?;
        if task.status != StemTaskStatus::Failed {
            return Err(BatchStemRenderWorkerError::InvalidStateTransition {
                task_id,
                from: task.status.label_zh(),
                to: StemTaskStatus::Pending.label_zh(),
            });
        }
        if task.attempts >= task.spec.max_attempts {
            return Err(BatchStemRenderWorkerError::RetryBudgetExhausted {
                task_id,
                attempts: task.attempts,
                max_attempts: task.spec.max_attempts,
            });
        }
        reset_task_for_retry(task);
        Ok(())
    }

    pub fn retry_all_failed(&mut self) -> (Vec<u64>, Vec<u64>) {
        let mut retried = Vec::new();
        let mut exhausted = Vec::new();
        for task in self.slots.iter_mut().filter_map(Option::as_mut) {
            if task.status == StemTaskStatus::Failed {
                if task.attempts < task.spec.max_attempts {
                    reset_task_for_retry(task);
                    retried.push(task.spec.id);
                } else {
                    exhausted.push(task.spec.id);
                }
            }
        }
        retried.sort_unstable();
        exhausted.sort_unstable();
        (retried, exhausted)
    }

    pub fn progress_summary(&self) -> BatchQueueProgressSummary {
        let mut total_tasks: usize = 0;
        let mut pending_count: usize = 0;
        let mut running_count: usize = 0;
        let mut completed_count: usize = 0;
        let mut failed_count: usize = 0;
        let mut cancelled_count: usize = 0;
        let mut sum_progress_bps: u128 = 0;
        let mut total_duration_frames: u64 = 0;
        let mut completed_duration_frames: u64 = 0;
        let mut weighted_numerator: u128 = 0;
        let mut total_rendered_bytes: u64 = 0;

        for task in self.slots.iter().filter_map(Option::as_ref) {
            total_tasks = total_tasks.saturating_add(1);
            total_duration_frames = total_duration_frames.saturating_add(task.spec.duration_frames);
            total_rendered_bytes = total_rendered_bytes.saturating_add(task.rendered_bytes);
            let effective_bps = match task.status {
                StemTaskStatus::Completed => {
                    completed_count = completed_count.saturating_add(1);
                    completed_duration_frames =
                        completed_duration_frames.saturating_add(task.spec.duration_frames);
                    MAX_PROGRESS_BPS
                }
                StemTaskStatus::Running => {
                    running_count = running_count.saturating_add(1);
                    task.progress_bps.min(MAX_PROGRESS_BPS)
                }
                StemTaskStatus::Pending => {
                    pending_count = pending_count.saturating_add(1);
                    0
                }
                StemTaskStatus::Failed => {
                    failed_count = failed_count.saturating_add(1);
                    0
                }
                StemTaskStatus::Cancelled => {
                    cancelled_count = cancelled_count.saturating_add(1);
                    0
                }
            };
            sum_progress_bps = sum_progress_bps.saturating_add(u128::from(effective_bps));
            weighted_numerator = weighted_numerator.saturating_add(
                u128::from(task.spec.duration_frames).saturating_mul(u128::from(effective_bps)),
            );
        }

        let overall_progress_bps = if total_tasks == 0 {
            0
        } else {
            let avg = sum_progress_bps / (total_tasks as u128);
            u32::try_from(avg.min(u128::from(MAX_PROGRESS_BPS)))
                .ok()
                .map_or(MAX_PROGRESS_BPS, |v| v)
        };
        let weighted_progress_bps = if total_duration_frames == 0 {
            overall_progress_bps
        } else {
            let weighted = weighted_numerator / u128::from(total_duration_frames);
            u32::try_from(weighted.min(u128::from(MAX_PROGRESS_BPS)))
                .ok()
                .map_or(MAX_PROGRESS_BPS, |v| v)
        };
        let is_finished = total_tasks > 0 && pending_count == 0 && running_count == 0;
        let has_failures = failed_count > 0;

        BatchQueueProgressSummary {
            total_tasks,
            pending_count,
            running_count,
            completed_count,
            failed_count,
            cancelled_count,
            active_slots: total_tasks,
            free_slots: MAX_BATCH_STEM_SLOTS.saturating_sub(total_tasks),
            overall_progress_bps,
            overall_progress_ratio: f64::from(overall_progress_bps) / f64::from(MAX_PROGRESS_BPS),
            total_duration_frames,
            completed_duration_frames,
            weighted_progress_bps,
            total_rendered_bytes,
            is_finished,
            has_failures,
        }
    }

    pub fn queue_status(&self) -> BatchQueueStatus {
        let summary = self.progress_summary();
        if summary.total_tasks == 0 {
            return BatchQueueStatus::Empty;
        }
        if summary.running_count > 0 {
            return BatchQueueStatus::Running;
        }
        if summary.pending_count > 0 {
            return if summary.completed_count > 0
                || summary.failed_count > 0
                || summary.cancelled_count > 0
            {
                BatchQueueStatus::Running
            } else {
                BatchQueueStatus::Idle
            };
        }
        if summary.completed_count == summary.total_tasks {
            return BatchQueueStatus::Completed;
        }
        if summary.cancelled_count == summary.total_tasks {
            return BatchQueueStatus::Cancelled;
        }
        BatchQueueStatus::CompletedWithErrors
    }

    pub fn compute_fnv1a64(&self) -> Result<u64, BatchStemRenderWorkerError> {
        let order = self.validate_dependencies()?;
        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_update_bytes(&mut hash, BATCH_STEM_RENDER_WORKER_KEY.as_bytes());
        fnv1a_update_u32(&mut hash, self.schema_version);
        fnv1a_update_str(&mut hash, &self.queue_name);
        fnv1a_update_u64(&mut hash, order.len() as u64);
        for task_id in order {
            let task = self
                .get_task(task_id)
                .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id })?;
            fnv1a_update_u64(&mut hash, task.slot_index as u64);
            fnv1a_update_u64(&mut hash, task.spec.id);
            fnv1a_update_str(&mut hash, &task.spec.stem_name);
            fnv1a_update_str(&mut hash, &task.spec.output_path);
            fnv1a_update_bytes(&mut hash, &[task.spec.format.code()]);
            fnv1a_update_u32(&mut hash, task.spec.sample_rate_hz);
            fnv1a_update_u64(&mut hash, task.spec.channels as u64);
            fnv1a_update_u64(&mut hash, task.spec.duration_frames);
            fnv1a_update_bytes(&mut hash, &[task.spec.priority.rank()]);
            fnv1a_update_bytes(&mut hash, &[task.spec.max_attempts]);
            fnv1a_update_u64(&mut hash, task.spec.dependencies.len() as u64);
            for &dep_id in &task.spec.dependencies {
                fnv1a_update_u64(&mut hash, dep_id);
            }
            fnv1a_update_bytes(&mut hash, &[task.status.code()]);
            fnv1a_update_u32(&mut hash, task.progress_bps);
            fnv1a_update_bytes(&mut hash, &[task.attempts]);
            fnv1a_update_u64(&mut hash, task.rendered_bytes);
            match task.completed_digest.as_deref() {
                Some(digest) => {
                    fnv1a_update_bytes(&mut hash, &[1]);
                    fnv1a_update_str(&mut hash, digest);
                }
                None => fnv1a_update_bytes(&mut hash, &[0]),
            }
            match task.last_error.as_deref() {
                Some(msg) => {
                    fnv1a_update_bytes(&mut hash, &[1]);
                    fnv1a_update_str(&mut hash, msg);
                }
                None => fnv1a_update_bytes(&mut hash, &[0]),
            }
        }
        Ok(hash)
    }

    pub fn build_summary(&self) -> Result<BatchRenderSummary, BatchStemRenderWorkerError> {
        let execution_order = self.validate_dependencies()?;
        let fnv1a64 = self.compute_fnv1a64()?;
        let mut task_reports = Vec::with_capacity(execution_order.len());
        for &task_id in &execution_order {
            let task = self
                .get_task(task_id)
                .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id })?;
            task_reports.push(StemTaskRenderReport {
                task_id: task.spec.id,
                slot_index: task.slot_index,
                stem_name: task.spec.stem_name.clone(),
                status: task.status,
                progress_bps: task.progress_bps,
                attempts: task.attempts,
                max_attempts: task.spec.max_attempts,
                rendered_bytes: task.rendered_bytes,
                measured_lufs: task.measured_lufs,
                applied_gain_db: task.applied_gain_db,
                normalize_stats: task.normalize_stats,
                completed_digest: task.completed_digest.clone(),
                last_error: task.last_error.clone(),
            });
        }
        Ok(BatchRenderSummary {
            schema_version: self.schema_version,
            queue_name: self.queue_name.clone(),
            queue_status: self.queue_status(),
            progress: self.progress_summary(),
            execution_order,
            task_reports,
            fnv1a64,
            checksum_hex: format!("{fnv1a64:016x}"),
        })
    }

    pub fn run_all<S, F>(
        &mut self,
        source: &mut S,
        cancel_token: &CancelToken,
        on_progress: &mut F,
    ) -> Result<BatchRenderSummary, BatchStemRenderWorkerError>
    where
        S: StemRenderSource,
        F: FnMut(BatchRenderProgressEvent),
    {
        self.run_internal(source, cancel_token, on_progress, None)
    }

    pub fn run_all_collect_audio<S>(
        &mut self,
        source: &mut S,
        cancel_token: &CancelToken,
    ) -> Result<(BatchRenderSummary, BTreeMap<u64, Vec<f32>>), BatchStemRenderWorkerError>
    where
        S: StemRenderSource,
    {
        let mut collected = BTreeMap::new();
        let mut noop = |_ev: BatchRenderProgressEvent| {};
        let summary = self.run_internal(source, cancel_token, &mut noop, Some(&mut collected))?;
        Ok((summary, collected))
    }

    fn run_internal<S, F>(
        &mut self,
        source: &mut S,
        cancel_token: &CancelToken,
        on_progress: &mut F,
        mut audio_sink: Option<&mut BTreeMap<u64, Vec<f32>>>,
    ) -> Result<BatchRenderSummary, BatchStemRenderWorkerError>
    where
        S: StemRenderSource,
        F: FnMut(BatchRenderProgressEvent),
    {
        self.validate_integrity()?;
        let order = self.validate_dependencies()?;
        let mut block_buf: Vec<f32> = Vec::new();

        for task_id in order {
            if cancel_token.is_global_cancelled() {
                let _ = self.cancel_all_active();
                break;
            }

            let slot_index = self.find_slot_index(task_id)?;
            let (status, spec) = match self.slots[slot_index].as_ref() {
                Some(task) => (task.status, task.spec.clone()),
                None => continue,
            };

            if status != StemTaskStatus::Pending {
                continue;
            }

            match cancel_token.reason_for_task(task_id) {
                CancelReason::Global => {
                    let _ = self.cancel_all_active();
                    break;
                }
                CancelReason::Cascade => {
                    let _ =
                        self.cancel_dependents_internal(task_id, true, "取消令牌触发级联取消")?;
                    continue;
                }
                CancelReason::Task => {
                    if let Some(task) = self.slots[slot_index].as_mut() {
                        rollback_task_to_cancelled(task, "取消令牌取消当前任务".to_string());
                    }
                    let _ = self.cancel_dependents_internal(
                        task_id,
                        false,
                        "前置任务已取消，级联取消",
                    )?;
                    continue;
                }
                CancelReason::None => {}
            }

            if let Some(unmet_reason) = self.check_dependency_blocker(&spec.dependencies) {
                if let Some(task) = self.slots[slot_index].as_mut() {
                    rollback_task_to_cancelled(task, unmet_reason.to_string());
                }
                let _ =
                    self.cancel_dependents_internal(task_id, false, "前置任务未完成，级联取消")?;
                continue;
            }

            let required_samples = self.config.block_frames.saturating_mul(spec.channels);
            if block_buf.len() < required_samples {
                block_buf.resize(required_samples, 0.0);
            }

            let mut stop_batch = false;
            loop {
                let attempt = {
                    let task = self.slots[slot_index]
                        .as_mut()
                        .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id })?;
                    if task.attempts >= task.spec.max_attempts {
                        break;
                    }
                    task.status = StemTaskStatus::Running;
                    task.attempts = task.attempts.saturating_add(1);
                    task.progress_bps = 0;
                    task.last_error = None;
                    task.rendered_bytes = 0;
                    task.completed_digest = None;
                    task.measured_lufs = None;
                    task.applied_gain_db = None;
                    task.normalize_stats = None;
                    task.attempts
                };

                let mut task_audio = if audio_sink.is_some() {
                    let total_samples =
                        (spec.duration_frames as usize).saturating_mul(spec.channels);
                    Vec::with_capacity(total_samples)
                } else {
                    Vec::new()
                };

                let attempt_result = self.execute_single_attempt(
                    slot_index,
                    &spec,
                    attempt,
                    source,
                    cancel_token,
                    &mut block_buf,
                    on_progress,
                    if audio_sink.is_some() {
                        Some(&mut task_audio)
                    } else {
                        None
                    },
                );

                match attempt_result {
                    Ok(outcome) => {
                        if let Some(task) = self.slots[slot_index].as_mut() {
                            task.status = StemTaskStatus::Completed;
                            task.progress_bps = MAX_PROGRESS_BPS;
                            task.rendered_bytes = outcome.rendered_bytes;
                            task.last_error = None;
                            task.completed_digest = Some(format!("{:016x}", outcome.fnv1a64));
                            task.measured_lufs = Some(outcome.measured_lufs);
                            task.applied_gain_db = Some(outcome.applied_gain_db);
                            task.normalize_stats = Some(outcome.normalize_stats);
                        }
                        if let Some(sink) = audio_sink.as_deref_mut() {
                            sink.insert(task_id, task_audio);
                        }
                        let progress = self.progress_summary();
                        on_progress(BatchRenderProgressEvent {
                            task_id,
                            attempt,
                            task_progress_bps: MAX_PROGRESS_BPS,
                            overall_progress_bps: progress.overall_progress_bps,
                            weighted_progress_bps: progress.weighted_progress_bps,
                            rendered_frames: spec.duration_frames,
                            total_frames: spec.duration_frames,
                            rendered_bytes: outcome.rendered_bytes,
                        });
                        break;
                    }
                    Err(BatchStemRenderWorkerError::RenderCancelled { reason, .. }) => {
                        if let Some(task) = self.slots[slot_index].as_mut() {
                            rollback_task_to_cancelled(task, reason.to_string());
                        }
                        if cancel_token.is_global_cancelled() {
                            let _ = self.cancel_all_active();
                            stop_batch = true;
                        } else {
                            let _ = self.cancel_dependents_internal(
                                task_id,
                                false,
                                "前置任务已取消，级联取消",
                            )?;
                        }
                        break;
                    }
                    Err(err) => {
                        let err_text = err.to_string();
                        let can_retry = match self.slots[slot_index].as_ref() {
                            Some(task) => task.attempts < task.spec.max_attempts,
                            None => false,
                        };
                        if let Some(task) = self.slots[slot_index].as_mut() {
                            rollback_task_to_failed(task, err_text);
                            if can_retry {
                                reset_task_for_retry(task);
                            }
                        }
                        if !can_retry {
                            if self.config.cascade_cancel_on_failure {
                                let _ = self.cancel_dependents_internal(
                                    task_id,
                                    false,
                                    "前置任务渲染失败，级联取消",
                                )?;
                            }
                            if self.config.fail_fast {
                                let _ = self.cancel_all_active();
                                stop_batch = true;
                            }
                            break;
                        }
                    }
                }
            }

            if stop_batch {
                break;
            }
        }

        self.validate_integrity()?;
        self.build_summary()
    }

    #[allow(clippy::too_many_arguments)]
    fn execute_single_attempt<S, F>(
        &mut self,
        slot_index: usize,
        spec: &StemRenderJobSpec,
        attempt: u8,
        source: &mut S,
        cancel_token: &CancelToken,
        block_buf: &mut [f32],
        on_progress: &mut F,
        mut task_audio: Option<&mut Vec<f32>>,
    ) -> Result<AttemptOutcome, BatchStemRenderWorkerError>
    where
        S: StemRenderSource,
        F: FnMut(BatchRenderProgressEvent),
    {
        let channels = spec.channels;
        let total_frames = spec.duration_frames;
        let block_frames = self.config.block_frames;
        let bytes_per_frame = spec
            .format
            .bytes_per_sample()
            .saturating_mul(channels as u64);

        let mut meter = OfflineLufsMeter::new(spec.sample_rate_hz as f32, channels)?;
        let mut start_frame: u64 = 0;

        while start_frame < total_frames {
            check_cancel(cancel_token, spec.id)?;
            let remaining = total_frames.saturating_sub(start_frame);
            let frames_this_block = remaining.min(block_frames as u64) as usize;
            let sample_count = frames_this_block.saturating_mul(channels);
            let slice = &mut block_buf[..sample_count];
            slice.fill(0.0);

            source
                .render_block(spec, start_frame, frames_this_block, attempt, slice)
                .map_err(|detail| BatchStemRenderWorkerError::RenderSourceFailed {
                    task_id: spec.id,
                    attempt,
                    detail,
                })?;

            meter.push_interleaved(slice)?;
            start_frame = start_frame.saturating_add(frames_this_block as u64);

            let half_bps = compute_progress_bps(start_frame, total_frames) / 2;
            self.update_running_progress(
                slot_index,
                half_bps,
                0,
                attempt,
                start_frame,
                total_frames,
                on_progress,
            );
        }

        let measured_lufs = meter.measured_lufs();
        let mut processor = OfflineNormalizeProcessor::new(
            channels,
            spec.normalize_config,
            measured_lufs,
            total_frames,
        )?;

        let mut hash = FNV1A_OFFSET_BASIS;
        fnv1a_update_u64(&mut hash, spec.id);
        fnv1a_update_u32(&mut hash, spec.sample_rate_hz);
        fnv1a_update_u64(&mut hash, channels as u64);
        fnv1a_update_u64(&mut hash, total_frames);

        start_frame = 0;
        let mut rendered_bytes: u64 = 0;

        while start_frame < total_frames {
            check_cancel(cancel_token, spec.id)?;
            let remaining = total_frames.saturating_sub(start_frame);
            let frames_this_block = remaining.min(block_frames as u64) as usize;
            let sample_count = frames_this_block.saturating_mul(channels);
            let slice = &mut block_buf[..sample_count];
            slice.fill(0.0);

            source
                .render_block(spec, start_frame, frames_this_block, attempt, slice)
                .map_err(|detail| BatchStemRenderWorkerError::RenderSourceFailed {
                    task_id: spec.id,
                    attempt,
                    detail,
                })?;

            processor.process_interleaved(slice)?;

            for &sample in slice.iter() {
                fnv1a_update_bytes(&mut hash, &sample.to_le_bytes());
            }

            if let Some(out) = task_audio.as_deref_mut() {
                out.extend_from_slice(slice);
            }

            start_frame = start_frame.saturating_add(frames_this_block as u64);
            rendered_bytes = rendered_bytes
                .saturating_add((frames_this_block as u64).saturating_mul(bytes_per_frame));

            let half_bps = compute_progress_bps(start_frame, total_frames) / 2;
            let task_bps = (MAX_PROGRESS_BPS / 2)
                .saturating_add(half_bps)
                .min(MAX_PROGRESS_BPS);
            self.update_running_progress(
                slot_index,
                task_bps,
                rendered_bytes,
                attempt,
                start_frame,
                total_frames,
                on_progress,
            );
        }

        let gain_plan = processor.gain_plan();
        Ok(AttemptOutcome {
            rendered_bytes,
            measured_lufs,
            applied_gain_db: gain_plan.applied_gain_db,
            normalize_stats: processor.stats(),
            fnv1a64: hash,
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn update_running_progress<F>(
        &mut self,
        slot_index: usize,
        task_bps: u32,
        rendered_bytes: u64,
        attempt: u8,
        rendered_frames: u64,
        total_frames: u64,
        on_progress: &mut F,
    ) where
        F: FnMut(BatchRenderProgressEvent),
    {
        let mut task_id = 0;
        if let Some(task) = self.slots[slot_index].as_mut() {
            task.progress_bps = task_bps.min(MAX_PROGRESS_BPS);
            task.rendered_bytes = rendered_bytes;
            task_id = task.spec.id;
        }
        let summary = self.progress_summary();
        on_progress(BatchRenderProgressEvent {
            task_id,
            attempt,
            task_progress_bps: task_bps.min(MAX_PROGRESS_BPS),
            overall_progress_bps: summary.overall_progress_bps,
            weighted_progress_bps: summary.weighted_progress_bps,
            rendered_frames,
            total_frames,
            rendered_bytes,
        });
    }

    fn check_dependency_blocker(&self, dependencies: &[u64]) -> Option<&'static str> {
        for &dep_id in dependencies {
            match self.get_task(dep_id).map(|task| task.status) {
                Some(StemTaskStatus::Completed) => {}
                Some(StemTaskStatus::Failed) => return Some("前置任务渲染失败，级联取消"),
                Some(StemTaskStatus::Cancelled) => return Some("前置任务已取消，级联取消"),
                Some(_) | None => return Some("前置任务未完成，级联取消"),
            }
        }
        None
    }

    fn cancel_dependents_internal(
        &mut self,
        root_id: u64,
        include_root: bool,
        cascade_reason: &str,
    ) -> Result<Vec<u64>, BatchStemRenderWorkerError> {
        let mut dependents: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for task in self.slots.iter().filter_map(Option::as_ref) {
            for &dep_id in &task.spec.dependencies {
                dependents.entry(dep_id).or_default().push(task.spec.id);
            }
        }
        for list in dependents.values_mut() {
            list.sort_unstable();
        }

        let mut visited: BTreeSet<u64> = BTreeSet::new();
        let mut queue: VecDeque<u64> = VecDeque::new();
        queue.push_back(root_id);
        let mut cancelled_ids: Vec<u64> = Vec::new();

        while let Some(current_id) = queue.pop_front() {
            if !visited.insert(current_id) {
                continue;
            }
            if (include_root || current_id != root_id)
                && let Ok(slot_index) = self.find_slot_index(current_id)
                && let Some(task) = self.slots[slot_index].as_mut()
                && task.status.is_active()
            {
                let msg = if current_id == root_id {
                    "任务已由用户或调度器取消".to_string()
                } else {
                    cascade_reason.to_string()
                };
                rollback_task_to_cancelled(task, msg);
                cancelled_ids.push(current_id);
            }
            if let Some(next_ids) = dependents.get(&current_id) {
                for &next_id in next_ids {
                    queue.push_back(next_id);
                }
            }
        }

        Ok(cancelled_ids)
    }

    fn find_slot_index(&self, task_id: u64) -> Result<usize, BatchStemRenderWorkerError> {
        self.slots
            .iter()
            .position(|slot| slot.as_ref().is_some_and(|task| task.spec.id == task_id))
            .ok_or(BatchStemRenderWorkerError::TaskNotFound { task_id })
    }
}

struct AttemptOutcome {
    rendered_bytes: u64,
    measured_lufs: f32,
    applied_gain_db: f32,
    normalize_stats: OfflineNormalizeStats,
    fnv1a64: u64,
}

fn check_cancel(
    cancel_token: &CancelToken,
    task_id: u64,
) -> Result<(), BatchStemRenderWorkerError> {
    match cancel_token.reason_for_task(task_id) {
        CancelReason::None => Ok(()),
        CancelReason::Global => Err(BatchStemRenderWorkerError::RenderCancelled {
            task_id,
            reason: "收到全局取消请求",
        }),
        CancelReason::Task => Err(BatchStemRenderWorkerError::RenderCancelled {
            task_id,
            reason: "收到单轨取消请求",
        }),
        CancelReason::Cascade => Err(BatchStemRenderWorkerError::RenderCancelled {
            task_id,
            reason: "收到级联取消请求",
        }),
    }
}

fn rollback_task_to_cancelled(task: &mut WorkerStemTask, reason: String) {
    task.status = StemTaskStatus::Cancelled;
    task.progress_bps = 0;
    task.rendered_bytes = 0;
    task.completed_digest = None;
    task.measured_lufs = None;
    task.applied_gain_db = None;
    task.normalize_stats = None;
    task.last_error = Some(reason);
}

fn rollback_task_to_failed(task: &mut WorkerStemTask, reason: String) {
    task.status = StemTaskStatus::Failed;
    task.progress_bps = 0;
    task.rendered_bytes = 0;
    task.completed_digest = None;
    task.measured_lufs = None;
    task.applied_gain_db = None;
    task.normalize_stats = None;
    task.last_error = Some(reason);
}

fn reset_task_for_retry(task: &mut WorkerStemTask) {
    task.status = StemTaskStatus::Pending;
    task.progress_bps = 0;
    task.rendered_bytes = 0;
    task.completed_digest = None;
    task.measured_lufs = None;
    task.applied_gain_db = None;
    task.normalize_stats = None;
    task.last_error = None;
}

fn compute_progress_bps(done_frames: u64, total_frames: u64) -> u32 {
    if total_frames == 0 {
        return MAX_PROGRESS_BPS;
    }
    let ratio = (u128::from(done_frames) * u128::from(MAX_PROGRESS_BPS)) / u128::from(total_frames);
    u32::try_from(ratio.min(u128::from(MAX_PROGRESS_BPS)))
        .ok()
        .map_or(MAX_PROGRESS_BPS, |v| v)
}

fn fnv1a_update_bytes(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_update_u32(hash: &mut u64, value: u32) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_u64(hash: &mut u64, value: u64) {
    fnv1a_update_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_update_str(hash: &mut u64, value: &str) {
    fnv1a_update_u64(hash, value.len() as u64);
    fnv1a_update_bytes(hash, value.as_bytes());
}
