use std::f64::consts::PI;

use crate::smoother::flush_denormal;

#[derive(Debug, Clone)]
pub struct FractionalDelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    max_delay_samples: usize,
}

impl FractionalDelayLine {
    pub fn new(max_delay_samples: usize) -> Self {
        let safe_max = max_delay_samples.max(4);
        let len = safe_max + 8;
        Self {
            buffer: vec![0.0; len],
            write_pos: 0,
            max_delay_samples: safe_max,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    #[inline]
    pub fn push(&mut self, sample: f64) {
        let clean = if sample.is_finite() {
            flush_denormal(sample)
        } else {
            0.0
        };
        self.buffer[self.write_pos] = clean;
        self.write_pos += 1;
        if self.write_pos >= self.buffer.len() {
            self.write_pos = 0;
        }
    }

    #[inline]
    pub fn read_integer(&self, delay_samples: usize) -> f64 {
        let len = self.buffer.len();
        let clamped = delay_samples.min(self.max_delay_samples);
        let latest = if self.write_pos == 0 {
            len - 1
        } else {
            self.write_pos - 1
        };
        let idx = (latest + len - clamped) % len;
        self.buffer[idx]
    }

    #[inline]
    pub fn read_lagrange3(&self, delay_samples: f64) -> f64 {
        let len = self.buffer.len();
        let min_d = 1.0_f64;
        let max_d = (self.max_delay_samples.saturating_sub(2)).max(2) as f64;
        let d = if delay_samples.is_finite() {
            delay_samples.clamp(min_d, max_d)
        } else {
            min_d
        };

        let n = d.floor() as usize;
        let mu = d - (n as f64);

        let latest = if self.write_pos == 0 {
            len - 1
        } else {
            self.write_pos - 1
        };

        let idx_m1 = (latest + len - (n - 1)) % len;
        let idx_0 = (latest + len - n) % len;
        let idx_p1 = (latest + len - (n + 1)) % len;
        let idx_p2 = (latest + len - (n + 2)) % len;

        let ym1 = self.buffer[idx_m1];
        let y0 = self.buffer[idx_0];
        let yp1 = self.buffer[idx_p1];
        let yp2 = self.buffer[idx_p2];

        let c_m1 = -mu * (mu - 1.0) * (mu - 2.0) * (1.0 / 6.0);
        let c_0 = (mu + 1.0) * (mu - 1.0) * (mu - 2.0) * 0.5;
        let c_p1 = -(mu + 1.0) * mu * (mu - 2.0) * 0.5;
        let c_p2 = (mu + 1.0) * mu * (mu - 1.0) * (1.0 / 6.0);

        flush_denormal(c_m1 * ym1 + c_0 * y0 + c_p1 * yp1 + c_p2 * yp2)
    }
}

#[derive(Debug, Clone)]
pub struct DepthHighShelf {
    sample_rate_hz: f64,
    last_depth: f64,
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl DepthHighShelf {
    pub fn new(sample_rate_hz: f64) -> Self {
        let mut shelf = Self {
            sample_rate_hz: sample_rate_hz.max(8_000.0),
            last_depth: -1.0,
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        shelf.update_coeffs(0.0);
        shelf
    }

    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
        self.last_depth = -1.0;
        self.update_coeffs(0.0);
    }

    pub fn update_coeffs(&mut self, depth: f64) {
        let d = if depth.is_finite() {
            depth.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if (d - self.last_depth).abs() < 1e-4 {
            return;
        }
        self.last_depth = d;

        let gain_db = -9.0 * d;
        if gain_db.abs() < 1e-4 {
            self.b0 = 1.0;
            self.b1 = 0.0;
            self.b2 = 0.0;
            self.a1 = 0.0;
            self.a2 = 0.0;
            return;
        }

        let shelf_hz = (3_600.0_f64).min(self.sample_rate_hz * 0.40);
        let a_amp = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * shelf_hz / self.sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 * 0.5 * (2.0_f64).sqrt();
        let two_sqrt_a_alpha = 2.0 * a_amp.sqrt() * alpha;

        let a0 = (a_amp + 1.0) - (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let inv_a0 = 1.0 / a0.max(1e-9);

        self.b0 = (a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 + two_sqrt_a_alpha)) * inv_a0;
        self.b1 = (-2.0 * a_amp * ((a_amp - 1.0) + (a_amp + 1.0) * cos_w0)) * inv_a0;
        self.b2 = (a_amp * ((a_amp + 1.0) + (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha)) * inv_a0;
        self.a1 = (2.0 * ((a_amp - 1.0) - (a_amp + 1.0) * cos_w0)) * inv_a0;
        self.a2 = ((a_amp + 1.0) - (a_amp - 1.0) * cos_w0 - two_sqrt_a_alpha) * inv_a0;
    }

    #[inline]
    pub fn process(&mut self, input: f64, depth: f64) -> f64 {
        self.update_coeffs(depth);
        let x = if input.is_finite() { input } else { 0.0 };
        let y = flush_denormal(self.b0 * x + self.z1);
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        let distance_atten = 1.0 / (1.0 + 0.50 * depth.clamp(0.0, 1.0));
        flush_denormal(y * distance_atten)
    }
}

#[inline]
pub fn equal_power_pan(pan: f64) -> (f64, f64) {
    let clamped = if pan.is_finite() {
        pan.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    let angle = (clamped + 1.0) * (PI * 0.25);
    (angle.cos(), angle.sin())
}

#[inline]
pub fn soft_limit(sample: f64) -> f64 {
    if !sample.is_finite() {
        return 0.0;
    }
    let threshold = 0.85_f64;
    let abs_x = sample.abs();
    if abs_x <= threshold {
        flush_denormal(sample)
    } else {
        let excess = (abs_x - threshold) / (1.0 - threshold);
        let limited = threshold + (1.0 - threshold) * excess.tanh();
        flush_denormal(sample.signum() * limited.min(0.999_999))
    }
}
