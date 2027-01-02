#![cfg_attr(not(test), no_std)]

use core::fmt;

const SQRT_HALF: f64 = 0.707_106_781_186_547_6;
const SQRT_TWO: f64 = 1.414_213_562_373_095_1;
const PI: f64 = core::f64::consts::PI;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 20.0;
const MAX_CUTOFF_HZ: f64 = 300.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_CUTOFF_HZ: f64 = 120.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const LN_10_OVER_20: f64 = 0.115_129_254_649_702_29;

fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn sanitize_sample(sample: f64, sanitized_count: &mut u64) -> f64 {
    if sample.is_finite() {
        sample
    } else {
        *sanitized_count = sanitized_count.saturating_add(1);
        0.0
    }
}

fn tan_small_f64(angle: f64) -> f64 {
    let x = angle.clamp(-1.5, 1.5);
    let x2 = x * x;
    let sin_x = x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0))));
    let cos_x = 1.0 - x2 / 2.0 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0)));
    if abs_f64(cos_x) < 1.0e-12 {
        if x >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        sin_x / cos_x
    }
}

fn exp_f64(value: f64) -> f64 {
    let clamped = value.clamp(-50.0, 50.0);
    let k = (clamped * core::f64::consts::LOG2_E) as i64;
    let r = clamped - (k as f64) * core::f64::consts::LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let scale = f64::from_bits(((k + 1023) as u64) << 52);
    sum * scale
}

fn db_to_linear(db: f64) -> f64 {
    exp_f64(db * LN_10_OVER_20)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EllipticalSlope {
    Db6,
    Db12,
    Db24,
}

impl EllipticalSlope {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Db6 => "6 dB/倍频程（一阶椭圆）",
            Self::Db12 => "12 dB/倍频程（二阶巴特沃斯）",
            Self::Db24 => "24 dB/倍频程（四阶级联林克维茨-赖利）",
        }
    }

    pub fn order(self) -> usize {
        match self {
            Self::Db6 => 1,
            Self::Db12 => 2,
            Self::Db24 => 4,
        }
    }

    pub fn db_per_octave(self) -> f64 {
        match self {
            Self::Db6 => 6.0,
            Self::Db12 => 12.0,
            Self::Db24 => 24.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MonitorMode {
    Normal,
    BassMonoOnly,
    RemovedSideOnly,
}

impl MonitorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常母带输出",
            Self::BassMonoOnly => "低频单声道独听",
            Self::RemovedSideOnly => "已收敛低频侧声道独听",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EllipticalError {
    InvalidSampleRate,
    InvalidCutoffHz,
    InvalidTrimDb,
    MismatchedBufferLength,
    NonFiniteInput,
}

impl EllipticalError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为 8000 至 384000 Hz 之间的有限值",
            Self::InvalidCutoffHz => "椭圆滤波器截止频率无效，必须为 20 至 300 Hz 之间的有限值",
            Self::InvalidTrimDb => "增益微调参数无效，必须为 -24 至 24 dB 之间的有限值",
            Self::MismatchedBufferLength => "左右声道缓冲区长度不一致",
            Self::NonFiniteInput => "检测到非有限音频输入样本（NaN 或 Inf）",
        }
    }
}

impl fmt::Display for EllipticalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipticalConfig {
    pub sample_rate_hz: f64,
    pub cutoff_hz: f64,
    pub slope: EllipticalSlope,
    pub mid_phase_match: bool,
    pub monitor_mode: MonitorMode,
    pub bypass: bool,
    pub mid_trim_db: f64,
    pub side_trim_db: f64,
    pub sanitize_non_finite: bool,
}

impl Default for EllipticalConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            slope: EllipticalSlope::Db12,
            mid_phase_match: true,
            monitor_mode: MonitorMode::Normal,
            bypass: false,
            mid_trim_db: 0.0,
            side_trim_db: 0.0,
            sanitize_non_finite: true,
        }
    }
}

impl EllipticalConfig {
    pub fn validate(&self) -> Result<(), EllipticalError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(EllipticalError::InvalidSampleRate);
        }
        if !self.cutoff_hz.is_finite()
            || self.cutoff_hz < MIN_CUTOFF_HZ
            || self.cutoff_hz > MAX_CUTOFF_HZ
        {
            return Err(EllipticalError::InvalidCutoffHz);
        }
        if !self.mid_trim_db.is_finite()
            || self.mid_trim_db < MIN_TRIM_DB
            || self.mid_trim_db > MAX_TRIM_DB
        {
            return Err(EllipticalError::InvalidTrimDb);
        }
        if !self.side_trim_db.is_finite()
            || self.side_trim_db < MIN_TRIM_DB
            || self.side_trim_db > MAX_TRIM_DB
        {
            return Err(EllipticalError::InvalidTrimDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EllipticalTelemetry {
    pub processed_frames: u64,
    pub non_finite_sanitized: u64,
    pub peak_mid_linear: f64,
    pub peak_side_in_linear: f64,
    pub peak_side_out_linear: f64,
    pub peak_removed_side_linear: f64,
}

impl Default for EllipticalTelemetry {
    fn default() -> Self {
        Self {
            processed_frames: 0,
            non_finite_sanitized: 0,
            peak_mid_linear: 0.0,
            peak_side_in_linear: 0.0,
            peak_side_out_linear: 0.0,
            peak_removed_side_linear: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn first_order_highpass(k: f64) -> Self {
        let inv = 1.0 / (1.0 + k);
        Self {
            b0: inv,
            b1: -inv,
            b2: 0.0,
            a1: (k - 1.0) * inv,
            a2: 0.0,
        }
    }

    fn first_order_lowpass(k: f64) -> Self {
        let inv = 1.0 / (1.0 + k);
        Self {
            b0: k * inv,
            b1: k * inv,
            b2: 0.0,
            a1: (k - 1.0) * inv,
            a2: 0.0,
        }
    }

    fn first_order_allpass_high_aligned(k: f64) -> Self {
        let a1 = (k - 1.0) / (1.0 + k);
        Self {
            b0: -a1,
            b1: -1.0,
            b2: 0.0,
            a1,
            a2: 0.0,
        }
    }

    fn second_order_butterworth_highpass(k: f64) -> Self {
        let k2 = k * k;
        let q_term = SQRT_TWO * k;
        let inv = 1.0 / (1.0 + q_term + k2);
        Self {
            b0: inv,
            b1: -2.0 * inv,
            b2: inv,
            a1: 2.0 * (k2 - 1.0) * inv,
            a2: (1.0 - q_term + k2) * inv,
        }
    }

    fn second_order_butterworth_lowpass(k: f64) -> Self {
        let k2 = k * k;
        let q_term = SQRT_TWO * k;
        let inv = 1.0 / (1.0 + q_term + k2);
        Self {
            b0: k2 * inv,
            b1: 2.0 * k2 * inv,
            b2: k2 * inv,
            a1: 2.0 * (k2 - 1.0) * inv,
            a2: (1.0 - q_term + k2) * inv,
        }
    }

    fn second_order_butterworth_allpass(k: f64) -> Self {
        let k2 = k * k;
        let q_term = SQRT_TWO * k;
        let inv = 1.0 / (1.0 + q_term + k2);
        let a1 = 2.0 * (k2 - 1.0) * inv;
        let a2 = (1.0 - q_term + k2) * inv;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }
}

#[derive(Clone, Copy, Debug)]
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

    fn tick(&mut self, coeffs: BiquadCoeffs, input: f64) -> f64 {
        let output = coeffs.b0 * input + self.z1;
        let next_z1 = coeffs.b1 * input - coeffs.a1 * output + self.z2;
        let next_z2 = coeffs.b2 * input - coeffs.a2 * output;
        self.z1 = if next_z1.is_finite() { next_z1 } else { 0.0 };
        self.z2 = if next_z2.is_finite() { next_z2 } else { 0.0 };
        if output.is_finite() { output } else { 0.0 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EllipticalBassMonoDsp {
    config: EllipticalConfig,
    telemetry: EllipticalTelemetry,
    mid_gain: f64,
    side_gain: f64,
    hp_coeffs: BiquadCoeffs,
    lp_coeffs: BiquadCoeffs,
    ap_coeffs: BiquadCoeffs,
    stages: usize,
    side_hp_states: [BiquadState; 2],
    side_lp_states: [BiquadState; 2],
    mid_ap_states: [BiquadState; 2],
    mid_lp_states: [BiquadState; 2],
}

impl EllipticalBassMonoDsp {
    pub fn new(config: EllipticalConfig) -> Result<Self, EllipticalError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            telemetry: EllipticalTelemetry::default(),
            mid_gain: db_to_linear(config.mid_trim_db),
            side_gain: db_to_linear(config.side_trim_db),
            hp_coeffs: BiquadCoeffs::identity(),
            lp_coeffs: BiquadCoeffs::identity(),
            ap_coeffs: BiquadCoeffs::identity(),
            stages: 1,
            side_hp_states: [BiquadState::zero(), BiquadState::zero()],
            side_lp_states: [BiquadState::zero(), BiquadState::zero()],
            mid_ap_states: [BiquadState::zero(), BiquadState::zero()],
            mid_lp_states: [BiquadState::zero(), BiquadState::zero()],
        };
        dsp.recompute_coefficients();
        Ok(dsp)
    }

    pub fn config(&self) -> &EllipticalConfig {
        &self.config
    }

    pub fn telemetry(&self) -> &EllipticalTelemetry {
        &self.telemetry
    }

    pub fn reset(&mut self) {
        for state in &mut self.side_hp_states {
            state.reset();
        }
        for state in &mut self.side_lp_states {
            state.reset();
        }
        for state in &mut self.mid_ap_states {
            state.reset();
        }
        for state in &mut self.mid_lp_states {
            state.reset();
        }
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = EllipticalTelemetry::default();
    }

    pub fn set_config(&mut self, config: EllipticalConfig) -> Result<(), EllipticalError> {
        config.validate()?;
        self.config = config;
        self.mid_gain = db_to_linear(config.mid_trim_db);
        self.side_gain = db_to_linear(config.side_trim_db);
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), EllipticalError> {
        let mut next = self.config;
        next.cutoff_hz = cutoff_hz;
        next.validate()?;
        self.config = next;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn set_slope(&mut self, slope: EllipticalSlope) {
        if self.config.slope != slope {
            self.config.slope = slope;
            self.recompute_coefficients();
            self.reset();
        }
    }

    pub fn set_mid_phase_match(&mut self, enabled: bool) {
        self.config.mid_phase_match = enabled;
    }

    pub fn set_monitor_mode(&mut self, mode: MonitorMode) {
        self.config.monitor_mode = mode;
    }

    pub fn set_bass_mono_listen(&mut self, enabled: bool) {
        self.config.monitor_mode = if enabled {
            MonitorMode::BassMonoOnly
        } else {
            MonitorMode::Normal
        };
    }

    pub fn set_bypass(&mut self, bypass: bool) {
        self.config.bypass = bypass;
    }

    pub fn set_mid_trim_db(&mut self, db: f64) -> Result<(), EllipticalError> {
        let mut next = self.config;
        next.mid_trim_db = db;
        next.validate()?;
        self.config.mid_trim_db = db;
        self.mid_gain = db_to_linear(db);
        Ok(())
    }

    pub fn set_side_trim_db(&mut self, db: f64) -> Result<(), EllipticalError> {
        let mut next = self.config;
        next.side_trim_db = db;
        next.validate()?;
        self.config.side_trim_db = db;
        self.side_gain = db_to_linear(db);
        Ok(())
    }

    pub fn encode_ms(left: f64, right: f64) -> (f64, f64) {
        let mid = (left + right) * SQRT_HALF;
        let side = (left - right) * SQRT_HALF;
        (mid, side)
    }

    pub fn decode_ms(mid: f64, side: f64) -> (f64, f64) {
        let left = (mid + side) * SQRT_HALF;
        let right = (mid - side) * SQRT_HALF;
        (left, right)
    }

    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let mut sanitized = self.telemetry.non_finite_sanitized;
        let safe_l = sanitize_sample(left, &mut sanitized);
        let safe_r = sanitize_sample(right, &mut sanitized);
        self.telemetry.non_finite_sanitized = sanitized;
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        if self.config.bypass {
            return (safe_l, safe_r);
        }

        let (mid_in, side_in) = Self::encode_ms(safe_l, safe_r);

        let mut mid_ap = mid_in;
        let mut side_hp = side_in;
        let mut side_lp = side_in;
        let mut mid_lp = mid_in;

        let mut stage = 0;
        while stage < self.stages {
            mid_ap = self.mid_ap_states[stage].tick(self.ap_coeffs, mid_ap);
            side_hp = self.side_hp_states[stage].tick(self.hp_coeffs, side_hp);
            side_lp = self.side_lp_states[stage].tick(self.lp_coeffs, side_lp);
            mid_lp = self.mid_lp_states[stage].tick(self.lp_coeffs, mid_lp);
            stage += 1;
        }

        let mid_proc = if self.config.mid_phase_match {
            mid_ap
        } else {
            mid_in
        } * self.mid_gain;
        let side_proc = side_hp * self.side_gain;
        let removed_side = side_lp * self.side_gain;
        let bass_mono = mid_lp * self.mid_gain;

        self.telemetry.peak_mid_linear = max_f64(self.telemetry.peak_mid_linear, abs_f64(mid_proc));
        self.telemetry.peak_side_in_linear =
            max_f64(self.telemetry.peak_side_in_linear, abs_f64(side_in));
        self.telemetry.peak_side_out_linear =
            max_f64(self.telemetry.peak_side_out_linear, abs_f64(side_proc));
        self.telemetry.peak_removed_side_linear = max_f64(
            self.telemetry.peak_removed_side_linear,
            abs_f64(removed_side),
        );

        let (out_l, out_r) = match self.config.monitor_mode {
            MonitorMode::Normal => Self::decode_ms(mid_proc, side_proc),
            MonitorMode::BassMonoOnly => Self::decode_ms(bass_mono, 0.0),
            MonitorMode::RemovedSideOnly => Self::decode_ms(0.0, removed_side),
        };

        let final_l = if out_l.is_finite() { out_l } else { 0.0 };
        let final_r = if out_r.is_finite() { out_r } else { 0.0 };
        (final_l, final_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), EllipticalError> {
        if left.len() != right.len() {
            return Err(EllipticalError::MismatchedBufferLength);
        }
        if !self.config.sanitize_non_finite {
            let mut idx = 0;
            while idx < left.len() {
                if !left[idx].is_finite() || !right[idx].is_finite() {
                    return Err(EllipticalError::NonFiniteInput);
                }
                idx += 1;
            }
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), EllipticalError> {
        if left.len() != right.len() {
            return Err(EllipticalError::MismatchedBufferLength);
        }
        if !self.config.sanitize_non_finite {
            let mut idx = 0;
            while idx < left.len() {
                if !left[idx].is_finite() || !right[idx].is_finite() {
                    return Err(EllipticalError::NonFiniteInput);
                }
                idx += 1;
            }
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx] as f64, right[idx] as f64);
            left[idx] = out_l as f32;
            right[idx] = out_r as f32;
            idx += 1;
        }
        Ok(())
    }

    fn recompute_coefficients(&mut self) {
        let nyquist = self.config.sample_rate_hz * 0.5;
        let clamped_fc = self.config.cutoff_hz.clamp(MIN_CUTOFF_HZ, nyquist * 0.45);
        let k = tan_small_f64(PI * clamped_fc / self.config.sample_rate_hz);
        match self.config.slope {
            EllipticalSlope::Db6 => {
                self.stages = 1;
                self.hp_coeffs = BiquadCoeffs::first_order_highpass(k);
                self.lp_coeffs = BiquadCoeffs::first_order_lowpass(k);
                self.ap_coeffs = BiquadCoeffs::first_order_allpass_high_aligned(k);
            }
            EllipticalSlope::Db12 => {
                self.stages = 1;
                self.hp_coeffs = BiquadCoeffs::second_order_butterworth_highpass(k);
                self.lp_coeffs = BiquadCoeffs::second_order_butterworth_lowpass(k);
                self.ap_coeffs = BiquadCoeffs::second_order_butterworth_allpass(k);
            }
            EllipticalSlope::Db24 => {
                self.stages = 2;
                self.hp_coeffs = BiquadCoeffs::second_order_butterworth_highpass(k);
                self.lp_coeffs = BiquadCoeffs::second_order_butterworth_lowpass(k);
                self.ap_coeffs = BiquadCoeffs::second_order_butterworth_allpass(k);
            }
        }
    }
}

#[cfg(test)]
mod tests;
