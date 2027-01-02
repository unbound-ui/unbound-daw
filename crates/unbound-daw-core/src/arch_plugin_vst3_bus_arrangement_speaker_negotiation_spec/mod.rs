use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SPEAKER_LEFT: u64 = 1 << 0;
const SPEAKER_RIGHT: u64 = 1 << 1;
const SPEAKER_CENTER: u64 = 1 << 2;
const SPEAKER_LFE: u64 = 1 << 3;
const SPEAKER_LEFT_SURROUND: u64 = 1 << 4;
const SPEAKER_RIGHT_SURROUND: u64 = 1 << 5;
const SPEAKER_SIDE_LEFT: u64 = 1 << 9;
const SPEAKER_SIDE_RIGHT: u64 = 1 << 10;
const SPEAKER_TOP_FRONT_LEFT: u64 = 1 << 12;
const SPEAKER_TOP_FRONT_RIGHT: u64 = 1 << 14;
const SPEAKER_TOP_REAR_LEFT: u64 = 1 << 15;
const SPEAKER_TOP_REAR_RIGHT: u64 = 1 << 17;
const SPEAKER_MONO: u64 = 1 << 19;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SpeakerArrangement(u64);

impl SpeakerArrangement {
    pub fn new(bits: u64) -> Self {
        Self(bits)
    }

    pub fn empty() -> Self {
        Self(0)
    }

    pub fn mono() -> Self {
        Self(SPEAKER_MONO)
    }

    pub fn stereo() -> Self {
        Self(SPEAKER_LEFT | SPEAKER_RIGHT)
    }

    pub fn lcr() -> Self {
        Self(SPEAKER_LEFT | SPEAKER_RIGHT | SPEAKER_CENTER)
    }

    pub fn quad() -> Self {
        Self(SPEAKER_LEFT | SPEAKER_RIGHT | SPEAKER_LEFT_SURROUND | SPEAKER_RIGHT_SURROUND)
    }

    pub fn surround_5_0() -> Self {
        Self(
            SPEAKER_LEFT
                | SPEAKER_RIGHT
                | SPEAKER_CENTER
                | SPEAKER_LEFT_SURROUND
                | SPEAKER_RIGHT_SURROUND,
        )
    }

    pub fn surround_5_1() -> Self {
        Self(Self::surround_5_0().0 | SPEAKER_LFE)
    }

    pub fn surround_7_1() -> Self {
        Self(Self::surround_5_1().0 | SPEAKER_SIDE_LEFT | SPEAKER_SIDE_RIGHT)
    }

    pub fn atmos_7_1_4() -> Self {
        Self(
            Self::surround_7_1().0
                | SPEAKER_TOP_FRONT_LEFT
                | SPEAKER_TOP_FRONT_RIGHT
                | SPEAKER_TOP_REAR_LEFT
                | SPEAKER_TOP_REAR_RIGHT,
        )
    }

    pub fn bits(self) -> u64 {
        self.0
    }

    pub fn channel_count(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    pub fn is_subset_of(self, other: Self) -> bool {
        other.contains(self)
    }

    pub fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    pub fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn is_standard_layout(self) -> bool {
        let standard = [
            Self::empty().0,
            Self::mono().0,
            Self::stereo().0,
            Self::lcr().0,
            Self::quad().0,
            Self::surround_5_0().0,
            Self::surround_5_1().0,
            Self::surround_7_1().0,
            Self::atmos_7_1_4().0,
        ];
        standard.contains(&self.0)
    }

    pub fn label_zh(self) -> &'static str {
        match self.0 {
            0 => "空布局",
            x if x == Self::mono().0 => "单声道",
            x if x == Self::stereo().0 => "立体声",
            x if x == Self::lcr().0 => "三声道",
            x if x == Self::quad().0 => "四声道",
            x if x == Self::surround_5_0().0 => "5.0环绕声",
            x if x == Self::surround_5_1().0 => "5.1环绕声",
            x if x == Self::surround_7_1().0 => "7.1环绕声",
            x if x == Self::atmos_7_1_4().0 => "7.1.4全景声",
            _ => "自定义声道布局",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusType {
    Main,
    Aux,
}

impl BusType {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Main => "主总线",
            Self::Aux => "辅助总线",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBusDescriptor {
    pub bus_index: usize,
    pub direction: BusDirection,
    pub bus_type: BusType,
    pub name: String,
    pub default_arrangement: SpeakerArrangement,
    pub supported_arrangements: BTreeSet<u64>,
    pub is_default_active: bool,
}

impl AudioBusDescriptor {
    pub fn new(
        bus_index: usize,
        direction: BusDirection,
        bus_type: BusType,
        name: String,
        default_arrangement: SpeakerArrangement,
        supported: &[SpeakerArrangement],
        is_default_active: bool,
    ) -> Self {
        let mut supported_arrangements = BTreeSet::new();
        for item in supported {
            supported_arrangements.insert(item.bits());
        }
        supported_arrangements.insert(default_arrangement.bits());
        Self {
            bus_index,
            direction,
            bus_type,
            name,
            default_arrangement,
            supported_arrangements,
            is_default_active,
        }
    }

    pub fn supports(&self, arrangement: SpeakerArrangement) -> bool {
        self.supported_arrangements.contains(&arrangement.bits())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusArrangementRequest {
    pub inputs: BTreeMap<usize, SpeakerArrangement>,
    pub outputs: BTreeMap<usize, SpeakerArrangement>,
}

impl BusArrangementRequest {
    pub fn new(
        inputs: BTreeMap<usize, SpeakerArrangement>,
        outputs: BTreeMap<usize, SpeakerArrangement>,
    ) -> Self {
        Self { inputs, outputs }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginBusCapabilities {
    pub input_buses: BTreeMap<usize, AudioBusDescriptor>,
    pub output_buses: BTreeMap<usize, AudioBusDescriptor>,
    pub max_total_channels: usize,
    pub allow_aux_fallback_to_empty: bool,
    pub require_main_output_active: bool,
    pub enforce_main_io_symmetry_when_no_aux: bool,
}

impl PluginBusCapabilities {
    pub fn new(
        input_buses: BTreeMap<usize, AudioBusDescriptor>,
        output_buses: BTreeMap<usize, AudioBusDescriptor>,
        max_total_channels: usize,
    ) -> Self {
        Self {
            input_buses,
            output_buses,
            max_total_channels,
            allow_aux_fallback_to_empty: true,
            require_main_output_active: true,
            enforce_main_io_symmetry_when_no_aux: false,
        }
    }

    pub fn has_aux_bus(&self) -> bool {
        self.input_buses
            .values()
            .any(|bus| bus.bus_type == BusType::Aux)
            || self
                .output_buses
                .values()
                .any(|bus| bus.bus_type == BusType::Aux)
    }

    pub fn main_input_index(&self) -> Option<usize> {
        self.input_buses
            .values()
            .find(|bus| bus.bus_type == BusType::Main)
            .map(|bus| bus.bus_index)
    }

    pub fn main_output_index(&self) -> Option<usize> {
        self.output_buses
            .values()
            .find(|bus| bus.bus_type == BusType::Main)
            .map(|bus| bus.bus_index)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NegotiationError {
    EmptyPluginCapabilities,
    InvalidSampleBlockSize {
        block_size: usize,
    },
    ArrangementCountMismatch {
        direction: BusDirection,
        required_count: usize,
        actual: usize,
    },
    BusNotFound {
        direction: BusDirection,
        bus_index: usize,
    },
    InvalidBusRole {
        bus_index: usize,
        reason: String,
    },
    UnsupportedArrangement {
        direction: BusDirection,
        bus_index: usize,
        requested: SpeakerArrangement,
    },
    MainBusCannotBeEmpty {
        direction: BusDirection,
        bus_index: usize,
    },
    MainOutputMustBeActive {
        bus_index: usize,
    },
    ChannelLimitExceeded {
        total_channels: usize,
        max_channels: usize,
    },
    ActiveStateWhileProcessing,
    MainIoSymmetryViolated {
        input_channels: usize,
        output_channels: usize,
    },
    EmptySidechainSourceId,
    SidechainSourceMismatch {
        target_aux_bus: usize,
        source_arrangement: SpeakerArrangement,
        bus_arrangement: SpeakerArrangement,
    },
}

impl fmt::Display for NegotiationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPluginCapabilities => write!(f, "插件未声明任何音频输入或输出总线"),
            Self::InvalidSampleBlockSize { block_size } => {
                write!(f, "采样块大小必须大于零，当前为 {block_size}")
            }
            Self::ArrangementCountMismatch {
                direction,
                required_count,
                actual,
            } => write!(
                f,
                "{}总线布局数量不匹配：预期 {required_count}，实际 {actual}",
                direction.label_zh()
            ),
            Self::BusNotFound {
                direction,
                bus_index,
            } => write!(
                f,
                "未找到指定的{}总线，索引为 {bus_index}",
                direction.label_zh()
            ),
            Self::InvalidBusRole { bus_index, reason } => {
                write!(f, "总线 {bus_index} 角色无效：{reason}")
            }
            Self::UnsupportedArrangement {
                direction,
                bus_index,
                requested,
            } => write!(
                f,
                "{}总线 {bus_index} 不支持请求的声道布局：{}（{}声道）",
                direction.label_zh(),
                requested.label_zh(),
                requested.channel_count()
            ),
            Self::MainBusCannotBeEmpty {
                direction,
                bus_index,
            } => write!(
                f,
                "{}主总线 {bus_index} 不允许协商为空布局",
                direction.label_zh()
            ),
            Self::MainOutputMustBeActive { bus_index } => {
                write!(f, "主输出总线 {bus_index} 必须保持激活状态")
            }
            Self::ChannelLimitExceeded {
                total_channels,
                max_channels,
            } => write!(
                f,
                "协商后的总声道数 {total_channels} 超出上限 {max_channels}"
            ),
            Self::ActiveStateWhileProcessing => {
                write!(f, "音频处理阶段禁止变更总线布局或激活状态")
            }
            Self::MainIoSymmetryViolated {
                input_channels,
                output_channels,
            } => write!(
                f,
                "无辅助总线插件要求主输入与主输出声道数对称：输入 {input_channels}，输出 {output_channels}"
            ),
            Self::EmptySidechainSourceId => write!(f, "侧链源标识不能为空"),
            Self::SidechainSourceMismatch {
                target_aux_bus,
                source_arrangement,
                bus_arrangement,
            } => write!(
                f,
                "侧链源声道布局（{}）与辅助输入总线 {target_aux_bus}（{}）不兼容",
                source_arrangement.label_zh(),
                bus_arrangement.label_zh()
            ),
        }
    }
}

impl std::error::Error for NegotiationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiationStatus {
    AcceptedExact,
    AcceptedWithFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NegotiationPlan {
    pub input_arrangements: BTreeMap<usize, SpeakerArrangement>,
    pub output_arrangements: BTreeMap<usize, SpeakerArrangement>,
    pub active_inputs: BTreeSet<usize>,
    pub active_outputs: BTreeSet<usize>,
    pub total_input_channels: usize,
    pub total_output_channels: usize,
    pub fallback_notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BusNegotiationResult {
    pub status: NegotiationStatus,
    pub plan: NegotiationPlan,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessorLifecycleState {
    Stopped,
    SetupDone,
    Processing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidechainRoute {
    pub source_id: String,
    pub target_aux_bus: usize,
    pub source_arrangement: SpeakerArrangement,
    pub enabled: bool,
}

impl SidechainRoute {
    pub fn new(
        source_id: String,
        target_aux_bus: usize,
        source_arrangement: SpeakerArrangement,
        enabled: bool,
    ) -> Self {
        Self {
            source_id,
            target_aux_bus,
            source_arrangement,
            enabled,
        }
    }
}

pub fn can_adapt_arrangement(source: SpeakerArrangement, target: SpeakerArrangement) -> bool {
    if source == target {
        return true;
    }
    if source.is_empty() || target.is_empty() {
        return false;
    }
    if source == SpeakerArrangement::mono() && target == SpeakerArrangement::stereo() {
        return true;
    }
    if source == SpeakerArrangement::stereo() && target == SpeakerArrangement::mono() {
        return true;
    }
    source.is_subset_of(target)
}

pub fn choose_best_fallback_arrangement(
    descriptor: &AudioBusDescriptor,
    requested: SpeakerArrangement,
    allow_empty_fallback: bool,
) -> Option<SpeakerArrangement> {
    if descriptor.supports(requested) {
        return Some(requested);
    }
    let req_channels = requested.channel_count();
    let mut best_superset: Option<(usize, u64)> = None;
    let mut best_subset: Option<(usize, u64)> = None;
    for bits in &descriptor.supported_arrangements {
        let candidate = SpeakerArrangement::new(*bits);
        if candidate.is_empty() && !(descriptor.bus_type == BusType::Aux && allow_empty_fallback) {
            continue;
        }
        let ch = candidate.channel_count();
        if !requested.is_empty() && requested.is_subset_of(candidate) {
            let replace = match best_superset {
                None => true,
                Some((best_ch, best_bits)) => ch < best_ch || (ch == best_ch && *bits < best_bits),
            };
            if replace {
                best_superset = Some((ch, *bits));
            }
        }
        if !candidate.is_empty() && candidate.is_subset_of(requested) {
            let replace = match best_subset {
                None => true,
                Some((best_ch, best_bits)) => ch > best_ch || (ch == best_ch && *bits < best_bits),
            };
            if replace {
                best_subset = Some((ch, *bits));
            }
        }
    }
    if let Some((_, bits)) = best_superset {
        return Some(SpeakerArrangement::new(bits));
    }
    if let Some((_, bits)) = best_subset {
        return Some(SpeakerArrangement::new(bits));
    }
    if req_channels == 1 && descriptor.supports(SpeakerArrangement::stereo()) {
        return Some(SpeakerArrangement::stereo());
    }
    if req_channels == 2 && descriptor.supports(SpeakerArrangement::mono()) {
        return Some(SpeakerArrangement::mono());
    }
    if !descriptor.default_arrangement.is_empty() {
        return Some(descriptor.default_arrangement);
    }
    if descriptor.bus_type == BusType::Aux && allow_empty_fallback {
        return Some(SpeakerArrangement::empty());
    }
    None
}

pub struct BusActivationController {
    capabilities: PluginBusCapabilities,
    block_size: usize,
    lifecycle_state: ProcessorLifecycleState,
    negotiated_inputs: BTreeMap<usize, SpeakerArrangement>,
    negotiated_outputs: BTreeMap<usize, SpeakerArrangement>,
    active_inputs: BTreeSet<usize>,
    active_outputs: BTreeSet<usize>,
    sidechain_routes: BTreeMap<usize, SidechainRoute>,
}

impl BusActivationController {
    pub fn new(
        capabilities: PluginBusCapabilities,
        block_size: usize,
    ) -> Result<Self, NegotiationError> {
        if capabilities.input_buses.is_empty() && capabilities.output_buses.is_empty() {
            return Err(NegotiationError::EmptyPluginCapabilities);
        }
        if block_size == 0 {
            return Err(NegotiationError::InvalidSampleBlockSize { block_size });
        }
        let mut negotiated_inputs = BTreeMap::new();
        let mut active_inputs = BTreeSet::new();
        for (idx, desc) in &capabilities.input_buses {
            negotiated_inputs.insert(*idx, desc.default_arrangement);
            if desc.is_default_active && !desc.default_arrangement.is_empty() {
                active_inputs.insert(*idx);
            }
        }
        let mut negotiated_outputs = BTreeMap::new();
        let mut active_outputs = BTreeSet::new();
        for (idx, desc) in &capabilities.output_buses {
            negotiated_outputs.insert(*idx, desc.default_arrangement);
            if desc.is_default_active && !desc.default_arrangement.is_empty() {
                active_outputs.insert(*idx);
            }
        }
        Ok(Self {
            capabilities,
            block_size,
            lifecycle_state: ProcessorLifecycleState::SetupDone,
            negotiated_inputs,
            negotiated_outputs,
            active_inputs,
            active_outputs,
            sidechain_routes: BTreeMap::new(),
        })
    }

    pub fn block_size(&self) -> usize {
        self.block_size
    }

    pub fn lifecycle_state(&self) -> ProcessorLifecycleState {
        self.lifecycle_state
    }

    pub fn is_bus_active(&self, direction: BusDirection, bus_index: usize) -> bool {
        match direction {
            BusDirection::Input => self.active_inputs.contains(&bus_index),
            BusDirection::Output => self.active_outputs.contains(&bus_index),
        }
    }

    pub fn active_bus_count(&self, direction: BusDirection) -> usize {
        match direction {
            BusDirection::Input => self.active_inputs.len(),
            BusDirection::Output => self.active_outputs.len(),
        }
    }

    pub fn negotiated_arrangement(
        &self,
        direction: BusDirection,
        bus_index: usize,
    ) -> Option<SpeakerArrangement> {
        match direction {
            BusDirection::Input => self.negotiated_inputs.get(&bus_index).copied(),
            BusDirection::Output => self.negotiated_outputs.get(&bus_index).copied(),
        }
    }

    pub fn total_active_channels(&self, direction: BusDirection) -> usize {
        match direction {
            BusDirection::Input => self
                .active_inputs
                .iter()
                .filter_map(|idx| self.negotiated_inputs.get(idx))
                .map(|arr| arr.channel_count())
                .sum(),
            BusDirection::Output => self
                .active_outputs
                .iter()
                .filter_map(|idx| self.negotiated_outputs.get(idx))
                .map(|arr| arr.channel_count())
                .sum(),
        }
    }

    pub fn sidechain_route(&self, target_aux_bus: usize) -> Option<&SidechainRoute> {
        self.sidechain_routes.get(&target_aux_bus)
    }

    pub fn set_bus_arrangements(
        &mut self,
        request: &BusArrangementRequest,
        allow_fallback: bool,
    ) -> Result<BusNegotiationResult, NegotiationError> {
        if self.lifecycle_state == ProcessorLifecycleState::Processing {
            return Err(NegotiationError::ActiveStateWhileProcessing);
        }
        if request.inputs.len() != self.capabilities.input_buses.len() {
            return Err(NegotiationError::ArrangementCountMismatch {
                direction: BusDirection::Input,
                required_count: self.capabilities.input_buses.len(),
                actual: request.inputs.len(),
            });
        }
        if request.outputs.len() != self.capabilities.output_buses.len() {
            return Err(NegotiationError::ArrangementCountMismatch {
                direction: BusDirection::Output,
                required_count: self.capabilities.output_buses.len(),
                actual: request.outputs.len(),
            });
        }

        let mut next_inputs = BTreeMap::new();
        let mut next_outputs = BTreeMap::new();
        let mut next_active_inputs = BTreeSet::new();
        let mut next_active_outputs = BTreeSet::new();
        let mut fallback_notes = Vec::new();
        let mut used_fallback = false;

        for (idx, requested) in &request.inputs {
            let desc =
                self.capabilities
                    .input_buses
                    .get(idx)
                    .ok_or(NegotiationError::BusNotFound {
                        direction: BusDirection::Input,
                        bus_index: *idx,
                    })?;
            let chosen = Self::resolve_single_bus(
                desc,
                *requested,
                allow_fallback,
                self.capabilities.allow_aux_fallback_to_empty,
                &mut fallback_notes,
                &mut used_fallback,
            )?;
            if desc.bus_type == BusType::Main && chosen.is_empty() {
                return Err(NegotiationError::MainBusCannotBeEmpty {
                    direction: BusDirection::Input,
                    bus_index: *idx,
                });
            }
            next_inputs.insert(*idx, chosen);
            if !chosen.is_empty() && self.active_inputs.contains(idx) {
                next_active_inputs.insert(*idx);
            }
        }

        for (idx, requested) in &request.outputs {
            let desc =
                self.capabilities
                    .output_buses
                    .get(idx)
                    .ok_or(NegotiationError::BusNotFound {
                        direction: BusDirection::Output,
                        bus_index: *idx,
                    })?;
            let chosen = Self::resolve_single_bus(
                desc,
                *requested,
                allow_fallback,
                self.capabilities.allow_aux_fallback_to_empty,
                &mut fallback_notes,
                &mut used_fallback,
            )?;
            if desc.bus_type == BusType::Main && chosen.is_empty() {
                return Err(NegotiationError::MainBusCannotBeEmpty {
                    direction: BusDirection::Output,
                    bus_index: *idx,
                });
            }
            next_outputs.insert(*idx, chosen);
            if !chosen.is_empty()
                && (self.active_outputs.contains(idx) || desc.bus_type == BusType::Main)
            {
                next_active_outputs.insert(*idx);
            }
        }

        if self.capabilities.enforce_main_io_symmetry_when_no_aux
            && !self.capabilities.has_aux_bus()
        {
            if let (Some(main_in), Some(main_out)) = (
                self.capabilities.main_input_index(),
                self.capabilities.main_output_index(),
            ) {
                let in_ch = match next_inputs.get(&main_in) {
                    Some(a) => a.channel_count(),
                    None => 0,
                };
                let out_ch = match next_outputs.get(&main_out) {
                    Some(a) => a.channel_count(),
                    None => 0,
                };
                if in_ch != out_ch {
                    return Err(NegotiationError::MainIoSymmetryViolated {
                        input_channels: in_ch,
                        output_channels: out_ch,
                    });
                }
            }
        }

        let total_input_channels: usize = next_inputs.values().map(|a| a.channel_count()).sum();
        let total_output_channels: usize = next_outputs.values().map(|a| a.channel_count()).sum();
        let total_channels = total_input_channels + total_output_channels;
        if total_channels > self.capabilities.max_total_channels {
            return Err(NegotiationError::ChannelLimitExceeded {
                total_channels,
                max_channels: self.capabilities.max_total_channels,
            });
        }

        self.negotiated_inputs = next_inputs.clone();
        self.negotiated_outputs = next_outputs.clone();
        self.active_inputs = next_active_inputs.clone();
        self.active_outputs = next_active_outputs.clone();

        let status = if used_fallback {
            NegotiationStatus::AcceptedWithFallback
        } else {
            NegotiationStatus::AcceptedExact
        };

        Ok(BusNegotiationResult {
            status,
            plan: NegotiationPlan {
                input_arrangements: next_inputs,
                output_arrangements: next_outputs,
                active_inputs: next_active_inputs,
                active_outputs: next_active_outputs,
                total_input_channels,
                total_output_channels,
                fallback_notes,
            },
        })
    }

    fn resolve_single_bus(
        desc: &AudioBusDescriptor,
        requested: SpeakerArrangement,
        allow_fallback: bool,
        allow_aux_empty: bool,
        fallback_notes: &mut Vec<String>,
        used_fallback: &mut bool,
    ) -> Result<SpeakerArrangement, NegotiationError> {
        if desc.supports(requested) {
            return Ok(requested);
        }
        if !allow_fallback {
            return Err(NegotiationError::UnsupportedArrangement {
                direction: desc.direction,
                bus_index: desc.bus_index,
                requested,
            });
        }
        match choose_best_fallback_arrangement(desc, requested, allow_aux_empty) {
            Some(chosen) => {
                *used_fallback = true;
                fallback_notes.push(format!(
                    "{}总线 {} 从 {} 回退为 {}",
                    desc.direction.label_zh(),
                    desc.bus_index,
                    requested.label_zh(),
                    chosen.label_zh()
                ));
                Ok(chosen)
            }
            None => Err(NegotiationError::UnsupportedArrangement {
                direction: desc.direction,
                bus_index: desc.bus_index,
                requested,
            }),
        }
    }

    pub fn activate_bus(
        &mut self,
        direction: BusDirection,
        bus_index: usize,
        active: bool,
    ) -> Result<(), NegotiationError> {
        if self.lifecycle_state == ProcessorLifecycleState::Processing {
            return Err(NegotiationError::ActiveStateWhileProcessing);
        }
        match direction {
            BusDirection::Input => {
                let desc = self.capabilities.input_buses.get(&bus_index).ok_or(
                    NegotiationError::BusNotFound {
                        direction,
                        bus_index,
                    },
                )?;
                let arr = match self.negotiated_inputs.get(&bus_index).copied() {
                    Some(a) => a,
                    None => desc.default_arrangement,
                };
                if active {
                    if desc.bus_type == BusType::Main && arr.is_empty() {
                        return Err(NegotiationError::MainBusCannotBeEmpty {
                            direction,
                            bus_index,
                        });
                    }
                    self.active_inputs.insert(bus_index);
                } else {
                    self.active_inputs.remove(&bus_index);
                }
            }
            BusDirection::Output => {
                let desc = self.capabilities.output_buses.get(&bus_index).ok_or(
                    NegotiationError::BusNotFound {
                        direction,
                        bus_index,
                    },
                )?;
                if !active
                    && desc.bus_type == BusType::Main
                    && self.capabilities.require_main_output_active
                {
                    return Err(NegotiationError::MainOutputMustBeActive { bus_index });
                }
                if active {
                    self.active_outputs.insert(bus_index);
                } else {
                    self.active_outputs.remove(&bus_index);
                }
            }
        }
        Ok(())
    }

    pub fn attach_sidechain(&mut self, route: SidechainRoute) -> Result<(), NegotiationError> {
        if self.lifecycle_state == ProcessorLifecycleState::Processing {
            return Err(NegotiationError::ActiveStateWhileProcessing);
        }
        if route.source_id.trim().is_empty() {
            return Err(NegotiationError::EmptySidechainSourceId);
        }
        let target_aux_bus = route.target_aux_bus;
        let desc = self.capabilities.input_buses.get(&target_aux_bus).ok_or(
            NegotiationError::BusNotFound {
                direction: BusDirection::Input,
                bus_index: target_aux_bus,
            },
        )?;
        if desc.bus_type != BusType::Aux {
            return Err(NegotiationError::InvalidBusRole {
                bus_index: target_aux_bus,
                reason: "侧链仅允许绑定到辅助输入总线".to_string(),
            });
        }
        let bus_arr = match self.negotiated_inputs.get(&target_aux_bus).copied() {
            Some(a) => a,
            None => desc.default_arrangement,
        };
        if !can_adapt_arrangement(route.source_arrangement, bus_arr) {
            return Err(NegotiationError::SidechainSourceMismatch {
                target_aux_bus,
                source_arrangement: route.source_arrangement,
                bus_arrangement: bus_arr,
            });
        }
        if route.enabled {
            self.active_inputs.insert(target_aux_bus);
        } else {
            self.active_inputs.remove(&target_aux_bus);
        }
        self.sidechain_routes.insert(target_aux_bus, route);
        Ok(())
    }

    pub fn detach_sidechain(&mut self, target_aux_bus: usize) -> Result<bool, NegotiationError> {
        if self.lifecycle_state == ProcessorLifecycleState::Processing {
            return Err(NegotiationError::ActiveStateWhileProcessing);
        }
        let removed = self.sidechain_routes.remove(&target_aux_bus).is_some();
        if removed {
            self.active_inputs.remove(&target_aux_bus);
        }
        Ok(removed)
    }

    pub fn begin_processing(&mut self) -> Result<(), NegotiationError> {
        if self.capabilities.require_main_output_active {
            if let Some(main_out) = self.capabilities.main_output_index() {
                if !self.active_outputs.contains(&main_out) {
                    return Err(NegotiationError::MainOutputMustBeActive {
                        bus_index: main_out,
                    });
                }
            }
        }
        self.lifecycle_state = ProcessorLifecycleState::Processing;
        Ok(())
    }

    pub fn stop_processing(&mut self) {
        self.lifecycle_state = ProcessorLifecycleState::SetupDone;
    }
}

#[cfg(test)]
mod tests;
