use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_FLAM_OFFSET_MS: f64 = 22.0;
const DEFAULT_FLAM_VELOCITY_RATIO: f64 = 0.58;
const DEFAULT_DRAG_STEP_MS: f64 = 30.0;
const DEFAULT_DRAG_VELOCITY_RATIO: f64 = 0.45;
const DEFAULT_DRAG_STEP_DECAY: f64 = 0.85;
const DEFAULT_RUFF_STEP_MS: f64 = 24.0;
const DEFAULT_RUFF_VELOCITY_RATIO: f64 = 0.42;
const DEFAULT_RUFF_STEP_DECAY: f64 = 0.82;
const DEFAULT_BUZZ_DECAY: f64 = 0.78;
const DEFAULT_BUZZ_FLOOR_RATIO: f64 = 0.18;
const DEFAULT_MIN_NOTE_GAP_MS: f64 = 6.0;
const DEFAULT_MIN_VELOCITY: u8 = 1;
const DEFAULT_MAX_VELOCITY: u8 = 127;
const MIN_GRACE_DURATION_TICKS: u64 = 1;
const MS_PER_MINUTE: f64 = 60_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左手",
            Self::Right => "右手",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OrnamentKind {
    Flam,
    Drag,
    Ruff,
    BuzzRoll { strokes: u8, span_ms: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryPolicy {
    DropBeforeZero,
    ClampToZero,
    ShiftPrimaryForward,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrnamentError {
    InvalidTempoBpm,
    InvalidPpq,
    InvalidVelocity { value: u8 },
    InvalidVelocityBounds { min: u8, max: u8 },
    InvalidOffsetMs,
    InvalidMinNoteGapMs,
    InvalidDecayFactor,
    InvalidBuzzStrokeCount { strokes: u8 },
    InvalidBuzzSpanMs,
    InvalidKeyMapping { instrument: String },
    EmptyInstrumentName,
    ZeroDuration,
}

impl fmt::Display for OrnamentError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTempoBpm => write!(f, "速度 BPM 必须为大于 0 的有限数值"),
            Self::InvalidPpq => write!(f, "PPQ 分辨率必须大于 0"),
            Self::InvalidVelocity { value } => {
                write!(f, "力度值超出 MIDI 合法范围 1..=127: {value}")
            }
            Self::InvalidVelocityBounds { min, max } => {
                write!(f, "力度上下限配置非法: min={min}, max={max}")
            }
            Self::InvalidOffsetMs => write!(f, "装饰音前置毫秒偏移必须为大于 0 的有限数值"),
            Self::InvalidMinNoteGapMs => write!(f, "最小音符间隔毫秒值必须为非负有限数值"),
            Self::InvalidDecayFactor => write!(f, "力度衰减比例必须位于 (0.0, 1.0] 区间内"),
            Self::InvalidBuzzStrokeCount { strokes } => {
                write!(f, "Buzz Roll 连击数必须位于 2..=32 区间内: {strokes}")
            }
            Self::InvalidBuzzSpanMs => write!(f, "Buzz Roll 展开总时长必须为大于 0 的有限数值"),
            Self::InvalidKeyMapping { instrument } => {
                write!(f, "鼓件键位映射超出 MIDI 0..=127 范围: {instrument}")
            }
            Self::EmptyInstrumentName => write!(f, "鼓件名称不能为空"),
            Self::ZeroDuration => write!(f, "主击音符时值必须大于 0 tick"),
        }
    }
}

impl Error for OrnamentError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandKeyMapping {
    pub instrument_name: String,
    pub primary_right_note: u8,
    pub primary_left_note: u8,
    pub grace_right_note: u8,
    pub grace_left_note: u8,
}

impl HandKeyMapping {
    pub fn new(
        instrument_name: impl Into<String>,
        primary_right_note: u8,
        primary_left_note: u8,
        grace_right_note: u8,
        grace_left_note: u8,
    ) -> Result<Self, OrnamentError> {
        let name = instrument_name.into();
        if name.trim().is_empty() {
            return Err(OrnamentError::EmptyInstrumentName);
        }
        if primary_right_note > 127
            || primary_left_note > 127
            || grace_right_note > 127
            || grace_left_note > 127
        {
            return Err(OrnamentError::InvalidKeyMapping { instrument: name });
        }
        Ok(Self {
            instrument_name: name,
            primary_right_note,
            primary_left_note,
            grace_right_note,
            grace_left_note,
        })
    }

    pub fn note_for(&self, hand: Hand, is_grace: bool) -> u8 {
        match (hand, is_grace) {
            (Hand::Right, false) => self.primary_right_note,
            (Hand::Left, false) => self.primary_left_note,
            (Hand::Right, true) => self.grace_right_note,
            (Hand::Left, true) => self.grace_left_note,
        }
    }

    pub fn standard_snare() -> Self {
        Self {
            instrument_name: "snare".to_string(),
            primary_right_note: 38,
            primary_left_note: 40,
            grace_right_note: 38,
            grace_left_note: 37,
        }
    }

    pub fn standard_tom_high() -> Self {
        Self {
            instrument_name: "tom_high".to_string(),
            primary_right_note: 50,
            primary_left_note: 48,
            grace_right_note: 50,
            grace_left_note: 48,
        }
    }

    pub fn standard_tom_floor() -> Self {
        Self {
            instrument_name: "tom_floor".to_string(),
            primary_right_note: 43,
            primary_left_note: 41,
            grace_right_note: 43,
            grace_left_note: 41,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandKeyRegistry {
    mappings: BTreeMap<String, HandKeyMapping>,
    fallback: HandKeyMapping,
}

impl Default for HandKeyRegistry {
    fn default() -> Self {
        Self::standard_kit()
    }
}

impl HandKeyRegistry {
    pub fn standard_kit() -> Self {
        let mut mappings = BTreeMap::new();
        let snare = HandKeyMapping::standard_snare();
        let tom_high = HandKeyMapping::standard_tom_high();
        let tom_floor = HandKeyMapping::standard_tom_floor();
        mappings.insert(snare.instrument_name.clone(), snare.clone());
        mappings.insert(tom_high.instrument_name.clone(), tom_high);
        mappings.insert(tom_floor.instrument_name.clone(), tom_floor);
        Self {
            mappings,
            fallback: snare,
        }
    }

    pub fn register(&mut self, mapping: HandKeyMapping) -> Result<(), OrnamentError> {
        if mapping.instrument_name.trim().is_empty() {
            return Err(OrnamentError::EmptyInstrumentName);
        }
        if mapping.primary_right_note > 127
            || mapping.primary_left_note > 127
            || mapping.grace_right_note > 127
            || mapping.grace_left_note > 127
        {
            return Err(OrnamentError::InvalidKeyMapping {
                instrument: mapping.instrument_name,
            });
        }
        self.mappings
            .insert(mapping.instrument_name.clone(), mapping);
        Ok(())
    }

    pub fn resolve(&self, instrument: &str) -> (&HandKeyMapping, bool) {
        match self.mappings.get(instrument) {
            Some(mapping) => (mapping, false),
            None => (&self.fallback, true),
        }
    }

    pub fn instrument_names(&self) -> Vec<String> {
        self.mappings.keys().cloned().collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimingGrid {
    pub bpm: f64,
    pub ppq: u32,
}

impl TimingGrid {
    pub fn new(bpm: f64, ppq: u32) -> Result<Self, OrnamentError> {
        if !bpm.is_finite() || bpm <= 0.0 {
            return Err(OrnamentError::InvalidTempoBpm);
        }
        if ppq == 0 {
            return Err(OrnamentError::InvalidPpq);
        }
        Ok(Self { bpm, ppq })
    }

    pub fn ms_per_tick(&self) -> f64 {
        MS_PER_MINUTE / (self.bpm * f64::from(self.ppq))
    }

    pub fn ms_to_ticks(&self, ms: f64) -> i64 {
        let ticks = (ms * self.bpm * f64::from(self.ppq)) / MS_PER_MINUTE;
        ticks.round() as i64
    }

    pub fn ms_to_positive_ticks(&self, ms: f64) -> u64 {
        if !ms.is_finite() || ms <= 0.0 {
            return 0;
        }
        let ticks = self.ms_to_ticks(ms);
        if ticks <= 1 { 1 } else { ticks as u64 }
    }

    pub fn ticks_to_ms(&self, ticks: i64) -> f64 {
        (ticks as f64) * self.ms_per_tick()
    }

    pub fn min_gap_ticks(&self, min_gap_ms: f64) -> u64 {
        if !min_gap_ms.is_finite() || min_gap_ms <= 0.0 {
            return 0;
        }
        let raw = (min_gap_ms / self.ms_per_tick()).ceil();
        if raw < 1.0 { 1 } else { raw as u64 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OrnamentSpec {
    pub flam_offset_ms: f64,
    pub flam_velocity_ratio: f64,
    pub drag_step_ms: f64,
    pub drag_velocity_ratio: f64,
    pub drag_step_decay: f64,
    pub ruff_step_ms: f64,
    pub ruff_velocity_ratio: f64,
    pub ruff_step_decay: f64,
    pub buzz_default_decay: f64,
    pub buzz_velocity_floor_ratio: f64,
    pub min_note_gap_ms: f64,
    pub min_velocity: u8,
    pub max_velocity: u8,
    pub boundary_policy: BoundaryPolicy,
}

impl Default for OrnamentSpec {
    fn default() -> Self {
        Self::default_spec()
    }
}

impl OrnamentSpec {
    pub fn default_spec() -> Self {
        Self {
            flam_offset_ms: DEFAULT_FLAM_OFFSET_MS,
            flam_velocity_ratio: DEFAULT_FLAM_VELOCITY_RATIO,
            drag_step_ms: DEFAULT_DRAG_STEP_MS,
            drag_velocity_ratio: DEFAULT_DRAG_VELOCITY_RATIO,
            drag_step_decay: DEFAULT_DRAG_STEP_DECAY,
            ruff_step_ms: DEFAULT_RUFF_STEP_MS,
            ruff_velocity_ratio: DEFAULT_RUFF_VELOCITY_RATIO,
            ruff_step_decay: DEFAULT_RUFF_STEP_DECAY,
            buzz_default_decay: DEFAULT_BUZZ_DECAY,
            buzz_velocity_floor_ratio: DEFAULT_BUZZ_FLOOR_RATIO,
            min_note_gap_ms: DEFAULT_MIN_NOTE_GAP_MS,
            min_velocity: DEFAULT_MIN_VELOCITY,
            max_velocity: DEFAULT_MAX_VELOCITY,
            boundary_policy: BoundaryPolicy::DropBeforeZero,
        }
    }

    pub fn validate(&self) -> Result<(), OrnamentError> {
        if self.min_velocity == 0
            || self.max_velocity > 127
            || self.min_velocity > self.max_velocity
        {
            return Err(OrnamentError::InvalidVelocityBounds {
                min: self.min_velocity,
                max: self.max_velocity,
            });
        }
        for offset in [self.flam_offset_ms, self.drag_step_ms, self.ruff_step_ms] {
            if !offset.is_finite() || offset <= 0.0 {
                return Err(OrnamentError::InvalidOffsetMs);
            }
        }
        if !self.min_note_gap_ms.is_finite() || self.min_note_gap_ms < 0.0 {
            return Err(OrnamentError::InvalidMinNoteGapMs);
        }
        for ratio in [
            self.flam_velocity_ratio,
            self.drag_velocity_ratio,
            self.drag_step_decay,
            self.ruff_velocity_ratio,
            self.ruff_step_decay,
            self.buzz_default_decay,
            self.buzz_velocity_floor_ratio,
        ] {
            if !ratio.is_finite() || ratio <= 0.0 || ratio > 1.0 {
                return Err(OrnamentError::InvalidDecayFactor);
            }
        }
        Ok(())
    }

    pub fn clamp_velocity(&self, raw: f64) -> u8 {
        let rounded = raw.round();
        let low = f64::from(self.min_velocity);
        let high = f64::from(self.max_velocity);
        rounded.clamp(low, high) as u8
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HitInput {
    pub instrument: String,
    pub anchor_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub primary_hand: Hand,
    pub ornament: OrnamentKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpandedNote {
    pub instrument: String,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub velocity: u8,
    pub midi_note: u8,
    pub hand: Hand,
    pub is_grace: bool,
    pub grace_index: u8,
    pub offset_ticks_from_anchor: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ExpansionDiagnostics {
    pub dropped_before_zero: usize,
    pub clamped_to_zero: usize,
    pub shifted_primary_ticks: u64,
    pub adjusted_for_min_gap: usize,
    pub dropped_for_min_gap: usize,
    pub used_fallback_key: bool,
    pub unique_hands: BTreeSet<Hand>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionResult {
    pub notes: Vec<ExpandedNote>,
    pub diagnostics: ExpansionDiagnostics,
}

#[derive(Debug, Clone, Copy)]
struct PlannedGrace {
    offset_ticks: u64,
    velocity: u8,
    hand: Hand,
    grace_index: u8,
}

fn validate_hit(input: &HitInput) -> Result<(), OrnamentError> {
    if input.instrument.trim().is_empty() {
        return Err(OrnamentError::EmptyInstrumentName);
    }
    if input.duration_ticks == 0 {
        return Err(OrnamentError::ZeroDuration);
    }
    if input.velocity == 0 || input.velocity > 127 {
        return Err(OrnamentError::InvalidVelocity {
            value: input.velocity,
        });
    }
    if let OrnamentKind::BuzzRoll { strokes, span_ms } = input.ornament {
        if !(2..=32).contains(&strokes) {
            return Err(OrnamentError::InvalidBuzzStrokeCount { strokes });
        }
        if !span_ms.is_finite() || span_ms <= 0.0 {
            return Err(OrnamentError::InvalidBuzzSpanMs);
        }
    }
    Ok(())
}

fn alternating_grace_hand(primary: Hand, steps_before_primary: usize) -> Hand {
    if steps_before_primary % 2 == 1 {
        primary.opposite()
    } else {
        primary
    }
}

fn build_grace_plan(input: &HitInput, spec: &OrnamentSpec, grid: &TimingGrid) -> Vec<PlannedGrace> {
    let base_vel = f64::from(input.velocity);
    let mut plan = Vec::new();
    match input.ornament {
        OrnamentKind::Flam => {
            let offset = grid.ms_to_positive_ticks(spec.flam_offset_ms);
            let velocity = spec.clamp_velocity(base_vel * spec.flam_velocity_ratio);
            plan.push(PlannedGrace {
                offset_ticks: offset,
                velocity,
                hand: input.primary_hand.opposite(),
                grace_index: 1,
            });
        }
        OrnamentKind::Drag => {
            let step = grid.ms_to_positive_ticks(spec.drag_step_ms);
            let drag_hand = input.primary_hand.opposite();
            for idx in (1..=2).rev() {
                let offset = step.saturating_mul(idx as u64);
                let decay_pow = (idx - 1) as i32;
                let ratio = spec.drag_velocity_ratio * spec.drag_step_decay.powi(decay_pow);
                plan.push(PlannedGrace {
                    offset_ticks: offset,
                    velocity: spec.clamp_velocity(base_vel * ratio),
                    hand: drag_hand,
                    grace_index: (3 - idx) as u8,
                });
            }
        }
        OrnamentKind::Ruff => {
            let step = grid.ms_to_positive_ticks(spec.ruff_step_ms);
            for idx in (1..=3).rev() {
                let offset = step.saturating_mul(idx as u64);
                let decay_pow = (idx - 1) as i32;
                let ratio = spec.ruff_velocity_ratio * spec.ruff_step_decay.powi(decay_pow);
                plan.push(PlannedGrace {
                    offset_ticks: offset,
                    velocity: spec.clamp_velocity(base_vel * ratio),
                    hand: alternating_grace_hand(input.primary_hand, idx),
                    grace_index: (4 - idx) as u8,
                });
            }
        }
        OrnamentKind::BuzzRoll { strokes, span_ms } => {
            let count = usize::from(strokes);
            let total_ticks = grid.ms_to_positive_ticks(span_ms);
            let step_ms = span_ms / (count as f64);
            let min_step_ticks = grid.ms_to_positive_ticks(step_ms).max(1);
            let effective_total = total_ticks.max(min_step_ticks.saturating_mul(count as u64));
            let floor_vel = base_vel * spec.buzz_velocity_floor_ratio;
            for idx in (1..=count).rev() {
                let ratio_pos = (idx as f64) / (count as f64);
                let offset = ((effective_total as f64) * ratio_pos).round() as u64;
                let decay = spec.buzz_default_decay.powi((idx - 1) as i32);
                let raw_vel = (base_vel * decay).max(floor_vel);
                let order = (count - idx + 1) as u8;
                plan.push(PlannedGrace {
                    offset_ticks: offset.max(1),
                    velocity: spec.clamp_velocity(raw_vel),
                    hand: alternating_grace_hand(input.primary_hand, idx),
                    grace_index: order,
                });
            }
        }
    }
    plan
}

fn apply_min_gap_to_slice(
    notes: &mut Vec<ExpandedNote>,
    min_gap_ticks: u64,
    diagnostics: &mut ExpansionDiagnostics,
) {
    if min_gap_ticks == 0 || notes.len() < 2 {
        return;
    }
    notes.sort_by_key(|n| (n.start_tick, !n.is_grace, n.grace_index, n.midi_note));
    let mut kept: Vec<ExpandedNote> = Vec::with_capacity(notes.len());
    for mut current in notes.drain(..) {
        if let Some((prev_start, prev_is_grace)) = kept.last().map(|n| (n.start_tick, n.is_grace)) {
            let required_start = prev_start.saturating_add(min_gap_ticks);
            if current.start_tick < required_start {
                if !current.is_grace && prev_is_grace {
                    if current.start_tick >= min_gap_ticks {
                        let new_prev_start = current.start_tick.saturating_sub(min_gap_ticks);
                        let collides_with_before = if kept.len() >= 2 {
                            let before_end = kept[kept.len() - 2]
                                .start_tick
                                .saturating_add(min_gap_ticks);
                            new_prev_start < before_end
                        } else {
                            false
                        };
                        if collides_with_before {
                            kept.pop();
                            diagnostics.dropped_for_min_gap += 1;
                        } else if let Some(prev) = kept.last_mut() {
                            prev.start_tick = new_prev_start;
                            prev.duration_ticks = MIN_GRACE_DURATION_TICKS;
                            diagnostics.adjusted_for_min_gap += 1;
                        }
                    } else {
                        kept.pop();
                        diagnostics.dropped_for_min_gap += 1;
                    }
                } else {
                    diagnostics.dropped_for_min_gap += 1;
                    continue;
                }
            }
        }
        if let Some(prev) = kept.last_mut() {
            let max_prev_duration = current
                .start_tick
                .saturating_sub(prev.start_tick)
                .saturating_sub(min_gap_ticks);
            if prev.duration_ticks > max_prev_duration {
                prev.duration_ticks = max_prev_duration.max(MIN_GRACE_DURATION_TICKS);
                diagnostics.adjusted_for_min_gap += 1;
            }
        }
        if current.duration_ticks == 0 {
            current.duration_ticks = MIN_GRACE_DURATION_TICKS;
        }
        kept.push(current);
    }
    *notes = kept;
}

pub fn expand_ornament(
    input: &HitInput,
    spec: &OrnamentSpec,
    grid: &TimingGrid,
    registry: &HandKeyRegistry,
) -> Result<ExpansionResult, OrnamentError> {
    spec.validate()?;
    validate_hit(input)?;
    let _ = TimingGrid::new(grid.bpm, grid.ppq)?;

    let (mapping, used_fallback) = registry.resolve(&input.instrument);
    let mut diagnostics = ExpansionDiagnostics {
        used_fallback_key: used_fallback,
        ..ExpansionDiagnostics::default()
    };

    let plan = build_grace_plan(input, spec, grid);
    let max_offset = plan.iter().map(|g| g.offset_ticks).fold(0u64, u64::max);
    let effective_anchor = match spec.boundary_policy {
        BoundaryPolicy::ShiftPrimaryForward if max_offset > input.anchor_tick => {
            let shift = max_offset.saturating_sub(input.anchor_tick);
            diagnostics.shifted_primary_ticks = shift;
            input.anchor_tick.saturating_add(shift)
        }
        _ => input.anchor_tick,
    };

    let mut notes = Vec::with_capacity(plan.len() + 1);
    for grace in plan {
        let start_tick = if grace.offset_ticks > effective_anchor {
            match spec.boundary_policy {
                BoundaryPolicy::DropBeforeZero => {
                    diagnostics.dropped_before_zero += 1;
                    continue;
                }
                BoundaryPolicy::ClampToZero => {
                    diagnostics.clamped_to_zero += 1;
                    0
                }
                BoundaryPolicy::ShiftPrimaryForward => 0,
            }
        } else {
            effective_anchor.saturating_sub(grace.offset_ticks)
        };
        let duration_ticks = grace
            .offset_ticks
            .saturating_div(2)
            .max(MIN_GRACE_DURATION_TICKS);
        let offset_ticks_from_anchor = (start_tick as i128 - effective_anchor as i128) as i64;
        let midi_note = mapping.note_for(grace.hand, true);
        diagnostics.unique_hands.insert(grace.hand);
        notes.push(ExpandedNote {
            instrument: input.instrument.clone(),
            start_tick,
            duration_ticks,
            velocity: grace.velocity,
            midi_note,
            hand: grace.hand,
            is_grace: true,
            grace_index: grace.grace_index,
            offset_ticks_from_anchor,
        });
    }

    let primary_note = ExpandedNote {
        instrument: input.instrument.clone(),
        start_tick: effective_anchor,
        duration_ticks: input.duration_ticks,
        velocity: spec.clamp_velocity(f64::from(input.velocity)),
        midi_note: mapping.note_for(input.primary_hand, false),
        hand: input.primary_hand,
        is_grace: false,
        grace_index: 0,
        offset_ticks_from_anchor: 0,
    };
    diagnostics.unique_hands.insert(input.primary_hand);
    notes.push(primary_note);

    let min_gap_ticks = grid.min_gap_ticks(spec.min_note_gap_ms);
    apply_min_gap_to_slice(&mut notes, min_gap_ticks, &mut diagnostics);

    Ok(ExpansionResult { notes, diagnostics })
}

pub fn expand_sequence(
    inputs: &[HitInput],
    spec: &OrnamentSpec,
    grid: &TimingGrid,
    registry: &HandKeyRegistry,
) -> Result<(Vec<ExpandedNote>, ExpansionDiagnostics), OrnamentError> {
    spec.validate()?;
    let _ = TimingGrid::new(grid.bpm, grid.ppq)?;

    let mut per_instrument: BTreeMap<String, Vec<ExpandedNote>> = BTreeMap::new();
    let mut total_diag = ExpansionDiagnostics::default();

    for input in inputs {
        let result = expand_ornament(input, spec, grid, registry)?;
        total_diag.dropped_before_zero += result.diagnostics.dropped_before_zero;
        total_diag.clamped_to_zero += result.diagnostics.clamped_to_zero;
        total_diag.shifted_primary_ticks = total_diag
            .shifted_primary_ticks
            .saturating_add(result.diagnostics.shifted_primary_ticks);
        total_diag.adjusted_for_min_gap += result.diagnostics.adjusted_for_min_gap;
        total_diag.dropped_for_min_gap += result.diagnostics.dropped_for_min_gap;
        total_diag.used_fallback_key |= result.diagnostics.used_fallback_key;
        total_diag
            .unique_hands
            .extend(result.diagnostics.unique_hands);

        per_instrument
            .entry(input.instrument.clone())
            .or_default()
            .extend(result.notes);
    }

    let min_gap_ticks = grid.min_gap_ticks(spec.min_note_gap_ms);
    let mut merged = Vec::new();
    for (_, mut bucket) in per_instrument {
        apply_min_gap_to_slice(&mut bucket, min_gap_ticks, &mut total_diag);
        merged.extend(bucket);
    }
    merged.sort_by_key(|n| (n.start_tick, !n.is_grace, n.grace_index, n.midi_note));
    Ok((merged, total_diag))
}

#[cfg(test)]
mod tests;
