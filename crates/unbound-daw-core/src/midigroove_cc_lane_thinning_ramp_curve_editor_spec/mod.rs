use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const PPQ: u64 = 960;
const MAX_CHANNEL: u8 = 15;
const MAX_CC_NUMBER: u8 = 127;
const MAX_MIDI_VALUE_7BIT: u16 = 127;
const MAX_MIDI_VALUE_14BIT: u16 = 16_383;
const MAX_EVENTS_PER_LANE: usize = 8_192;
const MAX_DRAW_POINTS_PER_STROKE: usize = 4_096;
const BAKED_LUT_POINTS: usize = 64;
const MAX_TENSION_MILLI: i16 = 1_000;
const MAX_SMOOTH_PASSES: u8 = 16;

pub fn default_ppq() -> u64 {
    PPQ
}

pub fn max_events_per_lane() -> usize {
    MAX_EVENTS_PER_LANE
}

pub fn baked_lut_points() -> usize {
    BAKED_LUT_POINTS
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CcLaneError {
    InvalidChannel(u8),
    InvalidCcNumber(u8),
    ValueOutOfRange { value: u16, max: u16 },
    InvalidTickRange { start_tick: u64, end_tick: u64 },
    InvalidStepTicks(u64),
    InvalidTension(i16),
    InvalidUnitPosition,
    InvalidSmoothWindow(usize),
    InvalidSmoothPasses(u8),
    InvalidSlewRate(u16),
    TooManyEvents { actual: usize, limit: usize },
    TooManyStrokePoints { actual: usize, limit: usize },
    UnsortedTicks { previous: u64, current: u64 },
    EmptyInput,
    LaneNotFound { channel: u8, cc_number: u8 },
    InvalidEventLimit(usize),
}

impl fmt::Display for CcLaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "无效的 MIDI 通道号 {ch}，允许范围为 0..=15")
            }
            Self::InvalidCcNumber(cc) => {
                write!(f, "无效的 CC 控制器编号 {cc}，允许范围为 0..=127")
            }
            Self::ValueOutOfRange { value, max } => {
                write!(f, "CC 数值 {value} 超出当前位宽上限 {max}")
            }
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "无效的时间区间：起始 tick {start_tick} 大于结束 tick {end_tick}"
                )
            }
            Self::InvalidStepTicks(step) => {
                write!(f, "无效的采样步长 {step}，必须大于 0")
            }
            Self::InvalidTension(tension) => {
                write!(f, "无效的曲线张力参数 {tension}，允许范围为 -1000..=1000")
            }
            Self::InvalidUnitPosition => {
                write!(f, "归一化曲线位置必须为有限浮点数且位于 0.0..=1.0")
            }
            Self::InvalidSmoothWindow(radius) => {
                write!(f, "无效的平滑窗口半径 {radius}，必须大于 0 且不超过 64")
            }
            Self::InvalidSmoothPasses(passes) => {
                write!(f, "无效的平滑迭代次数 {passes}，允许范围为 1..=16")
            }
            Self::InvalidSlewRate(slew) => {
                write!(f, "无效的斜率限制参数 {slew}，必须大于 0")
            }
            Self::TooManyEvents { actual, limit } => {
                write!(f, "CC 事件数量 {actual} 超出通道上限 {limit}")
            }
            Self::TooManyStrokePoints { actual, limit } => {
                write!(f, "手绘采样点数量 {actual} 超出单笔上限 {limit}")
            }
            Self::UnsortedTicks { previous, current } => {
                write!(f, "CC 事件时间未升序排列：{previous} 后出现 {current}")
            }
            Self::EmptyInput => write!(f, "输入 CC 事件序列不能为空"),
            Self::LaneNotFound { channel, cc_number } => {
                write!(f, "未找到通道 {channel} 上的 CC{cc_number} 控制器泳道")
            }
            Self::InvalidEventLimit(limit) => {
                write!(f, "输出事件数量上限 {limit} 必须大于或等于 2")
            }
        }
    }
}

impl std::error::Error for CcLaneError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CcResolution {
    Bit7,
    Bit14,
}

impl CcResolution {
    pub fn max_value(self) -> u16 {
        match self {
            Self::Bit7 => MAX_MIDI_VALUE_7BIT,
            Self::Bit14 => MAX_MIDI_VALUE_14BIT,
        }
    }

    pub fn validate_value(self, value: u16) -> Result<u16, CcLaneError> {
        let max = self.max_value();
        if value > max {
            return Err(CcLaneError::ValueOutOfRange { value, max });
        }
        Ok(value)
    }

    pub fn scale_value_to(self, value: u16, target: Self) -> Result<u16, CcLaneError> {
        let valid = self.validate_value(value)?;
        if self == target {
            return Ok(valid);
        }
        let converted = match (self, target) {
            (Self::Bit7, Self::Bit14) => {
                let num = u64::from(valid) * u64::from(MAX_MIDI_VALUE_14BIT);
                let den = u64::from(MAX_MIDI_VALUE_7BIT);
                ((num + den / 2) / den) as u16
            }
            (Self::Bit14, Self::Bit7) => {
                let num = u64::from(valid) * u64::from(MAX_MIDI_VALUE_7BIT);
                let den = u64::from(MAX_MIDI_VALUE_14BIT);
                ((num + den / 2) / den) as u16
            }
            _ => valid,
        };
        Ok(converted.min(target.max_value()))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CcCurveShape {
    Linear,
    Step,
    Exponential { tension_milli: i16 },
    Logarithmic { tension_milli: i16 },
    SCurve { tension_milli: i16 },
    Sine,
    Cosine,
}

impl CcCurveShape {
    pub fn validate(self) -> Result<(), CcLaneError> {
        match self {
            Self::Exponential { tension_milli }
            | Self::Logarithmic { tension_milli }
            | Self::SCurve { tension_milli } => {
                if !(-MAX_TENSION_MILLI..=MAX_TENSION_MILLI).contains(&tension_milli) {
                    return Err(CcLaneError::InvalidTension(tension_milli));
                }
                Ok(())
            }
            Self::Linear | Self::Step | Self::Sine | Self::Cosine => Ok(()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThinningMode {
    Deadband,
    RamerDouglasPeucker,
    MinTickSpacing,
    Hybrid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcEvent {
    pub tick: u64,
    pub value: u16,
    pub pinned: bool,
}

impl CcEvent {
    pub fn new(tick: u64, value: u16) -> Self {
        Self {
            tick,
            value,
            pinned: false,
        }
    }

    pub fn pinned(tick: u64, value: u16) -> Self {
        Self {
            tick,
            value,
            pinned: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcPoint {
    pub tick: u64,
    pub value: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcThinningConfig {
    pub mode: ThinningMode,
    pub value_tolerance: u16,
    pub min_tick_spacing: u64,
    pub preserve_endpoints: bool,
    pub preserve_extremes: bool,
    pub preserve_pinned: bool,
    pub max_output_events: Option<usize>,
}

impl Default for CcThinningConfig {
    fn default() -> Self {
        Self {
            mode: ThinningMode::RamerDouglasPeucker,
            value_tolerance: 2,
            min_tick_spacing: 15,
            preserve_endpoints: true,
            preserve_extremes: true,
            preserve_pinned: true,
            max_output_events: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcThinningStats {
    pub input_count: usize,
    pub output_count: usize,
    pub removed_count: usize,
    pub compression_ratio_bps: u32,
    pub max_error: u16,
    pub mean_error_milli: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcRampSpec {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_value: u16,
    pub end_value: u16,
    pub shape: CcCurveShape,
    pub step_ticks: u64,
    pub resolution: CcResolution,
    pub include_end: bool,
    pub deduplicate_values: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcSmoothConfig {
    pub window_radius: usize,
    pub passes: u8,
    pub max_slew_per_step: Option<u16>,
    pub preserve_endpoints: bool,
}

impl Default for CcSmoothConfig {
    fn default() -> Self {
        Self {
            window_radius: 1,
            passes: 1,
            max_slew_per_step: None,
            preserve_endpoints: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledCcLaneLut {
    pub start_tick: u64,
    pub end_tick: u64,
    pub resolution: CcResolution,
    pub default_value: u16,
    samples_q16: [u32; BAKED_LUT_POINTS],
    pub active: bool,
}

impl CompiledCcLaneLut {
    pub fn sample_normalized(&self, time_norm: f32) -> f32 {
        if !self.active || !time_norm.is_finite() {
            return f32::from(self.default_value);
        }
        let clamped = time_norm.clamp(0.0, 1.0);
        let max_idx = BAKED_LUT_POINTS - 1;
        let scaled = clamped * (max_idx as f32);
        let base_idx = (scaled.floor() as usize).min(max_idx);
        let next_idx = (base_idx + 1).min(max_idx);
        let frac = scaled - (base_idx as f32);
        let a = (self.samples_q16[base_idx] as f32) / 65_536.0;
        let b = (self.samples_q16[next_idx] as f32) / 65_536.0;
        a + (b - a) * frac
    }

    pub fn sample_at_tick(&self, tick: u64) -> f32 {
        if !self.active {
            return f32::from(self.default_value);
        }
        if tick <= self.start_tick || self.end_tick <= self.start_tick {
            return self.sample_normalized(0.0);
        }
        if tick >= self.end_tick {
            return self.sample_normalized(1.0);
        }
        let span = (self.end_tick - self.start_tick) as f64;
        let offset = (tick - self.start_tick) as f64;
        self.sample_normalized((offset / span) as f32)
    }

    pub fn sample_count(&self) -> usize {
        BAKED_LUT_POINTS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CcLaneSnapshotDiff {
    pub added: usize,
    pub removed: usize,
    pub modified: usize,
    pub first_changed_tick: Option<u64>,
    pub last_changed_tick: Option<u64>,
}

pub fn evaluate_curve_unit(shape: CcCurveShape, t: f64) -> Result<f64, CcLaneError> {
    shape.validate()?;
    if !t.is_finite() || !(0.0..=1.0).contains(&t) {
        return Err(CcLaneError::InvalidUnitPosition);
    }
    if t == 0.0 {
        return Ok(0.0);
    }
    if t == 1.0 {
        return Ok(1.0);
    }
    let y = match shape {
        CcCurveShape::Linear => t,
        CcCurveShape::Step => 0.0,
        CcCurveShape::Exponential { tension_milli } => {
            let norm = f64::from(tension_milli) / f64::from(MAX_TENSION_MILLI);
            let exponent = (1.0 + norm.abs() * 3.0).clamp(1.0, 4.0);
            if norm >= 0.0 {
                t.powf(exponent)
            } else {
                1.0 - (1.0 - t).powf(exponent)
            }
        }
        CcCurveShape::Logarithmic { tension_milli } => {
            let norm = (f64::from(tension_milli).abs() / f64::from(MAX_TENSION_MILLI)).max(0.05);
            let k = norm * 9.0;
            if tension_milli >= 0 {
                (1.0 + k * t).ln() / (1.0 + k).ln()
            } else {
                1.0 - (1.0 + k * (1.0 - t)).ln() / (1.0 + k).ln()
            }
        }
        CcCurveShape::SCurve { tension_milli } => {
            let smooth = t * t * (3.0 - 2.0 * t);
            let norm = (f64::from(tension_milli) / f64::from(MAX_TENSION_MILLI)).clamp(-1.0, 1.0);
            if norm >= 0.0 {
                let steep = smooth * smooth * (3.0 - 2.0 * smooth);
                smooth + (steep - smooth) * norm
            } else {
                smooth + (t - smooth) * (-norm)
            }
        }
        CcCurveShape::Sine => {
            let half_pi = core::f64::consts::FRAC_PI_2;
            (t * half_pi).sin()
        }
        CcCurveShape::Cosine => {
            let pi = core::f64::consts::PI;
            0.5 - 0.5 * (t * pi).cos()
        }
    };
    Ok(y.clamp(0.0, 1.0))
}

fn validate_channel_and_cc(channel: u8, cc_number: u8) -> Result<(), CcLaneError> {
    if channel > MAX_CHANNEL {
        return Err(CcLaneError::InvalidChannel(channel));
    }
    if cc_number > MAX_CC_NUMBER {
        return Err(CcLaneError::InvalidCcNumber(cc_number));
    }
    Ok(())
}

fn validate_sorted_events(events: &[CcEvent], resolution: CcResolution) -> Result<(), CcLaneError> {
    if events.len() > MAX_EVENTS_PER_LANE {
        return Err(CcLaneError::TooManyEvents {
            actual: events.len(),
            limit: MAX_EVENTS_PER_LANE,
        });
    }
    let mut prev: Option<u64> = None;
    for ev in events {
        resolution.validate_value(ev.value)?;
        if let Some(p) = prev
            && ev.tick < p
        {
            return Err(CcLaneError::UnsortedTicks {
                previous: p,
                current: ev.tick,
            });
        }
        prev = Some(ev.tick);
    }
    Ok(())
}

fn lerp_u16_value(start: u16, end: u16, u: f64, max: u16) -> u16 {
    let s = f64::from(start);
    let e = f64::from(end);
    let raw = (s + (e - s) * u).round();
    if raw <= 0.0 {
        return 0;
    }
    let clamped = raw.min(f64::from(max));
    clamped as u16
}

pub fn draw_ramp(spec: &CcRampSpec) -> Result<Vec<CcEvent>, CcLaneError> {
    spec.shape.validate()?;
    spec.resolution.validate_value(spec.start_value)?;
    spec.resolution.validate_value(spec.end_value)?;
    if spec.step_ticks == 0 {
        return Err(CcLaneError::InvalidStepTicks(spec.step_ticks));
    }
    if spec.start_tick > spec.end_tick {
        return Err(CcLaneError::InvalidTickRange {
            start_tick: spec.start_tick,
            end_tick: spec.end_tick,
        });
    }
    if spec.start_tick == spec.end_tick {
        return Ok(vec![CcEvent::new(spec.start_tick, spec.end_value)]);
    }

    let span = spec.end_tick - spec.start_tick;
    let estimated = span.saturating_div(spec.step_ticks).saturating_add(2);
    if estimated > MAX_EVENTS_PER_LANE as u64 {
        return Err(CcLaneError::TooManyEvents {
            actual: MAX_EVENTS_PER_LANE + 1,
            limit: MAX_EVENTS_PER_LANE,
        });
    }

    let max_val = spec.resolution.max_value();
    let mut out: Vec<CcEvent> = Vec::with_capacity(estimated as usize);
    let mut tick = spec.start_tick;
    while tick < spec.end_tick {
        let t = ((tick - spec.start_tick) as f64) / (span as f64);
        let u = evaluate_curve_unit(spec.shape, t)?;
        let value = lerp_u16_value(spec.start_value, spec.end_value, u, max_val);
        let should_push = if spec.deduplicate_values {
            match out.last() {
                Some(last) => last.value != value,
                None => true,
            }
        } else {
            true
        };
        if should_push {
            out.push(CcEvent::new(tick, value));
        }
        tick = tick.saturating_add(spec.step_ticks);
    }

    if spec.include_end {
        let push_end = if spec.deduplicate_values {
            match out.last() {
                Some(last) => last.value != spec.end_value,
                None => true,
            }
        } else {
            true
        };
        if push_end {
            out.push(CcEvent::new(spec.end_tick, spec.end_value));
        }
    }

    if out.len() > MAX_EVENTS_PER_LANE {
        return Err(CcLaneError::TooManyEvents {
            actual: out.len(),
            limit: MAX_EVENTS_PER_LANE,
        });
    }
    Ok(out)
}

fn vertical_error(left: CcEvent, right: CcEvent, mid: CcEvent) -> f64 {
    if right.tick <= left.tick {
        return (f64::from(mid.value) - f64::from(left.value)).abs();
    }
    let ratio = ((mid.tick.saturating_sub(left.tick)) as f64) / ((right.tick - left.tick) as f64);
    let predicted =
        f64::from(left.value) + (f64::from(right.value) - f64::from(left.value)) * ratio;
    (f64::from(mid.value) - predicted).abs()
}

fn mark_local_extremes(events: &[CcEvent], keep: &mut [bool]) {
    if events.len() < 3 {
        return;
    }
    for idx in 1..events.len() - 1 {
        let prev = events[idx - 1].value;
        let curr = events[idx].value;
        let next = events[idx + 1].value;
        if (curr > prev && curr >= next)
            || (curr >= prev && curr > next)
            || (curr < prev && curr <= next)
            || (curr <= prev && curr < next)
        {
            keep[idx] = true;
        }
    }
}

fn apply_rdp_flags(events: &[CcEvent], tolerance: f64, keep: &mut [bool]) {
    if events.len() <= 2 {
        for flag in keep.iter_mut() {
            *flag = true;
        }
        return;
    }
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut anchor = 0usize;
    for (idx, flag) in keep.iter().enumerate().skip(1) {
        if *flag || idx == events.len() - 1 {
            if idx > anchor + 1 {
                stack.push((anchor, idx));
            }
            anchor = idx;
        }
    }

    while let Some((start, end)) = stack.pop() {
        let mut max_err = -1.0_f64;
        let mut split_idx = start;
        for (idx, ev) in events.iter().enumerate().take(end).skip(start + 1) {
            let err = vertical_error(events[start], events[end], *ev);
            if err > max_err {
                max_err = err;
                split_idx = idx;
            }
        }
        if max_err > tolerance && split_idx > start && split_idx < end {
            keep[split_idx] = true;
            if split_idx > start + 1 {
                stack.push((start, split_idx));
            }
            if end > split_idx + 1 {
                stack.push((split_idx, end));
            }
        }
    }
}

fn enforce_event_limit(events: &[CcEvent], kept_indices: Vec<usize>, limit: usize) -> Vec<usize> {
    if kept_indices.len() <= limit {
        return kept_indices;
    }
    let mut active = kept_indices;
    while active.len() > limit && active.len() > 2 {
        let mut drop_pos = 1usize;
        let mut lowest_err = f64::MAX;
        for pos in 1..active.len() - 1 {
            let idx = active[pos];
            if events[idx].pinned {
                continue;
            }
            let err = vertical_error(
                events[active[pos - 1]],
                events[active[pos + 1]],
                events[idx],
            );
            if err < lowest_err {
                lowest_err = err;
                drop_pos = pos;
            }
        }
        if events[active[drop_pos]].pinned {
            break;
        }
        active.remove(drop_pos);
    }
    active
}

fn compute_thinning_stats(original: &[CcEvent], kept: &[CcEvent]) -> CcThinningStats {
    let input_count = original.len();
    let output_count = kept.len();
    let removed_count = input_count.saturating_sub(output_count);
    let compression_ratio_bps = if input_count == 0 {
        0
    } else {
        (((output_count as u64) * 10_000) / (input_count as u64)) as u32
    };

    let mut max_err: f64 = 0.0;
    let mut sum_err: f64 = 0.0;
    if !kept.is_empty() {
        for ev in original {
            let err = match interpolate_linear_unchecked(kept, ev.tick) {
                Some(pred) => (f64::from(ev.value) - pred).abs(),
                None => 0.0,
            };
            if err > max_err {
                max_err = err;
            }
            sum_err += err;
        }
    }
    let mean_error_milli = if input_count == 0 {
        0
    } else {
        ((sum_err * 1_000.0) / (input_count as f64)).round() as u32
    };

    CcThinningStats {
        input_count,
        output_count,
        removed_count,
        compression_ratio_bps,
        max_error: max_err.round() as u16,
        mean_error_milli,
    }
}

fn interpolate_linear_unchecked(events: &[CcEvent], tick: u64) -> Option<f64> {
    if events.is_empty() {
        return None;
    }
    if events.len() == 1 || tick <= events[0].tick {
        return Some(f64::from(events[0].value));
    }
    let last = events[events.len() - 1];
    if tick >= last.tick {
        return Some(f64::from(last.value));
    }
    let idx = events.partition_point(|e| e.tick < tick);
    if idx < events.len() && events[idx].tick == tick {
        return Some(f64::from(events[idx].value));
    }
    let left = events[idx - 1];
    let right = events[idx];
    if right.tick <= left.tick {
        return Some(f64::from(right.value));
    }
    let t = ((tick - left.tick) as f64) / ((right.tick - left.tick) as f64);
    Some(f64::from(left.value) + (f64::from(right.value) - f64::from(left.value)) * t)
}

pub fn thin_events(
    events: &[CcEvent],
    resolution: CcResolution,
    config: &CcThinningConfig,
) -> Result<(Vec<CcEvent>, CcThinningStats), CcLaneError> {
    validate_sorted_events(events, resolution)?;
    if let Some(limit) = config.max_output_events
        && limit < 2
    {
        return Err(CcLaneError::InvalidEventLimit(limit));
    }
    if events.is_empty() {
        return Ok((
            Vec::new(),
            CcThinningStats {
                input_count: 0,
                output_count: 0,
                removed_count: 0,
                compression_ratio_bps: 0,
                max_error: 0,
                mean_error_milli: 0,
            },
        ));
    }
    if events.len() <= 2 {
        let kept = events.to_vec();
        let stats = compute_thinning_stats(events, &kept);
        return Ok((kept, stats));
    }

    let n = events.len();
    let mut keep = vec![false; n];
    if config.preserve_endpoints {
        keep[0] = true;
        keep[n - 1] = true;
    }
    if config.preserve_pinned {
        for (idx, ev) in events.iter().enumerate() {
            if ev.pinned {
                keep[idx] = true;
            }
        }
    }
    if config.preserve_extremes {
        mark_local_extremes(events, &mut keep);
    }

    match config.mode {
        ThinningMode::Deadband => {
            let mut last_kept = events[0];
            keep[0] = true;
            for (idx, ev) in events.iter().enumerate().skip(1) {
                let diff = ev.value.abs_diff(last_kept.value);
                if keep[idx] || diff > config.value_tolerance {
                    keep[idx] = true;
                    last_kept = *ev;
                }
            }
        }
        ThinningMode::MinTickSpacing => {
            let mut last_tick = events[0].tick;
            keep[0] = true;
            for (idx, ev) in events.iter().enumerate().skip(1) {
                if keep[idx] || ev.tick.saturating_sub(last_tick) >= config.min_tick_spacing {
                    keep[idx] = true;
                    last_tick = ev.tick;
                }
            }
        }
        ThinningMode::RamerDouglasPeucker => {
            keep[0] = true;
            keep[n - 1] = true;
            apply_rdp_flags(events, f64::from(config.value_tolerance), &mut keep);
        }
        ThinningMode::Hybrid => {
            keep[0] = true;
            keep[n - 1] = true;
            let mut last_kept = events[0];
            let mut stage_indices = vec![0usize];
            for (idx, ev) in events.iter().enumerate().skip(1) {
                let spacing_ok = ev.tick.saturating_sub(last_kept.tick) >= config.min_tick_spacing;
                let value_ok = ev.value.abs_diff(last_kept.value) > config.value_tolerance;
                if keep[idx] || (spacing_ok && value_ok) {
                    stage_indices.push(idx);
                    last_kept = *ev;
                }
            }
            if stage_indices.last().copied() != Some(n - 1) {
                stage_indices.push(n - 1);
            }
            let stage_events: Vec<CcEvent> = stage_indices.iter().map(|&i| events[i]).collect();
            let mut stage_keep = vec![false; stage_events.len()];
            stage_keep[0] = true;
            let last_pos = stage_events.len() - 1;
            stage_keep[last_pos] = true;
            if config.preserve_pinned {
                for (pos, ev) in stage_events.iter().enumerate() {
                    if ev.pinned {
                        stage_keep[pos] = true;
                    }
                }
            }
            if config.preserve_extremes {
                mark_local_extremes(&stage_events, &mut stage_keep);
            }
            apply_rdp_flags(
                &stage_events,
                f64::from(config.value_tolerance),
                &mut stage_keep,
            );
            keep.fill(false);
            for (pos, flag) in stage_keep.into_iter().enumerate() {
                if flag {
                    keep[stage_indices[pos]] = true;
                }
            }
        }
    }

    let mut kept_indices: Vec<usize> = keep
        .into_iter()
        .enumerate()
        .filter_map(|(idx, flag)| if flag { Some(idx) } else { None })
        .collect();

    if let Some(limit) = config.max_output_events {
        kept_indices = enforce_event_limit(events, kept_indices, limit);
    }

    let kept: Vec<CcEvent> = kept_indices.into_iter().map(|i| events[i]).collect();
    let stats = compute_thinning_stats(events, &kept);
    Ok((kept, stats))
}

pub fn draw_freehand_stroke(
    points: &[CcPoint],
    resolution: CcResolution,
    thinning: &CcThinningConfig,
) -> Result<(Vec<CcEvent>, CcThinningStats), CcLaneError> {
    if points.is_empty() {
        return Err(CcLaneError::EmptyInput);
    }
    if points.len() > MAX_DRAW_POINTS_PER_STROKE {
        return Err(CcLaneError::TooManyStrokePoints {
            actual: points.len(),
            limit: MAX_DRAW_POINTS_PER_STROKE,
        });
    }
    let mut normalized: Vec<(u64, usize, u16)> = Vec::with_capacity(points.len());
    for (order, pt) in points.iter().enumerate() {
        let valid = resolution.validate_value(pt.value)?;
        normalized.push((pt.tick, order, valid));
    }
    normalized.sort_by_key(|&(tick, order, _)| (tick, order));

    let mut collapsed: Vec<CcEvent> = Vec::with_capacity(normalized.len());
    for (tick, _, value) in normalized {
        if let Some(last) = collapsed.last_mut()
            && last.tick == tick
        {
            last.value = value;
            continue;
        }
        collapsed.push(CcEvent::new(tick, value));
    }
    thin_events(&collapsed, resolution, thinning)
}

pub fn smooth_events(
    events: &[CcEvent],
    resolution: CcResolution,
    config: &CcSmoothConfig,
) -> Result<Vec<CcEvent>, CcLaneError> {
    validate_sorted_events(events, resolution)?;
    if config.window_radius == 0 || config.window_radius > 64 {
        return Err(CcLaneError::InvalidSmoothWindow(config.window_radius));
    }
    if config.passes == 0 || config.passes > MAX_SMOOTH_PASSES {
        return Err(CcLaneError::InvalidSmoothPasses(config.passes));
    }
    if let Some(slew) = config.max_slew_per_step
        && slew == 0
    {
        return Err(CcLaneError::InvalidSlewRate(slew));
    }
    if events.len() <= 2 {
        return Ok(events.to_vec());
    }

    let max_val = resolution.max_value();
    let mut current = events.to_vec();
    let n = current.len();

    for _ in 0..config.passes {
        let mut next = current.clone();
        for (idx, target) in next.iter_mut().enumerate() {
            if config.preserve_endpoints && (idx == 0 || idx == n - 1) {
                continue;
            }
            let start = idx.saturating_sub(config.window_radius);
            let end = idx.saturating_add(config.window_radius).min(n - 1);
            let mut sum: u64 = 0;
            let mut count: u64 = 0;
            for ev in current.iter().take(end + 1).skip(start) {
                sum = sum.saturating_add(u64::from(ev.value));
                count += 1;
            }
            let avg = ((sum + count / 2) / count) as u16;
            target.value = avg.min(max_val);
        }
        current = next;
    }

    if let Some(max_slew) = config.max_slew_per_step {
        let mut prev_val = current[0].value;
        for (idx, ev) in current.iter_mut().enumerate().skip(1) {
            if config.preserve_endpoints && idx == n - 1 {
                break;
            }
            if ev.value > prev_val {
                ev.value = ev.value.min(prev_val.saturating_add(max_slew));
            } else {
                ev.value = ev.value.max(prev_val.saturating_sub(max_slew));
            }
            prev_val = ev.value;
        }
    }

    Ok(current)
}

pub fn interpolate_value_at(
    events: &[CcEvent],
    tick: u64,
    shape: CcCurveShape,
    resolution: CcResolution,
) -> Result<Option<u16>, CcLaneError> {
    shape.validate()?;
    validate_sorted_events(events, resolution)?;
    if events.is_empty() {
        return Ok(None);
    }
    if tick <= events[0].tick {
        return Ok(Some(events[0].value));
    }
    let last = events[events.len() - 1];
    if tick >= last.tick {
        return Ok(Some(last.value));
    }
    let idx = events.partition_point(|e| e.tick < tick);
    if idx < events.len() && events[idx].tick == tick {
        return Ok(Some(events[idx].value));
    }
    let left = events[idx - 1];
    let right = events[idx];
    if right.tick <= left.tick {
        return Ok(Some(right.value));
    }
    let t = ((tick - left.tick) as f64) / ((right.tick - left.tick) as f64);
    let u = evaluate_curve_unit(shape, t)?;
    let val = lerp_u16_value(left.value, right.value, u, resolution.max_value());
    Ok(Some(val))
}

pub fn resample_lane_grid(
    events: &[CcEvent],
    start_tick: u64,
    end_tick: u64,
    step_ticks: u64,
    shape: CcCurveShape,
    resolution: CcResolution,
) -> Result<Vec<CcEvent>, CcLaneError> {
    shape.validate()?;
    validate_sorted_events(events, resolution)?;
    if step_ticks == 0 {
        return Err(CcLaneError::InvalidStepTicks(step_ticks));
    }
    if start_tick > end_tick {
        return Err(CcLaneError::InvalidTickRange {
            start_tick,
            end_tick,
        });
    }
    if events.is_empty() {
        return Err(CcLaneError::EmptyInput);
    }
    let estimated = (end_tick - start_tick)
        .saturating_div(step_ticks)
        .saturating_add(2);
    if estimated > MAX_EVENTS_PER_LANE as u64 {
        return Err(CcLaneError::TooManyEvents {
            actual: MAX_EVENTS_PER_LANE + 1,
            limit: MAX_EVENTS_PER_LANE,
        });
    }

    let mut out: Vec<CcEvent> = Vec::with_capacity(estimated as usize);
    let mut tick = start_tick;
    while tick < end_tick {
        if let Some(val) = interpolate_value_at(events, tick, shape, resolution)? {
            out.push(CcEvent::new(tick, val));
        }
        tick = tick.saturating_add(step_ticks);
    }
    if let Some(val) = interpolate_value_at(events, end_tick, shape, resolution)? {
        out.push(CcEvent::new(end_tick, val));
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CcLane {
    pub channel: u8,
    pub cc_number: u8,
    pub resolution: CcResolution,
    events: Vec<CcEvent>,
}

impl CcLane {
    pub fn new(channel: u8, cc_number: u8, resolution: CcResolution) -> Result<Self, CcLaneError> {
        validate_channel_and_cc(channel, cc_number)?;
        Ok(Self {
            channel,
            cc_number,
            resolution,
            events: Vec::new(),
        })
    }

    pub fn events(&self) -> &[CcEvent] {
        &self.events
    }

    pub fn len(&self) -> usize {
        self.events.len()
    }

    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    pub fn insert_or_replace(&mut self, event: CcEvent) -> Result<(), CcLaneError> {
        self.resolution.validate_value(event.value)?;
        let idx = self.events.partition_point(|e| e.tick < event.tick);
        if idx < self.events.len() && self.events[idx].tick == event.tick {
            self.events[idx] = event;
            return Ok(());
        }
        if self.events.len() >= MAX_EVENTS_PER_LANE {
            return Err(CcLaneError::TooManyEvents {
                actual: self.events.len() + 1,
                limit: MAX_EVENTS_PER_LANE,
            });
        }
        self.events.insert(idx, event);
        Ok(())
    }

    pub fn remove_range(&mut self, start_tick: u64, end_tick: u64) -> Result<usize, CcLaneError> {
        if start_tick > end_tick {
            return Err(CcLaneError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        let before = self.events.len();
        self.events
            .retain(|ev| ev.tick < start_tick || ev.tick > end_tick);
        Ok(before.saturating_sub(self.events.len()))
    }

    pub fn apply_ramp(&mut self, spec: &CcRampSpec) -> Result<usize, CcLaneError> {
        let mut ramp_events = draw_ramp(spec)?;
        if spec.resolution != self.resolution {
            for ev in &mut ramp_events {
                ev.value = spec.resolution.scale_value_to(ev.value, self.resolution)?;
            }
        }
        self.remove_range(spec.start_tick, spec.end_tick)?;
        let new_total = self.events.len().saturating_add(ramp_events.len());
        if new_total > MAX_EVENTS_PER_LANE {
            return Err(CcLaneError::TooManyEvents {
                actual: new_total,
                limit: MAX_EVENTS_PER_LANE,
            });
        }
        let count = ramp_events.len();
        for ev in ramp_events {
            self.insert_or_replace(ev)?;
        }
        Ok(count)
    }

    pub fn thin_in_place(
        &mut self,
        config: &CcThinningConfig,
    ) -> Result<CcThinningStats, CcLaneError> {
        let (thinned, stats) = thin_events(&self.events, self.resolution, config)?;
        self.events = thinned;
        Ok(stats)
    }

    pub fn smooth_in_place(&mut self, config: &CcSmoothConfig) -> Result<(), CcLaneError> {
        let smoothed = smooth_events(&self.events, self.resolution, config)?;
        self.events = smoothed;
        Ok(())
    }

    pub fn convert_resolution(&mut self, target: CcResolution) -> Result<(), CcLaneError> {
        if self.resolution == target {
            return Ok(());
        }
        for ev in &mut self.events {
            ev.value = self.resolution.scale_value_to(ev.value, target)?;
        }
        self.resolution = target;
        Ok(())
    }

    pub fn evaluate_at(&self, tick: u64, shape: CcCurveShape) -> Result<Option<u16>, CcLaneError> {
        interpolate_value_at(&self.events, tick, shape, self.resolution)
    }

    pub fn compile_lut(
        &self,
        default_value: u16,
        shape: CcCurveShape,
    ) -> Result<CompiledCcLaneLut, CcLaneError> {
        shape.validate()?;
        let valid_default = self.resolution.validate_value(default_value)?;
        let mut samples_q16 = [u32::from(valid_default) << 16; BAKED_LUT_POINTS];
        if self.events.is_empty() {
            return Ok(CompiledCcLaneLut {
                start_tick: 0,
                end_tick: 0,
                resolution: self.resolution,
                default_value: valid_default,
                samples_q16,
                active: false,
            });
        }
        let start_tick = self.events[0].tick;
        let end_tick = self.events[self.events.len() - 1].tick;
        let span = end_tick.saturating_sub(start_tick);
        let max_idx = BAKED_LUT_POINTS - 1;
        for (i, slot) in samples_q16.iter_mut().enumerate() {
            let tick = if span == 0 {
                start_tick
            } else {
                start_tick.saturating_add((span * (i as u64)) / (max_idx as u64))
            };
            let val = match self.evaluate_at(tick, shape)? {
                Some(v) => v,
                None => valid_default,
            };
            *slot = u32::from(val) << 16;
        }
        Ok(CompiledCcLaneLut {
            start_tick,
            end_tick,
            resolution: self.resolution,
            default_value: valid_default,
            samples_q16,
            active: true,
        })
    }

    pub fn diff_against(&self, other: &Self) -> CcLaneSnapshotDiff {
        let mut lhs: BTreeMap<u64, u16> = BTreeMap::new();
        let mut rhs: BTreeMap<u64, u16> = BTreeMap::new();
        for ev in &self.events {
            lhs.insert(ev.tick, ev.value);
        }
        for ev in &other.events {
            rhs.insert(ev.tick, ev.value);
        }

        let mut added = 0usize;
        let mut removed = 0usize;
        let mut modified = 0usize;
        let mut first_changed: Option<u64> = None;
        let mut last_changed: Option<u64> = None;

        let mut record_tick = |tick: u64| {
            if first_changed.is_none() {
                first_changed = Some(tick);
            }
            last_changed = Some(tick);
        };

        let mut ticks: BTreeSet<u64> = BTreeSet::new();
        ticks.extend(lhs.keys().copied());
        ticks.extend(rhs.keys().copied());

        for tick in ticks {
            match (lhs.get(&tick), rhs.get(&tick)) {
                (None, Some(_)) => {
                    added += 1;
                    record_tick(tick);
                }
                (Some(_), None) => {
                    removed += 1;
                    record_tick(tick);
                }
                (Some(a), Some(b)) if a != b => {
                    modified += 1;
                    record_tick(tick);
                }
                _ => {}
            }
        }

        CcLaneSnapshotDiff {
            added,
            removed,
            modified,
            first_changed_tick: first_changed,
            last_changed_tick: last_changed,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CcLaneBank {
    lanes: BTreeMap<(u8, u8), CcLane>,
    muted_channels: BTreeSet<u8>,
}

impl CcLaneBank {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert_lane(&mut self, lane: CcLane) -> Result<(), CcLaneError> {
        validate_channel_and_cc(lane.channel, lane.cc_number)?;
        self.lanes.insert((lane.channel, lane.cc_number), lane);
        Ok(())
    }

    pub fn get_lane(&self, channel: u8, cc_number: u8) -> Option<&CcLane> {
        self.lanes.get(&(channel, cc_number))
    }

    pub fn get_lane_mut(&mut self, channel: u8, cc_number: u8) -> Option<&mut CcLane> {
        self.lanes.get_mut(&(channel, cc_number))
    }

    pub fn remove_lane(&mut self, channel: u8, cc_number: u8) -> Result<CcLane, CcLaneError> {
        self.lanes
            .remove(&(channel, cc_number))
            .ok_or(CcLaneError::LaneNotFound { channel, cc_number })
    }

    pub fn set_channel_muted(&mut self, channel: u8, muted: bool) -> Result<(), CcLaneError> {
        if channel > MAX_CHANNEL {
            return Err(CcLaneError::InvalidChannel(channel));
        }
        if muted {
            self.muted_channels.insert(channel);
        } else {
            self.muted_channels.remove(&channel);
        }
        Ok(())
    }

    pub fn is_channel_muted(&self, channel: u8) -> bool {
        self.muted_channels.contains(&channel)
    }

    pub fn active_cc_numbers(&self, channel: u8) -> Vec<u8> {
        if self.muted_channels.contains(&channel) {
            return Vec::new();
        }
        self.lanes
            .keys()
            .filter(|&&(ch, _)| ch == channel)
            .map(|&(_, cc)| cc)
            .collect()
    }

    pub fn total_event_count(&self) -> usize {
        self.lanes.values().map(CcLane::len).sum()
    }

    pub fn thin_all(
        &mut self,
        config: &CcThinningConfig,
    ) -> Result<BTreeMap<(u8, u8), CcThinningStats>, CcLaneError> {
        let mut results = BTreeMap::new();
        for (&key, lane) in &mut self.lanes {
            let stats = lane.thin_in_place(config)?;
            results.insert(key, stats);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests;
