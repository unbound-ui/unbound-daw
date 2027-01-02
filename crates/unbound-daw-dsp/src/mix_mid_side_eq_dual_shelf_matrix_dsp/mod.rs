#![cfg_attr(not(test), no_std)]

use core::f64::consts::{LN_2, LN_10, PI, SQRT_2, TAU};
use core::fmt;

const MIN_SAMPLE_RATE: f64 = 8_000.0;
const MAX_SAMPLE_RATE: f64 = 384_000.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MAX_GAIN_DB: f64 = 24.0;
const MIN_SLOPE: f64 = 0.1;
const MAX_SLOPE: f64 = 4.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_WIDTH: f64 = 0.0;
const MAX_WIDTH: f64 = 4.0;
const ZERO_GAIN_EPS: f64 = 1e-6;
const DENORM_EPS: f64 = 1e-30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixMode {
    EqualPower,
    HalfSum,
    Pure,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShelfKind {
    LowShelf,
    HighShelf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseMode {
    MatchedAllPass,
    ZeroGainBypass,
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShelfParams {
    pub freq_hz: f64,
    pub gain_db: f64,
    pub slope: f64,
}

impl ShelfParams {
    pub fn neutral(freq_hz: f64) -> Self {
        Self {
            freq_hz,
            gain_db: 0.0,
            slope: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidSideShelfConfig {
    pub sample_rate_hz: f64,
    pub matrix_mode: MatrixMode,
    pub phase_mode: PhaseMode,
    pub mid_low: ShelfParams,
    pub mid_high: ShelfParams,
    pub side_low: ShelfParams,
    pub side_high: ShelfParams,
    pub mid_trim_db: f64,
    pub side_trim_db: f64,
    pub stereo_width: f64,
}

impl MidSideShelfConfig {
    pub fn neutral(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            matrix_mode: MatrixMode::EqualPower,
            phase_mode: PhaseMode::MatchedAllPass,
            mid_low: ShelfParams::neutral(120.0),
            mid_high: ShelfParams::neutral(8_000.0),
            side_low: ShelfParams::neutral(160.0),
            side_high: ShelfParams::neutral(10_000.0),
            mid_trim_db: 0.0,
            side_trim_db: 0.0,
            stereo_width: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), MidSideShelfError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE
            || self.sample_rate_hz > MAX_SAMPLE_RATE
        {
            return Err(MidSideShelfError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.5;
        validate_shelf(self.mid_low, nyquist)?;
        validate_shelf(self.mid_high, nyquist)?;
        validate_shelf(self.side_low, nyquist)?;
        validate_shelf(self.side_high, nyquist)?;
        if !self.mid_trim_db.is_finite() || self.mid_trim_db.abs() > MAX_TRIM_DB {
            return Err(MidSideShelfError::InvalidTrim);
        }
        if !self.side_trim_db.is_finite() || self.side_trim_db.abs() > MAX_TRIM_DB {
            return Err(MidSideShelfError::InvalidTrim);
        }
        if !self.stereo_width.is_finite()
            || self.stereo_width < MIN_WIDTH
            || self.stereo_width > MAX_WIDTH
        {
            return Err(MidSideShelfError::InvalidWidth);
        }
        Ok(())
    }
}

fn validate_shelf(params: ShelfParams, nyquist: f64) -> Result<(), MidSideShelfError> {
    if !params.freq_hz.is_finite()
        || params.freq_hz < MIN_FREQ_HZ
        || params.freq_hz >= nyquist * 0.98
    {
        return Err(MidSideShelfError::InvalidFrequency);
    }
    if !params.gain_db.is_finite() || params.gain_db.abs() > MAX_GAIN_DB {
        return Err(MidSideShelfError::InvalidGain);
    }
    if !params.slope.is_finite() || params.slope < MIN_SLOPE || params.slope > MAX_SLOPE {
        return Err(MidSideShelfError::InvalidSlope);
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidSideShelfError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidGain,
    InvalidSlope,
    InvalidTrim,
    InvalidWidth,
    BufferLengthMismatch,
}

impl MidSideShelfError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidFrequency => "搁架频率无效，必须在 10 Hz 至奈奎斯特频率的 0.98 倍以内",
            Self::InvalidGain => "搁架增益无效，必须在 -24 dB 至 +24 dB 之间",
            Self::InvalidSlope => "搁架斜率无效，必须在 0.1 至 4.0 之间",
            Self::InvalidTrim => "通道微调增益无效，必须在 -24 dB 至 +24 dB 之间",
            Self::InvalidWidth => "立体声宽度无效，必须在 0.0 至 4.0 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for MidSideShelfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct MidSideShelfTelemetry {
    pub mid_rms: f64,
    pub side_rms: f64,
    pub left_peak: f64,
    pub right_peak: f64,
    pub phase_correlation: f64,
    pub processed_frames: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    bypass: bool,
}

impl BiquadCoeffs {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            bypass: true,
        }
    }

    fn from_shelf(kind: ShelfKind, params: ShelfParams, sample_rate_hz: f64) -> Self {
        if params.gain_db.abs() < ZERO_GAIN_EPS {
            return Self::identity();
        }
        let a_lin = pow10_f64(params.gain_db / 40.0);
        let w0 = TAU * params.freq_hz / sample_rate_hz;
        let cos_w0 = cos_f64(w0);
        let sin_w0 = sin_f64(w0);
        let inv_a = 1.0 / a_lin;
        let term = (a_lin + inv_a) * (1.0 / params.slope - 1.0) + 2.0;
        let alpha = sin_w0 * 0.5 * sqrt_f64(term.max(0.0));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_lin) * alpha;

        let (b0, b1, b2, a0, a1, a2) = match kind {
            ShelfKind::LowShelf => (
                a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha),
                2.0 * a_lin * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0),
                a_lin * ((a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha),
                (a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha,
                -2.0 * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0),
                (a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha,
            ),
            ShelfKind::HighShelf => (
                a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha),
                -2.0 * a_lin * ((a_lin - 1.0) + (a_lin + 1.0) * cos_w0),
                a_lin * ((a_lin + 1.0) + (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha),
                (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 + two_sqrt_a_alpha,
                2.0 * ((a_lin - 1.0) - (a_lin + 1.0) * cos_w0),
                (a_lin + 1.0) - (a_lin - 1.0) * cos_w0 - two_sqrt_a_alpha,
            ),
        };

        let inv_a0 = 1.0 / a0;
        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
            bypass: false,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        if self.coeffs.bypass {
            return x;
        }
        let y = self.coeffs.b0 * x + self.z1;
        let z1_next = self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2;
        let z2_next = self.coeffs.b2 * x - self.coeffs.a2 * y;
        self.z1 = sanitize_denorm(z1_next);
        self.z2 = sanitize_denorm(z2_next);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct AllPassFilter {
    coeff: f64,
    active: bool,
    x1: f64,
    y1: f64,
}

impl AllPassFilter {
    fn new(freq_hz: f64, sample_rate_hz: f64, active: bool) -> Self {
        let mut ap = Self {
            coeff: 0.0,
            active: false,
            x1: 0.0,
            y1: 0.0,
        };
        ap.update(freq_hz, sample_rate_hz, active);
        ap
    }

    fn update(&mut self, freq_hz: f64, sample_rate_hz: f64, active: bool) {
        self.active = active;
        if !active {
            self.coeff = 0.0;
            return;
        }
        let w = (PI * freq_hz / sample_rate_hz).clamp(1e-4, PI * 0.49);
        let t = tan_f64(w);
        self.coeff = (t - 1.0) / (t + 1.0);
    }

    fn reset(&mut self) {
        self.x1 = 0.0;
        self.y1 = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        if !self.active {
            return x;
        }
        let y = self.coeff * x + self.x1 - self.coeff * self.y1;
        self.x1 = sanitize_denorm(x);
        self.y1 = sanitize_denorm(y);
        y
    }
}

#[derive(Debug, Clone)]
pub struct MidSideShelfProcessor {
    config: MidSideShelfConfig,
    encode_scale: f64,
    decode_scale: f64,
    mid_gain: f64,
    side_gain: f64,
    mid_low_filter: BiquadFilter,
    mid_high_filter: BiquadFilter,
    side_low_filter: BiquadFilter,
    side_high_filter: BiquadFilter,
    mid_phase_align: AllPassFilter,
    side_phase_align: AllPassFilter,
    mid_sq_sum: f64,
    side_sq_sum: f64,
    lr_prod_sum: f64,
    left_sq_sum: f64,
    right_sq_sum: f64,
    left_peak: f64,
    right_peak: f64,
    processed_frames: u64,
}

impl MidSideShelfProcessor {
    pub fn new(config: MidSideShelfConfig) -> Result<Self, MidSideShelfError> {
        config.validate()?;
        let (encode_scale, decode_scale) = matrix_scales(config.matrix_mode);
        let mid_gain = db_to_linear(config.mid_trim_db);
        let side_gain = db_to_linear(config.side_trim_db) * config.stereo_width;
        let phase_active = config.phase_mode == PhaseMode::MatchedAllPass;
        let mid_low_active = phase_active && config.mid_low.gain_db.abs() >= ZERO_GAIN_EPS;
        let side_low_active = phase_active && config.side_low.gain_db.abs() >= ZERO_GAIN_EPS;

        let mid_low_coeffs = if config.phase_mode == PhaseMode::ZeroGainBypass
            && config.mid_low.gain_db.abs() < ZERO_GAIN_EPS
        {
            BiquadCoeffs::identity()
        } else {
            BiquadCoeffs::from_shelf(ShelfKind::LowShelf, config.mid_low, config.sample_rate_hz)
        };
        let mid_high_coeffs = if config.phase_mode == PhaseMode::ZeroGainBypass
            && config.mid_high.gain_db.abs() < ZERO_GAIN_EPS
        {
            BiquadCoeffs::identity()
        } else {
            BiquadCoeffs::from_shelf(ShelfKind::HighShelf, config.mid_high, config.sample_rate_hz)
        };
        let side_low_coeffs = if config.phase_mode == PhaseMode::ZeroGainBypass
            && config.side_low.gain_db.abs() < ZERO_GAIN_EPS
        {
            BiquadCoeffs::identity()
        } else {
            BiquadCoeffs::from_shelf(ShelfKind::LowShelf, config.side_low, config.sample_rate_hz)
        };
        let side_high_coeffs = if config.phase_mode == PhaseMode::ZeroGainBypass
            && config.side_high.gain_db.abs() < ZERO_GAIN_EPS
        {
            BiquadCoeffs::identity()
        } else {
            BiquadCoeffs::from_shelf(
                ShelfKind::HighShelf,
                config.side_high,
                config.sample_rate_hz,
            )
        };

        Ok(Self {
            config,
            encode_scale,
            decode_scale,
            mid_gain,
            side_gain,
            mid_low_filter: BiquadFilter::new(mid_low_coeffs),
            mid_high_filter: BiquadFilter::new(mid_high_coeffs),
            side_low_filter: BiquadFilter::new(side_low_coeffs),
            side_high_filter: BiquadFilter::new(side_high_coeffs),
            mid_phase_align: AllPassFilter::new(
                config.side_low.freq_hz,
                config.sample_rate_hz,
                side_low_active && !mid_low_active,
            ),
            side_phase_align: AllPassFilter::new(
                config.mid_low.freq_hz,
                config.sample_rate_hz,
                mid_low_active && !side_low_active,
            ),
            mid_sq_sum: 0.0,
            side_sq_sum: 0.0,
            lr_prod_sum: 0.0,
            left_sq_sum: 0.0,
            right_sq_sum: 0.0,
            left_peak: 0.0,
            right_peak: 0.0,
            processed_frames: 0,
        })
    }

    pub fn config(&self) -> MidSideShelfConfig {
        self.config
    }

    pub fn set_config(&mut self, config: MidSideShelfConfig) -> Result<(), MidSideShelfError> {
        config.validate()?;
        let (encode_scale, decode_scale) = matrix_scales(config.matrix_mode);
        self.config = config;
        self.encode_scale = encode_scale;
        self.decode_scale = decode_scale;
        self.mid_gain = db_to_linear(config.mid_trim_db);
        self.side_gain = db_to_linear(config.side_trim_db) * config.stereo_width;
        self.mid_low_filter.set_coeffs(BiquadCoeffs::from_shelf(
            ShelfKind::LowShelf,
            config.mid_low,
            config.sample_rate_hz,
        ));
        self.mid_high_filter.set_coeffs(BiquadCoeffs::from_shelf(
            ShelfKind::HighShelf,
            config.mid_high,
            config.sample_rate_hz,
        ));
        self.side_low_filter.set_coeffs(BiquadCoeffs::from_shelf(
            ShelfKind::LowShelf,
            config.side_low,
            config.sample_rate_hz,
        ));
        self.side_high_filter.set_coeffs(BiquadCoeffs::from_shelf(
            ShelfKind::HighShelf,
            config.side_high,
            config.sample_rate_hz,
        ));
        let phase_active = config.phase_mode == PhaseMode::MatchedAllPass;
        let mid_low_active = phase_active && config.mid_low.gain_db.abs() >= ZERO_GAIN_EPS;
        let side_low_active = phase_active && config.side_low.gain_db.abs() >= ZERO_GAIN_EPS;
        self.mid_phase_align.update(
            config.side_low.freq_hz,
            config.sample_rate_hz,
            side_low_active && !mid_low_active,
        );
        self.side_phase_align.update(
            config.mid_low.freq_hz,
            config.sample_rate_hz,
            mid_low_active && !side_low_active,
        );
        Ok(())
    }

    pub fn reset(&mut self) {
        self.mid_low_filter.reset();
        self.mid_high_filter.reset();
        self.side_low_filter.reset();
        self.side_high_filter.reset();
        self.mid_phase_align.reset();
        self.side_phase_align.reset();
        self.mid_sq_sum = 0.0;
        self.side_sq_sum = 0.0;
        self.lr_prod_sum = 0.0;
        self.left_sq_sum = 0.0;
        self.right_sq_sum = 0.0;
        self.left_peak = 0.0;
        self.right_peak = 0.0;
        self.processed_frames = 0;
    }

    pub fn matrix_encode(&self, left: f64, right: f64) -> (f64, f64) {
        let mid = (left + right) * self.encode_scale;
        let side = (left - right) * self.encode_scale;
        (mid, side)
    }

    pub fn matrix_decode(&self, mid: f64, side: f64) -> (f64, f64) {
        let left = (mid + side) * self.decode_scale;
        let right = (mid - side) * self.decode_scale;
        (left, right)
    }

    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let (mid_in, side_in) = self.matrix_encode(left, right);
        let mut mid = self.mid_low_filter.process(mid_in);
        mid = self.mid_high_filter.process(mid);
        mid = self.mid_phase_align.process(mid) * self.mid_gain;

        let mut side = self.side_low_filter.process(side_in);
        side = self.side_high_filter.process(side);
        side = self.side_phase_align.process(side) * self.side_gain;

        let (out_l, out_r) = self.matrix_decode(mid, side);
        self.mid_sq_sum += mid * mid;
        self.side_sq_sum += side * side;
        self.lr_prod_sum += out_l * out_r;
        self.left_sq_sum += out_l * out_l;
        self.right_sq_sum += out_r * out_r;
        let abs_l = out_l.abs();
        let abs_r = out_r.abs();
        if abs_l > self.left_peak {
            self.left_peak = abs_l;
        }
        if abs_r > self.right_peak {
            self.right_peak = abs_r;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_buffer(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), MidSideShelfError> {
        if left.len() != right.len() {
            return Err(MidSideShelfError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> MidSideShelfTelemetry {
        if self.processed_frames == 0 {
            return MidSideShelfTelemetry::default();
        }
        let n = self.processed_frames as f64;
        let denom = sqrt_f64(self.left_sq_sum * self.right_sq_sum);
        let correlation = if denom > 1e-18 {
            (self.lr_prod_sum / denom).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        MidSideShelfTelemetry {
            mid_rms: sqrt_f64(self.mid_sq_sum / n),
            side_rms: sqrt_f64(self.side_sq_sum / n),
            left_peak: self.left_peak,
            right_peak: self.right_peak,
            phase_correlation: correlation,
            processed_frames: self.processed_frames,
        }
    }
}

fn matrix_scales(mode: MatrixMode) -> (f64, f64) {
    match mode {
        MatrixMode::EqualPower => {
            let s = 1.0 / SQRT_2;
            (s, s)
        }
        MatrixMode::HalfSum => (0.5, 1.0),
        MatrixMode::Pure => (1.0, 0.5),
    }
}

fn sanitize_denorm(x: f64) -> f64 {
    if x.abs() < DENORM_EPS { 0.0 } else { x }
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5) as i64 as f64
    } else {
        (x - 0.5) as i64 as f64
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut g = if x >= 1.0 { x * 0.5 } else { 1.0 };
    let mut i = 0;
    while i < 20 {
        let next = 0.5 * (g + x / g);
        if (next - g).abs() <= 1e-15 * next {
            return next;
        }
        g = next;
        i += 1;
    }
    g
}

fn wrap_pi(mut x: f64) -> f64 {
    let k = round_f64(x / TAU);
    x -= k * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    x
}

fn sin_f64(x: f64) -> f64 {
    let mut r = wrap_pi(x);
    let sign = if r < 0.0 {
        r = -r;
        -1.0
    } else {
        1.0
    };
    if r > PI * 0.5 {
        r = PI - r;
    }
    let r2 = r * r;
    let poly = r
        * (1.0
            + r2 * (-1.0 / 6.0
                + r2 * (1.0 / 120.0
                    + r2 * (-1.0 / 5_040.0 + r2 * (1.0 / 362_880.0 - r2 / 39_916_800.0)))));
    sign * poly
}

fn cos_f64(x: f64) -> f64 {
    let mut r = wrap_pi(x).abs();
    let sign = if r > PI * 0.5 {
        r = PI - r;
        -1.0
    } else {
        1.0
    };
    let r2 = r * r;
    let poly = 1.0
        + r2 * (-0.5
            + r2 * (1.0 / 24.0 + r2 * (-1.0 / 720.0 + r2 * (1.0 / 40_320.0 - r2 / 3_628_800.0))));
    sign * poly
}

fn tan_f64(x: f64) -> f64 {
    let c = cos_f64(x);
    if c.abs() < 1e-12 {
        return if sin_f64(x) >= 0.0 { 1e12 } else { -1e12 };
    }
    sin_f64(x) / c
}

fn exp_f64(x: f64) -> f64 {
    let clamped = x.clamp(-20.0, 20.0);
    let k = round_f64(clamped / LN_2);
    let r = clamped - k * LN_2;
    let r2 = r * r;
    let exp_r = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0 + r * (1.0 / 120.0 + r * (1.0 / 720.0 + r / 5_040.0)))));
    let mut scale = 1.0;
    let steps = k as i32;
    if steps > 0 {
        let mut i = 0;
        while i < steps {
            scale *= 2.0;
            i += 1;
        }
    } else if steps < 0 {
        let mut i = 0;
        while i < -steps {
            scale *= 0.5;
            i += 1;
        }
    }
    exp_r * scale
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub fn db_to_linear(db: f64) -> f64 {
    pow10_f64(db / 20.0)
}

#[cfg(test)]
mod tests;
