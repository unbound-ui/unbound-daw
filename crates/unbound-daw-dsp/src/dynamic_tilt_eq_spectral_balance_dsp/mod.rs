#![cfg_attr(not(test), no_std)]

use core::fmt;

const PI: f64 = core::f64::consts::PI;
const TWO_PI: f64 = core::f64::consts::TAU;
const HALF_PI: f64 = core::f64::consts::FRAC_PI_2;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const LOG10_E: f64 = core::f64::consts::LOG10_E;
const SQRT_HALF: f64 = core::f64::consts::FRAC_1_SQRT_2;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_PIVOT_FREQ_HZ: f64 = 200.0;
const MAX_PIVOT_FREQ_HZ: f64 = 4_000.0;
const MAX_STATIC_TILT_DB: f64 = 18.0;
const MAX_TARGET_SLOPE_DB_PER_OCT: f64 = 6.0;
const MAX_DYNAMIC_TILT_LIMIT_DB: f64 = 18.0;
const MAX_TOTAL_TILT_DB: f64 = 24.0;
const MIN_SHELF_SLOPE: f64 = 0.25;
const MAX_SHELF_SLOPE: f64 = 1.5;
const MIN_TIME_MS: f64 = 1.0;
const MAX_TIME_MS: f64 = 5_000.0;
const MIN_THRESHOLD_DB: f64 = -100.0;
const MAX_THRESHOLD_DB: f64 = 0.0;

const ENERGY_EPSILON: f64 = 1.0e-12;
const DENORMAL_GUARD: f64 = 1.0e-24;
const EFFECTIVE_BAND_OCTAVES: f64 = 2.0;
const TILT_COEFF_EPSILON_DB: f64 = 1.0e-3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicTiltError {
    InvalidSampleRate,
    InvalidPivotFreq,
    InvalidStaticTilt,
    InvalidTargetSlope,
    InvalidMaxDynamicTilt,
    InvalidDynamicStrength,
    InvalidShelfSlope,
    InvalidTimeConstant,
    InvalidStereoLink,
    InvalidThreshold,
    MismatchedChannelLength,
}

impl DynamicTiltError {
    pub fn diagnostic_message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效：必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidPivotFreq => {
                "枢轴频率无效：必须为有限值、位于 200 Hz 至 4000 Hz 之间且低于奈奎斯特频率"
            }
            Self::InvalidStaticTilt => "静态倾斜增益无效：必须为有限值且位于 -18 dB 至 18 dB 之间",
            Self::InvalidTargetSlope => {
                "目标明暗斜率无效：必须为有限值且位于 -6 dB/oct 至 6 dB/oct 之间"
            }
            Self::InvalidMaxDynamicTilt => {
                "最大动态偏移限幅无效：必须为有限值且位于 0 dB 至 18 dB 之间"
            }
            Self::InvalidDynamicStrength => "动态追踪强度无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidShelfSlope => "搁架斜率无效：必须为有限值且位于 0.25 至 1.5 之间",
            Self::InvalidTimeConstant => {
                "包络时间常数无效：起振与释放时间必须为有限值且位于 1 ms 至 5000 ms 之间"
            }
            Self::InvalidStereoLink => "立体声联动系数无效：必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidThreshold => "侦测门限无效：必须为有限值且位于 -100 dB 至 0 dB 之间",
            Self::MismatchedChannelLength => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for DynamicTiltError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.diagnostic_message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicTiltConfig {
    pub sample_rate_hz: f64,
    pub pivot_freq_hz: f64,
    pub static_tilt_db: f64,
    pub target_slope_db_per_oct: f64,
    pub max_dynamic_tilt_db: f64,
    pub dynamic_strength: f64,
    pub shelf_slope: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub stereo_link: f64,
    pub detector_threshold_db: f64,
}

impl Default for DynamicTiltConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            pivot_freq_hz: 1_000.0,
            static_tilt_db: 0.0,
            target_slope_db_per_oct: 0.0,
            max_dynamic_tilt_db: 6.0,
            dynamic_strength: 0.6,
            shelf_slope: 0.65,
            attack_ms: 25.0,
            release_ms: 180.0,
            stereo_link: 1.0,
            detector_threshold_db: -60.0,
        }
    }
}

impl DynamicTiltConfig {
    pub fn validate(&self) -> Result<(), DynamicTiltError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(DynamicTiltError::InvalidSampleRate);
        }
        let nyquist = self.sample_rate_hz * 0.45;
        if !self.pivot_freq_hz.is_finite()
            || self.pivot_freq_hz < MIN_PIVOT_FREQ_HZ
            || self.pivot_freq_hz > MAX_PIVOT_FREQ_HZ
            || self.pivot_freq_hz >= nyquist
        {
            return Err(DynamicTiltError::InvalidPivotFreq);
        }
        if !self.static_tilt_db.is_finite() || abs_f64(self.static_tilt_db) > MAX_STATIC_TILT_DB {
            return Err(DynamicTiltError::InvalidStaticTilt);
        }
        if !self.target_slope_db_per_oct.is_finite()
            || abs_f64(self.target_slope_db_per_oct) > MAX_TARGET_SLOPE_DB_PER_OCT
        {
            return Err(DynamicTiltError::InvalidTargetSlope);
        }
        if !self.max_dynamic_tilt_db.is_finite()
            || self.max_dynamic_tilt_db < 0.0
            || self.max_dynamic_tilt_db > MAX_DYNAMIC_TILT_LIMIT_DB
        {
            return Err(DynamicTiltError::InvalidMaxDynamicTilt);
        }
        if !self.dynamic_strength.is_finite()
            || self.dynamic_strength < 0.0
            || self.dynamic_strength > 1.0
        {
            return Err(DynamicTiltError::InvalidDynamicStrength);
        }
        if !self.shelf_slope.is_finite()
            || self.shelf_slope < MIN_SHELF_SLOPE
            || self.shelf_slope > MAX_SHELF_SLOPE
        {
            return Err(DynamicTiltError::InvalidShelfSlope);
        }
        if !self.attack_ms.is_finite()
            || !self.release_ms.is_finite()
            || self.attack_ms < MIN_TIME_MS
            || self.attack_ms > MAX_TIME_MS
            || self.release_ms < MIN_TIME_MS
            || self.release_ms > MAX_TIME_MS
        {
            return Err(DynamicTiltError::InvalidTimeConstant);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DynamicTiltError::InvalidStereoLink);
        }
        if !self.detector_threshold_db.is_finite()
            || self.detector_threshold_db < MIN_THRESHOLD_DB
            || self.detector_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicTiltError::InvalidThreshold);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DynamicTiltTelemetry {
    pub low_rms_db: f32,
    pub high_rms_db: f32,
    pub spectral_balance_db: f32,
    pub estimated_centroid_hz: f32,
    pub dynamic_tilt_left_db: f32,
    pub dynamic_tilt_right_db: f32,
    pub total_tilt_left_db: f32,
    pub total_tilt_right_db: f32,
    pub non_finite_sanitized_count: u64,
}

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn bypass() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn low_pass(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b1 = (1.0 - cos_w) * inv_a0;
        let b0 = b1 * 0.5;
        Self {
            b0,
            b1,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn high_pass(freq_hz: f64, sample_rate_hz: f64, q: f64) -> Self {
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        let inv_a0 = 1.0 / a0;
        let b0 = ((1.0 + cos_w) * 0.5) * inv_a0;
        Self {
            b0,
            b1: (-(1.0 + cos_w)) * inv_a0,
            b2: b0,
            a1: (-2.0 * cos_w) * inv_a0,
            a2: (1.0 - alpha) * inv_a0,
        }
    }

    fn low_shelf(freq_hz: f64, sample_rate_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-6 {
            return Self::bypass();
        }
        let a_amp = pow10_f64(gain_db / 40.0);
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let inner = (a_amp + 1.0 / a_amp) * (1.0 / slope - 1.0) + 2.0;
        let alpha = 0.5 * sin_w * sqrt_f64(if inner > 0.0 { inner } else { 0.0 });
        let beta = 2.0 * sqrt_f64(a_amp) * alpha;
        let ap1 = a_amp + 1.0;
        let am1 = a_amp - 1.0;

        let b0 = a_amp * (ap1 - am1 * cos_w + beta);
        let b1 = 2.0 * a_amp * (am1 - ap1 * cos_w);
        let b2 = a_amp * (ap1 - am1 * cos_w - beta);
        let a0 = ap1 + am1 * cos_w + beta;
        let a1 = -2.0 * (am1 + ap1 * cos_w);
        let a2 = ap1 + am1 * cos_w - beta;
        let inv_a0 = 1.0 / a0;

        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }

    fn high_shelf(freq_hz: f64, sample_rate_hz: f64, gain_db: f64, slope: f64) -> Self {
        if abs_f64(gain_db) < 1.0e-6 {
            return Self::bypass();
        }
        let a_amp = pow10_f64(gain_db / 40.0);
        let omega = TWO_PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let inner = (a_amp + 1.0 / a_amp) * (1.0 / slope - 1.0) + 2.0;
        let alpha = 0.5 * sin_w * sqrt_f64(if inner > 0.0 { inner } else { 0.0 });
        let beta = 2.0 * sqrt_f64(a_amp) * alpha;
        let ap1 = a_amp + 1.0;
        let am1 = a_amp - 1.0;

        let b0 = a_amp * (ap1 + am1 * cos_w + beta);
        let b1 = -2.0 * a_amp * (am1 + ap1 * cos_w);
        let b2 = a_amp * (ap1 + am1 * cos_w - beta);
        let a0 = ap1 - am1 * cos_w + beta;
        let a1 = 2.0 * (am1 - ap1 * cos_w);
        let a2 = ap1 - am1 * cos_w - beta;
        let inv_a0 = 1.0 / a0;

        Self {
            b0: b0 * inv_a0,
            b1: b1 * inv_a0,
            b2: b2 * inv_a0,
            a1: a1 * inv_a0,
            a2: a2 * inv_a0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadFilter {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn set_coeffs(&mut self, coeffs: BiquadCoeffs) {
        self.coeffs = coeffs;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let out = self.coeffs.b0 * input + self.z1;
        let next_z1 = self.coeffs.b1 * input - self.coeffs.a1 * out + self.z2;
        let next_z2 = self.coeffs.b2 * input - self.coeffs.a2 * out;
        self.z1 = sanitize_state(next_z1);
        self.z2 = sanitize_state(next_z2);
        if out.is_finite() { out } else { 0.0 }
    }
}

#[derive(Debug, Clone, Copy)]
struct TiltShelfPair {
    low_shelf: BiquadFilter,
    high_shelf: BiquadFilter,
    last_tilt_db: f64,
}

impl TiltShelfPair {
    fn new(pivot_freq_hz: f64, sample_rate_hz: f64, tilt_db: f64, shelf_slope: f64) -> Self {
        let half = tilt_db * 0.5;
        let low = BiquadCoeffs::low_shelf(pivot_freq_hz, sample_rate_hz, -half, shelf_slope);
        let high = BiquadCoeffs::high_shelf(pivot_freq_hz, sample_rate_hz, half, shelf_slope);
        Self {
            low_shelf: BiquadFilter::new(low),
            high_shelf: BiquadFilter::new(high),
            last_tilt_db: tilt_db,
        }
    }

    fn update_tilt(
        &mut self,
        pivot_freq_hz: f64,
        sample_rate_hz: f64,
        tilt_db: f64,
        shelf_slope: f64,
        force: bool,
    ) {
        if !force && abs_f64(tilt_db - self.last_tilt_db) < TILT_COEFF_EPSILON_DB {
            return;
        }
        let half = tilt_db * 0.5;
        self.low_shelf.set_coeffs(BiquadCoeffs::low_shelf(
            pivot_freq_hz,
            sample_rate_hz,
            -half,
            shelf_slope,
        ));
        self.high_shelf.set_coeffs(BiquadCoeffs::high_shelf(
            pivot_freq_hz,
            sample_rate_hz,
            half,
            shelf_slope,
        ));
        self.last_tilt_db = tilt_db;
    }

    fn reset(&mut self) {
        self.low_shelf.reset();
        self.high_shelf.reset();
    }

    fn process(&mut self, input: f64) -> f64 {
        let mid = self.low_shelf.process(input);
        self.high_shelf.process(mid)
    }
}

#[derive(Debug, Clone, Copy)]
struct DualBandDetector {
    low_pass: BiquadFilter,
    high_pass: BiquadFilter,
    low_energy: f64,
    high_energy: f64,
    attack_coeff: f64,
    release_coeff: f64,
}

impl DualBandDetector {
    fn new(config: &DynamicTiltConfig) -> Self {
        let lp = BiquadCoeffs::low_pass(config.pivot_freq_hz, config.sample_rate_hz, SQRT_HALF);
        let hp = BiquadCoeffs::high_pass(config.pivot_freq_hz, config.sample_rate_hz, SQRT_HALF);
        Self {
            low_pass: BiquadFilter::new(lp),
            high_pass: BiquadFilter::new(hp),
            low_energy: 0.0,
            high_energy: 0.0,
            attack_coeff: ms_to_coeff(config.attack_ms, config.sample_rate_hz),
            release_coeff: ms_to_coeff(config.release_ms, config.sample_rate_hz),
        }
    }

    fn update_config(&mut self, config: &DynamicTiltConfig) {
        self.low_pass.set_coeffs(BiquadCoeffs::low_pass(
            config.pivot_freq_hz,
            config.sample_rate_hz,
            SQRT_HALF,
        ));
        self.high_pass.set_coeffs(BiquadCoeffs::high_pass(
            config.pivot_freq_hz,
            config.sample_rate_hz,
            SQRT_HALF,
        ));
        self.attack_coeff = ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = ms_to_coeff(config.release_ms, config.sample_rate_hz);
    }

    fn reset(&mut self) {
        self.low_pass.reset();
        self.high_pass.reset();
        self.low_energy = 0.0;
        self.high_energy = 0.0;
    }

    fn analyze(&mut self, input: f64) -> (f64, f64) {
        let low = self.low_pass.process(input);
        let high = self.high_pass.process(input);
        let low_sq = low * low;
        let high_sq = high * high;

        let low_c = if low_sq > self.low_energy {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let high_c = if high_sq > self.high_energy {
            self.attack_coeff
        } else {
            self.release_coeff
        };

        self.low_energy = sanitize_energy(self.low_energy + low_c * (low_sq - self.low_energy));
        self.high_energy =
            sanitize_energy(self.high_energy + high_c * (high_sq - self.high_energy));
        (self.low_energy, self.high_energy)
    }
}

#[derive(Debug, Clone)]
pub struct DynamicTiltEqDsp {
    config: DynamicTiltConfig,
    left_detector: DualBandDetector,
    right_detector: DualBandDetector,
    left_tilt_pair: TiltShelfPair,
    right_tilt_pair: TiltShelfPair,
    smooth_dynamic_left_db: f64,
    smooth_dynamic_right_db: f64,
    gain_attack_coeff: f64,
    gain_release_coeff: f64,
    threshold_energy: f64,
    telemetry: DynamicTiltTelemetry,
}

impl DynamicTiltEqDsp {
    pub fn new(config: DynamicTiltConfig) -> Result<Self, DynamicTiltError> {
        config.validate()?;
        let left_detector = DualBandDetector::new(&config);
        let right_detector = DualBandDetector::new(&config);
        let left_tilt_pair = TiltShelfPair::new(
            config.pivot_freq_hz,
            config.sample_rate_hz,
            config.static_tilt_db,
            config.shelf_slope,
        );
        let right_tilt_pair = TiltShelfPair::new(
            config.pivot_freq_hz,
            config.sample_rate_hz,
            config.static_tilt_db,
            config.shelf_slope,
        );
        let gain_attack_coeff = ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let gain_release_coeff = ms_to_coeff(config.release_ms, config.sample_rate_hz);
        let threshold_energy = pow10_f64(config.detector_threshold_db / 10.0);

        Ok(Self {
            config,
            left_detector,
            right_detector,
            left_tilt_pair,
            right_tilt_pair,
            smooth_dynamic_left_db: 0.0,
            smooth_dynamic_right_db: 0.0,
            gain_attack_coeff,
            gain_release_coeff,
            threshold_energy,
            telemetry: DynamicTiltTelemetry {
                low_rms_db: -120.0,
                high_rms_db: -120.0,
                spectral_balance_db: 0.0,
                estimated_centroid_hz: config.pivot_freq_hz as f32,
                dynamic_tilt_left_db: 0.0,
                dynamic_tilt_right_db: 0.0,
                total_tilt_left_db: config.static_tilt_db as f32,
                total_tilt_right_db: config.static_tilt_db as f32,
                non_finite_sanitized_count: 0,
            },
        })
    }

    pub fn config(&self) -> DynamicTiltConfig {
        self.config
    }

    pub fn update_config(&mut self, config: DynamicTiltConfig) -> Result<(), DynamicTiltError> {
        config.validate()?;
        self.config = config;
        self.left_detector.update_config(&config);
        self.right_detector.update_config(&config);
        self.gain_attack_coeff = ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.gain_release_coeff = ms_to_coeff(config.release_ms, config.sample_rate_hz);
        self.threshold_energy = pow10_f64(config.detector_threshold_db / 10.0);

        let left_total = clamp_f64(
            self.config.static_tilt_db + self.smooth_dynamic_left_db,
            -MAX_TOTAL_TILT_DB,
            MAX_TOTAL_TILT_DB,
        );
        let right_total = clamp_f64(
            self.config.static_tilt_db + self.smooth_dynamic_right_db,
            -MAX_TOTAL_TILT_DB,
            MAX_TOTAL_TILT_DB,
        );
        self.left_tilt_pair.update_tilt(
            self.config.pivot_freq_hz,
            self.config.sample_rate_hz,
            left_total,
            self.config.shelf_slope,
            true,
        );
        self.right_tilt_pair.update_tilt(
            self.config.pivot_freq_hz,
            self.config.sample_rate_hz,
            right_total,
            self.config.shelf_slope,
            true,
        );
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_detector.reset();
        self.right_detector.reset();
        self.left_tilt_pair.reset();
        self.right_tilt_pair.reset();
        self.smooth_dynamic_left_db = 0.0;
        self.smooth_dynamic_right_db = 0.0;
        self.left_tilt_pair.update_tilt(
            self.config.pivot_freq_hz,
            self.config.sample_rate_hz,
            self.config.static_tilt_db,
            self.config.shelf_slope,
            true,
        );
        self.right_tilt_pair.update_tilt(
            self.config.pivot_freq_hz,
            self.config.sample_rate_hz,
            self.config.static_tilt_db,
            self.config.shelf_slope,
            true,
        );
        self.telemetry = DynamicTiltTelemetry {
            low_rms_db: -120.0,
            high_rms_db: -120.0,
            spectral_balance_db: 0.0,
            estimated_centroid_hz: self.config.pivot_freq_hz as f32,
            dynamic_tilt_left_db: 0.0,
            dynamic_tilt_right_db: 0.0,
            total_tilt_left_db: self.config.static_tilt_db as f32,
            total_tilt_right_db: self.config.static_tilt_db as f32,
            non_finite_sanitized_count: 0,
        };
    }

    pub fn telemetry(&self) -> DynamicTiltTelemetry {
        self.telemetry
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let clean = self.sanitize_input(input);
        let (low_e, high_e) = self.left_detector.analyze(clean);
        let target_dyn = self.compute_dynamic_target_db(low_e, high_e);
        self.smooth_dynamic_left_db = self.smooth_gain(self.smooth_dynamic_left_db, target_dyn);
        self.smooth_dynamic_right_db = self.smooth_dynamic_left_db;

        let total_tilt = clamp_f64(
            self.config.static_tilt_db + self.smooth_dynamic_left_db,
            -MAX_TOTAL_TILT_DB,
            MAX_TOTAL_TILT_DB,
        );
        self.left_tilt_pair.update_tilt(
            self.config.pivot_freq_hz,
            self.config.sample_rate_hz,
            total_tilt,
            self.config.shelf_slope,
            false,
        );
        let out = self.left_tilt_pair.process(clean);
        self.update_telemetry(low_e, high_e, total_tilt, total_tilt);
        out as f32
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = self.sanitize_input(left);
        let clean_r = self.sanitize_input(right);
        let (low_l, high_l) = self.left_detector.analyze(clean_l);
        let (low_r, high_r) = self.right_detector.analyze(clean_r);

        let linked_low = 0.5 * (low_l + low_r);
        let linked_high = 0.5 * (high_l + high_r);
        let dyn_linked = self.compute_dynamic_target_db(linked_low, linked_high);
        let dyn_l_indep = self.compute_dynamic_target_db(low_l, high_l);
        let dyn_r_indep = self.compute_dynamic_target_db(low_r, high_r);

        let link = self.config.stereo_link;
        let target_l = dyn_l_indep * (1.0 - link) + dyn_linked * link;
        let target_r = dyn_r_indep * (1.0 - link) + dyn_linked * link;

        self.smooth_dynamic_left_db = self.smooth_gain(self.smooth_dynamic_left_db, target_l);
        self.smooth_dynamic_right_db = self.smooth_gain(self.smooth_dynamic_right_db, target_r);

        let total_l = clamp_f64(
            self.config.static_tilt_db + self.smooth_dynamic_left_db,
            -MAX_TOTAL_TILT_DB,
            MAX_TOTAL_TILT_DB,
        );
        let total_r = clamp_f64(
            self.config.static_tilt_db + self.smooth_dynamic_right_db,
            -MAX_TOTAL_TILT_DB,
            MAX_TOTAL_TILT_DB,
        );

        self.left_tilt_pair.update_tilt(
            self.config.pivot_freq_hz,
            self.config.sample_rate_hz,
            total_l,
            self.config.shelf_slope,
            false,
        );
        self.right_tilt_pair.update_tilt(
            self.config.pivot_freq_hz,
            self.config.sample_rate_hz,
            total_r,
            self.config.shelf_slope,
            false,
        );

        let out_l = self.left_tilt_pair.process(clean_l);
        let out_r = self.right_tilt_pair.process(clean_r);
        self.update_telemetry(linked_low, linked_high, total_l, total_r);
        (out_l as f32, out_r as f32)
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) -> DynamicTiltTelemetry {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
        self.telemetry
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<DynamicTiltTelemetry, DynamicTiltError> {
        if left.len() != right.len() {
            return Err(DynamicTiltError::MismatchedChannelLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(self.telemetry)
    }

    fn sanitize_input(&mut self, sample: f32) -> f64 {
        if sample.is_finite() {
            sample as f64
        } else {
            self.telemetry.non_finite_sanitized_count =
                self.telemetry.non_finite_sanitized_count.saturating_add(1);
            0.0
        }
    }

    fn compute_dynamic_target_db(&self, low_energy: f64, high_energy: f64) -> f64 {
        if self.config.max_dynamic_tilt_db <= 0.0 || self.config.dynamic_strength <= 0.0 {
            return 0.0;
        }
        let total_energy = low_energy + high_energy;
        if total_energy <= self.threshold_energy {
            return 0.0;
        }
        let measured_balance_db =
            10.0 * log10_f64((high_energy + ENERGY_EPSILON) / (low_energy + ENERGY_EPSILON));
        let target_balance_db = self.config.target_slope_db_per_oct * EFFECTIVE_BAND_OCTAVES;
        let error_db = target_balance_db - measured_balance_db;
        let scaled = error_db * self.config.dynamic_strength;
        clamp_f64(
            scaled,
            -self.config.max_dynamic_tilt_db,
            self.config.max_dynamic_tilt_db,
        )
    }

    fn smooth_gain(&self, current: f64, target: f64) -> f64 {
        let coeff = if abs_f64(target) > abs_f64(current) {
            self.gain_attack_coeff
        } else {
            self.gain_release_coeff
        };
        let next = current + coeff * (target - current);
        if next.is_finite() {
            clamp_f64(
                next,
                -self.config.max_dynamic_tilt_db,
                self.config.max_dynamic_tilt_db,
            )
        } else {
            0.0
        }
    }

    fn update_telemetry(
        &mut self,
        low_energy: f64,
        high_energy: f64,
        total_left_db: f64,
        total_right_db: f64,
    ) {
        let low_db = 10.0 * log10_f64(low_energy + ENERGY_EPSILON);
        let high_db = 10.0 * log10_f64(high_energy + ENERGY_EPSILON);
        let balance_db = high_db - low_db;
        let octave_shift = clamp_f64(balance_db / 12.0, -3.0, 3.0);
        let centroid_hz = clamp_f64(
            self.config.pivot_freq_hz * exp_f64(octave_shift * LN_2),
            20.0,
            self.config.sample_rate_hz * 0.45,
        );

        self.telemetry.low_rms_db = low_db as f32;
        self.telemetry.high_rms_db = high_db as f32;
        self.telemetry.spectral_balance_db = balance_db as f32;
        self.telemetry.estimated_centroid_hz = centroid_hz as f32;
        self.telemetry.dynamic_tilt_left_db = self.smooth_dynamic_left_db as f32;
        self.telemetry.dynamic_tilt_right_db = self.smooth_dynamic_right_db as f32;
        self.telemetry.total_tilt_left_db = total_left_db as f32;
        self.telemetry.total_tilt_right_db = total_right_db as f32;
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn clamp_f64(x: f64, min_val: f64, max_val: f64) -> f64 {
    if x < min_val {
        min_val
    } else if x > max_val {
        max_val
    } else {
        x
    }
}

fn sanitize_state(x: f64) -> f64 {
    if !x.is_finite() || abs_f64(x) < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

fn sanitize_energy(x: f64) -> f64 {
    if !x.is_finite() || x < DENORMAL_GUARD {
        0.0
    } else {
        x
    }
}

fn ms_to_coeff(ms: f64, sample_rate_hz: f64) -> f64 {
    let tau_samples = (ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0 {
        1.0
    } else {
        clamp_f64(1.0 - exp_f64(-1.0 / tau_samples), 0.0, 1.0)
    }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + (0x3ff0_0000_0000_0000_u64 >> 1);
    let mut y = f64::from_bits(guess_bits);
    let mut i = 0;
    while i < 6 {
        y = 0.5 * (y + x / y);
        i += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x.is_sign_negative() { 0.0 } else { f64::MAX };
    }
    let clamped = clamp_f64(x, -700.0, 700.0);
    let scaled = clamped / LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i32
    } else {
        (scaled - 0.5) as i32
    };
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 14 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
    sum * pow2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn ln_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return -700.0;
    }
    let bits = x.to_bits();
    let mut exp_i = ((bits >> 52) & 0x7ff) as i32 - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff_u64) | 0x3ff0_0000_0000_0000_u64;
    let mut m = f64::from_bits(mant_bits);
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        exp_i += 1;
    }
    let t = (m - 1.0) / (m + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut acc = 0.0;
    let mut k = 1;
    while k <= 15 {
        acc += power / (k as f64);
        power *= t2;
        k += 2;
    }
    2.0 * acc + (exp_i as f64) * LN_2
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

fn sin_cos_f64(angle: f64) -> (f64, f64) {
    let mut x = angle;
    let turns = (x / TWO_PI) as i64;
    x -= (turns as f64) * TWO_PI;
    if x > PI {
        x -= TWO_PI;
    } else if x < -PI {
        x += TWO_PI;
    }

    let mut cos_sign = 1.0;
    if x > HALF_PI {
        x = PI - x;
        cos_sign = -1.0;
    } else if x < -HALF_PI {
        x = -PI - x;
        cos_sign = -1.0;
    }

    let x2 = x * x;
    let mut sin_term = x;
    let mut sin_sum = x;
    let mut k = 1;
    while k <= 7 {
        let d = ((2 * k) * (2 * k + 1)) as f64;
        sin_term *= -x2 / d;
        sin_sum += sin_term;
        k += 1;
    }

    let mut cos_term = 1.0;
    let mut cos_sum = 1.0;
    let mut j = 1;
    while j <= 7 {
        let d = ((2 * j - 1) * (2 * j)) as f64;
        cos_term *= -x2 / d;
        cos_sum += cos_term;
        j += 1;
    }

    (sin_sum, cos_sign * cos_sum)
}

#[cfg(test)]
mod tests;
