use core::f64::consts::{FRAC_2_PI, FRAC_PI_2, LN_2, PI};

use super::{AdaaVerificationEntry, PlannerTopology};

pub const ADAA1_SINGULARITY_EPS: f64 = 1.0e-4;
pub const ADAA2_SINGULARITY_EPS: f64 = 1.0e-3;

const MIN_DRIVE_GAIN: f64 = 1.0e-6;
const MAX_DRIVE_GAIN: f64 = 100.0;
const MAX_ABS_X: f64 = 1.0e4;
const MAX_ABS_BIAS: f64 = 10.0;

const TRIODE_SCALE: f64 = 0.72;
const TRIODE_SHIFT: f64 = 0.35;

const PENTODE_MAIN_SCALE: f64 = 0.76;
const PENTODE_MAIN_SLOPE: f64 = 1.6;
const PENTODE_MAIN_SHIFT: f64 = 0.12;
const PENTODE_HARMONIC_SCALE: f64 = 0.14;
const PENTODE_HARMONIC_SLOPE: f64 = 3.2;

const JFET_MAIN_SCALE: f64 = 0.72;
const JFET_SHIFT: f64 = 0.20;
const JFET_SOFT_SCALE: f64 = 0.12;
const JFET_SOFT_SLOPE: f64 = 0.8;

const BITCRUSH_STEP: f64 = 0.25;
const BITCRUSH_STEEPNESS: f64 = 6.0;
const BITCRUSH_CENTERS: [f64; 4] = [0.125, 0.375, 0.625, 0.875];

const GL10_NODES: [f64; 5] = [
    0.148_874_338_981_631_22,
    0.433_395_394_129_247_2,
    0.679_409_568_299_024_4,
    0.865_063_366_688_984_5,
    0.973_906_528_517_171_7,
];

const GL10_WEIGHTS: [f64; 5] = [
    0.295_524_224_714_752_87,
    0.269_266_719_309_996_35,
    0.219_086_362_515_982_04,
    0.149_451_349_150_580_6,
    0.066_671_344_308_688_14,
];

#[derive(Debug, Clone, Copy)]
struct BasePrimitives {
    phi: f64,
    dphi: f64,
    phi1: f64,
    phi2: f64,
}

fn sanitize_x(x: f64) -> f64 {
    if x.is_finite() {
        x.clamp(-MAX_ABS_X, MAX_ABS_X)
    } else {
        0.0
    }
}

fn sanitize_drive_gain(drive_gain: f64) -> f64 {
    if drive_gain.is_finite() {
        drive_gain.clamp(MIN_DRIVE_GAIN, MAX_DRIVE_GAIN)
    } else {
        1.0
    }
}

fn sanitize_bias(bias_dc: f64) -> f64 {
    if bias_dc.is_finite() {
        bias_dc.clamp(-MAX_ABS_BIAS, MAX_ABS_BIAS)
    } else {
        0.0
    }
}

fn sech_squared(z: f64) -> f64 {
    let az = z.abs();
    if az > 30.0 {
        0.0
    } else {
        let c = az.cosh();
        1.0 / (c * c)
    }
}

fn ln_cosh(z: f64) -> f64 {
    let az = z.abs();
    az - LN_2 + (-2.0 * az).exp().ln_1p()
}

fn int_ln_cosh(z: f64) -> f64 {
    let sign = if z < 0.0 { -1.0 } else { 1.0 };
    let az = z.abs();
    if az == 0.0 {
        return 0.0;
    }
    let val = if az <= 0.5 {
        let half = 0.5 * az;
        let mut sum = 0.0;
        for i in 0..GL10_NODES.len() {
            let t_pos = half * (1.0 + GL10_NODES[i]);
            let t_neg = half * (1.0 - GL10_NODES[i]);
            sum += GL10_WEIGHTS[i] * (ln_cosh(t_pos) + ln_cosh(t_neg));
        }
        half * sum
    } else {
        let y = (-2.0 * az).exp();
        let mut power = y;
        let mut alternating = 1.0;
        let mut series = 0.0;
        for k in 1_u32..=40 {
            let kf = f64::from(k);
            series += alternating * power / (kf * kf);
            power *= y;
            alternating = -alternating;
            if power < 1.0e-18 {
                break;
            }
        }
        0.5 * az * az - az * LN_2 + (PI * PI) / 24.0 - 0.5 * series
    };
    sign * val
}

fn eval_tanh_affine(u: f64, slope: f64, shift: f64) -> BasePrimitives {
    let z = slope * u + shift;
    let inv_slope = 1.0 / slope;
    BasePrimitives {
        phi: z.tanh(),
        dphi: slope * sech_squared(z),
        phi1: inv_slope * ln_cosh(z),
        phi2: inv_slope * inv_slope * int_ln_cosh(z),
    }
}

fn eval_algebraic_shifted(u: f64, shift: f64) -> BasePrimitives {
    let z = u + shift;
    let r = (1.0 + z * z).sqrt();
    let inv_r = 1.0 / r;
    BasePrimitives {
        phi: z * inv_r,
        dphi: inv_r * inv_r * inv_r,
        phi1: r,
        phi2: 0.5 * (z * r + z.asinh()),
    }
}

fn eval_base(topology: PlannerTopology, u: f64) -> BasePrimitives {
    match topology {
        PlannerTopology::Triode => {
            let t = eval_tanh_affine(u, 1.0, TRIODE_SHIFT);
            let k = TRIODE_SHIFT.tanh();
            BasePrimitives {
                phi: TRIODE_SCALE * (t.phi - k),
                dphi: TRIODE_SCALE * t.dphi,
                phi1: TRIODE_SCALE * (t.phi1 - k * u),
                phi2: TRIODE_SCALE * (t.phi2 - 0.5 * k * u * u),
            }
        }
        PlannerTopology::Pentode => {
            let m = eval_tanh_affine(u, PENTODE_MAIN_SLOPE, PENTODE_MAIN_SHIFT);
            let h = eval_tanh_affine(u, PENTODE_HARMONIC_SLOPE, 0.0);
            let k = PENTODE_MAIN_SHIFT.tanh();
            BasePrimitives {
                phi: PENTODE_MAIN_SCALE * (m.phi - k) + PENTODE_HARMONIC_SCALE * h.phi,
                dphi: PENTODE_MAIN_SCALE * m.dphi + PENTODE_HARMONIC_SCALE * h.dphi,
                phi1: PENTODE_MAIN_SCALE * (m.phi1 - k * u) + PENTODE_HARMONIC_SCALE * h.phi1,
                phi2: PENTODE_MAIN_SCALE * (m.phi2 - 0.5 * k * u * u)
                    + PENTODE_HARMONIC_SCALE * h.phi2,
            }
        }
        PlannerTopology::Jfet => {
            let a = eval_algebraic_shifted(u, JFET_SHIFT);
            let s = eval_tanh_affine(u, JFET_SOFT_SLOPE, 0.0);
            let k = JFET_SHIFT / (1.0 + JFET_SHIFT * JFET_SHIFT).sqrt();
            BasePrimitives {
                phi: JFET_MAIN_SCALE * (a.phi - k) + JFET_SOFT_SCALE * s.phi,
                dphi: JFET_MAIN_SCALE * a.dphi + JFET_SOFT_SCALE * s.dphi,
                phi1: JFET_MAIN_SCALE * (a.phi1 - k * u) + JFET_SOFT_SCALE * s.phi1,
                phi2: JFET_MAIN_SCALE * (a.phi2 - 0.5 * k * u * u) + JFET_SOFT_SCALE * s.phi2,
            }
        }
        PlannerTopology::Transformer => {
            let z = FRAC_PI_2 * u;
            let z2 = z * z;
            let atan_z = z.atan();
            let ln1p_z2 = z2.ln_1p();
            let scale1 = FRAC_2_PI * FRAC_2_PI;
            let scale2 = scale1 * FRAC_2_PI;
            let a1 = z * atan_z - 0.5 * ln1p_z2;
            let a2 = 0.5 * (z2 - 1.0) * atan_z + 0.5 * z - 0.5 * z * ln1p_z2;
            BasePrimitives {
                phi: FRAC_2_PI * atan_z,
                dphi: 1.0 / (1.0 + z2),
                phi1: scale1 * a1,
                phi2: scale2 * a2,
            }
        }
        PlannerTopology::Wavefolder => BasePrimitives {
            phi: u.sin(),
            dphi: u.cos(),
            phi1: -u.cos(),
            phi2: -u.sin(),
        },
        PlannerTopology::Bitcrusher => {
            let weight = 0.5 * BITCRUSH_STEP;
            let mut phi = 0.0;
            let mut dphi = 0.0;
            let mut phi1 = 0.0;
            let mut phi2 = 0.0;
            for center in BITCRUSH_CENTERS {
                let pos = eval_tanh_affine(u, BITCRUSH_STEEPNESS, -BITCRUSH_STEEPNESS * center);
                let neg = eval_tanh_affine(u, BITCRUSH_STEEPNESS, BITCRUSH_STEEPNESS * center);
                phi += weight * (pos.phi + neg.phi);
                dphi += weight * (pos.dphi + neg.dphi);
                phi1 += weight * (pos.phi1 + neg.phi1);
                phi2 += weight * (pos.phi2 + neg.phi2);
            }
            BasePrimitives {
                phi,
                dphi,
                phi1,
                phi2,
            }
        }
    }
}

#[must_use]
pub fn eval_topology(
    topology: PlannerTopology,
    x: f64,
    drive_gain: f64,
    bias_dc: f64,
) -> AdaaVerificationEntry {
    let sx = sanitize_x(x);
    let g = sanitize_drive_gain(drive_gain);
    let b = sanitize_bias(bias_dc);
    let u0 = g * b;
    let u = g * (sx + b);
    let base0 = eval_base(topology, u0);
    let base = eval_base(topology, u);
    let inv_g = 1.0 / g;
    let f1_x = inv_g * (base.phi1 - base0.phi1);
    let f2_x = inv_g * inv_g * (base.phi2 - base0.phi2) - (base0.phi1 * inv_g) * sx;
    AdaaVerificationEntry {
        x: sx,
        f_x: base.phi,
        f1_x,
        f2_x,
        df_dx: g * base.dphi,
    }
}

#[must_use]
pub fn adaa1_step(
    topology: PlannerTopology,
    x_n: f64,
    x_prev: f64,
    drive_gain: f64,
    bias_dc: f64,
) -> f64 {
    let xn = sanitize_x(x_n);
    let xp = sanitize_x(x_prev);
    let g = sanitize_drive_gain(drive_gain);
    let b = sanitize_bias(bias_dc);
    let delta = xn - xp;
    if delta.abs() < ADAA1_SINGULARITY_EPS {
        let mid = 0.5 * (xn + xp);
        eval_topology(topology, mid, g, b).f_x
    } else {
        let cur = eval_topology(topology, xn, g, b);
        let prev = eval_topology(topology, xp, g, b);
        (cur.f1_x - prev.f1_x) / delta
    }
}

fn adaa2_d1(topology: PlannerTopology, x_a: f64, x_b: f64, g: f64, b: f64) -> f64 {
    let delta = x_a - x_b;
    if delta.abs() < ADAA2_SINGULARITY_EPS {
        let mid = 0.5 * (x_a + x_b);
        eval_topology(topology, mid, g, b).f1_x
    } else {
        let a = eval_topology(topology, x_a, g, b);
        let b_entry = eval_topology(topology, x_b, g, b);
        (a.f2_x - b_entry.f2_x) / delta
    }
}

#[must_use]
pub fn adaa2_step(
    topology: PlannerTopology,
    x_n: f64,
    x_prev1: f64,
    x_prev2: f64,
    drive_gain: f64,
    bias_dc: f64,
) -> f64 {
    let x0 = sanitize_x(x_n);
    let x1 = sanitize_x(x_prev1);
    let x2 = sanitize_x(x_prev2);
    let g = sanitize_drive_gain(drive_gain);
    let b = sanitize_bias(bias_dc);
    let span = x0 - x2;
    if span.abs() < ADAA2_SINGULARITY_EPS {
        let x_bar = 0.5 * (x0 + x2);
        let diff = x_bar - x1;
        if diff.abs() < ADAA2_SINGULARITY_EPS {
            let centroid = (x0 + x1 + x2) / 3.0;
            eval_topology(topology, centroid, g, b).f_x
        } else {
            let e_bar = eval_topology(topology, x_bar, g, b);
            let e_mid = eval_topology(topology, x1, g, b);
            (2.0 / diff) * (e_bar.f1_x - (e_bar.f2_x - e_mid.f2_x) / diff)
        }
    } else {
        let d_a = adaa2_d1(topology, x0, x1, g, b);
        let d_b = adaa2_d1(topology, x1, x2, g, b);
        (2.0 / span) * (d_a - d_b)
    }
}
