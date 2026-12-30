use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};

use crate::{DeterministicRng, RenderSeed};

use super::plan_dto::{
    AnalogColorMode, AnalogColorSnapshot, clamp_finite_f64, db_to_linear_f64, sanitize_f64,
};

#[derive(Clone, Copy, Default)]
struct ButterworthLp2 {
    ic1eq: f64,
    ic2eq: f64,
}

impl ButterworthLp2 {
    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, g: f64) -> f64 {
        let k = 1.0 / FRAC_1_SQRT_2;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2eq;
        let v1 = a1 * self.ic1eq + a2 * v3;
        let v2 = self.ic2eq + a2 * self.ic1eq + a3 * v3;
        self.ic1eq = sanitize_f64(2.0 * v1 - self.ic1eq);
        self.ic2eq = sanitize_f64(2.0 * v2 - self.ic2eq);
        sanitize_f64(v2)
    }
}

#[derive(Clone, Copy, Default)]
struct OnePoleLp {
    state: f64,
}

impl OnePoleLp {
    fn reset(&mut self) {
        self.state = 0.0;
    }

    #[inline]
    fn process(&mut self, x: f64, alpha: f64) -> f64 {
        let y = sanitize_f64(self.state + alpha * (x - self.state));
        self.state = y;
        y
    }
}

pub fn compute_bbd_cutoff_hz(bbd_stages: u16, delay_ms: f64) -> f64 {
    let stages = f64::from(bbd_stages.clamp(512, 4096));
    let delay_s = (delay_ms * 0.001).clamp(0.0005, 4.0);
    (stages / (8.0 * delay_s)).clamp(1800.0, 9500.0)
}

pub(crate) struct AnalogColorProcessor {
    sample_rate: f64,
    mode: AnalogColorMode,
    drive_gain: f64,
    asym_bias: f64,
    asym_bias_tanh: f64,
    bbd_g: f64,
    bbd_noise_gain: f64,
    tape_wow_depth: f64,
    tape_flutter_depth: f64,
    tape_age_alpha: f64,
    tape_age_active: bool,
    wow_phase: f64,
    flutter_phase: f64,
    wow_inc: f64,
    flutter_inc: f64,
    drift_alpha: f64,
    drift_l: f64,
    drift_r: f64,
    rng: DeterministicRng,
    pre_lp_l: ButterworthLp2,
    pre_lp_r: ButterworthLp2,
    post_lp_l: ButterworthLp2,
    post_lp_r: ButterworthLp2,
    age_lp_l: OnePoleLp,
    age_lp_r: OnePoleLp,
    tube_lp_l: OnePoleLp,
    tube_lp_r: OnePoleLp,
    tube_lp_alpha: f64,
}

impl AnalogColorProcessor {
    pub(crate) fn new(sample_rate: f64, seed: RenderSeed) -> Self {
        let sr = sample_rate.max(1.0);
        let drift_alpha = (1.0 - (-TAU * 2.0 / sr).exp()).clamp(1e-5, 1.0);
        let tube_lp_alpha = (1.0 - (-TAU * 12_000.0 / sr).exp()).clamp(1e-4, 1.0);
        Self {
            sample_rate: sr,
            mode: AnalogColorMode::CleanDigital,
            drive_gain: 1.0,
            asym_bias: 0.0,
            asym_bias_tanh: 0.0,
            bbd_g: (PI * 9500.0 / sr).min(PI * 0.45).tan(),
            bbd_noise_gain: 0.0,
            tape_wow_depth: 0.0,
            tape_flutter_depth: 0.0,
            tape_age_alpha: 1.0,
            tape_age_active: false,
            wow_phase: 0.0,
            flutter_phase: 0.0,
            wow_inc: TAU * 0.85 / sr,
            flutter_inc: TAU * 7.3 / sr,
            drift_alpha,
            drift_l: 0.0,
            drift_r: 0.0,
            rng: DeterministicRng::derive(seed, 0xBBDF_0001),
            pre_lp_l: ButterworthLp2::default(),
            pre_lp_r: ButterworthLp2::default(),
            post_lp_l: ButterworthLp2::default(),
            post_lp_r: ButterworthLp2::default(),
            age_lp_l: OnePoleLp::default(),
            age_lp_r: OnePoleLp::default(),
            tube_lp_l: OnePoleLp::default(),
            tube_lp_r: OnePoleLp::default(),
            tube_lp_alpha,
        }
    }

    pub(crate) fn reset(&mut self, seed: RenderSeed) {
        self.wow_phase = 0.0;
        self.flutter_phase = 0.0;
        self.drift_l = 0.0;
        self.drift_r = 0.0;
        self.rng = DeterministicRng::derive(seed, 0xBBDF_0001);
        self.pre_lp_l.reset();
        self.pre_lp_r.reset();
        self.post_lp_l.reset();
        self.post_lp_r.reset();
        self.age_lp_l.reset();
        self.age_lp_r.reset();
        self.tube_lp_l.reset();
        self.tube_lp_r.reset();
    }

    pub(crate) fn configure(
        &mut self,
        spec: &AnalogColorSnapshot,
        plan_bbd_cutoff_hz: f32,
        primary_delay_ms: f64,
    ) {
        self.mode = spec.mode;
        let drive_db = clamp_finite_f64(f64::from(spec.drive_db), 0.0, 24.0, 0.0);
        self.drive_gain = db_to_linear_f64(drive_db);

        let bias = match spec.mode {
            AnalogColorMode::VintageBbd => 0.05 + 0.10 * (self.drive_gain - 1.0).clamp(0.0, 1.0),
            AnalogColorMode::TubeDrive => 0.08 + 0.14 * (self.drive_gain - 1.0).clamp(0.0, 1.0),
            AnalogColorMode::AnalogTape | AnalogColorMode::CleanDigital => 0.0,
        };
        self.asym_bias = bias;
        self.asym_bias_tanh = bias.tanh();

        let auto_bbd_fc = compute_bbd_cutoff_hz(spec.bbd_stages, primary_delay_ms);
        let bbd_fc = if plan_bbd_cutoff_hz.is_finite() && plan_bbd_cutoff_hz > 0.0 {
            f64::from(plan_bbd_cutoff_hz).clamp(1800.0, 9500.0)
        } else {
            auto_bbd_fc
        };
        let bbd_clamped = bbd_fc.min(self.sample_rate * 0.45);
        self.bbd_g = (PI * bbd_clamped / self.sample_rate).tan();

        let noise_db = clamp_finite_f64(f64::from(spec.noise_floor_db), -120.0, -30.0, -120.0);
        self.bbd_noise_gain = if noise_db > -119.5 {
            db_to_linear_f64(noise_db)
        } else {
            0.0
        };

        self.tape_wow_depth = clamp_finite_f64(f64::from(spec.tape_wow_depth), 0.0, 1.0, 0.0);
        self.tape_flutter_depth =
            clamp_finite_f64(f64::from(spec.tape_flutter_depth), 0.0, 1.0, 0.0);
        let age = clamp_finite_f64(f64::from(spec.tape_age_damping), 0.0, 1.0, 0.0);
        self.tape_age_active = age > 1e-4;
        if self.tape_age_active {
            let cutoff_hz = (18_000.0 * (2_000.0 / 18_000.0_f64).powf(age))
                .clamp(1200.0, self.sample_rate * 0.45);
            self.tape_age_alpha =
                (1.0 - (-TAU * cutoff_hz / self.sample_rate).exp()).clamp(1e-4, 1.0);
        } else {
            self.tape_age_alpha = 1.0;
        }
    }

    #[inline]
    pub(crate) fn next_tape_delay_offset_samples(&mut self) -> (f64, f64) {
        if !matches!(self.mode, AnalogColorMode::AnalogTape) {
            return (0.0, 0.0);
        }
        if self.tape_wow_depth <= 1e-6 && self.tape_flutter_depth <= 1e-6 {
            return (0.0, 0.0);
        }

        let wow_l = self.wow_phase.sin();
        let wow_r = self.wow_phase.cos();
        let flut_l = self.flutter_phase.sin();
        let flut_r = self.flutter_phase.cos();

        self.wow_phase += self.wow_inc;
        if self.wow_phase >= TAU {
            self.wow_phase -= TAU;
        }
        self.flutter_phase += self.flutter_inc;
        if self.flutter_phase >= TAU {
            self.flutter_phase -= TAU;
        }

        let white_l = self.rng.next_f64_bipolar();
        let white_r = self.rng.next_f64_bipolar();
        self.drift_l = sanitize_f64(self.drift_l + self.drift_alpha * (white_l - self.drift_l));
        self.drift_r = sanitize_f64(self.drift_r + self.drift_alpha * (white_r - self.drift_r));

        let drift_scale = (self.tape_wow_depth + self.tape_flutter_depth) * 0.0002;
        let offset_l_s = wow_l * self.tape_wow_depth * 0.0025
            + flut_l * self.tape_flutter_depth * 0.00045
            + self.drift_l * drift_scale;
        let offset_r_s = wow_r * self.tape_wow_depth * 0.0025
            + flut_r * self.tape_flutter_depth * 0.00045
            + self.drift_r * drift_scale;

        (
            sanitize_f64(offset_l_s * self.sample_rate),
            sanitize_f64(offset_r_s * self.sample_rate),
        )
    }

    #[inline]
    pub(crate) fn process_pre_write(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        match self.mode {
            AnalogColorMode::CleanDigital => (sanitize_f64(in_l), sanitize_f64(in_r)),
            AnalogColorMode::VintageBbd => {
                let fl = self.pre_lp_l.process(in_l, self.bbd_g);
                let fr = self.pre_lp_r.process(in_r, self.bbd_g);
                let g = self.drive_gain;
                let sl = (g * fl + self.asym_bias).tanh() - self.asym_bias_tanh;
                let sr = (g * fr + self.asym_bias).tanh() - self.asym_bias_tanh;
                (sanitize_f64(sl), sanitize_f64(sr))
            }
            AnalogColorMode::AnalogTape => {
                let g = self.drive_gain.max(1.0);
                let sl = (g * in_l).tanh() / g.tanh().max(0.5);
                let sr = (g * in_r).tanh() / g.tanh().max(0.5);
                let (al, ar) = if self.tape_age_active {
                    (
                        self.age_lp_l.process(sl, self.tape_age_alpha),
                        self.age_lp_r.process(sr, self.tape_age_alpha),
                    )
                } else {
                    (sl, sr)
                };
                (sanitize_f64(al), sanitize_f64(ar))
            }
            AnalogColorMode::TubeDrive => {
                let g = self.drive_gain * 1.25;
                let sl = (g * in_l + self.asym_bias).tanh() - self.asym_bias_tanh;
                let sr = (g * in_r + self.asym_bias).tanh() - self.asym_bias_tanh;
                let tl = self.tube_lp_l.process(sl, self.tube_lp_alpha);
                let tr = self.tube_lp_r.process(sr, self.tube_lp_alpha);
                (sanitize_f64(tl), sanitize_f64(tr))
            }
        }
    }

    #[inline]
    pub(crate) fn process_post_read(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        match self.mode {
            AnalogColorMode::VintageBbd => {
                let mut fl = self.post_lp_l.process(in_l, self.bbd_g);
                let mut fr = self.post_lp_r.process(in_r, self.bbd_g);
                if self.bbd_noise_gain > 0.0 {
                    fl += self.rng.next_f64_bipolar() * self.bbd_noise_gain;
                    fr += self.rng.next_f64_bipolar() * self.bbd_noise_gain;
                }
                (sanitize_f64(fl), sanitize_f64(fr))
            }
            AnalogColorMode::CleanDigital
            | AnalogColorMode::AnalogTape
            | AnalogColorMode::TubeDrive => (sanitize_f64(in_l), sanitize_f64(in_r)),
        }
    }
}
