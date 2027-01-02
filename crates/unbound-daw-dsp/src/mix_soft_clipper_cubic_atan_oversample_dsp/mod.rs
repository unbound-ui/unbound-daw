#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_DRIVE_DB: f32 = -24.0;
const MAX_DRIVE_DB: f32 = 36.0;
const MIN_CEILING_DB: f32 = -24.0;
const MAX_CEILING_DB: f32 = 0.0;
const MIN_ASYMMETRY: f32 = -1.0;
const MAX_ASYMMETRY: f32 = 1.0;
const MIN_BIAS_DC: f32 = -0.5;
const MAX_BIAS_DC: f32 = 0.5;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 24.0;
const MIN_MIX: f32 = 0.0;
const MAX_MIX: f32 = 1.0;
const MIN_AUTO_GAIN_SMOOTH_MS: f32 = 5.0;
const MAX_AUTO_GAIN_SMOOTH_MS: f32 = 500.0;
const DC_BLOCK_CUTOFF_HZ: f32 = 15.0;
const EPS_LINEAR: f32 = 1.0e-6;
const PI: f32 = core::f32::consts::PI;
const FRAC_PI_2: f32 = core::f32::consts::FRAC_PI_2;
const FRAC_PI_6: f32 = core::f32::consts::FRAC_PI_6;
const FRAC_2_PI: f32 = core::f32::consts::FRAC_2_PI;
const LN_2: f32 = core::f32::consts::LN_2;
const LOG2_10_OVER_20: f32 = 0.166_096_4;
const LOG10_2: f32 = 0.301_03;
const TAN_PI_6: f32 = 0.577_350_26;
const TAN_PI_12: f32 = 0.267_949_2;
const FIR_TAPS: usize = 15;
const MAX_OVERSAMPLE: usize = 4;

const HALFBAND_15: [f32; FIR_TAPS] = [
    -0.004_961_8,
    0.0,
    0.021_966_6,
    0.0,
    -0.075_324_4,
    0.0,
    0.308_319_6,
    0.5,
    0.308_319_6,
    0.0,
    -0.075_324_4,
    0.0,
    0.021_966_6,
    0.0,
    -0.004_961_8,
];

#[inline]
fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7fff_ffff)
}

#[inline]
fn clamp_f32(x: f32, lo: f32, hi: f32) -> f32 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

#[inline]
fn floor_i32(x: f32) -> i32 {
    let t = x as i32;
    if (t as f32) > x { t - 1 } else { t }
}

#[inline]
fn pow2_f32(x: f32) -> f32 {
    let clamped = clamp_f32(sanitize_f32(x), -126.0, 126.0);
    let k = floor_i32(clamped + 0.5);
    let f = clamped - (k as f32);
    let u = f * LN_2;
    let u2 = u * u;
    let u3 = u2 * u;
    let u4 = u2 * u2;
    let u5 = u4 * u;
    let frac = 1.0 + u + 0.5 * u2 + (1.0 / 6.0) * u3 + (1.0 / 24.0) * u4 + (1.0 / 120.0) * u5;
    let exp_bits = ((k + 127) as u32) << 23;
    let scale = f32::from_bits(exp_bits);
    frac * scale
}

#[inline]
fn exp_f32(x: f32) -> f32 {
    pow2_f32(x / LN_2)
}

#[inline]
fn log2_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -20.0;
    }
    let bits = x.to_bits();
    let exp = (((bits >> 23) & 0xff) as i32) - 127;
    let mut mant = f32::from_bits((bits & 0x007f_ffff) | 0x3f80_0000);
    let mut e = exp as f32;
    if mant > 1.414_213_5 {
        mant *= 0.5;
        e += 1.0;
    }
    let y = (mant - 1.0) / (mant + 1.0);
    let y2 = y * y;
    let poly =
        2.0 * y * (1.0 + y2 * (1.0 / 3.0 + y2 * (1.0 / 5.0 + y2 * (1.0 / 7.0 + y2 * (1.0 / 9.0)))));
    e + poly / LN_2
}

#[inline]
fn sqrt_f32(x: f32) -> f32 {
    let s = sanitize_f32(x);
    if s <= 0.0 {
        return 0.0;
    }
    let mut g = f32::from_bits(0x1fbd_1df5 + (s.to_bits() >> 1));
    g = 0.5 * (g + s / g);
    g = 0.5 * (g + s / g);
    g = 0.5 * (g + s / g);
    g = 0.5 * (g + s / g);
    g
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    pow2_f32(db * LOG2_10_OVER_20)
}

#[inline]
fn linear_to_db(lin: f32) -> f32 {
    let clamped = max_f32(sanitize_f32(abs_f32(lin)), EPS_LINEAR);
    20.0 * log2_f32(clamped) * LOG10_2
}

#[inline]
fn atan_f32(x: f32) -> f32 {
    let mut v = sanitize_f32(x);
    let neg = v < 0.0;
    if neg {
        v = -v;
    }
    let mut invert = false;
    if v > 1.0 {
        v = 1.0 / v;
        invert = true;
    }
    let mut shift = false;
    if v > TAN_PI_12 {
        v = (v - TAN_PI_6) / (1.0 + v * TAN_PI_6);
        shift = true;
    }
    let v2 = v * v;
    let mut res = v
        * (0.999_999_2
            + v2 * (-0.333_298_5
                + v2 * (0.199_465_4
                    + v2 * (-0.139_085_3
                        + v2 * (0.096_420_0 + v2 * (-0.055_909_9 + v2 * 0.021_861_2))))));
    if shift {
        res += FRAC_PI_6;
    }
    if invert {
        res = FRAC_PI_2 - res;
    }
    if neg { -res } else { res }
}

#[inline]
fn cubic_soft_clip(x: f32) -> f32 {
    let u = clamp_f32(sanitize_f32(x) / 1.5, -1.0, 1.0);
    1.5 * (u - (u * u * u) / 3.0)
}

#[inline]
fn atan_soft_clip(x: f32) -> f32 {
    FRAC_2_PI * atan_f32(sanitize_f32(x) * FRAC_PI_2)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipCurveMode {
    CubicPolynomial,
    Arctangent,
    HybridBlend,
}

impl ClipCurveMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::CubicPolynomial => "三次多项式软削波",
            Self::Arctangent => "反正切软削波",
            Self::HybridBlend => "三次与反正切混合削波",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OversampleFactor {
    X1,
    X2,
    X4,
}

impl OversampleFactor {
    pub fn multiplier(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }

    pub fn latency_samples(self) -> usize {
        match self {
            Self::X1 => 0,
            Self::X2 => (FIR_TAPS - 1) / 2,
            Self::X4 => ((FIR_TAPS - 1) / 2) + ((FIR_TAPS - 1) / 4) + 1,
        }
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::X1 => "1倍无过采样",
            Self::X2 => "2倍线性相位过采样",
            Self::X4 => "4倍级联线性相位过采样",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AutoGainMode {
    Off,
    PeakMatched,
    RmsMatched,
}

impl AutoGainMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Off => "关闭自动增益补偿",
            Self::PeakMatched => "峰值自动增益补偿",
            Self::RmsMatched => "均方根自动增益补偿",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClipperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidCeilingDb,
    InvalidAsymmetry,
    InvalidBiasDc,
    InvalidCurveBlend,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidAutoGainSmoothMs,
    ChannelBufferMismatch,
}

impl ClipperError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出支持范围（需在 8000 Hz 至 384000 Hz 之间）",
            Self::InvalidDriveDb => "驱动增益超出允许范围（需在 -24 dB 至 +36 dB 之间）",
            Self::InvalidCeilingDb => "输出天花板超出允许范围（需在 -24 dB 至 0 dB 之间）",
            Self::InvalidAsymmetry => "非对称谐波偏置超出允许范围（需在 -1.0 至 1.0 之间）",
            Self::InvalidBiasDc => "直流偏置超出允许范围（需在 -0.5 至 0.5 之间）",
            Self::InvalidCurveBlend => "曲线混合系数超出允许范围（需在 0.0 至 1.0 之间）",
            Self::InvalidMix => "干湿混合比例超出允许范围（需在 0.0 至 1.0 之间）",
            Self::InvalidOutputTrimDb => "输出微调增益超出允许范围（需在 -24 dB 至 +24 dB 之间）",
            Self::InvalidAutoGainSmoothMs => {
                "自动增益平滑时间超出允许范围（需在 5 ms 至 500 ms 之间）"
            }
            Self::ChannelBufferMismatch => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for ClipperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoftClipperConfig {
    pub sample_rate_hz: f32,
    pub curve_mode: ClipCurveMode,
    pub curve_blend: f32,
    pub drive_db: f32,
    pub ceiling_db: f32,
    pub asymmetry: f32,
    pub bias_dc: f32,
    pub oversample_factor: OversampleFactor,
    pub auto_gain_mode: AutoGainMode,
    pub auto_gain_smooth_ms: f32,
    pub output_trim_db: f32,
    pub mix: f32,
    pub dc_blocker_enabled: bool,
}

impl Default for SoftClipperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            curve_mode: ClipCurveMode::CubicPolynomial,
            curve_blend: 0.5,
            drive_db: 0.0,
            ceiling_db: -0.3,
            asymmetry: 0.0,
            bias_dc: 0.0,
            oversample_factor: OversampleFactor::X2,
            auto_gain_mode: AutoGainMode::RmsMatched,
            auto_gain_smooth_ms: 80.0,
            output_trim_db: 0.0,
            mix: 1.0,
            dc_blocker_enabled: true,
        }
    }
}

impl SoftClipperConfig {
    pub fn validate(&self) -> Result<(), ClipperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(ClipperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(ClipperError::InvalidDriveDb);
        }
        if !self.ceiling_db.is_finite()
            || self.ceiling_db < MIN_CEILING_DB
            || self.ceiling_db > MAX_CEILING_DB
        {
            return Err(ClipperError::InvalidCeilingDb);
        }
        if !self.asymmetry.is_finite()
            || self.asymmetry < MIN_ASYMMETRY
            || self.asymmetry > MAX_ASYMMETRY
        {
            return Err(ClipperError::InvalidAsymmetry);
        }
        if !self.bias_dc.is_finite() || self.bias_dc < MIN_BIAS_DC || self.bias_dc > MAX_BIAS_DC {
            return Err(ClipperError::InvalidBiasDc);
        }
        if !self.curve_blend.is_finite() || self.curve_blend < 0.0 || self.curve_blend > 1.0 {
            return Err(ClipperError::InvalidCurveBlend);
        }
        if !self.mix.is_finite() || self.mix < MIN_MIX || self.mix > MAX_MIX {
            return Err(ClipperError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(ClipperError::InvalidOutputTrimDb);
        }
        if !self.auto_gain_smooth_ms.is_finite()
            || self.auto_gain_smooth_ms < MIN_AUTO_GAIN_SMOOTH_MS
            || self.auto_gain_smooth_ms > MAX_AUTO_GAIN_SMOOTH_MS
        {
            return Err(ClipperError::InvalidAutoGainSmoothMs);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ClipperTelemetry {
    pub input_peak_linear: f32,
    pub output_peak_linear: f32,
    pub input_rms_linear: f32,
    pub output_rms_linear: f32,
    pub max_gain_reduction_db: f32,
    pub auto_gain_compensation_db: f32,
    pub clipped_samples: u64,
    pub total_samples: u64,
    pub dc_offset_estimate: f32,
    pub even_harmonic_bias_ratio: f32,
    pub oversample_factor: OversampleFactor,
    pub latency_samples: usize,
}

impl Default for ClipperTelemetry {
    fn default() -> Self {
        Self {
            input_peak_linear: 0.0,
            output_peak_linear: 0.0,
            input_rms_linear: 0.0,
            output_rms_linear: 0.0,
            max_gain_reduction_db: 0.0,
            auto_gain_compensation_db: 0.0,
            clipped_samples: 0,
            total_samples: 0,
            dc_offset_estimate: 0.0,
            even_harmonic_bias_ratio: 0.0,
            oversample_factor: OversampleFactor::X2,
            latency_samples: OversampleFactor::X2.latency_samples(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct DcBlockerState {
    x_prev: f32,
    y_prev: f32,
    coeff: f32,
}

impl DcBlockerState {
    fn new(sample_rate_hz: f32) -> Self {
        let coeff = clamp_f32(
            1.0 - (2.0 * PI * DC_BLOCK_CUTOFF_HZ) / sample_rate_hz,
            0.9,
            0.999_9,
        );
        Self {
            x_prev: 0.0,
            y_prev: 0.0,
            coeff,
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.coeff = clamp_f32(
            1.0 - (2.0 * PI * DC_BLOCK_CUTOFF_HZ) / sample_rate_hz,
            0.9,
            0.999_9,
        );
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_f32(input);
        let y = sanitize_f32(x - self.x_prev + self.coeff * self.y_prev);
        self.x_prev = x;
        self.y_prev = y;
        y
    }
}

#[derive(Clone, Copy, Debug)]
struct HalfbandStage {
    up_hist: [f32; FIR_TAPS],
    up_pos: usize,
    down_hist: [f32; FIR_TAPS],
    down_pos: usize,
}

impl HalfbandStage {
    fn new() -> Self {
        Self {
            up_hist: [0.0; FIR_TAPS],
            up_pos: 0,
            down_hist: [0.0; FIR_TAPS],
            down_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.up_hist = [0.0; FIR_TAPS];
        self.up_pos = 0;
        self.down_hist = [0.0; FIR_TAPS];
        self.down_pos = 0;
    }

    fn push_and_convolve(hist: &mut [f32; FIR_TAPS], pos: &mut usize, sample: f32) -> f32 {
        hist[*pos] = sanitize_f32(sample);
        let mut acc = 0.0;
        let mut idx = *pos;
        for tap in &HALFBAND_15 {
            acc += hist[idx] * *tap;
            if idx == 0 {
                idx = FIR_TAPS - 1;
            } else {
                idx -= 1;
            }
        }
        *pos = (*pos + 1) % FIR_TAPS;
        sanitize_f32(acc)
    }

    fn upsample_2x(&mut self, x: f32) -> [f32; 2] {
        let s0 = 2.0 * Self::push_and_convolve(&mut self.up_hist, &mut self.up_pos, x);
        let s1 = 2.0 * Self::push_and_convolve(&mut self.up_hist, &mut self.up_pos, 0.0);
        [s0, s1]
    }

    fn downsample_2x(&mut self, s0: f32, s1: f32) -> f32 {
        let _ = Self::push_and_convolve(&mut self.down_hist, &mut self.down_pos, s0);
        Self::push_and_convolve(&mut self.down_hist, &mut self.down_pos, s1)
    }
}

#[derive(Clone, Copy, Debug)]
struct ChannelState {
    dc_blocker: DcBlockerState,
    stage1: HalfbandStage,
    stage2: HalfbandStage,
    dry_delay: [f32; FIR_TAPS],
    dry_pos: usize,
    in_env_sq: f32,
    out_env_sq: f32,
    in_peak_env: f32,
    out_peak_env: f32,
    auto_gain_lin: f32,
    dc_est: f32,
}

impl ChannelState {
    fn new(sample_rate_hz: f32) -> Self {
        Self {
            dc_blocker: DcBlockerState::new(sample_rate_hz),
            stage1: HalfbandStage::new(),
            stage2: HalfbandStage::new(),
            dry_delay: [0.0; FIR_TAPS],
            dry_pos: 0,
            in_env_sq: 0.0,
            out_env_sq: 0.0,
            in_peak_env: 0.0,
            out_peak_env: 0.0,
            auto_gain_lin: 1.0,
            dc_est: 0.0,
        }
    }

    fn reset(&mut self) {
        self.dc_blocker.reset();
        self.stage1.reset();
        self.stage2.reset();
        self.dry_delay = [0.0; FIR_TAPS];
        self.dry_pos = 0;
        self.in_env_sq = 0.0;
        self.out_env_sq = 0.0;
        self.in_peak_env = 0.0;
        self.out_peak_env = 0.0;
        self.auto_gain_lin = 1.0;
        self.dc_est = 0.0;
    }

    fn delay_dry(&mut self, sample: f32, latency: usize) -> f32 {
        let s = sanitize_f32(sample);
        if latency == 0 {
            return s;
        }
        let clamped_lat = if latency >= FIR_TAPS {
            FIR_TAPS - 1
        } else {
            latency
        };
        self.dry_delay[self.dry_pos] = s;
        let read_idx = (self.dry_pos + FIR_TAPS - clamped_lat) % FIR_TAPS;
        let out = self.dry_delay[read_idx];
        self.dry_pos = (self.dry_pos + 1) % FIR_TAPS;
        out
    }
}

#[derive(Clone, Debug)]
pub struct SoftClipperDsp {
    config: SoftClipperConfig,
    drive_lin: f32,
    ceiling_lin: f32,
    output_trim_lin: f32,
    env_coeff: f32,
    dc_est_coeff: f32,
    channels: [ChannelState; 2],
    telemetry: ClipperTelemetry,
    sum_in_sq: f64,
    sum_out_sq: f64,
}

impl SoftClipperDsp {
    pub fn new(config: SoftClipperConfig) -> Result<Self, ClipperError> {
        config.validate()?;
        let mut dsp = Self {
            config,
            drive_lin: 1.0,
            ceiling_lin: 1.0,
            output_trim_lin: 1.0,
            env_coeff: 0.99,
            dc_est_coeff: 0.999,
            channels: [
                ChannelState::new(config.sample_rate_hz),
                ChannelState::new(config.sample_rate_hz),
            ],
            telemetry: ClipperTelemetry::default(),
            sum_in_sq: 0.0,
            sum_out_sq: 0.0,
        };
        dsp.recompute_coefficients();
        dsp.telemetry.oversample_factor = config.oversample_factor;
        dsp.telemetry.latency_samples = config.oversample_factor.latency_samples();
        Ok(dsp)
    }

    pub fn config(&self) -> &SoftClipperConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: SoftClipperConfig) -> Result<(), ClipperError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        self.telemetry.oversample_factor = config.oversample_factor;
        self.telemetry.latency_samples = config.oversample_factor.latency_samples();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.channels[0].reset();
        self.channels[1].reset();
        self.sum_in_sq = 0.0;
        self.sum_out_sq = 0.0;
        self.telemetry = ClipperTelemetry {
            oversample_factor: self.config.oversample_factor,
            latency_samples: self.config.oversample_factor.latency_samples(),
            ..ClipperTelemetry::default()
        };
    }

    pub fn latency_samples(&self) -> usize {
        self.config.oversample_factor.latency_samples()
    }

    pub fn telemetry(&self) -> ClipperTelemetry {
        self.telemetry
    }

    fn recompute_coefficients(&mut self) {
        self.drive_lin = db_to_linear(self.config.drive_db);
        self.ceiling_lin = db_to_linear(self.config.ceiling_db);
        self.output_trim_lin = db_to_linear(self.config.output_trim_db);
        let smooth_sec = self.config.auto_gain_smooth_ms * 0.001;
        let samples = max_f32(1.0, self.config.sample_rate_hz * smooth_sec);
        self.env_coeff = clamp_f32(exp_f32(-1.0 / samples), 0.5, 0.999_9);
        self.dc_est_coeff = clamp_f32(
            exp_f32(-1.0 / (self.config.sample_rate_hz * 0.05)),
            0.8,
            0.999_9,
        );
        self.channels[0]
            .dc_blocker
            .set_sample_rate(self.config.sample_rate_hz);
        self.channels[1]
            .dc_blocker
            .set_sample_rate(self.config.sample_rate_hz);
    }

    #[inline]
    fn shape_normalized(&self, x: f32) -> f32 {
        let s = sanitize_f32(x);
        match self.config.curve_mode {
            ClipCurveMode::CubicPolynomial => cubic_soft_clip(s),
            ClipCurveMode::Arctangent => atan_soft_clip(s),
            ClipCurveMode::HybridBlend => {
                let c = cubic_soft_clip(s);
                let a = atan_soft_clip(s);
                c + (a - c) * self.config.curve_blend
            }
        }
    }

    #[inline]
    fn waveshape_core(&self, input: f32) -> (f32, bool) {
        let driven = sanitize_f32(input) * self.drive_lin;
        let biased = driven + self.config.bias_dc;
        let pos_gain = 1.0 + 0.5 * self.config.asymmetry;
        let neg_gain = 1.0 - 0.5 * self.config.asymmetry;
        let asym_input = if biased >= 0.0 {
            biased * pos_gain
        } else {
            biased * neg_gain
        };
        let norm_input = asym_input / max_f32(self.ceiling_lin, EPS_LINEAR);
        let shaped = self.shape_normalized(norm_input);
        let bias_gain = if self.config.bias_dc >= 0.0 {
            pos_gain
        } else {
            neg_gain
        };
        let zero_bias = self.shape_normalized(
            (self.config.bias_dc * bias_gain) / max_f32(self.ceiling_lin, EPS_LINEAR),
        );
        let centered = clamp_f32(shaped - zero_bias * 0.5, -1.0, 1.0);
        let out = centered * self.ceiling_lin;
        let clipped = abs_f32(asym_input) >= self.ceiling_lin * 0.98
            || abs_f32(out - driven) > 0.01 * max_f32(abs_f32(driven), 0.1);
        (sanitize_f32(out), clipped)
    }

    fn process_oversampled(&mut self, ch: usize, x: f32) -> (f32, bool) {
        match self.config.oversample_factor {
            OversampleFactor::X1 => self.waveshape_core(x),
            OversampleFactor::X2 => {
                let up = self.channels[ch].stage1.upsample_2x(x);
                let (w0, c0) = self.waveshape_core(up[0]);
                let (w1, c1) = self.waveshape_core(up[1]);
                let down = self.channels[ch].stage1.downsample_2x(w0, w1);
                (
                    clamp_f32(down, -self.ceiling_lin, self.ceiling_lin),
                    c0 || c1,
                )
            }
            OversampleFactor::X4 => {
                let up1 = self.channels[ch].stage1.upsample_2x(x);
                let mut d1 = [0.0; 2];
                let mut any_clip = false;
                for i in 0..2 {
                    let up2 = self.channels[ch].stage2.upsample_2x(up1[i]);
                    let (w0, c0) = self.waveshape_core(up2[0]);
                    let (w1, c1) = self.waveshape_core(up2[1]);
                    if c0 || c1 {
                        any_clip = true;
                    }
                    d1[i] = self.channels[ch].stage2.downsample_2x(w0, w1);
                }
                let down = self.channels[ch].stage1.downsample_2x(d1[0], d1[1]);
                (
                    clamp_f32(down, -self.ceiling_lin, self.ceiling_lin),
                    any_clip,
                )
            }
        }
    }

    fn update_auto_gain(&mut self, ch: usize, in_dry: f32, wet_shaped: f32) -> f32 {
        let state = &mut self.channels[ch];
        let a = self.env_coeff;
        let in_abs = abs_f32(in_dry);
        let out_abs = abs_f32(wet_shaped);
        state.in_env_sq = a * state.in_env_sq + (1.0 - a) * (in_dry * in_dry);
        state.out_env_sq = a * state.out_env_sq + (1.0 - a) * (wet_shaped * wet_shaped);
        state.in_peak_env = max_f32(in_abs, state.in_peak_env * a);
        state.out_peak_env = max_f32(out_abs, state.out_peak_env * a);
        let target_gain = match self.config.auto_gain_mode {
            AutoGainMode::Off => 1.0,
            AutoGainMode::PeakMatched => {
                if state.out_peak_env > EPS_LINEAR && state.in_peak_env > EPS_LINEAR {
                    clamp_f32(state.in_peak_env / state.out_peak_env, 0.25, 4.0)
                } else {
                    1.0
                }
            }
            AutoGainMode::RmsMatched => {
                let in_rms = sqrt_f32(state.in_env_sq);
                let out_rms = sqrt_f32(state.out_env_sq);
                if out_rms > EPS_LINEAR && in_rms > EPS_LINEAR {
                    clamp_f32(in_rms / out_rms, 0.25, 4.0)
                } else {
                    1.0
                }
            }
        };
        state.auto_gain_lin = a * state.auto_gain_lin + (1.0 - a) * target_gain;
        state.auto_gain_lin
    }

    fn process_channel(&mut self, ch: usize, input: f32) -> f32 {
        let clean_in = sanitize_f32(input);
        let (shaped_raw, clipped) = self.process_oversampled(ch, clean_in);
        let dc_cleaned = if self.config.dc_blocker_enabled {
            self.channels[ch].dc_blocker.process(shaped_raw)
        } else {
            shaped_raw
        };
        self.channels[ch].dc_est =
            self.dc_est_coeff * self.channels[ch].dc_est + (1.0 - self.dc_est_coeff) * dc_cleaned;
        let auto_gain = self.update_auto_gain(ch, clean_in, dc_cleaned);
        let compensated = dc_cleaned * auto_gain * self.output_trim_lin;
        let latency = self.config.oversample_factor.latency_samples();
        let delayed_dry = self.channels[ch].delay_dry(clean_in, latency);
        let wet_mix = self.config.mix;
        let mixed = sanitize_f32(delayed_dry * (1.0 - wet_mix) + compensated * wet_mix);
        let final_out = clamp_f32(mixed, -self.ceiling_lin * 4.0, self.ceiling_lin * 4.0);

        let in_abs = abs_f32(clean_in);
        let out_abs = abs_f32(final_out);
        if in_abs > self.telemetry.input_peak_linear {
            self.telemetry.input_peak_linear = in_abs;
        }
        if out_abs > self.telemetry.output_peak_linear {
            self.telemetry.output_peak_linear = out_abs;
        }
        let driven_abs = in_abs * self.drive_lin;
        if driven_abs > out_abs && driven_abs > EPS_LINEAR {
            let gr_db = linear_to_db(driven_abs) - linear_to_db(max_f32(out_abs, EPS_LINEAR));
            if gr_db > self.telemetry.max_gain_reduction_db {
                self.telemetry.max_gain_reduction_db = gr_db;
            }
        }
        if clipped {
            self.telemetry.clipped_samples = self.telemetry.clipped_samples.saturating_add(1);
        }
        self.telemetry.total_samples = self.telemetry.total_samples.saturating_add(1);
        self.sum_in_sq += (clean_in as f64) * (clean_in as f64);
        self.sum_out_sq += (final_out as f64) * (final_out as f64);
        let n = self.telemetry.total_samples as f64;
        self.telemetry.input_rms_linear = sqrt_f32((self.sum_in_sq / n) as f32);
        self.telemetry.output_rms_linear = sqrt_f32((self.sum_out_sq / n) as f32);
        self.telemetry.auto_gain_compensation_db = linear_to_db(auto_gain);
        self.telemetry.dc_offset_estimate = self.channels[ch].dc_est;
        self.telemetry.even_harmonic_bias_ratio = clamp_f32(
            abs_f32(self.config.asymmetry) * 0.65 + abs_f32(self.config.bias_dc) * 0.7,
            0.0,
            1.0,
        );
        self.telemetry.oversample_factor = self.config.oversample_factor;
        self.telemetry.latency_samples = latency;

        final_out
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        self.process_channel(0, input)
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let out_l = self.process_channel(0, left);
        let out_r = self.process_channel(1, right);
        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_channel(0, *sample);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ClipperError> {
        if left.len() != right.len() {
            return Err(ClipperError::ChannelBufferMismatch);
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_frame_stereo(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    pub fn sample_transfer_curve(&self, input: f32) -> f32 {
        self.waveshape_core(input).0
    }
}

pub fn max_oversample_factor() -> usize {
    MAX_OVERSAMPLE
}

#[cfg(test)]
mod tests;
