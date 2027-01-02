use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_CHANNEL_COUNT: u8 = 1;
const MAX_CHANNEL_COUNT: u8 = 16;
const MIN_BLOCK_FRAMES: u32 = 16;
const MAX_BLOCK_FRAMES: u32 = 8_192;
const MIN_TRIM_DB: f64 = -96.0;
const MAX_TRIM_DB: f64 = 24.0;
const MIN_LOOKAHEAD_MS: f64 = 0.0;
const MAX_LOOKAHEAD_MS: f64 = 50.0;
const MIN_FILTER_CUTOFF_HZ: f64 = 10.0;
const MIN_FILTER_Q: f64 = 0.1;
const MAX_FILTER_Q: f64 = 24.0;
const MIN_FILTER_GAIN_DB: f64 = -24.0;
const MAX_FILTER_GAIN_DB: f64 = 24.0;
const DEFAULT_MAX_FILTER_STAGES: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainSourceKind {
    AudioTrack,
    BusChannel,
    SendTap,
    ExternalHardwareInput,
    InstrumentSubOutput,
    FxReturn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainTapPoint {
    PreFader,
    PostFader,
    PreInsert,
    PostInsert,
    DirectSend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainChannelMode {
    MonoSum,
    StereoLinked,
    MidOnly,
    SideOnly,
    LeftOnly,
    RightOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyFilterSlope {
    Slope6DbOct,
    Slope12DbOct,
    Slope18DbOct,
    Slope24DbOct,
    Slope36DbOct,
    Slope48DbOct,
}

impl KeyFilterSlope {
    pub fn db_per_octave(&self) -> f64 {
        match self {
            Self::Slope6DbOct => 6.0,
            Self::Slope12DbOct => 12.0,
            Self::Slope18DbOct => 18.0,
            Self::Slope24DbOct => 24.0,
            Self::Slope36DbOct => 36.0,
            Self::Slope48DbOct => 48.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyFilterKind {
    Bypass,
    HighPass,
    LowPass,
    BandPass,
    Notch,
    Bell,
    TiltShelf,
}

impl KeyFilterKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Bypass => "旁通",
            Self::HighPass => "高通",
            Self::LowPass => "低通",
            Self::BandPass => "带通",
            Self::Notch => "陷波",
            Self::Bell => "钟形",
            Self::TiltShelf => "倾斜搁架",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyFilterStage {
    pub stage_id: String,
    pub kind: KeyFilterKind,
    pub cutoff_hz: f64,
    pub q_factor: f64,
    pub gain_db: f64,
    pub slope: KeyFilterSlope,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainNodeSpec {
    pub node_id: String,
    pub display_name: String,
    pub kind: SidechainSourceKind,
    pub channel_count: u8,
    pub sample_rate_hz: u32,
    pub max_block_frames: u32,
    pub active: bool,
    pub latency_samples: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRouteSpec {
    pub route_id: String,
    pub source_node_id: String,
    pub target_node_id: String,
    pub tap_point: SidechainTapPoint,
    pub channel_mode: SidechainChannelMode,
    pub trim_db: f64,
    pub polarity_inverted: bool,
    pub listen_audition: bool,
    pub lookahead_ms: f64,
    pub delay_comp_enabled: bool,
    pub max_filter_stages: usize,
    pub filter_stages: Vec<KeyFilterStage>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct SidechainTopologySpec {
    pub nodes: BTreeMap<String, SidechainNodeSpec>,
    pub routes: BTreeMap<String, SidechainRouteSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRouteReport {
    pub route_id: String,
    pub effective_channel_count: u8,
    pub enabled_filter_count: usize,
    pub estimated_latency_samples: u32,
    pub gain_linear: f64,
    pub nyquist_hz: f64,
    pub normalized_chain_summary: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainAuditSummary {
    pub node_count: usize,
    pub route_count: usize,
    pub active_route_count: usize,
    pub audition_route_count: usize,
    pub max_latency_samples: u32,
    pub route_reports: BTreeMap<String, SidechainRouteReport>,
    pub upstream_sources_by_target: BTreeMap<String, BTreeSet<String>>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SidechainValidationError {
    InvalidNodeId(String),
    NodeIdKeyMismatch {
        key: String,
        node_id: String,
    },
    InvalidNodeName(String),
    InvalidChannelCount {
        node_id: String,
        channel_count: u8,
    },
    InvalidSampleRate {
        node_id: String,
        sample_rate_hz: u32,
    },
    InvalidBlockSize {
        node_id: String,
        max_block_frames: u32,
    },
    InvalidRouteId(String),
    RouteIdKeyMismatch {
        key: String,
        route_id: String,
    },
    MissingSourceNode {
        route_id: String,
        node_id: String,
    },
    MissingTargetNode {
        route_id: String,
        node_id: String,
    },
    InactiveSourceNode {
        route_id: String,
        node_id: String,
    },
    InactiveTargetNode {
        route_id: String,
        node_id: String,
    },
    SelfFeedbackLoop {
        route_id: String,
        node_id: String,
    },
    RoutingCycleDetected {
        route_id: String,
        cycle_path: Vec<String>,
    },
    SampleRateMismatch {
        route_id: String,
        source_hz: u32,
        target_hz: u32,
    },
    BlockSizeMismatch {
        route_id: String,
        source_frames: u32,
        target_frames: u32,
    },
    IncompatibleChannelMode {
        route_id: String,
        source_channels: u8,
        mode: SidechainChannelMode,
    },
    IncompatibleTapPoint {
        route_id: String,
        source_kind: SidechainSourceKind,
        tap_point: SidechainTapPoint,
    },
    InvalidTrimDb {
        route_id: String,
        trim_db: f64,
    },
    InvalidLookaheadMs {
        route_id: String,
        lookahead_ms: f64,
    },
    ExcessFilterStages {
        route_id: String,
        count: usize,
        limit: usize,
    },
    InvalidFilterStageId {
        route_id: String,
        stage_id: String,
    },
    DuplicateFilterStageId {
        route_id: String,
        stage_id: String,
    },
    InvalidCutoffHz {
        route_id: String,
        stage_id: String,
        cutoff_hz: f64,
        nyquist_hz: f64,
    },
    InvalidQFactor {
        route_id: String,
        stage_id: String,
        q_factor: f64,
    },
    InvalidFilterGainDb {
        route_id: String,
        stage_id: String,
        gain_db: f64,
    },
    BandOrderingConflict {
        route_id: String,
        high_pass_hz: f64,
        low_pass_hz: f64,
    },
    MultipleAuditionRoutes {
        first_route_id: String,
        second_route_id: String,
    },
}

impl fmt::Display for SidechainValidationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidNodeId(id) => {
                write!(f, "侧链节点标识符无效：{id}")
            }
            Self::NodeIdKeyMismatch { key, node_id } => {
                write!(f, "侧链节点索引键「{key}」与节点标识「{node_id}」不一致")
            }
            Self::InvalidNodeName(id) => {
                write!(f, "侧链节点「{id}」显示名称不能为空或仅含空白")
            }
            Self::InvalidChannelCount {
                node_id,
                channel_count,
            } => {
                write!(
                    f,
                    "侧链节点「{node_id}」声道数 {channel_count} 超出允许范围（{MIN_CHANNEL_COUNT}..={MAX_CHANNEL_COUNT}）"
                )
            }
            Self::InvalidSampleRate {
                node_id,
                sample_rate_hz,
            } => {
                write!(
                    f,
                    "侧链节点「{node_id}」采样率 {sample_rate_hz} Hz 超出允许范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}）"
                )
            }
            Self::InvalidBlockSize {
                node_id,
                max_block_frames,
            } => {
                write!(
                    f,
                    "侧链节点「{node_id}」块大小 {max_block_frames} 帧无效，须位于 {MIN_BLOCK_FRAMES}..={MAX_BLOCK_FRAMES} 且为 2 的幂"
                )
            }
            Self::InvalidRouteId(id) => {
                write!(f, "侧链路由标识符无效：{id}")
            }
            Self::RouteIdKeyMismatch { key, route_id } => {
                write!(f, "侧链路由索引键「{key}」与路由标识「{route_id}」不一致")
            }
            Self::MissingSourceNode { route_id, node_id } => {
                write!(
                    f,
                    "侧链路由「{route_id}」引用的输入源节点「{node_id}」不存在"
                )
            }
            Self::MissingTargetNode { route_id, node_id } => {
                write!(f, "侧链路由「{route_id}」引用的目标节点「{node_id}」不存在")
            }
            Self::InactiveSourceNode { route_id, node_id } => {
                write!(
                    f,
                    "侧链路由「{route_id}」的输入源节点「{node_id}」当前未激活"
                )
            }
            Self::InactiveTargetNode { route_id, node_id } => {
                write!(f, "侧链路由「{route_id}」的目标节点「{node_id}」当前未激活")
            }
            Self::SelfFeedbackLoop { route_id, node_id } => {
                write!(f, "侧链路由「{route_id}」形成节点「{node_id}」自反馈环路")
            }
            Self::RoutingCycleDetected {
                route_id,
                cycle_path,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」引入拓扑环路：{}",
                    cycle_path.join(" -> ")
                )
            }
            Self::SampleRateMismatch {
                route_id,
                source_hz,
                target_hz,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」采样率不匹配：输入源 {source_hz} Hz，目标 {target_hz} Hz"
                )
            }
            Self::BlockSizeMismatch {
                route_id,
                source_frames,
                target_frames,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」最大块大小不匹配：输入源 {source_frames} 帧，目标 {target_frames} 帧"
                )
            }
            Self::IncompatibleChannelMode {
                route_id,
                source_channels,
                mode,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」输入源仅 {source_channels} 声道，无法启用模式 {:?}",
                    mode
                )
            }
            Self::IncompatibleTapPoint {
                route_id,
                source_kind,
                tap_point,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」输入源类型 {:?} 不支持抽头位置 {:?}",
                    source_kind, tap_point
                )
            }
            Self::InvalidTrimDb { route_id, trim_db } => {
                write!(
                    f,
                    "侧链路由「{route_id}」增益微调 {trim_db:.2} dB 超出允许范围（{MIN_TRIM_DB}..={MAX_TRIM_DB}）"
                )
            }
            Self::InvalidLookaheadMs {
                route_id,
                lookahead_ms,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」前瞻时间 {lookahead_ms:.2} ms 超出允许范围（{MIN_LOOKAHEAD_MS}..={MAX_LOOKAHEAD_MS}）"
                )
            }
            Self::ExcessFilterStages {
                route_id,
                count,
                limit,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」键控滤波级数 {count} 超过上限 {limit}"
                )
            }
            Self::InvalidFilterStageId { route_id, stage_id } => {
                write!(f, "侧链路由「{route_id}」包含无效滤波级标识符：{stage_id}")
            }
            Self::DuplicateFilterStageId { route_id, stage_id } => {
                write!(
                    f,
                    "侧链路由「{route_id}」存在重复的滤波级标识符：{stage_id}"
                )
            }
            Self::InvalidCutoffHz {
                route_id,
                stage_id,
                cutoff_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」滤波级「{stage_id}」频率 {cutoff_hz:.2} Hz 非法，须位于 {MIN_FILTER_CUTOFF_HZ}..<{nyquist_hz:.2}"
                )
            }
            Self::InvalidQFactor {
                route_id,
                stage_id,
                q_factor,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」滤波级「{stage_id}」品质因数 {q_factor:.3} 超出允许范围（{MIN_FILTER_Q}..={MAX_FILTER_Q}）"
                )
            }
            Self::InvalidFilterGainDb {
                route_id,
                stage_id,
                gain_db,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」滤波级「{stage_id}」增益 {gain_db:.2} dB 超出允许范围（{MIN_FILTER_GAIN_DB}..={MAX_FILTER_GAIN_DB}）"
                )
            }
            Self::BandOrderingConflict {
                route_id,
                high_pass_hz,
                low_pass_hz,
            } => {
                write!(
                    f,
                    "侧链路由「{route_id}」键控带通窗口倒挂：高通 {high_pass_hz:.2} Hz 不得高于或等于低通 {low_pass_hz:.2} Hz"
                )
            }
            Self::MultipleAuditionRoutes {
                first_route_id,
                second_route_id,
            } => {
                write!(
                    f,
                    "同一时刻仅允许一条侧链键控试听路由：冲突项为「{first_route_id}」与「{second_route_id}」"
                )
            }
        }
    }
}

impl std::error::Error for SidechainValidationError {}

fn is_valid_identifier(raw: &str) -> bool {
    !raw.is_empty()
        && raw.len() <= 64
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.')
}

pub fn compute_effective_channel_count(
    source_channels: u8,
    mode: SidechainChannelMode,
) -> Option<u8> {
    if !(MIN_CHANNEL_COUNT..=MAX_CHANNEL_COUNT).contains(&source_channels) {
        return None;
    }
    match mode {
        SidechainChannelMode::MonoSum => Some(1),
        SidechainChannelMode::LeftOnly => Some(1),
        SidechainChannelMode::RightOnly => (source_channels >= 2).then_some(1),
        SidechainChannelMode::StereoLinked => (source_channels >= 2).then_some(2),
        SidechainChannelMode::MidOnly => (source_channels >= 2).then_some(1),
        SidechainChannelMode::SideOnly => (source_channels >= 2).then_some(1),
    }
}

pub fn is_tap_point_allowed(
    source_kind: SidechainSourceKind,
    tap_point: SidechainTapPoint,
) -> bool {
    match source_kind {
        SidechainSourceKind::AudioTrack => true,
        SidechainSourceKind::BusChannel => !matches!(tap_point, SidechainTapPoint::DirectSend),
        SidechainSourceKind::SendTap => {
            matches!(tap_point, SidechainTapPoint::DirectSend)
        }
        SidechainSourceKind::ExternalHardwareInput => matches!(
            tap_point,
            SidechainTapPoint::PreInsert | SidechainTapPoint::PreFader
        ),
        SidechainSourceKind::InstrumentSubOutput => matches!(
            tap_point,
            SidechainTapPoint::PostInsert
                | SidechainTapPoint::PreFader
                | SidechainTapPoint::PostFader
        ),
        SidechainSourceKind::FxReturn => matches!(
            tap_point,
            SidechainTapPoint::PreFader | SidechainTapPoint::PostFader
        ),
    }
}

pub fn compute_lookahead_samples(lookahead_ms: f64, sample_rate_hz: u32) -> u32 {
    if !lookahead_ms.is_finite() || lookahead_ms <= 0.0 || sample_rate_hz == 0 {
        return 0;
    }
    let raw = (lookahead_ms * 0.001) * f64::from(sample_rate_hz);
    let rounded = raw.round();
    if rounded <= 0.0 {
        0
    } else if rounded >= f64::from(u32::MAX) {
        u32::MAX
    } else {
        rounded as u32
    }
}

pub fn validate_node(node: &SidechainNodeSpec) -> Result<(), SidechainValidationError> {
    if !is_valid_identifier(&node.node_id) {
        return Err(SidechainValidationError::InvalidNodeId(
            node.node_id.clone(),
        ));
    }
    if node.display_name.trim().is_empty() {
        return Err(SidechainValidationError::InvalidNodeName(
            node.node_id.clone(),
        ));
    }
    if !(MIN_CHANNEL_COUNT..=MAX_CHANNEL_COUNT).contains(&node.channel_count) {
        return Err(SidechainValidationError::InvalidChannelCount {
            node_id: node.node_id.clone(),
            channel_count: node.channel_count,
        });
    }
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&node.sample_rate_hz) {
        return Err(SidechainValidationError::InvalidSampleRate {
            node_id: node.node_id.clone(),
            sample_rate_hz: node.sample_rate_hz,
        });
    }
    if !(MIN_BLOCK_FRAMES..=MAX_BLOCK_FRAMES).contains(&node.max_block_frames)
        || !node.max_block_frames.is_power_of_two()
    {
        return Err(SidechainValidationError::InvalidBlockSize {
            node_id: node.node_id.clone(),
            max_block_frames: node.max_block_frames,
        });
    }
    Ok(())
}

pub fn validate_filter_stage(
    route_id: &str,
    stage: &KeyFilterStage,
    sample_rate_hz: u32,
) -> Result<(), SidechainValidationError> {
    if !is_valid_identifier(&stage.stage_id) {
        return Err(SidechainValidationError::InvalidFilterStageId {
            route_id: route_id.to_owned(),
            stage_id: stage.stage_id.clone(),
        });
    }
    let nyquist_hz = f64::from(sample_rate_hz) * 0.5;
    if !stage.cutoff_hz.is_finite()
        || stage.cutoff_hz < MIN_FILTER_CUTOFF_HZ
        || stage.cutoff_hz >= nyquist_hz
    {
        return Err(SidechainValidationError::InvalidCutoffHz {
            route_id: route_id.to_owned(),
            stage_id: stage.stage_id.clone(),
            cutoff_hz: stage.cutoff_hz,
            nyquist_hz,
        });
    }
    if !stage.q_factor.is_finite() || stage.q_factor < MIN_FILTER_Q || stage.q_factor > MAX_FILTER_Q
    {
        return Err(SidechainValidationError::InvalidQFactor {
            route_id: route_id.to_owned(),
            stage_id: stage.stage_id.clone(),
            q_factor: stage.q_factor,
        });
    }
    if !stage.gain_db.is_finite()
        || stage.gain_db < MIN_FILTER_GAIN_DB
        || stage.gain_db > MAX_FILTER_GAIN_DB
    {
        return Err(SidechainValidationError::InvalidFilterGainDb {
            route_id: route_id.to_owned(),
            stage_id: stage.stage_id.clone(),
            gain_db: stage.gain_db,
        });
    }
    Ok(())
}

pub fn format_filter_stage_summary(stage: &KeyFilterStage) -> String {
    if !stage.enabled || matches!(stage.kind, KeyFilterKind::Bypass) {
        return format!("{}:旁通", stage.stage_id);
    }
    match stage.kind {
        KeyFilterKind::HighPass | KeyFilterKind::LowPass => {
            format!(
                "{}:{}@{:.0}Hz({:.0}dB/oct)",
                stage.stage_id,
                stage.kind.label_zh(),
                stage.cutoff_hz,
                stage.slope.db_per_octave()
            )
        }
        KeyFilterKind::BandPass | KeyFilterKind::Notch => {
            format!(
                "{}:{}@{:.0}Hz(Q{:.2})",
                stage.stage_id,
                stage.kind.label_zh(),
                stage.cutoff_hz,
                stage.q_factor
            )
        }
        KeyFilterKind::Bell | KeyFilterKind::TiltShelf => {
            format!(
                "{}:{}@{:.0}Hz({:+.1}dB,Q{:.2})",
                stage.stage_id,
                stage.kind.label_zh(),
                stage.cutoff_hz,
                stage.gain_db,
                stage.q_factor
            )
        }
        KeyFilterKind::Bypass => format!("{}:旁通", stage.stage_id),
    }
}

pub fn estimate_filter_response_db(stage: &KeyFilterStage, freq_hz: f64) -> f64 {
    if !stage.enabled
        || matches!(stage.kind, KeyFilterKind::Bypass)
        || !freq_hz.is_finite()
        || freq_hz <= 0.0
        || !stage.cutoff_hz.is_finite()
        || stage.cutoff_hz <= 0.0
    {
        return 0.0;
    }
    let ratio = freq_hz / stage.cutoff_hz;
    let octaves = ratio.log2();
    let slope_db = stage.slope.db_per_octave();
    match stage.kind {
        KeyFilterKind::Bypass => 0.0,
        KeyFilterKind::HighPass => {
            if ratio >= 1.0 {
                0.0
            } else {
                (octaves * slope_db).max(-120.0)
            }
        }
        KeyFilterKind::LowPass => {
            if ratio <= 1.0 {
                0.0
            } else {
                (-octaves * slope_db).max(-120.0)
            }
        }
        KeyFilterKind::BandPass => {
            let bw = 1.0 / stage.q_factor.max(MIN_FILTER_Q);
            let norm = octaves.abs() / bw;
            (-norm * 12.0).max(-120.0)
        }
        KeyFilterKind::Notch => {
            let bw = 1.0 / stage.q_factor.max(MIN_FILTER_Q);
            let norm = octaves.abs() / bw;
            if norm >= 1.0 {
                0.0
            } else {
                (-36.0 * (1.0 - norm)).max(-48.0)
            }
        }
        KeyFilterKind::Bell => {
            let bw = 1.0 / stage.q_factor.max(MIN_FILTER_Q);
            let bell = (-0.5 * (octaves / bw).powi(2)).exp();
            stage.gain_db * bell
        }
        KeyFilterKind::TiltShelf => {
            let clamped = octaves.clamp(-2.0, 2.0) * 0.5;
            stage.gain_db * clamped
        }
    }
}

pub fn validate_route(
    topology: &SidechainTopologySpec,
    route: &SidechainRouteSpec,
) -> Result<SidechainRouteReport, SidechainValidationError> {
    if !is_valid_identifier(&route.route_id) {
        return Err(SidechainValidationError::InvalidRouteId(
            route.route_id.clone(),
        ));
    }
    let source = topology.nodes.get(&route.source_node_id).ok_or_else(|| {
        SidechainValidationError::MissingSourceNode {
            route_id: route.route_id.clone(),
            node_id: route.source_node_id.clone(),
        }
    })?;
    let target = topology.nodes.get(&route.target_node_id).ok_or_else(|| {
        SidechainValidationError::MissingTargetNode {
            route_id: route.route_id.clone(),
            node_id: route.target_node_id.clone(),
        }
    })?;
    if route.source_node_id == route.target_node_id {
        return Err(SidechainValidationError::SelfFeedbackLoop {
            route_id: route.route_id.clone(),
            node_id: route.source_node_id.clone(),
        });
    }
    if !source.active {
        return Err(SidechainValidationError::InactiveSourceNode {
            route_id: route.route_id.clone(),
            node_id: route.source_node_id.clone(),
        });
    }
    if !target.active {
        return Err(SidechainValidationError::InactiveTargetNode {
            route_id: route.route_id.clone(),
            node_id: route.target_node_id.clone(),
        });
    }
    if source.sample_rate_hz != target.sample_rate_hz {
        return Err(SidechainValidationError::SampleRateMismatch {
            route_id: route.route_id.clone(),
            source_hz: source.sample_rate_hz,
            target_hz: target.sample_rate_hz,
        });
    }
    if source.max_block_frames != target.max_block_frames {
        return Err(SidechainValidationError::BlockSizeMismatch {
            route_id: route.route_id.clone(),
            source_frames: source.max_block_frames,
            target_frames: target.max_block_frames,
        });
    }
    if !is_tap_point_allowed(source.kind, route.tap_point) {
        return Err(SidechainValidationError::IncompatibleTapPoint {
            route_id: route.route_id.clone(),
            source_kind: source.kind,
            tap_point: route.tap_point,
        });
    }
    let effective_channel_count =
        compute_effective_channel_count(source.channel_count, route.channel_mode).ok_or_else(
            || SidechainValidationError::IncompatibleChannelMode {
                route_id: route.route_id.clone(),
                source_channels: source.channel_count,
                mode: route.channel_mode,
            },
        )?;
    if !route.trim_db.is_finite() || route.trim_db < MIN_TRIM_DB || route.trim_db > MAX_TRIM_DB {
        return Err(SidechainValidationError::InvalidTrimDb {
            route_id: route.route_id.clone(),
            trim_db: route.trim_db,
        });
    }
    if !route.lookahead_ms.is_finite()
        || route.lookahead_ms < MIN_LOOKAHEAD_MS
        || route.lookahead_ms > MAX_LOOKAHEAD_MS
    {
        return Err(SidechainValidationError::InvalidLookaheadMs {
            route_id: route.route_id.clone(),
            lookahead_ms: route.lookahead_ms,
        });
    }
    if route.filter_stages.len() > route.max_filter_stages {
        return Err(SidechainValidationError::ExcessFilterStages {
            route_id: route.route_id.clone(),
            count: route.filter_stages.len(),
            limit: route.max_filter_stages,
        });
    }

    let mut seen_stage_ids = BTreeSet::new();
    let mut enabled_filter_count = 0usize;
    let mut max_high_pass_hz: Option<f64> = None;
    let mut min_low_pass_hz: Option<f64> = None;
    let mut summary_parts = Vec::with_capacity(route.filter_stages.len());

    for stage in &route.filter_stages {
        validate_filter_stage(&route.route_id, stage, source.sample_rate_hz)?;
        if !seen_stage_ids.insert(stage.stage_id.clone()) {
            return Err(SidechainValidationError::DuplicateFilterStageId {
                route_id: route.route_id.clone(),
                stage_id: stage.stage_id.clone(),
            });
        }
        if stage.enabled && !matches!(stage.kind, KeyFilterKind::Bypass) {
            enabled_filter_count += 1;
            match stage.kind {
                KeyFilterKind::HighPass => {
                    max_high_pass_hz = Some(match max_high_pass_hz {
                        Some(prev) => prev.max(stage.cutoff_hz),
                        None => stage.cutoff_hz,
                    });
                }
                KeyFilterKind::LowPass => {
                    min_low_pass_hz = Some(match min_low_pass_hz {
                        Some(prev) => prev.min(stage.cutoff_hz),
                        None => stage.cutoff_hz,
                    });
                }
                _ => {}
            }
        }
        summary_parts.push(format_filter_stage_summary(stage));
    }

    if let (Some(hp), Some(lp)) = (max_high_pass_hz, min_low_pass_hz)
        && hp >= lp
    {
        return Err(SidechainValidationError::BandOrderingConflict {
            route_id: route.route_id.clone(),
            high_pass_hz: hp,
            low_pass_hz: lp,
        });
    }

    let lookahead_samples = compute_lookahead_samples(route.lookahead_ms, source.sample_rate_hz);
    let base_latency = if route.delay_comp_enabled {
        source.latency_samples.max(target.latency_samples)
    } else {
        source.latency_samples
    };
    let estimated_latency_samples = base_latency.saturating_add(lookahead_samples);
    let gain_linear = 10.0_f64.powf(route.trim_db / 20.0);
    let normalized_chain_summary = if summary_parts.is_empty() {
        "直通".to_owned()
    } else {
        summary_parts.join(" -> ")
    };

    Ok(SidechainRouteReport {
        route_id: route.route_id.clone(),
        effective_channel_count,
        enabled_filter_count,
        estimated_latency_samples,
        gain_linear,
        nyquist_hz: f64::from(source.sample_rate_hz) * 0.5,
        normalized_chain_summary,
    })
}

pub fn detect_routing_cycle(topology: &SidechainTopologySpec) -> Option<(String, Vec<String>)> {
    let mut adjacency: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for route in topology.routes.values() {
        adjacency
            .entry(route.source_node_id.clone())
            .or_default()
            .push((route.target_node_id.clone(), route.route_id.clone()));
    }

    let mut visited = BTreeSet::new();
    let mut active_stack = Vec::new();
    let mut active_set = BTreeSet::new();

    for start_node in adjacency.keys() {
        if visited.contains(start_node) {
            continue;
        }
        if let Some(cycle) = dfs_find_cycle(
            start_node,
            &adjacency,
            &mut visited,
            &mut active_stack,
            &mut active_set,
        ) {
            return Some(cycle);
        }
    }
    None
}

fn dfs_find_cycle(
    current: &str,
    adjacency: &BTreeMap<String, Vec<(String, String)>>,
    visited: &mut BTreeSet<String>,
    active_stack: &mut Vec<String>,
    active_set: &mut BTreeSet<String>,
) -> Option<(String, Vec<String>)> {
    visited.insert(current.to_owned());
    active_stack.push(current.to_owned());
    active_set.insert(current.to_owned());

    if let Some(edges) = adjacency.get(current) {
        for (next_node, route_id) in edges {
            if active_set.contains(next_node) {
                let mut cycle_path = Vec::new();
                if let Some(pos) = active_stack.iter().position(|n| n == next_node) {
                    cycle_path.extend_from_slice(&active_stack[pos..]);
                }
                cycle_path.push(next_node.clone());
                return Some((route_id.clone(), cycle_path));
            }
            if !visited.contains(next_node)
                && let Some(cycle) =
                    dfs_find_cycle(next_node, adjacency, visited, active_stack, active_set)
            {
                return Some(cycle);
            }
        }
    }

    active_stack.pop();
    active_set.remove(current);
    None
}

pub fn validate_topology(
    topology: &SidechainTopologySpec,
) -> Result<SidechainAuditSummary, SidechainValidationError> {
    for (key, node) in &topology.nodes {
        if key != &node.node_id {
            return Err(SidechainValidationError::NodeIdKeyMismatch {
                key: key.clone(),
                node_id: node.node_id.clone(),
            });
        }
        validate_node(node)?;
    }

    let mut route_reports = BTreeMap::new();
    let mut upstream_sources_by_target: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut first_audition_route: Option<String> = None;
    let mut max_latency_samples = 0u32;

    for (key, route) in &topology.routes {
        if key != &route.route_id {
            return Err(SidechainValidationError::RouteIdKeyMismatch {
                key: key.clone(),
                route_id: route.route_id.clone(),
            });
        }
        let report = validate_route(topology, route)?;
        if route.listen_audition {
            if let Some(first_id) = &first_audition_route {
                return Err(SidechainValidationError::MultipleAuditionRoutes {
                    first_route_id: first_id.clone(),
                    second_route_id: route.route_id.clone(),
                });
            }
            first_audition_route = Some(route.route_id.clone());
        }
        if report.estimated_latency_samples > max_latency_samples {
            max_latency_samples = report.estimated_latency_samples;
        }
        upstream_sources_by_target
            .entry(route.target_node_id.clone())
            .or_default()
            .insert(route.source_node_id.clone());
        route_reports.insert(route.route_id.clone(), report);
    }

    if let Some((route_id, cycle_path)) = detect_routing_cycle(topology) {
        return Err(SidechainValidationError::RoutingCycleDetected {
            route_id,
            cycle_path,
        });
    }

    let audition_route_count = usize::from(first_audition_route.is_some());
    let route_count = topology.routes.len();

    Ok(SidechainAuditSummary {
        node_count: topology.nodes.len(),
        route_count,
        active_route_count: route_reports.len(),
        audition_route_count,
        max_latency_samples,
        route_reports,
        upstream_sources_by_target,
    })
}

pub fn default_kick_ducking_route(
    route_id: &str,
    source_node_id: &str,
    target_node_id: &str,
) -> SidechainRouteSpec {
    SidechainRouteSpec {
        route_id: route_id.to_owned(),
        source_node_id: source_node_id.to_owned(),
        target_node_id: target_node_id.to_owned(),
        tap_point: SidechainTapPoint::PreFader,
        channel_mode: SidechainChannelMode::MonoSum,
        trim_db: 0.0,
        polarity_inverted: false,
        listen_audition: false,
        lookahead_ms: 2.0,
        delay_comp_enabled: true,
        max_filter_stages: DEFAULT_MAX_FILTER_STAGES,
        filter_stages: vec![
            KeyFilterStage {
                stage_id: "hpf_sub".to_owned(),
                kind: KeyFilterKind::HighPass,
                cutoff_hz: 60.0,
                q_factor: 0.707,
                gain_db: 0.0,
                slope: KeyFilterSlope::Slope12DbOct,
                enabled: true,
            },
            KeyFilterStage {
                stage_id: "lpf_body".to_owned(),
                kind: KeyFilterKind::LowPass,
                cutoff_hz: 180.0,
                q_factor: 0.707,
                gain_db: 0.0,
                slope: KeyFilterSlope::Slope24DbOct,
                enabled: true,
            },
        ],
    }
}

pub fn default_vocal_deess_key_route(
    route_id: &str,
    source_node_id: &str,
    target_node_id: &str,
) -> SidechainRouteSpec {
    SidechainRouteSpec {
        route_id: route_id.to_owned(),
        source_node_id: source_node_id.to_owned(),
        target_node_id: target_node_id.to_owned(),
        tap_point: SidechainTapPoint::PostInsert,
        channel_mode: SidechainChannelMode::MidOnly,
        trim_db: 3.0,
        polarity_inverted: false,
        listen_audition: false,
        lookahead_ms: 1.5,
        delay_comp_enabled: true,
        max_filter_stages: DEFAULT_MAX_FILTER_STAGES,
        filter_stages: vec![KeyFilterStage {
            stage_id: "bp_sibilance".to_owned(),
            kind: KeyFilterKind::BandPass,
            cutoff_hz: 6_500.0,
            q_factor: 2.2,
            gain_db: 0.0,
            slope: KeyFilterSlope::Slope12DbOct,
            enabled: true,
        }],
    }
}

#[cfg(test)]
mod tests;
