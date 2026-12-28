use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;

use crate::mastering_chain::error::MasteringChainError;
use crate::mastering_chain::sidechain_compressor::{
    MAX_SMOOTHING_TAU_MS, MIN_SMOOTHING_TAU_MS, sanitize, validate_finite, validate_range,
    validate_sample_rate,
};
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::telemetry::linear_to_dbfs;

pub const MIN_LIMITER_DRIVE_DB: f64 = 0.0;
pub const MAX_LIMITER_DRIVE_DB: f64 = 24.0;
pub const MIN_LIMITER_CEILING_DBTP: f64 = -12.0;
pub const MIN_LIMITER_RELEASE_MS: f64 = 10.0;
pub const MAX_LIMITER_RELEASE_MS: f64 = 1_000.0;
pub const LIMITER_LOOKAHEAD_FRAMES: usize = 64;

const TRUE_PEAK_PHASES: usize = 4;
const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
const TRUE_PEAK_PROTO_LEN: usize = TRUE_PEAK_PHASES * TRUE_PEAK_TAPS_PER_PHASE;
const TRUE_PEAK_SAFETY_HEADROOM_DB: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MasteringLimiterConfig {
    pub enabled: bool,
    pub drive_db: f64,
    pub ceiling_dbtp: f64,
    pub release_ms: f64,
    pub tape_warmth: f64,
    pub dc_block_enabled: bool,
    pub smoothing_tau_ms: f64,
}

impl MasteringLimiterConfig {
    pub fn validate(&self) -> Result<(), MasteringChainError> {
        validate_range(
            "limiter.drive_db",
            self.drive_db,
            MIN_LIMITER_DRIVE_DB,
            MAX_LIMITER_DRIVE_DB,
        )?;
        validate_finite("limiter.ceiling_dbtp", self.ceiling_dbtp)?;
        if self.ceiling_dbtp > MAX_MASTERING_TRUE_PEAK_CEILING_DBTP {
            return Err(MasteringChainError::TruePeakCeilingExceeded {
                ceiling_dbtp: self.ceiling_dbtp,
            });
        }
        validate_range(
            "limiter.ceiling_dbtp",
            self.ceiling_dbtp,
            MIN_LIMITER_CEILING_DBTP,
            MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
        )?;
        validate_range(
            "limiter.release_ms",
            self.release_ms,
            MIN_LIMITER_RELEASE_MS,
            MAX_LIMITER_RELEASE_MS,
        )?;
        validate_range("limiter.tape_warmth", self.tape_warmth, 0.0, 1.0)?;
        validate_range(
            "limiter.smoothing_tau_ms",
            self.smoothing_tau_ms,
            MIN_SMOOTHING_TAU_MS,
            MAX_SMOOTHING_TAU_MS,
        )?;
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct PolyphaseTruePeakMeter {
    phases: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
    write_idx: usize,
}

impl PolyphaseTruePeakMeter {
    fn new() -> Self {
        let mut proto = [0.0_f64; TRUE_PEAK_PROTO_LEN];
        let center = (TRUE_PEAK_PROTO_LEN as f64 - 1.0) * 0.5;
        let denom = (TRUE_PEAK_PROTO_LEN - 1) as f64;
        for (k, slot) in proto.iter_mut().enumerate() {
            let x = (k as f64) - center;
            let sinc = if x.abs() < 1e-12 {
                1.0
            } else {
                let arg = PI * 0.25 * x;
                arg.sin() / arg
            };
            let w = 0.42 - 0.5 * (2.0 * PI * (k as f64) / denom).cos()
                + 0.08 * (4.0 * PI * (k as f64) / denom).cos();
            *slot = sinc * w;
        }

        let mut phases = [[0.0_f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES];
        for (p, phase_row) in phases.iter_mut().enumerate() {
            let mut sum = 0.0;
            for (j, coeff_slot) in phase_row.iter_mut().enumerate() {
                let coeff = proto[p + j * TRUE_PEAK_PHASES];
                *coeff_slot = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for coeff in phase_row.iter_mut() {
                    *coeff /= sum;
                }
            }
        }

        Self {
            phases,
            history_l: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            history_r: [0.0; TRUE_PEAK_TAPS_PER_PHASE],
            write_idx: 0,
        }
    }

    #[inline]
    fn process_frame(&mut self, left: f64, right: f64) -> f64 {
        self.history_l[self.write_idx] = left;
        self.history_r[self.write_idx] = right;

        let mut peak = left.abs().max(right.abs());
        for p in 0..TRUE_PEAK_PHASES {
            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            for j in 0..TRUE_PEAK_TAPS_PER_PHASE {
                let idx =
                    (self.write_idx + TRUE_PEAK_TAPS_PER_PHASE - j) % TRUE_PEAK_TAPS_PER_PHASE;
                let coeff = self.phases[p][j];
                acc_l += self.history_l[idx] * coeff;
                acc_r += self.history_r[idx] * coeff;
            }
            peak = peak.max(acc_l.abs()).max(acc_r.abs());
        }
        self.write_idx = (self.write_idx + 1) % TRUE_PEAK_TAPS_PER_PHASE;
        peak
    }
}

#[derive(Debug, Clone)]
pub struct MasteringLimiter {
    sample_rate_hz: f64,
    enabled: bool,
    dc_block_enabled: bool,
    drive_db: ParamSmoother,
    ceiling_dbtp: ParamSmoother,
    release_ms: ParamSmoother,
    tape_warmth: ParamSmoother,
    dc_r: f64,
    dc_prev_in_l: f64,
    dc_prev_out_l: f64,
    dc_prev_in_r: f64,
    dc_prev_out_r: f64,
    pre_tp: PolyphaseTruePeakMeter,
    post_tp: PolyphaseTruePeakMeter,
    delay_l: [f64; LIMITER_LOOKAHEAD_FRAMES],
    delay_r: [f64; LIMITER_LOOKAHEAD_FRAMES],
    tp_window: [f64; LIMITER_LOOKAHEAD_FRAMES],
    write_pos: usize,
    gain_env: f64,
    peak_gain_reduction_db: f64,
    max_output_true_peak_abs: f64,
}

impl MasteringLimiter {
    pub fn new(
        config: MasteringLimiterConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, MasteringChainError> {
        validate_sample_rate(sample_rate_hz)?;
        config.validate()?;
        let tau = config.smoothing_tau_ms;
        let dc_r = (-2.0 * PI * 10.0 / sample_rate_hz).exp();
        Ok(Self {
            sample_rate_hz,
            enabled: config.enabled,
            dc_block_enabled: config.dc_block_enabled,
            drive_db: ParamSmoother::new(config.drive_db, tau, sample_rate_hz),
            ceiling_dbtp: ParamSmoother::new(config.ceiling_dbtp, tau, sample_rate_hz),
            release_ms: ParamSmoother::new(config.release_ms, tau, sample_rate_hz),
            tape_warmth: ParamSmoother::new(config.tape_warmth, tau, sample_rate_hz),
            dc_r,
            dc_prev_in_l: 0.0,
            dc_prev_out_l: 0.0,
            dc_prev_in_r: 0.0,
            dc_prev_out_r: 0.0,
            pre_tp: PolyphaseTruePeakMeter::new(),
            post_tp: PolyphaseTruePeakMeter::new(),
            delay_l: [0.0; LIMITER_LOOKAHEAD_FRAMES],
            delay_r: [0.0; LIMITER_LOOKAHEAD_FRAMES],
            tp_window: [0.0; LIMITER_LOOKAHEAD_FRAMES],
            write_pos: 0,
            gain_env: 1.0,
            peak_gain_reduction_db: 0.0,
            max_output_true_peak_abs: 0.0,
        })
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
    }

    pub fn set_drive_db(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "limiter.drive_db",
            value,
            MIN_LIMITER_DRIVE_DB,
            MAX_LIMITER_DRIVE_DB,
        )?;
        self.drive_db.set_target(value);
        Ok(())
    }

    pub fn set_ceiling_dbtp(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_finite("limiter.ceiling_dbtp", value)?;
        if value > MAX_MASTERING_TRUE_PEAK_CEILING_DBTP {
            return Err(MasteringChainError::TruePeakCeilingExceeded {
                ceiling_dbtp: value,
            });
        }
        validate_range(
            "limiter.ceiling_dbtp",
            value,
            MIN_LIMITER_CEILING_DBTP,
            MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
        )?;
        self.ceiling_dbtp.set_target(value);
        Ok(())
    }

    pub fn set_release_ms(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range(
            "limiter.release_ms",
            value,
            MIN_LIMITER_RELEASE_MS,
            MAX_LIMITER_RELEASE_MS,
        )?;
        self.release_ms.set_target(value);
        Ok(())
    }

    pub fn set_tape_warmth(&mut self, value: f64) -> Result<(), MasteringChainError> {
        validate_range("limiter.tape_warmth", value, 0.0, 1.0)?;
        self.tape_warmth.set_target(value);
        Ok(())
    }

    pub const fn peak_gain_reduction_db(&self) -> f64 {
        self.peak_gain_reduction_db
    }

    pub fn max_output_true_peak_dbtp(&self) -> f64 {
        linear_to_dbfs(self.max_output_true_peak_abs)
    }

    pub fn reset_metering(&mut self) {
        self.peak_gain_reduction_db = 0.0;
        self.max_output_true_peak_abs = 0.0;
    }

    #[inline]
    pub fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let mut xl = sanitize(in_l);
        let mut xr = sanitize(in_r);

        let drive_db = self.drive_db.next();
        let ceiling_dbtp = self
            .ceiling_dbtp
            .next()
            .min(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP);
        let release_ms = self.release_ms.next().max(MIN_LIMITER_RELEASE_MS);
        let tape_warmth = self.tape_warmth.next().clamp(0.0, 1.0);

        if self.dc_block_enabled {
            let yl = flush_denormal(xl - self.dc_prev_in_l + self.dc_r * self.dc_prev_out_l);
            self.dc_prev_in_l = xl;
            self.dc_prev_out_l = yl;
            xl = yl;

            let yr = flush_denormal(xr - self.dc_prev_in_r + self.dc_r * self.dc_prev_out_r);
            self.dc_prev_in_r = xr;
            self.dc_prev_out_r = yr;
            xr = yr;
        }

        if !self.enabled {
            let post = self.post_tp.process_frame(xl, xr);
            if post > self.max_output_true_peak_abs {
                self.max_output_true_peak_abs = post;
            }
            return (xl, xr);
        }

        let drive_linear = 10.0_f64.powf(drive_db / 20.0);
        let mut dl = xl * drive_linear;
        let mut dr = xr * drive_linear;

        if tape_warmth > 1e-6 {
            let sat_drive = 1.0 + 1.5 * tape_warmth;
            let norm = sat_drive.tanh();
            let shaped_l = (dl * sat_drive).tanh() / norm;
            let shaped_r = (dr * sat_drive).tanh() / norm;
            dl = dl * (1.0 - tape_warmth) + shaped_l * tape_warmth;
            dr = dr * (1.0 - tape_warmth) + shaped_r * tape_warmth;
        }

        let tp_now = self.pre_tp.process_frame(dl, dr);

        let read_pos = self.write_pos;
        let delayed_l = self.delay_l[read_pos];
        let delayed_r = self.delay_r[read_pos];
        self.delay_l[self.write_pos] = dl;
        self.delay_r[self.write_pos] = dr;
        self.tp_window[self.write_pos] = tp_now;
        self.write_pos = (self.write_pos + 1) % LIMITER_LOOKAHEAD_FRAMES;

        let mut window_tp = 0.0_f64;
        for &tp in &self.tp_window {
            if tp > window_tp {
                window_tp = tp;
            }
        }

        let effective_ceiling_dbtp = ceiling_dbtp - TRUE_PEAK_SAFETY_HEADROOM_DB;
        let ceiling_linear = 10.0_f64.powf(effective_ceiling_dbtp / 20.0);
        let desired_gain = if window_tp > ceiling_linear {
            ceiling_linear / window_tp
        } else {
            1.0
        };

        if desired_gain < self.gain_env {
            let attack_alpha = 1.0 - (-6.0 / (LIMITER_LOOKAHEAD_FRAMES as f64)).exp();
            self.gain_env = (self.gain_env + (desired_gain - self.gain_env) * attack_alpha)
                .min(desired_gain.max(1e-6));
        } else {
            let release_coef = (-1.0 / (release_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
            self.gain_env = release_coef * self.gain_env + (1.0 - release_coef) * desired_gain;
        }

        let gr_db = if self.gain_env < 1.0 {
            -20.0 * self.gain_env.max(1e-6).log10()
        } else {
            0.0
        };
        if gr_db > self.peak_gain_reduction_db {
            self.peak_gain_reduction_db = gr_db;
        }

        let out_l =
            flush_denormal((delayed_l * self.gain_env).clamp(-ceiling_linear, ceiling_linear));
        let out_r =
            flush_denormal((delayed_r * self.gain_env).clamp(-ceiling_linear, ceiling_linear));

        let post = self.post_tp.process_frame(out_l, out_r);
        if post > self.max_output_true_peak_abs {
            self.max_output_true_peak_abs = post;
        }

        (out_l, out_r)
    }
}
