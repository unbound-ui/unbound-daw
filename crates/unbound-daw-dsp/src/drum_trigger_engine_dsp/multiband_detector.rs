use crate::smoother::flush_denormal;
use std::f64::consts::PI;

pub const BAND_COUNT: usize = 3;
pub const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
pub const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
pub const DB_FLOOR: f64 = -120.0;
pub const LINEAR_FLOOR: f64 = 1e-6;

#[inline]
pub fn sanitize_f32(value: f32) -> f64 {
    let v = f64::from(value);
    if v.is_finite() {
        flush_denormal(v)
    } else {
        0.0
    }
}

#[inline]
pub fn sanitize_f64(value: f64) -> f64 {
    if value.is_finite() {
        flush_denormal(value)
    } else {
        0.0
    }
}

#[inline]
pub fn linear_to_db(linear: f64) -> f64 {
    let safe = sanitize_f64(linear).abs();
    if safe <= LINEAR_FLOOR {
        DB_FLOOR
    } else {
        (20.0 * safe.log10()).max(DB_FLOOR)
    }
}

#[inline]
pub fn db_to_linear(db: f64) -> f64 {
    let safe = sanitize_f64(db).clamp(DB_FLOOR, 36.0);
    10.0_f64.powf(safe / 20.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MultibandDetectorConfig {
    pub low_crossover_hz: f64,
    pub high_crossover_hz: f64,
    pub fast_attack_ms: f64,
    pub fast_release_ms: f64,
    pub slow_attack_ms: f64,
    pub slow_release_ms: f64,
    pub band_weights: [f64; BAND_COUNT],
    pub hfc_weight: f64,
    pub retrigger_holdoff_ms: f64,
    pub retrigger_mask_slope_db_per_ms: f64,
    pub salience_threshold: f64,
}

impl Default for MultibandDetectorConfig {
    fn default() -> Self {
        Self {
            low_crossover_hz: 200.0,
            high_crossover_hz: 2_500.0,
            fast_attack_ms: 0.5,
            fast_release_ms: 8.0,
            slow_attack_ms: 25.0,
            slow_release_ms: 60.0,
            band_weights: [1.0, 1.0, 0.85],
            hfc_weight: 0.45,
            retrigger_holdoff_ms: 15.0,
            retrigger_mask_slope_db_per_ms: 0.65,
            salience_threshold: 0.04,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ZdfSvfSection {
    g: f64,
    k: f64,
    a1: f64,
    a2: f64,
    a3: f64,
    ic1eq: f64,
    ic2eq: f64,
}

impl ZdfSvfSection {
    fn new(cutoff_hz: f64, q: f64, sample_rate_hz: f64) -> Self {
        let mut section = Self {
            g: 0.0,
            k: 0.0,
            a1: 0.0,
            a2: 0.0,
            a3: 0.0,
            ic1eq: 0.0,
            ic2eq: 0.0,
        };
        section.set_coefficients(cutoff_hz, q, sample_rate_hz);
        section
    }

    fn set_coefficients(&mut self, cutoff_hz: f64, q: f64, sample_rate_hz: f64) {
        let sr = sanitize_f64(sample_rate_hz).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let nyquist_limit = (sr * 0.45).max(20.0);
        let fc = sanitize_f64(cutoff_hz).clamp(20.0, nyquist_limit);
        let safe_q = sanitize_f64(q).clamp(0.25, 12.0);
        let g = (PI * fc / sr).tan();
        let k = 1.0 / safe_q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        self.g = g;
        self.k = k;
        self.a1 = a1;
        self.a2 = a2;
        self.a3 = a3;
    }

    fn reset(&mut self) {
        self.ic1eq = 0.0;
        self.ic2eq = 0.0;
    }

    #[inline]
    fn process(&mut self, input: f64) -> (f64, f64, f64) {
        let v0 = sanitize_f64(input);
        let v3 = v0 - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + self.a2 * self.ic1eq + self.a3 * v3;
        self.ic1eq = flush_denormal(2.0 * v1 - self.ic1eq);
        self.ic2eq = flush_denormal(2.0 * v2 - self.ic2eq);
        let lp = flush_denormal(v2);
        let bp = flush_denormal(v1);
        let hp = flush_denormal(v0 - self.k * v1 - v2);
        (lp, bp, hp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DualEnvelopeFollower {
    fast_env: f64,
    slow_env: f64,
    fast_attack_coeff: f64,
    fast_release_coeff: f64,
    slow_attack_coeff: f64,
    slow_release_coeff: f64,
}

impl DualEnvelopeFollower {
    pub fn new(
        fast_attack_ms: f64,
        fast_release_ms: f64,
        slow_attack_ms: f64,
        slow_release_ms: f64,
        sample_rate_hz: f64,
    ) -> Self {
        let mut follower = Self {
            fast_env: 0.0,
            slow_env: 0.0,
            fast_attack_coeff: 0.0,
            fast_release_coeff: 0.0,
            slow_attack_coeff: 0.0,
            slow_release_coeff: 0.0,
        };
        follower.set_times(
            fast_attack_ms,
            fast_release_ms,
            slow_attack_ms,
            slow_release_ms,
            sample_rate_hz,
        );
        follower
    }

    pub fn set_times(
        &mut self,
        fast_attack_ms: f64,
        fast_release_ms: f64,
        slow_attack_ms: f64,
        slow_release_ms: f64,
        sample_rate_hz: f64,
    ) {
        let sr = sanitize_f64(sample_rate_hz).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        self.fast_attack_coeff = ms_to_coeff(fast_attack_ms.clamp(0.1, 10.0), sr);
        self.fast_release_coeff = ms_to_coeff(fast_release_ms.clamp(1.0, 200.0), sr);
        self.slow_attack_coeff = ms_to_coeff(slow_attack_ms.clamp(5.0, 200.0), sr);
        self.slow_release_coeff = ms_to_coeff(slow_release_ms.clamp(10.0, 500.0), sr);
    }

    pub fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
    }

    #[inline]
    pub fn process(&mut self, sample: f64) -> (f64, f64, f64) {
        let x = sanitize_f64(sample).abs();
        let fc = if x > self.fast_env {
            self.fast_attack_coeff
        } else {
            self.fast_release_coeff
        };
        self.fast_env = flush_denormal(self.fast_env + fc * (x - self.fast_env));

        let sc = if x > self.slow_env {
            self.slow_attack_coeff
        } else {
            self.slow_release_coeff
        };
        self.slow_env = flush_denormal(self.slow_env + sc * (x - self.slow_env));

        let diff = flush_denormal((self.fast_env - self.slow_env).max(0.0));
        (self.fast_env, self.slow_env, diff)
    }

    pub const fn fast_env(&self) -> f64 {
        self.fast_env
    }

    pub const fn slow_env(&self) -> f64 {
        self.slow_env
    }
}

#[inline]
pub fn ms_to_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let samples = (ms.max(0.05) * 0.001 * sample_rate_hz.max(1.0)).max(1.0);
    (1.0 - (-1.0 / samples).exp()).clamp(1e-6, 1.0)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DetectorFrame {
    pub band_samples: [f64; BAND_COUNT],
    pub band_fast_env: [f64; BAND_COUNT],
    pub band_slow_env: [f64; BAND_COUNT],
    pub band_energies_db: [f32; BAND_COUNT],
    pub hfc_flux: f64,
    pub salience: f64,
    pub peak_linear: f64,
    pub peak_db: f64,
    pub candidate_trigger: bool,
    pub retrigger_masked: bool,
}

#[derive(Debug, Clone)]
pub struct MultibandTransientDetector {
    sample_rate_hz: f64,
    config: MultibandDetectorConfig,
    low_split: ZdfSvfSection,
    high_split: ZdfSvfSection,
    envelopes: [DualEnvelopeFollower; BAND_COUNT],
    prev_high_sample: f64,
    hfc_env: f64,
    hfc_attack_coeff: f64,
    hfc_release_coeff: f64,
    prev_salience: f64,
    samples_since_trigger: u64,
    last_trigger_peak_db: f64,
    has_triggered_once: bool,
}

impl MultibandTransientDetector {
    pub fn new(sample_rate_hz: f64, config: MultibandDetectorConfig) -> Self {
        let sr = sanitize_f64(sample_rate_hz).clamp(MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ);
        let low_hz = sanitize_f64(config.low_crossover_hz).clamp(40.0, 1_500.0);
        let high_hz = sanitize_f64(config.high_crossover_hz).clamp(low_hz + 100.0, sr * 0.42);
        let q = std::f64::consts::FRAC_1_SQRT_2;
        let low_split = ZdfSvfSection::new(low_hz, q, sr);
        let high_split = ZdfSvfSection::new(high_hz, q, sr);
        let env = DualEnvelopeFollower::new(
            config.fast_attack_ms,
            config.fast_release_ms,
            config.slow_attack_ms,
            config.slow_release_ms,
            sr,
        );
        Self {
            sample_rate_hz: sr,
            config,
            low_split,
            high_split,
            envelopes: [env, env, env],
            prev_high_sample: 0.0,
            hfc_env: 0.0,
            hfc_attack_coeff: ms_to_coeff(0.4, sr),
            hfc_release_coeff: ms_to_coeff(12.0, sr),
            prev_salience: 0.0,
            samples_since_trigger: u64::MAX / 2,
            last_trigger_peak_db: DB_FLOOR,
            has_triggered_once: false,
        }
    }

    pub fn set_config(&mut self, config: MultibandDetectorConfig) {
        self.config = config;
        let low_hz = sanitize_f64(config.low_crossover_hz).clamp(40.0, 1_500.0);
        let high_hz = sanitize_f64(config.high_crossover_hz)
            .clamp(low_hz + 100.0, self.sample_rate_hz * 0.42);
        let q = std::f64::consts::FRAC_1_SQRT_2;
        self.low_split
            .set_coefficients(low_hz, q, self.sample_rate_hz);
        self.high_split
            .set_coefficients(high_hz, q, self.sample_rate_hz);
        for env in &mut self.envelopes {
            env.set_times(
                config.fast_attack_ms,
                config.fast_release_ms,
                config.slow_attack_ms,
                config.slow_release_ms,
                self.sample_rate_hz,
            );
        }
    }

    pub fn reset(&mut self) {
        self.low_split.reset();
        self.high_split.reset();
        for env in &mut self.envelopes {
            env.reset();
        }
        self.prev_high_sample = 0.0;
        self.hfc_env = 0.0;
        self.prev_salience = 0.0;
        self.samples_since_trigger = u64::MAX / 2;
        self.last_trigger_peak_db = DB_FLOOR;
        self.has_triggered_once = false;
    }

    pub fn notify_trigger_accepted(&mut self, peak_db: f64) {
        self.samples_since_trigger = 0;
        self.last_trigger_peak_db = sanitize_f64(peak_db).clamp(DB_FLOOR, 24.0);
        self.has_triggered_once = true;
    }

    #[inline]
    pub fn process_sample(&mut self, input: f32) -> DetectorFrame {
        let x = sanitize_f32(input);
        let (low, _lp_bp, mid_high) = self.low_split.process(x);
        let (mid, _mh_bp, high) = self.high_split.process(mid_high);
        let band_samples = [low, mid, high];

        let mut band_fast_env = [0.0; BAND_COUNT];
        let mut band_slow_env = [0.0; BAND_COUNT];
        let mut band_energies_db = [DB_FLOOR as f32; BAND_COUNT];
        let mut weighted_diff = 0.0;
        let mut weight_sum = 0.0;

        for b in 0..BAND_COUNT {
            let (fast, slow, diff) = self.envelopes[b].process(band_samples[b]);
            band_fast_env[b] = fast;
            band_slow_env[b] = slow;
            band_energies_db[b] = linear_to_db(fast) as f32;
            let w = sanitize_f64(self.config.band_weights[b]).max(0.0);
            weighted_diff += w * diff;
            weight_sum += w;
        }

        let norm_diff = if weight_sum > 1e-9 {
            weighted_diff / weight_sum
        } else {
            0.0
        };

        let high_deriv = (high - self.prev_high_sample).abs();
        self.prev_high_sample = high;
        let hfc_raw = flush_denormal((high_deriv * 0.65 + band_fast_env[2] * 0.35).min(4.0));
        let hfc_c = if hfc_raw > self.hfc_env {
            self.hfc_attack_coeff
        } else {
            self.hfc_release_coeff
        };
        self.hfc_env = flush_denormal(self.hfc_env + hfc_c * (hfc_raw - self.hfc_env));
        let hfc_flux = flush_denormal((hfc_raw - self.hfc_env).max(0.0));

        let hfc_w = sanitize_f64(self.config.hfc_weight).clamp(0.0, 2.0);
        let salience = flush_denormal(norm_diff + hfc_w * hfc_flux);

        let peak_linear = x
            .abs()
            .max(band_fast_env[0])
            .max(band_fast_env[1])
            .max(band_fast_env[2]);
        let peak_db = linear_to_db(peak_linear);

        self.samples_since_trigger = self.samples_since_trigger.saturating_add(1);
        let dt_ms = (self.samples_since_trigger as f64) * 1000.0 / self.sample_rate_hz;
        let holdoff_ms = sanitize_f64(self.config.retrigger_holdoff_ms).clamp(0.5, 250.0);
        let slope = sanitize_f64(self.config.retrigger_mask_slope_db_per_ms).clamp(0.05, 10.0);

        let threshold = sanitize_f64(self.config.salience_threshold).clamp(1e-5, 2.0);
        let rising_edge = salience >= threshold && self.prev_salience < threshold;
        self.prev_salience = salience;

        let mut retrigger_masked = false;
        let mut candidate_trigger = false;

        if rising_edge {
            if self.has_triggered_once && dt_ms < holdoff_ms {
                retrigger_masked = true;
            } else if self.has_triggered_once {
                let mask_db = self.last_trigger_peak_db - slope * dt_ms;
                if peak_db < mask_db {
                    retrigger_masked = true;
                } else {
                    candidate_trigger = true;
                }
            } else {
                candidate_trigger = true;
            }
        }

        DetectorFrame {
            band_samples,
            band_fast_env,
            band_slow_env,
            band_energies_db,
            hfc_flux,
            salience,
            peak_linear,
            peak_db,
            candidate_trigger,
            retrigger_masked,
        }
    }
}
