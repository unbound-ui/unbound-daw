use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MAX_BUS_INDEX: i32 = 15;
const DEFAULT_MAX_CHANNEL: i16 = 15;
const DEFAULT_MAX_ENTRIES: usize = 4096;
const MAX_CC_NUMBER: u8 = 127;
const MAX_POLY_KEY: u8 = 127;
const VST3_CTRL_AFTERTOUCH: u16 = 128;
const VST3_CTRL_PITCH_BEND: u16 = 129;
const VST3_CTRL_POLY_AFTERTOUCH: u16 = 130;
const PITCH_BEND_MAX: u16 = 16383;
const SEVEN_BIT_MAX: u16 = 127;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MidiController {
    ControlChange(u8),
    ChannelAftertouch,
    PitchBend,
    PolyAftertouch(u8),
}

impl MidiController {
    pub fn vst3_controller_number(self) -> u16 {
        match self {
            Self::ControlChange(cc) => u16::from(cc),
            Self::ChannelAftertouch => VST3_CTRL_AFTERTOUCH,
            Self::PitchBend => VST3_CTRL_PITCH_BEND,
            Self::PolyAftertouch(_) => VST3_CTRL_POLY_AFTERTOUCH,
        }
    }

    pub fn max_raw_value(self) -> u16 {
        match self {
            Self::PitchBend => PITCH_BEND_MAX,
            Self::ControlChange(_) | Self::ChannelAftertouch | Self::PolyAftertouch(_) => {
                SEVEN_BIT_MAX
            }
        }
    }

    pub fn is_channel_mode_cc(self) -> bool {
        matches!(self, Self::ControlChange(120..=127))
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct MidiMappingLimits {
    pub max_bus_index: i32,
    pub max_channel: i16,
    pub max_entries: usize,
    pub allow_channel_mode_cc: bool,
}

impl Default for MidiMappingLimits {
    fn default() -> Self {
        Self {
            max_bus_index: DEFAULT_MAX_BUS_INDEX,
            max_channel: DEFAULT_MAX_CHANNEL,
            max_entries: DEFAULT_MAX_ENTRIES,
            allow_channel_mode_cc: false,
        }
    }
}

impl MidiMappingLimits {
    pub fn validate(&self) -> Result<(), MidiMappingError> {
        if self.max_bus_index < 0 {
            return Err(MidiMappingError::InvalidLimits);
        }
        if self.max_channel < 0 || self.max_channel > DEFAULT_MAX_CHANNEL {
            return Err(MidiMappingError::InvalidLimits);
        }
        if self.max_entries == 0 {
            return Err(MidiMappingError::InvalidLimits);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct MidiMappingEndpoint {
    pub bus_index: i32,
    pub channel: i16,
    pub controller: MidiController,
}

impl MidiMappingEndpoint {
    pub fn new(
        bus_index: i32,
        channel: i16,
        controller: MidiController,
        limits: &MidiMappingLimits,
    ) -> Result<Self, MidiMappingError> {
        let endpoint = Self {
            bus_index,
            channel,
            controller,
        };
        endpoint.validate(limits)?;
        Ok(endpoint)
    }

    pub fn validate(&self, limits: &MidiMappingLimits) -> Result<(), MidiMappingError> {
        limits.validate()?;
        if self.bus_index < 0 || self.bus_index > limits.max_bus_index {
            return Err(MidiMappingError::InvalidBusIndex {
                bus_index: self.bus_index,
                max_bus_index: limits.max_bus_index,
            });
        }
        if self.channel < 0 || self.channel > limits.max_channel {
            return Err(MidiMappingError::InvalidChannel {
                channel: self.channel,
                max_channel: limits.max_channel,
            });
        }
        match self.controller {
            MidiController::ControlChange(cc) => {
                if cc > MAX_CC_NUMBER {
                    return Err(MidiMappingError::InvalidControlChange { controller: cc });
                }
                if !limits.allow_channel_mode_cc && self.controller.is_channel_mode_cc() {
                    return Err(MidiMappingError::ReservedControlChange { controller: cc });
                }
            }
            MidiController::PolyAftertouch(key) => {
                if key > MAX_POLY_KEY {
                    return Err(MidiMappingError::InvalidPolyAftertouchKey { key });
                }
            }
            MidiController::ChannelAftertouch | MidiController::PitchBend => {}
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum MappingSource {
    PluginDeclared,
    HostPreset,
    UserLearn,
}

impl MappingSource {
    pub fn default_priority(self) -> u16 {
        match self {
            Self::PluginDeclared => 10,
            Self::HostPreset => 20,
            Self::UserLearn => 30,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub struct MidiMappingEntry {
    pub endpoint: MidiMappingEndpoint,
    pub param_id: u32,
    pub source: MappingSource,
    pub priority: u16,
}

impl MidiMappingEntry {
    pub fn new(
        endpoint: MidiMappingEndpoint,
        param_id: u32,
        source: MappingSource,
        priority: u16,
    ) -> Self {
        Self {
            endpoint,
            param_id,
            source,
            priority,
        }
    }

    pub fn with_default_priority(
        endpoint: MidiMappingEndpoint,
        param_id: u32,
        source: MappingSource,
    ) -> Self {
        Self {
            endpoint,
            param_id,
            source,
            priority: source.default_priority(),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ConflictPolicy {
    Reject,
    KeepExisting,
    OverrideExisting,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MidiMappingConflictKind {
    DuplicateEndpoint,
    DuplicateParamId,
    BothOccupiedDifferentPair,
    PriorityTooLow,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MidiMappingConflict {
    pub kind: MidiMappingConflictKind,
    pub endpoint: MidiMappingEndpoint,
    pub param_id: u32,
    pub existing_param_id: Option<u32>,
    pub existing_endpoint: Option<MidiMappingEndpoint>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum RegistrationOutcome {
    Inserted,
    Unchanged,
    KeptExisting {
        conflict: MidiMappingConflict,
    },
    Overridden {
        replaced_endpoints: Vec<MidiMappingEndpoint>,
        replaced_param_ids: Vec<u32>,
    },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BatchValidationReport {
    pub inserted: usize,
    pub unchanged: usize,
    pub kept_existing: usize,
    pub overridden: usize,
    pub rejected: usize,
    pub conflicts: Vec<MidiMappingConflict>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AuditReport {
    pub total_entries: usize,
    pub cc_count: usize,
    pub aftertouch_count: usize,
    pub pitch_bend_count: usize,
    pub poly_aftertouch_count: usize,
    pub used_buses: BTreeSet<i32>,
    pub used_channels: BTreeSet<i16>,
    pub integrity_ok: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MidiMappingError {
    InvalidLimits,
    InvalidBusIndex { bus_index: i32, max_bus_index: i32 },
    InvalidChannel { channel: i16, max_channel: i16 },
    InvalidControlChange { controller: u8 },
    InvalidPolyAftertouchKey { key: u8 },
    ReservedControlChange { controller: u8 },
    CapacityExceeded { max_entries: usize },
    Conflict(MidiMappingConflict),
    OverrideDenied(MidiMappingConflict),
    EndpointNotFound(MidiMappingEndpoint),
    ParamIdNotFound { param_id: u32 },
    InvalidRawValue { value: u16, max_value: u16 },
    InvalidNormalizedValue,
    CorruptReverseIndex,
}

impl MidiMappingError {
    pub fn message(&self) -> &'static str {
        match self {
            Self::InvalidLimits => "映射表配置限制无效",
            Self::InvalidBusIndex { .. } => "总索引超出允许范围",
            Self::InvalidChannel { .. } => "通道编号超出允许范围",
            Self::InvalidControlChange { .. } => "控制变更编号超出 0..=127 范围",
            Self::InvalidPolyAftertouchKey { .. } => "复音触后键位超出 0..=127 范围",
            Self::ReservedControlChange { .. } => "通道模式保留控制变更编号已被禁用",
            Self::CapacityExceeded { .. } => "映射表条目数量已达上限",
            Self::Conflict(_) => "检测到双向映射冲突",
            Self::OverrideDenied(_) => "候选映射优先级不足，拒绝覆盖既有映射",
            Self::EndpointNotFound(_) => "未找到对应的控制端映射",
            Self::ParamIdNotFound { .. } => "未找到对应的宿主参数编号映射",
            Self::InvalidRawValue { .. } => "原始控制值超出允许范围",
            Self::InvalidNormalizedValue => "归一化参数值必须是位于 0.0 到 1.0 之间的有限数",
            Self::CorruptReverseIndex => "正向与反向映射索引不一致",
        }
    }
}

impl fmt::Display for MidiMappingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message())
    }
}

impl std::error::Error for MidiMappingError {}

#[derive(Clone, Debug)]
pub struct MidiMappingTable {
    limits: MidiMappingLimits,
    forward: BTreeMap<MidiMappingEndpoint, MidiMappingEntry>,
    reverse: BTreeMap<u32, MidiMappingEndpoint>,
}

impl MidiMappingTable {
    pub fn new(limits: MidiMappingLimits) -> Result<Self, MidiMappingError> {
        limits.validate()?;
        Ok(Self {
            limits,
            forward: BTreeMap::new(),
            reverse: BTreeMap::new(),
        })
    }

    pub fn limits(&self) -> MidiMappingLimits {
        self.limits
    }

    pub fn len(&self) -> usize {
        self.forward.len()
    }

    pub fn is_empty(&self) -> bool {
        self.forward.is_empty()
    }

    pub fn clear(&mut self) {
        self.forward.clear();
        self.reverse.clear();
    }

    pub fn lookup_param_id(&self, endpoint: &MidiMappingEndpoint) -> Option<u32> {
        self.forward.get(endpoint).map(|entry| entry.param_id)
    }

    pub fn lookup_endpoint(&self, param_id: u32) -> Option<MidiMappingEndpoint> {
        self.reverse.get(&param_id).copied()
    }

    pub fn lookup_entry(&self, endpoint: &MidiMappingEndpoint) -> Option<MidiMappingEntry> {
        self.forward.get(endpoint).copied()
    }

    pub fn entries(&self) -> Vec<MidiMappingEntry> {
        self.forward.values().copied().collect()
    }

    pub fn detect_conflict(&self, candidate: &MidiMappingEntry) -> Option<MidiMappingConflict> {
        let existing_by_endpoint = self.forward.get(&candidate.endpoint);
        let existing_by_param = self.reverse.get(&candidate.param_id).copied();

        match (existing_by_endpoint, existing_by_param) {
            (None, None) => None,
            (Some(entry), Some(ep))
                if entry.param_id == candidate.param_id && ep == candidate.endpoint =>
            {
                None
            }
            (Some(entry), None) => Some(MidiMappingConflict {
                kind: MidiMappingConflictKind::DuplicateEndpoint,
                endpoint: candidate.endpoint,
                param_id: candidate.param_id,
                existing_param_id: Some(entry.param_id),
                existing_endpoint: None,
            }),
            (None, Some(ep)) => Some(MidiMappingConflict {
                kind: MidiMappingConflictKind::DuplicateParamId,
                endpoint: candidate.endpoint,
                param_id: candidate.param_id,
                existing_param_id: None,
                existing_endpoint: Some(ep),
            }),
            (Some(entry), Some(ep)) => Some(MidiMappingConflict {
                kind: MidiMappingConflictKind::BothOccupiedDifferentPair,
                endpoint: candidate.endpoint,
                param_id: candidate.param_id,
                existing_param_id: Some(entry.param_id),
                existing_endpoint: Some(ep),
            }),
        }
    }

    pub fn register(
        &mut self,
        entry: MidiMappingEntry,
        policy: ConflictPolicy,
    ) -> Result<RegistrationOutcome, MidiMappingError> {
        entry.endpoint.validate(&self.limits)?;

        if let Some(existing) = self.forward.get(&entry.endpoint).copied()
            && existing.param_id == entry.param_id
        {
            if existing == entry {
                return Ok(RegistrationOutcome::Unchanged);
            }
            self.forward.insert(entry.endpoint, entry);
            return Ok(RegistrationOutcome::Overridden {
                replaced_endpoints: vec![existing.endpoint],
                replaced_param_ids: vec![existing.param_id],
            });
        }

        if let Some(conflict) = self.detect_conflict(&entry) {
            match policy {
                ConflictPolicy::Reject => return Err(MidiMappingError::Conflict(conflict)),
                ConflictPolicy::KeepExisting => {
                    return Ok(RegistrationOutcome::KeptExisting { conflict });
                }
                ConflictPolicy::OverrideExisting => {
                    let mut replaced_endpoints = Vec::new();
                    let mut replaced_param_ids = Vec::new();
                    let mut replaced_ep_set = BTreeSet::new();
                    let mut replaced_id_set = BTreeSet::new();

                    if let Some(old_entry) = self.forward.remove(&entry.endpoint) {
                        self.reverse.remove(&old_entry.param_id);
                        replaced_ep_set.insert(old_entry.endpoint);
                        replaced_id_set.insert(old_entry.param_id);
                    }
                    if let Some(old_endpoint) = self.reverse.remove(&entry.param_id) {
                        if let Some(old_entry) = self.forward.remove(&old_endpoint) {
                            replaced_ep_set.insert(old_entry.endpoint);
                            replaced_id_set.insert(old_entry.param_id);
                        }
                    }

                    replaced_endpoints.extend(replaced_ep_set);
                    replaced_param_ids.extend(replaced_id_set);

                    self.forward.insert(entry.endpoint, entry);
                    self.reverse.insert(entry.param_id, entry.endpoint);

                    return Ok(RegistrationOutcome::Overridden {
                        replaced_endpoints,
                        replaced_param_ids,
                    });
                }
            }
        }

        if self.forward.len() >= self.limits.max_entries {
            return Err(MidiMappingError::CapacityExceeded {
                max_entries: self.limits.max_entries,
            });
        }

        self.forward.insert(entry.endpoint, entry);
        self.reverse.insert(entry.param_id, entry.endpoint);
        Ok(RegistrationOutcome::Inserted)
    }

    pub fn register_with_priority_override(
        &mut self,
        entry: MidiMappingEntry,
    ) -> Result<RegistrationOutcome, MidiMappingError> {
        entry.endpoint.validate(&self.limits)?;

        if let Some(existing) = self.forward.get(&entry.endpoint).copied()
            && existing.param_id == entry.param_id
            && existing == entry
        {
            return Ok(RegistrationOutcome::Unchanged);
        }

        if let Some(conflict) = self.detect_conflict(&entry) {
            let mut max_existing_priority: Option<u16> = None;
            if let Some(old_entry) = self.forward.get(&entry.endpoint) {
                max_existing_priority = Some(old_entry.priority);
            }
            if let Some(old_ep) = self.reverse.get(&entry.param_id)
                && let Some(old_entry) = self.forward.get(old_ep)
            {
                max_existing_priority = Some(
                    max_existing_priority
                        .map_or(old_entry.priority, |prev| prev.max(old_entry.priority)),
                );
            }

            if let Some(existing_priority) = max_existing_priority {
                let can_override = entry.priority > existing_priority
                    || (entry.priority == existing_priority
                        && entry.source == MappingSource::UserLearn);
                if !can_override {
                    let denied = MidiMappingConflict {
                        kind: MidiMappingConflictKind::PriorityTooLow,
                        ..conflict
                    };
                    return Err(MidiMappingError::OverrideDenied(denied));
                }
            }

            return self.register(entry, ConflictPolicy::OverrideExisting);
        }

        self.register(entry, ConflictPolicy::Reject)
    }

    pub fn remove_by_endpoint(
        &mut self,
        endpoint: &MidiMappingEndpoint,
    ) -> Result<MidiMappingEntry, MidiMappingError> {
        let Some(entry) = self.forward.remove(endpoint) else {
            return Err(MidiMappingError::EndpointNotFound(*endpoint));
        };
        if self.reverse.remove(&entry.param_id) != Some(*endpoint) {
            return Err(MidiMappingError::CorruptReverseIndex);
        }
        Ok(entry)
    }

    pub fn remove_by_param_id(
        &mut self,
        param_id: u32,
    ) -> Result<MidiMappingEntry, MidiMappingError> {
        let Some(endpoint) = self.reverse.remove(&param_id) else {
            return Err(MidiMappingError::ParamIdNotFound { param_id });
        };
        let Some(entry) = self.forward.remove(&endpoint) else {
            return Err(MidiMappingError::CorruptReverseIndex);
        };
        if entry.param_id != param_id {
            return Err(MidiMappingError::CorruptReverseIndex);
        }
        Ok(entry)
    }

    pub fn apply_batch(
        &mut self,
        entries: &[MidiMappingEntry],
        policy: ConflictPolicy,
        stop_on_error: bool,
    ) -> Result<BatchValidationReport, MidiMappingError> {
        let mut report = BatchValidationReport {
            inserted: 0,
            unchanged: 0,
            kept_existing: 0,
            overridden: 0,
            rejected: 0,
            conflicts: Vec::new(),
        };

        for entry in entries {
            match self.register(*entry, policy) {
                Ok(RegistrationOutcome::Inserted) => report.inserted += 1,
                Ok(RegistrationOutcome::Unchanged) => report.unchanged += 1,
                Ok(RegistrationOutcome::KeptExisting { conflict }) => {
                    report.kept_existing += 1;
                    report.conflicts.push(conflict);
                }
                Ok(RegistrationOutcome::Overridden { .. }) => report.overridden += 1,
                Err(MidiMappingError::Conflict(conflict)) if !stop_on_error => {
                    report.rejected += 1;
                    report.conflicts.push(conflict);
                }
                Err(err) => return Err(err),
            }
        }

        Ok(report)
    }

    pub fn validate_bidirectional_integrity(&self) -> Result<usize, MidiMappingError> {
        if self.forward.len() != self.reverse.len() {
            return Err(MidiMappingError::CorruptReverseIndex);
        }
        for (endpoint, entry) in &self.forward {
            if entry.endpoint != *endpoint {
                return Err(MidiMappingError::CorruptReverseIndex);
            }
            if self.reverse.get(&entry.param_id) != Some(endpoint) {
                return Err(MidiMappingError::CorruptReverseIndex);
            }
        }
        for (param_id, endpoint) in &self.reverse {
            let Some(entry) = self.forward.get(endpoint) else {
                return Err(MidiMappingError::CorruptReverseIndex);
            };
            if entry.param_id != *param_id {
                return Err(MidiMappingError::CorruptReverseIndex);
            }
        }
        Ok(self.forward.len())
    }

    pub fn audit(&self) -> Result<AuditReport, MidiMappingError> {
        let total_entries = self.validate_bidirectional_integrity()?;
        let mut cc_count = 0usize;
        let mut aftertouch_count = 0usize;
        let mut pitch_bend_count = 0usize;
        let mut poly_aftertouch_count = 0usize;
        let mut used_buses = BTreeSet::new();
        let mut used_channels = BTreeSet::new();

        for entry in self.forward.values() {
            used_buses.insert(entry.endpoint.bus_index);
            used_channels.insert(entry.endpoint.channel);
            match entry.endpoint.controller {
                MidiController::ControlChange(_) => cc_count += 1,
                MidiController::ChannelAftertouch => aftertouch_count += 1,
                MidiController::PitchBend => pitch_bend_count += 1,
                MidiController::PolyAftertouch(_) => poly_aftertouch_count += 1,
            }
        }

        Ok(AuditReport {
            total_entries,
            cc_count,
            aftertouch_count,
            pitch_bend_count,
            poly_aftertouch_count,
            used_buses,
            used_channels,
            integrity_ok: true,
        })
    }
}

pub fn raw_value_to_normalized(
    controller: MidiController,
    raw_value: u16,
) -> Result<f64, MidiMappingError> {
    let max_value = controller.max_raw_value();
    if raw_value > max_value {
        return Err(MidiMappingError::InvalidRawValue {
            value: raw_value,
            max_value,
        });
    }
    Ok(f64::from(raw_value) / f64::from(max_value))
}

pub fn normalized_to_raw_value(
    controller: MidiController,
    normalized: f64,
) -> Result<u16, MidiMappingError> {
    if !normalized.is_finite() || !(0.0..=1.0).contains(&normalized) {
        return Err(MidiMappingError::InvalidNormalizedValue);
    }
    let max_value = f64::from(controller.max_raw_value());
    Ok((normalized * max_value).round() as u16)
}

#[cfg(test)]
mod tests;
