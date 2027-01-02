use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CurveKind {
    Linear,
    Hold,
    Exponential,
    Logarithmic,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WriteToTarget {
    Selection {
        start_tick: u64,
        end_tick: u64,
    },
    ToEnd {
        start_tick: u64,
        session_end_tick: u64,
    },
    FromStartToPlayhead {
        end_tick: u64,
    },
}

impl WriteToTarget {
    pub fn resolved_range(self) -> Result<(u64, u64), WriteToEndError> {
        match self {
            Self::Selection {
                start_tick,
                end_tick,
            } => {
                if start_tick >= end_tick {
                    return Err(WriteToEndError::InvalidRange(format!(
                        "选区范围无效：起始刻 {start_tick} 必须小于结束刻 {end_tick}"
                    )));
                }
                Ok((start_tick, end_tick))
            }
            Self::ToEnd {
                start_tick,
                session_end_tick,
            } => {
                if start_tick >= session_end_tick {
                    return Err(WriteToEndError::InvalidRange(format!(
                        "写入至结尾范围无效：起始刻 {start_tick} 必须小于工程结束刻 {session_end_tick}"
                    )));
                }
                Ok((start_tick, session_end_tick))
            }
            Self::FromStartToPlayhead { end_tick } => {
                if end_tick == 0 {
                    return Err(WriteToEndError::InvalidRange(
                        "从头写入至播放头范围无效：结束刻必须大于 0".to_string(),
                    ));
                }
                Ok((0, end_tick))
            }
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Selection { .. } => "写入至选区",
            Self::ToEnd { .. } => "写入至工程结尾",
            Self::FromStartToPlayhead { .. } => "从起点写入至播放头",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PunchBoundaryPolicy {
    pub guard_offset_ticks: u64,
    pub preserve_outside_curve: bool,
    pub insert_pre_anchor: bool,
    pub insert_post_anchor: bool,
    pub snap_to_existing_tolerance_ticks: u64,
    pub min_normalized_value: f64,
    pub max_normalized_value: f64,
    pub max_snapshot_history: usize,
    pub max_audit_entries: usize,
    pub require_preview_active: bool,
}

impl Default for PunchBoundaryPolicy {
    fn default() -> Self {
        Self {
            guard_offset_ticks: 1,
            preserve_outside_curve: true,
            insert_pre_anchor: true,
            insert_post_anchor: true,
            snap_to_existing_tolerance_ticks: 0,
            min_normalized_value: 0.0,
            max_normalized_value: 1.0,
            max_snapshot_history: 32,
            max_audit_entries: 128,
            require_preview_active: true,
        }
    }
}

impl PunchBoundaryPolicy {
    pub fn validate(&self) -> Result<(), WriteToEndError> {
        if !self.min_normalized_value.is_finite() || !self.max_normalized_value.is_finite() {
            return Err(WriteToEndError::InvalidPolicy(
                "边界保护策略的参数取值范围必须为有限浮点数".to_string(),
            ));
        }
        if self.min_normalized_value >= self.max_normalized_value {
            return Err(WriteToEndError::InvalidPolicy(
                "边界保护策略的最小值必须严格小于最大值".to_string(),
            ));
        }
        if self.max_snapshot_history == 0 {
            return Err(WriteToEndError::InvalidPolicy(
                "快照历史容量上限必须至少为 1".to_string(),
            ));
        }
        if self.max_audit_entries == 0 {
            return Err(WriteToEndError::InvalidPolicy(
                "审计日志容量上限必须至少为 1".to_string(),
            ));
        }
        Ok(())
    }

    pub fn validate_value(&self, value: f64) -> Result<(), WriteToEndError> {
        if !value.is_finite() {
            return Err(WriteToEndError::InvalidValue(
                "自动化参数值必须为有限浮点数".to_string(),
            ));
        }
        if value < self.min_normalized_value || value > self.max_normalized_value {
            return Err(WriteToEndError::InvalidValue(format!(
                "自动化参数值 {value} 超出允许范围 [{}, {}]",
                self.min_normalized_value, self.max_normalized_value
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AutomationPoint {
    pub tick: u64,
    pub value: f64,
    pub curve: CurveKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    pub lane_id: String,
    pub parameter_name: String,
    pub default_value: f64,
    pub points: BTreeMap<u64, AutomationPoint>,
    pub locked: bool,
}

impl AutomationLane {
    pub fn sample_at(&self, tick: u64) -> f64 {
        let Some((_, first)) = self.points.first_key_value() else {
            return self.default_value;
        };
        if tick <= first.tick {
            return first.value;
        }
        let Some((_, last)) = self.points.last_key_value() else {
            return self.default_value;
        };
        if tick >= last.tick {
            return last.value;
        }
        if let Some(exact) = self.points.get(&tick) {
            return exact.value;
        }
        let prev = self.points.range(..tick).next_back().map(|(_, p)| *p);
        let next = self.points.range(tick..).next().map(|(_, p)| *p);
        match (prev, next) {
            (Some(p0), Some(p1)) => {
                if p0.curve == CurveKind::Hold || p1.tick <= p0.tick {
                    return p0.value;
                }
                let ratio = (tick - p0.tick) as f64 / (p1.tick - p0.tick) as f64;
                p0.value + (p1.value - p0.value) * ratio
            }
            (Some(p0), None) => p0.value,
            (None, Some(p1)) => p1.value,
            (None, None) => self.default_value,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PreviewSession {
    pub active: bool,
    pub target: WriteToTarget,
    pub started_at_tick: u64,
    pub captured_values: BTreeMap<String, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WritePunchSnapshot {
    pub snapshot_id: u64,
    pub label: String,
    pub target: WriteToTarget,
    pub created_at_tick: u64,
    pub lanes: BTreeMap<String, BTreeMap<u64, AutomationPoint>>,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BoundaryGuardRecord {
    pub lane_id: String,
    pub target: WriteToTarget,
    pub pre_anchor_tick: Option<u64>,
    pub pre_anchor_value: Option<f64>,
    pub punch_start_tick: u64,
    pub punch_end_tick: u64,
    pub punch_value: f64,
    pub post_anchor_tick: Option<u64>,
    pub post_anchor_value: Option<f64>,
    pub removed_point_count: usize,
    pub inserted_point_count: usize,
    pub preserved_outside_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WriteToEndReport {
    pub snapshot_id: u64,
    pub records: Vec<BoundaryGuardRecord>,
    pub total_removed: usize,
    pub total_inserted: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RollbackReport {
    pub snapshot_id: u64,
    pub restored_lane_count: usize,
    pub restored_point_count: usize,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteToEndError {
    InvalidPolicy(String),
    InvalidIdentifier(String),
    InvalidValue(String),
    InvalidRange(String),
    DuplicateLane(String),
    LaneNotFound(String),
    LaneLocked(String),
    PreviewAlreadyActive,
    PreviewNotActive,
    EmptyPreviewCapture,
    SnapshotNotFound(u64),
    SnapshotIntegrityMismatch(u64),
}

impl fmt::Display for WriteToEndError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "策略配置无效：{msg}"),
            Self::InvalidIdentifier(msg) => write!(f, "标识符无效：{msg}"),
            Self::InvalidValue(msg) => write!(f, "参数值无效：{msg}"),
            Self::InvalidRange(msg) => write!(f, "时间范围无效：{msg}"),
            Self::DuplicateLane(id) => write!(f, "自动化通道已存在：{id}"),
            Self::LaneNotFound(id) => write!(f, "未找到自动化通道：{id}"),
            Self::LaneLocked(id) => write!(f, "自动化通道已锁定，禁止写入：{id}"),
            Self::PreviewAlreadyActive => write!(f, "预览写入会话已处于激活状态"),
            Self::PreviewNotActive => write!(f, "当前没有激活的预览写入会话"),
            Self::EmptyPreviewCapture => write!(f, "预览写入会话未捕获任何目标通道参数"),
            Self::SnapshotNotFound(id) => write!(f, "未找到指定的回退快照：#{id}"),
            Self::SnapshotIntegrityMismatch(id) => {
                write!(f, "回退快照校验失败，指纹不一致：#{id}")
            }
        }
    }
}

impl Error for WriteToEndError {}

pub struct AutomationWriteToEndEngine {
    policy: PunchBoundaryPolicy,
    lanes: BTreeMap<String, AutomationLane>,
    preview: Option<PreviewSession>,
    snapshots: BTreeMap<u64, WritePunchSnapshot>,
    audit_log: Vec<String>,
    next_snapshot_id: u64,
}

impl AutomationWriteToEndEngine {
    pub fn new(policy: PunchBoundaryPolicy) -> Result<Self, WriteToEndError> {
        policy.validate()?;
        Ok(Self {
            policy,
            lanes: BTreeMap::new(),
            preview: None,
            snapshots: BTreeMap::new(),
            audit_log: Vec::new(),
            next_snapshot_id: 1,
        })
    }

    pub fn policy(&self) -> &PunchBoundaryPolicy {
        &self.policy
    }

    pub fn lane(&self, lane_id: &str) -> Option<&AutomationLane> {
        self.lanes.get(lane_id)
    }

    pub fn preview(&self) -> Option<&PreviewSession> {
        self.preview.as_ref()
    }

    pub fn snapshot(&self, snapshot_id: u64) -> Option<&WritePunchSnapshot> {
        self.snapshots.get(&snapshot_id)
    }

    pub fn latest_snapshot_id(&self) -> Option<u64> {
        self.snapshots.last_key_value().map(|(id, _)| *id)
    }

    pub fn snapshot_count(&self) -> usize {
        self.snapshots.len()
    }

    pub fn audit_log(&self) -> &[String] {
        &self.audit_log
    }

    pub fn register_lane(
        &mut self,
        lane_id: &str,
        parameter_name: &str,
        default_value: f64,
    ) -> Result<(), WriteToEndError> {
        if lane_id.trim().is_empty() {
            return Err(WriteToEndError::InvalidIdentifier(
                "通道编号不能为空".to_string(),
            ));
        }
        if parameter_name.trim().is_empty() {
            return Err(WriteToEndError::InvalidIdentifier(
                "参数名称不能为空".to_string(),
            ));
        }
        self.policy.validate_value(default_value)?;
        if self.lanes.contains_key(lane_id) {
            return Err(WriteToEndError::DuplicateLane(lane_id.to_string()));
        }
        self.lanes.insert(
            lane_id.to_string(),
            AutomationLane {
                lane_id: lane_id.to_string(),
                parameter_name: parameter_name.to_string(),
                default_value,
                points: BTreeMap::new(),
                locked: false,
            },
        );
        self.push_audit(format!("注册自动化通道：{lane_id}（{parameter_name}）"));
        Ok(())
    }

    pub fn set_lane_locked(&mut self, lane_id: &str, locked: bool) -> Result<(), WriteToEndError> {
        let Some(lane) = self.lanes.get_mut(lane_id) else {
            return Err(WriteToEndError::LaneNotFound(lane_id.to_string()));
        };
        lane.locked = locked;
        let state = if locked { "已锁定" } else { "已解锁" };
        self.push_audit(format!("通道 {lane_id} 状态变更：{state}"));
        Ok(())
    }

    pub fn insert_point(
        &mut self,
        lane_id: &str,
        tick: u64,
        value: f64,
        curve: CurveKind,
    ) -> Result<(), WriteToEndError> {
        self.policy.validate_value(value)?;
        let Some(lane) = self.lanes.get_mut(lane_id) else {
            return Err(WriteToEndError::LaneNotFound(lane_id.to_string()));
        };
        if lane.locked {
            return Err(WriteToEndError::LaneLocked(lane_id.to_string()));
        }
        lane.points
            .insert(tick, AutomationPoint { tick, value, curve });
        Ok(())
    }

    pub fn begin_preview(
        &mut self,
        target: WriteToTarget,
        started_at_tick: u64,
    ) -> Result<(), WriteToEndError> {
        if self.preview.is_some() {
            return Err(WriteToEndError::PreviewAlreadyActive);
        }
        let (start_tick, end_tick) = target.resolved_range()?;
        self.preview = Some(PreviewSession {
            active: true,
            target,
            started_at_tick,
            captured_values: BTreeMap::new(),
        });
        self.push_audit(format!(
            "开始预览写入：{} [{start_tick}, {end_tick}]",
            target.label()
        ));
        Ok(())
    }

    pub fn set_preview_value(&mut self, lane_id: &str, value: f64) -> Result<(), WriteToEndError> {
        self.policy.validate_value(value)?;
        let Some(lane) = self.lanes.get(lane_id) else {
            return Err(WriteToEndError::LaneNotFound(lane_id.to_string()));
        };
        if lane.locked {
            return Err(WriteToEndError::LaneLocked(lane_id.to_string()));
        }
        let Some(session) = self.preview.as_mut() else {
            return Err(WriteToEndError::PreviewNotActive);
        };
        session.captured_values.insert(lane_id.to_string(), value);
        Ok(())
    }

    pub fn cancel_preview(&mut self) -> Result<(), WriteToEndError> {
        if self.preview.take().is_none() {
            return Err(WriteToEndError::PreviewNotActive);
        }
        self.push_audit("已取消预览写入会话".to_string());
        Ok(())
    }

    pub fn commit_preview_write(
        &mut self,
        label: &str,
        committed_at_tick: u64,
    ) -> Result<WriteToEndReport, WriteToEndError> {
        let Some(session) = self.preview.clone() else {
            return Err(WriteToEndError::PreviewNotActive);
        };
        if self.policy.require_preview_active && !session.active {
            return Err(WriteToEndError::PreviewNotActive);
        }
        if session.captured_values.is_empty() {
            return Err(WriteToEndError::EmptyPreviewCapture);
        }
        let (start_tick, end_tick) = session.target.resolved_range()?;

        for lane_id in session.captured_values.keys() {
            let Some(lane) = self.lanes.get(lane_id) else {
                return Err(WriteToEndError::LaneNotFound(lane_id.clone()));
            };
            if lane.locked {
                return Err(WriteToEndError::LaneLocked(lane_id.clone()));
            }
        }

        let snapshot_lanes: BTreeMap<String, BTreeMap<u64, AutomationPoint>> = session
            .captured_values
            .keys()
            .filter_map(|id| self.lanes.get(id).map(|l| (id.clone(), l.points.clone())))
            .collect();
        let snapshot_fp = compute_lanes_map_fingerprint(&snapshot_lanes);
        let snapshot_id = self.next_snapshot_id;
        self.next_snapshot_id = self.next_snapshot_id.saturating_add(1);

        let snapshot = WritePunchSnapshot {
            snapshot_id,
            label: if label.trim().is_empty() {
                session.target.label().to_string()
            } else {
                label.to_string()
            },
            target: session.target,
            created_at_tick: committed_at_tick,
            lanes: snapshot_lanes,
            fingerprint: snapshot_fp,
        };
        self.store_snapshot(snapshot);

        let mut records = Vec::new();
        let mut total_removed = 0usize;
        let mut total_inserted = 0usize;

        for (lane_id, punch_value) in &session.captured_values {
            let Some(lane) = self.lanes.get_mut(lane_id) else {
                return Err(WriteToEndError::LaneNotFound(lane_id.clone()));
            };
            let record = apply_boundary_punch(
                lane,
                session.target,
                start_tick,
                end_tick,
                *punch_value,
                &self.policy,
            );
            total_removed = total_removed.saturating_add(record.removed_point_count);
            total_inserted = total_inserted.saturating_add(record.inserted_point_count);
            records.push(record);
        }

        self.preview = None;
        let fingerprint = self.canonical_fingerprint();
        self.push_audit(format!(
            "提交预览写入：快照 #{snapshot_id}，范围 [{start_tick}, {end_tick}]，移除 {total_removed} 点，写入 {total_inserted} 点"
        ));

        Ok(WriteToEndReport {
            snapshot_id,
            records,
            total_removed,
            total_inserted,
            fingerprint,
        })
    }

    pub fn rollback_to_snapshot(
        &mut self,
        snapshot_id: u64,
    ) -> Result<RollbackReport, WriteToEndError> {
        let Some(snapshot) = self.snapshots.get(&snapshot_id).cloned() else {
            return Err(WriteToEndError::SnapshotNotFound(snapshot_id));
        };
        let computed = compute_lanes_map_fingerprint(&snapshot.lanes);
        if computed != snapshot.fingerprint {
            return Err(WriteToEndError::SnapshotIntegrityMismatch(snapshot_id));
        }

        for lane_id in snapshot.lanes.keys() {
            let Some(lane) = self.lanes.get(lane_id) else {
                return Err(WriteToEndError::LaneNotFound(lane_id.clone()));
            };
            if lane.locked {
                return Err(WriteToEndError::LaneLocked(lane_id.clone()));
            }
        }

        let mut restored_point_count = 0usize;
        for (lane_id, points) in snapshot.lanes {
            if let Some(lane) = self.lanes.get_mut(&lane_id) {
                restored_point_count = restored_point_count.saturating_add(points.len());
                lane.points = points;
            }
        }

        self.preview = None;
        let fingerprint = self.canonical_fingerprint();
        let restored_lane_count = self
            .snapshots
            .get(&snapshot_id)
            .map(|s| s.lanes.len())
            .unwrap_or(0);
        self.push_audit(format!(
            "已回退至快照 #{snapshot_id}，恢复 {restored_lane_count} 条通道共 {restored_point_count} 点"
        ));

        Ok(RollbackReport {
            snapshot_id,
            restored_lane_count,
            restored_point_count,
            fingerprint,
        })
    }

    pub fn verify_outside_unchanged(
        &self,
        snapshot_id: u64,
        guard_offset_ticks: u64,
    ) -> Result<bool, WriteToEndError> {
        let Some(snapshot) = self.snapshots.get(&snapshot_id) else {
            return Err(WriteToEndError::SnapshotNotFound(snapshot_id));
        };
        let (start_tick, end_tick) = snapshot.target.resolved_range()?;
        let protected_start = start_tick.saturating_sub(guard_offset_ticks);
        let protected_end = end_tick.saturating_add(guard_offset_ticks);

        for (lane_id, old_points) in &snapshot.lanes {
            let Some(current_lane) = self.lanes.get(lane_id) else {
                return Err(WriteToEndError::LaneNotFound(lane_id.clone()));
            };
            for (tick, old_point) in old_points {
                if *tick < protected_start || *tick > protected_end {
                    match current_lane.points.get(tick) {
                        Some(cur_point) if cur_point == old_point => {}
                        _ => return Ok(false),
                    }
                }
            }
            for (tick, cur_point) in &current_lane.points {
                if *tick < protected_start || *tick > protected_end {
                    match old_points.get(tick) {
                        Some(old_point) if old_point == cur_point => {}
                        _ => return Ok(false),
                    }
                }
            }
        }
        Ok(true)
    }

    pub fn canonical_fingerprint(&self) -> u64 {
        let mut hash = 0xcbf29ce484222325u64;
        for (lane_id, lane) in &self.lanes {
            hash = fnv1a_bytes(hash, lane_id.as_bytes());
            hash = fnv1a_bytes(hash, &[u8::from(lane.locked)]);
            hash = fnv1a_u64(hash, lane.default_value.to_bits());
            for (tick, point) in &lane.points {
                hash = fnv1a_u64(hash, *tick);
                hash = fnv1a_u64(hash, point.value.to_bits());
                hash = fnv1a_bytes(hash, &[curve_tag(point.curve)]);
            }
        }
        hash
    }

    fn store_snapshot(&mut self, snapshot: WritePunchSnapshot) {
        self.snapshots.insert(snapshot.snapshot_id, snapshot);
        while self.snapshots.len() > self.policy.max_snapshot_history {
            if let Some((oldest_id, _)) = self.snapshots.first_key_value() {
                let oldest = *oldest_id;
                self.snapshots.remove(&oldest);
            } else {
                break;
            }
        }
    }

    fn push_audit(&mut self, entry: String) {
        self.audit_log.push(entry);
        if self.audit_log.len() > self.policy.max_audit_entries {
            let drain_count = self.audit_log.len() - self.policy.max_audit_entries;
            self.audit_log.drain(0..drain_count);
        }
    }
}

fn apply_boundary_punch(
    lane: &mut AutomationLane,
    target: WriteToTarget,
    start_tick: u64,
    end_tick: u64,
    punch_value: f64,
    policy: &PunchBoundaryPolicy,
) -> BoundaryGuardRecord {
    let pre_anchor_tick =
        if policy.preserve_outside_curve && policy.insert_pre_anchor && start_tick > 0 {
            Some(start_tick.saturating_sub(policy.guard_offset_ticks))
        } else {
            None
        };
    let post_anchor_tick = match target {
        WriteToTarget::ToEnd { .. } => {
            if policy.preserve_outside_curve && policy.insert_post_anchor {
                lane.points
                    .range(end_tick..)
                    .next()
                    .map(|_| end_tick.saturating_add(policy.guard_offset_ticks))
            } else {
                None
            }
        }
        WriteToTarget::Selection { .. } | WriteToTarget::FromStartToPlayhead { .. } => {
            if policy.preserve_outside_curve && policy.insert_post_anchor {
                Some(end_tick.saturating_add(policy.guard_offset_ticks))
            } else {
                None
            }
        }
    };

    let pre_anchor_value = pre_anchor_tick.map(|t| lane.sample_at(t));
    let post_anchor_value = post_anchor_tick.map(|t| lane.sample_at(t));

    let clear_start = start_tick.saturating_sub(policy.snap_to_existing_tolerance_ticks);
    let clear_end = end_tick.saturating_add(policy.snap_to_existing_tolerance_ticks);

    let to_remove: Vec<u64> = lane
        .points
        .range(clear_start..=clear_end)
        .map(|(t, _)| *t)
        .filter(|t| Some(*t) != pre_anchor_tick && Some(*t) != post_anchor_tick)
        .collect();
    let removed_point_count = to_remove.len();
    for tick in to_remove {
        lane.points.remove(&tick);
    }

    let preserved_outside_count = lane
        .points
        .keys()
        .filter(|t| {
            let outside_left = pre_anchor_tick.map(|p| **t < p).unwrap_or(**t < start_tick);
            let outside_right = post_anchor_tick.map(|p| **t > p).unwrap_or(**t > end_tick);
            outside_left || outside_right
        })
        .count();

    let mut inserted_point_count = 0usize;
    if let (Some(t), Some(v)) = (pre_anchor_tick, pre_anchor_value) {
        lane.points.insert(
            t,
            AutomationPoint {
                tick: t,
                value: v,
                curve: CurveKind::Hold,
            },
        );
        inserted_point_count = inserted_point_count.saturating_add(1);
    }

    lane.points.insert(
        start_tick,
        AutomationPoint {
            tick: start_tick,
            value: punch_value,
            curve: CurveKind::Hold,
        },
    );
    inserted_point_count = inserted_point_count.saturating_add(1);

    lane.points.insert(
        end_tick,
        AutomationPoint {
            tick: end_tick,
            value: punch_value,
            curve: CurveKind::Hold,
        },
    );
    inserted_point_count = inserted_point_count.saturating_add(1);

    if let (Some(t), Some(v)) = (post_anchor_tick, post_anchor_value) {
        lane.points.insert(
            t,
            AutomationPoint {
                tick: t,
                value: v,
                curve: CurveKind::Linear,
            },
        );
        inserted_point_count = inserted_point_count.saturating_add(1);
    }

    BoundaryGuardRecord {
        lane_id: lane.lane_id.clone(),
        target,
        pre_anchor_tick,
        pre_anchor_value,
        punch_start_tick: start_tick,
        punch_end_tick: end_tick,
        punch_value,
        post_anchor_tick,
        post_anchor_value,
        removed_point_count,
        inserted_point_count,
        preserved_outside_count,
    }
}

fn compute_lanes_map_fingerprint(lanes: &BTreeMap<String, BTreeMap<u64, AutomationPoint>>) -> u64 {
    let mut hash = 0xcbf29ce484222325u64;
    for (lane_id, points) in lanes {
        hash = fnv1a_bytes(hash, lane_id.as_bytes());
        hash = fnv1a_u64(hash, points.len() as u64);
        for (tick, point) in points {
            hash = fnv1a_u64(hash, *tick);
            hash = fnv1a_u64(hash, point.value.to_bits());
            hash = fnv1a_bytes(hash, &[curve_tag(point.curve)]);
        }
    }
    hash
}

fn curve_tag(curve: CurveKind) -> u8 {
    match curve {
        CurveKind::Linear => 1,
        CurveKind::Hold => 2,
        CurveKind::Exponential => 3,
        CurveKind::Logarithmic => 4,
        CurveKind::SCurve => 5,
    }
}

fn fnv1a_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x00000100000001b3);
    }
    hash
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

#[cfg(test)]
mod tests;
