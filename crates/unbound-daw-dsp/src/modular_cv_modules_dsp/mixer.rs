use crate::RenderSeed;
use crate::smoother::flush_denormal;

use super::{
    DEFAULT_SAMPLE_RATE_HZ, MAX_SAFE_CV_MAGNITUDE, read_input, read_param, sanitize_sample_rate,
    soft_clip_f64, write_output,
};

pub const MIXER_IN_CH1: usize = 0;
pub const MIXER_IN_CH2: usize = 1;
pub const MIXER_IN_CH3: usize = 2;
pub const MIXER_IN_CH4: usize = 3;

pub const MIXER_PARAM_GAIN_1: usize = 0;
pub const MIXER_PARAM_GAIN_2: usize = 1;
pub const MIXER_PARAM_GAIN_3: usize = 2;
pub const MIXER_PARAM_GAIN_4: usize = 3;
pub const MIXER_PARAM_DC_OFFSET: usize = 4;
pub const MIXER_PARAM_SOFT_CLIP: usize = 5;

pub const MIXER_OUT_SUM: usize = 0;
pub const MIXER_OUT_INVERTED: usize = 1;

const MAX_DC_OFFSET: f64 = 5.0;

pub type MixerAttenuverter = MixerAttenuverterCore;

#[derive(Debug, Clone)]
pub struct MixerAttenuverterCore {
    sample_rate: f64,
}

impl Default for MixerAttenuverterCore {
    fn default() -> Self {
        Self::new(DEFAULT_SAMPLE_RATE_HZ)
    }
}

impl MixerAttenuverterCore {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            sample_rate: sanitize_sample_rate(sample_rate),
        }
    }

    pub fn reset(&mut self, sample_rate: f32, _seed: RenderSeed) {
        self.sample_rate = sanitize_sample_rate(sample_rate);
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn process_sample(&mut self, inputs: &[f32], params: &[f32], outputs: &mut [f32]) {
        let g1 = read_param(params, MIXER_PARAM_GAIN_1, 1.0).clamp(-1.0, 1.0);
        let g2 = read_param(params, MIXER_PARAM_GAIN_2, 1.0).clamp(-1.0, 1.0);
        let g3 = read_param(params, MIXER_PARAM_GAIN_3, 1.0).clamp(-1.0, 1.0);
        let g4 = read_param(params, MIXER_PARAM_GAIN_4, 1.0).clamp(-1.0, 1.0);
        let dc_offset =
            read_param(params, MIXER_PARAM_DC_OFFSET, 0.0).clamp(-MAX_DC_OFFSET, MAX_DC_OFFSET);
        let enable_soft_clip = read_param(params, MIXER_PARAM_SOFT_CLIP, 0.0) >= 0.5;

        let in1 =
            read_input(inputs, MIXER_IN_CH1).clamp(-MAX_SAFE_CV_MAGNITUDE, MAX_SAFE_CV_MAGNITUDE);
        let in2 =
            read_input(inputs, MIXER_IN_CH2).clamp(-MAX_SAFE_CV_MAGNITUDE, MAX_SAFE_CV_MAGNITUDE);
        let in3 =
            read_input(inputs, MIXER_IN_CH3).clamp(-MAX_SAFE_CV_MAGNITUDE, MAX_SAFE_CV_MAGNITUDE);
        let in4 =
            read_input(inputs, MIXER_IN_CH4).clamp(-MAX_SAFE_CV_MAGNITUDE, MAX_SAFE_CV_MAGNITUDE);

        let raw_sum = in1 * g1 + in2 * g2 + in3 * g3 + in4 * g4 + dc_offset;
        let sum = if enable_soft_clip {
            soft_clip_f64(raw_sum, MAX_SAFE_CV_MAGNITUDE)
        } else {
            flush_denormal(raw_sum.clamp(-MAX_SAFE_CV_MAGNITUDE, MAX_SAFE_CV_MAGNITUDE))
        };

        write_output(outputs, MIXER_OUT_SUM, sum);
        if outputs.len() > MIXER_OUT_INVERTED {
            write_output(outputs, MIXER_OUT_INVERTED, -sum);
        }
    }
}
