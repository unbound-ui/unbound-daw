use std::collections::BTreeMap;
use std::f64::consts::TAU;

use unbound_daw_core::automation::{LfoWaveform, ModSourceSpec, Modulator};
use unbound_daw_core::id::{ModulationRouteId, ModulatorId, TrackId};

use crate::RenderSeed;
use crate::smoother::flush_denormal;
use crate::tempo::TempoIntegrator;

use super::lane::CompiledParamTarget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdsrModStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Debug, Clone)]
pub enum CompiledModSource {
    Lfo {
        waveform: LfoWaveform,
        rate_hz: f64,
        phase_offset: f64,
        sync_bpm: bool,
        sync_beats: Option<f64>,
        bipolar: bool,
        bpm: f64,
        seed_salt: u64,
    },
    EnvelopeFollower {
        source_track_idx: usize,
        attack_coef: f64,
        release_coef: f64,
        gain: f64,
        env_state: f64,
    },
    AdsrMod {
        track_idx: usize,
        attack_rate: f64,
        decay_rate: f64,
        sustain: f64,
        release_rate: f64,
        stage: AdsrModStage,
        level: f64,
        held_notes: u32,
    },
}

impl CompiledModSource {
    pub fn evaluate_lfo_at(&self, abs_frame: u64, sample_rate_hz: f64) -> f64 {
        self.evaluate_lfo_inner(abs_frame, sample_rate_hz, None)
    }

    pub fn evaluate_lfo_at_with_tempo(
        &self,
        abs_frame: u64,
        sample_rate_hz: f64,
        tempo: &TempoIntegrator,
    ) -> f64 {
        self.evaluate_lfo_inner(abs_frame, sample_rate_hz, Some(tempo))
    }

    fn evaluate_lfo_inner(
        &self,
        abs_frame: u64,
        sample_rate_hz: f64,
        tempo: Option<&TempoIntegrator>,
    ) -> f64 {
        let Self::Lfo {
            waveform,
            rate_hz,
            phase_offset,
            sync_bpm,
            sync_beats,
            bipolar,
            bpm,
            seed_salt,
        } = *self
        else {
            return 0.0;
        };
        let raw_cycles = if sync_bpm
            && let Some(integrator) = tempo
            && !integrator.is_constant()
        {
            let beats = integrator.sample_to_beat(abs_frame as f64);
            let divisor = match sync_beats {
                Some(b) if b > 0.0 => b,
                _ => 1.0,
            };
            beats / divisor + phase_offset
        } else {
            let effective_rate = if sync_bpm {
                match sync_beats {
                    Some(beats) if beats > 0.0 => (bpm / 60.0) / beats,
                    _ => bpm / 60.0,
                }
            } else {
                rate_hz
            }
            .clamp(0.01, 40.0);
            (abs_frame as f64) * effective_rate / sample_rate_hz + phase_offset
        };
        let phase = raw_cycles.rem_euclid(1.0);
        let bipolar_val = match waveform {
            LfoWaveform::Sine => (TAU * phase).sin(),
            LfoWaveform::Triangle => {
                let shifted = (phase + 0.25).rem_euclid(1.0);
                1.0 - 4.0 * (shifted - 0.5).abs()
            }
            LfoWaveform::SawUp => 2.0 * phase - 1.0,
            LfoWaveform::SawDown => 1.0 - 2.0 * phase,
            LfoWaveform::Square => {
                if phase < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SampleAndHold => {
                deterministic_sh_value(seed_salt, raw_cycles.floor() as i64)
            }
        };
        if bipolar {
            bipolar_val
        } else {
            0.5 * (bipolar_val + 1.0)
        }
    }

    pub fn adsr_note_on(&mut self) {
        if let Self::AdsrMod {
            stage, held_notes, ..
        } = self
        {
            *held_notes = held_notes.saturating_add(1);
            *stage = AdsrModStage::Attack;
        }
    }

    pub fn adsr_note_off(&mut self) {
        if let Self::AdsrMod {
            stage, held_notes, ..
        } = self
        {
            *held_notes = held_notes.saturating_sub(1);
            if *held_notes == 0 && !matches!(*stage, AdsrModStage::Idle) {
                *stage = AdsrModStage::Release;
            }
        }
    }

    pub fn adsr_release_all(&mut self) {
        if let Self::AdsrMod {
            stage, held_notes, ..
        } = self
        {
            *held_notes = 0;
            if !matches!(*stage, AdsrModStage::Idle) {
                *stage = AdsrModStage::Release;
            }
        }
    }

    pub fn step_adsr_sample(&mut self) -> f64 {
        let Self::AdsrMod {
            attack_rate,
            decay_rate,
            sustain,
            release_rate,
            stage,
            level,
            ..
        } = self
        else {
            return 0.0;
        };
        match *stage {
            AdsrModStage::Idle => {
                *level = 0.0;
            }
            AdsrModStage::Attack => {
                *level += *attack_rate;
                if *level >= 1.0 {
                    *level = 1.0;
                    *stage = AdsrModStage::Decay;
                }
            }
            AdsrModStage::Decay => {
                *level -= *decay_rate;
                if *level <= *sustain {
                    *level = *sustain;
                    *stage = AdsrModStage::Sustain;
                }
            }
            AdsrModStage::Sustain => {
                *level = *sustain;
            }
            AdsrModStage::Release => {
                *level -= *release_rate;
                if *level <= 0.0 {
                    *level = 0.0;
                    *stage = AdsrModStage::Idle;
                }
            }
        }
        flush_denormal(*level).clamp(0.0, 1.0)
    }

    pub fn step_envelope_follower(&mut self, left: f64, right: f64) -> f64 {
        let Self::EnvelopeFollower {
            attack_coef,
            release_coef,
            gain,
            env_state,
            ..
        } = self
        else {
            return 0.0;
        };
        let input = 0.5 * (left.abs() + right.abs());
        let coef = if input > *env_state {
            *attack_coef
        } else {
            *release_coef
        };
        *env_state = flush_denormal(*env_state + (input - *env_state) * coef);
        (*env_state * *gain).clamp(0.0, 1.0)
    }
}

fn deterministic_sh_value(seed_salt: u64, cycle: i64) -> f64 {
    let mut z = seed_salt.wrapping_add((cycle as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        ^ 0xBF58_476D_1CE4_E5B9;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    let unit = ((z >> 11) as f64) * (1.0 / ((1_u64 << 53) as f64));
    unit * 2.0 - 1.0
}

#[derive(Debug, Clone)]
pub struct CompiledModulator {
    pub id: ModulatorId,
    pub enabled: bool,
    pub source: CompiledModSource,
}

#[derive(Debug, Clone, Copy)]
pub struct CompiledModulationRoute {
    pub id: ModulationRouteId,
    pub source_idx: usize,
    pub target: CompiledParamTarget,
    pub depth: f64,
    pub enabled: bool,
    pub min_val: f64,
    pub max_val: f64,
}

pub(super) fn compile_mod_source(
    modulator: &Modulator,
    track_idx_by_id: &BTreeMap<TrackId, usize>,
    sample_rate_hz: f64,
    bpm: f64,
    seed: RenderSeed,
) -> Option<CompiledModSource> {
    match &modulator.source {
        ModSourceSpec::Lfo {
            waveform,
            rate_hz,
            phase_offset,
            sync_bpm,
            sync_beats,
            bipolar,
        } => {
            let seed_salt = seed.get().wrapping_mul(0x9E37_79B9_7F4A_7C15)
                ^ modulator.id.get().wrapping_mul(0xBF58_476D_1CE4_E5B9);
            Some(CompiledModSource::Lfo {
                waveform: *waveform,
                rate_hz: rate_hz.get().clamp(0.01, 40.0),
                phase_offset: phase_offset.get().rem_euclid(1.0),
                sync_bpm: *sync_bpm,
                sync_beats: sync_beats.map(|b| b.get()),
                bipolar: *bipolar,
                bpm,
                seed_salt,
            })
        }
        ModSourceSpec::EnvelopeFollower {
            source_track_id,
            attack_ms,
            release_ms,
            gain,
        } => {
            let &source_track_idx = track_idx_by_id.get(source_track_id)?;
            let atk_samples = (attack_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            let rel_samples = (release_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            Some(CompiledModSource::EnvelopeFollower {
                source_track_idx,
                attack_coef: (1.0 - (-1.0 / atk_samples).exp()).clamp(1e-6, 1.0),
                release_coef: (1.0 - (-1.0 / rel_samples).exp()).clamp(1e-6, 1.0),
                gain: gain.get().max(0.0),
                env_state: 0.0,
            })
        }
        ModSourceSpec::AdsrMod {
            track_id,
            attack_ms,
            decay_ms,
            sustain,
            release_ms,
        } => {
            let &track_idx = track_idx_by_id.get(track_id)?;
            let atk_samples = (attack_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            let dec_samples = (decay_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            let rel_samples = (release_ms.get().max(0.1) * 0.001 * sample_rate_hz).max(1.0);
            let sus = sustain.get().clamp(0.0, 1.0);
            Some(CompiledModSource::AdsrMod {
                track_idx,
                attack_rate: 1.0 / atk_samples,
                decay_rate: (1.0 - sus).max(1e-6) / dec_samples,
                sustain: sus,
                release_rate: sus.max(0.1) / rel_samples,
                stage: AdsrModStage::Idle,
                level: 0.0,
                held_notes: 0,
            })
        }
    }
}
