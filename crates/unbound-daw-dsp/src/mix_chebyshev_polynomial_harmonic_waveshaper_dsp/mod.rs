#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

const MAX_HARMONIC_ORDER: usize = 12;
const MIN_SAMPLE_RATE: f64 = 8000.0;
const MAX_SAMPLE_RATE: f64 = 384000.0;
const MIN_DRIVE_DB: f64 = -36.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_OUTPUT_TRIM_DB: f64 = -36.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MIN_SMOOTHING_MS: f64 = 0.0;
const MAX_SMOOTHING_MS: f64 = 2000.0;
const MIN_DC_CUTOFF_HZ: f64 = 1.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-24;
const ADAA_EPSILON: f64 = 1.0e-7;
const LOG_MIN_LINEAR: f64 = 1.0e-12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChebyshevError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidOutputTrimDb,
    InvalidMix,
    InvalidHarmonicWeight,
    InvalidHarmonicOrder,
    InvalidDcCutoffHz,
    InvalidSmoothingMs,
    InvalidEvenOddBalance,
    InvalidTiltDbPerOctave,
    BufferLengthMismatch,
    NonFiniteSample,
}

impl ChebyshevError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 至 384000 赫兹之间",
            Self::InvalidDriveDb => "输入驱动增益必须为有限值且位于 -36 至 36 分贝之间",
            Self::InvalidOutputTrimDb => "输出补偿增益必须为有限值且位于 -36 至 24 分贝之间",
            Self::InvalidMix => "干湿比参数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidHarmonicWeight => "谐波权重必须为有限值且位于 -1.0 至 1.0 之间",
            Self::InvalidHarmonicOrder => "谐波阶次必须位于 1 至 12 之间",
            Self::InvalidDcCutoffHz => "直流阻断截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限值且位于 0 至 2000 毫秒之间",
            Self::InvalidEvenOddBalance => "偶奇次谐波平衡参数必须为有限值且位于 -1.0 至 1.0 之间",
            Self::InvalidTiltDbPerOctave => {
                "谐波频谱倾斜参数必须为有限值且位于 -12.0 至 12.0 分贝每倍频程之间"
            }
            Self::BufferLengthMismatch => "立体声缓冲区的左右声道长度不一致",
            Self::NonFiniteSample => "音频样本包含非有限数值",
        }
    }
}

impl fmt::Display for ChebyshevError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputClipMode {
    HardClamp,
    SoftTanh,
    AlgebraicSoft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NormalizationMode {
    None,
    SumOfAbs,
    RmsEnergy,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AntiAliasMode {
    Direct,
    AdaaFirstOrder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelMode {
    StereoLinked,
    MidSide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HarmonicPreset {
    CleanFundamental,
    WarmTube,
    TapeSaturation,
    EvenTriode,
    AggressiveRectifier,
    SubtleExciter,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HarmonicAnalysisReport {
    pub fundamental_weight: f64,
    pub even_energy: f64,
    pub odd_energy: f64,
    pub total_harmonic_distortion_ratio: f64,
    pub thd_db: f64,
    pub dc_offset_at_zero: f64,
    pub normalization_scale: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChebyshevParams {
    pub sample_rate: f64,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub mix: f64,
    pub harmonic_weights: [f64; MAX_HARMONIC_ORDER],
    pub dc_block_enabled: bool,
    pub dc_block_cutoff_hz: f64,
    pub smoothing_ms: f64,
    pub input_clip_mode: InputClipMode,
    pub normalization_mode: NormalizationMode,
    pub anti_alias_mode: AntiAliasMode,
    pub channel_mode: ChannelMode,
    pub remove_even_dc_bias: bool,
}

impl Default for ChebyshevParams {
    fn default() -> Self {
        let mut weights = [0.0; MAX_HARMONIC_ORDER];
        weights[0] = 1.0;
        Self {
            sample_rate: 48000.0,
            drive_db: 0.0,
            output_trim_db: 0.0,
            mix: 1.0,
            harmonic_weights: weights,
            dc_block_enabled: true,
            dc_block_cutoff_hz: 15.0,
            smoothing_ms: 5.0,
            input_clip_mode: InputClipMode::SoftTanh,
            normalization_mode: NormalizationMode::SumOfAbs,
            anti_alias_mode: AntiAliasMode::AdaaFirstOrder,
            channel_mode: ChannelMode::StereoLinked,
            remove_even_dc_bias: true,
        }
    }
}

impl ChebyshevParams {
    pub fn from_preset(preset: HarmonicPreset, sample_rate: f64) -> Result<Self, ChebyshevError> {
        let mut params = Self {
            sample_rate,
            ..Self::default()
        };
        params.harmonic_weights = preset_weights(preset);
        params.validate()?;
        Ok(params)
    }

    pub fn set_harmonic_weight(&mut self, order: usize, weight: f64) -> Result<(), ChebyshevError> {
        if order == 0 || order > MAX_HARMONIC_ORDER {
            return Err(ChebyshevError::InvalidHarmonicOrder);
        }
        if !weight.is_finite() || !(-1.0..=1.0).contains(&weight) {
            return Err(ChebyshevError::InvalidHarmonicWeight);
        }
        self.harmonic_weights[order - 1] = weight;
        Ok(())
    }

    pub fn apply_even_odd_balance(&mut self, balance: f64) -> Result<(), ChebyshevError> {
        if !balance.is_finite() || !(-1.0..=1.0).contains(&balance) {
            return Err(ChebyshevError::InvalidEvenOddBalance);
        }
        let even_gain = (1.0 + balance).clamp(0.0, 1.0);
        let odd_gain = (1.0 - balance).clamp(0.0, 1.0);
        let mut idx = 1;
        while idx < MAX_HARMONIC_ORDER {
            let order = idx + 1;
            if order % 2 == 0 {
                self.harmonic_weights[idx] *= even_gain;
            } else {
                self.harmonic_weights[idx] *= odd_gain;
            }
            idx += 1;
        }
        Ok(())
    }

    pub fn apply_spectral_tilt(&mut self, tilt_db_per_octave: f64) -> Result<(), ChebyshevError> {
        if !tilt_db_per_octave.is_finite() || !(-12.0..=12.0).contains(&tilt_db_per_octave) {
            return Err(ChebyshevError::InvalidTiltDbPerOctave);
        }
        let mut idx = 0;
        while idx < MAX_HARMONIC_ORDER {
            let order = (idx + 1) as f64;
            let octaves = ln_approx(order) / LN_2;
            let gain = db_to_linear(tilt_db_per_octave * octaves);
            self.harmonic_weights[idx] = (self.harmonic_weights[idx] * gain).clamp(-1.0, 1.0);
            idx += 1;
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ChebyshevError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(ChebyshevError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(ChebyshevError::InvalidDriveDb);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(ChebyshevError::InvalidOutputTrimDb);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(ChebyshevError::InvalidMix);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < MIN_SMOOTHING_MS
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(ChebyshevError::InvalidSmoothingMs);
        }
        if !self.dc_block_cutoff_hz.is_finite()
            || self.dc_block_cutoff_hz < MIN_DC_CUTOFF_HZ
            || self.dc_block_cutoff_hz >= self.sample_rate * 0.45
        {
            return Err(ChebyshevError::InvalidDcCutoffHz);
        }
        let mut idx = 0;
        while idx < MAX_HARMONIC_ORDER {
            let w = self.harmonic_weights[idx];
            if !w.is_finite() || !(-1.0..=1.0).contains(&w) {
                return Err(ChebyshevError::InvalidHarmonicWeight);
            }
            idx += 1;
        }
        Ok(())
    }
}

pub fn preset_weights(preset: HarmonicPreset) -> [f64; MAX_HARMONIC_ORDER] {
    match preset {
        HarmonicPreset::CleanFundamental => {
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        }
        HarmonicPreset::WarmTube => [
            0.78, 0.34, 0.16, 0.08, 0.03, 0.015, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
        HarmonicPreset::TapeSaturation => [
            0.75, 0.04, 0.28, 0.02, 0.12, 0.0, 0.05, 0.0, 0.02, 0.0, 0.0, 0.0,
        ],
        HarmonicPreset::EvenTriode => [
            0.68, 0.42, 0.04, 0.20, 0.0, 0.09, 0.0, 0.04, 0.0, 0.0, 0.0, 0.0,
        ],
        HarmonicPreset::AggressiveRectifier => [
            0.40, 0.38, 0.30, 0.26, 0.22, 0.18, 0.14, 0.11, 0.08, 0.06, 0.04, 0.02,
        ],
        HarmonicPreset::SubtleExciter => [
            0.88, 0.06, 0.14, 0.03, 0.07, 0.01, 0.02, 0.0, 0.0, 0.0, 0.0, 0.0,
        ],
    }
}

pub fn eval_chebyshev_t(order: usize, x: f64) -> f64 {
    if order == 0 {
        return 1.0;
    }
    if order == 1 {
        return x;
    }
    let mut t_prev2 = 1.0;
    let mut t_prev1 = x;
    let mut k = 2;
    while k <= order {
        let t_curr = 2.0 * x * t_prev1 - t_prev2;
        t_prev2 = t_prev1;
        t_prev1 = t_curr;
        k += 1;
    }
    t_prev1
}

pub fn eval_chebyshev_series(weights: &[f64; MAX_HARMONIC_ORDER], x: f64) -> f64 {
    let mut b_next2 = 0.0;
    let mut b_next1 = 0.0;
    let two_x = 2.0 * x;
    let mut idx = MAX_HARMONIC_ORDER;
    while idx > 0 {
        let c = weights[idx - 1];
        let b_curr = two_x * b_next1 - b_next2 + c;
        b_next2 = b_next1;
        b_next1 = b_curr;
        idx -= 1;
    }
    x * b_next1 - b_next2
}

pub fn eval_chebyshev_antiderivative_series(weights: &[f64; MAX_HARMONIC_ORDER], x: f64) -> f64 {
    let mut t_prev2 = 1.0;
    let mut t_prev1 = x;
    let mut acc = weights[0] * 0.5 * x * x;
    let mut t_vals = [0.0; MAX_HARMONIC_ORDER + 2];
    t_vals[0] = 1.0;
    t_vals[1] = x;
    let mut n = 2;
    while n <= MAX_HARMONIC_ORDER + 1 {
        let t_curr = 2.0 * x * t_prev1 - t_prev2;
        t_vals[n] = t_curr;
        t_prev2 = t_prev1;
        t_prev1 = t_curr;
        n += 1;
    }
    let mut order = 2;
    while order <= MAX_HARMONIC_ORDER {
        let w = weights[order - 1];
        if w != 0.0 {
            let num_plus = t_vals[order + 1] / ((order + 1) as f64);
            let num_minus = t_vals[order - 1] / ((order - 1) as f64);
            acc += w * 0.5 * (num_plus - num_minus);
        }
        order += 1;
    }
    acc
}

pub fn compute_dc_bias_at_zero(weights: &[f64; MAX_HARMONIC_ORDER]) -> f64 {
    let mut bias = 0.0;
    let mut order = 2;
    while order <= MAX_HARMONIC_ORDER {
        let sign = if (order / 2) % 2 == 0 { 1.0 } else { -1.0 };
        bias += weights[order - 1] * sign;
        order += 2;
    }
    bias
}

pub fn compute_normalization_scale(
    weights: &[f64; MAX_HARMONIC_ORDER],
    mode: NormalizationMode,
) -> f64 {
    match mode {
        NormalizationMode::None => 1.0,
        NormalizationMode::SumOfAbs => {
            let mut sum = 0.0;
            let mut idx = 0;
            while idx < MAX_HARMONIC_ORDER {
                sum += weights[idx].abs();
                idx += 1;
            }
            if sum > 1.0e-12 { 1.0 / sum } else { 1.0 }
        }
        NormalizationMode::RmsEnergy => {
            let mut sum_sq = 0.0;
            let mut idx = 0;
            while idx < MAX_HARMONIC_ORDER {
                let w = weights[idx];
                sum_sq += w * w;
                idx += 1;
            }
            if sum_sq > 1.0e-12 {
                1.0 / sqrt_approx(sum_sq)
            } else {
                1.0
            }
        }
    }
}

pub fn sin_approx(x: f64) -> f64 {
    let two_pi = 2.0 * PI;
    let mut r = x - two_pi * floor_f64((x + PI) / two_pi);
    if r > PI {
        r -= two_pi;
    } else if r < -PI {
        r += two_pi;
    }
    if r > PI * 0.5 {
        r = PI - r;
    } else if r < -PI * 0.5 {
        r = -PI - r;
    }
    let x2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut k = 1;
    while k <= 9 {
        term *= -x2 / (((2 * k) * (2 * k + 1)) as f64);
        sum += term;
        k += 1;
    }
    sum
}

pub fn cos_approx(x: f64) -> f64 {
    sin_approx(x + PI * 0.5)
}

pub fn sqrt_approx(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut guess = if x > 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 16 {
        let next = 0.5 * (guess + x / guess);
        if (next - guess).abs() <= 1.0e-15 * next {
            return next;
        }
        guess = next;
        i += 1;
    }
    guess
}

pub fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 700.0 {
        return 1.0e304;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = floor_f64(x / LN_2 + 0.5);
    let r = x - k_f * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut i = 1;
    while i <= 14 {
        term *= r / (i as f64);
        sum += term;
        i += 1;
    }
    let mut k = k_f as i32;
    let mut scale = 1.0;
    while k > 0 {
        scale *= 2.0;
        k -= 1;
    }
    while k < 0 {
        scale *= 0.5;
        k += 1;
    }
    sum * scale
}

pub fn ln_approx(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let mut m = x;
    let mut k = 0i32;
    while m > 1.4142135623730951 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.7071067811865476 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut power = y;
    let mut sum = y;
    let mut i = 1;
    while i <= 12 {
        power *= y2;
        sum += power / ((2 * i + 1) as f64);
        i += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

pub fn tanh_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x >= 18.0 {
        return 1.0;
    }
    if x <= -18.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * (LN_10 / 20.0))
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = linear.abs().max(LOG_MIN_LINEAR);
    20.0 * ln_approx(clamped) / LN_10
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn sanitize_sample(x: f64) -> f64 {
    if !x.is_finite() || x.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

fn apply_input_clip(x: f64, mode: InputClipMode) -> f64 {
    match mode {
        InputClipMode::HardClamp => x.clamp(-1.0, 1.0),
        InputClipMode::SoftTanh => tanh_approx(x),
        InputClipMode::AlgebraicSoft => x / sqrt_approx(1.0 + x * x),
    }
}

#[derive(Clone, Copy, Debug)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate: f64, smoothing_ms: f64) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        s.update_rate(sample_rate, smoothing_ms);
        s
    }

    fn update_rate(&mut self, sample_rate: f64, smoothing_ms: f64) {
        if smoothing_ms <= 0.0 {
            self.coeff = 1.0;
        } else {
            let tau_samples = sample_rate * (smoothing_ms * 0.001);
            self.coeff = (1.0 - exp_approx(-1.0 / tau_samples)).clamp(0.0, 1.0);
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current += self.coeff * (self.target - self.current);
        sanitize_sample(self.current)
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlocker {
    pole: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    fn new(sample_rate: f64, cutoff_hz: f64) -> Self {
        let mut b = Self {
            pole: 0.995,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        b.update_cutoff(sample_rate, cutoff_hz);
        b
    }

    fn update_cutoff(&mut self, sample_rate: f64, cutoff_hz: f64) {
        let w = 2.0 * PI * cutoff_hz / sample_rate;
        self.pole = exp_approx(-w).clamp(0.0, 0.9999);
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = input - self.prev_in + self.pole * self.prev_out;
        let clean_out = sanitize_sample(out);
        self.prev_in = sanitize_sample(input);
        self.prev_out = clean_out;
        clean_out
    }
}

#[derive(Clone, Copy, Debug)]
struct AdaaState {
    prev_x: f64,
    prev_ad: f64,
    initialized: bool,
}

impl AdaaState {
    fn new() -> Self {
        Self {
            prev_x: 0.0,
            prev_ad: 0.0,
            initialized: false,
        }
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_ad = 0.0;
        self.initialized = false;
    }

    fn process(
        &mut self,
        x: f64,
        weights: &[f64; MAX_HARMONIC_ORDER],
        dc_bias: f64,
        remove_dc_bias: bool,
    ) -> f64 {
        let ad_curr = eval_chebyshev_antiderivative_series(weights, x)
            - if remove_dc_bias { dc_bias * x } else { 0.0 };
        if !self.initialized {
            self.initialized = true;
            self.prev_x = x;
            self.prev_ad = ad_curr;
            let raw = eval_chebyshev_series(weights, x);
            return if remove_dc_bias { raw - dc_bias } else { raw };
        }
        let delta = x - self.prev_x;
        let shaped = if delta.abs() < ADAA_EPSILON {
            let mid = 0.5 * (x + self.prev_x);
            let raw = eval_chebyshev_series(weights, mid);
            if remove_dc_bias { raw - dc_bias } else { raw }
        } else {
            (ad_curr - self.prev_ad) / delta
        };
        self.prev_x = x;
        self.prev_ad = ad_curr;
        sanitize_sample(shaped)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ChebyshevWaveshaper {
    params: ChebyshevParams,
    drive_smoother: OnePoleSmoother,
    output_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    weight_smoothers: [OnePoleSmoother; MAX_HARMONIC_ORDER],
    dc_left: DcBlocker,
    dc_right: DcBlocker,
    adaa_left: AdaaState,
    adaa_right: AdaaState,
}

impl ChebyshevWaveshaper {
    pub fn new(params: ChebyshevParams) -> Result<Self, ChebyshevError> {
        params.validate()?;
        let drive_lin = db_to_linear(params.drive_db);
        let out_lin = db_to_linear(params.output_trim_db);
        let mut weight_smoothers =
            [OnePoleSmoother::new(0.0, params.sample_rate, params.smoothing_ms);
                MAX_HARMONIC_ORDER];
        let mut idx = 0;
        while idx < MAX_HARMONIC_ORDER {
            weight_smoothers[idx] = OnePoleSmoother::new(
                params.harmonic_weights[idx],
                params.sample_rate,
                params.smoothing_ms,
            );
            idx += 1;
        }
        Ok(Self {
            params,
            drive_smoother: OnePoleSmoother::new(
                drive_lin,
                params.sample_rate,
                params.smoothing_ms,
            ),
            output_smoother: OnePoleSmoother::new(out_lin, params.sample_rate, params.smoothing_ms),
            mix_smoother: OnePoleSmoother::new(params.mix, params.sample_rate, params.smoothing_ms),
            weight_smoothers,
            dc_left: DcBlocker::new(params.sample_rate, params.dc_block_cutoff_hz),
            dc_right: DcBlocker::new(params.sample_rate, params.dc_block_cutoff_hz),
            adaa_left: AdaaState::new(),
            adaa_right: AdaaState::new(),
        })
    }

    pub fn params(&self) -> &ChebyshevParams {
        &self.params
    }

    pub fn set_params(&mut self, params: ChebyshevParams) -> Result<(), ChebyshevError> {
        params.validate()?;
        let rate_changed = (params.sample_rate - self.params.sample_rate).abs() > 1.0e-6;
        let smooth_changed = (params.smoothing_ms - self.params.smoothing_ms).abs() > 1.0e-6;
        if rate_changed || smooth_changed {
            self.drive_smoother
                .update_rate(params.sample_rate, params.smoothing_ms);
            self.output_smoother
                .update_rate(params.sample_rate, params.smoothing_ms);
            self.mix_smoother
                .update_rate(params.sample_rate, params.smoothing_ms);
            let mut idx = 0;
            while idx < MAX_HARMONIC_ORDER {
                self.weight_smoothers[idx].update_rate(params.sample_rate, params.smoothing_ms);
                idx += 1;
            }
        }
        self.drive_smoother
            .set_target(db_to_linear(params.drive_db));
        self.output_smoother
            .set_target(db_to_linear(params.output_trim_db));
        self.mix_smoother.set_target(params.mix);
        let mut idx = 0;
        while idx < MAX_HARMONIC_ORDER {
            self.weight_smoothers[idx].set_target(params.harmonic_weights[idx]);
            idx += 1;
        }
        self.dc_left
            .update_cutoff(params.sample_rate, params.dc_block_cutoff_hz);
        self.dc_right
            .update_cutoff(params.sample_rate, params.dc_block_cutoff_hz);
        self.params = params;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.drive_smoother.snap(db_to_linear(self.params.drive_db));
        self.output_smoother
            .snap(db_to_linear(self.params.output_trim_db));
        self.mix_smoother.snap(self.params.mix);
        let mut idx = 0;
        while idx < MAX_HARMONIC_ORDER {
            self.weight_smoothers[idx].snap(self.params.harmonic_weights[idx]);
            idx += 1;
        }
        self.dc_left.reset();
        self.dc_right.reset();
        self.adaa_left.reset();
        self.adaa_right.reset();
    }

    pub fn process_sample_mono(&mut self, input: f64) -> f64 {
        let dry = sanitize_sample(input);
        let drive = self.drive_smoother.next();
        let trim = self.output_smoother.next();
        let mix = self.mix_smoother.next();
        let mut weights = [0.0; MAX_HARMONIC_ORDER];
        let mut idx = 0;
        while idx < MAX_HARMONIC_ORDER {
            weights[idx] = self.weight_smoothers[idx].next();
            idx += 1;
        }
        let wet = self.shape_single(dry, drive, trim, &weights, true);
        sanitize_sample(dry * (1.0 - mix) + wet * mix)
    }

    pub fn process_sample_stereo(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let drive = self.drive_smoother.next();
        let trim = self.output_smoother.next();
        let mix = self.mix_smoother.next();
        let mut weights = [0.0; MAX_HARMONIC_ORDER];
        let mut idx = 0;
        while idx < MAX_HARMONIC_ORDER {
            weights[idx] = self.weight_smoothers[idx].next();
            idx += 1;
        }
        match self.params.channel_mode {
            ChannelMode::StereoLinked => {
                let wet_l = self.shape_single(dry_l, drive, trim, &weights, true);
                let wet_r = self.shape_single(dry_r, drive, trim, &weights, false);
                (
                    sanitize_sample(dry_l * (1.0 - mix) + wet_l * mix),
                    sanitize_sample(dry_r * (1.0 - mix) + wet_r * mix),
                )
            }
            ChannelMode::MidSide => {
                let mid = 0.5 * (dry_l + dry_r);
                let side = 0.5 * (dry_l - dry_r);
                let shaped_mid = self.shape_single(mid, drive, trim, &weights, true);
                let shaped_side = self.shape_single(side, drive, trim, &weights, false);
                let wet_l = shaped_mid + shaped_side;
                let wet_r = shaped_mid - shaped_side;
                (
                    sanitize_sample(dry_l * (1.0 - mix) + wet_l * mix),
                    sanitize_sample(dry_r * (1.0 - mix) + wet_r * mix),
                )
            }
        }
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f64]) -> Result<(), ChebyshevError> {
        let mut i = 0;
        while i < buffer.len() {
            if !buffer[i].is_finite() {
                return Err(ChebyshevError::NonFiniteSample);
            }
            buffer[i] = self.process_sample_mono(buffer[i]);
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ChebyshevError> {
        if left.len() != right.len() {
            return Err(ChebyshevError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            if !left[i].is_finite() || !right[i].is_finite() {
                return Err(ChebyshevError::NonFiniteSample);
            }
            let (out_l, out_r) = self.process_sample_stereo(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_mono_f32(&mut self, buffer: &mut [f32]) -> Result<(), ChebyshevError> {
        let mut i = 0;
        while i < buffer.len() {
            let s = buffer[i] as f64;
            if !s.is_finite() {
                return Err(ChebyshevError::NonFiniteSample);
            }
            buffer[i] = self.process_sample_mono(s) as f32;
            i += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ChebyshevError> {
        if left.len() != right.len() {
            return Err(ChebyshevError::BufferLengthMismatch);
        }
        let mut i = 0;
        while i < left.len() {
            let l = left[i] as f64;
            let r = right[i] as f64;
            if !l.is_finite() || !r.is_finite() {
                return Err(ChebyshevError::NonFiniteSample);
            }
            let (out_l, out_r) = self.process_sample_stereo(l, r);
            left[i] = out_l as f32;
            right[i] = out_r as f32;
            i += 1;
        }
        Ok(())
    }

    pub fn evaluate_transfer_curve(&self, input: f64) -> f64 {
        let drive = db_to_linear(self.params.drive_db);
        let trim = db_to_linear(self.params.output_trim_db);
        let driven = apply_input_clip(sanitize_sample(input) * drive, self.params.input_clip_mode);
        let norm = compute_normalization_scale(
            &self.params.harmonic_weights,
            self.params.normalization_mode,
        );
        let dc_bias = compute_dc_bias_at_zero(&self.params.harmonic_weights);
        let raw = eval_chebyshev_series(&self.params.harmonic_weights, driven);
        let centered = if self.params.remove_even_dc_bias {
            raw - dc_bias
        } else {
            raw
        };
        let wet = centered * norm * trim;
        sanitize_sample(input * (1.0 - self.params.mix) + wet * self.params.mix)
    }

    pub fn analyze_harmonics(&self) -> HarmonicAnalysisReport {
        let weights = &self.params.harmonic_weights;
        let fundamental_weight = weights[0];
        let mut even_sq = 0.0;
        let mut odd_sq = 0.0;
        let mut idx = 1;
        while idx < MAX_HARMONIC_ORDER {
            let w = weights[idx];
            if (idx + 1) % 2 == 0 {
                even_sq += w * w;
            } else {
                odd_sq += w * w;
            }
            idx += 1;
        }
        let harmonic_rms = sqrt_approx(even_sq + odd_sq);
        let fund_abs = fundamental_weight.abs();
        let thd_ratio = if fund_abs > 1.0e-12 {
            harmonic_rms / fund_abs
        } else if harmonic_rms > 0.0 {
            1.0e6
        } else {
            0.0
        };
        let thd_db = if thd_ratio > 0.0 {
            linear_to_db(thd_ratio)
        } else {
            -240.0
        };
        HarmonicAnalysisReport {
            fundamental_weight,
            even_energy: sqrt_approx(even_sq),
            odd_energy: sqrt_approx(odd_sq),
            total_harmonic_distortion_ratio: thd_ratio,
            thd_db,
            dc_offset_at_zero: if self.params.remove_even_dc_bias {
                0.0
            } else {
                compute_dc_bias_at_zero(weights)
            },
            normalization_scale: compute_normalization_scale(
                weights,
                self.params.normalization_mode,
            ),
        }
    }

    fn shape_single(
        &mut self,
        input: f64,
        drive: f64,
        trim: f64,
        weights: &[f64; MAX_HARMONIC_ORDER],
        is_left: bool,
    ) -> f64 {
        let driven = apply_input_clip(input * drive, self.params.input_clip_mode);
        let norm = compute_normalization_scale(weights, self.params.normalization_mode);
        let dc_bias = compute_dc_bias_at_zero(weights);
        let shaped = match self.params.anti_alias_mode {
            AntiAliasMode::Direct => {
                let raw = eval_chebyshev_series(weights, driven);
                if self.params.remove_even_dc_bias {
                    raw - dc_bias
                } else {
                    raw
                }
            }
            AntiAliasMode::AdaaFirstOrder => {
                if is_left {
                    self.adaa_left.process(
                        driven,
                        weights,
                        dc_bias,
                        self.params.remove_even_dc_bias,
                    )
                } else {
                    self.adaa_right.process(
                        driven,
                        weights,
                        dc_bias,
                        self.params.remove_even_dc_bias,
                    )
                }
            }
        };
        let scaled = shaped * norm * trim;
        if self.params.dc_block_enabled {
            if is_left {
                self.dc_left.process(scaled)
            } else {
                self.dc_right.process(scaled)
            }
        } else {
            sanitize_sample(scaled)
        }
    }
}

#[cfg(test)]
mod tests;
