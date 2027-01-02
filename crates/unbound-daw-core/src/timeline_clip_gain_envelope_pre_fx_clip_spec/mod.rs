use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_GAIN_DB: f64 = -96.0;
const DEFAULT_MAX_GAIN_DB: f64 = 24.0;
const DEFAULT_WARNING_DB: f64 = -6.0;
const DEFAULT_CRITICAL_DB: f64 = -1.0;
const DEFAULT_CEILING_DB: f64 = 0.0;
const DEFAULT_SILENCE_FLOOR_DB: f64 = -90.0;
const DEFAULT_MAX_BOOST_DB: f64 = 18.0;
const DEFAULT_MAX_CUT_DB: f64 = 36.0;
const MAX_NODES_PER_CLIP: usize = 512;
const MAX_CLIPS_PER_BATCH: usize = 4096;
const EPSILON_DB: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EnvelopeNodeId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GainCurveKind {
    #[default]
    Linear,
    Logarithmic,
    Exponential,
    SCurve,
    StepHold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GainStagePosition {
    #[default]
    PreFxClipGain,
    PostFadePreInsert,
    TrackInsertInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ClipSeverityLevel {
    #[default]
    Safe,
    HeadroomWarning,
    NearClipCritical,
    HardClipOverload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NormalizationMode {
    #[default]
    PeakDbFs,
    TruePeakDbTp,
    IntegratedRmsDbFs,
    WindowedPeakMatch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NormalizationTargetPreset {
    #[default]
    BroadcastSafe,
    MixHeadroom12,
    MixHeadroom6,
    MasteringPreLimit,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PreFxClipPolicy {
    #[default]
    WarnOnly,
    AutoTrimToCeiling,
    SoftLimitPreview,
    BlockCommitOnOverload,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipGainEnvelopeError {
    EmptyEnvelope,
    DuplicateNodeId(u64),
    DuplicateNodeTick(u64),
    NodeTickOutOfRange {
        node_id: u64,
        tick: u64,
        clip_start_tick: u64,
        clip_end_tick: u64,
    },
    InvalidClipSpan {
        start_tick: u64,
        end_tick: u64,
    },
    NonFiniteValue(&'static str),
    GainOutOfRange {
        node_id: u64,
        gain_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidCurveTension {
        node_id: u64,
        tension: f64,
    },
    EmptyPeakProfile,
    InvalidSampleRate(u32),
    InvalidThresholdOrder {
        warning_db: f64,
        critical_db: f64,
        ceiling_db: f64,
    },
    InvalidTargetLevel {
        target_db: f64,
        min_db: f64,
        max_db: f64,
    },
    InvalidAdjustmentLimit {
        field: &'static str,
        value_db: f64,
    },
    SilenceCannotNormalize,
    PolicyBlockedOverload {
        peak_db: f64,
        ceiling_db: f64,
    },
    ClipNotFound(u64),
    NodeNotFound(u64),
    ClipCountLimitExceeded {
        count: usize,
        max_count: usize,
    },
    NodeCountLimitExceeded {
        count: usize,
        max_count: usize,
    },
}

impl fmt::Display for ClipGainEnvelopeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyEnvelope => write!(f, "增益包络节点列表不能为空"),
            Self::DuplicateNodeId(id) => write!(f, "存在重复的包络节点编号：{id}"),
            Self::DuplicateNodeTick(tick) => write!(f, "存在重复的时间刻度位置：{tick}"),
            Self::NodeTickOutOfRange {
                node_id,
                tick,
                clip_start_tick,
                clip_end_tick,
            } => write!(
                f,
                "包络节点 {node_id} 的时间位置 {tick} 超出片段范围 [{clip_start_tick}, {clip_end_tick}]"
            ),
            Self::InvalidClipSpan {
                start_tick,
                end_tick,
            } => write!(
                f,
                "片段起止时间无效：起始 {start_tick} 必须小于结束 {end_tick}"
            ),
            Self::NonFiniteValue(field) => write!(f, "字段「{field}」包含非有限数值"),
            Self::GainOutOfRange {
                node_id,
                gain_db,
                min_db,
                max_db,
            } => write!(
                f,
                "包络节点 {node_id} 的增益 {gain_db:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB"
            ),
            Self::InvalidCurveTension { node_id, tension } => {
                write!(
                    f,
                    "包络节点 {node_id} 的曲线张力 {tension:.3} 超出范围 [-1.0, 1.0]"
                )
            }
            Self::EmptyPeakProfile => write!(f, "片段源峰值采样轮廓不能为空"),
            Self::InvalidSampleRate(rate) => write!(f, "采样率 {rate} Hz 无效，必须大于零"),
            Self::InvalidThresholdOrder {
                warning_db,
                critical_db,
                ceiling_db,
            } => write!(
                f,
                "预警阈值顺序无效：需满足预警 {warning_db:.2} <= 临界 {critical_db:.2} <= 削波上限 {ceiling_db:.2} dB"
            ),
            Self::InvalidTargetLevel {
                target_db,
                min_db,
                max_db,
            } => write!(
                f,
                "归一化目标电平 {target_db:.2} dB 超出允许范围 [{min_db:.2}, {max_db:.2}] dB"
            ),
            Self::InvalidAdjustmentLimit { field, value_db } => {
                write!(
                    f,
                    "字段「{field}」的调节限值 {value_db:.2} dB 无效，必须为非负有限值"
                )
            }
            Self::SilenceCannotNormalize => write!(f, "静音片段（低于噪声底阈值）无法执行归一化"),
            Self::PolicyBlockedOverload {
                peak_db,
                ceiling_db,
            } => write!(
                f,
                "策略阻止提交：前级峰值 {peak_db:.2} dB 超过削波上限 {ceiling_db:.2} dB"
            ),
            Self::ClipNotFound(id) => write!(f, "未找到指定片段：{id}"),
            Self::NodeNotFound(id) => write!(f, "未找到指定包络节点：{id}"),
            Self::ClipCountLimitExceeded { count, max_count } => {
                write!(f, "单批片段数量 {count} 超过上限 {max_count}")
            }
            Self::NodeCountLimitExceeded { count, max_count } => {
                write!(f, "单片段包络节点数 {count} 超过上限 {max_count}")
            }
        }
    }
}

impl Error for ClipGainEnvelopeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct GainEnvelopeNode {
    pub id: EnvelopeNodeId,
    pub tick: u64,
    pub gain_db: f64,
    pub curve_out: GainCurveKind,
    pub tension: f64,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipGainEnvelope {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub start_tick: u64,
    pub end_tick: u64,
    pub base_gain_db: f64,
    pub bypassed: bool,
    pub nodes: BTreeMap<u64, GainEnvelopeNode>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourcePeakPoint {
    pub tick: u64,
    pub peak_dbfs: f64,
    pub true_peak_dbtp: Option<f64>,
    pub rms_dbfs: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreFxClipThresholds {
    pub warning_db: f64,
    pub critical_db: f64,
    pub ceiling_db: f64,
    pub min_gain_db: f64,
    pub max_gain_db: f64,
    pub silence_floor_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreFxClipHotspot {
    pub tick: u64,
    pub source_peak_db: f64,
    pub applied_gain_db: f64,
    pub predicted_pre_fx_db: f64,
    pub overshoot_db: f64,
    pub severity: ClipSeverityLevel,
    pub stage: GainStagePosition,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipPreFxAuditReport {
    pub clip_id: ClipId,
    pub track_id: TrackId,
    pub max_source_peak_db: f64,
    pub max_applied_gain_db: f64,
    pub max_predicted_pre_fx_db: f64,
    pub headroom_db: f64,
    pub worst_severity: ClipSeverityLevel,
    pub hotspots: Vec<PreFxClipHotspot>,
    pub warning_count: usize,
    pub critical_count: usize,
    pub overload_count: usize,
    pub recommended_trim_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizationRequest {
    pub mode: NormalizationMode,
    pub preset: NormalizationTargetPreset,
    pub target_db: f64,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub respect_ceiling_db: f64,
    pub preserve_envelope_shape: bool,
    pub policy: PreFxClipPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NormalizationPlan {
    pub clip_id: ClipId,
    pub mode: NormalizationMode,
    pub measured_db: f64,
    pub requested_delta_db: f64,
    pub applied_delta_db: f64,
    pub clamped_by_limit: bool,
    pub clamped_by_ceiling: bool,
    pub resulting_base_gain_db: f64,
    pub resulting_peak_db: f64,
    pub resulting_severity: ClipSeverityLevel,
    pub audit_before: ClipPreFxAuditReport,
    pub audit_after: ClipPreFxAuditReport,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchPreFxSummary {
    pub clip_count: usize,
    pub safe_count: usize,
    pub warning_count: usize,
    pub critical_count: usize,
    pub overload_count: usize,
    pub worst_predicted_db: f64,
    pub reports: BTreeMap<ClipId, ClipPreFxAuditReport>,
}

#[derive(Debug, Clone, Default)]
pub struct ClipGainBatchRegistry {
    envelopes: BTreeMap<ClipId, ClipGainEnvelope>,
}

pub fn default_thresholds() -> PreFxClipThresholds {
    PreFxClipThresholds {
        warning_db: DEFAULT_WARNING_DB,
        critical_db: DEFAULT_CRITICAL_DB,
        ceiling_db: DEFAULT_CEILING_DB,
        min_gain_db: DEFAULT_MIN_GAIN_DB,
        max_gain_db: DEFAULT_MAX_GAIN_DB,
        silence_floor_db: DEFAULT_SILENCE_FLOOR_DB,
    }
}

pub fn preset_target_db(preset: NormalizationTargetPreset) -> f64 {
    match preset {
        NormalizationTargetPreset::BroadcastSafe => -1.0,
        NormalizationTargetPreset::MixHeadroom12 => -12.0,
        NormalizationTargetPreset::MixHeadroom6 => -6.0,
        NormalizationTargetPreset::MasteringPreLimit => -3.0,
        NormalizationTargetPreset::Custom => DEFAULT_CRITICAL_DB,
    }
}

pub fn default_normalization_request() -> NormalizationRequest {
    NormalizationRequest {
        mode: NormalizationMode::PeakDbFs,
        preset: NormalizationTargetPreset::MixHeadroom6,
        target_db: preset_target_db(NormalizationTargetPreset::MixHeadroom6),
        max_boost_db: DEFAULT_MAX_BOOST_DB,
        max_cut_db: DEFAULT_MAX_CUT_DB,
        respect_ceiling_db: DEFAULT_CEILING_DB,
        preserve_envelope_shape: true,
        policy: PreFxClipPolicy::WarnOnly,
    }
}

pub fn max_nodes_per_clip() -> usize {
    MAX_NODES_PER_CLIP
}

pub fn max_clips_per_batch() -> usize {
    MAX_CLIPS_PER_BATCH
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= DEFAULT_MIN_GAIN_DB {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64, floor_db: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return floor_db;
    }
    let db = 20.0 * linear.log10();
    if db < floor_db { floor_db } else { db }
}

pub fn severity_label_zh(severity: ClipSeverityLevel) -> &'static str {
    match severity {
        ClipSeverityLevel::Safe => "安全",
        ClipSeverityLevel::HeadroomWarning => "余量预警",
        ClipSeverityLevel::NearClipCritical => "临近削波",
        ClipSeverityLevel::HardClipOverload => "硬削波过载",
    }
}

pub fn stage_label_zh(stage: GainStagePosition) -> &'static str {
    match stage {
        GainStagePosition::PreFxClipGain => "效果器前片段增益",
        GainStagePosition::PostFadePreInsert => "淡化后插入前",
        GainStagePosition::TrackInsertInput => "轨道插入输入",
    }
}

pub fn curve_label_zh(kind: GainCurveKind) -> &'static str {
    match kind {
        GainCurveKind::Linear => "线性",
        GainCurveKind::Logarithmic => "对数",
        GainCurveKind::Exponential => "指数",
        GainCurveKind::SCurve => "S 型平滑",
        GainCurveKind::StepHold => "阶跃保持",
    }
}

pub fn normalization_mode_label_zh(mode: NormalizationMode) -> &'static str {
    match mode {
        NormalizationMode::PeakDbFs => "采样峰值 dBFS",
        NormalizationMode::TruePeakDbTp => "真峰值 dBTP",
        NormalizationMode::IntegratedRmsDbFs => "积分均方根 RMS",
        NormalizationMode::WindowedPeakMatch => "包络窗口峰值匹配",
    }
}

pub fn policy_label_zh(policy: PreFxClipPolicy) -> &'static str {
    match policy {
        PreFxClipPolicy::WarnOnly => "仅预警",
        PreFxClipPolicy::AutoTrimToCeiling => "自动压低至上限",
        PreFxClipPolicy::SoftLimitPreview => "软限幅预览",
        PreFxClipPolicy::BlockCommitOnOverload => "过载时阻止提交",
    }
}

pub fn validate_thresholds(thresholds: &PreFxClipThresholds) -> Result<(), ClipGainEnvelopeError> {
    if !thresholds.warning_db.is_finite() {
        return Err(ClipGainEnvelopeError::NonFiniteValue("warning_db"));
    }
    if !thresholds.critical_db.is_finite() {
        return Err(ClipGainEnvelopeError::NonFiniteValue("critical_db"));
    }
    if !thresholds.ceiling_db.is_finite() {
        return Err(ClipGainEnvelopeError::NonFiniteValue("ceiling_db"));
    }
    if !thresholds.min_gain_db.is_finite() {
        return Err(ClipGainEnvelopeError::NonFiniteValue("min_gain_db"));
    }
    if !thresholds.max_gain_db.is_finite() {
        return Err(ClipGainEnvelopeError::NonFiniteValue("max_gain_db"));
    }
    if !thresholds.silence_floor_db.is_finite() {
        return Err(ClipGainEnvelopeError::NonFiniteValue("silence_floor_db"));
    }
    if thresholds.warning_db > thresholds.critical_db
        || thresholds.critical_db > thresholds.ceiling_db
    {
        return Err(ClipGainEnvelopeError::InvalidThresholdOrder {
            warning_db: thresholds.warning_db,
            critical_db: thresholds.critical_db,
            ceiling_db: thresholds.ceiling_db,
        });
    }
    if thresholds.min_gain_db >= thresholds.max_gain_db {
        return Err(ClipGainEnvelopeError::InvalidTargetLevel {
            target_db: thresholds.min_gain_db,
            min_db: thresholds.min_gain_db,
            max_db: thresholds.max_gain_db,
        });
    }
    Ok(())
}

pub fn classify_severity(predicted_db: f64, thresholds: &PreFxClipThresholds) -> ClipSeverityLevel {
    if predicted_db > thresholds.ceiling_db + EPSILON_DB {
        ClipSeverityLevel::HardClipOverload
    } else if predicted_db >= thresholds.critical_db - EPSILON_DB {
        ClipSeverityLevel::NearClipCritical
    } else if predicted_db >= thresholds.warning_db - EPSILON_DB {
        ClipSeverityLevel::HeadroomWarning
    } else {
        ClipSeverityLevel::Safe
    }
}

fn interpolate_gain_db(left: &GainEnvelopeNode, right: &GainEnvelopeNode, tick: u64) -> f64 {
    if right.tick <= left.tick || tick <= left.tick {
        return left.gain_db;
    }
    if tick >= right.tick {
        return right.gain_db;
    }
    let span = (right.tick - left.tick) as f64;
    let raw_t = ((tick - left.tick) as f64 / span).clamp(0.0, 1.0);
    let tension_factor = 1.0 + left.tension.clamp(-1.0, 1.0) * 0.5;
    let shaped_t = match left.curve_out {
        GainCurveKind::Linear => {
            if tension_factor.abs() > EPSILON_DB {
                raw_t.powf(tension_factor)
            } else {
                raw_t
            }
        }
        GainCurveKind::Logarithmic => {
            let k = (1.0 + tension_factor * 4.0).max(1.0);
            (1.0 + raw_t * (k - 1.0)).ln() / k.ln()
        }
        GainCurveKind::Exponential => {
            let p = (1.5 + tension_factor * 1.5).max(1.0);
            raw_t.powf(p)
        }
        GainCurveKind::SCurve => raw_t * raw_t * (3.0 - 2.0 * raw_t),
        GainCurveKind::StepHold => 0.0,
    };
    left.gain_db + (right.gain_db - left.gain_db) * shaped_t
}

impl ClipGainEnvelope {
    pub fn new(
        clip_id: ClipId,
        track_id: TrackId,
        start_tick: u64,
        end_tick: u64,
        base_gain_db: f64,
    ) -> Result<Self, ClipGainEnvelopeError> {
        if start_tick >= end_tick {
            return Err(ClipGainEnvelopeError::InvalidClipSpan {
                start_tick,
                end_tick,
            });
        }
        if !base_gain_db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue("base_gain_db"));
        }
        Ok(Self {
            clip_id,
            track_id,
            start_tick,
            end_tick,
            base_gain_db,
            bypassed: false,
            nodes: BTreeMap::new(),
        })
    }

    pub fn upsert_node(
        &mut self,
        node: GainEnvelopeNode,
        thresholds: &PreFxClipThresholds,
    ) -> Result<(), ClipGainEnvelopeError> {
        validate_thresholds(thresholds)?;
        if node.tick < self.start_tick || node.tick > self.end_tick {
            return Err(ClipGainEnvelopeError::NodeTickOutOfRange {
                node_id: node.id.0,
                tick: node.tick,
                clip_start_tick: self.start_tick,
                clip_end_tick: self.end_tick,
            });
        }
        if !node.gain_db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue("gain_db"));
        }
        if node.gain_db < thresholds.min_gain_db || node.gain_db > thresholds.max_gain_db {
            return Err(ClipGainEnvelopeError::GainOutOfRange {
                node_id: node.id.0,
                gain_db: node.gain_db,
                min_db: thresholds.min_gain_db,
                max_db: thresholds.max_gain_db,
            });
        }
        if !node.tension.is_finite() || !(-1.0..=1.0).contains(&node.tension) {
            return Err(ClipGainEnvelopeError::InvalidCurveTension {
                node_id: node.id.0,
                tension: node.tension,
            });
        }
        if !self.nodes.contains_key(&node.tick) && self.nodes.len() >= MAX_NODES_PER_CLIP {
            return Err(ClipGainEnvelopeError::NodeCountLimitExceeded {
                count: self.nodes.len() + 1,
                max_count: MAX_NODES_PER_CLIP,
            });
        }
        for (existing_tick, existing) in &self.nodes {
            if *existing_tick != node.tick && existing.id == node.id {
                return Err(ClipGainEnvelopeError::DuplicateNodeId(node.id.0));
            }
        }
        self.nodes.insert(node.tick, node);
        Ok(())
    }

    pub fn remove_node_by_id(
        &mut self,
        node_id: EnvelopeNodeId,
    ) -> Result<GainEnvelopeNode, ClipGainEnvelopeError> {
        let matched_tick = self
            .nodes
            .iter()
            .find(|(_, node)| node.id == node_id)
            .map(|(tick, _)| *tick);
        match matched_tick {
            Some(tick) => match self.nodes.remove(&tick) {
                Some(removed) => Ok(removed),
                None => Err(ClipGainEnvelopeError::NodeNotFound(node_id.0)),
            },
            None => Err(ClipGainEnvelopeError::NodeNotFound(node_id.0)),
        }
    }

    pub fn validate(&self, thresholds: &PreFxClipThresholds) -> Result<(), ClipGainEnvelopeError> {
        validate_thresholds(thresholds)?;
        if self.start_tick >= self.end_tick {
            return Err(ClipGainEnvelopeError::InvalidClipSpan {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if !self.base_gain_db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue("base_gain_db"));
        }
        if self.nodes.len() > MAX_NODES_PER_CLIP {
            return Err(ClipGainEnvelopeError::NodeCountLimitExceeded {
                count: self.nodes.len(),
                max_count: MAX_NODES_PER_CLIP,
            });
        }
        let mut seen_ids = BTreeSet::new();
        for (key_tick, node) in &self.nodes {
            if *key_tick != node.tick {
                return Err(ClipGainEnvelopeError::DuplicateNodeTick(*key_tick));
            }
            if !seen_ids.insert(node.id.0) {
                return Err(ClipGainEnvelopeError::DuplicateNodeId(node.id.0));
            }
            if node.tick < self.start_tick || node.tick > self.end_tick {
                return Err(ClipGainEnvelopeError::NodeTickOutOfRange {
                    node_id: node.id.0,
                    tick: node.tick,
                    clip_start_tick: self.start_tick,
                    clip_end_tick: self.end_tick,
                });
            }
            if !node.gain_db.is_finite() {
                return Err(ClipGainEnvelopeError::NonFiniteValue("gain_db"));
            }
            if node.gain_db < thresholds.min_gain_db || node.gain_db > thresholds.max_gain_db {
                return Err(ClipGainEnvelopeError::GainOutOfRange {
                    node_id: node.id.0,
                    gain_db: node.gain_db,
                    min_db: thresholds.min_gain_db,
                    max_db: thresholds.max_gain_db,
                });
            }
            if !node.tension.is_finite() || !(-1.0..=1.0).contains(&node.tension) {
                return Err(ClipGainEnvelopeError::InvalidCurveTension {
                    node_id: node.id.0,
                    tension: node.tension,
                });
            }
        }
        Ok(())
    }

    pub fn evaluate_gain_db_at(&self, tick: u64) -> f64 {
        if self.bypassed {
            return 0.0;
        }
        if self.nodes.is_empty() {
            return self.base_gain_db;
        }
        if let Some(exact) = self.nodes.get(&tick) {
            return self.base_gain_db + exact.gain_db;
        }
        let prev = self.nodes.range(..tick).next_back().map(|(_, node)| node);
        let next = self.nodes.range(tick..).next().map(|(_, node)| node);
        let env_db = match (prev, next) {
            (None, Some(first)) => first.gain_db,
            (Some(last), None) => last.gain_db,
            (Some(left), Some(right)) => interpolate_gain_db(left, right, tick),
            (None, None) => 0.0,
        };
        self.base_gain_db + env_db
    }

    pub fn evaluate_linear_at(&self, tick: u64) -> f64 {
        db_to_linear(self.evaluate_gain_db_at(tick))
    }

    pub fn apply_uniform_delta_db(
        &self,
        delta_db: f64,
        thresholds: &PreFxClipThresholds,
    ) -> Result<Self, ClipGainEnvelopeError> {
        validate_thresholds(thresholds)?;
        if !delta_db.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue("delta_db"));
        }
        self.validate(thresholds)?;
        let mut updated = self.clone();
        updated.base_gain_db =
            (self.base_gain_db + delta_db).clamp(thresholds.min_gain_db, thresholds.max_gain_db);
        Ok(updated)
    }

    pub fn scale_envelope_nodes(
        &self,
        factor: f64,
        thresholds: &PreFxClipThresholds,
    ) -> Result<Self, ClipGainEnvelopeError> {
        validate_thresholds(thresholds)?;
        if !factor.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue("factor"));
        }
        self.validate(thresholds)?;
        let mut updated = self.clone();
        for node in updated.nodes.values_mut() {
            if !node.locked {
                node.gain_db =
                    (node.gain_db * factor).clamp(thresholds.min_gain_db, thresholds.max_gain_db);
            }
        }
        Ok(updated)
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), ClipGainEnvelopeError> {
    if sample_rate_hz == 0 {
        return Err(ClipGainEnvelopeError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

fn select_source_metric(point: &SourcePeakPoint, mode: NormalizationMode) -> f64 {
    match mode {
        NormalizationMode::PeakDbFs | NormalizationMode::WindowedPeakMatch => point.peak_dbfs,
        NormalizationMode::TruePeakDbTp => point.true_peak_dbtp.unwrap_or(point.peak_dbfs),
        NormalizationMode::IntegratedRmsDbFs => point.rms_dbfs.unwrap_or(point.peak_dbfs),
    }
}

pub fn audit_clip_pre_fx(
    envelope: &ClipGainEnvelope,
    peaks: &[SourcePeakPoint],
    thresholds: &PreFxClipThresholds,
    stage: GainStagePosition,
) -> Result<ClipPreFxAuditReport, ClipGainEnvelopeError> {
    envelope.validate(thresholds)?;
    if peaks.is_empty() {
        return Err(ClipGainEnvelopeError::EmptyPeakProfile);
    }
    let mut max_source_peak_db = f64::NEG_INFINITY;
    let mut max_applied_gain_db = f64::NEG_INFINITY;
    let mut max_predicted_pre_fx_db = f64::NEG_INFINITY;
    let mut worst_severity = ClipSeverityLevel::Safe;
    let mut warning_count = 0usize;
    let mut critical_count = 0usize;
    let mut overload_count = 0usize;
    let mut hotspots = Vec::new();

    for point in peaks {
        if !point.peak_dbfs.is_finite() {
            return Err(ClipGainEnvelopeError::NonFiniteValue("peak_dbfs"));
        }
        if let Some(tp) = point.true_peak_dbtp
            && !tp.is_finite()
        {
            return Err(ClipGainEnvelopeError::NonFiniteValue("true_peak_dbtp"));
        }
        if let Some(rms) = point.rms_dbfs
            && !rms.is_finite()
        {
            return Err(ClipGainEnvelopeError::NonFiniteValue("rms_dbfs"));
        }
        let src_db = point.true_peak_dbtp.unwrap_or(point.peak_dbfs);
        let applied_gain_db = envelope.evaluate_gain_db_at(point.tick);
        let predicted_pre_fx_db = src_db + applied_gain_db;
        let severity = classify_severity(predicted_pre_fx_db, thresholds);

        if src_db > max_source_peak_db {
            max_source_peak_db = src_db;
        }
        if applied_gain_db > max_applied_gain_db {
            max_applied_gain_db = applied_gain_db;
        }
        if predicted_pre_fx_db > max_predicted_pre_fx_db {
            max_predicted_pre_fx_db = predicted_pre_fx_db;
        }
        if severity > worst_severity {
            worst_severity = severity;
        }

        match severity {
            ClipSeverityLevel::Safe => {}
            ClipSeverityLevel::HeadroomWarning => {
                warning_count += 1;
                hotspots.push(PreFxClipHotspot {
                    tick: point.tick,
                    source_peak_db: src_db,
                    applied_gain_db,
                    predicted_pre_fx_db,
                    overshoot_db: (predicted_pre_fx_db - thresholds.ceiling_db).max(0.0),
                    severity,
                    stage,
                });
            }
            ClipSeverityLevel::NearClipCritical => {
                critical_count += 1;
                hotspots.push(PreFxClipHotspot {
                    tick: point.tick,
                    source_peak_db: src_db,
                    applied_gain_db,
                    predicted_pre_fx_db,
                    overshoot_db: (predicted_pre_fx_db - thresholds.ceiling_db).max(0.0),
                    severity,
                    stage,
                });
            }
            ClipSeverityLevel::HardClipOverload => {
                overload_count += 1;
                hotspots.push(PreFxClipHotspot {
                    tick: point.tick,
                    source_peak_db: src_db,
                    applied_gain_db,
                    predicted_pre_fx_db,
                    overshoot_db: (predicted_pre_fx_db - thresholds.ceiling_db).max(0.0),
                    severity,
                    stage,
                });
            }
        }
    }

    let headroom_db = thresholds.ceiling_db - max_predicted_pre_fx_db;
    let recommended_trim_db = if headroom_db < 0.0 { headroom_db } else { 0.0 };

    Ok(ClipPreFxAuditReport {
        clip_id: envelope.clip_id,
        track_id: envelope.track_id,
        max_source_peak_db,
        max_applied_gain_db,
        max_predicted_pre_fx_db,
        headroom_db,
        worst_severity,
        hotspots,
        warning_count,
        critical_count,
        overload_count,
        recommended_trim_db,
    })
}

fn measure_clip_level_db(
    envelope: &ClipGainEnvelope,
    peaks: &[SourcePeakPoint],
    mode: NormalizationMode,
) -> Result<f64, ClipGainEnvelopeError> {
    if peaks.is_empty() {
        return Err(ClipGainEnvelopeError::EmptyPeakProfile);
    }
    match mode {
        NormalizationMode::PeakDbFs | NormalizationMode::TruePeakDbTp => {
            let mut max_db = f64::NEG_INFINITY;
            for point in peaks {
                let value =
                    select_source_metric(point, mode) + envelope.evaluate_gain_db_at(point.tick);
                if value > max_db {
                    max_db = value;
                }
            }
            Ok(max_db)
        }
        NormalizationMode::WindowedPeakMatch => {
            let mut max_db = f64::NEG_INFINITY;
            for point in peaks {
                if point.tick >= envelope.start_tick && point.tick <= envelope.end_tick {
                    let value = select_source_metric(point, mode)
                        + envelope.evaluate_gain_db_at(point.tick);
                    if value > max_db {
                        max_db = value;
                    }
                }
            }
            if max_db == f64::NEG_INFINITY {
                for point in peaks {
                    let value = select_source_metric(point, mode)
                        + envelope.evaluate_gain_db_at(point.tick);
                    if value > max_db {
                        max_db = value;
                    }
                }
            }
            Ok(max_db)
        }
        NormalizationMode::IntegratedRmsDbFs => {
            let mut energy_sum = 0.0_f64;
            let mut count = 0usize;
            for point in peaks {
                let value =
                    select_source_metric(point, mode) + envelope.evaluate_gain_db_at(point.tick);
                let lin = db_to_linear(value);
                energy_sum += lin * lin;
                count += 1;
            }
            if count == 0 || energy_sum <= 0.0 {
                return Ok(DEFAULT_SILENCE_FLOOR_DB);
            }
            let rms_lin = (energy_sum / count as f64).sqrt();
            Ok(linear_to_db(rms_lin, DEFAULT_SILENCE_FLOOR_DB))
        }
    }
}

pub fn plan_clip_normalization(
    envelope: &ClipGainEnvelope,
    peaks: &[SourcePeakPoint],
    thresholds: &PreFxClipThresholds,
    request: &NormalizationRequest,
) -> Result<NormalizationPlan, ClipGainEnvelopeError> {
    envelope.validate(thresholds)?;
    if !request.target_db.is_finite() {
        return Err(ClipGainEnvelopeError::NonFiniteValue("target_db"));
    }
    if request.target_db < thresholds.min_gain_db || request.target_db > thresholds.max_gain_db {
        return Err(ClipGainEnvelopeError::InvalidTargetLevel {
            target_db: request.target_db,
            min_db: thresholds.min_gain_db,
            max_db: thresholds.max_gain_db,
        });
    }
    if !request.max_boost_db.is_finite() || request.max_boost_db < 0.0 {
        return Err(ClipGainEnvelopeError::InvalidAdjustmentLimit {
            field: "max_boost_db",
            value_db: request.max_boost_db,
        });
    }
    if !request.max_cut_db.is_finite() || request.max_cut_db < 0.0 {
        return Err(ClipGainEnvelopeError::InvalidAdjustmentLimit {
            field: "max_cut_db",
            value_db: request.max_cut_db,
        });
    }
    if !request.respect_ceiling_db.is_finite() {
        return Err(ClipGainEnvelopeError::NonFiniteValue("respect_ceiling_db"));
    }

    let audit_before = audit_clip_pre_fx(
        envelope,
        peaks,
        thresholds,
        GainStagePosition::PreFxClipGain,
    )?;
    let measured_db = measure_clip_level_db(envelope, peaks, request.mode)?;
    if measured_db <= thresholds.silence_floor_db + EPSILON_DB {
        return Err(ClipGainEnvelopeError::SilenceCannotNormalize);
    }

    let target_effective_db = if request.preset == NormalizationTargetPreset::Custom {
        request.target_db
    } else {
        preset_target_db(request.preset)
    };
    let requested_delta_db = target_effective_db - measured_db;
    let mut applied_delta_db = requested_delta_db.clamp(-request.max_cut_db, request.max_boost_db);
    let clamped_by_limit = (applied_delta_db - requested_delta_db).abs() > EPSILON_DB;

    let projected_peak_db = audit_before.max_predicted_pre_fx_db + applied_delta_db;
    let mut clamped_by_ceiling = false;
    if projected_peak_db > request.respect_ceiling_db + EPSILON_DB {
        match request.policy {
            PreFxClipPolicy::AutoTrimToCeiling | PreFxClipPolicy::SoftLimitPreview => {
                let trim = request.respect_ceiling_db - projected_peak_db;
                applied_delta_db += trim;
                clamped_by_ceiling = true;
            }
            PreFxClipPolicy::BlockCommitOnOverload => {
                return Err(ClipGainEnvelopeError::PolicyBlockedOverload {
                    peak_db: projected_peak_db,
                    ceiling_db: request.respect_ceiling_db,
                });
            }
            PreFxClipPolicy::WarnOnly => {}
        }
    }

    let mut adjusted_env = if request.preserve_envelope_shape {
        envelope.apply_uniform_delta_db(applied_delta_db, thresholds)?
    } else {
        let mut flat = envelope.clone();
        flat.nodes.clear();
        flat.base_gain_db = (envelope.base_gain_db + applied_delta_db)
            .clamp(thresholds.min_gain_db, thresholds.max_gain_db);
        flat
    };
    if !request.preserve_envelope_shape {
        adjusted_env.bypassed = false;
    }

    let audit_after = audit_clip_pre_fx(
        &adjusted_env,
        peaks,
        thresholds,
        GainStagePosition::PreFxClipGain,
    )?;

    Ok(NormalizationPlan {
        clip_id: envelope.clip_id,
        mode: request.mode,
        measured_db,
        requested_delta_db,
        applied_delta_db,
        clamped_by_limit,
        clamped_by_ceiling,
        resulting_base_gain_db: adjusted_env.base_gain_db,
        resulting_peak_db: audit_after.max_predicted_pre_fx_db,
        resulting_severity: audit_after.worst_severity,
        audit_before,
        audit_after,
    })
}

pub fn apply_normalization_plan(
    envelope: &ClipGainEnvelope,
    plan: &NormalizationPlan,
    thresholds: &PreFxClipThresholds,
    policy: PreFxClipPolicy,
    preserve_envelope_shape: bool,
) -> Result<ClipGainEnvelope, ClipGainEnvelopeError> {
    if policy == PreFxClipPolicy::BlockCommitOnOverload
        && plan.resulting_severity == ClipSeverityLevel::HardClipOverload
    {
        return Err(ClipGainEnvelopeError::PolicyBlockedOverload {
            peak_db: plan.resulting_peak_db,
            ceiling_db: thresholds.ceiling_db,
        });
    }
    if preserve_envelope_shape {
        envelope.apply_uniform_delta_db(plan.applied_delta_db, thresholds)
    } else {
        let mut flat = envelope.clone();
        flat.nodes.clear();
        flat.base_gain_db = plan
            .resulting_base_gain_db
            .clamp(thresholds.min_gain_db, thresholds.max_gain_db);
        Ok(flat)
    }
}

impl ClipGainBatchRegistry {
    pub fn new() -> Self {
        Self {
            envelopes: BTreeMap::new(),
        }
    }

    pub fn insert_envelope(
        &mut self,
        envelope: ClipGainEnvelope,
        thresholds: &PreFxClipThresholds,
    ) -> Result<(), ClipGainEnvelopeError> {
        envelope.validate(thresholds)?;
        if !self.envelopes.contains_key(&envelope.clip_id)
            && self.envelopes.len() >= MAX_CLIPS_PER_BATCH
        {
            return Err(ClipGainEnvelopeError::ClipCountLimitExceeded {
                count: self.envelopes.len() + 1,
                max_count: MAX_CLIPS_PER_BATCH,
            });
        }
        self.envelopes.insert(envelope.clip_id, envelope);
        Ok(())
    }

    pub fn get(&self, clip_id: ClipId) -> Option<&ClipGainEnvelope> {
        self.envelopes.get(&clip_id)
    }

    pub fn len(&self) -> usize {
        self.envelopes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.envelopes.is_empty()
    }

    pub fn audit_all(
        &self,
        peak_profiles: &BTreeMap<ClipId, Vec<SourcePeakPoint>>,
        thresholds: &PreFxClipThresholds,
        stage: GainStagePosition,
    ) -> Result<BatchPreFxSummary, ClipGainEnvelopeError> {
        validate_thresholds(thresholds)?;
        let mut reports = BTreeMap::new();
        let mut safe_count = 0usize;
        let mut warning_count = 0usize;
        let mut critical_count = 0usize;
        let mut overload_count = 0usize;
        let mut worst_predicted_db = f64::NEG_INFINITY;

        for (clip_id, env) in &self.envelopes {
            let peaks = match peak_profiles.get(clip_id) {
                Some(items) => items.as_slice(),
                None => return Err(ClipGainEnvelopeError::ClipNotFound(clip_id.0)),
            };
            let report = audit_clip_pre_fx(env, peaks, thresholds, stage)?;
            if report.max_predicted_pre_fx_db > worst_predicted_db {
                worst_predicted_db = report.max_predicted_pre_fx_db;
            }
            match report.worst_severity {
                ClipSeverityLevel::Safe => safe_count += 1,
                ClipSeverityLevel::HeadroomWarning => warning_count += 1,
                ClipSeverityLevel::NearClipCritical => critical_count += 1,
                ClipSeverityLevel::HardClipOverload => overload_count += 1,
            }
            reports.insert(*clip_id, report);
        }

        Ok(BatchPreFxSummary {
            clip_count: reports.len(),
            safe_count,
            warning_count,
            critical_count,
            overload_count,
            worst_predicted_db,
            reports,
        })
    }
}

#[cfg(test)]
mod tests;
