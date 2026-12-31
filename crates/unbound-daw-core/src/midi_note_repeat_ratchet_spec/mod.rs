use std::error::Error;
use std::fmt;

const DEFAULT_PPQ: u64 = 960;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_PITCH: u8 = 127;
const MIN_NOTE_VELOCITY: u8 = 1;
const MAX_NOTE_VELOCITY: u8 = 127;
const MIN_GATE_PERCENT: f64 = 1.0;
const MAX_GATE_PERCENT: f64 = 200.0;
const OVERLAP_LIMIT_GATE_PERCENT: f64 = 100.0;
const DEFAULT_GATE_PERCENT: f64 = 85.0;
const MIN_RATCHET_FACTOR: f64 = 1.0;
const MAX_RATCHET_FACTOR: f64 = 8.0;
const MIN_EXPANSION_LIMIT: usize = 1;
const DEFAULT_MAX_EXPANSIONS: usize = 1_024;
const HARD_MAX_EXPANSIONS: usize = 4_096;

#[derive(Debug, Clone, PartialEq)]
pub enum NoteRepeatSpecError {
    InvalidChannel,
    InvalidPitch,
    InvalidVelocity,
    InvalidSourceDuration,
    InvalidPpq,
    InvalidDivisionResolution,
    InvalidAccentBounds,
    InvalidGatePolicy,
    InvalidRatchetCount,
    InvalidRatchetFactor,
    RatchetDurationTooShort,
    InvalidMaxExpansionLimit,
    ExpansionLimitExceeded,
}

impl NoteRepeatSpecError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidChannel => "MIDI 通道超出范围（有效值为 0 至 15）",
            Self::InvalidPitch => "MIDI 音高超出范围（有效值为 0 至 127）",
            Self::InvalidVelocity => "MIDI 力度超出范围（有效值为 1 至 127）",
            Self::InvalidSourceDuration => "源音符时值必须大于 0 tick",
            Self::InvalidPpq => "时间基准 PPQ 必须大于 0",
            Self::InvalidDivisionResolution => "当前 PPQ 无法无损表达该节拍分度",
            Self::InvalidAccentBounds => "力度强调区间无效（须满足 1 <= 下限 <= 上限 <= 127）",
            Self::InvalidGatePolicy => "门长百分比策略参数无效（须为有限值且边界合法）",
            Self::InvalidRatchetCount => "棘轮分段数量必须至少为 1",
            Self::InvalidRatchetFactor => {
                "棘轮加减速因子必须是有限数值且位于大于 1.0 至 8.0 范围内"
            }
            Self::RatchetDurationTooShort => "源音符时值不足以容纳全部棘轮音符",
            Self::InvalidMaxExpansionLimit => "最大展开数上限无效（有效值为 1 至 4096）",
            Self::ExpansionLimitExceeded => "展开音符数量超过最大安全上限",
        }
    }
}

impl fmt::Display for NoteRepeatSpecError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.message())
    }
}

impl Error for NoteRepeatSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BeatDivision {
    Whole,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
    ThirtySecondTriplet,
}

impl BeatDivision {
    pub fn is_triplet(self) -> bool {
        matches!(
            self,
            Self::QuarterTriplet
                | Self::EighthTriplet
                | Self::SixteenthTriplet
                | Self::ThirtySecondTriplet
        )
    }

    pub fn ticks(self, ppq: u64) -> Result<u64, NoteRepeatSpecError> {
        if ppq == 0 {
            return Err(NoteRepeatSpecError::InvalidPpq);
        }
        let (num, den): (u64, u64) = match self {
            Self::Whole => (4, 1),
            Self::Half => (2, 1),
            Self::Quarter => (1, 1),
            Self::Eighth => (1, 2),
            Self::Sixteenth => (1, 4),
            Self::ThirtySecond => (1, 8),
            Self::SixtyFourth => (1, 16),
            Self::QuarterTriplet => (2, 3),
            Self::EighthTriplet => (1, 3),
            Self::SixteenthTriplet => (1, 6),
            Self::ThirtySecondTriplet => (1, 12),
        };
        let scaled = ppq
            .checked_mul(num)
            .ok_or(NoteRepeatSpecError::InvalidDivisionResolution)?;
        if scaled % den != 0 {
            return Err(NoteRepeatSpecError::InvalidDivisionResolution);
        }
        let result = scaled / den;
        if result == 0 {
            return Err(NoteRepeatSpecError::InvalidDivisionResolution);
        }
        Ok(result)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RatchetCurve {
    Uniform,
    Accelerating { factor: f64 },
    Decelerating { factor: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccentRule {
    pub accent_every: usize,
    pub accent_velocity_delta: i16,
    pub secondary_every: usize,
    pub secondary_velocity_delta: i16,
    pub velocity_floor: u8,
    pub velocity_ceil: u8,
}

impl Default for AccentRule {
    fn default() -> Self {
        Self {
            accent_every: 4,
            accent_velocity_delta: 18,
            secondary_every: 2,
            secondary_velocity_delta: 8,
            velocity_floor: MIN_NOTE_VELOCITY,
            velocity_ceil: MAX_NOTE_VELOCITY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GatePolicy {
    pub gate_percent: f64,
    pub min_gate_percent: f64,
    pub max_gate_percent: f64,
    pub min_duration_ticks: u64,
    pub prevent_overlap: bool,
}

impl Default for GatePolicy {
    fn default() -> Self {
        Self {
            gate_percent: DEFAULT_GATE_PERCENT,
            min_gate_percent: MIN_GATE_PERCENT,
            max_gate_percent: OVERLAP_LIMIT_GATE_PERCENT,
            min_duration_ticks: 1,
            prevent_overlap: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceMidiNote {
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteRepeatConfig {
    pub ppq: u64,
    pub division: BeatDivision,
    pub accent: AccentRule,
    pub gate: GatePolicy,
    pub max_expansions: usize,
}

impl Default for NoteRepeatConfig {
    fn default() -> Self {
        Self {
            ppq: DEFAULT_PPQ,
            division: BeatDivision::Sixteenth,
            accent: AccentRule::default(),
            gate: GatePolicy::default(),
            max_expansions: DEFAULT_MAX_EXPANSIONS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RatchetConfig {
    pub count: usize,
    pub curve: RatchetCurve,
    pub accent: AccentRule,
    pub gate: GatePolicy,
    pub max_expansions: usize,
}

impl Default for RatchetConfig {
    fn default() -> Self {
        Self {
            count: 4,
            curve: RatchetCurve::Uniform,
            accent: AccentRule::default(),
            gate: GatePolicy::default(),
            max_expansions: DEFAULT_MAX_EXPANSIONS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExpandedMidiNote {
    pub step_index: usize,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub step_span_ticks: u64,
    pub channel: u8,
    pub pitch: u8,
    pub velocity: u8,
    pub is_accented: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExpansionReport {
    pub notes: Vec<ExpandedMidiNote>,
    pub clamped_gate_percent: f64,
    pub was_gate_clamped: bool,
    pub total_span_ticks: u64,
    pub max_expansions_applied: usize,
}

fn validate_source_note(note: &SourceMidiNote) -> Result<(), NoteRepeatSpecError> {
    if note.channel > MAX_MIDI_CHANNEL {
        return Err(NoteRepeatSpecError::InvalidChannel);
    }
    if note.pitch > MAX_MIDI_PITCH {
        return Err(NoteRepeatSpecError::InvalidPitch);
    }
    if !(MIN_NOTE_VELOCITY..=MAX_NOTE_VELOCITY).contains(&note.velocity) {
        return Err(NoteRepeatSpecError::InvalidVelocity);
    }
    if note.duration_ticks == 0 {
        return Err(NoteRepeatSpecError::InvalidSourceDuration);
    }
    Ok(())
}

fn validate_accent_rule(rule: &AccentRule) -> Result<(), NoteRepeatSpecError> {
    if rule.velocity_floor < MIN_NOTE_VELOCITY
        || rule.velocity_ceil > MAX_NOTE_VELOCITY
        || rule.velocity_floor > rule.velocity_ceil
    {
        return Err(NoteRepeatSpecError::InvalidAccentBounds);
    }
    Ok(())
}

fn validate_max_expansions(limit: usize) -> Result<usize, NoteRepeatSpecError> {
    if !(MIN_EXPANSION_LIMIT..=HARD_MAX_EXPANSIONS).contains(&limit) {
        return Err(NoteRepeatSpecError::InvalidMaxExpansionLimit);
    }
    Ok(limit)
}

fn validate_ratchet_curve(curve: RatchetCurve) -> Result<(), NoteRepeatSpecError> {
    match curve {
        RatchetCurve::Uniform => Ok(()),
        RatchetCurve::Accelerating { factor } | RatchetCurve::Decelerating { factor } => {
            if !factor.is_finite() || factor <= MIN_RATCHET_FACTOR || factor > MAX_RATCHET_FACTOR {
                return Err(NoteRepeatSpecError::InvalidRatchetFactor);
            }
            Ok(())
        }
    }
}

pub fn clamp_gate_percent(policy: &GatePolicy) -> Result<(f64, bool), NoteRepeatSpecError> {
    if !policy.gate_percent.is_finite()
        || !policy.min_gate_percent.is_finite()
        || !policy.max_gate_percent.is_finite()
        || policy.min_duration_ticks == 0
    {
        return Err(NoteRepeatSpecError::InvalidGatePolicy);
    }
    if policy.min_gate_percent < MIN_GATE_PERCENT
        || policy.max_gate_percent > MAX_GATE_PERCENT
        || policy.min_gate_percent > policy.max_gate_percent
    {
        return Err(NoteRepeatSpecError::InvalidGatePolicy);
    }
    let effective_max = if policy.prevent_overlap {
        policy.max_gate_percent.min(OVERLAP_LIMIT_GATE_PERCENT)
    } else {
        policy.max_gate_percent
    };
    let effective_min = policy.min_gate_percent.min(effective_max);
    let clamped = policy.gate_percent.clamp(effective_min, effective_max);
    let was_clamped = (clamped - policy.gate_percent).abs() > 1e-9;
    Ok((clamped, was_clamped))
}

pub fn compute_step_velocity(
    base_velocity: u8,
    step_index: usize,
    rule: &AccentRule,
) -> Result<u8, NoteRepeatSpecError> {
    if !(MIN_NOTE_VELOCITY..=MAX_NOTE_VELOCITY).contains(&base_velocity) {
        return Err(NoteRepeatSpecError::InvalidVelocity);
    }
    validate_accent_rule(rule)?;
    let delta = if rule.accent_every > 0 && step_index % rule.accent_every == 0 {
        rule.accent_velocity_delta
    } else if rule.secondary_every > 0 && step_index % rule.secondary_every == 0 {
        rule.secondary_velocity_delta
    } else {
        0
    };
    let raw = i16::from(base_velocity).saturating_add(delta);
    let bounded = raw.clamp(
        i16::from(rule.velocity_floor),
        i16::from(rule.velocity_ceil),
    );
    Ok(bounded as u8)
}

fn is_primary_accent(step_index: usize, rule: &AccentRule) -> bool {
    rule.accent_every > 0 && step_index % rule.accent_every == 0
}

fn apply_gate_duration(step_span: u64, clamped_gate_percent: f64, policy: &GatePolicy) -> u64 {
    let raw = (step_span as f64 * (clamped_gate_percent / 100.0)).round() as u64;
    let floored = raw.max(policy.min_duration_ticks).max(1);
    if policy.prevent_overlap {
        floored.min(step_span.max(1))
    } else {
        floored
    }
}

fn distribute_ratchet_spans(
    total_duration: u64,
    count: usize,
    curve: RatchetCurve,
) -> Result<Vec<u64>, NoteRepeatSpecError> {
    let count_u64 =
        u64::try_from(count).map_err(|_| NoteRepeatSpecError::ExpansionLimitExceeded)?;
    if total_duration < count_u64 {
        return Err(NoteRepeatSpecError::RatchetDurationTooShort);
    }

    if count == 1 {
        return Ok(vec![total_duration]);
    }

    if matches!(curve, RatchetCurve::Uniform) {
        let base = total_duration / count_u64;
        let remainder = total_duration % count_u64;
        let mut spans = Vec::with_capacity(count);
        for idx in 0..count {
            let extra = if (idx as u64) < remainder { 1 } else { 0 };
            spans.push(base + extra);
        }
        return Ok(spans);
    }

    let (factor, accelerating) = match curve {
        RatchetCurve::Accelerating { factor } => (factor, true),
        RatchetCurve::Decelerating { factor } => (factor, false),
        RatchetCurve::Uniform => (1.0, false),
    };

    let denom = (count - 1) as f64;
    let mut weights = Vec::with_capacity(count);
    let mut weight_sum = 0.0f64;
    for idx in 0..count {
        let progress = idx as f64 / denom;
        let weight = if accelerating {
            factor.powf(1.0 - progress)
        } else {
            factor.powf(progress)
        };
        weights.push(weight);
        weight_sum += weight;
    }

    let remaining_pool = total_duration - count_u64;
    let mut spans = Vec::with_capacity(count);
    let mut remainders = Vec::with_capacity(count);
    let mut assigned = 0u64;
    for (idx, weight) in weights.iter().enumerate() {
        let exact = remaining_pool as f64 * (*weight / weight_sum);
        let floor_val = exact.floor() as u64;
        let frac = exact - floor_val as f64;
        spans.push(1 + floor_val);
        remainders.push((idx, frac));
        assigned = assigned.saturating_add(floor_val);
    }

    let mut leftover = remaining_pool.saturating_sub(assigned);
    remainders.sort_by(|left, right| right.1.total_cmp(&left.1));
    let mut cursor = 0usize;
    while leftover > 0 {
        let idx = remainders[cursor % count].0;
        spans[idx] = spans[idx].saturating_add(1);
        leftover -= 1;
        cursor += 1;
    }

    Ok(spans)
}

pub fn expand_note_repeat(
    note: &SourceMidiNote,
    config: &NoteRepeatConfig,
) -> Result<ExpansionReport, NoteRepeatSpecError> {
    validate_source_note(note)?;
    validate_accent_rule(&config.accent)?;
    let max_limit = validate_max_expansions(config.max_expansions)?;
    let (clamped_gate_percent, was_gate_clamped) = clamp_gate_percent(&config.gate)?;
    let step_ticks = config.division.ticks(config.ppq)?;

    let full_steps = note.duration_ticks / step_ticks;
    let tail_ticks = note.duration_ticks % step_ticks;
    let total_steps_u64 = if tail_ticks > 0 {
        full_steps
            .checked_add(1)
            .ok_or(NoteRepeatSpecError::ExpansionLimitExceeded)?
    } else {
        full_steps
    };
    let total_steps = usize::try_from(total_steps_u64)
        .map_err(|_| NoteRepeatSpecError::ExpansionLimitExceeded)?;
    if total_steps > max_limit {
        return Err(NoteRepeatSpecError::ExpansionLimitExceeded);
    }

    let mut notes = Vec::with_capacity(total_steps);
    let mut cursor = note.start_tick;
    let mut total_span_ticks = 0u64;
    for step_index in 0..total_steps {
        let span = if step_index + 1 == total_steps && tail_ticks > 0 {
            tail_ticks
        } else {
            step_ticks
        };
        let duration_ticks = apply_gate_duration(span, clamped_gate_percent, &config.gate);
        let velocity = compute_step_velocity(note.velocity, step_index, &config.accent)?;
        let is_accented = is_primary_accent(step_index, &config.accent);
        notes.push(ExpandedMidiNote {
            step_index,
            start_tick: cursor,
            duration_ticks,
            step_span_ticks: span,
            channel: note.channel,
            pitch: note.pitch,
            velocity,
            is_accented,
        });
        cursor = cursor.saturating_add(span);
        total_span_ticks = total_span_ticks.saturating_add(span);
    }

    Ok(ExpansionReport {
        notes,
        clamped_gate_percent,
        was_gate_clamped,
        total_span_ticks,
        max_expansions_applied: max_limit,
    })
}

pub fn expand_ratchet(
    note: &SourceMidiNote,
    config: &RatchetConfig,
) -> Result<ExpansionReport, NoteRepeatSpecError> {
    validate_source_note(note)?;
    validate_accent_rule(&config.accent)?;
    let max_limit = validate_max_expansions(config.max_expansions)?;
    let (clamped_gate_percent, was_gate_clamped) = clamp_gate_percent(&config.gate)?;
    validate_ratchet_curve(config.curve)?;

    if config.count == 0 {
        return Err(NoteRepeatSpecError::InvalidRatchetCount);
    }
    if config.count > max_limit {
        return Err(NoteRepeatSpecError::ExpansionLimitExceeded);
    }

    let spans = distribute_ratchet_spans(note.duration_ticks, config.count, config.curve)?;
    let mut notes = Vec::with_capacity(spans.len());
    let mut cursor = note.start_tick;
    let mut total_span_ticks = 0u64;
    for (step_index, span) in spans.into_iter().enumerate() {
        let duration_ticks = apply_gate_duration(span, clamped_gate_percent, &config.gate);
        let velocity = compute_step_velocity(note.velocity, step_index, &config.accent)?;
        let is_accented = is_primary_accent(step_index, &config.accent);
        notes.push(ExpandedMidiNote {
            step_index,
            start_tick: cursor,
            duration_ticks,
            step_span_ticks: span,
            channel: note.channel,
            pitch: note.pitch,
            velocity,
            is_accented,
        });
        cursor = cursor.saturating_add(span);
        total_span_ticks = total_span_ticks.saturating_add(span);
    }

    Ok(ExpansionReport {
        notes,
        clamped_gate_percent,
        was_gate_clamped,
        total_span_ticks,
        max_expansions_applied: max_limit,
    })
}

#[cfg(test)]
mod tests;
