use std::f64::consts::PI;

use crate::BLOCK_FRAMES;
use crate::numeric_stability::denormal_guard::sanitize_slice_f64_fast;
use crate::simd_kernels::block_smoother::{BranchlessBlockSmoother, SIMD_LANE_WIDTH};
use crate::smoother::{flush_denormal, param_key_hash};

const HASH_CUTOFF_HZ: u64 = param_key_hash("cutoff_hz");
const HASH_Q: u64 = param_key_hash("q");
const HASH_MIX: u64 = param_key_hash("mix");
const CONTROL_INTERVAL: usize = SIMD_LANE_WIDTH;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SvfMode {
    Lowpass,
    Highpass,
    Bandpass,
    Notch,
}

#[derive(Debug, Clone, Copy)]
pub struct SvfParams {
    pub mode: SvfMode,
    pub cutoff_hz: f64,
    pub q: f64,
    pub mix: f64,
}

impl Default for SvfParams {
    fn default() -> Self {
        Self {
            mode: SvfMode::Lowpass,
            cutoff_hz: 4_000.0,
            q: 0.707,
            mix: 1.0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct SvfChannelState {
    ic1eq: f64,
    ic2eq: f64,
}

impl SvfChannelState {
    const fn new() -> Self {
        Self {
            ic1eq: 0.0,
            ic2eq: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, v0: f64, k: f64, a1: f64, a2: f64, a3: f64, mode: SvfMode) -> f64 {
        let v3 = v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        match mode {
            SvfMode::Lowpass => v2,
            SvfMode::Bandpass => v1,
            SvfMode::Highpass => v0 - k * v1 - v2,
            SvfMode::Notch => v0 - k * v1,
        }
    }
}

#[inline]
fn compute_svf_coeffs(cutoff_hz: f64, q: f64, pi_inv_sr: f64) -> (f64, f64, f64, f64) {
    let g = (cutoff_hz * pi_inv_sr).tan();
    let k = 1.0 / q;
    let a1 = 1.0 / (1.0 + g * (g + k));
    let a2 = g * a1;
    let a3 = g * a2;
    (k, a1, a2, a3)
}

#[derive(Debug, Clone)]
pub struct SvfFilter {
    params: SvfParams,
    sample_rate_hz: f64,
    pi_inv_sr: f64,
    max_cutoff: f64,
    cutoff_smoother: BranchlessBlockSmoother,
    q_smoother: BranchlessBlockSmoother,
    mix_smoother: BranchlessBlockSmoother,
    left: SvfChannelState,
    right: SvfChannelState,
}

impl SvfFilter {
    pub fn new(params: SvfParams, sample_rate_hz: f64) -> Self {
        let safe_sr = sample_rate_hz.max(1.0);
        let max_cutoff = safe_sr * 0.45;
        Self {
            params,
            sample_rate_hz: safe_sr,
            pi_inv_sr: PI / safe_sr,
            max_cutoff,
            cutoff_smoother: BranchlessBlockSmoother::new(
                params.cutoff_hz.clamp(20.0, max_cutoff),
                10.0,
                safe_sr,
            ),
            q_smoother: BranchlessBlockSmoother::new(params.q.clamp(0.1, 18.0), 10.0, safe_sr),
            mix_smoother: BranchlessBlockSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, safe_sr),
            left: SvfChannelState::new(),
            right: SvfChannelState::new(),
        }
    }

    pub fn set_cutoff_and_q(&mut self, cutoff_hz: f64, q: f64) {
        let c = cutoff_hz.clamp(20.0, self.max_cutoff);
        let clamped_q = q.clamp(0.1, 18.0);
        self.params.cutoff_hz = c;
        self.params.q = clamped_q;
        self.cutoff_smoother.set_target(c);
        self.q_smoother.set_target(clamped_q);
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_CUTOFF_HZ => {
                let c = value.clamp(20.0, self.max_cutoff);
                self.params.cutoff_hz = c;
                self.cutoff_smoother.set_target(c);
                true
            }
            HASH_Q => {
                let q = value.clamp(0.1, 18.0);
                self.params.q = q;
                self.q_smoother.set_target(q);
                true
            }
            HASH_MIX => {
                let m = value.clamp(0.0, 1.0);
                self.params.mix = m;
                self.mix_smoother.set_target(m);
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
        let mode = self.params.mode;
        let max_cutoff = self.max_cutoff;
        let _ = self.sample_rate_hz;

        if self.cutoff_smoother.is_settled()
            && self.q_smoother.is_settled()
            && self.mix_smoother.is_settled()
        {
            let clamped_cutoff = self.cutoff_smoother.current().clamp(20.0, max_cutoff);
            let clamped_q = self.q_smoother.current().clamp(0.1, 18.0);
            let mix = self.mix_smoother.current().clamp(0.0, 1.0);
            let dry = 1.0 - mix;

            let (k, a1, a2, a3) = compute_svf_coeffs(clamped_cutoff, clamped_q, self.pi_inv_sr);

            for i in start..safe_end {
                out_l[i] = self.left.process(in_l[i], k, a1, a2, a3, mode);
                out_r[i] = self.right.process(in_r[i], k, a1, a2, a3, mode);
            }

            if mix < 1.0 {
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
            }
            sanitize_slice_f64_fast(&mut out_l[start..safe_end]);
            sanitize_slice_f64_fast(&mut out_r[start..safe_end]);
            return;
        }

        let mut cutoff_buf = [0.0_f64; BLOCK_FRAMES];
        let mut q_buf = [0.0_f64; BLOCK_FRAMES];
        let mut mix_buf = [0.0_f64; BLOCK_FRAMES];
        self.cutoff_smoother.fill_block(&mut cutoff_buf[..frames]);
        self.q_smoother.fill_block(&mut q_buf[..frames]);
        self.mix_smoother.fill_block(&mut mix_buf[..frames]);

        let mut offset = 0;
        let mut x0 = cutoff_buf[0].clamp(20.0, max_cutoff) * self.pi_inv_sr;
        let mut g0 = x0.tan();
        let mut k = 1.0 / q_buf[0].clamp(0.1, 18.0);
        let mut a1 = 1.0 / (1.0 + g0 * (g0 + k));
        let mut a2 = g0 * a1;
        let mut a3 = g0 * a2;
        while offset < frames {
            let chunk_len = (frames - offset).min(CONTROL_INTERVAL);
            let g0_sq_p1 = 1.0 + g0 * g0;
            let tan_d1 = g0_sq_p1;
            let tan_d2_half = g0 * g0_sq_p1;

            let (mut ck, mut ca1, mut ca2, mut ca3) = (k, a1, a2, a3);
            let mut prev_k_inv = k;
            let mut prev_a1_inv = a1;

            for lane in 0..chunk_len {
                let idx = offset + lane;
                let i = start + idx;
                if lane > 0 {
                    let c = cutoff_buf[idx].clamp(20.0, max_cutoff);
                    let q = q_buf[idx].clamp(0.1, 18.0);
                    let dx = c * self.pi_inv_sr - x0;
                    let g = g0 + dx * (tan_d1 + dx * tan_d2_half);
                    let k_est = prev_k_inv * (2.0 - q * prev_k_inv);
                    let denom = 1.0 + g * (g + k_est);
                    let a1_est = prev_a1_inv * (2.0 - denom * prev_a1_inv);
                    ck = k_est;
                    ca1 = a1_est;
                    ca2 = g * ca1;
                    ca3 = g * ca2;
                    prev_k_inv = ck;
                    prev_a1_inv = ca1;
                }
                out_l[i] = self.left.process(in_l[i], ck, ca1, ca2, ca3, mode);
                out_r[i] = self.right.process(in_r[i], ck, ca1, ca2, ca3, mode);
            }

            offset += chunk_len;
            if offset < frames {
                x0 = cutoff_buf[offset].clamp(20.0, max_cutoff) * self.pi_inv_sr;
                g0 = x0.tan();
                k = 1.0 / q_buf[offset].clamp(0.1, 18.0);
                a1 = 1.0 / (1.0 + g0 * (g0 + k));
                a2 = g0 * a1;
                a3 = g0 * a2;
            }
        }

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

    struct ScalarRefSvf {
        mode: SvfMode,
        sample_rate_hz: f64,
        cutoff: ParamSmoother,
        q: ParamSmoother,
        mix: ParamSmoother,
        left: SvfChannelState,
        right: SvfChannelState,
    }

    impl ScalarRefSvf {
        fn new(params: SvfParams, sr: f64) -> Self {
            let max_c = sr * 0.45;
            Self {
                mode: params.mode,
                sample_rate_hz: sr,
                cutoff: ParamSmoother::new(params.cutoff_hz.clamp(20.0, max_c), 10.0, sr),
                q: ParamSmoother::new(params.q.clamp(0.1, 18.0), 10.0, sr),
                mix: ParamSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, sr),
                left: SvfChannelState::new(),
                right: SvfChannelState::new(),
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
            let max_c = self.sample_rate_hz * 0.45;
            for i in start..end {
                let c = self.cutoff.next().clamp(20.0, max_c);
                let q = self.q.next().clamp(0.1, 18.0);
                let m = self.mix.next().clamp(0.0, 1.0);
                let g = (PI * c / self.sample_rate_hz).tan();
                let k = 1.0 / q;
                let a1 = 1.0 / (1.0 + g * (g + k));
                let a2 = g * a1;
                let a3 = g * a2;
                let wl = self.left.process(in_l[i], k, a1, a2, a3, self.mode);
                let wr = self.right.process(in_r[i], k, a1, a2, a3, self.mode);
                out_l[i] = in_l[i] * (1.0 - m) + wl * m;
                out_r[i] = in_r[i] * (1.0 - m) + wr * m;
            }
        }
    }

    #[test]
    fn svf_settled_and_sweep_match_scalar_within_1e_6() {
        let sr = 48_000.0;
        let params = SvfParams {
            mode: SvfMode::Lowpass,
            cutoff_hz: 1_200.0,
            q: 0.9,
            mix: 0.75,
        };
        let mut fast = SvfFilter::new(params, sr);
        let mut ref_node = ScalarRefSvf::new(params, sr);

        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        let mut max_diff = 0.0_f64;

        for block in 0..24 {
            if block == 4 {
                fast.set_cutoff_and_q(4_800.0, 2.2);
                ref_node.cutoff.set_target(4_800.0);
                ref_node.q.set_target(2.2);
                fast.set_float_param_by_hash(HASH_MIX, 0.35);
                ref_node.mix.set_target(0.35);
            }
            for i in 0..BLOCK_FRAMES {
                let t = (block * BLOCK_FRAMES + i) as f64 / sr;
                in_l[i] = (2.0 * PI * 330.0 * t).sin() * 0.5;
                in_r[i] = (2.0 * PI * 550.0 * t).cos() * 0.45;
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
        assert!(max_diff <= 1e-6, "SVF 最大偏差超出阈值: {max_diff}");
    }
}
