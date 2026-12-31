use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const TIMELINE_STRETCH_WARP_SPEC_SCHEMA_VERSION: u32 = 1;
pub const TIMELINE_STRETCH_WARP_SPEC_KEY: &str = "timeline_stretch_warp_spec_v1";
pub const DEFAULT_MIN_STRETCH_RATIO: f64 = 0.25;
pub const DEFAULT_MAX_STRETCH_RATIO: f64 = 4.0;
pub const DEFAULT_MAX_WARP_MARKERS: usize = 2048;
pub const DEFAULT_MAX_TRANSIENTS: usize = 4096;
pub const DEFAULT_TRANSIENT_SENSITIVITY: f64 = 0.65;
pub const DEFAULT_SNAP_TOLERANCE_TICKS: u64 = 24;
pub const DEFAULT_QUANTIZE_STRENGTH: f64 = 1.0;
pub const MAX_UNDO_HISTORY_DEPTH: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TransientId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct WarpMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WarpAlgorithm {
    Polyphonic,
    Monophonic,
    #[default]
    Rhythmic,
    Varispeed,
    FormantPreserving,
}

impl WarpAlgorithm {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Polyphonic => "复音平滑",
            Self::Monophonic => "单音精修",
            Self::Rhythmic => "节奏瞬态",
            Self::Varispeed => "变速变调",
            Self::FormantPreserving => "共振峰保留",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransientSource {
    #[default]
    AutoDetected,
    UserPlaced,
    GridDerived,
}

impl TransientSource {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AutoDetected => "自动检测",
            Self::UserPlaced => "手动标记",
            Self::GridDerived => "网格派生",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WarpAnchorKind {
    #[default]
    Free,
    Pinned,
    Quantized,
    TransientLocked,
}

impl WarpAnchorKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Free => "自由锚点",
            Self::Pinned => "固定锚点",
            Self::Quantized => "量化对齐",
            Self::TransientLocked => "瞬态锁定",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StretchSpecError {
    InvalidSourceLength,
    InvalidTargetRange,
    SampleRateInvalid,
    NonFiniteParameter {
        field: &'static str,
    },
    SensitivityOutOfRange,
    QuantizeStrengthOutOfRange,
    InvalidGridDivision,
    InvalidRatioBounds,
    StretchRatioOutOfBounds {
        ratio_milli: u32,
        min_milli: u32,
        max_milli: u32,
    },
    MarkerNotFound(u64),
    TransientNotFound(u64),
    DuplicateMarkerPosition {
        source_frame: u64,
    },
    AnchorOrderViolation,
    MarkerLimitReached {
        max: usize,
    },
    TransientLimitReached {
        max: usize,
    },
    ProtectedAnchor(u64),
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    NothingToUndo,
    NothingToRedo,
    TickOverflow,
    FrameOverflow,
}

impl fmt::Display for StretchSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSourceLength => write!(f, "源音频帧数必须大于零"),
            Self::InvalidTargetRange => write!(f, "目标时间区间无效或起止顺序错误"),
            Self::SampleRateInvalid => write!(f, "采样率必须大于零"),
            Self::NonFiniteParameter { field } => write!(f, "参数包含非有限数值：{field}"),
            Self::SensitivityOutOfRange => write!(f, "瞬态检测灵敏度必须在 0.0 至 1.0 之间"),
            Self::QuantizeStrengthOutOfRange => write!(f, "量化强度必须在 0.0 至 1.0 之间"),
            Self::InvalidGridDivision => write!(f, "网格步长必须大于零"),
            Self::InvalidRatioBounds => write!(f, "拉伸倍率上下限无效"),
            Self::StretchRatioOutOfBounds {
                ratio_milli,
                min_milli,
                max_milli,
            } => write!(
                f,
                "拉伸倍率超出安全范围（{} 至 {} 千分比），当前为 {}",
                min_milli, max_milli, ratio_milli
            ),
            Self::MarkerNotFound(id) => write!(f, "找不到指定的拉伸标记编号：{id}"),
            Self::TransientNotFound(id) => write!(f, "找不到指定的瞬态标记编号：{id}"),
            Self::DuplicateMarkerPosition { source_frame } => {
                write!(f, "源帧位置 {source_frame} 已存在拉伸标记")
            }
            Self::AnchorOrderViolation => write!(f, "拉伸标记的时间轴顺序发生倒置或重叠"),
            Self::MarkerLimitReached { max } => write!(f, "拉伸标记数量已达上限：{max}"),
            Self::TransientLimitReached { max } => write!(f, "瞬态标记数量已达上限：{max}"),
            Self::ProtectedAnchor(id) => {
                write!(f, "拉伸标记 {id} 已固定或为边界锚点，无法修改或删除")
            }
            Self::RevisionConflict { expected, actual } => {
                write!(f, "修订号冲突：期望 {expected}，实际 {actual}")
            }
            Self::NothingToUndo => write!(f, "撤销栈已空，无可撤销操作"),
            Self::NothingToRedo => write!(f, "重做栈已空，无可重做操作"),
            Self::TickOverflow => write!(f, "时间位置发生正向溢出"),
            Self::FrameOverflow => write!(f, "音频帧位置发生正向溢出"),
        }
    }
}

impl Error for StretchSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StretchPolicy {
    pub algorithm: WarpAlgorithm,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub preserve_formants: bool,
    pub transient_sensitivity: f64,
    pub snap_tolerance_ticks: u64,
    pub max_markers: usize,
    pub max_transients: usize,
}

impl Default for StretchPolicy {
    fn default() -> Self {
        Self {
            algorithm: WarpAlgorithm::Rhythmic,
            min_ratio: DEFAULT_MIN_STRETCH_RATIO,
            max_ratio: DEFAULT_MAX_STRETCH_RATIO,
            preserve_formants: false,
            transient_sensitivity: DEFAULT_TRANSIENT_SENSITIVITY,
            snap_tolerance_ticks: DEFAULT_SNAP_TOLERANCE_TICKS,
            max_markers: DEFAULT_MAX_WARP_MARKERS,
            max_transients: DEFAULT_MAX_TRANSIENTS,
        }
    }
}

impl StretchPolicy {
    pub fn validate(&self) -> Result<(), StretchSpecError> {
        if !self.min_ratio.is_finite() {
            return Err(StretchSpecError::NonFiniteParameter { field: "min_ratio" });
        }
        if !self.max_ratio.is_finite() {
            return Err(StretchSpecError::NonFiniteParameter { field: "max_ratio" });
        }
        if !self.transient_sensitivity.is_finite() {
            return Err(StretchSpecError::NonFiniteParameter {
                field: "transient_sensitivity",
            });
        }
        if self.min_ratio <= 0.0 || self.max_ratio < self.min_ratio {
            return Err(StretchSpecError::InvalidRatioBounds);
        }
        if !(0.0..=1.0).contains(&self.transient_sensitivity) {
            return Err(StretchSpecError::SensitivityOutOfRange);
        }
        if self.max_markers < 2 {
            return Err(StretchSpecError::MarkerLimitReached {
                max: self.max_markers,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientMarker {
    pub id: TransientId,
    pub source_frame: u64,
    pub strength: f64,
    pub source: TransientSource,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WarpMarker {
    pub id: WarpMarkerId,
    pub source_frame: u64,
    pub target_tick: u64,
    pub kind: WarpAnchorKind,
    pub pinned: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpSegment {
    pub start_source_frame: u64,
    pub end_source_frame: u64,
    pub start_tick: u64,
    pub end_tick: u64,
    pub stretch_ratio: f64,
    pub ticks_per_frame: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct QuantizeReport {
    pub evaluated_markers: usize,
    pub aligned_markers: usize,
    pub skipped_pinned: usize,
    pub skipped_out_of_bounds: usize,
    pub max_delta_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WarpValidationReport {
    pub segment_count: usize,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub total_source_frames: u64,
    pub total_target_ticks: u64,
    pub is_monotonic: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpSnapshot {
    pub markers: BTreeMap<WarpMarkerId, WarpMarker>,
    pub transients: BTreeMap<TransientId, TransientMarker>,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WarpPlan {
    track_id: TrackId,
    clip_id: ClipId,
    sample_rate_hz: u32,
    source_total_frames: u64,
    clip_start_tick: u64,
    clip_end_tick: u64,
    nominal_ticks_per_frame: f64,
    policy: StretchPolicy,
    markers: BTreeMap<WarpMarkerId, WarpMarker>,
    transients: BTreeMap<TransientId, TransientMarker>,
    revision: u64,
    next_marker_id: u64,
    next_transient_id: u64,
    undo_stack: Vec<WarpSnapshot>,
    redo_stack: Vec<WarpSnapshot>,
}

fn to_milli(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let scaled = (value * 1000.0).round();
    if scaled >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        scaled as u32
    }
}

impl WarpPlan {
    pub fn new(
        track_id: TrackId,
        clip_id: ClipId,
        sample_rate_hz: u32,
        source_total_frames: u64,
        clip_start_tick: u64,
        clip_end_tick: u64,
        policy: StretchPolicy,
    ) -> Result<Self, StretchSpecError> {
        if sample_rate_hz == 0 {
            return Err(StretchSpecError::SampleRateInvalid);
        }
        if source_total_frames == 0 {
            return Err(StretchSpecError::InvalidSourceLength);
        }
        if clip_end_tick <= clip_start_tick {
            return Err(StretchSpecError::InvalidTargetRange);
        }
        policy.validate()?;
        let target_span = clip_end_tick - clip_start_tick;
        let nominal_ticks_per_frame = target_span as f64 / source_total_frames as f64;
        if !nominal_ticks_per_frame.is_finite() || nominal_ticks_per_frame <= 0.0 {
            return Err(StretchSpecError::InvalidTargetRange);
        }
        let mut markers = BTreeMap::new();
        let start_id = WarpMarkerId(1);
        let end_id = WarpMarkerId(2);
        markers.insert(
            start_id,
            WarpMarker {
                id: start_id,
                source_frame: 0,
                target_tick: clip_start_tick,
                kind: WarpAnchorKind::Pinned,
                pinned: true,
            },
        );
        markers.insert(
            end_id,
            WarpMarker {
                id: end_id,
                source_frame: source_total_frames,
                target_tick: clip_end_tick,
                kind: WarpAnchorKind::Pinned,
                pinned: true,
            },
        );
        Ok(Self {
            track_id,
            clip_id,
            sample_rate_hz,
            source_total_frames,
            clip_start_tick,
            clip_end_tick,
            nominal_ticks_per_frame,
            policy,
            markers,
            transients: BTreeMap::new(),
            revision: 0,
            next_marker_id: 3,
            next_transient_id: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn track_id(&self) -> TrackId {
        self.track_id
    }

    pub fn clip_id(&self) -> ClipId {
        self.clip_id
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn source_total_frames(&self) -> u64 {
        self.source_total_frames
    }

    pub fn clip_start_tick(&self) -> u64 {
        self.clip_start_tick
    }

    pub fn clip_end_tick(&self) -> u64 {
        self.clip_end_tick
    }

    pub fn policy(&self) -> StretchPolicy {
        self.policy
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn marker_count(&self) -> usize {
        self.markers.len()
    }

    pub fn transient_count(&self) -> usize {
        self.transients.len()
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn check_revision(&self, expected: u64) -> Result<(), StretchSpecError> {
        if self.revision != expected {
            return Err(StretchSpecError::RevisionConflict {
                expected,
                actual: self.revision,
            });
        }
        Ok(())
    }

    pub fn snapshot(&self) -> WarpSnapshot {
        WarpSnapshot {
            markers: self.markers.clone(),
            transients: self.transients.clone(),
            revision: self.revision,
        }
    }

    pub fn register_transient(
        &mut self,
        source_frame: u64,
        strength: f64,
        source: TransientSource,
    ) -> Result<TransientId, StretchSpecError> {
        if !strength.is_finite() {
            return Err(StretchSpecError::NonFiniteParameter { field: "strength" });
        }
        if !(0.0..=1.0).contains(&strength) {
            return Err(StretchSpecError::SensitivityOutOfRange);
        }
        if source_frame == 0 || source_frame >= self.source_total_frames {
            return Err(StretchSpecError::InvalidSourceLength);
        }
        if self.transients.len() >= self.policy.max_transients {
            return Err(StretchSpecError::TransientLimitReached {
                max: self.policy.max_transients,
            });
        }
        let id = TransientId(self.next_transient_id);
        let next = self
            .next_transient_id
            .checked_add(1)
            .ok_or(StretchSpecError::FrameOverflow)?;
        self.push_undo_snapshot();
        self.next_transient_id = next;
        self.transients.insert(
            id,
            TransientMarker {
                id,
                source_frame,
                strength,
                source,
                enabled: true,
            },
        );
        self.advance_revision();
        Ok(id)
    }

    pub fn toggle_transient(
        &mut self,
        id: TransientId,
        enabled: bool,
    ) -> Result<(), StretchSpecError> {
        let Some(existing) = self.transients.get(&id).copied() else {
            return Err(StretchSpecError::TransientNotFound(id.0));
        };
        if existing.enabled == enabled {
            return Ok(());
        }
        self.push_undo_snapshot();
        if let Some(entry) = self.transients.get_mut(&id) {
            entry.enabled = enabled;
        }
        self.advance_revision();
        Ok(())
    }

    pub fn insert_marker(
        &mut self,
        source_frame: u64,
        target_tick: u64,
        kind: WarpAnchorKind,
    ) -> Result<WarpMarkerId, StretchSpecError> {
        if source_frame == 0 || source_frame >= self.source_total_frames {
            return Err(StretchSpecError::InvalidSourceLength);
        }
        if target_tick <= self.clip_start_tick || target_tick >= self.clip_end_tick {
            return Err(StretchSpecError::InvalidTargetRange);
        }
        if self.markers.len() >= self.policy.max_markers {
            return Err(StretchSpecError::MarkerLimitReached {
                max: self.policy.max_markers,
            });
        }
        let ordered = self.sorted_markers();
        for existing in &ordered {
            if existing.source_frame == source_frame {
                return Err(StretchSpecError::DuplicateMarkerPosition { source_frame });
            }
        }
        let (left, right) = self
            .find_enclosing_markers(&ordered, source_frame)
            .ok_or(StretchSpecError::AnchorOrderViolation)?;
        if target_tick <= left.target_tick || target_tick >= right.target_tick {
            return Err(StretchSpecError::AnchorOrderViolation);
        }
        self.check_segment_ratio(
            left.source_frame,
            source_frame,
            left.target_tick,
            target_tick,
        )?;
        self.check_segment_ratio(
            source_frame,
            right.source_frame,
            target_tick,
            right.target_tick,
        )?;

        let id = WarpMarkerId(self.next_marker_id);
        let next = self
            .next_marker_id
            .checked_add(1)
            .ok_or(StretchSpecError::TickOverflow)?;
        self.push_undo_snapshot();
        self.next_marker_id = next;
        let pinned = matches!(kind, WarpAnchorKind::Pinned);
        self.markers.insert(
            id,
            WarpMarker {
                id,
                source_frame,
                target_tick,
                kind,
                pinned,
            },
        );
        self.advance_revision();
        Ok(id)
    }

    pub fn move_marker(
        &mut self,
        id: WarpMarkerId,
        new_target_tick: u64,
    ) -> Result<(), StretchSpecError> {
        let Some(current) = self.markers.get(&id).copied() else {
            return Err(StretchSpecError::MarkerNotFound(id.0));
        };
        if self.is_boundary_marker(&current) || current.pinned {
            return Err(StretchSpecError::ProtectedAnchor(id.0));
        }
        let ordered = self.sorted_markers();
        let Some(pos) = ordered.iter().position(|m| m.id == id) else {
            return Err(StretchSpecError::MarkerNotFound(id.0));
        };
        if pos == 0 || pos + 1 >= ordered.len() {
            return Err(StretchSpecError::ProtectedAnchor(id.0));
        }
        let left = ordered[pos - 1];
        let right = ordered[pos + 1];
        if new_target_tick <= left.target_tick || new_target_tick >= right.target_tick {
            return Err(StretchSpecError::AnchorOrderViolation);
        }
        self.check_segment_ratio(
            left.source_frame,
            current.source_frame,
            left.target_tick,
            new_target_tick,
        )?;
        self.check_segment_ratio(
            current.source_frame,
            right.source_frame,
            new_target_tick,
            right.target_tick,
        )?;
        self.push_undo_snapshot();
        if let Some(entry) = self.markers.get_mut(&id) {
            entry.target_tick = new_target_tick;
        }
        self.advance_revision();
        Ok(())
    }

    pub fn set_marker_pinned(
        &mut self,
        id: WarpMarkerId,
        pinned: bool,
    ) -> Result<(), StretchSpecError> {
        let Some(current) = self.markers.get(&id).copied() else {
            return Err(StretchSpecError::MarkerNotFound(id.0));
        };
        if self.is_boundary_marker(&current) {
            return Err(StretchSpecError::ProtectedAnchor(id.0));
        }
        if current.pinned == pinned {
            return Ok(());
        }
        self.push_undo_snapshot();
        if let Some(entry) = self.markers.get_mut(&id) {
            entry.pinned = pinned;
            if pinned {
                entry.kind = WarpAnchorKind::Pinned;
            }
        }
        self.advance_revision();
        Ok(())
    }

    pub fn remove_marker(&mut self, id: WarpMarkerId) -> Result<WarpMarker, StretchSpecError> {
        let Some(current) = self.markers.get(&id).copied() else {
            return Err(StretchSpecError::MarkerNotFound(id.0));
        };
        if self.is_boundary_marker(&current) || current.pinned {
            return Err(StretchSpecError::ProtectedAnchor(id.0));
        }
        let ordered = self.sorted_markers();
        let Some(pos) = ordered.iter().position(|m| m.id == id) else {
            return Err(StretchSpecError::MarkerNotFound(id.0));
        };
        if pos == 0 || pos + 1 >= ordered.len() {
            return Err(StretchSpecError::ProtectedAnchor(id.0));
        }
        let left = ordered[pos - 1];
        let right = ordered[pos + 1];
        self.check_segment_ratio(
            left.source_frame,
            right.source_frame,
            left.target_tick,
            right.target_tick,
        )?;
        self.push_undo_snapshot();
        let removed = self
            .markers
            .remove(&id)
            .ok_or(StretchSpecError::MarkerNotFound(id.0))?;
        self.advance_revision();
        Ok(removed)
    }

    pub fn promote_transients_to_markers(
        &mut self,
        min_strength: f64,
    ) -> Result<usize, StretchSpecError> {
        if !min_strength.is_finite() {
            return Err(StretchSpecError::NonFiniteParameter {
                field: "min_strength",
            });
        }
        if !(0.0..=1.0).contains(&min_strength) {
            return Err(StretchSpecError::SensitivityOutOfRange);
        }
        let mut candidates: Vec<TransientMarker> = self
            .transients
            .values()
            .copied()
            .filter(|t| t.enabled && t.strength >= min_strength)
            .collect();
        candidates.sort_by_key(|t| t.source_frame);

        let mut working_markers = self.markers.clone();
        let mut next_id = self.next_marker_id;
        let mut inserted_count = 0usize;

        for candidate in candidates {
            if working_markers.len() >= self.policy.max_markers {
                return Err(StretchSpecError::MarkerLimitReached {
                    max: self.policy.max_markers,
                });
            }
            if working_markers
                .values()
                .any(|m| m.source_frame == candidate.source_frame)
            {
                continue;
            }
            let Some(mapped_tick_f64) =
                Self::map_source_in_map(&working_markers, candidate.source_frame)
            else {
                continue;
            };
            let target_tick = mapped_tick_f64.round() as u64;
            let ordered = Self::sort_marker_map(&working_markers);
            let Some((left, right)) = self.find_enclosing_markers(&ordered, candidate.source_frame)
            else {
                continue;
            };
            if target_tick <= left.target_tick || target_tick >= right.target_tick {
                continue;
            }
            if self
                .check_segment_ratio(
                    left.source_frame,
                    candidate.source_frame,
                    left.target_tick,
                    target_tick,
                )
                .is_err()
                || self
                    .check_segment_ratio(
                        candidate.source_frame,
                        right.source_frame,
                        target_tick,
                        right.target_tick,
                    )
                    .is_err()
            {
                continue;
            }
            let id = WarpMarkerId(next_id);
            next_id = next_id
                .checked_add(1)
                .ok_or(StretchSpecError::TickOverflow)?;
            working_markers.insert(
                id,
                WarpMarker {
                    id,
                    source_frame: candidate.source_frame,
                    target_tick,
                    kind: WarpAnchorKind::TransientLocked,
                    pinned: false,
                },
            );
            inserted_count += 1;
        }

        if inserted_count > 0 {
            self.push_undo_snapshot();
            self.markers = working_markers;
            self.next_marker_id = next_id;
            self.advance_revision();
        }
        Ok(inserted_count)
    }

    pub fn quantize_markers_to_grid(
        &mut self,
        grid_division_ticks: u64,
        strength: f64,
        respect_tolerance: bool,
    ) -> Result<QuantizeReport, StretchSpecError> {
        if grid_division_ticks == 0 {
            return Err(StretchSpecError::InvalidGridDivision);
        }
        if !strength.is_finite() {
            return Err(StretchSpecError::NonFiniteParameter { field: "strength" });
        }
        if !(0.0..=1.0).contains(&strength) {
            return Err(StretchSpecError::QuantizeStrengthOutOfRange);
        }
        let ordered = self.sorted_markers();
        let mut working = self.markers.clone();
        let mut report = QuantizeReport::default();

        for idx in 1..ordered.len().saturating_sub(1) {
            let current = ordered[idx];
            report.evaluated_markers += 1;
            if current.pinned || self.is_boundary_marker(&current) {
                report.skipped_pinned += 1;
                continue;
            }
            let rel_tick = current.target_tick.saturating_sub(self.clip_start_tick);
            let nearest_step = ((rel_tick as f64 / grid_division_ticks as f64).round() as u64)
                .checked_mul(grid_division_ticks)
                .ok_or(StretchSpecError::TickOverflow)?;
            let grid_tick = self
                .clip_start_tick
                .checked_add(nearest_step)
                .ok_or(StretchSpecError::TickOverflow)?;
            let abs_delta = current.target_tick.abs_diff(grid_tick);
            if respect_tolerance && abs_delta > self.policy.snap_tolerance_ticks {
                report.skipped_out_of_bounds += 1;
                continue;
            }
            let blended = current.target_tick as f64
                + (grid_tick as f64 - current.target_tick as f64) * strength;
            let new_tick = blended.round() as u64;
            let Some(left) = working.get(&ordered[idx - 1].id).copied() else {
                continue;
            };
            let Some(right) = working.get(&ordered[idx + 1].id).copied() else {
                continue;
            };
            if new_tick <= left.target_tick || new_tick >= right.target_tick {
                report.skipped_out_of_bounds += 1;
                continue;
            }
            if self
                .check_segment_ratio(
                    left.source_frame,
                    current.source_frame,
                    left.target_tick,
                    new_tick,
                )
                .is_err()
                || self
                    .check_segment_ratio(
                        current.source_frame,
                        right.source_frame,
                        new_tick,
                        right.target_tick,
                    )
                    .is_err()
            {
                report.skipped_out_of_bounds += 1;
                continue;
            }
            let moved = current.target_tick.abs_diff(new_tick);
            if moved > 0 {
                if let Some(entry) = working.get_mut(&current.id) {
                    entry.target_tick = new_tick;
                    entry.kind = WarpAnchorKind::Quantized;
                }
                report.aligned_markers += 1;
                if moved > report.max_delta_ticks {
                    report.max_delta_ticks = moved;
                }
            }
        }

        if report.aligned_markers > 0 {
            self.push_undo_snapshot();
            self.markers = working;
            self.advance_revision();
        }
        Ok(report)
    }

    pub fn reset_to_linear(&mut self) -> Result<(), StretchSpecError> {
        let has_interior = self.markers.values().any(|m| !self.is_boundary_marker(m));
        if !has_interior {
            return Ok(());
        }
        self.push_undo_snapshot();
        let start_frame = 0;
        let end_frame = self.source_total_frames;
        self.markers
            .retain(|_, m| m.source_frame == start_frame || m.source_frame == end_frame);
        self.advance_revision();
        Ok(())
    }

    pub fn compiled_segments(&self) -> Vec<WarpSegment> {
        let ordered = self.sorted_markers();
        let mut segments = Vec::with_capacity(ordered.len().saturating_sub(1));
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            let frame_span = right.source_frame.saturating_sub(left.source_frame);
            let tick_span = right.target_tick.saturating_sub(left.target_tick);
            if frame_span == 0 {
                continue;
            }
            let ticks_per_frame = tick_span as f64 / frame_span as f64;
            let stretch_ratio = ticks_per_frame / self.nominal_ticks_per_frame;
            segments.push(WarpSegment {
                start_source_frame: left.source_frame,
                end_source_frame: right.source_frame,
                start_tick: left.target_tick,
                end_tick: right.target_tick,
                stretch_ratio,
                ticks_per_frame,
            });
        }
        segments
    }

    pub fn map_source_frame_to_tick(&self, source_frame: u64) -> Option<f64> {
        Self::map_source_in_map(&self.markers, source_frame)
    }

    pub fn map_tick_to_source_frame(&self, target_tick: u64) -> Option<f64> {
        if target_tick < self.clip_start_tick || target_tick > self.clip_end_tick {
            return None;
        }
        let ordered = self.sorted_markers();
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if target_tick >= left.target_tick && target_tick <= right.target_tick {
                let tick_span = right.target_tick.saturating_sub(left.target_tick);
                if tick_span == 0 {
                    return Some(left.source_frame as f64);
                }
                let ratio = (target_tick - left.target_tick) as f64 / tick_span as f64;
                let frame_span = right.source_frame.saturating_sub(left.source_frame) as f64;
                return Some(left.source_frame as f64 + ratio * frame_span);
            }
        }
        None
    }

    pub fn validate(&self) -> Result<WarpValidationReport, StretchSpecError> {
        let ordered = self.sorted_markers();
        if ordered.len() < 2 {
            return Err(StretchSpecError::AnchorOrderViolation);
        }
        let mut min_ratio = f64::INFINITY;
        let mut max_ratio = 0.0f64;
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if right.source_frame <= left.source_frame || right.target_tick <= left.target_tick {
                return Err(StretchSpecError::AnchorOrderViolation);
            }
            let ratio = self.check_segment_ratio(
                left.source_frame,
                right.source_frame,
                left.target_tick,
                right.target_tick,
            )?;
            if ratio < min_ratio {
                min_ratio = ratio;
            }
            if ratio > max_ratio {
                max_ratio = ratio;
            }
        }

        Ok(WarpValidationReport {
            segment_count: ordered.len().saturating_sub(1),
            min_ratio,
            max_ratio,
            total_source_frames: self.source_total_frames,
            total_target_ticks: self.clip_end_tick.saturating_sub(self.clip_start_tick),
            is_monotonic: true,
        })
    }

    pub fn undo(&mut self) -> Result<u64, StretchSpecError> {
        let previous = self
            .undo_stack
            .pop()
            .ok_or(StretchSpecError::NothingToUndo)?;
        let current = self.snapshot();
        self.redo_stack.push(current);
        self.markers = previous.markers;
        self.transients = previous.transients;
        self.revision = previous.revision;
        Ok(self.revision)
    }

    pub fn redo(&mut self) -> Result<u64, StretchSpecError> {
        let next = self
            .redo_stack
            .pop()
            .ok_or(StretchSpecError::NothingToRedo)?;
        let current = self.snapshot();
        self.undo_stack.push(current);
        self.markers = next.markers;
        self.transients = next.transients;
        self.revision = next.revision;
        Ok(self.revision)
    }

    fn is_boundary_marker(&self, marker: &WarpMarker) -> bool {
        marker.source_frame == 0 || marker.source_frame == self.source_total_frames
    }

    fn push_undo_snapshot(&mut self) {
        if self.undo_stack.len() >= MAX_UNDO_HISTORY_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.snapshot());
        self.redo_stack.clear();
    }

    fn advance_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }

    fn sorted_markers(&self) -> Vec<WarpMarker> {
        Self::sort_marker_map(&self.markers)
    }

    fn sort_marker_map(map: &BTreeMap<WarpMarkerId, WarpMarker>) -> Vec<WarpMarker> {
        let mut out: Vec<WarpMarker> = map.values().copied().collect();
        out.sort_by_key(|m| (m.source_frame, m.id));
        out
    }

    fn map_source_in_map(
        map: &BTreeMap<WarpMarkerId, WarpMarker>,
        source_frame: u64,
    ) -> Option<f64> {
        let ordered = Self::sort_marker_map(map);
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if source_frame >= left.source_frame && source_frame <= right.source_frame {
                let frame_span = right.source_frame.saturating_sub(left.source_frame);
                if frame_span == 0 {
                    return Some(left.target_tick as f64);
                }
                let ratio = (source_frame - left.source_frame) as f64 / frame_span as f64;
                let tick_span = right.target_tick.saturating_sub(left.target_tick) as f64;
                return Some(left.target_tick as f64 + ratio * tick_span);
            }
        }
        None
    }

    fn find_enclosing_markers(
        &self,
        ordered: &[WarpMarker],
        source_frame: u64,
    ) -> Option<(WarpMarker, WarpMarker)> {
        for pair in ordered.windows(2) {
            if source_frame > pair[0].source_frame && source_frame < pair[1].source_frame {
                return Some((pair[0], pair[1]));
            }
        }
        None
    }

    fn check_segment_ratio(
        &self,
        start_frame: u64,
        end_frame: u64,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<f64, StretchSpecError> {
        if end_frame <= start_frame || end_tick <= start_tick {
            return Err(StretchSpecError::AnchorOrderViolation);
        }
        let frame_span = end_frame - start_frame;
        let tick_span = end_tick - start_tick;
        let ticks_per_frame = tick_span as f64 / frame_span as f64;
        let ratio = ticks_per_frame / self.nominal_ticks_per_frame;
        if !ratio.is_finite() {
            return Err(StretchSpecError::NonFiniteParameter {
                field: "stretch_ratio",
            });
        }
        if ratio < self.policy.min_ratio || ratio > self.policy.max_ratio {
            return Err(StretchSpecError::StretchRatioOutOfBounds {
                ratio_milli: to_milli(ratio),
                min_milli: to_milli(self.policy.min_ratio),
                max_milli: to_milli(self.policy.max_ratio),
            });
        }
        Ok(ratio)
    }
}
