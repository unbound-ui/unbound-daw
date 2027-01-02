#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI_F64: f64 = 3.14159265358979323846;
const TWO_PI_F64: f64 = 6.28318530717958647692;
const HALF_PI_F64: f64 = 1.57079632679489661923;
const LN2_F64: f64 = 0.69314718055994530942;
const INV_LN2_F64: f64 = 1.44269504088896340736;
const INV_LN10_F64: f64 = 0.43429448190325182765;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_LFO_RATE_HZ: f32 = 0.05;
const MAX_LFO_RATE_HZ: f32 = 12.0;
const MIN_BASE_DELAY_MS: f32 = 1.5;
const MAX_BASE_DELAY_MS: f32 = 25.0;
const MAX_MOD_SWING_MS: f32 = 10.0;
const MIN_EFFECTIVE_DELAY_MS: f32 = 0.5;
const MAX_FEEDBACK_ABS: f32 = 0.85;
const MIN_FILTER_CUTOFF_HZ: f32 = 400.0;
const MIN_NOTCH_Q: f32 = 1.0;
const MAX_NOTCH_Q: f32 = 24.0;
const MAX_CLOCK_BLEED: f32 = 0.05;
const MIN_OUTPUT_TRIM_DB: f32 = -24.0;
const MAX_OUTPUT_TRIM_DB: f32 = 12.0;
const MAX_STEREO_WIDTH: f32 = 2.0;

const DELAY_BUFFER_LEN: usize = 16_384;
const DELAY_BUFFER_MASK: usize = DELAY_BUFFER_LEN - 1;
const MIN_EPSILON_F64: f64 = 1.0e-12;
const DENORMAL_FLOOR_F64: f64 = 1.0e-20;
const DEFAULT_PRNG_SEED_L: u32 = 0x4242_4401;
const DEFAULT_PRNG_SEED_R: u32 = 0x4242_4497;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BbdChipModel {
    Mn3007,
    Mn3005,
    Mn3207,
    Sad1024,
}

impl BbdChipModel {
    pub fn stage_count(self) -> u32 {
        match self {
            Self::Mn3007 => 1024,
            Self::Mn3005 => 4096,
            Self::Mn3207 => 1024,
            Self::Sad1024 => 512,
        }
    }

    pub fn nominal_bandwidth_hz(self) -> f32 {
        match self {
            Self::Mn3007 => 9_200.0,
            Self::Mn3005 => 6_800.0,
            Self::Mn3207 => 8_400.0,
            Self::Sad1024 => 7_500.0,
        }
    }

    pub fn charge_transfer_loss(self) -> f32 {
        match self {
            Self::Mn3007 => 0.14,
            Self::Mn3005 => 0.24,
            Self::Mn3207 => 0.18,
            Self::Sad1024 => 0.22,
        }
    }

    pub fn saturation_drive(self) -> f32 {
        match self {
            Self::Mn3007 => 1.15,
            Self::Mn3005 => 1.25,
            Self::Mn3207 => 1.45,
            Self::Sad1024 => 1.60,
        }
    }

    pub fn clock_noise_floor_db(self) -> f32 {
        match self {
            Self::Mn3007 => -68.0,
            Self::Mn3005 => -64.0,
            Self::Mn3207 => -62.0,
            Self::Sad1024 => -58.0,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mn3007 => "MN3007 经典 1024 级桶链芯片",
            Self::Mn3005 => "MN3005 长延迟 4096 级桶链芯片",
            Self::Mn3207 => "MN3207 低压 1024 级桶链芯片",
            Self::Sad1024 => "SAD1024 复古双 512 级桶链芯片",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BbdChorusMode {
    ClassicStereo,
    DimensionWide,
    DualDetune,
    VibratoWet,
}

impl BbdChorusMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicStereo => "经典反相立体声合唱",
            Self::DimensionWide => "宽声场交叉反馈维度合唱",
            Self::DualDetune => "双速率微失谐模拟合唱",
            Self::VibratoWet => "纯湿声模拟桶链颤音",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BbdChorusError {
    InvalidSampleRate,
    InvalidLfoRate,
    InvalidDepth,
    InvalidDelayRange,
    InvalidFeedback,
    InvalidFilterCutoff,
    InvalidNotchQ,
    InvalidClockBleed,
    InvalidMixOrWidth,
    InvalidOutputTrim,
    BufferLengthMismatch,
}

impl BbdChorusError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidLfoRate => "低频振荡器调制速率无效，必须在 0.05 Hz 至 12.0 Hz 之间",
            Self::InvalidDepth => "调制深度、压扩强度或模拟驱动参数无效，必须在 0.0 至 1.0 之间",
            Self::InvalidDelayRange => {
                "基准延迟与摆幅配置无效，延迟下限不得低于 0.5 毫秒且不得超过缓冲区上限"
            }
            Self::InvalidFeedback => "桶链反馈系数无效，必须在 -0.85 至 0.85 之间",
            Self::InvalidFilterCutoff => {
                "抗混叠或重建低通滤波截止频率无效，必须介于 400 Hz 与奈奎斯特安全上限之间"
            }
            Self::InvalidNotchQ => "时钟陷波滤波器品质因数 Q 无效，必须在 1.0 至 24.0 之间",
            Self::InvalidClockBleed => "时钟泄漏噪声强度无效，必须在 0.0 至 0.05 之间",
            Self::InvalidMixOrWidth => "干湿比、相位差或立体声宽度参数超出合法范围",
            Self::InvalidOutputTrim => "输出增益微调无效，必须在 -24.0 dB 至 12.0 dB 之间",
            Self::BufferLengthMismatch => "左右声道音频缓冲区长度不一致，无法执行块处理",
        }
    }
}

impl fmt::Display for BbdChorusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BbdChorusConfig {
    pub sample_rate_hz: f32,
    pub chip_model: BbdChipModel,
    pub mode: BbdChorusMode,
    pub lfo_rate_hz: f32,
    pub lfo_depth: f32,
    pub base_delay_ms: f32,
    pub modulation_swing_ms: f32,
    pub stereo_phase_deg: f32,
    pub feedback: f32,
    pub compander_amount: f32,
    pub anti_alias_cutoff_hz: f32,
    pub reconstruction_cutoff_hz: f32,
    pub clock_bleed_level: f32,
    pub clock_notch_enable: bool,
    pub clock_notch_q: f32,
    pub analog_drive: f32,
    pub dry_wet_mix: f32,
    pub stereo_width: f32,
    pub output_trim_db: f32,
}

impl BbdChorusConfig {
    pub fn default_juno_warm(sample_rate_hz: f32) -> Self {
        let nyquist_cap = clamp_f32(sample_rate_hz * 0.42, MIN_FILTER_CUTOFF_HZ, 10_500.0);
        Self {
            sample_rate_hz,
            chip_model: BbdChipModel::Mn3007,
            mode: BbdChorusMode::ClassicStereo,
            lfo_rate_hz: 0.65,
            lfo_depth: 0.72,
            base_delay_ms: 6.5,
            modulation_swing_ms: 2.8,
            stereo_phase_deg: 180.0,
            feedback: 0.12,
            compander_amount: 0.85,
            anti_alias_cutoff_hz: clamp_f32(9_200.0, MIN_FILTER_CUTOFF_HZ, nyquist_cap),
            reconstruction_cutoff_hz: clamp_f32(8_600.0, MIN_FILTER_CUTOFF_HZ, nyquist_cap),
            clock_bleed_level: 0.0015,
            clock_notch_enable: true,
            clock_notch_q: 8.0,
            analog_drive: 0.25,
            dry_wet_mix: 0.50,
            stereo_width: 1.15,
            output_trim_db: 0.0,
        }
    }

    pub fn dimension_studio(sample_rate_hz: f32) -> Self {
        let nyquist_cap = clamp_f32(sample_rate_hz * 0.42, MIN_FILTER_CUTOFF_HZ, 11_000.0);
        Self {
            sample_rate_hz,
            chip_model: BbdChipModel::Mn3005,
            mode: BbdChorusMode::DimensionWide,
            lfo_rate_hz: 0.42,
            lfo_depth: 0.60,
            base_delay_ms: 9.0,
            modulation_swing_ms: 2.4,
            stereo_phase_deg: 180.0,
            feedback: -0.18,
            compander_amount: 0.92,
            anti_alias_cutoff_hz: clamp_f32(7_800.0, MIN_FILTER_CUTOFF_HZ, nyquist_cap),
            reconstruction_cutoff_hz: clamp_f32(7_200.0, MIN_FILTER_CUTOFF_HZ, nyquist_cap),
            clock_bleed_level: 0.0010,
            clock_notch_enable: true,
            clock_notch_q: 10.0,
            analog_drive: 0.18,
            dry_wet_mix: 0.45,
            stereo_width: 1.35,
            output_trim_db: 0.0,
        }
    }

    pub fn vintage_vibrato(sample_rate_hz: f32) -> Self {
        let nyquist_cap = clamp_f32(sample_rate_hz * 0.42, MIN_FILTER_CUTOFF_HZ, 9_500.0);
        Self {
            sample_rate_hz,
            chip_model: BbdChipModel::Sad1024,
            mode: BbdChorusMode::VibratoWet,
            lfo_rate_hz: 4.5,
            lfo_depth: 0.80,
            base_delay_ms: 5.5,
            modulation_swing_ms: 2.2,
            stereo_phase_deg: 90.0,
            feedback: 0.0,
            compander_amount: 0.70,
            anti_alias_cutoff_hz: clamp_f32(7_600.0, MIN_FILTER_CUTOFF_HZ, nyquist_cap),
            reconstruction_cutoff_hz: clamp_f32(7_000.0, MIN_FILTER_CUTOFF_HZ, nyquist_cap),
            clock_bleed_level: 0.0020,
            clock_notch_enable: true,
            clock_notch_q: 6.5,
            analog_drive: 0.35,
            dry_wet_mix: 1.0,
            stereo_width: 1.0,
            output_trim_db: 0.0,
        }
    }

    pub fn validate(&self) -> Result<(), BbdChorusError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BbdChorusError::InvalidSampleRate);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(BbdChorusError::InvalidLfoRate);
        }
        if !self.lfo_depth.is_finite()
            || self.lfo_depth < 0.0
            || self.lfo_depth > 1.0
            || !self.compander_amount.is_finite()
            || self.compander_amount < 0.0
            || self.compander_amount > 1.0
            || !self.analog_drive.is_finite()
            || self.analog_drive < 0.0
            || self.analog_drive > 1.0
        {
            return Err(BbdChorusError::InvalidDepth);
        }
        if !self.base_delay_ms.is_finite()
            || !self.modulation_swing_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
            || self.modulation_swing_ms < 0.0
            || self.modulation_swing_ms > MAX_MOD_SWING_MS
            || (self.base_delay_ms - self.modulation_swing_ms) < MIN_EFFECTIVE_DELAY_MS
        {
            return Err(BbdChorusError::InvalidDelayRange);
        }
        let max_delay_samples = ((self.base_delay_ms + self.modulation_swing_ms) as f64)
            * 0.001
            * (self.sample_rate_hz as f64);
        if max_delay_samples >= (DELAY_BUFFER_LEN - 8) as f64 {
            return Err(BbdChorusError::InvalidDelayRange);
        }
        if !self.feedback.is_finite()
            || self.feedback < -MAX_FEEDBACK_ABS
            || self.feedback > MAX_FEEDBACK_ABS
        {
            return Err(BbdChorusError::InvalidFeedback);
        }
        let nyquist_limit = self.sample_rate_hz * 0.45;
        if !self.anti_alias_cutoff_hz.is_finite()
            || !self.reconstruction_cutoff_hz.is_finite()
            || self.anti_alias_cutoff_hz < MIN_FILTER_CUTOFF_HZ
            || self.anti_alias_cutoff_hz > nyquist_limit
            || self.reconstruction_cutoff_hz < MIN_FILTER_CUTOFF_HZ
            || self.reconstruction_cutoff_hz > nyquist_limit
        {
            return Err(BbdChorusError::InvalidFilterCutoff);
        }
        if !self.clock_notch_q.is_finite()
            || self.clock_notch_q < MIN_NOTCH_Q
            || self.clock_notch_q > MAX_NOTCH_Q
        {
            return Err(BbdChorusError::InvalidNotchQ);
        }
        if !self.clock_bleed_level.is_finite()
            || self.clock_bleed_level < 0.0
            || self.clock_bleed_level > MAX_CLOCK_BLEED
        {
            return Err(BbdChorusError::InvalidClockBleed);
        }
        if !self.dry_wet_mix.is_finite()
            || self.dry_wet_mix < 0.0
            || self.dry_wet_mix > 1.0
            || !self.stereo_width.is_finite()
            || self.stereo_width < 0.0
            || self.stereo_width > MAX_STEREO_WIDTH
            || !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < 0.0
            || self.stereo_phase_deg > 360.0
        {
            return Err(BbdChorusError::InvalidMixOrWidth);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_OUTPUT_TRIM_DB
            || self.output_trim_db > MAX_OUTPUT_TRIM_DB
        {
            return Err(BbdChorusError::InvalidOutputTrim);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BbdChorusTelemetry {
    pub current_left_delay_ms: f32,
    pub current_right_delay_ms: f32,
    pub current_left_clock_hz: f32,
    pub current_right_clock_hz: f32,
    pub notch_center_hz: f32,
    pub compander_gain_reduction_db: f32,
    pub wet_rms_db: f32,
    pub output_peak_db: f32,
    pub clock_suppression_active: bool,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BbdChorusDiagnostic {
    pub chip_label_zh: &'static str,
    pub mode_label_zh: &'static str,
    pub summary_zh: &'static str,
    pub bypassed: bool,
    pub clock_notch_enabled: bool,
}

#[derive(Clone, Copy, Debug)]
struct BiquadState {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_lowpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64, q: f64) {
        let clamped_fc = clamp_f64(cutoff_hz, 20.0, sample_rate_hz * 0.46);
        let k = tan_approx(PI_F64 * clamped_fc / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k / q + k2);
        self.b0 = k2 * norm;
        self.b1 = 2.0 * self.b0;
        self.b2 = self.b0;
        self.a1 = 2.0 * (k2 - 1.0) * norm;
        self.a2 = (1.0 - k / q + k2) * norm;
    }

    fn set_notch(&mut self, center_hz: f64, sample_rate_hz: f64, q: f64) {
        let clamped_fc = clamp_f64(center_hz, 100.0, sample_rate_hz * 0.46);
        let k = tan_approx(PI_F64 * clamped_fc / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k / q + k2);
        self.b0 = (1.0 + k2) * norm;
        self.b1 = 2.0 * (k2 - 1.0) * norm;
        self.b2 = self.b0;
        self.a1 = self.b1;
        self.a2 = (1.0 - k / q + k2) * norm;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * out + self.z2;
        self.z2 = self.b2 * input - self.a2 * out;
        if abs_f64(self.z1) < DENORMAL_FLOOR_F64 {
            self.z1 = 0.0;
        }
        if abs_f64(self.z2) < DENORMAL_FLOOR_F64 {
            self.z2 = 0.0;
        }
        out
    }
}

#[derive(Clone, Copy, Debug)]
struct FourthOrderLowpass {
    stage_a: BiquadState,
    stage_b: BiquadState,
}

impl FourthOrderLowpass {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self {
            stage_a: BiquadState::identity(),
            stage_b: BiquadState::identity(),
        };
        filter.update(cutoff_hz, sample_rate_hz);
        filter
    }

    fn update(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        self.stage_a
            .set_lowpass(cutoff_hz, sample_rate_hz, 0.5411961);
        self.stage_b
            .set_lowpass(cutoff_hz, sample_rate_hz, 1.3065630);
    }

    fn reset(&mut self) {
        self.stage_a.reset();
        self.stage_b.reset();
    }

    fn process(&mut self, input: f64) -> f64 {
        let mid = self.stage_a.process(input);
        self.stage_b.process(mid)
    }
}

#[derive(Clone, Copy, Debug)]
struct AnalogCompanderChannel {
    compress_env: f64,
    expand_env: f64,
    attack_coeff: f64,
    release_coeff: f64,
    last_gain_reduction_db: f64,
}

impl AnalogCompanderChannel {
    fn new(sample_rate_hz: f64) -> Self {
        let mut ch = Self {
            compress_env: 0.0,
            expand_env: 0.0,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            last_gain_reduction_db: 0.0,
        };
        ch.update_sample_rate(sample_rate_hz);
        ch
    }

    fn update_sample_rate(&mut self, sample_rate_hz: f64) {
        self.attack_coeff = exp_approx(-1.0 / (0.004 * sample_rate_hz));
        self.release_coeff = exp_approx(-1.0 / (0.045 * sample_rate_hz));
    }

    fn reset(&mut self) {
        self.compress_env = 0.0;
        self.expand_env = 0.0;
        self.last_gain_reduction_db = 0.0;
    }

    fn compress(&mut self, input: f64, amount: f64) -> f64 {
        let level = abs_f64(input);
        let coeff = if level > self.compress_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.compress_env = coeff * self.compress_env + (1.0 - coeff) * level;
        let ref_env = self.compress_env + 0.0025;
        let target_gain = clamp_f64(1.0 / sqrt_approx(ref_env), 0.35, 4.0);
        let gain = 1.0 + amount * (target_gain - 1.0);
        self.last_gain_reduction_db = 20.0 * log10_approx(clamp_f64(gain, 0.01, 10.0));
        input * gain
    }

    fn expand(&mut self, input: f64, amount: f64) -> f64 {
        let level = abs_f64(input);
        let coeff = if level > self.expand_env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.expand_env = coeff * self.expand_env + (1.0 - coeff) * level;
        let gate_env = self.expand_env + 0.0004;
        let target_gain = clamp_f64(sqrt_approx(gate_env) * 0.92, 0.04, 1.45);
        let gain = 1.0 + amount * (target_gain - 1.0);
        input * gain
    }
}

#[derive(Clone, Copy, Debug)]
struct DeterministicRng {
    state: u32,
}

impl DeterministicRng {
    fn new(seed: u32) -> Self {
        Self {
            state: if seed == 0 { 0x1357_9BDF } else { seed },
        }
    }

    fn next_bipolar(&mut self) -> f64 {
        let mut x = self.state;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.state = x;
        let norm = (x as f64) * (1.0 / 4_294_967_295.0);
        norm * 2.0 - 1.0
    }
}

#[derive(Clone, Copy, Debug)]
struct BbdBucketChannel {
    buffer: [f32; DELAY_BUFFER_LEN],
    write_pos: usize,
    pre_filter: FourthOrderLowpass,
    post_filter: FourthOrderLowpass,
    clock_notch: BiquadState,
    compander: AnalogCompanderChannel,
    cti_state: f64,
    feedback_state: f64,
    clock_phase: f64,
    rng: DeterministicRng,
    rng_seed: u32,
    last_delay_ms: f32,
    last_clock_hz: f32,
    last_notch_hz: f32,
}

impl BbdBucketChannel {
    fn new(config: &BbdChorusConfig, seed: u32) -> Self {
        let sr = config.sample_rate_hz as f64;
        let mut ch = Self {
            buffer: [0.0; DELAY_BUFFER_LEN],
            write_pos: 0,
            pre_filter: FourthOrderLowpass::new(config.anti_alias_cutoff_hz as f64, sr),
            post_filter: FourthOrderLowpass::new(config.reconstruction_cutoff_hz as f64, sr),
            clock_notch: BiquadState::identity(),
            compander: AnalogCompanderChannel::new(sr),
            cti_state: 0.0,
            feedback_state: 0.0,
            clock_phase: 0.0,
            rng: DeterministicRng::new(seed),
            rng_seed: seed,
            last_delay_ms: config.base_delay_ms,
            last_clock_hz: 16_000.0,
            last_notch_hz: 16_000.0,
        };
        ch.update_filters(config);
        ch
    }

    fn update_filters(&mut self, config: &BbdChorusConfig) {
        let sr = config.sample_rate_hz as f64;
        let chip_bw = config.chip_model.nominal_bandwidth_hz() as f64;
        let aa_fc = min_f64(config.anti_alias_cutoff_hz as f64, chip_bw * 1.15);
        let rec_fc = min_f64(config.reconstruction_cutoff_hz as f64, chip_bw);
        self.pre_filter.update(aa_fc, sr);
        self.post_filter.update(rec_fc, sr);
        self.compander.update_sample_rate(sr);
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.pre_filter.reset();
        self.post_filter.reset();
        self.clock_notch.reset();
        self.compander.reset();
        self.cti_state = 0.0;
        self.feedback_state = 0.0;
        self.clock_phase = 0.0;
        self.rng = DeterministicRng::new(self.rng_seed);
    }

    fn read_hermite(&self, delay_samples: f64) -> f64 {
        let clamped_delay = clamp_f64(delay_samples, 1.0, (DELAY_BUFFER_LEN - 4) as f64);
        let delay_int = clamped_delay as usize;
        let frac = clamped_delay - (delay_int as f64);

        let idx0 = self.write_pos.wrapping_sub(delay_int) & DELAY_BUFFER_MASK;
        let idx_m1 = idx0.wrapping_add(1) & DELAY_BUFFER_MASK;
        let idx1 = idx0.wrapping_sub(1) & DELAY_BUFFER_MASK;
        let idx2 = idx0.wrapping_sub(2) & DELAY_BUFFER_MASK;

        let y_m1 = self.buffer[idx_m1] as f64;
        let y0 = self.buffer[idx0] as f64;
        let y1 = self.buffer[idx1] as f64;
        let y2 = self.buffer[idx2] as f64;

        let c0 = y0;
        let c1 = 0.5 * (y1 - y_m1);
        let c2 = y_m1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
        let c3 = 0.5 * (y2 - y_m1) + 1.5 * (y0 - y1);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }

    fn process_sample(
        &mut self,
        input: f64,
        cross_feedback_in: f64,
        delay_ms: f64,
        config: &BbdChorusConfig,
    ) -> f64 {
        let sr = config.sample_rate_hz as f64;
        let comp_amount = config.compander_amount as f64;
        let compressed = self.compander.compress(input, comp_amount);
        let band_limited = self.pre_filter.process(compressed);

        let fb_coeff = config.feedback as f64;
        let combined = band_limited + fb_coeff * self.feedback_state + cross_feedback_in;

        let drive =
            1.0 + (config.analog_drive as f64) * (config.chip_model.saturation_drive() as f64);
        let saturated = tanh_approx(combined * drive) / tanh_approx(drive);

        self.buffer[self.write_pos] = sanitize_f32(saturated as f32);

        let delay_samples = delay_ms * 0.001 * sr;
        let delayed = self.read_hermite(delay_samples);

        let stages = config.chip_model.stage_count() as f64;
        let raw_clock_hz = stages / (2.0 * max_f64(delay_ms * 0.001, 0.0005));
        let aliased_clock_hz = fold_clock_below_nyquist(raw_clock_hz, sr);

        let cti_base = config.chip_model.charge_transfer_loss() as f64;
        let slow_clock_factor = clamp_f64(delay_ms / 20.0, 0.05, 1.0);
        let cti_coeff = clamp_f64(cti_base * (0.35 + 0.65 * slow_clock_factor), 0.01, 0.65);
        self.cti_state = (1.0 - cti_coeff) * delayed + cti_coeff * self.cti_state;

        self.clock_phase += TWO_PI_F64 * aliased_clock_hz / sr;
        if self.clock_phase >= TWO_PI_F64 {
            self.clock_phase -= TWO_PI_F64;
        }
        let bleed_level = config.clock_bleed_level as f64;
        let clock_tone = sin_approx(self.clock_phase);
        let thermal_floor = db_to_linear(config.chip_model.clock_noise_floor_db() as f64);
        let thermal_noise = self.rng.next_bipolar() * thermal_floor * (0.25 + bleed_level * 12.0);
        let bbd_raw = self.cti_state + clock_tone * bleed_level + thermal_noise;

        let notched = if config.clock_notch_enable {
            let notch_hz = clamp_f64(aliased_clock_hz, 200.0, sr * 0.45);
            self.clock_notch
                .set_notch(notch_hz, sr, config.clock_notch_q as f64);
            self.last_notch_hz = notch_hz as f32;
            self.clock_notch.process(bbd_raw)
        } else {
            self.last_notch_hz = clamp_f64(aliased_clock_hz, 200.0, sr * 0.45) as f32;
            bbd_raw
        };

        let reconstructed = self.post_filter.process(notched);
        let expanded = self.compander.expand(reconstructed, comp_amount);

        self.feedback_state = clamp_f64(reconstructed, -1.5, 1.5);
        self.write_pos = (self.write_pos + 1) & DELAY_BUFFER_MASK;
        self.last_delay_ms = delay_ms as f32;
        self.last_clock_hz = raw_clock_hz as f32;

        expanded
    }
}

pub struct BbdAnalogChorusProcessor {
    config: BbdChorusConfig,
    bypassed: bool,
    lfo_phase_primary: f64,
    lfo_phase_secondary: f64,
    left_channel: BbdBucketChannel,
    right_channel: BbdBucketChannel,
    output_trim_linear: f64,
    wet_energy_acc: f64,
    peak_linear: f64,
    processed_frames: u64,
}

impl BbdAnalogChorusProcessor {
    pub fn new(config: BbdChorusConfig) -> Result<Self, BbdChorusError> {
        config.validate()?;
        let left_channel = BbdBucketChannel::new(&config, DEFAULT_PRNG_SEED_L);
        let right_channel = BbdBucketChannel::new(&config, DEFAULT_PRNG_SEED_R);
        let output_trim_linear = db_to_linear(config.output_trim_db as f64);
        Ok(Self {
            config,
            bypassed: false,
            lfo_phase_primary: 0.0,
            lfo_phase_secondary: 0.25,
            left_channel,
            right_channel,
            output_trim_linear,
            wet_energy_acc: 0.0,
            peak_linear: 0.0,
            processed_frames: 0,
        })
    }

    pub fn set_config(&mut self, config: BbdChorusConfig) -> Result<(), BbdChorusError> {
        config.validate()?;
        self.config = config;
        self.left_channel.update_filters(&self.config);
        self.right_channel.update_filters(&self.config);
        self.output_trim_linear = db_to_linear(self.config.output_trim_db as f64);
        Ok(())
    }

    pub fn config(&self) -> &BbdChorusConfig {
        &self.config
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn reset(&mut self) {
        self.lfo_phase_primary = 0.0;
        self.lfo_phase_secondary = 0.25;
        self.left_channel.reset();
        self.right_channel.reset();
        self.wet_energy_acc = 0.0;
        self.peak_linear = 0.0;
        self.processed_frames = 0;
    }

    pub fn process_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left) as f64;
        let dry_r = sanitize_f32(right) as f64;

        if self.bypassed {
            self.processed_frames = self.processed_frames.saturating_add(1);
            let peak = max_f64(abs_f64(dry_l), abs_f64(dry_r));
            if peak > self.peak_linear {
                self.peak_linear = peak;
            }
            return (dry_l as f32, dry_r as f32);
        }

        let sr = self.config.sample_rate_hz as f64;
        let phase_inc = (self.config.lfo_rate_hz as f64) / sr;
        let stereo_offset = (self.config.stereo_phase_deg as f64) / 360.0;

        let (mod_l, mod_r) = match self.config.mode {
            BbdChorusMode::ClassicStereo | BbdChorusMode::VibratoWet => {
                let l = analog_soft_triangle(self.lfo_phase_primary);
                let r = analog_soft_triangle(wrap_unit(self.lfo_phase_primary + stereo_offset));
                (l, r)
            }
            BbdChorusMode::DimensionWide => {
                let l1 = analog_soft_triangle(self.lfo_phase_primary);
                let l2 = sin_approx(TWO_PI_F64 * self.lfo_phase_secondary);
                let r1 = analog_soft_triangle(wrap_unit(self.lfo_phase_primary + 0.5));
                let r2 = sin_approx(TWO_PI_F64 * wrap_unit(self.lfo_phase_secondary + 0.5));
                (0.72 * l1 + 0.28 * l2, 0.72 * r1 + 0.28 * r2)
            }
            BbdChorusMode::DualDetune => {
                let l = 0.65 * analog_soft_triangle(self.lfo_phase_primary)
                    + 0.35 * sin_approx(TWO_PI_F64 * self.lfo_phase_secondary);
                let r = 0.65
                    * analog_soft_triangle(wrap_unit(self.lfo_phase_primary + stereo_offset))
                    + 0.35
                        * sin_approx(
                            TWO_PI_F64 * wrap_unit(self.lfo_phase_secondary + stereo_offset * 0.75),
                        );
                (l, r)
            }
        };

        self.lfo_phase_primary = wrap_unit(self.lfo_phase_primary + phase_inc);
        let secondary_ratio = match self.config.mode {
            BbdChorusMode::DimensionWide => 0.37,
            BbdChorusMode::DualDetune => 1.618,
            _ => 0.5,
        };
        self.lfo_phase_secondary =
            wrap_unit(self.lfo_phase_secondary + phase_inc * secondary_ratio);

        let depth = self.config.lfo_depth as f64;
        let base_ms = self.config.base_delay_ms as f64;
        let swing_ms = (self.config.modulation_swing_ms as f64) * depth;

        let delay_l_ms = max_f64(base_ms + swing_ms * mod_l, MIN_EFFECTIVE_DELAY_MS as f64);
        let delay_r_ms = max_f64(base_ms + swing_ms * mod_r, MIN_EFFECTIVE_DELAY_MS as f64);

        let cross_gain = if self.config.mode == BbdChorusMode::DimensionWide {
            0.16 * (self.config.feedback as f64)
        } else {
            0.0
        };
        let cross_to_l = cross_gain * self.right_channel.feedback_state;
        let cross_to_r = -cross_gain * self.left_channel.feedback_state;

        let wet_l = self
            .left_channel
            .process_sample(dry_l, cross_to_l, delay_l_ms, &self.config);
        let wet_r = self
            .right_channel
            .process_sample(dry_r, cross_to_r, delay_r_ms, &self.config);

        let mid = 0.5 * (wet_l + wet_r);
        let side = 0.5 * (wet_l - wet_r) * (self.config.stereo_width as f64);
        let wide_wet_l = mid + side;
        let wide_wet_r = mid - side;

        let mix = if self.config.mode == BbdChorusMode::VibratoWet {
            1.0
        } else {
            self.config.dry_wet_mix as f64
        };
        let dry_gain = cos_approx(mix * HALF_PI_F64);
        let wet_gain = sin_approx(mix * HALF_PI_F64);

        let out_l = (dry_l * dry_gain + wide_wet_l * wet_gain) * self.output_trim_linear;
        let out_r = (dry_r * dry_gain + wide_wet_r * wet_gain) * self.output_trim_linear;

        let wet_sq = 0.5 * (wide_wet_l * wide_wet_l + wide_wet_r * wide_wet_r);
        self.wet_energy_acc = 0.995 * self.wet_energy_acc + 0.005 * wet_sq;

        let out_peak = max_f64(abs_f64(out_l), abs_f64(out_r));
        self.peak_linear = max_f64(self.peak_linear * 0.9992, out_peak);
        self.processed_frames = self.processed_frames.saturating_add(1);

        (sanitize_f32(out_l as f32), sanitize_f32(out_r as f32))
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BbdChorusError> {
        if left.len() != right.len() {
            return Err(BbdChorusError::BufferLengthMismatch);
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> BbdChorusTelemetry {
        let wet_rms = sqrt_approx(max_f64(self.wet_energy_acc, MIN_EPSILON_F64));
        let wet_rms_db = linear_to_db(wet_rms) as f32;
        let output_peak_db = linear_to_db(max_f64(self.peak_linear, MIN_EPSILON_F64)) as f32;
        let avg_gr_db = 0.5
            * (self.left_channel.compander.last_gain_reduction_db
                + self.right_channel.compander.last_gain_reduction_db);
        let avg_notch_hz =
            0.5 * (self.left_channel.last_notch_hz + self.right_channel.last_notch_hz);
        BbdChorusTelemetry {
            current_left_delay_ms: self.left_channel.last_delay_ms,
            current_right_delay_ms: self.right_channel.last_delay_ms,
            current_left_clock_hz: self.left_channel.last_clock_hz,
            current_right_clock_hz: self.right_channel.last_clock_hz,
            notch_center_hz: avg_notch_hz,
            compander_gain_reduction_db: avg_gr_db as f32,
            wet_rms_db,
            output_peak_db,
            clock_suppression_active: self.config.clock_notch_enable && !self.bypassed,
            processed_frames: self.processed_frames,
        }
    }

    pub fn diagnostic(&self) -> BbdChorusDiagnostic {
        let summary_zh = if self.bypassed {
            "桶链延迟线处于旁通直通模式，干声信号未经调制与滤波"
        } else if self.config.clock_notch_enable {
            "桶链延迟线运行正常，自适应时钟陷波与重建低通滤波已启用"
        } else {
            "桶链延迟线运行正常，仅启用四阶重建低通滤波抑制时钟噪声"
        };
        BbdChorusDiagnostic {
            chip_label_zh: self.config.chip_model.label_zh(),
            mode_label_zh: self.config.mode.label_zh(),
            summary_zh,
            bypassed: self.bypassed,
            clock_notch_enabled: self.config.clock_notch_enable,
        }
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if x.is_finite() {
        clamp_f32(x, -16.0, 16.0)
    } else {
        0.0
    }
}

fn clamp_f32(x: f32, min_val: f32, max_val: f32) -> f32 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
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

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

fn wrap_unit(x: f64) -> f64 {
    let mut v = x;
    while v >= 1.0 {
        v -= 1.0;
    }
    while v < 0.0 {
        v += 1.0;
    }
    v
}

fn analog_soft_triangle(phase_unit: f64) -> f64 {
    let p = wrap_unit(phase_unit);
    let tri = if p < 0.25 {
        4.0 * p
    } else if p < 0.75 {
        2.0 - 4.0 * p
    } else {
        4.0 * p - 4.0
    };
    let sine = sin_approx(TWO_PI_F64 * p);
    0.72 * tri + 0.28 * sine
}

fn fold_clock_below_nyquist(clock_hz: f64, sample_rate_hz: f64) -> f64 {
    let nyquist = sample_rate_hz * 0.5;
    let mut f = abs_f64(clock_hz);
    let cycles = (f / sample_rate_hz) as u64;
    f -= (cycles as f64) * sample_rate_hz;
    if f > nyquist {
        f = sample_rate_hz - f;
    }
    clamp_f64(f, 200.0, sample_rate_hz * 0.45)
}

fn sin_approx(x: f64) -> f64 {
    let mut v = x;
    let turns = (v / TWO_PI_F64) as i64;
    v -= (turns as f64) * TWO_PI_F64;
    if v > PI_F64 {
        v -= TWO_PI_F64;
    } else if v < -PI_F64 {
        v += TWO_PI_F64;
    }
    if v > HALF_PI_F64 {
        v = PI_F64 - v;
    } else if v < -HALF_PI_F64 {
        v = -PI_F64 - v;
    }
    let x2 = v * v;
    let x3 = v * x2;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let x11 = x9 * x2;
    v - x3 * (1.0 / 6.0) + x5 * (1.0 / 120.0) - x7 * (1.0 / 5_040.0) + x9 * (1.0 / 362_880.0)
        - x11 * (1.0 / 39_916_800.0)
}

fn cos_approx(x: f64) -> f64 {
    sin_approx(x + HALF_PI_F64)
}

fn tan_approx(x: f64) -> f64 {
    let c = cos_approx(x);
    let safe_c = if abs_f64(c) < 1.0e-9 {
        if c < 0.0 { -1.0e-9 } else { 1.0e-9 }
    } else {
        c
    };
    sin_approx(x) / safe_c
}

fn exp_approx(x: f64) -> f64 {
    let clamped = clamp_f64(x, -40.0, 40.0);
    let scaled = clamped * INV_LN2_F64;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let poly = 1.0
        + r
        + r2 * 0.5
        + r3 * (1.0 / 6.0)
        + r4 * (1.0 / 24.0)
        + r5 * (1.0 / 120.0)
        + r6 * (1.0 / 720.0);
    let exp_bits = ((k + 1023) as u64) << 52;
    let pow2 = f64::from_bits(exp_bits);
    poly * pow2
}

fn ln_approx(x: f64) -> f64 {
    let safe_x = max_f64(x, MIN_EPSILON_F64);
    let bits = safe_x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7FF) as i32 - 1023;
    let mantissa_bits = (bits & 0x000F_FFFF_FFFF_FFFF) | (1023_u64 << 52);
    let m = f64::from_bits(mantissa_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let series =
        y * (2.0 + y2 * (2.0 / 3.0 + y2 * (2.0 / 5.0 + y2 * (2.0 / 7.0 + y2 * (2.0 / 9.0)))));
    (exp_raw as f64) * LN2_F64 + series
}

fn log10_approx(x: f64) -> f64 {
    ln_approx(x) * INV_LN10_F64
}

fn sqrt_approx(x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + (1023_u64 << 51);
    let mut g = f64::from_bits(guess_bits);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g = 0.5 * (g + x / g);
    g
}

fn tanh_approx(x: f64) -> f64 {
    if x > 10.0 {
        return 1.0;
    }
    if x < -10.0 {
        return -1.0;
    }
    let e2x = exp_approx(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn db_to_linear(db: f64) -> f64 {
    exp_approx(db * (1.0 / 20.0) * 2.302585092994046)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * log10_approx(max_f64(linear, MIN_EPSILON_F64))
}

#[cfg(test)]
mod tests;
