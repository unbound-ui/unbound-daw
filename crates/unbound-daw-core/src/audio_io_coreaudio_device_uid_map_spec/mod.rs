use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_UID_LEN: usize = 160;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportKind {
    BuiltIn,
    Usb,
    Thunderbolt,
    Virtual,
    Aggregate,
    Bluetooth,
    Hdmi,
    Network,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FallbackPolicy {
    ExactUidOnly,
    ModelUidThenDefault,
    SameTransportThenDefault,
    SystemDefaultFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatchTier {
    ExactUid,
    ModelUidMatch,
    TransportMatch,
    SystemDefault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreAudioUidError {
    EmptyUid,
    UidTooLong {
        len: usize,
        limit: usize,
    },
    InvalidUidChar {
        ch: char,
    },
    EmptyDisplayName,
    EmptyBindingId,
    DuplicateBindingId {
        binding_id: String,
    },
    DuplicateBindingUid {
        uid: String,
    },
    BindingNotFound {
        binding_id: String,
    },
    InvalidSampleRate {
        rate_hz: u32,
    },
    ChannelIndexOutOfRange {
        direction: ChannelDirection,
        physical_index: u16,
        available: u16,
    },
    DuplicateLogicalChannel {
        direction: ChannelDirection,
        logical_index: u16,
    },
    DuplicatePhysicalChannel {
        direction: ChannelDirection,
        physical_index: u16,
    },
    MissingChannelMap {
        direction: ChannelDirection,
        required: u16,
        actual: u16,
    },
    NoAvailableDevice {
        binding_id: String,
    },
    DeviceNotFound {
        uid: String,
    },
}

impl fmt::Display for CoreAudioUidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyUid => write!(f, "设备唯一标识符不能为空"),
            Self::UidTooLong { len, limit } => {
                write!(f, "设备唯一标识符长度 {len} 超出上限 {limit}")
            }
            Self::InvalidUidChar { ch } => {
                write!(f, "设备唯一标识符包含非法字符: {ch}")
            }
            Self::EmptyDisplayName => write!(f, "设备显示名称不能为空"),
            Self::EmptyBindingId => write!(f, "绑定记录标识不能为空"),
            Self::DuplicateBindingId { binding_id } => {
                write!(f, "绑定记录标识重复: {binding_id}")
            }
            Self::DuplicateBindingUid { uid } => {
                write!(f, "首选设备唯一标识符已被其他绑定占用: {uid}")
            }
            Self::BindingNotFound { binding_id } => {
                write!(f, "未找到指定的设备绑定记录: {binding_id}")
            }
            Self::InvalidSampleRate { rate_hz } => {
                write!(f, "标称采样率超出有效范围: {rate_hz} Hz")
            }
            Self::ChannelIndexOutOfRange {
                direction,
                physical_index,
                available,
            } => {
                let dir_name = direction_label(*direction);
                write!(
                    f,
                    "{dir_name}物理声道索引 {physical_index} 越界，当前设备可用数量为 {available}"
                )
            }
            Self::DuplicateLogicalChannel {
                direction,
                logical_index,
            } => {
                let dir_name = direction_label(*direction);
                write!(f, "{dir_name}逻辑声道索引重复: {logical_index}")
            }
            Self::DuplicatePhysicalChannel {
                direction,
                physical_index,
            } => {
                let dir_name = direction_label(*direction);
                write!(f, "{dir_name}物理声道索引重复绑定: {physical_index}")
            }
            Self::MissingChannelMap {
                direction,
                required,
                actual,
            } => {
                let dir_name = direction_label(*direction);
                write!(
                    f,
                    "{dir_name}声道映射数量不足，要求 {required} 项，实际仅 {actual} 项"
                )
            }
            Self::NoAvailableDevice { binding_id } => {
                write!(f, "绑定记录 {binding_id} 在当前回退策略下无可用在线设备")
            }
            Self::DeviceNotFound { uid } => {
                write!(f, "未找到指定唯一标识符对应的设备: {uid}")
            }
        }
    }
}

impl Error for CoreAudioUidError {}

fn direction_label(direction: ChannelDirection) -> &'static str {
    match direction {
        ChannelDirection::Input => "输入",
        ChannelDirection::Output => "输出",
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceDescriptor {
    pub uid: String,
    pub model_uid: String,
    pub display_name: String,
    pub transport: TransportKind,
    pub input_channels: u16,
    pub output_channels: u16,
    pub nominal_sample_rate_hz: u32,
    pub is_online: bool,
    pub is_system_default_input: bool,
    pub is_system_default_output: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelRemapEntry {
    pub logical_index: u16,
    pub physical_index: u16,
    pub label: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UidBindingRecord {
    pub binding_id: String,
    pub preferred_uid: String,
    pub preferred_model_uid: Option<String>,
    pub preferred_transport: TransportKind,
    pub expected_sample_rate_hz: u32,
    pub fallback_policy: FallbackPolicy,
    pub input_map: Vec<ChannelRemapEntry>,
    pub output_map: Vec<ChannelRemapEntry>,
    pub reconnect_backoff_ms: u32,
    pub max_reconnect_attempts: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedDeviceBinding {
    pub binding_id: String,
    pub matched_uid: String,
    pub match_tier: MatchTier,
    pub sample_rate_mismatch: bool,
    pub effective_input_map: Vec<ChannelRemapEntry>,
    pub effective_output_map: Vec<ChannelRemapEntry>,
    pub degraded_channel_count: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEvent {
    Added(DeviceDescriptor),
    Removed {
        uid: String,
    },
    SampleRateChanged {
        uid: String,
        new_rate_hz: u32,
    },
    DefaultChanged {
        direction: ChannelDirection,
        uid: String,
    },
}

#[derive(Debug, Clone, Default)]
pub struct DeviceUidRegistry {
    bindings: BTreeMap<String, UidBindingRecord>,
    devices: BTreeMap<String, DeviceDescriptor>,
    revision: u64,
}

impl DeviceUidRegistry {
    pub fn new() -> Self {
        Self {
            bindings: BTreeMap::new(),
            devices: BTreeMap::new(),
            revision: 0,
        }
    }

    pub fn validate_uid(uid: &str) -> Result<(), CoreAudioUidError> {
        let trimmed = uid.trim();
        if trimmed.is_empty() {
            return Err(CoreAudioUidError::EmptyUid);
        }
        let len = trimmed.chars().count();
        if len > MAX_UID_LEN {
            return Err(CoreAudioUidError::UidTooLong {
                len,
                limit: MAX_UID_LEN,
            });
        }
        for ch in trimmed.chars() {
            let allowed =
                ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.' | '/' | '@' | '#');
            if !allowed {
                return Err(CoreAudioUidError::InvalidUidChar { ch });
            }
        }
        Ok(())
    }

    pub fn validate_sample_rate(rate_hz: u32) -> Result<(), CoreAudioUidError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate_hz) {
            return Err(CoreAudioUidError::InvalidSampleRate { rate_hz });
        }
        Ok(())
    }

    pub fn validate_channel_map(
        direction: ChannelDirection,
        entries: &[ChannelRemapEntry],
        physical_count: u16,
        allow_partial: bool,
    ) -> Result<(), CoreAudioUidError> {
        let mut seen_logical = BTreeSet::new();
        let mut seen_physical = BTreeSet::new();
        for entry in entries {
            if !seen_logical.insert(entry.logical_index) {
                return Err(CoreAudioUidError::DuplicateLogicalChannel {
                    direction,
                    logical_index: entry.logical_index,
                });
            }
            if !seen_physical.insert(entry.physical_index) {
                return Err(CoreAudioUidError::DuplicatePhysicalChannel {
                    direction,
                    physical_index: entry.physical_index,
                });
            }
            if entry.physical_index >= physical_count {
                return Err(CoreAudioUidError::ChannelIndexOutOfRange {
                    direction,
                    physical_index: entry.physical_index,
                    available: physical_count,
                });
            }
        }
        if !allow_partial {
            let actual = entries.len() as u16;
            if actual < physical_count {
                return Err(CoreAudioUidError::MissingChannelMap {
                    direction,
                    required: physical_count,
                    actual,
                });
            }
        }
        Ok(())
    }

    pub fn remap_channel_indices(
        direction: ChannelDirection,
        entries: &[ChannelRemapEntry],
        physical_count: u16,
    ) -> Result<(Vec<ChannelRemapEntry>, u16), CoreAudioUidError> {
        let mut seen_logical = BTreeSet::new();
        for entry in entries {
            if !seen_logical.insert(entry.logical_index) {
                return Err(CoreAudioUidError::DuplicateLogicalChannel {
                    direction,
                    logical_index: entry.logical_index,
                });
            }
        }
        let mut effective = Vec::with_capacity(entries.len());
        let mut degraded: u16 = 0;
        let mut used_physical = BTreeSet::new();
        for entry in entries {
            if entry.physical_index < physical_count && used_physical.insert(entry.physical_index) {
                effective.push(entry.clone());
            } else {
                degraded = degraded.saturating_add(1);
            }
        }
        effective.sort_by_key(|item| item.logical_index);
        Ok((effective, degraded))
    }

    pub fn register_device(&mut self, device: DeviceDescriptor) -> Result<(), CoreAudioUidError> {
        Self::validate_uid(&device.uid)?;
        if device.display_name.trim().is_empty() {
            return Err(CoreAudioUidError::EmptyDisplayName);
        }
        Self::validate_sample_rate(device.nominal_sample_rate_hz)?;
        self.devices.insert(device.uid.clone(), device);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn register_binding(&mut self, binding: UidBindingRecord) -> Result<(), CoreAudioUidError> {
        if binding.binding_id.trim().is_empty() {
            return Err(CoreAudioUidError::EmptyBindingId);
        }
        if self.bindings.contains_key(&binding.binding_id) {
            return Err(CoreAudioUidError::DuplicateBindingId {
                binding_id: binding.binding_id,
            });
        }
        Self::validate_uid(&binding.preferred_uid)?;
        if let Some(ref model_uid) = binding.preferred_model_uid {
            Self::validate_uid(model_uid)?;
        }
        Self::validate_sample_rate(binding.expected_sample_rate_hz)?;
        if self
            .bindings
            .values()
            .any(|existing| existing.preferred_uid == binding.preferred_uid)
        {
            return Err(CoreAudioUidError::DuplicateBindingUid {
                uid: binding.preferred_uid,
            });
        }
        let mut in_logical = BTreeSet::new();
        let mut in_physical = BTreeSet::new();
        for entry in &binding.input_map {
            if !in_logical.insert(entry.logical_index) {
                return Err(CoreAudioUidError::DuplicateLogicalChannel {
                    direction: ChannelDirection::Input,
                    logical_index: entry.logical_index,
                });
            }
            if !in_physical.insert(entry.physical_index) {
                return Err(CoreAudioUidError::DuplicatePhysicalChannel {
                    direction: ChannelDirection::Input,
                    physical_index: entry.physical_index,
                });
            }
        }
        let mut out_logical = BTreeSet::new();
        let mut out_physical = BTreeSet::new();
        for entry in &binding.output_map {
            if !out_logical.insert(entry.logical_index) {
                return Err(CoreAudioUidError::DuplicateLogicalChannel {
                    direction: ChannelDirection::Output,
                    logical_index: entry.logical_index,
                });
            }
            if !out_physical.insert(entry.physical_index) {
                return Err(CoreAudioUidError::DuplicatePhysicalChannel {
                    direction: ChannelDirection::Output,
                    physical_index: entry.physical_index,
                });
            }
        }
        self.bindings.insert(binding.binding_id.clone(), binding);
        self.revision = self.revision.saturating_add(1);
        Ok(())
    }

    pub fn resolve_binding(
        &self,
        binding_id: &str,
    ) -> Result<ResolvedDeviceBinding, CoreAudioUidError> {
        let binding =
            self.bindings
                .get(binding_id)
                .ok_or_else(|| CoreAudioUidError::BindingNotFound {
                    binding_id: binding_id.to_string(),
                })?;
        let (device, tier) = self.find_candidate_device(binding)?;
        let (effective_input_map, degraded_in) = Self::remap_channel_indices(
            ChannelDirection::Input,
            &binding.input_map,
            device.input_channels,
        )?;
        let (effective_output_map, degraded_out) = Self::remap_channel_indices(
            ChannelDirection::Output,
            &binding.output_map,
            device.output_channels,
        )?;
        Ok(ResolvedDeviceBinding {
            binding_id: binding.binding_id.clone(),
            matched_uid: device.uid.clone(),
            match_tier: tier,
            sample_rate_mismatch: device.nominal_sample_rate_hz != binding.expected_sample_rate_hz,
            effective_input_map,
            effective_output_map,
            degraded_channel_count: degraded_in.saturating_add(degraded_out),
        })
    }

    pub fn apply_hotplug_event(
        &mut self,
        event: HotplugEvent,
    ) -> Result<Vec<String>, CoreAudioUidError> {
        let mut affected = Vec::new();
        match event {
            HotplugEvent::Added(device) => {
                let uid = device.uid.clone();
                let model = device.model_uid.clone();
                let transport = device.transport;
                self.register_device(device)?;
                for binding in self.bindings.values() {
                    let matches_uid = binding.preferred_uid == uid;
                    let matches_model = binding
                        .preferred_model_uid
                        .as_deref()
                        .is_some_and(|m| m == model);
                    let matches_transport = binding.fallback_policy
                        == FallbackPolicy::SameTransportThenDefault
                        && binding.preferred_transport == transport;
                    if matches_uid || matches_model || matches_transport {
                        affected.push(binding.binding_id.clone());
                    }
                }
            }
            HotplugEvent::Removed { uid } => {
                Self::validate_uid(&uid)?;
                let device = self
                    .devices
                    .get_mut(&uid)
                    .ok_or_else(|| CoreAudioUidError::DeviceNotFound { uid: uid.clone() })?;
                device.is_online = false;
                for binding in self.bindings.values() {
                    if binding.preferred_uid == uid {
                        affected.push(binding.binding_id.clone());
                    }
                }
                self.revision = self.revision.saturating_add(1);
            }
            HotplugEvent::SampleRateChanged { uid, new_rate_hz } => {
                Self::validate_uid(&uid)?;
                Self::validate_sample_rate(new_rate_hz)?;
                let device = self
                    .devices
                    .get_mut(&uid)
                    .ok_or_else(|| CoreAudioUidError::DeviceNotFound { uid: uid.clone() })?;
                device.nominal_sample_rate_hz = new_rate_hz;
                for binding in self.bindings.values() {
                    if binding.preferred_uid == uid {
                        affected.push(binding.binding_id.clone());
                    }
                }
                self.revision = self.revision.saturating_add(1);
            }
            HotplugEvent::DefaultChanged { direction, uid } => {
                Self::validate_uid(&uid)?;
                if !self.devices.contains_key(&uid) {
                    return Err(CoreAudioUidError::DeviceNotFound { uid });
                }
                for (key, device) in &mut self.devices {
                    let is_target = key == &uid;
                    match direction {
                        ChannelDirection::Input => device.is_system_default_input = is_target,
                        ChannelDirection::Output => device.is_system_default_output = is_target,
                    }
                }
                for binding in self.bindings.values() {
                    if binding.fallback_policy != FallbackPolicy::ExactUidOnly {
                        affected.push(binding.binding_id.clone());
                    }
                }
                self.revision = self.revision.saturating_add(1);
            }
        }
        affected.sort();
        affected.dedup();
        Ok(affected)
    }

    pub fn active_binding_count(&self) -> usize {
        self.bindings.len()
    }

    pub fn online_device_count(&self) -> usize {
        self.devices.values().filter(|d| d.is_online).count()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn export_uid_index(&self) -> BTreeSet<String> {
        self.devices.keys().cloned().collect()
    }

    fn find_candidate_device<'a>(
        &'a self,
        binding: &UidBindingRecord,
    ) -> Result<(&'a DeviceDescriptor, MatchTier), CoreAudioUidError> {
        if let Some(device) = self.devices.get(&binding.preferred_uid)
            && device.is_online
        {
            return Ok((device, MatchTier::ExactUid));
        }
        match binding.fallback_policy {
            FallbackPolicy::ExactUidOnly => Err(CoreAudioUidError::NoAvailableDevice {
                binding_id: binding.binding_id.clone(),
            }),
            FallbackPolicy::ModelUidThenDefault => {
                if let Some(ref model_uid) = binding.preferred_model_uid
                    && let Some(device) = self
                        .devices
                        .values()
                        .find(|d| d.is_online && &d.model_uid == model_uid)
                {
                    return Ok((device, MatchTier::ModelUidMatch));
                }
                self.find_system_default(binding)
            }
            FallbackPolicy::SameTransportThenDefault => {
                if let Some(device) = self
                    .devices
                    .values()
                    .find(|d| d.is_online && d.transport == binding.preferred_transport)
                {
                    return Ok((device, MatchTier::TransportMatch));
                }
                self.find_system_default(binding)
            }
            FallbackPolicy::SystemDefaultFallback => self.find_system_default(binding),
        }
    }

    fn find_system_default<'a>(
        &'a self,
        binding: &UidBindingRecord,
    ) -> Result<(&'a DeviceDescriptor, MatchTier), CoreAudioUidError> {
        let needs_input = !binding.input_map.is_empty();
        let needs_output = !binding.output_map.is_empty();
        let found = self.devices.values().find(|d| {
            if !d.is_online {
                return false;
            }
            if needs_output && d.is_system_default_output {
                return true;
            }
            if needs_input && d.is_system_default_input {
                return true;
            }
            !needs_input && !needs_output && d.is_system_default_output
        });
        match found {
            Some(device) => Ok((device, MatchTier::SystemDefault)),
            None => Err(CoreAudioUidError::NoAvailableDevice {
                binding_id: binding.binding_id.clone(),
            }),
        }
    }
}

#[cfg(test)]
mod tests;
