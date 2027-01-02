use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_CURVE_POINTS: usize = 65_536;
const MAX_PLAYRATE: f64 = 64.0;
const MIN_PLAYRATE: f64 = 0.015625;
const MIN_LOOP_LENGTH_SEC: f64 = 1e-6;
const TIME_EPSILON: f64 = 1e-9;
const VALUE_EPSILON: f64 = 1e-9;
const MAX_AUDIT_ENTRIES: usize = 1024;
const MAX_BAKE_SAMPLES: usize = 100_000;
const DEFAULT_SWING_RATIO: f64 = 0.5;
const MIN_SWING_RATIO: f64 = 0.1;
const MAX_SWING_RATIO: f64 = 0.9;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PoolItemId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ItemInstanceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackLaneId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EnvelopePointId(pub u64);

#[derive(Debug, Clone, PartialEq)]
pub enum SpecError {
    EmptyPoolItem,
    InvalidDuration {
        value: f64,
    },
    InvalidPlayrate {
        value: f64,
    },
    InvalidLoopLength {
        value: f64,
    },
    InvalidAmplitude {
        value: f64,
    },
    InvalidBaseline {
        value: f64,
    },
    InvalidFadeLength {
        value: f64,
        limit: f64,
    },
    InvalidTimeRange {
        start: f64,
        end: f64,
    },
    InvalidPointTime {
        time_sec: f64,
    },
    InvalidPointValue {
        value: f64,
        min: f64,
        max: f64,
    },
    NonMonotonicCurve {
        prev_time: f64,
        next_time: f64,
    },
    PoolItemNotFound {
        pool_id: u64,
    },
    InstanceNotFound {
        instance_id: u64,
    },
    PoolAlreadyExists {
        pool_id: u64,
    },
    InstanceAlreadyExists {
        instance_id: u64,
    },
    LaneNotFound {
        lane_id: u64,
    },
    LaneAlreadyExists {
        lane_id: u64,
    },
    PoolInUse {
        pool_id: u64,
        ref_count: usize,
    },
    EmptyBatch,
    TooManyPoints {
        count: usize,
        limit: usize,
    },
    InvalidSampleStep {
        step_sec: f64,
    },
    TooManyBakeSamples {
        count: usize,
        limit: usize,
    },
    InvalidTolerance {
        tolerance: f64,
    },
    InvalidTension {
        tension: f64,
    },
    InvalidSwingRatio {
        ratio: f64,
    },
    InvalidWeight {
        weight: f64,
    },
    InvalidKnee {
        knee: f64,
    },
    InvalidGridDivision {
        division_sec: f64,
    },
    NonFiniteNumber {
        field: &'static str,
    },
    SplitOutOfRange {
        split_sec: f64,
        start_sec: f64,
        end_sec: f64,
    },
    InstanceLocked {
        instance_id: u64,
    },
    InvalidSnapshotLine {
        line_no: usize,
        detail: String,
    },
    EmptyName {
        target: &'static str,
    },
    CycleCountInvalid {
        cycles: u64,
    },
}

impl fmt::Display for SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPoolItem => write!(f, "自动化片段池模板曲线不能为空"),
            Self::InvalidDuration { value } => {
                write!(f, "片段持续时间无效：{value} 秒，必须为正且有限")
            }
            Self::InvalidPlayrate { value } => write!(
                f,
                "播放速率拉伸系数无效：{value}，允许范围为 [{MIN_PLAYRATE}, {MAX_PLAYRATE}]"
            ),
            Self::InvalidLoopLength { value } => {
                write!(
                    f,
                    "循环长度无效：{value} 秒，必须不小于 {MIN_LOOP_LENGTH_SEC}"
                )
            }
            Self::InvalidAmplitude { value } => {
                write!(f, "幅度缩放系数无效：{value}，必须为有限实数")
            }
            Self::InvalidBaseline { value } => {
                write!(f, "基线偏移量无效：{value}，必须为有限实数")
            }
            Self::InvalidFadeLength { value, limit } => {
                write!(f, "淡入淡出长度无效：{value} 秒，超出上限 {limit} 秒")
            }
            Self::InvalidTimeRange { start, end } => {
                write!(f, "时间范围无效：起始 {start} 秒，结束 {end} 秒")
            }
            Self::InvalidPointTime { time_sec } => {
                write!(f, "包络点时间无效：{time_sec} 秒，必须非负且有限")
            }
            Self::InvalidPointValue { value, min, max } => {
                write!(f, "包络点数值越界：{value}，允许范围为 [{min}, {max}]")
            }
            Self::NonMonotonicCurve {
                prev_time,
                next_time,
            } => write!(
                f,
                "包络点时间未严格单调递增：前一点 {prev_time} 秒，后一点 {next_time} 秒"
            ),
            Self::PoolItemNotFound { pool_id } => {
                write!(f, "未找到编号为 {pool_id} 的自动化片段池模板")
            }
            Self::InstanceNotFound { instance_id } => {
                write!(f, "未找到编号为 {instance_id} 的自动化片段实例")
            }
            Self::PoolAlreadyExists { pool_id } => {
                write!(f, "编号为 {pool_id} 的自动化片段池模板已存在")
            }
            Self::InstanceAlreadyExists { instance_id } => {
                write!(f, "编号为 {instance_id} 的自动化片段实例已存在")
            }
            Self::LaneNotFound { lane_id } => {
                write!(f, "未找到编号为 {lane_id} 的自动化轨道")
            }
            Self::LaneAlreadyExists { lane_id } => {
                write!(f, "编号为 {lane_id} 的自动化轨道已存在")
            }
            Self::PoolInUse { pool_id, ref_count } => write!(
                f,
                "池模板 {pool_id} 仍被 {ref_count} 个共享实例引用，无法直接删除"
            ),
            Self::EmptyBatch => write!(f, "批处理输入集合不能为空"),
            Self::TooManyPoints { count, limit } => {
                write!(f, "包络点数量过多：{count}，超过上限 {limit}")
            }
            Self::InvalidSampleStep { step_sec } => {
                write!(f, "采样步长无效：{step_sec} 秒，必须为正且有限")
            }
            Self::TooManyBakeSamples { count, limit } => {
                write!(f, "烘焙采样点数过多：{count}，超过上限 {limit}")
            }
            Self::InvalidTolerance { tolerance } => {
                write!(f, "简化容差无效：{tolerance}，必须非负且有限")
            }
            Self::InvalidTension { tension } => {
                write!(f, "贝塞尔张力参数无效：{tension}，允许范围为 [-1.0, 1.0]")
            }
            Self::InvalidSwingRatio { ratio } => write!(
                f,
                "循环相位摇摆比例无效：{ratio}，允许范围为 [{MIN_SWING_RATIO}, {MAX_SWING_RATIO}]"
            ),
            Self::InvalidWeight { weight } => {
                write!(f, "叠加权重无效：{weight}，允许范围为 [0.0, 1.0]")
            }
            Self::InvalidKnee { knee } => {
                write!(f, "软限幅拐点无效：{knee}，必须非负且有限")
            }
            Self::InvalidGridDivision { division_sec } => {
                write!(f, "网格量化步长无效：{division_sec} 秒，必须为正且有限")
            }
            Self::NonFiniteNumber { field } => {
                write!(f, "字段 {field} 包含非有限浮点数")
            }
            Self::SplitOutOfRange {
                split_sec,
                start_sec,
                end_sec,
            } => write!(
                f,
                "拆分时刻 {split_sec} 秒超出实例内部有效范围 ({start_sec}, {end_sec})"
            ),
            Self::InstanceLocked { instance_id } => {
                write!(f, "自动化片段实例 {instance_id} 已锁定，禁止修改")
            }
            Self::InvalidSnapshotLine { line_no, detail } => {
                write!(f, "快照第 {line_no} 行格式无效：{detail}")
            }
            Self::EmptyName { target } => {
                write!(f, "{target}名称不能为空")
            }
            Self::CycleCountInvalid { cycles } => {
                write!(f, "循环周期数无效：{cycles}，必须大于 0")
            }
        }
    }
}

impl Error for SpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveShape {
    Hold,
    Linear,
    FastStart,
    SlowStart,
    SCurve,
    Bezier { tension: f64 },
}

impl CurveShape {
    pub fn validate(&self) -> Result<(), SpecError> {
        if let Self::Bezier { tension } = *self {
            if !tension.is_finite() {
                return Err(SpecError::NonFiniteNumber { field: "tension" });
            }
            if !(-1.0..=1.0).contains(&tension) {
                return Err(SpecError::InvalidTension { tension });
            }
        }
        Ok(())
    }

    pub fn interpolate(&self, start_value: f64, end_value: f64, t: f64) -> f64 {
        let clamped_t = t.clamp(0.0, 1.0);
        let shaped = match *self {
            Self::Hold => {
                if clamped_t >= 1.0 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => clamped_t,
            Self::FastStart => 1.0 - (1.0 - clamped_t) * (1.0 - clamped_t),
            Self::SlowStart => clamped_t * clamped_t,
            Self::SCurve => clamped_t * clamped_t * (3.0 - 2.0 * clamped_t),
            Self::Bezier { tension } => {
                let k = tension.clamp(-1.0, 1.0);
                if k >= 0.0 {
                    let p = 1.0 + k * 3.0;
                    clamped_t.powf(p)
                } else {
                    let p = 1.0 + (-k) * 3.0;
                    1.0 - (1.0 - clamped_t).powf(p)
                }
            }
        };
        start_value + (end_value - start_value) * shaped
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Linear => "linear",
            Self::FastStart => "fast_start",
            Self::SlowStart => "slow_start",
            Self::SCurve => "s_curve",
            Self::Bezier { .. } => "bezier",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopePoint {
    pub id: EnvelopePointId,
    pub time_sec: f64,
    pub value: f64,
    pub shape: CurveShape,
}

impl EnvelopePoint {
    pub fn new(
        id: EnvelopePointId,
        time_sec: f64,
        value: f64,
        shape: CurveShape,
    ) -> Result<Self, SpecError> {
        if !time_sec.is_finite() || time_sec < 0.0 {
            return Err(SpecError::InvalidPointTime { time_sec });
        }
        if !value.is_finite() {
            return Err(SpecError::NonFiniteNumber { field: "value" });
        }
        shape.validate()?;
        Ok(Self {
            id,
            time_sec,
            value,
            shape,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationCurve {
    points: Vec<EnvelopePoint>,
}

impl AutomationCurve {
    pub fn new(points: Vec<EnvelopePoint>) -> Result<Self, SpecError> {
        if points.len() > MAX_CURVE_POINTS {
            return Err(SpecError::TooManyPoints {
                count: points.len(),
                limit: MAX_CURVE_POINTS,
            });
        }
        for (idx, point) in points.iter().enumerate() {
            if !point.time_sec.is_finite() || point.time_sec < 0.0 {
                return Err(SpecError::InvalidPointTime {
                    time_sec: point.time_sec,
                });
            }
            if !point.value.is_finite() {
                return Err(SpecError::NonFiniteNumber { field: "value" });
            }
            point.shape.validate()?;
            if idx > 0 {
                let prev = points[idx - 1].time_sec;
                if point.time_sec <= prev {
                    return Err(SpecError::NonMonotonicCurve {
                        prev_time: prev,
                        next_time: point.time_sec,
                    });
                }
            }
        }
        Ok(Self { points })
    }

    pub fn from_unsorted(mut points: Vec<EnvelopePoint>) -> Result<Self, SpecError> {
        if points.len() > MAX_CURVE_POINTS {
            return Err(SpecError::TooManyPoints {
                count: points.len(),
                limit: MAX_CURVE_POINTS,
            });
        }
        for point in &points {
            if !point.time_sec.is_finite() || point.time_sec < 0.0 {
                return Err(SpecError::InvalidPointTime {
                    time_sec: point.time_sec,
                });
            }
            if !point.value.is_finite() {
                return Err(SpecError::NonFiniteNumber { field: "value" });
            }
            point.shape.validate()?;
        }
        points.sort_by(|a, b| a.time_sec.total_cmp(&b.time_sec));
        let mut deduped: Vec<EnvelopePoint> = Vec::with_capacity(points.len());
        for point in points {
            if let Some(last) = deduped.last_mut()
                && (point.time_sec - last.time_sec).abs() <= TIME_EPSILON
            {
                *last = point;
                continue;
            }
            deduped.push(point);
        }
        Self::new(deduped)
    }

    pub fn empty() -> Self {
        Self { points: Vec::new() }
    }

    pub fn constant(value: f64, duration_sec: f64) -> Result<Self, SpecError> {
        if !value.is_finite() {
            return Err(SpecError::NonFiniteNumber { field: "value" });
        }
        if !duration_sec.is_finite() || duration_sec <= 0.0 {
            return Err(SpecError::InvalidDuration {
                value: duration_sec,
            });
        }
        let p0 = EnvelopePoint::new(EnvelopePointId(1), 0.0, value, CurveShape::Linear)?;
        let p1 = EnvelopePoint::new(EnvelopePointId(2), duration_sec, value, CurveShape::Hold)?;
        Self::new(vec![p0, p1])
    }

    pub fn points(&self) -> &[EnvelopePoint] {
        &self.points
    }

    pub fn len(&self) -> usize {
        self.points.len()
    }

    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    pub fn duration_sec(&self) -> f64 {
        match self.points.last() {
            Some(last) => last.time_sec,
            None => 0.0,
        }
    }

    pub fn first_value(&self) -> Option<f64> {
        self.points.first().map(|p| p.value)
    }

    pub fn last_value(&self) -> Option<f64> {
        self.points.last().map(|p| p.value)
    }

    pub fn validate_value_bounds(&self, min_value: f64, max_value: f64) -> Result<(), SpecError> {
        for point in &self.points {
            if point.value < min_value - VALUE_EPSILON || point.value > max_value + VALUE_EPSILON {
                return Err(SpecError::InvalidPointValue {
                    value: point.value,
                    min: min_value,
                    max: max_value,
                });
            }
        }
        Ok(())
    }

    pub fn evaluate(&self, time_sec: f64, fallback: f64) -> f64 {
        let Some(first) = self.points.first() else {
            return fallback;
        };
        if !time_sec.is_finite() {
            return fallback;
        }
        if time_sec <= first.time_sec {
            return first.value;
        }
        let Some(last) = self.points.last() else {
            return fallback;
        };
        if time_sec >= last.time_sec {
            return last.value;
        }
        let idx = match self
            .points
            .binary_search_by(|p| p.time_sec.total_cmp(&time_sec))
        {
            Ok(exact) => return self.points[exact].value,
            Err(insert_idx) => insert_idx,
        };
        let left = &self.points[idx - 1];
        let right = &self.points[idx];
        let span = right.time_sec - left.time_sec;
        if span <= TIME_EPSILON {
            return right.value;
        }
        let t = (time_sec - left.time_sec) / span;
        left.shape.interpolate(left.value, right.value, t)
    }

    pub fn evaluate_slope(&self, time_sec: f64, dt: f64, fallback: f64) -> Result<f64, SpecError> {
        if !dt.is_finite() || dt <= 0.0 {
            return Err(SpecError::InvalidSampleStep { step_sec: dt });
        }
        let left = (time_sec - dt).max(0.0);
        let right = time_sec + dt;
        let span = right - left;
        if span <= TIME_EPSILON {
            return Ok(0.0);
        }
        let v_left = self.evaluate(left, fallback);
        let v_right = self.evaluate(right, fallback);
        Ok((v_right - v_left) / span)
    }

    pub fn upsert_point(&mut self, point: EnvelopePoint) -> Result<(), SpecError> {
        if !point.time_sec.is_finite() || point.time_sec < 0.0 {
            return Err(SpecError::InvalidPointTime {
                time_sec: point.time_sec,
            });
        }
        if !point.value.is_finite() {
            return Err(SpecError::NonFiniteNumber { field: "value" });
        }
        point.shape.validate()?;
        for existing in &mut self.points {
            if (existing.time_sec - point.time_sec).abs() <= TIME_EPSILON {
                *existing = point;
                return Ok(());
            }
        }
        if self.points.len() >= MAX_CURVE_POINTS {
            return Err(SpecError::TooManyPoints {
                count: self.points.len() + 1,
                limit: MAX_CURVE_POINTS,
            });
        }
        let insert_idx = self.points.partition_point(|p| p.time_sec < point.time_sec);
        self.points.insert(insert_idx, point);
        Ok(())
    }

    pub fn remove_point_by_id(&mut self, point_id: EnvelopePointId) -> Option<EnvelopePoint> {
        let pos = self.points.iter().position(|p| p.id == point_id)?;
        Some(self.points.remove(pos))
    }

    pub fn clamp_values(&mut self, min_value: f64, max_value: f64) -> Result<(), SpecError> {
        if !min_value.is_finite() || !max_value.is_finite() || min_value > max_value {
            return Err(SpecError::InvalidPointValue {
                value: min_value,
                min: min_value,
                max: max_value,
            });
        }
        for point in &mut self.points {
            point.value = point.value.clamp(min_value, max_value);
        }
        Ok(())
    }

    pub fn reverse_in_span(&self, span_sec: f64) -> Result<Self, SpecError> {
        if !span_sec.is_finite() || span_sec <= 0.0 {
            return Err(SpecError::InvalidDuration { value: span_sec });
        }
        let mut reversed = Vec::with_capacity(self.points.len());
        for point in self.points.iter().rev() {
            let new_time = (span_sec - point.time_sec).max(0.0);
            reversed.push(EnvelopePoint {
                id: point.id,
                time_sec: new_time,
                value: point.value,
                shape: point.shape,
            });
        }
        Self::from_unsorted(reversed)
    }

    pub fn shift_time(&self, offset_sec: f64) -> Result<Self, SpecError> {
        if !offset_sec.is_finite() {
            return Err(SpecError::NonFiniteNumber {
                field: "offset_sec",
            });
        }
        let mut out = Vec::with_capacity(self.points.len());
        for point in &self.points {
            let shifted = point.time_sec + offset_sec;
            if shifted < 0.0 {
                return Err(SpecError::InvalidPointTime { time_sec: shifted });
            }
            out.push(EnvelopePoint {
                id: point.id,
                time_sec: shifted,
                value: point.value,
                shape: point.shape,
            });
        }
        Self::new(out)
    }

    pub fn scale_time(&self, factor: f64) -> Result<Self, SpecError> {
        if !factor.is_finite() || factor <= 0.0 {
            return Err(SpecError::InvalidPlayrate { value: factor });
        }
        let mut out = Vec::with_capacity(self.points.len());
        for point in &self.points {
            out.push(EnvelopePoint {
                id: point.id,
                time_sec: point.time_sec * factor,
                value: point.value,
                shape: point.shape,
            });
        }
        Self::new(out)
    }

    pub fn quantize_times(&self, division_sec: f64) -> Result<Self, SpecError> {
        if !division_sec.is_finite() || division_sec <= 0.0 {
            return Err(SpecError::InvalidGridDivision { division_sec });
        }
        let mut out = Vec::with_capacity(self.points.len());
        for point in &self.points {
            let quantized = (point.time_sec / division_sec).round() * division_sec;
            out.push(EnvelopePoint {
                id: point.id,
                time_sec: quantized.max(0.0),
                value: point.value,
                shape: point.shape,
            });
        }
        Self::from_unsorted(out)
    }

    pub fn simplify(&self, tolerance: f64) -> Result<Self, SpecError> {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return Err(SpecError::InvalidTolerance { tolerance });
        }
        if self.points.len() <= 2 {
            return Ok(self.clone());
        }
        let mut keep = vec![false; self.points.len()];
        keep[0] = true;
        keep[self.points.len() - 1] = true;
        let mut stack = vec![(0usize, self.points.len() - 1)];
        while let Some((start_idx, end_idx)) = stack.pop() {
            if end_idx <= start_idx + 1 {
                continue;
            }
            let a = &self.points[start_idx];
            let b = &self.points[end_idx];
            let span = b.time_sec - a.time_sec;
            let mut max_err = -1.0_f64;
            let mut split_idx = start_idx;
            for idx in (start_idx + 1)..end_idx {
                let p = &self.points[idx];
                let expected = if span <= TIME_EPSILON {
                    a.value
                } else {
                    let t = (p.time_sec - a.time_sec) / span;
                    a.shape.interpolate(a.value, b.value, t)
                };
                let err = (p.value - expected).abs();
                if err > max_err {
                    max_err = err;
                    split_idx = idx;
                }
            }
            if max_err > tolerance {
                keep[split_idx] = true;
                stack.push((start_idx, split_idx));
                stack.push((split_idx, end_idx));
            }
        }
        let simplified: Vec<EnvelopePoint> = self
            .points
            .iter()
            .enumerate()
            .filter_map(|(i, p)| if keep[i] { Some(p.clone()) } else { None })
            .collect();
        Self::new(simplified)
    }

    pub fn slice_span(
        &self,
        start_sec: f64,
        end_sec: f64,
        fallback: f64,
    ) -> Result<Self, SpecError> {
        if !start_sec.is_finite() || !end_sec.is_finite() || start_sec < 0.0 || end_sec <= start_sec
        {
            return Err(SpecError::InvalidTimeRange {
                start: start_sec,
                end: end_sec,
            });
        }
        let mut out = Vec::new();
        let mut synthetic_id = 10_000_000_u64;
        let start_val = self.evaluate(start_sec, fallback);
        out.push(EnvelopePoint::new(
            EnvelopePointId(synthetic_id),
            0.0,
            start_val,
            CurveShape::Linear,
        )?);
        synthetic_id += 1;
        for point in &self.points {
            if point.time_sec > start_sec + TIME_EPSILON && point.time_sec < end_sec - TIME_EPSILON
            {
                out.push(EnvelopePoint::new(
                    point.id,
                    point.time_sec - start_sec,
                    point.value,
                    point.shape,
                )?);
            }
        }
        let end_val = self.evaluate(end_sec, fallback);
        out.push(EnvelopePoint::new(
            EnvelopePointId(synthetic_id),
            end_sec - start_sec,
            end_val,
            CurveShape::Hold,
        )?);
        Self::from_unsorted(out)
    }

    pub fn value_range(&self) -> Option<(f64, f64)> {
        let first = self.points.first()?;
        let mut min_v = first.value;
        let mut max_v = first.value;
        for p in &self.points[1..] {
            if p.value < min_v {
                min_v = p.value;
            }
            if p.value > max_v {
                max_v = p.value;
            }
        }
        Some((min_v, max_v))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PoolItemTemplate {
    pub id: PoolItemId,
    pub name: String,
    pub length_sec: f64,
    pub curve: AutomationCurve,
    pub value_min: f64,
    pub value_max: f64,
    pub default_baseline: f64,
    pub default_amplitude: f64,
    pub revision: u64,
    pub tags: BTreeSet<String>,
    pub metadata: BTreeMap<String, String>,
}

impl PoolItemTemplate {
    pub fn new(
        id: PoolItemId,
        name: String,
        length_sec: f64,
        curve: AutomationCurve,
        value_min: f64,
        value_max: f64,
    ) -> Result<Self, SpecError> {
        if name.trim().is_empty() {
            return Err(SpecError::EmptyName {
                target: "池模板"
            });
        }
        if !length_sec.is_finite() || length_sec <= 0.0 {
            return Err(SpecError::InvalidDuration { value: length_sec });
        }
        if curve.is_empty() {
            return Err(SpecError::EmptyPoolItem);
        }
        if !value_min.is_finite() || !value_max.is_finite() || value_min >= value_max {
            return Err(SpecError::InvalidPointValue {
                value: value_min,
                min: value_min,
                max: value_max,
            });
        }
        curve.validate_value_bounds(value_min, value_max)?;
        Ok(Self {
            id,
            name,
            length_sec,
            curve,
            value_min,
            value_max,
            default_baseline: 0.0,
            default_amplitude: 1.0,
            revision: 1,
            tags: BTreeSet::new(),
            metadata: BTreeMap::new(),
        })
    }

    pub fn clone_with_new_id(&self, new_id: PoolItemId, new_name: Option<String>) -> Self {
        let mut cloned = self.clone();
        cloned.id = new_id;
        if let Some(name) = new_name
            && !name.trim().is_empty()
        {
            cloned.name = name;
        }
        cloned.revision = 1;
        cloned
    }

    pub fn replace_curve(&mut self, curve: AutomationCurve) -> Result<(), SpecError> {
        if curve.is_empty() {
            return Err(SpecError::EmptyPoolItem);
        }
        curve.validate_value_bounds(self.value_min, self.value_max)?;
        self.curve = curve;
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn add_tag(&mut self, tag: &str) {
        let trimmed = tag.trim();
        if !trimmed.is_empty() {
            self.tags.insert(trimmed.to_string());
        }
    }

    pub fn set_metadata(&mut self, key: &str, value: &str) {
        let k = key.trim();
        if !k.is_empty() {
            self.metadata.insert(k.to_string(), value.to_string());
        }
    }

    pub fn evaluate_source(&self, source_time_sec: f64) -> f64 {
        let clamped = source_time_sec.clamp(0.0, self.length_sec);
        let fallback = (self.value_min + self.value_max) * 0.5;
        self.curve.evaluate(clamped, fallback)
    }
}

#[derive(Debug, Clone, Default)]
pub struct PoolRegistry {
    templates: BTreeMap<PoolItemId, PoolItemTemplate>,
}

impl PoolRegistry {
    pub fn new() -> Self {
        Self {
            templates: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, template: PoolItemTemplate) -> Result<(), SpecError> {
        if self.templates.contains_key(&template.id) {
            return Err(SpecError::PoolAlreadyExists {
                pool_id: template.id.0,
            });
        }
        self.templates.insert(template.id, template);
        Ok(())
    }

    pub fn get(&self, id: PoolItemId) -> Option<&PoolItemTemplate> {
        self.templates.get(&id)
    }

    pub fn get_mut(&mut self, id: PoolItemId) -> Option<&mut PoolItemTemplate> {
        self.templates.get_mut(&id)
    }

    pub fn remove(&mut self, id: PoolItemId) -> Result<PoolItemTemplate, SpecError> {
        self.templates
            .remove(&id)
            .ok_or(SpecError::PoolItemNotFound { pool_id: id.0 })
    }

    pub fn contains(&self, id: PoolItemId) -> bool {
        self.templates.contains_key(&id)
    }

    pub fn len(&self) -> usize {
        self.templates.len()
    }

    pub fn is_empty(&self) -> bool {
        self.templates.is_empty()
    }

    pub fn all_ids(&self) -> Vec<PoolItemId> {
        self.templates.keys().copied().collect()
    }

    pub fn find_by_tag(&self, tag: &str) -> Vec<PoolItemId> {
        self.templates
            .iter()
            .filter_map(|(id, tpl)| {
                if tpl.tags.contains(tag) {
                    Some(*id)
                } else {
                    None
                }
            })
            .collect()
    }

    pub fn iter(&self) -> impl Iterator<Item = (&PoolItemId, &PoolItemTemplate)> {
        self.templates.iter()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoopMode {
    Off,
    Repeat,
    PingPong,
    FreezeLast,
    SilenceOutside,
}

impl LoopMode {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Repeat => "repeat",
            Self::PingPong => "ping_pong",
            Self::FreezeLast => "freeze_last",
            Self::SilenceOutside => "silence_outside",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SourceSampleCoord {
    pub source_time_sec: f64,
    pub iteration_index: u64,
    pub is_reversed_pass: bool,
    pub phase_norm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LoopTransform {
    pub loop_mode: LoopMode,
    pub loop_source_start_sec: f64,
    pub loop_source_length_sec: f64,
    pub start_offset_sec: f64,
    pub playrate: f64,
    pub reverse: bool,
    pub swing_ratio: f64,
}

impl LoopTransform {
    pub fn new(loop_source_length_sec: f64) -> Result<Self, SpecError> {
        let transform = Self {
            loop_mode: LoopMode::Repeat,
            loop_source_start_sec: 0.0,
            loop_source_length_sec,
            start_offset_sec: 0.0,
            playrate: 1.0,
            reverse: false,
            swing_ratio: DEFAULT_SWING_RATIO,
        };
        transform.validate()?;
        Ok(transform)
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !self.loop_source_start_sec.is_finite() || self.loop_source_start_sec < 0.0 {
            return Err(SpecError::InvalidPointTime {
                time_sec: self.loop_source_start_sec,
            });
        }
        if !self.loop_source_length_sec.is_finite()
            || self.loop_source_length_sec < MIN_LOOP_LENGTH_SEC
        {
            return Err(SpecError::InvalidLoopLength {
                value: self.loop_source_length_sec,
            });
        }
        if !self.start_offset_sec.is_finite() {
            return Err(SpecError::NonFiniteNumber {
                field: "start_offset_sec",
            });
        }
        if !self.playrate.is_finite()
            || self.playrate < MIN_PLAYRATE
            || self.playrate > MAX_PLAYRATE
        {
            return Err(SpecError::InvalidPlayrate {
                value: self.playrate,
            });
        }
        if !self.swing_ratio.is_finite() {
            return Err(SpecError::NonFiniteNumber {
                field: "swing_ratio",
            });
        }
        if self.swing_ratio < MIN_SWING_RATIO || self.swing_ratio > MAX_SWING_RATIO {
            return Err(SpecError::InvalidSwingRatio {
                ratio: self.swing_ratio,
            });
        }
        Ok(())
    }

    pub fn effective_cycle_duration_sec(&self) -> f64 {
        self.loop_source_length_sec / self.playrate
    }

    pub fn timeline_duration_for_cycles(&self, cycles: u64) -> Result<f64, SpecError> {
        if cycles == 0 {
            return Err(SpecError::CycleCountInvalid { cycles });
        }
        Ok(self.effective_cycle_duration_sec() * (cycles as f64))
    }

    pub fn warped_phase(&self, norm: f64) -> f64 {
        let u = norm.clamp(0.0, 1.0);
        if (self.swing_ratio - 0.5).abs() <= VALUE_EPSILON {
            return u;
        }
        if u < self.swing_ratio {
            (u / self.swing_ratio) * 0.5
        } else {
            0.5 + ((u - self.swing_ratio) / (1.0 - self.swing_ratio)) * 0.5
        }
    }

    pub fn map_timeline_to_source(
        &self,
        local_time_sec: f64,
        template_length_sec: f64,
    ) -> Result<Option<SourceSampleCoord>, SpecError> {
        self.validate()?;
        if !local_time_sec.is_finite() {
            return Err(SpecError::NonFiniteNumber {
                field: "local_time_sec",
            });
        }
        if local_time_sec < -TIME_EPSILON {
            return Ok(None);
        }
        let clamped_local = local_time_sec.max(0.0);
        let raw_pos = clamped_local * self.playrate + self.start_offset_sec;
        let loop_len = self.loop_source_length_sec;
        let loop_start = self.loop_source_start_sec;
        let max_source = template_length_sec.max(loop_start + loop_len);

        match self.loop_mode {
            LoopMode::Off => {
                if raw_pos < 0.0 || raw_pos > max_source {
                    return Ok(None);
                }
                let phase = (raw_pos / max_source).clamp(0.0, 1.0);
                let effective = if self.reverse {
                    max_source - raw_pos
                } else {
                    raw_pos
                };
                Ok(Some(SourceSampleCoord {
                    source_time_sec: effective.clamp(0.0, template_length_sec),
                    iteration_index: 0,
                    is_reversed_pass: self.reverse,
                    phase_norm: phase,
                }))
            }
            LoopMode::SilenceOutside => {
                if raw_pos < 0.0 || raw_pos > loop_len {
                    return Ok(None);
                }
                let phase = (raw_pos / loop_len).clamp(0.0, 1.0);
                let warped = self.warped_phase(phase);
                let offset = if self.reverse {
                    (1.0 - warped) * loop_len
                } else {
                    warped * loop_len
                };
                Ok(Some(SourceSampleCoord {
                    source_time_sec: (loop_start + offset).clamp(0.0, template_length_sec),
                    iteration_index: 0,
                    is_reversed_pass: self.reverse,
                    phase_norm: phase,
                }))
            }
            LoopMode::FreezeLast => {
                let iter_idx = if raw_pos <= 0.0 {
                    0
                } else {
                    (raw_pos / loop_len).floor() as u64
                };
                let clamped_pos = raw_pos.clamp(0.0, loop_len);
                let phase = (clamped_pos / loop_len).clamp(0.0, 1.0);
                let warped = self.warped_phase(phase);
                let offset = if self.reverse {
                    (1.0 - warped) * loop_len
                } else {
                    warped * loop_len
                };
                Ok(Some(SourceSampleCoord {
                    source_time_sec: (loop_start + offset).clamp(0.0, template_length_sec),
                    iteration_index: iter_idx,
                    is_reversed_pass: self.reverse,
                    phase_norm: phase,
                }))
            }
            LoopMode::Repeat => {
                let cycles = raw_pos / loop_len;
                let iter_floor = cycles.floor();
                let iter_idx = if iter_floor < 0.0 {
                    0
                } else {
                    iter_floor as u64
                };
                let mut wrapped = raw_pos.rem_euclid(loop_len);
                if wrapped.abs() <= TIME_EPSILON && raw_pos > 0.0 {
                    wrapped = 0.0;
                }
                let phase = (wrapped / loop_len).clamp(0.0, 1.0);
                let warped = self.warped_phase(phase);
                let offset = if self.reverse {
                    (1.0 - warped) * loop_len
                } else {
                    warped * loop_len
                };
                Ok(Some(SourceSampleCoord {
                    source_time_sec: (loop_start + offset).clamp(0.0, template_length_sec),
                    iteration_index: iter_idx,
                    is_reversed_pass: self.reverse,
                    phase_norm: phase,
                }))
            }
            LoopMode::PingPong => {
                let cycles = raw_pos / loop_len;
                let iter_signed = cycles.floor() as i64;
                let iter_idx = iter_signed.unsigned_abs();
                let in_cycle = raw_pos.rem_euclid(loop_len);
                let is_odd = iter_signed.rem_euclid(2) != 0;
                let flip = is_odd ^ self.reverse;
                let phase = (in_cycle / loop_len).clamp(0.0, 1.0);
                let warped = self.warped_phase(phase);
                let offset = if flip {
                    (1.0 - warped) * loop_len
                } else {
                    warped * loop_len
                };
                Ok(Some(SourceSampleCoord {
                    source_time_sec: (loop_start + offset).clamp(0.0, template_length_sec),
                    iteration_index: iter_idx,
                    is_reversed_pass: flip,
                    phase_norm: phase,
                }))
            }
        }
    }

    pub fn advance_phase_for_split(&self, split_local_sec: f64) -> Result<f64, SpecError> {
        self.validate()?;
        if !split_local_sec.is_finite() || split_local_sec < 0.0 {
            return Err(SpecError::InvalidPointTime {
                time_sec: split_local_sec,
            });
        }
        let advanced = self.start_offset_sec + split_local_sec * self.playrate;
        match self.loop_mode {
            LoopMode::Repeat => Ok(advanced.rem_euclid(self.loop_source_length_sec)),
            LoopMode::PingPong => Ok(advanced.rem_euclid(self.loop_source_length_sec * 2.0)),
            LoopMode::Off | LoopMode::FreezeLast | LoopMode::SilenceOutside => Ok(advanced),
        }
    }

    pub fn loop_boundary_times_in_instance(&self, instance_length_sec: f64) -> Vec<f64> {
        let mut boundaries = Vec::new();
        if instance_length_sec <= 0.0 || self.loop_mode == LoopMode::Off {
            return boundaries;
        }
        let cycle_dur = self.effective_cycle_duration_sec();
        if cycle_dur <= MIN_LOOP_LENGTH_SEC {
            return boundaries;
        }
        let start_phase = self
            .start_offset_sec
            .rem_euclid(self.loop_source_length_sec);
        let first_boundary = if start_phase <= TIME_EPSILON {
            cycle_dur
        } else {
            (self.loop_source_length_sec - start_phase) / self.playrate
        };
        let mut t = first_boundary;
        let mut count = 0usize;
        while t < instance_length_sec - TIME_EPSILON && count < 4096 {
            boundaries.push(t);
            t += cycle_dur;
            count += 1;
        }
        boundaries
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClampMode {
    HardClamp,
    SoftClip { knee: f64 },
    Fold,
    Wrap,
}

impl ClampMode {
    pub fn validate(&self) -> Result<(), SpecError> {
        if let Self::SoftClip { knee } = *self
            && (!knee.is_finite() || knee < 0.0)
        {
            return Err(SpecError::InvalidKnee { knee });
        }
        Ok(())
    }

    pub fn apply(&self, value: f64, min_val: f64, max_val: f64) -> (f64, bool) {
        if min_val >= max_val {
            return (min_val, true);
        }
        let range = max_val - min_val;
        match *self {
            Self::HardClamp => {
                if value < min_val {
                    (min_val, true)
                } else if value > max_val {
                    (max_val, true)
                } else {
                    (value, false)
                }
            }
            Self::SoftClip { knee } => {
                let effective_knee = knee.min(range * 0.45);
                if effective_knee <= VALUE_EPSILON {
                    if value < min_val {
                        return (min_val, true);
                    }
                    if value > max_val {
                        return (max_val, true);
                    }
                    return (value, false);
                }
                let hi_start = max_val - effective_knee;
                let lo_start = min_val + effective_knee;
                if value > hi_start {
                    let excess = (value - hi_start) / effective_knee;
                    let compressed = excess / (1.0 + excess);
                    (hi_start + compressed * effective_knee, true)
                } else if value < lo_start {
                    let excess = (lo_start - value) / effective_knee;
                    let compressed = excess / (1.0 + excess);
                    (lo_start - compressed * effective_knee, true)
                } else {
                    (value, false)
                }
            }
            Self::Fold => {
                if value >= min_val && value <= max_val {
                    return (value, false);
                }
                let period = 2.0 * range;
                let shifted = (value - min_val).rem_euclid(period);
                let folded = if shifted <= range {
                    min_val + shifted
                } else {
                    max_val - (shifted - range)
                };
                (folded, true)
            }
            Self::Wrap => {
                if value >= min_val && value <= max_val {
                    return (value, false);
                }
                let wrapped = min_val + (value - min_val).rem_euclid(range);
                (wrapped, true)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ValueTransform {
    pub baseline_offset: f64,
    pub amplitude_scale: f64,
    pub pivot: f64,
    pub invert: bool,
    pub clamp_mode: ClampMode,
    pub output_min: f64,
    pub output_max: f64,
}

impl ValueTransform {
    pub fn identity(output_min: f64, output_max: f64) -> Result<Self, SpecError> {
        let transform = Self {
            baseline_offset: 0.0,
            amplitude_scale: 1.0,
            pivot: (output_min + output_max) * 0.5,
            invert: false,
            clamp_mode: ClampMode::HardClamp,
            output_min,
            output_max,
        };
        transform.validate()?;
        Ok(transform)
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if !self.baseline_offset.is_finite() {
            return Err(SpecError::InvalidBaseline {
                value: self.baseline_offset,
            });
        }
        if !self.amplitude_scale.is_finite() {
            return Err(SpecError::InvalidAmplitude {
                value: self.amplitude_scale,
            });
        }
        if !self.pivot.is_finite() {
            return Err(SpecError::NonFiniteNumber { field: "pivot" });
        }
        if !self.output_min.is_finite()
            || !self.output_max.is_finite()
            || self.output_min >= self.output_max
        {
            return Err(SpecError::InvalidPointValue {
                value: self.output_min,
                min: self.output_min,
                max: self.output_max,
            });
        }
        self.clamp_mode.validate()?;
        Ok(())
    }

    pub fn apply(&self, raw_value: f64) -> Result<(f64, bool), SpecError> {
        self.validate()?;
        if !raw_value.is_finite() {
            return Err(SpecError::NonFiniteNumber { field: "raw_value" });
        }
        let centered = raw_value - self.pivot;
        let oriented = if self.invert { -centered } else { centered };
        let scaled = oriented * self.amplitude_scale + self.pivot + self.baseline_offset;
        Ok(self
            .clamp_mode
            .apply(scaled, self.output_min, self.output_max))
    }

    pub fn is_identity(&self) -> bool {
        self.baseline_offset.abs() <= VALUE_EPSILON
            && (self.amplitude_scale - 1.0).abs() <= VALUE_EPSILON
            && !self.invert
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EdgeFadeSpec {
    pub fade_in_sec: f64,
    pub fade_out_sec: f64,
    pub fade_in_shape: CurveShape,
    pub fade_out_shape: CurveShape,
}

impl Default for EdgeFadeSpec {
    fn default() -> Self {
        Self {
            fade_in_sec: 0.0,
            fade_out_sec: 0.0,
            fade_in_shape: CurveShape::Linear,
            fade_out_shape: CurveShape::Linear,
        }
    }
}

impl EdgeFadeSpec {
    pub fn validate(&self, item_length_sec: f64) -> Result<(), SpecError> {
        if !self.fade_in_sec.is_finite() || self.fade_in_sec < 0.0 {
            return Err(SpecError::InvalidFadeLength {
                value: self.fade_in_sec,
                limit: item_length_sec,
            });
        }
        if !self.fade_out_sec.is_finite() || self.fade_out_sec < 0.0 {
            return Err(SpecError::InvalidFadeLength {
                value: self.fade_out_sec,
                limit: item_length_sec,
            });
        }
        if self.fade_in_sec + self.fade_out_sec > item_length_sec + TIME_EPSILON {
            return Err(SpecError::InvalidFadeLength {
                value: self.fade_in_sec + self.fade_out_sec,
                limit: item_length_sec,
            });
        }
        self.fade_in_shape.validate()?;
        self.fade_out_shape.validate()?;
        Ok(())
    }

    pub fn weight(&self, local_time_sec: f64, item_length_sec: f64) -> Result<f64, SpecError> {
        self.validate(item_length_sec)?;
        if local_time_sec < 0.0 || local_time_sec > item_length_sec {
            return Ok(0.0);
        }
        let mut w = 1.0_f64;
        if self.fade_in_sec > TIME_EPSILON && local_time_sec < self.fade_in_sec {
            let t = (local_time_sec / self.fade_in_sec).clamp(0.0, 1.0);
            w = w.min(self.fade_in_shape.interpolate(0.0, 1.0, t));
        }
        let remaining = item_length_sec - local_time_sec;
        if self.fade_out_sec > TIME_EPSILON && remaining < self.fade_out_sec {
            let t = (remaining / self.fade_out_sec).clamp(0.0, 1.0);
            w = w.min(self.fade_out_shape.interpolate(0.0, 1.0, t));
        }
        Ok(w.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlayBlendMode {
    Replace,
    Add,
    Subtract,
    Multiply,
    Max,
    Min,
    WeightedBlend,
}

impl OverlayBlendMode {
    pub fn apply(&self, base_value: f64, item_value: f64, weight: f64) -> f64 {
        let w = weight.clamp(0.0, 1.0);
        let blended = match self {
            Self::Replace => item_value,
            Self::Add => base_value + item_value,
            Self::Subtract => base_value - item_value,
            Self::Multiply => base_value * item_value,
            Self::Max => base_value.max(item_value),
            Self::Min => base_value.min(item_value),
            Self::WeightedBlend => base_value + (item_value - base_value) * w,
        };
        match self {
            Self::WeightedBlend => blended,
            _ => base_value + (blended - base_value) * w,
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::Replace => "replace",
            Self::Add => "add",
            Self::Subtract => "subtract",
            Self::Multiply => "multiply",
            Self::Max => "max",
            Self::Min => "min",
            Self::WeightedBlend => "weighted_blend",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutsideEdgeBehavior {
    Bypass,
    HoldFirst,
    HoldLast,
    UseBaseline,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PoolBinding {
    Pooled {
        pool_id: PoolItemId,
    },
    Unpooled {
        detached_from: Option<PoolItemId>,
        local_template: PoolItemTemplate,
    },
}

impl PoolBinding {
    pub fn pool_id(&self) -> Option<PoolItemId> {
        match self {
            Self::Pooled { pool_id } => Some(*pool_id),
            Self::Unpooled { .. } => None,
        }
    }

    pub fn is_pooled(&self) -> bool {
        matches!(self, Self::Pooled { .. })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AutomationItemInstance {
    pub id: ItemInstanceId,
    pub lane_id: TrackLaneId,
    pub name: String,
    pub start_sec: f64,
    pub length_sec: f64,
    pub priority: i32,
    pub muted: bool,
    pub locked: bool,
    pub binding: PoolBinding,
    pub loop_transform: LoopTransform,
    pub value_transform: ValueTransform,
    pub edge_fade: EdgeFadeSpec,
    pub blend_mode: OverlayBlendMode,
    pub blend_weight: f64,
    pub edge_behavior: OutsideEdgeBehavior,
    pub instance_revision: u64,
}

impl AutomationItemInstance {
    pub fn end_sec(&self) -> f64 {
        self.start_sec + self.length_sec
    }

    pub fn validate(&self) -> Result<(), SpecError> {
        if self.name.trim().is_empty() {
            return Err(SpecError::EmptyName {
                target: "片段实例"
            });
        }
        if !self.start_sec.is_finite() || self.start_sec < 0.0 {
            return Err(SpecError::InvalidPointTime {
                time_sec: self.start_sec,
            });
        }
        if !self.length_sec.is_finite() || self.length_sec <= 0.0 {
            return Err(SpecError::InvalidDuration {
                value: self.length_sec,
            });
        }
        if !self.blend_weight.is_finite() || !(0.0..=1.0).contains(&self.blend_weight) {
            return Err(SpecError::InvalidWeight {
                weight: self.blend_weight,
            });
        }
        self.loop_transform.validate()?;
        self.value_transform.validate()?;
        self.edge_fade.validate(self.length_sec)?;
        Ok(())
    }

    pub fn contains_time(&self, time_sec: f64) -> bool {
        time_sec >= self.start_sec - TIME_EPSILON && time_sec <= self.end_sec() + TIME_EPSILON
    }

    pub fn resolve_template<'a>(
        &'a self,
        registry: &'a PoolRegistry,
    ) -> Result<&'a PoolItemTemplate, SpecError> {
        match &self.binding {
            PoolBinding::Pooled { pool_id } => registry
                .get(*pool_id)
                .ok_or(SpecError::PoolItemNotFound { pool_id: pool_id.0 }),
            PoolBinding::Unpooled { local_template, .. } => Ok(local_template),
        }
    }

    pub fn set_playrate_keep_content(&mut self, new_playrate: f64) -> Result<(), SpecError> {
        if self.locked {
            return Err(SpecError::InstanceLocked {
                instance_id: self.id.0,
            });
        }
        if !new_playrate.is_finite() || !(MIN_PLAYRATE..=MAX_PLAYRATE).contains(&new_playrate) {
            return Err(SpecError::InvalidPlayrate {
                value: new_playrate,
            });
        }
        let ratio = self.loop_transform.playrate / new_playrate;
        let new_length = self.length_sec * ratio;
        if !new_length.is_finite() || new_length <= 0.0 {
            return Err(SpecError::InvalidDuration { value: new_length });
        }
        self.loop_transform.playrate = new_playrate;
        self.length_sec = new_length;
        self.edge_fade.fade_in_sec = (self.edge_fade.fade_in_sec * ratio).min(new_length * 0.5);
        self.edge_fade.fade_out_sec = (self.edge_fade.fade_out_sec * ratio).min(new_length * 0.5);
        self.instance_revision = self.instance_revision.saturating_add(1);
        Ok(())
    }

    pub fn stretch_to_length(&mut self, target_length_sec: f64) -> Result<(), SpecError> {
        if self.locked {
            return Err(SpecError::InstanceLocked {
                instance_id: self.id.0,
            });
        }
        if !target_length_sec.is_finite() || target_length_sec <= 0.0 {
            return Err(SpecError::InvalidDuration {
                value: target_length_sec,
            });
        }
        let new_playrate = self.loop_transform.playrate * (self.length_sec / target_length_sec);
        if !new_playrate.is_finite() || !(MIN_PLAYRATE..=MAX_PLAYRATE).contains(&new_playrate) {
            return Err(SpecError::InvalidPlayrate {
                value: new_playrate,
            });
        }
        let ratio = target_length_sec / self.length_sec;
        self.loop_transform.playrate = new_playrate;
        self.length_sec = target_length_sec;
        self.edge_fade.fade_in_sec =
            (self.edge_fade.fade_in_sec * ratio).min(target_length_sec * 0.5);
        self.edge_fade.fade_out_sec =
            (self.edge_fade.fade_out_sec * ratio).min(target_length_sec * 0.5);
        self.instance_revision = self.instance_revision.saturating_add(1);
        Ok(())
    }

    pub fn trim_left(&mut self, trim_sec: f64) -> Result<(), SpecError> {
        if self.locked {
            return Err(SpecError::InstanceLocked {
                instance_id: self.id.0,
            });
        }
        if !trim_sec.is_finite() || trim_sec < 0.0 || trim_sec >= self.length_sec {
            return Err(SpecError::InvalidDuration { value: trim_sec });
        }
        let next_offset = self.loop_transform.advance_phase_for_split(trim_sec)?;
        self.start_sec += trim_sec;
        self.length_sec -= trim_sec;
        self.loop_transform.start_offset_sec = next_offset;
        self.edge_fade.fade_in_sec = self.edge_fade.fade_in_sec.min(self.length_sec * 0.5);
        self.edge_fade.fade_out_sec = self.edge_fade.fade_out_sec.min(self.length_sec * 0.5);
        self.instance_revision = self.instance_revision.saturating_add(1);
        Ok(())
    }

    pub fn trim_right(&mut self, trim_sec: f64) -> Result<(), SpecError> {
        if self.locked {
            return Err(SpecError::InstanceLocked {
                instance_id: self.id.0,
            });
        }
        if !trim_sec.is_finite() || trim_sec < 0.0 || trim_sec >= self.length_sec {
            return Err(SpecError::InvalidDuration { value: trim_sec });
        }
        self.length_sec -= trim_sec;
        self.edge_fade.fade_in_sec = self.edge_fade.fade_in_sec.min(self.length_sec * 0.5);
        self.edge_fade.fade_out_sec = self.edge_fade.fade_out_sec.min(self.length_sec * 0.5);
        self.instance_revision = self.instance_revision.saturating_add(1);
        Ok(())
    }

    pub fn evaluate_at(
        &self,
        timeline_sec: f64,
        registry: &PoolRegistry,
    ) -> Result<Option<ItemContribution>, SpecError> {
        if self.muted {
            return Ok(None);
        }
        let template = self.resolve_template(registry)?;
        let local_time = timeline_sec - self.start_sec;
        let inside = local_time >= -TIME_EPSILON && local_time <= self.length_sec + TIME_EPSILON;
        if !inside {
            let edge_raw = match self.edge_behavior {
                OutsideEdgeBehavior::Bypass => return Ok(None),
                OutsideEdgeBehavior::HoldFirst => {
                    if local_time < 0.0 {
                        template.evaluate_source(0.0)
                    } else {
                        return Ok(None);
                    }
                }
                OutsideEdgeBehavior::HoldLast => {
                    if local_time > self.length_sec {
                        template.evaluate_source(template.length_sec)
                    } else {
                        return Ok(None);
                    }
                }
                OutsideEdgeBehavior::UseBaseline => {
                    self.value_transform.pivot + self.value_transform.baseline_offset
                }
            };
            let (transformed, _clamped) = self.value_transform.apply(edge_raw)?;
            return Ok(Some(ItemContribution {
                instance_id: self.id,
                pool_id: self.binding.pool_id(),
                source_time_sec: if local_time < 0.0 {
                    0.0
                } else {
                    template.length_sec
                },
                loop_iteration: 0,
                raw_value: edge_raw,
                transformed_value: transformed,
                fade_weight: 1.0,
                blend_mode: self.blend_mode,
                effective_weight: self.blend_weight,
            }));
        }

        let clamped_local = local_time.clamp(0.0, self.length_sec);
        let Some(coord) = self
            .loop_transform
            .map_timeline_to_source(clamped_local, template.length_sec)?
        else {
            return Ok(None);
        };
        let raw_value = template.evaluate_source(coord.source_time_sec);
        let (transformed_value, _clamped) = self.value_transform.apply(raw_value)?;
        let fade_weight = self.edge_fade.weight(clamped_local, self.length_sec)?;
        let effective_weight = (fade_weight * self.blend_weight).clamp(0.0, 1.0);
        Ok(Some(ItemContribution {
            instance_id: self.id,
            pool_id: self.binding.pool_id(),
            source_time_sec: coord.source_time_sec,
            loop_iteration: coord.iteration_index,
            raw_value,
            transformed_value,
            fade_weight,
            blend_mode: self.blend_mode,
            effective_weight,
        }))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ItemContribution {
    pub instance_id: ItemInstanceId,
    pub pool_id: Option<PoolItemId>,
    pub source_time_sec: f64,
    pub loop_iteration: u64,
    pub raw_value: f64,
    pub transformed_value: f64,
    pub fade_weight: f64,
    pub blend_mode: OverlayBlendMode,
    pub effective_weight: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EvaluationSample {
    pub time_sec: f64,
    pub base_value: f64,
    pub item_contributions: Vec<ItemContribution>,
    pub final_value: f64,
    pub active_instance_count: usize,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverlapConflict {
    pub lane_id: TrackLaneId,
    pub first_id: ItemInstanceId,
    pub second_id: ItemInstanceId,
    pub overlap_start_sec: f64,
    pub overlap_end_sec: f64,
    pub overlap_duration_sec: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CurveStatistics {
    pub sample_count: usize,
    pub min_value: f64,
    pub max_value: f64,
    pub mean_value: f64,
    pub rms_value: f64,
    pub max_slew_per_sec: f64,
    pub clamped_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackAutomationLane {
    pub id: TrackLaneId,
    pub name: String,
    pub base_curve: AutomationCurve,
    pub default_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub bypassed: bool,
    pub instances: BTreeMap<ItemInstanceId, AutomationItemInstance>,
}

impl TrackAutomationLane {
    pub fn new(
        id: TrackLaneId,
        name: String,
        default_value: f64,
        min_value: f64,
        max_value: f64,
    ) -> Result<Self, SpecError> {
        if name.trim().is_empty() {
            return Err(SpecError::EmptyName {
                target: "自动化轨道",
            });
        }
        if !min_value.is_finite() || !max_value.is_finite() || min_value >= max_value {
            return Err(SpecError::InvalidPointValue {
                value: default_value,
                min: min_value,
                max: max_value,
            });
        }
        if !default_value.is_finite() || default_value < min_value || default_value > max_value {
            return Err(SpecError::InvalidPointValue {
                value: default_value,
                min: min_value,
                max: max_value,
            });
        }
        Ok(Self {
            id,
            name,
            base_curve: AutomationCurve::empty(),
            default_value,
            min_value,
            max_value,
            bypassed: false,
            instances: BTreeMap::new(),
        })
    }

    pub fn ordered_instances(&self) -> Vec<&AutomationItemInstance> {
        let mut items: Vec<&AutomationItemInstance> = self.instances.values().collect();
        items.sort_by(|a, b| {
            a.priority
                .cmp(&b.priority)
                .then_with(|| a.start_sec.total_cmp(&b.start_sec))
                .then_with(|| a.id.cmp(&b.id))
        });
        items
    }

    pub fn evaluate_sample(
        &self,
        time_sec: f64,
        registry: &PoolRegistry,
    ) -> Result<EvaluationSample, SpecError> {
        if !time_sec.is_finite() || time_sec < 0.0 {
            return Err(SpecError::InvalidPointTime { time_sec });
        }
        let base_value = self.base_curve.evaluate(time_sec, self.default_value);
        if self.bypassed {
            let clamped_base = base_value.clamp(self.min_value, self.max_value);
            return Ok(EvaluationSample {
                time_sec,
                base_value,
                item_contributions: Vec::new(),
                final_value: clamped_base,
                active_instance_count: 0,
                was_clamped: (clamped_base - base_value).abs() > VALUE_EPSILON,
            });
        }
        let mut acc = base_value;
        let mut contributions = Vec::new();
        for inst in self.ordered_instances() {
            if let Some(contrib) = inst.evaluate_at(time_sec, registry)? {
                acc = contrib.blend_mode.apply(
                    acc,
                    contrib.transformed_value,
                    contrib.effective_weight,
                );
                contributions.push(contrib);
            }
        }
        let clamped = acc.clamp(self.min_value, self.max_value);
        let was_clamped = (clamped - acc).abs() > VALUE_EPSILON;
        Ok(EvaluationSample {
            time_sec,
            base_value,
            active_instance_count: contributions.len(),
            item_contributions: contributions,
            final_value: clamped,
            was_clamped,
        })
    }

    pub fn detect_overlaps(&self) -> Vec<OverlapConflict> {
        let mut list: Vec<&AutomationItemInstance> = self.instances.values().collect();
        list.sort_by(|a, b| {
            a.start_sec
                .total_cmp(&b.start_sec)
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut conflicts = Vec::new();
        for i in 0..list.len() {
            let a = list[i];
            let a_end = a.end_sec();
            for b in list.iter().skip(i + 1) {
                if b.start_sec >= a_end - TIME_EPSILON {
                    break;
                }
                let overlap_end = a_end.min(b.end_sec());
                let overlap_dur = overlap_end - b.start_sec;
                if overlap_dur > TIME_EPSILON {
                    conflicts.push(OverlapConflict {
                        lane_id: self.id,
                        first_id: a.id,
                        second_id: b.id,
                        overlap_start_sec: b.start_sec,
                        overlap_end_sec: overlap_end,
                        overlap_duration_sec: overlap_dur,
                    });
                }
            }
        }
        conflicts
    }

    pub fn collect_breakpoints(&self, start_sec: f64, end_sec: f64) -> Result<Vec<f64>, SpecError> {
        if !start_sec.is_finite() || !end_sec.is_finite() || start_sec < 0.0 || end_sec <= start_sec
        {
            return Err(SpecError::InvalidTimeRange {
                start: start_sec,
                end: end_sec,
            });
        }
        let mut raw_points = vec![start_sec, end_sec];
        for p in self.base_curve.points() {
            if p.time_sec > start_sec + TIME_EPSILON && p.time_sec < end_sec - TIME_EPSILON {
                raw_points.push(p.time_sec);
            }
        }
        for inst in self.instances.values() {
            let s = inst.start_sec;
            let e = inst.end_sec();
            for candidate in [
                s,
                e,
                s + inst.edge_fade.fade_in_sec,
                e - inst.edge_fade.fade_out_sec,
            ] {
                if candidate > start_sec + TIME_EPSILON && candidate < end_sec - TIME_EPSILON {
                    raw_points.push(candidate);
                }
            }
            for boundary in inst
                .loop_transform
                .loop_boundary_times_in_instance(inst.length_sec)
            {
                let t = s + boundary;
                if t > start_sec + TIME_EPSILON && t < end_sec - TIME_EPSILON {
                    raw_points.push(t);
                }
            }
        }
        raw_points.sort_by(|a, b| a.total_cmp(b));
        let mut deduped: Vec<f64> = Vec::with_capacity(raw_points.len());
        for t in raw_points {
            if let Some(last) = deduped.last()
                && (t - last).abs() <= TIME_EPSILON
            {
                continue;
            }
            deduped.push(t);
        }
        Ok(deduped)
    }

    pub fn sample_uniform(
        &self,
        start_sec: f64,
        end_sec: f64,
        step_sec: f64,
        registry: &PoolRegistry,
    ) -> Result<Vec<EvaluationSample>, SpecError> {
        if !start_sec.is_finite() || !end_sec.is_finite() || start_sec < 0.0 || end_sec <= start_sec
        {
            return Err(SpecError::InvalidTimeRange {
                start: start_sec,
                end: end_sec,
            });
        }
        if !step_sec.is_finite() || step_sec <= 0.0 {
            return Err(SpecError::InvalidSampleStep { step_sec });
        }
        let est = ((end_sec - start_sec) / step_sec).ceil() as usize + 1;
        if est > MAX_BAKE_SAMPLES {
            return Err(SpecError::TooManyBakeSamples {
                count: est,
                limit: MAX_BAKE_SAMPLES,
            });
        }
        let mut samples = Vec::with_capacity(est);
        let mut t = start_sec;
        while t < end_sec - TIME_EPSILON {
            samples.push(self.evaluate_sample(t, registry)?);
            t += step_sec;
        }
        samples.push(self.evaluate_sample(end_sec, registry)?);
        Ok(samples)
    }

    pub fn bake_to_curve(
        &self,
        start_sec: f64,
        end_sec: f64,
        step_sec: f64,
        simplify_tolerance: f64,
        registry: &PoolRegistry,
    ) -> Result<AutomationCurve, SpecError> {
        let samples = self.sample_uniform(start_sec, end_sec, step_sec, registry)?;
        let mut pts = Vec::with_capacity(samples.len());
        for (idx, sample) in samples.iter().enumerate() {
            pts.push(EnvelopePoint::new(
                EnvelopePointId(idx as u64 + 1),
                sample.time_sec - start_sec,
                sample.final_value,
                CurveShape::Linear,
            )?);
        }
        let curve = AutomationCurve::from_unsorted(pts)?;
        curve.simplify(simplify_tolerance)
    }

    pub fn compute_statistics(samples: &[EvaluationSample]) -> Result<CurveStatistics, SpecError> {
        if samples.is_empty() {
            return Err(SpecError::EmptyBatch);
        }
        let mut min_v = samples[0].final_value;
        let mut max_v = samples[0].final_value;
        let mut sum = 0.0_f64;
        let mut sum_sq = 0.0_f64;
        let mut max_slew = 0.0_f64;
        let mut clamped = 0usize;

        for (idx, s) in samples.iter().enumerate() {
            let v = s.final_value;
            if v < min_v {
                min_v = v;
            }
            if v > max_v {
                max_v = v;
            }
            sum += v;
            sum_sq += v * v;
            if s.was_clamped {
                clamped += 1;
            }
            if idx > 0 {
                let dt = s.time_sec - samples[idx - 1].time_sec;
                if dt > TIME_EPSILON {
                    let slew = (v - samples[idx - 1].final_value).abs() / dt;
                    if slew > max_slew {
                        max_slew = slew;
                    }
                }
            }
        }
        let n = samples.len() as f64;
        Ok(CurveStatistics {
            sample_count: samples.len(),
            min_value: min_v,
            max_value: max_v,
            mean_value: sum / n,
            rms_value: (sum_sq / n).sqrt(),
            max_slew_per_sec: max_slew,
            clamped_samples: clamped,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditRecord {
    pub sequence: u64,
    pub action: String,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineSummary {
    pub pool_count: usize,
    pub lane_count: usize,
    pub total_instances: usize,
    pub pooled_instances: usize,
    pub unpooled_instances: usize,
    pub orphan_pool_count: usize,
    pub overlap_conflict_count: usize,
    pub audit_count: usize,
}

#[derive(Debug, Clone)]
pub struct PoolLoopStretchEngine {
    pub registry: PoolRegistry,
    pub lanes: BTreeMap<TrackLaneId, TrackAutomationLane>,
    next_pool_id: u64,
    next_lane_id: u64,
    next_instance_id: u64,
    next_audit_seq: u64,
    audit_log: Vec<AuditRecord>,
}

impl Default for PoolLoopStretchEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl PoolLoopStretchEngine {
    pub fn new() -> Self {
        Self {
            registry: PoolRegistry::new(),
            lanes: BTreeMap::new(),
            next_pool_id: 1,
            next_lane_id: 1,
            next_instance_id: 1,
            next_audit_seq: 1,
            audit_log: Vec::new(),
        }
    }

    fn record_audit(&mut self, action: &str, target: String) {
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        self.audit_log.push(AuditRecord {
            sequence: seq,
            action: action.to_string(),
            target,
        });
    }

    pub fn audit_log(&self) -> &[AuditRecord] {
        &self.audit_log
    }

    pub fn create_lane(
        &mut self,
        name: String,
        default_value: f64,
        min_value: f64,
        max_value: f64,
    ) -> Result<TrackLaneId, SpecError> {
        let id = TrackLaneId(self.next_lane_id);
        let lane = TrackAutomationLane::new(id, name.clone(), default_value, min_value, max_value)?;
        self.lanes.insert(id, lane);
        self.next_lane_id += 1;
        self.record_audit("create_lane", format!("{}:{}", id.0, name));
        Ok(id)
    }

    pub fn set_lane_base_curve(
        &mut self,
        lane_id: TrackLaneId,
        curve: AutomationCurve,
    ) -> Result<(), SpecError> {
        let lane = self
            .lanes
            .get_mut(&lane_id)
            .ok_or(SpecError::LaneNotFound { lane_id: lane_id.0 })?;
        curve.validate_value_bounds(lane.min_value, lane.max_value)?;
        lane.base_curve = curve;
        self.record_audit("set_lane_base_curve", format!("{}", lane_id.0));
        Ok(())
    }

    pub fn create_pool_item(
        &mut self,
        name: String,
        length_sec: f64,
        curve: AutomationCurve,
        value_min: f64,
        value_max: f64,
    ) -> Result<PoolItemId, SpecError> {
        let id = PoolItemId(self.next_pool_id);
        let template =
            PoolItemTemplate::new(id, name.clone(), length_sec, curve, value_min, value_max)?;
        self.registry.insert(template)?;
        self.next_pool_id += 1;
        self.record_audit("create_pool_item", format!("{}:{}", id.0, name));
        Ok(id)
    }

    pub fn update_pool_curve(
        &mut self,
        pool_id: PoolItemId,
        curve: AutomationCurve,
    ) -> Result<u64, SpecError> {
        let tpl = self
            .registry
            .get_mut(pool_id)
            .ok_or(SpecError::PoolItemNotFound { pool_id: pool_id.0 })?;
        tpl.replace_curve(curve)?;
        let rev = tpl.revision;
        self.record_audit("update_pool_curve", format!("{}:rev={rev}", pool_id.0));
        Ok(rev)
    }

    pub fn count_pool_references(&self, pool_id: PoolItemId) -> usize {
        let mut count = 0usize;
        for lane in self.lanes.values() {
            for inst in lane.instances.values() {
                if inst.binding.pool_id() == Some(pool_id) {
                    count += 1;
                }
            }
        }
        count
    }

    pub fn delete_pool_item(&mut self, pool_id: PoolItemId) -> Result<PoolItemTemplate, SpecError> {
        let ref_count = self.count_pool_references(pool_id);
        if ref_count > 0 {
            return Err(SpecError::PoolInUse {
                pool_id: pool_id.0,
                ref_count,
            });
        }
        let removed = self.registry.remove(pool_id)?;
        self.record_audit("delete_pool_item", format!("{}", pool_id.0));
        Ok(removed)
    }

    pub fn cleanup_orphan_pools(&mut self) -> Vec<PoolItemId> {
        let orphans: Vec<PoolItemId> = self
            .registry
            .all_ids()
            .into_iter()
            .filter(|id| self.count_pool_references(*id) == 0)
            .collect();
        for id in &orphans {
            let _ = self.registry.remove(*id);
        }
        if !orphans.is_empty() {
            self.record_audit("cleanup_orphan_pools", format!("count={}", orphans.len()));
        }
        orphans
    }

    #[allow(clippy::too_many_arguments)]
    pub fn spawn_pooled_instance(
        &mut self,
        lane_id: TrackLaneId,
        pool_id: PoolItemId,
        name: String,
        start_sec: f64,
        length_sec: f64,
        loop_transform: LoopTransform,
        value_transform: ValueTransform,
        edge_fade: EdgeFadeSpec,
        blend_mode: OverlayBlendMode,
        blend_weight: f64,
        priority: i32,
    ) -> Result<ItemInstanceId, SpecError> {
        if !self.registry.contains(pool_id) {
            return Err(SpecError::PoolItemNotFound { pool_id: pool_id.0 });
        }
        if !self.lanes.contains_key(&lane_id) {
            return Err(SpecError::LaneNotFound { lane_id: lane_id.0 });
        }
        let id = ItemInstanceId(self.next_instance_id);
        let inst = AutomationItemInstance {
            id,
            lane_id,
            name: name.clone(),
            start_sec,
            length_sec,
            priority,
            muted: false,
            locked: false,
            binding: PoolBinding::Pooled { pool_id },
            loop_transform,
            value_transform,
            edge_fade,
            blend_mode,
            blend_weight,
            edge_behavior: OutsideEdgeBehavior::Bypass,
            instance_revision: 1,
        };
        inst.validate()?;
        if let Some(lane) = self.lanes.get_mut(&lane_id) {
            lane.instances.insert(id, inst);
        }
        self.next_instance_id += 1;
        self.record_audit(
            "spawn_pooled_instance",
            format!("inst={}:pool={}:lane={}", id.0, pool_id.0, lane_id.0),
        );
        Ok(id)
    }

    pub fn find_instance(&self, instance_id: ItemInstanceId) -> Option<&AutomationItemInstance> {
        for lane in self.lanes.values() {
            if let Some(inst) = lane.instances.get(&instance_id) {
                return Some(inst);
            }
        }
        None
    }

    pub fn find_instance_mut(
        &mut self,
        instance_id: ItemInstanceId,
    ) -> Option<&mut AutomationItemInstance> {
        for lane in self.lanes.values_mut() {
            if let Some(inst) = lane.instances.get_mut(&instance_id) {
                return Some(inst);
            }
        }
        None
    }

    pub fn unpool_instance(&mut self, instance_id: ItemInstanceId) -> Result<(), SpecError> {
        let (pool_id, locked) = {
            let inst = self
                .find_instance(instance_id)
                .ok_or(SpecError::InstanceNotFound {
                    instance_id: instance_id.0,
                })?;
            match &inst.binding {
                PoolBinding::Pooled { pool_id } => (*pool_id, inst.locked),
                PoolBinding::Unpooled { .. } => return Ok(()),
            }
        };
        if locked {
            return Err(SpecError::InstanceLocked {
                instance_id: instance_id.0,
            });
        }
        let cloned_template = self
            .registry
            .get(pool_id)
            .ok_or(SpecError::PoolItemNotFound { pool_id: pool_id.0 })?
            .clone();
        if let Some(inst) = self.find_instance_mut(instance_id) {
            inst.binding = PoolBinding::Unpooled {
                detached_from: Some(pool_id),
                local_template: cloned_template,
            };
            inst.instance_revision = inst.instance_revision.saturating_add(1);
        }
        self.record_audit(
            "unpool_instance",
            format!("inst={}:from_pool={}", instance_id.0, pool_id.0),
        );
        Ok(())
    }

    pub fn repool_instance(
        &mut self,
        instance_id: ItemInstanceId,
        target_pool_id: PoolItemId,
    ) -> Result<(), SpecError> {
        if !self.registry.contains(target_pool_id) {
            return Err(SpecError::PoolItemNotFound {
                pool_id: target_pool_id.0,
            });
        }
        let inst = self
            .find_instance_mut(instance_id)
            .ok_or(SpecError::InstanceNotFound {
                instance_id: instance_id.0,
            })?;
        if inst.locked {
            return Err(SpecError::InstanceLocked {
                instance_id: instance_id.0,
            });
        }
        inst.binding = PoolBinding::Pooled {
            pool_id: target_pool_id,
        };
        inst.instance_revision = inst.instance_revision.saturating_add(1);
        self.record_audit(
            "repool_instance",
            format!("inst={}:to_pool={}", instance_id.0, target_pool_id.0),
        );
        Ok(())
    }

    pub fn duplicate_instance_pooled(
        &mut self,
        source_id: ItemInstanceId,
        target_lane_id: TrackLaneId,
        new_start_sec: f64,
    ) -> Result<ItemInstanceId, SpecError> {
        if !self.lanes.contains_key(&target_lane_id) {
            return Err(SpecError::LaneNotFound {
                lane_id: target_lane_id.0,
            });
        }
        let mut cloned = self
            .find_instance(source_id)
            .ok_or(SpecError::InstanceNotFound {
                instance_id: source_id.0,
            })?
            .clone();
        let new_id = ItemInstanceId(self.next_instance_id);
        cloned.id = new_id;
        cloned.lane_id = target_lane_id;
        cloned.start_sec = new_start_sec;
        cloned.locked = false;
        cloned.instance_revision = 1;
        cloned.validate()?;
        if let Some(lane) = self.lanes.get_mut(&target_lane_id) {
            lane.instances.insert(new_id, cloned);
        }
        self.next_instance_id += 1;
        self.record_audit(
            "duplicate_instance_pooled",
            format!("src={}:new={}", source_id.0, new_id.0),
        );
        Ok(new_id)
    }

    pub fn duplicate_instance_unpooled(
        &mut self,
        source_id: ItemInstanceId,
        target_lane_id: TrackLaneId,
        new_start_sec: f64,
    ) -> Result<ItemInstanceId, SpecError> {
        let new_id = self.duplicate_instance_pooled(source_id, target_lane_id, new_start_sec)?;
        self.unpool_instance(new_id)?;
        Ok(new_id)
    }

    pub fn split_instance_at(
        &mut self,
        instance_id: ItemInstanceId,
        split_timeline_sec: f64,
    ) -> Result<(ItemInstanceId, ItemInstanceId), SpecError> {
        let (lane_id, original) = {
            let inst = self
                .find_instance(instance_id)
                .ok_or(SpecError::InstanceNotFound {
                    instance_id: instance_id.0,
                })?;
            (inst.lane_id, inst.clone())
        };
        if original.locked {
            return Err(SpecError::InstanceLocked {
                instance_id: instance_id.0,
            });
        }
        let end_sec = original.end_sec();
        if !split_timeline_sec.is_finite()
            || split_timeline_sec <= original.start_sec + TIME_EPSILON
            || split_timeline_sec >= end_sec - TIME_EPSILON
        {
            return Err(SpecError::SplitOutOfRange {
                split_sec: split_timeline_sec,
                start_sec: original.start_sec,
                end_sec,
            });
        }
        let left_len = split_timeline_sec - original.start_sec;
        let right_len = end_sec - split_timeline_sec;
        let right_offset = original.loop_transform.advance_phase_for_split(left_len)?;

        let mut left = original.clone();
        left.length_sec = left_len;
        left.edge_fade.fade_out_sec = 0.0;
        left.edge_fade.fade_in_sec = left.edge_fade.fade_in_sec.min(left_len);
        left.instance_revision = left.instance_revision.saturating_add(1);

        let right_id = ItemInstanceId(self.next_instance_id);
        let mut right = original;
        right.id = right_id;
        right.start_sec = split_timeline_sec;
        right.length_sec = right_len;
        right.loop_transform.start_offset_sec = right_offset;
        right.edge_fade.fade_in_sec = 0.0;
        right.edge_fade.fade_out_sec = right.edge_fade.fade_out_sec.min(right_len);
        right.instance_revision = 1;

        left.validate()?;
        right.validate()?;

        if let Some(lane) = self.lanes.get_mut(&lane_id) {
            lane.instances.insert(left.id, left);
            lane.instances.insert(right.id, right);
        }
        self.next_instance_id += 1;
        self.record_audit(
            "split_instance_at",
            format!(
                "left={}:right={}:at={split_timeline_sec:.4}",
                instance_id.0, right_id.0
            ),
        );
        Ok((instance_id, right_id))
    }

    pub fn batch_shift_baseline(
        &mut self,
        instance_ids: &[ItemInstanceId],
        delta: f64,
    ) -> Result<usize, SpecError> {
        if instance_ids.is_empty() {
            return Err(SpecError::EmptyBatch);
        }
        if !delta.is_finite() {
            return Err(SpecError::InvalidBaseline { value: delta });
        }
        let mut updated = 0usize;
        for id in instance_ids {
            let inst = self
                .find_instance_mut(*id)
                .ok_or(SpecError::InstanceNotFound { instance_id: id.0 })?;
            if inst.locked {
                return Err(SpecError::InstanceLocked { instance_id: id.0 });
            }
            inst.value_transform.baseline_offset += delta;
            inst.instance_revision = inst.instance_revision.saturating_add(1);
            updated += 1;
        }
        self.record_audit(
            "batch_shift_baseline",
            format!("count={updated}:delta={delta}"),
        );
        Ok(updated)
    }

    pub fn evaluate_lane(
        &self,
        lane_id: TrackLaneId,
        time_sec: f64,
    ) -> Result<EvaluationSample, SpecError> {
        let lane = self
            .lanes
            .get(&lane_id)
            .ok_or(SpecError::LaneNotFound { lane_id: lane_id.0 })?;
        lane.evaluate_sample(time_sec, &self.registry)
    }

    pub fn summary(&self) -> EngineSummary {
        let mut total_instances = 0usize;
        let mut pooled_instances = 0usize;
        let mut unpooled_instances = 0usize;
        let mut overlap_conflict_count = 0usize;
        for lane in self.lanes.values() {
            overlap_conflict_count += lane.detect_overlaps().len();
            for inst in lane.instances.values() {
                total_instances += 1;
                if inst.binding.is_pooled() {
                    pooled_instances += 1;
                } else {
                    unpooled_instances += 1;
                }
            }
        }
        let orphan_pool_count = self
            .registry
            .all_ids()
            .into_iter()
            .filter(|id| self.count_pool_references(*id) == 0)
            .count();
        EngineSummary {
            pool_count: self.registry.len(),
            lane_count: self.lanes.len(),
            total_instances,
            pooled_instances,
            unpooled_instances,
            orphan_pool_count,
            overlap_conflict_count,
            audit_count: self.audit_log.len(),
        }
    }

    pub fn verify_invariants(&self) -> Vec<String> {
        let mut issues = Vec::new();
        for (lane_id, lane) in &self.lanes {
            if lane.min_value >= lane.max_value {
                issues.push(format!("轨道 {} 范围无效", lane_id.0));
            }
            for (inst_id, inst) in &lane.instances {
                if inst.lane_id != *lane_id {
                    issues.push(format!(
                        "实例 {} 所属轨道标记 {} 与容器轨道 {} 不一致",
                        inst_id.0, inst.lane_id.0, lane_id.0
                    ));
                }
                if let Err(err) = inst.validate() {
                    issues.push(format!("实例 {} 校验失败：{err}", inst_id.0));
                }
                if let PoolBinding::Pooled { pool_id } = inst.binding
                    && !self.registry.contains(pool_id)
                {
                    issues.push(format!(
                        "实例 {} 引用了不存在的池模板 {}",
                        inst_id.0, pool_id.0
                    ));
                }
            }
        }
        issues
    }

    pub fn export_snapshot_text(&self) -> String {
        let mut lines = Vec::new();
        lines.push("FORMAT=AUTO_CTRL_W87_V1".to_string());
        for (pool_id, tpl) in self.registry.iter() {
            lines.push(format!(
                "POOL|{}|{}|{:.6}|{:.6}|{:.6}|{}|{}",
                pool_id.0,
                tpl.name,
                tpl.length_sec,
                tpl.value_min,
                tpl.value_max,
                tpl.revision,
                tpl.curve.len()
            ));
            for p in tpl.curve.points() {
                lines.push(format!(
                    "POOL_PT|{}|{}|{:.6}|{:.6}|{}",
                    pool_id.0,
                    p.id.0,
                    p.time_sec,
                    p.value,
                    p.shape.code()
                ));
            }
        }
        for (lane_id, lane) in &self.lanes {
            lines.push(format!(
                "LANE|{}|{}|{:.6}|{:.6}|{:.6}|{}",
                lane_id.0,
                lane.name,
                lane.default_value,
                lane.min_value,
                lane.max_value,
                if lane.bypassed { 1 } else { 0 }
            ));
            for (inst_id, inst) in &lane.instances {
                let bind = match &inst.binding {
                    PoolBinding::Pooled { pool_id } => format!("pooled:{}", pool_id.0),
                    PoolBinding::Unpooled { detached_from, .. } => match detached_from {
                        Some(pid) => format!("unpooled:{}", pid.0),
                        None => "unpooled:none".to_string(),
                    },
                };
                lines.push(format!(
                    "INST|{}|{}|{}|{:.6}|{:.6}|{}|{}|{:.6}|{:.6}|{}|{:.6}|{:.6}|{}|{}",
                    inst_id.0,
                    lane_id.0,
                    inst.name,
                    inst.start_sec,
                    inst.length_sec,
                    inst.priority,
                    bind,
                    inst.loop_transform.start_offset_sec,
                    inst.loop_transform.playrate,
                    inst.loop_transform.loop_mode.code(),
                    inst.value_transform.baseline_offset,
                    inst.value_transform.amplitude_scale,
                    inst.blend_mode.code(),
                    if inst.muted { 1 } else { 0 }
                ));
            }
        }
        lines.join("\n")
    }

    pub fn validate_snapshot_header(snapshot: &str) -> Result<usize, SpecError> {
        let mut line_count = 0usize;
        for (idx, line) in snapshot.lines().enumerate() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if idx == 0 && trimmed != "FORMAT=AUTO_CTRL_W87_V1" {
                return Err(SpecError::InvalidSnapshotLine {
                    line_no: 1,
                    detail: "缺少有效快照头标识".to_string(),
                });
            }
            let prefix_ok = trimmed.starts_with("FORMAT=")
                || trimmed.starts_with("POOL|")
                || trimmed.starts_with("POOL_PT|")
                || trimmed.starts_with("LANE|")
                || trimmed.starts_with("INST|");
            if !prefix_ok {
                return Err(SpecError::InvalidSnapshotLine {
                    line_no: idx + 1,
                    detail: "未知记录类型前缀".to_string(),
                });
            }
            line_count += 1;
        }
        if line_count == 0 {
            return Err(SpecError::InvalidSnapshotLine {
                line_no: 1,
                detail: "快照内容为空".to_string(),
            });
        }
        Ok(line_count)
    }
}

#[cfg(test)]
mod tests;
