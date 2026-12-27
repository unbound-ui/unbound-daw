use std::f64::consts::PI;

use crate::BLOCK_FRAMES;
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

const COMB_TUNINGS_44100: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_TUNINGS_44100: [usize; 4] = [556, 441, 341, 225];
const STEREO_SPREAD_44100: usize = 23;
const MAX_PRE_DELAY_MS: f64 = 120.0;
const FIXED_INPUT_GAIN: f64 = 0.015;
const ALLPASS_FEEDBACK: f64 = 0.5;

const HASH_ROOM_SIZE: u64 = param_key_hash("room_size");
const HASH_DAMPING: u64 = param_key_hash("damping");
const HASH_PRE_DELAY_MS: u64 = param_key_hash("pre_delay_ms");
const HASH_WIDTH: u64 = param_key_hash("width");
const HASH_LOW_CUT_HZ: u64 = param_key_hash("low_cut_hz");
const HASH_MIX: u64 = param_key_hash("mix");

#[derive(Debug, Clone, Copy)]
pub struct ReverbParams {
    pub room_size: f64,
    pub damping: f64,
    pub pre_delay_ms: f64,
    pub width: f64,
    pub low_cut_hz: f64,
    pub mix: f64,
}

impl Default for ReverbParams {
    fn default() -> Self {
        Self {
            room_size: 0.72,
            damping: 0.45,
            pre_delay_ms: 15.0,
            width: 0.85,
            low_cut_hz: 80.0,
            mix: 0.25,
        }
    }
}

#[derive(Debug, Clone)]
struct CombFilter {
    buffer: Vec<f64>,
    idx: usize,
    filter_store: f64,
}

impl CombFilter {
    fn new(size: usize) -> Self {
        Self {
            buffer: vec![0.0; size.max(1)],
            idx: 0,
            filter_store: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f64, feedback: f64, damp1: f64, damp2: f64) -> f64 {
        let output = self.buffer[self.idx];
        self.filter_store = flush_denormal(output * damp2 + self.filter_store * damp1);
        self.buffer[self.idx] = flush_denormal(input + self.filter_store * feedback);
        self.idx += 1;
        if self.idx >= self.buffer.len() {
            self.idx = 0;
        }
        output
    }
}

#[derive(Debug, Clone)]
struct AllpassFilter {
    buffer: Vec<f64>,
    idx: usize,
}

impl AllpassFilter {
    fn new(size: usize) -> Self {
        Self {
            buffer: vec![0.0; size.max(1)],
            idx: 0,
        }
    }

    #[inline]
    fn process(&mut self, input: f64) -> f64 {
        let buf_out = self.buffer[self.idx];
        let output = flush_denormal(-input + buf_out);
        self.buffer[self.idx] = flush_denormal(input + buf_out * ALLPASS_FEEDBACK);
        self.idx += 1;
        if self.idx >= self.buffer.len() {
            self.idx = 0;
        }
        output
    }
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHighpass {
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHighpass {
    const fn new() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, input: f64, alpha: f64) -> f64 {
        let out = flush_denormal(alpha * (self.prev_out + input - self.prev_in));
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone)]
pub struct Reverb {
    sample_rate_hz: f64,
    combs_l: Vec<CombFilter>,
    combs_r: Vec<CombFilter>,
    allpasses_l: Vec<AllpassFilter>,
    allpasses_r: Vec<AllpassFilter>,
    pre_delay_buf: Vec<f64>,
    pre_delay_write: usize,
    wet_hp_l: OnePoleHighpass,
    wet_hp_r: OnePoleHighpass,
    room_size: ParamSmoother,
    damping: ParamSmoother,
    pre_delay_samples: ParamSmoother,
    width: ParamSmoother,
    low_cut_hz: ParamSmoother,
    mix: ParamSmoother,
}

impl Reverb {
    pub fn new(params: ReverbParams, sample_rate_hz: f64) -> Self {
        let sr_scale = sample_rate_hz / 44_100.0;
        let spread = ((STEREO_SPREAD_44100 as f64) * sr_scale).round().max(1.0) as usize;

        let mut combs_l = Vec::with_capacity(COMB_TUNINGS_44100.len());
        let mut combs_r = Vec::with_capacity(COMB_TUNINGS_44100.len());
        for &t in &COMB_TUNINGS_44100 {
            let sz = ((t as f64) * sr_scale).round().max(8.0) as usize;
            combs_l.push(CombFilter::new(sz));
            combs_r.push(CombFilter::new(sz + spread));
        }

        let mut allpasses_l = Vec::with_capacity(ALLPASS_TUNINGS_44100.len());
        let mut allpasses_r = Vec::with_capacity(ALLPASS_TUNINGS_44100.len());
        for &t in &ALLPASS_TUNINGS_44100 {
            let sz = ((t as f64) * sr_scale).round().max(8.0) as usize;
            allpasses_l.push(AllpassFilter::new(sz));
            allpasses_r.push(AllpassFilter::new(sz + spread));
        }

        let max_pre_delay =
            ((sample_rate_hz * MAX_PRE_DELAY_MS * 0.001).ceil() as usize).max(16) + 4;
        let init_pre = (params.pre_delay_ms.clamp(0.0, MAX_PRE_DELAY_MS) * 0.001 * sample_rate_hz)
            .clamp(0.0, (max_pre_delay - 2) as f64);

        Self {
            sample_rate_hz,
            combs_l,
            combs_r,
            allpasses_l,
            allpasses_r,
            pre_delay_buf: vec![0.0; max_pre_delay],
            pre_delay_write: 0,
            wet_hp_l: OnePoleHighpass::new(),
            wet_hp_r: OnePoleHighpass::new(),
            room_size: ParamSmoother::new(params.room_size.clamp(0.1, 0.98), 12.0, sample_rate_hz),
            damping: ParamSmoother::new(params.damping.clamp(0.0, 1.0), 12.0, sample_rate_hz),
            pre_delay_samples: ParamSmoother::new(init_pre, 12.0, sample_rate_hz),
            width: ParamSmoother::new(params.width.clamp(0.0, 1.0), 10.0, sample_rate_hz),
            low_cut_hz: ParamSmoother::new(
                params.low_cut_hz.clamp(20.0, 500.0),
                12.0,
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
            HASH_ROOM_SIZE => {
                self.room_size.set_target(value.clamp(0.1, 0.98));
                true
            }
            HASH_DAMPING => {
                self.damping.set_target(value.clamp(0.0, 1.0));
                true
            }
            HASH_PRE_DELAY_MS => {
                let max_d = (self.pre_delay_buf.len().saturating_sub(2)) as f64;
                let samples = (value.clamp(0.0, MAX_PRE_DELAY_MS) * 0.001 * self.sample_rate_hz)
                    .clamp(0.0, max_d);
                self.pre_delay_samples.set_target(samples);
                true
            }
            HASH_WIDTH => {
                self.width.set_target(value.clamp(0.0, 1.0));
                true
            }
            HASH_LOW_CUT_HZ => {
                self.low_cut_hz.set_target(value.clamp(20.0, 500.0));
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
        let pre_len = self.pre_delay_buf.len();
        for i in start..end {
            let room = self.room_size.next().clamp(0.1, 0.98);
            let feedback = (0.70 + room * 0.28).min(0.975);
            let damp1 = self.damping.next().clamp(0.0, 1.0) * 0.45;
            let damp2 = 1.0 - damp1;
            let pre_d = self.pre_delay_samples.next();
            let width = self.width.next().clamp(0.0, 1.0);
            let low_cut = self.low_cut_hz.next().clamp(20.0, 500.0);
            let hp_alpha = 1.0 / (1.0 + 2.0 * PI * low_cut / self.sample_rate_hz);
            let mix = self.mix.next().clamp(0.0, 1.0);
            let dry = 1.0 - mix;

            let xl = in_l[i];
            let xr = in_r[i];
            let mono_in = (xl + xr) * FIXED_INPUT_GAIN;
            self.pre_delay_buf[self.pre_delay_write] = flush_denormal(mono_in);

            let int_d = pre_d.floor() as usize;
            let frac_d = pre_d - (int_d as f64);
            let r0 = (self.pre_delay_write + pre_len - (int_d % pre_len)) % pre_len;
            let r1 = if r0 == 0 { pre_len - 1 } else { r0 - 1 };
            let delayed_in =
                self.pre_delay_buf[r0] + (self.pre_delay_buf[r1] - self.pre_delay_buf[r0]) * frac_d;

            self.pre_delay_write += 1;
            if self.pre_delay_write >= pre_len {
                self.pre_delay_write = 0;
            }

            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            for c in &mut self.combs_l {
                acc_l += c.process(delayed_in, feedback, damp1, damp2);
            }
            for c in &mut self.combs_r {
                acc_r += c.process(delayed_in, feedback, damp1, damp2);
            }
            for ap in &mut self.allpasses_l {
                acc_l = ap.process(acc_l);
            }
            for ap in &mut self.allpasses_r {
                acc_r = ap.process(acc_r);
            }

            let wet1 = 0.5 * (1.0 + width);
            let wet2 = 0.5 * (1.0 - width);
            let wet_l = self
                .wet_hp_l
                .process((acc_l * wet1 + acc_r * wet2) * 2.5, hp_alpha);
            let wet_r = self
                .wet_hp_r
                .process((acc_r * wet1 + acc_l * wet2) * 2.5, hp_alpha);

            out_l[i] = xl * dry + wet_l * mix;
            out_r[i] = xr * dry + wet_r * mix;
        }
    }
}
