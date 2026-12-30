use std::f64::consts::{PI, SQRT_2};

use crate::nodes::{ParametricEqParams, db_to_linear};
use crate::simd_kernels::block_smoother::{BranchlessBlockSmoother, fill_ramp_buffer};
use crate::smoother::{DENORMAL_FLUSH_THRESHOLD, ParamSmoother, param_key_hash};

pub const DEFAULT_EQ_CONTROL_INTERVAL: usize = 8;

const HASH_LOW_FREQ_HZ: u64 = param_key_hash("low_freq_hz");
const HASH_LOW_GAIN_DB: u64 = param_key_hash("low_gain_db");
const HASH_MID_FREQ_HZ: u64 = param_key_hash("mid_freq_hz");
const HASH_MID_GAIN_DB: u64 = param_key_hash("mid_gain_db");
const HASH_MID_Q: u64 = param_key_hash("mid_q");
const HASH_HIGH_FREQ_HZ: u64 = param_key_hash("high_freq_hz");
const HASH_HIGH_GAIN_DB: u64 = param_key_hash("high_gain_db");
const HASH_OUTPUT_GAIN_DB: u64 = param_key_hash("output_gain_db");
const HASH_MIX: u64 = param_key_hash("mix");

#[inline]
fn flush_denormal_pair(pair: [f64; 2]) -> [f64; 2] {
    [
        if pair[0].abs() < DENORMAL_FLUSH_THRESHOLD {
            0.0
        } else {
            pair[0]
        },
        if pair[1].abs() < DENORMAL_FLUSH_THRESHOLD {
            0.0
        } else {
            pair[1]
        },
    ]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StereoBiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl StereoBiquadCoeffs {
    pub const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    #[inline]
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

    pub fn low_shelf(freq_hz: f64, gain_db: f64, sr: f64) -> Self {
        let f = freq_hz.clamp(20.0, sr * 0.45);
        let a = 10.0_f64.powf(gain_db.clamp(-18.0, 18.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn peak(freq_hz: f64, gain_db: f64, q: f64, sr: f64) -> Self {
        let f = freq_hz.clamp(20.0, sr * 0.45);
        let a = 10.0_f64.powf(gain_db.clamp(-18.0, 18.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / (2.0 * q.clamp(0.3, 12.0));

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    pub fn high_shelf(freq_hz: f64, gain_db: f64, sr: f64) -> Self {
        let f = freq_hz.clamp(20.0, sr * 0.45);
        let a = 10.0_f64.powf(gain_db.clamp(-18.0, 18.0) / 40.0);
        let w0 = 2.0 * PI * f / sr;
        let (sin_w0, cos_w0) = w0.sin_cos();
        let alpha = sin_w0 / SQRT_2;
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;
        Self::normalized(b0, b1, b2, a0, a1, a2)
    }

    #[inline]
    pub fn diff(from: Self, to: Self) -> Self {
        Self {
            b0: to.b0 - from.b0,
            b1: to.b1 - from.b1,
            b2: to.b2 - from.b2,
            a1: to.a1 - from.a1,
            a2: to.a2 - from.a2,
        }
    }

    #[inline]
    pub fn lerp_with_diff(from: Self, diff: Self, weight: f64) -> Self {
        Self {
            b0: from.b0 + diff.b0 * weight,
            b1: from.b1 + diff.b1 * weight,
            b2: from.b2 + diff.b2 * weight,
            a1: from.a1 + diff.a1 * weight,
            a2: from.a2 + diff.a2 * weight,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct StereoBiquadState {
    z1: [f64; 2],
    z2: [f64; 2],
}

impl StereoBiquadState {
    pub const fn new() -> Self {
        Self {
            z1: [0.0; 2],
            z2: [0.0; 2],
        }
    }

    pub fn reset(&mut self) {
        self.z1 = [0.0; 2];
        self.z2 = [0.0; 2];
    }

    #[inline]
    pub fn process_pair(&mut self, input: [f64; 2], c: StereoBiquadCoeffs) -> [f64; 2] {
        let out = [c.b0 * input[0] + self.z1[0], c.b0 * input[1] + self.z1[1]];
        let nz1 = [
            c.b1 * input[0] - c.a1 * out[0] + self.z2[0],
            c.b1 * input[1] - c.a1 * out[1] + self.z2[1],
        ];
        let nz2 = [
            c.b2 * input[0] - c.a2 * out[0],
            c.b2 * input[1] - c.a2 * out[1],
        ];
        self.z1 = flush_denormal_pair(nz1);
        self.z2 = flush_denormal_pair(nz2);
        out
    }
}

#[derive(Debug, Clone)]
pub struct StereoMultiBandEq<const N: usize> {
    bands: [StereoBiquadState; N],
    coeffs: [StereoBiquadCoeffs; N],
}

impl<const N: usize> Default for StereoMultiBandEq<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> StereoMultiBandEq<N> {
    pub const fn new() -> Self {
        Self {
            bands: [StereoBiquadState::new(); N],
            coeffs: [StereoBiquadCoeffs::bypass(); N],
        }
    }

    #[inline]
    pub fn set_band_coeffs(&mut self, band_idx: usize, coeffs: StereoBiquadCoeffs) {
        if band_idx < N {
            self.coeffs[band_idx] = coeffs;
        }
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        for i in 0..len {
            let mut x = [in_l[i], in_r[i]];
            for b in 0..N {
                x = self.bands[b].process_pair(x, self.coeffs[b]);
            }
            out_l[i] = x[0];
            out_r[i] = x[1];
        }
    }
}

#[derive(Debug, Clone)]
pub struct StereoThreeBandEq {
    sample_rate_hz: f64,
    control_interval: usize,
    low_freq: ParamSmoother,
    low_gain: ParamSmoother,
    mid_freq: ParamSmoother,
    mid_gain: ParamSmoother,
    mid_q: ParamSmoother,
    high_freq: ParamSmoother,
    high_gain: ParamSmoother,
    output_gain: BranchlessBlockSmoother,
    mix: BranchlessBlockSmoother,
    low: StereoBiquadState,
    mid: StereoBiquadState,
    high: StereoBiquadState,
    cached_low: StereoBiquadCoeffs,
    cached_mid: StereoBiquadCoeffs,
    cached_high: StereoBiquadCoeffs,
    coeffs_dirty: bool,
    gain_scratch: [f64; 128],
    mix_scratch: [f64; 128],
    band_decay: f64,
}

impl StereoThreeBandEq {
    pub fn new(params: ParametricEqParams, sample_rate_hz: f64) -> Self {
        Self::with_control_interval(params, sample_rate_hz, DEFAULT_EQ_CONTROL_INTERVAL)
    }

    pub fn with_control_interval(
        params: ParametricEqParams,
        sample_rate_hz: f64,
        control_interval: usize,
    ) -> Self {
        let sr = sample_rate_hz.max(1.0);
        let max_freq = sr * 0.45;
        let lf = params.low_freq_hz.clamp(20.0, max_freq);
        let lg = params.low_gain_db.clamp(-18.0, 18.0);
        let mf = params.mid_freq_hz.clamp(20.0, max_freq);
        let mg = params.mid_gain_db.clamp(-18.0, 18.0);
        let mq = params.mid_q.clamp(0.3, 12.0);
        let hf = params.high_freq_hz.clamp(20.0, max_freq);
        let hg = params.high_gain_db.clamp(-18.0, 18.0);

        let cached_low = StereoBiquadCoeffs::low_shelf(lf, lg, sr);
        let cached_mid = StereoBiquadCoeffs::peak(mf, mg, mq, sr);
        let cached_high = StereoBiquadCoeffs::high_shelf(hf, hg, sr);

        let band_samples = (10.0 * 0.001 * sr).max(1.0);
        let band_alpha = (1.0 - (-1.0 / band_samples).exp()).clamp(1e-6, 1.0);
        let band_decay = 1.0 - band_alpha;

        Self {
            sample_rate_hz: sr,
            control_interval: control_interval.clamp(1, 16),
            low_freq: ParamSmoother::new(lf, 10.0, sr),
            low_gain: ParamSmoother::new(lg, 10.0, sr),
            mid_freq: ParamSmoother::new(mf, 10.0, sr),
            mid_gain: ParamSmoother::new(mg, 10.0, sr),
            mid_q: ParamSmoother::new(mq, 10.0, sr),
            high_freq: ParamSmoother::new(hf, 10.0, sr),
            high_gain: ParamSmoother::new(hg, 10.0, sr),
            output_gain: BranchlessBlockSmoother::new(
                db_to_linear(params.output_gain_db.clamp(-24.0, 24.0)),
                8.0,
                sr,
            ),
            mix: BranchlessBlockSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, sr),
            low: StereoBiquadState::new(),
            mid: StereoBiquadState::new(),
            high: StereoBiquadState::new(),
            cached_low,
            cached_mid,
            cached_high,
            coeffs_dirty: false,
            gain_scratch: [1.0; 128],
            mix_scratch: [1.0; 128],
            band_decay,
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
                self.coeffs_dirty = true;
                true
            }
            HASH_LOW_GAIN_DB => {
                self.low_gain.set_target(value.clamp(-18.0, 18.0));
                self.coeffs_dirty = true;
                true
            }
            HASH_MID_FREQ_HZ => {
                self.mid_freq.set_target(value.clamp(20.0, max_freq));
                self.coeffs_dirty = true;
                true
            }
            HASH_MID_GAIN_DB => {
                self.mid_gain.set_target(value.clamp(-18.0, 18.0));
                self.coeffs_dirty = true;
                true
            }
            HASH_MID_Q => {
                self.mid_q.set_target(value.clamp(0.3, 12.0));
                self.coeffs_dirty = true;
                true
            }
            HASH_HIGH_FREQ_HZ => {
                self.high_freq.set_target(value.clamp(20.0, max_freq));
                self.coeffs_dirty = true;
                true
            }
            HASH_HIGH_GAIN_DB => {
                self.high_gain.set_target(value.clamp(-18.0, 18.0));
                self.coeffs_dirty = true;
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

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let total = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let mut offset = 0usize;
        while offset < total {
            let chunk_len = (total - offset).min(128);
            self.process_subchunk(
                &in_l[offset..offset + chunk_len],
                &in_r[offset..offset + chunk_len],
                &mut out_l[offset..offset + chunk_len],
                &mut out_r[offset..offset + chunk_len],
            );
            offset += chunk_len;
        }
    }

    fn process_subchunk(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let len = in_l.len();
        let sr = self.sample_rate_hz;
        let all_bands_settled = self.low_freq.is_settled()
            && self.low_gain.is_settled()
            && self.mid_freq.is_settled()
            && self.mid_gain.is_settled()
            && self.mid_q.is_settled()
            && self.high_freq.is_settled()
            && self.high_gain.is_settled();

        if all_bands_settled {
            if self.coeffs_dirty {
                self.cached_low = StereoBiquadCoeffs::low_shelf(
                    self.low_freq.current(),
                    self.low_gain.current(),
                    sr,
                );
                self.cached_mid = StereoBiquadCoeffs::peak(
                    self.mid_freq.current(),
                    self.mid_gain.current(),
                    self.mid_q.current(),
                    sr,
                );
                self.cached_high = StereoBiquadCoeffs::high_shelf(
                    self.high_freq.current(),
                    self.high_gain.current(),
                    sr,
                );
                self.coeffs_dirty = false;
            }
            let c_low = self.cached_low;
            let c_mid = self.cached_mid;
            let c_high = self.cached_high;

            if self.output_gain.is_settled() && self.mix.is_settled() {
                let gain = self.output_gain.target();
                let mix = self.mix.target();
                let dry = 1.0 - mix;
                let wet_scale = gain * mix;
                for i in 0..len {
                    let dry_pair = [in_l[i], in_r[i]];
                    let y = self.high.process_pair(
                        self.mid
                            .process_pair(self.low.process_pair(dry_pair, c_low), c_mid),
                        c_high,
                    );
                    out_l[i] = dry_pair[0] * dry + y[0] * wet_scale;
                    out_r[i] = dry_pair[1] * dry + y[1] * wet_scale;
                }
            } else {
                let gain_ramp = self.output_gain.advance_block(len);
                let mix_ramp = self.mix.advance_block(len);
                fill_ramp_buffer(&mut self.gain_scratch[..len], gain_ramp);
                fill_ramp_buffer(&mut self.mix_scratch[..len], mix_ramp);
                for i in 0..len {
                    let dry_pair = [in_l[i], in_r[i]];
                    let gain = self.gain_scratch[i];
                    let mix = self.mix_scratch[i];
                    let dry = 1.0 - mix;
                    let y = self.high.process_pair(
                        self.mid
                            .process_pair(self.low.process_pair(dry_pair, c_low), c_mid),
                        c_high,
                    );
                    out_l[i] = dry_pair[0] * dry + (y[0] * gain) * mix;
                    out_r[i] = dry_pair[1] * dry + (y[1] * gain) * mix;
                }
            }
            return;
        }

        let gain_ramp = self.output_gain.advance_block(len);
        let mix_ramp = self.mix.advance_block(len);
        fill_ramp_buffer(&mut self.gain_scratch[..len], gain_ramp);
        fill_ramp_buffer(&mut self.mix_scratch[..len], mix_ramp);

        let mut c_low = self.cached_low;
        let mut c_mid = self.cached_mid;
        let mut c_high = self.cached_high;
        let interval = self.control_interval;
        let mut pos = 0usize;

        while pos < len {
            let sub_len = (len - pos).min(interval);
            for _ in 0..sub_len {
                let _ = self.low_freq.next();
                let _ = self.low_gain.next();
                let _ = self.mid_freq.next();
                let _ = self.mid_gain.next();
                let _ = self.mid_q.next();
                let _ = self.high_freq.next();
                let _ = self.high_gain.next();
            }
            let target_low =
                StereoBiquadCoeffs::low_shelf(self.low_freq.current(), self.low_gain.current(), sr);
            let target_mid = StereoBiquadCoeffs::peak(
                self.mid_freq.current(),
                self.mid_gain.current(),
                self.mid_q.current(),
                sr,
            );
            let target_high = StereoBiquadCoeffs::high_shelf(
                self.high_freq.current(),
                self.high_gain.current(),
                sr,
            );

            let d_low = StereoBiquadCoeffs::diff(c_low, target_low);
            let d_mid = StereoBiquadCoeffs::diff(c_mid, target_mid);
            let d_high = StereoBiquadCoeffs::diff(c_high, target_high);

            let mut r_end = 1.0_f64;
            for _ in 0..sub_len {
                r_end *= self.band_decay;
            }
            let inv_span = 1.0 / (1.0 - r_end).max(1e-12);
            let mut r_cur = 1.0_f64;

            for i in pos..(pos + sub_len) {
                r_cur *= self.band_decay;
                let w = (1.0 - r_cur) * inv_span;
                let cl = StereoBiquadCoeffs::lerp_with_diff(c_low, d_low, w);
                let cm = StereoBiquadCoeffs::lerp_with_diff(c_mid, d_mid, w);
                let ch = StereoBiquadCoeffs::lerp_with_diff(c_high, d_high, w);
                let dry_pair = [in_l[i], in_r[i]];
                let gain = self.gain_scratch[i];
                let mix = self.mix_scratch[i];
                let dry = 1.0 - mix;
                let y = self.high.process_pair(
                    self.mid
                        .process_pair(self.low.process_pair(dry_pair, cl), cm),
                    ch,
                );
                out_l[i] = dry_pair[0] * dry + (y[0] * gain) * mix;
                out_r[i] = dry_pair[1] * dry + (y[1] * gain) * mix;
            }
            c_low = target_low;
            c_mid = target_mid;
            c_high = target_high;
            pos += sub_len;
        }
        self.cached_low = c_low;
        self.cached_mid = c_mid;
        self.cached_high = c_high;
        self.coeffs_dirty = false;
    }
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use crate::BLOCK_FRAMES;
    use crate::nodes::ParametricEq;

    use super::*;

    #[test]
    fn settled_stereo_biquad_matches_parametric_eq_within_1e_6() {
        let params = ParametricEqParams {
            low_freq_hz: 120.0,
            low_gain_db: 3.5,
            mid_freq_hz: 1_400.0,
            mid_gain_db: -4.0,
            mid_q: 1.8,
            high_freq_hz: 7_500.0,
            high_gain_db: 2.5,
            output_gain_db: -1.5,
            mix: 0.85,
        };
        let sr = 48_000.0;
        let mut scalar = ParametricEq::new(params, sr);
        let mut stereo = StereoThreeBandEq::new(params, sr);

        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        for i in 0..64 {
            let t = i as f64 / sr;
            in_l[i] = (2.0 * PI * 220.0 * t).sin() * 0.5 + (2.0 * PI * 3_200.0 * t).sin() * 0.3;
            in_r[i] = (2.0 * PI * 330.0 * t).cos() * 0.5 + (2.0 * PI * 6_400.0 * t).sin() * 0.25;
        }

        let mut max_diff = 0.0_f64;
        for _ in 0..16 {
            let mut s_out_l = [0.0_f64; BLOCK_FRAMES];
            let mut s_out_r = [0.0_f64; BLOCK_FRAMES];
            scalar.process_range(&in_l, &in_r, &mut s_out_l, &mut s_out_r, 0, 64);

            let mut v_out_l = [0.0_f64; 64];
            let mut v_out_r = [0.0_f64; 64];
            assert_no_alloc(|| {
                stereo.process_block(&in_l[..64], &in_r[..64], &mut v_out_l, &mut v_out_r);
            });

            for i in 0..64 {
                max_diff = max_diff
                    .max((s_out_l[i] - v_out_l[i]).abs())
                    .max((s_out_r[i] - v_out_r[i]).abs());
            }
        }
        assert!(max_diff <= 1e-6, "settled max_diff={max_diff}");
    }

    #[test]
    fn control_rate_interpolated_sweep_matches_scalar_within_1e_6() {
        let params = ParametricEqParams::default();
        let sr = 48_000.0;
        let mut scalar = ParametricEq::new(params, sr);
        let mut stereo = StereoThreeBandEq::with_control_interval(params, sr, 8);

        scalar.set_float_param_by_hash(HASH_MID_GAIN_DB, 3.0);
        stereo.set_float_param_by_hash(HASH_MID_GAIN_DB, 3.0);
        scalar.set_float_param_by_hash(HASH_OUTPUT_GAIN_DB, -1.0);
        stereo.set_float_param_by_hash(HASH_OUTPUT_GAIN_DB, -1.0);

        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        for i in 0..64 {
            let t = i as f64 / sr;
            in_l[i] = (2.0 * PI * 440.0 * t).sin() * 0.4;
            in_r[i] = (2.0 * PI * 550.0 * t).cos() * 0.4;
        }

        let mut max_diff = 0.0_f64;
        for _ in 0..20 {
            let mut s_out_l = [0.0_f64; BLOCK_FRAMES];
            let mut s_out_r = [0.0_f64; BLOCK_FRAMES];
            scalar.process_range(&in_l, &in_r, &mut s_out_l, &mut s_out_r, 0, 64);

            let mut v_out_l = [0.0_f64; 64];
            let mut v_out_r = [0.0_f64; 64];
            assert_no_alloc(|| {
                stereo.process_block(&in_l[..64], &in_r[..64], &mut v_out_l, &mut v_out_r);
            });

            for i in 0..64 {
                max_diff = max_diff
                    .max((s_out_l[i] - v_out_l[i]).abs())
                    .max((s_out_r[i] - v_out_r[i]).abs());
            }
        }
        assert!(max_diff <= 1e-6, "sweep max_diff={max_diff}");
    }
}
