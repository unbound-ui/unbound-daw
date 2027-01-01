use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 2048;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;
const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384000.0;
const MIN_RATE_HZ: f32 = 0.05;
const MAX_RATE_HZ: f32 = 12.0;
const MIN_BASE_DELAY_MS: f32 = 2.0;
const MAX_BASE_DELAY_MS: f32 = 32.0;
const MIN_TAP_SPREAD_MS: f32 = 0.0;
const MAX_TAP_SPREAD_MS: f32 = 12.0;
const MIN_FEEDBACK: f32 = -0.75;
const MAX_FEEDBACK: f32 = 0.75;
const MIN_CUTOFF_HZ: f32 = 400.0;
const MAX_CUTOFF_HZ: f32 = 18000.0;
const MIN_CLOCK_NOISE_DB: f32 = -120.0;
const MAX_CLOCK_NOISE_DB: f32 = -42.0;
const MIN_OUTPUT_GAIN_DB: f32 = -24.0;
const MAX_OUTPUT_GAIN_DB: f32 = 12.0;
const MIN_DRIVE: f32 = 0.5;
const MAX_DRIVE: f32 = 4.0;
const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const SQRT_HALF_F32: f32 = core::f32::consts::FRAC_1_SQRT_2;
const INITIAL_NOISE_SEED: u32 = 0x5A17_9C3B;
const PARAM_SMOOTH_MS: f32 = 8.0;
const BYPASS_RAMP_MS: f32 = 6.0;
const BBD_CELL_COUNT: f32 = 512.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusMode {
    VintageStereo,
    WideQuadrature,
    EnsembleShimmer,
    AnalogVibrato,
    DualTapDimension,
}

impl BbdChorusMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VintageStereo => "经典立体声合唱",
            Self::WideQuadrature => "宽幅正交合唱",
            Self::EnsembleShimmer => "群声颤光合唱",
            Self::AnalogVibrato => "模拟纯颤音",
            Self::DualTapDimension => "双抽头空间维",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuadratureTopology {
    Orthogonal90,
    Opposed180,
    GoldenRatio,
    MonoFocused,
}

impl QuadratureTopology {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Orthogonal90 => "九十度正交双抽头",
            Self::Opposed180 => "一百八十度反相双抽头",
            Self::GoldenRatio => "黄金角非周期双抽头",
            Self::MonoFocused => "单声道聚焦",
        }
    }

    fn right_phase_offset(self) -> f32 {
        match self {
            Self::Orthogonal90 => 0.25,
            Self::Opposed180 => 0.5,
            Self::GoldenRatio => 0.381_966,
            Self::MonoFocused => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusError {
    InvalidSampleRate,
    InvalidRateHz,
    InvalidDepth,
    InvalidBaseDelayMs,
    InvalidTapSpreadMs,
    InvalidFeedback,
    InvalidMix,
    InvalidAntiAliasCutoffHz,
    InvalidClockNoiseDb,
    InvalidCompanderAmount,
    InvalidOutputGainDb,
    InvalidDrive,
    BlockLengthMismatch,
    NonFiniteInput,
}

impl BbdChorusError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是有限值且位于 8000 至 384000 Hz 之间",
            Self::InvalidRateHz => "调制速率必须是有限值且位于 0.05 至 12.0 Hz 之间",
            Self::InvalidDepth => "调制深度必须是有限值且位于 0.0 至 1.0 之间",
            Self::InvalidBaseDelayMs => "基础延迟必须是有限值且位于 2.0 至 32.0 ms 之间",
            Self::InvalidTapSpreadMs => "双抽头偏移必须是有限值且位于 0.0 至 12.0 ms 之间",
            Self::InvalidFeedback => "反馈系数必须是有限值且位于 -0.75 至 0.75 之间",
            Self::InvalidMix => "干湿比例必须是有限值且位于 0.0 至 1.0 之间",
            Self::InvalidAntiAliasCutoffHz => {
                "抗混叠截止频率必须是有限值且位于 400 至 18000 Hz 之间"
            }
            Self::InvalidClockNoiseDb => "时钟底噪电平必须是有限值且位于 -120.0 至 -42.0 dB 之间",
            Self::InvalidCompanderAmount => "压扩量必须是有限值且位于 0.0 至 1.0 之间",
            Self::InvalidOutputGainDb => "输出增益必须是有限值且位于 -24.0 至 12.0 dB 之间",
            Self::InvalidDrive => "模拟驱动系数必须是有限值且位于 0.5 至 4.0 之间",
            Self::BlockLengthMismatch => "左右声道处理缓冲长度不一致",
            Self::NonFiniteInput => "输入音频采样包含非有限值",
        }
    }
}

impl fmt::Display for BbdChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for BbdChorusError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusConfig {
    pub topology: QuadratureTopology,
    pub rate_hz: f32,
    pub depth: f32,
    pub base_delay_ms: f32,
    pub tap_spread_ms: f32,
    pub feedback: f32,
    pub mix: f32,
    pub anti_alias_cutoff_hz: f32,
    pub clock_noise_db: f32,
    pub compander_amount: f32,
    pub drive: f32,
    pub output_gain_db: f32,
    pub bypassed: bool,
}

impl Default for BbdChorusConfig {
    fn default() -> Self {
        Self::for_mode(BbdChorusMode::VintageStereo)
    }
}

impl BbdChorusConfig {
    pub fn for_mode(mode: BbdChorusMode) -> Self {
        match mode {
            BbdChorusMode::VintageStereo => Self {
                topology: QuadratureTopology::Orthogonal90,
                rate_hz: 0.68,
                depth: 0.52,
                base_delay_ms: 9.5,
                tap_spread_ms: 2.8,
                feedback: 0.14,
                mix: 0.45,
                anti_alias_cutoff_hz: 7200.0,
                clock_noise_db: -94.0,
                compander_amount: 0.55,
                drive: 1.15,
                output_gain_db: 0.0,
                bypassed: false,
            },
            BbdChorusMode::WideQuadrature => Self {
                topology: QuadratureTopology::Orthogonal90,
                rate_hz: 0.42,
                depth: 0.68,
                base_delay_ms: 12.0,
                tap_spread_ms: 4.5,
                feedback: 0.22,
                mix: 0.55,
                anti_alias_cutoff_hz: 8600.0,
                clock_noise_db: -92.0,
                compander_amount: 0.6,
                drive: 1.25,
                output_gain_db: 0.0,
                bypassed: false,
            },
            BbdChorusMode::EnsembleShimmer => Self {
                topology: QuadratureTopology::GoldenRatio,
                rate_hz: 1.35,
                depth: 0.62,
                base_delay_ms: 11.2,
                tap_spread_ms: 5.2,
                feedback: 0.28,
                mix: 0.58,
                anti_alias_cutoff_hz: 9400.0,
                clock_noise_db: -88.0,
                compander_amount: 0.65,
                drive: 1.35,
                output_gain_db: -0.5,
                bypassed: false,
            },
            BbdChorusMode::AnalogVibrato => Self {
                topology: QuadratureTopology::Opposed180,
                rate_hz: 3.4,
                depth: 0.48,
                base_delay_ms: 7.5,
                tap_spread_ms: 0.8,
                feedback: 0.0,
                mix: 1.0,
                anti_alias_cutoff_hz: 7800.0,
                clock_noise_db: -96.0,
                compander_amount: 0.45,
                drive: 1.1,
                output_gain_db: 0.0,
                bypassed: false,
            },
            BbdChorusMode::DualTapDimension => Self {
                topology: QuadratureTopology::Opposed180,
                rate_hz: 0.55,
                depth: 0.44,
                base_delay_ms: 14.0,
                tap_spread_ms: 6.0,
                feedback: 0.18,
                mix: 0.5,
                anti_alias_cutoff_hz: 6800.0,
                clock_noise_db: -90.0,
                compander_amount: 0.7,
                drive: 1.3,
                output_gain_db: 0.0,
                bypassed: false,
            },
        }
    }

    pub fn validate(&self) -> Result<(), BbdChorusError> {
        if !self.rate_hz.is_finite() || self.rate_hz < MIN_RATE_HZ || self.rate_hz > MAX_RATE_HZ {
            return Err(BbdChorusError::InvalidRateHz);
        }
        if !self.depth.is_finite() || !(0.0..=1.0).contains(&self.depth) {
            return Err(BbdChorusError::InvalidDepth);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(BbdChorusError::InvalidBaseDelayMs);
        }
        if !self.tap_spread_ms.is_finite()
            || self.tap_spread_ms < MIN_TAP_SPREAD_MS
            || self.tap_spread_ms > MAX_TAP_SPREAD_MS
        {
            return Err(BbdChorusError::InvalidTapSpreadMs);
        }
        if !self.feedback.is_finite()
            || self.feedback < MIN_FEEDBACK
            || self.feedback > MAX_FEEDBACK
        {
            return Err(BbdChorusError::InvalidFeedback);
        }
        if !self.mix.is_finite() || !(0.0..=1.0).contains(&self.mix) {
            return Err(BbdChorusError::InvalidMix);
        }
        if !self.anti_alias_cutoff_hz.is_finite()
            || self.anti_alias_cutoff_hz < MIN_CUTOFF_HZ
            || self.anti_alias_cutoff_hz > MAX_CUTOFF_HZ
        {
            return Err(BbdChorusError::InvalidAntiAliasCutoffHz);
        }
        if !self.clock_noise_db.is_finite()
            || self.clock_noise_db < MIN_CLOCK_NOISE_DB
            || self.clock_noise_db > MAX_CLOCK_NOISE_DB
        {
            return Err(BbdChorusError::InvalidClockNoiseDb);
        }
        if !self.compander_amount.is_finite() || !(0.0..=1.0).contains(&self.compander_amount) {
            return Err(BbdChorusError::InvalidCompanderAmount);
        }
        if !self.drive.is_finite() || self.drive < MIN_DRIVE || self.drive > MAX_DRIVE {
            return Err(BbdChorusError::InvalidDrive);
        }
        if !self.output_gain_db.is_finite()
            || self.output_gain_db < MIN_OUTPUT_GAIN_DB
            || self.output_gain_db > MAX_OUTPUT_GAIN_DB
        {
            return Err(BbdChorusError::InvalidOutputGainDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusTelemetry {
    pub frames_processed: u64,
    pub sanitized_input_samples: u64,
    pub sanitized_output_samples: u64,
    pub peak_input_abs: f32,
    pub peak_output_abs: f32,
    pub effective_clock_hz: f32,
    pub effective_cutoff_hz: f32,
    pub lfo_phase_a: f32,
    pub lfo_phase_b: f32,
}

impl BbdChorusTelemetry {
    fn empty() -> Self {
        Self {
            frames_processed: 0,
            sanitized_input_samples: 0,
            sanitized_output_samples: 0,
            peak_input_abs: 0.0,
            peak_output_abs: 0.0,
            effective_clock_hz: 0.0,
            effective_cutoff_hz: 0.0,
            lfo_phase_a: 0.0,
            lfo_phase_b: 0.0,
        }
    }
}

pub fn sanitize_finite_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if abs_f32(sample) < DENORMAL_THRESHOLD {
        return (0.0, false);
    }
    (sample, false)
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    f32::from_bits(x.to_bits() & 0x7FFF_FFFF)
}

#[inline]
fn abs_f64(x: f64) -> f64 {
    f64::from_bits(x.to_bits() & 0x7FFF_FFFF_FFFF_FFFF)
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
fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

#[inline]
fn floor_f32(x: f32) -> f32 {
    let i = x as i32;
    let f = i as f32;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn wrap_phase(phase: f32) -> f32 {
    let wrapped = phase - floor_f32(phase);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

fn sin_rad_f64(angle: f64) -> f64 {
    let inv_tau = 1.0 / TAU_F64;
    let mut t = angle * inv_tau;
    t -= floor_f64(t);
    let mut x = t * TAU_F64;
    if x > PI_F64 {
        x -= TAU_F64;
    }
    let sign = if x < 0.0 {
        x = -x;
        -1.0
    } else {
        1.0
    };
    if x > 0.5 * PI_F64 {
        x = PI_F64 - x;
    }
    let x2 = x * x;
    let poly = 1.0
        + x2 * (-1.666_666_666_666_663_2e-1
            + x2 * (8.333_333_333_224_895e-3
                + x2 * (-1.984_126_982_985_795e-4
                    + x2 * (2.755_731_370_707_006_8e-6
                        + x2 * (-2.505_076_025_340_686_3e-8 + x2 * 1.589_690_995_211_55e-10)))));
    sign * x * poly
}

fn cos_rad_f64(angle: f64) -> f64 {
    sin_rad_f64(angle + 0.5 * PI_F64)
}

#[inline]
fn floor_f64(x: f64) -> f64 {
    let i = x as i64;
    let f = i as f64;
    if f > x { f - 1.0 } else { f }
}

#[inline]
fn sin_turns(turns: f32) -> f32 {
    sin_rad_f64((wrap_phase(turns) as f64) * TAU_F64) as f32
}

#[inline]
fn cos_turns(turns: f32) -> f32 {
    cos_rad_f64((wrap_phase(turns) as f64) * TAU_F64) as f32
}

fn exp_f64(x: f64) -> f64 {
    let xc = clamp_f64(x, -40.0, 40.0);
    let ln2 = core::f64::consts::LN_2;
    let inv_ln2 = core::f64::consts::LOG2_E;
    let k_f = floor_f64(xc * inv_ln2 + 0.5);
    let k = k_f as i32;
    let r = xc - k_f * ln2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let r6 = r4 * r2;
    let er = 1.0 + r + 0.5 * r2 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let bits = ((k + 1023) as u64) << 52;
    er * f64::from_bits(bits)
}

fn sqrt_f32(x: f32) -> f32 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1FC0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

#[inline]
fn db_to_linear(db: f32) -> f32 {
    let ln10_over_20 = core::f64::consts::LN_10 / 20.0;
    exp_f64((db as f64) * ln10_over_20) as f32
}

#[inline]
fn tanh_pade(x: f32) -> f32 {
    let xc = clamp_f32(x, -3.5, 3.5);
    let x2 = xc * xc;
    xc * (27.0 + x2) / (27.0 + 9.0 * x2)
}

#[inline]
fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let samples = (time_ms * 0.001) * sample_rate_hz;
    if samples <= 0.0 {
        return 1.0;
    }
    (1.0 - exp_f64(-1.0 / (samples as f64))) as f32
}

#[derive(Debug, Clone, Copy)]
struct BiquadLowpass {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadLowpass {
    fn new(sample_rate_hz: f32, cutoff_hz: f32, q: f64) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        filter.update(sample_rate_hz, cutoff_hz, q);
        filter
    }

    fn update(&mut self, sample_rate_hz: f32, cutoff_hz: f32, q: f64) {
        let nyquist = (sample_rate_hz as f64) * 0.48;
        let fc = clamp_f64(cutoff_hz as f64, 80.0, nyquist);
        let omega = TAU_F64 * fc / (sample_rate_hz as f64);
        let sn = sin_rad_f64(omega);
        let cs = cos_rad_f64(omega);
        let alpha = sn / (2.0 * q);
        let a0_inv = 1.0 / (1.0 + alpha);
        let one_minus_cs = 1.0 - cs;
        self.b0 = (0.5 * one_minus_cs) * a0_inv;
        self.b1 = one_minus_cs * a0_inv;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cs) * a0_inv;
        self.a2 = (1.0 - alpha) * a0_inv;
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = input as f64;
        let y = self.b0 * x + self.z1;
        let mut nz1 = self.b1 * x - self.a1 * y + self.z2;
        let mut nz2 = self.b2 * x - self.a2 * y;
        if abs_f64(nz1) < 1.0e-24 {
            nz1 = 0.0;
        }
        if abs_f64(nz2) < 1.0e-24 {
            nz2 = 0.0;
        }
        self.z1 = nz1;
        self.z2 = nz2;
        y as f32
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct CascadeLowpass4 {
    stage1: BiquadLowpass,
    stage2: BiquadLowpass,
}

impl CascadeLowpass4 {
    fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        Self {
            stage1: BiquadLowpass::new(sample_rate_hz, cutoff_hz, 0.541_196_1),
            stage2: BiquadLowpass::new(sample_rate_hz, cutoff_hz, 1.306_563_0),
        }
    }

    fn update(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        self.stage1.update(sample_rate_hz, cutoff_hz, 0.541_196_1);
        self.stage2.update(sample_rate_hz, cutoff_hz, 1.306_563_0);
    }

    fn process(&mut self, input: f32) -> f32 {
        let mid = self.stage1.process(input);
        self.stage2.process(mid)
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct DcBlocker {
    prev_in: f32,
    prev_out: f32,
    pole: f32,
}

impl DcBlocker {
    fn new(sample_rate_hz: f32) -> Self {
        let cutoff = 18.0;
        let pole = exp_f64(-TAU_F64 * cutoff / (sample_rate_hz as f64)) as f32;
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            pole,
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        let cutoff = 18.0;
        self.pole = exp_f64(-TAU_F64 * cutoff / (sample_rate_hz as f64)) as f32;
    }

    fn process(&mut self, input: f32) -> f32 {
        let mut out = input - self.prev_in + self.pole * self.prev_out;
        if abs_f32(out) < DENORMAL_THRESHOLD {
            out = 0.0;
        }
        self.prev_in = input;
        self.prev_out = out;
        out
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct BbdCompander {
    env_pre: f32,
    env_post: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl BbdCompander {
    fn new(sample_rate_hz: f32) -> Self {
        Self {
            env_pre: 0.0,
            env_post: 0.0,
            attack_coeff: one_pole_coeff(4.0, sample_rate_hz),
            release_coeff: one_pole_coeff(45.0, sample_rate_hz),
        }
    }

    fn set_sample_rate(&mut self, sample_rate_hz: f32) {
        self.attack_coeff = one_pole_coeff(4.0, sample_rate_hz);
        self.release_coeff = one_pole_coeff(45.0, sample_rate_hz);
    }

    fn compress(&mut self, x: f32, amount: f32) -> f32 {
        let rect = abs_f32(x);
        let coeff = if rect > self.env_pre {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_pre += coeff * (rect - self.env_pre);
        if self.env_pre < DENORMAL_THRESHOLD {
            self.env_pre = 0.0;
        }
        let target_gain = 1.0 / sqrt_f32(self.env_pre + 0.025);
        let gain = 1.0 + amount * (clamp_f32(target_gain, 0.35, 3.2) - 1.0);
        x * gain
    }

    fn expand(&mut self, x: f32, amount: f32) -> f32 {
        let rect = abs_f32(x);
        let coeff = if rect > self.env_post {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env_post += coeff * (rect - self.env_post);
        if self.env_post < DENORMAL_THRESHOLD {
            self.env_post = 0.0;
        }
        let target_gain = sqrt_f32(self.env_post + 0.025);
        let gain = 1.0 + amount * (clamp_f32(target_gain, 0.3, 2.8) - 1.0);
        x * gain
    }

    fn reset(&mut self) {
        self.env_pre = 0.0;
        self.env_post = 0.0;
    }
}

#[derive(Debug, Clone)]
struct BbdDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_pos: usize,
    feedback_state: f32,
    damp_state: f32,
    damp_coeff: f32,
    anti_alias: CascadeLowpass4,
    reconstruction: CascadeLowpass4,
    dc_blocker: DcBlocker,
    compander: BbdCompander,
}

impl BbdDelayLine {
    fn new(sample_rate_hz: f32, cutoff_hz: f32) -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_pos: 0,
            feedback_state: 0.0,
            damp_state: 0.0,
            damp_coeff: one_pole_coeff(0.18, sample_rate_hz),
            anti_alias: CascadeLowpass4::new(sample_rate_hz, cutoff_hz),
            reconstruction: CascadeLowpass4::new(sample_rate_hz, cutoff_hz),
            dc_blocker: DcBlocker::new(sample_rate_hz),
            compander: BbdCompander::new(sample_rate_hz),
        }
    }

    fn update_filters(&mut self, sample_rate_hz: f32, cutoff_hz: f32) {
        self.damp_coeff = one_pole_coeff(0.18, sample_rate_hz);
        self.anti_alias.update(sample_rate_hz, cutoff_hz);
        self.reconstruction.update(sample_rate_hz, cutoff_hz);
        self.dc_blocker.set_sample_rate(sample_rate_hz);
        self.compander.set_sample_rate(sample_rate_hz);
    }

    fn push_sample(&mut self, input: f32, drive: f32, feedback: f32, compander_amount: f32) {
        let compressed = self.compander.compress(input, compander_amount);
        let fb = clamp_f32(self.feedback_state * feedback, -0.95, 0.95);
        let pre_filter = compressed + fb;
        let bandlimited = self.anti_alias.process(pre_filter);
        let saturated = tanh_pade(bandlimited * drive) / tanh_pade(drive);
        self.buffer[self.write_pos] = saturated;
        self.write_pos = (self.write_pos + 1) % MAX_DELAY_SAMPLES;
    }

    fn read_hermite(&self, delay_samples: f32) -> f32 {
        let max_delay = (MAX_DELAY_SAMPLES - 4) as f32;
        let d = clamp_f32(delay_samples, 2.0, max_delay);
        let int_delay = floor_f32(d);
        let frac = d - int_delay;
        let base_back = int_delay as usize;
        let len = MAX_DELAY_SAMPLES;

        let idx1 = (self.write_pos + len - (base_back % len)) % len;
        let idx0 = (idx1 + 1) % len;
        let idx2 = (idx1 + len - 1) % len;
        let idx3 = (idx1 + len - 2) % len;

        let y0 = self.buffer[idx0];
        let y1 = self.buffer[idx1];
        let y2 = self.buffer[idx2];
        let y3 = self.buffer[idx3];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }

    fn finish_wet_sample(
        &mut self,
        tap_a: f32,
        tap_b: f32,
        clock_noise: f32,
        compander_amount: f32,
    ) -> f32 {
        let summed = (tap_a + tap_b) * SQRT_HALF_F32 + clock_noise;
        let recon = self.reconstruction.process(summed);
        let expanded = self.compander.expand(recon, compander_amount);
        let clean = self.dc_blocker.process(expanded);
        self.damp_state += self.damp_coeff * (clean - self.damp_state);
        if abs_f32(self.damp_state) < DENORMAL_THRESHOLD {
            self.damp_state = 0.0;
        }
        self.feedback_state = self.damp_state;
        clean
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.feedback_state = 0.0;
        self.damp_state = 0.0;
        self.anti_alias.reset();
        self.reconstruction.reset();
        self.dc_blocker.reset();
        self.compander.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct ParamSmoother {
    current: f32,
    target: f32,
    coeff: f32,
}

impl ParamSmoother {
    fn new(initial: f32, time_ms: f32, sample_rate_hz: f32) -> Self {
        Self {
            current: initial,
            target: initial,
            coeff: one_pole_coeff(time_ms, sample_rate_hz),
        }
    }

    fn set_target(&mut self, target: f32) {
        self.target = target;
    }

    fn set_sample_rate(&mut self, time_ms: f32, sample_rate_hz: f32) {
        self.coeff = one_pole_coeff(time_ms, sample_rate_hz);
    }

    fn next(&mut self) -> f32 {
        self.current += self.coeff * (self.target - self.current);
        if abs_f32(self.target - self.current) < 1.0e-7 {
            self.current = self.target;
        }
        self.current
    }

    fn reset_to(&mut self, value: f32) {
        self.current = value;
        self.target = value;
    }
}

#[derive(Debug, Clone)]
pub struct BbdDualTapChorusDsp {
    sample_rate_hz: f32,
    config: BbdChorusConfig,
    left_line: BbdDelayLine,
    right_line: BbdDelayLine,
    lfo_phase: f32,
    noise_state: u32,
    rate_smooth: ParamSmoother,
    depth_smooth: ParamSmoother,
    base_delay_smooth: ParamSmoother,
    tap_spread_smooth: ParamSmoother,
    feedback_smooth: ParamSmoother,
    mix_smooth: ParamSmoother,
    drive_smooth: ParamSmoother,
    compander_smooth: ParamSmoother,
    output_gain_smooth: ParamSmoother,
    bypass_smooth: ParamSmoother,
    effective_clock_hz: f32,
    effective_cutoff_hz: f32,
    telemetry: BbdChorusTelemetry,
}

impl BbdDualTapChorusDsp {
    pub fn new(sample_rate_hz: f32, config: BbdChorusConfig) -> Result<Self, BbdChorusError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let (clock_hz, cutoff_hz) = compute_effective_clock_and_cutoff(
            config.base_delay_ms,
            config.anti_alias_cutoff_hz,
            sample_rate_hz,
        );
        let gain_lin = db_to_linear(config.output_gain_db);
        let bypass_init = if config.bypassed { 1.0 } else { 0.0 };

        let mut telemetry = BbdChorusTelemetry::empty();
        telemetry.effective_clock_hz = clock_hz;
        telemetry.effective_cutoff_hz = cutoff_hz;

        Ok(Self {
            sample_rate_hz,
            config,
            left_line: BbdDelayLine::new(sample_rate_hz, cutoff_hz),
            right_line: BbdDelayLine::new(sample_rate_hz, cutoff_hz),
            lfo_phase: 0.0,
            noise_state: INITIAL_NOISE_SEED,
            rate_smooth: ParamSmoother::new(config.rate_hz, PARAM_SMOOTH_MS, sample_rate_hz),
            depth_smooth: ParamSmoother::new(config.depth, PARAM_SMOOTH_MS, sample_rate_hz),
            base_delay_smooth: ParamSmoother::new(
                config.base_delay_ms,
                PARAM_SMOOTH_MS,
                sample_rate_hz,
            ),
            tap_spread_smooth: ParamSmoother::new(
                config.tap_spread_ms,
                PARAM_SMOOTH_MS,
                sample_rate_hz,
            ),
            feedback_smooth: ParamSmoother::new(config.feedback, PARAM_SMOOTH_MS, sample_rate_hz),
            mix_smooth: ParamSmoother::new(config.mix, PARAM_SMOOTH_MS, sample_rate_hz),
            drive_smooth: ParamSmoother::new(config.drive, PARAM_SMOOTH_MS, sample_rate_hz),
            compander_smooth: ParamSmoother::new(
                config.compander_amount,
                PARAM_SMOOTH_MS,
                sample_rate_hz,
            ),
            output_gain_smooth: ParamSmoother::new(gain_lin, PARAM_SMOOTH_MS, sample_rate_hz),
            bypass_smooth: ParamSmoother::new(bypass_init, BYPASS_RAMP_MS, sample_rate_hz),
            effective_clock_hz: clock_hz,
            effective_cutoff_hz: cutoff_hz,
            telemetry,
        })
    }

    pub fn from_mode(sample_rate_hz: f32, mode: BbdChorusMode) -> Result<Self, BbdChorusError> {
        Self::new(sample_rate_hz, BbdChorusConfig::for_mode(mode))
    }

    pub fn set_config(&mut self, config: BbdChorusConfig) -> Result<(), BbdChorusError> {
        config.validate()?;
        self.config = config;
        let (clock_hz, cutoff_hz) = compute_effective_clock_and_cutoff(
            config.base_delay_ms,
            config.anti_alias_cutoff_hz,
            self.sample_rate_hz,
        );
        self.effective_clock_hz = clock_hz;
        self.effective_cutoff_hz = cutoff_hz;
        self.left_line
            .update_filters(self.sample_rate_hz, cutoff_hz);
        self.right_line
            .update_filters(self.sample_rate_hz, cutoff_hz);
        self.rate_smooth.set_target(config.rate_hz);
        self.depth_smooth.set_target(config.depth);
        self.base_delay_smooth.set_target(config.base_delay_ms);
        self.tap_spread_smooth.set_target(config.tap_spread_ms);
        self.feedback_smooth.set_target(config.feedback);
        self.mix_smooth.set_target(config.mix);
        self.drive_smooth.set_target(config.drive);
        self.compander_smooth.set_target(config.compander_amount);
        self.output_gain_smooth
            .set_target(db_to_linear(config.output_gain_db));
        self.bypass_smooth
            .set_target(if config.bypassed { 1.0 } else { 0.0 });
        self.telemetry.effective_clock_hz = clock_hz;
        self.telemetry.effective_cutoff_hz = cutoff_hz;
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), BbdChorusError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        let (clock_hz, cutoff_hz) = compute_effective_clock_and_cutoff(
            self.config.base_delay_ms,
            self.config.anti_alias_cutoff_hz,
            sample_rate_hz,
        );
        self.effective_clock_hz = clock_hz;
        self.effective_cutoff_hz = cutoff_hz;
        self.left_line.update_filters(sample_rate_hz, cutoff_hz);
        self.right_line.update_filters(sample_rate_hz, cutoff_hz);
        self.rate_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.depth_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.base_delay_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.tap_spread_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.feedback_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.mix_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.drive_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.compander_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.output_gain_smooth
            .set_sample_rate(PARAM_SMOOTH_MS, sample_rate_hz);
        self.bypass_smooth
            .set_sample_rate(BYPASS_RAMP_MS, sample_rate_hz);
        self.telemetry.effective_clock_hz = clock_hz;
        self.telemetry.effective_cutoff_hz = cutoff_hz;
        Ok(())
    }

    pub fn set_bypassed(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
        self.bypass_smooth
            .set_target(if bypassed { 1.0 } else { 0.0 });
    }

    pub fn reset(&mut self) {
        self.left_line.reset();
        self.right_line.reset();
        self.lfo_phase = 0.0;
        self.noise_state = INITIAL_NOISE_SEED;
        self.rate_smooth.reset_to(self.config.rate_hz);
        self.depth_smooth.reset_to(self.config.depth);
        self.base_delay_smooth.reset_to(self.config.base_delay_ms);
        self.tap_spread_smooth.reset_to(self.config.tap_spread_ms);
        self.feedback_smooth.reset_to(self.config.feedback);
        self.mix_smooth.reset_to(self.config.mix);
        self.drive_smooth.reset_to(self.config.drive);
        self.compander_smooth.reset_to(self.config.compander_amount);
        self.output_gain_smooth
            .reset_to(db_to_linear(self.config.output_gain_db));
        self.bypass_smooth
            .reset_to(if self.config.bypassed { 1.0 } else { 0.0 });
        let mut telemetry = BbdChorusTelemetry::empty();
        telemetry.effective_clock_hz = self.effective_clock_hz;
        telemetry.effective_cutoff_hz = self.effective_cutoff_hz;
        self.telemetry = telemetry;
    }

    pub fn process_sample_stereo(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let (dry_l, l_bad) = sanitize_finite_sample(left_in);
        let (dry_r, r_bad) = sanitize_finite_sample(right_in);
        if l_bad {
            self.telemetry.sanitized_input_samples =
                self.telemetry.sanitized_input_samples.saturating_add(1);
        }
        if r_bad {
            self.telemetry.sanitized_input_samples =
                self.telemetry.sanitized_input_samples.saturating_add(1);
        }

        let in_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if in_peak > self.telemetry.peak_input_abs {
            self.telemetry.peak_input_abs = in_peak;
        }

        let rate_hz = self.rate_smooth.next();
        let depth = self.depth_smooth.next();
        let base_delay_ms = self.base_delay_smooth.next();
        let tap_spread_ms = self.tap_spread_smooth.next();
        let feedback = self.feedback_smooth.next();
        let mix = self.mix_smooth.next();
        let drive = self.drive_smooth.next();
        let compander_amount = self.compander_smooth.next();
        let out_gain = self.output_gain_smooth.next();
        let bypass_amt = self.bypass_smooth.next();

        let phase_l = self.lfo_phase;
        let phase_r = wrap_phase(phase_l + self.config.topology.right_phase_offset());
        self.lfo_phase = wrap_phase(phase_l + rate_hz / self.sample_rate_hz);

        let sin_l = sin_turns(phase_l);
        let cos_l = cos_turns(phase_l);
        let sin_r = sin_turns(phase_r);
        let cos_r = cos_turns(phase_r);

        let ms_to_samples = self.sample_rate_hz * 0.001;
        let base_samples = base_delay_ms * ms_to_samples;
        let spread_samples = tap_spread_ms * ms_to_samples;
        let depth_swing_samples = depth * (base_delay_ms * 0.42) * ms_to_samples;

        let delay_l_a = base_samples + depth_swing_samples * sin_l;
        let delay_l_b = base_samples + spread_samples + depth_swing_samples * cos_l;
        let delay_r_a = base_samples + depth_swing_samples * sin_r;
        let delay_r_b = base_samples + spread_samples + depth_swing_samples * cos_r;

        self.left_line
            .push_sample(dry_l, drive, feedback, compander_amount);
        self.right_line
            .push_sample(dry_r, drive, feedback, compander_amount);

        let noise_gain = db_to_linear(self.config.clock_noise_db);
        let noise_l = self.next_noise_sample() * noise_gain;
        let noise_r = self.next_noise_sample() * noise_gain;

        let l_tap_a = self.left_line.read_hermite(delay_l_a);
        let l_tap_b = self.left_line.read_hermite(delay_l_b);
        let r_tap_a = self.right_line.read_hermite(delay_r_a);
        let r_tap_b = self.right_line.read_hermite(delay_r_b);

        let wet_l = self
            .left_line
            .finish_wet_sample(l_tap_a, l_tap_b, noise_l, compander_amount);
        let wet_r = self
            .right_line
            .finish_wet_sample(r_tap_a, r_tap_b, noise_r, compander_amount);

        let dry_weight = 1.0 - mix;
        let active_l = (dry_l * dry_weight + wet_l * mix) * out_gain;
        let active_r = (dry_r * dry_weight + wet_r * mix) * out_gain;

        let raw_out_l = dry_l * bypass_amt + active_l * (1.0 - bypass_amt);
        let raw_out_r = dry_r * bypass_amt + active_r * (1.0 - bypass_amt);

        let (out_l, bad_out_l) = sanitize_finite_sample(raw_out_l);
        let (out_r, bad_out_r) = sanitize_finite_sample(raw_out_r);
        if bad_out_l {
            self.telemetry.sanitized_output_samples =
                self.telemetry.sanitized_output_samples.saturating_add(1);
        }
        if bad_out_r {
            self.telemetry.sanitized_output_samples =
                self.telemetry.sanitized_output_samples.saturating_add(1);
        }

        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if out_peak > self.telemetry.peak_output_abs {
            self.telemetry.peak_output_abs = out_peak;
        }
        self.telemetry.frames_processed = self.telemetry.frames_processed.saturating_add(1);
        self.telemetry.lfo_phase_a = phase_l;
        self.telemetry.lfo_phase_b = phase_r;

        (out_l, out_r)
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let (out_l, out_r) = self.process_sample_stereo(input, input);
        0.5 * (out_l + out_r)
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BbdChorusError> {
        if left.len() != right.len() {
            return Err(BbdChorusError::BlockLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_sample_stereo(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> BbdChorusTelemetry {
        self.telemetry
    }

    pub fn config(&self) -> BbdChorusConfig {
        self.config
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    fn next_noise_sample(&mut self) -> f32 {
        let mut x = self.noise_state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.noise_state = x;
        let norm = (x as f32) * (1.0 / 2_147_483_648.0);
        norm - 1.0
    }
}

#[inline]
fn max_f32(a: f32, b: f32) -> f32 {
    if a > b { a } else { b }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), BbdChorusError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(BbdChorusError::InvalidSampleRate);
    }
    Ok(())
}

fn compute_effective_clock_and_cutoff(
    base_delay_ms: f32,
    requested_cutoff_hz: f32,
    sample_rate_hz: f32,
) -> (f32, f32) {
    let delay_sec = clamp_f32(base_delay_ms * 0.001, 0.001, 0.05);
    let clock_hz = BBD_CELL_COUNT / (2.0 * delay_sec);
    let bbd_nyquist_safe = clock_hz * 0.42;
    let host_nyquist_safe = sample_rate_hz * 0.44;
    let max_safe = if bbd_nyquist_safe < host_nyquist_safe {
        bbd_nyquist_safe
    } else {
        host_nyquist_safe
    };
    let effective_cutoff = clamp_f32(requested_cutoff_hz, 200.0, max_safe);
    (clock_hz, effective_cutoff)
}
