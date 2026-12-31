use std::f64::consts::TAU;

use crate::BLOCK_FRAMES;
use crate::numeric_stability::denormal_guard::sanitize_slice_f64_fast;
use crate::simd_kernels::block_smoother::{BranchlessBlockSmoother, SIMD_LANE_WIDTH};
use crate::smoother::{flush_denormal, param_key_hash};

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
    mask: usize,
    max_delay_samples: f64,
    write_pos: usize,
    lp_l: f64,
    lp_r: f64,
    delay_l_samples: BranchlessBlockSmoother,
    delay_r_samples: BranchlessBlockSmoother,
    feedback: BranchlessBlockSmoother,
    damping_alpha: BranchlessBlockSmoother,
    mix: BranchlessBlockSmoother,
}

impl StereoDelay {
    pub fn new(params: StereoDelayParams, sample_rate_hz: f64) -> Self {
        let safe_sr = sample_rate_hz.max(1.0);
        let raw_max_samples = ((safe_sr * MAX_DELAY_SECONDS).ceil() as usize).max(64) + 4;
        let buf_len = raw_max_samples.next_power_of_two();
        let max_delay_samples = (raw_max_samples.saturating_sub(2)) as f64;
        let dl = ms_to_samples(params.delay_l_ms, safe_sr, max_delay_samples);
        let dr = ms_to_samples(params.delay_r_ms, safe_sr, max_delay_samples);
        let damp = damping_hz_to_alpha(params.damping_hz, safe_sr);
        Self {
            sample_rate_hz: safe_sr,
            ping_pong: params.ping_pong,
            buf_l: vec![0.0; buf_len],
            buf_r: vec![0.0; buf_len],
            mask: buf_len - 1,
            max_delay_samples,
            write_pos: 0,
            lp_l: 0.0,
            lp_r: 0.0,
            delay_l_samples: BranchlessBlockSmoother::new(dl, 15.0, safe_sr),
            delay_r_samples: BranchlessBlockSmoother::new(dr, 15.0, safe_sr),
            feedback: BranchlessBlockSmoother::new(params.feedback.clamp(0.0, 0.92), 10.0, safe_sr),
            damping_alpha: BranchlessBlockSmoother::new(damp, 10.0, safe_sr),
            mix: BranchlessBlockSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, safe_sr),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_DELAY_L_MS => {
                let s = ms_to_samples(value, self.sample_rate_hz, self.max_delay_samples);
                self.delay_l_samples.set_target(s);
                true
            }
            HASH_DELAY_R_MS => {
                let s = ms_to_samples(value, self.sample_rate_hz, self.max_delay_samples);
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
        let safe_end = end.min(BLOCK_FRAMES);
        if start >= safe_end {
            return;
        }
        let frames = safe_end - start;
        let mask = self.mask;

        if self.delay_l_samples.is_settled()
            && self.delay_r_samples.is_settled()
            && self.feedback.is_settled()
            && self.damping_alpha.is_settled()
            && self.mix.is_settled()
        {
            let dl = self.delay_l_samples.current();
            let dr = self.delay_r_samples.current();
            let fb = self.feedback.current().clamp(0.0, 0.92);
            let damp_a = self.damping_alpha.current().clamp(0.01, 1.0);
            let mix = self.mix.current().clamp(0.0, 1.0);
            let dry = 1.0 - mix;

            let int_l = dl.floor() as usize;
            let frac_l = dl - (int_l as f64);
            let int_r = dr.floor() as usize;
            let frac_r = dr - (int_r as f64);

            let mut wp = self.write_pos;
            let mut lp_l = self.lp_l;
            let mut lp_r = self.lp_r;
            let ping_pong = self.ping_pong;

            for i in start..safe_end {
                let delayed_l = read_frac_pow2(&self.buf_l, wp, int_l, frac_l, mask);
                let delayed_r = read_frac_pow2(&self.buf_r, wp, int_r, frac_r, mask);

                lp_l = flush_denormal(lp_l + (delayed_l - lp_l) * damp_a);
                lp_r = flush_denormal(lp_r + (delayed_r - lp_r) * damp_a);

                let (fb_l, fb_r) = if ping_pong {
                    (lp_r * fb, lp_l * fb)
                } else {
                    (lp_l * fb, lp_r * fb)
                };

                self.buf_l[wp] = flush_denormal(in_l[i] + fb_l);
                self.buf_r[wp] = flush_denormal(in_r[i] + fb_r);
                wp = (wp + 1) & mask;

                out_l[i] = delayed_l;
                out_r[i] = delayed_r;
            }

            self.write_pos = wp;
            self.lp_l = lp_l;
            self.lp_r = lp_r;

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

        let mut dl_buf = [0.0_f64; BLOCK_FRAMES];
        let mut dr_buf = [0.0_f64; BLOCK_FRAMES];
        let mut fb_buf = [0.0_f64; BLOCK_FRAMES];
        let mut damp_buf = [0.0_f64; BLOCK_FRAMES];
        let mut mix_buf = [0.0_f64; BLOCK_FRAMES];
        self.delay_l_samples.fill_block(&mut dl_buf[..frames]);
        self.delay_r_samples.fill_block(&mut dr_buf[..frames]);
        self.feedback.fill_block(&mut fb_buf[..frames]);
        self.damping_alpha.fill_block(&mut damp_buf[..frames]);
        self.mix.fill_block(&mut mix_buf[..frames]);

        let mut wp = self.write_pos;
        let mut lp_l = self.lp_l;
        let mut lp_r = self.lp_r;
        let ping_pong = self.ping_pong;

        for offset in 0..frames {
            let i = start + offset;
            let dl = dl_buf[offset];
            let dr = dr_buf[offset];
            let fb = fb_buf[offset].clamp(0.0, 0.92);
            let damp_a = damp_buf[offset].clamp(0.01, 1.0);

            let int_l = dl.floor() as usize;
            let frac_l = dl - (int_l as f64);
            let int_r = dr.floor() as usize;
            let frac_r = dr - (int_r as f64);

            let delayed_l = read_frac_pow2(&self.buf_l, wp, int_l, frac_l, mask);
            let delayed_r = read_frac_pow2(&self.buf_r, wp, int_r, frac_r, mask);

            lp_l = flush_denormal(lp_l + (delayed_l - lp_l) * damp_a);
            lp_r = flush_denormal(lp_r + (delayed_r - lp_r) * damp_a);

            let (fb_l, fb_r) = if ping_pong {
                (lp_r * fb, lp_l * fb)
            } else {
                (lp_l * fb, lp_r * fb)
            };

            self.buf_l[wp] = flush_denormal(in_l[i] + fb_l);
            self.buf_r[wp] = flush_denormal(in_r[i] + fb_r);
            wp = (wp + 1) & mask;

            out_l[i] = delayed_l;
            out_r[i] = delayed_r;
        }

        self.write_pos = wp;
        self.lp_l = lp_l;
        self.lp_r = lp_r;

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
fn ms_to_samples(ms: f64, sample_rate_hz: f64, max_delay_samples: f64) -> f64 {
    let clamped_ms = ms.clamp(1.0, MAX_DELAY_SECONDS * 1000.0);
    (clamped_ms * 0.001 * sample_rate_hz).clamp(1.0, max_delay_samples)
}

#[inline]
fn damping_hz_to_alpha(freq_hz: f64, sample_rate_hz: f64) -> f64 {
    let clamped = freq_hz.clamp(200.0, (sample_rate_hz * 0.45).max(200.0));
    1.0 - (-TAU * clamped / sample_rate_hz).exp()
}

#[inline]
fn read_frac_pow2(buf: &[f64], write_pos: usize, int_part: usize, frac: f64, mask: usize) -> f64 {
    let idx0 = write_pos.wrapping_sub(int_part) & mask;
    let idx1 = idx0.wrapping_sub(1) & mask;
    buf[idx0] + (buf[idx1] - buf[idx0]) * frac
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
    use std::f64::consts::PI;

    use assert_no_alloc::assert_no_alloc;

    use super::*;
    use crate::smoother::ParamSmoother;

    struct ScalarRefDelay {
        ping_pong: bool,
        buf_l: Vec<f64>,
        buf_r: Vec<f64>,
        write_pos: usize,
        lp_l: f64,
        lp_r: f64,
        dl: ParamSmoother,
        dr: ParamSmoother,
        fb: ParamSmoother,
        damp: ParamSmoother,
        mix: ParamSmoother,
    }

    impl ScalarRefDelay {
        fn new(params: StereoDelayParams, sr: f64) -> Self {
            let raw_len = ((sr * MAX_DELAY_SECONDS).ceil() as usize).max(64) + 4;
            let max_d = (raw_len - 2) as f64;
            Self {
                ping_pong: params.ping_pong,
                buf_l: vec![0.0; raw_len],
                buf_r: vec![0.0; raw_len],
                write_pos: 0,
                lp_l: 0.0,
                lp_r: 0.0,
                dl: ParamSmoother::new(ms_to_samples(params.delay_l_ms, sr, max_d), 15.0, sr),
                dr: ParamSmoother::new(ms_to_samples(params.delay_r_ms, sr, max_d), 15.0, sr),
                fb: ParamSmoother::new(params.feedback.clamp(0.0, 0.92), 10.0, sr),
                damp: ParamSmoother::new(damping_hz_to_alpha(params.damping_hz, sr), 10.0, sr),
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
            let len = self.buf_l.len();
            for i in start..end {
                let dl = self.dl.next();
                let dr = self.dr.next();
                let fb = self.fb.next().clamp(0.0, 0.92);
                let damp_a = self.damp.next().clamp(0.01, 1.0);
                let mix = self.mix.next().clamp(0.0, 1.0);
                let dry = 1.0 - mix;

                let il = dl.floor() as usize;
                let fl = dl - (il as f64);
                let ir = dr.floor() as usize;
                let fr = dr - (ir as f64);
                let idx0_l = (self.write_pos + len - (il % len)) % len;
                let idx1_l = if idx0_l == 0 { len - 1 } else { idx0_l - 1 };
                let idx0_r = (self.write_pos + len - (ir % len)) % len;
                let idx1_r = if idx0_r == 0 { len - 1 } else { idx0_r - 1 };
                let delayed_l = self.buf_l[idx0_l] + (self.buf_l[idx1_l] - self.buf_l[idx0_l]) * fl;
                let delayed_r = self.buf_r[idx0_r] + (self.buf_r[idx1_r] - self.buf_r[idx0_r]) * fr;

                self.lp_l = flush_denormal(self.lp_l + (delayed_l - self.lp_l) * damp_a);
                self.lp_r = flush_denormal(self.lp_r + (delayed_r - self.lp_r) * damp_a);
                let (fb_l, fb_r) = if self.ping_pong {
                    (self.lp_r * fb, self.lp_l * fb)
                } else {
                    (self.lp_l * fb, self.lp_r * fb)
                };
                self.buf_l[self.write_pos] = flush_denormal(in_l[i] + fb_l);
                self.buf_r[self.write_pos] = flush_denormal(in_r[i] + fb_r);
                self.write_pos += 1;
                if self.write_pos >= len {
                    self.write_pos = 0;
                }
                out_l[i] = in_l[i] * dry + delayed_l * mix;
                out_r[i] = in_r[i] * dry + delayed_r * mix;
            }
        }
    }

    #[test]
    fn stereo_delay_matches_scalar_within_1e_6() {
        let sr = 48_000.0;
        let params = StereoDelayParams {
            delay_l_ms: 8.5,
            delay_r_ms: 12.25,
            feedback: 0.48,
            ping_pong: true,
            damping_hz: 5_200.0,
            mix: 0.45,
        };
        let mut fast = StereoDelay::new(params, sr);
        let mut ref_node = ScalarRefDelay::new(params, sr);
        let max_d = fast.max_delay_samples;
        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        let mut max_diff = 0.0_f64;

        for block in 0..32 {
            if block == 6 {
                fast.set_float_param_by_hash(HASH_DELAY_L_MS, 15.0);
                ref_node.dl.set_target(ms_to_samples(15.0, sr, max_d));
                fast.set_float_param_by_hash(HASH_MIX, 0.72);
                ref_node.mix.set_target(0.72);
            }
            for i in 0..BLOCK_FRAMES {
                let t = (block * BLOCK_FRAMES + i) as f64 / sr;
                in_l[i] = (2.0 * PI * 440.0 * t).sin() * 0.6;
                in_r[i] = (2.0 * PI * 660.0 * t).cos() * 0.55;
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
        assert!(max_diff <= 1e-6, "StereoDelay 最大偏差超出阈值: {max_diff}");
    }
}
