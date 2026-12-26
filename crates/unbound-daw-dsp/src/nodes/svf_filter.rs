use std::f64::consts::PI;

use crate::BLOCK_FRAMES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvfMode {
    Lowpass,
    Highpass,
    Bandpass,
}

#[derive(Debug, Clone, Copy)]
pub struct SvfParams {
    pub mode: SvfMode,
    pub cutoff_hz: f64,
    pub q: f64,
    pub mix: f64,
}

#[derive(Debug, Clone, Copy)]
struct SvfChannelState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfChannelState {
    const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    fn process(&mut self, v0: f64, k: f64, a1: f64, a2: f64, a3: f64, mode: SvfMode) -> f64 {
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = 2.0 * v1 - self.ic1eq;
        self.ic2eq = 2.0 * v2 - self.ic2eq;
        match mode {
            SvfMode::Lowpass => v2,
            SvfMode::Bandpass => v1,
            SvfMode::Highpass => v0 - k * v1 - v2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SvfFilter {
    params: SvfParams,
    sample_rate_hz: f64,
    left: SvfChannelState,
    right: SvfChannelState,
}

impl SvfFilter {
    pub fn new(params: SvfParams, sample_rate_hz: f64) -> Self {
        Self {
            params,
            sample_rate_hz,
            left: SvfChannelState::new(),
            right: SvfChannelState::new(),
        }
    }

    pub fn set_cutoff_and_q(&mut self, cutoff_hz: f64, q: f64) {
        self.params.cutoff_hz = cutoff_hz;
        self.params.q = q;
    }

    pub fn process_range(
        &mut self,
        in_l: &[f64; BLOCK_FRAMES],
        in_r: &[f64; BLOCK_FRAMES],
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        let clamped_cutoff = self
            .params
            .cutoff_hz
            .clamp(20.0, self.sample_rate_hz * 0.45);
        let clamped_q = self.params.q.clamp(0.1, 18.0);
        let mix = self.params.mix.clamp(0.0, 1.0);
        let dry = 1.0 - mix;

        let g = (PI * clamped_cutoff / self.sample_rate_hz).tan();
        let k = 1.0 / clamped_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let mode = self.params.mode;

        for i in start..end {
            let wet_l = self.left.process(in_l[i], k, a1, a2, a3, mode);
            let wet_r = self.right.process(in_r[i], k, a1, a2, a3, mode);
            out_l[i] = in_l[i] * dry + wet_l * mix;
            out_r[i] = in_r[i] * dry + wet_r * mix;
        }
    }
}
