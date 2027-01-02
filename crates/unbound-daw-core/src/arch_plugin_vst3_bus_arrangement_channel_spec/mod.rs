use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BusKind {
    Main,
    Aux,
}

impl BusKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Main => "主总线",
            Self::Aux => "辅助总线",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct SpeakerArrangement {
    bits: u64,
}

impl SpeakerArrangement {
    pub fn from_bits(bits: u64) -> Self {
        Self { bits }
    }

    pub fn bits(self) -> u64 {
        self.bits
    }

    pub fn empty() -> Self {
        Self { bits: 0 }
    }

    pub fn mono() -> Self {
        Self { bits: 1_u64 << 19 }
    }

    pub fn stereo() -> Self {
        Self {
            bits: (1_u64 << 0) | (1_u64 << 1),
        }
    }

    pub fn lcr() -> Self {
        Self {
            bits: (1_u64 << 0) | (1_u64 << 1) | (1_u64 << 2),
        }
    }

    pub fn quad() -> Self {
        Self {
            bits: (1_u64 << 0) | (1_u64 << 1) | (1_u64 << 4) | (1_u64 << 5),
        }
    }

    pub fn surround_5_1() -> Self {
        Self {
            bits: (1_u64 << 0)
                | (1_u64 << 1)
                | (1_u64 << 2)
                | (1_u64 << 3)
                | (1_u64 << 4)
                | (1_u64 << 5),
        }
    }

    pub fn surround_7_1() -> Self {
        Self {
            bits: (1_u64 << 0)
                | (1_u64 << 1)
                | (1_u64 << 2)
                | (1_u64 << 3)
                | (1_u64 << 4)
                | (1_u64 << 5)
                | (1_u64 << 10)
                | (1_u64 << 11),
        }
    }

    pub fn is_empty(self) -> bool {
        self.bits == 0
    }

    pub fn channel_count(self) -> usize {
        self.bits.count_ones() as usize
    }

    pub fn has_unknown_reserved_bits(self) -> bool {
        let known_mask = 0x0000_0000_000F_FFFF_u64;
        (self.bits & !known_mask) != 0
    }

    pub fn is_subset_of(self, other: Self) -> bool {
        (self.bits & other.bits) == self.bits
    }

    pub fn intersection(self, other: Self) -> Self {
        Self {
            bits: self.bits & other.bits,
        }
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            bits: self.bits | other.bits,
        }
    }

    pub fn speaker_indices(self) -> Vec<u8> {
        let mut list = Vec::new();
        for bit in 0_u8..64_u8 {
            if (self.bits & (1_u64 << bit)) != 0 {
                list.push(bit);
            }
        }
        list
    }

    pub fn is_standard_preset(self) -> bool {
        self == Self::mono()
            || self == Self::stereo()
            || self == Self::lcr()
            || self == Self::quad()
            || self == Self::surround_5_1()
            || self == Self::surround_7_1()
    }

    pub fn name_zh(self) -> &'static str {
        if self.bits == 0 {
            "空声道布局"
        } else if self == Self::mono() {
            "单声道"
        } else if self == Self::stereo() {
            "立体声"
        } else if self == Self::lcr() {
            "左中右三声道"
        } else if self == Self::quad() {
            "四声道环绕"
        } else if self == Self::surround_5_1() {
            "5.1环绕声"
        } else if self == Self::surround_7_1() {
            "7.1环绕声"
        } else {
            "自定义声道布局"
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioBusDescriptor {
    pub index: u16,
    pub direction: BusDirection,
    pub kind: BusKind,
    pub name: String,
    pub active_by_default: bool,
    pub default_arrangement: SpeakerArrangement,
    pub supported_arrangements: BTreeSet<SpeakerArrangement>,
}

impl AudioBusDescriptor {
    pub fn validate(&self) -> Result<(), ArrangementError> {
        if self.name.trim().is_empty() {
            return Err(ArrangementError::EmptyBusName {
                direction: self.direction,
                index: self.index,
            });
        }
        if self.default_arrangement.has_unknown_reserved_bits() {
            return Err(ArrangementError::ReservedSpeakerBits {
                direction: self.direction,
                index: self.index,
                bits: self.default_arrangement.bits(),
            });
        }
        if self.supported_arrangements.is_empty() {
            return Err(ArrangementError::MissingSupportedArrangements {
                direction: self.direction,
                index: self.index,
            });
        }
        if !self
            .supported_arrangements
            .contains(&self.default_arrangement)
        {
            return Err(ArrangementError::DefaultNotSupported {
                direction: self.direction,
                index: self.index,
                bits: self.default_arrangement.bits(),
            });
        }
        for arr in &self.supported_arrangements {
            if arr.has_unknown_reserved_bits() {
                return Err(ArrangementError::ReservedSpeakerBits {
                    direction: self.direction,
                    index: self.index,
                    bits: arr.bits(),
                });
            }
            if arr.channel_count() > 64 {
                return Err(ArrangementError::ChannelLimitExceeded {
                    direction: self.direction,
                    index: self.index,
                    channels: arr.channel_count(),
                    limit: 64,
                });
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BusTopology {
    pub inputs: BTreeMap<u16, AudioBusDescriptor>,
    pub outputs: BTreeMap<u16, AudioBusDescriptor>,
    pub max_channels_per_bus: usize,
}

impl BusTopology {
    pub fn new(max_channels_per_bus: usize) -> Self {
        Self {
            inputs: BTreeMap::new(),
            outputs: BTreeMap::new(),
            max_channels_per_bus,
        }
    }

    pub fn insert_bus(&mut self, bus: AudioBusDescriptor) -> Result<(), ArrangementError> {
        if bus.direction == BusDirection::Input {
            if self.inputs.contains_key(&bus.index) {
                return Err(ArrangementError::DuplicateBusIndex {
                    direction: bus.direction,
                    index: bus.index,
                });
            }
            self.inputs.insert(bus.index, bus);
        } else {
            if self.outputs.contains_key(&bus.index) {
                return Err(ArrangementError::DuplicateBusIndex {
                    direction: bus.direction,
                    index: bus.index,
                });
            }
            self.outputs.insert(bus.index, bus);
        }
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ArrangementError> {
        if self.max_channels_per_bus == 0 || self.max_channels_per_bus > 64 {
            return Err(ArrangementError::InvalidChannelLimit {
                limit: self.max_channels_per_bus,
            });
        }
        let mut main_in = 0_usize;
        let mut main_out = 0_usize;
        let mut seen_in_names = BTreeSet::new();
        let mut seen_out_names = BTreeSet::new();

        for (key, bus) in &self.inputs {
            if *key != bus.index || bus.direction != BusDirection::Input {
                return Err(ArrangementError::BusKeyMismatch {
                    expected_index: *key,
                    actual_index: bus.index,
                    direction: bus.direction,
                });
            }
            bus.validate()?;
            if !seen_in_names.insert(bus.name.clone()) {
                return Err(ArrangementError::DuplicateBusName {
                    direction: bus.direction,
                    name: bus.name.clone(),
                });
            }
            for arr in &bus.supported_arrangements {
                if arr.channel_count() > self.max_channels_per_bus {
                    return Err(ArrangementError::ChannelLimitExceeded {
                        direction: bus.direction,
                        index: bus.index,
                        channels: arr.channel_count(),
                        limit: self.max_channels_per_bus,
                    });
                }
            }
            if bus.kind == BusKind::Main {
                main_in += 1;
            }
        }

        for (key, bus) in &self.outputs {
            if *key != bus.index || bus.direction != BusDirection::Output {
                return Err(ArrangementError::BusKeyMismatch {
                    expected_index: *key,
                    actual_index: bus.index,
                    direction: bus.direction,
                });
            }
            bus.validate()?;
            if !seen_out_names.insert(bus.name.clone()) {
                return Err(ArrangementError::DuplicateBusName {
                    direction: bus.direction,
                    name: bus.name.clone(),
                });
            }
            for arr in &bus.supported_arrangements {
                if arr.channel_count() > self.max_channels_per_bus {
                    return Err(ArrangementError::ChannelLimitExceeded {
                        direction: bus.direction,
                        index: bus.index,
                        channels: arr.channel_count(),
                        limit: self.max_channels_per_bus,
                    });
                }
            }
            if bus.kind == BusKind::Main {
                main_out += 1;
            }
        }

        if main_out == 0 {
            return Err(ArrangementError::MissingMainOutputBus);
        }
        if main_in > 1 || main_out > 1 {
            return Err(ArrangementError::MultipleMainBuses {
                main_inputs: main_in,
                main_outputs: main_out,
            });
        }
        Ok(())
    }

    pub fn main_input(&self) -> Option<&AudioBusDescriptor> {
        self.inputs.values().find(|b| b.kind == BusKind::Main)
    }

    pub fn main_output(&self) -> Option<&AudioBusDescriptor> {
        self.outputs.values().find(|b| b.kind == BusKind::Main)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackPolicy {
    StrictMatch,
    AllowDownmix,
    AllowUpmix,
    FallbackToDefault,
    DeactivateAux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AsymmetryPolicy {
    SymmetricOnly,
    AllowMonoToStereo,
    AllowStereoToMono,
    AllowAuxSidechain,
    AllowAnySupported,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChannelMismatchKind {
    None,
    DownmixRequired,
    UpmixRequired,
    IncompatibleSpeakerMap,
    AsymmetricMainBus,
    MissingMainBus,
    UnsupportedChannelCount,
}

impl ChannelMismatchKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无差异",
            Self::DownmixRequired => "需要下混",
            Self::UpmixRequired => "需要上混",
            Self::IncompatibleSpeakerMap => "声道位掩码不兼容",
            Self::AsymmetricMainBus => "主总线输入输出非对称",
            Self::MissingMainBus => "缺少主总线",
            Self::UnsupportedChannelCount => "不支持的声道数",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NegotiationOutcome {
    AcceptedExact,
    AcceptedAdapted,
    Bypassed,
    DeactivatedAux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassDegradationState {
    Active,
    SoftBypass,
    HardBypass,
    MutedSafety,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BypassAction {
    PassThrough,
    MonoToStereoDuplicate,
    StereoToMonoFoldDown,
    DropExtraChannels,
    ZeroFillMissingChannels,
    ClearInactiveAux,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelRoute {
    pub input_channel: Option<u8>,
    pub output_channel: u8,
    pub gain_permille: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BypassPlan {
    pub state: BypassDegradationState,
    pub action: BypassAction,
    pub routes: Vec<ChannelRoute>,
    pub reason_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostBusRequest {
    pub inputs: BTreeMap<u16, SpeakerArrangement>,
    pub outputs: BTreeMap<u16, SpeakerArrangement>,
    pub prefer_bypass_on_failure: bool,
}

impl HostBusRequest {
    pub fn new(
        inputs: BTreeMap<u16, SpeakerArrangement>,
        outputs: BTreeMap<u16, SpeakerArrangement>,
        prefer_bypass_on_failure: bool,
    ) -> Self {
        Self {
            inputs,
            outputs,
            prefer_bypass_on_failure,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegotiatedBusState {
    pub direction: BusDirection,
    pub index: u16,
    pub kind: BusKind,
    pub active: bool,
    pub requested: SpeakerArrangement,
    pub negotiated: SpeakerArrangement,
    pub outcome: NegotiationOutcome,
    pub mismatch: ChannelMismatchKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsymmetryReport {
    pub is_symmetric: bool,
    pub main_input_channels: usize,
    pub main_output_channels: usize,
    pub aux_input_count: usize,
    pub aux_output_count: usize,
    pub requires_matrix_adapter: bool,
    pub summary_zh: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NegotiationResult {
    pub inputs: BTreeMap<u16, NegotiatedBusState>,
    pub outputs: BTreeMap<u16, NegotiatedBusState>,
    pub asymmetry: AsymmetryReport,
    pub bypass_plan: Option<BypassPlan>,
    pub warnings_zh: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArrangementError {
    EmptyBusName {
        direction: BusDirection,
        index: u16,
    },
    DuplicateBusIndex {
        direction: BusDirection,
        index: u16,
    },
    DuplicateBusName {
        direction: BusDirection,
        name: String,
    },
    BusKeyMismatch {
        expected_index: u16,
        actual_index: u16,
        direction: BusDirection,
    },
    ReservedSpeakerBits {
        direction: BusDirection,
        index: u16,
        bits: u64,
    },
    MissingSupportedArrangements {
        direction: BusDirection,
        index: u16,
    },
    DefaultNotSupported {
        direction: BusDirection,
        index: u16,
        bits: u64,
    },
    InvalidChannelLimit {
        limit: usize,
    },
    ChannelLimitExceeded {
        direction: BusDirection,
        index: u16,
        channels: usize,
        limit: usize,
    },
    MissingMainOutputBus,
    MultipleMainBuses {
        main_inputs: usize,
        main_outputs: usize,
    },
    UnknownRequestedBus {
        direction: BusDirection,
        index: u16,
    },
    UnsupportedArrangement {
        direction: BusDirection,
        index: u16,
        requested_bits: u64,
    },
    AsymmetryRejected {
        input_channels: usize,
        output_channels: usize,
        policy_name: &'static str,
    },
}

impl fmt::Display for ArrangementError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyBusName { direction, index } => {
                write!(f, "{}总线 {} 名称不能为空", direction.label_zh(), index)
            }
            Self::DuplicateBusIndex { direction, index } => {
                write!(f, "{}总线索引 {} 重复定义", direction.label_zh(), index)
            }
            Self::DuplicateBusName { direction, name } => {
                write!(f, "{}总线名称 {} 重复定义", direction.label_zh(), name)
            }
            Self::BusKeyMismatch {
                expected_index,
                actual_index,
                direction,
            } => {
                write!(
                    f,
                    "{}总线映射键 {} 与描述符索引 {} 不一致",
                    direction.label_zh(),
                    expected_index,
                    actual_index
                )
            }
            Self::ReservedSpeakerBits {
                direction,
                index,
                bits,
            } => {
                write!(
                    f,
                    "{}总线 {} 存在未定义保留声道位掩码 0x{:X}",
                    direction.label_zh(),
                    index,
                    bits
                )
            }
            Self::MissingSupportedArrangements { direction, index } => {
                write!(
                    f,
                    "{}总线 {} 缺少可选声道布局集合",
                    direction.label_zh(),
                    index
                )
            }
            Self::DefaultNotSupported {
                direction,
                index,
                bits,
            } => {
                write!(
                    f,
                    "{}总线 {} 默认声道布局 0x{:X} 未包含在支持集合中",
                    direction.label_zh(),
                    index,
                    bits
                )
            }
            Self::InvalidChannelLimit { limit } => {
                write!(f, "总线最大声道数上限 {} 无效，必须在 1 至 64 之间", limit)
            }
            Self::ChannelLimitExceeded {
                direction,
                index,
                channels,
                limit,
            } => {
                write!(
                    f,
                    "{}总线 {} 声道数 {} 超过上限 {}",
                    direction.label_zh(),
                    index,
                    channels,
                    limit
                )
            }
            Self::MissingMainOutputBus => write!(f, "插件拓扑缺少主输出总线"),
            Self::MultipleMainBuses {
                main_inputs,
                main_outputs,
            } => {
                write!(
                    f,
                    "每个方向最多允许一条主总线，当前主输入 {} 条、主输出 {} 条",
                    main_inputs, main_outputs
                )
            }
            Self::UnknownRequestedBus { direction, index } => {
                write!(
                    f,
                    "宿主请求的{}总线 {} 不存在于插件拓扑中",
                    direction.label_zh(),
                    index
                )
            }
            Self::UnsupportedArrangement {
                direction,
                index,
                requested_bits,
            } => {
                write!(
                    f,
                    "{}总线 {} 不支持请求的声道布局 0x{:X}",
                    direction.label_zh(),
                    index,
                    requested_bits
                )
            }
            Self::AsymmetryRejected {
                input_channels,
                output_channels,
                policy_name,
            } => {
                write!(
                    f,
                    "非对称输入输出校验失败：输入 {} 声道、输出 {} 声道不符合策略 {}",
                    input_channels, output_channels, policy_name
                )
            }
        }
    }
}

impl std::error::Error for ArrangementError {}

pub fn policy_name_zh(policy: AsymmetryPolicy) -> &'static str {
    match policy {
        AsymmetryPolicy::SymmetricOnly => "仅允许对称",
        AsymmetryPolicy::AllowMonoToStereo => "允许单声道转立体声",
        AsymmetryPolicy::AllowStereoToMono => "允许立体声转单声道",
        AsymmetryPolicy::AllowAuxSidechain => "允许辅助侧链非对称",
        AsymmetryPolicy::AllowAnySupported => "允许任意已支持布局",
    }
}

pub fn build_bypass_plan(
    input: SpeakerArrangement,
    output: SpeakerArrangement,
    state: BypassDegradationState,
    reason_zh: String,
) -> BypassPlan {
    let in_count = input.channel_count();
    let out_count = output.channel_count();
    let mut routes = Vec::new();

    if state == BypassDegradationState::MutedSafety || out_count == 0 {
        for out_idx in 0..out_count {
            routes.push(ChannelRoute {
                input_channel: None,
                output_channel: out_idx as u8,
                gain_permille: 0,
            });
        }
        return BypassPlan {
            state,
            action: BypassAction::ClearInactiveAux,
            routes,
            reason_zh,
        };
    }

    if in_count == 0 {
        for out_idx in 0..out_count {
            routes.push(ChannelRoute {
                input_channel: None,
                output_channel: out_idx as u8,
                gain_permille: 0,
            });
        }
        return BypassPlan {
            state,
            action: BypassAction::ZeroFillMissingChannels,
            routes,
            reason_zh,
        };
    }

    if input == output {
        for ch in 0..out_count {
            routes.push(ChannelRoute {
                input_channel: Some(ch as u8),
                output_channel: ch as u8,
                gain_permille: 1000,
            });
        }
        return BypassPlan {
            state,
            action: BypassAction::PassThrough,
            routes,
            reason_zh,
        };
    }

    if in_count == 1 && out_count == 2 {
        routes.push(ChannelRoute {
            input_channel: Some(0),
            output_channel: 0,
            gain_permille: 707,
        });
        routes.push(ChannelRoute {
            input_channel: Some(0),
            output_channel: 1,
            gain_permille: 707,
        });
        return BypassPlan {
            state,
            action: BypassAction::MonoToStereoDuplicate,
            routes,
            reason_zh,
        };
    }

    if in_count == 2 && out_count == 1 {
        routes.push(ChannelRoute {
            input_channel: Some(0),
            output_channel: 0,
            gain_permille: 500,
        });
        routes.push(ChannelRoute {
            input_channel: Some(1),
            output_channel: 0,
            gain_permille: 500,
        });
        return BypassPlan {
            state,
            action: BypassAction::StereoToMonoFoldDown,
            routes,
            reason_zh,
        };
    }

    if in_count > out_count {
        for ch in 0..out_count {
            routes.push(ChannelRoute {
                input_channel: Some(ch as u8),
                output_channel: ch as u8,
                gain_permille: 1000,
            });
        }
        return BypassPlan {
            state,
            action: BypassAction::DropExtraChannels,
            routes,
            reason_zh,
        };
    }

    for ch in 0..out_count {
        if ch < in_count {
            routes.push(ChannelRoute {
                input_channel: Some(ch as u8),
                output_channel: ch as u8,
                gain_permille: 1000,
            });
        } else {
            routes.push(ChannelRoute {
                input_channel: None,
                output_channel: ch as u8,
                gain_permille: 0,
            });
        }
    }
    BypassPlan {
        state,
        action: BypassAction::ZeroFillMissingChannels,
        routes,
        reason_zh,
    }
}

pub fn validate_asymmetry(
    main_in: SpeakerArrangement,
    main_out: SpeakerArrangement,
    aux_in_count: usize,
    aux_out_count: usize,
    policy: AsymmetryPolicy,
) -> Result<AsymmetryReport, ArrangementError> {
    let in_ch = main_in.channel_count();
    let out_ch = main_out.channel_count();
    let is_symmetric = in_ch == out_ch && main_in == main_out && aux_in_count == aux_out_count;
    let requires_matrix_adapter = in_ch != out_ch || main_in != main_out;

    let allowed = match policy {
        AsymmetryPolicy::SymmetricOnly => is_symmetric,
        AsymmetryPolicy::AllowMonoToStereo => {
            (in_ch == out_ch && main_in == main_out) || (in_ch == 1 && out_ch == 2)
        }
        AsymmetryPolicy::AllowStereoToMono => {
            (in_ch == out_ch && main_in == main_out) || (in_ch == 2 && out_ch == 1)
        }
        AsymmetryPolicy::AllowAuxSidechain => in_ch == out_ch && main_in == main_out,
        AsymmetryPolicy::AllowAnySupported => true,
    };

    if !allowed {
        return Err(ArrangementError::AsymmetryRejected {
            input_channels: in_ch,
            output_channels: out_ch,
            policy_name: policy_name_zh(policy),
        });
    }

    let summary_zh = if is_symmetric {
        format!(
            "输入输出对称：主总线 {} 声道，辅助输入 {} 条，辅助输出 {} 条",
            out_ch, aux_in_count, aux_out_count
        )
    } else {
        format!(
            "允许非对称布局：主输入 {} 声道，主输出 {} 声道，辅助输入 {} 条，辅助输出 {} 条",
            in_ch, out_ch, aux_in_count, aux_out_count
        )
    };

    Ok(AsymmetryReport {
        is_symmetric,
        main_input_channels: in_ch,
        main_output_channels: out_ch,
        aux_input_count: aux_in_count,
        aux_output_count: aux_out_count,
        requires_matrix_adapter,
        summary_zh,
    })
}

fn select_best_candidate(
    bus: &AudioBusDescriptor,
    requested: SpeakerArrangement,
    fallback: FallbackPolicy,
) -> Option<(SpeakerArrangement, NegotiationOutcome, ChannelMismatchKind)> {
    if bus.supported_arrangements.contains(&requested) {
        return Some((
            requested,
            NegotiationOutcome::AcceptedExact,
            ChannelMismatchKind::None,
        ));
    }

    if requested.has_unknown_reserved_bits() {
        if fallback == FallbackPolicy::FallbackToDefault {
            return Some((
                bus.default_arrangement,
                NegotiationOutcome::AcceptedAdapted,
                ChannelMismatchKind::IncompatibleSpeakerMap,
            ));
        }
        return None;
    }

    let req_ch = requested.channel_count();

    match fallback {
        FallbackPolicy::StrictMatch => None,
        FallbackPolicy::AllowDownmix => {
            let mut best: Option<SpeakerArrangement> = None;
            for cand in &bus.supported_arrangements {
                let c_ch = cand.channel_count();
                if c_ch > 0 && c_ch < req_ch && cand.is_subset_of(requested) {
                    best = match best {
                        None => Some(*cand),
                        Some(prev) if c_ch > prev.channel_count() => Some(*cand),
                        Some(prev) => Some(prev),
                    };
                }
            }
            best.map(|arr| {
                (
                    arr,
                    NegotiationOutcome::AcceptedAdapted,
                    ChannelMismatchKind::DownmixRequired,
                )
            })
        }
        FallbackPolicy::AllowUpmix => {
            let mut best: Option<SpeakerArrangement> = None;
            for cand in &bus.supported_arrangements {
                let c_ch = cand.channel_count();
                if c_ch > req_ch && requested.is_subset_of(*cand) {
                    best = match best {
                        None => Some(*cand),
                        Some(prev) if c_ch < prev.channel_count() => Some(*cand),
                        Some(prev) => Some(prev),
                    };
                }
            }
            best.map(|arr| {
                (
                    arr,
                    NegotiationOutcome::AcceptedAdapted,
                    ChannelMismatchKind::UpmixRequired,
                )
            })
        }
        FallbackPolicy::FallbackToDefault => Some((
            bus.default_arrangement,
            NegotiationOutcome::AcceptedAdapted,
            if bus.default_arrangement.channel_count() < req_ch {
                ChannelMismatchKind::DownmixRequired
            } else if bus.default_arrangement.channel_count() > req_ch {
                ChannelMismatchKind::UpmixRequired
            } else {
                ChannelMismatchKind::IncompatibleSpeakerMap
            },
        )),
        FallbackPolicy::DeactivateAux => {
            if bus.kind == BusKind::Aux {
                Some((
                    SpeakerArrangement::empty(),
                    NegotiationOutcome::DeactivatedAux,
                    ChannelMismatchKind::UnsupportedChannelCount,
                ))
            } else {
                None
            }
        }
    }
}

pub fn negotiate_bus_arrangements(
    topology: &BusTopology,
    request: &HostBusRequest,
    fallback: FallbackPolicy,
    asymmetry_policy: AsymmetryPolicy,
) -> Result<NegotiationResult, ArrangementError> {
    topology.validate()?;

    for idx in request.inputs.keys() {
        if !topology.inputs.contains_key(idx) {
            return Err(ArrangementError::UnknownRequestedBus {
                direction: BusDirection::Input,
                index: *idx,
            });
        }
    }
    for idx in request.outputs.keys() {
        if !topology.outputs.contains_key(idx) {
            return Err(ArrangementError::UnknownRequestedBus {
                direction: BusDirection::Output,
                index: *idx,
            });
        }
    }

    let mut negotiated_inputs = BTreeMap::new();
    let mut negotiated_outputs = BTreeMap::new();
    let mut warnings_zh = Vec::new();
    let mut triggered_bypass = false;

    for (idx, bus) in &topology.inputs {
        let req_arr = request
            .inputs
            .get(idx)
            .copied()
            .unwrap_or(bus.default_arrangement);
        match select_best_candidate(bus, req_arr, fallback) {
            Some((arr, outcome, mismatch)) => {
                let active = outcome != NegotiationOutcome::DeactivatedAux && !arr.is_empty();
                if outcome == NegotiationOutcome::AcceptedAdapted {
                    warnings_zh.push(format!(
                        "输入总线 {} 已退化适配为 {}（原因：{}）",
                        idx,
                        arr.name_zh(),
                        mismatch.label_zh()
                    ));
                } else if outcome == NegotiationOutcome::DeactivatedAux {
                    warnings_zh.push(format!("辅助输入总线 {} 因声道布局不兼容已停用", idx));
                }
                negotiated_inputs.insert(
                    *idx,
                    NegotiatedBusState {
                        direction: BusDirection::Input,
                        index: *idx,
                        kind: bus.kind,
                        active,
                        requested: req_arr,
                        negotiated: arr,
                        outcome,
                        mismatch,
                    },
                );
            }
            None => {
                if request.prefer_bypass_on_failure {
                    triggered_bypass = true;
                    warnings_zh.push(format!(
                        "输入总线 {} 声道协商失败，已标记进入旁通退化模式",
                        idx
                    ));
                    negotiated_inputs.insert(
                        *idx,
                        NegotiatedBusState {
                            direction: BusDirection::Input,
                            index: *idx,
                            kind: bus.kind,
                            active: false,
                            requested: req_arr,
                            negotiated: bus.default_arrangement,
                            outcome: NegotiationOutcome::Bypassed,
                            mismatch: ChannelMismatchKind::IncompatibleSpeakerMap,
                        },
                    );
                } else {
                    return Err(ArrangementError::UnsupportedArrangement {
                        direction: BusDirection::Input,
                        index: *idx,
                        requested_bits: req_arr.bits(),
                    });
                }
            }
        }
    }

    for (idx, bus) in &topology.outputs {
        let req_arr = request
            .outputs
            .get(idx)
            .copied()
            .unwrap_or(bus.default_arrangement);
        match select_best_candidate(bus, req_arr, fallback) {
            Some((arr, outcome, mismatch)) => {
                let active = outcome != NegotiationOutcome::DeactivatedAux && !arr.is_empty();
                if outcome == NegotiationOutcome::AcceptedAdapted {
                    warnings_zh.push(format!(
                        "输出总线 {} 已退化适配为 {}（原因：{}）",
                        idx,
                        arr.name_zh(),
                        mismatch.label_zh()
                    ));
                } else if outcome == NegotiationOutcome::DeactivatedAux {
                    warnings_zh.push(format!("辅助输出总线 {} 因声道布局不兼容已停用", idx));
                }
                negotiated_outputs.insert(
                    *idx,
                    NegotiatedBusState {
                        direction: BusDirection::Output,
                        index: *idx,
                        kind: bus.kind,
                        active,
                        requested: req_arr,
                        negotiated: arr,
                        outcome,
                        mismatch,
                    },
                );
            }
            None => {
                if request.prefer_bypass_on_failure {
                    triggered_bypass = true;
                    warnings_zh.push(format!(
                        "输出总线 {} 声道协商失败，已标记进入旁通退化模式",
                        idx
                    ));
                    negotiated_outputs.insert(
                        *idx,
                        NegotiatedBusState {
                            direction: BusDirection::Output,
                            index: *idx,
                            kind: bus.kind,
                            active: false,
                            requested: req_arr,
                            negotiated: bus.default_arrangement,
                            outcome: NegotiationOutcome::Bypassed,
                            mismatch: ChannelMismatchKind::IncompatibleSpeakerMap,
                        },
                    );
                } else {
                    return Err(ArrangementError::UnsupportedArrangement {
                        direction: BusDirection::Output,
                        index: *idx,
                        requested_bits: req_arr.bits(),
                    });
                }
            }
        }
    }

    let main_in_arr = topology
        .main_input()
        .and_then(|b| negotiated_inputs.get(&b.index))
        .map(|s| s.negotiated)
        .unwrap_or_else(SpeakerArrangement::empty);
    let main_out_arr = topology
        .main_output()
        .and_then(|b| negotiated_outputs.get(&b.index))
        .map(|s| s.negotiated)
        .unwrap_or_else(SpeakerArrangement::empty);

    let aux_in_count = negotiated_inputs
        .values()
        .filter(|s| s.kind == BusKind::Aux && s.active)
        .count();
    let aux_out_count = negotiated_outputs
        .values()
        .filter(|s| s.kind == BusKind::Aux && s.active)
        .count();

    let asymmetry = validate_asymmetry(
        main_in_arr,
        main_out_arr,
        aux_in_count,
        aux_out_count,
        asymmetry_policy,
    )?;

    let bypass_plan = if triggered_bypass {
        Some(build_bypass_plan(
            main_in_arr,
            main_out_arr,
            BypassDegradationState::SoftBypass,
            "声道布局协商未达成精确匹配，启用软旁通路由矩阵".to_string(),
        ))
    } else if asymmetry.requires_matrix_adapter {
        Some(build_bypass_plan(
            main_in_arr,
            main_out_arr,
            BypassDegradationState::Active,
            "主总线输入输出非对称，启用声道适配矩阵".to_string(),
        ))
    } else {
        None
    };

    Ok(NegotiationResult {
        inputs: negotiated_inputs,
        outputs: negotiated_outputs,
        asymmetry,
        bypass_plan,
        warnings_zh,
    })
}

#[cfg(test)]
mod tests;
