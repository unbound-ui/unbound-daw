use core::error::Error;
use core::fmt;

const DENORMAL_THRESHOLD: f32 = 1.0e-24;
const MIN_ENV_LINEAR: f32 = 1.0e-6;
const MIN_ENV_DB: f32 = -120.0;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10: f64 = 2.302_585_092_994_046;
const INV_LN_10: f64 = 0.434_294_481_903_251_8;
const PI_F64: f64 = 3.141_592_653_589_793;
const TWO_PI_F64: f64 = 6.283_185_307_179_586;

const MIN_SAMPLE_RATE: f32 = 8_000.0;
const MAX_SAMPLE_RATE: f32 = 384_000.0;
const MIN_FREQ_HZ: f32 = 20.0;
const MIN_Q: f32 = 0.2;
const MAX_Q: f32 = 8.0;
const MIN_THRESHOLD_DB: f32 = -60.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 20.0;
const MAX_CUT_DB_LIMIT: f32 = 24.0;
const MIN_ATTACK_MS: f32 = 0.1;
const MAX_ATTACK_MS: f32 = 250.0;
const MIN_RELEASE_MS: f32 = 1.0;
const MAX_RELEASE_MS: f32 = 2_000.0;
const MIN_GAIN_SMOOTH_MS: f32 = 0.1;
const MAX_GAIN_SMOOTH_MS: f32 = 100.0;
const MIN_TRIM_DB: f32 = -24.0;
const MAX_TRIM_DB: f32 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicDeboomShelfError {
    InvalidSampleRate,
    InvalidFrequency,
    InvalidQ,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidMaxCutDb,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidStereoLink,
    InvalidGainSmoothMs,
    InvalidMix,
    InvalidOutputTrimDb,
    BufferLengthMismatch,
}

impl fmt::Display for DynamicDeboomShelfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且在 8000 至 384000 Hz 之间",
            Self::InvalidFrequency => "搁架中心频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidQ => "品质因数必须为有限正数且在 0.2 至 8.0 之间",
            Self::InvalidThresholdDb => "阈值必须为有限数值且在 -60.0 至 0.0 dB 之间",
            Self::InvalidRatio => "斜率压缩比必须为有限数值且在 1.0 至 20.0 之间",
            Self::InvalidMaxCutDb => "最大衰减量必须为有限非负数且不超过 24.0 dB",
            Self::InvalidAttackMs => "启动时间必须为有限正数且在 0.1 至 250.0 ms 之间",
            Self::InvalidReleaseMs => "释放时间必须为有限正数且在 1.0 至 2000.0 ms 之间",
            Self::InvalidStereoLink => "双通道联动系数必须在 0.0 至 1.0 之间",
            Self::InvalidGainSmoothMs => "增益平滑时间必须为有限正数且在 0.1 至 100.0 ms 之间",
            Self::InvalidMix => "干湿比混合系数必须在 0.0 至 1.0 之间",
            Self::InvalidOutputTrimDb => "输出补偿增益必须为有限数值且在 -24.0 至 24.0 dB 之间",
            Self::BufferLengthMismatch => "左右声道缓冲长度不一致",
        };
        f.write_str(message)
    }
}

impl Error for DynamicDeboomShelfError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicDeboomShelfConfig {
    pub sample_rate: f32,
    pub frequency_hz: f32,
    pub q: f32,
    pub threshold_db: f32,
    pub ratio: f32,
    pub max_cut_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub stereo_link: f32,
    pub gain_smooth_ms: f32,
    pub mix: f32,
    pub output_trim_db: f32,
    pub bypass: bool,
}

impl Default for DynamicDeboomShelfConfig {
    fn default() -> Self {
        Self {
            sample_rate: 48_000.0,
            frequency_hz: 180.0,
            q: 0.707_106_77,
            threshold_db: -18.0,
            ratio: 3.0,
            max_cut_db: 12.0,
            attack_ms: 8.0,
            release_ms: 90.0,
            stereo_link: 1.0,
            gain_smooth_ms: 4.0,
            mix: 1.0,
            output_trim_db: 0.0,
            bypass: false,
        }
    }
}

impl DynamicDeboomShelfConfig {
    pub fn validate(&self) -> Result<(), DynamicDeboomShelfError> {
        if !self.sample_rate.is_finite()
            || self.sample_rate < MIN_SAMPLE_RATE
            || self.sample_rate > MAX_SAMPLE_RATE
        {
            return Err(DynamicDeboomShelfError::InvalidSampleRate);
        }
        let max_freq = self.sample_rate * 0.45;
        if !self.frequency_hz.is_finite()
            || self.frequency_hz < MIN_FREQ_HZ
            || self.frequency_hz > max_freq
        {
            return Err(DynamicDeboomShelfError::InvalidFrequency);
        }
        if !self.q.is_finite() || self.q < MIN_Q || self.q > MAX_Q {
            return Err(DynamicDeboomShelfError::InvalidQ);
        }
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(DynamicDeboomShelfError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(DynamicDeboomShelfError::InvalidRatio);
        }
        if !self.max_cut_db.is_finite()
            || self.max_cut_db < 0.0
            || self.max_cut_db > MAX_CUT_DB_LIMIT
        {
            return Err(DynamicDeboomShelfError::InvalidMaxCutDb);
        }
        if !self.attack_ms.is_finite()
            || self.attack_ms < MIN_ATTACK_MS
            || self.attack_ms > MAX_ATTACK_MS
        {
            return Err(DynamicDeboomShelfError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite()
            || self.release_ms < MIN_RELEASE_MS
            || self.release_ms > MAX_RELEASE_MS
        {
            return Err(DynamicDeboomShelfError::InvalidReleaseMs);
        }
        if !self.stereo_link.is_finite() || self.stereo_link < 0.0 || self.stereo_link > 1.0 {
            return Err(DynamicDeboomShelfError::InvalidStereoLink);
        }
        if !self.gain_smooth_ms.is_finite()
            || self.gain_smooth_ms < MIN_GAIN_SMOOTH_MS
            || self.gain_smooth_ms > MAX_GAIN_SMOOTH_MS
        {
            return Err(DynamicDeboomShelfError::InvalidGainSmoothMs);
        }
        if !self.mix.is_finite() || self.mix < 0.0 || self.mix > 1.0 {
            return Err(DynamicDeboomShelfError::InvalidMix);
        }
        if !self.output_trim_db.is_finite()
            || self.output_trim_db < MIN_TRIM_DB
            || self.output_trim_db > MAX_TRIM_DB
        {
            return Err(DynamicDeboomShelfError::InvalidOutputTrimDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct DynamicDeboomShelfTelemetry {
    pub reduction_db_left: f32,
    pub reduction_db_right: f32,
    pub envelope_db_left: f32,
    pub envelope_db_right: f32,
    pub fault_count: u64,
    pub last_fault_tripped: bool,
}

#[derive(Debug, Clone, Copy)]
struct BiquadFilter {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Default for BiquadFilter {
    fn default() -> Self {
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
}

impl BiquadFilter {
    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn set_bandpass(&mut self, sample_rate: f32, frequency_hz: f32, q: f32) {
        let omega = TWO_PI_F64 * (frequency_hz as f64) / (sample_rate as f64);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * (q as f64));
        let a0_inv = 1.0 / (1.0 + alpha);
        self.b0 = (alpha * a0_inv) as f32;
        self.b1 = 0.0;
        self.b2 = (-alpha * a0_inv) as f32;
        self.a1 = (-2.0 * cos_w * a0_inv) as f32;
        self.a2 = ((1.0 - alpha) * a0_inv) as f32;
    }

    fn set_low_shelf(&mut self, sample_rate: f32, frequency_hz: f32, q: f32, gain_db: f32) {
        let a_lin = pow10_f64((gain_db as f64) * 0.025);
        let omega = TWO_PI_F64 * (frequency_hz as f64) / (sample_rate as f64);
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * (q as f64));
        let two_sqrt_a_alpha = 2.0 * sqrt_f64(a_lin) * alpha;
        let a_plus_1 = a_lin + 1.0;
        let a_minus_1 = a_lin - 1.0;

        let b0 = a_lin * (a_plus_1 - a_minus_1 * cos_w + two_sqrt_a_alpha);
        let b1 = 2.0 * a_lin * (a_minus_1 - a_plus_1 * cos_w);
        let b2 = a_lin * (a_plus_1 - a_minus_1 * cos_w - two_sqrt_a_alpha);
        let a0 = a_plus_1 + a_minus_1 * cos_w + two_sqrt_a_alpha;
        let a1 = -2.0 * (a_minus_1 + a_plus_1 * cos_w);
        let a2 = a_plus_1 + a_minus_1 * cos_w - two_sqrt_a_alpha;

        if a0.is_finite() && a0.abs() > 1.0e-12 {
            let a0_inv = 1.0 / a0;
            self.b0 = (b0 * a0_inv) as f32;
            self.b1 = (b1 * a0_inv) as f32;
            self.b2 = (b2 * a0_inv) as f32;
            self.a1 = (a1 * a0_inv) as f32;
            self.a2 = (a2 * a0_inv) as f32;
        }
    }

    fn process(&mut self, input: f32) -> f32 {
        let output = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * output + self.z2;
        let next_z2 = self.b2 * input - self.a2 * output;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        flush_denormal(output)
    }

    fn has_non_finite_state(&self) -> bool {
        !self.z1.is_finite()
            || !self.z2.is_finite()
            || !self.b0.is_finite()
            || !self.b1.is_finite()
            || !self.b2.is_finite()
            || !self.a1.is_finite()
            || !self.a2.is_finite()
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct EnvelopeFollower {
    state: f32,
    attack_coeff: f32,
    release_coeff: f32,
}

impl EnvelopeFollower {
    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn update_coeffs(&mut self, sample_rate: f32, attack_ms: f32, release_ms: f32) {
        self.attack_coeff = time_ms_to_coeff(sample_rate, attack_ms);
        self.release_coeff = time_ms_to_coeff(sample_rate, release_ms);
    }

    fn process(&mut self, sample: f32) -> f32 {
        let rect = sample.abs();
        let coeff = if rect > self.state {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next = rect + coeff * (self.state - rect);
        self.state = flush_denormal(next);
        self.state
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct GainSmoother {
    state: f32,
    coeff: f32,
}

impl GainSmoother {
    fn reset(&mut self) {
        self.state = 0.0;
    }

    fn update_coeff(&mut self, sample_rate: f32, smooth_ms: f32) {
        self.coeff = time_ms_to_coeff(sample_rate, smooth_ms);
    }

    fn process(&mut self, target: f32) -> f32 {
        let next = target + self.coeff * (self.state - target);
        self.state = flush_denormal(next);
        self.state
    }
}

#[derive(Debug, Clone)]
pub struct DynamicDeboomShelfDsp {
    config: DynamicDeboomShelfConfig,
    detector_left: BiquadFilter,
    detector_right: BiquadFilter,
    shelf_left: BiquadFilter,
    shelf_right: BiquadFilter,
    envelope_left: EnvelopeFollower,
    envelope_right: EnvelopeFollower,
    smoother_left: GainSmoother,
    smoother_right: GainSmoother,
    output_trim_linear: f32,
    slope_factor: f32,
    telemetry: DynamicDeboomShelfTelemetry,
}

impl DynamicDeboomShelfDsp {
    pub fn new(config: DynamicDeboomShelfConfig) -> Result<Self, DynamicDeboomShelfError> {
        config.validate()?;
        let mut instance = Self {
            config,
            detector_left: BiquadFilter::default(),
            detector_right: BiquadFilter::default(),
            shelf_left: BiquadFilter::default(),
            shelf_right: BiquadFilter::default(),
            envelope_left: EnvelopeFollower::default(),
            envelope_right: EnvelopeFollower::default(),
            smoother_left: GainSmoother::default(),
            smoother_right: GainSmoother::default(),
            output_trim_linear: 1.0,
            slope_factor: 0.0,
            telemetry: DynamicDeboomShelfTelemetry::default(),
        };
        instance.sync_derived_params();
        Ok(instance)
    }

    pub fn default_for_sample_rate(sample_rate: f32) -> Result<Self, DynamicDeboomShelfError> {
        let config = DynamicDeboomShelfConfig {
            sample_rate,
            ..DynamicDeboomShelfConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> DynamicDeboomShelfConfig {
        self.config
    }

    pub fn set_config(
        &mut self,
        config: DynamicDeboomShelfConfig,
    ) -> Result<(), DynamicDeboomShelfError> {
        config.validate()?;
        self.config = config;
        self.sync_derived_params();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.detector_left.reset();
        self.detector_right.reset();
        self.shelf_left.reset();
        self.shelf_right.reset();
        self.envelope_left.reset();
        self.envelope_right.reset();
        self.smoother_left.reset();
        self.smoother_right.reset();
        self.telemetry.reduction_db_left = 0.0;
        self.telemetry.reduction_db_right = 0.0;
        self.telemetry.envelope_db_left = MIN_ENV_DB;
        self.telemetry.envelope_db_right = MIN_ENV_DB;
        self.telemetry.last_fault_tripped = false;
        self.shelf_left.set_low_shelf(
            self.config.sample_rate,
            self.config.frequency_hz,
            self.config.q,
            0.0,
        );
        self.shelf_right.set_low_shelf(
            self.config.sample_rate,
            self.config.frequency_hz,
            self.config.q,
            0.0,
        );
    }

    pub fn telemetry(&self) -> DynamicDeboomShelfTelemetry {
        self.telemetry
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        if !left.is_finite() || !right.is_finite() {
            self.trip_fault();
            return (0.0, 0.0);
        }

        if self.config.bypass {
            self.telemetry.reduction_db_left = 0.0;
            self.telemetry.reduction_db_right = 0.0;
            self.telemetry.last_fault_tripped = false;
            return (flush_denormal(left), flush_denormal(right));
        }

        let safe_left = flush_denormal(left);
        let safe_right = flush_denormal(right);

        let sc_left = self.detector_left.process(safe_left);
        let sc_right = self.detector_right.process(safe_right);
        let env_left = self.envelope_left.process(sc_left);
        let env_right = self.envelope_right.process(sc_right);

        let env_db_left = linear_to_db_safe(env_left);
        let env_db_right = linear_to_db_safe(env_right);

        let raw_cut_left = self.compute_cut_db(env_db_left);
        let raw_cut_right = self.compute_cut_db(env_db_right);

        let linked_peak = if raw_cut_left > raw_cut_right {
            raw_cut_left
        } else {
            raw_cut_right
        };
        let target_cut_left = raw_cut_left + (linked_peak - raw_cut_left) * self.config.stereo_link;
        let target_cut_right =
            raw_cut_right + (linked_peak - raw_cut_right) * self.config.stereo_link;

        let cut_left = clamp_f32(
            self.smoother_left.process(target_cut_left),
            0.0,
            self.config.max_cut_db,
        );
        let cut_right = clamp_f32(
            self.smoother_right.process(target_cut_right),
            0.0,
            self.config.max_cut_db,
        );

        self.shelf_left.set_low_shelf(
            self.config.sample_rate,
            self.config.frequency_hz,
            self.config.q,
            -cut_left,
        );
        self.shelf_right.set_low_shelf(
            self.config.sample_rate,
            self.config.frequency_hz,
            self.config.q,
            -cut_right,
        );

        let wet_left = self.shelf_left.process(safe_left);
        let wet_right = self.shelf_right.process(safe_right);

        let mixed_left = safe_left + (wet_left - safe_left) * self.config.mix;
        let mixed_right = safe_right + (wet_right - safe_right) * self.config.mix;

        let out_left = flush_denormal(mixed_left * self.output_trim_linear);
        let out_right = flush_denormal(mixed_right * self.output_trim_linear);

        if !out_left.is_finite()
            || !out_right.is_finite()
            || self.detector_left.has_non_finite_state()
            || self.detector_right.has_non_finite_state()
            || self.shelf_left.has_non_finite_state()
            || self.shelf_right.has_non_finite_state()
            || !self.envelope_left.state.is_finite()
            || !self.envelope_right.state.is_finite()
            || !self.smoother_left.state.is_finite()
            || !self.smoother_right.state.is_finite()
        {
            self.trip_fault();
            return (0.0, 0.0);
        }

        self.telemetry.reduction_db_left = cut_left;
        self.telemetry.reduction_db_right = cut_right;
        self.telemetry.envelope_db_left = env_db_left;
        self.telemetry.envelope_db_right = env_db_right;
        self.telemetry.last_fault_tripped = false;

        (out_left, out_right)
    }

    pub fn process_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), DynamicDeboomShelfError> {
        if left.len() != right.len() {
            return Err(DynamicDeboomShelfError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_mono(&mut self, samples: &mut [f32]) {
        for sample in samples.iter_mut() {
            let (out_l, _) = self.process_sample(*sample, *sample);
            *sample = out_l;
        }
    }

    fn sync_derived_params(&mut self) {
        self.detector_left.set_bandpass(
            self.config.sample_rate,
            self.config.frequency_hz,
            self.config.q,
        );
        self.detector_right.set_bandpass(
            self.config.sample_rate,
            self.config.frequency_hz,
            self.config.q,
        );
        self.envelope_left.update_coeffs(
            self.config.sample_rate,
            self.config.attack_ms,
            self.config.release_ms,
        );
        self.envelope_right.update_coeffs(
            self.config.sample_rate,
            self.config.attack_ms,
            self.config.release_ms,
        );
        self.smoother_left
            .update_coeff(self.config.sample_rate, self.config.gain_smooth_ms);
        self.smoother_right
            .update_coeff(self.config.sample_rate, self.config.gain_smooth_ms);
        self.output_trim_linear = db_to_linear_f32(self.config.output_trim_db);
        self.slope_factor = 1.0 - (1.0 / self.config.ratio);
        self.shelf_left.set_low_shelf(
            self.config.sample_rate,
            self.config.frequency_hz,
            self.config.q,
            -clamp_f32(self.smoother_left.state, 0.0, self.config.max_cut_db),
        );
        self.shelf_right.set_low_shelf(
            self.config.sample_rate,
            self.config.frequency_hz,
            self.config.q,
            -clamp_f32(self.smoother_right.state, 0.0, self.config.max_cut_db),
        );
    }

    fn compute_cut_db(&self, env_db: f32) -> f32 {
        let excess = env_db - self.config.threshold_db;
        if excess <= 0.0 || self.config.max_cut_db <= 0.0 {
            return 0.0;
        }
        let raw = excess * self.slope_factor;
        clamp_f32(raw, 0.0, self.config.max_cut_db)
    }

    fn trip_fault(&mut self) {
        self.reset();
        self.telemetry.fault_count = self.telemetry.fault_count.saturating_add(1);
        self.telemetry.last_fault_tripped = true;
    }
}

fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn clamp_f32(value: f32, min_val: f32, max_val: f32) -> f32 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn time_ms_to_coeff(sample_rate: f32, time_ms: f32) -> f32 {
    let denom = (sample_rate as f64) * (time_ms as f64) * 0.001;
    if denom <= 0.0 {
        return 0.0;
    }
    let val = exp_f64(-1.0 / denom);
    clamp_f32(val as f32, 0.0, 0.999_999)
}

fn db_to_linear_f32(db: f32) -> f32 {
    pow10_f64((db as f64) * 0.05) as f32
}

fn linear_to_db_safe(linear: f32) -> f32 {
    if linear <= MIN_ENV_LINEAR || !linear.is_finite() {
        return MIN_ENV_DB;
    }
    let db = 20.0 * log10_f64(linear as f64);
    if db < (MIN_ENV_DB as f64) {
        MIN_ENV_DB
    } else {
        db as f32
    }
}

fn sqrt_f64(value: f64) -> f64 {
    if value <= 0.0 {
        return 0.0;
    }
    let mut x = value;
    if x < 1.0 {
        x = 1.0;
    }
    let mut i = 0;
    while i < 16 {
        x = 0.5 * (x + value / x);
        i += 1;
    }
    x
}

fn sin_cos_f64(radians: f64) -> (f64, f64) {
    let mut x = radians % TWO_PI_F64;
    if x > PI_F64 {
        x -= TWO_PI_F64;
    } else if x < -PI_F64 {
        x += TWO_PI_F64;
    }

    let mut flip_cos = false;
    if x > PI_F64 * 0.5 {
        x = PI_F64 - x;
        flip_cos = true;
    } else if x < -PI_F64 * 0.5 {
        x = -PI_F64 - x;
        flip_cos = true;
    }

    let x2 = x * x;
    let sin_val = x
        * (1.0
            + x2 * (-1.0 / 6.0
                + x2 * (1.0 / 120.0
                    + x2 * (-1.0 / 5_040.0 + x2 * (1.0 / 362_880.0 - x2 / 39_916_800.0)))));
    let mut cos_val = 1.0
        + x2 * (-0.5
            + x2 * (1.0 / 24.0
                + x2 * (-1.0 / 720.0
                    + x2 * (1.0 / 40_320.0 + x2 * (-1.0 / 3_628_800.0 + x2 / 479_001_600.0)))));
    if flip_cos {
        cos_val = -cos_val;
    }
    (sin_val, cos_val)
}

fn exp_f64(value: f64) -> f64 {
    if value <= -700.0 {
        return 0.0;
    }
    if value >= 700.0 {
        return f64::MAX;
    }
    let k_float = value * INV_LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = value - (k as f64) * LN_2;

    let mut poly = 1.0;
    let mut term = 1.0;
    let mut n = 1;
    while n <= 12 {
        term *= r / (n as f64);
        poly += term;
        n += 1;
    }

    let bits = (((k + 1_023) as u64) & 0x7ff) << 52;
    poly * f64::from_bits(bits)
}

fn ln_f64(value: f64) -> f64 {
    if value <= 0.0 {
        return -700.0;
    }
    let bits = value.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1_023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1_023_u64 << 52);
    let m = f64::from_bits(mant_bits);
    let y = (m - 1.0) / (m + 1.0);
    let y2 = y * y;
    let mut series = 0.0;
    let mut power = y;
    let mut k = 1;
    while k <= 19 {
        series += power / (k as f64);
        power *= y2;
        k += 2;
    }
    (exp as f64) * LN_2 + 2.0 * series
}

fn pow10_f64(value: f64) -> f64 {
    exp_f64(value * LN_10)
}

fn log10_f64(value: f64) -> f64 {
    ln_f64(value) * INV_LN_10
}

#[cfg(test)]
mod tests;
