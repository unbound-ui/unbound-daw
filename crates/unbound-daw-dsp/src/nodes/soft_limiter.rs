use crate::BLOCK_FRAMES;
use crate::nodes::db_to_linear;

#[derive(Debug, Clone, Copy)]
pub struct SoftLimiterParams {
    pub threshold_db: f64,
    pub drive_db: f64,
    pub output_gain_db: f64,
}

#[derive(Debug, Clone)]
pub struct SoftLimiter {
    threshold_linear: f64,
    drive_linear: f64,
    output_gain_linear: f64,
    hard_ceiling: f64,
}

impl SoftLimiter {
    pub fn new(params: SoftLimiterParams) -> Self {
        Self::with_ceiling(params, 1.0)
    }

    pub fn with_ceiling(params: SoftLimiterParams, hard_ceiling: f64) -> Self {
        let threshold_linear = db_to_linear(params.threshold_db.clamp(-36.0, 0.0)).max(1e-4);
        let drive_linear = db_to_linear(params.drive_db.clamp(0.0, 24.0)).max(1.0);
        let output_gain_linear = db_to_linear(params.output_gain_db.clamp(-24.0, 6.0));
        Self {
            threshold_linear,
            drive_linear,
            output_gain_linear,
            hard_ceiling: hard_ceiling.clamp(0.1, 1.0),
        }
    }

    pub fn process_sample(&self, input: f64) -> f64 {
        if !input.is_finite() {
            return 0.0;
        }
        let driven = input * self.drive_linear;
        let saturated = self.threshold_linear * (driven / self.threshold_linear).tanh();
        let scaled = saturated * self.output_gain_linear;
        scaled.clamp(-self.hard_ceiling, self.hard_ceiling)
    }

    pub fn process_range(
        &self,
        in_l: &[f64; BLOCK_FRAMES],
        in_r: &[f64; BLOCK_FRAMES],
        out_l: &mut [f64; BLOCK_FRAMES],
        out_r: &mut [f64; BLOCK_FRAMES],
        start: usize,
        end: usize,
    ) {
        for i in start..end {
            out_l[i] = self.process_sample(in_l[i]);
            out_r[i] = self.process_sample(in_r[i]);
        }
    }
}
