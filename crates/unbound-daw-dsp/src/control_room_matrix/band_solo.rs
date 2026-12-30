use std::f64::consts::{PI, SQRT_2};

use serde::{Deserialize, Serialize};

use super::smoother::{DEFAULT_RAMP_MS, RaisedCosineRamp};
use super::{sanitize_f64, sanitize_sample_rate};

pub const LR4_CROSSOVER_LOW_HZ: f64 = 120.0;
pub const LR4_CROSSOVER_MID_HZ: f64 = 800.0;
pub const LR4_CROSSOVER_HIGH_HZ: f64 = 4_000.0;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
pub enum BandSoloMode {
    #[default]
    FullRange,
    Sub,
    LowMid,
    HighMid,
    Air,
}

impl BandSoloMode {
    #[inline]
    pub const fn mode_weights(self) -> [f64; 5] {
        match self {
            Self::FullRange => [1.0, 0.0, 0.0, 0.0, 0.0],
            Self::Sub => [0.0, 1.0, 0.0, 0.0, 0.0],
            Self::LowMid => [0.0, 0.0, 1.0, 0.0, 0.0],
            Self::HighMid => [0.0, 0.0, 0.0, 1.0, 0.0],
            Self::Air => [0.0, 0.0, 0.0, 0.0, 1.0],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn butterworth_lp2(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let fc = cutoff_hz.clamp(10.0, sr * 0.45);
        let k = (PI * fc / sr).tan();
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_2 * k + k2);
        Self {
            b0: k2 * norm,
            b1: 2.0 * k2 * norm,
            b2: k2 * norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT_2 * k + k2) * norm,
        }
    }

    fn butterworth_hp2(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let fc = cutoff_hz.clamp(10.0, sr * 0.45);
        let k = (PI * fc / sr).tan();
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_2 * k + k2);
        Self {
            b0: norm,
            b1: -2.0 * norm,
            b2: norm,
            a1: 2.0 * (k2 - 1.0) * norm,
            a2: (1.0 - SQRT_2 * k + k2) * norm,
        }
    }

    fn butterworth_ap2(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let fc = cutoff_hz.clamp(10.0, sr * 0.45);
        let k = (PI * fc / sr).tan();
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_2 * k + k2);
        let a2 = (1.0 - SQRT_2 * k + k2) * norm;
        let a1 = 2.0 * (k2 - 1.0) * norm;
        Self {
            b0: a2,
            b1: a1,
            b2: 1.0,
            a1,
            a2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadSection {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadSection {
    const fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = sanitize_f64(self.coeffs.b0 * x + self.z1);
        self.z1 = sanitize_f64(self.coeffs.b1 * x - self.coeffs.a1 * y + self.z2);
        self.z2 = sanitize_f64(self.coeffs.b2 * x - self.coeffs.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Lr4Section {
    stage1: BiquadSection,
    stage2: BiquadSection,
}

impl Lr4Section {
    const fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            stage1: BiquadSection::new(coeffs),
            stage2: BiquadSection::new(coeffs),
        }
    }

    fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let mid = self.stage1.process(input);
        self.stage2.process(mid)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct MonoFourBandCrossover {
    mid_lp: Lr4Section,
    mid_hp: Lr4Section,
    low_ap_high: BiquadSection,
    high_ap_low: BiquadSection,
    low_lp: Lr4Section,
    low_hp: Lr4Section,
    high_lp: Lr4Section,
    high_hp: Lr4Section,
}

impl MonoFourBandCrossover {
    fn new(sample_rate_hz: f64) -> Self {
        let mid_lp_c = BiquadCoeffs::butterworth_lp2(LR4_CROSSOVER_MID_HZ, sample_rate_hz);
        let mid_hp_c = BiquadCoeffs::butterworth_hp2(LR4_CROSSOVER_MID_HZ, sample_rate_hz);
        let low_lp_c = BiquadCoeffs::butterworth_lp2(LR4_CROSSOVER_LOW_HZ, sample_rate_hz);
        let low_hp_c = BiquadCoeffs::butterworth_hp2(LR4_CROSSOVER_LOW_HZ, sample_rate_hz);
        let high_lp_c = BiquadCoeffs::butterworth_lp2(LR4_CROSSOVER_HIGH_HZ, sample_rate_hz);
        let high_hp_c = BiquadCoeffs::butterworth_hp2(LR4_CROSSOVER_HIGH_HZ, sample_rate_hz);
        let ap_high_c = BiquadCoeffs::butterworth_ap2(LR4_CROSSOVER_HIGH_HZ, sample_rate_hz);
        let ap_low_c = BiquadCoeffs::butterworth_ap2(LR4_CROSSOVER_LOW_HZ, sample_rate_hz);
        Self {
            mid_lp: Lr4Section::new(mid_lp_c),
            mid_hp: Lr4Section::new(mid_hp_c),
            low_ap_high: BiquadSection::new(ap_high_c),
            high_ap_low: BiquadSection::new(ap_low_c),
            low_lp: Lr4Section::new(low_lp_c),
            low_hp: Lr4Section::new(low_hp_c),
            high_lp: Lr4Section::new(high_lp_c),
            high_hp: Lr4Section::new(high_hp_c),
        }
    }

    fn reset(&mut self) {
        self.mid_lp.reset();
        self.mid_hp.reset();
        self.low_ap_high.reset();
        self.high_ap_low.reset();
        self.low_lp.reset();
        self.low_hp.reset();
        self.high_lp.reset();
        self.high_hp.reset();
    }

    #[inline]
    fn split(&mut self, input: f64) -> [f64; 4] {
        let low_half = self.low_ap_high.process(self.mid_lp.process(input));
        let high_half = self.high_ap_low.process(self.mid_hp.process(input));
        let sub = self.low_lp.process(low_half);
        let low_mid = self.low_hp.process(low_half);
        let high_mid = self.high_lp.process(high_half);
        let air = self.high_hp.process(high_half);
        [sub, low_mid, high_mid, air]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lr4BandSoloProcessor {
    mode: BandSoloMode,
    left_crossover: MonoFourBandCrossover,
    right_crossover: MonoFourBandCrossover,
    weights: [RaisedCosineRamp; 5],
}

impl Lr4BandSoloProcessor {
    pub fn new(sample_rate_hz: f64, initial_mode: BandSoloMode) -> Self {
        let initial_weights = initial_mode.mode_weights();
        Self {
            mode: initial_mode,
            left_crossover: MonoFourBandCrossover::new(sample_rate_hz),
            right_crossover: MonoFourBandCrossover::new(sample_rate_hz),
            weights: [
                RaisedCosineRamp::new(initial_weights[0], DEFAULT_RAMP_MS, sample_rate_hz),
                RaisedCosineRamp::new(initial_weights[1], DEFAULT_RAMP_MS, sample_rate_hz),
                RaisedCosineRamp::new(initial_weights[2], DEFAULT_RAMP_MS, sample_rate_hz),
                RaisedCosineRamp::new(initial_weights[3], DEFAULT_RAMP_MS, sample_rate_hz),
                RaisedCosineRamp::new(initial_weights[4], DEFAULT_RAMP_MS, sample_rate_hz),
            ],
        }
    }

    pub fn set_mode(&mut self, mode: BandSoloMode) {
        self.mode = mode;
        let targets = mode.mode_weights();
        for (ramp, target) in self.weights.iter_mut().zip(targets) {
            ramp.set_target(target);
        }
    }

    pub fn reset(&mut self, mode: BandSoloMode) {
        self.mode = mode;
        self.left_crossover.reset();
        self.right_crossover.reset();
        let targets = mode.mode_weights();
        for (ramp, target) in self.weights.iter_mut().zip(targets) {
            ramp.reset(target);
        }
    }

    #[inline]
    pub const fn mode(&self) -> BandSoloMode {
        self.mode
    }

    #[inline]
    pub fn split_bands(&mut self, left: f64, right: f64) -> [(f64, f64); 4] {
        let l = self.left_crossover.split(sanitize_f64(left));
        let r = self.right_crossover.split(sanitize_f64(right));
        [(l[0], r[0]), (l[1], r[1]), (l[2], r[2]), (l[3], r[3])]
    }

    #[inline]
    pub fn process_sample(&mut self, left: f64, right: f64) -> (f64, f64) {
        let clean_l = sanitize_f64(left);
        let clean_r = sanitize_f64(right);
        let w_full = self.weights[0].next_value();
        let w_sub = self.weights[1].next_value();
        let w_low_mid = self.weights[2].next_value();
        let w_high_mid = self.weights[3].next_value();
        let w_air = self.weights[4].next_value();

        let bands_l = self.left_crossover.split(clean_l);
        let bands_r = self.right_crossover.split(clean_r);

        if w_full >= 1.0 - 1e-12
            && w_sub <= 1e-12
            && w_low_mid <= 1e-12
            && w_high_mid <= 1e-12
            && w_air <= 1e-12
        {
            return (clean_l, clean_r);
        }

        let out_l = sanitize_f64(
            w_full * clean_l
                + w_sub * bands_l[0]
                + w_low_mid * bands_l[1]
                + w_high_mid * bands_l[2]
                + w_air * bands_l[3],
        );
        let out_r = sanitize_f64(
            w_full * clean_r
                + w_sub * bands_r[0]
                + w_low_mid * bands_r[1]
                + w_high_mid * bands_r[2]
                + w_air * bands_r[3],
        );
        (out_l, out_r)
    }
}
