#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt;

const MAX_DELAY_SAMPLES: usize = 1024;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_CROSSOVER_HZ: f64 = 1_000.0;
const MAX_CROSSOVER_RATIO: f64 = 0.45;
const MIN_DETECTOR_HZ: f64 = 1_500.0;
const MIN_DETECTOR_Q: f64 = 0.25;
const MAX_DETECTOR_Q: f64 = 16.0;
const MIN_THRESHOLD_DB: f64 = -72.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 40.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 24.0;
const MIN_MAX_REDUCTION_DB: f64 = 0.0;
const MAX_MAX_REDUCTION_DB: f64 = 48.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 100.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 2_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 250.0;
const MIN_LOOKAHEAD_MS: f64 = 0.0;
const MAX_LOOKAHEAD_MS: f64 = 10.0;
const MIN_ADAPTIVE_RELEASE_MS: f64 = 20.0;
const MAX_ADAPTIVE_RELEASE_MS: f64 = 5_000.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 24.0;
const DENORMAL_FLOOR: f64 = 1.0e-24;
const EPSILON_FLOOR: f64 = 1.0e-12;
const PI: f64 = core::f64::consts::PI;
const TAU: f64 = core::f64::consts::TAU;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const FRAC_1_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x00000100000001b3;
const ADAPTIVE_REFERENCE_DB: f64 = -24.0;
const ADAPTIVE_MAX_SHIFT_DB: f64 = 18.0;
const PARAMETER_SMOOTH_MS: f64 = 5.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeesserSplitError {
    InvalidSampleRate,
    InvalidCrossoverFreq,
    InvalidDetectorFreq,
    InvalidDetectorQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidMaxReductionDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidHoldMs,
    InvalidLookaheadMs,
    InvalidAdaptiveStrength,
    InvalidAdaptiveReleaseMs,
    InvalidStereoLink,
    InvalidMix,
    InvalidOutputTrimDb,
    InvalidBufferSize,
}

impl DeesserSplitError {
    pub fn message_zh(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间且为有限值",
            Self::InvalidCrossoverFreq => {
                "分频频率无效，必须大于等于 1000 Hz 且低于采样率的 0.45 倍"
            }
            Self::InvalidDetectorFreq => {
                "侧链检测频率无效，必须大于等于 1500 Hz 且低于采样率的 0.45 倍"
            }
            Self::InvalidDetectorQ => "侧链检测品质因数无效，必须在 0.25 至 16.0 之间",
            Self::InvalidThresholdDb => "触发阈值无效，必须在 -72.0 dB 至 0.0 dB 之间",
            Self::InvalidRatio => "压缩比无效，必须在 1.0 至 40.0 之间",
            Self::InvalidKneeDb => "拐点宽度无效，必须在 0.0 dB 至 24.0 dB 之间",
            Self::InvalidMaxReductionDb => "最大衰减量无效，必须在 0.0 dB 至 48.0 dB 之间",
            Self::InvalidAttackMs => "起音时间无效，必须在 0.05 ms 至 100.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间无效，必须在 1.0 ms 至 2000.0 ms 之间",
            Self::InvalidHoldMs => "保持时间无效，必须在 0.0 ms 至 250.0 ms 之间",
            Self::InvalidLookaheadMs => "前瞻时间无效，必须在 0.0 ms 至 10.0 ms 之间",
            Self::InvalidAdaptiveStrength => "自适应阈值强度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidAdaptiveReleaseMs => {
                "自适应追踪释放时间无效，必须在 20.0 ms 至 5000.0 ms 之间"
            }
            Self::InvalidStereoLink => "立体声联动权重无效，必须在 0.0 至 1.0 之间",
            Self::InvalidMix => "干湿混合比例无效，必须在 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出补偿增益无效，必须在 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidBufferSize => "左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DeesserSplitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DeesserSplitError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessMode {
    SplitBand,
    Wideband,
}

impl ProcessMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SplitBand => "分频带动态抑齿",
            Self::Wideband => "宽带动态抑齿",
        }
    }
}

impl fmt::Display for ProcessMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorMode {
    Output,
    HighBand,
    LowBand,
    Sidechain,
    Delta,
}

impl MonitorMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Output => "正常处理输出",
            Self::HighBand => "高频处理频段试听",
            Self::LowBand => "低频保留频段试听",
            Self::Sidechain => "侧链检测信号试听",
            Self::Delta => "齿音衰减差值试听",
        }
    }
}

impl fmt::Display for MonitorMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedRms,
    Independent,
}

impl StereoLinkMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::LinkedMax => "双声道峰值联动",
            Self::LinkedRms => "双声道均方根联动",
            Self::Independent => "双声道独立检测",
        }
    }
}

impl fmt::Display for StereoLinkMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorFilterKind {
    BandPass,
    HighPass,
}

impl DetectorFilterKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BandPass => "带通齿音检测",
            Self::HighPass => "高通齿音检测",
        }
    }
}

impl fmt::Display for DetectorFilterKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeesserPreset {
    VocalGentle,
    VocalCrisp,
    BroadcastSpeech,
    DrumOverhead,
    MasterAirControl,
}

impl DeesserPreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::VocalGentle => "人声轻柔去齿",
            Self::VocalCrisp => "人声清晰抑齿",
            Self::BroadcastSpeech => "播客语音抑齿",
            Self::DrumOverhead => "鼓组开销柔化",
            Self::MasterAirControl => "母带高频控齿",
        }
    }
}

impl fmt::Display for DeesserPreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeesserConfig {
    pub sample_rate_hz: f64,
    pub process_mode: ProcessMode,
    pub monitor_mode: MonitorMode,
    pub stereo_link_mode: StereoLinkMode,
    pub detector_filter_kind: DetectorFilterKind,
    pub crossover_freq_hz: f64,
    pub detector_freq_hz: f64,
    pub detector_q: f64,
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub max_reduction_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub lookahead_ms: f64,
    pub adaptive_strength: f64,
    pub adaptive_release_ms: f64,
    pub stereo_link: f64,
    pub mix: f64,
    pub output_trim_db: f64,
}

impl Default for DeesserConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            process_mode: ProcessMode::SplitBand,
            monitor_mode: MonitorMode::Output,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            detector_filter_kind: DetectorFilterKind::BandPass,
            crossover_freq_hz: 4_500.0,
            detector_freq_hz: 6_500.0,
            detector_q: 1.8,
            threshold_db: -24.0,
            ratio: 6.0,
            knee_db: 6.0,
            max_reduction_db: 16.0,
            attack_ms: 0.8,
            release_ms: 45.0,
            hold_ms: 4.0,
            lookahead_ms: 2.0,
            adaptive_strength: 0.35,
            adaptive_release_ms: 350.0,
            stereo_link: 0.85,
            mix: 1.0,
            output_trim_db: 0.0,
        }
    }
}

impl DeesserConfig {
    pub fn from_preset(preset: DeesserPreset, sample_rate_hz: f64) -> Self {
        let mut config = Self {
            sample_rate_hz,
            ..Self::default()
        };
        match preset {
            DeesserPreset::VocalGentle => {
                config.crossover_freq_hz = 4_800.0;
                config.detector_freq_hz = 6_800.0;
                config.detector_q = 1.6;
                config.threshold_db = -22.0;
                config.ratio = 4.0;
                config.knee_db = 8.0;
                config.max_reduction_db = 10.0;
                config.attack_ms = 1.2;
                config.release_ms = 55.0;
                config.hold_ms = 3.0;
                config.lookahead_ms = 1.5;
                config.adaptive_strength = 0.4;
            }
            DeesserPreset::VocalCrisp => {
                config.crossover_freq_hz = 4_000.0;
                config.detector_freq_hz = 6_200.0;
                config.detector_q = 2.4;
                config.threshold_db = -26.0;
                config.ratio = 8.0;
                config.knee_db = 4.0;
                config.max_reduction_db = 18.0;
                config.attack_ms = 0.5;
                config.release_ms = 38.0;
                config.hold_ms = 5.0;
                config.lookahead_ms = 2.5;
                config.adaptive_strength = 0.3;
            }
            DeesserPreset::BroadcastSpeech => {
                config.crossover_freq_hz = 3_800.0;
                config.detector_freq_hz = 5_800.0;
                config.detector_q = 2.0;
                config.threshold_db = -28.0;
                config.ratio = 10.0;
                config.knee_db = 3.0;
                config.max_reduction_db = 20.0;
                config.attack_ms = 0.4;
                config.release_ms = 42.0;
                config.hold_ms = 6.0;
                config.lookahead_ms = 2.0;
                config.adaptive_strength = 0.5;
            }
            DeesserPreset::DrumOverhead => {
                config.detector_filter_kind = DetectorFilterKind::HighPass;
                config.crossover_freq_hz = 5_500.0;
                config.detector_freq_hz = 8_000.0;
                config.detector_q = 1.2;
                config.threshold_db = -18.0;
                config.ratio = 3.5;
                config.knee_db = 9.0;
                config.max_reduction_db = 8.0;
                config.attack_ms = 0.6;
                config.release_ms = 65.0;
                config.hold_ms = 2.0;
                config.lookahead_ms = 1.0;
                config.adaptive_strength = 0.25;
                config.stereo_link_mode = StereoLinkMode::LinkedRms;
            }
            DeesserPreset::MasterAirControl => {
                config.crossover_freq_hz = 6_200.0;
                config.detector_freq_hz = 9_000.0;
                config.detector_q = 1.4;
                config.threshold_db = -20.0;
                config.ratio = 3.0;
                config.knee_db = 10.0;
                config.max_reduction_db = 6.0;
                config.attack_ms = 1.5;
                config.release_ms = 80.0;
                config.hold_ms = 4.0;
                config.lookahead_ms = 3.0;
                config.adaptive_strength = 0.6;
                config.adaptive_release_ms = 600.0;
                config.stereo_link_mode = StereoLinkMode::LinkedRms;
            }
        }
        config
    }

    pub fn validate(&self) -> Result<(), DeesserSplitError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DeesserSplitError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate_hz * MAX_CROSSOVER_RATIO;
        if !self.crossover_freq_hz.is_finite()
            || self.crossover_freq_hz < MIN_CROSSOVER_HZ
            || self.crossover_freq_hz >= max_freq
        {
            return Err(DeesserSplitError::InvalidCrossoverFreq);
        }
        if !self.detector_freq_hz.is_finite()
            || self.detector_freq_hz < MIN_DETECTOR_HZ
            || self.detector_freq_hz >= max_freq
        {
            return Err(DeesserSplitError::InvalidDetectorFreq);
        }
        if !self.detector_q.is_finite()
            || self.detector_q < MIN_DETECTOR_Q
            || self.detector_q > MAX_DETECTOR_Q
        {
            return Err(DeesserSplitError::InvalidDetectorQ);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DeesserSplitError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DeesserSplitError::InvalidRatio);
        }
        if !self.knee_db.is_finite() || self.knee_db < MIN_KNEE_DB || self.knee_db > MAX_KNEE_DB {
            return Err(DeesserSplitError::InvalidKneeDb);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < MIN_MAX_REDUCTION_DB
            || self.max_reduction_db > MAX_MAX_REDUCTION_DB
        {
            return Err(DeesserSplitError::InvalidMaxReductionDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DeesserSplitError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DeesserSplitError::InvalidReleaseMs);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < MIN_HOLD_MS || self.hold_ms > MAX_HOLD_MS {
            return Err(DeesserSplitError::InvalidHoldMs);
        }
        if !self.lookahead_ms.is_finite()
            || self.lookahead_ms < MIN_LOOKAHEAD_MS
            || self.lookahead_ms > MAX_LOOKAHEAD_MS
        {
            return Err(DeesserSplitError::InvalidLookaheadMs);
        }
        if !self.adaptive_strength.is_finite()
            || self.adaptive_strength < 0.0
            || self.adaptive_strength > 1.0
        {
            return Err(DeesserSplitError::InvalidAdaptiveStrength);
        }
        if !self.adaptive_release_ms.is_finite()
            || self.adaptive_release_ms < MIN_ADAPTIVE_RELEASE_MS
            || self.adaptive_release_ms > MAX_ADAPTIVE_RELEASE_MS
        {
            return Err(DeesserSplitError::InvalidAdaptiveReleaseMs);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DeesserSplitError::InvalidStereoLink);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DeesserSplitError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(DeesserSplitError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DeesserTelemetry {
    pub current_reduction_db_left: f64,
    pub current_reduction_db_right: f64,
    pub peak_reduction_db: f64,
    pub sidechain_level_db: f64,
    pub adaptive_threshold_db: f64,
    pub latency_samples: usize,
    pub processed_frames: u64,
    pub clamp_events: u64,
    pub state_digest: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lowpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let a0_inv = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w0;
        Self {
            b0: (one_minus_cos * 0.5) * a0_inv,
            b1: one_minus_cos * a0_inv,
            b2: (one_minus_cos * 0.5) * a0_inv,
            a1: (-2.0 * cos_w0) * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }

    fn butterworth_highpass(sample_rate_hz: f64, freq_hz: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let a0_inv = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w0;
        Self {
            b0: (one_plus_cos * 0.5) * a0_inv,
            b1: (-one_plus_cos) * a0_inv,
            b2: (one_plus_cos * 0.5) * a0_inv,
            a1: (-2.0 * cos_w0) * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }

    fn highpass(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let a0_inv = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w0;
        Self {
            b0: (one_plus_cos * 0.5) * a0_inv,
            b1: (-one_plus_cos) * a0_inv,
            b2: (one_plus_cos * 0.5) * a0_inv,
            a1: (-2.0 * cos_w0) * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }

    fn bandpass_peak_zero_db(sample_rate_hz: f64, freq_hz: f64, q: f64) -> Self {
        let w0 = TAU * freq_hz / sample_rate_hz;
        let (sin_w0, cos_w0) = sin_cos_f64(w0);
        let alpha = sin_w0 / (2.0 * q);
        let a0_inv = 1.0 / (1.0 + alpha);
        Self {
            b0: alpha * a0_inv,
            b1: 0.0,
            b2: -alpha * a0_inv,
            a1: (-2.0 * cos_w0) * a0_inv,
            a2: (1.0 - alpha) * a0_inv,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64, coeffs: &BiquadCoeffs) -> f64 {
        let x = sanitize_f64(input);
        let y = coeffs.b0 * x + self.z1;
        self.z1 = flush_denormal(coeffs.b1 * x - coeffs.a1 * y + self.z2);
        self.z2 = flush_denormal(coeffs.b2 * x - coeffs.a2 * y);
        flush_denormal(sanitize_f64(y))
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Crossover {
    lp_coeffs: BiquadCoeffs,
    hp_coeffs: BiquadCoeffs,
    lp_stage1: BiquadState,
    lp_stage2: BiquadState,
    hp_stage1: BiquadState,
    hp_stage2: BiquadState,
}

impl Lr4Crossover {
    fn new(sample_rate_hz: f64, freq_hz: f64) -> Self {
        Self {
            lp_coeffs: BiquadCoeffs::butterworth_lowpass(sample_rate_hz, freq_hz),
            hp_coeffs: BiquadCoeffs::butterworth_highpass(sample_rate_hz, freq_hz),
            lp_stage1: BiquadState::new(),
            lp_stage2: BiquadState::new(),
            hp_stage1: BiquadState::new(),
            hp_stage2: BiquadState::new(),
        }
    }

    fn update_coeffs(&mut self, sample_rate_hz: f64, freq_hz: f64) {
        self.lp_coeffs = BiquadCoeffs::butterworth_lowpass(sample_rate_hz, freq_hz);
        self.hp_coeffs = BiquadCoeffs::butterworth_highpass(sample_rate_hz, freq_hz);
    }

    fn reset(&mut self) {
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
    }

    fn split(&mut self, input: f64) -> (f64, f64) {
        let low1 = self.lp_stage1.process(input, &self.lp_coeffs);
        let low = self.lp_stage2.process(low1, &self.lp_coeffs);
        let high1 = self.hp_stage1.process(input, &self.hp_coeffs);
        let high = self.hp_stage2.process(high1, &self.hp_coeffs);
        (low, high)
    }
}

#[derive(Debug, Clone)]
struct FixedDelayLine {
    buffer: [f64; MAX_DELAY_SAMPLES],
    write_index: usize,
    delay_samples: usize,
}

impl FixedDelayLine {
    fn new(delay_samples: usize) -> Self {
        let clamped = clamp_usize(delay_samples, 0, MAX_DELAY_SAMPLES - 1);
        Self {
            buffer: [0.0; MAX_DELAY_SAMPLES],
            write_index: 0,
            delay_samples: clamped,
        }
    }

    fn set_delay(&mut self, delay_samples: usize) {
        self.delay_samples = clamp_usize(delay_samples, 0, MAX_DELAY_SAMPLES - 1);
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        if self.delay_samples == 0 {
            return x;
        }
        self.buffer[self.write_index] = x;
        let read_index =
            (self.write_index + MAX_DELAY_SAMPLES - self.delay_samples) % MAX_DELAY_SAMPLES;
        let out = self.buffer[read_index];
        self.write_index = (self.write_index + 1) % MAX_DELAY_SAMPLES;
        flush_denormal(out)
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleSmoother {
    current: f64,
    coeff: f64,
}

impl OnePoleSmoother {
    fn new(initial: f64, sample_rate_hz: f64, time_ms: f64) -> Self {
        Self {
            current: sanitize_f64(initial),
            coeff: time_coeff(sample_rate_hz, time_ms),
        }
    }

    fn update_time(&mut self, sample_rate_hz: f64, time_ms: f64) {
        self.coeff = time_coeff(sample_rate_hz, time_ms);
    }

    fn reset(&mut self, value: f64) {
        self.current = sanitize_f64(value);
    }

    fn next(&mut self, target: f64) -> f64 {
        let t = sanitize_f64(target);
        self.current = flush_denormal(t + self.coeff * (self.current - t));
        self.current
    }
}

#[derive(Debug, Clone, Copy)]
struct AdaptiveThresholdTracker {
    program_power: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl AdaptiveThresholdTracker {
    fn new(sample_rate_hz: f64, release_ms: f64) -> Self {
        Self {
            program_power: 0.0,
            attack_coeff: time_coeff(sample_rate_hz, 25.0),
            release_coeff: time_coeff(sample_rate_hz, release_ms),
        }
    }

    fn update_timing(&mut self, sample_rate_hz: f64, release_ms: f64) {
        self.attack_coeff = time_coeff(sample_rate_hz, 25.0);
        self.release_coeff = time_coeff(sample_rate_hz, release_ms);
    }

    fn reset(&mut self) {
        self.program_power = 0.0;
    }

    fn effective_threshold_db(
        &mut self,
        reference_sample: f64,
        base_threshold_db: f64,
        strength: f64,
    ) -> f64 {
        let x = sanitize_f64(reference_sample);
        let sq = x * x;
        let coeff = if sq > self.program_power {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.program_power = flush_denormal(sq + coeff * (self.program_power - sq));
        if strength <= EPSILON_FLOOR || self.program_power <= EPSILON_FLOOR {
            return base_threshold_db;
        }
        let rms = sqrt_f64(self.program_power);
        let program_db = lin_to_db(rms);
        let raw_shift = (program_db - ADAPTIVE_REFERENCE_DB) * strength;
        let clamped_shift = clamp_f64(raw_shift, -ADAPTIVE_MAX_SHIFT_DB, ADAPTIVE_MAX_SHIFT_DB);
        clamp_f64(
            base_threshold_db + clamped_shift,
            MIN_THRESHOLD_DB,
            MAX_THRESHOLD_DB,
        )
    }
}

#[derive(Debug, Clone)]
struct ChannelState {
    crossover: Lr4Crossover,
    detector_filter: BiquadState,
    low_delay: FixedDelayLine,
    high_delay: FixedDelayLine,
    dry_delay: FixedDelayLine,
    sidechain_delay: FixedDelayLine,
    detector_env: f64,
    smoothed_gr_db: f64,
    hold_counter: usize,
    current_reduction_db: f64,
}

impl ChannelState {
    fn new(sample_rate_hz: f64, crossover_freq_hz: f64, lookahead_samples: usize) -> Self {
        Self {
            crossover: Lr4Crossover::new(sample_rate_hz, crossover_freq_hz),
            detector_filter: BiquadState::new(),
            low_delay: FixedDelayLine::new(lookahead_samples),
            high_delay: FixedDelayLine::new(lookahead_samples),
            dry_delay: FixedDelayLine::new(lookahead_samples),
            sidechain_delay: FixedDelayLine::new(lookahead_samples),
            detector_env: 0.0,
            smoothed_gr_db: 0.0,
            hold_counter: 0,
            current_reduction_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.crossover.reset();
        self.detector_filter.reset();
        self.low_delay.reset();
        self.high_delay.reset();
        self.dry_delay.reset();
        self.sidechain_delay.reset();
        self.detector_env = 0.0;
        self.smoothed_gr_db = 0.0;
        self.hold_counter = 0;
        self.current_reduction_db = 0.0;
    }

    fn set_delay(&mut self, lookahead_samples: usize) {
        self.low_delay.set_delay(lookahead_samples);
        self.high_delay.set_delay(lookahead_samples);
        self.dry_delay.set_delay(lookahead_samples);
        self.sidechain_delay.set_delay(lookahead_samples);
    }
}

#[derive(Debug, Clone)]
pub struct SplitBandDeesser {
    config: DeesserConfig,
    detector_coeffs: BiquadCoeffs,
    attack_coeff: f64,
    release_coeff: f64,
    env_attack_coeff: f64,
    env_release_coeff: f64,
    hold_samples: usize,
    lookahead_samples: usize,
    left: ChannelState,
    right: ChannelState,
    adaptive_tracker: AdaptiveThresholdTracker,
    mix_smoother: OnePoleSmoother,
    trim_smoother: OnePoleSmoother,
    bypass_smoother: OnePoleSmoother,
    bypassed: bool,
    last_sidechain_db: f64,
    last_adaptive_threshold_db: f64,
    peak_reduction_db: f64,
    processed_frames: u64,
    clamp_events: u64,
}

impl SplitBandDeesser {
    pub fn new(config: DeesserConfig) -> Result<Self, DeesserSplitError> {
        config.validate()?;
        let lookahead_samples = ms_to_samples(
            config.lookahead_ms,
            config.sample_rate_hz,
            MAX_DELAY_SAMPLES - 1,
        );
        let hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz, 48_000);
        let detector_coeffs = build_detector_coeffs(&config);
        Ok(Self {
            attack_coeff: time_coeff(config.sample_rate_hz, config.attack_ms),
            release_coeff: time_coeff(config.sample_rate_hz, config.release_ms),
            env_attack_coeff: time_coeff(config.sample_rate_hz, 0.25),
            env_release_coeff: time_coeff(config.sample_rate_hz, 12.0),
            hold_samples,
            lookahead_samples,
            left: ChannelState::new(
                config.sample_rate_hz,
                config.crossover_freq_hz,
                lookahead_samples,
            ),
            right: ChannelState::new(
                config.sample_rate_hz,
                config.crossover_freq_hz,
                lookahead_samples,
            ),
            adaptive_tracker: AdaptiveThresholdTracker::new(
                config.sample_rate_hz,
                config.adaptive_release_ms,
            ),
            mix_smoother: OnePoleSmoother::new(
                config.mix,
                config.sample_rate_hz,
                PARAMETER_SMOOTH_MS,
            ),
            trim_smoother: OnePoleSmoother::new(
                db_to_lin(config.output_trim_db),
                config.sample_rate_hz,
                PARAMETER_SMOOTH_MS,
            ),
            bypass_smoother: OnePoleSmoother::new(0.0, config.sample_rate_hz, PARAMETER_SMOOTH_MS),
            bypassed: false,
            last_sidechain_db: MIN_THRESHOLD_DB,
            last_adaptive_threshold_db: config.threshold_db,
            peak_reduction_db: 0.0,
            processed_frames: 0,
            clamp_events: 0,
            detector_coeffs,
            config,
        })
    }

    pub fn config(&self) -> DeesserConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.lookahead_samples
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.adaptive_tracker.reset();
        self.mix_smoother.reset(self.config.mix);
        self.trim_smoother
            .reset(db_to_lin(self.config.output_trim_db));
        self.bypass_smoother
            .reset(if self.bypassed { 1.0 } else { 0.0 });
        self.last_sidechain_db = MIN_THRESHOLD_DB;
        self.last_adaptive_threshold_db = self.config.threshold_db;
        self.peak_reduction_db = 0.0;
        self.processed_frames = 0;
        self.clamp_events = 0;
    }

    pub fn reconfigure(&mut self, config: DeesserConfig) -> Result<(), DeesserSplitError> {
        config.validate()?;
        self.config = config;
        self.detector_coeffs = build_detector_coeffs(&config);
        self.attack_coeff = time_coeff(config.sample_rate_hz, config.attack_ms);
        self.release_coeff = time_coeff(config.sample_rate_hz, config.release_ms);
        self.env_attack_coeff = time_coeff(config.sample_rate_hz, 0.25);
        self.env_release_coeff = time_coeff(config.sample_rate_hz, 12.0);
        self.hold_samples = ms_to_samples(config.hold_ms, config.sample_rate_hz, 48_000);
        self.lookahead_samples = ms_to_samples(
            config.lookahead_ms,
            config.sample_rate_hz,
            MAX_DELAY_SAMPLES - 1,
        );
        self.left
            .crossover
            .update_coeffs(config.sample_rate_hz, config.crossover_freq_hz);
        self.right
            .crossover
            .update_coeffs(config.sample_rate_hz, config.crossover_freq_hz);
        self.left.set_delay(self.lookahead_samples);
        self.right.set_delay(self.lookahead_samples);
        self.adaptive_tracker
            .update_timing(config.sample_rate_hz, config.adaptive_release_ms);
        self.mix_smoother
            .update_time(config.sample_rate_hz, PARAMETER_SMOOTH_MS);
        self.trim_smoother
            .update_time(config.sample_rate_hz, PARAMETER_SMOOTH_MS);
        self.bypass_smoother
            .update_time(config.sample_rate_hz, PARAMETER_SMOOTH_MS);
        Ok(())
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let in_l = sanitize_f64(left_in);
        let in_r = sanitize_f64(right_in);

        let (low_l_raw, high_l_raw) = self.left.crossover.split(in_l);
        let (low_r_raw, high_r_raw) = self.right.crossover.split(in_r);

        let sc_l = self
            .left
            .detector_filter
            .process(in_l, &self.detector_coeffs);
        let sc_r = self
            .right
            .detector_filter
            .process(in_r, &self.detector_coeffs);

        let abs_l = abs_f64(sc_l);
        let abs_r = abs_f64(sc_r);
        self.left.detector_env = update_detector_env(
            self.left.detector_env,
            abs_l,
            self.env_attack_coeff,
            self.env_release_coeff,
        );
        self.right.detector_env = update_detector_env(
            self.right.detector_env,
            abs_r,
            self.env_attack_coeff,
            self.env_release_coeff,
        );

        let (det_l, det_r) = compute_linked_detectors(
            self.left.detector_env,
            self.right.detector_env,
            self.config.stereo_link_mode,
            self.config.stereo_link,
        );
        let max_det = if det_l > det_r { det_l } else { det_r };
        self.last_sidechain_db = if max_det > EPSILON_FLOOR {
            clamp_f64(lin_to_db(max_det), MIN_THRESHOLD_DB, 24.0)
        } else {
            MIN_THRESHOLD_DB
        };

        let program_ref = match self.config.process_mode {
            ProcessMode::SplitBand => 0.5 * (abs_f64(low_l_raw) + abs_f64(low_r_raw)),
            ProcessMode::Wideband => 0.5 * (abs_f64(in_l) + abs_f64(in_r)),
        };
        let eff_thresh_db = self.adaptive_tracker.effective_threshold_db(
            program_ref,
            self.config.threshold_db,
            self.config.adaptive_strength,
        );
        self.last_adaptive_threshold_db = eff_thresh_db;

        let (target_gr_l, clamped_l) = compute_gain_reduction_db(
            det_l,
            eff_thresh_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_reduction_db,
        );
        let (target_gr_r, clamped_r) = compute_gain_reduction_db(
            det_r,
            eff_thresh_db,
            self.config.ratio,
            self.config.knee_db,
            self.config.max_reduction_db,
        );
        if clamped_l {
            self.clamp_events = self.clamp_events.saturating_add(1);
        }
        if clamped_r {
            self.clamp_events = self.clamp_events.saturating_add(1);
        }

        let gr_l = smooth_gain_reduction(
            &mut self.left.smoothed_gr_db,
            &mut self.left.hold_counter,
            target_gr_l,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );
        let gr_r = smooth_gain_reduction(
            &mut self.right.smoothed_gr_db,
            &mut self.right.hold_counter,
            target_gr_r,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );
        self.left.current_reduction_db = gr_l;
        self.right.current_reduction_db = gr_r;

        let frame_peak_gr = if gr_l > gr_r { gr_l } else { gr_r };
        if frame_peak_gr > self.peak_reduction_db {
            self.peak_reduction_db = frame_peak_gr;
        }

        let gain_l = db_to_lin(-gr_l);
        let gain_r = db_to_lin(-gr_r);

        let low_l = self.left.low_delay.process(low_l_raw);
        let low_r = self.right.low_delay.process(low_r_raw);
        let high_l = self.left.high_delay.process(high_l_raw);
        let high_r = self.right.high_delay.process(high_r_raw);
        let dry_l = self.left.dry_delay.process(in_l);
        let dry_r = self.right.dry_delay.process(in_r);
        let sc_del_l = self.left.sidechain_delay.process(sc_l);
        let sc_del_r = self.right.sidechain_delay.process(sc_r);

        let proc_high_l = high_l * gain_l;
        let proc_high_r = high_r * gain_r;

        let (wet_l, wet_r) = match self.config.process_mode {
            ProcessMode::SplitBand => (low_l + proc_high_l, low_r + proc_high_r),
            ProcessMode::Wideband => (dry_l * gain_l, dry_r * gain_r),
        };

        let mix = self.mix_smoother.next(self.config.mix);
        let trim = self
            .trim_smoother
            .next(db_to_lin(self.config.output_trim_db));
        let bypass_blend = self
            .bypass_smoother
            .next(if self.bypassed { 1.0 } else { 0.0 });

        let normal_l = dry_l + (wet_l - dry_l) * mix;
        let normal_r = dry_r + (wet_r - dry_r) * mix;

        let (mon_l, mon_r) = match self.config.monitor_mode {
            MonitorMode::Output => (normal_l, normal_r),
            MonitorMode::HighBand => (proc_high_l, proc_high_r),
            MonitorMode::LowBand => (low_l, low_r),
            MonitorMode::Sidechain => (sc_del_l, sc_del_r),
            MonitorMode::Delta => (dry_l - wet_l, dry_r - wet_r),
        };

        let out_l = flush_denormal(sanitize_f64(
            (mon_l * (1.0 - bypass_blend) + dry_l * bypass_blend) * trim,
        ));
        let out_r = flush_denormal(sanitize_f64(
            (mon_r * (1.0 - bypass_blend) + dry_r * bypass_blend) * trim,
        ));
        self.processed_frames = self.processed_frames.saturating_add(1);
        (out_l, out_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), DeesserSplitError> {
        if left.len() != right.len() {
            return Err(DeesserSplitError::InvalidBufferSize);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> DeesserTelemetry {
        DeesserTelemetry {
            current_reduction_db_left: self.left.current_reduction_db,
            current_reduction_db_right: self.right.current_reduction_db,
            peak_reduction_db: self.peak_reduction_db,
            sidechain_level_db: self.last_sidechain_db,
            adaptive_threshold_db: self.last_adaptive_threshold_db,
            latency_samples: self.lookahead_samples,
            processed_frames: self.processed_frames,
            clamp_events: self.clamp_events,
            state_digest: self.compute_digest(),
        }
    }

    fn compute_digest(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv1a_u64(hash, self.processed_frames);
        hash = fnv1a_u64(hash, self.clamp_events);
        hash = fnv1a_u64(hash, self.lookahead_samples as u64);
        hash = fnv1a_f64(hash, self.left.current_reduction_db);
        hash = fnv1a_f64(hash, self.right.current_reduction_db);
        hash = fnv1a_f64(hash, self.peak_reduction_db);
        hash = fnv1a_f64(hash, self.last_sidechain_db);
        hash = fnv1a_f64(hash, self.last_adaptive_threshold_db);
        hash
    }
}

pub fn compute_gain_reduction_db(
    level_linear: f64,
    threshold_db: f64,
    ratio: f64,
    knee_db: f64,
    max_reduction_db: f64,
) -> (f64, bool) {
    let level = abs_f64(sanitize_f64(level_linear));
    if level <= EPSILON_FLOOR || ratio <= 1.0 || max_reduction_db <= 0.0 {
        return (0.0, false);
    }
    let level_db = lin_to_db(level);
    let over_db = level_db - threshold_db;
    let slope = 1.0 - 1.0 / ratio;
    let raw_reduction = if knee_db <= EPSILON_FLOOR {
        if over_db <= 0.0 { 0.0 } else { over_db * slope }
    } else {
        let half_knee = knee_db * 0.5;
        if over_db <= -half_knee {
            0.0
        } else if over_db >= half_knee {
            over_db * slope
        } else {
            let diff = over_db + half_knee;
            slope * (diff * diff) / (2.0 * knee_db)
        }
    };
    if raw_reduction > max_reduction_db {
        (max_reduction_db, true)
    } else if raw_reduction < 0.0 {
        (0.0, false)
    } else {
        (raw_reduction, false)
    }
}

fn build_detector_coeffs(config: &DeesserConfig) -> BiquadCoeffs {
    match config.detector_filter_kind {
        DetectorFilterKind::BandPass => BiquadCoeffs::bandpass_peak_zero_db(
            config.sample_rate_hz,
            config.detector_freq_hz,
            config.detector_q,
        ),
        DetectorFilterKind::HighPass => BiquadCoeffs::highpass(
            config.sample_rate_hz,
            config.detector_freq_hz,
            config.detector_q,
        ),
    }
}

fn update_detector_env(
    current: f64,
    sample_abs: f64,
    attack_coeff: f64,
    release_coeff: f64,
) -> f64 {
    let coeff = if sample_abs > current {
        attack_coeff
    } else {
        release_coeff
    };
    flush_denormal(sample_abs + coeff * (current - sample_abs))
}

fn compute_linked_detectors(env_l: f64, env_r: f64, mode: StereoLinkMode, link: f64) -> (f64, f64) {
    let clamped_link = clamp_f64(link, 0.0, 1.0);
    let linked = match mode {
        StereoLinkMode::Independent => return (env_l, env_r),
        StereoLinkMode::LinkedMax => {
            if env_l > env_r {
                env_l
            } else {
                env_r
            }
        }
        StereoLinkMode::LinkedRms => sqrt_f64(0.5 * (env_l * env_l + env_r * env_r)),
    };
    (
        env_l + (linked - env_l) * clamped_link,
        env_r + (linked - env_r) * clamped_link,
    )
}

fn smooth_gain_reduction(
    current_db: &mut f64,
    hold_counter: &mut usize,
    target_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
    hold_samples: usize,
) -> f64 {
    if target_db > *current_db {
        *hold_counter = hold_samples;
        *current_db = flush_denormal(target_db + attack_coeff * (*current_db - target_db));
    } else if *hold_counter > 0 {
        *hold_counter -= 1;
    } else {
        *current_db = flush_denormal(target_db + release_coeff * (*current_db - target_db));
    }
    if *current_db < 0.0 {
        *current_db = 0.0;
    }
    *current_db
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64, max_samples: usize) -> usize {
    if !ms.is_finite() || ms <= 0.0 || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 0;
    }
    let raw = ms * 0.001 * sample_rate_hz;
    if raw >= max_samples as f64 {
        max_samples
    } else {
        let truncated = raw as usize;
        let frac = raw - truncated as f64;
        let rounded = if frac >= 0.5 {
            truncated + 1
        } else {
            truncated
        };
        clamp_usize(rounded, 0, max_samples)
    }
}

fn time_coeff(sample_rate_hz: f64, time_ms: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= EPSILON_FLOOR {
        0.0
    } else {
        clamp_f64(exp_f64(-1.0 / samples), 0.0, 0.999_999)
    }
}

fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() { value } else { 0.0 }
}

fn flush_denormal(value: f64) -> f64 {
    if abs_f64(value) < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn abs_f64(value: f64) -> f64 {
    if value < 0.0 { -value } else { value }
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn clamp_usize(value: usize, min_val: usize, max_val: usize) -> usize {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn db_to_lin(db: f64) -> f64 {
    exp_f64(db * (LN_10 / 20.0))
}

fn lin_to_db(lin: f64) -> f64 {
    if lin <= EPSILON_FLOOR {
        -240.0
    } else {
        20.0 * ln_f64(lin) / LN_10
    }
}

fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 || !value.is_finite() {
        return 0.0;
    }
    let mut guess;
    if value > 1.0 {
        let mut scale = 1.0;
        let mut temp = value;
        while temp >= 4.0 {
            temp *= 0.25;
            scale *= 2.0;
        }
        guess = scale * (0.5 + 0.5 * temp);
    } else {
        let mut scale = 1.0;
        let mut temp = value;
        while temp < 0.25 {
            temp *= 4.0;
            scale *= 0.5;
        }
        guess = scale * (0.5 + 0.5 * temp);
    }
    let mut i = 0;
    while i < 8 {
        guess = 0.5 * (guess + value / guess);
        i += 1;
    }
    guess
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = clamp_f64(x, -80.0, 80.0);
    let n_f = clamped / LN_2;
    let n = if n_f >= 0.0 {
        (n_f + 0.5) as i32
    } else {
        (n_f - 0.5) as i32
    };
    let r = clamped - (n as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut k = 1;
    while k <= 14 {
        term *= r / (k as f64);
        sum += term;
        k += 1;
    }
    scale_pow2(sum, n)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -240.0;
    }
    let mut m = x;
    let mut k: i32 = 0;
    while m >= 2.0 {
        m *= 0.5;
        k += 1;
    }
    while m < 0.5 {
        m *= 2.0;
        k -= 1;
    }
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut term = y;
    let mut sum = y;
    let mut n = 1;
    while n <= 12 {
        term *= y2;
        sum += term / ((2 * n + 1) as f64);
        n += 1;
    }
    2.0 * sum + (k as f64) * LN_2
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle;
    let wraps = (x / TAU) as i64;
    x -= (wraps as f64) * TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    let half_pi = PI * 0.5;
    let mut cos_sign = 1.0;
    if x > half_pi {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -half_pi {
        x = -PI - x;
        cos_sign = -1.0;
    }
    let x2 = x * x;
    let sin_val = x
        * (1.0 - x2 / 6.0 + x2 * x2 / 120.0 - x2 * x2 * x2 / 5_040.0
            + x2 * x2 * x2 * x2 / 362_880.0
            - x2 * x2 * x2 * x2 * x2 / 39_916_800.0);
    let cos_val = cos_sign
        * (1.0 - x2 / 2.0 + x2 * x2 / 24.0 - x2 * x2 * x2 / 720.0 + x2 * x2 * x2 * x2 / 40_320.0
            - x2 * x2 * x2 * x2 * x2 / 3_628_800.0);
    (sin_val, cos_val)
}

fn scale_pow2(value: f64, exp: i32) -> f64 {
    let mut result = value;
    if exp > 0 {
        let mut i = 0;
        while i < exp {
            result *= 2.0;
            i += 1;
        }
    } else if exp < 0 {
        let mut i = 0;
        let limit = -exp;
        while i < limit {
            result *= 0.5;
            i += 1;
        }
    }
    result
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut idx = 0;
    while idx < bytes.len() {
        hash ^= bytes[idx] as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
        idx += 1;
    }
    hash
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 {
        0.0
    } else {
        sanitize_f64(value)
    };
    fnv1a_u64(hash, normalized.to_bits())
}
