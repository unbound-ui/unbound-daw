use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SUPPORTED_SCHEMA_VERSION: u32 = 1;
const MIN_GAIN_CENTI_DB: i32 = -14400;
const MAX_GAIN_CENTI_DB: i32 = 2400;
const MIN_PAN_MILLI: i32 = -1000;
const MAX_PAN_MILLI: i32 = 1000;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ChannelLayout {
    Mono,
    Stereo,
    MidSide,
    Lcr,
    Quad,
    Surround51,
    Surround71,
    Atmos714,
}

impl ChannelLayout {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Mono => 1,
            Self::Stereo | Self::MidSide => 2,
            Self::Lcr => 3,
            Self::Quad => 4,
            Self::Surround51 => 6,
            Self::Surround71 => 8,
            Self::Atmos714 => 12,
        }
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Mono => "单声道",
            Self::Stereo => "立体声",
            Self::MidSide => "中侧立体声",
            Self::Lcr => "左中右三声道",
            Self::Quad => "四声道",
            Self::Surround51 => "5.1 环绕声",
            Self::Surround71 => "7.1 环绕声",
            Self::Atmos714 => "7.1.4 空间音频",
        }
    }

    pub fn compatibility_with(self, target: Self) -> LayoutCompatibility {
        if self == target {
            return LayoutCompatibility::ExactMatch;
        }
        match (self, target) {
            (Self::Mono, Self::Stereo | Self::MidSide) => LayoutCompatibility::DualMonoSplit,
            (Self::Stereo, Self::MidSide) | (Self::MidSide, Self::Stereo) => {
                LayoutCompatibility::MatrixTransformRequired
            }
            (src, dst) if src.channel_count() < dst.channel_count() => {
                LayoutCompatibility::UpmixRequired
            }
            (src, dst) if src.channel_count() > dst.channel_count() => {
                LayoutCompatibility::DownmixRequired
            }
            _ => LayoutCompatibility::Incompatible,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum LayoutCompatibility {
    ExactMatch,
    DualMonoSplit,
    MatrixTransformRequired,
    UpmixRequired,
    DownmixRequired,
    Incompatible,
}

impl LayoutCompatibility {
    pub fn requires_adaptation(self) -> bool {
        !matches!(self, Self::ExactMatch)
    }

    pub fn is_lossy(self) -> bool {
        matches!(self, Self::DownmixRequired | Self::Incompatible)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum SlotZone {
    InputStage,
    PreFaderInsert,
    FaderStage,
    PostFaderInsert,
    SendBus,
    SidechainInput,
}

impl SlotZone {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::InputStage => "输入前置级",
            Self::PreFaderInsert => "推子前插入槽",
            Self::FaderStage => "推子与声像级",
            Self::PostFaderInsert => "推子后插入槽",
            Self::SendBus => "辅助发送槽",
            Self::SidechainInput => "侧链输入槽",
        }
    }

    pub fn is_insert_zone(self) -> bool {
        matches!(self, Self::PreFaderInsert | Self::PostFaderInsert)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum TapPoint {
    PreFader,
    PostFader,
    PostPan,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct SlotAddress {
    pub zone: SlotZone,
    pub index: usize,
}

impl SlotAddress {
    pub fn new(zone: SlotZone, index: usize) -> Self {
        Self { zone, index }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PluginDescriptor {
    pub plugin_id: String,
    pub vendor: String,
    pub supported_layouts: BTreeSet<ChannelLayout>,
    pub latency_samples: u32,
    pub supports_sidechain: bool,
    pub parameter_ids: BTreeSet<String>,
}

impl PluginDescriptor {
    pub fn supports_layout(&self, layout: ChannelLayout) -> bool {
        self.supported_layouts.contains(&layout)
    }
}

#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct PluginRegistry {
    plugins: BTreeMap<String, PluginDescriptor>,
}

impl PluginRegistry {
    pub fn new() -> Self {
        Self {
            plugins: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, descriptor: PluginDescriptor) -> Result<(), PresetRemapError> {
        if descriptor.plugin_id.trim().is_empty() {
            return Err(PresetRemapError::InvalidPluginDescriptor {
                reason: String::from("插件标识不能为空"),
            });
        }
        if descriptor.supported_layouts.is_empty() {
            return Err(PresetRemapError::InvalidPluginDescriptor {
                reason: format!(
                    "插件 {} 至少需声明一种受支持的声道布局",
                    descriptor.plugin_id
                ),
            });
        }
        self.plugins
            .insert(descriptor.plugin_id.clone(), descriptor);
        Ok(())
    }

    pub fn get(&self, plugin_id: &str) -> Option<&PluginDescriptor> {
        self.plugins.get(plugin_id)
    }

    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PresetSlotEntry {
    pub stable_key: String,
    pub zone: SlotZone,
    pub source_index: usize,
    pub plugin_id: String,
    pub bypassed: bool,
    pub wet_mix_percent: u8,
    pub tap_point: Option<TapPoint>,
    pub sidechain_source_bus: Option<String>,
    pub parameters: BTreeMap<String, i64>,
    pub required_layout: ChannelLayout,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ChannelStripPreset {
    pub preset_id: String,
    pub name: String,
    pub schema_version: u32,
    pub authored_layout: ChannelLayout,
    pub input_gain_centi_db: i32,
    pub fader_centi_db: i32,
    pub pan_milli: i32,
    pub phase_inverted: bool,
    pub slots: Vec<PresetSlotEntry>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TargetSlotState {
    pub address: SlotAddress,
    pub stable_key: String,
    pub plugin_id: String,
    pub locked: bool,
    pub bypassed: bool,
    pub offline_placeholder: bool,
    pub adaptation_matrix: Option<LayoutCompatibility>,
    pub latency_samples: u32,
    pub parameters: BTreeMap<String, i64>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AutomationBinding {
    pub lane_id: String,
    pub target_stable_key: String,
    pub parameter_id: String,
    pub source_address: SlotAddress,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TargetChannelSpec {
    pub channel_id: String,
    pub layout: ChannelLayout,
    pub zone_capacities: BTreeMap<SlotZone, usize>,
    pub allow_spill_pre_to_post: bool,
    pub allow_sidechain: bool,
    pub max_latency_budget_samples: u32,
    pub input_gain_centi_db: i32,
    pub fader_centi_db: i32,
    pub pan_milli: i32,
    pub phase_inverted: bool,
    pub existing_slots: Vec<TargetSlotState>,
    pub automation_bindings: Vec<AutomationBinding>,
}

impl TargetChannelSpec {
    pub fn capacity_for(&self, zone: SlotZone) -> usize {
        self.zone_capacities.get(&zone).copied().unwrap_or(0)
    }

    pub fn current_latency_samples(&self) -> u32 {
        let mut total: u32 = 0;
        for slot in &self.existing_slots {
            if !slot.bypassed && !slot.offline_placeholder {
                total = total.saturating_add(slot.latency_samples);
            }
        }
        total
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TargetChannelSnapshot {
    pub channel_id: String,
    pub captured_slot_count: usize,
    pub captured_latency_samples: u32,
    pub state: TargetChannelSpec,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PresetLoadMode {
    ReplaceAll,
    MergeAppend,
    SelectiveZones(BTreeSet<SlotZone>),
    DryRunPreview,
}

impl PresetLoadMode {
    pub fn includes_zone(&self, zone: SlotZone) -> bool {
        match self {
            Self::ReplaceAll | Self::MergeAppend | Self::DryRunPreview => true,
            Self::SelectiveZones(zones) => zones.contains(&zone),
        }
    }

    pub fn is_dry_run(&self) -> bool {
        matches!(self, Self::DryRunPreview)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SlotOverflowPolicy {
    StrictReject,
    TruncateTail,
    SpillToPostFader,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum LockedSlotPolicy {
    StrictReject,
    SkipLockedAndShift,
    PreserveLockedDropPreset,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChannelMismatchPolicy {
    StrictReject,
    AutoAdaptMatrix,
    BypassIncompatible,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MissingPluginPolicy {
    StrictReject,
    InsertOfflinePlaceholder,
    SkipMissing,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AutomationPolicy {
    RemapByStableSlotKey,
    ClearAffectedLanes,
    KeepOrphanedSuspended,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SlotRemapPolicy {
    pub overflow: SlotOverflowPolicy,
    pub locked_slot: LockedSlotPolicy,
    pub channel_mismatch: ChannelMismatchPolicy,
    pub missing_plugin: MissingPluginPolicy,
    pub automation: AutomationPolicy,
    pub enforce_latency_budget: bool,
    pub preserve_fader_and_pan_on_selective: bool,
}

impl Default for SlotRemapPolicy {
    fn default() -> Self {
        Self {
            overflow: SlotOverflowPolicy::TruncateTail,
            locked_slot: LockedSlotPolicy::SkipLockedAndShift,
            channel_mismatch: ChannelMismatchPolicy::AutoAdaptMatrix,
            missing_plugin: MissingPluginPolicy::InsertOfflinePlaceholder,
            automation: AutomationPolicy::RemapByStableSlotKey,
            enforce_latency_budget: true,
            preserve_fader_and_pan_on_selective: true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RemapAction {
    Placed,
    Shifted,
    Spilled,
    AdaptedWithMatrix,
    OfflinePlaceholder,
    BypassedIncompatible,
    PreservedExisting,
    SkippedLocked,
    DroppedOverflow,
    SkippedMissing,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RemapOperation {
    pub stable_key: String,
    pub plugin_id: String,
    pub source_address: Option<SlotAddress>,
    pub target_address: Option<SlotAddress>,
    pub action: RemapAction,
    pub adaptation: Option<LayoutCompatibility>,
    pub detail: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum AutomationRemapStatus {
    Rebound(SlotAddress),
    Suspended,
    Cleared,
    Unchanged(SlotAddress),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AutomationRemapOutcome {
    pub lane_id: String,
    pub target_stable_key: String,
    pub parameter_id: String,
    pub status: AutomationRemapStatus,
    pub reason: String,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum DiagnosticCode {
    LayoutAdaptationInserted,
    PluginBypassedForLayout,
    PluginOfflinePlaceholder,
    PluginSkippedMissing,
    SlotShiftedAroundLock,
    SlotSpilledToPostFader,
    SlotDroppedOverflow,
    SidechainStrippedUnsupported,
    UnknownParameterDropped,
    LatencyBudgetExceededWarning,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct RemapDiagnostic {
    pub code: DiagnosticCode,
    pub stable_key: Option<String>,
    pub message: String,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ChannelStripRemapPlan {
    pub preset_id: String,
    pub channel_id: String,
    pub effective_mode: PresetLoadMode,
    pub layout_compatibility: LayoutCompatibility,
    pub operations: Vec<RemapOperation>,
    pub automation_outcomes: Vec<AutomationRemapOutcome>,
    pub final_slots: Vec<TargetSlotState>,
    pub input_gain_centi_db: i32,
    pub fader_centi_db: i32,
    pub pan_milli: i32,
    pub phase_inverted: bool,
    pub total_latency_samples: u32,
    pub latency_delta_samples: i64,
    pub diagnostics: Vec<RemapDiagnostic>,
    pub is_dry_run: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum PresetRemapError {
    InvalidPluginDescriptor {
        reason: String,
    },
    UnsupportedSchemaVersion {
        found: u32,
        expected: u32,
    },
    InvalidPreset {
        reason: String,
    },
    InvalidTargetChannel {
        reason: String,
    },
    EmptySelectiveZones,
    DuplicateSlotAddress {
        zone: SlotZone,
        index: usize,
    },
    DuplicateStableKey {
        stable_key: String,
    },
    SlotOutOfCapacity {
        zone: SlotZone,
        index: usize,
        capacity: usize,
    },
    ChannelLayoutMismatch {
        preset_layout: ChannelLayout,
        target_layout: ChannelLayout,
        stable_key: String,
    },
    MissingPlugin {
        plugin_id: String,
        stable_key: String,
    },
    LockedSlotConflict {
        zone: SlotZone,
        index: usize,
        stable_key: String,
    },
    ZoneCapacityOverflow {
        zone: SlotZone,
        capacity: usize,
        stable_key: String,
    },
    SidechainUnsupported {
        channel_id: String,
        stable_key: String,
    },
    LatencyBudgetExceeded {
        total_samples: u32,
        budget_samples: u32,
    },
    DryRunPlanCannotApply,
    PlanChannelMismatch {
        plan_channel: String,
        target_channel: String,
    },
    InvariantViolation {
        reason: String,
    },
}

impl fmt::Display for PresetRemapError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPluginDescriptor { reason } => {
                write!(f, "插件描述无效：{}", reason)
            }
            Self::UnsupportedSchemaVersion { found, expected } => {
                write!(
                    f,
                    "不支持的预设结构版本：实际版本 {}，期望版本 {}",
                    found, expected
                )
            }
            Self::InvalidPreset { reason } => {
                write!(f, "通道条预设校验失败：{}", reason)
            }
            Self::InvalidTargetChannel { reason } => {
                write!(f, "目标混音器通道规格无效：{}", reason)
            }
            Self::EmptySelectiveZones => {
                write!(f, "分区选择性加载模式至少需要指定一个目标槽位域")
            }
            Self::DuplicateSlotAddress { zone, index } => {
                write!(
                    f,
                    "存在重复槽位地址：{} 第 {} 槽",
                    zone.display_name(),
                    index
                )
            }
            Self::DuplicateStableKey { stable_key } => {
                write!(f, "存在重复的稳定槽位键：{}", stable_key)
            }
            Self::SlotOutOfCapacity {
                zone,
                index,
                capacity,
            } => {
                write!(
                    f,
                    "槽位索引越界：{} 第 {} 槽超出容量上限 {}",
                    zone.display_name(),
                    index,
                    capacity
                )
            }
            Self::ChannelLayoutMismatch {
                preset_layout,
                target_layout,
                stable_key,
            } => {
                write!(
                    f,
                    "槽位 {} 声道布局不兼容：预设为 {}，目标通道为 {}",
                    stable_key,
                    preset_layout.display_name(),
                    target_layout.display_name()
                )
            }
            Self::MissingPlugin {
                plugin_id,
                stable_key,
            } => {
                write!(
                    f,
                    "槽位 {} 引用的插件未在宿主机注册：{}",
                    stable_key, plugin_id
                )
            }
            Self::LockedSlotConflict {
                zone,
                index,
                stable_key,
            } => {
                write!(
                    f,
                    "预设槽位 {} 与目标通道已锁定槽位冲突：{} 第 {} 槽",
                    stable_key,
                    zone.display_name(),
                    index
                )
            }
            Self::ZoneCapacityOverflow {
                zone,
                capacity,
                stable_key,
            } => {
                write!(
                    f,
                    "预设槽位 {} 导致 {} 槽位容量溢出（上限 {}）",
                    stable_key,
                    zone.display_name(),
                    capacity
                )
            }
            Self::SidechainUnsupported {
                channel_id,
                stable_key,
            } => {
                write!(
                    f,
                    "目标通道 {} 不支持侧链路由，无法加载槽位 {}",
                    channel_id, stable_key
                )
            }
            Self::LatencyBudgetExceeded {
                total_samples,
                budget_samples,
            } => {
                write!(
                    f,
                    "重映射后通道总延迟 {} 采样超出延迟预算上限 {} 采样",
                    total_samples, budget_samples
                )
            }
            Self::DryRunPlanCannotApply => {
                write!(f, "只读预演模式生成的重映射计划不可直接应用到目标通道")
            }
            Self::PlanChannelMismatch {
                plan_channel,
                target_channel,
            } => {
                write!(
                    f,
                    "重映射计划目标通道 {} 与当前通道 {} 不一致",
                    plan_channel, target_channel
                )
            }
            Self::InvariantViolation { reason } => {
                write!(f, "重映射计划后置不变量校验失败：{}", reason)
            }
        }
    }
}

impl std::error::Error for PresetRemapError {}

pub struct ChannelStripRemapPlanner;

impl ChannelStripRemapPlanner {
    pub fn validate_preset(preset: &ChannelStripPreset) -> Result<(), PresetRemapError> {
        if preset.preset_id.trim().is_empty() {
            return Err(PresetRemapError::InvalidPreset {
                reason: String::from("预设标识不能为空"),
            });
        }
        if preset.name.trim().is_empty() {
            return Err(PresetRemapError::InvalidPreset {
                reason: String::from("预设名称不能为空"),
            });
        }
        if preset.schema_version != SUPPORTED_SCHEMA_VERSION {
            return Err(PresetRemapError::UnsupportedSchemaVersion {
                found: preset.schema_version,
                expected: SUPPORTED_SCHEMA_VERSION,
            });
        }
        if preset.input_gain_centi_db < MIN_GAIN_CENTI_DB
            || preset.input_gain_centi_db > MAX_GAIN_CENTI_DB
        {
            return Err(PresetRemapError::InvalidPreset {
                reason: format!("输入增益 {} 超出允许范围", preset.input_gain_centi_db),
            });
        }
        if preset.fader_centi_db < MIN_GAIN_CENTI_DB || preset.fader_centi_db > MAX_GAIN_CENTI_DB {
            return Err(PresetRemapError::InvalidPreset {
                reason: format!("推子增益 {} 超出允许范围", preset.fader_centi_db),
            });
        }
        if preset.pan_milli < MIN_PAN_MILLI || preset.pan_milli > MAX_PAN_MILLI {
            return Err(PresetRemapError::InvalidPreset {
                reason: format!("声像值 {} 超出允许范围", preset.pan_milli),
            });
        }

        let mut seen_keys = BTreeSet::new();
        let mut seen_addrs = BTreeSet::new();
        for slot in &preset.slots {
            if slot.stable_key.trim().is_empty() {
                return Err(PresetRemapError::InvalidPreset {
                    reason: String::from("预设槽位的稳定键不能为空"),
                });
            }
            if slot.plugin_id.trim().is_empty() {
                return Err(PresetRemapError::InvalidPreset {
                    reason: format!("预设槽位 {} 的插件标识不能为空", slot.stable_key),
                });
            }
            if slot.wet_mix_percent > 100 {
                return Err(PresetRemapError::InvalidPreset {
                    reason: format!(
                        "预设槽位 {} 的干湿比 {} 超出 0 至 100 范围",
                        slot.stable_key, slot.wet_mix_percent
                    ),
                });
            }
            if !seen_keys.insert(slot.stable_key.clone()) {
                return Err(PresetRemapError::DuplicateStableKey {
                    stable_key: slot.stable_key.clone(),
                });
            }
            let addr = SlotAddress::new(slot.zone, slot.source_index);
            if !seen_addrs.insert(addr) {
                return Err(PresetRemapError::DuplicateSlotAddress {
                    zone: slot.zone,
                    index: slot.source_index,
                });
            }
        }
        Ok(())
    }

    pub fn validate_target(target: &TargetChannelSpec) -> Result<(), PresetRemapError> {
        if target.channel_id.trim().is_empty() {
            return Err(PresetRemapError::InvalidTargetChannel {
                reason: String::from("目标通道标识不能为空"),
            });
        }
        if target.input_gain_centi_db < MIN_GAIN_CENTI_DB
            || target.input_gain_centi_db > MAX_GAIN_CENTI_DB
        {
            return Err(PresetRemapError::InvalidTargetChannel {
                reason: format!(
                    "目标通道输入增益 {} 超出允许范围",
                    target.input_gain_centi_db
                ),
            });
        }
        if target.fader_centi_db < MIN_GAIN_CENTI_DB || target.fader_centi_db > MAX_GAIN_CENTI_DB {
            return Err(PresetRemapError::InvalidTargetChannel {
                reason: format!("目标通道推子增益 {} 超出允许范围", target.fader_centi_db),
            });
        }
        if target.pan_milli < MIN_PAN_MILLI || target.pan_milli > MAX_PAN_MILLI {
            return Err(PresetRemapError::InvalidTargetChannel {
                reason: format!("目标通道声像值 {} 超出允许范围", target.pan_milli),
            });
        }

        let mut seen_addrs = BTreeSet::new();
        let mut seen_keys = BTreeSet::new();
        for slot in &target.existing_slots {
            if slot.stable_key.trim().is_empty() {
                return Err(PresetRemapError::InvalidTargetChannel {
                    reason: String::from("目标通道既有槽位稳定键不能为空"),
                });
            }
            let cap = target.capacity_for(slot.address.zone);
            if slot.address.index >= cap {
                return Err(PresetRemapError::SlotOutOfCapacity {
                    zone: slot.address.zone,
                    index: slot.address.index,
                    capacity: cap,
                });
            }
            if !seen_addrs.insert(slot.address) {
                return Err(PresetRemapError::DuplicateSlotAddress {
                    zone: slot.address.zone,
                    index: slot.address.index,
                });
            }
            if !seen_keys.insert(slot.stable_key.clone()) {
                return Err(PresetRemapError::DuplicateStableKey {
                    stable_key: slot.stable_key.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn build_rollback_snapshot(target: &TargetChannelSpec) -> TargetChannelSnapshot {
        TargetChannelSnapshot {
            channel_id: target.channel_id.clone(),
            captured_slot_count: target.existing_slots.len(),
            captured_latency_samples: target.current_latency_samples(),
            state: target.clone(),
        }
    }

    pub fn plan_remap(
        preset: &ChannelStripPreset,
        target: &TargetChannelSpec,
        registry: &PluginRegistry,
        policy: &SlotRemapPolicy,
        mode: &PresetLoadMode,
    ) -> Result<ChannelStripRemapPlan, PresetRemapError> {
        Self::validate_preset(preset)?;
        Self::validate_target(target)?;

        if let PresetLoadMode::SelectiveZones(zones) = mode
            && zones.is_empty()
        {
            return Err(PresetRemapError::EmptySelectiveZones);
        }

        let layout_compatibility = preset.authored_layout.compatibility_with(target.layout);
        let mut occupied: BTreeMap<SlotAddress, TargetSlotState> = BTreeMap::new();
        let mut operations: Vec<RemapOperation> = Vec::new();
        let mut diagnostics: Vec<RemapDiagnostic> = Vec::new();
        let mut locked_addresses: BTreeSet<SlotAddress> = BTreeSet::new();

        for existing in &target.existing_slots {
            let keep_existing = match mode {
                PresetLoadMode::ReplaceAll | PresetLoadMode::DryRunPreview => existing.locked,
                PresetLoadMode::MergeAppend => true,
                PresetLoadMode::SelectiveZones(zones) => {
                    !zones.contains(&existing.address.zone) || existing.locked
                }
            };
            if existing.locked {
                locked_addresses.insert(existing.address);
            }
            if keep_existing {
                occupied.insert(existing.address, existing.clone());
                operations.push(RemapOperation {
                    stable_key: existing.stable_key.clone(),
                    plugin_id: existing.plugin_id.clone(),
                    source_address: Some(existing.address),
                    target_address: Some(existing.address),
                    action: RemapAction::PreservedExisting,
                    adaptation: existing.adaptation_matrix,
                    detail: String::from("保留目标通道既有槽位"),
                });
            }
        }

        let mut sorted_preset_slots = preset.slots.clone();
        sorted_preset_slots.sort_by_key(|entry| (entry.zone, entry.source_index));

        for entry in &sorted_preset_slots {
            if !mode.includes_zone(entry.zone) {
                continue;
            }

            let source_addr = SlotAddress::new(entry.zone, entry.source_index);

            if (entry.zone == SlotZone::SidechainInput || entry.sidechain_source_bus.is_some())
                && !target.allow_sidechain
            {
                if entry.zone == SlotZone::SidechainInput {
                    return Err(PresetRemapError::SidechainUnsupported {
                        channel_id: target.channel_id.clone(),
                        stable_key: entry.stable_key.clone(),
                    });
                }
                diagnostics.push(RemapDiagnostic {
                    code: DiagnosticCode::SidechainStrippedUnsupported,
                    stable_key: Some(entry.stable_key.clone()),
                    message: format!(
                        "目标通道 {} 不支持侧链，已剥离槽位 {} 的侧链输入连接",
                        target.channel_id, entry.stable_key
                    ),
                });
            }

            let (resolved_desc, is_offline) = match registry.get(&entry.plugin_id) {
                Some(desc) => (Some(desc), false),
                None => match policy.missing_plugin {
                    MissingPluginPolicy::StrictReject => {
                        return Err(PresetRemapError::MissingPlugin {
                            plugin_id: entry.plugin_id.clone(),
                            stable_key: entry.stable_key.clone(),
                        });
                    }
                    MissingPluginPolicy::SkipMissing => {
                        diagnostics.push(RemapDiagnostic {
                            code: DiagnosticCode::PluginSkippedMissing,
                            stable_key: Some(entry.stable_key.clone()),
                            message: format!(
                                "跳过未安装插件 {}（槽位 {}）",
                                entry.plugin_id, entry.stable_key
                            ),
                        });
                        operations.push(RemapOperation {
                            stable_key: entry.stable_key.clone(),
                            plugin_id: entry.plugin_id.clone(),
                            source_address: Some(source_addr),
                            target_address: None,
                            action: RemapAction::SkippedMissing,
                            adaptation: None,
                            detail: String::from("宿主机缺失该插件，按策略跳过"),
                        });
                        continue;
                    }
                    MissingPluginPolicy::InsertOfflinePlaceholder => {
                        diagnostics.push(RemapDiagnostic {
                            code: DiagnosticCode::PluginOfflinePlaceholder,
                            stable_key: Some(entry.stable_key.clone()),
                            message: format!(
                                "插件 {} 未安装，已为槽位 {} 插入离线占位节点",
                                entry.plugin_id, entry.stable_key
                            ),
                        });
                        (None, true)
                    }
                },
            };

            let slot_compat = entry.required_layout.compatibility_with(target.layout);
            let plugin_supports_target = resolved_desc
                .map(|d| d.supports_layout(target.layout))
                .unwrap_or(true);
            let needs_layout_handling =
                slot_compat.requires_adaptation() || !plugin_supports_target;

            let mut forced_bypass = entry.bypassed;
            let mut adaptation_matrix: Option<LayoutCompatibility> = None;

            if !is_offline && needs_layout_handling {
                match policy.channel_mismatch {
                    ChannelMismatchPolicy::StrictReject => {
                        return Err(PresetRemapError::ChannelLayoutMismatch {
                            preset_layout: entry.required_layout,
                            target_layout: target.layout,
                            stable_key: entry.stable_key.clone(),
                        });
                    }
                    ChannelMismatchPolicy::BypassIncompatible => {
                        forced_bypass = true;
                        diagnostics.push(RemapDiagnostic {
                            code: DiagnosticCode::PluginBypassedForLayout,
                            stable_key: Some(entry.stable_key.clone()),
                            message: format!(
                                "槽位 {} 声道布局与目标通道 {} 不匹配，已自动置为旁通",
                                entry.stable_key,
                                target.layout.display_name()
                            ),
                        });
                    }
                    ChannelMismatchPolicy::AutoAdaptMatrix => {
                        if slot_compat == LayoutCompatibility::Incompatible {
                            return Err(PresetRemapError::ChannelLayoutMismatch {
                                preset_layout: entry.required_layout,
                                target_layout: target.layout,
                                stable_key: entry.stable_key.clone(),
                            });
                        }
                        let effective_compat = if slot_compat.requires_adaptation() {
                            slot_compat
                        } else {
                            LayoutCompatibility::MatrixTransformRequired
                        };
                        adaptation_matrix = Some(effective_compat);
                        diagnostics.push(RemapDiagnostic {
                            code: DiagnosticCode::LayoutAdaptationInserted,
                            stable_key: Some(entry.stable_key.clone()),
                            message: format!(
                                "已为槽位 {} 插入声道拓扑适配矩阵（从 {} 适配至 {}）",
                                entry.stable_key,
                                entry.required_layout.display_name(),
                                target.layout.display_name()
                            ),
                        });
                    }
                }
            }

            let mut filtered_params = BTreeMap::new();
            if let Some(desc) = resolved_desc {
                for (param_key, param_val) in &entry.parameters {
                    if desc.parameter_ids.contains(param_key) {
                        filtered_params.insert(param_key.clone(), *param_val);
                    } else {
                        diagnostics.push(RemapDiagnostic {
                            code: DiagnosticCode::UnknownParameterDropped,
                            stable_key: Some(entry.stable_key.clone()),
                            message: format!(
                                "插件 {} 不包含参数 {}，已丢弃该参数项",
                                desc.plugin_id, param_key
                            ),
                        });
                    }
                }
            } else {
                filtered_params = entry.parameters.clone();
            }

            let placement =
                Self::allocate_slot(entry, target, policy, mode, &occupied, &locked_addresses)?;

            let (chosen_addr, base_action) = match placement {
                PlacementDecision::Assigned { address, action } => (address, action),
                PlacementDecision::Dropped { action, diag } => {
                    diagnostics.push(diag);
                    operations.push(RemapOperation {
                        stable_key: entry.stable_key.clone(),
                        plugin_id: entry.plugin_id.clone(),
                        source_address: Some(source_addr),
                        target_address: None,
                        action,
                        adaptation: adaptation_matrix,
                        detail: match action {
                            RemapAction::SkippedLocked => {
                                String::from("目标槽位已锁定，按策略跳过该预设槽位")
                            }
                            _ => String::from("目标槽位域容量不足，按策略截断丢弃"),
                        },
                    });
                    continue;
                }
            };

            if base_action == RemapAction::Shifted {
                diagnostics.push(RemapDiagnostic {
                    code: DiagnosticCode::SlotShiftedAroundLock,
                    stable_key: Some(entry.stable_key.clone()),
                    message: format!(
                        "槽位 {} 已从 {} 第 {} 槽顺移至第 {} 槽",
                        entry.stable_key,
                        chosen_addr.zone.display_name(),
                        entry.source_index,
                        chosen_addr.index
                    ),
                });
            } else if base_action == RemapAction::Spilled {
                diagnostics.push(RemapDiagnostic {
                    code: DiagnosticCode::SlotSpilledToPostFader,
                    stable_key: Some(entry.stable_key.clone()),
                    message: format!(
                        "槽位 {} 因推子前插入槽已满，已溢出重映射至推子后第 {} 槽",
                        entry.stable_key, chosen_addr.index
                    ),
                });
            }

            let final_action = if is_offline {
                RemapAction::OfflinePlaceholder
            } else if forced_bypass && !entry.bypassed {
                RemapAction::BypassedIncompatible
            } else if adaptation_matrix.is_some() && base_action == RemapAction::Placed {
                RemapAction::AdaptedWithMatrix
            } else {
                base_action
            };

            let latency_samples = if is_offline {
                0
            } else {
                resolved_desc.map(|d| d.latency_samples).unwrap_or(0)
            };

            let new_state = TargetSlotState {
                address: chosen_addr,
                stable_key: entry.stable_key.clone(),
                plugin_id: entry.plugin_id.clone(),
                locked: false,
                bypassed: forced_bypass,
                offline_placeholder: is_offline,
                adaptation_matrix,
                latency_samples,
                parameters: filtered_params,
            };

            occupied.insert(chosen_addr, new_state);
            operations.push(RemapOperation {
                stable_key: entry.stable_key.clone(),
                plugin_id: entry.plugin_id.clone(),
                source_address: Some(source_addr),
                target_address: Some(chosen_addr),
                action: final_action,
                adaptation: adaptation_matrix,
                detail: Self::describe_action(final_action, chosen_addr),
            });
        }

        let final_slots: Vec<TargetSlotState> = occupied.values().cloned().collect();
        let mut total_latency_samples: u32 = 0;
        for slot in &final_slots {
            if !slot.bypassed && !slot.offline_placeholder {
                total_latency_samples = total_latency_samples.saturating_add(slot.latency_samples);
            }
        }

        if total_latency_samples > target.max_latency_budget_samples {
            if policy.enforce_latency_budget {
                return Err(PresetRemapError::LatencyBudgetExceeded {
                    total_samples: total_latency_samples,
                    budget_samples: target.max_latency_budget_samples,
                });
            }
            diagnostics.push(RemapDiagnostic {
                code: DiagnosticCode::LatencyBudgetExceededWarning,
                stable_key: None,
                message: format!(
                    "重映射后总延迟 {} 采样超出建议预算 {} 采样（当前策略仅告警不阻断）",
                    total_latency_samples, target.max_latency_budget_samples
                ),
            });
        }

        let prev_latency = i64::from(target.current_latency_samples());
        let latency_delta_samples = i64::from(total_latency_samples) - prev_latency;

        let automation_outcomes = Self::remap_automation(target, &final_slots, policy, mode);

        let apply_strip_controls = match mode {
            PresetLoadMode::ReplaceAll | PresetLoadMode::DryRunPreview => true,
            PresetLoadMode::MergeAppend => false,
            PresetLoadMode::SelectiveZones(zones) => {
                !policy.preserve_fader_and_pan_on_selective || zones.contains(&SlotZone::FaderStage)
            }
        };

        let apply_input_gain = match mode {
            PresetLoadMode::ReplaceAll | PresetLoadMode::DryRunPreview => true,
            PresetLoadMode::MergeAppend => false,
            PresetLoadMode::SelectiveZones(zones) => zones.contains(&SlotZone::InputStage),
        };

        let (input_gain_centi_db, phase_inverted) = if apply_input_gain {
            (preset.input_gain_centi_db, preset.phase_inverted)
        } else {
            (target.input_gain_centi_db, target.phase_inverted)
        };

        let (fader_centi_db, pan_milli) = if apply_strip_controls {
            (preset.fader_centi_db, preset.pan_milli)
        } else {
            (target.fader_centi_db, target.pan_milli)
        };

        let plan = ChannelStripRemapPlan {
            preset_id: preset.preset_id.clone(),
            channel_id: target.channel_id.clone(),
            effective_mode: mode.clone(),
            layout_compatibility,
            operations,
            automation_outcomes,
            final_slots,
            input_gain_centi_db,
            fader_centi_db,
            pan_milli,
            phase_inverted,
            total_latency_samples,
            latency_delta_samples,
            diagnostics,
            is_dry_run: mode.is_dry_run(),
        };

        Self::verify_plan_invariants(&plan, target, policy)?;
        Ok(plan)
    }

    pub fn verify_plan_invariants(
        plan: &ChannelStripRemapPlan,
        target: &TargetChannelSpec,
        policy: &SlotRemapPolicy,
    ) -> Result<(), PresetRemapError> {
        if plan.channel_id != target.channel_id {
            return Err(PresetRemapError::PlanChannelMismatch {
                plan_channel: plan.channel_id.clone(),
                target_channel: target.channel_id.clone(),
            });
        }

        let mut seen_addrs = BTreeSet::new();
        let mut final_by_addr = BTreeMap::new();
        for slot in &plan.final_slots {
            let cap = target.capacity_for(slot.address.zone);
            if slot.address.index >= cap {
                return Err(PresetRemapError::InvariantViolation {
                    reason: format!(
                        "输出槽位 {} 第 {} 槽超出目标容量 {}",
                        slot.address.zone.display_name(),
                        slot.address.index,
                        cap
                    ),
                });
            }
            if !seen_addrs.insert(slot.address) {
                return Err(PresetRemapError::InvariantViolation {
                    reason: format!(
                        "输出槽位表存在重复地址：{} 第 {} 槽",
                        slot.address.zone.display_name(),
                        slot.address.index
                    ),
                });
            }
            final_by_addr.insert(slot.address, slot);
        }

        for existing in &target.existing_slots {
            if existing.locked {
                match final_by_addr.get(&existing.address) {
                    Some(slot) if slot.stable_key == existing.stable_key && slot.locked => {}
                    _ => {
                        return Err(PresetRemapError::InvariantViolation {
                            reason: format!(
                                "目标通道锁定槽位 {} 未被完整保留",
                                existing.stable_key
                            ),
                        });
                    }
                }
            }
        }

        if policy.enforce_latency_budget
            && plan.total_latency_samples > target.max_latency_budget_samples
        {
            return Err(PresetRemapError::InvariantViolation {
                reason: format!(
                    "输出总延迟 {} 采样超出预算 {} 采样",
                    plan.total_latency_samples, target.max_latency_budget_samples
                ),
            });
        }

        Ok(())
    }

    pub fn apply_plan(
        target: &TargetChannelSpec,
        plan: &ChannelStripRemapPlan,
        policy: &SlotRemapPolicy,
    ) -> Result<TargetChannelSpec, PresetRemapError> {
        if plan.is_dry_run {
            return Err(PresetRemapError::DryRunPlanCannotApply);
        }
        Self::verify_plan_invariants(plan, target, policy)?;

        let mut updated_bindings = Vec::new();
        for outcome in &plan.automation_outcomes {
            match outcome.status {
                AutomationRemapStatus::Rebound(addr) | AutomationRemapStatus::Unchanged(addr) => {
                    updated_bindings.push(AutomationBinding {
                        lane_id: outcome.lane_id.clone(),
                        target_stable_key: outcome.target_stable_key.clone(),
                        parameter_id: outcome.parameter_id.clone(),
                        source_address: addr,
                    });
                }
                AutomationRemapStatus::Suspended | AutomationRemapStatus::Cleared => {}
            }
        }

        let updated = TargetChannelSpec {
            channel_id: target.channel_id.clone(),
            layout: target.layout,
            zone_capacities: target.zone_capacities.clone(),
            allow_spill_pre_to_post: target.allow_spill_pre_to_post,
            allow_sidechain: target.allow_sidechain,
            max_latency_budget_samples: target.max_latency_budget_samples,
            input_gain_centi_db: plan.input_gain_centi_db,
            fader_centi_db: plan.fader_centi_db,
            pan_milli: plan.pan_milli,
            phase_inverted: plan.phase_inverted,
            existing_slots: plan.final_slots.clone(),
            automation_bindings: updated_bindings,
        };

        Self::validate_target(&updated)?;
        Ok(updated)
    }

    fn allocate_slot(
        entry: &PresetSlotEntry,
        target: &TargetChannelSpec,
        policy: &SlotRemapPolicy,
        mode: &PresetLoadMode,
        occupied: &BTreeMap<SlotAddress, TargetSlotState>,
        locked_addresses: &BTreeSet<SlotAddress>,
    ) -> Result<PlacementDecision, PresetRemapError> {
        let cap = target.capacity_for(entry.zone);
        let preferred = SlotAddress::new(entry.zone, entry.source_index);

        let start_index = match mode {
            PresetLoadMode::MergeAppend => 0,
            _ => entry.source_index,
        };

        if !matches!(mode, PresetLoadMode::MergeAppend)
            && entry.source_index < cap
            && !occupied.contains_key(&preferred)
        {
            return Ok(PlacementDecision::Assigned {
                address: preferred,
                action: RemapAction::Placed,
            });
        }

        if !matches!(mode, PresetLoadMode::MergeAppend)
            && entry.source_index < cap
            && locked_addresses.contains(&preferred)
        {
            match policy.locked_slot {
                LockedSlotPolicy::StrictReject => {
                    return Err(PresetRemapError::LockedSlotConflict {
                        zone: entry.zone,
                        index: entry.source_index,
                        stable_key: entry.stable_key.clone(),
                    });
                }
                LockedSlotPolicy::PreserveLockedDropPreset => {
                    return Ok(PlacementDecision::Dropped {
                        action: RemapAction::SkippedLocked,
                        diag: RemapDiagnostic {
                            code: DiagnosticCode::SlotShiftedAroundLock,
                            stable_key: Some(entry.stable_key.clone()),
                            message: format!(
                                "目标槽位 {} 第 {} 槽已锁定，已丢弃预设槽位 {}",
                                entry.zone.display_name(),
                                entry.source_index,
                                entry.stable_key
                            ),
                        },
                    });
                }
                LockedSlotPolicy::SkipLockedAndShift => {}
            }
        }

        let mut candidate_index = start_index;
        while candidate_index < cap {
            let candidate = SlotAddress::new(entry.zone, candidate_index);
            if !occupied.contains_key(&candidate) {
                let action = if candidate == preferred {
                    RemapAction::Placed
                } else {
                    RemapAction::Shifted
                };
                return Ok(PlacementDecision::Assigned {
                    address: candidate,
                    action,
                });
            }
            candidate_index += 1;
        }

        if entry.zone == SlotZone::PreFaderInsert
            && policy.overflow == SlotOverflowPolicy::SpillToPostFader
            && target.allow_spill_pre_to_post
        {
            let post_cap = target.capacity_for(SlotZone::PostFaderInsert);
            for post_idx in 0..post_cap {
                let post_addr = SlotAddress::new(SlotZone::PostFaderInsert, post_idx);
                if !occupied.contains_key(&post_addr) {
                    return Ok(PlacementDecision::Assigned {
                        address: post_addr,
                        action: RemapAction::Spilled,
                    });
                }
            }
        }

        match policy.overflow {
            SlotOverflowPolicy::StrictReject => Err(PresetRemapError::ZoneCapacityOverflow {
                zone: entry.zone,
                capacity: cap,
                stable_key: entry.stable_key.clone(),
            }),
            SlotOverflowPolicy::TruncateTail | SlotOverflowPolicy::SpillToPostFader => {
                Ok(PlacementDecision::Dropped {
                    action: RemapAction::DroppedOverflow,
                    diag: RemapDiagnostic {
                        code: DiagnosticCode::SlotDroppedOverflow,
                        stable_key: Some(entry.stable_key.clone()),
                        message: format!(
                            "目标通道 {} 容量上限为 {}，已截断丢弃溢出槽位 {}",
                            entry.zone.display_name(),
                            cap,
                            entry.stable_key
                        ),
                    },
                })
            }
        }
    }

    fn remap_automation(
        target: &TargetChannelSpec,
        final_slots: &[TargetSlotState],
        policy: &SlotRemapPolicy,
        mode: &PresetLoadMode,
    ) -> Vec<AutomationRemapOutcome> {
        let mut final_key_map: BTreeMap<&str, &TargetSlotState> = BTreeMap::new();
        for slot in final_slots {
            final_key_map.insert(slot.stable_key.as_str(), slot);
        }

        let mut outcomes = Vec::new();
        for binding in &target.automation_bindings {
            if !mode.includes_zone(binding.source_address.zone) {
                outcomes.push(AutomationRemapOutcome {
                    lane_id: binding.lane_id.clone(),
                    target_stable_key: binding.target_stable_key.clone(),
                    parameter_id: binding.parameter_id.clone(),
                    status: AutomationRemapStatus::Unchanged(binding.source_address),
                    reason: String::from("所属槽位域未在本次加载范围内，保持原自动化绑定"),
                });
                continue;
            }

            match policy.automation {
                AutomationPolicy::ClearAffectedLanes => {
                    outcomes.push(AutomationRemapOutcome {
                        lane_id: binding.lane_id.clone(),
                        target_stable_key: binding.target_stable_key.clone(),
                        parameter_id: binding.parameter_id.clone(),
                        status: AutomationRemapStatus::Cleared,
                        reason: String::from("按策略清除受影响槽位的自动化绑定"),
                    });
                }
                AutomationPolicy::RemapByStableSlotKey => {
                    if let Some(slot) = final_key_map.get(binding.target_stable_key.as_str()) {
                        let status = if slot.address == binding.source_address {
                            AutomationRemapStatus::Unchanged(slot.address)
                        } else {
                            AutomationRemapStatus::Rebound(slot.address)
                        };
                        let reason = if slot.address == binding.source_address {
                            String::from("槽位地址未变化，保持自动化绑定")
                        } else {
                            format!(
                                "已按稳定键重绑定至 {} 第 {} 槽",
                                slot.address.zone.display_name(),
                                slot.address.index
                            )
                        };
                        outcomes.push(AutomationRemapOutcome {
                            lane_id: binding.lane_id.clone(),
                            target_stable_key: binding.target_stable_key.clone(),
                            parameter_id: binding.parameter_id.clone(),
                            status,
                            reason,
                        });
                    } else {
                        outcomes.push(AutomationRemapOutcome {
                            lane_id: binding.lane_id.clone(),
                            target_stable_key: binding.target_stable_key.clone(),
                            parameter_id: binding.parameter_id.clone(),
                            status: AutomationRemapStatus::Suspended,
                            reason: String::from("重映射后未找到对应稳定槽位键，自动化通道已挂起"),
                        });
                    }
                }
                AutomationPolicy::KeepOrphanedSuspended => {
                    if let Some(slot) = final_key_map.get(binding.target_stable_key.as_str()) {
                        outcomes.push(AutomationRemapOutcome {
                            lane_id: binding.lane_id.clone(),
                            target_stable_key: binding.target_stable_key.clone(),
                            parameter_id: binding.parameter_id.clone(),
                            status: AutomationRemapStatus::Rebound(slot.address),
                            reason: String::from("稳定键匹配，已保留并更新自动化目标地址"),
                        });
                    } else {
                        outcomes.push(AutomationRemapOutcome {
                            lane_id: binding.lane_id.clone(),
                            target_stable_key: binding.target_stable_key.clone(),
                            parameter_id: binding.parameter_id.clone(),
                            status: AutomationRemapStatus::Suspended,
                            reason: String::from("原目标槽位已移除，保留挂起状态以便人工恢复"),
                        });
                    }
                }
            }
        }
        outcomes
    }

    fn describe_action(action: RemapAction, address: SlotAddress) -> String {
        match action {
            RemapAction::Placed => format!(
                "已精确装入 {} 第 {} 槽",
                address.zone.display_name(),
                address.index
            ),
            RemapAction::Shifted => format!(
                "已顺移装入 {} 第 {} 槽",
                address.zone.display_name(),
                address.index
            ),
            RemapAction::Spilled => format!(
                "已溢出重映射至 {} 第 {} 槽",
                address.zone.display_name(),
                address.index
            ),
            RemapAction::AdaptedWithMatrix => format!(
                "已插入拓扑适配矩阵并装入 {} 第 {} 槽",
                address.zone.display_name(),
                address.index
            ),
            RemapAction::OfflinePlaceholder => format!(
                "已作为离线占位节点装入 {} 第 {} 槽",
                address.zone.display_name(),
                address.index
            ),
            RemapAction::BypassedIncompatible => format!(
                "已自动旁通并装入 {} 第 {} 槽",
                address.zone.display_name(),
                address.index
            ),
            RemapAction::PreservedExisting => format!(
                "保留 {} 第 {} 槽既有节点",
                address.zone.display_name(),
                address.index
            ),
            RemapAction::SkippedLocked => String::from("因锁槽策略跳过"),
            RemapAction::DroppedOverflow => String::from("因容量溢出截断丢弃"),
            RemapAction::SkippedMissing => String::from("因缺失插件跳过"),
        }
    }
}

enum PlacementDecision {
    Assigned {
        address: SlotAddress,
        action: RemapAction,
    },
    Dropped {
        action: RemapAction,
        diag: RemapDiagnostic,
    },
}

#[cfg(test)]
mod tests;
