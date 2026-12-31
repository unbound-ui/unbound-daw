use std::array;
use std::f64::consts::PI;

use crate::BLOCK_FRAMES;
use crate::numeric_stability::denormal_guard::sanitize_slice_f64_fast;
use crate::simd_kernels::block_smoother::{BranchlessBlockSmoother, SIMD_LANE_WIDTH};
use crate::smoother::{flush_denormal, param_key_hash};

const COMB_COUNT: usize = 8;
const ALLPASS_COUNT: usize = 4;
const COMB_TUNINGS_44100: [usize; COMB_COUNT] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASS_TUNINGS_44100: [usize; ALLPASS_COUNT] = [556, 441, 341, 225];
const STEREO_SPREAD_44100: usize = 23;
const MAX_PRE_DELAY_MS: f64 = 120.0;
const FIXED_INPUT_GAIN: f64 = 0.015;
const ALLPASS_FEEDBACK: f64 = 0.5;
const CONTROL_INTERVAL: usize = SIMD_LANE_WIDTH;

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
    two_pi_inv_sr: f64,
    combs_l: [CombFilter; COMB_COUNT],
    combs_r: [CombFilter; COMB_COUNT],
    allpasses_l: [AllpassFilter; ALLPASS_COUNT],
    allpasses_r: [AllpassFilter; ALLPASS_COUNT],
    pre_delay_buf: Vec<f64>,
    pre_delay_mask: usize,
    max_pre_delay_samples: f64,
    pre_delay_write: usize,
    wet_hp_l: OnePoleHighpass,
    wet_hp_r: OnePoleHighpass,
    room_size: BranchlessBlockSmoother,
    damping: BranchlessBlockSmoother,
    pre_delay_samples: BranchlessBlockSmoother,
    width: BranchlessBlockSmoother,
    low_cut_hz: BranchlessBlockSmoother,
    mix: BranchlessBlockSmoother,
}

impl Reverb {
    pub fn new(params: ReverbParams, sample_rate_hz: f64) -> Self {
        let safe_sr = sample_rate_hz.max(1.0);
        let sr_scale = safe_sr / 44_100.0;
        let spread = ((STEREO_SPREAD_44100 as f64) * sr_scale).round().max(1.0) as usize;

        let combs_l = array::from_fn(|i| {
            let sz = ((COMB_TUNINGS_44100[i] as f64) * sr_scale).round().max(8.0) as usize;
            CombFilter::new(sz)
        });
        let combs_r = array::from_fn(|i| {
            let sz = ((COMB_TUNINGS_44100[i] as f64) * sr_scale).round().max(8.0) as usize;
            CombFilter::new(sz + spread)
        });
        let allpasses_l = array::from_fn(|i| {
            let sz = ((ALLPASS_TUNINGS_44100[i] as f64) * sr_scale)
                .round()
                .max(8.0) as usize;
            AllpassFilter::new(sz)
        });
        let allpasses_r = array::from_fn(|i| {
            let sz = ((ALLPASS_TUNINGS_44100[i] as f64) * sr_scale)
                .round()
                .max(8.0) as usize;
            AllpassFilter::new(sz + spread)
        });

        let raw_max_pre_delay = ((safe_sr * MAX_PRE_DELAY_MS * 0.001).ceil() as usize).max(16) + 4;
        let pre_delay_len = raw_max_pre_delay.next_power_of_two();
        let max_pre_delay_samples = (raw_max_pre_delay.saturating_sub(2)) as f64;
        let init_pre = (params.pre_delay_ms.clamp(0.0, MAX_PRE_DELAY_MS) * 0.001 * safe_sr)
            .clamp(0.0, max_pre_delay_samples);

        Self {
            sample_rate_hz: safe_sr,
            two_pi_inv_sr: (2.0 * PI) / safe_sr,
            combs_l,
            combs_r,
            allpasses_l,
            allpasses_r,
            pre_delay_buf: vec![0.0; pre_delay_len],
            pre_delay_mask: pre_delay_len - 1,
            max_pre_delay_samples,
            pre_delay_write: 0,
            wet_hp_l: OnePoleHighpass::new(),
            wet_hp_r: OnePoleHighpass::new(),
            room_size: BranchlessBlockSmoother::new(
                params.room_size.clamp(0.1, 0.98),
                12.0,
                safe_sr,
            ),
            damping: BranchlessBlockSmoother::new(params.damping.clamp(0.0, 1.0), 12.0, safe_sr),
            pre_delay_samples: BranchlessBlockSmoother::new(init_pre, 12.0, safe_sr),
            width: BranchlessBlockSmoother::new(params.width.clamp(0.0, 1.0), 10.0, safe_sr),
            low_cut_hz: BranchlessBlockSmoother::new(
                params.low_cut_hz.clamp(20.0, 500.0),
                12.0,
                safe_sr,
            ),
            mix: BranchlessBlockSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, safe_sr),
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
                let samples = (value.clamp(0.0, MAX_PRE_DELAY_MS) * 0.001 * self.sample_rate_hz)
                    .clamp(0.0, self.max_pre_delay_samples);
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
        let safe_end = end.min(BLOCK_FRAMES);
        if start >= safe_end {
            return;
        }
        let frames = safe_end - start;
        let pre_mask = self.pre_delay_mask;

        let mut mono_buf = [0.0_f64; BLOCK_FRAMES];
        fill_mono_input(
            &in_l[start..safe_end],
            &in_r[start..safe_end],
            &mut mono_buf[..frames],
        );

        if self.room_size.is_settled()
            && self.damping.is_settled()
            && self.pre_delay_samples.is_settled()
            && self.width.is_settled()
            && self.low_cut_hz.is_settled()
            && self.mix.is_settled()
        {
            let room = self.room_size.current().clamp(0.1, 0.98);
            let feedback = (0.70 + room * 0.28).min(0.975);
            let damp1 = self.damping.current().clamp(0.0, 1.0) * 0.45;
            let damp2 = 1.0 - damp1;
            let pre_d = self.pre_delay_samples.current();
            let int_d = pre_d.floor() as usize;
            let frac_d = pre_d - (int_d as f64);
            let width = self.width.current().clamp(0.0, 1.0);
            let wet1 = 0.5 * (1.0 + width);
            let wet2 = 0.5 * (1.0 - width);
            let low_cut = self.low_cut_hz.current().clamp(20.0, 500.0);
            let hp_alpha = 1.0 / (1.0 + low_cut * self.two_pi_inv_sr);
            let mix = self.mix.current().clamp(0.0, 1.0);
            let dry = 1.0 - mix;

            let mut wp = self.pre_delay_write;
            for (offset, &mono_in) in mono_buf.iter().enumerate().take(frames) {
                let i = start + offset;
                self.pre_delay_buf[wp] = flush_denormal(mono_in);

                let r0 = wp.wrapping_sub(int_d) & pre_mask;
                let r1 = r0.wrapping_sub(1) & pre_mask;
                let delayed_in = self.pre_delay_buf[r0]
                    + (self.pre_delay_buf[r1] - self.pre_delay_buf[r0]) * frac_d;
                wp = (wp + 1) & pre_mask;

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

                out_l[i] = self
                    .wet_hp_l
                    .process((acc_l * wet1 + acc_r * wet2) * 2.5, hp_alpha);
                out_r[i] = self
                    .wet_hp_r
                    .process((acc_r * wet1 + acc_l * wet2) * 2.5, hp_alpha);
            }
            self.pre_delay_write = wp;

            mix_dry_wet_const(
                &in_l[start..safe_end],
                &mut out_l[start..safe_end],
                dry,
                mix,
            );
            mix_dry_wet_const(
                &in_r[start..safe_end],
                &mut out_r[start..safe_end],
                dry,
                mix,
            );
            sanitize_slice_f64_fast(&mut out_l[start..safe_end]);
            sanitize_slice_f64_fast(&mut out_r[start..safe_end]);
            return;
        }

        let mut room_buf = [0.0_f64; BLOCK_FRAMES];
        let mut damp_buf = [0.0_f64; BLOCK_FRAMES];
        let mut pre_buf = [0.0_f64; BLOCK_FRAMES];
        let mut width_buf = [0.0_f64; BLOCK_FRAMES];
        let mut low_cut_buf = [0.0_f64; BLOCK_FRAMES];
        let mut mix_buf = [0.0_f64; BLOCK_FRAMES];
        self.room_size.fill_block(&mut room_buf[..frames]);
        self.damping.fill_block(&mut damp_buf[..frames]);
        self.pre_delay_samples.fill_block(&mut pre_buf[..frames]);
        self.width.fill_block(&mut width_buf[..frames]);
        self.low_cut_hz.fill_block(&mut low_cut_buf[..frames]);
        self.mix.fill_block(&mut mix_buf[..frames]);

        let mut wp = self.pre_delay_write;
        let mut offset = 0;
        let mut hp_alpha = 1.0 / (1.0 + low_cut_buf[0].clamp(20.0, 500.0) * self.two_pi_inv_sr);
        while offset < frames {
            let chunk_len = (frames - offset).min(CONTROL_INTERVAL);
            let hp_step = if chunk_len > 1 {
                let end_lc = low_cut_buf[offset + chunk_len - 1].clamp(20.0, 500.0);
                let end_alpha = 1.0 / (1.0 + end_lc * self.two_pi_inv_sr);
                (end_alpha - hp_alpha) / ((chunk_len - 1) as f64)
            } else {
                0.0
            };

            let mut cur_alpha = hp_alpha;
            for lane in 0..chunk_len {
                let idx = offset + lane;
                let i = start + idx;
                let room = room_buf[idx].clamp(0.1, 0.98);
                let feedback = (0.70 + room * 0.28).min(0.975);
                let damp1 = damp_buf[idx].clamp(0.0, 1.0) * 0.45;
                let damp2 = 1.0 - damp1;
                let pre_d = pre_buf[idx];
                let width = width_buf[idx].clamp(0.0, 1.0);
                let wet1 = 0.5 * (1.0 + width);
                let wet2 = 0.5 * (1.0 - width);

                self.pre_delay_buf[wp] = flush_denormal(mono_buf[idx]);

                let int_d = pre_d.floor() as usize;
                let frac_d = pre_d - (int_d as f64);
                let r0 = wp.wrapping_sub(int_d) & pre_mask;
                let r1 = r0.wrapping_sub(1) & pre_mask;
                let delayed_in = self.pre_delay_buf[r0]
                    + (self.pre_delay_buf[r1] - self.pre_delay_buf[r0]) * frac_d;
                wp = (wp + 1) & pre_mask;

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

                out_l[i] = self
                    .wet_hp_l
                    .process((acc_l * wet1 + acc_r * wet2) * 2.5, cur_alpha);
                out_r[i] = self
                    .wet_hp_r
                    .process((acc_r * wet1 + acc_l * wet2) * 2.5, cur_alpha);
                cur_alpha += hp_step;
            }

            offset += chunk_len;
            if offset < frames {
                hp_alpha =
                    1.0 / (1.0 + low_cut_buf[offset].clamp(20.0, 500.0) * self.two_pi_inv_sr);
            }
        }
        self.pre_delay_write = wp;

        mix_dry_wet_buf(
            &in_l[start..safe_end],
            &mut out_l[start..safe_end],
            &mix_buf[..frames],
        );
        mix_dry_wet_buf(
            &in_r[start..safe_end],
            &mut out_r[start..safe_end],
            &mix_buf[..frames],
        );
        sanitize_slice_f64_fast(&mut out_l[start..safe_end]);
        sanitize_slice_f64_fast(&mut out_r[start..safe_end]);
    }
}

#[inline]
fn fill_mono_input(in_l: &[f64], in_r: &[f64], out: &mut [f64]) {
    let (l_chunks, l_rem) = in_l.as_chunks::<SIMD_LANE_WIDTH>();
    let (r_chunks, r_rem) = in_r.as_chunks::<SIMD_LANE_WIDTH>();
    let (o_chunks, o_rem) = out.as_chunks_mut::<SIMD_LANE_WIDTH>();
    for ((lc, rc), oc) in l_chunks
        .iter()
        .zip(r_chunks.iter())
        .zip(o_chunks.iter_mut())
    {
        for lane in 0..SIMD_LANE_WIDTH {
            oc[lane] = (lc[lane] + rc[lane]) * FIXED_INPUT_GAIN;
        }
    }
    for ((&xl, &xr), y) in l_rem.iter().zip(r_rem.iter()).zip(o_rem.iter_mut()) {
        *y = (xl + xr) * FIXED_INPUT_GAIN;
    }
}

#[inline]
fn mix_dry_wet_const(input: &[f64], out: &mut [f64], dry: f64, mix: f64) {
    let (in_chunks, in_rem) = input.as_chunks::<SIMD_LANE_WIDTH>();
    let (out_chunks, out_rem) = out.as_chunks_mut::<SIMD_LANE_WIDTH>();
    for (ic, oc) in in_chunks.iter().zip(out_chunks.iter_mut()) {
        for lane in 0..SIMD_LANE_WIDTH {
            oc[lane] = ic[lane] * dry + oc[lane] * mix;
        }
    }
    for (&x, y) in in_rem.iter().zip(out_rem.iter_mut()) {
        *y = x * dry + *y * mix;
    }
}

#[inline]
fn mix_dry_wet_buf(input: &[f64], out: &mut [f64], mix_buf: &[f64]) {
    let (in_chunks, in_rem) = input.as_chunks::<SIMD_LANE_WIDTH>();
    let (out_chunks, out_rem) = out.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (mix_chunks, mix_rem) = mix_buf.as_chunks::<SIMD_LANE_WIDTH>();
    for ((ic, oc), mc) in in_chunks
        .iter()
        .zip(out_chunks.iter_mut())
        .zip(mix_chunks.iter())
    {
        for lane in 0..SIMD_LANE_WIDTH {
            let m = mc[lane].clamp(0.0, 1.0);
            oc[lane] = ic[lane] * (1.0 - m) + oc[lane] * m;
        }
    }
    for ((&x, y), &raw_m) in in_rem.iter().zip(out_rem.iter_mut()).zip(mix_rem.iter()) {
        let m = raw_m.clamp(0.0, 1.0);
        *y = x * (1.0 - m) + *y * m;
    }
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use super::*;
    use crate::smoother::ParamSmoother;

    struct ScalarRefReverb {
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

    impl ScalarRefReverb {
        fn new(params: ReverbParams, sr: f64) -> Self {
            let sr_scale = sr / 44_100.0;
            let spread = ((STEREO_SPREAD_44100 as f64) * sr_scale).round().max(1.0) as usize;
            let mut combs_l = Vec::with_capacity(COMB_COUNT);
            let mut combs_r = Vec::with_capacity(COMB_COUNT);
            for &t in &COMB_TUNINGS_44100 {
                let sz = ((t as f64) * sr_scale).round().max(8.0) as usize;
                combs_l.push(CombFilter::new(sz));
                combs_r.push(CombFilter::new(sz + spread));
            }
            let mut allpasses_l = Vec::with_capacity(ALLPASS_COUNT);
            let mut allpasses_r = Vec::with_capacity(ALLPASS_COUNT);
            for &t in &ALLPASS_TUNINGS_44100 {
                let sz = ((t as f64) * sr_scale).round().max(8.0) as usize;
                allpasses_l.push(AllpassFilter::new(sz));
                allpasses_r.push(AllpassFilter::new(sz + spread));
            }
            let max_pre = ((sr * MAX_PRE_DELAY_MS * 0.001).ceil() as usize).max(16) + 4;
            let init_pre = (params.pre_delay_ms.clamp(0.0, MAX_PRE_DELAY_MS) * 0.001 * sr)
                .clamp(0.0, (max_pre - 2) as f64);
            Self {
                sample_rate_hz: sr,
                combs_l,
                combs_r,
                allpasses_l,
                allpasses_r,
                pre_delay_buf: vec![0.0; max_pre],
                pre_delay_write: 0,
                wet_hp_l: OnePoleHighpass::new(),
                wet_hp_r: OnePoleHighpass::new(),
                room_size: ParamSmoother::new(params.room_size.clamp(0.1, 0.98), 12.0, sr),
                damping: ParamSmoother::new(params.damping.clamp(0.0, 1.0), 12.0, sr),
                pre_delay_samples: ParamSmoother::new(init_pre, 12.0, sr),
                width: ParamSmoother::new(params.width.clamp(0.0, 1.0), 10.0, sr),
                low_cut_hz: ParamSmoother::new(params.low_cut_hz.clamp(20.0, 500.0), 12.0, sr),
                mix: ParamSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, sr),
            }
        }

        fn process_range(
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
                let delayed_in = self.pre_delay_buf[r0]
                    + (self.pre_delay_buf[r1] - self.pre_delay_buf[r0]) * frac_d;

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

    #[test]
    fn reverb_settled_and_sweep_match_scalar_within_1e_6() {
        let sr = 48_000.0;
        let params = ReverbParams::default();
        let mut fast = Reverb::new(params, sr);
        let mut ref_node = ScalarRefReverb::new(params, sr);
        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        let mut max_diff = 0.0_f64;

        for block in 0..40 {
            if block == 5 {
                fast.set_float_param_by_hash(HASH_ROOM_SIZE, 0.88);
                ref_node.room_size.set_target(0.88);
                fast.set_float_param_by_hash(HASH_LOW_CUT_HZ, 220.0);
                ref_node.low_cut_hz.set_target(220.0);
                fast.set_float_param_by_hash(HASH_MIX, 0.55);
                ref_node.mix.set_target(0.55);
            }
            for i in 0..BLOCK_FRAMES {
                let t = (block * BLOCK_FRAMES + i) as f64 / sr;
                in_l[i] = (2.0 * PI * 320.0 * t).sin() * 0.5;
                in_r[i] = (2.0 * PI * 510.0 * t).cos() * 0.4;
            }
            let mut fast_l = [0.0_f64; BLOCK_FRAMES];
            let mut fast_r = [0.0_f64; BLOCK_FRAMES];
            let mut ref_l = [0.0_f64; BLOCK_FRAMES];
            let mut ref_r = [0.0_f64; BLOCK_FRAMES];

            assert_no_alloc(|| {
                fast.process_range(&in_l, &in_r, &mut fast_l, &mut fast_r, 0, BLOCK_FRAMES);
            });
            ref_node.process_range(&in_l, &in_r, &mut ref_l, &mut ref_r, 0, BLOCK_FRAMES);

            for i in 0..BLOCK_FRAMES {
                max_diff = max_diff
                    .max((fast_l[i] - ref_l[i]).abs())
                    .max((fast_r[i] - ref_r[i]).abs());
            }
        }
        assert!(max_diff <= 1e-6, "Reverb 最大偏差超出阈值: {max_diff}");
    }
}
