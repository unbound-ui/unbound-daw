use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn fnv1a_init() -> u64 {
    0xcbf29ce484222325
}

fn fnv1a_byte(hash: &mut u64, byte: u8) {
    *hash ^= u64::from(byte);
    *hash = hash.wrapping_mul(0x00000100000001b3);
}

fn fnv1a_bytes(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        fnv1a_byte(hash, b);
    }
}

fn fnv1a_str(hash: &mut u64, text: &str) {
    fnv1a_bytes(hash, &(text.len() as u64).to_le_bytes());
    fnv1a_bytes(hash, text.as_bytes());
}

fn fnv1a_u16(hash: &mut u64, value: u16) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_i16(hash: &mut u64, value: i16) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_i32(hash: &mut u64, value: i32) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_u64(hash: &mut u64, value: u64) {
    fnv1a_bytes(hash, &value.to_le_bytes());
}

fn fnv1a_bool(hash: &mut u64, value: bool) {
    fnv1a_byte(hash, u8::from(value));
}

fn is_valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b'.' || b == b':')
}

fn is_valid_label(label: &str) -> bool {
    !label.trim().is_empty() && label.chars().count() <= 128
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FanoutSpecError {
    InvalidIdentifier(String),
    InvalidLabel(String),
    InvalidChannelCount {
        context: String,
        channels: u16,
    },
    InvalidChannelIndex {
        bus_id: String,
        channel: u16,
        total: u16,
    },
    DuplicatePlugin(String),
    PluginNotFound(String),
    DuplicateBus {
        plugin_id: String,
        bus_id: String,
    },
    DuplicateBusIndex {
        plugin_id: String,
        bus_index: u16,
    },
    BusNotFound {
        plugin_id: String,
        bus_id: String,
    },
    PluginHasActiveRoutes {
        plugin_id: String,
        route_count: usize,
    },
    DuplicateTarget(String),
    TargetNotFound(String),
    TargetLocked(String),
    TargetHasActiveRoutes {
        target_id: String,
        route_count: usize,
    },
    SharedTargetForbidden {
        target_id: String,
        existing_route_id: String,
    },
    DuplicateRoute(String),
    RouteNotFound(String),
    RouteLocked(String),
    InvalidGainDbMilli(i32),
    InvalidPanPermille(i16),
    EmptyChannelMapping(String),
    ChannelMappingOverflow {
        route_id: String,
        source_channels: u16,
        target_channels: u16,
    },
    IncompatibleLayoutMode {
        route_id: String,
        mode: String,
        source_channels: u16,
        target_channels: u16,
    },
    MonoSplitUnsupported {
        plugin_id: String,
        bus_id: String,
    },
    RouteLimitExceeded {
        plugin_id: String,
        limit: u16,
    },
    BusFanoutLimitExceeded {
        plugin_id: String,
        bus_id: String,
        limit: u16,
    },
    InvalidPolicy(String),
    DuplicateChannelPair {
        route_id: String,
        source_channel: u16,
        target_channel: u16,
    },
    SnapshotVersionMismatch {
        expected: u32,
        actual: u32,
    },
    SnapshotChecksumMismatch {
        expected: u64,
        actual: u64,
    },
    EmptyUndoStack,
    EmptyRedoStack,
    UnmappedBusFailure {
        plugin_id: String,
        bus_id: String,
    },
    PhaseSafetyViolation {
        route_id: String,
        source_channel: u16,
        target_channel: u16,
    },
}

impl FanoutSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidIdentifier(id) => format!("无效标识符：'{}'", id),
            Self::InvalidLabel(label) => format!("无效显示名称：'{}'", label),
            Self::InvalidChannelCount { context, channels } => {
                format!("{}的声道数无效：{}", context, channels)
            }
            Self::InvalidChannelIndex {
                bus_id,
                channel,
                total,
            } => format!(
                "总线 '{}' 的声道索引 {} 超出范围（总声道数 {}）",
                bus_id, channel, total
            ),
            Self::DuplicatePlugin(id) => format!("插件输出配置 '{}' 已存在，禁止重复注册", id),
            Self::PluginNotFound(id) => format!("未找到插件输出配置 '{}'", id),
            Self::DuplicateBus { plugin_id, bus_id } => {
                format!("插件 '{}' 中存在重复辅助总线 '{}'", plugin_id, bus_id)
            }
            Self::DuplicateBusIndex {
                plugin_id,
                bus_index,
            } => {
                format!("插件 '{}' 中存在重复总线序号 {}", plugin_id, bus_index)
            }
            Self::BusNotFound { plugin_id, bus_id } => {
                format!("插件 '{}' 中未找到辅助总线 '{}'", plugin_id, bus_id)
            }
            Self::PluginHasActiveRoutes {
                plugin_id,
                route_count,
            } => format!(
                "插件 '{}' 仍关联 {} 条扇出路由，无法直接注销",
                plugin_id, route_count
            ),
            Self::DuplicateTarget(id) => format!("目标分轨 '{}' 已存在，禁止重复注册", id),
            Self::TargetNotFound(id) => format!("未找到目标分轨 '{}'", id),
            Self::TargetLocked(id) => format!("目标分轨 '{}' 已锁定，禁止修改或移除", id),
            Self::TargetHasActiveRoutes {
                target_id,
                route_count,
            } => format!(
                "目标分轨 '{}' 仍关联 {} 条扇出路由，无法直接移除",
                target_id, route_count
            ),
            Self::SharedTargetForbidden {
                target_id,
                existing_route_id,
            } => format!(
                "目标分轨 '{}' 不允许共享输入，已被路由 '{}' 占用",
                target_id, existing_route_id
            ),
            Self::DuplicateRoute(id) => format!("扇出路由 '{}' 已存在，禁止重复绑定", id),
            Self::RouteNotFound(id) => format!("未找到扇出路由 '{}'", id),
            Self::RouteLocked(id) => format!("扇出路由 '{}' 已锁定，禁止修改或解绑", id),
            Self::InvalidGainDbMilli(gain) => {
                format!("增益值 {} 毫分贝超出合法范围（-96000 至 24000）", gain)
            }
            Self::InvalidPanPermille(pan) => {
                format!("声像值 {} 千分比超出合法范围（-1000 至 1000）", pan)
            }
            Self::EmptyChannelMapping(route_id) => {
                format!("显式映射模式下的路由 '{}' 缺少声道映射条目", route_id)
            }
            Self::ChannelMappingOverflow {
                route_id,
                source_channels,
                target_channels,
            } => format!(
                "路由 '{}' 声道溢出：源 {} 声道无法安全映射至目标 {} 声道",
                route_id, source_channels, target_channels
            ),
            Self::IncompatibleLayoutMode {
                route_id,
                mode,
                source_channels,
                target_channels,
            } => format!(
                "路由 '{}' 的映射模式 '{}' 与声道布局不兼容（源 {} -> 目标 {}）",
                route_id, mode, source_channels, target_channels
            ),
            Self::MonoSplitUnsupported { plugin_id, bus_id } => format!(
                "插件 '{}' 的总线 '{}' 不支持单声道拆分扇出",
                plugin_id, bus_id
            ),
            Self::RouteLimitExceeded { plugin_id, limit } => {
                format!("插件 '{}' 扇出路由数量超出上限 {}", plugin_id, limit)
            }
            Self::BusFanoutLimitExceeded {
                plugin_id,
                bus_id,
                limit,
            } => format!(
                "插件 '{}' 的总线 '{}' 扇出目标数超出上限 {}",
                plugin_id, bus_id, limit
            ),
            Self::InvalidPolicy(reason) => format!("扇出策略参数无效：{}", reason),
            Self::DuplicateChannelPair {
                route_id,
                source_channel,
                target_channel,
            } => format!(
                "路由 '{}' 存在重复声道映射对（源 {} -> 目标 {}）",
                route_id, source_channel, target_channel
            ),
            Self::SnapshotVersionMismatch { expected, actual } => {
                format!("快照规范版本不匹配：期望 {}，实际 {}", expected, actual)
            }
            Self::SnapshotChecksumMismatch { expected, actual } => {
                format!(
                    "快照校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::EmptyUndoStack => "撤销栈为空，无法执行撤销操作".to_string(),
            Self::EmptyRedoStack => "重做栈为空，无法执行重做操作".to_string(),
            Self::UnmappedBusFailure { plugin_id, bus_id } => {
                format!(
                    "插件 '{}' 的辅助总线 '{}' 未建立扇出映射",
                    plugin_id, bus_id
                )
            }
            Self::PhaseSafetyViolation {
                route_id,
                source_channel,
                target_channel,
            } => format!(
                "路由 '{}' 检测到反相叠加风险（源 {} -> 目标 {}）",
                route_id, source_channel, target_channel
            ),
        }
    }
}

impl fmt::Display for FanoutSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Custom(u16),
}

impl ChannelLayout {
    pub fn channel_count(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Custom(n) => n,
        }
    }

    pub fn is_valid(self) -> bool {
        let count = self.channel_count();
        count >= 1 && count <= 64
    }

    pub fn tag_code(self) -> u16 {
        match self {
            Self::Mono => 1,
            Self::Stereo => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 5,
            Self::Surround71 => 6,
            Self::Custom(_) => 99,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::Lcr => "三声道(LCR)",
            Self::Quad => "四声道",
            Self::Surround51 => "5.1环绕声",
            Self::Surround71 => "7.1环绕声",
            Self::Custom(_) => "自定义声道布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuxBusRole {
    Main,
    Kick,
    Snare,
    HiHat,
    Tom,
    Overhead,
    Room,
    Percussion,
    Bass,
    Vocal,
    Synth,
    Ambience,
    Sidechain,
    Dry,
    Wet,
    Custom(u16),
}

impl AuxBusRole {
    pub fn tag_code(self) -> u16 {
        match self {
            Self::Main => 0,
            Self::Kick => 1,
            Self::Snare => 2,
            Self::HiHat => 3,
            Self::Tom => 4,
            Self::Overhead => 5,
            Self::Room => 6,
            Self::Percussion => 7,
            Self::Bass => 8,
            Self::Vocal => 9,
            Self::Synth => 10,
            Self::Ambience => 11,
            Self::Sidechain => 12,
            Self::Dry => 13,
            Self::Wet => 14,
            Self::Custom(_) => 100,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Main => "主输出",
            Self::Kick => "底鼓",
            Self::Snare => "军鼓",
            Self::HiHat => "踩镲",
            Self::Tom => "通鼓",
            Self::Overhead => "顶部拾音",
            Self::Room => "房间混响",
            Self::Percussion => "打击乐",
            Self::Bass => "贝斯",
            Self::Vocal => "人声",
            Self::Synth => "合成器",
            Self::Ambience => "环境声",
            Self::Sidechain => "侧链触发",
            Self::Dry => "干声",
            Self::Wet => "湿声",
            Self::Custom(_) => "自定义角色",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelMapMode {
    DirectPass,
    MonoSplit,
    StereoPairFold,
    DownmixToMono,
    UpmixCenter,
    ExplicitPairs,
}

impl ChannelMapMode {
    pub fn tag_code(self) -> u16 {
        match self {
            Self::DirectPass => 1,
            Self::MonoSplit => 2,
            Self::StereoPairFold => 3,
            Self::DownmixToMono => 4,
            Self::UpmixCenter => 5,
            Self::ExplicitPairs => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DirectPass => "直通映射",
            Self::MonoSplit => "单声道拆分",
            Self::StereoPairFold => "立体声对折",
            Self::DownmixToMono => "混缩为单声道",
            Self::UpmixCenter => "单声道居中扩声",
            Self::ExplicitPairs => "显式声道配对",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelMapping {
    pub source_channel: u16,
    pub target_channel: u16,
    pub gain_db_milli: i32,
    pub invert_phase: bool,
}

impl ChannelMapping {
    pub fn new(source_channel: u16, target_channel: u16) -> Self {
        Self {
            source_channel,
            target_channel,
            gain_db_milli: 0,
            invert_phase: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginAuxBus {
    pub bus_id: String,
    pub bus_index: u16,
    pub name: String,
    pub role: AuxBusRole,
    pub layout: ChannelLayout,
    pub is_active: bool,
    pub supports_mono_split: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginOutputProfile {
    pub plugin_id: String,
    pub display_name: String,
    pub format_tag: String,
    pub buses: BTreeMap<String, PluginAuxBus>,
}

impl PluginOutputProfile {
    pub fn new(
        plugin_id: impl Into<String>,
        display_name: impl Into<String>,
        format_tag: impl Into<String>,
    ) -> Self {
        Self {
            plugin_id: plugin_id.into(),
            display_name: display_name.into(),
            format_tag: format_tag.into(),
            buses: BTreeMap::new(),
        }
    }

    pub fn with_bus(mut self, bus: PluginAuxBus) -> Self {
        self.buses.insert(bus.bus_id.clone(), bus);
        self
    }

    pub fn total_channels(&self) -> u16 {
        self.buses
            .values()
            .fold(0u16, |acc, b| acc.saturating_add(b.layout.channel_count()))
    }

    pub fn active_bus_count(&self) -> usize {
        self.buses.values().filter(|b| b.is_active).count()
    }

    pub fn validate(&self) -> Result<(), FanoutSpecError> {
        if !is_valid_id(&self.plugin_id) {
            return Err(FanoutSpecError::InvalidIdentifier(self.plugin_id.clone()));
        }
        if !is_valid_label(&self.display_name) {
            return Err(FanoutSpecError::InvalidLabel(self.display_name.clone()));
        }
        if !is_valid_label(&self.format_tag) {
            return Err(FanoutSpecError::InvalidLabel(self.format_tag.clone()));
        }
        let mut seen_indices = BTreeSet::new();
        for (key, bus) in &self.buses {
            if key != &bus.bus_id || !is_valid_id(&bus.bus_id) {
                return Err(FanoutSpecError::InvalidIdentifier(bus.bus_id.clone()));
            }
            if !is_valid_label(&bus.name) {
                return Err(FanoutSpecError::InvalidLabel(bus.name.clone()));
            }
            if !bus.layout.is_valid() {
                return Err(FanoutSpecError::InvalidChannelCount {
                    context: format!("插件 '{}' 总线 '{}'", self.plugin_id, bus.bus_id),
                    channels: bus.layout.channel_count(),
                });
            }
            if !seen_indices.insert(bus.bus_index) {
                return Err(FanoutSpecError::DuplicateBusIndex {
                    plugin_id: self.plugin_id.clone(),
                    bus_index: bus.bus_index,
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemTargetKind {
    AudioTrack,
    AuxBus,
    GroupStem,
    SidechainInput,
    RecorderTap,
    MasterFoldback,
}

impl StemTargetKind {
    pub fn tag_code(self) -> u16 {
        match self {
            Self::AudioTrack => 1,
            Self::AuxBus => 2,
            Self::GroupStem => 3,
            Self::SidechainInput => 4,
            Self::RecorderTap => 5,
            Self::MasterFoldback => 6,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioTrack => "音频分轨",
            Self::AuxBus => "辅助总线",
            Self::GroupStem => "编组母轨",
            Self::SidechainInput => "侧链输入",
            Self::RecorderTap => "录音分接",
            Self::MasterFoldback => "主返听折返",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemTarget {
    pub target_id: String,
    pub name: String,
    pub kind: StemTargetKind,
    pub layout: ChannelLayout,
    pub locked: bool,
    pub accepts_multiple_sources: bool,
    pub group_tag: String,
}

impl StemTarget {
    pub fn validate(&self) -> Result<(), FanoutSpecError> {
        if !is_valid_id(&self.target_id) {
            return Err(FanoutSpecError::InvalidIdentifier(self.target_id.clone()));
        }
        if !is_valid_label(&self.name) {
            return Err(FanoutSpecError::InvalidLabel(self.name.clone()));
        }
        if !self.layout.is_valid() {
            return Err(FanoutSpecError::InvalidChannelCount {
                context: format!("目标分轨 '{}'", self.target_id),
                channels: self.layout.channel_count(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RouteState {
    Active,
    Muted,
    Soloed,
    Bypassed,
    Suspended,
    Disabled,
}

impl RouteState {
    pub fn tag_code(self) -> u16 {
        match self {
            Self::Active => 1,
            Self::Muted => 2,
            Self::Soloed => 3,
            Self::Bypassed => 4,
            Self::Suspended => 5,
            Self::Disabled => 6,
        }
    }

    pub fn is_audible(self) -> bool {
        matches!(self, Self::Active | Self::Soloed)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Active => "启用",
            Self::Muted => "静音",
            Self::Soloed => "独奏",
            Self::Bypassed => "旁通",
            Self::Suspended => "挂起",
            Self::Disabled => "停用",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmappedBusAction {
    FoldToMain,
    AutoCreateStem,
    DropSilent,
    FailValidation,
}

impl UnmappedBusAction {
    pub fn tag_code(self) -> u16 {
        match self {
            Self::FoldToMain => 1,
            Self::AutoCreateStem => 2,
            Self::DropSilent => 3,
            Self::FailValidation => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverflowAction {
    ClampToTarget,
    DownmixRemainder,
    RejectRoute,
}

impl OverflowAction {
    pub fn tag_code(self) -> u16 {
        match self {
            Self::ClampToTarget => 1,
            Self::DownmixRemainder => 2,
            Self::RejectRoute => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanoutPolicy {
    pub max_routes_per_plugin: u16,
    pub max_targets_per_bus: u16,
    pub default_unmapped_action: UnmappedBusAction,
    pub overflow_action: OverflowAction,
    pub allow_shared_targets: bool,
    pub mono_fold_compensation_db_milli: i32,
    pub preserve_locked_routes: bool,
    pub enforce_phase_safety: bool,
}

impl Default for FanoutPolicy {
    fn default() -> Self {
        Self {
            max_routes_per_plugin: 64,
            max_targets_per_bus: 8,
            default_unmapped_action: UnmappedBusAction::FoldToMain,
            overflow_action: OverflowAction::RejectRoute,
            allow_shared_targets: true,
            mono_fold_compensation_db_milli: -3010,
            preserve_locked_routes: true,
            enforce_phase_safety: false,
        }
    }
}

impl FanoutPolicy {
    pub fn validate(&self) -> Result<(), FanoutSpecError> {
        if self.max_routes_per_plugin == 0 || self.max_routes_per_plugin > 1024 {
            return Err(FanoutSpecError::InvalidPolicy(format!(
                "单插件最大路由数必须在 1..=1024 范围内，实际为 {}",
                self.max_routes_per_plugin
            )));
        }
        if self.max_targets_per_bus == 0 || self.max_targets_per_bus > 64 {
            return Err(FanoutSpecError::InvalidPolicy(format!(
                "单总线最大扇出目标数必须在 1..=64 范围内，实际为 {}",
                self.max_targets_per_bus
            )));
        }
        if self.mono_fold_compensation_db_milli < -12000 || self.mono_fold_compensation_db_milli > 0
        {
            return Err(FanoutSpecError::InvalidPolicy(format!(
                "单声道折合增益补偿必须在 -12000..=0 毫分贝范围内，实际为 {}",
                self.mono_fold_compensation_db_milli
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanoutRoute {
    pub route_id: String,
    pub plugin_id: String,
    pub bus_id: String,
    pub target_id: String,
    pub mode: ChannelMapMode,
    pub channel_maps: Vec<ChannelMapping>,
    pub gain_db_milli: i32,
    pub pan_permille: i16,
    pub polarity_invert: bool,
    pub pre_fader_tap: bool,
    pub state: RouteState,
    pub locked: bool,
    pub priority: u16,
}

impl FanoutRoute {
    pub fn new(
        route_id: impl Into<String>,
        plugin_id: impl Into<String>,
        bus_id: impl Into<String>,
        target_id: impl Into<String>,
        mode: ChannelMapMode,
    ) -> Self {
        Self {
            route_id: route_id.into(),
            plugin_id: plugin_id.into(),
            bus_id: bus_id.into(),
            target_id: target_id.into(),
            mode,
            channel_maps: Vec::new(),
            gain_db_milli: 0,
            pan_permille: 0,
            polarity_invert: false,
            pre_fader_tap: false,
            state: RouteState::Active,
            locked: false,
            priority: 100,
        }
    }

    pub fn validate_scalars(&self) -> Result<(), FanoutSpecError> {
        if !is_valid_id(&self.route_id) {
            return Err(FanoutSpecError::InvalidIdentifier(self.route_id.clone()));
        }
        if !is_valid_id(&self.plugin_id) {
            return Err(FanoutSpecError::InvalidIdentifier(self.plugin_id.clone()));
        }
        if !is_valid_id(&self.bus_id) {
            return Err(FanoutSpecError::InvalidIdentifier(self.bus_id.clone()));
        }
        if !is_valid_id(&self.target_id) {
            return Err(FanoutSpecError::InvalidIdentifier(self.target_id.clone()));
        }
        if self.gain_db_milli < -96000 || self.gain_db_milli > 24000 {
            return Err(FanoutSpecError::InvalidGainDbMilli(self.gain_db_milli));
        }
        if self.pan_permille < -1000 || self.pan_permille > 1000 {
            return Err(FanoutSpecError::InvalidPanPermille(self.pan_permille));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixTap {
    pub source_channel: u16,
    pub target_channel: u16,
    pub effective_gain_db_milli: i32,
    pub invert_phase: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EffectiveRouteEntry {
    pub route_id: String,
    pub plugin_id: String,
    pub bus_id: String,
    pub target_id: String,
    pub mode: ChannelMapMode,
    pub state: RouteState,
    pub audible: bool,
    pub taps: Vec<MatrixTap>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanoutPlanResult {
    pub plugin_id: String,
    pub created_targets: Vec<String>,
    pub created_routes: Vec<String>,
    pub skipped_buses: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Error,
}

impl ConflictSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Error => "错误",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanoutConflict {
    pub severity: ConflictSeverity,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanoutAuditReport {
    pub revision: u64,
    pub plugin_count: usize,
    pub target_count: usize,
    pub route_count: usize,
    pub active_route_count: usize,
    pub locked_route_count: usize,
    pub unmapped_active_buses: Vec<(String, String)>,
    pub orphan_targets: Vec<String>,
    pub conflicts: Vec<FanoutConflict>,
    pub health_score_bps: u16,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FanoutSnapshot {
    pub schema_version: u32,
    pub revision: u64,
    pub policy: FanoutPolicy,
    pub plugins: BTreeMap<String, PluginOutputProfile>,
    pub targets: BTreeMap<String, StemTarget>,
    pub routes: BTreeMap<String, FanoutRoute>,
    pub checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotDiff {
    pub added_plugins: Vec<String>,
    pub removed_plugins: Vec<String>,
    pub added_targets: Vec<String>,
    pub removed_targets: Vec<String>,
    pub added_routes: Vec<String>,
    pub removed_routes: Vec<String>,
    pub modified_routes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct EngineState {
    revision: u64,
    policy: FanoutPolicy,
    plugins: BTreeMap<String, PluginOutputProfile>,
    targets: BTreeMap<String, StemTarget>,
    routes: BTreeMap<String, FanoutRoute>,
}

impl EngineState {
    fn compute_checksum(&self) -> u64 {
        let mut h = fnv1a_init();
        fnv1a_u64(&mut h, 1);
        fnv1a_u64(&mut h, self.revision);
        fnv1a_u16(&mut h, self.policy.max_routes_per_plugin);
        fnv1a_u16(&mut h, self.policy.max_targets_per_bus);
        fnv1a_u16(&mut h, self.policy.default_unmapped_action.tag_code());
        fnv1a_u16(&mut h, self.policy.overflow_action.tag_code());
        fnv1a_bool(&mut h, self.policy.allow_shared_targets);
        fnv1a_i32(&mut h, self.policy.mono_fold_compensation_db_milli);
        fnv1a_bool(&mut h, self.policy.preserve_locked_routes);
        fnv1a_bool(&mut h, self.policy.enforce_phase_safety);

        fnv1a_u64(&mut h, self.plugins.len() as u64);
        for (pid, profile) in &self.plugins {
            fnv1a_str(&mut h, pid);
            fnv1a_str(&mut h, &profile.display_name);
            fnv1a_str(&mut h, &profile.format_tag);
            fnv1a_u64(&mut h, profile.buses.len() as u64);
            for (bid, bus) in &profile.buses {
                fnv1a_str(&mut h, bid);
                fnv1a_u16(&mut h, bus.bus_index);
                fnv1a_str(&mut h, &bus.name);
                fnv1a_u16(&mut h, bus.role.tag_code());
                fnv1a_u16(&mut h, bus.layout.tag_code());
                fnv1a_u16(&mut h, bus.layout.channel_count());
                fnv1a_bool(&mut h, bus.is_active);
                fnv1a_bool(&mut h, bus.supports_mono_split);
            }
        }

        fnv1a_u64(&mut h, self.targets.len() as u64);
        for (tid, target) in &self.targets {
            fnv1a_str(&mut h, tid);
            fnv1a_str(&mut h, &target.name);
            fnv1a_u16(&mut h, target.kind.tag_code());
            fnv1a_u16(&mut h, target.layout.tag_code());
            fnv1a_u16(&mut h, target.layout.channel_count());
            fnv1a_bool(&mut h, target.locked);
            fnv1a_bool(&mut h, target.accepts_multiple_sources);
            fnv1a_str(&mut h, &target.group_tag);
        }

        fnv1a_u64(&mut h, self.routes.len() as u64);
        for (rid, route) in &self.routes {
            fnv1a_str(&mut h, rid);
            fnv1a_str(&mut h, &route.plugin_id);
            fnv1a_str(&mut h, &route.bus_id);
            fnv1a_str(&mut h, &route.target_id);
            fnv1a_u16(&mut h, route.mode.tag_code());
            fnv1a_i32(&mut h, route.gain_db_milli);
            fnv1a_i16(&mut h, route.pan_permille);
            fnv1a_bool(&mut h, route.polarity_invert);
            fnv1a_bool(&mut h, route.pre_fader_tap);
            fnv1a_u16(&mut h, route.state.tag_code());
            fnv1a_bool(&mut h, route.locked);
            fnv1a_u16(&mut h, route.priority);
            fnv1a_u64(&mut h, route.channel_maps.len() as u64);
            for m in &route.channel_maps {
                fnv1a_u16(&mut h, m.source_channel);
                fnv1a_u16(&mut h, m.target_channel);
                fnv1a_i32(&mut h, m.gain_db_milli);
                fnv1a_bool(&mut h, m.invert_phase);
            }
        }
        h
    }
}

pub struct AuxOutputFanoutEngine {
    state: EngineState,
    undo_stack: Vec<EngineState>,
    redo_stack: Vec<EngineState>,
    max_history: usize,
}

impl AuxOutputFanoutEngine {
    pub fn new(policy: FanoutPolicy) -> Result<Self, FanoutSpecError> {
        policy.validate()?;
        Ok(Self {
            state: EngineState {
                revision: 0,
                policy,
                plugins: BTreeMap::new(),
                targets: BTreeMap::new(),
                routes: BTreeMap::new(),
            },
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: 64,
        })
    }

    fn push_undo(&mut self) {
        if self.undo_stack.len() >= self.max_history {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(self.state.clone());
        self.redo_stack.clear();
        self.state.revision = self.state.revision.saturating_add(1);
    }

    pub fn revision(&self) -> u64 {
        self.state.revision
    }

    pub fn policy(&self) -> &FanoutPolicy {
        &self.state.policy
    }

    pub fn plugins(&self) -> &BTreeMap<String, PluginOutputProfile> {
        &self.state.plugins
    }

    pub fn targets(&self) -> &BTreeMap<String, StemTarget> {
        &self.state.targets
    }

    pub fn routes(&self) -> &BTreeMap<String, FanoutRoute> {
        &self.state.routes
    }

    pub fn update_policy(&mut self, policy: FanoutPolicy) -> Result<(), FanoutSpecError> {
        policy.validate()?;
        self.push_undo();
        self.state.policy = policy;
        Ok(())
    }

    pub fn register_plugin(&mut self, profile: PluginOutputProfile) -> Result<(), FanoutSpecError> {
        profile.validate()?;
        if self.state.plugins.contains_key(&profile.plugin_id) {
            return Err(FanoutSpecError::DuplicatePlugin(profile.plugin_id));
        }
        self.push_undo();
        self.state
            .plugins
            .insert(profile.plugin_id.clone(), profile);
        Ok(())
    }

    pub fn unregister_plugin(&mut self, plugin_id: &str) -> Result<(), FanoutSpecError> {
        if !self.state.plugins.contains_key(plugin_id) {
            return Err(FanoutSpecError::PluginNotFound(plugin_id.to_string()));
        }
        let route_count = self
            .state
            .routes
            .values()
            .filter(|r| r.plugin_id == plugin_id)
            .count();
        if route_count > 0 {
            return Err(FanoutSpecError::PluginHasActiveRoutes {
                plugin_id: plugin_id.to_string(),
                route_count,
            });
        }
        self.push_undo();
        self.state.plugins.remove(plugin_id);
        Ok(())
    }

    pub fn register_target(&mut self, target: StemTarget) -> Result<(), FanoutSpecError> {
        target.validate()?;
        if self.state.targets.contains_key(&target.target_id) {
            return Err(FanoutSpecError::DuplicateTarget(target.target_id));
        }
        self.push_undo();
        self.state.targets.insert(target.target_id.clone(), target);
        Ok(())
    }

    pub fn set_target_locked(
        &mut self,
        target_id: &str,
        locked: bool,
    ) -> Result<(), FanoutSpecError> {
        if !self.state.targets.contains_key(target_id) {
            return Err(FanoutSpecError::TargetNotFound(target_id.to_string()));
        }
        self.push_undo();
        if let Some(target) = self.state.targets.get_mut(target_id) {
            target.locked = locked;
        }
        Ok(())
    }

    pub fn unregister_target(&mut self, target_id: &str) -> Result<(), FanoutSpecError> {
        let Some(target) = self.state.targets.get(target_id) else {
            return Err(FanoutSpecError::TargetNotFound(target_id.to_string()));
        };
        if target.locked {
            return Err(FanoutSpecError::TargetLocked(target_id.to_string()));
        }
        let route_count = self
            .state
            .routes
            .values()
            .filter(|r| r.target_id == target_id)
            .count();
        if route_count > 0 {
            return Err(FanoutSpecError::TargetHasActiveRoutes {
                target_id: target_id.to_string(),
                route_count,
            });
        }
        self.push_undo();
        self.state.targets.remove(target_id);
        Ok(())
    }

    fn validate_route_binding(&self, route: &FanoutRoute) -> Result<(), FanoutSpecError> {
        route.validate_scalars()?;
        let Some(plugin) = self.state.plugins.get(&route.plugin_id) else {
            return Err(FanoutSpecError::PluginNotFound(route.plugin_id.clone()));
        };
        let Some(bus) = plugin.buses.get(&route.bus_id) else {
            return Err(FanoutSpecError::BusNotFound {
                plugin_id: route.plugin_id.clone(),
                bus_id: route.bus_id.clone(),
            });
        };
        let Some(target) = self.state.targets.get(&route.target_id) else {
            return Err(FanoutSpecError::TargetNotFound(route.target_id.clone()));
        };
        if target.locked {
            return Err(FanoutSpecError::TargetLocked(route.target_id.clone()));
        }

        let src_ch = bus.layout.channel_count();
        let dst_ch = target.layout.channel_count();

        if (!self.state.policy.allow_shared_targets || !target.accepts_multiple_sources)
            && let Some(existing) = self
                .state
                .routes
                .values()
                .find(|r| r.target_id == route.target_id && r.route_id != route.route_id)
        {
            return Err(FanoutSpecError::SharedTargetForbidden {
                target_id: route.target_id.clone(),
                existing_route_id: existing.route_id.clone(),
            });
        }

        let plugin_routes = self
            .state
            .routes
            .values()
            .filter(|r| r.plugin_id == route.plugin_id && r.route_id != route.route_id)
            .count();
        if plugin_routes >= usize::from(self.state.policy.max_routes_per_plugin) {
            return Err(FanoutSpecError::RouteLimitExceeded {
                plugin_id: route.plugin_id.clone(),
                limit: self.state.policy.max_routes_per_plugin,
            });
        }

        let bus_routes = self
            .state
            .routes
            .values()
            .filter(|r| {
                r.plugin_id == route.plugin_id
                    && r.bus_id == route.bus_id
                    && r.route_id != route.route_id
            })
            .count();
        if bus_routes >= usize::from(self.state.policy.max_targets_per_bus) {
            return Err(FanoutSpecError::BusFanoutLimitExceeded {
                plugin_id: route.plugin_id.clone(),
                bus_id: route.bus_id.clone(),
                limit: self.state.policy.max_targets_per_bus,
            });
        }

        match route.mode {
            ChannelMapMode::DirectPass => {
                if src_ch > dst_ch
                    && self.state.policy.overflow_action == OverflowAction::RejectRoute
                {
                    return Err(FanoutSpecError::ChannelMappingOverflow {
                        route_id: route.route_id.clone(),
                        source_channels: src_ch,
                        target_channels: dst_ch,
                    });
                }
            }
            ChannelMapMode::MonoSplit => {
                if !bus.supports_mono_split {
                    return Err(FanoutSpecError::MonoSplitUnsupported {
                        plugin_id: route.plugin_id.clone(),
                        bus_id: route.bus_id.clone(),
                    });
                }
                if dst_ch != 1 {
                    return Err(FanoutSpecError::IncompatibleLayoutMode {
                        route_id: route.route_id.clone(),
                        mode: route.mode.label_zh().to_string(),
                        source_channels: src_ch,
                        target_channels: dst_ch,
                    });
                }
            }
            ChannelMapMode::StereoPairFold => {
                if src_ch < 2 || dst_ch != 2 {
                    return Err(FanoutSpecError::IncompatibleLayoutMode {
                        route_id: route.route_id.clone(),
                        mode: route.mode.label_zh().to_string(),
                        source_channels: src_ch,
                        target_channels: dst_ch,
                    });
                }
            }
            ChannelMapMode::DownmixToMono => {
                if dst_ch != 1 {
                    return Err(FanoutSpecError::IncompatibleLayoutMode {
                        route_id: route.route_id.clone(),
                        mode: route.mode.label_zh().to_string(),
                        source_channels: src_ch,
                        target_channels: dst_ch,
                    });
                }
            }
            ChannelMapMode::UpmixCenter => {
                if src_ch != 1 || dst_ch < 2 {
                    return Err(FanoutSpecError::IncompatibleLayoutMode {
                        route_id: route.route_id.clone(),
                        mode: route.mode.label_zh().to_string(),
                        source_channels: src_ch,
                        target_channels: dst_ch,
                    });
                }
            }
            ChannelMapMode::ExplicitPairs => {
                if route.channel_maps.is_empty() {
                    return Err(FanoutSpecError::EmptyChannelMapping(route.route_id.clone()));
                }
                let mut pairs = BTreeSet::new();
                for m in &route.channel_maps {
                    if m.source_channel >= src_ch {
                        return Err(FanoutSpecError::InvalidChannelIndex {
                            bus_id: route.bus_id.clone(),
                            channel: m.source_channel,
                            total: src_ch,
                        });
                    }
                    if m.target_channel >= dst_ch {
                        return Err(FanoutSpecError::InvalidChannelIndex {
                            bus_id: route.target_id.clone(),
                            channel: m.target_channel,
                            total: dst_ch,
                        });
                    }
                    if m.gain_db_milli < -96000 || m.gain_db_milli > 24000 {
                        return Err(FanoutSpecError::InvalidGainDbMilli(m.gain_db_milli));
                    }
                    if !pairs.insert((m.source_channel, m.target_channel)) {
                        return Err(FanoutSpecError::DuplicateChannelPair {
                            route_id: route.route_id.clone(),
                            source_channel: m.source_channel,
                            target_channel: m.target_channel,
                        });
                    }
                }
            }
        }

        if self.state.policy.enforce_phase_safety && route.polarity_invert {
            let has_non_inverted_same_bus = self.state.routes.values().any(|other| {
                other.route_id != route.route_id
                    && other.plugin_id == route.plugin_id
                    && other.bus_id == route.bus_id
                    && other.target_id == route.target_id
                    && !other.polarity_invert
            });
            if has_non_inverted_same_bus {
                return Err(FanoutSpecError::PhaseSafetyViolation {
                    route_id: route.route_id.clone(),
                    source_channel: 0,
                    target_channel: 0,
                });
            }
        }

        Ok(())
    }

    pub fn bind_route(&mut self, route: FanoutRoute) -> Result<(), FanoutSpecError> {
        if self.state.routes.contains_key(&route.route_id) {
            return Err(FanoutSpecError::DuplicateRoute(route.route_id));
        }
        self.validate_route_binding(&route)?;
        self.push_undo();
        self.state.routes.insert(route.route_id.clone(), route);
        Ok(())
    }

    pub fn unbind_route(&mut self, route_id: &str) -> Result<(), FanoutSpecError> {
        let Some(route) = self.state.routes.get(route_id) else {
            return Err(FanoutSpecError::RouteNotFound(route_id.to_string()));
        };
        if route.locked && self.state.policy.preserve_locked_routes {
            return Err(FanoutSpecError::RouteLocked(route_id.to_string()));
        }
        self.push_undo();
        self.state.routes.remove(route_id);
        Ok(())
    }

    pub fn set_route_state(
        &mut self,
        route_id: &str,
        state: RouteState,
    ) -> Result<(), FanoutSpecError> {
        let Some(route) = self.state.routes.get(route_id) else {
            return Err(FanoutSpecError::RouteNotFound(route_id.to_string()));
        };
        if route.locked && self.state.policy.preserve_locked_routes {
            return Err(FanoutSpecError::RouteLocked(route_id.to_string()));
        }
        self.push_undo();
        if let Some(r) = self.state.routes.get_mut(route_id) {
            r.state = state;
        }
        Ok(())
    }

    pub fn set_route_gain_pan(
        &mut self,
        route_id: &str,
        gain_db_milli: i32,
        pan_permille: i16,
    ) -> Result<(), FanoutSpecError> {
        let Some(route) = self.state.routes.get(route_id) else {
            return Err(FanoutSpecError::RouteNotFound(route_id.to_string()));
        };
        if route.locked && self.state.policy.preserve_locked_routes {
            return Err(FanoutSpecError::RouteLocked(route_id.to_string()));
        }
        if gain_db_milli < -96000 || gain_db_milli > 24000 {
            return Err(FanoutSpecError::InvalidGainDbMilli(gain_db_milli));
        }
        if pan_permille < -1000 || pan_permille > 1000 {
            return Err(FanoutSpecError::InvalidPanPermille(pan_permille));
        }
        self.push_undo();
        if let Some(r) = self.state.routes.get_mut(route_id) {
            r.gain_db_milli = gain_db_milli;
            r.pan_permille = pan_permille;
        }
        Ok(())
    }

    pub fn set_route_locked(
        &mut self,
        route_id: &str,
        locked: bool,
    ) -> Result<(), FanoutSpecError> {
        if !self.state.routes.contains_key(route_id) {
            return Err(FanoutSpecError::RouteNotFound(route_id.to_string()));
        }
        self.push_undo();
        if let Some(r) = self.state.routes.get_mut(route_id) {
            r.locked = locked;
        }
        Ok(())
    }

    pub fn auto_fanout_plugin(
        &mut self,
        plugin_id: &str,
        target_prefix: &str,
        split_stereo_pairs: bool,
    ) -> Result<FanoutPlanResult, FanoutSpecError> {
        if !is_valid_id(target_prefix) {
            return Err(FanoutSpecError::InvalidIdentifier(
                target_prefix.to_string(),
            ));
        }
        let Some(profile) = self.state.plugins.get(plugin_id).cloned() else {
            return Err(FanoutSpecError::PluginNotFound(plugin_id.to_string()));
        };

        let mut created_targets = Vec::new();
        let mut created_routes = Vec::new();
        let mut skipped_buses = Vec::new();

        let existing_bound: BTreeSet<String> = self
            .state
            .routes
            .values()
            .filter(|r| r.plugin_id == plugin_id)
            .map(|r| r.bus_id.clone())
            .collect();

        let mut ordered_buses: Vec<&PluginAuxBus> = profile.buses.values().collect();
        ordered_buses.sort_by_key(|b| b.bus_index);

        let mut staged_targets = Vec::new();
        let mut staged_routes = Vec::new();

        for bus in ordered_buses {
            if !bus.is_active || existing_bound.contains(&bus.bus_id) {
                skipped_buses.push(bus.bus_id.clone());
                continue;
            }
            if split_stereo_pairs && bus.layout.channel_count() >= 2 && bus.supports_mono_split {
                for ch in 0..bus.layout.channel_count() {
                    let tid = format!("{}_{}_ch{}", target_prefix, bus.bus_id, ch + 1);
                    let rid = format!("rt_{}_{}_ch{}", plugin_id, bus.bus_id, ch + 1);
                    if !self.state.targets.contains_key(&tid) {
                        staged_targets.push(StemTarget {
                            target_id: tid.clone(),
                            name: format!("{} 声道{}", bus.name, ch + 1),
                            kind: StemTargetKind::AudioTrack,
                            layout: ChannelLayout::Mono,
                            locked: false,
                            accepts_multiple_sources: true,
                            group_tag: target_prefix.to_string(),
                        });
                        created_targets.push(tid.clone());
                    }
                    let mut route = FanoutRoute::new(
                        rid.clone(),
                        plugin_id,
                        bus.bus_id.clone(),
                        tid,
                        ChannelMapMode::MonoSplit,
                    );
                    route.channel_maps.push(ChannelMapping::new(ch, 0));
                    staged_routes.push(route);
                    created_routes.push(rid);
                }
            } else {
                let tid = format!("{}_{}", target_prefix, bus.bus_id);
                let rid = format!("rt_{}_{}", plugin_id, bus.bus_id);
                if !self.state.targets.contains_key(&tid) {
                    let kind = match bus.role {
                        AuxBusRole::Sidechain => StemTargetKind::SidechainInput,
                        AuxBusRole::Main => StemTargetKind::GroupStem,
                        _ => StemTargetKind::AudioTrack,
                    };
                    staged_targets.push(StemTarget {
                        target_id: tid.clone(),
                        name: bus.name.clone(),
                        kind,
                        layout: bus.layout,
                        locked: false,
                        accepts_multiple_sources: true,
                        group_tag: target_prefix.to_string(),
                    });
                    created_targets.push(tid.clone());
                }
                let route = FanoutRoute::new(
                    rid.clone(),
                    plugin_id,
                    bus.bus_id.clone(),
                    tid,
                    ChannelMapMode::DirectPass,
                );
                staged_routes.push(route);
                created_routes.push(rid);
            }
        }

        if staged_targets.is_empty() && staged_routes.is_empty() {
            return Ok(FanoutPlanResult {
                plugin_id: plugin_id.to_string(),
                created_targets,
                created_routes,
                skipped_buses,
            });
        }

        let mut next = self.state.clone();
        for t in staged_targets {
            t.validate()?;
            next.targets.entry(t.target_id.clone()).or_insert(t);
        }
        let temp_engine = Self {
            state: next.clone(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_history: 1,
        };
        let mut working = temp_engine;
        for r in staged_routes {
            if working.state.routes.contains_key(&r.route_id) {
                return Err(FanoutSpecError::DuplicateRoute(r.route_id));
            }
            working.validate_route_binding(&r)?;
            working.state.routes.insert(r.route_id.clone(), r);
        }

        self.push_undo();
        working.state.revision = self.state.revision;
        self.state = working.state;

        Ok(FanoutPlanResult {
            plugin_id: plugin_id.to_string(),
            created_targets,
            created_routes,
            skipped_buses,
        })
    }

    pub fn compute_channel_gain_matrix(
        &self,
        route_id: &str,
    ) -> Result<Vec<MatrixTap>, FanoutSpecError> {
        let Some(route) = self.state.routes.get(route_id) else {
            return Err(FanoutSpecError::RouteNotFound(route_id.to_string()));
        };
        let Some(plugin) = self.state.plugins.get(&route.plugin_id) else {
            return Err(FanoutSpecError::PluginNotFound(route.plugin_id.clone()));
        };
        let Some(bus) = plugin.buses.get(&route.bus_id) else {
            return Err(FanoutSpecError::BusNotFound {
                plugin_id: route.plugin_id.clone(),
                bus_id: route.bus_id.clone(),
            });
        };
        let Some(target) = self.state.targets.get(&route.target_id) else {
            return Err(FanoutSpecError::TargetNotFound(route.target_id.clone()));
        };

        let src_ch = bus.layout.channel_count();
        let dst_ch = target.layout.channel_count();
        let mut taps = Vec::new();

        match route.mode {
            ChannelMapMode::DirectPass => {
                let count = src_ch.min(dst_ch);
                for ch in 0..count {
                    taps.push(MatrixTap {
                        source_channel: ch,
                        target_channel: ch,
                        effective_gain_db_milli: route.gain_db_milli,
                        invert_phase: route.polarity_invert,
                    });
                }
                if src_ch > dst_ch
                    && self.state.policy.overflow_action == OverflowAction::DownmixRemainder
                {
                    for ch in dst_ch..src_ch {
                        taps.push(MatrixTap {
                            source_channel: ch,
                            target_channel: ch % dst_ch,
                            effective_gain_db_milli: route
                                .gain_db_milli
                                .saturating_add(self.state.policy.mono_fold_compensation_db_milli),
                            invert_phase: route.polarity_invert,
                        });
                    }
                }
            }
            ChannelMapMode::MonoSplit => {
                if let Some(first) = route.channel_maps.first() {
                    taps.push(MatrixTap {
                        source_channel: first.source_channel,
                        target_channel: 0,
                        effective_gain_db_milli: route
                            .gain_db_milli
                            .saturating_add(first.gain_db_milli),
                        invert_phase: route.polarity_invert ^ first.invert_phase,
                    });
                } else {
                    taps.push(MatrixTap {
                        source_channel: 0,
                        target_channel: 0,
                        effective_gain_db_milli: route.gain_db_milli,
                        invert_phase: route.polarity_invert,
                    });
                }
            }
            ChannelMapMode::StereoPairFold => {
                for ch in 0..src_ch {
                    taps.push(MatrixTap {
                        source_channel: ch,
                        target_channel: ch % 2,
                        effective_gain_db_milli: route.gain_db_milli,
                        invert_phase: route.polarity_invert,
                    });
                }
            }
            ChannelMapMode::DownmixToMono => {
                let comp = if src_ch > 1 {
                    self.state.policy.mono_fold_compensation_db_milli
                } else {
                    0
                };
                for ch in 0..src_ch {
                    taps.push(MatrixTap {
                        source_channel: ch,
                        target_channel: 0,
                        effective_gain_db_milli: route.gain_db_milli.saturating_add(comp),
                        invert_phase: route.polarity_invert,
                    });
                }
            }
            ChannelMapMode::UpmixCenter => {
                for ch in 0..dst_ch.min(2) {
                    taps.push(MatrixTap {
                        source_channel: 0,
                        target_channel: ch,
                        effective_gain_db_milli: route
                            .gain_db_milli
                            .saturating_add(self.state.policy.mono_fold_compensation_db_milli),
                        invert_phase: route.polarity_invert,
                    });
                }
            }
            ChannelMapMode::ExplicitPairs => {
                for m in &route.channel_maps {
                    taps.push(MatrixTap {
                        source_channel: m.source_channel,
                        target_channel: m.target_channel,
                        effective_gain_db_milli: route
                            .gain_db_milli
                            .saturating_add(m.gain_db_milli),
                        invert_phase: route.polarity_invert ^ m.invert_phase,
                    });
                }
            }
        }
        Ok(taps)
    }

    pub fn resolve_effective_routing(
        &self,
        plugin_id: &str,
    ) -> Result<Vec<EffectiveRouteEntry>, FanoutSpecError> {
        if !self.state.plugins.contains_key(plugin_id) {
            return Err(FanoutSpecError::PluginNotFound(plugin_id.to_string()));
        }
        let has_solo = self
            .state
            .routes
            .values()
            .any(|r| r.plugin_id == plugin_id && r.state == RouteState::Soloed);

        let mut routes: Vec<&FanoutRoute> = self
            .state
            .routes
            .values()
            .filter(|r| r.plugin_id == plugin_id)
            .collect();
        routes.sort_by_key(|r| (r.priority, r.route_id.as_str()));

        let mut entries = Vec::with_capacity(routes.len());
        for route in routes {
            let taps = self.compute_channel_gain_matrix(&route.route_id)?;
            let audible = if has_solo {
                route.state == RouteState::Soloed
            } else {
                route.state.is_audible()
            };
            entries.push(EffectiveRouteEntry {
                route_id: route.route_id.clone(),
                plugin_id: route.plugin_id.clone(),
                bus_id: route.bus_id.clone(),
                target_id: route.target_id.clone(),
                mode: route.mode,
                state: route.state,
                audible,
                taps,
            });
        }
        Ok(entries)
    }

    pub fn detect_conflicts(&self) -> Vec<FanoutConflict> {
        let mut conflicts = Vec::new();

        let mut target_sources: BTreeMap<&str, Vec<&FanoutRoute>> = BTreeMap::new();
        for route in self.state.routes.values() {
            target_sources
                .entry(route.target_id.as_str())
                .or_default()
                .push(route);
        }

        for (tid, routes) in target_sources {
            if routes.len() > 1 {
                let has_pos = routes.iter().any(|r| !r.polarity_invert);
                let has_neg = routes.iter().any(|r| r.polarity_invert);
                if has_pos && has_neg {
                    conflicts.push(FanoutConflict {
                        severity: ConflictSeverity::Warning,
                        code: "PHASE_MIX".to_string(),
                        message_zh: format!(
                            "目标分轨 '{}' 同时汇入正相与反相路由，请核查相位抵消风险",
                            tid
                        ),
                    });
                }
            }
        }

        for (pid, profile) in &self.state.plugins {
            let mapped_buses: BTreeSet<&str> = self
                .state
                .routes
                .values()
                .filter(|r| r.plugin_id == *pid)
                .map(|r| r.bus_id.as_str())
                .collect();
            for (bid, bus) in &profile.buses {
                if bus.is_active && !mapped_buses.contains(bid.as_str()) {
                    let severity = match self.state.policy.default_unmapped_action {
                        UnmappedBusAction::FailValidation => ConflictSeverity::Error,
                        UnmappedBusAction::DropSilent => ConflictSeverity::Warning,
                        _ => ConflictSeverity::Info,
                    };
                    conflicts.push(FanoutConflict {
                        severity,
                        code: "UNMAPPED_BUS".to_string(),
                        message_zh: format!(
                            "插件 '{}' 的活动总线 '{}' 尚未绑定任何扇出目标",
                            pid, bid
                        ),
                    });
                }
            }
        }

        conflicts
    }

    pub fn audit(&self) -> FanoutAuditReport {
        let active_route_count = self
            .state
            .routes
            .values()
            .filter(|r| r.state.is_audible())
            .count();
        let locked_route_count = self.state.routes.values().filter(|r| r.locked).count();

        let mut unmapped_active_buses = Vec::new();
        for (pid, profile) in &self.state.plugins {
            let mapped_buses: BTreeSet<&str> = self
                .state
                .routes
                .values()
                .filter(|r| r.plugin_id == *pid)
                .map(|r| r.bus_id.as_str())
                .collect();
            for (bid, bus) in &profile.buses {
                if bus.is_active && !mapped_buses.contains(bid.as_str()) {
                    unmapped_active_buses.push((pid.clone(), bid.clone()));
                }
            }
        }

        let used_targets: BTreeSet<&str> = self
            .state
            .routes
            .values()
            .map(|r| r.target_id.as_str())
            .collect();
        let orphan_targets: Vec<String> = self
            .state
            .targets
            .keys()
            .filter(|tid| !used_targets.contains(tid.as_str()))
            .cloned()
            .collect();

        let conflicts = self.detect_conflicts();
        let mut penalty: u32 = 0;
        for c in &conflicts {
            match c.severity {
                ConflictSeverity::Error => penalty = penalty.saturating_add(2500),
                ConflictSeverity::Warning => penalty = penalty.saturating_add(800),
                ConflictSeverity::Info => penalty = penalty.saturating_add(150),
            }
        }
        penalty = penalty.saturating_add((orphan_targets.len() as u32).saturating_mul(100));
        let health_score_bps = 10000u32.saturating_sub(penalty) as u16;

        FanoutAuditReport {
            revision: self.state.revision,
            plugin_count: self.state.plugins.len(),
            target_count: self.state.targets.len(),
            route_count: self.state.routes.len(),
            active_route_count,
            locked_route_count,
            unmapped_active_buses,
            orphan_targets,
            conflicts,
            health_score_bps,
            checksum: self.state.compute_checksum(),
        }
    }

    pub fn capture_snapshot(&self) -> FanoutSnapshot {
        FanoutSnapshot {
            schema_version: 1,
            revision: self.state.revision,
            policy: self.state.policy.clone(),
            plugins: self.state.plugins.clone(),
            targets: self.state.targets.clone(),
            routes: self.state.routes.clone(),
            checksum: self.state.compute_checksum(),
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: &FanoutSnapshot) -> Result<(), FanoutSpecError> {
        if snapshot.schema_version != 1 {
            return Err(FanoutSpecError::SnapshotVersionMismatch {
                expected: 1,
                actual: snapshot.schema_version,
            });
        }
        let candidate = EngineState {
            revision: snapshot.revision,
            policy: snapshot.policy.clone(),
            plugins: snapshot.plugins.clone(),
            targets: snapshot.targets.clone(),
            routes: snapshot.routes.clone(),
        };
        let actual_checksum = candidate.compute_checksum();
        if actual_checksum != snapshot.checksum {
            return Err(FanoutSpecError::SnapshotChecksumMismatch {
                expected: snapshot.checksum,
                actual: actual_checksum,
            });
        }
        candidate.policy.validate()?;
        self.push_undo();
        self.state = candidate;
        Ok(())
    }

    pub fn undo(&mut self) -> Result<(), FanoutSpecError> {
        let Some(prev) = self.undo_stack.pop() else {
            return Err(FanoutSpecError::EmptyUndoStack);
        };
        let current = std::mem::replace(&mut self.state, prev);
        self.redo_stack.push(current);
        Ok(())
    }

    pub fn redo(&mut self) -> Result<(), FanoutSpecError> {
        let Some(next) = self.redo_stack.pop() else {
            return Err(FanoutSpecError::EmptyRedoStack);
        };
        let current = std::mem::replace(&mut self.state, next);
        self.undo_stack.push(current);
        Ok(())
    }

    pub fn render_summary_zh(&self) -> String {
        let report = self.audit();
        format!(
            "插件辅助输出扇出状态：修订号={}，插件={}，目标分轨={}，路由={}/{}，锁定路由={}，未映射活动总线={}，健康度={}bps，校验和={:#018x}",
            report.revision,
            report.plugin_count,
            report.target_count,
            report.active_route_count,
            report.route_count,
            report.locked_route_count,
            report.unmapped_active_buses.len(),
            report.health_score_bps,
            report.checksum,
        )
    }
}

pub fn diff_snapshots(base: &FanoutSnapshot, next: &FanoutSnapshot) -> SnapshotDiff {
    let added_plugins = next
        .plugins
        .keys()
        .filter(|k| !base.plugins.contains_key(*k))
        .cloned()
        .collect();
    let removed_plugins = base
        .plugins
        .keys()
        .filter(|k| !next.plugins.contains_key(*k))
        .cloned()
        .collect();
    let added_targets = next
        .targets
        .keys()
        .filter(|k| !base.targets.contains_key(*k))
        .cloned()
        .collect();
    let removed_targets = base
        .targets
        .keys()
        .filter(|k| !next.targets.contains_key(*k))
        .cloned()
        .collect();
    let added_routes = next
        .routes
        .keys()
        .filter(|k| !base.routes.contains_key(*k))
        .cloned()
        .collect();
    let removed_routes = base
        .routes
        .keys()
        .filter(|k| !next.routes.contains_key(*k))
        .cloned()
        .collect();
    let modified_routes = next
        .routes
        .iter()
        .filter(|(k, v)| base.routes.get(*k).is_some_and(|old| old != *v))
        .map(|(k, _)| k.clone())
        .collect();

    SnapshotDiff {
        added_plugins,
        removed_plugins,
        added_targets,
        removed_targets,
        added_routes,
        removed_routes,
        modified_routes,
    }
}

#[cfg(test)]
mod tests;
