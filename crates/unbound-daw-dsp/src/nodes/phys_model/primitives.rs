use std::f64::consts::PI;

use crate::smoother::flush_denormal;

#[derive(Debug, Clone)]
pub(crate) struct DelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    allpass_prev_in: f64,
    allpass_prev_out: f64,
}

impl DelayLine {
    pub(crate) fn new(capacity: usize) -> Self {
        let len = capacity.max(8);
        Self {
            buffer: vec![0.0; len],
            write_pos: 0,
            allpass_prev_in: 0.0,
            allpass_prev_out: 0.0,
        }
    }

    pub(crate) fn clear(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
        self.allpass_prev_in = 0.0;
        self.allpass_prev_out = 0.0;
    }

    pub(crate) fn capacity(&self) -> usize {
        self.buffer.len()
    }

    #[inline]
    pub(crate) fn write(&mut self, sample: f64) {
        let len = self.buffer.len();
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos += 1;
        if self.write_pos >= len {
            self.write_pos = 0;
        }
    }

    #[inline]
    pub(crate) fn read_allpass(&mut self, delay_samples: f64) -> f64 {
        let len = self.buffer.len();
        let max_d = (len.saturating_sub(3)) as f64;
        let clamped = delay_samples.clamp(2.0, max_d);
        let int_d = (clamped - 0.5).floor().max(1.0) as usize;
        let frac = (clamped - (int_d as f64)).clamp(0.1, 1.5);
        let coef = (1.0 - frac) / (1.0 + frac);
        let idx = (self.write_pos + len - int_d) % len;
        let raw = self.buffer[idx];
        let out = flush_denormal(coef * (raw - self.allpass_prev_out) + self.allpass_prev_in);
        self.allpass_prev_in = raw;
        self.allpass_prev_out = out;
        out
    }

    #[inline]
    pub(crate) fn inject_at(&mut self, delay_samples: usize, delta: f64) {
        let len = self.buffer.len();
        let d = delay_samples.min(len.saturating_sub(1));
        let idx = (self.write_pos + len - d) % len;
        self.buffer[idx] = flush_denormal(self.buffer[idx] + delta);
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DispersionAllpassChain {
    prev_in: [f64; 4],
    prev_out: [f64; 4],
}

impl DispersionAllpassChain {
    pub(crate) fn new() -> Self {
        Self {
            prev_in: [0.0; 4],
            prev_out: [0.0; 4],
        }
    }

    pub(crate) fn reset(&mut self) {
        self.prev_in = [0.0; 4];
        self.prev_out = [0.0; 4];
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f64, amount: f64) -> f64 {
        if amount <= 1e-6 {
            return input;
        }
        let coef = (amount.clamp(0.0, 1.0) * 0.42).clamp(0.0, 0.45);
        let mut x = input;
        for stage in 0..4 {
            let y = flush_denormal(coef * (x - self.prev_out[stage]) + self.prev_in[stage]);
            self.prev_in[stage] = x;
            self.prev_out[stage] = y;
            x = y;
        }
        x
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    pub(crate) fn highpass(freq_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let mut filter = Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        };
        filter.set_highpass(freq_hz, q, sample_rate_hz);
        filter
    }

    pub(crate) fn set_highpass(&mut self, freq_hz: f64, q: f64, sample_rate_hz: f64) {
        let clamped_f = freq_hz.clamp(20.0, sample_rate_hz * 0.45);
        let omega = 2.0 * PI * clamped_f / sample_rate_hz.max(1.0);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q.max(0.35));
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = ((1.0 + cos_w) * 0.5) * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    pub(crate) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal(self.b0 * input + self.z1);
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct DcBlocker {
    prev_in: f64,
    prev_out: f64,
    pole: f64,
}

impl DcBlocker {
    pub(crate) fn new(pole: f64) -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
            pole: pole.clamp(0.95, 0.9995),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    #[inline]
    pub(crate) fn process(&mut self, input: f64) -> f64 {
        let out = flush_denormal(input - self.prev_in + self.pole * self.prev_out);
        self.prev_in = input;
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ModalResonator {
    radius: f64,
    cos_w: f64,
    sin_w: f64,
    y1: f64,
    y2: f64,
    gain: f64,
}

impl ModalResonator {
    pub(crate) fn new(freq_hz: f64, decay_seconds: f64, gain: f64, sample_rate_hz: f64) -> Self {
        let mut mode = Self {
            radius: 0.99,
            cos_w: 1.0,
            sin_w: 0.0,
            y1: 0.0,
            y2: 0.0,
            gain,
        };
        mode.configure(freq_hz, decay_seconds, gain, sample_rate_hz);
        mode
    }

    pub(crate) fn configure(
        &mut self,
        freq_hz: f64,
        decay_seconds: f64,
        gain: f64,
        sample_rate_hz: f64,
    ) {
        let sr = sample_rate_hz.max(1.0);
        let f = freq_hz.clamp(20.0, sr * 0.45);
        let omega = 2.0 * PI * f / sr;
        let t60 = decay_seconds.clamp(0.015, 12.0);
        self.radius = (-6.907_755_278_982_137 / (t60 * sr))
            .exp()
            .clamp(0.5, 0.999_85);
        self.cos_w = omega.cos();
        self.sin_w = omega.sin();
        self.gain = gain;
    }

    pub(crate) fn reset(&mut self) {
        self.y1 = 0.0;
        self.y2 = 0.0;
    }

    #[inline]
    pub(crate) fn process(&mut self, excitation: f64) -> f64 {
        let next = flush_denormal(
            2.0 * self.radius * self.cos_w * self.y1 - self.radius * self.radius * self.y2
                + self.radius * self.sin_w * excitation,
        );
        self.y2 = self.y1;
        self.y1 = next;
        next * self.gain
    }

    #[inline]
    pub(crate) fn energy(&self) -> f64 {
        self.y1.abs().max(self.y2.abs())
    }
}

#[inline]
pub(crate) fn soft_saturate(sample: f64, ceiling: f64) -> f64 {
    let limit = ceiling.clamp(0.1, 1.0);
    if !sample.is_finite() {
        return 0.0;
    }
    limit * (sample / limit).tanh()
}
