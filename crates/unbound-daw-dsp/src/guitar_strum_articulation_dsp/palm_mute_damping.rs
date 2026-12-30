use core::f64::consts::PI;

use crate::smoother::{ParamSmoother, flush_denormal};

const PALM_MUTE_MIN_CUTOFF_HZ: f64 = 780.0;
const PALM_MUTE_MAX_CUTOFF_HZ: f64 = 18_500.0;
const BRIGHTNESS_SPLIT_HZ: f64 = 2_400.0;
const ATTENUATION_PROBE_HZ: f64 = 4_000.0;

#[derive(Debug, Clone)]
pub struct PalmMuteDampingProcessor {
    sample_rate: f32,
    depth_smoother: ParamSmoother,
    brightness_smoother: ParamSmoother,
    lp1_left: f64,
    lp2_left: f64,
    lp1_right: f64,
    lp2_right: f64,
    bright_lp_left: f64,
    bright_lp_right: f64,
    bright_lp_coeff: f64,
    env_fast: f64,
    env_slow: f64,
    env_attack_coeff: f64,
    env_release_fast_coeff: f64,
    env_release_slow_coeff: f64,
    last_attenuation_db: f32,
}

impl PalmMuteDampingProcessor {
    pub fn new(sample_rate: f32) -> Self {
        let safe_sr = sanitize_sample_rate(sample_rate);
        let mut proc = Self {
            sample_rate: safe_sr,
            depth_smoother: ParamSmoother::new(0.0, 10.0, f64::from(safe_sr)),
            brightness_smoother: ParamSmoother::new(0.5, 10.0, f64::from(safe_sr)),
            lp1_left: 0.0,
            lp2_left: 0.0,
            lp1_right: 0.0,
            lp2_right: 0.0,
            bright_lp_left: 0.0,
            bright_lp_right: 0.0,
            bright_lp_coeff: 0.25,
            env_fast: 0.0,
            env_slow: 0.0,
            env_attack_coeff: 0.1,
            env_release_fast_coeff: 0.01,
            env_release_slow_coeff: 0.001,
            last_attenuation_db: 0.0,
        };
        proc.update_rate_coefficients();
        proc
    }

    pub fn reset(&mut self) {
        let target_depth = self.depth_smoother.target();
        let target_bright = self.brightness_smoother.target();
        self.depth_smoother.reset(target_depth);
        self.brightness_smoother.reset(target_bright);
        self.lp1_left = 0.0;
        self.lp2_left = 0.0;
        self.lp1_right = 0.0;
        self.lp2_right = 0.0;
        self.bright_lp_left = 0.0;
        self.bright_lp_right = 0.0;
        self.env_fast = 0.0;
        self.env_slow = 0.0;
        self.last_attenuation_db =
            compute_4khz_attenuation_db(target_depth, f64::from(self.sample_rate));
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        let safe_sr = sanitize_sample_rate(sample_rate);
        let depth_target = self.depth_smoother.target();
        let bright_target = self.brightness_smoother.target();
        self.sample_rate = safe_sr;
        self.depth_smoother = ParamSmoother::new(depth_target, 10.0, f64::from(safe_sr));
        self.brightness_smoother = ParamSmoother::new(bright_target, 10.0, f64::from(safe_sr));
        self.update_rate_coefficients();
    }

    pub fn set_palm_mute_depth(&mut self, depth: f32) {
        let safe_depth = if depth.is_finite() {
            f64::from(depth.clamp(0.0, 1.0))
        } else {
            0.0
        };
        self.depth_smoother.set_target(safe_depth);
    }

    pub fn set_pick_angle_brightness(&mut self, brightness: f32) {
        let safe_bright = if brightness.is_finite() {
            f64::from(brightness.clamp(0.0, 1.0))
        } else {
            0.5
        };
        self.brightness_smoother.set_target(safe_bright);
    }

    pub const fn current_attenuation_db(&self) -> f32 {
        self.last_attenuation_db
    }

    #[inline]
    pub fn process_stereo_sample(&mut self, in_left: f64, in_right: f64) -> (f64, f64) {
        let depth = self.depth_smoother.next().clamp(0.0, 1.0);
        let brightness = self.brightness_smoother.next().clamp(0.0, 1.0);
        let sr = f64::from(self.sample_rate);

        let shelf_gain = (brightness - 0.5) * 0.7;
        self.bright_lp_left = flush_denormal(
            self.bright_lp_left + self.bright_lp_coeff * (in_left - self.bright_lp_left),
        );
        self.bright_lp_right = flush_denormal(
            self.bright_lp_right + self.bright_lp_coeff * (in_right - self.bright_lp_right),
        );
        let hi_l = in_left - self.bright_lp_left;
        let hi_r = in_right - self.bright_lp_right;
        let shaped_l = flush_denormal(in_left + hi_l * shelf_gain);
        let shaped_r = flush_denormal(in_right + hi_r * shelf_gain);

        let peak = shaped_l.abs().max(shaped_r.abs());
        if peak > self.env_fast {
            self.env_fast =
                flush_denormal(self.env_fast + self.env_attack_coeff * (peak - self.env_fast));
        } else {
            self.env_fast = flush_denormal(
                self.env_fast + self.env_release_fast_coeff * (peak - self.env_fast),
            );
        }
        if peak > self.env_slow {
            self.env_slow =
                flush_denormal(self.env_slow + self.env_attack_coeff * (peak - self.env_slow));
        } else {
            self.env_slow = flush_denormal(
                self.env_slow + self.env_release_slow_coeff * (peak - self.env_slow),
            );
        }

        let cutoff_hz = palm_mute_cutoff_hz(depth, sr);
        let lp_alpha = one_pole_alpha(cutoff_hz, sr);

        self.lp1_left = flush_denormal(self.lp1_left + lp_alpha * (shaped_l - self.lp1_left));
        self.lp2_left = flush_denormal(self.lp2_left + lp_alpha * (self.lp1_left - self.lp2_left));
        self.lp1_right = flush_denormal(self.lp1_right + lp_alpha * (shaped_r - self.lp1_right));
        self.lp2_right =
            flush_denormal(self.lp2_right + lp_alpha * (self.lp1_right - self.lp2_right));

        let sustain_ratio = if self.env_slow > 1e-6 {
            (self.env_fast / self.env_slow).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let env_damp = 1.0 - depth * 0.42 * (1.0 - sustain_ratio);

        let wet_l = self.lp2_left * env_damp;
        let wet_r = self.lp2_right * env_damp;

        let out_l = flush_denormal(shaped_l + (wet_l - shaped_l) * depth);
        let out_r = flush_denormal(shaped_r + (wet_r - shaped_r) * depth);

        self.last_attenuation_db = compute_4khz_attenuation_db(depth, sr);
        (out_l, out_r)
    }

    fn update_rate_coefficients(&mut self) {
        let sr = f64::from(self.sample_rate);
        self.bright_lp_coeff = one_pole_alpha(BRIGHTNESS_SPLIT_HZ, sr);
        self.env_attack_coeff = (1.0 - (-1.0 / (0.002 * sr).max(1.0)).exp()).clamp(1e-5, 1.0);
        self.env_release_fast_coeff = (1.0 - (-1.0 / (0.035 * sr).max(1.0)).exp()).clamp(1e-5, 1.0);
        self.env_release_slow_coeff = (1.0 - (-1.0 / (0.28 * sr).max(1.0)).exp()).clamp(1e-5, 1.0);
    }
}

fn palm_mute_cutoff_hz(depth: f64, sample_rate: f64) -> f64 {
    let max_hz = PALM_MUTE_MAX_CUTOFF_HZ.min(sample_rate * 0.45);
    let ratio = PALM_MUTE_MIN_CUTOFF_HZ / max_hz.max(PALM_MUTE_MIN_CUTOFF_HZ);
    (max_hz * ratio.powf(depth.clamp(0.0, 1.0))).clamp(PALM_MUTE_MIN_CUTOFF_HZ, max_hz)
}

fn one_pole_alpha(cutoff_hz: f64, sample_rate: f64) -> f64 {
    let clamped = cutoff_hz.clamp(20.0, sample_rate * 0.45);
    (1.0 - (-2.0 * PI * clamped / sample_rate).exp()).clamp(1e-5, 0.999)
}

fn compute_4khz_attenuation_db(depth: f64, sample_rate: f64) -> f32 {
    if depth <= 1e-6 {
        return 0.0;
    }
    let cutoff = palm_mute_cutoff_hz(depth, sample_rate);
    let a = one_pole_alpha(cutoff, sample_rate);
    let b = 1.0 - a;
    let omega = 2.0 * PI * ATTENUATION_PROBE_HZ / sample_rate;
    let denom_sq = 1.0 + b * b - 2.0 * b * omega.cos();
    let mag_sq_one = (a * a) / denom_sq.max(1e-12);
    let mag_two = mag_sq_one.clamp(1e-6, 1.0);
    let blended_mag = (1.0 - depth) + depth * mag_two;
    let db = -20.0 * blended_mag.max(1e-6).log10();
    db.max(0.0) as f32
}

fn sanitize_sample_rate(sample_rate: f32) -> f32 {
    if sample_rate.is_finite() && sample_rate >= 8_000.0 {
        sample_rate.min(384_000.0)
    } else {
        48_000.0
    }
}
