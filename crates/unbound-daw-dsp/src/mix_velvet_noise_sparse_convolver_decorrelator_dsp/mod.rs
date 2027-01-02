#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const MAX_TAPS: usize = 64;
const MAX_DELAY_SAMPLES: usize = 2_048;
const MAX_STAGES: usize = 4;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DENSITY_HZ: f64 = 20.0;
const MAX_DENSITY_HZ: f64 = 20_000.0;
const MIN_DURATION_MS: f64 = 1.0;
const MAX_DURATION_MS: f64 = 300.0;
const MIN_DECAY_DB: f64 = 0.0;
const MAX_DECAY_DB: f64 = 120.0;
const MIN_CROSSOVER_HZ: f64 = 20.0;
const MAX_CROSSOVER_HZ: f64 = 1_200.0;
const MIN_GAIN_DB: f64 = -60.0;
const MAX_GAIN_DB: f64 = 24.0;
const MAX_DAMPING: f64 = 0.99;
const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const EPS: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VelvetDspError {
    InvalidSampleRate,
    InvalidDensity,
    InvalidDuration,
    InvalidJitter,
    InvalidDecayDb,
    InvalidStages,
    InvalidDecorrelation,
    InvalidMix,
    InvalidCrossoverHz,
    InvalidDamping,
    InvalidGainDb,
    InvalidBufferLength,
    InvalidMinSpacing,
    InvalidSeed,
}

impl fmt::Display for VelvetDspError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率无效：必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidDensity => "脉冲密度无效：必须在 20 至 20000 脉冲/秒之间且为有限值",
            Self::InvalidDuration => "序列时长无效：必须在 1.0 ms 至 300.0 ms 之间且为有限值",
            Self::InvalidJitter => "网格抖动系数无效：必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidDecayDb => "衰减参数无效：必须在 0.0 dB 至 120.0 dB 之间且为有限值",
            Self::InvalidStages => "级联扩散阶数无效：必须在 1 至 4 之间",
            Self::InvalidDecorrelation => "去相关强度无效：必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidMix => "干湿比无效：必须在 0.0 至 1.0 之间且为有限值",
            Self::InvalidCrossoverHz => {
                "低频单声道分频频率无效：必须在 20 Hz 至 1200 Hz 之间且不超过奈奎斯特频率的 0.45 倍"
            }
            Self::InvalidDamping => "高频阻尼系数无效：必须在 0.0 至 0.99 之间且为有限值",
            Self::InvalidGainDb => "输出增益无效：必须在 -60.0 dB 至 24.0 dB 之间且为有限值",
            Self::InvalidBufferLength => {
                "音频缓冲长度无效：左右声道长度必须一致，交错缓冲长度必须为偶数"
            }
            Self::InvalidMinSpacing => "最小脉冲间隔无效：必须小于总延迟缓冲容量",
            Self::InvalidSeed => "随机种子无效：不能为 0",
        };
        f.write_str(msg)
    }
}

impl Error for VelvetDspError {}

#[inline]
fn is_finite_f64(x: f64) -> bool {
    x.is_finite()
}

#[inline]
fn sanitize(x: f64) -> (f64, bool) {
    if is_finite_f64(x) {
        (x, false)
    } else {
        (0.0, true)
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn round_usize(x: f64) -> usize {
    if x <= 0.0 || !is_finite_f64(x) {
        0
    } else {
        (x + 0.5) as usize
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !is_finite_f64(x) {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0usize;
    while i < 16 {
        let next = 0.5 * (guess + x / guess);
        if abs_f64(next - guess) <= EPS * (1.0 + guess) {
            return next;
        }
        guess = next;
        i += 1;
    }
    guess
}

fn exp_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1usize;
    while n <= 20 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-15 {
            break;
        }
        n += 1;
    }
    let mut k = k_f as i32;
    let mut scale = 1.0;
    if k > 0 {
        while k > 0 {
            scale *= 2.0;
            k -= 1;
        }
    } else if k < 0 {
        while k < 0 {
            scale *= 0.5;
            k += 1;
        }
    }
    sum * scale
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

fn sin_f64(x: f64) -> f64 {
    if !is_finite_f64(x) {
        return 0.0;
    }
    let mut y = x - floor_f64((x + PI) / TWO_PI) * TWO_PI;
    if y > PI * 0.5 {
        y = PI - y;
    } else if y < -PI * 0.5 {
        y = -PI - y;
    }
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1usize;
    while n <= 10 {
        term *= -y2 / (((2 * n) * (2 * n + 1)) as f64);
        sum += term;
        n += 1;
    }
    sum
}

fn cos_f64(x: f64) -> f64 {
    sin_f64(x + PI * 0.5)
}

fn tanh_f64(x: f64) -> f64 {
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e = exp_f64(2.0 * x);
    (e - 1.0) / (e + 1.0)
}

fn soft_limit(x: f64) -> f64 {
    let ax = abs_f64(x);
    if ax <= 0.95 {
        x
    } else {
        let sign = if x < 0.0 { -1.0 } else { 1.0 };
        sign * (0.95 + 0.05 * tanh_f64((ax - 0.95) * 4.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn next_unit(&mut self) -> f64 {
        let v = self.next_u64() >> 11;
        (v as f64) * (1.0 / 9_007_199_254_740_992.0)
    }

    fn next_sign(&mut self) -> f64 {
        if (self.next_u64() & 1) == 0 {
            1.0
        } else {
            -1.0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DecayShape {
    Exponential,
    Gaussian,
    Linear,
    Flat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelvetTap {
    pub offset: usize,
    pub gain: f64,
    pub sign: f64,
}

impl VelvetTap {
    fn empty() -> Self {
        Self {
            offset: 0,
            gain: 0.0,
            sign: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelvetSequence {
    taps: [VelvetTap; MAX_TAPS],
    tap_count: usize,
    length_samples: usize,
    effective_density_hz: f64,
    energy_sum: f64,
}

impl VelvetSequence {
    fn empty() -> Self {
        Self {
            taps: [VelvetTap::empty(); MAX_TAPS],
            tap_count: 0,
            length_samples: 0,
            effective_density_hz: 0.0,
            energy_sum: 0.0,
        }
    }

    pub fn build(
        sample_rate_hz: f64,
        density_hz: f64,
        duration_ms: f64,
        jitter: f64,
        decay_db: f64,
        decay_shape: DecayShape,
        min_spacing_samples: usize,
        seed: u64,
    ) -> Result<Self, VelvetDspError> {
        if !is_finite_f64(sample_rate_hz)
            || sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(VelvetDspError::InvalidSampleRate);
        }
        if !is_finite_f64(density_hz) || density_hz < MIN_DENSITY_HZ || density_hz > MAX_DENSITY_HZ
        {
            return Err(VelvetDspError::InvalidDensity);
        }
        if !is_finite_f64(duration_ms)
            || duration_ms < MIN_DURATION_MS
            || duration_ms > MAX_DURATION_MS
        {
            return Err(VelvetDspError::InvalidDuration);
        }
        if !is_finite_f64(jitter) || jitter < 0.0 || jitter > 1.0 {
            return Err(VelvetDspError::InvalidJitter);
        }
        if !is_finite_f64(decay_db) || decay_db < MIN_DECAY_DB || decay_db > MAX_DECAY_DB {
            return Err(VelvetDspError::InvalidDecayDb);
        }
        if min_spacing_samples >= MAX_DELAY_SAMPLES {
            return Err(VelvetDspError::InvalidMinSpacing);
        }
        if seed == 0 {
            return Err(VelvetDspError::InvalidSeed);
        }

        let mut length_samples = round_usize(sample_rate_hz * duration_ms * 0.001);
        if length_samples < 1 {
            length_samples = 1;
        }
        if length_samples > MAX_DELAY_SAMPLES - 1 {
            length_samples = MAX_DELAY_SAMPLES - 1;
        }

        let desired_taps_f = density_hz * (length_samples as f64) / sample_rate_hz;
        let mut tap_count = round_usize(desired_taps_f);
        if tap_count < 1 {
            tap_count = 1;
        }
        if tap_count > MAX_TAPS {
            tap_count = MAX_TAPS;
        }
        if tap_count > length_samples {
            tap_count = length_samples;
        }

        let grid_step = (length_samples as f64) / (tap_count as f64);
        let mut rng = SplitMix64::new(seed);
        let mut taps = [VelvetTap::empty(); MAX_TAPS];
        let mut prev_offset = 0usize;
        let mut has_prev = false;
        let mut raw_energy = 0.0;
        let mut written = 0usize;

        let mut m = 0usize;
        while m < tap_count {
            let base = (m as f64) * grid_step;
            let cell_span = if grid_step > 1.0 {
                grid_step - 1.0
            } else {
                0.0
            };
            let r = rng.next_unit();
            let offset_in_cell = (0.5 * (1.0 - jitter) + r * jitter) * cell_span;
            let mut offset = round_usize(base + offset_in_cell);
            if offset >= length_samples {
                offset = length_samples - 1;
            }
            if has_prev && offset <= prev_offset.saturating_add(min_spacing_samples) {
                let candidate = prev_offset
                    .saturating_add(min_spacing_samples)
                    .saturating_add(1);
                if candidate < length_samples {
                    offset = candidate;
                } else {
                    m += 1;
                    continue;
                }
            }
            let pos = (offset as f64) / (length_samples as f64);
            let env = evaluate_decay(pos, decay_db, decay_shape);
            let sign = rng.next_sign();
            let gain = sign * env;
            taps[written] = VelvetTap { offset, gain, sign };
            raw_energy += gain * gain;
            prev_offset = offset;
            has_prev = true;
            written += 1;
            m += 1;
        }

        if written == 0 {
            let sign = rng.next_sign();
            taps[0] = VelvetTap {
                offset: 0,
                gain: sign,
                sign,
            };
            written = 1;
            raw_energy = 1.0;
        }

        let norm = if raw_energy > EPS {
            1.0 / sqrt_f64(raw_energy)
        } else {
            1.0
        };
        let mut energy_sum = 0.0;
        let mut i = 0usize;
        while i < written {
            taps[i].gain *= norm;
            energy_sum += taps[i].gain * taps[i].gain;
            i += 1;
        }

        let effective_density_hz = (written as f64) * sample_rate_hz / (length_samples as f64);

        Ok(Self {
            taps,
            tap_count: written,
            length_samples,
            effective_density_hz,
            energy_sum,
        })
    }

    pub fn tap_count(&self) -> usize {
        self.tap_count
    }

    pub fn taps(&self) -> &[VelvetTap] {
        &self.taps[..self.tap_count]
    }

    pub fn length_samples(&self) -> usize {
        self.length_samples
    }

    pub fn effective_density_hz(&self) -> f64 {
        self.effective_density_hz
    }

    pub fn energy_sum(&self) -> f64 {
        self.energy_sum
    }

    pub fn evaluate_impulse_rms(&self) -> f64 {
        if self.length_samples == 0 {
            0.0
        } else {
            sqrt_f64(self.energy_sum / (self.length_samples as f64))
        }
    }
}

fn evaluate_decay(pos: f64, decay_db: f64, shape: DecayShape) -> f64 {
    let p = clamp_f64(pos, 0.0, 1.0);
    match shape {
        DecayShape::Exponential => db_to_linear(-decay_db * p),
        DecayShape::Gaussian => {
            let att = db_to_linear(-decay_db);
            let k = if att > EPS {
                -1.0 * ((p * p) * (decay_db * LN_10 / 20.0))
            } else {
                0.0
            };
            exp_f64(k)
        }
        DecayShape::Linear => {
            let floor = db_to_linear(-decay_db);
            1.0 - (1.0 - floor) * p
        }
        DecayShape::Flat => 1.0,
    }
}

pub fn compute_sequence_cross_correlation(left: &VelvetSequence, right: &VelvetSequence) -> f64 {
    let lt = left.taps();
    let rt = right.taps();
    let mut dot = 0.0;
    let mut i = 0usize;
    let mut j = 0usize;
    while i < lt.len() && j < rt.len() {
        if lt[i].offset == rt[j].offset {
            dot += lt[i].gain * rt[j].gain;
            i += 1;
            j += 1;
        } else if lt[i].offset < rt[j].offset {
            i += 1;
        } else {
            j += 1;
        }
    }
    let denom = sqrt_f64(left.energy_sum() * right.energy_sum());
    if denom <= EPS {
        0.0
    } else {
        clamp_f64(dot / denom, -1.0, 1.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelvetConfig {
    pub sample_rate_hz: f64,
    pub density_hz: f64,
    pub duration_ms: f64,
    pub jitter: f64,
    pub decay_db: f64,
    pub decay_shape: DecayShape,
    pub stages: usize,
    pub decorrelation: f64,
    pub dry_wet_mix: f64,
    pub mono_crossover_hz: f64,
    pub damping: f64,
    pub output_gain_db: f64,
    pub min_pulse_spacing_samples: usize,
    pub soft_limit_enabled: bool,
    pub bypass: bool,
    pub seed: u64,
}

impl VelvetConfig {
    pub fn subtle_stereo_widen(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            density_hz: 1_800.0,
            duration_ms: 24.0,
            jitter: 0.85,
            decay_db: 18.0,
            decay_shape: DecayShape::Exponential,
            stages: 1,
            decorrelation: 0.75,
            dry_wet_mix: 0.25,
            mono_crossover_hz: 180.0,
            damping: 0.35,
            output_gain_db: 0.0,
            min_pulse_spacing_samples: 2,
            soft_limit_enabled: true,
            bypass: false,
            seed: 0x5645_4C56_4554_0001,
        }
    }

    pub fn hall_diffuser(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            density_hz: 1_200.0,
            duration_ms: 40.0,
            jitter: 0.95,
            decay_db: 24.0,
            decay_shape: DecayShape::Exponential,
            stages: 3,
            decorrelation: 1.0,
            dry_wet_mix: 0.55,
            mono_crossover_hz: 120.0,
            damping: 0.55,
            output_gain_db: 0.0,
            min_pulse_spacing_samples: 4,
            soft_limit_enabled: true,
            bypass: false,
            seed: 0x5645_4C56_4554_0002,
        }
    }

    pub fn tight_early_reflection(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            density_hz: 2_600.0,
            duration_ms: 18.0,
            jitter: 0.70,
            decay_db: 12.0,
            decay_shape: DecayShape::Gaussian,
            stages: 2,
            decorrelation: 0.85,
            dry_wet_mix: 0.35,
            mono_crossover_hz: 160.0,
            damping: 0.25,
            output_gain_db: 0.0,
            min_pulse_spacing_samples: 1,
            soft_limit_enabled: true,
            bypass: false,
            seed: 0x5645_4C56_4554_0003,
        }
    }

    pub fn mono_safe_master_width(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            density_hz: 2_200.0,
            duration_ms: 22.0,
            jitter: 0.90,
            decay_db: 20.0,
            decay_shape: DecayShape::Exponential,
            stages: 1,
            decorrelation: 0.90,
            dry_wet_mix: 0.20,
            mono_crossover_hz: 260.0,
            damping: 0.45,
            output_gain_db: 0.0,
            min_pulse_spacing_samples: 2,
            soft_limit_enabled: true,
            bypass: false,
            seed: 0x5645_4C56_4554_0004,
        }
    }

    pub fn validate(&self) -> Result<(), VelvetDspError> {
        if !is_finite_f64(self.sample_rate_hz)
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(VelvetDspError::InvalidSampleRate);
        }
        if !is_finite_f64(self.density_hz)
            || self.density_hz < MIN_DENSITY_HZ
            || self.density_hz > MAX_DENSITY_HZ
        {
            return Err(VelvetDspError::InvalidDensity);
        }
        if !is_finite_f64(self.duration_ms)
            || self.duration_ms < MIN_DURATION_MS
            || self.duration_ms > MAX_DURATION_MS
        {
            return Err(VelvetDspError::InvalidDuration);
        }
        if !is_finite_f64(self.jitter) || self.jitter < 0.0 || self.jitter > 1.0 {
            return Err(VelvetDspError::InvalidJitter);
        }
        if !is_finite_f64(self.decay_db)
            || self.decay_db < MIN_DECAY_DB
            || self.decay_db > MAX_DECAY_DB
        {
            return Err(VelvetDspError::InvalidDecayDb);
        }
        if self.stages < 1 || self.stages > MAX_STAGES {
            return Err(VelvetDspError::InvalidStages);
        }
        if !is_finite_f64(self.decorrelation)
            || self.decorrelation < 0.0
            || self.decorrelation > 1.0
        {
            return Err(VelvetDspError::InvalidDecorrelation);
        }
        if !is_finite_f64(self.dry_wet_mix) || self.dry_wet_mix < 0.0 || self.dry_wet_mix > 1.0 {
            return Err(VelvetDspError::InvalidMix);
        }
        if !is_finite_f64(self.mono_crossover_hz)
            || self.mono_crossover_hz < MIN_CROSSOVER_HZ
            || self.mono_crossover_hz > MAX_CROSSOVER_HZ
            || self.mono_crossover_hz > self.sample_rate_hz * 0.45 * 0.5
        {
            return Err(VelvetDspError::InvalidCrossoverHz);
        }
        if !is_finite_f64(self.damping) || self.damping < 0.0 || self.damping > MAX_DAMPING {
            return Err(VelvetDspError::InvalidDamping);
        }
        if !is_finite_f64(self.output_gain_db)
            || self.output_gain_db < MIN_GAIN_DB
            || self.output_gain_db > MAX_GAIN_DB
        {
            return Err(VelvetDspError::InvalidGainDb);
        }
        if self.min_pulse_spacing_samples >= MAX_DELAY_SAMPLES {
            return Err(VelvetDspError::InvalidMinSpacing);
        }
        if self.seed == 0 {
            return Err(VelvetDspError::InvalidSeed);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VelvetMetrics {
    pub active_taps_left: usize,
    pub active_taps_right: usize,
    pub effective_density_hz: f64,
    pub sequence_length_samples: usize,
    pub left_energy: f64,
    pub right_energy: f64,
    pub impulse_cross_correlation: f64,
    pub theoretical_rms_gain: f64,
    pub last_measured_correlation: f64,
    pub peak_output_abs: f64,
    pub sanitized_input_count: u64,
}

#[derive(Clone, Copy, Debug)]
struct OnePoleLowpass {
    alpha: f64,
    state: f64,
}

impl OnePoleLowpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            alpha: 0.0,
            state: 0.0,
        };
        s.set_cutoff(cutoff_hz, sample_rate_hz);
        s
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let safe_sr = if sample_rate_hz > EPS {
            sample_rate_hz
        } else {
            48_000.0
        };
        let fc = clamp_f64(cutoff_hz, 1.0, safe_sr * 0.45);
        self.alpha = clamp_f64(1.0 - exp_f64(-TWO_PI * fc / safe_sr), 0.0, 1.0);
    }

    fn process(&mut self, input: f64) -> f64 {
        self.state += self.alpha * (input - self.state);
        self.state
    }

    fn reset(&mut self) {
        self.state = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct RingBuffer {
    buf: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
}

impl RingBuffer {
    fn new() -> Self {
        Self {
            buf: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
        }
    }

    fn push(&mut self, sample: f64) {
        self.buf[self.write_pos] = sample as f32;
        self.write_pos += 1;
        if self.write_pos >= MAX_DELAY_SAMPLES {
            self.write_pos = 0;
        }
    }

    fn read_delayed(&self, delay_samples: usize) -> f64 {
        let d = if delay_samples >= MAX_DELAY_SAMPLES {
            MAX_DELAY_SAMPLES - 1
        } else {
            delay_samples
        };
        let base = if self.write_pos == 0 {
            MAX_DELAY_SAMPLES - 1
        } else {
            self.write_pos - 1
        };
        let idx = if base >= d {
            base - d
        } else {
            MAX_DELAY_SAMPLES + base - d
        };
        self.buf[idx] as f64
    }

    fn clear(&mut self) {
        let mut i = 0usize;
        while i < MAX_DELAY_SAMPLES {
            self.buf[i] = 0.0;
            i += 1;
        }
        self.write_pos = 0;
    }
}

#[derive(Clone, Copy, Debug)]
struct SparseConvolverStage {
    ring: RingBuffer,
    sequence: VelvetSequence,
    damping_coeff: f64,
    damp_state: f64,
}

impl SparseConvolverStage {
    fn empty() -> Self {
        Self {
            ring: RingBuffer::new(),
            sequence: VelvetSequence::empty(),
            damping_coeff: 0.0,
            damp_state: 0.0,
        }
    }

    fn configure(&mut self, sequence: VelvetSequence, damping_coeff: f64) {
        self.sequence = sequence;
        self.damping_coeff = clamp_f64(damping_coeff, 0.0, MAX_DAMPING);
    }

    fn process(&mut self, input: f64) -> f64 {
        self.ring.push(input);
        let mut acc = 0.0;
        let taps = self.sequence.taps();
        let mut i = 0usize;
        while i < taps.len() {
            let tap = taps[i];
            acc += self.ring.read_delayed(tap.offset) * tap.gain;
            i += 1;
        }
        self.damp_state = (1.0 - self.damping_coeff) * acc + self.damping_coeff * self.damp_state;
        self.damp_state
    }

    fn reset(&mut self) {
        self.ring.clear();
        self.damp_state = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct CorrelationTracker {
    sum_l2: f64,
    sum_r2: f64,
    sum_lr: f64,
    peak_abs: f64,
}

impl CorrelationTracker {
    fn new() -> Self {
        Self {
            sum_l2: 0.0,
            sum_r2: 0.0,
            sum_lr: 0.0,
            peak_abs: 0.0,
        }
    }

    fn observe(&mut self, left: f64, right: f64) {
        self.sum_l2 += left * left;
        self.sum_r2 += right * right;
        self.sum_lr += left * right;
        let al = abs_f64(left);
        let ar = abs_f64(right);
        if al > self.peak_abs {
            self.peak_abs = al;
        }
        if ar > self.peak_abs {
            self.peak_abs = ar;
        }
    }

    fn correlation(&self) -> f64 {
        let denom = sqrt_f64(self.sum_l2 * self.sum_r2);
        if denom <= EPS {
            0.0
        } else {
            clamp_f64(self.sum_lr / denom, -1.0, 1.0)
        }
    }

    fn reset(&mut self) {
        self.sum_l2 = 0.0;
        self.sum_r2 = 0.0;
        self.sum_lr = 0.0;
        self.peak_abs = 0.0;
    }
}

pub struct VelvetNoiseConvolverDecorrelator {
    config: VelvetConfig,
    left_stages: [SparseConvolverStage; MAX_STAGES],
    right_stages: [SparseConvolverStage; MAX_STAGES],
    crossover_l: OnePoleLowpass,
    crossover_r: OnePoleLowpass,
    dry_gain: f64,
    wet_gain: f64,
    output_gain_lin: f64,
    impulse_correlation: f64,
    tracker: CorrelationTracker,
    sanitized_count: u64,
}

impl VelvetNoiseConvolverDecorrelator {
    pub fn new(config: VelvetConfig) -> Result<Self, VelvetDspError> {
        config.validate()?;
        let mut instance = Self {
            config,
            left_stages: [SparseConvolverStage::empty(); MAX_STAGES],
            right_stages: [SparseConvolverStage::empty(); MAX_STAGES],
            crossover_l: OnePoleLowpass::new(config.mono_crossover_hz, config.sample_rate_hz),
            crossover_r: OnePoleLowpass::new(config.mono_crossover_hz, config.sample_rate_hz),
            dry_gain: 1.0,
            wet_gain: 0.0,
            output_gain_lin: 1.0,
            impulse_correlation: 0.0,
            tracker: CorrelationTracker::new(),
            sanitized_count: 0,
        };
        instance.rebuild_sequences()?;
        Ok(instance)
    }

    pub fn with_sample_rate(sample_rate_hz: f64) -> Result<Self, VelvetDspError> {
        Self::new(VelvetConfig::subtle_stereo_widen(sample_rate_hz))
    }

    fn rebuild_sequences(&mut self) -> Result<(), VelvetDspError> {
        let cfg = self.config;
        let mut stage_idx = 0usize;
        while stage_idx < cfg.stages {
            let stage_salt = (stage_idx as u64).wrapping_mul(0xD6E8_FEB8_6659_FD93);
            let left_seed = non_zero_seed(cfg.seed ^ stage_salt);
            let right_seed = non_zero_seed(cfg.seed ^ stage_salt ^ 0xA5A5_5A5A_9E37_79B9);
            let stage_duration = cfg.duration_ms / (1.0 + 0.15 * (stage_idx as f64));
            let safe_duration = clamp_f64(stage_duration, MIN_DURATION_MS, MAX_DURATION_MS);

            let left_seq = VelvetSequence::build(
                cfg.sample_rate_hz,
                cfg.density_hz,
                safe_duration,
                cfg.jitter,
                cfg.decay_db,
                cfg.decay_shape,
                cfg.min_pulse_spacing_samples,
                left_seed,
            )?;
            let right_seq = VelvetSequence::build(
                cfg.sample_rate_hz,
                cfg.density_hz,
                safe_duration,
                cfg.jitter,
                cfg.decay_db,
                cfg.decay_shape,
                cfg.min_pulse_spacing_samples,
                right_seed,
            )?;
            self.left_stages[stage_idx].configure(left_seq, cfg.damping);
            self.right_stages[stage_idx].configure(right_seq, cfg.damping);
            stage_idx += 1;
        }
        self.crossover_l
            .set_cutoff(cfg.mono_crossover_hz, cfg.sample_rate_hz);
        self.crossover_r
            .set_cutoff(cfg.mono_crossover_hz, cfg.sample_rate_hz);
        self.update_mix_gains();
        self.output_gain_lin = db_to_linear(cfg.output_gain_db);
        self.impulse_correlation = compute_sequence_cross_correlation(
            &self.left_stages[0].sequence,
            &self.right_stages[0].sequence,
        );
        Ok(())
    }

    fn update_mix_gains(&mut self) {
        let angle = self.config.dry_wet_mix * PI * 0.5;
        self.dry_gain = cos_f64(angle);
        self.wet_gain = sin_f64(angle);
    }

    pub fn set_config(&mut self, config: VelvetConfig) -> Result<(), VelvetDspError> {
        config.validate()?;
        self.config = config;
        self.rebuild_sequences()?;
        self.reset();
        Ok(())
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), VelvetDspError> {
        if !is_finite_f64(mix) || mix < 0.0 || mix > 1.0 {
            return Err(VelvetDspError::InvalidMix);
        }
        self.config.dry_wet_mix = mix;
        self.update_mix_gains();
        Ok(())
    }

    pub fn config(&self) -> &VelvetConfig {
        &self.config
    }

    pub fn left_sequence(&self, stage: usize) -> Option<&VelvetSequence> {
        if stage < self.config.stages {
            Some(&self.left_stages[stage].sequence)
        } else {
            None
        }
    }

    pub fn right_sequence(&self, stage: usize) -> Option<&VelvetSequence> {
        if stage < self.config.stages {
            Some(&self.right_stages[stage].sequence)
        } else {
            None
        }
    }

    pub fn reset(&mut self) {
        let mut i = 0usize;
        while i < MAX_STAGES {
            self.left_stages[i].reset();
            self.right_stages[i].reset();
            i += 1;
        }
        self.crossover_l.reset();
        self.crossover_r.reset();
        self.tracker.reset();
        self.sanitized_count = 0;
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (sl, bad_l) = sanitize(left);
        let (sr, bad_r) = sanitize(right);
        if bad_l {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
        }
        if bad_r {
            self.sanitized_count = self.sanitized_count.saturating_add(1);
        }

        if self.config.bypass {
            self.tracker.observe(sl, sr);
            return (sl, sr);
        }

        let low_l = self.crossover_l.process(sl);
        let low_r = self.crossover_r.process(sr);
        let high_l = sl - low_l;
        let high_r = sr - low_r;

        let mut wet_l = high_l;
        let mut wet_r = high_r;
        let mut stage_idx = 0usize;
        while stage_idx < self.config.stages {
            wet_l = self.left_stages[stage_idx].process(wet_l);
            wet_r = self.right_stages[stage_idx].process(wet_r);
            stage_idx += 1;
        }

        let decorr = self.config.decorrelation;
        let blend_norm = 1.0 / sqrt_f64((1.0 - decorr) * (1.0 - decorr) + decorr * decorr);
        let wet_r_out = ((1.0 - decorr) * wet_l + decorr * wet_r) * blend_norm;

        let mut out_l =
            (low_l + high_l * self.dry_gain + wet_l * self.wet_gain) * self.output_gain_lin;
        let mut out_r =
            (low_r + high_r * self.dry_gain + wet_r_out * self.wet_gain) * self.output_gain_lin;

        if self.config.soft_limit_enabled {
            out_l = soft_limit(out_l);
            out_r = soft_limit(out_r);
        }

        let (ol, _) = sanitize(out_l);
        let (or, _) = sanitize(out_r);
        self.tracker.observe(ol, or);
        (ol, or)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), VelvetDspError> {
        if left.len() != right.len() {
            return Err(VelvetDspError::InvalidBufferLength);
        }
        let mut i = 0usize;
        while i < left.len() {
            let (ol, or) = self.process_sample(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
            i += 1;
        }
        Ok(())
    }

    pub fn process_interleaved(&mut self, interleaved: &mut [f64]) -> Result<(), VelvetDspError> {
        if (interleaved.len() & 1) != 0 {
            return Err(VelvetDspError::InvalidBufferLength);
        }
        let mut i = 0usize;
        while i < interleaved.len() {
            let (ol, or) = self.process_sample(interleaved[i], interleaved[i + 1]);
            interleaved[i] = ol;
            interleaved[i + 1] = or;
            i += 2;
        }
        Ok(())
    }

    pub fn metrics(&self) -> VelvetMetrics {
        let mut active_taps_left = 0usize;
        let mut active_taps_right = 0usize;
        let mut i = 0usize;
        while i < self.config.stages {
            active_taps_left += self.left_stages[i].sequence.tap_count();
            active_taps_right += self.right_stages[i].sequence.tap_count();
            i += 1;
        }
        let seq0_l = &self.left_stages[0].sequence;
        let seq0_r = &self.right_stages[0].sequence;
        let theoretical_rms_gain =
            sqrt_f64(self.dry_gain * self.dry_gain + self.wet_gain * self.wet_gain)
                * self.output_gain_lin;

        VelvetMetrics {
            active_taps_left,
            active_taps_right,
            effective_density_hz: seq0_l.effective_density_hz(),
            sequence_length_samples: seq0_l.length_samples(),
            left_energy: seq0_l.energy_sum(),
            right_energy: seq0_r.energy_sum(),
            impulse_cross_correlation: self.impulse_correlation,
            theoretical_rms_gain,
            last_measured_correlation: self.tracker.correlation(),
            peak_output_abs: self.tracker.peak_abs,
            sanitized_input_count: self.sanitized_count,
        }
    }
}

fn non_zero_seed(seed: u64) -> u64 {
    if seed == 0 {
        0x9E37_79B9_7F4A_7C15
    } else {
        seed
    }
}

#[cfg(test)]
mod tests;
