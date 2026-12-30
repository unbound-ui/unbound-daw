use std::f64::consts::{PI, SQRT_2};

use crate::smoother::flush_denormal;

use super::params::{AuditionListenMode, MultibandTransientParams, SPECDYN_TRANSIENT_BANDS};

#[derive(Debug, Clone, Copy, Default)]
struct Butter2Svf {
    ic1eq: f64,
    ic2eq: f64,
}

impl Butter2Svf {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn step(&mut self, v0: f64, g: f64) -> (f64, f64, f64) {
        let safe_v0 = if v0.is_finite() { v0 } else { 0.0 };
        let k = SQRT_2;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = safe_v0 - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        if !self.ic1eq.is_finite() || !self.ic2eq.is_finite() {
            self.ic1eq = 0.0;
            self.ic2eq = 0.0;
            return (safe_v0, 0.0, safe_v0);
        }
        let lp = flush_denormal(v2);
        let hp = flush_denormal(safe_v0 - k * v1 - v2);
        let ap = flush_denormal(safe_v0 - 2.0 * k * v1);
        (lp, hp, ap)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Lr4Pair {
    lp1: Butter2Svf,
    lp2: Butter2Svf,
    hp1: Butter2Svf,
    hp2: Butter2Svf,
}

impl Lr4Pair {
    fn reset(&mut self) {
        self.lp1.reset();
        self.lp2.reset();
        self.hp1.reset();
        self.hp2.reset();
    }

    #[inline]
    fn split(&mut self, x: f64, g: f64) -> (f64, f64) {
        let (lp_mid, _, _) = self.lp1.step(x, g);
        let (lp_out, _, _) = self.lp2.step(lp_mid, g);
        let (_, hp_mid, _) = self.hp1.step(x, g);
        let (_, hp_out, _) = self.hp2.step(hp_mid, g);
        (lp_out, hp_out)
    }
}

#[derive(Debug, Clone, Default)]
struct CrossoverChannel {
    split_mid: Lr4Pair,
    split_low: Lr4Pair,
    split_high: Lr4Pair,
    ap_b0_c3: Butter2Svf,
    ap_b1_c3: Butter2Svf,
    ap_b2_c1: Butter2Svf,
    ap_b3_c1: Butter2Svf,
    dry_ap_c1: Butter2Svf,
    dry_ap_c2: Butter2Svf,
    dry_ap_c3: Butter2Svf,
}

impl CrossoverChannel {
    fn reset(&mut self) {
        self.split_mid.reset();
        self.split_low.reset();
        self.split_high.reset();
        self.ap_b0_c3.reset();
        self.ap_b1_c3.reset();
        self.ap_b2_c1.reset();
        self.ap_b3_c1.reset();
        self.dry_ap_c1.reset();
        self.dry_ap_c2.reset();
        self.dry_ap_c3.reset();
    }

    #[inline]
    fn split4(&mut self, x: f64, g1: f64, g2: f64, g3: f64) -> ([f64; 4], f64) {
        let (low_half, high_half) = self.split_mid.split(x, g2);
        let (b0_raw, b1_raw) = self.split_low.split(low_half, g1);
        let (b2_raw, b3_raw) = self.split_high.split(high_half, g3);

        let (_, _, b0) = self.ap_b0_c3.step(b0_raw, g3);
        let (_, _, b1) = self.ap_b1_c3.step(b1_raw, g3);
        let (_, _, b2) = self.ap_b2_c1.step(b2_raw, g1);
        let (_, _, b3) = self.ap_b3_c1.step(b3_raw, g1);

        let (_, _, d1) = self.dry_ap_c1.step(x, g1);
        let (_, _, d2) = self.dry_ap_c2.step(d1, g2);
        let (_, _, dry_aligned) = self.dry_ap_c3.step(d2, g3);

        ([b0, b1, b2, b3], dry_aligned)
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BandEnvelopeState {
    fast_env: f64,
    slow_env: f64,
}

impl BandEnvelopeState {
    fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct Lr4TransientShaperDsp {
    sample_rate_hz: f64,
    xover_l: CrossoverChannel,
    xover_r: CrossoverChannel,
    envelopes: [BandEnvelopeState; SPECDYN_TRANSIENT_BANDS],
    transient_activity_db: [f32; SPECDYN_TRANSIENT_BANDS],
    sustain_activity_db: [f32; SPECDYN_TRANSIENT_BANDS],
}

impl Lr4TransientShaperDsp {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            xover_l: CrossoverChannel::default(),
            xover_r: CrossoverChannel::default(),
            envelopes: [BandEnvelopeState::default(); SPECDYN_TRANSIENT_BANDS],
            transient_activity_db: [0.0; SPECDYN_TRANSIENT_BANDS],
            sustain_activity_db: [0.0; SPECDYN_TRANSIENT_BANDS],
        }
    }

    pub fn reset(&mut self) {
        self.xover_l.reset();
        self.xover_r.reset();
        for env in &mut self.envelopes {
            env.reset();
        }
        self.transient_activity_db = [0.0; SPECDYN_TRANSIENT_BANDS];
        self.sustain_activity_db = [0.0; SPECDYN_TRANSIENT_BANDS];
    }

    pub fn transient_activity_db(&self) -> [f32; SPECDYN_TRANSIENT_BANDS] {
        self.transient_activity_db
    }

    pub fn sustain_activity_db(&self) -> [f32; SPECDYN_TRANSIENT_BANDS] {
        self.sustain_activity_db
    }

    fn time_coeff(&self, ms: f64) -> f64 {
        let samples = (ms.max(0.05) * 0.001 * self.sample_rate_hz).max(1.0);
        (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
    }

    fn g_from_hz(&self, hz: f64) -> f64 {
        let fc = hz.clamp(20.0, (self.sample_rate_hz * 0.48).max(40.0));
        (PI * fc / self.sample_rate_hz).tan().clamp(1e-6, 100.0)
    }

    pub fn split_4_bands_lr4(
        &mut self,
        in_l: f64,
        in_r: f64,
        crossover_hz: [f64; SPECDYN_TRANSIENT_BANDS - 1],
    ) -> (
        [f64; SPECDYN_TRANSIENT_BANDS],
        [f64; SPECDYN_TRANSIENT_BANDS],
    ) {
        let g1 = self.g_from_hz(crossover_hz[0]);
        let g2 = self.g_from_hz(crossover_hz[1]);
        let g3 = self.g_from_hz(crossover_hz[2]);
        let (bl, _) = self.xover_l.split4(in_l, g1, g2, g3);
        let (br, _) = self.xover_r.split4(in_r, g1, g2, g3);
        (bl, br)
    }

    pub fn process_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        params: &MultibandTransientParams,
        listen_mode: AuditionListenMode,
    ) -> (f64, f64) {
        let is_delta = matches!(
            listen_mode,
            AuditionListenMode::TransientDelta | AuditionListenMode::SustainDelta
        );
        if !params.enabled {
            self.transient_activity_db = [0.0; SPECDYN_TRANSIENT_BANDS];
            self.sustain_activity_db = [0.0; SPECDYN_TRANSIENT_BANDS];
            return if is_delta { (0.0, 0.0) } else { (in_l, in_r) };
        }

        let mut any_solo = false;
        let mut any_active_shaping = false;
        for b in &params.bands {
            if b.solo {
                any_solo = true;
            }
            if b.mute
                || (b.enabled
                    && (b.transient_gain_db.abs() > 1e-6 || b.sustain_gain_db.abs() > 1e-6))
            {
                any_active_shaping = true;
            }
        }

        if !any_solo && !any_active_shaping && !is_delta {
            self.transient_activity_db = [0.0; SPECDYN_TRANSIENT_BANDS];
            self.sustain_activity_db = [0.0; SPECDYN_TRANSIENT_BANDS];
            return (in_l, in_r);
        }

        let g1 = self.g_from_hz(params.crossover_hz[0]);
        let g2 = self.g_from_hz(params.crossover_hz[1]);
        let g3 = self.g_from_hz(params.crossover_hz[2]);
        let (bands_l, dry_l) = self.xover_l.split4(in_l, g1, g2, g3);
        let (bands_r, dry_r) = self.xover_r.split4(in_r, g1, g2, g3);

        let mut sum_l = 0.0_f64;
        let mut sum_r = 0.0_f64;

        let fast_att_coeff = self.time_coeff(0.03);

        for idx in 0..SPECDYN_TRANSIENT_BANDS {
            let bp = &params.bands[idx];
            let bl = bands_l[idx];
            let br = bands_r[idx];

            let included = if any_solo { bp.solo } else { !bp.mute };
            if !included {
                self.transient_activity_db[idx] = 0.0;
                self.sustain_activity_db[idx] = 0.0;
                continue;
            }

            if !bp.enabled {
                self.transient_activity_db[idx] = 0.0;
                self.sustain_activity_db[idx] = 0.0;
                if !is_delta {
                    sum_l += bl;
                    sum_r += br;
                }
                continue;
            }

            let det = bl.abs().max(br.abs());
            let fast_rel_ms = (bp.fast_attack_ms * 4.0).max(8.0);
            let fast_rel_coeff = self.time_coeff(fast_rel_ms);
            let slow_att_ms = (bp.slow_release_ms * 0.25).clamp(15.0, 40.0);
            let slow_att_coeff = self.time_coeff(slow_att_ms);
            let slow_rel_coeff = self.time_coeff(bp.slow_release_ms);

            let env = &mut self.envelopes[idx];
            let fc = if det > env.fast_env {
                fast_att_coeff
            } else {
                fast_rel_coeff
            };
            env.fast_env = flush_denormal(env.fast_env + fc * (det - env.fast_env));

            let sc = if env.fast_env > env.slow_env {
                slow_att_coeff
            } else {
                slow_rel_coeff
            };
            env.slow_env = flush_denormal(env.slow_env + sc * (env.fast_env - env.slow_env));

            let fast_db = 20.0 * (env.fast_env + 1e-12).log10();
            let slow_db = 20.0 * (env.slow_env + 1e-12).log10();
            let delta_t = (fast_db - slow_db).max(0.0);

            let s_sens = 9.0 / bp.sensitivity.clamp(0.1, 10.0);
            let mu_t = (delta_t / s_sens).clamp(0.0, 1.0);
            let mu_s = 1.0 - mu_t;

            let t_db = mu_t * bp.transient_gain_db;
            let s_db = mu_s * bp.sustain_gain_db;
            self.transient_activity_db[idx] = t_db as f32;
            self.sustain_activity_db[idx] = s_db as f32;

            let gain_lin = match listen_mode {
                AuditionListenMode::TransientDelta => {
                    if bp.transient_gain_db.abs() > 1e-6 {
                        10.0_f64.powf(t_db / 20.0) - 1.0
                    } else {
                        mu_t
                    }
                }
                AuditionListenMode::SustainDelta => {
                    if bp.sustain_gain_db.abs() > 1e-6 {
                        10.0_f64.powf(s_db / 20.0) - 1.0
                    } else {
                        mu_s
                    }
                }
                _ => 10.0_f64.powf((t_db + s_db) / 20.0),
            };

            sum_l += bl * gain_lin;
            sum_r += br * gain_lin;
        }

        if is_delta {
            (sum_l, sum_r)
        } else {
            let wet = params.wet_mix.clamp(0.0, 1.0);
            (
                dry_l * (1.0 - wet) + sum_l * wet,
                dry_r * (1.0 - wet) + sum_r * wet,
            )
        }
    }
}
