#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_FAST_ATTACK_MS: f32 = 0.05;
const MAX_FAST_ATTACK_MS: f32 = 20.0;
const MIN_FAST_RELEASE_MS: f32 = 1.0;
const MAX_FAST_RELEASE_MS: f32 = 200.0;
const MIN_SLOW_ATTACK_MS: f32 = 1.0;
const MAX_SLOW_ATTACK_MS: f32 = 200.0;
const MIN_SLOW_RELEASE_MS: f32 = 10.0;
const MAX_SLOW_RELEASE_MS: f32 = 2000.0;
const MIN_SENSITIVITY_DB: f32 = 3.0;
const MAX_SENSITIVITY_DB: f32 = 36.0;
const MIN_GAIN_SMOOTH_MS: f32 = 0.05;
const MAX_GAIN_SMOOTH_MS: f32 = 50.0;
const DETECTOR_FLOOR: f32 = 1e-5;
const ACTIVITY_GATE_THRESHOLD: f32 = 2e-5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidAttackGain,
    InvalidSustainGain,
    InvalidOutputGain,
    InvalidFastAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowAttackMs,
    InvalidSlowReleaseMs,
    EnvelopeOrderViolation,
    InvalidSensitivityDb,
    InvalidGainSmoothMs,
    InvalidMix,
    InvalidStereoLink,
    BufferLengthMismatch,
}

impl TransientShaperError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidAttackGain => "起音增益必须为有限数值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidSustainGain => "延音增益必须为有限数值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidOutputGain => "输出增益必须为有限数值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidFastAttackMs => {
                "快包络起音时间必须为有限数值且位于 0.05 ms 至 20.0 ms 之间"
            }
            Self::InvalidFastReleaseMs => {
                "快包络释放时间必须为有限数值且位于 1.0 ms 至 200.0 ms 之间"
            }
            Self::InvalidSlowAttackMs => {
                "慢包络起音时间必须为有限数值且位于 1.0 ms 至 200.0 ms 之间"
            }
            Self::InvalidSlowReleaseMs => {
                "慢包络释放时间必须为有限数值且位于 10.0 ms 至 2000.0 ms 之间"
            }
            Self::EnvelopeOrderViolation => "快包络时间常数必须严格小于对应的慢包络时间常数",
            Self::InvalidSensitivityDb => {
                "检测灵敏度范围必须为有限数值且位于 3.0 dB 至 36.0 dB 之间"
            }
            Self::InvalidGainSmoothMs => "增益平滑时间必须为有限数值且位于 0.05 ms 至 50.0 ms 之间",
            Self::InvalidMix => "干湿混合比例必须为有限数值且位于 0.0 至 1.0 之间",
            Self::InvalidStereoLink => "立体声链接系数必须为有限数值且位于 0.0 至 1.0 之间",
            Self::BufferLengthMismatch => "左右声道缓冲区长度必须一致",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperParams {
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub output_gain_db: f32,
    pub fast_attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_attack_ms: f32,
    pub slow_release_ms: f32,
    pub sensitivity_db: f32,
    pub gain_smooth_ms: f32,
    pub mix: f32,
    pub stereo_link: f32,
    pub soft_clip: bool,
}

impl Default for TransientShaperParams {
    fn default() -> Self {
        Self {
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            output_gain_db: 0.0,
            fast_attack_ms: 0.5,
            fast_release_ms: 15.0,
            slow_attack_ms: 15.0,
            slow_release_ms: 150.0,
            sensitivity_db: 12.0,
            gain_smooth_ms: 0.5,
            mix: 1.0,
            stereo_link: 1.0,
            soft_clip: false,
        }
    }
}

impl TransientShaperParams {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !in_range(self.attack_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidAttackGain);
        }
        if !in_range(self.sustain_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidSustainGain);
        }
        if !in_range(self.output_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidOutputGain);
        }
        if !in_range(self.fast_attack_ms, MIN_FAST_ATTACK_MS, MAX_FAST_ATTACK_MS) {
            return Err(TransientShaperError::InvalidFastAttackMs);
        }
        if !in_range(
            self.fast_release_ms,
            MIN_FAST_RELEASE_MS,
            MAX_FAST_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidFastReleaseMs);
        }
        if !in_range(self.slow_attack_ms, MIN_SLOW_ATTACK_MS, MAX_SLOW_ATTACK_MS) {
            return Err(TransientShaperError::InvalidSlowAttackMs);
        }
        if !in_range(
            self.slow_release_ms,
            MIN_SLOW_RELEASE_MS,
            MAX_SLOW_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidSlowReleaseMs);
        }
        if self.fast_attack_ms >= self.slow_attack_ms
            || self.fast_release_ms >= self.slow_release_ms
        {
            return Err(TransientShaperError::EnvelopeOrderViolation);
        }
        if !in_range(self.sensitivity_db, MIN_SENSITIVITY_DB, MAX_SENSITIVITY_DB) {
            return Err(TransientShaperError::InvalidSensitivityDb);
        }
        if !in_range(self.gain_smooth_ms, MIN_GAIN_SMOOTH_MS, MAX_GAIN_SMOOTH_MS) {
            return Err(TransientShaperError::InvalidGainSmoothMs);
        }
        if !in_range(self.mix, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidMix);
        }
        if !in_range(self.stereo_link, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidStereoLink);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperSnapshot {
    pub env_fast_l: f32,
    pub env_slow_l: f32,
    pub env_fast_r: f32,
    pub env_slow_r: f32,
    pub attack_activity_l: f32,
    pub sustain_activity_l: f32,
    pub attack_activity_r: f32,
    pub sustain_activity_r: f32,
    pub gain_db_l: f32,
    pub gain_db_r: f32,
    pub peak_gain_reduction_db: f32,
    pub peak_gain_boost_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Coeffs {
    fast_attack: f32,
    fast_release: f32,
    slow_attack: f32,
    slow_release: f32,
    gain_smooth: f32,
    output_gain_lin: f32,
    inv_sensitivity_db: f32,
}

impl Coeffs {
    fn from_params(sample_rate_hz: f32, params: &TransientShaperParams) -> Self {
        Self {
            fast_attack: time_ms_to_coeff(params.fast_attack_ms, sample_rate_hz),
            fast_release: time_ms_to_coeff(params.fast_release_ms, sample_rate_hz),
            slow_attack: time_ms_to_coeff(params.slow_attack_ms, sample_rate_hz),
            slow_release: time_ms_to_coeff(params.slow_release_ms, sample_rate_hz),
            gain_smooth: time_ms_to_coeff(params.gain_smooth_ms, sample_rate_hz),
            output_gain_lin: db_to_linear(params.output_gain_db),
            inv_sensitivity_db: 1.0 / params.sensitivity_db,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct ChannelState {
    env_fast: f32,
    env_slow: f32,
    attack_activity: f32,
    sustain_activity: f32,
    gain_db: f32,
}

impl ChannelState {
    const fn new() -> Self {
        Self {
            env_fast: 0.0,
            env_slow: 0.0,
            attack_activity: 0.0,
            sustain_activity: 0.0,
            gain_db: 0.0,
        }
    }

    fn reset(&mut self) {
        *self = Self::new();
    }

    fn step(&mut self, detector: f32, coeffs: &Coeffs, params: &TransientShaperParams) -> f32 {
        let fast_c = if detector > self.env_fast {
            coeffs.fast_attack
        } else {
            coeffs.fast_release
        };
        let slow_c = if detector > self.env_slow {
            coeffs.slow_attack
        } else {
            coeffs.slow_release
        };
        self.env_fast = fast_c * self.env_fast + (1.0 - fast_c) * detector;
        self.env_slow = slow_c * self.env_slow + (1.0 - slow_c) * detector;

        let target_gain_db =
            if self.env_fast < ACTIVITY_GATE_THRESHOLD && self.env_slow < ACTIVITY_GATE_THRESHOLD {
                self.attack_activity = 0.0;
                self.sustain_activity = 0.0;
                0.0
            } else {
                let fast_floor = self.env_fast.max(DETECTOR_FLOOR);
                let slow_floor = self.env_slow.max(DETECTOR_FLOOR);
                let delta_db = linear_to_db(fast_floor / slow_floor);
                if delta_db > 0.0 {
                    let atk = (delta_db * coeffs.inv_sensitivity_db).clamp(0.0, 1.0);
                    self.attack_activity = atk;
                    self.sustain_activity = 0.0;
                    params.attack_gain_db * atk
                } else {
                    let sus = (-delta_db * coeffs.inv_sensitivity_db).clamp(0.0, 1.0);
                    self.attack_activity = 0.0;
                    self.sustain_activity = sus;
                    params.sustain_gain_db * sus
                }
            };

        self.gain_db =
            coeffs.gain_smooth * self.gain_db + (1.0 - coeffs.gain_smooth) * target_gain_db;
        self.gain_db
    }
}

#[derive(Debug, Clone)]
pub struct TransientShaperDsp {
    sample_rate_hz: f32,
    params: TransientShaperParams,
    coeffs: Coeffs,
    left: ChannelState,
    right: ChannelState,
    peak_gain_reduction_db: f32,
    peak_gain_boost_db: f32,
}

impl TransientShaperDsp {
    pub fn new(
        sample_rate_hz: f32,
        params: TransientShaperParams,
    ) -> Result<Self, TransientShaperError> {
        validate_sample_rate(sample_rate_hz)?;
        params.validate()?;
        let coeffs = Coeffs::from_params(sample_rate_hz, &params);
        Ok(Self {
            sample_rate_hz,
            params,
            coeffs,
            left: ChannelState::new(),
            right: ChannelState::new(),
            peak_gain_reduction_db: 0.0,
            peak_gain_boost_db: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.peak_gain_reduction_db = 0.0;
        self.peak_gain_boost_db = 0.0;
    }

    pub fn reset_peak_meters(&mut self) {
        self.peak_gain_reduction_db = 0.0;
        self.peak_gain_boost_db = 0.0;
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: f32) -> Result<(), TransientShaperError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.coeffs = Coeffs::from_params(self.sample_rate_hz, &self.params);
        Ok(())
    }

    pub fn set_params(
        &mut self,
        params: TransientShaperParams,
    ) -> Result<(), TransientShaperError> {
        params.validate()?;
        self.params = params;
        self.coeffs = Coeffs::from_params(self.sample_rate_hz, &self.params);
        Ok(())
    }

    pub fn params(&self) -> TransientShaperParams {
        self.params
    }

    pub fn sample_rate_hz(&self) -> f32 {
        self.sample_rate_hz
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let gain_db = self.left.step(dry.abs(), &self.coeffs, &self.params);
        self.record_peak(gain_db);
        self.apply_gain_and_mix(dry, gain_db)
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let abs_l = dry_l.abs();
        let abs_r = dry_r.abs();
        let max_abs = abs_l.max(abs_r);
        let link = self.params.stereo_link;
        let det_l = link * max_abs + (1.0 - link) * abs_l;
        let det_r = link * max_abs + (1.0 - link) * abs_r;

        let gain_db_l = self.left.step(det_l, &self.coeffs, &self.params);
        let gain_db_r = self.right.step(det_r, &self.coeffs, &self.params);
        self.record_peak(gain_db_l);
        self.record_peak(gain_db_r);

        (
            self.apply_gain_and_mix(dry_l, gain_db_l),
            self.apply_gain_and_mix(dry_r, gain_db_r),
        )
    }

    pub fn process_mono_block(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_mono_sample(*sample);
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::BufferLengthMismatch);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_sample(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn snapshot(&self) -> TransientShaperSnapshot {
        TransientShaperSnapshot {
            env_fast_l: self.left.env_fast,
            env_slow_l: self.left.env_slow,
            env_fast_r: self.right.env_fast,
            env_slow_r: self.right.env_slow,
            attack_activity_l: self.left.attack_activity,
            sustain_activity_l: self.left.sustain_activity,
            attack_activity_r: self.right.attack_activity,
            sustain_activity_r: self.right.sustain_activity,
            gain_db_l: self.left.gain_db,
            gain_db_r: self.right.gain_db,
            peak_gain_reduction_db: self.peak_gain_reduction_db,
            peak_gain_boost_db: self.peak_gain_boost_db,
        }
    }

    fn record_peak(&mut self, gain_db: f32) {
        if gain_db < self.peak_gain_reduction_db {
            self.peak_gain_reduction_db = gain_db;
        }
        if gain_db > self.peak_gain_boost_db {
            self.peak_gain_boost_db = gain_db;
        }
    }

    fn apply_gain_and_mix(&self, dry: f32, gain_db: f32) -> f32 {
        let wet_raw = dry * db_to_linear(gain_db) * self.coeffs.output_gain_lin;
        let wet = if self.params.soft_clip {
            tanh_f32(wet_raw)
        } else {
            wet_raw
        };
        let mixed = dry * (1.0 - self.params.mix) + wet * self.params.mix;
        sanitize_sample(mixed)
    }
}

fn validate_sample_rate(sample_rate_hz: f32) -> Result<(), TransientShaperError> {
    if !in_range(sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
        return Err(TransientShaperError::InvalidSampleRate);
    }
    Ok(())
}

fn in_range(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn round_f64(x: f64) -> f64 {
    if x >= 0.0 {
        (x + 0.5) as i64 as f64
    } else {
        (x - 0.5) as i64 as f64
    }
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        if x > 0.0 {
            return f64::INFINITY;
        }
        return 0.0;
    }
    if x > 709.0 {
        return f64::INFINITY;
    }
    if x < -708.0 {
        return 0.0;
    }
    let kf = round_f64(x * core::f64::consts::LOG2_E);
    let r = x - kf * core::f64::consts::LN_2;
    let r2 = r * r;
    let poly = 1.0
        + r
        + r2 * (0.5
            + r * (1.0 / 6.0
                + r * (1.0 / 24.0
                    + r * (1.0 / 120.0
                        + r * (1.0 / 720.0 + r * (1.0 / 5040.0 + r * (1.0 / 40320.0)))))));
    let k = kf as i64;
    let bits = ((k + 1023) as u64) << 52;
    poly * f64::from_bits(bits)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -1000.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i32;
    if exp_raw == 0 {
        return -1000.0;
    }
    let mut exp = exp_raw - 1023;
    let mant_bits = (bits & 0x000f_ffff_ffff_ffff) | (1023u64 << 52);
    let mut m = f64::from_bits(mant_bits);
    if m > core::f64::consts::SQRT_2 {
        m *= 0.5;
        exp += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let series = u
        * (2.0
            + u2 * (2.0 / 3.0
                + u2 * (2.0 / 5.0
                    + u2 * (2.0 / 7.0
                        + u2 * (2.0 / 9.0 + u2 * (2.0 / 11.0 + u2 * (2.0 / 13.0)))))));
    exp as f64 * core::f64::consts::LN_2 + series
}

fn db_to_linear(db: f32) -> f32 {
    let scale = core::f64::consts::LN_10 / 20.0;
    exp_f64(db as f64 * scale) as f32
}

fn linear_to_db(linear: f32) -> f32 {
    let clamped = if linear.is_finite() {
        linear.max(1e-12)
    } else {
        1e-12
    };
    let scale = 20.0 / core::f64::consts::LN_10;
    (ln_f64(clamped as f64) * scale) as f32
}

fn time_ms_to_coeff(ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = (ms as f64 * 0.001) * sample_rate_hz as f64;
    if tau_samples <= 1e-9 {
        return 0.0;
    }
    exp_f64(-1.0 / tau_samples) as f32
}

fn tanh_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return 0.0;
    }
    let mag = x.abs() as f64;
    if mag > 20.0 {
        return if x >= 0.0 { 1.0 } else { -1.0 };
    }
    let e = exp_f64(-2.0 * mag);
    let t = (1.0 - e) / (1.0 + e);
    if x >= 0.0 { t as f32 } else { -(t as f32) }
}

#[cfg(test)]
mod tests;
