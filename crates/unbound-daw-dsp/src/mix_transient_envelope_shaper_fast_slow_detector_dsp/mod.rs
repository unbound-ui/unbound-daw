#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f32::consts::LN_2;
use core::f32::consts::LN_10;
use core::f32::consts::LOG2_E;
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_GAIN_DB: f32 = -24.0;
const MAX_GAIN_DB: f32 = 24.0;
const MIN_FAST_ATTACK_MS: f32 = 0.05;
const MAX_FAST_ATTACK_MS: f32 = 50.0;
const MIN_FAST_RELEASE_MS: f32 = 5.0;
const MAX_FAST_RELEASE_MS: f32 = 500.0;
const MIN_SLOW_ATTACK_MS: f32 = 1.0;
const MAX_SLOW_ATTACK_MS: f32 = 300.0;
const MIN_SLOW_RELEASE_MS: f32 = 10.0;
const MAX_SLOW_RELEASE_MS: f32 = 2_000.0;
const MIN_SMOOTHING_MS: f32 = 0.05;
const MAX_SMOOTHING_MS: f32 = 50.0;
const MIN_SENSITIVITY: f32 = 0.1;
const MAX_SENSITIVITY: f32 = 10.0;
const MIN_SOFT_CLIP_THRESHOLD_DB: f32 = -12.0;
const MAX_SOFT_CLIP_THRESHOLD_DB: f32 = 0.0;
const DETECTOR_FLOOR: f32 = 1.0e-5;
const LINEAR_DB_FLOOR: f32 = 1.0e-12;
const DEFAULT_SAMPLE_RATE_HZ: f32 = 48_000.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TransientShaperError {
    InvalidSampleRate,
    InvalidAttackGain,
    InvalidSustainGain,
    InvalidFastAttackMs,
    InvalidFastReleaseMs,
    InvalidSlowAttackMs,
    InvalidSlowReleaseMs,
    InvalidEnvelopeOrder,
    InvalidGainSmoothingMs,
    InvalidSensitivity,
    InvalidOutputTrimDb,
    InvalidMix,
    InvalidSoftClipThresholdDb,
    InvalidStereoBufferLength,
    OddInterleavedBufferLength,
}

impl TransientShaperError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限值且位于 8000 Hz 至 384000 Hz 之间",
            Self::InvalidAttackGain => "瞬态起音增益必须为有限值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidSustainGain => "延音增益必须为有限值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidFastAttackMs => "快包络起音时间必须为有限值且位于 0.05 ms 至 50.0 ms 之间",
            Self::InvalidFastReleaseMs => {
                "快包络释放时间必须为有限值且位于 5.0 ms 至 500.0 ms 之间"
            }
            Self::InvalidSlowAttackMs => "慢包络起音时间必须为有限值且位于 1.0 ms 至 300.0 ms 之间",
            Self::InvalidSlowReleaseMs => {
                "慢包络释放时间必须为有限值且位于 10.0 ms 至 2000.0 ms 之间"
            }
            Self::InvalidEnvelopeOrder => {
                "慢包络起音时间必须大于快包络起音时间，且慢包络释放时间不得小于快包络释放时间"
            }
            Self::InvalidGainSmoothingMs => {
                "增益平滑时间必须为有限值且位于 0.05 ms 至 50.0 ms 之间"
            }
            Self::InvalidSensitivity => "检测灵敏度必须为有限值且位于 0.1 至 10.0 之间",
            Self::InvalidOutputTrimDb => "输出微调增益必须为有限值且位于 -24.0 dB 至 24.0 dB 之间",
            Self::InvalidMix => "干湿混合比例必须为有限值且位于 0.0 至 1.0 之间",
            Self::InvalidSoftClipThresholdDb => {
                "软削波门限必须为有限值且位于 -12.0 dB 至 0.0 dB 之间"
            }
            Self::InvalidStereoBufferLength => "左右声道缓冲区长度必须一致",
            Self::OddInterleavedBufferLength => "交错立体声缓冲区长度必须为偶数",
        }
    }
}

impl fmt::Display for TransientShaperError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for TransientShaperError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum DetectorLinkMode {
    #[default]
    StereoLinkedMax,
    StereoLinkedAverage,
    DualMono,
    MidSide,
}

impl DetectorLinkMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StereoLinkedMax => "立体声峰值联动",
            Self::StereoLinkedAverage => "立体声均值联动",
            Self::DualMono => "双单声道独立",
            Self::MidSide => "中侧独立",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum RectifierMode {
    #[default]
    Peak,
    Rms,
}

impl RectifierMode {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Peak => "峰值检波",
            Self::Rms => "均方根检波",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TransientShaperConfig {
    pub sample_rate_hz: f32,
    pub attack_gain_db: f32,
    pub sustain_gain_db: f32,
    pub fast_attack_ms: f32,
    pub fast_release_ms: f32,
    pub slow_attack_ms: f32,
    pub slow_release_ms: f32,
    pub gain_smoothing_ms: f32,
    pub sensitivity: f32,
    pub output_trim_db: f32,
    pub mix: f32,
    pub soft_clip_enabled: bool,
    pub soft_clip_threshold_db: f32,
    pub link_mode: DetectorLinkMode,
    pub rectifier_mode: RectifierMode,
    pub bypassed: bool,
}

impl Default for TransientShaperConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            attack_gain_db: 0.0,
            sustain_gain_db: 0.0,
            fast_attack_ms: 1.0,
            fast_release_ms: 40.0,
            slow_attack_ms: 25.0,
            slow_release_ms: 220.0,
            gain_smoothing_ms: 1.5,
            sensitivity: 1.0,
            output_trim_db: 0.0,
            mix: 1.0,
            soft_clip_enabled: true,
            soft_clip_threshold_db: -1.0,
            link_mode: DetectorLinkMode::StereoLinkedMax,
            rectifier_mode: RectifierMode::Peak,
            bypassed: false,
        }
    }
}

impl TransientShaperConfig {
    pub fn validate(&self) -> Result<(), TransientShaperError> {
        if !in_range_finite(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(TransientShaperError::InvalidSampleRate);
        }
        if !in_range_finite(self.attack_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidAttackGain);
        }
        if !in_range_finite(self.sustain_gain_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidSustainGain);
        }
        if !in_range_finite(self.fast_attack_ms, MIN_FAST_ATTACK_MS, MAX_FAST_ATTACK_MS) {
            return Err(TransientShaperError::InvalidFastAttackMs);
        }
        if !in_range_finite(
            self.fast_release_ms,
            MIN_FAST_RELEASE_MS,
            MAX_FAST_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidFastReleaseMs);
        }
        if !in_range_finite(self.slow_attack_ms, MIN_SLOW_ATTACK_MS, MAX_SLOW_ATTACK_MS) {
            return Err(TransientShaperError::InvalidSlowAttackMs);
        }
        if !in_range_finite(
            self.slow_release_ms,
            MIN_SLOW_RELEASE_MS,
            MAX_SLOW_RELEASE_MS,
        ) {
            return Err(TransientShaperError::InvalidSlowReleaseMs);
        }
        if self.slow_attack_ms <= self.fast_attack_ms || self.slow_release_ms < self.fast_release_ms
        {
            return Err(TransientShaperError::InvalidEnvelopeOrder);
        }
        if !in_range_finite(self.gain_smoothing_ms, MIN_SMOOTHING_MS, MAX_SMOOTHING_MS) {
            return Err(TransientShaperError::InvalidGainSmoothingMs);
        }
        if !in_range_finite(self.sensitivity, MIN_SENSITIVITY, MAX_SENSITIVITY) {
            return Err(TransientShaperError::InvalidSensitivity);
        }
        if !in_range_finite(self.output_trim_db, MIN_GAIN_DB, MAX_GAIN_DB) {
            return Err(TransientShaperError::InvalidOutputTrimDb);
        }
        if !in_range_finite(self.mix, 0.0, 1.0) {
            return Err(TransientShaperError::InvalidMix);
        }
        if !in_range_finite(
            self.soft_clip_threshold_db,
            MIN_SOFT_CLIP_THRESHOLD_DB,
            MAX_SOFT_CLIP_THRESHOLD_DB,
        ) {
            return Err(TransientShaperError::InvalidSoftClipThresholdDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TransientShaperTelemetry {
    pub fast_envelope_left: f32,
    pub fast_envelope_right: f32,
    pub slow_envelope_left: f32,
    pub slow_envelope_right: f32,
    pub attack_delta_left: f32,
    pub attack_delta_right: f32,
    pub sustain_delta_left: f32,
    pub sustain_delta_right: f32,
    pub applied_gain_db_left: f32,
    pub applied_gain_db_right: f32,
    pub peak_input_linear: f32,
    pub peak_output_linear: f32,
    pub non_finite_samples_sanitized: u64,
    pub soft_clip_engagements: u64,
    pub processed_frames: u64,
}

#[derive(Clone, Copy, Debug, Default)]
struct EnvelopeFollowerState {
    fast: f32,
    slow: f32,
    smoothed_gain_db: f32,
    last_attack_delta: f32,
    last_sustain_delta: f32,
}

impl EnvelopeFollowerState {
    fn reset(&mut self) {
        self.fast = 0.0;
        self.slow = 0.0;
        self.smoothed_gain_db = 0.0;
        self.last_attack_delta = 0.0;
        self.last_sustain_delta = 0.0;
    }
}

#[derive(Clone, Copy, Debug)]
struct DerivedCoefficients {
    fast_attack: f32,
    fast_release: f32,
    slow_attack: f32,
    slow_release: f32,
    gain_smooth: f32,
    output_trim_linear: f32,
    soft_clip_threshold_linear: f32,
}

impl DerivedCoefficients {
    fn from_config(config: &TransientShaperConfig) -> Self {
        Self {
            fast_attack: one_pole_coeff(config.fast_attack_ms, config.sample_rate_hz),
            fast_release: one_pole_coeff(config.fast_release_ms, config.sample_rate_hz),
            slow_attack: one_pole_coeff(config.slow_attack_ms, config.sample_rate_hz),
            slow_release: one_pole_coeff(config.slow_release_ms, config.sample_rate_hz),
            gain_smooth: one_pole_coeff(config.gain_smoothing_ms, config.sample_rate_hz),
            output_trim_linear: db_to_linear(config.output_trim_db),
            soft_clip_threshold_linear: db_to_linear(config.soft_clip_threshold_db),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TransientShaperDsp {
    config: TransientShaperConfig,
    coeffs: DerivedCoefficients,
    left_state: EnvelopeFollowerState,
    right_state: EnvelopeFollowerState,
    peak_input_linear: f32,
    peak_output_linear: f32,
    non_finite_samples_sanitized: u64,
    soft_clip_engagements: u64,
    processed_frames: u64,
}

impl TransientShaperDsp {
    pub fn new(config: TransientShaperConfig) -> Result<Self, TransientShaperError> {
        config.validate()?;
        let coeffs = DerivedCoefficients::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            left_state: EnvelopeFollowerState::default(),
            right_state: EnvelopeFollowerState::default(),
            peak_input_linear: 0.0,
            peak_output_linear: 0.0,
            non_finite_samples_sanitized: 0,
            soft_clip_engagements: 0,
            processed_frames: 0,
        })
    }

    pub fn default_at_sample_rate(sample_rate_hz: f32) -> Result<Self, TransientShaperError> {
        let config = TransientShaperConfig {
            sample_rate_hz,
            ..TransientShaperConfig::default()
        };
        Self::new(config)
    }

    pub fn config(&self) -> &TransientShaperConfig {
        &self.config
    }

    pub fn set_config(
        &mut self,
        config: TransientShaperConfig,
    ) -> Result<(), TransientShaperError> {
        config.validate()?;
        self.coeffs = DerivedCoefficients::from_config(&config);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left_state.reset();
        self.right_state.reset();
        self.reset_meters();
    }

    pub fn reset_meters(&mut self) {
        self.peak_input_linear = 0.0;
        self.peak_output_linear = 0.0;
        self.non_finite_samples_sanitized = 0;
        self.soft_clip_engagements = 0;
        self.processed_frames = 0;
    }

    pub fn telemetry(&self) -> TransientShaperTelemetry {
        TransientShaperTelemetry {
            fast_envelope_left: self.left_state.fast,
            fast_envelope_right: self.right_state.fast,
            slow_envelope_left: self.left_state.slow,
            slow_envelope_right: self.right_state.slow,
            attack_delta_left: self.left_state.last_attack_delta,
            attack_delta_right: self.right_state.last_attack_delta,
            sustain_delta_left: self.left_state.last_sustain_delta,
            sustain_delta_right: self.right_state.last_sustain_delta,
            applied_gain_db_left: self.left_state.smoothed_gain_db,
            applied_gain_db_right: self.right_state.smoothed_gain_db,
            peak_input_linear: self.peak_input_linear,
            peak_output_linear: self.peak_output_linear,
            non_finite_samples_sanitized: self.non_finite_samples_sanitized,
            soft_clip_engagements: self.soft_clip_engagements,
            processed_frames: self.processed_frames,
        }
    }

    pub fn process_sample(&mut self, sample: f32) -> f32 {
        let (dry, sanitized) = sanitize_sample(sample);
        if sanitized {
            self.non_finite_samples_sanitized = self.non_finite_samples_sanitized.saturating_add(1);
        }
        let abs_in = dry.abs();
        if abs_in > self.peak_input_linear {
            self.peak_input_linear = abs_in;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypassed {
            if abs_in > self.peak_output_linear {
                self.peak_output_linear = abs_in;
            }
            return dry;
        }

        let level = self.rectify(dry);
        let gain_db =
            update_detector_state(&mut self.left_state, level, &self.config, &self.coeffs);
        self.right_state = self.left_state;

        let wet = self.apply_gain_and_clip(dry, gain_db);
        let out = dry + (wet - dry) * self.config.mix;
        let (clean_out, out_sanitized) = sanitize_sample(out);
        if out_sanitized {
            self.non_finite_samples_sanitized = self.non_finite_samples_sanitized.saturating_add(1);
        }
        let abs_out = clean_out.abs();
        if abs_out > self.peak_output_linear {
            self.peak_output_linear = abs_out;
        }
        clean_out
    }

    pub fn process_stereo_frame(&mut self, left: f32, right: f32) -> (f32, f32) {
        let (dry_l, san_l) = sanitize_sample(left);
        let (dry_r, san_r) = sanitize_sample(right);
        if san_l {
            self.non_finite_samples_sanitized = self.non_finite_samples_sanitized.saturating_add(1);
        }
        if san_r {
            self.non_finite_samples_sanitized = self.non_finite_samples_sanitized.saturating_add(1);
        }
        let in_peak = dry_l.abs().max(dry_r.abs());
        if in_peak > self.peak_input_linear {
            self.peak_input_linear = in_peak;
        }
        self.processed_frames = self.processed_frames.saturating_add(1);

        if self.config.bypassed {
            if in_peak > self.peak_output_linear {
                self.peak_output_linear = in_peak;
            }
            return (dry_l, dry_r);
        }

        let (raw_l, raw_r) = match self.config.link_mode {
            DetectorLinkMode::StereoLinkedMax => {
                let det = self.rectify(dry_l).max(self.rectify(dry_r));
                let gain_db =
                    update_detector_state(&mut self.left_state, det, &self.config, &self.coeffs);
                self.right_state = self.left_state;
                (
                    self.apply_gain_and_clip(dry_l, gain_db),
                    self.apply_gain_and_clip(dry_r, gain_db),
                )
            }
            DetectorLinkMode::StereoLinkedAverage => {
                let det = 0.5 * (self.rectify(dry_l) + self.rectify(dry_r));
                let gain_db =
                    update_detector_state(&mut self.left_state, det, &self.config, &self.coeffs);
                self.right_state = self.left_state;
                (
                    self.apply_gain_and_clip(dry_l, gain_db),
                    self.apply_gain_and_clip(dry_r, gain_db),
                )
            }
            DetectorLinkMode::DualMono => {
                let det_l = self.rectify(dry_l);
                let det_r = self.rectify(dry_r);
                let gain_db_l =
                    update_detector_state(&mut self.left_state, det_l, &self.config, &self.coeffs);
                let gain_db_r =
                    update_detector_state(&mut self.right_state, det_r, &self.config, &self.coeffs);
                (
                    self.apply_gain_and_clip(dry_l, gain_db_l),
                    self.apply_gain_and_clip(dry_r, gain_db_r),
                )
            }
            DetectorLinkMode::MidSide => {
                let mid = 0.5 * (dry_l + dry_r);
                let side = 0.5 * (dry_l - dry_r);
                let det_m = self.rectify(mid);
                let det_s = self.rectify(side);
                let gain_db_m =
                    update_detector_state(&mut self.left_state, det_m, &self.config, &self.coeffs);
                let gain_db_s =
                    update_detector_state(&mut self.right_state, det_s, &self.config, &self.coeffs);
                let shaped_m = self.apply_gain_and_clip(mid, gain_db_m);
                let shaped_s = self.apply_gain_and_clip(side, gain_db_s);
                (shaped_m + shaped_s, shaped_m - shaped_s)
            }
        };

        let mix = self.config.mix;
        let (out_l, out_san_l) = sanitize_sample(dry_l + (raw_l - dry_l) * mix);
        let (out_r, out_san_r) = sanitize_sample(dry_r + (raw_r - dry_r) * mix);
        if out_san_l {
            self.non_finite_samples_sanitized = self.non_finite_samples_sanitized.saturating_add(1);
        }
        if out_san_r {
            self.non_finite_samples_sanitized = self.non_finite_samples_sanitized.saturating_add(1);
        }
        let out_peak = out_l.abs().max(out_r.abs());
        if out_peak > self.peak_output_linear {
            self.peak_output_linear = out_peak;
        }
        (out_l, out_r)
    }

    pub fn process_mono_in_place(&mut self, buffer: &mut [f32]) {
        for sample in buffer.iter_mut() {
            *sample = self.process_sample(*sample);
        }
    }

    pub fn process_stereo_in_place(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if left.len() != right.len() {
            return Err(TransientShaperError::InvalidStereoBufferLength);
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let (out_l, out_r) = self.process_stereo_frame(*l, *r);
            *l = out_l;
            *r = out_r;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo_in_place(
        &mut self,
        buffer: &mut [f32],
    ) -> Result<(), TransientShaperError> {
        if !buffer.len().is_multiple_of(2) {
            return Err(TransientShaperError::OddInterleavedBufferLength);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            let (out_l, out_r) = self.process_stereo_frame(buffer[idx], buffer[idx + 1]);
            buffer[idx] = out_l;
            buffer[idx + 1] = out_r;
            idx += 2;
        }
        Ok(())
    }

    pub fn compute_db_from_linear(linear: f32) -> f32 {
        linear_to_db(linear)
    }

    pub fn compute_linear_from_db(db: f32) -> f32 {
        db_to_linear(db)
    }

    fn rectify(&self, sample: f32) -> f32 {
        match self.config.rectifier_mode {
            RectifierMode::Peak => sample.abs(),
            RectifierMode::Rms => fast_sqrt_f32(sample * sample),
        }
    }

    fn apply_gain_and_clip(&mut self, sample: f32, gain_db: f32) -> f32 {
        let gained = sample * db_to_linear(gain_db) * self.coeffs.output_trim_linear;
        if self.config.soft_clip_enabled {
            let (clipped, engaged) = soft_clip(gained, self.coeffs.soft_clip_threshold_linear);
            if engaged {
                self.soft_clip_engagements = self.soft_clip_engagements.saturating_add(1);
            }
            clipped
        } else {
            gained
        }
    }
}

fn update_detector_state(
    state: &mut EnvelopeFollowerState,
    input_level: f32,
    config: &TransientShaperConfig,
    coeffs: &DerivedCoefficients,
) -> f32 {
    let fast_coeff = if input_level > state.fast {
        coeffs.fast_attack
    } else {
        coeffs.fast_release
    };
    state.fast += fast_coeff * (input_level - state.fast);

    let slow_coeff = if input_level > state.slow {
        coeffs.slow_attack
    } else {
        coeffs.slow_release
    };
    state.slow += slow_coeff * (input_level - state.slow);

    let denom = state.slow.max(state.fast) + DETECTOR_FLOOR;
    let raw_diff = state.fast - state.slow;
    let attack_delta = ((raw_diff / denom) * config.sensitivity).clamp(0.0, 1.0);
    let sustain_delta = ((-raw_diff / denom) * config.sensitivity).clamp(0.0, 1.0);

    state.last_attack_delta = attack_delta;
    state.last_sustain_delta = sustain_delta;

    let target_gain_db = (attack_delta * config.attack_gain_db
        + sustain_delta * config.sustain_gain_db)
        .clamp(MIN_GAIN_DB, MAX_GAIN_DB);

    state.smoothed_gain_db += coeffs.gain_smooth * (target_gain_db - state.smoothed_gain_db);
    state.smoothed_gain_db
}

fn in_range_finite(value: f32, min: f32, max: f32) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn sanitize_sample(sample: f32) -> (f32, bool) {
    if sample.is_finite() {
        (sample, false)
    } else {
        (0.0, true)
    }
}

fn one_pole_coeff(time_ms: f32, sample_rate_hz: f32) -> f32 {
    let denom = time_ms * sample_rate_hz;
    if !denom.is_finite() || denom <= 0.0 {
        return 1.0;
    }
    let exponent = -1_000.0 / denom;
    (1.0 - fast_exp_f32(exponent)).clamp(0.0, 1.0)
}

fn db_to_linear(db: f32) -> f32 {
    if !db.is_finite() {
        return 1.0;
    }
    let clamped = db.clamp(-120.0, 48.0);
    fast_exp_f32(clamped * (LN_10 * 0.05))
}

fn linear_to_db(linear: f32) -> f32 {
    let safe = if linear.is_finite() && linear > LINEAR_DB_FLOOR {
        linear
    } else {
        LINEAR_DB_FLOOR
    };
    20.0 * fast_ln_f32(safe) / LN_10
}

fn fast_exp_f32(x: f32) -> f32 {
    if !x.is_finite() {
        return if x > 0.0 { f32::MAX } else { 0.0 };
    }
    if x <= -87.0 {
        return 0.0;
    }
    if x >= 88.0 {
        return f32::MAX;
    }
    let scaled = x * LOG2_E;
    let k = round_to_i32(scaled);
    let r = x - (k as f32) * LN_2;
    let r2 = r * r;
    let r3 = r2 * r;
    let r4 = r2 * r2;
    let r5 = r4 * r;
    let exp_r = 1.0 + r + 0.5 * r2 + r3 * (1.0 / 6.0) + r4 * (1.0 / 24.0) + r5 * (1.0 / 120.0);
    ldexp_f32(exp_r, k)
}

fn round_to_i32(x: f32) -> i32 {
    if x >= 0.0 {
        (x + 0.5) as i32
    } else {
        (x - 0.5) as i32
    }
}

fn ldexp_f32(mut value: f32, mut exp: i32) -> f32 {
    if exp == 0 || value == 0.0 {
        return value;
    }
    while exp > 0 {
        let step = if exp > 126 { 126 } else { exp };
        let bits = ((step + 127) as u32) << 23;
        value *= f32::from_bits(bits);
        exp -= step;
    }
    while exp < 0 {
        let step = if exp < -126 { -126 } else { exp };
        let bits = ((step + 127) as u32) << 23;
        value *= f32::from_bits(bits);
        exp -= step;
    }
    value
}

fn fast_ln_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return -240.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 23) & 0xFF) as i32 - 127;
    let mant_bits = (bits & 0x007F_FFFF) | 0x3F80_0000;
    let m = f32::from_bits(mant_bits);
    let (norm_m, adj_exp) = if m > 1.414_213_5 {
        (m * 0.5, exp + 1)
    } else {
        (m, exp)
    };
    let u = (norm_m - 1.0) / (norm_m + 1.0);
    let u2 = u * u;
    let series = u * (1.0 + u2 * (1.0 / 3.0 + u2 * (1.0 / 5.0 + u2 * (1.0 / 7.0))));
    (adj_exp as f32) * LN_2 + 2.0 * series
}

fn fast_sqrt_f32(x: f32) -> f32 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let guess_bits = (x.to_bits() >> 1) + 0x1FC0_0000;
    let mut y = f32::from_bits(guess_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn soft_clip(sample: f32, threshold: f32) -> (f32, bool) {
    let abs_s = sample.abs();
    if abs_s <= threshold {
        return (sample, false);
    }
    let sign = if sample < 0.0 { -1.0 } else { 1.0 };
    let headroom = (1.0 - threshold).max(1.0e-4);
    let excess = (abs_s - threshold) / headroom;
    let shaped = pade_tanh_positive(excess);
    (sign * (threshold + headroom * shaped), true)
}

fn pade_tanh_positive(x: f32) -> f32 {
    if x >= 3.0 {
        return 1.0;
    }
    let x2 = x * x;
    (x * (27.0 + x2)) / (27.0 + 9.0 * x2)
}

#[cfg(test)]
mod tests;
