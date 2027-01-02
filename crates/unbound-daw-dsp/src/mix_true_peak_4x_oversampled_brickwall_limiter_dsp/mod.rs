#![cfg_attr(not(test), no_std)]

use core::fmt;

const MAX_CHANNELS: usize = 6;
const OVERSAMPLING_FACTOR: usize = 4;
const TAPS_PER_PHASE: usize = 12;
const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const DEFAULT_LOOKAHEAD_SAMPLES: usize = 64;
const MIN_LOOKAHEAD_SAMPLES: usize = 4;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_CEILING_DBTP: f64 = -1.0;
const MIN_CEILING_DBTP: f64 = -36.0;
const MAX_CEILING_DBTP: f64 = 0.0;
const DEFAULT_INPUT_GAIN_DB: f64 = 0.0;
const MIN_INPUT_GAIN_DB: f64 = -24.0;
const MAX_INPUT_GAIN_DB: f64 = 36.0;
const DEFAULT_ATTACK_MS: f64 = 1.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 50.0;
const DEFAULT_HOLD_MS: f64 = 2.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 200.0;
const DEFAULT_RELEASE_MS: f64 = 80.0;
const MIN_RELEASE_MS: f64 = 5.0;
const MAX_RELEASE_MS: f64 = 2_000.0;
const DEFAULT_SLOW_RELEASE_MS: f64 = 400.0;
const DEFAULT_KNEE_DB: f64 = 0.5;
const MAX_KNEE_DB: f64 = 12.0;
const DEFAULT_STEREO_LINK: f64 = 1.0;
const SILENCE_DB_FLOOR: f64 = -160.0;
const SILENCE_LINEAR_FLOOR: f64 = 1.0e-8;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const CEILING_GUARD_MARGIN: f64 = 0.999_99;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_10: f64 = 0.434_294_481_903_251_8;
const TWO_PI: f64 = 6.283_185_307_179_586;
const GR_HISTOGRAM_BINS: usize = 8;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const DC_BLOCKER_CUTOFF_HZ: f64 = 5.0;

const ITU_BS1770_PHASE_TAPS: [[f64; TAPS_PER_PHASE]; OVERSAMPLING_FACTOR] = [
    [
        0.001_708_984_375_0,
        0.010_986_328_125_0,
        -0.019_653_320_312_5,
        0.033_203_125_000_0,
        -0.059_448_242_187_5,
        0.137_329_101_562_5,
        0.972_167_968_750_0,
        -0.102_294_921_875_0,
        0.047_607_421_875_0,
        -0.026_611_328_125_0,
        0.014_892_578_125_0,
        -0.008_300_781_250_0,
    ],
    [
        -0.029_174_804_687_5,
        0.029_296_875_000_0,
        -0.051_757_812_500_0,
        0.089_111_328_125_0,
        -0.166_503_906_250_0,
        0.465_087_890_625_0,
        0.779_785_156_250_0,
        -0.200_317_382_812_5,
        0.101_562_500_000_0,
        -0.058_227_539_062_5,
        0.033_081_054_687_5,
        -0.018_920_898_437_5,
    ],
    [
        -0.018_920_898_437_5,
        0.033_081_054_687_5,
        -0.058_227_539_062_5,
        0.101_562_500_000_0,
        -0.200_317_382_812_5,
        0.779_785_156_250_0,
        0.465_087_890_625_0,
        -0.166_503_906_250_0,
        0.089_111_328_125_0,
        -0.051_757_812_500_0,
        0.029_296_875_000_0,
        -0.029_174_804_687_5,
    ],
    [
        -0.008_300_781_250_0,
        0.014_892_578_125_0,
        -0.026_611_328_125_0,
        0.047_607_421_875_0,
        -0.102_294_921_875_0,
        0.972_167_968_750_0,
        0.137_329_101_562_5,
        -0.059_448_242_187_5,
        0.033_203_125_000_0,
        -0.019_653_320_312_5,
        0.010_986_328_125_0,
        0.001_708_984_375_0,
    ],
];

const GR_BIN_BOUNDS_DB: [f64; GR_HISTOGRAM_BINS] = [0.1, 0.5, 1.0, 2.0, 4.0, 6.0, 9.0, 12.0];

pub const fn max_supported_channels() -> usize {
    MAX_CHANNELS
}

pub const fn max_supported_lookahead() -> usize {
    MAX_LOOKAHEAD_SAMPLES
}

pub const fn oversampling_factor_4x() -> usize {
    OVERSAMPLING_FACTOR
}

pub const fn polyphase_taps_per_phase() -> usize {
    TAPS_PER_PHASE
}

pub const fn default_ceiling_dbtp() -> f64 {
    DEFAULT_CEILING_DBTP
}

pub const fn default_sample_rate_hz() -> f64 {
    DEFAULT_SAMPLE_RATE_HZ
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterError {
    InvalidSampleRate,
    InvalidCeilingDbtp,
    InvalidInputGainDb,
    InvalidAttackMs,
    InvalidHoldMs,
    InvalidReleaseMs,
    InvalidSlowReleaseMs,
    InvalidLookaheadSamples,
    InvalidChannelCount,
    InvalidStereoLink,
    InvalidKneeDb,
    BufferLengthMismatch,
    EmptyBuffer,
    NonFiniteParameter,
}

impl LimiterError {
    pub const fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率超出允许范围（8000 Hz 至 384000 Hz）",
            Self::InvalidCeilingDbtp => "真峰值天花板超出允许范围（-36.0 dBTP 至 0.0 dBTP）",
            Self::InvalidInputGainDb => "输入增益超出允许范围（-24.0 dB 至 +36.0 dB）",
            Self::InvalidAttackMs => "起音时间超出允许范围（0.05 ms 至 50.0 ms）",
            Self::InvalidHoldMs => "保持时间超出允许范围（0.0 ms 至 200.0 ms）",
            Self::InvalidReleaseMs => "释放时间超出允许范围（5.0 ms 至 2000.0 ms）",
            Self::InvalidSlowReleaseMs => "慢速释放时间必须大于或等于主释放时间且不超过 4000.0 ms",
            Self::InvalidLookaheadSamples => "前瞻采样数超出固定缓冲区范围（4 至 512 采样）",
            Self::InvalidChannelCount => "声道数量超出支持范围（1 至 6 声道）",
            Self::InvalidStereoLink => "立体声联动系数必须在 0.0 至 1.0 之间",
            Self::InvalidKneeDb => "软拐点宽度必须在 0.0 dB 至 12.0 dB 之间",
            Self::BufferLengthMismatch => "输入与输出音频缓冲区长度或声道数不匹配",
            Self::EmptyBuffer => "音频处理缓冲区不能为空",
            Self::NonFiniteParameter => "参数包含非有限浮点值（NaN 或无穷大）",
        }
    }
}

impl fmt::Display for LimiterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    MidSide,
    Quad,
    Surround51,
}

impl ChannelLayout {
    pub const fn channels(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::MidSide => 2,
            Self::Quad => 4,
            Self::Surround51 => 6,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::MidSide => "中侧声道",
            Self::Quad => "四声道",
            Self::Surround51 => "5.1 环绕声",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OversamplingMode {
    X4ItuBs1770,
    X4NormalizedUnity,
}

impl OversamplingMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::X4ItuBs1770 => "4 倍过采样 ITU-R BS.1770-4 标准多相 FIR",
            Self::X4NormalizedUnity => "4 倍过采样单位直流增益归一化 FIR",
        }
    }

    pub const fn factor(self) -> usize {
        OVERSAMPLING_FACTOR
    }

    pub const fn group_delay_samples(self) -> usize {
        TAPS_PER_PHASE / 2
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseCurveMode {
    Linear,
    Exponential,
    ProgramDependent,
    AdaptiveDualStage,
}

impl ReleaseCurveMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性释放",
            Self::Exponential => "指数释放",
            Self::ProgramDependent => "程序自适应释放",
            Self::AdaptiveDualStage => "双阶段自适应释放",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkMode {
    Unlinked,
    StereoLinked,
    WeightedMidSide,
    MaxAcrossChannels,
}

impl LinkMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Unlinked => "独立声道",
            Self::StereoLinked => "立体声联动",
            Self::WeightedMidSide => "中侧加权联动",
            Self::MaxAcrossChannels => "全声道峰值联动",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SoftClipMode {
    Bypass,
    TanhSoft,
    CubicKnee,
    HardClipOnly,
}

impl SoftClipMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Bypass => "关闭软削波",
            Self::TanhSoft => "双曲正切软削波",
            Self::CubicKnee => "三次多项式软拐点",
            Self::HardClipOnly => "纯砖墙硬限幅",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LimiterPreset {
    StreamingMinus1Dbtp,
    BroadcastMinus2Dbtp,
    CdMasterMinus01Dbtp,
    VinylPreMaster,
    PodcastVoice,
    TransparentBus,
}

impl LimiterPreset {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::StreamingMinus1Dbtp => "流媒体母带（-1.0 dBTP）",
            Self::BroadcastMinus2Dbtp => "广播电视规范（-2.0 dBTP）",
            Self::CdMasterMinus01Dbtp => "CD 母带（-0.1 dBTP）",
            Self::VinylPreMaster => "黑胶预母带（-1.5 dBTP）",
            Self::PodcastVoice => "播客人声（-1.5 dBTP）",
            Self::TransparentBus => "透明总线限制（-0.5 dBTP）",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterConfig {
    pub sample_rate_hz: f64,
    pub layout: ChannelLayout,
    pub oversampling_mode: OversamplingMode,
    pub ceiling_dbtp: f64,
    pub input_gain_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub slow_release_ms: f64,
    pub release_mode: ReleaseCurveMode,
    pub lookahead_samples: usize,
    pub link_mode: LinkMode,
    pub stereo_link: f64,
    pub knee_db: f64,
    pub soft_clip_mode: SoftClipMode,
    pub dc_blocker_enabled: bool,
    pub post_verify_enabled: bool,
    pub bypassed: bool,
}

impl Default for LimiterConfig {
    fn default() -> Self {
        Self::default_stereo_48k()
    }
}

impl LimiterConfig {
    pub const fn default_stereo_48k() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            layout: ChannelLayout::Stereo,
            oversampling_mode: OversamplingMode::X4ItuBs1770,
            ceiling_dbtp: DEFAULT_CEILING_DBTP,
            input_gain_db: DEFAULT_INPUT_GAIN_DB,
            attack_ms: DEFAULT_ATTACK_MS,
            hold_ms: DEFAULT_HOLD_MS,
            release_ms: DEFAULT_RELEASE_MS,
            slow_release_ms: DEFAULT_SLOW_RELEASE_MS,
            release_mode: ReleaseCurveMode::AdaptiveDualStage,
            lookahead_samples: DEFAULT_LOOKAHEAD_SAMPLES,
            link_mode: LinkMode::MaxAcrossChannels,
            stereo_link: DEFAULT_STEREO_LINK,
            knee_db: DEFAULT_KNEE_DB,
            soft_clip_mode: SoftClipMode::HardClipOnly,
            dc_blocker_enabled: false,
            post_verify_enabled: true,
            bypassed: false,
        }
    }

    pub fn from_preset(preset: LimiterPreset, sample_rate_hz: f64) -> Result<Self, LimiterError> {
        if !sample_rate_hz.is_finite() {
            return Err(LimiterError::NonFiniteParameter);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(LimiterError::InvalidSampleRate);
        }
        let mut cfg = Self::default_stereo_48k();
        cfg.sample_rate_hz = sample_rate_hz;
        match preset {
            LimiterPreset::StreamingMinus1Dbtp => {
                cfg.ceiling_dbtp = -1.0;
                cfg.attack_ms = 1.0;
                cfg.hold_ms = 2.0;
                cfg.release_ms = 90.0;
                cfg.slow_release_ms = 420.0;
                cfg.release_mode = ReleaseCurveMode::AdaptiveDualStage;
                cfg.lookahead_samples = clamp_usize(ms_to_samples(1.5, sample_rate_hz), 16, 256);
                cfg.soft_clip_mode = SoftClipMode::HardClipOnly;
            }
            LimiterPreset::BroadcastMinus2Dbtp => {
                cfg.ceiling_dbtp = -2.0;
                cfg.attack_ms = 0.8;
                cfg.hold_ms = 4.0;
                cfg.release_ms = 120.0;
                cfg.slow_release_ms = 550.0;
                cfg.release_mode = ReleaseCurveMode::ProgramDependent;
                cfg.lookahead_samples = clamp_usize(ms_to_samples(2.0, sample_rate_hz), 24, 320);
                cfg.soft_clip_mode = SoftClipMode::HardClipOnly;
            }
            LimiterPreset::CdMasterMinus01Dbtp => {
                cfg.ceiling_dbtp = -0.1;
                cfg.attack_ms = 0.5;
                cfg.hold_ms = 1.5;
                cfg.release_ms = 65.0;
                cfg.slow_release_ms = 320.0;
                cfg.release_mode = ReleaseCurveMode::AdaptiveDualStage;
                cfg.lookahead_samples = clamp_usize(ms_to_samples(1.2, sample_rate_hz), 16, 256);
                cfg.soft_clip_mode = SoftClipMode::TanhSoft;
            }
            LimiterPreset::VinylPreMaster => {
                cfg.ceiling_dbtp = -1.5;
                cfg.attack_ms = 2.0;
                cfg.hold_ms = 3.0;
                cfg.release_ms = 150.0;
                cfg.slow_release_ms = 600.0;
                cfg.release_mode = ReleaseCurveMode::Exponential;
                cfg.lookahead_samples = clamp_usize(ms_to_samples(2.5, sample_rate_hz), 24, 384);
                cfg.dc_blocker_enabled = true;
                cfg.soft_clip_mode = SoftClipMode::CubicKnee;
            }
            LimiterPreset::PodcastVoice => {
                cfg.layout = ChannelLayout::Mono;
                cfg.ceiling_dbtp = -1.5;
                cfg.attack_ms = 0.7;
                cfg.hold_ms = 3.0;
                cfg.release_ms = 100.0;
                cfg.slow_release_ms = 400.0;
                cfg.release_mode = ReleaseCurveMode::ProgramDependent;
                cfg.lookahead_samples = clamp_usize(ms_to_samples(1.5, sample_rate_hz), 16, 256);
                cfg.dc_blocker_enabled = true;
                cfg.soft_clip_mode = SoftClipMode::HardClipOnly;
            }
            LimiterPreset::TransparentBus => {
                cfg.ceiling_dbtp = -0.5;
                cfg.attack_ms = 1.5;
                cfg.hold_ms = 1.0;
                cfg.release_ms = 110.0;
                cfg.slow_release_ms = 480.0;
                cfg.release_mode = ReleaseCurveMode::AdaptiveDualStage;
                cfg.lookahead_samples = clamp_usize(ms_to_samples(2.0, sample_rate_hz), 24, 320);
                cfg.soft_clip_mode = SoftClipMode::HardClipOnly;
            }
        }
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn validate(&self) -> Result<(), LimiterError> {
        if !self.sample_rate_hz.is_finite()
            || !self.ceiling_dbtp.is_finite()
            || !self.input_gain_db.is_finite()
            || !self.attack_ms.is_finite()
            || !self.hold_ms.is_finite()
            || !self.release_ms.is_finite()
            || !self.slow_release_ms.is_finite()
            || !self.stereo_link.is_finite()
            || !self.knee_db.is_finite()
        {
            return Err(LimiterError::NonFiniteParameter);
        }
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(LimiterError::InvalidSampleRate);
        }
        let ch = self.layout.channels();
        if ch == 0 || ch > MAX_CHANNELS {
            return Err(LimiterError::InvalidChannelCount);
        }
        if !(MIN_CEILING_DBTP..=MAX_CEILING_DBTP).contains(&self.ceiling_dbtp) {
            return Err(LimiterError::InvalidCeilingDbtp);
        }
        if !(MIN_INPUT_GAIN_DB..=MAX_INPUT_GAIN_DB).contains(&self.input_gain_db) {
            return Err(LimiterError::InvalidInputGainDb);
        }
        if !(MIN_ATTACK_MS..=MAX_ATTACK_MS).contains(&self.attack_ms) {
            return Err(LimiterError::InvalidAttackMs);
        }
        if !(MIN_HOLD_MS..=MAX_HOLD_MS).contains(&self.hold_ms) {
            return Err(LimiterError::InvalidHoldMs);
        }
        if !(MIN_RELEASE_MS..=MAX_RELEASE_MS).contains(&self.release_ms) {
            return Err(LimiterError::InvalidReleaseMs);
        }
        if self.slow_release_ms < self.release_ms || self.slow_release_ms > 4_000.0 {
            return Err(LimiterError::InvalidSlowReleaseMs);
        }
        if !(MIN_LOOKAHEAD_SAMPLES..=MAX_LOOKAHEAD_SAMPLES).contains(&self.lookahead_samples) {
            return Err(LimiterError::InvalidLookaheadSamples);
        }
        if !(0.0..=1.0).contains(&self.stereo_link) {
            return Err(LimiterError::InvalidStereoLink);
        }
        if !(0.0..=MAX_KNEE_DB).contains(&self.knee_db) {
            return Err(LimiterError::InvalidKneeDb);
        }
        Ok(())
    }

    pub const fn latency_samples(&self) -> usize {
        self.lookahead_samples
    }

    pub fn summary(&self) -> LimiterConfigSummary {
        let ceiling_lin = db_to_linear(self.ceiling_dbtp);
        let input_gain_lin = db_to_linear(self.input_gain_db);
        let attack_coeff = one_pole_coeff(self.attack_ms, self.sample_rate_hz);
        let release_coeff = one_pole_coeff(self.release_ms, self.sample_rate_hz);
        let slow_release_coeff = one_pole_coeff(self.slow_release_ms, self.sample_rate_hz);
        let hold_samples = ms_to_samples(self.hold_ms, self.sample_rate_hz);
        LimiterConfigSummary {
            ceiling_lin,
            input_gain_lin,
            attack_coeff,
            release_coeff,
            slow_release_coeff,
            hold_samples,
            latency_samples: self.lookahead_samples,
            latency_ms: samples_to_ms(self.lookahead_samples, self.sample_rate_hz),
            config_hash: fnv1a_hash_config(self),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterConfigSummary {
    pub ceiling_lin: f64,
    pub input_gain_lin: f64,
    pub attack_coeff: f64,
    pub release_coeff: f64,
    pub slow_release_coeff: f64,
    pub hold_samples: usize,
    pub latency_samples: usize,
    pub latency_ms: f64,
    pub config_hash: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseGainStats {
    pub phase_dc_gains: [f64; OVERSAMPLING_FACTOR],
    pub max_dc_deviation: f64,
    pub symmetry_error: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakPhaseRecord {
    pub channel: usize,
    pub phase: usize,
    pub peak_linear: f64,
    pub peak_dbtp: f64,
    pub inter_sample: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameOutcome {
    pub input_true_peak_dbtp: f64,
    pub output_true_peak_dbtp: f64,
    pub max_gain_reduction_db: f64,
    pub current_gain_lin: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockReport {
    pub frames_processed: usize,
    pub peak_input_dbtp: f64,
    pub peak_output_dbtp: f64,
    pub max_gain_reduction_db: f64,
    pub clamp_count: u64,
    pub non_finite_sanitized: u64,
    pub latency_samples: usize,
    pub ceiling_violated: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LimiterTelemetry {
    pub total_frames: u64,
    pub peak_input_lin: f64,
    pub peak_output_lin: f64,
    pub peak_true_peak_out_lin: f64,
    pub current_gr_db: f64,
    pub max_gr_db: f64,
    pub average_gr_db: f64,
    pub clamp_events: u64,
    pub inter_sample_events: u64,
    pub non_finite_events: u64,
    pub hold_active_frames: u64,
    pub crest_factor_db: f64,
}

impl Default for LimiterTelemetry {
    fn default() -> Self {
        Self::new()
    }
}

impl LimiterTelemetry {
    pub const fn new() -> Self {
        Self {
            total_frames: 0,
            peak_input_lin: 0.0,
            peak_output_lin: 0.0,
            peak_true_peak_out_lin: 0.0,
            current_gr_db: 0.0,
            max_gr_db: 0.0,
            average_gr_db: 0.0,
            clamp_events: 0,
            inter_sample_events: 0,
            non_finite_events: 0,
            hold_active_frames: 0,
            crest_factor_db: 0.0,
        }
    }

    pub fn peak_input_dbtp(&self) -> f64 {
        linear_to_db(self.peak_input_lin)
    }

    pub fn peak_output_dbtp(&self) -> f64 {
        linear_to_db(self.peak_true_peak_out_lin)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainReductionMeter {
    pub instant_db: f64,
    pub peak_hold_db: f64,
    pub normalized_0_to_1: f64,
    pub status_zh: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ComplianceCheck {
    pub target_ceiling_dbtp: f64,
    pub measured_peak_dbtp: f64,
    pub margin_db: f64,
    pub passed: bool,
    pub status_zh: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HistogramBin {
    pub upper_bound_db: f64,
    pub count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainReductionHistogram {
    pub bins: [HistogramBin; GR_HISTOGRAM_BINS],
    pub total_samples: u64,
}

impl Default for GainReductionHistogram {
    fn default() -> Self {
        Self::new()
    }
}

impl GainReductionHistogram {
    pub const fn new() -> Self {
        Self {
            bins: [
                HistogramBin {
                    upper_bound_db: GR_BIN_BOUNDS_DB[0],
                    count: 0,
                },
                HistogramBin {
                    upper_bound_db: GR_BIN_BOUNDS_DB[1],
                    count: 0,
                },
                HistogramBin {
                    upper_bound_db: GR_BIN_BOUNDS_DB[2],
                    count: 0,
                },
                HistogramBin {
                    upper_bound_db: GR_BIN_BOUNDS_DB[3],
                    count: 0,
                },
                HistogramBin {
                    upper_bound_db: GR_BIN_BOUNDS_DB[4],
                    count: 0,
                },
                HistogramBin {
                    upper_bound_db: GR_BIN_BOUNDS_DB[5],
                    count: 0,
                },
                HistogramBin {
                    upper_bound_db: GR_BIN_BOUNDS_DB[6],
                    count: 0,
                },
                HistogramBin {
                    upper_bound_db: GR_BIN_BOUNDS_DB[7],
                    count: 0,
                },
            ],
            total_samples: 0,
        }
    }

    pub fn record(&mut self, gr_db: f64) {
        let abs_gr = abs_f64(sanitize_sample(gr_db));
        let mut i = 0usize;
        let mut placed = false;
        while i < GR_HISTOGRAM_BINS {
            if abs_gr <= GR_BIN_BOUNDS_DB[i] {
                self.bins[i].count = self.bins[i].count.saturating_add(1);
                placed = true;
                break;
            }
            i += 1;
        }
        if !placed {
            let last = GR_HISTOGRAM_BINS - 1;
            self.bins[last].count = self.bins[last].count.saturating_add(1);
        }
        self.total_samples = self.total_samples.saturating_add(1);
    }

    pub fn reset(&mut self) {
        let mut i = 0usize;
        while i < GR_HISTOGRAM_BINS {
            self.bins[i].count = 0;
            i += 1;
        }
        self.total_samples = 0;
    }

    pub fn bin_ratio(&self, index: usize) -> f64 {
        if index >= GR_HISTOGRAM_BINS || self.total_samples == 0 {
            return 0.0;
        }
        self.bins[index].count as f64 / self.total_samples as f64
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ItuBs1770Polyphase4xDetector {
    kernels: [[f64; TAPS_PER_PHASE]; OVERSAMPLING_FACTOR],
    history: [f64; TAPS_PER_PHASE],
    write_index: usize,
    last_peak_phase: usize,
    last_peak_linear: f64,
    last_inter_sample: bool,
}

impl Default for ItuBs1770Polyphase4xDetector {
    fn default() -> Self {
        Self::new(OversamplingMode::X4ItuBs1770)
    }
}

impl ItuBs1770Polyphase4xDetector {
    pub fn new(mode: OversamplingMode) -> Self {
        let kernels = match mode {
            OversamplingMode::X4ItuBs1770 => ITU_BS1770_PHASE_TAPS,
            OversamplingMode::X4NormalizedUnity => build_unity_normalized_taps(),
        };
        Self {
            kernels,
            history: [0.0; TAPS_PER_PHASE],
            write_index: 0,
            last_peak_phase: 0,
            last_peak_linear: 0.0,
            last_inter_sample: false,
        }
    }

    pub fn reset(&mut self) {
        self.history = [0.0; TAPS_PER_PHASE];
        self.write_index = 0;
        self.last_peak_phase = 0;
        self.last_peak_linear = 0.0;
        self.last_inter_sample = false;
    }

    pub fn process_sample_phases(&mut self, sample: f64) -> [f64; OVERSAMPLING_FACTOR] {
        let clean = sanitize_sample(sample);
        self.history[self.write_index] = clean;

        let mut out = [0.0_f64; OVERSAMPLING_FACTOR];
        let mut max_abs = 0.0_f64;
        let mut best_phase = 0usize;
        let mut phase = 0usize;
        while phase < OVERSAMPLING_FACTOR {
            let kernel = &self.kernels[phase];
            let mut acc = 0.0_f64;
            let mut idx = self.write_index;
            let mut tap = 0usize;
            while tap < TAPS_PER_PHASE {
                acc += self.history[idx] * kernel[tap];
                if idx == 0 {
                    idx = TAPS_PER_PHASE - 1;
                } else {
                    idx -= 1;
                }
                tap += 1;
            }
            let val = flush_denormal(acc);
            out[phase] = val;
            let mag = abs_f64(val);
            if mag > max_abs {
                max_abs = mag;
                best_phase = phase;
            }
            phase += 1;
        }

        let center_idx =
            (self.write_index + TAPS_PER_PHASE - (TAPS_PER_PHASE / 2)) % TAPS_PER_PHASE;
        let center_mag = abs_f64(self.history[center_idx]);
        let direct_mag = abs_f64(clean);
        let ref_sample_mag = max_f64(center_mag, direct_mag);

        self.last_peak_phase = best_phase;
        self.last_peak_linear = max_f64(max_abs, ref_sample_mag);
        self.last_inter_sample = max_abs > ref_sample_mag + 1.0e-6;

        self.write_index += 1;
        if self.write_index >= TAPS_PER_PHASE {
            self.write_index = 0;
        }

        out
    }

    pub fn process_sample(&mut self, sample: f64) -> f64 {
        let _ = self.process_sample_phases(sample);
        self.last_peak_linear
    }

    pub const fn last_peak_phase(&self) -> usize {
        self.last_peak_phase
    }

    pub const fn last_peak_linear(&self) -> f64 {
        self.last_peak_linear
    }

    pub const fn last_inter_sample(&self) -> bool {
        self.last_inter_sample
    }

    pub fn phase_gain_stats(&self) -> PhaseGainStats {
        let mut dc_gains = [0.0_f64; OVERSAMPLING_FACTOR];
        let mut max_dev = 0.0_f64;
        let mut phase = 0usize;
        while phase < OVERSAMPLING_FACTOR {
            let mut sum = 0.0_f64;
            let mut tap = 0usize;
            while tap < TAPS_PER_PHASE {
                sum += self.kernels[phase][tap];
                tap += 1;
            }
            dc_gains[phase] = sum;
            let dev = abs_f64(sum - 1.0);
            if dev > max_dev {
                max_dev = dev;
            }
            phase += 1;
        }

        let mut sym_err = 0.0_f64;
        let mut tap = 0usize;
        while tap < TAPS_PER_PHASE {
            let e03 = abs_f64(self.kernels[0][tap] - self.kernels[3][TAPS_PER_PHASE - 1 - tap]);
            let e12 = abs_f64(self.kernels[1][tap] - self.kernels[2][TAPS_PER_PHASE - 1 - tap]);
            let local = max_f64(e03, e12);
            if local > sym_err {
                sym_err = local;
            }
            tap += 1;
        }

        PhaseGainStats {
            phase_dc_gains: dc_gains,
            max_dc_deviation: max_dev,
            symmetry_error: sym_err,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct MultiChannelTruePeakDetector {
    detectors: [ItuBs1770Polyphase4xDetector; MAX_CHANNELS],
    channel_count: usize,
    peak_hold_lin: [f64; MAX_CHANNELS],
    last_record: PeakPhaseRecord,
}

impl MultiChannelTruePeakDetector {
    pub fn new(channel_count: usize, mode: OversamplingMode) -> Result<Self, LimiterError> {
        if channel_count == 0 || channel_count > MAX_CHANNELS {
            return Err(LimiterError::InvalidChannelCount);
        }
        let det = ItuBs1770Polyphase4xDetector::new(mode);
        Ok(Self {
            detectors: [det; MAX_CHANNELS],
            channel_count,
            peak_hold_lin: [0.0; MAX_CHANNELS],
            last_record: PeakPhaseRecord {
                channel: 0,
                phase: 0,
                peak_linear: 0.0,
                peak_dbtp: SILENCE_DB_FLOOR,
                inter_sample: false,
            },
        })
    }

    pub fn reset(&mut self) {
        let mut ch = 0usize;
        while ch < MAX_CHANNELS {
            self.detectors[ch].reset();
            self.peak_hold_lin[ch] = 0.0;
            ch += 1;
        }
        self.last_record = PeakPhaseRecord {
            channel: 0,
            phase: 0,
            peak_linear: 0.0,
            peak_dbtp: SILENCE_DB_FLOOR,
            inter_sample: false,
        };
    }

    pub fn process_frame(&mut self, frame: &[f64], out_peaks: &mut [f64; MAX_CHANNELS]) -> f64 {
        let count = min_usize(self.channel_count, frame.len());
        let mut global_max = 0.0_f64;
        let mut best_ch = 0usize;
        let mut best_phase = 0usize;
        let mut any_isp = false;

        let mut ch = 0usize;
        while ch < count {
            let peak = self.detectors[ch].process_sample(frame[ch]);
            out_peaks[ch] = peak;
            if peak > self.peak_hold_lin[ch] {
                self.peak_hold_lin[ch] = peak;
            }
            if self.detectors[ch].last_inter_sample() {
                any_isp = true;
            }
            if peak > global_max {
                global_max = peak;
                best_ch = ch;
                best_phase = self.detectors[ch].last_peak_phase();
            }
            ch += 1;
        }
        while ch < MAX_CHANNELS {
            out_peaks[ch] = 0.0;
            ch += 1;
        }

        self.last_record = PeakPhaseRecord {
            channel: best_ch,
            phase: best_phase,
            peak_linear: global_max,
            peak_dbtp: linear_to_db(global_max),
            inter_sample: any_isp,
        };
        global_max
    }

    pub const fn last_record(&self) -> PeakPhaseRecord {
        self.last_record
    }

    pub fn phase_gain_stats(&self) -> PhaseGainStats {
        self.detectors[0].phase_gain_stats()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SlidingMaxWindow {
    values: [f64; MAX_LOOKAHEAD_SAMPLES],
    indices: [u64; MAX_LOOKAHEAD_SAMPLES],
    head: usize,
    tail: usize,
    count: usize,
    window_len: usize,
    cursor: u64,
}

impl Default for SlidingMaxWindow {
    fn default() -> Self {
        Self::new(DEFAULT_LOOKAHEAD_SAMPLES)
    }
}

impl SlidingMaxWindow {
    pub fn new(window_len: usize) -> Self {
        let clamped = clamp_usize(window_len, 1, MAX_LOOKAHEAD_SAMPLES);
        Self {
            values: [0.0; MAX_LOOKAHEAD_SAMPLES],
            indices: [0; MAX_LOOKAHEAD_SAMPLES],
            head: 0,
            tail: 0,
            count: 0,
            window_len: clamped,
            cursor: 0,
        }
    }

    pub fn reset(&mut self) {
        self.values = [0.0; MAX_LOOKAHEAD_SAMPLES];
        self.indices = [0; MAX_LOOKAHEAD_SAMPLES];
        self.head = 0;
        self.tail = 0;
        self.count = 0;
        self.cursor = 0;
    }

    pub fn set_window_len(&mut self, window_len: usize) {
        let clamped = clamp_usize(window_len, 1, MAX_LOOKAHEAD_SAMPLES);
        if clamped != self.window_len {
            self.window_len = clamped;
            self.reset();
        }
    }

    pub const fn window_len(&self) -> usize {
        self.window_len
    }

    pub fn push(&mut self, sample: f64) -> f64 {
        let val = abs_f64(sanitize_sample(sample));
        let idx = self.cursor;
        self.cursor = self.cursor.wrapping_add(1);

        while self.count > 0 {
            let back = if self.tail == 0 {
                MAX_LOOKAHEAD_SAMPLES - 1
            } else {
                self.tail - 1
            };
            if self.values[back] <= val {
                self.tail = back;
                self.count -= 1;
            } else {
                break;
            }
        }

        self.values[self.tail] = val;
        self.indices[self.tail] = idx;
        self.tail += 1;
        if self.tail >= MAX_LOOKAHEAD_SAMPLES {
            self.tail = 0;
        }
        self.count += 1;

        let span = self.window_len as u64;
        while self.count > 0 {
            let age = idx.wrapping_sub(self.indices[self.head]);
            if age >= span {
                self.head += 1;
                if self.head >= MAX_LOOKAHEAD_SAMPLES {
                    self.head = 0;
                }
                self.count -= 1;
            } else {
                break;
            }
        }

        if self.count == 0 {
            val
        } else {
            self.values[self.head]
        }
    }

    pub fn current_max(&self) -> f64 {
        if self.count == 0 {
            0.0
        } else {
            self.values[self.head]
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AudioLookaheadDelayLine {
    buffers: [[f64; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
    write_pos: usize,
    delay_len: usize,
}

impl AudioLookaheadDelayLine {
    pub fn new(delay_len: usize) -> Self {
        let clamped = clamp_usize(delay_len, 1, MAX_LOOKAHEAD_SAMPLES);
        Self {
            buffers: [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS],
            write_pos: 0,
            delay_len: clamped,
        }
    }

    pub fn reset(&mut self) {
        self.buffers = [[0.0; MAX_LOOKAHEAD_SAMPLES]; MAX_CHANNELS];
        self.write_pos = 0;
    }

    pub fn set_delay_len(&mut self, delay_len: usize) {
        let clamped = clamp_usize(delay_len, 1, MAX_LOOKAHEAD_SAMPLES);
        if clamped != self.delay_len {
            self.delay_len = clamped;
            self.reset();
        }
    }

    pub const fn delay_len(&self) -> usize {
        self.delay_len
    }

    pub fn push_and_pop(&mut self, input: &[f64; MAX_CHANNELS], output: &mut [f64; MAX_CHANNELS]) {
        let read_pos = self.write_pos;
        let mut ch = 0usize;
        while ch < MAX_CHANNELS {
            output[ch] = self.buffers[ch][read_pos];
            self.buffers[ch][self.write_pos] = sanitize_sample(input[ch]);
            ch += 1;
        }
        self.write_pos += 1;
        if self.write_pos >= self.delay_len {
            self.write_pos = 0;
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DcBlocker {
    coeff: f64,
    prev_in: f64,
    prev_out: f64,
}

impl DcBlocker {
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let coeff = exp_f64(-TWO_PI * DC_BLOCKER_CUTOFF_HZ / sr);
        Self {
            coeff: clamp_f64(coeff, 0.9, 0.999_9),
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    pub fn process(&mut self, x: f64) -> f64 {
        let clean = sanitize_sample(x);
        let y = flush_denormal(clean - self.prev_in + self.coeff * self.prev_out);
        self.prev_in = clean;
        self.prev_out = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct GainEnvelopeState {
    current_gain: f64,
    fast_release_gain: f64,
    slow_release_gain: f64,
    hold_counter: usize,
    hold_samples: usize,
    attack_coeff: f64,
    release_coeff: f64,
    slow_release_coeff: f64,
    linear_release_step: f64,
    rms_energy: f64,
    rms_coeff: f64,
    release_mode: ReleaseCurveMode,
    peak_gr_hold_db: f64,
}

impl GainEnvelopeState {
    fn from_config(cfg: &LimiterConfig) -> Self {
        let attack_coeff = one_pole_coeff(cfg.attack_ms, cfg.sample_rate_hz);
        let release_coeff = one_pole_coeff(cfg.release_ms, cfg.sample_rate_hz);
        let slow_release_coeff = one_pole_coeff(cfg.slow_release_ms, cfg.sample_rate_hz);
        let hold_samples = ms_to_samples(cfg.hold_ms, cfg.sample_rate_hz);
        let release_samples = max_f64(1.0, cfg.release_ms * 0.001 * cfg.sample_rate_hz);
        let linear_release_step = 1.0 / release_samples;
        let rms_coeff = one_pole_coeff(50.0, cfg.sample_rate_hz);
        Self {
            current_gain: 1.0,
            fast_release_gain: 1.0,
            slow_release_gain: 1.0,
            hold_counter: 0,
            hold_samples,
            attack_coeff,
            release_coeff,
            slow_release_coeff,
            linear_release_step,
            rms_energy: 0.0,
            rms_coeff,
            release_mode: cfg.release_mode,
            peak_gr_hold_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.current_gain = 1.0;
        self.fast_release_gain = 1.0;
        self.slow_release_gain = 1.0;
        self.hold_counter = 0;
        self.rms_energy = 0.0;
        self.peak_gr_hold_db = 0.0;
    }

    fn update_params(&mut self, cfg: &LimiterConfig) {
        self.attack_coeff = one_pole_coeff(cfg.attack_ms, cfg.sample_rate_hz);
        self.release_coeff = one_pole_coeff(cfg.release_ms, cfg.sample_rate_hz);
        self.slow_release_coeff = one_pole_coeff(cfg.slow_release_ms, cfg.sample_rate_hz);
        self.hold_samples = ms_to_samples(cfg.hold_ms, cfg.sample_rate_hz);
        let release_samples = max_f64(1.0, cfg.release_ms * 0.001 * cfg.sample_rate_hz);
        self.linear_release_step = 1.0 / release_samples;
        self.rms_coeff = one_pole_coeff(50.0, cfg.sample_rate_hz);
        self.release_mode = cfg.release_mode;
    }

    fn step(&mut self, target_gain: f64, detector_peak: f64) -> (f64, bool) {
        let tgt = clamp_f64(target_gain, 0.0, 1.0);
        let energy_sq = detector_peak * detector_peak;
        self.rms_energy =
            flush_denormal(self.rms_coeff * self.rms_energy + (1.0 - self.rms_coeff) * energy_sq);

        let mut hold_active = false;
        if tgt < self.current_gain {
            self.current_gain = tgt + self.attack_coeff * (self.current_gain - tgt);
            if self.current_gain > tgt {
                self.current_gain = tgt;
            }
            self.fast_release_gain = self.current_gain;
            self.slow_release_gain = self.current_gain;
            self.hold_counter = self.hold_samples;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
            hold_active = true;
        } else {
            match self.release_mode {
                ReleaseCurveMode::Linear => {
                    self.current_gain = min_f64(tgt, self.current_gain + self.linear_release_step);
                }
                ReleaseCurveMode::Exponential => {
                    self.current_gain = tgt + self.release_coeff * (self.current_gain - tgt);
                }
                ReleaseCurveMode::ProgramDependent => {
                    let rms = sqrt_f64(max_f64(0.0, self.rms_energy));
                    let crest = if rms > SILENCE_LINEAR_FLOOR {
                        detector_peak / rms
                    } else {
                        4.0
                    };
                    let adapt = clamp_f64((crest - 1.4) / 6.0, 0.0, 1.0);
                    let blended =
                        self.release_coeff * (1.0 - adapt) + self.slow_release_coeff * adapt * 0.65;
                    let coeff = clamp_f64(blended, self.release_coeff * 0.5, 0.999_99);
                    self.current_gain = tgt + coeff * (self.current_gain - tgt);
                }
                ReleaseCurveMode::AdaptiveDualStage => {
                    self.fast_release_gain =
                        tgt + self.release_coeff * (self.fast_release_gain - tgt);
                    self.slow_release_gain =
                        tgt + self.slow_release_coeff * (self.slow_release_gain - tgt);
                    let depth = clamp_f64(1.0 - self.current_gain, 0.0, 1.0);
                    let slow_weight = clamp_f64(depth * 0.75, 0.05, 0.75);
                    self.current_gain = self.fast_release_gain * (1.0 - slow_weight)
                        + self.slow_release_gain * slow_weight;
                }
            }
            if self.current_gain > tgt {
                self.current_gain = tgt;
            }
        }

        self.current_gain = clamp_f64(self.current_gain, 0.0, 1.0);
        let gr_db = linear_to_db(max_f64(self.current_gain, SILENCE_LINEAR_FLOOR));
        if gr_db < self.peak_gr_hold_db {
            self.peak_gr_hold_db = gr_db;
        }
        (self.current_gain, hold_active)
    }

    fn current_crest_db(&self, peak_lin: f64) -> f64 {
        let rms = sqrt_f64(max_f64(0.0, self.rms_energy));
        if rms <= SILENCE_LINEAR_FLOOR || peak_lin <= SILENCE_LINEAR_FLOOR {
            return 0.0;
        }
        max_f64(0.0, linear_to_db(peak_lin / rms))
    }
}

#[derive(Debug, Clone, Copy)]
struct SoftClipper {
    mode: SoftClipMode,
    knee_db: f64,
    ceiling_lin: f64,
}

impl SoftClipper {
    fn new(mode: SoftClipMode, knee_db: f64, ceiling_lin: f64) -> Self {
        Self {
            mode,
            knee_db: clamp_f64(knee_db, 0.0, MAX_KNEE_DB),
            ceiling_lin: max_f64(ceiling_lin, SILENCE_LINEAR_FLOOR),
        }
    }

    fn apply(&self, sample: f64) -> (f64, bool) {
        let x = sanitize_sample(sample);
        let ceil = self.ceiling_lin * CEILING_GUARD_MARGIN;
        match self.mode {
            SoftClipMode::Bypass => {
                if abs_f64(x) > ceil {
                    (clamp_f64(x, -ceil, ceil), true)
                } else {
                    (x, false)
                }
            }
            SoftClipMode::HardClipOnly => {
                if abs_f64(x) > ceil {
                    (clamp_f64(x, -ceil, ceil), true)
                } else {
                    (x, false)
                }
            }
            SoftClipMode::TanhSoft => {
                let abs_x = abs_f64(x);
                let knee_ratio = clamp_f64(db_to_linear(-self.knee_db), 0.1, 0.999);
                let threshold = ceil * knee_ratio;
                if abs_x <= threshold {
                    (x, false)
                } else {
                    let sign = if x < 0.0 { -1.0 } else { 1.0 };
                    let headroom = max_f64(ceil - threshold, 1.0e-6);
                    let excess = (abs_x - threshold) / headroom;
                    let shaped = threshold + headroom * tanh_f64(excess);
                    let clamped = clamp_f64(sign * shaped, -ceil, ceil);
                    (clamped, abs_x > ceil)
                }
            }
            SoftClipMode::CubicKnee => {
                let abs_x = abs_f64(x);
                let knee_ratio = clamp_f64(db_to_linear(-self.knee_db), 0.15, 0.999);
                let threshold = ceil * knee_ratio;
                if abs_x <= threshold {
                    (x, false)
                } else if abs_x >= ceil * 1.5 {
                    let sign = if x < 0.0 { -1.0 } else { 1.0 };
                    (sign * ceil, true)
                } else {
                    let sign = if x < 0.0 { -1.0 } else { 1.0 };
                    let span = max_f64(ceil * 1.5 - threshold, 1.0e-6);
                    let t = clamp_f64((abs_x - threshold) / span, 0.0, 1.0);
                    let shaped = threshold + (ceil - threshold) * (1.5 * t - 0.5 * t * t * t);
                    let clamped = clamp_f64(sign * shaped, -ceil, ceil);
                    (clamped, abs_x > ceil)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TruePeakBrickwallLimiter {
    config: LimiterConfig,
    ceiling_lin: f64,
    input_gain_lin: f64,
    detector: MultiChannelTruePeakDetector,
    post_verifier: MultiChannelTruePeakDetector,
    delay_line: AudioLookaheadDelayLine,
    lookahead_max: SlidingMaxWindow,
    channel_max_windows: [SlidingMaxWindow; MAX_CHANNELS],
    envelopes: [GainEnvelopeState; MAX_CHANNELS],
    dc_blockers: [DcBlocker; MAX_CHANNELS],
    clipper: SoftClipper,
    telemetry: LimiterTelemetry,
    histogram: GainReductionHistogram,
    gr_sum_db: f64,
}

impl TruePeakBrickwallLimiter {
    pub fn new(config: LimiterConfig) -> Result<Self, LimiterError> {
        config.validate()?;
        let ceiling_lin = db_to_linear(config.ceiling_dbtp);
        let input_gain_lin = db_to_linear(config.input_gain_db);
        let ch = config.layout.channels();
        let detector = MultiChannelTruePeakDetector::new(ch, config.oversampling_mode)?;
        let post_verifier = MultiChannelTruePeakDetector::new(ch, config.oversampling_mode)?;
        let delay_line = AudioLookaheadDelayLine::new(config.lookahead_samples);
        let lookahead_max = SlidingMaxWindow::new(config.lookahead_samples);
        let env = GainEnvelopeState::from_config(&config);
        let dc = DcBlocker::new(config.sample_rate_hz);
        let clipper = SoftClipper::new(config.soft_clip_mode, config.knee_db, ceiling_lin);

        Ok(Self {
            config,
            ceiling_lin,
            input_gain_lin,
            detector,
            post_verifier,
            delay_line,
            lookahead_max,
            channel_max_windows: [lookahead_max; MAX_CHANNELS],
            envelopes: [env; MAX_CHANNELS],
            dc_blockers: [dc; MAX_CHANNELS],
            clipper,
            telemetry: LimiterTelemetry::new(),
            histogram: GainReductionHistogram::new(),
            gr_sum_db: 0.0,
        })
    }

    pub fn from_preset(preset: LimiterPreset, sample_rate_hz: f64) -> Result<Self, LimiterError> {
        let cfg = LimiterConfig::from_preset(preset, sample_rate_hz)?;
        Self::new(cfg)
    }

    pub fn reset(&mut self) {
        self.detector.reset();
        self.post_verifier.reset();
        self.delay_line.reset();
        self.lookahead_max.reset();
        let mut ch = 0usize;
        while ch < MAX_CHANNELS {
            self.channel_max_windows[ch].reset();
            self.envelopes[ch].reset();
            self.dc_blockers[ch].reset();
            ch += 1;
        }
        self.telemetry = LimiterTelemetry::new();
        self.histogram.reset();
        self.gr_sum_db = 0.0;
    }

    pub fn reset_telemetry(&mut self) {
        self.telemetry = LimiterTelemetry::new();
        self.histogram.reset();
        self.gr_sum_db = 0.0;
    }

    pub fn config(&self) -> LimiterConfig {
        self.config
    }

    pub fn set_config(&mut self, config: LimiterConfig) -> Result<(), LimiterError> {
        config.validate()?;
        let ch_changed = config.layout.channels() != self.config.layout.channels();
        let mode_changed = config.oversampling_mode != self.config.oversampling_mode;
        let sr_changed = abs_f64(config.sample_rate_hz - self.config.sample_rate_hz) > 1.0e-6;

        self.config = config;
        self.ceiling_lin = db_to_linear(config.ceiling_dbtp);
        self.input_gain_lin = db_to_linear(config.input_gain_db);
        self.clipper = SoftClipper::new(config.soft_clip_mode, config.knee_db, self.ceiling_lin);
        self.delay_line.set_delay_len(config.lookahead_samples);
        self.lookahead_max.set_window_len(config.lookahead_samples);

        let mut ch = 0usize;
        while ch < MAX_CHANNELS {
            self.channel_max_windows[ch].set_window_len(config.lookahead_samples);
            self.envelopes[ch].update_params(&config);
            if sr_changed {
                self.dc_blockers[ch] = DcBlocker::new(config.sample_rate_hz);
            }
            ch += 1;
        }

        if ch_changed || mode_changed {
            self.detector = MultiChannelTruePeakDetector::new(
                config.layout.channels(),
                config.oversampling_mode,
            )?;
            self.post_verifier = MultiChannelTruePeakDetector::new(
                config.layout.channels(),
                config.oversampling_mode,
            )?;
        }
        Ok(())
    }

    pub fn set_ceiling_dbtp(&mut self, ceiling_dbtp: f64) -> Result<(), LimiterError> {
        let mut cfg = self.config;
        cfg.ceiling_dbtp = ceiling_dbtp;
        self.set_config(cfg)
    }

    pub fn set_input_gain_db(&mut self, gain_db: f64) -> Result<(), LimiterError> {
        let mut cfg = self.config;
        cfg.input_gain_db = gain_db;
        self.set_config(cfg)
    }

    pub fn set_attack_ms(&mut self, attack_ms: f64) -> Result<(), LimiterError> {
        let mut cfg = self.config;
        cfg.attack_ms = attack_ms;
        self.set_config(cfg)
    }

    pub fn set_hold_ms(&mut self, hold_ms: f64) -> Result<(), LimiterError> {
        let mut cfg = self.config;
        cfg.hold_ms = hold_ms;
        self.set_config(cfg)
    }

    pub fn set_release_ms(&mut self, release_ms: f64) -> Result<(), LimiterError> {
        let mut cfg = self.config;
        cfg.release_ms = release_ms;
        if cfg.slow_release_ms < release_ms {
            cfg.slow_release_ms = release_ms;
        }
        self.set_config(cfg)
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.config.bypassed = bypassed;
    }

    pub const fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn process_frame(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<FrameOutcome, LimiterError> {
        let ch_count = self.config.layout.channels();
        if input.len() != ch_count || output.len() != ch_count {
            return Err(LimiterError::BufferLengthMismatch);
        }

        let mut gained = [0.0_f64; MAX_CHANNELS];
        let mut ch = 0usize;
        while ch < ch_count {
            let raw = input[ch];
            if !raw.is_finite() {
                self.telemetry.non_finite_events =
                    self.telemetry.non_finite_events.saturating_add(1);
            }
            let mut s = sanitize_sample(raw);
            if self.config.dc_blocker_enabled {
                s = self.dc_blockers[ch].process(s);
            }
            gained[ch] = flush_denormal(s * self.input_gain_lin);
            ch += 1;
        }

        if self.config.bypassed {
            let mut delayed = [0.0_f64; MAX_CHANNELS];
            self.delay_line.push_and_pop(&gained, &mut delayed);
            let mut peak_io = 0.0_f64;
            let mut i = 0usize;
            while i < ch_count {
                output[i] = delayed[i];
                let m = abs_f64(delayed[i]);
                if m > peak_io {
                    peak_io = m;
                }
                i += 1;
            }
            self.telemetry.total_frames = self.telemetry.total_frames.saturating_add(1);
            return Ok(FrameOutcome {
                input_true_peak_dbtp: linear_to_db(peak_io),
                output_true_peak_dbtp: linear_to_db(peak_io),
                max_gain_reduction_db: 0.0,
                current_gain_lin: 1.0,
                clamped: false,
            });
        }

        let mut det_peaks = [0.0_f64; MAX_CHANNELS];
        let input_tp_lin = self
            .detector
            .process_frame(&gained[..ch_count], &mut det_peaks);
        if self.detector.last_record().inter_sample {
            self.telemetry.inter_sample_events =
                self.telemetry.inter_sample_events.saturating_add(1);
        }
        if input_tp_lin > self.telemetry.peak_input_lin {
            self.telemetry.peak_input_lin = input_tp_lin;
        }

        let mut delayed = [0.0_f64; MAX_CHANNELS];
        self.delay_line.push_and_pop(&gained, &mut delayed);

        let global_win_peak = self.lookahead_max.push(input_tp_lin);
        let mut ch_win_peaks = [0.0_f64; MAX_CHANNELS];
        let mut idx = 0usize;
        while idx < ch_count {
            let direct = abs_f64(gained[idx]);
            let peak_in = max_f64(det_peaks[idx], direct);
            ch_win_peaks[idx] = self.channel_max_windows[idx].push(peak_in);
            idx += 1;
        }

        let mut target_gains = [1.0_f64; MAX_CHANNELS];
        compute_target_gains(
            &self.config,
            self.ceiling_lin,
            global_win_peak,
            &ch_win_peaks,
            &mut target_gains,
        );

        let mut min_gain_lin = 1.0_f64;
        let mut hold_this_frame = false;
        let mut clamped_any = false;
        let mut peak_out_sample = 0.0_f64;
        let mut out_frame = [0.0_f64; MAX_CHANNELS];

        let mut c = 0usize;
        while c < ch_count {
            let (gain_lin, hold_active) =
                self.envelopes[c].step(target_gains[c], max_f64(global_win_peak, ch_win_peaks[c]));
            if hold_active {
                hold_this_frame = true;
            }
            if gain_lin < min_gain_lin {
                min_gain_lin = gain_lin;
            }
            let scaled = delayed[c] * gain_lin;
            let (limited, clamped) = self.clipper.apply(scaled);
            if clamped {
                clamped_any = true;
            }
            out_frame[c] = limited;
            let mag = abs_f64(limited);
            if mag > peak_out_sample {
                peak_out_sample = mag;
            }
            c += 1;
        }

        let mut verified_tp_lin = peak_out_sample;
        if self.config.post_verify_enabled {
            let mut post_peaks = [0.0_f64; MAX_CHANNELS];
            let measured = self
                .post_verifier
                .process_frame(&out_frame[..ch_count], &mut post_peaks);
            verified_tp_lin = max_f64(verified_tp_lin, measured);
            if measured > self.ceiling_lin {
                let trim = clamp_f64(
                    (self.ceiling_lin * CEILING_GUARD_MARGIN) / measured,
                    0.0,
                    1.0,
                );
                let mut k = 0usize;
                while k < ch_count {
                    out_frame[k] = clamp_f64(
                        out_frame[k] * trim,
                        -self.ceiling_lin * CEILING_GUARD_MARGIN,
                        self.ceiling_lin * CEILING_GUARD_MARGIN,
                    );
                    k += 1;
                }
                clamped_any = true;
                verified_tp_lin = self.ceiling_lin * CEILING_GUARD_MARGIN;
            }
        }

        let mut o = 0usize;
        while o < ch_count {
            output[o] = out_frame[o];
            o += 1;
        }

        let gr_db = linear_to_db(max_f64(min_gain_lin, SILENCE_LINEAR_FLOOR));
        self.telemetry.total_frames = self.telemetry.total_frames.saturating_add(1);
        if peak_out_sample > self.telemetry.peak_output_lin {
            self.telemetry.peak_output_lin = peak_out_sample;
        }
        if verified_tp_lin > self.telemetry.peak_true_peak_out_lin {
            self.telemetry.peak_true_peak_out_lin = verified_tp_lin;
        }
        self.telemetry.current_gr_db = gr_db;
        if gr_db < self.telemetry.max_gr_db {
            self.telemetry.max_gr_db = gr_db;
        }
        self.gr_sum_db += gr_db;
        self.telemetry.average_gr_db = self.gr_sum_db / self.telemetry.total_frames as f64;
        if clamped_any {
            self.telemetry.clamp_events = self.telemetry.clamp_events.saturating_add(1);
        }
        if hold_this_frame {
            self.telemetry.hold_active_frames = self.telemetry.hold_active_frames.saturating_add(1);
        }
        self.telemetry.crest_factor_db = self.envelopes[0].current_crest_db(verified_tp_lin);
        self.histogram.record(gr_db);

        Ok(FrameOutcome {
            input_true_peak_dbtp: linear_to_db(input_tp_lin),
            output_true_peak_dbtp: linear_to_db(verified_tp_lin),
            max_gain_reduction_db: gr_db,
            current_gain_lin: min_gain_lin,
            clamped: clamped_any,
        })
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let inp = [left, right];
        let mut out = [0.0_f64; 2];
        match self.process_frame(&inp, &mut out) {
            Ok(_) => (out[0], out[1]),
            Err(_) => (
                clamp_f64(sanitize_sample(left), -self.ceiling_lin, self.ceiling_lin),
                clamp_f64(sanitize_sample(right), -self.ceiling_lin, self.ceiling_lin),
            ),
        }
    }

    pub fn process_stereo_interleaved_f64(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<BlockReport, LimiterError> {
        if self.config.layout.channels() != 2 {
            return Err(LimiterError::InvalidChannelCount);
        }
        if input.is_empty() {
            return Err(LimiterError::EmptyBuffer);
        }
        if input.len() != output.len() || input.len() % 2 != 0 {
            return Err(LimiterError::BufferLengthMismatch);
        }

        let frames = input.len() / 2;
        let start_clamp = self.telemetry.clamp_events;
        let start_nf = self.telemetry.non_finite_events;
        let mut peak_in_db = SILENCE_DB_FLOOR;
        let mut peak_out_db = SILENCE_DB_FLOOR;
        let mut max_gr_db = 0.0_f64;

        let mut i = 0usize;
        while i < frames {
            let idx = i * 2;
            let frame_in = [input[idx], input[idx + 1]];
            let mut frame_out = [0.0_f64; 2];
            let outcome = self.process_frame(&frame_in, &mut frame_out)?;
            output[idx] = frame_out[0];
            output[idx + 1] = frame_out[1];
            if outcome.input_true_peak_dbtp > peak_in_db {
                peak_in_db = outcome.input_true_peak_dbtp;
            }
            if outcome.output_true_peak_dbtp > peak_out_db {
                peak_out_db = outcome.output_true_peak_dbtp;
            }
            if outcome.max_gain_reduction_db < max_gr_db {
                max_gr_db = outcome.max_gain_reduction_db;
            }
            i += 1;
        }

        Ok(BlockReport {
            frames_processed: frames,
            peak_input_dbtp: peak_in_db,
            peak_output_dbtp: peak_out_db,
            max_gain_reduction_db: max_gr_db,
            clamp_count: self.telemetry.clamp_events.saturating_sub(start_clamp),
            non_finite_sanitized: self.telemetry.non_finite_events.saturating_sub(start_nf),
            latency_samples: self.config.lookahead_samples,
            ceiling_violated: peak_out_db > self.config.ceiling_dbtp + 1.0e-3,
        })
    }

    pub fn process_stereo_interleaved_f32(
        &mut self,
        input: &[f32],
        output: &mut [f32],
    ) -> Result<BlockReport, LimiterError> {
        if self.config.layout.channels() != 2 {
            return Err(LimiterError::InvalidChannelCount);
        }
        if input.is_empty() {
            return Err(LimiterError::EmptyBuffer);
        }
        if input.len() != output.len() || input.len() % 2 != 0 {
            return Err(LimiterError::BufferLengthMismatch);
        }

        let frames = input.len() / 2;
        let start_clamp = self.telemetry.clamp_events;
        let start_nf = self.telemetry.non_finite_events;
        let mut peak_in_db = SILENCE_DB_FLOOR;
        let mut peak_out_db = SILENCE_DB_FLOOR;
        let mut max_gr_db = 0.0_f64;

        let mut i = 0usize;
        while i < frames {
            let idx = i * 2;
            let frame_in = [input[idx] as f64, input[idx + 1] as f64];
            let mut frame_out = [0.0_f64; 2];
            let outcome = self.process_frame(&frame_in, &mut frame_out)?;
            output[idx] = frame_out[0] as f32;
            output[idx + 1] = frame_out[1] as f32;
            if outcome.input_true_peak_dbtp > peak_in_db {
                peak_in_db = outcome.input_true_peak_dbtp;
            }
            if outcome.output_true_peak_dbtp > peak_out_db {
                peak_out_db = outcome.output_true_peak_dbtp;
            }
            if outcome.max_gain_reduction_db < max_gr_db {
                max_gr_db = outcome.max_gain_reduction_db;
            }
            i += 1;
        }

        Ok(BlockReport {
            frames_processed: frames,
            peak_input_dbtp: peak_in_db,
            peak_output_dbtp: peak_out_db,
            max_gain_reduction_db: max_gr_db,
            clamp_count: self.telemetry.clamp_events.saturating_sub(start_clamp),
            non_finite_sanitized: self.telemetry.non_finite_events.saturating_sub(start_nf),
            latency_samples: self.config.lookahead_samples,
            ceiling_violated: peak_out_db > self.config.ceiling_dbtp + 1.0e-3,
        })
    }

    pub fn process_stereo_in_place_f64(
        &mut self,
        interleaved: &mut [f64],
    ) -> Result<BlockReport, LimiterError> {
        if self.config.layout.channels() != 2 {
            return Err(LimiterError::InvalidChannelCount);
        }
        if interleaved.is_empty() {
            return Err(LimiterError::EmptyBuffer);
        }
        if interleaved.len() % 2 != 0 {
            return Err(LimiterError::BufferLengthMismatch);
        }

        let frames = interleaved.len() / 2;
        let start_clamp = self.telemetry.clamp_events;
        let start_nf = self.telemetry.non_finite_events;
        let mut peak_in_db = SILENCE_DB_FLOOR;
        let mut peak_out_db = SILENCE_DB_FLOOR;
        let mut max_gr_db = 0.0_f64;

        let mut i = 0usize;
        while i < frames {
            let idx = i * 2;
            let frame_in = [interleaved[idx], interleaved[idx + 1]];
            let mut frame_out = [0.0_f64; 2];
            let outcome = self.process_frame(&frame_in, &mut frame_out)?;
            interleaved[idx] = frame_out[0];
            interleaved[idx + 1] = frame_out[1];
            if outcome.input_true_peak_dbtp > peak_in_db {
                peak_in_db = outcome.input_true_peak_dbtp;
            }
            if outcome.output_true_peak_dbtp > peak_out_db {
                peak_out_db = outcome.output_true_peak_dbtp;
            }
            if outcome.max_gain_reduction_db < max_gr_db {
                max_gr_db = outcome.max_gain_reduction_db;
            }
            i += 1;
        }

        Ok(BlockReport {
            frames_processed: frames,
            peak_input_dbtp: peak_in_db,
            peak_output_dbtp: peak_out_db,
            max_gain_reduction_db: max_gr_db,
            clamp_count: self.telemetry.clamp_events.saturating_sub(start_clamp),
            non_finite_sanitized: self.telemetry.non_finite_events.saturating_sub(start_nf),
            latency_samples: self.config.lookahead_samples,
            ceiling_violated: peak_out_db > self.config.ceiling_dbtp + 1.0e-3,
        })
    }

    pub fn process_planar_f64(
        &mut self,
        inputs: &[&[f64]],
        outputs: &mut [&mut [f64]],
    ) -> Result<BlockReport, LimiterError> {
        let ch_count = self.config.layout.channels();
        if inputs.len() != ch_count || outputs.len() != ch_count {
            return Err(LimiterError::BufferLengthMismatch);
        }
        let frames = inputs[0].len();
        if frames == 0 {
            return Err(LimiterError::EmptyBuffer);
        }
        let mut ch = 0usize;
        while ch < ch_count {
            if inputs[ch].len() != frames || outputs[ch].len() != frames {
                return Err(LimiterError::BufferLengthMismatch);
            }
            ch += 1;
        }

        let start_clamp = self.telemetry.clamp_events;
        let start_nf = self.telemetry.non_finite_events;
        let mut peak_in_db = SILENCE_DB_FLOOR;
        let mut peak_out_db = SILENCE_DB_FLOOR;
        let mut max_gr_db = 0.0_f64;
        let mut in_buf = [0.0_f64; MAX_CHANNELS];
        let mut out_buf = [0.0_f64; MAX_CHANNELS];

        let mut i = 0usize;
        while i < frames {
            let mut c = 0usize;
            while c < ch_count {
                in_buf[c] = inputs[c][i];
                c += 1;
            }
            let outcome = self.process_frame(&in_buf[..ch_count], &mut out_buf[..ch_count])?;
            let mut o = 0usize;
            while o < ch_count {
                outputs[o][i] = out_buf[o];
                o += 1;
            }
            if outcome.input_true_peak_dbtp > peak_in_db {
                peak_in_db = outcome.input_true_peak_dbtp;
            }
            if outcome.output_true_peak_dbtp > peak_out_db {
                peak_out_db = outcome.output_true_peak_dbtp;
            }
            if outcome.max_gain_reduction_db < max_gr_db {
                max_gr_db = outcome.max_gain_reduction_db;
            }
            i += 1;
        }

        Ok(BlockReport {
            frames_processed: frames,
            peak_input_dbtp: peak_in_db,
            peak_output_dbtp: peak_out_db,
            max_gain_reduction_db: max_gr_db,
            clamp_count: self.telemetry.clamp_events.saturating_sub(start_clamp),
            non_finite_sanitized: self.telemetry.non_finite_events.saturating_sub(start_nf),
            latency_samples: self.config.lookahead_samples,
            ceiling_violated: peak_out_db > self.config.ceiling_dbtp + 1.0e-3,
        })
    }

    pub const fn telemetry(&self) -> LimiterTelemetry {
        self.telemetry
    }

    pub const fn histogram(&self) -> &GainReductionHistogram {
        &self.histogram
    }

    pub fn export_gain_reduction_meter(&self) -> GainReductionMeter {
        let instant = self.telemetry.current_gr_db;
        let peak = self.telemetry.max_gr_db;
        let norm = clamp_f64(-instant / 18.0, 0.0, 1.0);
        let status_zh = if instant <= -9.0 {
            "重度限幅"
        } else if instant <= -3.0 {
            "中度限幅"
        } else if instant < -0.1 {
            "轻度限幅"
        } else {
            "余量充足"
        };
        GainReductionMeter {
            instant_db: instant,
            peak_hold_db: peak,
            normalized_0_to_1: norm,
            status_zh,
        }
    }

    pub fn evaluate_compliance(&self) -> ComplianceCheck {
        let measured = self.telemetry.peak_output_dbtp();
        let target = self.config.ceiling_dbtp;
        let margin = target - measured;
        let passed = measured <= target + 1.0e-3;
        let status_zh = if passed {
            "符合真峰值天花板要求"
        } else {
            "超过真峰值天花板"
        };
        ComplianceCheck {
            target_ceiling_dbtp: target,
            measured_peak_dbtp: measured,
            margin_db: margin,
            passed,
            status_zh,
        }
    }

    pub fn verify_phase_bank(&self) -> PhaseGainStats {
        self.detector.phase_gain_stats()
    }
}

fn compute_target_gains(
    config: &LimiterConfig,
    ceiling_lin: f64,
    global_peak: f64,
    channel_peaks: &[f64; MAX_CHANNELS],
    out_targets: &mut [f64; MAX_CHANNELS],
) {
    let ch_count = config.layout.channels();
    let global_target = gain_for_peak(global_peak, ceiling_lin);
    match config.link_mode {
        LinkMode::Unlinked => {
            let mut ch = 0usize;
            while ch < ch_count {
                out_targets[ch] = gain_for_peak(channel_peaks[ch], ceiling_lin);
                ch += 1;
            }
        }
        LinkMode::MaxAcrossChannels => {
            let mut ch = 0usize;
            while ch < ch_count {
                out_targets[ch] = global_target;
                ch += 1;
            }
        }
        LinkMode::StereoLinked => {
            let link = clamp_f64(config.stereo_link, 0.0, 1.0);
            let mut ch = 0usize;
            while ch < ch_count {
                let ind = gain_for_peak(channel_peaks[ch], ceiling_lin);
                out_targets[ch] = ind * (1.0 - link) + global_target * link;
                ch += 1;
            }
        }
        LinkMode::WeightedMidSide => {
            let link = clamp_f64(config.stereo_link, 0.0, 1.0);
            if ch_count >= 2 {
                let mid_peak = 0.5 * (channel_peaks[0] + channel_peaks[1]);
                let side_peak = 0.5 * abs_f64(channel_peaks[0] - channel_peaks[1]);
                let ms_peak = max_f64(max_f64(mid_peak, side_peak), global_peak);
                let ms_target = gain_for_peak(ms_peak, ceiling_lin);
                let mut ch = 0usize;
                while ch < ch_count {
                    let ind = gain_for_peak(channel_peaks[ch], ceiling_lin);
                    out_targets[ch] = ind * (1.0 - link) + ms_target * link;
                    ch += 1;
                }
            } else {
                out_targets[0] = global_target;
            }
        }
    }
}

fn gain_for_peak(peak_lin: f64, ceiling_lin: f64) -> f64 {
    let p = abs_f64(sanitize_sample(peak_lin));
    let safe_ceil = ceiling_lin * CEILING_GUARD_MARGIN;
    if p <= safe_ceil || p <= SILENCE_LINEAR_FLOOR {
        1.0
    } else {
        clamp_f64(safe_ceil / p, 0.0, 1.0)
    }
}

fn build_unity_normalized_taps() -> [[f64; TAPS_PER_PHASE]; OVERSAMPLING_FACTOR] {
    let mut normalized = ITU_BS1770_PHASE_TAPS;
    let mut phase = 0usize;
    while phase < OVERSAMPLING_FACTOR {
        let mut sum = 0.0_f64;
        let mut tap = 0usize;
        while tap < TAPS_PER_PHASE {
            sum += normalized[phase][tap];
            tap += 1;
        }
        if abs_f64(sum) > 1.0e-12 {
            let inv = 1.0 / sum;
            let mut k = 0usize;
            while k < TAPS_PER_PHASE {
                normalized[phase][k] *= inv;
                k += 1;
            }
        }
        phase += 1;
    }
    normalized
}

pub fn measure_mono_true_peak_4x_dbtp(samples: &[f64], mode: OversamplingMode) -> f64 {
    let mut det = ItuBs1770Polyphase4xDetector::new(mode);
    let mut max_lin = 0.0_f64;
    let mut i = 0usize;
    while i < samples.len() {
        let p = det.process_sample(samples[i]);
        if p > max_lin {
            max_lin = p;
        }
        i += 1;
    }
    linear_to_db(max_lin)
}

pub fn measure_stereo_true_peak_4x_dbtp(
    left: &[f64],
    right: &[f64],
    mode: OversamplingMode,
) -> f64 {
    let mut det_l = ItuBs1770Polyphase4xDetector::new(mode);
    let mut det_r = ItuBs1770Polyphase4xDetector::new(mode);
    let frames = min_usize(left.len(), right.len());
    let mut max_lin = 0.0_f64;
    let mut i = 0usize;
    while i < frames {
        let pl = det_l.process_sample(left[i]);
        let pr = det_r.process_sample(right[i]);
        let m = max_f64(pl, pr);
        if m > max_lin {
            max_lin = m;
        }
        i += 1;
    }
    linear_to_db(max_lin)
}

pub fn fnv1a_hash_config(cfg: &LimiterConfig) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_u64(h, cfg.sample_rate_hz.to_bits());
    h = fnv1a_u8(h, cfg.layout as u8);
    h = fnv1a_u8(h, cfg.oversampling_mode as u8);
    h = fnv1a_u64(h, cfg.ceiling_dbtp.to_bits());
    h = fnv1a_u64(h, cfg.input_gain_db.to_bits());
    h = fnv1a_u64(h, cfg.attack_ms.to_bits());
    h = fnv1a_u64(h, cfg.hold_ms.to_bits());
    h = fnv1a_u64(h, cfg.release_ms.to_bits());
    h = fnv1a_u64(h, cfg.slow_release_ms.to_bits());
    h = fnv1a_u8(h, cfg.release_mode as u8);
    h = fnv1a_u64(h, cfg.lookahead_samples as u64);
    h = fnv1a_u8(h, cfg.link_mode as u8);
    h = fnv1a_u64(h, cfg.stereo_link.to_bits());
    h = fnv1a_u64(h, cfg.knee_db.to_bits());
    h = fnv1a_u8(h, cfg.soft_clip_mode as u8);
    h = fnv1a_u8(h, cfg.dc_blocker_enabled as u8);
    h = fnv1a_u8(h, cfg.post_verify_enabled as u8);
    h = fnv1a_u8(h, cfg.bypassed as u8);
    h
}

const fn fnv1a_u8(mut hash: u64, byte: u8) -> u64 {
    hash ^= byte as u64;
    hash.wrapping_mul(FNV1A_PRIME)
}

const fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    let bytes = value.to_le_bytes();
    let mut i = 0usize;
    while i < 8 {
        hash = fnv1a_u8(hash, bytes[i]);
        i += 1;
    }
    hash
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= SILENCE_DB_FLOOR {
        return 0.0;
    }
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    let mag = abs_f64(sanitize_sample(linear));
    if mag <= SILENCE_LINEAR_FLOOR {
        return SILENCE_DB_FLOOR;
    }
    max_f64(SILENCE_DB_FLOOR, 20.0 * log10_f64(mag))
}

pub fn one_pole_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let t_sec = max_f64(time_ms, 0.01) * 0.001;
    let sr = clamp_f64(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
    clamp_f64(exp_f64(-1.0 / (t_sec * sr)), 0.0, 0.999_999)
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: f64) -> usize {
    if !ms.is_finite() || ms <= 0.0 || !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 0;
    }
    let raw = ms * 0.001 * sample_rate_hz;
    if raw <= 0.0 {
        0
    } else if raw >= (usize::MAX as f64) * 0.5 {
        usize::MAX / 2
    } else {
        (raw + 0.5) as usize
    }
}

pub fn samples_to_ms(samples: usize, sample_rate_hz: f64) -> f64 {
    if !sample_rate_hz.is_finite() || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    (samples as f64 / sample_rate_hz) * 1_000.0
}

pub fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn flush_denormal(x: f64) -> f64 {
    if abs_f64(x) < DENORMAL_FLOOR { 0.0 } else { x }
}

const fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

const fn min_f64(a: f64, b: f64) -> f64 {
    if a < b { a } else { b }
}

const fn max_f64(a: f64, b: f64) -> f64 {
    if a > b { a } else { b }
}

const fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

const fn min_usize(a: usize, b: usize) -> usize {
    if a < b { a } else { b }
}

const fn clamp_usize(x: usize, lo: usize, hi: usize) -> usize {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

pub fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut g = f64::from_bits(approx_bits);
    let mut i = 0usize;
    while i < 8 {
        g = 0.5 * (g + x / g);
        i += 1;
    }
    g
}

pub fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > 709.0 {
        return f64::MAX;
    }
    if x < -708.0 {
        return 0.0;
    }
    let kf = (x * INV_LN_2) + if x >= 0.0 { 0.5 } else { -0.5 };
    let k = kf as i32;
    let r = x - (k as f64) * LN_2;

    let mut term = 1.0_f64;
    let mut sum = 1.0_f64;
    let mut n = 1usize;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    ldexp_pow2(sum, k)
}

pub fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let exp_bits = ((bits >> 52) & 0x7ff) as i32;
    let frac_bits = bits & 0x000f_ffff_ffff_ffff;
    let e = exp_bits - 1023;
    let mantissa = f64::from_bits(frac_bits | 0x3ff0_0000_0000_0000);
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut acc = t;
    let mut k = 1usize;
    while k <= 14 {
        power *= t2;
        acc += power / ((2 * k + 1) as f64);
        k += 1;
    }
    (e as f64) * LN_2 + 2.0 * acc
}

pub fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

pub fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10
}

pub fn tanh_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { 1.0 } else { -1.0 };
    }
    if x > 18.0 {
        return 1.0;
    }
    if x < -18.0 {
        return -1.0;
    }
    let e2x = exp_f64(2.0 * x);
    (e2x - 1.0) / (e2x + 1.0)
}

fn ldexp_pow2(mut val: f64, mut exp: i32) -> f64 {
    while exp > 0 {
        let step = if exp > 100 { 100 } else { exp };
        let scale = f64::from_bits(((step + 1023) as u64) << 52);
        val *= scale;
        exp -= step;
    }
    while exp < 0 {
        let step = if exp < -100 { -100 } else { exp };
        let scale = f64::from_bits(((step + 1023) as u64) << 52);
        val *= scale;
        exp -= step;
    }
    val
}

#[cfg(test)]
mod tests;
