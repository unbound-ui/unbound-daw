use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const STRING_COUNT: usize = 6;
const MAX_FRET_LIMIT: u8 = 24;
const MAX_MIDI_PITCH: u8 = 127;
const MIN_VELOCITY: u8 = 1;
const MAX_VELOCITY: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StrumSpecError {
    InvalidTuning(String),
    InvalidTimingSpec(String),
    InvalidFingeringConstraint(String),
    InvalidVelocitySpec(String),
    EmptyPitchClasses,
    InvalidPitchClass(u8),
    UnsatisfiableVoicing(String),
    EmptyPattern,
    InvalidPatternStep(String),
}

impl fmt::Display for StrumSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTuning(msg) => write!(f, "吉他定弦配置无效：{}", msg),
            Self::InvalidTimingSpec(msg) => write!(f, "扫弦时序参数无效：{}", msg),
            Self::InvalidFingeringConstraint(msg) => write!(f, "把位指法约束无效：{}", msg),
            Self::InvalidVelocitySpec(msg) => write!(f, "力度曲线参数无效：{}", msg),
            Self::EmptyPitchClasses => write!(f, "目标音级集合不能为空"),
            Self::InvalidPitchClass(pc) => write!(f, "音级编号超出范围（0..=11）：{}", pc),
            Self::UnsatisfiableVoicing(msg) => write!(f, "无法在约束下分配 6 弦把位指法：{}", msg),
            Self::EmptyPattern => write!(f, "扫弦型步进列表不能为空"),
            Self::InvalidPatternStep(msg) => write!(f, "扫弦型步进参数无效：{}", msg),
        }
    }
}

impl Error for StrumSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuitarTuning {
    open_pitches: [u8; STRING_COUNT],
}

impl GuitarTuning {
    pub fn standard() -> Self {
        Self {
            open_pitches: [40, 45, 50, 55, 59, 64],
        }
    }

    pub fn drop_d() -> Self {
        Self {
            open_pitches: [38, 45, 50, 55, 59, 64],
        }
    }

    pub fn from_open_pitches(open_pitches: [u8; STRING_COUNT]) -> Result<Self, StrumSpecError> {
        for (idx, pitch) in open_pitches.iter().enumerate() {
            if *pitch > MAX_MIDI_PITCH {
                return Err(StrumSpecError::InvalidTuning(format!(
                    "第 {} 弦空弦音高 {} 超出 MIDI 上限 {}",
                    idx + 1,
                    pitch,
                    MAX_MIDI_PITCH
                )));
            }
            if idx > 0 && *pitch <= open_pitches[idx - 1] {
                return Err(StrumSpecError::InvalidTuning(format!(
                    "空弦音高必须从低音弦到高音弦严格递增，第 {} 弦音高 {} 不高于前一弦 {}",
                    idx + 1,
                    pitch,
                    open_pitches[idx - 1]
                )));
            }
        }
        Ok(Self { open_pitches })
    }

    pub fn open_pitch(&self, string_index: u8) -> Result<u8, StrumSpecError> {
        let idx = usize::from(string_index);
        self.open_pitches.get(idx).copied().ok_or_else(|| {
            StrumSpecError::InvalidTuning(format!("弦索引超出范围（0..=5）：{}", string_index))
        })
    }

    pub fn open_pitches(&self) -> &[u8; STRING_COUNT] {
        &self.open_pitches
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StrumDirection {
    Down,
    Up,
    MutedDown,
    MutedUp,
    Rake,
}

impl StrumDirection {
    pub fn is_ascending_strings(self) -> bool {
        matches!(self, Self::Down | Self::MutedDown | Self::Rake)
    }

    pub fn is_muted(self) -> bool {
        matches!(self, Self::MutedDown | Self::MutedUp)
    }

    pub fn is_upstroke(self) -> bool {
        matches!(self, Self::Up | Self::MutedUp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimingCurveShape {
    Linear,
    EaseIn,
    EaseOut,
    SCurve,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumTimingSpec {
    pub spread_ticks: u32,
    pub min_step_ticks: u32,
    pub swing_ratio: f64,
    pub humanize_jitter_ticks: i32,
    pub curve_shape: TimingCurveShape,
}

impl StrumTimingSpec {
    pub fn new(
        spread_ticks: u32,
        min_step_ticks: u32,
        swing_ratio: f64,
        humanize_jitter_ticks: i32,
        curve_shape: TimingCurveShape,
    ) -> Result<Self, StrumSpecError> {
        if spread_ticks == 0 {
            return Err(StrumSpecError::InvalidTimingSpec(
                "扫弦总展开时值必须大于 0".to_string(),
            ));
        }
        if !swing_ratio.is_finite() || !(0.0..=1.0).contains(&swing_ratio) {
            return Err(StrumSpecError::InvalidTimingSpec(
                "摇摆比例必须为 0.0 到 1.0 之间的有限数值".to_string(),
            ));
        }
        if humanize_jitter_ticks < 0 {
            return Err(StrumSpecError::InvalidTimingSpec(
                "人性化抖动时值不能为负数".to_string(),
            ));
        }
        Ok(Self {
            spread_ticks,
            min_step_ticks,
            swing_ratio,
            humanize_jitter_ticks,
            curve_shape,
        })
    }

    pub fn default_acoustic() -> Self {
        Self {
            spread_ticks: 60,
            min_step_ticks: 4,
            swing_ratio: 0.5,
            humanize_jitter_ticks: 2,
            curve_shape: TimingCurveShape::EaseOut,
        }
    }

    pub fn compute_offsets(
        &self,
        active_count: usize,
        seed: u64,
    ) -> Result<Vec<u32>, StrumSpecError> {
        if active_count == 0 {
            return Ok(Vec::new());
        }
        if active_count == 1 {
            return Ok(vec![0]);
        }
        let max_possible_spread = self.spread_ticks.max(
            self.min_step_ticks
                .saturating_mul((active_count - 1) as u32),
        );
        let denom = (active_count - 1) as f64;
        let mut offsets: Vec<u32> = Vec::with_capacity(active_count);
        for step in 0..active_count {
            let t = (step as f64) / denom;
            let shaped = apply_timing_curve(t, self.curve_shape);
            let swing_shift = if step > 0 && step + 1 < active_count {
                let parity = if step % 2 == 1 { 1.0 } else { -1.0 };
                (self.swing_ratio - 0.5) * 0.25 * parity
            } else {
                0.0
            };
            let warped = (shaped + swing_shift).clamp(0.0, 1.0);
            let base = (warped * max_possible_spread as f64).round() as i64;
            let jitter = if self.humanize_jitter_ticks > 0 && step > 0 {
                deterministic_jitter(seed, step as u64, self.humanize_jitter_ticks) as i64
            } else {
                0
            };
            let raw = (base + jitter).max(0) as u32;
            let clamped = if step == 0 {
                0
            } else {
                let prev = offsets[step - 1];
                let min_allowed = prev.saturating_add(self.min_step_ticks);
                raw.max(min_allowed)
            };
            offsets.push(clamped);
        }
        Ok(offsets)
    }
}

fn apply_timing_curve(t: f64, shape: TimingCurveShape) -> f64 {
    let x = t.clamp(0.0, 1.0);
    match shape {
        TimingCurveShape::Linear => x,
        TimingCurveShape::EaseIn => x * x,
        TimingCurveShape::EaseOut => 1.0 - (1.0 - x) * (1.0 - x),
        TimingCurveShape::SCurve => x * x * (3.0 - 2.0 * x),
    }
}

fn deterministic_jitter(seed: u64, step: u64, amplitude: i32) -> i32 {
    if amplitude <= 0 {
        return 0;
    }
    let mixed = seed
        .wrapping_mul(6364136223846793005)
        .wrapping_add(step.wrapping_mul(1442695040888963407))
        .wrapping_add(1);
    let span = (amplitude as u64).saturating_mul(2).saturating_add(1);
    let bucket = (mixed >> 16) % span;
    bucket as i32 - amplitude
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FretPosition {
    pub string_index: u8,
    pub fret: u8,
    pub finger: u8,
    pub midi_pitch: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FingeringConstraint {
    pub min_fret: u8,
    pub max_fret: u8,
    pub max_fret_span: u8,
    pub preferred_position_fret: u8,
    pub allow_open_strings: bool,
    pub barre_allowed: bool,
}

impl FingeringConstraint {
    pub fn standard_open() -> Self {
        Self {
            min_fret: 0,
            max_fret: 12,
            max_fret_span: 4,
            preferred_position_fret: 1,
            allow_open_strings: true,
            barre_allowed: true,
        }
    }

    pub fn validate(&self) -> Result<(), StrumSpecError> {
        if self.max_fret > MAX_FRET_LIMIT {
            return Err(StrumSpecError::InvalidFingeringConstraint(format!(
                "最高品位 {} 超出上限 {}",
                self.max_fret, MAX_FRET_LIMIT
            )));
        }
        if self.min_fret > self.max_fret {
            return Err(StrumSpecError::InvalidFingeringConstraint(format!(
                "最低品位 {} 不能大于最高品位 {}",
                self.min_fret, self.max_fret
            )));
        }
        if self.max_fret_span == 0 {
            return Err(StrumSpecError::InvalidFingeringConstraint(
                "最大跨品宽度必须大于 0".to_string(),
            ));
        }
        if self.preferred_position_fret > self.max_fret {
            return Err(StrumSpecError::InvalidFingeringConstraint(format!(
                "首选把位 {} 不能大于最高品位 {}",
                self.preferred_position_fret, self.max_fret
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChordVoicing {
    pub assignments: BTreeMap<u8, FretPosition>,
    pub muted_strings: BTreeSet<u8>,
    pub base_fret: u8,
    pub fret_span: u8,
    pub barre_fret: Option<u8>,
}

impl ChordVoicing {
    pub fn active_string_indices(&self, direction: StrumDirection) -> Vec<u8> {
        let mut indices: Vec<u8> = self.assignments.keys().copied().collect();
        if !direction.is_ascending_strings() {
            indices.reverse();
        }
        indices
    }
}

pub fn allocate_voicing(
    tuning: &GuitarTuning,
    target_pitch_classes: &BTreeSet<u8>,
    constraint: &FingeringConstraint,
) -> Result<ChordVoicing, StrumSpecError> {
    constraint.validate()?;
    if target_pitch_classes.is_empty() {
        return Err(StrumSpecError::EmptyPitchClasses);
    }
    for pc in target_pitch_classes {
        if *pc >= 12 {
            return Err(StrumSpecError::InvalidPitchClass(*pc));
        }
    }

    let mut assignments: BTreeMap<u8, FretPosition> = BTreeMap::new();
    let mut muted_strings: BTreeSet<u8> = BTreeSet::new();
    let mut fretted_values: Vec<u8> = Vec::new();
    let mut covered_pcs: BTreeSet<u8> = BTreeSet::new();

    let mut candidates_per_string: Vec<(u8, Vec<(u8, u8)>)> = Vec::with_capacity(STRING_COUNT);
    for string_idx in 0u8..(STRING_COUNT as u8) {
        let open_pitch = tuning.open_pitch(string_idx)?;
        let mut string_cands = Vec::new();
        for fret in 0..=constraint.max_fret {
            if fret == 0 && !constraint.allow_open_strings {
                continue;
            }
            if fret > 0 && fret < constraint.min_fret {
                continue;
            }
            let pitch = open_pitch.saturating_add(fret);
            if pitch > MAX_MIDI_PITCH {
                continue;
            }
            let pc = pitch % 12;
            if target_pitch_classes.contains(&pc) {
                string_cands.push((fret, pitch));
            }
        }
        string_cands.sort_by_key(|(fret, _)| {
            let open_bonus = if *fret == 0 && constraint.allow_open_strings {
                0u8
            } else {
                1u8
            };
            let dist = (*fret).abs_diff(constraint.preferred_position_fret);
            (open_bonus, dist, *fret)
        });
        candidates_per_string.push((string_idx, string_cands));
    }

    for (string_idx, cands) in candidates_per_string {
        let mut chosen: Option<(u8, u8)> = None;
        for (fret, pitch) in cands {
            if !fits_fret_span(&fretted_values, fret, constraint.max_fret_span) {
                continue;
            }
            let pc = pitch % 12;
            if !covered_pcs.contains(&pc) {
                chosen = Some((fret, pitch));
                break;
            }
            if chosen.is_none() {
                chosen = Some((fret, pitch));
            }
        }
        match chosen {
            Some((fret, pitch)) => {
                if fret > 0 {
                    fretted_values.push(fret);
                }
                covered_pcs.insert(pitch % 12);
                assignments.insert(
                    string_idx,
                    FretPosition {
                        string_index: string_idx,
                        fret,
                        finger: 0,
                        midi_pitch: pitch,
                    },
                );
            }
            None => {
                muted_strings.insert(string_idx);
            }
        }
    }

    if assignments.is_empty() {
        return Err(StrumSpecError::UnsatisfiableVoicing(
            "没有任何琴弦能匹配目标音级".to_string(),
        ));
    }
    if covered_pcs.len() < target_pitch_classes.len()
        && assignments.len() < target_pitch_classes.len()
    {
        return Err(StrumSpecError::UnsatisfiableVoicing(
            "可用弦数不足以覆盖全部目标音级".to_string(),
        ));
    }

    let base_fret = fretted_values.iter().copied().min().unwrap_or(0);
    let max_used_fret = fretted_values.iter().copied().max().unwrap_or(0);
    let fret_span = max_used_fret.saturating_sub(base_fret);

    let base_fret_count = fretted_values
        .iter()
        .filter(|f| **f == base_fret && base_fret > 0)
        .count();
    let barre_fret = if constraint.barre_allowed && base_fret > 0 && base_fret_count >= 2 {
        Some(base_fret)
    } else {
        None
    };

    for pos in assignments.values_mut() {
        pos.finger = if pos.fret == 0 {
            0
        } else if Some(pos.fret) == barre_fret {
            1
        } else {
            let rel = pos.fret.saturating_sub(base_fret);
            (rel + 1).clamp(1, 4)
        };
    }

    Ok(ChordVoicing {
        assignments,
        muted_strings,
        base_fret,
        fret_span,
        barre_fret,
    })
}

fn fits_fret_span(existing_fretted: &[u8], candidate_fret: u8, max_span: u8) -> bool {
    if candidate_fret == 0 || existing_fretted.is_empty() {
        return true;
    }
    let min_f = existing_fretted
        .iter()
        .copied()
        .min()
        .unwrap_or(candidate_fret)
        .min(candidate_fret);
    let max_f = existing_fretted
        .iter()
        .copied()
        .max()
        .unwrap_or(candidate_fret)
        .max(candidate_fret);
    max_f.saturating_sub(min_f) <= max_span
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VelocityCurveKind {
    Constant,
    Crescendo,
    Decrescendo,
    AccentFirst,
    AccentLast,
    Arch,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VelocityCurveSpec {
    pub base_velocity: u8,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub curve_kind: VelocityCurveKind,
    pub gamma: f64,
    pub upstroke_bias: i16,
    pub muted_velocity_cap: u8,
}

impl VelocityCurveSpec {
    pub fn new(
        base_velocity: u8,
        min_velocity: u8,
        max_velocity: u8,
        curve_kind: VelocityCurveKind,
        gamma: f64,
        upstroke_bias: i16,
        muted_velocity_cap: u8,
    ) -> Result<Self, StrumSpecError> {
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&base_velocity) {
            return Err(StrumSpecError::InvalidVelocitySpec(format!(
                "基准力度 {} 必须在 1..=127 之间",
                base_velocity
            )));
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&min_velocity)
            || !(MIN_VELOCITY..=MAX_VELOCITY).contains(&max_velocity)
        {
            return Err(StrumSpecError::InvalidVelocitySpec(
                "最小与最大力度必须在 1..=127 之间".to_string(),
            ));
        }
        if min_velocity > max_velocity {
            return Err(StrumSpecError::InvalidVelocitySpec(format!(
                "最小力度 {} 不能大于最大力度 {}",
                min_velocity, max_velocity
            )));
        }
        if !gamma.is_finite() || !(0.25..=4.0).contains(&gamma) {
            return Err(StrumSpecError::InvalidVelocitySpec(
                "曲线指数 gamma 必须为 0.25 到 4.0 之间的有限数值".to_string(),
            ));
        }
        if !(-40..=40).contains(&upstroke_bias) {
            return Err(StrumSpecError::InvalidVelocitySpec(format!(
                "上扫力度偏置 {} 必须在 -40..=40 之间",
                upstroke_bias
            )));
        }
        if !(MIN_VELOCITY..=MAX_VELOCITY).contains(&muted_velocity_cap) {
            return Err(StrumSpecError::InvalidVelocitySpec(format!(
                "制音力度上限 {} 必须在 1..=127 之间",
                muted_velocity_cap
            )));
        }
        Ok(Self {
            base_velocity,
            min_velocity,
            max_velocity,
            curve_kind,
            gamma,
            upstroke_bias,
            muted_velocity_cap,
        })
    }

    pub fn default_crescendo() -> Self {
        Self {
            base_velocity: 92,
            min_velocity: 62,
            max_velocity: 112,
            curve_kind: VelocityCurveKind::Crescendo,
            gamma: 1.0,
            upstroke_bias: -8,
            muted_velocity_cap: 72,
        }
    }

    pub fn evaluate_velocity(
        &self,
        step_index: usize,
        total_steps: usize,
        direction: StrumDirection,
    ) -> u8 {
        if total_steps == 0 {
            return self
                .base_velocity
                .clamp(self.min_velocity, self.max_velocity);
        }
        let norm = if total_steps == 1 {
            0.5
        } else {
            (step_index.min(total_steps - 1) as f64) / ((total_steps - 1) as f64)
        };
        let shaped = norm.clamp(0.0, 1.0).powf(self.gamma);
        let range = f64::from(self.max_velocity.saturating_sub(self.min_velocity));
        let raw_f = match self.curve_kind {
            VelocityCurveKind::Constant => f64::from(self.base_velocity),
            VelocityCurveKind::Crescendo => f64::from(self.min_velocity) + range * shaped,
            VelocityCurveKind::Decrescendo => f64::from(self.max_velocity) - range * shaped,
            VelocityCurveKind::AccentFirst => {
                if step_index == 0 {
                    f64::from(self.max_velocity)
                } else {
                    f64::from(self.base_velocity)
                }
            }
            VelocityCurveKind::AccentLast => {
                if step_index + 1 >= total_steps {
                    f64::from(self.max_velocity)
                } else {
                    f64::from(self.base_velocity)
                }
            }
            VelocityCurveKind::Arch => {
                let arch = 1.0 - (2.0 * norm - 1.0).abs();
                f64::from(self.min_velocity) + range * arch.clamp(0.0, 1.0).powf(self.gamma)
            }
        };
        let biased = if direction.is_upstroke() {
            raw_f.round() as i16 + self.upstroke_bias
        } else {
            raw_f.round() as i16
        };
        let cap = if direction.is_muted() {
            self.muted_velocity_cap.min(self.max_velocity)
        } else {
            self.max_velocity
        };
        biased.clamp(i16::from(MIN_VELOCITY), i16::from(cap)) as u8
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumEvent {
    pub string_index: u8,
    pub fret: u8,
    pub finger: u8,
    pub midi_pitch: u8,
    pub onset_offset_ticks: u32,
    pub velocity: u8,
    pub muted: bool,
    pub stroke_order: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumPlan {
    pub direction: StrumDirection,
    pub events: Vec<StrumEvent>,
    pub total_spread_ticks: u32,
    pub voicing_span: u8,
    pub used_strings: BTreeSet<u8>,
    pub muted_strings: BTreeSet<u8>,
    pub accent_string: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrumPlanSummary {
    pub event_count: usize,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub min_onset_ticks: u32,
    pub max_onset_ticks: u32,
    pub lowest_pitch: u8,
    pub highest_pitch: u8,
    pub voicing_span: u8,
}

pub fn plan_strum(
    voicing: &ChordVoicing,
    direction: StrumDirection,
    timing: &StrumTimingSpec,
    velocity_curve: &VelocityCurveSpec,
    seed: u64,
) -> Result<StrumPlan, StrumSpecError> {
    let ordered_strings = voicing.active_string_indices(direction);
    if ordered_strings.is_empty() {
        return Err(StrumSpecError::UnsatisfiableVoicing(
            "指法方案不包含可扫弦的有效琴弦".to_string(),
        ));
    }
    let offsets = timing.compute_offsets(ordered_strings.len(), seed)?;
    let mut events = Vec::with_capacity(ordered_strings.len());
    let mut used_strings = BTreeSet::new();
    let mut accent_string: Option<u8> = None;
    let mut best_vel: u8 = 0;

    for (order_idx, string_idx) in ordered_strings.iter().enumerate() {
        let pos = voicing.assignments.get(string_idx).ok_or_else(|| {
            StrumSpecError::UnsatisfiableVoicing(format!("缺少第 {} 弦的指法映射", string_idx + 1))
        })?;
        let velocity =
            velocity_curve.evaluate_velocity(order_idx, ordered_strings.len(), direction);
        if velocity >= best_vel {
            best_vel = velocity;
            accent_string = Some(*string_idx);
        }
        used_strings.insert(*string_idx);
        events.push(StrumEvent {
            string_index: pos.string_index,
            fret: pos.fret,
            finger: pos.finger,
            midi_pitch: pos.midi_pitch,
            onset_offset_ticks: offsets[order_idx],
            velocity,
            muted: direction.is_muted(),
            stroke_order: order_idx as u8,
        });
    }

    let total_spread_ticks = events.last().map(|ev| ev.onset_offset_ticks).unwrap_or(0);
    Ok(StrumPlan {
        direction,
        events,
        total_spread_ticks,
        voicing_span: voicing.fret_span,
        used_strings,
        muted_strings: voicing.muted_strings.clone(),
        accent_string,
    })
}

pub fn summarize_plan(plan: &StrumPlan) -> Result<StrumPlanSummary, StrumSpecError> {
    if plan.events.is_empty() {
        return Err(StrumSpecError::UnsatisfiableVoicing(
            "扫弦计划中没有可汇总的事件".to_string(),
        ));
    }
    let mut min_vel = MAX_VELOCITY;
    let mut max_vel = MIN_VELOCITY;
    let mut min_onset = u32::MAX;
    let mut max_onset = 0u32;
    let mut lowest_pitch = MAX_MIDI_PITCH;
    let mut highest_pitch = 0u8;
    for ev in &plan.events {
        min_vel = min_vel.min(ev.velocity);
        max_vel = max_vel.max(ev.velocity);
        min_onset = min_onset.min(ev.onset_offset_ticks);
        max_onset = max_onset.max(ev.onset_offset_ticks);
        lowest_pitch = lowest_pitch.min(ev.midi_pitch);
        highest_pitch = highest_pitch.max(ev.midi_pitch);
    }
    Ok(StrumPlanSummary {
        event_count: plan.events.len(),
        min_velocity: min_vel,
        max_velocity: max_vel,
        min_onset_ticks: min_onset,
        max_onset_ticks: max_onset,
        lowest_pitch,
        highest_pitch,
        voicing_span: plan.voicing_span,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumPatternStep {
    pub start_tick: u32,
    pub direction: StrumDirection,
    pub pitch_classes: BTreeSet<u8>,
    pub velocity_curve: VelocityCurveSpec,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumPatternSpec {
    pub steps: Vec<StrumPatternStep>,
    pub timing: StrumTimingSpec,
    pub constraint: FingeringConstraint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledStrumNote {
    pub absolute_tick: u32,
    pub string_index: u8,
    pub fret: u8,
    pub finger: u8,
    pub midi_pitch: u8,
    pub velocity: u8,
    pub muted: bool,
    pub direction: StrumDirection,
}

impl StrumPatternSpec {
    pub fn render_notes(
        &self,
        tuning: &GuitarTuning,
        seed: u64,
    ) -> Result<Vec<ScheduledStrumNote>, StrumSpecError> {
        if self.steps.is_empty() {
            return Err(StrumSpecError::EmptyPattern);
        }
        let mut notes = Vec::new();
        let mut prev_start: Option<u32> = None;
        for (idx, step) in self.steps.iter().enumerate() {
            if let Some(prev) = prev_start {
                if step.start_tick < prev {
                    return Err(StrumSpecError::InvalidPatternStep(format!(
                        "第 {} 步起始时值 {} 小于前一步 {}",
                        idx + 1,
                        step.start_tick,
                        prev
                    )));
                }
            }
            prev_start = Some(step.start_tick);
            let voicing = allocate_voicing(tuning, &step.pitch_classes, &self.constraint)?;
            let plan = plan_strum(
                &voicing,
                step.direction,
                &self.timing,
                &step.velocity_curve,
                seed.wrapping_add(idx as u64),
            )?;
            for ev in plan.events {
                notes.push(ScheduledStrumNote {
                    absolute_tick: step.start_tick.saturating_add(ev.onset_offset_ticks),
                    string_index: ev.string_index,
                    fret: ev.fret,
                    finger: ev.finger,
                    midi_pitch: ev.midi_pitch,
                    velocity: ev.velocity,
                    muted: ev.muted,
                    direction: step.direction,
                });
            }
        }
        notes.sort_by_key(|n| (n.absolute_tick, n.string_index));
        Ok(notes)
    }
}

#[cfg(test)]
mod tests;
