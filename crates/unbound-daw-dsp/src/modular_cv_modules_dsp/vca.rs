use crate::RenderSeed;
use crate::smoother::ParamSmoother;

use super::{
    DEFAULT_SAMPLE_RATE_HZ, read_input, read_param, sanitize_sample_rate, soft_clip_knee_f64,
    write_output,
};

pub const VCA_IN_CH1_AUDIO: usize = 0;
pub const VCA_IN_CH1_CV: usize = 1;
pub const VCA_IN_CH2_AUDIO: usize = 2;
pub const VCA_IN_CH2_CV: usize = 3;

pub const VCA_PARAM_CH1_LEVEL: usize = 0;
pub const VCA_PARAM_CH1_CV_AMOUNT: usize = 1;
pub const VCA_PARAM_CH2_LEVEL: usize = 2;
pub const VCA_PARAM_CH2_CV_AMOUNT: usize = 3;
pub const VCA_PARAM_CURVE: usize = 4;
pub const VCA_PARAM_SMOOTH_MS: usize = 5;

pub const VCA_OUT_CH1: usize = 0;
pub const VCA_OUT_CH2: usize = 1;
pub const VCA_OUT_MIX: usize = 2;

const DEFAULT_SMOOTH_TAU_MS: f64 = 5.0;
const EXP_CURVE_K: f64 = 4.0;
const MAX_GAIN: f64 = 2.0;
const OUTPUT_LIMIT: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VcaResponseCurve {
    Linear = 0,
    Exponential = 1,
}

impl VcaResponseCurve {
    #[inline]
    pub fn from_param(value: f64) -> Self {
        if value >= 0.5 {
            Self::Exponential
        } else {
            Self::Linear
        }
    }
}

#[derive(Debug, Clone)]
pub struct VcaCore {
    sample_rate: f64,
    gain_smoother_ch1: ParamSmoother,
    gain_smoother_ch2: ParamSmoother,
}

impl Default for VcaCore {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl VcaCore {
    pub fn new(sample_rate: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate);
        Self {
            sample_rate: sr,
            gain_smoother_ch1: ParamSmoother::new(0.0, DEFAULT_SMOOTH_TAU_MS, sr),
            gain_smoother_ch2: ParamSmoother::new(0.0, DEFAULT_SMOOTH_TAU_MS, sr),
        }
    }

    pub fn reset(&mut self, sample_rate: f32, _seed: RenderSeed) {
        let sr = sanitize_sample_rate(sample_rate);
        self.sample_rate = sr;
        self.gain_smoother_ch1 = ParamSmoother::new(0.0, DEFAULT_SMOOTH_TAU_MS, sr);
        self.gain_smoother_ch2 = ParamSmoother::new(0.0, DEFAULT_SMOOTH_TAU_MS, sr);
    }

    #[inline]
    fn shape_gain(level: f64, cv: f64, cv_amount: f64, curve: VcaResponseCurve) -> f64 {
        let clamped_cv = cv.clamp(0.0, MAX_GAIN);
        let control = (level * ((1.0 - cv_amount) + cv_amount * clamped_cv)).clamp(0.0, MAX_GAIN);
        match curve {
            VcaResponseCurve::Linear => control,
            VcaResponseCurve::Exponential => {
                let norm = (control / MAX_GAIN).clamp(0.0, 1.0);
                let denom = EXP_CURVE_K.exp() - 1.0;
                MAX_GAIN * ((EXP_CURVE_K * norm).exp() - 1.0) / denom
            }
        }
    }

    pub fn process_sample(&mut self, inputs: &[f32], params: &[f32], outputs: &mut [f32]) {
        let ch1_level = read_param(params, VCA_PARAM_CH1_LEVEL, 1.0).clamp(0.0, MAX_GAIN);
        let ch1_cv_amt = read_param(params, VCA_PARAM_CH1_CV_AMOUNT, 1.0).clamp(0.0, 1.0);
        let ch2_level = read_param(params, VCA_PARAM_CH2_LEVEL, 1.0).clamp(0.0, MAX_GAIN);
        let ch2_cv_amt = read_param(params, VCA_PARAM_CH2_CV_AMOUNT, 1.0).clamp(0.0, 1.0);
        let curve = VcaResponseCurve::from_param(read_param(params, VCA_PARAM_CURVE, 0.0));

        let ch1_audio = read_input(inputs, VCA_IN_CH1_AUDIO);
        let ch1_cv = read_input(inputs, VCA_IN_CH1_CV);
        let ch2_audio = read_input(inputs, VCA_IN_CH2_AUDIO);
        let ch2_cv = read_input(inputs, VCA_IN_CH2_CV);

        let target_g1 = Self::shape_gain(ch1_level, ch1_cv, ch1_cv_amt, curve);
        let target_g2 = Self::shape_gain(ch2_level, ch2_cv, ch2_cv_amt, curve);

        self.gain_smoother_ch1.set_target(target_g1);
        self.gain_smoother_ch2.set_target(target_g2);

        let g1 = self.gain_smoother_ch1.next();
        let g2 = self.gain_smoother_ch2.next();

        let out1 = soft_clip_knee_f64(ch1_audio * g1, 2.0, OUTPUT_LIMIT);
        let out2 = soft_clip_knee_f64(ch2_audio * g2, 2.0, OUTPUT_LIMIT);
        let mix = soft_clip_knee_f64(out1 + out2, 2.0, OUTPUT_LIMIT);

        write_output(outputs, VCA_OUT_CH1, out1);
        if outputs.len() > VCA_OUT_CH2 {
            write_output(outputs, VCA_OUT_CH2, out2);
        }
        if outputs.len() > VCA_OUT_MIX {
            write_output(outputs, VCA_OUT_MIX, mix);
        }
    }
}
