#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_DELAY_SAMPLES: usize = 8192;
const DELAY_BUFFER_MASK: usize = MAX_DELAY_SAMPLES - 1;
const MIN_DELAY_SAMPLES: f32 = 2.0;
const MAX_READ_DELAY_SAMPLES: f32 = (MAX_DELAY_SAMPLES - 4) as f32;

const MAX_TAPS: usize = 8;
const DIFFUSER_STAGES: usize = 4;
const MAX_DIFFUSER_LEN: usize = 512;
const DIFFUSER_MASK: usize = MAX_DIFFUSER_LEN - 1;

const BASE_DIFFUSER_LENGTHS_LEFT: [usize; DIFFUSER_STAGES] = [113, 197, 311, 449];
const BASE_DIFFUSER_LENGTHS_RIGHT: [usize; DIFFUSER_STAGES] = [127, 211, 331, 467];

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MAX_FEEDBACK: f32 = 0.995;
const MAX_DIFFUSION_AMOUNT: f32 = 0.85;
const MIN_DIFFUSION_SIZE_SCALE: f32 = 0.25;
const MAX_DIFFUSION_SIZE_SCALE: f32 = 1.0;
const MIN_DAMPING_HZ: f32 = 20.0;
const MAX_STEREO_WIDTH: f32 = 2.0;
const MIN_SATURATION_DRIVE: f32 = 0.25;
const MAX_SATURATION_DRIVE: f32 = 12.0;
const MIN_SATURATION_CEILING: f32 = 0.1;
const MAX_SATURATION_CEILING: f32 = 4.0;
const MAX_TAP_GAIN: f32 = 2.0;
const DENORMAL_THRESHOLD: f32 = 1.0e-20;

const TWO_PI_F32: f32 = core::f32::consts::TAU;
const LN2_F32: f32 = core::f32::consts::LN_2;
const INV_LN2_F32: f32 = 1.442_695_1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayDiffusionError {
    InvalidSampleRate,
    InvalidDelayTime,
    InvalidFeedback,
    InvalidCrossFeedback,
    InvalidInputPingPan,
    InvalidDampingFrequency,
    InvalidDiffusionAmount,
    InvalidDiffusionMix,
    InvalidDiffusionSizeScale,
    InvalidStereoWidth,
    InvalidDryWetMix,
    InvalidSaturationDrive,
    InvalidSaturationCeiling,
    InvalidTapCount,
    InvalidTapConfig,
    InvalidChannelBufferLength,
    InvalidInterleavedBufferLength,
}

impl DelayDiffusionError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：须位于 8000 至 384000 Hz",
            Self::InvalidDelayTime => "延迟时间无效：超出环形缓冲延迟范围",
            Self::InvalidFeedback => "反馈系数无效：须位于 0.0 至 0.995",
            Self::InvalidCrossFeedback => "交叉反馈系数无效：须位于 0.0 至 1.0",
            Self::InvalidInputPingPan => "输入乒乓声像偏置无效：须位于 -1.0 至 1.0",
            Self::InvalidDampingFrequency => "阻尼滤波频率无效：高通须小于低通且低于奈奎斯特频率",
            Self::InvalidDiffusionAmount => "全通扩散系数无效：须位于 0.0 至 0.85",
            Self::InvalidDiffusionMix => "全通扩散混合比无效：须位于 0.0 至 1.0",
            Self::InvalidDiffusionSizeScale => "全通扩散尺寸比例无效：须位于 0.25 至 1.0",
            Self::InvalidStereoWidth => "立体声宽度无效：须位于 0.0 至 2.0",
            Self::InvalidDryWetMix => "干湿比无效：须位于 0.0 至 1.0",
            Self::InvalidSaturationDrive => "软饱和驱动量无效：须位于 0.25 至 12.0",
            Self::InvalidSaturationCeiling => "防自激限幅门限无效：须位于 0.1 至 4.0",
            Self::InvalidTapCount => "多抽头数量无效：须位于 0 至 8",
            Self::InvalidTapConfig => "抽头参数无效：延迟、增益或声像超范围",
            Self::InvalidChannelBufferLength => "左右声道缓冲区长度不一致",
            Self::InvalidInterleavedBufferLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for DelayDiffusionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Linear,
    CubicHermite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaturationMode {
    Bypass,
    SoftTanh,
    AsymmetricWarm,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackRoutingMode {
    DualMono,
    PingPong,
    CrossMatrix,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoFrame {
    pub left: f32,
    pub right: f32,
}

impl StereoFrame {
    pub fn new(left: f32, right: f32) -> Self {
        Self { left, right }
    }

    pub fn silence() -> Self {
        Self {
            left: 0.0,
            right: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayTapConfig {
    pub delay_ms: f32,
    pub gain: f32,
    pub pan: f32,
    pub enabled: bool,
}

impl DelayTapConfig {
    pub fn disabled() -> Self {
        Self {
            delay_ms: 10.0,
            gain: 0.0,
            pan: 0.0,
            enabled: false,
        }
    }

    pub fn new(delay_ms: f32, gain: f32, pan: f32) -> Self {
        Self {
            delay_ms,
            gain,
            pan,
            enabled: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FeedbackDampingConfig {
    pub highpass_hz: f32,
    pub lowpass_hz: f32,
    pub enabled: bool,
}

impl FeedbackDampingConfig {
    pub fn default_config() -> Self {
        Self {
            highpass_hz: 120.0,
            lowpass_hz: 6_500.0,
            enabled: true,
        }
    }

    pub fn bypassed() -> Self {
        Self {
            highpass_hz: 80.0,
            lowpass_hz: 12_000.0,
            enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiffusionConfig {
    pub amount: f32,
    pub mix: f32,
    pub size_scale: f32,
    pub enabled: bool,
}

impl DiffusionConfig {
    pub fn default_config() -> Self {
        Self {
            amount: 0.55,
            mix: 0.35,
            size_scale: 0.85,
            enabled: true,
        }
    }

    pub fn bypassed() -> Self {
        Self {
            amount: 0.0,
            mix: 0.0,
            size_scale: 1.0,
            enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SaturationConfig {
    pub mode: SaturationMode,
    pub drive: f32,
    pub ceiling: f32,
}

impl SaturationConfig {
    pub fn default_config() -> Self {
        Self {
            mode: SaturationMode::SoftTanh,
            drive: 1.5,
            ceiling: 1.0,
        }
    }

    pub fn bypassed() -> Self {
        Self {
            mode: SaturationMode::Bypass,
            drive: 1.0,
            ceiling: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PingPongDelayDiffusionConfig {
    pub sample_rate_hz: f32,
    pub base_delay_left_ms: f32,
    pub base_delay_right_ms: f32,
    pub interpolation: InterpolationMode,
    pub routing: FeedbackRoutingMode,
    pub feedback: f32,
    pub cross_feedback: f32,
    pub input_ping_pan: f32,
    pub stereo_width: f32,
    pub dry_wet: f32,
    pub damping: FeedbackDampingConfig,
    pub diffusion: DiffusionConfig,
    pub saturation: SaturationConfig,
    pub tap_count: usize,
    pub taps: [DelayTapConfig; MAX_TAPS],
}

impl PingPongDelayDiffusionConfig {
    pub fn default_at_sample_rate(sample_rate_hz: f32) -> Self {
        let mut taps = [DelayTapConfig::disabled(); MAX_TAPS];
        taps[0] = DelayTapConfig::new(25.0, 0.35, -0.65);
        taps[1] = DelayTapConfig::new(50.0, 0.28, 0.65);
        taps[2] = DelayTapConfig::new(75.0, 0.22, -0.35);
        taps[3] = DelayTapConfig::new(100.0, 0.18, 0.35);
        Self {
            sample_rate_hz,
            base_delay_left_ms: 60.0,
            base_delay_right_ms: 60.0,
            interpolation: InterpolationMode::CubicHermite,
            routing: FeedbackRoutingMode::PingPong,
            feedback: 0.48,
            cross_feedback: 0.5,
            input_ping_pan: 0.0,
            stereo_width: 1.0,
            dry_wet: 0.4,
            damping: FeedbackDampingConfig::default_config(),
            diffusion: DiffusionConfig::default_config(),
            saturation: SaturationConfig::default_config(),
            tap_count: 4,
            taps,
        }
    }

    pub fn classic_ping_pong(sample_rate_hz: f32, delay_ms: f32) -> Self {
        let mut cfg = Self::default_at_sample_rate(sample_rate_hz);
        cfg.base_delay_left_ms = delay_ms;
        cfg.base_delay_right_ms = delay_ms;
        cfg.feedback = 0.55;
        cfg.cross_feedback = 1.0;
        cfg.input_ping_pan = -1.0;
        cfg.dry_wet = 0.5;
        cfg.diffusion = DiffusionConfig::bypassed();
        cfg.tap_count = 0;
        cfg.taps = [DelayTapConfig::disabled(); MAX_TAPS];
        cfg
    }

    pub fn diffused_ambient_taps(sample_rate_hz: f32) -> Self {
        let mut cfg = Self::default_at_sample_rate(sample_rate_hz);
        cfg.base_delay_left_ms = 85.0;
        cfg.base_delay_right_ms = 97.5;
        cfg.routing = FeedbackRoutingMode::CrossMatrix;
        cfg.feedback = 0.65;
        cfg.cross_feedback = 0.6;
        cfg.stereo_width = 1.25;
        cfg.dry_wet = 0.55;
        cfg.damping = FeedbackDampingConfig {
            highpass_hz: 160.0,
            lowpass_hz: 4_800.0,
            enabled: true,
        };
        cfg.diffusion = DiffusionConfig {
            amount: 0.68,
            mix: 0.65,
            size_scale: 1.0,
            enabled: true,
        };
        cfg.saturation = SaturationConfig {
            mode: SaturationMode::AsymmetricWarm,
            drive: 1.8,
            ceiling: 1.0,
        };
        cfg.tap_count = 6;
        cfg.taps[0] = DelayTapConfig::new(18.5, 0.30, -0.8);
        cfg.taps[1] = DelayTapConfig::new(34.2, 0.27, 0.75);
        cfg.taps[2] = DelayTapConfig::new(53.7, 0.24, -0.5);
        cfg.taps[3] = DelayTapConfig::new(79.1, 0.20, 0.5);
        cfg.taps[4] = DelayTapConfig::new(107.4, 0.16, -0.25);
        cfg.taps[5] = DelayTapConfig::new(131.8, 0.12, 0.25);
        cfg
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DelayDiffusionTelemetry {
    pub peak_left: f32,
    pub peak_right: f32,
    pub feedback_energy: f32,
    pub saturation_engaged_frames: u64,
    pub processed_frames: u64,
}

impl DelayDiffusionTelemetry {
    fn new() -> Self {
        Self {
            peak_left: 0.0,
            peak_right: 0.0,
            feedback_energy: 0.0,
            saturation_engaged_frames: 0,
            processed_frames: 0,
        }
    }
}

#[inline]
fn in_range(v: f32, lo: f32, hi: f32) -> bool {
    v.is_finite() && v >= lo && v <= hi
}

#[inline]
fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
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
fn flush_denormal(x: f32) -> f32 {
    if abs_f32(x) < DENORMAL_THRESHOLD {
        0.0
    } else {
        x
    }
}

#[inline]
fn sanitize_sample(x: f32) -> f32 {
    if !x.is_finite() {
        0.0
    } else {
        flush_denormal(x)
    }
}

#[inline]
fn floor_non_negative_usize(x: f32) -> usize {
    if x <= 0.0 || !x.is_finite() {
        0
    } else {
        x as usize
    }
}

#[inline]
fn sqrt_approx(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let mut y = f32::from_bits((x.to_bits() >> 1) + 0x1fc0_0000);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    0.5 * (y + x / y)
}

#[inline]
fn exp_approx(x: f32) -> f32 {
    if !x.is_finite() || x < -80.0 {
        return 0.0;
    }
    if x > 80.0 {
        return 5.540_622_4e34;
    }
    let scaled = x * INV_LN2_F32;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = x - (k as f32) * LN2_F32;
    let poly = 1.0
        + r * (1.0
            + r * (0.5
                + r * (0.166_666_67
                    + r * (0.041_666_668 + r * (0.008_333_334 + r * 0.001_388_889)))));
    poly * f32::from_bits(((k + 127) as u32) << 23)
}

#[inline]
fn tanh_approx(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let ax = abs_f32(x);
    if ax < 0.001 {
        return x;
    }
    let e_neg = exp_approx(-2.0 * ax);
    let mag = (1.0 - e_neg) / (1.0 + e_neg);
    if x < 0.0 { -mag } else { mag }
}

#[inline]
fn one_pole_coeff(cutoff_hz: f32, sample_rate_hz: f32) -> f32 {
    clamp_f32(
        1.0 - exp_approx(-TWO_PI_F32 * cutoff_hz / sample_rate_hz),
        0.0,
        1.0,
    )
}

#[inline]
fn ms_to_samples(delay_ms: f32, sample_rate_hz: f32) -> f32 {
    delay_ms * 0.001 * sample_rate_hz
}

#[inline]
fn apply_saturation(sample: f32, cfg: SaturationConfig) -> (f32, bool) {
    let clean = sanitize_sample(sample);
    let ceiling = cfg.ceiling;
    match cfg.mode {
        SaturationMode::Bypass => (
            clamp_f32(clean, -ceiling, ceiling),
            abs_f32(clean) > ceiling,
        ),
        SaturationMode::SoftTanh => {
            let norm = (clean * cfg.drive) / ceiling;
            let shaped = ceiling * tanh_approx(norm);
            (
                flush_denormal(shaped),
                abs_f32(norm) > 0.65 || abs_f32(shaped - clean) > 1.0e-4,
            )
        }
        SaturationMode::AsymmetricWarm => {
            let bias = 0.08;
            let zero_offset = tanh_approx(bias);
            let norm = (clean * cfg.drive) / ceiling;
            let raw = tanh_approx(norm + bias) - zero_offset;
            let balanced = if raw >= 0.0 {
                raw / (1.0 - zero_offset)
            } else {
                raw / (1.0 + zero_offset)
            };
            let shaped = clamp_f32(ceiling * balanced, -ceiling, ceiling);
            (
                flush_denormal(shaped),
                abs_f32(norm) > 0.55 || abs_f32(shaped - clean) > 1.0e-4,
            )
        }
    }
}

struct FractionalDelayLine {
    buffer: [f32; MAX_DELAY_SAMPLES],
    write_idx: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DELAY_SAMPLES];
        self.write_idx = 0;
    }

    #[inline]
    fn push(&mut self, sample: f32) {
        self.buffer[self.write_idx] = sanitize_sample(sample);
        self.write_idx = (self.write_idx + 1) & DELAY_BUFFER_MASK;
    }

    #[inline]
    fn tap_at_offset(&self, offset: usize) -> f32 {
        self.buffer[self.write_idx.wrapping_sub(offset) & DELAY_BUFFER_MASK]
    }

    #[inline]
    fn read(&self, delay_samples: f32, mode: InterpolationMode) -> f32 {
        match mode {
            InterpolationMode::Linear => {
                let clamped = clamp_f32(delay_samples, 1.0, MAX_READ_DELAY_SAMPLES);
                let int_part = floor_non_negative_usize(clamped);
                let frac = clamped - (int_part as f32);
                let s0 = self.tap_at_offset(int_part);
                let s1 = self.tap_at_offset(int_part + 1);
                s0 + frac * (s1 - s0)
            }
            InterpolationMode::CubicHermite => {
                let clamped = clamp_f32(delay_samples, MIN_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES);
                let int_part = floor_non_negative_usize(clamped);
                let frac = clamped - (int_part as f32);
                let ym1 = self.tap_at_offset(int_part - 1);
                let y0 = self.tap_at_offset(int_part);
                let y1 = self.tap_at_offset(int_part + 1);
                let y2 = self.tap_at_offset(int_part + 2);
                let c1 = 0.5 * (y1 - ym1);
                let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
                let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
                ((c3 * frac + c2) * frac + c1) * frac + y0
            }
        }
    }
}

struct FeedbackDampingFilter {
    hp_state: f32,
    lp_state: f32,
    hp_coeff: f32,
    lp_coeff: f32,
    enabled: bool,
}

impl FeedbackDampingFilter {
    fn new() -> Self {
        Self {
            hp_state: 0.0,
            lp_state: 0.0,
            hp_coeff: 0.01,
            lp_coeff: 0.5,
            enabled: true,
        }
    }

    fn configure(&mut self, cfg: FeedbackDampingConfig, sample_rate_hz: f32) {
        self.enabled = cfg.enabled;
        self.hp_coeff = one_pole_coeff(cfg.highpass_hz, sample_rate_hz);
        self.lp_coeff = one_pole_coeff(cfg.lowpass_hz, sample_rate_hz);
    }

    fn reset(&mut self) {
        self.hp_state = 0.0;
        self.lp_state = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_sample(input);
        if !self.enabled {
            return x;
        }
        self.hp_state = flush_denormal(self.hp_state + self.hp_coeff * (x - self.hp_state));
        let hp_out = x - self.hp_state;
        self.lp_state = flush_denormal(self.lp_state + self.lp_coeff * (hp_out - self.lp_state));
        self.lp_state
    }
}

struct AllpassStage {
    buffer: [f32; MAX_DIFFUSER_LEN],
    write_idx: usize,
    delay_len: usize,
}

impl AllpassStage {
    fn new(delay_len: usize) -> Self {
        Self {
            buffer: [0.0; MAX_DIFFUSER_LEN],
            write_idx: 0,
            delay_len: delay_len.clamp(1, MAX_DIFFUSER_LEN - 1),
        }
    }

    fn set_delay_len(&mut self, delay_len: usize) {
        self.delay_len = delay_len.clamp(1, MAX_DIFFUSER_LEN - 1);
    }

    fn reset(&mut self) {
        self.buffer = [0.0; MAX_DIFFUSER_LEN];
        self.write_idx = 0;
    }

    #[inline]
    fn process(&mut self, input: f32, coeff: f32) -> f32 {
        let x = sanitize_sample(input);
        let read_idx = self.write_idx.wrapping_sub(self.delay_len) & DIFFUSER_MASK;
        let delayed = self.buffer[read_idx];
        let v = flush_denormal(x + coeff * delayed);
        self.buffer[self.write_idx] = v;
        self.write_idx = (self.write_idx + 1) & DIFFUSER_MASK;
        flush_denormal(delayed - coeff * v)
    }
}

struct AllpassDiffuserBank {
    stages: [AllpassStage; DIFFUSER_STAGES],
    base_lengths: [usize; DIFFUSER_STAGES],
}

impl AllpassDiffuserBank {
    fn new(base_lengths: [usize; DIFFUSER_STAGES]) -> Self {
        Self {
            stages: [
                AllpassStage::new(base_lengths[0]),
                AllpassStage::new(base_lengths[1]),
                AllpassStage::new(base_lengths[2]),
                AllpassStage::new(base_lengths[3]),
            ],
            base_lengths,
        }
    }

    fn configure(&mut self, size_scale: f32) {
        let scale = clamp_f32(
            size_scale,
            MIN_DIFFUSION_SIZE_SCALE,
            MAX_DIFFUSION_SIZE_SCALE,
        );
        for idx in 0..DIFFUSER_STAGES {
            let scaled = floor_non_negative_usize((self.base_lengths[idx] as f32) * scale + 0.5);
            self.stages[idx].set_delay_len(scaled.max(1));
        }
    }

    fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.reset();
        }
    }

    #[inline]
    fn process(&mut self, input: f32, cfg: DiffusionConfig) -> f32 {
        let x = sanitize_sample(input);
        if !cfg.enabled || cfg.mix <= 0.0 || cfg.amount <= 0.0 {
            return x;
        }
        let mut sig = x;
        for idx in 0..DIFFUSER_STAGES {
            let stage_sign = if (idx & 1) == 0 { 1.0 } else { -1.0 };
            sig = self.stages[idx].process(sig, cfg.amount * stage_sign);
        }
        flush_denormal(x * (1.0 - cfg.mix) + sig * cfg.mix)
    }
}

pub struct MultiTapPingPongDelayDiffusionDsp {
    config: PingPongDelayDiffusionConfig,
    delay_left: FractionalDelayLine,
    delay_right: FractionalDelayLine,
    damping_left: FeedbackDampingFilter,
    damping_right: FeedbackDampingFilter,
    diffuser_left: AllpassDiffuserBank,
    diffuser_right: AllpassDiffuserBank,
    base_delay_left_samples: f32,
    base_delay_right_samples: f32,
    tap_delay_samples: [f32; MAX_TAPS],
    tap_pan_left: [f32; MAX_TAPS],
    tap_pan_right: [f32; MAX_TAPS],
    telemetry: DelayDiffusionTelemetry,
}

impl MultiTapPingPongDelayDiffusionDsp {
    pub fn max_delay_ms_for_sample_rate(sample_rate_hz: f32) -> Result<f32, DelayDiffusionError> {
        if !in_range(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(DelayDiffusionError::InvalidSampleRate);
        }
        Ok((MAX_READ_DELAY_SAMPLES * 1000.0) / sample_rate_hz)
    }

    pub fn min_delay_ms_for_sample_rate(sample_rate_hz: f32) -> Result<f32, DelayDiffusionError> {
        if !in_range(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(DelayDiffusionError::InvalidSampleRate);
        }
        Ok((MIN_DELAY_SAMPLES * 1000.0) / sample_rate_hz)
    }

    pub fn validate_config(
        config: &PingPongDelayDiffusionConfig,
    ) -> Result<(), DelayDiffusionError> {
        use DelayDiffusionError as E;
        let sr = config.sample_rate_hz;
        if !in_range(sr, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(E::InvalidSampleRate);
        }
        let dl = ms_to_samples(config.base_delay_left_ms, sr);
        let dr = ms_to_samples(config.base_delay_right_ms, sr);
        if !in_range(dl, MIN_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES)
            || !in_range(dr, MIN_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES)
        {
            return Err(E::InvalidDelayTime);
        }
        if !in_range(config.feedback, 0.0, MAX_FEEDBACK) {
            return Err(E::InvalidFeedback);
        }
        if !in_range(config.cross_feedback, 0.0, 1.0) {
            return Err(E::InvalidCrossFeedback);
        }
        if !in_range(config.input_ping_pan, -1.0, 1.0) {
            return Err(E::InvalidInputPingPan);
        }
        let nyq = sr * 0.49;
        let d = config.damping;
        if !in_range(d.highpass_hz, MIN_DAMPING_HZ, nyq)
            || !in_range(d.lowpass_hz, MIN_DAMPING_HZ, nyq)
            || d.highpass_hz >= d.lowpass_hz
        {
            return Err(E::InvalidDampingFrequency);
        }
        let df = config.diffusion;
        if !in_range(df.amount, 0.0, MAX_DIFFUSION_AMOUNT) {
            return Err(E::InvalidDiffusionAmount);
        }
        if !in_range(df.mix, 0.0, 1.0) {
            return Err(E::InvalidDiffusionMix);
        }
        if !in_range(
            df.size_scale,
            MIN_DIFFUSION_SIZE_SCALE,
            MAX_DIFFUSION_SIZE_SCALE,
        ) {
            return Err(E::InvalidDiffusionSizeScale);
        }
        if !in_range(config.stereo_width, 0.0, MAX_STEREO_WIDTH) {
            return Err(E::InvalidStereoWidth);
        }
        if !in_range(config.dry_wet, 0.0, 1.0) {
            return Err(E::InvalidDryWetMix);
        }
        let sat = config.saturation;
        if !in_range(sat.drive, MIN_SATURATION_DRIVE, MAX_SATURATION_DRIVE) {
            return Err(E::InvalidSaturationDrive);
        }
        if !in_range(sat.ceiling, MIN_SATURATION_CEILING, MAX_SATURATION_CEILING) {
            return Err(E::InvalidSaturationCeiling);
        }
        if config.tap_count > MAX_TAPS {
            return Err(E::InvalidTapCount);
        }
        for idx in 0..config.tap_count {
            let tap = config.taps[idx];
            if tap.enabled {
                let td = ms_to_samples(tap.delay_ms, sr);
                if !in_range(td, MIN_DELAY_SAMPLES, MAX_READ_DELAY_SAMPLES)
                    || !in_range(tap.gain, 0.0, MAX_TAP_GAIN)
                    || !in_range(tap.pan, -1.0, 1.0)
                {
                    return Err(E::InvalidTapConfig);
                }
            }
        }
        Ok(())
    }

    pub fn new(config: PingPongDelayDiffusionConfig) -> Result<Self, DelayDiffusionError> {
        Self::validate_config(&config)?;
        let mut instance = Self {
            config,
            delay_left: FractionalDelayLine::new(),
            delay_right: FractionalDelayLine::new(),
            damping_left: FeedbackDampingFilter::new(),
            damping_right: FeedbackDampingFilter::new(),
            diffuser_left: AllpassDiffuserBank::new(BASE_DIFFUSER_LENGTHS_LEFT),
            diffuser_right: AllpassDiffuserBank::new(BASE_DIFFUSER_LENGTHS_RIGHT),
            base_delay_left_samples: MIN_DELAY_SAMPLES,
            base_delay_right_samples: MIN_DELAY_SAMPLES,
            tap_delay_samples: [MIN_DELAY_SAMPLES; MAX_TAPS],
            tap_pan_left: [0.0; MAX_TAPS],
            tap_pan_right: [0.0; MAX_TAPS],
            telemetry: DelayDiffusionTelemetry::new(),
        };
        instance.apply_cached_parameters();
        Ok(instance)
    }

    pub fn update_config(
        &mut self,
        config: PingPongDelayDiffusionConfig,
    ) -> Result<(), DelayDiffusionError> {
        Self::validate_config(&config)?;
        self.config = config;
        self.apply_cached_parameters();
        Ok(())
    }

    fn apply_cached_parameters(&mut self) {
        let sr = self.config.sample_rate_hz;
        self.base_delay_left_samples = ms_to_samples(self.config.base_delay_left_ms, sr);
        self.base_delay_right_samples = ms_to_samples(self.config.base_delay_right_ms, sr);
        self.damping_left.configure(self.config.damping, sr);
        self.damping_right.configure(self.config.damping, sr);
        self.diffuser_left
            .configure(self.config.diffusion.size_scale);
        self.diffuser_right
            .configure(self.config.diffusion.size_scale);
        for idx in 0..MAX_TAPS {
            if idx < self.config.tap_count && self.config.taps[idx].enabled {
                let tap = self.config.taps[idx];
                self.tap_delay_samples[idx] = ms_to_samples(tap.delay_ms, sr);
                self.tap_pan_left[idx] = sqrt_approx(0.5 * (1.0 - tap.pan));
                self.tap_pan_right[idx] = sqrt_approx(0.5 * (1.0 + tap.pan));
            } else {
                self.tap_delay_samples[idx] = MIN_DELAY_SAMPLES;
                self.tap_pan_left[idx] = 0.0;
                self.tap_pan_right[idx] = 0.0;
            }
        }
    }

    pub fn config(&self) -> PingPongDelayDiffusionConfig {
        self.config
    }

    pub fn telemetry(&self) -> DelayDiffusionTelemetry {
        self.telemetry
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = DelayDiffusionTelemetry::new();
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.damping_left.reset();
        self.damping_right.reset();
        self.diffuser_left.reset();
        self.diffuser_right.reset();
        self.telemetry = DelayDiffusionTelemetry::new();
    }

    #[inline]
    fn route_input(&self, in_l: f32, in_r: f32) -> (f32, f32) {
        let pan = self.config.input_ping_pan;
        if pan < 0.0 {
            let alpha = -pan;
            (in_l + alpha * in_r, (1.0 - alpha) * in_r)
        } else if pan > 0.0 {
            let alpha = pan;
            ((1.0 - alpha) * in_l, in_r + alpha * in_l)
        } else {
            (in_l, in_r)
        }
    }

    #[inline]
    fn route_feedback(&self, base_l: f32, base_r: f32) -> (f32, f32) {
        let fb = self.config.feedback;
        match self.config.routing {
            FeedbackRoutingMode::DualMono => (base_l * fb, base_r * fb),
            FeedbackRoutingMode::PingPong => (base_r * fb, base_l * fb),
            FeedbackRoutingMode::CrossMatrix => {
                let cross = fb * self.config.cross_feedback;
                let direct = fb * (1.0 - self.config.cross_feedback);
                (
                    base_l * direct + base_r * cross,
                    base_r * direct + base_l * cross,
                )
            }
        }
    }

    #[inline]
    fn sum_taps(&self) -> (f32, f32) {
        let mut sum_l = 0.0;
        let mut sum_r = 0.0;
        let mode = self.config.interpolation;
        for idx in 0..self.config.tap_count {
            let tap = self.config.taps[idx];
            if tap.enabled && tap.gain > 0.0 {
                let d = self.tap_delay_samples[idx];
                let tl = self.delay_left.read(d, mode);
                let tr = self.delay_right.read(d, mode);
                let tap_mono = 0.5 * (tl + tr) * tap.gain;
                sum_l += tap_mono * self.tap_pan_left[idx];
                sum_r += tap_mono * self.tap_pan_right[idx];
            }
        }
        (sum_l, sum_r)
    }

    #[inline]
    pub fn process_frame(&mut self, input: StereoFrame) -> StereoFrame {
        let in_l = sanitize_sample(input.left);
        let in_r = sanitize_sample(input.right);

        let mode = self.config.interpolation;
        let base_l = self.delay_left.read(self.base_delay_left_samples, mode);
        let base_r = self.delay_right.read(self.base_delay_right_samples, mode);

        let (tap_l, tap_r) = self.sum_taps();
        let (fb_raw_l, fb_raw_r) = self.route_feedback(base_l, base_r);
        let fb_damp_l = self.damping_left.process(fb_raw_l);
        let fb_damp_r = self.damping_right.process(fb_raw_r);

        let (feed_l, feed_r) = self.route_input(in_l, in_r);
        let (write_sat_l, sat_l) = apply_saturation(feed_l + fb_damp_l, self.config.saturation);
        let (write_sat_r, sat_r) = apply_saturation(feed_r + fb_damp_r, self.config.saturation);

        self.delay_left.push(write_sat_l);
        self.delay_right.push(write_sat_r);

        let diff_l = self
            .diffuser_left
            .process(base_l + tap_l, self.config.diffusion);
        let diff_r = self
            .diffuser_right
            .process(base_r + tap_r, self.config.diffusion);

        let mid = 0.5 * (diff_l + diff_r);
        let side = 0.5 * (diff_l - diff_r);
        let wet_l = mid + side * self.config.stereo_width;
        let wet_r = mid - side * self.config.stereo_width;

        let mix = self.config.dry_wet;
        let dry = 1.0 - mix;
        let out_l = sanitize_sample(in_l * dry + wet_l * mix);
        let out_r = sanitize_sample(in_r * dry + wet_r * mix);

        let abs_l = abs_f32(out_l);
        let abs_r = abs_f32(out_r);
        if abs_l > self.telemetry.peak_left {
            self.telemetry.peak_left = abs_l;
        }
        if abs_r > self.telemetry.peak_right {
            self.telemetry.peak_right = abs_r;
        }
        let fb_sq = 0.5 * (fb_damp_l * fb_damp_l + fb_damp_r * fb_damp_r);
        self.telemetry.feedback_energy =
            flush_denormal(0.99 * self.telemetry.feedback_energy + 0.01 * fb_sq);
        if sat_l || sat_r {
            self.telemetry.saturation_engaged_frames =
                self.telemetry.saturation_engaged_frames.saturating_add(1);
        }
        self.telemetry.processed_frames = self.telemetry.processed_frames.saturating_add(1);

        StereoFrame {
            left: out_l,
            right: out_r,
        }
    }

    pub fn process_stereo_buffers(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DelayDiffusionError> {
        if left.len() != right.len() {
            return Err(DelayDiffusionError::InvalidChannelBufferLength);
        }
        for idx in 0..left.len() {
            let out = self.process_frame(StereoFrame::new(left[idx], right[idx]));
            left[idx] = out.left;
            right[idx] = out.right;
        }
        Ok(())
    }

    pub fn process_interleaved(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<(), DelayDiffusionError> {
        if (interleaved.len() & 1) != 0 {
            return Err(DelayDiffusionError::InvalidInterleavedBufferLength);
        }
        let mut idx = 0;
        while idx < interleaved.len() {
            let out = self.process_frame(StereoFrame::new(interleaved[idx], interleaved[idx + 1]));
            interleaved[idx] = out.left;
            interleaved[idx + 1] = out.right;
            idx += 2;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
