use core::f32::consts::PI;

use super::sanitize::{coeff_from_ms, db_to_linear_safe, flush_denormal, sanitize_sample_rate};

#[derive(Debug, Clone, Copy)]
pub struct KWeightingBiquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl KWeightingBiquad {
    pub fn high_shelf(sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz) as f64;
        let f0 = 1_681.974_450_955_533_f64;
        let q = 0.707_175_236_955_419_6_f64;
        let gain_db = 3.999_843_853_973_347_f64;
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * (PI as f64) * (f0 / sr).min(0.45);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);
        let sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + sqrt_a_alpha;
        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - sqrt_a_alpha);
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - sqrt_a_alpha;

        Self {
            b0: (b0 / a0) as f32,
            b1: (b1 / a0) as f32,
            b2: (b2 / a0) as f32,
            a1: (a1 / a0) as f32,
            a2: (a2 / a0) as f32,
            z1: 0.0,
            z2: 0.0,
        }
    }

    pub fn high_pass_rlb(sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz) as f64;
        let f0 = 38.135_470_876_024_44_f64;
        let q = 0.500_327_037_323_877_3_f64;
        let w0 = 2.0 * (PI as f64) * (f0 / sr).min(0.45);
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q);

        let a0 = 1.0 + alpha;
        let b0 = (1.0 + cos_w0) * 0.5;
        let b1 = -(1.0 + cos_w0);
        let b2 = (1.0 + cos_w0) * 0.5;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha;

        Self {
            b0: (b0 / a0) as f32,
            b1: (b1 / a0) as f32,
            b2: (b2 / a0) as f32,
            a1: (a1 / a0) as f32,
            a2: (a2 / a0) as f32,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub fn process(&mut self, input: f32) -> f32 {
        let y = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * y + self.z2;
        let next_z2 = self.b2 * input - self.a2 * y;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(y)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TruePeakLimiter {
    gain: f32,
    release_coeff: f32,
    prev_samples: [f32; 3],
}

impl TruePeakLimiter {
    pub fn new(sample_rate_hz: f32) -> Self {
        Self {
            gain: 1.0,
            release_coeff: coeff_from_ms(85.0, sample_rate_hz),
            prev_samples: [0.0; 3],
        }
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
        self.prev_samples = [0.0; 3];
    }

    #[inline]
    fn estimate_peak(&self, current: f32) -> f32 {
        let s0 = self.prev_samples[0];
        let s1 = self.prev_samples[1];
        let s2 = self.prev_samples[2];
        let s3 = current;

        let mut peak = s3.abs();
        let phases = [0.25_f32, 0.5_f32, 0.75_f32];
        for t in phases {
            let c0 = -0.5 * s0 + 1.5 * s1 - 1.5 * s2 + 0.5 * s3;
            let c1 = s0 - 2.5 * s1 + 2.0 * s2 - 0.5 * s3;
            let c2 = -0.5 * s0 + 0.5 * s2;
            let c3 = s1;
            let interp = ((c0 * t + c1) * t + c2) * t + c3;
            let interp_abs = interp.abs();
            if interp_abs.is_finite() && interp_abs > peak {
                peak = interp_abs;
            }
        }
        peak
    }

    #[inline]
    pub fn process(&mut self, input: f32, ceiling_linear: f32) -> (f32, bool) {
        let safe_ceil = if ceiling_linear.is_finite() && ceiling_linear > 0.0 {
            ceiling_linear.clamp(1.0e-4, 4.0)
        } else {
            db_to_linear_safe(-1.0)
        };

        let peak = self.estimate_peak(input);
        self.prev_samples[0] = self.prev_samples[1];
        self.prev_samples[1] = self.prev_samples[2];
        self.prev_samples[2] = input;

        let target_gain = if peak > safe_ceil && peak > 0.0 {
            (safe_ceil / peak).clamp(0.0, 1.0)
        } else {
            1.0
        };

        if target_gain < self.gain {
            self.gain = target_gain;
        } else {
            self.gain += self.release_coeff * (target_gain - self.gain);
        }
        self.gain = self.gain.clamp(0.0, 1.0);

        let limited = (input * self.gain).clamp(-safe_ceil, safe_ceil);
        let active = self.gain < 0.9999 || (input.abs() > safe_ceil);
        (flush_denormal(limited), active)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct LoudnessGuard {
    shelf: KWeightingBiquad,
    high_pass: KWeightingBiquad,
    limiter: TruePeakLimiter,
    smoothed_gain: f32,
    gain_smooth_coeff: f32,
}

impl LoudnessGuard {
    pub fn new(sample_rate_hz: f32) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        Self {
            shelf: KWeightingBiquad::high_shelf(sr),
            high_pass: KWeightingBiquad::high_pass_rlb(sr),
            limiter: TruePeakLimiter::new(sr),
            smoothed_gain: 1.0,
            gain_smooth_coeff: coeff_from_ms(12.0, sr),
        }
    }

    pub fn reset(&mut self) {
        self.shelf.reset();
        self.high_pass.reset();
        self.limiter.reset();
        self.smoothed_gain = 1.0;
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        input: f32,
        target_gain_db: f32,
        ceiling_dbtp: f32,
    ) -> (f32, f32, bool) {
        let target_linear = if target_gain_db.is_finite() {
            db_to_linear_safe(target_gain_db.clamp(-48.0, 24.0))
        } else {
            1.0
        };
        let safe_ceil_db = if ceiling_dbtp.is_finite() {
            ceiling_dbtp.clamp(-24.0, 0.0)
        } else {
            -1.0
        };
        let ceiling_linear = db_to_linear_safe(safe_ceil_db).max(1.0e-4);

        self.smoothed_gain += self.gain_smooth_coeff * (target_linear - self.smoothed_gain);
        self.smoothed_gain = flush_denormal(self.smoothed_gain);

        let gained = flush_denormal(input * self.smoothed_gain);
        let (limited, limiter_active) = self.limiter.process(gained, ceiling_linear);
        let weighted = self.high_pass.process(self.shelf.process(limited));
        let energy = flush_denormal(weighted * weighted);

        (limited, energy, limiter_active)
    }
}
