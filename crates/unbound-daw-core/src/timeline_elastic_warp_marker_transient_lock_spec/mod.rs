use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_WARP_MARKERS_PER_CLIP: usize = 4096;
const MAX_TRANSIENTS_PER_CLIP: usize = 8192;
const DEFAULT_MAX_UNDO_DEPTH: usize = 256;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WarpMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransientId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhaseLockGroupId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ElasticAlgorithm {
    #[default]
    Polyphonic,
    Rhythmic,
    Monophonic,
    Varispeed,
    SpectralXForm,
}

impl ElasticAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Polyphonic => "复音自适应",
            Self::Rhythmic => "节奏瞬态保持",
            Self::Monophonic => "单音共振峰保护",
            Self::Varispeed => "变速变调磁带",
            Self::SpectralXForm => "频谱高精度重构",
        }
    }

    pub fn recommended_ratio_bounds(self) -> (f64, f64) {
        match self {
            Self::Polyphonic => (0.5, 2.0),
            Self::Rhythmic => (0.65, 1.75),
            Self::Monophonic => (0.5, 2.0),
            Self::Varispeed => (0.25, 4.0),
            Self::SpectralXForm => (0.25, 4.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum TransientLockMode {
    #[default]
    Free,
    SoftSnap,
    HardPhaseLock,
    MultiMicCoherent,
}

impl TransientLockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Free => "自由伸缩",
            Self::SoftSnap => "柔和吸附",
            Self::HardPhaseLock => "硬瞬态锁相",
            Self::MultiMicCoherent => "多话筒相位一致",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ViolationSeverity {
    Warning,
    Critical,
}

impl ViolationSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElasticWarpError {
    InvalidSampleRate(u32),
    InvalidClipRange,
    ClipAlreadyExists(TrackId, ClipId),
    ClipNotFound(TrackId, ClipId),
    WarpMarkerNotFound(WarpMarkerId),
    TransientNotFound(TransientId),
    WarpMarkerOutOfBounds(WarpMarkerId),
    TransientOutOfBounds(TransientId),
    NonMonotonicSourceOrder(WarpMarkerId, WarpMarkerId),
    NonMonotonicTimelineOrder(WarpMarkerId, WarpMarkerId),
    StretchRatioOutOfRange {
        start_id: WarpMarkerId,
        end_id: WarpMarkerId,
        ratio_milli: u64,
    },
    NonFiniteParameter(&'static str),
    InvalidStretchBounds,
    InvalidConfidence(TransientId),
    InvalidCurveTension(WarpMarkerId),
    MarkerLimitExceeded(usize),
    TransientLimitExceeded(usize),
    TrackFrozen(TrackId),
    MarkerLocked(WarpMarkerId),
    PhaseGroupAlreadyExists(PhaseLockGroupId),
    PhaseGroupNotFound(PhaseLockGroupId),
    PhaseGroupEmpty(PhaseLockGroupId),
    PhaseReferenceMissing(PhaseLockGroupId, TrackId),
    TimelinePositionOutOfRange,
    SourcePositionOutOfRange,
    NothingToUndo,
    NothingToRedo,
}

impl fmt::Display for ElasticWarpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => write!(f, "采样率无效：{rate} 赫兹"),
            Self::InvalidClipRange => write!(f, "音频片段长度必须大于零"),
            Self::ClipAlreadyExists(track, clip) => {
                write!(f, "轨道 {} 上的片段 {} 已注册", track.0, clip.0)
            }
            Self::ClipNotFound(track, clip) => {
                write!(f, "找不到轨道 {} 上的片段 {}", track.0, clip.0)
            }
            Self::WarpMarkerNotFound(id) => write!(f, "找不到伸缩标记：{}", id.0),
            Self::TransientNotFound(id) => write!(f, "找不到瞬态标记：{}", id.0),
            Self::WarpMarkerOutOfBounds(id) => write!(f, "伸缩标记 {} 超出源音频有效范围", id.0),
            Self::TransientOutOfBounds(id) => write!(f, "瞬态标记 {} 超出源音频有效范围", id.0),
            Self::NonMonotonicSourceOrder(prev, curr) => {
                write!(f, "源帧顺序非严格递增：标记 {} 与 {}", prev.0, curr.0)
            }
            Self::NonMonotonicTimelineOrder(prev, curr) => {
                write!(
                    f,
                    "时间线目标帧顺序非严格递增：标记 {} 与 {}",
                    prev.0, curr.0
                )
            }
            Self::StretchRatioOutOfRange {
                start_id,
                end_id,
                ratio_milli,
            } => write!(
                f,
                "区段 {} 至 {} 的伸缩倍率越界（千分比：{ratio_milli}）",
                start_id.0, end_id.0
            ),
            Self::NonFiniteParameter(name) => write!(f, "参数 {name} 包含非有限数值"),
            Self::InvalidStretchBounds => write!(f, "伸缩倍率上下限设置无效"),
            Self::InvalidConfidence(id) => {
                write!(f, "瞬态标记 {} 的置信度必须在零到一之间", id.0)
            }
            Self::InvalidCurveTension(id) => {
                write!(f, "伸缩标记 {} 的曲线张力必须在负一到正一之间", id.0)
            }
            Self::MarkerLimitExceeded(limit) => {
                write!(f, "伸缩标记数量超过单片段上限：{limit}")
            }
            Self::TransientLimitExceeded(limit) => {
                write!(f, "瞬态标记数量超过单片段上限：{limit}")
            }
            Self::TrackFrozen(track) => write!(f, "轨道 {} 已冻结，禁止修改伸缩标记", track.0),
            Self::MarkerLocked(id) => write!(f, "伸缩标记 {} 已锁定，无法移动或删除", id.0),
            Self::PhaseGroupAlreadyExists(group) => write!(f, "锁相组 {} 已存在", group.0),
            Self::PhaseGroupNotFound(group) => write!(f, "找不到锁相组：{}", group.0),
            Self::PhaseGroupEmpty(group) => write!(f, "锁相组 {} 至少需要包含一条轨道", group.0),
            Self::PhaseReferenceMissing(group, track) => {
                write!(f, "锁相组 {} 缺少参考轨道 {}", group.0, track.0)
            }
            Self::TimelinePositionOutOfRange => write!(f, "时间线位置超出已映射的伸缩区间"),
            Self::SourcePositionOutOfRange => write!(f, "源音频位置超出已映射的伸缩区间"),
            Self::NothingToUndo => write!(f, "撤销栈为空，没有可撤销的操作"),
            Self::NothingToRedo => write!(f, "重做栈为空，没有可重做的操作"),
        }
    }
}

impl std::error::Error for ElasticWarpError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientMarker {
    pub id: TransientId,
    pub source_frame: u64,
    pub confidence: f64,
    pub energy_db: f64,
    pub lock_mode: TransientLockMode,
    pub phase_group: Option<PhaseLockGroupId>,
    pub is_downbeat: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpMarker {
    pub id: WarpMarkerId,
    pub source_frame: u64,
    pub target_timeline_frame: u64,
    pub bound_transient: Option<TransientId>,
    pub locked: bool,
    pub curve_tension: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SegmentStretchMetrics {
    pub start_marker_id: WarpMarkerId,
    pub end_marker_id: WarpMarkerId,
    pub source_frames: u64,
    pub target_frames: u64,
    pub stretch_ratio: f64,
    pub tempo_scale: f64,
    pub is_within_limits: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PhaseLockConstraint {
    pub group_id: PhaseLockGroupId,
    pub reference_track_id: TrackId,
    pub member_tracks: BTreeSet<TrackId>,
    pub max_phase_drift_frames: u64,
    pub min_transient_confidence: f64,
    pub enforce_sub_sample_alignment: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticWarpClipSpec {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub sample_rate_hz: u32,
    pub source_length_frames: u64,
    pub timeline_origin_frame: u64,
    pub algorithm: ElasticAlgorithm,
    pub min_stretch_ratio: f64,
    pub max_stretch_ratio: f64,
    pub track_frozen: bool,
    pub transients: BTreeMap<TransientId, TransientMarker>,
    pub warp_markers: BTreeMap<WarpMarkerId, WarpMarker>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhaseLockAuditItem {
    pub group_id: PhaseLockGroupId,
    pub transient_id: TransientId,
    pub reference_track_id: TrackId,
    pub reference_timeline_frame: u64,
    pub member_track_id: TrackId,
    pub member_timeline_frame: u64,
    pub drift_frames: u64,
    pub severity: ViolationSeverity,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpSpecReport {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub algorithm_label_zh: &'static str,
    pub revision: u64,
    pub segment_count: usize,
    pub min_observed_ratio: f64,
    pub max_observed_ratio: f64,
    pub locked_marker_count: usize,
    pub bound_transient_count: usize,
    pub is_compliant: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpSpecTransaction {
    pub tx_id: u64,
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub label_zh: String,
    pub revision_before: u64,
    pub revision_after: u64,
    pub before_markers: BTreeMap<WarpMarkerId, WarpMarker>,
    pub after_markers: BTreeMap<WarpMarkerId, WarpMarker>,
}

#[derive(Debug, Clone, Default)]
pub struct ElasticWarpRegistry {
    clips: BTreeMap<(TrackId, ClipId), ElasticWarpClipSpec>,
    phase_groups: BTreeMap<PhaseLockGroupId, PhaseLockConstraint>,
    revision: u64,
    next_tx_id: u64,
    max_undo_depth: usize,
    undo_stack: Vec<WarpSpecTransaction>,
    redo_stack: Vec<WarpSpecTransaction>,
}

impl ElasticWarpRegistry {
    pub fn new() -> Self {
        Self {
            clips: BTreeMap::new(),
            phase_groups: BTreeMap::new(),
            revision: 0,
            next_tx_id: 1,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clip(&self, track_id: TrackId, clip_id: ClipId) -> Option<&ElasticWarpClipSpec> {
        self.clips.get(&(track_id, clip_id))
    }

    pub fn register_phase_group(
        &mut self,
        constraint: PhaseLockConstraint,
    ) -> Result<(), ElasticWarpError> {
        if self.phase_groups.contains_key(&constraint.group_id) {
            return Err(ElasticWarpError::PhaseGroupAlreadyExists(
                constraint.group_id,
            ));
        }
        if constraint.member_tracks.is_empty() {
            return Err(ElasticWarpError::PhaseGroupEmpty(constraint.group_id));
        }
        if !constraint
            .member_tracks
            .contains(&constraint.reference_track_id)
        {
            return Err(ElasticWarpError::PhaseReferenceMissing(
                constraint.group_id,
                constraint.reference_track_id,
            ));
        }
        if !constraint.min_transient_confidence.is_finite()
            || !(0.0..=1.0).contains(&constraint.min_transient_confidence)
        {
            return Err(ElasticWarpError::NonFiniteParameter("锁相置信度阈值"));
        }
        self.phase_groups.insert(constraint.group_id, constraint);
        Ok(())
    }

    pub fn register_clip(&mut self, spec: ElasticWarpClipSpec) -> Result<(), ElasticWarpError> {
        let key = (spec.track_id, spec.clip_id);
        if self.clips.contains_key(&key) {
            return Err(ElasticWarpError::ClipAlreadyExists(
                spec.track_id,
                spec.clip_id,
            ));
        }
        validate_clip_spec(&spec)?;
        self.clips.insert(key, spec);
        Ok(())
    }

    pub fn validate_clip(
        &self,
        track_id: TrackId,
        clip_id: ClipId,
    ) -> Result<Vec<SegmentStretchMetrics>, ElasticWarpError> {
        let spec = self
            .clips
            .get(&(track_id, clip_id))
            .ok_or(ElasticWarpError::ClipNotFound(track_id, clip_id))?;
        validate_clip_spec(spec)
    }

    pub fn insert_or_move_warp_marker(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        marker: WarpMarker,
    ) -> Result<WarpSpecTransaction, ElasticWarpError> {
        let key = (track_id, clip_id);
        let existing = self
            .clips
            .get(&key)
            .ok_or(ElasticWarpError::ClipNotFound(track_id, clip_id))?;
        if existing.track_frozen {
            return Err(ElasticWarpError::TrackFrozen(track_id));
        }
        if let Some(prev) = existing.warp_markers.get(&marker.id)
            && prev.locked
            && prev != &marker
        {
            return Err(ElasticWarpError::MarkerLocked(marker.id));
        }

        let before_markers = existing.warp_markers.clone();
        let mut candidate = existing.clone();
        candidate.warp_markers.insert(marker.id, marker);
        validate_clip_spec(&candidate)?;

        let after_markers = candidate.warp_markers.clone();
        let tx = self.commit_markers(
            key,
            "更新弹性伸缩标记".to_string(),
            before_markers,
            after_markers,
        );
        Ok(tx)
    }

    pub fn remove_warp_marker(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        marker_id: WarpMarkerId,
    ) -> Result<WarpSpecTransaction, ElasticWarpError> {
        let key = (track_id, clip_id);
        let existing = self
            .clips
            .get(&key)
            .ok_or(ElasticWarpError::ClipNotFound(track_id, clip_id))?;
        if existing.track_frozen {
            return Err(ElasticWarpError::TrackFrozen(track_id));
        }
        let target = existing
            .warp_markers
            .get(&marker_id)
            .ok_or(ElasticWarpError::WarpMarkerNotFound(marker_id))?;
        if target.locked {
            return Err(ElasticWarpError::MarkerLocked(marker_id));
        }

        let before_markers = existing.warp_markers.clone();
        let mut candidate = existing.clone();
        candidate.warp_markers.remove(&marker_id);
        validate_clip_spec(&candidate)?;

        let after_markers = candidate.warp_markers.clone();
        let tx = self.commit_markers(
            key,
            "删除弹性伸缩标记".to_string(),
            before_markers,
            after_markers,
        );
        Ok(tx)
    }

    pub fn bind_marker_to_transient(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        marker_id: WarpMarkerId,
        transient_id: TransientId,
    ) -> Result<WarpSpecTransaction, ElasticWarpError> {
        let key = (track_id, clip_id);
        let existing = self
            .clips
            .get(&key)
            .ok_or(ElasticWarpError::ClipNotFound(track_id, clip_id))?;
        if existing.track_frozen {
            return Err(ElasticWarpError::TrackFrozen(track_id));
        }
        let transient = existing
            .transients
            .get(&transient_id)
            .ok_or(ElasticWarpError::TransientNotFound(transient_id))?;
        let prev_marker = existing
            .warp_markers
            .get(&marker_id)
            .ok_or(ElasticWarpError::WarpMarkerNotFound(marker_id))?;
        if prev_marker.locked {
            return Err(ElasticWarpError::MarkerLocked(marker_id));
        }

        let before_markers = existing.warp_markers.clone();
        let mut candidate = existing.clone();
        if let Some(m) = candidate.warp_markers.get_mut(&marker_id) {
            m.source_frame = transient.source_frame;
            m.bound_transient = Some(transient_id);
        }
        validate_clip_spec(&candidate)?;

        let after_markers = candidate.warp_markers.clone();
        let tx = self.commit_markers(
            key,
            "绑定伸缩标记至瞬态".to_string(),
            before_markers,
            after_markers,
        );
        Ok(tx)
    }

    pub fn snap_markers_to_transients(
        &mut self,
        track_id: TrackId,
        clip_id: ClipId,
        max_snap_frames: u64,
    ) -> Result<usize, ElasticWarpError> {
        let key = (track_id, clip_id);
        let existing = self
            .clips
            .get(&key)
            .ok_or(ElasticWarpError::ClipNotFound(track_id, clip_id))?;
        if existing.track_frozen {
            return Err(ElasticWarpError::TrackFrozen(track_id));
        }

        let before_markers = existing.warp_markers.clone();
        let mut candidate = existing.clone();
        let mut snapped_count = 0usize;

        let marker_ids: Vec<WarpMarkerId> = candidate.warp_markers.keys().copied().collect();
        for marker_id in marker_ids {
            let (locked, source_frame, already_bound) = match candidate.warp_markers.get(&marker_id)
            {
                Some(m) => (m.locked, m.source_frame, m.bound_transient),
                None => continue,
            };
            if locked || already_bound.is_some() {
                continue;
            }
            let best_transient = candidate
                .transients
                .values()
                .filter(|t| {
                    matches!(
                        t.lock_mode,
                        TransientLockMode::SoftSnap
                            | TransientLockMode::HardPhaseLock
                            | TransientLockMode::MultiMicCoherent
                    )
                })
                .map(|t| (t.source_frame.abs_diff(source_frame), t.id, t.source_frame))
                .filter(|(dist, _, _)| *dist <= max_snap_frames)
                .min_by_key(|(dist, id, _)| (*dist, *id));

            if let Some((_, t_id, t_frame)) = best_transient
                && let Some(m) = candidate.warp_markers.get_mut(&marker_id)
            {
                m.source_frame = t_frame;
                m.bound_transient = Some(t_id);
                snapped_count += 1;
            }
        }

        if snapped_count == 0 {
            return Ok(0);
        }

        validate_clip_spec(&candidate)?;
        let after_markers = candidate.warp_markers.clone();
        self.commit_markers(
            key,
            "自动吸附伸缩标记至瞬态".to_string(),
            before_markers,
            after_markers,
        );
        Ok(snapped_count)
    }

    pub fn map_source_to_timeline(
        &self,
        track_id: TrackId,
        clip_id: ClipId,
        source_frame: u64,
    ) -> Result<u64, ElasticWarpError> {
        let spec = self
            .clips
            .get(&(track_id, clip_id))
            .ok_or(ElasticWarpError::ClipNotFound(track_id, clip_id))?;
        map_source_frame(spec, source_frame)
    }

    pub fn map_timeline_to_source(
        &self,
        track_id: TrackId,
        clip_id: ClipId,
        timeline_frame: u64,
    ) -> Result<u64, ElasticWarpError> {
        let spec = self
            .clips
            .get(&(track_id, clip_id))
            .ok_or(ElasticWarpError::ClipNotFound(track_id, clip_id))?;
        map_timeline_frame(spec, timeline_frame)
    }

    pub fn audit_phase_lock(
        &self,
        group_id: PhaseLockGroupId,
    ) -> Result<Vec<PhaseLockAuditItem>, ElasticWarpError> {
        let constraint = self
            .phase_groups
            .get(&group_id)
            .ok_or(ElasticWarpError::PhaseGroupNotFound(group_id))?;

        let mut ref_points: BTreeMap<TransientId, u64> = BTreeMap::new();
        for spec in self.clips.values() {
            if spec.track_id != constraint.reference_track_id {
                continue;
            }
            for transient in spec.transients.values() {
                if transient.phase_group == Some(group_id)
                    && transient.confidence >= constraint.min_transient_confidence
                    && let Ok(mapped) = map_source_frame(spec, transient.source_frame)
                {
                    ref_points.insert(transient.id, mapped);
                }
            }
        }

        let mut items = Vec::new();
        for spec in self.clips.values() {
            if spec.track_id == constraint.reference_track_id
                || !constraint.member_tracks.contains(&spec.track_id)
            {
                continue;
            }
            for transient in spec.transients.values() {
                if transient.phase_group != Some(group_id)
                    || transient.confidence < constraint.min_transient_confidence
                {
                    continue;
                }
                let Some(&ref_frame) = ref_points.get(&transient.id) else {
                    continue;
                };
                if let Ok(member_frame) = map_source_frame(spec, transient.source_frame) {
                    let drift = member_frame.abs_diff(ref_frame);
                    if drift > constraint.max_phase_drift_frames {
                        let severity = if matches!(
                            transient.lock_mode,
                            TransientLockMode::HardPhaseLock | TransientLockMode::MultiMicCoherent
                        ) || drift
                            > constraint.max_phase_drift_frames.saturating_mul(2)
                        {
                            ViolationSeverity::Critical
                        } else {
                            ViolationSeverity::Warning
                        };
                        let message_zh = format!(
                            "锁相组 {} 中瞬态 {} 在轨道 {} 偏移 {} 帧（上限 {} 帧）",
                            group_id.0,
                            transient.id.0,
                            spec.track_id.0,
                            drift,
                            constraint.max_phase_drift_frames
                        );
                        items.push(PhaseLockAuditItem {
                            group_id,
                            transient_id: transient.id,
                            reference_track_id: constraint.reference_track_id,
                            reference_timeline_frame: ref_frame,
                            member_track_id: spec.track_id,
                            member_timeline_frame: member_frame,
                            drift_frames: drift,
                            severity,
                            message_zh,
                        });
                    }
                }
            }
        }

        items.sort_by_key(|item| (item.transient_id, item.member_track_id));
        Ok(items)
    }

    pub fn build_clip_report(
        &self,
        track_id: TrackId,
        clip_id: ClipId,
    ) -> Result<WarpSpecReport, ElasticWarpError> {
        let spec = self
            .clips
            .get(&(track_id, clip_id))
            .ok_or(ElasticWarpError::ClipNotFound(track_id, clip_id))?;
        let segments = validate_clip_spec(spec)?;

        let mut min_observed_ratio = 1.0f64;
        let mut max_observed_ratio = 1.0f64;
        if let Some(first) = segments.first() {
            min_observed_ratio = first.stretch_ratio;
            max_observed_ratio = first.stretch_ratio;
            for seg in segments.iter().skip(1) {
                min_observed_ratio = min_observed_ratio.min(seg.stretch_ratio);
                max_observed_ratio = max_observed_ratio.max(seg.stretch_ratio);
            }
        }

        let locked_marker_count = spec.warp_markers.values().filter(|m| m.locked).count();
        let bound_transient_count = spec
            .warp_markers
            .values()
            .filter(|m| m.bound_transient.is_some())
            .count();

        Ok(WarpSpecReport {
            track_id,
            clip_id,
            algorithm_label_zh: spec.algorithm.label_zh(),
            revision: self.revision,
            segment_count: segments.len(),
            min_observed_ratio,
            max_observed_ratio,
            locked_marker_count,
            bound_transient_count,
            is_compliant: segments.iter().all(|s| s.is_within_limits),
        })
    }

    pub fn undo(&mut self) -> Result<WarpSpecTransaction, ElasticWarpError> {
        let tx = self
            .undo_stack
            .pop()
            .ok_or(ElasticWarpError::NothingToUndo)?;
        if let Some(spec) = self.clips.get_mut(&(tx.track_id, tx.clip_id)) {
            spec.warp_markers = tx.before_markers.clone();
        }
        self.revision = tx.revision_before;
        self.redo_stack.push(tx.clone());
        Ok(tx)
    }

    pub fn redo(&mut self) -> Result<WarpSpecTransaction, ElasticWarpError> {
        let tx = self
            .redo_stack
            .pop()
            .ok_or(ElasticWarpError::NothingToRedo)?;
        if let Some(spec) = self.clips.get_mut(&(tx.track_id, tx.clip_id)) {
            spec.warp_markers = tx.after_markers.clone();
        }
        self.revision = tx.revision_after;
        self.undo_stack.push(tx.clone());
        Ok(tx)
    }

    pub fn canonical_digest(&self) -> String {
        let mut hash = FNV_OFFSET_BASIS;
        feed_u64(&mut hash, self.revision);
        feed_u64(&mut hash, self.clips.len() as u64);
        for ((track_id, clip_id), spec) in &self.clips {
            feed_u64(&mut hash, track_id.0);
            feed_u64(&mut hash, clip_id.0);
            feed_u64(&mut hash, spec.sample_rate_hz as u64);
            feed_u64(&mut hash, spec.source_length_frames);
            feed_u64(&mut hash, spec.warp_markers.len() as u64);
            for marker in spec.warp_markers.values() {
                feed_u64(&mut hash, marker.id.0);
                feed_u64(&mut hash, marker.source_frame);
                feed_u64(&mut hash, marker.target_timeline_frame);
                feed_u64(&mut hash, u64::from(marker.locked));
            }
        }
        format!("{hash:016x}")
    }

    fn commit_markers(
        &mut self,
        key: (TrackId, ClipId),
        label_zh: String,
        before_markers: BTreeMap<WarpMarkerId, WarpMarker>,
        after_markers: BTreeMap<WarpMarkerId, WarpMarker>,
    ) -> WarpSpecTransaction {
        let revision_before = self.revision;
        let revision_after = revision_before.saturating_add(1);
        let tx_id = self.next_tx_id;
        self.next_tx_id = self.next_tx_id.saturating_add(1);
        self.revision = revision_after;

        if let Some(spec) = self.clips.get_mut(&key) {
            spec.warp_markers = after_markers.clone();
        }

        let tx = WarpSpecTransaction {
            tx_id,
            track_id: key.0,
            clip_id: key.1,
            label_zh,
            revision_before,
            revision_after,
            before_markers,
            after_markers,
        };

        self.undo_stack.push(tx.clone());
        if self.undo_stack.len() > self.max_undo_depth {
            let overflow = self.undo_stack.len() - self.max_undo_depth;
            self.undo_stack.drain(0..overflow);
        }
        self.redo_stack.clear();
        tx
    }
}

fn validate_clip_spec(
    spec: &ElasticWarpClipSpec,
) -> Result<Vec<SegmentStretchMetrics>, ElasticWarpError> {
    if spec.sample_rate_hz == 0 {
        return Err(ElasticWarpError::InvalidSampleRate(spec.sample_rate_hz));
    }
    if spec.source_length_frames == 0 {
        return Err(ElasticWarpError::InvalidClipRange);
    }
    if !spec.min_stretch_ratio.is_finite()
        || !spec.max_stretch_ratio.is_finite()
        || spec.min_stretch_ratio <= 0.0
        || spec.max_stretch_ratio < spec.min_stretch_ratio
    {
        return Err(ElasticWarpError::InvalidStretchBounds);
    }
    if spec.transients.len() > MAX_TRANSIENTS_PER_CLIP {
        return Err(ElasticWarpError::TransientLimitExceeded(
            MAX_TRANSIENTS_PER_CLIP,
        ));
    }
    if spec.warp_markers.len() > MAX_WARP_MARKERS_PER_CLIP {
        return Err(ElasticWarpError::MarkerLimitExceeded(
            MAX_WARP_MARKERS_PER_CLIP,
        ));
    }

    for transient in spec.transients.values() {
        if transient.source_frame > spec.source_length_frames {
            return Err(ElasticWarpError::TransientOutOfBounds(transient.id));
        }
        if !transient.confidence.is_finite() || !(0.0..=1.0).contains(&transient.confidence) {
            return Err(ElasticWarpError::InvalidConfidence(transient.id));
        }
        if !transient.energy_db.is_finite() {
            return Err(ElasticWarpError::NonFiniteParameter("瞬态能量"));
        }
    }

    let mut ordered: Vec<&WarpMarker> = spec.warp_markers.values().collect();
    for marker in &ordered {
        if marker.source_frame > spec.source_length_frames {
            return Err(ElasticWarpError::WarpMarkerOutOfBounds(marker.id));
        }
        if !marker.curve_tension.is_finite() || !(-1.0..=1.0).contains(&marker.curve_tension) {
            return Err(ElasticWarpError::InvalidCurveTension(marker.id));
        }
        if let Some(t_id) = marker.bound_transient
            && !spec.transients.contains_key(&t_id)
        {
            return Err(ElasticWarpError::TransientNotFound(t_id));
        }
    }

    ordered.sort_by_key(|m| (m.source_frame, m.id));
    let mut segments = Vec::new();
    for pair in ordered.windows(2) {
        let prev = pair[0];
        let curr = pair[1];
        if curr.source_frame <= prev.source_frame {
            return Err(ElasticWarpError::NonMonotonicSourceOrder(prev.id, curr.id));
        }
        if curr.target_timeline_frame <= prev.target_timeline_frame {
            return Err(ElasticWarpError::NonMonotonicTimelineOrder(
                prev.id, curr.id,
            ));
        }
        let source_frames = curr.source_frame - prev.source_frame;
        let target_frames = curr.target_timeline_frame - prev.target_timeline_frame;
        let stretch_ratio = target_frames as f64 / source_frames as f64;
        let tempo_scale = source_frames as f64 / target_frames as f64;
        let is_within_limits =
            stretch_ratio >= spec.min_stretch_ratio && stretch_ratio <= spec.max_stretch_ratio;
        if !is_within_limits {
            let ratio_milli = (stretch_ratio * 1000.0).round() as u64;
            return Err(ElasticWarpError::StretchRatioOutOfRange {
                start_id: prev.id,
                end_id: curr.id,
                ratio_milli,
            });
        }
        segments.push(SegmentStretchMetrics {
            start_marker_id: prev.id,
            end_marker_id: curr.id,
            source_frames,
            target_frames,
            stretch_ratio,
            tempo_scale,
            is_within_limits,
        });
    }

    Ok(segments)
}

fn map_source_frame(
    spec: &ElasticWarpClipSpec,
    source_frame: u64,
) -> Result<u64, ElasticWarpError> {
    if source_frame > spec.source_length_frames {
        return Err(ElasticWarpError::SourcePositionOutOfRange);
    }
    let mut ordered: Vec<&WarpMarker> = spec.warp_markers.values().collect();
    ordered.sort_by_key(|m| (m.source_frame, m.id));
    if ordered.len() < 2 {
        return Ok(spec.timeline_origin_frame.saturating_add(source_frame));
    }
    let first = ordered[0];
    let last = ordered[ordered.len() - 1];
    if source_frame < first.source_frame {
        let delta = first.source_frame - source_frame;
        return first
            .target_timeline_frame
            .checked_sub(delta)
            .ok_or(ElasticWarpError::SourcePositionOutOfRange);
    }
    if source_frame > last.source_frame {
        let delta = source_frame - last.source_frame;
        return Ok(last.target_timeline_frame.saturating_add(delta));
    }
    for pair in ordered.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if source_frame >= left.source_frame && source_frame <= right.source_frame {
            let src_span = (right.source_frame - left.source_frame) as f64;
            let dst_span = (right.target_timeline_frame - left.target_timeline_frame) as f64;
            let t = (source_frame - left.source_frame) as f64 / src_span;
            let offset = (t * dst_span).round() as u64;
            return Ok(left.target_timeline_frame.saturating_add(offset));
        }
    }
    Err(ElasticWarpError::SourcePositionOutOfRange)
}

fn map_timeline_frame(
    spec: &ElasticWarpClipSpec,
    timeline_frame: u64,
) -> Result<u64, ElasticWarpError> {
    let mut ordered: Vec<&WarpMarker> = spec.warp_markers.values().collect();
    ordered.sort_by_key(|m| (m.target_timeline_frame, m.id));
    if ordered.len() < 2 {
        return timeline_frame
            .checked_sub(spec.timeline_origin_frame)
            .ok_or(ElasticWarpError::TimelinePositionOutOfRange);
    }
    let first = ordered[0];
    let last = ordered[ordered.len() - 1];
    if timeline_frame < first.target_timeline_frame || timeline_frame > last.target_timeline_frame {
        return Err(ElasticWarpError::TimelinePositionOutOfRange);
    }
    for pair in ordered.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if timeline_frame >= left.target_timeline_frame
            && timeline_frame <= right.target_timeline_frame
        {
            let dst_span = (right.target_timeline_frame - left.target_timeline_frame) as f64;
            let src_span = (right.source_frame - left.source_frame) as f64;
            let t = (timeline_frame - left.target_timeline_frame) as f64 / dst_span;
            let offset = (t * src_span).round() as u64;
            return Ok(left.source_frame.saturating_add(offset));
        }
    }
    Err(ElasticWarpError::TimelinePositionOutOfRange)
}

fn feed_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

#[cfg(test)]
mod tests;
