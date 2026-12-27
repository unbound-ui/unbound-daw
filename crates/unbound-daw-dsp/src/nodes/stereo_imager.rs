use std::f64::consts::{PI, SQRT_2};

use crate::BLOCK_FRAMES;
use crate::nodes::db_to_linear;
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

const HASH_MONO_BASS_HZ: u64 = param_key_hash("mono_bass_hz");
const HASH_WIDTH: u64 = param_key_hash("width");
const HASH_BALANCE: u64 = param_key_hash("balance");
const HASH_OUTPUT_GAIN_DB: u64 = param_key_hash("output_gain_db");

#[derive(Debug, Clone, Copy)]
pub struct StereoImagerParams {
    pub mono_bass_hz: f64,
    pub width: f64,
    pub balance: f64,
    pub output_gain_db: f64,
}

impl Default for StereoImagerParams {
    fn default() -> Self {
        Self {
            mono_bass_hz: 120.0,
            width: 1.0,
            balance: 0.0,
            output_gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct CrossoverBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl CrossoverBiquad {
    fn lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        let mut s = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        s.update_lowpass(cutoff_hz, sample_rate_hz);
        s
    }

    fn update_lowpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let clamped = cutoff_hz.clamp(20.0, (sample_rate_hz * 0.45).min(300.0));
        let k = (PI * clamped / sample_rate_hz).tan();
        let k2 = k * k;
        let a0 = 1.0 + SQRT_2 * k + k2;
        let inv_a0 = 1.0 / a0;
        self.b0 = k2 * inv_a0;
        self.b1 = 2.0 * k2 * inv_a0;
        self.b2 = k2 * inv_a0;
        self.a1 = 2.0 * (k2 - 1.0) * inv_a0;
        self.a2 = (1.0 - SQRT_2 * k + k2) * inv_a0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal(self.b0 * input + self.z1);
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        out
    }
}

#[derive(Debug, Clone)]
pub struct StereoImager {
    sample_rate_hz: f64,
    lp_l: CrossoverBiquad,
    lp_r: CrossoverBiquad,
    last_cutoff_hz: f64,
    mono_bass_hz: ParamSmoother,
    width: ParamSmoother,
    balance: ParamSmoother,
    output_gain: ParamSmoother,
}

impl StereoImager {
    pub fn new(params: StereoImagerParams, sample_rate_hz: f64) -> Self {
        let cutoff = params.mono_bass_hz.clamp(20.0, 300.0);
        Self {
            sample_rate_hz,
            lp_l: CrossoverBiquad::lowpass(cutoff, sample_rate_hz),
            lp_r: CrossoverBiquad::lowpass(cutoff, sample_rate_hz),
            last_cutoff_hz: cutoff,
            mono_bass_hz: ParamSmoother::new(cutoff, 15.0, sample_rate_hz),
            width: ParamSmoother::new(params.width.clamp(0.0, 2.0), 10.0, sample_rate_hz),
            balance: ParamSmoother::new(params.balance.clamp(-1.0, 1.0), 10.0, sample_rate_hz),
            output_gain: ParamSmoother::new(
                db_to_linear(params.output_gain_db.clamp(-24.0, 12.0)),
                8.0,
                sample_rate_hz,
            ),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_MONO_BASS_HZ => {
                self.mono_bass_hz.set_target(value.clamp(20.0, 300.0));
                true
            }
            HASH_WIDTH => {
                self.width.set_target(value.clamp(0.0, 2.0));
                true
            }
            HASH_BALANCE => {
                self.balance.set_target(value.clamp(-1.0, 1.0));
                true
            }
            HASH_OUTPUT_GAIN_DB => {
                self.output_gain
                    .set_target(db_to_linear(value.clamp(-24.0, 12.0)));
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
        for i in start..end {
            let cutoff = self.mono_bass_hz.next().clamp(20.0, 300.0);
            if (cutoff - self.last_cutoff_hz).abs() > 0.05 {
                self.lp_l.update_lowpass(cutoff, self.sample_rate_hz);
                self.lp_r.update_lowpass(cutoff, self.sample_rate_hz);
                self.last_cutoff_hz = cutoff;
            }
            let width = self.width.next().clamp(0.0, 2.0);
            let balance = self.balance.next().clamp(-1.0, 1.0);
            let gain = self.output_gain.next();

            let xl = in_l[i];
            let xr = in_r[i];

            let low_l = self.lp_l.process(xl);
            let low_r = self.lp_r.process(xr);
            let low_mono = 0.5 * (low_l + low_r);

            let hi_l = xl - low_l;
            let hi_r = xr - low_r;
            let hi_mid = 0.5 * (hi_l + hi_r);
            let hi_side = 0.5 * (hi_l - hi_r) * width;

            let mut l = low_mono + (hi_mid + hi_side);
            let mut r = low_mono + (hi_mid - hi_side);

            if balance > 0.0 {
                l *= 1.0 - balance;
            } else if balance < 0.0 {
                r *= 1.0 + balance;
            }

            out_l[i] = flush_denormal(l * gain);
            out_r[i] = flush_denormal(r * gain);
        }
    }
}
