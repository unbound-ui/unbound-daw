use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LoudnessTargetPreset {
    EbuR128Broadcast,
    StreamingMusic,
    PodcastStereo,
    PodcastMono,
    FilmStemArchive,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NormalizationMode {
    Disabled,
    IndependentPerStem,
    UnifiedGroupRelative,
    ReferenceTrackAnchored,
    TwoPassTruePeakSafe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TruePeakProtectionMode {
    GainClampOnly,
    SoftLimiterFallback,
    RejectOnOvershoot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Lcr => "左中右三声道",
            Self::Quad => "四声道",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Atmos714 => "7.1.4 沉浸声",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemRole {
    MasterBus,
    Vocal,
    Drums,
    Bass,
    Music,
    Dialogue,
    Sfx,
    Ambience,
    BusStem,
    Custom,
}

impl StemRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MasterBus => "主总线",
            Self::Vocal => "人声",
            Self::Drums => "鼓组",
            Self::Bass => "贝斯",
            Self::Music => "音乐配乐",
            Self::Dialogue => "对白",
            Self::Sfx => "音效",
            Self::Ambience => "环境声",
            Self::BusStem => "编组母线",
            Self::Custom => "自定义",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OutputBitFormat {
    Wav24Bit,
    Wav32BitFloat,
    Flac24Bit,
    Aiff24Bit,
}

impl OutputBitFormat {
    pub fn is_float(self) -> bool {
        matches!(self, Self::Wav32BitFloat)
    }

    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::Wav24Bit | Self::Flac24Bit | Self::Aiff24Bit => 3,
            Self::Wav32BitFloat => 4,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Wav24Bit | Self::Wav32BitFloat => "wav",
            Self::Flac24Bit => "flac",
            Self::Aiff24Bit => "aiff",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DitherMode {
    None,
    Rectangular,
    TriangularPdf,
    NoiseShaped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum OversamplingFactor {
    X1,
    X2,
    X4,
    X8,
}

impl OversamplingFactor {
    pub fn multiplier(self) -> u8 {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
            Self::X8 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProcessingStage {
    DecodeMix,
    MeasurePass1,
    GainTrim,
    TruePeakLimit,
    Dither,
    EncodeWrite,
    VerifyPass2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDisposition {
    Normalized,
    BypassedDisabled,
    BypassedSilent,
    ClampedForPeak,
    LimitedForPeak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StemNormPlanError {
    EmptyPlanId,
    EmptyStemList,
    EmptyStemId {
        index: usize,
    },
    EmptyStemName {
        stem_id: String,
    },
    DuplicateStemId {
        stem_id: String,
    },
    InvalidTargetLufs {
        value: f64,
    },
    InvalidTruePeakCeiling {
        value: f64,
    },
    InvalidToleranceLu {
        value: f64,
    },
    InvalidMaxGainRange {
        min_db: f64,
        max_db: f64,
    },
    InvalidMaxLraLu {
        value: f64,
    },
    InvalidSilenceThreshold {
        value: f64,
    },
    InvalidSampleRate {
        stem_id: String,
        sample_rate_hz: u32,
    },
    InvalidDurationFrames {
        stem_id: String,
    },
    NonFiniteMeasurement {
        stem_id: String,
        field: &'static str,
    },
    InvalidLoudnessRange {
        stem_id: String,
        lra_lu: f64,
    },
    TruePeakBelowSamplePeak {
        stem_id: String,
        true_peak_dbtp: f64,
        sample_peak_dbfs: f64,
    },
    MissingAnchorStem {
        anchor_stem_id: String,
    },
    AnchorStemRequired,
    AnchorStemSilent {
        anchor_stem_id: String,
    },
    PeakOvershootRejected {
        stem_id: String,
        predicted_dbtp: f64,
        ceiling_dbtp: f64,
    },
    InvalidLimiterParams {
        field: &'static str,
    },
    InvalidDitherForFloatFormat,
    InvalidTailFrames {
        tail_frames: u64,
        sample_rate_hz: u32,
    },
    InvalidOversamplingForTruePeak,
    DuplicatePass2Stem {
        stem_id: String,
    },
    UnknownPass2Stem {
        stem_id: String,
    },
}

impl StemNormPlanError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyPlanId => String::from("渲染计划标识不能为空"),
            Self::EmptyStemList => String::from("分轨列表不能为空"),
            Self::EmptyStemId { index } => format!("第 {index} 条分轨的标识不能为空"),
            Self::EmptyStemName { stem_id } => {
                format!("分轨 {stem_id} 的显示名称不能为空")
            }
            Self::DuplicateStemId { stem_id } => {
                format!("检测到重复的分轨标识：{stem_id}")
            }
            Self::InvalidTargetLufs { value } => {
                format!("目标积分响度超出有效范围（-70.0 至 -5.0 LUFS）：{value:.2}")
            }
            Self::InvalidTruePeakCeiling { value } => {
                format!("真峰值上限超出有效范围（-12.0 至 0.0 dBTP）：{value:.2}")
            }
            Self::InvalidToleranceLu { value } => {
                format!("响度容差必须为大于 0 且不超过 6.0 LU 的有限值：{value:.2}")
            }
            Self::InvalidMaxGainRange { min_db, max_db } => {
                format!(
                    "增益限制范围无效：最小增益 {min_db:.2} dB 与最大增益 {max_db:.2} dB 必须为有限值且满足 -48.0 <= 最小 <= 0.0 <= 最大 <= 36.0"
                )
            }
            Self::InvalidMaxLraLu { value } => {
                format!("最大响度范围必须为大于 0 且不超过 40.0 LU 的有限值：{value:.2}")
            }
            Self::InvalidSilenceThreshold { value } => {
                format!("静音判定阈值超出有效范围（-90.0 至 -40.0 LUFS）：{value:.2}")
            }
            Self::InvalidSampleRate {
                stem_id,
                sample_rate_hz,
            } => format!("分轨 {stem_id} 的采样率不受支持：{sample_rate_hz} Hz"),
            Self::InvalidDurationFrames { stem_id } => {
                format!("分轨 {stem_id} 的音频帧长度必须大于 0")
            }
            Self::NonFiniteMeasurement { stem_id, field } => {
                format!("分轨 {stem_id} 的测量字段 {field} 包含非有限数值")
            }
            Self::InvalidLoudnessRange { stem_id, lra_lu } => {
                format!("分轨 {stem_id} 的响度范围 LRA 不能为负数：{lra_lu:.2} LU")
            }
            Self::TruePeakBelowSamplePeak {
                stem_id,
                true_peak_dbtp,
                sample_peak_dbfs,
            } => format!(
                "分轨 {stem_id} 的真峰值 {true_peak_dbtp:.2} dBTP 低于采样峰值 {sample_peak_dbfs:.2} dBFS，测量数据不一致"
            ),
            Self::MissingAnchorStem { anchor_stem_id } => {
                format!("未找到指定的参考锚点分轨：{anchor_stem_id}")
            }
            Self::AnchorStemRequired => {
                String::from("使用参考轨锚定模式时必须指定参考锚点分轨标识")
            }
            Self::AnchorStemSilent { anchor_stem_id } => {
                format!("参考锚点分轨 {anchor_stem_id} 处于静音状态，无法计算归一化增益")
            }
            Self::PeakOvershootRejected {
                stem_id,
                predicted_dbtp,
                ceiling_dbtp,
            } => format!(
                "分轨 {stem_id} 预测真峰值 {predicted_dbtp:.2} dBTP 超过上限 {ceiling_dbtp:.2} dBTP，已按严格策略拒绝"
            ),
            Self::InvalidLimiterParams { field } => {
                format!("真峰值限制器参数无效：{field}")
            }
            Self::InvalidDitherForFloatFormat => String::from("32 位浮点输出格式禁止启用抖动处理"),
            Self::InvalidTailFrames {
                tail_frames,
                sample_rate_hz,
            } => {
                format!("尾音渲染帧数 {tail_frames} 在采样率 {sample_rate_hz} Hz 下超过 30 秒上限")
            }
            Self::InvalidOversamplingForTruePeak => {
                String::from("启用真峰值软限制兜底时过采样倍率至少需要 4 倍")
            }
            Self::DuplicatePass2Stem { stem_id } => {
                format!("二次校验结果中存在重复分轨：{stem_id}")
            }
            Self::UnknownPass2Stem { stem_id } => {
                format!("二次校验结果包含计划中不存在的分轨：{stem_id}")
            }
        }
    }
}

impl fmt::Display for StemNormPlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for StemNormPlanError {}

#[derive(Debug, Clone, PartialEq)]
pub struct LoudnessNormPolicy {
    pub preset: LoudnessTargetPreset,
    pub target_lufs: f64,
    pub true_peak_ceiling_dbtp: f64,
    pub tolerance_lu: f64,
    pub max_lra_lu: f64,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub silence_threshold_lufs: f64,
    pub protection_mode: TruePeakProtectionMode,
    pub limiter_lookahead_ms: f64,
    pub limiter_release_ms: f64,
    pub limiter_oversampling: OversamplingFactor,
    pub limiter_safety_margin_db: f64,
}

impl LoudnessNormPolicy {
    pub fn validate(&self) -> Result<(), StemNormPlanError> {
        if !self.target_lufs.is_finite() || self.target_lufs < -70.0 || self.target_lufs > -5.0 {
            return Err(StemNormPlanError::InvalidTargetLufs {
                value: self.target_lufs,
            });
        }
        if !self.true_peak_ceiling_dbtp.is_finite()
            || self.true_peak_ceiling_dbtp < -12.0
            || self.true_peak_ceiling_dbtp > 0.0
        {
            return Err(StemNormPlanError::InvalidTruePeakCeiling {
                value: self.true_peak_ceiling_dbtp,
            });
        }
        if !self.tolerance_lu.is_finite() || self.tolerance_lu <= 0.0 || self.tolerance_lu > 6.0 {
            return Err(StemNormPlanError::InvalidToleranceLu {
                value: self.tolerance_lu,
            });
        }
        if !self.max_lra_lu.is_finite() || self.max_lra_lu <= 0.0 || self.max_lra_lu > 40.0 {
            return Err(StemNormPlanError::InvalidMaxLraLu {
                value: self.max_lra_lu,
            });
        }
        if !self.max_cut_db.is_finite()
            || !self.max_boost_db.is_finite()
            || self.max_cut_db < -48.0
            || self.max_cut_db > 0.0
            || self.max_boost_db < 0.0
            || self.max_boost_db > 36.0
        {
            return Err(StemNormPlanError::InvalidMaxGainRange {
                min_db: self.max_cut_db,
                max_db: self.max_boost_db,
            });
        }
        if !self.silence_threshold_lufs.is_finite()
            || self.silence_threshold_lufs < -90.0
            || self.silence_threshold_lufs > -40.0
        {
            return Err(StemNormPlanError::InvalidSilenceThreshold {
                value: self.silence_threshold_lufs,
            });
        }
        if !self.limiter_lookahead_ms.is_finite()
            || self.limiter_lookahead_ms < 0.1
            || self.limiter_lookahead_ms > 20.0
        {
            return Err(StemNormPlanError::InvalidLimiterParams {
                field: "前瞻时间"
            });
        }
        if !self.limiter_release_ms.is_finite()
            || self.limiter_release_ms < 5.0
            || self.limiter_release_ms > 1000.0
        {
            return Err(StemNormPlanError::InvalidLimiterParams {
                field: "释放时间"
            });
        }
        if !self.limiter_safety_margin_db.is_finite()
            || self.limiter_safety_margin_db < 0.0
            || self.limiter_safety_margin_db > 3.0
        {
            return Err(StemNormPlanError::InvalidLimiterParams {
                field: "安全余量"
            });
        }
        if self.protection_mode == TruePeakProtectionMode::SoftLimiterFallback
            && self.limiter_oversampling.multiplier() < 4
        {
            return Err(StemNormPlanError::InvalidOversamplingForTruePeak);
        }
        Ok(())
    }
}

pub fn ebu_r128_broadcast_policy() -> LoudnessNormPolicy {
    LoudnessNormPolicy {
        preset: LoudnessTargetPreset::EbuR128Broadcast,
        target_lufs: -23.0,
        true_peak_ceiling_dbtp: -1.0,
        tolerance_lu: 1.0,
        max_lra_lu: 18.0,
        max_boost_db: 24.0,
        max_cut_db: -24.0,
        silence_threshold_lufs: -70.0,
        protection_mode: TruePeakProtectionMode::SoftLimiterFallback,
        limiter_lookahead_ms: 5.0,
        limiter_release_ms: 80.0,
        limiter_oversampling: OversamplingFactor::X4,
        limiter_safety_margin_db: 0.2,
    }
}

pub fn streaming_music_policy() -> LoudnessNormPolicy {
    LoudnessNormPolicy {
        preset: LoudnessTargetPreset::StreamingMusic,
        target_lufs: -14.0,
        true_peak_ceiling_dbtp: -1.0,
        tolerance_lu: 0.5,
        max_lra_lu: 14.0,
        max_boost_db: 18.0,
        max_cut_db: -24.0,
        silence_threshold_lufs: -70.0,
        protection_mode: TruePeakProtectionMode::SoftLimiterFallback,
        limiter_lookahead_ms: 4.0,
        limiter_release_ms: 60.0,
        limiter_oversampling: OversamplingFactor::X4,
        limiter_safety_margin_db: 0.1,
    }
}

pub fn podcast_stereo_policy() -> LoudnessNormPolicy {
    LoudnessNormPolicy {
        preset: LoudnessTargetPreset::PodcastStereo,
        target_lufs: -16.0,
        true_peak_ceiling_dbtp: -1.0,
        tolerance_lu: 1.0,
        max_lra_lu: 12.0,
        max_boost_db: 24.0,
        max_cut_db: -24.0,
        silence_threshold_lufs: -70.0,
        protection_mode: TruePeakProtectionMode::SoftLimiterFallback,
        limiter_lookahead_ms: 5.0,
        limiter_release_ms: 100.0,
        limiter_oversampling: OversamplingFactor::X4,
        limiter_safety_margin_db: 0.2,
    }
}

pub fn podcast_mono_policy() -> LoudnessNormPolicy {
    LoudnessNormPolicy {
        preset: LoudnessTargetPreset::PodcastMono,
        target_lufs: -19.0,
        true_peak_ceiling_dbtp: -1.5,
        tolerance_lu: 1.0,
        max_lra_lu: 10.0,
        max_boost_db: 24.0,
        max_cut_db: -24.0,
        silence_threshold_lufs: -70.0,
        protection_mode: TruePeakProtectionMode::GainClampOnly,
        limiter_lookahead_ms: 5.0,
        limiter_release_ms: 100.0,
        limiter_oversampling: OversamplingFactor::X4,
        limiter_safety_margin_db: 0.2,
    }
}

pub fn film_stem_archive_policy() -> LoudnessNormPolicy {
    LoudnessNormPolicy {
        preset: LoudnessTargetPreset::FilmStemArchive,
        target_lufs: -24.0,
        true_peak_ceiling_dbtp: -2.0,
        tolerance_lu: 0.5,
        max_lra_lu: 20.0,
        max_boost_db: 18.0,
        max_cut_db: -24.0,
        silence_threshold_lufs: -70.0,
        protection_mode: TruePeakProtectionMode::GainClampOnly,
        limiter_lookahead_ms: 5.0,
        limiter_release_ms: 120.0,
        limiter_oversampling: OversamplingFactor::X8,
        limiter_safety_margin_db: 0.3,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemLoudnessMeasurement {
    pub stem_id: String,
    pub display_name: String,
    pub group_id: String,
    pub role: StemRole,
    pub channel_layout: ChannelLayout,
    pub sample_rate_hz: u32,
    pub duration_frames: u64,
    pub integrated_lufs: f64,
    pub short_term_max_lufs: f64,
    pub momentary_max_lufs: f64,
    pub true_peak_dbtp: f64,
    pub sample_peak_dbfs: f64,
    pub loudness_range_lu: f64,
    pub gated_block_count: u64,
    pub is_silent: bool,
}

impl StemLoudnessMeasurement {
    pub fn validate(&self, index: usize) -> Result<(), StemNormPlanError> {
        if self.stem_id.trim().is_empty() {
            return Err(StemNormPlanError::EmptyStemId { index });
        }
        if self.display_name.trim().is_empty() {
            return Err(StemNormPlanError::EmptyStemName {
                stem_id: self.stem_id.clone(),
            });
        }
        if !is_supported_sample_rate(self.sample_rate_hz) {
            return Err(StemNormPlanError::InvalidSampleRate {
                stem_id: self.stem_id.clone(),
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.duration_frames == 0 {
            return Err(StemNormPlanError::InvalidDurationFrames {
                stem_id: self.stem_id.clone(),
            });
        }
        if !self.integrated_lufs.is_finite() {
            return Err(StemNormPlanError::NonFiniteMeasurement {
                stem_id: self.stem_id.clone(),
                field: "积分响度",
            });
        }
        if !self.short_term_max_lufs.is_finite() {
            return Err(StemNormPlanError::NonFiniteMeasurement {
                stem_id: self.stem_id.clone(),
                field: "最大短期响度",
            });
        }
        if !self.momentary_max_lufs.is_finite() {
            return Err(StemNormPlanError::NonFiniteMeasurement {
                stem_id: self.stem_id.clone(),
                field: "最大瞬时响度",
            });
        }
        if !self.true_peak_dbtp.is_finite() {
            return Err(StemNormPlanError::NonFiniteMeasurement {
                stem_id: self.stem_id.clone(),
                field: "真峰值",
            });
        }
        if !self.sample_peak_dbfs.is_finite() {
            return Err(StemNormPlanError::NonFiniteMeasurement {
                stem_id: self.stem_id.clone(),
                field: "采样峰值",
            });
        }
        if !self.loudness_range_lu.is_finite() {
            return Err(StemNormPlanError::NonFiniteMeasurement {
                stem_id: self.stem_id.clone(),
                field: "响度范围",
            });
        }
        if self.loudness_range_lu < 0.0 {
            return Err(StemNormPlanError::InvalidLoudnessRange {
                stem_id: self.stem_id.clone(),
                lra_lu: self.loudness_range_lu,
            });
        }
        if !self.is_silent && self.true_peak_dbtp + 0.05 < self.sample_peak_dbfs {
            return Err(StemNormPlanError::TruePeakBelowSamplePeak {
                stem_id: self.stem_id.clone(),
                true_peak_dbtp: self.true_peak_dbtp,
                sample_peak_dbfs: self.sample_peak_dbfs,
            });
        }
        Ok(())
    }

    pub fn is_effectively_silent(&self, silence_threshold_lufs: f64) -> bool {
        self.is_silent
            || self.gated_block_count == 0
            || self.integrated_lufs <= silence_threshold_lufs
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemBounceNormPlanRequest {
    pub plan_id: String,
    pub mode: NormalizationMode,
    pub policy: LoudnessNormPolicy,
    pub output_format: OutputBitFormat,
    pub dither_mode: DitherMode,
    pub tail_frames: u64,
    pub anchor_stem_id: Option<String>,
    pub require_pass2_verify: bool,
    pub stems: Vec<StemLoudnessMeasurement>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimiterPlanSpec {
    pub enabled: bool,
    pub ceiling_dbtp: f64,
    pub effective_threshold_dbtp: f64,
    pub expected_reduction_db: f64,
    pub lookahead_ms: f64,
    pub release_ms: f64,
    pub oversampling: OversamplingFactor,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemRenderTask {
    pub stem_id: String,
    pub display_name: String,
    pub group_id: String,
    pub role: StemRole,
    pub channel_layout: ChannelLayout,
    pub sample_rate_hz: u32,
    pub total_frames: u64,
    pub output_extension: &'static str,
    pub disposition: StemDisposition,
    pub source_lufs: f64,
    pub source_true_peak_dbtp: f64,
    pub source_lra_lu: f64,
    pub requested_gain_db: f64,
    pub applied_gain_db: f64,
    pub linear_gain_multiplier: f64,
    pub predicted_lufs: f64,
    pub predicted_true_peak_dbtp: f64,
    pub loudness_shortfall_lu: f64,
    pub limiter: LimiterPlanSpec,
    pub dither_mode: DitherMode,
    pub stages: Vec<ProcessingStage>,
    pub estimated_buffer_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GroupGainSummary {
    pub group_id: String,
    pub stem_count: usize,
    pub active_stem_count: usize,
    pub energy_sum_lufs: f64,
    pub applied_group_gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanWarning {
    pub stem_id: Option<String>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlanSummaryStats {
    pub total_stems: usize,
    pub normalized_stems: usize,
    pub bypassed_stems: usize,
    pub silent_stems: usize,
    pub clamped_stems: usize,
    pub limited_stems: usize,
    pub max_applied_boost_db: f64,
    pub max_applied_cut_db: f64,
    pub worst_predicted_true_peak_dbtp: f64,
    pub min_predicted_lufs: Option<f64>,
    pub max_predicted_lufs: Option<f64>,
    pub total_render_frames: u64,
    pub total_estimated_buffer_bytes: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemBounceNormRenderPlan {
    pub plan_id: String,
    pub mode: NormalizationMode,
    pub policy: LoudnessNormPolicy,
    pub output_format: OutputBitFormat,
    pub dither_mode: DitherMode,
    pub tail_frames: u64,
    pub anchor_stem_id: Option<String>,
    pub tasks: Vec<StemRenderTask>,
    pub groups: BTreeMap<String, GroupGainSummary>,
    pub warnings: Vec<PlanWarning>,
    pub stats: PlanSummaryStats,
    pub plan_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pass2StemResult {
    pub stem_id: String,
    pub measured_lufs: f64,
    pub measured_true_peak_dbtp: f64,
    pub measured_lra_lu: f64,
    pub clipped_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditIssue {
    pub severity: AuditSeverity,
    pub stem_id: Option<String>,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditReport {
    pub plan_id: String,
    pub fingerprint_valid: bool,
    pub passed: bool,
    pub error_count: usize,
    pub warning_count: usize,
    pub issues: Vec<AuditIssue>,
}

pub fn build_stem_bounce_norm_plan(
    request: &StemBounceNormPlanRequest,
) -> Result<StemBounceNormRenderPlan, StemNormPlanError> {
    if request.plan_id.trim().is_empty() {
        return Err(StemNormPlanError::EmptyPlanId);
    }
    request.policy.validate()?;
    if request.output_format.is_float() && request.dither_mode != DitherMode::None {
        return Err(StemNormPlanError::InvalidDitherForFloatFormat);
    }
    if request.stems.is_empty() {
        return Err(StemNormPlanError::EmptyStemList);
    }

    let mut seen_ids = BTreeSet::new();
    let mut stem_map = BTreeMap::new();
    for (idx, stem) in request.stems.iter().enumerate() {
        stem.validate(idx)?;
        let max_tail = u64::from(stem.sample_rate_hz).saturating_mul(30);
        if request.tail_frames > max_tail {
            return Err(StemNormPlanError::InvalidTailFrames {
                tail_frames: request.tail_frames,
                sample_rate_hz: stem.sample_rate_hz,
            });
        }
        if !seen_ids.insert(stem.stem_id.clone()) {
            return Err(StemNormPlanError::DuplicateStemId {
                stem_id: stem.stem_id.clone(),
            });
        }
        stem_map.insert(stem.stem_id.clone(), stem);
    }

    let mut anchor_gain_db = 0.0;
    if request.mode == NormalizationMode::ReferenceTrackAnchored {
        let anchor_id = request
            .anchor_stem_id
            .as_deref()
            .filter(|id| !id.trim().is_empty())
            .ok_or(StemNormPlanError::AnchorStemRequired)?;
        let anchor =
            stem_map
                .get(anchor_id)
                .ok_or_else(|| StemNormPlanError::MissingAnchorStem {
                    anchor_stem_id: String::from(anchor_id),
                })?;
        if anchor.is_effectively_silent(request.policy.silence_threshold_lufs) {
            return Err(StemNormPlanError::AnchorStemSilent {
                anchor_stem_id: String::from(anchor_id),
            });
        }
        anchor_gain_db = clamp_gain_db(
            request.policy.target_lufs - anchor.integrated_lufs,
            request.policy.max_cut_db,
            request.policy.max_boost_db,
        );
    }

    let mut group_members: BTreeMap<String, Vec<&StemLoudnessMeasurement>> = BTreeMap::new();
    for stem in stem_map.values() {
        let group_key = if stem.group_id.trim().is_empty() {
            String::from("default")
        } else {
            stem.group_id.clone()
        };
        group_members.entry(group_key).or_default().push(stem);
    }

    let mut groups = BTreeMap::new();
    let mut group_gains = BTreeMap::new();
    for (group_id, members) in &group_members {
        let active: Vec<&&StemLoudnessMeasurement> = members
            .iter()
            .filter(|s| !s.is_effectively_silent(request.policy.silence_threshold_lufs))
            .collect();
        let energy_sum_lufs = if active.is_empty() {
            request.policy.silence_threshold_lufs
        } else {
            sum_loudness_lufs(active.iter().map(|s| s.integrated_lufs))
        };
        let applied_group_gain_db = if active.is_empty() {
            0.0
        } else {
            clamp_gain_db(
                request.policy.target_lufs - energy_sum_lufs,
                request.policy.max_cut_db,
                request.policy.max_boost_db,
            )
        };
        group_gains.insert(group_id.clone(), applied_group_gain_db);
        groups.insert(
            group_id.clone(),
            GroupGainSummary {
                group_id: group_id.clone(),
                stem_count: members.len(),
                active_stem_count: active.len(),
                energy_sum_lufs,
                applied_group_gain_db,
            },
        );
    }

    let mut tasks = Vec::with_capacity(stem_map.len());
    let mut warnings = Vec::new();
    let mut normalized_stems = 0usize;
    let mut bypassed_stems = 0usize;
    let mut silent_stems = 0usize;
    let mut clamped_stems = 0usize;
    let mut limited_stems = 0usize;
    let mut max_applied_boost_db = 0.0f64;
    let mut max_applied_cut_db = 0.0f64;
    let mut worst_predicted_true_peak_dbtp = -144.0f64;
    let mut min_predicted_lufs: Option<f64> = None;
    let mut max_predicted_lufs: Option<f64> = None;
    let mut total_render_frames = 0u64;
    let mut total_estimated_buffer_bytes = 0u64;

    for stem in stem_map.values() {
        let group_key = if stem.group_id.trim().is_empty() {
            String::from("default")
        } else {
            stem.group_id.clone()
        };
        let total_frames = stem.duration_frames.saturating_add(request.tail_frames);
        let is_silent = stem.is_effectively_silent(request.policy.silence_threshold_lufs);

        let raw_requested_gain = match request.mode {
            NormalizationMode::Disabled => 0.0,
            NormalizationMode::IndependentPerStem | NormalizationMode::TwoPassTruePeakSafe => {
                if is_silent {
                    0.0
                } else {
                    request.policy.target_lufs - stem.integrated_lufs
                }
            }
            NormalizationMode::UnifiedGroupRelative => {
                if is_silent {
                    0.0
                } else {
                    group_gains.get(&group_key).copied().unwrap_or(0.0)
                }
            }
            NormalizationMode::ReferenceTrackAnchored => {
                if is_silent {
                    0.0
                } else {
                    anchor_gain_db
                }
            }
        };

        let bounded_gain = if request.mode == NormalizationMode::Disabled || is_silent {
            0.0
        } else {
            clamp_gain_db(
                raw_requested_gain,
                request.policy.max_cut_db,
                request.policy.max_boost_db,
            )
        };

        if request.mode != NormalizationMode::Disabled
            && !is_silent
            && (bounded_gain - raw_requested_gain).abs() > 0.01
        {
            warnings.push(PlanWarning {
                stem_id: Some(stem.stem_id.clone()),
                message_zh: format!(
                    "分轨 {} 期望增益 {:.2} dB 超出策略范围，已限幅为 {:.2} dB",
                    stem.stem_id, raw_requested_gain, bounded_gain
                ),
            });
        }

        if stem.loudness_range_lu > request.policy.max_lra_lu {
            warnings.push(PlanWarning {
                stem_id: Some(stem.stem_id.clone()),
                message_zh: format!(
                    "分轨 {} 的响度范围 {:.2} LU 超过策略建议上限 {:.2} LU",
                    stem.stem_id, stem.loudness_range_lu, request.policy.max_lra_lu
                ),
            });
        }

        let ceiling = request.policy.true_peak_ceiling_dbtp;
        let effective_threshold = ceiling - request.policy.limiter_safety_margin_db;
        let unconstrained_peak = stem.true_peak_dbtp + bounded_gain;

        let mut applied_gain_db = bounded_gain;
        let mut disposition = if request.mode == NormalizationMode::Disabled {
            StemDisposition::BypassedDisabled
        } else if is_silent {
            StemDisposition::BypassedSilent
        } else {
            StemDisposition::Normalized
        };

        let mut limiter = LimiterPlanSpec {
            enabled: false,
            ceiling_dbtp: ceiling,
            effective_threshold_dbtp: effective_threshold,
            expected_reduction_db: 0.0,
            lookahead_ms: request.policy.limiter_lookahead_ms,
            release_ms: request.policy.limiter_release_ms,
            oversampling: request.policy.limiter_oversampling,
        };

        let mut predicted_true_peak_dbtp = unconstrained_peak;

        if request.mode != NormalizationMode::Disabled && !is_silent && unconstrained_peak > ceiling
        {
            let overshoot_db = unconstrained_peak - ceiling;
            match request.policy.protection_mode {
                TruePeakProtectionMode::GainClampOnly => {
                    applied_gain_db = bounded_gain - overshoot_db;
                    predicted_true_peak_dbtp = ceiling;
                    disposition = StemDisposition::ClampedForPeak;
                    warnings.push(PlanWarning {
                        stem_id: Some(stem.stem_id.clone()),
                        message_zh: format!(
                            "分轨 {} 为避免真峰值越界已回调增益 {:.2} dB",
                            stem.stem_id, overshoot_db
                        ),
                    });
                }
                TruePeakProtectionMode::SoftLimiterFallback => {
                    limiter.enabled = true;
                    limiter.expected_reduction_db =
                        (unconstrained_peak - effective_threshold).max(0.0);
                    predicted_true_peak_dbtp = ceiling;
                    disposition = StemDisposition::LimitedForPeak;
                    warnings.push(PlanWarning {
                        stem_id: Some(stem.stem_id.clone()),
                        message_zh: format!(
                            "分轨 {} 预计峰值超标 {:.2} dB，已启用真峰值限制器兜底",
                            stem.stem_id, overshoot_db
                        ),
                    });
                }
                TruePeakProtectionMode::RejectOnOvershoot => {
                    return Err(StemNormPlanError::PeakOvershootRejected {
                        stem_id: stem.stem_id.clone(),
                        predicted_dbtp: unconstrained_peak,
                        ceiling_dbtp: ceiling,
                    });
                }
            }
        }

        let predicted_lufs = if is_silent {
            stem.integrated_lufs
        } else {
            stem.integrated_lufs + applied_gain_db
        };

        let loudness_shortfall_lu = if request.mode == NormalizationMode::Disabled || is_silent {
            0.0
        } else {
            (request.policy.target_lufs - predicted_lufs).max(0.0)
        };

        let mut stages = vec![ProcessingStage::DecodeMix, ProcessingStage::MeasurePass1];
        if applied_gain_db.abs() > 1.0e-6 {
            stages.push(ProcessingStage::GainTrim);
        }
        if limiter.enabled {
            stages.push(ProcessingStage::TruePeakLimit);
        }
        if request.dither_mode != DitherMode::None && !request.output_format.is_float() {
            stages.push(ProcessingStage::Dither);
        }
        stages.push(ProcessingStage::EncodeWrite);
        if request.require_pass2_verify {
            stages.push(ProcessingStage::VerifyPass2);
        }

        let bytes_per_frame = u64::from(stem.channel_layout.channel_count())
            .saturating_mul(request.output_format.bytes_per_sample() as u64);
        let working_buffer_bytes = bytes_per_frame
            .saturating_mul(4096)
            .saturating_mul(u64::from(if limiter.enabled {
                limiter.oversampling.multiplier()
            } else {
                1
            }));
        let estimated_buffer_bytes = total_frames
            .saturating_mul(bytes_per_frame)
            .saturating_add(working_buffer_bytes);

        match disposition {
            StemDisposition::Normalized => normalized_stems += 1,
            StemDisposition::BypassedDisabled => bypassed_stems += 1,
            StemDisposition::BypassedSilent => silent_stems += 1,
            StemDisposition::ClampedForPeak => {
                normalized_stems += 1;
                clamped_stems += 1;
            }
            StemDisposition::LimitedForPeak => {
                normalized_stems += 1;
                limited_stems += 1;
            }
        }

        if applied_gain_db > max_applied_boost_db {
            max_applied_boost_db = applied_gain_db;
        }
        if applied_gain_db < max_applied_cut_db {
            max_applied_cut_db = applied_gain_db;
        }
        if predicted_true_peak_dbtp > worst_predicted_true_peak_dbtp {
            worst_predicted_true_peak_dbtp = predicted_true_peak_dbtp;
        }
        if !is_silent {
            min_predicted_lufs = Some(match min_predicted_lufs {
                Some(cur) => cur.min(predicted_lufs),
                None => predicted_lufs,
            });
            max_predicted_lufs = Some(match max_predicted_lufs {
                Some(cur) => cur.max(predicted_lufs),
                None => predicted_lufs,
            });
        }
        total_render_frames = total_render_frames.saturating_add(total_frames);
        total_estimated_buffer_bytes =
            total_estimated_buffer_bytes.saturating_add(estimated_buffer_bytes);

        tasks.push(StemRenderTask {
            stem_id: stem.stem_id.clone(),
            display_name: stem.display_name.clone(),
            group_id: group_key,
            role: stem.role,
            channel_layout: stem.channel_layout,
            sample_rate_hz: stem.sample_rate_hz,
            total_frames,
            output_extension: request.output_format.extension(),
            disposition,
            source_lufs: stem.integrated_lufs,
            source_true_peak_dbtp: stem.true_peak_dbtp,
            source_lra_lu: stem.loudness_range_lu,
            requested_gain_db: raw_requested_gain,
            applied_gain_db,
            linear_gain_multiplier: db_to_linear(applied_gain_db),
            predicted_lufs,
            predicted_true_peak_dbtp,
            loudness_shortfall_lu,
            limiter,
            dither_mode: request.dither_mode,
            stages,
            estimated_buffer_bytes,
        });
    }

    let stats = PlanSummaryStats {
        total_stems: tasks.len(),
        normalized_stems,
        bypassed_stems,
        silent_stems,
        clamped_stems,
        limited_stems,
        max_applied_boost_db,
        max_applied_cut_db,
        worst_predicted_true_peak_dbtp,
        min_predicted_lufs,
        max_predicted_lufs,
        total_render_frames,
        total_estimated_buffer_bytes,
    };

    let plan_fingerprint = compute_plan_fingerprint(
        &request.plan_id,
        request.mode,
        &request.policy,
        request.output_format,
        request.dither_mode,
        request.tail_frames,
        &tasks,
    );

    Ok(StemBounceNormRenderPlan {
        plan_id: request.plan_id.clone(),
        mode: request.mode,
        policy: request.policy.clone(),
        output_format: request.output_format,
        dither_mode: request.dither_mode,
        tail_frames: request.tail_frames,
        anchor_stem_id: request.anchor_stem_id.clone(),
        tasks,
        groups,
        warnings,
        stats,
        plan_fingerprint,
    })
}

pub fn audit_stem_norm_plan(plan: &StemBounceNormRenderPlan) -> AuditReport {
    let expected_fp = compute_plan_fingerprint(
        &plan.plan_id,
        plan.mode,
        &plan.policy,
        plan.output_format,
        plan.dither_mode,
        plan.tail_frames,
        &plan.tasks,
    );
    let fingerprint_valid = expected_fp == plan.plan_fingerprint;
    let mut issues = Vec::new();

    if !fingerprint_valid {
        issues.push(AuditIssue {
            severity: AuditSeverity::Error,
            stem_id: None,
            code: "FINGERPRINT_MISMATCH",
            message_zh: String::from("渲染计划指纹校验失败，内容可能已被篡改"),
        });
    }

    for task in &plan.tasks {
        if task.predicted_true_peak_dbtp > plan.policy.true_peak_ceiling_dbtp + 1.0e-4 {
            issues.push(AuditIssue {
                severity: AuditSeverity::Error,
                stem_id: Some(task.stem_id.clone()),
                code: "TRUE_PEAK_CEILING_BREACH",
                message_zh: format!(
                    "分轨 {} 预测真峰值 {:.2} dBTP 超出策略上限 {:.2} dBTP",
                    task.stem_id, task.predicted_true_peak_dbtp, plan.policy.true_peak_ceiling_dbtp
                ),
            });
        }
        if task.disposition == StemDisposition::Normalized
            && (task.predicted_lufs - plan.policy.target_lufs).abs() > plan.policy.tolerance_lu
            && plan.mode == NormalizationMode::IndependentPerStem
        {
            issues.push(AuditIssue {
                severity: AuditSeverity::Warning,
                stem_id: Some(task.stem_id.clone()),
                code: "LOUDNESS_TOLERANCE_DRIFT",
                message_zh: format!(
                    "分轨 {} 预测响度 {:.2} LUFS 偏离目标 {:.2} LUFS 超过容差 {:.2} LU",
                    task.stem_id,
                    task.predicted_lufs,
                    plan.policy.target_lufs,
                    plan.policy.tolerance_lu
                ),
            });
        }
        if task.applied_gain_db > 12.0 {
            issues.push(AuditIssue {
                severity: AuditSeverity::Warning,
                stem_id: Some(task.stem_id.clone()),
                code: "EXCESSIVE_BOOST",
                message_zh: format!(
                    "分轨 {} 增益提升达到 {:.2} dB，建议复核底噪抬升风险",
                    task.stem_id, task.applied_gain_db
                ),
            });
        }
    }

    let error_count = issues
        .iter()
        .filter(|i| i.severity == AuditSeverity::Error)
        .count();
    let warning_count = issues
        .iter()
        .filter(|i| i.severity == AuditSeverity::Warning)
        .count();

    AuditReport {
        plan_id: plan.plan_id.clone(),
        fingerprint_valid,
        passed: error_count == 0,
        error_count,
        warning_count,
        issues,
    }
}

pub fn verify_pass2_results(
    plan: &StemBounceNormRenderPlan,
    results: &[Pass2StemResult],
) -> Result<AuditReport, StemNormPlanError> {
    let task_map: BTreeMap<&str, &StemRenderTask> =
        plan.tasks.iter().map(|t| (t.stem_id.as_str(), t)).collect();
    let mut seen = BTreeSet::new();
    let mut issues = Vec::new();

    for res in results {
        if !seen.insert(res.stem_id.as_str()) {
            return Err(StemNormPlanError::DuplicatePass2Stem {
                stem_id: res.stem_id.clone(),
            });
        }
        let task = task_map.get(res.stem_id.as_str()).ok_or_else(|| {
            StemNormPlanError::UnknownPass2Stem {
                stem_id: res.stem_id.clone(),
            }
        })?;
        if res.clipped_samples > 0 {
            issues.push(AuditIssue {
                severity: AuditSeverity::Error,
                stem_id: Some(res.stem_id.clone()),
                code: "PASS2_CLIPPING",
                message_zh: format!(
                    "分轨 {} 二次校验检测到 {} 个削波采样点",
                    res.stem_id, res.clipped_samples
                ),
            });
        }
        if res.measured_true_peak_dbtp > plan.policy.true_peak_ceiling_dbtp + 0.05 {
            issues.push(AuditIssue {
                severity: AuditSeverity::Error,
                stem_id: Some(res.stem_id.clone()),
                code: "PASS2_TRUE_PEAK_BREACH",
                message_zh: format!(
                    "分轨 {} 实测真峰值 {:.2} dBTP 超过上限 {:.2} dBTP",
                    res.stem_id, res.measured_true_peak_dbtp, plan.policy.true_peak_ceiling_dbtp
                ),
            });
        }
        if task.disposition == StemDisposition::Normalized
            && (res.measured_lufs - task.predicted_lufs).abs() > plan.policy.tolerance_lu
        {
            issues.push(AuditIssue {
                severity: AuditSeverity::Warning,
                stem_id: Some(res.stem_id.clone()),
                code: "PASS2_LUFS_DRIFT",
                message_zh: format!(
                    "分轨 {} 实测响度 {:.2} LUFS 与预测值 {:.2} LUFS 偏差超过容差 {:.2} LU",
                    res.stem_id, res.measured_lufs, task.predicted_lufs, plan.policy.tolerance_lu
                ),
            });
        }
    }

    let expected_fp = compute_plan_fingerprint(
        &plan.plan_id,
        plan.mode,
        &plan.policy,
        plan.output_format,
        plan.dither_mode,
        plan.tail_frames,
        &plan.tasks,
    );
    let fingerprint_valid = expected_fp == plan.plan_fingerprint;
    if !fingerprint_valid {
        issues.push(AuditIssue {
            severity: AuditSeverity::Error,
            stem_id: None,
            code: "FINGERPRINT_MISMATCH",
            message_zh: String::from("渲染计划指纹校验失败，无法信任二次校验报告"),
        });
    }

    let error_count = issues
        .iter()
        .filter(|i| i.severity == AuditSeverity::Error)
        .count();
    let warning_count = issues
        .iter()
        .filter(|i| i.severity == AuditSeverity::Warning)
        .count();

    Ok(AuditReport {
        plan_id: plan.plan_id.clone(),
        fingerprint_valid,
        passed: error_count == 0,
        error_count,
        warning_count,
        issues,
    })
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1.0e-12 {
        -240.0
    } else {
        20.0 * linear.log10()
    }
}

fn clamp_gain_db(gain_db: f64, min_db: f64, max_db: f64) -> f64 {
    gain_db.max(min_db).min(max_db)
}

fn sum_loudness_lufs<I>(values: I) -> f64
where
    I: IntoIterator<Item = f64>,
{
    let mut energy = 0.0_f64;
    for v in values {
        energy += 10.0_f64.powf(v / 10.0);
    }
    if energy <= 1.0e-15 {
        -150.0
    } else {
        10.0 * energy.log10()
    }
}

fn is_supported_sample_rate(hz: u32) -> bool {
    matches!(
        hz,
        22050 | 32000 | 44100 | 48000 | 88200 | 96000 | 176400 | 192000
    )
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn fnv1a_f64(hash: u64, val: f64) -> u64 {
    let bits = if val == 0.0 {
        0.0_f64.to_bits()
    } else {
        val.to_bits()
    };
    fnv1a_update(hash, &bits.to_le_bytes())
}

fn compute_plan_fingerprint(
    plan_id: &str,
    mode: NormalizationMode,
    policy: &LoudnessNormPolicy,
    output_format: OutputBitFormat,
    dither_mode: DitherMode,
    tail_frames: u64,
    tasks: &[StemRenderTask],
) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    h = fnv1a_update(h, plan_id.as_bytes());
    h = fnv1a_update(h, &[mode as u8, output_format as u8, dither_mode as u8]);
    h = fnv1a_f64(h, policy.target_lufs);
    h = fnv1a_f64(h, policy.true_peak_ceiling_dbtp);
    h = fnv1a_f64(h, policy.tolerance_lu);
    h = fnv1a_update(h, &tail_frames.to_le_bytes());
    for t in tasks {
        h = fnv1a_update(h, t.stem_id.as_bytes());
        h = fnv1a_update(h, &[t.disposition as u8, t.channel_layout as u8]);
        h = fnv1a_update(h, &t.total_frames.to_le_bytes());
        h = fnv1a_f64(h, t.applied_gain_db);
        h = fnv1a_f64(h, t.predicted_true_peak_dbtp);
        h = fnv1a_update(h, &[u8::from(t.limiter.enabled)]);
    }
    h
}

#[cfg(test)]
mod tests;
