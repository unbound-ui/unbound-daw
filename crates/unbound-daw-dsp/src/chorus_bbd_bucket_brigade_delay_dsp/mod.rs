#[cfg(test)]
mod tests;

const PI_F64: f64 = core::f64::consts::PI;
const TAU_F64: f64 = core::f64::consts::TAU;
const FRAC_PI_2_F64: f64 = core::f64::consts::FRAC_PI_2;
const LN2_F64: f64 = core::f64::consts::LN_2;
const INV_LN2_F64: f64 = core::f64::consts::LOG2_E;
const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_STAGES: usize = 64;
const MAX_STAGES: usize = 4096;
const MIN_BASE_DELAY_MS: f32 = 0.5;
const MAX_BASE_DELAY_MS: f32 = 25.0;
const MIN_MOD_DEPTH_MS: f32 = 0.0;
const MAX_MOD_DEPTH_MS: f32 = 10.0;
const MIN_LFO_RATE_HZ: f32 = 0.05;
const MAX_LFO_RATE_HZ: f32 = 10.0;
const MIN_STEREO_PHASE_DEG: f32 = 0.0;
const MAX_STEREO_PHASE_DEG: f32 = 180.0;
const MAX_ABS_FEEDBACK: f32 = 0.85;
const MIN_FILTER_HZ: f32 = 1_000.0;
const MAX_FILTER_HZ: f32 = 20_000.0;
const MAX_DRIVE: f32 = 3.0;
const MAX_OUTPUT_GAIN: f32 = 2.0;
const MAX_BLOCK_LEN: usize = 16_384;
const DELAY_LINE_CAPACITY: usize = 2_048;
const DELAY_LINE_MASK: usize = DELAY_LINE_CAPACITY - 1;
const SUBNORMAL_THRESHOLD_F32: f32 = 1.0e-20;
const SUBNORMAL_THRESHOLD_F64: f64 = 1.0e-30;
const BUTTERWORTH_Q_STAGE1: f64 = 0.541_196_100_146_197;
const BUTTERWORTH_Q_STAGE2: f64 = 1.306_562_964_876_376_6;
const FNV1A_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdBucketChorusError {
    InvalidSampleRate,
    InvalidStages,
    InvalidBaseDelayMs,
    InvalidModDepthMs,
    InvalidLfoRateHz,
    InvalidStereoPhaseDeg,
    InvalidFeedback,
    InvalidAntiAliasHz,
    InvalidReconstructHz,
    InvalidSaturationDrive,
    InvalidMix,
    InvalidOutputGain,
    BufferLengthMismatch,
    BufferTooLarge,
}

impl BbdBucketChorusError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须是 8000 至 384000 Hz 之间的有限数值",
            Self::InvalidStages => "BBD 级数必须在 64 至 4096 之间",
            Self::InvalidBaseDelayMs => "基础延迟时间必须是 0.5 至 25.0 ms 之间的有限数值",
            Self::InvalidModDepthMs => "调制深度必须是 0.0 至 10.0 ms 之间的有限数值",
            Self::InvalidLfoRateHz => "低频振荡器速率必须是 0.05 至 10.0 Hz 之间的有限数值",
            Self::InvalidStereoPhaseDeg => "立体声相位差必须是 0.0 至 180.0 度之间的有限数值",
            Self::InvalidFeedback => "反馈系数必须是 -0.85 至 0.85 之间的有限数值",
            Self::InvalidAntiAliasHz => "抗混叠截止频率必须是 1000 至 20000 Hz 之间的有限数值",
            Self::InvalidReconstructHz => "重构低通截止频率必须是 1000 至 20000 Hz 之间的有限数值",
            Self::InvalidSaturationDrive => "模拟饱和驱动必须是 0.0 至 3.0 之间的有限数值",
            Self::InvalidMix => "干湿混合比例必须是 0.0 至 1.0 之间的有限数值",
            Self::InvalidOutputGain => "输出增益必须是 0.0 至 2.0 之间的有限数值",
            Self::BufferLengthMismatch => "左右声道缓冲区长度必须一致",
            Self::BufferTooLarge => "单次处理块长度超过最大允许值 16384",
        }
    }
}

impl core::fmt::Display for BbdBucketChorusError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl core::error::Error for BbdBucketChorusError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChipProfile {
    Mn3007Classic,
    Mn3207Compact,
    Mn3005Deep,
    Custom,
}

impl BbdChipProfile {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mn3007Classic => "MN3007 经典双时钟芯片",
            Self::Mn3207Compact => "MN3207 低压紧凑芯片",
            Self::Mn3005Deep => "MN3005 长延迟双倍芯片",
            Self::Custom => "自定义桶链级数",
        }
    }

    pub fn default_stages(self) -> usize {
        match self {
            Self::Mn3007Classic => 1024,
            Self::Mn3207Compact => 1024,
            Self::Mn3005Deep => 2048,
            Self::Custom => 1024,
        }
    }

    pub fn saturation_bias(self) -> f32 {
        match self {
            Self::Mn3007Classic => 0.025,
            Self::Mn3207Compact => 0.04,
            Self::Mn3005Deep => 0.03,
            Self::Custom => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdLfoWaveform {
    Triangle,
    Sine,
    RoundedTriangle,
}

impl BbdLfoWaveform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Triangle => "三角波",
            Self::Sine => "正弦波",
            Self::RoundedTriangle => "圆角三角波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BbdChorusPreset {
    ClassicStereo,
    WarmEnsemble,
    DeepAnalog,
    SubtleWidth,
    LushVibrato,
}

impl BbdChorusPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ClassicStereo => "经典立体声合唱",
            Self::WarmEnsemble => "温暖弦乐合奏",
            Self::DeepAnalog => "深沉模拟桶链",
            Self::SubtleWidth => "细腻声场拓宽",
            Self::LushVibrato => "丰润模拟颤音",
        }
    }

    pub fn config(self, sample_rate_hz: f32) -> BbdBucketChorusConfig {
        let mut cfg = BbdBucketChorusConfig::default_with_rate(sample_rate_hz);
        match self {
            Self::ClassicStereo => {
                cfg.chip_profile = BbdChipProfile::Mn3007Classic;
                cfg.stages = 1024;
                cfg.base_delay_ms = 6.5;
                cfg.mod_depth_ms = 2.8;
                cfg.lfo_rate_hz = 0.65;
                cfg.lfo_waveform = BbdLfoWaveform::Triangle;
                cfg.stereo_phase_deg = 180.0;
                cfg.feedback = 0.18;
                cfg.anti_alias_hz = 7_500.0;
                cfg.reconstruct_hz = 6_800.0;
                cfg.saturation_drive = 0.35;
                cfg.mix = 0.5;
            }
            Self::WarmEnsemble => {
                cfg.chip_profile = BbdChipProfile::Mn3005Deep;
                cfg.stages = 2048;
                cfg.base_delay_ms = 9.5;
                cfg.mod_depth_ms = 3.6;
                cfg.lfo_rate_hz = 0.42;
                cfg.lfo_waveform = BbdLfoWaveform::RoundedTriangle;
                cfg.stereo_phase_deg = 180.0;
                cfg.feedback = 0.28;
                cfg.anti_alias_hz = 6_200.0;
                cfg.reconstruct_hz = 5_600.0;
                cfg.saturation_drive = 0.55;
                cfg.mix = 0.58;
            }
            Self::DeepAnalog => {
                cfg.chip_profile = BbdChipProfile::Mn3207Compact;
                cfg.stages = 1024;
                cfg.base_delay_ms = 12.0;
                cfg.mod_depth_ms = 5.0;
                cfg.lfo_rate_hz = 0.32;
                cfg.lfo_waveform = BbdLfoWaveform::Sine;
                cfg.stereo_phase_deg = 150.0;
                cfg.feedback = 0.42;
                cfg.anti_alias_hz = 5_400.0;
                cfg.reconstruct_hz = 4_900.0;
                cfg.saturation_drive = 0.85;
                cfg.mix = 0.55;
            }
            Self::SubtleWidth => {
                cfg.chip_profile = BbdChipProfile::Mn3007Classic;
                cfg.stages = 1024;
                cfg.base_delay_ms = 4.2;
                cfg.mod_depth_ms = 1.4;
                cfg.lfo_rate_hz = 0.5;
                cfg.lfo_waveform = BbdLfoWaveform::Sine;
                cfg.stereo_phase_deg = 180.0;
                cfg.feedback = 0.08;
                cfg.anti_alias_hz = 9_600.0;
                cfg.reconstruct_hz = 8_800.0;
                cfg.saturation_drive = 0.18;
                cfg.mix = 0.32;
            }
            Self::LushVibrato => {
                cfg.chip_profile = BbdChipProfile::Mn3007Classic;
                cfg.stages = 1024;
                cfg.base_delay_ms = 5.8;
                cfg.mod_depth_ms = 3.2;
                cfg.lfo_rate_hz = 2.8;
                cfg.lfo_waveform = BbdLfoWaveform::Sine;
                cfg.stereo_phase_deg = 180.0;
                cfg.feedback = 0.0;
                cfg.anti_alias_hz = 7_800.0;
                cfg.reconstruct_hz = 7_000.0;
                cfg.saturation_drive = 0.4;
                cfg.mix = 1.0;
            }
        }
        cfg
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdBucketChorusConfig {
    pub sample_rate_hz: f32,
    pub chip_profile: BbdChipProfile,
    pub stages: usize,
    pub base_delay_ms: f32,
    pub mod_depth_ms: f32,
    pub lfo_rate_hz: f32,
    pub lfo_waveform: BbdLfoWaveform,
    pub stereo_phase_deg: f32,
    pub feedback: f32,
    pub anti_alias_hz: f32,
    pub reconstruct_hz: f32,
    pub saturation_drive: f32,
    pub mix: f32,
    pub output_gain: f32,
    pub bypass: bool,
}

impl Default for BbdBucketChorusConfig {
    fn default() -> Self {
        Self::default_with_rate(48_000.0)
    }
}

impl BbdBucketChorusConfig {
    pub fn default_with_rate(sample_rate_hz: f32) -> Self {
        Self {
            sample_rate_hz,
            chip_profile: BbdChipProfile::Mn3007Classic,
            stages: BbdChipProfile::Mn3007Classic.default_stages(),
            base_delay_ms: 6.5,
            mod_depth_ms: 2.8,
            lfo_rate_hz: 0.65,
            lfo_waveform: BbdLfoWaveform::Triangle,
            stereo_phase_deg: 180.0,
            feedback: 0.18,
            anti_alias_hz: 7_500.0,
            reconstruct_hz: 6_800.0,
            saturation_drive: 0.35,
            mix: 0.5,
            output_gain: 1.0,
            bypass: false,
        }
    }

    pub fn validate(&self) -> Result<(), BbdBucketChorusError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(BbdBucketChorusError::InvalidSampleRate);
        }
        if self.stages < MIN_STAGES || self.stages > MAX_STAGES {
            return Err(BbdBucketChorusError::InvalidStages);
        }
        if !self.base_delay_ms.is_finite()
            || self.base_delay_ms < MIN_BASE_DELAY_MS
            || self.base_delay_ms > MAX_BASE_DELAY_MS
        {
            return Err(BbdBucketChorusError::InvalidBaseDelayMs);
        }
        if !self.mod_depth_ms.is_finite()
            || self.mod_depth_ms < MIN_MOD_DEPTH_MS
            || self.mod_depth_ms > MAX_MOD_DEPTH_MS
        {
            return Err(BbdBucketChorusError::InvalidModDepthMs);
        }
        if !self.lfo_rate_hz.is_finite()
            || self.lfo_rate_hz < MIN_LFO_RATE_HZ
            || self.lfo_rate_hz > MAX_LFO_RATE_HZ
        {
            return Err(BbdBucketChorusError::InvalidLfoRateHz);
        }
        if !self.stereo_phase_deg.is_finite()
            || self.stereo_phase_deg < MIN_STEREO_PHASE_DEG
            || self.stereo_phase_deg > MAX_STEREO_PHASE_DEG
        {
            return Err(BbdBucketChorusError::InvalidStereoPhaseDeg);
        }
        if !self.feedback.is_finite() || abs_f32(self.feedback) > MAX_ABS_FEEDBACK {
            return Err(BbdBucketChorusError::InvalidFeedback);
        }
        if !self.anti_alias_hz.is_finite()
            || self.anti_alias_hz < MIN_FILTER_HZ
            || self.anti_alias_hz > MAX_FILTER_HZ
        {
            return Err(BbdBucketChorusError::InvalidAntiAliasHz);
        }
        if !self.reconstruct_hz.is_finite()
            || self.reconstruct_hz < MIN_FILTER_HZ
            || self.reconstruct_hz > MAX_FILTER_HZ
        {
            return Err(BbdBucketChorusError::InvalidReconstructHz);
        }
        if !self.saturation_drive.is_finite()
            || self.saturation_drive < 0.0
            || self.saturation_drive > MAX_DRIVE
        {
            return Err(BbdBucketChorusError::InvalidSaturationDrive);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(BbdBucketChorusError::InvalidMix);
        }
        if !self.output_gain.is_finite()
            || self.output_gain < 0.0
            || self.output_gain > MAX_OUTPUT_GAIN
        {
            return Err(BbdBucketChorusError::InvalidOutputGain);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BbdChorusTelemetry {
    pub processed_frames: u64,
    pub left_clock_hz: f32,
    pub right_clock_hz: f32,
    pub left_delay_ms: f32,
    pub right_delay_ms: f32,
    pub anti_alias_effective_hz: f32,
    pub reconstruct_effective_hz: f32,
    pub peak_in: f32,
    pub peak_out: f32,
    pub state_digest: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f32,
    coeff: f32,
}

impl OnePoleSmoother {
    fn new(initial: f32, time_ms: f32, sample_rate_hz: f32) -> Self {
        let mut s = Self {
            current: sanitize_f32(initial),
            coeff: 1.0,
        };
        s.update_rate(time_ms, sample_rate_hz);
        s
    }

    fn update_rate(&mut self, time_ms: f32, sample_rate_hz: f32) {
        let tau_sec = (time_ms * 0.001) as f64;
        let sr = sample_rate_hz as f64;
        if tau_sec <= 1.0e-6 || sr <= 1.0 {
            self.coeff = 1.0;
        } else {
            self.coeff = (1.0 - exp_f64(-1.0 / (tau_sec * sr))) as f32;
        }
    }

    fn step(&mut self, target: f32) -> f32 {
        let next = self.current + self.coeff * (sanitize_f32(target) - self.current);
        self.current = sanitize_f32(next);
        self.current
    }

    fn reset(&mut self, value: f32) {
        self.current = sanitize_f32(value);
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleDcBlocker {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleDcBlocker {
    fn new(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut blocker = Self {
            coeff: 0.995,
            prev_in: 0.0,
            prev_out: 0.0,
        };
        blocker.set_cutoff(cutoff_hz, sample_rate_hz);
        blocker
    }

    fn set_cutoff(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let wc = TAU_F64 * clamp_f64(cutoff_hz, 5.0, sample_rate_hz * 0.1) / sample_rate_hz;
        self.coeff = clamp_f64(exp_f64(-wc), 0.9, 0.999_9);
    }

    fn process(&mut self, input: f32) -> f32 {
        let x = sanitize_f64(input as f64);
        let y = sanitize_f64(x - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = x;
        self.prev_out = y;
        sanitize_f32(y as f32)
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }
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
    fn new() -> Self {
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

    fn configure(&mut self, cutoff_hz: f64, q: f64, sample_rate_hz: f64) {
        let max_cut = sample_rate_hz * 0.45;
        let fc = clamp_f64(cutoff_hz, 120.0, max_cut);
        let k = tan_f64(PI_F64 * fc / sample_rate_hz);
        let k2 = k * k;
        let norm = 1.0 / (1.0 + k / q + k2);
        self.b0 = k2 * norm;
        self.b1 = 2.0 * self.b0;
        self.b2 = self.b0;
        self.a1 = 2.0 * (k2 - 1.0) * norm;
        self.a2 = (1.0 - k / q + k2) * norm;
    }

    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_f64(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_f64(self.b2 * x - self.a2 * y);
        sanitize_f64(y)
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
    effective_hz: f32,
}

impl CascadeLowpass4 {
    fn new() -> Self {
        Self {
            stage1: BiquadLowpass::new(),
            stage2: BiquadLowpass::new(),
            effective_hz: 7_000.0,
        }
    }

    fn configure(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let fc = clamp_f64(cutoff_hz, 120.0, sample_rate_hz * 0.45);
        self.stage1
            .configure(fc, BUTTERWORTH_Q_STAGE1, sample_rate_hz);
        self.stage2
            .configure(fc, BUTTERWORTH_Q_STAGE2, sample_rate_hz);
        self.effective_hz = fc as f32;
    }

    fn process(&mut self, input: f32) -> f32 {
        let mid = self.stage1.process(input as f64);
        sanitize_f32(self.stage2.process(mid) as f32)
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }
}

#[derive(Debug, Clone)]
struct BbdClockLine {
    buffer: [f32; DELAY_LINE_CAPACITY],
    write_pos: usize,
    last_held: f32,
    clock_phase: f64,
    last_clock_hz: f32,
    last_delay_ms: f32,
}

impl BbdClockLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; DELAY_LINE_CAPACITY],
            write_pos: 0,
            last_held: 0.0,
            clock_phase: 0.0,
            last_clock_hz: 40_000.0,
            last_delay_ms: 6.5,
        }
    }

    fn reset(&mut self) {
        self.buffer = [0.0; DELAY_LINE_CAPACITY];
        self.write_pos = 0;
        self.last_held = 0.0;
        self.clock_phase = 0.0;
    }

    fn push(&mut self, sample: f32) {
        self.buffer[self.write_pos] = sanitize_f32(sample);
        self.write_pos = (self.write_pos + 1) & DELAY_LINE_MASK;
    }

    fn read_hermite(&self, delay_samples: f64) -> f32 {
        let max_delay = (DELAY_LINE_CAPACITY - 4) as f64;
        let d = clamp_f64(delay_samples, 1.0, max_delay);
        let int_part = floor_f64(d);
        let frac = (d - int_part) as f32;
        let back = int_part as usize;

        let base = self.write_pos.wrapping_sub(back + 1);
        let i0 = base.wrapping_add(1) & DELAY_LINE_MASK;
        let i1 = base & DELAY_LINE_MASK;
        let i2 = base.wrapping_sub(1) & DELAY_LINE_MASK;
        let i3 = base.wrapping_sub(2) & DELAY_LINE_MASK;

        let y0 = self.buffer[i0];
        let y1 = self.buffer[i1];
        let y2 = self.buffer[i2];
        let y3 = self.buffer[i3];

        let c0 = y1;
        let c1 = 0.5 * (y2 - y0);
        let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
        let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
        sanitize_f32(((c3 * frac + c2) * frac + c1) * frac + c0)
    }

    fn step_clocked(&mut self, delay_ms: f32, stages: usize, sample_rate_hz: f32) -> f32 {
        let safe_delay_ms = clamp_f32(delay_ms, 0.25, 40.0);
        let delay_sec = (safe_delay_ms as f64) * 0.001;
        let clock_hz = clamp_f64((stages as f64) / (2.0 * delay_sec), 2_000.0, 400_000.0);
        let delay_samples = delay_sec * (sample_rate_hz as f64);
        let interpolated = self.read_hermite(delay_samples);

        self.clock_phase += clock_hz / (sample_rate_hz as f64);
        let stepped = if self.clock_phase >= 1.0 {
            self.clock_phase -= floor_f64(self.clock_phase);
            self.last_held = interpolated;
            interpolated
        } else {
            0.82 * interpolated + 0.18 * self.last_held
        };

        self.last_clock_hz = clock_hz as f32;
        self.last_delay_ms = safe_delay_ms;
        sanitize_f32(stepped)
    }
}

#[derive(Debug, Clone)]
pub struct BbdBucketChorusDsp {
    config: BbdBucketChorusConfig,
    left_line: BbdClockLine,
    right_line: BbdClockLine,
    left_aa: CascadeLowpass4,
    right_aa: CascadeLowpass4,
    left_rec: CascadeLowpass4,
    right_rec: CascadeLowpass4,
    left_dc: OnePoleDcBlocker,
    right_dc: OnePoleDcBlocker,
    left_fb_state: f32,
    right_fb_state: f32,
    lfo_phase: f64,
    base_delay_smooth: OnePoleSmoother,
    depth_smooth: OnePoleSmoother,
    feedback_smooth: OnePoleSmoother,
    drive_smooth: OnePoleSmoother,
    mix_smooth: OnePoleSmoother,
    gain_smooth: OnePoleSmoother,
    bypass_smooth: OnePoleSmoother,
    processed_frames: u64,
    peak_in: f32,
    peak_out: f32,
    state_digest: u64,
    filter_update_counter: u32,
}

impl BbdBucketChorusDsp {
    pub fn new(config: BbdBucketChorusConfig) -> Result<Self, BbdBucketChorusError> {
        config.validate()?;
        let sr = config.sample_rate_hz;
        let sr64 = sr as f64;
        let mut dsp = Self {
            config,
            left_line: BbdClockLine::new(),
            right_line: BbdClockLine::new(),
            left_aa: CascadeLowpass4::new(),
            right_aa: CascadeLowpass4::new(),
            left_rec: CascadeLowpass4::new(),
            right_rec: CascadeLowpass4::new(),
            left_dc: OnePoleDcBlocker::new(22.0, sr64),
            right_dc: OnePoleDcBlocker::new(22.0, sr64),
            left_fb_state: 0.0,
            right_fb_state: 0.0,
            lfo_phase: 0.0,
            base_delay_smooth: OnePoleSmoother::new(config.base_delay_ms, 18.0, sr),
            depth_smooth: OnePoleSmoother::new(config.mod_depth_ms, 18.0, sr),
            feedback_smooth: OnePoleSmoother::new(config.feedback, 12.0, sr),
            drive_smooth: OnePoleSmoother::new(config.saturation_drive, 12.0, sr),
            mix_smooth: OnePoleSmoother::new(config.mix, 10.0, sr),
            gain_smooth: OnePoleSmoother::new(config.output_gain, 10.0, sr),
            bypass_smooth: OnePoleSmoother::new(if config.bypass { 1.0 } else { 0.0 }, 8.0, sr),
            processed_frames: 0,
            peak_in: 0.0,
            peak_out: 0.0,
            state_digest: FNV1A_OFFSET,
            filter_update_counter: 0,
        };
        dsp.update_filters(config.base_delay_ms, config.base_delay_ms);
        Ok(dsp)
    }

    pub fn from_preset(
        preset: BbdChorusPreset,
        sample_rate_hz: f32,
    ) -> Result<Self, BbdBucketChorusError> {
        Self::new(preset.config(sample_rate_hz))
    }

    pub fn config(&self) -> BbdBucketChorusConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: BbdBucketChorusConfig,
    ) -> Result<(), BbdBucketChorusError> {
        config.validate()?;
        let rate_changed = abs_f32(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-3;
        self.config = config;
        if rate_changed {
            let sr = config.sample_rate_hz;
            let sr64 = sr as f64;
            self.left_dc.set_cutoff(22.0, sr64);
            self.right_dc.set_cutoff(22.0, sr64);
            self.base_delay_smooth.update_rate(18.0, sr);
            self.depth_smooth.update_rate(18.0, sr);
            self.feedback_smooth.update_rate(12.0, sr);
            self.drive_smooth.update_rate(12.0, sr);
            self.mix_smooth.update_rate(10.0, sr);
            self.gain_smooth.update_rate(10.0, sr);
            self.bypass_smooth.update_rate(8.0, sr);
        }
        self.update_filters(self.left_line.last_delay_ms, self.right_line.last_delay_ms);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_line.reset();
        self.right_line.reset();
        self.left_aa.reset();
        self.right_aa.reset();
        self.left_rec.reset();
        self.right_rec.reset();
        self.left_dc.reset();
        self.right_dc.reset();
        self.left_fb_state = 0.0;
        self.right_fb_state = 0.0;
        self.lfo_phase = 0.0;
        self.base_delay_smooth.reset(self.config.base_delay_ms);
        self.depth_smooth.reset(self.config.mod_depth_ms);
        self.feedback_smooth.reset(self.config.feedback);
        self.drive_smooth.reset(self.config.saturation_drive);
        self.mix_smooth.reset(self.config.mix);
        self.gain_smooth.reset(self.config.output_gain);
        self.bypass_smooth
            .reset(if self.config.bypass { 1.0 } else { 0.0 });
        self.processed_frames = 0;
        self.peak_in = 0.0;
        self.peak_out = 0.0;
        self.state_digest = FNV1A_OFFSET;
        self.filter_update_counter = 0;
        self.update_filters(self.config.base_delay_ms, self.config.base_delay_ms);
    }

    pub fn process_sample(&mut self, left_in: f32, right_in: f32) -> (f32, f32) {
        let dry_l = sanitize_f32(left_in);
        let dry_r = sanitize_f32(right_in);
        let in_peak = max_f32(abs_f32(dry_l), abs_f32(dry_r));
        if in_peak > self.peak_in {
            self.peak_in = in_peak;
        }

        let base_delay = self.base_delay_smooth.step(self.config.base_delay_ms);
        let depth = self.depth_smooth.step(self.config.mod_depth_ms);
        let feedback = self.feedback_smooth.step(self.config.feedback);
        let drive = self.drive_smooth.step(self.config.saturation_drive);
        let mix = self.mix_smooth.step(self.config.mix);
        let out_gain = self.gain_smooth.step(self.config.output_gain);
        let bypass_amt = self
            .bypass_smooth
            .step(if self.config.bypass { 1.0 } else { 0.0 });

        let phase_offset = (self.config.stereo_phase_deg as f64) / 360.0;
        let lfo_l = eval_lfo(self.lfo_phase, self.config.lfo_waveform) as f32;
        let lfo_r = eval_lfo(
            wrap_phase_unit(self.lfo_phase + phase_offset),
            self.config.lfo_waveform,
        ) as f32;

        self.lfo_phase = wrap_phase_unit(
            self.lfo_phase + (self.config.lfo_rate_hz as f64) / (self.config.sample_rate_hz as f64),
        );

        let delay_l = clamp_f32(base_delay + lfo_l * depth, 0.25, 38.0);
        let delay_r = clamp_f32(base_delay + lfo_r * depth, 0.25, 38.0);

        if self.filter_update_counter == 0 {
            self.update_filters(delay_l, delay_r);
        }
        self.filter_update_counter = (self.filter_update_counter + 1) & 15;

        let bias = self.config.chip_profile.saturation_bias();
        let driven_l = apply_soft_saturation(dry_l + self.left_fb_state * feedback, drive, bias);
        let driven_r = apply_soft_saturation(dry_r + self.right_fb_state * feedback, drive, bias);

        let aa_l = self.left_aa.process(driven_l);
        let aa_r = self.right_aa.process(driven_r);

        self.left_line.push(aa_l);
        self.right_line.push(aa_r);

        let bbd_l =
            self.left_line
                .step_clocked(delay_l, self.config.stages, self.config.sample_rate_hz);
        let bbd_r =
            self.right_line
                .step_clocked(delay_r, self.config.stages, self.config.sample_rate_hz);

        let rec_l = self.left_dc.process(self.left_rec.process(bbd_l));
        let rec_r = self.right_dc.process(self.right_rec.process(bbd_r));

        self.left_fb_state = clamp_f32(rec_l, -1.5, 1.5);
        self.right_fb_state = clamp_f32(rec_r, -1.5, 1.5);

        let wet_l = apply_soft_saturation(rec_l, drive * 0.35, 0.0);
        let wet_r = apply_soft_saturation(rec_r, drive * 0.35, 0.0);

        let mixed_l = (dry_l * (1.0 - mix) + wet_l * mix) * out_gain;
        let mixed_r = (dry_r * (1.0 - mix) + wet_r * mix) * out_gain;

        let out_l = sanitize_f32(mixed_l * (1.0 - bypass_amt) + dry_l * bypass_amt);
        let out_r = sanitize_f32(mixed_r * (1.0 - bypass_amt) + dry_r * bypass_amt);

        let out_peak = max_f32(abs_f32(out_l), abs_f32(out_r));
        if out_peak > self.peak_out {
            self.peak_out = out_peak;
        }

        self.processed_frames = self.processed_frames.wrapping_add(1);
        self.state_digest = fnv1a_update_u32(self.state_digest, out_l.to_bits());
        self.state_digest = fnv1a_update_u32(self.state_digest, out_r.to_bits());

        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), BbdBucketChorusError> {
        if left.len() != right.len() {
            return Err(BbdBucketChorusError::BufferLengthMismatch);
        }
        if left.len() > MAX_BLOCK_LEN {
            return Err(BbdBucketChorusError::BufferTooLarge);
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> BbdChorusTelemetry {
        BbdChorusTelemetry {
            processed_frames: self.processed_frames,
            left_clock_hz: self.left_line.last_clock_hz,
            right_clock_hz: self.right_line.last_clock_hz,
            left_delay_ms: self.left_line.last_delay_ms,
            right_delay_ms: self.right_line.last_delay_ms,
            anti_alias_effective_hz: 0.5 * (self.left_aa.effective_hz + self.right_aa.effective_hz),
            reconstruct_effective_hz: 0.5
                * (self.left_rec.effective_hz + self.right_rec.effective_hz),
            peak_in: self.peak_in,
            peak_out: self.peak_out,
            state_digest: self.state_digest,
        }
    }

    fn update_filters(&mut self, left_delay_ms: f32, right_delay_ms: f32) {
        let sr64 = self.config.sample_rate_hz as f64;
        let stages = self.config.stages as f64;

        let clk_l = clamp_f64(
            stages / (2.0 * clamp_f64(left_delay_ms as f64, 0.25, 40.0) * 0.001),
            2_000.0,
            400_000.0,
        );
        let clk_r = clamp_f64(
            stages / (2.0 * clamp_f64(right_delay_ms as f64, 0.25, 40.0) * 0.001),
            2_000.0,
            400_000.0,
        );

        let aa_limit_l = clk_l * 0.32;
        let aa_limit_r = clk_r * 0.32;
        let rec_limit_l = clk_l * 0.28;
        let rec_limit_r = clk_r * 0.28;

        self.left_aa
            .configure(min_f64(self.config.anti_alias_hz as f64, aa_limit_l), sr64);
        self.right_aa
            .configure(min_f64(self.config.anti_alias_hz as f64, aa_limit_r), sr64);
        self.left_rec.configure(
            min_f64(self.config.reconstruct_hz as f64, rec_limit_l),
            sr64,
        );
        self.right_rec.configure(
            min_f64(self.config.reconstruct_hz as f64, rec_limit_r),
            sr64,
        );
    }
}

fn eval_lfo(phase_unit: f64, waveform: BbdLfoWaveform) -> f64 {
    let p = wrap_phase_unit(phase_unit);
    match waveform {
        BbdLfoWaveform::Triangle => {
            if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            }
        }
        BbdLfoWaveform::Sine => sin_unit_f64(p),
        BbdLfoWaveform::RoundedTriangle => {
            let tri = if p < 0.25 {
                p * 4.0
            } else if p < 0.75 {
                2.0 - p * 4.0
            } else {
                p * 4.0 - 4.0
            };
            0.7 * tri + 0.3 * sin_unit_f64(p)
        }
    }
}

fn apply_soft_saturation(input: f32, drive: f32, bias: f32) -> f32 {
    if drive <= 1.0e-5 {
        return sanitize_f32(input);
    }
    let gain = 1.0 + drive * 1.4;
    let biased = (input + bias) * gain;
    let wet = tanh_pade_f32(biased) - tanh_pade_f32(bias * gain);
    let norm = 1.0 / max_f32(tanh_pade_f32(gain), 0.25);
    sanitize_f32(wet * norm)
}

fn tanh_pade_f32(x: f32) -> f32 {
    let v = clamp_f32(sanitize_f32(x), -3.5, 3.5);
    let v2 = v * v;
    let num = v * (27.0 + v2);
    let den = 27.0 + 9.0 * v2;
    clamp_f32(num / den, -1.0, 1.0)
}

fn abs_f32(x: f32) -> f32 {
    if x < 0.0 { -x } else { x }
}

fn max_f32(a: f32, b: f32) -> f32 {
    if a >= b { a } else { b }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

fn clamp_f32(x: f32, min_v: f32, max_v: f32) -> f32 {
    if x < min_v {
        min_v
    } else if x > max_v {
        max_v
    } else {
        x
    }
}

fn clamp_f64(x: f64, min_v: f64, max_v: f64) -> f64 {
    if x < min_v {
        min_v
    } else if x > max_v {
        max_v
    } else {
        x
    }
}

fn sanitize_f32(x: f32) -> f32 {
    if !x.is_finite() {
        0.0
    } else if abs_f32(x) < SUBNORMAL_THRESHOLD_F32 {
        0.0
    } else {
        x
    }
}

fn sanitize_f64(x: f64) -> f64 {
    if !x.is_finite() {
        0.0
    } else if (if x < 0.0 { -x } else { x }) < SUBNORMAL_THRESHOLD_F64 {
        0.0
    } else {
        x
    }
}

fn floor_f64(x: f64) -> f64 {
    let truncated = x as i64;
    let as_f = truncated as f64;
    if as_f > x { as_f - 1.0 } else { as_f }
}

fn wrap_phase_unit(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    phase - floor_f64(phase)
}

fn sin_unit_f64(phase_unit: f64) -> f64 {
    let p = wrap_phase_unit(phase_unit);
    let mut x = p * TAU_F64;
    if x > PI_F64 {
        x -= TAU_F64;
    }
    if x > FRAC_PI_2_F64 {
        x = PI_F64 - x;
    } else if x < -FRAC_PI_2_F64 {
        x = -PI_F64 - x;
    }
    let x2 = x * x;
    let x3 = x2 * x;
    let x5 = x3 * x2;
    let x7 = x5 * x2;
    let x9 = x7 * x2;
    let x11 = x9 * x2;
    clamp_f64(
        x - x3 / 6.0 + x5 / 120.0 - x7 / 5_040.0 + x9 / 362_880.0 - x11 / 39_916_800.0,
        -1.0,
        1.0,
    )
}

fn cos_unit_f64(phase_unit: f64) -> f64 {
    sin_unit_f64(phase_unit + 0.25)
}

fn tan_f64(radians: f64) -> f64 {
    let phase = radians / TAU_F64;
    let s = sin_unit_f64(phase);
    let c = cos_unit_f64(phase);
    if (if c < 0.0 { -c } else { c }) < 1.0e-9 {
        if s >= 0.0 { 1.0e9 } else { -1.0e9 }
    } else {
        s / c
    }
}

fn exp_f64(x: f64) -> f64 {
    let clamped = clamp_f64(x, -60.0, 60.0);
    let k = floor_f64(clamped * INV_LN2_F64 + 0.5);
    let r = clamped - k * LN2_F64;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r3 * r;
    let r5 = r4 * r;
    let r6 = r5 * r;
    let poly = 1.0 + r + r2 * 0.5 + r3 / 6.0 + r4 / 24.0 + r5 / 120.0 + r6 / 720.0;
    let ki = k as i32;
    if ki >= 0 {
        poly * (1u64 << (ki as u32)) as f64
    } else {
        poly / (1u64 << ((-ki) as u32)) as f64
    }
}

fn fnv1a_update_u32(hash: u64, value: u32) -> u64 {
    let bytes = value.to_le_bytes();
    let mut h = hash;
    for b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(FNV1A_PRIME);
    }
    h
}
