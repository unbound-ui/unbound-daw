use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExportTargetStandard {
    StreamingSpotify,
    StreamingAppleMusic,
    StreamingYouTube,
    BroadcastEbuR128,
    BroadcastAtscA85,
    PodcastStereo,
    PodcastMono,
    Custom,
}

impl ExportTargetStandard {
    pub fn default_target_lufs(self) -> f64 {
        match self {
            Self::StreamingSpotify | Self::StreamingYouTube => -14.0,
            Self::StreamingAppleMusic | Self::PodcastStereo => -16.0,
            Self::BroadcastEbuR128 => -23.0,
            Self::BroadcastAtscA85 => -24.0,
            Self::PodcastMono => -19.0,
            Self::Custom => -14.0,
        }
    }

    pub fn default_ceiling_dbtp(self) -> f64 {
        match self {
            Self::BroadcastAtscA85 => -2.0,
            Self::StreamingSpotify
            | Self::StreamingAppleMusic
            | Self::StreamingYouTube
            | Self::BroadcastEbuR128
            | Self::PodcastStereo
            | Self::PodcastMono
            | Self::Custom => -1.0,
        }
    }

    pub fn default_max_lra_lu(self) -> f64 {
        match self {
            Self::StreamingSpotify | Self::StreamingYouTube => 11.0,
            Self::StreamingAppleMusic => 12.0,
            Self::BroadcastEbuR128 => 18.0,
            Self::BroadcastAtscA85 => 15.0,
            Self::PodcastStereo => 9.0,
            Self::PodcastMono => 8.0,
            Self::Custom => 14.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OversampleFactor {
    X4,
    X8,
    X16,
}

impl OversampleFactor {
    pub fn factor(self) -> u32 {
        match self {
            Self::X4 => 4,
            Self::X8 => 8,
            Self::X16 => 16,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LimiterReleaseMode {
    ProgramDependent,
    FixedMs,
    TransparentLookahead,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationStrategy {
    SinglePassGainOnly,
    TwoPassGainThenLimiter,
    CeilingPriority,
    Bypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DitherMode {
    None,
    TriangularPdf,
    NoiseShaped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Surround51,
    Surround71,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ComplianceVerdict {
    Pass,
    PassWithWarnings,
    Fail,
}

#[derive(Debug, Clone, PartialEq)]
pub enum LoudnessSpecError {
    EmptyProfileId,
    DuplicateProfileId(String),
    ProfileNotFound(String),
    NonFiniteValue {
        field: &'static str,
        value: f64,
    },
    OutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidSampleRate(u32),
    InvalidBitDepth(u8),
    EmptyAudioBuffer,
    InvalidTagKey,
}

impl fmt::Display for LoudnessSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyProfileId => write!(f, "导出响度配置标识不能为空"),
            Self::DuplicateProfileId(id) => write!(f, "导出响度配置标识重复：{id}"),
            Self::ProfileNotFound(id) => write!(f, "未找到指定的导出响度配置：{id}"),
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段 {field} 包含非有限浮点数值：{value}")
            }
            Self::OutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "字段 {field} 数值 {value} 超出合法范围 [{min}, {max}]")
            }
            Self::InvalidSampleRate(sr) => write!(f, "不支持的采样率：{sr} Hz"),
            Self::InvalidBitDepth(bits) => write!(f, "不支持的输出位深：{bits} bit"),
            Self::EmptyAudioBuffer => write!(f, "音频采样缓冲区不能为空"),
            Self::InvalidTagKey => write!(f, "元数据标签键不能为空"),
        }
    }
}

impl Error for LoudnessSpecError {}

fn check_finite_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), LoudnessSpecError> {
    if !value.is_finite() {
        return Err(LoudnessSpecError::NonFiniteValue { field, value });
    }
    if value < min || value > max {
        return Err(LoudnessSpecError::OutOfRange {
            field,
            value,
            min,
            max,
        });
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessMeasurement {
    pub integrated_lufs: f64,
    pub short_term_max_lufs: f64,
    pub momentary_max_lufs: f64,
    pub loudness_range_lu: f64,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub sample_rate_hz: u32,
    pub channel_layout: ChannelLayout,
    pub duration_ms: u64,
}

impl LoudnessMeasurement {
    pub fn validate(&self) -> Result<(), LoudnessSpecError> {
        check_finite_range("integrated_lufs", self.integrated_lufs, -70.0, 0.0)?;
        check_finite_range("short_term_max_lufs", self.short_term_max_lufs, -70.0, 6.0)?;
        check_finite_range("momentary_max_lufs", self.momentary_max_lufs, -70.0, 6.0)?;
        check_finite_range("loudness_range_lu", self.loudness_range_lu, 0.0, 60.0)?;
        check_finite_range("true_peak_dbtp", self.true_peak_dbtp, -120.0, 24.0)?;
        check_finite_range("sample_peak_dbfs", self.sample_peak_dbfs, -120.0, 24.0)?;
        if !(8_000..=384_000).contains(&self.sample_rate_hz) {
            return Err(LoudnessSpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportLoudnessSpec {
    pub profile_id: String,
    pub standard: ExportTargetStandard,
    pub target_lufs: f64,
    pub tolerance_lu: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub max_loudness_range_lu: f64,
    pub oversample: OversampleFactor,
    pub strategy: NormalizationStrategy,
    pub limiter_lookahead_ms: f64,
    pub limiter_release_mode: LimiterReleaseMode,
    pub limiter_release_ms: f64,
    pub limiter_max_gr_db: f64,
    pub dither_mode: DitherMode,
    pub output_bit_depth: u8,
    pub metadata_tags: BTreeMap<String, String>,
}

impl ExportLoudnessSpec {
    pub fn from_standard(profile_id: impl Into<String>, standard: ExportTargetStandard) -> Self {
        Self {
            profile_id: profile_id.into(),
            standard,
            target_lufs: standard.default_target_lufs(),
            tolerance_lu: 0.5,
            true_peak_ceiling_dbtp: standard.default_ceiling_dbtp(),
            max_loudness_range_lu: standard.default_max_lra_lu(),
            oversample: OversampleFactor::X4,
            strategy: NormalizationStrategy::TwoPassGainThenLimiter,
            limiter_lookahead_ms: 1.5,
            limiter_release_mode: LimiterReleaseMode::ProgramDependent,
            limiter_release_ms: 80.0,
            limiter_max_gr_db: 6.0,
            dither_mode: DitherMode::TriangularPdf,
            output_bit_depth: 24,
            metadata_tags: BTreeMap::new(),
        }
    }

    pub fn with_tag(
        &mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<(), LoudnessSpecError> {
        let k = key.into();
        if k.trim().is_empty() {
            return Err(LoudnessSpecError::InvalidTagKey);
        }
        self.metadata_tags.insert(k, value.into());
        Ok(())
    }

    pub fn validate(&self) -> Result<(), LoudnessSpecError> {
        if self.profile_id.trim().is_empty() {
            return Err(LoudnessSpecError::EmptyProfileId);
        }
        check_finite_range("target_lufs", self.target_lufs, -36.0, -5.0)?;
        check_finite_range("tolerance_lu", self.tolerance_lu, 0.1, 3.0)?;
        check_finite_range(
            "true_peak_ceiling_dbtp",
            self.true_peak_ceiling_dbtp,
            -6.0,
            -0.1,
        )?;
        check_finite_range(
            "max_loudness_range_lu",
            self.max_loudness_range_lu,
            1.0,
            30.0,
        )?;
        check_finite_range("limiter_lookahead_ms", self.limiter_lookahead_ms, 0.0, 20.0)?;
        check_finite_range("limiter_release_ms", self.limiter_release_ms, 5.0, 1000.0)?;
        check_finite_range("limiter_max_gr_db", self.limiter_max_gr_db, 0.0, 24.0)?;
        match self.output_bit_depth {
            16 | 24 | 32 => {}
            other => return Err(LoudnessSpecError::InvalidBitDepth(other)),
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizationPlan {
    pub profile_id: String,
    pub desired_gain_db: f64,
    pub applied_gain_db: f64,
    pub linear_gain: f64,
    pub headroom_to_ceiling_db: f64,
    pub estimated_post_lufs: f64,
    pub estimated_pre_limiter_tp_dbtp: f64,
    pub estimated_post_limiter_tp_dbtp: f64,
    pub required_limiter_gr_db: f64,
    pub limiter_engaged: bool,
    pub dither_active: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComplianceReport {
    pub verdict: ComplianceVerdict,
    pub lufs_error_lu: f64,
    pub true_peak_margin_db: f64,
    pub lra_margin_lu: f64,
    pub issues: Vec<String>,
    pub active_flags: BTreeSet<String>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BatchExportManifest {
    specs: BTreeMap<String, ExportLoudnessSpec>,
}

impl BatchExportManifest {
    pub fn new() -> Self {
        Self {
            specs: BTreeMap::new(),
        }
    }

    pub fn register_spec(&mut self, spec: ExportLoudnessSpec) -> Result<(), LoudnessSpecError> {
        spec.validate()?;
        if self.specs.contains_key(&spec.profile_id) {
            return Err(LoudnessSpecError::DuplicateProfileId(spec.profile_id));
        }
        self.specs.insert(spec.profile_id.clone(), spec);
        Ok(())
    }

    pub fn remove_spec(
        &mut self,
        profile_id: &str,
    ) -> Result<ExportLoudnessSpec, LoudnessSpecError> {
        self.specs
            .remove(profile_id)
            .ok_or_else(|| LoudnessSpecError::ProfileNotFound(profile_id.to_string()))
    }

    pub fn len(&self) -> usize {
        self.specs.len()
    }

    pub fn is_empty(&self) -> bool {
        self.specs.is_empty()
    }

    pub fn evaluate_all(
        &self,
        measurement: &LoudnessMeasurement,
    ) -> Result<BTreeMap<String, NormalizationPlan>, LoudnessSpecError> {
        measurement.validate()?;
        let mut results = BTreeMap::new();
        for (id, spec) in &self.specs {
            let plan = plan_normalization(spec, measurement)?;
            results.insert(id.clone(), plan);
        }
        Ok(results)
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 0.0 || !linear.is_finite() {
        return -120.0;
    }
    20.0 * linear.log10()
}

pub fn plan_normalization(
    spec: &ExportLoudnessSpec,
    measurement: &LoudnessMeasurement,
) -> Result<NormalizationPlan, LoudnessSpecError> {
    spec.validate()?;
    measurement.validate()?;

    let desired_gain_db = spec.target_lufs - measurement.integrated_lufs;
    let headroom_to_ceiling_db = spec.true_peak_ceiling_dbtp - measurement.true_peak_dbtp;
    let mut warnings = Vec::new();

    let (applied_gain_db, limiter_engaged, required_limiter_gr_db) = match spec.strategy {
        NormalizationStrategy::Bypass => (0.0, false, 0.0),
        NormalizationStrategy::SinglePassGainOnly | NormalizationStrategy::CeilingPriority => {
            if desired_gain_db > headroom_to_ceiling_db {
                warnings.push("受真峰值天花板限制，仅应用安全增益而未完全达到目标响度".to_string());
                (headroom_to_ceiling_db, false, 0.0)
            } else {
                (desired_gain_db, false, 0.0)
            }
        }
        NormalizationStrategy::TwoPassGainThenLimiter => {
            let pre_limiter_tp = measurement.true_peak_dbtp + desired_gain_db;
            if pre_limiter_tp > spec.true_peak_ceiling_dbtp {
                let overshoot = pre_limiter_tp - spec.true_peak_ceiling_dbtp;
                if overshoot > spec.limiter_max_gr_db {
                    warnings.push(
                        "预估限幅增益衰减超过上限，建议降低目标响度或优化母带动态".to_string(),
                    );
                }
                (desired_gain_db, true, overshoot)
            } else {
                (desired_gain_db, false, 0.0)
            }
        }
    };

    let estimated_pre_limiter_tp_dbtp = measurement.true_peak_dbtp + applied_gain_db;
    let estimated_post_limiter_tp_dbtp = if limiter_engaged {
        spec.true_peak_ceiling_dbtp
    } else {
        estimated_pre_limiter_tp_dbtp
    };
    let estimated_post_lufs =
        measurement.integrated_lufs + applied_gain_db - (required_limiter_gr_db * 0.25);
    let dither_active = spec.dither_mode != DitherMode::None && spec.output_bit_depth < 32;

    if measurement.loudness_range_lu > spec.max_loudness_range_lu {
        warnings.push("输入音频响度范围超出目标规范上限".to_string());
    }
    if measurement.sample_rate_hz >= 96_000 && spec.oversample == OversampleFactor::X4 {
        warnings.push("高采样率工程建议评估是否启用更高倍过采样".to_string());
    }

    Ok(NormalizationPlan {
        profile_id: spec.profile_id.clone(),
        desired_gain_db,
        applied_gain_db,
        linear_gain: db_to_linear(applied_gain_db),
        headroom_to_ceiling_db,
        estimated_post_lufs,
        estimated_pre_limiter_tp_dbtp,
        estimated_post_limiter_tp_dbtp,
        required_limiter_gr_db,
        limiter_engaged,
        dither_active,
        warnings,
    })
}

pub fn verify_post_export(
    spec: &ExportLoudnessSpec,
    post_measurement: &LoudnessMeasurement,
    applied_gr_db: f64,
) -> Result<ComplianceReport, LoudnessSpecError> {
    spec.validate()?;
    post_measurement.validate()?;
    check_finite_range("applied_gr_db", applied_gr_db, 0.0, 48.0)?;

    let lufs_error_lu = post_measurement.integrated_lufs - spec.target_lufs;
    let true_peak_margin_db = spec.true_peak_ceiling_dbtp - post_measurement.true_peak_dbtp;
    let lra_margin_lu = spec.max_loudness_range_lu - post_measurement.loudness_range_lu;

    let mut issues = Vec::new();
    let mut active_flags = BTreeSet::new();
    let mut failed = false;

    if lufs_error_lu.abs() > spec.tolerance_lu {
        failed = true;
        active_flags.insert("LUFS_OUT_OF_TOLERANCE".to_string());
        issues.push("综合响度超出目标容差范围".to_string());
    }

    if true_peak_margin_db < 0.0 {
        failed = true;
        active_flags.insert("TRUE_PEAK_EXCEEDED".to_string());
        issues.push("真峰值超过规范天花板".to_string());
    }

    if lra_margin_lu < 0.0 {
        active_flags.insert("LRA_ABOVE_LIMIT".to_string());
        issues.push("响度范围高于建议上限".to_string());
    }

    if applied_gr_db > spec.limiter_max_gr_db {
        active_flags.insert("LIMITER_GR_EXCESSIVE".to_string());
        issues.push("真峰值限幅器实际衰减量超过配置上限".to_string());
    }

    if post_measurement.channel_layout == ChannelLayout::Mono
        && spec.standard == ExportTargetStandard::PodcastStereo
    {
        active_flags.insert("CHANNEL_LAYOUT_MISMATCH".to_string());
        issues.push("单声道测量结果与立体声播客目标声道布局不一致".to_string());
    }

    let verdict = if failed {
        ComplianceVerdict::Fail
    } else if !issues.is_empty() {
        ComplianceVerdict::PassWithWarnings
    } else {
        ComplianceVerdict::Pass
    };

    Ok(ComplianceReport {
        verdict,
        lufs_error_lu,
        true_peak_margin_db,
        lra_margin_lu,
        issues,
        active_flags,
    })
}

pub fn apply_gain_and_soft_ceiling(
    samples: &[f64],
    gain_db: f64,
    ceiling_dbtp: f64,
) -> Result<Vec<f64>, LoudnessSpecError> {
    if samples.is_empty() {
        return Err(LoudnessSpecError::EmptyAudioBuffer);
    }
    check_finite_range("gain_db", gain_db, -48.0, 48.0)?;
    check_finite_range("ceiling_dbtp", ceiling_dbtp, -12.0, 0.0)?;

    let linear_gain = db_to_linear(gain_db);
    let ceiling_linear = db_to_linear(ceiling_dbtp);
    let mut output = Vec::with_capacity(samples.len());

    for &sample in samples {
        if !sample.is_finite() {
            return Err(LoudnessSpecError::NonFiniteValue {
                field: "samples",
                value: sample,
            });
        }
        let scaled = sample * linear_gain;
        let abs_val = scaled.abs();
        let limited = if abs_val <= ceiling_linear {
            scaled
        } else {
            let excess = (abs_val - ceiling_linear) / ceiling_linear;
            let shaped = ceiling_linear * (1.0 - (1.0 / (1.0 + excess)) * 0.0);
            let soft = ceiling_linear * ((abs_val / ceiling_linear).tanh());
            if soft < shaped {
                soft.copysign(scaled)
            } else {
                shaped.copysign(scaled)
            }
        };
        output.push(limited);
    }

    Ok(output)
}

#[cfg(test)]
mod tests;
