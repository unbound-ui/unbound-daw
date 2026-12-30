use std::f64::consts::PI;

use serde::{Deserialize, Serialize};
use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;

use crate::mastering_chain::error::MasteringChainError;
use crate::mastering_chain::sidechain_compressor::{
    MAX_SMOOTHING_TAU_MS, MIN_SMOOTHING_TAU_MS, sanitize, validate_finite, validate_range,
    validate_sample_rate, validate_stereo_io,
};
use crate::simd_kernels::{BlockGainRamp, MonotonicMaxWindow, mix_add_stereo_ramp};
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
const LIMITER_BLOCK_CHUNK: usize = 64;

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
    phases_rev: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE * 2],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE * 2],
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

        let mut phases_rev = [[0.0_f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES];
        for (p, phase_row) in phases_rev.iter_mut().enumerate() {
            let mut sum = 0.0;
            let mut raw = [0.0_f64; TRUE_PEAK_TAPS_PER_PHASE];
            for (j, coeff_slot) in raw.iter_mut().enumerate() {
                let coeff = proto[p + j * TRUE_PEAK_PHASES];
                *coeff_slot = coeff;
                sum += coeff;
            }
            if sum.abs() > 1e-12 {
                for coeff in &mut raw {
                    *coeff /= sum;
                }
            }
            for j in 0..TRUE_PEAK_TAPS_PER_PHASE {
                phase_row[TRUE_PEAK_TAPS_PER_PHASE - 1 - j] = raw[j];
            }
        }

        Self {
            phases_rev,
            history_l: [0.0; TRUE_PEAK_TAPS_PER_PHASE * 2],
            history_r: [0.0; TRUE_PEAK_TAPS_PER_PHASE * 2],
            write_idx: 0,
        }
    }

    #[inline]
    fn process_frame(&mut self, left: f64, right: f64) -> f64 {
        let w = self.write_idx;
        self.history_l[w] = left;
        self.history_l[w + TRUE_PEAK_TAPS_PER_PHASE] = left;
        self.history_r[w] = right;
        self.history_r[w + TRUE_PEAK_TAPS_PER_PHASE] = right;

        let start = w + 1;
        let win_l = &self.history_l[start..start + TRUE_PEAK_TAPS_PER_PHASE];
        let win_r = &self.history_r[start..start + TRUE_PEAK_TAPS_PER_PHASE];

        let mut peak = left.abs().max(right.abs());
        for coeffs in &self.phases_rev {
            let mut acc_l = 0.0;
            let mut acc_r = 0.0;
            for j in 0..TRUE_PEAK_TAPS_PER_PHASE {
                let coeff = coeffs[j];
                acc_l += win_l[j] * coeff;
                acc_r += win_r[j] * coeff;
            }
            peak = peak.max(acc_l.abs()).max(acc_r.abs());
        }

        let next_w = w + 1;
        self.write_idx = if next_w == TRUE_PEAK_TAPS_PER_PHASE {
            0
        } else {
            next_w
        };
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
    cached_drive_db: f64,
    cached_drive_linear: f64,
    cached_ceiling_dbtp: f64,
    cached_ceiling_linear: f64,
    cached_release_ms: f64,
    cached_release_coef: f64,
    cached_tape_warmth: f64,
    cached_sat_drive: f64,
    cached_sat_inv_norm: f64,
    attack_alpha: f64,
    dc_r: f64,
    dc_prev_in_l: f64,
    dc_prev_out_l: f64,
    dc_prev_in_r: f64,
    dc_prev_out_r: f64,
    pre_tp: PolyphaseTruePeakMeter,
    post_tp: PolyphaseTruePeakMeter,
    delay_l: [f64; LIMITER_LOOKAHEAD_FRAMES],
    delay_r: [f64; LIMITER_LOOKAHEAD_FRAMES],
    tp_window: MonotonicMaxWindow<LIMITER_LOOKAHEAD_FRAMES>,
    write_pos: usize,
    gain_env: f64,
    min_gain_env: f64,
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
        let attack_alpha = 1.0 - (-6.0 / (LIMITER_LOOKAHEAD_FRAMES as f64)).exp();
        let drive_linear = 10.0_f64.powf(config.drive_db / 20.0);
        let eff_ceil = config
            .ceiling_dbtp
            .min(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP)
            - TRUE_PEAK_SAFETY_HEADROOM_DB;
        let ceiling_linear = 10.0_f64.powf(eff_ceil / 20.0);
        let release_ms = config.release_ms.max(MIN_LIMITER_RELEASE_MS);
        let release_coef = (-1.0 / (release_ms * 0.001 * sample_rate_hz).max(1.0)).exp();
        let sat_drive = 1.0 + 1.5 * config.tape_warmth;
        let sat_inv_norm = 1.0 / sat_drive.tanh();

        Ok(Self {
            sample_rate_hz,
            enabled: config.enabled,
            dc_block_enabled: config.dc_block_enabled,
            drive_db: ParamSmoother::new(config.drive_db, tau, sample_rate_hz),
            ceiling_dbtp: ParamSmoother::new(config.ceiling_dbtp, tau, sample_rate_hz),
            release_ms: ParamSmoother::new(release_ms, tau, sample_rate_hz),
            tape_warmth: ParamSmoother::new(config.tape_warmth, tau, sample_rate_hz),
            cached_drive_db: config.drive_db,
            cached_drive_linear: drive_linear,
            cached_ceiling_dbtp: config.ceiling_dbtp,
            cached_ceiling_linear: ceiling_linear,
            cached_release_ms: release_ms,
            cached_release_coef: release_coef,
            cached_tape_warmth: config.tape_warmth,
            cached_sat_drive: sat_drive,
            cached_sat_inv_norm: sat_inv_norm,
            attack_alpha,
            dc_r,
            dc_prev_in_l: 0.0,
            dc_prev_out_l: 0.0,
            dc_prev_in_r: 0.0,
            dc_prev_out_r: 0.0,
            pre_tp: PolyphaseTruePeakMeter::new(),
            post_tp: PolyphaseTruePeakMeter::new(),
            delay_l: [0.0; LIMITER_LOOKAHEAD_FRAMES],
            delay_r: [0.0; LIMITER_LOOKAHEAD_FRAMES],
            tp_window: MonotonicMaxWindow::new(),
            write_pos: 0,
            gain_env: 1.0,
            min_gain_env: 1.0,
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
        self.min_gain_env = 1.0;
        self.peak_gain_reduction_db = 0.0;
        self.max_output_true_peak_abs = 0.0;
    }

    #[inline]
    fn refresh_cached_params(
        &mut self,
        drive_db: f64,
        ceiling_dbtp: f64,
        release_ms: f64,
        tape_warmth: f64,
    ) {
        if (drive_db - self.cached_drive_db).abs() > 1e-12 {
            self.cached_drive_db = drive_db;
            self.cached_drive_linear = 10.0_f64.powf(drive_db / 20.0);
        }
        if (ceiling_dbtp - self.cached_ceiling_dbtp).abs() > 1e-12 {
            self.cached_ceiling_dbtp = ceiling_dbtp;
            let eff = ceiling_dbtp - TRUE_PEAK_SAFETY_HEADROOM_DB;
            self.cached_ceiling_linear = 10.0_f64.powf(eff / 20.0);
        }
        if (release_ms - self.cached_release_ms).abs() > 1e-12 {
            self.cached_release_ms = release_ms;
            self.cached_release_coef =
                (-1.0 / (release_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
        }
        if (tape_warmth - self.cached_tape_warmth).abs() > 1e-12 {
            self.cached_tape_warmth = tape_warmth;
            self.cached_sat_drive = 1.0 + 1.5 * tape_warmth;
            self.cached_sat_inv_norm = 1.0 / self.cached_sat_drive.tanh();
        }
    }

    #[inline]
    fn apply_dc_block(&mut self, xl: f64, xr: f64) -> (f64, f64) {
        let yl = flush_denormal(xl - self.dc_prev_in_l + self.dc_r * self.dc_prev_out_l);
        self.dc_prev_in_l = xl;
        self.dc_prev_out_l = yl;

        let yr = flush_denormal(xr - self.dc_prev_in_r + self.dc_r * self.dc_prev_out_r);
        self.dc_prev_in_r = xr;
        self.dc_prev_out_r = yr;

        (yl, yr)
    }

    #[inline]
    fn process_driven_frame(&mut self, dl: f64, dr: f64, tape_warmth: f64) -> (f64, f64) {
        let (dl, dr) = if tape_warmth > 1e-6 {
            let sat_drive = self.cached_sat_drive;
            let inv_norm = self.cached_sat_inv_norm;
            let shaped_l = (dl * sat_drive).tanh() * inv_norm;
            let shaped_r = (dr * sat_drive).tanh() * inv_norm;
            let dry_w = 1.0 - tape_warmth;
            (
                dl * dry_w + shaped_l * tape_warmth,
                dr * dry_w + shaped_r * tape_warmth,
            )
        } else {
            (dl, dr)
        };

        let tp_now = self.pre_tp.process_frame(dl, dr);

        let read_pos = self.write_pos;
        let delayed_l = self.delay_l[read_pos];
        let delayed_r = self.delay_r[read_pos];
        self.delay_l[read_pos] = dl;
        self.delay_r[read_pos] = dr;
        self.write_pos = (read_pos + 1) & (LIMITER_LOOKAHEAD_FRAMES - 1);

        let window_tp = self.tp_window.push(tp_now);
        let ceiling_linear = self.cached_ceiling_linear;
        let desired_gain = if window_tp > ceiling_linear {
            ceiling_linear / window_tp
        } else {
            1.0
        };

        if desired_gain < self.gain_env {
            self.gain_env = (self.gain_env + (desired_gain - self.gain_env) * self.attack_alpha)
                .min(desired_gain.max(1e-6));
        } else {
            let rc = self.cached_release_coef;
            self.gain_env = rc * self.gain_env + (1.0 - rc) * desired_gain;
        }

        if self.gain_env < self.min_gain_env {
            self.min_gain_env = self.gain_env;
            let gr_db = -20.0 * self.min_gain_env.max(1e-6).log10();
            if gr_db > self.peak_gain_reduction_db {
                self.peak_gain_reduction_db = gr_db;
            }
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
        self.refresh_cached_params(drive_db, ceiling_dbtp, release_ms, tape_warmth);

        if self.dc_block_enabled {
            (xl, xr) = self.apply_dc_block(xl, xr);
        }

        if !self.enabled {
            let post = self.post_tp.process_frame(xl, xr);
            if post > self.max_output_true_peak_abs {
                self.max_output_true_peak_abs = post;
            }
            return (xl, xr);
        }

        let dl = xl * self.cached_drive_linear;
        let dr = xr * self.cached_drive_linear;
        self.process_driven_frame(dl, dr, tape_warmth)
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) -> Result<(), MasteringChainError> {
        let len = validate_stereo_io(in_l, in_r, out_l, out_r)?;
        if len == 0 {
            return Ok(());
        }

        let settled = self.drive_db.is_settled()
            && self.ceiling_dbtp.is_settled()
            && self.release_ms.is_settled()
            && self.tape_warmth.is_settled();

        if !self.enabled || !settled {
            for i in 0..len {
                let (ol, or) = self.process_frame(in_l[i], in_r[i]);
                out_l[i] = ol;
                out_r[i] = or;
            }
            return Ok(());
        }

        let drive_db = self.drive_db.target();
        let ceiling_dbtp = self
            .ceiling_dbtp
            .target()
            .min(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP);
        let release_ms = self.release_ms.target().max(MIN_LIMITER_RELEASE_MS);
        let tape_warmth = self.tape_warmth.target().clamp(0.0, 1.0);
        self.refresh_cached_params(drive_db, ceiling_dbtp, release_ms, tape_warmth);

        let drive_ramp = BlockGainRamp::constant(self.cached_drive_linear);
        let mut pre_l = [0.0_f64; LIMITER_BLOCK_CHUNK];
        let mut pre_r = [0.0_f64; LIMITER_BLOCK_CHUNK];
        let mut driven_l = [0.0_f64; LIMITER_BLOCK_CHUNK];
        let mut driven_r = [0.0_f64; LIMITER_BLOCK_CHUNK];

        let mut offset = 0;
        while offset < len {
            let chunk_len = (len - offset).min(LIMITER_BLOCK_CHUNK);
            if self.dc_block_enabled {
                for i in 0..chunk_len {
                    let (yl, yr) =
                        self.apply_dc_block(sanitize(in_l[offset + i]), sanitize(in_r[offset + i]));
                    pre_l[i] = yl;
                    pre_r[i] = yr;
                }
            } else {
                for i in 0..chunk_len {
                    pre_l[i] = sanitize(in_l[offset + i]);
                    pre_r[i] = sanitize(in_r[offset + i]);
                }
            }

            driven_l[..chunk_len].fill(0.0);
            driven_r[..chunk_len].fill(0.0);
            mix_add_stereo_ramp(
                &mut driven_l[..chunk_len],
                &mut driven_r[..chunk_len],
                &pre_l[..chunk_len],
                &pre_r[..chunk_len],
                drive_ramp,
                drive_ramp,
            );

            for i in 0..chunk_len {
                let (ol, or) = self.process_driven_frame(driven_l[i], driven_r[i], tape_warmth);
                out_l[offset + i] = ol;
                out_r[offset + i] = or;
            }
            offset += chunk_len;
        }

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use super::*;

    struct ScalarRefTruePeakMeter {
        phases: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
        history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE],
        history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE],
        write_idx: usize,
    }

    impl ScalarRefTruePeakMeter {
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

    struct ScalarRefLimiter {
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
        pre_tp: ScalarRefTruePeakMeter,
        post_tp: ScalarRefTruePeakMeter,
        delay_l: [f64; LIMITER_LOOKAHEAD_FRAMES],
        delay_r: [f64; LIMITER_LOOKAHEAD_FRAMES],
        tp_window: [f64; LIMITER_LOOKAHEAD_FRAMES],
        write_pos: usize,
        gain_env: f64,
        peak_gain_reduction_db: f64,
        max_output_true_peak_abs: f64,
    }

    impl ScalarRefLimiter {
        fn new(config: MasteringLimiterConfig, sample_rate_hz: f64) -> Self {
            let tau = config.smoothing_tau_ms;
            let dc_r = (-2.0 * PI * 10.0 / sample_rate_hz).exp();
            Self {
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
                pre_tp: ScalarRefTruePeakMeter::new(),
                post_tp: ScalarRefTruePeakMeter::new(),
                delay_l: [0.0; LIMITER_LOOKAHEAD_FRAMES],
                delay_r: [0.0; LIMITER_LOOKAHEAD_FRAMES],
                tp_window: [0.0; LIMITER_LOOKAHEAD_FRAMES],
                write_pos: 0,
                gain_env: 1.0,
                peak_gain_reduction_db: 0.0,
                max_output_true_peak_abs: 0.0,
            }
        }

        fn process_frame(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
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
                let release_coef =
                    (-1.0 / (release_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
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

    fn sample_config() -> MasteringLimiterConfig {
        MasteringLimiterConfig {
            enabled: true,
            drive_db: 7.5,
            ceiling_dbtp: -1.0,
            release_ms: 85.0,
            tape_warmth: 0.4,
            dc_block_enabled: true,
            smoothing_tau_ms: 5.0,
        }
    }

    #[test]
    fn limiter_matches_scalar_reference_within_1e_5() {
        let sr = 48_000.0;
        let cfg = sample_config();
        let mut scalar = ScalarRefLimiter::new(cfg, sr);
        let mut simd_frame = MasteringLimiter::new(cfg, sr).expect("valid config");
        let mut simd_block = MasteringLimiter::new(cfg, sr).expect("valid config");

        let mut in_l = [0.0_f64; 96];
        let mut in_r = [0.0_f64; 96];
        let mut out_block_l = [0.0_f64; 96];
        let mut out_block_r = [0.0_f64; 96];
        let mut max_frame_diff = 0.0_f64;
        let mut max_block_diff = 0.0_f64;

        for blk in 0..16 {
            for i in 0..96 {
                let t = (blk * 96 + i) as f64 / sr;
                in_l[i] =
                    (2.0 * PI * 110.0 * t).sin() * 0.95 + (2.0 * PI * 2_200.0 * t).sin() * 0.45;
                in_r[i] =
                    (2.0 * PI * 165.0 * t).cos() * 0.85 + (2.0 * PI * 3_100.0 * t).sin() * 0.35;
            }

            assert_no_alloc(|| {
                let _ = simd_block.process_block(&in_l, &in_r, &mut out_block_l, &mut out_block_r);
            });

            for i in 0..96 {
                let (sl, sr_out) = scalar.process_frame(in_l[i], in_r[i]);
                let (fl, fr) = assert_no_alloc(|| simd_frame.process_frame(in_l[i], in_r[i]));
                max_frame_diff = max_frame_diff.max((sl - fl).abs()).max((sr_out - fr).abs());
                max_block_diff = max_block_diff
                    .max((sl - out_block_l[i]).abs())
                    .max((sr_out - out_block_r[i]).abs());
            }
        }

        assert!(max_frame_diff < 1e-5, "max_frame_diff={max_frame_diff}");
        assert!(max_block_diff < 1e-5, "max_block_diff={max_block_diff}");
        assert!((scalar.peak_gain_reduction_db - simd_block.peak_gain_reduction_db()).abs() < 1e-5);
        assert!(
            (linear_to_dbfs(scalar.max_output_true_peak_abs)
                - simd_block.max_output_true_peak_dbtp())
            .abs()
                < 1e-5
        );
    }

    #[test]
    fn limiter_process_block_matches_process_frame_across_odd_sizes() {
        let sr = 48_000.0;
        let cfg = MasteringLimiterConfig {
            dc_block_enabled: false,
            tape_warmth: 0.0,
            ..sample_config()
        };
        let mut by_frame = MasteringLimiter::new(cfg, sr).expect("valid config");
        let mut by_block = MasteringLimiter::new(cfg, sr).expect("valid config");

        let lengths = [0usize, 1, 7, 37, 64, 130];
        let mut max_diff = 0.0_f64;
        let mut sample_idx = 0usize;

        for &len in &lengths {
            let mut in_l = vec![0.0_f64; len];
            let mut in_r = vec![0.0_f64; len];
            for i in 0..len {
                let t = (sample_idx + i) as f64 / sr;
                in_l[i] = (2.0 * PI * 320.0 * t).sin() * 1.1;
                in_r[i] = (2.0 * PI * 480.0 * t).cos() * 0.9;
            }
            sample_idx += len;

            let mut fl = vec![0.0_f64; len];
            let mut fr = vec![0.0_f64; len];
            for i in 0..len {
                let (ol, or) = by_frame.process_frame(in_l[i], in_r[i]);
                fl[i] = ol;
                fr[i] = or;
            }

            let mut bl = vec![0.0_f64; len];
            let mut br = vec![0.0_f64; len];
            assert_no_alloc(|| {
                let _ = by_block.process_block(&in_l, &in_r, &mut bl, &mut br);
            });

            for i in 0..len {
                max_diff = max_diff
                    .max((fl[i] - bl[i]).abs())
                    .max((fr[i] - br[i]).abs());
            }
        }

        assert!(max_diff < 1e-12, "max_diff={max_diff}");
    }

    #[test]
    fn limiter_boundary_non_finite_bypass_and_validation() {
        let sr = 48_000.0;
        let mut lim = MasteringLimiter::new(sample_config(), sr).expect("valid config");

        let empty: [f64; 0] = [];
        let mut empty_out_l: [f64; 0] = [];
        let mut empty_out_r: [f64; 0] = [];
        assert!(
            lim.process_block(&empty, &empty, &mut empty_out_l, &mut empty_out_r)
                .is_ok()
        );

        let mismatch_err = lim.process_block(&[0.1, 0.2], &[0.1], &mut [0.0; 2], &mut [0.0; 2]);
        assert!(matches!(
            mismatch_err,
            Err(MasteringChainError::BufferLengthMismatch { .. })
        ));

        let non_finite_l = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, 0.5];
        let non_finite_r = [f64::NEG_INFINITY, f64::NAN, 0.25, f64::INFINITY];
        let mut out_l = [0.0_f64; 4];
        let mut out_r = [0.0_f64; 4];
        assert!(
            lim.process_block(&non_finite_l, &non_finite_r, &mut out_l, &mut out_r)
                .is_ok()
        );
        assert!(out_l.iter().all(|s| s.is_finite()));
        assert!(out_r.iter().all(|s| s.is_finite()));

        lim.set_enabled(false);
        lim.reset_metering();
        assert_eq!(lim.peak_gain_reduction_db(), 0.0);

        let mut dry_l = [0.0_f64; 16];
        let mut dry_r = [0.0_f64; 16];
        let src_l = [0.3_f64; 16];
        let src_r = [-0.2_f64; 16];
        assert!(
            lim.process_block(&src_l, &src_r, &mut dry_l, &mut dry_r)
                .is_ok()
        );
        assert_eq!(lim.peak_gain_reduction_db(), 0.0);
        assert!(dry_l.iter().all(|s| s.is_finite()));
        assert!(dry_r.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn limiter_dynamic_param_smoothing_matches_frame_path() {
        let sr = 48_000.0;
        let cfg = sample_config();
        let mut by_frame = MasteringLimiter::new(cfg, sr).expect("valid config");
        let mut by_block = MasteringLimiter::new(cfg, sr).expect("valid config");

        by_frame.set_drive_db(14.0).expect("valid drive");
        by_block.set_drive_db(14.0).expect("valid drive");
        by_frame.set_ceiling_dbtp(-3.0).expect("valid ceiling");
        by_block.set_ceiling_dbtp(-3.0).expect("valid ceiling");
        by_frame.set_release_ms(200.0).expect("valid release");
        by_block.set_release_ms(200.0).expect("valid release");
        by_frame.set_tape_warmth(0.8).expect("valid warmth");
        by_block.set_tape_warmth(0.8).expect("valid warmth");

        let mut in_l = [0.0_f64; 128];
        let mut in_r = [0.0_f64; 128];
        for i in 0..128 {
            let t = i as f64 / sr;
            in_l[i] = (2.0 * PI * 440.0 * t).sin() * 0.9;
            in_r[i] = (2.0 * PI * 550.0 * t).cos() * 0.85;
        }

        let mut fl = [0.0_f64; 128];
        let mut fr = [0.0_f64; 128];
        for i in 0..128 {
            let (ol, or) = by_frame.process_frame(in_l[i], in_r[i]);
            fl[i] = ol;
            fr[i] = or;
        }

        let mut bl = [0.0_f64; 128];
        let mut br = [0.0_f64; 128];
        by_block
            .process_block(&in_l, &in_r, &mut bl, &mut br)
            .expect("valid block");

        let max_diff = fl
            .iter()
            .zip(bl.iter())
            .chain(fr.iter().zip(br.iter()))
            .map(|(a, b)| (a - b).abs())
            .fold(0.0_f64, f64::max);
        assert!(max_diff < 1e-12, "max_diff={max_diff}");
        assert!(by_block.peak_gain_reduction_db() > 0.0);
    }
}
