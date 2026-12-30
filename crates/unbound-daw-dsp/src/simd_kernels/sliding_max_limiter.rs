use std::f64::consts::PI;

use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;

use crate::mastering_chain::{
    LIMITER_LOOKAHEAD_FRAMES, MasteringChainError, MasteringLimiterConfig,
    SidechainCompressorConfig, SidechainSource,
};
use crate::smoother::{ParamSmoother, flush_denormal};
use crate::telemetry::linear_to_dbfs;

const TRUE_PEAK_PHASES: usize = 4;
const TRUE_PEAK_TAPS_PER_PHASE: usize = 12;
const TRUE_PEAK_PROTO_LEN: usize = TRUE_PEAK_PHASES * TRUE_PEAK_TAPS_PER_PHASE;
const TRUE_PEAK_SAFETY_HEADROOM_DB: f64 = 0.25;
const MIN_LIMITER_RELEASE_MS: f64 = 10.0;
const MIN_COMPRESSOR_RATIO: f64 = 1.0;
const MIN_COMPRESSOR_ATTACK_MS: f64 = 0.1;
const MIN_COMPRESSOR_RELEASE_MS: f64 = 5.0;
const LN_10_OVER_20: f64 = std::f64::consts::LN_10 / 20.0;

#[inline]
fn sanitize(sample: f64) -> f64 {
    if sample.is_finite() { sample } else { 0.0 }
}

#[derive(Debug, Clone)]
pub struct MonotonicMaxWindow<const CAP: usize> {
    ring_idx: [u64; CAP],
    ring_val: [f64; CAP],
    head: usize,
    tail: usize,
    len: usize,
    clock: u64,
}

impl<const CAP: usize> Default for MonotonicMaxWindow<CAP> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const CAP: usize> MonotonicMaxWindow<CAP> {
    pub const fn new() -> Self {
        Self {
            ring_idx: [0; CAP],
            ring_val: [0.0; CAP],
            head: 0,
            tail: 0,
            len: 0,
            clock: 0,
        }
    }

    pub fn reset(&mut self) {
        self.head = 0;
        self.tail = 0;
        self.len = 0;
        self.clock = 0;
    }

    #[inline]
    pub fn push(&mut self, value: f64) -> f64 {
        let cap_u64 = CAP as u64;
        if self.len > 0 && self.ring_idx[self.head].saturating_add(cap_u64) <= self.clock {
            self.head += 1;
            if self.head == CAP {
                self.head = 0;
            }
            self.len -= 1;
        }

        while self.len > 0 {
            let back = if self.tail == 0 {
                CAP - 1
            } else {
                self.tail - 1
            };
            if self.ring_val[back] <= value {
                self.tail = back;
                self.len -= 1;
            } else {
                break;
            }
        }

        self.ring_idx[self.tail] = self.clock;
        self.ring_val[self.tail] = value;
        self.tail += 1;
        if self.tail == CAP {
            self.tail = 0;
        }
        self.len += 1;
        self.clock = self.clock.wrapping_add(1);
        self.ring_val[self.head]
    }

    #[inline]
    pub fn current_max(&self) -> f64 {
        if self.len == 0 {
            0.0
        } else {
            self.ring_val[self.head]
        }
    }
}

#[derive(Debug, Clone)]
struct FastPolyphaseTruePeakMeter {
    phases_rev: [[f64; TRUE_PEAK_TAPS_PER_PHASE]; TRUE_PEAK_PHASES],
    history_l: [f64; TRUE_PEAK_TAPS_PER_PHASE * 2],
    history_r: [f64; TRUE_PEAK_TAPS_PER_PHASE * 2],
    write_idx: usize,
}

impl FastPolyphaseTruePeakMeter {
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
                let c = coeffs[j];
                acc_l += win_l[j] * c;
                acc_r += win_r[j] * c;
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
pub struct FastMasteringLimiter {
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
    pre_tp: FastPolyphaseTruePeakMeter,
    post_tp: FastPolyphaseTruePeakMeter,
    delay_l: [f64; LIMITER_LOOKAHEAD_FRAMES],
    delay_r: [f64; LIMITER_LOOKAHEAD_FRAMES],
    tp_window: MonotonicMaxWindow<LIMITER_LOOKAHEAD_FRAMES>,
    write_pos: usize,
    gain_env: f64,
    peak_gain_reduction_db: f64,
    max_output_true_peak_abs: f64,
}

impl FastMasteringLimiter {
    pub fn new(
        config: MasteringLimiterConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, MasteringChainError> {
        if !sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&sample_rate_hz) {
            return Err(MasteringChainError::InvalidSampleRate { sample_rate_hz });
        }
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
            pre_tp: FastPolyphaseTruePeakMeter::new(),
            post_tp: FastPolyphaseTruePeakMeter::new(),
            delay_l: [0.0; LIMITER_LOOKAHEAD_FRAMES],
            delay_r: [0.0; LIMITER_LOOKAHEAD_FRAMES],
            tp_window: MonotonicMaxWindow::new(),
            write_pos: 0,
            gain_env: 1.0,
            peak_gain_reduction_db: 0.0,
            max_output_true_peak_abs: 0.0,
        })
    }

    pub const fn peak_gain_reduction_db(&self) -> f64 {
        self.peak_gain_reduction_db
    }

    pub fn max_output_true_peak_dbtp(&self) -> f64 {
        linear_to_dbfs(self.max_output_true_peak_abs)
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

        let mut dl = xl * self.cached_drive_linear;
        let mut dr = xr * self.cached_drive_linear;

        if tape_warmth > 1e-6 {
            let sat_drive = self.cached_sat_drive;
            let inv_norm = self.cached_sat_inv_norm;
            let shaped_l = (dl * sat_drive).tanh() * inv_norm;
            let shaped_r = (dr * sat_drive).tanh() * inv_norm;
            let dry_w = 1.0 - tape_warmth;
            dl = dl * dry_w + shaped_l * tape_warmth;
            dr = dr * dry_w + shaped_r * tape_warmth;
        }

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

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let len = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        let mut min_gain_env = self.gain_env;
        for i in 0..len {
            let (ol, or) = self.process_frame(in_l[i], in_r[i]);
            out_l[i] = ol;
            out_r[i] = or;
            if self.gain_env < min_gain_env {
                min_gain_env = self.gain_env;
            }
        }
        if min_gain_env < 1.0 {
            let gr_db = -20.0 * min_gain_env.max(1e-6).log10();
            if gr_db > self.peak_gain_reduction_db {
                self.peak_gain_reduction_db = gr_db;
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct FastSidechainCompressor {
    sample_rate_hz: f64,
    enabled: bool,
    sidechain_source: SidechainSource,
    threshold_db: ParamSmoother,
    ratio: ParamSmoother,
    attack_ms: ParamSmoother,
    release_ms: ParamSmoother,
    knee_db: ParamSmoother,
    makeup_gain_db: ParamSmoother,
    dry_wet: ParamSmoother,
    cached_attack_ms: f64,
    cached_attack_coef: f64,
    cached_release_ms: f64,
    cached_release_coef: f64,
    hpf_alpha: f64,
    hpf_scale: f64,
    hpf_prev_in: [f64; 2],
    hpf_prev_out: [f64; 2],
    env_db: f64,
    rms_sq: f64,
    rms_coef: f64,
    last_gain_reduction_db: f64,
    peak_gain_reduction_db: f64,
}

impl FastSidechainCompressor {
    pub fn new(
        config: SidechainCompressorConfig,
        sample_rate_hz: f64,
    ) -> Result<Self, MasteringChainError> {
        if !sample_rate_hz.is_finite() || !(8_000.0..=384_000.0).contains(&sample_rate_hz) {
            return Err(MasteringChainError::InvalidSampleRate { sample_rate_hz });
        }
        config.validate(sample_rate_hz)?;
        let tau = config.smoothing_tau_ms;
        let hpf_alpha = (-2.0 * PI * config.sidechain_hpf_hz / sample_rate_hz).exp();
        let rms_coef = (-1.0 / (0.005 * sample_rate_hz).max(1.0)).exp();
        let attack_ms = config.attack_ms.max(MIN_COMPRESSOR_ATTACK_MS);
        let release_ms = config.release_ms.max(MIN_COMPRESSOR_RELEASE_MS);
        let attack_coef = (-1.0 / (attack_ms * 0.001 * sample_rate_hz).max(1.0)).exp();
        let release_coef = (-1.0 / (release_ms * 0.001 * sample_rate_hz).max(1.0)).exp();
        Ok(Self {
            sample_rate_hz,
            enabled: config.enabled,
            sidechain_source: config.sidechain_source,
            threshold_db: ParamSmoother::new(config.threshold_db, tau, sample_rate_hz),
            ratio: ParamSmoother::new(config.ratio, tau, sample_rate_hz),
            attack_ms: ParamSmoother::new(attack_ms, tau, sample_rate_hz),
            release_ms: ParamSmoother::new(release_ms, tau, sample_rate_hz),
            knee_db: ParamSmoother::new(config.knee_db, tau, sample_rate_hz),
            makeup_gain_db: ParamSmoother::new(config.makeup_gain_db, tau, sample_rate_hz),
            dry_wet: ParamSmoother::new(config.dry_wet, tau, sample_rate_hz),
            cached_attack_ms: attack_ms,
            cached_attack_coef: attack_coef,
            cached_release_ms: release_ms,
            cached_release_coef: release_coef,
            hpf_alpha,
            hpf_scale: 0.5 * (1.0 + hpf_alpha),
            hpf_prev_in: [0.0; 2],
            hpf_prev_out: [0.0; 2],
            env_db: -120.0,
            rms_sq: 0.0,
            rms_coef,
            last_gain_reduction_db: 0.0,
            peak_gain_reduction_db: 0.0,
        })
    }

    pub const fn peak_gain_reduction_db(&self) -> f64 {
        self.peak_gain_reduction_db
    }

    pub fn process_block(
        &mut self,
        in_l: &[f64],
        in_r: &[f64],
        key_l: &[f64],
        key_r: &[f64],
        out_l: &mut [f64],
        out_r: &mut [f64],
    ) {
        let len = in_l
            .len()
            .min(in_r.len())
            .min(key_l.len())
            .min(key_r.len())
            .min(out_l.len())
            .min(out_r.len());

        let settled = self.threshold_db.is_settled()
            && self.ratio.is_settled()
            && self.attack_ms.is_settled()
            && self.release_ms.is_settled()
            && self.knee_db.is_settled()
            && self.makeup_gain_db.is_settled()
            && self.dry_wet.is_settled();

        if !self.enabled {
            self.last_gain_reduction_db = 0.0;
            for i in 0..len {
                out_l[i] = sanitize(in_l[i]);
                out_r[i] = sanitize(in_r[i]);
            }
            return;
        }

        if settled {
            let threshold_db = self.threshold_db.target();
            let ratio = self.ratio.target().max(MIN_COMPRESSOR_RATIO);
            let slope = 1.0 - 1.0 / ratio;
            let knee_db = self.knee_db.target().max(0.0);
            let half_knee = 0.5 * knee_db;
            let inv_two_knee = if knee_db > 1e-6 {
                1.0 / (2.0 * knee_db)
            } else {
                0.0
            };
            let makeup_db = self.makeup_gain_db.target();
            let makeup_linear = 10.0_f64.powf(makeup_db / 20.0);
            let dry_wet = self.dry_wet.target().clamp(0.0, 1.0);
            let dry = 1.0 - dry_wet;
            let makeup_total_gain = dry + makeup_linear * dry_wet;
            let attack_coef = self.cached_attack_coef;
            let release_coef = self.cached_release_coef;
            let rms_coef = self.rms_coef;
            let one_minus_rms = 1.0 - rms_coef;
            let hpf_scale = self.hpf_scale;
            let hpf_alpha = self.hpf_alpha;
            let use_ext = self.sidechain_source == SidechainSource::External;

            for i in 0..len {
                let xl = sanitize(in_l[i]);
                let xr = sanitize(in_r[i]);
                let det = if use_ext {
                    [sanitize(key_l[i]), sanitize(key_r[i])]
                } else {
                    [xl, xr]
                };

                let hpf = [
                    flush_denormal(
                        hpf_scale * (det[0] - self.hpf_prev_in[0])
                            + hpf_alpha * self.hpf_prev_out[0],
                    ),
                    flush_denormal(
                        hpf_scale * (det[1] - self.hpf_prev_in[1])
                            + hpf_alpha * self.hpf_prev_out[1],
                    ),
                ];
                self.hpf_prev_in = det;
                self.hpf_prev_out = hpf;

                let peak = hpf[0].abs().max(hpf[1].abs());
                let inst_sq = 0.5 * (hpf[0] * hpf[0] + hpf[1] * hpf[1]);
                self.rms_sq = flush_denormal(rms_coef * self.rms_sq + one_minus_rms * inst_sq);
                let detector = 0.7 * peak + 0.3 * self.rms_sq.sqrt();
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
                let reduction_db = if knee_db <= 1e-6 {
                    if over_db > 0.0 { over_db * slope } else { 0.0 }
                } else if over_db <= -half_knee {
                    0.0
                } else if over_db >= half_knee {
                    over_db * slope
                } else {
                    let x = over_db + half_knee;
                    (x * x * inv_two_knee) * slope
                };
                self.last_gain_reduction_db = reduction_db;
                if reduction_db > self.peak_gain_reduction_db {
                    self.peak_gain_reduction_db = reduction_db;
                }

                let total_gain = if reduction_db == 0.0 {
                    makeup_total_gain
                } else {
                    let gain = makeup_linear * (-reduction_db * LN_10_OVER_20).exp();
                    dry + gain * dry_wet
                };
                out_l[i] = flush_denormal(xl * total_gain);
                out_r[i] = flush_denormal(xr * total_gain);
            }
            return;
        }

        for i in 0..len {
            let xl = sanitize(in_l[i]);
            let xr = sanitize(in_r[i]);
            let threshold_db = self.threshold_db.next();
            let ratio = self.ratio.next().max(MIN_COMPRESSOR_RATIO);
            let attack_ms = self.attack_ms.next().max(MIN_COMPRESSOR_ATTACK_MS);
            let release_ms = self.release_ms.next().max(MIN_COMPRESSOR_RELEASE_MS);
            let knee_db = self.knee_db.next().max(0.0);
            let makeup_db = self.makeup_gain_db.next();
            let dry_wet = self.dry_wet.next().clamp(0.0, 1.0);

            if (attack_ms - self.cached_attack_ms).abs() > 1e-12 {
                self.cached_attack_ms = attack_ms;
                self.cached_attack_coef =
                    (-1.0 / (attack_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
            }
            if (release_ms - self.cached_release_ms).abs() > 1e-12 {
                self.cached_release_ms = release_ms;
                self.cached_release_coef =
                    (-1.0 / (release_ms * 0.001 * self.sample_rate_hz).max(1.0)).exp();
            }

            let det = if self.sidechain_source == SidechainSource::External {
                [sanitize(key_l[i]), sanitize(key_r[i])]
            } else {
                [xl, xr]
            };

            let hpf = [
                flush_denormal(
                    self.hpf_scale * (det[0] - self.hpf_prev_in[0])
                        + self.hpf_alpha * self.hpf_prev_out[0],
                ),
                flush_denormal(
                    self.hpf_scale * (det[1] - self.hpf_prev_in[1])
                        + self.hpf_alpha * self.hpf_prev_out[1],
                ),
            ];
            self.hpf_prev_in = det;
            self.hpf_prev_out = hpf;

            let peak = hpf[0].abs().max(hpf[1].abs());
            let inst_sq = 0.5 * (hpf[0] * hpf[0] + hpf[1] * hpf[1]);
            self.rms_sq =
                flush_denormal(self.rms_coef * self.rms_sq + (1.0 - self.rms_coef) * inst_sq);
            let detector = 0.7 * peak + 0.3 * self.rms_sq.sqrt();
            let level_db = if detector > 1e-6 {
                20.0 * detector.log10()
            } else {
                -120.0
            };

            let coef = if level_db > self.env_db {
                self.cached_attack_coef
            } else {
                self.cached_release_coef
            };
            self.env_db = coef * self.env_db + (1.0 - coef) * level_db;

            let over_db = self.env_db - threshold_db;
            let slope = 1.0 - 1.0 / ratio;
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
            self.last_gain_reduction_db = reduction_db;
            if reduction_db > self.peak_gain_reduction_db {
                self.peak_gain_reduction_db = reduction_db;
            }

            let gain = 10.0_f64.powf((makeup_db - reduction_db) / 20.0);
            let dry = 1.0 - dry_wet;
            out_l[i] = flush_denormal(xl * dry + (xl * gain) * dry_wet);
            out_r[i] = flush_denormal(xr * dry + (xr * gain) * dry_wet);
        }
    }
}

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use crate::mastering_chain::{MasteringLimiter, SidechainCompressor};

    use super::*;

    #[test]
    fn monotonic_max_window_is_exact_vs_linear_scan() {
        let mut deque = MonotonicMaxWindow::<64>::new();
        let mut ring = [0.0_f64; 64];
        let mut pos = 0usize;
        let mut seed = 0x1234_5678_9abc_def0_u64;

        assert_no_alloc(|| {
            for _ in 0..2_000 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                let val = ((seed >> 33) as f64) / ((1_u64 << 31) as f64);
                ring[pos] = val;
                pos = (pos + 1) & 63;
                let linear_max = ring.iter().copied().fold(0.0_f64, f64::max);
                let deque_max = deque.push(val);
                assert!((linear_max - deque_max).abs() == 0.0);
            }
        });
    }

    #[test]
    fn fast_limiter_matches_scalar_mastering_limiter_within_1e_6() {
        let cfg = MasteringLimiterConfig {
            enabled: true,
            drive_db: 6.0,
            ceiling_dbtp: -1.0,
            release_ms: 80.0,
            tape_warmth: 0.35,
            dc_block_enabled: true,
            smoothing_tau_ms: 5.0,
        };
        let sr = 48_000.0;
        let mut scalar = MasteringLimiter::new(cfg, sr).expect("valid config");
        let mut fast = FastMasteringLimiter::new(cfg, sr).expect("valid config");

        let mut in_l = [0.0_f64; 64];
        let mut in_r = [0.0_f64; 64];
        let mut max_diff = 0.0_f64;

        for block in 0..20 {
            for i in 0..64 {
                let n = (block * 64 + i) as f64 / sr;
                in_l[i] = (2.0 * PI * 110.0 * n).sin() * 0.9 + (2.0 * PI * 1_800.0 * n).sin() * 0.4;
                in_r[i] =
                    (2.0 * PI * 165.0 * n).cos() * 0.85 + (2.0 * PI * 2_400.0 * n).sin() * 0.35;
            }
            let mut s_l = [0.0_f64; 64];
            let mut s_r = [0.0_f64; 64];
            for i in 0..64 {
                let (ol, or) = scalar.process_frame(in_l[i], in_r[i]);
                s_l[i] = ol;
                s_r[i] = or;
            }
            let mut v_l = [0.0_f64; 64];
            let mut v_r = [0.0_f64; 64];
            assert_no_alloc(|| {
                fast.process_block(&in_l, &in_r, &mut v_l, &mut v_r);
            });
            for i in 0..64 {
                max_diff = max_diff
                    .max((s_l[i] - v_l[i]).abs())
                    .max((s_r[i] - v_r[i]).abs());
            }
        }
        assert!(max_diff <= 1e-6, "limiter max_diff={max_diff}");
    }

    #[test]
    fn fast_compressor_matches_scalar_sidechain_compressor_within_1e_6() {
        let cfg = SidechainCompressorConfig {
            enabled: true,
            sidechain_source: SidechainSource::Internal,
            threshold_db: -18.0,
            ratio: 4.0,
            attack_ms: 8.0,
            release_ms: 90.0,
            knee_db: 6.0,
            makeup_gain_db: 2.5,
            dry_wet: 0.8,
            sidechain_hpf_hz: 90.0,
            smoothing_tau_ms: 5.0,
        };
        let sr = 48_000.0;
        let mut scalar = SidechainCompressor::new(cfg, sr).expect("valid config");
        let mut fast = FastSidechainCompressor::new(cfg, sr).expect("valid config");

        let mut in_l = [0.0_f64; 64];
        let mut in_r = [0.0_f64; 64];
        let mut max_diff = 0.0_f64;

        for block in 0..20 {
            for i in 0..64 {
                let n = (block * 64 + i) as f64 / sr;
                in_l[i] = (2.0 * PI * 240.0 * n).sin() * 0.75;
                in_r[i] = (2.0 * PI * 360.0 * n).cos() * 0.7;
            }
            let mut s_l = [0.0_f64; 64];
            let mut s_r = [0.0_f64; 64];
            scalar
                .process_block(&in_l, &in_r, None, &mut s_l, &mut s_r)
                .expect("valid block");

            let mut v_l = [0.0_f64; 64];
            let mut v_r = [0.0_f64; 64];
            assert_no_alloc(|| {
                fast.process_block(&in_l, &in_r, &in_l, &in_r, &mut v_l, &mut v_r);
            });
            for i in 0..64 {
                max_diff = max_diff
                    .max((s_l[i] - v_l[i]).abs())
                    .max((s_r[i] - v_r[i]).abs());
            }
        }
        assert!(max_diff <= 1e-6, "compressor max_diff={max_diff}");
    }
}
