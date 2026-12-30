use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::id::NoteId;
use crate::model::{MidiClip, MidiVelocity};
use crate::mpe_expression::error::MpeExpressionError;
use crate::timebase::Tick;

pub const MIN_DYNAMICS_RATIO: f64 = 0.2;
pub const MAX_DYNAMICS_RATIO: f64 = 2.5;
pub const MIN_RAMP_EXPONENT: f64 = 0.2;
pub const MAX_RAMP_EXPONENT: f64 = 5.0;
pub const MAX_RANDOMIZE_AMOUNT: u8 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VelocityStrokePoint {
    pub tick: Tick,
    pub velocity_norm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VelocityBrushInterpolation {
    #[default]
    Smooth,
    Stepped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VelocityBrushStroke {
    pub points: Vec<VelocityStrokePoint>,
    pub interpolation: VelocityBrushInterpolation,
    pub blend: f64,
}

impl VelocityBrushStroke {
    pub fn validate(&self) -> Result<(), MpeExpressionError> {
        if self.points.is_empty() {
            return Err(MpeExpressionError::InvalidBrushStroke {
                reason: "brush stroke must contain at least one point".to_owned(),
            });
        }
        if !self.blend.is_finite() {
            return Err(MpeExpressionError::NonFiniteValue {
                field: "blend",
                value: self.blend,
            });
        }
        if !(0.0..=1.0).contains(&self.blend) {
            return Err(MpeExpressionError::OutOfRange {
                field: "blend",
                value: self.blend,
                min: 0.0,
                max: 1.0,
            });
        }
        for pt in &self.points {
            if !pt.velocity_norm.is_finite() {
                return Err(MpeExpressionError::NonFiniteValue {
                    field: "velocity_norm",
                    value: pt.velocity_norm,
                });
            }
            if !(0.0..=1.0).contains(&pt.velocity_norm) {
                return Err(MpeExpressionError::OutOfRange {
                    field: "velocity_norm",
                    value: pt.velocity_norm,
                    min: 0.0,
                    max: 1.0,
                });
            }
        }
        Ok(())
    }

    pub fn evaluate_velocity_at(&self, tick: Tick) -> Option<u8> {
        let mut sorted = self.points.clone();
        sorted.sort_by_key(|p| p.tick);
        let first = sorted.first()?;
        let last = sorted.last()?;
        if tick < first.tick || tick > last.tick {
            return None;
        }
        let norm = if sorted.len() == 1 || first.tick == last.tick {
            first.velocity_norm
        } else {
            let idx = sorted.partition_point(|p| p.tick < tick);
            if idx == 0 {
                sorted[0].velocity_norm
            } else if idx >= sorted.len() {
                last.velocity_norm
            } else {
                let a = sorted[idx - 1];
                let b = sorted[idx];
                match self.interpolation {
                    VelocityBrushInterpolation::Stepped => a.velocity_norm,
                    VelocityBrushInterpolation::Smooth => {
                        let span = b.tick.get().saturating_sub(a.tick.get());
                        if span == 0 {
                            b.velocity_norm
                        } else {
                            let progress = (tick.get().saturating_sub(a.tick.get()) as f64
                                / span as f64)
                                .clamp(0.0, 1.0);
                            a.velocity_norm + (b.velocity_norm - a.velocity_norm) * progress
                        }
                    }
                }
            }
        };
        Some(norm_to_midi_velocity(norm))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case")]
pub enum VelocityRampCurve {
    #[default]
    Linear,
    Exponential {
        exponent: f64,
    },
    SCurve,
}

impl VelocityRampCurve {
    pub fn validate(self) -> Result<(), MpeExpressionError> {
        if let Self::Exponential { exponent } = self {
            if !exponent.is_finite() {
                return Err(MpeExpressionError::NonFiniteValue {
                    field: "exponent",
                    value: exponent,
                });
            }
            if !(MIN_RAMP_EXPONENT..=MAX_RAMP_EXPONENT).contains(&exponent) {
                return Err(MpeExpressionError::OutOfRange {
                    field: "exponent",
                    value: exponent,
                    min: MIN_RAMP_EXPONENT,
                    max: MAX_RAMP_EXPONENT,
                });
            }
        }
        Ok(())
    }

    pub fn shape(self, progress: f64) -> f64 {
        let u = progress.clamp(0.0, 1.0);
        match self {
            Self::Linear => u,
            Self::Exponential { exponent } => {
                u.powf(exponent.clamp(MIN_RAMP_EXPONENT, MAX_RAMP_EXPONENT))
            }
            Self::SCurve => u * u * (3.0 - 2.0 * u),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VelocityRampSpec {
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub start_velocity: u8,
    pub end_velocity: u8,
    pub curve: VelocityRampCurve,
}

impl VelocityRampSpec {
    pub fn validate(&self) -> Result<(), MpeExpressionError> {
        if !(1..=127).contains(&self.start_velocity) {
            return Err(MpeExpressionError::OutOfRange {
                field: "start_velocity",
                value: f64::from(self.start_velocity),
                min: 1.0,
                max: 127.0,
            });
        }
        if !(1..=127).contains(&self.end_velocity) {
            return Err(MpeExpressionError::OutOfRange {
                field: "end_velocity",
                value: f64::from(self.end_velocity),
                min: 1.0,
                max: 127.0,
            });
        }
        self.curve.validate()
    }

    pub fn evaluate_at(&self, tick: Tick) -> u8 {
        let (lo_tick, hi_tick, lo_vel, hi_vel) = if self.start_tick <= self.end_tick {
            (
                self.start_tick.get(),
                self.end_tick.get(),
                f64::from(self.start_velocity),
                f64::from(self.end_velocity),
            )
        } else {
            (
                self.end_tick.get(),
                self.start_tick.get(),
                f64::from(self.end_velocity),
                f64::from(self.start_velocity),
            )
        };
        let span = hi_tick.saturating_sub(lo_tick);
        let progress = if span == 0 {
            1.0
        } else {
            (tick.get().saturating_sub(lo_tick) as f64 / span as f64).clamp(0.0, 1.0)
        };
        let shaped = self.curve.shape(progress);
        clamp_midi_velocity(lo_vel + (hi_vel - lo_vel) * shaped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VelocityDynamicsSpec {
    pub ratio: f64,
    pub pivot: u8,
    pub offset: i16,
    pub min_clamp: u8,
    pub max_clamp: u8,
}

impl Default for VelocityDynamicsSpec {
    fn default() -> Self {
        Self {
            ratio: 1.0,
            pivot: 64,
            offset: 0,
            min_clamp: 1,
            max_clamp: 127,
        }
    }
}

impl VelocityDynamicsSpec {
    pub fn validate(&self) -> Result<(), MpeExpressionError> {
        if !self.ratio.is_finite() {
            return Err(MpeExpressionError::NonFiniteValue {
                field: "ratio",
                value: self.ratio,
            });
        }
        if !(MIN_DYNAMICS_RATIO..=MAX_DYNAMICS_RATIO).contains(&self.ratio) {
            return Err(MpeExpressionError::OutOfRange {
                field: "ratio",
                value: self.ratio,
                min: MIN_DYNAMICS_RATIO,
                max: MAX_DYNAMICS_RATIO,
            });
        }
        if !(1..=127).contains(&self.pivot) {
            return Err(MpeExpressionError::OutOfRange {
                field: "pivot",
                value: f64::from(self.pivot),
                min: 1.0,
                max: 127.0,
            });
        }
        if !(1..=127).contains(&self.min_clamp) || !(1..=127).contains(&self.max_clamp) {
            return Err(MpeExpressionError::InvalidVelocityRange {
                min: self.min_clamp,
                max: self.max_clamp,
            });
        }
        if self.min_clamp > self.max_clamp {
            return Err(MpeExpressionError::InvalidVelocityRange {
                min: self.min_clamp,
                max: self.max_clamp,
            });
        }
        Ok(())
    }

    pub fn transform(&self, velocity: u8) -> u8 {
        let pivot = f64::from(self.pivot);
        let scaled = pivot + (f64::from(velocity) - pivot) * self.ratio + f64::from(self.offset);
        let clamped = scaled
            .round()
            .clamp(f64::from(self.min_clamp), f64::from(self.max_clamp));
        clamp_midi_velocity(clamped)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VelocityRandomizeSpec {
    pub amount: u8,
    pub seed: u64,
    pub min_clamp: u8,
    pub max_clamp: u8,
}

impl Default for VelocityRandomizeSpec {
    fn default() -> Self {
        Self {
            amount: 12,
            seed: 42,
            min_clamp: 1,
            max_clamp: 127,
        }
    }
}

impl VelocityRandomizeSpec {
    pub fn validate(&self) -> Result<(), MpeExpressionError> {
        if self.amount > MAX_RANDOMIZE_AMOUNT {
            return Err(MpeExpressionError::OutOfRange {
                field: "amount",
                value: f64::from(self.amount),
                min: 0.0,
                max: f64::from(MAX_RANDOMIZE_AMOUNT),
            });
        }
        if !(1..=127).contains(&self.min_clamp)
            || !(1..=127).contains(&self.max_clamp)
            || self.min_clamp > self.max_clamp
        {
            return Err(MpeExpressionError::InvalidVelocityRange {
                min: self.min_clamp,
                max: self.max_clamp,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VelocityEditTarget {
    AllNotes,
    SelectedNotes(BTreeSet<NoteId>),
}

impl VelocityEditTarget {
    pub fn includes(&self, note_id: NoteId) -> bool {
        match self {
            Self::AllNotes => true,
            Self::SelectedNotes(set) => set.contains(&note_id),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VelocityDeltaBatch {
    pub before: BTreeMap<NoteId, u8>,
    pub after: BTreeMap<NoteId, u8>,
}

impl VelocityDeltaBatch {
    pub fn is_empty(&self) -> bool {
        self.before.is_empty()
    }

    pub fn affected_count(&self) -> usize {
        self.after.len()
    }
}

fn norm_to_midi_velocity(norm: f64) -> u8 {
    clamp_midi_velocity(1.0 + norm.clamp(0.0, 1.0) * 126.0)
}

fn clamp_midi_velocity(value: f64) -> u8 {
    (value.round().clamp(1.0, 127.0)) as u8
}

fn set_note_velocity(
    clip: &mut MidiClip,
    note_id: NoteId,
    value: u8,
) -> Result<(), MpeExpressionError> {
    let vel = MidiVelocity::new(value).map_err(|_| MpeExpressionError::OutOfRange {
        field: "velocity",
        value: f64::from(value),
        min: 1.0,
        max: 127.0,
    })?;
    let note = clip
        .notes
        .get_mut(&note_id)
        .ok_or(MpeExpressionError::NoteNotFound(note_id))?;
    note.velocity = vel;
    Ok(())
}

pub fn apply_velocity_brush(
    clip: &mut MidiClip,
    target: &VelocityEditTarget,
    stroke: &VelocityBrushStroke,
) -> Result<VelocityDeltaBatch, MpeExpressionError> {
    stroke.validate()?;
    let mut sorted = stroke.points.clone();
    sorted.sort_by_key(|p| p.tick);
    let min_tick = sorted[0].tick;
    let max_tick = sorted[sorted.len() - 1].tick;

    let mut before = BTreeMap::new();
    let mut after = BTreeMap::new();

    for (&note_id, note) in &clip.notes {
        if !target.includes(note_id) {
            continue;
        }
        let t = note.start_offset;
        if t < min_tick || t > max_tick {
            continue;
        }
        let norm = if sorted.len() == 1 || min_tick == max_tick {
            sorted[0].velocity_norm
        } else {
            let idx = sorted.partition_point(|p| p.tick < t);
            if idx == 0 {
                sorted[0].velocity_norm
            } else if idx >= sorted.len() {
                sorted[sorted.len() - 1].velocity_norm
            } else {
                let a = sorted[idx - 1];
                let b = sorted[idx];
                match stroke.interpolation {
                    VelocityBrushInterpolation::Stepped => a.velocity_norm,
                    VelocityBrushInterpolation::Smooth => {
                        let span = b.tick.get().saturating_sub(a.tick.get());
                        if span == 0 {
                            b.velocity_norm
                        } else {
                            let progress = (t.get().saturating_sub(a.tick.get()) as f64
                                / span as f64)
                                .clamp(0.0, 1.0);
                            a.velocity_norm + (b.velocity_norm - a.velocity_norm) * progress
                        }
                    }
                }
            }
        };
        let old_vel = note.velocity.get();
        let target_vel = f64::from(norm_to_midi_velocity(norm));
        let blended = f64::from(old_vel) + (target_vel - f64::from(old_vel)) * stroke.blend;
        let new_vel = clamp_midi_velocity(blended);
        before.insert(note_id, old_vel);
        after.insert(note_id, new_vel);
    }

    for (&note_id, &vel) in &after {
        set_note_velocity(clip, note_id, vel)?;
    }

    Ok(VelocityDeltaBatch { before, after })
}

pub fn apply_velocity_ramp(
    clip: &mut MidiClip,
    target: &VelocityEditTarget,
    spec: &VelocityRampSpec,
) -> Result<VelocityDeltaBatch, MpeExpressionError> {
    spec.validate()?;
    let lo_tick = spec.start_tick.min(spec.end_tick);
    let hi_tick = spec.start_tick.max(spec.end_tick);

    let mut before = BTreeMap::new();
    let mut after = BTreeMap::new();

    for (&note_id, note) in &clip.notes {
        if !target.includes(note_id) {
            continue;
        }
        if note.start_offset < lo_tick || note.start_offset > hi_tick {
            continue;
        }
        let old_vel = note.velocity.get();
        let new_vel = spec.evaluate_at(note.start_offset);
        before.insert(note_id, old_vel);
        after.insert(note_id, new_vel);
    }

    for (&note_id, &vel) in &after {
        set_note_velocity(clip, note_id, vel)?;
    }

    Ok(VelocityDeltaBatch { before, after })
}

pub fn apply_velocity_dynamics(
    clip: &mut MidiClip,
    target: &VelocityEditTarget,
    spec: &VelocityDynamicsSpec,
) -> Result<VelocityDeltaBatch, MpeExpressionError> {
    spec.validate()?;
    let mut before = BTreeMap::new();
    let mut after = BTreeMap::new();

    for (&note_id, note) in &clip.notes {
        if !target.includes(note_id) {
            continue;
        }
        let old_vel = note.velocity.get();
        let new_vel = spec.transform(old_vel);
        before.insert(note_id, old_vel);
        after.insert(note_id, new_vel);
    }

    for (&note_id, &vel) in &after {
        set_note_velocity(clip, note_id, vel)?;
    }

    Ok(VelocityDeltaBatch { before, after })
}

fn splitmix64_next(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

pub fn apply_velocity_randomize(
    clip: &mut MidiClip,
    target: &VelocityEditTarget,
    spec: &VelocityRandomizeSpec,
) -> Result<VelocityDeltaBatch, MpeExpressionError> {
    spec.validate()?;
    let mut before = BTreeMap::new();
    let mut after = BTreeMap::new();
    let mut rng_state = spec.seed;
    let span = i64::from(spec.amount) * 2 + 1;

    for (&note_id, note) in &clip.notes {
        if !target.includes(note_id) {
            continue;
        }
        let old_vel = note.velocity.get();
        let delta = if spec.amount == 0 {
            0
        } else {
            let r = (splitmix64_next(&mut rng_state) % (span as u64)) as i64;
            r - i64::from(spec.amount)
        };
        let raw = i64::from(old_vel) + delta;
        let clamped = raw.clamp(i64::from(spec.min_clamp), i64::from(spec.max_clamp)) as u8;
        before.insert(note_id, old_vel);
        after.insert(note_id, clamped);
    }

    for (&note_id, &vel) in &after {
        set_note_velocity(clip, note_id, vel)?;
    }

    Ok(VelocityDeltaBatch { before, after })
}
