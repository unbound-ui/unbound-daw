use core::cmp::Ordering;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[cfg(test)]
mod tests;

const DEFAULT_PPQ_TICKS: u64 = 960;
const MAX_TIMELINE_TICKS: u64 = 1_000_000_000_000;
const DEFAULT_MAX_POINTS_PER_LANE: usize = 65_536;
const DEFAULT_MAX_UNDO_DEPTH: usize = 256;
const DEFAULT_COLLINEAR_EPSILON: f64 = 1e-6;
const DEFAULT_CROSSTALK_TOLERANCE: f64 = 1e-6;
const DEFAULT_GUARD_OFFSET_TICKS: u64 = 1;
const MIN_BEZIER_TENSION_BP: i16 = -10_000;
const MAX_BEZIER_TENSION_BP: i16 = 10_000;
const FNV_OFFSET_BASIS_64: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME_64: u64 = 0x0000_0100_0000_01b3;

pub fn default_ppq_ticks() -> u64 {
    DEFAULT_PPQ_TICKS
}

pub fn max_timeline_ticks() -> u64 {
    MAX_TIMELINE_TICKS
}

pub fn default_max_points_per_lane() -> usize {
    DEFAULT_MAX_POINTS_PER_LANE
}

pub fn default_max_undo_depth() -> usize {
    DEFAULT_MAX_UNDO_DEPTH
}

pub fn default_collinear_epsilon() -> f64 {
    DEFAULT_COLLINEAR_EPSILON
}

pub fn default_crosstalk_tolerance() -> f64 {
    DEFAULT_CROSSTALK_TOLERANCE
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowEditError {
    InvalidTickRange {
        start: u64,
        end: u64,
    },
    TickOutOfBounds {
        tick: u64,
        max_tick: u64,
    },
    TickShiftOverflow {
        origin: u64,
        delta: i64,
    },
    NonFiniteValue {
        lane_id: u64,
    },
    ValueOutOfRange {
        lane_id: u64,
        value_milli: i64,
        min_milli: i64,
        max_milli: i64,
    },
    InvalidValueBounds {
        lane_id: u64,
    },
    LaneNotFound {
        lane_id: u64,
    },
    DuplicateLaneId {
        lane_id: u64,
    },
    LaneLocked {
        lane_id: u64,
    },
    DestinationConflict {
        lane_id: u64,
        conflict_count: usize,
        start: u64,
        end: u64,
    },
    InvalidConfig {
        reason: String,
    },
    PointCapacityExceeded {
        lane_id: u64,
        current: usize,
        limit: usize,
    },
    EmptyUndoStack,
    EmptyRedoStack,
    SnapshotConsistencyMismatch {
        lane_id: u64,
        target_hash: u64,
        actual_hash: u64,
    },
    InvalidSplitTick {
        split_tick: u64,
        start: u64,
        end: u64,
    },
    InvalidRepeatCount {
        repeat_count: u32,
    },
    InvalidTrimBounds {
        original_start: u64,
        original_end: u64,
        requested: u64,
    },
    InvalidCrossfadeParams {
        fade_in: u64,
        fade_out: u64,
        steps: u32,
    },
    InvalidCurveTension {
        tension_bp: i16,
    },
    DuplicatePointId {
        lane_id: u64,
        point_id: u64,
    },
    CrosstalkViolation {
        lane_id: u64,
        max_deviation_micro: u64,
        tolerance_micro: u64,
    },
    InvalidCompRange {
        clip_id: u64,
        start: u64,
        end: u64,
    },
    BatchEmpty,
}

impl fmt::Display for FollowEditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTickRange { start, end } => {
                write!(f, "无效时间区间：起点 {start} 必须严格小于终点 {end}")
            }
            Self::TickOutOfBounds { tick, max_tick } => {
                write!(f, "时间刻 {tick} 超出允许上限 {max_tick}")
            }
            Self::TickShiftOverflow { origin, delta } => {
                write!(f, "时间刻偏移溢出：起点 {origin} 叠加偏移 {delta} 非法")
            }
            Self::NonFiniteValue { lane_id } => {
                write!(f, "自动化轨道 {lane_id} 存在非有限数值")
            }
            Self::ValueOutOfRange {
                lane_id,
                value_milli,
                min_milli,
                max_milli,
            } => write!(
                f,
                "自动化轨道 {lane_id} 数值（千分比 {value_milli}）超出范围 [{min_milli}, {max_milli}]"
            ),
            Self::InvalidValueBounds { lane_id } => {
                write!(f, "自动化轨道 {lane_id} 的上下界配置无效")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到编号为 {lane_id} 的自动化轨道")
            }
            Self::DuplicateLaneId { lane_id } => {
                write!(f, "自动化轨道编号 {lane_id} 已存在，禁止重复注册")
            }
            Self::LaneLocked { lane_id } => {
                write!(f, "自动化轨道 {lane_id} 处于锁定状态，禁止跟随编辑写入")
            }
            Self::DestinationConflict {
                lane_id,
                conflict_count,
                start,
                end,
            } => write!(
                f,
                "自动化轨道 {lane_id} 在目标区间 [{start}, {end}] 存在 {conflict_count} 个冲突点，按拒绝覆盖策略中止"
            ),
            Self::InvalidConfig { reason } => {
                write!(f, "自动化跟随编辑配置无效：{reason}")
            }
            Self::PointCapacityExceeded {
                lane_id,
                current,
                limit,
            } => write!(
                f,
                "自动化轨道 {lane_id} 控制点数量 {current} 超出上限 {limit}"
            ),
            Self::EmptyUndoStack => write!(f, "撤销栈为空，无法执行撤销恢复"),
            Self::EmptyRedoStack => write!(f, "重做栈为空，无法执行重做恢复"),
            Self::SnapshotConsistencyMismatch {
                lane_id,
                target_hash,
                actual_hash,
            } => write!(
                f,
                "自动化轨道 {lane_id} 撤销恢复指纹不一致：目标 {target_hash:#018x}，实际 {actual_hash:#018x}"
            ),
            Self::InvalidSplitTick {
                split_tick,
                start,
                end,
            } => write!(
                f,
                "切分点 {split_tick} 必须严格位于片段区间 ({start}, {end}) 内部"
            ),
            Self::InvalidRepeatCount { repeat_count } => {
                write!(
                    f,
                    "重复复制次数 {repeat_count} 非法，至少需要 1 次且不超过 256 次"
                )
            }
            Self::InvalidTrimBounds {
                original_start,
                original_end,
                requested,
            } => write!(
                f,
                "裁剪边界 {requested} 对原始区间 [{original_start}, {original_end}] 非法"
            ),
            Self::InvalidCrossfadeParams {
                fade_in,
                fade_out,
                steps,
            } => write!(
                f,
                "目标区间交叉淡入淡出参数无效：淡入 {fade_in}、淡出 {fade_out}、步数 {steps}"
            ),
            Self::InvalidCurveTension { tension_bp } => write!(
                f,
                "贝塞尔曲线张力基点 {tension_bp} 超出允许范围 [{MIN_BEZIER_TENSION_BP}, {MAX_BEZIER_TENSION_BP}]"
            ),
            Self::DuplicatePointId { lane_id, point_id } => {
                write!(f, "自动化轨道 {lane_id} 出现重复控制点编号 {point_id}")
            }
            Self::CrosstalkViolation {
                lane_id,
                max_deviation_micro,
                tolerance_micro,
            } => write!(
                f,
                "自动化轨道 {lane_id} 检测到斜坡串扰：外部最大偏差 {max_deviation_micro} 微单位超过容限 {tolerance_micro}"
            ),
            Self::InvalidCompRange {
                clip_id,
                start,
                end,
            } => write!(f, "片段 {clip_id} 的拼接选段区间 [{start}, {end}] 非法"),
            Self::BatchEmpty => write!(f, "批量跟随编辑操作列表为空"),
        }
    }
}

impl Error for FollowEditError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TickRange {
    pub start: u64,
    pub end: u64,
}

impl TickRange {
    pub fn new(start: u64, end: u64) -> Result<Self, FollowEditError> {
        if start >= end {
            return Err(FollowEditError::InvalidTickRange { start, end });
        }
        if end > MAX_TIMELINE_TICKS {
            return Err(FollowEditError::TickOutOfBounds {
                tick: end,
                max_tick: MAX_TIMELINE_TICKS,
            });
        }
        Ok(Self { start, end })
    }

    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    pub fn contains(&self, tick: u64) -> bool {
        tick >= self.start && tick < self.end
    }

    pub fn contains_inclusive(&self, tick: u64) -> bool {
        tick >= self.start && tick <= self.end
    }

    pub fn contains_strictly(&self, tick: u64) -> bool {
        tick > self.start && tick < self.end
    }

    pub fn intersects(&self, other: &Self) -> bool {
        self.start < other.end && other.start < self.end
    }

    pub fn intersection(&self, other: &Self) -> Option<Self> {
        let s = self.start.max(other.start);
        let e = self.end.min(other.end);
        if s < e {
            Some(Self { start: s, end: e })
        } else {
            None
        }
    }

    pub fn shift_signed(&self, delta: i64) -> Result<Self, FollowEditError> {
        let new_start = apply_signed_delta(self.start, delta)?;
        let new_end = apply_signed_delta(self.end, delta)?;
        Self::new(new_start, new_end)
    }
}

pub fn apply_signed_delta(origin: u64, delta: i64) -> Result<u64, FollowEditError> {
    let shifted = if delta >= 0 {
        origin
            .checked_add(delta as u64)
            .ok_or(FollowEditError::TickShiftOverflow { origin, delta })?
    } else {
        origin
            .checked_sub(delta.unsigned_abs())
            .ok_or(FollowEditError::TickShiftOverflow { origin, delta })?
    };
    if shifted > MAX_TIMELINE_TICKS {
        return Err(FollowEditError::TickOutOfBounds {
            tick: shifted,
            max_tick: MAX_TIMELINE_TICKS,
        });
    }
    Ok(shifted)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CurveShape {
    Linear,
    StepHold,
    FastStart,
    SlowStart,
    SCurve,
    Bezier { tension_bp: i16 },
}

impl CurveShape {
    pub fn validate(&self) -> Result<(), FollowEditError> {
        match *self {
            Self::Bezier { tension_bp }
                if !(MIN_BEZIER_TENSION_BP..=MAX_BEZIER_TENSION_BP).contains(&tension_bp) =>
            {
                Err(FollowEditError::InvalidCurveTension { tension_bp })
            }
            _ => Ok(()),
        }
    }

    pub fn evaluate_ratio(&self, t: f64) -> f64 {
        let u = t.clamp(0.0, 1.0);
        match *self {
            Self::Linear => u,
            Self::StepHold => {
                if u >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::FastStart => {
                let inv = 1.0 - u;
                1.0 - inv * inv
            }
            Self::SlowStart => u * u,
            Self::SCurve => u * u * (3.0 - 2.0 * u),
            Self::Bezier { tension_bp } => {
                if tension_bp == 0 {
                    u
                } else {
                    let norm = f64::from(tension_bp) / 10_000.0;
                    u.powf((2.0_f64).powf(norm * 2.0))
                }
            }
        }
    }

    pub fn code_tag(&self) -> u64 {
        match *self {
            Self::Linear => 1,
            Self::StepHold => 2,
            Self::FastStart => 3,
            Self::SlowStart => 4,
            Self::SCurve => 5,
            Self::Bezier { tension_bp } => 0x0006_0000_0000_0000 | u64::from(tension_bp as u16),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BoundarySide {
    LeftOfCut,
    Center,
    RightOfCut,
}

impl BoundarySide {
    pub fn rank(&self) -> u8 {
        match self {
            Self::LeftOfCut => 0,
            Self::Center => 1,
            Self::RightOfCut => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AnchorRole {
    UserPoint,
    BoundaryLeftOuter,
    BoundaryLeftInner,
    BoundaryRightInner,
    BoundaryRightOuter,
    SourceClearGuard,
    DestinationOverwriteGuard,
    TrimCutGuard,
    CrossfadeBlendPoint,
    UndoRestored,
}

impl AnchorRole {
    pub fn is_boundary_anchor(&self) -> bool {
        !matches!(self, Self::UserPoint | Self::UndoRestored)
    }

    pub fn code_tag(&self) -> u64 {
        match self {
            Self::UserPoint => 1,
            Self::BoundaryLeftOuter => 2,
            Self::BoundaryLeftInner => 3,
            Self::BoundaryRightInner => 4,
            Self::BoundaryRightOuter => 5,
            Self::SourceClearGuard => 6,
            Self::DestinationOverwriteGuard => 7,
            Self::TrimCutGuard => 8,
            Self::CrossfadeBlendPoint => 9,
            Self::UndoRestored => 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationPoint {
    pub id: u64,
    pub tick: u64,
    pub side: BoundarySide,
    pub value: f64,
    pub curve_out: CurveShape,
    pub role: AnchorRole,
    pub group_tag: u64,
}

impl AutomationPoint {
    pub fn new(
        id: u64,
        tick: u64,
        side: BoundarySide,
        value: f64,
        curve_out: CurveShape,
        role: AnchorRole,
        group_tag: u64,
    ) -> Self {
        Self {
            id,
            tick,
            side,
            value,
            curve_out,
            role,
            group_tag,
        }
    }

    pub fn sort_key(&self) -> (u64, u8, u64) {
        (self.tick, self.side.rank(), self.id)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationLane {
    pub lane_id: u64,
    pub parameter_id: u64,
    pub track_id: u64,
    pub take_lane_index: Option<u32>,
    pub default_value: f64,
    pub value_min: f64,
    pub value_max: f64,
    pub follow_enabled: bool,
    pub locked: bool,
    pub points: Vec<AutomationPoint>,
}

impl AutomationLane {
    pub fn new(
        lane_id: u64,
        parameter_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        default_value: f64,
        value_min: f64,
        value_max: f64,
    ) -> Result<Self, FollowEditError> {
        if !value_min.is_finite() || !value_max.is_finite() || value_min >= value_max {
            return Err(FollowEditError::InvalidValueBounds { lane_id });
        }
        validate_lane_value(lane_id, default_value, value_min, value_max)?;
        Ok(Self {
            lane_id,
            parameter_id,
            track_id,
            take_lane_index,
            default_value,
            value_min,
            value_max,
            follow_enabled: true,
            locked: false,
            points: Vec::new(),
        })
    }

    pub fn validate(&self) -> Result<(), FollowEditError> {
        if !self.value_min.is_finite()
            || !self.value_max.is_finite()
            || self.value_min >= self.value_max
        {
            return Err(FollowEditError::InvalidValueBounds {
                lane_id: self.lane_id,
            });
        }
        validate_lane_value(
            self.lane_id,
            self.default_value,
            self.value_min,
            self.value_max,
        )?;
        let mut seen_ids = BTreeSet::new();
        for pt in &self.points {
            if pt.tick > MAX_TIMELINE_TICKS {
                return Err(FollowEditError::TickOutOfBounds {
                    tick: pt.tick,
                    max_tick: MAX_TIMELINE_TICKS,
                });
            }
            validate_lane_value(self.lane_id, pt.value, self.value_min, self.value_max)?;
            pt.curve_out.validate()?;
            if !seen_ids.insert(pt.id) {
                return Err(FollowEditError::DuplicatePointId {
                    lane_id: self.lane_id,
                    point_id: pt.id,
                });
            }
        }
        Ok(())
    }

    pub fn sort_and_normalize(&mut self) {
        self.points.sort_by_key(|p| p.sort_key());
        let mut deduped: Vec<AutomationPoint> = Vec::with_capacity(self.points.len());
        for pt in self.points.drain(..) {
            if let Some(last) = deduped.last_mut()
                && last.tick == pt.tick
                && last.side == pt.side
            {
                *last = pt;
            } else {
                deduped.push(pt);
            }
        }
        self.points = deduped;
    }

    pub fn evaluate_at(&self, tick: u64, side: BoundarySide) -> Result<f64, FollowEditError> {
        if tick > MAX_TIMELINE_TICKS {
            return Err(FollowEditError::TickOutOfBounds {
                tick,
                max_tick: MAX_TIMELINE_TICKS,
            });
        }
        if self.points.is_empty() {
            return Ok(self.default_value);
        }
        let target_rank = side.rank();
        let (mut exact_left, mut exact_center, mut exact_right) = (None, None, None);
        for pt in &self.points {
            if pt.tick == tick {
                match pt.side {
                    BoundarySide::LeftOfCut => exact_left = Some(pt),
                    BoundarySide::Center => exact_center = Some(pt),
                    BoundarySide::RightOfCut => exact_right = Some(pt),
                }
            }
        }
        let exact_hit = match side {
            BoundarySide::LeftOfCut => exact_left.or(exact_center),
            BoundarySide::Center => exact_center.or(exact_right).or(exact_left),
            BoundarySide::RightOfCut => exact_right.or(exact_center).or(exact_left),
        };
        if let Some(hit) = exact_hit {
            return Ok(hit.value);
        }

        let mut prev: Option<&AutomationPoint> = None;
        let mut next: Option<&AutomationPoint> = None;
        for pt in &self.points {
            let cmp = pt
                .tick
                .cmp(&tick)
                .then_with(|| pt.side.rank().cmp(&target_rank));
            match cmp {
                Ordering::Less => prev = Some(pt),
                Ordering::Equal => return Ok(pt.value),
                Ordering::Greater => {
                    next = Some(pt);
                    break;
                }
            }
        }

        match (prev, next) {
            (None, None) => Ok(self.default_value),
            (None, Some(n)) => Ok(n.value),
            (Some(p), None) => Ok(p.value),
            (Some(p), Some(n)) if p.tick == n.tick => Ok(if target_rank <= p.side.rank() {
                p.value
            } else {
                n.value
            }),
            (Some(p), Some(n)) => {
                let ratio = p
                    .curve_out
                    .evaluate_ratio(((tick - p.tick) as f64) / ((n.tick - p.tick) as f64));
                Ok((p.value + (n.value - p.value) * ratio).clamp(self.value_min, self.value_max))
            }
        }
    }

    pub fn curve_shape_at(&self, tick: u64) -> CurveShape {
        let mut prev: Option<&AutomationPoint> = None;
        for pt in &self.points {
            if pt.tick <= tick {
                prev = Some(pt);
            } else {
                break;
            }
        }
        prev.map_or(CurveShape::Linear, |p| p.curve_out)
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS_64;
        hash = fnv1a_mix_u64(hash, self.lane_id);
        hash = fnv1a_mix_u64(hash, self.parameter_id);
        hash = fnv1a_mix_u64(hash, self.track_id);
        hash = fnv1a_mix_u64(hash, self.take_lane_index.map_or(u64::MAX, u64::from));
        hash = fnv1a_mix_u64(hash, canonical_f64_bits(self.default_value));
        hash = fnv1a_mix_u64(hash, self.points.len() as u64);
        for pt in &self.points {
            hash = fnv1a_mix_u64(hash, pt.id);
            hash = fnv1a_mix_u64(hash, pt.tick);
            hash = fnv1a_mix_u64(hash, u64::from(pt.side.rank()));
            hash = fnv1a_mix_u64(hash, canonical_f64_bits(pt.value));
            hash = fnv1a_mix_u64(hash, pt.curve_out.code_tag());
            hash = fnv1a_mix_u64(hash, pt.role.code_tag());
            hash = fnv1a_mix_u64(hash, pt.group_tag);
        }
        hash
    }
}

fn validate_lane_value(
    lane_id: u64,
    value: f64,
    value_min: f64,
    value_max: f64,
) -> Result<(), FollowEditError> {
    if !value.is_finite() {
        return Err(FollowEditError::NonFiniteValue { lane_id });
    }
    if value < value_min || value > value_max {
        return Err(FollowEditError::ValueOutOfRange {
            lane_id,
            value_milli: (value * 1000.0).round() as i64,
            min_milli: (value_min * 1000.0).round() as i64,
            max_milli: (value_max * 1000.0).round() as i64,
        });
    }
    Ok(())
}

fn canonical_f64_bits(v: f64) -> u64 {
    if v == 0.0 {
        0.0_f64.to_bits()
    } else {
        v.to_bits()
    }
}

fn fnv1a_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME_64);
    }
    hash
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryAnchorMode {
    ZeroTickStepPair,
    SubTickGuardOffset { offset_ticks: u64 },
    AdaptiveGuard { preferred_offset_ticks: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DestinationOverwritePolicy {
    ReplaceRange,
    MergePreferIncoming,
    MergePreferExisting,
    CrossfadeBlend {
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        steps: u32,
    },
    RejectOnConflict,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceVacancyPolicy {
    HoldBoundaryLevel,
    ResetToDefault,
    LinearBridge,
    PreserveUnderlying,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrimFollowPolicy {
    CropAndAnchor,
    AnchorOnlyPreserveOutside,
    ScaleProportionally,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TakeLaneScope {
    MainTrackOnly,
    MatchedTakeLaneOnly,
    AllTrackLanes,
    ExplicitLaneSet(BTreeSet<u64>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationFollowConfig {
    pub anchor_mode: BoundaryAnchorMode,
    pub overwrite_policy: DestinationOverwritePolicy,
    pub source_vacancy_policy: SourceVacancyPolicy,
    pub trim_policy: TrimFollowPolicy,
    pub take_lane_scope: TakeLaneScope,
    pub respect_lane_lock: bool,
    pub dedup_window_ticks: u64,
    pub prune_redundant_collinear: bool,
    pub collinear_epsilon: f64,
    pub max_points_per_lane: usize,
    pub max_undo_depth: usize,
    pub crosstalk_tolerance: f64,
    pub enforce_crosstalk_gate: bool,
}

impl Default for AutomationFollowConfig {
    fn default() -> Self {
        Self {
            anchor_mode: BoundaryAnchorMode::ZeroTickStepPair,
            overwrite_policy: DestinationOverwritePolicy::ReplaceRange,
            source_vacancy_policy: SourceVacancyPolicy::HoldBoundaryLevel,
            trim_policy: TrimFollowPolicy::CropAndAnchor,
            take_lane_scope: TakeLaneScope::AllTrackLanes,
            respect_lane_lock: true,
            dedup_window_ticks: 0,
            prune_redundant_collinear: false,
            collinear_epsilon: DEFAULT_COLLINEAR_EPSILON,
            max_points_per_lane: DEFAULT_MAX_POINTS_PER_LANE,
            max_undo_depth: DEFAULT_MAX_UNDO_DEPTH,
            crosstalk_tolerance: DEFAULT_CROSSTALK_TOLERANCE,
            enforce_crosstalk_gate: true,
        }
    }
}

impl AutomationFollowConfig {
    pub fn validate(&self) -> Result<(), FollowEditError> {
        match self.anchor_mode {
            BoundaryAnchorMode::ZeroTickStepPair => {}
            BoundaryAnchorMode::SubTickGuardOffset { offset_ticks }
            | BoundaryAnchorMode::AdaptiveGuard {
                preferred_offset_ticks: offset_ticks,
            } => {
                if offset_ticks == 0 || offset_ticks > DEFAULT_PPQ_TICKS {
                    return Err(FollowEditError::InvalidConfig {
                        reason: format!(
                            "边界保护偏移量 {offset_ticks} 必须位于 [1, {DEFAULT_PPQ_TICKS}]"
                        ),
                    });
                }
            }
        }
        if let DestinationOverwritePolicy::CrossfadeBlend {
            fade_in_ticks,
            fade_out_ticks,
            steps,
        } = self.overwrite_policy
            && (steps == 0 || steps > 64 || (fade_in_ticks == 0 && fade_out_ticks == 0))
        {
            return Err(FollowEditError::InvalidCrossfadeParams {
                fade_in: fade_in_ticks,
                fade_out: fade_out_ticks,
                steps,
            });
        }
        if !self.collinear_epsilon.is_finite() || self.collinear_epsilon < 0.0 {
            return Err(FollowEditError::InvalidConfig {
                reason: String::from("共线精简阈值必须为非负有限数"),
            });
        }
        if !self.crosstalk_tolerance.is_finite() || self.crosstalk_tolerance < 0.0 {
            return Err(FollowEditError::InvalidConfig {
                reason: String::from("斜坡串扰容限必须为非负有限数"),
            });
        }
        if self.max_points_per_lane < 16 {
            return Err(FollowEditError::InvalidConfig {
                reason: String::from("单轨最大控制点上限不得小于 16"),
            });
        }
        if self.max_undo_depth == 0 {
            return Err(FollowEditError::InvalidConfig {
                reason: String::from("撤销栈深度上限不得为 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipSegment {
    pub clip_id: u64,
    pub track_id: u64,
    pub take_lane_index: Option<u32>,
    pub range: TickRange,
    pub muted: bool,
    pub locked: bool,
    pub active_comp_ranges: Vec<TickRange>,
}

impl ClipSegment {
    pub fn validate(&self) -> Result<(), FollowEditError> {
        let _ = TickRange::new(self.range.start, self.range.end)?;
        for comp in &self.active_comp_ranges {
            if comp.start < self.range.start || comp.end > self.range.end || comp.start >= comp.end
            {
                return Err(FollowEditError::InvalidCompRange {
                    clip_id: self.clip_id,
                    start: comp.start,
                    end: comp.end,
                });
            }
        }
        Ok(())
    }

    pub fn effective_follow_ranges(&self) -> Vec<TickRange> {
        if self.active_comp_ranges.is_empty() {
            vec![self.range]
        } else {
            merge_intervals(self.active_comp_ranges.clone())
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipEditOperation {
    Move {
        clip_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        source_range: TickRange,
        target_start: u64,
        target_track_id: Option<u64>,
        target_take_lane: Option<u32>,
    },
    Copy {
        clip_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        source_range: TickRange,
        target_start: u64,
        target_track_id: Option<u64>,
        target_take_lane: Option<u32>,
    },
    DuplicateRepeat {
        clip_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        source_range: TickRange,
        repeat_count: u32,
        stride_ticks: Option<u64>,
    },
    Delete {
        clip_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        source_range: TickRange,
        ripple_shift: bool,
    },
    TrimLeft {
        clip_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        original_range: TickRange,
        new_start: u64,
    },
    TrimRight {
        clip_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        original_range: TickRange,
        new_end: u64,
    },
    SplitAt {
        clip_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        range: TickRange,
        split_tick: u64,
    },
    SlipContent {
        clip_id: u64,
        track_id: u64,
        take_lane_index: Option<u32>,
        range: TickRange,
        content_delta_ticks: i64,
    },
}

impl ClipEditOperation {
    pub fn track_id(&self) -> u64 {
        match self {
            Self::Move { track_id, .. }
            | Self::Copy { track_id, .. }
            | Self::DuplicateRepeat { track_id, .. }
            | Self::Delete { track_id, .. }
            | Self::TrimLeft { track_id, .. }
            | Self::TrimRight { track_id, .. }
            | Self::SplitAt { track_id, .. }
            | Self::SlipContent { track_id, .. } => *track_id,
        }
    }

    pub fn take_lane_index(&self) -> Option<u32> {
        match self {
            Self::Move {
                take_lane_index, ..
            }
            | Self::Copy {
                take_lane_index, ..
            }
            | Self::DuplicateRepeat {
                take_lane_index, ..
            }
            | Self::Delete {
                take_lane_index, ..
            }
            | Self::TrimLeft {
                take_lane_index, ..
            }
            | Self::TrimRight {
                take_lane_index, ..
            }
            | Self::SplitAt {
                take_lane_index, ..
            }
            | Self::SlipContent {
                take_lane_index, ..
            } => *take_lane_index,
        }
    }

    pub fn description_zh(&self) -> String {
        match self {
            Self::Move {
                clip_id,
                source_range,
                target_start,
                ..
            } => format!(
                "移动片段 #{clip_id} 自动化：[{}, {}] -> 起点 {target_start}",
                source_range.start, source_range.end
            ),
            Self::Copy {
                clip_id,
                source_range,
                target_start,
                ..
            } => format!(
                "复制片段 #{clip_id} 自动化：[{}, {}] -> 起点 {target_start}",
                source_range.start, source_range.end
            ),
            Self::DuplicateRepeat {
                clip_id,
                repeat_count,
                ..
            } => {
                format!("重复复制片段 #{clip_id} 自动化（共 {repeat_count} 次）")
            }
            Self::Delete {
                clip_id,
                source_range,
                ripple_shift,
                ..
            } => {
                let mode = if *ripple_shift {
                    "波纹前移"
                } else {
                    "原地清空"
                };
                format!(
                    "删除片段 #{clip_id} 自动化（{mode}）：[{}, {}]",
                    source_range.start, source_range.end
                )
            }
            Self::TrimLeft {
                clip_id, new_start, ..
            } => {
                format!("左裁剪片段 #{clip_id} 自动化至起点 {new_start}")
            }
            Self::TrimRight {
                clip_id, new_end, ..
            } => {
                format!("右裁剪片段 #{clip_id} 自动化至终点 {new_end}")
            }
            Self::SplitAt {
                clip_id,
                split_tick,
                ..
            } => {
                format!("在时间刻 {split_tick} 切分片段 #{clip_id} 并插入边界锚点")
            }
            Self::SlipContent {
                clip_id,
                content_delta_ticks,
                ..
            } => {
                format!("滑动片段 #{clip_id} 内部自动化偏移 {content_delta_ticks} 刻")
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneSnapshot {
    pub lane_id: u64,
    pub points: Vec<AutomationPoint>,
    pub fingerprint: u64,
}

impl LaneSnapshot {
    pub fn capture(lane: &AutomationLane) -> Self {
        Self {
            lane_id: lane.lane_id,
            points: lane.points.clone(),
            fingerprint: lane.fingerprint(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RampCrosstalkAudit {
    pub lane_id: u64,
    pub probe_count: usize,
    pub max_exterior_deviation: f64,
    pub tolerance: f64,
    pub passed: bool,
    pub guarded_intervals: Vec<TickRange>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaneInvariantReport {
    pub lane_id: u64,
    pub point_count: usize,
    pub anchor_count: usize,
    pub monotonic_sorted: bool,
    pub all_values_valid: bool,
    pub unique_point_ids: bool,
    pub no_same_slot_duplicates: bool,
    pub passed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowEditJournalEntry {
    pub transaction_id: u64,
    pub label_zh: String,
    pub operation: ClipEditOperation,
    pub before_snapshots: BTreeMap<u64, LaneSnapshot>,
    pub after_snapshots: BTreeMap<u64, LaneSnapshot>,
    pub inserted_anchor_ids: BTreeSet<u64>,
    pub removed_point_ids: BTreeSet<u64>,
    pub crosstalk_audits: BTreeMap<u64, RampCrosstalkAudit>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowEditOutcome {
    pub transaction_id: u64,
    pub affected_lane_ids: Vec<u64>,
    pub skipped_locked_lane_ids: Vec<u64>,
    pub inserted_anchor_count: usize,
    pub removed_point_count: usize,
    pub crosstalk_audits: BTreeMap<u64, RampCrosstalkAudit>,
    pub engine_fingerprint_after: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchFollowEditOutcome {
    pub batch_label_zh: String,
    pub step_outcomes: Vec<FollowEditOutcome>,
    pub engine_fingerprint_before: u64,
    pub engine_fingerprint_after: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoRedoOutcome {
    pub transaction_id: u64,
    pub label_zh: String,
    pub restored_lane_ids: Vec<u64>,
    pub engine_fingerprint_after: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UndoConsistencyReport {
    pub transaction_id: u64,
    pub fingerprint_before: u64,
    pub fingerprint_after_apply: u64,
    pub fingerprint_after_undo: u64,
    pub fingerprint_after_redo: u64,
    pub undo_matches_before: bool,
    pub redo_matches_after: bool,
    pub all_crosstalk_passed: bool,
    pub passed: bool,
}

#[derive(Debug, Clone)]
struct ExtractedSlice {
    range: TickRange,
    left_value: f64,
    right_value: f64,
    left_curve_in: CurveShape,
    inner_points: Vec<AutomationPoint>,
}

#[derive(Debug, Clone, Copy)]
struct BoundaryPlacement {
    outer_tick: u64,
    outer_side: BoundarySide,
    inner_tick: u64,
    inner_side: BoundarySide,
}

struct EditContext<'a> {
    config: &'a AutomationFollowConfig,
    tx_id: u64,
    next_pt_id: &'a mut u64,
    inserted_anchors: &'a mut BTreeSet<u64>,
    removed_points: &'a mut BTreeSet<u64>,
}

impl EditContext<'_> {
    fn alloc_id(&mut self) -> u64 {
        let id = *self.next_pt_id;
        *self.next_pt_id = self.next_pt_id.saturating_add(1);
        id
    }

    fn push_anchor(
        &mut self,
        lane: &mut AutomationLane,
        tick: u64,
        side: BoundarySide,
        value: f64,
        curve: CurveShape,
        role: AnchorRole,
    ) {
        let id = self.alloc_id();
        lane.points.push(AutomationPoint::new(
            id, tick, side, value, curve, role, self.tx_id,
        ));
        self.inserted_anchors.insert(id);
    }
}

#[derive(Debug, Clone)]
pub struct FollowEditEngine {
    lanes: BTreeMap<u64, AutomationLane>,
    config: AutomationFollowConfig,
    next_point_id: u64,
    next_transaction_id: u64,
    undo_stack: Vec<FollowEditJournalEntry>,
    redo_stack: Vec<FollowEditJournalEntry>,
}

impl FollowEditEngine {
    pub fn new(config: AutomationFollowConfig) -> Result<Self, FollowEditError> {
        config.validate()?;
        Ok(Self {
            lanes: BTreeMap::new(),
            config,
            next_point_id: 1,
            next_transaction_id: 1,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        })
    }

    pub fn config(&self) -> &AutomationFollowConfig {
        &self.config
    }

    pub fn update_config(&mut self, config: AutomationFollowConfig) -> Result<(), FollowEditError> {
        config.validate()?;
        self.config = config;
        Ok(())
    }

    pub fn register_lane(&mut self, mut lane: AutomationLane) -> Result<(), FollowEditError> {
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(FollowEditError::DuplicateLaneId {
                lane_id: lane.lane_id,
            });
        }
        lane.validate()?;
        lane.sort_and_normalize();
        enforce_lane_capacity(&lane, self.config.max_points_per_lane)?;
        for pt in &lane.points {
            if pt.id >= self.next_point_id {
                self.next_point_id = pt.id.saturating_add(1);
            }
        }
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn lane(&self, lane_id: u64) -> Option<&AutomationLane> {
        self.lanes.get(&lane_id)
    }

    pub fn lanes(&self) -> &BTreeMap<u64, AutomationLane> {
        &self.lanes
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn lane_fingerprint(&self, lane_id: u64) -> Result<u64, FollowEditError> {
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or(FollowEditError::LaneNotFound { lane_id })?;
        Ok(lane.fingerprint())
    }

    pub fn engine_fingerprint(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS_64;
        hash = fnv1a_mix_u64(hash, self.lanes.len() as u64);
        for (lane_id, lane) in &self.lanes {
            hash = fnv1a_mix_u64(hash, *lane_id);
            hash = fnv1a_mix_u64(hash, lane.fingerprint());
        }
        hash
    }

    pub fn audit_lane_invariants(
        &self,
        lane_id: u64,
    ) -> Result<LaneInvariantReport, FollowEditError> {
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or(FollowEditError::LaneNotFound { lane_id })?;
        let mut monotonic_sorted = true;
        let mut all_values_valid = true;
        let mut unique_point_ids = true;
        let mut no_same_slot_duplicates = true;
        let mut seen_ids = BTreeSet::new();
        let mut anchor_count = 0usize;

        for (idx, pt) in lane.points.iter().enumerate() {
            if pt.role.is_boundary_anchor() {
                anchor_count += 1;
            }
            if !pt.value.is_finite()
                || pt.value < lane.value_min
                || pt.value > lane.value_max
                || pt.tick > MAX_TIMELINE_TICKS
            {
                all_values_valid = false;
            }
            if !seen_ids.insert(pt.id) {
                unique_point_ids = false;
            }
            if idx > 0 {
                let prev = &lane.points[idx - 1];
                if prev.sort_key() > pt.sort_key() {
                    monotonic_sorted = false;
                }
                if prev.tick == pt.tick && prev.side == pt.side {
                    no_same_slot_duplicates = false;
                }
            }
        }

        let passed =
            monotonic_sorted && all_values_valid && unique_point_ids && no_same_slot_duplicates;
        Ok(LaneInvariantReport {
            lane_id,
            point_count: lane.points.len(),
            anchor_count,
            monotonic_sorted,
            all_values_valid,
            unique_point_ids,
            no_same_slot_duplicates,
            passed,
        })
    }

    pub fn prune_collinear_points(&mut self, lane_id: u64) -> Result<usize, FollowEditError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(FollowEditError::LaneNotFound { lane_id })?;
        if lane.locked && self.config.respect_lane_lock {
            return Err(FollowEditError::LaneLocked { lane_id });
        }
        Ok(prune_lane_collinear_inner(
            lane,
            self.config.collinear_epsilon,
        ))
    }

    pub fn apply_comp_clip_move(
        &mut self,
        clip: &ClipSegment,
        target_start: u64,
        target_track_id: Option<u64>,
        target_take_lane: Option<u32>,
    ) -> Result<BatchFollowEditOutcome, FollowEditError> {
        clip.validate()?;
        let ranges = clip.effective_follow_ranges();
        let delta = (target_start as i64) - (clip.range.start as i64);
        let mut ops = Vec::with_capacity(ranges.len());
        for r in ranges {
            let shifted = r.shift_signed(delta)?;
            ops.push(ClipEditOperation::Move {
                clip_id: clip.clip_id,
                track_id: clip.track_id,
                take_lane_index: clip.take_lane_index,
                source_range: r,
                target_start: shifted.start,
                target_track_id,
                target_take_lane,
            });
        }
        self.apply_batch(&ops, &format!("拼接选段片段 #{} 跟随移动", clip.clip_id))
    }

    pub fn apply_batch(
        &mut self,
        ops: &[ClipEditOperation],
        batch_label_zh: &str,
    ) -> Result<BatchFollowEditOutcome, FollowEditError> {
        if ops.is_empty() {
            return Err(FollowEditError::BatchEmpty);
        }
        let fp_before = self.engine_fingerprint();
        let backup_lanes = self.lanes.clone();
        let backup_next_pt = self.next_point_id;
        let backup_next_tx = self.next_transaction_id;
        let backup_undo_len = self.undo_stack.len();
        let backup_redo = self.redo_stack.clone();

        let mut step_outcomes = Vec::with_capacity(ops.len());
        for op in ops {
            match self.apply_edit(op.clone()) {
                Ok(outcome) => step_outcomes.push(outcome),
                Err(err) => {
                    self.lanes = backup_lanes;
                    self.next_point_id = backup_next_pt;
                    self.next_transaction_id = backup_next_tx;
                    self.undo_stack.truncate(backup_undo_len);
                    self.redo_stack = backup_redo;
                    return Err(err);
                }
            }
        }
        Ok(BatchFollowEditOutcome {
            batch_label_zh: String::from(batch_label_zh),
            step_outcomes,
            engine_fingerprint_before: fp_before,
            engine_fingerprint_after: self.engine_fingerprint(),
        })
    }

    pub fn apply_edit(
        &mut self,
        operation: ClipEditOperation,
    ) -> Result<FollowEditOutcome, FollowEditError> {
        validate_operation(&operation)?;

        let (target_lane_ids, skipped_locked_lane_ids) = self.resolve_target_lanes(&operation);
        let tx_id = self.next_transaction_id;
        let mut next_pt_id = self.next_point_id;

        let mut before_snapshots = BTreeMap::new();
        let mut working_lanes = BTreeMap::new();
        for &lane_id in &target_lane_ids {
            if let Some(lane) = self.lanes.get(&lane_id) {
                before_snapshots.insert(lane_id, LaneSnapshot::capture(lane));
                working_lanes.insert(lane_id, lane.clone());
            }
        }

        let cross_pairs = self.collect_cross_track_pairs(
            &operation,
            &target_lane_ids,
            &mut before_snapshots,
            &mut working_lanes,
        )?;

        let mut inserted_anchor_ids = BTreeSet::new();
        let mut removed_point_ids = BTreeSet::new();
        let mut crosstalk_audits = BTreeMap::new();

        {
            let mut ctx = EditContext {
                config: &self.config,
                tx_id,
                next_pt_id: &mut next_pt_id,
                inserted_anchors: &mut inserted_anchor_ids,
                removed_points: &mut removed_point_ids,
            };

            if !cross_pairs.is_empty() {
                for (src_id, dst_id) in &cross_pairs {
                    let (Some(src_orig), Some(dst_orig)) =
                        (self.lanes.get(src_id), self.lanes.get(dst_id))
                    else {
                        continue;
                    };
                    let (src_range, dst_range, clear_source) = match &operation {
                        ClipEditOperation::Move {
                            source_range,
                            target_start,
                            ..
                        } => (
                            *source_range,
                            TickRange::new(
                                *target_start,
                                target_start.saturating_add(source_range.len()),
                            )?,
                            true,
                        ),
                        ClipEditOperation::Copy {
                            source_range,
                            target_start,
                            ..
                        } => (
                            *source_range,
                            TickRange::new(
                                *target_start,
                                target_start.saturating_add(source_range.len()),
                            )?,
                            false,
                        ),
                        _ => continue,
                    };
                    let slice = extract_slice(src_orig, src_range)?;
                    if clear_source && let Some(src_work) = working_lanes.get_mut(src_id) {
                        apply_source_vacancy(src_work, src_range, &mut ctx)?;
                        finalize_lane_audit(
                            src_orig,
                            src_work,
                            &[src_range],
                            ctx.config,
                            false,
                            &mut crosstalk_audits,
                        )?;
                    }
                    if let Some(dst_work) = working_lanes.get_mut(dst_id) {
                        apply_destination_paste(dst_work, &slice, dst_range, &mut ctx)?;
                        finalize_lane_audit(
                            dst_orig,
                            dst_work,
                            &[dst_range],
                            ctx.config,
                            false,
                            &mut crosstalk_audits,
                        )?;
                    }
                }
            } else {
                let skip_crosstalk = matches!(
                    operation,
                    ClipEditOperation::Delete {
                        ripple_shift: true,
                        ..
                    }
                );
                for &lane_id in &target_lane_ids {
                    let (Some(orig_lane), Some(work_lane)) =
                        (self.lanes.get(&lane_id), working_lanes.get_mut(&lane_id))
                    else {
                        continue;
                    };
                    let guarded =
                        apply_single_lane_operation(orig_lane, work_lane, &operation, &mut ctx)?;
                    finalize_lane_audit(
                        orig_lane,
                        work_lane,
                        &guarded,
                        ctx.config,
                        skip_crosstalk,
                        &mut crosstalk_audits,
                    )?;
                }
            }
        }

        let mut after_snapshots = BTreeMap::new();
        let mut affected_lane_ids = Vec::with_capacity(working_lanes.len());
        for (lane_id, lane) in working_lanes {
            after_snapshots.insert(lane_id, LaneSnapshot::capture(&lane));
            affected_lane_ids.push(lane_id);
            self.lanes.insert(lane_id, lane);
        }
        affected_lane_ids.sort();

        self.next_point_id = next_pt_id;
        self.next_transaction_id = tx_id.saturating_add(1);
        self.redo_stack.clear();

        let inserted_anchor_count = inserted_anchor_ids.len();
        let removed_point_count = removed_point_ids.len();
        let entry = FollowEditJournalEntry {
            transaction_id: tx_id,
            label_zh: operation.description_zh(),
            operation,
            before_snapshots,
            after_snapshots,
            inserted_anchor_ids,
            removed_point_ids,
            crosstalk_audits: crosstalk_audits.clone(),
        };
        if self.undo_stack.len() >= self.config.max_undo_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(entry);

        Ok(FollowEditOutcome {
            transaction_id: tx_id,
            affected_lane_ids,
            skipped_locked_lane_ids,
            inserted_anchor_count,
            removed_point_count,
            crosstalk_audits,
            engine_fingerprint_after: self.engine_fingerprint(),
        })
    }

    pub fn undo(&mut self) -> Result<UndoRedoOutcome, FollowEditError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(FollowEditError::EmptyUndoStack)?;
        let mut mismatch = None;
        for (lane_id, target_after) in &entry.after_snapshots {
            let lane = self
                .lanes
                .get(lane_id)
                .ok_or(FollowEditError::LaneNotFound { lane_id: *lane_id })?;
            let actual_hash = lane.fingerprint();
            if actual_hash != target_after.fingerprint {
                mismatch = Some((*lane_id, target_after.fingerprint, actual_hash));
                break;
            }
        }
        if let Some((lane_id, target_hash, actual_hash)) = mismatch {
            self.undo_stack.push(entry);
            return Err(FollowEditError::SnapshotConsistencyMismatch {
                lane_id,
                target_hash,
                actual_hash,
            });
        }
        let mut restored_lane_ids = Vec::with_capacity(entry.before_snapshots.len());
        for (lane_id, snap) in &entry.before_snapshots {
            if let Some(lane) = self.lanes.get_mut(lane_id) {
                lane.points = snap.points.clone();
                restored_lane_ids.push(*lane_id);
            }
        }
        restored_lane_ids.sort();
        let tx_id = entry.transaction_id;
        let label_zh = entry.label_zh.clone();
        self.redo_stack.push(entry);
        Ok(UndoRedoOutcome {
            transaction_id: tx_id,
            label_zh,
            restored_lane_ids,
            engine_fingerprint_after: self.engine_fingerprint(),
        })
    }

    pub fn redo(&mut self) -> Result<UndoRedoOutcome, FollowEditError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(FollowEditError::EmptyRedoStack)?;
        let mut mismatch = None;
        for (lane_id, target_before) in &entry.before_snapshots {
            let lane = self
                .lanes
                .get(lane_id)
                .ok_or(FollowEditError::LaneNotFound { lane_id: *lane_id })?;
            let actual_hash = lane.fingerprint();
            if actual_hash != target_before.fingerprint {
                mismatch = Some((*lane_id, target_before.fingerprint, actual_hash));
                break;
            }
        }
        if let Some((lane_id, target_hash, actual_hash)) = mismatch {
            self.redo_stack.push(entry);
            return Err(FollowEditError::SnapshotConsistencyMismatch {
                lane_id,
                target_hash,
                actual_hash,
            });
        }
        let mut restored_lane_ids = Vec::with_capacity(entry.after_snapshots.len());
        for (lane_id, snap) in &entry.after_snapshots {
            if let Some(lane) = self.lanes.get_mut(lane_id) {
                lane.points = snap.points.clone();
                restored_lane_ids.push(*lane_id);
            }
        }
        restored_lane_ids.sort();
        let tx_id = entry.transaction_id;
        let label_zh = entry.label_zh.clone();
        self.undo_stack.push(entry);
        Ok(UndoRedoOutcome {
            transaction_id: tx_id,
            label_zh,
            restored_lane_ids,
            engine_fingerprint_after: self.engine_fingerprint(),
        })
    }

    pub fn verify_undo_roundtrip_invariant(
        &self,
        operation: ClipEditOperation,
    ) -> Result<UndoConsistencyReport, FollowEditError> {
        let mut sim = self.clone();
        let fp_before = sim.engine_fingerprint();
        let outcome = sim.apply_edit(operation)?;
        let fp_after_apply = outcome.engine_fingerprint_after;
        let all_crosstalk_passed = outcome.crosstalk_audits.values().all(|a| a.passed);
        let fp_after_undo = sim.undo()?.engine_fingerprint_after;
        let fp_after_redo = sim.redo()?.engine_fingerprint_after;
        let undo_matches_before = fp_after_undo == fp_before;
        let redo_matches_after = fp_after_redo == fp_after_apply;
        Ok(UndoConsistencyReport {
            transaction_id: outcome.transaction_id,
            fingerprint_before: fp_before,
            fingerprint_after_apply: fp_after_apply,
            fingerprint_after_undo: fp_after_undo,
            fingerprint_after_redo: fp_after_redo,
            undo_matches_before,
            redo_matches_after,
            all_crosstalk_passed,
            passed: undo_matches_before && redo_matches_after && all_crosstalk_passed,
        })
    }

    fn collect_cross_track_pairs(
        &self,
        operation: &ClipEditOperation,
        target_lane_ids: &[u64],
        before_snapshots: &mut BTreeMap<u64, LaneSnapshot>,
        working_lanes: &mut BTreeMap<u64, AutomationLane>,
    ) -> Result<Vec<(u64, u64)>, FollowEditError> {
        let (target_track_id, target_take_lane) = match operation {
            ClipEditOperation::Move {
                target_track_id,
                target_take_lane,
                ..
            }
            | ClipEditOperation::Copy {
                target_track_id,
                target_take_lane,
                ..
            } => (*target_track_id, *target_take_lane),
            _ => return Ok(Vec::new()),
        };
        let Some(dst_track) = target_track_id else {
            return Ok(Vec::new());
        };
        if dst_track == operation.track_id() && target_take_lane == operation.take_lane_index() {
            return Ok(Vec::new());
        }
        let mut pairs = Vec::new();
        for &src_id in target_lane_ids {
            let Some(src_lane) = self.lanes.get(&src_id) else {
                continue;
            };
            if let Some(dst_lane) = self.lanes.values().find(|cand| {
                cand.track_id == dst_track
                    && cand.parameter_id == src_lane.parameter_id
                    && cand.take_lane_index == target_take_lane
                    && cand.follow_enabled
            }) {
                if dst_lane.locked && self.config.respect_lane_lock {
                    return Err(FollowEditError::LaneLocked {
                        lane_id: dst_lane.lane_id,
                    });
                }
                let dst_id = dst_lane.lane_id;
                before_snapshots
                    .entry(dst_id)
                    .or_insert_with(|| LaneSnapshot::capture(dst_lane));
                working_lanes
                    .entry(dst_id)
                    .or_insert_with(|| dst_lane.clone());
                pairs.push((src_id, dst_id));
            }
        }
        Ok(pairs)
    }

    fn resolve_target_lanes(&self, operation: &ClipEditOperation) -> (Vec<u64>, Vec<u64>) {
        let track_id = operation.track_id();
        let op_take = operation.take_lane_index();
        let mut active = Vec::new();
        let mut skipped_locked = Vec::new();
        for (&lane_id, lane) in &self.lanes {
            if !lane.follow_enabled {
                continue;
            }
            let scope_match = match &self.config.take_lane_scope {
                TakeLaneScope::MainTrackOnly => {
                    lane.track_id == track_id && lane.take_lane_index.is_none()
                }
                TakeLaneScope::MatchedTakeLaneOnly => {
                    lane.track_id == track_id && lane.take_lane_index == op_take
                }
                TakeLaneScope::AllTrackLanes => lane.track_id == track_id,
                TakeLaneScope::ExplicitLaneSet(set) => set.contains(&lane_id),
            };
            if !scope_match {
                continue;
            }
            if lane.locked && self.config.respect_lane_lock {
                skipped_locked.push(lane_id);
            } else {
                active.push(lane_id);
            }
        }
        (active, skipped_locked)
    }
}

fn finalize_lane_audit(
    orig_lane: &AutomationLane,
    work_lane: &mut AutomationLane,
    guarded: &[TickRange],
    config: &AutomationFollowConfig,
    skip_crosstalk: bool,
    audits: &mut BTreeMap<u64, RampCrosstalkAudit>,
) -> Result<(), FollowEditError> {
    if config.prune_redundant_collinear {
        let _ = prune_lane_collinear_inner(work_lane, config.collinear_epsilon);
    }
    enforce_lane_capacity(work_lane, config.max_points_per_lane)?;
    let audit = if skip_crosstalk {
        RampCrosstalkAudit {
            lane_id: orig_lane.lane_id,
            probe_count: 0,
            max_exterior_deviation: 0.0,
            tolerance: config.crosstalk_tolerance,
            passed: true,
            guarded_intervals: guarded.to_vec(),
        }
    } else {
        audit_ramp_crosstalk(orig_lane, work_lane, guarded, config.crosstalk_tolerance)?
    };
    if config.enforce_crosstalk_gate && !audit.passed {
        return Err(FollowEditError::CrosstalkViolation {
            lane_id: orig_lane.lane_id,
            max_deviation_micro: (audit.max_exterior_deviation * 1_000_000.0).round() as u64,
            tolerance_micro: (audit.tolerance * 1_000_000.0).round() as u64,
        });
    }
    audits.insert(orig_lane.lane_id, audit);
    Ok(())
}

fn validate_operation(op: &ClipEditOperation) -> Result<(), FollowEditError> {
    match op {
        ClipEditOperation::Move {
            source_range,
            target_start,
            ..
        }
        | ClipEditOperation::Copy {
            source_range,
            target_start,
            ..
        } => {
            let _ = TickRange::new(source_range.start, source_range.end)?;
            let target_end = target_start.checked_add(source_range.len()).ok_or(
                FollowEditError::TickOutOfBounds {
                    tick: u64::MAX,
                    max_tick: MAX_TIMELINE_TICKS,
                },
            )?;
            let _ = TickRange::new(*target_start, target_end)?;
            Ok(())
        }
        ClipEditOperation::DuplicateRepeat {
            source_range,
            repeat_count,
            stride_ticks,
            ..
        } => {
            let _ = TickRange::new(source_range.start, source_range.end)?;
            if *repeat_count == 0 || *repeat_count > 256 {
                return Err(FollowEditError::InvalidRepeatCount {
                    repeat_count: *repeat_count,
                });
            }
            let stride = match *stride_ticks {
                Some(s) => s,
                None => source_range.len(),
            };
            if stride == 0 {
                return Err(FollowEditError::InvalidConfig {
                    reason: String::from("重复复制步长必须大于 0"),
                });
            }
            let last_start = source_range
                .start
                .checked_add(stride.saturating_mul(u64::from(*repeat_count)))
                .ok_or(FollowEditError::TickOutOfBounds {
                    tick: u64::MAX,
                    max_tick: MAX_TIMELINE_TICKS,
                })?;
            let last_end = last_start.checked_add(source_range.len()).ok_or(
                FollowEditError::TickOutOfBounds {
                    tick: u64::MAX,
                    max_tick: MAX_TIMELINE_TICKS,
                },
            )?;
            let _ = TickRange::new(last_start, last_end)?;
            Ok(())
        }
        ClipEditOperation::Delete { source_range, .. } => {
            let _ = TickRange::new(source_range.start, source_range.end)?;
            Ok(())
        }
        ClipEditOperation::TrimLeft {
            original_range,
            new_start,
            ..
        } => {
            let _ = TickRange::new(original_range.start, original_range.end)?;
            if *new_start >= original_range.end || *new_start > MAX_TIMELINE_TICKS {
                return Err(FollowEditError::InvalidTrimBounds {
                    original_start: original_range.start,
                    original_end: original_range.end,
                    requested: *new_start,
                });
            }
            Ok(())
        }
        ClipEditOperation::TrimRight {
            original_range,
            new_end,
            ..
        } => {
            let _ = TickRange::new(original_range.start, original_range.end)?;
            if *new_end <= original_range.start || *new_end > MAX_TIMELINE_TICKS {
                return Err(FollowEditError::InvalidTrimBounds {
                    original_start: original_range.start,
                    original_end: original_range.end,
                    requested: *new_end,
                });
            }
            Ok(())
        }
        ClipEditOperation::SplitAt {
            range, split_tick, ..
        } => {
            let _ = TickRange::new(range.start, range.end)?;
            if *split_tick <= range.start || *split_tick >= range.end {
                return Err(FollowEditError::InvalidSplitTick {
                    split_tick: *split_tick,
                    start: range.start,
                    end: range.end,
                });
            }
            Ok(())
        }
        ClipEditOperation::SlipContent {
            range,
            content_delta_ticks,
            ..
        } => {
            let _ = TickRange::new(range.start, range.end)?;
            let _ = apply_signed_delta(range.start, *content_delta_ticks)?;
            Ok(())
        }
    }
}

fn extract_slice(
    lane: &AutomationLane,
    range: TickRange,
) -> Result<ExtractedSlice, FollowEditError> {
    let left_value = lane.evaluate_at(range.start, BoundarySide::RightOfCut)?;
    let right_value = lane.evaluate_at(range.end, BoundarySide::LeftOfCut)?;
    let left_curve_in = lane.curve_shape_at(range.start);
    let mut inner_points = Vec::new();
    for pt in &lane.points {
        if range.contains_strictly(pt.tick)
            || (pt.tick == range.start && pt.side == BoundarySide::RightOfCut)
            || (pt.tick == range.end && pt.side == BoundarySide::LeftOfCut)
        {
            inner_points.push(pt.clone());
        }
    }
    Ok(ExtractedSlice {
        range,
        left_value,
        right_value,
        left_curve_in,
        inner_points,
    })
}

fn compute_boundary_placement(
    lane: &AutomationLane,
    cut_tick: u64,
    is_left: bool,
    mode: BoundaryAnchorMode,
) -> BoundaryPlacement {
    let zero_pair = if is_left {
        BoundaryPlacement {
            outer_tick: cut_tick,
            outer_side: BoundarySide::LeftOfCut,
            inner_tick: cut_tick,
            inner_side: BoundarySide::RightOfCut,
        }
    } else {
        BoundaryPlacement {
            outer_tick: cut_tick,
            outer_side: BoundarySide::RightOfCut,
            inner_tick: cut_tick,
            inner_side: BoundarySide::LeftOfCut,
        }
    };
    match mode {
        BoundaryAnchorMode::ZeroTickStepPair => zero_pair,
        BoundaryAnchorMode::SubTickGuardOffset { offset_ticks } => {
            if is_left && cut_tick >= offset_ticks {
                BoundaryPlacement {
                    outer_tick: cut_tick - offset_ticks,
                    outer_side: BoundarySide::Center,
                    inner_tick: cut_tick,
                    inner_side: BoundarySide::Center,
                }
            } else if !is_left && cut_tick.saturating_add(offset_ticks) <= MAX_TIMELINE_TICKS {
                BoundaryPlacement {
                    outer_tick: cut_tick + offset_ticks,
                    outer_side: BoundarySide::Center,
                    inner_tick: cut_tick,
                    inner_side: BoundarySide::Center,
                }
            } else {
                zero_pair
            }
        }
        BoundaryAnchorMode::AdaptiveGuard {
            preferred_offset_ticks,
        } => {
            let offset = preferred_offset_ticks.max(DEFAULT_GUARD_OFFSET_TICKS);
            if is_left {
                let prev_tick = lane
                    .points
                    .iter()
                    .rev()
                    .find(|p| p.tick < cut_tick)
                    .map(|p| p.tick);
                let has_room = cut_tick >= offset
                    && prev_tick.is_none_or(|pt| cut_tick.saturating_sub(pt) >= offset * 2);
                if has_room {
                    BoundaryPlacement {
                        outer_tick: cut_tick - offset,
                        outer_side: BoundarySide::Center,
                        inner_tick: cut_tick,
                        inner_side: BoundarySide::Center,
                    }
                } else {
                    zero_pair
                }
            } else {
                let next_tick = lane
                    .points
                    .iter()
                    .find(|p| p.tick > cut_tick)
                    .map(|p| p.tick);
                let has_room = cut_tick.saturating_add(offset) <= MAX_TIMELINE_TICKS
                    && next_tick.is_none_or(|nt| nt.saturating_sub(cut_tick) >= offset * 2);
                if has_room {
                    BoundaryPlacement {
                        outer_tick: cut_tick + offset,
                        outer_side: BoundarySide::Center,
                        inner_tick: cut_tick,
                        inner_side: BoundarySide::Center,
                    }
                } else {
                    zero_pair
                }
            }
        }
    }
}

fn apply_single_lane_operation(
    orig_lane: &AutomationLane,
    work_lane: &mut AutomationLane,
    operation: &ClipEditOperation,
    ctx: &mut EditContext<'_>,
) -> Result<Vec<TickRange>, FollowEditError> {
    match operation {
        ClipEditOperation::Move {
            source_range,
            target_start,
            ..
        } => {
            let dst_range = TickRange::new(
                *target_start,
                target_start.saturating_add(source_range.len()),
            )?;
            if *source_range == dst_range {
                return Ok(vec![*source_range]);
            }
            let slice = extract_slice(orig_lane, *source_range)?;
            apply_source_vacancy(work_lane, *source_range, ctx)?;
            apply_destination_paste(work_lane, &slice, dst_range, ctx)?;
            Ok(merge_intervals(vec![*source_range, dst_range]))
        }
        ClipEditOperation::Copy {
            source_range,
            target_start,
            ..
        } => {
            let dst_range = TickRange::new(
                *target_start,
                target_start.saturating_add(source_range.len()),
            )?;
            let slice = extract_slice(orig_lane, *source_range)?;
            apply_destination_paste(work_lane, &slice, dst_range, ctx)?;
            Ok(vec![dst_range])
        }
        ClipEditOperation::DuplicateRepeat {
            source_range,
            repeat_count,
            stride_ticks,
            ..
        } => {
            let slice = extract_slice(orig_lane, *source_range)?;
            let stride = match *stride_ticks {
                Some(s) => s,
                None => source_range.len(),
            };
            let mut intervals = Vec::with_capacity(*repeat_count as usize);
            for step in 1..=*repeat_count {
                let dst_start = source_range
                    .start
                    .saturating_add(stride.saturating_mul(u64::from(step)));
                let dst_range =
                    TickRange::new(dst_start, dst_start.saturating_add(source_range.len()))?;
                apply_destination_paste(work_lane, &slice, dst_range, ctx)?;
                intervals.push(dst_range);
            }
            Ok(merge_intervals(intervals))
        }
        ClipEditOperation::Delete {
            source_range,
            ripple_shift,
            ..
        } => {
            if *ripple_shift {
                apply_ripple_delete(work_lane, *source_range, ctx)?;
            } else {
                apply_source_vacancy(work_lane, *source_range, ctx)?;
            }
            Ok(vec![*source_range])
        }
        ClipEditOperation::TrimLeft {
            original_range,
            new_start,
            ..
        } => apply_trim(
            orig_lane,
            work_lane,
            *original_range,
            TickRange::new(*new_start, original_range.end)?,
            true,
            ctx,
        ),
        ClipEditOperation::TrimRight {
            original_range,
            new_end,
            ..
        } => apply_trim(
            orig_lane,
            work_lane,
            *original_range,
            TickRange::new(original_range.start, *new_end)?,
            false,
            ctx,
        ),
        ClipEditOperation::SplitAt {
            range, split_tick, ..
        } => {
            apply_split_anchor(work_lane, *split_tick, ctx)?;
            Ok(vec![*range])
        }
        ClipEditOperation::SlipContent {
            range,
            content_delta_ticks,
            ..
        } => {
            apply_slip_content(orig_lane, work_lane, *range, *content_delta_ticks, ctx)?;
            Ok(vec![*range])
        }
    }
}

fn apply_source_vacancy(
    lane: &mut AutomationLane,
    range: TickRange,
    ctx: &mut EditContext<'_>,
) -> Result<(), FollowEditError> {
    if ctx.config.source_vacancy_policy == SourceVacancyPolicy::PreserveUnderlying {
        return Ok(());
    }
    let left_place = compute_boundary_placement(lane, range.start, true, ctx.config.anchor_mode);
    let right_place = compute_boundary_placement(lane, range.end, false, ctx.config.anchor_mode);

    let left_outer_val = lane.evaluate_at(left_place.outer_tick, BoundarySide::LeftOfCut)?;
    let right_outer_val = lane.evaluate_at(right_place.outer_tick, BoundarySide::RightOfCut)?;
    let right_outer_curve = lane.curve_shape_at(right_place.outer_tick);

    let mut kept = Vec::with_capacity(lane.points.len());
    for pt in lane.points.drain(..) {
        let remove = range.contains_strictly(pt.tick)
            || (pt.tick == range.start && pt.side != BoundarySide::LeftOfCut)
            || (pt.tick == range.end && pt.side != BoundarySide::RightOfCut);
        if remove {
            ctx.removed_points.insert(pt.id);
        } else {
            kept.push(pt);
        }
    }
    lane.points = kept;

    let left_outer_curve = match ctx.config.source_vacancy_policy {
        SourceVacancyPolicy::LinearBridge => CurveShape::Linear,
        _ => CurveShape::StepHold,
    };
    ctx.push_anchor(
        lane,
        left_place.outer_tick,
        left_place.outer_side,
        left_outer_val,
        left_outer_curve,
        AnchorRole::BoundaryLeftOuter,
    );

    let (li_val, ri_val) = match ctx.config.source_vacancy_policy {
        SourceVacancyPolicy::HoldBoundaryLevel => (left_outer_val, left_outer_val),
        SourceVacancyPolicy::ResetToDefault => (lane.default_value, lane.default_value),
        SourceVacancyPolicy::LinearBridge => (left_outer_val, right_outer_val),
        SourceVacancyPolicy::PreserveUnderlying => (left_outer_val, right_outer_val),
    };
    ctx.push_anchor(
        lane,
        left_place.inner_tick,
        left_place.inner_side,
        li_val,
        CurveShape::Linear,
        AnchorRole::SourceClearGuard,
    );
    ctx.push_anchor(
        lane,
        right_place.inner_tick,
        right_place.inner_side,
        ri_val,
        CurveShape::StepHold,
        AnchorRole::SourceClearGuard,
    );
    ctx.push_anchor(
        lane,
        right_place.outer_tick,
        right_place.outer_side,
        right_outer_val,
        right_outer_curve,
        AnchorRole::BoundaryRightOuter,
    );

    lane.sort_and_normalize();
    Ok(())
}

fn apply_destination_paste(
    lane: &mut AutomationLane,
    slice: &ExtractedSlice,
    dst_range: TickRange,
    ctx: &mut EditContext<'_>,
) -> Result<(), FollowEditError> {
    let existing_count = lane
        .points
        .iter()
        .filter(|pt| dst_range.contains_strictly(pt.tick))
        .count();
    if ctx.config.overwrite_policy == DestinationOverwritePolicy::RejectOnConflict
        && existing_count > 0
    {
        return Err(FollowEditError::DestinationConflict {
            lane_id: lane.lane_id,
            conflict_count: existing_count,
            start: dst_range.start,
            end: dst_range.end,
        });
    }

    let left_place =
        compute_boundary_placement(lane, dst_range.start, true, ctx.config.anchor_mode);
    let right_place =
        compute_boundary_placement(lane, dst_range.end, false, ctx.config.anchor_mode);
    let dst_left_outer_val = lane.evaluate_at(left_place.outer_tick, BoundarySide::LeftOfCut)?;
    let dst_right_outer_val = lane.evaluate_at(right_place.outer_tick, BoundarySide::RightOfCut)?;
    let dst_right_outer_curve = lane.curve_shape_at(right_place.outer_tick);
    let pre_paste_lane = lane.clone();

    let delta = (dst_range.start as i64) - (slice.range.start as i64);
    let mut incoming_inner = Vec::with_capacity(slice.inner_points.len());
    for pt in &slice.inner_points {
        if pt.tick == slice.range.start || pt.tick == slice.range.end {
            continue;
        }
        let shifted_tick = apply_signed_delta(pt.tick, delta)?;
        let new_id = ctx.alloc_id();
        incoming_inner.push(AutomationPoint::new(
            new_id,
            shifted_tick,
            BoundarySide::Center,
            pt.value.clamp(lane.value_min, lane.value_max),
            pt.curve_out,
            pt.role,
            ctx.tx_id,
        ));
    }

    let mut kept = Vec::with_capacity(lane.points.len());
    for pt in lane.points.drain(..) {
        let inside_dst = dst_range.contains_strictly(pt.tick)
            || (pt.tick == dst_range.start && pt.side != BoundarySide::LeftOfCut)
            || (pt.tick == dst_range.end && pt.side != BoundarySide::RightOfCut);
        if !inside_dst {
            kept.push(pt);
            continue;
        }
        let drop_pt = match ctx.config.overwrite_policy {
            DestinationOverwritePolicy::ReplaceRange
            | DestinationOverwritePolicy::CrossfadeBlend { .. }
            | DestinationOverwritePolicy::RejectOnConflict => true,
            DestinationOverwritePolicy::MergePreferIncoming => {
                pt.tick == dst_range.start
                    || pt.tick == dst_range.end
                    || incoming_inner
                        .iter()
                        .any(|inc| inc.tick.abs_diff(pt.tick) <= ctx.config.dedup_window_ticks)
            }
            DestinationOverwritePolicy::MergePreferExisting => {
                pt.tick == dst_range.start || pt.tick == dst_range.end
            }
        };
        if drop_pt {
            ctx.removed_points.insert(pt.id);
        } else {
            kept.push(pt);
        }
    }
    lane.points = kept;

    ctx.push_anchor(
        lane,
        left_place.outer_tick,
        left_place.outer_side,
        dst_left_outer_val,
        CurveShape::StepHold,
        AnchorRole::BoundaryLeftOuter,
    );

    let clamped_left_in = slice.left_value.clamp(lane.value_min, lane.value_max);
    let clamped_right_in = slice.right_value.clamp(lane.value_min, lane.value_max);
    let left_inner_val = match ctx.config.overwrite_policy {
        DestinationOverwritePolicy::CrossfadeBlend { fade_in_ticks, .. } if fade_in_ticks > 0 => {
            dst_left_outer_val
        }
        _ => clamped_left_in,
    };
    let right_inner_val = match ctx.config.overwrite_policy {
        DestinationOverwritePolicy::CrossfadeBlend { fade_out_ticks, .. } if fade_out_ticks > 0 => {
            dst_right_outer_val
        }
        _ => clamped_right_in,
    };

    ctx.push_anchor(
        lane,
        left_place.inner_tick,
        left_place.inner_side,
        left_inner_val,
        slice.left_curve_in,
        AnchorRole::BoundaryLeftInner,
    );

    match ctx.config.overwrite_policy {
        DestinationOverwritePolicy::MergePreferExisting => {
            let existing_ticks: Vec<u64> = lane
                .points
                .iter()
                .filter(|p| dst_range.contains_strictly(p.tick))
                .map(|p| p.tick)
                .collect();
            for inc in incoming_inner {
                if !existing_ticks
                    .iter()
                    .any(|&et| et.abs_diff(inc.tick) <= ctx.config.dedup_window_ticks)
                {
                    lane.points.push(inc);
                }
            }
        }
        DestinationOverwritePolicy::CrossfadeBlend {
            fade_in_ticks,
            fade_out_ticks,
            steps,
        } => {
            let span = dst_range.len();
            let eff_in = fade_in_ticks.min(span / 2);
            let eff_out = fade_out_ticks.min(span - eff_in);
            let incoming_lane = build_temp_slice_lane(lane, slice, dst_range)?;
            if eff_in > 0 {
                for s in 1..=steps {
                    let frac = f64::from(s) / f64::from(steps);
                    let tick = dst_range.start + ((eff_in as f64) * frac).round() as u64;
                    if dst_range.contains_strictly(tick) {
                        let old_v = pre_paste_lane.evaluate_at(tick, BoundarySide::Center)?;
                        let new_v = incoming_lane.evaluate_at(tick, BoundarySide::Center)?;
                        let blended = (old_v * (1.0 - frac) + new_v * frac)
                            .clamp(lane.value_min, lane.value_max);
                        ctx.push_anchor(
                            lane,
                            tick,
                            BoundarySide::Center,
                            blended,
                            CurveShape::Linear,
                            AnchorRole::CrossfadeBlendPoint,
                        );
                    }
                }
            }
            let mid_start = dst_range.start.saturating_add(eff_in);
            let mid_end = dst_range.end.saturating_sub(eff_out);
            for inc in incoming_inner {
                if inc.tick > mid_start && inc.tick < mid_end {
                    lane.points.push(inc);
                }
            }
            if eff_out > 0 {
                for s in 0..steps {
                    let frac = f64::from(s) / f64::from(steps);
                    let tick = mid_end + ((eff_out as f64) * frac).round() as u64;
                    if dst_range.contains_strictly(tick) {
                        let old_v = pre_paste_lane.evaluate_at(tick, BoundarySide::Center)?;
                        let new_v = incoming_lane.evaluate_at(tick, BoundarySide::Center)?;
                        let blended = (new_v * (1.0 - frac) + old_v * frac)
                            .clamp(lane.value_min, lane.value_max);
                        ctx.push_anchor(
                            lane,
                            tick,
                            BoundarySide::Center,
                            blended,
                            CurveShape::Linear,
                            AnchorRole::CrossfadeBlendPoint,
                        );
                    }
                }
            }
        }
        DestinationOverwritePolicy::ReplaceRange
        | DestinationOverwritePolicy::MergePreferIncoming
        | DestinationOverwritePolicy::RejectOnConflict => {
            lane.points.extend(incoming_inner);
        }
    }

    ctx.push_anchor(
        lane,
        right_place.inner_tick,
        right_place.inner_side,
        right_inner_val,
        CurveShape::StepHold,
        AnchorRole::BoundaryRightInner,
    );
    ctx.push_anchor(
        lane,
        right_place.outer_tick,
        right_place.outer_side,
        dst_right_outer_val,
        dst_right_outer_curve,
        AnchorRole::BoundaryRightOuter,
    );
    lane.sort_and_normalize();
    Ok(())
}

fn build_temp_slice_lane(
    template: &AutomationLane,
    slice: &ExtractedSlice,
    dst_range: TickRange,
) -> Result<AutomationLane, FollowEditError> {
    let mut temp = AutomationLane::new(
        template.lane_id,
        template.parameter_id,
        template.track_id,
        template.take_lane_index,
        template.default_value,
        template.value_min,
        template.value_max,
    )?;
    let delta = (dst_range.start as i64) - (slice.range.start as i64);
    let mut seq = 1u64;
    temp.points.push(AutomationPoint::new(
        seq,
        dst_range.start,
        BoundarySide::Center,
        slice
            .left_value
            .clamp(template.value_min, template.value_max),
        slice.left_curve_in,
        AnchorRole::BoundaryLeftInner,
        0,
    ));
    seq += 1;
    for pt in &slice.inner_points {
        if pt.tick == slice.range.start || pt.tick == slice.range.end {
            continue;
        }
        temp.points.push(AutomationPoint::new(
            seq,
            apply_signed_delta(pt.tick, delta)?,
            BoundarySide::Center,
            pt.value.clamp(template.value_min, template.value_max),
            pt.curve_out,
            pt.role,
            0,
        ));
        seq += 1;
    }
    temp.points.push(AutomationPoint::new(
        seq,
        dst_range.end,
        BoundarySide::Center,
        slice
            .right_value
            .clamp(template.value_min, template.value_max),
        CurveShape::Linear,
        AnchorRole::BoundaryRightInner,
        0,
    ));
    temp.sort_and_normalize();
    Ok(temp)
}

fn apply_ripple_delete(
    lane: &mut AutomationLane,
    range: TickRange,
    ctx: &mut EditContext<'_>,
) -> Result<(), FollowEditError> {
    let left_val = lane.evaluate_at(range.start, BoundarySide::LeftOfCut)?;
    let right_val = lane.evaluate_at(range.end, BoundarySide::RightOfCut)?;
    let right_curve = lane.curve_shape_at(range.end);
    let gap = range.len();

    let mut kept = Vec::with_capacity(lane.points.len());
    for mut pt in lane.points.drain(..) {
        if range.contains_strictly(pt.tick)
            || (pt.tick == range.start && pt.side != BoundarySide::LeftOfCut)
            || (pt.tick == range.end && pt.side != BoundarySide::RightOfCut)
        {
            ctx.removed_points.insert(pt.id);
        } else if pt.tick >= range.end {
            pt.tick = pt.tick.saturating_sub(gap);
            kept.push(pt);
        } else {
            kept.push(pt);
        }
    }
    lane.points = kept;

    let place = compute_boundary_placement(lane, range.start, true, ctx.config.anchor_mode);
    ctx.push_anchor(
        lane,
        place.outer_tick,
        place.outer_side,
        left_val,
        CurveShape::StepHold,
        AnchorRole::BoundaryLeftOuter,
    );
    ctx.push_anchor(
        lane,
        place.inner_tick,
        place.inner_side,
        right_val,
        right_curve,
        AnchorRole::BoundaryRightOuter,
    );
    lane.sort_and_normalize();
    Ok(())
}

fn apply_trim(
    orig_lane: &AutomationLane,
    work_lane: &mut AutomationLane,
    old_range: TickRange,
    new_range: TickRange,
    is_left: bool,
    ctx: &mut EditContext<'_>,
) -> Result<Vec<TickRange>, FollowEditError> {
    if old_range == new_range {
        return Ok(vec![old_range]);
    }
    let outer = TickRange::new(
        old_range.start.min(new_range.start),
        old_range.end.max(new_range.end),
    )?;
    match ctx.config.trim_policy {
        TrimFollowPolicy::AnchorOnlyPreserveOutside => {
            let cut = if is_left {
                new_range.start
            } else {
                new_range.end
            };
            apply_split_anchor(work_lane, cut, ctx)?;
            Ok(vec![outer])
        }
        TrimFollowPolicy::CropAndAnchor => {
            if is_left {
                if new_range.start > old_range.start {
                    let cropped = TickRange::new(old_range.start, new_range.start)?;
                    apply_source_vacancy(work_lane, cropped, ctx)?;
                    Ok(vec![cropped])
                } else {
                    let extended = TickRange::new(new_range.start, old_range.start)?;
                    let edge_val =
                        orig_lane.evaluate_at(old_range.start, BoundarySide::RightOfCut)?;
                    let ext_slice = ExtractedSlice {
                        range: extended,
                        left_value: edge_val,
                        right_value: edge_val,
                        left_curve_in: CurveShape::Linear,
                        inner_points: Vec::new(),
                    };
                    apply_destination_paste(work_lane, &ext_slice, extended, ctx)?;
                    Ok(vec![extended])
                }
            } else if new_range.end < old_range.end {
                let cropped = TickRange::new(new_range.end, old_range.end)?;
                apply_source_vacancy(work_lane, cropped, ctx)?;
                Ok(vec![cropped])
            } else {
                let extended = TickRange::new(old_range.end, new_range.end)?;
                let edge_val = orig_lane.evaluate_at(old_range.end, BoundarySide::LeftOfCut)?;
                let ext_slice = ExtractedSlice {
                    range: extended,
                    left_value: edge_val,
                    right_value: edge_val,
                    left_curve_in: CurveShape::Linear,
                    inner_points: Vec::new(),
                };
                apply_destination_paste(work_lane, &ext_slice, extended, ctx)?;
                Ok(vec![extended])
            }
        }
        TrimFollowPolicy::ScaleProportionally => {
            let slice = extract_slice(orig_lane, old_range)?;
            let old_len = old_range.len() as f64;
            let new_len = new_range.len() as f64;
            let mut rescaled_inner = Vec::with_capacity(slice.inner_points.len());
            for pt in &slice.inner_points {
                if pt.tick <= old_range.start || pt.tick >= old_range.end {
                    continue;
                }
                let ratio = ((pt.tick - old_range.start) as f64) / old_len;
                let mapped = new_range.start + (ratio * new_len).round() as u64;
                if new_range.contains_strictly(mapped) {
                    let mut cloned = pt.clone();
                    cloned.tick = mapped;
                    rescaled_inner.push(cloned);
                }
            }
            let rescaled_slice = ExtractedSlice {
                range: new_range,
                left_value: slice.left_value,
                right_value: slice.right_value,
                left_curve_in: slice.left_curve_in,
                inner_points: rescaled_inner,
            };
            if new_range.start > old_range.start {
                let vacated = TickRange::new(old_range.start, new_range.start)?;
                apply_source_vacancy(work_lane, vacated, ctx)?;
            }
            if new_range.end < old_range.end {
                let vacated = TickRange::new(new_range.end, old_range.end)?;
                apply_source_vacancy(work_lane, vacated, ctx)?;
            }
            apply_destination_paste(work_lane, &rescaled_slice, new_range, ctx)?;
            Ok(vec![outer])
        }
    }
}

fn apply_split_anchor(
    lane: &mut AutomationLane,
    split_tick: u64,
    ctx: &mut EditContext<'_>,
) -> Result<(), FollowEditError> {
    let left_val = lane.evaluate_at(split_tick, BoundarySide::LeftOfCut)?;
    let right_val = lane.evaluate_at(split_tick, BoundarySide::RightOfCut)?;
    let out_curve = lane.curve_shape_at(split_tick);

    match ctx.config.anchor_mode {
        BoundaryAnchorMode::ZeroTickStepPair => {
            ctx.push_anchor(
                lane,
                split_tick,
                BoundarySide::LeftOfCut,
                left_val,
                CurveShape::StepHold,
                AnchorRole::TrimCutGuard,
            );
            ctx.push_anchor(
                lane,
                split_tick,
                BoundarySide::RightOfCut,
                right_val,
                out_curve,
                AnchorRole::TrimCutGuard,
            );
        }
        BoundaryAnchorMode::SubTickGuardOffset { offset_ticks }
        | BoundaryAnchorMode::AdaptiveGuard {
            preferred_offset_ticks: offset_ticks,
        } => {
            ctx.push_anchor(
                lane,
                split_tick,
                BoundarySide::Center,
                right_val,
                out_curve,
                AnchorRole::TrimCutGuard,
            );
            if split_tick >= offset_ticks {
                let pre_tick = split_tick - offset_ticks;
                let pre_val = lane.evaluate_at(pre_tick, BoundarySide::Center)?;
                ctx.push_anchor(
                    lane,
                    pre_tick,
                    BoundarySide::Center,
                    pre_val,
                    CurveShape::Linear,
                    AnchorRole::TrimCutGuard,
                );
            }
        }
    }
    lane.sort_and_normalize();
    Ok(())
}

fn apply_slip_content(
    orig_lane: &AutomationLane,
    work_lane: &mut AutomationLane,
    range: TickRange,
    content_delta_ticks: i64,
    ctx: &mut EditContext<'_>,
) -> Result<(), FollowEditError> {
    if content_delta_ticks == 0 {
        return Ok(());
    }
    let left_sample = match apply_signed_delta(range.start, -content_delta_ticks) {
        Ok(t) => t.min(MAX_TIMELINE_TICKS),
        Err(_) => 0,
    };
    let right_sample = match apply_signed_delta(range.end, -content_delta_ticks) {
        Ok(t) => t.min(MAX_TIMELINE_TICKS),
        Err(_) => 0,
    };
    let new_left_val = orig_lane.evaluate_at(left_sample, BoundarySide::Center)?;
    let new_right_val = orig_lane.evaluate_at(right_sample, BoundarySide::Center)?;
    let left_curve = orig_lane.curve_shape_at(left_sample);

    let mut shifted_inner = Vec::new();
    for pt in &orig_lane.points {
        if let Ok(dst_tick) = apply_signed_delta(pt.tick, content_delta_ticks)
            && range.contains_strictly(dst_tick)
        {
            let mut cloned = pt.clone();
            cloned.tick = dst_tick;
            shifted_inner.push(cloned);
        }
    }
    let slipped_slice = ExtractedSlice {
        range,
        left_value: new_left_val,
        right_value: new_right_val,
        left_curve_in: left_curve,
        inner_points: shifted_inner,
    };
    let mut replace_cfg = ctx.config.clone();
    replace_cfg.overwrite_policy = DestinationOverwritePolicy::ReplaceRange;
    let mut slip_ctx = EditContext {
        config: &replace_cfg,
        tx_id: ctx.tx_id,
        next_pt_id: ctx.next_pt_id,
        inserted_anchors: ctx.inserted_anchors,
        removed_points: ctx.removed_points,
    };
    apply_destination_paste(work_lane, &slipped_slice, range, &mut slip_ctx)
}

fn enforce_lane_capacity(lane: &AutomationLane, limit: usize) -> Result<(), FollowEditError> {
    if lane.points.len() > limit {
        return Err(FollowEditError::PointCapacityExceeded {
            lane_id: lane.lane_id,
            current: lane.points.len(),
            limit,
        });
    }
    Ok(())
}

fn merge_intervals(mut intervals: Vec<TickRange>) -> Vec<TickRange> {
    if intervals.is_empty() {
        return intervals;
    }
    intervals.sort();
    let mut merged: Vec<TickRange> = Vec::with_capacity(intervals.len());
    for r in intervals {
        if let Some(last) = merged.last_mut()
            && r.start <= last.end
        {
            if r.end > last.end {
                last.end = r.end;
            }
        } else {
            merged.push(r);
        }
    }
    merged
}

pub fn audit_ramp_crosstalk(
    before: &AutomationLane,
    after: &AutomationLane,
    edited_intervals: &[TickRange],
    tolerance: f64,
) -> Result<RampCrosstalkAudit, FollowEditError> {
    let guarded = merge_intervals(edited_intervals.to_vec());
    let mut probes = BTreeSet::new();

    for pt in &before.points {
        probes.insert(pt.tick);
        if pt.tick > 1 {
            probes.insert(pt.tick - 1);
        }
        if pt.tick + 1 <= MAX_TIMELINE_TICKS {
            probes.insert(pt.tick + 1);
        }
    }
    for r in &guarded {
        for offset in [2u64, 16, 120] {
            if r.start >= offset {
                probes.insert(r.start - offset);
            }
            if r.end + offset <= MAX_TIMELINE_TICKS {
                probes.insert(r.end + offset);
            }
        }
    }

    let mut max_dev = 0.0_f64;
    let mut probe_count = 0usize;
    for tick in probes {
        let inside_or_edge = guarded.iter().any(|r| {
            tick >= r.start.saturating_sub(DEFAULT_GUARD_OFFSET_TICKS)
                && tick <= r.end.saturating_add(DEFAULT_GUARD_OFFSET_TICKS)
        });
        if inside_or_edge {
            continue;
        }
        let v_before = before.evaluate_at(tick, BoundarySide::Center)?;
        let v_after = after.evaluate_at(tick, BoundarySide::Center)?;
        let dev = (v_before - v_after).abs();
        if dev > max_dev {
            max_dev = dev;
        }
        probe_count += 1;
    }

    Ok(RampCrosstalkAudit {
        lane_id: before.lane_id,
        probe_count,
        max_exterior_deviation: max_dev,
        tolerance,
        passed: max_dev <= tolerance,
        guarded_intervals: guarded,
    })
}

fn prune_lane_collinear_inner(lane: &mut AutomationLane, epsilon: f64) -> usize {
    if lane.points.len() <= 2 {
        return 0;
    }
    let mut result: Vec<AutomationPoint> = Vec::with_capacity(lane.points.len());
    result.push(lane.points[0].clone());
    let mut removed = 0usize;

    for idx in 1..(lane.points.len() - 1) {
        let Some(prev) = result.last() else {
            continue;
        };
        let curr = &lane.points[idx];
        let next = &lane.points[idx + 1];

        let protected = curr.role.is_boundary_anchor()
            || prev.tick == curr.tick
            || curr.tick == next.tick
            || prev.curve_out != CurveShape::Linear
            || curr.curve_out != CurveShape::Linear;
        if protected {
            result.push(curr.clone());
            continue;
        }

        let span = (next.tick - prev.tick) as f64;
        let rel = (curr.tick - prev.tick) as f64;
        let interp = prev.value + (next.value - prev.value) * (rel / span);
        if (curr.value - interp).abs() <= epsilon {
            removed += 1;
        } else {
            result.push(curr.clone());
        }
    }
    if let Some(last) = lane.points.last() {
        result.push(last.clone());
    }
    lane.points = result;
    removed
}

pub fn summarize_outcome_zh(outcome: &FollowEditOutcome) -> String {
    let all_ok = outcome.crosstalk_audits.values().all(|a| a.passed);
    let audit_tag = if all_ok {
        "零斜坡串扰通过"
    } else {
        "存在斜坡串扰告警"
    };
    format!(
        "事务 #{} 完成：影响 {} 条轨道（跳过锁定 {} 条），插入 {} 个边界锚点，清理 {} 个旧点，隔离审计：{}。",
        outcome.transaction_id,
        outcome.affected_lane_ids.len(),
        outcome.skipped_locked_lane_ids.len(),
        outcome.inserted_anchor_count,
        outcome.removed_point_count,
        audit_tag
    )
}
