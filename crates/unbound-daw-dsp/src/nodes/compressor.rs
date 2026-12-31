use crate::BLOCK_FRAMES;
use crate::nodes::db_to_linear;
use crate::simd_kernels::block_smoother::{
    BranchlessBlockSmoother, SIMD_LANE_WIDTH, fill_ramp_buffer,
};
use crate::smoother::{flush_denormal, param_key_hash};

const HASH_THRESHOLD_DB: u64 = param_key_hash("threshold_db");
const HASH_RATIO: u64 = param_key_hash("ratio");
const HASH_KNEE_DB: u64 = param_key_hash("knee_db");
const HASH_ATTACK_MS: u64 = param_key_hash("attack_ms");
const HASH_RELEASE_MS: u64 = param_key_hash("release_ms");
const HASH_MAKEUP_GAIN_DB: u64 = param_key_hash("makeup_gain_db");
const HASH_MIX: u64 = param_key_hash("mix");

const LN_10_OVER_20: f64 = std::f64::consts::LN_10 / 20.0;
const SMOOTH_TAU_MS: f64 = 8.0;
const MIN_THRESHOLD_DB: f64 = -48.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 12.0;
const MIN_ATTACK_MS: f64 = 0.5;
const MAX_ATTACK_MS: f64 = 200.0;
const MIN_RELEASE_MS: f64 = 10.0;
const MAX_RELEASE_MS: f64 = 1_000.0;
const MIN_MAKEUP_GAIN_DB: f64 = -12.0;
const MAX_MAKEUP_GAIN_DB: f64 = 24.0;
const RMS_WINDOW_SEC: f64 = 0.005;

#[inline]
fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[inline]
fn time_ms_to_coef(ms: f64, sample_rate_hz: f64) -> f64 {
    (-1.0 / (ms * 0.001 * sample_rate_hz).max(1.0)).exp()
}

#[inline]
fn compute_gain_reduction_db_fast(
    over_db: f64,
    slope: f64,
    knee_db: f64,
    half_knee: f64,
    inv_two_knee: f64,
) -> f64 {
    if knee_db <= 1e-6 {
        if over_db > 0.0 { over_db * slope } else { 0.0 }
    } else if over_db <= -half_knee {
        0.0
    } else if over_db >= half_knee {
        over_db * slope
    } else {
        let x = over_db + half_knee;
        (x * x * inv_two_knee) * slope
    }
}

#[inline]
fn fill_detector_inputs(
    src_l: &[f64],
    src_r: &[f64],
    peak_buf: &mut [f64],
    inst_sq_buf: &mut [f64],
) {
    let (sl_chunks, sl_rem) = src_l.as_chunks::<SIMD_LANE_WIDTH>();
    let (sr_chunks, sr_rem) = src_r.as_chunks::<SIMD_LANE_WIDTH>();
    let (pk_chunks, pk_rem) = peak_buf.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (sq_chunks, sq_rem) = inst_sq_buf.as_chunks_mut::<SIMD_LANE_WIDTH>();

    for (((sl, sr), pk), sq) in sl_chunks
        .iter()
        .zip(sr_chunks.iter())
        .zip(pk_chunks.iter_mut())
        .zip(sq_chunks.iter_mut())
    {
        for lane in 0..SIMD_LANE_WIDTH {
            let xl = sanitize_sample(sl[lane]);
            let xr = sanitize_sample(sr[lane]);
            pk[lane] = xl.abs().max(xr.abs());
            sq[lane] = 0.5 * (xl * xl + xr * xr);
        }
    }

    for (((&sl, &sr), pk), sq) in sl_rem
        .iter()
        .zip(sr_rem.iter())
        .zip(pk_rem.iter_mut())
        .zip(sq_rem.iter_mut())
    {
        let xl = sanitize_sample(sl);
        let xr = sanitize_sample(sr);
        *pk = xl.abs().max(xr.abs());
        *sq = 0.5 * (xl * xl + xr * xr);
    }
}

#[inline]
fn apply_gain_stereo(
    src_l: &[f64],
    src_r: &[f64],
    gains: &[f64],
    dst_l: &mut [f64],
    dst_r: &mut [f64],
) {
    let (sl_chunks, sl_rem) = src_l.as_chunks::<SIMD_LANE_WIDTH>();
    let (sr_chunks, sr_rem) = src_r.as_chunks::<SIMD_LANE_WIDTH>();
    let (g_chunks, g_rem) = gains.as_chunks::<SIMD_LANE_WIDTH>();
    let (dl_chunks, dl_rem) = dst_l.as_chunks_mut::<SIMD_LANE_WIDTH>();
    let (dr_chunks, dr_rem) = dst_r.as_chunks_mut::<SIMD_LANE_WIDTH>();

    for ((((sl, sr), g), dl), dr) in sl_chunks
        .iter()
        .zip(sr_chunks.iter())
        .zip(g_chunks.iter())
        .zip(dl_chunks.iter_mut())
        .zip(dr_chunks.iter_mut())
    {
        for lane in 0..SIMD_LANE_WIDTH {
            let xl = sanitize_sample(sl[lane]);
            let xr = sanitize_sample(sr[lane]);
            let total_gain = g[lane];
            dl[lane] = flush_denormal(xl * total_gain);
            dr[lane] = flush_denormal(xr * total_gain);
        }
    }

    for ((((&sl, &sr), &g), dl), dr) in sl_rem
        .iter()
        .zip(sr_rem.iter())
        .zip(g_rem.iter())
        .zip(dl_rem.iter_mut())
        .zip(dr_rem.iter_mut())
    {
        let xl = sanitize_sample(sl);
        let xr = sanitize_sample(sr);
        *dl = flush_denormal(xl * g);
        *dr = flush_denormal(xr * g);
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CompressorParams {
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub makeup_gain_db: f64,
    pub mix: f64,
}

impl Default for CompressorParams {
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 4.0,
            knee_db: 6.0,
            attack_ms: 10.0,
            release_ms: 120.0,
            makeup_gain_db: 0.0,
            mix: 1.0,
        }
    }
}

#[derive(Debug, Clone)]
pub struct Compressor {
    sample_rate_hz: f64,
    threshold_db: BranchlessBlockSmoother,
    ratio: BranchlessBlockSmoother,
    knee_db: BranchlessBlockSmoother,
    attack_ms: f64,
    release_ms: f64,
    attack_coef: f64,
    release_coef: f64,
    rms_coef: f64,
    makeup_linear: BranchlessBlockSmoother,
    mix: BranchlessBlockSmoother,
    env_db: f64,
    rms_sq: f64,
    last_gain_reduction_db: f32,
}

impl Compressor {
    pub fn new(params: CompressorParams, sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
            sample_rate_hz
        } else {
            48_000.0
        };
        let attack_ms = params.attack_ms.clamp(MIN_ATTACK_MS, MAX_ATTACK_MS);
        let release_ms = params.release_ms.clamp(MIN_RELEASE_MS, MAX_RELEASE_MS);
        Self {
            sample_rate_hz: sr,
            threshold_db: BranchlessBlockSmoother::new(
                params
                    .threshold_db
                    .clamp(MIN_THRESHOLD_DB, MAX_THRESHOLD_DB),
                SMOOTH_TAU_MS,
                sr,
            ),
            ratio: BranchlessBlockSmoother::new(
                params.ratio.clamp(MIN_RATIO, MAX_RATIO),
                SMOOTH_TAU_MS,
                sr,
            ),
            knee_db: BranchlessBlockSmoother::new(
                params.knee_db.clamp(MIN_KNEE_DB, MAX_KNEE_DB),
                SMOOTH_TAU_MS,
                sr,
            ),
            attack_ms,
            release_ms,
            attack_coef: time_ms_to_coef(attack_ms, sr),
            release_coef: time_ms_to_coef(release_ms, sr),
            rms_coef: (-1.0 / (RMS_WINDOW_SEC * sr).max(1.0)).exp(),
            makeup_linear: BranchlessBlockSmoother::new(
                db_to_linear(
                    params
                        .makeup_gain_db
                        .clamp(MIN_MAKEUP_GAIN_DB, MAX_MAKEUP_GAIN_DB),
                ),
                SMOOTH_TAU_MS,
                sr,
            ),
            mix: BranchlessBlockSmoother::new(params.mix.clamp(0.0, 1.0), SMOOTH_TAU_MS, sr),
            env_db: -96.0,
            rms_sq: 0.0,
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
                self.threshold_db
                    .set_target(value.clamp(MIN_THRESHOLD_DB, MAX_THRESHOLD_DB));
                true
            }
            HASH_RATIO => {
                self.ratio.set_target(value.clamp(MIN_RATIO, MAX_RATIO));
                true
            }
            HASH_KNEE_DB => {
                self.knee_db
                    .set_target(value.clamp(MIN_KNEE_DB, MAX_KNEE_DB));
                true
            }
            HASH_ATTACK_MS => {
                let clamped = value.clamp(MIN_ATTACK_MS, MAX_ATTACK_MS);
                if (clamped - self.attack_ms).abs() > 1e-12 {
                    self.attack_ms = clamped;
                    self.attack_coef = time_ms_to_coef(clamped, self.sample_rate_hz);
                }
                true
            }
            HASH_RELEASE_MS => {
                let clamped = value.clamp(MIN_RELEASE_MS, MAX_RELEASE_MS);
                if (clamped - self.release_ms).abs() > 1e-12 {
                    self.release_ms = clamped;
                    self.release_coef = time_ms_to_coef(clamped, self.sample_rate_hz);
                }
                true
            }
            HASH_MAKEUP_GAIN_DB => {
                self.makeup_linear.set_target(db_to_linear(
                    value.clamp(MIN_MAKEUP_GAIN_DB, MAX_MAKEUP_GAIN_DB),
                ));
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
        let start = start.min(BLOCK_FRAMES);
        let end = end.min(BLOCK_FRAMES);
        if start >= end {
            self.last_gain_reduction_db = 0.0;
            return;
        }
        let len = end - start;
        let src_l = &in_l[start..end];
        let src_r = &in_r[start..end];
        let dst_l = &mut out_l[start..end];
        let dst_r = &mut out_r[start..end];

        let mut peak_buf = [0.0_f64; BLOCK_FRAMES];
        let mut inst_sq_buf = [0.0_f64; BLOCK_FRAMES];
        let mut gain_buf = [0.0_f64; BLOCK_FRAMES];
        fill_detector_inputs(src_l, src_r, &mut peak_buf[..len], &mut inst_sq_buf[..len]);

        let attack_coef = self.attack_coef;
        let release_coef = self.release_coef;
        let rms_coef = self.rms_coef;
        let one_minus_rms = 1.0 - rms_coef;
        let mut rms_sq = self.rms_sq;
        let mut env_db = self.env_db;
        let mut max_reduction_db = 0.0_f64;

        let settled = self.threshold_db.is_settled()
            && self.ratio.is_settled()
            && self.knee_db.is_settled()
            && self.makeup_linear.is_settled()
            && self.mix.is_settled();

        if settled {
            let threshold_db = self.threshold_db.target();
            let ratio = self.ratio.target().max(MIN_RATIO);
            let slope = 1.0 - 1.0 / ratio;
            let knee_db = self.knee_db.target().max(0.0);
            let half_knee = 0.5 * knee_db;
            let inv_two_knee = if knee_db > 1e-6 {
                1.0 / (2.0 * knee_db)
            } else {
                0.0
            };
            let makeup = self.makeup_linear.target();
            let mix = self.mix.target();
            let dry = 1.0 - mix;
            let makeup_total_gain = dry + makeup * mix;

            for i in 0..len {
                rms_sq = flush_denormal(rms_coef * rms_sq + one_minus_rms * inst_sq_buf[i]);
                let detector = 0.65 * peak_buf[i] + 0.35 * rms_sq.sqrt();
                let level_db = if detector > 1e-6 {
                    20.0 * detector.log10()
                } else {
                    -120.0
                };
                let coef = if level_db > env_db {
                    attack_coef
                } else {
                    release_coef
                };
                env_db = coef * env_db + (1.0 - coef) * level_db;

                let over_db = env_db - threshold_db;
                let reduction_db = compute_gain_reduction_db_fast(
                    over_db,
                    slope,
                    knee_db,
                    half_knee,
                    inv_two_knee,
                );
                if reduction_db > max_reduction_db {
                    max_reduction_db = reduction_db;
                }
                gain_buf[i] = if reduction_db == 0.0 {
                    makeup_total_gain
                } else {
                    let gain = makeup * (-reduction_db * LN_10_OVER_20).exp();
                    dry + gain * mix
                };
            }
        } else {
            let mut thr_buf = [0.0_f64; BLOCK_FRAMES];
            let mut ratio_buf = [0.0_f64; BLOCK_FRAMES];
            let mut knee_buf = [0.0_f64; BLOCK_FRAMES];
            let mut makeup_buf = [0.0_f64; BLOCK_FRAMES];
            let mut mix_buf = [0.0_f64; BLOCK_FRAMES];

            let thr_ramp = self.threshold_db.advance_block(len);
            let ratio_ramp = self.ratio.advance_block(len);
            let knee_ramp = self.knee_db.advance_block(len);
            let makeup_ramp = self.makeup_linear.advance_block(len);
            let mix_ramp = self.mix.advance_block(len);

            fill_ramp_buffer(&mut thr_buf[..len], thr_ramp);
            fill_ramp_buffer(&mut ratio_buf[..len], ratio_ramp);
            fill_ramp_buffer(&mut knee_buf[..len], knee_ramp);
            fill_ramp_buffer(&mut makeup_buf[..len], makeup_ramp);
            fill_ramp_buffer(&mut mix_buf[..len], mix_ramp);

            for i in 0..len {
                let threshold_db = thr_buf[i];
                let ratio = ratio_buf[i].max(MIN_RATIO);
                let slope = 1.0 - 1.0 / ratio;
                let knee_db = knee_buf[i].max(0.0);
                let half_knee = 0.5 * knee_db;
                let inv_two_knee = if knee_db > 1e-6 {
                    1.0 / (2.0 * knee_db)
                } else {
                    0.0
                };
                let makeup = makeup_buf[i];
                let mix = mix_buf[i];
                let dry = 1.0 - mix;

                rms_sq = flush_denormal(rms_coef * rms_sq + one_minus_rms * inst_sq_buf[i]);
                let detector = 0.65 * peak_buf[i] + 0.35 * rms_sq.sqrt();
                let level_db = if detector > 1e-6 {
                    20.0 * detector.log10()
                } else {
                    -120.0
                };
                let coef = if level_db > env_db {
                    attack_coef
                } else {
                    release_coef
                };
                env_db = coef * env_db + (1.0 - coef) * level_db;

                let over_db = env_db - threshold_db;
                let reduction_db = compute_gain_reduction_db_fast(
                    over_db,
                    slope,
                    knee_db,
                    half_knee,
                    inv_two_knee,
                );
                if reduction_db > max_reduction_db {
                    max_reduction_db = reduction_db;
                }
                gain_buf[i] = if reduction_db == 0.0 {
                    dry + makeup * mix
                } else {
                    let gain = makeup * (-reduction_db * LN_10_OVER_20).exp();
                    dry + gain * mix
                };
            }
        }

        self.rms_sq = rms_sq;
        self.env_db = env_db;
        apply_gain_stereo(src_l, src_r, &gain_buf[..len], dst_l, dst_r);
        self.last_gain_reduction_db = -(max_reduction_db as f32);
    }
}

#[cfg(test)]
mod tests {
    use std::f64::consts::PI;

    use assert_no_alloc::assert_no_alloc;

    use crate::smoother::ParamSmoother;

    use super::*;

    struct ScalarReferenceCompressor {
        sample_rate_hz: f64,
        threshold_db: ParamSmoother,
        ratio: ParamSmoother,
        knee_db: ParamSmoother,
        attack_ms: f64,
        release_ms: f64,
        makeup_linear: ParamSmoother,
        mix: ParamSmoother,
        env_db: f64,
        rms_sq: f64,
        last_gain_reduction_db: f32,
    }

    impl ScalarReferenceCompressor {
        fn new(params: CompressorParams, sample_rate_hz: f64) -> Self {
            Self {
                sample_rate_hz,
                threshold_db: ParamSmoother::new(
                    params.threshold_db.clamp(-48.0, 0.0),
                    8.0,
                    sample_rate_hz,
                ),
                ratio: ParamSmoother::new(params.ratio.clamp(1.0, 20.0), 8.0, sample_rate_hz),
                knee_db: ParamSmoother::new(params.knee_db.clamp(0.0, 12.0), 8.0, sample_rate_hz),
                attack_ms: params.attack_ms.clamp(0.5, 200.0),
                release_ms: params.release_ms.clamp(10.0, 1_000.0),
                makeup_linear: ParamSmoother::new(
                    db_to_linear(params.makeup_gain_db.clamp(-12.0, 24.0)),
                    8.0,
                    sample_rate_hz,
                ),
                mix: ParamSmoother::new(params.mix.clamp(0.0, 1.0), 8.0, sample_rate_hz),
                env_db: -96.0,
                rms_sq: 0.0,
                last_gain_reduction_db: 0.0,
            }
        }

        fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) {
            match param_hash {
                HASH_THRESHOLD_DB => self.threshold_db.set_target(value.clamp(-48.0, 0.0)),
                HASH_RATIO => self.ratio.set_target(value.clamp(1.0, 20.0)),
                HASH_KNEE_DB => self.knee_db.set_target(value.clamp(0.0, 12.0)),
                HASH_ATTACK_MS => self.attack_ms = value.clamp(0.5, 200.0),
                HASH_RELEASE_MS => self.release_ms = value.clamp(10.0, 1_000.0),
                HASH_MAKEUP_GAIN_DB => self
                    .makeup_linear
                    .set_target(db_to_linear(value.clamp(-12.0, 24.0))),
                HASH_MIX => self.mix.set_target(value.clamp(0.0, 1.0)),
                _ => {}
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
            let attack_coef = (-1.0 / (self.attack_ms.max(0.5) * 0.001 * sr).max(1.0)).exp();
            let release_coef = (-1.0 / (self.release_ms.max(10.0) * 0.001 * sr).max(1.0)).exp();
            let rms_coef = (-1.0 / (0.005 * sr).max(1.0)).exp();
            let mut max_reduction_db = 0.0_f64;

            for i in start..end {
                let threshold_db = self.threshold_db.next();
                let ratio = self.ratio.next().max(1.0);
                let knee_db = self.knee_db.next().max(0.0);
                let makeup = self.makeup_linear.next();
                let mix = self.mix.next();
                let dry = 1.0 - mix;

                let xl = in_l[i];
                let xr = in_r[i];
                let peak = xl.abs().max(xr.abs());
                let inst_sq = 0.5 * (xl * xl + xr * xr);
                self.rms_sq = flush_denormal(rms_coef * self.rms_sq + (1.0 - rms_coef) * inst_sq);
                let detector = 0.65 * peak + 0.35 * self.rms_sq.sqrt();
                let level_db = if detector > 1e-6 {
                    20.0 * detector.log10()
                } else {
                    -120.0
                };
                let coef = if level_db > self.env_db {
                    attack_coef
                } else {
                    release_coef
                };
                self.env_db = coef * self.env_db + (1.0 - coef) * level_db;

                let over_db = self.env_db - threshold_db;
                let slope = 1.0 - 1.0 / ratio.max(1.0);
                let reduction_db = if knee_db <= 1e-6 {
                    if over_db > 0.0 { over_db * slope } else { 0.0 }
                } else {
                    let half_knee = 0.5 * knee_db;
                    if over_db <= -half_knee {
                        0.0
                    } else if over_db >= half_knee {
                        over_db * slope
                    } else {
                        let x = over_db + half_knee;
                        (x * x / (2.0 * knee_db)) * slope
                    }
                };
                if reduction_db > max_reduction_db {
                    max_reduction_db = reduction_db;
                }
                let gain = 10.0_f64.powf(-reduction_db / 20.0) * makeup;
                out_l[i] = xl * dry + (xl * gain) * mix;
                out_r[i] = xr * dry + (xr * gain) * mix;
            }
            self.last_gain_reduction_db = -(max_reduction_db as f32);
        }
    }

    #[test]
    fn settled_and_ramping_match_scalar_reference_within_1e_6() {
        let sr = 48_000.0;
        let params = CompressorParams {
            threshold_db: -18.0,
            ratio: 4.0,
            knee_db: 6.0,
            attack_ms: 8.0,
            release_ms: 90.0,
            makeup_gain_db: 3.0,
            mix: 0.75,
        };
        let mut scalar = ScalarReferenceCompressor::new(params, sr);
        let mut simd = Compressor::new(params, sr);

        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        let mut max_diff = 0.0_f64;
        let mut max_gr_diff = 0.0_f32;

        for block in 0..24 {
            if block == 6 {
                scalar.set_float_param_by_hash(HASH_THRESHOLD_DB, -28.0);
                scalar.set_float_param_by_hash(HASH_RATIO, 8.0);
                scalar.set_float_param_by_hash(HASH_KNEE_DB, 0.0);
                scalar.set_float_param_by_hash(HASH_ATTACK_MS, 2.0);
                scalar.set_float_param_by_hash(HASH_RELEASE_MS, 60.0);
                scalar.set_float_param_by_hash(HASH_MAKEUP_GAIN_DB, 6.0);
                scalar.set_float_param_by_hash(HASH_MIX, 1.0);

                assert!(simd.set_float_param_by_hash(HASH_THRESHOLD_DB, -28.0));
                assert!(simd.set_float_param_by_hash(HASH_RATIO, 8.0));
                assert!(simd.set_float_param_by_hash(HASH_KNEE_DB, 0.0));
                assert!(simd.set_float_param_by_hash(HASH_ATTACK_MS, 2.0));
                assert!(simd.set_float_param_by_hash(HASH_RELEASE_MS, 60.0));
                assert!(simd.set_float_param_by_hash(HASH_MAKEUP_GAIN_DB, 6.0));
                assert!(simd.set_float_param_by_hash(HASH_MIX, 1.0));
            }
            for i in 0..BLOCK_FRAMES {
                let n = (block * BLOCK_FRAMES + i) as f64 / sr;
                let env = if (block % 4) < 2 { 0.85 } else { 0.05 };
                in_l[i] = env * (2.0 * PI * 220.0 * n).sin();
                in_r[i] = env * (2.0 * PI * 330.0 * n).cos();
            }

            let mut s_l = [0.0_f64; BLOCK_FRAMES];
            let mut s_r = [0.0_f64; BLOCK_FRAMES];
            let mut v_l = [0.0_f64; BLOCK_FRAMES];
            let mut v_r = [0.0_f64; BLOCK_FRAMES];
            let (start, end) = if block == 10 {
                (5, 42)
            } else {
                (0, BLOCK_FRAMES)
            };

            scalar.process_range(&in_l, &in_r, &mut s_l, &mut s_r, start, end);
            assert_no_alloc(|| {
                simd.process_range(&in_l, &in_r, &mut v_l, &mut v_r, start, end);
            });

            for i in start..end {
                max_diff = max_diff
                    .max((s_l[i] - v_l[i]).abs())
                    .max((s_r[i] - v_r[i]).abs());
            }
            max_gr_diff =
                max_gr_diff.max((scalar.last_gain_reduction_db - simd.gain_reduction_db()).abs());
        }

        assert!(max_diff <= 1e-6, "max_diff={max_diff}");
        assert!(max_gr_diff <= 1e-5, "max_gr_diff={max_gr_diff}");
    }

    #[test]
    fn non_finite_inputs_and_empty_range_are_sanitized() {
        let mut comp = Compressor::new(CompressorParams::default(), 48_000.0);
        let mut in_l = [0.0_f64; BLOCK_FRAMES];
        let mut in_r = [0.0_f64; BLOCK_FRAMES];
        in_l[0] = f64::NAN;
        in_l[1] = f64::INFINITY;
        in_r[2] = f64::NEG_INFINITY;
        let mut out_l = [0.0_f64; BLOCK_FRAMES];
        let mut out_r = [0.0_f64; BLOCK_FRAMES];

        assert_no_alloc(|| {
            comp.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
        });
        for i in 0..BLOCK_FRAMES {
            assert!(out_l[i].is_finite());
            assert!(out_r[i].is_finite());
        }

        assert_no_alloc(|| {
            comp.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 16, 8);
        });
        assert_eq!(comp.gain_reduction_db(), 0.0);
    }
}
