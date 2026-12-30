use std::f64::consts::{FRAC_PI_2, LN_2, PI, TAU};

use crate::smoother::flush_denormal;

use super::params::{DspAdaaOrder, DspTopology};

pub const ADAA1_TOLERANCE: f64 = 1e-4;
pub const ADAA2_TOLERANCE: f64 = 1e-3;
pub const DC_BLOCKER_CUTOFF_HZ: f64 = 10.0;

const PI_SQ_OVER_24: f64 = (PI * PI) / 24.0;
const PI_SQ_OVER_12: f64 = (PI * PI) / 12.0;

const HALFBAND_A_COEFFS: [f64; 3] = [0.07711507983241622, 0.4494356835699528, 0.8589581782221192];
const HALFBAND_B_COEFFS: [f64; 3] = [0.24249438327613895, 0.6656450177940797, 0.9612803140023722];

#[inline]
fn li2_neg(z: f64) -> f64 {
    if z <= 0.0 {
        return 0.0;
    }
    if z >= 1.0 {
        return -PI_SQ_OVER_12;
    }
    if z <= 0.5 {
        let mut term = -z;
        let mut sum = term;
        let mut k = 2.0_f64;
        while k <= 32.0 {
            term *= -z;
            let add = term / (k * k);
            sum += add;
            if add.abs() < 1e-16 {
                break;
            }
            k += 1.0;
        }
        sum
    } else {
        let w = z / (1.0 + z);
        let ln_1pz = (1.0 + z).ln();
        let mut term = w;
        let mut sum = term;
        let mut k = 2.0_f64;
        while k <= 40.0 {
            term *= w;
            let add = term / (k * k);
            sum += add;
            if add.abs() < 1e-16 {
                break;
            }
            k += 1.0;
        }
        -0.5 * ln_1pz * ln_1pz - sum
    }
}

#[inline]
fn tanh_f1(u: f64) -> f64 {
    let a = u.abs();
    a + (-2.0 * a).exp().ln_1p() - LN_2
}

#[inline]
fn tanh_f2(u: f64) -> f64 {
    let a = u.abs();
    let mag = 0.5 * a * a - a * LN_2 + PI_SQ_OVER_24 + 0.5 * li2_neg((-2.0 * a).exp());
    if u < 0.0 { -mag } else { mag }
}

#[inline]
fn alg_sig_f0(u: f64) -> f64 {
    u / (1.0 + u * u).sqrt()
}

#[inline]
fn alg_sig_f1(u: f64) -> f64 {
    (1.0 + u * u).sqrt() - 1.0
}

#[inline]
fn alg_sig_f2(u: f64) -> f64 {
    0.5 * (u * (1.0 + u * u).sqrt() + u.asinh()) - u
}

#[inline]
fn atan_norm_f0(u: f64) -> f64 {
    (2.0 / PI) * (FRAC_PI_2 * u).atan()
}

#[inline]
fn atan_norm_f1(u: f64) -> f64 {
    let v = FRAC_PI_2 * u;
    (4.0 / (PI * PI)) * (v * v.atan() - 0.5 * (v * v).ln_1p())
}

#[inline]
fn atan_norm_f2(u: f64) -> f64 {
    let v = FRAC_PI_2 * u;
    (8.0 / (PI * PI * PI)) * (0.5 * (v * v - 1.0) * v.atan() + 0.5 * v - 0.5 * v * (v * v).ln_1p())
}

#[inline]
pub fn eval_f0(topology: DspTopology, u: f64) -> f64 {
    match topology {
        DspTopology::Triode => {
            let c0 = alg_sig_f0(0.4);
            (u.tanh() + 0.18 * (alg_sig_f0(u + 0.4) - c0)) / 1.18
        }
        DspTopology::Pentode => {
            let c0 = (0.27_f64).tanh();
            (alg_sig_f0(1.35 * u) + 0.12 * ((1.8 * (u + 0.15)).tanh() - c0)) / 1.12
        }
        DspTopology::Jfet => {
            let quad = 1.0 - 1.0 / (1.0 + 0.5 * u * u);
            0.82 * alg_sig_f0(u) + 0.18 * quad
        }
        DspTopology::Transformer => atan_norm_f0(u),
        DspTopology::Wavefolder => (FRAC_PI_2 * u).sin(),
        DspTopology::Bitcrusher => {
            atan_norm_f0(u)
                - (0.14 / PI) * (6.0 * PI * u).sin()
                - (0.07 / PI) * (12.0 * PI * u).sin()
        }
    }
}

#[inline]
pub fn eval_f1(topology: DspTopology, u: f64) -> f64 {
    match topology {
        DspTopology::Triode => {
            let c0 = alg_sig_f0(0.4);
            let a1 = alg_sig_f1(u + 0.4) - alg_sig_f1(0.4) - c0 * u;
            (tanh_f1(u) + 0.18 * a1) / 1.18
        }
        DspTopology::Pentode => {
            let c0 = (0.27_f64).tanh();
            let main = alg_sig_f1(1.35 * u) / 1.35;
            let asym = (tanh_f1(1.8 * (u + 0.15)) - tanh_f1(0.27)) / 1.8 - c0 * u;
            (main + 0.12 * asym) / 1.12
        }
        DspTopology::Jfet => {
            let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
            let quad_f1 = u - std::f64::consts::SQRT_2 * (u * inv_sqrt2).atan();
            0.82 * alg_sig_f1(u) + 0.18 * quad_f1
        }
        DspTopology::Transformer => atan_norm_f1(u),
        DspTopology::Wavefolder => (1.0 - (FRAC_PI_2 * u).cos()) / FRAC_PI_2,
        DspTopology::Bitcrusher => {
            let s1 = (1.0 - (6.0 * PI * u).cos()) / (6.0 * PI);
            let s2 = (1.0 - (12.0 * PI * u).cos()) / (12.0 * PI);
            atan_norm_f1(u) - (0.14 / PI) * s1 - (0.07 / PI) * s2
        }
    }
}

#[inline]
pub fn eval_f2(topology: DspTopology, u: f64) -> f64 {
    match topology {
        DspTopology::Triode => {
            let c0 = alg_sig_f0(0.4);
            let a2 = alg_sig_f2(u + 0.4) - alg_sig_f2(0.4) - alg_sig_f1(0.4) * u - 0.5 * c0 * u * u;
            (tanh_f2(u) + 0.18 * a2) / 1.18
        }
        DspTopology::Pentode => {
            let c0 = (0.27_f64).tanh();
            let main = alg_sig_f2(1.35 * u) / (1.35 * 1.35);
            let asym = (tanh_f2(1.8 * (u + 0.15)) - tanh_f2(0.27)) / (1.8 * 1.8)
                - (tanh_f1(0.27) / 1.8) * u
                - 0.5 * c0 * u * u;
            (main + 0.12 * asym) / 1.12
        }
        DspTopology::Jfet => {
            let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
            let quad_f2 = 0.5 * u * u - std::f64::consts::SQRT_2 * u * (u * inv_sqrt2).atan()
                + (0.5 * u * u).ln_1p();
            0.82 * alg_sig_f2(u) + 0.18 * quad_f2
        }
        DspTopology::Transformer => atan_norm_f2(u),
        DspTopology::Wavefolder => {
            let k = FRAC_PI_2;
            u / k - (k * u).sin() / (k * k)
        }
        DspTopology::Bitcrusher => {
            let k1 = 6.0 * PI;
            let k2 = 12.0 * PI;
            let s1 = u / k1 - (k1 * u).sin() / (k1 * k1);
            let s2 = u / k2 - (k2 * u).sin() / (k2 * k2);
            atan_norm_f2(u) - (0.14 / PI) * s1 - (0.07 / PI) * s2
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct HalfbandAllpassPath {
    x_prev: [f64; 3],
    y_prev: [f64; 3],
}

impl HalfbandAllpassPath {
    #[inline]
    fn process(&mut self, mut x: f64, coeffs: &[f64; 3]) -> f64 {
        let mut i = 0;
        while i < 3 {
            let y = flush_denormal(coeffs[i] * (x - self.y_prev[i]) + self.x_prev[i]);
            self.x_prev[i] = flush_denormal(x);
            self.y_prev[i] = y;
            x = y;
            i += 1;
        }
        x
    }

    fn reset(&mut self) {
        self.x_prev = [0.0; 3];
        self.y_prev = [0.0; 3];
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Halfband2xFilter {
    up_a: HalfbandAllpassPath,
    up_b: HalfbandAllpassPath,
    dn_a: HalfbandAllpassPath,
    dn_b: HalfbandAllpassPath,
    dn_delay: f64,
}

impl Halfband2xFilter {
    #[inline]
    fn upsample(&mut self, x: f64) -> (f64, f64) {
        let y0 = self.up_a.process(x, &HALFBAND_A_COEFFS);
        let y1 = self.up_b.process(x, &HALFBAND_B_COEFFS);
        (y0, y1)
    }

    #[inline]
    fn downsample(&mut self, x0: f64, x1: f64) -> f64 {
        let a = self.dn_a.process(x0, &HALFBAND_A_COEFFS);
        let b = self.dn_b.process(x1, &HALFBAND_B_COEFFS);
        let out = 0.5 * (a + self.dn_delay);
        self.dn_delay = flush_denormal(b);
        flush_denormal(out)
    }

    fn reset(&mut self) {
        self.up_a.reset();
        self.up_b.reset();
        self.dn_a.reset();
        self.dn_b.reset();
        self.dn_delay = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct AdaaCoreState {
    topology: DspTopology,
    u_prev1: f64,
    u_prev2: f64,
    f1_prev1: f64,
    f2_prev1: f64,
    f2_prev2: f64,
    d1_prev: f64,
    initialized: bool,
}

impl AdaaCoreState {
    fn new(topology: DspTopology) -> Self {
        Self {
            topology,
            u_prev1: 0.0,
            u_prev2: 0.0,
            f1_prev1: 0.0,
            f2_prev1: 0.0,
            f2_prev2: 0.0,
            d1_prev: 0.0,
            initialized: false,
        }
    }

    fn reset(&mut self) {
        self.u_prev1 = 0.0;
        self.u_prev2 = 0.0;
        self.f1_prev1 = 0.0;
        self.f2_prev1 = 0.0;
        self.f2_prev2 = 0.0;
        self.d1_prev = 0.0;
        self.initialized = false;
    }

    #[inline]
    fn process_u(&mut self, u: f64, topology: DspTopology, order: DspAdaaOrder) -> f64 {
        let clamped_u = u.clamp(-64.0, 64.0);
        if self.topology != topology {
            self.topology = topology;
            self.initialized = false;
        }
        match order {
            DspAdaaOrder::Off => {
                self.u_prev2 = self.u_prev1;
                self.u_prev1 = clamped_u;
                self.initialized = false;
                flush_denormal(eval_f0(topology, clamped_u))
            }
            DspAdaaOrder::FirstOrder => {
                let f1 = eval_f1(topology, clamped_u);
                let out = if !self.initialized {
                    self.initialized = true;
                    eval_f0(topology, clamped_u)
                } else {
                    let du = clamped_u - self.u_prev1;
                    if du.abs() < ADAA1_TOLERANCE {
                        eval_f0(topology, 0.5 * (clamped_u + self.u_prev1))
                    } else {
                        (f1 - self.f1_prev1) / du
                    }
                };
                self.u_prev2 = self.u_prev1;
                self.u_prev1 = clamped_u;
                self.f1_prev1 = f1;
                flush_denormal(out)
            }
            DspAdaaOrder::SecondOrder => {
                let f2 = eval_f2(topology, clamped_u);
                if !self.initialized {
                    let f1 = eval_f1(topology, clamped_u);
                    self.u_prev1 = clamped_u;
                    self.u_prev2 = clamped_u;
                    self.f1_prev1 = f1;
                    self.f2_prev1 = f2;
                    self.f2_prev2 = f2;
                    self.d1_prev = f1;
                    self.initialized = true;
                    return flush_denormal(eval_f0(topology, clamped_u));
                }
                let du1 = clamped_u - self.u_prev1;
                let d1_curr = if du1.abs() < ADAA2_TOLERANCE {
                    eval_f1(topology, 0.5 * (clamped_u + self.u_prev1))
                } else {
                    (f2 - self.f2_prev1) / du1
                };
                let du_span = clamped_u - self.u_prev2;
                let out = if du_span.abs() >= ADAA2_TOLERANCE {
                    2.0 * (d1_curr - self.d1_prev) / du_span
                } else {
                    let x_bar = 0.5 * (clamped_u + self.u_prev2);
                    let delta = x_bar - self.u_prev1;
                    if delta.abs() < ADAA2_TOLERANCE {
                        eval_f0(topology, 0.5 * (x_bar + self.u_prev1))
                    } else {
                        let f1_bar = eval_f1(topology, x_bar);
                        let f2_bar = eval_f2(topology, x_bar);
                        let secant = (f2_bar - self.f2_prev1) / delta;
                        2.0 * (f1_bar - secant) / delta
                    }
                };
                self.u_prev2 = self.u_prev1;
                self.u_prev1 = clamped_u;
                self.f2_prev2 = self.f2_prev1;
                self.f2_prev1 = f2;
                self.d1_prev = d1_curr;
                flush_denormal(out)
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DcBlocker10Hz {
    r: f64,
    x_prev: f64,
    y_prev: f64,
}

impl DcBlocker10Hz {
    pub fn new(sample_rate: f64) -> Self {
        let r = (-TAU * DC_BLOCKER_CUTOFF_HZ / sample_rate.max(1000.0))
            .exp()
            .clamp(0.5, 0.99995);
        Self {
            r,
            x_prev: 0.0,
            y_prev: 0.0,
        }
    }

    pub fn reset(&mut self) {
        self.x_prev = 0.0;
        self.y_prev = 0.0;
    }

    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(x - self.x_prev + self.r * self.y_prev);
        self.x_prev = flush_denormal(x);
        self.y_prev = y;
        y
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AdaaBandShaper {
    core: AdaaCoreState,
    os_2x: Halfband2xFilter,
    dc_blocker: DcBlocker10Hz,
}

impl AdaaBandShaper {
    pub fn new(sample_rate: f64) -> Self {
        Self {
            core: AdaaCoreState::new(DspTopology::Triode),
            os_2x: Halfband2xFilter::default(),
            dc_blocker: DcBlocker10Hz::new(sample_rate),
        }
    }

    pub fn reset(&mut self) {
        self.core.reset();
        self.os_2x.reset();
        self.dc_blocker.reset();
    }

    #[inline]
    pub fn process_sample(
        &mut self,
        input: f64,
        topology: DspTopology,
        order: DspAdaaOrder,
        drive_linear: f64,
        bias_dc: f64,
    ) -> f64 {
        let shaped = match order {
            DspAdaaOrder::SecondOrder => {
                let (s0, s1) = self.os_2x.upsample(input);
                let u0 = drive_linear * (s0 + bias_dc);
                let u1 = drive_linear * (s1 + bias_dc);
                let y0 = self.core.process_u(u0, topology, DspAdaaOrder::SecondOrder);
                let y1 = self.core.process_u(u1, topology, DspAdaaOrder::SecondOrder);
                self.os_2x.downsample(y0, y1)
            }
            DspAdaaOrder::FirstOrder | DspAdaaOrder::Off => {
                let u = drive_linear * (input + bias_dc);
                self.core.process_u(u, topology, order)
            }
        };
        self.dc_blocker.process(shaped)
    }
}
