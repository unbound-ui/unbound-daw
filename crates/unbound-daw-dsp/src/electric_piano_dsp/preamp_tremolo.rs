use std::f64::consts::{FRAC_1_SQRT_2, TAU};

use crate::smoother::flush_denormal;

use super::{DspTremoloMode, ElectricPianoRtParams};

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const DEFAULT_SAMPLE_RATE_HZ: f64 = 48_000.0;
const ADAA_EPS: f64 = 1.0e-5;
const ADAA_INPUT_CLAMP: f64 = 16.0;
const BASS_SHELF_HZ: f64 = 120.0;
const TREBLE_SHELF_HZ: f64 = 3_200.0;
const HARMONIC_XOVER_HZ: f64 = 800.0;
const OUTPUT_CLAMP: f64 = 4.0;

fn sanitize_sample_rate(sample_rate_hz: f64) -> f64 {
    if sample_rate_hz.is_finite() && sample_rate_hz > 0.0 {
        sample_rate_hz.clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ)
    } else {
        DEFAULT_SAMPLE_RATE_HZ
    }
}

fn sanitize_out(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value).clamp(-OUTPUT_CLAMP, OUTPUT_CLAMP)
    } else {
        0.0
    }
}

fn finite_or_zero(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

fn log_cosh_stable(x: f64) -> f64 {
    let ax = x.abs();
    ax + (0.5 * (1.0 + (-2.0 * ax).exp())).ln()
}

fn adaa_tanh(x: f64, x_prev: f64, f1_prev: f64) -> (f64, f64) {
    let f1_x = log_cosh_stable(x);
    let dx = x - x_prev;
    let y = if dx.abs() > ADAA_EPS {
        (f1_x - f1_prev) / dx
    } else {
        (0.5 * (x + x_prev)).tanh()
    };
    (finite_or_zero(y), f1_x)
}

struct StereoBiquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1_l: f64,
    z2_l: f64,
    z1_r: f64,
    z2_r: f64,
}

impl StereoBiquad {
    fn unity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1_l: 0.0,
            z2_l: 0.0,
            z1_r: 0.0,
            z2_r: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1_l = 0.0;
        self.z2_l = 0.0;
        self.z1_r = 0.0;
        self.z2_r = 0.0;
    }

    fn set_low_shelf(&mut self, sample_rate_hz: f64, freq_hz: f64, gain_db: f64) {
        let fc = freq_hz.clamp(20.0, 0.45 * sample_rate_hz);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = 2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = -2.0 * ((a - 1.0) + (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        if a0.is_finite() && a0.abs() > 1.0e-12 {
            let inv_a0 = 1.0 / a0;
            self.b0 = b0 * inv_a0;
            self.b1 = b1 * inv_a0;
            self.b2 = b2 * inv_a0;
            self.a1 = a1 * inv_a0;
            self.a2 = a2 * inv_a0;
        }
    }

    fn set_high_shelf(&mut self, sample_rate_hz: f64, freq_hz: f64, gain_db: f64) {
        let fc = freq_hz.clamp(20.0, 0.45 * sample_rate_hz);
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = TAU * fc / sample_rate_hz;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 / (2.0 * FRAC_1_SQRT_2);
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;

        let b0 = a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha);
        let b1 = -2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0);
        let b2 = a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha);
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        let a1 = 2.0 * ((a - 1.0) - (a + 1.0) * cos_w0);
        let a2 = (a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha;

        if a0.is_finite() && a0.abs() > 1.0e-12 {
            let inv_a0 = 1.0 / a0;
            self.b0 = b0 * inv_a0;
            self.b1 = b1 * inv_a0;
            self.b2 = b2 * inv_a0;
            self.a1 = a1 * inv_a0;
            self.a2 = a2 * inv_a0;
        }
    }

    fn process_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
        let out_l = finite_or_zero(self.b0 * in_l + self.z1_l);
        self.z1_l = finite_or_zero(self.b1 * in_l - self.a1 * out_l + self.z2_l);
        self.z2_l = finite_or_zero(self.b2 * in_l - self.a2 * out_l);

        let out_r = finite_or_zero(self.b0 * in_r + self.z1_r);
        self.z1_r = finite_or_zero(self.b1 * in_r - self.a1 * out_r + self.z2_r);
        self.z2_r = finite_or_zero(self.b2 * in_r - self.a2 * out_r);

        (out_l, out_r)
    }
}

pub(crate) struct PreampTremoloStage {
    sample_rate_hz: f64,
    adaa_x_prev_l: f64,
    adaa_x_prev_r: f64,
    adaa_f1_prev_l: f64,
    adaa_f1_prev_r: f64,
    bass_eq: StereoBiquad,
    treble_eq: StereoBiquad,
    last_bass_db_bits: u64,
    last_treble_db_bits: u64,
    tremolo_phase: f64,
    harm_xover_coeff: f64,
    harm_lp_l: f64,
    harm_lp_r: f64,
}

impl PreampTremoloStage {
    pub(crate) fn new(sample_rate_hz: f64) -> Self {
        let sr = sanitize_sample_rate(sample_rate_hz);
        let mut bass_eq = StereoBiquad::unity();
        bass_eq.set_low_shelf(sr, BASS_SHELF_HZ, 0.0);
        let mut treble_eq = StereoBiquad::unity();
        treble_eq.set_high_shelf(sr, TREBLE_SHELF_HZ, 0.0);
        let harm_xover_coeff = (-TAU * HARMONIC_XOVER_HZ / sr).exp().clamp(0.0, 0.9999);

        Self {
            sample_rate_hz: sr,
            adaa_x_prev_l: 0.0,
            adaa_x_prev_r: 0.0,
            adaa_f1_prev_l: 0.0,
            adaa_f1_prev_r: 0.0,
            bass_eq,
            treble_eq,
            last_bass_db_bits: 0.0_f64.to_bits(),
            last_treble_db_bits: 0.0_f64.to_bits(),
            tremolo_phase: 0.0,
            harm_xover_coeff,
            harm_lp_l: 0.0,
            harm_lp_r: 0.0,
        }
    }

    pub(crate) fn reset(&mut self) {
        self.adaa_x_prev_l = 0.0;
        self.adaa_x_prev_r = 0.0;
        self.adaa_f1_prev_l = 0.0;
        self.adaa_f1_prev_r = 0.0;
        self.bass_eq.reset();
        self.treble_eq.reset();
        self.tremolo_phase = 0.0;
        self.harm_lp_l = 0.0;
        self.harm_lp_r = 0.0;
    }

    pub(crate) fn tremolo_phase_rad(&self) -> f32 {
        let v = self.tremolo_phase.rem_euclid(TAU) as f32;
        if v.is_finite() && !v.is_subnormal() {
            v
        } else {
            0.0
        }
    }

    fn update_eq_if_needed(&mut self, bass_db: f64, treble_db: f64) {
        let bass_bits = bass_db.to_bits();
        if bass_bits != self.last_bass_db_bits {
            self.bass_eq
                .set_low_shelf(self.sample_rate_hz, BASS_SHELF_HZ, bass_db);
            self.last_bass_db_bits = bass_bits;
        }

        let treble_bits = treble_db.to_bits();
        if treble_bits != self.last_treble_db_bits {
            self.treble_eq
                .set_high_shelf(self.sample_rate_hz, TREBLE_SHELF_HZ, treble_db);
            self.last_treble_db_bits = treble_bits;
        }
    }

    pub(crate) fn process_sample(
        &mut self,
        in_l: f64,
        in_r: f64,
        params: &ElectricPianoRtParams,
    ) -> (f64, f64) {
        let drive_db = finite_or_zero(f64::from(params.drive_db)).clamp(0.0, 24.0);
        let drive_gain = 10.0_f64.powf(drive_db / 20.0);
        let makeup = 1.0 / (1.0 + 0.15 * (drive_gain - 1.0));

        let x_l = (finite_or_zero(in_l) * drive_gain).clamp(-ADAA_INPUT_CLAMP, ADAA_INPUT_CLAMP);
        let x_r = (finite_or_zero(in_r) * drive_gain).clamp(-ADAA_INPUT_CLAMP, ADAA_INPUT_CLAMP);

        let (sat_l, f1_l) = adaa_tanh(x_l, self.adaa_x_prev_l, self.adaa_f1_prev_l);
        let (sat_r, f1_r) = adaa_tanh(x_r, self.adaa_x_prev_r, self.adaa_f1_prev_r);
        self.adaa_x_prev_l = x_l;
        self.adaa_x_prev_r = x_r;
        self.adaa_f1_prev_l = f1_l;
        self.adaa_f1_prev_r = f1_r;

        let driven_l = sat_l * makeup;
        let driven_r = sat_r * makeup;

        let bass_db = finite_or_zero(f64::from(params.bass_db)).clamp(-12.0, 12.0);
        let treble_db = finite_or_zero(f64::from(params.treble_db)).clamp(-12.0, 12.0);
        self.update_eq_if_needed(bass_db, treble_db);

        let (bass_l, bass_r) = self.bass_eq.process_sample(driven_l, driven_r);
        let (eq_l, eq_r) = self.treble_eq.process_sample(bass_l, bass_r);

        let rate_hz = finite_or_zero(f64::from(params.tremolo_rate_hz)).clamp(0.5, 14.0);
        let depth = finite_or_zero(f64::from(params.tremolo_depth)).clamp(0.0, 1.0);
        let lfo = self.tremolo_phase.sin();
        self.tremolo_phase =
            (self.tremolo_phase + TAU * rate_hz / self.sample_rate_hz).rem_euclid(TAU);

        let (trem_l, trem_r) = match params.tremolo_mode {
            DspTremoloMode::Off => (eq_l, eq_r),
            DspTremoloMode::MonoBiasTremolo => {
                let gain = 1.0 - depth * 0.5 * (1.0 - lfo);
                (eq_l * gain, eq_r * gain)
            }
            DspTremoloMode::StereoAutoPan => {
                let gain_l = 1.0 - depth * 0.5 * (1.0 - lfo);
                let gain_r = 1.0 - depth * 0.5 * (1.0 + lfo);
                (eq_l * gain_l, eq_r * gain_r)
            }
            DspTremoloMode::HarmonicTremolo => {
                let c = self.harm_xover_coeff;
                let low_l = finite_or_zero((1.0 - c) * eq_l + c * self.harm_lp_l);
                let low_r = finite_or_zero((1.0 - c) * eq_r + c * self.harm_lp_r);
                self.harm_lp_l = low_l;
                self.harm_lp_r = low_r;
                let high_l = eq_l - low_l;
                let high_r = eq_r - low_r;
                let gain_pos = 1.0 - depth * 0.5 * (1.0 - lfo);
                let gain_neg = 1.0 - depth * 0.5 * (1.0 + lfo);
                (
                    low_l * gain_pos + high_l * gain_neg,
                    low_r * gain_neg + high_r * gain_pos,
                )
            }
        };

        let width = finite_or_zero(f64::from(params.stereo_width)).clamp(0.0, 1.0);
        let mid = 0.5 * (trem_l + trem_r);
        let side = 0.5 * (trem_l - trem_r) * width;
        let trim_db = finite_or_zero(f64::from(params.output_trim_db)).clamp(-24.0, 12.0);
        let trim_gain = 10.0_f64.powf(trim_db / 20.0);

        (
            sanitize_out((mid + side) * trim_gain),
            sanitize_out((mid - side) * trim_gain),
        )
    }
}
