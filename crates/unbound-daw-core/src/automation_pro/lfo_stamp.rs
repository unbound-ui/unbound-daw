use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};

use crate::timebase::{BpmMilli, PPQ, Tick, TickRange, TimeSignature};

use super::curves::ProCurveKind;
use super::{AutomationProError, ProAutomationPoint, ValueBounds, sort_and_dedup_points};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StampWaveform {
    #[default]
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SidechainPump,
}

impl StampWaveform {
    pub const ALL: [Self; 6] = [
        Self::Sine,
        Self::Triangle,
        Self::SawUp,
        Self::SawDown,
        Self::Square,
        Self::SidechainPump,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BeatDivision {
    Whole,
    Half,
    #[default]
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl BeatDivision {
    pub const ALL: [Self; 6] = [
        Self::Whole,
        Self::Half,
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::ThirtySecond,
    ];

    pub const fn straight_ticks(self) -> u64 {
        match self {
            Self::Whole => PPQ * 4,
            Self::Half => PPQ * 2,
            Self::Quarter => PPQ,
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
            Self::ThirtySecond => PPQ / 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RhythmModifier {
    #[default]
    Straight,
    Triplet,
    Dotted,
}

impl RhythmModifier {
    pub const ALL: [Self; 3] = [Self::Straight, Self::Triplet, Self::Dotted];
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct StampFadeEnvelope {
    pub fade_in_ratio: f64,
    pub fade_out_ratio: f64,
}

impl StampFadeEnvelope {
    pub const NONE: Self = Self {
        fade_in_ratio: 0.0,
        fade_out_ratio: 0.0,
    };

    pub fn new(fade_in_ratio: f64, fade_out_ratio: f64) -> Result<Self, AutomationProError> {
        let env = Self {
            fade_in_ratio,
            fade_out_ratio,
        };
        env.validate()?;
        Ok(env)
    }

    pub fn validate(&self) -> Result<(), AutomationProError> {
        for (field, val) in [
            ("fade_in_ratio", self.fade_in_ratio),
            ("fade_out_ratio", self.fade_out_ratio),
        ] {
            if !val.is_finite() {
                return Err(AutomationProError::NonFiniteValue { field });
            }
            if !(0.0..=1.0).contains(&val) {
                return Err(AutomationProError::OutOfRange {
                    field,
                    value: val,
                    min: 0.0,
                    max: 1.0,
                });
            }
        }
        let sum = self.fade_in_ratio + self.fade_out_ratio;
        if sum > 1.0 + 1e-9 {
            return Err(AutomationProError::InvalidFadeEnvelope { sum });
        }
        Ok(())
    }

    pub fn gain_at(&self, progress: f64) -> f64 {
        let p = progress.clamp(0.0, 1.0);
        let in_gain = if self.fade_in_ratio > 1e-9 && p < self.fade_in_ratio {
            (p / self.fade_in_ratio).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let out_gain = if self.fade_out_ratio > 1e-9 && p > 1.0 - self.fade_out_ratio {
            ((1.0 - p) / self.fade_out_ratio).clamp(0.0, 1.0)
        } else {
            1.0
        };
        in_gain.min(out_gain)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LfoStampConfig {
    pub waveform: StampWaveform,
    pub range: TickRange,
    pub bpm_milli: BpmMilli,
    pub time_signature: TimeSignature,
    pub division: BeatDivision,
    pub rhythm: RhythmModifier,
    pub phase_turns: f64,
    pub depth: f64,
    pub center_offset: f64,
    pub fade: StampFadeEnvelope,
    pub bounds: ValueBounds,
    pub subdivisions_per_cycle: u32,
}

impl LfoStampConfig {
    pub fn validate(&self) -> Result<(), AutomationProError> {
        if !self.phase_turns.is_finite() {
            return Err(AutomationProError::NonFiniteValue {
                field: "phase_turns",
            });
        }
        if !(0.0..=1.0).contains(&self.phase_turns) {
            return Err(AutomationProError::OutOfRange {
                field: "phase_turns",
                value: self.phase_turns,
                min: 0.0,
                max: 1.0,
            });
        }
        if !self.depth.is_finite() {
            return Err(AutomationProError::NonFiniteValue { field: "depth" });
        }
        if !(0.0..=1.0).contains(&self.depth) {
            return Err(AutomationProError::OutOfRange {
                field: "depth",
                value: self.depth,
                min: 0.0,
                max: 1.0,
            });
        }
        if !self.center_offset.is_finite() {
            return Err(AutomationProError::NonFiniteValue {
                field: "center_offset",
            });
        }
        if !self.bounds.contains(self.center_offset) {
            return Err(AutomationProError::OutOfRange {
                field: "center_offset",
                value: self.center_offset,
                min: self.bounds.min(),
                max: self.bounds.max(),
            });
        }
        self.fade.validate()?;
        if self.subdivisions_per_cycle < 2 {
            return Err(AutomationProError::InvalidSampleCount(
                self.subdivisions_per_cycle as usize,
            ));
        }
        Ok(())
    }
}

pub fn cycle_ticks(
    division: BeatDivision,
    rhythm: RhythmModifier,
    _time_signature: TimeSignature,
) -> u64 {
    let base = division.straight_ticks();
    match rhythm {
        RhythmModifier::Straight => base,
        RhythmModifier::Triplet => (base * 2) / 3,
        RhythmModifier::Dotted => (base * 3) / 2,
    }
}

fn eval_bipolar_waveform(waveform: StampWaveform, phase: f64) -> f64 {
    let p = phase.rem_euclid(1.0);
    match waveform {
        StampWaveform::Sine => (p * TAU).sin(),
        StampWaveform::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        StampWaveform::SawUp => 2.0 * p - 1.0,
        StampWaveform::SawDown => 1.0 - 2.0 * p,
        StampWaveform::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        StampWaveform::SidechainPump => {
            let shaped = 1.0 - (1.0 - p).powf(2.6);
            2.0 * shaped - 1.0
        }
    }
}

pub fn stamp_lfo_waveform(
    config: &LfoStampConfig,
) -> Result<Vec<ProAutomationPoint>, AutomationProError> {
    config.validate()?;

    let start_tick = config.range.start().get();
    let end_tick = config.range.end().get();
    let span_ticks = end_tick - start_tick;
    let period = cycle_ticks(config.division, config.rhythm, config.time_signature).max(1);
    let half_span = config.bounds.span() * 0.5;
    let curve_kind = match config.waveform {
        StampWaveform::Square => ProCurveKind::Step,
        _ => ProCurveKind::Linear,
    };

    let subdivisions = match config.waveform {
        StampWaveform::Square => 2_u64,
        StampWaveform::Triangle => 4_u64,
        StampWaveform::SawUp | StampWaveform::SawDown => {
            config.subdivisions_per_cycle.max(8) as u64
        }
        StampWaveform::Sine | StampWaveform::SidechainPump => {
            config.subdivisions_per_cycle.max(8) as u64
        }
    };

    let mut sample_ticks: Vec<u64> = Vec::new();
    let total_cycles = span_ticks.div_ceil(period);
    for cycle_idx in 0..=total_cycles {
        let cycle_start = start_tick.saturating_add(cycle_idx.saturating_mul(period));
        for sub in 0..subdivisions {
            let offset = (period * sub) / subdivisions;
            let tick = cycle_start.saturating_add(offset);
            if tick > end_tick {
                break;
            }
            if matches!(
                config.waveform,
                StampWaveform::SawUp | StampWaveform::SawDown | StampWaveform::SidechainPump
            ) && sub == 0
                && tick > start_tick
            {
                let pre_reset = tick.saturating_sub(1);
                if pre_reset >= start_tick {
                    sample_ticks.push(pre_reset);
                }
            }
            sample_ticks.push(tick);
        }
    }
    sample_ticks.push(end_tick);
    sample_ticks.sort_unstable();
    sample_ticks.dedup();

    let mut points = Vec::with_capacity(sample_ticks.len());
    for tick in sample_ticks {
        let rel = tick - start_tick;
        let progress = if span_ticks == 0 {
            0.0
        } else {
            rel as f64 / span_ticks as f64
        };
        let is_pre_reset = matches!(
            config.waveform,
            StampWaveform::SawUp | StampWaveform::SawDown | StampWaveform::SidechainPump
        ) && rel > 0
            && (rel + 1).is_multiple_of(period);
        let cycle_phase = if is_pre_reset {
            (1.0 - 1e-6 + config.phase_turns).rem_euclid(1.0)
        } else {
            ((rel as f64 / period as f64) + config.phase_turns).rem_euclid(1.0)
        };
        let bipolar = eval_bipolar_waveform(config.waveform, cycle_phase);
        let env_gain = config.fade.gain_at(progress);
        let raw_value = config.center_offset + bipolar * config.depth * env_gain * half_span;
        let clamped = config.bounds.clamp(raw_value);
        points.push(ProAutomationPoint {
            tick: Tick::new(tick),
            value: clamped,
            curve: curve_kind,
        });
    }

    Ok(points)
}

pub fn stamp_into_lane(
    existing: &[ProAutomationPoint],
    config: &LfoStampConfig,
) -> Result<Vec<ProAutomationPoint>, AutomationProError> {
    let stamped = stamp_lfo_waveform(config)?;
    let start_tick = config.range.start().get();
    let end_tick = config.range.end().get();

    let mut merged: Vec<ProAutomationPoint> = existing
        .iter()
        .filter(|p| p.tick.get() < start_tick || p.tick.get() > end_tick)
        .cloned()
        .collect();
    merged.extend(stamped);
    sort_and_dedup_points(&mut merged, config.bounds);
    Ok(merged)
}
