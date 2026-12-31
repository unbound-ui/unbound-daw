use super::types::ResponseCurve;

const RAW_14BIT_MAX: u16 = 16_383;
const RAW_14BIT_MAX_F64: f64 = 16_383.0;
const PERMILLE_MAX_F64: f64 = 1_000.0;

pub fn evaluate_curve(raw_14bit: u16, curve: ResponseCurve, invert: bool) -> i32 {
    let clamped = raw_14bit.min(RAW_14BIT_MAX);
    let oriented = if invert {
        RAW_14BIT_MAX - clamped
    } else {
        clamped
    };
    let norm = f64::from(oriented) / RAW_14BIT_MAX_F64;
    let curved = match curve {
        ResponseCurve::Linear => norm,
        ResponseCurve::Exponential { millishape } => evaluate_exponential(norm, millishape),
        ResponseCurve::Logarithmic { millishape } => evaluate_logarithmic(norm, millishape),
        ResponseCurve::Stepped { steps } => evaluate_stepped(norm, steps),
    };
    (curved.clamp(0.0, 1.0) * PERMILLE_MAX_F64).round() as i32
}

fn evaluate_exponential(norm: f64, millishape: i16) -> f64 {
    let shape = f64::from(millishape.clamp(-1_000, 1_000)) / 1_000.0;
    let exponent = 2.0_f64.powf(shape.abs() * 2.0);
    if shape >= 0.0 {
        norm.powf(exponent)
    } else {
        1.0 - (1.0 - norm).powf(exponent)
    }
}

fn evaluate_logarithmic(norm: f64, millishape: i16) -> f64 {
    let shape = f64::from(millishape.clamp(-1_000, 1_000)) / 1_000.0;
    if shape.abs() < f64::EPSILON {
        return norm;
    }
    let gain = 2.0_f64.powf(shape.abs() * 3.0) - 1.0;
    if gain <= f64::EPSILON {
        return norm;
    }
    if shape > 0.0 {
        (norm * gain).ln_1p() / gain.ln_1p()
    } else {
        (norm * gain).exp_m1() / gain.exp_m1()
    }
}

fn evaluate_stepped(norm: f64, steps: u8) -> f64 {
    let count = steps.max(1);
    if count == 1 {
        if norm >= 0.5 { 1.0 } else { 0.0 }
    } else {
        let intervals = f64::from(count - 1);
        (norm * intervals).round() / intervals
    }
}
