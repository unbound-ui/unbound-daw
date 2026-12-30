use std::f64::consts::TAU;

use crate::smoother::flush_denormal;
use crate::{DeterministicRng, RenderSeed};

use super::error::sanitize_f64;

const RING_BUFFER_LEN: usize = 4096;
const RING_BUFFER_MASK: usize = RING_BUFFER_LEN - 1;
const BASE_DELAY_SECS: f64 = 0.004;
const MIN_DELAY_SAMPLES: f64 = 2.0;
const WOW_SALT: u64 = 0x574F_575F_464C_5554;

const WOW_FREQS_HZ: [f64; 3] = [0.55, 1.17, 2.13];
const WOW_WEIGHTS: [f64; 3] = [0.55, 0.30, 0.15];

const FLUTTER_FREQS_HZ: [f64; 3] = [8.3, 14.7, 22.1];
const FLUTTER_WEIGHTS: [f64; 3] = [0.50, 0.32, 0.18];

const AZIMUTH_FREQ_HZ: f64 = 0.37;
const MAX_AZIMUTH_DRIFT_SECS: f64 = 0.000_018;

#[derive(Debug, Clone)]
struct FractionalDelayLine {
    buffer: [f64; RING_BUFFER_LEN],
    write_index: usize,
}

impl FractionalDelayLine {
    fn new() -> Self {
        Self {
            buffer: [0.0; RING_BUFFER_LEN],
            write_index: 0,
        }
    }

    fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_index = 0;
    }

    #[inline]
    fn write_and_read_lagrange4(&mut self, input: f64, delay_samples: f64) -> f64 {
        let safe_in = flush_denormal(sanitize_f64(input));
        self.buffer[self.write_index] = safe_in;

        let max_delay = (RING_BUFFER_LEN - 4) as f64;
        let clamped_delay = delay_samples.clamp(MIN_DELAY_SAMPLES, max_delay);
        let int_delay = clamped_delay.floor() as usize;
        let mu = clamped_delay - (int_delay as f64);

        let idx_0 = self.write_index.wrapping_sub(int_delay) & RING_BUFFER_MASK;
        let idx_m1 = idx_0.wrapping_add(1) & RING_BUFFER_MASK;
        let idx_p1 = idx_0.wrapping_sub(1) & RING_BUFFER_MASK;
        let idx_p2 = idx_0.wrapping_sub(2) & RING_BUFFER_MASK;

        let y_m1 = self.buffer[idx_m1];
        let y_0 = self.buffer[idx_0];
        let y_1 = self.buffer[idx_p1];
        let y_2 = self.buffer[idx_p2];

        let c_m1 = -mu * (mu - 1.0) * (mu - 2.0) * (1.0 / 6.0);
        let c_0 = (mu + 1.0) * (mu - 1.0) * (mu - 2.0) * 0.5;
        let c_1 = -(mu + 1.0) * mu * (mu - 2.0) * 0.5;
        let c_2 = (mu + 1.0) * mu * (mu - 1.0) * (1.0 / 6.0);

        self.write_index = (self.write_index + 1) & RING_BUFFER_MASK;
        flush_denormal(c_m1 * y_m1 + c_0 * y_0 + c_1 * y_1 + c_2 * y_2)
    }
}

#[derive(Debug, Clone)]
pub struct StereoWowFlutter {
    sample_rate_hz: f64,
    seed: RenderSeed,
    rng: DeterministicRng,
    delay_l: FractionalDelayLine,
    delay_r: FractionalDelayLine,
    wow_phases: [f64; 3],
    flutter_phases: [f64; 3],
    azimuth_phase: f64,
    wow_drift_state: f64,
    wow_drift_alpha: f64,
    flutter_drift_state: f64,
    flutter_drift_alpha: f64,
    wow_depth_pct: f64,
    flutter_depth_pct: f64,
    wow_amount: f64,
    flutter_amount: f64,
}

impl StereoWowFlutter {
    pub fn new(
        sample_rate_hz: f64,
        seed: RenderSeed,
        wow_depth_pct: f64,
        flutter_depth_pct: f64,
        wow_amount: f64,
        flutter_amount: f64,
    ) -> Self {
        let mut processor = Self {
            sample_rate_hz: sample_rate_hz.max(1.0),
            seed,
            rng: DeterministicRng::derive(seed, WOW_SALT),
            delay_l: FractionalDelayLine::new(),
            delay_r: FractionalDelayLine::new(),
            wow_phases: [0.0; 3],
            flutter_phases: [0.0; 3],
            azimuth_phase: 0.0,
            wow_drift_state: 0.0,
            wow_drift_alpha: one_pole_alpha(1.2, sample_rate_hz),
            flutter_drift_state: 0.0,
            flutter_drift_alpha: one_pole_alpha(16.0, sample_rate_hz),
            wow_depth_pct,
            flutter_depth_pct,
            wow_amount,
            flutter_amount,
        };
        processor.init_deterministic_phases();
        processor
    }

    pub fn update_params(
        &mut self,
        sample_rate_hz: f64,
        wow_depth_pct: f64,
        flutter_depth_pct: f64,
        wow_amount: f64,
        flutter_amount: f64,
    ) {
        self.sample_rate_hz = sample_rate_hz.max(1.0);
        self.wow_drift_alpha = one_pole_alpha(1.2, self.sample_rate_hz);
        self.flutter_drift_alpha = one_pole_alpha(16.0, self.sample_rate_hz);
        self.wow_depth_pct = wow_depth_pct;
        self.flutter_depth_pct = flutter_depth_pct;
        self.wow_amount = wow_amount;
        self.flutter_amount = flutter_amount;
    }

    pub fn reset(&mut self) {
        self.rng = DeterministicRng::derive(self.seed, WOW_SALT);
        self.delay_l.reset();
        self.delay_r.reset();
        self.wow_drift_state = 0.0;
        self.flutter_drift_state = 0.0;
        self.init_deterministic_phases();
    }

    fn init_deterministic_phases(&mut self) {
        for phase in &mut self.wow_phases {
            *phase = self.rng.next_f64_unit() * TAU;
        }
        for phase in &mut self.flutter_phases {
            *phase = self.rng.next_f64_unit() * TAU;
        }
        self.azimuth_phase = self.rng.next_f64_unit() * TAU;
    }

    #[inline]
    pub fn process_frame(&mut self, left: f64, right: f64) -> (f64, f64) {
        let wow_scale = self.wow_amount.clamp(0.0, 1.0);
        let flutter_scale = self.flutter_amount.clamp(0.0, 1.0);
        if wow_scale <= 1e-9 && flutter_scale <= 1e-9 {
            return (left, right);
        }

        let inv_sr = 1.0 / self.sample_rate_hz;
        let noise_a = self.rng.next_f64_bipolar();
        let noise_b = self.rng.next_f64_bipolar();
        self.wow_drift_state = flush_denormal(
            self.wow_drift_state + self.wow_drift_alpha * (noise_a - self.wow_drift_state),
        );
        self.flutter_drift_state = flush_denormal(
            self.flutter_drift_state
                + self.flutter_drift_alpha * (noise_b - self.flutter_drift_state),
        );

        let wow_peak_ratio = (self.wow_depth_pct * 0.01) * wow_scale * std::f64::consts::SQRT_2;
        let mut wow_delay_secs = 0.0;
        for i in 0..3 {
            let f = WOW_FREQS_HZ[i];
            let amp_secs = (wow_peak_ratio * WOW_WEIGHTS[i]) / (TAU * f);
            wow_delay_secs += amp_secs * self.wow_phases[i].sin();
            self.wow_phases[i] = wrap_phase(self.wow_phases[i] + TAU * f * inv_sr);
        }
        wow_delay_secs += (wow_peak_ratio * 0.15 / (TAU * 1.2)) * self.wow_drift_state;

        let flutter_peak_ratio =
            (self.flutter_depth_pct * 0.01) * flutter_scale * std::f64::consts::SQRT_2;
        let mut flutter_delay_secs = 0.0;
        for i in 0..3 {
            let f = FLUTTER_FREQS_HZ[i];
            let amp_secs = (flutter_peak_ratio * FLUTTER_WEIGHTS[i]) / (TAU * f);
            flutter_delay_secs += amp_secs * self.flutter_phases[i].sin();
            self.flutter_phases[i] = wrap_phase(self.flutter_phases[i] + TAU * f * inv_sr);
        }
        flutter_delay_secs += (flutter_peak_ratio * 0.12 / (TAU * 16.0)) * self.flutter_drift_state;

        let azimuth_offset_secs =
            MAX_AZIMUTH_DRIFT_SECS * wow_scale.max(flutter_scale) * self.azimuth_phase.sin();
        self.azimuth_phase = wrap_phase(self.azimuth_phase + TAU * AZIMUTH_FREQ_HZ * inv_sr);

        let base_delay_samples = (BASE_DELAY_SECS * self.sample_rate_hz).clamp(8.0, 2000.0);
        let mod_delay_samples = (wow_delay_secs + flutter_delay_secs) * self.sample_rate_hz;
        let az_samples = azimuth_offset_secs * self.sample_rate_hz;

        let delay_l = base_delay_samples + mod_delay_samples - az_samples * 0.5;
        let delay_r = base_delay_samples + mod_delay_samples + az_samples * 0.5;

        let out_l = self.delay_l.write_and_read_lagrange4(left, delay_l);
        let out_r = self.delay_r.write_and_read_lagrange4(right, delay_r);
        (out_l, out_r)
    }
}

fn one_pole_alpha(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
    let sr = sample_rate_hz.max(1.0);
    (1.0 - (-TAU * cutoff_hz / sr).exp()).clamp(1e-6, 1.0)
}

#[inline]
fn wrap_phase(phase: f64) -> f64 {
    if phase >= TAU { phase - TAU } else { phase }
}
