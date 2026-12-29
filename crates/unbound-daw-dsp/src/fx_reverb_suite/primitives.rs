use std::f64::consts::TAU;

use crate::smoother::flush_denormal;

#[derive(Debug, Clone)]
pub(crate) struct DelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
}

impl DelayLine {
    pub(crate) fn new(max_delay_samples: usize) -> Self {
        let len = max_delay_samples.max(4) + 4;
        Self {
            buffer: vec![0.0; len],
            write_pos: 0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    pub(crate) fn max_delay(&self) -> usize {
        self.buffer.len().saturating_sub(4)
    }

    pub(crate) fn push(&mut self, sample: f64) {
        let len = self.buffer.len();
        self.buffer[self.write_pos] = flush_denormal(sample);
        self.write_pos += 1;
        if self.write_pos >= len {
            self.write_pos = 0;
        }
    }

    pub(crate) fn read_fixed(&self, delay_samples: usize) -> f64 {
        let len = self.buffer.len();
        let clamped = delay_samples.clamp(1, len.saturating_sub(1));
        let idx = (self.write_pos + len - clamped) % len;
        self.buffer[idx]
    }

    pub(crate) fn read_linear(&self, delay_samples: f64) -> f64 {
        let len = self.buffer.len();
        let max_d = (len.saturating_sub(2)) as f64;
        let clamped = delay_samples.clamp(0.0, max_d);
        let d_int = clamped.floor() as usize;
        let frac = clamped - (d_int as f64);
        let idx0 = (self.write_pos + len - d_int.max(1)) % len;
        let idx1 = (self.write_pos + len - (d_int.max(1) + 1).min(len - 1)) % len;
        let s0 = self.buffer[idx0];
        let s1 = self.buffer[idx1];
        if d_int == 0 {
            let latest = (self.write_pos + len - 1) % len;
            let prev = (self.write_pos + len - 2) % len;
            self.buffer[latest] + (self.buffer[prev] - self.buffer[latest]) * frac
        } else {
            s0 + (s1 - s0) * frac
        }
    }

    pub(crate) fn read_hermite(&self, delay_samples: f64) -> f64 {
        let len = self.buffer.len();
        let max_d = (len.saturating_sub(3)) as f64;
        let clamped = delay_samples.clamp(1.0, max_d);
        let d_int = clamped.floor() as usize;
        let frac = clamped - (d_int as f64);

        let i_m1 = (self.write_pos + len - (d_int - 1).max(1)) % len;
        let i_0 = (self.write_pos + len - d_int) % len;
        let i_1 = (self.write_pos + len - (d_int + 1)) % len;
        let i_2 = (self.write_pos + len - (d_int + 2)) % len;

        let y_m1 = self.buffer[i_m1];
        let y_0 = self.buffer[i_0];
        let y_1 = self.buffer[i_1];
        let y_2 = self.buffer[i_2];

        let c0 = y_0;
        let c1 = 0.5 * (y_1 - y_m1);
        let c2 = y_m1 - 2.5 * y_0 + 2.0 * y_1 - 0.5 * y_2;
        let c3 = 0.5 * (y_2 - y_m1) + 1.5 * (y_0 - y_1);
        ((c3 * frac + c2) * frac + c1) * frac + c0
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ModAllpass {
    delay: DelayLine,
    base_delay: f64,
    gain: f64,
}

impl ModAllpass {
    pub(crate) fn new(base_delay_samples: usize, max_excursion_samples: usize, gain: f64) -> Self {
        let base = base_delay_samples.max(4);
        let max_d = base + max_excursion_samples + 4;
        Self {
            delay: DelayLine::new(max_d),
            base_delay: base as f64,
            gain: gain.clamp(-0.92, 0.92),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.delay.reset();
    }

    pub(crate) fn process(&mut self, input: f64, mod_offset_samples: f64) -> f64 {
        let max_d = self.delay.max_delay() as f64;
        let read_delay = (self.base_delay + mod_offset_samples).clamp(2.0, max_d);
        let delayed = self.delay.read_linear(read_delay);
        let v = flush_denormal(input - self.gain * delayed);
        self.delay.push(v);
        flush_denormal(delayed + self.gain * v)
    }

    pub(crate) fn process_fixed(&mut self, input: f64) -> f64 {
        let delayed = self.delay.read_fixed(self.base_delay as usize);
        let v = flush_denormal(input - self.gain * delayed);
        self.delay.push(v);
        flush_denormal(delayed + self.gain * v)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct OnePoleLowpass {
    state: f64,
}

impl OnePoleLowpass {
    pub(crate) fn new() -> Self {
        Self { state: 0.0 }
    }

    pub(crate) fn reset(&mut self) {
        self.state = 0.0;
    }

    pub(crate) fn coeff_from_hz(cutoff_hz: f64, sample_rate_hz: f64) -> f64 {
        let clamped = cutoff_hz.clamp(20.0, sample_rate_hz * 0.45);
        (-TAU * clamped / sample_rate_hz).exp().clamp(0.0, 0.9999)
    }

    pub(crate) fn process(&mut self, input: f64, coeff: f64) -> f64 {
        let next = (1.0 - coeff) * input + coeff * self.state;
        self.state = flush_denormal(next);
        self.state
    }
}

#[derive(Debug, Clone)]
pub(crate) struct BiquadFilter {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
    last_freq_hz: f64,
}

impl BiquadFilter {
    pub(crate) fn new_identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
            last_freq_hz: -1.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub(crate) fn set_highpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let freq = cutoff_hz.clamp(10.0, sample_rate_hz * 0.45);
        if (freq - self.last_freq_hz).abs() <= 1e-6 {
            return;
        }
        self.last_freq_hz = freq;
        let omega = TAU * freq / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 + cos_w) * 0.5) / a0;
        self.b1 = -(1.0 + cos_w) / a0;
        self.b2 = ((1.0 + cos_w) * 0.5) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub(crate) fn set_lowpass(&mut self, cutoff_hz: f64, sample_rate_hz: f64) {
        let freq = cutoff_hz.clamp(100.0, sample_rate_hz * 0.45);
        if (freq - self.last_freq_hz).abs() <= 1e-6 {
            return;
        }
        self.last_freq_hz = freq;
        let omega = TAU * freq / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        self.b0 = ((1.0 - cos_w) * 0.5) / a0;
        self.b1 = (1.0 - cos_w) / a0;
        self.b2 = ((1.0 - cos_w) * 0.5) / a0;
        self.a1 = (-2.0 * cos_w) / a0;
        self.a2 = (1.0 - alpha) / a0;
    }

    pub(crate) fn process(&mut self, input: f64) -> f64 {
        let out = self.b0 * input + self.z1;
        self.z1 = flush_denormal(self.b1 * input - self.a1 * out + self.z2);
        self.z2 = flush_denormal(self.b2 * input - self.a2 * out);
        flush_denormal(out)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct LfoOscillator {
    phase: f64,
    initial_phase: f64,
}

impl LfoOscillator {
    pub(crate) fn new(initial_phase: f64) -> Self {
        let wrapped = initial_phase.rem_euclid(1.0);
        Self {
            phase: wrapped,
            initial_phase: wrapped,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.phase = self.initial_phase;
    }

    pub(crate) fn next_sin_cos(&mut self, rate_hz: f64, sample_rate_hz: f64) -> (f64, f64) {
        let angle = self.phase * TAU;
        let pair = (angle.sin(), angle.cos());
        let inc = rate_hz.clamp(0.0, 20.0) / sample_rate_hz;
        self.phase += inc;
        if self.phase >= 1.0 {
            self.phase -= self.phase.floor();
        }
        pair
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ShimmerPitchShifter {
    delay: DelayLine,
    window_samples: f64,
    phase: f64,
    initial_phase: f64,
}

impl ShimmerPitchShifter {
    pub(crate) fn new(sample_rate_hz: f64, initial_phase: f64) -> Self {
        let window_len = ((sample_rate_hz * 0.042).round() as usize).clamp(256, 8192);
        let wrapped = initial_phase.rem_euclid(1.0);
        Self {
            delay: DelayLine::new(window_len + 16),
            window_samples: window_len as f64,
            phase: wrapped,
            initial_phase: wrapped,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.delay.reset();
        self.phase = self.initial_phase;
    }

    pub(crate) fn process(&mut self, input: f64, pitch_ratio: f64) -> f64 {
        self.delay.push(input);
        let p1 = self.phase;
        let p2 = (p1 + 0.5).rem_euclid(1.0);

        let d1 = 2.0 + (1.0 - p1) * self.window_samples;
        let d2 = 2.0 + (1.0 - p2) * self.window_samples;

        let s1 = self.delay.read_hermite(d1);
        let s2 = self.delay.read_hermite(d2);

        let w1 = 0.5 * (1.0 - (TAU * p1).cos());
        let w2 = 0.5 * (1.0 - (TAU * p2).cos());

        let step = (pitch_ratio - 1.0) / self.window_samples;
        self.phase = (self.phase + step).rem_euclid(1.0);

        flush_denormal(s1 * w1 + s2 * w2)
    }
}

pub(crate) fn hadamard_8(v: &mut [f64; 8]) {
    let a0 = v[0] + v[1];
    let a1 = v[0] - v[1];
    let a2 = v[2] + v[3];
    let a3 = v[2] - v[3];
    let a4 = v[4] + v[5];
    let a5 = v[4] - v[5];
    let a6 = v[6] + v[7];
    let a7 = v[6] - v[7];

    let b0 = a0 + a2;
    let b1 = a1 + a3;
    let b2 = a0 - a2;
    let b3 = a1 - a3;
    let b4 = a4 + a6;
    let b5 = a5 + a7;
    let b6 = a4 - a6;
    let b7 = a5 - a7;

    const SCALE: f64 = 0.353_553_390_593_273_8;
    v[0] = (b0 + b4) * SCALE;
    v[1] = (b1 + b5) * SCALE;
    v[2] = (b2 + b6) * SCALE;
    v[3] = (b3 + b7) * SCALE;
    v[4] = (b0 - b4) * SCALE;
    v[5] = (b1 - b5) * SCALE;
    v[6] = (b2 - b6) * SCALE;
    v[7] = (b3 - b7) * SCALE;
}

pub(crate) fn hadamard_4(v: &mut [f64; 4]) {
    let a0 = v[0] + v[1];
    let a1 = v[0] - v[1];
    let a2 = v[2] + v[3];
    let a3 = v[2] - v[3];

    v[0] = (a0 + a2) * 0.5;
    v[1] = (a1 + a3) * 0.5;
    v[2] = (a0 - a2) * 0.5;
    v[3] = (a1 - a3) * 0.5;
}

pub(crate) fn scale_delay_samples(base_at_48k: usize, sample_rate_hz: f64) -> usize {
    ((base_at_48k as f64) * (sample_rate_hz / 48_000.0))
        .round()
        .max(4.0) as usize
}

pub(crate) fn rt60_to_feedback_gain(
    delay_samples: f64,
    sample_rate_hz: f64,
    rt60_seconds: f64,
) -> f64 {
    let rt60 = rt60_seconds.clamp(0.1, 60.0);
    let exponent = -3.0 * delay_samples / (sample_rate_hz * rt60);
    10.0_f64.powf(exponent).clamp(0.0, 0.9995)
}
