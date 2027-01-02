use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

fn fnv1a_init() -> u64 {
    0xcbf29ce484222325
}

fn fnv1a_byte(mut hash: u64, byte: u8) -> u64 {
    hash ^= u64::from(byte);
    hash.wrapping_mul(0x00000100000001b3)
}

fn fnv1a_bytes(hash: u64, bytes: &[u8]) -> u64 {
    let mut current = hash;
    for byte in bytes {
        current = fnv1a_byte(current, *byte);
    }
    current
}

fn fnv1a_u64(hash: u64, value: u64) -> u64 {
    fnv1a_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_bytes(hash, &normalized.to_bits().to_le_bytes())
}

#[derive(Clone, Debug, PartialEq)]
pub enum TrimCoalesceError {
    InvalidTrackId,
    InvalidLaneId,
    InvalidPassId,
    InvalidRegionId,
    InvalidSampleRate {
        rate: u32,
    },
    NonFiniteValue {
        context: String,
    },
    ValueOutOfRange {
        context: String,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidRange {
        start: u64,
        end: u64,
    },
    InvalidPolicy {
        reason: String,
    },
    DuplicateLane {
        lane_id: u64,
    },
    LaneNotFound {
        lane_id: u64,
    },
    DuplicatePass {
        pass_id: u64,
    },
    PassNotFound {
        pass_id: u64,
    },
    PassLaneMismatch {
        pass_id: u64,
        expected_lane: u64,
        actual_lane: u64,
    },
    InvalidModeForTrim {
        mode: AutomationMode,
    },
    EmptyPassPoints {
        pass_id: u64,
    },
    UnsortedPoints {
        context: String,
    },
    OutputBudgetExceeded {
        actual: usize,
        limit: usize,
    },
    NoUndoSnapshot,
    NoRedoSnapshot,
    ChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    InvariantViolation {
        reason: String,
    },
}

impl fmt::Display for TrimCoalesceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTrackId => write!(f, "轨道标识不能为 0"),
            Self::InvalidLaneId => write!(f, "自动化通道标识不能为 0"),
            Self::InvalidPassId => write!(f, "微调录制遍次标识不能为 0"),
            Self::InvalidRegionId => write!(f, "区间标识不能为 0"),
            Self::InvalidSampleRate { rate } => {
                write!(f, "采样率无效：{rate} Hz，必须位于 8000 至 384000 Hz 之间")
            }
            Self::NonFiniteValue { context } => {
                write!(f, "检测到非有限浮点数值（NaN 或无穷大）：{context}")
            }
            Self::ValueOutOfRange {
                context,
                value,
                min,
                max,
            } => {
                write!(
                    f,
                    "数值超出允许范围（{context}）：当前 {value}，允许范围 [{min}, {max}]"
                )
            }
            Self::InvalidRange { start, end } => {
                write!(f, "时间区间无效：起始采样刻 {start} 大于结束采样刻 {end}")
            }
            Self::InvalidPolicy { reason } => write!(f, "合并策略配置无效：{reason}"),
            Self::DuplicateLane { lane_id } => {
                write!(f, "自动化通道已存在，不能重复注册：{lane_id}")
            }
            Self::LaneNotFound { lane_id } => write!(f, "未找到指定自动化通道：{lane_id}"),
            Self::DuplicatePass { pass_id } => {
                write!(f, "微调录制遍次已存在，不能重复添加：{pass_id}")
            }
            Self::PassNotFound { pass_id } => write!(f, "未找到指定微调录制遍次：{pass_id}"),
            Self::PassLaneMismatch {
                pass_id,
                expected_lane,
                actual_lane,
            } => {
                write!(
                    f,
                    "微调遍次 {pass_id} 归属通道不匹配：期望 {expected_lane}，实际 {actual_lane}"
                )
            }
            Self::InvalidModeForTrim { mode } => {
                write!(f, "当前自动化模式不支持作为相对微调层合并：{mode:?}")
            }
            Self::EmptyPassPoints { pass_id } => {
                write!(f, "微调录制遍次 {pass_id} 不包含任何有效控制点")
            }
            Self::UnsortedPoints { context } => {
                write!(f, "控制点时间序列未按单调递增排列：{context}")
            }
            Self::OutputBudgetExceeded { actual, limit } => {
                write!(f, "合并结果控制点数量超出预算：实际 {actual}，上限 {limit}")
            }
            Self::NoUndoSnapshot => write!(f, "当前没有可撤销的合并快照"),
            Self::NoRedoSnapshot => write!(f, "当前没有可重做的合并快照"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "快照校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}"
                )
            }
            Self::InvariantViolation { reason } => write!(f, "数据不变量校验失败：{reason}"),
        }
    }
}

impl Error for TrimCoalesceError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct TrackId(u64);

impl TrackId {
    pub fn new(raw: u64) -> Result<Self, TrimCoalesceError> {
        if raw == 0 {
            return Err(TrimCoalesceError::InvalidTrackId);
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct LaneId(u64);

impl LaneId {
    pub fn new(raw: u64) -> Result<Self, TrimCoalesceError> {
        if raw == 0 {
            return Err(TrimCoalesceError::InvalidLaneId);
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PassId(u64);

impl PassId {
    pub fn new(raw: u64) -> Result<Self, TrimCoalesceError> {
        if raw == 0 {
            return Err(TrimCoalesceError::InvalidPassId);
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RegionId(u64);

impl RegionId {
    pub fn new(raw: u64) -> Result<Self, TrimCoalesceError> {
        if raw == 0 {
            return Err(TrimCoalesceError::InvalidRegionId);
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SampleTick(pub u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NormalizedValue(f64);

impl NormalizedValue {
    pub fn new(raw: f64) -> Result<Self, TrimCoalesceError> {
        if !raw.is_finite() {
            return Err(TrimCoalesceError::NonFiniteValue {
                context: String::from("归一化参数值"),
            });
        }
        if !(0.0..=1.0).contains(&raw) {
            return Err(TrimCoalesceError::ValueOutOfRange {
                context: String::from("归一化参数值"),
                value: raw,
                min: 0.0,
                max: 1.0,
            });
        }
        Ok(Self(if raw == 0.0 { 0.0 } else { raw }))
    }

    pub fn clamped(raw: f64) -> (Self, bool, bool) {
        if !raw.is_finite() {
            return (Self(0.0), true, false);
        }
        if raw < 0.0 {
            (Self(0.0), true, false)
        } else if raw > 1.0 {
            (Self(1.0), false, true)
        } else {
            (Self(if raw == 0.0 { 0.0 } else { raw }), false, false)
        }
    }

    pub fn get(self) -> f64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum AutomationMode {
    Read,
    Touch,
    Latch,
    Write,
    TrimTouch,
    TrimLatch,
    TrimWrite,
    Preview,
}

impl AutomationMode {
    pub fn is_trim_mode(self) -> bool {
        matches!(self, Self::TrimTouch | Self::TrimLatch | Self::TrimWrite)
    }

    pub fn is_touch_return(self) -> bool {
        matches!(self, Self::Touch | Self::TrimTouch)
    }

    pub fn is_latch_hold(self) -> bool {
        matches!(self, Self::Latch | Self::TrimLatch)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CurveShape {
    Hold,
    Linear,
    FastStart,
    SlowStart,
    SCurve,
}

impl CurveShape {
    fn tag(self) -> u8 {
        match self {
            Self::Hold => 0,
            Self::Linear => 1,
            Self::FastStart => 2,
            Self::SlowStart => 3,
            Self::SCurve => 4,
        }
    }

    pub fn evaluate_ratio(self, t: f64) -> f64 {
        let x = t.clamp(0.0, 1.0);
        match self {
            Self::Hold => {
                if x >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => x,
            Self::FastStart => 1.0 - (1.0 - x) * (1.0 - x),
            Self::SlowStart => x * x,
            Self::SCurve => x * x * (3.0 - 2.0 * x),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ParameterDomain {
    Linear,
    DecibelGain { min_db_x10: i32, max_db_x10: i32 },
    BipolarPan,
    SteppedDiscrete { steps: u32 },
}

impl ParameterDomain {
    fn tag(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::DecibelGain { .. } => 1,
            Self::BipolarPan => 2,
            Self::SteppedDiscrete { .. } => 3,
        }
    }

    pub fn quantize(self, value: f64) -> f64 {
        let clamped = value.clamp(0.0, 1.0);
        match self {
            Self::SteppedDiscrete { steps } if steps > 1 => {
                let max_index = f64::from(steps - 1);
                (clamped * max_index).round() / max_index
            }
            _ => clamped,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TrimCombineRule {
    Additive,
    MultiplicativeCentered,
    DecibelAdditive,
}

impl TrimCombineRule {
    pub fn apply(self, base: f64, offset: f64, domain: ParameterDomain) -> f64 {
        match self {
            Self::Additive => base + offset,
            Self::MultiplicativeCentered => {
                let factor = (1.0 + offset).max(0.0);
                let centered = base - 0.5;
                0.5 + centered * factor
            }
            Self::DecibelAdditive => {
                if let ParameterDomain::DecibelGain {
                    min_db_x10,
                    max_db_x10,
                } = domain
                {
                    let min_db = f64::from(min_db_x10) / 10.0;
                    let max_db = f64::from(max_db_x10) / 10.0;
                    let span = max_db - min_db;
                    if span <= 0.0 {
                        base + offset
                    } else {
                        let base_db = min_db + base * span;
                        let delta_db = offset * span;
                        ((base_db + delta_db) - min_db) / span
                    }
                } else {
                    base + offset
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OverlapStrategy {
    StackAdditive,
    LatestPassWins,
    MaxMagnitudeWins,
    Average,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum CoalesceScope {
    FullLane,
    TimeRange { start: SampleTick, end: SampleTick },
    SelectedPasses(BTreeSet<PassId>),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BoundaryReturnPolicy {
    PunchSnap,
    GlideReturn { glide_ticks: u64 },
    PreserveTail,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoalescePolicy {
    pub scope: CoalesceScope,
    pub overlap_strategy: OverlapStrategy,
    pub boundary_policy: BoundaryReturnPolicy,
    pub epsilon: f64,
    pub min_step_ticks: u64,
    pub curve_sample_step_ticks: u64,
    pub clamp_to_unit: bool,
    pub preserve_locked_points: bool,
    pub preserve_base_anchors: bool,
    pub max_output_points: usize,
    pub dry_run: bool,
}

impl Default for CoalescePolicy {
    fn default() -> Self {
        Self {
            scope: CoalesceScope::FullLane,
            overlap_strategy: OverlapStrategy::StackAdditive,
            boundary_policy: BoundaryReturnPolicy::PunchSnap,
            epsilon: 1e-5,
            min_step_ticks: 0,
            curve_sample_step_ticks: 256,
            clamp_to_unit: true,
            preserve_locked_points: true,
            preserve_base_anchors: true,
            max_output_points: 100_000,
            dry_run: false,
        }
    }
}

impl CoalescePolicy {
    pub fn validate(&self) -> Result<(), TrimCoalesceError> {
        if !self.epsilon.is_finite() || self.epsilon < 0.0 {
            return Err(TrimCoalesceError::InvalidPolicy {
                reason: String::from("抽稀容差 epsilon 必须为非负有限浮点数"),
            });
        }
        if self.max_output_points == 0 {
            return Err(TrimCoalesceError::InvalidPolicy {
                reason: String::from("输出控制点数量上限不能为 0"),
            });
        }
        if let CoalesceScope::TimeRange { start, end } = self.scope
            && start.0 > end.0
        {
            return Err(TrimCoalesceError::InvalidRange {
                start: start.0,
                end: end.0,
            });
        }
        if let CoalesceScope::SelectedPasses(ref passes) = self.scope
            && passes.is_empty()
        {
            return Err(TrimCoalesceError::InvalidPolicy {
                reason: String::from("指定合并遍次集合不能为空"),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationPoint {
    pub tick: SampleTick,
    pub value: NormalizedValue,
    pub shape: CurveShape,
    pub locked: bool,
    pub source_pass: Option<PassId>,
}

impl AutomationPoint {
    pub fn new(
        tick: SampleTick,
        value: NormalizedValue,
        shape: CurveShape,
        locked: bool,
        source_pass: Option<PassId>,
    ) -> Self {
        Self {
            tick,
            value,
            shape,
            locked,
            source_pass,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AutomationLane {
    pub lane_id: LaneId,
    pub track_id: TrackId,
    pub parameter_name: String,
    pub domain: ParameterDomain,
    pub default_value: NormalizedValue,
    pub points: Vec<AutomationPoint>,
    pub revision: u64,
}

impl AutomationLane {
    pub fn new(
        lane_id: LaneId,
        track_id: TrackId,
        parameter_name: String,
        domain: ParameterDomain,
        default_value: NormalizedValue,
        points: Vec<AutomationPoint>,
    ) -> Result<Self, TrimCoalesceError> {
        validate_automation_points(&points)?;
        Ok(Self {
            lane_id,
            track_id,
            parameter_name,
            domain,
            default_value,
            points,
            revision: 1,
        })
    }

    pub fn evaluate_at(&self, tick: SampleTick) -> f64 {
        let Some(first) = self.points.first() else {
            return self.default_value.get();
        };
        if tick.0 <= first.tick.0 {
            return first.value.get();
        }
        let Some(last) = self.points.last() else {
            return self.default_value.get();
        };
        if tick.0 >= last.tick.0 {
            return last.value.get();
        }
        match self.points.binary_search_by_key(&tick.0, |p| p.tick.0) {
            Ok(idx) => self.points[idx].value.get(),
            Err(insert_idx) => {
                let left = &self.points[insert_idx - 1];
                let right = &self.points[insert_idx];
                let span = right.tick.0.saturating_sub(left.tick.0);
                if span == 0 {
                    return right.value.get();
                }
                let t = (tick.0 - left.tick.0) as f64 / span as f64;
                let shaped = left.shape.evaluate_ratio(t);
                left.value.get() + (right.value.get() - left.value.get()) * shaped
            }
        }
    }

    pub fn find_point(&self, tick: SampleTick) -> Option<&AutomationPoint> {
        self.points
            .binary_search_by_key(&tick.0, |p| p.tick.0)
            .ok()
            .map(|idx| &self.points[idx])
    }

    pub fn checksum(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_u64(h, self.lane_id.get());
        h = fnv1a_u64(h, self.track_id.get());
        h = fnv1a_bytes(h, self.parameter_name.as_bytes());
        h = fnv1a_byte(h, self.domain.tag());
        h = fnv1a_f64(h, self.default_value.get());
        h = fnv1a_u64(h, self.revision);
        h = fnv1a_u64(h, self.points.len() as u64);
        for p in &self.points {
            h = fnv1a_u64(h, p.tick.0);
            h = fnv1a_f64(h, p.value.get());
            h = fnv1a_byte(h, p.shape.tag());
            h = fnv1a_byte(h, u8::from(p.locked));
            h = fnv1a_u64(h, p.source_pass.map_or(0, PassId::get));
        }
        h
    }
}

fn validate_automation_points(points: &[AutomationPoint]) -> Result<(), TrimCoalesceError> {
    let mut prev: Option<u64> = None;
    for p in points {
        if let Some(last) = prev
            && p.tick.0 <= last
        {
            return Err(TrimCoalesceError::UnsortedPoints {
                context: String::from("基础自动化通道控制点"),
            });
        }
        prev = Some(p.tick.0);
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrimPoint {
    pub tick: SampleTick,
    pub offset: f64,
    pub shape: CurveShape,
    pub touched: bool,
}

impl TrimPoint {
    pub fn new(
        tick: SampleTick,
        offset: f64,
        shape: CurveShape,
        touched: bool,
    ) -> Result<Self, TrimCoalesceError> {
        if !offset.is_finite() {
            return Err(TrimCoalesceError::NonFiniteValue {
                context: String::from("微调相对偏移量"),
            });
        }
        if !(-2.0..=2.0).contains(&offset) {
            return Err(TrimCoalesceError::ValueOutOfRange {
                context: String::from("微调相对偏移量"),
                value: offset,
                min: -2.0,
                max: 2.0,
            });
        }
        Ok(Self {
            tick,
            offset: if offset == 0.0 { 0.0 } else { offset },
            shape,
            touched,
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrimPassRecord {
    pub pass_id: PassId,
    pub lane_id: LaneId,
    pub mode: AutomationMode,
    pub combine_rule: TrimCombineRule,
    pub sequence_order: u64,
    pub start_tick: SampleTick,
    pub end_tick: SampleTick,
    pub release_glide_ticks: u64,
    pub points: Vec<TrimPoint>,
    pub region_id: Option<RegionId>,
}

impl TrimPassRecord {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        pass_id: PassId,
        lane_id: LaneId,
        mode: AutomationMode,
        combine_rule: TrimCombineRule,
        sequence_order: u64,
        start_tick: SampleTick,
        end_tick: SampleTick,
        release_glide_ticks: u64,
        points: Vec<TrimPoint>,
        region_id: Option<RegionId>,
    ) -> Result<Self, TrimCoalesceError> {
        if !mode.is_trim_mode() {
            return Err(TrimCoalesceError::InvalidModeForTrim { mode });
        }
        if start_tick.0 > end_tick.0 {
            return Err(TrimCoalesceError::InvalidRange {
                start: start_tick.0,
                end: end_tick.0,
            });
        }
        if points.is_empty() {
            return Err(TrimCoalesceError::EmptyPassPoints {
                pass_id: pass_id.get(),
            });
        }
        let mut prev: Option<u64> = None;
        for pt in &points {
            if let Some(last) = prev
                && pt.tick.0 <= last
            {
                return Err(TrimCoalesceError::UnsortedPoints {
                    context: format!("微调遍次 {}", pass_id.get()),
                });
            }
            prev = Some(pt.tick.0);
        }
        Ok(Self {
            pass_id,
            lane_id,
            mode,
            combine_rule,
            sequence_order,
            start_tick,
            end_tick,
            release_glide_ticks,
            points,
            region_id,
        })
    }

    pub fn effective_end_tick(&self) -> SampleTick {
        if self.mode.is_touch_return() {
            SampleTick(self.end_tick.0.saturating_add(self.release_glide_ticks))
        } else {
            self.end_tick
        }
    }

    pub fn is_active_at(&self, tick: SampleTick) -> bool {
        tick.0 >= self.start_tick.0 && tick.0 <= self.effective_end_tick().0
    }

    pub fn evaluate_offset_at(&self, tick: SampleTick) -> Option<f64> {
        if !self.is_active_at(tick) {
            return None;
        }
        let first = self.points.first()?;
        let last = self.points.last()?;
        if tick.0 > self.end_tick.0 {
            if self.mode.is_touch_return() && self.release_glide_ticks > 0 {
                let elapsed = (tick.0 - self.end_tick.0) as f64;
                let ratio = (elapsed / self.release_glide_ticks as f64).clamp(0.0, 1.0);
                let tail_offset = last.offset * (1.0 - ratio);
                return Some(if tail_offset == 0.0 { 0.0 } else { tail_offset });
            }
            return None;
        }
        if tick.0 <= first.tick.0 {
            return Some(first.offset);
        }
        if tick.0 >= last.tick.0 {
            return Some(last.offset);
        }
        match self.points.binary_search_by_key(&tick.0, |p| p.tick.0) {
            Ok(idx) => Some(self.points[idx].offset),
            Err(insert_idx) => {
                let left = &self.points[insert_idx - 1];
                let right = &self.points[insert_idx];
                let span = right.tick.0.saturating_sub(left.tick.0);
                if span == 0 {
                    return Some(right.offset);
                }
                let t = (tick.0 - left.tick.0) as f64 / span as f64;
                let shaped = left.shape.evaluate_ratio(t);
                Some(left.offset + (right.offset - left.offset) * shaped)
            }
        }
    }

    pub fn checksum(&self) -> u64 {
        let mut h = fnv1a_init();
        h = fnv1a_u64(h, self.pass_id.get());
        h = fnv1a_u64(h, self.lane_id.get());
        h = fnv1a_u64(h, self.sequence_order);
        h = fnv1a_u64(h, self.start_tick.0);
        h = fnv1a_u64(h, self.end_tick.0);
        h = fnv1a_u64(h, self.release_glide_ticks);
        h = fnv1a_u64(h, self.points.len() as u64);
        for p in &self.points {
            h = fnv1a_u64(h, p.tick.0);
            h = fnv1a_f64(h, p.offset);
            h = fnv1a_byte(h, p.shape.tag());
            h = fnv1a_byte(h, u8::from(p.touched));
        }
        h
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoalesceReport {
    pub lane_id: LaneId,
    pub before_points: usize,
    pub after_points: usize,
    pub merged_pass_ids: Vec<PassId>,
    pub retained_pass_ids: Vec<PassId>,
    pub pruned_points: usize,
    pub clamped_low_count: usize,
    pub clamped_high_count: usize,
    pub locked_skipped_count: usize,
    pub max_abs_delta: f64,
    pub rms_delta: f64,
    pub dry_run: bool,
    pub checksum: u64,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoalesceOutput {
    pub new_lane: AutomationLane,
    pub retained_passes: Vec<TrimPassRecord>,
    pub report: CoalesceReport,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CoalesceSnapshot {
    pub revision: u64,
    pub lane: AutomationLane,
    pub passes: Vec<TrimPassRecord>,
    pub checksum: u64,
}

impl CoalesceSnapshot {
    pub fn capture(lane: &AutomationLane, passes: &[TrimPassRecord]) -> Self {
        let checksum = compute_snapshot_checksum(lane, passes);
        Self {
            revision: lane.revision,
            lane: lane.clone(),
            passes: passes.to_vec(),
            checksum,
        }
    }

    pub fn verify(&self) -> Result<(), TrimCoalesceError> {
        let actual = compute_snapshot_checksum(&self.lane, &self.passes);
        if actual != self.checksum {
            return Err(TrimCoalesceError::ChecksumMismatch {
                expected: self.checksum,
                actual,
            });
        }
        Ok(())
    }
}

fn compute_snapshot_checksum(lane: &AutomationLane, passes: &[TrimPassRecord]) -> u64 {
    let mut h = fnv1a_init();
    h = fnv1a_u64(h, lane.checksum());
    h = fnv1a_u64(h, passes.len() as u64);
    for pass in passes {
        h = fnv1a_u64(h, pass.checksum());
    }
    h
}

fn pass_matches_scope(pass: &TrimPassRecord, scope: &CoalesceScope) -> bool {
    match scope {
        CoalesceScope::FullLane => true,
        CoalesceScope::TimeRange { start, end } => {
            pass.start_tick.0 <= end.0 && pass.effective_end_tick().0 >= start.0
        }
        CoalesceScope::SelectedPasses(ids) => ids.contains(&pass.pass_id),
    }
}

fn tick_in_scope(tick: SampleTick, scope: &CoalesceScope) -> bool {
    match scope {
        CoalesceScope::FullLane | CoalesceScope::SelectedPasses(_) => true,
        CoalesceScope::TimeRange { start, end } => tick.0 >= start.0 && tick.0 <= end.0,
    }
}

fn collect_critical_ticks(
    lane: &AutomationLane,
    selected_passes: &[&TrimPassRecord],
    policy: &CoalescePolicy,
) -> BTreeSet<u64> {
    let mut ticks = BTreeSet::new();

    for p in &lane.points {
        ticks.insert(p.tick.0);
    }

    for pass in selected_passes {
        if pass.start_tick.0 > 0
            && matches!(policy.boundary_policy, BoundaryReturnPolicy::PunchSnap)
        {
            ticks.insert(pass.start_tick.0 - 1);
        }
        ticks.insert(pass.start_tick.0);
        ticks.insert(pass.end_tick.0);
        let eff_end = pass.effective_end_tick().0;
        ticks.insert(eff_end);
        if matches!(policy.boundary_policy, BoundaryReturnPolicy::PunchSnap) {
            ticks.insert(eff_end.saturating_add(1));
        }
        if let BoundaryReturnPolicy::GlideReturn { glide_ticks } = policy.boundary_policy
            && glide_ticks > 0
        {
            ticks.insert(eff_end.saturating_add(glide_ticks));
        }

        for pt in &pass.points {
            ticks.insert(pt.tick.0);
        }

        if policy.curve_sample_step_ticks > 0 {
            for pair in pass.points.windows(2) {
                let left = &pair[0];
                let right = &pair[1];
                if left.shape != CurveShape::Linear && left.shape != CurveShape::Hold {
                    let mut cur = left.tick.0.saturating_add(policy.curve_sample_step_ticks);
                    while cur < right.tick.0 {
                        ticks.insert(cur);
                        cur = cur.saturating_add(policy.curve_sample_step_ticks);
                    }
                }
            }
        }
    }

    if let CoalesceScope::TimeRange { start, end } = policy.scope {
        ticks.insert(start.0);
        ticks.insert(end.0);
    }

    ticks
}

fn combine_active_offsets(
    base_val: f64,
    active: &[(&TrimPassRecord, f64)],
    domain: ParameterDomain,
    strategy: OverlapStrategy,
) -> (f64, Option<PassId>) {
    if active.is_empty() {
        return (base_val, None);
    }
    match strategy {
        OverlapStrategy::StackAdditive => {
            let mut acc = base_val;
            let mut last_id = None;
            for (pass, off) in active {
                acc = pass.combine_rule.apply(acc, *off, domain);
                last_id = Some(pass.pass_id);
            }
            (acc, last_id)
        }
        OverlapStrategy::LatestPassWins => {
            let mut best = active[0];
            for item in &active[1..] {
                if item.0.sequence_order > best.0.sequence_order
                    || (item.0.sequence_order == best.0.sequence_order
                        && item.0.pass_id.get() > best.0.pass_id.get())
                {
                    best = *item;
                }
            }
            (
                best.0.combine_rule.apply(base_val, best.1, domain),
                Some(best.0.pass_id),
            )
        }
        OverlapStrategy::MaxMagnitudeWins => {
            let mut best = active[0];
            for item in &active[1..] {
                if item.1.abs() > best.1.abs()
                    || ((item.1.abs() - best.1.abs()).abs() <= f64::EPSILON
                        && item.0.sequence_order > best.0.sequence_order)
                {
                    best = *item;
                }
            }
            (
                best.0.combine_rule.apply(base_val, best.1, domain),
                Some(best.0.pass_id),
            )
        }
        OverlapStrategy::Average => {
            let mut sum_val = 0.0;
            let mut last_id = None;
            for (pass, off) in active {
                sum_val += pass.combine_rule.apply(base_val, *off, domain);
                last_id = Some(pass.pass_id);
            }
            (sum_val / active.len() as f64, last_id)
        }
    }
}

fn prune_redundant_points(
    points: Vec<AutomationPoint>,
    epsilon: f64,
    preserve_locked: bool,
    base_anchor_ticks: &BTreeSet<u64>,
) -> (Vec<AutomationPoint>, usize) {
    if points.len() <= 2 {
        return (points, 0);
    }
    let mut kept = Vec::with_capacity(points.len());
    kept.push(points[0].clone());
    let mut pruned = 0usize;

    for idx in 1..points.len() - 1 {
        let prev = &kept[kept.len() - 1];
        let curr = &points[idx];
        let next = &points[idx + 1];

        let must_keep = (preserve_locked && curr.locked)
            || base_anchor_ticks.contains(&curr.tick.0)
            || prev.shape == CurveShape::Hold
            || curr.shape == CurveShape::Hold;

        if must_keep {
            kept.push(curr.clone());
            continue;
        }

        let span = next.tick.0.saturating_sub(prev.tick.0);
        if span == 0 {
            pruned += 1;
            continue;
        }
        let t = (curr.tick.0 - prev.tick.0) as f64 / span as f64;
        let expected = prev.value.get() + (next.value.get() - prev.value.get()) * t;
        if (curr.value.get() - expected).abs() <= epsilon {
            pruned += 1;
        } else {
            kept.push(curr.clone());
        }
    }

    kept.push(points[points.len() - 1].clone());
    (kept, pruned)
}

pub fn coalesce_lane(
    lane: &AutomationLane,
    passes: &[TrimPassRecord],
    policy: &CoalescePolicy,
) -> Result<CoalesceOutput, TrimCoalesceError> {
    policy.validate()?;

    let mut selected = Vec::new();
    let mut retained = Vec::new();
    for pass in passes {
        if pass.lane_id != lane.lane_id {
            return Err(TrimCoalesceError::PassLaneMismatch {
                pass_id: pass.pass_id.get(),
                expected_lane: lane.lane_id.get(),
                actual_lane: pass.lane_id.get(),
            });
        }
        if pass_matches_scope(pass, &policy.scope) {
            selected.push(pass);
        } else {
            retained.push(pass.clone());
        }
    }

    selected.sort_by_key(|p| (p.sequence_order, p.pass_id.get()));

    let before_points = lane.points.len();
    let base_anchor_ticks: BTreeSet<u64> = if policy.preserve_base_anchors {
        lane.points.iter().map(|p| p.tick.0).collect()
    } else {
        BTreeSet::new()
    };

    let ticks = collect_critical_ticks(lane, &selected, policy);
    let mut raw_points: Vec<AutomationPoint> = Vec::with_capacity(ticks.len());
    let mut clamped_low_count = 0usize;
    let mut clamped_high_count = 0usize;
    let mut locked_skipped_count = 0usize;
    let mut max_abs_delta = 0.0_f64;
    let mut sum_sq_delta = 0.0_f64;
    let mut delta_samples = 0usize;
    let mut last_kept_tick: Option<u64> = None;

    for raw_tick in ticks {
        let tick = SampleTick(raw_tick);
        let base_pt = lane.find_point(tick);
        let base_val = lane.evaluate_at(tick);
        let is_locked = base_pt.is_some_and(|p| p.locked);

        if let Some(prev_tick) = last_kept_tick
            && policy.min_step_ticks > 0
            && raw_tick.saturating_sub(prev_tick) < policy.min_step_ticks
            && !is_locked
            && !base_anchor_ticks.contains(&raw_tick)
        {
            continue;
        }

        let in_scope = tick_in_scope(tick, &policy.scope);
        let mut active: Vec<(&TrimPassRecord, f64)> = Vec::new();
        if in_scope {
            for pass in &selected {
                if let Some(off) = pass.evaluate_offset_at(tick) {
                    active.push((*pass, off));
                }
            }
        }

        let (combined_val, source_pass) = if active.is_empty() {
            (base_val, base_pt.and_then(|p| p.source_pass))
        } else if is_locked && policy.preserve_locked_points {
            locked_skipped_count += 1;
            (base_val, base_pt.and_then(|p| p.source_pass))
        } else {
            combine_active_offsets(base_val, &active, lane.domain, policy.overlap_strategy)
        };

        let (clamped_val, low_hit, high_hit) = if policy.clamp_to_unit {
            NormalizedValue::clamped(combined_val)
        } else {
            (NormalizedValue::new(combined_val)?, false, false)
        };
        let quantized_val = lane.domain.quantize(clamped_val.get());
        let (final_val, _, _) = NormalizedValue::clamped(quantized_val);

        if low_hit {
            clamped_low_count += 1;
        }
        if high_hit {
            clamped_high_count += 1;
        }

        let delta = (final_val.get() - base_val).abs();
        if delta > max_abs_delta {
            max_abs_delta = delta;
        }
        sum_sq_delta += delta * delta;
        delta_samples += 1;

        let shape = base_pt.map_or(CurveShape::Linear, |p| p.shape);
        raw_points.push(AutomationPoint::new(
            tick,
            final_val,
            shape,
            is_locked,
            source_pass,
        ));
        last_kept_tick = Some(raw_tick);
    }

    let (pruned_points_vec, pruned_points) = prune_redundant_points(
        raw_points,
        policy.epsilon,
        policy.preserve_locked_points,
        &base_anchor_ticks,
    );

    if pruned_points_vec.len() > policy.max_output_points {
        return Err(TrimCoalesceError::OutputBudgetExceeded {
            actual: pruned_points_vec.len(),
            limit: policy.max_output_points,
        });
    }

    let rms_delta = if delta_samples > 0 {
        (sum_sq_delta / delta_samples as f64).sqrt()
    } else {
        0.0
    };

    let mut new_lane = lane.clone();
    new_lane.points = pruned_points_vec;
    new_lane.revision = lane.revision.saturating_add(1);

    let merged_pass_ids: Vec<PassId> = selected.iter().map(|p| p.pass_id).collect();
    let retained_pass_ids: Vec<PassId> = retained.iter().map(|p| p.pass_id).collect();
    let after_points = new_lane.points.len();
    let checksum = new_lane.checksum();

    let summary = format!(
        "通道 {} 合并完成：并入 {} 个微调遍次，控制点 {} -> {}（抽稀 {}），低位钳制 {}，高位钳制 {}，锁定跳过 {}，最大偏差 {:.6}，均方根偏差 {:.6}",
        lane.lane_id.get(),
        merged_pass_ids.len(),
        before_points,
        after_points,
        pruned_points,
        clamped_low_count,
        clamped_high_count,
        locked_skipped_count,
        max_abs_delta,
        rms_delta
    );

    let report = CoalesceReport {
        lane_id: lane.lane_id,
        before_points,
        after_points,
        merged_pass_ids,
        retained_pass_ids,
        pruned_points,
        clamped_low_count,
        clamped_high_count,
        locked_skipped_count,
        max_abs_delta,
        rms_delta,
        dry_run: policy.dry_run,
        checksum,
        summary,
    };

    Ok(CoalesceOutput {
        new_lane,
        retained_passes: retained,
        report,
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct AuditIssue {
    pub lane_id: Option<LaneId>,
    pub pass_id: Option<PassId>,
    pub message: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrimSession {
    pub sample_rate_hz: u32,
    pub lanes: BTreeMap<LaneId, AutomationLane>,
    pub passes: BTreeMap<PassId, TrimPassRecord>,
    pub undo_stack: Vec<CoalesceSnapshot>,
    pub redo_stack: Vec<CoalesceSnapshot>,
    pub last_reports: BTreeMap<LaneId, CoalesceReport>,
}

impl TrimSession {
    pub fn new(sample_rate_hz: u32) -> Result<Self, TrimCoalesceError> {
        if !(8_000..=384_000).contains(&sample_rate_hz) {
            return Err(TrimCoalesceError::InvalidSampleRate {
                rate: sample_rate_hz,
            });
        }
        Ok(Self {
            sample_rate_hz,
            lanes: BTreeMap::new(),
            passes: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            last_reports: BTreeMap::new(),
        })
    }

    pub fn register_lane(&mut self, lane: AutomationLane) -> Result<(), TrimCoalesceError> {
        if self.lanes.contains_key(&lane.lane_id) {
            return Err(TrimCoalesceError::DuplicateLane {
                lane_id: lane.lane_id.get(),
            });
        }
        self.lanes.insert(lane.lane_id, lane);
        Ok(())
    }

    pub fn record_pass(&mut self, pass: TrimPassRecord) -> Result<(), TrimCoalesceError> {
        if !self.lanes.contains_key(&pass.lane_id) {
            return Err(TrimCoalesceError::LaneNotFound {
                lane_id: pass.lane_id.get(),
            });
        }
        if self.passes.contains_key(&pass.pass_id) {
            return Err(TrimCoalesceError::DuplicatePass {
                pass_id: pass.pass_id.get(),
            });
        }
        self.passes.insert(pass.pass_id, pass);
        Ok(())
    }

    pub fn passes_for_lane(&self, lane_id: LaneId) -> Vec<TrimPassRecord> {
        self.passes
            .values()
            .filter(|p| p.lane_id == lane_id)
            .cloned()
            .collect()
    }

    pub fn apply_coalesce(
        &mut self,
        lane_id: LaneId,
        policy: &CoalescePolicy,
    ) -> Result<CoalesceReport, TrimCoalesceError> {
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or(TrimCoalesceError::LaneNotFound {
                lane_id: lane_id.get(),
            })?
            .clone();
        let lane_passes = self.passes_for_lane(lane_id);
        let output = coalesce_lane(&lane, &lane_passes, policy)?;

        if !policy.dry_run {
            let snapshot = CoalesceSnapshot::capture(&lane, &lane_passes);
            self.undo_stack.push(snapshot);
            self.redo_stack.clear();

            for pass_id in &output.report.merged_pass_ids {
                self.passes.remove(pass_id);
            }
            self.lanes.insert(lane_id, output.new_lane);
            self.last_reports.insert(lane_id, output.report.clone());
        }

        Ok(output.report)
    }

    pub fn coalesce_all_lanes(
        &mut self,
        policy: &CoalescePolicy,
    ) -> Result<Vec<CoalesceReport>, TrimCoalesceError> {
        let lane_ids: Vec<LaneId> = self.lanes.keys().copied().collect();
        let mut reports = Vec::with_capacity(lane_ids.len());
        for lane_id in lane_ids {
            reports.push(self.apply_coalesce(lane_id, policy)?);
        }
        Ok(reports)
    }

    pub fn undo_last(&mut self) -> Result<LaneId, TrimCoalesceError> {
        let snapshot = self
            .undo_stack
            .pop()
            .ok_or(TrimCoalesceError::NoUndoSnapshot)?;
        snapshot.verify()?;

        let lane_id = snapshot.lane.lane_id;
        let current_lane = self
            .lanes
            .get(&lane_id)
            .ok_or(TrimCoalesceError::LaneNotFound {
                lane_id: lane_id.get(),
            })?
            .clone();
        let current_passes = self.passes_for_lane(lane_id);
        self.redo_stack
            .push(CoalesceSnapshot::capture(&current_lane, &current_passes));

        for pass in &current_passes {
            self.passes.remove(&pass.pass_id);
        }
        for pass in snapshot.passes {
            self.passes.insert(pass.pass_id, pass);
        }
        self.lanes.insert(lane_id, snapshot.lane);
        Ok(lane_id)
    }

    pub fn redo_last(&mut self) -> Result<LaneId, TrimCoalesceError> {
        let snapshot = self
            .redo_stack
            .pop()
            .ok_or(TrimCoalesceError::NoRedoSnapshot)?;
        snapshot.verify()?;

        let lane_id = snapshot.lane.lane_id;
        let current_lane = self
            .lanes
            .get(&lane_id)
            .ok_or(TrimCoalesceError::LaneNotFound {
                lane_id: lane_id.get(),
            })?
            .clone();
        let current_passes = self.passes_for_lane(lane_id);
        self.undo_stack
            .push(CoalesceSnapshot::capture(&current_lane, &current_passes));

        for pass in &current_passes {
            self.passes.remove(&pass.pass_id);
        }
        for pass in snapshot.passes {
            self.passes.insert(pass.pass_id, pass);
        }
        self.lanes.insert(lane_id, snapshot.lane);
        Ok(lane_id)
    }

    pub fn audit_invariants(&self) -> Vec<AuditIssue> {
        let mut issues = Vec::new();
        for (lane_id, lane) in &self.lanes {
            if lane.lane_id != *lane_id {
                issues.push(AuditIssue {
                    lane_id: Some(*lane_id),
                    pass_id: None,
                    message: String::from("通道索引键与内部通道标识不一致"),
                });
            }
            if validate_automation_points(&lane.points).is_err() {
                issues.push(AuditIssue {
                    lane_id: Some(*lane_id),
                    pass_id: None,
                    message: String::from("通道控制点时间序列未保持严格单调递增"),
                });
            }
        }
        for (pass_id, pass) in &self.passes {
            if pass.pass_id != *pass_id {
                issues.push(AuditIssue {
                    lane_id: Some(pass.lane_id),
                    pass_id: Some(*pass_id),
                    message: String::from("微调遍次索引键与内部标识不一致"),
                });
            }
            if !self.lanes.contains_key(&pass.lane_id) {
                issues.push(AuditIssue {
                    lane_id: Some(pass.lane_id),
                    pass_id: Some(*pass_id),
                    message: String::from("微调遍次引用了不存在的自动化通道"),
                });
            }
        }
        for snap in self.undo_stack.iter().chain(self.redo_stack.iter()) {
            if snap.verify().is_err() {
                issues.push(AuditIssue {
                    lane_id: Some(snap.lane.lane_id),
                    pass_id: None,
                    message: String::from("历史快照校验和损坏"),
                });
            }
        }
        issues
    }

    pub fn export_manifest(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!("TRIM_COALESCE_MANIFEST_V1 {}", self.sample_rate_hz));
        lines.push(format!("LANES {}", self.lanes.len()));
        for lane in self.lanes.values() {
            lines.push(format!(
                "LANE {} {} {} {:016x}",
                lane.lane_id.get(),
                lane.revision,
                lane.points.len(),
                lane.checksum()
            ));
        }
        lines.push(format!("PASSES {}", self.passes.len()));
        for pass in self.passes.values() {
            lines.push(format!(
                "PASS {} {} {} {} {:016x}",
                pass.pass_id.get(),
                pass.lane_id.get(),
                pass.start_tick.0,
                pass.end_tick.0,
                pass.checksum()
            ));
        }
        let body = lines.join("\n");
        let digest = fnv1a_bytes(fnv1a_init(), body.as_bytes());
        format!("{body}\nCHECKSUM {digest:016x}")
    }

    pub fn verify_manifest(manifest: &str) -> Result<(), TrimCoalesceError> {
        let Some((body, checksum_line)) = manifest.rsplit_once("\nCHECKSUM ") else {
            return Err(TrimCoalesceError::InvariantViolation {
                reason: String::from("清单缺少校验和行"),
            });
        };
        let expected = u64::from_str_radix(checksum_line.trim(), 16).map_err(|_| {
            TrimCoalesceError::InvariantViolation {
                reason: String::from("清单校验和格式无效"),
            }
        })?;
        let actual = fnv1a_bytes(fnv1a_init(), body.as_bytes());
        if expected != actual {
            return Err(TrimCoalesceError::ChecksumMismatch { expected, actual });
        }
        Ok(())
    }
}
