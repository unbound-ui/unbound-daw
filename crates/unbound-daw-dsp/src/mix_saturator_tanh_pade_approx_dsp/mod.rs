#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_DRIVE: f32 = 0.05;
const MAX_DRIVE: f32 = 64.0;
const MIN_BIAS: f32 = -1.5;
const MAX_BIAS: f32 = 1.5;
const MIN_OUTPUT_GAIN: f32 = 0.0;
const MAX_OUTPUT_GAIN: f32 = 8.0;
const MIN_SMOOTHING_MS: f32 = 0.0;
const MAX_SMOOTHING_MS: f32 = 500.0;
const MIN_DC_BLOCK_HZ: f32 = 1.0;
const MAX_DC_BLOCK_HZ: f32 = 120.0;
const TAU_F64: f64 = core::f64::consts::TAU;
const CLIP_THRESHOLD: f32 = 0.999;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PadeOrder {
    Pade32,
    Pade54,
    Pade76,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompensationMode {
    None,
    SmallSignal,
    NormalizedPeak,
    HybridRms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturatorError {
    InvalidSampleRate,
    InvalidDrive,
    InvalidBias,
    InvalidMix,
    InvalidOutputGain,
    InvalidCompensation,
    InvalidSmoothingMs,
    InvalidDcBlockFreq,
    ChannelMismatch,
    StereoLengthMismatch,
}

impl fmt::Display for SaturatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let msg = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数",
            Self::InvalidDrive => "驱动增益必须为有限值且在 0.05 到 64.0 之间",
            Self::InvalidBias => "偏置必须为有限值且在 -1.5 到 1.5 之间",
            Self::InvalidMix => "干湿比混合度必须为有限值且在 0.0 到 1.0 之间",
            Self::InvalidOutputGain => "输出增益必须为有限值且在 0.0 到 8.0 之间",
            Self::InvalidCompensation => "增益补偿系数必须为有限值且在 0.0 到 1.0 之间",
            Self::InvalidSmoothingMs => "参数平滑时间必须为有限值且在 0.0 到 500.0 毫秒之间",
            Self::InvalidDcBlockFreq => "直流阻断截止频率必须为有限值且在 1.0 到 120.0 赫兹之间",
            Self::ChannelMismatch => "输入与输出缓冲区长度不匹配",
            Self::StereoLengthMismatch => "左右声道缓冲区长度不匹配",
        };
        f.write_str(msg)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SaturatorConfig {
    pub sample_rate_hz: f32,
    pub order: PadeOrder,
    pub compensation_mode: CompensationMode,
    pub drive: f32,
    pub bias: f32,
    pub mix: f32,
    pub output_gain: f32,
    pub compensation_amount: f32,
    pub smoothing_ms: f32,
    pub dc_block_enabled: bool,
    pub dc_block_hz: f32,
}

impl Default for SaturatorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            order: PadeOrder::Pade54,
            compensation_mode: CompensationMode::HybridRms,
            drive: 2.0,
            bias: 0.0,
            mix: 1.0,
            output_gain: 1.0,
            compensation_amount: 1.0,
            smoothing_ms: 8.0,
            dc_block_enabled: true,
            dc_block_hz: 15.0,
        }
    }
}

impl SaturatorConfig {
    pub fn validate(&self) -> Result<(), SaturatorError> {
        if !self.sample_rate_hz.is_finite() || self.sample_rate_hz <= 0.0 {
            return Err(SaturatorError::InvalidSampleRate);
        }
        if !self.drive.is_finite() || !(MIN_DRIVE..=MAX_DRIVE).contains(&self.drive) {
            return Err(SaturatorError::InvalidDrive);
        }
        if !self.bias.is_finite() || !(MIN_BIAS..=MAX_BIAS).contains(&self.bias) {
            return Err(SaturatorError::InvalidBias);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(SaturatorError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || !(MIN_OUTPUT_GAIN..=MAX_OUTPUT_GAIN).contains(&self.output_gain)
        {
            return Err(SaturatorError::InvalidOutputGain);
        }
        if !self.compensation_amount.is_finite() || !(0.0..=1.0).contains(&self.compensation_amount)
        {
            return Err(SaturatorError::InvalidCompensation);
        }
        if !self.smoothing_ms.is_finite()
            || !(MIN_SMOOTHING_MS..=MAX_SMOOTHING_MS).contains(&self.smoothing_ms)
        {
            return Err(SaturatorError::InvalidSmoothingMs);
        }
        if !self.dc_block_hz.is_finite()
            || !(MIN_DC_BLOCK_HZ..=MAX_DC_BLOCK_HZ).contains(&self.dc_block_hz)
        {
            return Err(SaturatorError::InvalidDcBlockFreq);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SaturatorTelemetry {
    pub drive_applied: f32,
    pub compensation_gain: f32,
    pub last_peak_in: f32,
    pub last_peak_out: f32,
    pub processed_samples: u64,
    pub clipped_samples: u64,
    pub approx_order: PadeOrder,
}

#[derive(Debug, Clone, Copy)]
struct DcBlockerState {
    x_prev: f64,
    y_prev: f64,
}

impl DcBlockerState {
    const fn new() -> Self {
        Self {
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    fn process(&mut self, input: f64, r: f64) -> f64 {
        let y = input - self.x_prev + r * self.y_prev;
        self.x_prev = input;
        self.y_prev = if y.is_finite() { y } else { 0.0 };
        self.y_prev
    }
}

#[derive(Debug, Clone, Copy)]
struct Smoother {
    current: f64,
    target: f64,
    coeff: f64,
}

impl Smoother {
    const fn new(initial: f64, coeff: f64) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff,
        }
    }

    fn set_target(&mut self, target: f64) {
        self.target = target;
    }

    fn set_coeff(&mut self, coeff: f64) {
        self.coeff = coeff;
    }

    fn snap(&mut self, value: f64) {
        self.current = value;
        self.target = value;
    }

    fn next(&mut self) -> f64 {
        self.current = self.target + self.coeff * (self.current - self.target);
        self.current
    }
}

#[derive(Debug, Clone)]
pub struct TanhPadeSaturator {
    config: SaturatorConfig,
    drive_smoother: Smoother,
    bias_smoother: Smoother,
    mix_smoother: Smoother,
    output_gain_smoother: Smoother,
    dc_left: DcBlockerState,
    dc_right: DcBlockerState,
    dc_coeff: f64,
    last_drive_applied: f32,
    last_comp_gain: f32,
    last_peak_in: f32,
    last_peak_out: f32,
    processed_samples: u64,
    clipped_samples: u64,
}

impl TanhPadeSaturator {
    pub fn new(config: SaturatorConfig) -> Result<Self, SaturatorError> {
        config.validate()?;
        let smooth_coeff = compute_smoothing_coeff(config.sample_rate_hz, config.smoothing_ms);
        let dc_coeff = compute_dc_block_coeff(config.sample_rate_hz, config.dc_block_hz);
        let initial_comp = compute_compensation_gain(
            f64::from(config.drive),
            f64::from(config.bias),
            config.order,
            config.compensation_mode,
            f64::from(config.compensation_amount),
        );
        Ok(Self {
            config,
            drive_smoother: Smoother::new(f64::from(config.drive), smooth_coeff),
            bias_smoother: Smoother::new(f64::from(config.bias), smooth_coeff),
            mix_smoother: Smoother::new(f64::from(config.mix), smooth_coeff),
            output_gain_smoother: Smoother::new(f64::from(config.output_gain), smooth_coeff),
            dc_left: DcBlockerState::new(),
            dc_right: DcBlockerState::new(),
            dc_coeff,
            last_drive_applied: config.drive,
            last_comp_gain: initial_comp as f32,
            last_peak_in: 0.0,
            last_peak_out: 0.0,
            processed_samples: 0,
            clipped_samples: 0,
        })
    }

    pub fn set_config(&mut self, config: SaturatorConfig) -> Result<(), SaturatorError> {
        config.validate()?;
        let smooth_coeff = compute_smoothing_coeff(config.sample_rate_hz, config.smoothing_ms);
        self.dc_coeff = compute_dc_block_coeff(config.sample_rate_hz, config.dc_block_hz);
        self.drive_smoother.set_coeff(smooth_coeff);
        self.bias_smoother.set_coeff(smooth_coeff);
        self.mix_smoother.set_coeff(smooth_coeff);
        self.output_gain_smoother.set_coeff(smooth_coeff);
        self.drive_smoother.set_target(f64::from(config.drive));
        self.bias_smoother.set_target(f64::from(config.bias));
        self.mix_smoother.set_target(f64::from(config.mix));
        self.output_gain_smoother
            .set_target(f64::from(config.output_gain));
        self.config = config;
        Ok(())
    }

    pub fn config(&self) -> SaturatorConfig {
        self.config
    }

    pub fn reset(&mut self) {
        self.drive_smoother.snap(f64::from(self.config.drive));
        self.bias_smoother.snap(f64::from(self.config.bias));
        self.mix_smoother.snap(f64::from(self.config.mix));
        self.output_gain_smoother
            .snap(f64::from(self.config.output_gain));
        self.dc_left.reset();
        self.dc_right.reset();
        let comp = compute_compensation_gain(
            f64::from(self.config.drive),
            f64::from(self.config.bias),
            self.config.order,
            self.config.compensation_mode,
            f64::from(self.config.compensation_amount),
        );
        self.last_drive_applied = self.config.drive;
        self.last_comp_gain = comp as f32;
        self.last_peak_in = 0.0;
        self.last_peak_out = 0.0;
        self.processed_samples = 0;
        self.clipped_samples = 0;
    }

    pub fn eval_tanh(x: f32, order: PadeOrder) -> f32 {
        Self::eval_tanh_f64(f64::from(x), order) as f32
    }

    pub fn eval_tanh_f64(x: f64, order: PadeOrder) -> f64 {
        if !x.is_finite() {
            return if x.is_sign_positive() { 1.0 } else { -1.0 };
        }
        match order {
            PadeOrder::Pade32 => pade_32_f64(x),
            PadeOrder::Pade54 => pade_54_f64(x),
            PadeOrder::Pade76 => pade_76_f64(x),
        }
    }

    pub fn eval_tanh_derivative_f64(x: f64, order: PadeOrder) -> f64 {
        let t = Self::eval_tanh_f64(x, order);
        let d = 1.0 - t * t;
        if d > 0.0 { d } else { 0.0 }
    }

    pub fn compute_compensation_for_config(
        config: &SaturatorConfig,
    ) -> Result<f32, SaturatorError> {
        config.validate()?;
        let gain = compute_compensation_gain(
            f64::from(config.drive),
            f64::from(config.bias),
            config.order,
            config.compensation_mode,
            f64::from(config.compensation_amount),
        );
        Ok(gain as f32)
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let clean = if input.is_finite() { input } else { 0.0 };
        let drive = self.drive_smoother.next();
        let bias = self.bias_smoother.next();
        let mix = self.mix_smoother.next();
        let out_gain = self.output_gain_smoother.next();
        let comp = compute_compensation_gain(
            drive,
            bias,
            self.config.order,
            self.config.compensation_mode,
            f64::from(self.config.compensation_amount),
        );
        let bias_offset = Self::eval_tanh_f64(bias, self.config.order);
        let dry = f64::from(clean);
        let shaped = Self::eval_tanh_f64(dry * drive + bias, self.config.order) - bias_offset;
        let dc_out = if self.config.dc_block_enabled {
            self.dc_left.process(shaped, self.dc_coeff)
        } else {
            shaped
        };
        let wet = dc_out * comp;
        let blended = (dry + mix * (wet - dry)) * out_gain;
        let out = if blended.is_finite() {
            blended as f32
        } else {
            0.0
        };
        let abs_in = clean.abs();
        let abs_out = out.abs();
        if abs_in > self.last_peak_in {
            self.last_peak_in = abs_in;
        }
        if abs_out > self.last_peak_out {
            self.last_peak_out = abs_out;
        }
        if abs_out >= CLIP_THRESHOLD {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        self.last_drive_applied = drive as f32;
        self.last_comp_gain = comp as f32;
        self.processed_samples = self.processed_samples.saturating_add(1);
        out
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = if left.is_finite() { left } else { 0.0 };
        let clean_r = if right.is_finite() { right } else { 0.0 };
        let drive = self.drive_smoother.next();
        let bias = self.bias_smoother.next();
        let mix = self.mix_smoother.next();
        let out_gain = self.output_gain_smoother.next();
        let comp = compute_compensation_gain(
            drive,
            bias,
            self.config.order,
            self.config.compensation_mode,
            f64::from(self.config.compensation_amount),
        );
        let bias_offset = Self::eval_tanh_f64(bias, self.config.order);
        let dry_l = f64::from(clean_l);
        let dry_r = f64::from(clean_r);
        let shaped_l = Self::eval_tanh_f64(dry_l * drive + bias, self.config.order) - bias_offset;
        let shaped_r = Self::eval_tanh_f64(dry_r * drive + bias, self.config.order) - bias_offset;
        let dc_l = if self.config.dc_block_enabled {
            self.dc_left.process(shaped_l, self.dc_coeff)
        } else {
            shaped_l
        };
        let dc_r = if self.config.dc_block_enabled {
            self.dc_right.process(shaped_r, self.dc_coeff)
        } else {
            shaped_r
        };
        let wet_l = dc_l * comp;
        let wet_r = dc_r * comp;
        let blended_l = (dry_l + mix * (wet_l - dry_l)) * out_gain;
        let blended_r = (dry_r + mix * (wet_r - dry_r)) * out_gain;
        let out_l = if blended_l.is_finite() {
            blended_l as f32
        } else {
            0.0
        };
        let out_r = if blended_r.is_finite() {
            blended_r as f32
        } else {
            0.0
        };
        let abs_in = clean_l.abs().max(clean_r.abs());
        let abs_out = out_l.abs().max(out_r.abs());
        if abs_in > self.last_peak_in {
            self.last_peak_in = abs_in;
        }
        if abs_out > self.last_peak_out {
            self.last_peak_out = abs_out;
        }
        if out_l.abs() >= CLIP_THRESHOLD {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        if out_r.abs() >= CLIP_THRESHOLD {
            self.clipped_samples = self.clipped_samples.saturating_add(1);
        }
        self.last_drive_applied = drive as f32;
        self.last_comp_gain = comp as f32;
        self.processed_samples = self.processed_samples.saturating_add(2);
        (out_l, out_r)
    }

    pub fn process_block_mono(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<(), SaturatorError> {
        if input.len() != output.len() {
            return Err(SaturatorError::ChannelMismatch);
        }
        for (src, dst) in input.iter().zip(output.iter_mut()) {
            *dst = self.process_sample_mono(*src);
        }
        Ok(())
    }

    pub fn process_block_stereo(
        &mut self,
        left_in: &[f32],
        right_in: &[f32],
        left_out: &mut [f32],
        right_out: &mut [f32],
    ) -> Result<(), SaturatorError> {
        if left_in.len() != right_in.len() || left_out.len() != right_out.len() {
            return Err(SaturatorError::StereoLengthMismatch);
        }
        if left_in.len() != left_out.len() {
            return Err(SaturatorError::ChannelMismatch);
        }
        for i in 0..left_in.len() {
            let (ol, or) = self.process_sample_stereo(left_in[i], right_in[i]);
            left_out[i] = ol;
            right_out[i] = or;
        }
        Ok(())
    }

    pub fn process_in_place_mono(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample_mono(*sample);
        }
    }

    pub fn process_in_place_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), SaturatorError> {
        if left.len() != right.len() {
            return Err(SaturatorError::StereoLengthMismatch);
        }
        for i in 0..left.len() {
            let (ol, or) = self.process_sample_stereo(left[i], right[i]);
            left[i] = ol;
            right[i] = or;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> SaturatorTelemetry {
        SaturatorTelemetry {
            drive_applied: self.last_drive_applied,
            compensation_gain: self.last_comp_gain,
            last_peak_in: self.last_peak_in,
            last_peak_out: self.last_peak_out,
            processed_samples: self.processed_samples,
            clipped_samples: self.clipped_samples,
            approx_order: self.config.order,
        }
    }
}

fn pade_32_f64(x: f64) -> f64 {
    if x >= 3.0 {
        return 1.0;
    }
    if x <= -3.0 {
        return -1.0;
    }
    let x2 = x * x;
    let num = x * (27.0 + x2);
    let den = 27.0 + 9.0 * x2;
    (num / den).clamp(-1.0, 1.0)
}

fn pade_54_f64(x: f64) -> f64 {
    if x >= 3.854 {
        return 1.0;
    }
    if x <= -3.854 {
        return -1.0;
    }
    let x2 = x * x;
    let x4 = x2 * x2;
    let num = x * (945.0 + 105.0 * x2 + x4);
    let den = 945.0 + 420.0 * x2 + 15.0 * x4;
    (num / den).clamp(-1.0, 1.0)
}

fn pade_76_f64(x: f64) -> f64 {
    if x >= 4.97 {
        return 1.0;
    }
    if x <= -4.97 {
        return -1.0;
    }
    let x2 = x * x;
    let x4 = x2 * x2;
    let x6 = x4 * x2;
    let num = x * (135_135.0 + 17_325.0 * x2 + 378.0 * x4 + x6);
    let den = 135_135.0 + 62_370.0 * x2 + 3_150.0 * x4 + 28.0 * x6;
    (num / den).clamp(-1.0, 1.0)
}

fn compute_compensation_gain(
    drive: f64,
    bias: f64,
    order: PadeOrder,
    mode: CompensationMode,
    amount: f64,
) -> f64 {
    let raw = match mode {
        CompensationMode::None => 1.0,
        CompensationMode::SmallSignal => {
            let slope = TanhPadeSaturator::eval_tanh_derivative_f64(bias, order);
            let eff = drive * slope;
            if eff > 1.0e-6 { 1.0 / eff } else { 1.0 }
        }
        CompensationMode::NormalizedPeak => {
            let bias_off = TanhPadeSaturator::eval_tanh_f64(bias, order);
            let pos = (TanhPadeSaturator::eval_tanh_f64(drive + bias, order) - bias_off).abs();
            let neg = (TanhPadeSaturator::eval_tanh_f64(-drive + bias, order) - bias_off).abs();
            let peak = if pos > neg { pos } else { neg };
            if peak > 1.0e-6 { 1.0 / peak } else { 1.0 }
        }
        CompensationMode::HybridRms => {
            let slope = TanhPadeSaturator::eval_tanh_derivative_f64(bias, order);
            let eff = drive * slope;
            let small = if eff > 1.0e-6 { 1.0 / eff } else { 1.0 };
            let bias_off = TanhPadeSaturator::eval_tanh_f64(bias, order);
            let pos = (TanhPadeSaturator::eval_tanh_f64(drive + bias, order) - bias_off).abs();
            let neg = (TanhPadeSaturator::eval_tanh_f64(-drive + bias, order) - bias_off).abs();
            let peak = if pos > neg { pos } else { neg };
            let norm = if peak > 1.0e-6 { 1.0 / peak } else { 1.0 };
            sqrt_f64(small * norm)
        }
    };
    let blended = 1.0 + amount.clamp(0.0, 1.0) * (raw - 1.0);
    if blended.is_finite() {
        blended.clamp(0.05, 24.0)
    } else {
        1.0
    }
}

fn compute_smoothing_coeff(sample_rate_hz: f32, smoothing_ms: f32) -> f64 {
    if smoothing_ms <= 0.0 {
        return 0.0;
    }
    let tau_samples = f64::from(sample_rate_hz) * f64::from(smoothing_ms) * 0.001;
    if tau_samples <= 1.0e-6 {
        return 0.0;
    }
    exp_neg_f64(1.0 / tau_samples)
}

fn compute_dc_block_coeff(sample_rate_hz: f32, cutoff_hz: f32) -> f64 {
    let omega = TAU_F64 * f64::from(cutoff_hz) / f64::from(sample_rate_hz);
    exp_neg_f64(omega).clamp(0.0, 0.99995)
}

fn exp_neg_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 1.0;
    }
    if x >= 80.0 {
        return 0.0;
    }
    let mut t = x;
    let mut shifts = 0u32;
    while t > 0.25 && shifts < 16 {
        t *= 0.5;
        shifts += 1;
    }
    let u = -t;
    let mut term = 1.0;
    let mut sum = 1.0;
    for k in 1..=10 {
        term *= u / f64::from(k);
        sum += term;
    }
    let mut res = sum.clamp(0.0, 1.0);
    for _ in 0..shifts {
        res *= res;
    }
    res
}

fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut g = f64::from_bits((x.to_bits() >> 1) + 0x1ff8_0000_0000_0000);
    for _ in 0..8 {
        g = 0.5 * (g + x / g);
    }
    g
}

#[cfg(test)]
mod tests;
