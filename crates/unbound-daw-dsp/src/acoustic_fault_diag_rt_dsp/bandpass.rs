use core::f32::consts::TAU;

use super::config::flush_state;

#[derive(Debug, Clone, Copy)]
pub(crate) struct OnePoleBandpass {
    lpf_alpha: f32,
    hpf_alpha: f32,
    lpf_z1: f32,
    hpf_z1: f32,
    hpf_x1: f32,
}

impl OnePoleBandpass {
    pub(crate) fn new(sample_rate_hz: f32, low_hz: f32, high_hz: f32) -> Self {
        let dt = 1.0 / sample_rate_hz;
        let rc_lpf = 1.0 / (TAU * high_hz);
        let lpf_alpha = dt / (rc_lpf + dt);
        let rc_hpf = 1.0 / (TAU * low_hz);
        let hpf_alpha = rc_hpf / (rc_hpf + dt);
        Self {
            lpf_alpha,
            hpf_alpha,
            lpf_z1: 0.0,
            hpf_z1: 0.0,
            hpf_x1: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.lpf_z1 = 0.0;
        self.hpf_z1 = 0.0;
        self.hpf_x1 = 0.0;
    }

    #[inline]
    pub(crate) fn process_sample(&mut self, input: f32) -> f32 {
        let hpf = self.hpf_alpha * (self.hpf_z1 + input - self.hpf_x1);
        self.hpf_x1 = flush_state(input);
        self.hpf_z1 = flush_state(hpf);
        let lpf = self.lpf_z1 + self.lpf_alpha * (self.hpf_z1 - self.lpf_z1);
        self.lpf_z1 = flush_state(lpf);
        self.lpf_z1
    }
}
