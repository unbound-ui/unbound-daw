use core::f32::consts::PI;

use super::config::{
    DENORMAL_FLUSH_THRESHOLD, MaskCurveKind, SAFETY_CEILING_LINEAR, SpectralMaskError,
};

const ENERGY_EPSILON: f32 = 1.0e-12;

pub fn sanitize_sample(sample: f32) -> (f32, bool) {
    if !sample.is_finite() {
        return (0.0, true);
    }
    if sample.abs() < DENORMAL_FLUSH_THRESHOLD {
        return (0.0, false);
    }
    (sample, false)
}

pub fn clamp_safety_ceiling(sample: f32) -> (f32, bool) {
    let (clean, sanitized) = sanitize_sample(sample);
    if clean > SAFETY_CEILING_LINEAR {
        (SAFETY_CEILING_LINEAR, true)
    } else if clean < -SAFETY_CEILING_LINEAR {
        (-SAFETY_CEILING_LINEAR, true)
    } else {
        (clean, sanitized)
    }
}

pub fn decompose_mid_side(left: f32, right: f32) -> (f32, f32) {
    (0.5 * (left + right), 0.5 * (left - right))
}

pub fn reconstruct_stereo(mid: f32, side: f32) -> (f32, f32) {
    (mid + side, mid - side)
}

pub fn compute_mask_pair(
    harmonic_energy: f32,
    percussive_energy: f32,
    curve: MaskCurveKind,
    exponent: f32,
    floor_linear: f32,
    binary_threshold: f32,
) -> (f32, f32) {
    let h_raw = sanitize_sample(harmonic_energy).0.max(0.0);
    let p_raw = sanitize_sample(percussive_energy).0.max(0.0);
    let exp_clamped = if exponent.is_finite() {
        exponent.clamp(0.5, 6.0)
    } else {
        2.0
    };
    let floor_clamped = if floor_linear.is_finite() {
        floor_linear.clamp(0.0, 0.5)
    } else {
        0.0
    };

    if h_raw <= ENERGY_EPSILON && p_raw <= ENERGY_EPSILON {
        let half = 0.5 * (1.0 - floor_clamped).max(floor_clamped).min(0.5);
        return (half, half);
    }

    let (mut m_h, mut m_p) = match curve {
        MaskCurveKind::WienerPower => {
            let hp = h_raw.powf(exp_clamped);
            let pp = p_raw.powf(exp_clamped);
            let denom = hp + pp + ENERGY_EPSILON;
            (
                (hp / denom).max(floor_clamped),
                (pp / denom).max(floor_clamped),
            )
        }
        MaskCurveKind::SoftRatio => {
            let sum = h_raw + p_raw + ENERGY_EPSILON;
            let rh = (h_raw / sum).powf(exp_clamped * 0.5);
            let rp = (p_raw / sum).powf(exp_clamped * 0.5);
            let norm = rh + rp + ENERGY_EPSILON;
            (
                (rh / norm).max(floor_clamped),
                (rp / norm).max(floor_clamped),
            )
        }
        MaskCurveKind::BinaryClamp => {
            let threshold = if binary_threshold.is_finite() {
                binary_threshold.clamp(0.01, 0.99)
            } else {
                0.5
            };
            let ratio = h_raw / (h_raw + p_raw + ENERGY_EPSILON);
            if ratio >= threshold {
                (1.0 - floor_clamped, floor_clamped)
            } else {
                (floor_clamped, 1.0 - floor_clamped)
            }
        }
    };

    if !m_h.is_finite() || m_h < 0.0 {
        m_h = 0.0;
    }
    if !m_p.is_finite() || m_p < 0.0 {
        m_p = 0.0;
    }

    let total = m_h + m_p;
    if total > 1.0 {
        let inv = 1.0 / total;
        m_h *= inv;
        m_p *= inv;
    }
    (m_h, m_p)
}

pub fn hann_window_sample(index: usize, size: usize) -> f32 {
    if size <= 1 {
        return 1.0;
    }
    let phase = (2.0 * PI * index as f32) / (size as f32);
    0.5 * (1.0 - phase.cos())
}

pub fn median_of_slice(values: &[f32], scratch: &mut [f32]) -> f32 {
    let count = values.len().min(scratch.len());
    if count == 0 {
        return 0.0;
    }
    let mut i = 0;
    while i < count {
        scratch[i] = sanitize_sample(values[i]).0;
        i += 1;
    }
    let mut a = 1;
    while a < count {
        let key = scratch[a];
        let mut b = a;
        while b > 0 && scratch[b - 1] > key {
            scratch[b] = scratch[b - 1];
            b -= 1;
        }
        scratch[b] = key;
        a += 1;
    }
    let mid = count / 2;
    if count % 2 == 1 {
        scratch[mid]
    } else {
        0.5 * (scratch[mid - 1] + scratch[mid])
    }
}

pub fn crossfade_alpha(index: usize, total: usize) -> f32 {
    if total <= 1 {
        return 1.0;
    }
    let clamped = index.min(total - 1);
    clamped as f32 / (total - 1) as f32
}

pub fn apply_crossfade(previous: f32, current: f32, alpha: f32) -> f32 {
    let t = alpha.clamp(0.0, 1.0);
    previous * (1.0 - t) + current * t
}

pub fn apply_spectral_mask_in_place(
    re: &mut [f32],
    im: &mut [f32],
    mask: &[f32],
    floor_linear: f32,
) -> Result<u64, SpectralMaskError> {
    let n = re.len();
    if n == 0 || im.len() != n || !n.is_power_of_two() {
        return Err(SpectralMaskError::BufferLengthMismatch);
    }
    let half = n / 2;
    if mask.len() != half + 1 {
        return Err(SpectralMaskError::MaskLengthMismatch);
    }
    let floor = sanitize_sample(floor_linear).0.clamp(0.0, 1.0);
    let mut sanitized_count = 0u64;

    let mut k = 0;
    while k <= half {
        let (raw_gain, was_bad) = sanitize_sample(mask[k]);
        if was_bad {
            sanitized_count += 1;
        }
        let gain = raw_gain.clamp(floor, 2.0);
        let (re_k, re_bad) = sanitize_sample(re[k]);
        let (im_k, im_bad) = sanitize_sample(im[k]);
        if re_bad {
            sanitized_count += 1;
        }
        if im_bad {
            sanitized_count += 1;
        }
        re[k] = re_k * gain;
        im[k] = im_k * gain;
        if k > 0 && k < half {
            let mirror = n - k;
            re[mirror] = re[k];
            im[mirror] = -im[k];
        }
        k += 1;
    }

    Ok(sanitized_count)
}

pub fn fft_radix2_in_place(re: &mut [f32], im: &mut [f32], inverse: bool) {
    let n = re.len();
    if n <= 1 || im.len() != n || !n.is_power_of_two() {
        return;
    }

    let mut j = 0usize;
    let mut i = 1usize;
    while i < n {
        let mut bit = n >> 1;
        while (j & bit) != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
        i += 1;
    }

    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2usize;
    while len <= n {
        let angle = sign * 2.0 * PI / (len as f32);
        let wlen_re = angle.cos();
        let wlen_im = angle.sin();
        let half = len / 2;
        let mut start = 0usize;
        while start < n {
            let mut w_re = 1.0f32;
            let mut w_im = 0.0f32;
            let mut k = 0usize;
            while k < half {
                let even = start + k;
                let odd = even + half;
                let u_re = re[even];
                let u_im = im[even];
                let v_re = re[odd] * w_re - im[odd] * w_im;
                let v_im = re[odd] * w_im + im[odd] * w_re;
                re[even] = u_re + v_re;
                im[even] = u_im + v_im;
                re[odd] = u_re - v_re;
                im[odd] = u_im - v_im;
                let next_w_re = w_re * wlen_re - w_im * wlen_im;
                let next_w_im = w_re * wlen_im + w_im * wlen_re;
                w_re = next_w_re;
                w_im = next_w_im;
                k += 1;
            }
            start += len;
        }
        len <<= 1;
    }

    if inverse {
        let inv_n = 1.0 / (n as f32);
        let mut idx = 0;
        while idx < n {
            re[idx] *= inv_n;
            im[idx] *= inv_n;
            idx += 1;
        }
    }
}
