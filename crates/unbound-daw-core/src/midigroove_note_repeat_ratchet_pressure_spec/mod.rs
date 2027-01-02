use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_MIN_PPQ: u32 = 24;
const DEFAULT_MAX_PPQ: u32 = 9600;
const DEFAULT_MAX_CHANNEL: u8 = 15;
const DEFAULT_MAX_MIDI_DATA: u8 = 127;
const DEFAULT_MAX_SUBDIVISIONS: u8 = 32;
const DEFAULT_MIN_GATE_RATIO: f64 = 0.05;
const DEFAULT_MAX_GATE_RATIO: f64 = 1.0;
const DEFAULT_MIN_SWING_RATIO: f64 = 0.50;
const DEFAULT_MAX_SWING_RATIO: f64 = 0.75;
const DEFAULT_MIN_DECAY_FACTOR: f64 = 0.1;
const DEFAULT_MAX_DECAY_FACTOR: f64 = 1.5;
const DEFAULT_MIN_BPM: f64 = 20.0;
const DEFAULT_MAX_BPM: f64 = 400.0;

#[derive(Debug, Clone, PartialEq)]
pub enum NoteRepeatRatchetError {
    InvalidChannel(u8),
    InvalidNote(u8),
    InvalidVelocity(u8),
    InvalidPressure(u8),
    InvalidPpq(u32),
    InvalidBpm(f64),
    InvalidTickRange { start: u64, end: u64 },
    InvalidGateRatio(f64),
    InvalidGateBounds { min: f64, max: f64 },
    InvalidSubdivision(u8),
    InvalidSwingRatio(f64),
    InvalidDecayFactor(f64),
    InvalidAccentBoost(f64),
    InvalidPressureBounds { floor: u8, ceiling: u8 },
    InvalidVelocityScale(f64),
    InvalidGateScale(f64),
    InvalidExtraRatchet(u8),
    EmptyPressureCurve,
    InvalidCurveOrder,
    InvalidMaxEvents(usize),
    InvalidProfileName,
    DuplicateProfileName(String),
    ProfileNotFound(String),
    InvalidDurationTicks(u64),
    InvalidSampleOrder,
}

impl fmt::Display for NoteRepeatRatchetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => write!(f, "MIDI 通道超出范围（0..=15）：{ch}"),
            Self::InvalidNote(note) => write!(f, "MIDI 音高超出范围（0..=127）：{note}"),
            Self::InvalidVelocity(vel) => write!(f, "MIDI 力度超出有效范围（1..=127）：{vel}"),
            Self::InvalidPressure(p) => write!(f, "触后压力值超出范围（0..=127）：{p}"),
            Self::InvalidPpq(ppq) => {
                write!(
                    f,
                    "每四分音符 tick 数（PPQ）超出范围（{DEFAULT_MIN_PPQ}..={DEFAULT_MAX_PPQ}）：{ppq}"
                )
            }
            Self::InvalidBpm(bpm) => {
                write!(
                    f,
                    "速度 BPM 超出有效范围（{DEFAULT_MIN_BPM}..={DEFAULT_MAX_BPM}）：{bpm}"
                )
            }
            Self::InvalidTickRange { start, end } => {
                write!(
                    f,
                    "时间窗口无效：起始 tick（{start}）必须小于结束 tick（{end}）"
                )
            }
            Self::InvalidGateRatio(ratio) => {
                write!(f, "门限占比超出有效范围（0.0 < ratio <= 1.0）：{ratio}")
            }
            Self::InvalidGateBounds { min, max } => {
                write!(
                    f,
                    "门限上下界无效：下界 {min} 大于上界 {max} 或超出合法范围"
                )
            }
            Self::InvalidSubdivision(sub) => {
                write!(
                    f,
                    "棘轮细分次数超出范围（1..={DEFAULT_MAX_SUBDIVISIONS}）：{sub}"
                )
            }
            Self::InvalidSwingRatio(swing) => {
                write!(
                    f,
                    "摇摆比例超出范围（{DEFAULT_MIN_SWING_RATIO}..={DEFAULT_MAX_SWING_RATIO}）：{swing}"
                )
            }
            Self::InvalidDecayFactor(decay) => {
                write!(
                    f,
                    "力度衰减系数超出范围（{DEFAULT_MIN_DECAY_FACTOR}..={DEFAULT_MAX_DECAY_FACTOR}）：{decay}"
                )
            }
            Self::InvalidAccentBoost(boost) => {
                write!(f, "重音增益系数无效（需在 1.0..=2.0 之间且有限）：{boost}")
            }
            Self::InvalidPressureBounds { floor, ceiling } => {
                write!(
                    f,
                    "触后阈值范围无效：下限 {floor} 必须小于上限 {ceiling} 且不超过 127"
                )
            }
            Self::InvalidVelocityScale(scale) => {
                write!(f, "力度缩放因子超出范围（0.0..=2.0）：{scale}")
            }
            Self::InvalidGateScale(scale) => {
                write!(f, "门限缩放因子超出范围（0.1..=1.5）：{scale}")
            }
            Self::InvalidExtraRatchet(extra) => {
                write!(f, "附加棘轮次数超出上限（0..=8）：{extra}")
            }
            Self::EmptyPressureCurve => write!(f, "触后映射曲线至少需要一个控制点"),
            Self::InvalidCurveOrder => write!(f, "触后映射曲线控制点必须按压力值严格递增排列"),
            Self::InvalidMaxEvents(max) => write!(f, "最大事件数量限制必须大于 0：{max}"),
            Self::InvalidProfileName => write!(f, "预设名称不能为空或仅包含空白字符"),
            Self::DuplicateProfileName(name) => write!(f, "预设名称已存在：{name}"),
            Self::ProfileNotFound(name) => write!(f, "未找到指定的预设：{name}"),
            Self::InvalidDurationTicks(ticks) => write!(f, "计算得到的音符时长 tick 无效：{ticks}"),
            Self::InvalidSampleOrder => write!(f, "触后采样序列必须按 tick 非递减排列"),
        }
    }
}

impl Error for NoteRepeatRatchetError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoteRepeatDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    TripletEighth,
    TripletSixteenth,
    TripletThirtySecond,
    Custom(u8),
}

impl NoteRepeatDivision {
    pub fn pulses_per_repeat(self, ppq: u32) -> Result<u64, NoteRepeatRatchetError> {
        if !(DEFAULT_MIN_PPQ..=DEFAULT_MAX_PPQ).contains(&ppq) {
            return Err(NoteRepeatRatchetError::InvalidPpq(ppq));
        }
        let base = u64::from(ppq);
        let ticks = match self {
            Self::Whole => base.saturating_mul(4),
            Self::Half => base.saturating_mul(2),
            Self::Quarter => base,
            Self::Eighth => (base / 2).max(1),
            Self::Sixteenth => (base / 4).max(1),
            Self::ThirtySecond => (base / 8).max(1),
            Self::TripletEighth => (base / 3).max(1),
            Self::TripletSixteenth => (base / 6).max(1),
            Self::TripletThirtySecond => (base / 12).max(1),
            Self::Custom(sub) => {
                if sub == 0 || sub > DEFAULT_MAX_SUBDIVISIONS {
                    return Err(NoteRepeatRatchetError::InvalidSubdivision(sub));
                }
                (base.saturating_mul(4) / u64::from(sub)).max(1)
            }
        };
        Ok(ticks)
    }

    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::TripletEighth | Self::TripletSixteenth | Self::TripletThirtySecond
        )
    }

    pub fn subdivisions_per_bar(self) -> u8 {
        match self {
            Self::Whole => 1,
            Self::Half => 2,
            Self::Quarter => 4,
            Self::Eighth => 8,
            Self::Sixteenth => 16,
            Self::ThirtySecond => 32,
            Self::TripletEighth => 12,
            Self::TripletSixteenth => 24,
            Self::TripletThirtySecond => 48,
            Self::Custom(sub) => sub,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PressureSource {
    ChannelAftertouch,
    PolyAftertouch,
    ModWheelCc1,
    ExpressionCc11,
    CombinedMax,
}

impl PressureSource {
    pub fn resolve(self, channel_at: u8, poly_at: u8, cc1: u8, cc11: u8) -> u8 {
        match self {
            Self::ChannelAftertouch => channel_at.min(DEFAULT_MAX_MIDI_DATA),
            Self::PolyAftertouch => poly_at.min(DEFAULT_MAX_MIDI_DATA),
            Self::ModWheelCc1 => cc1.min(DEFAULT_MAX_MIDI_DATA),
            Self::ExpressionCc11 => cc11.min(DEFAULT_MAX_MIDI_DATA),
            Self::CombinedMax => channel_at
                .max(poly_at)
                .max(cc1)
                .max(cc11)
                .min(DEFAULT_MAX_MIDI_DATA),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityCurveKind {
    Linear,
    Soft,
    Hard,
    Logarithmic,
    Exponential,
    Fixed(u8),
}

impl VelocityCurveKind {
    pub fn apply(self, normalized: f64) -> f64 {
        let clamped = normalized.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Soft => clamped.sqrt(),
            Self::Hard => clamped * clamped,
            Self::Logarithmic => (1.0 + 9.0 * clamped).log10(),
            Self::Exponential => (clamped.powf(2.4)).clamp(0.0, 1.0),
            Self::Fixed(v) => (f64::from(v.min(DEFAULT_MAX_MIDI_DATA)) / 127.0).clamp(0.0, 1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressureBreakpoint {
    pub pressure: u8,
    pub velocity_scale: f64,
    pub gate_scale: f64,
    pub extra_ratchet: u8,
}

impl PressureBreakpoint {
    pub fn new(
        pressure: u8,
        velocity_scale: f64,
        gate_scale: f64,
        extra_ratchet: u8,
    ) -> Result<Self, NoteRepeatRatchetError> {
        let bp = Self {
            pressure,
            velocity_scale,
            gate_scale,
            extra_ratchet,
        };
        bp.validate()?;
        Ok(bp)
    }

    pub fn validate(&self) -> Result<(), NoteRepeatRatchetError> {
        if self.pressure > DEFAULT_MAX_MIDI_DATA {
            return Err(NoteRepeatRatchetError::InvalidPressure(self.pressure));
        }
        if !self.velocity_scale.is_finite() || !(0.0..=2.0).contains(&self.velocity_scale) {
            return Err(NoteRepeatRatchetError::InvalidVelocityScale(
                self.velocity_scale,
            ));
        }
        if !self.gate_scale.is_finite() || !(0.1..=1.5).contains(&self.gate_scale) {
            return Err(NoteRepeatRatchetError::InvalidGateScale(self.gate_scale));
        }
        if self.extra_ratchet > 8 {
            return Err(NoteRepeatRatchetError::InvalidExtraRatchet(
                self.extra_ratchet,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PressureEvaluation {
    pub velocity_scale: f64,
    pub gate_scale: f64,
    pub extra_ratchet: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PressureCurve {
    breakpoints: Vec<PressureBreakpoint>,
}

impl PressureCurve {
    pub fn new(breakpoints: Vec<PressureBreakpoint>) -> Result<Self, NoteRepeatRatchetError> {
        let curve = Self { breakpoints };
        curve.validate()?;
        Ok(curve)
    }

    pub fn linear_default() -> Self {
        Self {
            breakpoints: vec![
                PressureBreakpoint {
                    pressure: 0,
                    velocity_scale: 0.65,
                    gate_scale: 0.75,
                    extra_ratchet: 0,
                },
                PressureBreakpoint {
                    pressure: 64,
                    velocity_scale: 1.0,
                    gate_scale: 1.0,
                    extra_ratchet: 0,
                },
                PressureBreakpoint {
                    pressure: 127,
                    velocity_scale: 1.35,
                    gate_scale: 1.15,
                    extra_ratchet: 2,
                },
            ],
        }
    }

    pub fn breakpoints(&self) -> &[PressureBreakpoint] {
        &self.breakpoints
    }

    pub fn validate(&self) -> Result<(), NoteRepeatRatchetError> {
        if self.breakpoints.is_empty() {
            return Err(NoteRepeatRatchetError::EmptyPressureCurve);
        }
        let mut prev: Option<u8> = None;
        for bp in &self.breakpoints {
            bp.validate()?;
            if let Some(p) = prev
                && bp.pressure <= p
            {
                return Err(NoteRepeatRatchetError::InvalidCurveOrder);
            }
            prev = Some(bp.pressure);
        }
        Ok(())
    }

    pub fn evaluate(&self, pressure: u8) -> Result<PressureEvaluation, NoteRepeatRatchetError> {
        if pressure > DEFAULT_MAX_MIDI_DATA {
            return Err(NoteRepeatRatchetError::InvalidPressure(pressure));
        }
        self.validate()?;
        let first = match self.breakpoints.first() {
            Some(bp) => bp,
            None => return Err(NoteRepeatRatchetError::EmptyPressureCurve),
        };
        if pressure <= first.pressure {
            return Ok(PressureEvaluation {
                velocity_scale: first.velocity_scale,
                gate_scale: first.gate_scale,
                extra_ratchet: first.extra_ratchet,
            });
        }
        let last = match self.breakpoints.last() {
            Some(bp) => bp,
            None => return Err(NoteRepeatRatchetError::EmptyPressureCurve),
        };
        if pressure >= last.pressure {
            return Ok(PressureEvaluation {
                velocity_scale: last.velocity_scale,
                gate_scale: last.gate_scale,
                extra_ratchet: last.extra_ratchet,
            });
        }
        for pair in self.breakpoints.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if pressure >= left.pressure && pressure <= right.pressure {
                let span = f64::from(right.pressure - left.pressure);
                let ratio = if span <= 0.0 {
                    0.0
                } else {
                    f64::from(pressure - left.pressure) / span
                };
                let velocity_scale =
                    left.velocity_scale + (right.velocity_scale - left.velocity_scale) * ratio;
                let gate_scale = left.gate_scale + (right.gate_scale - left.gate_scale) * ratio;
                let extra_ratchet = if pressure == right.pressure {
                    right.extra_ratchet
                } else {
                    left.extra_ratchet
                };
                return Ok(PressureEvaluation {
                    velocity_scale,
                    gate_scale,
                    extra_ratchet,
                });
            }
        }
        Ok(PressureEvaluation {
            velocity_scale: last.velocity_scale,
            gate_scale: last.gate_scale,
            extra_ratchet: last.extra_ratchet,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RatchetPattern {
    pub subdivisions: u8,
    pub gate_ratio: f64,
    pub swing_ratio: f64,
    pub velocity_decay: f64,
    pub accent_mask: BTreeSet<u8>,
    pub muted_mask: BTreeSet<u8>,
}

impl RatchetPattern {
    pub fn single(gate_ratio: f64) -> Result<Self, NoteRepeatRatchetError> {
        let pattern = Self {
            subdivisions: 1,
            gate_ratio,
            swing_ratio: 0.50,
            velocity_decay: 1.0,
            accent_mask: BTreeSet::new(),
            muted_mask: BTreeSet::new(),
        };
        pattern.validate()?;
        Ok(pattern)
    }

    pub fn validate(&self) -> Result<(), NoteRepeatRatchetError> {
        if self.subdivisions == 0 || self.subdivisions > DEFAULT_MAX_SUBDIVISIONS {
            return Err(NoteRepeatRatchetError::InvalidSubdivision(
                self.subdivisions,
            ));
        }
        if !self.gate_ratio.is_finite()
            || self.gate_ratio <= 0.0
            || self.gate_ratio > DEFAULT_MAX_GATE_RATIO
        {
            return Err(NoteRepeatRatchetError::InvalidGateRatio(self.gate_ratio));
        }
        if !self.swing_ratio.is_finite()
            || !(DEFAULT_MIN_SWING_RATIO..=DEFAULT_MAX_SWING_RATIO).contains(&self.swing_ratio)
        {
            return Err(NoteRepeatRatchetError::InvalidSwingRatio(self.swing_ratio));
        }
        if !self.velocity_decay.is_finite()
            || !(DEFAULT_MIN_DECAY_FACTOR..=DEFAULT_MAX_DECAY_FACTOR).contains(&self.velocity_decay)
        {
            return Err(NoteRepeatRatchetError::InvalidDecayFactor(
                self.velocity_decay,
            ));
        }
        Ok(())
    }

    pub fn is_accented(&self, index: u8) -> bool {
        self.accent_mask.contains(&index)
    }

    pub fn is_muted(&self, index: u8) -> bool {
        self.muted_mask.contains(&index)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NoteRepeatRatchetSpec {
    pub channel: u8,
    pub note: u8,
    pub base_velocity: u8,
    pub division: NoteRepeatDivision,
    pub pressure_source: PressureSource,
    pub velocity_curve: VelocityCurveKind,
    pub pressure_curve: PressureCurve,
    pub pressure_floor: u8,
    pub pressure_ceiling: u8,
    pub gate_ratio: f64,
    pub min_gate_ratio: f64,
    pub max_gate_ratio: f64,
    pub swing_ratio: f64,
    pub accent_boost: f64,
    pub ratchet_pattern: RatchetPattern,
}

impl NoteRepeatRatchetSpec {
    pub fn default_spec(
        channel: u8,
        note: u8,
        base_velocity: u8,
    ) -> Result<Self, NoteRepeatRatchetError> {
        let spec = Self {
            channel,
            note,
            base_velocity,
            division: NoteRepeatDivision::Sixteenth,
            pressure_source: PressureSource::PolyAftertouch,
            velocity_curve: VelocityCurveKind::Linear,
            pressure_curve: PressureCurve::linear_default(),
            pressure_floor: 8,
            pressure_ceiling: 120,
            gate_ratio: 0.72,
            min_gate_ratio: 0.15,
            max_gate_ratio: 0.98,
            swing_ratio: 0.50,
            accent_boost: 1.18,
            ratchet_pattern: RatchetPattern::single(0.75)?,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> Result<(), NoteRepeatRatchetError> {
        if self.channel > DEFAULT_MAX_CHANNEL {
            return Err(NoteRepeatRatchetError::InvalidChannel(self.channel));
        }
        if self.note > DEFAULT_MAX_MIDI_DATA {
            return Err(NoteRepeatRatchetError::InvalidNote(self.note));
        }
        if self.base_velocity == 0 || self.base_velocity > DEFAULT_MAX_MIDI_DATA {
            return Err(NoteRepeatRatchetError::InvalidVelocity(self.base_velocity));
        }
        if self.pressure_ceiling > DEFAULT_MAX_MIDI_DATA
            || self.pressure_floor >= self.pressure_ceiling
        {
            return Err(NoteRepeatRatchetError::InvalidPressureBounds {
                floor: self.pressure_floor,
                ceiling: self.pressure_ceiling,
            });
        }
        if !self.gate_ratio.is_finite()
            || self.gate_ratio <= 0.0
            || self.gate_ratio > DEFAULT_MAX_GATE_RATIO
        {
            return Err(NoteRepeatRatchetError::InvalidGateRatio(self.gate_ratio));
        }
        if !self.min_gate_ratio.is_finite()
            || !self.max_gate_ratio.is_finite()
            || self.min_gate_ratio < DEFAULT_MIN_GATE_RATIO
            || self.max_gate_ratio > DEFAULT_MAX_GATE_RATIO
            || self.min_gate_ratio > self.max_gate_ratio
        {
            return Err(NoteRepeatRatchetError::InvalidGateBounds {
                min: self.min_gate_ratio,
                max: self.max_gate_ratio,
            });
        }
        if !self.swing_ratio.is_finite()
            || !(DEFAULT_MIN_SWING_RATIO..=DEFAULT_MAX_SWING_RATIO).contains(&self.swing_ratio)
        {
            return Err(NoteRepeatRatchetError::InvalidSwingRatio(self.swing_ratio));
        }
        if !self.accent_boost.is_finite() || !(1.0..=2.0).contains(&self.accent_boost) {
            return Err(NoteRepeatRatchetError::InvalidAccentBoost(
                self.accent_boost,
            ));
        }
        if let NoteRepeatDivision::Custom(sub) = self.division
            && (sub == 0 || sub > DEFAULT_MAX_SUBDIVISIONS)
        {
            return Err(NoteRepeatRatchetError::InvalidSubdivision(sub));
        }
        self.pressure_curve.validate()?;
        self.ratchet_pattern.validate()?;
        Ok(())
    }

    pub fn normalize_pressure(&self, raw_pressure: u8) -> Result<u8, NoteRepeatRatchetError> {
        if raw_pressure > DEFAULT_MAX_MIDI_DATA {
            return Err(NoteRepeatRatchetError::InvalidPressure(raw_pressure));
        }
        if raw_pressure <= self.pressure_floor {
            return Ok(0);
        }
        if raw_pressure >= self.pressure_ceiling {
            return Ok(DEFAULT_MAX_MIDI_DATA);
        }
        let span = f64::from(self.pressure_ceiling - self.pressure_floor);
        let scaled = f64::from(raw_pressure - self.pressure_floor) / span * 127.0;
        Ok(scaled.round().clamp(0.0, 127.0) as u8)
    }

    pub fn map_velocity(
        &self,
        raw_pressure: u8,
        ratchet_index: u8,
        accented: bool,
    ) -> Result<u8, NoteRepeatRatchetError> {
        let effective_pressure = self.normalize_pressure(raw_pressure)?;
        let eval = self.pressure_curve.evaluate(effective_pressure)?;
        let base_norm = f64::from(self.base_velocity) / 127.0;
        let curved = self.velocity_curve.apply(base_norm);
        let decay = self
            .ratchet_pattern
            .velocity_decay
            .powi(i32::from(ratchet_index));
        let boost = if accented { self.accent_boost } else { 1.0 };
        let mapped = (curved * 127.0 * eval.velocity_scale * decay * boost)
            .round()
            .clamp(1.0, 127.0) as u8;
        Ok(mapped)
    }

    pub fn map_gate_ratio(&self, raw_pressure: u8) -> Result<f64, NoteRepeatRatchetError> {
        let effective_pressure = self.normalize_pressure(raw_pressure)?;
        let eval = self.pressure_curve.evaluate(effective_pressure)?;
        let combined = self.gate_ratio * self.ratchet_pattern.gate_ratio * eval.gate_scale;
        Ok(combined.clamp(self.min_gate_ratio, self.max_gate_ratio))
    }

    pub fn effective_ratchet_count(&self, raw_pressure: u8) -> Result<u8, NoteRepeatRatchetError> {
        let effective_pressure = self.normalize_pressure(raw_pressure)?;
        let eval = self.pressure_curve.evaluate(effective_pressure)?;
        Ok(self
            .ratchet_pattern
            .subdivisions
            .saturating_add(eval.extra_ratchet)
            .min(DEFAULT_MAX_SUBDIVISIONS))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PressureSample {
    pub tick: u64,
    pub pressure: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlannedNoteEvent {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub end_tick: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub repeat_index: u32,
    pub ratchet_index: u8,
    pub ratchet_count: u8,
    pub applied_pressure: u8,
    pub gate_ratio: f64,
    pub accented: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpecSummary {
    pub event_count: usize,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub avg_velocity: f64,
    pub min_gate_ratio: f64,
    pub max_gate_ratio: f64,
    pub avg_gate_ratio: f64,
    pub accented_count: usize,
    pub ratchet_peak: u8,
    pub span_ticks: u64,
}

pub struct RepeatPlanEngine;

impl RepeatPlanEngine {
    pub fn validate_samples(samples: &[PressureSample]) -> Result<(), NoteRepeatRatchetError> {
        let mut prev_tick: Option<u64> = None;
        for sample in samples {
            if sample.pressure > DEFAULT_MAX_MIDI_DATA {
                return Err(NoteRepeatRatchetError::InvalidPressure(sample.pressure));
            }
            if let Some(t) = prev_tick
                && sample.tick < t
            {
                return Err(NoteRepeatRatchetError::InvalidSampleOrder);
            }
            prev_tick = Some(sample.tick);
        }
        Ok(())
    }

    pub fn pressure_at_tick(samples: &[PressureSample], tick: u64) -> u8 {
        if samples.is_empty() {
            return 0;
        }
        let mut active = samples[0].pressure;
        for sample in samples {
            if sample.tick > tick {
                break;
            }
            active = sample.pressure;
        }
        active
    }

    pub fn ticks_to_millis(ticks: u64, ppq: u32, bpm: f64) -> Result<f64, NoteRepeatRatchetError> {
        if !(DEFAULT_MIN_PPQ..=DEFAULT_MAX_PPQ).contains(&ppq) {
            return Err(NoteRepeatRatchetError::InvalidPpq(ppq));
        }
        if !bpm.is_finite() || !(DEFAULT_MIN_BPM..=DEFAULT_MAX_BPM).contains(&bpm) {
            return Err(NoteRepeatRatchetError::InvalidBpm(bpm));
        }
        let beats = ticks as f64 / f64::from(ppq);
        Ok(beats * (60_000.0 / bpm))
    }

    pub fn plan_window(
        spec: &NoteRepeatRatchetSpec,
        ppq: u32,
        start_tick: u64,
        end_tick: u64,
        samples: &[PressureSample],
        max_events: usize,
    ) -> Result<Vec<PlannedNoteEvent>, NoteRepeatRatchetError> {
        spec.validate()?;
        if start_tick >= end_tick {
            return Err(NoteRepeatRatchetError::InvalidTickRange {
                start: start_tick,
                end: end_tick,
            });
        }
        if max_events == 0 {
            return Err(NoteRepeatRatchetError::InvalidMaxEvents(max_events));
        }
        Self::validate_samples(samples)?;

        let step_ticks = spec.division.pulses_per_repeat(ppq)?;
        let mut events = Vec::new();
        let mut repeat_index: u32 = 0;
        let mut cursor = start_tick;

        while cursor < end_tick && events.len() < max_events {
            let slot_end = cursor.saturating_add(step_ticks).min(end_tick);
            let swing_offset = if repeat_index % 2 == 1 {
                ((spec.swing_ratio - 0.50) * step_ticks as f64 * 2.0).round() as u64
            } else {
                0
            };
            let base_start = cursor.saturating_add(swing_offset);
            if base_start >= slot_end {
                break;
            }
            let slot_span = slot_end - base_start;
            let raw_pressure = Self::pressure_at_tick(samples, base_start);
            let ratchet_count = spec.effective_ratchet_count(raw_pressure)?;
            let gate_ratio = spec.map_gate_ratio(raw_pressure)?;

            for r_idx in 0..ratchet_count {
                if events.len() >= max_events {
                    break;
                }
                if spec.ratchet_pattern.is_muted(r_idx) {
                    continue;
                }
                let r_start = base_start.saturating_add(
                    slot_span.saturating_mul(u64::from(r_idx)) / u64::from(ratchet_count),
                );
                let r_next = base_start.saturating_add(
                    slot_span.saturating_mul(u64::from(r_idx + 1)) / u64::from(ratchet_count),
                );
                if r_next <= r_start {
                    continue;
                }
                let r_span = r_next - r_start;
                let duration_ticks = ((r_span as f64) * gate_ratio).round().max(1.0) as u64;
                let clamped_duration = duration_ticks.min(r_span);
                if clamped_duration == 0 {
                    return Err(NoteRepeatRatchetError::InvalidDurationTicks(
                        clamped_duration,
                    ));
                }
                let accented = spec.ratchet_pattern.is_accented(r_idx)
                    || (r_idx == 0 && repeat_index % 4 == 0);
                let velocity = spec.map_velocity(raw_pressure, r_idx, accented)?;
                events.push(PlannedNoteEvent {
                    start_tick: r_start,
                    duration_ticks: clamped_duration,
                    end_tick: r_start.saturating_add(clamped_duration),
                    channel: spec.channel,
                    note: spec.note,
                    velocity,
                    repeat_index,
                    ratchet_index: r_idx,
                    ratchet_count,
                    applied_pressure: raw_pressure,
                    gate_ratio,
                    accented,
                });
            }

            cursor = cursor.saturating_add(step_ticks);
            repeat_index = repeat_index.saturating_add(1);
        }

        Ok(events)
    }

    pub fn summarize(events: &[PlannedNoteEvent]) -> SpecSummary {
        if events.is_empty() {
            return SpecSummary {
                event_count: 0,
                min_velocity: 0,
                max_velocity: 0,
                avg_velocity: 0.0,
                min_gate_ratio: 0.0,
                max_gate_ratio: 0.0,
                avg_gate_ratio: 0.0,
                accented_count: 0,
                ratchet_peak: 0,
                span_ticks: 0,
            };
        }
        let mut min_vel = u8::MAX;
        let mut max_vel = 0_u8;
        let mut sum_vel = 0_u64;
        let mut min_gate = f64::INFINITY;
        let mut max_gate = f64::NEG_INFINITY;
        let mut sum_gate = 0.0_f64;
        let mut accented_count = 0_usize;
        let mut ratchet_peak = 0_u8;
        let mut earliest = u64::MAX;
        let mut latest = 0_u64;

        for ev in events {
            min_vel = min_vel.min(ev.velocity);
            max_vel = max_vel.max(ev.velocity);
            sum_vel = sum_vel.saturating_add(u64::from(ev.velocity));
            min_gate = min_gate.min(ev.gate_ratio);
            max_gate = max_gate.max(ev.gate_ratio);
            sum_gate += ev.gate_ratio;
            if ev.accented {
                accented_count = accented_count.saturating_add(1);
            }
            ratchet_peak = ratchet_peak.max(ev.ratchet_count);
            earliest = earliest.min(ev.start_tick);
            latest = latest.max(ev.end_tick);
        }

        let count_f = events.len() as f64;
        SpecSummary {
            event_count: events.len(),
            min_velocity: min_vel,
            max_velocity: max_vel,
            avg_velocity: sum_vel as f64 / count_f,
            min_gate_ratio: min_gate,
            max_gate_ratio: max_gate,
            avg_gate_ratio: sum_gate / count_f,
            accented_count,
            ratchet_peak,
            span_ticks: latest.saturating_sub(earliest),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct SpecPresetRegistry {
    presets: BTreeMap<String, NoteRepeatRatchetSpec>,
}

impl SpecPresetRegistry {
    pub fn new() -> Self {
        Self {
            presets: BTreeMap::new(),
        }
    }

    pub fn with_standard_presets() -> Result<Self, NoteRepeatRatchetError> {
        let mut registry = Self::new();

        let mut hihat = NoteRepeatRatchetSpec::default_spec(9, 42, 92)?;
        hihat.division = NoteRepeatDivision::Sixteenth;
        hihat.gate_ratio = 0.58;
        hihat.ratchet_pattern = RatchetPattern {
            subdivisions: 2,
            gate_ratio: 0.72,
            swing_ratio: 0.56,
            velocity_decay: 0.86,
            accent_mask: BTreeSet::from([0]),
            muted_mask: BTreeSet::new(),
        };
        registry.register("hihat_roll", hihat)?;

        let mut snare = NoteRepeatRatchetSpec::default_spec(9, 38, 104)?;
        snare.division = NoteRepeatDivision::Eighth;
        snare.velocity_curve = VelocityCurveKind::Hard;
        snare.ratchet_pattern = RatchetPattern {
            subdivisions: 3,
            gate_ratio: 0.65,
            swing_ratio: 0.50,
            velocity_decay: 0.78,
            accent_mask: BTreeSet::from([0, 2]),
            muted_mask: BTreeSet::new(),
        };
        registry.register("snare_ratchet", snare)?;

        let mut perc = NoteRepeatRatchetSpec::default_spec(9, 60, 86)?;
        perc.division = NoteRepeatDivision::TripletSixteenth;
        perc.velocity_curve = VelocityCurveKind::Soft;
        perc.pressure_source = PressureSource::ChannelAftertouch;
        registry.register("perc_triplet", perc)?;

        let mut pad = NoteRepeatRatchetSpec::default_spec(0, 60, 76)?;
        pad.division = NoteRepeatDivision::Quarter;
        pad.gate_ratio = 0.90;
        pad.pressure_source = PressureSource::ExpressionCc11;
        pad.velocity_curve = VelocityCurveKind::Logarithmic;
        registry.register("pad_pulse", pad)?;

        Ok(registry)
    }

    pub fn register(
        &mut self,
        name: &str,
        spec: NoteRepeatRatchetSpec,
    ) -> Result<(), NoteRepeatRatchetError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(NoteRepeatRatchetError::InvalidProfileName);
        }
        spec.validate()?;
        if self.presets.contains_key(trimmed) {
            return Err(NoteRepeatRatchetError::DuplicateProfileName(
                trimmed.to_string(),
            ));
        }
        self.presets.insert(trimmed.to_string(), spec);
        Ok(())
    }

    pub fn get(&self, name: &str) -> Result<&NoteRepeatRatchetSpec, NoteRepeatRatchetError> {
        let trimmed = name.trim();
        self.presets
            .get(trimmed)
            .ok_or_else(|| NoteRepeatRatchetError::ProfileNotFound(trimmed.to_string()))
    }

    pub fn remove(&mut self, name: &str) -> Result<NoteRepeatRatchetSpec, NoteRepeatRatchetError> {
        let trimmed = name.trim();
        self.presets
            .remove(trimmed)
            .ok_or_else(|| NoteRepeatRatchetError::ProfileNotFound(trimmed.to_string()))
    }

    pub fn list_names(&self) -> Vec<&str> {
        self.presets.keys().map(String::as_str).collect()
    }

    pub fn len(&self) -> usize {
        self.presets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.presets.is_empty()
    }
}

#[cfg(test)]
mod tests;
