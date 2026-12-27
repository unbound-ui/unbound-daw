use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::BLOCK_FRAMES;
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

const MAX_CHORUS_DELAY_MS: f64 = 40.0;

const HASH_RATE_HZ: u64 = param_key_hash("rate_hz");
const HASH_DEPTH_MS: u64 = param_key_hash("depth_ms");
const HASH_DELAY_MS: u64 = param_key_hash("delay_ms");
const HASH_FEEDBACK: u64 = param_key_hash("feedback");
const HASH_STEREO_WIDTH: u64 = param_key_hash("stereo_width");
const HASH_MIX: u64 = param_key_hash("mix");

#[derive(Debug, Clone, Copy)]
pub struct StereoChorusParams {
    pub rate_hz: f64,
    pub depth_ms: f64,
    pub delay_ms: f64,
    pub feedback: f64,
    pub stereo_width: f64,
    pub mix: f64,
}

impl Default for StereoChorusParams {
    fn default() -> Self {
        Self {
            rate_hz: 0.8,
            depth_ms: 4.0,
            delay_ms: 10.0,
            feedback: 0.15,
            stereo_width: 1.0,
            mix: 0.35,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StereoChorus {
    sample_rate_hz: f64,
    buf_l: Vec<f64>,
    buf_r: Vec<f64>,
    write_pos: usize,
    lfo_phase: f64,
    rate_hz: ParamSmoother,
    depth_ms: ParamSmoother,
    delay_ms: ParamSmoother,
    feedback: ParamSmoother,
    stereo_width: ParamSmoother,
    mix: ParamSmoother,
}

impl StereoChorus {
    pub fn new(params: StereoChorusParams, sample_rate_hz: f64) -> Self {
        let max_samples =
            ((sample_rate_hz * MAX_CHORUS_DELAY_MS * 0.001).ceil() as usize).max(64) + 8;
        Self {
            sample_rate_hz,
            buf_l: vec![0.0; max_samples],
            buf_r: vec![0.0; max_samples],
            write_pos: 0,
            lfo_phase: 0.0,
            rate_hz: ParamSmoother::new(params.rate_hz.clamp(0.05, 8.0), 12.0, sample_rate_hz),
            depth_ms: ParamSmoother::new(params.depth_ms.clamp(0.0, 15.0), 12.0, sample_rate_hz),
            delay_ms: ParamSmoother::new(params.delay_ms.clamp(2.0, 25.0), 12.0, sample_rate_hz),
            feedback: ParamSmoother::new(params.feedback.clamp(0.0, 0.7), 10.0, sample_rate_hz),
            stereo_width: ParamSmoother::new(
                params.stereo_width.clamp(0.0, 2.0),
                10.0,
                sample_rate_hz,
            ),
            mix: ParamSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, sample_rate_hz),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_RATE_HZ => {
                self.rate_hz.set_target(value.clamp(0.05, 8.0));
                true
            }
            HASH_DEPTH_MS => {
                self.depth_ms.set_target(value.clamp(0.0, 15.0));
                true
            }
            HASH_DELAY_MS => {
                self.delay_ms.set_target(value.clamp(2.0, 25.0));
                true
            }
            HASH_FEEDBACK => {
                self.feedback.set_target(value.clamp(0.0, 0.7));
                true
            }
            HASH_STEREO_WIDTH => {
                self.stereo_width.set_target(value.clamp(0.0, 2.0));
                true
            }
            HASH_MIX => {
                self.mix.set_target(value.clamp(0.0, 1.0));
                true
            }
            _ => false,
        }
    }

    #[inline]
    fn read_frac(buf: &[f64], write_pos: usize, delay_samples: f64) -> f64 {
        let len = buf.len();
        let clamped = delay_samples.clamp(1.0, (len - 3) as f64);
        let int_d = clamped.floor() as usize;
        let frac = clamped - (int_d as f64);
        let idx0 = (write_pos + len - int_d) % len;
        let idx1 = if idx0 == 0 { len - 1 } else { idx0 - 1 };
        buf[idx0] + (buf[idx1] - buf[idx0]) * frac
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
        let len = self.buf_l.len();
        let max_delay_samples = (len - 3) as f64;
        for i in start..end {
            let rate = self.rate_hz.next().clamp(0.05, 8.0);
            let depth_s = self.depth_ms.next().clamp(0.0, 15.0) * 0.001 * self.sample_rate_hz;
            let base_s = self.delay_ms.next().clamp(2.0, 25.0) * 0.001 * self.sample_rate_hz;
            let fb = self.feedback.next().clamp(0.0, 0.7);
            let width = self.stereo_width.next().clamp(0.0, 2.0);
            let mix = self.mix.next().clamp(0.0, 1.0);
            let dry = 1.0 - mix;

            let theta = TAU * self.lfo_phase;
            self.lfo_phase = (self.lfo_phase + rate / self.sample_rate_hz).rem_euclid(1.0);

            let lfo_l1 = theta.sin();
            let lfo_l2 = (theta + FRAC_PI_2).sin();
            let lfo_r1 = (theta + PI).sin();
            let lfo_r2 = (theta + PI + FRAC_PI_2).sin();

            let d_l1 = (base_s + depth_s * lfo_l1).clamp(1.0, max_delay_samples);
            let d_l2 = (base_s + depth_s * lfo_l2).clamp(1.0, max_delay_samples);
            let d_r1 = (base_s + depth_s * lfo_r1).clamp(1.0, max_delay_samples);
            let d_r2 = (base_s + depth_s * lfo_r2).clamp(1.0, max_delay_samples);

            let tap_l = 0.5
                * (Self::read_frac(&self.buf_l, self.write_pos, d_l1)
                    + Self::read_frac(&self.buf_l, self.write_pos, d_l2));
            let tap_r = 0.5
                * (Self::read_frac(&self.buf_r, self.write_pos, d_r1)
                    + Self::read_frac(&self.buf_r, self.write_pos, d_r2));

            let xl = in_l[i];
            let xr = in_r[i];
            self.buf_l[self.write_pos] = flush_denormal((xl + tap_l * fb).clamp(-2.0, 2.0));
            self.buf_r[self.write_pos] = flush_denormal((xr + tap_r * fb).clamp(-2.0, 2.0));

            self.write_pos += 1;
            if self.write_pos >= len {
                self.write_pos = 0;
            }

            let mid = 0.5 * (tap_l + tap_r);
            let side = 0.5 * (tap_l - tap_r) * width;
            let wet_l = mid + side;
            let wet_r = mid - side;

            out_l[i] = xl * dry + wet_l * mix;
            out_r[i] = xr * dry + wet_r * mix;
        }
    }
}
