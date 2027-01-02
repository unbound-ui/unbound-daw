use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_OSC_BUNDLE_BYTES: usize = 64;
const MAX_OSC_BUNDLE_BYTES: usize = 65535;
const MAX_OSC_PATH_BYTES: usize = 128;
const MAX_FADER_COUNT: usize = 128;
const MAX_ENCODER_PAGE_SIZE: usize = 64;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceProtocol {
    EuCon,
    Osc,
    HybridBridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BankNavigationMode {
    SingleStrip,
    FixedBank,
    FollowSelected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpillKind {
    None,
    VcaSpill,
    FolderSpill,
    BusSendSpill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FocusLockMode {
    FollowActiveWindow,
    LockedToPlugin,
    FollowSelectedTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SyncDirection {
    Bidirectional,
    DawToSurface,
    SurfaceToDaw,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StripRole {
    Audio,
    Instrument,
    Bus,
    Vca,
    Folder,
    Master,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelStripSpec {
    pub strip_id: u64,
    pub display_order: usize,
    pub role: StripRole,
    pub label: String,
    pub parent_group_id: Option<u64>,
    pub vca_group_id: Option<u64>,
    pub send_target_ids: BTreeSet<u64>,
    pub plugin_ids: Vec<u64>,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginParamSpec {
    pub param_id: u64,
    pub label: String,
    pub normalized_value: f64,
    pub stepped: bool,
    pub min_step: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginSlotSpec {
    pub plugin_id: u64,
    pub track_id: u64,
    pub slot_index: usize,
    pub title: String,
    pub params: BTreeMap<u64, PluginParamSpec>,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceProfile {
    pub surface_id: u64,
    pub protocol: SurfaceProtocol,
    pub fader_count: usize,
    pub encoder_page_size: usize,
    pub navigation_mode: BankNavigationMode,
    pub sync_direction: SyncDirection,
    pub osc_namespace: String,
    pub max_osc_bundle_bytes: usize,
    pub max_value_delta: f64,
    pub allow_hidden_strips: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankSpillFocusState {
    pub bank_offset: usize,
    pub active_spill: SpillKind,
    pub spill_source_id: Option<u64>,
    pub selected_strip_id: Option<u64>,
    pub focused_plugin_id: Option<u64>,
    pub focus_lock: FocusLockMode,
    pub plugin_param_page: usize,
    pub epoch: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BankWindow {
    pub bank_offset: usize,
    pub total_visible: usize,
    pub page_index: usize,
    pub total_pages: usize,
    pub can_bank_prev: bool,
    pub can_bank_next: bool,
    pub active_spill: SpillKind,
    pub spill_source_id: Option<u64>,
    pub slot_assignments: BTreeMap<usize, u64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PluginParamBinding {
    pub encoder_slot: usize,
    pub param_id: u64,
    pub label: String,
    pub normalized_value: f64,
    pub stepped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FocusSyncPlan {
    pub plugin_id: u64,
    pub track_id: u64,
    pub title: String,
    pub bypassed: bool,
    pub page_index: usize,
    pub total_pages: usize,
    pub bindings: BTreeMap<usize, PluginParamBinding>,
    pub epoch: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceSyncMessage {
    BindFaderStrip {
        slot: usize,
        strip_id: u64,
        address: String,
    },
    BindPluginParam {
        slot: usize,
        plugin_id: u64,
        param_id: u64,
        normalized_value: f64,
        address: String,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SyncBundlePlan {
    pub protocol: SurfaceProtocol,
    pub estimated_bytes: usize,
    pub messages: Vec<SurfaceSyncMessage>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncSpecError {
    InvalidFaderCount(usize),
    InvalidEncoderPageSize(usize),
    InvalidOscNamespace(String),
    InvalidBundleBudget(usize),
    InvalidDeltaThreshold,
    DuplicateStripId(u64),
    DuplicatePluginId(u64),
    StripNotFound(u64),
    PluginNotFound(u64),
    SpillSourceMissing,
    SpillSourceRoleMismatch(u64),
    ParamValueOutOfRange(u64),
    DirectionRejected(SyncDirection),
    FocusLocked(u64),
    StaleEpoch { incoming: u64, current: u64 },
    OscPathTooLong(usize),
    BundleBudgetExceeded { actual: usize, limit: usize },
}

impl fmt::Display for SyncSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidFaderCount(count) => {
                write!(
                    f,
                    "推子通道数量无效：{count}，必须在 1 至 {MAX_FADER_COUNT} 之间"
                )
            }
            Self::InvalidEncoderPageSize(size) => {
                write!(
                    f,
                    "编码器分页参数数量无效：{size}，必须在 1 至 {MAX_ENCODER_PAGE_SIZE} 之间"
                )
            }
            Self::InvalidOscNamespace(ns) => {
                write!(
                    f,
                    "OSC 命名空间无效：{ns}，必须以斜杠开头且仅包含安全 ASCII 字符"
                )
            }
            Self::InvalidBundleBudget(bytes) => {
                write!(
                    f,
                    "OSC 打包字节预算无效：{bytes}，必须在 {MIN_OSC_BUNDLE_BYTES} 至 {MAX_OSC_BUNDLE_BYTES} 之间"
                )
            }
            Self::InvalidDeltaThreshold => {
                write!(f, "参数同步变化阈值无效，必须是 0.0 至 1.0 之间的有限数值")
            }
            Self::DuplicateStripId(id) => write!(f, "检测到重复的控台通道标识：{id}"),
            Self::DuplicatePluginId(id) => write!(f, "检测到重复的插件标识：{id}"),
            Self::StripNotFound(id) => write!(f, "未找到指定的控台通道：{id}"),
            Self::PluginNotFound(id) => write!(f, "未找到指定的焦点插件：{id}"),
            Self::SpillSourceMissing => write!(f, "当前展开模式缺少源通道标识"),
            Self::SpillSourceRoleMismatch(id) => {
                write!(f, "源通道 {id} 的角色与请求的展开类型不匹配")
            }
            Self::ParamValueOutOfRange(id) => {
                write!(
                    f,
                    "插件参数 {id} 的归一化数值超出 [0.0, 1.0] 范围或非有限数值"
                )
            }
            Self::DirectionRejected(direction) => {
                write!(f, "当前同步方向 {:?} 拒绝执行该方向的状态更新", direction)
            }
            Self::FocusLocked(id) => write!(f, "焦点插件已锁定在 {id}，拒绝自动切换"),
            Self::StaleEpoch { incoming, current } => {
                write!(f, "同步状态纪元已过期：传入 {incoming}，当前 {current}")
            }
            Self::OscPathTooLong(len) => {
                write!(f, "OSC 地址路径长度超出上限：{len} > {MAX_OSC_PATH_BYTES}")
            }
            Self::BundleBudgetExceeded { actual, limit } => {
                write!(f, "同步消息估算字节数超出预算：{actual} > {limit}")
            }
        }
    }
}

impl std::error::Error for SyncSpecError {}

fn is_safe_osc_segment(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

pub fn validate_namespace(namespace: &str) -> Result<(), SyncSpecError> {
    if !namespace.starts_with('/') || namespace.len() > MAX_OSC_PATH_BYTES {
        return Err(SyncSpecError::InvalidOscNamespace(namespace.to_owned()));
    }
    let body = &namespace[1..];
    if body.is_empty() {
        return Err(SyncSpecError::InvalidOscNamespace(namespace.to_owned()));
    }
    if !body.split('/').all(is_safe_osc_segment) {
        return Err(SyncSpecError::InvalidOscNamespace(namespace.to_owned()));
    }
    Ok(())
}

pub fn validate_profile(profile: &SurfaceProfile) -> Result<(), SyncSpecError> {
    if profile.fader_count == 0 || profile.fader_count > MAX_FADER_COUNT {
        return Err(SyncSpecError::InvalidFaderCount(profile.fader_count));
    }
    if profile.encoder_page_size == 0 || profile.encoder_page_size > MAX_ENCODER_PAGE_SIZE {
        return Err(SyncSpecError::InvalidEncoderPageSize(
            profile.encoder_page_size,
        ));
    }
    validate_namespace(&profile.osc_namespace)?;
    if profile.max_osc_bundle_bytes < MIN_OSC_BUNDLE_BYTES
        || profile.max_osc_bundle_bytes > MAX_OSC_BUNDLE_BYTES
    {
        return Err(SyncSpecError::InvalidBundleBudget(
            profile.max_osc_bundle_bytes,
        ));
    }
    if !profile.max_value_delta.is_finite()
        || profile.max_value_delta < 0.0
        || profile.max_value_delta > 1.0
    {
        return Err(SyncSpecError::InvalidDeltaThreshold);
    }
    Ok(())
}

pub fn validate_strips(
    strips: &[ChannelStripSpec],
) -> Result<BTreeMap<u64, &ChannelStripSpec>, SyncSpecError> {
    let mut index = BTreeMap::new();
    let mut seen_plugins = BTreeSet::new();
    for strip in strips {
        if index.insert(strip.strip_id, strip).is_some() {
            return Err(SyncSpecError::DuplicateStripId(strip.strip_id));
        }
        for plugin_id in &strip.plugin_ids {
            if !seen_plugins.insert(*plugin_id) {
                return Err(SyncSpecError::DuplicatePluginId(*plugin_id));
            }
        }
    }
    Ok(index)
}

pub fn resolve_visible_strips(
    strips: &[ChannelStripSpec],
    state: &BankSpillFocusState,
    allow_hidden_strips: bool,
) -> Result<Vec<u64>, SyncSpecError> {
    let index = validate_strips(strips)?;
    let mut ordered: Vec<&ChannelStripSpec> = strips.iter().collect();
    ordered.sort_by_key(|s| (s.display_order, s.strip_id));

    let source_id = match state.active_spill {
        SpillKind::None => None,
        SpillKind::VcaSpill | SpillKind::FolderSpill | SpillKind::BusSendSpill => {
            let id = state
                .spill_source_id
                .ok_or(SyncSpecError::SpillSourceMissing)?;
            let source = index.get(&id).ok_or(SyncSpecError::StripNotFound(id))?;
            let role_ok = match state.active_spill {
                SpillKind::VcaSpill => source.role == StripRole::Vca,
                SpillKind::FolderSpill => source.role == StripRole::Folder,
                SpillKind::BusSendSpill => source.role == StripRole::Bus,
                SpillKind::None => true,
            };
            if !role_ok {
                return Err(SyncSpecError::SpillSourceRoleMismatch(id));
            }
            Some(id)
        }
    };

    let mut result = Vec::new();
    for strip in ordered {
        if strip.hidden && !allow_hidden_strips {
            continue;
        }
        let included = match (state.active_spill, source_id) {
            (SpillKind::None, _) => true,
            (SpillKind::VcaSpill, Some(id)) => {
                strip.strip_id == id || strip.vca_group_id == Some(id)
            }
            (SpillKind::FolderSpill, Some(id)) => {
                strip.strip_id == id || strip.parent_group_id == Some(id)
            }
            (SpillKind::BusSendSpill, Some(id)) => {
                strip.strip_id == id || strip.send_target_ids.contains(&id)
            }
            _ => false,
        };
        if included {
            result.push(strip.strip_id);
        }
    }
    Ok(result)
}

fn clamp_bank_offset(total_visible: usize, fader_count: usize, requested: usize) -> usize {
    if total_visible <= fader_count {
        return 0;
    }
    let max_offset = total_visible - fader_count;
    requested.min(max_offset)
}

pub fn compute_bank_window(
    profile: &SurfaceProfile,
    strips: &[ChannelStripSpec],
    state: &BankSpillFocusState,
) -> Result<BankWindow, SyncSpecError> {
    validate_profile(profile)?;
    let visible = resolve_visible_strips(strips, state, profile.allow_hidden_strips)?;
    let total_visible = visible.len();
    let effective_offset = match profile.navigation_mode {
        BankNavigationMode::FollowSelected => {
            if let Some(selected_id) = state.selected_strip_id {
                if let Some(pos) = visible.iter().position(|id| *id == selected_id) {
                    if pos < state.bank_offset {
                        pos
                    } else if pos >= state.bank_offset.saturating_add(profile.fader_count) {
                        pos.saturating_add(1).saturating_sub(profile.fader_count)
                    } else {
                        state.bank_offset
                    }
                } else {
                    state.bank_offset
                }
            } else {
                state.bank_offset
            }
        }
        BankNavigationMode::SingleStrip | BankNavigationMode::FixedBank => state.bank_offset,
    };

    let bank_offset = clamp_bank_offset(total_visible, profile.fader_count, effective_offset);
    let mut slot_assignments = BTreeMap::new();
    for (slot, strip_id) in visible
        .iter()
        .skip(bank_offset)
        .take(profile.fader_count)
        .enumerate()
    {
        slot_assignments.insert(slot, *strip_id);
    }

    let total_pages = if total_visible == 0 {
        1
    } else {
        total_visible.div_ceil(profile.fader_count)
    };
    let page_index = bank_offset / profile.fader_count;
    let can_bank_prev = bank_offset > 0;
    let can_bank_next = bank_offset.saturating_add(profile.fader_count) < total_visible;

    Ok(BankWindow {
        bank_offset,
        total_visible,
        page_index,
        total_pages,
        can_bank_prev,
        can_bank_next,
        active_spill: state.active_spill,
        spill_source_id: state.spill_source_id,
        slot_assignments,
    })
}

pub fn step_bank(
    profile: &SurfaceProfile,
    strips: &[ChannelStripSpec],
    state: &BankSpillFocusState,
    delta_steps: isize,
) -> Result<BankSpillFocusState, SyncSpecError> {
    validate_profile(profile)?;
    let visible = resolve_visible_strips(strips, state, profile.allow_hidden_strips)?;
    let stride = match profile.navigation_mode {
        BankNavigationMode::SingleStrip => 1,
        BankNavigationMode::FixedBank | BankNavigationMode::FollowSelected => profile.fader_count,
    };
    let raw_delta = delta_steps.saturating_mul(stride as isize);
    let next_raw = if raw_delta >= 0 {
        state.bank_offset.saturating_add(raw_delta as usize)
    } else {
        state.bank_offset.saturating_sub(raw_delta.unsigned_abs())
    };
    let next_offset = clamp_bank_offset(visible.len(), profile.fader_count, next_raw);
    let mut next_state = state.clone();
    next_state.bank_offset = next_offset;
    next_state.epoch = state.epoch.saturating_add(1);
    Ok(next_state)
}

pub fn enter_spill(
    strips: &[ChannelStripSpec],
    state: &BankSpillFocusState,
    spill: SpillKind,
    source_strip_id: u64,
) -> Result<BankSpillFocusState, SyncSpecError> {
    let index = validate_strips(strips)?;
    if spill == SpillKind::None {
        return Ok(exit_spill(state));
    }
    let source = index
        .get(&source_strip_id)
        .ok_or(SyncSpecError::StripNotFound(source_strip_id))?;
    let role_ok = match spill {
        SpillKind::VcaSpill => source.role == StripRole::Vca,
        SpillKind::FolderSpill => source.role == StripRole::Folder,
        SpillKind::BusSendSpill => source.role == StripRole::Bus,
        SpillKind::None => true,
    };
    if !role_ok {
        return Err(SyncSpecError::SpillSourceRoleMismatch(source_strip_id));
    }
    let mut next_state = state.clone();
    next_state.active_spill = spill;
    next_state.spill_source_id = Some(source_strip_id);
    next_state.bank_offset = 0;
    next_state.epoch = state.epoch.saturating_add(1);
    Ok(next_state)
}

pub fn exit_spill(state: &BankSpillFocusState) -> BankSpillFocusState {
    let mut next_state = state.clone();
    next_state.active_spill = SpillKind::None;
    next_state.spill_source_id = None;
    next_state.bank_offset = 0;
    next_state.epoch = state.epoch.saturating_add(1);
    next_state
}

pub fn sync_focus_plugin(
    profile: &SurfaceProfile,
    plugins: &BTreeMap<u64, PluginSlotSpec>,
    state: &BankSpillFocusState,
    target_plugin_id: u64,
    incoming_epoch: u64,
) -> Result<FocusSyncPlan, SyncSpecError> {
    validate_profile(profile)?;
    if profile.sync_direction == SyncDirection::SurfaceToDaw {
        return Err(SyncSpecError::DirectionRejected(profile.sync_direction));
    }
    if incoming_epoch < state.epoch {
        return Err(SyncSpecError::StaleEpoch {
            incoming: incoming_epoch,
            current: state.epoch,
        });
    }
    if state.focus_lock == FocusLockMode::LockedToPlugin
        && let Some(locked_id) = state.focused_plugin_id
        && locked_id != target_plugin_id
    {
        return Err(SyncSpecError::FocusLocked(locked_id));
    }
    let plugin = plugins
        .get(&target_plugin_id)
        .ok_or(SyncSpecError::PluginNotFound(target_plugin_id))?;

    for param in plugin.params.values() {
        if !param.normalized_value.is_finite()
            || param.normalized_value < 0.0
            || param.normalized_value > 1.0
        {
            return Err(SyncSpecError::ParamValueOutOfRange(param.param_id));
        }
    }

    let total_params = plugin.params.len();
    let total_pages = if total_params == 0 {
        1
    } else {
        total_params.div_ceil(profile.encoder_page_size)
    };
    let page_index = state.plugin_param_page.min(total_pages.saturating_sub(1));
    let skip_count = page_index.saturating_mul(profile.encoder_page_size);

    let mut bindings = BTreeMap::new();
    for (slot, param) in plugin
        .params
        .values()
        .skip(skip_count)
        .take(profile.encoder_page_size)
        .enumerate()
    {
        bindings.insert(
            slot,
            PluginParamBinding {
                encoder_slot: slot,
                param_id: param.param_id,
                label: param.label.clone(),
                normalized_value: param.normalized_value,
                stepped: param.stepped,
            },
        );
    }

    Ok(FocusSyncPlan {
        plugin_id: plugin.plugin_id,
        track_id: plugin.track_id,
        title: plugin.title.clone(),
        bypassed: plugin.bypassed,
        page_index,
        total_pages,
        bindings,
        epoch: incoming_epoch,
    })
}

pub fn format_osc_address(
    namespace: &str,
    segment: &str,
    slot_index: usize,
) -> Result<String, SyncSpecError> {
    validate_namespace(namespace)?;
    if !is_safe_osc_segment(segment) {
        return Err(SyncSpecError::InvalidOscNamespace(segment.to_owned()));
    }
    let path = format!("{namespace}/{segment}/{slot_index}");
    if path.len() > MAX_OSC_PATH_BYTES {
        return Err(SyncSpecError::OscPathTooLong(path.len()));
    }
    Ok(path)
}

fn estimate_message_bytes(msg: &SurfaceSyncMessage) -> usize {
    match msg {
        SurfaceSyncMessage::BindFaderStrip { address, .. } => {
            address.len().saturating_add(16).next_multiple_of(4)
        }
        SurfaceSyncMessage::BindPluginParam { address, .. } => {
            address.len().saturating_add(24).next_multiple_of(4)
        }
    }
}

pub fn plan_sync_messages(
    profile: &SurfaceProfile,
    bank: &BankWindow,
    focus: Option<&FocusSyncPlan>,
) -> Result<SyncBundlePlan, SyncSpecError> {
    validate_profile(profile)?;
    if profile.sync_direction == SyncDirection::SurfaceToDaw {
        return Err(SyncSpecError::DirectionRejected(profile.sync_direction));
    }

    let mut messages = Vec::new();
    let mut estimated_bytes = 16usize;

    for (slot, strip_id) in &bank.slot_assignments {
        let address = format_osc_address(&profile.osc_namespace, "strip", *slot)?;
        let msg = SurfaceSyncMessage::BindFaderStrip {
            slot: *slot,
            strip_id: *strip_id,
            address,
        };
        estimated_bytes = estimated_bytes.saturating_add(estimate_message_bytes(&msg));
        messages.push(msg);
    }

    if let Some(plan) = focus {
        for (slot, binding) in &plan.bindings {
            let address = format_osc_address(&profile.osc_namespace, "focus_param", *slot)?;
            let msg = SurfaceSyncMessage::BindPluginParam {
                slot: *slot,
                plugin_id: plan.plugin_id,
                param_id: binding.param_id,
                normalized_value: binding.normalized_value,
                address,
            };
            estimated_bytes = estimated_bytes.saturating_add(estimate_message_bytes(&msg));
            messages.push(msg);
        }
    }

    if estimated_bytes > profile.max_osc_bundle_bytes {
        return Err(SyncSpecError::BundleBudgetExceeded {
            actual: estimated_bytes,
            limit: profile.max_osc_bundle_bytes,
        });
    }

    Ok(SyncBundlePlan {
        protocol: profile.protocol,
        estimated_bytes,
        messages,
    })
}

pub fn compute_param_delta_allowed(
    profile: &SurfaceProfile,
    old_value: f64,
    new_value: f64,
) -> Result<bool, SyncSpecError> {
    validate_profile(profile)?;
    if !old_value.is_finite()
        || !new_value.is_finite()
        || !(0.0..=1.0).contains(&old_value)
        || !(0.0..=1.0).contains(&new_value)
    {
        return Err(SyncSpecError::ParamValueOutOfRange(0));
    }
    Ok((new_value - old_value).abs() >= profile.max_value_delta)
}

fn hash_u64(hash: &mut u64, value: u64) {
    for byte in value.to_le_bytes() {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV_PRIME);
    }
}

pub fn derive_snapshot_digest(
    state: &BankSpillFocusState,
    bank: &BankWindow,
    focus: Option<&FocusSyncPlan>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash_u64(&mut hash, state.epoch);
    hash_u64(&mut hash, bank.bank_offset as u64);
    hash_u64(&mut hash, bank.active_spill as u64);
    hash_u64(&mut hash, bank.spill_source_id.unwrap_or(0));
    for (slot, strip_id) in &bank.slot_assignments {
        hash_u64(&mut hash, *slot as u64);
        hash_u64(&mut hash, *strip_id);
    }
    if let Some(plan) = focus {
        hash_u64(&mut hash, plan.plugin_id);
        hash_u64(&mut hash, plan.page_index as u64);
        for (slot, binding) in &plan.bindings {
            hash_u64(&mut hash, *slot as u64);
            hash_u64(&mut hash, binding.param_id);
            hash_u64(&mut hash, binding.normalized_value.to_bits());
        }
    }
    hash
}

#[cfg(test)]
mod tests;
