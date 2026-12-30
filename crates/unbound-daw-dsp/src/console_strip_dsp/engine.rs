use std::f64::consts::PI;

use crate::smoother::{ParamSmoother, flush_denormal};

use super::config::{
    ConsoleSignalOrder, ConsoleStripConfig, ConsoleStripTelemetry, ORDER_CROSSFADE_FRAMES,
};
use super::crosstalk::{BusCrosstalkProcessor, ChannelToleranceProfile};
use super::dynamics::DynamicsProcessor;
use super::error::{ConsoleStripError, validate_sample_rate};
use super::filters_eq::{ConsoleEqProcessor, ConsoleFilterSection};
use super::transformer::ConsoleTransformer;

#[derive(Debug, Clone)]
pub struct ConsoleStripOfflineOutput {
    pub left: Vec<f64>,
    pub right: Vec<f64>,
    pub telemetry: ConsoleStripTelemetry,
}

#[derive(Debug, Clone)]
pub struct ConsoleStripEngine {
    sample_rate_hz: f64,
    config: ConsoleStripConfig,
    tolerance: ChannelToleranceProfile,
    transformer: ConsoleTransformer,
    filters: ConsoleFilterSection,
    eq_primary: ConsoleEqProcessor,
    dynamics_primary: DynamicsProcessor,
    eq_fade_out: ConsoleEqProcessor,
    dynamics_fade_out: DynamicsProcessor,
    active_order: ConsoleSignalOrder,
    fade_out_order: ConsoleSignalOrder,
    order_crossfade_remaining: usize,
    bypass_crossfade_remaining: usize,
    bypass_target: bool,
    crosstalk: BusCrosstalkProcessor,
    output_trim_smoother: ParamSmoother,
    input_peak_lin: [f64; 2],
    output_peak_lin: [f64; 2],
    input_vu_lin: [f64; 2],
    output_vu_lin: [f64; 2],
    vu_alpha: f64,
    peak_gr_db: f64,
    last_gr_db: f64,
    last_gate_gr_db: f64,
}

impl ConsoleStripEngine {
    pub fn new(config: ConsoleStripConfig, sample_rate_hz: f64) -> Result<Self, ConsoleStripError> {
        let sr = validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let tolerance =
            ChannelToleranceProfile::derive(config.seed, config.crosstalk.tolerance_drift_enabled);
        let transformer = ConsoleTransformer::new(config.topology, config.transformer, sr);
        let filters = ConsoleFilterSection::new(config.filters, sr);
        let eq_primary = ConsoleEqProcessor::new(config.eq, tolerance.eq_freq_scale, sr);
        let dynamics_primary = DynamicsProcessor::new(config.dynamics, sr);
        let eq_fade_out = eq_primary;
        let dynamics_fade_out = dynamics_primary;
        let crosstalk = BusCrosstalkProcessor::new(config.crosstalk, sr);
        let output_trim_smoother = ParamSmoother::new(db_to_linear(config.output_trim_db), 8.0, sr);
        let vu_alpha = (1.0 - (-1.0 / (0.120 * sr)).exp()).clamp(1e-6, 1.0);

        Ok(Self {
            sample_rate_hz: sr,
            config,
            tolerance,
            transformer,
            filters,
            eq_primary,
            dynamics_primary,
            eq_fade_out,
            dynamics_fade_out,
            active_order: config.signal_order,
            fade_out_order: config.signal_order,
            order_crossfade_remaining: 0,
            bypass_crossfade_remaining: 0,
            bypass_target: config.bypass,
            crosstalk,
            output_trim_smoother,
            input_peak_lin: [0.0; 2],
            output_peak_lin: [0.0; 2],
            input_vu_lin: [0.0; 2],
            output_vu_lin: [0.0; 2],
            vu_alpha,
            peak_gr_db: 0.0,
            last_gr_db: 0.0,
            last_gate_gr_db: 0.0,
        })
    }

    pub fn set_config(&mut self, config: ConsoleStripConfig) -> Result<(), ConsoleStripError> {
        config.validate()?;

        if config.signal_order != self.active_order {
            self.eq_fade_out = self.eq_primary;
            self.dynamics_fade_out = self.dynamics_primary;
            self.fade_out_order = self.active_order;
            self.active_order = config.signal_order;
            self.order_crossfade_remaining = ORDER_CROSSFADE_FRAMES;
        }

        if config.bypass != self.bypass_target {
            self.bypass_target = config.bypass;
            self.bypass_crossfade_remaining = ORDER_CROSSFADE_FRAMES;
        }

        let tolerance_changed = config.seed != self.config.seed
            || config.crosstalk.tolerance_drift_enabled
                != self.config.crosstalk.tolerance_drift_enabled;
        if tolerance_changed {
            self.tolerance = ChannelToleranceProfile::derive(
                config.seed,
                config.crosstalk.tolerance_drift_enabled,
            );
        }

        self.transformer.update(config.topology, config.transformer);
        self.filters.update(config.filters);
        self.eq_primary
            .update(config.eq, self.tolerance.eq_freq_scale);
        self.dynamics_primary.update(config.dynamics);
        self.crosstalk.update(config.crosstalk);
        self.output_trim_smoother
            .set_target(db_to_linear(config.output_trim_db));
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.transformer.reset();
        self.filters.reset();
        self.eq_primary.reset();
        self.dynamics_primary.reset();
        self.eq_fade_out.reset();
        self.dynamics_fade_out.reset();
        self.crosstalk.reset();
        self.order_crossfade_remaining = 0;
        self.bypass_crossfade_remaining = 0;
        self.input_peak_lin = [0.0; 2];
        self.output_peak_lin = [0.0; 2];
        self.input_vu_lin = [0.0; 2];
        self.output_vu_lin = [0.0; 2];
        self.peak_gr_db = 0.0;
        self.last_gr_db = 0.0;
        self.last_gate_gr_db = 0.0;
    }

    pub const fn config(&self) -> &ConsoleStripConfig {
        &self.config
    }

    pub const fn sample_rate_hz(&self) -> f64 {
        self.sample_rate_hz
    }

    pub const fn latency_samples(&self) -> usize {
        self.transformer.latency_samples()
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);

        self.input_peak_lin[0] = self.input_peak_lin[0].max(dry_l.abs());
        self.input_peak_lin[1] = self.input_peak_lin[1].max(dry_r.abs());
        self.input_vu_lin[0] = flush_denormal(
            self.input_vu_lin[0] + self.vu_alpha * (dry_l.abs() - self.input_vu_lin[0]),
        );
        self.input_vu_lin[1] = flush_denormal(
            self.input_vu_lin[1] + self.vu_alpha * (dry_r.abs() - self.input_vu_lin[1]),
        );

        let out_trim = self.output_trim_smoother.next();

        let (wet_l, wet_r) = if self.bypass_target && self.bypass_crossfade_remaining == 0 {
            self.last_gr_db = 0.0;
            self.last_gate_gr_db = 0.0;
            (dry_l, dry_r)
        } else {
            let (tx_l, tx_r) = self.transformer.process_frame(dry_l, dry_r);
            let (flt_l, flt_r) = self.filters.process_frame(tx_l, tx_r);

            let (new_l, new_r) = Self::run_ordered_stage(
                self.active_order,
                &mut self.eq_primary,
                &mut self.dynamics_primary,
                flt_l,
                flt_r,
            );

            let (stage_l, stage_r) = if self.order_crossfade_remaining > 0 {
                let (old_l, old_r) = Self::run_ordered_stage(
                    self.fade_out_order,
                    &mut self.eq_fade_out,
                    &mut self.dynamics_fade_out,
                    flt_l,
                    flt_r,
                );
                let done = ORDER_CROSSFADE_FRAMES - self.order_crossfade_remaining + 1;
                let w = raised_cosine_fade(done, ORDER_CROSSFADE_FRAMES);
                self.order_crossfade_remaining -= 1;
                (old_l * (1.0 - w) + new_l * w, old_r * (1.0 - w) + new_r * w)
            } else {
                (new_l, new_r)
            };

            self.last_gr_db = self.dynamics_primary.last_gain_reduction_db();
            self.last_gate_gr_db = self.dynamics_primary.last_gate_reduction_db();
            self.peak_gr_db = self.peak_gr_db.max(self.last_gr_db);

            let trim_l = stage_l * out_trim * self.tolerance.gain_linear[0];
            let trim_r = stage_r * out_trim * self.tolerance.gain_linear[1];
            self.crosstalk.process_frame(trim_l, trim_r)
        };

        let (final_l, final_r) = if self.bypass_crossfade_remaining > 0 {
            let done = ORDER_CROSSFADE_FRAMES - self.bypass_crossfade_remaining + 1;
            let w = raised_cosine_fade(done, ORDER_CROSSFADE_FRAMES);
            self.bypass_crossfade_remaining -= 1;
            if self.bypass_target {
                (wet_l * (1.0 - w) + dry_l * w, wet_r * (1.0 - w) + dry_r * w)
            } else {
                (dry_l * (1.0 - w) + wet_l * w, dry_r * (1.0 - w) + wet_r * w)
            }
        } else {
            (wet_l, wet_r)
        };

        let safe_l = sanitize_sample(final_l);
        let safe_r = sanitize_sample(final_r);

        self.output_peak_lin[0] = self.output_peak_lin[0].max(safe_l.abs());
        self.output_peak_lin[1] = self.output_peak_lin[1].max(safe_r.abs());
        self.output_vu_lin[0] = flush_denormal(
            self.output_vu_lin[0] + self.vu_alpha * (safe_l.abs() - self.output_vu_lin[0]),
        );
        self.output_vu_lin[1] = flush_denormal(
            self.output_vu_lin[1] + self.vu_alpha * (safe_r.abs() - self.output_vu_lin[1]),
        );

        (safe_l, safe_r)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f64],
        right: &mut [f64],
    ) -> Result<(), ConsoleStripError> {
        if left.len() != right.len() {
            return Err(ConsoleStripError::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
        }
        Ok(())
    }

    pub fn process_block_f32(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), ConsoleStripError> {
        if left.len() != right.len() {
            return Err(ConsoleStripError::BufferLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        for idx in 0..left.len() {
            let (out_l, out_r) = self.process_frame(f64::from(left[idx]), f64::from(right[idx]));
            left[idx] = out_l as f32;
            right[idx] = out_r as f32;
        }
        Ok(())
    }

    pub fn telemetry(&self) -> ConsoleStripTelemetry {
        let cal_dbfs = self.config.calibration.reference_dbfs();
        ConsoleStripTelemetry {
            input_peak_dbfs: [
                linear_to_dbfs(self.input_peak_lin[0]),
                linear_to_dbfs(self.input_peak_lin[1]),
            ],
            output_peak_dbfs: [
                linear_to_dbfs(self.output_peak_lin[0]),
                linear_to_dbfs(self.output_peak_lin[1]),
            ],
            input_vu: [
                (linear_to_dbfs(self.input_vu_lin[0]) - cal_dbfs).clamp(-20.0, 6.0),
                (linear_to_dbfs(self.input_vu_lin[1]) - cal_dbfs).clamp(-20.0, 6.0),
            ],
            output_vu: [
                (linear_to_dbfs(self.output_vu_lin[0]) - cal_dbfs).clamp(-20.0, 6.0),
                (linear_to_dbfs(self.output_vu_lin[1]) - cal_dbfs).clamp(-20.0, 6.0),
            ],
            gain_reduction_db: self.last_gr_db,
            peak_gain_reduction_db: self.peak_gr_db,
            gate_reduction_db: self.last_gate_gr_db,
            transformer_saturation: self.transformer.last_saturation(),
        }
    }

    #[inline]
    fn run_ordered_stage(
        order: ConsoleSignalOrder,
        eq: &mut ConsoleEqProcessor,
        dynamics: &mut DynamicsProcessor,
        left: f64,
        right: f64,
    ) -> (f64, f64) {
        match order {
            ConsoleSignalOrder::PreFilterEqDyn => {
                let (e_l, e_r) = eq.process_frame(left, right);
                dynamics.process_frame(e_l, e_r)
            }
            ConsoleSignalOrder::PreFilterDynEq => {
                let (d_l, d_r) = dynamics.process_frame(left, right);
                eq.process_frame(d_l, d_r)
            }
        }
    }
}

pub fn render_console_strip_offline(
    config: ConsoleStripConfig,
    sample_rate_hz: f64,
    left: &[f64],
    right: &[f64],
) -> Result<ConsoleStripOfflineOutput, ConsoleStripError> {
    if left.len() != right.len() {
        return Err(ConsoleStripError::BufferLengthMismatch {
            left_len: left.len(),
            right_len: right.len(),
        });
    }
    let mut engine = ConsoleStripEngine::new(config, sample_rate_hz)?;
    let mut out_l = left.to_vec();
    let mut out_r = right.to_vec();
    engine.process_block(&mut out_l, &mut out_r)?;
    let telemetry = engine.telemetry();
    Ok(ConsoleStripOfflineOutput {
        left: out_l,
        right: out_r,
        telemetry,
    })
}

#[inline]
fn sanitize_sample(sample: f64) -> f64 {
    if sample.is_finite() {
        flush_denormal(sample)
    } else {
        0.0
    }
}

#[inline]
fn raised_cosine_fade(step: usize, total: usize) -> f64 {
    let t = (step as f64 / total.max(1) as f64).clamp(0.0, 1.0);
    0.5 * (1.0 - (PI * t).cos())
}

#[inline]
fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db * 0.05)
}

#[inline]
fn linear_to_dbfs(value: f64) -> f64 {
    if value <= 1e-6 {
        -120.0
    } else {
        20.0 * value.log10()
    }
}
