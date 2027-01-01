#[cfg(test)]
mod tests;

use std::fmt;

const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 360.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15_360;
const MAX_LEAD_OFFSET_MS: f64 = 2_000.0;
const MAX_LEAD_OFFSET_TICKS: u64 = 61_440;
const MAX_VELOCITY_RATIO: f64 = 2.0;
const MIN_MIDI_VELOCITY: u8 = 1;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_MIDI_PITCH: u8 = 127;
const MIN_ROLL_STROKES: usize = 2;
const MAX_ROLL_STROKES: usize = 64;
const MIN_HAND_VELOCITY_BIAS: f64 = 0.5;
const MAX_HAND_VELOCITY_BIAS: f64 = 1.25;
const MIN_CURVE_SHAPE: f64 = 0.2;
const MAX_CURVE_SHAPE: f64 = 5.0;
const MIN_BUZZ_DECAY: f64 = 0.5;
const MAX_BUZZ_DECAY: f64 = 1.0;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;

#[derive(Clone, Debug, PartialEq)]
pub enum RudimentSpecError {
    InvalidTempoBpm { bpm: f64 },
    InvalidPpq { ppq: u32 },
    InvalidLeadOffset { detail: &'static str },
    InvalidVelocityRatio { detail: &'static str },
    InvalidVelocity { velocity: u8 },
    InvalidNotePitch { pitch: u8 },
    InvalidPan { pan: f64 },
    InvalidHandBias { bias: f64 },
    InvalidStrokeCount { count: usize },
    InvalidDurationTicks { ticks: u64 },
    InvalidCurveShape { shape: f64 },
    InvalidBuzzDecay { decay: f64 },
    InvalidRollSpan { detail: &'static str },
}

impl fmt::Display for RudimentSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempoBpm { bpm } => {
                write!(
                    f,
                    "无效曲速 {bpm}：每分钟节拍数必须为有限数值且位于 20.0 至 360.0 之间"
                )
            }
            Self::InvalidPpq { ppq } => {
                write!(
                    f,
                    "无效脉冲分辨率 {ppq}：每四分音符脉冲数必须位于 24 至 15360 之间"
                )
            }
            Self::InvalidLeadOffset { detail } => {
                write!(f, "无效提前量偏移：{detail}")
            }
            Self::InvalidVelocityRatio { detail } => {
                write!(f, "无效力度比例系数：{detail}")
            }
            Self::InvalidVelocity { velocity } => {
                write!(f, "无效 MIDI 力度值 {velocity}：必须在 1 至 127 之间")
            }
            Self::InvalidNotePitch { pitch } => {
                write!(f, "无效 MIDI 音高编号 {pitch}：必须在 0 至 127 之间")
            }
            Self::InvalidPan { pan } => {
                write!(
                    f,
                    "无效声像位置 {pan}：必须为有限数值且位于 -1.0 至 1.0 之间"
                )
            }
            Self::InvalidHandBias { bias } => {
                write!(
                    f,
                    "无效手部力度偏置 {bias}：必须为有限数值且位于 0.5 至 1.25 之间"
                )
            }
            Self::InvalidStrokeCount { count } => {
                write!(f, "无效击打次数 {count}：滚奏击打次数必须在 2 至 64 之间")
            }
            Self::InvalidDurationTicks { ticks } => {
                write!(f, "无效音符时值 {ticks}：脉冲数必须大于零")
            }
            Self::InvalidCurveShape { shape } => {
                write!(
                    f,
                    "无效渐强曲线指数 {shape}：必须为有限数值且位于 0.2 至 5.0 之间"
                )
            }
            Self::InvalidBuzzDecay { decay } => {
                write!(
                    f,
                    "无效压槌反弹衰减系数 {decay}：必须为有限数值且位于 0.5 至 1.0 之间"
                )
            }
            Self::InvalidRollSpan { detail } => {
                write!(f, "无效滚奏跨度设置：{detail}")
            }
        }
    }
}

impl std::error::Error for RudimentSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Hand {
    Left,
    Right,
}

impl Hand {
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub fn pan_direction(self) -> f64 {
        match self {
            Self::Left => -1.0,
            Self::Right => 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StickingPattern {
    Alternating,
    DoubleStroke,
    GraceLeadAlternating,
    SingleHand,
    Paradiddle,
}

impl StickingPattern {
    pub fn hand_at(self, lead_hand: Hand, stroke_index: usize) -> Hand {
        match self {
            Self::Alternating => {
                if stroke_index % 2 == 0 {
                    lead_hand
                } else {
                    lead_hand.opposite()
                }
            }
            Self::DoubleStroke => {
                if (stroke_index / 2) % 2 == 0 {
                    lead_hand
                } else {
                    lead_hand.opposite()
                }
            }
            Self::GraceLeadAlternating => {
                if stroke_index % 2 == 0 {
                    lead_hand.opposite()
                } else {
                    lead_hand
                }
            }
            Self::SingleHand => lead_hand,
            Self::Paradiddle => match stroke_index % 8 {
                0 | 2 | 3 | 5 => lead_hand,
                _ => lead_hand.opposite(),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StrokeRole {
    FlamGrace,
    DragGrace,
    RuffGrace,
    BuzzBounce,
    DoubleRollStroke,
    GhostNote,
    Primary,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DrumArticulation {
    CenterHit,
    EdgeHit,
    RimShot,
    GhostTap,
    BuzzPress,
    SideStick,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LeadOffsetSpec {
    Milliseconds(f64),
    Ticks(u64),
}

impl LeadOffsetSpec {
    pub fn validate(self) -> Result<(), RudimentSpecError> {
        match self {
            Self::Milliseconds(ms) => {
                if !ms.is_finite() || ms < 0.0 || ms > MAX_LEAD_OFFSET_MS {
                    return Err(RudimentSpecError::InvalidLeadOffset {
                        detail: "毫秒提前量必须为有限数值且位于 0.0 至 2000.0 毫秒之间",
                    });
                }
                Ok(())
            }
            Self::Ticks(ticks) => {
                if ticks > MAX_LEAD_OFFSET_TICKS {
                    return Err(RudimentSpecError::InvalidLeadOffset {
                        detail: "脉冲提前量超出允许上限 61440",
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimingContext {
    pub bpm: f64,
    pub ppq: u32,
}

impl TimingContext {
    pub fn new(bpm: f64, ppq: u32) -> Result<Self, RudimentSpecError> {
        if !bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
            return Err(RudimentSpecError::InvalidTempoBpm { bpm });
        }
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(RudimentSpecError::InvalidPpq { ppq });
        }
        Ok(Self { bpm, ppq })
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        let _ = Self::new(self.bpm, self.ppq)?;
        Ok(())
    }

    pub fn ms_to_ticks(&self, ms: f64) -> Result<u64, RudimentSpecError> {
        self.validate()?;
        if !ms.is_finite() || ms < 0.0 || ms > MAX_LEAD_OFFSET_MS {
            return Err(RudimentSpecError::InvalidLeadOffset {
                detail: "毫秒提前量必须为有限数值且位于 0.0 至 2000.0 毫秒之间",
            });
        }
        let ticks = (ms * self.bpm * f64::from(self.ppq) / 60_000.0).round();
        if ticks <= 0.0 {
            Ok(0)
        } else {
            Ok(ticks as u64)
        }
    }

    pub fn ticks_to_ms(&self, ticks: u64) -> Result<f64, RudimentSpecError> {
        self.validate()?;
        Ok((ticks as f64) * 60_000.0 / (self.bpm * f64::from(self.ppq)))
    }

    pub fn resolve_lead_ticks(&self, offset: LeadOffsetSpec) -> Result<u64, RudimentSpecError> {
        offset.validate()?;
        match offset {
            LeadOffsetSpec::Milliseconds(ms) => self.ms_to_ticks(ms),
            LeadOffsetSpec::Ticks(ticks) => {
                self.validate()?;
                Ok(ticks)
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum VelocityRampCurve {
    Linear,
    Exponential { shape: f64 },
    Logarithmic,
}

impl VelocityRampCurve {
    pub fn validate(self) -> Result<(), RudimentSpecError> {
        match self {
            Self::Linear | Self::Logarithmic => Ok(()),
            Self::Exponential { shape } => {
                if !shape.is_finite() || !(MIN_CURVE_SHAPE..=MAX_CURVE_SHAPE).contains(&shape) {
                    return Err(RudimentSpecError::InvalidCurveShape { shape });
                }
                Ok(())
            }
        }
    }

    pub fn evaluate(self, progress: f64) -> Result<f64, RudimentSpecError> {
        self.validate()?;
        let clamped = progress.clamp(0.0, 1.0);
        let value = match self {
            Self::Linear => clamped,
            Self::Exponential { shape } => clamped.powf(shape),
            Self::Logarithmic => (1.0 + 9.0 * clamped).log10(),
        };
        Ok(value.clamp(0.0, 1.0))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NegativeTimePolicy {
    ClampToZero,
    ClampAndPreserveOrder { min_spacing_ticks: u64 },
    DropPreZeroStrokes,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HandTimbreMapping {
    pub left_hand_pitch: u8,
    pub right_hand_pitch: u8,
    pub ghost_pitch: u8,
    pub buzz_pitch: u8,
    pub base_pan: f64,
    pub hand_pan_spread: f64,
    pub left_hand_velocity_bias: f64,
    pub right_hand_velocity_bias: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StrokeTimbre {
    pub pitch: u8,
    pub pan: f64,
    pub articulation: DrumArticulation,
    pub hand_velocity_bias: f64,
}

impl HandTimbreMapping {
    pub fn gm_snare_default() -> Self {
        Self {
            left_hand_pitch: 38,
            right_hand_pitch: 40,
            ghost_pitch: 37,
            buzz_pitch: 38,
            base_pan: 0.0,
            hand_pan_spread: 0.18,
            left_hand_velocity_bias: 0.94,
            right_hand_velocity_bias: 1.0,
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        for pitch in [
            self.left_hand_pitch,
            self.right_hand_pitch,
            self.ghost_pitch,
            self.buzz_pitch,
        ] {
            if pitch > MAX_MIDI_PITCH {
                return Err(RudimentSpecError::InvalidNotePitch { pitch });
            }
        }
        if !self.base_pan.is_finite() || !(-1.0..=1.0).contains(&self.base_pan) {
            return Err(RudimentSpecError::InvalidPan { pan: self.base_pan });
        }
        if !self.hand_pan_spread.is_finite() || !(0.0..=1.0).contains(&self.hand_pan_spread) {
            return Err(RudimentSpecError::InvalidPan {
                pan: self.hand_pan_spread,
            });
        }
        for bias in [self.left_hand_velocity_bias, self.right_hand_velocity_bias] {
            if !bias.is_finite()
                || !(MIN_HAND_VELOCITY_BIAS..=MAX_HAND_VELOCITY_BIAS).contains(&bias)
            {
                return Err(RudimentSpecError::InvalidHandBias { bias });
            }
        }
        Ok(())
    }

    pub fn resolve_stroke_mapping(
        &self,
        hand: Hand,
        role: StrokeRole,
    ) -> Result<StrokeTimbre, RudimentSpecError> {
        self.validate()?;
        let pan = (self.base_pan + hand.pan_direction() * self.hand_pan_spread).clamp(-1.0, 1.0);
        let hand_velocity_bias = match hand {
            Hand::Left => self.left_hand_velocity_bias,
            Hand::Right => self.right_hand_velocity_bias,
        };
        let (pitch, articulation) = match role {
            StrokeRole::GhostNote => (self.ghost_pitch, DrumArticulation::GhostTap),
            StrokeRole::BuzzBounce => (self.buzz_pitch, DrumArticulation::BuzzPress),
            StrokeRole::FlamGrace | StrokeRole::DragGrace | StrokeRole::RuffGrace => {
                let p = match hand {
                    Hand::Left => self.left_hand_pitch,
                    Hand::Right => self.right_hand_pitch,
                };
                (p, DrumArticulation::EdgeHit)
            }
            StrokeRole::DoubleRollStroke => {
                let p = match hand {
                    Hand::Left => self.left_hand_pitch,
                    Hand::Right => self.right_hand_pitch,
                };
                (p, DrumArticulation::CenterHit)
            }
            StrokeRole::Primary => {
                let p = match hand {
                    Hand::Left => self.left_hand_pitch,
                    Hand::Right => self.right_hand_pitch,
                };
                (p, DrumArticulation::CenterHit)
            }
        };
        Ok(StrokeTimbre {
            pitch,
            pan,
            articulation,
            hand_velocity_bias,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorNote {
    pub tick: u64,
    pub velocity: u8,
    pub duration_ticks: u64,
}

impl AnchorNote {
    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        if !(MIN_MIDI_VELOCITY..=MAX_MIDI_VELOCITY).contains(&self.velocity) {
            return Err(RudimentSpecError::InvalidVelocity {
                velocity: self.velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(RudimentSpecError::InvalidDurationTicks {
                ticks: self.duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlamSpec {
    pub lead_offset: LeadOffsetSpec,
    pub grace_velocity_ratio: f64,
    pub grace_duration_ticks: u64,
    pub primary_hand: Hand,
}

impl FlamSpec {
    pub fn tight_snare() -> Self {
        Self {
            lead_offset: LeadOffsetSpec::Milliseconds(22.0),
            grace_velocity_ratio: 0.58,
            grace_duration_ticks: 30,
            primary_hand: Hand::Right,
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        self.lead_offset.validate()?;
        validate_velocity_ratio(self.grace_velocity_ratio, "倚音装饰音力度比例系数无效")?;
        if self.grace_duration_ticks == 0 {
            return Err(RudimentSpecError::InvalidDurationTicks {
                ticks: self.grace_duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragRuffKind {
    DragThreeStroke,
    RuffFourStroke,
    FiveStrokeRuff,
}

impl DragRuffKind {
    pub fn grace_count(self) -> usize {
        match self {
            Self::DragThreeStroke => 2,
            Self::RuffFourStroke => 3,
            Self::FiveStrokeRuff => 4,
        }
    }

    pub fn grace_role(self) -> StrokeRole {
        match self {
            Self::DragThreeStroke => StrokeRole::DragGrace,
            Self::RuffFourStroke | Self::FiveStrokeRuff => StrokeRole::RuffGrace,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragRuffSpec {
    pub kind: DragRuffKind,
    pub total_lead_offset: LeadOffsetSpec,
    pub start_velocity_ratio: f64,
    pub end_velocity_ratio: f64,
    pub ramp_curve: VelocityRampCurve,
    pub grace_duration_ticks: u64,
    pub primary_hand: Hand,
    pub sticking: StickingPattern,
}

impl DragRuffSpec {
    pub fn three_stroke_drag() -> Self {
        Self {
            kind: DragRuffKind::DragThreeStroke,
            total_lead_offset: LeadOffsetSpec::Milliseconds(48.0),
            start_velocity_ratio: 0.36,
            end_velocity_ratio: 0.68,
            ramp_curve: VelocityRampCurve::Linear,
            grace_duration_ticks: 24,
            primary_hand: Hand::Right,
            sticking: StickingPattern::SingleHand,
        }
    }

    pub fn four_stroke_ruff() -> Self {
        Self {
            kind: DragRuffKind::RuffFourStroke,
            total_lead_offset: LeadOffsetSpec::Milliseconds(72.0),
            start_velocity_ratio: 0.32,
            end_velocity_ratio: 0.76,
            ramp_curve: VelocityRampCurve::Exponential { shape: 1.35 },
            grace_duration_ticks: 20,
            primary_hand: Hand::Right,
            sticking: StickingPattern::Alternating,
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        self.total_lead_offset.validate()?;
        validate_velocity_ratio(self.start_velocity_ratio, "拖拽音起始力度比例系数无效")?;
        validate_velocity_ratio(self.end_velocity_ratio, "拖拽音终止力度比例系数无效")?;
        self.ramp_curve.validate()?;
        if self.grace_duration_ticks == 0 {
            return Err(RudimentSpecError::InvalidDurationTicks {
                ticks: self.grace_duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollStyle {
    DoubleStroke,
    BuzzPress,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RollAnchorMode {
    StartAtAnchor,
    LeadIntoAnchor,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RollSpec {
    pub style: RollStyle,
    pub anchor_mode: RollAnchorMode,
    pub span_ticks: u64,
    pub stroke_count: usize,
    pub start_velocity_ratio: f64,
    pub end_velocity_ratio: f64,
    pub ramp_curve: VelocityRampCurve,
    pub buzz_rebound_decay: f64,
    pub lead_hand: Hand,
    pub stroke_duration_ticks: u64,
}

impl RollSpec {
    pub fn crescendo_double_stroke(span_ticks: u64, stroke_count: usize) -> Self {
        Self {
            style: RollStyle::DoubleStroke,
            anchor_mode: RollAnchorMode::StartAtAnchor,
            span_ticks,
            stroke_count,
            start_velocity_ratio: 0.35,
            end_velocity_ratio: 1.0,
            ramp_curve: VelocityRampCurve::Linear,
            buzz_rebound_decay: 0.92,
            lead_hand: Hand::Right,
            stroke_duration_ticks: 20,
        }
    }

    pub fn buzz_lead_in(span_ticks: u64, stroke_count: usize) -> Self {
        Self {
            style: RollStyle::BuzzPress,
            anchor_mode: RollAnchorMode::LeadIntoAnchor,
            span_ticks,
            stroke_count,
            start_velocity_ratio: 0.28,
            end_velocity_ratio: 0.95,
            ramp_curve: VelocityRampCurve::Exponential { shape: 1.4 },
            buzz_rebound_decay: 0.86,
            lead_hand: Hand::Left,
            stroke_duration_ticks: 16,
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        if self.span_ticks == 0 {
            return Err(RudimentSpecError::InvalidRollSpan {
                detail: "滚奏跨度脉冲数必须大于零",
            });
        }
        if !(MIN_ROLL_STROKES..=MAX_ROLL_STROKES).contains(&self.stroke_count) {
            return Err(RudimentSpecError::InvalidStrokeCount {
                count: self.stroke_count,
            });
        }
        validate_velocity_ratio(self.start_velocity_ratio, "滚奏起始力度比例系数无效")?;
        validate_velocity_ratio(self.end_velocity_ratio, "滚奏终止力度比例系数无效")?;
        self.ramp_curve.validate()?;
        if !self.buzz_rebound_decay.is_finite()
            || !(MIN_BUZZ_DECAY..=MAX_BUZZ_DECAY).contains(&self.buzz_rebound_decay)
        {
            return Err(RudimentSpecError::InvalidBuzzDecay {
                decay: self.buzz_rebound_decay,
            });
        }
        if self.stroke_duration_ticks == 0 {
            return Err(RudimentSpecError::InvalidDurationTicks {
                ticks: self.stroke_duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GhostOffsetMode {
    BeforeAnchor(LeadOffsetSpec),
    AfterAnchor(LeadOffsetSpec),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GhostNoteSpec {
    pub offset_mode: GhostOffsetMode,
    pub velocity_ratio: f64,
    pub max_velocity: u8,
    pub duration_ticks: u64,
    pub hand: Hand,
    pub include_primary_anchor: bool,
}

impl GhostNoteSpec {
    pub fn snare_backbeat_ghost() -> Self {
        Self {
            offset_mode: GhostOffsetMode::BeforeAnchor(LeadOffsetSpec::Ticks(120)),
            velocity_ratio: 0.28,
            max_velocity: 44,
            duration_ticks: 40,
            hand: Hand::Left,
            include_primary_anchor: true,
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        match self.offset_mode {
            GhostOffsetMode::BeforeAnchor(offset) | GhostOffsetMode::AfterAnchor(offset) => {
                offset.validate()?;
            }
        }
        validate_velocity_ratio(self.velocity_ratio, "幽灵音力度比例系数无效")?;
        if !(MIN_MIDI_VELOCITY..=MAX_MIDI_VELOCITY).contains(&self.max_velocity) {
            return Err(RudimentSpecError::InvalidVelocity {
                velocity: self.max_velocity,
            });
        }
        if self.duration_ticks == 0 {
            return Err(RudimentSpecError::InvalidDurationTicks {
                ticks: self.duration_ticks,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum RudimentPattern {
    Flam(FlamSpec),
    DragRuff(DragRuffSpec),
    Roll(RollSpec),
    GhostNote(GhostNoteSpec),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ExpandedDrumStroke {
    pub tick: u64,
    pub signed_unclamped_tick: i64,
    pub was_clamped_from_negative: bool,
    pub velocity: u8,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub pan: f64,
    pub hand: Hand,
    pub role: StrokeRole,
    pub articulation: DrumArticulation,
}

#[derive(Clone, Debug, PartialEq)]
pub struct RudimentExpansionReport {
    pub strokes: Vec<ExpandedDrumStroke>,
    pub clamped_negative_count: usize,
    pub dropped_negative_count: usize,
    pub earliest_unclamped_tick: i64,
    pub checksum_fnv1a: u64,
}

#[derive(Clone, Copy, Debug)]
struct RawStroke {
    signed_tick: i64,
    velocity: u8,
    duration_ticks: u64,
    hand: Hand,
    role: StrokeRole,
}

fn validate_velocity_ratio(ratio: f64, detail: &'static str) -> Result<(), RudimentSpecError> {
    if !ratio.is_finite() || ratio <= 0.0 || ratio > MAX_VELOCITY_RATIO {
        return Err(RudimentSpecError::InvalidVelocityRatio { detail });
    }
    Ok(())
}

fn scale_velocity(base_velocity: u8, ratio: f64, hand_bias: f64, ceiling: u8) -> u8 {
    let raw = (f64::from(base_velocity) * ratio * hand_bias).round();
    let bounded = raw.clamp(f64::from(MIN_MIDI_VELOCITY), f64::from(ceiling));
    bounded as u8
}

fn to_i64_saturating(value: u64) -> i64 {
    match i64::try_from(value) {
        Ok(v) => v,
        Err(_) => i64::MAX,
    }
}

fn role_sort_rank(role: StrokeRole) -> u8 {
    match role {
        StrokeRole::FlamGrace => 0,
        StrokeRole::DragGrace => 1,
        StrokeRole::RuffGrace => 2,
        StrokeRole::BuzzBounce => 3,
        StrokeRole::DoubleRollStroke => 4,
        StrokeRole::GhostNote => 5,
        StrokeRole::Primary => 6,
    }
}

fn hand_sort_rank(hand: Hand) -> u8 {
    match hand {
        Hand::Left => 0,
        Hand::Right => 1,
    }
}

fn articulation_tag(articulation: DrumArticulation) -> u8 {
    match articulation {
        DrumArticulation::CenterHit => 1,
        DrumArticulation::EdgeHit => 2,
        DrumArticulation::RimShot => 3,
        DrumArticulation::GhostTap => 4,
        DrumArticulation::BuzzPress => 5,
        DrumArticulation::SideStick => 6,
    }
}

fn compute_report_checksum(
    strokes: &[ExpandedDrumStroke],
    clamped_negative_count: usize,
    dropped_negative_count: usize,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    let mut mix_bytes = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
    };
    mix_bytes(&(strokes.len() as u64).to_le_bytes());
    mix_bytes(&(clamped_negative_count as u64).to_le_bytes());
    mix_bytes(&(dropped_negative_count as u64).to_le_bytes());
    for stroke in strokes {
        mix_bytes(&stroke.tick.to_le_bytes());
        mix_bytes(&stroke.signed_unclamped_tick.to_le_bytes());
        mix_bytes(&[u8::from(stroke.was_clamped_from_negative)]);
        mix_bytes(&[stroke.velocity]);
        mix_bytes(&stroke.duration_ticks.to_le_bytes());
        mix_bytes(&[stroke.pitch]);
        let pan_milli = (stroke.pan * 1000.0).round() as i32;
        mix_bytes(&pan_milli.to_le_bytes());
        mix_bytes(&[hand_sort_rank(stroke.hand)]);
        mix_bytes(&[role_sort_rank(stroke.role)]);
        mix_bytes(&[articulation_tag(stroke.articulation)]);
    }
    hash
}

fn finalize_strokes(
    raw_strokes: Vec<RawStroke>,
    mapping: &HandTimbreMapping,
    policy: NegativeTimePolicy,
) -> Result<RudimentExpansionReport, RudimentSpecError> {
    let mut earliest_unclamped_tick = i64::MAX;
    for raw in &raw_strokes {
        if raw.signed_tick < earliest_unclamped_tick {
            earliest_unclamped_tick = raw.signed_tick;
        }
    }
    if raw_strokes.is_empty() {
        earliest_unclamped_tick = 0;
    }

    let mut strokes = Vec::with_capacity(raw_strokes.len());
    let mut clamped_negative_count = 0usize;
    let mut dropped_negative_count = 0usize;

    for raw in raw_strokes {
        let is_negative = raw.signed_tick < 0;
        if is_negative && matches!(policy, NegativeTimePolicy::DropPreZeroStrokes) {
            dropped_negative_count += 1;
            continue;
        }
        let tick = if is_negative {
            clamped_negative_count += 1;
            0
        } else {
            raw.signed_tick as u64
        };
        let timbre = mapping.resolve_stroke_mapping(raw.hand, raw.role)?;
        strokes.push(ExpandedDrumStroke {
            tick,
            signed_unclamped_tick: raw.signed_tick,
            was_clamped_from_negative: is_negative,
            velocity: raw.velocity,
            duration_ticks: raw.duration_ticks,
            pitch: timbre.pitch,
            pan: timbre.pan,
            hand: raw.hand,
            role: raw.role,
            articulation: timbre.articulation,
        });
    }

    strokes.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.signed_unclamped_tick.cmp(&b.signed_unclamped_tick))
            .then_with(|| role_sort_rank(a.role).cmp(&role_sort_rank(b.role)))
            .then_with(|| hand_sort_rank(a.hand).cmp(&hand_sort_rank(b.hand)))
            .then_with(|| a.pitch.cmp(&b.pitch))
    });

    if let NegativeTimePolicy::ClampAndPreserveOrder { min_spacing_ticks } = policy
        && min_spacing_ticks > 0
        && clamped_negative_count > 0
    {
        for idx in 1..strokes.len() {
            let prev_tick = strokes[idx - 1].tick;
            if strokes[idx].tick < prev_tick.saturating_add(min_spacing_ticks)
                && strokes[idx - 1].was_clamped_from_negative
            {
                let desired = prev_tick.saturating_add(min_spacing_ticks);
                let upper_bound = if strokes[idx].signed_unclamped_tick > 0 {
                    strokes[idx].signed_unclamped_tick as u64
                } else {
                    desired
                };
                strokes[idx].tick = desired.min(upper_bound);
            }
        }
    }

    let checksum_fnv1a =
        compute_report_checksum(&strokes, clamped_negative_count, dropped_negative_count);

    Ok(RudimentExpansionReport {
        strokes,
        clamped_negative_count,
        dropped_negative_count,
        earliest_unclamped_tick,
        checksum_fnv1a,
    })
}

pub fn expand_rudiment(
    timing: &TimingContext,
    anchor: &AnchorNote,
    pattern: &RudimentPattern,
    mapping: &HandTimbreMapping,
    policy: NegativeTimePolicy,
) -> Result<RudimentExpansionReport, RudimentSpecError> {
    timing.validate()?;
    anchor.validate()?;
    mapping.validate()?;

    let anchor_signed = to_i64_saturating(anchor.tick);
    let mut raw_strokes = Vec::new();

    match pattern {
        RudimentPattern::Flam(spec) => {
            spec.validate()?;
            let lead_ticks = timing.resolve_lead_ticks(spec.lead_offset)?;
            let grace_hand = spec.primary_hand.opposite();
            let grace_timbre = mapping.resolve_stroke_mapping(grace_hand, StrokeRole::FlamGrace)?;
            let primary_timbre =
                mapping.resolve_stroke_mapping(spec.primary_hand, StrokeRole::Primary)?;
            let grace_velocity = scale_velocity(
                anchor.velocity,
                spec.grace_velocity_ratio,
                grace_timbre.hand_velocity_bias,
                MAX_MIDI_VELOCITY,
            );
            let primary_velocity = scale_velocity(
                anchor.velocity,
                1.0,
                primary_timbre.hand_velocity_bias,
                MAX_MIDI_VELOCITY,
            );
            raw_strokes.push(RawStroke {
                signed_tick: anchor_signed.saturating_sub(to_i64_saturating(lead_ticks)),
                velocity: grace_velocity,
                duration_ticks: spec.grace_duration_ticks,
                hand: grace_hand,
                role: StrokeRole::FlamGrace,
            });
            raw_strokes.push(RawStroke {
                signed_tick: anchor_signed,
                velocity: primary_velocity,
                duration_ticks: anchor.duration_ticks,
                hand: spec.primary_hand,
                role: StrokeRole::Primary,
            });
        }
        RudimentPattern::DragRuff(spec) => {
            spec.validate()?;
            let total_lead_ticks = timing.resolve_lead_ticks(spec.total_lead_offset)?;
            let grace_count = spec.kind.grace_count();
            let grace_role = spec.kind.grace_role();
            let grace_lead_hand = spec.primary_hand.opposite();
            for idx in 0..grace_count {
                let remaining_steps = (grace_count - idx) as f64;
                let step_offset = ((total_lead_ticks as f64) * remaining_steps
                    / (grace_count as f64))
                    .round() as u64;
                let progress = if grace_count <= 1 {
                    1.0
                } else {
                    (idx as f64) / ((grace_count - 1) as f64)
                };
                let curved = spec.ramp_curve.evaluate(progress)?;
                let ratio = spec.start_velocity_ratio
                    + (spec.end_velocity_ratio - spec.start_velocity_ratio) * curved;
                let hand = spec.sticking.hand_at(grace_lead_hand, idx);
                let timbre = mapping.resolve_stroke_mapping(hand, grace_role)?;
                let velocity = scale_velocity(
                    anchor.velocity,
                    ratio,
                    timbre.hand_velocity_bias,
                    MAX_MIDI_VELOCITY,
                );
                raw_strokes.push(RawStroke {
                    signed_tick: anchor_signed.saturating_sub(to_i64_saturating(step_offset)),
                    velocity,
                    duration_ticks: spec.grace_duration_ticks,
                    hand,
                    role: grace_role,
                });
            }
            let primary_timbre =
                mapping.resolve_stroke_mapping(spec.primary_hand, StrokeRole::Primary)?;
            let primary_velocity = scale_velocity(
                anchor.velocity,
                1.0,
                primary_timbre.hand_velocity_bias,
                MAX_MIDI_VELOCITY,
            );
            raw_strokes.push(RawStroke {
                signed_tick: anchor_signed,
                velocity: primary_velocity,
                duration_ticks: anchor.duration_ticks,
                hand: spec.primary_hand,
                role: StrokeRole::Primary,
            });
        }
        RudimentPattern::Roll(spec) => {
            spec.validate()?;
            let start_signed = match spec.anchor_mode {
                RollAnchorMode::StartAtAnchor => anchor_signed,
                RollAnchorMode::LeadIntoAnchor => {
                    anchor_signed.saturating_sub(to_i64_saturating(spec.span_ticks))
                }
            };
            let denom = (spec.stroke_count - 1) as f64;
            for idx in 0..spec.stroke_count {
                let progress = (idx as f64) / denom;
                let offset_ticks = ((spec.span_ticks as f64) * progress).round() as u64;
                let curved = spec.ramp_curve.evaluate(progress)?;
                let base_ratio = spec.start_velocity_ratio
                    + (spec.end_velocity_ratio - spec.start_velocity_ratio) * curved;
                let (hand, role, ratio) = match spec.style {
                    RollStyle::DoubleStroke => (
                        StickingPattern::DoubleStroke.hand_at(spec.lead_hand, idx),
                        StrokeRole::DoubleRollStroke,
                        base_ratio,
                    ),
                    RollStyle::BuzzPress => {
                        let rebound_factor = if idx % 2 == 1 {
                            spec.buzz_rebound_decay
                        } else {
                            1.0
                        };
                        (
                            StickingPattern::Alternating.hand_at(spec.lead_hand, idx),
                            StrokeRole::BuzzBounce,
                            base_ratio * rebound_factor,
                        )
                    }
                };
                let timbre = mapping.resolve_stroke_mapping(hand, role)?;
                let velocity = scale_velocity(
                    anchor.velocity,
                    ratio,
                    timbre.hand_velocity_bias,
                    MAX_MIDI_VELOCITY,
                );
                raw_strokes.push(RawStroke {
                    signed_tick: start_signed.saturating_add(to_i64_saturating(offset_ticks)),
                    velocity,
                    duration_ticks: spec.stroke_duration_ticks,
                    hand,
                    role,
                });
            }
        }
        RudimentPattern::GhostNote(spec) => {
            spec.validate()?;
            let ghost_signed = match spec.offset_mode {
                GhostOffsetMode::BeforeAnchor(offset) => {
                    let delta = timing.resolve_lead_ticks(offset)?;
                    anchor_signed.saturating_sub(to_i64_saturating(delta))
                }
                GhostOffsetMode::AfterAnchor(offset) => {
                    let delta = timing.resolve_lead_ticks(offset)?;
                    anchor_signed.saturating_add(to_i64_saturating(delta))
                }
            };
            let ghost_timbre = mapping.resolve_stroke_mapping(spec.hand, StrokeRole::GhostNote)?;
            let ghost_velocity = scale_velocity(
                anchor.velocity,
                spec.velocity_ratio,
                ghost_timbre.hand_velocity_bias,
                spec.max_velocity,
            );
            raw_strokes.push(RawStroke {
                signed_tick: ghost_signed,
                velocity: ghost_velocity,
                duration_ticks: spec.duration_ticks,
                hand: spec.hand,
                role: StrokeRole::GhostNote,
            });
            if spec.include_primary_anchor {
                let primary_hand = spec.hand.opposite();
                let primary_timbre =
                    mapping.resolve_stroke_mapping(primary_hand, StrokeRole::Primary)?;
                let primary_velocity = scale_velocity(
                    anchor.velocity,
                    1.0,
                    primary_timbre.hand_velocity_bias,
                    MAX_MIDI_VELOCITY,
                );
                raw_strokes.push(RawStroke {
                    signed_tick: anchor_signed,
                    velocity: primary_velocity,
                    duration_ticks: anchor.duration_ticks,
                    hand: primary_hand,
                    role: StrokeRole::Primary,
                });
            }
        }
    }

    finalize_strokes(raw_strokes, mapping, policy)
}

pub fn expand_rudiment_sequence(
    timing: &TimingContext,
    events: &[(AnchorNote, RudimentPattern)],
    mapping: &HandTimbreMapping,
    policy: NegativeTimePolicy,
) -> Result<RudimentExpansionReport, RudimentSpecError> {
    timing.validate()?;
    mapping.validate()?;
    let mut combined_strokes = Vec::new();
    let mut total_clamped = 0usize;
    let mut total_dropped = 0usize;
    let mut earliest = i64::MAX;

    for (anchor, pattern) in events {
        let report = expand_rudiment(timing, anchor, pattern, mapping, policy)?;
        total_clamped += report.clamped_negative_count;
        total_dropped += report.dropped_negative_count;
        if report.earliest_unclamped_tick < earliest {
            earliest = report.earliest_unclamped_tick;
        }
        combined_strokes.extend(report.strokes);
    }

    if events.is_empty() {
        earliest = 0;
    }

    combined_strokes.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.signed_unclamped_tick.cmp(&b.signed_unclamped_tick))
            .then_with(|| role_sort_rank(a.role).cmp(&role_sort_rank(b.role)))
            .then_with(|| hand_sort_rank(a.hand).cmp(&hand_sort_rank(b.hand)))
            .then_with(|| a.pitch.cmp(&b.pitch))
    });

    let checksum_fnv1a = compute_report_checksum(&combined_strokes, total_clamped, total_dropped);

    Ok(RudimentExpansionReport {
        strokes: combined_strokes,
        clamped_negative_count: total_clamped,
        dropped_negative_count: total_dropped,
        earliest_unclamped_tick: earliest,
        checksum_fnv1a,
    })
}
