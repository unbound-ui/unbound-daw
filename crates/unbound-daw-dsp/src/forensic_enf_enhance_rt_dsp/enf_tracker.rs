use core::f64::consts::{PI, TAU};

use super::notch_bank::BiquadF64;

#[derive(Debug, Clone)]
pub struct EnfQuadratureTracker {
    sample_rate_hz: f64,
    nominal_grid_hz: f64,
    phase_rad: f64,
    phase_inc_rad: f64,
    i_lpf1: BiquadF64,
    i_lpf2: BiquadF64,
    q_lpf1: BiquadF64,
    q_lpf2: BiquadF64,
    i_wide: BiquadF64,
    q_wide: BiquadF64,
    prev_theta: f64,
    has_prev_theta: bool,
    smoothed_delta_hz: f64,
    delta_smooth_coeff: f64,
    carrier_power: f64,
    band_power: f64,
    power_smooth_coeff: f64,
}

impl EnfQuadratureTracker {
    pub fn new(sample_rate_hz: f32, nominal_grid_hz: f32) -> Self {
        let mut tracker = Self {
            sample_rate_hz: sample_rate_hz as f64,
            nominal_grid_hz: nominal_grid_hz as f64,
            phase_rad: 0.0,
            phase_inc_rad: TAU * (nominal_grid_hz as f64) / (sample_rate_hz as f64),
            i_lpf1: BiquadF64::identity(),
            i_lpf2: BiquadF64::identity(),
            q_lpf1: BiquadF64::identity(),
            q_lpf2: BiquadF64::identity(),
            i_wide: BiquadF64::identity(),
            q_wide: BiquadF64::identity(),
            prev_theta: 0.0,
            has_prev_theta: false,
            smoothed_delta_hz: 0.0,
            delta_smooth_coeff: 0.999,
            carrier_power: 0.0,
            band_power: 0.0,
            power_smooth_coeff: 0.999,
        };
        tracker.configure(sample_rate_hz, nominal_grid_hz);
        tracker
    }

    pub fn configure(&mut self, sample_rate_hz: f32, nominal_grid_hz: f32) {
        let fs = sample_rate_hz as f64;
        let f0 = nominal_grid_hz as f64;
        let grid_changed =
            (self.nominal_grid_hz - f0).abs() > 1.0e-4 || (self.sample_rate_hz - fs).abs() > 1.0e-4;
        self.sample_rate_hz = fs;
        self.nominal_grid_hz = f0;
        self.phase_inc_rad = TAU * f0 / fs;
        let q_butter = core::f64::consts::FRAC_1_SQRT_2;
        self.i_lpf1.set_lowpass(fs, 4.0, q_butter);
        self.i_lpf2.set_lowpass(fs, 4.0, q_butter);
        self.q_lpf1.set_lowpass(fs, 4.0, q_butter);
        self.q_lpf2.set_lowpass(fs, 4.0, q_butter);
        self.i_wide.set_lowpass(fs, 15.0, q_butter);
        self.q_wide.set_lowpass(fs, 15.0, q_butter);
        self.delta_smooth_coeff = (-1.0 / (0.04 * fs)).exp();
        self.power_smooth_coeff = (-1.0 / (0.10 * fs)).exp();
        if grid_changed {
            self.reset();
        }
    }

    pub fn reset(&mut self) {
        self.phase_rad = 0.0;
        self.i_lpf1.reset();
        self.i_lpf2.reset();
        self.q_lpf1.reset();
        self.q_lpf2.reset();
        self.i_wide.reset();
        self.q_wide.reset();
        self.prev_theta = 0.0;
        self.has_prev_theta = false;
        self.smoothed_delta_hz = 0.0;
        self.carrier_power = 0.0;
        self.band_power = 0.0;
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let cos_lo = self.phase_rad.cos();
        let sin_lo = self.phase_rad.sin();

        let i_mix = 2.0 * input * cos_lo;
        let q_mix = -2.0 * input * sin_lo;

        let i_filt = self
            .i_lpf2
            .process_sample(self.i_lpf1.process_sample(i_mix));
        let q_filt = self
            .q_lpf2
            .process_sample(self.q_lpf1.process_sample(q_mix));

        let i_w = self.i_wide.process_sample(i_mix);
        let q_w = self.q_wide.process_sample(q_mix);

        let c_pow = i_filt * i_filt + q_filt * q_filt;
        let w_pow = i_w * i_w + q_w * q_w;
        self.carrier_power =
            self.power_smooth_coeff * self.carrier_power + (1.0 - self.power_smooth_coeff) * c_pow;
        self.band_power =
            self.power_smooth_coeff * self.band_power + (1.0 - self.power_smooth_coeff) * w_pow;

        let mag = c_pow.sqrt();
        if mag > 1.0e-5 {
            let theta = q_filt.atan2(i_filt);
            if self.has_prev_theta {
                let mut d_theta = theta - self.prev_theta;
                if d_theta > PI {
                    d_theta -= TAU;
                } else if d_theta < -PI {
                    d_theta += TAU;
                }
                let inst_delta_hz = (d_theta * self.sample_rate_hz / TAU).clamp(-2.0, 2.0);
                self.smoothed_delta_hz = self.delta_smooth_coeff * self.smoothed_delta_hz
                    + (1.0 - self.delta_smooth_coeff) * inst_delta_hz;
            } else {
                self.has_prev_theta = true;
            }
            self.prev_theta = theta;
        }

        let isolated_hum = i_filt * cos_lo - q_filt * sin_lo;

        self.phase_rad += self.phase_inc_rad;
        if self.phase_rad >= TAU {
            self.phase_rad -= TAU;
        }

        isolated_hum
    }

    pub fn estimated_enf_hz(&self) -> f32 {
        (self.nominal_grid_hz + self.smoothed_delta_hz) as f32
    }

    pub fn deviation_mhz(&self) -> f32 {
        (self.smoothed_delta_hz * 1000.0) as f32
    }

    pub fn carrier_snr_db(&self) -> f32 {
        let noise_pow = (self.band_power - self.carrier_power).max(1.0e-12);
        let sig_pow = self.carrier_power.max(1.0e-12);
        (10.0 * (sig_pow / noise_pow).log10()).clamp(-60.0, 80.0) as f32
    }
}
