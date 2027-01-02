#![cfg_attr(not(test), no_std)]

use core::f32::consts::{LN_2, LOG2_E};
use core::fmt;

#[cfg(test)]
mod tests;

const ENVELOPE_FLOOR_LINEAR: f32 = 1.0e-7;
const DB_PER_LOG2: f32 = 6.020_599_8;
const LOG2_PER_DB: f32 = 0.166_096_4;
const SOFT_CLIP_KNEE_RATIO: f32 = 0.75;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidFastAttackMs,
    InvalidSlowAttackMs,
    InvalidAttackOrder,
    InvalidAttackReleaseMs,
    InvalidSustainAttackMs,
    InvalidFastSustainReleaseMs,
    InvalidSlowSustainReleaseMs,
    InvalidSustainOrder,
    InvalidAttackGainDb,
    InvalidSustainGainDb,
    InvalidOutputGainDb,
    InvalidTransientSensitivityDb,
    InvalidSustainSensitivityDb,
    InvalidDetectorFloorDb,
    InvalidGainSmoothMs,
    InvalidStereoLink,
    InvalidDryWetMix,
    InvalidSoftClipCeilingDb,
    StereoBufferLengthMismatch,
}

impl TransientShaperError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 至 384000 Hz 之间",
            Self::InvalidFastAttackMs => "快包络起音时间必须为有限值且位于 0.05 至 100.0 ms 之间",
            Self::InvalidSlowAttackMs => "慢包络起音时间必须为有限值且位于 0.5 至 500.0 ms 之间",
            Self::InvalidAttackOrder => "快包络起音时间必须严格小于慢包络起音时间",
            Self::InvalidAttackReleaseMs => {
                "起音检测器释放时间必须为有限值且位于 5.0 至 2000.0 ms 之间"
            }
            Self::InvalidSustainAttackMs => {
                "延音检测器起音时间必须为有限值且位于 0.05 至 50.0 ms 之间"
            }
            Self::InvalidFastSustainReleaseMs => {
                "快延音包络释放时间必须为有限值且位于 2.0 至 500.0 ms 之间"
            }
            Self::InvalidSlowSustainReleaseMs => {
                "慢延音包络释放时间必须为有限值且位于 20.0 至 5000.0 ms 之间"
            }
            Self::InvalidSustainOrder => "快延音包络释放时间必须严格小于慢延音包络释放时间",
            Self::InvalidAttackGainDb => "起音增益必须为有限值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidSustainGainDb => "延音增益必须为有限值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidOutputGainDb => "输出增益必须为有限值且位于 -24.0 至 24.0 dB 之间",
            Self::InvalidTransientSensitivityDb => {
                "瞬态灵敏度基准必须为有限值且位于 1.0 至 48.0 dB 之间"
            }
            Self::InvalidSustainSensitivityDb => {
                "延音灵敏度基准必须为有限值且位于 1.0 至 48.0 dB 之间"
            }
            Self::InvalidDetectorFloorDb => {
                "检测器底噪阈值必须为有限值且位于 -120.0 至 -20.0 dB 之间"
            }
            Self::InvalidGainSmoothMs => "增益平滑时间必须为有限值且位于 0.0 至 50.0 ms 之间",
            Self::InvalidStereoLink => "立体声联动系数必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidDryWetMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidSoftClipCeilingDb => "软限幅上限必须为有限值且位于 -12.0 至 0.0 dB 之间",
            Self::StereoBufferLengthMismatch => "立体声左右声道缓冲区长度不一致",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientShaperConfig {
    pub sample_rate_hz: f32,
    pub fast_attack_ms: f32,
    pub slow_attack_ms: f32,
    pub attack_release_ms: f32,
    pub sustain_attack_ms: f32,
    pub fast_sustain_release_ms: f32,
    pub slow_sustain_release_ms: f32,
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub output_gain_db: f32,
    pub transient_sensitivity_db: f32,
    pub sustain_sensitivity_db: f32,
    pub detector_floor_db: f32,
    pub gain_smooth_ms: f32,
    pub stereo_link: f32,
    pub dry_wet_mix: f32,
    pub soft_clip_enabled: bool,
    pub soft_clip_ceiling_db: f32,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            fast_attack_ms: 1.0,
            slow_attack_ms: 15.0,
            attack_release_ms: 80.0,
            sustain_attack_ms: 1.0,
            fast_sustain_release_ms: 20.0,
            slow_sustain_release_ms: 250.0,
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            output_gain_db: 0.0,
            transient_sensitivity_db: 12.0,
            sustain_sensitivity_db: 12.0,
            detector_floor_db: -80.0,
            gain_smooth_ms: 2.0,
            stereo_link: 1.0,
            dry_wet_mix: 1.0,
            soft_clip_enabled: true,
            soft_clip_ceiling_db: -0.3,
        }
    }
}

impl TransientShaperConfig {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !in_finite_range(self.sample_rate_hz, 8_000.0, 384_000.0) {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        if !in_finite_range(self.fast_attack_ms, 0.05, 100.0) {
            return Err(TransientShaperError::InvalidFastAttackMs);
        }
        if !in_finite_range(self.slow_attack_ms, 0.5, 500.0) {
            return Err(TransientShaperError::InvalidSlowAttackMs);
        }
        if self.fast_attack_ms >= self.slow_attack_ms {
            return Err(TransientShaperError::InvalidAttackOrder);
        }
        if !in_finite_range(self.attack_release_ms, 5.0, 2_000.0) {
            return Err(TransientShaperError::InvalidAttackReleaseMs);
        }
        if !in_finite_range(self.sustain_attack_ms, 0.05, 50.0) {
            return Err(TransientShaperError::InvalidSustainAttackMs);
        }
        if !in_finite_range(self.fast_sustain_release_ms, 2.0, 500.0) {
            return Err(TransientShaperError::InvalidFastSustainReleaseMs);
        }
        if !in_finite_range(self.slow_sustain_release_ms, 20.0, 5_000.0) {
            return Err(TransientShaperError::InvalidSlowSustainReleaseMs);
        }
        if self.fast_sustain_release_ms >= self.slow_sustain_release_ms {
            return Err(TransientShaperError::InvalidSustainOrder);
        }
        if !in_finite_range(self.attack_gain_db, -24.0, 24.0) {
            return Err(TransientShaperError::InvalidAttackGainDb);
        }
        if !in_finite_range(self.sustain_gain_db, -24.0, 24.0) {
            return Err(TransientShaperError::InvalidSustainGainDb);
        }
        if !in_finite_range(self.output_gain_db, -24.0, 24.0) {
            return Err(TransientShaperError::InvalidOutputGainDb);
        }
        if !in_finite_range(self.transient_sensitivity_db, 1.0, 48.0) {
            return Err(TransientShaperError::InvalidTransientSensitivityDb);
        }
        if !in_finite_range(self.sustain_sensitivity_db, 1.0, 48.0) {
            return Err(TransientShaperError::InvalidSustainSensitivityDb);
        }
        if !in_finite_range(self.detector_floor_db, -120.0, -20.0) {
            return Err(TransientShaperError::InvalidDetectorFloorDb);
        }
        if !in_finite_range(self.gain_smooth_ms, 0.0, 50.0) {
            return Err(TransientShaperError::InvalidGainSmoothMs);
        }
        if !in_finite_range(self.stereo_link, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidStereoLink);
        }
        if !in_finite_range(self.dry_wet_mix, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidDryWetMix);
        }
        if !in_finite_range(self.soft_clip_ceiling_db, -12.0, 0.0) {
            return Err(TransientShaperError::InvalidSoftClipCeilingDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TransientShaperTelemetry {
    pub attack_diff_left_db: f32,
    pub attack_diff_right_db: f32,
    pub sustain_diff_left_db: f32,
    pub sustain_diff_right_db: f32,
    pub applied_gain_left_db: f32,
    pub applied_gain_right_db: f32,
    pub soft_clip_engaged: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct ChannelEnvelopeState {
    fast_attack_env: f32,
    slow_attack_env: f32,
    fast_sustain_env: f32,
    slow_sustain_env: f32,
    smoothed_gain_db: f32,
}

impl ChannelEnvelopeState {
    fn reset(&mut self) {
        self.fast_attack_env = 0.0;
        self.slow_attack_env = 0.0;
        self.fast_sustain_env = 0.0;
        self.slow_sustain_env = 0.0;
        self.smoothed_gain_db = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct DerivedCoefficients {
    fast_attack_coeff: f32,
    slow_attack_coeff: f32,
    attack_release_coeff: f32,
    sustain_attack_coeff: f32,
    fast_sustain_release_coeff: f32,
    slow_sustain_release_coeff: f32,
    gain_smooth_coeff: f32,
    detector_floor_linear: f32,
    soft_clip_ceiling_linear: f32,
}

impl DerivedCoefficients {
    fn from_config(config: &TransientShaperConfig) -> Self {
        let sr = config.sample_rate_hz;
        Self {
            fast_attack_coeff: smoothing_coeff(config.fast_attack_ms, sr),
            slow_attack_coeff: smoothing_coeff(config.slow_attack_ms, sr),
            attack_release_coeff: smoothing_coeff(config.attack_release_ms, sr),
            sustain_attack_coeff: smoothing_coeff(config.sustain_attack_ms, sr),
            fast_sustain_release_coeff: smoothing_coeff(config.fast_sustain_release_ms, sr),
            slow_sustain_release_coeff: smoothing_coeff(config.slow_sustain_release_ms, sr),
            gain_smooth_coeff: smoothing_coeff(config.gain_smooth_ms, sr),
            detector_floor_linear: db_to_linear(config.detector_floor_db)
                .max(ENVELOPE_FLOOR_LINEAR),
            soft_clip_ceiling_linear: db_to_linear(config.soft_clip_ceiling_db),
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct DualEnvelopeTransientShaper {
    config: TransientShaperConfig,
    coeffs: DerivedCoefficients,
    left_state: ChannelEnvelopeState,
    right_state: ChannelEnvelopeState,
    telemetry: TransientShaperTelemetry,
}

impl DualEnvelopeTransientShaper {
    pub fn new(config: TransientShaperConfig) -> Result<Self, TransientShaperError> {
        config.validate()?;
        let coeffs = DerivedCoefficients::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            left_state: ChannelEnvelopeState::default(),
            right_state: ChannelEnvelopeState::default(),
            telemetry: TransientShaperTelemetry::default(),
        })
    }

    pub fn config(&self) -> TransientShaperConfig {
        self.config
    }

    pub fn telemetry(&self) -> TransientShaperTelemetry {
        self.telemetry
    }

    pub fn update_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        self.config = config;
        self.coeffs = DerivedCoefficients::from_config(&config);
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_state.reset();
        self.right_state.reset();
        self.telemetry = TransientShaperTelemetry::default();
    }

    pub fn process_sample_mono(&mut self, input: f32) -> f32 {
        let dry = sanitize_sample(input);
        let detector_in = dry.abs();
        let (attack_diff_db, sustain_diff_db, applied_gain_db) = step_channel_detector(
            &mut self.left_state,
            detector_in,
            &self.config,
            &self.coeffs,
        );
        let (out, clipped) =
            apply_shaping_and_clip(dry, applied_gain_db, &self.config, &self.coeffs);
        self.telemetry = TransientShaperTelemetry {
            attack_diff_left_db: attack_diff_db,
            attack_diff_right_db: attack_diff_db,
            sustain_diff_left_db: sustain_diff_db,
            sustain_diff_right_db: sustain_diff_db,
            applied_gain_left_db: applied_gain_db,
            applied_gain_right_db: applied_gain_db,
            soft_clip_engaged: clipped,
        };
        out
    }

    pub fn process_frame_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let dry_l = sanitize_sample(left);
        let dry_r = sanitize_sample(right);
        let abs_l = dry_l.abs();
        let abs_r = dry_r.abs();
        let peak_lr = abs_l.max(abs_r);
        let link = self.config.stereo_link;
        let det_l = abs_l + link * (peak_lr - abs_l);
        let det_r = abs_r + link * (peak_lr - abs_r);

        let (attack_l, sustain_l, gain_l) =
            step_channel_detector(&mut self.left_state, det_l, &self.config, &self.coeffs);
        let (attack_r, sustain_r, gain_r) =
            step_channel_detector(&mut self.right_state, det_r, &self.config, &self.coeffs);

        let (out_l, clipped_l) = apply_shaping_and_clip(dry_l, gain_l, &self.config, &self.coeffs);
        let (out_r, clipped_r) = apply_shaping_and_clip(dry_r, gain_r, &self.config, &self.coeffs);

        self.telemetry = TransientShaperTelemetry {
            attack_diff_left_db: attack_l,
            attack_diff_right_db: attack_r,
            sustain_diff_left_db: sustain_l,
            sustain_diff_right_db: sustain_r,
            applied_gain_left_db: gain_l,
            applied_gain_right_db: gain_r,
            soft_clip_engaged: clipped_l || clipped_r,
        };

        (out_l, out_r)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) {
        let mut idx = 0usize;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample_mono(buffer[idx]);
            idx += 1;
        }
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::StereoBufferLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < left.len() {
            let (out_l, out_r) = self.process_frame_stereo(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(())
    }
}

fn step_channel_detector(
    state: &mut ChannelEnvelopeState,
    detector_in: f32,
    config: &TransientShaperConfig,
    coeffs: &DerivedCoefficients,
) -> (f32, f32, f32) {
    state.fast_attack_env = follow_envelope(
        state.fast_attack_env,
        detector_in,
        coeffs.fast_attack_coeff,
        coeffs.attack_release_coeff,
    );
    state.slow_attack_env = follow_envelope(
        state.slow_attack_env,
        detector_in,
        coeffs.slow_attack_coeff,
        coeffs.attack_release_coeff,
    );
    state.fast_sustain_env = follow_envelope(
        state.fast_sustain_env,
        detector_in,
        coeffs.sustain_attack_coeff,
        coeffs.fast_sustain_release_coeff,
    );
    state.slow_sustain_env = follow_envelope(
        state.slow_sustain_env,
        detector_in,
        coeffs.sustain_attack_coeff,
        coeffs.slow_sustain_release_coeff,
    );

    let floor = coeffs.detector_floor_linear;
    let attack_active = state.fast_attack_env > floor || state.slow_attack_env > floor;
    let sustain_active = state.fast_sustain_env > floor || state.slow_sustain_env > floor;

    let attack_diff_db = if attack_active {
        let fast_db = linear_to_db(state.fast_attack_env);
        let slow_db = linear_to_db(state.slow_attack_env);
        (fast_db - slow_db).max(0.0)
    } else {
        0.0
    };

    let sustain_diff_db = if sustain_active {
        let slow_db = linear_to_db(state.slow_sustain_env);
        let fast_db = linear_to_db(state.fast_sustain_env);
        (slow_db - fast_db).max(0.0)
    } else {
        0.0
    };

    let attack_norm = (attack_diff_db / config.transient_sensitivity_db).clamp(0.0, 1.0);
    let sustain_norm = (sustain_diff_db / config.sustain_sensitivity_db).clamp(0.0, 1.0);
    let target_shaping_db =
        config.attack_gain_db * attack_norm + config.sustain_gain_db * sustain_norm;

    state.smoothed_gain_db +=
        coeffs.gain_smooth_coeff * (target_shaping_db - state.smoothed_gain_db);
    (attack_diff_db, sustain_diff_db, state.smoothed_gain_db)
}

fn apply_shaping_and_clip(
    dry: f32,
    applied_gain_db: f32,
    config: &TransientShaperConfig,
    coeffs: &DerivedCoefficients,
) -> (f32, bool) {
    let total_gain_linear = db_to_linear(applied_gain_db + config.output_gain_db);
    let wet = dry * total_gain_linear;
    let mixed = dry + config.dry_wet_mix * (wet - dry);
    if !config.soft_clip_enabled {
        return (mixed, false);
    }
    soft_clip_sample(mixed, coeffs.soft_clip_ceiling_linear)
}

fn follow_envelope(prev: f32, input: f32, attack_coeff: f32, release_coeff: f32) -> f32 {
    let coeff = if input > prev {
        attack_coeff
    } else {
        release_coeff
    };
    let next = prev + coeff * (input - prev);
    if next < 1.0e-15 { 0.0 } else { next }
}

fn soft_clip_sample(sample: f32, ceiling: f32) -> (f32, bool) {
    let abs_x = sample.abs();
    let knee = ceiling * SOFT_CLIP_KNEE_RATIO;
    if abs_x <= knee {
        return (sample, false);
    }
    let headroom = (ceiling - knee).max(1.0e-6);
    let excess = (abs_x - knee) / headroom;
    let shaped = knee + headroom * fast_tanh_non_negative(excess);
    let signed = if sample < 0.0 { -shaped } else { shaped };
    (signed, true)
}

fn in_finite_range(value: f32, min_val: f32, max_val: f32) -> bool {
    value.is_finite() && value >= min_val && value <= max_val
}

fn sanitize_sample(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn smoothing_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 1.0e-6 {
        return 1.0;
    }
    (1.0 - fast_exp(-1.0 / tau_samples)).clamp(0.0, 1.0)
}

fn fast_log2(value: f32) -> f32 {
    let clamped = value.max(1.0e-12);
    let bits = clamped.to_bits();
    let exponent = (((bits >> 23) & 0xff) as i32) - 127;
    let mantissa_bits = (bits & 0x007f_ffff) | 0x3f80_0000;
    let m = f32::from_bits(mantissa_bits);
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let u3 = u * u2;
    let u5 = u3 * u2;
    let u7 = u5 * u2;
    let ln_m = 2.0 * (u + u3 * (1.0 / 3.0) + u5 * 0.2 + u7 * (1.0 / 7.0));
    (exponent as f32) + ln_m * LOG2_E
}

fn fast_exp2(value: f32) -> f32 {
    let clamped = value.clamp(-126.0, 126.0);
    let mut int_part = clamped as i32;
    if (int_part as f32) > clamped {
        int_part -= 1;
    }
    let frac = clamped - (int_part as f32);
    let z = frac * LN_2;
    let z2 = z * z;
    let z3 = z2 * z;
    let z4 = z2 * z2;
    let z5 = z4 * z;
    let z6 = z3 * z3;
    let pow2_frac = 1.0
        + z
        + z2 * 0.5
        + z3 * (1.0 / 6.0)
        + z4 * (1.0 / 24.0)
        + z5 * (1.0 / 120.0)
        + z6 * (1.0 / 720.0);
    let pow2_int = f32::from_bits(((int_part + 127) as u32) << 23);
    pow2_int * pow2_frac
}

fn fast_exp(value: f32) -> f32 {
    fast_exp2(value * LOG2_E)
}

fn fast_tanh_non_negative(value: f32) -> f32 {
    let clamped = value.max(0.0);
    if clamped >= 12.0 {
        return 1.0;
    }
    let e = fast_exp(-2.0 * clamped);
    (1.0 - e) / (1.0 + e)
}

fn linear_to_db(value: f32) -> f32 {
    DB_PER_LOG2 * fast_log2(value.max(ENVELOPE_FLOOR_LINEAR))
}

fn db_to_linear(db: f32) -> f32 {
    fast_exp2(db * LOG2_PER_DB)
}
