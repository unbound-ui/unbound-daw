use std::f64::consts::TAU;

use crate::BLOCK_FRAMES;
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

const MAX_DELAY_SECONDS: f64 = 2.0;

const HASH_DELAY_L_MS: u64 = param_key_hash("delay_l_ms");
const HASH_DELAY_R_MS: u64 = param_key_hash("delay_r_ms");
const HASH_FEEDBACK: u64 = param_key_hash("feedback");
const HASH_DAMPING_HZ: u64 = param_key_hash("damping_hz");
const HASH_MIX: u64 = param_key_hash("mix");

#[derive(Debug, Clone, Copy)]
pub struct StereoDelayParams {
    pub delay_l_ms: f64,
    pub delay_r_ms: f64,
    pub feedback: f64,
    pub ping_pong: bool,
    pub damping_hz: f64,
    pub mix: f64,
}

impl Default for StereoDelayParams {
    fn default() -> Self {
        Self {
            delay_l_ms: 250.0,
            delay_r_ms: 375.0,
            feedback: 0.35,
            ping_pong: false,
            damping_hz: 6_000.0,
            mix: 0.25,
        }
    }
}

#[derive(Debug, Clone)]
pub struct StereoDelay {
    sample_rate_hz: f64,
    ping_pong: bool,
    buf_l: Vec<f64>,
    buf_r: Vec<f64>,
    write_pos: usize,
    lp_l: f64,
    lp_r: f64,
    delay_l_samples: ParamSmoother,
    delay_r_samples: ParamSmoother,
    feedback: ParamSmoother,
    damping_alpha: ParamSmoother,
    mix: ParamSmoother,
}

impl StereoDelay {
    pub fn new(params: StereoDelayParams, sample_rate_hz: f64) -> Self {
        let max_samples = ((sample_rate_hz * MAX_DELAY_SECONDS).ceil() as usize).max(64) + 4;
        let dl = ms_to_samples(params.delay_l_ms, sample_rate_hz, max_samples);
        let dr = ms_to_samples(params.delay_r_ms, sample_rate_hz, max_samples);
        let damp = damping_hz_to_alpha(params.damping_hz, sample_rate_hz);
        Self {
            sample_rate_hz,
            ping_pong: params.ping_pong,
            buf_l: vec![0.0; max_samples],
            buf_r: vec![0.0; max_samples],
            write_pos: 0,
            lp_l: 0.0,
            lp_r: 0.0,
            delay_l_samples: ParamSmoother::new(dl, 15.0, sample_rate_hz),
            delay_r_samples: ParamSmoother::new(dr, 15.0, sample_rate_hz),
            feedback: ParamSmoother::new(params.feedback.clamp(0.0, 0.92), 10.0, sample_rate_hz),
            damping_alpha: ParamSmoother::new(damp, 10.0, sample_rate_hz),
            mix: ParamSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, sample_rate_hz),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let max_samples = self.buf_l.len();
        match param_hash {
            HASH_DELAY_L_MS => {
                let s = ms_to_samples(value, self.sample_rate_hz, max_samples);
                self.delay_l_samples.set_target(s);
                true
            }
            HASH_DELAY_R_MS => {
                let s = ms_to_samples(value, self.sample_rate_hz, max_samples);
                self.delay_r_samples.set_target(s);
                true
            }
            HASH_FEEDBACK => {
                self.feedback.set_target(value.clamp(0.0, 0.92));
                true
            }
            HASH_DAMPING_HZ => {
                let a = damping_hz_to_alpha(value, self.sample_rate_hz);
                self.damping_alpha.set_target(a);
                true
            }
            HASH_MIX => {
                self.mix.set_target(value.clamp(0.0, 1.0));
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
        let len = self.buf_l.len();
        for i in start..end {
            let dl = self.delay_l_samples.next();
            let dr = self.delay_r_samples.next();
            let fb = self.feedback.next().clamp(0.0, 0.92);
            let damp_a = self.damping_alpha.next().clamp(0.01, 1.0);
            let mix = self.mix.next().clamp(0.0, 1.0);
            let dry = 1.0 - mix;

            let delayed_l = read_frac(&self.buf_l, self.write_pos, dl, len);
            let delayed_r = read_frac(&self.buf_r, self.write_pos, dr, len);

            self.lp_l = flush_denormal(self.lp_l + (delayed_l - self.lp_l) * damp_a);
            self.lp_r = flush_denormal(self.lp_r + (delayed_r - self.lp_r) * damp_a);

            let (fb_l, fb_r) = if self.ping_pong {
                (self.lp_r * fb, self.lp_l * fb)
            } else {
                (self.lp_l * fb, self.lp_r * fb)
            };

            let xl = in_l[i];
            let xr = in_r[i];
            self.buf_l[self.write_pos] = flush_denormal(xl + fb_l);
            self.buf_r[self.write_pos] = flush_denormal(xr + fb_r);

            self.write_pos += 1;
            if self.write_pos >= len {
                self.write_pos = 0;
            }

            out_l[i] = xl * dry + delayed_l * mix;
            out_r[i] = xr * dry + delayed_r * mix;
        }
    }
}

fn ms_to_samples(ms: f64, sample_rate_hz: f64, buf_len: usize) -> f64 {
    let clamped_ms = ms.clamp(1.0, MAX_DELAY_SECONDS * 1000.0);
    let max_delay = (buf_len.saturating_sub(2)) as f64;
    (clamped_ms * 0.001 * sample_rate_hz).clamp(1.0, max_delay)
}

fn damping_hz_to_alpha(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped = freq_hz.clamp(200.0, (sample_rate_hz * 0.45).max(200.0));
    1.0 - (-TAU * clamped / sample_rate_hz).exp()
}

#[inline]
fn read_frac(buf: &[f64], write_pos: usize, delay_samples: f64, len: usize) -> f64 {
    let int_part = delay_samples.floor() as usize;
    let frac = delay_samples - (int_part as f64);
    let idx0 = (write_pos + len - (int_part % len)) % len;
    let idx1 = if idx0 == 0 { len - 1 } else { idx0 - 1 };
    buf[idx0] + (buf[idx1] - buf[idx0]) * frac
}
