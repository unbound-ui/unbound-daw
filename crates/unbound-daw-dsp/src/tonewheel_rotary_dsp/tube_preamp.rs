use std::f64::consts::{LN_2, TAU};

use crate::smoother::{ParamSmoother, flush_denormal};

use super::db_to_linear;

#[inline]
fn log_cosh_stable(u: f64) -> f64 {
    let abs_u = u.abs();
    abs_u + (-2.0 * abs_u).exp().ln_1p() - LN_2
}

#[inline]
fn tube_f0(x: f64, bias: f64) -> f64 {
    (x + bias).tanh() - bias.tanh()
}

#[inline]
fn tube_f1(x: f64, bias: f64) -> f64 {
    log_cosh_stable(x + bias) - x * bias.tanh()
}

#[derive(Debug, Clone)]
pub struct TubePreampStage {
    drive_smoother: ParamSmoother,
    swell_smoother: ParamSmoother,
    swell_low_z1: f64,
    swell_low_coeff: f64,
    prev_x: f64,
    prev_f1: f64,
    dc_prev_in: f64,
    dc_prev_out: f64,
    dc_coeff: f64,
    sat_meter: f64,
    meter_release: f64,
}

impl TubePreampStage {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(8_000.0);
        let swell_low_coeff = (-TAU * 180.0 / sr).exp();
        let dc_coeff = (-TAU * 12.0 / sr).exp();
        let meter_release = (-1.0 / (0.090 * sr)).exp();
        Self {
            drive_smoother: ParamSmoother::new(db_to_linear(6.0), 10.0, sr),
            swell_smoother: ParamSmoother::new(1.0, 12.0, sr),
            swell_low_z1: 0.0,
            swell_low_coeff,
            prev_x: 0.0,
            prev_f1: tube_f1(0.0, 0.0),
            dc_prev_in: 0.0,
            dc_prev_out: 0.0,
            dc_coeff,
            sat_meter: 0.0,
            meter_release,
        }
    }

    pub fn reset(&mut self) {
        self.drive_smoother.reset(self.drive_smoother.target());
        self.swell_smoother.reset(self.swell_smoother.target());
        self.swell_low_z1 = 0.0;
        self.prev_x = 0.0;
        self.prev_f1 = tube_f1(0.0, 0.0);
        self.dc_prev_in = 0.0;
        self.dc_prev_out = 0.0;
        self.sat_meter = 0.0;
    }

    pub fn set_drive_db(&mut self, drive_db: f32) {
        let clamped = if drive_db.is_finite() {
            f64::from(drive_db).clamp(0.0, 24.0)
        } else {
            6.0
        };
        self.drive_smoother.set_target(db_to_linear(clamped));
    }

    pub fn set_swell_pedal(&mut self, swell: f32) {
        let clamped = if swell.is_finite() {
            f64::from(swell).clamp(0.0, 1.0)
        } else {
            1.0
        };
        self.swell_smoother.set_target(clamped);
    }

    pub fn saturation_ratio(&self) -> f32 {
        self.sat_meter.clamp(0.0, 1.0) as f32
    }

    #[inline]
    pub fn process_sample(&mut self, input: f64) -> f64 {
        let swell = self.swell_smoother.next();
        let low_band = flush_denormal(
            (1.0 - self.swell_low_coeff) * input + self.swell_low_coeff * self.swell_low_z1,
        );
        self.swell_low_z1 = low_band;
        let swell_gain = 0.08 + 0.92 * swell * swell;
        let loudness_comp = (1.0 - swell) * 0.18;
        let swelled = input * swell_gain + low_band * loudness_comp;

        let drive = self.drive_smoother.next();
        let drive_norm = ((drive - 1.0) / 15.0).clamp(0.0, 1.0);
        let bias = 0.18 * drive_norm;
        let x = (swelled * drive).clamp(-24.0, 24.0);
        let f1_x = tube_f1(x, bias);
        let dx = x - self.prev_x;
        let shaped = if dx.abs() > 1e-5 {
            (f1_x - self.prev_f1) / dx
        } else {
            tube_f0(0.5 * (x + self.prev_x), bias)
        };
        self.prev_x = x;
        self.prev_f1 = f1_x;

        let makeup = 1.0 / (1.0 + 0.38 * (drive - 1.0)).sqrt();
        let leveled = shaped * makeup;

        let dc_out = flush_denormal(leveled - self.dc_prev_in + self.dc_coeff * self.dc_prev_out);
        self.dc_prev_in = leveled;
        self.dc_prev_out = dc_out;

        let compression = if x.abs() > 1e-4 {
            (1.0 - (shaped.abs() / x.abs()).min(1.0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        self.sat_meter = if compression > self.sat_meter {
            compression
        } else {
            flush_denormal(self.sat_meter * self.meter_release)
        };

        dc_out
    }
}
