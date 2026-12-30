use crate::numeric_stability::sanitize_and_flush_f32;
use crate::{DeterministicRng, RenderSeed};

use super::eigenmodes::{MODAL_MAX_MODES, ModalGeometry};
use super::mallet_contact::{ExcitationKind, MalletContactExciter};
use super::mode_bank::{ModalResonatorBank, ModeBankConfig};

pub const MODAL_MAX_VOICES: usize = 16;

#[derive(Debug, Clone, Copy)]
pub struct VoiceRenderParams {
    pub sample_rate: f32,
    pub geometry: ModalGeometry,
    pub excitation_kind: ExcitationKind,
    pub marimba_tuning: f32,
    pub stiffness_x: f32,
    pub damping_y: f32,
    pub inharmonicity: f32,
    pub strike_pos: f32,
    pub pickup_left: f32,
    pub pickup_right: f32,
    pub mallet_hardness: f32,
    pub release_damping: f32,
}

#[derive(Debug, Clone, Copy)]
struct ModalVoice {
    active: bool,
    held: bool,
    note: u8,
    velocity: f32,
    hardness: f32,
    strike_pos: f32,
    age: u64,
    exciter: MalletContactExciter,
    bank: ModalResonatorBank,
    rng: DeterministicRng,
}

impl ModalVoice {
    const fn new(seed: RenderSeed, slot: usize) -> Self {
        Self {
            active: false,
            held: false,
            note: 60,
            velocity: 0.0,
            hardness: 0.5,
            strike_pos: 0.25,
            age: 0,
            exciter: MalletContactExciter::new(),
            bank: ModalResonatorBank::new(),
            rng: DeterministicRng::derive(seed, (slot as u64).wrapping_add(1)),
        }
    }

    fn reset(&mut self, seed: RenderSeed, slot: usize) {
        self.active = false;
        self.held = false;
        self.note = 60;
        self.velocity = 0.0;
        self.hardness = 0.5;
        self.strike_pos = 0.25;
        self.age = 0;
        self.exciter.reset();
        self.bank.reset();
        self.rng = DeterministicRng::derive(seed, (slot as u64).wrapping_add(1));
    }

    fn configure(&mut self, params: &VoiceRenderParams) {
        let fundamental_hz = midi_note_to_hz(self.note);
        let config = ModeBankConfig {
            sample_rate: params.sample_rate,
            fundamental_hz,
            geometry: params.geometry,
            marimba_tuning: params.marimba_tuning,
            stiffness_x: params.stiffness_x,
            damping_y: params.damping_y,
            inharmonicity: params.inharmonicity,
            strike_pos: self.strike_pos,
            pickup_left: params.pickup_left,
            pickup_right: params.pickup_right,
            mallet_hardness: self.hardness,
            released: !self.held,
            release_damping: params.release_damping,
        };
        self.bank.configure_modes(&config);
    }

    fn process_sample(&mut self) -> (f32, f32) {
        if !self.active {
            return (0.0, 0.0);
        }
        let exc = self.exciter.next_sample(&mut self.rng);
        let (out_l, out_r) = self.bank.process_sample(exc);
        if !self.exciter.is_active() && self.bank.is_silent() {
            self.active = false;
            self.held = false;
        }
        (out_l, out_r)
    }
}

#[inline]
pub fn midi_note_to_hz(note: u8) -> f32 {
    let clamped = note.min(127);
    let semitone_offset = f32::from(clamped) - 69.0;
    440.0 * (semitone_offset / 12.0).exp2()
}

#[derive(Debug, Clone)]
pub struct ModalVoicePool {
    voices: [ModalVoice; MODAL_MAX_VOICES],
    next_age: u64,
    base_seed: RenderSeed,
}

impl ModalVoicePool {
    pub fn new(seed: RenderSeed) -> Self {
        let voices = std::array::from_fn(|slot| ModalVoice::new(seed, slot));
        Self {
            voices,
            next_age: 1,
            base_seed: seed,
        }
    }

    pub fn reset(&mut self) {
        self.next_age = 1;
        for (slot, voice) in self.voices.iter_mut().enumerate() {
            voice.reset(self.base_seed, slot);
        }
    }

    pub fn allocate_voice_index(&self) -> usize {
        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.active {
                return idx;
            }
        }

        let mut best_released: Option<(usize, u64)> = None;
        for (idx, voice) in self.voices.iter().enumerate() {
            if !voice.held {
                match best_released {
                    None => best_released = Some((idx, voice.age)),
                    Some((_, oldest_age)) if voice.age < oldest_age => {
                        best_released = Some((idx, voice.age));
                    }
                    Some(_) => {}
                }
            }
        }
        if let Some((idx, _)) = best_released {
            return idx;
        }

        let mut steal_idx = 0_usize;
        let mut lowest_energy = self.voices[0].bank.total_energy();
        let mut oldest_age = self.voices[0].age;
        for (idx, voice) in self.voices.iter().enumerate().skip(1) {
            let energy = voice.bank.total_energy();
            if energy < lowest_energy - 1e-9
                || ((energy - lowest_energy).abs() <= 1e-9 && voice.age < oldest_age)
            {
                steal_idx = idx;
                lowest_energy = energy;
                oldest_age = voice.age;
            }
        }
        steal_idx
    }

    pub fn trigger_voice(
        &mut self,
        note: u8,
        velocity: f32,
        hardness: f32,
        strike_pos: f32,
        params: &VoiceRenderParams,
    ) {
        let safe_vel = if velocity.is_finite() {
            velocity.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if safe_vel <= 1e-6 {
            return;
        }
        let safe_hard = if hardness.is_finite() {
            hardness.clamp(0.0, 1.0)
        } else {
            params.mallet_hardness.clamp(0.0, 1.0)
        };
        let safe_pos = if strike_pos.is_finite() {
            strike_pos.clamp(0.0, 1.0)
        } else {
            params.strike_pos.clamp(0.0, 1.0)
        };

        let idx = self.allocate_voice_index();
        let age = self.next_age;
        self.next_age = self.next_age.wrapping_add(1);

        let voice = &mut self.voices[idx];
        voice.active = true;
        voice.held = true;
        voice.note = note.min(127);
        voice.velocity = safe_vel;
        voice.hardness = safe_hard;
        voice.strike_pos = safe_pos;
        voice.age = age;
        voice.rng = DeterministicRng::derive(
            self.base_seed,
            age.wrapping_mul(31).wrapping_add(idx as u64 + 1),
        );
        voice.bank.reset();
        voice.configure(params);
        voice.exciter.trigger(
            params.excitation_kind,
            safe_vel,
            safe_hard,
            params.sample_rate,
        );
    }

    pub fn release_note(&mut self, note: u8, params: &VoiceRenderParams) {
        let target_note = note.min(127);
        for voice in &mut self.voices {
            if voice.active && voice.held && voice.note == target_note {
                voice.held = false;
                voice.configure(params);
            }
        }
    }

    pub fn reconfigure_active_voices(&mut self, params: &VoiceRenderParams, sync_strike_pos: bool) {
        for voice in &mut self.voices {
            if voice.active {
                if sync_strike_pos {
                    voice.strike_pos = params.strike_pos;
                    voice.hardness = params.mallet_hardness;
                }
                voice.configure(params);
            }
        }
    }

    pub fn process_sample(&mut self) -> (f32, f32) {
        let mut sum_l = 0.0_f32;
        let mut sum_r = 0.0_f32;
        for voice in &mut self.voices {
            if voice.active {
                let (vl, vr) = voice.process_sample();
                sum_l += vl;
                sum_r += vr;
            }
        }
        (sanitize_and_flush_f32(sum_l), sanitize_and_flush_f32(sum_r))
    }

    pub fn active_voice_count(&self) -> usize {
        let mut count = 0_usize;
        for voice in &self.voices {
            if voice.active {
                count += 1;
            }
        }
        count
    }

    pub fn collect_mode_energies(&self, out: &mut [f32; MODAL_MAX_MODES]) {
        let mut accum = [0.0_f32; MODAL_MAX_MODES];
        for voice in &self.voices {
            if voice.active {
                let energies = voice.bank.mode_energies();
                for k in 0..MODAL_MAX_MODES {
                    accum[k] += energies[k];
                }
            }
        }
        for k in 0..MODAL_MAX_MODES {
            let rms = accum[k].max(0.0).sqrt();
            let normalized = if rms.is_finite() && rms > 0.0 {
                (rms / (rms + 0.15)).clamp(0.0, 1.0)
            } else {
                0.0
            };
            out[k] = sanitize_and_flush_f32(normalized);
        }
    }
}
