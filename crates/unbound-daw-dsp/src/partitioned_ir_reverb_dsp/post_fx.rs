use std::f64::consts::{FRAC_PI_2, PI, TAU};

use unbound_daw_core::convolution_reverb_studio::{
    MAX_DRY_WET_PCT, MAX_DUCKING_DEPTH_DB, MAX_DUCKING_RELEASE_MS, MAX_DUCKING_THRESHOLD_DB,
    MAX_MOD_DEPTH_CENTS, MAX_MOD_RATE_HZ, MAX_SHIMMER_MIX_PCT, MAX_SHIMMER_SEMITONES,
    MIN_DRY_WET_PCT, MIN_DUCKING_DEPTH_DB, MIN_DUCKING_RELEASE_MS, MIN_DUCKING_THRESHOLD_DB,
    MIN_MOD_DEPTH_CENTS, MIN_MOD_RATE_HZ, MIN_SHIMMER_MIX_PCT, MIN_SHIMMER_SEMITONES,
    ReverbSendModParams,
};

use crate::smoother::flush_denormal;

const MOD_DELAY_LEN: usize = 2_048;
const MOD_DELAY_MASK: usize = MOD_DELAY_LEN - 1;
const SHIMMER_DELAY_LEN: usize = 4_096;
const SHIMMER_DELAY_MASK: usize = SHIMMER_DELAY_LEN - 1;
const SHIMMER_WINDOW_SAMPLES: f64 = 2_048.0;
const DENORMAL_F32_THRESHOLD: f32 = 1e-18;

#[inline]
#[must_use]
pub fn sanitize_f64(v: f64) -> f64 {
    if v.is_finite() {
        flush_denormal(v)
    } else {
        0.0
    }
}

#[inline]
#[must_use]
pub fn sanitize_f32(v: f32) -> f32 {
    if !v.is_finite() || v.is_subnormal() || v.abs() < DENORMAL_F32_THRESHOLD {
        0.0
    } else {
        v
    }
}

#[inline]
#[must_use]
pub fn linear_to_db_f32(peak: f64) -> f32 {
    let clamped = if peak.is_finite() {
        peak.abs().max(1e-6)
    } else {
        1e-6
    };
    let db = 20.0 * clamped.log10();
    db.clamp(-120.0, 24.0) as f32
}

#[derive(Debug, Clone)]
pub(crate) struct WetModulationChain {
    sample_rate: f64,
    mod_rate_hz: f64,
    mod_depth_cents: f64,
    shimmer_mix: f64,
    shimmer_ratio: f64,
    ducking_threshold_db: f64,
    ducking_depth_db: f64,
    ducking_attack_coeff: f64,
    ducking_release_coeff: f64,
    dry_gain: f64,
    wet_gain: f64,
    mod_phase: f64,
    mod_buf_l: Vec<f64>,
    mod_buf_r: Vec<f64>,
    mod_write: usize,
    shimmer_buf_l: Vec<f64>,
    shimmer_buf_r: Vec<f64>,
    shimmer_write: usize,
    shimmer_phase: f64,
    shimmer_lp_l: f64,
    shimmer_lp_r: f64,
    shimmer_lp_alpha: f64,
    ducking_env: f64,
    ducking_gr_db: f64,
}

impl WetModulationChain {
    #[must_use]
    pub(crate) fn new(sample_rate: u32) -> Self {
        let sr = f64::from(sample_rate.max(8_000));
        let attack_samples = (0.002 * sr).max(1.0);
        let release_samples = (0.150 * sr).max(1.0);
        let lp_omega = TAU * (6_000.0 / sr).min(0.45);
        let lp_alpha = (lp_omega / (1.0 + lp_omega)).clamp(0.01, 0.99);

        Self {
            sample_rate: sr,
            mod_rate_hz: 0.0,
            mod_depth_cents: 0.0,
            shimmer_mix: 0.0,
            shimmer_ratio: 2.0,
            ducking_threshold_db: -24.0,
            ducking_depth_db: 0.0,
            ducking_attack_coeff: (-1.0 / attack_samples).exp(),
            ducking_release_coeff: (-1.0 / release_samples).exp(),
            dry_gain: 0.0,
            wet_gain: 1.0,
            mod_phase: 0.0,
            mod_buf_l: vec![0.0; MOD_DELAY_LEN],
            mod_buf_r: vec![0.0; MOD_DELAY_LEN],
            mod_write: 0,
            shimmer_buf_l: vec![0.0; SHIMMER_DELAY_LEN],
            shimmer_buf_r: vec![0.0; SHIMMER_DELAY_LEN],
            shimmer_write: 0,
            shimmer_phase: 0.0,
            shimmer_lp_l: 0.0,
            shimmer_lp_r: 0.0,
            shimmer_lp_alpha: lp_alpha,
            ducking_env: 0.0,
            ducking_gr_db: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.mod_phase = 0.0;
        self.mod_buf_l.fill(0.0);
        self.mod_buf_r.fill(0.0);
        self.mod_write = 0;
        self.shimmer_buf_l.fill(0.0);
        self.shimmer_buf_r.fill(0.0);
        self.shimmer_write = 0;
        self.shimmer_phase = 0.0;
        self.shimmer_lp_l = 0.0;
        self.shimmer_lp_r = 0.0;
        self.ducking_env = 0.0;
        self.ducking_gr_db = 0.0;
    }

    pub(crate) fn set_params(&mut self, params: &ReverbSendModParams) {
        self.mod_rate_hz = clamp_finite(params.mod_rate_hz, MIN_MOD_RATE_HZ, MAX_MOD_RATE_HZ, 0.0);
        self.mod_depth_cents = clamp_finite(
            params.mod_depth_cents,
            MIN_MOD_DEPTH_CENTS,
            MAX_MOD_DEPTH_CENTS,
            0.0,
        );
        let shimmer_pct = clamp_finite(
            params.shimmer_mix_pct,
            MIN_SHIMMER_MIX_PCT,
            MAX_SHIMMER_MIX_PCT,
            0.0,
        );
        self.shimmer_mix = shimmer_pct * 0.01;
        let semitones = params
            .shimmer_semitones
            .clamp(MIN_SHIMMER_SEMITONES, MAX_SHIMMER_SEMITONES);
        self.shimmer_ratio = 2.0_f64.powf(f64::from(semitones) / 12.0);
        self.ducking_threshold_db = clamp_finite(
            params.ducking_threshold_db,
            MIN_DUCKING_THRESHOLD_DB,
            MAX_DUCKING_THRESHOLD_DB,
            -24.0,
        );
        self.ducking_depth_db = clamp_finite(
            params.ducking_depth_db,
            MIN_DUCKING_DEPTH_DB,
            MAX_DUCKING_DEPTH_DB,
            0.0,
        );
        let release_ms = clamp_finite(
            params.ducking_release_ms,
            MIN_DUCKING_RELEASE_MS,
            MAX_DUCKING_RELEASE_MS,
            150.0,
        );
        let release_samples = (release_ms * 0.001 * self.sample_rate).max(1.0);
        self.ducking_release_coeff = (-1.0 / release_samples).exp();

        let wet_norm =
            clamp_finite(params.dry_wet_pct, MIN_DRY_WET_PCT, MAX_DRY_WET_PCT, 100.0) * 0.01;
        if wet_norm <= 1e-9 {
            self.dry_gain = 1.0;
            self.wet_gain = 0.0;
        } else if wet_norm >= 1.0 - 1e-9 {
            self.dry_gain = 0.0;
            self.wet_gain = 1.0;
        } else {
            let angle = wet_norm * FRAC_PI_2;
            self.dry_gain = angle.cos();
            self.wet_gain = angle.sin();
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn is_mod_active(&self) -> bool {
        self.mod_depth_cents > 1e-6 && self.mod_rate_hz > 1e-6
    }

    #[inline]
    #[must_use]
    pub(crate) fn is_shimmer_active(&self) -> bool {
        self.shimmer_mix > 1e-6
    }

    #[inline]
    #[must_use]
    pub(crate) fn ducking_gain_reduction_db(&self) -> f32 {
        self.ducking_gr_db as f32
    }

    #[inline]
    pub(crate) fn process_sample(
        &mut self,
        dry_l: f64,
        dry_r: f64,
        wet_l_in: f64,
        wet_r_in: f64,
    ) -> (f64, f64, f64, f64) {
        let mut wl = sanitize_f64(wet_l_in);
        let mut wr = sanitize_f64(wet_r_in);

        if self.is_mod_active() {
            let (ml, mr) = self.apply_modulation(wl, wr);
            wl = ml;
            wr = mr;
        }

        if self.is_shimmer_active() {
            let (sl, sr) = self.apply_shimmer(wl, wr);
            wl = wl * (1.0 - self.shimmer_mix) + sl * self.shimmer_mix;
            wr = wr * (1.0 - self.shimmer_mix) + sr * self.shimmer_mix;
        }

        if self.ducking_depth_db > 1e-6 {
            let duck_gain = self.update_ducking(dry_l, dry_r);
            wl *= duck_gain;
            wr *= duck_gain;
        } else {
            self.ducking_env = 0.0;
            self.ducking_gr_db = 0.0;
        }

        wl = sanitize_f64(wl);
        wr = sanitize_f64(wr);

        let out_l = sanitize_f64(dry_l * self.dry_gain + wl * self.wet_gain);
        let out_r = sanitize_f64(dry_r * self.dry_gain + wr * self.wet_gain);
        (out_l, out_r, wl, wr)
    }

    #[inline]
    fn apply_modulation(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        self.mod_buf_l[self.mod_write] = in_l;
        self.mod_buf_r[self.mod_write] = in_r;

        let ratio_delta = 2.0_f64.powf(self.mod_depth_cents / 1_200.0) - 1.0;
        let max_swing = (self.sample_rate * 0.008).clamp(2.0, 480.0);
        let swing_samples =
            ((ratio_delta * self.sample_rate) / (TAU * self.mod_rate_hz)).clamp(0.25, max_swing);
        let base_delay = swing_samples + 4.0;

        let lfo_l = self.mod_phase.sin();
        let lfo_r = self.mod_phase.cos();
        let delay_l = base_delay + swing_samples * lfo_l;
        let delay_r = base_delay + swing_samples * lfo_r;

        let out_l = read_ring_linear(&self.mod_buf_l, MOD_DELAY_MASK, self.mod_write, delay_l);
        let out_r = read_ring_linear(&self.mod_buf_r, MOD_DELAY_MASK, self.mod_write, delay_r);

        self.mod_write = (self.mod_write + 1) & MOD_DELAY_MASK;
        self.mod_phase += TAU * self.mod_rate_hz / self.sample_rate;
        if self.mod_phase >= TAU {
            self.mod_phase -= TAU;
        }
        (sanitize_f64(out_l), sanitize_f64(out_r))
    }

    #[inline]
    fn apply_shimmer(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        self.shimmer_buf_l[self.shimmer_write] = in_l;
        self.shimmer_buf_r[self.shimmer_write] = in_r;

        let phase_a = self.shimmer_phase;
        let phase_b = if phase_a >= 0.5 {
            phase_a - 0.5
        } else {
            phase_a + 0.5
        };

        let delay_a = 16.0 + phase_a * SHIMMER_WINDOW_SAMPLES;
        let delay_b = 16.0 + phase_b * SHIMMER_WINDOW_SAMPLES;
        let win_a = (PI * phase_a).sin();
        let win_b = (PI * phase_b).sin();
        let gain_a = win_a * win_a;
        let gain_b = win_b * win_b;

        let raw_l = read_ring_linear(
            &self.shimmer_buf_l,
            SHIMMER_DELAY_MASK,
            self.shimmer_write,
            delay_a,
        ) * gain_a
            + read_ring_linear(
                &self.shimmer_buf_l,
                SHIMMER_DELAY_MASK,
                self.shimmer_write,
                delay_b,
            ) * gain_b;
        let raw_r = read_ring_linear(
            &self.shimmer_buf_r,
            SHIMMER_DELAY_MASK,
            self.shimmer_write,
            delay_a,
        ) * gain_a
            + read_ring_linear(
                &self.shimmer_buf_r,
                SHIMMER_DELAY_MASK,
                self.shimmer_write,
                delay_b,
            ) * gain_b;

        self.shimmer_lp_l =
            sanitize_f64(self.shimmer_lp_l + self.shimmer_lp_alpha * (raw_l - self.shimmer_lp_l));
        self.shimmer_lp_r =
            sanitize_f64(self.shimmer_lp_r + self.shimmer_lp_alpha * (raw_r - self.shimmer_lp_r));

        self.shimmer_write = (self.shimmer_write + 1) & SHIMMER_DELAY_MASK;
        let phase_step = (1.0 - self.shimmer_ratio) / SHIMMER_WINDOW_SAMPLES;
        let mut next_phase = self.shimmer_phase + phase_step;
        next_phase -= next_phase.floor();
        self.shimmer_phase = next_phase;

        (self.shimmer_lp_l, self.shimmer_lp_r)
    }

    #[inline]
    fn update_ducking(&mut self, dry_l: f64, dry_r: f64) -> f64 {
        let detector = dry_l.abs().max(dry_r.abs());
        let coeff = if detector > self.ducking_env {
            self.ducking_attack_coeff
        } else {
            self.ducking_release_coeff
        };
        self.ducking_env = sanitize_f64(coeff * self.ducking_env + (1.0 - coeff) * detector);
        let env_db = 20.0 * self.ducking_env.max(1e-6).log10();
        let excess_db = (env_db - self.ducking_threshold_db).max(0.0);
        let gr_db = excess_db.min(self.ducking_depth_db);
        self.ducking_gr_db = gr_db;
        if gr_db <= 1e-6 {
            1.0
        } else {
            10.0_f64.powf(-gr_db / 20.0)
        }
    }
}

#[inline]
fn clamp_finite(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[inline]
fn read_ring_linear(buf: &[f64], mask: usize, write_idx: usize, delay_samples: f64) -> f64 {
    let clamped = delay_samples.clamp(1.0, (mask - 2) as f64);
    let int_part = clamped.floor() as usize;
    let frac = clamped - (int_part as f64);
    let idx0 = write_idx.wrapping_sub(int_part) & mask;
    let idx1 = idx0.wrapping_sub(1) & mask;
    buf[idx0] + (buf[idx1] - buf[idx0]) * frac
}
