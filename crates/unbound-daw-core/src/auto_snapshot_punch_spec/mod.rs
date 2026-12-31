#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MAX_LANES: usize = 256;
const MAX_SNAPSHOTS: usize = 128;
const MAX_HISTORY_RECORDS: usize = 128;
const MAX_POINTS_PER_LANE: usize = 16_384;
const EPSILON: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Clone, Debug, PartialEq)]
pub enum SnapshotPunchError {
    EmptyIdentifier {
        field: &'static str,
    },
    NonFiniteValue {
        field: &'static str,
    },
    ValueOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRange {
        start_frame: u64,
        end_frame: u64,
    },
    RampTooLong {
        pre_ramp_frames: u64,
        post_ramp_frames: u64,
        range_frames: u64,
    },
    DuplicateSnapshotId {
        snapshot_id: String,
    },
    SnapshotNotFound {
        snapshot_id: String,
    },
    LaneNotFound {
        lane_id: String,
    },
    EmptySnapshotEntries,
    InvalidPointsOrder,
    CapacityExceeded {
        kind: &'static str,
        limit: usize,
    },
    NoActiveSession,
    InvalidStateTransition {
        from: &'static str,
        to: &'static str,
    },
}

impl fmt::Display for SnapshotPunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyIdentifier { field } => write!(f, "标识符 `{field}` 不能为空"),
            Self::NonFiniteValue { field } => write!(f, "字段 `{field}` 的数值必须为有限值"),
            Self::ValueOutOfRange {
                field,
                value,
                min,
                max,
            } => write!(
                f,
                "字段 `{field}` 的数值 {value} 超出允许范围 [{min}, {max}]"
            ),
            Self::InvalidRange {
                start_frame,
                end_frame,
            } => write!(
                f,
                "回弹区间无效：起始帧 {start_frame} 必须小于结束帧 {end_frame}"
            ),
            Self::RampTooLong {
                pre_ramp_frames,
                post_ramp_frames,
                range_frames,
            } => write!(
                f,
                "过渡帧数之和（切入 {pre_ramp_frames} + 回弹 {post_ramp_frames}）超过区间总长度 {range_frames}"
            ),
            Self::DuplicateSnapshotId { snapshot_id } => {
                write!(f, "快照标识 `{snapshot_id}` 已存在")
            }
            Self::SnapshotNotFound { snapshot_id } => {
                write!(f, "未找到快照 `{snapshot_id}`")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到自动化通道 `{lane_id}`")
            }
            Self::EmptySnapshotEntries => write!(f, "快照参数条目不能为空"),
            Self::InvalidPointsOrder => write!(f, "自动化包络点必须按帧位置严格递增"),
            Self::CapacityExceeded { kind, limit } => {
                write!(f, "{kind}数量超出上限 {limit}")
            }
            Self::NoActiveSession => write!(f, "当前没有处于激活状态的快照区间写入会话"),
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法状态转换：不能从 `{from}` 切换至 `{to}`")
            }
        }
    }
}

impl Error for SnapshotPunchError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PunchTargetKind {
    TrackVolume,
    TrackPan,
    SendLevel,
    PluginParam,
    MacroKnob,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReboundMode {
    ReturnToOriginal,
    HoldAfterPunch,
    BlendReturn,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlideShape {
    Linear,
    EqualPower,
    SCurve,
}

impl GlideShape {
    pub fn apply(self, t: f64) -> f64 {
        let x = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => x,
            Self::EqualPower => (x * std::f64::consts::FRAC_PI_2).sin().clamp(0.0, 1.0),
            Self::SCurve => x * x * (3.0 - 2.0 * x),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PunchState {
    Idle,
    Previewing,
    Armed,
    Committed,
    RolledBack,
}

impl PunchState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Previewing => "预览中",
            Self::Armed => "就绪待写",
            Self::Committed => "已提交",
            Self::RolledBack => "已回滚",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopePoint {
    pub frame: u64,
    pub value: f64,
}

impl EnvelopePoint {
    pub fn new(frame: u64, value: f64) -> Result<Self, SnapshotPunchError> {
        validate_norm_value("包络点取值", value)?;
        Ok(Self { frame, value })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct EnvelopeLane {
    pub lane_id: String,
    pub target: PunchTargetKind,
    points: Vec<EnvelopePoint>,
}

impl EnvelopeLane {
    pub fn new(
        lane_id: impl Into<String>,
        target: PunchTargetKind,
        points: Vec<EnvelopePoint>,
    ) -> Result<Self, SnapshotPunchError> {
        let id = lane_id.into();
        validate_identifier("lane_id", &id)?;
        if points.len() > MAX_POINTS_PER_LANE {
            return Err(SnapshotPunchError::CapacityExceeded {
                kind: "包络点",
                limit: MAX_POINTS_PER_LANE,
            });
        }
        for point in &points {
            validate_norm_value("包络点取值", point.value)?;
        }
        for pair in points.windows(2) {
            if pair[0].frame >= pair[1].frame {
                return Err(SnapshotPunchError::InvalidPointsOrder);
            }
        }
        Ok(Self {
            lane_id: id,
            target,
            points,
        })
    }

    pub fn points(&self) -> &[EnvelopePoint] {
        &self.points
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn evaluate_at(&self, frame: u64) -> f64 {
        let Some(first) = self.points.first() else {
            return 0.0;
        };
        if frame <= first.frame {
            return sanitize_norm(first.value);
        }
        let Some(last) = self.points.last() else {
            return sanitize_norm(first.value);
        };
        if frame >= last.frame {
            return sanitize_norm(last.value);
        }
        let idx = self.points.partition_point(|p| p.frame < frame);
        if let Some(exact) = self.points.get(idx)
            && exact.frame == frame
        {
            return sanitize_norm(exact.value);
        }
        let prev = self.points[idx.saturating_sub(1)];
        let next = self.points[idx];
        let span = next.frame.saturating_sub(prev.frame);
        if span == 0 {
            return sanitize_norm(next.value);
        }
        let ratio = (frame.saturating_sub(prev.frame) as f64) / (span as f64);
        sanitize_norm(prev.value + (next.value - prev.value) * ratio)
    }

    pub fn slice_range(&self, start_frame: u64, end_frame: u64) -> Vec<EnvelopePoint> {
        self.points
            .iter()
            .copied()
            .filter(|p| p.frame >= start_frame && p.frame <= end_frame)
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SnapshotEntry {
    pub lane_id: String,
    pub target: PunchTargetKind,
    pub captured_value: f64,
    pub enabled: bool,
}

impl SnapshotEntry {
    pub fn new(
        lane_id: impl Into<String>,
        target: PunchTargetKind,
        captured_value: f64,
        enabled: bool,
    ) -> Result<Self, SnapshotPunchError> {
        let id = lane_id.into();
        validate_identifier("lane_id", &id)?;
        validate_norm_value("快照取值", captured_value)?;
        Ok(Self {
            lane_id: id,
            target,
            captured_value,
            enabled,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationSnapshot {
    pub snapshot_id: String,
    pub label: String,
    pub captured_at_frame: u64,
    entries: BTreeMap<String, SnapshotEntry>,
}

impl AutomationSnapshot {
    pub fn new(
        snapshot_id: impl Into<String>,
        label: impl Into<String>,
        captured_at_frame: u64,
        entries: Vec<SnapshotEntry>,
    ) -> Result<Self, SnapshotPunchError> {
        let id = snapshot_id.into();
        validate_identifier("snapshot_id", &id)?;
        let title = label.into();
        validate_identifier("label", &title)?;
        if entries.is_empty() {
            return Err(SnapshotPunchError::EmptySnapshotEntries);
        }
        let mut map = BTreeMap::new();
        for entry in entries {
            validate_identifier("lane_id", &entry.lane_id)?;
            validate_norm_value("快照取值", entry.captured_value)?;
            map.insert(entry.lane_id.clone(), entry);
        }
        Ok(Self {
            snapshot_id: id,
            label: title,
            captured_at_frame,
            entries: map,
        })
    }

    pub fn entries(&self) -> &BTreeMap<String, SnapshotEntry> {
        &self.entries
    }

    pub fn set_entry_enabled(
        &mut self,
        lane_id: &str,
        enabled: bool,
    ) -> Result<(), SnapshotPunchError> {
        let Some(entry) = self.entries.get_mut(lane_id) else {
            return Err(SnapshotPunchError::LaneNotFound {
                lane_id: lane_id.to_owned(),
            });
        };
        entry.enabled = enabled;
        Ok(())
    }

    pub fn enabled_count(&self) -> usize {
        self.entries.values().filter(|entry| entry.enabled).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PunchRange {
    pub start_frame: u64,
    pub end_frame: u64,
    pub pre_ramp_frames: u64,
    pub post_ramp_frames: u64,
    pub glide_shape: GlideShape,
    pub rebound_mode: ReboundMode,
}

impl PunchRange {
    pub fn new(
        start_frame: u64,
        end_frame: u64,
        pre_ramp_frames: u64,
        post_ramp_frames: u64,
        glide_shape: GlideShape,
        rebound_mode: ReboundMode,
    ) -> Result<Self, SnapshotPunchError> {
        if start_frame >= end_frame {
            return Err(SnapshotPunchError::InvalidRange {
                start_frame,
                end_frame,
            });
        }
        let span = end_frame - start_frame;
        let ramp_sum = pre_ramp_frames.saturating_add(post_ramp_frames);
        if ramp_sum > span {
            return Err(SnapshotPunchError::RampTooLong {
                pre_ramp_frames,
                post_ramp_frames,
                range_frames: span,
            });
        }
        Ok(Self {
            start_frame,
            end_frame,
            pre_ramp_frames,
            post_ramp_frames,
            glide_shape,
            rebound_mode,
        })
    }

    pub fn span_frames(&self) -> u64 {
        self.end_frame.saturating_sub(self.start_frame)
    }

    pub fn weight_at(&self, frame: u64) -> f64 {
        if frame < self.start_frame {
            return 0.0;
        }
        if frame >= self.end_frame {
            return match self.rebound_mode {
                ReboundMode::HoldAfterPunch => 1.0,
                ReboundMode::ReturnToOriginal | ReboundMode::BlendReturn => 0.0,
            };
        }
        if self.pre_ramp_frames > 0 && frame < self.start_frame.saturating_add(self.pre_ramp_frames)
        {
            let elapsed = frame.saturating_sub(self.start_frame) as f64;
            let raw = elapsed / (self.pre_ramp_frames as f64);
            return self.glide_shape.apply(raw);
        }
        let fade_out_start = self.end_frame.saturating_sub(self.post_ramp_frames);
        if self.post_ramp_frames > 0 && frame >= fade_out_start {
            return match self.rebound_mode {
                ReboundMode::HoldAfterPunch => 1.0,
                ReboundMode::ReturnToOriginal | ReboundMode::BlendReturn => {
                    let remaining = self.end_frame.saturating_sub(frame) as f64;
                    let raw = remaining / (self.post_ramp_frames as f64);
                    self.glide_shape.apply(raw)
                }
            };
        }
        1.0
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PunchPlanItem {
    pub lane_id: String,
    pub before_points: Vec<EnvelopePoint>,
    pub after_points: Vec<EnvelopePoint>,
    pub touched_frame_count: u64,
    pub delta_peak: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PunchCommitRecord {
    pub commit_id: u64,
    pub snapshot_id: String,
    pub range: PunchRange,
    pub items: BTreeMap<String, PunchPlanItem>,
    pub checksum: u64,
}

pub struct SnapshotPunchEngine {
    lanes: BTreeMap<String, EnvelopeLane>,
    snapshots: BTreeMap<String, AutomationSnapshot>,
    active_snapshot_id: Option<String>,
    active_range: Option<PunchRange>,
    state: PunchState,
    history: Vec<PunchCommitRecord>,
    next_commit_id: u64,
}

impl Default for SnapshotPunchEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SnapshotPunchEngine {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
            snapshots: BTreeMap::new(),
            active_snapshot_id: None,
            active_range: None,
            state: PunchState::Idle,
            history: Vec::new(),
            next_commit_id: 1,
        }
    }

    pub fn state(&self) -> PunchState {
        self.state
    }

    pub fn lane(&self, lane_id: &str) -> Option<&EnvelopeLane> {
        self.lanes.get(lane_id)
    }

    pub fn snapshot(&self, snapshot_id: &str) -> Option<&AutomationSnapshot> {
        self.snapshots.get(snapshot_id)
    }

    pub fn history(&self) -> &[PunchCommitRecord] {
        &self.history
    }

    pub fn register_lane(&mut self, lane: EnvelopeLane) -> Result<(), SnapshotPunchError> {
        if !self.lanes.contains_key(&lane.lane_id) && self.lanes.len() >= MAX_LANES {
            return Err(SnapshotPunchError::CapacityExceeded {
                kind: "自动化通道",
                limit: MAX_LANES,
            });
        }
        self.lanes.insert(lane.lane_id.clone(), lane);
        Ok(())
    }

    pub fn register_snapshot(
        &mut self,
        snapshot: AutomationSnapshot,
    ) -> Result<(), SnapshotPunchError> {
        if self.snapshots.contains_key(&snapshot.snapshot_id) {
            return Err(SnapshotPunchError::DuplicateSnapshotId {
                snapshot_id: snapshot.snapshot_id,
            });
        }
        if self.snapshots.len() >= MAX_SNAPSHOTS {
            return Err(SnapshotPunchError::CapacityExceeded {
                kind: "自动化快照",
                limit: MAX_SNAPSHOTS,
            });
        }
        self.snapshots
            .insert(snapshot.snapshot_id.clone(), snapshot);
        Ok(())
    }

    pub fn capture_snapshot(
        &mut self,
        snapshot_id: impl Into<String>,
        label: impl Into<String>,
        frame: u64,
        selected_lanes: Option<&[String]>,
    ) -> Result<AutomationSnapshot, SnapshotPunchError> {
        let id = snapshot_id.into();
        validate_identifier("snapshot_id", &id)?;
        let title = label.into();
        validate_identifier("label", &title)?;
        let mut entries = Vec::new();
        match selected_lanes {
            Some(ids) => {
                for lane_id in ids {
                    let Some(lane) = self.lanes.get(lane_id) else {
                        return Err(SnapshotPunchError::LaneNotFound {
                            lane_id: lane_id.clone(),
                        });
                    };
                    entries.push(SnapshotEntry::new(
                        lane.lane_id.clone(),
                        lane.target,
                        lane.evaluate_at(frame),
                        true,
                    )?);
                }
            }
            None => {
                for lane in self.lanes.values() {
                    entries.push(SnapshotEntry::new(
                        lane.lane_id.clone(),
                        lane.target,
                        lane.evaluate_at(frame),
                        true,
                    )?);
                }
            }
        }
        let snapshot = AutomationSnapshot::new(id, title, frame, entries)?;
        self.register_snapshot(snapshot.clone())?;
        Ok(snapshot)
    }

    pub fn begin_preview(
        &mut self,
        snapshot_id: &str,
        range: PunchRange,
    ) -> Result<(), SnapshotPunchError> {
        if !self.snapshots.contains_key(snapshot_id) {
            return Err(SnapshotPunchError::SnapshotNotFound {
                snapshot_id: snapshot_id.to_owned(),
            });
        }
        self.active_snapshot_id = Some(snapshot_id.to_owned());
        self.active_range = Some(range);
        self.state = PunchState::Previewing;
        Ok(())
    }

    pub fn arm_punch(&mut self) -> Result<(), SnapshotPunchError> {
        if self.state != PunchState::Previewing {
            return Err(SnapshotPunchError::InvalidStateTransition {
                from: self.state.label(),
                to: PunchState::Armed.label(),
            });
        }
        self.state = PunchState::Armed;
        Ok(())
    }

    pub fn cancel_preview(&mut self) -> Result<(), SnapshotPunchError> {
        match self.state {
            PunchState::Previewing | PunchState::Armed => {
                self.active_snapshot_id = None;
                self.active_range = None;
                self.state = PunchState::Idle;
                Ok(())
            }
            _ => Err(SnapshotPunchError::InvalidStateTransition {
                from: self.state.label(),
                to: PunchState::Idle.label(),
            }),
        }
    }

    pub fn evaluate_preview(&self, lane_id: &str, frame: u64) -> Result<f64, SnapshotPunchError> {
        let Some(lane) = self.lanes.get(lane_id) else {
            return Err(SnapshotPunchError::LaneNotFound {
                lane_id: lane_id.to_owned(),
            });
        };
        let original = lane.evaluate_at(frame);
        let (Some(snapshot_id), Some(range)) = (&self.active_snapshot_id, self.active_range) else {
            return Ok(original);
        };
        let Some(snapshot) = self.snapshots.get(snapshot_id) else {
            return Ok(original);
        };
        let Some(entry) = snapshot.entries.get(lane_id) else {
            return Ok(original);
        };
        if !entry.enabled {
            return Ok(original);
        }
        let weight = range.weight_at(frame);
        Ok(sanitize_norm(
            original + (entry.captured_value - original) * weight,
        ))
    }

    pub fn commit_punch(&mut self) -> Result<PunchCommitRecord, SnapshotPunchError> {
        if self.state != PunchState::Previewing && self.state != PunchState::Armed {
            return Err(SnapshotPunchError::NoActiveSession);
        }
        if self.history.len() >= MAX_HISTORY_RECORDS {
            return Err(SnapshotPunchError::CapacityExceeded {
                kind: "提交历史",
                limit: MAX_HISTORY_RECORDS,
            });
        }
        let Some(snapshot_id) = self.active_snapshot_id.clone() else {
            return Err(SnapshotPunchError::NoActiveSession);
        };
        let Some(range) = self.active_range else {
            return Err(SnapshotPunchError::NoActiveSession);
        };
        let Some(snapshot) = self.snapshots.get(&snapshot_id).cloned() else {
            return Err(SnapshotPunchError::SnapshotNotFound { snapshot_id });
        };

        let mut items = BTreeMap::new();
        for (lane_id, entry) in &snapshot.entries {
            if !entry.enabled {
                continue;
            }
            let Some(lane) = self.lanes.get(lane_id) else {
                continue;
            };
            let before_points = lane.points.clone();
            let after_points = build_punched_points(lane, entry.captured_value, range)?;
            let delta_peak = compute_delta_peak(lane, &after_points, range);
            let next_lane = EnvelopeLane::new(lane.lane_id.clone(), lane.target, after_points)?;
            let committed_points = next_lane.points.clone();
            self.lanes.insert(lane_id.clone(), next_lane);
            items.insert(
                lane_id.clone(),
                PunchPlanItem {
                    lane_id: lane_id.clone(),
                    before_points,
                    after_points: committed_points,
                    touched_frame_count: range.span_frames(),
                    delta_peak,
                },
            );
        }

        let commit_id = self.next_commit_id;
        self.next_commit_id = self.next_commit_id.saturating_add(1);
        let checksum = compute_commit_checksum(commit_id, &snapshot_id, range, &items);
        let record = PunchCommitRecord {
            commit_id,
            snapshot_id,
            range,
            items,
            checksum,
        };
        self.history.push(record.clone());
        self.active_snapshot_id = None;
        self.active_range = None;
        self.state = PunchState::Committed;
        Ok(record)
    }

    pub fn rollback_last(&mut self) -> Result<PunchCommitRecord, SnapshotPunchError> {
        let Some(record) = self.history.pop() else {
            return Err(SnapshotPunchError::NoActiveSession);
        };
        for (lane_id, item) in &record.items {
            if let Some(lane) = self.lanes.get(lane_id) {
                let restored = EnvelopeLane::new(
                    lane.lane_id.clone(),
                    lane.target,
                    item.before_points.clone(),
                )?;
                self.lanes.insert(lane_id.clone(), restored);
            }
        }
        self.state = PunchState::RolledBack;
        Ok(record)
    }
}

fn build_punched_points(
    lane: &EnvelopeLane,
    target_value: f64,
    range: PunchRange,
) -> Result<Vec<EnvelopePoint>, SnapshotPunchError> {
    let mut point_map = BTreeMap::new();
    for point in &lane.points {
        let keep = match range.rebound_mode {
            ReboundMode::HoldAfterPunch => point.frame < range.start_frame,
            ReboundMode::ReturnToOriginal | ReboundMode::BlendReturn => {
                point.frame < range.start_frame || point.frame > range.end_frame
            }
        };
        if keep {
            point_map.insert(point.frame, sanitize_norm(point.value));
        }
    }

    let start_original = lane.evaluate_at(range.start_frame);
    let end_original = lane.evaluate_at(range.end_frame);
    point_map.insert(range.start_frame, start_original);

    if range.pre_ramp_frames > 0 {
        let hold_start = range.start_frame.saturating_add(range.pre_ramp_frames);
        point_map.insert(hold_start, sanitize_norm(target_value));
    } else {
        let snap_frame = range.start_frame.saturating_add(1).min(range.end_frame);
        point_map.insert(snap_frame, sanitize_norm(target_value));
    }

    match range.rebound_mode {
        ReboundMode::HoldAfterPunch => {
            point_map.insert(range.end_frame, sanitize_norm(target_value));
        }
        ReboundMode::ReturnToOriginal | ReboundMode::BlendReturn => {
            if range.post_ramp_frames > 0 {
                let hold_end = range.end_frame.saturating_sub(range.post_ramp_frames);
                point_map.insert(hold_end, sanitize_norm(target_value));
            } else {
                let pre_end = range.end_frame.saturating_sub(1).max(range.start_frame);
                point_map.insert(pre_end, sanitize_norm(target_value));
            }
            point_map.insert(range.end_frame, end_original);
        }
    }

    if point_map.len() > MAX_POINTS_PER_LANE {
        return Err(SnapshotPunchError::CapacityExceeded {
            kind: "包络点",
            limit: MAX_POINTS_PER_LANE,
        });
    }

    let mut out = Vec::with_capacity(point_map.len());
    for (frame, value) in point_map {
        out.push(EnvelopePoint::new(frame, value)?);
    }
    Ok(out)
}

fn compute_delta_peak(
    lane: &EnvelopeLane,
    after_points: &[EnvelopePoint],
    range: PunchRange,
) -> f64 {
    let mut peak = 0.0_f64;
    for point in after_points {
        if point.frame >= range.start_frame && point.frame <= range.end_frame {
            let delta = (point.value - lane.evaluate_at(point.frame)).abs();
            if delta > peak {
                peak = delta;
            }
        }
    }
    if peak < EPSILON { 0.0 } else { peak }
}

fn compute_commit_checksum(
    commit_id: u64,
    snapshot_id: &str,
    range: PunchRange,
    items: &BTreeMap<String, PunchPlanItem>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv_update_u64(hash, commit_id);
    hash = fnv_update_bytes(hash, snapshot_id.as_bytes());
    hash = fnv_update_u64(hash, range.start_frame);
    hash = fnv_update_u64(hash, range.end_frame);
    hash = fnv_update_u64(hash, range.pre_ramp_frames);
    hash = fnv_update_u64(hash, range.post_ramp_frames);
    for (lane_id, item) in items {
        hash = fnv_update_bytes(hash, lane_id.as_bytes());
        hash = fnv_update_u64(hash, item.after_points.len() as u64);
        for point in &item.after_points {
            hash = fnv_update_u64(hash, point.frame);
            hash = fnv_update_u64(hash, point.value.to_bits());
        }
    }
    hash
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

fn validate_identifier(field: &'static str, value: &str) -> Result<(), SnapshotPunchError> {
    if value.trim().is_empty() {
        return Err(SnapshotPunchError::EmptyIdentifier { field });
    }
    Ok(())
}

fn validate_norm_value(field: &'static str, value: f64) -> Result<(), SnapshotPunchError> {
    if !value.is_finite() {
        return Err(SnapshotPunchError::NonFiniteValue { field });
    }
    if !(0.0..=1.0).contains(&value) {
        return Err(SnapshotPunchError::ValueOutOfRange {
            field,
            value,
            min: 0.0,
            max: 1.0,
        });
    }
    Ok(())
}

fn sanitize_norm(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
