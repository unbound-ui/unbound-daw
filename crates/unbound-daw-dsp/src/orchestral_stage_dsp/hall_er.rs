use std::f32::consts::TAU;

use crate::orchestral_stage_dsp::params::flush_denormal_f32;

const FDN_CHANNELS: usize = 4;
const BASE_DELAY_SAMPLES_48K: [usize; FDN_CHANNELS] = [1499, 2089, 2713, 3467];
const DAMPING_CUTOFF_HZ: f32 = 5_800.0;
const WET_TAIL_MIX: f32 = 0.55;

#[derive(Debug, Clone)]
pub struct HadamardFdnHall {
    sample_rate: f32,
    lines: [Vec<f32>; FDN_CHANNELS],
    write_indices: [usize; FDN_CHANNELS],
    damp_states: [f32; FDN_CHANNELS],
    damp_alpha: f32,
    feedback_gains: [f32; FDN_CHANNELS],
}

impl HadamardFdnHall {
    pub fn new(sample_rate: f32, decay_seconds: f32) -> Self {
        let scale = sample_rate / 48_000.0;
        let lines = std::array::from_fn(|idx| {
            let len = ((BASE_DELAY_SAMPLES_48K[idx] as f32 * scale).round() as usize).max(32);
            vec![0.0_f32; len]
        });
        let max_fc = sample_rate * 0.45;
        let cutoff = DAMPING_CUTOFF_HZ.min(max_fc);
        let damp_alpha = (1.0 - (-TAU * cutoff / sample_rate).exp()).clamp(0.01, 1.0);
        let mut hall = Self {
            sample_rate,
            lines,
            write_indices: [0; FDN_CHANNELS],
            damp_states: [0.0; FDN_CHANNELS],
            damp_alpha,
            feedback_gains: [0.5; FDN_CHANNELS],
        };
        hall.set_decay_seconds(decay_seconds);
        hall
    }

    pub fn set_decay_seconds(&mut self, decay_seconds: f32) {
        let t60 = if decay_seconds.is_finite() {
            decay_seconds.clamp(0.4, 6.0)
        } else {
            1.8
        };
        for idx in 0..FDN_CHANNELS {
            let delay_sec = self.lines[idx].len() as f32 / self.sample_rate;
            let gain = 10.0_f32.powf(-3.0 * delay_sec / t60).clamp(0.0, 0.992);
            self.feedback_gains[idx] = gain;
        }
    }

    pub fn reset(&mut self) {
        for line in &mut self.lines {
            line.fill(0.0);
        }
        self.write_indices = [0; FDN_CHANNELS];
        self.damp_states = [0.0; FDN_CHANNELS];
    }

    #[inline]
    pub fn process_stereo(&mut self, input_l: f32, input_r: f32) -> (f32, f32) {
        let mut delayed = [0.0_f32; FDN_CHANNELS];
        for idx in 0..FDN_CHANNELS {
            let read_idx = self.write_indices[idx];
            let raw = self.lines[idx][read_idx];
            self.damp_states[idx] = flush_denormal_f32(
                self.damp_states[idx] + self.damp_alpha * (raw - self.damp_states[idx]),
            );
            delayed[idx] = flush_denormal_f32(self.damp_states[idx] * self.feedback_gains[idx]);
        }

        let d0 = delayed[0];
        let d1 = delayed[1];
        let d2 = delayed[2];
        let d3 = delayed[3];

        let h0 = 0.5 * (d0 + d1 + d2 + d3);
        let h1 = 0.5 * (d0 - d1 + d2 - d3);
        let h2 = 0.5 * (d0 + d1 - d2 - d3);
        let h3 = 0.5 * (d0 - d1 - d2 + d3);

        let inj_l = input_l * 0.5;
        let inj_r = input_r * 0.5;
        let next_in = [h0 + inj_l, h1 + inj_r, h2 + inj_l, h3 - inj_r];

        for idx in 0..FDN_CHANNELS {
            let wi = self.write_indices[idx];
            self.lines[idx][wi] = flush_denormal_f32(next_in[idx]);
            let next_wi = wi + 1;
            self.write_indices[idx] = if next_wi >= self.lines[idx].len() {
                0
            } else {
                next_wi
            };
        }

        let tail_l = 0.5 * (d0 + d1 - d2 + d3);
        let tail_r = 0.5 * (d0 - d1 + d2 + d3);

        let out_l = flush_denormal_f32(input_l + tail_l * WET_TAIL_MIX);
        let out_r = flush_denormal_f32(input_r + tail_r * WET_TAIL_MIX);
        (out_l, out_r)
    }
}
