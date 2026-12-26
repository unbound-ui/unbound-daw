use std::f64::consts::PI;

use crate::BLOCK_FRAMES;
use crate::nodes::db_to_linear;
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

const HASH_LOW_FREQ_HZ: u64 = param_key_hash("low_freq_hz");
const HASH_LOW_GAIN_DB: u64 = param_key_hash("low_gain_db");
const HASH_MID_FREQ_HZ: u64 = param_key_hash("mid_freq_hz");
const HASH_MID_GAIN_DB: u64 = param_key_hash("mid_gain_db");
const HASH_MID_Q: u64 = param_key_hash("mid_q");
const HASH_HIGH_FREQ_HZ: u64 = param_key_hash("high_freq_hz");
const HASH_HIGH_GAIN_DB: u64 = param_key_hash("high_gain_db");
const HASH_OUTPUT_GAIN_DB: u64 = param_key_hash("output_gain_db");
const HASH_MIX: u64 = param_key_hash("mix");

#[derive(Debug, Clone, Copy)]
pub struct ParametricEqParams {
    pub low_freq_hz: f64,
    pub low_gain_db: f64,
    pub mid_freq_hz: f64,
    pub mid_gain_db: f64,
    pub mid_q: f64,
    pub high_freq_hz: f64,
    pub high_gain_db: f64,
    pub output_gain_db: f64,
    pub mix: f64,
}

impl Default for ParametricEqParams {
    fn default() -> Self {
        Self {
            low_freq_hz: 100.0,
            low_gain_db: 0.0,
            mid_freq_hz: 1_000.0,
            mid_gain_db: 0.0,
            mid_q: 1.0,
            high_freq_hz: 8_000.0,
            high_gain_db: 0.0,
            output_gain_db: 0.0,
            mix: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn normalized(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        let inv = 1.0 / a0;
        Self {
            b0: b0 * inv,
            b1: b1 * inv,
            b2: b2 * inv,
            a1: a1 * inv,
            a2: a2 * inv,
        }
    }

    fn low_shelf(freq_hz: f64, gain_db: f64, sr: f64) -> Self {
        let f = freq_hz.clamp(20.0, sr * 0.45);
        let a = 10.0_f64.powf(gain_db.clamp(-18.0, 18.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / std::f64::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    fn peak(freq_hz: f64, gain_db: f64, q: f64, sr: f64) -> Self {
        let f = freq_hz.clamp(20.0, sr * 0.45);
        let a = 10.0_f64.powf(gain_db.clamp(-18.0, 18.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.clamp(0.3, 12.0));

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    fn high_shelf(freq_hz: f64, gain_db: f64, sr: f64) -> Self {
        let f = freq_hz.clamp(20.0, sr * 0.45);
        let a = 10.0_f64.powf(gain_db.clamp(-18.0, 18.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / std::f64::consts::SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    #[inline]
    fn process(&mut self, input: f64, c: BiquadCoeffs) -> f64 {
        let out = c.b0 * input + self.z1;
        self.z1 = flush_denormal(c.b1 * input - c.a1 * out + self.z2);
        self.z2 = flush_denormal(c.b2 * input - c.a2 * out);
        out
    }
}

#[derive(Debug, Clone)]
pub struct ParametricEq {
    sample_rate_hz: f64,
    low_freq: ParamSmoother,
    low_gain: ParamSmoother,
    mid_freq: ParamSmoother,
    mid_gain: ParamSmoother,
    mid_q: ParamSmoother,
    high_freq: ParamSmoother,
    high_gain: ParamSmoother,
    output_gain: ParamSmoother,
    mix: ParamSmoother,
    low_l: BiquadState,
    low_r: BiquadState,
    mid_l: BiquadState,
    mid_r: BiquadState,
    high_l: BiquadState,
    high_r: BiquadState,
}

impl ParametricEq {
    pub fn new(params: ParametricEqParams, sample_rate_hz: f64) -> Self {
        let max_freq = sample_rate_hz * 0.45;
        Self {
            sample_rate_hz,
            low_freq: ParamSmoother::new(
                params.low_freq_hz.clamp(20.0, max_freq),
                10.0,
                sample_rate_hz,
            ),
            low_gain: ParamSmoother::new(
                params.low_gain_db.clamp(-18.0, 18.0),
                10.0,
                sample_rate_hz,
            ),
            mid_freq: ParamSmoother::new(
                params.mid_freq_hz.clamp(20.0, max_freq),
                10.0,
                sample_rate_hz,
            ),
            mid_gain: ParamSmoother::new(
                params.mid_gain_db.clamp(-18.0, 18.0),
                10.0,
                sample_rate_hz,
            ),
            mid_q: ParamSmoother::new(params.mid_q.clamp(0.3, 12.0), 10.0, sample_rate_hz),
            high_freq: ParamSmoother::new(
                params.high_freq_hz.clamp(20.0, max_freq),
                10.0,
                sample_rate_hz,
            ),
            high_gain: ParamSmoother::new(
                params.high_gain_db.clamp(-18.0, 18.0),
                10.0,
                sample_rate_hz,
            ),
            output_gain: ParamSmoother::new(
                db_to_linear(params.output_gain_db.clamp(-24.0, 24.0)),
                8.0,
                sample_rate_hz,
            ),
            mix: ParamSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, sample_rate_hz),
            low_l: BiquadState::new(),
            low_r: BiquadState::new(),
            mid_l: BiquadState::new(),
            mid_r: BiquadState::new(),
            high_l: BiquadState::new(),
            high_r: BiquadState::new(),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        let max_freq = self.sample_rate_hz * 0.45;
        match param_hash {
            HASH_LOW_FREQ_HZ => {
                self.low_freq.set_target(value.clamp(20.0, max_freq));
                true
            }
            HASH_LOW_GAIN_DB => {
                self.low_gain.set_target(value.clamp(-18.0, 18.0));
                true
            }
            HASH_MID_FREQ_HZ => {
                self.mid_freq.set_target(value.clamp(20.0, max_freq));
                true
            }
            HASH_MID_GAIN_DB => {
                self.mid_gain.set_target(value.clamp(-18.0, 18.0));
                true
            }
            HASH_MID_Q => {
                self.mid_q.set_target(value.clamp(0.3, 12.0));
                true
            }
            HASH_HIGH_FREQ_HZ => {
                self.high_freq.set_target(value.clamp(20.0, max_freq));
                true
            }
            HASH_HIGH_GAIN_DB => {
                self.high_gain.set_target(value.clamp(-18.0, 18.0));
                true
            }
            HASH_OUTPUT_GAIN_DB => {
                self.output_gain
                    .set_target(db_to_linear(value.clamp(-24.0, 24.0)));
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
        let sr = self.sample_rate_hz;
        let all_settled = self.low_freq.is_settled()
            && self.low_gain.is_settled()
            && self.mid_freq.is_settled()
            && self.mid_gain.is_settled()
            && self.mid_q.is_settled()
            && self.high_freq.is_settled()
            && self.high_gain.is_settled();

        if all_settled {
            let c_low =
                BiquadCoeffs::low_shelf(self.low_freq.current(), self.low_gain.current(), sr);
            let c_mid = BiquadCoeffs::peak(
                self.mid_freq.current(),
                self.mid_gain.current(),
                self.mid_q.current(),
                sr,
            );
            let c_high =
                BiquadCoeffs::high_shelf(self.high_freq.current(), self.high_gain.current(), sr);

            for i in start..end {
                let gain = self.output_gain.next();
                let mix = self.mix.next();
                let dry = 1.0 - mix;

                let wl = self.high_l.process(
                    self.mid_l
                        .process(self.low_l.process(in_l[i], c_low), c_mid),
                    c_high,
                ) * gain;
                let wr = self.high_r.process(
                    self.mid_r
                        .process(self.low_r.process(in_r[i], c_low), c_mid),
                    c_high,
                ) * gain;

                out_l[i] = in_l[i] * dry + wl * mix;
                out_r[i] = in_r[i] * dry + wr * mix;
            }
            return;
        }

        for i in start..end {
            let c_low = BiquadCoeffs::low_shelf(self.low_freq.next(), self.low_gain.next(), sr);
            let c_mid = BiquadCoeffs::peak(
                self.mid_freq.next(),
                self.mid_gain.next(),
                self.mid_q.next(),
                sr,
            );
            let c_high = BiquadCoeffs::high_shelf(self.high_freq.next(), self.high_gain.next(), sr);
            let gain = self.output_gain.next();
            let mix = self.mix.next();
            let dry = 1.0 - mix;

            let wl = self.high_l.process(
                self.mid_l
                    .process(self.low_l.process(in_l[i], c_low), c_mid),
                c_high,
            ) * gain;
            let wr = self.high_r.process(
                self.mid_r
                    .process(self.low_r.process(in_r[i], c_low), c_mid),
                c_high,
            ) * gain;

            out_l[i] = in_l[i] * dry + wl * mix;
            out_r[i] = in_r[i] * dry + wr * mix;
        }
    }
}
