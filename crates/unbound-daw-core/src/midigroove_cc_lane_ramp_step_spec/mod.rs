use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const STANDARD_PPQ: u64 = 960;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_CC_NUMBER: u8 = 127;
const MAX_CC_VALUE_7BIT: u16 = 127;
const MAX_CC_VALUE_14BIT: u16 = 16_383;
const MAX_POINTS_PER_LANE: usize = 512;
const MAX_CURVATURE_MILLI: i32 = 4_000;
const MIN_BAKE_SAMPLES: usize = 2;
const MAX_BAKE_SAMPLES: usize = 4_096;

pub fn standard_ppq() -> u64 {
    STANDARD_PPQ
}

pub fn max_points_per_lane() -> usize {
    MAX_POINTS_PER_LANE
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcResolution {
    SevenBit,
    FourteenBit,
}

impl CcResolution {
    pub fn max_value(self) -> u16 {
        match self {
            Self::SevenBit => MAX_CC_VALUE_7BIT,
            Self::FourteenBit => MAX_CC_VALUE_14BIT,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::SevenBit => "7位标准CC",
            Self::FourteenBit => "14位高精度CC",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcInterpolationMode {
    StepHold,
    StepMidpoint,
    LinearRamp,
    ExponentialRamp { curvature_milli: i32 },
    SmoothRamp,
}

impl CcInterpolationMode {
    pub fn validate(self) -> Result<(), CcLaneRampStepError> {
        match self {
            Self::ExponentialRamp { curvature_milli } => {
                if !(-MAX_CURVATURE_MILLI..=MAX_CURVATURE_MILLI).contains(&curvature_milli) {
                    return Err(CcLaneRampStepError::CurvatureOutOfRange { curvature_milli });
                }
                Ok(())
            }
            Self::StepHold | Self::StepMidpoint | Self::LinearRamp | Self::SmoothRamp => Ok(()),
        }
    }

    pub fn is_step(self) -> bool {
        matches!(self, Self::StepHold | Self::StepMidpoint)
    }

    pub fn is_ramp(self) -> bool {
        !self.is_step()
    }

    pub fn mode_tag(self) -> u8 {
        match self {
            Self::StepHold => 0,
            Self::StepMidpoint => 1,
            Self::LinearRamp => 2,
            Self::ExponentialRamp { .. } => 3,
            Self::SmoothRamp => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryClampPolicy {
    HoldEndpoint,
    DefaultValue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcThinningMode {
    Exact,
    GridQuantized {
        step_ticks: u64,
    },
    DeltaThreshold {
        min_value_delta: u16,
        min_tick_gap: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CcLaneRampStepError {
    ChannelOutOfRange {
        channel: u8,
    },
    ControllerOutOfRange {
        controller: u8,
    },
    ValueOutOfRange {
        value: u16,
        max: u16,
    },
    CurvatureOutOfRange {
        curvature_milli: i32,
    },
    TooManyPoints {
        count: usize,
        max: usize,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    ZeroStepTicks,
    EmptyLane,
    LaneNotFound {
        channel: u8,
        controller: u8,
    },
    PointNotFound {
        tick: u64,
    },
    InvalidBakeSampleCount {
        sample_count: usize,
        min: usize,
        max: usize,
    },
}

impl fmt::Display for CcLaneRampStepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道号超出有效范围 0..=15：{channel}")
            }
            Self::ControllerOutOfRange { controller } => {
                write!(f, "MIDI CC 控制器编号超出有效范围 0..=127：{controller}")
            }
            Self::ValueOutOfRange { value, max } => {
                write!(f, "MIDI CC 数值 {value} 超出当前分辨率上限 {max}")
            }
            Self::CurvatureOutOfRange { curvature_milli } => {
                write!(
                    f,
                    "斜坡曲率 {curvature_milli} 超出允许范围 -{MAX_CURVATURE_MILLI}..={MAX_CURVATURE_MILLI}"
                )
            }
            Self::TooManyPoints { count, max } => {
                write!(f, "CC 泳道关键帧数量 {count} 超过上限 {max}")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(f, "无效的时间区间：起点 {start_tick} 大于终点 {end_tick}")
            }
            Self::ZeroStepTicks => write!(f, "采样步长必须大于 0 tick"),
            Self::EmptyLane => write!(f, "MIDI CC 曲线泳道为空，无法执行采样或烘焙"),
            Self::LaneNotFound {
                channel,
                controller,
            } => {
                write!(f, "未找到通道 {channel} 控制器 {controller} 对应的 CC 泳道")
            }
            Self::PointNotFound { tick } => {
                write!(f, "未找到时间位置 {tick} 对应的 CC 关键帧")
            }
            Self::InvalidBakeSampleCount {
                sample_count,
                min,
                max,
            } => {
                write!(f, "烘焙采样点数 {sample_count} 超出有效范围 {min}..={max}")
            }
        }
    }
}

impl Error for CcLaneRampStepError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CcLaneKey {
    pub channel: u8,
    pub controller: u8,
}

impl CcLaneKey {
    pub fn new(channel: u8, controller: u8) -> Result<Self, CcLaneRampStepError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(CcLaneRampStepError::ChannelOutOfRange { channel });
        }
        if controller > MAX_CC_NUMBER {
            return Err(CcLaneRampStepError::ControllerOutOfRange { controller });
        }
        Ok(Self {
            channel,
            controller,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcControlPoint {
    pub tick: u64,
    pub value: u16,
    pub mode: CcInterpolationMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcSampledEvent {
    pub tick: u64,
    pub channel: u8,
    pub controller: u8,
    pub value: u16,
    pub resolution: CcResolution,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcLaneSummary {
    pub point_count: usize,
    pub step_segment_count: usize,
    pub ramp_segment_count: usize,
    pub min_value: Option<u16>,
    pub max_value: Option<u16>,
    pub span_ticks: u64,
    pub used_mode_tags: BTreeSet<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BakedCcRampTable {
    pub key: CcLaneKey,
    pub start_tick: u64,
    pub end_tick: u64,
    pub resolution: CcResolution,
    pub values: Vec<u16>,
}

impl BakedCcRampTable {
    pub fn lookup_tick(&self, tick: u64) -> u16 {
        let len = self.values.len();
        if len == 0 {
            return 0;
        }
        if len == 1 || tick <= self.start_tick || self.end_tick <= self.start_tick {
            return self.values[0];
        }
        if tick >= self.end_tick {
            return self.values[len - 1];
        }
        let span = (self.end_tick - self.start_tick) as f64;
        let norm = ((tick - self.start_tick) as f64) / span;
        let scaled = norm * ((len - 1) as f64);
        let base_idx = scaled as usize;
        let next_idx = (base_idx + 1).min(len - 1);
        let frac = scaled - (base_idx as f64);
        let a = self.values[base_idx] as f64;
        let b = self.values[next_idx] as f64;
        let interpolated = a + (b - a) * frac;
        interpolated
            .round()
            .clamp(0.0, self.resolution.max_value() as f64) as u16
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcLaneSpec {
    pub key: CcLaneKey,
    pub resolution: CcResolution,
    pub default_value: u16,
    pub boundary_policy: BoundaryClampPolicy,
    points: BTreeMap<u64, CcControlPoint>,
}

impl CcLaneSpec {
    pub fn new(
        key: CcLaneKey,
        resolution: CcResolution,
        default_value: u16,
        boundary_policy: BoundaryClampPolicy,
    ) -> Result<Self, CcLaneRampStepError> {
        let validated_key = CcLaneKey::new(key.channel, key.controller)?;
        let max = resolution.max_value();
        if default_value > max {
            return Err(CcLaneRampStepError::ValueOutOfRange {
                value: default_value,
                max,
            });
        }
        Ok(Self {
            key: validated_key,
            resolution,
            default_value,
            boundary_policy,
            points: BTreeMap::new(),
        })
    }

    pub fn upsert_point(&mut self, point: CcControlPoint) -> Result<(), CcLaneRampStepError> {
        let max = self.resolution.max_value();
        if point.value > max {
            return Err(CcLaneRampStepError::ValueOutOfRange {
                value: point.value,
                max,
            });
        }
        point.mode.validate()?;
        let is_new = !self.points.contains_key(&point.tick);
        if is_new && self.points.len() >= MAX_POINTS_PER_LANE {
            return Err(CcLaneRampStepError::TooManyPoints {
                count: self.points.len() + 1,
                max: MAX_POINTS_PER_LANE,
            });
        }
        self.points.insert(point.tick, point);
        Ok(())
    }

    pub fn remove_point(&mut self, tick: u64) -> Result<CcControlPoint, CcLaneRampStepError> {
        self.points
            .remove(&tick)
            .ok_or(CcLaneRampStepError::PointNotFound { tick })
    }

    pub fn point_count(&self) -> usize {
        self.points.len()
    }

    pub fn points(&self) -> Vec<CcControlPoint> {
        self.points.values().copied().collect()
    }

    pub fn tick_span(&self) -> Option<(u64, u64)> {
        let first = self.points.first_key_value().map(|(tick, _)| *tick)?;
        let last = self.points.last_key_value().map(|(tick, _)| *tick)?;
        Some((first, last))
    }

    pub fn evaluate_at(&self, tick: u64) -> u16 {
        if let Some(exact) = self.points.get(&tick) {
            return exact.value;
        }
        let prev = self.points.range(..=tick).next_back().map(|(_, p)| *p);
        let next = self.points.range(tick..).next().map(|(_, p)| *p);
        match (prev, next) {
            (None, None) => self.default_value,
            (None, Some(first)) => match self.boundary_policy {
                BoundaryClampPolicy::HoldEndpoint => first.value,
                BoundaryClampPolicy::DefaultValue => self.default_value,
            },
            (Some(last), None) => match self.boundary_policy {
                BoundaryClampPolicy::HoldEndpoint => last.value,
                BoundaryClampPolicy::DefaultValue => self.default_value,
            },
            (Some(left), Some(right)) => {
                interpolate_segment(left, right, tick, self.resolution.max_value())
            }
        }
    }

    pub fn sample_events(
        &self,
        start_tick: u64,
        end_tick: u64,
        step_ticks: u64,
        thinning: CcThinningMode,
    ) -> Result<Vec<CcSampledEvent>, CcLaneRampStepError> {
        if start_tick > end_tick {
            return Err(CcLaneRampStepError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        if step_ticks == 0 {
            return Err(CcLaneRampStepError::ZeroStepTicks);
        }
        if self.points.is_empty() {
            return Err(CcLaneRampStepError::EmptyLane);
        }

        let effective_step = match thinning {
            CcThinningMode::GridQuantized {
                step_ticks: grid_step,
            } => {
                if grid_step == 0 {
                    return Err(CcLaneRampStepError::ZeroStepTicks);
                }
                grid_step
            }
            CcThinningMode::Exact | CcThinningMode::DeltaThreshold { .. } => step_ticks,
        };

        let mut candidate_ticks = BTreeSet::new();
        let mut cursor = start_tick;
        loop {
            candidate_ticks.insert(cursor);
            if cursor >= end_tick {
                break;
            }
            let next_cursor = cursor.saturating_add(effective_step);
            if next_cursor >= end_tick {
                candidate_ticks.insert(end_tick);
                break;
            }
            cursor = next_cursor;
        }
        for (&pt_tick, _) in self.points.range(start_tick..=end_tick) {
            candidate_ticks.insert(pt_tick);
        }

        let mut events: Vec<CcSampledEvent> = Vec::new();
        let mut last_emitted: Option<(u64, u16)> = None;
        for tick in candidate_ticks {
            let value = self.evaluate_at(tick);
            let should_emit = match last_emitted {
                None => true,
                Some((prev_tick, prev_val)) => match thinning {
                    CcThinningMode::Exact | CcThinningMode::GridQuantized { .. } => {
                        value != prev_val
                    }
                    CcThinningMode::DeltaThreshold {
                        min_value_delta,
                        min_tick_gap,
                    } => {
                        let diff = value.abs_diff(prev_val);
                        let gap = tick.saturating_sub(prev_tick);
                        (diff >= min_value_delta && gap >= min_tick_gap)
                            || tick == end_tick && value != prev_val
                    }
                },
            };
            if should_emit {
                events.push(CcSampledEvent {
                    tick,
                    channel: self.key.channel,
                    controller: self.key.controller,
                    value,
                    resolution: self.resolution,
                });
                last_emitted = Some((tick, value));
            }
        }
        Ok(events)
    }

    pub fn bake_uniform_table(
        &self,
        start_tick: u64,
        end_tick: u64,
        sample_count: usize,
    ) -> Result<BakedCcRampTable, CcLaneRampStepError> {
        if start_tick > end_tick {
            return Err(CcLaneRampStepError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        if !(MIN_BAKE_SAMPLES..=MAX_BAKE_SAMPLES).contains(&sample_count) {
            return Err(CcLaneRampStepError::InvalidBakeSampleCount {
                sample_count,
                min: MIN_BAKE_SAMPLES,
                max: MAX_BAKE_SAMPLES,
            });
        }
        if self.points.is_empty() {
            return Err(CcLaneRampStepError::EmptyLane);
        }

        let span = end_tick - start_tick;
        let denom = (sample_count - 1) as u128;
        let mut values = Vec::with_capacity(sample_count);
        for idx in 0..sample_count {
            let offset = if span == 0 {
                0
            } else {
                let numer = (span as u128) * (idx as u128);
                ((numer + denom / 2) / denom) as u64
            };
            let tick = start_tick + offset;
            values.push(self.evaluate_at(tick));
        }

        Ok(BakedCcRampTable {
            key: self.key,
            start_tick,
            end_tick,
            resolution: self.resolution,
            values,
        })
    }

    pub fn summarize(&self) -> CcLaneSummary {
        let mut step_segment_count = 0usize;
        let mut ramp_segment_count = 0usize;
        let mut min_value: Option<u16> = None;
        let mut max_value: Option<u16> = None;
        let mut used_mode_tags = BTreeSet::new();

        let ordered = self.points();
        for (idx, pt) in ordered.iter().enumerate() {
            used_mode_tags.insert(pt.mode.mode_tag());
            min_value = Some(match min_value {
                Some(cur) => cur.min(pt.value),
                None => pt.value,
            });
            max_value = Some(match max_value {
                Some(cur) => cur.max(pt.value),
                None => pt.value,
            });
            if idx + 1 < ordered.len() {
                if pt.mode.is_step() {
                    step_segment_count += 1;
                } else {
                    ramp_segment_count += 1;
                }
            }
        }

        let span_ticks = match self.tick_span() {
            Some((first, last)) => last - first,
            None => 0,
        };

        CcLaneSummary {
            point_count: ordered.len(),
            step_segment_count,
            ramp_segment_count,
            min_value,
            max_value,
            span_ticks,
            used_mode_tags,
        }
    }
}

fn interpolate_segment(
    left: CcControlPoint,
    right: CcControlPoint,
    tick: u64,
    max_value: u16,
) -> u16 {
    if right.tick <= left.tick {
        return left.value;
    }
    match left.mode {
        CcInterpolationMode::StepHold => left.value,
        CcInterpolationMode::StepMidpoint => {
            let midpoint = left.tick + (right.tick - left.tick) / 2;
            if tick < midpoint {
                left.value
            } else {
                right.value
            }
        }
        CcInterpolationMode::LinearRamp => {
            let t = ((tick - left.tick) as f64) / ((right.tick - left.tick) as f64);
            lerp_clamped(left.value, right.value, t, max_value)
        }
        CcInterpolationMode::ExponentialRamp { curvature_milli } => {
            let t = ((tick - left.tick) as f64) / ((right.tick - left.tick) as f64);
            let shaped = if curvature_milli == 0 {
                t
            } else {
                let k = (curvature_milli as f64) / 1_000.0;
                (k * t).exp_m1() / k.exp_m1()
            };
            lerp_clamped(left.value, right.value, shaped, max_value)
        }
        CcInterpolationMode::SmoothRamp => {
            let t = ((tick - left.tick) as f64) / ((right.tick - left.tick) as f64);
            let shaped = t * t * (3.0 - 2.0 * t);
            lerp_clamped(left.value, right.value, shaped, max_value)
        }
    }
}

fn lerp_clamped(a: u16, b: u16, factor: f64, max_value: u16) -> u16 {
    let clamped_factor = factor.clamp(0.0, 1.0);
    let val = (a as f64) + ((b as f64) - (a as f64)) * clamped_factor;
    val.round().clamp(0.0, max_value as f64) as u16
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CcLaneSpecBank {
    lanes: BTreeMap<CcLaneKey, CcLaneSpec>,
}

impl CcLaneSpecBank {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
        }
    }

    pub fn register_lane(&mut self, lane: CcLaneSpec) -> Result<(), CcLaneRampStepError> {
        let key = CcLaneKey::new(lane.key.channel, lane.key.controller)?;
        self.lanes.insert(key, lane);
        Ok(())
    }

    pub fn get_lane(&self, key: CcLaneKey) -> Result<&CcLaneSpec, CcLaneRampStepError> {
        self.lanes
            .get(&key)
            .ok_or(CcLaneRampStepError::LaneNotFound {
                channel: key.channel,
                controller: key.controller,
            })
    }

    pub fn get_lane_mut(&mut self, key: CcLaneKey) -> Result<&mut CcLaneSpec, CcLaneRampStepError> {
        self.lanes
            .get_mut(&key)
            .ok_or(CcLaneRampStepError::LaneNotFound {
                channel: key.channel,
                controller: key.controller,
            })
    }

    pub fn remove_lane(&mut self, key: CcLaneKey) -> Result<CcLaneSpec, CcLaneRampStepError> {
        self.lanes
            .remove(&key)
            .ok_or(CcLaneRampStepError::LaneNotFound {
                channel: key.channel,
                controller: key.controller,
            })
    }

    pub fn evaluate_all_at(&self, tick: u64) -> BTreeMap<CcLaneKey, u16> {
        let mut snapshot = BTreeMap::new();
        for (&key, lane) in &self.lanes {
            snapshot.insert(key, lane.evaluate_at(tick));
        }
        snapshot
    }

    pub fn lane_keys(&self) -> BTreeSet<CcLaneKey> {
        self.lanes.keys().copied().collect()
    }

    pub fn lane_count(&self) -> usize {
        self.lanes.len()
    }
}

#[cfg(test)]
mod tests;
