#![cfg_attr(not(test), no_std)]

use core::error::Error;
use core::f64::consts::{FRAC_2_PI, FRAC_PI_2, LN_2, LN_10, PI, SQRT_2};
use core::fmt;

const MIN_SAMPLE_RATE_HZ: f32 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f32 = 384_000.0;
const MIN_THRESHOLD_DB: f32 = -120.0;
const MAX_THRESHOLD_DB: f32 = 0.0;
const MIN_RATIO: f32 = 1.0;
const MAX_RATIO: f32 = 100.0;
const MIN_RANGE_DB: f32 = -120.0;
const MAX_RANGE_DB: f32 = 0.0;
const MAX_ATTACK_MS: f32 = 500.0;
const MAX_HOLD_MS: f32 = 5_000.0;
const MAX_RELEASE_MS: f32 = 10_000.0;
const MIN_RMS_WINDOW_MS: f32 = 0.5;
const MAX_RMS_WINDOW_MS: f32 = 200.0;
const MIN_SIDECHAIN_HZ: f32 = 10.0;
const MIN_SIDECHAIN_Q: f32 = 0.1;
const MAX_SIDECHAIN_Q: f32 = 20.0;
const PEAK_DETECTOR_RELEASE_MS: f64 = 5.0;
const MIN_LINEAR_FLOOR: f64 = 1.0e-12;
const GAIN_OPEN_SNAP: f64 = 0.999;
const GAIN_CLOSED_EPSILON: f64 = 1.0e-4;
const INV_LN_2: f64 = 1.0 / LN_2;
const INV_LN_10: f64 = 1.0 / LN_10;

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GateExpanderError {
    InvalidSampleRate,
    InvalidOpenThreshold,
    InvalidCloseThreshold,
    InvalidRatio,
    InvalidRangeDb,
    InvalidAttackTime,
    InvalidHoldTime,
    InvalidReleaseTime,
    InvalidRmsWindow,
    InvalidSidechainCutoff,
    InvalidSidechainQ,
    InvalidSidechainBandOrder,
    InvalidStereoLink,
    BufferLengthMismatch,
}

impl GateExpanderError {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::InvalidSampleRate => "采样率必须为有限正数且处于有效范围内",
            Self::InvalidOpenThreshold => "开启阈值必须为有限数值且位于有效分贝范围内",
            Self::InvalidCloseThreshold => "关闭阈值必须为有限数值且不得高于开启阈值",
            Self::InvalidRatio => "扩展比率必须为有限数值且处于允许范围内",
            Self::InvalidRangeDb => "最大衰减范围必须为有限数值且位于允许区间内",
            Self::InvalidAttackTime => "启动时间必须为有限非负数且不超过上限",
            Self::InvalidHoldTime => "保持时间必须为有限非负数且不超过上限",
            Self::InvalidReleaseTime => "释放时间必须为有限非负数且不超过上限",
            Self::InvalidRmsWindow => "均方根检测窗口必须为有限正数且位于允许范围内",
            Self::InvalidSidechainCutoff => "侧链滤波截止频率必须为有限正数且低于奈奎斯特频率",
            Self::InvalidSidechainQ => "侧链滤波品质因数必须为有限正数且位于有效范围内",
            Self::InvalidSidechainBandOrder => "侧链带通高通频率必须低于低通频率",
            Self::InvalidStereoLink => "立体声链接权重必须为有限数值且位于零到一之间",
            Self::BufferLengthMismatch => "左右声道或外部侧链缓冲区长度不一致",
        }
    }
}

impl fmt::Display for GateExpanderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Error for GateExpanderError {}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Attack,
    Open,
    Hold,
    Release,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum DetectionMode {
    Peak,
    Rms,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum StereoLinkMode {
    LinkedMax,
    LinkedAverage,
    Independent,
    Weighted,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SidechainFilterMode {
    Bypass,
    HighPass,
    LowPass,
    BandPass,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum SidechainSource {
    Internal,
    External,
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GateExpanderConfig {
    pub sample_rate_hz: f32,
    pub open_threshold_db: f32,
    pub close_threshold_db: f32,
    pub ratio: f32,
    pub range_db: f32,
    pub attack_ms: f32,
    pub hold_ms: f32,
    pub release_ms: f32,
    pub detection_mode: DetectionMode,
    pub rms_window_ms: f32,
    pub stereo_link_mode: StereoLinkMode,
    pub stereo_link_amount: f32,
    pub sidechain_source: SidechainSource,
    pub sidechain_filter_mode: SidechainFilterMode,
    pub sidechain_highpass_hz: f32,
    pub sidechain_lowpass_hz: f32,
    pub sidechain_q: f32,
    pub sidechain_listen: bool,
    pub bypass: bool,
}

impl Default for GateExpanderConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            open_threshold_db: -30.0,
            close_threshold_db: -36.0,
            ratio: 4.0,
            range_db: -40.0,
            attack_ms: 1.0,
            hold_ms: 50.0,
            release_ms: 120.0,
            detection_mode: DetectionMode::Peak,
            rms_window_ms: 10.0,
            stereo_link_mode: StereoLinkMode::LinkedMax,
            stereo_link_amount: 1.0,
            sidechain_source: SidechainSource::Internal,
            sidechain_filter_mode: SidechainFilterMode::Bypass,
            sidechain_highpass_hz: 80.0,
            sidechain_lowpass_hz: 8_000.0,
            sidechain_q: 0.707_106_77,
            sidechain_listen: false,
            bypass: false,
        }
    }
}

impl GateExpanderConfig {
    pub fn hysteresis_db(&self) -> f32 {
        self.open_threshold_db - self.close_threshold_db
    }

    pub fn validate(&self) -> Result<(), GateExpanderError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(GateExpanderError::InvalidSampleRate);
        }
        if !self.open_threshold_db.is_finite()
            || self.open_threshold_db < MIN_THRESHOLD_DB
            || self.open_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(GateExpanderError::InvalidOpenThreshold);
        }
        if !self.close_threshold_db.is_finite()
            || self.close_threshold_db < MIN_THRESHOLD_DB
            || self.close_threshold_db > self.open_threshold_db
        {
            return Err(GateExpanderError::InvalidCloseThreshold);
        }
        if !self.ratio.is_finite() || self.ratio < MIN_RATIO || self.ratio > MAX_RATIO {
            return Err(GateExpanderError::InvalidRatio);
        }
        if !self.range_db.is_finite()
            || self.range_db < MIN_RANGE_DB
            || self.range_db > MAX_RANGE_DB
        {
            return Err(GateExpanderError::InvalidRangeDb);
        }
        if !self.attack_ms.is_finite() || self.attack_ms < 0.0 || self.attack_ms > MAX_ATTACK_MS {
            return Err(GateExpanderError::InvalidAttackTime);
        }
        if !self.hold_ms.is_finite() || self.hold_ms < 0.0 || self.hold_ms > MAX_HOLD_MS {
            return Err(GateExpanderError::InvalidHoldTime);
        }
        if !self.release_ms.is_finite() || self.release_ms < 0.0 || self.release_ms > MAX_RELEASE_MS
        {
            return Err(GateExpanderError::InvalidReleaseTime);
        }
        if !self.rms_window_ms.is_finite()
            || self.rms_window_ms < MIN_RMS_WINDOW_MS
            || self.rms_window_ms > MAX_RMS_WINDOW_MS
        {
            return Err(GateExpanderError::InvalidRmsWindow);
        }
        if !self.stereo_link_amount.is_finite()
            || self.stereo_link_amount < 0.0
            || self.stereo_link_amount > 1.0
        {
            return Err(GateExpanderError::InvalidStereoLink);
        }
        let nyquist = self.sample_rate_hz * 0.49;
        if !self.sidechain_highpass_hz.is_finite()
            || self.sidechain_highpass_hz < MIN_SIDECHAIN_HZ
            || self.sidechain_highpass_hz >= nyquist
            || !self.sidechain_lowpass_hz.is_finite()
            || self.sidechain_lowpass_hz < MIN_SIDECHAIN_HZ
            || self.sidechain_lowpass_hz >= nyquist
        {
            return Err(GateExpanderError::InvalidSidechainCutoff);
        }
        if !self.sidechain_q.is_finite()
            || self.sidechain_q < MIN_SIDECHAIN_Q
            || self.sidechain_q > MAX_SIDECHAIN_Q
        {
            return Err(GateExpanderError::InvalidSidechainQ);
        }
        if self.sidechain_filter_mode == SidechainFilterMode::BandPass
            && self.sidechain_highpass_hz >= self.sidechain_lowpass_hz
        {
            return Err(GateExpanderError::InvalidSidechainBandOrder);
        }
        Ok(())
    }
}

#[derive(Copy, Clone, Debug, PartialEq)]
pub struct GateTelemetry {
    pub left_state: GateState,
    pub right_state: GateState,
    pub left_detector_db: f32,
    pub right_detector_db: f32,
    pub left_gain_reduction_db: f32,
    pub right_gain_reduction_db: f32,
    pub left_gain_linear: f32,
    pub right_gain_linear: f32,
}

#[derive(Copy, Clone, Debug)]
struct BiquadStage {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
}

impl BiquadStage {
    fn unity() -> Self {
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

    fn set_highpass(&mut self, freq_hz: f64, sample_rate_hz: f64, q: f64) {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (1.0 + cos_w) * 0.5 * inv_a0;
        self.b1 = -(1.0 + cos_w) * inv_a0;
        self.b2 = (1.0 + cos_w) * 0.5 * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn set_lowpass(&mut self, freq_hz: f64, sample_rate_hz: f64, q: f64) {
        let omega = 2.0 * PI * freq_hz / sample_rate_hz;
        let (sin_w, cos_w) = sin_cos_f64(omega);
        let alpha = sin_w / (2.0 * q);
        let inv_a0 = 1.0 / (1.0 + alpha);
        self.b0 = (1.0 - cos_w) * 0.5 * inv_a0;
        self.b1 = (1.0 - cos_w) * inv_a0;
        self.b2 = (1.0 - cos_w) * 0.5 * inv_a0;
        self.a1 = (-2.0 * cos_w) * inv_a0;
        self.a2 = (1.0 - alpha) * inv_a0;
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    fn process(&mut self, input: f64) -> f64 {
        let output = self.b0 * input + self.z1;
        self.z1 = self.b1 * input - self.a1 * output + self.z2;
        self.z2 = self.b2 * input - self.a2 * output;
        output
    }

    fn magnitude_at(&self, freq_hz: f64, sample_rate_hz: f64) -> f64 {
        let w = 2.0 * PI * freq_hz / sample_rate_hz;
        let (s1, c1) = sin_cos_f64(w);
        let (s2, c2) = sin_cos_f64(2.0 * w);
        let num_re = self.b0 + self.b1 * c1 + self.b2 * c2;
        let num_im = -(self.b1 * s1 + self.b2 * s2);
        let den_re = 1.0 + self.a1 * c1 + self.a2 * c2;
        let den_im = -(self.a1 * s1 + self.a2 * s2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = (den_re * den_re + den_im * den_im).max(MIN_LINEAR_FLOOR);
        sqrt_f64(num_sq / den_sq)
    }
}

#[derive(Copy, Clone, Debug)]
struct SidechainFilterChannel {
    highpass: BiquadStage,
    lowpass: BiquadStage,
}

impl SidechainFilterChannel {
    fn new() -> Self {
        Self {
            highpass: BiquadStage::unity(),
            lowpass: BiquadStage::unity(),
        }
    }

    fn update(&mut self, config: &GateExpanderConfig) {
        let sr = config.sample_rate_hz as f64;
        let q = config.sidechain_q as f64;
        self.highpass
            .set_highpass(config.sidechain_highpass_hz as f64, sr, q);
        self.lowpass
            .set_lowpass(config.sidechain_lowpass_hz as f64, sr, q);
    }

    fn reset(&mut self) {
        self.highpass.reset();
        self.lowpass.reset();
    }

    fn process(&mut self, input: f64, mode: SidechainFilterMode) -> f64 {
        match mode {
            SidechainFilterMode::Bypass => input,
            SidechainFilterMode::HighPass => self.highpass.process(input),
            SidechainFilterMode::LowPass => self.lowpass.process(input),
            SidechainFilterMode::BandPass => {
                let hp = self.highpass.process(input);
                self.lowpass.process(hp)
            }
        }
    }

    fn magnitude_at(&self, freq_hz: f64, sample_rate_hz: f64, mode: SidechainFilterMode) -> f64 {
        match mode {
            SidechainFilterMode::Bypass => 1.0,
            SidechainFilterMode::HighPass => self.highpass.magnitude_at(freq_hz, sample_rate_hz),
            SidechainFilterMode::LowPass => self.lowpass.magnitude_at(freq_hz, sample_rate_hz),
            SidechainFilterMode::BandPass => {
                self.highpass.magnitude_at(freq_hz, sample_rate_hz)
                    * self.lowpass.magnitude_at(freq_hz, sample_rate_hz)
            }
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct ChannelDetector {
    peak_env: f64,
    rms_sq: f64,
}

impl ChannelDetector {
    fn new() -> Self {
        Self {
            peak_env: 0.0,
            rms_sq: 0.0,
        }
    }

    fn reset(&mut self) {
        self.peak_env = 0.0;
        self.rms_sq = 0.0;
    }

    fn update(
        &mut self,
        sample: f64,
        mode: DetectionMode,
        peak_release_coeff: f64,
        rms_coeff: f64,
    ) -> f64 {
        let abs_val = sample.abs();
        if abs_val > self.peak_env {
            self.peak_env = abs_val;
        } else {
            self.peak_env = abs_val + peak_release_coeff * (self.peak_env - abs_val);
        }
        let sq = sample * sample;
        self.rms_sq = sq + rms_coeff * (self.rms_sq - sq);
        match mode {
            DetectionMode::Peak => self.peak_env,
            DetectionMode::Rms => sqrt_f64(self.rms_sq.max(0.0)),
        }
    }
}

#[derive(Copy, Clone, Debug)]
struct ChannelGateEngine {
    state: GateState,
    hold_remaining: u32,
    gain_linear: f64,
    last_detector_db: f64,
    last_gain_reduction_db: f64,
}

impl ChannelGateEngine {
    fn new(initial_range_db: f64) -> Self {
        let floor_linear = db_to_linear(initial_range_db);
        Self {
            state: GateState::Closed,
            hold_remaining: 0,
            gain_linear: floor_linear,
            last_detector_db: MIN_THRESHOLD_DB as f64,
            last_gain_reduction_db: initial_range_db,
        }
    }

    fn reset(&mut self, initial_range_db: f64) {
        let floor_linear = db_to_linear(initial_range_db);
        self.state = GateState::Closed;
        self.hold_remaining = 0;
        self.gain_linear = floor_linear;
        self.last_detector_db = MIN_THRESHOLD_DB as f64;
        self.last_gain_reduction_db = initial_range_db;
    }

    fn step(
        &mut self,
        level_linear: f64,
        open_threshold_db: f64,
        close_threshold_db: f64,
        ratio: f64,
        range_db: f64,
        attack_coeff: f64,
        release_coeff: f64,
        hold_samples: u32,
    ) -> f64 {
        let level_db = linear_to_db(level_linear);
        self.last_detector_db = level_db;
        let closed_target_db =
            downward_expander_gain_db(level_db, close_threshold_db, ratio, range_db);
        let closed_target_linear = db_to_linear(closed_target_db);

        match self.state {
            GateState::Closed => {
                if level_db >= open_threshold_db {
                    self.hold_remaining = hold_samples;
                    if attack_coeff <= 0.0 {
                        self.gain_linear = 1.0;
                        self.state = GateState::Open;
                    } else {
                        self.state = GateState::Attack;
                        self.gain_linear = 1.0 + attack_coeff * (self.gain_linear - 1.0);
                        if self.gain_linear >= GAIN_OPEN_SNAP {
                            self.gain_linear = 1.0;
                            self.state = GateState::Open;
                        }
                    }
                } else {
                    let coeff = if closed_target_linear > self.gain_linear {
                        attack_coeff
                    } else {
                        release_coeff
                    };
                    self.gain_linear =
                        closed_target_linear + coeff * (self.gain_linear - closed_target_linear);
                }
            }
            GateState::Attack => {
                if level_db < close_threshold_db {
                    self.state = GateState::Release;
                    self.gain_linear = closed_target_linear
                        + release_coeff * (self.gain_linear - closed_target_linear);
                } else if attack_coeff <= 0.0 {
                    self.gain_linear = 1.0;
                    self.state = GateState::Open;
                } else {
                    self.gain_linear = 1.0 + attack_coeff * (self.gain_linear - 1.0);
                    if self.gain_linear >= GAIN_OPEN_SNAP {
                        self.gain_linear = 1.0;
                        self.state = GateState::Open;
                    }
                }
            }
            GateState::Open => {
                self.gain_linear = 1.0;
                if level_db < close_threshold_db {
                    if hold_samples > 0 {
                        self.hold_remaining = hold_samples.saturating_sub(1);
                        self.state = GateState::Hold;
                    } else {
                        self.state = GateState::Release;
                        self.gain_linear = closed_target_linear
                            + release_coeff * (self.gain_linear - closed_target_linear);
                    }
                }
            }
            GateState::Hold => {
                self.gain_linear = 1.0;
                if level_db >= open_threshold_db {
                    self.hold_remaining = hold_samples;
                    self.state = GateState::Open;
                } else if self.hold_remaining == 0 {
                    self.state = GateState::Release;
                    self.gain_linear = closed_target_linear
                        + release_coeff * (self.gain_linear - closed_target_linear);
                } else {
                    self.hold_remaining -= 1;
                }
            }
            GateState::Release => {
                if level_db >= open_threshold_db {
                    self.hold_remaining = hold_samples;
                    if attack_coeff <= 0.0 {
                        self.gain_linear = 1.0;
                        self.state = GateState::Open;
                    } else {
                        self.state = GateState::Attack;
                        self.gain_linear = 1.0 + attack_coeff * (self.gain_linear - 1.0);
                        if self.gain_linear >= GAIN_OPEN_SNAP {
                            self.gain_linear = 1.0;
                            self.state = GateState::Open;
                        }
                    }
                } else {
                    let coeff = if closed_target_linear > self.gain_linear {
                        attack_coeff
                    } else {
                        release_coeff
                    };
                    self.gain_linear =
                        closed_target_linear + coeff * (self.gain_linear - closed_target_linear);
                    if (self.gain_linear - closed_target_linear).abs() <= GAIN_CLOSED_EPSILON
                        && level_db < close_threshold_db
                    {
                        self.gain_linear = closed_target_linear;
                        self.state = GateState::Closed;
                    }
                }
            }
        }

        let min_gain = db_to_linear(range_db);
        self.gain_linear = self.gain_linear.clamp(min_gain, 1.0);
        self.last_gain_reduction_db = linear_to_db(self.gain_linear).clamp(range_db, 0.0);
        self.gain_linear
    }
}

#[derive(Copy, Clone, Debug)]
pub struct GateExpanderProcessor {
    config: GateExpanderConfig,
    attack_coeff: f64,
    release_coeff: f64,
    peak_release_coeff: f64,
    rms_coeff: f64,
    hold_samples: u32,
    sc_filter_left: SidechainFilterChannel,
    sc_filter_right: SidechainFilterChannel,
    detector_left: ChannelDetector,
    detector_right: ChannelDetector,
    engine_left: ChannelGateEngine,
    engine_right: ChannelGateEngine,
}

impl Default for GateExpanderProcessor {
    fn default() -> Self {
        let config = GateExpanderConfig::default();
        let mut proc = Self {
            config,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            peak_release_coeff: 0.0,
            rms_coeff: 0.0,
            hold_samples: 0,
            sc_filter_left: SidechainFilterChannel::new(),
            sc_filter_right: SidechainFilterChannel::new(),
            detector_left: ChannelDetector::new(),
            detector_right: ChannelDetector::new(),
            engine_left: ChannelGateEngine::new(config.range_db as f64),
            engine_right: ChannelGateEngine::new(config.range_db as f64),
        };
        proc.recompute_coefficients();
        proc
    }
}

impl GateExpanderProcessor {
    pub fn new(config: GateExpanderConfig) -> Result<Self, GateExpanderError> {
        config.validate()?;
        let mut proc = Self {
            config,
            attack_coeff: 0.0,
            release_coeff: 0.0,
            peak_release_coeff: 0.0,
            rms_coeff: 0.0,
            hold_samples: 0,
            sc_filter_left: SidechainFilterChannel::new(),
            sc_filter_right: SidechainFilterChannel::new(),
            detector_left: ChannelDetector::new(),
            detector_right: ChannelDetector::new(),
            engine_left: ChannelGateEngine::new(config.range_db as f64),
            engine_right: ChannelGateEngine::new(config.range_db as f64),
        };
        proc.recompute_coefficients();
        Ok(proc)
    }

    pub fn config(&self) -> &GateExpanderConfig {
        &self.config
    }

    pub fn set_config(&mut self, config: GateExpanderConfig) -> Result<(), GateExpanderError> {
        config.validate()?;
        self.config = config;
        self.recompute_coefficients();
        Ok(())
    }

    pub fn reset(&mut self) {
        self.sc_filter_left.reset();
        self.sc_filter_right.reset();
        self.detector_left.reset();
        self.detector_right.reset();
        let floor_db = self.config.range_db as f64;
        self.engine_left.reset(floor_db);
        self.engine_right.reset(floor_db);
    }

    pub fn telemetry(&self) -> GateTelemetry {
        GateTelemetry {
            left_state: self.engine_left.state,
            right_state: self.engine_right.state,
            left_detector_db: self.engine_left.last_detector_db as f32,
            right_detector_db: self.engine_right.last_detector_db as f32,
            left_gain_reduction_db: self.engine_left.last_gain_reduction_db as f32,
            right_gain_reduction_db: self.engine_right.last_gain_reduction_db as f32,
            left_gain_linear: self.engine_left.gain_linear as f32,
            right_gain_linear: self.engine_right.gain_linear as f32,
        }
    }

    pub fn sidechain_magnitude_response(&self, freq_hz: f32) -> f32 {
        if !freq_hz.is_finite() || freq_hz <= 0.0 {
            return 0.0;
        }
        self.sc_filter_left.magnitude_at(
            freq_hz as f64,
            self.config.sample_rate_hz as f64,
            self.config.sidechain_filter_mode,
        ) as f32
    }

    pub fn process_sample(&mut self, left: f32, right: f32) -> (f32, f32) {
        self.process_sample_with_sidechain(left, right, left, right)
    }

    pub fn process_sample_with_sidechain(
        &mut self,
        left: f32,
        right: f32,
        sc_left: f32,
        sc_right: f32,
    ) -> (f32, f32) {
        let in_l = sanitize_sample(left);
        let in_r = sanitize_sample(right);
        if self.config.bypass {
            return (in_l as f32, in_r as f32);
        }

        let (raw_key_l, raw_key_r) = match self.config.sidechain_source {
            SidechainSource::Internal => (in_l, in_r),
            SidechainSource::External => (sanitize_sample(sc_left), sanitize_sample(sc_right)),
        };

        let key_l = self
            .sc_filter_left
            .process(raw_key_l, self.config.sidechain_filter_mode);
        let key_r = self
            .sc_filter_right
            .process(raw_key_r, self.config.sidechain_filter_mode);

        let det_l = self.detector_left.update(
            key_l,
            self.config.detection_mode,
            self.peak_release_coeff,
            self.rms_coeff,
        );
        let det_r = self.detector_right.update(
            key_r,
            self.config.detection_mode,
            self.peak_release_coeff,
            self.rms_coeff,
        );

        let (linked_l, linked_r) = match self.config.stereo_link_mode {
            StereoLinkMode::LinkedMax => {
                let m = det_l.max(det_r);
                (m, m)
            }
            StereoLinkMode::LinkedAverage => {
                let avg = 0.5 * (det_l + det_r);
                (avg, avg)
            }
            StereoLinkMode::Independent => (det_l, det_r),
            StereoLinkMode::Weighted => {
                let m = det_l.max(det_r);
                let w = self.config.stereo_link_amount as f64;
                (det_l * (1.0 - w) + m * w, det_r * (1.0 - w) + m * w)
            }
        };

        let open_db = self.config.open_threshold_db as f64;
        let close_db = self.config.close_threshold_db as f64;
        let ratio = self.config.ratio as f64;
        let range_db = self.config.range_db as f64;

        let gain_l = self.engine_left.step(
            linked_l,
            open_db,
            close_db,
            ratio,
            range_db,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );
        let gain_r = self.engine_right.step(
            linked_r,
            open_db,
            close_db,
            ratio,
            range_db,
            self.attack_coeff,
            self.release_coeff,
            self.hold_samples,
        );

        if self.config.sidechain_listen {
            return (key_l as f32, key_r as f32);
        }

        ((in_l * gain_l) as f32, (in_r * gain_r) as f32)
    }

    pub fn process_block(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
    ) -> Result<(), GateExpanderError> {
        if left.len() != right.len() {
            return Err(GateExpanderError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (out_l, out_r) = self.process_sample(left[i], right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    pub fn process_block_with_sidechain(
        &mut self,
        left: &mut [f32],
        right: &mut [f32],
        sc_left: &[f32],
        sc_right: &[f32],
    ) -> Result<(), GateExpanderError> {
        if left.len() != right.len() || left.len() != sc_left.len() || left.len() != sc_right.len()
        {
            return Err(GateExpanderError::BufferLengthMismatch);
        }
        for i in 0..left.len() {
            let (out_l, out_r) =
                self.process_sample_with_sidechain(left[i], right[i], sc_left[i], sc_right[i]);
            left[i] = out_l;
            right[i] = out_r;
        }
        Ok(())
    }

    fn recompute_coefficients(&mut self) {
        let sr = self.config.sample_rate_hz as f64;
        self.attack_coeff = time_ms_to_coeff(self.config.attack_ms as f64, sr);
        self.release_coeff = time_ms_to_coeff(self.config.release_ms as f64, sr);
        self.peak_release_coeff = time_ms_to_coeff(PEAK_DETECTOR_RELEASE_MS, sr);
        self.rms_coeff = time_ms_to_coeff(self.config.rms_window_ms as f64, sr);
        let hold_f = (self.config.hold_ms as f64) * 0.001 * sr;
        self.hold_samples = if hold_f <= 0.0 {
            0
        } else {
            (hold_f + 0.5) as u32
        };
        self.sc_filter_left.update(&self.config);
        self.sc_filter_right.update(&self.config);
    }
}

pub fn downward_expander_gain_db(
    level_db: f64,
    threshold_db: f64,
    ratio: f64,
    range_db: f64,
) -> f64 {
    if level_db >= threshold_db || ratio <= 1.0 {
        return 0.0;
    }
    let under_db = threshold_db - level_db;
    let raw_attenuation_db = -under_db * (ratio - 1.0);
    raw_attenuation_db.clamp(range_db, 0.0)
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    pow10_f64(db * 0.05)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= MIN_LINEAR_FLOOR {
        return 20.0 * log10_f64(MIN_LINEAR_FLOOR);
    }
    20.0 * log10_f64(linear)
}

fn sanitize_sample(x: f32) -> f64 {
    if x.is_finite() { x as f64 } else { 0.0 }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz <= 0.0 {
        return 0.0;
    }
    let tau_samples = time_ms * 0.001 * sample_rate_hz;
    exp_f64(-1.0 / tau_samples)
}

fn sqrt_f64(x: f64) -> f64 {
    if x <= 0.0 || !x.is_finite() {
        return 0.0;
    }
    let bits = x.to_bits();
    let half_bits = ((bits >> 1) & 0x7fff_ffff_ffff_ffff) + 0x1ff8_0000_0000_0000;
    let mut y = f64::from_bits(half_bits);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y = 0.5 * (y + x / y);
    y
}

fn ldexp_f64(x: f64, exp: i32) -> f64 {
    if exp > 1023 {
        return f64::MAX;
    }
    if exp < -1022 {
        return 0.0;
    }
    let scale = f64::from_bits(((exp + 1023) as u64) << 52);
    x * scale
}

fn exp_f64(x: f64) -> f64 {
    let xc = x.clamp(-700.0, 700.0);
    let k_f = xc * INV_LN_2;
    let k = if k_f >= 0.0 {
        (k_f + 0.5) as i32
    } else {
        (k_f - 0.5) as i32
    };
    let r = xc - (k as f64) * LN_2;
    let p = 1.0
        + r * (1.0
            + r * (0.5
                + r * ((1.0 / 6.0)
                    + r * ((1.0 / 24.0)
                        + r * ((1.0 / 120.0)
                            + r * ((1.0 / 720.0)
                                + r * ((1.0 / 5_040.0)
                                    + r * ((1.0 / 40_320.0) + r * (1.0 / 362_880.0)))))))));
    ldexp_f64(p, k)
}

fn ln_f64(x: f64) -> f64 {
    if !x.is_finite() || x <= 0.0 {
        return -300.0;
    }
    let bits = x.to_bits();
    let mut k = ((bits >> 52) as i32) - 1023;
    let mut m = f64::from_bits((bits & 0x000f_ffff_ffff_ffff) | 0x3ff0_0000_0000_0000);
    if m > SQRT_2 {
        m *= 0.5;
        k += 1;
    }
    let u = (m - 1.0) / (m + 1.0);
    let u2 = u * u;
    let poly = 1.0
        + u2 * ((1.0 / 3.0)
            + u2 * ((1.0 / 5.0)
                + u2 * ((1.0 / 7.0)
                    + u2 * ((1.0 / 9.0) + u2 * ((1.0 / 11.0) + u2 * (1.0 / 13.0))))));
    2.0 * u * poly + (k as f64) * LN_2
}

fn pow10_f64(x: f64) -> f64 {
    exp_f64(x * LN_10)
}

fn log10_f64(x: f64) -> f64 {
    ln_f64(x) * INV_LN_10
}

fn sin_cos_f64(x: f64) -> (f64, f64) {
    let q_f = x * FRAC_2_PI;
    let q = if q_f >= 0.0 {
        (q_f + 0.5) as i64
    } else {
        (q_f - 0.5) as i64
    };
    let r = x - (q as f64) * FRAC_PI_2;
    let r2 = r * r;
    let s = r
        * (1.0
            - r2 * ((1.0 / 6.0)
                - r2 * ((1.0 / 120.0)
                    - r2 * ((1.0 / 5_040.0)
                        - r2 * ((1.0 / 362_880.0) - r2 * (1.0 / 39_916_800.0))))));
    let c = 1.0
        - r2 * (0.5
            - r2 * ((1.0 / 24.0)
                - r2 * ((1.0 / 720.0)
                    - r2 * ((1.0 / 40_320.0)
                        - r2 * ((1.0 / 3_628_800.0) - r2 * (1.0 / 479_001_600.0))))));
    match q.rem_euclid(4) {
        0 => (s, c),
        1 => (c, -s),
        2 => (-s, -c),
        _ => (-c, s),
    }
}

#[cfg(test)]
mod tests;
