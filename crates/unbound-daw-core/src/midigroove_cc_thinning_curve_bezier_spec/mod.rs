use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MAX_BIT7_VALUE: u16 = 127;
const MAX_BIT14_VALUE: u16 = 16383;
const MAX_CHANNEL: u8 = 15;
const MAX_CONTROLLER: u8 = 127;
const DEFAULT_MAX_SAMPLES: usize = 65536;
const BINARY_SEARCH_ITERS: usize = 64;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum CcBitDepth {
    Bit7,
    Bit14,
}

impl CcBitDepth {
    pub fn max_value(self) -> u16 {
        match self {
            Self::Bit7 => MAX_BIT7_VALUE,
            Self::Bit14 => MAX_BIT14_VALUE,
        }
    }

    pub fn clamp_float(self, value: f64) -> Result<u16, CcSpecError> {
        if !value.is_finite() {
            return Err(CcSpecError::InvalidValue(value));
        }
        let max_v = self.max_value() as f64;
        let clamped = value.clamp(0.0, max_v).round();
        Ok(clamped as u16)
    }

    pub fn clamp_int(self, value: i64) -> u16 {
        let max_v = self.max_value() as i64;
        value.clamp(0, max_v) as u16
    }

    pub fn quantize_step(self, value: u16, step: u16) -> Result<u16, CcSpecError> {
        if step == 0 {
            return Err(CcSpecError::InvalidQuantizeStep(step));
        }
        let max_v = self.max_value();
        let clamped = value.min(max_v) as u32;
        let s = step as u32;
        let half = s / 2;
        let snapped = ((clamped.saturating_add(half)) / s).saturating_mul(s);
        Ok(snapped.min(max_v as u32) as u16)
    }

    pub fn scale_to(self, value: u16, target: Self) -> u16 {
        let clamped = value.min(self.max_value()) as u32;
        match (self, target) {
            (Self::Bit7, Self::Bit7) | (Self::Bit14, Self::Bit14) => clamped as u16,
            (Self::Bit7, Self::Bit14) => {
                ((clamped * (MAX_BIT14_VALUE as u32) + 63) / (MAX_BIT7_VALUE as u32)) as u16
            }
            (Self::Bit14, Self::Bit7) => {
                ((clamped * (MAX_BIT7_VALUE as u32) + 8191) / (MAX_BIT14_VALUE as u32)) as u16
            }
        }
    }
}

pub fn split_14bit(value: u16) -> (u8, u8) {
    let clamped = value.min(MAX_BIT14_VALUE);
    let msb = ((clamped >> 7) & 0x7f) as u8;
    let lsb = (clamped & 0x7f) as u8;
    (msb, lsb)
}

pub fn combine_14bit(msb: u8, lsb: u8) -> Result<u16, CcSpecError> {
    if msb > 127 || lsb > 127 {
        return Err(CcSpecError::InvalidMsbLsb { msb, lsb });
    }
    Ok(((msb as u16) << 7) | (lsb as u16))
}

#[derive(Clone, Debug, PartialEq)]
pub enum CcSpecError {
    InvalidChannel(u8),
    InvalidController(u8),
    InvalidSampleStep(i64),
    InvalidTolerance(f64),
    InvalidControlParam(f64),
    InvalidValue(f64),
    InvalidTickOrder { prev: i64, next: i64 },
    InvalidTickRange { start: i64, end: i64 },
    InvalidQuantizeStep(u16),
    EmptyPoints,
    InsufficientPoints { got: usize, min: usize },
    TooManySamples { count: usize, max: usize },
    InvalidMsbLsb { msb: u8, lsb: u8 },
    NonMonotonicBezierTick { index: usize },
    ValueOutOfDepthRange { value: u16, depth: CcBitDepth },
}

impl fmt::Display for CcSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => {
                write!(f, "控制器通道超出有效范围 0..=15：{ch}")
            }
            Self::InvalidController(cc) => {
                write!(f, "控制器编号超出有效范围 0..=127：{cc}")
            }
            Self::InvalidSampleStep(step) => {
                write!(f, "重采样步进刻度必须大于 0：{step}")
            }
            Self::InvalidTolerance(tol) => {
                write!(f, "抽稀容差必须为有限非负数：{tol}")
            }
            Self::InvalidControlParam(param) => {
                write!(f, "贝塞尔控制参数必须位于有限区间 0..=1：{param}")
            }
            Self::InvalidValue(value) => {
                write!(f, "控制器数值必须为有限实数：{value}")
            }
            Self::InvalidTickOrder { prev, next } => {
                write!(f, "事件刻度必须非递减：前项 {prev} 大于后项 {next}")
            }
            Self::InvalidTickRange { start, end } => {
                write!(f, "曲线刻度区间非法：起点 {start} 大于终点 {end}")
            }
            Self::InvalidQuantizeStep(step) => {
                write!(f, "步进量化宽度必须大于或等于 1：{step}")
            }
            Self::EmptyPoints => write!(f, "输入曲线段或事件列表不能为空"),
            Self::InsufficientPoints { got, min } => {
                write!(f, "输入点数量不足：当前 {got}，至少需要 {min}")
            }
            Self::TooManySamples { count, max } => {
                write!(f, "重采样点数超过上限：当前 {count}，上限 {max}")
            }
            Self::InvalidMsbLsb { msb, lsb } => {
                write!(f, "14 位高低字节必须位于 0..=127：msb={msb}，lsb={lsb}")
            }
            Self::NonMonotonicBezierTick { index } => {
                write!(f, "贝塞尔曲线第 {index} 段控制点刻度非单调递增")
            }
            Self::ValueOutOfDepthRange { value, depth } => {
                write!(f, "控制器数值 {value} 超出位深上限 {}", depth.max_value())
            }
        }
    }
}

impl Error for CcSpecError {}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CcEvent {
    pub tick: i64,
    pub channel: u8,
    pub controller: u8,
    pub value: u16,
    pub depth: CcBitDepth,
}

impl CcEvent {
    pub fn new(
        tick: i64,
        channel: u8,
        controller: u8,
        value: u16,
        depth: CcBitDepth,
    ) -> Result<Self, CcSpecError> {
        let evt = Self {
            tick,
            channel,
            controller,
            value,
            depth,
        };
        evt.validate()?;
        Ok(evt)
    }

    pub fn validate(&self) -> Result<(), CcSpecError> {
        if self.channel > MAX_CHANNEL {
            return Err(CcSpecError::InvalidChannel(self.channel));
        }
        if self.controller > MAX_CONTROLLER {
            return Err(CcSpecError::InvalidController(self.controller));
        }
        if self.value > self.depth.max_value() {
            return Err(CcSpecError::ValueOutOfDepthRange {
                value: self.value,
                depth: self.depth,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BezierSegment {
    pub t0: i64,
    pub v0: f64,
    pub c1_t: f64,
    pub c1_v: f64,
    pub c2_t: f64,
    pub c2_v: f64,
    pub t1: i64,
    pub v1: f64,
}

impl BezierSegment {
    pub fn linear(t0: i64, v0: f64, t1: i64, v1: f64) -> Result<Self, CcSpecError> {
        Self::from_normalized_handles(
            t0,
            v0,
            t1,
            v1,
            1.0 / 3.0,
            v0 + (v1 - v0) / 3.0,
            2.0 / 3.0,
            v0 + 2.0 * (v1 - v0) / 3.0,
        )
    }

    pub fn ease_in_out(t0: i64, v0: f64, t1: i64, v1: f64) -> Result<Self, CcSpecError> {
        Self::from_normalized_handles(t0, v0, t1, v1, 0.42, v0, 0.58, v1)
    }

    pub fn from_normalized_handles(
        t0: i64,
        v0: f64,
        t1: i64,
        v1: f64,
        h1_t: f64,
        c1_v: f64,
        h2_t: f64,
        c2_v: f64,
    ) -> Result<Self, CcSpecError> {
        if t0 > t1 {
            return Err(CcSpecError::InvalidTickRange { start: t0, end: t1 });
        }
        if !h1_t.is_finite() || !(0.0..=1.0).contains(&h1_t) {
            return Err(CcSpecError::InvalidControlParam(h1_t));
        }
        if !h2_t.is_finite() || !(0.0..=1.0).contains(&h2_t) {
            return Err(CcSpecError::InvalidControlParam(h2_t));
        }
        if h1_t > h2_t {
            return Err(CcSpecError::NonMonotonicBezierTick { index: 0 });
        }
        for v in [v0, c1_v, c2_v, v1] {
            if !v.is_finite() {
                return Err(CcSpecError::InvalidValue(v));
            }
        }
        let span = (t1 as f64) - (t0 as f64);
        let seg = Self {
            t0,
            v0,
            c1_t: (t0 as f64) + span * h1_t,
            c1_v,
            c2_t: (t0 as f64) + span * h2_t,
            c2_v,
            t1,
            v1,
        };
        seg.validate(0)?;
        Ok(seg)
    }

    pub fn validate(&self, index: usize) -> Result<(), CcSpecError> {
        if self.t0 > self.t1 {
            return Err(CcSpecError::InvalidTickRange {
                start: self.t0,
                end: self.t1,
            });
        }
        for v in [self.v0, self.c1_v, self.c2_v, self.v1, self.c1_t, self.c2_t] {
            if !v.is_finite() {
                return Err(CcSpecError::InvalidValue(v));
            }
        }
        let f0 = self.t0 as f64;
        let f1 = self.t1 as f64;
        if self.c1_t < f0 || self.c2_t < self.c1_t || f1 < self.c2_t {
            return Err(CcSpecError::NonMonotonicBezierTick { index });
        }
        Ok(())
    }

    pub fn eval_point(&self, u: f64) -> Result<(f64, f64), CcSpecError> {
        if !u.is_finite() || !(0.0..=1.0).contains(&u) {
            return Err(CcSpecError::InvalidControlParam(u));
        }
        let inv = 1.0 - u;
        let b0 = inv * inv * inv;
        let b1 = 3.0 * inv * inv * u;
        let b2 = 3.0 * inv * u * u;
        let b3 = u * u * u;
        let t = b0 * (self.t0 as f64) + b1 * self.c1_t + b2 * self.c2_t + b3 * (self.t1 as f64);
        let v = b0 * self.v0 + b1 * self.c1_v + b2 * self.c2_v + b3 * self.v1;
        Ok((t, v))
    }

    pub fn eval_value_at_tick(&self, tick: i64) -> Result<f64, CcSpecError> {
        self.validate(0)?;
        if tick < self.t0 || tick > self.t1 {
            return Err(CcSpecError::InvalidTickRange {
                start: self.t0,
                end: self.t1,
            });
        }
        if self.t0 == self.t1 || tick == self.t0 {
            return Ok(self.v0);
        }
        if tick == self.t1 {
            return Ok(self.v1);
        }
        let target = tick as f64;
        let mut lo = 0.0_f64;
        let mut hi = 1.0_f64;
        let mut best_v = self.v0;
        for _ in 0..BINARY_SEARCH_ITERS {
            let mid = 0.5 * (lo + hi);
            let (mt, mv) = self.eval_point(mid)?;
            best_v = mv;
            if (mt - target).abs() <= 1e-9 {
                break;
            }
            if mt < target {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Ok(best_v)
    }

    pub fn eval_clamped_at_tick(&self, tick: i64, depth: CcBitDepth) -> Result<u16, CcSpecError> {
        let raw = self.eval_value_at_tick(tick)?;
        depth.clamp_float(raw)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ResampleConfig {
    pub channel: u8,
    pub controller: u8,
    pub depth: CcBitDepth,
    pub tick_step: i64,
    pub quantize_step: u16,
    pub max_samples: usize,
}

impl ResampleConfig {
    pub fn new(channel: u8, controller: u8, depth: CcBitDepth, tick_step: i64) -> Self {
        Self {
            channel,
            controller,
            depth,
            tick_step,
            quantize_step: 1,
            max_samples: DEFAULT_MAX_SAMPLES,
        }
    }

    pub fn validate(&self) -> Result<(), CcSpecError> {
        if self.channel > MAX_CHANNEL {
            return Err(CcSpecError::InvalidChannel(self.channel));
        }
        if self.controller > MAX_CONTROLLER {
            return Err(CcSpecError::InvalidController(self.controller));
        }
        if self.tick_step <= 0 {
            return Err(CcSpecError::InvalidSampleStep(self.tick_step));
        }
        if self.quantize_step == 0 {
            return Err(CcSpecError::InvalidQuantizeStep(self.quantize_step));
        }
        if self.max_samples == 0 {
            return Err(CcSpecError::TooManySamples { count: 1, max: 0 });
        }
        Ok(())
    }
}

pub fn resample_bezier_segment(
    segment: &BezierSegment,
    cfg: &ResampleConfig,
) -> Result<Vec<CcEvent>, CcSpecError> {
    cfg.validate()?;
    segment.validate(0)?;
    let span = segment.t1.saturating_sub(segment.t0);
    let step_count = (span / cfg.tick_step) as usize;
    let has_tail = (span % cfg.tick_step) != 0;
    let estimated = step_count
        .saturating_add(1)
        .saturating_add(usize::from(has_tail));
    if estimated > cfg.max_samples {
        return Err(CcSpecError::TooManySamples {
            count: estimated,
            max: cfg.max_samples,
        });
    }
    let mut out = Vec::with_capacity(estimated);
    let mut tick = segment.t0;
    loop {
        let clamped = segment.eval_clamped_at_tick(tick, cfg.depth)?;
        let quantized = cfg.depth.quantize_step(clamped, cfg.quantize_step)?;
        out.push(CcEvent {
            tick,
            channel: cfg.channel,
            controller: cfg.controller,
            value: quantized,
            depth: cfg.depth,
        });
        if tick >= segment.t1 {
            break;
        }
        match tick.checked_add(cfg.tick_step) {
            Some(next) if next < segment.t1 => tick = next,
            _ => tick = segment.t1,
        }
    }
    Ok(out)
}

pub fn resample_bezier_chain(
    segments: &[BezierSegment],
    cfg: &ResampleConfig,
) -> Result<Vec<CcEvent>, CcSpecError> {
    cfg.validate()?;
    if segments.is_empty() {
        return Err(CcSpecError::EmptyPoints);
    }
    for (idx, seg) in segments.iter().enumerate() {
        seg.validate(idx)?;
        if idx > 0 {
            let prev_end = segments[idx - 1].t1;
            if seg.t0 < prev_end {
                return Err(CcSpecError::InvalidTickOrder {
                    prev: prev_end,
                    next: seg.t0,
                });
            }
        }
    }
    let mut out: Vec<CcEvent> = Vec::new();
    for seg in segments {
        let chunk = resample_bezier_segment(seg, cfg)?;
        for evt in chunk {
            if let Some(last) = out.last_mut() {
                if last.tick == evt.tick {
                    *last = evt;
                    continue;
                }
            }
            if out.len() >= cfg.max_samples {
                return Err(CcSpecError::TooManySamples {
                    count: out.len().saturating_add(1),
                    max: cfg.max_samples,
                });
            }
            out.push(evt);
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThinningMode {
    ConsecutiveDuplicate,
    LinearTolerance,
    RamerDouglasPeucker,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThinningConfig {
    pub mode: ThinningMode,
    pub value_tolerance: f64,
    pub preserve_endpoints: bool,
    pub preserve_extrema: bool,
}

impl ThinningConfig {
    pub fn new(mode: ThinningMode, value_tolerance: f64) -> Self {
        Self {
            mode,
            value_tolerance,
            preserve_endpoints: true,
            preserve_extrema: true,
        }
    }

    pub fn validate(&self) -> Result<(), CcSpecError> {
        if !self.value_tolerance.is_finite() || self.value_tolerance < 0.0 {
            return Err(CcSpecError::InvalidTolerance(self.value_tolerance));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ThinningStats {
    pub input_count: usize,
    pub output_count: usize,
    pub removed_count: usize,
    pub max_abs_error: f64,
    pub by_controller: BTreeMap<u8, usize>,
}

fn linear_interp(t0: i64, v0: f64, t1: i64, v1: f64, t: i64) -> f64 {
    let dt = (t1 as f64) - (t0 as f64);
    if dt.abs() <= f64::EPSILON {
        return v1;
    }
    let alpha = ((t as f64) - (t0 as f64)) / dt;
    v0 + (v1 - v0) * alpha
}

fn collect_extrema_pins(stream: &[CcEvent]) -> BTreeSet<usize> {
    let mut pins = BTreeSet::new();
    if stream.len() < 3 {
        return pins;
    }
    for i in 1..(stream.len() - 1) {
        let prev = stream[i - 1].value;
        let curr = stream[i].value;
        let next = stream[i + 1].value;
        if (curr > prev && curr > next) || (curr < prev && curr < next) {
            pins.insert(i);
        }
    }
    pins
}

fn select_consecutive_duplicate(stream: &[CcEvent], cfg: &ThinningConfig) -> BTreeSet<usize> {
    let mut keep = BTreeSet::new();
    if stream.is_empty() {
        return keep;
    }
    keep.insert(0);
    for i in 1..stream.len() {
        if stream[i].value != stream[i - 1].value {
            keep.insert(i);
        }
    }
    if cfg.preserve_endpoints {
        keep.insert(stream.len() - 1);
    }
    keep
}

fn select_linear_tolerance(stream: &[CcEvent], cfg: &ThinningConfig) -> BTreeSet<usize> {
    let mut keep = BTreeSet::new();
    if stream.len() <= 2 {
        for i in 0..stream.len() {
            keep.insert(i);
        }
        return keep;
    }
    let mut anchor = 0usize;
    keep.insert(anchor);
    let mut candidate = 1usize;
    while candidate < stream.len() {
        let mut exceeded = false;
        let end_evt = stream[candidate];
        let start_evt = stream[anchor];
        for mid in (anchor + 1)..candidate {
            let expected = linear_interp(
                start_evt.tick,
                start_evt.value as f64,
                end_evt.tick,
                end_evt.value as f64,
                stream[mid].tick,
            );
            let err = ((stream[mid].value as f64) - expected).abs();
            if err > cfg.value_tolerance {
                exceeded = true;
                break;
            }
        }
        if exceeded {
            let prev = candidate - 1;
            keep.insert(prev);
            anchor = prev;
        } else {
            candidate += 1;
        }
    }
    if cfg.preserve_endpoints {
        keep.insert(0);
        keep.insert(stream.len() - 1);
    }
    keep
}

fn select_rdp(stream: &[CcEvent], cfg: &ThinningConfig) -> BTreeSet<usize> {
    let mut keep = BTreeSet::new();
    if stream.len() <= 2 {
        for i in 0..stream.len() {
            keep.insert(i);
        }
        return keep;
    }
    keep.insert(0);
    keep.insert(stream.len() - 1);
    let mut stack: Vec<(usize, usize)> = vec![(0, stream.len() - 1)];
    while let Some((lo, hi)) = stack.pop() {
        if hi <= lo + 1 {
            continue;
        }
        let start_evt = stream[lo];
        let end_evt = stream[hi];
        let mut max_err = -1.0_f64;
        let mut split_idx = lo;
        for i in (lo + 1)..hi {
            let expected = linear_interp(
                start_evt.tick,
                start_evt.value as f64,
                end_evt.tick,
                end_evt.value as f64,
                stream[i].tick,
            );
            let err = ((stream[i].value as f64) - expected).abs();
            if err > max_err {
                max_err = err;
                split_idx = i;
            }
        }
        if max_err > cfg.value_tolerance && split_idx > lo && split_idx < hi {
            keep.insert(split_idx);
            stack.push((lo, split_idx));
            stack.push((split_idx, hi));
        }
    }
    if !cfg.preserve_endpoints && stream.len() >= 2 {
        let _ = keep.len();
    }
    keep
}

fn stream_max_error(stream: &[CcEvent], keep: &BTreeSet<usize>) -> f64 {
    let ordered: Vec<usize> = keep.iter().copied().collect();
    if ordered.len() < 2 {
        return 0.0;
    }
    let mut max_err = 0.0_f64;
    for pair in ordered.windows(2) {
        let lo = pair[0];
        let hi = pair[1];
        let a = stream[lo];
        let b = stream[hi];
        for i in (lo + 1)..hi {
            let expected = linear_interp(
                a.tick,
                a.value as f64,
                b.tick,
                b.value as f64,
                stream[i].tick,
            );
            let err = ((stream[i].value as f64) - expected).abs();
            if err > max_err {
                max_err = err;
            }
        }
    }
    max_err
}

pub fn thin_cc_events(
    events: &[CcEvent],
    cfg: &ThinningConfig,
) -> Result<(Vec<CcEvent>, ThinningStats), CcSpecError> {
    cfg.validate()?;
    let mut grouped: BTreeMap<(u8, u8), Vec<CcEvent>> = BTreeMap::new();
    for evt in events {
        evt.validate()?;
        let entry = grouped.entry((evt.channel, evt.controller)).or_default();
        if let Some(prev) = entry.last() {
            if evt.tick < prev.tick {
                return Err(CcSpecError::InvalidTickOrder {
                    prev: prev.tick,
                    next: evt.tick,
                });
            }
        }
        entry.push(*evt);
    }

    let mut out = Vec::new();
    let mut max_abs_error = 0.0_f64;
    let mut by_controller: BTreeMap<u8, usize> = BTreeMap::new();

    for ((_ch, cc), stream) in grouped {
        let mut keep = match cfg.mode {
            ThinningMode::ConsecutiveDuplicate => select_consecutive_duplicate(&stream, cfg),
            ThinningMode::LinearTolerance => select_linear_tolerance(&stream, cfg),
            ThinningMode::RamerDouglasPeucker => select_rdp(&stream, cfg),
        };
        if cfg.preserve_extrema {
            for pin in collect_extrema_pins(&stream) {
                keep.insert(pin);
            }
        }
        let err = stream_max_error(&stream, &keep);
        if err > max_abs_error {
            max_abs_error = err;
        }
        let kept_count = keep.len();
        *by_controller.entry(cc).or_insert(0) += kept_count;
        for idx in keep {
            out.push(stream[idx]);
        }
    }

    out.sort_by_key(|e| (e.tick, e.channel, e.controller));
    let output_count = out.len();
    let input_count = events.len();
    let stats = ThinningStats {
        input_count,
        output_count,
        removed_count: input_count.saturating_sub(output_count),
        max_abs_error,
        by_controller,
    };
    Ok((out, stats))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Split14BitPair {
    pub tick: i64,
    pub channel: u8,
    pub controller_msb: u8,
    pub controller_lsb: u8,
    pub msb: u8,
    pub lsb: u8,
}

pub fn encode_14bit_events(
    events: &[CcEvent],
    controller_msb: u8,
    controller_lsb: u8,
) -> Result<Vec<Split14BitPair>, CcSpecError> {
    if controller_msb > MAX_CONTROLLER {
        return Err(CcSpecError::InvalidController(controller_msb));
    }
    if controller_lsb > MAX_CONTROLLER {
        return Err(CcSpecError::InvalidController(controller_lsb));
    }
    let mut pairs = Vec::with_capacity(events.len());
    for evt in events {
        evt.validate()?;
        let val14 = evt.depth.scale_to(evt.value, CcBitDepth::Bit14);
        let (msb, lsb) = split_14bit(val14);
        pairs.push(Split14BitPair {
            tick: evt.tick,
            channel: evt.channel,
            controller_msb,
            controller_lsb,
            msb,
            lsb,
        });
    }
    Ok(pairs)
}

pub fn decode_14bit_events(pairs: &[Split14BitPair]) -> Result<Vec<CcEvent>, CcSpecError> {
    let mut events = Vec::with_capacity(pairs.len());
    for pair in pairs {
        if pair.channel > MAX_CHANNEL {
            return Err(CcSpecError::InvalidChannel(pair.channel));
        }
        if pair.controller_msb > MAX_CONTROLLER {
            return Err(CcSpecError::InvalidController(pair.controller_msb));
        }
        if pair.controller_lsb > MAX_CONTROLLER {
            return Err(CcSpecError::InvalidController(pair.controller_lsb));
        }
        let value = combine_14bit(pair.msb, pair.lsb)?;
        events.push(CcEvent {
            tick: pair.tick,
            channel: pair.channel,
            controller: pair.controller_msb,
            value,
            depth: CcBitDepth::Bit14,
        });
    }
    Ok(events)
}

pub fn apply_step_clamp_batch(
    events: &[CcEvent],
    target_depth: CcBitDepth,
    quantize_step: u16,
) -> Result<Vec<CcEvent>, CcSpecError> {
    if quantize_step == 0 {
        return Err(CcSpecError::InvalidQuantizeStep(quantize_step));
    }
    let mut out = Vec::with_capacity(events.len());
    for evt in events {
        evt.validate()?;
        let scaled = evt.depth.scale_to(evt.value, target_depth);
        let quantized = target_depth.quantize_step(scaled, quantize_step)?;
        out.push(CcEvent {
            tick: evt.tick,
            channel: evt.channel,
            controller: evt.controller,
            value: quantized,
            depth: target_depth,
        });
    }
    Ok(out)
}

pub fn deduplicate_same_tick_last(events: &[CcEvent]) -> Result<Vec<CcEvent>, CcSpecError> {
    let mut map: BTreeMap<(i64, u8, u8), CcEvent> = BTreeMap::new();
    for evt in events {
        evt.validate()?;
        map.insert((evt.tick, evt.channel, evt.controller), *evt);
    }
    Ok(map.into_values().collect())
}

pub fn build_cc_summary(events: &[CcEvent]) -> BTreeMap<(u8, u8), usize> {
    let mut summary = BTreeMap::new();
    for evt in events {
        *summary.entry((evt.channel, evt.controller)).or_insert(0) += 1;
    }
    summary
}

#[cfg(test)]
mod tests;
