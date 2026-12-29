use serde::{Deserialize, Serialize};

use crate::smoother::param_key_hash;

use super::algorithm::FmAlgorithm;

pub const FM4_OPERATOR_COUNT: usize = 4;

pub const MIN_OP_RATIO: f64 = 0.5;
pub const MAX_OP_RATIO: f64 = 16.0;
pub const MIN_OP_FIXED_HZ: f64 = 1.0;
pub const MAX_OP_FIXED_HZ: f64 = 12_000.0;
pub const MIN_OP_DETUNE_CENTS: f64 = -100.0;
pub const MAX_OP_DETUNE_CENTS: f64 = 100.0;
pub const MIN_OP_ATTACK_MS: f64 = 0.5;
pub const MAX_OP_ATTACK_MS: f64 = 5_000.0;
pub const MIN_OP_DECAY_MS: f64 = 2.0;
pub const MAX_OP_DECAY_MS: f64 = 8_000.0;
pub const MIN_OP_RELEASE_MS: f64 = 2.0;
pub const MAX_OP_RELEASE_MS: f64 = 10_000.0;

pub const HASH_ALGORITHM: u64 = param_key_hash("algorithm");
pub const HASH_FEEDBACK: u64 = param_key_hash("feedback");
pub const HASH_MASTER_MOD_DEPTH: u64 = param_key_hash("master_mod_depth");
pub const HASH_STEREO_SPREAD: u64 = param_key_hash("stereo_spread");
pub const HASH_GAIN: u64 = param_key_hash("gain");

pub const HASH_OP_FIXED_MODE: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_fixed_mode"),
    param_key_hash("op2_fixed_mode"),
    param_key_hash("op3_fixed_mode"),
    param_key_hash("op4_fixed_mode"),
];
pub const HASH_OP_RATIO: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_ratio"),
    param_key_hash("op2_ratio"),
    param_key_hash("op3_ratio"),
    param_key_hash("op4_ratio"),
];
pub const HASH_OP_FIXED_HZ: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_fixed_hz"),
    param_key_hash("op2_fixed_hz"),
    param_key_hash("op3_fixed_hz"),
    param_key_hash("op4_fixed_hz"),
];
pub const HASH_OP_DETUNE_CENTS: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_detune_cents"),
    param_key_hash("op2_detune_cents"),
    param_key_hash("op3_detune_cents"),
    param_key_hash("op4_detune_cents"),
];
pub const HASH_OP_LEVEL: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_level"),
    param_key_hash("op2_level"),
    param_key_hash("op3_level"),
    param_key_hash("op4_level"),
];
pub const HASH_OP_ATTACK_MS: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_attack_ms"),
    param_key_hash("op2_attack_ms"),
    param_key_hash("op3_attack_ms"),
    param_key_hash("op4_attack_ms"),
];
pub const HASH_OP_DECAY_MS: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_decay_ms"),
    param_key_hash("op2_decay_ms"),
    param_key_hash("op3_decay_ms"),
    param_key_hash("op4_decay_ms"),
];
pub const HASH_OP_SUSTAIN: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_sustain"),
    param_key_hash("op2_sustain"),
    param_key_hash("op3_sustain"),
    param_key_hash("op4_sustain"),
];
pub const HASH_OP_RELEASE_MS: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_release_ms"),
    param_key_hash("op2_release_ms"),
    param_key_hash("op3_release_ms"),
    param_key_hash("op4_release_ms"),
];
pub const HASH_OP_VEL_SENS: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_vel_sens"),
    param_key_hash("op2_vel_sens"),
    param_key_hash("op3_vel_sens"),
    param_key_hash("op4_vel_sens"),
];
pub const HASH_OP_KEY_FOLLOW: [u64; FM4_OPERATOR_COUNT] = [
    param_key_hash("op1_key_follow"),
    param_key_hash("op2_key_follow"),
    param_key_hash("op3_key_follow"),
    param_key_hash("op4_key_follow"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FmFreqMode {
    Ratio,
    FixedHz,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FmOperatorParams {
    pub freq_mode: FmFreqMode,
    pub ratio: f64,
    pub fixed_hz: f64,
    pub detune_cents: f64,
    pub level: f64,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub vel_sens: f64,
    pub key_follow: f64,
}

impl FmOperatorParams {
    pub const fn carrier_default() -> Self {
        Self {
            freq_mode: FmFreqMode::Ratio,
            ratio: 1.0,
            fixed_hz: 440.0,
            detune_cents: 0.0,
            level: 0.9,
            attack_ms: 4.0,
            decay_ms: 650.0,
            sustain: 0.35,
            release_ms: 260.0,
            vel_sens: 0.7,
            key_follow: 0.25,
        }
    }

    pub const fn modulator_default(ratio: f64, level: f64, decay_ms: f64) -> Self {
        Self {
            freq_mode: FmFreqMode::Ratio,
            ratio,
            fixed_hz: 440.0,
            detune_cents: 0.0,
            level,
            attack_ms: 2.0,
            decay_ms,
            sustain: 0.15,
            release_ms: 180.0,
            vel_sens: 0.85,
            key_follow: 0.35,
        }
    }

    pub fn sanitized(self) -> Self {
        Self {
            freq_mode: self.freq_mode,
            ratio: clamp_finite(self.ratio, MIN_OP_RATIO, MAX_OP_RATIO, 1.0),
            fixed_hz: clamp_finite(self.fixed_hz, MIN_OP_FIXED_HZ, MAX_OP_FIXED_HZ, 440.0),
            detune_cents: clamp_finite(
                self.detune_cents,
                MIN_OP_DETUNE_CENTS,
                MAX_OP_DETUNE_CENTS,
                0.0,
            ),
            level: clamp_finite(self.level, 0.0, 1.0, 0.5),
            attack_ms: clamp_finite(self.attack_ms, MIN_OP_ATTACK_MS, MAX_OP_ATTACK_MS, 5.0),
            decay_ms: clamp_finite(self.decay_ms, MIN_OP_DECAY_MS, MAX_OP_DECAY_MS, 300.0),
            sustain: clamp_finite(self.sustain, 0.0, 1.0, 0.3),
            release_ms: clamp_finite(self.release_ms, MIN_OP_RELEASE_MS, MAX_OP_RELEASE_MS, 200.0),
            vel_sens: clamp_finite(self.vel_sens, 0.0, 1.0, 0.5),
            key_follow: clamp_finite(self.key_follow, 0.0, 1.0, 0.25),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SynthFm4Params {
    pub algorithm: FmAlgorithm,
    pub feedback: f64,
    pub master_mod_depth: f64,
    pub stereo_spread: f64,
    pub gain: f64,
    pub operators: [FmOperatorParams; FM4_OPERATOR_COUNT],
}

impl Default for SynthFm4Params {
    fn default() -> Self {
        Self {
            algorithm: FmAlgorithm::DualPairs,
            feedback: 0.25,
            master_mod_depth: 1.0,
            stereo_spread: 0.22,
            gain: 0.9,
            operators: [
                FmOperatorParams::carrier_default(),
                FmOperatorParams::modulator_default(1.0, 0.55, 520.0),
                FmOperatorParams {
                    detune_cents: 4.0,
                    level: 0.72,
                    decay_ms: 480.0,
                    sustain: 0.25,
                    ..FmOperatorParams::carrier_default()
                },
                FmOperatorParams::modulator_default(14.0, 0.32, 95.0),
            ],
        }
    }
}

impl SynthFm4Params {
    pub fn sanitized(self) -> Self {
        Self {
            algorithm: self.algorithm,
            feedback: clamp_finite(self.feedback, 0.0, 1.0, 0.0),
            master_mod_depth: clamp_finite(self.master_mod_depth, 0.0, 2.0, 1.0),
            stereo_spread: clamp_finite(self.stereo_spread, 0.0, 1.0, 0.2),
            gain: clamp_finite(self.gain, 0.0, 2.0, 0.9),
            operators: [
                self.operators[0].sanitized(),
                self.operators[1].sanitized(),
                self.operators[2].sanitized(),
                self.operators[3].sanitized(),
            ],
        }
    }
}

pub fn clamp_finite(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}
