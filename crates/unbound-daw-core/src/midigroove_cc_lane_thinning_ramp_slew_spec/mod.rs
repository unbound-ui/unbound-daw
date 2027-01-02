use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const SPEC_PPQ: u64 = 960;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_CC_NUMBER: u8 = 127;
const MAX_CC_VALUE_7BIT: u16 = 127;
const MAX_CC_VALUE_14BIT: u16 = 16383;
const MAX_POINTS_PER_LANE: usize = 4096;
const DEFAULT_MIN_STEP_TICKS: u64 = 10;
const MAX_SUPPORTED_PPQ: u64 = 9600;
const BPS_SCALE: u64 = 10000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CcResolution {
    Bit7,
    Bit14,
}

impl CcResolution {
    pub fn max_value(self) -> u16 {
        match self {
            Self::Bit7 => MAX_CC_VALUE_7BIT,
            Self::Bit14 => MAX_CC_VALUE_14BIT,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bit7 => "7 位标准控制分辨率",
            Self::Bit14 => "14 位高精度控制分辨率",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningStrategy {
    PreserveEndpointsAndExtrema,
    RdpTolerance,
    MinTickSpacing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlewCurveMode {
    Linear,
    SymmetricSlew,
    AttackReleaseAsymmetric,
    SmoothStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CcLaneKey {
    pub channel: u8,
    pub cc_number: u8,
}

impl CcLaneKey {
    pub fn new(channel: u8, cc_number: u8) -> Result<Self, CcLaneSpecError> {
        if channel > MAX_MIDI_CHANNEL {
            return Err(CcLaneSpecError::InvalidChannel { channel });
        }
        if cc_number > MAX_CC_NUMBER {
            return Err(CcLaneSpecError::InvalidCcNumber { cc_number });
        }
        Ok(Self { channel, cc_number })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcControlPoint {
    pub tick: u64,
    pub value: u16,
}

impl CcControlPoint {
    pub fn new(tick: u64, value: u16, resolution: CcResolution) -> Result<Self, CcLaneSpecError> {
        let max = resolution.max_value();
        if value > max {
            return Err(CcLaneSpecError::ValueOutOfRange { value, max });
        }
        Ok(Self { tick, value })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CcLaneSpecError {
    InvalidChannel { channel: u8 },
    InvalidCcNumber { cc_number: u8 },
    ValueOutOfRange { value: u16, max: u16 },
    UnsortedTick { prev_tick: u64, tick: u64 },
    TooManyPoints { count: usize, limit: usize },
    InvalidPpq { ppq: u64 },
    InvalidTolerance { tolerance: u16 },
    InvalidSlewRate { rate: u32 },
    InvalidStepTicks { step_ticks: u64 },
    EmptyLane,
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    LaneAlreadyRegistered { key: CcLaneKey },
    LaneNotFound { key: CcLaneKey },
}

impl fmt::Display for CcLaneSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号无效：{channel}（允许范围 0..=15）")
            }
            Self::InvalidCcNumber { cc_number } => {
                write!(f, "MIDI CC 编号无效：{cc_number}（允许范围 0..=127）")
            }
            Self::ValueOutOfRange { value, max } => {
                write!(f, "CC 控制值越界：{value}（当前分辨率上限 {max}）")
            }
            Self::UnsortedTick { prev_tick, tick } => {
                write!(
                    f,
                    "控制点时间戳未严格递增：前一点 {prev_tick}，当前点 {tick}"
                )
            }
            Self::TooManyPoints { count, limit } => {
                write!(f, "控制点数量超限：{count}（最大允许 {limit}）")
            }
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "时间基准 PPQ 无效：{ppq}（允许范围 1..={MAX_SUPPORTED_PPQ}）"
                )
            }
            Self::InvalidTolerance { tolerance } => {
                write!(f, "抽稀容差无效：{tolerance}（超过当前分辨率最大值）")
            }
            Self::InvalidSlewRate { rate } => {
                write!(f, "斜率限速参数无效：{rate}（必须大于 0）")
            }
            Self::InvalidStepTicks { step_ticks } => {
                write!(f, "步进平滑间隔无效：{step_ticks}（必须大于 0）")
            }
            Self::EmptyLane => write!(f, "CC 控制曲线为空，无法执行规范处理"),
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "时间区间无效：起点 {start_tick} 必须小于等于终点 {end_tick}"
                )
            }
            Self::LaneAlreadyRegistered { key } => {
                write!(
                    f,
                    "控制通道已注册：通道 {}，CC {}",
                    key.channel, key.cc_number
                )
            }
            Self::LaneNotFound { key } => {
                write!(
                    f,
                    "未找到控制通道：通道 {}，CC {}",
                    key.channel, key.cc_number
                )
            }
        }
    }
}

impl std::error::Error for CcLaneSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ThinningConfig {
    pub strategy: ThinningStrategy,
    pub value_tolerance: u16,
    pub min_tick_spacing: u64,
    pub preserve_endpoints: bool,
    pub preserve_extrema: bool,
}

impl ThinningConfig {
    pub fn default_for(resolution: CcResolution) -> Self {
        let tolerance = match resolution {
            CcResolution::Bit7 => 1,
            CcResolution::Bit14 => 64,
        };
        Self {
            strategy: ThinningStrategy::RdpTolerance,
            value_tolerance: tolerance,
            min_tick_spacing: DEFAULT_MIN_STEP_TICKS,
            preserve_endpoints: true,
            preserve_extrema: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SlewLimitConfig {
    pub mode: SlewCurveMode,
    pub max_rise_per_beat: u32,
    pub max_fall_per_beat: u32,
    pub step_ticks: u64,
    pub ppq: u64,
}

impl SlewLimitConfig {
    pub fn default_for(resolution: CcResolution) -> Self {
        let rate = match resolution {
            CcResolution::Bit7 => 64,
            CcResolution::Bit14 => 8192,
        };
        Self {
            mode: SlewCurveMode::SymmetricSlew,
            max_rise_per_beat: rate,
            max_fall_per_beat: rate,
            step_ticks: DEFAULT_MIN_STEP_TICKS,
            ppq: SPEC_PPQ,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcLaneSpec {
    pub key: CcLaneKey,
    pub resolution: CcResolution,
    pub points: Vec<CcControlPoint>,
}

impl CcLaneSpec {
    pub fn new(
        key: CcLaneKey,
        resolution: CcResolution,
        points: Vec<CcControlPoint>,
    ) -> Result<Self, CcLaneSpecError> {
        let spec = Self {
            key,
            resolution,
            points,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), CcLaneSpecError> {
        if self.key.channel > MAX_MIDI_CHANNEL {
            return Err(CcLaneSpecError::InvalidChannel {
                channel: self.key.channel,
            });
        }
        if self.key.cc_number > MAX_CC_NUMBER {
            return Err(CcLaneSpecError::InvalidCcNumber {
                cc_number: self.key.cc_number,
            });
        }
        if self.points.is_empty() {
            return Err(CcLaneSpecError::EmptyLane);
        }
        if self.points.len() > MAX_POINTS_PER_LANE {
            return Err(CcLaneSpecError::TooManyPoints {
                count: self.points.len(),
                limit: MAX_POINTS_PER_LANE,
            });
        }
        let max_val = self.resolution.max_value();
        let mut prev_tick: Option<u64> = None;
        for pt in &self.points {
            if pt.value > max_val {
                return Err(CcLaneSpecError::ValueOutOfRange {
                    value: pt.value,
                    max: max_val,
                });
            }
            if let Some(prev) = prev_tick
                && pt.tick <= prev
            {
                return Err(CcLaneSpecError::UnsortedTick {
                    prev_tick: prev,
                    tick: pt.tick,
                });
            }
            prev_tick = Some(pt.tick);
        }
        Ok(())
    }

    pub fn push_point(&mut self, point: CcControlPoint) -> Result<(), CcLaneSpecError> {
        let max_val = self.resolution.max_value();
        if point.value > max_val {
            return Err(CcLaneSpecError::ValueOutOfRange {
                value: point.value,
                max: max_val,
            });
        }
        if self.points.len() >= MAX_POINTS_PER_LANE {
            return Err(CcLaneSpecError::TooManyPoints {
                count: self.points.len() + 1,
                limit: MAX_POINTS_PER_LANE,
            });
        }
        if let Some(last) = self.points.last()
            && point.tick <= last.tick
        {
            return Err(CcLaneSpecError::UnsortedTick {
                prev_tick: last.tick,
                tick: point.tick,
            });
        }
        self.points.push(point);
        Ok(())
    }

    pub fn value_at_tick(&self, tick: u64) -> Option<u16> {
        evaluate_cc_value_at_tick(&self.points, tick)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThinningReport {
    pub original_count: usize,
    pub retained_count: usize,
    pub removed_count: usize,
    pub max_error: u16,
    pub reduction_ratio_bps: u32,
    pub points: Vec<CcControlPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlewRampReport {
    pub original_count: usize,
    pub output_count: usize,
    pub clamped_segments: usize,
    pub peak_rise_rate_per_beat: u32,
    pub peak_fall_rate_per_beat: u32,
    pub points: Vec<CcControlPoint>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CcLaneRegistry {
    lanes: BTreeMap<CcLaneKey, CcLaneSpec>,
    active_keys: BTreeSet<CcLaneKey>,
}

impl CcLaneRegistry {
    pub fn new() -> Self {
        Self {
            lanes: BTreeMap::new(),
            active_keys: BTreeSet::new(),
        }
    }

    pub fn register(&mut self, lane: CcLaneSpec) -> Result<(), CcLaneSpecError> {
        lane.validate()?;
        if self.lanes.contains_key(&lane.key) {
            return Err(CcLaneSpecError::LaneAlreadyRegistered { key: lane.key });
        }
        let key = lane.key;
        self.lanes.insert(key, lane);
        self.active_keys.insert(key);
        Ok(())
    }

    pub fn get(&self, key: CcLaneKey) -> Option<&CcLaneSpec> {
        self.lanes.get(&key)
    }

    pub fn remove(&mut self, key: CcLaneKey) -> Result<CcLaneSpec, CcLaneSpecError> {
        self.active_keys.remove(&key);
        self.lanes
            .remove(&key)
            .ok_or(CcLaneSpecError::LaneNotFound { key })
    }

    pub fn active_keys(&self) -> Vec<CcLaneKey> {
        self.active_keys.iter().copied().collect()
    }

    pub fn len(&self) -> usize {
        self.lanes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }

    pub fn apply_pipeline_all(
        &self,
        thin_cfg: &ThinningConfig,
        slew_cfg: &SlewLimitConfig,
    ) -> Result<BTreeMap<CcLaneKey, SlewRampReport>, CcLaneSpecError> {
        let mut results = BTreeMap::new();
        for (&key, lane) in &self.lanes {
            let thinned = thin_cc_lane(lane, thin_cfg)?;
            let intermediate = CcLaneSpec::new(key, lane.resolution, thinned.points)?;
            let smoothed = limit_slew_and_smooth_cc_lane(&intermediate, slew_cfg)?;
            results.insert(key, smoothed);
        }
        Ok(results)
    }
}

pub fn validate_thinning_config(
    config: &ThinningConfig,
    max_value: u16,
) -> Result<(), CcLaneSpecError> {
    if config.value_tolerance > max_value {
        return Err(CcLaneSpecError::InvalidTolerance {
            tolerance: config.value_tolerance,
        });
    }
    if config.strategy == ThinningStrategy::MinTickSpacing && config.min_tick_spacing == 0 {
        return Err(CcLaneSpecError::InvalidStepTicks { step_ticks: 0 });
    }
    Ok(())
}

pub fn validate_slew_config(config: &SlewLimitConfig) -> Result<(), CcLaneSpecError> {
    if config.ppq == 0 || config.ppq > MAX_SUPPORTED_PPQ {
        return Err(CcLaneSpecError::InvalidPpq { ppq: config.ppq });
    }
    if config.step_ticks == 0 {
        return Err(CcLaneSpecError::InvalidStepTicks { step_ticks: 0 });
    }
    if config.mode != SlewCurveMode::Linear {
        if config.max_rise_per_beat == 0 {
            return Err(CcLaneSpecError::InvalidSlewRate { rate: 0 });
        }
        if config.max_fall_per_beat == 0 {
            return Err(CcLaneSpecError::InvalidSlewRate { rate: 0 });
        }
    }
    Ok(())
}

pub fn quantize_cc_point_to_resolution(value: u16, from: CcResolution, to: CcResolution) -> u16 {
    let clamped = value.min(from.max_value());
    match (from, to) {
        (CcResolution::Bit7, CcResolution::Bit7) | (CcResolution::Bit14, CcResolution::Bit14) => {
            clamped
        }
        (CcResolution::Bit7, CcResolution::Bit14) => {
            let num = u64::from(clamped) * u64::from(MAX_CC_VALUE_14BIT);
            let den = u64::from(MAX_CC_VALUE_7BIT);
            ((num + den / 2) / den) as u16
        }
        (CcResolution::Bit14, CcResolution::Bit7) => {
            let num = u64::from(clamped) * u64::from(MAX_CC_VALUE_7BIT);
            let den = u64::from(MAX_CC_VALUE_14BIT);
            ((num + den / 2) / den) as u16
        }
    }
}

pub fn evaluate_cc_value_at_tick(points: &[CcControlPoint], tick: u64) -> Option<u16> {
    let first = points.first()?;
    if tick <= first.tick {
        return Some(first.value);
    }
    let last = points.last()?;
    if tick >= last.tick {
        return Some(last.value);
    }
    let idx = points.partition_point(|p| p.tick < tick);
    let right = points.get(idx)?;
    if right.tick == tick {
        return Some(right.value);
    }
    let left = points.get(idx.checked_sub(1)?)?;
    Some(lerp_value(left, right, tick))
}

fn lerp_value(left: &CcControlPoint, right: &CcControlPoint, tick: u64) -> u16 {
    if right.tick <= left.tick || tick <= left.tick {
        return left.value;
    }
    if tick >= right.tick {
        return right.value;
    }
    let dt = u128::from(right.tick - left.tick);
    let elapsed = u128::from(tick - left.tick);
    let lval = i128::from(left.value);
    let rval = i128::from(right.value);
    let delta = rval - lval;
    let num = delta * (elapsed as i128);
    let half = (dt / 2) as i128;
    let offset = if num >= 0 {
        (num + half) / (dt as i128)
    } else {
        (num - half) / (dt as i128)
    };
    let res = lval + offset;
    res.clamp(0, i128::from(u16::MAX)) as u16
}

fn is_local_extremum(points: &[CcControlPoint], idx: usize) -> bool {
    if idx == 0 || idx + 1 >= points.len() {
        return false;
    }
    let prev = points[idx - 1].value;
    let curr = points[idx].value;
    let next = points[idx + 1].value;
    (curr > prev && curr >= next) || (curr < prev && curr <= next)
}

fn vertical_error(start: &CcControlPoint, end: &CcControlPoint, pt: &CcControlPoint) -> u16 {
    let interp = lerp_value(start, end, pt.tick);
    interp.abs_diff(pt.value)
}

pub fn thin_cc_lane(
    lane: &CcLaneSpec,
    config: &ThinningConfig,
) -> Result<ThinningReport, CcLaneSpecError> {
    lane.validate()?;
    validate_thinning_config(config, lane.resolution.max_value())?;

    let pts = &lane.points;
    let original_count = pts.len();
    if original_count <= 2 {
        return Ok(ThinningReport {
            original_count,
            retained_count: original_count,
            removed_count: 0,
            max_error: 0,
            reduction_ratio_bps: 0,
            points: pts.clone(),
        });
    }

    let kept_flags = match config.strategy {
        ThinningStrategy::PreserveEndpointsAndExtrema => {
            thin_preserve_endpoints_and_extrema(pts, config)
        }
        ThinningStrategy::RdpTolerance => thin_rdp_iterative(pts, config),
        ThinningStrategy::MinTickSpacing => thin_min_tick_spacing(pts, config),
    };

    let mut out = Vec::new();
    for (i, &keep) in kept_flags.iter().enumerate() {
        if keep {
            out.push(pts[i]);
        }
    }

    let mut max_error: u16 = 0;
    for pt in pts {
        if let Some(approx) = evaluate_cc_value_at_tick(&out, pt.tick) {
            let err = approx.abs_diff(pt.value);
            if err > max_error {
                max_error = err;
            }
        }
    }

    let retained_count = out.len();
    let removed_count = original_count.saturating_sub(retained_count);
    let reduction_ratio_bps = ((removed_count as u64) * BPS_SCALE / (original_count as u64)) as u32;

    Ok(ThinningReport {
        original_count,
        retained_count,
        removed_count,
        max_error,
        reduction_ratio_bps,
        points: out,
    })
}

fn thin_preserve_endpoints_and_extrema(
    pts: &[CcControlPoint],
    config: &ThinningConfig,
) -> Vec<bool> {
    let n = pts.len();
    let mut keep = vec![false; n];
    if config.preserve_endpoints {
        keep[0] = true;
        keep[n - 1] = true;
    } else {
        keep[0] = true;
        keep[n - 1] = true;
    }
    let mut anchor_idx = 0usize;
    for i in 1..(n - 1) {
        if config.preserve_extrema && is_local_extremum(pts, i) {
            keep[i] = true;
            anchor_idx = i;
            continue;
        }
        let err = vertical_error(&pts[anchor_idx], &pts[i + 1], &pts[i]);
        if err > config.value_tolerance {
            keep[i] = true;
            anchor_idx = i;
        }
    }
    keep
}

fn thin_rdp_iterative(pts: &[CcControlPoint], config: &ThinningConfig) -> Vec<bool> {
    let n = pts.len();
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;

    let mut stack: Vec<(usize, usize)> = vec![(0, n - 1)];
    while let Some((start_idx, end_idx)) = stack.pop() {
        if end_idx <= start_idx + 1 {
            continue;
        }
        let mut max_err: u16 = 0;
        let mut split_idx: Option<usize> = None;
        for i in (start_idx + 1)..end_idx {
            let err = vertical_error(&pts[start_idx], &pts[end_idx], &pts[i]);
            if err > max_err {
                max_err = err;
                split_idx = Some(i);
            }
        }
        if let Some(idx) = split_idx
            && max_err > config.value_tolerance
        {
            keep[idx] = true;
            stack.push((start_idx, idx));
            stack.push((idx, end_idx));
        }
    }

    if config.preserve_extrema {
        for i in 1..(n - 1) {
            if is_local_extremum(pts, i) {
                keep[i] = true;
            }
        }
    }
    keep
}

fn thin_min_tick_spacing(pts: &[CcControlPoint], config: &ThinningConfig) -> Vec<bool> {
    let n = pts.len();
    let mut keep = vec![false; n];
    keep[0] = true;
    keep[n - 1] = true;
    let mut last_kept_tick = pts[0].tick;
    let last_tick = pts[n - 1].tick;

    for i in 1..(n - 1) {
        let pt = pts[i];
        let keep_extremum = config.preserve_extrema && is_local_extremum(pts, i);
        let far_from_prev = pt.tick.saturating_sub(last_kept_tick) >= config.min_tick_spacing;
        let far_from_end = last_tick.saturating_sub(pt.tick) >= config.min_tick_spacing;
        if keep_extremum || (far_from_prev && far_from_end) {
            keep[i] = true;
            last_kept_tick = pt.tick;
        }
    }
    keep
}

pub fn compute_segment_slew_rate_per_beat(
    prev: CcControlPoint,
    next: CcControlPoint,
    ppq: u64,
) -> Result<(bool, u32), CcLaneSpecError> {
    if ppq == 0 || ppq > MAX_SUPPORTED_PPQ {
        return Err(CcLaneSpecError::InvalidPpq { ppq });
    }
    if next.tick <= prev.tick {
        return Err(CcLaneSpecError::UnsortedTick {
            prev_tick: prev.tick,
            tick: next.tick,
        });
    }
    let dt = u128::from(next.tick - prev.tick);
    let is_rising = next.value >= prev.value;
    let dv = u128::from(next.value.abs_diff(prev.value));
    let rate = (dv * u128::from(ppq) + dt / 2) / dt;
    let clamped = rate.min(u128::from(u32::MAX)) as u32;
    Ok((is_rising, clamped))
}

fn smoothstep_ratio(num: u64, den: u64) -> f64 {
    if den == 0 {
        return 1.0;
    }
    let t = (num as f64 / den as f64).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn max_allowed_delta(rate_per_beat: u32, dt: u64, ppq: u64) -> u16 {
    let prod = u128::from(rate_per_beat) * u128::from(dt);
    let denom = u128::from(ppq);
    let delta = prod / denom;
    delta.min(u128::from(u16::MAX)) as u16
}

pub fn limit_slew_and_smooth_cc_lane(
    lane: &CcLaneSpec,
    config: &SlewLimitConfig,
) -> Result<SlewRampReport, CcLaneSpecError> {
    lane.validate()?;
    validate_slew_config(config)?;

    let pts = &lane.points;
    let original_count = pts.len();
    let max_val = lane.resolution.max_value();

    if original_count == 1 || config.mode == SlewCurveMode::Linear {
        let mut peak_rise: u32 = 0;
        let mut peak_fall: u32 = 0;
        for w in pts.windows(2) {
            let (rising, rate) = compute_segment_slew_rate_per_beat(w[0], w[1], config.ppq)?;
            if rising {
                peak_rise = peak_rise.max(rate);
            } else {
                peak_fall = peak_fall.max(rate);
            }
        }
        return Ok(SlewRampReport {
            original_count,
            output_count: original_count,
            clamped_segments: 0,
            peak_rise_rate_per_beat: peak_rise,
            peak_fall_rate_per_beat: peak_fall,
            points: pts.clone(),
        });
    }

    let first_tick = pts[0].tick;
    let last_tick = pts[original_count - 1].tick;
    let grid = build_tick_grid(first_tick, last_tick, config.step_ticks)?;

    let rise_rate = config.max_rise_per_beat;
    let fall_rate = match config.mode {
        SlewCurveMode::SymmetricSlew => config.max_rise_per_beat,
        SlewCurveMode::AttackReleaseAsymmetric | SlewCurveMode::SmoothStep => {
            config.max_fall_per_beat
        }
        SlewCurveMode::Linear => config.max_fall_per_beat,
    };

    let mut out = Vec::with_capacity(grid.len());
    let mut prev_pt = CcControlPoint {
        tick: first_tick,
        value: pts[0].value,
    };
    out.push(prev_pt);

    let mut clamped_segments: usize = 0;
    let mut peak_rise: u32 = 0;
    let mut peak_fall: u32 = 0;

    for &tick in grid.iter().skip(1) {
        let target = if config.mode == SlewCurveMode::SmoothStep {
            evaluate_smoothstep_at_tick(pts, tick).unwrap_or(prev_pt.value)
        } else {
            evaluate_cc_value_at_tick(pts, tick).unwrap_or(prev_pt.value)
        };
        let dt = tick.saturating_sub(prev_pt.tick);
        let next_value = if target > prev_pt.value {
            let max_step = max_allowed_delta(rise_rate, dt, config.ppq);
            let desired_step = target - prev_pt.value;
            if desired_step > max_step {
                clamped_segments += 1;
                prev_pt.value.saturating_add(max_step).min(max_val)
            } else {
                target.min(max_val)
            }
        } else if target < prev_pt.value {
            let max_step = max_allowed_delta(fall_rate, dt, config.ppq);
            let desired_step = prev_pt.value - target;
            if desired_step > max_step {
                clamped_segments += 1;
                prev_pt.value.saturating_sub(max_step)
            } else {
                target
            }
        } else {
            target
        };

        let next_pt = CcControlPoint {
            tick,
            value: next_value,
        };
        let (rising, rate) = compute_segment_slew_rate_per_beat(prev_pt, next_pt, config.ppq)?;
        if rising {
            peak_rise = peak_rise.max(rate);
        } else {
            peak_fall = peak_fall.max(rate);
        }
        out.push(next_pt);
        prev_pt = next_pt;
    }

    Ok(SlewRampReport {
        original_count,
        output_count: out.len(),
        clamped_segments,
        peak_rise_rate_per_beat: peak_rise,
        peak_fall_rate_per_beat: peak_fall,
        points: out,
    })
}

fn build_tick_grid(
    start_tick: u64,
    end_tick: u64,
    step_ticks: u64,
) -> Result<Vec<u64>, CcLaneSpecError> {
    if start_tick > end_tick {
        return Err(CcLaneSpecError::InvalidTickRange {
            start_tick,
            end_tick,
        });
    }
    if step_ticks == 0 {
        return Err(CcLaneSpecError::InvalidStepTicks { step_ticks });
    }
    let mut ticks = Vec::new();
    let mut curr = start_tick;
    while curr < end_tick {
        if ticks.len() >= MAX_POINTS_PER_LANE {
            return Err(CcLaneSpecError::TooManyPoints {
                count: ticks.len() + 1,
                limit: MAX_POINTS_PER_LANE,
            });
        }
        ticks.push(curr);
        curr = curr.saturating_add(step_ticks);
    }
    if ticks.len() >= MAX_POINTS_PER_LANE {
        return Err(CcLaneSpecError::TooManyPoints {
            count: ticks.len() + 1,
            limit: MAX_POINTS_PER_LANE,
        });
    }
    ticks.push(end_tick);
    Ok(ticks)
}

fn evaluate_smoothstep_at_tick(points: &[CcControlPoint], tick: u64) -> Option<u16> {
    let first = points.first()?;
    if tick <= first.tick {
        return Some(first.value);
    }
    let last = points.last()?;
    if tick >= last.tick {
        return Some(last.value);
    }
    let idx = points.partition_point(|p| p.tick < tick);
    let right = points.get(idx)?;
    if right.tick == tick {
        return Some(right.value);
    }
    let left = points.get(idx.checked_sub(1)?)?;
    let dt = right.tick.saturating_sub(left.tick);
    let elapsed = tick.saturating_sub(left.tick);
    let s = smoothstep_ratio(elapsed, dt);
    let lval = f64::from(left.value);
    let rval = f64::from(right.value);
    let val = lval + (rval - lval) * s;
    Some(val.round().clamp(0.0, f64::from(u16::MAX)) as u16)
}

#[cfg(test)]
mod tests;
