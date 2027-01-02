use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusDirection {
    Input,
    Output,
}

impl BusDirection {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Input => "输入",
            Self::Output => "输出",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuxBusRole {
    Sidechain,
    StemOutput,
    AuxReturn,
    MonitorFeed,
    Talkback,
    CueMix,
    Custom,
}

impl AuxBusRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sidechain => "侧链输入",
            Self::StemOutput => "分轨输出",
            Self::AuxReturn => "辅助返回",
            Self::MonitorFeed => "监听馈送",
            Self::Talkback => "对讲通道",
            Self::CueMix => "返听混音",
            Self::Custom => "自定义辅助总线",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginFormat {
    Vst3,
    Clap,
    AudioUnit,
    Native,
}

impl PluginFormat {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Vst3 => "VST3",
            Self::Clap => "CLAP",
            Self::AudioUnit => "AudioUnit",
            Self::Native => "原生插件",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusRequirement {
    Required,
    Optional,
    DisabledByDefault,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelPosition {
    Mono,
    Left,
    Right,
    Center,
    Lfe,
    LeftSurround,
    RightSurround,
    LeftRear,
    RightRear,
    LeftTopFront,
    RightTopFront,
    LeftTopRear,
    RightTopRear,
    AmbisonicAcn(u8),
}

impl ChannelPosition {
    pub fn code(self) -> String {
        match self {
            Self::Mono => "M".to_string(),
            Self::Left => "L".to_string(),
            Self::Right => "R".to_string(),
            Self::Center => "C".to_string(),
            Self::Lfe => "LFE".to_string(),
            Self::LeftSurround => "Ls".to_string(),
            Self::RightSurround => "Rs".to_string(),
            Self::LeftRear => "Lrs".to_string(),
            Self::RightRear => "Rrs".to_string(),
            Self::LeftTopFront => "Ltf".to_string(),
            Self::RightTopFront => "Rtf".to_string(),
            Self::LeftTopRear => "Ltr".to_string(),
            Self::RightTopRear => "Rtr".to_string(),
            Self::AmbisonicAcn(index) => format!("ACN{index}"),
        }
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_ambisonic(self) -> bool {
        matches!(self, Self::AmbisonicAcn(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelLayout {
    Named {
        name: String,
        positions: Vec<ChannelPosition>,
    },
    Discrete {
        channels: usize,
    },
}

impl ChannelLayout {
    pub fn mono() -> Self {
        Self::Named {
            name: "1.0 单声道".to_string(),
            positions: vec![ChannelPosition::Mono],
        }
    }

    pub fn stereo() -> Self {
        Self::Named {
            name: "2.0 立体声".to_string(),
            positions: vec![ChannelPosition::Left, ChannelPosition::Right],
        }
    }

    pub fn lcr() -> Self {
        Self::Named {
            name: "3.0 左中右".to_string(),
            positions: vec![
                ChannelPosition::Left,
                ChannelPosition::Right,
                ChannelPosition::Center,
            ],
        }
    }

    pub fn quad() -> Self {
        Self::Named {
            name: "4.0 四声道".to_string(),
            positions: vec![
                ChannelPosition::Left,
                ChannelPosition::Right,
                ChannelPosition::LeftSurround,
                ChannelPosition::RightSurround,
            ],
        }
    }

    pub fn surround_5_1() -> Self {
        Self::Named {
            name: "5.1 环绕声".to_string(),
            positions: vec![
                ChannelPosition::Left,
                ChannelPosition::Right,
                ChannelPosition::Center,
                ChannelPosition::Lfe,
                ChannelPosition::LeftSurround,
                ChannelPosition::RightSurround,
            ],
        }
    }

    pub fn surround_7_1() -> Self {
        Self::Named {
            name: "7.1 环绕声".to_string(),
            positions: vec![
                ChannelPosition::Left,
                ChannelPosition::Right,
                ChannelPosition::Center,
                ChannelPosition::Lfe,
                ChannelPosition::LeftSurround,
                ChannelPosition::RightSurround,
                ChannelPosition::LeftRear,
                ChannelPosition::RightRear,
            ],
        }
    }

    pub fn atmos_7_1_4() -> Self {
        Self::Named {
            name: "7.1.4 沉浸声".to_string(),
            positions: vec![
                ChannelPosition::Left,
                ChannelPosition::Right,
                ChannelPosition::Center,
                ChannelPosition::Lfe,
                ChannelPosition::LeftSurround,
                ChannelPosition::RightSurround,
                ChannelPosition::LeftRear,
                ChannelPosition::RightRear,
                ChannelPosition::LeftTopFront,
                ChannelPosition::RightTopFront,
                ChannelPosition::LeftTopRear,
                ChannelPosition::RightTopRear,
            ],
        }
    }

    pub fn ambisonics_order(order: u8) -> Result<Self, NegotiateError> {
        if order > 7 {
            return Err(NegotiateError::InvalidLayout {
                reason_zh: format!("Ambisonics 阶数超出上限 7，当前为 {order}"),
            });
        }
        let total = (usize::from(order) + 1) * (usize::from(order) + 1);
        let mut positions = Vec::with_capacity(total);
        for index in 0..total {
            let acn = u8::try_from(index).map_err(|_| NegotiateError::InvalidLayout {
                reason_zh: "Ambisonics 声道索引溢出".to_string(),
            })?;
            positions.push(ChannelPosition::AmbisonicAcn(acn));
        }
        Ok(Self::Named {
            name: format!("Ambisonics {order} 阶"),
            positions,
        })
    }

    pub fn discrete(channels: usize) -> Result<Self, NegotiateError> {
        if channels == 0 || channels > 64 {
            return Err(NegotiateError::InvalidLayout {
                reason_zh: format!("离散声道数必须在 1 到 64 之间，当前为 {channels}"),
            });
        }
        Ok(Self::Discrete { channels })
    }

    pub fn channel_count(&self) -> usize {
        match self {
            Self::Named { positions, .. } => positions.len(),
            Self::Discrete { channels } => *channels,
        }
    }

    pub fn is_discrete(&self) -> bool {
        matches!(self, Self::Discrete { .. })
    }

    pub fn has_lfe(&self) -> bool {
        match self {
            Self::Named { positions, .. } => positions.iter().any(|pos| pos.is_lfe()),
            Self::Discrete { .. } => false,
        }
    }

    pub fn is_ambisonic(&self) -> bool {
        match self {
            Self::Named { positions, .. } => {
                !positions.is_empty() && positions.iter().all(|pos| pos.is_ambisonic())
            }
            Self::Discrete { .. } => false,
        }
    }

    pub fn display_name(&self) -> String {
        match self {
            Self::Named { name, .. } => name.clone(),
            Self::Discrete { channels } => format!("{channels} 声道离散"),
        }
    }

    pub fn positions_slice(&self) -> &[ChannelPosition] {
        match self {
            Self::Named { positions, .. } => positions.as_slice(),
            Self::Discrete { .. } => &[],
        }
    }

    pub fn validate(&self) -> Result<(), NegotiateError> {
        match self {
            Self::Named { name, positions } => {
                if name.trim().is_empty() {
                    return Err(NegotiateError::InvalidLayout {
                        reason_zh: "声道布局名称不能为空".to_string(),
                    });
                }
                if positions.is_empty() || positions.len() > 64 {
                    return Err(NegotiateError::InvalidLayout {
                        reason_zh: format!(
                            "命名声道布局声道数必须在 1 到 64 之间，当前为 {}",
                            positions.len()
                        ),
                    });
                }
                let mut seen = BTreeSet::new();
                for pos in positions {
                    if !seen.insert(*pos) {
                        return Err(NegotiateError::InvalidLayout {
                            reason_zh: format!("声道布局 {name} 存在重复声道位置 {}", pos.code()),
                        });
                    }
                }
                Ok(())
            }
            Self::Discrete { channels } => {
                if *channels == 0 || *channels > 64 {
                    return Err(NegotiateError::InvalidLayout {
                        reason_zh: format!("离散声道数必须在 1 到 64 之间，当前为 {channels}"),
                    });
                }
                Ok(())
            }
        }
    }

    pub fn same_position_set(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Named {
                    positions: left, ..
                },
                Self::Named {
                    positions: right, ..
                },
            ) => {
                if left.len() != right.len() {
                    return false;
                }
                let left_set: BTreeSet<ChannelPosition> = left.iter().copied().collect();
                let right_set: BTreeSet<ChannelPosition> = right.iter().copied().collect();
                left_set == right_set
            }
            (Self::Discrete { channels: left }, Self::Discrete { channels: right }) => {
                left == right
            }
            _ => false,
        }
    }

    pub fn exact_topology_match(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Named {
                    positions: left, ..
                },
                Self::Named {
                    positions: right, ..
                },
            ) => left == right,
            (Self::Discrete { channels: left }, Self::Discrete { channels: right }) => {
                left == right
            }
            _ => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AdaptationKind {
    ExactMatch,
    LayoutReordered,
    DownmixFold,
    UpmixZeroPad,
    MonoToStereoMirror,
    DiscreteBridge,
    Deactivated,
}

impl AdaptationKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ExactMatch => "精确匹配",
            Self::LayoutReordered => "声道顺序重排",
            Self::DownmixFold => "下混折叠",
            Self::UpmixZeroPad => "上混补零",
            Self::MonoToStereoMirror => "单声道镜像立体声",
            Self::DiscreteBridge => "离散通道桥接",
            Self::Deactivated => "已停用",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelRoute {
    pub src_index: usize,
    pub dst_index: usize,
    pub gain_db_milli: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuxBusDescriptor {
    pub bus_id: String,
    pub name: String,
    pub direction: BusDirection,
    pub role: AuxBusRole,
    pub requirement: BusRequirement,
    pub supported_layouts: Vec<ChannelLayout>,
    pub default_layout: ChannelLayout,
    pub supports_dynamic_activation: bool,
    pub requires_main_layout_match: bool,
    pub min_channels: usize,
    pub max_channels: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PluginAuxLayoutSpec {
    pub plugin_id: String,
    pub format: PluginFormat,
    pub main_input: Option<ChannelLayout>,
    pub main_output: Option<ChannelLayout>,
    pub aux_buses: Vec<AuxBusDescriptor>,
    pub max_active_aux_inputs: usize,
    pub max_active_aux_outputs: usize,
    pub allow_channel_folding: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuxBusRequest {
    pub bus_id: String,
    pub desired_layout: ChannelLayout,
    pub activate: bool,
    pub priority: u8,
    pub preferred_fallback: Option<ChannelLayout>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegotiationPolicy {
    pub strict_main_match: bool,
    pub allow_downmix_fallback: bool,
    pub allow_upmix_fallback: bool,
    pub allow_mono_to_stereo_mirror: bool,
    pub allow_disable_optional: bool,
    pub allow_discrete_fallback: bool,
    pub max_total_aux_channels: usize,
    pub preserve_lfe_channel: bool,
    pub deterministic_tie_break: bool,
}

impl NegotiationPolicy {
    pub fn strict_policy() -> Self {
        Self {
            strict_main_match: true,
            allow_downmix_fallback: false,
            allow_upmix_fallback: false,
            allow_mono_to_stereo_mirror: false,
            allow_disable_optional: false,
            allow_discrete_fallback: false,
            max_total_aux_channels: 64,
            preserve_lfe_channel: true,
            deterministic_tie_break: true,
        }
    }

    pub fn balanced_policy() -> Self {
        Self {
            strict_main_match: false,
            allow_downmix_fallback: true,
            allow_upmix_fallback: true,
            allow_mono_to_stereo_mirror: true,
            allow_disable_optional: true,
            allow_discrete_fallback: true,
            max_total_aux_channels: 64,
            preserve_lfe_channel: true,
            deterministic_tie_break: true,
        }
    }

    pub fn flexible_live_policy() -> Self {
        Self {
            strict_main_match: false,
            allow_downmix_fallback: true,
            allow_upmix_fallback: true,
            allow_mono_to_stereo_mirror: true,
            allow_disable_optional: true,
            allow_discrete_fallback: true,
            max_total_aux_channels: 32,
            preserve_lfe_channel: false,
            deterministic_tie_break: true,
        }
    }

    pub fn surround_post_policy() -> Self {
        Self {
            strict_main_match: true,
            allow_downmix_fallback: true,
            allow_upmix_fallback: false,
            allow_mono_to_stereo_mirror: false,
            allow_disable_optional: true,
            allow_discrete_fallback: false,
            max_total_aux_channels: 128,
            preserve_lfe_channel: true,
            deterministic_tie_break: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegotiatedAuxBus {
    pub bus_id: String,
    pub direction: BusDirection,
    pub role: AuxBusRole,
    pub active: bool,
    pub requested_layout: ChannelLayout,
    pub negotiated_layout: Option<ChannelLayout>,
    pub adaptation: AdaptationKind,
    pub routes: Vec<ChannelRoute>,
    pub warnings_zh: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegotiationPlan {
    pub plugin_id: String,
    pub format: PluginFormat,
    pub buses: BTreeMap<String, NegotiatedAuxBus>,
    pub total_input_channels: usize,
    pub total_output_channels: usize,
    pub active_aux_inputs: usize,
    pub active_aux_outputs: usize,
    pub fingerprint: u64,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayoutAuditIssue {
    pub code: String,
    pub bus_id: Option<String>,
    pub severity: AuditSeverity,
    pub message_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanDiff {
    pub activated_buses: Vec<String>,
    pub deactivated_buses: Vec<String>,
    pub changed_layout_buses: Vec<String>,
    pub input_channel_delta: isize,
    pub output_channel_delta: isize,
    pub breaks_existing_routing: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NegotiateError {
    InvalidSpec {
        reason_zh: String,
    },
    InvalidLayout {
        reason_zh: String,
    },
    DuplicateBusId {
        bus_id: String,
    },
    DuplicateRequest {
        bus_id: String,
    },
    UnknownBusId {
        bus_id: String,
    },
    MainLayoutMismatch {
        bus_id: String,
        detail_zh: String,
    },
    IncompatibleLayout {
        bus_id: String,
        detail_zh: String,
    },
    RequiredBusInactive {
        bus_id: String,
    },
    ChannelBudgetExceeded {
        requested: usize,
        limit: usize,
    },
    ActiveBusQuotaExceeded {
        direction: BusDirection,
        requested: usize,
        limit: usize,
    },
}

impl NegotiateError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidSpec { reason_zh } => format!("插件辅助总线规范无效：{reason_zh}"),
            Self::InvalidLayout { reason_zh } => format!("声道布局定义无效：{reason_zh}"),
            Self::DuplicateBusId { bus_id } => format!("插件声明了重复的辅助总线标识：{bus_id}"),
            Self::DuplicateRequest { bus_id } => format!("宿主提交了重复的总线协商请求：{bus_id}"),
            Self::UnknownBusId { bus_id } => format!("请求引用了不存在的辅助总线标识：{bus_id}"),
            Self::MainLayoutMismatch { bus_id, detail_zh } => {
                format!("辅助总线 {bus_id} 与主总线布局不匹配：{detail_zh}")
            }
            Self::IncompatibleLayout { bus_id, detail_zh } => {
                format!("辅助总线 {bus_id} 声道布局无法协商：{detail_zh}")
            }
            Self::RequiredBusInactive { bus_id } => {
                format!("必选辅助总线 {bus_id} 未能保持激活状态")
            }
            Self::ChannelBudgetExceeded { requested, limit } => {
                format!("辅助总线总声道数超出上限：请求 {requested}，上限 {limit}")
            }
            Self::ActiveBusQuotaExceeded {
                direction,
                requested,
                limit,
            } => format!(
                "激活的{}辅助总线数量超出上限：请求 {requested}，上限 {limit}",
                direction.label_zh()
            ),
        }
    }
}

impl fmt::Display for NegotiateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for NegotiateError {}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(1099511628211);
    }
    hash
}

fn hash_layout(hash: u64, layout: &ChannelLayout) -> u64 {
    let mut h = fnv1a_update(hash, b"L:");
    match layout {
        ChannelLayout::Named { name, positions } => {
            h = fnv1a_update(h, b"N:");
            h = fnv1a_update(h, name.as_bytes());
            for pos in positions {
                h = fnv1a_update(h, b",");
                h = fnv1a_update(h, pos.code().as_bytes());
            }
        }
        ChannelLayout::Discrete { channels } => {
            h = fnv1a_update(h, b"D:");
            h = fnv1a_update(h, &channels.to_le_bytes());
        }
    }
    h
}

pub fn compute_plan_fingerprint(plan: &NegotiationPlan) -> u64 {
    let mut hash = 14695981039346656037u64;
    hash = fnv1a_update(hash, plan.plugin_id.as_bytes());
    hash = fnv1a_update(hash, plan.format.label_zh().as_bytes());
    hash = fnv1a_update(hash, &plan.total_input_channels.to_le_bytes());
    hash = fnv1a_update(hash, &plan.total_output_channels.to_le_bytes());
    hash = fnv1a_update(hash, &plan.active_aux_inputs.to_le_bytes());
    hash = fnv1a_update(hash, &plan.active_aux_outputs.to_le_bytes());
    for (bus_id, bus) in &plan.buses {
        hash = fnv1a_update(hash, b"|BUS:");
        hash = fnv1a_update(hash, bus_id.as_bytes());
        hash = fnv1a_update(hash, bus.direction.label_zh().as_bytes());
        hash = fnv1a_update(hash, bus.role.label_zh().as_bytes());
        hash = fnv1a_update(hash, &[u8::from(bus.active)]);
        hash = hash_layout(hash, &bus.requested_layout);
        if let Some(layout) = &bus.negotiated_layout {
            hash = fnv1a_update(hash, b"=>");
            hash = hash_layout(hash, layout);
        }
        hash = fnv1a_update(hash, bus.adaptation.label_zh().as_bytes());
        for route in &bus.routes {
            hash = fnv1a_update(hash, &route.src_index.to_le_bytes());
            hash = fnv1a_update(hash, &route.dst_index.to_le_bytes());
            hash = fnv1a_update(hash, &route.gain_db_milli.to_le_bytes());
        }
    }
    hash
}

pub fn verify_plan_fingerprint(plan: &NegotiationPlan) -> bool {
    compute_plan_fingerprint(plan) == plan.fingerprint
}

pub fn validate_plugin_spec(spec: &PluginAuxLayoutSpec) -> Result<(), NegotiateError> {
    if spec.plugin_id.trim().is_empty() {
        return Err(NegotiateError::InvalidSpec {
            reason_zh: "插件标识不能为空".to_string(),
        });
    }
    if let Some(layout) = &spec.main_input {
        layout.validate()?;
    }
    if let Some(layout) = &spec.main_output {
        layout.validate()?;
    }
    let mut seen_ids = BTreeSet::new();
    for bus in &spec.aux_buses {
        if bus.bus_id.trim().is_empty() {
            return Err(NegotiateError::InvalidSpec {
                reason_zh: "辅助总线标识不能为空".to_string(),
            });
        }
        if !seen_ids.insert(bus.bus_id.clone()) {
            return Err(NegotiateError::DuplicateBusId {
                bus_id: bus.bus_id.clone(),
            });
        }
        if bus.name.trim().is_empty() {
            return Err(NegotiateError::InvalidSpec {
                reason_zh: format!("辅助总线 {} 名称不能为空", bus.bus_id),
            });
        }
        if bus.supported_layouts.is_empty() {
            return Err(NegotiateError::InvalidSpec {
                reason_zh: format!("辅助总线 {} 未声明任何受支持的声道布局", bus.bus_id),
            });
        }
        if bus.min_channels == 0 || bus.min_channels > bus.max_channels {
            return Err(NegotiateError::InvalidSpec {
                reason_zh: format!(
                    "辅助总线 {} 的声道范围非法：{}-{}",
                    bus.bus_id, bus.min_channels, bus.max_channels
                ),
            });
        }
        bus.default_layout.validate()?;
        for layout in &bus.supported_layouts {
            layout.validate()?;
            let count = layout.channel_count();
            if count < bus.min_channels || count > bus.max_channels {
                return Err(NegotiateError::InvalidSpec {
                    reason_zh: format!(
                        "辅助总线 {} 支持的布局 {} 声道数 {count} 超出范围 {}-{}",
                        bus.bus_id,
                        layout.display_name(),
                        bus.min_channels,
                        bus.max_channels
                    ),
                });
            }
        }
        if !bus
            .supported_layouts
            .iter()
            .any(|item| item.exact_topology_match(&bus.default_layout))
        {
            return Err(NegotiateError::InvalidSpec {
                reason_zh: format!("辅助总线 {} 的默认布局不在支持列表中", bus.bus_id),
            });
        }
    }
    Ok(())
}

pub fn build_channel_matrix(
    src: &ChannelLayout,
    dst: &ChannelLayout,
    policy: &NegotiationPolicy,
) -> Option<(AdaptationKind, Vec<ChannelRoute>)> {
    if src.exact_topology_match(dst) {
        let mut routes = Vec::with_capacity(src.channel_count());
        for idx in 0..src.channel_count() {
            routes.push(ChannelRoute {
                src_index: idx,
                dst_index: idx,
                gain_db_milli: 0,
            });
        }
        return Some((AdaptationKind::ExactMatch, routes));
    }

    if src.same_position_set(dst) {
        let src_positions = src.positions_slice();
        let dst_positions = dst.positions_slice();
        let mut routes = Vec::with_capacity(dst_positions.len());
        for (dst_idx, dst_pos) in dst_positions.iter().enumerate() {
            if let Some(src_idx) = src_positions.iter().position(|item| item == dst_pos) {
                routes.push(ChannelRoute {
                    src_index: src_idx,
                    dst_index: dst_idx,
                    gain_db_milli: 0,
                });
            }
        }
        return Some((AdaptationKind::LayoutReordered, routes));
    }

    let src_positions = src.positions_slice();
    let dst_positions = dst.positions_slice();

    if policy.allow_mono_to_stereo_mirror
        && src_positions == [ChannelPosition::Mono]
        && dst_positions == [ChannelPosition::Left, ChannelPosition::Right]
    {
        return Some((
            AdaptationKind::MonoToStereoMirror,
            vec![
                ChannelRoute {
                    src_index: 0,
                    dst_index: 0,
                    gain_db_milli: -3010,
                },
                ChannelRoute {
                    src_index: 0,
                    dst_index: 1,
                    gain_db_milli: -3010,
                },
            ],
        ));
    }

    if policy.allow_discrete_fallback && (src.is_discrete() || dst.is_discrete()) {
        let mapped = src.channel_count().min(dst.channel_count());
        let mut routes = Vec::with_capacity(mapped);
        for idx in 0..mapped {
            routes.push(ChannelRoute {
                src_index: idx,
                dst_index: idx,
                gain_db_milli: 0,
            });
        }
        return Some((AdaptationKind::DiscreteBridge, routes));
    }

    if src.is_ambisonic() || dst.is_ambisonic() {
        if src.channel_count() > dst.channel_count() && policy.allow_downmix_fallback {
            let mut routes = Vec::with_capacity(dst.channel_count());
            for idx in 0..dst.channel_count() {
                routes.push(ChannelRoute {
                    src_index: idx,
                    dst_index: idx,
                    gain_db_milli: 0,
                });
            }
            return Some((AdaptationKind::DownmixFold, routes));
        }
        if src.channel_count() < dst.channel_count() && policy.allow_upmix_fallback {
            let mut routes = Vec::with_capacity(src.channel_count());
            for idx in 0..src.channel_count() {
                routes.push(ChannelRoute {
                    src_index: idx,
                    dst_index: idx,
                    gain_db_milli: 0,
                });
            }
            return Some((AdaptationKind::UpmixZeroPad, routes));
        }
        return None;
    }

    if src.channel_count() > dst.channel_count() && policy.allow_downmix_fallback {
        let mut routes = Vec::new();
        for (src_idx, src_pos) in src_positions.iter().enumerate() {
            if src_pos.is_lfe() && !policy.preserve_lfe_channel {
                continue;
            }
            if let Some(dst_idx) = dst_positions.iter().position(|item| item == src_pos) {
                routes.push(ChannelRoute {
                    src_index: src_idx,
                    dst_index: dst_idx,
                    gain_db_milli: 0,
                });
                continue;
            }
            if dst_positions == [ChannelPosition::Mono] {
                routes.push(ChannelRoute {
                    src_index: src_idx,
                    dst_index: 0,
                    gain_db_milli: -3010,
                });
                continue;
            }
            if let (Some(l_idx), Some(r_idx)) = (
                dst_positions
                    .iter()
                    .position(|item| *item == ChannelPosition::Left),
                dst_positions
                    .iter()
                    .position(|item| *item == ChannelPosition::Right),
            ) {
                match src_pos {
                    ChannelPosition::Center => {
                        routes.push(ChannelRoute {
                            src_index: src_idx,
                            dst_index: l_idx,
                            gain_db_milli: -3010,
                        });
                        routes.push(ChannelRoute {
                            src_index: src_idx,
                            dst_index: r_idx,
                            gain_db_milli: -3010,
                        });
                    }
                    ChannelPosition::LeftSurround
                    | ChannelPosition::LeftRear
                    | ChannelPosition::LeftTopFront
                    | ChannelPosition::LeftTopRear => {
                        routes.push(ChannelRoute {
                            src_index: src_idx,
                            dst_index: l_idx,
                            gain_db_milli: -3010,
                        });
                    }
                    ChannelPosition::RightSurround
                    | ChannelPosition::RightRear
                    | ChannelPosition::RightTopFront
                    | ChannelPosition::RightTopRear => {
                        routes.push(ChannelRoute {
                            src_index: src_idx,
                            dst_index: r_idx,
                            gain_db_milli: -3010,
                        });
                    }
                    ChannelPosition::Lfe if policy.preserve_lfe_channel => {
                        routes.push(ChannelRoute {
                            src_index: src_idx,
                            dst_index: l_idx,
                            gain_db_milli: -6020,
                        });
                        routes.push(ChannelRoute {
                            src_index: src_idx,
                            dst_index: r_idx,
                            gain_db_milli: -6020,
                        });
                    }
                    _ => {}
                }
            }
        }
        if !routes.is_empty() {
            return Some((AdaptationKind::DownmixFold, routes));
        }
    }

    if src.channel_count() < dst.channel_count() && policy.allow_upmix_fallback {
        let mut routes = Vec::new();
        for (src_idx, src_pos) in src_positions.iter().enumerate() {
            if let Some(dst_idx) = dst_positions.iter().position(|item| item == src_pos) {
                routes.push(ChannelRoute {
                    src_index: src_idx,
                    dst_index: dst_idx,
                    gain_db_milli: 0,
                });
            }
        }
        if !routes.is_empty() {
            return Some((AdaptationKind::UpmixZeroPad, routes));
        }
    }

    None
}

fn select_candidate_layout(
    descriptor: &AuxBusDescriptor,
    desired: &ChannelLayout,
    preferred_fallback: Option<&ChannelLayout>,
    effective_policy: &NegotiationPolicy,
) -> Option<(
    ChannelLayout,
    AdaptationKind,
    Vec<ChannelRoute>,
    Vec<String>,
)> {
    let mut warnings = Vec::new();

    if let Some(exact) = descriptor
        .supported_layouts
        .iter()
        .find(|cand| cand.exact_topology_match(desired))
        && let Some((kind, routes)) = build_channel_matrix(desired, exact, effective_policy)
    {
        return Some((exact.clone(), kind, routes, warnings));
    }

    if let Some(reordered) = descriptor
        .supported_layouts
        .iter()
        .find(|cand| cand.same_position_set(desired))
        && let Some((kind, routes)) = build_channel_matrix(desired, reordered, effective_policy)
    {
        warnings.push(format!(
            "总线 {} 已执行声道顺序重排以匹配插件布局 {}",
            descriptor.bus_id,
            reordered.display_name()
        ));
        return Some((reordered.clone(), kind, routes, warnings));
    }

    if let Some(fallback) = preferred_fallback
        && let Some(matched) = descriptor
            .supported_layouts
            .iter()
            .find(|cand| cand.exact_topology_match(fallback))
        && let Some((kind, routes)) = build_channel_matrix(desired, matched, effective_policy)
    {
        warnings.push(format!(
            "总线 {} 使用宿主首选回退布局 {}",
            descriptor.bus_id,
            matched.display_name()
        ));
        return Some((matched.clone(), kind, routes, warnings));
    }

    let mut ranked: Vec<(
        u8,
        usize,
        usize,
        ChannelLayout,
        AdaptationKind,
        Vec<ChannelRoute>,
    )> = Vec::new();
    for (idx, candidate) in descriptor.supported_layouts.iter().enumerate() {
        if let Some((kind, routes)) = build_channel_matrix(desired, candidate, effective_policy) {
            let kind_rank = match kind {
                AdaptationKind::ExactMatch => 0,
                AdaptationKind::LayoutReordered => 1,
                AdaptationKind::MonoToStereoMirror => 2,
                AdaptationKind::DiscreteBridge => 3,
                AdaptationKind::DownmixFold => 4,
                AdaptationKind::UpmixZeroPad => 5,
                AdaptationKind::Deactivated => 6,
            };
            let delta = candidate.channel_count().abs_diff(desired.channel_count());
            ranked.push((kind_rank, delta, idx, candidate.clone(), kind, routes));
        }
    }

    if effective_policy.deterministic_tie_break {
        ranked.sort_by(|a, b| {
            (a.0, a.1, a.3.display_name(), a.2).cmp(&(b.0, b.1, b.3.display_name(), b.2))
        });
    } else {
        ranked.sort_by(|a, b| (a.0, a.1, a.2).cmp(&(b.0, b.1, b.2)));
    }

    if let Some((_, _, _, layout, kind, routes)) = ranked.into_iter().next() {
        warnings.push(format!(
            "总线 {} 从 {} 回退为 {}（{}）",
            descriptor.bus_id,
            desired.display_name(),
            layout.display_name(),
            kind.label_zh()
        ));
        return Some((layout, kind, routes, warnings));
    }

    None
}

pub fn negotiate_aux_bus_layouts(
    spec: &PluginAuxLayoutSpec,
    requests: &[AuxBusRequest],
    policy: &NegotiationPolicy,
) -> Result<NegotiationPlan, NegotiateError> {
    validate_plugin_spec(spec)?;

    let mut descriptors: BTreeMap<String, &AuxBusDescriptor> = BTreeMap::new();
    for bus in &spec.aux_buses {
        descriptors.insert(bus.bus_id.clone(), bus);
    }

    let mut request_map: BTreeMap<String, &AuxBusRequest> = BTreeMap::new();
    for req in requests {
        req.desired_layout.validate()?;
        if let Some(fallback) = &req.preferred_fallback {
            fallback.validate()?;
        }
        if !descriptors.contains_key(&req.bus_id) {
            return Err(NegotiateError::UnknownBusId {
                bus_id: req.bus_id.clone(),
            });
        }
        if request_map.insert(req.bus_id.clone(), req).is_some() {
            return Err(NegotiateError::DuplicateRequest {
                bus_id: req.bus_id.clone(),
            });
        }
    }

    let mut ordered_descriptors: Vec<&AuxBusDescriptor> = spec.aux_buses.iter().collect();
    ordered_descriptors.sort_by(|a, b| {
        let pa = request_map
            .get(&a.bus_id)
            .map(|req| req.priority)
            .unwrap_or(0);
        let pb = request_map
            .get(&b.bus_id)
            .map(|req| req.priority)
            .unwrap_or(0);
        pb.cmp(&pa).then_with(|| a.bus_id.cmp(&b.bus_id))
    });

    let mut negotiated_buses: BTreeMap<String, NegotiatedAuxBus> = BTreeMap::new();
    let mut active_aux_inputs = 0usize;
    let mut active_aux_outputs = 0usize;
    let mut total_aux_channels = 0usize;

    for descriptor in ordered_descriptors {
        let maybe_req = request_map.get(&descriptor.bus_id).copied();
        let requested_layout = maybe_req
            .map(|req| req.desired_layout.clone())
            .unwrap_or_else(|| descriptor.default_layout.clone());
        let want_active = match maybe_req {
            Some(req) => req.activate,
            None => descriptor.requirement == BusRequirement::Required,
        };

        if !want_active {
            if descriptor.requirement == BusRequirement::Required {
                return Err(NegotiateError::RequiredBusInactive {
                    bus_id: descriptor.bus_id.clone(),
                });
            }
            negotiated_buses.insert(
                descriptor.bus_id.clone(),
                NegotiatedAuxBus {
                    bus_id: descriptor.bus_id.clone(),
                    direction: descriptor.direction,
                    role: descriptor.role,
                    active: false,
                    requested_layout,
                    negotiated_layout: None,
                    adaptation: AdaptationKind::Deactivated,
                    routes: Vec::new(),
                    warnings_zh: Vec::new(),
                },
            );
            continue;
        }

        let main_layout = match descriptor.direction {
            BusDirection::Input => spec.main_input.as_ref(),
            BusDirection::Output => spec.main_output.as_ref(),
        };

        let mut effective_policy = policy.clone();
        if !spec.allow_channel_folding {
            effective_policy.allow_downmix_fallback = false;
            effective_policy.allow_upmix_fallback = false;
        }

        if (descriptor.requires_main_layout_match || policy.strict_main_match)
            && let Some(main) = main_layout
            && !requested_layout.exact_topology_match(main)
        {
            if descriptor.requirement == BusRequirement::Required || !policy.allow_disable_optional
            {
                return Err(NegotiateError::MainLayoutMismatch {
                    bus_id: descriptor.bus_id.clone(),
                    detail_zh: format!(
                        "请求 {} 与主总线 {} 不一致",
                        requested_layout.display_name(),
                        main.display_name()
                    ),
                });
            }
            negotiated_buses.insert(
                descriptor.bus_id.clone(),
                NegotiatedAuxBus {
                    bus_id: descriptor.bus_id.clone(),
                    direction: descriptor.direction,
                    role: descriptor.role,
                    active: false,
                    requested_layout,
                    negotiated_layout: None,
                    adaptation: AdaptationKind::Deactivated,
                    routes: Vec::new(),
                    warnings_zh: vec![format!(
                        "可选总线 {} 因与主总线布局 {} 不一致被自动停用",
                        descriptor.bus_id,
                        main.display_name()
                    )],
                },
            );
            continue;
        }

        let candidate_opt = select_candidate_layout(
            descriptor,
            &requested_layout,
            maybe_req.and_then(|req| req.preferred_fallback.as_ref()),
            &effective_policy,
        );

        let (chosen_layout, adaptation, routes, warnings) = match candidate_opt {
            Some(found) => found,
            None => {
                if descriptor.requirement == BusRequirement::Optional
                    && policy.allow_disable_optional
                {
                    negotiated_buses.insert(
                        descriptor.bus_id.clone(),
                        NegotiatedAuxBus {
                            bus_id: descriptor.bus_id.clone(),
                            direction: descriptor.direction,
                            role: descriptor.role,
                            active: false,
                            requested_layout,
                            negotiated_layout: None,
                            adaptation: AdaptationKind::Deactivated,
                            routes: Vec::new(),
                            warnings_zh: vec![format!(
                                "可选总线 {} 无兼容布局，已安全停用",
                                descriptor.bus_id
                            )],
                        },
                    );
                    continue;
                }
                return Err(NegotiateError::IncompatibleLayout {
                    bus_id: descriptor.bus_id.clone(),
                    detail_zh: format!(
                        "插件不支持与请求 {} 兼容的布局",
                        requested_layout.display_name()
                    ),
                });
            }
        };

        let next_total = total_aux_channels + chosen_layout.channel_count();
        if next_total > policy.max_total_aux_channels {
            if descriptor.requirement == BusRequirement::Optional && policy.allow_disable_optional {
                negotiated_buses.insert(
                    descriptor.bus_id.clone(),
                    NegotiatedAuxBus {
                        bus_id: descriptor.bus_id.clone(),
                        direction: descriptor.direction,
                        role: descriptor.role,
                        active: false,
                        requested_layout,
                        negotiated_layout: None,
                        adaptation: AdaptationKind::Deactivated,
                        routes: Vec::new(),
                        warnings_zh: vec![format!(
                            "可选总线 {} 因辅助总线总声道数超限（{next_total} > {}）被停用",
                            descriptor.bus_id, policy.max_total_aux_channels
                        )],
                    },
                );
                continue;
            }
            return Err(NegotiateError::ChannelBudgetExceeded {
                requested: next_total,
                limit: policy.max_total_aux_channels,
            });
        }

        match descriptor.direction {
            BusDirection::Input => {
                if active_aux_inputs + 1 > spec.max_active_aux_inputs {
                    if descriptor.requirement == BusRequirement::Optional
                        && policy.allow_disable_optional
                    {
                        negotiated_buses.insert(
                            descriptor.bus_id.clone(),
                            NegotiatedAuxBus {
                                bus_id: descriptor.bus_id.clone(),
                                direction: descriptor.direction,
                                role: descriptor.role,
                                active: false,
                                requested_layout,
                                negotiated_layout: None,
                                adaptation: AdaptationKind::Deactivated,
                                routes: Vec::new(),
                                warnings_zh: vec![format!(
                                    "可选输入总线 {} 超出激活配额上限 {}，已停用",
                                    descriptor.bus_id, spec.max_active_aux_inputs
                                )],
                            },
                        );
                        continue;
                    }
                    return Err(NegotiateError::ActiveBusQuotaExceeded {
                        direction: BusDirection::Input,
                        requested: active_aux_inputs + 1,
                        limit: spec.max_active_aux_inputs,
                    });
                }
                active_aux_inputs += 1;
            }
            BusDirection::Output => {
                if active_aux_outputs + 1 > spec.max_active_aux_outputs {
                    if descriptor.requirement == BusRequirement::Optional
                        && policy.allow_disable_optional
                    {
                        negotiated_buses.insert(
                            descriptor.bus_id.clone(),
                            NegotiatedAuxBus {
                                bus_id: descriptor.bus_id.clone(),
                                direction: descriptor.direction,
                                role: descriptor.role,
                                active: false,
                                requested_layout,
                                negotiated_layout: None,
                                adaptation: AdaptationKind::Deactivated,
                                routes: Vec::new(),
                                warnings_zh: vec![format!(
                                    "可选输出总线 {} 超出激活配额上限 {}，已停用",
                                    descriptor.bus_id, spec.max_active_aux_outputs
                                )],
                            },
                        );
                        continue;
                    }
                    return Err(NegotiateError::ActiveBusQuotaExceeded {
                        direction: BusDirection::Output,
                        requested: active_aux_outputs + 1,
                        limit: spec.max_active_aux_outputs,
                    });
                }
                active_aux_outputs += 1;
            }
        }

        total_aux_channels = next_total;
        negotiated_buses.insert(
            descriptor.bus_id.clone(),
            NegotiatedAuxBus {
                bus_id: descriptor.bus_id.clone(),
                direction: descriptor.direction,
                role: descriptor.role,
                active: true,
                requested_layout,
                negotiated_layout: Some(chosen_layout),
                adaptation,
                routes,
                warnings_zh: warnings,
            },
        );
    }

    let mut total_input_channels = spec
        .main_input
        .as_ref()
        .map(ChannelLayout::channel_count)
        .unwrap_or(0);
    let mut total_output_channels = spec
        .main_output
        .as_ref()
        .map(ChannelLayout::channel_count)
        .unwrap_or(0);

    for bus in negotiated_buses.values() {
        if let Some(layout) = &bus.negotiated_layout {
            match bus.direction {
                BusDirection::Input => total_input_channels += layout.channel_count(),
                BusDirection::Output => total_output_channels += layout.channel_count(),
            }
        }
    }

    let active_total = active_aux_inputs + active_aux_outputs;
    let summary_zh = format!(
        "插件 {}（{}）协商完成：激活辅助输入 {active_aux_inputs}、输出 {active_aux_outputs}（共 {active_total} 条），总声道 {total_input_channels} 入 / {total_output_channels} 出",
        spec.plugin_id,
        spec.format.label_zh()
    );

    let mut plan = NegotiationPlan {
        plugin_id: spec.plugin_id.clone(),
        format: spec.format,
        buses: negotiated_buses,
        total_input_channels,
        total_output_channels,
        active_aux_inputs,
        active_aux_outputs,
        fingerprint: 0,
        summary_zh,
    };
    plan.fingerprint = compute_plan_fingerprint(&plan);
    Ok(plan)
}

pub fn audit_negotiation_plan(
    spec: &PluginAuxLayoutSpec,
    plan: &NegotiationPlan,
    policy: &NegotiationPolicy,
) -> Vec<LayoutAuditIssue> {
    let mut issues = Vec::new();
    if !verify_plan_fingerprint(plan) {
        issues.push(LayoutAuditIssue {
            code: "FINGERPRINT_MISMATCH".to_string(),
            bus_id: None,
            severity: AuditSeverity::Critical,
            message_zh: "协商方案指纹校验失败，内容可能已被篡改".to_string(),
        });
    }

    for desc in &spec.aux_buses {
        match plan.buses.get(&desc.bus_id) {
            None => issues.push(LayoutAuditIssue {
                code: "MISSING_BUS_ENTRY".to_string(),
                bus_id: Some(desc.bus_id.clone()),
                severity: AuditSeverity::Critical,
                message_zh: format!("协商方案缺少声明的辅助总线 {}", desc.bus_id),
            }),
            Some(entry) => {
                if desc.requirement == BusRequirement::Required && !entry.active {
                    issues.push(LayoutAuditIssue {
                        code: "REQUIRED_BUS_INACTIVE".to_string(),
                        bus_id: Some(desc.bus_id.clone()),
                        severity: AuditSeverity::Critical,
                        message_zh: format!("必选辅助总线 {} 处于停用状态", desc.bus_id),
                    });
                }
                if entry.active && entry.adaptation == AdaptationKind::DownmixFold {
                    issues.push(LayoutAuditIssue {
                        code: "DOWNMIX_FOLD_ACTIVE".to_string(),
                        bus_id: Some(desc.bus_id.clone()),
                        severity: AuditSeverity::Warning,
                        message_zh: format!(
                            "辅助总线 {} 发生下混折叠，可能产生声像与动态变化",
                            desc.bus_id
                        ),
                    });
                }
                if entry.active
                    && entry.requested_layout.has_lfe()
                    && entry
                        .negotiated_layout
                        .as_ref()
                        .map(|layout| !layout.has_lfe())
                        .unwrap_or(true)
                    && policy.preserve_lfe_channel
                {
                    issues.push(LayoutAuditIssue {
                        code: "LFE_CHANNEL_FOLDED".to_string(),
                        bus_id: Some(desc.bus_id.clone()),
                        severity: AuditSeverity::Warning,
                        message_zh: format!(
                            "辅助总线 {} 的低频效果声道已折叠至其他声道",
                            desc.bus_id
                        ),
                    });
                }
                if entry.active && entry.routes.is_empty() {
                    issues.push(LayoutAuditIssue {
                        code: "EMPTY_ROUTE_MATRIX".to_string(),
                        bus_id: Some(desc.bus_id.clone()),
                        severity: AuditSeverity::Critical,
                        message_zh: format!("激活的辅助总线 {} 路由矩阵为空", desc.bus_id),
                    });
                }
            }
        }
    }

    let aux_channels: usize = plan
        .buses
        .values()
        .filter_map(|bus| bus.negotiated_layout.as_ref())
        .map(ChannelLayout::channel_count)
        .sum();
    if aux_channels > policy.max_total_aux_channels {
        issues.push(LayoutAuditIssue {
            code: "AUX_CHANNEL_BUDGET_OVERFLOW".to_string(),
            bus_id: None,
            severity: AuditSeverity::Critical,
            message_zh: format!(
                "辅助总线总声道数 {aux_channels} 超过策略上限 {}",
                policy.max_total_aux_channels
            ),
        });
    }

    issues
}

pub fn diff_negotiation_plans(prev: &NegotiationPlan, next: &NegotiationPlan) -> PlanDiff {
    let mut keys = BTreeSet::new();
    for key in prev.buses.keys() {
        keys.insert(key.clone());
    }
    for key in next.buses.keys() {
        keys.insert(key.clone());
    }

    let mut activated_buses = Vec::new();
    let mut deactivated_buses = Vec::new();
    let mut changed_layout_buses = Vec::new();

    for key in keys {
        match (prev.buses.get(&key), next.buses.get(&key)) {
            (Some(old), Some(new)) => {
                if !old.active && new.active {
                    activated_buses.push(key);
                } else if old.active && !new.active {
                    deactivated_buses.push(key);
                } else if old.active && new.active && old.negotiated_layout != new.negotiated_layout
                {
                    changed_layout_buses.push(key);
                }
            }
            (None, Some(new)) if new.active => activated_buses.push(key),
            (Some(old), None) if old.active => deactivated_buses.push(key),
            _ => {}
        }
    }

    let input_channel_delta =
        next.total_input_channels as isize - prev.total_input_channels as isize;
    let output_channel_delta =
        next.total_output_channels as isize - prev.total_output_channels as isize;
    let breaks_existing_routing = !deactivated_buses.is_empty() || !changed_layout_buses.is_empty();

    PlanDiff {
        activated_buses,
        deactivated_buses,
        changed_layout_buses,
        input_channel_delta,
        output_channel_delta,
        breaks_existing_routing,
    }
}

#[cfg(test)]
mod tests;
