#![cfg_attr(not(test), no_std)]

use core::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 0.0;
const MIN_NOISE_FLOOR_DB: f64 = -120.0;
const MAX_NOISE_FLOOR_DB: f64 = -12.0;
const MIN_FLOOR_GAP_DB: f64 = 1.0;
const MIN_TRANSITION_DB: f64 = 0.0;
const MAX_TRANSITION_DB: f64 = 48.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 20.0;
const MIN_KNEE_DB: f64 = 0.0;
const MAX_KNEE_DB: f64 = 36.0;
const MIN_MAX_BOOST_DB: f64 = 0.0;
const MAX_MAX_BOOST_DB: f64 = 36.0;
const MIN_FLOOR_ATTENUATION_DB: f64 = 0.0;
const MAX_FLOOR_ATTENUATION_DB: f64 = 60.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 500.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 5_000.0;
const MIN_HOLD_MS: f64 = 0.0;
const MAX_HOLD_MS: f64 = 500.0;
const MIN_GAIN_SMOOTH_MS: f64 = 0.0;
const MAX_GAIN_SMOOTH_MS: f64 = 200.0;
const MIN_MAKEUP_DB: f64 = -24.0;
const MAX_MAKEUP_DB: f64 = 24.0;
const MIN_OUTPUT_TRIM_DB: f64 = -24.0;
const MAX_OUTPUT_TRIM_DB: f64 = 24.0;
const MIN_CEILING_DB: f64 = -24.0;
const MAX_CEILING_DB: f64 = 0.0;
const MIN_SIDECHAIN_HPF_HZ: f64 = 20.0;
const MAX_SIDECHAIN_HPF_HZ: f64 = 500.0;
const SILENCE_LINEAR_EPS: f64 = 1.0e-7;
const SILENCE_FLOOR_DB: f64 = -140.0;
const SUBNORMAL_THRESHOLD: f64 = 1.0e-24;
const LN_2: f64 = 0.693_147_180_559_945_3;
const INV_LN_2: f64 = 1.442_695_040_888_963_4;
const LN_10: f64 = 2.302_585_092_994_046;
const HALF_PI: f64 = 1.570_796_326_794_896_6;
const TWO_PI: f64 = 6.283_185_307_179_586;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DetectorMode {
    Peak,
    Rms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StereoLinkMode {
    MaxLevel,
    RmsSum,
    MidWeighted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelMixLaw {
    Linear,
    EqualPower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticStatus {
    Idle,
    ActiveUpwardBoost,
    NoiseFloorProtected,
    MaxBoostClamped,
    NonFiniteSanitized,
}

impl DiagnosticStatus {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Idle => "待机直通（无向上提升）",
            Self::ActiveUpwardBoost => "低电平向上压缩提升生效中",
            Self::NoiseFloorProtected => "底噪门限保护生效（已抑制底噪放大）",
            Self::MaxBoostClamped => "最大提升增益上限钳位生效",
            Self::NonFiniteSanitized => "检测到非有限音频采样并已自动安全清零",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpwardParallelError {
    InvalidSampleRate,
    InvalidUpwardThreshold,
    InvalidNoiseFloor,
    NoiseFloorNotBelowThreshold,
    InvalidNoiseFloorTransition,
    InvalidUpwardRatio,
    InvalidBelowFloorExpanderRatio,
    InvalidMaxFloorAttenuation,
    InvalidKneeWidth,
    InvalidMaxUpwardBoost,
    InvalidAttackTime,
    InvalidReleaseTime,
    InvalidHoldTime,
    InvalidGainSmoothTime,
    InvalidWetMix,
    InvalidStereoLink,
    InvalidWetMakeupGain,
    InvalidOutputTrim,
    InvalidOutputCeiling,
    InvalidSidechainHpf,
    ChannelLengthMismatch,
    OddInterleavedBufferLength,
    InvalidCurveRange,
}

impl UpwardParallelError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率无效，必须为有限值且位于 8000 至 384000 赫兹之间",
            Self::InvalidUpwardThreshold => {
                "向上压缩阈值无效，必须为有限值且位于负 96 至 0 分贝之间"
            }
            Self::InvalidNoiseFloor => {
                "底噪地板门限无效，必须为有限值且位于负 120 至负 12 分贝之间"
            }
            Self::NoiseFloorNotBelowThreshold => "底噪地板门限必须至少低于向上压缩阈值 1 分贝",
            Self::InvalidNoiseFloorTransition => {
                "底噪门限过渡带宽无效，必须为有限值且位于 0 至 48 分贝之间"
            }
            Self::InvalidUpwardRatio => "向上压缩比例无效，必须为有限值且位于 1 至 20 之间",
            Self::InvalidBelowFloorExpanderRatio => {
                "底噪下方扩展比例无效，必须为有限值且位于 1 至 20 之间"
            }
            Self::InvalidMaxFloorAttenuation => {
                "底噪下方最大衰减量无效，必须为有限值且位于 0 至 60 分贝之间"
            }
            Self::InvalidKneeWidth => "软拐点宽度无效，必须为有限值且位于 0 至 36 分贝之间",
            Self::InvalidMaxUpwardBoost => {
                "最大向上提升增益上限无效，必须为有限值且位于 0 至 36 分贝之间"
            }
            Self::InvalidAttackTime => "启动时间无效，必须为有限值且位于 0.05 至 500 毫秒之间",
            Self::InvalidReleaseTime => "释放时间无效，必须为有限值且位于 1 至 5000 毫秒之间",
            Self::InvalidHoldTime => "保持时间无效，必须为有限值且位于 0 至 500 毫秒之间",
            Self::InvalidGainSmoothTime => "增益平滑时间无效，必须为有限值且位于 0 至 200 毫秒之间",
            Self::InvalidWetMix => "并联干湿混合比无效，必须为有限值且位于 0 至 1 之间",
            Self::InvalidStereoLink => "立体声联锁系数无效，必须为有限值且位于 0 至 1 之间",
            Self::InvalidWetMakeupGain => {
                "湿声总线补偿增益无效，必须为有限值且位于负 24 至正 24 分贝之间"
            }
            Self::InvalidOutputTrim => "输出微调增益无效，必须为有限值且位于负 24 至正 24 分贝之间",
            Self::InvalidOutputCeiling => {
                "输出安全限幅上限无效，必须为有限值且位于负 24 至 0 分贝之间"
            }
            Self::InvalidSidechainHpf => {
                "侧链高通截止频率无效，关闭时请设为 0，启用时必须位于 20 至 500 赫兹且低于奈奎斯特频率"
            }
            Self::ChannelLengthMismatch => "左右声道音频缓冲区长度不一致，无法执行立体声块处理",
            Self::OddInterleavedBufferLength => "交错立体声缓冲区长度必须为偶数",
            Self::InvalidCurveRange => "传输曲线采样区间无效，起始分贝必须小于结束分贝且均为有限值",
        }
    }
}

impl fmt::Display for UpwardParallelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UpwardParallelConfig {
    pub sample_rate_hz: f64,
    pub upward_threshold_db: f64,
    pub upward_ratio: f64,
    pub knee_db: f64,
    pub noise_floor_db: f64,
    pub noise_floor_transition_db: f64,
    pub below_floor_expander_ratio: f64,
    pub max_floor_attenuation_db: f64,
    pub max_upward_boost_db: f64,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub hold_ms: f64,
    pub gain_smooth_ms: f64,
    pub wet_mix: f64,
    pub mix_law: ParallelMixLaw,
    pub wet_makeup_gain_db: f64,
    pub output_trim_db: f64,
    pub detector_mode: DetectorMode,
    pub stereo_link: f64,
    pub stereo_link_mode: StereoLinkMode,
    pub sidechain_hpf_hz: f64,
    pub output_ceiling_enabled: bool,
    pub output_ceiling_db: f64,
}

impl UpwardParallelConfig {
    pub fn default_for_sample_rate(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            upward_threshold_db: -24.0,
            upward_ratio: 2.5,
            knee_db: 6.0,
            noise_floor_db: -68.0,
            noise_floor_transition_db: 12.0,
            below_floor_expander_ratio: 1.0,
            max_floor_attenuation_db: 18.0,
            max_upward_boost_db: 12.0,
            attack_ms: 8.0,
            release_ms: 120.0,
            hold_ms: 15.0,
            gain_smooth_ms: 4.0,
            wet_mix: 0.45,
            mix_law: ParallelMixLaw::Linear,
            wet_makeup_gain_db: 0.0,
            output_trim_db: 0.0,
            detector_mode: DetectorMode::Rms,
            stereo_link: 1.0,
            stereo_link_mode: StereoLinkMode::MaxLevel,
            sidechain_hpf_hz: 80.0,
            output_ceiling_enabled: true,
            output_ceiling_db: -0.3,
        }
    }

    pub fn new_york_drums(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            upward_threshold_db: -18.0,
            upward_ratio: 4.0,
            knee_db: 6.0,
            noise_floor_db: -64.0,
            noise_floor_transition_db: 10.0,
            below_floor_expander_ratio: 1.5,
            max_floor_attenuation_db: 12.0,
            max_upward_boost_db: 14.0,
            attack_ms: 5.0,
            release_ms: 90.0,
            hold_ms: 10.0,
            gain_smooth_ms: 3.0,
            wet_mix: 0.38,
            mix_law: ParallelMixLaw::Linear,
            wet_makeup_gain_db: -1.5,
            output_trim_db: 0.0,
            detector_mode: DetectorMode::Peak,
            stereo_link: 1.0,
            stereo_link_mode: StereoLinkMode::MaxLevel,
            sidechain_hpf_hz: 110.0,
            output_ceiling_enabled: true,
            output_ceiling_db: -0.5,
        }
    }

    pub fn vocal_micro_detail(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            upward_threshold_db: -28.0,
            upward_ratio: 2.2,
            knee_db: 8.0,
            noise_floor_db: -62.0,
            noise_floor_transition_db: 12.0,
            below_floor_expander_ratio: 2.0,
            max_floor_attenuation_db: 18.0,
            max_upward_boost_db: 9.0,
            attack_ms: 10.0,
            release_ms: 140.0,
            hold_ms: 20.0,
            gain_smooth_ms: 5.0,
            wet_mix: 0.5,
            mix_law: ParallelMixLaw::EqualPower,
            wet_makeup_gain_db: 0.0,
            output_trim_db: 0.0,
            detector_mode: DetectorMode::Rms,
            stereo_link: 1.0,
            stereo_link_mode: StereoLinkMode::MidWeighted,
            sidechain_hpf_hz: 120.0,
            output_ceiling_enabled: true,
            output_ceiling_db: -0.3,
        }
    }

    pub fn mastering_low_level_lift(sample_rate_hz: f64) -> Self {
        Self {
            sample_rate_hz,
            upward_threshold_db: -32.0,
            upward_ratio: 1.6,
            knee_db: 10.0,
            noise_floor_db: -74.0,
            noise_floor_transition_db: 14.0,
            below_floor_expander_ratio: 1.0,
            max_floor_attenuation_db: 0.0,
            max_upward_boost_db: 6.0,
            attack_ms: 18.0,
            release_ms: 220.0,
            hold_ms: 25.0,
            gain_smooth_ms: 8.0,
            wet_mix: 0.3,
            mix_law: ParallelMixLaw::Linear,
            wet_makeup_gain_db: 0.0,
            output_trim_db: 0.0,
            detector_mode: DetectorMode::Rms,
            stereo_link: 1.0,
            stereo_link_mode: StereoLinkMode::RmsSum,
            sidechain_hpf_hz: 60.0,
            output_ceiling_enabled: true,
            output_ceiling_db: -0.2,
        }
    }

    pub fn validate(&self) -> Result<(), UpwardParallelError> {
        if !in_range_finite(self.sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ) {
            return Err(UpwardParallelError::InvalidSampleRate);
        }
        if !in_range_finite(self.upward_threshold_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB) {
            return Err(UpwardParallelError::InvalidUpwardThreshold);
        }
        if !in_range_finite(self.noise_floor_db, MIN_NOISE_FLOOR_DB, MAX_NOISE_FLOOR_DB) {
            return Err(UpwardParallelError::InvalidNoiseFloor);
        }
        if self.noise_floor_db + MIN_FLOOR_GAP_DB > self.upward_threshold_db {
            return Err(UpwardParallelError::NoiseFloorNotBelowThreshold);
        }
        if !in_range_finite(
            self.noise_floor_transition_db,
            MIN_TRANSITION_DB,
            MAX_TRANSITION_DB,
        ) {
            return Err(UpwardParallelError::InvalidNoiseFloorTransition);
        }
        if !in_range_finite(self.upward_ratio, MIN_RATIO, MAX_RATIO) {
            return Err(UpwardParallelError::InvalidUpwardRatio);
        }
        if !in_range_finite(self.below_floor_expander_ratio, MIN_RATIO, MAX_RATIO) {
            return Err(UpwardParallelError::InvalidBelowFloorExpanderRatio);
        }
        if !in_range_finite(
            self.max_floor_attenuation_db,
            MIN_FLOOR_ATTENUATION_DB,
            MAX_FLOOR_ATTENUATION_DB,
        ) {
            return Err(UpwardParallelError::InvalidMaxFloorAttenuation);
        }
        if !in_range_finite(self.knee_db, MIN_KNEE_DB, MAX_KNEE_DB) {
            return Err(UpwardParallelError::InvalidKneeWidth);
        }
        if !in_range_finite(self.max_upward_boost_db, MIN_MAX_BOOST_DB, MAX_MAX_BOOST_DB) {
            return Err(UpwardParallelError::InvalidMaxUpwardBoost);
        }
        if !in_range_finite(self.attack_ms, MIN_ATTACK_MS, MAX_ATTACK_MS) {
            return Err(UpwardParallelError::InvalidAttackTime);
        }
        if !in_range_finite(self.release_ms, MIN_RELEASE_MS, MAX_RELEASE_MS) {
            return Err(UpwardParallelError::InvalidReleaseTime);
        }
        if !in_range_finite(self.hold_ms, MIN_HOLD_MS, MAX_HOLD_MS) {
            return Err(UpwardParallelError::InvalidHoldTime);
        }
        if !in_range_finite(self.gain_smooth_ms, MIN_GAIN_SMOOTH_MS, MAX_GAIN_SMOOTH_MS) {
            return Err(UpwardParallelError::InvalidGainSmoothTime);
        }
        if !in_range_finite(self.wet_mix, 0.0, 1.0) {
            return Err(UpwardParallelError::InvalidWetMix);
        }
        if !in_range_finite(self.stereo_link, 0.0, 1.0) {
            return Err(UpwardParallelError::InvalidStereoLink);
        }
        if !in_range_finite(self.wet_makeup_gain_db, MIN_MAKEUP_DB, MAX_MAKEUP_DB) {
            return Err(UpwardParallelError::InvalidWetMakeupGain);
        }
        if !in_range_finite(self.output_trim_db, MIN_OUTPUT_TRIM_DB, MAX_OUTPUT_TRIM_DB) {
            return Err(UpwardParallelError::InvalidOutputTrim);
        }
        if !in_range_finite(self.output_ceiling_db, MIN_CEILING_DB, MAX_CEILING_DB) {
            return Err(UpwardParallelError::InvalidOutputCeiling);
        }
        if !self.sidechain_hpf_hz.is_finite() {
            return Err(UpwardParallelError::InvalidSidechainHpf);
        }
        if self.sidechain_hpf_hz != 0.0 {
            let nyquist_limit = self.sample_rate_hz * 0.45;
            if self.sidechain_hpf_hz < MIN_SIDECHAIN_HPF_HZ
                || self.sidechain_hpf_hz > MAX_SIDECHAIN_HPF_HZ
                || self.sidechain_hpf_hz >= nyquist_limit
            {
                return Err(UpwardParallelError::InvalidSidechainHpf);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferEvaluation {
    pub input_db: f64,
    pub raw_upward_boost_db: f64,
    pub floor_taper_weight: f64,
    pub clamped_upward_boost_db: f64,
    pub floor_attenuation_db: f64,
    pub net_gain_db: f64,
    pub output_db: f64,
    pub floor_protection_active: bool,
    pub boost_clamped: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransferCurveSample {
    pub input_db: f64,
    pub wet_output_db: f64,
    pub parallel_output_db: f64,
    pub upward_boost_db: f64,
    pub net_wet_gain_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterSnapshot {
    pub input_level_db: [f64; 2],
    pub linked_detector_db: f64,
    pub upward_boost_db: [f64; 2],
    pub floor_attenuation_db: [f64; 2],
    pub smoothed_gain_db: [f64; 2],
    pub floor_protection_active: bool,
    pub boost_clamp_active: bool,
    pub wet_mix: f64,
    pub stereo_link: f64,
    pub processed_frames: u64,
    pub non_finite_sanitized_count: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DiagnosticReport {
    pub status: DiagnosticStatus,
    pub status_label_zh: &'static str,
    pub peak_upward_boost_db: f64,
    pub peak_floor_attenuation_db: f64,
    pub floor_protection_engaged: bool,
    pub max_boost_clamped: bool,
    pub non_finite_sanitized_count: u64,
}

#[derive(Debug, Clone, Copy)]
struct OnePoleHpf {
    prev_in: f64,
    prev_out: f64,
}

impl OnePoleHpf {
    fn new() -> Self {
        Self {
            prev_in: 0.0,
            prev_out: 0.0,
        }
    }

    fn reset(&mut self) {
        self.prev_in = 0.0;
        self.prev_out = 0.0;
    }

    fn process(&mut self, input: f64, alpha: f64) -> f64 {
        let out = flush_subnormal(alpha * (self.prev_out + input - self.prev_in));
        self.prev_in = flush_subnormal(input);
        self.prev_out = out;
        out
    }
}

#[derive(Debug, Clone, Copy)]
struct ChannelEnvelope {
    detector_state: f64,
    hold_counter: u32,
    smoothed_gain_db: f64,
    last_input_db: f64,
    last_upward_boost_db: f64,
    last_floor_attenuation_db: f64,
}

impl ChannelEnvelope {
    fn new() -> Self {
        Self {
            detector_state: 0.0,
            hold_counter: 0,
            smoothed_gain_db: 0.0,
            last_input_db: SILENCE_FLOOR_DB,
            last_upward_boost_db: 0.0,
            last_floor_attenuation_db: 0.0,
        }
    }

    fn reset(&mut self) {
        self.detector_state = 0.0;
        self.hold_counter = 0;
        self.smoothed_gain_db = 0.0;
        self.last_input_db = SILENCE_FLOOR_DB;
        self.last_upward_boost_db = 0.0;
        self.last_floor_attenuation_db = 0.0;
    }
}

#[derive(Debug, Clone, Copy)]
struct DerivedCoefficients {
    attack_coeff: f64,
    release_coeff: f64,
    gain_smooth_coeff: f64,
    hold_samples: u32,
    sidechain_hpf_alpha: f64,
    sidechain_hpf_enabled: bool,
    dry_gain: f64,
    wet_gain: f64,
    wet_makeup_linear: f64,
    output_trim_linear: f64,
    output_ceiling_linear: f64,
}

impl DerivedCoefficients {
    fn from_config(config: &UpwardParallelConfig) -> Self {
        let sr = config.sample_rate_hz;
        let attack_coeff = time_ms_to_coeff(config.attack_ms, sr);
        let release_coeff = time_ms_to_coeff(config.release_ms, sr);
        let gain_smooth_coeff = if config.gain_smooth_ms <= 0.0 {
            0.0
        } else {
            time_ms_to_coeff(config.gain_smooth_ms, sr)
        };
        let hold_samples = round_nonneg_to_u32(config.hold_ms * 0.001 * sr);
        let (sidechain_hpf_enabled, sidechain_hpf_alpha) = if config.sidechain_hpf_hz > 0.0 {
            let rc = 1.0 / (TWO_PI * config.sidechain_hpf_hz);
            let dt = 1.0 / sr;
            (true, rc / (rc + dt))
        } else {
            (false, 0.0)
        };
        let (dry_gain, wet_gain) = match config.mix_law {
            ParallelMixLaw::Linear => (1.0 - config.wet_mix, config.wet_mix),
            ParallelMixLaw::EqualPower => {
                let (c, s) = approx_cos_sin_quarter_turn(config.wet_mix);
                (c, s)
            }
        };
        let wet_makeup_linear = db_to_linear(config.wet_makeup_gain_db);
        let output_trim_linear = db_to_linear(config.output_trim_db);
        let output_ceiling_linear = db_to_linear(config.output_ceiling_db);
        Self {
            attack_coeff,
            release_coeff,
            gain_smooth_coeff,
            hold_samples,
            sidechain_hpf_alpha,
            sidechain_hpf_enabled,
            dry_gain,
            wet_gain,
            wet_makeup_linear,
            output_trim_linear,
            output_ceiling_linear,
        }
    }
}

#[derive(Debug, Clone)]
pub struct UpwardParallelCompressorExpander {
    config: UpwardParallelConfig,
    coeffs: DerivedCoefficients,
    hpf: [OnePoleHpf; 2],
    channels: [ChannelEnvelope; 2],
    last_linked_detector_db: f64,
    last_floor_protection_active: bool,
    last_boost_clamp_active: bool,
    peak_upward_boost_db: f64,
    peak_floor_attenuation_db: f64,
    processed_frames: u64,
    non_finite_sanitized_count: u64,
}

impl UpwardParallelCompressorExpander {
    pub fn new(config: UpwardParallelConfig) -> Result<Self, UpwardParallelError> {
        config.validate()?;
        let coeffs = DerivedCoefficients::from_config(&config);
        Ok(Self {
            config,
            coeffs,
            hpf: [OnePoleHpf::new(); 2],
            channels: [ChannelEnvelope::new(); 2],
            last_linked_detector_db: SILENCE_FLOOR_DB,
            last_floor_protection_active: false,
            last_boost_clamp_active: false,
            peak_upward_boost_db: 0.0,
            peak_floor_attenuation_db: 0.0,
            processed_frames: 0,
            non_finite_sanitized_count: 0,
        })
    }

    pub fn config(&self) -> UpwardParallelConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        config: UpwardParallelConfig,
    ) -> Result<(), UpwardParallelError> {
        config.validate()?;
        self.coeffs = DerivedCoefficients::from_config(&config);
        self.config = config;
        Ok(())
    }

    pub fn reset(&mut self) {
        self.hpf[0].reset();
        self.hpf[1].reset();
        self.channels[0].reset();
        self.channels[1].reset();
        self.last_linked_detector_db = SILENCE_FLOOR_DB;
        self.last_floor_protection_active = false;
        self.last_boost_clamp_active = false;
        self.peak_upward_boost_db = 0.0;
        self.peak_floor_attenuation_db = 0.0;
        self.processed_frames = 0;
        self.non_finite_sanitized_count = 0;
    }

    pub fn evaluate_transfer_db(&self, input_db: f64) -> TransferEvaluation {
        evaluate_static_transfer(&self.config, input_db)
    }

    pub fn sample_transfer_curve<const N: usize>(
        &self,
        min_db: f64,
        max_db: f64,
    ) -> Result<[TransferCurveSample; N], UpwardParallelError> {
        if !min_db.is_finite() || !max_db.is_finite() || min_db >= max_db {
            return Err(UpwardParallelError::InvalidCurveRange);
        }
        let mut out = [TransferCurveSample {
            input_db: min_db,
            wet_output_db: min_db,
            parallel_output_db: min_db,
            upward_boost_db: 0.0,
            net_wet_gain_db: 0.0,
        }; N];
        if N == 0 {
            return Ok(out);
        }
        let denom = if N > 1 { (N - 1) as f64 } else { 1.0 };
        let mut idx = 0;
        while idx < N {
            let t = (idx as f64) / denom;
            let input_db = min_db + (max_db - min_db) * t;
            let eval = evaluate_static_transfer(&self.config, input_db);
            let wet_gain_lin = db_to_linear(eval.net_gain_db) * self.coeffs.wet_makeup_linear;
            let parallel_lin = (self.coeffs.dry_gain + self.coeffs.wet_gain * wet_gain_lin)
                * self.coeffs.output_trim_linear;
            let parallel_output_db = input_db + linear_to_db(parallel_lin.abs());
            out[idx] = TransferCurveSample {
                input_db,
                wet_output_db: eval.output_db + self.config.wet_makeup_gain_db,
                parallel_output_db,
                upward_boost_db: eval.clamped_upward_boost_db,
                net_wet_gain_db: eval.net_gain_db,
            };
            idx += 1;
        }
        Ok(out)
    }

    pub fn process_sample_mono(&mut self, sample: f32) -> f32 {
        let (out_l, _) = self.process_sample_stereo(sample, sample);
        out_l
    }

    pub fn process_sample_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        let mut sanitized = 0_u64;
        let dry_l = sanitize_sample(left, &mut sanitized);
        let dry_r = sanitize_sample(right, &mut sanitized);
        self.non_finite_sanitized_count = self.non_finite_sanitized_count.saturating_add(sanitized);

        let sc_l = if self.coeffs.sidechain_hpf_enabled {
            self.hpf[0].process(dry_l, self.coeffs.sidechain_hpf_alpha)
        } else {
            dry_l
        };
        let sc_r = if self.coeffs.sidechain_hpf_enabled {
            self.hpf[1].process(dry_r, self.coeffs.sidechain_hpf_alpha)
        } else {
            dry_r
        };

        let raw_det_l = self.update_channel_detector(0, sc_l);
        let raw_det_r = self.update_channel_detector(1, sc_r);

        let linked_det = match self.config.stereo_link_mode {
            StereoLinkMode::MaxLevel => raw_det_l.max(raw_det_r),
            StereoLinkMode::RmsSum => {
                approx_sqrt_f64(0.5 * (raw_det_l * raw_det_l + raw_det_r * raw_det_r))
            }
            StereoLinkMode::MidWeighted => {
                let mid = 0.5 * (sc_l + sc_r).abs();
                let side = 0.5 * (sc_l - sc_r).abs();
                let weighted = 0.7 * mid + 0.3 * side;
                weighted.max(0.5 * (raw_det_l + raw_det_r))
            }
        };

        let link = self.config.stereo_link;
        let eff_l = (1.0 - link) * raw_det_l + link * linked_det;
        let eff_r = (1.0 - link) * raw_det_r + link * linked_det;

        let db_l = linear_to_db(eff_l);
        let db_r = linear_to_db(eff_r);
        self.last_linked_detector_db = linear_to_db(linked_det);

        let eval_l = evaluate_static_transfer(&self.config, db_l);
        let eval_r = evaluate_static_transfer(&self.config, db_r);

        let smooth_l = self.smooth_channel_gain(0, db_l, &eval_l);
        let smooth_r = self.smooth_channel_gain(1, db_r, &eval_r);

        self.last_floor_protection_active =
            eval_l.floor_protection_active || eval_r.floor_protection_active;
        self.last_boost_clamp_active = eval_l.boost_clamped || eval_r.boost_clamped;

        let frame_boost_peak = eval_l
            .clamped_upward_boost_db
            .max(eval_r.clamped_upward_boost_db);
        if frame_boost_peak > self.peak_upward_boost_db {
            self.peak_upward_boost_db = frame_boost_peak;
        }
        let frame_atten_peak = eval_l.floor_attenuation_db.max(eval_r.floor_attenuation_db);
        if frame_atten_peak > self.peak_floor_attenuation_db {
            self.peak_floor_attenuation_db = frame_atten_peak;
        }

        let wet_l = dry_l * db_to_linear(smooth_l) * self.coeffs.wet_makeup_linear;
        let wet_r = dry_r * db_to_linear(smooth_r) * self.coeffs.wet_makeup_linear;

        let mut out_l = (dry_l * self.coeffs.dry_gain + wet_l * self.coeffs.wet_gain)
            * self.coeffs.output_trim_linear;
        let mut out_r = (dry_r * self.coeffs.dry_gain + wet_r * self.coeffs.wet_gain)
            * self.coeffs.output_trim_linear;

        if self.config.output_ceiling_enabled {
            out_l = soft_ceiling_limit(out_l, self.coeffs.output_ceiling_linear);
            out_r = soft_ceiling_limit(out_r, self.coeffs.output_ceiling_linear);
        }

        self.processed_frames = self.processed_frames.saturating_add(1);
        (flush_subnormal(out_l) as f32, flush_subnormal(out_r) as f32)
    }

    pub fn process_block_mono(&mut self, buffer: &mut [f32]) -> Result<usize, UpwardParallelError> {
        let mut idx = 0;
        while idx < buffer.len() {
            buffer[idx] = self.process_sample_mono(buffer[idx]);
            idx += 1;
        }
        Ok(buffer.len())
    }

    pub fn process_block_stereo(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<usize, UpwardParallelError> {
        if left.len() != right.len() {
            return Err(UpwardParallelError::ChannelLengthMismatch);
        }
        let mut idx = 0;
        while idx < left.len() {
            let (out_l, out_r) = self.process_sample_stereo(left[idx], right[idx]);
            left[idx] = out_l;
            right[idx] = out_r;
            idx += 1;
        }
        Ok(left.len())
    }

    pub fn process_block_interleaved_stereo(
        &mut self,
        interleaved: &mut [f32],
    ) -> Result<usize, UpwardParallelError> {
        if !interleaved.len().is_multiple_of(2) {
            return Err(UpwardParallelError::OddInterleavedBufferLength);
        }
        let frames = interleaved.len() / 2;
        let mut frame = 0;
        while frame < frames {
            let base = frame * 2;
            let (out_l, out_r) =
                self.process_sample_stereo(interleaved[base], interleaved[base + 1]);
            interleaved[base] = out_l;
            interleaved[base + 1] = out_r;
            frame += 1;
        }
        Ok(frames)
    }

    pub fn meter_snapshot(&self) -> MeterSnapshot {
        MeterSnapshot {
            input_level_db: [
                self.channels[0].last_input_db,
                self.channels[1].last_input_db,
            ],
            linked_detector_db: self.last_linked_detector_db,
            upward_boost_db: [
                self.channels[0].last_upward_boost_db,
                self.channels[1].last_upward_boost_db,
            ],
            floor_attenuation_db: [
                self.channels[0].last_floor_attenuation_db,
                self.channels[1].last_floor_attenuation_db,
            ],
            smoothed_gain_db: [
                self.channels[0].smoothed_gain_db,
                self.channels[1].smoothed_gain_db,
            ],
            floor_protection_active: self.last_floor_protection_active,
            boost_clamp_active: self.last_boost_clamp_active,
            wet_mix: self.config.wet_mix,
            stereo_link: self.config.stereo_link,
            processed_frames: self.processed_frames,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        }
    }

    pub fn diagnostic_report(&self) -> DiagnosticReport {
        let status = if self.non_finite_sanitized_count > 0 {
            DiagnosticStatus::NonFiniteSanitized
        } else if self.last_boost_clamp_active {
            DiagnosticStatus::MaxBoostClamped
        } else if self.last_floor_protection_active {
            DiagnosticStatus::NoiseFloorProtected
        } else if self.channels[0].smoothed_gain_db > 0.05
            || self.channels[1].smoothed_gain_db > 0.05
        {
            DiagnosticStatus::ActiveUpwardBoost
        } else {
            DiagnosticStatus::Idle
        };
        DiagnosticReport {
            status,
            status_label_zh: status.label_zh(),
            peak_upward_boost_db: self.peak_upward_boost_db,
            peak_floor_attenuation_db: self.peak_floor_attenuation_db,
            floor_protection_engaged: self.last_floor_protection_active,
            max_boost_clamped: self.last_boost_clamp_active,
            non_finite_sanitized_count: self.non_finite_sanitized_count,
        }
    }

    fn update_channel_detector(&mut self, channel: usize, sidechain_sample: f64) -> f64 {
        let env = &mut self.channels[channel];
        let target = match self.config.detector_mode {
            DetectorMode::Peak => sidechain_sample.abs(),
            DetectorMode::Rms => sidechain_sample * sidechain_sample,
        };
        if target >= env.detector_state {
            let coeff = self.coeffs.attack_coeff;
            env.detector_state =
                flush_subnormal(coeff * env.detector_state + (1.0 - coeff) * target);
            env.hold_counter = self.coeffs.hold_samples;
        } else if env.hold_counter > 0 {
            env.hold_counter -= 1;
        } else {
            let coeff = self.coeffs.release_coeff;
            env.detector_state =
                flush_subnormal(coeff * env.detector_state + (1.0 - coeff) * target);
        }
        match self.config.detector_mode {
            DetectorMode::Peak => env.detector_state,
            DetectorMode::Rms => approx_sqrt_f64(env.detector_state),
        }
    }

    fn smooth_channel_gain(
        &mut self,
        channel: usize,
        input_db: f64,
        eval: &TransferEvaluation,
    ) -> f64 {
        let env = &mut self.channels[channel];
        env.last_input_db = input_db;
        env.last_upward_boost_db = eval.clamped_upward_boost_db;
        env.last_floor_attenuation_db = eval.floor_attenuation_db;
        let coeff = self.coeffs.gain_smooth_coeff;
        if coeff <= 0.0 {
            env.smoothed_gain_db = eval.net_gain_db;
        } else {
            env.smoothed_gain_db =
                flush_subnormal(coeff * env.smoothed_gain_db + (1.0 - coeff) * eval.net_gain_db);
        }
        env.smoothed_gain_db
    }
}

pub fn evaluate_static_transfer(
    config: &UpwardParallelConfig,
    input_db: f64,
) -> TransferEvaluation {
    let safe_in = if input_db.is_finite() {
        input_db.clamp(SILENCE_FLOOR_DB, 24.0)
    } else {
        SILENCE_FLOOR_DB
    };
    let slope = 1.0 - (1.0 / config.upward_ratio);
    let threshold = config.upward_threshold_db;
    let knee = config.knee_db;
    let half_knee = 0.5 * knee;

    let raw_upward_boost_db = if slope <= 0.0 || safe_in >= threshold + half_knee {
        0.0
    } else if knee > 0.0 && safe_in > threshold - half_knee {
        let delta = (threshold + half_knee) - safe_in;
        slope * (delta * delta) / (2.0 * knee)
    } else {
        slope * (threshold - safe_in)
    };

    let floor = config.noise_floor_db;
    let transition = config.noise_floor_transition_db;
    let floor_taper_weight = if safe_in <= floor {
        0.0
    } else if transition <= 0.0 || safe_in >= floor + transition {
        1.0
    } else {
        let u = (safe_in - floor) / transition;
        u * u * (3.0 - 2.0 * u)
    };

    let tapered_boost_db = raw_upward_boost_db * floor_taper_weight;
    let boost_clamped = tapered_boost_db > config.max_upward_boost_db + 1.0e-12;
    let clamped_upward_boost_db = tapered_boost_db.min(config.max_upward_boost_db);

    let floor_attenuation_db = if safe_in < floor && config.below_floor_expander_ratio > 1.0 {
        let below = floor - safe_in;
        let raw_atten = (config.below_floor_expander_ratio - 1.0) * below;
        raw_atten.min(config.max_floor_attenuation_db)
    } else {
        0.0
    };

    let net_gain_db = clamped_upward_boost_db - floor_attenuation_db;
    let floor_protection_active =
        floor_taper_weight < 1.0 && (raw_upward_boost_db > 1.0e-9 || floor_attenuation_db > 1.0e-9);

    TransferEvaluation {
        input_db: safe_in,
        raw_upward_boost_db,
        floor_taper_weight,
        clamped_upward_boost_db,
        floor_attenuation_db,
        net_gain_db,
        output_db: safe_in + net_gain_db,
        floor_protection_active,
        boost_clamped,
    }
}

fn in_range_finite(value: f64, min: f64, max: f64) -> bool {
    value.is_finite() && value >= min && value <= max
}

fn flush_subnormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < SUBNORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

fn sanitize_sample(sample: f32, counter: &mut u64) -> f64 {
    if sample.is_finite() {
        flush_subnormal(sample as f64)
    } else {
        *counter = counter.saturating_add(1);
        0.0
    }
}

fn round_nonneg_to_u32(value: f64) -> u32 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= (u32::MAX as f64) {
        return u32::MAX;
    }
    (value + 0.5) as u32
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    let time_s = time_ms * 0.001;
    if time_s <= 0.0 {
        return 0.0;
    }
    approx_exp_f64(-1.0 / (time_s * sample_rate_hz)).clamp(0.0, 0.999_999)
}

fn soft_ceiling_limit(sample: f64, ceiling: f64) -> f64 {
    let mag = sample.abs();
    if mag <= ceiling || ceiling <= 0.0 {
        return sample;
    }
    let knee_start = ceiling * 0.85;
    if mag <= knee_start {
        return sample;
    }
    let headroom = ceiling - knee_start;
    let excess = (mag - knee_start) / headroom;
    let shaped = knee_start + headroom * (excess / (1.0 + excess));
    let bounded = shaped.min(ceiling);
    if sample < 0.0 { -bounded } else { bounded }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= SILENCE_LINEAR_EPS {
        return SILENCE_FLOOR_DB;
    }
    20.0 * approx_ln_f64(linear) / LN_10
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    if db <= SILENCE_FLOOR_DB {
        return 0.0;
    }
    approx_exp_f64(db * (LN_10 / 20.0))
}

fn approx_sqrt_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return 0.0;
    }
    let bits = x.to_bits();
    let guess_bits = (bits >> 1) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(guess_bits);
    let mut iter = 0;
    while iter < 6 {
        y = 0.5 * (y + x / y);
        iter += 1;
    }
    y
}

fn approx_ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -320.0;
    }
    let bits = x.to_bits();
    let exp_raw = ((bits >> 52) & 0x7ff) as i64;
    let mut e = (exp_raw - 1023) as f64;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > 1.414_213_562_373_095_1 {
        m *= 0.5;
        e += 1.0;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let mut term = u;
    let mut sum = u;
    let mut denom = 3.0;
    let mut step = 0;
    while step < 7 {
        term *= u2;
        sum += term / denom;
        denom += 2.0;
        step += 1;
    }
    e * LN_2 + 2.0 * sum
}

fn approx_exp_f64(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(-700.0, 700.0);
    let scaled = clamped * INV_LN_2;
    let k = if scaled >= 0.0 {
        (scaled + 0.5) as i64
    } else {
        (scaled - 0.5) as i64
    };
    let r = clamped - (k as f64) * LN_2;
    let mut term = 1.0;
    let mut sum = 1.0;
    let mut idx = 1_u32;
    while idx <= 11 {
        term *= r / (idx as f64);
        sum += term;
        idx += 1;
    }
    if k < -1022 {
        return 0.0;
    }
    if k > 1023 {
        return f64::MAX;
    }
    let pow2 = f64::from_bits(((k + 1023) as u64) << 52);
    sum * pow2
}

fn approx_cos_sin_quarter_turn(t: f64) -> (f64, f64) {
    let theta = t.clamp(0.0, 1.0) * HALF_PI;
    let x2 = theta * theta;
    let cos_v = 1.0 - x2 / 2.0 + (x2 * x2) / 24.0 - (x2 * x2 * x2) / 720.0
        + (x2 * x2 * x2 * x2) / 40_320.0
        - (x2 * x2 * x2 * x2 * x2) / 3_628_800.0;
    let sin_v = theta
        * (1.0 - x2 / 6.0 + (x2 * x2) / 120.0 - (x2 * x2 * x2) / 5_040.0
            + (x2 * x2 * x2 * x2) / 362_880.0
            - (x2 * x2 * x2 * x2 * x2) / 39_916_800.0);
    (cos_v.clamp(0.0, 1.0), sin_v.clamp(0.0, 1.0))
}

#[cfg(test)]
mod tests;
