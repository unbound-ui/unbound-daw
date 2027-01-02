use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8_000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 384_000.0;
const MIN_RMS_WINDOW_MS: f64 = 0.5;
const MAX_RMS_WINDOW_MS: f64 = 500.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 2_000.0;
const MAX_HOLD_MS: f64 = 5_000.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 10_000.0;
const MIN_FILTER_Q: f64 = 0.1;
const MAX_FILTER_Q: f64 = 20.0;
const MIN_THRESHOLD_DB: f64 = -120.0;
const MAX_THRESHOLD_DB: f64 = 6.0;
const MAX_KNEE_WIDTH_DB: f64 = 36.0;
const DENORMAL_THRESHOLD: f64 = 1.0e-30;
const FLOOR_LINEAR: f64 = 1.0e-6;
const FLOOR_DB: f64 = -120.0;
const RMS_RECOMPUTE_INTERVAL: u64 = 4_096;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq)]
pub enum SidechainFollowerError {
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidHybridWeight {
        rms_weight: f64,
    },
    InvalidRmsWindowMs {
        window_ms: f64,
    },
    InvalidBallistics {
        field: &'static str,
        value_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    InvalidFilterCutoff {
        cutoff_hz: f64,
        max_hz: f64,
    },
    InvalidBandPassRange {
        low_cut_hz: f64,
        high_cut_hz: f64,
    },
    InvalidFilterQ {
        q: f64,
    },
    InvalidThresholdRange {
        open_db: f64,
        close_db: f64,
        ceiling_db: f64,
    },
    InvalidKneeWidth {
        knee_width_db: f64,
    },
    InvalidRouteId,
    DuplicateRouteId {
        route_id: String,
    },
    RouteNotFound {
        route_id: String,
    },
    InvalidTargetRange {
        route_id: String,
        min_value: f64,
        max_value: f64,
        base_value: f64,
    },
    InvalidRouteParameter {
        route_id: String,
        field: &'static str,
        value: f64,
    },
    InvalidCurveParameter {
        route_id: String,
        detail: String,
    },
    InvalidAuditThresholds {
        detail: String,
    },
}

impl fmt::Display for SidechainFollowerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{sample_rate_hz} Hz，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 的有限范围内"
            ),
            Self::InvalidHybridWeight { rms_weight } => write!(
                f,
                "混合检波均方根权重无效：{rms_weight}，必须位于 0.0 至 1.0 之间且为有限值"
            ),
            Self::InvalidRmsWindowMs { window_ms } => write!(
                f,
                "均方根滑动窗口时长无效：{window_ms} ms，必须位于 {MIN_RMS_WINDOW_MS} 至 {MAX_RMS_WINDOW_MS} ms 之间"
            ),
            Self::InvalidBallistics {
                field,
                value_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "包络时间常数「{field}」无效：{value_ms} ms，允许范围为 {min_ms} 至 {max_ms} ms"
            ),
            Self::InvalidFilterCutoff { cutoff_hz, max_hz } => write!(
                f,
                "侧链滤波截止频率无效：{cutoff_hz} Hz，必须大于 0 Hz 且低于奈奎斯特安全上限 {max_hz:.2} Hz"
            ),
            Self::InvalidBandPassRange {
                low_cut_hz,
                high_cut_hz,
            } => write!(
                f,
                "侧链带通频率范围无效：高通下限 {low_cut_hz} Hz 必须严格低于低通上限 {high_cut_hz} Hz"
            ),
            Self::InvalidFilterQ { q } => write!(
                f,
                "侧链滤波器品质因数无效：{q}，必须位于 {MIN_FILTER_Q} 至 {MAX_FILTER_Q} 之间"
            ),
            Self::InvalidThresholdRange {
                open_db,
                close_db,
                ceiling_db,
            } => write!(
                f,
                "阈值门控参数无效：关闭阈值 {close_db} dB 须小于等于开启阈值 {open_db} dB，且开启阈值须严格低于满度上限 {ceiling_db} dB"
            ),
            Self::InvalidKneeWidth { knee_width_db } => write!(
                f,
                "软拐点宽度无效：{knee_width_db} dB，必须位于 0.0 至 {MAX_KNEE_WIDTH_DB} dB 之间"
            ),
            Self::InvalidRouteId => write!(f, "调制路由标识或目标参数标识不能为空"),
            Self::DuplicateRouteId { route_id } => {
                write!(f, "调制路由标识重复：「{route_id}」已存在")
            }
            Self::RouteNotFound { route_id } => {
                write!(f, "未找到指定的调制路由：「{route_id}」")
            }
            Self::InvalidTargetRange {
                route_id,
                min_value,
                max_value,
                base_value,
            } => write!(
                f,
                "路由「{route_id}」目标参数范围无效：最小值 {min_value} 必须小于最大值 {max_value}，且基准值 {base_value} 须位于其间"
            ),
            Self::InvalidRouteParameter {
                route_id,
                field,
                value,
            } => write!(f, "路由「{route_id}」参数「{field}」数值无效：{value}"),
            Self::InvalidCurveParameter { route_id, detail } => {
                write!(f, "路由「{route_id}」映射曲线参数无效：{detail}")
            }
            Self::InvalidAuditThresholds { detail } => {
                write!(f, "防拉链抖动审计阈值配置无效：{detail}")
            }
        }
    }
}

impl std::error::Error for SidechainFollowerError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum DetectionMode {
    Peak,
    Rms,
    Hybrid { rms_weight: f64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelLinkMode {
    MonoSum,
    MaxAbs,
    LeftOnly,
    RightOnly,
    MidOnly,
    SideOnly,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SidechainFilterConfig {
    Bypass,
    HighPass {
        cutoff_hz: f64,
        q: f64,
    },
    LowPass {
        cutoff_hz: f64,
        q: f64,
    },
    BandPass {
        low_cut_hz: f64,
        high_cut_hz: f64,
        q: f64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeBallisticsConfig {
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub retrigger_on_peak: bool,
}

impl Default for EnvelopeBallisticsConfig {
    fn default() -> Self {
        Self {
            attack_ms: 5.0,
            hold_ms: 15.0,
            release_ms: 120.0,
            retrigger_on_peak: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThresholdGateConfig {
    pub open_threshold_db: f64,
    pub close_threshold_db: f64,
    pub knee_width_db: f64,
    pub ceiling_db: f64,
}

impl Default for ThresholdGateConfig {
    fn default() -> Self {
        Self {
            open_threshold_db: -30.0,
            close_threshold_db: -34.0,
            knee_width_db: 6.0,
            ceiling_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvelopeStage {
    Idle,
    Attack,
    Hold,
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateState {
    Closed,
    Open,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModulationDirection {
    Forward,
    InvertedDucking,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MappingCurve {
    Linear,
    Exponential { power: f64 },
    Logarithmic { steepness: f64 },
    SCurve { tension: f64 },
    Stepped { levels: u16 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TargetModulationRoute {
    pub route_id: String,
    pub target_param_id: String,
    pub base_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub depth: f64,
    pub direction: ModulationDirection,
    pub curve: MappingCurve,
    pub smooth_ms: f64,
    pub max_slew_per_sample: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZipperAuditThresholds {
    pub max_step_delta: f64,
    pub reversal_epsilon: f64,
    pub max_reversals_per_block: u64,
}

impl Default for ZipperAuditThresholds {
    fn default() -> Self {
        Self {
            max_step_delta: 0.025,
            reversal_epsilon: 1.0e-4,
            max_reversals_per_block: 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SidechainFollowerConfig {
    pub sample_rate_hz: f64,
    pub detection_mode: DetectionMode,
    pub rms_window_ms: f64,
    pub channel_link: ChannelLinkMode,
    pub filter: SidechainFilterConfig,
    pub ballistics: EnvelopeBallisticsConfig,
    pub gate: ThresholdGateConfig,
    pub audit: ZipperAuditThresholds,
}

impl Default for SidechainFollowerConfig {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            detection_mode: DetectionMode::Hybrid { rms_weight: 0.5 },
            rms_window_ms: 10.0,
            channel_link: ChannelLinkMode::MaxAbs,
            filter: SidechainFilterConfig::HighPass {
                cutoff_hz: 80.0,
                q: 0.707,
            },
            ballistics: EnvelopeBallisticsConfig::default(),
            gate: ThresholdGateConfig::default(),
            audit: ZipperAuditThresholds::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StereoSample {
    pub left: f64,
    pub right: f64,
}

impl StereoSample {
    pub fn new(left: f64, right: f64) -> Self {
        Self { left, right }
    }

    pub fn mono(value: f64) -> Self {
        Self {
            left: value,
            right: value,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteFrameOutput {
    pub route_id: String,
    pub target_param_id: String,
    pub raw_target_value: f64,
    pub smoothed_value: f64,
    pub applied_delta: f64,
    pub slew_clamped: bool,
    pub range_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowerStepOutput {
    pub filtered_key_sample: f64,
    pub peak_level: f64,
    pub rms_level: f64,
    pub detector_level: f64,
    pub envelope_linear: f64,
    pub envelope_db: f64,
    pub stage: EnvelopeStage,
    pub gate_state: GateState,
    pub gated_normalized: f64,
    pub routes: BTreeMap<String, RouteFrameOutput>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteZipperAudit {
    pub route_id: String,
    pub target_param_id: String,
    pub samples_processed: u64,
    pub max_observed_step_delta: f64,
    pub slew_clamp_events: u64,
    pub range_clamp_events: u64,
    pub zipper_step_violations: u64,
    pub direction_reversals: u64,
    pub is_zipper_free: bool,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BlockProcessSummary {
    pub frames_processed: usize,
    pub peak_envelope_linear: f64,
    pub peak_envelope_db: f64,
    pub final_stage: EnvelopeStage,
    pub final_gate_state: GateState,
    pub final_route_values: BTreeMap<String, f64>,
    pub route_audits: BTreeMap<String, RouteZipperAudit>,
    pub all_routes_zipper_free: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowerSnapshot {
    pub sample_rate_hz: f64,
    pub samples_processed: u64,
    pub envelope_linear: f64,
    pub stage: EnvelopeStage,
    pub gate_state: GateState,
    pub gate_transitions: u64,
    pub non_finite_sanitized: u64,
    pub denormal_flushes: u64,
    pub active_route_ids: BTreeSet<String>,
    pub route_current_values: BTreeMap<String, f64>,
    pub state_hash: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FollowerDiagnosticsSummary {
    pub headline: String,
    pub detector_summary: String,
    pub filter_summary: String,
    pub gate_summary: String,
    pub zipper_summary: String,
    pub warnings: Vec<String>,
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

    fn high_pass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w) * 0.5) / a0,
            b1: -(1.0 + cos_w) / a0,
            b2: ((1.0 + cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn low_pass(sample_rate_hz: f64, cutoff_hz: f64, q: f64) -> Self {
        let omega = 2.0 * PI * cutoff_hz / sample_rate_hz;
        let cos_w = omega.cos();
        let sin_w = omega.sin();
        let alpha = sin_w / (2.0 * q);
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w) * 0.5) / a0,
            b1: (1.0 - cos_w) / a0,
            b2: ((1.0 - cos_w) * 0.5) / a0,
            a1: (-2.0 * cos_w) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct BiquadState {
    coeffs: BiquadCoeffs,
    z1: f64,
    z2: f64,
}

impl BiquadState {
    fn new(coeffs: BiquadCoeffs) -> Self {
        Self {
            coeffs,
            z1: 0.0,
            z2: 0.0,
        }
    }

    fn process(&mut self, input: f64, denormal_flushes: &mut u64) -> f64 {
        let y = self.coeffs.b0 * input + self.z1;
        let next_z1 = self.coeffs.b1 * input - self.coeffs.a1 * y + self.z2;
        let next_z2 = self.coeffs.b2 * input - self.coeffs.a2 * y;
        self.z1 = flush_denormal(next_z1, denormal_flushes);
        self.z2 = flush_denormal(next_z2, denormal_flushes);
        flush_denormal(y, denormal_flushes)
    }

    fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
}

#[derive(Debug, Clone)]
enum SidechainFilterStage {
    Bypass,
    Single(BiquadState),
    Cascaded(BiquadState, BiquadState),
}

impl SidechainFilterStage {
    fn from_config(sample_rate_hz: f64, config: SidechainFilterConfig) -> Self {
        match config {
            SidechainFilterConfig::Bypass => Self::Bypass,
            SidechainFilterConfig::HighPass { cutoff_hz, q } => Self::Single(BiquadState::new(
                BiquadCoeffs::high_pass(sample_rate_hz, cutoff_hz, q),
            )),
            SidechainFilterConfig::LowPass { cutoff_hz, q } => Self::Single(BiquadState::new(
                BiquadCoeffs::low_pass(sample_rate_hz, cutoff_hz, q),
            )),
            SidechainFilterConfig::BandPass {
                low_cut_hz,
                high_cut_hz,
                q,
            } => {
                let hp = BiquadState::new(BiquadCoeffs::high_pass(sample_rate_hz, low_cut_hz, q));
                let lp = BiquadState::new(BiquadCoeffs::low_pass(sample_rate_hz, high_cut_hz, q));
                Self::Cascaded(hp, lp)
            }
        }
    }

    fn process(&mut self, input: f64, denormal_flushes: &mut u64) -> f64 {
        match self {
            Self::Bypass => {
                let _ = BiquadCoeffs::bypass();
                input
            }
            Self::Single(stage) => stage.process(input, denormal_flushes),
            Self::Cascaded(first, second) => {
                let mid = first.process(input, denormal_flushes);
                second.process(mid, denormal_flushes)
            }
        }
    }

    fn reset(&mut self) {
        match self {
            Self::Bypass => {}
            Self::Single(stage) => stage.reset(),
            Self::Cascaded(first, second) => {
                first.reset();
                second.reset();
            }
        }
    }
}

#[derive(Debug, Clone)]
struct RmsRingBuffer {
    squares: Vec<f64>,
    cursor: usize,
    filled: usize,
    running_sum: f64,
    writes_since_recompute: u64,
}

impl RmsRingBuffer {
    fn new(window_samples: usize) -> Self {
        let cap = window_samples.max(1);
        Self {
            squares: vec![0.0; cap],
            cursor: 0,
            filled: 0,
            running_sum: 0.0,
            writes_since_recompute: 0,
        }
    }

    fn push_and_read(&mut self, sample: f64) -> f64 {
        let sq = sample * sample;
        let old = self.squares[self.cursor];
        self.squares[self.cursor] = sq;
        self.cursor = (self.cursor + 1) % self.squares.len();
        if self.filled < self.squares.len() {
            self.filled += 1;
        }
        self.writes_since_recompute += 1;
        if self.writes_since_recompute >= RMS_RECOMPUTE_INTERVAL {
            self.running_sum = self.squares.iter().copied().sum::<f64>().max(0.0);
            self.writes_since_recompute = 0;
        } else {
            self.running_sum = (self.running_sum - old + sq).max(0.0);
        }
        let denom = self.filled.max(1) as f64;
        (self.running_sum / denom).sqrt()
    }

    fn reset(&mut self) {
        for item in &mut self.squares {
            *item = 0.0;
        }
        self.cursor = 0;
        self.filled = 0;
        self.running_sum = 0.0;
        self.writes_since_recompute = 0;
    }
}

#[derive(Debug, Clone)]
struct RouteRuntimeState {
    route: TargetModulationRoute,
    smooth_coeff: f64,
    current_value: f64,
    previous_delta: f64,
    samples_processed: u64,
    max_observed_step_delta: f64,
    slew_clamp_events: u64,
    range_clamp_events: u64,
    zipper_step_violations: u64,
    direction_reversals: u64,
}

impl RouteRuntimeState {
    fn new(route: TargetModulationRoute, sample_rate_hz: f64) -> Self {
        let smooth_coeff = compute_smoothing_coeff(route.smooth_ms, sample_rate_hz);
        let init_value = route.base_value;
        Self {
            route,
            smooth_coeff,
            current_value: init_value,
            previous_delta: 0.0,
            samples_processed: 0,
            max_observed_step_delta: 0.0,
            slew_clamp_events: 0,
            range_clamp_events: 0,
            zipper_step_violations: 0,
            direction_reversals: 0,
        }
    }

    fn reset_runtime(&mut self) {
        self.current_value = self.route.base_value;
        self.previous_delta = 0.0;
        self.samples_processed = 0;
        self.max_observed_step_delta = 0.0;
        self.slew_clamp_events = 0;
        self.range_clamp_events = 0;
        self.zipper_step_violations = 0;
        self.direction_reversals = 0;
    }

    fn reset_block_audit(&mut self) {
        self.samples_processed = 0;
        self.max_observed_step_delta = 0.0;
        self.slew_clamp_events = 0;
        self.range_clamp_events = 0;
        self.zipper_step_violations = 0;
        self.direction_reversals = 0;
    }
}

#[derive(Debug, Clone)]
pub struct SidechainEnvelopeFollowerModulator {
    config: SidechainFollowerConfig,
    filter_stage: SidechainFilterStage,
    rms_buffer: RmsRingBuffer,
    attack_coeff: f64,
    release_coeff: f64,
    hold_samples: u64,
    hold_remaining: u64,
    envelope_linear: f64,
    stage: EnvelopeStage,
    gate_state: GateState,
    gate_transitions: u64,
    chatter_suppressions: u64,
    samples_processed: u64,
    non_finite_sanitized: u64,
    denormal_flushes: u64,
    routes: BTreeMap<String, RouteRuntimeState>,
}

impl SidechainEnvelopeFollowerModulator {
    pub fn new(config: SidechainFollowerConfig) -> Result<Self, SidechainFollowerError> {
        validate_config(&config)?;
        let filter_stage = SidechainFilterStage::from_config(config.sample_rate_hz, config.filter);
        let rms_samples =
            ((config.rms_window_ms * 0.001 * config.sample_rate_hz).round() as usize).max(1);
        let attack_coeff =
            compute_smoothing_coeff(config.ballistics.attack_ms, config.sample_rate_hz);
        let release_coeff =
            compute_smoothing_coeff(config.ballistics.release_ms, config.sample_rate_hz);
        let hold_samples =
            (config.ballistics.hold_ms * 0.001 * config.sample_rate_hz).round() as u64;
        Ok(Self {
            config,
            filter_stage,
            rms_buffer: RmsRingBuffer::new(rms_samples),
            attack_coeff,
            release_coeff,
            hold_samples,
            hold_remaining: 0,
            envelope_linear: 0.0,
            stage: EnvelopeStage::Idle,
            gate_state: GateState::Closed,
            gate_transitions: 0,
            chatter_suppressions: 0,
            samples_processed: 0,
            non_finite_sanitized: 0,
            denormal_flushes: 0,
            routes: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> SidechainFollowerConfig {
        self.config
    }

    pub fn update_config(
        &mut self,
        new_config: SidechainFollowerConfig,
    ) -> Result<(), SidechainFollowerError> {
        validate_config(&new_config)?;
        let rebuild_rms = (new_config.sample_rate_hz - self.config.sample_rate_hz).abs() > 1.0e-9
            || (new_config.rms_window_ms - self.config.rms_window_ms).abs() > 1.0e-9;
        self.filter_stage =
            SidechainFilterStage::from_config(new_config.sample_rate_hz, new_config.filter);
        if rebuild_rms {
            let rms_samples = ((new_config.rms_window_ms * 0.001 * new_config.sample_rate_hz)
                .round() as usize)
                .max(1);
            self.rms_buffer = RmsRingBuffer::new(rms_samples);
        }
        self.attack_coeff =
            compute_smoothing_coeff(new_config.ballistics.attack_ms, new_config.sample_rate_hz);
        self.release_coeff =
            compute_smoothing_coeff(new_config.ballistics.release_ms, new_config.sample_rate_hz);
        self.hold_samples =
            (new_config.ballistics.hold_ms * 0.001 * new_config.sample_rate_hz).round() as u64;
        for runtime in self.routes.values_mut() {
            runtime.smooth_coeff =
                compute_smoothing_coeff(runtime.route.smooth_ms, new_config.sample_rate_hz);
        }
        self.config = new_config;
        Ok(())
    }

    pub fn add_route(
        &mut self,
        route: TargetModulationRoute,
    ) -> Result<(), SidechainFollowerError> {
        validate_route(&route)?;
        if self.routes.contains_key(&route.route_id) {
            return Err(SidechainFollowerError::DuplicateRouteId {
                route_id: route.route_id,
            });
        }
        let id = route.route_id.clone();
        let runtime = RouteRuntimeState::new(route, self.config.sample_rate_hz);
        self.routes.insert(id, runtime);
        Ok(())
    }

    pub fn remove_route(
        &mut self,
        route_id: &str,
    ) -> Result<TargetModulationRoute, SidechainFollowerError> {
        match self.routes.remove(route_id) {
            Some(runtime) => Ok(runtime.route),
            None => Err(SidechainFollowerError::RouteNotFound {
                route_id: route_id.to_string(),
            }),
        }
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: &str,
        enabled: bool,
    ) -> Result<(), SidechainFollowerError> {
        match self.routes.get_mut(route_id) {
            Some(runtime) => {
                runtime.route.enabled = enabled;
                Ok(())
            }
            None => Err(SidechainFollowerError::RouteNotFound {
                route_id: route_id.to_string(),
            }),
        }
    }

    pub fn route_ids(&self) -> BTreeSet<String> {
        self.routes.keys().cloned().collect()
    }

    pub fn reset(&mut self) {
        self.filter_stage.reset();
        self.rms_buffer.reset();
        self.hold_remaining = 0;
        self.envelope_linear = 0.0;
        self.stage = EnvelopeStage::Idle;
        self.gate_state = GateState::Closed;
        self.gate_transitions = 0;
        self.chatter_suppressions = 0;
        self.samples_processed = 0;
        self.non_finite_sanitized = 0;
        self.denormal_flushes = 0;
        for runtime in self.routes.values_mut() {
            runtime.reset_runtime();
        }
    }

    pub fn process_sample(&mut self, sample: StereoSample) -> FollowerStepOutput {
        let clean_left = sanitize_input(
            sample.left,
            &mut self.non_finite_sanitized,
            &mut self.denormal_flushes,
        );
        let clean_right = sanitize_input(
            sample.right,
            &mut self.non_finite_sanitized,
            &mut self.denormal_flushes,
        );

        let linked = link_channels(clean_left, clean_right, self.config.channel_link);
        let filtered = self
            .filter_stage
            .process(linked, &mut self.denormal_flushes);

        let peak_level = filtered.abs();
        let rms_level = self.rms_buffer.push_and_read(filtered);
        let detector_level = match self.config.detection_mode {
            DetectionMode::Peak => peak_level,
            DetectionMode::Rms => rms_level,
            DetectionMode::Hybrid { rms_weight } => {
                (1.0 - rms_weight) * peak_level + rms_weight * rms_level
            }
        };

        self.advance_envelope(detector_level);
        let envelope_db = linear_to_db(self.envelope_linear);
        let gated_normalized = self.evaluate_gate_and_normalize(envelope_db);

        let mut route_outputs = BTreeMap::new();
        let audit_cfg = self.config.audit;
        for (route_id, runtime) in &mut self.routes {
            let output = step_route(
                runtime,
                gated_normalized,
                audit_cfg,
                &mut self.denormal_flushes,
            );
            route_outputs.insert(route_id.clone(), output);
        }

        self.samples_processed += 1;

        FollowerStepOutput {
            filtered_key_sample: filtered,
            peak_level,
            rms_level,
            detector_level,
            envelope_linear: self.envelope_linear,
            envelope_db,
            stage: self.stage,
            gate_state: self.gate_state,
            gated_normalized,
            routes: route_outputs,
        }
    }

    pub fn process_block(&mut self, samples: &[StereoSample]) -> BlockProcessSummary {
        for runtime in self.routes.values_mut() {
            runtime.reset_block_audit();
        }
        let mut peak_env = 0.0_f64;
        for sample in samples {
            let out = self.process_sample(sample.clone());
            if out.envelope_linear > peak_env {
                peak_env = out.envelope_linear;
            }
        }
        let mut final_route_values = BTreeMap::new();
        let mut route_audits = BTreeMap::new();
        let mut all_zipper_free = true;
        for (route_id, runtime) in &self.routes {
            final_route_values.insert(route_id.clone(), runtime.current_value);
            let audit = build_route_audit(runtime, self.config.audit);
            if !audit.is_zipper_free {
                all_zipper_free = false;
            }
            route_audits.insert(route_id.clone(), audit);
        }
        BlockProcessSummary {
            frames_processed: samples.len(),
            peak_envelope_linear: peak_env,
            peak_envelope_db: linear_to_db(peak_env),
            final_stage: self.stage,
            final_gate_state: self.gate_state,
            final_route_values,
            route_audits,
            all_routes_zipper_free: all_zipper_free,
        }
    }

    pub fn audit_routes(&self) -> BTreeMap<String, RouteZipperAudit> {
        let mut result = BTreeMap::new();
        for (route_id, runtime) in &self.routes {
            result.insert(
                route_id.clone(),
                build_route_audit(runtime, self.config.audit),
            );
        }
        result
    }

    pub fn capture_snapshot(&self) -> FollowerSnapshot {
        let mut active_route_ids = BTreeSet::new();
        let mut route_current_values = BTreeMap::new();
        for (route_id, runtime) in &self.routes {
            if runtime.route.enabled {
                active_route_ids.insert(route_id.clone());
            }
            route_current_values.insert(route_id.clone(), runtime.current_value);
        }
        let state_hash = compute_snapshot_hash(
            self.config.sample_rate_hz,
            self.samples_processed,
            self.envelope_linear,
            self.stage,
            self.gate_state,
            self.gate_transitions,
            self.non_finite_sanitized,
            self.denormal_flushes,
            &route_current_values,
        );
        FollowerSnapshot {
            sample_rate_hz: self.config.sample_rate_hz,
            samples_processed: self.samples_processed,
            envelope_linear: self.envelope_linear,
            stage: self.stage,
            gate_state: self.gate_state,
            gate_transitions: self.gate_transitions,
            non_finite_sanitized: self.non_finite_sanitized,
            denormal_flushes: self.denormal_flushes,
            active_route_ids,
            route_current_values,
            state_hash,
        }
    }

    pub fn verify_snapshot(&self, snapshot: &FollowerSnapshot) -> bool {
        let current = self.capture_snapshot();
        current.state_hash == snapshot.state_hash && current == *snapshot
    }

    pub fn diagnostics_summary(&self) -> FollowerDiagnosticsSummary {
        let detector_summary = match self.config.detection_mode {
            DetectionMode::Peak => "检波模式：纯峰值（Peak）瞬态捕捉".to_string(),
            DetectionMode::Rms => format!(
                "检波模式：纯均方根（RMS），窗口 {:.2} ms",
                self.config.rms_window_ms
            ),
            DetectionMode::Hybrid { rms_weight } => format!(
                "检波模式：Peak/RMS 混合检波（RMS 权重 {:.0}% / Peak 权重 {:.0}%，窗口 {:.2} ms）",
                rms_weight * 100.0,
                (1.0 - rms_weight) * 100.0,
                self.config.rms_window_ms
            ),
        };
        let filter_summary = match self.config.filter {
            SidechainFilterConfig::Bypass => "侧链预处理滤波：直通（未启用）".to_string(),
            SidechainFilterConfig::HighPass { cutoff_hz, q } => {
                format!("侧链预处理滤波：二阶高通 {:.1} Hz（Q={:.2}）", cutoff_hz, q)
            }
            SidechainFilterConfig::LowPass { cutoff_hz, q } => {
                format!("侧链预处理滤波：二阶低通 {:.1} Hz（Q={:.2}）", cutoff_hz, q)
            }
            SidechainFilterConfig::BandPass {
                low_cut_hz,
                high_cut_hz,
                q,
            } => format!(
                "侧链预处理滤波：级联带通 {:.1} Hz 至 {:.1} Hz（Q={:.2}）",
                low_cut_hz, high_cut_hz, q
            ),
        };
        let gate_state_label = match self.gate_state {
            GateState::Closed => "关闭",
            GateState::Open => "开启",
        };
        let gate_summary = format!(
            "阈值门控：当前状态{}，开启 {:.1} dB / 关闭 {:.1} dB / 软拐点 {:.1} dB，累计切换 {} 次，滞回防颤振抑制 {} 次",
            gate_state_label,
            self.config.gate.open_threshold_db,
            self.config.gate.close_threshold_db,
            self.config.gate.knee_width_db,
            self.gate_transitions,
            self.chatter_suppressions
        );

        let audits = self.audit_routes();
        let mut warnings = Vec::new();
        let mut violated_routes = 0_usize;
        for audit in audits.values() {
            if !audit.is_zipper_free {
                violated_routes += 1;
            }
            for item in &audit.diagnostics {
                warnings.push(item.clone());
            }
        }
        if self.non_finite_sanitized > 0 {
            warnings.push(format!(
                "侧链输入共清洗 {} 个非有限采样值（已归零防污染）",
                self.non_finite_sanitized
            ));
        }

        let zipper_summary = if violated_routes == 0 {
            format!(
                "防拉链抖动审计：全部 {} 条路由输出平滑，未检出超限跳变或高频微颤振",
                audits.len()
            )
        } else {
            format!(
                "防拉链抖动审计：{} / {} 条路由触发拉链或抖动告警，请增大平滑时间或收紧斜率限速",
                violated_routes,
                audits.len()
            )
        };

        let headline = format!(
            "侧链包络跟随调制器运行报告（采样率 {:.0} Hz，已处理 {} 帧，路由 {} 条）",
            self.config.sample_rate_hz,
            self.samples_processed,
            self.routes.len()
        );

        FollowerDiagnosticsSummary {
            headline,
            detector_summary,
            filter_summary,
            gate_summary,
            zipper_summary,
            warnings,
        }
    }

    fn advance_envelope(&mut self, detector_level: f64) {
        if detector_level > self.envelope_linear {
            let allow_attack = match self.stage {
                EnvelopeStage::Idle | EnvelopeStage::Attack => true,
                EnvelopeStage::Hold | EnvelopeStage::Release => {
                    self.config.ballistics.retrigger_on_peak
                }
            };
            if allow_attack {
                self.stage = EnvelopeStage::Attack;
                self.envelope_linear += self.attack_coeff * (detector_level - self.envelope_linear);
                self.hold_remaining = self.hold_samples;
                self.envelope_linear =
                    flush_denormal(self.envelope_linear, &mut self.denormal_flushes);
                return;
            }
        }

        if self.hold_remaining > 0 && self.envelope_linear > FLOOR_LINEAR {
            self.stage = EnvelopeStage::Hold;
            self.hold_remaining -= 1;
            return;
        }

        if self.envelope_linear > FLOOR_LINEAR || detector_level > FLOOR_LINEAR {
            self.stage = EnvelopeStage::Release;
            self.envelope_linear += self.release_coeff * (detector_level - self.envelope_linear);
            self.envelope_linear = flush_denormal(self.envelope_linear, &mut self.denormal_flushes);
            if self.envelope_linear <= FLOOR_LINEAR && detector_level <= FLOOR_LINEAR {
                self.envelope_linear = 0.0;
                self.stage = EnvelopeStage::Idle;
            }
        } else {
            self.envelope_linear = 0.0;
            self.stage = EnvelopeStage::Idle;
        }
    }

    fn evaluate_gate_and_normalize(&mut self, envelope_db: f64) -> f64 {
        let gate = self.config.gate;
        match self.gate_state {
            GateState::Closed => {
                if envelope_db >= gate.open_threshold_db {
                    self.gate_state = GateState::Open;
                    self.gate_transitions += 1;
                } else if envelope_db >= gate.close_threshold_db {
                    self.chatter_suppressions += 1;
                }
            }
            GateState::Open => {
                if envelope_db < gate.close_threshold_db {
                    self.gate_state = GateState::Closed;
                    self.gate_transitions += 1;
                } else if envelope_db < gate.open_threshold_db {
                    self.chatter_suppressions += 1;
                }
            }
        }

        if self.gate_state == GateState::Closed {
            return 0.0;
        }

        let span = (gate.ceiling_db - gate.close_threshold_db).max(1.0e-6);
        let raw_norm = ((envelope_db - gate.close_threshold_db) / span).clamp(0.0, 1.0);
        if gate.knee_width_db <= 1.0e-9 {
            return raw_norm;
        }
        let half_knee = gate.knee_width_db * 0.5;
        let knee_low = gate.open_threshold_db - half_knee;
        let knee_high = gate.open_threshold_db + half_knee;
        if envelope_db <= knee_low {
            0.0
        } else if envelope_db >= knee_high {
            raw_norm
        } else {
            let t = (envelope_db - knee_low) / gate.knee_width_db;
            let smooth_blend = t * t * (3.0 - 2.0 * t);
            (raw_norm * smooth_blend).clamp(0.0, 1.0)
        }
    }
}

fn validate_config(config: &SidechainFollowerConfig) -> Result<(), SidechainFollowerError> {
    if !config.sample_rate_hz.is_finite()
        || config.sample_rate_hz < MIN_SAMPLE_RATE_HZ
        || config.sample_rate_hz > MAX_SAMPLE_RATE_HZ
    {
        return Err(SidechainFollowerError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }
    if let DetectionMode::Hybrid { rms_weight } = config.detection_mode
        && (!rms_weight.is_finite() || !(0.0..=1.0).contains(&rms_weight))
    {
        return Err(SidechainFollowerError::InvalidHybridWeight { rms_weight });
    }
    if !config.rms_window_ms.is_finite()
        || config.rms_window_ms < MIN_RMS_WINDOW_MS
        || config.rms_window_ms > MAX_RMS_WINDOW_MS
    {
        return Err(SidechainFollowerError::InvalidRmsWindowMs {
            window_ms: config.rms_window_ms,
        });
    }
    validate_ballistics(config.ballistics)?;
    validate_filter(config.sample_rate_hz, config.filter)?;
    validate_gate(config.gate)?;
    validate_audit_thresholds(config.audit)?;
    Ok(())
}

fn validate_ballistics(b: EnvelopeBallisticsConfig) -> Result<(), SidechainFollowerError> {
    if !b.attack_ms.is_finite() || b.attack_ms < MIN_ATTACK_MS || b.attack_ms > MAX_ATTACK_MS {
        return Err(SidechainFollowerError::InvalidBallistics {
            field: "起音时间",
            value_ms: b.attack_ms,
            min_ms: MIN_ATTACK_MS,
            max_ms: MAX_ATTACK_MS,
        });
    }
    if !b.hold_ms.is_finite() || b.hold_ms < 0.0 || b.hold_ms > MAX_HOLD_MS {
        return Err(SidechainFollowerError::InvalidBallistics {
            field: "保持时间",
            value_ms: b.hold_ms,
            min_ms: 0.0,
            max_ms: MAX_HOLD_MS,
        });
    }
    if !b.release_ms.is_finite() || b.release_ms < MIN_RELEASE_MS || b.release_ms > MAX_RELEASE_MS {
        return Err(SidechainFollowerError::InvalidBallistics {
            field: "释放时间",
            value_ms: b.release_ms,
            min_ms: MIN_RELEASE_MS,
            max_ms: MAX_RELEASE_MS,
        });
    }
    Ok(())
}

fn validate_filter(
    sample_rate_hz: f64,
    filter: SidechainFilterConfig,
) -> Result<(), SidechainFollowerError> {
    let max_hz = sample_rate_hz * 0.45;
    match filter {
        SidechainFilterConfig::Bypass => Ok(()),
        SidechainFilterConfig::HighPass { cutoff_hz, q }
        | SidechainFilterConfig::LowPass { cutoff_hz, q } => {
            if !cutoff_hz.is_finite() || cutoff_hz <= 0.0 || cutoff_hz >= max_hz {
                return Err(SidechainFollowerError::InvalidFilterCutoff { cutoff_hz, max_hz });
            }
            if !q.is_finite() || !(MIN_FILTER_Q..=MAX_FILTER_Q).contains(&q) {
                return Err(SidechainFollowerError::InvalidFilterQ { q });
            }
            Ok(())
        }
        SidechainFilterConfig::BandPass {
            low_cut_hz,
            high_cut_hz,
            q,
        } => {
            if !low_cut_hz.is_finite() || low_cut_hz <= 0.0 || low_cut_hz >= max_hz {
                return Err(SidechainFollowerError::InvalidFilterCutoff {
                    cutoff_hz: low_cut_hz,
                    max_hz,
                });
            }
            if !high_cut_hz.is_finite() || high_cut_hz <= 0.0 || high_cut_hz >= max_hz {
                return Err(SidechainFollowerError::InvalidFilterCutoff {
                    cutoff_hz: high_cut_hz,
                    max_hz,
                });
            }
            if low_cut_hz >= high_cut_hz {
                return Err(SidechainFollowerError::InvalidBandPassRange {
                    low_cut_hz,
                    high_cut_hz,
                });
            }
            if !q.is_finite() || !(MIN_FILTER_Q..=MAX_FILTER_Q).contains(&q) {
                return Err(SidechainFollowerError::InvalidFilterQ { q });
            }
            Ok(())
        }
    }
}

fn validate_gate(gate: ThresholdGateConfig) -> Result<(), SidechainFollowerError> {
    if !gate.open_threshold_db.is_finite()
        || !gate.close_threshold_db.is_finite()
        || !gate.ceiling_db.is_finite()
        || gate.close_threshold_db < MIN_THRESHOLD_DB
        || gate.ceiling_db > MAX_THRESHOLD_DB
        || gate.close_threshold_db > gate.open_threshold_db
        || gate.open_threshold_db >= gate.ceiling_db
    {
        return Err(SidechainFollowerError::InvalidThresholdRange {
            open_db: gate.open_threshold_db,
            close_db: gate.close_threshold_db,
            ceiling_db: gate.ceiling_db,
        });
    }
    if !gate.knee_width_db.is_finite() || !(0.0..=MAX_KNEE_WIDTH_DB).contains(&gate.knee_width_db) {
        return Err(SidechainFollowerError::InvalidKneeWidth {
            knee_width_db: gate.knee_width_db,
        });
    }
    Ok(())
}

fn validate_audit_thresholds(audit: ZipperAuditThresholds) -> Result<(), SidechainFollowerError> {
    if !audit.max_step_delta.is_finite() || audit.max_step_delta <= 0.0 {
        return Err(SidechainFollowerError::InvalidAuditThresholds {
            detail: "单步最大允许跳变阈值必须为正有限值".to_string(),
        });
    }
    if !audit.reversal_epsilon.is_finite() || audit.reversal_epsilon < 0.0 {
        return Err(SidechainFollowerError::InvalidAuditThresholds {
            detail: "微抖动方向反转死区阈值必须为非负有限值".to_string(),
        });
    }
    Ok(())
}

fn validate_route(route: &TargetModulationRoute) -> Result<(), SidechainFollowerError> {
    if route.route_id.trim().is_empty() || route.target_param_id.trim().is_empty() {
        return Err(SidechainFollowerError::InvalidRouteId);
    }
    if !route.min_value.is_finite()
        || !route.max_value.is_finite()
        || !route.base_value.is_finite()
        || route.min_value >= route.max_value
        || route.base_value < route.min_value
        || route.base_value > route.max_value
    {
        return Err(SidechainFollowerError::InvalidTargetRange {
            route_id: route.route_id.clone(),
            min_value: route.min_value,
            max_value: route.max_value,
            base_value: route.base_value,
        });
    }
    if !route.depth.is_finite() || !(0.0..=1.0).contains(&route.depth) {
        return Err(SidechainFollowerError::InvalidRouteParameter {
            route_id: route.route_id.clone(),
            field: "调制深度",
            value: route.depth,
        });
    }
    if !route.smooth_ms.is_finite() || !(0.0..=5_000.0).contains(&route.smooth_ms) {
        return Err(SidechainFollowerError::InvalidRouteParameter {
            route_id: route.route_id.clone(),
            field: "输出平滑时间",
            value: route.smooth_ms,
        });
    }
    if !route.max_slew_per_sample.is_finite() || route.max_slew_per_sample <= 0.0 {
        return Err(SidechainFollowerError::InvalidRouteParameter {
            route_id: route.route_id.clone(),
            field: "单样本最大斜率",
            value: route.max_slew_per_sample,
        });
    }
    match route.curve {
        MappingCurve::Linear => {}
        MappingCurve::Exponential { power } => {
            if !power.is_finite() || !(0.1..=12.0).contains(&power) {
                return Err(SidechainFollowerError::InvalidCurveParameter {
                    route_id: route.route_id.clone(),
                    detail: format!("指数幂次 {power} 超出 0.1 至 12.0 范围"),
                });
            }
        }
        MappingCurve::Logarithmic { steepness } => {
            if !steepness.is_finite() || !(0.5..=64.0).contains(&steepness) {
                return Err(SidechainFollowerError::InvalidCurveParameter {
                    route_id: route.route_id.clone(),
                    detail: format!("对数陡度 {steepness} 超出 0.5 至 64.0 范围"),
                });
            }
        }
        MappingCurve::SCurve { tension } => {
            if !tension.is_finite() || !(0.2..=10.0).contains(&tension) {
                return Err(SidechainFollowerError::InvalidCurveParameter {
                    route_id: route.route_id.clone(),
                    detail: format!("S 曲线张力 {tension} 超出 0.2 至 10.0 范围"),
                });
            }
        }
        MappingCurve::Stepped { levels } => {
            if levels < 2 {
                return Err(SidechainFollowerError::InvalidCurveParameter {
                    route_id: route.route_id.clone(),
                    detail: format!("阶梯量化级数 {levels} 必须至少为 2"),
                });
            }
        }
    }
    Ok(())
}

fn compute_smoothing_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 1.0e-9 {
        return 1.0;
    }
    let tau_samples = (time_ms * 0.001 * sample_rate_hz).max(1.0e-6);
    (1.0 - (-1.0 / tau_samples).exp()).clamp(0.0, 1.0)
}

fn sanitize_input(value: f64, non_finite_count: &mut u64, denormal_flushes: &mut u64) -> f64 {
    if !value.is_finite() {
        *non_finite_count += 1;
        return 0.0;
    }
    flush_denormal(value, denormal_flushes)
}

fn flush_denormal(value: f64, denormal_flushes: &mut u64) -> f64 {
    if value != 0.0 && value.abs() < DENORMAL_THRESHOLD {
        *denormal_flushes += 1;
        0.0
    } else {
        value
    }
}

fn link_channels(left: f64, right: f64, mode: ChannelLinkMode) -> f64 {
    match mode {
        ChannelLinkMode::MonoSum => 0.5 * (left + right),
        ChannelLinkMode::MaxAbs => {
            if left.abs() >= right.abs() {
                left
            } else {
                right
            }
        }
        ChannelLinkMode::LeftOnly => left,
        ChannelLinkMode::RightOnly => right,
        ChannelLinkMode::MidOnly => 0.5 * (left + right),
        ChannelLinkMode::SideOnly => 0.5 * (left - right),
    }
}

fn linear_to_db(linear: f64) -> f64 {
    if linear <= FLOOR_LINEAR {
        FLOOR_DB
    } else {
        (20.0 * linear.log10()).max(FLOOR_DB)
    }
}

fn shape_curve(normalized: f64, curve: MappingCurve) -> f64 {
    let x = normalized.clamp(0.0, 1.0);
    match curve {
        MappingCurve::Linear => x,
        MappingCurve::Exponential { power } => x.powf(power).clamp(0.0, 1.0),
        MappingCurve::Logarithmic { steepness } => {
            ((1.0 + steepness * x).ln() / (1.0 + steepness).ln()).clamp(0.0, 1.0)
        }
        MappingCurve::SCurve { tension } => {
            let s = x * x * (3.0 - 2.0 * x);
            let shifted = (2.0 * s - 1.0).clamp(-1.0, 1.0);
            let shaped = shifted.signum() * shifted.abs().powf(1.0 / tension);
            (0.5 * (shaped + 1.0)).clamp(0.0, 1.0)
        }
        MappingCurve::Stepped { levels } => {
            let steps = (levels - 1) as f64;
            ((x * steps).round() / steps).clamp(0.0, 1.0)
        }
    }
}

fn step_route(
    runtime: &mut RouteRuntimeState,
    gated_normalized: f64,
    audit_cfg: ZipperAuditThresholds,
    denormal_flushes: &mut u64,
) -> RouteFrameOutput {
    let span = runtime.route.max_value - runtime.route.min_value;
    let raw_unclamped = if !runtime.route.enabled {
        runtime.route.base_value
    } else {
        let shaped = shape_curve(gated_normalized, runtime.route.curve);
        let excursion = shaped * runtime.route.depth * span;
        match runtime.route.direction {
            ModulationDirection::Forward => runtime.route.base_value + excursion,
            ModulationDirection::InvertedDucking => runtime.route.base_value - excursion,
        }
    };

    let mut range_clamped = false;
    let raw_target_value = if raw_unclamped < runtime.route.min_value {
        range_clamped = true;
        runtime.range_clamp_events += 1;
        runtime.route.min_value
    } else if raw_unclamped > runtime.route.max_value {
        range_clamped = true;
        runtime.range_clamp_events += 1;
        runtime.route.max_value
    } else {
        raw_unclamped
    };

    let proposed_next =
        runtime.current_value + runtime.smooth_coeff * (raw_target_value - runtime.current_value);
    let mut delta = proposed_next - runtime.current_value;
    let mut slew_clamped = false;
    if delta.abs() > runtime.route.max_slew_per_sample {
        delta = delta.signum() * runtime.route.max_slew_per_sample;
        slew_clamped = true;
        runtime.slew_clamp_events += 1;
    }

    let next_val = flush_denormal(
        (runtime.current_value + delta).clamp(runtime.route.min_value, runtime.route.max_value),
        denormal_flushes,
    );
    let applied_delta = next_val - runtime.current_value;
    let abs_delta = applied_delta.abs();
    if abs_delta > runtime.max_observed_step_delta {
        runtime.max_observed_step_delta = abs_delta;
    }
    if abs_delta > audit_cfg.max_step_delta {
        runtime.zipper_step_violations += 1;
    }
    if runtime.samples_processed > 0
        && abs_delta > audit_cfg.reversal_epsilon
        && runtime.previous_delta.abs() > audit_cfg.reversal_epsilon
        && applied_delta.signum() != runtime.previous_delta.signum()
    {
        runtime.direction_reversals += 1;
    }

    runtime.previous_delta = applied_delta;
    runtime.current_value = next_val;
    runtime.samples_processed += 1;

    RouteFrameOutput {
        route_id: runtime.route.route_id.clone(),
        target_param_id: runtime.route.target_param_id.clone(),
        raw_target_value,
        smoothed_value: next_val,
        applied_delta,
        slew_clamped,
        range_clamped,
    }
}

fn build_route_audit(
    runtime: &RouteRuntimeState,
    audit_cfg: ZipperAuditThresholds,
) -> RouteZipperAudit {
    let mut diagnostics = Vec::new();
    if runtime.zipper_step_violations > 0 {
        diagnostics.push(format!(
            "路由「{}」（目标参数 {}）检测到 {} 次超限单步跳变，最大步进 {:.5} 超过阈值 {:.5}",
            runtime.route.route_id,
            runtime.route.target_param_id,
            runtime.zipper_step_violations,
            runtime.max_observed_step_delta,
            audit_cfg.max_step_delta
        ));
    }
    if runtime.direction_reversals > audit_cfg.max_reversals_per_block {
        diagnostics.push(format!(
            "路由「{}」（目标参数 {}）检测到 {} 次高频方向反转抖动，超过允许上限 {}",
            runtime.route.route_id,
            runtime.route.target_param_id,
            runtime.direction_reversals,
            audit_cfg.max_reversals_per_block
        ));
    }
    let is_zipper_free = runtime.zipper_step_violations == 0
        && runtime.direction_reversals <= audit_cfg.max_reversals_per_block;
    RouteZipperAudit {
        route_id: runtime.route.route_id.clone(),
        target_param_id: runtime.route.target_param_id.clone(),
        samples_processed: runtime.samples_processed,
        max_observed_step_delta: runtime.max_observed_step_delta,
        slew_clamp_events: runtime.slew_clamp_events,
        range_clamp_events: runtime.range_clamp_events,
        zipper_step_violations: runtime.zipper_step_violations,
        direction_reversals: runtime.direction_reversals,
        is_zipper_free,
        diagnostics,
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[allow(clippy::too_many_arguments)]
fn compute_snapshot_hash(
    sample_rate_hz: f64,
    samples_processed: u64,
    envelope_linear: f64,
    stage: EnvelopeStage,
    gate_state: GateState,
    gate_transitions: u64,
    non_finite_sanitized: u64,
    denormal_flushes: u64,
    route_current_values: &BTreeMap<String, f64>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_update(hash, &sample_rate_hz.to_bits().to_le_bytes());
    hash = fnv1a_update(hash, &samples_processed.to_le_bytes());
    hash = fnv1a_update(hash, &envelope_linear.to_bits().to_le_bytes());
    let stage_byte: u8 = match stage {
        EnvelopeStage::Idle => 0,
        EnvelopeStage::Attack => 1,
        EnvelopeStage::Hold => 2,
        EnvelopeStage::Release => 3,
    };
    let gate_byte: u8 = match gate_state {
        GateState::Closed => 0,
        GateState::Open => 1,
    };
    hash = fnv1a_update(hash, &[stage_byte, gate_byte]);
    hash = fnv1a_update(hash, &gate_transitions.to_le_bytes());
    hash = fnv1a_update(hash, &non_finite_sanitized.to_le_bytes());
    hash = fnv1a_update(hash, &denormal_flushes.to_le_bytes());
    for (route_id, val) in route_current_values {
        hash = fnv1a_update(hash, route_id.as_bytes());
        hash = fnv1a_update(hash, &val.to_bits().to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
