use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const CANONICAL_PPQ: u64 = 960;
const MAX_ALLOWED_SPREAD_TICKS: u64 = 3840;
const MIN_POLYPHONY_LIMIT: usize = 2;
const MAX_POLYPHONY_LIMIT: usize = 16;
const MIN_VELOCITY_RATIO_FLOOR: f64 = 0.05;
const MAX_VELOCITY_RATIO_CEIL: f64 = 1.0;
const MIN_MIDI_VELOCITY_VALUE: u8 = 1;
const MAX_MIDI_VELOCITY_VALUE: u8 = 127;
const MAX_MIDI_PITCH_VALUE: u8 = 127;
const MIN_EXPONENTIAL_TENSION: f64 = 1.05;
const MAX_EXPONENTIAL_TENSION: f64 = 8.0;
const MIN_SCURVE_STEEPNESS: f64 = 1.0;
const MAX_SCURVE_STEEPNESS: f64 = 6.0;
const MIN_DECAY_RATE: f64 = 0.1;
const MAX_DECAY_RATE: f64 = 10.0;
const MAX_ACCENT_MID_DIP: f64 = 0.7;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StrumDirection {
    Upstroke,
    Downstroke,
    CenterOut,
    OuterIn,
    AlternateByChordIndex,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DelayRampCurve {
    Linear,
    ExponentialEaseIn { tension: f64 },
    ExponentialEaseOut { tension: f64 },
    SCurve { steepness: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VelocityDecayCurve {
    Flat,
    LinearDecay,
    ExponentialDecay { decay_rate: f64 },
    AccentHeadTail { mid_dip: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateTrimPolicy {
    PreserveDuration,
    ClampToChordEnd,
    PreserveMinGate { min_gate_ticks: u64 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChordStrumDelayRampSpec {
    pub spec_id: String,
    pub ppq: u64,
    pub direction: StrumDirection,
    pub total_spread_ticks: u64,
    pub max_spread_ticks: u64,
    pub min_note_gap_ticks: u64,
    pub delay_curve: DelayRampCurve,
    pub velocity_curve: VelocityDecayCurve,
    pub min_velocity_ratio: f64,
    pub min_midi_velocity: u8,
    pub max_midi_velocity: u8,
    pub gate_trim_policy: GateTrimPolicy,
    pub max_polyphony: usize,
}

impl ChordStrumDelayRampSpec {
    pub fn standard_acoustic_downstroke(spec_id: impl Into<String>) -> Self {
        Self {
            spec_id: spec_id.into(),
            ppq: CANONICAL_PPQ,
            direction: StrumDirection::Upstroke,
            total_spread_ticks: 120,
            max_spread_ticks: CANONICAL_PPQ,
            min_note_gap_ticks: 10,
            delay_curve: DelayRampCurve::ExponentialEaseOut { tension: 1.8 },
            velocity_curve: VelocityDecayCurve::ExponentialDecay { decay_rate: 1.5 },
            min_velocity_ratio: 0.65,
            min_midi_velocity: 24,
            max_midi_velocity: 127,
            gate_trim_policy: GateTrimPolicy::ClampToChordEnd,
            max_polyphony: 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChordNoteInput {
    pub note_id: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub onset_tick: u64,
    pub duration_ticks: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrummedNoteEvent {
    pub note_id: u64,
    pub pitch: u8,
    pub strum_order: usize,
    pub delay_ticks: u64,
    pub scheduled_onset_tick: u64,
    pub scheduled_duration_ticks: u64,
    pub velocity_ratio: f64,
    pub scheduled_velocity: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StrumRampAuditReport {
    pub spec_id: String,
    pub chord_index: u32,
    pub effective_direction: StrumDirection,
    pub note_count: usize,
    pub actual_spread_ticks: u64,
    pub min_adjacent_gap_ticks: u64,
    pub max_adjacent_gap_ticks: u64,
    pub velocity_min: u8,
    pub velocity_max: u8,
    pub monotonic_delay_ok: bool,
    pub velocity_bounds_ok: bool,
    pub events: Vec<StrummedNoteEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StrumRampSpecError {
    EmptySpecId,
    UnsupportedPpq {
        actual: u64,
        expected: u64,
    },
    InvalidSpreadLimit {
        max_spread_ticks: u64,
    },
    SpreadExceedsLimit {
        total_spread_ticks: u64,
        max_spread_ticks: u64,
    },
    InvalidDelayCurveParam {
        detail: String,
    },
    InvalidVelocityCurveParam {
        detail: String,
    },
    InvalidNormalizedProgress {
        progress: f64,
    },
    InvalidVelocityRatio {
        ratio: f64,
    },
    InvalidVelocityBounds {
        min_velocity: u8,
        max_velocity: u8,
    },
    InvalidPolyphonyLimit {
        max_polyphony: usize,
    },
    InvalidMinGateTicks {
        min_gate_ticks: u64,
    },
    InvalidSampleSteps {
        steps: usize,
    },
    InsufficientChordNotes {
        count: usize,
    },
    PolyphonyExceeded {
        count: usize,
        limit: usize,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    DuplicatePitch {
        pitch: u8,
    },
    InvalidNotePitch {
        note_id: u64,
        pitch: u8,
    },
    InvalidNoteVelocity {
        note_id: u64,
        velocity: u8,
    },
    InvalidNoteDuration {
        note_id: u64,
    },
    MisalignedChordOnset {
        note_id: u64,
        expected_tick: u64,
        actual_tick: u64,
    },
    InsufficientSpreadForMinGap {
        total_spread_ticks: u64,
        required_ticks: u64,
    },
    DuplicateSpecId {
        spec_id: String,
    },
}

impl fmt::Display for StrumRampSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySpecId => write!(f, "扫弦规范标识不能为空"),
            Self::UnsupportedPpq { actual, expected } => {
                write!(
                    f,
                    "时间基准 PPQ 不合规：当前为 {actual}，规范要求为 {expected}"
                )
            }
            Self::InvalidSpreadLimit { max_spread_ticks } => {
                write!(f, "最大扫弦跨度上限超出允许范围：{max_spread_ticks} ticks")
            }
            Self::SpreadExceedsLimit {
                total_spread_ticks,
                max_spread_ticks,
            } => write!(
                f,
                "总扫弦跨度 {total_spread_ticks} ticks 超出上限 {max_spread_ticks} ticks"
            ),
            Self::InvalidDelayCurveParam { detail } => {
                write!(f, "延迟斜坡曲线参数无效：{detail}")
            }
            Self::InvalidVelocityCurveParam { detail } => {
                write!(f, "力度衰减曲线参数无效：{detail}")
            }
            Self::InvalidNormalizedProgress { progress } => {
                write!(f, "归一化进度值越界或非有限值：{progress}")
            }
            Self::InvalidVelocityRatio { ratio } => {
                write!(f, "最小力度比例越界或非有限值：{ratio}")
            }
            Self::InvalidVelocityBounds {
                min_velocity,
                max_velocity,
            } => write!(
                f,
                "MIDI 力度上下限无效：最小 {min_velocity}，最大 {max_velocity}"
            ),
            Self::InvalidPolyphonyLimit { max_polyphony } => {
                write!(f, "最大复音数限制超出范围：{max_polyphony}")
            }
            Self::InvalidMinGateTicks { min_gate_ticks } => {
                write!(f, "最小时值门限必须大于 0：当前为 {min_gate_ticks}")
            }
            Self::InvalidSampleSteps { steps } => {
                write!(f, "曲线单调性校验采样步数必须至少为 2：当前为 {steps}")
            }
            Self::InsufficientChordNotes { count } => {
                write!(f, "和弦音符数量不足，至少需要 2 个音符：当前为 {count}")
            }
            Self::PolyphonyExceeded { count, limit } => {
                write!(f, "和弦音符数量 {count} 超出最大复音数上限 {limit}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复的音符标识：{note_id}")
            }
            Self::DuplicatePitch { pitch } => {
                write!(f, "和弦内检测到重复音高：{pitch}")
            }
            Self::InvalidNotePitch { note_id, pitch } => {
                write!(f, "音符 {note_id} 的 MIDI 音高越界：{pitch}")
            }
            Self::InvalidNoteVelocity { note_id, velocity } => {
                write!(f, "音符 {note_id} 的 MIDI 力度越界：{velocity}")
            }
            Self::InvalidNoteDuration { note_id } => {
                write!(f, "音符 {note_id} 的时值必须大于 0")
            }
            Self::MisalignedChordOnset {
                note_id,
                expected_tick,
                actual_tick,
            } => write!(
                f,
                "音符 {note_id} 起音拍点未对齐和弦基准：期望 {expected_tick}，实际 {actual_tick}"
            ),
            Self::InsufficientSpreadForMinGap {
                total_spread_ticks,
                required_ticks,
            } => write!(
                f,
                "总扫弦跨度 {total_spread_ticks} ticks 不足以满足最小音符间隔要求，至少需要 {required_ticks} ticks"
            ),
            Self::DuplicateSpecId { spec_id } => {
                write!(f, "规范注册表中已存在同名标识：{spec_id}")
            }
        }
    }
}

impl std::error::Error for StrumRampSpecError {}

pub fn validate_delay_curve(curve: DelayRampCurve) -> Result<(), StrumRampSpecError> {
    match curve {
        DelayRampCurve::Linear => Ok(()),
        DelayRampCurve::ExponentialEaseIn { tension }
        | DelayRampCurve::ExponentialEaseOut { tension } => {
            if !tension.is_finite()
                || !(MIN_EXPONENTIAL_TENSION..=MAX_EXPONENTIAL_TENSION).contains(&tension)
            {
                return Err(StrumRampSpecError::InvalidDelayCurveParam {
                    detail: format!(
                        "指数张力系数 {tension} 不在允许区间 [{MIN_EXPONENTIAL_TENSION}, {MAX_EXPONENTIAL_TENSION}] 内"
                    ),
                });
            }
            Ok(())
        }
        DelayRampCurve::SCurve { steepness } => {
            if !steepness.is_finite()
                || !(MIN_SCURVE_STEEPNESS..=MAX_SCURVE_STEEPNESS).contains(&steepness)
            {
                return Err(StrumRampSpecError::InvalidDelayCurveParam {
                    detail: format!(
                        "S 曲线陡度 {steepness} 不在允许区间 [{MIN_SCURVE_STEEPNESS}, {MAX_SCURVE_STEEPNESS}] 内"
                    ),
                });
            }
            Ok(())
        }
    }
}

pub fn validate_velocity_curve(curve: VelocityDecayCurve) -> Result<(), StrumRampSpecError> {
    match curve {
        VelocityDecayCurve::Flat | VelocityDecayCurve::LinearDecay => Ok(()),
        VelocityDecayCurve::ExponentialDecay { decay_rate } => {
            if !decay_rate.is_finite() || !(MIN_DECAY_RATE..=MAX_DECAY_RATE).contains(&decay_rate) {
                return Err(StrumRampSpecError::InvalidVelocityCurveParam {
                    detail: format!(
                        "指数衰减速率 {decay_rate} 不在允许区间 [{MIN_DECAY_RATE}, {MAX_DECAY_RATE}] 内"
                    ),
                });
            }
            Ok(())
        }
        VelocityDecayCurve::AccentHeadTail { mid_dip } => {
            if !mid_dip.is_finite() || !(0.0..=MAX_ACCENT_MID_DIP).contains(&mid_dip) {
                return Err(StrumRampSpecError::InvalidVelocityCurveParam {
                    detail: format!(
                        "首尾重音中段下潜深度 {mid_dip} 不在允许区间 [0.0, {MAX_ACCENT_MID_DIP}] 内"
                    ),
                });
            }
            Ok(())
        }
    }
}

pub fn validate_spec(spec: &ChordStrumDelayRampSpec) -> Result<(), StrumRampSpecError> {
    if spec.spec_id.trim().is_empty() {
        return Err(StrumRampSpecError::EmptySpecId);
    }
    if spec.ppq != CANONICAL_PPQ {
        return Err(StrumRampSpecError::UnsupportedPpq {
            actual: spec.ppq,
            expected: CANONICAL_PPQ,
        });
    }
    if spec.max_spread_ticks == 0 || spec.max_spread_ticks > MAX_ALLOWED_SPREAD_TICKS {
        return Err(StrumRampSpecError::InvalidSpreadLimit {
            max_spread_ticks: spec.max_spread_ticks,
        });
    }
    if spec.total_spread_ticks > spec.max_spread_ticks {
        return Err(StrumRampSpecError::SpreadExceedsLimit {
            total_spread_ticks: spec.total_spread_ticks,
            max_spread_ticks: spec.max_spread_ticks,
        });
    }
    validate_delay_curve(spec.delay_curve)?;
    validate_velocity_curve(spec.velocity_curve)?;
    if !spec.min_velocity_ratio.is_finite()
        || !(MIN_VELOCITY_RATIO_FLOOR..=MAX_VELOCITY_RATIO_CEIL).contains(&spec.min_velocity_ratio)
    {
        return Err(StrumRampSpecError::InvalidVelocityRatio {
            ratio: spec.min_velocity_ratio,
        });
    }
    if spec.min_midi_velocity < MIN_MIDI_VELOCITY_VALUE
        || spec.max_midi_velocity > MAX_MIDI_VELOCITY_VALUE
        || spec.min_midi_velocity > spec.max_midi_velocity
    {
        return Err(StrumRampSpecError::InvalidVelocityBounds {
            min_velocity: spec.min_midi_velocity,
            max_velocity: spec.max_midi_velocity,
        });
    }
    if !(MIN_POLYPHONY_LIMIT..=MAX_POLYPHONY_LIMIT).contains(&spec.max_polyphony) {
        return Err(StrumRampSpecError::InvalidPolyphonyLimit {
            max_polyphony: spec.max_polyphony,
        });
    }
    if let GateTrimPolicy::PreserveMinGate { min_gate_ticks } = spec.gate_trim_policy
        && min_gate_ticks == 0
    {
        return Err(StrumRampSpecError::InvalidMinGateTicks { min_gate_ticks });
    }
    Ok(())
}

pub fn evaluate_delay_ramp_norm(
    curve: DelayRampCurve,
    progress: f64,
) -> Result<f64, StrumRampSpecError> {
    validate_delay_curve(curve)?;
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(StrumRampSpecError::InvalidNormalizedProgress { progress });
    }
    if progress == 0.0 {
        return Ok(0.0);
    }
    if progress == 1.0 {
        return Ok(1.0);
    }
    let value = match curve {
        DelayRampCurve::Linear => progress,
        DelayRampCurve::ExponentialEaseIn { tension } => progress.powf(tension),
        DelayRampCurve::ExponentialEaseOut { tension } => 1.0 - (1.0 - progress).powf(tension),
        DelayRampCurve::SCurve { steepness } => {
            let a = progress.powf(steepness);
            let b = (1.0 - progress).powf(steepness);
            a / (a + b)
        }
    };
    Ok(value.clamp(0.0, 1.0))
}

pub fn evaluate_velocity_decay_ratio(
    curve: VelocityDecayCurve,
    min_velocity_ratio: f64,
    progress: f64,
) -> Result<f64, StrumRampSpecError> {
    validate_velocity_curve(curve)?;
    if !min_velocity_ratio.is_finite()
        || !(MIN_VELOCITY_RATIO_FLOOR..=MAX_VELOCITY_RATIO_CEIL).contains(&min_velocity_ratio)
    {
        return Err(StrumRampSpecError::InvalidVelocityRatio {
            ratio: min_velocity_ratio,
        });
    }
    if !progress.is_finite() || !(0.0..=1.0).contains(&progress) {
        return Err(StrumRampSpecError::InvalidNormalizedProgress { progress });
    }
    let raw = match curve {
        VelocityDecayCurve::Flat => 1.0,
        VelocityDecayCurve::LinearDecay => 1.0 - (1.0 - min_velocity_ratio) * progress,
        VelocityDecayCurve::ExponentialDecay { decay_rate } => {
            let tail = (-decay_rate).exp();
            let norm = ((-decay_rate * progress).exp() - tail) / (1.0 - tail);
            min_velocity_ratio + (1.0 - min_velocity_ratio) * norm
        }
        VelocityDecayCurve::AccentHeadTail { mid_dip } => {
            let dip = mid_dip * (core::f64::consts::PI * progress).sin();
            (1.0 - dip).max(min_velocity_ratio)
        }
    };
    Ok(raw.clamp(min_velocity_ratio, 1.0))
}

pub fn verify_curve_monotonicity(
    curve: DelayRampCurve,
    sample_steps: usize,
) -> Result<bool, StrumRampSpecError> {
    validate_delay_curve(curve)?;
    if sample_steps < 2 {
        return Err(StrumRampSpecError::InvalidSampleSteps {
            steps: sample_steps,
        });
    }
    let mut previous = 0.0_f64;
    for idx in 0..=sample_steps {
        let u = (idx as f64) / (sample_steps as f64);
        let current = evaluate_delay_ramp_norm(curve, u)?;
        if idx > 0 && current + 1e-12 < previous {
            return Ok(false);
        }
        previous = current;
    }
    Ok(true)
}

pub fn resolve_effective_direction(direction: StrumDirection, chord_index: u32) -> StrumDirection {
    match direction {
        StrumDirection::AlternateByChordIndex => {
            if chord_index.is_multiple_of(2) {
                StrumDirection::Upstroke
            } else {
                StrumDirection::Downstroke
            }
        }
        other => other,
    }
}

pub fn order_chord_notes(
    notes: &[ChordNoteInput],
    effective_direction: StrumDirection,
) -> Vec<ChordNoteInput> {
    let mut ascending = notes.to_vec();
    ascending.sort_by_key(|note| (note.pitch, note.note_id));
    match effective_direction {
        StrumDirection::Upstroke | StrumDirection::AlternateByChordIndex => ascending,
        StrumDirection::Downstroke => {
            ascending.reverse();
            ascending
        }
        StrumDirection::CenterOut => {
            let len = ascending.len();
            let mut ordered = Vec::with_capacity(len);
            if len == 0 {
                return ordered;
            }
            let mid = (len - 1) / 2;
            ordered.push(ascending[mid]);
            let mut offset = 1usize;
            while ordered.len() < len {
                if mid + offset < len {
                    ordered.push(ascending[mid + offset]);
                }
                if offset <= mid {
                    ordered.push(ascending[mid - offset]);
                }
                offset += 1;
            }
            ordered
        }
        StrumDirection::OuterIn => {
            let len = ascending.len();
            let mut ordered = Vec::with_capacity(len);
            if len == 0 {
                return ordered;
            }
            let mut left = 0usize;
            let mut right = len - 1;
            while left <= right {
                ordered.push(ascending[left]);
                if left < right {
                    ordered.push(ascending[right]);
                }
                if right == 0 {
                    break;
                }
                left += 1;
                right -= 1;
            }
            ordered
        }
    }
}

fn validate_chord_notes(
    spec: &ChordStrumDelayRampSpec,
    notes: &[ChordNoteInput],
) -> Result<u64, StrumRampSpecError> {
    if notes.len() < MIN_POLYPHONY_LIMIT {
        return Err(StrumRampSpecError::InsufficientChordNotes { count: notes.len() });
    }
    if notes.len() > spec.max_polyphony {
        return Err(StrumRampSpecError::PolyphonyExceeded {
            count: notes.len(),
            limit: spec.max_polyphony,
        });
    }
    let mut seen_ids = BTreeSet::new();
    let mut seen_pitches = BTreeSet::new();
    let base_onset = notes[0].onset_tick;
    for note in notes {
        if !seen_ids.insert(note.note_id) {
            return Err(StrumRampSpecError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
        if note.pitch > MAX_MIDI_PITCH_VALUE {
            return Err(StrumRampSpecError::InvalidNotePitch {
                note_id: note.note_id,
                pitch: note.pitch,
            });
        }
        if !seen_pitches.insert(note.pitch) {
            return Err(StrumRampSpecError::DuplicatePitch { pitch: note.pitch });
        }
        if note.velocity < MIN_MIDI_VELOCITY_VALUE || note.velocity > MAX_MIDI_VELOCITY_VALUE {
            return Err(StrumRampSpecError::InvalidNoteVelocity {
                note_id: note.note_id,
                velocity: note.velocity,
            });
        }
        if note.duration_ticks == 0 {
            return Err(StrumRampSpecError::InvalidNoteDuration {
                note_id: note.note_id,
            });
        }
        if note.onset_tick != base_onset {
            return Err(StrumRampSpecError::MisalignedChordOnset {
                note_id: note.note_id,
                expected_tick: base_onset,
                actual_tick: note.onset_tick,
            });
        }
    }
    let gap_slots = (notes.len() - 1) as u64;
    let required_spread = gap_slots.saturating_mul(spec.min_note_gap_ticks);
    if spec.total_spread_ticks < required_spread {
        return Err(StrumRampSpecError::InsufficientSpreadForMinGap {
            total_spread_ticks: spec.total_spread_ticks,
            required_ticks: required_spread,
        });
    }
    Ok(base_onset)
}

fn compute_scheduled_duration(
    note: ChordNoteInput,
    scheduled_onset_tick: u64,
    policy: GateTrimPolicy,
) -> u64 {
    match policy {
        GateTrimPolicy::PreserveDuration => note.duration_ticks,
        GateTrimPolicy::ClampToChordEnd => {
            let chord_end = note.onset_tick.saturating_add(note.duration_ticks);
            chord_end.saturating_sub(scheduled_onset_tick).max(1)
        }
        GateTrimPolicy::PreserveMinGate { min_gate_ticks } => {
            let chord_end = note.onset_tick.saturating_add(note.duration_ticks);
            chord_end
                .saturating_sub(scheduled_onset_tick)
                .max(min_gate_ticks)
        }
    }
}

pub fn plan_and_audit_chord_strum(
    spec: &ChordStrumDelayRampSpec,
    notes: &[ChordNoteInput],
    chord_index: u32,
) -> Result<StrumRampAuditReport, StrumRampSpecError> {
    validate_spec(spec)?;
    let _base_onset = validate_chord_notes(spec, notes)?;
    let effective_direction = resolve_effective_direction(spec.direction, chord_index);
    let ordered = order_chord_notes(notes, effective_direction);
    let count = ordered.len();
    let last_index = count - 1;

    let mut events = Vec::with_capacity(count);
    let mut prev_delay = 0u64;
    let mut min_gap = u64::MAX;
    let mut max_gap = 0u64;
    let mut velocity_min = u8::MAX;
    let mut velocity_max = 0u8;
    let mut monotonic_delay_ok = true;
    let mut velocity_bounds_ok = true;

    for (idx, note) in ordered.iter().copied().enumerate() {
        let progress = (idx as f64) / (last_index as f64);
        let delay_norm = evaluate_delay_ramp_norm(spec.delay_curve, progress)?;
        let raw_delay = (delay_norm * (spec.total_spread_ticks as f64)).round() as u64;
        let delay_ticks = if idx == 0 {
            0
        } else if idx == last_index {
            spec.total_spread_ticks
        } else {
            let remaining_slots = (last_index - idx) as u64;
            let lower = prev_delay.saturating_add(spec.min_note_gap_ticks);
            let upper = spec
                .total_spread_ticks
                .saturating_sub(remaining_slots.saturating_mul(spec.min_note_gap_ticks));
            raw_delay.clamp(lower, upper)
        };

        if idx > 0 {
            if delay_ticks < prev_delay {
                monotonic_delay_ok = false;
            }
            let gap = delay_ticks.saturating_sub(prev_delay);
            if gap < min_gap {
                min_gap = gap;
            }
            if gap > max_gap {
                max_gap = gap;
            }
        }
        prev_delay = delay_ticks;

        let velocity_ratio =
            evaluate_velocity_decay_ratio(spec.velocity_curve, spec.min_velocity_ratio, progress)?;
        let scaled_vel = ((note.velocity as f64) * velocity_ratio).round() as i64;
        let clamped_vel = scaled_vel.clamp(
            i64::from(spec.min_midi_velocity),
            i64::from(spec.max_midi_velocity),
        ) as u8;
        if clamped_vel < spec.min_midi_velocity || clamped_vel > spec.max_midi_velocity {
            velocity_bounds_ok = false;
        }
        if clamped_vel < velocity_min {
            velocity_min = clamped_vel;
        }
        if clamped_vel > velocity_max {
            velocity_max = clamped_vel;
        }

        let scheduled_onset_tick = note.onset_tick.saturating_add(delay_ticks);
        let scheduled_duration_ticks =
            compute_scheduled_duration(note, scheduled_onset_tick, spec.gate_trim_policy);

        events.push(StrummedNoteEvent {
            note_id: note.note_id,
            pitch: note.pitch,
            strum_order: idx,
            delay_ticks,
            scheduled_onset_tick,
            scheduled_duration_ticks,
            velocity_ratio,
            scheduled_velocity: clamped_vel,
        });
    }

    let actual_spread_ticks = match events.last() {
        Some(ev) => ev.delay_ticks,
        None => 0,
    };

    Ok(StrumRampAuditReport {
        spec_id: spec.spec_id.clone(),
        chord_index,
        effective_direction,
        note_count: count,
        actual_spread_ticks,
        min_adjacent_gap_ticks: if min_gap == u64::MAX { 0 } else { min_gap },
        max_adjacent_gap_ticks: max_gap,
        velocity_min,
        velocity_max,
        monotonic_delay_ok,
        velocity_bounds_ok,
        events,
    })
}

pub fn summarize_strum_report_zh(report: &StrumRampAuditReport) -> String {
    let direction_label = match report.effective_direction {
        StrumDirection::Upstroke => "低音到高音下扫",
        StrumDirection::Downstroke => "高音到低音上扫",
        StrumDirection::CenterOut => "中心向外扩散",
        StrumDirection::OuterIn => "两端向中心收拢",
        StrumDirection::AlternateByChordIndex => "按和弦序号交替",
    };
    let status_label = if report.monotonic_delay_ok && report.velocity_bounds_ok {
        "校验通过"
    } else {
        "存在告警"
    };
    format!(
        "和弦扫弦审计[{}]|第{}个和弦|方向:{}|音数:{}|总跨度:{} ticks|相邻间隔:{}..={} ticks|力度范围:{}..={}|结论:{}",
        report.spec_id,
        report.chord_index,
        direction_label,
        report.note_count,
        report.actual_spread_ticks,
        report.min_adjacent_gap_ticks,
        report.max_adjacent_gap_ticks,
        report.velocity_min,
        report.velocity_max,
        status_label
    )
}

#[derive(Debug, Default, Clone)]
pub struct StrumRampSpecRegistry {
    specs: BTreeMap<String, ChordStrumDelayRampSpec>,
    verified_ids: BTreeSet<String>,
}

impl StrumRampSpecRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, spec: ChordStrumDelayRampSpec) -> Result<(), StrumRampSpecError> {
        validate_spec(&spec)?;
        if self.specs.contains_key(&spec.spec_id) {
            return Err(StrumRampSpecError::DuplicateSpecId {
                spec_id: spec.spec_id,
            });
        }
        let id = spec.spec_id.clone();
        self.specs.insert(id.clone(), spec);
        self.verified_ids.insert(id);
        Ok(())
    }

    pub fn get(&self, spec_id: &str) -> Option<&ChordStrumDelayRampSpec> {
        self.specs.get(spec_id)
    }

    pub fn remove(&mut self, spec_id: &str) -> Option<ChordStrumDelayRampSpec> {
        self.verified_ids.remove(spec_id);
        self.specs.remove(spec_id)
    }

    pub fn list_ids(&self) -> Vec<String> {
        self.specs.keys().cloned().collect()
    }

    pub fn verified_ids(&self) -> &BTreeSet<String> {
        &self.verified_ids
    }

    pub fn audit_all_against_chord(
        &self,
        notes: &[ChordNoteInput],
        chord_index: u32,
    ) -> BTreeMap<String, Result<StrumRampAuditReport, StrumRampSpecError>> {
        let mut results = BTreeMap::new();
        for (spec_id, spec) in &self.specs {
            results.insert(
                spec_id.clone(),
                plan_and_audit_chord_strum(spec, notes, chord_index),
            );
        }
        results
    }
}

#[cfg(test)]
mod tests;
