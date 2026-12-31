use super::types::{DENORMAL_FLOOR, sanitize_sample};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct BiquadCoeffs {
    pub(crate) b0: f32,
    pub(crate) b1: f32,
    pub(crate) b2: f32,
    pub(crate) a1: f32,
    pub(crate) a2: f32,
    pub(crate) active: bool,
}

impl BiquadCoeffs {
    pub(crate) const INACTIVE: Self = Self {
        b0: 0.0,
        b1: 0.0,
        b2: 0.0,
        a1: 0.0,
        a2: 0.0,
        active: false,
    };

    pub(crate) fn bandpass(sample_rate_hz: f32, center_hz: f32, q: f32) -> Self {
        if !sample_rate_hz.is_finite()
            || !center_hz.is_finite()
            || !q.is_finite()
            || sample_rate_hz <= 0.0
            || center_hz <= 0.0
            || center_hz >= sample_rate_hz * 0.49
            || q <= 0.0
        {
            return Self::INACTIVE;
        }
        let omega = core::f32::consts::TAU * center_hz / sample_rate_hz;
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        if a0.abs() < DENORMAL_FLOOR || !a0.is_finite() {
            return Self::INACTIVE;
        }
        let inv_a0 = 1.0 / a0;
        Self {
            b0: alpha * inv_a0,
            b1: 0.0,
            b2: -alpha * inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            active: true,
        }
    }

    #[inline]
    pub(crate) fn process(&self, state: &mut [f32; 4], input: f32) -> f32 {
        if !self.active {
            return 0.0;
        }
        let x = sanitize_sample(input);
        let x1 = state[0];
        let x2 = state[1];
        let y1 = state[2];
        let y2 = state[3];
        let y = sanitize_sample(
            self.b0 * x + self.b1 * x1 + self.b2 * x2 - self.a1 * y1 - self.a2 * y2,
        );
        state[0] = x;
        state[1] = x1;
        state[2] = y;
        state[3] = y1;
        y
    }
}

pub(crate) fn third_octave_q() -> f32 {
    let ratio = 2.0_f32.powf(1.0 / 6.0);
    1.0 / (ratio - (1.0 / ratio))
}

pub(crate) fn estimate_ring_peak(
    ring: &[f32],
    write_pos: usize,
    filled_len: usize,
    ring_sample_rate_hz: f32,
    min_freq_hz: f32,
    max_freq_hz: f32,
) -> (f32, f32, f32) {
    let cap = ring.len();
    let n = filled_len.min(cap);
    if n < 32 || ring_sample_rate_hz <= 0.0 || max_freq_hz <= min_freq_hz {
        return (0.0, 0.0, 0.0);
    }

    let start = if n == cap { write_pos } else { 0 };
    let mut sum = 0.0_f32;
    for i in 0..n {
        let idx = (start + i) % cap;
        sum += sanitize_sample(ring[idx]);
    }
    let mean = sum / (n as f32);

    let mut ac_var = 0.0_f32;
    for i in 0..n {
        let idx = (start + i) % cap;
        let diff = sanitize_sample(ring[idx]) - mean;
        ac_var += diff * diff;
    }
    let ac_rms = (ac_var / (n as f32)).sqrt();
    if ac_rms < 1.0e-6 {
        return (0.0, 0.0, 0.0);
    }

    let freq_span = max_freq_hz - min_freq_hz;
    let steps = 96_usize;
    let df = freq_span / (steps as f32);
    let mut best_idx = 0_usize;
    let mut best_mag = 0.0_f32;
    let mut avg_mag = 0.0_f32;
    let mut prev_mag = 0.0_f32;
    let mut best_prev_mag = 0.0_f32;
    let mut best_next_mag = 0.0_f32;
    let mut pending_best_next = false;

    let inv_n_minus_1 = 1.0 / ((n - 1) as f32);
    for s in 0..=steps {
        let freq = min_freq_hz + (s as f32) * df;
        if freq >= ring_sample_rate_hz * 0.49 {
            break;
        }
        let win = RingWindow {
            ring,
            start,
            len: n,
            mean,
            inv_n_minus_1,
        };
        let mag = goertzel_hann_magnitude(&win, freq, ring_sample_rate_hz);
        avg_mag += mag;
        if pending_best_next {
            best_next_mag = mag;
            pending_best_next = false;
        }
        if mag > best_mag {
            best_mag = mag;
            best_idx = s;
            best_prev_mag = prev_mag;
            best_next_mag = mag;
            pending_best_next = true;
        }
        prev_mag = mag;
    }

    let bin_count = (steps + 1) as f32;
    let mean_mag = (avg_mag / bin_count).max(DENORMAL_FLOOR);
    let mut est_freq = min_freq_hz + (best_idx as f32) * df;

    if best_idx > 0 && best_idx < steps {
        let denom = best_prev_mag - 2.0 * best_mag + best_next_mag;
        if denom.abs() > DENORMAL_FLOOR {
            let delta = 0.5 * (best_prev_mag - best_next_mag) / denom;
            if delta.is_finite() {
                est_freq += delta.clamp(-0.5, 0.5) * df;
            }
        }
    }

    let prominence = best_mag / mean_mag;
    let mod_index = if mean.abs() > 1.0e-6 {
        (ac_rms / mean.abs()).clamp(0.0, 4.0)
    } else {
        (ac_rms).clamp(0.0, 4.0)
    };
    (
        est_freq.clamp(min_freq_hz, max_freq_hz),
        mod_index,
        prominence,
    )
}

struct RingWindow<'a> {
    ring: &'a [f32],
    start: usize,
    len: usize,
    mean: f32,
    inv_n_minus_1: f32,
}

fn goertzel_hann_magnitude(win: &RingWindow<'_>, freq_hz: f32, sample_rate_hz: f32) -> f32 {
    let cap = win.ring.len();
    let omega = core::f32::consts::TAU * freq_hz / sample_rate_hz;
    let coeff = 2.0 * omega.cos();
    let mut q1 = 0.0_f32;
    let mut q2 = 0.0_f32;
    for i in 0..win.len {
        let idx = (win.start + i) % cap;
        let w = 0.5 * (1.0 - (core::f32::consts::TAU * (i as f32) * win.inv_n_minus_1).cos());
        let x = (sanitize_sample(win.ring[idx]) - win.mean) * w;
        let q0 = coeff * q1 - q2 + x;
        q2 = q1;
        q1 = q0;
    }
    let power = (q1 * q1 + q2 * q2 - q1 * q2 * coeff).max(0.0);
    power.sqrt() / (win.len as f32)
}
