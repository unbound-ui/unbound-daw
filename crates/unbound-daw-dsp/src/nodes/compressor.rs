use crate::BLOCK_FRAMES;
use crate::nodes::db_to_linear;
use crate::smoother::{ParamSmoother, flush_denormal, param_key_hash};

const HASH_THRESHOLD_DB: u64 = param_key_hash("threshold_db");
const HASH_RATIO: u64 = param_key_hash("ratio");
const HASH_KNEE_DB: u64 = param_key_hash("knee_db");
const HASH_ATTACK_MS: u64 = param_key_hash("attack_ms");
const HASH_RELEASE_MS: u64 = param_key_hash("release_ms");
const HASH_MAKEUP_GAIN_DB: u64 = param_key_hash("makeup_gain_db");
const HASH_MIX: u64 = param_key_hash("mix");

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

impl Compressor {
    pub fn new(params: CompressorParams, sample_rate_hz: f64) -> Self {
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

    pub const fn gain_reduction_db(&self) -> f32 {
        self.last_gain_reduction_db
    }

    pub fn set_float_param_by_hash(&mut self, param_hash: u64, value: f64) -> bool {
        if !value.is_finite() {
            return false;
        }
        match param_hash {
            HASH_THRESHOLD_DB => {
                self.threshold_db.set_target(value.clamp(-48.0, 0.0));
                true
            }
            HASH_RATIO => {
                self.ratio.set_target(value.clamp(1.0, 20.0));
                true
            }
            HASH_KNEE_DB => {
                self.knee_db.set_target(value.clamp(0.0, 12.0));
                true
            }
            HASH_ATTACK_MS => {
                self.attack_ms = value.clamp(0.5, 200.0);
                true
            }
            HASH_RELEASE_MS => {
                self.release_ms = value.clamp(10.0, 1_000.0);
                true
            }
            HASH_MAKEUP_GAIN_DB => {
                self.makeup_linear
                    .set_target(db_to_linear(value.clamp(-12.0, 24.0)));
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
            let reduction_db = compute_gain_reduction_db(over_db, ratio, knee_db);
            if reduction_db > max_reduction_db {
                max_reduction_db = reduction_db;
            }
            let gain = 10.0_f64.powf(-reduction_db / 20.0) * makeup;

            let wet_l = xl * gain;
            let wet_r = xr * gain;
            out_l[i] = xl * dry + wet_l * mix;
            out_r[i] = xr * dry + wet_r * mix;
        }
        self.last_gain_reduction_db = -(max_reduction_db as f32);
    }
}

fn compute_gain_reduction_db(over_db: f64, ratio: f64, knee_db: f64) -> f64 {
    let slope = 1.0 - 1.0 / ratio.max(1.0);
    if knee_db <= 1e-6 {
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
    }
}
