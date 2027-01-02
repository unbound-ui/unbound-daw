#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_DRIVE_DB: f64 = -24.0;
const MAX_DRIVE_DB: f64 = 36.0;
const MIN_OUTPUT_TRIM_DB: f64 = -36.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MIN_BIAS: f64 = -0.75;
const MAX_BIAS: f64 = 0.75;
const MIN_CEILING: f64 = 0.1;
const MAX_CEILING: f64 = 2.0;
const MAX_DC_BLOCK_HZ: f64 = 200.0;
const MAX_SMOOTHING_MS: f64 = 250.0;
const DEFAULT_EPSILON_1: f64 = 1.0e-5;
const DEFAULT_EPSILON_2: f64 = 1.0e-4;
const ONE_THIRD: f64 = 1.0 / 3.0;
const TWO_THIRDS: f64 = 2.0 / 3.0;
const THREE_HALVES: f64 = 1.5;
const ONE_TWELFTH: f64 = 1.0 / 12.0;
const ONE_SIXTH: f64 = 1.0 / 6.0;
const ONE_SIXTIETH: f64 = 1.0 / 60.0;
const ONE_FIFTEENTH: f64 = 1.0 / 15.0;
const LN2: f64 = core::f64::consts::LN_2;
const INV_LN2: f64 = core::f64::consts::LOG2_E;
const LN10_OVER_20: f64 = core::f64::consts::LN_10 / 20.0;
const TAU: f64 = core::f64::consts::TAU;

fn exp_approx(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_positive() {
            f64::INFINITY
        } else {
            0.0
        };
    }
    if x > 700.0 {
        return f64::MAX;
    }
    if x < -700.0 {
        return 0.0;
    }
    let scaled = x * INV_LN2;
    let k = floor_i32(scaled + 0.5);
    let r = x - (k as f64) * LN2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r4 * r2;
    let r7 = r6 * r;
    let r8 = r4 * r4;
    let r9 = r8 * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0)
        + r7 * (1.0 / 5_040.0)
        + r8 * (1.0 / 40_320.0)
        + r9 * (1.0 / 362_880.0);
    let pow2 = exp2_i32(k);
    poly * pow2
}

fn floor_i32(x: f64) -> i32 {
    let i = x as i32;
    if (i as f64) > x { i - 1 } else { i }
}

fn exp2_i32(k: i32) -> f64 {
    if k < -1022 {
        return 0.0;
    }
    if k > 1023 {
        return f64::MAX;
    }
    let biased = (k + 1023) as u64;
    f64::from_bits(biased << 52)
}

fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * LN10_OVER_20)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WaveshaperError {
    InvalidSampleRate,
    InvalidDriveDb,
    InvalidOutputTrimDb,
    InvalidMix,
    InvalidBias,
    InvalidAsymmetry,
    InvalidCeiling,
    InvalidDcBlockHz,
    InvalidSmoothingMs,
    InvalidEpsilon,
    MismatchedBufferLength,
    NonFiniteInput,
}

impl WaveshaperError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须有限且位于 8000.0 至 384000.0 Hz 之间",
            Self::InvalidDriveDb => "驱动增益必须有限且位于 -24.0 至 36.0 dB 之间",
            Self::InvalidOutputTrimDb => "输出修整增益必须有限且位于 -36.0 至 24.0 dB 之间",
            Self::InvalidMix => "干湿混合比必须有限且位于 0.0 至 1.0 之间",
            Self::InvalidBias => "直流偏置必须有限且位于 -0.75 至 0.75 之间",
            Self::InvalidAsymmetry => "非对称系数必须有限且位于 -1.0 至 1.0 之间",
            Self::InvalidCeiling => "软削波上限必须有限且位于 0.1 至 2.0 之间",
            Self::InvalidDcBlockHz => "直流阻塞截止频率必须有限且位于 0.0 至 200.0 Hz 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须有限且位于 0.0 至 250.0 ms 之间",
            Self::InvalidEpsilon => "反导数退化阈值必须为正数且有限",
            Self::MismatchedBufferLength => "输入与输出缓冲区长度不一致",
            Self::NonFiniteInput => "输入样本包含非有限数值",
        }
    }
}

impl fmt::Display for WaveshaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl core::error::Error for WaveshaperError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AntialiasMode {
    Direct,
    Adaa1,
    #[default]
    Adaa2,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SoftClipParams {
    pub sample_rate_hz: f64,
    pub mode: AntialiasMode,
    pub drive_db: f64,
    pub output_trim_db: f64,
    pub mix: f64,
    pub bias: f64,
    pub asymmetry: f64,
    pub ceiling: f64,
    pub dc_block_hz: f64,
    pub smoothing_ms: f64,
    pub compensate_bias_dc: bool,
    pub normalize_output: bool,
}

impl Default for SoftClipParams {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            mode: AntialiasMode::Adaa2,
            drive_db: 0.0,
            output_trim_db: 0.0,
            mix: 1.0,
            bias: 0.0,
            asymmetry: 0.0,
            ceiling: 1.0,
            dc_block_hz: 10.0,
            smoothing_ms: 5.0,
            compensate_bias_dc: true,
            normalize_output: true,
        }
    }
}

impl SoftClipParams {
    pub fn validate(&self) -> Result<(), WaveshaperError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(WaveshaperError::InvalidSampleRate);
        }
        if !self.drive_db.is_finite()
            || self.drive_db < MIN_DRIVE_DB
            || self.drive_db > MAX_DRIVE_DB
        {
            return Err(WaveshaperError::InvalidDriveDb);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(WaveshaperError::InvalidOutputTrimDb);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(WaveshaperError::InvalidMix);
        }
        if !self.bias.is_finite() || self.bias < MIN_BIAS || self.bias > MAX_BIAS {
            return Err(WaveshaperError::InvalidBias);
        }
        if !self.asymmetry.is_finite() || self.asymmetry < -1.0 || self.asymmetry > 1.0 {
            return Err(WaveshaperError::InvalidAsymmetry);
        }
        if !self.ceiling.is_finite() || self.ceiling < MIN_CEILING || self.ceiling > MAX_CEILING {
            return Err(WaveshaperError::InvalidCeiling);
        }
        if !self.dc_block_hz.is_finite()
            || self.dc_block_hz < 0.0
            || self.dc_block_hz > MAX_DC_BLOCK_HZ
        {
            return Err(WaveshaperError::InvalidDcBlockHz);
        }
        if !self.smoothing_ms.is_finite()
            || self.smoothing_ms < 0.0
            || self.smoothing_ms > MAX_SMOOTHING_MS
        {
            return Err(WaveshaperError::InvalidSmoothingMs);
        }
        Ok(())
    }

    pub fn with_mode(mut self, mode: AntialiasMode) -> Self {
        self.mode = mode;
        self
    }

    pub fn with_drive_db(mut self, drive_db: f64) -> Self {
        self.drive_db = drive_db;
        self
    }

    pub fn with_output_trim_db(mut self, output_trim_db: f64) -> Self {
        self.output_trim_db = output_trim_db;
        self
    }

    pub fn with_mix(mut self, mix: f64) -> Self {
        self.mix = mix;
        self
    }

    pub fn with_bias(mut self, bias: f64) -> Self {
        self.bias = bias;
        self
    }

    pub fn with_asymmetry(mut self, asymmetry: f64) -> Self {
        self.asymmetry = asymmetry;
        self
    }

    pub fn with_ceiling(mut self, ceiling: f64) -> Self {
        self.ceiling = ceiling;
        self
    }

    pub fn with_dc_block_hz(mut self, dc_block_hz: f64) -> Self {
        self.dc_block_hz = dc_block_hz;
        self
    }

    pub fn with_smoothing_ms(mut self, smoothing_ms: f64) -> Self {
        self.smoothing_ms = smoothing_ms;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct CubicSoftClipMetrics {
    pub processed_samples: u64,
    pub peak_input: f64,
    pub peak_output: f64,
    pub peak_drive_linear: f64,
    pub clip_samples: u64,
    pub adaa1_fallbacks: u64,
    pub adaa2_fallbacks: u64,
    pub non_finite_sanitized: u64,
}

impl CubicSoftClipMetrics {
    pub fn clip_ratio(&self) -> f64 {
        if self.processed_samples == 0 {
            0.0
        } else {
            (self.clip_samples as f64) / (self.processed_samples as f64)
        }
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn merge(self, other: Self) -> Self {
        Self {
            processed_samples: self
                .processed_samples
                .saturating_add(other.processed_samples),
            peak_input: self.peak_input.max(other.peak_input),
            peak_output: self.peak_output.max(other.peak_output),
            peak_drive_linear: self.peak_drive_linear.max(other.peak_drive_linear),
            clip_samples: self.clip_samples.saturating_add(other.clip_samples),
            adaa1_fallbacks: self.adaa1_fallbacks.saturating_add(other.adaa1_fallbacks),
            adaa2_fallbacks: self.adaa2_fallbacks.saturating_add(other.adaa2_fallbacks),
            non_finite_sanitized: self
                .non_finite_sanitized
                .saturating_add(other.non_finite_sanitized),
        }
    }
}

pub struct CubicSoftClipKernel;

impl CubicSoftClipKernel {
    pub fn eval_f(x: f64) -> f64 {
        if x <= -1.0 {
            -TWO_THIRDS
        } else if x >= 1.0 {
            TWO_THIRDS
        } else {
            x - (x * x * x) * ONE_THIRD
        }
    }

    pub fn eval_derivative(x: f64) -> f64 {
        if x <= -1.0 || x >= 1.0 {
            0.0
        } else {
            1.0 - x * x
        }
    }

    pub fn eval_f1(x: f64) -> f64 {
        let ax = x.abs();
        if ax >= 1.0 {
            TWO_THIRDS * ax - 0.25
        } else {
            let x2 = x * x;
            x2 * 0.5 - (x2 * x2) * ONE_TWELFTH
        }
    }

    pub fn eval_f2(x: f64) -> f64 {
        if x >= 1.0 {
            x * x * ONE_THIRD - x * 0.25 + ONE_FIFTEENTH
        } else if x <= -1.0 {
            -x * x * ONE_THIRD - x * 0.25 - ONE_FIFTEENTH
        } else {
            let x2 = x * x;
            let x3 = x2 * x;
            x3 * ONE_SIXTH - (x3 * x2) * ONE_SIXTIETH
        }
    }

    pub fn eval_f_asymmetric(x: f64, asymmetry: f64) -> f64 {
        let shaped = Self::apply_asymmetry(x, asymmetry);
        Self::eval_f(shaped)
    }

    pub fn eval_f1_asymmetric(x: f64, asymmetry: f64) -> f64 {
        let shaped = Self::apply_asymmetry(x, asymmetry);
        let scale = Self::asymmetry_scale(x, asymmetry);
        Self::eval_f1(shaped) * scale
    }

    pub fn eval_f2_asymmetric(x: f64, asymmetry: f64) -> f64 {
        let shaped = Self::apply_asymmetry(x, asymmetry);
        let scale = Self::asymmetry_scale(x, asymmetry);
        Self::eval_f2(shaped) * scale * scale
    }

    pub fn eval_adaa1(x: f64, x_prev: f64, eps: f64) -> (f64, bool) {
        let diff = x - x_prev;
        if diff.abs() > eps {
            ((Self::eval_f1(x) - Self::eval_f1(x_prev)) / diff, false)
        } else {
            (Self::eval_f(0.5 * (x + x_prev)), true)
        }
    }

    pub fn eval_adaa2(x: f64, x_prev: f64, x_prev2: f64, eps: f64) -> (f64, bool) {
        let d01 = x - x_prev;
        let d12 = x_prev - x_prev2;
        let d02 = x - x_prev2;

        let f_bar_01 = if d01.abs() > eps {
            (Self::eval_f2(x) - Self::eval_f2(x_prev)) / d01
        } else {
            Self::eval_f1(0.5 * (x + x_prev))
        };

        let f_bar_12 = if d12.abs() > eps {
            (Self::eval_f2(x_prev) - Self::eval_f2(x_prev2)) / d12
        } else {
            Self::eval_f1(0.5 * (x_prev + x_prev2))
        };

        if d02.abs() > eps {
            (2.0 * (f_bar_01 - f_bar_12) / d02, false)
        } else {
            let x_mid = 0.5 * (x + x_prev2);
            let dm = x_mid - x_prev;
            if dm.abs() > eps {
                let num =
                    Self::eval_f1(x_mid) * dm - (Self::eval_f2(x_mid) - Self::eval_f2(x_prev));
                (2.0 * num / (dm * dm), true)
            } else {
                (Self::eval_f(0.5 * (x_mid + x_prev)), true)
            }
        }
    }

    fn apply_asymmetry(x: f64, asymmetry: f64) -> f64 {
        let a = asymmetry.clamp(-1.0, 1.0);
        if x >= 0.0 {
            x * (1.0 + 0.5 * a)
        } else {
            x * (1.0 - 0.5 * a)
        }
    }

    fn asymmetry_scale(x: f64, asymmetry: f64) -> f64 {
        let a = asymmetry.clamp(-1.0, 1.0);
        if x >= 0.0 {
            1.0 / (1.0 + 0.5 * a)
        } else {
            1.0 / (1.0 - 0.5 * a)
        }
    }

    fn eval_adaa1_pair(x: f64, x_prev: f64, asymmetry: f64, eps: f64) -> (f64, bool) {
        if asymmetry == 0.0 {
            return Self::eval_adaa1(x, x_prev, eps);
        }
        let pos_x = x >= 0.0;
        let pos_p = x_prev >= 0.0;
        if pos_x == pos_p {
            let a = asymmetry.clamp(-1.0, 1.0);
            let k = if pos_x { 1.0 + 0.5 * a } else { 1.0 - 0.5 * a };
            Self::eval_adaa1(x * k, x_prev * k, eps)
        } else {
            let a = asymmetry.clamp(-1.0, 1.0);
            let k0 = if pos_x { 1.0 + 0.5 * a } else { 1.0 - 0.5 * a };
            let k1 = if pos_p { 1.0 + 0.5 * a } else { 1.0 - 0.5 * a };
            let diff = x - x_prev;
            if diff.abs() > eps {
                let i0 = Self::eval_f1(x * k0) / k0;
                let i1 = Self::eval_f1(x_prev * k1) / k1;
                ((i0 - i1) / diff, false)
            } else {
                (Self::eval_f_asymmetric(0.5 * (x + x_prev), a), true)
            }
        }
    }

    fn eval_adaa2_pair(x: f64, x_prev: f64, x_prev2: f64, asymmetry: f64, eps: f64) -> (f64, bool) {
        if asymmetry == 0.0 {
            return Self::eval_adaa2(x, x_prev, x_prev2, eps);
        }
        let pos0 = x >= 0.0;
        let pos1 = x_prev >= 0.0;
        let pos2 = x_prev2 >= 0.0;
        if pos0 == pos1 && pos1 == pos2 {
            let a = asymmetry.clamp(-1.0, 1.0);
            let k = if pos0 { 1.0 + 0.5 * a } else { 1.0 - 0.5 * a };
            Self::eval_adaa2(x * k, x_prev * k, x_prev2 * k, eps)
        } else {
            let (y01, fb01) = Self::eval_adaa1_pair(x, x_prev, asymmetry, eps);
            let (y12, fb12) = Self::eval_adaa1_pair(x_prev, x_prev2, asymmetry, eps);
            (0.5 * (y01 + y12), fb01 || fb12)
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate_hz: f64, smoothing_ms: f64) -> Self {
        let mut s = Self {
            current: initial,
            target: initial,
            coeff: 1.0,
        };
        s.update_time(sample_rate_hz, smoothing_ms);
        s
    }

    fn update_time(&mut self, sample_rate_hz: f64, smoothing_ms: f64) {
        if smoothing_ms <= 0.0 || sample_rate_hz <= 0.0 {
            self.coeff = 1.0;
        } else {
            let tau_s = smoothing_ms * 0.001;
            self.coeff = 1.0 - exp_approx(-1.0 / (tau_s * sample_rate_hz));
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn snap(&mut self) {
        self.current = self.target;
    }

    fn next(&mut self) -> f64 {
        self.current += (self.target - self.current) * self.coeff;
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    r: f64,
    x_prev: f64,
    y_prev: f64,
    enabled: bool,
}

impl DcBlocker {
    fn new(sample_rate_hz: f64, cutoff_hz: f64) -> Self {
        let mut b = Self {
            r: 0.995,
            x_prev: 0.0,
            y_prev: 0.0,
            enabled: false,
        };
        b.configure(sample_rate_hz, cutoff_hz);
        b
    }

    fn configure(&mut self, sample_rate_hz: f64, cutoff_hz: f64) {
        if cutoff_hz <= 0.0 || sample_rate_hz <= 0.0 {
            self.enabled = false;
            self.r = 1.0;
        } else {
            self.enabled = true;
            self.r = exp_approx(-TAU * cutoff_hz / sample_rate_hz).clamp(0.0, 0.99999);
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    fn process(&mut self, x: f64) -> f64 {
        if !self.enabled {
            return x;
        }
        let y = x - self.x_prev + self.r * self.y_prev;
        self.x_prev = x;
        self.y_prev = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CubicSoftClipAdaaChannel {
    params: SoftClipParams,
    eps1: f64,
    eps2: f64,
    drive_smoother: OnePoleSmoother,
    output_trim_smoother: OnePoleSmoother,
    mix_smoother: OnePoleSmoother,
    bias_smoother: OnePoleSmoother,
    asymmetry_smoother: OnePoleSmoother,
    ceiling_smoother: OnePoleSmoother,
    dc_blocker: DcBlocker,
    x_prev: f64,
    x_prev2: f64,
    metrics: CubicSoftClipMetrics,
}

impl CubicSoftClipAdaaChannel {
    pub fn new(params: SoftClipParams) -> Result<Self, WaveshaperError> {
        params.validate()?;
        let drive_lin = db_to_linear(params.drive_db);
        let trim_lin = db_to_linear(params.output_trim_db);
        Ok(Self {
            params,
            eps1: DEFAULT_EPSILON_1,
            eps2: DEFAULT_EPSILON_2,
            drive_smoother: OnePoleSmoother::new(
                drive_lin,
                params.sample_rate_hz,
                params.smoothing_ms,
            ),
            output_trim_smoother: OnePoleSmoother::new(
                trim_lin,
                params.sample_rate_hz,
                params.smoothing_ms,
            ),
            mix_smoother: OnePoleSmoother::new(
                params.mix,
                params.sample_rate_hz,
                params.smoothing_ms,
            ),
            bias_smoother: OnePoleSmoother::new(
                params.bias,
                params.sample_rate_hz,
                params.smoothing_ms,
            ),
            asymmetry_smoother: OnePoleSmoother::new(
                params.asymmetry,
                params.sample_rate_hz,
                params.smoothing_ms,
            ),
            ceiling_smoother: OnePoleSmoother::new(
                params.ceiling,
                params.sample_rate_hz,
                params.smoothing_ms,
            ),
            dc_blocker: DcBlocker::new(params.sample_rate_hz, params.dc_block_hz),
            x_prev: 0.0,
            x_prev2: 0.0,
            metrics: CubicSoftClipMetrics::default(),
        })
    }

    pub fn with_defaults(sample_rate_hz: f64) -> Result<Self, WaveshaperError> {
        let params = SoftClipParams {
            sample_rate_hz,
            ..SoftClipParams::default()
        };
        Self::new(params)
    }

    pub fn params(&self) -> SoftClipParams {
        self.params
    }

    pub fn set_params(&mut self, params: SoftClipParams) -> Result<(), WaveshaperError> {
        params.validate()?;
        self.params = params;
        self.drive_smoother
            .update_time(params.sample_rate_hz, params.smoothing_ms);
        self.output_trim_smoother
            .update_time(params.sample_rate_hz, params.smoothing_ms);
        self.mix_smoother
            .update_time(params.sample_rate_hz, params.smoothing_ms);
        self.bias_smoother
            .update_time(params.sample_rate_hz, params.smoothing_ms);
        self.asymmetry_smoother
            .update_time(params.sample_rate_hz, params.smoothing_ms);
        self.ceiling_smoother
            .update_time(params.sample_rate_hz, params.smoothing_ms);
        self.drive_smoother
            .set_target(db_to_linear(params.drive_db));
        self.output_trim_smoother
            .set_target(db_to_linear(params.output_trim_db));
        self.mix_smoother.set_target(params.mix);
        self.bias_smoother.set_target(params.bias);
        self.asymmetry_smoother.set_target(params.asymmetry);
        self.ceiling_smoother.set_target(params.ceiling);
        self.dc_blocker
            .configure(params.sample_rate_hz, params.dc_block_hz);
        Ok(())
    }

    pub fn set_epsilons(&mut self, eps1: f64, eps2: f64) -> Result<(), WaveshaperError> {
        if !eps1.is_finite() || eps1 <= 0.0 || !eps2.is_finite() || eps2 <= 0.0 {
            return Err(WaveshaperError::InvalidEpsilon);
        }
        self.eps1 = eps1;
        self.eps2 = eps2;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: AntialiasMode) {
        self.params.mode = mode;
    }

    pub fn set_drive_db(&mut self, drive_db: f64) -> Result<(), WaveshaperError> {
        if !drive_db.is_finite() || drive_db < MIN_DRIVE_DB || drive_db > MAX_DRIVE_DB {
            return Err(WaveshaperError::InvalidDriveDb);
        }
        self.params.drive_db = drive_db;
        self.drive_smoother.set_target(db_to_linear(drive_db));
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, output_trim_db: f64) -> Result<(), WaveshaperError> {
        if !output_trim_db.is_finite()
            || output_trim_db < MIN_OUTPUT_TRIM_DB
            || output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(WaveshaperError::InvalidOutputTrimDb);
        }
        self.params.output_trim_db = output_trim_db;
        self.output_trim_smoother
            .set_target(db_to_linear(output_trim_db));
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), WaveshaperError> {
        if !mix.is_finite() || mix < 0.0 || mix > 1.0 {
            return Err(WaveshaperError::InvalidMix);
        }
        self.params.mix = mix;
        self.mix_smoother.set_target(mix);
        Ok(())
    }

    pub fn set_bias(&mut self, bias: f64) -> Result<(), WaveshaperError> {
        if !bias.is_finite() || bias < MIN_BIAS || bias > MAX_BIAS {
            return Err(WaveshaperError::InvalidBias);
        }
        self.params.bias = bias;
        self.bias_smoother.set_target(bias);
        Ok(())
    }

    pub fn set_asymmetry(&mut self, asymmetry: f64) -> Result<(), WaveshaperError> {
        if !asymmetry.is_finite() || asymmetry < -1.0 || asymmetry > 1.0 {
            return Err(WaveshaperError::InvalidAsymmetry);
        }
        self.params.asymmetry = asymmetry;
        self.asymmetry_smoother.set_target(asymmetry);
        Ok(())
    }

    pub fn set_ceiling(&mut self, ceiling: f64) -> Result<(), WaveshaperError> {
        if !ceiling.is_finite() || ceiling < MIN_CEILING || ceiling > MAX_CEILING {
            return Err(WaveshaperError::InvalidCeiling);
        }
        self.params.ceiling = ceiling;
        self.ceiling_smoother.set_target(ceiling);
        Ok(())
    }

    pub fn snap_smoothers(&mut self) {
        self.drive_smoother.snap();
        self.output_trim_smoother.snap();
        self.mix_smoother.snap();
        self.bias_smoother.snap();
        self.asymmetry_smoother.snap();
        self.ceiling_smoother.snap();
    }

    pub fn reset(&mut self) {
        self.x_prev = 0.0;
        self.x_prev2 = 0.0;
        self.dc_blocker.reset();
        self.snap_smoothers();
        self.metrics.reset();
    }

    pub fn latency_samples(&self) -> f64 {
        match self.params.mode {
            AntialiasMode::Direct => 0.0,
            AntialiasMode::Adaa1 => 0.5,
            AntialiasMode::Adaa2 => 1.0,
        }
    }

    pub fn metrics(&self) -> CubicSoftClipMetrics {
        self.metrics
    }

    pub fn reset_metrics(&mut self) {
        self.metrics.reset();
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let dry = if input.is_finite() {
            input
        } else {
            self.metrics.non_finite_sanitized = self.metrics.non_finite_sanitized.saturating_add(1);
            0.0
        };

        let drive = self.drive_smoother.next();
        let trim = self.output_trim_smoother.next();
        let mix = self.mix_smoother.next();
        let bias = self.bias_smoother.next();
        let asymmetry = self.asymmetry_smoother.next();
        let ceiling = self.ceiling_smoother.next();

        let pre_norm = if self.params.normalize_output {
            1.0 / ceiling
        } else {
            1.0
        };
        let x = dry * drive * pre_norm + bias;

        let abs_in = dry.abs();
        let abs_x = x.abs();
        self.metrics.processed_samples = self.metrics.processed_samples.saturating_add(1);
        if abs_in > self.metrics.peak_input {
            self.metrics.peak_input = abs_in;
        }
        if abs_x > self.metrics.peak_drive_linear {
            self.metrics.peak_drive_linear = abs_x;
        }
        if abs_x >= 1.0 {
            self.metrics.clip_samples = self.metrics.clip_samples.saturating_add(1);
        }

        let shaped = match self.params.mode {
            AntialiasMode::Direct => {
                if asymmetry == 0.0 {
                    CubicSoftClipKernel::eval_f(x)
                } else {
                    CubicSoftClipKernel::eval_f_asymmetric(x, asymmetry)
                }
            }
            AntialiasMode::Adaa1 => {
                let (y, fb) =
                    CubicSoftClipKernel::eval_adaa1_pair(x, self.x_prev, asymmetry, self.eps1);
                if fb {
                    self.metrics.adaa1_fallbacks = self.metrics.adaa1_fallbacks.saturating_add(1);
                }
                y
            }
            AntialiasMode::Adaa2 => {
                let (y, fb) = CubicSoftClipKernel::eval_adaa2_pair(
                    x,
                    self.x_prev,
                    self.x_prev2,
                    asymmetry,
                    self.eps2,
                );
                if fb {
                    self.metrics.adaa2_fallbacks = self.metrics.adaa2_fallbacks.saturating_add(1);
                }
                y
            }
        };

        self.x_prev2 = self.x_prev;
        self.x_prev = x;

        let dc_offset = if self.params.compensate_bias_dc {
            if asymmetry == 0.0 {
                CubicSoftClipKernel::eval_f(bias)
            } else {
                CubicSoftClipKernel::eval_f_asymmetric(bias, asymmetry)
            }
        } else {
            0.0
        };

        let post_scale = if self.params.normalize_output {
            THREE_HALVES * ceiling
        } else {
            1.0
        };

        let wet_raw = (shaped - dc_offset) * post_scale;
        let wet = self.dc_blocker.process(wet_raw) * trim;
        let out = dry * (1.0 - mix) + wet * mix;
        let safe_out = if out.is_finite() { out } else { 0.0 };

        let abs_out = safe_out.abs();
        if abs_out > self.metrics.peak_output {
            self.metrics.peak_output = abs_out;
        }
        safe_out
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), WaveshaperError> {
        if input.len() != output.len() {
            return Err(WaveshaperError::MismatchedBufferLength);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample(*src);
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CubicSoftClipAdaaStereo {
    left: CubicSoftClipAdaaChannel,
    right: CubicSoftClipAdaaChannel,
}

impl CubicSoftClipAdaaStereo {
    pub fn new(params: SoftClipParams) -> Result<Self, WaveshaperError> {
        let left = CubicSoftClipAdaaChannel::new(params)?;
        let right = CubicSoftClipAdaaChannel::new(params)?;
        Ok(Self { left, right })
    }

    pub fn with_defaults(sample_rate_hz: f64) -> Result<Self, WaveshaperError> {
        let left = CubicSoftClipAdaaChannel::with_defaults(sample_rate_hz)?;
        let right = CubicSoftClipAdaaChannel::with_defaults(sample_rate_hz)?;
        Ok(Self { left, right })
    }

    pub fn params(&self) -> SoftClipParams {
        self.left.params()
    }

    pub fn set_params(&mut self, params: SoftClipParams) -> Result<(), WaveshaperError> {
        self.left.set_params(params)?;
        self.right.set_params(params)?;
        Ok(())
    }

    pub fn set_mode(&mut self, mode: AntialiasMode) {
        self.left.set_mode(mode);
        self.right.set_mode(mode);
    }

    pub fn set_drive_db(&mut self, drive_db: f64) -> Result<(), WaveshaperError> {
        self.left.set_drive_db(drive_db)?;
        self.right.set_drive_db(drive_db)?;
        Ok(())
    }

    pub fn set_output_trim_db(&mut self, output_trim_db: f64) -> Result<(), WaveshaperError> {
        self.left.set_output_trim_db(output_trim_db)?;
        self.right.set_output_trim_db(output_trim_db)?;
        Ok(())
    }

    pub fn set_mix(&mut self, mix: f64) -> Result<(), WaveshaperError> {
        self.left.set_mix(mix)?;
        self.right.set_mix(mix)?;
        Ok(())
    }

    pub fn snap_smoothers(&mut self) {
        self.left.snap_smoothers();
        self.right.snap_smoothers();
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
    }

    pub fn latency_samples(&self) -> f64 {
        self.left.latency_samples()
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        (
            self.left.process_sample(left_in),
            self.right.process_sample(right_in),
        )
    }

    pub fn process_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), WaveshaperError> {
        if left_in.len() != left_out.len()
            || right_in.len() != right_out.len()
            || left_in.len() != right_in.len()
        {
            return Err(WaveshaperError::MismatchedBufferLength);
        }
        for i in 0..left_in.len() {
            let (l, r) = self.process_frame(left_in[i], right_in[i]);
            left_out[i] = l;
            right_out[i] = r;
        }
        Ok(())
    }

    pub fn process_block_in_place(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), WaveshaperError> {
        if left.len() != right.len() {
            return Err(WaveshaperError::MismatchedBufferLength);
        }
        for i in 0..left.len() {
            let (l, r) = self.process_frame(left[i], right[i]);
            left[i] = l;
            right[i] = r;
        }
        Ok(())
    }

    pub fn left_metrics(&self) -> CubicSoftClipMetrics {
        self.left.metrics()
    }

    pub fn right_metrics(&self) -> CubicSoftClipMetrics {
        self.right.metrics()
    }

    pub fn combined_metrics(&self) -> CubicSoftClipMetrics {
        self.left.metrics().merge(self.right.metrics())
    }

    pub fn reset_metrics(&mut self) {
        self.left.reset_metrics();
        self.right.reset_metrics();
    }
}

#[cfg(test)]
mod tests;
