use std::f64::consts::PI;

use super::params::{FOH_WAY_COUNT, FohWayConfig, sanitize_f64};

const BUTTERWORTH_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, Copy)]
pub struct BiquadF64 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadF64 {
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

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn set_coeffs(&mut self, b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) {
        let inv_a0 = if a0.abs() > 1.0e-30 && a0.is_finite() {
            1.0 / a0
        } else {
            1.0
        };
        self.b0 = b0 * inv_a0;
        self.b1 = b1 * inv_a0;
        self.b2 = b2 * inv_a0;
        self.a1 = a1 * inv_a0;
        self.a2 = a2 * inv_a0;
    }

    pub fn set_butterworth_lpf(&mut self, sample_rate_hz: f64, freq_hz: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.475);
        let w0 = 2.0 * PI * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * BUTTERWORTH_Q);
        let b0 = (1.0 - cos_w0) * 0.5;
        let b1 = 1.0 - cos_w0;
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.set_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_butterworth_hpf(&mut self, sample_rate_hz: f64, freq_hz: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.475);
        let w0 = 2.0 * PI * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * BUTTERWORTH_Q);
        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = b0;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.set_coeffs(b0, b1, b2, a0, a1, a2);
    }

    pub fn set_allpass_second_order(&mut self, sample_rate_hz: f64, freq_hz: f64, q: f64) {
        let fc = freq_hz.clamp(10.0, sample_rate_hz * 0.475);
        let safe_q = q.clamp(0.1, 20.0);
        let w0 = 2.0 * PI * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * safe_q);
        let b0 = 1.0 - alpha;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 + alpha;
        let a0 = 1.0 + alpha;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;
        self.set_coeffs(b0, b1, b2, a0, a1, a2);
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let x = sanitize_f64(input);
        let y = self.b0 * x + self.z1;
        self.z1 = sanitize_f64(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = sanitize_f64(self.b2 * x - self.a2 * y);
        sanitize_f64(y)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Lr4Filter {
    stage1: BiquadF64,
    stage2: BiquadF64,
    enabled: bool,
}

impl Lr4Filter {
    pub const fn bypassed() -> Self {
        Self {
            stage1: BiquadF64::identity(),
            stage2: BiquadF64::identity(),
            enabled: false,
        }
    }

    pub fn reset(&mut self) {
        self.stage1.reset();
        self.stage2.reset();
    }

    pub fn configure_lpf(&mut self, sample_rate_hz: f64, freq_hz: f64, enabled: bool) {
        self.enabled = enabled;
        if enabled {
            self.stage1.set_butterworth_lpf(sample_rate_hz, freq_hz);
            self.stage2.set_butterworth_lpf(sample_rate_hz, freq_hz);
        } else {
            self.stage1 = BiquadF64::identity();
            self.stage2 = BiquadF64::identity();
        }
    }

    pub fn configure_hpf(&mut self, sample_rate_hz: f64, freq_hz: f64, enabled: bool) {
        self.enabled = enabled;
        if enabled {
            self.stage1.set_butterworth_hpf(sample_rate_hz, freq_hz);
            self.stage2.set_butterworth_hpf(sample_rate_hz, freq_hz);
        } else {
            self.stage1 = BiquadF64::identity();
            self.stage2 = BiquadF64::identity();
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        if !self.enabled {
            return input;
        }
        let mid = self.stage1.process_sample(input);
        self.stage2.process_sample(mid)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct FourWayCrossover {
    tree_aligned: bool,
    mid_lp: Lr4Filter,
    mid_hp: Lr4Filter,
    low_ap_f3: BiquadF64,
    high_ap_f1: BiquadF64,
    low_lp: Lr4Filter,
    low_hp: Lr4Filter,
    high_lp: Lr4Filter,
    high_hp: Lr4Filter,
    ind_hpf: [Lr4Filter; FOH_WAY_COUNT],
    ind_lpf: [Lr4Filter; FOH_WAY_COUNT],
}

impl FourWayCrossover {
    pub fn new(sample_rate_hz: u32, ways: &[FohWayConfig; FOH_WAY_COUNT]) -> Self {
        let mut xover = Self {
            tree_aligned: false,
            mid_lp: Lr4Filter::bypassed(),
            mid_hp: Lr4Filter::bypassed(),
            low_ap_f3: BiquadF64::identity(),
            high_ap_f1: BiquadF64::identity(),
            low_lp: Lr4Filter::bypassed(),
            low_hp: Lr4Filter::bypassed(),
            high_lp: Lr4Filter::bypassed(),
            high_hp: Lr4Filter::bypassed(),
            ind_hpf: [Lr4Filter::bypassed(); FOH_WAY_COUNT],
            ind_lpf: [Lr4Filter::bypassed(); FOH_WAY_COUNT],
        };
        xover.update(sample_rate_hz, ways);
        xover
    }

    pub fn reset(&mut self) {
        self.mid_lp.reset();
        self.mid_hp.reset();
        self.low_ap_f3.reset();
        self.high_ap_f1.reset();
        self.low_lp.reset();
        self.low_hp.reset();
        self.high_lp.reset();
        self.high_hp.reset();
        for f in &mut self.ind_hpf {
            f.reset();
        }
        for f in &mut self.ind_lpf {
            f.reset();
        }
    }

    pub fn update(&mut self, sample_rate_hz: u32, ways: &[FohWayConfig; FOH_WAY_COUNT]) {
        let sr = sample_rate_hz as f64;
        let is_contiguous = !ways[0].hpf_enabled
            && ways[0].lpf_enabled
            && ways[1].hpf_enabled
            && ways[1].lpf_enabled
            && ways[2].hpf_enabled
            && ways[2].lpf_enabled
            && ways[3].hpf_enabled
            && !ways[3].lpf_enabled
            && (ways[0].lpf_hz - ways[1].hpf_hz).abs() < 1.0e-2
            && (ways[1].lpf_hz - ways[2].hpf_hz).abs() < 1.0e-2
            && (ways[2].lpf_hz - ways[3].hpf_hz).abs() < 1.0e-2
            && ways[0].lpf_hz < ways[1].lpf_hz
            && ways[1].lpf_hz < ways[2].lpf_hz;

        self.tree_aligned = is_contiguous;
        if is_contiguous {
            let f1 = ways[0].lpf_hz as f64;
            let f2 = ways[1].lpf_hz as f64;
            let f3 = ways[2].lpf_hz as f64;
            self.mid_lp.configure_lpf(sr, f2, true);
            self.mid_hp.configure_hpf(sr, f2, true);
            self.low_ap_f3
                .set_allpass_second_order(sr, f3, BUTTERWORTH_Q);
            self.high_ap_f1
                .set_allpass_second_order(sr, f1, BUTTERWORTH_Q);
            self.low_lp.configure_lpf(sr, f1, true);
            self.low_hp.configure_hpf(sr, f1, true);
            self.high_lp.configure_lpf(sr, f3, true);
            self.high_hp.configure_hpf(sr, f3, true);
        } else {
            for (idx, way) in ways.iter().enumerate() {
                self.ind_hpf[idx].configure_hpf(sr, way.hpf_hz as f64, way.hpf_enabled);
                self.ind_lpf[idx].configure_lpf(sr, way.lpf_hz as f64, way.lpf_enabled);
            }
        }
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> [f64; FOH_WAY_COUNT] {
        if self.tree_aligned {
            let low_band = self
                .low_ap_f3
                .process_sample(self.mid_lp.process_sample(input));
            let high_band = self
                .high_ap_f1
                .process_sample(self.mid_hp.process_sample(input));
            let sub = self.low_lp.process_sample(low_band);
            let low_mid = self.low_hp.process_sample(low_band);
            let high_mid = self.high_lp.process_sample(high_band);
            let high_freq = self.high_hp.process_sample(high_band);
            [sub, low_mid, high_mid, high_freq]
        } else {
            let mut out = [0.0_f64; FOH_WAY_COUNT];
            for idx in 0..FOH_WAY_COUNT {
                let hp = self.ind_hpf[idx].process_sample(input);
                out[idx] = self.ind_lpf[idx].process_sample(hp);
            }
            out
        }
    }
}
