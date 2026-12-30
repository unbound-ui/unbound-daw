use std::f64::consts::{FRAC_1_SQRT_2, PI};

use crate::smoother::flush_denormal;

use super::params::{
    ChannelProcessingMode, DynamicEqNodeParams, EqFilterShape, SPECDYN_MAX_EQ_NODES,
};

#[derive(Debug, Clone, Copy, Default)]
pub struct TptSvfCoeffs {
    pub a1: f64,
    pub a2: f64,
    pub a3: f64,
    pub m0: f64,
    pub m1: f64,
    pub m2: f64,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct TptSvfState {
    ic1eq: f64,
    ic2eq: f64,
}

impl TptSvfState {
    pub fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    pub fn process(&mut self, v0: f64, c: &TptSvfCoeffs) -> f64 {
        let safe_v0 = if v0.is_finite() { v0 } else { 0.0 };
        let v3 = safe_v0 - self.ic2eq;
        let v1 = c.a1 * self.ic1eq + c.a2 * v3;
        let v2 = self.ic2eq + c.a2 * self.ic1eq + c.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        if !self.ic1eq.is_finite() || !self.ic2eq.is_finite() {
            self.ic1eq = 0.0;
            self.ic2eq = 0.0;
            return safe_v0;
        }
        let out = c.m0 * safe_v0 + c.m1 * v1 + c.m2 * v2;
        if out.is_finite() {
            flush_denormal(out)
        } else {
            0.0
        }
    }
}

pub fn compute_tpt_svf_coeffs(
    shape: EqFilterShape,
    freq_hz: f64,
    q: f64,
    gain_db: f64,
    sample_rate_hz: f64,
) -> TptSvfCoeffs {
    let nyquist_limit = (sample_rate_hz * 0.48).max(40.0);
    let fc = freq_hz.clamp(20.0, nyquist_limit);
    let q_clamped = q.clamp(0.1, 24.0);
    let g0 = (PI * fc / sample_rate_hz).tan().clamp(1e-6, 100.0);
    let a_amp = 10.0_f64.powf(gain_db.clamp(-36.0, 36.0) / 40.0);

    match shape {
        EqFilterShape::Bell => {
            let g = g0;
            let k = 1.0 / (q_clamped * a_amp);
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            TptSvfCoeffs {
                a1,
                a2,
                a3,
                m0: 1.0,
                m1: k * (a_amp * a_amp - 1.0),
                m2: 0.0,
            }
        }
        EqFilterShape::LowShelf => {
            let g = (g0 / a_amp.sqrt()).clamp(1e-6, 100.0);
            let k = 1.0 / q_clamped;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            TptSvfCoeffs {
                a1,
                a2,
                a3,
                m0: 1.0,
                m1: k * (a_amp - 1.0),
                m2: a_amp * a_amp - 1.0,
            }
        }
        EqFilterShape::HighShelf => {
            let g = (g0 * a_amp.sqrt()).clamp(1e-6, 100.0);
            let k = 1.0 / q_clamped;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            TptSvfCoeffs {
                a1,
                a2,
                a3,
                m0: a_amp * a_amp,
                m1: k * (1.0 - a_amp) * a_amp,
                m2: 1.0 - a_amp * a_amp,
            }
        }
        EqFilterShape::TiltShelf => {
            let g = g0;
            let k = 1.0 / q_clamped;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            TptSvfCoeffs {
                a1,
                a2,
                a3,
                m0: a_amp,
                m1: k * (1.0 - a_amp),
                m2: (1.0 / a_amp) - a_amp,
            }
        }
        EqFilterShape::LowCut => {
            let g = g0;
            let k = 1.0 / q_clamped;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            TptSvfCoeffs {
                a1,
                a2,
                a3,
                m0: 1.0,
                m1: -k,
                m2: -1.0,
            }
        }
        EqFilterShape::HighCut => {
            let g = g0;
            let k = 1.0 / q_clamped;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            TptSvfCoeffs {
                a1,
                a2,
                a3,
                m0: 0.0,
                m1: 0.0,
                m2: 1.0,
            }
        }
        EqFilterShape::Notch => {
            let g = g0;
            let k = 1.0 / q_clamped;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            TptSvfCoeffs {
                a1,
                a2,
                a3,
                m0: 1.0,
                m1: -k,
                m2: 0.0,
            }
        }
        EqFilterShape::BandPass => {
            let g = g0;
            let k = 1.0 / q_clamped;
            let a1 = 1.0 / (1.0 + g * (g + k));
            let a2 = g * a1;
            let a3 = g * a2;
            TptSvfCoeffs {
                a1,
                a2,
                a3,
                m0: 0.0,
                m1: k,
                m2: 0.0,
            }
        }
    }
}

#[derive(Debug, Clone)]
struct DynamicEqNodeState {
    filter_l: TptSvfState,
    filter_r: TptSvfState,
    det_filter: TptSvfState,
    solo_filter_l: TptSvfState,
    solo_filter_r: TptSvfState,
    rms_power: f64,
    peak_env: f64,
    auto_ref_db: f64,
    current_dyn_gain_db: f64,
}

impl Default for DynamicEqNodeState {
    fn default() -> Self {
        Self {
            filter_l: TptSvfState::default(),
            filter_r: TptSvfState::default(),
            det_filter: TptSvfState::default(),
            solo_filter_l: TptSvfState::default(),
            solo_filter_r: TptSvfState::default(),
            rms_power: 0.0,
            peak_env: 0.0,
            auto_ref_db: -36.0,
            current_dyn_gain_db: 0.0,
        }
    }
}

impl DynamicEqNodeState {
    fn reset(&mut self) {
        self.filter_l.reset();
        self.filter_r.reset();
        self.det_filter.reset();
        self.solo_filter_l.reset();
        self.solo_filter_r.reset();
        self.rms_power = 0.0;
        self.peak_env = 0.0;
        self.auto_ref_db = -36.0;
        self.current_dyn_gain_db = 0.0;
    }
}

#[derive(Debug, Clone)]
pub struct TptSvfDynamicEqBank {
    sample_rate_hz: f64,
    nodes: [DynamicEqNodeState; SPECDYN_MAX_EQ_NODES],
    last_dynamic_gains_db: [f32; SPECDYN_MAX_EQ_NODES],
}

impl TptSvfDynamicEqBank {
    pub fn new(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            nodes: std::array::from_fn(|_| DynamicEqNodeState::default()),
            last_dynamic_gains_db: [0.0; SPECDYN_MAX_EQ_NODES],
        }
    }

    pub fn reset(&mut self) {
        for node in &mut self.nodes {
            node.reset();
        }
        self.last_dynamic_gains_db = [0.0; SPECDYN_MAX_EQ_NODES];
    }

    pub fn last_dynamic_gains_db(&self) -> [f32; SPECDYN_MAX_EQ_NODES] {
        self.last_dynamic_gains_db
    }

    fn time_coeff(&self, ms: f64) -> f64 {
        let samples = (ms.max(0.05) * 0.001 * self.sample_rate_hz).max(1.0);
        (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
    }

    #[inline]
    fn extract_channel_signal(mode: ChannelProcessingMode, l: f64, r: f64) -> f64 {
        match mode {
            ChannelProcessingMode::Stereo => 0.5 * (l + r),
            ChannelProcessingMode::Mid => (l + r) * FRAC_1_SQRT_2,
            ChannelProcessingMode::Side => (l - r) * FRAC_1_SQRT_2,
            ChannelProcessingMode::Left => l,
            ChannelProcessingMode::Right => r,
        }
    }

    #[inline]
    fn detector_shape(shape: EqFilterShape) -> EqFilterShape {
        match shape {
            EqFilterShape::LowShelf | EqFilterShape::LowCut => EqFilterShape::HighCut,
            EqFilterShape::HighShelf | EqFilterShape::HighCut => EqFilterShape::LowCut,
            _ => EqFilterShape::BandPass,
        }
    }

    pub fn process_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        sc_l: f64,
        sc_r: f64,
        has_external_sc: bool,
        params: &[DynamicEqNodeParams; SPECDYN_MAX_EQ_NODES],
    ) -> (f64, f64) {
        let mut any_solo = false;
        for p in params {
            if p.enabled && p.solo {
                any_solo = true;
                break;
            }
        }

        let mut l = in_l;
        let mut r = in_r;
        let mut solo_sum_l = 0.0_f64;
        let mut solo_sum_r = 0.0_f64;

        let rms_alpha = self.time_coeff(12.0);
        let peak_att = self.time_coeff(0.5);
        let peak_rel = self.time_coeff(40.0);
        let auto_alpha = self.time_coeff(500.0);

        for idx in 0..SPECDYN_MAX_EQ_NODES {
            let p = &params[idx];
            if !p.enabled {
                self.last_dynamic_gains_db[idx] = 0.0;
                continue;
            }

            let state = &mut self.nodes[idx];

            let mut dyn_gain_db = 0.0_f64;
            if p.dynamic_enabled && p.dynamic_range_db.abs() > 1e-6 {
                let (det_in_l, det_in_r) = if p.use_external_sidechain {
                    if has_external_sc {
                        (sc_l, sc_r)
                    } else {
                        (0.0, 0.0)
                    }
                } else {
                    (l, r)
                };
                let det_mono = Self::extract_channel_signal(p.channel_mode, det_in_l, det_in_r);
                let det_c = compute_tpt_svf_coeffs(
                    Self::detector_shape(p.shape),
                    p.freq_hz,
                    p.q.clamp(0.5, 6.0),
                    0.0,
                    self.sample_rate_hz,
                );
                let det_band = state.det_filter.process(det_mono, &det_c);
                let abs_det = det_band.abs();

                state.rms_power = flush_denormal(
                    state.rms_power + rms_alpha * (det_band * det_band - state.rms_power),
                );
                let peak_coeff = if abs_det > state.peak_env {
                    peak_att
                } else {
                    peak_rel
                };
                state.peak_env =
                    flush_denormal(state.peak_env + peak_coeff * (abs_det - state.peak_env));

                let hybrid = 0.5 * state.rms_power.max(0.0).sqrt() + 0.5 * state.peak_env;
                let level_db = 20.0 * (hybrid + 1e-12).log10();

                state.auto_ref_db =
                    flush_denormal(state.auto_ref_db + auto_alpha * (level_db - state.auto_ref_db));

                let eff_thresh = if p.auto_threshold {
                    state.auto_ref_db + p.threshold_db.clamp(-12.0, 12.0)
                } else {
                    p.threshold_db
                };

                let over = level_db - eff_thresh;
                let w = p.knee_db.max(0.0);
                let excess = if w <= 1e-6 {
                    over.max(0.0)
                } else if over <= -0.5 * w {
                    0.0
                } else if over < 0.5 * w {
                    let t = over + 0.5 * w;
                    (t * t) / (2.0 * w)
                } else {
                    over
                };

                let alpha = (excess / 12.0).clamp(0.0, 1.0);
                let target_dyn_db = alpha * p.dynamic_range_db;

                let env_coeff = if target_dyn_db.abs() > state.current_dyn_gain_db.abs() {
                    let samples = (p.attack_ms.max(0.1) * 0.001 * self.sample_rate_hz).max(1.0);
                    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
                } else {
                    let samples = (p.release_ms.max(5.0) * 0.001 * self.sample_rate_hz).max(1.0);
                    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
                };
                state.current_dyn_gain_db = flush_denormal(
                    state.current_dyn_gain_db
                        + env_coeff * (target_dyn_db - state.current_dyn_gain_db),
                );
                dyn_gain_db = state.current_dyn_gain_db;
            } else {
                state.current_dyn_gain_db = 0.0;
            }

            self.last_dynamic_gains_db[idx] = dyn_gain_db as f32;

            if any_solo && p.solo {
                let solo_c = compute_tpt_svf_coeffs(
                    Self::detector_shape(p.shape),
                    p.freq_hz,
                    p.q.clamp(0.5, 8.0),
                    0.0,
                    self.sample_rate_hz,
                );
                solo_sum_l += state.solo_filter_l.process(in_l, &solo_c);
                solo_sum_r += state.solo_filter_r.process(in_r, &solo_c);
            }

            let total_gain_db = (p.static_gain_db + dyn_gain_db).clamp(-36.0, 36.0);
            let is_unity_gain_shape = matches!(
                p.shape,
                EqFilterShape::Bell
                    | EqFilterShape::LowShelf
                    | EqFilterShape::HighShelf
                    | EqFilterShape::TiltShelf
            );
            if is_unity_gain_shape && total_gain_db.abs() < 1e-12 {
                continue;
            }

            let coeffs =
                compute_tpt_svf_coeffs(p.shape, p.freq_hz, p.q, total_gain_db, self.sample_rate_hz);

            match p.channel_mode {
                ChannelProcessingMode::Stereo => {
                    l = state.filter_l.process(l, &coeffs);
                    r = state.filter_r.process(r, &coeffs);
                }
                ChannelProcessingMode::Mid => {
                    let m = (l + r) * FRAC_1_SQRT_2;
                    let s = (l - r) * FRAC_1_SQRT_2;
                    let m_out = state.filter_l.process(m, &coeffs);
                    l = (m_out + s) * FRAC_1_SQRT_2;
                    r = (m_out - s) * FRAC_1_SQRT_2;
                }
                ChannelProcessingMode::Side => {
                    let m = (l + r) * FRAC_1_SQRT_2;
                    let s = (l - r) * FRAC_1_SQRT_2;
                    let s_out = state.filter_r.process(s, &coeffs);
                    l = (m + s_out) * FRAC_1_SQRT_2;
                    r = (m - s_out) * FRAC_1_SQRT_2;
                }
                ChannelProcessingMode::Left => {
                    l = state.filter_l.process(l, &coeffs);
                }
                ChannelProcessingMode::Right => {
                    r = state.filter_r.process(r, &coeffs);
                }
            }
        }

        if any_solo {
            (solo_sum_l, solo_sum_r)
        } else {
            (l, r)
        }
    }
}
