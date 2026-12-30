use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use crate::smoother::{ParamSmoother, flush_denormal};

const BUTTERWORTH6_QS: [f64; 3] = [
    0.517_638_090_205_041_5,
    FRAC_1_SQRT_2,
    1.931_851_652_578_136_6,
];
const ISOLATOR_LOW_MID_HZ: f64 = 280.0;
const ISOLATOR_MID_HIGH_HZ: f64 = 3_000.0;
const MAX_ISOLATOR_GAIN_LINEAR: f64 = 3.981_071_705_534_972_2;
const COLOR_FILTER_BYPASS_DEADBAND: f64 = 1e-4;
const COLOR_FILTER_CROSSFADE_SPAN: f64 = 0.02;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IsolatorEqParams {
    pub low_gain: f32,
    pub mid_gain: f32,
    pub high_gain: f32,
    pub low_kill: bool,
    pub mid_kill: bool,
    pub high_kill: bool,
}

impl Default for IsolatorEqParams {
    fn default() -> Self {
        Self {
            low_gain: 1.0,
            mid_gain: 1.0,
            high_gain: 1.0,
            low_kill: false,
            mid_kill: false,
            high_kill: false,
        }
    }
}

impl IsolatorEqParams {
    pub fn from_db(low_db: Option<f32>, mid_db: Option<f32>, high_db: Option<f32>) -> Self {
        let to_lin = |db: Option<f32>| -> (f32, bool) {
            match db {
                None => (0.0, true),
                Some(v) if !v.is_finite() || v <= -96.0 => (0.0, true),
                Some(v) => (10.0_f32.powf(v.clamp(-96.0, 12.0) / 20.0), false),
            }
        };
        let (low_gain, low_kill) = to_lin(low_db);
        let (mid_gain, mid_kill) = to_lin(mid_db);
        let (high_gain, high_kill) = to_lin(high_db);
        Self {
            low_gain,
            mid_gain,
            high_gain,
            low_kill,
            mid_kill,
            high_kill,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Biquad2 {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad2 {
    fn lowpass(cutoff_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.clamp(8_000.0, 384_000.0);
        let fc = cutoff_hz.clamp(15.0, sr * 0.45);
        let w0 = TAU * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b1 = (1.0 - cos_w0) * inv_a0;
        let b0 = 0.5 * b1;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn highpass(cutoff_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.clamp(8_000.0, 384_000.0);
        let fc = cutoff_hz.clamp(15.0, sr * 0.45);
        let w0 = TAU * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let inv_a0 = 1.0 / (1.0 + alpha);
        let b0 = 0.5 * (1.0 + cos_w0) * inv_a0;
        let b1 = -(1.0 + cos_w0) * inv_a0;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn allpass(cutoff_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let sr = sample_rate_hz.clamp(8_000.0, 384_000.0);
        let fc = cutoff_hz.clamp(15.0, sr * 0.45);
        let w0 = TAU * fc / sr;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * q.max(0.1));
        let inv_a0 = 1.0 / (1.0 + alpha);
        Self {
            b0: (1.0 - alpha) * inv_a0,
            b1: (-2.0 * cos_w0) * inv_a0,
            b2: (1.0 + alpha) * inv_a0,
            a1: (-2.0 * cos_w0) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs_from(&mut self, other: &Self) {
        self.b0 = other.b0;
        self.b1 = other.b1;
        self.b2 = other.b2;
        self.a1 = other.a1;
        self.a2 = other.a2;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(self.b0 * x + self.z1);
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone, Copy)]
struct Lr12Filter {
    sections: [Biquad2; 6],
}

impl Lr12Filter {
    fn lowpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            sections: [
                Biquad2::lowpass(cutoff_hz, BUTTERWORTH6_QS[0], sample_rate_hz),
                Biquad2::lowpass(cutoff_hz, BUTTERWORTH6_QS[1], sample_rate_hz),
                Biquad2::lowpass(cutoff_hz, BUTTERWORTH6_QS[2], sample_rate_hz),
                Biquad2::lowpass(cutoff_hz, BUTTERWORTH6_QS[0], sample_rate_hz),
                Biquad2::lowpass(cutoff_hz, BUTTERWORTH6_QS[1], sample_rate_hz),
                Biquad2::lowpass(cutoff_hz, BUTTERWORTH6_QS[2], sample_rate_hz),
            ],
        }
    }

    fn highpass(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            sections: [
                Biquad2::highpass(cutoff_hz, BUTTERWORTH6_QS[0], sample_rate_hz),
                Biquad2::highpass(cutoff_hz, BUTTERWORTH6_QS[1], sample_rate_hz),
                Biquad2::highpass(cutoff_hz, BUTTERWORTH6_QS[2], sample_rate_hz),
                Biquad2::highpass(cutoff_hz, BUTTERWORTH6_QS[0], sample_rate_hz),
                Biquad2::highpass(cutoff_hz, BUTTERWORTH6_QS[1], sample_rate_hz),
                Biquad2::highpass(cutoff_hz, BUTTERWORTH6_QS[2], sample_rate_hz),
            ],
        }
    }

    fn allpass_match(cutoff_hz: f64, sample_rate_hz: f64) -> Self {
        Self {
            sections: [
                Biquad2::allpass(cutoff_hz, BUTTERWORTH6_QS[0], sample_rate_hz),
                Biquad2::allpass(cutoff_hz, BUTTERWORTH6_QS[1], sample_rate_hz),
                Biquad2::allpass(cutoff_hz, BUTTERWORTH6_QS[2], sample_rate_hz),
                Biquad2::allpass(cutoff_hz, BUTTERWORTH6_QS[0], sample_rate_hz),
                Biquad2::allpass(cutoff_hz, BUTTERWORTH6_QS[1], sample_rate_hz),
                Biquad2::allpass(cutoff_hz, BUTTERWORTH6_QS[2], sample_rate_hz),
            ],
        }
    }

    fn reset(&mut self) {
        for s in &mut self.sections {
            s.reset();
        }
    }

    #[inline]
    fn process(&mut self, mut x: f64) -> f64 {
        for s in &mut self.sections {
            x = s.process(x);
        }
        x
    }
}

#[derive(Debug, Clone, Copy)]
struct IsolatorChannel {
    low_lp: Lr12Filter,
    low_ap: Lr12Filter,
    mid_high_hp: Lr12Filter,
    mid_lp: Lr12Filter,
    high_hp: Lr12Filter,
}

impl IsolatorChannel {
    fn new(sample_rate_hz: f64) -> Self {
        Self {
            low_lp: Lr12Filter::lowpass(ISOLATOR_LOW_MID_HZ, sample_rate_hz),
            low_ap: Lr12Filter::allpass_match(ISOLATOR_MID_HIGH_HZ, sample_rate_hz),
            mid_high_hp: Lr12Filter::highpass(ISOLATOR_LOW_MID_HZ, sample_rate_hz),
            mid_lp: Lr12Filter::lowpass(ISOLATOR_MID_HIGH_HZ, sample_rate_hz),
            high_hp: Lr12Filter::highpass(ISOLATOR_MID_HIGH_HZ, sample_rate_hz),
        }
    }

    fn reset(&mut self) {
        self.low_lp.reset();
        self.low_ap.reset();
        self.mid_high_hp.reset();
        self.mid_lp.reset();
        self.high_hp.reset();
    }

    #[inline]
    fn process(&mut self, x: f64, g_low: f64, g_mid: f64, g_high: f64) -> f64 {
        let low = self.low_ap.process(self.low_lp.process(x));
        let mid_high = self.mid_high_hp.process(x);
        let mid = self.mid_lp.process(mid_high);
        let high = self.high_hp.process(mid_high);
        flush_denormal(low * g_low + mid * g_mid + high * g_high)
    }
}

#[derive(Debug, Clone)]
pub struct ThreeBandIsolatorEq {
    left: IsolatorChannel,
    right: IsolatorChannel,
    low_smoother: ParamSmoother,
    mid_smoother: ParamSmoother,
    high_smoother: ParamSmoother,
}

impl ThreeBandIsolatorEq {
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        Self {
            left: IsolatorChannel::new(sr),
            right: IsolatorChannel::new(sr),
            low_smoother: ParamSmoother::new(1.0, 5.0, sr),
            mid_smoother: ParamSmoother::new(1.0, 5.0, sr),
            high_smoother: ParamSmoother::new(1.0, 5.0, sr),
        }
    }

    pub fn set_params(&mut self, params: IsolatorEqParams) {
        let sanitize = |g: f32, kill: bool| -> f64 {
            if kill || !g.is_finite() {
                0.0
            } else {
                f64::from(g).clamp(0.0, MAX_ISOLATOR_GAIN_LINEAR)
            }
        };
        self.low_smoother
            .set_target(sanitize(params.low_gain, params.low_kill));
        self.mid_smoother
            .set_target(sanitize(params.mid_gain, params.mid_kill));
        self.high_smoother
            .set_target(sanitize(params.high_gain, params.high_kill));
    }

    pub fn snap_params(&mut self, params: IsolatorEqParams) {
        let sanitize = |g: f32, kill: bool| -> f64 {
            if kill || !g.is_finite() {
                0.0
            } else {
                f64::from(g).clamp(0.0, MAX_ISOLATOR_GAIN_LINEAR)
            }
        };
        self.low_smoother
            .reset(sanitize(params.low_gain, params.low_kill));
        self.mid_smoother
            .reset(sanitize(params.mid_gain, params.mid_kill));
        self.high_smoother
            .reset(sanitize(params.high_gain, params.high_kill));
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.low_smoother.reset(self.low_smoother.target());
        self.mid_smoother.reset(self.mid_smoother.target());
        self.high_smoother.reset(self.high_smoother.target());
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let sl = if in_l.is_finite() {
            flush_denormal(in_l)
        } else {
            0.0
        };
        let sr = if in_r.is_finite() {
            flush_denormal(in_r)
        } else {
            0.0
        };
        let g_low = self.low_smoother.next();
        let g_mid = self.mid_smoother.next();
        let g_high = self.high_smoother.next();
        (
            self.left.process(sl, g_low, g_mid, g_high),
            self.right.process(sr, g_low, g_mid, g_high),
        )
    }
}

#[derive(Debug, Clone)]
pub struct BipolarColorFilter {
    sample_rate_hz: f64,
    pos_smoother: ParamSmoother,
    resonance: f64,
    lp_l1: Biquad2,
    lp_l2: Biquad2,
    lp_r1: Biquad2,
    lp_r2: Biquad2,
    hp_l1: Biquad2,
    hp_l2: Biquad2,
    hp_r1: Biquad2,
    hp_r2: Biquad2,
    last_updated_pos: f64,
}

impl BipolarColorFilter {
    pub fn new(sample_rate_hz: f64) -> Self {
        let sr = if sample_rate_hz.is_finite() {
            sample_rate_hz.clamp(8_000.0, 384_000.0)
        } else {
            48_000.0
        };
        let lp = Biquad2::lowpass(20_000.0, FRAC_1_SQRT_2, sr);
        let hp = Biquad2::highpass(20.0, FRAC_1_SQRT_2, sr);
        Self {
            sample_rate_hz: sr,
            pos_smoother: ParamSmoother::new(0.0, 6.0, sr),
            resonance: 0.25,
            lp_l1: lp,
            lp_l2: lp,
            lp_r1: lp,
            lp_r2: lp,
            hp_l1: hp,
            hp_l2: hp,
            hp_r1: hp,
            hp_r2: hp,
            last_updated_pos: 0.0,
        }
    }

    pub fn set_position(&mut self, position: f32) {
        if position.is_finite() {
            self.pos_smoother
                .set_target(f64::from(position).clamp(-1.0, 1.0));
        }
    }

    pub fn snap_position(&mut self, position: f32) {
        let p = if position.is_finite() {
            f64::from(position).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        self.pos_smoother.reset(p);
        self.update_coefficients(p);
    }

    pub fn set_resonance(&mut self, resonance: f32) {
        if resonance.is_finite() {
            self.resonance = f64::from(resonance).clamp(0.0, 1.0);
        }
    }

    pub fn reset(&mut self) {
        self.lp_l1.reset();
        self.lp_l2.reset();
        self.lp_r1.reset();
        self.lp_r2.reset();
        self.hp_l1.reset();
        self.hp_l2.reset();
        self.hp_r1.reset();
        self.hp_r2.reset();
    }

    fn update_coefficients(&mut self, pos: f64) {
        let q = FRAC_1_SQRT_2 + 0.55 * self.resonance;
        if pos < -COLOR_FILTER_BYPASS_DEADBAND {
            let depth = (-pos).clamp(0.0, 1.0);
            let min_hz = 80.0_f64;
            let max_hz = (self.sample_rate_hz * 0.44).min(20_000.0);
            let fc = max_hz * (min_hz / max_hz).powf(depth);
            let lp = Biquad2::lowpass(fc, q, self.sample_rate_hz);
            self.lp_l1.set_coeffs_from(&lp);
            self.lp_l2.set_coeffs_from(&lp);
            self.lp_r1.set_coeffs_from(&lp);
            self.lp_r2.set_coeffs_from(&lp);
        } else if pos > COLOR_FILTER_BYPASS_DEADBAND {
            let depth = pos.clamp(0.0, 1.0);
            let min_hz = 20.0_f64;
            let max_hz = (self.sample_rate_hz * 0.35).min(12_000.0);
            let fc = min_hz * (max_hz / min_hz).powf(depth);
            let hp = Biquad2::highpass(fc, q, self.sample_rate_hz);
            self.hp_l1.set_coeffs_from(&hp);
            self.hp_l2.set_coeffs_from(&hp);
            self.hp_r1.set_coeffs_from(&hp);
            self.hp_r2.set_coeffs_from(&hp);
        }
        self.last_updated_pos = pos;
    }

    #[inline]
    pub fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let sl = if in_l.is_finite() {
            flush_denormal(in_l)
        } else {
            0.0
        };
        let sr = if in_r.is_finite() {
            flush_denormal(in_r)
        } else {
            0.0
        };

        let pos = self.pos_smoother.next();
        if pos.abs() <= COLOR_FILTER_BYPASS_DEADBAND {
            return (sl, sr);
        }

        if (pos - self.last_updated_pos).abs() > 1e-4 {
            self.update_coefficients(pos);
        }

        let blend = (pos.abs() / COLOR_FILTER_CROSSFADE_SPAN).clamp(0.0, 1.0);
        if pos < 0.0 {
            let fl = self.lp_l2.process(self.lp_l1.process(sl));
            let fr = self.lp_r2.process(self.lp_r1.process(sr));
            (
                flush_denormal(sl + (fl - sl) * blend),
                flush_denormal(sr + (fr - sr) * blend),
            )
        } else {
            let fl = self.hp_l2.process(self.hp_l1.process(sl));
            let fr = self.hp_r2.process(self.hp_r1.process(sr));
            (
                flush_denormal(sl + (fl - sl) * blend),
                flush_denormal(sr + (fr - sr) * blend),
            )
        }
    }
}
