use serde::{Deserialize, Serialize};

use crate::smoother::flush_denormal;

pub const HOA1_CHANNEL_COUNT: usize = 4;
pub const HOA3_CHANNEL_COUNT: usize = 16;
pub const SPREAD_ORDER_EXPONENT: f64 = 1.35;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum HoaOrder {
    First,
    Third,
}

impl HoaOrder {
    pub const fn order(self) -> usize {
        match self {
            Self::First => 1,
            Self::Third => 3,
        }
    }

    pub const fn channel_count(self) -> usize {
        match self {
            Self::First => HOA1_CHANNEL_COUNT,
            Self::Third => HOA3_CHANNEL_COUNT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SphericalDirection {
    pub const fn new(azimuth_deg: f64, elevation_deg: f64) -> Self {
        Self {
            azimuth_deg,
            elevation_deg,
        }
    }

    pub fn is_finite(self) -> bool {
        self.azimuth_deg.is_finite() && self.elevation_deg.is_finite()
    }

    pub fn sanitized(self) -> Self {
        let az = if self.azimuth_deg.is_finite() {
            self.azimuth_deg
        } else {
            0.0
        };
        let el = if self.elevation_deg.is_finite() {
            self.elevation_deg.clamp(-90.0, 90.0)
        } else {
            0.0
        };
        Self {
            azimuth_deg: az,
            elevation_deg: el,
        }
    }

    pub fn to_ambisonic_unit_vec(self) -> [f64; 3] {
        let s = self.sanitized();
        let az = s.azimuth_deg.to_radians();
        let el = s.elevation_deg.to_radians();
        let cos_el = el.cos();
        let x = cos_el * az.cos();
        let y = cos_el * az.sin();
        let z = el.sin();
        [x, y, z]
    }
}

pub fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

pub fn sanitize_f32(value: f32) -> f32 {
    if value.is_finite() {
        let flushed = flush_denormal(f64::from(value)) as f32;
        if flushed.is_subnormal() { 0.0 } else { flushed }
    } else {
        0.0
    }
}

pub fn spread_order_weight(spread: f64, order_l: usize) -> f64 {
    if order_l == 0 {
        return 1.0;
    }
    let s = if spread.is_finite() {
        spread.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let one_minus_s = (1.0 - s).clamp(0.0, 1.0);
    if one_minus_s <= 0.0 {
        0.0
    } else {
        one_minus_s.powf(SPREAD_ORDER_EXPONENT * (order_l as f64))
    }
}

pub fn evaluate_sn3d_from_unit_vec(unit: [f64; 3], order: HoaOrder) -> [f64; HOA3_CHANNEL_COUNT] {
    let mut x = sanitize_f64(unit[0]);
    let mut y = sanitize_f64(unit[1]);
    let mut z = sanitize_f64(unit[2]);
    let norm = (x * x + y * y + z * z).sqrt();
    if norm > 1e-15 {
        let inv = 1.0 / norm;
        x *= inv;
        y *= inv;
        z *= inv;
    } else {
        x = 1.0;
        y = 0.0;
        z = 0.0;
    }

    let mut out = [0.0_f64; HOA3_CHANNEL_COUNT];
    out[0] = 1.0;
    out[1] = y;
    out[2] = z;
    out[3] = x;

    if matches!(order, HoaOrder::Third) {
        let x2 = x * x;
        let y2 = y * y;
        let z2 = z * z;
        let sqrt3 = 3.0_f64.sqrt();
        let sqrt15 = 15.0_f64.sqrt();
        let sqrt_3_8 = (3.0_f64 / 8.0_f64).sqrt();
        let sqrt_5_8 = (5.0_f64 / 8.0_f64).sqrt();

        out[4] = sqrt3 * x * y;
        out[5] = sqrt3 * y * z;
        out[6] = 0.5 * (3.0 * z2 - 1.0);
        out[7] = sqrt3 * x * z;
        out[8] = 0.5 * sqrt3 * (x2 - y2);

        out[9] = sqrt_5_8 * y * (3.0 * x2 - y2);
        out[10] = sqrt15 * x * y * z;
        out[11] = sqrt_3_8 * y * (5.0 * z2 - 1.0);
        out[12] = 0.5 * z * (5.0 * z2 - 3.0);
        out[13] = sqrt_3_8 * x * (5.0 * z2 - 1.0);
        out[14] = 0.5 * sqrt15 * z * (x2 - y2);
        out[15] = sqrt_5_8 * x * (x2 - 3.0 * y2);
    }

    for v in &mut out {
        *v = sanitize_f64(*v);
    }
    out
}

pub fn encode_hoa_gains(
    direction: SphericalDirection,
    spread: f64,
    order: HoaOrder,
) -> [f64; HOA3_CHANNEL_COUNT] {
    let unit = direction.to_ambisonic_unit_vec();
    let mut gains = evaluate_sn3d_from_unit_vec(unit, order);
    let w1 = spread_order_weight(spread, 1);
    for g in gains.iter_mut().take(4).skip(1) {
        *g = sanitize_f64(*g * w1);
    }
    if matches!(order, HoaOrder::Third) {
        let w2 = spread_order_weight(spread, 2);
        for g in gains.iter_mut().take(9).skip(4) {
            *g = sanitize_f64(*g * w2);
        }
        let w3 = spread_order_weight(spread, 3);
        for g in gains.iter_mut().take(16).skip(9) {
            *g = sanitize_f64(*g * w3);
        }
    }
    gains
}

pub const fn acn_order(acn_index: usize) -> usize {
    if acn_index == 0 {
        0
    } else if acn_index < 4 {
        1
    } else if acn_index < 9 {
        2
    } else {
        3
    }
}
