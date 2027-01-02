use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIDI_MIN_VALUE: u8 = 0;
const MIDI_MAX_VALUE: u8 = 127;
const MIDI_MAX_CHANNEL: u8 = 15;
const MIN_EXPONENT: f64 = 0.05;
const MAX_EXPONENT: f64 = 16.0;
const MAX_SCALE_FACTOR: f64 = 16.0;
const MAX_JITTER_AMPLITUDE: u8 = 64;

#[derive(Clone, Debug, PartialEq)]
pub enum VelocityError {
    InvalidVelocityRange {
        min: u8,
        max: u8,
    },
    InvalidVelocityValue {
        field: &'static str,
        value: u8,
    },
    InvalidTimeSpan {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidPitchRange {
        min_pitch: u8,
        max_pitch: u8,
    },
    InvalidCurveExponent {
        value: f64,
    },
    InvalidScaleFactor {
        value: f64,
    },
    InvalidJitterAmplitude {
        value: u8,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    EmptyStrokePath,
    NonMonotonicStrokePath,
    NoteNotFound {
        note_id: u64,
    },
    RevisionConflict {
        note_id: u64,
        expected: u8,
        actual: u8,
    },
    EmptyPreviewPlan,
}

impl fmt::Display for VelocityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidVelocityRange { min, max } => {
                write!(f, "力度范围无效：最小值为 {min}，最大值为 {max}")
            }
            Self::InvalidVelocityValue { field, value } => {
                write!(f, "力度字段 {field} 超出 MIDI 范围 [0, 127]：{value}")
            }
            Self::InvalidTimeSpan {
                start_tick,
                end_tick,
            } => {
                write!(
                    f,
                    "时间区间无效：起始 tick 为 {start_tick}，结束 tick 为 {end_tick}"
                )
            }
            Self::InvalidPitchRange {
                min_pitch,
                max_pitch,
            } => {
                write!(
                    f,
                    "音高范围无效：最小音高为 {min_pitch}，最大音高为 {max_pitch}"
                )
            }
            Self::InvalidCurveExponent { value } => {
                write!(
                    f,
                    "指数曲线参数无效：{value}，需位于 [{MIN_EXPONENT}, {MAX_EXPONENT}] 内"
                )
            }
            Self::InvalidScaleFactor { value } => {
                write!(
                    f,
                    "相对缩放系数无效：{value}，需为有限非负数且不超过 {MAX_SCALE_FACTOR}"
                )
            }
            Self::InvalidJitterAmplitude { value } => {
                write!(
                    f,
                    "随机抖动幅度无效：{value}，上限为 {MAX_JITTER_AMPLITUDE}"
                )
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "检测到重复音符标识：{note_id}")
            }
            Self::InvalidMidiChannel { channel } => {
                write!(f, "MIDI 通道超出范围 [0, 15]：{channel}")
            }
            Self::EmptyStrokePath => {
                write!(f, "笔刷折线路径不能为空")
            }
            Self::NonMonotonicStrokePath => {
                write!(f, "笔刷折线路径的 tick 必须严格递增")
            }
            Self::NoteNotFound { note_id } => {
                write!(f, "未找到目标音符标识：{note_id}")
            }
            Self::RevisionConflict {
                note_id,
                expected,
                actual,
            } => {
                write!(
                    f,
                    "音符 {note_id} 力度版本冲突：期望 {expected}，实际 {actual}"
                )
            }
            Self::EmptyPreviewPlan => {
                write!(f, "预览计划不包含任何音符变更，无法构建撤销或提交操作")
            }
        }
    }
}

impl Error for VelocityError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiNoteEvent {
    pub note_id: u64,
    pub tick: u64,
    pub duration_ticks: u64,
    pub pitch: u8,
    pub channel: u8,
    pub velocity: u8,
    pub selected: bool,
}

impl MidiNoteEvent {
    pub fn validate(&self) -> Result<(), VelocityError> {
        if self.pitch > MIDI_MAX_VALUE {
            return Err(VelocityError::InvalidPitchRange {
                min_pitch: self.pitch,
                max_pitch: self.pitch,
            });
        }
        if self.channel > MIDI_MAX_CHANNEL {
            return Err(VelocityError::InvalidMidiChannel {
                channel: self.channel,
            });
        }
        if self.velocity > MIDI_MAX_VALUE {
            return Err(VelocityError::InvalidVelocityValue {
                field: "note.velocity",
                value: self.velocity,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum VelocityBrushMode {
    LinearRamp {
        start_velocity: u8,
        end_velocity: u8,
    },
    ExponentialRamp {
        start_velocity: u8,
        end_velocity: u8,
        exponent: f64,
    },
    RelativeScale {
        start_factor: f64,
        end_factor: f64,
        anchor_velocity: u8,
    },
    UniformSet {
        target_velocity: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BrushStrokeAnchor {
    pub tick: u64,
    pub velocity: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JitterConstraint {
    pub seed: u64,
    pub max_delta: u8,
    pub bipolar: bool,
    pub preserve_boundaries: bool,
    pub min_clamp: u8,
    pub max_clamp: u8,
}

impl JitterConstraint {
    pub fn validate(&self) -> Result<(), VelocityError> {
        if self.max_delta > MAX_JITTER_AMPLITUDE {
            return Err(VelocityError::InvalidJitterAmplitude {
                value: self.max_delta,
            });
        }
        if self.min_clamp > self.max_clamp || self.max_clamp > MIDI_MAX_VALUE {
            return Err(VelocityError::InvalidVelocityRange {
                min: self.min_clamp,
                max: self.max_clamp,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectionFilter {
    pub selected_only: bool,
    pub start_tick: u64,
    pub end_tick: u64,
    pub min_pitch: u8,
    pub max_pitch: u8,
    pub channels: BTreeSet<u8>,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

impl SelectionFilter {
    pub fn full_range(start_tick: u64, end_tick: u64) -> Self {
        Self {
            selected_only: false,
            start_tick,
            end_tick,
            min_pitch: MIDI_MIN_VALUE,
            max_pitch: MIDI_MAX_VALUE,
            channels: BTreeSet::new(),
            min_velocity: MIDI_MIN_VALUE,
            max_velocity: MIDI_MAX_VALUE,
        }
    }

    pub fn validate(&self) -> Result<(), VelocityError> {
        if self.start_tick > self.end_tick {
            return Err(VelocityError::InvalidTimeSpan {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        if self.min_pitch > self.max_pitch || self.max_pitch > MIDI_MAX_VALUE {
            return Err(VelocityError::InvalidPitchRange {
                min_pitch: self.min_pitch,
                max_pitch: self.max_pitch,
            });
        }
        if self.min_velocity > self.max_velocity || self.max_velocity > MIDI_MAX_VALUE {
            return Err(VelocityError::InvalidVelocityRange {
                min: self.min_velocity,
                max: self.max_velocity,
            });
        }
        for &channel in &self.channels {
            if channel > MIDI_MAX_CHANNEL {
                return Err(VelocityError::InvalidMidiChannel { channel });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VelocityBrushSpec {
    pub mode: VelocityBrushMode,
    pub filter: SelectionFilter,
    pub jitter: Option<JitterConstraint>,
    pub output_min: u8,
    pub output_max: u8,
    pub dry_run: bool,
    pub revision_id: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct NoteVelocityDelta {
    pub note_id: u64,
    pub tick: u64,
    pub pitch: u8,
    pub channel: u8,
    pub original_velocity: u8,
    pub planned_velocity: u8,
    pub signed_delta: i16,
    pub normalized_position: f64,
    pub jitter_applied: i16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UndoPreviewSummary {
    pub inspected_count: usize,
    pub matched_count: usize,
    pub changed_count: usize,
    pub unchanged_count: usize,
    pub min_after: Option<u8>,
    pub max_after: Option<u8>,
    pub mean_before: f64,
    pub mean_after: f64,
    pub max_abs_delta: u8,
    pub clamped_count: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VelocityEditPlan {
    pub revision_id: u64,
    pub filter: SelectionFilter,
    pub deltas: BTreeMap<u64, NoteVelocityDelta>,
    pub skipped_note_ids: BTreeSet<u64>,
    pub summary: UndoPreviewSummary,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoToken {
    pub revision_id: u64,
    pub previous_velocities: BTreeMap<u64, u8>,
    pub applied_velocities: BTreeMap<u64, u8>,
}

fn validate_velocity_byte(field: &'static str, value: u8) -> Result<(), VelocityError> {
    if value > MIDI_MAX_VALUE {
        return Err(VelocityError::InvalidVelocityValue { field, value });
    }
    Ok(())
}

fn validate_scale_factor(value: f64) -> Result<(), VelocityError> {
    if !value.is_finite() || value < 0.0 || value > MAX_SCALE_FACTOR {
        return Err(VelocityError::InvalidScaleFactor { value });
    }
    Ok(())
}

fn validate_note_slice(notes: &[MidiNoteEvent]) -> Result<(), VelocityError> {
    let mut seen = BTreeSet::new();
    for note in notes {
        note.validate()?;
        if !seen.insert(note.note_id) {
            return Err(VelocityError::DuplicateNoteId {
                note_id: note.note_id,
            });
        }
    }
    Ok(())
}

pub fn validate_spec(spec: &VelocityBrushSpec) -> Result<(), VelocityError> {
    if spec.output_min > spec.output_max || spec.output_max > MIDI_MAX_VALUE {
        return Err(VelocityError::InvalidVelocityRange {
            min: spec.output_min,
            max: spec.output_max,
        });
    }
    spec.filter.validate()?;
    if let Some(jitter) = &spec.jitter {
        jitter.validate()?;
    }
    match &spec.mode {
        VelocityBrushMode::LinearRamp {
            start_velocity,
            end_velocity,
        } => {
            validate_velocity_byte("start_velocity", *start_velocity)?;
            validate_velocity_byte("end_velocity", *end_velocity)?;
        }
        VelocityBrushMode::ExponentialRamp {
            start_velocity,
            end_velocity,
            exponent,
        } => {
            validate_velocity_byte("start_velocity", *start_velocity)?;
            validate_velocity_byte("end_velocity", *end_velocity)?;
            if !exponent.is_finite() || *exponent < MIN_EXPONENT || *exponent > MAX_EXPONENT {
                return Err(VelocityError::InvalidCurveExponent { value: *exponent });
            }
        }
        VelocityBrushMode::RelativeScale {
            start_factor,
            end_factor,
            anchor_velocity,
        } => {
            validate_scale_factor(*start_factor)?;
            validate_scale_factor(*end_factor)?;
            validate_velocity_byte("anchor_velocity", *anchor_velocity)?;
        }
        VelocityBrushMode::UniformSet { target_velocity } => {
            validate_velocity_byte("target_velocity", *target_velocity)?;
        }
    }
    Ok(())
}

pub fn normalize_tick_position(tick: u64, start_tick: u64, end_tick: u64) -> f64 {
    if end_tick <= start_tick {
        return 0.0;
    }
    let clamped = tick.clamp(start_tick, end_tick);
    let numerator = clamped.saturating_sub(start_tick) as f64;
    let denominator = end_tick.saturating_sub(start_tick) as f64;
    (numerator / denominator).clamp(0.0, 1.0)
}

pub fn evaluate_ramp_normalized(
    mode: &VelocityBrushMode,
    original_velocity: u8,
    position: f64,
) -> Result<f64, VelocityError> {
    let t = position.clamp(0.0, 1.0);
    match mode {
        VelocityBrushMode::LinearRamp {
            start_velocity,
            end_velocity,
        } => {
            validate_velocity_byte("start_velocity", *start_velocity)?;
            validate_velocity_byte("end_velocity", *end_velocity)?;
            let start = f64::from(*start_velocity);
            let end = f64::from(*end_velocity);
            Ok(start + (end - start) * t)
        }
        VelocityBrushMode::ExponentialRamp {
            start_velocity,
            end_velocity,
            exponent,
        } => {
            validate_velocity_byte("start_velocity", *start_velocity)?;
            validate_velocity_byte("end_velocity", *end_velocity)?;
            if !exponent.is_finite() || *exponent < MIN_EXPONENT || *exponent > MAX_EXPONENT {
                return Err(VelocityError::InvalidCurveExponent { value: *exponent });
            }
            let curved = t.powf(*exponent);
            let start = f64::from(*start_velocity);
            let end = f64::from(*end_velocity);
            Ok(start + (end - start) * curved)
        }
        VelocityBrushMode::RelativeScale {
            start_factor,
            end_factor,
            anchor_velocity,
        } => {
            validate_scale_factor(*start_factor)?;
            validate_scale_factor(*end_factor)?;
            validate_velocity_byte("anchor_velocity", *anchor_velocity)?;
            let factor = start_factor + (end_factor - start_factor) * t;
            let anchor = f64::from(*anchor_velocity);
            let offset = f64::from(original_velocity) - anchor;
            Ok(anchor + offset * factor)
        }
        VelocityBrushMode::UniformSet { target_velocity } => {
            validate_velocity_byte("target_velocity", *target_velocity)?;
            Ok(f64::from(*target_velocity))
        }
    }
}

pub fn validate_stroke_path(anchors: &[BrushStrokeAnchor]) -> Result<(), VelocityError> {
    if anchors.is_empty() {
        return Err(VelocityError::EmptyStrokePath);
    }
    let mut prev_tick = None;
    for anchor in anchors {
        validate_velocity_byte("anchor.velocity", anchor.velocity)?;
        if let Some(prev) = prev_tick
            && anchor.tick <= prev
        {
            return Err(VelocityError::NonMonotonicStrokePath);
        }
        prev_tick = Some(anchor.tick);
    }
    Ok(())
}

pub fn evaluate_stroke_polyline(
    anchors: &[BrushStrokeAnchor],
    tick: u64,
) -> Result<u8, VelocityError> {
    validate_stroke_path(anchors)?;
    if anchors.len() == 1 {
        return Ok(anchors[0].velocity);
    }
    if tick <= anchors[0].tick {
        return Ok(anchors[0].velocity);
    }
    let last_index = anchors.len().saturating_sub(1);
    if tick >= anchors[last_index].tick {
        return Ok(anchors[last_index].velocity);
    }
    let mut idx = 0;
    while idx < last_index {
        let left = anchors[idx];
        let right = anchors[idx + 1];
        if tick >= left.tick && tick <= right.tick {
            let t = normalize_tick_position(tick, left.tick, right.tick);
            let value = f64::from(left.velocity)
                + (f64::from(right.velocity) - f64::from(left.velocity)) * t;
            return Ok(round_and_clamp(value, MIDI_MIN_VALUE, MIDI_MAX_VALUE).0);
        }
        idx += 1;
    }
    Ok(anchors[last_index].velocity)
}

fn mix_u64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

pub fn deterministic_jitter_offset(
    note_id: u64,
    tick: u64,
    constraint: &JitterConstraint,
    is_boundary: bool,
) -> i16 {
    if constraint.max_delta == 0 || (constraint.preserve_boundaries && is_boundary) {
        return 0;
    }
    let mixed =
        mix_u64((constraint.seed ^ note_id.rotate_left(17)).wrapping_add(tick.rotate_left(7)));
    let amp = u64::from(constraint.max_delta);
    if constraint.bipolar {
        let span = amp.saturating_mul(2).saturating_add(1);
        let raw = mixed % span;
        (raw as i16).saturating_sub(i16::from(constraint.max_delta))
    } else {
        let span = amp.saturating_add(1);
        (mixed % span) as i16
    }
}

pub fn note_matches_filter(note: &MidiNoteEvent, filter: &SelectionFilter) -> bool {
    if filter.selected_only && !note.selected {
        return false;
    }
    if note.tick < filter.start_tick || note.tick > filter.end_tick {
        return false;
    }
    if note.pitch < filter.min_pitch || note.pitch > filter.max_pitch {
        return false;
    }
    if note.velocity < filter.min_velocity || note.velocity > filter.max_velocity {
        return false;
    }
    if !filter.channels.is_empty() && !filter.channels.contains(&note.channel) {
        return false;
    }
    true
}

fn round_and_clamp(value: f64, min_bound: u8, max_bound: u8) -> (u8, bool) {
    let rounded = value.round();
    let min_f = f64::from(min_bound);
    let max_f = f64::from(max_bound);
    if rounded < min_f {
        (min_bound, true)
    } else if rounded > max_f {
        (max_bound, true)
    } else {
        (rounded as u8, false)
    }
}

fn summarize_deltas(
    inspected_count: usize,
    deltas: &BTreeMap<u64, NoteVelocityDelta>,
    clamped_count: usize,
) -> UndoPreviewSummary {
    let matched_count = deltas.len();
    let mut changed_count = 0usize;
    let mut unchanged_count = 0usize;
    let mut min_after: Option<u8> = None;
    let mut max_after: Option<u8> = None;
    let mut sum_before = 0f64;
    let mut sum_after = 0f64;
    let mut max_abs_delta = 0u8;
    for delta in deltas.values() {
        sum_before += f64::from(delta.original_velocity);
        sum_after += f64::from(delta.planned_velocity);
        if delta.planned_velocity != delta.original_velocity {
            changed_count += 1;
        } else {
            unchanged_count += 1;
        }
        min_after = Some(match min_after {
            Some(current) => current.min(delta.planned_velocity),
            None => delta.planned_velocity,
        });
        max_after = Some(match max_after {
            Some(current) => current.max(delta.planned_velocity),
            None => delta.planned_velocity,
        });
        let abs_delta = delta.signed_delta.unsigned_abs().min(u16::from(u8::MAX)) as u8;
        if abs_delta > max_abs_delta {
            max_abs_delta = abs_delta;
        }
    }
    let denom = if matched_count == 0 {
        1.0
    } else {
        matched_count as f64
    };
    UndoPreviewSummary {
        inspected_count,
        matched_count,
        changed_count,
        unchanged_count,
        min_after,
        max_after,
        mean_before: if matched_count == 0 {
            0.0
        } else {
            sum_before / denom
        },
        mean_after: if matched_count == 0 {
            0.0
        } else {
            sum_after / denom
        },
        max_abs_delta,
        clamped_count,
    }
}

pub fn plan_velocity_brush(
    notes: &[MidiNoteEvent],
    spec: &VelocityBrushSpec,
) -> Result<VelocityEditPlan, VelocityError> {
    validate_spec(spec)?;
    validate_note_slice(notes)?;

    let mut deltas = BTreeMap::new();
    let mut skipped_note_ids = BTreeSet::new();
    let mut clamped_count = 0usize;

    for note in notes {
        if !note_matches_filter(note, &spec.filter) {
            skipped_note_ids.insert(note.note_id);
            continue;
        }
        let pos = normalize_tick_position(note.tick, spec.filter.start_tick, spec.filter.end_tick);
        let base_value = evaluate_ramp_normalized(&spec.mode, note.velocity, pos)?;
        let is_boundary = note.tick == spec.filter.start_tick || note.tick == spec.filter.end_tick;
        let (jitter_applied, eff_min, eff_max) = match &spec.jitter {
            Some(constraint) => {
                let offset =
                    deterministic_jitter_offset(note.note_id, note.tick, constraint, is_boundary);
                (
                    offset,
                    spec.output_min.max(constraint.min_clamp),
                    spec.output_max.min(constraint.max_clamp),
                )
            }
            None => (0, spec.output_min, spec.output_max),
        };
        if eff_min > eff_max {
            return Err(VelocityError::InvalidVelocityRange {
                min: eff_min,
                max: eff_max,
            });
        }
        let candidate = base_value + f64::from(jitter_applied);
        let (planned_velocity, was_clamped) = round_and_clamp(candidate, eff_min, eff_max);
        if was_clamped {
            clamped_count += 1;
        }
        let signed_delta = i16::from(planned_velocity) - i16::from(note.velocity);
        deltas.insert(
            note.note_id,
            NoteVelocityDelta {
                note_id: note.note_id,
                tick: note.tick,
                pitch: note.pitch,
                channel: note.channel,
                original_velocity: note.velocity,
                planned_velocity,
                signed_delta,
                normalized_position: pos,
                jitter_applied,
            },
        );
    }

    let summary = summarize_deltas(notes.len(), &deltas, clamped_count);
    Ok(VelocityEditPlan {
        revision_id: spec.revision_id,
        filter: spec.filter.clone(),
        deltas,
        skipped_note_ids,
        summary,
    })
}

pub fn plan_polyline_brush(
    notes: &[MidiNoteEvent],
    anchors: &[BrushStrokeAnchor],
    filter: &SelectionFilter,
    jitter: Option<&JitterConstraint>,
    output_min: u8,
    output_max: u8,
    revision_id: u64,
) -> Result<VelocityEditPlan, VelocityError> {
    validate_stroke_path(anchors)?;
    filter.validate()?;
    validate_note_slice(notes)?;
    if output_min > output_max || output_max > MIDI_MAX_VALUE {
        return Err(VelocityError::InvalidVelocityRange {
            min: output_min,
            max: output_max,
        });
    }
    if let Some(constraint) = jitter {
        constraint.validate()?;
    }

    let mut deltas = BTreeMap::new();
    let mut skipped_note_ids = BTreeSet::new();
    let mut clamped_count = 0usize;

    for note in notes {
        if !note_matches_filter(note, filter) {
            skipped_note_ids.insert(note.note_id);
            continue;
        }
        let pos = normalize_tick_position(note.tick, filter.start_tick, filter.end_tick);
        let base_velocity = evaluate_stroke_polyline(anchors, note.tick)?;
        let is_boundary = note.tick == filter.start_tick || note.tick == filter.end_tick;
        let (jitter_applied, eff_min, eff_max) = match jitter {
            Some(constraint) => {
                let offset =
                    deterministic_jitter_offset(note.note_id, note.tick, constraint, is_boundary);
                (
                    offset,
                    output_min.max(constraint.min_clamp),
                    output_max.min(constraint.max_clamp),
                )
            }
            None => (0, output_min, output_max),
        };
        if eff_min > eff_max {
            return Err(VelocityError::InvalidVelocityRange {
                min: eff_min,
                max: eff_max,
            });
        }
        let candidate = f64::from(base_velocity) + f64::from(jitter_applied);
        let (planned_velocity, was_clamped) = round_and_clamp(candidate, eff_min, eff_max);
        if was_clamped {
            clamped_count += 1;
        }
        let signed_delta = i16::from(planned_velocity) - i16::from(note.velocity);
        deltas.insert(
            note.note_id,
            NoteVelocityDelta {
                note_id: note.note_id,
                tick: note.tick,
                pitch: note.pitch,
                channel: note.channel,
                original_velocity: note.velocity,
                planned_velocity,
                signed_delta,
                normalized_position: pos,
                jitter_applied,
            },
        );
    }

    let summary = summarize_deltas(notes.len(), &deltas, clamped_count);
    Ok(VelocityEditPlan {
        revision_id,
        filter: filter.clone(),
        deltas,
        skipped_note_ids,
        summary,
    })
}

pub fn apply_edit_plan(
    notes: &[MidiNoteEvent],
    plan: &VelocityEditPlan,
) -> Result<(Vec<MidiNoteEvent>, UndoToken), VelocityError> {
    validate_note_slice(notes)?;
    if plan.deltas.is_empty() {
        return Err(VelocityError::EmptyPreviewPlan);
    }
    let mut index_by_id = BTreeMap::new();
    for (idx, note) in notes.iter().enumerate() {
        index_by_id.insert(note.note_id, idx);
    }
    let mut updated = notes.to_vec();
    let mut previous_velocities = BTreeMap::new();
    let mut applied_velocities = BTreeMap::new();
    for (&note_id, delta) in &plan.deltas {
        let Some(&idx) = index_by_id.get(&note_id) else {
            return Err(VelocityError::NoteNotFound { note_id });
        };
        let actual = updated[idx].velocity;
        if actual != delta.original_velocity {
            return Err(VelocityError::RevisionConflict {
                note_id,
                expected: delta.original_velocity,
                actual,
            });
        }
        validate_velocity_byte("planned_velocity", delta.planned_velocity)?;
        previous_velocities.insert(note_id, actual);
        applied_velocities.insert(note_id, delta.planned_velocity);
        updated[idx].velocity = delta.planned_velocity;
    }
    let token = UndoToken {
        revision_id: plan.revision_id,
        previous_velocities,
        applied_velocities,
    };
    Ok((updated, token))
}

pub fn revert_with_undo_token(
    notes: &[MidiNoteEvent],
    token: &UndoToken,
) -> Result<Vec<MidiNoteEvent>, VelocityError> {
    validate_note_slice(notes)?;
    if token.previous_velocities.is_empty() {
        return Err(VelocityError::EmptyPreviewPlan);
    }
    let mut index_by_id = BTreeMap::new();
    for (idx, note) in notes.iter().enumerate() {
        index_by_id.insert(note.note_id, idx);
    }
    let mut restored = notes.to_vec();
    for (&note_id, &prev) in &token.previous_velocities {
        let Some(&idx) = index_by_id.get(&note_id) else {
            return Err(VelocityError::NoteNotFound { note_id });
        };
        let Some(&expected_applied) = token.applied_velocities.get(&note_id) else {
            return Err(VelocityError::NoteNotFound { note_id });
        };
        let actual = restored[idx].velocity;
        if actual != expected_applied {
            return Err(VelocityError::RevisionConflict {
                note_id,
                expected: expected_applied,
                actual,
            });
        }
        validate_velocity_byte("previous_velocity", prev)?;
        restored[idx].velocity = prev;
    }
    Ok(restored)
}

pub fn build_inverse_plan(plan: &VelocityEditPlan) -> Result<VelocityEditPlan, VelocityError> {
    if plan.deltas.is_empty() {
        return Err(VelocityError::EmptyPreviewPlan);
    }
    let mut inverted = BTreeMap::new();
    for (&note_id, delta) in &plan.deltas {
        inverted.insert(
            note_id,
            NoteVelocityDelta {
                note_id,
                tick: delta.tick,
                pitch: delta.pitch,
                channel: delta.channel,
                original_velocity: delta.planned_velocity,
                planned_velocity: delta.original_velocity,
                signed_delta: i16::from(delta.original_velocity)
                    - i16::from(delta.planned_velocity),
                normalized_position: delta.normalized_position,
                jitter_applied: delta.jitter_applied.saturating_neg(),
            },
        );
    }
    let summary = summarize_deltas(plan.summary.inspected_count, &inverted, 0);
    Ok(VelocityEditPlan {
        revision_id: plan.revision_id.saturating_add(1),
        filter: plan.filter.clone(),
        deltas: inverted,
        skipped_note_ids: plan.skipped_note_ids.clone(),
        summary,
    })
}

pub fn compose_edit_plans(
    first: &VelocityEditPlan,
    second: &VelocityEditPlan,
) -> Result<VelocityEditPlan, VelocityError> {
    if first.deltas.is_empty() && second.deltas.is_empty() {
        return Err(VelocityError::EmptyPreviewPlan);
    }
    let mut merged = first.deltas.clone();
    for (&note_id, next_delta) in &second.deltas {
        if let Some(prev_delta) = merged.get_mut(&note_id) {
            if prev_delta.planned_velocity != next_delta.original_velocity {
                return Err(VelocityError::RevisionConflict {
                    note_id,
                    expected: prev_delta.planned_velocity,
                    actual: next_delta.original_velocity,
                });
            }
            prev_delta.planned_velocity = next_delta.planned_velocity;
            prev_delta.signed_delta =
                i16::from(prev_delta.planned_velocity) - i16::from(prev_delta.original_velocity);
            prev_delta.jitter_applied = prev_delta
                .jitter_applied
                .saturating_add(next_delta.jitter_applied);
        } else {
            merged.insert(note_id, next_delta.clone());
        }
    }
    let mut skipped = first.skipped_note_ids.clone();
    skipped.extend(second.skipped_note_ids.iter().copied());
    for &note_id in merged.keys() {
        skipped.remove(&note_id);
    }
    let inspected_count = first
        .summary
        .inspected_count
        .max(second.summary.inspected_count);
    let summary = summarize_deltas(
        inspected_count,
        &merged,
        first
            .summary
            .clamped_count
            .saturating_add(second.summary.clamped_count),
    );
    Ok(VelocityEditPlan {
        revision_id: second.revision_id,
        filter: second.filter.clone(),
        deltas: merged,
        skipped_note_ids: skipped,
        summary,
    })
}

#[cfg(test)]
mod tests;
