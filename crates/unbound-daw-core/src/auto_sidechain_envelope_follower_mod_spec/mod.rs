use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};

const MIN_SAMPLE_RATE_HZ: f64 = 1_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MAX_TIME_CONSTANT_MS: f64 = 60_000.0;
const MAX_RMS_WINDOW_SAMPLES: usize = 65_536;
const MIN_FILTER_CUTOFF_HZ: f64 = 10.0;
const MIN_FILTER_Q: f64 = 0.1;
const MAX_FILTER_Q: f64 = 24.0;
const MIN_THRESHOLD_DB: f64 = -120.0;
const MAX_THRESHOLD_DB: f64 = 24.0;
const MIN_INPUT_GAIN_DB: f64 = -60.0;
const MAX_INPUT_GAIN_DB: f64 = 48.0;
const MAX_ABS_MOD_DEPTH: f64 = 4.0;
const MAX_ABS_OFFSET: f64 = 1_000_000.0;
const MAX_CHAIN_DEPTH_CAP: usize = 64;
const DENORMAL_FLOOR: f64 = 1.0e-30;
const RELEASE_IDLE_EPSILON: f64 = 1.0e-6;
const RMS_RECOMPUTE_INTERVAL: u64 = 4_096;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum SidechainModError {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    NonFiniteParameter {
        field: String,
        value: f64,
    },
    NegativeTimeConstant {
        field: String,
        value_ms: f64,
    },
    TimeConstantOutOfRange {
        field: String,
        value_ms: f64,
        max_ms: f64,
    },
    InvalidThresholdHysteresis {
        open_db: f64,
        close_db: f64,
    },
    ThresholdOutOfRange {
        field: String,
        value_db: f64,
    },
    InputGainOutOfRange {
        gain_db: f64,
    },
    InvalidRmsWindow {
        samples: usize,
    },
    InvalidFilterFrequency {
        cutoff_hz: f64,
        sample_rate_hz: f64,
    },
    InvalidFilterQ {
        q: f64,
    },
    InvalidEnvelopeCeiling {
        ceiling: f64,
    },
    InvalidParameterRange {
        target_id: String,
        min: f64,
        max: f64,
    },
    InvalidBaseValue {
        target_id: String,
        base: f64,
        min: f64,
        max: f64,
    },
    InvalidSlewRate {
        target_id: String,
        slew: f64,
    },
    InvalidCurveParameter {
        detail: String,
    },
    InvalidDepth {
        route_id: u64,
        depth: f64,
    },
    InvalidOffset {
        route_id: u64,
        offset: f64,
    },
    EmptyNodeId,
    DuplicateNodeId {
        node_id: String,
    },
    DuplicateRouteId {
        route_id: u64,
    },
    NodeNotFound {
        node_id: String,
    },
    RouteNotFound {
        route_id: u64,
    },
    SelfLoopRoute {
        node_id: String,
    },
    CycleDetected {
        cycle_path: Vec<String>,
    },
    MaxChainDepthExceeded {
        depth: usize,
        limit: usize,
    },
    SourceNotFollower {
        node_id: String,
    },
    TargetNotParameter {
        node_id: String,
    },
    StereoFrameLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    InvalidMaxChainDepth {
        limit: usize,
    },
    SnapshotMismatch {
        detail: String,
    },
}

impl Display for SidechainModError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率非法：{} Hz，必须在 {} Hz 至 {} Hz 之间且为有限值",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::NonFiniteParameter { field, value } => {
                write!(f, "参数 {} 必须为有限数值，当前值为 {}", field, value)
            }
            Self::NegativeTimeConstant { field, value_ms } => {
                write!(f, "时间常数 {} 不能为负数，当前值为 {} ms", field, value_ms)
            }
            Self::TimeConstantOutOfRange {
                field,
                value_ms,
                max_ms,
            } => write!(
                f,
                "时间常数 {} 超出上限：{} ms（最大允许 {} ms）",
                field, value_ms, max_ms
            ),
            Self::InvalidThresholdHysteresis { open_db, close_db } => write!(
                f,
                "滞回门限非法：关闭门限 {} dB 不能高于开启门限 {} dB",
                close_db, open_db
            ),
            Self::ThresholdOutOfRange { field, value_db } => write!(
                f,
                "门限参数 {} 超出范围：{} dB（允许范围 {} dB 至 {} dB）",
                field, value_db, MIN_THRESHOLD_DB, MAX_THRESHOLD_DB
            ),
            Self::InputGainOutOfRange { gain_db } => write!(
                f,
                "侧链输入增益超出范围：{} dB（允许范围 {} dB 至 {} dB）",
                gain_db, MIN_INPUT_GAIN_DB, MAX_INPUT_GAIN_DB
            ),
            Self::InvalidRmsWindow { samples } => write!(
                f,
                "均方根窗口长度非法：{} 个采样点（允许范围 1 至 {}）",
                samples, MAX_RMS_WINDOW_SAMPLES
            ),
            Self::InvalidFilterFrequency {
                cutoff_hz,
                sample_rate_hz,
            } => write!(
                f,
                "侧链滤波器截止频率非法：{} Hz（当前采样率 {} Hz，须大于等于 {} Hz 且低于奈奎斯特频率）",
                cutoff_hz, sample_rate_hz, MIN_FILTER_CUTOFF_HZ
            ),
            Self::InvalidFilterQ { q } => write!(
                f,
                "侧链滤波器品质因数 Q 非法：{}（允许范围 {} 至 {}）",
                q, MIN_FILTER_Q, MAX_FILTER_Q
            ),
            Self::InvalidEnvelopeCeiling { ceiling } => write!(
                f,
                "包络上限值非法：{}，必须为正有限数值且不超过 16.0",
                ceiling
            ),
            Self::InvalidParameterRange {
                target_id,
                min,
                max,
            } => write!(
                f,
                "目标参数 {} 的值域非法：最小值 {} 不小于最大值 {}",
                target_id, min, max
            ),
            Self::InvalidBaseValue {
                target_id,
                base,
                min,
                max,
            } => write!(
                f,
                "目标参数 {} 的基准值 {} 超出值域 [{}, {}]",
                target_id, base, min, max
            ),
            Self::InvalidSlewRate { target_id, slew } => write!(
                f,
                "目标参数 {} 的单步最大变化率非法：{}，必须为正有限数值",
                target_id, slew
            ),
            Self::InvalidCurveParameter { detail } => {
                write!(f, "曲线塑形参数非法：{}", detail)
            }
            Self::InvalidDepth { route_id, depth } => write!(
                f,
                "调制路由 {} 的深度值 {} 超出范围（允许 -{} 至 {}）",
                route_id, depth, MAX_ABS_MOD_DEPTH, MAX_ABS_MOD_DEPTH
            ),
            Self::InvalidOffset { route_id, offset } => write!(
                f,
                "调制路由 {} 的偏置值 {} 非法或超出上限",
                route_id, offset
            ),
            Self::EmptyNodeId => write!(f, "节点标识不能为空或仅包含空白字符"),
            Self::DuplicateNodeId { node_id } => write!(f, "节点标识重复：{}", node_id),
            Self::DuplicateRouteId { route_id } => write!(f, "调制路由标识重复：{}", route_id),
            Self::NodeNotFound { node_id } => write!(f, "未找到指定节点：{}", node_id),
            Self::RouteNotFound { route_id } => write!(f, "未找到指定调制路由：{}", route_id),
            Self::SelfLoopRoute { node_id } => {
                write!(f, "禁止自环调制路由：节点 {} 不能调制自身", node_id)
            }
            Self::CycleDetected { cycle_path } => {
                write!(f, "检测到调制图循环依赖：{}", cycle_path.join(" -> "))
            }
            Self::MaxChainDepthExceeded { depth, limit } => {
                write!(f, "调制级联深度 {} 超过最大限制 {}", depth, limit)
            }
            Self::SourceNotFollower { node_id } => {
                write!(f, "节点 {} 未配置侧链包络跟随器，不能作为调制源", node_id)
            }
            Self::TargetNotParameter { node_id } => {
                write!(f, "节点 {} 未配置可调制参数目标，不能作为调制目标", node_id)
            }
            Self::StereoFrameLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "立体声左右声道帧长度不一致：左声道 {}，右声道 {}",
                left_len, right_len
            ),
            Self::InvalidMaxChainDepth { limit } => write!(
                f,
                "最大级联深度配置非法：{}（允许范围 1 至 {}）",
                limit, MAX_CHAIN_DEPTH_CAP
            ),
            Self::SnapshotMismatch { detail } => {
                write!(f, "状态快照校验或恢复失败：{}", detail)
            }
        }
    }
}

impl Error for SidechainModError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DetectionMode {
    Peak,
    Rms,
    TruePeak,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StereoLinkMode {
    MonoSum,
    MaxChannel,
    LeftOnly,
    RightOnly,
    MidOnly,
    SideOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainFilterMode {
    Bypass,
    HighPass,
    LowPass,
    BandPass,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidechainFilterConfig {
    pub mode: SidechainFilterMode,
    pub cutoff_hz: f64,
    pub q: f64,
}

impl Default for SidechainFilterConfig {
    fn default() -> Self {
        Self {
            mode: SidechainFilterMode::Bypass,
            cutoff_hz: 120.0,
            q: 0.707_106_78,
        }
    }
}

impl SidechainFilterConfig {
    pub fn validate(&self, sample_rate_hz: f64) -> Result<(), SidechainModError> {
        if self.mode == SidechainFilterMode::Bypass {
            return Ok(());
        }
        if !self.cutoff_hz.is_finite() {
            return Err(SidechainModError::NonFiniteParameter {
                field: String::from("key_filter.cutoff_hz"),
                value: self.cutoff_hz,
            });
        }
        if !self.q.is_finite() {
            return Err(SidechainModError::NonFiniteParameter {
                field: String::from("key_filter.q"),
                value: self.q,
            });
        }
        let nyquist = sample_rate_hz * 0.49;
        if self.cutoff_hz < MIN_FILTER_CUTOFF_HZ || self.cutoff_hz >= nyquist {
            return Err(SidechainModError::InvalidFilterFrequency {
                cutoff_hz: self.cutoff_hz,
                sample_rate_hz,
            });
        }
        if self.q < MIN_FILTER_Q || self.q > MAX_FILTER_Q {
            return Err(SidechainModError::InvalidFilterQ { q: self.q });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadState {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
    bypass: bool,
}

impl BiquadState {
    fn from_config(config: &SidechainFilterConfig, sample_rate_hz: f64) -> Self {
        if config.mode == SidechainFilterMode::Bypass {
            return Self {
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
                z1: 0.0,
                z2: 0.0,
                bypass: true,
            };
        }
        let omega = 2.0 * std::f64::consts::PI * config.cutoff_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * config.q);
        let a0 = 1.0 + alpha;
        let (b0, b1, b2) = match config.mode {
            SidechainFilterMode::HighPass => {
                ((1.0 + cos_w) * 0.5, -(1.0 + cos_w), (1.0 + cos_w) * 0.5)
            }
            SidechainFilterMode::LowPass => ((1.0 - cos_w) * 0.5, 1.0 - cos_w, (1.0 - cos_w) * 0.5),
            SidechainFilterMode::BandPass => (alpha, 0.0, -alpha),
            SidechainFilterMode::Bypass => (1.0, 0.0, 0.0),
        };
        let a1 = -2.0 * cos_w;
        let a2 = 1.0 - alpha;
        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
            z1: 0.0,
            z2: 0.0,
            bypass: false,
        }
    }

    fn process(&mut self, input: f64) -> f64 {
        if self.bypass {
            return input;
        }
        let out = self.b0 * input + self.z1;
        let next_z1 = self.b1 * input - self.a1 * out + self.z2;
        let next_z2 = self.b2 * input - self.a2 * out;
        self.z1 = flush_denormal(next_z1);
        self.z2 = flush_denormal(next_z2);
        if out.is_finite() {
            flush_denormal(out)
        } else {
            self.z1 = 0.0;
            self.z2 = 0.0;
            0.0
        }
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum EnvelopeStage {
    Idle,
    Attack,
    Hold,
    Release,
}

impl EnvelopeStage {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Attack => "起音",
            Self::Hold => "保持",
            Self::Release => "释放",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeFollowerConfig {
    pub sample_rate_hz: f64,
    pub detection_mode: DetectionMode,
    pub stereo_link: StereoLinkMode,
    pub rms_window_samples: usize,
    pub key_filter: SidechainFilterConfig,
    pub input_gain_db: f64,
    pub open_threshold_db: f64,
    pub close_threshold_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub output_smooth_ms: f64,
    pub retrigger_on_rising_peak: bool,
    pub max_envelope_ceiling: f64,
}

impl Default for EnvelopeFollowerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            detection_mode: DetectionMode::Peak,
            stereo_link: StereoLinkMode::MaxChannel,
            rms_window_samples: 64,
            key_filter: SidechainFilterConfig::default(),
            input_gain_db: 0.0,
            open_threshold_db: -30.0,
            close_threshold_db: -36.0,
            attack_ms: 5.0,
            hold_ms: 20.0,
            release_ms: 120.0,
            output_smooth_ms: 2.0,
            retrigger_on_rising_peak: true,
            max_envelope_ceiling: 1.0,
        }
    }
}

impl EnvelopeFollowerConfig {
    pub fn validate(&self) -> Result<(), SidechainModError> {
        if !self.sample_rate_hz.is_finite()
            || self.sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SidechainModError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        validate_finite("input_gain_db", self.input_gain_db)?;
        if self.input_gain_db < MIN_INPUT_GAIN_DB || self.input_gain_db > MAX_INPUT_GAIN_DB {
            return Err(SidechainModError::InputGainOutOfRange {
                gain_db: self.input_gain_db,
            });
        }
        validate_finite("open_threshold_db", self.open_threshold_db)?;
        validate_finite("close_threshold_db", self.close_threshold_db)?;
        if self.open_threshold_db < MIN_THRESHOLD_DB || self.open_threshold_db > MAX_THRESHOLD_DB {
            return Err(SidechainModError::ThresholdOutOfRange {
                field: String::from("open_threshold_db"),
                value_db: self.open_threshold_db,
            });
        }
        if self.close_threshold_db < MIN_THRESHOLD_DB || self.close_threshold_db > MAX_THRESHOLD_DB
        {
            return Err(SidechainModError::ThresholdOutOfRange {
                field: String::from("close_threshold_db"),
                value_db: self.close_threshold_db,
            });
        }
        if self.close_threshold_db > self.open_threshold_db {
            return Err(SidechainModError::InvalidThresholdHysteresis {
                open_db: self.open_threshold_db,
                close_db: self.close_threshold_db,
            });
        }
        validate_time_constant("attack_ms", self.attack_ms)?;
        validate_time_constant("hold_ms", self.hold_ms)?;
        validate_time_constant("release_ms", self.release_ms)?;
        validate_time_constant("output_smooth_ms", self.output_smooth_ms)?;
        if self.rms_window_samples == 0 || self.rms_window_samples > MAX_RMS_WINDOW_SAMPLES {
            return Err(SidechainModError::InvalidRmsWindow {
                samples: self.rms_window_samples,
            });
        }
        self.key_filter.validate(self.sample_rate_hz)?;
        if !self.max_envelope_ceiling.is_finite()
            || self.max_envelope_ceiling <= 0.0
            || self.max_envelope_ceiling > 16.0
        {
            return Err(SidechainModError::InvalidEnvelopeCeiling {
                ceiling: self.max_envelope_ceiling,
            });
        }
        Ok(())
    }

    pub fn hysteresis_width_db(&self) -> f64 {
        self.open_threshold_db - self.close_threshold_db
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowerStepOutput {
    pub detected_level: f64,
    pub raw_envelope: f64,
    pub smoothed_envelope: f64,
    pub normalized_envelope: f64,
    pub stage: EnvelopeStage,
    pub gate_open: bool,
    pub non_finite_sanitized: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainEnvelopeFollower {
    config: EnvelopeFollowerConfig,
    input_gain_linear: f64,
    open_threshold_linear: f64,
    close_threshold_linear: f64,
    attack_coeff: f64,
    release_coeff: f64,
    output_smooth_coeff: f64,
    hold_samples_total: u64,
    key_filter: BiquadState,
    rms_ring: Vec<f64>,
    rms_write_index: usize,
    rms_filled: usize,
    rms_sum_squares: f64,
    true_peak_history: [f64; 4],
    true_peak_filled: usize,
    stage: EnvelopeStage,
    gate_open: bool,
    raw_envelope: f64,
    smoothed_envelope: f64,
    hold_level: f64,
    hold_remaining: u64,
    last_detected_level: f64,
    peak_envelope_observed: f64,
    samples_processed: u64,
    non_finite_input_count: u64,
    gate_open_count: u64,
    gate_close_count: u64,
    hysteresis_chatter_suppressed_count: u64,
}

impl SidechainEnvelopeFollower {
    pub fn new(config: EnvelopeFollowerConfig) -> Result<Self, SidechainModError> {
        config.validate()?;
        let input_gain_linear = db_to_linear(config.input_gain_db);
        let open_threshold_linear = db_to_linear(config.open_threshold_db);
        let close_threshold_linear = db_to_linear(config.close_threshold_db);
        let attack_coeff = time_ms_to_coeff(config.attack_ms, config.sample_rate_hz);
        let release_coeff = time_ms_to_coeff(config.release_ms, config.sample_rate_hz);
        let output_smooth_coeff = time_ms_to_coeff(config.output_smooth_ms, config.sample_rate_hz);
        let hold_samples_total = ((config.hold_ms * 0.001) * config.sample_rate_hz).round() as u64;
        let key_filter = BiquadState::from_config(&config.key_filter, config.sample_rate_hz);
        let rms_ring = vec![0.0; config.rms_window_samples];
        Ok(Self {
            config,
            input_gain_linear,
            open_threshold_linear,
            close_threshold_linear,
            attack_coeff,
            release_coeff,
            output_smooth_coeff,
            hold_samples_total,
            key_filter,
            rms_ring,
            rms_write_index: 0,
            rms_filled: 0,
            rms_sum_squares: 0.0,
            true_peak_history: [0.0; 4],
            true_peak_filled: 0,
            stage: EnvelopeStage::Idle,
            gate_open: false,
            raw_envelope: 0.0,
            smoothed_envelope: 0.0,
            hold_level: 0.0,
            hold_remaining: 0,
            last_detected_level: 0.0,
            peak_envelope_observed: 0.0,
            samples_processed: 0,
            non_finite_input_count: 0,
            gate_open_count: 0,
            gate_close_count: 0,
            hysteresis_chatter_suppressed_count: 0,
        })
    }

    pub fn config(&self) -> &EnvelopeFollowerConfig {
        &self.config
    }

    pub fn stage(&self) -> EnvelopeStage {
        self.stage
    }

    pub fn is_gate_open(&self) -> bool {
        self.gate_open
    }

    pub fn current_envelope(&self) -> f64 {
        self.smoothed_envelope
    }

    pub fn current_normalized_envelope(&self) -> f64 {
        (self.smoothed_envelope / self.config.max_envelope_ceiling).clamp(0.0, 1.0)
    }

    pub fn reset(&mut self) {
        self.key_filter.reset();
        for slot in &mut self.rms_ring {
            *slot = 0.0;
        }
        self.rms_write_index = 0;
        self.rms_filled = 0;
        self.rms_sum_squares = 0.0;
        self.true_peak_history = [0.0; 4];
        self.true_peak_filled = 0;
        self.stage = EnvelopeStage::Idle;
        self.gate_open = false;
        self.raw_envelope = 0.0;
        self.smoothed_envelope = 0.0;
        self.hold_level = 0.0;
        self.hold_remaining = 0;
        self.last_detected_level = 0.0;
        self.peak_envelope_observed = 0.0;
        self.samples_processed = 0;
        self.non_finite_input_count = 0;
        self.gate_open_count = 0;
        self.gate_close_count = 0;
        self.hysteresis_chatter_suppressed_count = 0;
    }

    pub fn process_stereo_sample(&mut self, left: f64, right: f64) -> FollowerStepOutput {
        let mut sanitized = false;
        let clean_l = if left.is_finite() {
            flush_denormal(left)
        } else {
            sanitized = true;
            0.0
        };
        let clean_r = if right.is_finite() {
            flush_denormal(right)
        } else {
            sanitized = true;
            0.0
        };
        let linked = match self.config.stereo_link {
            StereoLinkMode::MonoSum => 0.5 * (clean_l + clean_r),
            StereoLinkMode::MaxChannel => {
                if clean_l.abs() >= clean_r.abs() {
                    clean_l
                } else {
                    clean_r
                }
            }
            StereoLinkMode::LeftOnly => clean_l,
            StereoLinkMode::RightOnly => clean_r,
            StereoLinkMode::MidOnly => 0.5 * (clean_l + clean_r),
            StereoLinkMode::SideOnly => 0.5 * (clean_l - clean_r),
        };
        self.process_mono_internal(linked, sanitized)
    }

    pub fn process_sample(&mut self, sample: f64) -> FollowerStepOutput {
        if sample.is_finite() {
            self.process_mono_internal(flush_denormal(sample), false)
        } else {
            self.process_mono_internal(0.0, true)
        }
    }

    pub fn process_stereo_block(
        &mut self,
        left: &[f64],
        right: &[f64],
    ) -> Result<Vec<FollowerStepOutput>, SidechainModError> {
        if left.len() != right.len() {
            return Err(SidechainModError::StereoFrameLengthMismatch {
                left_len: left.len(),
                right_len: right.len(),
            });
        }
        let mut outputs = Vec::with_capacity(left.len());
        for (&l, &r) in left.iter().zip(right.iter()) {
            outputs.push(self.process_stereo_sample(l, r));
        }
        Ok(outputs)
    }

    fn process_mono_internal(
        &mut self,
        clean_sample: f64,
        non_finite_sanitized: bool,
    ) -> FollowerStepOutput {
        if non_finite_sanitized {
            self.non_finite_input_count = self.non_finite_input_count.saturating_add(1);
        }
        self.samples_processed = self.samples_processed.saturating_add(1);
        let gained = flush_denormal(clean_sample * self.input_gain_linear);
        let filtered = self.key_filter.process(gained);
        let detected = self
            .detect_level(filtered)
            .min(self.config.max_envelope_ceiling);
        self.last_detected_level = detected;
        self.advance_stage_machine(detected);
        self.raw_envelope = flush_denormal(
            self.raw_envelope
                .clamp(0.0, self.config.max_envelope_ceiling),
        );
        self.smoothed_envelope = flush_denormal(
            (self.smoothed_envelope
                + self.output_smooth_coeff * (self.raw_envelope - self.smoothed_envelope))
                .clamp(0.0, self.config.max_envelope_ceiling),
        );
        if self.smoothed_envelope > self.peak_envelope_observed {
            self.peak_envelope_observed = self.smoothed_envelope;
        }
        let normalized = self.current_normalized_envelope();
        FollowerStepOutput {
            detected_level: detected,
            raw_envelope: self.raw_envelope,
            smoothed_envelope: self.smoothed_envelope,
            normalized_envelope: normalized,
            stage: self.stage,
            gate_open: self.gate_open,
            non_finite_sanitized,
        }
    }

    fn detect_level(&mut self, sample: f64) -> f64 {
        match self.config.detection_mode {
            DetectionMode::Peak => sample.abs(),
            DetectionMode::Rms => self.detect_rms(sample),
            DetectionMode::TruePeak => self.detect_true_peak(sample),
        }
    }

    fn detect_rms(&mut self, sample: f64) -> f64 {
        let sq = sample * sample;
        let window_len = self.rms_ring.len();
        if self.rms_filled < window_len {
            self.rms_ring[self.rms_write_index] = sq;
            self.rms_sum_squares += sq;
            self.rms_filled += 1;
        } else {
            let old = self.rms_ring[self.rms_write_index];
            self.rms_ring[self.rms_write_index] = sq;
            self.rms_sum_squares = (self.rms_sum_squares - old + sq).max(0.0);
        }
        self.rms_write_index = (self.rms_write_index + 1) % window_len;
        if self
            .samples_processed
            .is_multiple_of(RMS_RECOMPUTE_INTERVAL)
        {
            let mut exact_sum = 0.0;
            for &v in &self.rms_ring[..self.rms_filled] {
                exact_sum += v;
            }
            self.rms_sum_squares = exact_sum.max(0.0);
        }
        let denom = self.rms_filled.max(1) as f64;
        (self.rms_sum_squares / denom).sqrt()
    }

    fn detect_true_peak(&mut self, sample: f64) -> f64 {
        self.true_peak_history[0] = self.true_peak_history[1];
        self.true_peak_history[1] = self.true_peak_history[2];
        self.true_peak_history[2] = self.true_peak_history[3];
        self.true_peak_history[3] = sample;
        if self.true_peak_filled < 4 {
            self.true_peak_filled += 1;
            if self.true_peak_filled < 4 {
                return sample.abs();
            }
        }
        let y0 = self.true_peak_history[0];
        let y1 = self.true_peak_history[1];
        let y2 = self.true_peak_history[2];
        let y3 = self.true_peak_history[3];
        let mut max_peak = y1.abs().max(y2.abs()).max(sample.abs());
        for step in 1..4 {
            let t = (step as f64) * 0.25;
            let interp = catmull_rom(y0, y1, y2, y3, t).abs();
            if interp > max_peak {
                max_peak = interp;
            }
        }
        max_peak
    }

    fn advance_stage_machine(&mut self, detected: f64) {
        let in_hysteresis_band =
            detected >= self.close_threshold_linear && detected < self.open_threshold_linear;
        match self.stage {
            EnvelopeStage::Idle => {
                if detected >= self.open_threshold_linear {
                    self.gate_open = true;
                    self.gate_open_count = self.gate_open_count.saturating_add(1);
                    self.stage = EnvelopeStage::Attack;
                    self.raw_envelope =
                        self.raw_envelope + self.attack_coeff * (detected - self.raw_envelope);
                    self.hold_level = self.raw_envelope;
                    self.hold_remaining = self.hold_samples_total;
                } else {
                    if in_hysteresis_band {
                        self.hysteresis_chatter_suppressed_count =
                            self.hysteresis_chatter_suppressed_count.saturating_add(1);
                    }
                    self.raw_envelope = 0.0;
                }
            }
            EnvelopeStage::Attack => {
                if detected >= self.raw_envelope {
                    self.raw_envelope =
                        self.raw_envelope + self.attack_coeff * (detected - self.raw_envelope);
                    self.hold_level = self.raw_envelope;
                    self.hold_remaining = self.hold_samples_total;
                } else if self.hold_samples_total > 0 {
                    self.stage = EnvelopeStage::Hold;
                    self.hold_level = self.raw_envelope;
                    self.hold_remaining = self.hold_samples_total;
                    if in_hysteresis_band {
                        self.hysteresis_chatter_suppressed_count =
                            self.hysteresis_chatter_suppressed_count.saturating_add(1);
                    }
                } else if detected < self.close_threshold_linear {
                    self.stage = EnvelopeStage::Release;
                    self.raw_envelope =
                        self.raw_envelope + self.release_coeff * (detected - self.raw_envelope);
                } else {
                    if in_hysteresis_band {
                        self.hysteresis_chatter_suppressed_count =
                            self.hysteresis_chatter_suppressed_count.saturating_add(1);
                    }
                    self.raw_envelope =
                        self.raw_envelope + self.release_coeff * (detected - self.raw_envelope);
                }
            }
            EnvelopeStage::Hold => {
                if self.config.retrigger_on_rising_peak
                    && detected >= self.open_threshold_linear
                    && detected > self.hold_level
                {
                    self.stage = EnvelopeStage::Attack;
                    self.raw_envelope =
                        self.raw_envelope + self.attack_coeff * (detected - self.raw_envelope);
                    self.hold_level = self.raw_envelope;
                    self.hold_remaining = self.hold_samples_total;
                } else {
                    if in_hysteresis_band {
                        self.hysteresis_chatter_suppressed_count =
                            self.hysteresis_chatter_suppressed_count.saturating_add(1);
                    }
                    if self.hold_remaining > 1 {
                        self.hold_remaining -= 1;
                        self.raw_envelope = self.hold_level;
                    } else {
                        self.hold_remaining = 0;
                        if detected >= self.open_threshold_linear {
                            self.stage = EnvelopeStage::Attack;
                            self.raw_envelope = self.raw_envelope
                                + self.attack_coeff * (detected - self.raw_envelope);
                            self.hold_level = self.raw_envelope;
                            self.hold_remaining = self.hold_samples_total;
                        } else if detected < self.close_threshold_linear {
                            self.stage = EnvelopeStage::Release;
                            self.raw_envelope =
                                self.raw_envelope + self.release_coeff * (0.0 - self.raw_envelope);
                        } else {
                            self.raw_envelope = self.hold_level;
                        }
                    }
                }
            }
            EnvelopeStage::Release => {
                if detected >= self.open_threshold_linear {
                    self.stage = EnvelopeStage::Attack;
                    self.raw_envelope =
                        self.raw_envelope + self.attack_coeff * (detected - self.raw_envelope);
                    self.hold_level = self.raw_envelope;
                    self.hold_remaining = self.hold_samples_total;
                } else {
                    if in_hysteresis_band {
                        self.hysteresis_chatter_suppressed_count =
                            self.hysteresis_chatter_suppressed_count.saturating_add(1);
                    }
                    let target = if detected < self.close_threshold_linear {
                        0.0
                    } else {
                        detected
                    };
                    self.raw_envelope =
                        self.raw_envelope + self.release_coeff * (target - self.raw_envelope);
                    if self.raw_envelope <= RELEASE_IDLE_EPSILON
                        && detected < self.close_threshold_linear
                    {
                        self.raw_envelope = 0.0;
                        self.stage = EnvelopeStage::Idle;
                        if self.gate_open {
                            self.gate_open = false;
                            self.gate_close_count = self.gate_close_count.saturating_add(1);
                        }
                    }
                }
            }
        }
    }

    pub fn snapshot(&self, node_id: &str) -> FollowerStateSnapshot {
        FollowerStateSnapshot {
            node_id: String::from(node_id),
            detection_mode: self.config.detection_mode,
            stage: self.stage,
            gate_open: self.gate_open,
            last_detected_level: normalize_zero(self.last_detected_level),
            raw_envelope: normalize_zero(self.raw_envelope),
            smoothed_envelope: normalize_zero(self.smoothed_envelope),
            normalized_envelope: normalize_zero(self.current_normalized_envelope()),
            hold_remaining: self.hold_remaining,
            peak_envelope_observed: normalize_zero(self.peak_envelope_observed),
            samples_processed: self.samples_processed,
            non_finite_input_count: self.non_finite_input_count,
            gate_open_count: self.gate_open_count,
            gate_close_count: self.gate_close_count,
            hysteresis_chatter_suppressed_count: self.hysteresis_chatter_suppressed_count,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModulationPolarity {
    UnipolarPositive,
    UnipolarInverted,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveShape {
    Linear,
    Exponential { exponent: f64 },
    Logarithmic { steepness: f64 },
    SCurve { tension: f64 },
    Stepped { steps: u16 },
    Deadzone { lower: f64, upper: f64 },
}

impl CurveShape {
    pub fn validate(&self) -> Result<(), SidechainModError> {
        match *self {
            Self::Linear => Ok(()),
            Self::Exponential { exponent } => {
                if !exponent.is_finite() || exponent <= 0.0 || exponent > 16.0 {
                    return Err(SidechainModError::InvalidCurveParameter {
                        detail: format!("指数曲线幂次 {} 非法（允许范围 (0.0, 16.0]）", exponent),
                    });
                }
                Ok(())
            }
            Self::Logarithmic { steepness } => {
                if !steepness.is_finite() || steepness <= 0.0 || steepness > 100.0 {
                    return Err(SidechainModError::InvalidCurveParameter {
                        detail: format!("对数曲线陡度 {} 非法（允许范围 (0.0, 100.0]）", steepness),
                    });
                }
                Ok(())
            }
            Self::SCurve { tension } => {
                if !tension.is_finite() || tension <= 0.0 || tension > 20.0 {
                    return Err(SidechainModError::InvalidCurveParameter {
                        detail: format!("S 型曲线张力 {} 非法（允许范围 (0.0, 20.0]）", tension),
                    });
                }
                Ok(())
            }
            Self::Stepped { steps } => {
                if steps < 2 || steps > 1024 {
                    return Err(SidechainModError::InvalidCurveParameter {
                        detail: format!("阶梯量化步数 {} 非法（允许范围 2 至 1024）", steps),
                    });
                }
                Ok(())
            }
            Self::Deadzone { lower, upper } => {
                if !lower.is_finite()
                    || !upper.is_finite()
                    || lower < 0.0
                    || upper > 1.0
                    || lower >= upper
                {
                    return Err(SidechainModError::InvalidCurveParameter {
                        detail: format!(
                            "死区曲线区间 [{}, {}] 非法（须满足 0.0 <= lower < upper <= 1.0）",
                            lower, upper
                        ),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn apply(&self, normalized_input: f64) -> f64 {
        let x = if normalized_input.is_finite() {
            normalized_input.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let y = match *self {
            Self::Linear => x,
            Self::Exponential { exponent } => x.powf(exponent),
            Self::Logarithmic { steepness } => {
                let denom = (1.0 + steepness).ln();
                if denom > 0.0 {
                    (1.0 + steepness * x).ln() / denom
                } else {
                    x
                }
            }
            Self::SCurve { tension } => {
                let half_t = 0.5 * tension;
                let norm = half_t.tanh();
                if norm.abs() > 1.0e-12 {
                    0.5 + 0.5 * (tension * (x - 0.5)).tanh() / norm
                } else {
                    x
                }
            }
            Self::Stepped { steps } => {
                let intervals = (steps - 1) as f64;
                (x * intervals).round() / intervals
            }
            Self::Deadzone { lower, upper } => {
                if x <= lower {
                    0.0
                } else if x >= upper {
                    1.0
                } else {
                    (x - lower) / (upper - lower)
                }
            }
        };
        if y.is_finite() {
            y.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetCombineMode {
    Additive,
    Multiplicative,
    HighestPriorityWins,
    MaxAbsDeviation,
    Average,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClampMode {
    HardClamp,
    SoftClip,
    RejectOverflow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetParameterSpec {
    pub node_id: String,
    pub label_zh: String,
    pub base_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub combine_mode: TargetCombineMode,
    pub clamp_mode: ClampMode,
    pub max_slew_per_step: Option<f64>,
}

impl TargetParameterSpec {
    pub fn validate(&self) -> Result<(), SidechainModError> {
        validate_node_id(&self.node_id)?;
        validate_finite("min_value", self.min_value)?;
        validate_finite("max_value", self.max_value)?;
        validate_finite("base_value", self.base_value)?;
        if self.min_value >= self.max_value {
            return Err(SidechainModError::InvalidParameterRange {
                target_id: self.node_id.clone(),
                min: self.min_value,
                max: self.max_value,
            });
        }
        if self.base_value < self.min_value || self.base_value > self.max_value {
            return Err(SidechainModError::InvalidBaseValue {
                target_id: self.node_id.clone(),
                base: self.base_value,
                min: self.min_value,
                max: self.max_value,
            });
        }
        if let Some(slew) = self.max_slew_per_step {
            if !slew.is_finite() || slew <= 0.0 {
                return Err(SidechainModError::InvalidSlewRate {
                    target_id: self.node_id.clone(),
                    slew,
                });
            }
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        self.max_value - self.min_value
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModulationRoute {
    pub route_id: u64,
    pub source_id: String,
    pub target_id: String,
    pub depth: f64,
    pub polarity: ModulationPolarity,
    pub offset: f64,
    pub curve: CurveShape,
    pub enabled: bool,
    pub priority: u32,
}

impl ModulationRoute {
    pub fn validate(&self) -> Result<(), SidechainModError> {
        validate_node_id(&self.source_id)?;
        validate_node_id(&self.target_id)?;
        if self.source_id == self.target_id {
            return Err(SidechainModError::SelfLoopRoute {
                node_id: self.source_id.clone(),
            });
        }
        if !self.depth.is_finite() || self.depth.abs() > MAX_ABS_MOD_DEPTH {
            return Err(SidechainModError::InvalidDepth {
                route_id: self.route_id,
                depth: self.depth,
            });
        }
        if !self.offset.is_finite() || self.offset.abs() > MAX_ABS_OFFSET {
            return Err(SidechainModError::InvalidOffset {
                route_id: self.route_id,
                offset: self.offset,
            });
        }
        self.curve.validate()?;
        Ok(())
    }

    pub fn compute_modulation_delta(&self, normalized_envelope: f64, target_span: f64) -> f64 {
        let shaped = self.curve.apply(normalized_envelope);
        let polarized = match self.polarity {
            ModulationPolarity::UnipolarPositive => shaped,
            ModulationPolarity::UnipolarInverted => 1.0 - shaped,
            ModulationPolarity::Bipolar => shaped * 2.0 - 1.0,
        };
        let delta = polarized * self.depth * target_span + self.offset;
        if delta.is_finite() {
            flush_denormal(delta)
        } else {
            0.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictKind {
    MultiSourceContention,
    UpperBoundClamped,
    LowerBoundClamped,
    SoftClipped,
    OverflowRejected,
    SlewRateLimited,
}

impl ConflictKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MultiSourceContention => "多源路由竞争",
            Self::UpperBoundClamped => "上限硬钳位",
            Self::LowerBoundClamped => "下限硬钳位",
            Self::SoftClipped => "软饱和钳位",
            Self::OverflowRejected => "越界拒绝并回退钳位",
            Self::SlewRateLimited => "单步变化率限幅",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConflictRecord {
    pub target_id: String,
    pub route_ids: Vec<u64>,
    pub kind: ConflictKind,
    pub raw_value: f64,
    pub clamped_value: f64,
    pub clamp_delta: f64,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeKind {
    FollowerSource,
    ParameterTarget,
    RelayNode,
}

#[derive(Debug, Clone, PartialEq)]
struct RelayBridgeConfig {
    output_scale: f64,
}

#[derive(Debug, Clone, PartialEq)]
struct TargetRuntimeState {
    spec: TargetParameterSpec,
    current_value: f64,
    last_raw_value: f64,
    clamp_count: u64,
    contention_count: u64,
    overflow_rejected_count: u64,
    slew_limited_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DagValidationReport {
    pub topological_order: Vec<String>,
    pub max_depth_observed: usize,
    pub node_count: usize,
    pub active_route_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TickEvaluationResult {
    pub tick_index: u64,
    pub follower_outputs: BTreeMap<String, FollowerStepOutput>,
    pub target_values: BTreeMap<String, f64>,
    pub conflicts: Vec<ConflictRecord>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowerStateSnapshot {
    pub node_id: String,
    pub detection_mode: DetectionMode,
    pub stage: EnvelopeStage,
    pub gate_open: bool,
    pub last_detected_level: f64,
    pub raw_envelope: f64,
    pub smoothed_envelope: f64,
    pub normalized_envelope: f64,
    pub hold_remaining: u64,
    pub peak_envelope_observed: f64,
    pub samples_processed: u64,
    pub non_finite_input_count: u64,
    pub gate_open_count: u64,
    pub gate_close_count: u64,
    pub hysteresis_chatter_suppressed_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetStateSnapshot {
    pub node_id: String,
    pub base_value: f64,
    pub current_value: f64,
    pub last_raw_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub clamp_count: u64,
    pub contention_count: u64,
    pub overflow_rejected_count: u64,
    pub slew_limited_count: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainModSnapshot {
    pub tick_index: u64,
    pub topological_order: Vec<String>,
    pub followers: BTreeMap<String, FollowerStateSnapshot>,
    pub targets: BTreeMap<String, TargetStateSnapshot>,
    pub active_route_ids: BTreeSet<u64>,
    pub state_hash: u64,
}

impl SidechainModSnapshot {
    pub fn compute_hash(&self) -> u64 {
        let mut h = FNV1A_OFFSET_BASIS;
        fnv1a_u64(&mut h, self.tick_index);
        fnv1a_u64(&mut h, self.topological_order.len() as u64);
        for node in &self.topological_order {
            fnv1a_str(&mut h, node);
        }
        fnv1a_u64(&mut h, self.followers.len() as u64);
        for (id, f) in &self.followers {
            fnv1a_str(&mut h, id);
            fnv1a_u64(&mut h, detection_mode_code(f.detection_mode));
            fnv1a_u64(&mut h, envelope_stage_code(f.stage));
            fnv1a_u64(&mut h, u64::from(f.gate_open));
            fnv1a_f64(&mut h, f.last_detected_level);
            fnv1a_f64(&mut h, f.raw_envelope);
            fnv1a_f64(&mut h, f.smoothed_envelope);
            fnv1a_f64(&mut h, f.normalized_envelope);
            fnv1a_u64(&mut h, f.hold_remaining);
            fnv1a_f64(&mut h, f.peak_envelope_observed);
            fnv1a_u64(&mut h, f.samples_processed);
            fnv1a_u64(&mut h, f.non_finite_input_count);
            fnv1a_u64(&mut h, f.gate_open_count);
            fnv1a_u64(&mut h, f.gate_close_count);
            fnv1a_u64(&mut h, f.hysteresis_chatter_suppressed_count);
        }
        fnv1a_u64(&mut h, self.targets.len() as u64);
        for (id, t) in &self.targets {
            fnv1a_str(&mut h, id);
            fnv1a_f64(&mut h, t.base_value);
            fnv1a_f64(&mut h, t.current_value);
            fnv1a_f64(&mut h, t.last_raw_value);
            fnv1a_f64(&mut h, t.min_value);
            fnv1a_f64(&mut h, t.max_value);
            fnv1a_u64(&mut h, t.clamp_count);
            fnv1a_u64(&mut h, t.contention_count);
            fnv1a_u64(&mut h, t.overflow_rejected_count);
            fnv1a_u64(&mut h, t.slew_limited_count);
        }
        fnv1a_u64(&mut h, self.active_route_ids.len() as u64);
        for &rid in &self.active_route_ids {
            fnv1a_u64(&mut h, rid);
        }
        h
    }

    pub fn verify_hash(&self) -> bool {
        self.state_hash == self.compute_hash()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

impl DiagnosticSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "信息",
            Self::Warning => "告警",
            Self::Error => "严重",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HealthStatus {
    Healthy,
    Degraded,
    Faulted,
}

impl HealthStatus {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Degraded => "降级告警",
            Self::Faulted => "异常故障",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnosticEntry {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub node_id: Option<String>,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainModDiagnosticsReport {
    pub health_status: HealthStatus,
    pub tick_index: u64,
    pub source_count: usize,
    pub target_count: usize,
    pub relay_count: usize,
    pub total_route_count: usize,
    pub active_route_count: usize,
    pub dag_max_depth: usize,
    pub total_non_finite_inputs: u64,
    pub total_clamps: u64,
    pub total_contentions: u64,
    pub total_overflow_rejections: u64,
    pub total_slew_limits: u64,
    pub total_gate_opens: u64,
    pub total_gate_closes: u64,
    pub total_hysteresis_suppressions: u64,
    pub state_hash: u64,
    pub entries: Vec<DiagnosticEntry>,
}

impl SidechainModDiagnosticsReport {
    pub fn render_summary_zh(&self) -> String {
        let mut lines = Vec::new();
        lines.push(format!(
            "侧链包络调制系统诊断报告（状态：{}，步序：{}，指纹：{:016x}）",
            self.health_status.label_zh(),
            self.tick_index,
            self.state_hash
        ));
        lines.push(format!(
            "拓扑统计：纯源 {}，纯目标 {}，中继 {}，总路由 {}（启用 {}），最大链深 {}",
            self.source_count,
            self.target_count,
            self.relay_count,
            self.total_route_count,
            self.active_route_count,
            self.dag_max_depth
        ));
        lines.push(format!(
            "运行统计：非有限拦截 {}，门控开启 {}，门控关闭 {}，滞回抑振 {}，钳位 {}，多源竞争 {}，越界拒绝 {}，斜率限幅 {}",
            self.total_non_finite_inputs,
            self.total_gate_opens,
            self.total_gate_closes,
            self.total_hysteresis_suppressions,
            self.total_clamps,
            self.total_contentions,
            self.total_overflow_rejections,
            self.total_slew_limits
        ));
        for entry in &self.entries {
            let scope = match &entry.node_id {
                Some(id) => format!("[节点:{}]", id),
                None => String::from("[全局]"),
            };
            lines.push(format!(
                "- [{}][{}]{} {}",
                entry.severity.label_zh(),
                entry.code,
                scope,
                entry.message_zh
            ));
        }
        lines.join("\n")
    }
}

#[derive(Debug, Clone)]
pub struct SidechainModulationMatrix {
    max_chain_depth: usize,
    node_kinds: BTreeMap<String, NodeKind>,
    followers: BTreeMap<String, SidechainEnvelopeFollower>,
    targets: BTreeMap<String, TargetRuntimeState>,
    relay_bridges: BTreeMap<String, RelayBridgeConfig>,
    routes: BTreeMap<u64, ModulationRoute>,
    tick_index: u64,
    last_conflicts: Vec<ConflictRecord>,
}

impl Default for SidechainModulationMatrix {
    fn default() -> Self {
        Self {
            max_chain_depth: 8,
            node_kinds: BTreeMap::new(),
            followers: BTreeMap::new(),
            targets: BTreeMap::new(),
            relay_bridges: BTreeMap::new(),
            routes: BTreeMap::new(),
            tick_index: 0,
            last_conflicts: Vec::new(),
        }
    }
}

impl SidechainModulationMatrix {
    pub fn new(max_chain_depth: usize) -> Result<Self, SidechainModError> {
        if max_chain_depth == 0 || max_chain_depth > MAX_CHAIN_DEPTH_CAP {
            return Err(SidechainModError::InvalidMaxChainDepth {
                limit: max_chain_depth,
            });
        }
        Ok(Self {
            max_chain_depth,
            ..Self::default()
        })
    }

    pub fn max_chain_depth(&self) -> usize {
        self.max_chain_depth
    }

    pub fn register_source(
        &mut self,
        node_id: &str,
        config: EnvelopeFollowerConfig,
    ) -> Result<(), SidechainModError> {
        validate_node_id(node_id)?;
        if self.node_kinds.contains_key(node_id) {
            return Err(SidechainModError::DuplicateNodeId {
                node_id: String::from(node_id),
            });
        }
        let follower = SidechainEnvelopeFollower::new(config)?;
        self.node_kinds
            .insert(String::from(node_id), NodeKind::FollowerSource);
        self.followers.insert(String::from(node_id), follower);
        Ok(())
    }

    pub fn register_target(&mut self, spec: TargetParameterSpec) -> Result<(), SidechainModError> {
        spec.validate()?;
        if self.node_kinds.contains_key(&spec.node_id) {
            return Err(SidechainModError::DuplicateNodeId {
                node_id: spec.node_id,
            });
        }
        let node_id = spec.node_id.clone();
        let initial = spec.base_value;
        self.node_kinds
            .insert(node_id.clone(), NodeKind::ParameterTarget);
        self.targets.insert(
            node_id,
            TargetRuntimeState {
                spec,
                current_value: initial,
                last_raw_value: initial,
                clamp_count: 0,
                contention_count: 0,
                overflow_rejected_count: 0,
                slew_limited_count: 0,
            },
        );
        Ok(())
    }

    pub fn register_relay(
        &mut self,
        spec: TargetParameterSpec,
        follower_config: EnvelopeFollowerConfig,
        output_scale: f64,
    ) -> Result<(), SidechainModError> {
        spec.validate()?;
        validate_finite("output_scale", output_scale)?;
        if self.node_kinds.contains_key(&spec.node_id) {
            return Err(SidechainModError::DuplicateNodeId {
                node_id: spec.node_id,
            });
        }
        let follower = SidechainEnvelopeFollower::new(follower_config)?;
        let node_id = spec.node_id.clone();
        let initial = spec.base_value;
        self.node_kinds.insert(node_id.clone(), NodeKind::RelayNode);
        self.followers.insert(node_id.clone(), follower);
        self.targets.insert(
            node_id.clone(),
            TargetRuntimeState {
                spec,
                current_value: initial,
                last_raw_value: initial,
                clamp_count: 0,
                contention_count: 0,
                overflow_rejected_count: 0,
                slew_limited_count: 0,
            },
        );
        self.relay_bridges
            .insert(node_id, RelayBridgeConfig { output_scale });
        Ok(())
    }

    pub fn add_route(
        &mut self,
        route: ModulationRoute,
    ) -> Result<DagValidationReport, SidechainModError> {
        route.validate()?;
        if self.routes.contains_key(&route.route_id) {
            return Err(SidechainModError::DuplicateRouteId {
                route_id: route.route_id,
            });
        }
        if !self.node_kinds.contains_key(&route.source_id) {
            return Err(SidechainModError::NodeNotFound {
                node_id: route.source_id,
            });
        }
        if !self.node_kinds.contains_key(&route.target_id) {
            return Err(SidechainModError::NodeNotFound {
                node_id: route.target_id,
            });
        }
        if !self.followers.contains_key(&route.source_id) {
            return Err(SidechainModError::SourceNotFollower {
                node_id: route.source_id,
            });
        }
        if !self.targets.contains_key(&route.target_id) {
            return Err(SidechainModError::TargetNotParameter {
                node_id: route.target_id,
            });
        }
        let route_id = route.route_id;
        self.routes.insert(route_id, route);
        match self.validate_dag() {
            Ok(report) => Ok(report),
            Err(err) => {
                self.routes.remove(&route_id);
                Err(err)
            }
        }
    }

    pub fn remove_route(&mut self, route_id: u64) -> Result<ModulationRoute, SidechainModError> {
        self.routes
            .remove(&route_id)
            .ok_or(SidechainModError::RouteNotFound { route_id })
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: u64,
        enabled: bool,
    ) -> Result<DagValidationReport, SidechainModError> {
        let prev = match self.routes.get_mut(&route_id) {
            Some(route) => {
                let old = route.enabled;
                route.enabled = enabled;
                old
            }
            None => return Err(SidechainModError::RouteNotFound { route_id }),
        };
        match self.validate_dag() {
            Ok(report) => Ok(report),
            Err(err) => {
                if let Some(route) = self.routes.get_mut(&route_id) {
                    route.enabled = prev;
                }
                Err(err)
            }
        }
    }

    pub fn update_route_depth(
        &mut self,
        route_id: u64,
        depth: f64,
    ) -> Result<(), SidechainModError> {
        if !depth.is_finite() || depth.abs() > MAX_ABS_MOD_DEPTH {
            return Err(SidechainModError::InvalidDepth { route_id, depth });
        }
        let route = self
            .routes
            .get_mut(&route_id)
            .ok_or(SidechainModError::RouteNotFound { route_id })?;
        route.depth = depth;
        Ok(())
    }

    pub fn validate_dag(&self) -> Result<DagValidationReport, SidechainModError> {
        let mut adjacency: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut indegree: BTreeMap<String, usize> = BTreeMap::new();
        for node_id in self.node_kinds.keys() {
            adjacency.insert(node_id.clone(), BTreeSet::new());
            indegree.insert(node_id.clone(), 0);
        }
        let mut active_route_count = 0usize;
        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            active_route_count += 1;
            if let Some(neighbors) = adjacency.get_mut(&route.source_id) {
                if neighbors.insert(route.target_id.clone()) {
                    if let Some(deg) = indegree.get_mut(&route.target_id) {
                        *deg += 1;
                    }
                }
            }
        }
        let mut ready: BTreeSet<String> = BTreeSet::new();
        for (node_id, &deg) in &indegree {
            if deg == 0 {
                ready.insert(node_id.clone());
            }
        }
        let mut order = Vec::with_capacity(self.node_kinds.len());
        let mut depth_map: BTreeMap<String, usize> = BTreeMap::new();
        for node_id in self.node_kinds.keys() {
            depth_map.insert(node_id.clone(), 0);
        }
        let mut max_depth_observed = 0usize;
        while let Some(current) = pop_first_set(&mut ready) {
            let current_depth = depth_map.get(&current).copied().unwrap_or(0);
            order.push(current.clone());
            if let Some(neighbors) = adjacency.get(&current) {
                for next in neighbors {
                    let candidate_depth = current_depth + 1;
                    if let Some(next_depth) = depth_map.get_mut(next) {
                        if candidate_depth > *next_depth {
                            *next_depth = candidate_depth;
                        }
                        if *next_depth > max_depth_observed {
                            max_depth_observed = *next_depth;
                        }
                    }
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg = deg.saturating_sub(1);
                        if *deg == 0 {
                            ready.insert(next.clone());
                        }
                    }
                }
            }
        }
        if order.len() != self.node_kinds.len() {
            let cycle_path = find_deterministic_cycle(&adjacency);
            return Err(SidechainModError::CycleDetected { cycle_path });
        }
        if max_depth_observed > self.max_chain_depth {
            return Err(SidechainModError::MaxChainDepthExceeded {
                depth: max_depth_observed,
                limit: self.max_chain_depth,
            });
        }
        Ok(DagValidationReport {
            topological_order: order,
            max_depth_observed,
            node_count: self.node_kinds.len(),
            active_route_count,
        })
    }

    pub fn evaluate_tick(
        &mut self,
        source_samples: &BTreeMap<String, (f64, f64)>,
    ) -> Result<TickEvaluationResult, SidechainModError> {
        let dag = self.validate_dag()?;
        self.tick_index = self.tick_index.saturating_add(1);
        let mut follower_outputs: BTreeMap<String, FollowerStepOutput> = BTreeMap::new();
        let mut target_values: BTreeMap<String, f64> = BTreeMap::new();
        let mut conflicts: Vec<ConflictRecord> = Vec::new();
        let mut routes_by_target: BTreeMap<String, Vec<ModulationRoute>> = BTreeMap::new();
        for route in self.routes.values() {
            if route.enabled {
                routes_by_target
                    .entry(route.target_id.clone())
                    .or_default()
                    .push(route.clone());
            }
        }
        for routes in routes_by_target.values_mut() {
            routes.sort_by(|a, b| {
                b.priority
                    .cmp(&a.priority)
                    .then_with(|| a.route_id.cmp(&b.route_id))
            });
        }
        for node_id in &dag.topological_order {
            let kind = match self.node_kinds.get(node_id) {
                Some(&k) => k,
                None => continue,
            };
            match kind {
                NodeKind::FollowerSource => {
                    let (l, r) = source_samples.get(node_id).copied().unwrap_or((0.0, 0.0));
                    if let Some(follower) = self.followers.get_mut(node_id) {
                        let out = follower.process_stereo_sample(l, r);
                        follower_outputs.insert(node_id.clone(), out);
                    }
                }
                NodeKind::ParameterTarget => {
                    let incoming = routes_by_target
                        .get(node_id)
                        .map(|v| v.as_slice())
                        .unwrap_or(&[]);
                    let value = self.evaluate_target_node(
                        node_id,
                        incoming,
                        &follower_outputs,
                        &mut conflicts,
                    );
                    target_values.insert(node_id.clone(), value);
                }
                NodeKind::RelayNode => {
                    let incoming = routes_by_target
                        .get(node_id)
                        .map(|v| v.as_slice())
                        .unwrap_or(&[]);
                    let value = self.evaluate_target_node(
                        node_id,
                        incoming,
                        &follower_outputs,
                        &mut conflicts,
                    );
                    target_values.insert(node_id.clone(), value);
                    let scale = self
                        .relay_bridges
                        .get(node_id)
                        .map(|b| b.output_scale)
                        .unwrap_or(1.0);
                    let (ext_l, ext_r) = source_samples.get(node_id).copied().unwrap_or((0.0, 0.0));
                    let relay_signal = value * scale;
                    if let Some(follower) = self.followers.get_mut(node_id) {
                        let out = follower
                            .process_stereo_sample(ext_l + relay_signal, ext_r + relay_signal);
                        follower_outputs.insert(node_id.clone(), out);
                    }
                }
            }
        }
        self.last_conflicts = conflicts.clone();
        Ok(TickEvaluationResult {
            tick_index: self.tick_index,
            follower_outputs,
            target_values,
            conflicts,
        })
    }

    fn evaluate_target_node(
        &mut self,
        node_id: &str,
        incoming: &[ModulationRoute],
        follower_outputs: &BTreeMap<String, FollowerStepOutput>,
        conflicts: &mut Vec<ConflictRecord>,
    ) -> f64 {
        let state = match self.targets.get_mut(node_id) {
            Some(s) => s,
            None => return 0.0,
        };
        let span = state.spec.span();
        let base = state.spec.base_value;
        let min_v = state.spec.min_value;
        let max_v = state.spec.max_value;
        let mut active_contributions: Vec<(u64, u32, f64)> = Vec::new();
        for route in incoming {
            let env = follower_outputs
                .get(&route.source_id)
                .map(|o| o.normalized_envelope)
                .unwrap_or(0.0);
            let delta = route.compute_modulation_delta(env, span);
            active_contributions.push((route.route_id, route.priority, delta));
        }
        if active_contributions.len() > 1 {
            let mut has_pos = false;
            let mut has_neg = false;
            for &(_, _, d) in &active_contributions {
                if d > 1.0e-9 {
                    has_pos = true;
                } else if d < -1.0e-9 {
                    has_neg = true;
                }
            }
            if has_pos && has_neg {
                state.contention_count = state.contention_count.saturating_add(1);
                let route_ids: Vec<u64> = active_contributions
                    .iter()
                    .map(|&(rid, _, _)| rid)
                    .collect();
                conflicts.push(ConflictRecord {
                    target_id: String::from(node_id),
                    route_ids,
                    kind: ConflictKind::MultiSourceContention,
                    raw_value: base,
                    clamped_value: base,
                    clamp_delta: 0.0,
                    detail_zh: format!(
                        "目标参数 {} 存在反向多源调制竞争，已按 {:?} 策略合成",
                        state.spec.label_zh, state.spec.combine_mode
                    ),
                });
            }
        }
        let raw_value = if active_contributions.is_empty() {
            base
        } else {
            match state.spec.combine_mode {
                TargetCombineMode::Additive => {
                    let mut sum = base;
                    for &(_, _, d) in &active_contributions {
                        sum += d;
                    }
                    sum
                }
                TargetCombineMode::Multiplicative => {
                    let mut factor = 1.0;
                    for &(_, _, d) in &active_contributions {
                        let ratio = if span > 0.0 { d / span } else { 0.0 };
                        factor *= 1.0 + ratio;
                    }
                    base * factor
                }
                TargetCombineMode::HighestPriorityWins => {
                    let chosen = active_contributions[0].2;
                    base + chosen
                }
                TargetCombineMode::MaxAbsDeviation => {
                    let mut best = 0.0;
                    let mut best_abs = -1.0;
                    for &(_, _, d) in &active_contributions {
                        let a = d.abs();
                        if a > best_abs {
                            best_abs = a;
                            best = d;
                        }
                    }
                    base + best
                }
                TargetCombineMode::Average => {
                    let mut sum = 0.0;
                    for &(_, _, d) in &active_contributions {
                        sum += d;
                    }
                    base + sum / (active_contributions.len() as f64)
                }
            }
        };
        let finite_raw = if raw_value.is_finite() {
            raw_value
        } else {
            base
        };
        state.last_raw_value = finite_raw;
        let route_ids: Vec<u64> = active_contributions
            .iter()
            .map(|&(rid, _, _)| rid)
            .collect();
        let mut clamped = match state.spec.clamp_mode {
            ClampMode::HardClamp => {
                if finite_raw > max_v {
                    state.clamp_count = state.clamp_count.saturating_add(1);
                    conflicts.push(ConflictRecord {
                        target_id: String::from(node_id),
                        route_ids: route_ids.clone(),
                        kind: ConflictKind::UpperBoundClamped,
                        raw_value: finite_raw,
                        clamped_value: max_v,
                        clamp_delta: max_v - finite_raw,
                        detail_zh: format!(
                            "目标参数 {} 原始值 {:.4} 超出上限 {:.4}，已执行硬钳位",
                            state.spec.label_zh, finite_raw, max_v
                        ),
                    });
                    max_v
                } else if finite_raw < min_v {
                    state.clamp_count = state.clamp_count.saturating_add(1);
                    conflicts.push(ConflictRecord {
                        target_id: String::from(node_id),
                        route_ids: route_ids.clone(),
                        kind: ConflictKind::LowerBoundClamped,
                        raw_value: finite_raw,
                        clamped_value: min_v,
                        clamp_delta: min_v - finite_raw,
                        detail_zh: format!(
                            "目标参数 {} 原始值 {:.4} 低于下限 {:.4}，已执行硬钳位",
                            state.spec.label_zh, finite_raw, min_v
                        ),
                    });
                    min_v
                } else {
                    finite_raw
                }
            }
            ClampMode::SoftClip => {
                if finite_raw > max_v || finite_raw < min_v {
                    let mid = 0.5 * (min_v + max_v);
                    let half = 0.5 * span;
                    let normalized = (finite_raw - mid) / half;
                    let soft = (mid + half * normalized.tanh()).clamp(min_v, max_v);
                    state.clamp_count = state.clamp_count.saturating_add(1);
                    conflicts.push(ConflictRecord {
                        target_id: String::from(node_id),
                        route_ids: route_ids.clone(),
                        kind: ConflictKind::SoftClipped,
                        raw_value: finite_raw,
                        clamped_value: soft,
                        clamp_delta: soft - finite_raw,
                        detail_zh: format!(
                            "目标参数 {} 原始值 {:.4} 超出边界 [{:.4}, {:.4}]，已执行软饱和压缩至 {:.4}",
                            state.spec.label_zh, finite_raw, min_v, max_v, soft
                        ),
                    });
                    soft
                } else {
                    finite_raw
                }
            }
            ClampMode::RejectOverflow => {
                if finite_raw > max_v || finite_raw < min_v {
                    let safe = finite_raw.clamp(min_v, max_v);
                    state.clamp_count = state.clamp_count.saturating_add(1);
                    state.overflow_rejected_count = state.overflow_rejected_count.saturating_add(1);
                    conflicts.push(ConflictRecord {
                        target_id: String::from(node_id),
                        route_ids: route_ids.clone(),
                        kind: ConflictKind::OverflowRejected,
                        raw_value: finite_raw,
                        clamped_value: safe,
                        clamp_delta: safe - finite_raw,
                        detail_zh: format!(
                            "目标参数 {} 触发严格越界拒绝（原始值 {:.4}），已保护性钳位至 {:.4}",
                            state.spec.label_zh, finite_raw, safe
                        ),
                    });
                    safe
                } else {
                    finite_raw
                }
            }
        };
        if let Some(max_slew) = state.spec.max_slew_per_step {
            let delta = clamped - state.current_value;
            if delta.abs() > max_slew {
                let limited = (state.current_value + delta.signum() * max_slew).clamp(min_v, max_v);
                state.slew_limited_count = state.slew_limited_count.saturating_add(1);
                conflicts.push(ConflictRecord {
                    target_id: String::from(node_id),
                    route_ids,
                    kind: ConflictKind::SlewRateLimited,
                    raw_value: clamped,
                    clamped_value: limited,
                    clamp_delta: limited - clamped,
                    detail_zh: format!(
                        "目标参数 {} 单步变化量 {:.4} 超过限幅 {:.4}，已平滑限制至 {:.4}",
                        state.spec.label_zh,
                        delta.abs(),
                        max_slew,
                        limited
                    ),
                });
                clamped = limited;
            }
        }
        state.current_value = flush_denormal(clamped);
        state.current_value
    }

    pub fn target_value(&self, node_id: &str) -> Option<f64> {
        self.targets.get(node_id).map(|t| t.current_value)
    }

    pub fn follower(&self, node_id: &str) -> Option<&SidechainEnvelopeFollower> {
        self.followers.get(node_id)
    }

    pub fn capture_snapshot(&self) -> Result<SidechainModSnapshot, SidechainModError> {
        let dag = self.validate_dag()?;
        let mut followers = BTreeMap::new();
        for (id, f) in &self.followers {
            followers.insert(id.clone(), f.snapshot(id));
        }
        let mut targets = BTreeMap::new();
        for (id, t) in &self.targets {
            targets.insert(
                id.clone(),
                TargetStateSnapshot {
                    node_id: id.clone(),
                    base_value: normalize_zero(t.spec.base_value),
                    current_value: normalize_zero(t.current_value),
                    last_raw_value: normalize_zero(t.last_raw_value),
                    min_value: normalize_zero(t.spec.min_value),
                    max_value: normalize_zero(t.spec.max_value),
                    clamp_count: t.clamp_count,
                    contention_count: t.contention_count,
                    overflow_rejected_count: t.overflow_rejected_count,
                    slew_limited_count: t.slew_limited_count,
                },
            );
        }
        let mut active_route_ids = BTreeSet::new();
        for (&rid, r) in &self.routes {
            if r.enabled {
                active_route_ids.insert(rid);
            }
        }
        let mut snap = SidechainModSnapshot {
            tick_index: self.tick_index,
            topological_order: dag.topological_order,
            followers,
            targets,
            active_route_ids,
            state_hash: 0,
        };
        snap.state_hash = snap.compute_hash();
        Ok(snap)
    }

    pub fn verify_snapshot(
        &self,
        expected: &SidechainModSnapshot,
    ) -> Result<(), SidechainModError> {
        if !expected.verify_hash() {
            return Err(SidechainModError::SnapshotMismatch {
                detail: String::from("输入快照的内部指纹与字段内容不一致"),
            });
        }
        let current = self.capture_snapshot()?;
        if current.state_hash != expected.state_hash {
            return Err(SidechainModError::SnapshotMismatch {
                detail: format!(
                    "当前矩阵指纹 {:016x} 与预期快照指纹 {:016x} 不一致",
                    current.state_hash, expected.state_hash
                ),
            });
        }
        Ok(())
    }

    pub fn diagnostics_report(&self) -> Result<SidechainModDiagnosticsReport, SidechainModError> {
        let dag = self.validate_dag()?;
        let snapshot = self.capture_snapshot()?;
        let mut source_count = 0usize;
        let mut target_count = 0usize;
        let mut relay_count = 0usize;
        for &kind in self.node_kinds.values() {
            match kind {
                NodeKind::FollowerSource => source_count += 1,
                NodeKind::ParameterTarget => target_count += 1,
                NodeKind::RelayNode => relay_count += 1,
            }
        }
        let mut total_non_finite_inputs = 0u64;
        let mut total_gate_opens = 0u64;
        let mut total_gate_closes = 0u64;
        let mut total_hysteresis_suppressions = 0u64;
        let mut entries = Vec::new();
        for (id, f) in &snapshot.followers {
            total_non_finite_inputs =
                total_non_finite_inputs.saturating_add(f.non_finite_input_count);
            total_gate_opens = total_gate_opens.saturating_add(f.gate_open_count);
            total_gate_closes = total_gate_closes.saturating_add(f.gate_close_count);
            total_hysteresis_suppressions =
                total_hysteresis_suppressions.saturating_add(f.hysteresis_chatter_suppressed_count);
            if f.non_finite_input_count > 0 {
                entries.push(DiagnosticEntry {
                    code: String::from("SC_NON_FINITE_SANITIZED"),
                    severity: DiagnosticSeverity::Warning,
                    node_id: Some(id.clone()),
                    message_zh: format!(
                        "侧链节点 {} 已拦截并清洗 {} 次非有限音频输入样本",
                        id, f.non_finite_input_count
                    ),
                });
            }
            if f.hysteresis_chatter_suppressed_count > 0 {
                entries.push(DiagnosticEntry {
                    code: String::from("SC_HYSTERESIS_ACTIVE"),
                    severity: DiagnosticSeverity::Info,
                    node_id: Some(id.clone()),
                    message_zh: format!(
                        "侧链节点 {} 滞回门限已抑制 {} 次临界颤振波动",
                        id, f.hysteresis_chatter_suppressed_count
                    ),
                });
            }
        }
        let mut total_clamps = 0u64;
        let mut total_contentions = 0u64;
        let mut total_overflow_rejections = 0u64;
        let mut total_slew_limits = 0u64;
        for (id, t) in &snapshot.targets {
            total_clamps = total_clamps.saturating_add(t.clamp_count);
            total_contentions = total_contentions.saturating_add(t.contention_count);
            total_overflow_rejections =
                total_overflow_rejections.saturating_add(t.overflow_rejected_count);
            total_slew_limits = total_slew_limits.saturating_add(t.slew_limited_count);
            if t.overflow_rejected_count > 0 {
                entries.push(DiagnosticEntry {
                    code: String::from("MOD_OVERFLOW_REJECTED"),
                    severity: DiagnosticSeverity::Error,
                    node_id: Some(id.clone()),
                    message_zh: format!(
                        "目标参数 {} 发生 {} 次严格越界拒绝，请检查路由深度或偏置配置",
                        id, t.overflow_rejected_count
                    ),
                });
            } else if t.clamp_count > 0 {
                entries.push(DiagnosticEntry {
                    code: String::from("MOD_BOUND_CLAMPED"),
                    severity: DiagnosticSeverity::Warning,
                    node_id: Some(id.clone()),
                    message_zh: format!("目标参数 {} 累计触发 {} 次边界钳位", id, t.clamp_count),
                });
            }
            if t.contention_count > 0 {
                entries.push(DiagnosticEntry {
                    code: String::from("MOD_MULTI_SOURCE_CONTENTION"),
                    severity: DiagnosticSeverity::Warning,
                    node_id: Some(id.clone()),
                    message_zh: format!(
                        "目标参数 {} 检测到 {} 次多源反向调制竞争",
                        id, t.contention_count
                    ),
                });
            }
        }
        let health_status = if total_overflow_rejections > 0 {
            HealthStatus::Faulted
        } else if total_non_finite_inputs > 0 || total_clamps > 0 || total_contentions > 0 {
            HealthStatus::Degraded
        } else {
            HealthStatus::Healthy
        };
        if entries.is_empty() {
            entries.push(DiagnosticEntry {
                code: String::from("SC_MOD_NOMINAL"),
                severity: DiagnosticSeverity::Info,
                node_id: None,
                message_zh: String::from("侧链包络跟随与调制路由矩阵运行正常，未发现异常冲突"),
            });
        }
        Ok(SidechainModDiagnosticsReport {
            health_status,
            tick_index: self.tick_index,
            source_count,
            target_count,
            relay_count,
            total_route_count: self.routes.len(),
            active_route_count: dag.active_route_count,
            dag_max_depth: dag.max_depth_observed,
            total_non_finite_inputs,
            total_clamps,
            total_contentions,
            total_overflow_rejections,
            total_slew_limits,
            total_gate_opens,
            total_gate_closes,
            total_hysteresis_suppressions,
            state_hash: snapshot.state_hash,
            entries,
        })
    }

    pub fn last_conflicts(&self) -> &[ConflictRecord] {
        &self.last_conflicts
    }
}

fn validate_node_id(node_id: &str) -> Result<(), SidechainModError> {
    if node_id.trim().is_empty() {
        return Err(SidechainModError::EmptyNodeId);
    }
    Ok(())
}

fn validate_finite(field: &str, value: f64) -> Result<(), SidechainModError> {
    if !value.is_finite() {
        return Err(SidechainModError::NonFiniteParameter {
            field: String::from(field),
            value,
        });
    }
    Ok(())
}

fn validate_time_constant(field: &str, value_ms: f64) -> Result<(), SidechainModError> {
    validate_finite(field, value_ms)?;
    if value_ms < 0.0 {
        return Err(SidechainModError::NegativeTimeConstant {
            field: String::from(field),
            value_ms,
        });
    }
    if value_ms > MAX_TIME_CONSTANT_MS {
        return Err(SidechainModError::TimeConstantOutOfRange {
            field: String::from(field),
            value_ms,
            max_ms: MAX_TIME_CONSTANT_MS,
        });
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> f64 {
    if !db.is_finite() {
        return 0.0;
    }
    10.0_f64.powf(db / 20.0)
}

pub fn linear_to_db(linear: f64) -> f64 {
    if !linear.is_finite() || linear <= 0.0 {
        return MIN_THRESHOLD_DB;
    }
    (20.0 * linear.log10()).max(MIN_THRESHOLD_DB)
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 {
        return 1.0;
    }
    let tau_samples = (time_ms * 0.001) * sample_rate_hz;
    if tau_samples <= 0.0 {
        1.0
    } else {
        (1.0 - (-1.0 / tau_samples).exp()).clamp(0.0, 1.0)
    }
}

fn flush_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_FLOOR {
        0.0
    } else {
        value
    }
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn catmull_rom(y0: f64, y1: f64, y2: f64, y3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * y1)
        + (-y0 + y2) * t
        + (2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3) * t2
        + (-y0 + 3.0 * y1 - 3.0 * y2 + y3) * t3)
}

fn pop_first_set(set: &mut BTreeSet<String>) -> Option<String> {
    let first = set.iter().next()?.clone();
    set.remove(&first);
    Some(first)
}

fn find_deterministic_cycle(adjacency: &BTreeMap<String, BTreeSet<String>>) -> Vec<String> {
    let mut visited: BTreeSet<String> = BTreeSet::new();
    let mut on_stack: BTreeSet<String> = BTreeSet::new();
    let mut path: Vec<String> = Vec::new();
    for start in adjacency.keys() {
        if visited.contains(start) {
            continue;
        }
        if let Some(cycle) = dfs_cycle(start, adjacency, &mut visited, &mut on_stack, &mut path) {
            return cycle;
        }
    }
    let mut fallback = VecDeque::new();
    if let Some(first) = adjacency.keys().next() {
        fallback.push_back(first.clone());
    }
    fallback.into_iter().collect()
}

fn dfs_cycle(
    node: &str,
    adjacency: &BTreeMap<String, BTreeSet<String>>,
    visited: &mut BTreeSet<String>,
    on_stack: &mut BTreeSet<String>,
    path: &mut Vec<String>,
) -> Option<Vec<String>> {
    visited.insert(String::from(node));
    on_stack.insert(String::from(node));
    path.push(String::from(node));
    if let Some(neighbors) = adjacency.get(node) {
        for next in neighbors {
            if !visited.contains(next) {
                if let Some(cycle) = dfs_cycle(next, adjacency, visited, on_stack, path) {
                    return Some(cycle);
                }
            } else if on_stack.contains(next) {
                if let Some(pos) = path.iter().position(|n| n == next) {
                    let mut cycle = path[pos..].to_vec();
                    cycle.push(next.clone());
                    return Some(cycle);
                }
            }
        }
    }
    path.pop();
    on_stack.remove(node);
    None
}

fn detection_mode_code(mode: DetectionMode) -> u64 {
    match mode {
        DetectionMode::Peak => 1,
        DetectionMode::Rms => 2,
        DetectionMode::TruePeak => 3,
    }
}

fn envelope_stage_code(stage: EnvelopeStage) -> u64 {
    match stage {
        EnvelopeStage::Idle => 0,
        EnvelopeStage::Attack => 1,
        EnvelopeStage::Hold => 2,
        EnvelopeStage::Release => 3,
    }
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_f64(hash: &mut u64, value: f64) {
    let normalized = if !value.is_finite() || value == 0.0 {
        0.0
    } else {
        value
    };
    fnv1a_bytes(hash, &normalized.to_bits().to_le_bytes());
}

fn fnv1a_str(hash: &mut u64, text: &str) {
    fnv1a_u64(hash, text.len() as u64);
    fnv1a_bytes(hash, text.as_bytes());
}

#[cfg(test)]
mod tests;
