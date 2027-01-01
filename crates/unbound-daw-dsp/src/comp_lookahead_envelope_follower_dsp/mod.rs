#![no_std]

use core::fmt;

const MAX_LOOKAHEAD_SAMPLES: usize = 512;
const MAX_RMS_WINDOW_SAMPLES: usize = 512;
const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_THRESHOLD_DB: f64 = -80.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 100.0;
const MAX_KNEE_WIDTH_DB: f64 = 24.0;
const MIN_MAKEUP_GAIN_DB: f64 = -24.0;
const MAX_MAKEUP_GAIN_DB: f64 = 24.0;
const MAX_ATTACK_MS: f64 = 1_000.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MAX_REDUCTION_LIMIT_DB: f64 = 60.0;
const SILENCE_FLOOR_DB: f64 = -120.0;
const SILENCE_FLOOR_LINEAR: f64 = 1.0e-6;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const RMS_RECOMPUTE_INTERVAL: u32 = 1024;
const LN_2: f64 = core::f64::consts::LN_2;
const LN_10: f64 = core::f64::consts::LN_10;
const LOG10_E: f64 = core::f64::consts::LOG10_E;
const SQRT_2: f64 = core::f64::consts::SQRT_2;

pub fn max_lookahead_samples() -> usize {
    MAX_LOOKAHEAD_SAMPLES
}

pub fn max_rms_window_samples() -> usize {
    MAX_RMS_WINDOW_SAMPLES
}

pub fn silence_floor_db() -> f64 {
    SILENCE_FLOOR_DB
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompLookaheadError {
    InvalidSampleRate,
    InvalidLookaheadSamples,
    InvalidLookaheadMs,
    InvalidRmsWindowSamples,
    InvalidAttackMs,
    InvalidReleaseMs,
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeWidthDb,
    InvalidMakeupGainDb,
    InvalidMaxReductionDb,
    InvalidWetMix,
    BlockLengthMismatch,
}

impl fmt::Display for CompLookaheadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::InvalidSampleRate => "采样率必须为有效有限值且位于 8000 至 384000 赫兹之间",
            Self::InvalidLookaheadSamples => "前瞻缓冲采样数超出固定容量上限",
            Self::InvalidLookaheadMs => "前瞻时间必须为非负有限值且换算采样数不得超过容量上限",
            Self::InvalidRmsWindowSamples => "均方根滑动窗口采样数必须在 1 至最大窗口容量之间",
            Self::InvalidAttackMs => "起振时间必须为有限值且位于 0 至 1000 毫秒之间",
            Self::InvalidReleaseMs => "释放时间必须为有限值且位于 0 至 5000 毫秒之间",
            Self::InvalidThresholdDb => "压缩阈值必须为有限值且位于负 80 至 0 分贝之间",
            Self::InvalidRatio => "压缩比率必须为有限值且位于 1 至 100 之间",
            Self::InvalidKneeWidthDb => "拐点宽度必须为有限值且位于 0 至 24 分贝之间",
            Self::InvalidMakeupGainDb => "补偿增益必须为有限值且位于负 24 至正 24 分贝之间",
            Self::InvalidMaxReductionDb => "最大衰减深度必须为有限值且位于 0 至 60 分贝之间",
            Self::InvalidWetMix => "干湿混合比例必须为有限值且位于 0 至 1 之间",
            Self::BlockLengthMismatch => "左右声道输入与输出缓冲长度必须完全一致",
        };
        f.write_str(message)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    Max,
    Average,
    Energy,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainComputerConfig {
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_width_db: f64,
    pub makeup_gain_db: f64,
    pub max_reduction_db: f64,
}

impl Default for GainComputerConfig {
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            ratio: 4.0,
            knee_width_db: 6.0,
            makeup_gain_db: 0.0,
            max_reduction_db: 36.0,
        }
    }
}

impl GainComputerConfig {
    pub fn validate(&self) -> Result<(), CompLookaheadError> {
        if !self.threshold_db.is_finite()
            || self.threshold_db < MIN_THRESHOLD_DB
            || self.threshold_db > MAX_THRESHOLD_DB
        {
            return Err(CompLookaheadError::InvalidThresholdDb);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(CompLookaheadError::InvalidRatio);
        }
        if !self.knee_width_db.is_finite()
            || self.knee_width_db < 0.0
            || self.knee_width_db > MAX_KNEE_WIDTH_DB
        {
            return Err(CompLookaheadError::InvalidKneeWidthDb);
        }
        if !self.makeup_gain_db.is_finite()
            || self.makeup_gain_db < MIN_MAKEUP_GAIN_DB
            || self.makeup_gain_db > MAX_MAKEUP_GAIN_DB
        {
            return Err(CompLookaheadError::InvalidMakeupGainDb);
        }
        if !self.max_reduction_db.is_finite()
            || self.max_reduction_db < 0.0
            || self.max_reduction_db > MAX_REDUCTION_LIMIT_DB
        {
            return Err(CompLookaheadError::InvalidMaxReductionDb);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFollowerConfig {
    pub sample_rate_hz: f64,
    pub detection_mode: DetectionMode,
    pub rms_window_samples: usize,
    pub attack_ms: f64,
    pub release_ms: f64,
}

impl Default for EnvelopeFollowerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            detection_mode: DetectionMode::Peak,
            rms_window_samples: 64,
            attack_ms: 5.0,
            release_ms: 80.0,
        }
    }
}

impl EnvelopeFollowerConfig {
    pub fn validate(&self) -> Result<(), CompLookaheadError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.rms_window_samples == 0 || self.rms_window_samples > MAX_RMS_WINDOW_SAMPLES {
            return Err(CompLookaheadError::InvalidRmsWindowSamples);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.0 || self.attack_ms > MAX_ATTACK_MS {
            return Err(CompLookaheadError::InvalidAttackMs);
        }
        if !self.release_ms.is_finite() || self.release_ms < 0.0 || self.release_ms > MAX_RELEASE_MS
        {
            return Err(CompLookaheadError::InvalidReleaseMs);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookaheadCompressorConfig {
    pub sample_rate_hz: f64,
    pub lookahead_samples: usize,
    pub detection_mode: DetectionMode,
    pub stereo_link_mode: StereoLinkMode,
    pub rms_window_samples: usize,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub gain_computer: GainComputerConfig,
    pub wet_mix: f64,
}

impl Default for LookaheadCompressorConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            lookahead_samples: 128,
            detection_mode: DetectionMode::Peak,
            stereo_link_mode: StereoLinkMode::Max,
            rms_window_samples: 64,
            attack_ms: 5.0,
            release_ms: 80.0,
            gain_computer: GainComputerConfig::default(),
            wet_mix: 1.0,
        }
    }
}

impl LookaheadCompressorConfig {
    pub fn validate(&self) -> Result<(), CompLookaheadError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if self.lookahead_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(CompLookaheadError::InvalidLookaheadSamples);
        }
        let env_cfg = EnvelopeFollowerConfig {
            sample_rate_hz: self.sample_rate_hz,
            detection_mode: self.detection_mode,
            rms_window_samples: self.rms_window_samples,
            attack_ms: self.attack_ms,
            release_ms: self.release_ms,
        };
        env_cfg.validate()?;
        self.gain_computer.validate()?;
        if !self.wet_mix.is_finite() || self.wet_mix < 0.0 || self.wet_mix > 1.0 {
            return Err(CompLookaheadError::InvalidWetMix);
        }
        Ok(())
    }

    pub fn with_lookahead_ms(mut self, lookahead_ms: f64) -> Result<Self, CompLookaheadError> {
        validate_sample_rate(self.sample_rate_hz)?;
        if !lookahead_ms.is_finite() || lookahead_ms < 0.0 {
            return Err(CompLookaheadError::InvalidLookaheadMs);
        }
        let samples_f = (lookahead_ms * 0.001) * self.sample_rate_hz;
        if !samples_f.is_finite() || samples_f < 0.0 {
            return Err(CompLookaheadError::InvalidLookaheadMs);
        }
        let rounded = round_non_negative_f64_to_usize(samples_f);
        if rounded > MAX_LOOKAHEAD_SAMPLES {
            return Err(CompLookaheadError::InvalidLookaheadMs);
        }
        self.lookahead_samples = rounded;
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CompressionFrameMetrics {
    pub detector_level_linear: f64,
    pub detector_level_db: f64,
    pub envelope_linear: f64,
    pub envelope_db: f64,
    pub gain_reduction_db: f64,
    pub applied_gain_linear: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct GainComputer {
    config: GainComputerConfig,
    makeup_gain_linear: f64,
}

impl GainComputer {
    pub fn new(config: GainComputerConfig) -> Result<Self, CompLookaheadError> {
        config.validate()?;
        let makeup_gain_linear = db_to_linear(config.makeup_gain_db);
        Ok(Self {
            config,
            makeup_gain_linear,
        })
    }

    pub fn config(&self) -> GainComputerConfig {
        self.config
    }

    pub fn set_config(&mut self, config: GainComputerConfig) -> Result<(), CompLookaheadError> {
        config.validate()?;
        self.config = config;
        self.makeup_gain_linear = db_to_linear(config.makeup_gain_db);
        Ok(())
    }

    pub fn compute_gain_reduction_db(&self, input_db: f64) -> f64 {
        if !input_db.is_finite() || input_db <= SILENCE_FLOOR_DB {
            return 0.0;
        }
        let threshold = self.config.threshold_db;
        let ratio = self.config.ratio;
        let knee = self.config.knee_width_db;
        let overshoot = input_db - threshold;
        let slope = (1.0 / ratio) - 1.0;

        let raw_delta_db = if knee <= 0.0 {
            if overshoot <= 0.0 {
                0.0
            } else {
                slope * overshoot
            }
        } else {
            let half_knee = 0.5 * knee;
            if overshoot <= -half_knee {
                0.0
            } else if overshoot >= half_knee {
                slope * overshoot
            } else {
                let shifted = overshoot + half_knee;
                slope * (shifted * shifted) / (2.0 * knee)
            }
        };

        let reduction = if raw_delta_db < 0.0 {
            -raw_delta_db
        } else {
            0.0
        };
        let clamped = if reduction > self.config.max_reduction_db {
            self.config.max_reduction_db
        } else {
            reduction
        };
        if clamped.is_finite() { clamped } else { 0.0 }
    }

    pub fn compute_output_db(&self, input_db: f64) -> f64 {
        if !input_db.is_finite() || input_db <= SILENCE_FLOOR_DB {
            return SILENCE_FLOOR_DB;
        }
        let reduction = self.compute_gain_reduction_db(input_db);
        input_db - reduction
    }

    pub fn compute_linear_gain(&self, input_db: f64) -> f64 {
        let reduction = self.compute_gain_reduction_db(input_db);
        let gain = db_to_linear(-reduction) * self.makeup_gain_linear;
        if gain.is_finite() && gain >= 0.0 {
            gain
        } else {
            1.0
        }
    }

    pub fn makeup_gain_linear(&self) -> f64 {
        self.makeup_gain_linear
    }
}

#[derive(Debug, Clone)]
pub struct LookaheadRingBuffer {
    buffer: [f32; MAX_LOOKAHEAD_SAMPLES + 1],
    delay_samples: usize,
    write_index: usize,
    sanitized_count: u64,
}

impl LookaheadRingBuffer {
    pub fn new(delay_samples: usize) -> Result<Self, CompLookaheadError> {
        if delay_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(CompLookaheadError::InvalidLookaheadSamples);
        }
        Ok(Self {
            buffer: [0.0; MAX_LOOKAHEAD_SAMPLES + 1],
            delay_samples,
            write_index: 0,
            sanitized_count: 0,
        })
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn set_delay_samples(&mut self, delay_samples: usize) -> Result<(), CompLookaheadError> {
        if delay_samples > MAX_LOOKAHEAD_SAMPLES {
            return Err(CompLookaheadError::InvalidLookaheadSamples);
        }
        self.delay_samples = delay_samples;
        self.reset();
        Ok(())
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count
    }

    pub fn reset(&mut self) {
        self.buffer = [0.0; MAX_LOOKAHEAD_SAMPLES + 1];
        self.write_index = 0;
    }

    pub fn push_pop(&mut self, sample: f32) -> f32 {
        let clean = sanitize_sample_f32(sample, &mut self.sanitized_count);
        if self.delay_samples == 0 {
            return clean;
        }
        let ring_len = self.delay_samples + 1;
        self.buffer[self.write_index] = clean;
        let read_index = if self.write_index + 1 >= ring_len {
            0
        } else {
            self.write_index + 1
        };
        let delayed = self.buffer[read_index];
        self.write_index = read_index;
        delayed
    }
}

#[derive(Debug, Clone)]
pub struct RmsSlidingDetector {
    squares: [f64; MAX_RMS_WINDOW_SAMPLES],
    window_samples: usize,
    write_index: usize,
    sum_squares: f64,
    ticks_since_recompute: u32,
    sanitized_count: u64,
}

impl RmsSlidingDetector {
    pub fn new(window_samples: usize) -> Result<Self, CompLookaheadError> {
        if window_samples == 0 || window_samples > MAX_RMS_WINDOW_SAMPLES {
            return Err(CompLookaheadError::InvalidRmsWindowSamples);
        }
        Ok(Self {
            squares: [0.0; MAX_RMS_WINDOW_SAMPLES],
            window_samples,
            write_index: 0,
            sum_squares: 0.0,
            ticks_since_recompute: 0,
            sanitized_count: 0,
        })
    }

    pub fn window_samples(&self) -> usize {
        self.window_samples
    }

    pub fn set_window_samples(&mut self, window_samples: usize) -> Result<(), CompLookaheadError> {
        if window_samples == 0 || window_samples > MAX_RMS_WINDOW_SAMPLES {
            return Err(CompLookaheadError::InvalidRmsWindowSamples);
        }
        self.window_samples = window_samples;
        self.reset();
        Ok(())
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count
    }

    pub fn reset(&mut self) {
        self.squares = [0.0; MAX_RMS_WINDOW_SAMPLES];
        self.write_index = 0;
        self.sum_squares = 0.0;
        self.ticks_since_recompute = 0;
    }

    pub fn push_sample(&mut self, sample: f64) -> f64 {
        let clean = sanitize_sample_f64(sample, &mut self.sanitized_count);
        let sq = clean * clean;
        let oldest = self.squares[self.write_index];
        self.squares[self.write_index] = sq;
        self.write_index += 1;
        if self.write_index >= self.window_samples {
            self.write_index = 0;
        }
        self.ticks_since_recompute = self.ticks_since_recompute.wrapping_add(1);
        if self.ticks_since_recompute >= RMS_RECOMPUTE_INTERVAL {
            self.ticks_since_recompute = 0;
            let mut exact_sum = 0.0;
            let mut idx = 0usize;
            while idx < self.window_samples {
                exact_sum += self.squares[idx];
                idx += 1;
            }
            self.sum_squares = exact_sum;
        } else {
            let next_sum = self.sum_squares + sq - oldest;
            self.sum_squares = if next_sum.is_finite() && next_sum > 0.0 {
                next_sum
            } else {
                0.0
            };
        }

        let mean_sq = self.sum_squares / (self.window_samples as f64);
        if mean_sq <= DENORMAL_THRESHOLD {
            0.0
        } else {
            sqrt_f64(mean_sq)
        }
    }
}

#[derive(Debug, Clone)]
pub struct EnvelopeFollower {
    config: EnvelopeFollowerConfig,
    attack_coeff: f64,
    release_coeff: f64,
    rms_detector: RmsSlidingDetector,
    envelope: f64,
    sanitized_count: u64,
}

impl EnvelopeFollower {
    pub fn new(config: EnvelopeFollowerConfig) -> Result<Self, CompLookaheadError> {
        config.validate()?;
        let attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        let rms_detector = RmsSlidingDetector::new(config.rms_window_samples)?;
        Ok(Self {
            config,
            attack_coeff,
            release_coeff,
            rms_detector,
            envelope: 0.0,
            sanitized_count: 0,
        })
    }

    pub fn config(&self) -> EnvelopeFollowerConfig {
        self.config
    }

    pub fn attack_coeff(&self) -> f64 {
        self.attack_coeff
    }

    pub fn release_coeff(&self) -> f64 {
        self.release_coeff
    }

    pub fn current_envelope(&self) -> f64 {
        self.envelope
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count + self.rms_detector.sanitized_sample_count()
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
        self.rms_detector.reset();
    }

    pub fn set_config(&mut self, config: EnvelopeFollowerConfig) -> Result<(), CompLookaheadError> {
        config.validate()?;
        self.attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        self.release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        if config.rms_window_samples != self.config.rms_window_samples {
            self.rms_detector
                .set_window_samples(config.rms_window_samples)?;
        }
        self.config = config;
        Ok(())
    }

    pub fn process_sample(&mut self, sample: f64) -> (f64, f64) {
        let clean = sanitize_sample_f64(sample, &mut self.sanitized_count);
        let detected = match self.config.detection_mode {
            DetectionMode::Peak => clean.abs(),
            DetectionMode::Rms => self.rms_detector.push_sample(clean),
        };
        let coeff = if detected > self.envelope {
            self.attack_coeff
        } else {
            self.release_coeff
        };
        let next_env = coeff * self.envelope + (1.0 - coeff) * detected;
        self.envelope = if !next_env.is_finite() || next_env <= DENORMAL_THRESHOLD {
            0.0
        } else {
            next_env
        };
        (detected, self.envelope)
    }
}

#[derive(Debug, Clone)]
pub struct LookaheadCompressor {
    config: LookaheadCompressorConfig,
    delay_left: LookaheadRingBuffer,
    delay_right: LookaheadRingBuffer,
    envelope_follower: EnvelopeFollower,
    gain_computer: GainComputer,
    last_metrics: CompressionFrameMetrics,
    sanitized_count: u64,
}

impl LookaheadCompressor {
    pub fn new(config: LookaheadCompressorConfig) -> Result<Self, CompLookaheadError> {
        config.validate()?;
        let delay_left = LookaheadRingBuffer::new(config.lookahead_samples)?;
        let delay_right = LookaheadRingBuffer::new(config.lookahead_samples)?;
        let envelope_follower = EnvelopeFollower::new(EnvelopeFollowerConfig {
            sample_rate_hz: config.sample_rate_hz,
            detection_mode: config.detection_mode,
            rms_window_samples: config.rms_window_samples,
            attack_ms: config.attack_ms,
            release_ms: config.release_ms,
        })?;
        let gain_computer = GainComputer::new(config.gain_computer)?;
        let makeup_lin = gain_computer.makeup_gain_linear();
        Ok(Self {
            config,
            delay_left,
            delay_right,
            envelope_follower,
            gain_computer,
            last_metrics: CompressionFrameMetrics {
                detector_level_linear: 0.0,
                detector_level_db: SILENCE_FLOOR_DB,
                envelope_linear: 0.0,
                envelope_db: SILENCE_FLOOR_DB,
                gain_reduction_db: 0.0,
                applied_gain_linear: makeup_lin,
            },
            sanitized_count: 0,
        })
    }

    pub fn config(&self) -> LookaheadCompressorConfig {
        self.config
    }

    pub fn latency_samples(&self) -> usize {
        self.config.lookahead_samples
    }

    pub fn last_metrics(&self) -> CompressionFrameMetrics {
        self.last_metrics
    }

    pub fn sanitized_sample_count(&self) -> u64 {
        self.sanitized_count
            + self.delay_left.sanitized_sample_count()
            + self.delay_right.sanitized_sample_count()
            + self.envelope_follower.sanitized_sample_count()
    }

    pub fn reset(&mut self) {
        self.delay_left.reset();
        self.delay_right.reset();
        self.envelope_follower.reset();
        self.last_metrics = CompressionFrameMetrics {
            detector_level_linear: 0.0,
            detector_level_db: SILENCE_FLOOR_DB,
            envelope_linear: 0.0,
            envelope_db: SILENCE_FLOOR_DB,
            gain_reduction_db: 0.0,
            applied_gain_linear: self.gain_computer.makeup_gain_linear(),
        };
    }

    pub fn set_config(
        &mut self,
        config: LookaheadCompressorConfig,
    ) -> Result<(), CompLookaheadError> {
        config.validate()?;
        if config.lookahead_samples != self.config.lookahead_samples {
            self.delay_left
                .set_delay_samples(config.lookahead_samples)?;
            self.delay_right
                .set_delay_samples(config.lookahead_samples)?;
        }
        self.envelope_follower.set_config(EnvelopeFollowerConfig {
            sample_rate_hz: config.sample_rate_hz,
            detection_mode: config.detection_mode,
            rms_window_samples: config.rms_window_samples,
            attack_ms: config.attack_ms,
            release_ms: config.release_ms,
        })?;
        self.gain_computer.set_config(config.gain_computer)?;
        self.config = config;
        Ok(())
    }

    pub fn process_mono_sample(&mut self, input: f32) -> f32 {
        let clean_in = sanitize_sample_f32(input, &mut self.sanitized_count);
        let delayed = self.delay_left.push_pop(clean_in);
        let applied_gain = self.step_control_path(clean_in as f64);
        let wet = (delayed as f64) * applied_gain;
        let mix = self.config.wet_mix;
        let blended = (delayed as f64) * (1.0 - mix) + wet * mix;
        finalize_output_f32(blended)
    }

    pub fn process_mono_with_sidechain(&mut self, input: f32, sidechain: f32) -> f32 {
        let clean_in = sanitize_sample_f32(input, &mut self.sanitized_count);
        let clean_sc = sanitize_sample_f32(sidechain, &mut self.sanitized_count);
        let delayed = self.delay_left.push_pop(clean_in);
        let applied_gain = self.step_control_path(clean_sc as f64);
        let wet = (delayed as f64) * applied_gain;
        let mix = self.config.wet_mix;
        let blended = (delayed as f64) * (1.0 - mix) + wet * mix;
        finalize_output_f32(blended)
    }

    pub fn process_stereo_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        let clean_l = sanitize_sample_f32(left, &mut self.sanitized_count);
        let clean_r = sanitize_sample_f32(right, &mut self.sanitized_count);
        let delayed_l = self.delay_left.push_pop(clean_l);
        let delayed_r = self.delay_right.push_pop(clean_r);
        let linked = link_stereo_detector_input(
            clean_l as f64,
            clean_r as f64,
            self.config.stereo_link_mode,
        );
        let applied_gain = self.step_control_path(linked);
        let mix = self.config.wet_mix;
        let out_l = (delayed_l as f64) * (1.0 - mix) + (delayed_l as f64) * applied_gain * mix;
        let out_r = (delayed_r as f64) * (1.0 - mix) + (delayed_r as f64) * applied_gain * mix;
        (finalize_output_f32(out_l), finalize_output_f32(out_r))
    }

    pub fn process_stereo_block(
        &mut self,
        in_left: &[f32],
        in_right: &[f32],
        out_left: &mut [f32],
        out_right: &mut [f32],
    ) -> Result<(), CompLookaheadError> {
        let len = in_left.len();
        if in_right.len() != len || out_left.len() != len || out_right.len() != len {
            return Err(CompLookaheadError::BlockLengthMismatch);
        }
        let mut idx = 0usize;
        while idx < len {
            let (l, r) = self.process_stereo_sample(in_left[idx], in_right[idx]);
            out_left[idx] = l;
            out_right[idx] = r;
            idx += 1;
        }
        Ok(())
    }

    fn step_control_path(&mut self, detector_input: f64) -> f64 {
        let (detected, envelope) = self.envelope_follower.process_sample(detector_input);
        let detector_db = linear_to_db(detected);
        let envelope_db = linear_to_db(envelope);
        let reduction_db = self.gain_computer.compute_gain_reduction_db(envelope_db);
        let applied_gain = self.gain_computer.compute_linear_gain(envelope_db);
        self.last_metrics = CompressionFrameMetrics {
            detector_level_linear: detected,
            detector_level_db: detector_db,
            envelope_linear: envelope,
            envelope_db,
            gain_reduction_db: reduction_db,
            applied_gain_linear: applied_gain,
        };
        applied_gain
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() {
        return SILENCE_FLOOR_DB;
    }
    let abs_val = linear.abs();
    if abs_val <= SILENCE_FLOOR_LINEAR {
        return SILENCE_FLOOR_DB;
    }
    let db = 20.0 * log10_f64(abs_val);
    if !db.is_finite() || db < SILENCE_FLOOR_DB {
        SILENCE_FLOOR_DB
    } else {
        db
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() || db <= SILENCE_FLOOR_DB {
        return 0.0;
    }
    let clamped = if db > 120.0 { 120.0 } else { db };
    pow10_f64(clamped * 0.05)
}

fn validate_sample_rate(sample_rate_hz: f64) -> Result<(), CompLookaheadError> {
    if !sample_rate_hz.is_finite()
        || sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(CompLookaheadError::InvalidSampleRate);
    }
    Ok(())
}

fn link_stereo_detector_input(left: f64, right: f64, mode: StereoLinkMode) -> f64 {
    let al = left.abs();
    let ar = right.abs();
    match mode {
        StereoLinkMode::Max => {
            if al >= ar {
                al
            } else {
                ar
            }
        }
        StereoLinkMode::Average => 0.5 * (al + ar),
        StereoLinkMode::Energy => sqrt_f64(0.5 * (left * left + right * right)),
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if !time_ms.is_finite() || time_ms <= 0.0 {
        return 0.0;
    }
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    if !tau_samples.is_finite() || tau_samples <= 0.0 {
        return 0.0;
    }
    let coeff = exp_f64(-1.0 / tau_samples);
    if !coeff.is_finite() || coeff < 0.0 {
        0.0
    } else if coeff >= 1.0 {
        1.0 - 1.0e-12
    } else {
        coeff
    }
}

fn sanitize_sample_f32(sample: f32, sanitized_count: &mut u64) -> f32 {
    if !sample.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    if (sample as f64).abs() < DENORMAL_THRESHOLD {
        return 0.0;
    }
    sample
}

fn sanitize_sample_f64(sample: f64, sanitized_count: &mut u64) -> f64 {
    if !sample.is_finite() {
        *sanitized_count = sanitized_count.saturating_add(1);
        return 0.0;
    }
    if sample.abs() < DENORMAL_THRESHOLD {
        return 0.0;
    }
    sample
}

fn finalize_output_f32(value: f64) -> f32 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        return 0.0;
    }
    let out = value as f32;
    if out.is_finite() { out } else { 0.0 }
}

fn round_non_negative_f64_to_usize(value: f64) -> usize {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    let limit = (MAX_LOOKAHEAD_SAMPLES + 2) as f64;
    if value >= limit {
        return MAX_LOOKAHEAD_SAMPLES + 2;
    }
    (value + 0.5) as usize
}

pub(crate) fn sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let exp = ((bits >> 52) & 0x7ff) as i64 - 1023;
    let half_exp = if exp >= 0 { exp / 2 } else { (exp - 1) / 2 };
    let guess_bits = (((half_exp + 1023) as u64) << 52) | ((bits & 0x000f_ffff_ffff_ffff) >> 1);
    let mut y = f64::from_bits(guess_bits);
    if !y.is_finite() || y <= 0.0 {
        y = 1.0;
    }
    let mut iter = 0u32;
    while iter < 8 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

pub(crate) fn exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    if x < -708.0 {
        return 0.0;
    }
    if x > 709.0 {
        return f64::MAX;
    }
    let k_float = x / LN_2;
    let k = if k_float >= 0.0 {
        (k_float + 0.5) as i64
    } else {
        (k_float - 0.5) as i64
    };
    let r = x - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut n = 1u32;
    while n <= 16 {
        term *= r / (n as f64);
        sum += term;
        n += 1;
    }
    scale_pow2_f64(sum, k)
}

pub(crate) fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let raw_exp = ((bits >> 52) & 0x7ff) as i64;
    let mut exp = raw_exp - 1023;
    let mut mantissa = if raw_exp == 0 {
        let scaled = x * scale_pow2_f64(1.0, 54);
        let sbits = scaled.to_bits();
        exp = (((sbits >> 52) & 0x7ff) as i64) - 1023 - 54;
        f64::from_bits((1023u64 << 52) | (sbits & 0x000f_ffff_ffff_ffff))
    } else {
        f64::from_bits((1023u64 << 52) | (bits & 0x000f_ffff_ffff_ffff))
    };

    if mantissa > SQRT_2 {
        mantissa *= 0.5;
        exp += 1;
    }
    let t = (mantissa - 1.0) / (mantissa + 1.0);
    let t2 = t * t;
    let mut power = t;
    let mut sum = 0.0;
    let mut k = 0u32;
    while k < 10 {
        let denom = (2 * k + 1) as f64;
        sum += power / denom;
        power *= t2;
        k += 1;
    }
    2.0 * sum + (exp as f64) * LN_2
}

pub(crate) fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * LOG10_E
}

pub(crate) fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn scale_pow2_f64(mut value: f64, mut exp: i64) -> f64 {
    while exp > 1023 {
        value *= f64::from_bits(2046u64 << 52);
        exp -= 1023;
    }
    while exp < -1022 {
        value *= f64::from_bits(1u64 << 52);
        exp += 1022;
    }
    let factor = f64::from_bits(((exp + 1023) as u64) << 52);
    value * factor
}

#[cfg(test)]
mod tests;
