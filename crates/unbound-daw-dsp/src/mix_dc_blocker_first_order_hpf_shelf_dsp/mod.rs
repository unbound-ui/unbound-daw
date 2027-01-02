#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const TWO_PI: f64 = 6.283_185_307_179_586;
const PI: f64 = 3.141_592_653_589_793;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const QUARTER_PI: f64 = 0.785_398_163_397_448_3;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10: f64 = 2.302_585_092_994_046;
const SQRT_2: f64 = 1.414_213_562_373_095_1;
const INV_SQRT_2: f64 = 0.707_106_781_186_547_6;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CUTOFF_HZ: f64 = 1.0;
const MAX_CUTOFF_RATIO: f64 = 0.25;
const MIN_SHELF_DB: f64 = -12.0;
const MAX_SHELF_DB: f64 = 12.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const MIN_POLE_RADIUS: f64 = 0.1;
const MAX_POLE_RADIUS: f64 = 0.999_98;

const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const DEFAULT_CUTOFF_HZ: f64 = 10.0;
const DEFAULT_SMOOTHING_MS: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizationMode {
    UnityNyquist,
    RawDifference,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DcBlockerError {
    InvalidSampleRate,
    InvalidCutoffFrequency,
    InvalidLowShelfGain,
    InvalidSmoothingTime,
    InvalidQueryFrequency,
    ChannelLengthMismatch,
    OddInterleavedLength,
    NonFiniteInput,
}

impl DcBlockerError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidCutoffFrequency => {
                "截止频率无效，必须在 1 Hz 至采样率四分之一之间且为有限值"
            }
            Self::InvalidLowShelfGain => "低频搁架增益无效，必须在 -12 dB 至 +12 dB 之间且为有限值",
            Self::InvalidSmoothingTime => "平滑时间无效，必须在 0 ms 至 500 ms 之间且为有限值",
            Self::InvalidQueryFrequency => {
                "查询频率无效，必须为大于等于 0 Hz 且不超过奈奎斯特频率的有限值"
            }
            Self::ChannelLengthMismatch => "左右声道缓冲长度不一致",
            Self::OddInterleavedLength => "交错立体声缓冲长度必须为偶数",
            Self::NonFiniteInput => "输入采样包含 NaN 或无穷大值",
        }
    }
}

impl fmt::Display for DcBlockerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for DcBlockerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerConfig {
    sample_rate_hz: f64,
    cutoff_hz: f64,
    normalization: NormalizationMode,
    low_shelf_db: f64,
    smoothing_ms: f64,
}

impl DcBlockerConfig {
    pub fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Result<Self, DcBlockerError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_cutoff(cutoff_hz, sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            cutoff_hz,
            normalization: NormalizationMode::UnityNyquist,
            low_shelf_db: 0.0,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
        })
    }

    pub fn with_normalization(mut self, normalization: NormalizationMode) -> Self {
        self.normalization = normalization;
        self
    }

    pub fn with_low_shelf_db(mut self, low_shelf_db: f64) -> Result<Self, DcBlockerError> {
        validate_shelf_db(low_shelf_db)?;
        self.low_shelf_db = low_shelf_db;
        Ok(self)
    }

    pub fn with_smoothing_ms(mut self, smoothing_ms: f64) -> Result<Self, DcBlockerError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.smoothing_ms = smoothing_ms;
        Ok(self)
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub fn cutoff_hz(&self) -> f64 {
        self.cutoff_hz
    }

    pub fn normalization(&self) -> NormalizationMode {
        self.normalization
    }

    pub fn low_shelf_db(&self) -> f64 {
        self.low_shelf_db
    }

    pub fn smoothing_ms(&self) -> f64 {
        self.smoothing_ms
    }
}

impl Default for DcBlockerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            cutoff_hz: DEFAULT_CUTOFF_HZ,
            normalization: NormalizationMode::UnityNyquist,
            low_shelf_db: 0.0,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DcBlockerTelemetry {
    pub estimated_dc_left: f64,
    pub estimated_dc_right: f64,
    pub peak_out_left: f64,
    pub peak_out_right: f64,
    pub pole_radius: f64,
    pub gain_norm: f64,
    pub flushed_denormals: u64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct ChannelState {
    prev_x: f64,
    prev_y: f64,
    shelf_y: f64,
    dc_est: f64,
    peak_out: f64,
}

impl ChannelState {
    const fn zero() -> Self {
        Self {
            prev_x: 0.0,
            prev_y: 0.0,
            shelf_y: 0.0,
            dc_est: 0.0,
            peak_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_y = 0.0;
        self.shelf_y = 0.0;
        self.dc_est = 0.0;
        self.peak_out = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct DcBlockerStereo {
    config: DcBlockerConfig,
    current_pole: f64,
    target_pole: f64,
    current_gain: f64,
    target_gain: f64,
    shelf_alpha: f64,
    shelf_amount: f64,
    smooth_coeff: f64,
    dc_est_coeff: f64,
    bypassed: bool,
    left: ChannelState,
    right: ChannelState,
    flushed_denormals: u64,
    processed_frames: u64,
}

impl DcBlockerStereo {
    pub fn new(config: DcBlockerConfig) -> Result<Self, DcBlockerError> {
        validate_sample_rate(config.sample_rate_hz)?;
        validate_cutoff(config.cutoff_hz, config.sample_rate_hz)?;
        validate_shelf_db(config.low_shelf_db)?;
        validate_smoothing_ms(config.smoothing_ms)?;

        let pole = compute_pole_radius(config.cutoff_hz, config.sample_rate_hz);
        let gain = compute_gain_norm(pole, config.normalization);
        let shelf_alpha = compute_shelf_alpha(config.cutoff_hz * 4.0, config.sample_rate_hz);
        let shelf_amount = db_to_linear_f64(config.low_shelf_db) - 1.0;
        let smooth_coeff = compute_smoothing_coeff(config.smoothing_ms, config.sample_rate_hz);
        let dc_est_coeff = 1.0 - pole;

        Ok(Self {
            config,
            current_pole: pole,
            target_pole: pole,
            current_gain: gain,
            target_gain: gain,
            shelf_alpha,
            shelf_amount,
            smooth_coeff,
            dc_est_coeff,
            bypassed: false,
            left: ChannelState::zero(),
            right: ChannelState::zero(),
            flushed_denormals: 0,
            processed_frames: 0,
        })
    }

    pub fn with_default_48k() -> Self {
        let config = DcBlockerConfig::default();
        let pole = compute_pole_radius(config.cutoff_hz, config.sample_rate_hz);
        let gain = compute_gain_norm(pole, config.normalization);
        let shelf_alpha = compute_shelf_alpha(config.cutoff_hz * 4.0, config.sample_rate_hz);
        let smooth_coeff = compute_smoothing_coeff(config.smoothing_ms, config.sample_rate_hz);
        Self {
            config,
            current_pole: pole,
            target_pole: pole,
            current_gain: gain,
            target_gain: gain,
            shelf_alpha,
            shelf_amount: 0.0,
            smooth_coeff,
            dc_est_coeff: 1.0 - pole,
            bypassed: false,
            left: ChannelState::zero(),
            right: ChannelState::zero(),
            flushed_denormals: 0,
            processed_frames: 0,
        }
    }

    pub fn set_cutoff_hz(&mut self, cutoff_hz: f64) -> Result<(), DcBlockerError> {
        validate_cutoff(cutoff_hz, self.config.sample_rate_hz)?;
        self.config.cutoff_hz = cutoff_hz;
        self.update_targets();
        Ok(())
    }

    pub fn set_sample_rate_hz(&mut self, sample_rate_hz: f64) -> Result<(), DcBlockerError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_cutoff(self.config.cutoff_hz, sample_rate_hz)?;
        self.config.sample_rate_hz = sample_rate_hz;
        self.smooth_coeff = compute_smoothing_coeff(self.config.smoothing_ms, sample_rate_hz);
        self.update_targets();
        self.current_pole = self.target_pole;
        self.current_gain = self.target_gain;
        Ok(())
    }

    pub fn set_normalization(&mut self, normalization: NormalizationMode) {
        self.config.normalization = normalization;
        self.update_targets();
    }

    pub fn set_low_shelf_db(&mut self, low_shelf_db: f64) -> Result<(), DcBlockerError> {
        validate_shelf_db(low_shelf_db)?;
        self.config.low_shelf_db = low_shelf_db;
        self.shelf_amount = db_to_linear_f64(low_shelf_db) - 1.0;
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), DcBlockerError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.config.smoothing_ms = smoothing_ms;
        self.smooth_coeff = compute_smoothing_coeff(smoothing_ms, self.config.sample_rate_hz);
        Ok(())
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn pole_radius(&self) -> f64 {
        self.current_pole
    }

    pub fn target_pole_radius(&self) -> f64 {
        self.target_pole
    }

    pub fn gain_norm(&self) -> f64 {
        self.current_gain
    }

    pub fn cutoff_hz(&self) -> f64 {
        self.config.cutoff_hz
    }

    pub fn sample_rate_hz(&self) -> f64 {
        self.config.sample_rate_hz
    }

    pub fn low_shelf_db(&self) -> f64 {
        self.config.low_shelf_db
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.current_pole = self.target_pole;
        self.current_gain = self.target_gain;
        self.flushed_denormals = 0;
        self.processed_frames = 0;
    }

    pub fn reset_telemetry(&mut self) {
        self.left.peak_out = 0.0;
        self.right.peak_out = 0.0;
        self.flushed_denormals = 0;
        self.processed_frames = 0;
    }

    pub fn telemetry(&self) -> DcBlockerTelemetry {
        DcBlockerTelemetry {
            estimated_dc_left: self.left.dc_est,
            estimated_dc_right: self.right.dc_est,
            peak_out_left: self.left.peak_out,
            peak_out_right: self.right.peak_out,
            pole_radius: self.current_pole,
            gain_norm: self.current_gain,
            flushed_denormals: self.flushed_denormals,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_sample_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        self.advance_smoothing();
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.bypassed {
            self.left.peak_out = max_f64(self.left.peak_out, abs_f64(left));
            self.right.peak_out = max_f64(self.right.peak_out, abs_f64(right));
            return (left, right);
        }

        let pole = self.current_pole;
        let gain = self.current_gain;
        let shelf_alpha = self.shelf_alpha;
        let shelf_amount = self.shelf_amount;
        let dc_est_coeff = self.dc_est_coeff;

        let out_l = step_channel(
            &mut self.left,
            left,
            pole,
            gain,
            shelf_alpha,
            shelf_amount,
            dc_est_coeff,
            &mut self.flushed_denormals,
        );
        let out_r = step_channel(
            &mut self.right,
            right,
            pole,
            gain,
            shelf_alpha,
            shelf_amount,
            dc_est_coeff,
            &mut self.flushed_denormals,
        );

        (out_l, out_r)
    }

    pub fn process_sample_f32(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (out_l, out_r) = self.process_sample_f64(left as f64, right as f64);
        (out_l as f32, out_r as f32)
    }

    pub fn process_block_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<usize, DcBlockerError> {
        if left.len() != right.len() {
            return Err(DcBlockerError::ChannelLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let x_l = left[idx];
            let x_r = right[idx];
            if !x_l.is_finite() || !x_r.is_finite() {
                return Err(DcBlockerError::NonFiniteInput);
            }
            let (y_l, y_r) = self.process_sample_f64(x_l, x_r);
            left[idx] = y_l;
            right[idx] = y_r;
            idx += 1;
        }
        Ok(left.len())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<usize, DcBlockerError> {
        if left.len() != right.len() {
            return Err(DcBlockerError::ChannelLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let x_l = left[idx];
            let x_r = right[idx];
            if !x_l.is_finite() || !x_r.is_finite() {
                return Err(DcBlockerError::NonFiniteInput);
            }
            let (y_l, y_r) = self.process_sample_f32(x_l, x_r);
            left[idx] = y_l;
            right[idx] = y_r;
            idx += 1;
        }
        Ok(left.len())
    }

    pub fn process_interleaved_f32(&mut self, buffer: &mut [f32]) -> Result<usize, DcBlockerError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(DcBlockerError::OddInterleavedLength);
        }
        let mut idx = 0;
        let mut frames = 0;
        while idx < buffer.len() {
            let x_l = buffer[idx];
            let x_r = buffer[idx + 1];
            if !x_l.is_finite() || !x_r.is_finite() {
                return Err(DcBlockerError::NonFiniteInput);
            }
            let (y_l, y_r) = self.process_sample_f32(x_l, x_r);
            buffer[idx] = y_l;
            buffer[idx + 1] = y_r;
            idx += 2;
            frames += 1;
        }
        Ok(frames)
    }

    pub fn magnitude_response_at(&self, freq_hz: f64) -> Result<f64, DcBlockerError> {
        let nyquist = self.config.sample_rate_hz * 0.5;
        if !freq_hz.is_finite() || freq_hz < 0.0 || freq_hz > nyquist {
            return Err(DcBlockerError::InvalidQueryFrequency);
        }
        let omega = TWO_PI * freq_hz / self.config.sample_rate_hz;
        let (_s, c) = sin_cos_f64(omega);
        let r = self.target_pole;
        let g = self.target_gain;
        let num = g * g * (2.0 - 2.0 * c);
        let den = 1.0 - 2.0 * r * c + r * r;
        if den <= DENORMAL_FLOOR {
            return Ok(0.0);
        }
        let mag_sq = max_f64(0.0, num / den);
        Ok(sqrt_f64(mag_sq))
    }

    pub fn magnitude_db_at(&self, freq_hz: f64) -> Result<f64, DcBlockerError> {
        let mag = self.magnitude_response_at(freq_hz)?;
        Ok(linear_to_db_f64(mag))
    }

    fn update_targets(&mut self) {
        let pole = compute_pole_radius(self.config.cutoff_hz, self.config.sample_rate_hz);
        self.target_pole = pole;
        self.target_gain = compute_gain_norm(pole, self.config.normalization);
        self.shelf_alpha =
            compute_shelf_alpha(self.config.cutoff_hz * 4.0, self.config.sample_rate_hz);
        self.dc_est_coeff = 1.0 - pole;
    }

    fn advance_smoothing(&mut self) {
        if self.smooth_coeff <= 0.0 {
            self.current_pole = self.target_pole;
            self.current_gain = self.target_gain;
            return;
        }
        let dp = self.target_pole - self.current_pole;
        if abs_f64(dp) < 1.0e-12 {
            self.current_pole = self.target_pole;
            self.current_gain = self.target_gain;
        } else {
            self.current_pole += dp * self.smooth_coeff;
            self.current_gain = compute_gain_norm(self.current_pole, self.config.normalization);
        }
    }
}

impl Default for DcBlockerStereo {
    fn default() -> Self {
        Self::with_default_48k()
    }
}

fn step_channel(
    state: &mut ChannelState,
    input: f64,
    pole: f64,
    gain: f64,
    shelf_alpha: f64,
    shelf_amount: f64,
    dc_est_coeff: f64,
    flushed_denormals: &mut u64,
) -> f64 {
    let x = if input.is_finite() { input } else { 0.0 };
    let diff = x - state.prev_x;
    let raw_y = gain * diff + pole * state.prev_y;
    let y = flush_denormal(raw_y, flushed_denormals);

    state.prev_x = x;
    state.prev_y = y;

    let out = if abs_f64(shelf_amount) > 1.0e-9 {
        let low = flush_denormal(
            state.shelf_y + shelf_alpha * (y - state.shelf_y),
            flushed_denormals,
        );
        state.shelf_y = low;
        y + shelf_amount * low
    } else {
        state.shelf_y = 0.0;
        y
    };

    let dc_next = state.dc_est + dc_est_coeff * (x - state.dc_est);
    state.dc_est = flush_denormal(dc_next, flushed_denormals);
    state.peak_out = max_f64(state.peak_out, abs_f64(out));
    out
}

fn flush_denormal(value: f64, counter: &mut u64) -> f64 {
    if value != 0.0 && abs_f64(value) < DENORMAL_FLOOR {
        *counter = counter.saturating_add(1);
        0.0
    } else {
        value
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), DcBlockerError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(DcBlockerError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_cutoff(cutoff_hz: f64, sample_rate_hz: f64) -> Result<(), DcBlockerError> {
    let max_cutoff = sample_rate_hz * MAX_CUTOFF_RATIO;
    if !cutoff_hz.is_finite() || cutoff_hz < MIN_CUTOFF_HZ || cutoff_hz > max_cutoff {
        return Err(DcBlockerError::InvalidCutoffFrequency);
    }
    Ok(())
}

fn validate_shelf_db(low_shelf_db: f64) -> Result<(), DcBlockerError> {
    if !low_shelf_db.is_finite() || low_shelf_db < MIN_SHELF_DB || low_shelf_db > MAX_SHELF_DB {
        return Err(DcBlockerError::InvalidLowShelfGain);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f64) -> Result<(), DcBlockerError> {
    if !smoothing_ms.is_finite() || smoothing_ms < 0.0 || smoothing_ms > MAX_SMOOTHING_MS {
        return Err(DcBlockerError::InvalidSmoothingTime);
    }
    Ok(())
}

pub fn compute_pole_radius(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let ratio = -TWO_PI * cutoff_hz / sample_rate_hz;
    clamp_f64(exp_f64(ratio), MIN_POLE_RADIUS, MAX_POLE_RADIUS)
}

fn compute_gain_norm(pole: f64, mode: NormalizationMode) -> f64 {
    match mode {
        NormalizationMode::UnityNyquist => 0.5 * (1.0 + pole),
        NormalizationMode::RawDifference => 1.0,
    }
}

fn compute_shelf_alpha(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped = clamp_f64(freq_hz, 1.0, sample_rate_hz * 0.45);
    let r = exp_f64(-TWO_PI * clamped / sample_rate_hz);
    clamp_f64(1.0 - r, 0.0, 1.0)
}

fn compute_smoothing_coeff(smoothing_ms: f64, sample_rate_hz: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 0.0;
    }
    let samples = sample_rate_hz * smoothing_ms * 0.001;
    if samples <= 1.0 {
        return 0.0;
    }
    clamp_f64(1.0 - exp_f64(-1.0 / samples), 0.0, 1.0)
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn clamp_f64(x: f64, min_val: f64, max_val: f64) -> f64 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn round_nearest_i32(x: f64) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

pub fn exp_f64(x: f64) -> f64 {
    if x.is_nan() {
        return f64::NAN;
    }
    if x <= -700.0 {
        return 0.0;
    }
    if x >= 700.0 {
        return f64::INFINITY;
    }

    let k = round_nearest_i32(x * INV_LN_2);
    let r = x - (k as f64) * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-17 {
            break;
        }
        n += 1;
    }

    scale_pow2(sum, k)
}

fn scale_pow2(mut value: f64, exp: i32) -> f64 {
    if exp == 0 {
        return value;
    }
    let mut rem = if exp > 0 { exp } else { -exp };
    let factor = if exp > 0 { 2.0 } else { 0.5 };
    let mut base = factor;
    while rem > 0 {
        if (rem & 1) != 0 {
            value *= base;
        }
        rem >>= 1;
        if rem > 0 {
            base *= base;
        }
    }
    value
}

pub fn ln_f64(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 {
        return f64::NEG_INFINITY;
    }
    if x.is_infinite() {
        return f64::INFINITY;
    }

    let mut m = x;
    let mut k = 0i32;
    while m >= SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    while m < INV_SQRT_2 {
        m *= 2.0;
        k -= 1;
    }

    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = term;
    let mut n = 1;
    while n <= 18 {
        term *= y2;
        let delta = term / ((2 * n + 1) as f64);
        sum += delta;
        if abs_f64(delta) < 1.0e-17 {
            break;
        }
        n += 1;
    }

    2.0 * sum + (k as f64) * LN_2
}

pub fn sqrt_f64(x: f64) -> f64 {
    if x.is_nan() || x < 0.0 {
        return f64::NAN;
    }
    if x == 0.0 || x.is_infinite() {
        return x;
    }

    let mut m = x;
    let mut k = 0i32;
    while m >= 4.0 {
        m *= 0.25;
        k += 1;
    }
    while m < 0.25 {
        m *= 4.0;
        k -= 1;
    }

    let mut g = 0.5 * (m + 1.0);
    let mut i = 0;
    while i < 10 {
        g = 0.5 * (g + m / g);
        i += 1;
    }

    scale_pow2(g, k)
}

pub fn sin_cos_f64(x: f64) -> (f64, f64) {
    if !x.is_finite() {
        return (f64::NAN, f64::NAN);
    }

    let turns = round_nearest_i32(x / TWO_PI);
    let mut r = x - (turns as f64) * TWO_PI;

    let mut negate_sin = false;
    let mut negate_cos = false;

    if r > HALF_PI {
        r = PI - r;
        negate_cos = true;
    } else if r < -HALF_PI {
        r = -PI - r;
        negate_cos = true;
    }

    let swap = abs_f64(r) > QUARTER_PI;
    if swap {
        if r > 0.0 {
            r = HALF_PI - r;
        } else {
            r = -HALF_PI - r;
            negate_sin = !negate_sin;
            negate_cos = !negate_cos;
        }
    }

    let r2 = r * r;
    let mut s_term = r;
    let mut s_sum = r;
    let mut c_term = 1.0;
    let mut c_sum = 1.0;
    let mut n = 1;
    while n <= 10 {
        let d1 = (2 * n - 1) as f64;
        let d2 = (2 * n) as f64;
        let d3 = (2 * n + 1) as f64;
        c_term *= -r2 / (d1 * d2);
        c_sum += c_term;
        s_term *= -r2 / (d2 * d3);
        s_sum += s_term;
        n += 1;
    }

    let (mut s, mut c) = if swap { (c_sum, s_sum) } else { (s_sum, c_sum) };
    if negate_sin {
        s = -s;
    }
    if negate_cos {
        c = -c;
    }
    (s, c)
}

pub fn db_to_linear_f64(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

pub fn linear_to_db_f64(linear: f64) -> f64 {
    let safe = max_f64(abs_f64(linear), 1.0e-12);
    20.0 * ln_f64(safe) / LN_10
}

#[cfg(test)]
mod tests;
