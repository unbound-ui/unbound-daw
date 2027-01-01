use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x00000100000001b3;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 400.0;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 15360;
const MAX_MICRO_DELAY_TICKS: i64 = 240;
const MAX_VELOCITY: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RudimentSpecError {
    InvalidTempoBpm,
    InvalidPpq,
    InvalidDurationTicks,
    EmptyStickingPattern,
    InvalidStickingSymbol(char),
    InvalidHandBias,
    InvalidGraceConfig,
    InvalidPhysicalGapRange,
    InvalidRollConfig,
    InvalidBounceConfig,
    InvalidVelocityRange,
    InvalidEnvelopeCurve,
    EmptySequence,
    NonMonotonicAnchorTicks {
        index: usize,
        previous_tick: u64,
        current_tick: u64,
    },
    StickingAlternationViolation {
        index: usize,
        max_allowed_consecutive: usize,
        actual_consecutive: usize,
    },
}

impl fmt::Display for RudimentSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempoBpm => {
                write!(f, "速度参数无效：每分钟拍数必须为有限数值且位于合法范围内")
            }
            Self::InvalidPpq => {
                write!(f, "时基分辨率无效：每四分音符脉冲数超出允许范围")
            }
            Self::InvalidDurationTicks => {
                write!(f, "时值长度无效：击打或滚奏持续脉冲数必须大于零")
            }
            Self::EmptyStickingPattern => {
                write!(f, "手序模式无效：左右手粘性手序序列不能为空")
            }
            Self::InvalidStickingSymbol(ch) => {
                write!(f, "手序符号无效：无法识别的字符「{}」", ch)
            }
            Self::InvalidHandBias => {
                write!(
                    f,
                    "左右手偏置参数无效：声像、音色、力度缩放或微偏移超出合法范围"
                )
            }
            Self::InvalidGraceConfig => {
                write!(
                    f,
                    "装饰音配置无效：前导偏移、间隔、力度比例或持续时值不合法"
                )
            }
            Self::InvalidPhysicalGapRange => {
                write!(
                    f,
                    "物理间距范围无效：最小物理间距必须大于零且不得超过最大物理间距"
                )
            }
            Self::InvalidRollConfig => {
                write!(f, "开放滚奏配置无效：细分数量与奇偶模式不匹配或参数越界")
            }
            Self::InvalidBounceConfig => {
                write!(
                    f,
                    "蜂鸣压奏滚奏配置无效：反弹次数、几何衰减比例或最小力度不合法"
                )
            }
            Self::InvalidVelocityRange => {
                write!(f, "力度参数无效：击打力度必须位于有效范围内")
            }
            Self::InvalidEnvelopeCurve => {
                write!(f, "力度包络配置无效：起止缩放比例或曲线指数超出合法范围")
            }
            Self::EmptySequence => {
                write!(f, "输入序列为空：至少需要提供一个基本功锚点事件")
            }
            Self::NonMonotonicAnchorTicks {
                index,
                previous_tick,
                current_tick,
            } => write!(
                f,
                "锚点时间顺序无效：第 {} 项脉冲时刻 {} 早于前一项脉冲时刻 {}",
                index, current_tick, previous_tick
            ),
            Self::StickingAlternationViolation {
                index,
                max_allowed_consecutive,
                actual_consecutive,
            } => write!(
                f,
                "交替手序校验失败：第 {} 步出现连续 {} 次同手击打，超过上限 {}",
                index, actual_consecutive, max_allowed_consecutive
            ),
        }
    }
}

impl Error for RudimentSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StickHand {
    Left,
    Right,
}

impl StickHand {
    pub fn opposite(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Left => "L",
            Self::Right => "R",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StrokeRole {
    Grace,
    Primary,
    OpenRollStroke,
    BuzzBounce,
}

impl StrokeRole {
    pub fn code(self) -> u8 {
        match self {
            Self::Grace => 1,
            Self::Primary => 2,
            Self::OpenRollStroke => 3,
            Self::BuzzBounce => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RudimentKind {
    SingleStroke,
    Flam,
    Drag,
    Ruff,
    SingleParadiddle,
    DoubleParadiddle,
    TripleParadiddle,
    ParadiddleDiddle,
    OpenRoll,
    BuzzRoll,
}

impl RudimentKind {
    pub fn grace_count(self) -> usize {
        match self {
            Self::Flam => 1,
            Self::Drag => 2,
            Self::Ruff => 3,
            Self::SingleStroke
            | Self::SingleParadiddle
            | Self::DoubleParadiddle
            | Self::TripleParadiddle
            | Self::ParadiddleDiddle
            | Self::OpenRoll
            | Self::BuzzRoll => 0,
        }
    }

    pub fn is_roll(self) -> bool {
        matches!(self, Self::OpenRoll | Self::BuzzRoll)
    }

    pub fn is_paradiddle(self) -> bool {
        matches!(
            self,
            Self::SingleParadiddle
                | Self::DoubleParadiddle
                | Self::TripleParadiddle
                | Self::ParadiddleDiddle
        )
    }

    pub fn canonical_sticking(self, lead_hand: StickHand) -> StickingPattern {
        let opp = lead_hand.opposite();
        let make = |hand: StickHand, accented: bool| StickingStep { hand, accented };
        let steps = match self {
            Self::SingleStroke | Self::OpenRoll | Self::BuzzRoll => {
                vec![make(lead_hand, true), make(opp, false)]
            }
            Self::Flam => vec![make(opp, false), make(lead_hand, true)],
            Self::Drag => vec![make(opp, false), make(opp, false), make(lead_hand, true)],
            Self::Ruff => vec![
                make(opp, false),
                make(lead_hand, false),
                make(opp, false),
                make(lead_hand, true),
            ],
            Self::SingleParadiddle => vec![
                make(lead_hand, true),
                make(opp, false),
                make(lead_hand, false),
                make(lead_hand, false),
                make(opp, true),
                make(lead_hand, false),
                make(opp, false),
                make(opp, false),
            ],
            Self::DoubleParadiddle => vec![
                make(lead_hand, true),
                make(opp, false),
                make(lead_hand, false),
                make(opp, false),
                make(lead_hand, false),
                make(lead_hand, false),
                make(opp, true),
                make(lead_hand, false),
                make(opp, false),
                make(lead_hand, false),
                make(opp, false),
                make(opp, false),
            ],
            Self::TripleParadiddle => vec![
                make(lead_hand, true),
                make(opp, false),
                make(lead_hand, false),
                make(opp, false),
                make(lead_hand, false),
                make(opp, false),
                make(lead_hand, false),
                make(lead_hand, false),
                make(opp, true),
                make(lead_hand, false),
                make(opp, false),
                make(lead_hand, false),
                make(opp, false),
                make(lead_hand, false),
                make(opp, false),
                make(opp, false),
            ],
            Self::ParadiddleDiddle => vec![
                make(lead_hand, true),
                make(opp, false),
                make(lead_hand, false),
                make(lead_hand, false),
                make(opp, false),
                make(opp, false),
            ],
        };
        StickingPattern { steps }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickingStep {
    pub hand: StickHand,
    pub accented: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickingValidationReport {
    pub is_strictly_alternating: bool,
    pub max_consecutive_same_hand: usize,
    pub left_count: usize,
    pub right_count: usize,
    pub violation_indices: Vec<usize>,
    pub within_limit: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickingPattern {
    pub steps: Vec<StickingStep>,
}

impl StickingPattern {
    pub fn new(steps: Vec<StickingStep>) -> Result<Self, RudimentSpecError> {
        if steps.is_empty() {
            return Err(RudimentSpecError::EmptyStickingPattern);
        }
        Ok(Self { steps })
    }

    pub fn from_symbols(symbols: &str) -> Result<Self, RudimentSpecError> {
        let mut steps = Vec::new();
        for ch in symbols.chars() {
            match ch {
                'R' => steps.push(StickingStep {
                    hand: StickHand::Right,
                    accented: true,
                }),
                'r' => steps.push(StickingStep {
                    hand: StickHand::Right,
                    accented: false,
                }),
                'L' => steps.push(StickingStep {
                    hand: StickHand::Left,
                    accented: true,
                }),
                'l' => steps.push(StickingStep {
                    hand: StickHand::Left,
                    accented: false,
                }),
                ' ' | '-' | '_' => {}
                other => return Err(RudimentSpecError::InvalidStickingSymbol(other)),
            }
        }
        Self::new(steps)
    }

    pub fn step_at(&self, index: usize) -> Option<StickingStep> {
        if self.steps.is_empty() {
            return None;
        }
        let len = self.steps.len();
        Some(self.steps[index % len])
    }

    pub fn validate_alternating(
        &self,
        max_consecutive_same_hand: usize,
    ) -> StickingValidationReport {
        let mut left_count = 0usize;
        let mut right_count = 0usize;
        let mut current_run = 0usize;
        let mut max_run = 0usize;
        let mut prev_hand: Option<StickHand> = None;
        let mut violation_indices = Vec::new();

        for (idx, step) in self.steps.iter().enumerate() {
            match step.hand {
                StickHand::Left => left_count += 1,
                StickHand::Right => right_count += 1,
            }
            if prev_hand == Some(step.hand) {
                current_run += 1;
            } else {
                current_run = 1;
                prev_hand = Some(step.hand);
            }
            if current_run > max_run {
                max_run = current_run;
            }
            if current_run > max_consecutive_same_hand {
                violation_indices.push(idx);
            }
        }

        let is_strictly_alternating = max_run <= 1;
        let within_limit = violation_indices.is_empty();

        StickingValidationReport {
            is_strictly_alternating,
            max_consecutive_same_hand: max_run,
            left_count,
            right_count,
            violation_indices,
            within_limit,
        }
    }

    pub fn require_alternating(
        &self,
        max_consecutive_same_hand: usize,
    ) -> Result<StickingValidationReport, RudimentSpecError> {
        if self.steps.is_empty() {
            return Err(RudimentSpecError::EmptyStickingPattern);
        }
        let report = self.validate_alternating(max_consecutive_same_hand);
        if let Some(&first_violation) = report.violation_indices.first() {
            return Err(RudimentSpecError::StickingAlternationViolation {
                index: first_violation,
                max_allowed_consecutive: max_consecutive_same_hand,
                actual_consecutive: report.max_consecutive_same_hand,
            });
        }
        Ok(report)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandBiasConfig {
    pub left_pan_offset: f64,
    pub right_pan_offset: f64,
    pub left_velocity_scale: f64,
    pub right_velocity_scale: f64,
    pub left_timbre_offset: f64,
    pub right_timbre_offset: f64,
    pub left_micro_delay_ticks: i64,
    pub right_micro_delay_ticks: i64,
}

impl HandBiasConfig {
    pub fn default_balanced() -> Self {
        Self {
            left_pan_offset: -0.12,
            right_pan_offset: 0.12,
            left_velocity_scale: 0.96,
            right_velocity_scale: 1.0,
            left_timbre_offset: -0.05,
            right_timbre_offset: 0.05,
            left_micro_delay_ticks: 0,
            right_micro_delay_ticks: 0,
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        let pan_valid = self.left_pan_offset.is_finite()
            && self.right_pan_offset.is_finite()
            && (-1.0..=1.0).contains(&self.left_pan_offset)
            && (-1.0..=1.0).contains(&self.right_pan_offset);
        let vel_valid = self.left_velocity_scale.is_finite()
            && self.right_velocity_scale.is_finite()
            && self.left_velocity_scale > 0.0
            && self.left_velocity_scale <= 2.0
            && self.right_velocity_scale > 0.0
            && self.right_velocity_scale <= 2.0;
        let timbre_valid = self.left_timbre_offset.is_finite()
            && self.right_timbre_offset.is_finite()
            && (-1.0..=1.0).contains(&self.left_timbre_offset)
            && (-1.0..=1.0).contains(&self.right_timbre_offset);
        let delay_valid = self.left_micro_delay_ticks.abs() <= MAX_MICRO_DELAY_TICKS
            && self.right_micro_delay_ticks.abs() <= MAX_MICRO_DELAY_TICKS;

        if pan_valid && vel_valid && timbre_valid && delay_valid {
            Ok(())
        } else {
            Err(RudimentSpecError::InvalidHandBias)
        }
    }

    pub fn pan_for(&self, hand: StickHand) -> f64 {
        match hand {
            StickHand::Left => self.left_pan_offset,
            StickHand::Right => self.right_pan_offset,
        }
    }

    pub fn velocity_scale_for(&self, hand: StickHand) -> f64 {
        match hand {
            StickHand::Left => self.left_velocity_scale,
            StickHand::Right => self.right_velocity_scale,
        }
    }

    pub fn timbre_for(&self, hand: StickHand) -> f64 {
        match hand {
            StickHand::Left => self.left_timbre_offset,
            StickHand::Right => self.right_timbre_offset,
        }
    }

    pub fn micro_delay_for(&self, hand: StickHand) -> i64 {
        match hand {
            StickHand::Left => self.left_micro_delay_ticks,
            StickHand::Right => self.right_micro_delay_ticks,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimingGrid {
    pub bpm: f64,
    pub ppq: u32,
}

impl TimingGrid {
    pub fn new(bpm: f64, ppq: u32) -> Result<Self, RudimentSpecError> {
        if !bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
            return Err(RudimentSpecError::InvalidTempoBpm);
        }
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(RudimentSpecError::InvalidPpq);
        }
        Ok(Self { bpm, ppq })
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        let _ = Self::new(self.bpm, self.ppq)?;
        Ok(())
    }

    pub fn ms_to_ticks(&self, ms: f64) -> u64 {
        if !ms.is_finite() || ms <= 0.0 {
            return 0;
        }
        let ticks = (ms / 1000.0) * (self.bpm / 60.0) * f64::from(self.ppq);
        ticks.round().max(1.0) as u64
    }

    pub fn ticks_to_ms(&self, ticks: u64) -> f64 {
        (ticks as f64) * 60_000.0 / (self.bpm * f64::from(self.ppq))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraceNoteConfig {
    pub lead_offset_ms: f64,
    pub intra_grace_spacing_ms: f64,
    pub min_physical_gap_ms: f64,
    pub max_physical_gap_ms: f64,
    pub grace_velocity_ratio: f64,
    pub grace_velocity_step: f64,
    pub min_inter_hit_gap_ms: f64,
    pub grace_duration_ticks: u64,
}

impl GraceNoteConfig {
    pub fn default_spec() -> Self {
        Self {
            lead_offset_ms: 24.0,
            intra_grace_spacing_ms: 22.0,
            min_physical_gap_ms: 10.0,
            max_physical_gap_ms: 65.0,
            grace_velocity_ratio: 0.58,
            grace_velocity_step: 0.06,
            min_inter_hit_gap_ms: 12.0,
            grace_duration_ticks: 24,
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        let gaps_valid = self.min_physical_gap_ms.is_finite()
            && self.max_physical_gap_ms.is_finite()
            && self.min_physical_gap_ms > 0.0
            && self.min_physical_gap_ms <= self.max_physical_gap_ms;
        if !gaps_valid {
            return Err(RudimentSpecError::InvalidPhysicalGapRange);
        }

        let core_valid = self.lead_offset_ms.is_finite()
            && self.lead_offset_ms > 0.0
            && self.intra_grace_spacing_ms.is_finite()
            && self.intra_grace_spacing_ms > 0.0
            && self.grace_velocity_ratio.is_finite()
            && self.grace_velocity_ratio > 0.0
            && self.grace_velocity_ratio <= 1.0
            && self.grace_velocity_step.is_finite()
            && (-0.5..=0.5).contains(&self.grace_velocity_step)
            && self.min_inter_hit_gap_ms.is_finite()
            && self.min_inter_hit_gap_ms >= 0.0
            && self.grace_duration_ticks > 0;

        if core_valid {
            Ok(())
        } else {
            Err(RudimentSpecError::InvalidGraceConfig)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollSubdivisionParity {
    Even,
    Odd,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityEnvelopeKind {
    Flat,
    Crescendo,
    Decrescendo,
    Swell,
    Linear { start_scale: f64, end_scale: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VelocityEnvelope {
    pub kind: VelocityEnvelopeKind,
    pub min_scale: f64,
    pub max_scale: f64,
    pub curve_exponent: f64,
}

impl VelocityEnvelope {
    pub fn flat() -> Self {
        Self {
            kind: VelocityEnvelopeKind::Flat,
            min_scale: 1.0,
            max_scale: 1.0,
            curve_exponent: 1.0,
        }
    }

    pub fn crescendo(
        min_scale: f64,
        max_scale: f64,
        curve_exponent: f64,
    ) -> Result<Self, RudimentSpecError> {
        let env = Self {
            kind: VelocityEnvelopeKind::Crescendo,
            min_scale,
            max_scale,
            curve_exponent,
        };
        env.validate()?;
        Ok(env)
    }

    pub fn decrescendo(
        min_scale: f64,
        max_scale: f64,
        curve_exponent: f64,
    ) -> Result<Self, RudimentSpecError> {
        let env = Self {
            kind: VelocityEnvelopeKind::Decrescendo,
            min_scale,
            max_scale,
            curve_exponent,
        };
        env.validate()?;
        Ok(env)
    }

    pub fn swell(
        min_scale: f64,
        max_scale: f64,
        curve_exponent: f64,
    ) -> Result<Self, RudimentSpecError> {
        let env = Self {
            kind: VelocityEnvelopeKind::Swell,
            min_scale,
            max_scale,
            curve_exponent,
        };
        env.validate()?;
        Ok(env)
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        let range_ok = self.min_scale.is_finite()
            && self.max_scale.is_finite()
            && self.min_scale > 0.0
            && self.max_scale <= 2.0
            && self.min_scale <= self.max_scale;
        let curve_ok =
            self.curve_exponent.is_finite() && (0.25..=4.0).contains(&self.curve_exponent);
        let linear_ok = match self.kind {
            VelocityEnvelopeKind::Linear {
                start_scale,
                end_scale,
            } => {
                start_scale.is_finite()
                    && end_scale.is_finite()
                    && start_scale > 0.0
                    && start_scale <= 2.0
                    && end_scale > 0.0
                    && end_scale <= 2.0
            }
            VelocityEnvelopeKind::Flat
            | VelocityEnvelopeKind::Crescendo
            | VelocityEnvelopeKind::Decrescendo
            | VelocityEnvelopeKind::Swell => true,
        };

        if range_ok && curve_ok && linear_ok {
            Ok(())
        } else {
            Err(RudimentSpecError::InvalidEnvelopeCurve)
        }
    }

    pub fn sample(&self, normalized_pos: f64) -> f64 {
        let t = if normalized_pos.is_finite() {
            normalized_pos.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let shaped = t.powf(self.curve_exponent);
        match self.kind {
            VelocityEnvelopeKind::Flat => self.max_scale,
            VelocityEnvelopeKind::Crescendo => {
                self.min_scale + (self.max_scale - self.min_scale) * shaped
            }
            VelocityEnvelopeKind::Decrescendo => {
                self.max_scale - (self.max_scale - self.min_scale) * shaped
            }
            VelocityEnvelopeKind::Swell => {
                let tri = if t <= 0.5 { t * 2.0 } else { (1.0 - t) * 2.0 };
                let tri_shaped = tri.powf(self.curve_exponent);
                self.min_scale + (self.max_scale - self.min_scale) * tri_shaped
            }
            VelocityEnvelopeKind::Linear {
                start_scale,
                end_scale,
            } => start_scale + (end_scale - start_scale) * shaped,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OpenRollConfig {
    pub parity: RollSubdivisionParity,
    pub subdivisions_per_beat: u32,
    pub double_stroke_diddle: bool,
    pub tie_release_accent: bool,
    pub release_accent_boost: f64,
    pub min_stroke_gap_ms: f64,
    pub envelope: VelocityEnvelope,
}

impl OpenRollConfig {
    pub fn default_even() -> Self {
        Self {
            parity: RollSubdivisionParity::Even,
            subdivisions_per_beat: 8,
            double_stroke_diddle: true,
            tie_release_accent: true,
            release_accent_boost: 1.15,
            min_stroke_gap_ms: 14.0,
            envelope: VelocityEnvelope::flat(),
        }
    }

    pub fn default_odd() -> Self {
        Self {
            parity: RollSubdivisionParity::Odd,
            subdivisions_per_beat: 5,
            double_stroke_diddle: true,
            tie_release_accent: true,
            release_accent_boost: 1.15,
            min_stroke_gap_ms: 14.0,
            envelope: VelocityEnvelope::flat(),
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        self.envelope.validate()?;
        let parity_ok = match self.parity {
            RollSubdivisionParity::Even => {
                self.subdivisions_per_beat >= 2
                    && self.subdivisions_per_beat <= 32
                    && self.subdivisions_per_beat % 2 == 0
            }
            RollSubdivisionParity::Odd => {
                self.subdivisions_per_beat >= 3
                    && self.subdivisions_per_beat <= 31
                    && self.subdivisions_per_beat % 2 == 1
            }
        };
        let boost_ok = self.release_accent_boost.is_finite()
            && (1.0..=1.5).contains(&self.release_accent_boost);
        let gap_ok = self.min_stroke_gap_ms.is_finite() && self.min_stroke_gap_ms > 0.0;

        if parity_ok && boost_ok && gap_ok {
            Ok(())
        } else {
            Err(RudimentSpecError::InvalidRollConfig)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BuzzRollConfig {
    pub presses_per_beat: u32,
    pub bounces_per_press: usize,
    pub initial_bounce_gap_ms: f64,
    pub bounce_time_decay_ratio: f64,
    pub bounce_velocity_decay_ratio: f64,
    pub min_bounce_velocity: u8,
    pub min_bounce_gap_ms: f64,
    pub envelope: VelocityEnvelope,
}

impl BuzzRollConfig {
    pub fn default_spec() -> Self {
        Self {
            presses_per_beat: 4,
            bounces_per_press: 5,
            initial_bounce_gap_ms: 26.0,
            bounce_time_decay_ratio: 0.78,
            bounce_velocity_decay_ratio: 0.72,
            min_bounce_velocity: 12,
            min_bounce_gap_ms: 6.0,
            envelope: VelocityEnvelope::flat(),
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        self.envelope.validate()?;
        let presses_ok = (1..=16).contains(&self.presses_per_beat);
        let bounces_ok = (2..=16).contains(&self.bounces_per_press);
        let init_gap_ok = self.initial_bounce_gap_ms.is_finite()
            && self.initial_bounce_gap_ms > 0.0
            && self.initial_bounce_gap_ms <= 200.0;
        let time_decay_ok = self.bounce_time_decay_ratio.is_finite()
            && self.bounce_time_decay_ratio > 0.3
            && self.bounce_time_decay_ratio <= 1.0;
        let vel_decay_ok = self.bounce_velocity_decay_ratio.is_finite()
            && self.bounce_velocity_decay_ratio > 0.1
            && self.bounce_velocity_decay_ratio <= 0.99;
        let min_vel_ok = (1..=MAX_VELOCITY).contains(&self.min_bounce_velocity);
        let min_gap_ok = self.min_bounce_gap_ms.is_finite()
            && self.min_bounce_gap_ms >= 1.0
            && self.min_bounce_gap_ms <= 100.0;

        if presses_ok
            && bounces_ok
            && init_gap_ok
            && time_decay_ok
            && vel_decay_ok
            && min_vel_ok
            && min_gap_ok
        {
            Ok(())
        } else {
            Err(RudimentSpecError::InvalidBounceConfig)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RudimentHitAnchor {
    pub tick: u64,
    pub duration_ticks: u64,
    pub base_velocity: u8,
    pub kind: RudimentKind,
    pub lead_hand: StickHand,
    pub note_number: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RudimentEngineConfig {
    pub grid: TimingGrid,
    pub hand_bias: HandBiasConfig,
    pub grace: GraceNoteConfig,
    pub open_roll: OpenRollConfig,
    pub buzz_roll: BuzzRollConfig,
    pub accent_velocity_boost: f64,
    pub unaccented_velocity_scale: f64,
    pub custom_sticking: Option<StickingPattern>,
    pub max_consecutive_same_hand: Option<usize>,
}

impl RudimentEngineConfig {
    pub fn default_for_grid(grid: TimingGrid) -> Self {
        Self {
            grid,
            hand_bias: HandBiasConfig::default_balanced(),
            grace: GraceNoteConfig::default_spec(),
            open_roll: OpenRollConfig::default_even(),
            buzz_roll: BuzzRollConfig::default_spec(),
            accent_velocity_boost: 1.15,
            unaccented_velocity_scale: 0.72,
            custom_sticking: None,
            max_consecutive_same_hand: None,
        }
    }

    pub fn validate(&self) -> Result<(), RudimentSpecError> {
        self.grid.validate()?;
        self.hand_bias.validate()?;
        self.grace.validate()?;
        self.open_roll.validate()?;
        self.buzz_roll.validate()?;

        let accent_ok = self.accent_velocity_boost.is_finite()
            && (1.0..=1.5).contains(&self.accent_velocity_boost);
        let unaccent_ok = self.unaccented_velocity_scale.is_finite()
            && self.unaccented_velocity_scale > 0.0
            && self.unaccented_velocity_scale <= 1.0;
        if !accent_ok || !unaccent_ok {
            return Err(RudimentSpecError::InvalidVelocityRange);
        }

        if let Some(pattern) = &self.custom_sticking {
            if pattern.steps.is_empty() {
                return Err(RudimentSpecError::EmptyStickingPattern);
            }
            if let Some(limit) = self.max_consecutive_same_hand {
                let _ = pattern.require_alternating(limit)?;
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderedDrumNote {
    pub tick: u64,
    pub duration_ticks: u64,
    pub note_number: u8,
    pub velocity: u8,
    pub hand: StickHand,
    pub role: StrokeRole,
    pub pan: f64,
    pub timbre: f64,
    pub anchor_index: usize,
    pub was_clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RudimentAuditSummary {
    pub total_notes: usize,
    pub primary_notes: usize,
    pub grace_notes: usize,
    pub roll_notes: usize,
    pub min_interval_ticks: Option<u64>,
    pub max_interval_ticks: Option<u64>,
    pub conflict_trim_count: usize,
    pub hand_counts: BTreeMap<StickHand, usize>,
    pub role_counts: BTreeMap<StrokeRole, usize>,
    pub active_note_numbers: BTreeSet<u8>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RudimentRenderResult {
    pub notes: Vec<RenderedDrumNote>,
    pub audit: RudimentAuditSummary,
}

fn clamp_velocity(raw: f64) -> u8 {
    if !raw.is_finite() {
        return 1;
    }
    raw.round().clamp(1.0, f64::from(MAX_VELOCITY)) as u8
}

fn apply_micro_delay(tick: u64, delay: i64) -> u64 {
    if delay >= 0 {
        tick.saturating_add(delay as u64)
    } else {
        tick.saturating_sub(delay.unsigned_abs())
    }
}

fn build_note(
    tick: u64,
    duration_ticks: u64,
    note_number: u8,
    velocity: u8,
    hand: StickHand,
    role: StrokeRole,
    hand_bias: &HandBiasConfig,
    anchor_index: usize,
    was_clamped: bool,
) -> RenderedDrumNote {
    RenderedDrumNote {
        tick,
        duration_ticks: duration_ticks.max(1),
        note_number,
        velocity: velocity.clamp(1, MAX_VELOCITY),
        hand,
        role,
        pan: hand_bias.pan_for(hand),
        timbre: hand_bias.timbre_for(hand),
        anchor_index,
        was_clamped,
    }
}

fn grace_hands_for(kind: RudimentKind, primary_hand: StickHand) -> Vec<StickHand> {
    let opp = primary_hand.opposite();
    match kind {
        RudimentKind::Flam => vec![opp],
        RudimentKind::Drag => vec![opp, opp],
        RudimentKind::Ruff => vec![opp, primary_hand, opp],
        _ => Vec::new(),
    }
}

fn expand_grace_and_primary(
    anchor: &RudimentHitAnchor,
    anchor_index: usize,
    config: &RudimentEngineConfig,
    prev_last_tick: Option<u64>,
    out_notes: &mut Vec<RenderedDrumNote>,
    conflict_trim_count: &mut usize,
) {
    let primary_hand = anchor.lead_hand;
    let mut primary_tick =
        apply_micro_delay(anchor.tick, config.hand_bias.micro_delay_for(primary_hand));
    let mut primary_clamped = false;

    let min_inter_gap_ticks = config.grid.ms_to_ticks(config.grace.min_inter_hit_gap_ms);
    let floor_tick = match prev_last_tick {
        Some(prev) => prev.saturating_add(min_inter_gap_ticks),
        None => 0,
    };

    if prev_last_tick.is_some() && primary_tick < floor_tick {
        primary_tick = floor_tick;
        primary_clamped = true;
        *conflict_trim_count += 1;
    }

    let grace_hands = grace_hands_for(anchor.kind, primary_hand);
    if !grace_hands.is_empty() {
        let min_gap = config
            .grid
            .ms_to_ticks(config.grace.min_physical_gap_ms)
            .max(1);
        let max_gap = config
            .grid
            .ms_to_ticks(config.grace.max_physical_gap_ms)
            .max(min_gap);

        let raw_lead = config.grid.ms_to_ticks(config.grace.lead_offset_ms).max(1);
        let lead_ticks = raw_lead.clamp(min_gap, max_gap);
        let mut lead_clamped = lead_ticks != raw_lead;
        if lead_clamped {
            *conflict_trim_count += 1;
        }

        let raw_spacing = config
            .grid
            .ms_to_ticks(config.grace.intra_grace_spacing_ms)
            .max(1);
        let spacing_ticks = raw_spacing.clamp(min_gap, max_gap);
        if spacing_ticks != raw_spacing {
            lead_clamped = true;
            *conflict_trim_count += 1;
        }

        let desired_count = grace_hands.len();
        let max_grace_tick = primary_tick.saturating_sub(min_gap);

        if primary_tick <= floor_tick.saturating_add(min_gap) {
            *conflict_trim_count += desired_count;
        } else {
            let available_window = max_grace_tick.saturating_sub(floor_tick);
            let max_fitting = (available_window / min_gap) as usize + 1;
            let emit_count = desired_count.min(max_fitting);
            let dropped = desired_count.saturating_sub(emit_count);
            if dropped > 0 {
                *conflict_trim_count += dropped;
            }

            let ideal_total_span =
                lead_ticks.saturating_add(spacing_ticks.saturating_mul((emit_count - 1) as u64));
            let ideal_first_tick = primary_tick.saturating_sub(ideal_total_span);

            let (start_tick, eff_spacing, eff_lead, compressed) =
                if primary_tick >= ideal_total_span && ideal_first_tick >= floor_tick {
                    (ideal_first_tick, spacing_ticks, lead_ticks, false)
                } else {
                    let span_for_graces = available_window;
                    let compressed_spacing = if emit_count > 1 {
                        (span_for_graces / (emit_count as u64)).max(min_gap)
                    } else {
                        0
                    };
                    let total_between = compressed_spacing.saturating_mul((emit_count - 1) as u64);
                    let earliest = max_grace_tick.saturating_sub(total_between).max(floor_tick);
                    let actual_lead = primary_tick
                        .saturating_sub(earliest.saturating_add(total_between))
                        .clamp(min_gap, max_gap);
                    (earliest, compressed_spacing, actual_lead, true)
                };

            if compressed {
                *conflict_trim_count += emit_count;
            }

            let slice_start = desired_count - emit_count;
            for (idx, &hand) in grace_hands[slice_start..].iter().enumerate() {
                let tick = if compressed {
                    let pos = start_tick.saturating_add(eff_spacing.saturating_mul(idx as u64));
                    pos.min(primary_tick.saturating_sub(eff_lead))
                } else {
                    let steps_before_last = (emit_count - 1 - idx) as u64;
                    primary_tick
                        .saturating_sub(eff_lead)
                        .saturating_sub(eff_spacing.saturating_mul(steps_before_last))
                };

                let ratio = (config.grace.grace_velocity_ratio
                    + config.grace.grace_velocity_step * (idx as f64))
                    .clamp(0.05, 1.0);
                let vel = clamp_velocity(
                    f64::from(anchor.base_velocity)
                        * ratio
                        * config.hand_bias.velocity_scale_for(hand),
                );
                let note_dur = config
                    .grace
                    .grace_duration_ticks
                    .min(primary_tick.saturating_sub(tick).max(1));

                out_notes.push(build_note(
                    tick,
                    note_dur,
                    anchor.note_number,
                    vel,
                    hand,
                    StrokeRole::Grace,
                    &config.hand_bias,
                    anchor_index,
                    lead_clamped || compressed,
                ));
            }
        }
    }

    let primary_vel = clamp_velocity(
        f64::from(anchor.base_velocity) * config.hand_bias.velocity_scale_for(primary_hand),
    );
    out_notes.push(build_note(
        primary_tick,
        anchor.duration_ticks,
        anchor.note_number,
        primary_vel,
        primary_hand,
        StrokeRole::Primary,
        &config.hand_bias,
        anchor_index,
        primary_clamped,
    ));
}

fn expand_paradiddle(
    anchor: &RudimentHitAnchor,
    anchor_index: usize,
    config: &RudimentEngineConfig,
    prev_last_tick: Option<u64>,
    out_notes: &mut Vec<RenderedDrumNote>,
    conflict_trim_count: &mut usize,
) -> Result<(), RudimentSpecError> {
    let pattern = match &config.custom_sticking {
        Some(custom) => custom.clone(),
        None => anchor.kind.canonical_sticking(anchor.lead_hand),
    };
    if let Some(limit) = config.max_consecutive_same_hand {
        let _ = pattern.require_alternating(limit)?;
    }

    let count = pattern.steps.len();
    let step_span = (anchor.duration_ticks as f64) / (count as f64);
    let min_gap = config
        .grid
        .ms_to_ticks(config.grace.min_inter_hit_gap_ms)
        .max(1);
    let mut last_emitted = prev_last_tick;

    for (idx, step) in pattern.steps.iter().enumerate() {
        let raw_tick = anchor
            .tick
            .saturating_add((step_span * (idx as f64)).round() as u64);
        let mut tick = apply_micro_delay(raw_tick, config.hand_bias.micro_delay_for(step.hand));
        let mut clamped = false;

        if let Some(prev) = last_emitted {
            let floor = prev.saturating_add(min_gap);
            if tick < floor {
                tick = floor;
                clamped = true;
                *conflict_trim_count += 1;
            }
        }

        let accent_scale = if step.accented {
            config.accent_velocity_boost
        } else {
            config.unaccented_velocity_scale
        };
        let vel = clamp_velocity(
            f64::from(anchor.base_velocity)
                * accent_scale
                * config.hand_bias.velocity_scale_for(step.hand),
        );
        let note_dur = (step_span.round() as u64).max(1);

        out_notes.push(build_note(
            tick,
            note_dur,
            anchor.note_number,
            vel,
            step.hand,
            StrokeRole::Primary,
            &config.hand_bias,
            anchor_index,
            clamped,
        ));
        last_emitted = Some(tick);
    }

    Ok(())
}

fn adjust_count_for_parity(raw: usize, parity: RollSubdivisionParity) -> usize {
    match parity {
        RollSubdivisionParity::Even => {
            let base = raw.max(2);
            if base % 2 == 0 { base } else { base + 1 }
        }
        RollSubdivisionParity::Odd => {
            let base = raw.max(3);
            if base % 2 == 1 { base } else { base + 1 }
        }
    }
}

fn expand_open_roll(
    anchor: &RudimentHitAnchor,
    anchor_index: usize,
    config: &RudimentEngineConfig,
    prev_last_tick: Option<u64>,
    out_notes: &mut Vec<RenderedDrumNote>,
    conflict_trim_count: &mut usize,
) {
    let roll = &config.open_roll;
    let beats = (anchor.duration_ticks as f64) / f64::from(config.grid.ppq);
    let raw_strokes = (beats * f64::from(roll.subdivisions_per_beat)).round() as usize;
    let desired_strokes = adjust_count_for_parity(raw_strokes, roll.parity);

    let min_gap_ticks = config.grid.ms_to_ticks(roll.min_stroke_gap_ms).max(1);
    let max_by_gap = ((anchor.duration_ticks / min_gap_ticks) as usize).max(1);
    let mut stroke_count = desired_strokes.min(max_by_gap);
    if stroke_count < desired_strokes {
        match roll.parity {
            RollSubdivisionParity::Even if stroke_count >= 2 && stroke_count % 2 != 0 => {
                stroke_count -= 1;
            }
            RollSubdivisionParity::Odd if stroke_count >= 3 && stroke_count % 2 == 0 => {
                stroke_count -= 1;
            }
            _ => {}
        }
        *conflict_trim_count += desired_strokes.saturating_sub(stroke_count);
    }

    let stroke_count = stroke_count.max(1);
    let step_span = (anchor.duration_ticks as f64) / (stroke_count as f64);
    let min_inter = config.grid.ms_to_ticks(config.grace.min_inter_hit_gap_ms);
    let mut last_emitted = prev_last_tick;

    for idx in 0..stroke_count {
        let hand = if roll.double_stroke_diddle {
            if (idx / 2) % 2 == 0 {
                anchor.lead_hand
            } else {
                anchor.lead_hand.opposite()
            }
        } else if idx % 2 == 0 {
            anchor.lead_hand
        } else {
            anchor.lead_hand.opposite()
        };

        let raw_tick = anchor
            .tick
            .saturating_add((step_span * (idx as f64)).round() as u64);
        let mut tick = apply_micro_delay(raw_tick, config.hand_bias.micro_delay_for(hand));
        let mut clamped = false;

        if let Some(prev) = last_emitted {
            let floor = prev.saturating_add(min_inter.max(1));
            if tick < floor {
                tick = floor;
                clamped = true;
                *conflict_trim_count += 1;
            }
        }

        let progress = if stroke_count > 1 {
            (idx as f64) / ((stroke_count - 1) as f64)
        } else {
            1.0
        };
        let env_scale = roll.envelope.sample(progress);
        let release_scale = if roll.tie_release_accent && idx + 1 == stroke_count {
            roll.release_accent_boost
        } else {
            1.0
        };
        let vel = clamp_velocity(
            f64::from(anchor.base_velocity)
                * env_scale
                * release_scale
                * config.hand_bias.velocity_scale_for(hand),
        );
        let note_dur = (step_span.round() as u64).max(1);

        out_notes.push(build_note(
            tick,
            note_dur,
            anchor.note_number,
            vel,
            hand,
            StrokeRole::OpenRollStroke,
            &config.hand_bias,
            anchor_index,
            clamped,
        ));
        last_emitted = Some(tick);
    }
}

fn expand_buzz_roll(
    anchor: &RudimentHitAnchor,
    anchor_index: usize,
    config: &RudimentEngineConfig,
    prev_last_tick: Option<u64>,
    out_notes: &mut Vec<RenderedDrumNote>,
    conflict_trim_count: &mut usize,
) {
    let buzz = &config.buzz_roll;
    let beats = (anchor.duration_ticks as f64) / f64::from(config.grid.ppq);
    let press_count = ((beats * f64::from(buzz.presses_per_beat)).round() as usize).max(1);
    let press_span = (anchor.duration_ticks as f64) / (press_count as f64);
    let min_bounce_gap_ticks = config.grid.ms_to_ticks(buzz.min_bounce_gap_ms).max(1);
    let anchor_end = anchor.tick.saturating_add(anchor.duration_ticks);
    let mut last_emitted = prev_last_tick;

    for press_idx in 0..press_count {
        let hand = if press_idx % 2 == 0 {
            anchor.lead_hand
        } else {
            anchor.lead_hand.opposite()
        };

        let press_start_raw = anchor
            .tick
            .saturating_add((press_span * (press_idx as f64)).round() as u64);
        let next_press_start = if press_idx + 1 < press_count {
            anchor
                .tick
                .saturating_add((press_span * ((press_idx + 1) as f64)).round() as u64)
        } else {
            anchor_end
        };

        let mut press_start =
            apply_micro_delay(press_start_raw, config.hand_bias.micro_delay_for(hand));
        let mut press_clamped = false;
        if let Some(prev) = last_emitted {
            let floor = prev.saturating_add(min_bounce_gap_ticks);
            if press_start < floor {
                press_start = floor;
                press_clamped = true;
                *conflict_trim_count += 1;
            }
        }

        let progress = if press_count > 1 {
            (press_idx as f64) / ((press_count - 1) as f64)
        } else {
            0.0
        };
        let env_scale = buzz.envelope.sample(progress);
        let press_base_vel =
            f64::from(anchor.base_velocity) * env_scale * config.hand_bias.velocity_scale_for(hand);

        let mut current_tick = press_start;
        for bounce_idx in 0..buzz.bounces_per_press {
            if bounce_idx > 0 {
                let gap_ms = buzz.initial_bounce_gap_ms
                    * buzz.bounce_time_decay_ratio.powi((bounce_idx - 1) as i32);
                let gap_ticks = config.grid.ms_to_ticks(gap_ms).max(min_bounce_gap_ticks);
                current_tick = current_tick.saturating_add(gap_ticks);
            }

            if current_tick >= next_press_start {
                *conflict_trim_count += buzz.bounces_per_press.saturating_sub(bounce_idx);
                break;
            }

            let raw_vel = press_base_vel * buzz.bounce_velocity_decay_ratio.powi(bounce_idx as i32);
            let vel = clamp_velocity(raw_vel);
            if bounce_idx > 0 && vel < buzz.min_bounce_velocity {
                break;
            }

            let remaining = next_press_start.saturating_sub(current_tick).max(1);
            let note_dur = remaining.min(min_bounce_gap_ticks.saturating_mul(2)).max(1);

            out_notes.push(build_note(
                current_tick,
                note_dur,
                anchor.note_number,
                vel,
                hand,
                StrokeRole::BuzzBounce,
                &config.hand_bias,
                anchor_index,
                press_clamped && bounce_idx == 0,
            ));
            last_emitted = Some(current_tick);
        }
    }
}

fn fnv1a_update_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV1A_PRIME);
    }
}

pub fn compute_audit_summary(
    notes: &[RenderedDrumNote],
    conflict_trim_count: usize,
) -> RudimentAuditSummary {
    let mut primary_notes = 0usize;
    let mut grace_notes = 0usize;
    let mut roll_notes = 0usize;
    let mut hand_counts: BTreeMap<StickHand, usize> = BTreeMap::new();
    let mut role_counts: BTreeMap<StrokeRole, usize> = BTreeMap::new();
    let mut active_note_numbers: BTreeSet<u8> = BTreeSet::new();
    let mut min_interval_ticks: Option<u64> = None;
    let mut max_interval_ticks: Option<u64> = None;
    let mut hash = FNV1A_OFFSET_BASIS;

    let mut prev_tick: Option<u64> = None;
    for note in notes {
        match note.role {
            StrokeRole::Primary => primary_notes += 1,
            StrokeRole::Grace => grace_notes += 1,
            StrokeRole::OpenRollStroke | StrokeRole::BuzzBounce => roll_notes += 1,
        }
        *hand_counts.entry(note.hand).or_insert(0) += 1;
        *role_counts.entry(note.role).or_insert(0) += 1;
        active_note_numbers.insert(note.note_number);

        if let Some(prev) = prev_tick {
            let interval = note.tick.saturating_sub(prev);
            min_interval_ticks = Some(match min_interval_ticks {
                Some(cur) => cur.min(interval),
                None => interval,
            });
            max_interval_ticks = Some(match max_interval_ticks {
                Some(cur) => cur.max(interval),
                None => interval,
            });
        }
        prev_tick = Some(note.tick);

        let pan_bp = (note.pan * 10_000.0).round() as i64;
        let timbre_bp = (note.timbre * 10_000.0).round() as i64;
        fnv1a_update_bytes(&mut hash, &note.tick.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &note.duration_ticks.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &[note.note_number, note.velocity]);
        fnv1a_update_bytes(&mut hash, &[note.hand.code(), note.role.code()]);
        fnv1a_update_bytes(&mut hash, &pan_bp.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &timbre_bp.to_le_bytes());
        fnv1a_update_bytes(&mut hash, &(note.anchor_index as u64).to_le_bytes());
        fnv1a_update_bytes(&mut hash, &[u8::from(note.was_clamped)]);
    }

    fnv1a_update_bytes(&mut hash, &(conflict_trim_count as u64).to_le_bytes());

    RudimentAuditSummary {
        total_notes: notes.len(),
        primary_notes,
        grace_notes,
        roll_notes,
        min_interval_ticks,
        max_interval_ticks,
        conflict_trim_count,
        hand_counts,
        role_counts,
        active_note_numbers,
        fingerprint_fnv1a64: hash,
    }
}

pub fn render_rudiment_sequence(
    anchors: &[RudimentHitAnchor],
    config: &RudimentEngineConfig,
) -> Result<RudimentRenderResult, RudimentSpecError> {
    config.validate()?;
    if anchors.is_empty() {
        return Err(RudimentSpecError::EmptySequence);
    }

    let mut prev_anchor_tick: Option<u64> = None;
    for (idx, anchor) in anchors.iter().enumerate() {
        if anchor.duration_ticks == 0 {
            return Err(RudimentSpecError::InvalidDurationTicks);
        }
        if anchor.base_velocity == 0 || anchor.base_velocity > MAX_VELOCITY {
            return Err(RudimentSpecError::InvalidVelocityRange);
        }
        if anchor.note_number > MAX_VELOCITY {
            return Err(RudimentSpecError::InvalidVelocityRange);
        }
        if let Some(prev) = prev_anchor_tick
            && anchor.tick < prev
        {
            return Err(RudimentSpecError::NonMonotonicAnchorTicks {
                index: idx,
                previous_tick: prev,
                current_tick: anchor.tick,
            });
        }
        prev_anchor_tick = Some(anchor.tick);
    }

    let mut notes = Vec::new();
    let mut conflict_trim_count = 0usize;

    for (idx, anchor) in anchors.iter().enumerate() {
        let prev_last_tick = notes.last().map(|n: &RenderedDrumNote| n.tick);
        if anchor.kind.is_paradiddle() {
            expand_paradiddle(
                anchor,
                idx,
                config,
                prev_last_tick,
                &mut notes,
                &mut conflict_trim_count,
            )?;
        } else if anchor.kind == RudimentKind::OpenRoll {
            expand_open_roll(
                anchor,
                idx,
                config,
                prev_last_tick,
                &mut notes,
                &mut conflict_trim_count,
            );
        } else if anchor.kind == RudimentKind::BuzzRoll {
            expand_buzz_roll(
                anchor,
                idx,
                config,
                prev_last_tick,
                &mut notes,
                &mut conflict_trim_count,
            );
        } else {
            expand_grace_and_primary(
                anchor,
                idx,
                config,
                prev_last_tick,
                &mut notes,
                &mut conflict_trim_count,
            );
        }
    }

    notes.sort_by(|a, b| {
        a.tick
            .cmp(&b.tick)
            .then_with(|| a.anchor_index.cmp(&b.anchor_index))
            .then_with(|| a.role.cmp(&b.role))
            .then_with(|| a.hand.cmp(&b.hand))
            .then_with(|| a.note_number.cmp(&b.note_number))
    });

    let audit = compute_audit_summary(&notes, conflict_trim_count);
    Ok(RudimentRenderResult { notes, audit })
}

#[cfg(test)]
mod tests;
