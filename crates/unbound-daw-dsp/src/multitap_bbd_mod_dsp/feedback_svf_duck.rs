use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use crate::smoother::ParamSmoother;

use super::plan_dto::{
    DuckingSnapshot, FeedbackMatrixSnapshot, clamp_finite_f64, db_to_linear_f64, sanitize_f64,
};
use super::telemetry::MODFX_FREQ_RESPONSE_BINS;

#[derive(Clone, Copy, Default)]
struct TptSvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl TptSvfState {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process_lp(&mut self, x: f64, g: f64, q: f64) -> f64 {
        let k = 1.0 / q.max(0.5);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = sanitize_f64(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_f64(2.0 * v2 - self.ic2eq);
        sanitize_f64(v2)
    }

    #[inline]
    fn process_hp(&mut self, x: f64, g: f64, q: f64) -> f64 {
        let k = 1.0 / q.max(0.5);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = sanitize_f64(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_f64(2.0 * v2 - self.ic2eq);
        sanitize_f64(x - k * v1 - v2)
    }
}

pub fn compute_feedback_filter_mag_db(
    low_cut_hz: f64,
    high_cut_hz: f64,
    resonance_q: f64,
    sample_rate: f64,
) -> [f32; MODFX_FREQ_RESPONSE_BINS] {
    let sr = sample_rate.max(8_000.0);
    let nyq_limit = sr * 0.45;
    let hi_hz = high_cut_hz.clamp(200.0, nyq_limit);
    let lo_hz = low_cut_hz.clamp(20.0, (hi_hz * 0.9).max(20.0));
    let q_lp = resonance_q.clamp(0.5, 8.0);
    let q_hp = FRAC_1_SQRT_2;

    let g_lp = (PI * hi_hz / sr).tan();
    let g_hp = (PI * lo_hz / sr).tan();
    let g_lp2 = g_lp * g_lp;
    let g_hp2 = g_hp * g_hp;

    let mut out = [0.0_f32; MODFX_FREQ_RESPONSE_BINS];
    let f_min = 20.0_f64;
    let f_max = 20_000.0_f64.min(nyq_limit);
    let ratio = f_max / f_min;
    let denom_bins = (MODFX_FREQ_RESPONSE_BINS - 1) as f64;

    for (k, bin) in out.iter_mut().enumerate() {
        let freq = f_min * ratio.powf((k as f64) / denom_bins);
        let omega = (PI * freq / sr).tan();
        let w2 = omega * omega;

        let lp_re = g_lp2 - w2;
        let lp_im = omega * g_lp / q_lp;
        let lp_mag = g_lp2 / (lp_re * lp_re + lp_im * lp_im).sqrt().max(1e-18);

        let hp_re = g_hp2 - w2;
        let hp_im = omega * g_hp / q_hp;
        let hp_mag = w2 / (hp_re * hp_re + hp_im * hp_im).sqrt().max(1e-18);

        let total = (lp_mag * hp_mag).max(1e-6);
        *bin = (20.0 * total.log10()).clamp(-60.0, 24.0) as f32;
    }

    out
}

pub(crate) struct FeedbackSvfFilter {
    sample_rate: f64,
    hp_l: TptSvfState,
    hp_r: TptSvfState,
    lp_l: TptSvfState,
    lp_r: TptSvfState,
    low_cut_smoother: ParamSmoother,
    high_cut_smoother: ParamSmoother,
    q_smoother: ParamSmoother,
    target_low_cut_hz: f64,
    target_high_cut_hz: f64,
    target_q: f64,
}

impl FeedbackSvfFilter {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(1.0);
        Self {
            sample_rate: sr,
            hp_l: TptSvfState::default(),
            hp_r: TptSvfState::default(),
            lp_l: TptSvfState::default(),
            lp_r: TptSvfState::default(),
            low_cut_smoother: ParamSmoother::new(80.0, 12.0, sr),
            high_cut_smoother: ParamSmoother::new(12_000.0, 12.0, sr),
            q_smoother: ParamSmoother::new(FRAC_1_SQRT_2, 12.0, sr),
            target_low_cut_hz: 80.0,
            target_high_cut_hz: 12_000.0,
            target_q: FRAC_1_SQRT_2,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.hp_l.reset();
        self.hp_r.reset();
        self.lp_l.reset();
        self.lp_r.reset();
        self.low_cut_smoother.reset(self.target_low_cut_hz);
        self.high_cut_smoother.reset(self.target_high_cut_hz);
        self.q_smoother.reset(self.target_q);
    }

    pub(crate) fn configure(
        &mut self,
        spec: &FeedbackMatrixSnapshot,
    ) -> [f32; MODFX_FREQ_RESPONSE_BINS] {
        let nyq_limit = self.sample_rate * 0.45;
        let hi_hz = clamp_finite_f64(
            f64::from(spec.feedback_high_cut_hz),
            200.0,
            nyq_limit,
            12_000.0,
        );
        let lo_hz = clamp_finite_f64(
            f64::from(spec.feedback_low_cut_hz),
            20.0,
            (hi_hz * 0.9).max(20.0),
            80.0,
        );
        let q = clamp_finite_f64(
            f64::from(spec.feedback_resonance_q),
            0.5,
            8.0,
            FRAC_1_SQRT_2,
        );

        self.target_low_cut_hz = lo_hz;
        self.target_high_cut_hz = hi_hz;
        self.target_q = q;
        self.low_cut_smoother.set_target(lo_hz);
        self.high_cut_smoother.set_target(hi_hz);
        self.q_smoother.set_target(q);

        compute_feedback_filter_mag_db(lo_hz, hi_hz, q, self.sample_rate)
    }

    #[inline]
    pub(crate) fn process(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let nyq_limit = self.sample_rate * 0.45;
        let lo_hz = self.low_cut_smoother.next().clamp(20.0, nyq_limit);
        let hi_hz = self.high_cut_smoother.next().clamp(200.0, nyq_limit);
        let q = self.q_smoother.next().clamp(0.5, 8.0);

        let g_hp = (PI * lo_hz / self.sample_rate).tan();
        let g_lp = (PI * hi_hz / self.sample_rate).tan();

        let h_l = self.hp_l.process_hp(in_l, g_hp, FRAC_1_SQRT_2);
        let h_r = self.hp_r.process_hp(in_r, g_hp, FRAC_1_SQRT_2);
        let out_l = self.lp_l.process_lp(h_l, g_lp, q);
        let out_r = self.lp_r.process_lp(h_r, g_lp, q);
        (out_l, out_r)
    }
}

pub(crate) struct SidechainDucker {
    sample_rate: f64,
    enabled: bool,
    use_external_sidechain: bool,
    threshold_db: f64,
    ratio: f64,
    max_depth_db: f64,
    attack_coeff: f64,
    release_coeff: f64,
    sc_hpf_alpha: f64,
    sc_hpf_prev_l: f64,
    sc_hpf_prev_r: f64,
    sc_hpf_state_l: f64,
    sc_hpf_state_r: f64,
    env: f64,
}

impl SidechainDucker {
    pub(crate) fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(1.0);
        Self {
            sample_rate: sr,
            enabled: false,
            use_external_sidechain: false,
            threshold_db: -18.0,
            ratio: 4.0,
            max_depth_db: 18.0,
            attack_coeff: 1.0 - (-1.0 / (0.010 * sr)).exp(),
            release_coeff: 1.0 - (-1.0 / (0.150 * sr)).exp(),
            sc_hpf_alpha: 1.0 / (1.0 + TAU * 80.0 / sr),
            sc_hpf_prev_l: 0.0,
            sc_hpf_prev_r: 0.0,
            sc_hpf_state_l: 0.0,
            sc_hpf_state_r: 0.0,
            env: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.sc_hpf_prev_l = 0.0;
        self.sc_hpf_prev_r = 0.0;
        self.sc_hpf_state_l = 0.0;
        self.sc_hpf_state_r = 0.0;
        self.env = 0.0;
    }

    pub(crate) fn configure(&mut self, spec: &DuckingSnapshot) {
        self.enabled = spec.enabled;
        self.use_external_sidechain = spec.use_external_sidechain;
        self.threshold_db = clamp_finite_f64(f64::from(spec.threshold_db), -60.0, 0.0, -18.0);
        self.ratio = clamp_finite_f64(f64::from(spec.ratio), 1.0, 20.0, 4.0);
        self.max_depth_db = clamp_finite_f64(f64::from(spec.max_depth_db).abs(), 0.0, 36.0, 18.0);

        let attack_ms = clamp_finite_f64(f64::from(spec.attack_ms), 1.0, 100.0, 10.0);
        let release_ms = clamp_finite_f64(f64::from(spec.release_ms), 20.0, 1500.0, 150.0);
        self.attack_coeff =
            (1.0 - (-1.0 / (attack_ms * 0.001 * self.sample_rate)).exp()).clamp(1e-6, 1.0);
        self.release_coeff =
            (1.0 - (-1.0 / (release_ms * 0.001 * self.sample_rate)).exp()).clamp(1e-6, 1.0);

        let hpf_hz = clamp_finite_f64(
            f64::from(spec.sidechain_hpf_hz),
            10.0,
            self.sample_rate * 0.25,
            80.0,
        );
        self.sc_hpf_alpha = if hpf_hz <= 20.5 {
            1.0
        } else {
            (1.0 / (1.0 + TAU * hpf_hz / self.sample_rate)).clamp(0.05, 1.0)
        };
    }

    pub(crate) const fn use_external_sidechain(&self) -> bool {
        self.use_external_sidechain
    }

    #[inline]
    pub(crate) fn process(&mut self, sc_l: f64, sc_r: f64) -> (f64, f64) {
        if !self.enabled || self.max_depth_db <= 1e-6 {
            self.env = sanitize_f64(self.env * (1.0 - self.release_coeff));
            return (1.0, 0.0);
        }

        let fl = if self.sc_hpf_alpha >= 0.9999 {
            sc_l
        } else {
            let y =
                sanitize_f64(self.sc_hpf_alpha * (self.sc_hpf_state_l + sc_l - self.sc_hpf_prev_l));
            self.sc_hpf_prev_l = sc_l;
            self.sc_hpf_state_l = y;
            y
        };
        let fr = if self.sc_hpf_alpha >= 0.9999 {
            sc_r
        } else {
            let y =
                sanitize_f64(self.sc_hpf_alpha * (self.sc_hpf_state_r + sc_r - self.sc_hpf_prev_r));
            self.sc_hpf_prev_r = sc_r;
            self.sc_hpf_state_r = y;
            y
        };

        let det = fl.abs().max(fr.abs());
        let coeff = if det > self.env {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        self.env = sanitize_f64(self.env + coeff * (det - self.env));

        let env_db = 20.0 * self.env.max(1e-9).log10();
        if env_db <= self.threshold_db {
            return (1.0, 0.0);
        }

        let over_db = env_db - self.threshold_db;
        let gr_pos = (over_db * (1.0 - 1.0 / self.ratio)).min(self.max_depth_db);
        let gr_db = -gr_pos;
        let gain_lin = db_to_linear_f64(gr_db);
        (gain_lin, gr_db)
    }
}
