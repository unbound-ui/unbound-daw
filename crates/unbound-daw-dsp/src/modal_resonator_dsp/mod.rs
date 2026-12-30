pub mod eigenmodes;
pub mod mallet_contact;
pub mod mode_bank;
pub mod voice;

#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use crate::RenderSeed;
use crate::numeric_stability::sanitize_and_flush_f32;
use crate::smoother::ParamSmoother;

pub use eigenmodes::{
    CHLADNI_PLATE_MODES, CIRCULAR_MEMBRANE_MODES, CYLINDRICAL_TUBE_BASE_RATIOS,
    MARIMBA_TUNED_RATIOS, MODAL_BAR_RATIOS, MODAL_MAX_MODES, ModalGeometry, bessel_j,
    compute_mode_ratios, compute_mode_shapes, cylindrical_tube_mode_ratio,
};
pub use mallet_contact::{ExcitationKind, MalletContactExciter};
pub use mode_bank::{ModalResonatorBank, ModeBankConfig};
pub use voice::{MODAL_MAX_VOICES, ModalVoicePool, VoiceRenderParams, midi_note_to_hz};

const DEFAULT_SMOOTH_TAU_MS: f64 = 8.0;
const CONTROL_UPDATE_INTERVAL_MASK: u64 = 15;
const OUTPUT_HARD_CEILING: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModalResonatorPatch {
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
    pub master_gain: f32,
}

impl Default for ModalResonatorPatch {
    fn default() -> Self {
        Self {
            geometry: ModalGeometry::ModalBar,
            excitation_kind: ExcitationKind::Mallet,
            marimba_tuning: 0.0,
            stiffness_x: 0.35,
            damping_y: 0.25,
            inharmonicity: 0.0,
            strike_pos: 0.23,
            pickup_left: 0.28,
            pickup_right: 0.72,
            mallet_hardness: 0.65,
            release_damping: 0.35,
            master_gain: 0.85,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModalControlSnapshot {
    pub stiffness_x: f32,
    pub damping_y: f32,
    pub inharmonicity: f32,
    pub strike_pos: f32,
    pub pickup_left: f32,
    pub pickup_right: f32,
    pub mallet_hardness: f32,
}

impl Default for ModalControlSnapshot {
    fn default() -> Self {
        let p = ModalResonatorPatch::default();
        Self {
            stiffness_x: p.stiffness_x,
            damping_y: p.damping_y,
            inharmonicity: p.inharmonicity,
            strike_pos: p.strike_pos,
            pickup_left: p.pickup_left,
            pickup_right: p.pickup_right,
            mallet_hardness: p.mallet_hardness,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ModalBankTelemetry {
    pub mode_energies: [f32; MODAL_MAX_MODES],
    pub active_voices: usize,
    pub peak_level: f32,
}

impl Default for ModalBankTelemetry {
    fn default() -> Self {
        Self {
            mode_energies: [0.0; MODAL_MAX_MODES],
            active_voices: 0,
            peak_level: 0.0,
        }
    }
}

#[inline]
fn sanitize_unit(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback
    }
}

#[inline]
fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() {
        sample_rate.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    }
}

#[inline]
fn sanitize_gain(gain: f32) -> f32 {
    if gain.is_finite() {
        gain.clamp(0.0, 4.0)
    } else {
        0.85
    }
}

#[derive(Debug, Clone)]
pub struct ModalResonatorEngine {
    sample_rate: f32,
    patch: ModalResonatorPatch,
    controls: ModalControlSnapshot,
    voices: ModalVoicePool,
    stiffness_smoother: ParamSmoother,
    damping_smoother: ParamSmoother,
    inharmonicity_smoother: ParamSmoother,
    strike_pos_smoother: ParamSmoother,
    pickup_left_smoother: ParamSmoother,
    pickup_right_smoother: ParamSmoother,
    hardness_smoother: ParamSmoother,
    sample_counter: u64,
    coeffs_dirty: bool,
}

impl ModalResonatorEngine {
    pub fn new(sample_rate: f32, seed: RenderSeed) -> Self {
        let sr = sanitize_sample_rate(sample_rate);
        let patch = ModalResonatorPatch::default();
        let controls = ModalControlSnapshot::default();
        let sr_f64 = f64::from(sr);
        Self {
            sample_rate: sr,
            patch,
            controls,
            voices: ModalVoicePool::new(seed),
            stiffness_smoother: ParamSmoother::new(
                f64::from(controls.stiffness_x),
                DEFAULT_SMOOTH_TAU_MS,
                sr_f64,
            ),
            damping_smoother: ParamSmoother::new(
                f64::from(controls.damping_y),
                DEFAULT_SMOOTH_TAU_MS,
                sr_f64,
            ),
            inharmonicity_smoother: ParamSmoother::new(
                f64::from(controls.inharmonicity),
                DEFAULT_SMOOTH_TAU_MS,
                sr_f64,
            ),
            strike_pos_smoother: ParamSmoother::new(
                f64::from(controls.strike_pos),
                DEFAULT_SMOOTH_TAU_MS,
                sr_f64,
            ),
            pickup_left_smoother: ParamSmoother::new(
                f64::from(controls.pickup_left),
                DEFAULT_SMOOTH_TAU_MS,
                sr_f64,
            ),
            pickup_right_smoother: ParamSmoother::new(
                f64::from(controls.pickup_right),
                DEFAULT_SMOOTH_TAU_MS,
                sr_f64,
            ),
            hardness_smoother: ParamSmoother::new(
                f64::from(controls.mallet_hardness),
                DEFAULT_SMOOTH_TAU_MS,
                sr_f64,
            ),
            sample_counter: 0,
            coeffs_dirty: true,
        }
    }

    pub fn reset(&mut self) {
        self.voices.reset();
        self.stiffness_smoother
            .reset(f64::from(self.controls.stiffness_x));
        self.damping_smoother
            .reset(f64::from(self.controls.damping_y));
        self.inharmonicity_smoother
            .reset(f64::from(self.controls.inharmonicity));
        self.strike_pos_smoother
            .reset(f64::from(self.controls.strike_pos));
        self.pickup_left_smoother
            .reset(f64::from(self.controls.pickup_left));
        self.pickup_right_smoother
            .reset(f64::from(self.controls.pickup_right));
        self.hardness_smoother
            .reset(f64::from(self.controls.mallet_hardness));
        self.sample_counter = 0;
        self.coeffs_dirty = true;
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let sr = sanitize_sample_rate(sample_rate);
        self.sample_rate = sr;
        let sr_f64 = f64::from(sr);
        self.stiffness_smoother = ParamSmoother::new(
            self.stiffness_smoother.current(),
            DEFAULT_SMOOTH_TAU_MS,
            sr_f64,
        );
        self.stiffness_smoother
            .set_target(f64::from(self.controls.stiffness_x));

        self.damping_smoother = ParamSmoother::new(
            self.damping_smoother.current(),
            DEFAULT_SMOOTH_TAU_MS,
            sr_f64,
        );
        self.damping_smoother
            .set_target(f64::from(self.controls.damping_y));

        self.inharmonicity_smoother = ParamSmoother::new(
            self.inharmonicity_smoother.current(),
            DEFAULT_SMOOTH_TAU_MS,
            sr_f64,
        );
        self.inharmonicity_smoother
            .set_target(f64::from(self.controls.inharmonicity));

        self.strike_pos_smoother = ParamSmoother::new(
            self.strike_pos_smoother.current(),
            DEFAULT_SMOOTH_TAU_MS,
            sr_f64,
        );
        self.strike_pos_smoother
            .set_target(f64::from(self.controls.strike_pos));

        self.pickup_left_smoother = ParamSmoother::new(
            self.pickup_left_smoother.current(),
            DEFAULT_SMOOTH_TAU_MS,
            sr_f64,
        );
        self.pickup_left_smoother
            .set_target(f64::from(self.controls.pickup_left));

        self.pickup_right_smoother = ParamSmoother::new(
            self.pickup_right_smoother.current(),
            DEFAULT_SMOOTH_TAU_MS,
            sr_f64,
        );
        self.pickup_right_smoother
            .set_target(f64::from(self.controls.pickup_right));

        self.hardness_smoother = ParamSmoother::new(
            self.hardness_smoother.current(),
            DEFAULT_SMOOTH_TAU_MS,
            sr_f64,
        );
        self.hardness_smoother
            .set_target(f64::from(self.controls.mallet_hardness));

        self.coeffs_dirty = true;
    }

    pub fn apply_patch(&mut self, patch: ModalResonatorPatch) {
        let def = ModalResonatorPatch::default();
        self.patch = ModalResonatorPatch {
            geometry: patch.geometry,
            excitation_kind: patch.excitation_kind,
            marimba_tuning: sanitize_unit(patch.marimba_tuning, def.marimba_tuning),
            stiffness_x: sanitize_unit(patch.stiffness_x, def.stiffness_x),
            damping_y: sanitize_unit(patch.damping_y, def.damping_y),
            inharmonicity: sanitize_unit(patch.inharmonicity, def.inharmonicity),
            strike_pos: sanitize_unit(patch.strike_pos, def.strike_pos),
            pickup_left: sanitize_unit(patch.pickup_left, def.pickup_left),
            pickup_right: sanitize_unit(patch.pickup_right, def.pickup_right),
            mallet_hardness: sanitize_unit(patch.mallet_hardness, def.mallet_hardness),
            release_damping: sanitize_unit(patch.release_damping, def.release_damping),
            master_gain: sanitize_gain(patch.master_gain),
        };
        let controls = ModalControlSnapshot {
            stiffness_x: self.patch.stiffness_x,
            damping_y: self.patch.damping_y,
            inharmonicity: self.patch.inharmonicity,
            strike_pos: self.patch.strike_pos,
            pickup_left: self.patch.pickup_left,
            pickup_right: self.patch.pickup_right,
            mallet_hardness: self.patch.mallet_hardness,
        };
        self.controls = controls;
        self.stiffness_smoother
            .reset(f64::from(controls.stiffness_x));
        self.damping_smoother.reset(f64::from(controls.damping_y));
        self.inharmonicity_smoother
            .reset(f64::from(controls.inharmonicity));
        self.strike_pos_smoother
            .reset(f64::from(controls.strike_pos));
        self.pickup_left_smoother
            .reset(f64::from(controls.pickup_left));
        self.pickup_right_smoother
            .reset(f64::from(controls.pickup_right));
        self.hardness_smoother
            .reset(f64::from(controls.mallet_hardness));
        self.coeffs_dirty = true;
    }

    pub fn set_controls(&mut self, controls: ModalControlSnapshot) {
        let cur = self.controls;
        self.controls = ModalControlSnapshot {
            stiffness_x: sanitize_unit(controls.stiffness_x, cur.stiffness_x),
            damping_y: sanitize_unit(controls.damping_y, cur.damping_y),
            inharmonicity: sanitize_unit(controls.inharmonicity, cur.inharmonicity),
            strike_pos: sanitize_unit(controls.strike_pos, cur.strike_pos),
            pickup_left: sanitize_unit(controls.pickup_left, cur.pickup_left),
            pickup_right: sanitize_unit(controls.pickup_right, cur.pickup_right),
            mallet_hardness: sanitize_unit(controls.mallet_hardness, cur.mallet_hardness),
        };
        self.stiffness_smoother
            .set_target(f64::from(self.controls.stiffness_x));
        self.damping_smoother
            .set_target(f64::from(self.controls.damping_y));
        self.inharmonicity_smoother
            .set_target(f64::from(self.controls.inharmonicity));
        self.strike_pos_smoother
            .set_target(f64::from(self.controls.strike_pos));
        self.pickup_left_smoother
            .set_target(f64::from(self.controls.pickup_left));
        self.pickup_right_smoother
            .set_target(f64::from(self.controls.pickup_right));
        self.hardness_smoother
            .set_target(f64::from(self.controls.mallet_hardness));
    }

    pub fn note_on(&mut self, note: u8, velocity: f32) {
        let hardness = self.hardness_smoother.current() as f32;
        let strike_pos = self.strike_pos_smoother.current() as f32;
        let params = self.current_voice_params();
        self.voices
            .trigger_voice(note, velocity, hardness, strike_pos, &params);
    }

    pub fn note_off(&mut self, note: u8) {
        let params = self.current_voice_params();
        self.voices.release_note(note, &params);
    }

    pub fn trigger_mallet_strike(
        &mut self,
        note: u8,
        velocity: f32,
        hardness: f32,
        strike_pos: f32,
    ) {
        let safe_hard = sanitize_unit(hardness, self.hardness_smoother.current() as f32);
        let safe_pos = sanitize_unit(strike_pos, self.strike_pos_smoother.current() as f32);
        let params = self.current_voice_params();
        self.voices
            .trigger_voice(note, velocity, safe_hard, safe_pos, &params);
    }

    pub fn process_block(&mut self, out_l: &mut [f32], out_r: &mut [f32]) -> ModalBankTelemetry {
        let frames = out_l.len().min(out_r.len());
        let gain = self.patch.master_gain;
        let mut peak_level = 0.0_f32;

        for idx in 0..frames {
            let stiff = self.stiffness_smoother.next() as f32;
            let damp = self.damping_smoother.next() as f32;
            let inharm = self.inharmonicity_smoother.next() as f32;
            let strike = self.strike_pos_smoother.next() as f32;
            let pick_l = self.pickup_left_smoother.next() as f32;
            let pick_r = self.pickup_right_smoother.next() as f32;
            let hard = self.hardness_smoother.next() as f32;

            let needs_update = self.coeffs_dirty
                || ((self.sample_counter & CONTROL_UPDATE_INTERVAL_MASK) == 0
                    && !self.all_smoothers_settled());
            if needs_update {
                let params = VoiceRenderParams {
                    sample_rate: self.sample_rate,
                    geometry: self.patch.geometry,
                    excitation_kind: self.patch.excitation_kind,
                    marimba_tuning: self.patch.marimba_tuning,
                    stiffness_x: stiff,
                    damping_y: damp,
                    inharmonicity: inharm,
                    strike_pos: strike,
                    pickup_left: pick_l,
                    pickup_right: pick_r,
                    mallet_hardness: hard,
                    release_damping: self.patch.release_damping,
                };
                self.voices.reconfigure_active_voices(&params, false);
                self.coeffs_dirty = false;
            }

            let (raw_l, raw_r) = self.voices.process_sample();
            let sample_l = sanitize_and_flush_f32(
                (raw_l * gain).clamp(-OUTPUT_HARD_CEILING, OUTPUT_HARD_CEILING),
            );
            let sample_r = sanitize_and_flush_f32(
                (raw_r * gain).clamp(-OUTPUT_HARD_CEILING, OUTPUT_HARD_CEILING),
            );

            out_l[idx] = sample_l;
            out_r[idx] = sample_r;
            peak_level = peak_level.max(sample_l.abs()).max(sample_r.abs());
            self.sample_counter = self.sample_counter.wrapping_add(1);
        }

        if out_l.len() > frames {
            out_l[frames..].fill(0.0);
        }
        if out_r.len() > frames {
            out_r[frames..].fill(0.0);
        }

        let mut mode_energies = [0.0_f32; MODAL_MAX_MODES];
        self.voices.collect_mode_energies(&mut mode_energies);

        ModalBankTelemetry {
            mode_energies,
            active_voices: self.voices.active_voice_count(),
            peak_level: sanitize_and_flush_f32(peak_level),
        }
    }

    pub const fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub const fn current_patch(&self) -> ModalResonatorPatch {
        self.patch
    }

    pub const fn current_controls(&self) -> ModalControlSnapshot {
        self.controls
    }

    fn all_smoothers_settled(&self) -> bool {
        self.stiffness_smoother.is_settled()
            && self.damping_smoother.is_settled()
            && self.inharmonicity_smoother.is_settled()
            && self.strike_pos_smoother.is_settled()
            && self.pickup_left_smoother.is_settled()
            && self.pickup_right_smoother.is_settled()
            && self.hardness_smoother.is_settled()
    }

    fn current_voice_params(&self) -> VoiceRenderParams {
        VoiceRenderParams {
            sample_rate: self.sample_rate,
            geometry: self.patch.geometry,
            excitation_kind: self.patch.excitation_kind,
            marimba_tuning: self.patch.marimba_tuning,
            stiffness_x: self.stiffness_smoother.current() as f32,
            damping_y: self.damping_smoother.current() as f32,
            inharmonicity: self.inharmonicity_smoother.current() as f32,
            strike_pos: self.strike_pos_smoother.current() as f32,
            pickup_left: self.pickup_left_smoother.current() as f32,
            pickup_right: self.pickup_right_smoother.current() as f32,
            mallet_hardness: self.hardness_smoother.current() as f32,
            release_damping: self.patch.release_damping,
        }
    }
}
