#![cfg_attr(not(test), no_std)]

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_TIME_MS: f64 = 0.05;
const MAX_TIME_MS: f64 = 5_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 2_000.0;
const MIN_RMS_WINDOW_MS: f64 = 0.5;
const MAX_RMS_WINDOW_MS: f64 = 1_000.0;
const MAX_CREST_COMPENSATION_DB: f64 = 12.0;
const MAX_KNEE_WIDTH_DB: f64 = 24.0;
const MIN_FLOOR_DB: f64 = -144.0;
const MAX_FLOOR_DB: f64 = -24.0;
const DEFAULT_FLOOR_DB: f64 = -120.0;
const EPSILON_LINEAR: f64 = 1.0e-12;
const LN_2: f64 = core::f64::consts::LN_2;
const INV_LN_2: f64 = core::f64::consts::LOG2_E;
const LN_10: f64 = core::f64::consts::LN_10;
const LN_10_OVER_20: f64 = LN_10 / 20.0;
const TWENTY_OVER_LN_10: f64 = 20.0 / LN_10;
const SQRT_2: f64 = core::f64::consts::SQRT_2;
const INV_SQRT_2: f64 = core::f64::consts::FRAC_1_SQRT_2;
const EXP_MAX_ARG: f64 = 700.0;
const EXP_MIN_ARG: f64 = -700.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
    Hybrid,
    PeakWeightedHybrid,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BallisticsCurve {
    Exponential,
    Linear,
    LogDomain,
    SmoothKnee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    Unlinked,
    MaxPeak,
    SumRms,
    Blend,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BallisticsError {
    InvalidSampleRate,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidHoldTime,
    InvalidRmsWindow,
    InvalidHybridBlend,
    InvalidStereoLink,
    InvalidAutoReleaseDepth,
    InvalidCrestCompensation,
    InvalidKneeWidth,
    InvalidFloorDb,
    InvalidInputSample,
    BufferLengthMismatch,
    EmptyBuffer,
}

impl BallisticsError {
    pub fn message(self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须在 8000 Hz 至 384000 Hz 之间",
            Self::InvalidAttackTime => "启动时间无效，必须在 0.05 ms 至 5000 ms 之间",
            Self::InvalidReleaseTime => "释放时间无效，必须在 0.05 ms 至 5000 ms 之间",
            Self::InvalidHoldTime => "保持时间无效，必须在 0 ms 至 2000 ms 之间",
            Self::InvalidRmsWindow => "RMS 窗口时间无效，必须在 0.5 ms 至 1000 ms 之间",
            Self::InvalidHybridBlend => "混合权重无效，必须在 0.0 至 1.0 之间",
            Self::InvalidStereoLink => "立体声联动系数无效，必须在 0.0 至 1.0 之间",
            Self::InvalidAutoReleaseDepth => "自适应释放深度无效，必须在 0.0 至 1.0 之间",
            Self::InvalidCrestCompensation => "峰值因子补偿无效，必须在 -12 dB 至 12 dB 之间",
            Self::InvalidKneeWidth => "拐点宽度无效，必须在 0 dB 至 24 dB 之间",
            Self::InvalidFloorDb => "底噪门限无效，必须在 -144 dB 至 -24 dB 之间",
            Self::InvalidInputSample => "输入采样包含 NaN 或无穷大数值",
            Self::BufferLengthMismatch => "输入与输出缓冲区长度不一致",
            Self::EmptyBuffer => "音频处理缓冲区不能为空",
        }
    }
}

impl core::fmt::Display for BallisticsError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.message())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeBallisticsConfig {
    pub sample_rate_hz: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub rms_window_ms: f64,
    pub hybrid_blend: f64,
    pub detector_mode: DetectorMode,
    pub curve: BallisticsCurve,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f64,
    pub auto_release_depth: f64,
    pub crest_compensation_db: f64,
    pub knee_width_db: f64,
    pub floor_db: f64,
}

impl EnvelopeBallisticsConfig {
    pub fn default_master_bus(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_ms: 10.0,
            release_ms: 120.0,
            hold_ms: 4.0,
            rms_window_ms: 25.0,
            hybrid_blend: 0.55,
            detector_mode: DetectorMode::Hybrid,
            curve: BallisticsCurve::Exponential,
            stereo_link_mode: StereoLinkMode::Blend,
            stereo_link_amount: 0.85,
            auto_release_depth: 0.35,
            crest_compensation_db: 0.0,
            knee_width_db: 4.0,
            floor_db: DEFAULT_FLOOR_DB,
        }
    }

    pub fn default_transient_peak(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_ms: 0.5,
            release_ms: 45.0,
            hold_ms: 2.0,
            rms_window_ms: 10.0,
            hybrid_blend: 0.0,
            detector_mode: DetectorMode::Peak,
            curve: BallisticsCurve::Exponential,
            stereo_link_mode: StereoLinkMode::MaxPeak,
            stereo_link_amount: 1.0,
            auto_release_depth: 0.0,
            crest_compensation_db: 0.0,
            knee_width_db: 0.0,
            floor_db: DEFAULT_FLOOR_DB,
        }
    }

    pub fn default_vocal_rms(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            attack_ms: 18.0,
            release_ms: 220.0,
            hold_ms: 8.0,
            rms_window_ms: 60.0,
            hybrid_blend: 1.0,
            detector_mode: DetectorMode::Rms,
            curve: BallisticsCurve::LogDomain,
            stereo_link_mode: StereoLinkMode::SumRms,
            stereo_link_amount: 0.5,
            auto_release_depth: 0.5,
            crest_compensation_db: 3.0,
            knee_width_db: 6.0,
            floor_db: DEFAULT_FLOOR_DB,
        }
    }

    pub fn validate(&self) -> Result<(), BallisticsError> {
        if !is_in_range(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(BallisticsError::InvalidSampleRate);
        }
        if !is_in_range(self.attack_ms, MIN_TIME_MS, MAX_TIME_MS) {
            return Err(BallisticsError::InvalidAttackTime);
        }
        if !is_in_range(self.release_ms, MIN_TIME_MS, MAX_TIME_MS) {
            return Err(BallisticsError::InvalidReleaseTime);
        }
        if !is_in_range(self.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS) {
            return Err(BallisticsError::InvalidHoldTime);
        }
        if !is_in_range(self.rms_window_ms, MIN_RMS_WINDOW_MS, MAX_RMS_WINDOW_MS) {
            return Err(BallisticsError::InvalidRmsWindow);
        }
        if !is_in_range(self.hybrid_blend, 0.0, 1.0) {
            return Err(BallisticsError::InvalidHybridBlend);
        }
        if !is_in_range(self.stereo_link_amount, 0.0, 1.0) {
            return Err(BallisticsError::InvalidStereoLink);
        }
        if !is_in_range(self.auto_release_depth, 0.0, 1.0) {
            return Err(BallisticsError::InvalidAutoReleaseDepth);
        }
        if !is_in_range(
            self.crest_compensation_db,
            -MAX_CREST_COMPENSATION_DB,
            MAX_CREST_COMPENSATION_DB,
        ) {
            return Err(BallisticsError::InvalidCrestCompensation);
        }
        if !is_in_range(self.knee_width_db, 0.0, MAX_KNEE_WIDTH_DB) {
            return Err(BallisticsError::InvalidKneeWidth);
        }
        if !is_in_range(self.floor_db, MIN_FLOOR_DB, MAX_FLOOR_DB) {
            return Err(BallisticsError::InvalidFloorDb);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EnvelopeSnapshot {
    pub peak_level: f64,
    pub rms_level: f64,
    pub hybrid_level: f64,
    pub envelope: f64,
    pub envelope_db: f64,
    pub crest_factor_db: f64,
    pub is_attacking: bool,
    pub is_holding: bool,
    pub is_releasing: bool,
    pub effective_release_ms: f64,
    pub clipped_input_count: u64,
    pub sanitized_input_count: u64,
}

#[derive(Clone, Copy, Debug)]
struct BallisticsCoeffs {
    attack_coeff: f64,
    release_coeff: f64,
    rms_coeff: f64,
    hold_samples: u64,
    linear_attack_step: f64,
    linear_release_step: f64,
    crest_comp_gain: f64,
}

impl BallisticsCoeffs {
    fn from_config(config: &EnvelopeBallisticsConfig) -> Self {
        let attack_coeff = compute_time_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = compute_time_coeff(config.release_ms, config.sample_rate_hz);
        let rms_coeff = compute_time_coeff(config.rms_window_ms, config.sample_rate_hz);
        let hold_f = config.hold_ms * 0.001 * config.sample_rate_hz;
        let hold_samples = if hold_f <= 0.0 { 0 } else { hold_f as u64 };
        let attack_samples = (config.attack_ms * 0.001 * config.sample_rate_hz).max(1.0);
        let release_samples = (config.release_ms * 0.001 * config.sample_rate_hz).max(1.0);
        let linear_attack_step = 1.0 / attack_samples;
        let linear_release_step = 1.0 / release_samples;
        let crest_comp_gain = db_to_linear_clamped(config.crest_compensation_db);
        Self {
            attack_coeff,
            release_coeff,
            rms_coeff,
            hold_samples,
            linear_attack_step,
            linear_release_step,
            crest_comp_gain,
        }
    }
}

#[derive(Clone, Debug)]
pub struct MonoEnvelopeFollower {
    config: EnvelopeBallisticsConfig,
    coeffs: BallisticsCoeffs,
    peak_level: f64,
    rms_mean_square: f64,
    rms_level: f64,
    hybrid_level: f64,
    envelope: f64,
    hold_remaining: u64,
    is_attacking: bool,
    is_holding: bool,
    is_releasing: bool,
    effective_release_ms: f64,
    clipped_input_count: u64,
    sanitized_input_count: u64,
    bypassed: bool,
}

impl MonoEnvelopeFollower {
    pub fn new(config: EnvelopeBallisticsConfig) -> Result<Self, BallisticsError> {
        config.validate()?;
        let coeffs = BallisticsCoeffs::from_config(&config);
        Ok(Self {
            effective_release_ms: config.release_ms,
            config,
            coeffs,
            peak_level: 0.0,
            rms_mean_square: 0.0,
            rms_level: 0.0,
            hybrid_level: 0.0,
            envelope: 0.0,
            hold_remaining: 0,
            is_attacking: false,
            is_holding: false,
            is_releasing: false,
            clipped_input_count: 0,
            sanitized_input_count: 0,
            bypassed: false,
        })
    }

    pub fn config(&self) -> EnvelopeBallisticsConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        config: EnvelopeBallisticsConfig,
    ) -> Result<(), BallisticsError> {
        config.validate()?;
        self.coeffs = BallisticsCoeffs::from_config(&config);
        self.effective_release_ms = config.release_ms;
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.peak_level = 0.0;
        self.rms_mean_square = 0.0;
        self.rms_level = 0.0;
        self.hybrid_level = 0.0;
        self.envelope = 0.0;
        self.hold_remaining = 0;
        self.is_attacking = false;
        self.is_holding = false;
        self.is_releasing = false;
        self.effective_release_ms = self.config.release_ms;
        self.clipped_input_count = 0;
        self.sanitized_input_count = 0;
    }

    pub fn set_bypass(&mut self, bypassed: bool) {
        self.bypassed = bypassed;
    }

    pub fn is_bypassed(&self) -> bool {
        self.bypassed
    }

    pub fn current_envelope(&self) -> f64 {
        self.envelope
    }

    pub fn current_envelope_db(&self) -> f64 {
        linear_to_db_floor(self.envelope, self.config.floor_db)
    }

    pub fn current_peak(&self) -> f64 {
        self.peak_level
    }

    pub fn current_rms(&self) -> f64 {
        self.rms_level
    }

    pub fn current_crest_factor_db(&self) -> f64 {
        compute_crest_factor_db(self.peak_level, self.rms_level)
    }

    pub fn snapshot(&self) -> EnvelopeSnapshot {
        EnvelopeSnapshot {
            peak_level: self.peak_level,
            rms_level: self.rms_level,
            hybrid_level: self.hybrid_level,
            envelope: self.envelope,
            envelope_db: self.current_envelope_db(),
            crest_factor_db: self.current_crest_factor_db(),
            is_attacking: self.is_attacking,
            is_holding: self.is_holding,
            is_releasing: self.is_releasing,
            effective_release_ms: self.effective_release_ms,
            clipped_input_count: self.clipped_input_count,
            sanitized_input_count: self.sanitized_input_count,
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let (clean, was_sanitized) = sanitize_sample(input);
        if was_sanitized {
            self.sanitized_input_count = self.sanitized_input_count.saturating_add(1);
        }
        let abs_in = abs_f64(clean);
        if abs_in > 1.0 {
            self.clipped_input_count = self.clipped_input_count.saturating_add(1);
        }
        if self.bypassed {
            self.peak_level = abs_in;
            self.rms_level = abs_in;
            self.hybrid_level = abs_in;
            self.envelope = abs_in;
            self.is_attacking = false;
            self.is_holding = false;
            self.is_releasing = false;
            return abs_in;
        }
        let target = self.measure_target(abs_in);
        self.apply_ballistics_target(target)
    }

    pub fn process_sample_checked(&mut self, input: f64) -> Result<f64, BallisticsError> {
        if !input.is_finite() {
            return Err(BallisticsError::InvalidInputSample);
        }
        Ok(self.process_sample(input))
    }

    pub fn process_block(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), BallisticsError> {
        if input.is_empty() || output.is_empty() {
            return Err(BallisticsError::EmptyBuffer);
        }
        if input.len() != output.len() {
            return Err(BallisticsError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < input.len() {
            output[idx] = self.process_sample(input[idx]);
            idx += 1;
        }
        Ok(())
    }

    pub fn process_block_in_place(&mut self, buffer: &mut [f64]) -> Result<(), BallisticsError> {
        if buffer.is_empty() {
            return Err(BallisticsError::EmptyBuffer);
        }
        let mut idx = 0;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample(buffer[idx]);
            idx += 1;
        }
        Ok(())
    }

    fn measure_target(&mut self, abs_in: f64) -> f64 {
        self.peak_level = abs_in;
        let sq = abs_in * abs_in;
        let rms_c = self.coeffs.rms_coeff;
        self.rms_mean_square = rms_c * self.rms_mean_square + (1.0 - rms_c) * sq;
        if self.rms_mean_square < 0.0 || !self.rms_mean_square.is_finite() {
            self.rms_mean_square = 0.0;
        }
        self.rms_level = sqrt_f64(self.rms_mean_square) * self.coeffs.crest_comp_gain;
        let blended = blend_detectors(
            self.peak_level,
            self.rms_level,
            self.config.hybrid_blend,
            self.config.detector_mode,
        );
        self.hybrid_level = blended;
        blended
    }

    fn apply_ballistics_target(&mut self, target: f64) -> f64 {
        let floor_lin = db_to_linear_clamped(self.config.floor_db);
        let current = self.envelope;
        let crest_db = compute_crest_factor_db(self.peak_level, self.rms_level);
        let release_ms = compute_adaptive_release_ms(
            self.config.release_ms,
            self.config.auto_release_depth,
            crest_db,
        );
        self.effective_release_ms = release_ms;
        let release_coeff = if release_ms == self.config.release_ms {
            self.coeffs.release_coeff
        } else {
            compute_time_coeff(release_ms, self.config.sample_rate_hz)
        };

        let next_env = if target > current {
            self.is_attacking = true;
            self.is_holding = false;
            self.is_releasing = false;
            self.hold_remaining = self.coeffs.hold_samples;
            step_ballistics(
                current,
                target,
                self.coeffs.attack_coeff,
                self.coeffs.linear_attack_step,
                true,
                self.config.curve,
                self.config.knee_width_db,
                self.config.floor_db,
            )
        } else if self.hold_remaining > 0 {
            self.is_attacking = false;
            self.is_holding = true;
            self.is_releasing = false;
            self.hold_remaining -= 1;
            current
        } else {
            self.is_attacking = false;
            self.is_holding = false;
            self.is_releasing = current > target;
            step_ballistics(
                current,
                target,
                release_coeff,
                self.coeffs.linear_release_step,
                false,
                self.config.curve,
                self.config.knee_width_db,
                self.config.floor_db,
            )
        };

        let clamped = if next_env < floor_lin * 0.1 || !next_env.is_finite() {
            0.0
        } else {
            next_env
        };
        self.envelope = clamped;
        clamped
    }
}

#[derive(Clone, Debug)]
pub struct StereoEnvelopeFollower {
    left: MonoEnvelopeFollower,
    right: MonoEnvelopeFollower,
    linked_envelope: f64,
}

impl StereoEnvelopeFollower {
    pub fn new(config: EnvelopeBallisticsConfig) -> Result<Self, BallisticsError> {
        let left = MonoEnvelopeFollower::new(config)?;
        let right = MonoEnvelopeFollower::new(config)?;
        Ok(Self {
            left,
            right,
            linked_envelope: 0.0,
        })
    }

    pub fn update_config(
        &mut self,
        config: EnvelopeBallisticsConfig,
    ) -> Result<(), BallisticsError> {
        self.left.update_config(config)?;
        self.right.update_config(config)?;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.left.reset();
        self.right.reset();
        self.linked_envelope = 0.0;
    }

    pub fn linked_envelope(&self) -> f64 {
        self.linked_envelope
    }

    pub fn linked_envelope_db(&self) -> f64 {
        linear_to_db_floor(self.linked_envelope, self.left.config.floor_db)
    }

    pub fn left_snapshot(&self) -> EnvelopeSnapshot {
        self.left.snapshot()
    }

    pub fn right_snapshot(&self) -> EnvelopeSnapshot {
        self.right.snapshot()
    }

    pub fn process_frame(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        let (clean_l, san_l) = sanitize_sample(left_in);
        let (clean_r, san_r) = sanitize_sample(right_in);
        if san_l {
            self.left.sanitized_input_count = self.left.sanitized_input_count.saturating_add(1);
        }
        if san_r {
            self.right.sanitized_input_count = self.right.sanitized_input_count.saturating_add(1);
        }
        let abs_l = abs_f64(clean_l);
        let abs_r = abs_f64(clean_r);
        if abs_l > 1.0 {
            self.left.clipped_input_count = self.left.clipped_input_count.saturating_add(1);
        }
        if abs_r > 1.0 {
            self.right.clipped_input_count = self.right.clipped_input_count.saturating_add(1);
        }

        let target_l = self.left.measure_target(abs_l);
        let target_r = self.right.measure_target(abs_r);
        let mode = self.left.config.stereo_link_mode;
        let amount = self.left.config.stereo_link_amount;

        let common = match mode {
            StereoLinkMode::Unlinked => 0.0,
            StereoLinkMode::MaxPeak => max_f64(target_l, target_r),
            StereoLinkMode::SumRms => sqrt_f64(0.5 * (target_l * target_l + target_r * target_r)),
            StereoLinkMode::Blend => {
                let peak_pair = max_f64(target_l, target_r);
                let rms_pair = sqrt_f64(0.5 * (target_l * target_l + target_r * target_r));
                0.5 * peak_pair + 0.5 * rms_pair
            }
        };

        let (eff_l, eff_r) = match mode {
            StereoLinkMode::Unlinked => (target_l, target_r),
            _ => (
                target_l + (common - target_l) * amount,
                target_r + (common - target_r) * amount,
            ),
        };

        let env_l = self.left.apply_ballistics_target(eff_l);
        let env_r = self.right.apply_ballistics_target(eff_r);
        self.linked_envelope = max_f64(env_l, env_r);
        (env_l, env_r)
    }

    pub fn process_frame_checked(
        &mut self,
        left_in: f64,
        right_in: f64,
    ) -> Result<(f64, f64), BallisticsError> {
        if !left_in.is_finite() || !right_in.is_finite() {
            return Err(BallisticsError::InvalidInputSample);
        }
        Ok(self.process_frame(left_in, right_in))
    }

    pub fn process_stereo_block(
        &mut self,
        left_in: &[f64],
        right_in: &[f64],
        left_out: &mut [f64],
        right_out: &mut [f64],
    ) -> Result<(), BallisticsError> {
        if left_in.is_empty() || right_in.is_empty() || left_out.is_empty() || right_out.is_empty()
        {
            return Err(BallisticsError::EmptyBuffer);
        }
        if left_in.len() != right_in.len()
            || left_in.len() != left_out.len()
            || left_in.len() != right_out.len()
        {
            return Err(BallisticsError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < left_in.len() {
            let (l, r) = self.process_frame(left_in[idx], right_in[idx]);
            left_out[idx] = l;
            right_out[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    pub fn process_interleaved_stereo(
        &mut self,
        input: &[f64],
        output: &mut [f64],
    ) -> Result<(), BallisticsError> {
        if input.is_empty() || output.is_empty() {
            return Err(BallisticsError::EmptyBuffer);
        }
        if input.len() != output.len() || input.len() % 2 != 0 {
            return Err(BallisticsError::BufferLengthMismatch);
        }
        let mut idx = 0;
        while idx < input.len() {
            let (l, r) = self.process_frame(input[idx], input[idx + 1]);
            output[idx] = l;
            output[idx + 1] = r;
            idx += 2;
        }
        Ok(())
    }
}

pub fn compute_time_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite()
        || !sample_rate_hz.is_finite()
        || time_ms <= 0.0
        || sample_rate_hz <= 0.0
    {
        return 0.0;
    }
    let samples = time_ms * 0.001 * sample_rate_hz;
    if samples <= 0.0 {
        return 0.0;
    }
    let coeff = exp_f64(-1.0 / samples);
    clamp_f64(coeff, 0.0, 0.999_999_9)
}

pub fn linear_to_db_floor(linear: f64, floor_db: f64) -> f64 {
    if !linear.is_finite() || linear <= EPSILON_LINEAR {
        return floor_db;
    }
    let db = TWENTY_OVER_LN_10 * ln_f64(linear);
    if db < floor_db || !db.is_finite() {
        floor_db
    } else {
        db
    }
}

pub fn db_to_linear_clamped(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    let arg = clamp_f64(db * LN_10_OVER_20, EXP_MIN_ARG, EXP_MAX_ARG);
    exp_f64(arg)
}

pub fn compute_crest_factor_db(peak: f64, rms: f64) -> f64 {
    let safe_peak = if peak.is_finite() && peak > 0.0 {
        peak
    } else {
        0.0
    };
    let safe_rms = if rms.is_finite() && rms > EPSILON_LINEAR {
        rms
    } else {
        return 0.0;
    };
    if safe_peak <= EPSILON_LINEAR {
        return 0.0;
    }
    let ratio = safe_peak / safe_rms;
    let db = TWENTY_OVER_LN_10 * ln_f64(ratio);
    clamp_f64(db, 0.0, 48.0)
}

pub fn blend_detectors(peak: f64, rms: f64, blend: f64, mode: DetectorMode) -> f64 {
    let w = clamp_f64(blend, 0.0, 1.0);
    let safe_peak = max_f64(peak, 0.0);
    let safe_rms = max_f64(rms, 0.0);
    match mode {
        DetectorMode::Peak => safe_peak,
        DetectorMode::Rms => safe_rms,
        DetectorMode::Hybrid => safe_peak * (1.0 - w) + safe_rms * w,
        DetectorMode::PeakWeightedHybrid => {
            let energy_mix = sqrt_f64(safe_peak * safe_peak * (1.0 - w) + safe_rms * safe_rms * w);
            max_f64(energy_mix, safe_rms)
        }
    }
}

pub fn sanitize_sample(sample: f64) -> (f64, bool) {
    if !sample.is_finite() {
        (0.0, true)
    } else {
        (sample, false)
    }
}

fn compute_adaptive_release_ms(base_release_ms: f64, depth: f64, crest_db: f64) -> f64 {
    if depth <= 0.0 {
        return base_release_ms;
    }
    let normalized = clamp_f64((crest_db - 3.0) / 15.0, 0.0, 1.0);
    let speedup = 1.0 - depth * 0.65 * normalized;
    clamp_f64(base_release_ms * speedup, MIN_TIME_MS, MAX_TIME_MS)
}

#[allow(clippy::too_many_arguments)]
fn step_ballistics(
    current: f64,
    target: f64,
    coeff: f64,
    linear_step: f64,
    is_attack: bool,
    curve: BallisticsCurve,
    knee_width_db: f64,
    floor_db: f64,
) -> f64 {
    match curve {
        BallisticsCurve::Exponential => coeff * current + (1.0 - coeff) * target,
        BallisticsCurve::Linear => {
            if is_attack {
                min_f64(current + linear_step, target)
            } else {
                max_f64(current - linear_step, target)
            }
        }
        BallisticsCurve::LogDomain => {
            let cur_db = linear_to_db_floor(current, floor_db);
            let tgt_db = linear_to_db_floor(target, floor_db);
            let next_db = coeff * cur_db + (1.0 - coeff) * tgt_db;
            db_to_linear_clamped(next_db)
        }
        BallisticsCurve::SmoothKnee => {
            let cur_db = linear_to_db_floor(current, floor_db);
            let tgt_db = linear_to_db_floor(target, floor_db);
            let diff_db = abs_f64(tgt_db - cur_db);
            let eff_coeff = if knee_width_db > 0.0 && diff_db < knee_width_db {
                let ratio = diff_db / knee_width_db;
                let soften = ratio * ratio;
                1.0 - (1.0 - coeff) * (0.25 + 0.75 * soften)
            } else {
                coeff
            };
            eff_coeff * current + (1.0 - eff_coeff) * target
        }
    }
}

fn is_in_range(x: f64, lo: f64, hi: f64) -> bool {
    x.is_finite() && x >= lo && x <= hi
}

fn clamp_f64(x: f64, lo: f64, hi: f64) -> f64 {
    if x < lo {
        lo
    } else if x > hi {
        hi
    } else {
        x
    }
}

fn abs_f64(x: f64) -> f64 {
    if x < 0.0 { -x } else { x }
}

fn max_f64(a: f64, b: f64) -> f64 {
    if a >= b { a } else { b }
}

fn min_f64(a: f64, b: f64) -> f64 {
    if a <= b { a } else { b }
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let approx_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(approx_bits);
    let mut iter = 0;
    while iter < 6 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return if x > 0.0 { f64::INFINITY } else { 0.0 };
    }
    if x > EXP_MAX_ARG {
        return f64::from_bits(0x7fef_ffff_ffff_ffff);
    }
    if x < EXP_MIN_ARG {
        return 0.0;
    }
    let k_float = round_to_nearest_i64(x * INV_LN_2);
    let r = x - (k_float as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_by_pow2(sum, k_float as i32)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return f64::NEG_INFINITY;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i32;
    let mut mantissa = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    let mut exp = raw_exp - 1023;
    if raw_exp == 0 {
        let scaled = x * f64::from_bits(0x4350_0000_0000_0000);
        return ln_f64(scaled) - 54.0 * LN_2;
    }
    if mantissa > SQRT_2 {
        mantissa *= 0.5;
        exp += 1;
    } else if mantissa < INV_SQRT_2 {
        mantissa *= 2.0;
        exp -= 1;
    }
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = t;
    let mut k = 3;
    while k <= 25 {
        power *= t2;
        sum += power / (k as f64);
        k += 2;
    }
    2.0 * sum + (exp as f64) * LN_2
}

fn round_to_nearest_i64(x: f64) -> i64 {
    if x >= 0.0 {
        (x + 0.5) as i64
    } else {
        (x - 0.5) as i64
    }
}

fn scale_by_pow2(val: f64, exp: i32) -> f64 {
    if val == 0.0 || !val.is_finite() {
        return val;
    }
    let mut e = exp;
    let mut result = val;
    while e > 1000 {
        result *= f64::from_bits(0x7e70_0000_0000_0000);
        e -= 1000;
    }
    while e < -1000 {
        result *= f64::from_bits(0x0170_0000_0000_0000);
        e += 1000;
    }
    let factor_bits = ((e + 1023) as u64) << 52;
    result * f64::from_bits(factor_bits)
}

#[cfg(test)]
mod tests;
