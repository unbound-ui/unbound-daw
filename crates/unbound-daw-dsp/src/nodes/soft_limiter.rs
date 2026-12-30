use crate::BLOCK_FRAMES;
use crate::nodes::db_to_linear;
use crate::simd_kernels::{BranchlessBlockSmoother, SIMD_LANE_WIDTH, fill_ramp_buffer};
use crate::smoother::param_key_hash;

const HASH_THRESHOLD_DB: u64 = param_key_hash("threshold_db");
const HASH_DRIVE_DB: u64 = param_key_hash("drive_db");
const HASH_OUTPUT_GAIN_DB: u64 = param_key_hash("output_gain_db");

#[derive(Debug, Clone, Copy)]
pub struct SoftLimiterParams {
    pub threshold_db: f64,
    pub drive_db: f64,
    pub output_gain_db: f64,
}

impl Default for SoftLimiterParams {
    fn default() -> Self {
        Self {
            threshold_db: -1.5,
            drive_db: 0.0,
            output_gain_db: 0.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct SoftLimiter {
    threshold_smoother: BranchlessBlockSmoother,
    drive_smoother: BranchlessBlockSmoother,
    output_gain_smoother: BranchlessBlockSmoother,
    hard_ceiling: f64,
    last_gain_reduction_db: f32,
}

impl SoftLimiter {
    pub fn new(params: SoftLimiterParams) -> Self {
        Self::new_with_sample_rate(params, 48_000.0)
    }

    pub fn new_with_sample_rate(params: SoftLimiterParams, sample_rate_hz: f64) -> Self {
        Self::with_ceiling_and_sample_rate(params, 1.0, sample_rate_hz)
    }

    pub fn with_ceiling(params: SoftLimiterParams, hard_ceiling: f64) -> Self {
        Self::with_ceiling_and_sample_rate(params, hard_ceiling, 48_000.0)
    }

    pub fn with_ceiling_and_sample_rate(
        params: SoftLimiterParams,
        hard_ceiling: f64,
        sample_rate_hz: f64,
    ) -> Self {
        let threshold_linear = db_to_linear(params.threshold_db.clamp(-36.0, 0.0)).max(1e-4);
        let drive_linear = db_to_linear(params.drive_db.clamp(0.0, 24.0)).max(1.0);
        let output_gain_linear = db_to_linear(params.output_gain_db.clamp(-24.0, 6.0));
        Self {
            threshold_smoother: BranchlessBlockSmoother::new(threshold_linear, 8.0, sample_rate_hz),
            drive_smoother: BranchlessBlockSmoother::new(drive_linear, 8.0, sample_rate_hz),
            output_gain_smoother: BranchlessBlockSmoother::new(
                output_gain_linear,
                8.0,
                sample_rate_hz,
            ),
            hard_ceiling: hard_ceiling.clamp(0.1, 1.0),
            last_gain_reduction_db: 0.0,
        }
    }

    pub const fn gain_reduction_db(&self) -> f32 {
        self.last_gain_reduction_db
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_THRESHOLD_DB => {
                let linear = db_to_linear(value.clamp(-36.0, 0.0)).max(1e-4);
                self.threshold_smoother.set_target(linear);
                true
            }
            HASH_DRIVE_DB => {
                let linear = db_to_linear(value.clamp(0.0, 24.0)).max(1.0);
                self.drive_smoother.set_target(linear);
                true
            }
            HASH_OUTPUT_GAIN_DB => {
                let linear = db_to_linear(value.clamp(-24.0, 6.0));
                self.output_gain_smoother.set_target(linear);
                true
            }
            _ => false,
        }
    }

    pub fn process_sample(&self, input: f64) -> f64 {
        Self::shape_sample(
            input,
            self.threshold_smoother.current(),
            self.drive_smoother.current(),
            self.output_gain_smoother.current(),
            self.hard_ceiling,
        )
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
        let len = bounded_end - start;
        let ceiling = self.hard_ceiling;
        let src_l = &in_l[start..bounded_end];
        let src_r = &in_r[start..bounded_end];
        let dst_l = &mut out_l[start..bounded_end];
        let dst_r = &mut out_r[start..bounded_end];
        let mut min_gr_ratio = 1.0_f64;

        let all_settled = self.threshold_smoother.is_settled()
            && self.drive_smoother.is_settled()
            && self.output_gain_smoother.is_settled();

        if all_settled {
            let _ = self.threshold_smoother.advance_block(len);
            let _ = self.drive_smoother.advance_block(len);
            let _ = self.output_gain_smoother.advance_block(len);
            let threshold = self.threshold_smoother.current().max(1e-4);
            let drive = self.drive_smoother.current().max(1.0);
            let out_gain = self.output_gain_smoother.current();
            let safe_out_gain = out_gain.max(1e-6);

            let (sl_chunks, sl_rem) = src_l.as_chunks::<SIMD_LANE_WIDTH>();
            let (sr_chunks, sr_rem) = src_r.as_chunks::<SIMD_LANE_WIDTH>();
            let (dl_chunks, dl_rem) = dst_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (dr_chunks, dr_rem) = dst_r.as_chunks_mut::<SIMD_LANE_WIDTH>();

            for (((sl, sr), dl), dr) in sl_chunks
                .iter()
                .zip(sr_chunks.iter())
                .zip(dl_chunks.iter_mut())
                .zip(dr_chunks.iter_mut())
            {
                for lane in 0..SIMD_LANE_WIDTH {
                    let il = sl[lane];
                    let ir = sr[lane];
                    let ol = Self::shape_sample(il, threshold, drive, out_gain, ceiling);
                    let or = Self::shape_sample(ir, threshold, drive, out_gain, ceiling);
                    let in_mag = il.abs().max(ir.abs()) * drive;
                    if in_mag.is_finite() && in_mag > threshold {
                        let out_mag = (ol.abs().max(or.abs()) / safe_out_gain).max(1e-9);
                        let ratio = out_mag / in_mag;
                        if ratio < min_gr_ratio {
                            min_gr_ratio = ratio;
                        }
                    }
                    dl[lane] = ol;
                    dr[lane] = or;
                }
            }

            for (((&il, &ir), dl), dr) in sl_rem
                .iter()
                .zip(sr_rem.iter())
                .zip(dl_rem.iter_mut())
                .zip(dr_rem.iter_mut())
            {
                let ol = Self::shape_sample(il, threshold, drive, out_gain, ceiling);
                let or = Self::shape_sample(ir, threshold, drive, out_gain, ceiling);
                let in_mag = il.abs().max(ir.abs()) * drive;
                if in_mag.is_finite() && in_mag > threshold {
                    let out_mag = (ol.abs().max(or.abs()) / safe_out_gain).max(1e-9);
                    let ratio = out_mag / in_mag;
                    if ratio < min_gr_ratio {
                        min_gr_ratio = ratio;
                    }
                }
                *dl = ol;
                *dr = or;
            }
        } else {
            let mut threshold_buf = [0.0_f64; BLOCK_FRAMES];
            let mut drive_buf = [0.0_f64; BLOCK_FRAMES];
            let mut out_gain_buf = [0.0_f64; BLOCK_FRAMES];

            let threshold_ramp = self.threshold_smoother.advance_block(len);
            let drive_ramp = self.drive_smoother.advance_block(len);
            let out_gain_ramp = self.output_gain_smoother.advance_block(len);
            fill_ramp_buffer(&mut threshold_buf[..len], threshold_ramp);
            fill_ramp_buffer(&mut drive_buf[..len], drive_ramp);
            fill_ramp_buffer(&mut out_gain_buf[..len], out_gain_ramp);

            let (sl_chunks, sl_rem) = src_l.as_chunks::<SIMD_LANE_WIDTH>();
            let (sr_chunks, sr_rem) = src_r.as_chunks::<SIMD_LANE_WIDTH>();
            let (dl_chunks, dl_rem) = dst_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (dr_chunks, dr_rem) = dst_r.as_chunks_mut::<SIMD_LANE_WIDTH>();
            let (t_chunks, t_rem) = threshold_buf[..len].as_chunks::<SIMD_LANE_WIDTH>();
            let (d_chunks, d_rem) = drive_buf[..len].as_chunks::<SIMD_LANE_WIDTH>();
            let (g_chunks, g_rem) = out_gain_buf[..len].as_chunks::<SIMD_LANE_WIDTH>();

            for ((((((sl, sr), dl), dr), tc), dc), gc) in sl_chunks
                .iter()
                .zip(sr_chunks.iter())
                .zip(dl_chunks.iter_mut())
                .zip(dr_chunks.iter_mut())
                .zip(t_chunks.iter())
                .zip(d_chunks.iter())
                .zip(g_chunks.iter())
            {
                for lane in 0..SIMD_LANE_WIDTH {
                    let threshold = tc[lane].max(1e-4);
                    let drive = dc[lane].max(1.0);
                    let out_gain = gc[lane];
                    let il = sl[lane];
                    let ir = sr[lane];
                    let ol = Self::shape_sample(il, threshold, drive, out_gain, ceiling);
                    let or = Self::shape_sample(ir, threshold, drive, out_gain, ceiling);
                    let in_mag = il.abs().max(ir.abs()) * drive;
                    if in_mag.is_finite() && in_mag > threshold {
                        let out_mag = (ol.abs().max(or.abs()) / out_gain.max(1e-6)).max(1e-9);
                        let ratio = out_mag / in_mag;
                        if ratio < min_gr_ratio {
                            min_gr_ratio = ratio;
                        }
                    }
                    dl[lane] = ol;
                    dr[lane] = or;
                }
            }

            for ((((((&il, &ir), dl), dr), &t), &d), &out_gain) in sl_rem
                .iter()
                .zip(sr_rem.iter())
                .zip(dl_rem.iter_mut())
                .zip(dr_rem.iter_mut())
                .zip(t_rem.iter())
                .zip(d_rem.iter())
                .zip(g_rem.iter())
            {
                let threshold = t.max(1e-4);
                let drive = d.max(1.0);
                let ol = Self::shape_sample(il, threshold, drive, out_gain, ceiling);
                let or = Self::shape_sample(ir, threshold, drive, out_gain, ceiling);
                let in_mag = il.abs().max(ir.abs()) * drive;
                if in_mag.is_finite() && in_mag > threshold {
                    let out_mag = (ol.abs().max(or.abs()) / out_gain.max(1e-6)).max(1e-9);
                    let ratio = out_mag / in_mag;
                    if ratio < min_gr_ratio {
                        min_gr_ratio = ratio;
                    }
                }
                *dl = ol;
                *dr = or;
            }
        }

        self.last_gain_reduction_db = if min_gr_ratio < 1.0 {
            (20.0 * min_gr_ratio.log10()) as f32
        } else {
            0.0
        };
    }

    #[inline]
    fn shape_sample(
        input: f64,
        threshold_linear: f64,
        drive_linear: f64,
        output_gain_linear: f64,
        hard_ceiling: f64,
    ) -> f64 {
        if !input.is_finite() {
            return 0.0;
        }
        let driven = input * drive_linear;
        let saturated = threshold_linear * (driven / threshold_linear).tanh();
        let scaled = saturated * output_gain_linear;
        scaled.clamp(-hard_ceiling, hard_ceiling)
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use assert_no_alloc::assert_no_alloc;

    use crate::BLOCK_FRAMES;
    use crate::nodes::db_to_linear;
    use crate::smoother::ParamSmoother;

    use super::{
        HASH_DRIVE_DB, HASH_OUTPUT_GAIN_DB, HASH_THRESHOLD_DB, SoftLimiter, SoftLimiterParams,
    };

    struct ScalarSoftLimiterRef {
        threshold_smoother: ParamSmoother,
        drive_smoother: ParamSmoother,
        output_gain_smoother: ParamSmoother,
        hard_ceiling: f64,
        last_gain_reduction_db: f32,
    }

    impl ScalarSoftLimiterRef {
        fn new_with_sample_rate(params: SoftLimiterParams, sample_rate_hz: f64) -> Self {
            let threshold_linear = db_to_linear(params.threshold_db.clamp(-36.0, 0.0)).max(1e-4);
            let drive_linear = db_to_linear(params.drive_db.clamp(0.0, 24.0)).max(1.0);
            let output_gain_linear = db_to_linear(params.output_gain_db.clamp(-24.0, 6.0));
            Self {
                threshold_smoother: ParamSmoother::new(threshold_linear, 8.0, sample_rate_hz),
                drive_smoother: ParamSmoother::new(drive_linear, 8.0, sample_rate_hz),
                output_gain_smoother: ParamSmoother::new(output_gain_linear, 8.0, sample_rate_hz),
                hard_ceiling: 1.0,
                last_gain_reduction_db: 0.0,
            }
        }

        fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
            if !value.is_finite() {
                return false;
            }
            match param_hash {
                HASH_THRESHOLD_DB => {
                    let linear = db_to_linear(value.clamp(-36.0, 0.0)).max(1e-4);
                    self.threshold_smoother.set_target(linear);
                    true
                }
                HASH_DRIVE_DB => {
                    let linear = db_to_linear(value.clamp(0.0, 24.0)).max(1.0);
                    self.drive_smoother.set_target(linear);
                    true
                }
                HASH_OUTPUT_GAIN_DB => {
                    let linear = db_to_linear(value.clamp(-24.0, 6.0));
                    self.output_gain_smoother.set_target(linear);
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
            let ceiling = self.hard_ceiling;
            let mut min_gr_db = 0.0_f64;
            for i in start..end {
                let threshold = self.threshold_smoother.next().max(1e-4);
                let drive = self.drive_smoother.next().max(1.0);
                let out_gain = self.output_gain_smoother.next();
                let ol = SoftLimiter::shape_sample(in_l[i], threshold, drive, out_gain, ceiling);
                let or = SoftLimiter::shape_sample(in_r[i], threshold, drive, out_gain, ceiling);
                let in_mag = (in_l[i].abs().max(in_r[i].abs())) * drive;
                if in_mag > threshold {
                    let out_mag = (ol.abs().max(or.abs()) / out_gain.max(1e-6)).max(1e-9);
                    let gr_db = 20.0 * (out_mag / in_mag).log10();
                    if gr_db < min_gr_db {
                        min_gr_db = gr_db;
                    }
                }
                out_l[i] = ol;
                out_r[i] = or;
            }
            self.last_gain_reduction_db = min_gr_db as f32;
        }
    }

    fn make_stereo_signal(sr: f64, block_idx: usize) -> ([f64; BLOCK_FRAMES], [f64; BLOCK_FRAMES]) {
        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        for i in 0..BLOCK_FRAMES {
            let t = ((block_idx * BLOCK_FRAMES + i) as f64) / sr;
            in_l[i] = (2.0 * PI * 220.0 * t).sin() * 0.95 + (2.0 * PI * 1_800.0 * t).sin() * 0.35;
            in_r[i] = (2.0 * PI * 330.0 * t).cos() * 0.85 + (2.0 * PI * 3_400.0 * t).sin() * 0.4;
        }
        (in_l, in_r)
    }

    #[test]
    fn settled_simd_path_matches_scalar_reference() {
        let sr = 48_000.0;
        let params = SoftLimiterParams {
            threshold_db: -6.0,
            drive_db: 10.0,
            output_gain_db: -1.5,
        };
        let mut limiter = SoftLimiter::new_with_sample_rate(params, sr);
        let mut scalar = ScalarSoftLimiterRef::new_with_sample_rate(params, sr);

        let ranges = [(0, BLOCK_FRAMES), (0, 64), (64, BLOCK_FRAMES), (13, 97)];
        let mut max_diff = 0.0_f64;
        let mut max_gr_diff = 0.0_f32;

        for (blk, &(start, end)) in ranges.iter().cycle().take(16).enumerate() {
            let (in_l, in_r) = make_stereo_signal(sr, blk);
            let mut out_l = [0.0_f64; BLOCK_FRAMES];
            let mut out_r = [0.0_f64; BLOCK_FRAMES];
            let mut ref_l = [0.0_f64; BLOCK_FRAMES];
            let mut ref_r = [0.0_f64; BLOCK_FRAMES];

            limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, start, end);
            scalar.process_range(&in_l, &in_r, &mut ref_l, &mut ref_r, start, end);

            for i in 0..BLOCK_FRAMES {
                assert!(out_l[i].is_finite() && out_r[i].is_finite());
                max_diff = max_diff
                    .max((out_l[i] - ref_l[i]).abs())
                    .max((out_r[i] - ref_r[i]).abs());
            }
            max_gr_diff = max_gr_diff
                .max((limiter.gain_reduction_db() - scalar.last_gain_reduction_db).abs());
        }
        assert!(max_diff <= 1e-6, "settled max_diff={max_diff}");
        assert!(max_gr_diff <= 1e-5, "settled max_gr_diff={max_gr_diff}");
    }

    #[test]
    fn ramping_automation_simd_path_matches_scalar_reference() {
        let sr = 48_000.0;
        let params = SoftLimiterParams::default();
        let mut limiter = SoftLimiter::new_with_sample_rate(params, sr);
        let mut scalar = ScalarSoftLimiterRef::new_with_sample_rate(params, sr);

        assert!(!limiter.set_float_param_by_hash(HASH_THRESHOLD_DB, f64::NAN));
        assert!(!limiter.set_float_param_by_hash(HASH_DRIVE_DB, f64::INFINITY));
        assert!(!limiter.set_float_param_by_hash(0, 1.0));

        let updates = [
            (HASH_THRESHOLD_DB, -9.0),
            (HASH_DRIVE_DB, 14.0),
            (HASH_OUTPUT_GAIN_DB, -2.0),
        ];
        for (hash, value) in updates {
            assert!(limiter.set_float_param_by_hash(hash, value));
            assert!(scalar.set_float_param_by_hash(hash, value));
        }

        let mut max_diff = 0.0_f64;
        let mut max_gr_diff = 0.0_f32;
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

            limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, start, end);
            scalar.process_range(&in_l, &in_r, &mut ref_l, &mut ref_r, start, end);

            for i in 0..BLOCK_FRAMES {
                assert!(out_l[i].is_finite() && out_r[i].is_finite());
                max_diff = max_diff
                    .max((out_l[i] - ref_l[i]).abs())
                    .max((out_r[i] - ref_r[i]).abs());
            }
            max_gr_diff = max_gr_diff
                .max((limiter.gain_reduction_db() - scalar.last_gain_reduction_db).abs());
        }
        assert!(max_diff <= 1e-6, "ramping max_diff={max_diff}");
        assert!(max_gr_diff <= 1e-5, "ramping max_gr_diff={max_gr_diff}");
    }

    #[test]
    fn rt_subblocks_match_offline_full_block_within_1e_6() {
        let sr = 48_000.0;
        let params = SoftLimiterParams {
            threshold_db: -4.0,
            drive_db: 6.0,
            output_gain_db: 0.0,
        };
        let mut rt = SoftLimiter::new_with_sample_rate(params, sr);
        let mut offline = SoftLimiter::new_with_sample_rate(params, sr);

        assert!(rt.set_float_param_by_hash(HASH_THRESHOLD_DB, -12.0));
        assert!(offline.set_float_param_by_hash(HASH_THRESHOLD_DB, -12.0));
        assert!(rt.set_float_param_by_hash(HASH_DRIVE_DB, 15.0));
        assert!(offline.set_float_param_by_hash(HASH_DRIVE_DB, 15.0));

        let splits = [0, 17, 49, 80, 113, BLOCK_FRAMES];
        let mut max_diff = 0.0_f64;

        for blk in 0..16 {
            let (in_l, in_r) = make_stereo_signal(sr, blk);
            let mut rt_l = [0.0_f64; BLOCK_FRAMES];
            let mut rt_r = [0.0_f64; BLOCK_FRAMES];
            let mut off_l = [0.0_f64; BLOCK_FRAMES];
            let mut off_r = [0.0_f64; BLOCK_FRAMES];

            for pair in splits.windows(2) {
                rt.process_range(&in_l, &in_r, &mut rt_l, &mut rt_r, pair[0], pair[1]);
            }
            offline.process_range(&in_l, &in_r, &mut off_l, &mut off_r, 0, BLOCK_FRAMES);

            for i in 0..BLOCK_FRAMES {
                max_diff = max_diff
                    .max((rt_l[i] - off_l[i]).abs())
                    .max((rt_r[i] - off_r[i]).abs());
            }
        }
        assert!(max_diff <= 1e-6, "rt_vs_offline max_diff={max_diff}");
    }

    #[test]
    fn process_range_is_zero_allocation_in_settled_and_ramping_paths() {
        let sr = 48_000.0;
        let mut limiter = SoftLimiter::new_with_sample_rate(
            SoftLimiterParams {
                threshold_db: -6.0,
                drive_db: 8.0,
                output_gain_db: -0.5,
            },
            sr,
        );
        let (in_l, in_r) = make_stereo_signal(sr, 0);
        let mut out_l = [0.0_f64; BLOCK_FRAMES];
        let mut out_r = [0.0_f64; BLOCK_FRAMES];

        assert_no_alloc(|| {
            limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
            limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 64, 64);
            limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 80, 40);

            assert!(limiter.set_float_param_by_hash(HASH_THRESHOLD_DB, -12.0));
            assert!(limiter.set_float_param_by_hash(HASH_DRIVE_DB, 18.0));
            assert!(limiter.set_float_param_by_hash(HASH_OUTPUT_GAIN_DB, -2.5));
            for _ in 0..8 {
                limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, 64);
                limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 64, BLOCK_FRAMES);
            }
        });

        assert!(out_l.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(out_r.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
        assert!(limiter.gain_reduction_db().is_finite());
        assert!(limiter.gain_reduction_db() <= 0.0);
    }

    #[test]
    fn sanitizes_non_finite_and_bounds_ceiling() {
        let mut limiter = SoftLimiter::with_ceiling_and_sample_rate(
            SoftLimiterParams {
                threshold_db: -3.0,
                drive_db: 18.0,
                output_gain_db: 6.0,
            },
            0.5,
            48_000.0,
        );
        let mut in_l = [100.0_f64; BLOCK_FRAMES];
        let mut in_r = [-100.0_f64; BLOCK_FRAMES];
        in_l[0] = f64::NAN;
        in_r[0] = f64::INFINITY;
        in_l[1] = f64::NEG_INFINITY;
        in_r[1] = f64::NAN;
        let mut out_l = [0.0_f64; BLOCK_FRAMES];
        let mut out_r = [0.0_f64; BLOCK_FRAMES];

        limiter.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);

        assert_eq!(out_l[0], 0.0);
        assert_eq!(out_r[0], 0.0);
        assert_eq!(out_l[1], 0.0);
        assert_eq!(out_r[1], 0.0);
        assert!(out_l.iter().all(|s| s.is_finite() && s.abs() <= 0.5));
        assert!(out_r.iter().all(|s| s.is_finite() && s.abs() <= 0.5));
        assert!(limiter.gain_reduction_db().is_finite());
        assert!(limiter.gain_reduction_db() <= 0.0);
    }
}
