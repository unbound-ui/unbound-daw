use std::f64::consts::{PI, SQRT_2, TAU};

use crate::smoother::{ParamSmoother, flush_denormal};

use super::{DspOrganRotaryParams, DspRotaryCabinet, DspRotarySpeed, sanitize_f32_range};

const DELAY_LINE_LEN: usize = 512;
const DELAY_MASK: usize = DELAY_LINE_LEN - 1;
const SPEED_OF_SOUND_MPS: f64 = 343.0;
const HORN_RADIUS_M: f64 = 0.17;
const DRUM_RADIUS_M: f64 = 0.21;

#[derive(Debug, Clone, Copy)]
struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl Biquad {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_butterworth_lowpass(&mut self, cutoff_hz: f64, sample_rate: f64) {
        let fc = cutoff_hz.clamp(40.0, sample_rate * 0.42);
        let k = (PI * fc / sample_rate).tan();
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_2 * k + k2);
        self.b0 = k2 * norm;
        self.b1 = 2.0 * self.b0;
        self.b2 = self.b0;
        self.a1 = 2.0 * (k2 - 1.0) * norm;
        self.a2 = (1.0 - SQRT_2 * k + k2) * norm;
    }

    fn set_butterworth_highpass(&mut self, cutoff_hz: f64, sample_rate: f64) {
        let fc = cutoff_hz.clamp(40.0, sample_rate * 0.42);
        let k = (PI * fc / sample_rate).tan();
        let k2 = k * k;
        let norm = 1.0 / (1.0 + SQRT_2 * k + k2);
        self.b0 = norm;
        self.b1 = -2.0 * norm;
        self.b2 = norm;
        self.a1 = 2.0 * (k2 - 1.0) * norm;
        self.a2 = (1.0 - SQRT_2 * k + k2) * norm;
    }

    #[inline]
    fn process(&mut self, x: f64) -> f64 {
        let y = flush_denormal(self.b0 * x + self.z1);
        self.z1 = flush_denormal(self.b1 * x - self.a1 * y + self.z2);
        self.z2 = flush_denormal(self.b2 * x - self.a2 * y);
        y
    }
}

#[derive(Debug, Clone)]
struct DelayLine512 {
    buf: [f64; DELAY_LINE_LEN],
    write_pos: usize,
}

impl DelayLine512 {
    const fn new() -> Self {
        Self {
            buf: [0.0; DELAY_LINE_LEN],
            write_pos: 0,
        }
    }

    fn reset(&mut self) {
        self.buf = [0.0; DELAY_LINE_LEN];
        self.write_pos = 0;
    }

    #[inline]
    fn push(&mut self, sample: f64) {
        self.buf[self.write_pos] = flush_denormal(sample);
        self.write_pos = (self.write_pos + 1) & DELAY_MASK;
    }

    #[inline]
    fn read_hermite(&self, delay_samples: f64) -> f64 {
        let clamped = delay_samples.clamp(2.0, (DELAY_LINE_LEN - 4) as f64);
        let int_delay = clamped.floor() as usize;
        let frac = clamped - (int_delay as f64);

        let base = (self.write_pos + DELAY_LINE_LEN - int_delay - 1) & DELAY_MASK;
        let xm1 = self.buf[(base + 1) & DELAY_MASK];
        let x0 = self.buf[base];
        let x1 = self.buf[(base + DELAY_LINE_LEN - 1) & DELAY_MASK];
        let x2 = self.buf[(base + DELAY_LINE_LEN - 2) & DELAY_MASK];

        let c0 = x0;
        let c1 = 0.5 * (x1 - xm1);
        let c2 = xm1 - 2.5 * x0 + 2.0 * x1 - 0.5 * x2;
        let c3 = 0.5 * (x2 - xm1) + 1.5 * (x0 - x1);
        flush_denormal(((c3 * frac + c2) * frac + c1) * frac + c0)
    }
}

#[derive(Debug, Clone)]
pub struct RotaryLeslieCabinet {
    sample_rate: f64,
    cabinet: DspRotaryCabinet,
    speed: DspRotarySpeed,
    horn_slow_rpm: f64,
    horn_fast_rpm: f64,
    drum_slow_rpm: f64,
    drum_fast_rpm: f64,
    horn_accel_sec: f64,
    horn_decel_sec: f64,
    drum_accel_sec: f64,
    drum_decel_sec: f64,
    crossover_hz: f64,
    mic_angle_rad: f64,
    mic_distance_m: f64,
    room_reflection: f64,
    wet_smoother: ParamSmoother,
    horn_rpm: f64,
    drum_rpm: f64,
    horn_angle_rad: f64,
    drum_angle_rad: f64,
    lp_stage1: Biquad,
    lp_stage2: Biquad,
    hp_stage1: Biquad,
    hp_stage2: Biquad,
    horn_delay: DelayLine512,
    drum_delay: DelayLine512,
    horn_occ_l: f64,
    horn_occ_r: f64,
    drum_occ_l: f64,
    drum_occ_r: f64,
    cab_tone_l: f64,
    cab_tone_r: f64,
}

impl RotaryLeslieCabinet {
    pub fn new(sample_rate: f64) -> Self {
        let sr = sample_rate.max(8_000.0);
        let defaults = DspOrganRotaryParams::default();
        let mut cab = Self {
            sample_rate: sr,
            cabinet: defaults.cabinet,
            speed: defaults.rotary_speed,
            horn_slow_rpm: f64::from(defaults.horn_slow_rpm),
            horn_fast_rpm: f64::from(defaults.horn_fast_rpm),
            drum_slow_rpm: f64::from(defaults.drum_slow_rpm),
            drum_fast_rpm: f64::from(defaults.drum_fast_rpm),
            horn_accel_sec: f64::from(defaults.horn_accel_sec),
            horn_decel_sec: f64::from(defaults.horn_decel_sec),
            drum_accel_sec: f64::from(defaults.drum_accel_sec),
            drum_decel_sec: f64::from(defaults.drum_decel_sec),
            crossover_hz: f64::from(defaults.crossover_hz),
            mic_angle_rad: f64::from(defaults.mic_angle_deg).to_radians(),
            mic_distance_m: f64::from(defaults.mic_distance_m),
            room_reflection: f64::from(defaults.room_reflection),
            wet_smoother: ParamSmoother::new(f64::from(defaults.wet_mix), 10.0, sr),
            horn_rpm: f64::from(defaults.horn_slow_rpm),
            drum_rpm: f64::from(defaults.drum_slow_rpm),
            horn_angle_rad: 0.0,
            drum_angle_rad: 1.2,
            lp_stage1: Biquad::identity(),
            lp_stage2: Biquad::identity(),
            hp_stage1: Biquad::identity(),
            hp_stage2: Biquad::identity(),
            horn_delay: DelayLine512::new(),
            drum_delay: DelayLine512::new(),
            horn_occ_l: 0.0,
            horn_occ_r: 0.0,
            drum_occ_l: 0.0,
            drum_occ_r: 0.0,
            cab_tone_l: 0.0,
            cab_tone_r: 0.0,
        };
        cab.update_crossover_coeffs();
        cab
    }

    fn update_crossover_coeffs(&mut self) {
        self.lp_stage1
            .set_butterworth_lowpass(self.crossover_hz, self.sample_rate);
        self.lp_stage2
            .set_butterworth_lowpass(self.crossover_hz, self.sample_rate);
        self.hp_stage1
            .set_butterworth_highpass(self.crossover_hz, self.sample_rate);
        self.hp_stage2
            .set_butterworth_highpass(self.crossover_hz, self.sample_rate);
    }

    fn target_horn_rpm(&self) -> f64 {
        match self.speed {
            DspRotarySpeed::BrakeStop => 0.0,
            DspRotarySpeed::ChoraleSlow => self.horn_slow_rpm,
            DspRotarySpeed::TremoloFast => self.horn_fast_rpm,
        }
    }

    fn target_drum_rpm(&self) -> f64 {
        match self.speed {
            DspRotarySpeed::BrakeStop => 0.0,
            DspRotarySpeed::ChoraleSlow => self.drum_slow_rpm,
            DspRotarySpeed::TremoloFast => self.drum_fast_rpm,
        }
    }

    pub fn reset(&mut self) {
        self.horn_rpm = self.target_horn_rpm();
        self.drum_rpm = self.target_drum_rpm();
        self.horn_angle_rad = 0.0;
        self.drum_angle_rad = 1.2;
        self.lp_stage1.reset();
        self.lp_stage2.reset();
        self.hp_stage1.reset();
        self.hp_stage2.reset();
        self.horn_delay.reset();
        self.drum_delay.reset();
        self.horn_occ_l = 0.0;
        self.horn_occ_r = 0.0;
        self.drum_occ_l = 0.0;
        self.drum_occ_r = 0.0;
        self.cab_tone_l = 0.0;
        self.cab_tone_r = 0.0;
        self.wet_smoother.reset(self.wet_smoother.target());
    }

    pub fn set_speed(&mut self, speed: DspRotarySpeed) {
        self.speed = speed;
    }

    pub fn update_params(&mut self, params: &DspOrganRotaryParams) {
        self.cabinet = params.cabinet;
        self.speed = params.rotary_speed;
        self.horn_slow_rpm = f64::from(sanitize_f32_range(params.horn_slow_rpm, 20.0, 80.0, 40.0));
        self.horn_fast_rpm = f64::from(sanitize_f32_range(
            params.horn_fast_rpm,
            280.0,
            480.0,
            408.0,
        ));
        self.drum_slow_rpm = f64::from(sanitize_f32_range(params.drum_slow_rpm, 20.0, 70.0, 36.0));
        self.drum_fast_rpm = f64::from(sanitize_f32_range(
            params.drum_fast_rpm,
            240.0,
            420.0,
            342.0,
        ));
        self.horn_accel_sec = f64::from(sanitize_f32_range(params.horn_accel_sec, 0.08, 8.0, 1.1));
        self.horn_decel_sec = f64::from(sanitize_f32_range(params.horn_decel_sec, 0.08, 10.0, 1.4));
        self.drum_accel_sec = f64::from(sanitize_f32_range(params.drum_accel_sec, 0.15, 12.0, 3.8));
        self.drum_decel_sec = f64::from(sanitize_f32_range(params.drum_decel_sec, 0.15, 15.0, 4.5));
        let new_xover = f64::from(sanitize_f32_range(
            params.crossover_hz,
            500.0,
            1200.0,
            800.0,
        ));
        if (new_xover - self.crossover_hz).abs() > 1e-3 {
            self.crossover_hz = new_xover;
            self.update_crossover_coeffs();
        }
        self.mic_angle_rad =
            f64::from(sanitize_f32_range(params.mic_angle_deg, 30.0, 180.0, 120.0)).to_radians();
        self.mic_distance_m = f64::from(sanitize_f32_range(params.mic_distance_m, 0.15, 2.5, 0.45));
        self.room_reflection =
            f64::from(sanitize_f32_range(params.room_reflection, 0.0, 1.0, 0.22));
        self.wet_smoother
            .set_target(f64::from(sanitize_f32_range(params.wet_mix, 0.0, 1.0, 1.0)));
    }

    pub const fn horn_angle_rad(&self) -> f32 {
        self.horn_angle_rad as f32
    }

    pub const fn drum_angle_rad(&self) -> f32 {
        self.drum_angle_rad as f32
    }

    pub const fn horn_rpm(&self) -> f32 {
        self.horn_rpm as f32
    }

    pub const fn drum_rpm(&self) -> f32 {
        self.drum_rpm as f32
    }

    #[inline]
    pub fn process_sample(&mut self, mono_in: f64, dry_l: f64, dry_r: f64) -> (f64, f64) {
        let horn_target = self.target_horn_rpm();
        let horn_tau = if horn_target >= self.horn_rpm {
            self.horn_accel_sec
        } else {
            self.horn_decel_sec
        };
        let horn_alpha = 1.0 - (-1.0 / (horn_tau * self.sample_rate)).exp();
        self.horn_rpm = flush_denormal(self.horn_rpm + (horn_target - self.horn_rpm) * horn_alpha);
        self.horn_angle_rad =
            (self.horn_angle_rad + (self.horn_rpm / 60.0) * TAU / self.sample_rate).rem_euclid(TAU);

        let drum_target = self.target_drum_rpm();
        let drum_tau = if drum_target >= self.drum_rpm {
            self.drum_accel_sec
        } else {
            self.drum_decel_sec
        };
        let drum_alpha = 1.0 - (-1.0 / (drum_tau * self.sample_rate)).exp();
        self.drum_rpm = flush_denormal(self.drum_rpm + (drum_target - self.drum_rpm) * drum_alpha);
        self.drum_angle_rad =
            (self.drum_angle_rad + (self.drum_rpm / 60.0) * TAU / self.sample_rate).rem_euclid(TAU);

        let low_band = self.lp_stage2.process(self.lp_stage1.process(mono_in));
        let high_band = self.hp_stage2.process(self.hp_stage1.process(mono_in));

        self.horn_delay.push(high_band);
        self.drum_delay.push(low_band);

        let wet = self.wet_smoother.next();
        if self.cabinet == DspRotaryCabinet::DirectLineBypass {
            return (dry_l, dry_r);
        }

        let half_mic = self.mic_angle_rad * 0.5;
        let samples_per_meter = self.sample_rate / SPEED_OF_SOUND_MPS;
        let base_delay = (32.0 + self.mic_distance_m * 0.25 * samples_per_meter).clamp(24.0, 260.0);

        let h_cos_l = (self.horn_angle_rad + half_mic).cos();
        let h_cos_r = (self.horn_angle_rad - half_mic).cos();
        let d_cos_l = (self.drum_angle_rad + half_mic).cos();
        let d_cos_r = (self.drum_angle_rad - half_mic).cos();

        let h_delay_l = base_delay - HORN_RADIUS_M * h_cos_l * samples_per_meter;
        let h_delay_r = base_delay - HORN_RADIUS_M * h_cos_r * samples_per_meter;
        let d_delay_l = base_delay - DRUM_RADIUS_M * d_cos_l * samples_per_meter;
        let d_delay_r = base_delay - DRUM_RADIUS_M * d_cos_r * samples_per_meter;

        let h_raw_l = self.horn_delay.read_hermite(h_delay_l);
        let h_raw_r = self.horn_delay.read_hermite(h_delay_r);
        let d_raw_l = self.drum_delay.read_hermite(d_delay_l);
        let d_raw_r = self.drum_delay.read_hermite(d_delay_r);

        let h_occ_coeff_l = 0.22 + 0.55 * (0.5 * (1.0 + h_cos_l));
        let h_occ_coeff_r = 0.22 + 0.55 * (0.5 * (1.0 + h_cos_r));
        self.horn_occ_l =
            flush_denormal(self.horn_occ_l + h_occ_coeff_l * (h_raw_l - self.horn_occ_l));
        self.horn_occ_r =
            flush_denormal(self.horn_occ_r + h_occ_coeff_r * (h_raw_r - self.horn_occ_r));

        let d_occ_coeff_l = 0.35 + 0.45 * (0.5 * (1.0 + d_cos_l));
        let d_occ_coeff_r = 0.35 + 0.45 * (0.5 * (1.0 + d_cos_r));
        self.drum_occ_l =
            flush_denormal(self.drum_occ_l + d_occ_coeff_l * (d_raw_l - self.drum_occ_l));
        self.drum_occ_r =
            flush_denormal(self.drum_occ_r + d_occ_coeff_r * (d_raw_r - self.drum_occ_r));

        let h_gain_l = 0.58 + 0.42 * h_cos_l;
        let h_gain_r = 0.58 + 0.42 * h_cos_r;
        let d_gain_l = 0.72 + 0.28 * d_cos_l;
        let d_gain_r = 0.72 + 0.28 * d_cos_r;

        let refl_l = self.horn_delay.read_hermite(base_delay + 173.0) * 0.6
            + self.drum_delay.read_hermite(base_delay + 211.0) * 0.4;
        let refl_r = self.horn_delay.read_hermite(base_delay + 197.0) * 0.6
            + self.drum_delay.read_hermite(base_delay + 239.0) * 0.4;

        let mut wet_l = self.horn_occ_l * h_gain_l
            + self.drum_occ_l * d_gain_l
            + refl_r * self.room_reflection * 0.28;
        let mut wet_r = self.horn_occ_r * h_gain_r
            + self.drum_occ_r * d_gain_r
            + refl_l * self.room_reflection * 0.28;

        let cab_alpha = match self.cabinet {
            DspRotaryCabinet::Classic122Wood => 0.48,
            DspRotaryCabinet::Studio147Bright => 0.78,
            DspRotaryCabinet::DirectLineBypass => 1.0,
        };
        self.cab_tone_l = flush_denormal(self.cab_tone_l + cab_alpha * (wet_l - self.cab_tone_l));
        self.cab_tone_r = flush_denormal(self.cab_tone_r + cab_alpha * (wet_r - self.cab_tone_r));
        wet_l = self.cab_tone_l;
        wet_r = self.cab_tone_r;

        let out_l = flush_denormal(dry_l * (1.0 - wet) + wet_l * wet);
        let out_r = flush_denormal(dry_r * (1.0 - wet) + wet_r * wet);
        (out_l, out_r)
    }
}
