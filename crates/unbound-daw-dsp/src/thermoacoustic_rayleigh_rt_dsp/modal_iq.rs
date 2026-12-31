use core::f32::consts::TAU;

use super::config::{MAX_RT_COMBUSTOR_MODES, ThermoacousticRtConfig};

#[derive(Debug, Clone, Copy)]
pub(crate) struct ModalIqBank {
    phases_rad: [f32; MAX_RT_COMBUSTOR_MODES],
    p_s1_re: [f32; MAX_RT_COMBUSTOR_MODES],
    p_s1_im: [f32; MAX_RT_COMBUSTOR_MODES],
    q_s1_re: [f32; MAX_RT_COMBUSTOR_MODES],
    q_s1_im: [f32; MAX_RT_COMBUSTOR_MODES],
    pub(crate) p_iq_re: [f32; MAX_RT_COMBUSTOR_MODES],
    pub(crate) p_iq_im: [f32; MAX_RT_COMBUSTOR_MODES],
    pub(crate) q_iq_re: [f32; MAX_RT_COMBUSTOR_MODES],
    pub(crate) q_iq_im: [f32; MAX_RT_COMBUSTOR_MODES],
}

impl ModalIqBank {
    pub(crate) fn new() -> Self {
        Self {
            phases_rad: [0.0; MAX_RT_COMBUSTOR_MODES],
            p_s1_re: [0.0; MAX_RT_COMBUSTOR_MODES],
            p_s1_im: [0.0; MAX_RT_COMBUSTOR_MODES],
            q_s1_re: [0.0; MAX_RT_COMBUSTOR_MODES],
            q_s1_im: [0.0; MAX_RT_COMBUSTOR_MODES],
            p_iq_re: [0.0; MAX_RT_COMBUSTOR_MODES],
            p_iq_im: [0.0; MAX_RT_COMBUSTOR_MODES],
            q_iq_re: [0.0; MAX_RT_COMBUSTOR_MODES],
            q_iq_im: [0.0; MAX_RT_COMBUSTOR_MODES],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.phases_rad = [0.0; MAX_RT_COMBUSTOR_MODES];
        self.p_s1_re = [0.0; MAX_RT_COMBUSTOR_MODES];
        self.p_s1_im = [0.0; MAX_RT_COMBUSTOR_MODES];
        self.q_s1_re = [0.0; MAX_RT_COMBUSTOR_MODES];
        self.q_s1_im = [0.0; MAX_RT_COMBUSTOR_MODES];
        self.p_iq_re = [0.0; MAX_RT_COMBUSTOR_MODES];
        self.p_iq_im = [0.0; MAX_RT_COMBUSTOR_MODES];
        self.q_iq_re = [0.0; MAX_RT_COMBUSTOR_MODES];
        self.q_iq_im = [0.0; MAX_RT_COMBUSTOR_MODES];
    }

    #[inline]
    pub(crate) fn step_sample(&mut self, config: &ThermoacousticRtConfig, p: f32, q: f32) {
        let alpha = config.iq_smoothing_alpha;
        let inv_fs = 1.0 / config.sample_rate_hz;
        for idx in 0..config.active_mode_count {
            let phase = self.phases_rad[idx];
            let (sin_val, cos_val) = phase.sin_cos();

            let p_re_in = p * cos_val;
            let p_im_in = -p * sin_val;
            let q_re_in = q * cos_val;
            let q_im_in = -q * sin_val;

            let p1_re = self.p_s1_re[idx] + alpha * (p_re_in - self.p_s1_re[idx]);
            let p1_im = self.p_s1_im[idx] + alpha * (p_im_in - self.p_s1_im[idx]);
            let q1_re = self.q_s1_re[idx] + alpha * (q_re_in - self.q_s1_re[idx]);
            let q1_im = self.q_s1_im[idx] + alpha * (q_im_in - self.q_s1_im[idx]);

            self.p_s1_re[idx] = p1_re;
            self.p_s1_im[idx] = p1_im;
            self.q_s1_re[idx] = q1_re;
            self.q_s1_im[idx] = q1_im;

            self.p_iq_re[idx] += alpha * (p1_re - self.p_iq_re[idx]);
            self.p_iq_im[idx] += alpha * (p1_im - self.p_iq_im[idx]);
            self.q_iq_re[idx] += alpha * (q1_re - self.q_iq_re[idx]);
            self.q_iq_im[idx] += alpha * (q1_im - self.q_iq_im[idx]);

            let mut next_phase = phase + TAU * config.mode_center_freqs_hz[idx] * inv_fs;
            if next_phase >= TAU {
                next_phase -= TAU;
            }
            self.phases_rad[idx] = next_phase;
        }
    }
}
