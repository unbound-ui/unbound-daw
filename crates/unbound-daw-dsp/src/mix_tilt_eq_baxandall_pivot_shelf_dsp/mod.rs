#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::fmt;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const LN2_F64: f64 = core::f64::consts::LN_2;
const LN10_F64: f64 = core::f64::consts::LN_10;
const INV_SQRT2_F64: f64 = core::f64::consts::FRAC_1_SQRT_2;
const DENORMAL_FLOOR: f64 = 1.0e-24;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltStereoMode {
    StereoLinked,
    MidOnly,
    SideOnly,
    DualMono,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiltCurveOrder {
    ClassicSingleStage,
    EnhancedDualStage,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TiltEqError {
    InvalidSampleRate,
    InvalidPivotFrequency,
    InvalidTiltDb,
    InvalidQ,
    InvalidOutputTrimDb,
    InvalidMix,
    InvalidSmoothingMs,
    BufferLengthMismatch,
    NonFiniteQueryFrequency,
}

impl fmt::Display for TiltEqError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate => {
                f.write_str("采样率必须为有限值且位于 8000.0 至 384000.0 Hz 之间")
            }
            Self::InvalidPivotFrequency => {
                f.write_str("支点频率必须为有限值且位于 20.0 Hz 至奈奎斯特频率 0.9 倍之间")
            }
            Self::InvalidTiltDb => f.write_str("倾斜增益必须为有限值且位于 -18.0 至 +18.0 dB 之间"),
            Self::InvalidQ => f.write_str("架式滤波 Q 值必须为有限值且位于 0.25 至 2.0 之间"),
            Self::InvalidOutputTrimDb => {
                f.write_str("输出补偿增益必须为有限值且位于 -24.0 至 +24.0 dB 之间")
            }
            Self::InvalidMix => f.write_str("干湿混合比例必须为有限值且位于 0.0 至 1.0 之间"),
            Self::InvalidSmoothingMs => {
                f.write_str("参数平滑时间必须为有限值且位于 0.0 至 500.0 ms 之间")
            }
            Self::BufferLengthMismatch => f.write_str("左右声道缓冲区长度不一致"),
            Self::NonFiniteQueryFrequency => f.write_str("频响查询频率必须为有限值且大于 0.0 Hz"),
        }
    }
}

impl Error for TiltEqError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltEqConfig {
    pub sample_rate_hz: f64,
    pub pivot_hz: f64,
    pub tilt_db: f64,
    pub q: f64,
    pub output_trim_db: f64,
    pub mix: f64,
    pub smoothing_ms: f64,
    pub stereo_mode: TiltStereoMode,
    pub curve_order: TiltCurveOrder,
    pub bypass: bool,
    pub auto_gain_compensate: bool,
}

impl Default for TiltEqConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            pivot_hz: 1_000.0,
            tilt_db: 0.0,
            q: INV_SQRT2_F64,
            output_trim_db: 0.0,
            mix: 1.0,
            smoothing_ms: 10.0,
            stereo_mode: TiltStereoMode::StereoLinked,
            curve_order: TiltCurveOrder::ClassicSingleStage,
            bypass: false,
            auto_gain_compensate: false,
        }
    }
}

impl TiltEqConfig {
    pub fn validate(&self) -> Result<(), TiltEqError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(TiltEqError::InvalidSampleRate);
        }
        let max_pivot = self.sample_rate_hz * 0.45;
        if !self.pivot_hz.is_finite() || self.pivot_hz < 20.0 || self.pivot_hz > max_pivot {
            return Err(TiltEqError::InvalidPivotFrequency);
        }
        if !self.tilt_db.is_finite() || self.tilt_db < -18.0 || self.tilt_db > 18.0 {
            return Err(TiltEqError::InvalidTiltDb);
        }
        if !self.q.is_finite() || self.q < 0.25 || self.q > 2.0 {
            return Err(TiltEqError::InvalidQ);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -24.0
            || self.output_trim_db > 24.0
        {
            return Err(TiltEqError::InvalidOutputTrimDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(TiltEqError::InvalidMix);
        }
        if !self.smoothing_ms.is_finite() || self.smoothing_ms < 0.0 || self.smoothing_ms > 500.0 {
            return Err(TiltEqError::InvalidSmoothingMs);
        }
        Ok(())
    }

    pub fn low_shelf_db(&self) -> f64 {
        -0.5 * self.tilt_db
    }

    pub fn high_shelf_db(&self) -> f64 {
        0.5 * self.tilt_db
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn design_low_shelf(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU_F64 * freq_hz / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a_plus_1 = a + 1.0;
        let a_minus_1 = a - 1.0;
        let a0 = a_plus_1 + a_minus_1 * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (a * (a_plus_1 - a_minus_1 * cos_w0 + two_sqrt_a_alpha)) * inv_a0,
            b1: (2.0 * a * (a_minus_1 - a_plus_1 * cos_w0)) * inv_a0,
            b2: (a * (a_plus_1 - a_minus_1 * cos_w0 - two_sqrt_a_alpha)) * inv_a0,
            a1: (-2.0 * (a_minus_1 + a_plus_1 * cos_w0)) * inv_a0,
            a2: (a_plus_1 + a_minus_1 * cos_w0 - two_sqrt_a_alpha) * inv_a0,
        }
    }

    pub fn design_high_shelf(sample_rate_hz: f64, freq_hz: f64, q: f64, gain_db: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-9 {
            return Self::identity();
        }
        let a = pow10_f64(gain_db * 0.025);
        let w0 = TAU_F64 * freq_hz / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a) * alpha;
        let a_plus_1 = a + 1.0;
        let a_minus_1 = a - 1.0;
        let a0 = a_plus_1 - a_minus_1 * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (a * (a_plus_1 + a_minus_1 * cos_w0 + two_sqrt_a_alpha)) * inv_a0,
            b1: (-2.0 * a * (a_minus_1 + a_plus_1 * cos_w0)) * inv_a0,
            b2: (a * (a_plus_1 + a_minus_1 * cos_w0 - two_sqrt_a_alpha)) * inv_a0,
            a1: (2.0 * (a_minus_1 - a_plus_1 * cos_w0)) * inv_a0,
            a2: (a_plus_1 - a_minus_1 * cos_w0 - two_sqrt_a_alpha) * inv_a0,
        }
    }

    pub fn complex_response(&self, sample_rate_hz: f64, freq_hz: f64) -> (f64, f64) {
        let w = TAU_F64 * freq_hz / sample_rate_hz;
        let c1 = cos_f64(w);
        let s1 = -sin_f64(w);
        let c2 = cos_f64(2.0 * w);
        let s2 = -sin_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = self.b1 * s1 + self.b2 * s2;
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = self.a1 * s1 + self.a2 * s2;
        let den_mag_sq = den_re * den_re + den_im * den_im;
        if den_mag_sq < 1.0e-30 {
            return (1.0, 0.0);
        }
        let inv = 1.0 / den_mag_sq;
        (
            (num_re * den_re + num_im * den_im) * inv,
            (num_im * den_re - num_re * den_im) * inv,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, coeffs: &BiquadCoeffs, input: f64) -> f64 {
        let x = sanitize_sample(input);
        let y = coeffs.b0 * x + self.z1;
        let next_z1 = coeffs.b1 * x - coeffs.a1 * y + self.z2;
        let next_z2 = coeffs.b2 * x - coeffs.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        sanitize_sample(y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltEqTelemetry {
    pub frames_processed: u64,
    pub peak_in: f64,
    pub peak_out: f64,
    pub clipped_samples: u64,
    pub low_shelf_db: f64,
    pub high_shelf_db: f64,
    pub pivot_response_db: f64,
    pub current_tilt_db: f64,
    pub current_pivot_hz: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TiltEqProcessor {
    config: TiltEqConfig,
    low_coeffs: BiquadCoeffs,
    high_coeffs: BiquadCoeffs,
    low_state_l: BiquadState,
    high_state_l: BiquadState,
    low_state_l2: BiquadState,
    high_state_l2: BiquadState,
    low_state_r: BiquadState,
    high_state_r: BiquadState,
    low_state_r2: BiquadState,
    high_state_r2: BiquadState,
    current_tilt_db: f64,
    current_pivot_hz: f64,
    current_trim_db: f64,
    smooth_coeff: f64,
    frames_processed: u64,
    peak_in: f64,
    peak_out: f64,
    clipped_samples: u64,
}

impl TiltEqProcessor {
    pub fn new(config: TiltEqConfig) -> Result<Self, TiltEqError> {
        config.validate()?;
        let smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smoothing_ms);
        let (low_coeffs, high_coeffs) =
            design_tilt_shelves(&config, config.tilt_db, config.pivot_hz);
        Ok(Self {
            config,
            low_coeffs,
            high_coeffs,
            low_state_l: BiquadState::default(),
            high_state_l: BiquadState::default(),
            low_state_l2: BiquadState::default(),
            high_state_l2: BiquadState::default(),
            low_state_r: BiquadState::default(),
            high_state_r: BiquadState::default(),
            low_state_r2: BiquadState::default(),
            high_state_r2: BiquadState::default(),
            current_tilt_db: config.tilt_db,
            current_pivot_hz: config.pivot_hz,
            current_trim_db: config.output_trim_db,
            smooth_coeff,
            frames_processed: 0,
            peak_in: 0.0,
            peak_out: 0.0,
            clipped_samples: 0,
        })
    }

    pub fn config(&self) -> TiltEqConfig {
        self.config
    }

    pub fn low_shelf_coeffs(&self) -> BiquadCoeffs {
        self.low_coeffs
    }

    pub fn high_shelf_coeffs(&self) -> BiquadCoeffs {
        self.high_coeffs
    }

    pub fn set_config(&mut self, config: TiltEqConfig) -> Result<(), TiltEqError> {
        config.validate()?;
        let rate_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-9;
        self.config = config;
        self.smooth_coeff = compute_smooth_coeff(config.sample_rate_hz, config.smoothing_ms);
        if rate_changed || self.smooth_coeff <= 0.0 {
            self.current_tilt_db = config.tilt_db;
            self.current_pivot_hz = config.pivot_hz;
            self.current_trim_db = config.output_trim_db;
        }
        let (low_coeffs, high_coeffs) =
            design_tilt_shelves(&self.config, self.current_tilt_db, self.current_pivot_hz);
        self.low_coeffs = low_coeffs;
        self.high_coeffs = high_coeffs;
        if rate_changed {
            self.reset_state();
        }
        Ok(())
    }

    pub fn set_tilt_db(&mut self, tilt_db: f64) -> Result<(), TiltEqError> {
        let mut next = self.config;
        next.tilt_db = tilt_db;
        self.set_config(next)
    }

    pub fn set_pivot_hz(&mut self, pivot_hz: f64) -> Result<(), TiltEqError> {
        let mut next = self.config;
        next.pivot_hz = pivot_hz;
        self.set_config(next)
    }

    pub fn snap_parameters(&mut self) {
        self.current_tilt_db = self.config.tilt_db;
        self.current_pivot_hz = self.config.pivot_hz;
        self.current_trim_db = self.config.output_trim_db;
        let (low_coeffs, high_coeffs) =
            design_tilt_shelves(&self.config, self.current_tilt_db, self.current_pivot_hz);
        self.low_coeffs = low_coeffs;
        self.high_coeffs = high_coeffs;
    }

    pub fn reset_state(&mut self) {
        self.low_state_l.reset();
        self.high_state_l.reset();
        self.low_state_l2.reset();
        self.high_state_l2.reset();
        self.low_state_r.reset();
        self.high_state_r.reset();
        self.low_state_r2.reset();
        self.high_state_r2.reset();
    }

    pub fn reset_telemetry(&mut self) {
        self.frames_processed = 0;
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.clipped_samples = 0;
    }

    pub fn telemetry(&self) -> TiltEqTelemetry {
        let stages = match self.config.curve_order {
            TiltCurveOrder::ClassicSingleStage => 1.0,
            TiltCurveOrder::EnhancedDualStage => 2.0,
        };
        let pivot_response_db = match self.magnitude_response_db(self.current_pivot_hz) {
            Ok(v) => v,
            Err(_) => 0.0,
        };
        TiltEqTelemetry {
            frames_processed: self.frames_processed,
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            clipped_samples: self.clipped_samples,
            low_shelf_db: -0.5 * self.current_tilt_db * stages,
            high_shelf_db: 0.5 * self.current_tilt_db * stages,
            pivot_response_db,
            current_tilt_db: self.current_tilt_db,
            current_pivot_hz: self.current_pivot_hz,
        }
    }

    pub fn magnitude_response_db(&self, freq_hz: f64) -> Result<f64, TiltEqError> {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(TiltEqError::NonFiniteQueryFrequency);
        }
        let clamped = clamp_f64(freq_hz, 0.1, self.config.sample_rate_hz * 0.499);
        let (lr, li) = self
            .low_coeffs
            .complex_response(self.config.sample_rate_hz, clamped);
        let (hr, hi) = self
            .high_coeffs
            .complex_response(self.config.sample_rate_hz, clamped);
        let re = lr * hr - li * hi;
        let im = lr * hi + li * hr;
        let mag_sq = re * re + im * im;
        let mut mag = sqrt_f64(max_f64(mag_sq, 1.0e-30));
        if self.config.curve_order == TiltCurveOrder::EnhancedDualStage {
            mag *= mag;
        }
        let trim = self.effective_trim_linear();
        Ok(linear_to_db(max_f64(mag * trim, 1.0e-15)))
    }

    pub fn phase_response_rad(&self, freq_hz: f64) -> Result<f64, TiltEqError> {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return Err(TiltEqError::NonFiniteQueryFrequency);
        }
        let clamped = clamp_f64(freq_hz, 0.1, self.config.sample_rate_hz * 0.499);
        let (lr, li) = self
            .low_coeffs
            .complex_response(self.config.sample_rate_hz, clamped);
        let (hr, hi) = self
            .high_coeffs
            .complex_response(self.config.sample_rate_hz, clamped);
        let re = lr * hr - li * hi;
        let im = lr * hi + li * hr;
        let phase = atan2_f64(im, re);
        match self.config.curve_order {
            TiltCurveOrder::ClassicSingleStage => Ok(phase),
            TiltCurveOrder::EnhancedDualStage => Ok(wrap_phase_rad(phase * 2.0)),
        }
    }

    pub fn process_mono_f64(&mut self, input: f64) -> f64 {
        let (out_l, _) = self.process_stereo_f64(input, input);
        out_l
    }

    pub fn process_stereo_f64(&mut self, left: f64, right: f64) -> (f64, f64) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        let in_peak = max_f64(abs_f64(in_l), abs_f64(in_r));
        if in_peak > self.peak_in {
            self.peak_in = in_peak;
        }

        self.advance_smoothers();

        if self.config.bypass {
            self.frames_processed = self.frames_processed.saturating_add(1);
            if in_peak > self.peak_out {
                self.peak_out = in_peak;
            }
            return (in_l, in_r);
        }

        let (wet_l, wet_r) = match self.config.stereo_mode {
            TiltStereoMode::StereoLinked | TiltStereoMode::DualMono => {
                (self.filter_left(in_l), self.filter_right(in_r))
            }
            TiltStereoMode::MidOnly => {
                let mid = (in_l + in_r) * INV_SQRT2_F64;
                let side = (in_l - in_r) * INV_SQRT2_F64;
                let mid_wet = self.filter_left(mid);
                (
                    (mid_wet + side) * INV_SQRT2_F64,
                    (mid_wet - side) * INV_SQRT2_F64,
                )
            }
            TiltStereoMode::SideOnly => {
                let mid = (in_l + in_r) * INV_SQRT2_F64;
                let side = (in_l - in_r) * INV_SQRT2_F64;
                let side_wet = self.filter_right(side);
                (
                    (mid + side_wet) * INV_SQRT2_F64,
                    (mid - side_wet) * INV_SQRT2_F64,
                )
            }
        };

        let trim = self.effective_trim_linear();
        let mix = self.config.mix;
        let dry = 1.0 - mix;
        let out_l = sanitize_sample((dry * in_l + mix * wet_l) * trim);
        let out_r = sanitize_sample((dry * in_r + mix * wet_r) * trim);

        let out_peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        if out_peak > self.peak_out {
            self.peak_out = out_peak;
        }
        if abs_f64(out_l) > 1.0 {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        if abs_f64(out_r) > 1.0 {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        self.frames_processed = self.frames_processed.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block_stereo_f64(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_stereo_f64(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_stereo_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TiltEqError> {
        if left.len() != right.len() {
            return Err(TiltEqError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) =
                self.process_stereo_f64(f64::from(left[idx]), f64::from(right[idx]));
            left[idx] = out_l as f32;
            right[idx] = out_r as f32;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_mono_f64(&mut self, samples: &mut [f64]) {
        let mut idx = 0;
        while idx < samples.len() {
            samples[idx] = self.process_mono_f64(samples[idx]);
            idx += 1;
        }
    }

    #[inline]
    fn filter_left(&mut self, input: f64) -> f64 {
        let low = self.low_state_l.process(&self.low_coeffs, input);
        let s1 = self.high_state_l.process(&self.high_coeffs, low);
        match self.config.curve_order {
            TiltCurveOrder::ClassicSingleStage => s1,
            TiltCurveOrder::EnhancedDualStage => {
                let low2 = self.low_state_l2.process(&self.low_coeffs, s1);
                self.high_state_l2.process(&self.high_coeffs, low2)
            }
        }
    }

    #[inline]
    fn filter_right(&mut self, input: f64) -> f64 {
        let low = self.low_state_r.process(&self.low_coeffs, input);
        let s1 = self.high_state_r.process(&self.high_coeffs, low);
        match self.config.curve_order {
            TiltCurveOrder::ClassicSingleStage => s1,
            TiltCurveOrder::EnhancedDualStage => {
                let low2 = self.low_state_r2.process(&self.low_coeffs, s1);
                self.high_state_r2.process(&self.high_coeffs, low2)
            }
        }
    }

    #[inline]
    fn advance_smoothers(&mut self) {
        if self.smooth_coeff <= 0.0 {
            return;
        }
        let dt = abs_f64(self.config.tilt_db - self.current_tilt_db);
        let dp = abs_f64(self.config.pivot_hz - self.current_pivot_hz);
        let dg = abs_f64(self.config.output_trim_db - self.current_trim_db);
        if dt < 1.0e-6 && dp < 1.0e-3 && dg < 1.0e-6 {
            return;
        }
        let c = self.smooth_coeff;
        self.current_tilt_db = c * self.current_tilt_db + (1.0 - c) * self.config.tilt_db;
        self.current_pivot_hz = c * self.current_pivot_hz + (1.0 - c) * self.config.pivot_hz;
        self.current_trim_db = c * self.current_trim_db + (1.0 - c) * self.config.output_trim_db;
        let (low_coeffs, high_coeffs) =
            design_tilt_shelves(&self.config, self.current_tilt_db, self.current_pivot_hz);
        self.low_coeffs = low_coeffs;
        self.high_coeffs = high_coeffs;
    }

    fn effective_trim_linear(&self) -> f64 {
        let auto_comp = if self.config.auto_gain_compensate {
            -0.08 * abs_f64(self.current_tilt_db)
        } else {
            0.0
        };
        db_to_linear(self.current_trim_db + auto_comp)
    }
}

fn design_tilt_shelves(
    config: &TiltEqConfig,
    tilt_db: f64,
    pivot_hz: f64,
) -> (BiquadCoeffs, BiquadCoeffs) {
    let per_shelf_db = 0.5 * tilt_db;
    let low =
        BiquadCoeffs::design_low_shelf(config.sample_rate_hz, pivot_hz, config.q, -per_shelf_db);
    let high =
        BiquadCoeffs::design_high_shelf(config.sample_rate_hz, pivot_hz, config.q, per_shelf_db);
    (low, high)
}

fn compute_smooth_coeff(sample_rate_hz: f64, smoothing_ms: f64) -> f64 {
    if smoothing_ms <= 0.0 {
        return 0.0;
    }
    let samples = sample_rate_hz * (smoothing_ms * 0.001);
    if samples < 1.0 {
        return 0.0;
    }
    exp_f64(-1.0 / samples)
}

#[inline]
fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        0.0
    }
}

#[inline]
fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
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

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    let half_exp = if exp & 1 != 0 {
        m *= 2.0;
        (exp - 1) / 2
    } else {
        exp / 2
    };
    let mut y = 0.5 * (m + 1.0);
    let mut iter = 0;
    while iter < 7 {
        y = 0.5 * (y + m / y);
        iter += 1;
    }
    ldexp_f64(y, half_exp)
}

pub fn sin_f64(x: f64) -> f64 {
    let mut r = reduce_angle(x);
    let mut sign = 1.0;
    if r > 0.5 * PI_F64 {
        r = PI_F64 - r;
    } else if r < -0.5 * PI_F64 {
        r = -PI_F64 - r;
    }
    if r < 0.0 {
        r = -r;
        sign = -1.0;
    }
    let r2 = r * r;
    let mut term = r;
    let mut sum = r;
    let mut n = 1;
    while n <= 12 {
        let d1 = (2 * n) as f64;
        let d2 = (2 * n + 1) as f64;
        term *= -r2 / (d1 * d2);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    sign * sum
}

pub fn cos_f64(x: f64) -> f64 {
    sin_f64(x + 0.5 * PI_F64)
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -745.0 {
        return 0.0;
    }
    let k_f = x / LN2_F64;
    let k = round_i32(k_f);
    let r = x - (k as f64) * LN2_F64;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 18 {
        term *= r / (n as f64);
        sum += term;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        n += 1;
    }
    ldexp_f64(sum, k)
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let mut exp = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000;
    let mut m = f64::from_bits(mant_bits);
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut k = 1;
    while k <= 14 {
        term *= u2;
        let denom = (2 * k + 1) as f64;
        sum += term / denom;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN2_F64
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN10_F64)
}

pub fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1.0e-15 {
        return -300.0;
    }
    20.0 * ln_f64(linear) / LN10_F64
}

fn atan_approx(z: f64) -> f64 {
    let az = abs_f64(z);
    if az > 1.0 {
        let inv = atan_unit(1.0 / az);
        let res = 0.5 * PI_F64 - inv;
        return if z < 0.0 { -res } else { res };
    }
    let res = atan_unit(az);
    if z < 0.0 { -res } else { res }
}

fn atan_unit(z: f64) -> f64 {
    let t = z / (1.0 + sqrt_f64(1.0 + z * z));
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1;
    while k <= 14 {
        term *= -t2;
        let denom = (2 * k + 1) as f64;
        sum += term / denom;
        if abs_f64(term) < 1.0e-16 {
            break;
        }
        k += 1;
    }
    2.0 * sum
}

fn atan2_f64(y: f64, x: f64) -> f64 {
    if x > 0.0 {
        atan_approx(y / x)
    } else if x < 0.0 && y >= 0.0 {
        atan_approx(y / x) + PI_F64
    } else if x < 0.0 && y < 0.0 {
        atan_approx(y / x) - PI_F64
    } else if y > 0.0 {
        0.5 * PI_F64
    } else if y < 0.0 {
        -0.5 * PI_F64
    } else {
        0.0
    }
}

fn reduce_angle(x: f64) -> f64 {
    let turns = floor_i64((x + PI_F64) / TAU_F64);
    x - (turns as f64) * TAU_F64
}

fn wrap_phase_rad(x: f64) -> f64 {
    reduce_angle(x)
}

fn floor_i64(x: f64) -> i64 {
    let t = x as i64;
    if (t as f64) > x { t - 1 } else { t }
}

fn round_i32(x: f64) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn ldexp_f64(m: f64, exp: i32) -> f64 {
    if exp < -1022 {
        return m * f64::from_bits(1u64);
    }
    if exp > 1023 {
        return if m < 0.0 {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };
    }
    let scale = f64::from_bits(((exp + 1023) as u64) << 52);
    m * scale
}

#[cfg(test)]
mod tests;
