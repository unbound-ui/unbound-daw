use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const DETERMINISM_DIGEST_SCHEMA_VERSION_V1: u32 = 1;
pub const DEFAULT_MAX_ABS_DIFF: f64 = 1e-6;
pub const DEFAULT_MAX_RMS_DIFF: f64 = 1e-7;
pub const DEFAULT_MIN_RMS_DBFS: f64 = -48.0;
pub const DEFAULT_MAX_DC_OFFSET: f64 = 0.02;
pub const DEFAULT_TRUE_PEAK_TOLERANCE_DB: f64 = 0.25;
pub const DEFAULT_CLEAN_MIX_TRUE_PEAK_CEILING_DBTP: f64 = -1.0;
pub const MAX_ALLOWED_NAN_INF: u64 = 0;
pub const MAX_ALLOWED_CLIP_SAMPLES: u64 = 0;
pub const SILENCE_FLOOR_DBFS: f64 = -120.0;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeterminismDigestError {
    EmptyInput { field: &'static str },
    NonFiniteValue { field: &'static str },
    OutOfRange { field: &'static str, detail: String },
    LengthMismatch { expected: usize, actual: usize },
    InvalidChannelCount { channels: u16 },
    UnsupportedSchemaVersion { version: u32 },
    DigestMismatch { expected: String, actual: String },
}

impl fmt::Display for DeterminismDigestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyInput { field } => {
                write!(f, "输入字段 `{field}` 不能为空")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 `{field}` 包含非有限数值（NaN 或无穷大）")
            }
            Self::OutOfRange { field, detail } => {
                write!(f, "字段 `{field}` 超出有效范围：{detail}")
            }
            Self::LengthMismatch { expected, actual } => {
                write!(
                    f,
                    "采样序列长度不一致：期望 {expected} 个采样点，实际 {actual} 个采样点"
                )
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效的声道数：{channels}，声道数必须大于 0")
            }
            Self::UnsupportedSchemaVersion { version } => {
                write!(f, "不支持的指纹契约版本号：{version}")
            }
            Self::DigestMismatch { expected, actual } => {
                write!(f, "渲染指纹校验不匹配：期望 `{expected}`，实际 `{actual}`")
            }
        }
    }
}

impl Error for DeterminismDigestError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RenderProfile {
    OfflineBounce,
    RealtimeTap,
    DistPerfGate,
    SoakLongRun,
}

impl RenderProfile {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::OfflineBounce => "offline_bounce",
            Self::RealtimeTap => "realtime_tap",
            Self::DistPerfGate => "dist_perf_gate",
            Self::SoakLongRun => "soak_long_run",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SampleEncoding {
    F32LeCanonical,
    F64LeCanonical,
    Pcm24Le,
}

impl SampleEncoding {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::F32LeCanonical => "f32_le_canonical",
            Self::F64LeCanonical => "f64_le_canonical",
            Self::Pcm24Le => "pcm24_le",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderFingerprintConfig {
    pub schema_version: u32,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub block_size_frames: u32,
    pub profile: RenderProfile,
    pub encoding: SampleEncoding,
    pub normalize_negative_zero: bool,
    pub quantize_ulp_mask: u32,
}

impl RenderFingerprintConfig {
    pub fn default_offline_48k_stereo() -> Self {
        Self {
            schema_version: DETERMINISM_DIGEST_SCHEMA_VERSION_V1,
            sample_rate_hz: 48_000,
            channels: 2,
            block_size_frames: 128,
            profile: RenderProfile::OfflineBounce,
            encoding: SampleEncoding::F32LeCanonical,
            normalize_negative_zero: true,
            quantize_ulp_mask: 0xffff_ffff,
        }
    }

    pub fn validate(&self) -> Result<(), DeterminismDigestError> {
        if self.schema_version != DETERMINISM_DIGEST_SCHEMA_VERSION_V1 {
            return Err(DeterminismDigestError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 768_000 {
            return Err(DeterminismDigestError::OutOfRange {
                field: "sample_rate_hz",
                detail: format!(
                    "采样率必须在 1..=768000 之间，实际为 {}",
                    self.sample_rate_hz
                ),
            });
        }
        if self.channels == 0 {
            return Err(DeterminismDigestError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.block_size_frames == 0 || self.block_size_frames > 65_536 {
            return Err(DeterminismDigestError::OutOfRange {
                field: "block_size_frames",
                detail: format!(
                    "缓冲帧数必须在 1..=65536 之间，实际为 {}",
                    self.block_size_frames
                ),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AcousticMetrics {
    pub sample_count: usize,
    pub peak_abs: f64,
    pub rms: f64,
    pub rms_dbfs: f64,
    pub dc_offset: f64,
    pub nan_inf_count: u64,
    pub clip_sample_count: u64,
    pub peak_dbtp_est: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RenderFingerprint {
    pub schema_version: u32,
    pub profile: RenderProfile,
    pub encoding: SampleEncoding,
    pub sample_rate_hz: u32,
    pub channels: u16,
    pub block_size_frames: u32,
    pub frame_count: usize,
    pub digest_fnv1a64: u64,
    pub digest_hex: String,
    pub metrics: AcousticMetrics,
}

impl RenderFingerprint {
    pub fn digest_matches(&self, other: &Self) -> bool {
        self.schema_version == other.schema_version
            && self.sample_rate_hz == other.sample_rate_hz
            && self.channels == other.channels
            && self.frame_count == other.frame_count
            && self.digest_fnv1a64 == other.digest_fnv1a64
    }

    pub fn config_compatible(&self, other: &Self) -> bool {
        self.schema_version == other.schema_version
            && self.sample_rate_hz == other.sample_rate_hz
            && self.channels == other.channels
            && self.encoding == other.encoding
    }

    pub fn to_canonical_manifest(&self) -> String {
        format!(
            "schema_version={}\nprofile={}\nencoding={}\nsample_rate_hz={}\nchannels={}\nblock_size_frames={}\nframe_count={}\ndigest_hex={}\npeak_abs={:.9}\nrms_dbfs={:.6}\ndc_offset={:.9}\nnan_inf_count={}\nclip_sample_count={}\npeak_dbtp_est={:.6}",
            self.schema_version,
            self.profile.as_str(),
            self.encoding.as_str(),
            self.sample_rate_hz,
            self.channels,
            self.block_size_frames,
            self.frame_count,
            self.digest_hex,
            self.metrics.peak_abs,
            self.metrics.rms_dbfs,
            self.metrics.dc_offset,
            self.metrics.nan_inf_count,
            self.metrics.clip_sample_count,
            self.metrics.peak_dbtp_est,
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RegressionThresholds {
    pub max_abs_diff: f64,
    pub max_rms_diff: f64,
    pub min_rms_dbfs: f64,
    pub max_dc_offset: f64,
    pub max_nan_inf_count: u64,
    pub max_clip_sample_count: u64,
    pub max_true_peak_dbtp: f64,
    pub true_peak_tolerance_db: f64,
    pub require_exact_digest: bool,
}

impl RegressionThresholds {
    pub fn commercial_default(max_true_peak_dbtp: f64) -> Self {
        Self {
            max_abs_diff: DEFAULT_MAX_ABS_DIFF,
            max_rms_diff: DEFAULT_MAX_RMS_DIFF,
            min_rms_dbfs: DEFAULT_MIN_RMS_DBFS,
            max_dc_offset: DEFAULT_MAX_DC_OFFSET,
            max_nan_inf_count: MAX_ALLOWED_NAN_INF,
            max_clip_sample_count: MAX_ALLOWED_CLIP_SAMPLES,
            max_true_peak_dbtp,
            true_peak_tolerance_db: DEFAULT_TRUE_PEAK_TOLERANCE_DB,
            require_exact_digest: false,
        }
    }

    pub fn strict_bit_exact(max_true_peak_dbtp: f64) -> Self {
        Self {
            max_abs_diff: 0.0,
            max_rms_diff: 0.0,
            min_rms_dbfs: DEFAULT_MIN_RMS_DBFS,
            max_dc_offset: DEFAULT_MAX_DC_OFFSET,
            max_nan_inf_count: MAX_ALLOWED_NAN_INF,
            max_clip_sample_count: MAX_ALLOWED_CLIP_SAMPLES,
            max_true_peak_dbtp,
            true_peak_tolerance_db: 0.0,
            require_exact_digest: true,
        }
    }

    pub fn validate(&self) -> Result<(), DeterminismDigestError> {
        let fields = [
            ("max_abs_diff", self.max_abs_diff),
            ("max_rms_diff", self.max_rms_diff),
            ("min_rms_dbfs", self.min_rms_dbfs),
            ("max_dc_offset", self.max_dc_offset),
            ("max_true_peak_dbtp", self.max_true_peak_dbtp),
            ("true_peak_tolerance_db", self.true_peak_tolerance_db),
        ];
        for (field, value) in fields {
            if !value.is_finite() {
                return Err(DeterminismDigestError::NonFiniteValue { field });
            }
        }
        if self.max_abs_diff < 0.0 {
            return Err(DeterminismDigestError::OutOfRange {
                field: "max_abs_diff",
                detail: String::from("最大绝对误差阈值不能为负数"),
            });
        }
        if self.max_rms_diff < 0.0 {
            return Err(DeterminismDigestError::OutOfRange {
                field: "max_rms_diff",
                detail: String::from("均方根误差阈值不能为负数"),
            });
        }
        if self.max_dc_offset < 0.0 {
            return Err(DeterminismDigestError::OutOfRange {
                field: "max_dc_offset",
                detail: String::from("直流偏移阈值不能为负数"),
            });
        }
        if self.true_peak_tolerance_db < 0.0 {
            return Err(DeterminismDigestError::OutOfRange {
                field: "true_peak_tolerance_db",
                detail: String::from("真峰值容差不能为负数"),
            });
        }
        Ok(())
    }

    pub fn effective_true_peak_limit_dbtp(&self) -> f64 {
        self.max_true_peak_dbtp + self.true_peak_tolerance_db
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct DiffMetrics {
    pub sample_count: usize,
    pub max_abs_diff: f64,
    pub rms_diff: f64,
    pub mean_abs_diff: f64,
    pub first_divergent_index: Option<usize>,
    pub divergent_sample_count: usize,
    pub non_finite_pair_count: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationCode {
    DigestMismatch,
    LengthMismatch,
    ConfigMismatch,
    MaxAbsDiffExceeded,
    RmsDiffExceeded,
    RmsBelowFloor,
    DcOffsetExceeded,
    NonFiniteDetected,
    ClipDetected,
    TruePeakExceeded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegressionViolation {
    pub code: ViolationCode,
    pub message: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VerdictStatus {
    Pass,
    Fail,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RegressionReport {
    pub status: VerdictStatus,
    pub exact_digest_match: bool,
    pub diff: Option<DiffMetrics>,
    pub violations: Vec<RegressionViolation>,
}

impl RegressionReport {
    pub fn is_pass(&self) -> bool {
        self.status == VerdictStatus::Pass
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BatchSummary {
    pub total_cases: usize,
    pub passed_cases: usize,
    pub failed_cases: usize,
    pub failed_keys: Vec<String>,
    pub violation_counts: BTreeMap<ViolationCode, usize>,
}

impl BatchSummary {
    pub fn all_passed(&self) -> bool {
        self.failed_cases == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RtBudgetTier {
    pub sample_rate_hz: u32,
    pub block_size_frames: u32,
    pub period_limit_us: f64,
    pub rtf_limit_32_tracks: f64,
    pub rtf_limit_64_tracks: f64,
    pub p99_limit_64_tracks_us: f64,
    pub max_limit_64_tracks_us: f64,
    pub allowed_xruns: u32,
}

pub const COMMERCIAL_RT_BUDGET_TABLE: [RtBudgetTier; 6] = [
    RtBudgetTier {
        sample_rate_hz: 44_100,
        block_size_frames: 128,
        period_limit_us: 2_902.0,
        rtf_limit_32_tracks: 0.25,
        rtf_limit_64_tracks: 0.45,
        p99_limit_64_tracks_us: 1_350.0,
        max_limit_64_tracks_us: 1_900.0,
        allowed_xruns: 0,
    },
    RtBudgetTier {
        sample_rate_hz: 48_000,
        block_size_frames: 128,
        period_limit_us: 2_667.0,
        rtf_limit_32_tracks: 0.28,
        rtf_limit_64_tracks: 0.48,
        p99_limit_64_tracks_us: 1_300.0,
        max_limit_64_tracks_us: 1_800.0,
        allowed_xruns: 0,
    },
    RtBudgetTier {
        sample_rate_hz: 48_000,
        block_size_frames: 64,
        period_limit_us: 1_333.0,
        rtf_limit_32_tracks: 0.32,
        rtf_limit_64_tracks: 0.55,
        p99_limit_64_tracks_us: 780.0,
        max_limit_64_tracks_us: 1_000.0,
        allowed_xruns: 0,
    },
    RtBudgetTier {
        sample_rate_hz: 96_000,
        block_size_frames: 256,
        period_limit_us: 2_667.0,
        rtf_limit_32_tracks: 0.42,
        rtf_limit_64_tracks: 0.68,
        p99_limit_64_tracks_us: 1_850.0,
        max_limit_64_tracks_us: 2_200.0,
        allowed_xruns: 0,
    },
    RtBudgetTier {
        sample_rate_hz: 96_000,
        block_size_frames: 128,
        period_limit_us: 1_333.0,
        rtf_limit_32_tracks: 0.45,
        rtf_limit_64_tracks: 0.72,
        p99_limit_64_tracks_us: 960.0,
        max_limit_64_tracks_us: 1_120.0,
        allowed_xruns: 0,
    },
    RtBudgetTier {
        sample_rate_hz: 96_000,
        block_size_frames: 64,
        period_limit_us: 667.0,
        rtf_limit_32_tracks: 0.55,
        rtf_limit_64_tracks: 0.80,
        p99_limit_64_tracks_us: 520.0,
        max_limit_64_tracks_us: 580.0,
        allowed_xruns: 0,
    },
];

pub fn lookup_rt_budget(sample_rate_hz: u32, block_size_frames: u32) -> Option<RtBudgetTier> {
    COMMERCIAL_RT_BUDGET_TABLE.iter().copied().find(|tier| {
        tier.sample_rate_hz == sample_rate_hz && tier.block_size_frames == block_size_frames
    })
}

fn fnv1a_update_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV1A_64_PRIME);
    }
}

pub fn canonicalize_f32(sample: f32, normalize_negative_zero: bool, quantize_ulp_mask: u32) -> f32 {
    if sample == 0.0 && normalize_negative_zero {
        return 0.0;
    }
    if !sample.is_finite() {
        return sample;
    }
    let bits = sample.to_bits() & quantize_ulp_mask;
    f32::from_bits(bits)
}

fn linear_to_dbfs(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return SILENCE_FLOOR_DBFS;
    }
    let db = 20.0 * linear.log10();
    if db < SILENCE_FLOOR_DBFS {
        SILENCE_FLOOR_DBFS
    } else {
        db
    }
}

pub fn compute_render_fingerprint(
    samples: &[f32],
    config: &RenderFingerprintConfig,
) -> Result<RenderFingerprint, DeterminismDigestError> {
    config.validate()?;
    if samples.is_empty() {
        return Err(DeterminismDigestError::EmptyInput { field: "samples" });
    }
    let channel_count = usize::from(config.channels);
    if !samples.len().is_multiple_of(channel_count) {
        return Err(DeterminismDigestError::OutOfRange {
            field: "samples",
            detail: format!(
                "采样总数 {} 不是声道数 {} 的整数倍",
                samples.len(),
                config.channels
            ),
        });
    }

    let mut hash = FNV1A_64_OFFSET_BASIS;
    fnv1a_update_bytes(&mut hash, &config.schema_version.to_le_bytes());
    fnv1a_update_bytes(&mut hash, &config.sample_rate_hz.to_le_bytes());
    fnv1a_update_bytes(&mut hash, &config.channels.to_le_bytes());
    fnv1a_update_bytes(&mut hash, &config.block_size_frames.to_le_bytes());
    fnv1a_update_bytes(&mut hash, config.encoding.as_str().as_bytes());
    fnv1a_update_bytes(&mut hash, &(samples.len() as u64).to_le_bytes());

    let mut sum_sq = 0.0_f64;
    let mut sum = 0.0_f64;
    let mut peak_abs = 0.0_f64;
    let mut nan_inf_count = 0_u64;
    let mut clip_sample_count = 0_u64;
    let mut finite_count = 0_usize;

    for &raw in samples {
        let canonical = canonicalize_f32(
            raw,
            config.normalize_negative_zero,
            config.quantize_ulp_mask,
        );
        fnv1a_update_bytes(&mut hash, &canonical.to_bits().to_le_bytes());
        if !canonical.is_finite() {
            nan_inf_count = nan_inf_count.saturating_add(1);
            continue;
        }
        let val = f64::from(canonical);
        let abs = val.abs();
        if abs > peak_abs {
            peak_abs = abs;
        }
        if abs >= 1.0 {
            clip_sample_count = clip_sample_count.saturating_add(1);
        }
        sum += val;
        sum_sq += val * val;
        finite_count = finite_count.saturating_add(1);
    }

    let (rms, dc_offset) = if finite_count > 0 {
        let denom = finite_count as f64;
        ((sum_sq / denom).sqrt(), sum / denom)
    } else {
        (0.0, 0.0)
    };

    let metrics = AcousticMetrics {
        sample_count: samples.len(),
        peak_abs,
        rms,
        rms_dbfs: linear_to_dbfs(rms),
        dc_offset,
        nan_inf_count,
        clip_sample_count,
        peak_dbtp_est: linear_to_dbfs(peak_abs),
    };

    Ok(RenderFingerprint {
        schema_version: config.schema_version,
        profile: config.profile,
        encoding: config.encoding,
        sample_rate_hz: config.sample_rate_hz,
        channels: config.channels,
        block_size_frames: config.block_size_frames,
        frame_count: samples.len() / channel_count,
        digest_fnv1a64: hash,
        digest_hex: format!("{hash:016x}"),
        metrics,
    })
}

pub fn compute_diff_metrics(
    baseline: &[f32],
    candidate: &[f32],
    abs_tolerance: f64,
) -> Result<DiffMetrics, DeterminismDigestError> {
    if !abs_tolerance.is_finite() || abs_tolerance < 0.0 {
        return Err(DeterminismDigestError::OutOfRange {
            field: "abs_tolerance",
            detail: String::from("绝对误差容差必须为非负有限值"),
        });
    }
    if baseline.len() != candidate.len() {
        return Err(DeterminismDigestError::LengthMismatch {
            expected: baseline.len(),
            actual: candidate.len(),
        });
    }
    if baseline.is_empty() {
        return Err(DeterminismDigestError::EmptyInput { field: "baseline" });
    }

    let mut max_abs_diff = 0.0_f64;
    let mut sum_abs_diff = 0.0_f64;
    let mut sum_sq_diff = 0.0_f64;
    let mut first_divergent_index = None;
    let mut divergent_sample_count = 0_usize;
    let mut non_finite_pair_count = 0_u64;
    let mut finite_pairs = 0_usize;

    for (idx, (&b, &c)) in baseline.iter().zip(candidate.iter()).enumerate() {
        if !b.is_finite() || !c.is_finite() {
            non_finite_pair_count = non_finite_pair_count.saturating_add(1);
            if first_divergent_index.is_none() {
                first_divergent_index = Some(idx);
            }
            divergent_sample_count = divergent_sample_count.saturating_add(1);
            continue;
        }
        let diff = (f64::from(b) - f64::from(c)).abs();
        if diff > max_abs_diff {
            max_abs_diff = diff;
        }
        sum_abs_diff += diff;
        sum_sq_diff += diff * diff;
        finite_pairs = finite_pairs.saturating_add(1);
        if diff > abs_tolerance {
            if first_divergent_index.is_none() {
                first_divergent_index = Some(idx);
            }
            divergent_sample_count = divergent_sample_count.saturating_add(1);
        }
    }

    let (rms_diff, mean_abs_diff) = if finite_pairs > 0 {
        let denom = finite_pairs as f64;
        ((sum_sq_diff / denom).sqrt(), sum_abs_diff / denom)
    } else {
        (0.0, 0.0)
    };

    Ok(DiffMetrics {
        sample_count: baseline.len(),
        max_abs_diff,
        rms_diff,
        mean_abs_diff,
        first_divergent_index,
        divergent_sample_count,
        non_finite_pair_count,
    })
}

fn check_acoustic_thresholds(
    candidate_fp: &RenderFingerprint,
    thresholds: &RegressionThresholds,
    violations: &mut Vec<RegressionViolation>,
) {
    if candidate_fp.metrics.nan_inf_count > thresholds.max_nan_inf_count {
        violations.push(RegressionViolation {
            code: ViolationCode::NonFiniteDetected,
            message: format!(
                "检测到非有限采样点：实际 {} 个，上限 {} 个",
                candidate_fp.metrics.nan_inf_count, thresholds.max_nan_inf_count
            ),
        });
    }
    if candidate_fp.metrics.clip_sample_count > thresholds.max_clip_sample_count {
        violations.push(RegressionViolation {
            code: ViolationCode::ClipDetected,
            message: format!(
                "检测到削波采样点：实际 {} 个，上限 {} 个",
                candidate_fp.metrics.clip_sample_count, thresholds.max_clip_sample_count
            ),
        });
    }
    if candidate_fp.metrics.rms_dbfs < thresholds.min_rms_dbfs {
        violations.push(RegressionViolation {
            code: ViolationCode::RmsBelowFloor,
            message: format!(
                "输出响度低于下限：实际 {:.3} dBFS，要求不低于 {:.3} dBFS",
                candidate_fp.metrics.rms_dbfs, thresholds.min_rms_dbfs
            ),
        });
    }
    if candidate_fp.metrics.dc_offset.abs() > thresholds.max_dc_offset {
        violations.push(RegressionViolation {
            code: ViolationCode::DcOffsetExceeded,
            message: format!(
                "直流偏移超出上限：实际 {:.6}，上限 {:.6}",
                candidate_fp.metrics.dc_offset.abs(),
                thresholds.max_dc_offset
            ),
        });
    }
    let tp_limit = thresholds.effective_true_peak_limit_dbtp();
    if candidate_fp.metrics.peak_dbtp_est > tp_limit {
        violations.push(RegressionViolation {
            code: ViolationCode::TruePeakExceeded,
            message: format!(
                "估算真峰值超出上限：实际 {:.3} dBTP，允许上限 {:.3} dBTP",
                candidate_fp.metrics.peak_dbtp_est, tp_limit
            ),
        });
    }
}

pub fn evaluate_fingerprint_only(
    baseline_fp: &RenderFingerprint,
    candidate_fp: &RenderFingerprint,
    thresholds: &RegressionThresholds,
) -> Result<RegressionReport, DeterminismDigestError> {
    thresholds.validate()?;
    let mut violations = Vec::new();
    if !baseline_fp.config_compatible(candidate_fp) {
        violations.push(RegressionViolation {
            code: ViolationCode::ConfigMismatch,
            message: String::from("基线与候选渲染指纹的契约版本、采样率、声道数或编码不一致"),
        });
    }
    if baseline_fp.frame_count != candidate_fp.frame_count {
        violations.push(RegressionViolation {
            code: ViolationCode::LengthMismatch,
            message: format!(
                "帧数不一致：基线 {} 帧，候选 {} 帧",
                baseline_fp.frame_count, candidate_fp.frame_count
            ),
        });
    }
    let exact_digest_match = baseline_fp.digest_matches(candidate_fp);
    if !exact_digest_match {
        violations.push(RegressionViolation {
            code: ViolationCode::DigestMismatch,
            message: format!(
                "指纹哈希不匹配：基线 `{}`, 候选 `{}`",
                baseline_fp.digest_hex, candidate_fp.digest_hex
            ),
        });
    }
    check_acoustic_thresholds(candidate_fp, thresholds, &mut violations);
    let status = if violations.is_empty() {
        VerdictStatus::Pass
    } else {
        VerdictStatus::Fail
    };
    Ok(RegressionReport {
        status,
        exact_digest_match,
        diff: None,
        violations,
    })
}

pub fn evaluate_regression(
    baseline_fp: &RenderFingerprint,
    candidate_fp: &RenderFingerprint,
    baseline_samples: &[f32],
    candidate_samples: &[f32],
    thresholds: &RegressionThresholds,
) -> Result<RegressionReport, DeterminismDigestError> {
    thresholds.validate()?;
    let mut violations = Vec::new();
    if !baseline_fp.config_compatible(candidate_fp) {
        violations.push(RegressionViolation {
            code: ViolationCode::ConfigMismatch,
            message: String::from("基线与候选渲染指纹的契约版本、采样率、声道数或编码不一致"),
        });
    }
    let exact_digest_match = baseline_fp.digest_matches(candidate_fp);
    if thresholds.require_exact_digest && !exact_digest_match {
        violations.push(RegressionViolation {
            code: ViolationCode::DigestMismatch,
            message: format!(
                "要求逐位一致但指纹不匹配：基线 `{}`, 候选 `{}`",
                baseline_fp.digest_hex, candidate_fp.digest_hex
            ),
        });
    }

    let diff = if baseline_samples.len() != candidate_samples.len() {
        violations.push(RegressionViolation {
            code: ViolationCode::LengthMismatch,
            message: format!(
                "采样序列长度不一致：基线 {} 个采样点，候选 {} 个采样点",
                baseline_samples.len(),
                candidate_samples.len()
            ),
        });
        None
    } else {
        let metrics =
            compute_diff_metrics(baseline_samples, candidate_samples, thresholds.max_abs_diff)?;
        if metrics.non_finite_pair_count > 0 {
            violations.push(RegressionViolation {
                code: ViolationCode::NonFiniteDetected,
                message: format!(
                    "比对过程中检测到 {} 组非有限采样点",
                    metrics.non_finite_pair_count
                ),
            });
        }
        if metrics.max_abs_diff > thresholds.max_abs_diff {
            violations.push(RegressionViolation {
                code: ViolationCode::MaxAbsDiffExceeded,
                message: format!(
                    "最大绝对误差超限：实际 {:.9}，上限 {:.9}",
                    metrics.max_abs_diff, thresholds.max_abs_diff
                ),
            });
        }
        if metrics.rms_diff > thresholds.max_rms_diff {
            violations.push(RegressionViolation {
                code: ViolationCode::RmsDiffExceeded,
                message: format!(
                    "均方根误差超限：实际 {:.9}，上限 {:.9}",
                    metrics.rms_diff, thresholds.max_rms_diff
                ),
            });
        }
        Some(metrics)
    };

    check_acoustic_thresholds(candidate_fp, thresholds, &mut violations);

    let status = if violations.is_empty() {
        VerdictStatus::Pass
    } else {
        VerdictStatus::Fail
    };
    Ok(RegressionReport {
        status,
        exact_digest_match,
        diff,
        violations,
    })
}

pub fn verify_digest_hex(
    fingerprint: &RenderFingerprint,
    expected_hex: &str,
) -> Result<(), DeterminismDigestError> {
    if expected_hex.trim().is_empty() {
        return Err(DeterminismDigestError::EmptyInput {
            field: "expected_hex",
        });
    }
    if fingerprint.digest_hex != expected_hex {
        return Err(DeterminismDigestError::DigestMismatch {
            expected: String::from(expected_hex),
            actual: fingerprint.digest_hex.clone(),
        });
    }
    Ok(())
}

pub fn summarize_batch_verdicts(reports: &BTreeMap<String, RegressionReport>) -> BatchSummary {
    let mut passed_cases = 0_usize;
    let mut failed_cases = 0_usize;
    let mut failed_keys = Vec::new();
    let mut violation_counts = BTreeMap::new();

    for (key, report) in reports {
        if report.is_pass() {
            passed_cases = passed_cases.saturating_add(1);
        } else {
            failed_cases = failed_cases.saturating_add(1);
            failed_keys.push(key.clone());
            for violation in &report.violations {
                let entry = violation_counts.entry(violation.code).or_insert(0_usize);
                *entry = entry.saturating_add(1);
            }
        }
    }

    BatchSummary {
        total_cases: reports.len(),
        passed_cases,
        failed_cases,
        failed_keys,
        violation_counts,
    }
}
