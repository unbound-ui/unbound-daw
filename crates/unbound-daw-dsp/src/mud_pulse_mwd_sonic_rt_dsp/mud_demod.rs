use super::config::{BOREHOLE_DENORMAL_FLOOR, MudPulseEncodingMode};
use std::f32::consts::TAU;

#[derive(Debug, Clone, Copy)]
pub struct BiquadCoeffs {
    pub b0: f32,
    pub b1: f32,
    pub b2: f32,
    pub a1: f32,
    pub a2: f32,
}

impl BiquadCoeffs {
    pub fn lowpass(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let omega = TAU * (cutoff_hz / sample_rate_hz).clamp(1.0e-5, 0.499);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cos_w) * inv_a0;
        Self {
            b0: b1 * 0.5,
            b1,
            b2: b1 * 0.5,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn highpass(sample_rate_hz: f32, cutoff_hz: f32, q: f32) -> Self {
        let omega = TAU * (cutoff_hz / sample_rate_hz).clamp(1.0e-5, 0.499);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = (1.0 + cos_w) * 0.5 * inv_a0;
        Self {
            b0,
            b1: -(1.0 + cos_w) * inv_a0,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    pub fn notch(sample_rate_hz: f32, center_hz: f32, q: f32) -> Self {
        let omega = TAU * (center_hz / sample_rate_hz).clamp(1.0e-5, 0.499);
        let sin_w = omega.sin();
        let cos_w = omega.cos();
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: inv_a0,
            b1: (-2.0 * cos_w) * inv_a0,
            b2: inv_a0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }
}

#[inline]
pub fn process_biquad_df2t(input: f32, coeffs: &BiquadCoeffs, s1: &mut f32, s2: &mut f32) -> f32 {
    let out = coeffs.b0 * input + *s1;
    let next_s1 = coeffs.b1 * input - coeffs.a1 * out + *s2;
    let next_s2 = coeffs.b2 * input - coeffs.a2 * out;
    *s1 = if next_s1.is_finite() && next_s1.abs() >= BOREHOLE_DENORMAL_FLOOR {
        next_s1
    } else {
        0.0
    };
    *s2 = if next_s2.is_finite() && next_s2.abs() >= BOREHOLE_DENORMAL_FLOOR {
        next_s2
    } else {
        0.0
    };
    if out.is_finite() { out } else { 0.0 }
}

#[inline]
pub fn decode_symbol_bit(
    encoding: MudPulseEncodingMode,
    early_acc: f32,
    late_acc: f32,
) -> (u16, f32) {
    let diff = early_acc - late_acc;
    let sum = early_acc + late_acc;
    match encoding {
        MudPulseEncodingMode::PositivePulseManchester => {
            let bit = if diff >= 0.0 { 1 } else { 0 };
            (bit, diff.abs())
        }
        MudPulseEncodingMode::NegativePulseManchester => {
            let bit = if diff <= 0.0 { 1 } else { 0 };
            (bit, diff.abs())
        }
        MudPulseEncodingMode::ContinuousWaveBpsk => {
            let bit = if sum >= 0.0 { 1 } else { 0 };
            (bit, sum.abs())
        }
    }
}

#[inline]
pub fn is_preamble_locked(shift_register: u16, decoded_bit_count: u32) -> bool {
    if decoded_bit_count < 8 {
        return false;
    }
    let tail = shift_register & 0x00ff;
    matches!(tail, 0x00a5 | 0x005a | 0x00aa | 0x0055)
}
