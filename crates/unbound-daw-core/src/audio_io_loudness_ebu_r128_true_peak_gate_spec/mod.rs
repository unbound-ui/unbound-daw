use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::f64::consts::PI;
use std::fmt;

const BS1770_DB_OFFSET: f64 = -0.691;
const MIN_ENERGY_FLOOR: f64 = 1.0e-18;
const DEFAULT_MOMENTARY_WINDOW_MS: u32 = 400;
const DEFAULT_MOMENTARY_HOP_MS: u32 = 100;
const DEFAULT_SHORT_TERM_WINDOW_MS: u32 = 3000;
const DEFAULT_SHORT_TERM_HOP_MS: u32 = 1000;
const DEFAULT_ABSOLUTE_GATE_LUFS: f64 = -70.0;
const DEFAULT_RELATIVE_GATE_LU: f64 = -10.0;
const DEFAULT_LRA_RELATIVE_GATE_LU: f64 = -20.0;
const DEFAULT_LRA_LOW_PERCENTILE: f64 = 0.10;
const DEFAULT_LRA_HIGH_PERCENTILE: f64 = 0.95;
const DEFAULT_MAX_VIOLATION_RECORDS: usize = 1024;
const CRITICAL_OVERSHOOT_DB: f64 = 3.0;
const WARNING_MARGIN_DB: f64 = 0.5;
const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
const TRUE_PEAK_PHASES: usize = 4;

const FIR_4X_PHASE_0: [f64; 12] = [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0];
const FIR_4X_PHASE_1: [f64; 12] = [
    0.0017089843750,
    -0.0291748046875,
    0.0750732421875,
    -0.1419677734375,
    0.2648925781250,
    0.9163818359375,
    -0.1302490234375,
    0.0566406250000,
    -0.0191650390625,
    0.0073242187500,
    -0.0019531250000,
    0.0004882812500,
];
const FIR_4X_PHASE_2: [f64; 12] = [
    -0.0009765625000,
    0.0136718750000,
    -0.0439453125000,
    0.1054687500000,
    -0.2197265625000,
    0.6455078125000,
    0.6455078125000,
    -0.2197265625000,
    0.1054687500000,
    -0.0439453125000,
    0.0136718750000,
    -0.0009765625000,
];
const FIR_4X_PHASE_3: [f64; 12] = [
    0.0004882812500,
    -0.0019531250000,
    0.0073242187500,
    -0.0191650390625,
    0.0566406250000,
    -0.1302490234375,
    0.9163818359375,
    0.2648925781250,
    -0.1419677734375,
    0.0750732421875,
    -0.0291748046875,
    0.0017089843750,
];

#[derive(Debug, Clone, PartialEq)]
pub enum LoudnessGateError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidChannelCount {
        channel_count: usize,
    },
    InvalidWindowSpec {
        field: &'static str,
        value: u32,
    },
    ChannelMismatch {
        expected: usize,
        actual: usize,
        frame_index: u64,
    },
    InterleavedLengthMismatch {
        channel_count: usize,
        sample_count: usize,
    },
    NonFiniteSample {
        channel_index: usize,
        frame_index: u64,
    },
    InvalidThreshold {
        field: &'static str,
        value_db: f64,
    },
    InvalidPercentileBounds {
        low: f64,
        high: f64,
    },
    InvalidPercentile {
        value: f64,
    },
    DuplicateTargetProfile {
        profile_id: String,
    },
    UnknownTargetProfile {
        profile_id: String,
    },
    InsufficientGatedBlocks {
        kind: &'static str,
        found: usize,
        required: usize,
    },
    MaxViolationsExceeded {
        limit: usize,
    },
}

impl fmt::Display for LoudnessGateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率无效：{} Hz（必须在 8000 至 384000 Hz 之间）",
                    sample_rate_hz
                )
            }
            Self::InvalidChannelCount { channel_count } => {
                write!(
                    f,
                    "声道数无效：{}（必须至少包含 1 个非空声道）",
                    channel_count
                )
            }
            Self::InvalidWindowSpec { field, value } => {
                write!(f, "窗口参数 {} 无效：{} ms（必须大于 0）", field, value)
            }
            Self::ChannelMismatch {
                expected,
                actual,
                frame_index,
            } => write!(
                f,
                "第 {} 帧声道数不匹配：期望 {} 个声道，实际收到 {} 个声道",
                frame_index, expected, actual
            ),
            Self::InterleavedLengthMismatch {
                channel_count,
                sample_count,
            } => write!(
                f,
                "交错采样长度无效：采样数 {} 不是声道数 {} 的整数倍",
                sample_count, channel_count
            ),
            Self::NonFiniteSample {
                channel_index,
                frame_index,
            } => write!(
                f,
                "第 {} 帧声道 {} 存在非有限浮点采样值",
                frame_index, channel_index
            ),
            Self::InvalidThreshold { field, value_db } => {
                write!(f, "门限或阈值参数 {} 无效：{} dB", field, value_db)
            }
            Self::InvalidPercentileBounds { low, high } => {
                write!(
                    f,
                    "分位区间无效：下界 {} 与上界 {} 必须满足 0.0 <= low < high <= 1.0",
                    low, high
                )
            }
            Self::InvalidPercentile { value } => {
                write!(f, "分位参数无效：{}（必须在 0.0 至 1.0 之间）", value)
            }
            Self::DuplicateTargetProfile { profile_id } => {
                write!(f, "目标响度规范标识重复：{}", profile_id)
            }
            Self::UnknownTargetProfile { profile_id } => {
                write!(f, "未找到目标响度规范：{}", profile_id)
            }
            Self::InsufficientGatedBlocks {
                kind,
                found,
                required,
            } => write!(
                f,
                "通过门控的{}块数量不足：当前 {} 个，至少需要 {} 个",
                kind, found, required
            ),
            Self::MaxViolationsExceeded { limit } => {
                write!(f, "真峰值超标记录数量超过上限：{}", limit)
            }
        }
    }
}

impl std::error::Error for LoudnessGateError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    FrontLeft,
    FrontRight,
    Center,
    Lfe,
    SurroundLeft,
    SurroundRight,
    BackLeft,
    BackRight,
}

impl ChannelRole {
    pub fn bs1770_weight(self) -> f64 {
        match self {
            Self::FrontLeft | Self::FrontRight | Self::Center => 1.0,
            Self::Lfe => 0.0,
            Self::SurroundLeft | Self::SurroundRight | Self::BackLeft | Self::BackRight => 1.41,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::FrontLeft => "FL",
            Self::FrontRight => "FR",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::SurroundLeft => "SL",
            Self::SurroundRight => "SR",
            Self::BackLeft => "BL",
            Self::BackRight => "BR",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn zero() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn process(&mut self, coeffs: BiquadCoeffs, input: f64) -> f64 {
        let output = coeffs.b0 * input + self.z1;
        self.z1 = coeffs.b1 * input - coeffs.a1 * output + self.z2;
        self.z2 = coeffs.b2 * input - coeffs.a2 * output;
        output
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KWeightingStage {
    pub pre_filter: BiquadCoeffs,
    pub rlb_filter: BiquadCoeffs,
}

impl KWeightingStage {
    pub fn for_sample_rate(sample_rate_hz: u32) -> Result<Self, LoudnessGateError> {
        validate_sample_rate(sample_rate_hz)?;
        if sample_rate_hz == 48_000 {
            return Ok(Self {
                pre_filter: BiquadCoeffs {
                    b0: 1.53512485958697,
                    b1: -2.69169618940638,
                    b2: 1.19839281085285,
                    a1: -1.69065929318241,
                    a2: 0.73248077421585,
                },
                rlb_filter: BiquadCoeffs {
                    b0: 1.0,
                    b1: -2.0,
                    b2: 1.0,
                    a1: -1.99004745483398,
                    a2: 0.99007225036621,
                },
            });
        }
        let fs = f64::from(sample_rate_hz);
        let pre_filter =
            design_high_shelf(fs, 1681.974450955533, 3.999843853973347, 0.7071752369554196);
        let rlb_filter = design_high_pass(fs, 38.13547087602444, 0.5003270373238773);
        Ok(Self {
            pre_filter,
            rlb_filter,
        })
    }
}

fn design_high_shelf(fs: f64, fc: f64, gain_db: f64, q: f64) -> BiquadCoeffs {
    let vh = 10.0_f64.powf(gain_db / 20.0);
    let vb = vh.powf(0.4996667741545416);
    let k = (PI * fc / fs).tan();
    let k2 = k * k;
    let a0 = 1.0 + k / q + k2;
    let b0 = (vh + vb * k / q + k2) / a0;
    let b1 = 2.0 * (k2 - vh) / a0;
    let b2 = (vh - vb * k / q + k2) / a0;
    let a1 = 2.0 * (k2 - 1.0) / a0;
    let a2 = (1.0 - k / q + k2) / a0;
    BiquadCoeffs { b0, b1, b2, a1, a2 }
}

fn design_high_pass(fs: f64, fc: f64, q: f64) -> BiquadCoeffs {
    let k = (PI * fc / fs).tan();
    let k2 = k * k;
    let a0 = 1.0 + k / q + k2;
    let b0 = 1.0 / a0;
    let b1 = -2.0 / a0;
    let b2 = 1.0 / a0;
    let a1 = 2.0 * (k2 - 1.0) / a0;
    let a2 = (1.0 - k / q + k2) / a0;
    BiquadCoeffs { b0, b1, b2, a1, a2 }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), LoudnessGateError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        return Err(LoudnessGateError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct GateConfig {
    pub sample_rate_hz: u32,
    pub channels: Vec<ChannelRole>,
    pub momentary_window_ms: u32,
    pub momentary_hop_ms: u32,
    pub short_term_window_ms: u32,
    pub short_term_hop_ms: u32,
    pub absolute_gate_lufs: f64,
    pub relative_gate_lu: f64,
    pub lra_relative_gate_lu: f64,
    pub lra_low_percentile: f64,
    pub lra_high_percentile: f64,
    pub max_violation_records: usize,
}

impl GateConfig {
    pub fn ebu_r128_default(
        sample_rate_hz: u32,
        channels: Vec<ChannelRole>,
    ) -> Result<Self, LoudnessGateError> {
        let config = Self {
            sample_rate_hz,
            channels,
            momentary_window_ms: DEFAULT_MOMENTARY_WINDOW_MS,
            momentary_hop_ms: DEFAULT_MOMENTARY_HOP_MS,
            short_term_window_ms: DEFAULT_SHORT_TERM_WINDOW_MS,
            short_term_hop_ms: DEFAULT_SHORT_TERM_HOP_MS,
            absolute_gate_lufs: DEFAULT_ABSOLUTE_GATE_LUFS,
            relative_gate_lu: DEFAULT_RELATIVE_GATE_LU,
            lra_relative_gate_lu: DEFAULT_LRA_RELATIVE_GATE_LU,
            lra_low_percentile: DEFAULT_LRA_LOW_PERCENTILE,
            lra_high_percentile: DEFAULT_LRA_HIGH_PERCENTILE,
            max_violation_records: DEFAULT_MAX_VIOLATION_RECORDS,
        };
        config.validate()?;
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), LoudnessGateError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.channels.is_empty() {
            return Err(LoudnessGateError::InvalidChannelCount { channel_count: 0 });
        }
        if self.momentary_window_ms == 0 {
            return Err(LoudnessGateError::InvalidWindowSpec {
                field: "momentary_window_ms",
                value: self.momentary_window_ms,
            });
        }
        if self.momentary_hop_ms == 0 {
            return Err(LoudnessGateError::InvalidWindowSpec {
                field: "momentary_hop_ms",
                value: self.momentary_hop_ms,
            });
        }
        if self.short_term_window_ms == 0 {
            return Err(LoudnessGateError::InvalidWindowSpec {
                field: "short_term_window_ms",
                value: self.short_term_window_ms,
            });
        }
        if self.short_term_hop_ms == 0 {
            return Err(LoudnessGateError::InvalidWindowSpec {
                field: "short_term_hop_ms",
                value: self.short_term_hop_ms,
            });
        }
        if !self.absolute_gate_lufs.is_finite() || self.absolute_gate_lufs > 0.0 {
            return Err(LoudnessGateError::InvalidThreshold {
                field: "absolute_gate_lufs",
                value_db: self.absolute_gate_lufs,
            });
        }
        if !self.relative_gate_lu.is_finite() || self.relative_gate_lu > 0.0 {
            return Err(LoudnessGateError::InvalidThreshold {
                field: "relative_gate_lu",
                value_db: self.relative_gate_lu,
            });
        }
        if !self.lra_relative_gate_lu.is_finite() || self.lra_relative_gate_lu > 0.0 {
            return Err(LoudnessGateError::InvalidThreshold {
                field: "lra_relative_gate_lu",
                value_db: self.lra_relative_gate_lu,
            });
        }
        if !self.lra_low_percentile.is_finite()
            || !self.lra_high_percentile.is_finite()
            || self.lra_low_percentile < 0.0
            || self.lra_high_percentile > 1.0
            || self.lra_low_percentile >= self.lra_high_percentile
        {
            return Err(LoudnessGateError::InvalidPercentileBounds {
                low: self.lra_low_percentile,
                high: self.lra_high_percentile,
            });
        }
        Ok(())
    }

    pub fn ms_to_samples(&self, ms: u32) -> usize {
        let total = u64::from(self.sample_rate_hz) * u64::from(ms) / 1000;
        if total == 0 {
            1
        } else {
            match usize::try_from(total) {
                Ok(count) => count,
                Err(_) => usize::MAX,
            }
        }
    }

    pub fn momentary_window_samples(&self) -> usize {
        self.ms_to_samples(self.momentary_window_ms)
    }

    pub fn momentary_hop_samples(&self) -> usize {
        self.ms_to_samples(self.momentary_hop_ms)
    }

    pub fn short_term_window_samples(&self) -> usize {
        self.ms_to_samples(self.short_term_window_ms)
    }

    pub fn short_term_hop_samples(&self) -> usize {
        self.ms_to_samples(self.short_term_hop_ms)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlatformTargetProfile {
    pub profile_id: String,
    pub display_name: String,
    pub target_integrated_lufs: f64,
    pub tolerance_lu: f64,
    pub max_true_peak_dbtp: f64,
    pub min_lra_lu: Option<f64>,
    pub max_lra_lu: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct TargetProfileRegistry {
    profiles: BTreeMap<String, PlatformTargetProfile>,
}

impl TargetProfileRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn with_standard_profiles() -> Self {
        let mut registry = Self::new();
        let standards = [
            PlatformTargetProfile {
                profile_id: String::from("ebu_r128_broadcast"),
                display_name: String::from("EBU R128 广播电视标准"),
                target_integrated_lufs: -23.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: None,
                max_lra_lu: Some(20.0),
            },
            PlatformTargetProfile {
                profile_id: String::from("atsc_a85_us"),
                display_name: String::from("ATSC A/85 北美广播标准"),
                target_integrated_lufs: -24.0,
                tolerance_lu: 2.0,
                max_true_peak_dbtp: -2.0,
                min_lra_lu: None,
                max_lra_lu: Some(20.0),
            },
            PlatformTargetProfile {
                profile_id: String::from("streaming_spotify"),
                display_name: String::from("Spotify 流媒体参考"),
                target_integrated_lufs: -14.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: None,
                max_lra_lu: None,
            },
            PlatformTargetProfile {
                profile_id: String::from("streaming_apple"),
                display_name: String::from("Apple Music 流媒体参考"),
                target_integrated_lufs: -16.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: None,
                max_lra_lu: None,
            },
            PlatformTargetProfile {
                profile_id: String::from("streaming_youtube"),
                display_name: String::from("YouTube 流媒体参考"),
                target_integrated_lufs: -14.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: None,
                max_lra_lu: None,
            },
            PlatformTargetProfile {
                profile_id: String::from("podcast_mono"),
                display_name: String::from("播客单声道参考"),
                target_integrated_lufs: -19.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: Some(2.0),
                max_lra_lu: Some(15.0),
            },
            PlatformTargetProfile {
                profile_id: String::from("podcast_stereo"),
                display_name: String::from("播客立体声参考"),
                target_integrated_lufs: -16.0,
                tolerance_lu: 1.0,
                max_true_peak_dbtp: -1.0,
                min_lra_lu: Some(2.0),
                max_lra_lu: Some(15.0),
            },
        ];
        for profile in standards {
            registry
                .profiles
                .insert(profile.profile_id.clone(), profile);
        }
        registry
    }

    pub fn register(&mut self, profile: PlatformTargetProfile) -> Result<(), LoudnessGateError> {
        if self.profiles.contains_key(&profile.profile_id) {
            return Err(LoudnessGateError::DuplicateTargetProfile {
                profile_id: profile.profile_id,
            });
        }
        self.profiles.insert(profile.profile_id.clone(), profile);
        Ok(())
    }

    pub fn get(&self, profile_id: &str) -> Result<&PlatformTargetProfile, LoudnessGateError> {
        self.profiles
            .get(profile_id)
            .ok_or_else(|| LoudnessGateError::UnknownTargetProfile {
                profile_id: String::from(profile_id),
            })
    }

    pub fn profile_ids(&self) -> Vec<String> {
        self.profiles.keys().cloned().collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = &PlatformTargetProfile> {
        self.profiles.values()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessBlock {
    pub block_index: usize,
    pub start_sample: u64,
    pub end_sample: u64,
    pub mean_square_weighted: f64,
    pub loudness_lufs: f64,
    pub passed_absolute_gate: bool,
    pub passed_relative_gate: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IntegratedGateResult {
    pub total_blocks: usize,
    pub absolute_gated_blocks: usize,
    pub relative_gated_blocks: usize,
    pub absolute_threshold_lufs: f64,
    pub intermediate_loudness_lufs: Option<f64>,
    pub relative_threshold_lufs: Option<f64>,
    pub integrated_lufs: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessRangeResult {
    pub total_short_term_blocks: usize,
    pub absolute_gated_blocks: usize,
    pub relative_gated_blocks: usize,
    pub relative_threshold_lufs: Option<f64>,
    pub low_percentile_lufs: Option<f64>,
    pub high_percentile_lufs: Option<f64>,
    pub lra_lu: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TruePeakSeverity {
    Warning,
    Violation,
    Critical,
}

impl TruePeakSeverity {
    pub fn as_key(self) -> &'static str {
        match self {
            Self::Warning => "warning",
            Self::Violation => "violation",
            Self::Critical => "critical",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TruePeakViolationEvent {
    pub event_id: u64,
    pub sample_index: u64,
    pub channel_index: usize,
    pub channel_role: ChannelRole,
    pub measured_dbtp: f64,
    pub threshold_dbtp: f64,
    pub overshoot_db: f64,
    pub severity: TruePeakSeverity,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TruePeakSummary {
    pub max_true_peak_linear: f64,
    pub max_true_peak_dbtp: f64,
    pub peak_sample_index: Option<u64>,
    pub peak_channel_index: Option<usize>,
    pub violation_count: usize,
    pub critical_count: usize,
    pub channel_peaks_dbtp: BTreeMap<usize, f64>,
    pub violations: Vec<TruePeakViolationEvent>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComplianceStatus {
    Compliant,
    NonCompliant,
    InsufficientProgram,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceViolationDetail {
    pub metric: &'static str,
    pub measured: f64,
    pub limit: f64,
    pub delta: f64,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlatformComplianceReport {
    pub profile_id: String,
    pub status: ComplianceStatus,
    pub integrated_lufs: Option<f64>,
    pub target_lufs: f64,
    pub loudness_delta_lu: Option<f64>,
    pub lra_lu: Option<f64>,
    pub max_true_peak_dbtp: f64,
    pub max_true_peak_limit_dbtp: f64,
    pub violations: Vec<ComplianceViolationDetail>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessAnalysisReport {
    pub total_frames: u64,
    pub momentary_blocks: Vec<LoudnessBlock>,
    pub short_term_blocks: Vec<LoudnessBlock>,
    pub max_momentary_lufs: Option<f64>,
    pub max_short_term_lufs: Option<f64>,
    pub integrated: IntegratedGateResult,
    pub loudness_range: LoudnessRangeResult,
    pub true_peak: TruePeakSummary,
    pub platform_reports: BTreeMap<String, PlatformComplianceReport>,
    pub severity_counts: BTreeMap<String, usize>,
    pub exceeded_channels: BTreeSet<usize>,
}

pub fn mean_square_to_lufs(mean_square: f64) -> f64 {
    if !mean_square.is_finite() || mean_square <= MIN_ENERGY_FLOOR {
        return f64::NEG_INFINITY;
    }
    BS1770_DB_OFFSET + 10.0 * mean_square.log10()
}

pub fn linear_to_dbtp(amplitude: f64) -> f64 {
    let abs_amp = amplitude.abs();
    if !abs_amp.is_finite() || abs_amp <= 1.0e-12 {
        return f64::NEG_INFINITY;
    }
    20.0 * abs_amp.log10()
}

pub fn compute_percentile(
    sorted_values: &[f64],
    percentile: f64,
) -> Result<f64, LoudnessGateError> {
    if !percentile.is_finite() || !(0.0..=1.0).contains(&percentile) {
        return Err(LoudnessGateError::InvalidPercentile { value: percentile });
    }
    if sorted_values.is_empty() {
        return Err(LoudnessGateError::InsufficientGatedBlocks {
            kind: "分位计算",
            found: 0,
            required: 1,
        });
    }
    if sorted_values.len() == 1 {
        return Ok(sorted_values[0]);
    }
    let pos = percentile * (sorted_values.len() - 1) as f64;
    let low_idx = pos.floor() as usize;
    let high_idx = pos.ceil() as usize;
    let frac = pos - low_idx as f64;
    Ok(sorted_values[low_idx] + (sorted_values[high_idx] - sorted_values[low_idx]) * frac)
}

#[derive(Debug, Clone)]
struct SlidingEnergyWindow {
    window_samples: usize,
    hop_samples: usize,
    buffer: VecDeque<f64>,
    running_sum: f64,
    samples_since_emit: usize,
    total_samples: u64,
    next_block_index: usize,
}

impl SlidingEnergyWindow {
    fn new(window_samples: usize, hop_samples: usize) -> Self {
        Self {
            window_samples,
            hop_samples,
            buffer: VecDeque::with_capacity(window_samples),
            running_sum: 0.0,
            samples_since_emit: 0,
            total_samples: 0,
            next_block_index: 0,
        }
    }

    fn push(&mut self, weighted_square_sum: f64) -> Option<LoudnessBlock> {
        self.buffer.push_back(weighted_square_sum);
        self.running_sum += weighted_square_sum;
        self.total_samples += 1;

        if self.buffer.len() > self.window_samples {
            if let Some(oldest) = self.buffer.pop_front() {
                self.running_sum = (self.running_sum - oldest).max(0.0);
            }
        }

        if self.buffer.len() < self.window_samples {
            return None;
        }

        self.samples_since_emit += 1;
        if self.next_block_index == 0 || self.samples_since_emit >= self.hop_samples {
            self.samples_since_emit = 0;
            let block_index = self.next_block_index;
            self.next_block_index += 1;
            let mean_square_weighted = self.running_sum / self.window_samples as f64;
            let start_sample = self
                .total_samples
                .saturating_sub(self.window_samples as u64);
            return Some(LoudnessBlock {
                block_index,
                start_sample,
                end_sample: self.total_samples,
                mean_square_weighted,
                loudness_lufs: mean_square_to_lufs(mean_square_weighted),
                passed_absolute_gate: false,
                passed_relative_gate: false,
            });
        }
        None
    }

    fn reset(&mut self) {
        self.buffer.clear();
        self.running_sum = 0.0;
        self.samples_since_emit = 0;
        self.total_samples = 0;
        self.next_block_index = 0;
    }
}

#[derive(Debug, Clone)]
struct ChannelPeakState {
    history: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    write_pos: usize,
    peak_linear: f64,
}

impl ChannelPeakState {
    fn new() -> Self {
        Self {
            history: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            write_pos: 0,
            peak_linear: 0.0,
        }
    }

    fn push_and_estimate(&mut self, sample: f64) -> f64 {
        self.history[self.write_pos] = sample;
        let phases = [
            FIR_4X_PHASE_0,
            FIR_4X_PHASE_1,
            FIR_4X_PHASE_2,
            FIR_4X_PHASE_3,
        ];
        let mut local_peak = 0.0_f64;
        for phase in &phases {
            let mut acc = 0.0_f64;
            for (tap_idx, coeff) in phase.iter().enumerate().take(TRUE_PEAK_TAPS_PER_PHASE) {
                let idx = (self.write_pos + TRUE_PEAK_TAPS_PER_PHASE - tap_idx)
                    % TRUE_PEAK_TAPS_PER_PHASE;
                acc += self.history[idx] * coeff;
            }
            let mag = acc.abs();
            if mag > local_peak {
                local_peak = mag;
            }
        }
        let direct = sample.abs();
        if direct > local_peak {
            local_peak = direct;
        }
        self.write_pos = (self.write_pos + 1) % TRUE_PEAK_TAPS_PER_PHASE;
        if local_peak > self.peak_linear {
            self.peak_linear = local_peak;
        }
        local_peak
    }

    fn reset(&mut self) {
        self.history = [0.0; TRUE_PEAK_TAPS_PER_PHASE];
        self.write_pos = 0;
        self.peak_linear = 0.0;
    }
}

pub struct EbuR128GateAnalyzer {
    config: GateConfig,
    coeffs: KWeightingStage,
    filters: Vec<(BiquadState, BiquadState)>,
    peak_states: Vec<ChannelPeakState>,
    momentary_window: SlidingEnergyWindow,
    short_term_window: SlidingEnergyWindow,
    momentary_blocks: Vec<LoudnessBlock>,
    short_term_blocks: Vec<LoudnessBlock>,
    peak_threshold_dbtp: f64,
    max_true_peak_linear: f64,
    peak_sample_index: Option<u64>,
    peak_channel_index: Option<usize>,
    violations: Vec<TruePeakViolationEvent>,
    next_event_id: u64,
    total_frames: u64,
}

impl EbuR128GateAnalyzer {
    pub fn new(config: GateConfig, peak_threshold_dbtp: f64) -> Result<Self, LoudnessGateError> {
        config.validate()?;
        if !peak_threshold_dbtp.is_finite() || peak_threshold_dbtp > 12.0 {
            return Err(LoudnessGateError::InvalidThreshold {
                field: "peak_threshold_dbtp",
                value_db: peak_threshold_dbtp,
            });
        }
        let coeffs = KWeightingStage::for_sample_rate(config.sample_rate_hz)?;
        let channel_count = config.channels.len();
        let filters = vec![(BiquadState::zero(), BiquadState::zero()); channel_count];
        let peak_states = vec![ChannelPeakState::new(); channel_count];
        let momentary_window = SlidingEnergyWindow::new(
            config.momentary_window_samples(),
            config.momentary_hop_samples(),
        );
        let short_term_window = SlidingEnergyWindow::new(
            config.short_term_window_samples(),
            config.short_term_hop_samples(),
        );
        Ok(Self {
            config,
            coeffs,
            filters,
            peak_states,
            momentary_window,
            short_term_window,
            momentary_blocks: Vec::new(),
            short_term_blocks: Vec::new(),
            peak_threshold_dbtp,
            max_true_peak_linear: 0.0,
            peak_sample_index: None,
            peak_channel_index: None,
            violations: Vec::new(),
            next_event_id: 1,
            total_frames: 0,
        })
    }

    pub fn push_frame(&mut self, frame: &[f64]) -> Result<(), LoudnessGateError> {
        let expected = self.config.channels.len();
        if frame.len() != expected {
            return Err(LoudnessGateError::ChannelMismatch {
                expected,
                actual: frame.len(),
                frame_index: self.total_frames,
            });
        }

        let mut weighted_square_sum = 0.0_f64;
        for (ch_idx, &sample) in frame.iter().enumerate() {
            if !sample.is_finite() {
                return Err(LoudnessGateError::NonFiniteSample {
                    channel_index: ch_idx,
                    frame_index: self.total_frames,
                });
            }

            let estimated_peak = self.peak_states[ch_idx].push_and_estimate(sample);
            if estimated_peak > self.max_true_peak_linear {
                self.max_true_peak_linear = estimated_peak;
                self.peak_sample_index = Some(self.total_frames);
                self.peak_channel_index = Some(ch_idx);
            }

            let measured_dbtp = linear_to_dbtp(estimated_peak);
            let overshoot = measured_dbtp - self.peak_threshold_dbtp;
            if overshoot > -WARNING_MARGIN_DB && measured_dbtp.is_finite() {
                let severity = if overshoot >= CRITICAL_OVERSHOOT_DB {
                    TruePeakSeverity::Critical
                } else if overshoot >= 0.0 {
                    TruePeakSeverity::Violation
                } else {
                    TruePeakSeverity::Warning
                };
                if self.violations.len() >= self.config.max_violation_records {
                    return Err(LoudnessGateError::MaxViolationsExceeded {
                        limit: self.config.max_violation_records,
                    });
                }
                self.violations.push(TruePeakViolationEvent {
                    event_id: self.next_event_id,
                    sample_index: self.total_frames,
                    channel_index: ch_idx,
                    channel_role: self.config.channels[ch_idx],
                    measured_dbtp,
                    threshold_dbtp: self.peak_threshold_dbtp,
                    overshoot_db: overshoot,
                    severity,
                });
                self.next_event_id += 1;
            }

            let weight = self.config.channels[ch_idx].bs1770_weight();
            let (pre_state, rlb_state) = &mut self.filters[ch_idx];
            let stage1 = pre_state.process(self.coeffs.pre_filter, sample);
            let filtered = rlb_state.process(self.coeffs.rlb_filter, stage1);
            weighted_square_sum += weight * filtered * filtered;
        }

        if let Some(block) = self.momentary_window.push(weighted_square_sum) {
            self.momentary_blocks.push(block);
        }
        if let Some(block) = self.short_term_window.push(weighted_square_sum) {
            self.short_term_blocks.push(block);
        }

        self.total_frames += 1;
        Ok(())
    }

    pub fn push_interleaved(&mut self, samples: &[f64]) -> Result<(), LoudnessGateError> {
        let ch_count = self.config.channels.len();
        if !samples.len().is_multiple_of(ch_count) {
            return Err(LoudnessGateError::InterleavedLengthMismatch {
                channel_count: ch_count,
                sample_count: samples.len(),
            });
        }
        for chunk in samples.chunks_exact(ch_count) {
            self.push_frame(chunk)?;
        }
        Ok(())
    }

    pub fn reset(&mut self) {
        for (pre_state, rlb_state) in &mut self.filters {
            pre_state.reset();
            rlb_state.reset();
        }
        for state in &mut self.peak_states {
            state.reset();
        }
        self.momentary_window.reset();
        self.short_term_window.reset();
        self.momentary_blocks.clear();
        self.short_term_blocks.clear();
        self.max_true_peak_linear = 0.0;
        self.peak_sample_index = None;
        self.peak_channel_index = None;
        self.violations.clear();
        self.next_event_id = 1;
        self.total_frames = 0;
    }

    pub fn finalize(
        &mut self,
        registry: &TargetProfileRegistry,
    ) -> Result<LoudnessAnalysisReport, LoudnessGateError> {
        let integrated = compute_dual_gated_integrated(
            &mut self.momentary_blocks,
            self.config.absolute_gate_lufs,
            self.config.relative_gate_lu,
        );
        let loudness_range = compute_loudness_range(
            &mut self.short_term_blocks,
            self.config.absolute_gate_lufs,
            self.config.lra_relative_gate_lu,
            self.config.lra_low_percentile,
            self.config.lra_high_percentile,
        )?;

        let mut channel_peaks_dbtp = BTreeMap::new();
        for (idx, state) in self.peak_states.iter().enumerate() {
            channel_peaks_dbtp.insert(idx, linear_to_dbtp(state.peak_linear));
        }

        let mut severity_counts = BTreeMap::new();
        let mut exceeded_channels = BTreeSet::new();
        let mut critical_count = 0usize;
        let mut violation_count = 0usize;

        for event in &self.violations {
            let key = String::from(event.severity.as_key());
            let counter = severity_counts.entry(key).or_insert(0usize);
            *counter += 1;
            if event.severity != TruePeakSeverity::Warning {
                violation_count += 1;
                exceeded_channels.insert(event.channel_index);
            }
            if event.severity == TruePeakSeverity::Critical {
                critical_count += 1;
            }
        }

        let true_peak = TruePeakSummary {
            max_true_peak_linear: self.max_true_peak_linear,
            max_true_peak_dbtp: linear_to_dbtp(self.max_true_peak_linear),
            peak_sample_index: self.peak_sample_index,
            peak_channel_index: self.peak_channel_index,
            violation_count,
            critical_count,
            channel_peaks_dbtp,
            violations: self.violations.clone(),
        };

        let max_momentary_lufs = self
            .momentary_blocks
            .iter()
            .map(|b| b.loudness_lufs)
            .filter(|v| v.is_finite())
            .fold(None, |acc: Option<f64>, v| {
                Some(acc.map_or(v, |m| m.max(v)))
            });

        let max_short_term_lufs = self
            .short_term_blocks
            .iter()
            .map(|b| b.loudness_lufs)
            .filter(|v| v.is_finite())
            .fold(None, |acc: Option<f64>, v| {
                Some(acc.map_or(v, |m| m.max(v)))
            });

        let mut platform_reports = BTreeMap::new();
        for profile in registry.iter() {
            let report =
                evaluate_platform_compliance(&integrated, &loudness_range, &true_peak, profile);
            platform_reports.insert(profile.profile_id.clone(), report);
        }

        Ok(LoudnessAnalysisReport {
            total_frames: self.total_frames,
            momentary_blocks: self.momentary_blocks.clone(),
            short_term_blocks: self.short_term_blocks.clone(),
            max_momentary_lufs,
            max_short_term_lufs,
            integrated,
            loudness_range,
            true_peak,
            platform_reports,
            severity_counts,
            exceeded_channels,
        })
    }
}

pub fn compute_dual_gated_integrated(
    blocks: &mut [LoudnessBlock],
    absolute_gate_lufs: f64,
    relative_gate_lu: f64,
) -> IntegratedGateResult {
    let total_blocks = blocks.len();
    let mut abs_energy_sum = 0.0_f64;
    let mut abs_count = 0usize;

    for block in blocks.iter_mut() {
        let passed = block.loudness_lufs > absolute_gate_lufs && block.loudness_lufs.is_finite();
        block.passed_absolute_gate = passed;
        block.passed_relative_gate = false;
        if passed {
            abs_energy_sum += block.mean_square_weighted;
            abs_count += 1;
        }
    }

    if abs_count == 0 {
        return IntegratedGateResult {
            total_blocks,
            absolute_gated_blocks: 0,
            relative_gated_blocks: 0,
            absolute_threshold_lufs: absolute_gate_lufs,
            intermediate_loudness_lufs: None,
            relative_threshold_lufs: None,
            integrated_lufs: None,
        };
    }

    let intermediate_mean = abs_energy_sum / abs_count as f64;
    let intermediate_lufs = mean_square_to_lufs(intermediate_mean);
    let relative_threshold = intermediate_lufs + relative_gate_lu;

    let mut rel_energy_sum = 0.0_f64;
    let mut rel_count = 0usize;
    for block in blocks.iter_mut() {
        if block.passed_absolute_gate && block.loudness_lufs > relative_threshold {
            block.passed_relative_gate = true;
            rel_energy_sum += block.mean_square_weighted;
            rel_count += 1;
        }
    }

    let integrated_lufs = if rel_count > 0 {
        Some(mean_square_to_lufs(rel_energy_sum / rel_count as f64))
    } else {
        None
    };

    IntegratedGateResult {
        total_blocks,
        absolute_gated_blocks: abs_count,
        relative_gated_blocks: rel_count,
        absolute_threshold_lufs: absolute_gate_lufs,
        intermediate_loudness_lufs: Some(intermediate_lufs),
        relative_threshold_lufs: Some(relative_threshold),
        integrated_lufs,
    }
}

pub fn compute_loudness_range(
    short_term_blocks: &mut [LoudnessBlock],
    absolute_gate_lufs: f64,
    lra_relative_gate_lu: f64,
    low_percentile: f64,
    high_percentile: f64,
) -> Result<LoudnessRangeResult, LoudnessGateError> {
    if !low_percentile.is_finite()
        || !high_percentile.is_finite()
        || low_percentile < 0.0
        || high_percentile > 1.0
        || low_percentile >= high_percentile
    {
        return Err(LoudnessGateError::InvalidPercentileBounds {
            low: low_percentile,
            high: high_percentile,
        });
    }

    let total_short_term_blocks = short_term_blocks.len();
    let mut abs_energy_sum = 0.0_f64;
    let mut abs_count = 0usize;

    for block in short_term_blocks.iter_mut() {
        let passed = block.loudness_lufs > absolute_gate_lufs && block.loudness_lufs.is_finite();
        block.passed_absolute_gate = passed;
        block.passed_relative_gate = false;
        if passed {
            abs_energy_sum += block.mean_square_weighted;
            abs_count += 1;
        }
    }

    if abs_count == 0 {
        return Ok(LoudnessRangeResult {
            total_short_term_blocks,
            absolute_gated_blocks: 0,
            relative_gated_blocks: 0,
            relative_threshold_lufs: None,
            low_percentile_lufs: None,
            high_percentile_lufs: None,
            lra_lu: None,
        });
    }

    let avg_lufs = mean_square_to_lufs(abs_energy_sum / abs_count as f64);
    let relative_threshold = avg_lufs + lra_relative_gate_lu;

    let mut gated_values = Vec::new();
    for block in short_term_blocks.iter_mut() {
        if block.passed_absolute_gate && block.loudness_lufs > relative_threshold {
            block.passed_relative_gate = true;
            gated_values.push(block.loudness_lufs);
        }
    }

    if gated_values.is_empty() {
        return Ok(LoudnessRangeResult {
            total_short_term_blocks,
            absolute_gated_blocks: abs_count,
            relative_gated_blocks: 0,
            relative_threshold_lufs: Some(relative_threshold),
            low_percentile_lufs: None,
            high_percentile_lufs: None,
            lra_lu: None,
        });
    }

    gated_values.sort_by(|a, b| a.total_cmp(b));
    let low_val = compute_percentile(&gated_values, low_percentile)?;
    let high_val = compute_percentile(&gated_values, high_percentile)?;

    Ok(LoudnessRangeResult {
        total_short_term_blocks,
        absolute_gated_blocks: abs_count,
        relative_gated_blocks: gated_values.len(),
        relative_threshold_lufs: Some(relative_threshold),
        low_percentile_lufs: Some(low_val),
        high_percentile_lufs: Some(high_val),
        lra_lu: Some((high_val - low_val).max(0.0)),
    })
}

pub fn evaluate_platform_compliance(
    integrated: &IntegratedGateResult,
    loudness_range: &LoudnessRangeResult,
    true_peak: &TruePeakSummary,
    profile: &PlatformTargetProfile,
) -> PlatformComplianceReport {
    let mut violations = Vec::new();

    let Some(measured_lufs) = integrated.integrated_lufs else {
        return PlatformComplianceReport {
            profile_id: profile.profile_id.clone(),
            status: ComplianceStatus::InsufficientProgram,
            integrated_lufs: None,
            target_lufs: profile.target_integrated_lufs,
            loudness_delta_lu: None,
            lra_lu: loudness_range.lra_lu,
            max_true_peak_dbtp: true_peak.max_true_peak_dbtp,
            max_true_peak_limit_dbtp: profile.max_true_peak_dbtp,
            violations,
        };
    };

    let delta_lu = measured_lufs - profile.target_integrated_lufs;
    if delta_lu.abs() > profile.tolerance_lu {
        violations.push(ComplianceViolationDetail {
            metric: "integrated_lufs",
            measured: measured_lufs,
            limit: profile.target_integrated_lufs,
            delta: delta_lu,
            description: format!(
                "积分响度 {:.2} LUFS 超出目标 {:.2} ± {:.2} LU 容差范围",
                measured_lufs, profile.target_integrated_lufs, profile.tolerance_lu
            ),
        });
    }

    if true_peak.max_true_peak_dbtp.is_finite()
        && true_peak.max_true_peak_dbtp > profile.max_true_peak_dbtp
    {
        let tp_delta = true_peak.max_true_peak_dbtp - profile.max_true_peak_dbtp;
        violations.push(ComplianceViolationDetail {
            metric: "true_peak_dbtp",
            measured: true_peak.max_true_peak_dbtp,
            limit: profile.max_true_peak_dbtp,
            delta: tp_delta,
            description: format!(
                "真峰值 {:.2} dBTP 超过上限 {:.2} dBTP（超出 {:.2} dB）",
                true_peak.max_true_peak_dbtp, profile.max_true_peak_dbtp, tp_delta
            ),
        });
    }

    if let Some(lra) = loudness_range.lra_lu {
        if let Some(min_lra) = profile.min_lra_lu {
            if lra < min_lra {
                violations.push(ComplianceViolationDetail {
                    metric: "lra_min_lu",
                    measured: lra,
                    limit: min_lra,
                    delta: lra - min_lra,
                    description: format!("响度范围 LRA {:.2} LU 低于下限 {:.2} LU", lra, min_lra),
                });
            }
        }
        if let Some(max_lra) = profile.max_lra_lu {
            if lra > max_lra {
                violations.push(ComplianceViolationDetail {
                    metric: "lra_max_lu",
                    measured: lra,
                    limit: max_lra,
                    delta: lra - max_lra,
                    description: format!("响度范围 LRA {:.2} LU 高于上限 {:.2} LU", lra, max_lra),
                });
            }
        }
    }

    let status = if violations.is_empty() {
        ComplianceStatus::Compliant
    } else {
        ComplianceStatus::NonCompliant
    };

    PlatformComplianceReport {
        profile_id: profile.profile_id.clone(),
        status,
        integrated_lufs: Some(measured_lufs),
        target_lufs: profile.target_integrated_lufs,
        loudness_delta_lu: Some(delta_lu),
        lra_lu: loudness_range.lra_lu,
        max_true_peak_dbtp: true_peak.max_true_peak_dbtp,
        max_true_peak_limit_dbtp: profile.max_true_peak_dbtp,
        violations,
    }
}

pub fn fir_phase_count() -> usize {
    TRUE_PEAK_PHASES
}

#[cfg(test)]
mod tests;
