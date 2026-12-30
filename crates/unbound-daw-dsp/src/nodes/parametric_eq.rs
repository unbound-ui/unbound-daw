use crate::BLOCK_FRAMES;
use crate::simd_kernels::StereoThreeBandEq;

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

#[derive(Debug, Clone)]
pub struct ParametricEq {
    kernel: Box<StereoThreeBandEq>,
}

impl ParametricEq {
    pub fn new(params: ParametricEqParams, sample_rate_hz: f64) -> Self {
        Self {
            kernel: Box::new(StereoThreeBandEq::new(params, sample_rate_hz)),
        }
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        self.kernel.set_float_param_by_hash(param_hash, value)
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
        let bounded_end = end.min(BLOCK_FRAMES);
        if start >= bounded_end {
            return;
        }
        self.kernel.process_block(
            &in_l[start..bounded_end],
            &in_r[start..bounded_end],
            &mut out_l[start..bounded_end],
            &mut out_r[start..bounded_end],
        );
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::{PI, SQRT_2};

    use assert_no_alloc::assert_no_alloc;

    use crate::BLOCK_FRAMES;
    use crate::nodes::db_to_linear;
    use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

    use super::{ParametricEq, ParametricEqParams};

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
    struct ScalarBiquadCoeffs {
        b0: f64,
        b1: f64,
        b2: f64,
        a1: f64,
        a2: f64,
    }

    impl ScalarBiquadCoeffs {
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
    }

    #[derive(Debug, Clone, Copy)]
    struct ScalarBiquadState {
        z1: f64,
        z2: f64,
    }

    impl ScalarBiquadState {
        const fn new() -> Self {
            Self { z1: 0.0, z2: 0.0 }
        }

        fn process(&mut self, input: f64, c: ScalarBiquadCoeffs) -> f64 {
            let out = c.b0 * input + self.z1;
            self.z1 = flush_denormal(c.b1 * input - c.a1 * out + self.z2);
            self.z2 = flush_denormal(c.b2 * input - c.a2 * out);
            out
        }
    }

    struct ScalarParametricEqRef {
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
        low_l: ScalarBiquadState,
        low_r: ScalarBiquadState,
        mid_l: ScalarBiquadState,
        mid_r: ScalarBiquadState,
        high_l: ScalarBiquadState,
        high_r: ScalarBiquadState,
    }

    impl ScalarParametricEqRef {
        fn new(params: ParametricEqParams, sample_rate_hz: f64) -> Self {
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
                low_l: ScalarBiquadState::new(),
                low_r: ScalarBiquadState::new(),
                mid_l: ScalarBiquadState::new(),
                mid_r: ScalarBiquadState::new(),
                high_l: ScalarBiquadState::new(),
                high_r: ScalarBiquadState::new(),
            }
        }

        fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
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

        fn process_range(
            &mut self,
            in_l: &[f64; BLOCK_FRAMES],
            in_r: &[f64; BLOCK_FRAMES],
            out_l: &mut [f64; BLOCK_FRAMES],
            out_r: &mut [f64; BLOCK_FRAMES],
            start: usize,
            end: usize,
        ) {
            let sr = self.sample_rate_hz;
            for i in start..end {
                let c_low =
                    ScalarBiquadCoeffs::low_shelf(self.low_freq.next(), self.low_gain.next(), sr);
                let c_mid = ScalarBiquadCoeffs::peak(
                    self.mid_freq.next(),
                    self.mid_gain.next(),
                    self.mid_q.next(),
                    sr,
                );
                let c_high = ScalarBiquadCoeffs::high_shelf(
                    self.high_freq.next(),
                    self.high_gain.next(),
                    sr,
                );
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

    fn make_stereo_signal(sr: f64, block_idx: usize) -> ([f64; BLOCK_FRAMES], [f64; BLOCK_FRAMES]) {
        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        for i in 0..BLOCK_FRAMES {
            let t = ((block_idx * BLOCK_FRAMES + i) as f64) / sr;
            in_l[i] = (2.0 * PI * 180.0 * t).sin() * 0.45 + (2.0 * PI * 2_800.0 * t).sin() * 0.3;
            in_r[i] = (2.0 * PI * 290.0 * t).cos() * 0.45 + (2.0 * PI * 6_200.0 * t).sin() * 0.25;
        }
        (in_l, in_r)
    }

    #[test]
    fn settled_simd_path_matches_scalar_reference_within_1e_5() {
        let sr = 48_000.0;
        let params = ParametricEqParams {
            low_freq_hz: 120.0,
            low_gain_db: 4.5,
            mid_freq_hz: 1_500.0,
            mid_gain_db: -3.5,
            mid_q: 2.2,
            high_freq_hz: 7_200.0,
            high_gain_db: 3.0,
            output_gain_db: -1.5,
            mix: 0.8,
        };
        let mut eq = ParametricEq::new(params, sr);
        let mut scalar = ScalarParametricEqRef::new(params, sr);

        let ranges = [(0, BLOCK_FRAMES), (0, 64), (64, BLOCK_FRAMES), (13, 97)];
        let mut max_diff = 0.0_f64;

        for (blk, &(start, end)) in ranges.iter().cycle().take(16).enumerate() {
            let (in_l, in_r) = make_stereo_signal(sr, blk);
            let mut out_l = [0.0_f64; BLOCK_FRAMES];
            let mut out_r = [0.0_f64; BLOCK_FRAMES];
            let mut ref_l = [0.0_f64; BLOCK_FRAMES];
            let mut ref_r = [0.0_f64; BLOCK_FRAMES];

            eq.process_range(&in_l, &in_r, &mut out_l, &mut out_r, start, end);
            scalar.process_range(&in_l, &in_r, &mut ref_l, &mut ref_r, start, end);

            for i in 0..BLOCK_FRAMES {
                assert!(out_l[i].is_finite() && out_r[i].is_finite());
                max_diff = max_diff
                    .max((out_l[i] - ref_l[i]).abs())
                    .max((out_r[i] - ref_r[i]).abs());
            }
        }
        assert!(max_diff < 1e-5, "settled max_diff={max_diff}");
    }

    #[test]
    fn sweeping_automation_simd_path_matches_scalar_reference_within_1e_5() {
        let sr = 48_000.0;
        let params = ParametricEqParams::default();
        let mut eq = ParametricEq::new(params, sr);
        let mut scalar = ScalarParametricEqRef::new(params, sr);

        assert!(!eq.set_float_param_by_hash(HASH_MID_GAIN_DB, f64::NAN));
        assert!(!eq.set_float_param_by_hash(HASH_LOW_FREQ_HZ, f64::INFINITY));
        assert!(!eq.set_float_param_by_hash(0, 1.0));

        let updates = [
            (HASH_LOW_FREQ_HZ, 140.0),
            (HASH_LOW_GAIN_DB, 2.5),
            (HASH_MID_FREQ_HZ, 1_250.0),
            (HASH_MID_GAIN_DB, 3.0),
            (HASH_MID_Q, 1.6),
            (HASH_HIGH_FREQ_HZ, 7_000.0),
            (HASH_HIGH_GAIN_DB, -2.0),
            (HASH_OUTPUT_GAIN_DB, -1.2),
            (HASH_MIX, 0.75),
        ];
        for (hash, value) in updates {
            assert!(eq.set_float_param_by_hash(hash, value));
            assert!(scalar.set_float_param_by_hash(hash, value));
        }

        let mut max_diff = 0.0_f64;
        for blk in 0..24 {
            let (in_l, in_r) = make_stereo_signal(sr, blk);
            let mut out_l = [0.0_f64; BLOCK_FRAMES];
            let mut out_r = [0.0_f64; BLOCK_FRAMES];
            let mut ref_l = [0.0_f64; BLOCK_FRAMES];
            let mut ref_r = [0.0_f64; BLOCK_FRAMES];
            let (start, end) = if blk % 3 == 0 {
                (0, 64)
            } else if blk % 3 == 1 {
                (7, 71)
            } else {
                (0, BLOCK_FRAMES)
            };

            eq.process_range(&in_l, &in_r, &mut out_l, &mut out_r, start, end);
            scalar.process_range(&in_l, &in_r, &mut ref_l, &mut ref_r, start, end);

            for i in 0..BLOCK_FRAMES {
                assert!(out_l[i].is_finite() && out_r[i].is_finite());
                max_diff = max_diff
                    .max((out_l[i] - ref_l[i]).abs())
                    .max((out_r[i] - ref_r[i]).abs());
            }
        }
        assert!(max_diff < 1e-5, "sweeping max_diff={max_diff}");
    }

    #[test]
    fn process_range_is_zero_allocation_in_settled_and_sweeping_paths() {
        let sr = 48_000.0;
        let mut eq = ParametricEq::new(
            ParametricEqParams {
                low_gain_db: 3.0,
                mid_gain_db: -2.0,
                high_gain_db: 1.5,
                output_gain_db: -0.5,
                mix: 0.9,
                ..ParametricEqParams::default()
            },
            sr,
        );
        let (in_l, in_r) = make_stereo_signal(sr, 0);
        let mut out_l = [0.0_f64; BLOCK_FRAMES];
        let mut out_r = [0.0_f64; BLOCK_FRAMES];

        assert_no_alloc(|| {
            eq.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
            eq.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 64, 64);
            eq.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 80, 40);

            assert!(eq.set_float_param_by_hash(HASH_OUTPUT_GAIN_DB, 1.5));
            assert!(eq.set_float_param_by_hash(HASH_MIX, 0.6));
            eq.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, 64);

            assert!(eq.set_float_param_by_hash(HASH_MID_GAIN_DB, 4.0));
            assert!(eq.set_float_param_by_hash(HASH_MID_FREQ_HZ, 1_800.0));
            for _ in 0..8 {
                eq.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
            }
        });

        assert!(out_l.iter().all(|s| s.is_finite()));
        assert!(out_r.iter().all(|s| s.is_finite()));
    }
}
