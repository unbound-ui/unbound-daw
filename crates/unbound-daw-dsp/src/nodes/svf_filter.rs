use std::f64::consts::PI;

use crate::BLOCK_FRAMES;
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

const HASH_CUTOFF_HZ: u64 = param_key_hash("cutoff_hz");
const HASH_Q: u64 = param_key_hash("q");
const HASH_MIX: u64 = param_key_hash("mix");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvfMode {
    Lowpass,
    Highpass,
    Bandpass,
    Notch,
}

#[derive(Debug, Clone, Copy)]
pub struct SvfParams {
    pub mode: SvfMode,
    pub cutoff_hz: f64,
    pub q: f64,
    pub mix: f64,
}

impl Default for SvfParams {
    fn default() -> Self {
        Self {
            mode: SvfMode::Lowpass,
            cutoff_hz: 4_000.0,
            q: 0.707,
            mix: 1.0,
        }
    }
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
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        match mode {
            SvfMode::Lowpass => v2,
            SvfMode::Bandpass => v1,
            SvfMode::Highpass => v0 - k * v1 - v2,
            SvfMode::Notch => v0 - k * v1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SvfFilter {
    params: SvfParams,
    sample_rate_hz: f64,
    cutoff_smoother: ParamSmoother,
    q_smoother: ParamSmoother,
    mix_smoother: ParamSmoother,
    left: SvfChannelState,
    right: SvfChannelState,
}

impl SvfFilter {
    pub fn new(params: SvfParams, sample_rate_hz: f64) -> Self {
        let max_cutoff = sample_rate_hz * 0.45;
        Self {
            params,
            sample_rate_hz,
            cutoff_smoother: ParamSmoother::new(
                params.cutoff_hz.clamp(20.0, max_cutoff),
                10.0,
                sample_rate_hz,
            ),
            q_smoother: ParamSmoother::new(params.q.clamp(0.1, 18.0), 10.0, sample_rate_hz),
            mix_smoother: ParamSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, sample_rate_hz),
            left: SvfChannelState::new(),
            right: SvfChannelState::new(),
        }
    }

    pub fn set_cutoff_and_q(&mut self, cutoff_hz: f64, q: f64) {
        let max_cutoff = self.sample_rate_hz * 0.45;
        let c = cutoff_hz.clamp(20.0, max_cutoff);
        let clamped_q = q.clamp(0.1, 18.0);
        self.params.cutoff_hz = c;
        self.params.q = clamped_q;
        self.cutoff_smoother.set_target(c);
        self.q_smoother.set_target(clamped_q);
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let max_cutoff = self.sample_rate_hz * 0.45;
        match param_hash {
            HASH_CUTOFF_HZ => {
                let c = value.clamp(20.0, max_cutoff);
                self.params.cutoff_hz = c;
                self.cutoff_smoother.set_target(c);
                true
            }
            HASH_Q => {
                let q = value.clamp(0.1, 18.0);
                self.params.q = q;
                self.q_smoother.set_target(q);
                true
            }
            HASH_MIX => {
                let m = value.clamp(0.0, 1.0);
                self.params.mix = m;
                self.mix_smoother.set_target(m);
                true
            }
            _ => false,
        }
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
        let mode = self.params.mode;
        let max_cutoff = self.sample_rate_hz * 0.45;

        if self.cutoff_smoother.is_settled()
            && self.q_smoother.is_settled()
            && self.mix_smoother.is_settled()
        {
            let clamped_cutoff = self.cutoff_smoother.current().clamp(20.0, max_cutoff);
            let clamped_q = self.q_smoother.current().clamp(0.1, 18.0);
            let mix = self.mix_smoother.current().clamp(0.0, 1.0);
            let dry = 1.0 - mix;

            let g = (PI * clamped_cutoff / self.sample_rate_hz).tan();
            let k = 1.0 / clamped_q;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;

            for i in start..end {
                let wet_l = self.left.process(in_l[i], k, a1, a2, a3, mode);
                let wet_r = self.right.process(in_r[i], k, a1, a2, a3, mode);
                out_l[i] = in_l[i] * dry + wet_l * mix;
                out_r[i] = in_r[i] * dry + wet_r * mix;
            }
            return;
        }

        for i in start..end {
            let clamped_cutoff = self.cutoff_smoother.next().clamp(20.0, max_cutoff);
            let clamped_q = self.q_smoother.next().clamp(0.1, 18.0);
            let mix = self.mix_smoother.next().clamp(0.0, 1.0);
            let dry = 1.0 - mix;

            let g = (PI * clamped_cutoff / self.sample_rate_hz).tan();
            let k = 1.0 / clamped_q;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;

            let wet_l = self.left.process(in_l[i], k, a1, a2, a3, mode);
            let wet_r = self.right.process(in_r[i], k, a1, a2, a3, mode);
            out_l[i] = in_l[i] * dry + wet_l * mix;
            out_r[i] = in_r[i] * dry + wet_r * mix;
        }
    }
}
