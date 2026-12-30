use std::f64::consts::{PI, SQRT_2, TAU};

use crate::smoother::flush_denormal;

use super::params::DspCrossoverMode;
use super::{DSP_BAND_COUNT, DSP_SPLIT_COUNT, LINEAR_PHASE_FIR_TAPS};

pub const LINEAR_PHASE_LATENCY_SAMPLES: usize = LINEAR_PHASE_FIR_TAPS / 2;

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn lowpass_butterworth(fc: f64, sample_rate: f64) -> Self {
        let w0 = TAU * (fc / sample_rate).clamp(1e-5, 0.49);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / SQRT_2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 - cos_w0) * 0.5 * inv_a0;
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn highpass_butterworth(fc: f64, sample_rate: f64) -> Self {
        let w0 = TAU * (fc / sample_rate).clamp(1e-5, 0.49);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / SQRT_2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 + cos_w0) * 0.5 * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        let b2 = b0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }

    fn allpass_lr4(fc: f64, sample_rate: f64) -> Self {
        let w0 = TAU * (fc / sample_rate).clamp(1e-5, 0.49);
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / SQRT_2;
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 - alpha) * inv_a0;
        let b1 = (-2.0 * cos_w0) * inv_a0;
        let b2 = (1.0 + alpha) * inv_a0;
        let a1 = (-2.0 * cos_w0) * inv_a0;
        let a2 = (1.0 - alpha) * inv_a0;
        Self { b0, b1, b2, a1, a2 }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = flush_denormal(c.b0 * input + self.z1);
        self.z1 = flush_denormal(c.b1 * input - c.a1 * out + self.z2);
        self.z2 = flush_denormal(c.b2 * input - c.a2 * out);
        out
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr4Stage {
    c: BiquadCoeffs,
    s1: BiquadState,
    s2: BiquadState,
}

impl Lr4Stage {
    fn new(c: BiquadCoeffs) -> Self {
        Self {
            c,
            s1: BiquadState::default(),
            s2: BiquadState::default(),
        }
    }

    fn set_coeffs(&mut self, c: BiquadCoeffs) {
        self.c = c;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let mid = self.s1.process(input, self.c);
        self.s2.process(mid, self.c)
    }

    fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct AllpassStage {
    c: BiquadCoeffs,
    s: BiquadState,
}

impl AllpassStage {
    fn new(c: BiquadCoeffs) -> Self {
        Self {
            c,
            s: BiquadState::default(),
        }
    }

    fn set_coeffs(&mut self, c: BiquadCoeffs) {
        self.c = c;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        self.s.process(input, self.c)
    }

    fn reset(&mut self) {
        self.s.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct MinimumPhaseChannelCrossover {
    lp_mid: Lr4Stage,
    hp_mid: Lr4Stage,
    lp_low: Lr4Stage,
    hp_low: Lr4Stage,
    lp_high: Lr4Stage,
    hp_high: Lr4Stage,
    ap_b0_high: AllpassStage,
    ap_b1_high: AllpassStage,
    ap_b2_low: AllpassStage,
    ap_b3_low: AllpassStage,
}

impl MinimumPhaseChannelCrossover {
    fn new(split_hz: [f32; DSP_SPLIT_COUNT], sample_rate: f64) -> Self {
        let f0 = f64::from(split_hz[0]);
        let f1 = f64::from(split_hz[1]);
        let f2 = f64::from(split_hz[2]);
        let ap_low = BiquadCoeffs::allpass_lr4(f0, sample_rate);
        let ap_high = BiquadCoeffs::allpass_lr4(f2, sample_rate);
        Self {
            lp_mid: Lr4Stage::new(BiquadCoeffs::lowpass_butterworth(f1, sample_rate)),
            hp_mid: Lr4Stage::new(BiquadCoeffs::highpass_butterworth(f1, sample_rate)),
            lp_low: Lr4Stage::new(BiquadCoeffs::lowpass_butterworth(f0, sample_rate)),
            hp_low: Lr4Stage::new(BiquadCoeffs::highpass_butterworth(f0, sample_rate)),
            lp_high: Lr4Stage::new(BiquadCoeffs::lowpass_butterworth(f2, sample_rate)),
            hp_high: Lr4Stage::new(BiquadCoeffs::highpass_butterworth(f2, sample_rate)),
            ap_b0_high: AllpassStage::new(ap_high),
            ap_b1_high: AllpassStage::new(ap_high),
            ap_b2_low: AllpassStage::new(ap_low),
            ap_b3_low: AllpassStage::new(ap_low),
        }
    }

    fn update(&mut self, split_hz: [f32; DSP_SPLIT_COUNT], sample_rate: f64) {
        let f0 = f64::from(split_hz[0]);
        let f1 = f64::from(split_hz[1]);
        let f2 = f64::from(split_hz[2]);
        let ap_low = BiquadCoeffs::allpass_lr4(f0, sample_rate);
        let ap_high = BiquadCoeffs::allpass_lr4(f2, sample_rate);
        self.lp_mid
            .set_coeffs(BiquadCoeffs::lowpass_butterworth(f1, sample_rate));
        self.hp_mid
            .set_coeffs(BiquadCoeffs::highpass_butterworth(f1, sample_rate));
        self.lp_low
            .set_coeffs(BiquadCoeffs::lowpass_butterworth(f0, sample_rate));
        self.hp_low
            .set_coeffs(BiquadCoeffs::highpass_butterworth(f0, sample_rate));
        self.lp_high
            .set_coeffs(BiquadCoeffs::lowpass_butterworth(f2, sample_rate));
        self.hp_high
            .set_coeffs(BiquadCoeffs::highpass_butterworth(f2, sample_rate));
        self.ap_b0_high.set_coeffs(ap_high);
        self.ap_b1_high.set_coeffs(ap_high);
        self.ap_b2_low.set_coeffs(ap_low);
        self.ap_b3_low.set_coeffs(ap_low);
    }

    #[inline]
    fn process(&mut self, input: f64) -> [f64; DSP_BAND_COUNT] {
        let low_half = self.lp_mid.process(input);
        let high_half = self.hp_mid.process(input);
        let b0 = self.ap_b0_high.process(self.lp_low.process(low_half));
        let b1 = self.ap_b1_high.process(self.hp_low.process(low_half));
        let b2 = self.ap_b2_low.process(self.lp_high.process(high_half));
        let b3 = self.ap_b3_low.process(self.hp_high.process(high_half));
        [b0, b1, b2, b3]
    }

    fn reset(&mut self) {
        self.lp_mid.reset();
        self.hp_mid.reset();
        self.lp_low.reset();
        self.hp_low.reset();
        self.lp_high.reset();
        self.hp_high.reset();
        self.ap_b0_high.reset();
        self.ap_b1_high.reset();
        self.ap_b2_low.reset();
        self.ap_b3_low.reset();
    }
}

#[derive(Debug, Clone, Copy)]
struct LinearPhaseFirChannelCrossover {
    history: [f64; LINEAR_PHASE_FIR_TAPS],
    write_idx: usize,
}

impl LinearPhaseFirChannelCrossover {
    fn new() -> Self {
        Self {
            history: [0.0; LINEAR_PHASE_FIR_TAPS],
            write_idx: 0,
        }
    }

    fn reset(&mut self) {
        self.history = [0.0; LINEAR_PHASE_FIR_TAPS];
        self.write_idx = 0;
    }

    #[inline]
    fn process(
        &mut self,
        input: f64,
        kernels: &[[f64; LINEAR_PHASE_FIR_TAPS]; DSP_BAND_COUNT],
    ) -> [f64; DSP_BAND_COUNT] {
        self.history[self.write_idx] = input;
        let mut out = [0.0_f64; DSP_BAND_COUNT];
        let mut idx = self.write_idx;
        let mut tap = 0;
        while tap < LINEAR_PHASE_FIR_TAPS {
            let sample = self.history[idx];
            out[0] += sample * kernels[0][tap];
            out[1] += sample * kernels[1][tap];
            out[2] += sample * kernels[2][tap];
            out[3] += sample * kernels[3][tap];
            if idx == 0 {
                idx = LINEAR_PHASE_FIR_TAPS - 1;
            } else {
                idx -= 1;
            }
            tap += 1;
        }
        self.write_idx += 1;
        if self.write_idx >= LINEAR_PHASE_FIR_TAPS {
            self.write_idx = 0;
        }
        [
            flush_denormal(out[0]),
            flush_denormal(out[1]),
            flush_denormal(out[2]),
            flush_denormal(out[3]),
        ]
    }
}

fn design_windowed_sinc_lowpass(fc: f64, sample_rate: f64) -> [f64; LINEAR_PHASE_FIR_TAPS] {
    let mut kernel = [0.0_f64; LINEAR_PHASE_FIR_TAPS];
    let norm_fc = (fc / sample_rate).clamp(1e-5, 0.48);
    let mid = LINEAR_PHASE_LATENCY_SAMPLES as f64;
    let denom = (LINEAR_PHASE_FIR_TAPS - 1) as f64;
    let mut sum = 0.0_f64;
    let mut n = 0;
    while n < LINEAR_PHASE_FIR_TAPS {
        let nf = n as f64;
        let w = 0.35875 - 0.48829 * (TAU * nf / denom).cos()
            + 0.14128 * (2.0 * TAU * nf / denom).cos()
            - 0.01168 * (3.0 * TAU * nf / denom).cos();
        let x = nf - mid;
        let sinc = if x.abs() < 1e-12 {
            2.0 * norm_fc
        } else {
            (TAU * norm_fc * x).sin() / (PI * x)
        };
        let coeff = sinc * w;
        kernel[n] = coeff;
        sum += coeff;
        n += 1;
    }
    if sum.abs() > 1e-12 {
        let inv = 1.0 / sum;
        let mut i = 0;
        while i < LINEAR_PHASE_FIR_TAPS {
            kernel[i] *= inv;
            i += 1;
        }
    }
    kernel
}

fn build_fir_band_kernels(
    split_hz: [f32; DSP_SPLIT_COUNT],
    sample_rate: f64,
) -> [[f64; LINEAR_PHASE_FIR_TAPS]; DSP_BAND_COUNT] {
    let lp0 = design_windowed_sinc_lowpass(f64::from(split_hz[0]), sample_rate);
    let lp1 = design_windowed_sinc_lowpass(f64::from(split_hz[1]), sample_rate);
    let lp2 = design_windowed_sinc_lowpass(f64::from(split_hz[2]), sample_rate);
    let mut kernels = [[0.0_f64; LINEAR_PHASE_FIR_TAPS]; DSP_BAND_COUNT];
    let mut n = 0;
    while n < LINEAR_PHASE_FIR_TAPS {
        let delta = if n == LINEAR_PHASE_LATENCY_SAMPLES {
            1.0
        } else {
            0.0
        };
        kernels[0][n] = lp0[n];
        kernels[1][n] = lp1[n] - lp0[n];
        kernels[2][n] = lp2[n] - lp1[n];
        kernels[3][n] = delta - lp2[n];
        n += 1;
    }
    kernels
}

#[derive(Debug, Clone, Copy)]
pub struct MultibandLr4Crossover {
    sample_rate: f64,
    mode: DspCrossoverMode,
    split_hz: [f32; DSP_SPLIT_COUNT],
    min_phase_l: MinimumPhaseChannelCrossover,
    min_phase_r: MinimumPhaseChannelCrossover,
    fir_kernels: [[f64; LINEAR_PHASE_FIR_TAPS]; DSP_BAND_COUNT],
    fir_l: LinearPhaseFirChannelCrossover,
    fir_r: LinearPhaseFirChannelCrossover,
}

impl MultibandLr4Crossover {
    pub fn new(sample_rate: f64, split_hz: [f32; DSP_SPLIT_COUNT], mode: DspCrossoverMode) -> Self {
        Self {
            sample_rate,
            mode,
            split_hz,
            min_phase_l: MinimumPhaseChannelCrossover::new(split_hz, sample_rate),
            min_phase_r: MinimumPhaseChannelCrossover::new(split_hz, sample_rate),
            fir_kernels: build_fir_band_kernels(split_hz, sample_rate),
            fir_l: LinearPhaseFirChannelCrossover::new(),
            fir_r: LinearPhaseFirChannelCrossover::new(),
        }
    }

    pub fn update(&mut self, split_hz: [f32; DSP_SPLIT_COUNT], mode: DspCrossoverMode) {
        self.mode = mode;
        if split_hz != self.split_hz {
            self.split_hz = split_hz;
            self.min_phase_l.update(split_hz, self.sample_rate);
            self.min_phase_r.update(split_hz, self.sample_rate);
            self.fir_kernels = build_fir_band_kernels(split_hz, self.sample_rate);
        }
    }

    pub fn latency_samples(&self) -> usize {
        match self.mode {
            DspCrossoverMode::MinimumPhaseLr4 => 0,
            DspCrossoverMode::LinearPhaseFirLr4 => LINEAR_PHASE_LATENCY_SAMPLES,
        }
    }

    pub fn reset(&mut self) {
        self.min_phase_l.reset();
        self.min_phase_r.reset();
        self.fir_l.reset();
        self.fir_r.reset();
    }

    #[inline]
    pub fn process_stereo(
        &mut self,
        left: f64,
        right: f64,
    ) -> ([f64; DSP_BAND_COUNT], [f64; DSP_BAND_COUNT]) {
        match self.mode {
            DspCrossoverMode::MinimumPhaseLr4 => (
                self.min_phase_l.process(left),
                self.min_phase_r.process(right),
            ),
            DspCrossoverMode::LinearPhaseFirLr4 => (
                self.fir_l.process(left, &self.fir_kernels),
                self.fir_r.process(right, &self.fir_kernels),
            ),
        }
    }
}
