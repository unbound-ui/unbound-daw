use std::f64::consts::PI;

use crate::RenderSeed;
use crate::smoother::flush_denormal;

use super::{
    DEFAULT_SAMPLE_RATE_HZ, read_input, read_param, sanitize_sample_rate, soft_clip_f64,
    write_output,
};

pub const VCF_IN_AUDIO: usize = 0;
pub const VCF_IN_CUTOFF_CV: usize = 1;
pub const VCF_IN_RESONANCE_CV: usize = 2;

pub const VCF_PARAM_MODE: usize = 0;
pub const VCF_PARAM_CUTOFF_HZ: usize = 1;
pub const VCF_PARAM_RESONANCE: usize = 2;
pub const VCF_PARAM_CUTOFF_CV_DEPTH: usize = 3;
pub const VCF_PARAM_DRIVE: usize = 4;

pub const VCF_OUT_MAIN: usize = 0;
pub const VCF_OUT_LP: usize = 1;
pub const VCF_OUT_BP: usize = 2;
pub const VCF_OUT_HP: usize = 3;
pub const VCF_OUT_NOTCH: usize = 4;

const DEFAULT_CUTOFF_HZ: f64 = 1_000.0;
const MIN_CUTOFF_HZ: f64 = 10.0;
const MAX_CUTOFF_HZ: f64 = 20_000.0;
const STATE_LIMIT: f64 = 4.0;
const OUTPUT_LIMIT: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcfMode {
    LowPass = 0,
    BandPass = 1,
    HighPass = 2,
    Notch = 3,
}

impl VcfMode {
    #[inline]
    pub fn from_param(value: f64) -> Self {
        let idx = value.round() as i32;
        match idx {
            1 => Self::BandPass,
            2 => Self::HighPass,
            3 => Self::Notch,
            _ => Self::LowPass,
        }
    }
}

pub type MultiModeVcf = ZdfSvfCore;

#[derive(Debug, Clone)]
pub struct ZdfSvfCore {
    sample_rate: f64,
    ic1eq: f64,
    ic2eq: f64,
}

impl Default for ZdfSvfCore {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl ZdfSvfCore {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    pub fn reset(&mut self, sample_rate: f32, _seed: RenderSeed) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    pub fn process_sample(&mut self, inputs: &[f32], params: &[f32], outputs: &mut [f32]) {
        let mode = VcfMode::from_param(read_param(params, VCF_PARAM_MODE, 0.0));
        let base_cutoff = read_param(params, VCF_PARAM_CUTOFF_HZ, DEFAULT_CUTOFF_HZ)
            .clamp(MIN_CUTOFF_HZ, MAX_CUTOFF_HZ);
        let base_res = read_param(params, VCF_PARAM_RESONANCE, 0.0).clamp(0.0, 1.0);
        let cutoff_cv_depth = read_param(params, VCF_PARAM_CUTOFF_CV_DEPTH, 1.0).clamp(0.0, 8.0);
        let drive = read_param(params, VCF_PARAM_DRIVE, 1.0).clamp(0.1, 4.0);

        let audio_in = read_input(inputs, VCF_IN_AUDIO);
        let cutoff_cv = read_input(inputs, VCF_IN_CUTOFF_CV).clamp(-8.0, 8.0);
        let res_cv = read_input(inputs, VCF_IN_RESONANCE_CV).clamp(-1.0, 1.0);

        let max_fc = self.sample_rate * 0.45;
        let mod_oct = (cutoff_cv * cutoff_cv_depth).clamp(-8.0, 8.0);
        let fc = (base_cutoff * 2.0_f64.powf(mod_oct)).clamp(MIN_CUTOFF_HZ, max_fc);
        let res = (base_res + res_cv).clamp(0.0, 1.0);

        let g = (PI * fc / self.sample_rate).tan();
        let k = (2.0 - 1.98 * res).max(0.02);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v0 = soft_clip_f64(audio_in * drive, STATE_LIMIT);
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;

        self.ic1eq = flush_denormal(soft_clip_f64(2.0 * v1 - self.ic1eq, STATE_LIMIT));
        self.ic2eq = flush_denormal(soft_clip_f64(2.0 * v2 - self.ic2eq, STATE_LIMIT));

        let lp = soft_clip_f64(v2, OUTPUT_LIMIT);
        let bp = soft_clip_f64(v1, OUTPUT_LIMIT);
        let hp = soft_clip_f64(v0 - k * v1 - v2, OUTPUT_LIMIT);
        let notch = soft_clip_f64(v0 - k * v1, OUTPUT_LIMIT);

        let main_out = match mode {
            VcfMode::LowPass => lp,
            VcfMode::BandPass => bp,
            VcfMode::HighPass => hp,
            VcfMode::Notch => notch,
        };

        write_output(outputs, VCF_OUT_MAIN, main_out);
        if outputs.len() > VCF_OUT_LP {
            write_output(outputs, VCF_OUT_LP, lp);
        }
        if outputs.len() > VCF_OUT_BP {
            write_output(outputs, VCF_OUT_BP, bp);
        }
        if outputs.len() > VCF_OUT_HP {
            write_output(outputs, VCF_OUT_HP, hp);
        }
        if outputs.len() > VCF_OUT_NOTCH {
            write_output(outputs, VCF_OUT_NOTCH, notch);
        }
    }
}
