use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_SUPPORTED_CHANNELS: u16 = 32;
const MAX_REGISTRY_PLUGINS: usize = 512;
const MAX_REGISTRY_ROUTES: usize = 1024;
const MAX_AUDIT_HISTORY: usize = 256;
const MIN_SEND_GAIN_DB: f64 = -96.0;
const MAX_SEND_GAIN_DB: f64 = 24.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_BLOCK_SIZE: u32 = 65_536;
const MIN_FORMAT_VERSION: u32 = 1;
const SQRT_HALF: f64 = core::f64::consts::FRAC_1_SQRT_2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NegotiatorError {
    InvalidBusId {
        reason: String,
    },
    InvalidChannelCount {
        count: u16,
    },
    DuplicateChannelRole {
        role_label: String,
    },
    EmptyPluginId,
    EmptyPluginName,
    InvalidFormatVersion {
        version: u32,
    },
    DuplicateBusId {
        bus_id: String,
    },
    DuplicateBusIndex {
        bus_index: u16,
    },
    MissingMainBus {
        plugin_id: String,
    },
    EmptyLayoutCandidates {
        bus_id: String,
    },
    UnsupportedSidechainLayout {
        plugin_id: String,
        layout_label: String,
    },
    RouteCycleDetected {
        source_node_id: String,
        target_plugin_id: String,
    },
    EmptyRouteId,
    EmptySourceNodeId,
    TargetPluginNotFound {
        plugin_id: String,
    },
    RouteNotFound {
        route_id: String,
    },
    DuplicatePluginId {
        plugin_id: String,
    },
    DuplicateRouteId {
        route_id: String,
    },
    StrictModeRejected {
        route_id: String,
        reason: String,
    },
    LatencyBudgetExceeded {
        route_id: String,
        actual_samples: u32,
        budget_samples: u32,
    },
    GainOutOfRange {
        gain_db: String,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBlockSize {
        block_size: u32,
    },
    StateCapacityExceeded {
        resource: String,
        limit: usize,
    },
    ChannelIndexOutOfBounds {
        index: usize,
        available: usize,
    },
    FormatError {
        detail: String,
    },
}

impl fmt::Display for NegotiatorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBusId { reason } => write!(f, "侧链总线标识非法：{reason}"),
            Self::InvalidChannelCount { count } => {
                write!(
                    f,
                    "通道数量 {count} 超出允许范围（1..={MAX_SUPPORTED_CHANNELS}）"
                )
            }
            Self::DuplicateChannelRole { role_label } => {
                write!(f, "通道布局存在重复声道角色：{role_label}")
            }
            Self::EmptyPluginId => write!(f, "插件唯一标识不能为空"),
            Self::EmptyPluginName => write!(f, "插件显示名称不能为空"),
            Self::InvalidFormatVersion { version } => {
                write!(
                    f,
                    "插件总线规范版本号 {version} 无效，必须不小于 {MIN_FORMAT_VERSION}"
                )
            }
            Self::DuplicateBusId { bus_id } => write!(f, "插件总线标识重复：{bus_id}"),
            Self::DuplicateBusIndex { bus_index } => write!(f, "插件总线索引重复：{bus_index}"),
            Self::MissingMainBus { plugin_id } => {
                write!(f, "插件 {plugin_id} 缺少必需的主音频输入或主输出总线")
            }
            Self::EmptyLayoutCandidates { bus_id } => {
                write!(f, "总线 {bus_id} 未声明任何支持的候选通道布局")
            }
            Self::UnsupportedSidechainLayout {
                plugin_id,
                layout_label,
            } => write!(f, "插件 {plugin_id} 不支持侧链通道布局：{layout_label}"),
            Self::RouteCycleDetected {
                source_node_id,
                target_plugin_id,
            } => write!(
                f,
                "检测到侧链路由环路：{source_node_id} 指向 {target_plugin_id} 将形成闭环"
            ),
            Self::EmptyRouteId => write!(f, "侧链路由标识不能为空"),
            Self::EmptySourceNodeId => write!(f, "侧链源节点标识不能为空"),
            Self::TargetPluginNotFound { plugin_id } => {
                write!(f, "未找到目标插件实例：{plugin_id}")
            }
            Self::RouteNotFound { route_id } => write!(f, "未找到侧链路由记录：{route_id}"),
            Self::DuplicatePluginId { plugin_id } => {
                write!(f, "插件实例标识已存在，禁止重复注册：{plugin_id}")
            }
            Self::DuplicateRouteId { route_id } => {
                write!(f, "侧链路由标识已存在，禁止重复提交：{route_id}")
            }
            Self::StrictModeRejected { route_id, reason } => {
                write!(f, "严格模式下拒绝侧链路由 {route_id}：{reason}")
            }
            Self::LatencyBudgetExceeded {
                route_id,
                actual_samples,
                budget_samples,
            } => write!(
                f,
                "侧链路由 {route_id} 补偿延迟 {actual_samples} 采样点超出预算上限 {budget_samples} 采样点"
            ),
            Self::GainOutOfRange { gain_db } => {
                write!(
                    f,
                    "侧链馈送增益 {gain_db} dB 超出安全范围（{MIN_SEND_GAIN_DB}..={MAX_SEND_GAIN_DB} dB）"
                )
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 无效，允许范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz"
                )
            }
            Self::InvalidBlockSize { block_size } => {
                write!(
                    f,
                    "缓冲块大小 {block_size} 无效，允许范围为 1..={MAX_BLOCK_SIZE}"
                )
            }
            Self::StateCapacityExceeded { resource, limit } => {
                write!(f, "资源 {resource} 数量已达到容量上限（{limit}）")
            }
            Self::ChannelIndexOutOfBounds { index, available } => {
                write!(f, "通道索引 {index} 越界，当前缓冲仅有 {available} 个通道")
            }
            Self::FormatError { detail } => write!(f, "规范格式校验失败：{detail}"),
        }
    }
}

impl std::error::Error for NegotiatorError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelRole {
    Mono,
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    TopFrontLeft,
    TopFrontRight,
    TopRearLeft,
    TopRearRight,
    SideLeft,
    SideRight,
    Aux(u16),
}

impl ChannelRole {
    pub fn label_zh(&self) -> String {
        match self {
            Self::Mono => "单声道(M)".to_string(),
            Self::Left => "左前(L)".to_string(),
            Self::Right => "右前(R)".to_string(),
            Self::Center => "中置(C)".to_string(),
            Self::Lfe => "低频效果(LFE)".to_string(),
            Self::LeftSurround => "左环绕(Ls)".to_string(),
            Self::RightSurround => "右环绕(Rs)".to_string(),
            Self::LeftRear => "左后环绕(Lrs)".to_string(),
            Self::RightRear => "右后环绕(Rrs)".to_string(),
            Self::TopFrontLeft => "顶部左前(Tfl)".to_string(),
            Self::TopFrontRight => "顶部右前(Tfr)".to_string(),
            Self::TopRearLeft => "顶部左后(Trl)".to_string(),
            Self::TopRearRight => "顶部右后(Trr)".to_string(),
            Self::SideLeft => "左侧(Sl)".to_string(),
            Self::SideRight => "右侧(Sr)".to_string(),
            Self::Aux(idx) => format!("辅助通道({idx})"),
        }
    }

    pub fn is_lfe(&self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn role_code(&self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Left => 2,
            Self::Right => 3,
            Self::Center => 4,
            Self::Lfe => 5,
            Self::LeftSurround => 6,
            Self::RightSurround => 7,
            Self::LeftRear => 8,
            Self::RightRear => 9,
            Self::TopFrontLeft => 10,
            Self::TopFrontRight => 11,
            Self::TopRearLeft => 12,
            Self::TopRearRight => 13,
            Self::SideLeft => 14,
            Self::SideRight => 15,
            Self::Aux(idx) => 1000u16.saturating_add(*idx),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerLayout {
    Disabled,
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround50,
    Surround51,
    Surround71,
    Atmos712,
    Atmos714,
    Custom(Vec<ChannelRole>),
}

impl SpeakerLayout {
    pub fn roles(&self) -> Vec<ChannelRole> {
        match self {
            Self::Disabled => Vec::new(),
            Self::Mono => vec![ChannelRole::Mono],
            Self::Stereo => vec![ChannelRole::Left, ChannelRole::Right],
            Self::Lcr => vec![ChannelRole::Left, ChannelRole::Right, ChannelRole::Center],
            Self::Quad => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround50 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround51 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
            ],
            Self::Surround71 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
            ],
            Self::Atmos712 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
            ],
            Self::Atmos714 => vec![
                ChannelRole::Left,
                ChannelRole::Right,
                ChannelRole::Center,
                ChannelRole::Lfe,
                ChannelRole::LeftSurround,
                ChannelRole::RightSurround,
                ChannelRole::LeftRear,
                ChannelRole::RightRear,
                ChannelRole::TopFrontLeft,
                ChannelRole::TopFrontRight,
                ChannelRole::TopRearLeft,
                ChannelRole::TopRearRight,
            ],
            Self::Custom(list) => list.clone(),
        }
    }

    pub fn channel_count(&self) -> u16 {
        let len = match self {
            Self::Disabled => 0,
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround50 => 5,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Custom(list) => list.len(),
        };
        u16::try_from(len).unwrap_or(MAX_SUPPORTED_CHANNELS)
    }

    pub fn is_enabled(&self) -> bool {
        !matches!(self, Self::Disabled)
    }

    pub fn is_surround(&self) -> bool {
        self.channel_count() >= 4
    }

    pub fn is_spatial(&self) -> bool {
        matches!(self, Self::Atmos712 | Self::Atmos714)
            || self.roles().iter().any(|r| {
                matches!(
                    r,
                    ChannelRole::TopFrontLeft
                        | ChannelRole::TopFrontRight
                        | ChannelRole::TopRearLeft
                        | ChannelRole::TopRearRight
                )
            })
    }

    pub fn label_zh(&self) -> String {
        match self {
            Self::Disabled => "已禁用(0声道)".to_string(),
            Self::Mono => "单声道(1.0)".to_string(),
            Self::Stereo => "立体声(2.0)".to_string(),
            Self::Lcr => "左中右(3.0)".to_string(),
            Self::Quad => "四声道(4.0)".to_string(),
            Self::Surround50 => "环绕声(5.0)".to_string(),
            Self::Surround51 => "环绕声(5.1)".to_string(),
            Self::Surround71 => "环绕声(7.1)".to_string(),
            Self::Atmos712 => "空间音频(7.1.2)".to_string(),
            Self::Atmos714 => "空间音频(7.1.4)".to_string(),
            Self::Custom(list) => format!("自定义布局({}声道)", list.len()),
        }
    }

    pub fn validate(&self) -> Result<(), NegotiatorError> {
        if matches!(self, Self::Disabled) {
            return Ok(());
        }
        let roles = self.roles();
        if roles.is_empty() || roles.len() > usize::from(MAX_SUPPORTED_CHANNELS) {
            return Err(NegotiatorError::InvalidChannelCount {
                count: u16::try_from(roles.len()).unwrap_or(u16::MAX),
            });
        }
        let mut seen = BTreeSet::new();
        for role in roles {
            if !seen.insert(role) {
                return Err(NegotiatorError::DuplicateChannelRole {
                    role_label: role.label_zh(),
                });
            }
        }
        Ok(())
    }

    pub fn structurally_equivalent(&self, other: &Self) -> bool {
        self.roles() == other.roles()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelMatrixKind {
    Identity,
    MonoToStereoDuplicate,
    StereoToMonoSum,
    UpMixPadZero,
    DownMixItu775,
    DownMixFoldToMono,
    SilentZero,
}

impl ChannelMatrixKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Identity => "直通映射",
            Self::MonoToStereoDuplicate => "单声道复制至立体声",
            Self::StereoToMonoSum => "立体声等功率下混至单声道",
            Self::UpMixPadZero => "升混补零适配",
            Self::DownMixItu775 => "ITU-775环绕下混",
            Self::DownMixFoldToMono => "多声道折叠至单声道键控",
            Self::SilentZero => "静默全零回退",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelMapEntry {
    pub source_index: Option<usize>,
    pub target_index: usize,
    pub gain_linear: f64,
    pub source_role: Option<ChannelRole>,
    pub target_role: ChannelRole,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChannelConversionPlan {
    pub kind: ChannelMatrixKind,
    pub source_layout: SpeakerLayout,
    pub target_layout: SpeakerLayout,
    pub entries: Vec<ChannelMapEntry>,
    pub energy_preservation_bps: u16,
    pub drops_lfe: bool,
    pub uses_zero_fill: bool,
    pub summary_zh: String,
}

impl ChannelConversionPlan {
    pub fn is_lossless(&self) -> bool {
        matches!(self.kind, ChannelMatrixKind::Identity)
            && !self.drops_lfe
            && !self.uses_zero_fill
            && self.energy_preservation_bps == 10_000
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnit,
    Lv2,
    Internal,
}

impl PluginFormat {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::AudioUnit => "AudioUnit",
            Self::Lv2 => "LV2",
            Self::Internal => "内置插件",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusPurpose {
    Main,
    Sidechain,
    Aux,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusCapability {
    pub bus_id: String,
    pub bus_index: u16,
    pub direction: BusDirection,
    pub purpose: BusPurpose,
    pub default_layout: SpeakerLayout,
    pub supported_layouts: Vec<SpeakerLayout>,
    pub optional: bool,
    pub requires_activation: bool,
    pub supports_dynamic_resize: bool,
    pub max_channels: u16,
}

impl BusCapability {
    pub fn validate(&self) -> Result<(), NegotiatorError> {
        validate_identifier(&self.bus_id, true)?;
        self.default_layout.validate()?;
        if self.supported_layouts.is_empty() {
            return Err(NegotiatorError::EmptyLayoutCandidates {
                bus_id: self.bus_id.clone(),
            });
        }
        if self.max_channels == 0 || self.max_channels > MAX_SUPPORTED_CHANNELS {
            return Err(NegotiatorError::InvalidChannelCount {
                count: self.max_channels,
            });
        }
        for layout in &self.supported_layouts {
            layout.validate()?;
            if layout.channel_count() > self.max_channels {
                return Err(NegotiatorError::FormatError {
                    detail: format!(
                        "总线 {} 声明的候选布局 {} 通道数超过上限 {}",
                        self.bus_id,
                        layout.label_zh(),
                        self.max_channels
                    ),
                });
            }
        }
        if self.default_layout.is_enabled()
            && self.default_layout.channel_count() > self.max_channels
        {
            return Err(NegotiatorError::FormatError {
                detail: format!(
                    "总线 {} 默认布局 {} 通道数超过上限 {}",
                    self.bus_id,
                    self.default_layout.label_zh(),
                    self.max_channels
                ),
            });
        }
        Ok(())
    }

    pub fn supports_layout(&self, layout: &SpeakerLayout) -> bool {
        self.supported_layouts
            .iter()
            .any(|candidate| candidate.structurally_equivalent(layout))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginBusManifest {
    pub plugin_id: String,
    pub plugin_name: String,
    pub format: PluginFormat,
    pub spec_version: u32,
    pub buses: Vec<BusCapability>,
    pub supports_independent_sidechain_layout: bool,
    pub prefers_mono_key_input: bool,
    pub reported_sidechain_latency_samples: u32,
}

impl PluginBusManifest {
    pub fn validate(&self) -> Result<(), NegotiatorError> {
        if self.plugin_id.trim().is_empty() {
            return Err(NegotiatorError::EmptyPluginId);
        }
        if self.plugin_name.trim().is_empty() {
            return Err(NegotiatorError::EmptyPluginName);
        }
        if self.spec_version < MIN_FORMAT_VERSION {
            return Err(NegotiatorError::InvalidFormatVersion {
                version: self.spec_version,
            });
        }
        let mut bus_ids = BTreeSet::new();
        let mut dir_indices = BTreeSet::new();
        let mut has_main_input = false;
        let mut has_main_output = false;
        for bus in &self.buses {
            bus.validate()?;
            if !bus_ids.insert(bus.bus_id.clone()) {
                return Err(NegotiatorError::DuplicateBusId {
                    bus_id: bus.bus_id.clone(),
                });
            }
            if !dir_indices.insert((bus.direction, bus.bus_index)) {
                return Err(NegotiatorError::DuplicateBusIndex {
                    bus_index: bus.bus_index,
                });
            }
            if bus.purpose == BusPurpose::Main && bus.direction == BusDirection::Input {
                has_main_input = true;
            }
            if bus.purpose == BusPurpose::Main && bus.direction == BusDirection::Output {
                has_main_output = true;
            }
        }
        if !has_main_input || !has_main_output {
            return Err(NegotiatorError::MissingMainBus {
                plugin_id: self.plugin_id.clone(),
            });
        }
        Ok(())
    }

    pub fn sidechain_input_buses(&self) -> Vec<&BusCapability> {
        self.buses
            .iter()
            .filter(|b| b.direction == BusDirection::Input && b.purpose == BusPurpose::Sidechain)
            .collect()
    }

    pub fn main_input_layout(&self) -> Option<&SpeakerLayout> {
        self.buses
            .iter()
            .find(|b| b.direction == BusDirection::Input && b.purpose == BusPurpose::Main)
            .map(|b| &b.default_layout)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackPolicy {
    StrictReject,
    AllowChannelConversion,
    AllowSilentBypass,
    PreferMonoKey,
    AutoBestFit,
}

impl FallbackPolicy {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::StrictReject => "严格精确匹配",
            Self::AllowChannelConversion => "允许通道转换",
            Self::AllowSilentBypass => "允许静默回退",
            Self::PreferMonoKey => "优先单声道键控",
            Self::AutoBestFit => "自动最优协商",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NegotiationOutcomeKind {
    ExactMatch,
    MatchedAlternateLayout,
    ConvertedWithDownmix,
    ConvertedWithUpmixOrPad,
    FallbackMonoKey,
    FallbackSilentDetached,
}

impl NegotiationOutcomeKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::ExactMatch => "精确匹配",
            Self::MatchedAlternateLayout => "备选布局匹配",
            Self::ConvertedWithDownmix => "下混转换适配",
            Self::ConvertedWithUpmixOrPad => "升混补零适配",
            Self::FallbackMonoKey => "单声道键控回退",
            Self::FallbackSilentDetached => "静默分离回退",
        }
    }

    pub fn is_degraded(&self) -> bool {
        matches!(
            self,
            Self::ConvertedWithDownmix
                | Self::ConvertedWithUpmixOrPad
                | Self::FallbackMonoKey
                | Self::FallbackSilentDetached
        )
    }

    pub fn is_silent(&self) -> bool {
        matches!(self, Self::FallbackSilentDetached)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Degraded,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationDiagnostic {
    pub severity: DiagnosticSeverity,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainSourceKind {
    TrackPostFader,
    TrackPreFader,
    TrackPreFx,
    AuxBusSend,
    ExternalInput,
    InternalKeySource,
    Disconnected,
}

impl SidechainSourceKind {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::TrackPostFader => "轨道推子后",
            Self::TrackPreFader => "轨道推子前",
            Self::TrackPreFx => "轨道效果前",
            Self::AuxBusSend => "辅助总线发送",
            Self::ExternalInput => "外部硬件输入",
            Self::InternalKeySource => "内部键控信号",
            Self::Disconnected => "未连接",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidechainRouteRequest {
    pub route_id: String,
    pub source_node_id: String,
    pub target_plugin_id: String,
    pub target_bus_id: Option<String>,
    pub source_kind: SidechainSourceKind,
    pub source_layout: SpeakerLayout,
    pub preferred_bus_layout: Option<SpeakerLayout>,
    pub send_gain_db: f64,
    pub enabled: bool,
    pub sample_rate_hz: u32,
    pub max_block_size: u32,
    pub policy: FallbackPolicy,
    pub max_latency_budget_samples: u32,
    pub allow_auto_activate_bus: bool,
}

impl SidechainRouteRequest {
    pub fn validate(&self) -> Result<(), NegotiatorError> {
        if self.route_id.trim().is_empty() {
            return Err(NegotiatorError::EmptyRouteId);
        }
        if self.source_node_id.trim().is_empty() {
            return Err(NegotiatorError::EmptySourceNodeId);
        }
        if let Some(bus_id) = &self.target_bus_id {
            validate_identifier(bus_id, true)?;
        }
        self.source_layout.validate()?;
        if let Some(preferred) = &self.preferred_bus_layout {
            preferred.validate()?;
        }
        if !self.send_gain_db.is_finite()
            || self.send_gain_db < MIN_SEND_GAIN_DB
            || self.send_gain_db > MAX_SEND_GAIN_DB
        {
            return Err(NegotiatorError::GainOutOfRange {
                gain_db: format!("{:.2}", self.send_gain_db),
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(NegotiatorError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.max_block_size == 0 || self.max_block_size > MAX_BLOCK_SIZE {
            return Err(NegotiatorError::InvalidBlockSize {
                block_size: self.max_block_size,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NegotiatedSidechainRoute {
    pub route_id: String,
    pub source_node_id: String,
    pub target_plugin_id: String,
    pub selected_bus_id: Option<String>,
    pub selected_bus_index: Option<u16>,
    pub outcome: NegotiationOutcomeKind,
    pub source_layout: SpeakerLayout,
    pub negotiated_layout: SpeakerLayout,
    pub conversion: ChannelConversionPlan,
    pub bus_activated: bool,
    pub silent_buffer_active: bool,
    pub applied_gain_linear: f64,
    pub effective_latency_samples: u32,
    pub compatibility_score_bps: u16,
    pub diagnostics: Vec<NegotiationDiagnostic>,
    pub digest_fnv1a64: u64,
}

impl NegotiatedSidechainRoute {
    pub fn render_summary_zh(&self) -> String {
        let bus_text = self.selected_bus_id.as_deref().unwrap_or("无可用侧链总线");
        format!(
            "路由[{}]：{} -> {}({})，结果={}，源布局={}，目标布局={}，矩阵={}，兼容评分={} bps，静音回退={}，延迟={}采样，指纹={:016x}",
            self.route_id,
            self.source_node_id,
            self.target_plugin_id,
            bus_text,
            self.outcome.label_zh(),
            self.source_layout.label_zh(),
            self.negotiated_layout.label_zh(),
            self.conversion.kind.label_zh(),
            self.compatibility_score_bps,
            if self.silent_buffer_active {
                "是"
            } else {
                "否"
            },
            self.effective_latency_samples,
            self.digest_fnv1a64,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditLogEntry {
    pub sequence: u64,
    pub route_id: String,
    pub outcome: NegotiationOutcomeKind,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegistryAuditReport {
    pub plugin_count: usize,
    pub route_count: usize,
    pub exact_match_count: usize,
    pub alternate_match_count: usize,
    pub converted_count: usize,
    pub silent_fallback_count: usize,
    pub max_effective_latency_samples: u32,
    pub health_score_bps: u16,
    pub state_digest_fnv1a64: u64,
    pub warnings_zh: Vec<String>,
}

impl RegistryAuditReport {
    pub fn render_zh(&self) -> String {
        format!(
            "侧链协商审计：插件={}，路由={}，精确={}，备选={}，转换={}，静默回退={}，最大延迟={}采样，健康分={} bps，指纹={:016x}",
            self.plugin_count,
            self.route_count,
            self.exact_match_count,
            self.alternate_match_count,
            self.converted_count,
            self.silent_fallback_count,
            self.max_effective_latency_samples,
            self.health_score_bps,
            self.state_digest_fnv1a64,
        )
    }
}

#[derive(Debug, Clone)]
pub struct SidechainNegotiatorRegistry {
    plugins: BTreeMap<String, PluginBusManifest>,
    routes: BTreeMap<String, NegotiatedSidechainRoute>,
    route_requests: BTreeMap<String, SidechainRouteRequest>,
    audit_log: Vec<AuditLogEntry>,
    next_sequence: u64,
}

impl Default for SidechainNegotiatorRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl SidechainNegotiatorRegistry {
    pub fn new() -> Self {
        Self {
            plugins: BTreeMap::new(),
            routes: BTreeMap::new(),
            route_requests: BTreeMap::new(),
            audit_log: Vec::new(),
            next_sequence: 1,
        }
    }

    pub fn register_plugin(&mut self, manifest: PluginBusManifest) -> Result<(), NegotiatorError> {
        manifest.validate()?;
        if self.plugins.contains_key(&manifest.plugin_id) {
            return Err(NegotiatorError::DuplicatePluginId {
                plugin_id: manifest.plugin_id,
            });
        }
        if self.plugins.len() >= MAX_REGISTRY_PLUGINS {
            return Err(NegotiatorError::StateCapacityExceeded {
                resource: "插件注册表".to_string(),
                limit: MAX_REGISTRY_PLUGINS,
            });
        }
        self.plugins.insert(manifest.plugin_id.clone(), manifest);
        Ok(())
    }

    pub fn get_plugin(&self, plugin_id: &str) -> Option<&PluginBusManifest> {
        self.plugins.get(plugin_id)
    }

    pub fn get_route(&self, route_id: &str) -> Option<&NegotiatedSidechainRoute> {
        self.routes.get(route_id)
    }

    pub fn audit_log(&self) -> &[AuditLogEntry] {
        &self.audit_log
    }

    pub fn commit_route(
        &mut self,
        request: SidechainRouteRequest,
    ) -> Result<NegotiatedSidechainRoute, NegotiatorError> {
        request.validate()?;
        if self.routes.contains_key(&request.route_id) {
            return Err(NegotiatorError::DuplicateRouteId {
                route_id: request.route_id,
            });
        }
        if self.routes.len() >= MAX_REGISTRY_ROUTES {
            return Err(NegotiatorError::StateCapacityExceeded {
                resource: "侧链路由表".to_string(),
                limit: MAX_REGISTRY_ROUTES,
            });
        }
        let manifest = self.plugins.get(&request.target_plugin_id).ok_or_else(|| {
            NegotiatorError::TargetPluginNotFound {
                plugin_id: request.target_plugin_id.clone(),
            }
        })?;
        if self.would_introduce_cycle(&request.source_node_id, &request.target_plugin_id) {
            return Err(NegotiatorError::RouteCycleDetected {
                source_node_id: request.source_node_id,
                target_plugin_id: request.target_plugin_id,
            });
        }
        let negotiated = negotiate_sidechain_route(manifest, &request)?;
        self.push_audit(&negotiated);
        self.route_requests
            .insert(request.route_id.clone(), request);
        self.routes
            .insert(negotiated.route_id.clone(), negotiated.clone());
        Ok(negotiated)
    }

    pub fn disconnect_route(
        &mut self,
        route_id: &str,
    ) -> Result<NegotiatedSidechainRoute, NegotiatorError> {
        self.route_requests.remove(route_id);
        self.routes
            .remove(route_id)
            .ok_or_else(|| NegotiatorError::RouteNotFound {
                route_id: route_id.to_string(),
            })
    }

    pub fn renegotiate_source_layout(
        &mut self,
        source_node_id: &str,
        new_layout: SpeakerLayout,
    ) -> Result<Vec<NegotiatedSidechainRoute>, NegotiatorError> {
        new_layout.validate()?;
        let affected_ids: Vec<String> = self
            .route_requests
            .iter()
            .filter(|(_, req)| req.source_node_id == source_node_id)
            .map(|(id, _)| id.clone())
            .collect();
        let mut updated = Vec::new();
        for route_id in affected_ids {
            if let Some(req) = self.route_requests.get_mut(&route_id) {
                let mut candidate_req = req.clone();
                candidate_req.source_layout = new_layout.clone();
                let manifest = self
                    .plugins
                    .get(&candidate_req.target_plugin_id)
                    .ok_or_else(|| NegotiatorError::TargetPluginNotFound {
                        plugin_id: candidate_req.target_plugin_id.clone(),
                    })?;
                let negotiated = negotiate_sidechain_route(manifest, &candidate_req)?;
                *req = candidate_req;
                self.push_audit(&negotiated);
                self.routes.insert(route_id.clone(), negotiated.clone());
                updated.push(negotiated);
            }
        }
        Ok(updated)
    }

    pub fn audit_report(&self) -> RegistryAuditReport {
        let mut exact_match_count = 0usize;
        let mut alternate_match_count = 0usize;
        let mut converted_count = 0usize;
        let mut silent_fallback_count = 0usize;
        let mut max_effective_latency_samples = 0u32;
        let mut warnings_zh = Vec::new();
        let mut hasher = Fnv1a64::new();

        for (id, manifest) in &self.plugins {
            hasher.write_str(id);
            hasher.write_u32(manifest.spec_version);
            hasher.write_u32(manifest.reported_sidechain_latency_samples);
        }

        for (route_id, route) in &self.routes {
            hasher.write_str(route_id);
            hasher.write_u64(route.digest_fnv1a64);
            if route.effective_latency_samples > max_effective_latency_samples {
                max_effective_latency_samples = route.effective_latency_samples;
            }
            match route.outcome {
                NegotiationOutcomeKind::ExactMatch => exact_match_count += 1,
                NegotiationOutcomeKind::MatchedAlternateLayout => alternate_match_count += 1,
                NegotiationOutcomeKind::ConvertedWithDownmix
                | NegotiationOutcomeKind::ConvertedWithUpmixOrPad
                | NegotiationOutcomeKind::FallbackMonoKey => {
                    converted_count += 1;
                    warnings_zh.push(format!(
                        "路由 {} 发生通道降级或转换（{}）",
                        route.route_id,
                        route.outcome.label_zh()
                    ));
                }
                NegotiationOutcomeKind::FallbackSilentDetached => {
                    silent_fallback_count += 1;
                    warnings_zh.push(format!("路由 {} 已静默回退为空输入缓冲", route.route_id));
                }
            }
        }

        let health_score_bps = if self.routes.is_empty() {
            10_000
        } else {
            let total_score: u64 = self
                .routes
                .values()
                .map(|r| u64::from(r.compatibility_score_bps))
                .sum();
            let avg = total_score / (self.routes.len() as u64);
            u16::try_from(avg.min(10_000)).unwrap_or(10_000)
        };

        RegistryAuditReport {
            plugin_count: self.plugins.len(),
            route_count: self.routes.len(),
            exact_match_count,
            alternate_match_count,
            converted_count,
            silent_fallback_count,
            max_effective_latency_samples,
            health_score_bps,
            state_digest_fnv1a64: hasher.finish(),
            warnings_zh,
        }
    }

    fn would_introduce_cycle(&self, source_node_id: &str, target_plugin_id: &str) -> bool {
        if source_node_id == target_plugin_id {
            return true;
        }
        let mut adjacency: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
        for route in self.routes.values() {
            if !route.silent_buffer_active {
                adjacency
                    .entry(route.source_node_id.as_str())
                    .or_default()
                    .push(route.target_plugin_id.as_str());
            }
        }
        let mut stack = vec![target_plugin_id];
        let mut visited = BTreeSet::new();
        while let Some(current) = stack.pop() {
            if current == source_node_id {
                return true;
            }
            if !visited.insert(current) {
                continue;
            }
            if let Some(neighbors) = adjacency.get(current) {
                for next in neighbors {
                    stack.push(*next);
                }
            }
        }
        false
    }

    fn push_audit(&mut self, route: &NegotiatedSidechainRoute) {
        if self.audit_log.len() >= MAX_AUDIT_HISTORY {
            self.audit_log.remove(0);
        }
        self.audit_log.push(AuditLogEntry {
            sequence: self.next_sequence,
            route_id: route.route_id.clone(),
            outcome: route.outcome,
            message_zh: route.render_summary_zh(),
        });
        self.next_sequence = self.next_sequence.saturating_add(1);
    }
}

pub fn negotiate_sidechain_route(
    manifest: &PluginBusManifest,
    request: &SidechainRouteRequest,
) -> Result<NegotiatedSidechainRoute, NegotiatorError> {
    manifest.validate()?;
    request.validate()?;

    let gain_linear = if request.enabled {
        db_to_linear_clamped(request.send_gain_db)
    } else {
        0.0
    };

    if request.source_kind == SidechainSourceKind::Disconnected
        || !request.source_layout.is_enabled()
        || !request.enabled
    {
        return build_silent_fallback_result(
            manifest,
            request,
            None,
            "侧链源未连接、已禁用或为空布局，已启用静默全零输入缓冲".to_string(),
            "SC_SILENT_SOURCE_INACTIVE",
        );
    }

    let sidechain_buses = manifest.sidechain_input_buses();
    let candidate_bus = select_target_bus(&sidechain_buses, request.target_bus_id.as_deref());

    let Some(bus) = candidate_bus else {
        return handle_missing_sidechain_bus(manifest, request);
    };

    let effective_latency = manifest.reported_sidechain_latency_samples;
    if request.max_latency_budget_samples > 0
        && effective_latency > request.max_latency_budget_samples
    {
        if matches!(
            request.policy,
            FallbackPolicy::AllowSilentBypass | FallbackPolicy::AutoBestFit
        ) {
            return build_silent_fallback_result(
                manifest,
                request,
                Some(bus),
                format!(
                    "插件 {} 侧链补偿延迟 {effective_latency} 超过预算 {}，已安全回退为静默输入",
                    manifest.plugin_id, request.max_latency_budget_samples
                ),
                "SC_SILENT_LATENCY_OVERFLOW",
            );
        }
        return Err(NegotiatorError::LatencyBudgetExceeded {
            route_id: request.route_id.clone(),
            actual_samples: effective_latency,
            budget_samples: request.max_latency_budget_samples,
        });
    }

    let bus_activated = if bus.requires_activation {
        if !request.allow_auto_activate_bus {
            if matches!(request.policy, FallbackPolicy::StrictReject) {
                return Err(NegotiatorError::StrictModeRejected {
                    route_id: request.route_id.clone(),
                    reason: format!("总线 {} 需要自动激活但请求已禁止", bus.bus_id),
                });
            }
            return build_silent_fallback_result(
                manifest,
                request,
                Some(bus),
                format!("总线 {} 未获允许自动激活，已静默旁路", bus.bus_id),
                "SC_SILENT_ACTIVATION_DENIED",
            );
        }
        true
    } else {
        true
    };

    let desired_layout = request
        .preferred_bus_layout
        .as_ref()
        .unwrap_or(&request.source_layout);

    if request.policy == FallbackPolicy::StrictReject {
        if !bus.supports_layout(desired_layout) {
            return Err(NegotiatorError::UnsupportedSidechainLayout {
                plugin_id: manifest.plugin_id.clone(),
                layout_label: desired_layout.label_zh(),
            });
        }
        if !request
            .source_layout
            .structurally_equivalent(desired_layout)
        {
            return Err(NegotiatorError::StrictModeRejected {
                route_id: request.route_id.clone(),
                reason: format!(
                    "源布局 {} 与目标布局 {} 不完全一致",
                    request.source_layout.label_zh(),
                    desired_layout.label_zh()
                ),
            });
        }
        if !manifest.supports_independent_sidechain_layout
            && let Some(main_layout) = manifest.main_input_layout()
            && !main_layout.structurally_equivalent(desired_layout)
        {
            return Err(NegotiatorError::StrictModeRejected {
                route_id: request.route_id.clone(),
                reason: format!(
                    "插件不支持独立侧链布局，必须与主总线 {} 保持一致",
                    main_layout.label_zh()
                ),
            });
        }
    }

    let chosen_layout = choose_best_bus_layout(manifest, bus, request, desired_layout);
    let Some(target_layout) = chosen_layout else {
        return handle_incompatible_layout(manifest, bus, request);
    };

    let mut diagnostics = Vec::new();
    let conversion =
        build_channel_conversion_plan(&request.source_layout, &target_layout, request.policy)?;

    let outcome = classify_outcome(
        &request.source_layout,
        &target_layout,
        &bus.default_layout,
        &conversion,
        request.policy,
        manifest.prefers_mono_key_input,
    );

    if bus.requires_activation && bus_activated {
        diagnostics.push(NegotiationDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: "SC_BUS_AUTO_ACTIVATED".to_string(),
            message_zh: format!(
                "已自动激活插件 {} 的侧链总线 {}",
                manifest.plugin_id, bus.bus_id
            ),
        });
    }

    if outcome == NegotiationOutcomeKind::MatchedAlternateLayout {
        diagnostics.push(NegotiationDiagnostic {
            severity: DiagnosticSeverity::Info,
            code: "SC_ALT_LAYOUT_SELECTED".to_string(),
            message_zh: format!(
                "已从备选清单选中布局 {}（默认布局为 {}）",
                target_layout.label_zh(),
                bus.default_layout.label_zh()
            ),
        });
    }

    if outcome.is_degraded() {
        diagnostics.push(NegotiationDiagnostic {
            severity: DiagnosticSeverity::Degraded,
            code: "SC_CONVERSION_APPLIED".to_string(),
            message_zh: format!("已启用通道适配：{}", conversion.summary_zh),
        });
    }

    if conversion.drops_lfe {
        diagnostics.push(NegotiationDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "SC_LFE_DROPPED".to_string(),
            message_zh: "目标侧链布局不包含低频效果(LFE)声道，已按规范忽略 LFE".to_string(),
        });
    }

    if !manifest.supports_independent_sidechain_layout
        && let Some(main_layout) = manifest.main_input_layout()
        && !main_layout.structurally_equivalent(&target_layout)
    {
        diagnostics.push(NegotiationDiagnostic {
            severity: DiagnosticSeverity::Warning,
            code: "SC_INDEPENDENT_CONSTRAINT".to_string(),
            message_zh: format!(
                "插件声明不支持独立侧链布局，当前侧链 {} 与主总线 {} 不同步",
                target_layout.label_zh(),
                main_layout.label_zh()
            ),
        });
    }

    let score = compute_compatibility_score_bps(outcome, &conversion, effective_latency);
    let digest = compute_route_digest(
        &request.route_id,
        &request.source_node_id,
        &manifest.plugin_id,
        Some(&bus.bus_id),
        outcome,
        &request.source_layout,
        &target_layout,
        false,
        effective_latency,
        score,
    );

    Ok(NegotiatedSidechainRoute {
        route_id: request.route_id.clone(),
        source_node_id: request.source_node_id.clone(),
        target_plugin_id: manifest.plugin_id.clone(),
        selected_bus_id: Some(bus.bus_id.clone()),
        selected_bus_index: Some(bus.bus_index),
        outcome,
        source_layout: request.source_layout.clone(),
        negotiated_layout: target_layout,
        conversion,
        bus_activated,
        silent_buffer_active: false,
        applied_gain_linear: gain_linear,
        effective_latency_samples: effective_latency,
        compatibility_score_bps: score,
        diagnostics,
        digest_fnv1a64: digest,
    })
}

pub fn build_channel_conversion_plan(
    source: &SpeakerLayout,
    target: &SpeakerLayout,
    policy: FallbackPolicy,
) -> Result<ChannelConversionPlan, NegotiatorError> {
    source.validate()?;
    target.validate()?;

    if !source.is_enabled() || !target.is_enabled() {
        let entries = target
            .roles()
            .into_iter()
            .enumerate()
            .map(|(target_index, target_role)| ChannelMapEntry {
                source_index: None,
                target_index,
                gain_linear: 0.0,
                source_role: None,
                target_role,
            })
            .collect();
        return Ok(ChannelConversionPlan {
            kind: ChannelMatrixKind::SilentZero,
            source_layout: source.clone(),
            target_layout: target.clone(),
            entries,
            energy_preservation_bps: 0,
            drops_lfe: false,
            uses_zero_fill: target.is_enabled(),
            summary_zh: "源或目标布局禁用，输出静默全零缓冲".to_string(),
        });
    }

    if source.structurally_equivalent(target) {
        let entries = source
            .roles()
            .into_iter()
            .enumerate()
            .map(|(idx, role)| ChannelMapEntry {
                source_index: Some(idx),
                target_index: idx,
                gain_linear: 1.0,
                source_role: Some(role),
                target_role: role,
            })
            .collect();
        return Ok(ChannelConversionPlan {
            kind: ChannelMatrixKind::Identity,
            source_layout: source.clone(),
            target_layout: target.clone(),
            entries,
            energy_preservation_bps: 10_000,
            drops_lfe: false,
            uses_zero_fill: false,
            summary_zh: format!(
                "{} 至 {} 直通无损映射",
                source.label_zh(),
                target.label_zh()
            ),
        });
    }

    let src_roles = source.roles();
    let dst_roles = target.roles();
    let src_has_lfe = src_roles.iter().any(ChannelRole::is_lfe);
    let dst_has_lfe = dst_roles.iter().any(ChannelRole::is_lfe);
    let drops_lfe = src_has_lfe && !dst_has_lfe;

    if src_roles.len() == 1 && dst_roles == [ChannelRole::Left, ChannelRole::Right] {
        let entries = vec![
            ChannelMapEntry {
                source_index: Some(0),
                target_index: 0,
                gain_linear: SQRT_HALF,
                source_role: Some(src_roles[0]),
                target_role: ChannelRole::Left,
            },
            ChannelMapEntry {
                source_index: Some(0),
                target_index: 1,
                gain_linear: SQRT_HALF,
                source_role: Some(src_roles[0]),
                target_role: ChannelRole::Right,
            },
        ];
        return Ok(ChannelConversionPlan {
            kind: ChannelMatrixKind::MonoToStereoDuplicate,
            source_layout: source.clone(),
            target_layout: target.clone(),
            entries,
            energy_preservation_bps: 10_000,
            drops_lfe: false,
            uses_zero_fill: false,
            summary_zh: "单声道按 -3dB 等功率复制到左右声道".to_string(),
        });
    }

    if dst_roles.len() == 1 && src_roles.len() >= 2 {
        let non_lfe: Vec<(usize, ChannelRole)> = src_roles
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, r)| !r.is_lfe())
            .collect();
        let active_count = if non_lfe.is_empty() {
            src_roles.len()
        } else {
            non_lfe.len()
        };
        let norm_gain = 1.0 / (active_count as f64).sqrt();
        let entries = if non_lfe.is_empty() {
            src_roles
                .iter()
                .copied()
                .enumerate()
                .map(|(src_idx, role)| ChannelMapEntry {
                    source_index: Some(src_idx),
                    target_index: 0,
                    gain_linear: norm_gain,
                    source_role: Some(role),
                    target_role: dst_roles[0],
                })
                .collect()
        } else {
            non_lfe
                .into_iter()
                .map(|(src_idx, role)| ChannelMapEntry {
                    source_index: Some(src_idx),
                    target_index: 0,
                    gain_linear: norm_gain,
                    source_role: Some(role),
                    target_role: dst_roles[0],
                })
                .collect()
        };
        let kind = if src_roles.len() == 2 && policy != FallbackPolicy::PreferMonoKey {
            ChannelMatrixKind::StereoToMonoSum
        } else {
            ChannelMatrixKind::DownMixFoldToMono
        };
        let energy_bps = if drops_lfe { 9_200 } else { 9_800 };
        return Ok(ChannelConversionPlan {
            kind,
            source_layout: source.clone(),
            target_layout: target.clone(),
            entries,
            energy_preservation_bps: energy_bps,
            drops_lfe,
            uses_zero_fill: false,
            summary_zh: format!("{} 等功率折叠为单声道键控信号", source.label_zh()),
        });
    }

    if dst_roles == [ChannelRole::Left, ChannelRole::Right] && src_roles.len() > 2 {
        let mut entries = Vec::new();
        for (src_idx, role) in src_roles.iter().copied().enumerate() {
            match role {
                ChannelRole::Left => entries.push(ChannelMapEntry {
                    source_index: Some(src_idx),
                    target_index: 0,
                    gain_linear: 1.0,
                    source_role: Some(role),
                    target_role: ChannelRole::Left,
                }),
                ChannelRole::Right => entries.push(ChannelMapEntry {
                    source_index: Some(src_idx),
                    target_index: 1,
                    gain_linear: 1.0,
                    source_role: Some(role),
                    target_role: ChannelRole::Right,
                }),
                ChannelRole::Center => {
                    entries.push(ChannelMapEntry {
                        source_index: Some(src_idx),
                        target_index: 0,
                        gain_linear: SQRT_HALF,
                        source_role: Some(role),
                        target_role: ChannelRole::Left,
                    });
                    entries.push(ChannelMapEntry {
                        source_index: Some(src_idx),
                        target_index: 1,
                        gain_linear: SQRT_HALF,
                        source_role: Some(role),
                        target_role: ChannelRole::Right,
                    });
                }
                ChannelRole::LeftSurround
                | ChannelRole::LeftRear
                | ChannelRole::SideLeft
                | ChannelRole::TopFrontLeft
                | ChannelRole::TopRearLeft => entries.push(ChannelMapEntry {
                    source_index: Some(src_idx),
                    target_index: 0,
                    gain_linear: SQRT_HALF,
                    source_role: Some(role),
                    target_role: ChannelRole::Left,
                }),
                ChannelRole::RightSurround
                | ChannelRole::RightRear
                | ChannelRole::SideRight
                | ChannelRole::TopFrontRight
                | ChannelRole::TopRearRight => entries.push(ChannelMapEntry {
                    source_index: Some(src_idx),
                    target_index: 1,
                    gain_linear: SQRT_HALF,
                    source_role: Some(role),
                    target_role: ChannelRole::Right,
                }),
                ChannelRole::Mono => {
                    entries.push(ChannelMapEntry {
                        source_index: Some(src_idx),
                        target_index: 0,
                        gain_linear: SQRT_HALF,
                        source_role: Some(role),
                        target_role: ChannelRole::Left,
                    });
                    entries.push(ChannelMapEntry {
                        source_index: Some(src_idx),
                        target_index: 1,
                        gain_linear: SQRT_HALF,
                        source_role: Some(role),
                        target_role: ChannelRole::Right,
                    });
                }
                ChannelRole::Lfe | ChannelRole::Aux(_) => {}
            }
        }
        return Ok(ChannelConversionPlan {
            kind: ChannelMatrixKind::DownMixItu775,
            source_layout: source.clone(),
            target_layout: target.clone(),
            entries,
            energy_preservation_bps: if drops_lfe { 8_800 } else { 9_200 },
            drops_lfe,
            uses_zero_fill: false,
            summary_zh: format!("{} 按 ITU-775 系数下混至立体声", source.label_zh()),
        });
    }

    let mut entries = Vec::new();
    let mut uses_zero_fill = false;
    let mut matched_count = 0usize;
    let mut src_lookup: BTreeMap<ChannelRole, usize> = BTreeMap::new();
    for (idx, role) in src_roles.iter().copied().enumerate() {
        src_lookup.insert(role, idx);
    }

    for (dst_idx, dst_role) in dst_roles.iter().copied().enumerate() {
        if let Some(&src_idx) = src_lookup.get(&dst_role) {
            matched_count += 1;
            entries.push(ChannelMapEntry {
                source_index: Some(src_idx),
                target_index: dst_idx,
                gain_linear: 1.0,
                source_role: Some(dst_role),
                target_role: dst_role,
            });
        } else if src_roles.len() == 1
            && matches!(
                dst_role,
                ChannelRole::Center | ChannelRole::Left | ChannelRole::Right
            )
        {
            matched_count += 1;
            entries.push(ChannelMapEntry {
                source_index: Some(0),
                target_index: dst_idx,
                gain_linear: SQRT_HALF,
                source_role: Some(src_roles[0]),
                target_role: dst_role,
            });
        } else {
            uses_zero_fill = true;
            entries.push(ChannelMapEntry {
                source_index: None,
                target_index: dst_idx,
                gain_linear: 0.0,
                source_role: None,
                target_role: dst_role,
            });
        }
    }

    let energy_bps = if dst_roles.is_empty() {
        0
    } else {
        let ratio = (matched_count as u64) * 10_000 / (src_roles.len().max(1) as u64);
        u16::try_from(ratio.min(10_000)).unwrap_or(10_000)
    };
    let kind = if src_roles.len() <= dst_roles.len() {
        ChannelMatrixKind::UpMixPadZero
    } else {
        ChannelMatrixKind::DownMixItu775
    };

    Ok(ChannelConversionPlan {
        kind,
        source_layout: source.clone(),
        target_layout: target.clone(),
        entries,
        energy_preservation_bps: energy_bps,
        drops_lfe,
        uses_zero_fill,
        summary_zh: format!(
            "{} 按角色映射适配至 {}（补零={}）",
            source.label_zh(),
            target.label_zh(),
            if uses_zero_fill { "是" } else { "否" }
        ),
    })
}

pub fn apply_channel_conversion_frame(
    plan: &ChannelConversionPlan,
    input_channels: &[f64],
    output_channels: &mut [f64],
    gain_linear: f64,
) -> Result<(), NegotiatorError> {
    let safe_gain = sanitize_sample(gain_linear);
    for out in output_channels.iter_mut() {
        *out = 0.0;
    }
    if matches!(plan.kind, ChannelMatrixKind::SilentZero) {
        return Ok(());
    }
    for entry in &plan.entries {
        if entry.target_index >= output_channels.len() {
            return Err(NegotiatorError::ChannelIndexOutOfBounds {
                index: entry.target_index,
                available: output_channels.len(),
            });
        }
        if let Some(src_idx) = entry.source_index {
            if src_idx >= input_channels.len() {
                return Err(NegotiatorError::ChannelIndexOutOfBounds {
                    index: src_idx,
                    available: input_channels.len(),
                });
            }
            let sample = sanitize_sample(input_channels[src_idx]);
            output_channels[entry.target_index] += sample * entry.gain_linear * safe_gain;
        }
    }
    for out in output_channels.iter_mut() {
        *out = sanitize_sample(*out);
    }
    Ok(())
}

pub fn db_to_linear_clamped(gain_db: f64) -> f64 {
    if !gain_db.is_finite() || gain_db <= MIN_SEND_GAIN_DB {
        return 0.0;
    }
    let clamped = gain_db.clamp(MIN_SEND_GAIN_DB, MAX_SEND_GAIN_DB);
    10.0_f64.powf(clamped / 20.0)
}

pub fn sanitize_sample(sample: f64) -> f64 {
    if !sample.is_finite() {
        0.0
    } else if sample.abs() < 1e-18 {
        0.0
    } else {
        sample
    }
}

pub fn preset_stereo_compressor_vst3(plugin_id: &str, name: &str) -> PluginBusManifest {
    PluginBusManifest {
        plugin_id: plugin_id.to_string(),
        plugin_name: name.to_string(),
        format: PluginFormat::Vst3,
        spec_version: 3,
        buses: vec![
            BusCapability {
                bus_id: "main_in".to_string(),
                bus_index: 0,
                direction: BusDirection::Input,
                purpose: BusPurpose::Main,
                default_layout: SpeakerLayout::Stereo,
                supported_layouts: vec![SpeakerLayout::Mono, SpeakerLayout::Stereo],
                optional: false,
                requires_activation: false,
                supports_dynamic_resize: true,
                max_channels: 2,
            },
            BusCapability {
                bus_id: "main_out".to_string(),
                bus_index: 0,
                direction: BusDirection::Output,
                purpose: BusPurpose::Main,
                default_layout: SpeakerLayout::Stereo,
                supported_layouts: vec![SpeakerLayout::Mono, SpeakerLayout::Stereo],
                optional: false,
                requires_activation: false,
                supports_dynamic_resize: true,
                max_channels: 2,
            },
            BusCapability {
                bus_id: "sc_in".to_string(),
                bus_index: 1,
                direction: BusDirection::Input,
                purpose: BusPurpose::Sidechain,
                default_layout: SpeakerLayout::Stereo,
                supported_layouts: vec![SpeakerLayout::Mono, SpeakerLayout::Stereo],
                optional: true,
                requires_activation: true,
                supports_dynamic_resize: true,
                max_channels: 2,
            },
        ],
        supports_independent_sidechain_layout: true,
        prefers_mono_key_input: false,
        reported_sidechain_latency_samples: 64,
    }
}

pub fn preset_surround_limiter_clap(plugin_id: &str, name: &str) -> PluginBusManifest {
    PluginBusManifest {
        plugin_id: plugin_id.to_string(),
        plugin_name: name.to_string(),
        format: PluginFormat::Clap,
        spec_version: 2,
        buses: vec![
            BusCapability {
                bus_id: "main_in".to_string(),
                bus_index: 0,
                direction: BusDirection::Input,
                purpose: BusPurpose::Main,
                default_layout: SpeakerLayout::Surround51,
                supported_layouts: vec![SpeakerLayout::Stereo, SpeakerLayout::Surround51],
                optional: false,
                requires_activation: false,
                supports_dynamic_resize: true,
                max_channels: 6,
            },
            BusCapability {
                bus_id: "main_out".to_string(),
                bus_index: 0,
                direction: BusDirection::Output,
                purpose: BusPurpose::Main,
                default_layout: SpeakerLayout::Surround51,
                supported_layouts: vec![SpeakerLayout::Stereo, SpeakerLayout::Surround51],
                optional: false,
                requires_activation: false,
                supports_dynamic_resize: true,
                max_channels: 6,
            },
            BusCapability {
                bus_id: "sc_key".to_string(),
                bus_index: 1,
                direction: BusDirection::Input,
                purpose: BusPurpose::Sidechain,
                default_layout: SpeakerLayout::Surround51,
                supported_layouts: vec![
                    SpeakerLayout::Mono,
                    SpeakerLayout::Stereo,
                    SpeakerLayout::Surround51,
                ],
                optional: true,
                requires_activation: true,
                supports_dynamic_resize: true,
                max_channels: 6,
            },
        ],
        supports_independent_sidechain_layout: true,
        prefers_mono_key_input: false,
        reported_sidechain_latency_samples: 128,
    }
}

pub fn preset_mono_key_gate_lv2(plugin_id: &str, name: &str) -> PluginBusManifest {
    PluginBusManifest {
        plugin_id: plugin_id.to_string(),
        plugin_name: name.to_string(),
        format: PluginFormat::Lv2,
        spec_version: 1,
        buses: vec![
            BusCapability {
                bus_id: "main_in".to_string(),
                bus_index: 0,
                direction: BusDirection::Input,
                purpose: BusPurpose::Main,
                default_layout: SpeakerLayout::Stereo,
                supported_layouts: vec![SpeakerLayout::Stereo],
                optional: false,
                requires_activation: false,
                supports_dynamic_resize: false,
                max_channels: 2,
            },
            BusCapability {
                bus_id: "main_out".to_string(),
                bus_index: 0,
                direction: BusDirection::Output,
                purpose: BusPurpose::Main,
                default_layout: SpeakerLayout::Stereo,
                supported_layouts: vec![SpeakerLayout::Stereo],
                optional: false,
                requires_activation: false,
                supports_dynamic_resize: false,
                max_channels: 2,
            },
            BusCapability {
                bus_id: "key_in".to_string(),
                bus_index: 1,
                direction: BusDirection::Input,
                purpose: BusPurpose::Sidechain,
                default_layout: SpeakerLayout::Mono,
                supported_layouts: vec![SpeakerLayout::Mono],
                optional: true,
                requires_activation: false,
                supports_dynamic_resize: false,
                max_channels: 1,
            },
        ],
        supports_independent_sidechain_layout: true,
        prefers_mono_key_input: true,
        reported_sidechain_latency_samples: 16,
    }
}

pub fn preset_no_sidechain_eq_au(plugin_id: &str, name: &str) -> PluginBusManifest {
    PluginBusManifest {
        plugin_id: plugin_id.to_string(),
        plugin_name: name.to_string(),
        format: PluginFormat::AudioUnit,
        spec_version: 2,
        buses: vec![
            BusCapability {
                bus_id: "main_in".to_string(),
                bus_index: 0,
                direction: BusDirection::Input,
                purpose: BusPurpose::Main,
                default_layout: SpeakerLayout::Stereo,
                supported_layouts: vec![SpeakerLayout::Mono, SpeakerLayout::Stereo],
                optional: false,
                requires_activation: false,
                supports_dynamic_resize: true,
                max_channels: 2,
            },
            BusCapability {
                bus_id: "main_out".to_string(),
                bus_index: 0,
                direction: BusDirection::Output,
                purpose: BusPurpose::Main,
                default_layout: SpeakerLayout::Stereo,
                supported_layouts: vec![SpeakerLayout::Mono, SpeakerLayout::Stereo],
                optional: false,
                requires_activation: false,
                supports_dynamic_resize: true,
                max_channels: 2,
            },
        ],
        supports_independent_sidechain_layout: false,
        prefers_mono_key_input: false,
        reported_sidechain_latency_samples: 0,
    }
}

fn validate_identifier(value: &str, is_bus: bool) -> Result<(), NegotiatorError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(if is_bus {
            NegotiatorError::InvalidBusId {
                reason: "不能为空".to_string(),
            }
        } else {
            NegotiatorError::FormatError {
                detail: "标识符不能为空".to_string(),
            }
        });
    }
    if trimmed.len() > 64 {
        return Err(NegotiatorError::InvalidBusId {
            reason: "长度超过 64 个字符".to_string(),
        });
    }
    Ok(())
}

fn select_target_bus<'a>(
    sidechain_buses: &'a [&'a BusCapability],
    preferred_bus_id: Option<&str>,
) -> Option<&'a BusCapability> {
    if sidechain_buses.is_empty() {
        return None;
    }
    if let Some(id) = preferred_bus_id {
        return sidechain_buses
            .iter()
            .copied()
            .find(|bus| bus.bus_id == id)
            .or(None);
    }
    sidechain_buses
        .iter()
        .copied()
        .min_by_key(|bus| bus.bus_index)
}

fn handle_missing_sidechain_bus(
    manifest: &PluginBusManifest,
    request: &SidechainRouteRequest,
) -> Result<NegotiatedSidechainRoute, NegotiatorError> {
    match request.policy {
        FallbackPolicy::AllowSilentBypass | FallbackPolicy::AutoBestFit => {
            build_silent_fallback_result(
                manifest,
                request,
                None,
                format!(
                    "插件 {} 未声明匹配的侧链输入总线，已静默回退为全零输入",
                    manifest.plugin_id
                ),
                "SC_SILENT_NO_BUS",
            )
        }
        FallbackPolicy::StrictReject
        | FallbackPolicy::AllowChannelConversion
        | FallbackPolicy::PreferMonoKey => Err(NegotiatorError::UnsupportedSidechainLayout {
            plugin_id: manifest.plugin_id.clone(),
            layout_label: request.source_layout.label_zh(),
        }),
    }
}

fn handle_incompatible_layout(
    manifest: &PluginBusManifest,
    bus: &BusCapability,
    request: &SidechainRouteRequest,
) -> Result<NegotiatedSidechainRoute, NegotiatorError> {
    match request.policy {
        FallbackPolicy::AllowSilentBypass | FallbackPolicy::AutoBestFit => {
            build_silent_fallback_result(
                manifest,
                request,
                Some(bus),
                format!(
                    "插件 {} 总线 {} 无兼容布局可协商，已静默回退",
                    manifest.plugin_id, bus.bus_id
                ),
                "SC_SILENT_INCOMPATIBLE",
            )
        }
        _ => Err(NegotiatorError::UnsupportedSidechainLayout {
            plugin_id: manifest.plugin_id.clone(),
            layout_label: request.source_layout.label_zh(),
        }),
    }
}

fn choose_best_bus_layout(
    manifest: &PluginBusManifest,
    bus: &BusCapability,
    request: &SidechainRouteRequest,
    desired_layout: &SpeakerLayout,
) -> Option<SpeakerLayout> {
    let enabled_candidates: Vec<&SpeakerLayout> = bus
        .supported_layouts
        .iter()
        .filter(|l| l.is_enabled())
        .collect();
    if enabled_candidates.is_empty() {
        return None;
    }

    if (request.policy == FallbackPolicy::PreferMonoKey || manifest.prefers_mono_key_input)
        && let Some(mono) = enabled_candidates
            .iter()
            .copied()
            .find(|l| matches!(l, SpeakerLayout::Mono))
    {
        return Some(mono.clone());
    }

    if let Some(exact) = enabled_candidates
        .iter()
        .copied()
        .find(|l| l.structurally_equivalent(desired_layout))
    {
        return Some(exact.clone());
    }

    if !manifest.supports_independent_sidechain_layout
        && let Some(main_layout) = manifest.main_input_layout()
        && let Some(matched_main) = enabled_candidates
            .iter()
            .copied()
            .find(|l| l.structurally_equivalent(main_layout))
    {
        return Some(matched_main.clone());
    }

    if request.policy == FallbackPolicy::StrictReject {
        return None;
    }

    if let Some(best) = enabled_candidates.iter().copied().min_by_key(|candidate| {
        let src_ch = i32::from(request.source_layout.channel_count());
        let dst_ch = i32::from(candidate.channel_count());
        let delta = (dst_ch - src_ch).abs();
        let downmix_penalty = if dst_ch < src_ch { 1 } else { 0 };
        let mono_pref = if manifest.prefers_mono_key_input && dst_ch == 1 {
            0
        } else {
            1
        };
        (mono_pref, delta, downmix_penalty, candidate.channel_count())
    }) {
        return Some(best.clone());
    }

    None
}

fn classify_outcome(
    source_layout: &SpeakerLayout,
    target_layout: &SpeakerLayout,
    default_layout: &SpeakerLayout,
    conversion: &ChannelConversionPlan,
    policy: FallbackPolicy,
    prefers_mono_key_input: bool,
) -> NegotiationOutcomeKind {
    if source_layout.structurally_equivalent(target_layout) {
        if target_layout.structurally_equivalent(default_layout) {
            NegotiationOutcomeKind::ExactMatch
        } else {
            NegotiationOutcomeKind::MatchedAlternateLayout
        }
    } else if matches!(
        conversion.kind,
        ChannelMatrixKind::DownMixFoldToMono | ChannelMatrixKind::StereoToMonoSum
    ) && (policy == FallbackPolicy::PreferMonoKey
        || prefers_mono_key_input
        || target_layout.channel_count() == 1)
    {
        NegotiationOutcomeKind::FallbackMonoKey
    } else if matches!(
        conversion.kind,
        ChannelMatrixKind::StereoToMonoSum
            | ChannelMatrixKind::DownMixItu775
            | ChannelMatrixKind::DownMixFoldToMono
    ) {
        NegotiationOutcomeKind::ConvertedWithDownmix
    } else if matches!(
        conversion.kind,
        ChannelMatrixKind::MonoToStereoDuplicate | ChannelMatrixKind::UpMixPadZero
    ) {
        NegotiationOutcomeKind::ConvertedWithUpmixOrPad
    } else {
        NegotiationOutcomeKind::FallbackSilentDetached
    }
}

fn build_silent_fallback_result(
    manifest: &PluginBusManifest,
    request: &SidechainRouteRequest,
    bus: Option<&BusCapability>,
    reason_zh: String,
    code: &str,
) -> Result<NegotiatedSidechainRoute, NegotiatorError> {
    let target_layout = SpeakerLayout::Disabled;
    let conversion = ChannelConversionPlan {
        kind: ChannelMatrixKind::SilentZero,
        source_layout: request.source_layout.clone(),
        target_layout: target_layout.clone(),
        entries: Vec::new(),
        energy_preservation_bps: 0,
        drops_lfe: false,
        uses_zero_fill: true,
        summary_zh: reason_zh.clone(),
    };
    let outcome = NegotiationOutcomeKind::FallbackSilentDetached;
    let score = compute_compatibility_score_bps(outcome, &conversion, 0);
    let bus_id_opt = bus.map(|b| b.bus_id.clone());
    let bus_idx_opt = bus.map(|b| b.bus_index);
    let digest = compute_route_digest(
        &request.route_id,
        &request.source_node_id,
        &manifest.plugin_id,
        bus_id_opt.as_deref(),
        outcome,
        &request.source_layout,
        &target_layout,
        true,
        0,
        score,
    );
    Ok(NegotiatedSidechainRoute {
        route_id: request.route_id.clone(),
        source_node_id: request.source_node_id.clone(),
        target_plugin_id: manifest.plugin_id.clone(),
        selected_bus_id: bus_id_opt,
        selected_bus_index: bus_idx_opt,
        outcome,
        source_layout: request.source_layout.clone(),
        negotiated_layout: target_layout,
        conversion,
        bus_activated: false,
        silent_buffer_active: true,
        applied_gain_linear: 0.0,
        effective_latency_samples: 0,
        compatibility_score_bps: score,
        diagnostics: vec![NegotiationDiagnostic {
            severity: DiagnosticSeverity::Degraded,
            code: code.to_string(),
            message_zh: reason_zh,
        }],
        digest_fnv1a64: digest,
    })
}

fn compute_compatibility_score_bps(
    outcome: NegotiationOutcomeKind,
    conversion: &ChannelConversionPlan,
    latency_samples: u32,
) -> u16 {
    let base: u32 = match outcome {
        NegotiationOutcomeKind::ExactMatch => 10_000,
        NegotiationOutcomeKind::MatchedAlternateLayout => 9_600,
        NegotiationOutcomeKind::ConvertedWithUpmixOrPad => 8_800,
        NegotiationOutcomeKind::ConvertedWithDownmix => 8_400,
        NegotiationOutcomeKind::FallbackMonoKey => 8_000,
        NegotiationOutcomeKind::FallbackSilentDetached => 4_000,
    };
    let energy_bonus = u32::from(conversion.energy_preservation_bps) / 20;
    let lfe_penalty = if conversion.drops_lfe { 300 } else { 0 };
    let latency_penalty = (latency_samples / 128).min(500);
    let score = base
        .saturating_add(energy_bonus)
        .saturating_sub(500)
        .saturating_sub(lfe_penalty)
        .saturating_sub(latency_penalty);
    if outcome == NegotiationOutcomeKind::ExactMatch && latency_samples < 128 {
        10_000
    } else {
        u16::try_from(score.min(10_000)).unwrap_or(10_000)
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_route_digest(
    route_id: &str,
    source_node_id: &str,
    plugin_id: &str,
    bus_id: Option<&str>,
    outcome: NegotiationOutcomeKind,
    source_layout: &SpeakerLayout,
    target_layout: &SpeakerLayout,
    silent: bool,
    latency: u32,
    score_bps: u16,
) -> u64 {
    let mut h = Fnv1a64::new();
    h.write_str(route_id);
    h.write_str(source_node_id);
    h.write_str(plugin_id);
    h.write_str(bus_id.unwrap_or("none"));
    h.write_u8(outcome as u8);
    for role in source_layout.roles() {
        h.write_u16(role.role_code());
    }
    h.write_u8(0xff);
    for role in target_layout.roles() {
        h.write_u16(role.role_code());
    }
    h.write_u8(if silent { 1 } else { 0 });
    h.write_u32(latency);
    h.write_u16(score_bps);
    h.finish()
}

struct Fnv1a64 {
    state: u64,
}

impl Fnv1a64 {
    fn new() -> Self {
        Self {
            state: FNV_OFFSET_BASIS,
        }
    }

    fn write_u8(&mut self, byte: u8) {
        self.state ^= u64::from(byte);
        self.state = self.state.wrapping_mul(FNV_PRIME);
    }

    fn write_u16(&mut self, val: u16) {
        for b in val.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_u32(&mut self, val: u32) {
        for b in val.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_u64(&mut self, val: u64) {
        for b in val.to_le_bytes() {
            self.write_u8(b);
        }
    }

    fn write_str(&mut self, s: &str) {
        for b in s.as_bytes() {
            self.write_u8(*b);
        }
        self.write_u8(0x00);
    }

    fn finish(&self) -> u64 {
        self.state
    }
}

#[cfg(test)]
mod tests;
