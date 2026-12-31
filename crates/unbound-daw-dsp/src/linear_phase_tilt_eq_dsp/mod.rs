use core::f64::consts::{LN_2, LN_10, PI};
use core::fmt;

pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;

pub const MIN_PIVOT_HZ: f64 = 40.0;
pub const MAX_PIVOT_HZ: f64 = 16_000.0;
pub const DEFAULT_PIVOT_HZ: f64 = 1_000.0;

pub const MIN_TILT_DB: f64 = -12.0;
pub const MAX_TILT_DB: f64 = 12.0;
pub const DEFAULT_TILT_DB: f64 = 0.0;

pub const MIN_SLOPE: f64 = 0.25;
pub const MAX_SLOPE: f64 = 1.5;
pub const DEFAULT_SLOPE: f64 = 1.0;

pub const MIN_OUTPUT_TRIM_DB: f64 = -12.0;
pub const MAX_OUTPUT_TRIM_DB: f64 = 12.0;
pub const DEFAULT_OUTPUT_TRIM_DB: f64 = 0.0;

pub const MIN_SMOOTHING_MS: f64 = 0.5;
pub const MAX_SMOOTHING_MS: f64 = 250.0;
pub const DEFAULT_SMOOTHING_MS: f64 = 15.0;

pub const MIN_BYPASS_FADE_MS: f64 = 0.5;
pub const MAX_BYPASS_FADE_MS: f64 = 200.0;
pub const DEFAULT_BYPASS_FADE_MS: f64 = 10.0;

pub const DENORMAL_THRESHOLD_F64: f64 = 1.0e-20;
pub const DENORMAL_THRESHOLD_F32: f32 = 1.0e-20;
pub const MAX_CHANNELS: usize = 2;

const MAX_NYQUIST_RATIO: f64 = 0.45;
const PARAM_SETTLE_EPSILON: f64 = 1.0e-6;
const TWO_PI: f64 = 2.0 * PI;
const HALF_PI: f64 = 0.5 * PI;
const QUARTER_PI: f64 = 0.25 * PI;
const INV_TWO_PI: f64 = 1.0 / TWO_PI;
const INV_LN_2: f64 = 1.0 / LN_2;

#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum TiltEqError {
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidTiltGain,
    InvalidSlope,
    InvalidOutputTrim,
    InvalidSmoothingTime,
    InvalidBypassFadeTime,
    ChannelMismatch,
}

impl TiltEqError {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须在 8000 Hz 至 384000 Hz 之间且为有限数值",
            Self::InvalidPivotFrequency => {
                "支点频率无效：必须在 40 Hz 至 16000 Hz 之间且低于奈奎斯特频率的 45%"
            }
            Self::InvalidTiltGain => "倾斜增益无效：必须在 -12 dB 至 +12 dB 之间且为有限数值",
            Self::InvalidSlope => "斜率参数无效：必须在 0.25 至 1.50 之间且为有限数值",
            Self::InvalidOutputTrim => "输出微调增益无效：必须在 -12 dB 至 +12 dB 之间且为有限数值",
            Self::InvalidSmoothingTime => {
                "参数平滑时间无效：必须在 0.5 ms 至 250 ms 之间且为有限数值"
            }
            Self::InvalidBypassFadeTime => {
                "旁通淡化时间无效：必须在 0.5 ms 至 200 ms 之间且为有限数值"
            }
            Self::ChannelMismatch => "声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for TiltEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl core::error::Error for TiltEqError {}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TiltEqParams {
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub slope: f64,
    pub output_trim_db: f64,
    pub smoothing_ms: f64,
    pub bypass_fade_ms: f64,
    pub bypassed: bool,
}

impl Default for TiltEqParams {
    fn default() -> Self {
        Self {
            pivot_hz: DEFAULT_PIVOT_HZ,
            tilt_db: DEFAULT_TILT_DB,
            slope: DEFAULT_SLOPE,
            output_trim_db: DEFAULT_OUTPUT_TRIM_DB,
            smoothing_ms: DEFAULT_SMOOTHING_MS,
            bypass_fade_ms: DEFAULT_BYPASS_FADE_MS,
            bypassed: false,
        }
    }
}

impl TiltEqParams {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), TiltEqError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_pivot_hz(self.pivot_hz, sample_rate_hz)?;
        validate_tilt_db(self.tilt_db)?;
        validate_slope(self.slope)?;
        validate_output_trim_db(self.output_trim_db)?;
        validate_smoothing_ms(self.smoothing_ms)?;
        validate_bypass_fade_ms(self.bypass_fade_ms)?;
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Default for BiquadCoeffs {
    fn default() -> Self {
        Self::identity()
    }
}

impl BiquadCoeffs {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn low_shelf(sample_rate_hz: f64, pivot_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let amp = pow10_f64(gain_db * 0.025);
        let omega = TWO_PI * pivot_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let inv_amp = 1.0 / amp;
        let radicand = (amp + inv_amp) * (1.0 / slope - 1.0) + 2.0;
        let alpha = 0.5 * sin_w * sqrt_f64(max_f64(radicand, 1.0e-12));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(amp) * alpha;
        let ap1 = amp + 1.0;
        let am1 = amp - 1.0;

        let b0 = amp * (ap1 - am1 * cos_w + two_sqrt_a_alpha);
        let b1 = 2.0 * amp * (am1 - ap1 * cos_w);
        let b2 = amp * (ap1 - am1 * cos_w - two_sqrt_a_alpha);
        let a0 = ap1 + am1 * cos_w + two_sqrt_a_alpha;
        let a1 = -2.0 * (am1 + ap1 * cos_w);
        let a2 = ap1 + am1 * cos_w - two_sqrt_a_alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    pub fn high_shelf(sample_rate_hz: f64, pivot_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let amp = pow10_f64(gain_db * 0.025);
        let omega = TWO_PI * pivot_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let inv_amp = 1.0 / amp;
        let radicand = (amp + inv_amp) * (1.0 / slope - 1.0) + 2.0;
        let alpha = 0.5 * sin_w * sqrt_f64(max_f64(radicand, 1.0e-12));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(amp) * alpha;
        let ap1 = amp + 1.0;
        let am1 = amp - 1.0;

        let b0 = amp * (ap1 + am1 * cos_w + two_sqrt_a_alpha);
        let b1 = -2.0 * amp * (am1 + ap1 * cos_w);
        let b2 = amp * (ap1 + am1 * cos_w - two_sqrt_a_alpha);
        let a0 = ap1 - am1 * cos_w + two_sqrt_a_alpha;
        let a1 = 2.0 * (am1 - ap1 * cos_w);
        let a2 = ap1 - am1 * cos_w - two_sqrt_a_alpha;

        Self::normalize(b0, b1, b2, a0, a1, a2)
    }

    fn normalize(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        if !a0.is_finite() || abs_f64(a0) < 1.0e-18 {
            return Self::identity();
        }
        let inv_a0 = 1.0 / a0;
        let out = Self {
            b0: flush_denormal_f64(b0 * inv_a0),
            b1: flush_denormal_f64(b1 * inv_a0),
            b2: flush_denormal_f64(b2 * inv_a0),
            a1: flush_denormal_f64(a1 * inv_a0),
            a2: flush_denormal_f64(a2 * inv_a0),
        };
        if out.is_finite() {
            out
        } else {
            Self::identity()
        }
    }

    pub fn is_finite(&self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
    }

    pub fn magnitude_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin1, cos1) = sin_cos_f64(omega);
        let (sin2, cos2) = sin_cos_f64(2.0 * omega);

        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);

        let num_mag_sq = num_re * num_re + num_im * num_im;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq < 1.0e-30 {
            return 0.0;
        }
        sqrt_f64(max_f64(num_mag_sq / den_mag_sq, 0.0))
    }
}

#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process(&mut self, input: f64, coeffs: BiquadCoeffs) -> (f64, bool) {
        let mut sanitized = false;
        let x = if input.is_finite() {
            flush_denormal_f64(input)
        } else {
            sanitized = true;
            0.0
        };

        let raw_y = coeffs.b0 * x + self.z1;
        let next_z1 = coeffs.b1 * x - coeffs.a1 * raw_y + self.z2;
        let next_z2 = coeffs.b2 * x - coeffs.a2 * raw_y;

        if !raw_y.is_finite() || !next_z1.is_finite() || !next_z2.is_finite() {
            self.z1 = 0.0;
            self.z2 = 0.0;
            return (0.0, true);
        }

        self.z1 = flush_denormal_f64(next_z1);
        self.z2 = flush_denormal_f64(next_z2);
        (flush_denormal_f64(raw_y), sanitized)
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct TiltEqTelemetry {
    pub current_tilt_db: f64,
    pub current_pivot_hz: f64,
    pub current_slope: f64,
    pub current_output_gain_linear: f64,
    pub bypass_mix: f64,
    pub sanitized_input_events: u64,
    pub sanitized_state_events: u64,
}

#[derive(Copy, Clone, Debug)]
pub struct SymmetricTiltEqDsp {
    sample_rate_hz: f64,
    params: TiltEqParams,
    current_tilt_db: f64,
    current_pivot_hz: f64,
    current_slope: f64,
    current_output_trim_db: f64,
    current_output_gain_linear: f64,
    smooth_coeff: f64,
    bypass_mix: f64,
    bypass_step: f64,
    low_coeffs: BiquadCoeffs,
    high_coeffs: BiquadCoeffs,
    low_states: [BiquadState; MAX_CHANNELS],
    high_states: [BiquadState; MAX_CHANNELS],
    sanitized_input_events: u64,
    sanitized_state_events: u64,
}

impl SymmetricTiltEqDsp {
    pub fn new(sample_rate_hz: f64, params: TiltEqParams) -> Result<Self, TiltEqError> {
        params.validate(sample_rate_hz)?;
        let smooth_coeff = compute_one_pole_coeff(sample_rate_hz, params.smoothing_ms);
        let bypass_step = compute_linear_step(sample_rate_hz, params.bypass_fade_ms);
        let half_tilt = params.tilt_db * 0.5;
        let low_coeffs =
            BiquadCoeffs::low_shelf(sample_rate_hz, params.pivot_hz, -half_tilt, params.slope);
        let high_coeffs =
            BiquadCoeffs::high_shelf(sample_rate_hz, params.pivot_hz, half_tilt, params.slope);
        let output_gain_linear = db_to_linear_f64(params.output_trim_db);
        let bypass_mix = if params.bypassed { 1.0 } else { 0.0 };

        Ok(Self {
            sample_rate_hz,
            params,
            current_tilt_db: params.tilt_db,
            current_pivot_hz: params.pivot_hz,
            current_slope: params.slope,
            current_output_trim_db: params.output_trim_db,
            current_output_gain_linear: output_gain_linear,
            smooth_coeff,
            bypass_mix,
            bypass_step,
            low_coeffs,
            high_coeffs,
            low_states: [BiquadState::default(); MAX_CHANNELS],
            high_states: [BiquadState::default(); MAX_CHANNELS],
            sanitized_input_events: 0,
            sanitized_state_events: 0,
        })
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f64) -> Result<(), TiltEqError> {
        self.params.validate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.smooth_coeff = compute_one_pole_coeff(sample_rate_hz, self.params.smoothing_ms);
        self.bypass_step = compute_linear_step(sample_rate_hz, self.params.bypass_fade_ms);
        self.rebuild_coeffs();
        Ok(())
    }

    pub fn set_params(&mut self, params: TiltEqParams) -> Result<(), TiltEqError> {
        params.validate(self.sample_rate_hz)?;
        self.params = params;
        self.smooth_coeff = compute_one_pole_coeff(self.sample_rate_hz, params.smoothing_ms);
        self.bypass_step = compute_linear_step(self.sample_rate_hz, params.bypass_fade_ms);
        Ok(())
    }

    pub fn set_pivot_hz(&mut self, pivot_hz: f64) -> Result<(), TiltEqError> {
        validate_pivot_hz(pivot_hz, self.sample_rate_hz)?;
        self.params.pivot_hz = pivot_hz;
        Ok(())
    }

    pub fn set_tilt_db(&mut self, tilt_db: f64) -> Result<(), TiltEqError> {
        validate_tilt_db(tilt_db)?;
        self.params.tilt_db = tilt_db;
        Ok(())
    }

    pub fn set_slope(&mut self, slope: f64) -> Result<(), TiltEqError> {
        validate_slope(slope)?;
        self.params.slope = slope;
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, output_trim_db: f64) -> Result<(), TiltEqError> {
        validate_output_trim_db(output_trim_db)?;
        self.params.output_trim_db = output_trim_db;
        Ok(())
    }

    pub fn set_smoothing_ms(&mut self, smoothing_ms: f64) -> Result<(), TiltEqError> {
        validate_smoothing_ms(smoothing_ms)?;
        self.params.smoothing_ms = smoothing_ms;
        self.smooth_coeff = compute_one_pole_coeff(self.sample_rate_hz, smoothing_ms);
        Ok(())
    }

    pub fn set_bypass_fade_ms(&mut self, bypass_fade_ms: f64) -> Result<(), TiltEqError> {
        validate_bypass_fade_ms(bypass_fade_ms)?;
        self.params.bypass_fade_ms = bypass_fade_ms;
        self.bypass_step = compute_linear_step(self.sample_rate_hz, bypass_fade_ms);
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.params.bypassed = bypassed;
    }

    pub fn snap_parameters(&mut self) {
        self.current_tilt_db = self.params.tilt_db;
        self.current_pivot_hz = self.params.pivot_hz;
        self.current_slope = self.params.slope;
        self.current_output_trim_db = self.params.output_trim_db;
        self.current_output_gain_linear = db_to_linear_f64(self.current_output_trim_db);
        self.bypass_mix = if self.params.bypassed { 1.0 } else { 0.0 };
        self.rebuild_coeffs();
    }

    pub fn reset(&mut self) {
        let mut idx = 0;
        while idx < MAX_CHANNELS {
            self.low_states[idx].reset();
            self.high_states[idx].reset();
            idx += 1;
        }
        self.sanitized_input_events = 0;
        self.sanitized_state_events = 0;
    }

    pub fn process_sample(&mut self, channel: usize, input: f32) -> f32 {
        let ch = if channel < MAX_CHANNELS { channel } else { 0 };
        self.step_smoothing();
        self.process_channel_raw(ch, input)
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> [f32; 2] {
        self.step_smoothing();
        let out_l = self.process_channel_raw(0, left);
        let out_r = self.process_channel_raw(1, right);
        [out_l, out_r]
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            self.step_smoothing();
            *sample = self.process_channel_raw(0, *sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::ChannelMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            self.step_smoothing();
            let out_l = self.process_channel_raw(0, left[idx]);
            let out_r = self.process_channel_raw(1, right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> f64 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= self.sample_rate_hz * 0.5 {
            return 0.0;
        }
        let low_mag = self.low_coeffs.magnitude_at(freq_hz, self.sample_rate_hz);
        let high_mag = self.high_coeffs.magnitude_at(freq_hz, self.sample_rate_hz);
        let total = max_f64(
            low_mag * high_mag * self.current_output_gain_linear,
            1.0e-12,
        );
        20.0 * ln_f64(total) / LN_10
    }

    pub fn low_shelf_coeffs(&self) -> BiquadCoeffs {
        self.low_coeffs
    }

    pub fn high_shelf_coeffs(&self) -> BiquadCoeffs {
        self.high_coeffs
    }

    pub fn params(&self) -> TiltEqParams {
        self.params
    }

    pub fn telemetry(&self) -> TiltEqTelemetry {
        TiltEqTelemetry {
            current_tilt_db: self.current_tilt_db,
            current_pivot_hz: self.current_pivot_hz,
            current_slope: self.current_slope,
            current_output_gain_linear: self.current_output_gain_linear,
            bypass_mix: self.bypass_mix,
            sanitized_input_events: self.sanitized_input_events,
            sanitized_state_events: self.sanitized_state_events,
        }
    }

    fn process_channel_raw(&mut self, ch: usize, input: f32) -> f32 {
        let dry = if input.is_finite() {
            f64::from(flush_denormal_f32(input))
        } else {
            self.sanitized_input_events = self.sanitized_input_events.saturating_add(1);
            0.0
        };

        let (mid, mid_sanitized) = self.low_states[ch].process(dry, self.low_coeffs);
        if mid_sanitized {
            self.sanitized_state_events = self.sanitized_state_events.saturating_add(1);
        }
        let (wet_raw, wet_sanitized) = self.high_states[ch].process(mid, self.high_coeffs);
        if wet_sanitized {
            self.sanitized_state_events = self.sanitized_state_events.saturating_add(1);
        }

        let wet = wet_raw * self.current_output_gain_linear;
        let out = wet + (dry - wet) * self.bypass_mix;
        if out.is_finite() {
            flush_denormal_f32(out as f32)
        } else {
            self.sanitized_state_events = self.sanitized_state_events.saturating_add(1);
            0.0
        }
    }

    fn step_smoothing(&mut self) {
        let mut coeffs_dirty = false;
        let tilt_changed;
        let pivot_changed;
        let slope_changed;
        let trim_changed;

        (self.current_tilt_db, tilt_changed) =
            smooth_towards(self.current_tilt_db, self.params.tilt_db, self.smooth_coeff);
        (self.current_pivot_hz, pivot_changed) = smooth_towards(
            self.current_pivot_hz,
            self.params.pivot_hz,
            self.smooth_coeff,
        );
        (self.current_slope, slope_changed) =
            smooth_towards(self.current_slope, self.params.slope, self.smooth_coeff);
        (self.current_output_trim_db, trim_changed) = smooth_towards(
            self.current_output_trim_db,
            self.params.output_trim_db,
            self.smooth_coeff,
        );

        if tilt_changed || pivot_changed || slope_changed {
            coeffs_dirty = true;
        }
        if trim_changed {
            self.current_output_gain_linear = db_to_linear_f64(self.current_output_trim_db);
        }
        if coeffs_dirty {
            self.rebuild_coeffs();
        }

        let target_bypass = if self.params.bypassed { 1.0 } else { 0.0 };
        if self.bypass_mix < target_bypass {
            self.bypass_mix = min_f64(self.bypass_mix + self.bypass_step, 1.0);
        } else if self.bypass_mix > target_bypass {
            self.bypass_mix = max_f64(self.bypass_mix - self.bypass_step, 0.0);
        }
    }

    fn rebuild_coeffs(&mut self) {
        let half_tilt = self.current_tilt_db * 0.5;
        self.low_coeffs = BiquadCoeffs::low_shelf(
            self.sample_rate_hz,
            self.current_pivot_hz,
            -half_tilt,
            self.current_slope,
        );
        self.high_coeffs = BiquadCoeffs::high_shelf(
            self.sample_rate_hz,
            self.current_pivot_hz,
            half_tilt,
            self.current_slope,
        );
    }
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), TiltEqError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(TiltEqError::InvalidSampleRate);
    }
    Ok(())
}

fn validate_pivot_hz(pivot_hz: f64, sample_rate_hz: f64) -> Result<(), TiltEqError> {
    let max_allowed = min_f64(MAX_PIVOT_HZ, sample_rate_hz * 0.5 * MAX_NYQUIST_RATIO * 2.0);
    let nyquist_cap = sample_rate_hz * 0.45;
    let upper = min_f64(max_allowed, nyquist_cap);
    if !pivot_hz.is_finite() || pivot_hz < MIN_PIVOT_HZ || pivot_hz > upper {
        return Err(TiltEqError::InvalidPivotFrequency);
    }
    Ok(())
}

fn validate_tilt_db(tilt_db: f64) -> Result<(), TiltEqError> {
    if !tilt_db.is_finite() || tilt_db < MIN_TILT_DB || tilt_db > MAX_TILT_DB {
        return Err(TiltEqError::InvalidTiltGain);
    }
    Ok(())
}

fn validate_slope(slope: f64) -> Result<(), TiltEqError> {
    if !slope.is_finite() || slope < MIN_SLOPE || slope > MAX_SLOPE {
        return Err(TiltEqError::InvalidSlope);
    }
    Ok(())
}

fn validate_output_trim_db(output_trim_db: f64) -> Result<(), TiltEqError> {
    if !output_trim_db.is_finite()
        || output_trim_db < MIN_OUTPUT_TRIM_DB
        || output_trim_db > MAX_OUTPUT_TRIM_DB
    {
        return Err(TiltEqError::InvalidOutputTrim);
    }
    Ok(())
}

fn validate_smoothing_ms(smoothing_ms: f64) -> Result<(), TiltEqError> {
    if !smoothing_ms.is_finite()
        || smoothing_ms < MIN_SMOOTHING_MS
        || smoothing_ms > MAX_SMOOTHING_MS
    {
        return Err(TiltEqError::InvalidSmoothingTime);
    }
    Ok(())
}

fn validate_bypass_fade_ms(bypass_fade_ms: f64) -> Result<(), TiltEqError> {
    if !bypass_fade_ms.is_finite()
        || bypass_fade_ms < MIN_BYPASS_FADE_MS
        || bypass_fade_ms > MAX_BYPASS_FADE_MS
    {
        return Err(TiltEqError::InvalidBypassFadeTime);
    }
    Ok(())
}

fn smooth_towards(current: f64, target: f64, coeff: f64) -> (f64, bool) {
    let diff = target - current;
    if abs_f64(diff) <= PARAM_SETTLE_EPSILON {
        return (target, diff != 0.0);
    }
    (current + diff * coeff, true)
}

fn compute_one_pole_coeff(sample_rate_hz: f64, time_ms: f64) -> f64 {
    let tau_samples = sample_rate_hz * time_ms * 0.001;
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    clamp_f64(1.0 - exp_f64(-1.0 / tau_samples), 1.0e-6, 1.0)
}

fn compute_linear_step(sample_rate_hz: f64, fade_ms: f64) -> f64 {
    let fade_samples = sample_rate_hz * fade_ms * 0.001;
    if fade_samples <= 1.0 {
        return 1.0;
    }
    clamp_f64(1.0 / fade_samples, 1.0e-6, 1.0)
}

#[inline]
pub fn flush_denormal_f64(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_THRESHOLD_F64 {
        0.0
    } else {
        value
    }
}

#[inline]
pub fn flush_denormal_f32(value: f32) -> f32 {
    if abs_f32(value) < DENORMAL_THRESHOLD_F32 {
        0.0
    } else {
        value
    }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7fff_ffff_ffff_ffff)
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

#[inline]
fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

#[inline]
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    min_f64(max_f64(x, lo), hi)
}

fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

fn db_to_linear_f64(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(guess_bits);
    let mut idx = 0;
    while idx < 6 {
        y = 0.5 * (y + x / y);
        idx += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let k_f = floor_f64(clamped * INV_LN_2 + 0.5);
    let k = k_f as i32;
    let r = clamped - k_f * LN_2;

    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }

    let biased = (k + 1023) as u64;
    if biased == 0 || biased >= 2047 {
        return if k < 0 { 0.0 } else { f64::INFINITY };
    }
    let scale = f64::from_bits(biased << 52);
    sum * scale
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3fe0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let mut exp_i = raw_exp - 1022;
    if m < 0.707_106_781_186_547_6 {
        m *= 2.0;
        exp_i -= 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut pow_t = t;
    let mut sum = 0.0;
    let mut k = 1;
    while k <= 19 {
        sum += pow_t / (k as f64);
        pow_t *= t2;
        k += 2;
    }
    2.0 * sum + (exp_i as f64) * LN_2
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let wrapped = x - floor_f64(x * INV_TWO_PI + 0.5) * TWO_PI;
    let (quad_angle, swap_sign) = if wrapped > HALF_PI {
        (PI - wrapped, 1)
    } else if wrapped < -HALF_PI {
        (-PI - wrapped, 1)
    } else {
        (wrapped, 0)
    };

    let (reduced, octant) = if quad_angle > QUARTER_PI {
        (HALF_PI - quad_angle, 1)
    } else if quad_angle < -QUARTER_PI {
        (-HALF_PI - quad_angle, -1)
    } else {
        (quad_angle, 0)
    };

    let r2 = reduced * reduced;
    let s = reduced
        * (1.0
            - r2 * (1.0 / 6.0
                - r2 * (1.0 / 120.0
                    - r2 * (1.0 / 5_040.0 - r2 * (1.0 / 362_880.0 - r2 * (1.0 / 39_916_800.0))))));
    let c = 1.0
        - r2 * (0.5
            - r2 * (1.0 / 24.0
                - r2 * (1.0 / 720.0
                    - r2 * (1.0 / 40_320.0
                        - r2 * (1.0 / 3_628_800.0 - r2 * (1.0 / 479_001_600.0))))));

    let (sin_q, cos_q) = if octant == 1 {
        (c, s)
    } else if octant == -1 {
        (-c, s)
    } else {
        (s, c)
    };

    if swap_sign == 1 {
        (sin_q, -cos_q)
    } else {
        (sin_q, cos_q)
    }
}

#[cfg(test)]
mod tests;
