use std::f64::consts::{PI, SQRT_2};

use crate::smoother::flush_denormal;

use super::config::{
    ConsoleEqConfig, ConsoleEqTopology, EqBandConfig, EqBandShape, FilterSectionConfig,
};
use super::error::ConsoleStripError;

const PROPORTIONAL_Q_KAPPA: f64 = 1.5;

#[derive(Debug, Clone, Copy)]
pub struct BiquadCoeffs {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoeffs {
    pub const fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn first_order_highpass(freq_hz: f64, sample_rate_hz: f64) -> Self {
        let f = freq_hz.clamp(5.0, sample_rate_hz * 0.45);
        let k = (PI * f / sample_rate_hz).tan();
        let norm = 1.0 / (1.0 + k);
        Self {
            b0: norm,
            b1: -norm,
            b2: 0.0,
            a1: (k - 1.0) * norm,
            a2: 0.0,
        }
    }

    pub fn second_order_highpass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let f = freq_hz.clamp(5.0, sample_rate_hz * 0.45);
        let omega = 2.0 * PI * f / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: ((1.0 + cos_w) * 0.5) * inv_a0,
            b1: -(1.0 + cos_w) * inv_a0,
            b2: ((1.0 + cos_w) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn second_order_lowpass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let f = freq_hz.clamp(5.0, sample_rate_hz * 0.45);
        let omega = 2.0 * PI * f / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: ((1.0 - cos_w) * 0.5) * inv_a0,
            b1: (1.0 - cos_w) * inv_a0,
            b2: ((1.0 - cos_w) * 0.5) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn peaking(freq_hz: f64, gain_db: f64, q: f64, sample_rate_hz: f64) -> Self {
        if gain_db.abs() < 1e-6 {
            return Self::bypass();
        }
        let f = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let omega = 2.0 * PI * f / sample_rate_hz;
        let cos_w = omega.cos();
        let alpha = omega.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha / a;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (1.0 + alpha * a) * inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: (1.0 - alpha * a) * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha / a) * inv_a0,
        }
    }

    pub fn low_shelf(freq_hz: f64, gain_db: f64, slope: f64, sample_rate_hz: f64) -> Self {
        if gain_db.abs() < 1e-6 {
            return Self::bypass();
        }
        let f = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let omega = 2.0 * PI * f / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let s = slope.clamp(0.25, 1.5);
        let alpha = (sin_w * 0.5) * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(1e-6).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha)) * inv_a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w)) * inv_a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha)) * inv_a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w)) * inv_a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0,
        }
    }

    pub fn high_shelf(freq_hz: f64, gain_db: f64, slope: f64, sample_rate_hz: f64) -> Self {
        if gain_db.abs() < 1e-6 {
            return Self::bypass();
        }
        let f = freq_hz.clamp(10.0, sample_rate_hz * 0.45);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let omega = 2.0 * PI * f / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let s = slope.clamp(0.25, 1.5);
        let alpha = (sin_w * 0.5) * ((a + 1.0 / a) * (1.0 / s - 1.0) + 2.0).max(1e-6).sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0;
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cos_w + two_sqrt_a_alpha)) * inv_a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w)) * inv_a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cos_w - two_sqrt_a_alpha)) * inv_a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cos_w)) * inv_a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w - two_sqrt_a_alpha) * inv_a0,
        }
    }

    pub fn magnitude_squared(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let cos_2w = (2.0 * omega).cos();
        let sin_2w = (2.0 * omega).sin();

        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -(self.b1 * sin_w + self.b2 * sin_2w);
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -(self.a1 * sin_w + self.a2 * sin_2w);

        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = (den_re * den_re + den_im * den_im).max(1e-24);
        num_sq / den_sq
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    z1: f64,
    z2: f64,
}

impl BiquadState {
    const fn new() -> Self {
        Self { z1: 0.0, z2: 0.0 }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64, coeffs: BiquadCoeffs) -> f64 {
        let output = flush_denormal(coeffs.b0 * input + self.z1);
        self.z1 = flush_denormal(coeffs.b1 * input - coeffs.a1 * output + self.z2);
        self.z2 = flush_denormal(coeffs.b2 * input - coeffs.a2 * output);
        output
    }
}

pub fn effective_band_q(topology: ConsoleEqTopology, base_q: f64, gain_db: f64) -> f64 {
    let abs_gain = gain_db.abs();
    match topology {
        ConsoleEqTopology::ProportionalQ => {
            base_q * (1.0 + PROPORTIONAL_Q_KAPPA * (abs_gain / 12.0))
        }
        ConsoleEqTopology::Inductor1073 => base_q * (0.72 + 0.18 * (abs_gain / 18.0)),
        ConsoleEqTopology::BritishBlack => base_q * (1.08 + 0.12 * (abs_gain / 18.0)),
    }
}

fn shelf_slope_for_topology(topology: ConsoleEqTopology, base_q: f64) -> f64 {
    match topology {
        ConsoleEqTopology::Inductor1073 => (0.62 * (base_q / 0.707)).clamp(0.45, 0.85),
        ConsoleEqTopology::BritishBlack => (0.94 * (base_q / 0.707)).clamp(0.65, 1.2),
        ConsoleEqTopology::ProportionalQ => (0.78 * (base_q / 0.707)).clamp(0.55, 1.05),
    }
}

pub fn build_eq_band_coeffs(
    topology: ConsoleEqTopology,
    band: EqBandConfig,
    freq_scale: f64,
    sample_rate_hz: f64,
) -> BiquadCoeffs {
    if !band.enabled || band.gain_db.abs() < 1e-6 {
        return BiquadCoeffs::bypass();
    }
    let freq_hz = (band.freq_hz * freq_scale).clamp(10.0, sample_rate_hz * 0.45);
    match band.shape {
        EqBandShape::Bell => {
            let q = effective_band_q(topology, band.q, band.gain_db);
            BiquadCoeffs::peaking(freq_hz, band.gain_db, q, sample_rate_hz)
        }
        EqBandShape::LowShelf => {
            let slope = shelf_slope_for_topology(topology, band.q);
            BiquadCoeffs::low_shelf(freq_hz, band.gain_db, slope, sample_rate_hz)
        }
        EqBandShape::HighShelf => {
            let slope = shelf_slope_for_topology(topology, band.q);
            BiquadCoeffs::high_shelf(freq_hz, band.gain_db, slope, sample_rate_hz)
        }
    }
}

pub fn evaluate_composite_magnitude_db(
    filters: &FilterSectionConfig,
    eq: &ConsoleEqConfig,
    freq_hz: f64,
    sample_rate_hz: f64,
) -> Result<f64, ConsoleStripError> {
    if !freq_hz.is_finite() || freq_hz <= 0.0 || freq_hz >= sample_rate_hz * 0.5 {
        return Err(ConsoleStripError::InvalidEvaluationFrequency { freq_hz });
    }
    let mut mag_sq = 1.0;

    if filters.hpf_enabled {
        let hp1 = BiquadCoeffs::first_order_highpass(filters.hpf_freq_hz, sample_rate_hz);
        let hp2 = BiquadCoeffs::second_order_highpass(filters.hpf_freq_hz, 1.0, sample_rate_hz);
        mag_sq *= hp1.magnitude_squared(freq_hz, sample_rate_hz);
        mag_sq *= hp2.magnitude_squared(freq_hz, sample_rate_hz);
    }

    if filters.lpf_enabled {
        let lp2 =
            BiquadCoeffs::second_order_lowpass(filters.lpf_freq_hz, 1.0 / SQRT_2, sample_rate_hz);
        mag_sq *= lp2.magnitude_squared(freq_hz, sample_rate_hz);
    }

    if eq.enabled {
        let bands = [eq.low, eq.low_mid, eq.high_mid, eq.high];
        for band in bands {
            let coeffs = build_eq_band_coeffs(eq.topology, band, 1.0, sample_rate_hz);
            mag_sq *= coeffs.magnitude_squared(freq_hz, sample_rate_hz);
        }
    }

    Ok(10.0 * mag_sq.max(1e-24).log10())
}

#[derive(Debug, Clone, Copy)]
pub struct ConsoleFilterSection {
    sample_rate_hz: f64,
    hpf_enabled: bool,
    lpf_enabled: bool,
    hpf1_coeffs: BiquadCoeffs,
    hpf2_coeffs: BiquadCoeffs,
    lpf_coeffs: BiquadCoeffs,
    hpf1_state: [BiquadState; 2],
    hpf2_state: [BiquadState; 2],
    lpf_state: [BiquadState; 2],
}

impl ConsoleFilterSection {
    pub fn new(config: FilterSectionConfig, sample_rate_hz: f64) -> Self {
        let mut section = Self {
            sample_rate_hz,
            hpf_enabled: config.hpf_enabled,
            lpf_enabled: config.lpf_enabled,
            hpf1_coeffs: BiquadCoeffs::bypass(),
            hpf2_coeffs: BiquadCoeffs::bypass(),
            lpf_coeffs: BiquadCoeffs::bypass(),
            hpf1_state: [BiquadState::new(), BiquadState::new()],
            hpf2_state: [BiquadState::new(), BiquadState::new()],
            lpf_state: [BiquadState::new(), BiquadState::new()],
        };
        section.update(config);
        section
    }

    pub fn update(&mut self, config: FilterSectionConfig) {
        self.hpf_enabled = config.hpf_enabled;
        self.lpf_enabled = config.lpf_enabled;
        self.hpf1_coeffs =
            BiquadCoeffs::first_order_highpass(config.hpf_freq_hz, self.sample_rate_hz);
        self.hpf2_coeffs =
            BiquadCoeffs::second_order_highpass(config.hpf_freq_hz, 1.0, self.sample_rate_hz);
        self.lpf_coeffs = BiquadCoeffs::second_order_lowpass(
            config.lpf_freq_hz,
            1.0 / SQRT_2,
            self.sample_rate_hz,
        );
    }

    pub fn reset(&mut self) {
        for ch in 0..2 {
            self.hpf1_state[ch].reset();
            self.hpf2_state[ch].reset();
            self.lpf_state[ch].reset();
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let mut out = [left, right];
        for (ch, sample) in out.iter_mut().enumerate() {
            if self.hpf_enabled {
                let s1 = self.hpf1_state[ch].process(*sample, self.hpf1_coeffs);
                *sample = self.hpf2_state[ch].process(s1, self.hpf2_coeffs);
            }
            if self.lpf_enabled {
                *sample = self.lpf_state[ch].process(*sample, self.lpf_coeffs);
            }
        }
        (out[0], out[1])
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ConsoleEqProcessor {
    sample_rate_hz: f64,
    enabled: bool,
    topology: ConsoleEqTopology,
    band_coeffs: [[BiquadCoeffs; 4]; 2],
    band_states: [[BiquadState; 4]; 2],
}

impl ConsoleEqProcessor {
    pub fn new(config: ConsoleEqConfig, freq_scales: [[f64; 4]; 2], sample_rate_hz: f64) -> Self {
        let mut eq = Self {
            sample_rate_hz,
            enabled: config.enabled,
            topology: config.topology,
            band_coeffs: [[BiquadCoeffs::bypass(); 4]; 2],
            band_states: [[BiquadState::new(); 4]; 2],
        };
        eq.update(config, freq_scales);
        eq
    }

    pub fn update(&mut self, config: ConsoleEqConfig, freq_scales: [[f64; 4]; 2]) {
        self.enabled = config.enabled;
        self.topology = config.topology;
        let bands = [config.low, config.low_mid, config.high_mid, config.high];
        for ch in 0..2 {
            for b in 0..4 {
                self.band_coeffs[ch][b] = build_eq_band_coeffs(
                    config.topology,
                    bands[b],
                    freq_scales[ch][b],
                    self.sample_rate_hz,
                );
            }
        }
    }

    pub fn reset(&mut self) {
        for channel in &mut self.band_states {
            for state in channel {
                state.reset();
            }
        }
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        if !self.enabled {
            return (left, right);
        }
        let mut out = [left, right];
        let inductor_color = matches!(self.topology, ConsoleEqTopology::Inductor1073);
        for (ch, sample) in out.iter_mut().enumerate() {
            let mut s = *sample;
            for b in 0..4 {
                s = self.band_states[ch][b].process(s, self.band_coeffs[ch][b]);
            }
            if inductor_color {
                let drive = 0.08;
                s = (s * drive).tanh() / drive;
            }
            *sample = flush_denormal(s);
        }
        (out[0], out[1])
    }
}
