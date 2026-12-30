use crate::BLOCK_FRAMES;
use crate::nodes::db_to_linear;
use crate::smoother::{ParamSmoother, param_key_hash};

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
    threshold_smoother: ParamSmoother,
    drive_smoother: ParamSmoother,
    output_gain_smoother: ParamSmoother,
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
            threshold_smoother: ParamSmoother::new(threshold_linear, 8.0, sample_rate_hz),
            drive_smoother: ParamSmoother::new(drive_linear, 8.0, sample_rate_hz),
            output_gain_smoother: ParamSmoother::new(output_gain_linear, 8.0, sample_rate_hz),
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
        let ceiling = self.hard_ceiling;
        let mut min_gr_db = 0.0_f64;
        for i in start..end {
            let threshold = self.threshold_smoother.next().max(1e-4);
            let drive = self.drive_smoother.next().max(1.0);
            let out_gain = self.output_gain_smoother.next();
            let ol = Self::shape_sample(in_l[i], threshold, drive, out_gain, ceiling);
            let or = Self::shape_sample(in_r[i], threshold, drive, out_gain, ceiling);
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
