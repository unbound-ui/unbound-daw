use std::f64::consts::TAU;

use crate::DeterministicRng;
use crate::smoother::flush_denormal;

use super::telemetry::{GRANMORPH_MACRO_COUNT, GRANMORPH_MOD_SLOTS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModSourceId {
    #[default]
    None,
    Macro1,
    Macro2,
    Macro3,
    Macro4,
    Macro5,
    Macro6,
    Macro7,
    Macro8,
    Env1,
    Env2,
    Lfo1,
    Lfo2,
    Velocity,
    Aftertouch,
    RandomDrift,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ModTargetId {
    #[default]
    None,
    WavetablePos,
    GrainDensity,
    PositionSpray,
    GrainSize,
    PitchOffset,
    WindowShape,
    FormantShift,
    PanSpread,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ModSlotSpec {
    pub enabled: bool,
    pub source: ModSourceId,
    pub target: ModTargetId,
    pub depth: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EvaluatedModOffsets {
    pub wavetable_pos: f64,
    pub grain_density: f64,
    pub position_spray: f64,
    pub grain_size: f64,
    pub pitch_offset: f64,
    pub window_shape: f64,
    pub formant_shift: f64,
    pub pan_spread: f64,
    pub slot_readings: [f32; GRANMORPH_MOD_SLOTS],
}

#[derive(Debug, Clone, Copy)]
struct SimpleArEnvelope {
    value: f64,
    gate: bool,
    attack_coeff: f64,
    release_coeff: f64,
}

impl SimpleArEnvelope {
    fn new(sample_rate: f64, attack_ms: f64, release_ms: f64) -> Self {
        let atk_samples = (attack_ms.max(0.5) * 0.001 * sample_rate).max(1.0);
        let rel_samples = (release_ms.max(1.0) * 0.001 * sample_rate).max(1.0);
        Self {
            value: 0.0,
            gate: false,
            attack_coeff: 1.0 - (-1.0 / atk_samples).exp(),
            release_coeff: 1.0 - (-1.0 / rel_samples).exp(),
        }
    }

    fn trigger(&mut self) {
        self.gate = true;
    }

    fn release(&mut self) {
        self.gate = false;
    }

    #[inline]
    fn tick(&mut self) -> f64 {
        let target = if self.gate { 1.0 } else { 0.0 };
        let coeff = if self.gate {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.value = flush_denormal(self.value + (target - self.value) * coeff);
        self.value.clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ModMatrixEvaluator {
    sample_rate: f64,
    lfo_phase: [f64; 2],
    env1: SimpleArEnvelope,
    env2: SimpleArEnvelope,
    drift_current: f64,
    drift_target: f64,
    drift_counter: u32,
    drift_interval: u32,
    drift_coeff: f64,
}

impl ModMatrixEvaluator {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.clamp(8_000.0, 384_000.0);
        let drift_interval = ((sr * 0.05).round() as u32).max(16);
        let drift_coeff = 1.0 - (-1.0 / (sr * 0.02).max(1.0)).exp();
        Self {
            sample_rate: sr,
            lfo_phase: [0.0; 2],
            env1: SimpleArEnvelope::new(sr, 12.0, 180.0),
            env2: SimpleArEnvelope::new(sr, 45.0, 420.0),
            drift_current: 0.0,
            drift_target: 0.0,
            drift_counter: 0,
            drift_interval,
            drift_coeff,
        }
    }

    pub fn note_on(&mut self) {
        self.env1.trigger();
        self.env2.trigger();
    }

    pub fn note_off(&mut self) {
        self.env1.release();
        self.env2.release();
    }

    #[inline]
    pub fn tick_and_evaluate(
        &mut self,
        macros: &[f32; GRANMORPH_MACRO_COUNT],
        mod_slots: &[ModSlotSpec; GRANMORPH_MOD_SLOTS],
        lfo_rates_hz: [f32; 2],
        velocity: f64,
        aftertouch: f64,
        rng: &mut DeterministicRng,
    ) -> EvaluatedModOffsets {
        let mut lfo_vals = [0.0_f64; 2];
        for idx in 0..2 {
            let rate = if lfo_rates_hz[idx].is_finite() {
                f64::from(lfo_rates_hz[idx]).clamp(0.05, 20.0)
            } else {
                0.5
            };
            self.lfo_phase[idx] += rate / self.sample_rate;
            if self.lfo_phase[idx] >= 1.0 {
                self.lfo_phase[idx] -= self.lfo_phase[idx].floor();
            }
            lfo_vals[idx] = (self.lfo_phase[idx] * TAU).sin();
        }

        let env1_val = self.env1.tick();
        let env2_val = self.env2.tick();

        if self.drift_counter == 0 {
            self.drift_target = rng.next_f64_bipolar();
            self.drift_counter = self.drift_interval;
        } else {
            self.drift_counter -= 1;
        }
        self.drift_current = flush_denormal(
            self.drift_current + (self.drift_target - self.drift_current) * self.drift_coeff,
        );

        let safe_vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let safe_at = if aftertouch.is_finite() {
            aftertouch.clamp(0.0, 1.0)
        } else {
            0.0
        };

        let mut offsets = EvaluatedModOffsets::default();
        for (idx, slot) in mod_slots.iter().enumerate() {
            if !slot.enabled
                || matches!(slot.source, ModSourceId::None)
                || matches!(slot.target, ModTargetId::None)
            {
                continue;
            }
            let depth = if slot.depth.is_finite() {
                f64::from(slot.depth).clamp(-1.0, 1.0)
            } else {
                0.0
            };
            let source_val = match slot.source {
                ModSourceId::None => 0.0,
                ModSourceId::Macro1 => sanitize_macro(macros[0]),
                ModSourceId::Macro2 => sanitize_macro(macros[1]),
                ModSourceId::Macro3 => sanitize_macro(macros[2]),
                ModSourceId::Macro4 => sanitize_macro(macros[3]),
                ModSourceId::Macro5 => sanitize_macro(macros[4]),
                ModSourceId::Macro6 => sanitize_macro(macros[5]),
                ModSourceId::Macro7 => sanitize_macro(macros[6]),
                ModSourceId::Macro8 => sanitize_macro(macros[7]),
                ModSourceId::Env1 => env1_val,
                ModSourceId::Env2 => env2_val,
                ModSourceId::Lfo1 => lfo_vals[0],
                ModSourceId::Lfo2 => lfo_vals[1],
                ModSourceId::Velocity => safe_vel,
                ModSourceId::Aftertouch => safe_at,
                ModSourceId::RandomDrift => self.drift_current,
            };
            let contrib = flush_denormal(source_val * depth);
            offsets.slot_readings[idx] = contrib as f32;
            match slot.target {
                ModTargetId::None => {}
                ModTargetId::WavetablePos => offsets.wavetable_pos += contrib,
                ModTargetId::GrainDensity => offsets.grain_density += contrib,
                ModTargetId::PositionSpray => offsets.position_spray += contrib,
                ModTargetId::GrainSize => offsets.grain_size += contrib,
                ModTargetId::PitchOffset => offsets.pitch_offset += contrib,
                ModTargetId::WindowShape => offsets.window_shape += contrib,
                ModTargetId::FormantShift => offsets.formant_shift += contrib,
                ModTargetId::PanSpread => offsets.pan_spread += contrib,
            }
        }
        offsets
    }
}

#[inline]
fn sanitize_macro(raw: f32) -> f64 {
    if raw.is_finite() {
        f64::from(raw).clamp(0.0, 1.0)
    } else {
        0.0
    }
}
