use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_PRIORITY_WEIGHT_MILLI: u32 = 1;
const MAX_PRIORITY_WEIGHT_MILLI: u32 = 1000;
const MIN_GUARD_MS: u32 = 1;
const MAX_GUARD_MS: u32 = 120;
const MAX_COINCIDENCE_MS: u32 = 50;
const MAX_REFERENCE_TRACKS: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub enum ElasticPhaseGroupError {
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    EmptyGroupName,
    DuplicateTrackId {
        track_id: u64,
    },
    TrackNotFound {
        track_id: u64,
    },
    DuplicateMarkerId {
        marker_id: u64,
    },
    MarkerNotFound {
        marker_id: u64,
    },
    InvalidPriorityWeight {
        track_id: u64,
        weight_milli: u32,
    },
    NoReferenceTrack,
    ReferenceTrackLimitExceeded {
        track_id: u64,
    },
    InvalidTransientStrength {
        strength_milli: u32,
    },
    InvalidConfidenceThreshold {
        threshold_milli: u32,
    },
    InvalidGuardWindow {
        guard_ms: u32,
        min_ms: u32,
        max_ms: u32,
    },
    InvalidCoincidenceWindow {
        window_ms: u32,
    },
    InvalidStretchRatioBounds {
        min_ratio: f64,
        warn_ratio: f64,
        max_ratio: f64,
    },
    InvalidStretchRatio {
        ratio: f64,
    },
    StretchRatioExceedsHardLimit {
        marker_id: u64,
        ratio: f64,
        max_ratio: f64,
    },
    NonMonotonicWarpTarget {
        marker_id: u64,
        target_frame: u64,
        previous_target_frame: u64,
    },
    AnchorOrderViolation {
        marker_id: u64,
        source_frame: u64,
        previous_source_frame: u64,
    },
    PhaseBleedDriftExceeded {
        track_id: u64,
        marker_id: u64,
        drift_samples: u64,
        max_drift_samples: u64,
    },
    SliceInsideGuardWindow {
        marker_id: u64,
        slice_frame: u64,
        transient_frame: u64,
    },
    InvalidFrameRange {
        start_frame: u64,
        end_frame: u64,
    },
    EmptyMarkerSet,
    InvalidPhaseGroupState {
        reason: &'static str,
    },
}

impl fmt::Display for ElasticPhaseGroupError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz")
            }
            Self::EmptyGroupName => write!(f, "多轨鼓组编组名称不能为空"),
            Self::DuplicateTrackId { track_id } => {
                write!(f, "轨道编号重复：{track_id}")
            }
            Self::TrackNotFound { track_id } => {
                write!(f, "未找到指定轨道：{track_id}")
            }
            Self::DuplicateMarkerId { marker_id } => {
                write!(f, "拉伸锚点编号重复：{marker_id}")
            }
            Self::MarkerNotFound { marker_id } => {
                write!(f, "未找到指定拉伸锚点：{marker_id}")
            }
            Self::InvalidPriorityWeight {
                track_id,
                weight_milli,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 的瞬态优先级权重无效：{weight_milli}（有效范围 1..=1000）"
                )
            }
            Self::NoReferenceTrack => {
                write!(f, "鼓组编组至少需要指定一条主参考轨（Q-Reference）")
            }
            Self::ReferenceTrackLimitExceeded { track_id } => {
                write!(
                    f,
                    "主参考轨数量超过上限，无法将轨道 {track_id} 设为主参考轨"
                )
            }
            Self::InvalidTransientStrength { strength_milli } => {
                write!(f, "瞬态强度值无效：{strength_milli}（有效范围 0..=1000）")
            }
            Self::InvalidConfidenceThreshold { threshold_milli } => {
                write!(f, "置信度阈值无效：{threshold_milli}（有效范围 0..=1000）")
            }
            Self::InvalidGuardWindow {
                guard_ms,
                min_ms,
                max_ms,
            } => {
                write!(
                    f,
                    "瞬态保护窗时长无效：{guard_ms} ms（有效范围 {min_ms}..={max_ms} ms）"
                )
            }
            Self::InvalidCoincidenceWindow { window_ms } => {
                write!(
                    f,
                    "瞬态聚类重合窗口无效：{window_ms} ms（有效范围 1..={MAX_COINCIDENCE_MS} ms）"
                )
            }
            Self::InvalidStretchRatioBounds {
                min_ratio,
                warn_ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "拉伸倍率边界无效：最小 {min_ratio:.3}，告警 {warn_ratio:.3}，上限 {max_ratio:.3}"
                )
            }
            Self::InvalidStretchRatio { ratio } => {
                write!(f, "拉伸倍率无效：{ratio:.3}")
            }
            Self::StretchRatioExceedsHardLimit {
                marker_id,
                ratio,
                max_ratio,
            } => {
                write!(
                    f,
                    "锚点 {marker_id} 对应片段拉伸倍率 {ratio:.3} 超出硬件极限 {max_ratio:.3}"
                )
            }
            Self::NonMonotonicWarpTarget {
                marker_id,
                target_frame,
                previous_target_frame,
            } => {
                write!(
                    f,
                    "锚点 {marker_id} 目标位置 {target_frame} 违背单调递增约束（前一锚点为 {previous_target_frame}）"
                )
            }
            Self::AnchorOrderViolation {
                marker_id,
                source_frame,
                previous_source_frame,
            } => {
                write!(
                    f,
                    "锚点 {marker_id} 源采样位置 {source_frame} 早于前一锚点 {previous_source_frame}"
                )
            }
            Self::PhaseBleedDriftExceeded {
                track_id,
                marker_id,
                drift_samples,
                max_drift_samples,
            } => {
                write!(
                    f,
                    "轨道 {track_id} 在锚点 {marker_id} 产生串音相位漂移 {drift_samples} 采样（允许上限 {max_drift_samples}）"
                )
            }
            Self::SliceInsideGuardWindow {
                marker_id,
                slice_frame,
                transient_frame,
            } => {
                write!(
                    f,
                    "切分位置 {slice_frame} 侵入锚点 {marker_id}（瞬态 {transient_frame}）的保护窗"
                )
            }
            Self::InvalidFrameRange {
                start_frame,
                end_frame,
            } => {
                write!(
                    f,
                    "采样帧范围无效：起始 {start_frame} 大于或等于结束 {end_frame}"
                )
            }
            Self::EmptyMarkerSet => {
                write!(f, "当前鼓组编组尚无任何拉伸锚点")
            }
            Self::InvalidPhaseGroupState { reason } => {
                write!(f, "鼓组相位锁定状态异常：{reason}")
            }
        }
    }
}

impl Error for ElasticPhaseGroupError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumMicRole {
    Kick,
    SnareTop,
    SnareBottom,
    HiHat,
    TomHigh,
    TomMid,
    TomFloor,
    OverheadLeft,
    OverheadRight,
    RoomLeft,
    RoomRight,
    Custom,
}

impl DrumMicRole {
    pub fn default_priority_weight_milli(&self) -> u32 {
        match self {
            Self::Kick => 1000,
            Self::SnareTop => 960,
            Self::SnareBottom => 640,
            Self::TomHigh => 820,
            Self::TomMid => 800,
            Self::TomFloor => 840,
            Self::HiHat => 720,
            Self::OverheadLeft | Self::OverheadRight => 680,
            Self::RoomLeft | Self::RoomRight => 420,
            Self::Custom => 500,
        }
    }

    pub fn is_phase_critical(&self) -> bool {
        matches!(
            self,
            Self::Kick
                | Self::SnareTop
                | Self::SnareBottom
                | Self::OverheadLeft
                | Self::OverheadRight
        )
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Kick => "底鼓",
            Self::SnareTop => "军鼓上麦",
            Self::SnareBottom => "军鼓下麦",
            Self::HiHat => "踩镲",
            Self::TomHigh => "高音通鼓",
            Self::TomMid => "中音通鼓",
            Self::TomFloor => "落地通鼓",
            Self::OverheadLeft => "左吊麦",
            Self::OverheadRight => "右吊麦",
            Self::RoomLeft => "左房间麦",
            Self::RoomRight => "右房间麦",
            Self::Custom => "自定义鼓轨",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WarpAlgorithm {
    Polyphonic,
    RhythmicTransient,
    Monophonic,
    Varispeed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StretchAlertLevel {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchPolicy {
    pub min_ratio: f64,
    pub warning_ratio: f64,
    pub max_ratio: f64,
    pub pre_transient_guard_ms: u32,
    pub post_transient_guard_ms: u32,
    pub max_phase_drift_samples: u64,
    pub coincidence_window_ms: u32,
    pub min_transient_confidence_milli: u32,
}

impl Default for StretchPolicy {
    fn default() -> Self {
        Self {
            min_ratio: 0.5,
            warning_ratio: 1.35,
            max_ratio: 1.75,
            pre_transient_guard_ms: 4,
            post_transient_guard_ms: 12,
            max_phase_drift_samples: 0,
            coincidence_window_ms: 8,
            min_transient_confidence_milli: 450,
        }
    }
}

impl StretchPolicy {
    pub fn validate(&self) -> Result<(), ElasticPhaseGroupError> {
        if !self.min_ratio.is_finite()
            || !self.warning_ratio.is_finite()
            || !self.max_ratio.is_finite()
            || self.min_ratio <= 0.0
            || self.min_ratio >= 1.0
            || self.warning_ratio <= 1.0
            || self.max_ratio < self.warning_ratio
        {
            return Err(ElasticPhaseGroupError::InvalidStretchRatioBounds {
                min_ratio: self.min_ratio,
                warn_ratio: self.warning_ratio,
                max_ratio: self.max_ratio,
            });
        }
        if self.pre_transient_guard_ms < MIN_GUARD_MS || self.pre_transient_guard_ms > MAX_GUARD_MS
        {
            return Err(ElasticPhaseGroupError::InvalidGuardWindow {
                guard_ms: self.pre_transient_guard_ms,
                min_ms: MIN_GUARD_MS,
                max_ms: MAX_GUARD_MS,
            });
        }
        if self.post_transient_guard_ms < MIN_GUARD_MS
            || self.post_transient_guard_ms > MAX_GUARD_MS
        {
            return Err(ElasticPhaseGroupError::InvalidGuardWindow {
                guard_ms: self.post_transient_guard_ms,
                min_ms: MIN_GUARD_MS,
                max_ms: MAX_GUARD_MS,
            });
        }
        if self.coincidence_window_ms == 0 || self.coincidence_window_ms > MAX_COINCIDENCE_MS {
            return Err(ElasticPhaseGroupError::InvalidCoincidenceWindow {
                window_ms: self.coincidence_window_ms,
            });
        }
        if self.min_transient_confidence_milli > MAX_PRIORITY_WEIGHT_MILLI {
            return Err(ElasticPhaseGroupError::InvalidConfidenceThreshold {
                threshold_milli: self.min_transient_confidence_milli,
            });
        }
        Ok(())
    }

    pub fn classify_ratio(&self, ratio: f64) -> Result<StretchAlertLevel, ElasticPhaseGroupError> {
        if !ratio.is_finite() || ratio <= 0.0 {
            return Err(ElasticPhaseGroupError::InvalidStretchRatio { ratio });
        }
        let inverse = 1.0 / ratio;
        let effective_stretch = ratio.max(inverse);
        if ratio < self.min_ratio || ratio > self.max_ratio || effective_stretch > self.max_ratio {
            Ok(StretchAlertLevel::Critical)
        } else if effective_stretch >= self.warning_ratio {
            Ok(StretchAlertLevel::Warning)
        } else {
            Ok(StretchAlertLevel::Normal)
        }
    }

    pub fn ms_to_samples(ms: u32, sample_rate_hz: u32) -> Result<u64, ElasticPhaseGroupError> {
        if sample_rate_hz == 0 {
            return Err(ElasticPhaseGroupError::InvalidSampleRate { sample_rate_hz });
        }
        let numerator = u64::from(ms).saturating_mul(u64::from(sample_rate_hz));
        Ok((numerator + 999) / 1000)
    }

    pub fn pre_guard_samples(&self, sample_rate_hz: u32) -> Result<u64, ElasticPhaseGroupError> {
        Self::ms_to_samples(self.pre_transient_guard_ms, sample_rate_hz)
    }

    pub fn post_guard_samples(&self, sample_rate_hz: u32) -> Result<u64, ElasticPhaseGroupError> {
        Self::ms_to_samples(self.post_transient_guard_ms, sample_rate_hz)
    }

    pub fn coincidence_samples(&self, sample_rate_hz: u32) -> Result<u64, ElasticPhaseGroupError> {
        Self::ms_to_samples(self.coincidence_window_ms, sample_rate_hz)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumTrackSpec {
    pub track_id: u64,
    pub name: String,
    pub role: DrumMicRole,
    pub priority_weight_milli: u32,
    pub is_q_reference: bool,
    pub phase_locked: bool,
    pub polarity_inverted: bool,
    pub algorithm: WarpAlgorithm,
    pub bleed_sensitivity_milli: u32,
}

impl DrumTrackSpec {
    pub fn new(track_id: u64, name: String, role: DrumMicRole, is_q_reference: bool) -> Self {
        Self {
            track_id,
            name,
            role,
            priority_weight_milli: role.default_priority_weight_milli(),
            is_q_reference,
            phase_locked: true,
            polarity_inverted: false,
            algorithm: WarpAlgorithm::RhythmicTransient,
            bleed_sensitivity_milli: if role.is_phase_critical() { 700 } else { 400 },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransientCandidate {
    pub track_id: u64,
    pub sample_frame: u64,
    pub strength_milli: u32,
    pub confidence_milli: u32,
    pub sharpness_milli: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FusedTransientCluster {
    pub anchor_sample_frame: u64,
    pub weighted_score_milli: u32,
    pub contributing_tracks: BTreeSet<u64>,
    pub reference_present: bool,
    pub dominant_track_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarpMarker {
    pub marker_id: u64,
    pub source_frame: u64,
    pub target_frame: u64,
    pub locked_to_group: bool,
    pub is_q_reference_origin: bool,
    pub confidence_milli: u32,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackMarkerOffset {
    pub track_id: u64,
    pub marker_id: u64,
    pub aligned_frame: u64,
    pub drift_samples: i64,
    pub phase_risk: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransientGuardWindow {
    pub marker_id: u64,
    pub transient_frame: u64,
    pub protect_start_frame: u64,
    pub protect_end_frame: u64,
    pub pre_samples: u64,
    pub post_samples: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchSegmentAnalysis {
    pub start_marker_id: u64,
    pub end_marker_id: u64,
    pub source_span_samples: u64,
    pub target_span_samples: u64,
    pub stretch_ratio: f64,
    pub alert_level: StretchAlertLevel,
    pub guard_overlap: bool,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseSliceSegment {
    pub slice_index: usize,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub target_start_frame: u64,
    pub target_end_frame: u64,
    pub protected_attack: bool,
    pub stretch_ratio: f64,
    pub alert_level: StretchAlertLevel,
    pub track_ids: BTreeSet<u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseGroupAuditReport {
    pub group_name: String,
    pub sample_rate_hz: u32,
    pub reference_track_ids: BTreeSet<u64>,
    pub locked_marker_count: usize,
    pub max_stretch_ratio: f64,
    pub worst_alert: StretchAlertLevel,
    pub phase_drift_violations: Vec<TrackMarkerOffset>,
    pub guard_windows: Vec<TransientGuardWindow>,
    pub segments: Vec<StretchSegmentAnalysis>,
    pub slices: Vec<PhaseSliceSegment>,
    pub phase_coherent: bool,
}

#[derive(Debug, Clone)]
pub struct DrumPhaseGroup {
    group_name: String,
    sample_rate_hz: u32,
    policy: StretchPolicy,
    tracks: BTreeMap<u64, DrumTrackSpec>,
    markers: BTreeMap<u64, WarpMarker>,
    track_marker_frames: BTreeMap<(u64, u64), u64>,
}

impl DrumPhaseGroup {
    pub fn new(
        group_name: String,
        sample_rate_hz: u32,
        policy: StretchPolicy,
    ) -> Result<Self, ElasticPhaseGroupError> {
        if group_name.trim().is_empty() {
            return Err(ElasticPhaseGroupError::EmptyGroupName);
        }
        if sample_rate_hz == 0 {
            return Err(ElasticPhaseGroupError::InvalidSampleRate { sample_rate_hz });
        }
        policy.validate()?;
        Ok(Self {
            group_name,
            sample_rate_hz,
            policy,
            tracks: BTreeMap::new(),
            markers: BTreeMap::new(),
            track_marker_frames: BTreeMap::new(),
        })
    }

    pub fn group_name(&self) -> &str {
        &self.group_name
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn policy(&self) -> &StretchPolicy {
        &self.policy
    }

    pub fn tracks(&self) -> &BTreeMap<u64, DrumTrackSpec> {
        &self.tracks
    }

    pub fn markers(&self) -> &BTreeMap<u64, WarpMarker> {
        &self.markers
    }

    pub fn add_track(&mut self, track: DrumTrackSpec) -> Result<(), ElasticPhaseGroupError> {
        if self.tracks.contains_key(&track.track_id) {
            return Err(ElasticPhaseGroupError::DuplicateTrackId {
                track_id: track.track_id,
            });
        }
        if track.priority_weight_milli < MIN_PRIORITY_WEIGHT_MILLI
            || track.priority_weight_milli > MAX_PRIORITY_WEIGHT_MILLI
        {
            return Err(ElasticPhaseGroupError::InvalidPriorityWeight {
                track_id: track.track_id,
                weight_milli: track.priority_weight_milli,
            });
        }
        if track.is_q_reference {
            let current_refs = self
                .tracks
                .values()
                .filter(|item| item.is_q_reference)
                .count();
            if current_refs >= MAX_REFERENCE_TRACKS {
                return Err(ElasticPhaseGroupError::ReferenceTrackLimitExceeded {
                    track_id: track.track_id,
                });
            }
        }
        self.tracks.insert(track.track_id, track);
        Ok(())
    }

    pub fn set_q_reference(
        &mut self,
        track_id: u64,
        enabled: bool,
    ) -> Result<(), ElasticPhaseGroupError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(ElasticPhaseGroupError::TrackNotFound { track_id });
        }
        if enabled {
            let current_other_refs = self
                .tracks
                .iter()
                .filter(|(id, item)| **id != track_id && item.is_q_reference)
                .count();
            if current_other_refs >= MAX_REFERENCE_TRACKS {
                return Err(ElasticPhaseGroupError::ReferenceTrackLimitExceeded { track_id });
            }
        }
        if let Some(track) = self.tracks.get_mut(&track_id) {
            track.is_q_reference = enabled;
        }
        Ok(())
    }

    pub fn set_track_priority(
        &mut self,
        track_id: u64,
        weight_milli: u32,
    ) -> Result<(), ElasticPhaseGroupError> {
        if weight_milli < MIN_PRIORITY_WEIGHT_MILLI || weight_milli > MAX_PRIORITY_WEIGHT_MILLI {
            return Err(ElasticPhaseGroupError::InvalidPriorityWeight {
                track_id,
                weight_milli,
            });
        }
        let track = self
            .tracks
            .get_mut(&track_id)
            .ok_or(ElasticPhaseGroupError::TrackNotFound { track_id })?;
        track.priority_weight_milli = weight_milli;
        Ok(())
    }

    pub fn validate_reference_tracks(&self) -> Result<BTreeSet<u64>, ElasticPhaseGroupError> {
        let refs: BTreeSet<u64> = self
            .tracks
            .iter()
            .filter(|(_, track)| track.is_q_reference)
            .map(|(id, _)| *id)
            .collect();
        if refs.is_empty() {
            return Err(ElasticPhaseGroupError::NoReferenceTrack);
        }
        Ok(refs)
    }

    pub fn fuse_transients(
        &self,
        candidates: &[TransientCandidate],
    ) -> Result<Vec<FusedTransientCluster>, ElasticPhaseGroupError> {
        self.validate_reference_tracks()?;
        let window_samples = self.policy.coincidence_samples(self.sample_rate_hz)?;

        let mut filtered: Vec<&TransientCandidate> = Vec::new();
        for item in candidates {
            if !self.tracks.contains_key(&item.track_id) {
                return Err(ElasticPhaseGroupError::TrackNotFound {
                    track_id: item.track_id,
                });
            }
            if item.strength_milli > MAX_PRIORITY_WEIGHT_MILLI {
                return Err(ElasticPhaseGroupError::InvalidTransientStrength {
                    strength_milli: item.strength_milli,
                });
            }
            if item.confidence_milli > MAX_PRIORITY_WEIGHT_MILLI {
                return Err(ElasticPhaseGroupError::InvalidConfidenceThreshold {
                    threshold_milli: item.confidence_milli,
                });
            }
            if item.confidence_milli >= self.policy.min_transient_confidence_milli {
                filtered.push(item);
            }
        }

        filtered.sort_by_key(|item| (item.sample_frame, item.track_id));

        let mut groups: Vec<Vec<&TransientCandidate>> = Vec::new();
        for candidate in filtered {
            if let Some(last_group) = groups.last_mut()
                && let Some(first) = last_group.first()
                && candidate.sample_frame.saturating_sub(first.sample_frame) <= window_samples
            {
                last_group.push(candidate);
                continue;
            }
            groups.push(vec![candidate]);
        }

        let mut clusters: Vec<FusedTransientCluster> = Vec::new();
        for group in groups {
            let mut contributing_tracks = BTreeSet::new();
            let mut reference_present = false;
            let mut total_weight: u128 = 0;
            let mut weighted_frame_sum: u128 = 0;
            let mut ref_weight: u128 = 0;
            let mut ref_frame_sum: u128 = 0;
            let mut dominant_track_id: u64 = 0;
            let mut dominant_score: u64 = 0;
            let mut score_sum: u64 = 0;

            for item in &group {
                let track = self.tracks.get(&item.track_id).ok_or(
                    ElasticPhaseGroupError::TrackNotFound {
                        track_id: item.track_id,
                    },
                )?;
                let effective_weight = u64::from(track.priority_weight_milli)
                    .saturating_mul(u64::from(item.strength_milli))
                    .saturating_mul(u64::from(item.confidence_milli))
                    / 1_000_000;
                let weighted_u128 = u128::from(effective_weight.max(1));

                contributing_tracks.insert(item.track_id);
                total_weight = total_weight.saturating_add(weighted_u128);
                weighted_frame_sum = weighted_frame_sum
                    .saturating_add(weighted_u128.saturating_mul(u128::from(item.sample_frame)));
                score_sum = score_sum.saturating_add(effective_weight);

                if track.is_q_reference {
                    reference_present = true;
                    ref_weight = ref_weight.saturating_add(weighted_u128);
                    ref_frame_sum = ref_frame_sum.saturating_add(
                        weighted_u128.saturating_mul(u128::from(item.sample_frame)),
                    );
                }

                let track_rank = effective_weight
                    .saturating_add(if track.is_q_reference { 500 } else { 0 })
                    .saturating_add(u64::from(item.sharpness_milli) / 4);
                if track_rank > dominant_score {
                    dominant_score = track_rank;
                    dominant_track_id = item.track_id;
                }
            }

            let anchor_sample_frame = if reference_present && ref_weight > 0 {
                u64::try_from(ref_frame_sum / ref_weight).unwrap_or(u64::MAX)
            } else if total_weight > 0 {
                u64::try_from(weighted_frame_sum / total_weight).unwrap_or(u64::MAX)
            } else {
                continue;
            };

            let normalized_score = (score_sum / u64::try_from(group.len()).unwrap_or(1).max(1))
                .min(u64::from(MAX_PRIORITY_WEIGHT_MILLI));
            let weighted_score_milli = u32::try_from(normalized_score).unwrap_or(1000);

            clusters.push(FusedTransientCluster {
                anchor_sample_frame,
                weighted_score_milli,
                contributing_tracks,
                reference_present,
                dominant_track_id,
            });
        }

        Ok(clusters)
    }

    pub fn promote_clusters_to_markers(
        &mut self,
        clusters: &[FusedTransientCluster],
        next_marker_id: u64,
    ) -> Result<Vec<u64>, ElasticPhaseGroupError> {
        let mut created_ids = Vec::new();
        let mut current_id = next_marker_id;
        for (index, cluster) in clusters.iter().enumerate() {
            let marker = WarpMarker {
                marker_id: current_id,
                source_frame: cluster.anchor_sample_frame,
                target_frame: cluster.anchor_sample_frame,
                locked_to_group: true,
                is_q_reference_origin: cluster.reference_present,
                confidence_milli: cluster.weighted_score_milli,
                label: format!("瞬态锚点-{}", index + 1),
            };
            self.add_warp_marker(marker)?;
            created_ids.push(current_id);
            current_id = current_id.saturating_add(1);
        }
        Ok(created_ids)
    }

    pub fn add_warp_marker(&mut self, marker: WarpMarker) -> Result<(), ElasticPhaseGroupError> {
        if self.markers.contains_key(&marker.marker_id) {
            return Err(ElasticPhaseGroupError::DuplicateMarkerId {
                marker_id: marker.marker_id,
            });
        }
        if marker.confidence_milli > MAX_PRIORITY_WEIGHT_MILLI {
            return Err(ElasticPhaseGroupError::InvalidConfidenceThreshold {
                threshold_milli: marker.confidence_milli,
            });
        }

        let mut ordered: Vec<&WarpMarker> = self.markers.values().collect();
        ordered.push(&marker);
        ordered.sort_by_key(|item| (item.source_frame, item.marker_id));

        let mut prev_source: Option<u64> = None;
        let mut prev_target: Option<u64> = None;
        for item in ordered {
            if let Some(prev_src) = prev_source
                && item.source_frame == prev_src
            {
                return Err(ElasticPhaseGroupError::AnchorOrderViolation {
                    marker_id: item.marker_id,
                    source_frame: item.source_frame,
                    previous_source_frame: prev_src,
                });
            }
            if let Some(prev_tgt) = prev_target
                && item.target_frame <= prev_tgt
            {
                return Err(ElasticPhaseGroupError::NonMonotonicWarpTarget {
                    marker_id: item.marker_id,
                    target_frame: item.target_frame,
                    previous_target_frame: prev_tgt,
                });
            }
            prev_source = Some(item.source_frame);
            prev_target = Some(item.target_frame);
        }

        let marker_id = marker.marker_id;
        let target_frame = marker.target_frame;
        let locked = marker.locked_to_group;
        self.markers.insert(marker_id, marker);

        if locked {
            for (track_id, track) in &self.tracks {
                if track.phase_locked {
                    self.track_marker_frames
                        .insert((*track_id, marker_id), target_frame);
                }
            }
        }
        Ok(())
    }

    pub fn move_warp_marker_locked(
        &mut self,
        marker_id: u64,
        new_target_frame: u64,
    ) -> Result<(), ElasticPhaseGroupError> {
        if !self.markers.contains_key(&marker_id) {
            return Err(ElasticPhaseGroupError::MarkerNotFound { marker_id });
        }

        let mut ordered: Vec<(u64, u64, u64)> = self
            .markers
            .values()
            .map(|item| {
                let target = if item.marker_id == marker_id {
                    new_target_frame
                } else {
                    item.target_frame
                };
                (item.source_frame, item.marker_id, target)
            })
            .collect();
        ordered.sort_by_key(|item| (item.0, item.1));

        for idx in 1..ordered.len() {
            let prev = ordered[idx - 1];
            let curr = ordered[idx];
            if curr.2 <= prev.2 {
                return Err(ElasticPhaseGroupError::NonMonotonicWarpTarget {
                    marker_id: curr.1,
                    target_frame: curr.2,
                    previous_target_frame: prev.2,
                });
            }
            let src_span = curr.0.saturating_sub(prev.0);
            let tgt_span = curr.2.saturating_sub(prev.2);
            if src_span == 0 {
                return Err(ElasticPhaseGroupError::AnchorOrderViolation {
                    marker_id: curr.1,
                    source_frame: curr.0,
                    previous_source_frame: prev.0,
                });
            }
            let ratio = tgt_span as f64 / src_span as f64;
            let alert = self.policy.classify_ratio(ratio)?;
            if alert == StretchAlertLevel::Critical {
                return Err(ElasticPhaseGroupError::StretchRatioExceedsHardLimit {
                    marker_id: curr.1,
                    ratio,
                    max_ratio: self.policy.max_ratio,
                });
            }
        }

        let locked = if let Some(marker) = self.markers.get_mut(&marker_id) {
            marker.target_frame = new_target_frame;
            marker.locked_to_group
        } else {
            return Err(ElasticPhaseGroupError::MarkerNotFound { marker_id });
        };

        if locked {
            for (track_id, track) in &self.tracks {
                if track.phase_locked {
                    self.track_marker_frames
                        .insert((*track_id, marker_id), new_target_frame);
                }
            }
        }
        Ok(())
    }

    pub fn record_track_marker_frame(
        &mut self,
        track_id: u64,
        marker_id: u64,
        observed_frame: u64,
    ) -> Result<(), ElasticPhaseGroupError> {
        if !self.tracks.contains_key(&track_id) {
            return Err(ElasticPhaseGroupError::TrackNotFound { track_id });
        }
        if !self.markers.contains_key(&marker_id) {
            return Err(ElasticPhaseGroupError::MarkerNotFound { marker_id });
        }
        self.track_marker_frames
            .insert((track_id, marker_id), observed_frame);
        Ok(())
    }

    pub fn sync_locked_targets_globally(&mut self) -> Result<usize, ElasticPhaseGroupError> {
        self.validate_reference_tracks()?;
        let mut updated_count: usize = 0;
        for (marker_id, marker) in &self.markers {
            if !marker.locked_to_group {
                continue;
            }
            for (track_id, track) in &self.tracks {
                if !track.phase_locked {
                    continue;
                }
                let entry = self
                    .track_marker_frames
                    .entry((*track_id, *marker_id))
                    .or_insert(marker.target_frame);
                if *entry != marker.target_frame {
                    *entry = marker.target_frame;
                    updated_count = updated_count.saturating_add(1);
                }
            }
        }
        Ok(updated_count)
    }

    pub fn audit_phase_drift(&self) -> Result<Vec<TrackMarkerOffset>, ElasticPhaseGroupError> {
        self.validate_reference_tracks()?;
        let mut violations = Vec::new();

        for (marker_id, marker) in &self.markers {
            if !marker.locked_to_group {
                continue;
            }
            for (track_id, track) in &self.tracks {
                if !track.phase_locked {
                    continue;
                }
                let aligned_frame = self
                    .track_marker_frames
                    .get(&(*track_id, *marker_id))
                    .copied()
                    .unwrap_or(marker.target_frame);
                let abs_drift = aligned_frame.abs_diff(marker.target_frame);
                if abs_drift > self.policy.max_phase_drift_samples {
                    let signed_drift = if aligned_frame >= marker.target_frame {
                        i64::try_from(abs_drift).unwrap_or(i64::MAX)
                    } else {
                        -i64::try_from(abs_drift).unwrap_or(i64::MAX)
                    };
                    violations.push(TrackMarkerOffset {
                        track_id: *track_id,
                        marker_id: *marker_id,
                        aligned_frame,
                        drift_samples: signed_drift,
                        phase_risk: track.role.is_phase_critical() || abs_drift > 4,
                    });
                }
            }
        }

        Ok(violations)
    }

    pub fn build_guard_windows(&self) -> Result<Vec<TransientGuardWindow>, ElasticPhaseGroupError> {
        let pre_samples = self.policy.pre_guard_samples(self.sample_rate_hz)?;
        let post_samples = self.policy.post_guard_samples(self.sample_rate_hz)?;

        let mut ordered: Vec<&WarpMarker> = self.markers.values().collect();
        ordered.sort_by_key(|item| (item.source_frame, item.marker_id));

        let mut windows = Vec::with_capacity(ordered.len());
        for marker in ordered {
            windows.push(TransientGuardWindow {
                marker_id: marker.marker_id,
                transient_frame: marker.source_frame,
                protect_start_frame: marker.source_frame.saturating_sub(pre_samples),
                protect_end_frame: marker.source_frame.saturating_add(post_samples),
                pre_samples,
                post_samples,
            });
        }
        Ok(windows)
    }

    pub fn validate_slice_cut(&self, cut_frame: u64) -> Result<(), ElasticPhaseGroupError> {
        let windows = self.build_guard_windows()?;
        for window in windows {
            if cut_frame > window.protect_start_frame && cut_frame < window.protect_end_frame {
                return Err(ElasticPhaseGroupError::SliceInsideGuardWindow {
                    marker_id: window.marker_id,
                    slice_frame: cut_frame,
                    transient_frame: window.transient_frame,
                });
            }
        }
        Ok(())
    }

    pub fn analyze_segments(&self) -> Result<Vec<StretchSegmentAnalysis>, ElasticPhaseGroupError> {
        if self.markers.is_empty() {
            return Err(ElasticPhaseGroupError::EmptyMarkerSet);
        }
        let pre_samples = self.policy.pre_guard_samples(self.sample_rate_hz)?;
        let post_samples = self.policy.post_guard_samples(self.sample_rate_hz)?;

        let mut ordered: Vec<&WarpMarker> = self.markers.values().collect();
        ordered.sort_by_key(|item| (item.source_frame, item.marker_id));

        let mut segments = Vec::new();
        for idx in 1..ordered.len() {
            let start = ordered[idx - 1];
            let end = ordered[idx];
            let source_span = end.source_frame.saturating_sub(start.source_frame);
            let target_span = end.target_frame.saturating_sub(start.target_frame);
            if source_span == 0 {
                return Err(ElasticPhaseGroupError::AnchorOrderViolation {
                    marker_id: end.marker_id,
                    source_frame: end.source_frame,
                    previous_source_frame: start.source_frame,
                });
            }
            let stretch_ratio = target_span as f64 / source_span as f64;
            let alert_level = self.policy.classify_ratio(stretch_ratio)?;
            let guard_overlap = source_span < pre_samples.saturating_add(post_samples);
            let message = match alert_level {
                StretchAlertLevel::Normal => {
                    if guard_overlap {
                        "拉伸倍率正常，但相邻瞬态保护窗存在重叠".to_string()
                    } else {
                        "拉伸倍率正常且瞬态保护窗独立".to_string()
                    }
                }
                StretchAlertLevel::Warning => {
                    format!(
                        "拉伸倍率 {stretch_ratio:.3} 已达告警阈值 {:.3}，建议复核鼓组音质",
                        self.policy.warning_ratio
                    )
                }
                StretchAlertLevel::Critical => {
                    format!(
                        "拉伸倍率 {stretch_ratio:.3} 超出极限阈值 {:.3}，存在严重伪影风险",
                        self.policy.max_ratio
                    )
                }
            };
            segments.push(StretchSegmentAnalysis {
                start_marker_id: start.marker_id,
                end_marker_id: end.marker_id,
                source_span_samples: source_span,
                target_span_samples: target_span,
                stretch_ratio,
                alert_level,
                guard_overlap,
                message,
            });
        }
        Ok(segments)
    }

    pub fn build_phase_locked_slices(
        &self,
        total_source_frames: u64,
    ) -> Result<Vec<PhaseSliceSegment>, ElasticPhaseGroupError> {
        if total_source_frames == 0 {
            return Err(ElasticPhaseGroupError::InvalidFrameRange {
                start_frame: 0,
                end_frame: 0,
            });
        }
        if self.markers.is_empty() {
            return Err(ElasticPhaseGroupError::EmptyMarkerSet);
        }
        let track_ids: BTreeSet<u64> = self
            .tracks
            .iter()
            .filter(|(_, track)| track.phase_locked)
            .map(|(id, _)| *id)
            .collect();

        let mut ordered: Vec<&WarpMarker> = self.markers.values().collect();
        ordered.sort_by_key(|item| (item.source_frame, item.marker_id));

        if let Some(last) = ordered.last()
            && last.source_frame >= total_source_frames
        {
            return Err(ElasticPhaseGroupError::InvalidFrameRange {
                start_frame: last.source_frame,
                end_frame: total_source_frames,
            });
        }

        let mut slices = Vec::new();
        let mut cursor_src: u64 = 0;
        let mut cursor_tgt: u64 = 0;

        for marker in &ordered {
            if marker.source_frame > cursor_src {
                let src_span = marker.source_frame.saturating_sub(cursor_src);
                let tgt_span = marker.target_frame.saturating_sub(cursor_tgt);
                let ratio = if src_span > 0 {
                    tgt_span as f64 / src_span as f64
                } else {
                    1.0
                };
                let alert_level = self.policy.classify_ratio(ratio)?;
                slices.push(PhaseSliceSegment {
                    slice_index: slices.len(),
                    source_start_frame: cursor_src,
                    source_end_frame: marker.source_frame,
                    target_start_frame: cursor_tgt,
                    target_end_frame: marker.target_frame,
                    protected_attack: cursor_src > 0,
                    stretch_ratio: ratio,
                    alert_level,
                    track_ids: track_ids.clone(),
                });
            }
            cursor_src = marker.source_frame;
            cursor_tgt = marker.target_frame;
        }

        let remaining_src = total_source_frames.saturating_sub(cursor_src);
        if remaining_src > 0 {
            slices.push(PhaseSliceSegment {
                slice_index: slices.len(),
                source_start_frame: cursor_src,
                source_end_frame: total_source_frames,
                target_start_frame: cursor_tgt,
                target_end_frame: cursor_tgt.saturating_add(remaining_src),
                protected_attack: true,
                stretch_ratio: 1.0,
                alert_level: StretchAlertLevel::Normal,
                track_ids,
            });
        }

        Ok(slices)
    }

    pub fn generate_audit_report(
        &self,
        total_source_frames: u64,
    ) -> Result<PhaseGroupAuditReport, ElasticPhaseGroupError> {
        let reference_track_ids = self.validate_reference_tracks()?;
        let phase_drift_violations = self.audit_phase_drift()?;
        let guard_windows = self.build_guard_windows()?;
        let segments = self.analyze_segments()?;
        let slices = self.build_phase_locked_slices(total_source_frames)?;

        let locked_marker_count = self
            .markers
            .values()
            .filter(|marker| marker.locked_to_group)
            .count();

        let mut max_stretch_ratio: f64 = 1.0;
        let mut worst_alert = StretchAlertLevel::Normal;
        for segment in &segments {
            let effective = segment.stretch_ratio.max(1.0 / segment.stretch_ratio);
            if effective > max_stretch_ratio {
                max_stretch_ratio = effective;
            }
            if segment.alert_level > worst_alert {
                worst_alert = segment.alert_level;
            }
        }

        let phase_coherent =
            phase_drift_violations.is_empty() && worst_alert != StretchAlertLevel::Critical;

        Ok(PhaseGroupAuditReport {
            group_name: self.group_name.clone(),
            sample_rate_hz: self.sample_rate_hz,
            reference_track_ids,
            locked_marker_count,
            max_stretch_ratio,
            worst_alert,
            phase_drift_violations,
            guard_windows,
            segments,
            slices,
            phase_coherent,
        })
    }
}

#[cfg(test)]
mod tests;
