use core::f32::consts::FRAC_PI_2;
use core::fmt;

pub const MAX_CHANNELS: usize = 8;
pub const OVERSAMPLE_FACTOR: usize = 4;
pub const OVERSAMPLE_TAPS: usize = 12;

pub const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

pub const MIN_TARGET_LUFS: f32 = -60.0;
pub const MAX_TARGET_LUFS: f32 = 0.0;
pub const DEFAULT_TARGET_LUFS: f32 = -14.0;

pub const MIN_CEILING_DBTP: f32 = -24.0;
pub const MAX_CEILING_DBTP: f32 = 0.0;
pub const DEFAULT_CEILING_DBTP: f32 = -1.0;

pub const MIN_GAIN_BOOST_DB: f32 = 0.0;
pub const MAX_GAIN_BOOST_DB: f32 = 48.0;
pub const DEFAULT_MAX_GAIN_BOOST_DB: f32 = 18.0;

pub const MIN_GAIN_CUT_DB: f32 = 0.0;
pub const MAX_GAIN_CUT_DB: f32 = 96.0;
pub const DEFAULT_MAX_GAIN_CUT_DB: f32 = 36.0;

pub const MIN_SILENCE_GATE_LUFS: f32 = -120.0;
pub const MAX_SILENCE_GATE_LUFS: f32 = -30.0;
pub const DEFAULT_SILENCE_GATE_LUFS: f32 = -70.0;

pub const MIN_ATTACK_MS: f32 = 0.01;
pub const MAX_ATTACK_MS: f32 = 20.0;
pub const DEFAULT_ATTACK_MS: f32 = 0.5;

pub const MIN_RELEASE_MS: f32 = 1.0;
pub const MAX_RELEASE_MS: f32 = 1_000.0;
pub const DEFAULT_RELEASE_MS: f32 = 50.0;

pub const DENORMAL_FLOOR_F32: f32 = 1.0e-30;
pub const SILENCE_ENERGY_FLOOR_F64: f64 = 1.0e-12;
pub const MIN_LINEAR_DB_FLOOR: f32 = 1.0e-6;
pub const MIN_DB_FLOOR: f32 = -120.0;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfflineNormalizeError {
    InvalidChannelCount(usize),
    InvalidSampleRate(u32),
    BufferAlignmentMismatch { samples: usize, channels: usize },
    PlanarChannelCountMismatch { expected: usize, actual: usize },
    PlanarLengthMismatch { expected: usize, actual: usize },
}

impl fmt::Display for OfflineNormalizeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelCount(ch) => {
                write!(f, "声道数超出范围: {ch} (允许 1..={MAX_CHANNELS})")
            }
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率超出范围: {sr} Hz (允许 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ})"
                )
            }
            Self::BufferAlignmentMismatch { samples, channels } => {
                write!(f, "交错缓冲区长度 {samples} 无法被声道数 {channels} 整除")
            }
            Self::PlanarChannelCountMismatch { expected, actual } => {
                write!(f, "分轨缓冲声道数不匹配: 期望 {expected}, 实际 {actual}")
            }
            Self::PlanarLengthMismatch { expected, actual } => {
                write!(f, "分轨缓冲帧数不一致: 期望 {expected}, 实际 {actual}")
            }
        }
    }
}

impl core::error::Error for OfflineNormalizeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeCurve {
    Linear,
    EqualPower,
    #[default]
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfflineNormalizeConfig {
    pub sample_rate_hz: f32,
    pub target_lufs: f32,
    pub true_peak_ceiling_dbtp: f32,
    pub max_gain_boost_db: f32,
    pub max_gain_cut_db: f32,
    pub silence_gate_lufs: f32,
    pub limiter_attack_ms: f32,
    pub limiter_release_ms: f32,
    pub fade_in_samples: u64,
    pub fade_out_samples: u64,
    pub fade_curve: FadeCurve,
}

impl Default for OfflineNormalizeConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            target_lufs: DEFAULT_TARGET_LUFS,
            true_peak_ceiling_dbtp: DEFAULT_CEILING_DBTP,
            max_gain_boost_db: DEFAULT_MAX_GAIN_BOOST_DB,
            max_gain_cut_db: DEFAULT_MAX_GAIN_CUT_DB,
            silence_gate_lufs: DEFAULT_SILENCE_GATE_LUFS,
            limiter_attack_ms: DEFAULT_ATTACK_MS,
            limiter_release_ms: DEFAULT_RELEASE_MS,
            fade_in_samples: 0,
            fade_out_samples: 0,
            fade_curve: FadeCurve::SCurve,
        }
    }
}

impl OfflineNormalizeConfig {
    pub fn sanitized(self) -> Self {
        Self {
            sample_rate_hz: sanitize_clamped(
                self.sample_rate_hz,
                DEFAULT_SAMPLE_RATE_HZ,
                MIN_SAMPLE_RATE_HZ,
                MAX_SAMPLE_RATE_HZ,
            ),
            target_lufs: sanitize_clamped(
                self.target_lufs,
                DEFAULT_TARGET_LUFS,
                MIN_TARGET_LUFS,
                MAX_TARGET_LUFS,
            ),
            true_peak_ceiling_dbtp: sanitize_clamped(
                self.true_peak_ceiling_dbtp,
                DEFAULT_CEILING_DBTP,
                MIN_CEILING_DBTP,
                MAX_CEILING_DBTP,
            ),
            max_gain_boost_db: sanitize_clamped(
                self.max_gain_boost_db,
                DEFAULT_MAX_GAIN_BOOST_DB,
                MIN_GAIN_BOOST_DB,
                MAX_GAIN_BOOST_DB,
            ),
            max_gain_cut_db: sanitize_clamped(
                self.max_gain_cut_db,
                DEFAULT_MAX_GAIN_CUT_DB,
                MIN_GAIN_CUT_DB,
                MAX_GAIN_CUT_DB,
            ),
            silence_gate_lufs: sanitize_clamped(
                self.silence_gate_lufs,
                DEFAULT_SILENCE_GATE_LUFS,
                MIN_SILENCE_GATE_LUFS,
                MAX_SILENCE_GATE_LUFS,
            ),
            limiter_attack_ms: sanitize_clamped(
                self.limiter_attack_ms,
                DEFAULT_ATTACK_MS,
                MIN_ATTACK_MS,
                MAX_ATTACK_MS,
            ),
            limiter_release_ms: sanitize_clamped(
                self.limiter_release_ms,
                DEFAULT_RELEASE_MS,
                MIN_RELEASE_MS,
                MAX_RELEASE_MS,
            ),
            fade_in_samples: self.fade_in_samples,
            fade_out_samples: self.fade_out_samples,
            fade_curve: self.fade_curve,
        }
    }
}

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
fn sanitize_clamped(value: f32, fallback: f32, min: f32, max: f32) -> f32 {
    let v = if value.is_finite() { value } else { fallback };
    let clamped = v.clamp(min, max);
    if clamped == 0.0 { 0.0 } else { clamped }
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizeGainPlan {
    pub target_lufs: f32,
    pub measured_lufs: f32,
    pub raw_delta_db: f32,
    pub applied_gain_db: f32,
    pub applied_gain_linear: f32,
    pub clamped_high: bool,
    pub clamped_low: bool,
    pub silence_bypassed: bool,
    pub input_non_finite: bool,
}

pub fn compute_normalize_gain_plan(
    measured_lufs: f32,
    config: &OfflineNormalizeConfig,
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

    let combined = fade_in * fade_out;
    sanitize_sample_value(combined.clamp(0.0, 1.0))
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
    pub fn new(sample_rate_hz: f32, channels: usize) -> Result<Self, OfflineNormalizeError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(OfflineNormalizeError::InvalidChannelCount(channels));
        }
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(OfflineNormalizeError::InvalidSampleRate(
                if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
                    sample_rate_hz as u32
                } else {
                    0
                },
            ));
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

    pub fn push_interleaved(&mut self, samples: &[f32]) -> Result<(), OfflineNormalizeError> {
        if !samples.len().is_multiple_of(self.channels) {
            return Err(OfflineNormalizeError::BufferAlignmentMismatch {
                samples: samples.len(),
                channels: self.channels,
            });
        }
        let mut offset = 0;
        while offset < samples.len() {
            for ch in 0..self.channels {
                let raw = samples[offset + ch];
                let clean = sanitize_sample(raw);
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
            let weight = if self.channels >= 5 && (ch == 3) {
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
        let mut p1 = 0.0_f32;
        let mut p2 = 0.0_f32;
        let mut p3 = 0.0_f32;
        let mut p0 = 0.0_f32;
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OfflineNormalizeStats {
    pub frames_processed: u64,
    pub sanitized_samples: u64,
    pub limited_frames: u64,
    pub input_peak_linear: f32,
    pub input_true_peak_linear: f32,
    pub output_peak_linear: f32,
    pub min_gain_applied: f32,
    pub peak_gain_reduction_db: f32,
}

impl Default for OfflineNormalizeStats {
    fn default() -> Self {
        Self {
            frames_processed: 0,
            sanitized_samples: 0,
            limited_frames: 0,
            input_peak_linear: 0.0,
            input_true_peak_linear: 0.0,
            output_peak_linear: 0.0,
            min_gain_applied: 1.0,
            peak_gain_reduction_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct OfflineNormalizeProcessor {
    channels: usize,
    config: OfflineNormalizeConfig,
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
        config: OfflineNormalizeConfig,
        measured_lufs: f32,
        total_frames: u64,
    ) -> Result<Self, OfflineNormalizeError> {
        if channels == 0 || channels > MAX_CHANNELS {
            return Err(OfflineNormalizeError::InvalidChannelCount(channels));
        }
        if !config.sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&config.sample_rate_hz)
        {
            return Err(OfflineNormalizeError::InvalidSampleRate(
                if config.sample_rate_hz.is_finite() && config.sample_rate_hz > 0.0 {
                    config.sample_rate_hz as u32
                } else {
                    0
                },
            ));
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
    pub fn config(&self) -> OfflineNormalizeConfig {
        self.config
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
    pub fn total_frames(&self) -> u64 {
        self.total_frames
    }

    #[inline]
    pub fn stats(&self) -> OfflineNormalizeStats {
        self.stats
    }

    pub fn process_interleaved(&mut self, buffer: &mut [f32]) -> Result<(), OfflineNormalizeError> {
        if !buffer.len().is_multiple_of(self.channels) {
            return Err(OfflineNormalizeError::BufferAlignmentMismatch {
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
    ) -> Result<(), OfflineNormalizeError> {
        if channels_buf.len() != self.channels {
            return Err(OfflineNormalizeError::PlanarChannelCountMismatch {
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
                return Err(OfflineNormalizeError::PlanarLengthMismatch {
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
    let time_s = (time_ms.max(0.001)) * 0.001;
    let sr = sample_rate_hz.max(MIN_SAMPLE_RATE_HZ);
    let coeff = (-1.0_f32 / (time_s * sr)).exp();
    if coeff.is_finite() {
        coeff.clamp(0.0, 0.999_999)
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests;
