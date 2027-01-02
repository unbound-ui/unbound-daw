use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const DEFAULT_PPQ: u32 = 960;
const MAX_PPQ: u32 = 9600;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_DATA: u8 = 127;
const MAX_BREAKPOINTS: usize = 32;
const COMPILED_LUT_POINTS: usize = 64;
const MAX_ACTIVE_NOTES_PER_CHANNEL: usize = 128;

#[derive(Debug, Clone, PartialEq)]
pub enum PressureMapError {
    ChannelOutOfRange { channel: u8 },
    NoteOutOfRange { note: u8 },
    ValueOutOfRange { value: u8 },
    NormalizedOutOfRange { value: f64 },
    InvalidCurveParameter { parameter: f64 },
    InvalidSlewRate { max_step_per_tick: f64 },
    InvalidHysteresis { deadband: f64 },
    InvalidWeight { weight: f64 },
    EmptyActiveSet,
    TooManyNotes { count: usize, limit: usize },
    InvalidBreakpointOrder,
    TooFewBreakpoints { count: usize },
    TooManyBreakpoints { count: usize, limit: usize },
    InvalidEndpointValue,
    InvalidPpq { ppq: u32 },
    TickOverflow { tick: i64 },
}

impl fmt::Display for PressureMapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ChannelOutOfRange { channel } => {
                write!(f, "MIDI 通道号超出有效范围 0..=15：{channel}")
            }
            Self::NoteOutOfRange { note } => {
                write!(f, "MIDI 音符号超出有效范围 0..=127：{note}")
            }
            Self::ValueOutOfRange { value } => {
                write!(f, "MIDI 压力值超出有效范围 0..=127：{value}")
            }
            Self::NormalizedOutOfRange { value } => {
                write!(f, "归一化压力值不在有限区间 [0.0, 1.0] 内：{value}")
            }
            Self::InvalidCurveParameter { parameter } => {
                write!(f, "压力映射曲线参数无效或超出允许范围：{parameter}")
            }
            Self::InvalidSlewRate { max_step_per_tick } => {
                write!(f, "压摆率上限必须为正的有限数值：{max_step_per_tick}")
            }
            Self::InvalidHysteresis { deadband } => {
                write!(f, "迟滞死区必须位于有限区间 [0.0, 0.5] 内：{deadband}")
            }
            Self::InvalidWeight { weight } => {
                write!(f, "音符权重必须位于有限区间 [0.0, 1.0] 内：{weight}")
            }
            Self::EmptyActiveSet => {
                write!(f, "当前通道无激活音符，无法将通道压力展开至复音触后")
            }
            Self::TooManyNotes { count, limit } => {
                write!(f, "当前通道激活音符数 {count} 超出上限 {limit}")
            }
            Self::InvalidBreakpointOrder => {
                write!(f, "分段线性曲线断点的横坐标必须严格递增")
            }
            Self::TooFewBreakpoints { count } => {
                write!(f, "分段线性曲线至少需要 2 个断点，当前仅 {count} 个")
            }
            Self::TooManyBreakpoints { count, limit } => {
                write!(f, "分段线性曲线断点数 {count} 超出上限 {limit}")
            }
            Self::InvalidEndpointValue => {
                write!(f, "分段线性曲线端点横坐标必须覆盖 0.0 与 1.0")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "PPQ 时间基准无效或超出支持范围 1..=9600：{ppq}")
            }
            Self::TickOverflow { tick } => {
                write!(f, "时间刻换算发生整数溢出：{tick}")
            }
        }
    }
}

impl std::error::Error for PressureMapError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct PolyAftertouchEvent {
    pub tick: u64,
    pub channel: u8,
    pub note: u8,
    pub pressure: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ChannelPressureEvent {
    pub tick: u64,
    pub channel: u8,
    pub pressure: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurveBreakpoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PressureCurveKind {
    Linear,
    Power { gamma: f64 },
    SCurve { steepness: f64 },
    ThresholdRamp { floor: f64, ceiling: f64 },
    PiecewiseLinear { points: Vec<CurveBreakpoint> },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompiledPressureLut {
    samples: [f32; COMPILED_LUT_POINTS],
}

impl CompiledPressureLut {
    pub fn sample_normalized(&self, input: f32) -> f32 {
        let clamped = if input.is_finite() {
            input.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let last = COMPILED_LUT_POINTS - 1;
        let scaled = clamped * (last as f32);
        let base_idx = (scaled as usize).min(last);
        let next_idx = (base_idx + 1).min(last);
        let frac = scaled - (base_idx as f32);
        let a = self.samples[base_idx];
        let b = self.samples[next_idx];
        a + (b - a) * frac
    }

    pub fn samples(&self) -> &[f32; COMPILED_LUT_POINTS] {
        &self.samples
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FoldPolicy {
    Max,
    Mean,
    RootMeanSquare,
    VelocityWeighted,
    MostRecent,
    LowestNote,
    HighestNote,
    SoftMax { beta: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ExpandPolicy {
    BroadcastAll,
    RelativeScale,
    AdditiveDelta,
    VelocityWeightedExpand,
    PitchTilt { pivot_note: u8, slope: f64 },
    TopNoteOnly,
    BottomNoteOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PressureMapConfig {
    pub fold_policy: FoldPolicy,
    pub expand_policy: ExpandPolicy,
    pub fold_curve: PressureCurveKind,
    pub expand_curve: PressureCurveKind,
    pub deadband: f64,
    pub max_step_per_tick: Option<f64>,
    pub release_reset_to_zero: bool,
    pub max_active_notes_per_channel: usize,
    pub ppq: u32,
}

impl Default for PressureMapConfig {
    fn default() -> Self {
        Self {
            fold_policy: FoldPolicy::Max,
            expand_policy: ExpandPolicy::RelativeScale,
            fold_curve: PressureCurveKind::Linear,
            expand_curve: PressureCurveKind::Linear,
            deadband: 0.0,
            max_step_per_tick: None,
            release_reset_to_zero: true,
            max_active_notes_per_channel: MAX_ACTIVE_NOTES_PER_CHANNEL,
            ppq: DEFAULT_PPQ,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NotePressureState {
    pub pressure: f64,
    pub velocity_weight: f64,
    pub sequence: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoundtripReport {
    pub max_abs_error: f64,
    pub mean_abs_error: f64,
    pub samples_evaluated: usize,
}

pub fn validate_channel(channel: u8) -> Result<(), PressureMapError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(PressureMapError::ChannelOutOfRange { channel });
    }
    Ok(())
}

pub fn validate_note(note: u8) -> Result<(), PressureMapError> {
    if note > MAX_MIDI_DATA {
        return Err(PressureMapError::NoteOutOfRange { note });
    }
    Ok(())
}

pub fn validate_value(value: u8) -> Result<(), PressureMapError> {
    if value > MAX_MIDI_DATA {
        return Err(PressureMapError::ValueOutOfRange { value });
    }
    Ok(())
}

pub fn validate_normalized(value: f64) -> Result<f64, PressureMapError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(PressureMapError::NormalizedOutOfRange { value });
    }
    Ok(value)
}

pub fn pressure_7bit_to_norm(value: u8) -> Result<f64, PressureMapError> {
    validate_value(value)?;
    Ok(f64::from(value) / f64::from(MAX_MIDI_DATA))
}

pub fn norm_to_pressure_7bit(value: f64) -> Result<u8, PressureMapError> {
    let valid = validate_normalized(value)?;
    let rounded = (valid * f64::from(MAX_MIDI_DATA)).round();
    let clamped = rounded.clamp(0.0, f64::from(MAX_MIDI_DATA));
    Ok(clamped as u8)
}

pub fn normalize_tick_to_960(raw_tick: i64, source_ppq: u32) -> Result<i64, PressureMapError> {
    if source_ppq == 0 || source_ppq > MAX_PPQ {
        return Err(PressureMapError::InvalidPpq { ppq: source_ppq });
    }
    let numerator = i128::from(raw_tick) * i128::from(DEFAULT_PPQ);
    let denom = i128::from(source_ppq);
    let rounded = if numerator >= 0 {
        (numerator + denom / 2) / denom
    } else {
        (numerator - denom / 2) / denom
    };
    i64::try_from(rounded).map_err(|_| PressureMapError::TickOverflow { tick: raw_tick })
}

pub fn validate_curve(curve: &PressureCurveKind) -> Result<(), PressureMapError> {
    match curve {
        PressureCurveKind::Linear => Ok(()),
        PressureCurveKind::Power { gamma } => {
            if !gamma.is_finite() || !(0.1..=8.0).contains(gamma) {
                return Err(PressureMapError::InvalidCurveParameter { parameter: *gamma });
            }
            Ok(())
        }
        PressureCurveKind::SCurve { steepness } => {
            if !steepness.is_finite() || !(0.0..=12.0).contains(steepness) {
                return Err(PressureMapError::InvalidCurveParameter {
                    parameter: *steepness,
                });
            }
            Ok(())
        }
        PressureCurveKind::ThresholdRamp { floor, ceiling } => {
            if !floor.is_finite()
                || !ceiling.is_finite()
                || *floor < 0.0
                || *ceiling > 1.0
                || *floor >= *ceiling
            {
                return Err(PressureMapError::InvalidCurveParameter {
                    parameter: *ceiling - *floor,
                });
            }
            Ok(())
        }
        PressureCurveKind::PiecewiseLinear { points } => {
            if points.len() < 2 {
                return Err(PressureMapError::TooFewBreakpoints {
                    count: points.len(),
                });
            }
            if points.len() > MAX_BREAKPOINTS {
                return Err(PressureMapError::TooManyBreakpoints {
                    count: points.len(),
                    limit: MAX_BREAKPOINTS,
                });
            }
            let first = points[0];
            let last = points[points.len() - 1];
            if (first.x - 0.0).abs() > 1e-9 || (last.x - 1.0).abs() > 1e-9 {
                return Err(PressureMapError::InvalidEndpointValue);
            }
            let mut prev_x = -1.0;
            for pt in points {
                validate_normalized(pt.x)?;
                validate_normalized(pt.y)?;
                if pt.x <= prev_x {
                    return Err(PressureMapError::InvalidBreakpointOrder);
                }
                prev_x = pt.x;
            }
            Ok(())
        }
    }
}

pub fn validate_config(config: &PressureMapConfig) -> Result<(), PressureMapError> {
    validate_curve(&config.fold_curve)?;
    validate_curve(&config.expand_curve)?;
    if !config.deadband.is_finite() || !(0.0..=0.5).contains(&config.deadband) {
        return Err(PressureMapError::InvalidHysteresis {
            deadband: config.deadband,
        });
    }
    if let Some(step) = config.max_step_per_tick
        && (!step.is_finite() || step <= 0.0)
    {
        return Err(PressureMapError::InvalidSlewRate {
            max_step_per_tick: step,
        });
    }
    if config.ppq == 0 || config.ppq > MAX_PPQ {
        return Err(PressureMapError::InvalidPpq { ppq: config.ppq });
    }
    if config.max_active_notes_per_channel == 0
        || config.max_active_notes_per_channel > MAX_ACTIVE_NOTES_PER_CHANNEL
    {
        return Err(PressureMapError::TooManyNotes {
            count: config.max_active_notes_per_channel,
            limit: MAX_ACTIVE_NOTES_PER_CHANNEL,
        });
    }
    if let FoldPolicy::SoftMax { beta } = config.fold_policy
        && (!beta.is_finite() || !(0.5..=64.0).contains(&beta))
    {
        return Err(PressureMapError::InvalidCurveParameter { parameter: beta });
    }
    if let ExpandPolicy::PitchTilt { pivot_note, slope } = config.expand_policy {
        validate_note(pivot_note)?;
        if !slope.is_finite() || !(-1.0..=1.0).contains(&slope) {
            return Err(PressureMapError::InvalidCurveParameter { parameter: slope });
        }
    }
    Ok(())
}

fn logistic(x: f64) -> f64 {
    1.0 / (1.0 + (-x).exp())
}

pub fn evaluate_curve(curve: &PressureCurveKind, input: f64) -> Result<f64, PressureMapError> {
    validate_curve(curve)?;
    let x = validate_normalized(input)?;
    let out = match curve {
        PressureCurveKind::Linear => x,
        PressureCurveKind::Power { gamma } => x.powf(*gamma),
        PressureCurveKind::SCurve { steepness } => {
            if *steepness <= 1e-6 {
                x
            } else {
                let lo = logistic(-0.5 * *steepness);
                let hi = logistic(0.5 * *steepness);
                let raw = logistic((x - 0.5) * *steepness);
                (raw - lo) / (hi - lo)
            }
        }
        PressureCurveKind::ThresholdRamp { floor, ceiling } => {
            if x <= *floor {
                0.0
            } else if x >= *ceiling {
                1.0
            } else {
                (x - *floor) / (*ceiling - *floor)
            }
        }
        PressureCurveKind::PiecewiseLinear { points } => {
            let mut result = points[points.len() - 1].y;
            for window in points.windows(2) {
                let a = window[0];
                let b = window[1];
                if x >= a.x && x <= b.x {
                    let span = b.x - a.x;
                    let t = if span > 0.0 { (x - a.x) / span } else { 0.0 };
                    result = a.y + (b.y - a.y) * t;
                    break;
                }
            }
            result
        }
    };
    Ok(out.clamp(0.0, 1.0))
}

pub fn invert_curve(curve: &PressureCurveKind, target: f64) -> Result<f64, PressureMapError> {
    validate_curve(curve)?;
    let y = validate_normalized(target)?;
    let out = match curve {
        PressureCurveKind::Linear => y,
        PressureCurveKind::Power { gamma } => y.powf(1.0 / *gamma),
        PressureCurveKind::ThresholdRamp { floor, ceiling } => *floor + y * (*ceiling - *floor),
        PressureCurveKind::SCurve { .. } | PressureCurveKind::PiecewiseLinear { .. } => {
            let mut lo = 0.0_f64;
            let mut hi = 1.0_f64;
            for _ in 0..48 {
                let mid = 0.5 * (lo + hi);
                let val = evaluate_curve(curve, mid)?;
                if val < y {
                    lo = mid;
                } else {
                    hi = mid;
                }
            }
            0.5 * (lo + hi)
        }
    };
    Ok(out.clamp(0.0, 1.0))
}

pub fn compile_curve_lut(
    curve: &PressureCurveKind,
) -> Result<CompiledPressureLut, PressureMapError> {
    validate_curve(curve)?;
    let mut samples = [0.0_f32; COMPILED_LUT_POINTS];
    let denom = (COMPILED_LUT_POINTS - 1) as f64;
    for (idx, slot) in samples.iter_mut().enumerate() {
        let x = (idx as f64) / denom;
        *slot = evaluate_curve(curve, x)? as f32;
    }
    Ok(CompiledPressureLut { samples })
}

#[derive(Debug, Clone)]
pub struct BidirectionalPressureMapper {
    config: PressureMapConfig,
    channels: BTreeMap<u8, BTreeMap<u8, NotePressureState>>,
    last_channel_pressure: BTreeMap<u8, f64>,
    last_updated_note: BTreeMap<u8, u8>,
    last_tick: BTreeMap<u8, u64>,
    sequence_counter: u64,
}

impl BidirectionalPressureMapper {
    pub fn new(config: PressureMapConfig) -> Result<Self, PressureMapError> {
        validate_config(&config)?;
        Ok(Self {
            config,
            channels: BTreeMap::new(),
            last_channel_pressure: BTreeMap::new(),
            last_updated_note: BTreeMap::new(),
            last_tick: BTreeMap::new(),
            sequence_counter: 0,
        })
    }

    pub fn config(&self) -> &PressureMapConfig {
        &self.config
    }

    pub fn active_notes(&self, channel: u8) -> BTreeSet<u8> {
        let mut set = BTreeSet::new();
        if let Some(map) = self.channels.get(&channel) {
            for note in map.keys() {
                set.insert(*note);
            }
        }
        set
    }

    pub fn clear_channel(&mut self, channel: u8) {
        self.channels.remove(&channel);
        self.last_channel_pressure.remove(&channel);
        self.last_updated_note.remove(&channel);
        self.last_tick.remove(&channel);
    }

    pub fn note_on(
        &mut self,
        channel: u8,
        note: u8,
        velocity: u8,
        tick: u64,
    ) -> Result<(), PressureMapError> {
        validate_channel(channel)?;
        validate_note(note)?;
        let weight = pressure_7bit_to_norm(velocity)?;
        if !weight.is_finite() || !(0.0..=1.0).contains(&weight) {
            return Err(PressureMapError::InvalidWeight { weight });
        }
        let limit = self.config.max_active_notes_per_channel;
        let map = self.channels.entry(channel).or_default();
        if !map.contains_key(&note) && map.len() >= limit {
            return Err(PressureMapError::TooManyNotes {
                count: map.len() + 1,
                limit,
            });
        }
        self.sequence_counter = self.sequence_counter.saturating_add(1);
        let seq = self.sequence_counter;
        map.insert(
            note,
            NotePressureState {
                pressure: 0.0,
                velocity_weight: weight.max(0.01),
                sequence: seq,
            },
        );
        self.last_updated_note.insert(channel, note);
        self.last_tick.insert(channel, tick);
        Ok(())
    }

    pub fn note_off(
        &mut self,
        channel: u8,
        note: u8,
        tick: u64,
    ) -> Result<Option<ChannelPressureEvent>, PressureMapError> {
        validate_channel(channel)?;
        validate_note(note)?;
        if let Some(map) = self.channels.get_mut(&channel) {
            map.remove(&note);
            if map.is_empty() {
                self.channels.remove(&channel);
                self.last_updated_note.remove(&channel);
                if self.config.release_reset_to_zero {
                    self.last_channel_pressure.insert(channel, 0.0);
                    self.last_tick.insert(channel, tick);
                    return Ok(Some(ChannelPressureEvent {
                        tick,
                        channel,
                        pressure: 0,
                    }));
                }
                return Ok(None);
            }
        } else {
            return Ok(None);
        }
        let folded = self.compute_folded_pressure(channel)?;
        let curved = evaluate_curve(&self.config.fold_curve, folded)?;
        Ok(self.apply_output_filters(channel, tick, curved))
    }

    pub fn fold_poly_event(
        &mut self,
        event: PolyAftertouchEvent,
    ) -> Result<Option<ChannelPressureEvent>, PressureMapError> {
        validate_channel(event.channel)?;
        validate_note(event.note)?;
        let norm = pressure_7bit_to_norm(event.pressure)?;
        let limit = self.config.max_active_notes_per_channel;
        let map = self.channels.entry(event.channel).or_default();
        if !map.contains_key(&event.note) && map.len() >= limit {
            return Err(PressureMapError::TooManyNotes {
                count: map.len() + 1,
                limit,
            });
        }
        self.sequence_counter = self.sequence_counter.saturating_add(1);
        let seq = self.sequence_counter;
        let prev_weight = match map.get(&event.note) {
            Some(existing) => existing.velocity_weight,
            None => 1.0,
        };
        map.insert(
            event.note,
            NotePressureState {
                pressure: norm,
                velocity_weight: prev_weight,
                sequence: seq,
            },
        );
        self.last_updated_note.insert(event.channel, event.note);
        let raw_folded = self.compute_folded_pressure(event.channel)?;
        let curved = evaluate_curve(&self.config.fold_curve, raw_folded)?;
        Ok(self.apply_output_filters(event.channel, event.tick, curved))
    }

    pub fn fold_batch(
        &mut self,
        events: &[PolyAftertouchEvent],
    ) -> Result<Vec<ChannelPressureEvent>, PressureMapError> {
        let mut out = Vec::new();
        for ev in events {
            if let Some(cp) = self.fold_poly_event(*ev)? {
                out.push(cp);
            }
        }
        Ok(out)
    }

    pub fn expand_channel_event(
        &mut self,
        event: ChannelPressureEvent,
    ) -> Result<Vec<PolyAftertouchEvent>, PressureMapError> {
        validate_channel(event.channel)?;
        let norm = pressure_7bit_to_norm(event.pressure)?;
        let curved = evaluate_curve(&self.config.expand_curve, norm)?;
        let prev_cp = match self.last_channel_pressure.get(&event.channel) {
            Some(v) => *v,
            None => 0.0,
        };
        let delta = curved - prev_cp;
        self.last_channel_pressure.insert(event.channel, curved);
        self.last_tick.insert(event.channel, event.tick);

        let Some(map) = self.channels.get_mut(&event.channel) else {
            return Err(PressureMapError::EmptyActiveSet);
        };
        if map.is_empty() {
            return Err(PressureMapError::EmptyActiveSet);
        }

        let note_count = map.len() as f64;
        let mut max_existing = 0.0_f64;
        let mut total_weight = 0.0_f64;
        let mut min_note = MAX_MIDI_DATA;
        let mut max_note = 0_u8;
        for (note, st) in map.iter() {
            if st.pressure > max_existing {
                max_existing = st.pressure;
            }
            total_weight += st.velocity_weight;
            if *note < min_note {
                min_note = *note;
            }
            if *note > max_note {
                max_note = *note;
            }
        }

        let mut out = Vec::with_capacity(map.len());
        for (note, st) in map.iter_mut() {
            let target = match self.config.expand_policy {
                ExpandPolicy::BroadcastAll => curved,
                ExpandPolicy::RelativeScale => {
                    if max_existing > 1e-9 {
                        (st.pressure / max_existing) * curved
                    } else {
                        curved
                    }
                }
                ExpandPolicy::AdditiveDelta => st.pressure + delta,
                ExpandPolicy::VelocityWeightedExpand => {
                    if total_weight > 1e-9 {
                        let ratio = st.velocity_weight / (total_weight / note_count);
                        curved * ratio
                    } else {
                        curved
                    }
                }
                ExpandPolicy::PitchTilt { pivot_note, slope } => {
                    let offset = (f64::from(*note) - f64::from(pivot_note)) / 64.0;
                    let gain = (1.0 + slope * offset).clamp(0.0, 2.0);
                    curved * gain
                }
                ExpandPolicy::TopNoteOnly => {
                    if *note == max_note {
                        curved
                    } else {
                        st.pressure
                    }
                }
                ExpandPolicy::BottomNoteOnly => {
                    if *note == min_note {
                        curved
                    } else {
                        st.pressure
                    }
                }
            };
            let clamped = target.clamp(0.0, 1.0);
            st.pressure = clamped;
            out.push(PolyAftertouchEvent {
                tick: event.tick,
                channel: event.channel,
                note: *note,
                pressure: norm_to_pressure_7bit(clamped)?,
            });
        }
        Ok(out)
    }

    pub fn expand_batch(
        &mut self,
        events: &[ChannelPressureEvent],
    ) -> Result<Vec<PolyAftertouchEvent>, PressureMapError> {
        let mut out = Vec::new();
        for ev in events {
            let expanded = self.expand_channel_event(*ev)?;
            out.extend(expanded);
        }
        Ok(out)
    }

    fn compute_folded_pressure(&self, channel: u8) -> Result<f64, PressureMapError> {
        let Some(map) = self.channels.get(&channel) else {
            return Ok(0.0);
        };
        if map.is_empty() {
            return Ok(0.0);
        }
        let val = match self.config.fold_policy {
            FoldPolicy::Max => {
                let mut m = 0.0_f64;
                for st in map.values() {
                    if st.pressure > m {
                        m = st.pressure;
                    }
                }
                m
            }
            FoldPolicy::Mean => {
                let mut sum = 0.0_f64;
                for st in map.values() {
                    sum += st.pressure;
                }
                sum / (map.len() as f64)
            }
            FoldPolicy::RootMeanSquare => {
                let mut sum_sq = 0.0_f64;
                for st in map.values() {
                    sum_sq += st.pressure * st.pressure;
                }
                (sum_sq / (map.len() as f64)).sqrt()
            }
            FoldPolicy::VelocityWeighted => {
                let mut num = 0.0_f64;
                let mut den = 0.0_f64;
                for st in map.values() {
                    num += st.pressure * st.velocity_weight;
                    den += st.velocity_weight;
                }
                if den > 1e-9 { num / den } else { 0.0 }
            }
            FoldPolicy::MostRecent => {
                let mut best_seq = 0_u64;
                let mut best_p = 0.0_f64;
                for st in map.values() {
                    if st.sequence >= best_seq {
                        best_seq = st.sequence;
                        best_p = st.pressure;
                    }
                }
                best_p
            }
            FoldPolicy::LowestNote => {
                if let Some((_, st)) = map.iter().next() {
                    st.pressure
                } else {
                    0.0
                }
            }
            FoldPolicy::HighestNote => {
                if let Some((_, st)) = map.iter().next_back() {
                    st.pressure
                } else {
                    0.0
                }
            }
            FoldPolicy::SoftMax { beta } => {
                let mut m = 0.0_f64;
                for st in map.values() {
                    if st.pressure > m {
                        m = st.pressure;
                    }
                }
                let mut num = 0.0_f64;
                let mut den = 0.0_f64;
                for st in map.values() {
                    let w = (beta * (st.pressure - m)).exp();
                    num += w * st.pressure;
                    den += w;
                }
                if den > 1e-9 { num / den } else { 0.0 }
            }
        };
        Ok(val.clamp(0.0, 1.0))
    }

    fn apply_output_filters(
        &mut self,
        channel: u8,
        tick: u64,
        candidate: f64,
    ) -> Option<ChannelPressureEvent> {
        let prev_val = match self.last_channel_pressure.get(&channel) {
            Some(v) => *v,
            None => -1.0,
        };
        let prev_tick = match self.last_tick.get(&channel) {
            Some(t) => *t,
            None => tick,
        };
        let mut filtered = candidate.clamp(0.0, 1.0);
        if prev_val >= 0.0
            && let Some(max_step) = self.config.max_step_per_tick
        {
            let dt = tick.saturating_sub(prev_tick).max(1) as f64;
            let allowed = max_step * dt;
            let diff = filtered - prev_val;
            if diff > allowed {
                filtered = prev_val + allowed;
            } else if diff < -allowed {
                filtered = prev_val - allowed;
            }
        }
        if prev_val >= 0.0 && (filtered - prev_val).abs() < self.config.deadband {
            return None;
        }
        let Ok(byte_val) = norm_to_pressure_7bit(filtered) else {
            return None;
        };
        self.last_channel_pressure.insert(channel, filtered);
        self.last_tick.insert(channel, tick);
        Some(ChannelPressureEvent {
            tick,
            channel,
            pressure: byte_val,
        })
    }
}

pub fn measure_roundtrip_error(
    poly_events: &[PolyAftertouchEvent],
    config: PressureMapConfig,
) -> Result<RoundtripReport, PressureMapError> {
    let mut folder = BidirectionalPressureMapper::new(config.clone())?;
    let mut expander = BidirectionalPressureMapper::new(config)?;
    let mut max_err = 0.0_f64;
    let mut sum_err = 0.0_f64;
    let mut count = 0_usize;

    for ev in poly_events {
        expander.note_on(ev.channel, ev.note, 100, ev.tick)?;
        if let Some(cp) = folder.fold_poly_event(*ev)? {
            let expanded = expander.expand_channel_event(cp)?;
            for pe in expanded {
                if pe.note == ev.note {
                    let a = pressure_7bit_to_norm(ev.pressure)?;
                    let b = pressure_7bit_to_norm(pe.pressure)?;
                    let err = (a - b).abs();
                    if err > max_err {
                        max_err = err;
                    }
                    sum_err += err;
                    count += 1;
                }
            }
        }
    }

    let mean_err = if count > 0 {
        sum_err / (count as f64)
    } else {
        0.0
    };
    Ok(RoundtripReport {
        max_abs_error: max_err,
        mean_abs_error: mean_err,
        samples_evaluated: count,
    })
}

#[cfg(test)]
mod tests;
