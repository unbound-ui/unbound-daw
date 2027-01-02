#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_HARMONICS: usize = 8;
const MAX_STAGES_PER_CHANNEL: usize = MAX_HARMONICS * 2;
const MIN_SAMPLE_RATE_HZ: f64 = 200.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_FUNDAMENTAL_HZ: f64 = 48.0;
const MAX_FUNDAMENTAL_HZ: f64 = 62.0;
const DEFAULT_50HZ: f64 = 50.0;
const DEFAULT_60HZ: f64 = 60.0;
const MIN_Q: f64 = 10.0;
const MAX_Q: f64 = 100.0;
const DEFAULT_Q: f64 = 35.0;
const MIN_DEPTH: f64 = 0.0;
const MAX_DEPTH: f64 = 1.0;
const DEFAULT_DEPTH: f64 = 1.0;
const MAX_DEPTH_DB: f64 = 120.0;
const NYQUIST_RATIO_LIMIT: f64 = 0.495;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const HALF_PI_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN10_F64: f64 = core::f64::consts::LN_10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MainsPreset {
    Hz50,
    Hz60,
    Custom,
}

impl MainsPreset {
    pub fn frequency_hz(self) -> f64 {
        match self {
            Self::Hz50 => DEFAULT_50HZ,
            Self::Hz60 => DEFAULT_60HZ,
            Self::Custom => DEFAULT_50HZ,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HarmonicMode {
    All,
    OddOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotchSlope {
    Standard,
    Steep,
}

impl NotchSlope {
    fn passes_per_harmonic(self) -> usize {
        match self {
            Self::Standard => 1,
            Self::Steep => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HumEliminatorError {
    InvalidSampleRate,
    InvalidFundamentalHz,
    InvalidHarmonicCount,
    InvalidQ,
    InvalidDepth,
    InvalidDepthDb,
    BufferLengthMismatch,
}

impl HumEliminatorError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 200 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidFundamentalHz => "基频无效，必须在 48 Hz 至 62 Hz 之间且为有限数值",
            Self::InvalidHarmonicCount => "谐波数量无效，必须在 1 至 8 之间",
            Self::InvalidQ => "品质因数 Q 无效，必须在 10 至 100 之间且为有限数值",
            Self::InvalidDepth => "衰减深度无效，必须在 0.0 至 1.0 之间且为有限数值",
            Self::InvalidDepthDb => "衰减深度（dB）无效，必须在 0.0 至 120.0 之间且为有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for HumEliminatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HumEliminatorConfig {
    pub sample_rate: f64,
    pub fundamental_hz: f64,
    pub harmonic_count: usize,
    pub harmonic_mode: HarmonicMode,
    pub q: f64,
    pub depth: f64,
    pub slope: NotchSlope,
    pub listen_removed_hum: bool,
}

impl HumEliminatorConfig {
    pub fn preset_50hz(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            fundamental_hz: DEFAULT_50HZ,
            harmonic_count: MAX_HARMONICS,
            harmonic_mode: HarmonicMode::All,
            q: DEFAULT_Q,
            depth: DEFAULT_DEPTH,
            slope: NotchSlope::Standard,
            listen_removed_hum: false,
        }
    }

    pub fn preset_60hz(sample_rate: f64) -> Self {
        Self {
            sample_rate,
            fundamental_hz: DEFAULT_60HZ,
            harmonic_count: MAX_HARMONICS,
            harmonic_mode: HarmonicMode::All,
            q: DEFAULT_Q,
            depth: DEFAULT_DEPTH,
            slope: NotchSlope::Standard,
            listen_removed_hum: false,
        }
    }

    pub fn validate(&self) -> Result<(), HumEliminatorError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE_HZ
            || self.sample_rate > MAX_SAMPLE_RATE_HZ
        {
            return Err(HumEliminatorError::InvalidSampleRate);
        }
        if !self.fundamental_hz.is_finite()
            || self.fundamental_hz < MIN_FUNDAMENTAL_HZ
            || self.fundamental_hz > MAX_FUNDAMENTAL_HZ
        {
            return Err(HumEliminatorError::InvalidFundamentalHz);
        }
        if self.harmonic_count == 0 || self.harmonic_count > MAX_HARMONICS {
            return Err(HumEliminatorError::InvalidHarmonicCount);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(HumEliminatorError::InvalidQ);
        }
        if !self.depth.is_finite() || self.depth < MIN_DEPTH || self.depth > MAX_DEPTH {
            return Err(HumEliminatorError::InvalidDepth);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn design_notch(freq_hz: f64, sample_rate: f64, q: f64, depth: f64) -> Self {
        let omega = TAU_F64 * freq_hz / sample_rate;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);

        let nb0 = inv_a0;
        let nb1 = -2.0 * cos_w * inv_a0;
        let nb2 = inv_a0;
        let a1 = -2.0 * cos_w * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;

        let wet = depth.clamp(MIN_DEPTH, MAX_DEPTH);
        let dry = 1.0 - wet;

        Self {
            b0: dry + wet * nb0,
            b1: dry * a1 + wet * nb1,
            b2: dry * a2 + wet * nb2,
            a1,
            a2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, c: BiquadCoeffs, flush_count: &mut u64) -> f64 {
        let out = c.b0 * input + self.z1;
        let mut next_z1 = c.b1 * input - c.a1 * out + self.z2;
        let mut next_z2 = c.b2 * input - c.a2 * out;

        if next_z1 != 0.0 && next_z1.abs() < DENORMAL_THRESHOLD {
            next_z1 = 0.0;
            *flush_count = flush_count.saturating_add(1);
        }
        if next_z2 != 0.0 && next_z2.abs() < DENORMAL_THRESHOLD {
            next_z2 = 0.0;
            *flush_count = flush_count.saturating_add(1);
        }

        self.z1 = if next_z1.is_finite() { next_z1 } else { 0.0 };
        self.z2 = if next_z2.is_finite() { next_z2 } else { 0.0 };

        if out.is_finite() {
            if out != 0.0 && out.abs() < DENORMAL_THRESHOLD {
                *flush_count = flush_count.saturating_add(1);
                0.0
            } else {
                out
            }
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone)]
pub struct HumHarmonicEliminator {
    config: HumEliminatorConfig,
    stages: [BiquadCoeffs; MAX_STAGES_PER_CHANNEL],
    state_left: [BiquadState; MAX_STAGES_PER_CHANNEL],
    state_right: [BiquadState; MAX_STAGES_PER_CHANNEL],
    harmonic_enabled: [bool; MAX_HARMONICS],
    harmonic_freqs: [f64; MAX_HARMONICS],
    active_stage_count: usize,
    active_harmonic_count: usize,
    denormal_flush_count: u64,
}

impl HumHarmonicEliminator {
    pub fn new(config: HumEliminatorConfig) -> Result<Self, HumEliminatorError> {
        config.validate()?;
        let mut eliminator = Self {
            config,
            stages: [BiquadCoeffs::bypass(); MAX_STAGES_PER_CHANNEL],
            state_left: [BiquadState::zero(); MAX_STAGES_PER_CHANNEL],
            state_right: [BiquadState::zero(); MAX_STAGES_PER_CHANNEL],
            harmonic_enabled: [false; MAX_HARMONICS],
            harmonic_freqs: [0.0; MAX_HARMONICS],
            active_stage_count: 0,
            active_harmonic_count: 0,
            denormal_flush_count: 0,
        };
        eliminator.rebuild_coefficients();
        Ok(eliminator)
    }

    pub fn with_50hz_default(sample_rate: f64) -> Result<Self, HumEliminatorError> {
        Self::new(HumEliminatorConfig::preset_50hz(sample_rate))
    }

    pub fn with_60hz_default(sample_rate: f64) -> Result<Self, HumEliminatorError> {
        Self::new(HumEliminatorConfig::preset_60hz(sample_rate))
    }

    pub fn config(&self) -> HumEliminatorConfig {
        self.config
    }

    pub fn update_config(&mut self, config: HumEliminatorConfig) -> Result<(), HumEliminatorError> {
        config.validate()?;
        self.config = config;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_fundamental_hz(&mut self, fundamental_hz: f64) -> Result<(), HumEliminatorError> {
        if !fundamental_hz.is_finite()
            || !(MIN_FUNDAMENTAL_HZ..=MAX_FUNDAMENTAL_HZ).contains(&fundamental_hz)
        {
            return Err(HumEliminatorError::InvalidFundamentalHz);
        }
        self.config.fundamental_hz = fundamental_hz;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_harmonic_count(&mut self, harmonic_count: usize) -> Result<(), HumEliminatorError> {
        if harmonic_count == 0 || harmonic_count > MAX_HARMONICS {
            return Err(HumEliminatorError::InvalidHarmonicCount);
        }
        self.config.harmonic_count = harmonic_count;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_harmonic_mode(&mut self, harmonic_mode: HarmonicMode) {
        self.config.harmonic_mode = harmonic_mode;
        self.rebuild_coefficients();
    }

    pub fn set_q(&mut self, q: f64) -> Result<(), HumEliminatorError> {
        if !q.is_finite() || !(MIN_Q..=MAX_Q).contains(&q) {
            return Err(HumEliminatorError::InvalidQ);
        }
        self.config.q = q;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_depth(&mut self, depth: f64) -> Result<(), HumEliminatorError> {
        if !depth.is_finite() || !(MIN_DEPTH..=MAX_DEPTH).contains(&depth) {
            return Err(HumEliminatorError::InvalidDepth);
        }
        self.config.depth = depth;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_depth_db(&mut self, depth_db: f64) -> Result<(), HumEliminatorError> {
        if !depth_db.is_finite() || !(0.0..=MAX_DEPTH_DB).contains(&depth_db) {
            return Err(HumEliminatorError::InvalidDepthDb);
        }
        let depth = if depth_db >= MAX_DEPTH_DB {
            1.0
        } else {
            (1.0 - pow10_neg_f64(depth_db / 20.0)).clamp(MIN_DEPTH, MAX_DEPTH)
        };
        self.config.depth = depth;
        self.rebuild_coefficients();
        Ok(())
    }

    pub fn set_slope(&mut self, slope: NotchSlope) {
        self.config.slope = slope;
        self.rebuild_coefficients();
    }

    pub fn set_listen_removed_hum(&mut self, enabled: bool) {
        self.config.listen_removed_hum = enabled;
    }

    pub fn active_harmonic_count(&self) -> usize {
        self.active_harmonic_count
    }

    pub fn active_stage_count(&self) -> usize {
        self.active_stage_count
    }

    pub fn is_harmonic_active(&self, index: usize) -> bool {
        if index < MAX_HARMONICS {
            self.harmonic_enabled[index]
        } else {
            false
        }
    }

    pub fn harmonic_frequency_hz(&self, index: usize) -> Option<f64> {
        if index < MAX_HARMONICS && self.harmonic_enabled[index] {
            Some(self.harmonic_freqs[index])
        } else {
            None
        }
    }

    pub fn denormal_flush_count(&self) -> u64 {
        self.denormal_flush_count
    }

    pub fn reset(&mut self) {
        for state in &mut self.state_left {
            state.reset();
        }
        for state in &mut self.state_right {
            state.reset();
        }
        self.denormal_flush_count = 0;
    }

    pub fn process_sample_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_input(left, &mut self.denormal_flush_count);
        let in_r = sanitize_input(right, &mut self.denormal_flush_count);

        let mut proc_l = in_l;
        let mut proc_r = in_r;

        for idx in 0..self.active_stage_count {
            let coeffs = self.stages[idx];
            proc_l = self.state_left[idx].process(proc_l, coeffs, &mut self.denormal_flush_count);
            proc_r = self.state_right[idx].process(proc_r, coeffs, &mut self.denormal_flush_count);
        }

        if self.config.listen_removed_hum {
            (in_l - proc_l, in_r - proc_r)
        } else {
            (proc_l, proc_r)
        }
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_sample_f64(f64::from(left), f64::from(right));
        (out_l as f32, out_r as f32)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), HumEliminatorError> {
        if left.len() != right.len() {
            return Err(HumEliminatorError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_stereo_block_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), HumEliminatorError> {
        if left.len() != right.len() {
            return Err(HumEliminatorError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_f64(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    fn rebuild_coefficients(&mut self) {
        self.harmonic_enabled = [false; MAX_HARMONICS];
        self.harmonic_freqs = [0.0; MAX_HARMONICS];
        self.stages = [BiquadCoeffs::bypass(); MAX_STAGES_PER_CHANNEL];

        let max_freq = self.config.sample_rate * NYQUIST_RATIO_LIMIT;
        let passes = self.config.slope.passes_per_harmonic();
        let mut stage_idx = 0usize;
        let mut active_harmonics = 0usize;

        for idx in 0..self.config.harmonic_count {
            let order = idx + 1;
            let odd_ok = match self.config.harmonic_mode {
                HarmonicMode::All => true,
                HarmonicMode::OddOnly => order % 2 == 1,
            };
            if !odd_ok {
                continue;
            }
            let freq = self.config.fundamental_hz * (order as f64);
            if freq >= max_freq {
                continue;
            }
            self.harmonic_enabled[idx] = true;
            self.harmonic_freqs[idx] = freq;
            active_harmonics += 1;

            let coeffs = BiquadCoeffs::design_notch(
                freq,
                self.config.sample_rate,
                self.config.q,
                self.config.depth,
            );
            for _ in 0..passes {
                if stage_idx < MAX_STAGES_PER_CHANNEL {
                    self.stages[stage_idx] = coeffs;
                    stage_idx += 1;
                }
            }
        }

        self.active_harmonic_count = active_harmonics;
        self.active_stage_count = stage_idx;
    }
}

fn sanitize_input(value: f64, flush_count: &mut u64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
        *flush_count = flush_count.saturating_add(1);
        0.0
    } else {
        value
    }
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut k = angle / HALF_PI_F64;
    let q = if k >= 0.0 {
        (k + 0.5) as i64
    } else {
        (k - 0.5) as i64
    };
    k = angle - (q as f64) * HALF_PI_F64;
    while k > PI_F64 {
        k -= TAU_F64;
    }
    while k < -PI_F64 {
        k += TAU_F64;
    }

    let s = sin_poly(k);
    let c = cos_poly(k);

    match q.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

fn sin_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = x;
    let mut sum = x;
    term *= -x2 / (2.0 * 3.0);
    sum += term;
    term *= -x2 / (4.0 * 5.0);
    sum += term;
    term *= -x2 / (6.0 * 7.0);
    sum += term;
    term *= -x2 / (8.0 * 9.0);
    sum += term;
    term *= -x2 / (10.0 * 11.0);
    sum += term;
    term *= -x2 / (12.0 * 13.0);
    sum += term;
    term *= -x2 / (14.0 * 15.0);
    sum += term;
    sum
}

fn cos_poly(x: f64) -> f64 {
    let x2 = x * x;
    let mut term = 1.0;
    let mut sum = 1.0;
    term *= -x2 / (1.0 * 2.0);
    sum += term;
    term *= -x2 / (3.0 * 4.0);
    sum += term;
    term *= -x2 / (5.0 * 6.0);
    sum += term;
    term *= -x2 / (7.0 * 8.0);
    sum += term;
    term *= -x2 / (9.0 * 10.0);
    sum += term;
    term *= -x2 / (11.0 * 12.0);
    sum += term;
    term *= -x2 / (13.0 * 14.0);
    sum += term;
    sum
}

fn pow10_neg_f64(exponent: f64) -> f64 {
    exp_f64(-exponent * LN10_F64)
}

fn exp_f64(x: f64) -> f64 {
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return f64::INFINITY;
    }
    let mut n = 0usize;
    let mut scaled = x;
    while scaled.abs() > 0.25 && n < 20 {
        scaled *= 0.5;
        n += 1;
    }
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1.0;
    while i <= 18.0 {
        term *= scaled / i;
        sum += term;
        i += 1.0;
    }
    for _ in 0..n {
        sum *= sum;
    }
    sum
}

#[cfg(test)]
mod tests;
