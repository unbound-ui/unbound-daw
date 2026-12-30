use std::f64::consts::PI;

use super::formant_vowel_dsp::TripleFormantFilter;
use super::{DspFilterCircuit, DspFilterResponse, clamp_cutoff_hz, db_to_linear, sanitize_f64};

#[derive(Debug, Clone, Copy)]
pub(crate) struct FilterEvalSpec {
    pub circuit: DspFilterCircuit,
    pub response: DspFilterResponse,
    pub cutoff_hz: f64,
    pub resonance: f64,
    pub sem_morph: f64,
    pub vowel_morph: f64,
    pub sample_rate: f64,
}

#[inline]
fn complex_mul(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 * b.0 - a.1 * b.1, a.0 * b.1 + a.1 * b.0)
}

#[inline]
fn complex_div(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    let denom = b.0 * b.0 + b.1 * b.1;
    if denom <= 1e-30 {
        (0.0, 0.0)
    } else {
        (
            (a.0 * b.0 + a.1 * b.1) / denom,
            (a.1 * b.0 - a.0 * b.1) / denom,
        )
    }
}

#[inline]
fn complex_add(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 + b.0, a.1 + b.1)
}

#[inline]
fn complex_sub(a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
    (a.0 - b.0, a.1 - b.1)
}

#[inline]
fn complex_scale(a: (f64, f64), s: f64) -> (f64, f64) {
    (a.0 * s, a.1 * s)
}

#[inline]
fn safe_resonance(resonance: f64) -> f64 {
    if resonance.is_finite() {
        resonance.clamp(0.0, 0.99)
    } else {
        0.0
    }
}

#[inline]
fn safe_unit(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[inline]
fn safe_sample_rate(sample_rate: f64) -> f64 {
    if sample_rate.is_finite() {
        sample_rate.clamp(8_000.0, 384_000.0)
    } else {
        48_000.0
    }
}

#[inline]
fn ms20_diode_clip(value: f64) -> f64 {
    let asym = value + 0.08 * value * value / (1.0 + value.abs());
    (asym * 1.15).tanh() / 1.15
}

#[inline]
fn diode303_asym_clip(value: f64) -> f64 {
    let asym = value + 0.12 * value * value / (1.0 + value.abs());
    asym.tanh()
}

#[inline]
fn moog_stage_clip(value: f64) -> f64 {
    (value * 0.95).tanh() / 0.95
}

#[inline]
fn antiderivative_tanh(x: f64) -> f64 {
    let ax = x.abs();
    ax + (0.5 * (1.0 + (-2.0 * ax).exp())).ln()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct AdaaTanhShaper {
    prev_x: f64,
    prev_f1: f64,
    initialized: bool,
}

impl Default for AdaaTanhShaper {
    fn default() -> Self {
        Self::new()
    }
}

impl AdaaTanhShaper {
    pub(crate) fn new() -> Self {
        Self {
            prev_x: 0.0,
            prev_f1: 0.0,
            initialized: false,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.prev_x = 0.0;
        self.prev_f1 = 0.0;
        self.initialized = false;
    }

    pub(crate) fn process(&mut self, input: f64, drive_db: f64) -> f64 {
        let x_in = sanitize_f64(input).clamp(-8.0, 8.0);
        let safe_db = if drive_db.is_finite() {
            drive_db.clamp(-24.0, 36.0)
        } else {
            0.0
        };
        let drive = db_to_linear(safe_db);
        let x = (x_in * drive).clamp(-24.0, 24.0);

        let f1_x = antiderivative_tanh(x);
        let y = if !self.initialized {
            self.initialized = true;
            x.tanh()
        } else {
            let diff = x - self.prev_x;
            if diff.abs() < 1e-5 {
                (0.5 * (x + self.prev_x)).tanh()
            } else {
                (f1_x - self.prev_f1) / diff
            }
        };

        self.prev_x = sanitize_f64(x);
        self.prev_f1 = sanitize_f64(f1_x);

        let compensation = drive.clamp(1.0, 64.0).powf(-0.35);
        sanitize_f64((y * compensation).clamp(-8.0, 8.0))
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct ZdfAnalogFilterCore {
    moog_s: [f64; 4],
    ms20_s: [f64; 2],
    sem_ic1: f64,
    sem_ic2: f64,
    diode_s: [f64; 4],
    formant: TripleFormantFilter,
}

impl Default for ZdfAnalogFilterCore {
    fn default() -> Self {
        Self::new()
    }
}

impl ZdfAnalogFilterCore {
    pub(crate) fn new() -> Self {
        Self {
            moog_s: [0.0; 4],
            ms20_s: [0.0; 2],
            sem_ic1: 0.0,
            sem_ic2: 0.0,
            diode_s: [0.0; 4],
            formant: TripleFormantFilter::new(),
        }
    }

    pub(crate) fn reset(&mut self) {
        self.moog_s = [0.0; 4];
        self.ms20_s = [0.0; 2];
        self.sem_ic1 = 0.0;
        self.sem_ic2 = 0.0;
        self.diode_s = [0.0; 4];
        self.formant.reset();
    }

    pub(crate) fn process(&mut self, input: f64, spec: FilterEvalSpec) -> f64 {
        let sr = safe_sample_rate(spec.sample_rate);
        let fc = clamp_cutoff_hz(spec.cutoff_hz, sr);
        let res = safe_resonance(spec.resonance);
        let x = sanitize_f64(input).clamp(-8.0, 8.0);

        let out = match spec.circuit {
            DspFilterCircuit::MoogLadder24 => self.process_moog(x, spec.response, fc, res, sr),
            DspFilterCircuit::Ms20SallenKey => self.process_ms20(x, spec.response, fc, res, sr),
            DspFilterCircuit::SemStateVariable => {
                self.process_sem(x, spec.response, fc, res, safe_unit(spec.sem_morph), sr)
            }
            DspFilterCircuit::DiodeLadder303 => {
                self.process_diode303(x, spec.response, fc, res, sr)
            }
            DspFilterCircuit::TripleFormantVowel => {
                self.formant.process(x, fc, spec.vowel_morph, res, sr)
            }
        };

        sanitize_f64(out.clamp(-8.0, 8.0))
    }

    fn process_moog(
        &mut self,
        x: f64,
        response: DspFilterResponse,
        fc: f64,
        res: f64,
        sr: f64,
    ) -> f64 {
        let g = (PI * fc / sr).tan().clamp(1e-5, 20.0);
        let big_g = g / (1.0 + g);
        let big_g2 = big_g * big_g;
        let big_g3 = big_g2 * big_g;
        let big_g4 = big_g2 * big_g2;
        let k = 3.85 * res;

        let comp_input = x * (1.0 + 0.5 * k);
        let state_sum = big_g3 * self.moog_s[0]
            + big_g2 * self.moog_s[1]
            + big_g * self.moog_s[2]
            + self.moog_s[3];
        let u = (comp_input - k * state_sum) / (1.0 + k * big_g4);
        let mut v = u.tanh();

        let mut y = [0.0; 4];
        for (i, out_y) in y.iter_mut().enumerate() {
            let v_step = (v - self.moog_s[i]) * big_g;
            let yi = v_step + self.moog_s[i];
            self.moog_s[i] = sanitize_f64((yi + v_step).clamp(-12.0, 12.0));
            *out_y = yi;
            if i < 3 {
                v = moog_stage_clip(yi);
            }
        }

        let u_nl = u.tanh();
        match response {
            DspFilterResponse::LowPass => y[3],
            DspFilterResponse::HighPass => u_nl - 4.0 * y[0] + 6.0 * y[1] - 4.0 * y[2] + y[3],
            DspFilterResponse::BandPass => 4.0 * (y[1] - 2.0 * y[2] + y[3]),
            DspFilterResponse::Notch => u_nl - 4.0 * y[0] + 6.0 * y[1] - 4.0 * y[2],
        }
    }

    fn process_ms20(
        &mut self,
        x: f64,
        response: DspFilterResponse,
        fc: f64,
        res: f64,
        sr: f64,
    ) -> f64 {
        let g = (PI * fc / sr).tan().clamp(1e-5, 20.0);
        let big_g = g / (1.0 + g);
        let k = 1.92 * res;
        let one_minus_g = 1.0 - big_g;

        let s0 = self.ms20_s[0];
        let s1 = self.ms20_s[1];

        let denom = (1.0 - k * big_g * one_minus_g).max(0.1);
        let y1_lin = (big_g * x + one_minus_g * s0 - k * big_g * one_minus_g * s1) / denom;
        let bp_lin = one_minus_g * (y1_lin - s1);
        let bp_sat = ms20_diode_clip(bp_lin);
        let u = x + k * bp_sat;

        let v1 = (u - s0) * big_g;
        let y1 = v1 + s0;
        self.ms20_s[0] = sanitize_f64((y1 + v1).clamp(-12.0, 12.0));

        let v2 = (y1 - s1) * big_g;
        let y2 = v2 + s1;
        self.ms20_s[1] = sanitize_f64((y2 + v2).clamp(-12.0, 12.0));

        let bp = y1 - y2;
        let hp = u - 2.0 * y1 + y2;
        match response {
            DspFilterResponse::LowPass => y2,
            DspFilterResponse::HighPass => hp,
            DspFilterResponse::BandPass => bp,
            DspFilterResponse::Notch => hp + y2,
        }
    }

    fn process_sem(
        &mut self,
        x: f64,
        response: DspFilterResponse,
        fc: f64,
        res: f64,
        sem_morph: f64,
        sr: f64,
    ) -> f64 {
        let g = (PI * fc / sr).tan().clamp(1e-5, 20.0);
        let k = (2.0 - 1.92 * res).max(0.06);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;

        let v3 = x - self.sem_ic2;
        let v1 = a1 * self.sem_ic1 + a2 * v3;
        let v2 = self.sem_ic2 + a2 * self.sem_ic1 + a3 * v3;

        self.sem_ic1 = sanitize_f64((2.0 * v1 - self.sem_ic1).clamp(-16.0, 16.0));
        self.sem_ic2 = sanitize_f64((2.0 * v2 - self.sem_ic2).clamp(-16.0, 16.0));

        let lp = v2;
        let bp = v1;
        let hp = x - k * v1 - v2;
        let notch = hp + lp;

        if sem_morph <= 1e-6 {
            match response {
                DspFilterResponse::LowPass => lp,
                DspFilterResponse::HighPass => hp,
                DspFilterResponse::BandPass => bp,
                DspFilterResponse::Notch => notch,
            }
        } else {
            let scaled = sem_morph * 3.0;
            if scaled < 1.0 {
                lp + (bp - lp) * scaled
            } else if scaled < 2.0 {
                let t = scaled - 1.0;
                bp + (hp - bp) * t
            } else {
                let t = (scaled - 2.0).clamp(0.0, 1.0);
                hp + (notch - hp) * t
            }
        }
    }

    fn process_diode303(
        &mut self,
        x: f64,
        response: DspFilterResponse,
        fc: f64,
        res: f64,
        sr: f64,
    ) -> f64 {
        let g = (PI * fc / sr).tan().clamp(1e-5, 20.0);
        let g1 = g / (1.0 + g);
        let g2 = g / (1.0 + 0.5 * g);
        let k = 15.5 * res;

        let g_prod = g1 * g2 * g2 * g2;
        let state_fb = 0.25 * self.diode_s[0]
            + 0.35 * self.diode_s[1]
            + 0.5 * self.diode_s[2]
            + self.diode_s[3];
        let u_lin = (x * (1.0 + 0.12 * k) - k * 0.24 * state_fb) / (1.0 + k * 0.24 * g_prod);
        let u = diode303_asym_clip(u_lin);

        let v0 = (u + 0.5 * self.diode_s[1] - self.diode_s[0]) * g1;
        let y0 = v0 + self.diode_s[0];
        self.diode_s[0] = sanitize_f64((y0 + v0).clamp(-12.0, 12.0));

        let v1 = (diode303_asym_clip(y0) + 0.45 * self.diode_s[2] - self.diode_s[1]) * g2 * 0.5;
        let y1 = v1 + self.diode_s[1];
        self.diode_s[1] = sanitize_f64((y1 + v1).clamp(-12.0, 12.0));

        let v2 = (y1 + 0.45 * self.diode_s[3] - self.diode_s[2]) * g2 * 0.5;
        let y2 = v2 + self.diode_s[2];
        self.diode_s[2] = sanitize_f64((y2 + v2).clamp(-12.0, 12.0));

        let v3 = (y2 - self.diode_s[3]) * g2 * 0.5;
        let y3 = v3 + self.diode_s[3];
        self.diode_s[3] = sanitize_f64((y3 + v3).clamp(-12.0, 12.0));

        match response {
            DspFilterResponse::LowPass => y3,
            DspFilterResponse::HighPass => u - 3.0 * y0 + 3.0 * y1 - y2,
            DspFilterResponse::BandPass => 2.5 * (y1 - y3),
            DspFilterResponse::Notch => u - 2.0 * (y1 - y3),
        }
    }
}

pub(crate) fn evaluate_node_complex_response(spec: FilterEvalSpec, freq_hz: f64) -> (f64, f64) {
    let sr = safe_sample_rate(spec.sample_rate);
    let fc = clamp_cutoff_hz(spec.cutoff_hz, sr);
    let res = safe_resonance(spec.resonance);
    let f = if freq_hz.is_finite() {
        freq_hz.clamp(1.0, sr * 0.49)
    } else {
        1_000.0
    };

    if matches!(spec.circuit, DspFilterCircuit::TripleFormantVowel) {
        return TripleFormantFilter::complex_response(fc, spec.vowel_morph, res, f, sr);
    }

    let g = (PI * fc / sr).tan().clamp(1e-5, 20.0);
    let w = (PI * f / sr).tan().clamp(1e-6, 1e4);
    let s = (0.0, w / g);

    match spec.circuit {
        DspFilterCircuit::MoogLadder24 => {
            let k = 3.85 * res;
            let one_plus_s = (1.0, s.1);
            let p2 = complex_mul(one_plus_s, one_plus_s);
            let p3 = complex_mul(p2, one_plus_s);
            let p4 = complex_mul(p2, p2);
            let denom = complex_add(p4, (k, 0.0));
            let gain = 1.0 + 0.5 * k;
            let h1 = complex_div((gain, 0.0), one_plus_s);
            let h_lp = complex_div((gain, 0.0), denom);
            let s2 = complex_mul(s, s);
            let s4 = complex_mul(s2, s2);
            match spec.response {
                DspFilterResponse::LowPass => h_lp,
                DspFilterResponse::HighPass => complex_div(complex_scale(s4, gain), denom),
                DspFilterResponse::BandPass => {
                    let num = complex_scale(complex_mul(s2, one_plus_s), 2.0 * gain);
                    let _ = (p3, h1);
                    complex_div(num, denom)
                }
                DspFilterResponse::Notch => {
                    let num = complex_scale(complex_add(s4, (1.0, 0.0)), gain);
                    complex_div(num, denom)
                }
            }
        }
        DspFilterCircuit::Ms20SallenKey => {
            let k = 1.92 * res;
            let s2 = complex_mul(s, s);
            let denom = complex_add(complex_add(s2, complex_scale(s, 2.0 - k)), (1.0, 0.0));
            match spec.response {
                DspFilterResponse::LowPass => complex_div((1.0, 0.0), denom),
                DspFilterResponse::HighPass => complex_div(s2, denom),
                DspFilterResponse::BandPass => complex_div(s, denom),
                DspFilterResponse::Notch => complex_div(complex_add(s2, (1.0, 0.0)), denom),
            }
        }
        DspFilterCircuit::SemStateVariable => {
            let k = (2.0 - 1.92 * res).max(0.06);
            let s2 = complex_mul(s, s);
            let denom = complex_add(complex_add(s2, complex_scale(s, k)), (1.0, 0.0));
            let lp = complex_div((1.0, 0.0), denom);
            let bp = complex_div(s, denom);
            let hp = complex_div(s2, denom);
            let notch = complex_add(hp, lp);
            let morph = safe_unit(spec.sem_morph);
            if morph <= 1e-6 {
                match spec.response {
                    DspFilterResponse::LowPass => lp,
                    DspFilterResponse::HighPass => hp,
                    DspFilterResponse::BandPass => bp,
                    DspFilterResponse::Notch => notch,
                }
            } else {
                let scaled = morph * 3.0;
                if scaled < 1.0 {
                    complex_add(lp, complex_scale(complex_sub(bp, lp), scaled))
                } else if scaled < 2.0 {
                    let t = scaled - 1.0;
                    complex_add(bp, complex_scale(complex_sub(hp, bp), t))
                } else {
                    let t = (scaled - 2.0).clamp(0.0, 1.0);
                    complex_add(hp, complex_scale(complex_sub(notch, hp), t))
                }
            }
        }
        DspFilterCircuit::DiodeLadder303 => {
            let k = 3.2 * res;
            let one_plus_s = (1.0, s.1);
            let p2 = complex_mul(one_plus_s, one_plus_s);
            let p3 = complex_mul(p2, one_plus_s);
            let denom = complex_add(p3, (k, 0.0));
            let gain = 1.0 + 0.35 * k;
            let s3 = complex_mul(complex_mul(s, s), s);
            match spec.response {
                DspFilterResponse::LowPass => complex_div((gain, 0.0), denom),
                DspFilterResponse::HighPass => complex_div(complex_scale(s3, gain), denom),
                DspFilterResponse::BandPass => complex_div(complex_scale(s, 1.8 * gain), denom),
                DspFilterResponse::Notch => {
                    complex_div(complex_scale(complex_add(s3, (1.0, 0.0)), gain), denom)
                }
            }
        }
        DspFilterCircuit::TripleFormantVowel => (0.0, 0.0),
    }
}
