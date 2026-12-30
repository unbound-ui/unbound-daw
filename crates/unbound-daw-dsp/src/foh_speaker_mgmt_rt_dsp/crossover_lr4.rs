use core::f64::consts::{FRAC_1_SQRT_2, TAU};

use crate::foh_speaker_mgmt_rt_dsp::params::{FOH_WAY_COUNT, FohWayConfig, flush_denormal};

#[derive(Debug, Clone, Copy)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Default for Biquad {
    fn default() -> Self {
        Self::identity()
    }
}

impl Biquad {
    pub const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn set_identity(&mut self) {
        self.b0 = 1.0;
        self.b1 = 0.0;
        self.b2 = 0.0;
        self.a1 = 0.0;
        self.a2 = 0.0;
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(out)
    }

    pub fn set_lowpass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let safe_q = q.max(0.05);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_minus_cos = 1.0 - cos_w0;
        self.b0 = (one_minus_cos * 0.5) * inv_a0;
        self.b1 = one_minus_cos * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn set_highpass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let safe_q = q.max(0.05);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let one_plus_cos = 1.0 + cos_w0;
        self.b0 = (one_plus_cos * 0.5) * inv_a0;
        self.b1 = (-one_plus_cos) * inv_a0;
        self.b2 = self.b0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub fn set_allpass(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let safe_q = q.max(0.05);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (1.0 - alpha) * inv_a0;
        self.b1 = (-2.0 * cos_w0) * inv_a0;
        self.b2 = 1.0;
        self.a1 = self.b1;
        self.a2 = self.b0;
    }

    pub fn set_peaking(&mut self, sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let safe_q = q.max(0.05);
        let a = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * safe_q);
        let inv_a0 = 1.0 / (1.0 + alpha / a);
        self.b0 = (1.0 + alpha * a) * inv_a0;
        self.b1 = (-2.0 * cos_w0) * inv_a0;
        self.b2 = (1.0 - alpha * a) * inv_a0;
        self.a1 = (-2.0 * cos_w0) * inv_a0;
        self.a2 = (1.0 - alpha / a) * inv_a0;
    }

    pub fn set_low_shelf(&mut self, sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let safe_q = q.max(0.05);
        let a = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * safe_q);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let inv_a0 = 1.0 / ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        self.b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha) * inv_a0;
        self.b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0) * inv_a0;
        self.b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        self.a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0) * inv_a0;
        self.a2 = ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    pub fn set_high_shelf(&mut self, sample_rate_hz: f64, freq_hz: f64, gain_db: f64, q: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let safe_q = q.max(0.05);
        let a = 10.0_f64.powf(gain_db * 0.025);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * safe_q);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let inv_a0 = 1.0 / ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        self.b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha) * inv_a0;
        self.b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0) * inv_a0;
        self.b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
        self.a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0) * inv_a0;
        self.a2 = ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Lr4Stage {
    s1: Biquad,
    s2: Biquad,
    enabled: bool,
}

impl Lr4Stage {
    pub fn reset(&mut self) {
        self.s1.reset();
        self.s2.reset();
    }

    pub fn set_lowpass(&mut self, sample_rate_hz: f64, freq_hz: f64, enabled: bool) {
        self.enabled = enabled;
        if enabled {
            self.s1.set_lowpass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
            self.s2.set_lowpass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        } else {
            self.s1.set_identity();
            self.s2.set_identity();
        }
    }

    pub fn set_highpass(&mut self, sample_rate_hz: f64, freq_hz: f64, enabled: bool) {
        self.enabled = enabled;
        if enabled {
            self.s1.set_highpass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
            self.s2.set_highpass(sample_rate_hz, freq_hz, FRAC_1_SQRT_2);
        } else {
            self.s1.set_identity();
            self.s2.set_identity();
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> f64 {
        if !self.enabled {
            return input;
        }
        let mid = self.s1.process(input);
        self.s2.process(mid)
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FourWayLr4Crossover {
    phase_matched: bool,
    mid_lp: Lr4Stage,
    mid_hp: Lr4Stage,
    low_lp: Lr4Stage,
    low_hp: Lr4Stage,
    high_lp: Lr4Stage,
    high_hp: Lr4Stage,
    ap_match_low: Biquad,
    ap_match_high: Biquad,
    indep_hpf: [Lr4Stage; FOH_WAY_COUNT],
    indep_lpf: [Lr4Stage; FOH_WAY_COUNT],
}

impl FourWayLr4Crossover {
    pub fn reset(&mut self) {
        self.mid_lp.reset();
        self.mid_hp.reset();
        self.low_lp.reset();
        self.low_hp.reset();
        self.high_lp.reset();
        self.high_hp.reset();
        self.ap_match_low.reset();
        self.ap_match_high.reset();
        for stage in &mut self.indep_hpf {
            stage.reset();
        }
        for stage in &mut self.indep_lpf {
            stage.reset();
        }
    }

    pub fn configure(&mut self, sample_rate_hz: u32, ways: &[FohWayConfig; FOH_WAY_COUNT]) {
        let sr = sample_rate_hz as f64;
        let is_symmetric = !ways[0].hpf_enabled
            && ways[0].lpf_enabled
            && ways[1].hpf_enabled
            && ways[1].lpf_enabled
            && ways[2].hpf_enabled
            && ways[2].lpf_enabled
            && ways[3].hpf_enabled
            && !ways[3].lpf_enabled
            && (ways[0].lpf_hz - ways[1].hpf_hz).abs() < 1.0e-3
            && (ways[1].lpf_hz - ways[2].hpf_hz).abs() < 1.0e-3
            && (ways[2].lpf_hz - ways[3].hpf_hz).abs() < 1.0e-3
            && ways[0].lpf_hz < ways[1].lpf_hz
            && ways[1].lpf_hz < ways[2].lpf_hz;

        self.phase_matched = is_symmetric;
        if is_symmetric {
            let f1 = ways[0].lpf_hz as f64;
            let f2 = ways[1].lpf_hz as f64;
            let f3 = ways[2].lpf_hz as f64;
            self.mid_lp.set_lowpass(sr, f2, true);
            self.mid_hp.set_highpass(sr, f2, true);
            self.low_lp.set_lowpass(sr, f1, true);
            self.low_hp.set_highpass(sr, f1, true);
            self.high_lp.set_lowpass(sr, f3, true);
            self.high_hp.set_highpass(sr, f3, true);
            self.ap_match_high.set_allpass(sr, f3, FRAC_1_SQRT_2);
            self.ap_match_low.set_allpass(sr, f1, FRAC_1_SQRT_2);
        } else {
            for (idx, w) in ways.iter().enumerate() {
                self.indep_hpf[idx].set_highpass(sr, w.hpf_hz as f64, w.hpf_enabled);
                self.indep_lpf[idx].set_lowpass(sr, w.lpf_hz as f64, w.lpf_enabled);
            }
        }
    }

    #[inline]
    pub fn process(&mut self, input: f64) -> [f64; FOH_WAY_COUNT] {
        if self.phase_matched {
            let low_branch = self.ap_match_high.process(self.mid_lp.process(input));
            let high_branch = self.ap_match_low.process(self.mid_hp.process(input));
            let sub = self.low_lp.process(low_branch);
            let low_mid = self.low_hp.process(low_branch);
            let high_mid = self.high_lp.process(high_branch);
            let high_freq = self.high_hp.process(high_branch);
            [sub, low_mid, high_mid, high_freq]
        } else {
            let mut out = [0.0_f64; FOH_WAY_COUNT];
            for idx in 0..FOH_WAY_COUNT {
                let hp = self.indep_hpf[idx].process(input);
                out[idx] = self.indep_lpf[idx].process(hp);
            }
            out
        }
    }
}
