use crate::numeric_stability::{sanitize_and_flush_f32, sanitize_and_flush_f64};
use crate::smoother::flush_denormal;

pub const WAVEGUIDE_MAX_DELAY_SAMPLES: usize = 8192;
const WAVEGUIDE_DELAY_MASK: usize = WAVEGUIDE_MAX_DELAY_SAMPLES - 1;
const MIN_TOTAL_DELAY_SAMPLES: f64 = 2.0;
const MAX_TOTAL_DELAY_SAMPLES: f64 = (WAVEGUIDE_MAX_DELAY_SAMPLES - 4) as f64;

#[derive(Debug, Clone)]
pub struct FractionalDelayLine {
    buffer: Box<[f32]>,
    write_pos: usize,
    integer_delay: usize,
    allpass_coeff: f64,
    allpass_prev_in: f64,
    allpass_prev_out: f64,
    total_delay_samples: f64,
}

impl FractionalDelayLine {
    pub fn new() -> Self {
        let buffer = vec![0.0_f32; WAVEGUIDE_MAX_DELAY_SAMPLES].into_boxed_slice();
        let mut line = Self {
            buffer,
            write_pos: 0,
            integer_delay: 64,
            allpass_coeff: 0.0,
            allpass_prev_in: 0.0,
            allpass_prev_out: 0.0,
            total_delay_samples: 65.0,
        };
        line.set_delay_samples(65.0);
        line
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.allpass_prev_in = 0.0;
        self.allpass_prev_out = 0.0;
    }

    pub fn set_delay_samples(&mut self, delay_samples: f64) {
        let safe = if delay_samples.is_finite() {
            delay_samples.clamp(MIN_TOTAL_DELAY_SAMPLES, MAX_TOTAL_DELAY_SAMPLES)
        } else {
            65.0
        };
        let integer = ((safe - 0.5).floor() as usize).clamp(1, WAVEGUIDE_MAX_DELAY_SAMPLES - 5);
        let delta = (safe - (integer as f64)).clamp(0.5, 1.499_999);
        let coeff = ((1.0 - delta) / (1.0 + delta)).clamp(-0.34, 0.34);

        self.integer_delay = integer;
        self.allpass_coeff = coeff;
        self.total_delay_samples = safe;
    }

    pub const fn total_delay_samples(&self) -> f64 {
        self.total_delay_samples
    }

    #[inline]
    pub fn read_delayed(&mut self) -> f64 {
        let idx = self.write_pos.wrapping_sub(self.integer_delay) & WAVEGUIDE_DELAY_MASK;
        let x = self.buffer.get(idx).copied().unwrap_or(0.0) as f64;
        let y = self.allpass_coeff * x + self.allpass_prev_in
            - self.allpass_coeff * self.allpass_prev_out;
        let y_clean = sanitize_and_flush_f64(y);
        self.allpass_prev_in = flush_denormal(x);
        self.allpass_prev_out = y_clean;
        y_clean
    }

    #[inline]
    pub fn read_tap_linear(&self, delay_samples: f64) -> f64 {
        let safe = if delay_samples.is_finite() {
            delay_samples.clamp(1.0, MAX_TOTAL_DELAY_SAMPLES)
        } else {
            1.0
        };
        let d0 = (safe.floor() as usize).clamp(1, WAVEGUIDE_MAX_DELAY_SAMPLES - 2);
        let d1 = (d0 + 1).min(WAVEGUIDE_MAX_DELAY_SAMPLES - 1);
        let frac = safe - (d0 as f64);

        let i0 = self.write_pos.wrapping_sub(d0) & WAVEGUIDE_DELAY_MASK;
        let i1 = self.write_pos.wrapping_sub(d1) & WAVEGUIDE_DELAY_MASK;
        let s0 = self.buffer.get(i0).copied().unwrap_or(0.0) as f64;
        let s1 = self.buffer.get(i1).copied().unwrap_or(0.0) as f64;
        sanitize_and_flush_f64(s0 + (s1 - s0) * frac)
    }

    #[inline]
    pub fn push(&mut self, sample: f64) {
        let clean = sanitize_and_flush_f32(sample as f32);
        if let Some(slot) = self.buffer.get_mut(self.write_pos) {
            *slot = clean;
        }
        self.write_pos = (self.write_pos + 1) & WAVEGUIDE_DELAY_MASK;
    }

    pub fn phase_delay_at(&self, freq_hz: f64, sample_rate: f64) -> f64 {
        let sr = sample_rate.max(8_000.0);
        let omega = std::f64::consts::TAU * freq_hz.clamp(1.0, sr * 0.45) / sr;
        let a = self.allpass_coeff;
        let num_phase = (-omega.sin()).atan2(a + omega.cos());
        let den_phase = (-a * omega.sin()).atan2(1.0 + a * omega.cos());
        let phase = num_phase - den_phase;
        (self.integer_delay as f64) + (-phase / omega)
    }
}

impl Default for FractionalDelayLine {
    fn default() -> Self {
        Self::new()
    }
}
