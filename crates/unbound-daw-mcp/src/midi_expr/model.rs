use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use unbound_daw_core::automation::{
    AutomationCurve, AutomationLane, MAX_AUTOMATION_TENSION, MIN_AUTOMATION_TENSION,
};
use unbound_daw_core::id::{AutomationLaneId, ClipId, NoteId, TrackId};
use unbound_daw_core::model::{MidiClip, MidiNote, Project};
use unbound_daw_core::patch::FiniteF64;

use crate::error::McpError;

pub const MIDI_CC_MIN: u8 = 0;
pub const MIDI_CC_MAX: u8 = 127;
pub const MIDI_CC_VALUE_MIN: u8 = 0;
pub const MIDI_CC_VALUE_MAX: u8 = 127;
pub const MIDI_PITCH_BEND_MIN: i16 = -8192;
pub const MIDI_PITCH_BEND_MAX: i16 = 8191;
pub const DEFAULT_BEND_RANGE_SEMITONES: f64 = 2.0;
pub const MAX_BEND_RANGE_SEMITONES: f64 = 48.0;
pub const MAX_INTERPOLATION_STEPS: usize = 256;
pub const MAX_HUMANIZE_TIMING_TICKS: u64 = 240;
pub const MAX_HUMANIZE_VELOCITY_DELTA: u8 = 64;

pub const MIDI_EXPR_EXTRA_KEY: &str = "midi_expr";
pub const NOTE_TIMING_DELTA_KEY: &str = "midi_expr_timing_delta_ticks";
pub const NOTE_VELOCITY_DELTA_KEY: &str = "midi_expr_velocity_delta";
pub const NOTE_HUMANIZE_SEED_KEY: &str = "midi_expr_humanize_seed";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MidiExprInterpolation {
    Step,
    #[default]
    Linear,
    Exponential,
}

impl MidiExprInterpolation {
    pub fn to_automation_curve(self, tension: f64) -> Result<AutomationCurve, McpError> {
        match self {
            Self::Step => Ok(AutomationCurve::Step),
            Self::Linear => Ok(AutomationCurve::Linear),
            Self::Exponential => {
                let finite = FiniteF64::new(tension)
                    .map_err(|err| McpError::invalid_field("tension", err.to_string()))?;
                Ok(AutomationCurve::Exponential { tension: finite })
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MidiCcPoint {
    pub tick: u64,
    pub value: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MidiPitchBendPoint {
    pub tick: u64,
    pub value: i16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MidiExprKind {
    Cc,
    PitchBend,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct MidiExprLaneMeta {
    pub schema_version: u32,
    pub track_id: u64,
    pub clip_id: u64,
    pub kind: MidiExprKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cc: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bend_range_semitones: Option<f64>,
    pub interpolation: MidiExprInterpolation,
    pub tension: f64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cc_points: Vec<MidiCcPoint>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pitch_bend_points: Vec<MidiPitchBendPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiCcLaneView {
    pub lane_id: AutomationLaneId,
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub cc: u8,
    pub interpolation: MidiExprInterpolation,
    pub tension: f64,
    pub enabled: bool,
    pub points: Vec<MidiCcPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MidiPitchBendLaneView {
    pub lane_id: AutomationLaneId,
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub bend_range_semitones: f64,
    pub interpolation: MidiExprInterpolation,
    pub tension: f64,
    pub enabled: bool,
    pub points: Vec<MidiPitchBendPoint>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NoteMicroTimingView {
    pub note_id: NoteId,
    pub start_offset: u64,
    pub duration: u64,
    pub pitch: u8,
    pub velocity: u8,
    pub timing_delta_ticks: i64,
    pub velocity_delta: i16,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub humanize_seed: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClipMidiExpressionView {
    pub track_id: TrackId,
    pub clip_id: ClipId,
    pub clip_start: u64,
    pub clip_duration: u64,
    pub cc_lanes: Vec<MidiCcLaneView>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch_bend: Option<MidiPitchBendLaneView>,
    pub notes: Vec<NoteMicroTimingView>,
}

#[derive(Debug, Clone, Copy)]
pub struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    pub const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    pub fn next_signed_range(&mut self, max_abs: i64) -> i64 {
        if max_abs <= 0 {
            return 0;
        }
        let span = (max_abs as u64).saturating_mul(2).saturating_add(1);
        let raw = self.next_u64() % span;
        (raw as i64) - max_abs
    }
}

pub fn validate_cc_number(cc: u8) -> Result<u8, McpError> {
    if cc > MIDI_CC_MAX {
        return Err(McpError::invalid_field(
            "cc",
            format!("cc must be in {MIDI_CC_MIN}..={MIDI_CC_MAX}, got {cc}"),
        ));
    }
    Ok(cc)
}

pub fn validate_tension(tension: f64) -> Result<f64, McpError> {
    if !tension.is_finite() || !(MIN_AUTOMATION_TENSION..=MAX_AUTOMATION_TENSION).contains(&tension)
    {
        return Err(McpError::invalid_field(
            "tension",
            format!(
                "tension must be finite and in {MIN_AUTOMATION_TENSION}..={MAX_AUTOMATION_TENSION}"
            ),
        ));
    }
    Ok(tension)
}

pub fn validate_bend_range(bend_range_semitones: f64) -> Result<f64, McpError> {
    if !bend_range_semitones.is_finite()
        || bend_range_semitones <= 0.0
        || bend_range_semitones > MAX_BEND_RANGE_SEMITONES
    {
        return Err(McpError::invalid_field(
            "bend_range_semitones",
            format!("bend_range_semitones must be finite and in (0.0, {MAX_BEND_RANGE_SEMITONES}]"),
        ));
    }
    Ok(bend_range_semitones)
}

pub fn validate_cc_points(
    points: &[MidiCcPoint],
    clip_duration: Option<u64>,
) -> Result<Vec<MidiCcPoint>, McpError> {
    if points.is_empty() {
        return Err(McpError::invalid_field(
            "points",
            "points must contain at least one CC event",
        ));
    }
    let mut normalized: BTreeMap<u64, u8> = BTreeMap::new();
    for point in points {
        if point.value > MIDI_CC_VALUE_MAX {
            return Err(McpError::invalid_field(
                "points",
                format!(
                    "CC value must be in {MIDI_CC_VALUE_MIN}..={MIDI_CC_VALUE_MAX}, got {}",
                    point.value
                ),
            ));
        }
        if let Some(limit) = clip_duration
            && point.tick > limit
        {
            return Err(McpError::invalid_field(
                "points",
                format!("CC tick {} exceeds clip duration {limit}", point.tick),
            ));
        }
        normalized.insert(point.tick, point.value);
    }
    Ok(normalized
        .into_iter()
        .map(|(tick, value)| MidiCcPoint { tick, value })
        .collect())
}

pub fn validate_pitch_bend_points(
    points: &[MidiPitchBendPoint],
    clip_duration: Option<u64>,
) -> Result<Vec<MidiPitchBendPoint>, McpError> {
    if points.is_empty() {
        return Err(McpError::invalid_field(
            "points",
            "points must contain at least one pitch bend event",
        ));
    }
    let mut normalized: BTreeMap<u64, i16> = BTreeMap::new();
    for point in points {
        if !(MIDI_PITCH_BEND_MIN..=MIDI_PITCH_BEND_MAX).contains(&point.value) {
            return Err(McpError::invalid_field(
                "points",
                format!(
                    "pitch bend value must be in {MIDI_PITCH_BEND_MIN}..={MIDI_PITCH_BEND_MAX}, got {}",
                    point.value
                ),
            ));
        }
        if let Some(limit) = clip_duration
            && point.tick > limit
        {
            return Err(McpError::invalid_field(
                "points",
                format!(
                    "pitch bend tick {} exceeds clip duration {limit}",
                    point.tick
                ),
            ));
        }
        normalized.insert(point.tick, point.value);
    }
    Ok(normalized
        .into_iter()
        .map(|(tick, value)| MidiPitchBendPoint { tick, value })
        .collect())
}

fn shape_ratio(t: f64, interpolation: MidiExprInterpolation, tension: f64) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    match interpolation {
        MidiExprInterpolation::Step => 0.0,
        MidiExprInterpolation::Linear => clamped,
        MidiExprInterpolation::Exponential => {
            let exp = (2.0_f64).powf(tension * 3.0);
            clamped.powf(exp)
        }
    }
}

pub fn interpolate_cc_curve(
    points: &[MidiCcPoint],
    interpolation: MidiExprInterpolation,
    tension: f64,
    sample_steps: Option<usize>,
) -> Result<Vec<MidiCcPoint>, McpError> {
    let sorted = validate_cc_points(points, None)?;
    let Some(steps) = sample_steps else {
        return Ok(sorted);
    };
    if steps == 0 || steps > MAX_INTERPOLATION_STEPS {
        return Err(McpError::invalid_field(
            "sample_steps",
            format!("sample_steps must be in 1..={MAX_INTERPOLATION_STEPS}"),
        ));
    }
    if sorted.len() < 2 {
        return Ok(sorted);
    }
    let mut sampled: BTreeMap<u64, u8> = BTreeMap::new();
    for pair in sorted.windows(2) {
        let a = pair[0];
        let b = pair[1];
        sampled.insert(a.tick, a.value);
        let tick_span = b.tick.saturating_sub(a.tick);
        if tick_span > 1 {
            for step in 1..steps {
                let t = (step as f64) / (steps as f64);
                let tick = a.tick + ((tick_span as f64) * t).round() as u64;
                if tick > a.tick && tick < b.tick {
                    let shaped = shape_ratio(t, interpolation, tension);
                    let val =
                        f64::from(a.value) + (f64::from(b.value) - f64::from(a.value)) * shaped;
                    sampled.insert(
                        tick,
                        val.round()
                            .clamp(f64::from(MIDI_CC_VALUE_MIN), f64::from(MIDI_CC_VALUE_MAX))
                            as u8,
                    );
                }
            }
        }
        sampled.insert(b.tick, b.value);
    }
    Ok(sampled
        .into_iter()
        .map(|(tick, value)| MidiCcPoint { tick, value })
        .collect())
}

pub fn interpolate_pitch_bend_curve(
    points: &[MidiPitchBendPoint],
    interpolation: MidiExprInterpolation,
    tension: f64,
    sample_steps: Option<usize>,
) -> Result<Vec<MidiPitchBendPoint>, McpError> {
    let sorted = validate_pitch_bend_points(points, None)?;
    let Some(steps) = sample_steps else {
        return Ok(sorted);
    };
    if steps == 0 || steps > MAX_INTERPOLATION_STEPS {
        return Err(McpError::invalid_field(
            "sample_steps",
            format!("sample_steps must be in 1..={MAX_INTERPOLATION_STEPS}"),
        ));
    }
    if sorted.len() < 2 {
        return Ok(sorted);
    }
    let mut sampled: BTreeMap<u64, i16> = BTreeMap::new();
    for pair in sorted.windows(2) {
        let a = pair[0];
        let b = pair[1];
        sampled.insert(a.tick, a.value);
        let tick_span = b.tick.saturating_sub(a.tick);
        if tick_span > 1 {
            for step in 1..steps {
                let t = (step as f64) / (steps as f64);
                let tick = a.tick + ((tick_span as f64) * t).round() as u64;
                if tick > a.tick && tick < b.tick {
                    let shaped = shape_ratio(t, interpolation, tension);
                    let val =
                        f64::from(a.value) + (f64::from(b.value) - f64::from(a.value)) * shaped;
                    sampled.insert(
                        tick,
                        val.round().clamp(
                            f64::from(MIDI_PITCH_BEND_MIN),
                            f64::from(MIDI_PITCH_BEND_MAX),
                        ) as i16,
                    );
                }
            }
        }
        sampled.insert(b.tick, b.value);
    }
    Ok(sampled
        .into_iter()
        .map(|(tick, value)| MidiPitchBendPoint { tick, value })
        .collect())
}

pub(crate) fn parse_lane_meta(lane: &AutomationLane) -> Option<MidiExprLaneMeta> {
    let raw = lane.extra_fields.get(MIDI_EXPR_EXTRA_KEY)?;
    serde_json::from_value(raw.clone()).ok()
}

pub(crate) fn encode_lane_meta(meta: &MidiExprLaneMeta) -> Result<Value, McpError> {
    serde_json::to_value(meta).map_err(McpError::Serde)
}

pub(crate) fn note_micro_timing_view(note: &MidiNote) -> NoteMicroTimingView {
    let timing_delta_ticks = note
        .extra_fields
        .get(NOTE_TIMING_DELTA_KEY)
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let velocity_delta = note
        .extra_fields
        .get(NOTE_VELOCITY_DELTA_KEY)
        .and_then(Value::as_i64)
        .unwrap_or(0)
        .clamp(i64::from(i16::MIN), i64::from(i16::MAX)) as i16;
    let humanize_seed = note
        .extra_fields
        .get(NOTE_HUMANIZE_SEED_KEY)
        .and_then(Value::as_u64);
    NoteMicroTimingView {
        note_id: note.id,
        start_offset: note.start_offset.get(),
        duration: note.duration.get(),
        pitch: note.pitch.get(),
        velocity: note.velocity.get(),
        timing_delta_ticks,
        velocity_delta,
        humanize_seed,
    }
}

pub(crate) fn write_note_humanize_meta(
    extra_fields: &mut BTreeMap<String, Value>,
    timing_delta_ticks: i64,
    velocity_delta: i16,
    seed: u64,
) {
    extra_fields.insert(NOTE_TIMING_DELTA_KEY.to_string(), json!(timing_delta_ticks));
    extra_fields.insert(NOTE_VELOCITY_DELTA_KEY.to_string(), json!(velocity_delta));
    extra_fields.insert(NOTE_HUMANIZE_SEED_KEY.to_string(), json!(seed));
}

pub(crate) fn collect_clip_expression_view(
    project: &Project,
    track_id: TrackId,
    clip: &MidiClip,
) -> ClipMidiExpressionView {
    let mut cc_lanes = Vec::new();
    let mut pitch_bend = None;

    for (&lane_id, lane) in &project.automation_lanes {
        let Some(meta) = parse_lane_meta(lane) else {
            continue;
        };
        if meta.track_id != track_id.get() || meta.clip_id != clip.id.get() {
            continue;
        }
        match meta.kind {
            MidiExprKind::Cc => {
                if let Some(cc) = meta.cc {
                    cc_lanes.push(MidiCcLaneView {
                        lane_id,
                        track_id,
                        clip_id: clip.id,
                        cc,
                        interpolation: meta.interpolation,
                        tension: meta.tension,
                        enabled: lane.enabled,
                        points: meta.cc_points,
                    });
                }
            }
            MidiExprKind::PitchBend => {
                pitch_bend = Some(MidiPitchBendLaneView {
                    lane_id,
                    track_id,
                    clip_id: clip.id,
                    bend_range_semitones: meta
                        .bend_range_semitones
                        .unwrap_or(DEFAULT_BEND_RANGE_SEMITONES),
                    interpolation: meta.interpolation,
                    tension: meta.tension,
                    enabled: lane.enabled,
                    points: meta.pitch_bend_points,
                });
            }
        }
    }

    cc_lanes.sort_by_key(|lane| (lane.cc, lane.lane_id.get()));

    let notes = clip.notes.values().map(note_micro_timing_view).collect();

    ClipMidiExpressionView {
        track_id,
        clip_id: clip.id,
        clip_start: clip.start.get(),
        clip_duration: clip.duration.get(),
        cc_lanes,
        pitch_bend,
        notes,
    }
}
