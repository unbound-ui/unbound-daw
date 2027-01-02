use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_FILTER_FREQ_HZ: f64 = 10.0;
const MIN_FILTER_Q: f64 = 0.1;
const MAX_FILTER_Q: f64 = 24.0;
const MIN_FILTER_GAIN_DB: f64 = -36.0;
const MAX_FILTER_GAIN_DB: f64 = 36.0;
const MIN_FLOOR_DB: f64 = -120.0;
const MAX_CEILING_DB: f64 = 24.0;
const MAX_LOOKAHEAD_MS: f64 = 50.0;
const MAX_PDC_BUDGET_MS: f64 = 250.0;
const MIN_RATIO: f64 = 1.0;
const MAX_RATIO: f64 = 100.0;
const MAX_KNEE_DB: f64 = 30.0;
const MAX_RANGE_REDUCTION_DB: f64 = 96.0;
const MIN_TIME_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 500.0;
const MAX_HOLD_MS: f64 = 2_000.0;
const MAX_RELEASE_MS: f64 = 10_000.0;
const MIN_INPUT_TRIM_DB: f64 = -60.0;
const MAX_INPUT_TRIM_DB: f64 = 36.0;
const MAX_FILTER_BANDS: usize = 8;
const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyInputSourceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DuckingTargetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SidechainRouteId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FilterBandId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PresetId(pub u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SidechainRoutingError {
    InvalidSampleRate(u32),
    InvalidIdentifier(&'static str),
    EmptyLabel(&'static str),
    DuplicateSource(u64),
    DuplicateTarget(u64),
    DuplicateRoute(u64),
    MissingSource(u64),
    MissingTarget(u64),
    MissingRoute(u64),
    SelfRoutingForbidden(u64),
    SampleRateMismatch {
        source_hz: u32,
        target_hz: u32,
    },
    InvalidChannelCount(u8),
    InvalidTrimDb,
    InvalidFilterFrequency,
    InvalidFilterQ,
    InvalidFilterGainDb,
    TooManyFilterBands(usize),
    InvalidCrossoverOrder,
    InvalidLookaheadWindow,
    LookaheadExceedsBudget {
        requested_ms: String,
        budget_ms: String,
    },
    InvalidThresholdDb,
    InvalidRatio,
    InvalidKneeDb,
    InvalidRangeReductionDb,
    InvalidEnvelopeTime(&'static str),
    InvalidDryWetMix,
    InvalidStereoLinkRatio,
    InvalidRouteWeight,
    FeedbackCycleDetected(Vec<u64>),
    ConflictRejected {
        existing_route_id: u64,
        incoming_route_id: u64,
        target_id: u64,
    },
    InvalidBlockLength,
    SnapshotFormatError(String),
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    UnsupportedSchemaVersion(u32),
    SourceUnavailable(u64),
}

impl fmt::Display for SidechainRoutingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(sr) => write!(f, "采样率超出允许范围（8000-384000 Hz）：{sr}"),
            Self::InvalidIdentifier(field) => write!(f, "标识符必须大于零：{field}"),
            Self::EmptyLabel(field) => write!(f, "名称或标签不能为空：{field}"),
            Self::DuplicateSource(id) => write!(f, "键控源已存在，无法重复注册：{id}"),
            Self::DuplicateTarget(id) => write!(f, "闪避目标已存在，无法重复注册：{id}"),
            Self::DuplicateRoute(id) => write!(f, "侧链路由已存在，无法重复添加：{id}"),
            Self::MissingSource(id) => write!(f, "未找到指定的键控源：{id}"),
            Self::MissingTarget(id) => write!(f, "未找到指定的闪避目标：{id}"),
            Self::MissingRoute(id) => write!(f, "未找到指定的侧链路由：{id}"),
            Self::SelfRoutingForbidden(id) => write!(f, "禁止目标直接自路由形成侧链闭环：{id}"),
            Self::SampleRateMismatch {
                source_hz,
                target_hz,
            } => {
                write!(
                    f,
                    "键控源采样率与目标采样率不一致：{source_hz} Hz != {target_hz} Hz"
                )
            }
            Self::InvalidChannelCount(ch) => write!(f, "声道数不受支持，仅支持 1 至 8 声道：{ch}"),
            Self::InvalidTrimDb => write!(f, "输入增益微调超出允许范围（-60.0 至 36.0 dB）"),
            Self::InvalidFilterFrequency => {
                write!(f, "滤波频率必须位于 10 Hz 至奈奎斯特频率 98% 之间")
            }
            Self::InvalidFilterQ => write!(f, "滤波器 Q 值必须位于 0.1 至 24.0 之间"),
            Self::InvalidFilterGainDb => write!(f, "滤波器增益必须位于 -36.0 至 36.0 dB 之间"),
            Self::TooManyFilterBands(count) => {
                write!(f, "侧链滤波频段数量超过上限（最多 8 段）：{count}")
            }
            Self::InvalidCrossoverOrder => {
                write!(f, "分频点设置无效，低频分频点必须严格小于高频分频点")
            }
            Self::InvalidLookaheadWindow => write!(f, "前瞻窗口、预触发或保持参数超出有效范围"),
            Self::LookaheadExceedsBudget {
                requested_ms,
                budget_ms,
            } => {
                write!(
                    f,
                    "请求的前瞻延迟（{requested_ms} ms）超出预算上限（{budget_ms} ms）"
                )
            }
            Self::InvalidThresholdDb => write!(f, "阈值必须位于 -120.0 至 24.0 dB 之间"),
            Self::InvalidRatio => write!(f, "压缩比率必须位于 1.0 至 100.0 之间"),
            Self::InvalidKneeDb => write!(f, "软拐点宽度必须位于 0.0 至 30.0 dB 之间"),
            Self::InvalidRangeReductionDb => write!(f, "最大闪避深度必须位于 0.0 至 96.0 dB 之间"),
            Self::InvalidEnvelopeTime(field) => {
                write!(f, "包络时间参数无效或超出允许范围：{field}")
            }
            Self::InvalidDryWetMix => write!(f, "干湿混合比例必须位于 0.0 至 1.0 之间"),
            Self::InvalidStereoLinkRatio => write!(f, "立体声联动比例必须位于 0.0 至 1.0 之间"),
            Self::InvalidRouteWeight => write!(f, "路由权重必须为有限非负数值且不超过 10.0"),
            Self::FeedbackCycleDetected(path) => {
                write!(f, "检测到侧链路由反馈环路，节点路径：{path:?}")
            }
            Self::ConflictRejected {
                existing_route_id,
                incoming_route_id,
                target_id,
            } => write!(
                f,
                "目标 {target_id} 存在路由冲突，已保留 {existing_route_id} 并拒绝 {incoming_route_id}"
            ),
            Self::InvalidBlockLength => write!(f, "音频处理缓冲区的左右声道长度不一致或为空"),
            Self::SnapshotFormatError(msg) => write!(f, "快照格式解析失败：{msg}"),
            Self::SnapshotChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "快照校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}"
                )
            }
            Self::UnsupportedSchemaVersion(ver) => write!(f, "不支持的快照架构版本：{ver}"),
            Self::SourceUnavailable(id) => write!(f, "键控源当前不可用且无有效备份源：{id}"),
        }
    }
}

impl std::error::Error for SidechainRoutingError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum KeySourceKind {
    TrackPreFader,
    TrackPostFader,
    TrackPostFx,
    BusGroup,
    AuxSend,
    ExternalHardwareInput,
    InternalOscillatorTrigger,
    MidiGateTrigger,
}

impl KeySourceKind {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::TrackPreFader => "track_pre_fader",
            Self::TrackPostFader => "track_post_fader",
            Self::TrackPostFx => "track_post_fx",
            Self::BusGroup => "bus_group",
            Self::AuxSend => "aux_send",
            Self::ExternalHardwareInput => "external_hw_input",
            Self::InternalOscillatorTrigger => "internal_osc",
            Self::MidiGateTrigger => "midi_gate",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "track_pre_fader" => Some(Self::TrackPreFader),
            "track_post_fader" => Some(Self::TrackPostFader),
            "track_post_fx" => Some(Self::TrackPostFx),
            "bus_group" => Some(Self::BusGroup),
            "aux_send" => Some(Self::AuxSend),
            "external_hw_input" => Some(Self::ExternalHardwareInput),
            "internal_osc" => Some(Self::InternalOscillatorTrigger),
            "midi_gate" => Some(Self::MidiGateTrigger),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TrackPreFader => "轨道推子前",
            Self::TrackPostFader => "轨道推子后",
            Self::TrackPostFx => "轨道效果器后",
            Self::BusGroup => "编组总线",
            Self::AuxSend => "辅助发送",
            Self::ExternalHardwareInput => "外部硬件输入",
            Self::InternalOscillatorTrigger => "内部振荡器触发",
            Self::MidiGateTrigger => "MIDI 门控触发",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelTapMode {
    StereoSum,
    StereoLinkedMax,
    StereoLinkedRms,
    LeftOnly,
    RightOnly,
    MidOnly,
    SideOnly,
}

impl ChannelTapMode {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::StereoSum => "stereo_sum",
            Self::StereoLinkedMax => "stereo_linked_max",
            Self::StereoLinkedRms => "stereo_linked_rms",
            Self::LeftOnly => "left_only",
            Self::RightOnly => "right_only",
            Self::MidOnly => "mid_only",
            Self::SideOnly => "side_only",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "stereo_sum" => Some(Self::StereoSum),
            "stereo_linked_max" => Some(Self::StereoLinkedMax),
            "stereo_linked_rms" => Some(Self::StereoLinkedRms),
            "left_only" => Some(Self::LeftOnly),
            "right_only" => Some(Self::RightOnly),
            "mid_only" => Some(Self::MidOnly),
            "side_only" => Some(Self::SideOnly),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DetectionTopology {
    Peak,
    Rms,
    TruePeakApprox,
    HybridTransientRms,
}

impl DetectionTopology {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Peak => "peak",
            Self::Rms => "rms",
            Self::TruePeakApprox => "true_peak_approx",
            Self::HybridTransientRms => "hybrid_transient_rms",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "peak" => Some(Self::Peak),
            "rms" => Some(Self::Rms),
            "true_peak_approx" => Some(Self::TruePeakApprox),
            "hybrid_transient_rms" => Some(Self::HybridTransientRms),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterSlope {
    Slope12DbPerOct,
    Slope24DbPerOct,
    Slope36DbPerOct,
    Slope48DbPerOct,
}

impl FilterSlope {
    pub fn stages(self) -> usize {
        match self {
            Self::Slope12DbPerOct => 1,
            Self::Slope24DbPerOct => 2,
            Self::Slope36DbPerOct => 3,
            Self::Slope48DbPerOct => 4,
        }
    }
    pub fn as_code(self) -> &'static str {
        match self {
            Self::Slope12DbPerOct => "12db",
            Self::Slope24DbPerOct => "24db",
            Self::Slope36DbPerOct => "36db",
            Self::Slope48DbPerOct => "48db",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "12db" => Some(Self::Slope12DbPerOct),
            "24db" => Some(Self::Slope24DbPerOct),
            "36db" => Some(Self::Slope36DbPerOct),
            "48db" => Some(Self::Slope48DbPerOct),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FilterShape {
    HighPass,
    LowPass,
    BandPass,
    Notch,
    LowShelf,
    HighShelf,
    Bell,
}

impl FilterShape {
    pub fn as_code(self) -> &'static str {
        match self {
            Self::HighPass => "high_pass",
            Self::LowPass => "low_pass",
            Self::BandPass => "band_pass",
            Self::Notch => "notch",
            Self::LowShelf => "low_shelf",
            Self::HighShelf => "high_shelf",
            Self::Bell => "bell",
        }
    }
    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "high_pass" => Some(Self::HighPass),
            "low_pass" => Some(Self::LowPass),
            "band_pass" => Some(Self::BandPass),
            "notch" => Some(Self::Notch),
            "low_shelf" => Some(Self::LowShelf),
            "high_shelf" => Some(Self::HighShelf),
            "bell" => Some(Self::Bell),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BandSplitMode {
    FullBand,
    LowBandOnly,
    MidBandOnly,
    HighBandOnly,
    DynamicCrossover,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TriggerMode {
    ContinuousEnvelope,
    TransientGate,
    DualStageAdaptive,
    MidiSynced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LookaheadCompensationMode {
    PdcFullDelay,
    LowLatencyZeroLookahead,
    PartialClamped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditionMonitorMode {
    Off,
    KeyRaw,
    KeyFiltered,
    GainReductionDelta,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouteStatus {
    Active,
    Muted,
    Bypassed,
    SoloAudition,
    DisabledByCycleGuard,
    DisabledByMissingSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DuckingCurveShape {
    LinearDb,
    ExponentialSmooth,
    LogarithmicPunch,
    SCurveTransparent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PriorityFallbackAction {
    HoldLastGain,
    FastReleaseToUnity,
    MuteDucking,
    SwitchToBackupSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictResolutionPolicy {
    FirstRegisteredWins,
    HighestPriorityWins,
    RejectDuplicate,
    AllowParallelSum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PresetCategory {
    KickBassElectronic,
    VocalMusicBroadcast,
    SnareRoomControl,
    SubBassTighten,
    DialogueAutoDuck,
    PadRhythmicPump,
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyInputSourceSpec {
    pub id: KeyInputSourceId,
    pub label: String,
    pub kind: KeySourceKind,
    pub channel_count: u8,
    pub sample_rate_hz: u32,
    pub tap_mode: ChannelTapMode,
    pub input_trim_db: f64,
    pub polarity_invert: bool,
    pub priority: u16,
    pub available: bool,
    pub backup_source_id: Option<KeyInputSourceId>,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuckingTargetSpec {
    pub id: DuckingTargetId,
    pub label: String,
    pub channel_count: u8,
    pub sample_rate_hz: u32,
    pub max_allowed_latency_samples: usize,
    pub bypass_when_silent: bool,
    pub group_tag: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BiquadCoefficients {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl BiquadCoefficients {
    pub fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    pub fn is_stable(self) -> bool {
        self.b0.is_finite()
            && self.b1.is_finite()
            && self.b2.is_finite()
            && self.a1.is_finite()
            && self.a2.is_finite()
            && self.a2.abs() < 1.0
            && (1.0 + self.a1 + self.a2) > 0.0
            && (1.0 - self.a1 + self.a2) > 0.0
    }

    pub fn magnitude_response_db(self, freq_hz: f64, sample_rate_hz: u32) -> f64 {
        let omega = 2.0 * PI * freq_hz / f64::from(sample_rate_hz);
        let (sin1, cos1) = omega.sin_cos();
        let (sin2, cos2) = (2.0 * omega).sin_cos();
        let num_re = self.b0 + self.b1 * cos1 + self.b2 * cos2;
        let num_im = -(self.b1 * sin1 + self.b2 * sin2);
        let den_re = 1.0 + self.a1 * cos1 + self.a2 * cos2;
        let den_im = -(self.a1 * sin1 + self.a2 * sin2);
        let num_sq = num_re * num_re + num_im * num_im;
        let den_sq = (den_re * den_re + den_im * den_im).max(EPSILON);
        linear_to_db((num_sq / den_sq).sqrt().max(1e-9))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BiquadState {
    pub z1: f64,
    pub z2: f64,
}

impl BiquadState {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }

    pub fn process_sample(&mut self, input: f64, coeffs: BiquadCoefficients) -> f64 {
        let x = sanitize_sample(input);
        let y = coeffs.b0 * x + self.z1;
        self.z1 = sanitize_sample(coeffs.b1 * x - coeffs.a1 * y + self.z2);
        self.z2 = sanitize_sample(coeffs.b2 * x - coeffs.a2 * y);
        sanitize_sample(y)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainFilterBandSpec {
    pub id: FilterBandId,
    pub shape: FilterShape,
    pub freq_hz: f64,
    pub q_factor: f64,
    pub gain_db: f64,
    pub slope: FilterSlope,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainFilterChainSpec {
    pub bands: Vec<SidechainFilterBandSpec>,
    pub band_split_mode: BandSplitMode,
    pub crossover_low_hz: f64,
    pub crossover_high_hz: f64,
    pub listen_band_only: bool,
}

impl Default for SidechainFilterChainSpec {
    fn default() -> Self {
        Self {
            bands: Vec::new(),
            band_split_mode: BandSplitMode::FullBand,
            crossover_low_hz: 180.0,
            crossover_high_hz: 3_200.0,
            listen_band_only: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledBiquadStage {
    pub band_id: FilterBandId,
    pub coeffs: BiquadCoefficients,
    pub state: BiquadState,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainFilterBank {
    pub sample_rate_hz: u32,
    pub stages: Vec<CompiledBiquadStage>,
}

impl SidechainFilterBank {
    pub fn compile(
        chain: &SidechainFilterChainSpec,
        sample_rate_hz: u32,
    ) -> Result<Self, SidechainRoutingError> {
        validate_filter_chain(chain, sample_rate_hz)?;
        let mut stages = Vec::new();
        for band in &chain.bands {
            if !band.enabled {
                continue;
            }
            let coeffs = compute_biquad_coefficients(band, sample_rate_hz)?;
            let count = match band.shape {
                FilterShape::HighPass | FilterShape::LowPass => band.slope.stages(),
                _ => 1,
            };
            for _ in 0..count {
                stages.push(CompiledBiquadStage {
                    band_id: band.id,
                    coeffs,
                    state: BiquadState::default(),
                });
            }
        }
        Ok(Self {
            sample_rate_hz,
            stages,
        })
    }

    pub fn reset(&mut self) {
        for stage in &mut self.stages {
            stage.state.reset();
        }
    }

    pub fn process_sample(&mut self, input: f64) -> f64 {
        let mut value = sanitize_sample(input);
        for stage in &mut self.stages {
            value = stage.state.process_sample(value, stage.coeffs);
        }
        value
    }

    pub fn process_block(&mut self, input: &[f64], output: &mut [f64]) {
        for (dst, &src) in output.iter_mut().zip(input.iter()) {
            *dst = self.process_sample(src);
        }
    }

    pub fn frequency_response_db(&self, freq_hz: f64) -> f64 {
        self.stages
            .iter()
            .map(|s| s.coeffs.magnitude_response_db(freq_hz, self.sample_rate_hz))
            .sum()
    }

    pub fn frequency_response_curve(&self, probe_freqs_hz: &[f64]) -> Vec<(f64, f64)> {
        probe_freqs_hz
            .iter()
            .copied()
            .map(|f| (f, self.frequency_response_db(f)))
            .collect()
    }

    pub fn estimate_phase_delay_samples(&self) -> usize {
        self.stages.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LookaheadSpec {
    pub lookahead_ms: f64,
    pub compensation_mode: LookaheadCompensationMode,
    pub max_pdc_budget_ms: f64,
    pub pre_open_ms: f64,
    pub hold_ms: f64,
    pub hysteresis_db: f64,
}

impl Default for LookaheadSpec {
    fn default() -> Self {
        Self {
            lookahead_ms: 2.0,
            compensation_mode: LookaheadCompensationMode::PdcFullDelay,
            max_pdc_budget_ms: 20.0,
            pre_open_ms: 0.5,
            hold_ms: 1.5,
            hysteresis_db: 2.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LookaheadMetrics {
    pub lookahead_samples: usize,
    pub pre_open_samples: usize,
    pub hold_samples: usize,
    pub reported_pdc_samples: usize,
    pub dropped_for_budget_samples: usize,
    pub exceeds_budget: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LookaheadDelayLine {
    buffer: Vec<f64>,
    write_pos: usize,
    delay_samples: usize,
}

impl LookaheadDelayLine {
    pub fn new(delay_samples: usize) -> Self {
        Self {
            buffer: vec![0.0; delay_samples.max(1)],
            write_pos: 0,
            delay_samples,
        }
    }

    pub fn delay_samples(&self) -> usize {
        self.delay_samples
    }

    pub fn reset(&mut self) {
        self.buffer.fill(0.0);
        self.write_pos = 0;
    }

    pub fn resize_for_latency(&mut self, delay_samples: usize) {
        self.delay_samples = delay_samples;
        self.buffer = vec![0.0; delay_samples.max(1)];
        self.write_pos = 0;
    }

    pub fn push_and_pop(&mut self, input: f64) -> f64 {
        let clean = sanitize_sample(input);
        if self.delay_samples == 0 {
            return clean;
        }
        let delayed = self.buffer[self.write_pos];
        self.buffer[self.write_pos] = clean;
        self.write_pos = (self.write_pos + 1) % self.buffer.len();
        delayed
    }

    pub fn peek_newest(&self) -> f64 {
        if self.buffer.is_empty() {
            return 0.0;
        }
        let idx = if self.write_pos == 0 {
            self.buffer.len() - 1
        } else {
            self.write_pos - 1
        };
        self.buffer[idx]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreTriggerEvent {
    pub sample_index: u64,
    pub trigger_level_db: f64,
    pub projected_peak_db: f64,
    pub confidence_ratio: f64,
    pub lead_samples: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientPreTriggerDetector {
    fast_env: f64,
    slow_env: f64,
    fast_coeff: f64,
    slow_coeff: f64,
    threshold_db: f64,
    hysteresis_db: f64,
    lead_samples: usize,
    cooldown_samples: usize,
    cooldown_remaining: usize,
    armed: bool,
    sample_cursor: u64,
}

impl TransientPreTriggerDetector {
    pub fn new(
        sample_rate_hz: u32,
        threshold_db: f64,
        hysteresis_db: f64,
        lead_samples: usize,
        cooldown_ms: f64,
    ) -> Result<Self, SidechainRoutingError> {
        validate_sample_rate(sample_rate_hz)?;
        if !threshold_db.is_finite() || !(MIN_FLOOR_DB..=MAX_CEILING_DB).contains(&threshold_db) {
            return Err(SidechainRoutingError::InvalidThresholdDb);
        }
        Ok(Self {
            fast_env: 0.0,
            slow_env: 0.0,
            fast_coeff: ms_to_coeff(0.25, sample_rate_hz),
            slow_coeff: ms_to_coeff(12.0, sample_rate_hz),
            threshold_db,
            hysteresis_db: hysteresis_db.clamp(0.0, 24.0),
            lead_samples,
            cooldown_samples: ms_to_samples(cooldown_ms.max(0.0), sample_rate_hz),
            cooldown_remaining: 0,
            armed: true,
            sample_cursor: 0,
        })
    }

    pub fn reset(&mut self) {
        self.fast_env = 0.0;
        self.slow_env = 0.0;
        self.cooldown_remaining = 0;
        self.armed = true;
        self.sample_cursor = 0;
    }

    pub fn process_sample(&mut self, key_sample: f64) -> Option<PreTriggerEvent> {
        let abs_val = sanitize_sample(key_sample).abs();
        self.fast_env = abs_val + self.fast_coeff * (self.fast_env - abs_val);
        self.slow_env = abs_val + self.slow_coeff * (self.slow_env - abs_val);
        let current_index = self.sample_cursor;
        self.sample_cursor = self.sample_cursor.saturating_add(1);
        if self.cooldown_remaining > 0 {
            self.cooldown_remaining -= 1;
        }
        let level_db = linear_to_db(self.fast_env.max(1e-9));
        let slow_db = linear_to_db(self.slow_env.max(1e-9));
        if !self.armed && level_db <= self.threshold_db - self.hysteresis_db {
            self.armed = true;
        }
        let crest_db = (level_db - slow_db).max(0.0);
        if self.armed && self.cooldown_remaining == 0 && level_db >= self.threshold_db {
            self.armed = false;
            self.cooldown_remaining = self.cooldown_samples;
            return Some(PreTriggerEvent {
                sample_index: current_index,
                trigger_level_db: level_db,
                projected_peak_db: (level_db + crest_db * 0.35).min(MAX_CEILING_DB),
                confidence_ratio: (crest_db / 18.0).clamp(0.15, 1.0),
                lead_samples: self.lead_samples,
            });
        }
        None
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuckingEnvelopeSpec {
    pub threshold_db: f64,
    pub ratio: f64,
    pub knee_db: f64,
    pub range_max_reduction_db: f64,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub curve_shape: DuckingCurveShape,
    pub makeup_gain_db: f64,
    pub dry_wet_mix: f64,
    pub stereo_link_ratio: f64,
    pub auto_release_enabled: bool,
}

impl Default for DuckingEnvelopeSpec {
    fn default() -> Self {
        Self {
            threshold_db: -20.0,
            ratio: 4.0,
            knee_db: 4.0,
            range_max_reduction_db: 12.0,
            attack_ms: 2.0,
            hold_ms: 10.0,
            release_ms: 120.0,
            curve_shape: DuckingCurveShape::ExponentialSmooth,
            makeup_gain_db: 0.0,
            dry_wet_mix: 1.0,
            stereo_link_ratio: 1.0,
            auto_release_enabled: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeCoefficients {
    pub attack_coeff: f64,
    pub release_coeff: f64,
    pub fast_release_coeff: f64,
    pub slow_release_coeff: f64,
    pub hold_samples: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DuckingFrameTelemetry {
    pub key_level_db: f64,
    pub target_reduction_db: f64,
    pub applied_reduction_db: f64,
    pub applied_gain_linear: f64,
    pub is_holding: bool,
    pub is_ducking: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DuckingEnvelopeFollower {
    spec: DuckingEnvelopeSpec,
    topology: DetectionTopology,
    coeffs: EnvelopeCoefficients,
    rms_state: f64,
    rms_coeff: f64,
    prev_key_sample: f64,
    smoothed_reduction_db: f64,
    hold_counter: usize,
    program_density: f64,
}

impl DuckingEnvelopeFollower {
    pub fn new(
        spec: DuckingEnvelopeSpec,
        topology: DetectionTopology,
        sample_rate_hz: u32,
    ) -> Result<Self, SidechainRoutingError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_envelope_spec(&spec)?;
        let coeffs = compute_envelope_coefficients(&spec, sample_rate_hz)?;
        Ok(Self {
            spec,
            topology,
            coeffs,
            rms_state: 0.0,
            rms_coeff: ms_to_coeff(8.0, sample_rate_hz),
            prev_key_sample: 0.0,
            smoothed_reduction_db: 0.0,
            hold_counter: 0,
            program_density: 0.0,
        })
    }

    pub fn reset(&mut self) {
        self.rms_state = 0.0;
        self.prev_key_sample = 0.0;
        self.smoothed_reduction_db = 0.0;
        self.hold_counter = 0;
        self.program_density = 0.0;
    }

    pub fn current_reduction_db(&self) -> f64 {
        self.smoothed_reduction_db
    }

    pub fn process_frame(&mut self, key_sample: f64) -> DuckingFrameTelemetry {
        let clean = sanitize_sample(key_sample);
        let abs_val = clean.abs();
        let sq = clean * clean;
        self.rms_state = sq + self.rms_coeff * (self.rms_state - sq);
        let rms_val = self.rms_state.max(0.0).sqrt();
        let interp_peak = abs_val.max((abs_val + self.prev_key_sample.abs()) * 0.55);
        self.prev_key_sample = clean;

        let detector_amp = match self.topology {
            DetectionTopology::Peak => abs_val,
            DetectionTopology::Rms => rms_val,
            DetectionTopology::TruePeakApprox => interp_peak,
            DetectionTopology::HybridTransientRms => abs_val * 0.6 + rms_val * 0.4,
        };
        let key_level_db = linear_to_db(detector_amp.max(1e-9));
        let target_reduction_db = compute_static_reduction_db(key_level_db, &self.spec);

        let is_holding;
        if target_reduction_db > self.smoothed_reduction_db {
            self.smoothed_reduction_db = target_reduction_db
                + self.coeffs.attack_coeff * (self.smoothed_reduction_db - target_reduction_db);
            self.hold_counter = self.coeffs.hold_samples;
            is_holding = false;
        } else if self.hold_counter > 0 {
            self.hold_counter -= 1;
            is_holding = true;
        } else {
            let density_target = (target_reduction_db / 24.0).clamp(0.0, 1.0);
            self.program_density = density_target + 0.995 * (self.program_density - density_target);
            let rel_coeff = if self.spec.auto_release_enabled {
                self.coeffs.fast_release_coeff
                    + self.program_density
                        * (self.coeffs.slow_release_coeff - self.coeffs.fast_release_coeff)
            } else {
                self.coeffs.release_coeff
            };
            self.smoothed_reduction_db = target_reduction_db
                + rel_coeff * (self.smoothed_reduction_db - target_reduction_db);
            is_holding = false;
        }

        let shaped_reduction = apply_curve_shape(
            self.smoothed_reduction_db,
            self.spec.range_max_reduction_db,
            self.spec.curve_shape,
        );
        let wet_gain = db_to_linear(-shaped_reduction + self.spec.makeup_gain_db);
        let applied_gain_linear = (1.0 - self.spec.dry_wet_mix) + self.spec.dry_wet_mix * wet_gain;
        DuckingFrameTelemetry {
            key_level_db,
            target_reduction_db,
            applied_reduction_db: shaped_reduction,
            applied_gain_linear,
            is_holding,
            is_ducking: shaped_reduction > 0.05,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRouteSpec {
    pub id: SidechainRouteId,
    pub name: String,
    pub source_id: KeyInputSourceId,
    pub target_id: DuckingTargetId,
    pub filter_chain: SidechainFilterChainSpec,
    pub lookahead: LookaheadSpec,
    pub envelope: DuckingEnvelopeSpec,
    pub detection: DetectionTopology,
    pub trigger_mode: TriggerMode,
    pub audition: AuditionMonitorMode,
    pub status: RouteStatus,
    pub priority: u16,
    pub weight: f64,
    pub fallback_action: PriorityFallbackAction,
    pub enabled: bool,
    pub group_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteDiagnostic {
    pub route_id: Option<SidechainRouteId>,
    pub severity: DiagnosticSeverity,
    pub code: &'static str,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphHealthReport {
    pub source_count: usize,
    pub target_count: usize,
    pub route_count: usize,
    pub active_route_count: usize,
    pub cycle_count: usize,
    pub max_pdc_samples: usize,
    pub warning_count: usize,
    pub error_count: usize,
    pub is_healthy: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRoutingGraph {
    pub sample_rate_hz: u32,
    pub conflict_policy: ConflictResolutionPolicy,
    sources: BTreeMap<KeyInputSourceId, KeyInputSourceSpec>,
    targets: BTreeMap<DuckingTargetId, DuckingTargetSpec>,
    routes: BTreeMap<SidechainRouteId, SidechainRouteSpec>,
}

impl SidechainRoutingGraph {
    pub fn new(
        sample_rate_hz: u32,
        conflict_policy: ConflictResolutionPolicy,
    ) -> Result<Self, SidechainRoutingError> {
        validate_sample_rate(sample_rate_hz)?;
        Ok(Self {
            sample_rate_hz,
            conflict_policy,
            sources: BTreeMap::new(),
            targets: BTreeMap::new(),
            routes: BTreeMap::new(),
        })
    }

    pub fn sources(&self) -> &BTreeMap<KeyInputSourceId, KeyInputSourceSpec> {
        &self.sources
    }
    pub fn targets(&self) -> &BTreeMap<DuckingTargetId, DuckingTargetSpec> {
        &self.targets
    }
    pub fn routes(&self) -> &BTreeMap<SidechainRouteId, SidechainRouteSpec> {
        &self.routes
    }

    pub fn register_source(
        &mut self,
        source: KeyInputSourceSpec,
    ) -> Result<(), SidechainRoutingError> {
        validate_key_source(&source)?;
        if source.sample_rate_hz != self.sample_rate_hz {
            return Err(SidechainRoutingError::SampleRateMismatch {
                source_hz: source.sample_rate_hz,
                target_hz: self.sample_rate_hz,
            });
        }
        if self.sources.contains_key(&source.id) {
            return Err(SidechainRoutingError::DuplicateSource(source.id.0));
        }
        self.sources.insert(source.id, source);
        Ok(())
    }

    pub fn remove_source(
        &mut self,
        source_id: KeyInputSourceId,
    ) -> Result<KeyInputSourceSpec, SidechainRoutingError> {
        let removed = self
            .sources
            .remove(&source_id)
            .ok_or(SidechainRoutingError::MissingSource(source_id.0))?;
        for route in self.routes.values_mut() {
            if route.source_id == source_id {
                route.status = RouteStatus::DisabledByMissingSource;
                route.enabled = false;
            }
        }
        Ok(removed)
    }

    pub fn register_target(
        &mut self,
        target: DuckingTargetSpec,
    ) -> Result<(), SidechainRoutingError> {
        validate_target_spec(&target)?;
        if target.sample_rate_hz != self.sample_rate_hz {
            return Err(SidechainRoutingError::SampleRateMismatch {
                source_hz: self.sample_rate_hz,
                target_hz: target.sample_rate_hz,
            });
        }
        if self.targets.contains_key(&target.id) {
            return Err(SidechainRoutingError::DuplicateTarget(target.id.0));
        }
        self.targets.insert(target.id, target);
        Ok(())
    }

    pub fn remove_target(
        &mut self,
        target_id: DuckingTargetId,
    ) -> Result<DuckingTargetSpec, SidechainRoutingError> {
        let removed = self
            .targets
            .remove(&target_id)
            .ok_or(SidechainRoutingError::MissingTarget(target_id.0))?;
        self.routes.retain(|_, r| r.target_id != target_id);
        Ok(removed)
    }

    pub fn add_route(&mut self, route: SidechainRouteSpec) -> Result<(), SidechainRoutingError> {
        validate_route_spec(&route, self.sample_rate_hz)?;
        if self.routes.contains_key(&route.id) {
            return Err(SidechainRoutingError::DuplicateRoute(route.id.0));
        }
        if !self.sources.contains_key(&route.source_id) {
            return Err(SidechainRoutingError::MissingSource(route.source_id.0));
        }
        if !self.targets.contains_key(&route.target_id) {
            return Err(SidechainRoutingError::MissingTarget(route.target_id.0));
        }
        if route.source_id.0 == route.target_id.0 {
            return Err(SidechainRoutingError::SelfRoutingForbidden(
                route.target_id.0,
            ));
        }
        if let Some(existing) = self
            .routes
            .values()
            .find(|r| r.target_id == route.target_id && r.enabled)
            .cloned()
        {
            match self.conflict_policy {
                ConflictResolutionPolicy::RejectDuplicate => {
                    return Err(SidechainRoutingError::ConflictRejected {
                        existing_route_id: existing.id.0,
                        incoming_route_id: route.id.0,
                        target_id: route.target_id.0,
                    });
                }
                ConflictResolutionPolicy::FirstRegisteredWins => {
                    let mut muted = route;
                    muted.enabled = false;
                    muted.status = RouteStatus::Muted;
                    self.routes.insert(muted.id, muted);
                    return Ok(());
                }
                ConflictResolutionPolicy::HighestPriorityWins => {
                    if route.priority > existing.priority {
                        if let Some(old) = self.routes.get_mut(&existing.id) {
                            old.enabled = false;
                            old.status = RouteStatus::Muted;
                        }
                    } else {
                        let mut muted = route;
                        muted.enabled = false;
                        muted.status = RouteStatus::Muted;
                        self.routes.insert(muted.id, muted);
                        return Ok(());
                    }
                }
                ConflictResolutionPolicy::AllowParallelSum => {}
            }
        }
        let route_id = route.id;
        self.routes.insert(route_id, route);
        if let Some(cycle) = self.detect_feedback_cycles().into_iter().next() {
            self.routes.remove(&route_id);
            return Err(SidechainRoutingError::FeedbackCycleDetected(cycle));
        }
        Ok(())
    }

    pub fn remove_route(
        &mut self,
        route_id: SidechainRouteId,
    ) -> Result<SidechainRouteSpec, SidechainRoutingError> {
        self.routes
            .remove(&route_id)
            .ok_or(SidechainRoutingError::MissingRoute(route_id.0))
    }

    pub fn set_route_status(
        &mut self,
        route_id: SidechainRouteId,
        status: RouteStatus,
    ) -> Result<(), SidechainRoutingError> {
        let route = self
            .routes
            .get_mut(&route_id)
            .ok_or(SidechainRoutingError::MissingRoute(route_id.0))?;
        route.status = status;
        route.enabled = matches!(status, RouteStatus::Active | RouteStatus::SoloAudition);
        Ok(())
    }

    pub fn set_solo_audition(
        &mut self,
        route_id: Option<SidechainRouteId>,
        mode: AuditionMonitorMode,
    ) -> Result<(), SidechainRoutingError> {
        if let Some(target_id) = route_id
            && !self.routes.contains_key(&target_id)
        {
            return Err(SidechainRoutingError::MissingRoute(target_id.0));
        }
        for (id, route) in &mut self.routes {
            if Some(*id) == route_id {
                route.status = RouteStatus::SoloAudition;
                route.audition = mode;
            } else if route.status == RouteStatus::SoloAudition {
                route.status = if route.enabled {
                    RouteStatus::Active
                } else {
                    RouteStatus::Muted
                };
                route.audition = AuditionMonitorMode::Off;
            }
        }
        Ok(())
    }

    pub fn active_audition_route(&self) -> Option<&SidechainRouteSpec> {
        self.routes.values().find(|r| {
            r.status == RouteStatus::SoloAudition && r.audition != AuditionMonitorMode::Off
        })
    }

    pub fn resolve_effective_source(
        &self,
        route_id: SidechainRouteId,
    ) -> Result<KeyInputSourceId, SidechainRoutingError> {
        let route = self
            .routes
            .get(&route_id)
            .ok_or(SidechainRoutingError::MissingRoute(route_id.0))?;
        let source = self
            .sources
            .get(&route.source_id)
            .ok_or(SidechainRoutingError::MissingSource(route.source_id.0))?;
        if source.available {
            return Ok(source.id);
        }
        if route.fallback_action == PriorityFallbackAction::SwitchToBackupSource
            && let Some(backup_id) = source.backup_source_id
            && let Some(backup) = self.sources.get(&backup_id)
            && backup.available
        {
            return Ok(backup.id);
        }
        Err(SidechainRoutingError::SourceUnavailable(source.id.0))
    }

    pub fn detect_feedback_cycles(&self) -> Vec<Vec<u64>> {
        let mut adjacency: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
        let mut nodes: BTreeSet<u64> = BTreeSet::new();
        for route in self.routes.values().filter(|r| r.enabled) {
            nodes.insert(route.source_id.0);
            nodes.insert(route.target_id.0);
            adjacency
                .entry(route.source_id.0)
                .or_default()
                .insert(route.target_id.0);
        }
        let mut color: BTreeMap<u64, u8> = BTreeMap::new();
        let mut path: Vec<u64> = Vec::new();
        let mut cycles: Vec<Vec<u64>> = Vec::new();
        for start in nodes {
            if color.get(&start).copied().unwrap_or(0) != 0 {
                continue;
            }
            color.insert(start, 1);
            path.push(start);
            let mut stack = vec![(
                start,
                adjacency
                    .get(&start)
                    .map(|s| s.iter().copied().collect::<Vec<_>>())
                    .unwrap_or_default(),
                0usize,
            )];
            while let Some((node, neigh, idx)) = stack.last_mut() {
                if *idx < neigh.len() {
                    let next = neigh[*idx];
                    *idx += 1;
                    let state = color.get(&next).copied().unwrap_or(0);
                    if state == 0 {
                        color.insert(next, 1);
                        path.push(next);
                        let nn = adjacency
                            .get(&next)
                            .map(|s| s.iter().copied().collect::<Vec<_>>())
                            .unwrap_or_default();
                        stack.push((next, nn, 0));
                    } else if state == 1
                        && let Some(pos) = path.iter().position(|&v| v == next)
                    {
                        let mut cycle = path[pos..].to_vec();
                        cycle.push(next);
                        cycles.push(cycle);
                    }
                } else {
                    color.insert(*node, 2);
                    path.pop();
                    stack.pop();
                }
            }
        }
        cycles
    }

    pub fn topological_evaluation_order(&self) -> Result<Vec<u64>, SidechainRoutingError> {
        if let Some(cycle) = self.detect_feedback_cycles().into_iter().next() {
            return Err(SidechainRoutingError::FeedbackCycleDetected(cycle));
        }
        let mut adjacency: BTreeMap<u64, BTreeSet<u64>> = BTreeMap::new();
        let mut indegree: BTreeMap<u64, usize> = BTreeMap::new();
        for route in self.routes.values().filter(|r| r.enabled) {
            indegree.entry(route.source_id.0).or_insert(0);
            indegree.entry(route.target_id.0).or_insert(0);
            if adjacency
                .entry(route.source_id.0)
                .or_default()
                .insert(route.target_id.0)
            {
                *indegree.entry(route.target_id.0).or_insert(0) += 1;
            }
        }
        let mut ready: BTreeSet<u64> = indegree
            .iter()
            .filter_map(|(&n, &d)| if d == 0 { Some(n) } else { None })
            .collect();
        let mut ordered = Vec::with_capacity(indegree.len());
        while let Some(node) = ready.pop_first() {
            ordered.push(node);
            if let Some(neighbors) = adjacency.get(&node) {
                for &next in neighbors {
                    if let Some(deg) = indegree.get_mut(&next) {
                        *deg -= 1;
                        if *deg == 0 {
                            ready.insert(next);
                        }
                    }
                }
            }
        }
        Ok(ordered)
    }

    pub fn compute_total_pdc_per_target(&self) -> BTreeMap<DuckingTargetId, usize> {
        let mut pdc_map: BTreeMap<DuckingTargetId, usize> = BTreeMap::new();
        for route in self.routes.values().filter(|r| r.enabled) {
            let pdc = compute_lookahead_metrics(&route.lookahead, self.sample_rate_hz)
                .reported_pdc_samples;
            let entry = pdc_map.entry(route.target_id).or_insert(0);
            if pdc > *entry {
                *entry = pdc;
            }
        }
        pdc_map
    }

    pub fn diagnose_graph(&self) -> Vec<RouteDiagnostic> {
        let mut diagnostics = Vec::new();
        for cycle in self.detect_feedback_cycles() {
            diagnostics.push(RouteDiagnostic {
                route_id: None,
                severity: DiagnosticSeverity::Error,
                code: "CYCLE_DETECTED",
                message_zh: format!("检测到侧链反馈环路：{cycle:?}"),
            });
        }
        for (target_id, pdc) in self.compute_total_pdc_per_target() {
            if let Some(target) = self.targets.get(&target_id)
                && pdc > target.max_allowed_latency_samples
            {
                diagnostics.push(RouteDiagnostic {
                    route_id: None,
                    severity: DiagnosticSeverity::Warning,
                    code: "TARGET_PDC_EXCEEDED",
                    message_zh: format!(
                        "目标 {} 的前瞻延迟 {pdc} 采样超出上限 {} 采样",
                        target.label, target.max_allowed_latency_samples
                    ),
                });
            }
        }
        for route in self.routes.values().filter(|r| r.enabled) {
            if let Some(src) = self.sources.get(&route.source_id) {
                if !src.available {
                    let has_backup = route.fallback_action
                        == PriorityFallbackAction::SwitchToBackupSource
                        && src
                            .backup_source_id
                            .and_then(|id| self.sources.get(&id))
                            .is_some_and(|b| b.available);
                    diagnostics.push(RouteDiagnostic {
                        route_id: Some(route.id),
                        severity: if has_backup {
                            DiagnosticSeverity::Warning
                        } else {
                            DiagnosticSeverity::Error
                        },
                        code: if has_backup {
                            "USING_BACKUP_SOURCE"
                        } else {
                            "SOURCE_UNAVAILABLE"
                        },
                        message_zh: if has_backup {
                            format!("路由 {} 主键控源不可用，已切换至备份源", route.name)
                        } else {
                            format!("路由 {} 键控源不可用且无可用备份源", route.name)
                        },
                    });
                }
            } else {
                diagnostics.push(RouteDiagnostic {
                    route_id: Some(route.id),
                    severity: DiagnosticSeverity::Error,
                    code: "MISSING_SOURCE_REF",
                    message_zh: format!(
                        "路由 {} 引用了不存在的键控源 {}",
                        route.name, route.source_id.0
                    ),
                });
            }
            let metrics = compute_lookahead_metrics(&route.lookahead, self.sample_rate_hz);
            if metrics.exceeds_budget {
                diagnostics.push(RouteDiagnostic {
                    route_id: Some(route.id),
                    severity: DiagnosticSeverity::Warning,
                    code: "LOOKAHEAD_CLAMPED",
                    message_zh: format!(
                        "路由 {} 的前瞻窗口超出预算，已裁减 {} 个采样点",
                        route.name, metrics.dropped_for_budget_samples
                    ),
                });
            }
        }
        diagnostics
    }

    pub fn summarize_health(&self) -> GraphHealthReport {
        let diagnostics = self.diagnose_graph();
        let cycle_count = diagnostics
            .iter()
            .filter(|d| d.code == "CYCLE_DETECTED")
            .count();
        let warning_count = diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Warning)
            .count();
        let error_count = diagnostics
            .iter()
            .filter(|d| d.severity == DiagnosticSeverity::Error)
            .count();
        let max_pdc_samples = self
            .compute_total_pdc_per_target()
            .values()
            .copied()
            .max()
            .unwrap_or(0);
        let active_route_count = self
            .routes
            .values()
            .filter(|r| {
                r.enabled && matches!(r.status, RouteStatus::Active | RouteStatus::SoloAudition)
            })
            .count();
        GraphHealthReport {
            source_count: self.sources.len(),
            target_count: self.targets.len(),
            route_count: self.routes.len(),
            active_route_count,
            cycle_count,
            max_pdc_samples,
            warning_count,
            error_count,
            is_healthy: error_count == 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimulationBlockInput<'a> {
    pub key_left: &'a [f64],
    pub key_right: &'a [f64],
    pub program_left: &'a [f64],
    pub program_right: &'a [f64],
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimulationBlockOutput {
    pub out_left: Vec<f64>,
    pub out_right: Vec<f64>,
    pub audition_left: Vec<f64>,
    pub audition_right: Vec<f64>,
    pub gain_reduction_db: Vec<f64>,
    pub trigger_flags: Vec<bool>,
    pub peak_reduction_db: f64,
    pub average_reduction_db: f64,
    pub triggered_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRouteRuntime {
    pub route: SidechainRouteSpec,
    pub source_tap_mode: ChannelTapMode,
    pub source_trim_db: f64,
    pub source_polarity_invert: bool,
    pub sample_rate_hz: u32,
    pub filter_bank: SidechainFilterBank,
    pub delay_left: LookaheadDelayLine,
    pub delay_right: LookaheadDelayLine,
    pub pre_trigger: TransientPreTriggerDetector,
    pub envelope: DuckingEnvelopeFollower,
    pub lookahead_metrics: LookaheadMetrics,
    pub pre_trigger_events: VecDeque<PreTriggerEvent>,
}

impl SidechainRouteRuntime {
    pub fn build(
        route: SidechainRouteSpec,
        source: &KeyInputSourceSpec,
        sample_rate_hz: u32,
    ) -> Result<Self, SidechainRoutingError> {
        validate_route_spec(&route, sample_rate_hz)?;
        validate_key_source(source)?;
        let filter_bank = SidechainFilterBank::compile(&route.filter_chain, sample_rate_hz)?;
        let lookahead_metrics = compute_lookahead_metrics(&route.lookahead, sample_rate_hz);
        let pre_trigger = TransientPreTriggerDetector::new(
            sample_rate_hz,
            route.envelope.threshold_db,
            route.lookahead.hysteresis_db,
            lookahead_metrics.pre_open_samples,
            route.lookahead.hold_ms,
        )?;
        let envelope =
            DuckingEnvelopeFollower::new(route.envelope, route.detection, sample_rate_hz)?;
        Ok(Self {
            route,
            source_tap_mode: source.tap_mode,
            source_trim_db: source.input_trim_db,
            source_polarity_invert: source.polarity_invert,
            sample_rate_hz,
            filter_bank,
            delay_left: LookaheadDelayLine::new(lookahead_metrics.reported_pdc_samples),
            delay_right: LookaheadDelayLine::new(lookahead_metrics.reported_pdc_samples),
            pre_trigger,
            envelope,
            lookahead_metrics,
            pre_trigger_events: VecDeque::new(),
        })
    }

    pub fn reset(&mut self) {
        self.filter_bank.reset();
        self.delay_left.reset();
        self.delay_right.reset();
        self.pre_trigger.reset();
        self.envelope.reset();
        self.pre_trigger_events.clear();
    }

    pub fn process_block(
        &mut self,
        input: &SimulationBlockInput<'_>,
    ) -> Result<SimulationBlockOutput, SidechainRoutingError> {
        let len = input.key_left.len();
        if len == 0
            || input.key_right.len() != len
            || input.program_left.len() != len
            || input.program_right.len() != len
        {
            return Err(SidechainRoutingError::InvalidBlockLength);
        }
        let mut out_left = Vec::with_capacity(len);
        let mut out_right = Vec::with_capacity(len);
        let mut audition_left = Vec::with_capacity(len);
        let mut audition_right = Vec::with_capacity(len);
        let mut gain_reduction_db = Vec::with_capacity(len);
        let mut trigger_flags = Vec::with_capacity(len);
        let mut peak_reduction_db = 0.0_f64;
        let mut sum_reduction_db = 0.0_f64;
        let mut triggered_count = 0usize;

        for i in 0..len {
            let raw_key = extract_key_sample(
                input.key_left[i],
                input.key_right[i],
                self.source_tap_mode,
                self.source_trim_db,
                self.source_polarity_invert,
            );
            let filtered_key = self.filter_bank.process_sample(raw_key);
            let delayed_l = self.delay_left.push_and_pop(input.program_left[i]);
            let delayed_r = self.delay_right.push_and_pop(input.program_right[i]);
            let pre_evt = self.pre_trigger.process_sample(filtered_key);
            let triggered = pre_evt.is_some();
            if let Some(evt) = pre_evt {
                if self.pre_trigger_events.len() >= 128 {
                    self.pre_trigger_events.pop_front();
                }
                self.pre_trigger_events.push_back(evt);
                triggered_count += 1;
            }
            let telemetry = self.envelope.process_frame(filtered_key);
            let active = self.route.enabled && self.route.status != RouteStatus::Bypassed;
            let gain = if active {
                telemetry.applied_gain_linear
            } else {
                1.0
            };
            let gr = if active {
                telemetry.applied_reduction_db
            } else {
                0.0
            };
            let y_l = delayed_l * gain;
            let y_r = delayed_r * gain;
            let (aud_l, aud_r) = match self.route.audition {
                AuditionMonitorMode::Off => (0.0, 0.0),
                AuditionMonitorMode::KeyRaw => (raw_key, raw_key),
                AuditionMonitorMode::KeyFiltered => (filtered_key, filtered_key),
                AuditionMonitorMode::GainReductionDelta => (delayed_l - y_l, delayed_r - y_r),
            };
            out_left.push(y_l);
            out_right.push(y_r);
            audition_left.push(aud_l);
            audition_right.push(aud_r);
            gain_reduction_db.push(gr);
            trigger_flags.push(triggered);
            peak_reduction_db = peak_reduction_db.max(gr);
            sum_reduction_db += gr;
        }
        Ok(SimulationBlockOutput {
            out_left,
            out_right,
            audition_left,
            audition_right,
            gain_reduction_db,
            trigger_flags,
            peak_reduction_db,
            average_reduction_db: sum_reduction_db / (len as f64),
            triggered_count,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RouteDiffEntry {
    pub field_name: &'static str,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraphSnapshot {
    pub schema_version: u32,
    pub sample_rate_hz: u32,
    pub source_ids: Vec<KeyInputSourceId>,
    pub target_ids: Vec<DuckingTargetId>,
    pub route_ids: Vec<SidechainRouteId>,
    pub payload_kv: String,
    pub checksum_fnv1a64: u64,
}

pub fn sanitize_sample(x: f64) -> f64 {
    if x.is_finite() && x.abs() >= EPSILON {
        x
    } else {
        0.0
    }
}

pub fn db_to_linear(db: f64) -> f64 {
    if db.is_finite() {
        10.0_f64.powf(db / 20.0)
    } else {
        0.0
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    20.0 * sanitize_sample(linear).abs().max(1e-9).log10()
}

pub fn ms_to_samples(ms: f64, sample_rate_hz: u32) -> usize {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        0
    } else {
        ((ms / 1000.0) * f64::from(sample_rate_hz)).round() as usize
    }
}

pub fn ms_to_coeff(ms: f64, sample_rate_hz: u32) -> f64 {
    if !ms.is_finite() || ms <= 0.0 || sample_rate_hz == 0 {
        0.0
    } else {
        (-1.0 / ((ms / 1000.0) * f64::from(sample_rate_hz)).max(1e-6)).exp()
    }
}

pub fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), SidechainRoutingError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SidechainRoutingError::InvalidSampleRate(sample_rate_hz));
    }
    Ok(())
}

pub fn validate_key_source(source: &KeyInputSourceSpec) -> Result<(), SidechainRoutingError> {
    if source.id.0 == 0 {
        return Err(SidechainRoutingError::InvalidIdentifier("source_id"));
    }
    if source.label.trim().is_empty() {
        return Err(SidechainRoutingError::EmptyLabel("source_label"));
    }
    validate_sample_rate(source.sample_rate_hz)?;
    if !(1..=8).contains(&source.channel_count) {
        return Err(SidechainRoutingError::InvalidChannelCount(
            source.channel_count,
        ));
    }
    if !source.input_trim_db.is_finite()
        || !(MIN_INPUT_TRIM_DB..=MAX_INPUT_TRIM_DB).contains(&source.input_trim_db)
    {
        return Err(SidechainRoutingError::InvalidTrimDb);
    }
    Ok(())
}

pub fn validate_target_spec(target: &DuckingTargetSpec) -> Result<(), SidechainRoutingError> {
    if target.id.0 == 0 {
        return Err(SidechainRoutingError::InvalidIdentifier("target_id"));
    }
    if target.label.trim().is_empty() {
        return Err(SidechainRoutingError::EmptyLabel("target_label"));
    }
    validate_sample_rate(target.sample_rate_hz)?;
    if !(1..=8).contains(&target.channel_count) {
        return Err(SidechainRoutingError::InvalidChannelCount(
            target.channel_count,
        ));
    }
    Ok(())
}

pub fn validate_filter_band(
    band: &SidechainFilterBandSpec,
    sample_rate_hz: u32,
) -> Result<(), SidechainRoutingError> {
    if band.id.0 == 0 {
        return Err(SidechainRoutingError::InvalidIdentifier("filter_band_id"));
    }
    validate_sample_rate(sample_rate_hz)?;
    let max_freq = f64::from(sample_rate_hz) * 0.49;
    if !band.freq_hz.is_finite() || band.freq_hz < MIN_FILTER_FREQ_HZ || band.freq_hz > max_freq {
        return Err(SidechainRoutingError::InvalidFilterFrequency);
    }
    if !band.q_factor.is_finite() || !(MIN_FILTER_Q..=MAX_FILTER_Q).contains(&band.q_factor) {
        return Err(SidechainRoutingError::InvalidFilterQ);
    }
    if !band.gain_db.is_finite()
        || !(MIN_FILTER_GAIN_DB..=MAX_FILTER_GAIN_DB).contains(&band.gain_db)
    {
        return Err(SidechainRoutingError::InvalidFilterGainDb);
    }
    Ok(())
}

pub fn validate_filter_chain(
    chain: &SidechainFilterChainSpec,
    sample_rate_hz: u32,
) -> Result<(), SidechainRoutingError> {
    validate_sample_rate(sample_rate_hz)?;
    if chain.bands.len() > MAX_FILTER_BANDS {
        return Err(SidechainRoutingError::TooManyFilterBands(chain.bands.len()));
    }
    let max_freq = f64::from(sample_rate_hz) * 0.49;
    if !chain.crossover_low_hz.is_finite()
        || !chain.crossover_high_hz.is_finite()
        || chain.crossover_low_hz < MIN_FILTER_FREQ_HZ
        || chain.crossover_high_hz > max_freq
        || chain.crossover_low_hz >= chain.crossover_high_hz
    {
        return Err(SidechainRoutingError::InvalidCrossoverOrder);
    }
    for band in &chain.bands {
        validate_filter_band(band, sample_rate_hz)?;
    }
    Ok(())
}

pub fn validate_lookahead_spec(spec: &LookaheadSpec) -> Result<(), SidechainRoutingError> {
    if !spec.lookahead_ms.is_finite()
        || !(0.0..=MAX_LOOKAHEAD_MS).contains(&spec.lookahead_ms)
        || !spec.max_pdc_budget_ms.is_finite()
        || !(0.0..=MAX_PDC_BUDGET_MS).contains(&spec.max_pdc_budget_ms)
        || !spec.pre_open_ms.is_finite()
        || spec.pre_open_ms < 0.0
        || spec.pre_open_ms > spec.lookahead_ms
        || !spec.hold_ms.is_finite()
        || !(0.0..=MAX_HOLD_MS).contains(&spec.hold_ms)
        || !spec.hysteresis_db.is_finite()
        || !(0.0..=24.0).contains(&spec.hysteresis_db)
    {
        return Err(SidechainRoutingError::InvalidLookaheadWindow);
    }
    if spec.compensation_mode == LookaheadCompensationMode::PdcFullDelay
        && spec.lookahead_ms > spec.max_pdc_budget_ms
    {
        return Err(SidechainRoutingError::LookaheadExceedsBudget {
            requested_ms: format!("{:.2}", spec.lookahead_ms),
            budget_ms: format!("{:.2}", spec.max_pdc_budget_ms),
        });
    }
    Ok(())
}

pub fn validate_envelope_spec(spec: &DuckingEnvelopeSpec) -> Result<(), SidechainRoutingError> {
    if !spec.threshold_db.is_finite()
        || !(MIN_FLOOR_DB..=MAX_CEILING_DB).contains(&spec.threshold_db)
    {
        return Err(SidechainRoutingError::InvalidThresholdDb);
    }
    if !spec.ratio.is_finite() || !(MIN_RATIO..=MAX_RATIO).contains(&spec.ratio) {
        return Err(SidechainRoutingError::InvalidRatio);
    }
    if !spec.knee_db.is_finite() || !(0.0..=MAX_KNEE_DB).contains(&spec.knee_db) {
        return Err(SidechainRoutingError::InvalidKneeDb);
    }
    if !spec.range_max_reduction_db.is_finite()
        || !(0.0..=MAX_RANGE_REDUCTION_DB).contains(&spec.range_max_reduction_db)
    {
        return Err(SidechainRoutingError::InvalidRangeReductionDb);
    }
    if !spec.attack_ms.is_finite() || !(MIN_TIME_MS..=MAX_ATTACK_MS).contains(&spec.attack_ms) {
        return Err(SidechainRoutingError::InvalidEnvelopeTime("attack_ms"));
    }
    if !spec.hold_ms.is_finite() || !(0.0..=MAX_HOLD_MS).contains(&spec.hold_ms) {
        return Err(SidechainRoutingError::InvalidEnvelopeTime("hold_ms"));
    }
    if !spec.release_ms.is_finite() || !(MIN_TIME_MS..=MAX_RELEASE_MS).contains(&spec.release_ms) {
        return Err(SidechainRoutingError::InvalidEnvelopeTime("release_ms"));
    }
    if !spec.dry_wet_mix.is_finite() || !(0.0..=1.0).contains(&spec.dry_wet_mix) {
        return Err(SidechainRoutingError::InvalidDryWetMix);
    }
    if !spec.stereo_link_ratio.is_finite() || !(0.0..=1.0).contains(&spec.stereo_link_ratio) {
        return Err(SidechainRoutingError::InvalidStereoLinkRatio);
    }
    Ok(())
}

pub fn validate_route_spec(
    route: &SidechainRouteSpec,
    sample_rate_hz: u32,
) -> Result<(), SidechainRoutingError> {
    if route.id.0 == 0 {
        return Err(SidechainRoutingError::InvalidIdentifier("route_id"));
    }
    if route.name.trim().is_empty() {
        return Err(SidechainRoutingError::EmptyLabel("route_name"));
    }
    validate_filter_chain(&route.filter_chain, sample_rate_hz)?;
    validate_lookahead_spec(&route.lookahead)?;
    validate_envelope_spec(&route.envelope)?;
    if !route.weight.is_finite() || route.weight < 0.0 || route.weight > 10.0 {
        return Err(SidechainRoutingError::InvalidRouteWeight);
    }
    Ok(())
}

pub fn extract_key_sample(
    left: f64,
    right: f64,
    tap_mode: ChannelTapMode,
    input_trim_db: f64,
    polarity_invert: bool,
) -> f64 {
    let l = sanitize_sample(left);
    let r = sanitize_sample(right);
    let raw = match tap_mode {
        ChannelTapMode::StereoSum | ChannelTapMode::MidOnly => 0.5 * (l + r),
        ChannelTapMode::StereoLinkedMax => {
            if l.abs() >= r.abs() {
                l
            } else {
                r
            }
        }
        ChannelTapMode::StereoLinkedRms => (0.5 * (l * l + r * r)).max(0.0).sqrt(),
        ChannelTapMode::LeftOnly => l,
        ChannelTapMode::RightOnly => r,
        ChannelTapMode::SideOnly => 0.5 * (l - r),
    };
    let polarity = if polarity_invert { -1.0 } else { 1.0 };
    sanitize_sample(raw * db_to_linear(input_trim_db) * polarity)
}

pub fn compute_biquad_coefficients(
    band: &SidechainFilterBandSpec,
    sample_rate_hz: u32,
) -> Result<BiquadCoefficients, SidechainRoutingError> {
    validate_filter_band(band, sample_rate_hz)?;
    let w0 = 2.0 * PI * band.freq_hz / f64::from(sample_rate_hz);
    let (sin_w0, cos_w0) = w0.sin_cos();
    let alpha = sin_w0 / (2.0 * band.q_factor);
    let amp = 10.0_f64.powf(band.gain_db / 40.0);
    let k = 2.0 * amp.sqrt() * alpha;
    let (b0, b1, b2, a0, a1, a2) = match band.shape {
        FilterShape::HighPass => (
            (1.0 + cos_w0) * 0.5,
            -(1.0 + cos_w0),
            (1.0 + cos_w0) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
        FilterShape::LowPass => (
            (1.0 - cos_w0) * 0.5,
            1.0 - cos_w0,
            (1.0 - cos_w0) * 0.5,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
        FilterShape::BandPass => (alpha, 0.0, -alpha, 1.0 + alpha, -2.0 * cos_w0, 1.0 - alpha),
        FilterShape::Notch => (
            1.0,
            -2.0 * cos_w0,
            1.0,
            1.0 + alpha,
            -2.0 * cos_w0,
            1.0 - alpha,
        ),
        FilterShape::Bell => (
            1.0 + alpha * amp,
            -2.0 * cos_w0,
            1.0 - alpha * amp,
            1.0 + alpha / amp,
            -2.0 * cos_w0,
            1.0 - alpha / amp,
        ),
        FilterShape::LowShelf => (
            amp * ((amp + 1.0) - (amp - 1.0) * cos_w0 + k),
            2.0 * amp * ((amp - 1.0) - (amp + 1.0) * cos_w0),
            amp * ((amp + 1.0) - (amp - 1.0) * cos_w0 - k),
            (amp + 1.0) + (amp - 1.0) * cos_w0 + k,
            -2.0 * ((amp - 1.0) + (amp + 1.0) * cos_w0),
            (amp + 1.0) + (amp - 1.0) * cos_w0 - k,
        ),
        FilterShape::HighShelf => (
            amp * ((amp + 1.0) + (amp - 1.0) * cos_w0 + k),
            -2.0 * amp * ((amp - 1.0) + (amp + 1.0) * cos_w0),
            amp * ((amp + 1.0) + (amp - 1.0) * cos_w0 - k),
            (amp + 1.0) - (amp - 1.0) * cos_w0 + k,
            2.0 * ((amp - 1.0) - (amp + 1.0) * cos_w0),
            (amp + 1.0) - (amp - 1.0) * cos_w0 - k,
        ),
    };
    let inv = 1.0 / a0.max(EPSILON);
    Ok(BiquadCoefficients {
        b0: b0 * inv,
        b1: b1 * inv,
        b2: b2 * inv,
        a1: a1 * inv,
        a2: a2 * inv,
    })
}

pub fn compute_lookahead_metrics(spec: &LookaheadSpec, sample_rate_hz: u32) -> LookaheadMetrics {
    let raw = ms_to_samples(spec.lookahead_ms, sample_rate_hz);
    let budget = ms_to_samples(spec.max_pdc_budget_ms, sample_rate_hz);
    let pre_open = ms_to_samples(spec.pre_open_ms, sample_rate_hz);
    let hold_samples = ms_to_samples(spec.hold_ms, sample_rate_hz);
    match spec.compensation_mode {
        LookaheadCompensationMode::LowLatencyZeroLookahead => LookaheadMetrics {
            lookahead_samples: 0,
            pre_open_samples: 0,
            hold_samples,
            reported_pdc_samples: 0,
            dropped_for_budget_samples: raw,
            exceeds_budget: raw > budget,
        },
        LookaheadCompensationMode::PartialClamped => {
            let clamped = raw.min(budget);
            let dropped = raw.saturating_sub(clamped);
            LookaheadMetrics {
                lookahead_samples: clamped,
                pre_open_samples: pre_open.min(clamped),
                hold_samples,
                reported_pdc_samples: clamped,
                dropped_for_budget_samples: dropped,
                exceeds_budget: dropped > 0,
            }
        }
        LookaheadCompensationMode::PdcFullDelay => LookaheadMetrics {
            lookahead_samples: raw,
            pre_open_samples: pre_open.min(raw),
            hold_samples,
            reported_pdc_samples: raw,
            dropped_for_budget_samples: 0,
            exceeds_budget: raw > budget,
        },
    }
}

pub fn compute_envelope_coefficients(
    spec: &DuckingEnvelopeSpec,
    sample_rate_hz: u32,
) -> Result<EnvelopeCoefficients, SidechainRoutingError> {
    validate_sample_rate(sample_rate_hz)?;
    validate_envelope_spec(spec)?;
    Ok(EnvelopeCoefficients {
        attack_coeff: ms_to_coeff(spec.attack_ms, sample_rate_hz),
        release_coeff: ms_to_coeff(spec.release_ms, sample_rate_hz),
        fast_release_coeff: ms_to_coeff((spec.release_ms * 0.35).max(1.0), sample_rate_hz),
        slow_release_coeff: ms_to_coeff(
            (spec.release_ms * 1.85).min(MAX_RELEASE_MS),
            sample_rate_hz,
        ),
        hold_samples: ms_to_samples(spec.hold_ms, sample_rate_hz),
    })
}

pub fn compute_static_reduction_db(input_db: f64, spec: &DuckingEnvelopeSpec) -> f64 {
    if !input_db.is_finite() || spec.ratio <= 1.0 + EPSILON {
        return 0.0;
    }
    let over = input_db - spec.threshold_db;
    let slope = 1.0 - (1.0 / spec.ratio);
    let half_knee = spec.knee_db * 0.5;
    let raw = if spec.knee_db <= EPSILON || over >= half_knee {
        if over > 0.0 { over * slope } else { 0.0 }
    } else if over <= -half_knee {
        0.0
    } else {
        let p = over + half_knee;
        (p * p * slope) / (2.0 * spec.knee_db)
    };
    raw.clamp(0.0, spec.range_max_reduction_db)
}

pub fn apply_curve_shape(
    reduction_db: f64,
    max_reduction_db: f64,
    shape: DuckingCurveShape,
) -> f64 {
    if max_reduction_db <= EPSILON || reduction_db <= 0.0 {
        return 0.0;
    }
    let t = (reduction_db / max_reduction_db).clamp(0.0, 1.0);
    let shaped = match shape {
        DuckingCurveShape::LinearDb => t,
        DuckingCurveShape::ExponentialSmooth => t.powf(1.35),
        DuckingCurveShape::LogarithmicPunch => t.powf(0.75),
        DuckingCurveShape::SCurveTransparent => t * t * (3.0 - 2.0 * t),
    };
    (shaped * max_reduction_db).clamp(0.0, max_reduction_db)
}

fn band(
    id: u64,
    shape: FilterShape,
    freq_hz: f64,
    q_factor: f64,
    gain_db: f64,
    slope: FilterSlope,
) -> SidechainFilterBandSpec {
    SidechainFilterBandSpec {
        id: FilterBandId(id),
        shape,
        freq_hz,
        q_factor,
        gain_db,
        slope,
        enabled: true,
    }
}

pub fn build_preset_route(
    category: PresetCategory,
    route_id: SidechainRouteId,
    source_id: KeyInputSourceId,
    target_id: DuckingTargetId,
) -> SidechainRouteSpec {
    match category {
        PresetCategory::KickBassElectronic => SidechainRouteSpec {
            id: route_id,
            name: "底鼓闪避贝斯（电子）".to_string(),
            source_id,
            target_id,
            filter_chain: SidechainFilterChainSpec {
                bands: vec![
                    band(
                        1,
                        FilterShape::HighPass,
                        55.0,
                        0.707,
                        0.0,
                        FilterSlope::Slope24DbPerOct,
                    ),
                    band(
                        2,
                        FilterShape::LowPass,
                        240.0,
                        0.707,
                        0.0,
                        FilterSlope::Slope24DbPerOct,
                    ),
                ],
                band_split_mode: BandSplitMode::LowBandOnly,
                crossover_low_hz: 160.0,
                crossover_high_hz: 2_800.0,
                listen_band_only: false,
            },
            lookahead: LookaheadSpec {
                lookahead_ms: 2.5,
                compensation_mode: LookaheadCompensationMode::PdcFullDelay,
                max_pdc_budget_ms: 20.0,
                pre_open_ms: 0.8,
                hold_ms: 4.0,
                hysteresis_db: 2.5,
            },
            envelope: DuckingEnvelopeSpec {
                threshold_db: -18.0,
                ratio: 8.0,
                knee_db: 2.0,
                range_max_reduction_db: 10.0,
                attack_ms: 0.8,
                hold_ms: 8.0,
                release_ms: 95.0,
                curve_shape: DuckingCurveShape::LogarithmicPunch,
                makeup_gain_db: 0.0,
                dry_wet_mix: 1.0,
                stereo_link_ratio: 1.0,
                auto_release_enabled: false,
            },
            detection: DetectionTopology::Peak,
            trigger_mode: TriggerMode::DualStageAdaptive,
            audition: AuditionMonitorMode::Off,
            status: RouteStatus::Active,
            priority: 100,
            weight: 1.0,
            fallback_action: PriorityFallbackAction::FastReleaseToUnity,
            enabled: true,
            group_name: "低频节奏".to_string(),
        },
        PresetCategory::VocalMusicBroadcast => SidechainRouteSpec {
            id: route_id,
            name: "人声闪避背景音乐（播客）".to_string(),
            source_id,
            target_id,
            filter_chain: SidechainFilterChainSpec {
                bands: vec![
                    band(
                        1,
                        FilterShape::HighPass,
                        160.0,
                        0.707,
                        0.0,
                        FilterSlope::Slope12DbPerOct,
                    ),
                    band(
                        2,
                        FilterShape::LowPass,
                        4_500.0,
                        0.707,
                        0.0,
                        FilterSlope::Slope12DbPerOct,
                    ),
                ],
                band_split_mode: BandSplitMode::MidBandOnly,
                crossover_low_hz: 200.0,
                crossover_high_hz: 4_000.0,
                listen_band_only: false,
            },
            lookahead: LookaheadSpec {
                lookahead_ms: 5.0,
                compensation_mode: LookaheadCompensationMode::PdcFullDelay,
                max_pdc_budget_ms: 30.0,
                pre_open_ms: 2.0,
                hold_ms: 25.0,
                hysteresis_db: 3.0,
            },
            envelope: DuckingEnvelopeSpec {
                threshold_db: -28.0,
                ratio: 5.0,
                knee_db: 6.0,
                range_max_reduction_db: 14.0,
                attack_ms: 8.0,
                hold_ms: 80.0,
                release_ms: 420.0,
                curve_shape: DuckingCurveShape::SCurveTransparent,
                makeup_gain_db: 0.0,
                dry_wet_mix: 1.0,
                stereo_link_ratio: 1.0,
                auto_release_enabled: true,
            },
            detection: DetectionTopology::Rms,
            trigger_mode: TriggerMode::ContinuousEnvelope,
            audition: AuditionMonitorMode::Off,
            status: RouteStatus::Active,
            priority: 120,
            weight: 1.0,
            fallback_action: PriorityFallbackAction::SwitchToBackupSource,
            enabled: true,
            group_name: "广播人声".to_string(),
        },
        PresetCategory::SnareRoomControl => SidechainRouteSpec {
            id: route_id,
            name: "军鼓闪避房间混响".to_string(),
            source_id,
            target_id,
            filter_chain: SidechainFilterChainSpec {
                bands: vec![band(
                    1,
                    FilterShape::BandPass,
                    1_800.0,
                    1.4,
                    0.0,
                    FilterSlope::Slope12DbPerOct,
                )],
                band_split_mode: BandSplitMode::MidBandOnly,
                crossover_low_hz: 220.0,
                crossover_high_hz: 3_600.0,
                listen_band_only: false,
            },
            lookahead: LookaheadSpec {
                lookahead_ms: 1.0,
                compensation_mode: LookaheadCompensationMode::PdcFullDelay,
                max_pdc_budget_ms: 10.0,
                pre_open_ms: 0.3,
                hold_ms: 2.0,
                hysteresis_db: 2.0,
            },
            envelope: DuckingEnvelopeSpec {
                threshold_db: -22.0,
                ratio: 6.0,
                knee_db: 3.0,
                range_max_reduction_db: 8.0,
                attack_ms: 1.0,
                hold_ms: 12.0,
                release_ms: 140.0,
                curve_shape: DuckingCurveShape::ExponentialSmooth,
                makeup_gain_db: 0.0,
                dry_wet_mix: 0.85,
                stereo_link_ratio: 1.0,
                auto_release_enabled: false,
            },
            detection: DetectionTopology::HybridTransientRms,
            trigger_mode: TriggerMode::TransientGate,
            audition: AuditionMonitorMode::Off,
            status: RouteStatus::Active,
            priority: 80,
            weight: 1.0,
            fallback_action: PriorityFallbackAction::FastReleaseToUnity,
            enabled: true,
            group_name: "鼓组空间".to_string(),
        },
        PresetCategory::SubBassTighten => SidechainRouteSpec {
            id: route_id,
            name: "超低频紧凑收敛".to_string(),
            source_id,
            target_id,
            filter_chain: SidechainFilterChainSpec {
                bands: vec![band(
                    1,
                    FilterShape::LowPass,
                    110.0,
                    0.707,
                    0.0,
                    FilterSlope::Slope36DbPerOct,
                )],
                band_split_mode: BandSplitMode::LowBandOnly,
                crossover_low_hz: 120.0,
                crossover_high_hz: 2_500.0,
                listen_band_only: false,
            },
            lookahead: LookaheadSpec {
                lookahead_ms: 3.0,
                compensation_mode: LookaheadCompensationMode::PartialClamped,
                max_pdc_budget_ms: 15.0,
                pre_open_ms: 1.0,
                hold_ms: 5.0,
                hysteresis_db: 2.0,
            },
            envelope: DuckingEnvelopeSpec {
                threshold_db: -16.0,
                ratio: 10.0,
                knee_db: 1.5,
                range_max_reduction_db: 9.0,
                attack_ms: 0.5,
                hold_ms: 6.0,
                release_ms: 85.0,
                curve_shape: DuckingCurveShape::LinearDb,
                makeup_gain_db: 0.0,
                dry_wet_mix: 1.0,
                stereo_link_ratio: 1.0,
                auto_release_enabled: false,
            },
            detection: DetectionTopology::TruePeakApprox,
            trigger_mode: TriggerMode::DualStageAdaptive,
            audition: AuditionMonitorMode::Off,
            status: RouteStatus::Active,
            priority: 110,
            weight: 1.0,
            fallback_action: PriorityFallbackAction::HoldLastGain,
            enabled: true,
            group_name: "低频节奏".to_string(),
        },
        PresetCategory::DialogueAutoDuck => SidechainRouteSpec {
            id: route_id,
            name: "对白自动闪避".to_string(),
            source_id,
            target_id,
            filter_chain: SidechainFilterChainSpec {
                bands: vec![
                    band(
                        1,
                        FilterShape::HighPass,
                        220.0,
                        0.707,
                        0.0,
                        FilterSlope::Slope24DbPerOct,
                    ),
                    band(
                        2,
                        FilterShape::Bell,
                        2_500.0,
                        1.2,
                        4.0,
                        FilterSlope::Slope12DbPerOct,
                    ),
                ],
                band_split_mode: BandSplitMode::DynamicCrossover,
                crossover_low_hz: 220.0,
                crossover_high_hz: 4_800.0,
                listen_band_only: false,
            },
            lookahead: LookaheadSpec {
                lookahead_ms: 6.0,
                compensation_mode: LookaheadCompensationMode::PdcFullDelay,
                max_pdc_budget_ms: 40.0,
                pre_open_ms: 2.5,
                hold_ms: 40.0,
                hysteresis_db: 3.5,
            },
            envelope: DuckingEnvelopeSpec {
                threshold_db: -30.0,
                ratio: 4.0,
                knee_db: 8.0,
                range_max_reduction_db: 18.0,
                attack_ms: 12.0,
                hold_ms: 120.0,
                release_ms: 650.0,
                curve_shape: DuckingCurveShape::SCurveTransparent,
                makeup_gain_db: 0.0,
                dry_wet_mix: 1.0,
                stereo_link_ratio: 1.0,
                auto_release_enabled: true,
            },
            detection: DetectionTopology::Rms,
            trigger_mode: TriggerMode::ContinuousEnvelope,
            audition: AuditionMonitorMode::Off,
            status: RouteStatus::Active,
            priority: 150,
            weight: 1.0,
            fallback_action: PriorityFallbackAction::SwitchToBackupSource,
            enabled: true,
            group_name: "影视对白".to_string(),
        },
        PresetCategory::PadRhythmicPump => SidechainRouteSpec {
            id: route_id,
            name: "铺底合成器节奏抽吸".to_string(),
            source_id,
            target_id,
            filter_chain: SidechainFilterChainSpec::default(),
            lookahead: LookaheadSpec {
                lookahead_ms: 0.0,
                compensation_mode: LookaheadCompensationMode::LowLatencyZeroLookahead,
                max_pdc_budget_ms: 5.0,
                pre_open_ms: 0.0,
                hold_ms: 0.0,
                hysteresis_db: 1.5,
            },
            envelope: DuckingEnvelopeSpec {
                threshold_db: -24.0,
                ratio: 12.0,
                knee_db: 1.0,
                range_max_reduction_db: 16.0,
                attack_ms: 0.5,
                hold_ms: 5.0,
                release_ms: 180.0,
                curve_shape: DuckingCurveShape::ExponentialSmooth,
                makeup_gain_db: 0.0,
                dry_wet_mix: 1.0,
                stereo_link_ratio: 1.0,
                auto_release_enabled: false,
            },
            detection: DetectionTopology::Peak,
            trigger_mode: TriggerMode::MidiSynced,
            audition: AuditionMonitorMode::Off,
            status: RouteStatus::Active,
            priority: 60,
            weight: 1.0,
            fallback_action: PriorityFallbackAction::MuteDucking,
            enabled: true,
            group_name: "合成铺底".to_string(),
        },
    }
}

pub fn diff_routes(before: &SidechainRouteSpec, after: &SidechainRouteSpec) -> Vec<RouteDiffEntry> {
    let mut diffs = Vec::new();
    let mut push_if = |field_name: &'static str, b: String, a: String| {
        if b != a {
            diffs.push(RouteDiffEntry {
                field_name,
                before: b,
                after: a,
            });
        }
    };
    push_if("name", before.name.clone(), after.name.clone());
    push_if(
        "source_id",
        before.source_id.0.to_string(),
        after.source_id.0.to_string(),
    );
    push_if(
        "target_id",
        before.target_id.0.to_string(),
        after.target_id.0.to_string(),
    );
    if (before.lookahead.lookahead_ms - after.lookahead.lookahead_ms).abs() > EPSILON {
        push_if(
            "lookahead_ms",
            format!("{:.3}", before.lookahead.lookahead_ms),
            format!("{:.3}", after.lookahead.lookahead_ms),
        );
    }
    if (before.envelope.threshold_db - after.envelope.threshold_db).abs() > EPSILON {
        push_if(
            "threshold_db",
            format!("{:.2}", before.envelope.threshold_db),
            format!("{:.2}", after.envelope.threshold_db),
        );
    }
    if (before.envelope.ratio - after.envelope.ratio).abs() > EPSILON {
        push_if(
            "ratio",
            format!("{:.2}", before.envelope.ratio),
            format!("{:.2}", after.envelope.ratio),
        );
    }
    if (before.envelope.attack_ms - after.envelope.attack_ms).abs() > EPSILON {
        push_if(
            "attack_ms",
            format!("{:.2}", before.envelope.attack_ms),
            format!("{:.2}", after.envelope.attack_ms),
        );
    }
    if (before.envelope.release_ms - after.envelope.release_ms).abs() > EPSILON {
        push_if(
            "release_ms",
            format!("{:.2}", before.envelope.release_ms),
            format!("{:.2}", after.envelope.release_ms),
        );
    }
    push_if(
        "priority",
        before.priority.to_string(),
        after.priority.to_string(),
    );
    push_if(
        "enabled",
        before.enabled.to_string(),
        after.enabled.to_string(),
    );
    push_if(
        "status",
        format!("{:?}", before.status),
        format!("{:?}", after.status),
    );
    push_if(
        "filter_band_count",
        before.filter_chain.bands.len().to_string(),
        after.filter_chain.bands.len().to_string(),
    );
    diffs
}

pub fn fnv1a_hash_str(text: &str) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    for byte in text.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn escape_kv(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('|', "\\p")
        .replace('\n', "\\n")
        .replace('=', "\\e")
}

fn unescape_kv(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('p') => out.push('|'),
                Some('n') => out.push('\n'),
                Some('e') => out.push('='),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn parse_field<T: std::str::FromStr>(raw: &str, msg: &str) -> Result<T, SidechainRoutingError> {
    raw.parse::<T>()
        .map_err(|_| SidechainRoutingError::SnapshotFormatError(msg.to_string()))
}

pub fn encode_graph_snapshot(graph: &SidechainRoutingGraph) -> GraphSnapshot {
    let mut lines = vec![
        format!("schema={SNAPSHOT_SCHEMA_VERSION}"),
        format!("sample_rate={}", graph.sample_rate_hz),
    ];
    for s in graph.sources.values() {
        lines.push(format!(
            "src={}|{}|{}|{}|{}|{}|{:.3}|{}|{}|{}",
            s.id.0,
            escape_kv(&s.label),
            s.kind.as_code(),
            s.channel_count,
            s.sample_rate_hz,
            s.tap_mode.as_code(),
            s.input_trim_db,
            s.polarity_invert,
            s.priority,
            s.available
        ));
    }
    for t in graph.targets.values() {
        lines.push(format!(
            "tgt={}|{}|{}|{}|{}|{}|{}",
            t.id.0,
            escape_kv(&t.label),
            t.channel_count,
            t.sample_rate_hz,
            t.max_allowed_latency_samples,
            t.bypass_when_silent,
            escape_kv(&t.group_tag)
        ));
    }
    for r in graph.routes.values() {
        lines.push(format!(
            "rt={}|{}|{}|{}|{:.3}|{:.3}|{:.3}|{:.3}|{:.3}|{}|{}|{}",
            r.id.0,
            escape_kv(&r.name),
            r.source_id.0,
            r.target_id.0,
            r.lookahead.lookahead_ms,
            r.envelope.threshold_db,
            r.envelope.ratio,
            r.envelope.attack_ms,
            r.envelope.release_ms,
            r.priority,
            r.enabled,
            escape_kv(&r.group_name)
        ));
    }
    let payload_kv = lines.join("\n");
    let checksum_fnv1a64 = fnv1a_hash_str(&payload_kv);
    GraphSnapshot {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        sample_rate_hz: graph.sample_rate_hz,
        source_ids: graph.sources.keys().copied().collect(),
        target_ids: graph.targets.keys().copied().collect(),
        route_ids: graph.routes.keys().copied().collect(),
        payload_kv,
        checksum_fnv1a64,
    }
}

pub fn decode_graph_snapshot(
    snapshot: &GraphSnapshot,
) -> Result<SidechainRoutingGraph, SidechainRoutingError> {
    if snapshot.schema_version != SNAPSHOT_SCHEMA_VERSION {
        return Err(SidechainRoutingError::UnsupportedSchemaVersion(
            snapshot.schema_version,
        ));
    }
    let actual = fnv1a_hash_str(&snapshot.payload_kv);
    if actual != snapshot.checksum_fnv1a64 {
        return Err(SidechainRoutingError::SnapshotChecksumMismatch {
            expected: snapshot.checksum_fnv1a64,
            actual,
        });
    }
    let mut graph = SidechainRoutingGraph::new(
        snapshot.sample_rate_hz,
        ConflictResolutionPolicy::AllowParallelSum,
    )?;
    for line in snapshot.payload_kv.lines() {
        if line.starts_with("schema=") || line.starts_with("sample_rate=") || line.is_empty() {
            continue;
        }
        if let Some(rest) = line.strip_prefix("src=") {
            let p: Vec<&str> = rest.split('|').collect();
            if p.len() != 10 {
                return Err(SidechainRoutingError::SnapshotFormatError(
                    "键控源字段数量不正确".to_string(),
                ));
            }
            let kind = KeySourceKind::from_code(p[2]).ok_or_else(|| {
                SidechainRoutingError::SnapshotFormatError("未知键控源类型".to_string())
            })?;
            let tap_mode = ChannelTapMode::from_code(p[5]).ok_or_else(|| {
                SidechainRoutingError::SnapshotFormatError("未知声道抽取模式".to_string())
            })?;
            graph.register_source(KeyInputSourceSpec {
                id: KeyInputSourceId(parse_field(p[0], "键控源编号无效")?),
                label: unescape_kv(p[1]),
                kind,
                channel_count: parse_field(p[3], "声道数无效")?,
                sample_rate_hz: parse_field(p[4], "采样率无效")?,
                tap_mode,
                input_trim_db: parse_field(p[6], "增益微调无效")?,
                polarity_invert: parse_field(p[7], "极性标志无效")?,
                priority: parse_field(p[8], "优先级无效")?,
                available: parse_field(p[9], "可用性标志无效")?,
                backup_source_id: None,
                tags: BTreeSet::new(),
            })?;
        } else if let Some(rest) = line.strip_prefix("tgt=") {
            let p: Vec<&str> = rest.split('|').collect();
            if p.len() != 7 {
                return Err(SidechainRoutingError::SnapshotFormatError(
                    "目标字段数量不正确".to_string(),
                ));
            }
            graph.register_target(DuckingTargetSpec {
                id: DuckingTargetId(parse_field(p[0], "目标编号无效")?),
                label: unescape_kv(p[1]),
                channel_count: parse_field(p[2], "目标声道数无效")?,
                sample_rate_hz: parse_field(p[3], "目标采样率无效")?,
                max_allowed_latency_samples: parse_field(p[4], "延迟上限无效")?,
                bypass_when_silent: parse_field(p[5], "静音旁通标志无效")?,
                group_tag: unescape_kv(p[6]),
            })?;
        } else if let Some(rest) = line.strip_prefix("rt=") {
            let p: Vec<&str> = rest.split('|').collect();
            if p.len() != 12 {
                return Err(SidechainRoutingError::SnapshotFormatError(
                    "路由字段数量不正确".to_string(),
                ));
            }
            let mut route = build_preset_route(
                PresetCategory::KickBassElectronic,
                SidechainRouteId(parse_field(p[0], "路由编号无效")?),
                KeyInputSourceId(parse_field(p[2], "路由源编号无效")?),
                DuckingTargetId(parse_field(p[3], "路由目标编号无效")?),
            );
            route.name = unescape_kv(p[1]);
            route.lookahead.lookahead_ms = parse_field(p[4], "前瞻时间无效")?;
            route.envelope.threshold_db = parse_field(p[5], "阈值无效")?;
            route.envelope.ratio = parse_field(p[6], "比率无效")?;
            route.envelope.attack_ms = parse_field(p[7], "起音时间无效")?;
            route.envelope.release_ms = parse_field(p[8], "释放时间无效")?;
            route.priority = parse_field(p[9], "路由优先级无效")?;
            route.enabled = parse_field(p[10], "路由启用标志无效")?;
            route.status = if route.enabled {
                RouteStatus::Active
            } else {
                RouteStatus::Muted
            };
            route.group_name = unescape_kv(p[11]);
            graph.add_route(route)?;
        }
    }
    Ok(graph)
}

#[cfg(test)]
mod tests;
