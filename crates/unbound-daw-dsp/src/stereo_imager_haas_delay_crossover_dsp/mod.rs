#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, PI, SQRT_2};
use core::fmt;

#[cfg(test)]
mod tests;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 192_000.0;
const MIN_CROSSOVER_HZ: f32 = 20.0;
const MAX_NYQUIST_RATIO: f32 = 0.45;
const MIN_CROSSOVER_SEPARATION_RATIO: f32 = 1.25;
const MIN_BASS_MONO_HZ: f32 = 20.0;
const MAX_BASS_MONO_HZ: f32 = 500.0;
const MIN_WIDTH: f32 = 0.0;
const MAX_WIDTH: f32 = 2.0;
const MIN_HAAS_DELAY_MS: f32 = 0.0;
const MAX_HAAS_DELAY_MS: f32 = 30.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 500.0;
const MIN_METER_WINDOW_MS: f32 = 5.0;
const MAX_METER_WINDOW_MS: f32 = 2_000.0;
const MAX_HAAS_BUFFER_LEN: usize = 8_192;
const MAX_HAAS_BUFFER_MASK: usize = MAX_HAAS_BUFFER_LEN - 1;
const DENORMAL_FLOOR_F32: f32 = 1.0e-24;
const DENORMAL_FLOOR_F64: f64 = 1.0e-30;
const SILENCE_ENERGY_FLOOR: f64 = 1.0e-18;
const BUTTERWORTH_Q: f64 = SQRT_2 * 0.5;
const PHASE_TRIM_REFERENCE_HZ: f64 = 1_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoImagerError {
    InvalidSampleRate,
    InvalidCrossoverFrequency,
    InvalidBassMonoCutoff,
    InvalidBandWidth,
    InvalidHaasDelayMs,
    InvalidPhaseTrimRadians,
    InvalidSmoothingMs,
    InvalidMeterWindowMs,
    InvalidBufferLength,
    NonFiniteAudioInput,
}

impl StereoImagerError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限数值且位于允许范围内",
            Self::InvalidCrossoverFrequency => {
                "分频点频率无效，低中与中高分频必须递增分离且低于奈奎斯特上限"
            }
            Self::InvalidBassMonoCutoff => "低频单声道截止频率无效，必须为有限数值且位于允许范围内",
            Self::InvalidBandWidth => "频段立体声宽度参数无效，必须为有限数值且位于允许范围内",
            Self::InvalidHaasDelayMs => "哈斯延迟时间无效，必须为有限数值且位于零至三十毫秒内",
            Self::InvalidPhaseTrimRadians => {
                "立体声相移校正角无效，必须为有限数值且位于正负圆周率弧度内"
            }
            Self::InvalidSmoothingMs => "参数平滑时间无效，必须为有限数值且位于允许范围内",
            Self::InvalidMeterWindowMs => "相位相关测量窗口无效，必须为有限数值且位于允许范围内",
            Self::InvalidBufferLength => "音频缓冲区长度无效或左右声道长度不一致",
            Self::NonFiniteAudioInput => "音频输入包含非有限浮点数值",
        }
    }
}

impl fmt::Display for StereoImagerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaasTargetChannel {
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FractionalDelayMode {
    Linear,
    Allpass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseCompatibilityStatus {
    Silent,
    Safe,
    Caution,
    PhaseCancellation,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThreeBandSplit {
    pub low: f32,
    pub mid: f32,
    pub high: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoPhaseAuditSnapshot {
    pub pearson_correlation: f32,
    pub mono_fold_energy_ratio: f32,
    pub left_rms: f32,
    pub right_rms: f32,
    pub mid_rms: f32,
    pub side_rms: f32,
    pub non_finite_input_count: u64,
    pub compatibility: PhaseCompatibilityStatus,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoImagerConfig {
    pub sample_rate_hz: f32,
    pub low_mid_crossover_hz: f32,
    pub mid_high_crossover_hz: f32,
    pub low_width: f32,
    pub mid_width: f32,
    pub high_width: f32,
    pub master_width: f32,
    pub bass_mono_enabled: bool,
    pub bass_mono_cutoff_hz: f32,
    pub bass_mono_amount: f32,
    pub haas_target: HaasTargetChannel,
    pub haas_delay_ms: f32,
    pub haas_delay_mode: FractionalDelayMode,
    pub phase_trim_radians: f32,
    pub smoothing_ms: f32,
    pub meter_window_ms: f32,
}

impl StereoImagerConfig {
    pub fn min_sample_rate_hz() -> f32 {
        MIN_SAMPLE_RATE_HZ
    }

    pub fn max_sample_rate_hz() -> f32 {
        MAX_SAMPLE_RATE_HZ
    }

    pub fn max_haas_delay_ms() -> f32 {
        MAX_HAAS_DELAY_MS
    }

    pub fn max_haas_buffer_len() -> usize {
        MAX_HAAS_BUFFER_LEN
    }

    pub fn validate(&self) -> Result<(), StereoImagerError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(StereoImagerError::InvalidSampleRate);
        }

        let max_freq = self.sample_rate_hz * MAX_NYQUIST_RATIO;
        if !self.low_mid_crossover_hz.is_finite()
            || !self.mid_high_crossover_hz.is_finite()
            || self.low_mid_crossover_hz < MIN_CROSSOVER_HZ
            || self.mid_high_crossover_hz > max_freq
            || self.mid_high_crossover_hz
                < self.low_mid_crossover_hz * MIN_CROSSOVER_SEPARATION_RATIO
        {
            return Err(StereoImagerError::InvalidCrossoverFrequency);
        }

        let bass_limit = if max_freq < MAX_BASS_MONO_HZ {
            max_freq
        } else {
            MAX_BASS_MONO_HZ
        };
        if !self.bass_mono_cutoff_hz.is_finite()
            || self.bass_mono_cutoff_hz < MIN_BASS_MONO_HZ
            || self.bass_mono_cutoff_hz > bass_limit
            || !self.bass_mono_amount.is_finite()
            || self.bass_mono_amount < 0.0
            || self.bass_mono_amount > 1.0
        {
            return Err(StereoImagerError::InvalidBassMonoCutoff);
        }

        for width in [
            self.low_width,
            self.mid_width,
            self.high_width,
            self.master_width,
        ] {
            if !width.is_finite() || !(MIN_WIDTH..=MAX_WIDTH).contains(&width) {
                return Err(StereoImagerError::InvalidBandWidth);
            }
        }

        if !self.haas_delay_ms.is_finite()
            || !(MIN_HAAS_DELAY_MS..=MAX_HAAS_DELAY_MS).contains(&self.haas_delay_ms)
        {
            return Err(StereoImagerError::InvalidHaasDelayMs);
        }

        let max_rad = PI as f32;
        if !self.phase_trim_radians.is_finite()
            || self.phase_trim_radians < -max_rad
            || self.phase_trim_radians > max_rad
        {
            return Err(StereoImagerError::InvalidPhaseTrimRadians);
        }

        if !self.smoothing_ms.is_finite()
            || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&self.smoothing_ms)
        {
            return Err(StereoImagerError::InvalidSmoothingMs);
        }

        if !self.meter_window_ms.is_finite()
            || !(MIN_METER_WINDOW_MS..=MAX_METER_WINDOW_MS).contains(&self.meter_window_ms)
        {
            return Err(StereoImagerError::InvalidMeterWindowMs);
        }

        Ok(())
    }
}

impl Default for StereoImagerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            low_mid_crossover_hz: 200.0,
            mid_high_crossover_hz: 2_500.0,
            low_width: 1.0,
            mid_width: 1.0,
            high_width: 1.0,
            master_width: 1.0,
            bass_mono_enabled: true,
            bass_mono_cutoff_hz: 120.0,
            bass_mono_amount: 1.0,
            haas_target: HaasTargetChannel::Right,
            haas_delay_ms: 0.0,
            haas_delay_mode: FractionalDelayMode::Allpass,
            phase_trim_radians: 0.0,
            smoothing_ms: 10.0,
            meter_window_ms: 100.0,
        }
    }
}

#[inline]
fn sanitize_sample_f32(value: f32) -> (f32, bool) {
    if !value.is_finite() {
        return (0.0, true);
    }
    if value.abs() < DENORMAL_FLOOR_F32 {
        return (0.0, false);
    }
    (value, false)
}

#[inline]
fn sanitize_state_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR_F64 {
        0.0
    } else {
        value
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut scaled = x;
    let mut scale_factor = 1.0;
    while scaled >= 4.0 {
        scaled *= 0.25;
        scale_factor *= 2.0;
    }
    while scaled < 0.25 {
        scaled *= 4.0;
        scale_factor *= 0.5;
    }
    let mut estimate = 0.5 * (scaled + 1.0);
    let mut iter = 0_u8;
    while iter < 12 {
        estimate = 0.5 * (estimate + scaled / estimate);
        iter += 1;
    }
    estimate * scale_factor
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    if !angle.is_finite() {
        return (0.0, 1.0);
    }
    let two_pi = 2.0 * PI;
    let half_pi = 0.5 * PI;
    let mut wrapped = angle % two_pi;
    if wrapped > PI {
        wrapped -= two_pi;
    } else if wrapped < -PI {
        wrapped += two_pi;
    }

    let mut quadrant = 0_i32;
    let mut r = wrapped;
    if r > half_pi {
        r -= PI;
        quadrant = 2;
    } else if r < -half_pi {
        r += PI;
        quadrant = 2;
    }

    let mut swap = false;
    let mut neg_sin = false;
    let mut neg_cos = false;

    if quadrant == 2 {
        neg_sin = true;
        neg_cos = true;
    }

    if r > 0.25 * PI {
        r = half_pi - r;
        swap = true;
    } else if r < -0.25 * PI {
        r = -half_pi - r;
        swap = true;
        neg_sin = !neg_sin;
        neg_cos = !neg_cos;
    }

    let r2 = r * r;
    let sin_poly = r
        * (1.0
            - r2 / 6.0
                * (1.0 - r2 / 20.0 * (1.0 - r2 / 42.0 * (1.0 - r2 / 72.0 * (1.0 - r2 / 110.0)))));
    let cos_poly = 1.0
        - r2 * 0.5 * (1.0 - r2 / 12.0 * (1.0 - r2 / 30.0 * (1.0 - r2 / 56.0 * (1.0 - r2 / 90.0))));

    let (mut s, mut c) = if swap {
        (cos_poly, sin_poly)
    } else {
        (sin_poly, cos_poly)
    };
    if neg_sin {
        s = -s;
    }
    if neg_cos {
        c = -c;
    }
    (s, c)
}

fn tan_f64(angle: f64) -> f64 {
    let (s, c) = sin_cos_f64(angle);
    if c.abs() < 1.0e-12 {
        if s >= 0.0 { 1.0e12 } else { -1.0e12 }
    } else {
        s / c
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -700.0 {
        return 0.0;
    }
    if x > 700.0 {
        return 1.0e300;
    }
    let k_float = x / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i32
    } else {
        (k_float - 0.5) as i32
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1_u32;
    while idx <= 16 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }
    if k >= 0 {
        let mut factor = 1.0;
        let mut step = 0_i32;
        while step < k {
            factor *= 2.0;
            step += 1;
        }
        sum * factor
    } else {
        let mut factor = 1.0;
        let mut step = 0_i32;
        while step < -k {
            factor *= 0.5;
            step += 1;
        }
        sum * factor
    }
}

fn smoothing_alpha(time_ms: f32, sample_rate_hz: f32) -> f64 {
    if time_ms <= 0.0 {
        return 1.0;
    }
    let samples = (time_ms as f64) * 0.001 * (sample_rate_hz as f64);
    if samples <= 1.0 {
        return 1.0;
    }
    1.0 - exp_f64(-1.0 / samples)
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    alpha: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, alpha: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            alpha,
        }
    }

    fn set_alpha(&mut self, alpha: f64) {
        self.alpha = alpha;
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn reset(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    #[inline]
    fn next(&mut self) -> f64 {
        self.current = sanitize_state_f64(self.current + self.alpha * (self.target - self.current));
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadSection {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadSection {
    fn butterworth_lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_minus_cos = 1.0 - cos_w;
        Self {
            b0: (one_minus_cos * 0.5) * inv_a0,
            b1: one_minus_cos * inv_a0,
            b2: (one_minus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let one_plus_cos = 1.0 + cos_w;
        Self {
            b0: (one_plus_cos * 0.5) * inv_a0,
            b1: (-one_plus_cos) * inv_a0,
            b2: (one_plus_cos * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn butterworth_allpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * BUTTERWORTH_Q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coefficients_from(&mut self, other: &Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.z1;
        self.z1 = sanitize_state_f64(self.b1 * input - self.a1 * output + self.z2);
        self.z2 = sanitize_state_f64(self.b2 * input - self.a2 * output);
        sanitize_state_f64(output)
    }
}

#[derive(Debug, Clone, Copy)]
struct LinkwitzRileyFourthOrderPair {
    lp_stage_1: BiquadSection,
    lp_stage_2: BiquadSection,
    hp_stage_1: BiquadSection,
    hp_stage_2: BiquadSection,
}

impl LinkwitzRileyFourthOrderPair {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let lp = BiquadSection::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        let hp = BiquadSection::butterworth_highpass(cutoff_hz, sample_rate_hz);
        Self {
            lp_stage_1: lp,
            lp_stage_2: lp,
            hp_stage_1: hp,
            hp_stage_2: hp,
        }
    }

    fn update(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let lp = BiquadSection::butterworth_lowpass(cutoff_hz, sample_rate_hz);
        let hp = BiquadSection::butterworth_highpass(cutoff_hz, sample_rate_hz);
        self.lp_stage_1.set_coefficients_from(&lp);
        self.lp_stage_2.set_coefficients_from(&lp);
        self.hp_stage_1.set_coefficients_from(&hp);
        self.hp_stage_2.set_coefficients_from(&hp);
    }

    fn reset(&mut self) {
        self.lp_stage_1.reset();
        self.lp_stage_2.reset();
        self.hp_stage_1.reset();
        self.hp_stage_2.reset();
    }

    #[inline]
    fn split(&mut self, input: f64) -> (f64, f64) {
        let lp = self.lp_stage_2.process(self.lp_stage_1.process(input));
        let hp = self.hp_stage_2.process(self.hp_stage_1.process(input));
        (lp, hp)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LinkwitzRileyThreeBandCrossover {
    low_mid_pair: LinkwitzRileyFourthOrderPair,
    mid_high_pair: LinkwitzRileyFourthOrderPair,
    low_phase_align: BiquadSection,
}

impl LinkwitzRileyThreeBandCrossover {
    pub fn new(
        sample_rate_hz: f32,
        low_mid_hz: f32,
        mid_high_hz: f32,
    ) -> Result<Self, StereoImagerError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(StereoImagerError::InvalidSampleRate);
        }
        let max_freq = sample_rate_hz * MAX_NYQUIST_RATIO;
        if !low_mid_hz.is_finite()
            || !mid_high_hz.is_finite()
            || low_mid_hz < MIN_CROSSOVER_HZ
            || mid_high_hz > max_freq
            || mid_high_hz < low_mid_hz * MIN_CROSSOVER_SEPARATION_RATIO
        {
            return Err(StereoImagerError::InvalidCrossoverFrequency);
        }
        let sr = sample_rate_hz as f64;
        let f1 = low_mid_hz as f64;
        let f2 = mid_high_hz as f64;
        Ok(Self {
            low_mid_pair: LinkwitzRileyFourthOrderPair::new(f1, sr),
            mid_high_pair: LinkwitzRileyFourthOrderPair::new(f2, sr),
            low_phase_align: BiquadSection::butterworth_allpass(f2, sr),
        })
    }

    pub fn update_frequencies(
        &mut self,
        sample_rate_hz: f32,
        low_mid_hz: f32,
        mid_high_hz: f32,
    ) -> Result<(), StereoImagerError> {
        if !sample_rate_hz.is_finite()
            || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
        {
            return Err(StereoImagerError::InvalidSampleRate);
        }
        let max_freq = sample_rate_hz * MAX_NYQUIST_RATIO;
        if !low_mid_hz.is_finite()
            || !mid_high_hz.is_finite()
            || low_mid_hz < MIN_CROSSOVER_HZ
            || mid_high_hz > max_freq
            || mid_high_hz < low_mid_hz * MIN_CROSSOVER_SEPARATION_RATIO
        {
            return Err(StereoImagerError::InvalidCrossoverFrequency);
        }
        let sr = sample_rate_hz as f64;
        let f1 = low_mid_hz as f64;
        let f2 = mid_high_hz as f64;
        self.low_mid_pair.update(f1, sr);
        self.mid_high_pair.update(f2, sr);
        let align = BiquadSection::butterworth_allpass(f2, sr);
        self.low_phase_align.set_coefficients_from(&align);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.low_mid_pair.reset();
        self.mid_high_pair.reset();
        self.low_phase_align.reset();
    }

    #[inline]
    pub fn split(&mut self, input: f32) -> ThreeBandSplit {
        let (clean, _) = sanitize_sample_f32(input);
        let (low_raw, mid_high_sum) = self.low_mid_pair.split(clean as f64);
        let (mid, high) = self.mid_high_pair.split(mid_high_sum);
        let low = self.low_phase_align.process(low_raw);
        ThreeBandSplit {
            low: low as f32,
            mid: mid as f32,
            high: high as f32,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct FirstOrderAllpass {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl FirstOrderAllpass {
    fn new() -> Self {
        Self {
            coeff: 0.0,
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn set_target_phase_at_ref(&mut self, target_phase_rad: f64, sample_rate_hz: f64) {
        let clamped_ref = if PHASE_TRIM_REFERENCE_HZ > sample_rate_hz * 0.25 {
            sample_rate_hz * 0.25
        } else {
            PHASE_TRIM_REFERENCE_HZ
        };
        let omega = 2.0 * PI * clamped_ref / sample_rate_hz;
        let half_omega = 0.5 * omega;
        let clamped_phase = target_phase_rad.clamp(0.05, PI - 0.05);
        let half_phase = 0.5 * clamped_phase;
        let t_w = tan_f64(half_omega);
        let t_p = tan_f64(half_phase);
        let denom = t_w + t_p;
        let raw_a = if denom.abs() < 1.0e-9 {
            0.0
        } else {
            (t_w - t_p) / denom
        };
        self.coeff = raw_a.clamp(-0.98, 0.98);
    }

    #[inline]
    fn process_with_coeff(&mut self, input: f64, coeff: f64) -> f64 {
        let output = sanitize_state_f64(coeff * input + self.prev_in - coeff * self.prev_out);
        self.prev_in = sanitize_state_f64(input);
        self.prev_out = output;
        output
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        self.process_with_coeff(input, self.coeff)
    }
}

#[derive(Debug, Clone)]
struct HaasDelayLine {
    buffer: [f32; MAX_HAAS_BUFFER_LEN],
    write_index: usize,
    allpass_state: FirstOrderAllpass,
}

impl HaasDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_HAAS_BUFFER_LEN],
            write_index: 0,
            allpass_state: FirstOrderAllpass::new(),
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
        self.allpass_state.reset();
    }

    #[inline]
    fn process(&mut self, input: f32, delay_samples: f64, mode: FractionalDelayMode) -> f32 {
        self.buffer[self.write_index] = input;
        let max_delay = (MAX_HAAS_BUFFER_LEN - 4) as f64;
        let clamped = delay_samples.clamp(0.0, max_delay);

        let output = if clamped < 1.0e-6 {
            self.allpass_state.reset();
            input as f64
        } else {
            match mode {
                FractionalDelayMode::Linear => {
                    let integer = clamped as usize;
                    let frac = clamped - (integer as f64);
                    let idx_a = self.write_index.wrapping_sub(integer) & MAX_HAAS_BUFFER_MASK;
                    let idx_b = self.write_index.wrapping_sub(integer + 1) & MAX_HAAS_BUFFER_MASK;
                    let a = self.buffer[idx_a] as f64;
                    let b = self.buffer[idx_b] as f64;
                    a + frac * (b - a)
                }
                FractionalDelayMode::Allpass => {
                    if clamped < 0.5 {
                        let idx_a = self.write_index & MAX_HAAS_BUFFER_MASK;
                        let idx_b = self.write_index.wrapping_sub(1) & MAX_HAAS_BUFFER_MASK;
                        let a = self.buffer[idx_a] as f64;
                        let b = self.buffer[idx_b] as f64;
                        a + clamped * (b - a)
                    } else {
                        let shifted = clamped - 0.5;
                        let integer = shifted as usize;
                        let frac = clamped - (integer as f64);
                        let eta = ((1.0 - frac) / (1.0 + frac)).clamp(-0.98, 0.98);
                        let idx = self.write_index.wrapping_sub(integer) & MAX_HAAS_BUFFER_MASK;
                        let delayed = self.buffer[idx] as f64;
                        self.allpass_state.process_with_coeff(delayed, eta)
                    }
                }
            }
        };

        self.write_index = (self.write_index + 1) & MAX_HAAS_BUFFER_MASK;
        sanitize_state_f64(output) as f32
    }
}

#[derive(Debug, Clone, Copy)]
struct PhaseCorrelationMeter {
    alpha: f64,
    mean_l2: f64,
    mean_r2: f64,
    mean_lr: f64,
    mean_mid2: f64,
    mean_side2: f64,
    non_finite_input_count: u64,
}

impl PhaseCorrelationMeter {
    fn new(window_ms: f32, sample_rate_hz: f32) -> Self {
        Self {
            alpha: smoothing_alpha(window_ms, sample_rate_hz),
            mean_l2: 0.0,
            mean_r2: 0.0,
            mean_lr: 0.0,
            mean_mid2: 0.0,
            mean_side2: 0.0,
            non_finite_input_count: 0,
        }
    }

    fn update_window(&mut self, window_ms: f32, sample_rate_hz: f32) {
        self.alpha = smoothing_alpha(window_ms, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.mean_l2 = 0.0;
        self.mean_r2 = 0.0;
        self.mean_lr = 0.0;
        self.mean_mid2 = 0.0;
        self.mean_side2 = 0.0;
        self.non_finite_input_count = 0;
    }

    fn record_non_finite(&mut self, count: u64) {
        self.non_finite_input_count = self.non_finite_input_count.saturating_add(count);
    }

    #[inline]
    fn push(&mut self, left: f32, right: f32) {
        let l = left as f64;
        let r = right as f64;
        let mid = 0.5 * (l + r);
        let side = 0.5 * (l - r);
        let a = self.alpha;
        self.mean_l2 = sanitize_state_f64(self.mean_l2 + a * (l * l - self.mean_l2));
        self.mean_r2 = sanitize_state_f64(self.mean_r2 + a * (r * r - self.mean_r2));
        self.mean_lr = sanitize_state_f64(self.mean_lr + a * (l * r - self.mean_lr));
        self.mean_mid2 = sanitize_state_f64(self.mean_mid2 + a * (mid * mid - self.mean_mid2));
        self.mean_side2 = sanitize_state_f64(self.mean_side2 + a * (side * side - self.mean_side2));
    }

    fn snapshot(&self) -> StereoPhaseAuditSnapshot {
        let stereo_energy = 0.5 * (self.mean_l2 + self.mean_r2);
        let denom = sqrt_f64(self.mean_l2 * self.mean_r2);

        let pearson = if denom <= SILENCE_ENERGY_FLOOR {
            0.0
        } else {
            (self.mean_lr / denom).clamp(-1.0, 1.0)
        };

        let mono_fold_ratio = if stereo_energy <= SILENCE_ENERGY_FLOOR {
            1.0
        } else {
            (self.mean_mid2 / stereo_energy).clamp(0.0, 1.0)
        };

        let compatibility = if stereo_energy <= SILENCE_ENERGY_FLOOR {
            PhaseCompatibilityStatus::Silent
        } else if pearson < 0.0 {
            PhaseCompatibilityStatus::PhaseCancellation
        } else if pearson < 0.25 {
            PhaseCompatibilityStatus::Caution
        } else {
            PhaseCompatibilityStatus::Safe
        };

        StereoPhaseAuditSnapshot {
            pearson_correlation: pearson as f32,
            mono_fold_energy_ratio: mono_fold_ratio as f32,
            left_rms: sqrt_f64(self.mean_l2) as f32,
            right_rms: sqrt_f64(self.mean_r2) as f32,
            mid_rms: sqrt_f64(self.mean_mid2) as f32,
            side_rms: sqrt_f64(self.mean_side2) as f32,
            non_finite_input_count: self.non_finite_input_count,
            compatibility,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StereoImagerProcessor {
    config: StereoImagerConfig,
    crossover_left: LinkwitzRileyThreeBandCrossover,
    crossover_right: LinkwitzRileyThreeBandCrossover,
    bass_mono_left: LinkwitzRileyFourthOrderPair,
    bass_mono_right: LinkwitzRileyFourthOrderPair,
    low_width_smoother: OnePoleSmoother,
    mid_width_smoother: OnePoleSmoother,
    high_width_smoother: OnePoleSmoother,
    master_width_smoother: OnePoleSmoother,
    bass_mono_smoother: OnePoleSmoother,
    haas_delay_smoother: OnePoleSmoother,
    haas_delay_line: HaasDelayLine,
    phase_trim_left: FirstOrderAllpass,
    phase_trim_right: FirstOrderAllpass,
    phase_trim_active: bool,
    meter: PhaseCorrelationMeter,
}

impl StereoImagerProcessor {
    pub fn new(config: StereoImagerConfig) -> Result<Self, StereoImagerError> {
        config.validate()?;
        let crossover_left = LinkwitzRileyThreeBandCrossover::new(
            config.sample_rate_hz,
            config.low_mid_crossover_hz,
            config.mid_high_crossover_hz,
        )?;
        let crossover_right = LinkwitzRileyThreeBandCrossover::new(
            config.sample_rate_hz,
            config.low_mid_crossover_hz,
            config.mid_high_crossover_hz,
        )?;
        let sr = config.sample_rate_hz as f64;
        let bass_cutoff = config.bass_mono_cutoff_hz as f64;
        let bass_mono_left = LinkwitzRileyFourthOrderPair::new(bass_cutoff, sr);
        let bass_mono_right = LinkwitzRileyFourthOrderPair::new(bass_cutoff, sr);

        let alpha = smoothing_alpha(config.smoothing_ms, config.sample_rate_hz);
        let bass_target = if config.bass_mono_enabled {
            config.bass_mono_amount as f64
        } else {
            0.0
        };
        let haas_samples = (config.haas_delay_ms as f64) * 0.001 * sr;

        let mut phase_trim_left = FirstOrderAllpass::new();
        let mut phase_trim_right = FirstOrderAllpass::new();
        let phase_trim_active = (config.phase_trim_radians as f64).abs() >= 1.0e-7;
        if phase_trim_active {
            let half = 0.5 * (config.phase_trim_radians as f64);
            let center = 0.5 * PI;
            phase_trim_left.set_target_phase_at_ref(center - half, sr);
            phase_trim_right.set_target_phase_at_ref(center + half, sr);
        }

        let meter = PhaseCorrelationMeter::new(config.meter_window_ms, config.sample_rate_hz);

        Ok(Self {
            config,
            crossover_left,
            crossover_right,
            bass_mono_left,
            bass_mono_right,
            low_width_smoother: OnePoleSmoother::new(config.low_width as f64, alpha),
            mid_width_smoother: OnePoleSmoother::new(config.mid_width as f64, alpha),
            high_width_smoother: OnePoleSmoother::new(config.high_width as f64, alpha),
            master_width_smoother: OnePoleSmoother::new(config.master_width as f64, alpha),
            bass_mono_smoother: OnePoleSmoother::new(bass_target, alpha),
            haas_delay_smoother: OnePoleSmoother::new(haas_samples, alpha),
            haas_delay_line: HaasDelayLine::new(),
            phase_trim_left,
            phase_trim_right,
            phase_trim_active,
            meter,
        })
    }

    pub fn config(&self) -> &StereoImagerConfig {
        &self.config
    }

    pub fn effective_haas_delay_samples(&self) -> f32 {
        self.haas_delay_smoother.current as f32
    }

    pub fn update_config(&mut self, config: StereoImagerConfig) -> Result<(), StereoImagerError> {
        config.validate()?;
        let sr = config.sample_rate_hz as f64;
        self.crossover_left.update_frequencies(
            config.sample_rate_hz,
            config.low_mid_crossover_hz,
            config.mid_high_crossover_hz,
        )?;
        self.crossover_right.update_frequencies(
            config.sample_rate_hz,
            config.low_mid_crossover_hz,
            config.mid_high_crossover_hz,
        )?;
        self.bass_mono_left
            .update(config.bass_mono_cutoff_hz as f64, sr);
        self.bass_mono_right
            .update(config.bass_mono_cutoff_hz as f64, sr);

        let alpha = smoothing_alpha(config.smoothing_ms, config.sample_rate_hz);
        self.low_width_smoother.set_alpha(alpha);
        self.mid_width_smoother.set_alpha(alpha);
        self.high_width_smoother.set_alpha(alpha);
        self.master_width_smoother.set_alpha(alpha);
        self.bass_mono_smoother.set_alpha(alpha);
        self.haas_delay_smoother.set_alpha(alpha);

        self.low_width_smoother.set_target(config.low_width as f64);
        self.mid_width_smoother.set_target(config.mid_width as f64);
        self.high_width_smoother
            .set_target(config.high_width as f64);
        self.master_width_smoother
            .set_target(config.master_width as f64);
        let bass_target = if config.bass_mono_enabled {
            config.bass_mono_amount as f64
        } else {
            0.0
        };
        self.bass_mono_smoother.set_target(bass_target);
        self.haas_delay_smoother
            .set_target((config.haas_delay_ms as f64) * 0.001 * sr);

        if config.haas_target != self.config.haas_target {
            self.haas_delay_line.reset();
        }

        self.phase_trim_active = (config.phase_trim_radians as f64).abs() >= 1.0e-7;
        if self.phase_trim_active {
            let half = 0.5 * (config.phase_trim_radians as f64);
            let center = 0.5 * PI;
            self.phase_trim_left
                .set_target_phase_at_ref(center - half, sr);
            self.phase_trim_right
                .set_target_phase_at_ref(center + half, sr);
        } else {
            self.phase_trim_left.reset();
            self.phase_trim_right.reset();
        }

        self.meter
            .update_window(config.meter_window_ms, config.sample_rate_hz);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.crossover_left.reset();
        self.crossover_right.reset();
        self.bass_mono_left.reset();
        self.bass_mono_right.reset();
        self.low_width_smoother.reset(self.config.low_width as f64);
        self.mid_width_smoother.reset(self.config.mid_width as f64);
        self.high_width_smoother
            .reset(self.config.high_width as f64);
        self.master_width_smoother
            .reset(self.config.master_width as f64);
        let bass_target = if self.config.bass_mono_enabled {
            self.config.bass_mono_amount as f64
        } else {
            0.0
        };
        self.bass_mono_smoother.reset(bass_target);
        let haas_samples =
            (self.config.haas_delay_ms as f64) * 0.001 * (self.config.sample_rate_hz as f64);
        self.haas_delay_smoother.reset(haas_samples);
        self.haas_delay_line.reset();
        self.phase_trim_left.reset();
        self.phase_trim_right.reset();
        self.meter.reset();
    }

    pub fn audit_snapshot(&self) -> StereoPhaseAuditSnapshot {
        self.meter.snapshot()
    }

    #[inline]
    fn apply_width(left: f64, right: f64, width: f64) -> (f64, f64) {
        let mid = 0.5 * (left + right);
        let side = 0.5 * (left - right) * width;
        (mid + side, mid - side)
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (clean_l, bad_l) = sanitize_sample_f32(left);
        let (clean_r, bad_r) = sanitize_sample_f32(right);
        let bad_count = (bad_l as u64) + (bad_r as u64);
        if bad_count > 0 {
            self.meter.record_non_finite(bad_count);
        }

        let split_l = self.crossover_left.split(clean_l);
        let split_r = self.crossover_right.split(clean_r);

        let w_low = self.low_width_smoother.next();
        let w_mid = self.mid_width_smoother.next();
        let w_high = self.high_width_smoother.next();
        let w_master = self.master_width_smoother.next();

        let (ll, lr) = Self::apply_width(split_l.low as f64, split_r.low as f64, w_low);
        let (ml, mr) = Self::apply_width(split_l.mid as f64, split_r.mid as f64, w_mid);
        let (hl, hr) = Self::apply_width(split_l.high as f64, split_r.high as f64, w_high);

        let sum_l = ll + ml + hl;
        let sum_r = lr + mr + hr;
        let (wide_l, wide_r) = Self::apply_width(sum_l, sum_r, w_master);

        let delay_samples = self.haas_delay_smoother.next();
        let (haas_l, haas_r) = match self.config.haas_target {
            HaasTargetChannel::Left => (
                self.haas_delay_line.process(
                    wide_l as f32,
                    delay_samples,
                    self.config.haas_delay_mode,
                ) as f64,
                wide_r,
            ),
            HaasTargetChannel::Right => (
                wide_l,
                self.haas_delay_line.process(
                    wide_r as f32,
                    delay_samples,
                    self.config.haas_delay_mode,
                ) as f64,
            ),
        };

        let (trimmed_l, trimmed_r) = if self.phase_trim_active {
            (
                self.phase_trim_left.process(haas_l),
                self.phase_trim_right.process(haas_r),
            )
        } else {
            (haas_l, haas_r)
        };

        let bass_amount = self.bass_mono_smoother.next();
        let (bass_l, rest_l) = self.bass_mono_left.split(trimmed_l);
        let (bass_r, rest_r) = self.bass_mono_right.split(trimmed_r);
        let (mono_bass_l, mono_bass_r) = Self::apply_width(bass_l, bass_r, 1.0 - bass_amount);

        let (out_l, _) = sanitize_sample_f32((mono_bass_l + rest_l) as f32);
        let (out_r, _) = sanitize_sample_f32((mono_bass_r + rest_r) as f32);

        self.meter.push(out_l, out_r);
        (out_l, out_r)
    }

    pub fn process_sample_strict(
        &mut self,
        left: f32,
        right: f32,
    ) -> Result<(f32, f32), StereoImagerError> {
        if !left.is_finite() || !right.is_finite() {
            return Err(StereoImagerError::NonFiniteAudioInput);
        }
        Ok(self.process_sample(left, right))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<StereoPhaseAuditSnapshot, StereoImagerError> {
        if left.is_empty() || left.len() != right.len() {
            return Err(StereoImagerError::InvalidBufferLength);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(self.audit_snapshot())
    }

    pub fn process_block_strict(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<StereoPhaseAuditSnapshot, StereoImagerError> {
        if left.is_empty() || left.len() != right.len() {
            return Err(StereoImagerError::InvalidBufferLength);
        }
        let mut scan = 0;
        while scan < left.len() {
            if !left[scan].is_finite() || !right[scan].is_finite() {
                return Err(StereoImagerError::NonFiniteAudioInput);
            }
            scan += 1;
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(self.audit_snapshot())
    }
}
