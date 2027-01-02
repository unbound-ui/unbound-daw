#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const LN2: f64 = core::f64::consts::LN_2;
const LN10: f64 = core::f64::consts::LN_10;
const LN10_OVER_20: f64 = LN10 / 20.0;
const SQRT2: f64 = core::f64::consts::SQRT_2;
const INV_SQRT2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const FRAC_PI_2: f64 = core::f64::consts::FRAC_PI_2;
const FRAC_PI_6: f64 = core::f64::consts::FRAC_PI_6;
const TAN_PI_6: f64 = 0.577_350_269_189_625_7;
const TAN_PI_12: f64 = 0.267_949_192_431_122_7;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const MIN_LINEAR: f64 = 1.0e-12;
const MIN_KNEE_WIDTH: f64 = 1.0e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipCurveMode {
    Cubic,
    Arctan,
    Hybrid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DcBlockTopology {
    FirstOrder,
    SecondOrder,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidThresholdDb,
    InvalidKneeWidth,
    InvalidCurveBlend,
    InvalidDcCutoffHz,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidBias,
    ChannelMismatch,
}

impl ClipperError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 [8000, 384000] Hz 范围内",
            Self::InvalidDriveDb => "驱动增益必须为有限值且位于 [-24.0, 36.0] dB 范围内",
            Self::InvalidThresholdDb => "削波阈值必须为有限值且位于 [-36.0, 0.0] dB 范围内",
            Self::InvalidKneeWidth => "膝部宽度必须为有限值且位于 [0.0, 1.0] 范围内",
            Self::InvalidCurveBlend => "曲线混合比例必须为有限值且位于 [0.0, 1.0] 范围内",
            Self::InvalidDcCutoffHz => {
                "直流阻断截止频率必须为有限值且位于 [1.0, 200.0] Hz 范围内，且小于奈奎斯特频率"
            }
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 [0.0, 1.0] 范围内",
            Self::InvalidOutputTrimDb => "输出修剪增益必须为有限值且位于 [-24.0, 24.0] dB 范围内",
            Self::InvalidBias => "预偏置量必须为有限值且位于 [-0.5, 0.5] 范围内",
            Self::ChannelMismatch => "左右声道缓冲长度不一致",
        }
    }
}

impl fmt::Display for ClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for ClipperError {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipperParams {
    pub sample_rate_hz: f64,
    pub curve_mode: ClipCurveMode,
    pub drive_db: f64,
    pub threshold_db: f64,
    pub knee_width: f64,
    pub curve_blend: f64,
    pub dc_block_enabled: bool,
    pub dc_block_topology: DcBlockTopology,
    pub dc_cutoff_hz: f64,
    pub bias: f64,
    pub mix: f64,
    pub output_trim_db: f64,
}

impl Default for ClipperParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            curve_mode: ClipCurveMode::Cubic,
            drive_db: 0.0,
            threshold_db: -1.0,
            knee_width: 0.35,
            curve_blend: 0.5,
            dc_block_enabled: true,
            dc_block_topology: DcBlockTopology::FirstOrder,
            dc_cutoff_hz: 10.0,
            bias: 0.0,
            mix: 1.0,
            output_trim_db: 0.0,
        }
    }
}

impl ClipperParams {
    pub fn validate(&self) -> Result<(), ClipperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < 8_000.0
            || self.sample_rate_hz > 384_000.0
        {
            return Err(ClipperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite() || self.drive_db < -24.0 || self.drive_db > 36.0 {
            return Err(ClipperError::InvalidDriveDb);
        }
        if !self.threshold_db.is_finite() || self.threshold_db < -36.0 || self.threshold_db > 0.0 {
            return Err(ClipperError::InvalidThresholdDb);
        }
        if !self.knee_width.is_finite() || self.knee_width < 0.0 || self.knee_width > 1.0 {
            return Err(ClipperError::InvalidKneeWidth);
        }
        if !self.curve_blend.is_finite() || self.curve_blend < 0.0 || self.curve_blend > 1.0 {
            return Err(ClipperError::InvalidCurveBlend);
        }
        let max_cutoff = 0.45 * self.sample_rate_hz;
        if !self.dc_cutoff_hz.is_finite()
            || self.dc_cutoff_hz < 1.0
            || self.dc_cutoff_hz > 200.0
            || self.dc_cutoff_hz >= max_cutoff
        {
            return Err(ClipperError::InvalidDcCutoffHz);
        }
        if !self.bias.is_finite() || self.bias < -0.5 || self.bias > 0.5 {
            return Err(ClipperError::InvalidBias);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(ClipperError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < -24.0
            || self.output_trim_db > 24.0
        {
            return Err(ClipperError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipperTelemetry {
    pub input_peak: f64,
    pub output_peak: f64,
    pub max_gain_reduction_db: f64,
    pub dc_estimate: f64,
    pub knee_active_samples: u64,
    pub total_samples: u64,
}

impl Default for ClipperTelemetry {
    fn default() -> Self {
        Self {
            input_peak: 0.0,
            output_peak: 0.0,
            max_gain_reduction_db: 0.0,
            dc_estimate: 0.0,
            knee_active_samples: 0,
            total_samples: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DcBlockerState {
    x1: f64,
    y1: f64,
    x2: f64,
    y2: f64,
    coeff: f64,
    dc_ema: f64,
    ema_alpha: f64,
}

impl Default for DcBlockerState {
    fn default() -> Self {
        Self {
            x1: 0.0,
            y1: 0.0,
            x2: 0.0,
            y2: 0.0,
            coeff: 0.998_69,
            dc_ema: 0.0,
            ema_alpha: 0.001,
        }
    }
}

impl DcBlockerState {
    pub fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let ratio = (2.0 * PI * cutoff_hz) / sample_rate_hz;
        let r = exp_f64(-ratio);
        self.coeff = r.clamp(0.0, 0.999_99);
        self.ema_alpha = (1.0 - self.coeff).clamp(1.0e-5, 0.1);
    }

    pub fn coefficient(&self) -> f64 {
        self.coeff
    }

    pub fn dc_estimate(&self) -> f64 {
        self.dc_ema
    }

    pub fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
        self.x2 = 0.0;
        self.y2 = 0.0;
        self.dc_ema = 0.0;
    }

    pub fn process(&mut self, input: f64, topology: DcBlockTopology) -> f64 {
        let x = sanitize(input);
        let mut s1 = x - self.x1 + self.coeff * self.y1;
        if s1.abs() < DENORMAL_FLOOR {
            s1 = 0.0;
        }
        self.x1 = x;
        self.y1 = s1;

        let out = match topology {
            DcBlockTopology::FirstOrder => s1,
            DcBlockTopology::SecondOrder => {
                let mut s2 = s1 - self.x2 + self.coeff * self.y2;
                if s2.abs() < DENORMAL_FLOOR {
                    s2 = 0.0;
                }
                self.x2 = s1;
                self.y2 = s2;
                s2
            }
        };

        self.dc_ema += self.ema_alpha * (out - self.dc_ema);
        if self.dc_ema.abs() < DENORMAL_FLOOR {
            self.dc_ema = 0.0;
        }
        out
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ClipperCoeffs {
    drive_lin: f64,
    threshold_lin: f64,
    knee_lin: f64,
    knee_start_lin: f64,
    trim_lin: f64,
}

impl ClipperCoeffs {
    fn from_params(params: &ClipperParams) -> Self {
        let drive_lin = db_to_linear(params.drive_db);
        let threshold_lin = db_to_linear(params.threshold_db);
        let knee_lin = threshold_lin * params.knee_width;
        let knee_start_lin = (threshold_lin - knee_lin).max(0.0);
        let trim_lin = db_to_linear(params.output_trim_db);
        Self {
            drive_lin,
            threshold_lin,
            knee_lin,
            knee_start_lin,
            trim_lin,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftClipperChannel {
    params: ClipperParams,
    coeffs: ClipperCoeffs,
    dc_blocker: DcBlockerState,
    telemetry: ClipperTelemetry,
}

impl SoftClipperChannel {
    pub fn new(params: ClipperParams) -> Result<Self, ClipperError> {
        params.validate()?;
        let coeffs = ClipperCoeffs::from_params(&params);
        let mut dc_blocker = DcBlockerState::default();
        dc_blocker.set_cutoff(params.dc_cutoff_hz, params.sample_rate_hz);
        Ok(Self {
            params,
            coeffs,
            dc_blocker,
            telemetry: ClipperTelemetry::default(),
        })
    }

    pub fn params(&self) -> &ClipperParams {
        &self.params
    }

    pub fn set_params(&mut self, params: ClipperParams) -> Result<(), ClipperError> {
        params.validate()?;
        self.coeffs = ClipperCoeffs::from_params(&params);
        self.dc_blocker
            .set_cutoff(params.dc_cutoff_hz, params.sample_rate_hz);
        self.params = params;
        Ok(())
    }

    pub fn dc_coefficient(&self) -> f64 {
        self.dc_blocker.coefficient()
    }

    pub fn telemetry(&self) -> ClipperTelemetry {
        self.telemetry
    }

    pub fn reset(&mut self) {
        self.dc_blocker.reset();
        self.telemetry = ClipperTelemetry::default();
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = ClipperTelemetry::default();
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = sanitize(input);
        let driven = dry * self.coeffs.drive_lin + self.params.bias;
        let abs_in = driven.abs();
        let abs_dry = dry.abs();
        if abs_dry > self.telemetry.input_peak {
            self.telemetry.input_peak = abs_dry;
        }

        let (clipped, knee_active) = shape_symmetric(
            driven,
            self.coeffs.threshold_lin,
            self.coeffs.knee_lin,
            self.coeffs.knee_start_lin,
            self.params.curve_mode,
            self.params.curve_blend,
        );

        let dc_cleaned = if self.params.dc_block_enabled {
            self.dc_blocker
                .process(clipped, self.params.dc_block_topology)
        } else {
            clipped
        };

        let mixed = dry + (dc_cleaned - dry) * self.params.mix;
        let out = sanitize(mixed * self.coeffs.trim_lin);
        let abs_out = out.abs();

        if abs_out > self.telemetry.output_peak {
            self.telemetry.output_peak = abs_out;
        }
        if knee_active {
            self.telemetry.knee_active_samples =
                self.telemetry.knee_active_samples.saturating_add(1);
            let abs_clip = clipped.abs();
            if abs_in > MIN_LINEAR && abs_clip < abs_in {
                let gr_db = linear_to_db(abs_in / abs_clip.max(MIN_LINEAR));
                if gr_db > self.telemetry.max_gain_reduction_db {
                    self.telemetry.max_gain_reduction_db = gr_db;
                }
            }
        }
        self.telemetry.dc_estimate = self.dc_blocker.dc_estimate();
        self.telemetry.total_samples = self.telemetry.total_samples.saturating_add(1);
        out
    }

    pub fn process_block(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StereoSoftClipper {
    left: SoftClipperChannel,
    right: SoftClipperChannel,
}

impl StereoSoftClipper {
    pub fn new(params: ClipperParams) -> Result<Self, ClipperError> {
        let left = SoftClipperChannel::new(params)?;
        let right = SoftClipperChannel::new(params)?;
        Ok(Self { left, right })
    }

    pub fn params(&self) -> &ClipperParams {
        self.left.params()
    }

    pub fn set_params(&mut self, params: ClipperParams) -> Result<(), ClipperError> {
        params.validate()?;
        self.left.set_params(params)?;
        self.right.set_params(params)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn reset_telemetry(&mut self) {
        self.left.reset_telemetry();
        self.right.reset_telemetry();
    }

    pub fn left_telemetry(&self) -> ClipperTelemetry {
        self.left.telemetry()
    }

    pub fn right_telemetry(&self) -> ClipperTelemetry {
        self.right.telemetry()
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        (
            self.left.process_sample(left),
            self.right.process_sample(right),
        )
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ClipperError> {
        if left.len() != right.len() {
            return Err(ClipperError::ChannelMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            *l = self.left.process_sample(*l);
            *r = self.right.process_sample(*r);
        }
        Ok(())
    }
}

pub fn shape_sample(
    input: f64,
    threshold_lin: f64,
    knee_width: f64,
    curve_mode: ClipCurveMode,
    curve_blend: f64,
) -> f64 {
    let x = sanitize(input);
    let thresh = sanitize(threshold_lin).max(MIN_LINEAR);
    let w = sanitize(knee_width).clamp(0.0, 1.0);
    let blend = sanitize(curve_blend).clamp(0.0, 1.0);
    let knee = thresh * w;
    let knee_start = (thresh - knee).max(0.0);
    let (out, _) = shape_symmetric(x, thresh, knee, knee_start, curve_mode, blend);
    out
}

fn shape_symmetric(
    input: f64,
    threshold: f64,
    knee: f64,
    knee_start: f64,
    mode: ClipCurveMode,
    blend: f64,
) -> (f64, bool) {
    let mag = input.abs();
    if mag <= knee_start {
        return (input, false);
    }
    let sign = if input < 0.0 { -1.0 } else { 1.0 };
    if knee <= MIN_KNEE_WIDTH {
        return (sign * mag.min(threshold), true);
    }
    let excess = mag - knee_start;
    let shaped_mag = match mode {
        ClipCurveMode::Cubic => cubic_knee_mag(excess, knee_start, knee, threshold),
        ClipCurveMode::Arctan => atan_knee_mag(excess, knee_start, knee, threshold),
        ClipCurveMode::Hybrid => {
            let c = cubic_knee_mag(excess, knee_start, knee, threshold);
            let a = atan_knee_mag(excess, knee_start, knee, threshold);
            c + (a - c) * blend
        }
    };
    (sign * shaped_mag.clamp(0.0, threshold), true)
}

fn cubic_knee_mag(excess: f64, knee_start: f64, knee: f64, threshold: f64) -> f64 {
    let scale = 1.5 * knee;
    let u = excess / scale;
    if u >= 1.0 {
        threshold
    } else {
        knee_start + scale * (u - (u * u * u) / 3.0)
    }
}

fn atan_knee_mag(excess: f64, knee_start: f64, knee: f64, _threshold: f64) -> f64 {
    let k = FRAC_PI_2 / knee;
    knee_start + (knee / FRAC_PI_2) * atan_f64(k * excess)
}

fn sanitize(x: f64) -> f64 {
    if x.is_finite() { x } else { 0.0 }
}

pub fn db_to_linear(db: f64) -> f64 {
    exp_f64(sanitize(db) * LN10_OVER_20)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let clamped = sanitize(linear).max(MIN_LINEAR);
    20.0 * ln_f64(clamped) / LN10
}

pub fn atan_f64(x: f64) -> f64 {
    if !x.is_finite() {
        if x.is_sign_positive() {
            return FRAC_PI_2;
        }
        if x.is_sign_negative() {
            return -FRAC_PI_2;
        }
        return 0.0;
    }
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let mut a = x.abs();
    let invert = a > 1.0;
    if invert {
        a = 1.0 / a;
    }
    let shift = a > TAN_PI_12;
    let t = if shift {
        (a - TAN_PI_6) / (1.0 + TAN_PI_6 * a)
    } else {
        a
    };
    let t2 = t * t;
    let mut term = t;
    let mut sum = t;
    let mut k = 1u32;
    while k <= 19 {
        term = -term * t2;
        let next = term / f64::from(2 * k + 1);
        sum += next;
        if next.abs() < 1.0e-16 {
            break;
        }
        k += 1;
    }
    if shift {
        sum += FRAC_PI_6;
    }
    if invert {
        sum = FRAC_PI_2 - sum;
    }
    sign * sum
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() { f64::MAX } else { 0.0 };
    }
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let k_f = (x / LN2) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = k_f as i32;
    let r = x - f64::from(k) * LN2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1u32;
    while n <= 20 {
        term *= r / f64::from(n);
        sum += term;
        if term.abs() < 1.0e-16 {
            break;
        }
        n += 1;
    }
    scale_pow2(sum, k)
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -700.0;
    }
    let mut m = x;
    let mut k = 0i32;
    while m >= SQRT2 {
        m *= 0.5;
        k += 1;
    }
    while m < INV_SQRT2 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1u32;
    while n <= 25 {
        term *= y2;
        let next = term / f64::from(2 * n + 1);
        sum += next;
        if next.abs() < 1.0e-16 {
            break;
        }
        n += 1;
    }
    2.0 * sum + f64::from(k) * LN2
}

fn scale_pow2(mut value: f64, exp: i32) -> f64 {
    if exp >= 0 {
        let mut remaining = exp;
        while remaining > 0 {
            value *= 2.0;
            remaining -= 1;
        }
    } else {
        let mut remaining = -exp;
        while remaining > 0 {
            value *= 0.5;
            remaining -= 1;
        }
    }
    value
}

#[cfg(test)]
mod tests;
