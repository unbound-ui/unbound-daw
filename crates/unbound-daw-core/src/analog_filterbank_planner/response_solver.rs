use std::f64::consts::{FRAC_1_SQRT_2, PI, SQRT_2};

use super::formant_vowel::evaluate_vowel_formants;
use super::{
    FilterbankResponsePlan, PLANNER_NODE_COUNT, PLANNER_RESPONSE_BINS, PlannerCircuitModel,
    PlannerFilterNode, PlannerResponseMode, PlannerRoutingTopology,
};

#[derive(Clone, Copy)]
struct Complex64 {
    re: f64,
    im: f64,
}

impl Complex64 {
    const fn new(re: f64, im: f64) -> Self {
        Self { re, im }
    }

    const fn unity() -> Self {
        Self { re: 1.0, im: 0.0 }
    }

    const fn zero() -> Self {
        Self { re: 0.0, im: 0.0 }
    }

    fn add(self, rhs: Self) -> Self {
        Self {
            re: self.re + rhs.re,
            im: self.im + rhs.im,
        }
    }

    fn sub(self, rhs: Self) -> Self {
        Self {
            re: self.re - rhs.re,
            im: self.im - rhs.im,
        }
    }

    fn mul(self, rhs: Self) -> Self {
        Self {
            re: self.re * rhs.re - self.im * rhs.im,
            im: self.re * rhs.im + self.im * rhs.re,
        }
    }

    fn scale(self, s: f64) -> Self {
        Self {
            re: self.re * s,
            im: self.im * s,
        }
    }

    fn mag_sq(self) -> f64 {
        self.re * self.re + self.im * self.im
    }

    fn mag(self) -> f64 {
        let sq = self.mag_sq();
        if sq.is_finite() && sq >= 0.0 {
            sq.sqrt()
        } else {
            0.0
        }
    }

    fn div_safe(self, rhs: Self, min_denom_mag: f64) -> Self {
        let denom_sq = rhs.mag_sq();
        let min_sq = min_denom_mag * min_denom_mag;
        let safe_denom = if denom_sq.is_finite() && denom_sq >= min_sq {
            rhs
        } else if denom_sq.is_finite() && denom_sq > 0.0 {
            rhs.scale(min_denom_mag / denom_sq.sqrt())
        } else {
            Self::new(min_denom_mag, 0.0)
        };
        let safe_sq = safe_denom.mag_sq();
        if safe_sq > 0.0 && safe_sq.is_finite() {
            Self::new(
                (self.re * safe_denom.re + self.im * safe_denom.im) / safe_sq,
                (self.im * safe_denom.re - self.re * safe_denom.im) / safe_sq,
            )
        } else {
            Self::zero()
        }
    }
}

fn sanitize_sample_rate(sample_rate_hz: f64) -> f64 {
    if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz.clamp(100.0, 768_000.0)
    } else {
        48_000.0
    }
}

fn sanitize_unit(x: f64) -> f64 {
    if x.is_finite() {
        x.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn sanitize_gain_linear(gain_db: f64) -> f64 {
    let db = if gain_db.is_finite() {
        gain_db.clamp(-60.0, 36.0)
    } else {
        0.0
    };
    10.0_f64.powf(db / 20.0)
}

fn mag_to_db(mag: f64) -> f32 {
    let safe_mag = if mag.is_finite() { mag.max(1e-6) } else { 1e-6 };
    let db = 20.0 * safe_mag.log10();
    db.clamp(-60.0, 36.0) as f32
}

fn prewarp_s_w(freq_hz: f64, cutoff_hz: f64, fs: f64) -> f64 {
    let max_hz = 0.49 * fs;
    let f = if freq_hz.is_finite() {
        freq_hz.clamp(1.0, max_hz)
    } else {
        1000.0_f64.min(max_hz)
    };
    let fc = if cutoff_hz.is_finite() {
        cutoff_hz.clamp(10.0, max_hz)
    } else {
        1000.0_f64.min(max_hz)
    };
    let num = (PI * f / fs).tan();
    let den = (PI * fc / fs).tan();
    if den.is_finite() && den > 1e-12 && num.is_finite() {
        num / den
    } else {
        1.0
    }
}

fn eval_moog_ladder(s_w: f64, r: f64, response: PlannerResponseMode) -> Complex64 {
    let k = 3.96 * r;
    let comp = 1.0 + 0.5 * k;
    let s = Complex64::new(0.0, s_w);
    let one_plus_s = Complex64::new(1.0, s_w);
    let g_lp = Complex64::unity().div_safe(one_plus_s, 1e-6);
    let g_hp = s.div_safe(one_plus_s, 1e-6);

    match response {
        PlannerResponseMode::LowPass => {
            let g2 = g_lp.mul(g_lp);
            let l = g2.mul(g2);
            let denom = Complex64::unity().add(l.scale(k));
            l.scale(comp).div_safe(denom, 1e-4)
        }
        PlannerResponseMode::HighPass => {
            let g2 = g_hp.mul(g_hp);
            let l = g2.mul(g2);
            let denom = Complex64::unity().add(l.scale(k));
            l.scale(comp).div_safe(denom, 1e-4)
        }
        PlannerResponseMode::BandPass => {
            let lp2 = g_lp.mul(g_lp);
            let hp2 = g_hp.mul(g_hp);
            let l = lp2.mul(hp2);
            let denom = Complex64::unity().add(l.scale(k));
            l.scale(4.0 * comp).div_safe(denom, 1e-4)
        }
        PlannerResponseMode::Notch => {
            let s2 = one_plus_s.mul(one_plus_s);
            let s4 = s2.mul(s2);
            let n = 1.0 - s_w * s_w;
            let num = Complex64::new(n * n * comp, 0.0);
            let denom = s4.add(Complex64::new(k, 0.0));
            num.div_safe(denom, 1e-4)
        }
    }
}

fn eval_svf_mode(s_w: f64, damp: f64, response: PlannerResponseMode) -> Complex64 {
    let denom = Complex64::new(1.0 - s_w * s_w, damp * s_w);
    let num = match response {
        PlannerResponseMode::LowPass => Complex64::unity(),
        PlannerResponseMode::HighPass => Complex64::new(-s_w * s_w, 0.0),
        PlannerResponseMode::BandPass => Complex64::new(0.0, damp * s_w),
        PlannerResponseMode::Notch => Complex64::new(1.0 - s_w * s_w, 0.0),
    };
    num.div_safe(denom, 1e-4)
}

fn eval_sem_svf(s_w: f64, r: f64, response: PlannerResponseMode, sem_morph: f64) -> Complex64 {
    let damp = (SQRT_2 * (1.0 - 0.96 * r)).max(0.02);
    let primary = eval_svf_mode(s_w, damp, response);
    if sem_morph <= 0.0 {
        return primary;
    }
    let m = sanitize_unit(sem_morph);
    match response {
        PlannerResponseMode::LowPass => {
            let notch = eval_svf_mode(s_w, damp, PlannerResponseMode::Notch);
            if m <= 0.5 {
                let t = m * 2.0;
                primary.scale(1.0 - t).add(notch.scale(t))
            } else {
                let hp = eval_svf_mode(s_w, damp, PlannerResponseMode::HighPass);
                let t = (m - 0.5) * 2.0;
                notch.scale(1.0 - t).add(hp.scale(t))
            }
        }
        PlannerResponseMode::HighPass => {
            let lp = eval_svf_mode(s_w, damp, PlannerResponseMode::LowPass);
            primary.scale(1.0 - m).add(lp.scale(m))
        }
        PlannerResponseMode::BandPass => {
            let notch = eval_svf_mode(s_w, damp, PlannerResponseMode::Notch);
            primary.scale(1.0 - m).add(notch.scale(m))
        }
        PlannerResponseMode::Notch => {
            let bp = eval_svf_mode(s_w, damp, PlannerResponseMode::BandPass);
            primary.scale(1.0 - m).add(bp.scale(m))
        }
    }
}

fn eval_ms20_sallen_key(s_w: f64, r: f64, response: PlannerResponseMode) -> Complex64 {
    let k = 1.98 * r;
    let damp = (2.0 - k).max(0.02);
    eval_svf_mode(s_w, damp, response)
}

fn eval_diode_ladder(s_w: f64, r: f64, response: PlannerResponseMode) -> Complex64 {
    let k = 16.0 * r;
    let s = Complex64::new(0.0, s_w);
    let one_plus_s = Complex64::new(1.0, s_w);
    let c_plus_s = Complex64::new(1.5, s_w);

    let y4 = Complex64::unity();
    let y3 = one_plus_s.mul(y4);
    let y2 = c_plus_s.mul(y3).sub(y4.scale(0.5));
    let y1 = c_plus_s.mul(y2).sub(y3.scale(0.5));
    let denom = c_plus_s.mul(y1).sub(y2.scale(0.5)).add(y4.scale(k));

    let comp = 1.0 + k;
    let num = match response {
        PlannerResponseMode::LowPass => Complex64::new(comp, 0.0),
        PlannerResponseMode::HighPass => {
            let s2 = s.mul(s);
            let s4 = s2.mul(s2);
            s4.scale(comp)
        }
        PlannerResponseMode::BandPass => {
            let s2 = s.mul(s);
            s2.scale(4.0 * comp)
        }
        PlannerResponseMode::Notch => {
            let n = 1.0 - s_w * s_w;
            Complex64::new(n * n * comp, 0.0)
        }
    };
    num.div_safe(denom, 1e-4)
}

fn eval_triple_formant(freq_hz: f64, node: &PlannerFilterNode, fs: f64) -> Complex64 {
    let triplet = evaluate_vowel_formants(node.vowel_morph, fs);
    let cutoff = if node.cutoff_hz.is_finite() {
        node.cutoff_hz.clamp(20.0, 0.48 * fs)
    } else {
        1000.0_f64.min(0.48 * fs)
    };
    let ratio = (cutoff / 1000.0).clamp(0.25, 4.0);
    let max_f = 0.48 * fs;
    let freqs = [
        (triplet.f1_hz * ratio).clamp(20.0, max_f),
        (triplet.f2_hz * ratio).clamp(20.0, max_f),
        (triplet.f3_hz * ratio).clamp(20.0, max_f),
    ];
    let qs = [triplet.q1, triplet.q2, triplet.q3];
    let r = sanitize_unit(node.resonance);

    let mut sum = Complex64::zero();
    for k in 0..3 {
        let s_w = prewarp_s_w(freq_hz, freqs[k], fs);
        let damp = ((1.0 / qs[k].max(0.5)) * (1.0 - 0.5 * r)).max(0.02);
        let h_k = eval_svf_mode(s_w, damp, node.response);
        let g_lin = sanitize_gain_linear(triplet.gain_db[k]);
        sum = sum.add(h_k.scale(g_lin));
    }
    sum
}

fn eval_node(freq_hz: f64, node: &PlannerFilterNode, fs: f64) -> Complex64 {
    let r = sanitize_unit(node.resonance);
    let base = match node.circuit {
        PlannerCircuitModel::MoogLadder24 => {
            let s_w = prewarp_s_w(freq_hz, node.cutoff_hz, fs);
            eval_moog_ladder(s_w, r, node.response)
        }
        PlannerCircuitModel::Ms20SallenKey => {
            let s_w = prewarp_s_w(freq_hz, node.cutoff_hz, fs);
            eval_ms20_sallen_key(s_w, r, node.response)
        }
        PlannerCircuitModel::SemStateVariable => {
            let s_w = prewarp_s_w(freq_hz, node.cutoff_hz, fs);
            eval_sem_svf(s_w, r, node.response, node.sem_morph)
        }
        PlannerCircuitModel::DiodeLadder303 => {
            let s_w = prewarp_s_w(freq_hz, node.cutoff_hz, fs);
            eval_diode_ladder(s_w, r, node.response)
        }
        PlannerCircuitModel::TripleFormantVowel => eval_triple_formant(freq_hz, node, fs),
    };
    base.scale(sanitize_gain_linear(node.gain_db))
}

fn series_pair(
    nodes: &[PlannerFilterNode; PLANNER_NODE_COUNT],
    h: &[Complex64; PLANNER_NODE_COUNT],
    a: usize,
    b: usize,
) -> Complex64 {
    let mut out = Complex64::unity();
    if nodes[a].enabled {
        out = out.mul(h[a]);
    }
    if nodes[b].enabled {
        out = out.mul(h[b]);
    }
    out
}

pub fn evaluate_filterbank_response_128(
    routing: PlannerRoutingTopology,
    nodes: &[PlannerFilterNode; PLANNER_NODE_COUNT],
    feedback_amount: f64,
    sample_rate_hz: f64,
) -> FilterbankResponsePlan {
    let fs = sanitize_sample_rate(sample_rate_hz);
    let fb = if feedback_amount.is_finite() {
        feedback_amount.clamp(-0.85, 0.85)
    } else {
        0.0
    };

    let any_enabled = nodes.iter().any(|n| n.enabled);
    let mut freqs_hz = [0.0_f32; PLANNER_RESPONSE_BINS];
    let mut combined_mag_db = [0.0_f32; PLANNER_RESPONSE_BINS];
    let mut combined_phase_rad = [0.0_f32; PLANNER_RESPONSE_BINS];
    let mut node_mag_db = [[0.0_f32; PLANNER_RESPONSE_BINS]; PLANNER_NODE_COUNT];

    for i in 0..PLANNER_RESPONSE_BINS {
        let f_f64 = 20.0 * 1000.0_f64.powf(i as f64 / (PLANNER_RESPONSE_BINS - 1) as f64);
        freqs_hz[i] = f_f64 as f32;

        let mut node_h = [Complex64::unity(); PLANNER_NODE_COUNT];
        for k in 0..PLANNER_NODE_COUNT {
            if nodes[k].enabled {
                let hk = eval_node(f_f64, &nodes[k], fs);
                node_h[k] = hk;
                node_mag_db[k][i] = mag_to_db(hk.mag());
            } else {
                node_h[k] = match routing {
                    PlannerRoutingTopology::Parallel if any_enabled => Complex64::zero(),
                    _ => Complex64::unity(),
                };
                node_mag_db[k][i] = 0.0;
            }
        }

        let h_open = if !any_enabled {
            Complex64::unity()
        } else {
            match routing {
                PlannerRoutingTopology::Serial => {
                    let mut prod = Complex64::unity();
                    for k in 0..PLANNER_NODE_COUNT {
                        if nodes[k].enabled {
                            prod = prod.mul(node_h[k]);
                        }
                    }
                    prod
                }
                PlannerRoutingTopology::Parallel => {
                    let mut sum = Complex64::zero();
                    let mut count = 0_usize;
                    for k in 0..PLANNER_NODE_COUNT {
                        if nodes[k].enabled {
                            sum = sum.add(node_h[k]);
                            count += 1;
                        }
                    }
                    if count > 0 {
                        sum.scale(1.0 / count as f64)
                    } else {
                        Complex64::unity()
                    }
                }
                PlannerRoutingTopology::DualStereoSplit => {
                    let left = series_pair(nodes, &node_h, 0, 1);
                    let right = series_pair(nodes, &node_h, 2, 3);
                    left.add(right).scale(0.5)
                }
                PlannerRoutingTopology::MidSideMatrix => {
                    let mid = series_pair(nodes, &node_h, 0, 1);
                    let side = series_pair(nodes, &node_h, 2, 3);
                    mid.scale(FRAC_1_SQRT_2)
                        .add(side.scale(1.0 - FRAC_1_SQRT_2))
                }
            }
        };

        let omega = 2.0 * PI * f_f64.clamp(1.0, 0.49 * fs) / fs;
        let z_inv = Complex64::new(omega.cos(), -omega.sin());
        let denom = Complex64::unity().sub(h_open.mul(z_inv).scale(fb));
        let h_total = h_open.div_safe(denom, 1e-4);

        combined_mag_db[i] = mag_to_db(h_total.mag());
        combined_phase_rad[i] = if h_total.im.is_finite() && h_total.re.is_finite() {
            h_total.im.atan2(h_total.re) as f32
        } else {
            0.0
        };
    }

    FilterbankResponsePlan {
        sample_rate_hz: fs,
        freqs_hz,
        combined_mag_db,
        combined_phase_rad,
        node_mag_db,
    }
}
