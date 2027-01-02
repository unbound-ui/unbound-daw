use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiTransportKind {
    Usb,
    Ble,
    DinViaBridge,
    VirtualLoopback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MidiPortDirection {
    Input,
    Output,
    Bidirectional,
}

impl MidiPortDirection {
    pub fn is_compatible_with(self, candidate: Self) -> bool {
        match (self, candidate) {
            (Self::Bidirectional, _) => candidate == Self::Bidirectional,
            (_, Self::Bidirectional) => true,
            (a, b) => a == b,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceFingerprint {
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial_number: Option<String>,
    pub port_name: String,
    pub port_index: u16,
    pub transport: MidiTransportKind,
    pub direction: MidiPortDirection,
}

impl DeviceFingerprint {
    pub fn validate(&self) -> Result<(), HotplugError> {
        if self.port_name.trim().is_empty() {
            return Err(HotplugError::EmptyPortName);
        }
        Ok(())
    }

    pub fn normalized_serial(&self) -> Option<String> {
        self.serial_number.as_deref().and_then(|raw| {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                None
            } else {
                Some(trimmed.to_ascii_lowercase())
            }
        })
    }

    pub fn normalized_port_name(&self) -> String {
        self.port_name
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_lowercase()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FingerprintMatchTier {
    ExactSerialAndPortName,
    ExactSerialAndIndex,
    VidPidAndPortName,
    VidPidAndIndex,
    PortNameOnly,
    NoMatch,
}

impl FingerprintMatchTier {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::ExactSerialAndPortName => 5,
            Self::ExactSerialAndIndex => 4,
            Self::VidPidAndPortName => 3,
            Self::VidPidAndIndex => 2,
            Self::PortNameOnly => 1,
            Self::NoMatch => 0,
        }
    }

    pub fn is_match(self) -> bool {
        self != Self::NoMatch
    }
}

pub fn match_fingerprint(
    saved: &DeviceFingerprint,
    candidate: &DeviceFingerprint,
    allow_name_only_fallback: bool,
) -> FingerprintMatchTier {
    if !saved.direction.is_compatible_with(candidate.direction) {
        return FingerprintMatchTier::NoMatch;
    }

    let same_vid_pid =
        saved.vendor_id == candidate.vendor_id && saved.product_id == candidate.product_id;
    let same_name = saved.normalized_port_name() == candidate.normalized_port_name();
    let same_index = saved.port_index == candidate.port_index;

    let saved_serial = saved.normalized_serial();
    let candidate_serial = candidate.normalized_serial();
    let same_serial = match (saved_serial.as_deref(), candidate_serial.as_deref()) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    };

    if same_vid_pid && same_serial && same_name {
        return FingerprintMatchTier::ExactSerialAndPortName;
    }
    if same_vid_pid && same_serial && same_index {
        return FingerprintMatchTier::ExactSerialAndIndex;
    }
    if same_vid_pid && same_name {
        return FingerprintMatchTier::VidPidAndPortName;
    }
    if same_vid_pid && same_index && saved.transport == candidate.transport {
        return FingerprintMatchTier::VidPidAndIndex;
    }
    if allow_name_only_fallback && same_name {
        return FingerprintMatchTier::PortNameOnly;
    }
    FingerprintMatchTier::NoMatch
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugError {
    EmptyAliasName,
    EmptyPortId,
    EmptyPortName,
    InvalidDebounceWindow,
    InvalidTimestamp { current_ms: u64, incoming_ms: u64 },
    AliasNotFound(String),
    AliasAlreadyExists(String),
    InvalidChannel(u8),
    InvalidNote(u8),
}

impl fmt::Display for HotplugError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyAliasName => write!(f, "虚拟别名名称不能为空"),
            Self::EmptyPortId => write!(f, "物理端口标识不能为空"),
            Self::EmptyPortName => write!(f, "物理端口名称不能为空"),
            Self::InvalidDebounceWindow => write!(f, "去抖窗口时长及事件上限必须大于零"),
            Self::InvalidTimestamp {
                current_ms,
                incoming_ms,
            } => write!(
                f,
                "事件时间戳不能早于当前时钟：当前 {current_ms}ms，收到 {incoming_ms}ms"
            ),
            Self::AliasNotFound(name) => write!(f, "未找到指定的虚拟别名：{name}"),
            Self::AliasAlreadyExists(name) => write!(f, "虚拟别名已存在：{name}"),
            Self::InvalidChannel(ch) => write!(f, "MIDI 通道编号超出范围（0..=15）：{ch}"),
            Self::InvalidNote(note) => write!(f, "MIDI 音符编号超出范围（0..=127）：{note}"),
        }
    }
}

impl std::error::Error for HotplugError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugEventKind {
    Connected { fingerprint: DeviceFingerprint },
    Disconnected,
    Renamed { new_port_name: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugEvent {
    pub port_id: String,
    pub timestamp_ms: u64,
    pub kind: HotplugEventKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DebounceConfig {
    pub usb_connect_ms: u64,
    pub usb_disconnect_ms: u64,
    pub ble_connect_ms: u64,
    pub ble_disconnect_ms: u64,
    pub rename_ms: u64,
    pub max_pending_events: usize,
}

impl Default for DebounceConfig {
    fn default() -> Self {
        Self {
            usb_connect_ms: 60,
            usb_disconnect_ms: 150,
            ble_connect_ms: 180,
            ble_disconnect_ms: 400,
            rename_ms: 100,
            max_pending_events: 128,
        }
    }
}

impl DebounceConfig {
    pub fn validate(&self) -> Result<(), HotplugError> {
        if self.usb_connect_ms == 0
            || self.usb_disconnect_ms == 0
            || self.ble_connect_ms == 0
            || self.ble_disconnect_ms == 0
            || self.rename_ms == 0
            || self.max_pending_events == 0
        {
            return Err(HotplugError::InvalidDebounceWindow);
        }
        Ok(())
    }

    pub fn window_for(&self, transport: MidiTransportKind, kind: &HotplugEventKind) -> u64 {
        match (transport, kind) {
            (_, HotplugEventKind::Renamed { .. }) => self.rename_ms,
            (MidiTransportKind::Ble, HotplugEventKind::Connected { .. }) => self.ble_connect_ms,
            (MidiTransportKind::Ble, HotplugEventKind::Disconnected) => self.ble_disconnect_ms,
            (_, HotplugEventKind::Connected { .. }) => self.usb_connect_ms,
            (_, HotplugEventKind::Disconnected) => self.usb_disconnect_ms,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AliasBindingState {
    Unbound,
    Bound {
        port_id: String,
        bound_at_ms: u64,
        match_tier: FingerprintMatchTier,
    },
    DisconnectedPendingRebind {
        last_port_id: String,
        disconnected_at_ms: u64,
        panic_sent: bool,
    },
    ReboundRecovered {
        port_id: String,
        rebound_at_ms: u64,
        match_tier: FingerprintMatchTier,
    },
}

impl AliasBindingState {
    pub fn active_port_id(&self) -> Option<&str> {
        match self {
            Self::Bound { port_id, .. } | Self::ReboundRecovered { port_id, .. } => {
                Some(port_id.as_str())
            }
            Self::Unbound | Self::DisconnectedPendingRebind { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualAliasRecord {
    pub alias_name: String,
    pub required_direction: MidiPortDirection,
    pub saved_fingerprint: DeviceFingerprint,
    pub state: AliasBindingState,
    pub active_channels: BTreeSet<u8>,
    pub active_notes: BTreeMap<u8, BTreeSet<u8>>,
    pub sustain_channels: BTreeSet<u8>,
    pub rebind_count: u64,
    pub panic_count: u64,
    pub allow_name_only_fallback: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiSafetyMessage {
    AllNotesOff { channel: u8 },
    AllSoundOff { channel: u8 },
    ResetAllControllers { channel: u8 },
    SustainPedalOff { channel: u8 },
    NoteOff { channel: u8, note: u8 },
}

impl MidiSafetyMessage {
    pub fn to_bytes(self) -> [u8; 3] {
        match self {
            Self::AllNotesOff { channel } => [0xB0 | (channel & 0x0F), 123, 0],
            Self::AllSoundOff { channel } => [0xB0 | (channel & 0x0F), 120, 0],
            Self::ResetAllControllers { channel } => [0xB0 | (channel & 0x0F), 121, 0],
            Self::SustainPedalOff { channel } => [0xB0 | (channel & 0x0F), 64, 0],
            Self::NoteOff { channel, note } => [0x80 | (channel & 0x0F), note & 0x7F, 0],
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugAction {
    PortAdded {
        port_id: String,
        fingerprint: DeviceFingerprint,
    },
    PortRemoved {
        port_id: String,
    },
    PortRenamed {
        port_id: String,
        new_port_name: String,
    },
    AliasBound {
        alias_name: String,
        port_id: String,
        tier: FingerprintMatchTier,
    },
    AliasRebound {
        alias_name: String,
        port_id: String,
        tier: FingerprintMatchTier,
        rebind_count: u64,
    },
    AliasDisconnected {
        alias_name: String,
        port_id: String,
    },
    SafetyPanicEmitted {
        alias_name: String,
        port_id: String,
        messages: Vec<MidiSafetyMessage>,
    },
    EventCoalesced {
        port_id: String,
        dropped_events: u64,
    },
    RebindSkippedAmbiguous {
        alias_name: String,
        candidate_ports: Vec<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct PendingEntry {
    port_id: String,
    kind: HotplugEventKind,
    transport: MidiTransportKind,
    due_ms: u64,
    epoch: u64,
    coalesced_count: u64,
}

pub struct HotplugController {
    config: DebounceConfig,
    current_time_ms: u64,
    physical_ports: BTreeMap<String, DeviceFingerprint>,
    aliases: BTreeMap<String, VirtualAliasRecord>,
    pending_events: BTreeMap<String, PendingEntry>,
    total_coalesced: u64,
    next_epoch: u64,
}

impl HotplugController {
    pub fn new(config: DebounceConfig) -> Result<Self, HotplugError> {
        config.validate()?;
        Ok(Self {
            config,
            current_time_ms: 0,
            physical_ports: BTreeMap::new(),
            aliases: BTreeMap::new(),
            pending_events: BTreeMap::new(),
            total_coalesced: 0,
            next_epoch: 1,
        })
    }

    pub fn config(&self) -> DebounceConfig {
        self.config
    }

    pub fn current_time_ms(&self) -> u64 {
        self.current_time_ms
    }

    pub fn online_ports(&self) -> &BTreeMap<String, DeviceFingerprint> {
        &self.physical_ports
    }

    pub fn pending_port_count(&self) -> usize {
        self.pending_events.len()
    }

    pub fn total_coalesced_events(&self) -> u64 {
        self.total_coalesced
    }

    pub fn alias_names(&self) -> Vec<String> {
        self.aliases.keys().cloned().collect()
    }

    pub fn snapshot_alias(&self, alias_name: &str) -> Option<&VirtualAliasRecord> {
        self.aliases.get(alias_name.trim())
    }

    pub fn register_alias(
        &mut self,
        alias_name: &str,
        fingerprint: DeviceFingerprint,
        allow_name_only_fallback: bool,
    ) -> Result<(), HotplugError> {
        let trimmed = alias_name.trim();
        if trimmed.is_empty() {
            return Err(HotplugError::EmptyAliasName);
        }
        fingerprint.validate()?;
        if self.aliases.contains_key(trimmed) {
            return Err(HotplugError::AliasAlreadyExists(trimmed.to_string()));
        }

        let record = VirtualAliasRecord {
            alias_name: trimmed.to_string(),
            required_direction: fingerprint.direction,
            saved_fingerprint: fingerprint,
            state: AliasBindingState::Unbound,
            active_channels: BTreeSet::new(),
            active_notes: BTreeMap::new(),
            sustain_channels: BTreeSet::new(),
            rebind_count: 0,
            panic_count: 0,
            allow_name_only_fallback,
        };
        self.aliases.insert(trimmed.to_string(), record);
        Ok(())
    }

    pub fn unregister_alias(
        &mut self,
        alias_name: &str,
    ) -> Result<VirtualAliasRecord, HotplugError> {
        let trimmed = alias_name.trim();
        self.aliases
            .remove(trimmed)
            .ok_or_else(|| HotplugError::AliasNotFound(trimmed.to_string()))
    }

    pub fn record_note_on(
        &mut self,
        alias_name: &str,
        channel: u8,
        note: u8,
    ) -> Result<(), HotplugError> {
        Self::validate_channel(channel)?;
        Self::validate_note(note)?;
        let trimmed = alias_name.trim();
        let record = self
            .aliases
            .get_mut(trimmed)
            .ok_or_else(|| HotplugError::AliasNotFound(trimmed.to_string()))?;
        record.active_channels.insert(channel);
        record.active_notes.entry(channel).or_default().insert(note);
        Ok(())
    }

    pub fn record_note_off(
        &mut self,
        alias_name: &str,
        channel: u8,
        note: u8,
    ) -> Result<(), HotplugError> {
        Self::validate_channel(channel)?;
        Self::validate_note(note)?;
        let trimmed = alias_name.trim();
        let record = self
            .aliases
            .get_mut(trimmed)
            .ok_or_else(|| HotplugError::AliasNotFound(trimmed.to_string()))?;
        if let Some(notes) = record.active_notes.get_mut(&channel) {
            notes.remove(&note);
            if notes.is_empty() {
                record.active_notes.remove(&channel);
            }
        }
        Ok(())
    }

    pub fn record_sustain(
        &mut self,
        alias_name: &str,
        channel: u8,
        engaged: bool,
    ) -> Result<(), HotplugError> {
        Self::validate_channel(channel)?;
        let trimmed = alias_name.trim();
        let record = self
            .aliases
            .get_mut(trimmed)
            .ok_or_else(|| HotplugError::AliasNotFound(trimmed.to_string()))?;
        if engaged {
            record.active_channels.insert(channel);
            record.sustain_channels.insert(channel);
        } else {
            record.sustain_channels.remove(&channel);
        }
        Ok(())
    }

    pub fn ingest_event(
        &mut self,
        event: HotplugEvent,
    ) -> Result<Vec<HotplugAction>, HotplugError> {
        if event.timestamp_ms < self.current_time_ms {
            return Err(HotplugError::InvalidTimestamp {
                current_ms: self.current_time_ms,
                incoming_ms: event.timestamp_ms,
            });
        }
        let port_id = event.port_id.trim();
        if port_id.is_empty() {
            return Err(HotplugError::EmptyPortId);
        }

        match &event.kind {
            HotplugEventKind::Connected { fingerprint } => fingerprint.validate()?,
            HotplugEventKind::Renamed { new_port_name } => {
                if new_port_name.trim().is_empty() {
                    return Err(HotplugError::EmptyPortName);
                }
            }
            HotplugEventKind::Disconnected => {}
        }

        self.current_time_ms = event.timestamp_ms;
        let mut actions = self.flush_due_internal(event.timestamp_ms);

        let transport = match &event.kind {
            HotplugEventKind::Connected { fingerprint } => fingerprint.transport,
            HotplugEventKind::Disconnected | HotplugEventKind::Renamed { .. } => self
                .physical_ports
                .get(port_id)
                .map(|fp| fp.transport)
                .or_else(|| {
                    self.pending_events
                        .get(port_id)
                        .map(|entry| entry.transport)
                })
                .unwrap_or(MidiTransportKind::Usb),
        };

        let window = self.config.window_for(transport, &event.kind);
        let due_ms = event.timestamp_ms.saturating_add(window);
        let epoch = self.next_epoch;
        self.next_epoch = self.next_epoch.saturating_add(1);

        if let Some(prev) = self.pending_events.get_mut(port_id) {
            let dropped = prev.coalesced_count.saturating_add(1);
            prev.kind = event.kind;
            prev.transport = transport;
            prev.due_ms = due_ms;
            prev.epoch = epoch;
            prev.coalesced_count = dropped;
            self.total_coalesced = self.total_coalesced.saturating_add(1);
            actions.push(HotplugAction::EventCoalesced {
                port_id: port_id.to_string(),
                dropped_events: dropped,
            });
            return Ok(actions);
        }

        if self.pending_events.len() >= self.config.max_pending_events
            && let Some(oldest_key) = self
                .pending_events
                .iter()
                .min_by_key(|(_, entry)| (entry.due_ms, entry.epoch))
                .map(|(key, _)| key.clone())
        {
            self.pending_events.remove(&oldest_key);
            self.total_coalesced = self.total_coalesced.saturating_add(1);
            actions.push(HotplugAction::EventCoalesced {
                port_id: oldest_key,
                dropped_events: 1,
            });
        }

        self.pending_events.insert(
            port_id.to_string(),
            PendingEntry {
                port_id: port_id.to_string(),
                kind: event.kind,
                transport,
                due_ms,
                epoch,
                coalesced_count: 0,
            },
        );

        Ok(actions)
    }

    pub fn flush_due(&mut self, now_ms: u64) -> Result<Vec<HotplugAction>, HotplugError> {
        if now_ms < self.current_time_ms {
            return Err(HotplugError::InvalidTimestamp {
                current_ms: self.current_time_ms,
                incoming_ms: now_ms,
            });
        }
        self.current_time_ms = now_ms;
        Ok(self.flush_due_internal(now_ms))
    }

    pub fn build_safety_messages(record: &VirtualAliasRecord) -> Vec<MidiSafetyMessage> {
        let mut messages = Vec::new();
        let mut channels = record.active_channels.clone();
        for ch in record.active_notes.keys() {
            channels.insert(*ch);
        }
        for ch in &record.sustain_channels {
            channels.insert(*ch);
        }

        if channels.is_empty() {
            channels.insert(0);
        }

        for ch in channels {
            if let Some(notes) = record.active_notes.get(&ch) {
                for note in notes {
                    messages.push(MidiSafetyMessage::NoteOff {
                        channel: ch,
                        note: *note,
                    });
                }
            }
            if record.sustain_channels.contains(&ch) {
                messages.push(MidiSafetyMessage::SustainPedalOff { channel: ch });
            }
            messages.push(MidiSafetyMessage::AllNotesOff { channel: ch });
            messages.push(MidiSafetyMessage::AllSoundOff { channel: ch });
            messages.push(MidiSafetyMessage::ResetAllControllers { channel: ch });
        }
        messages
    }

    fn flush_due_internal(&mut self, now_ms: u64) -> Vec<HotplugAction> {
        let mut due_entries: Vec<PendingEntry> = self
            .pending_events
            .values()
            .filter(|entry| entry.due_ms <= now_ms)
            .cloned()
            .collect();

        due_entries.sort_by_key(|entry| (entry.due_ms, entry.epoch));

        let mut actions = Vec::new();
        let mut topology_changed = false;

        for entry in due_entries {
            self.pending_events.remove(&entry.port_id);
            match entry.kind {
                HotplugEventKind::Connected { fingerprint } => {
                    self.physical_ports
                        .insert(entry.port_id.clone(), fingerprint.clone());
                    actions.push(HotplugAction::PortAdded {
                        port_id: entry.port_id,
                        fingerprint,
                    });
                    topology_changed = true;
                }
                HotplugEventKind::Disconnected => {
                    self.physical_ports.remove(&entry.port_id);
                    actions.push(HotplugAction::PortRemoved {
                        port_id: entry.port_id.clone(),
                    });
                    actions.extend(self.handle_port_disconnect(&entry.port_id, now_ms));
                    topology_changed = true;
                }
                HotplugEventKind::Renamed { new_port_name } => {
                    if let Some(fp) = self.physical_ports.get_mut(&entry.port_id) {
                        fp.port_name = new_port_name.clone();
                        let updated_fp = fp.clone();
                        actions.push(HotplugAction::PortRenamed {
                            port_id: entry.port_id.clone(),
                            new_port_name,
                        });
                        for record in self.aliases.values_mut() {
                            if record.state.active_port_id() == Some(entry.port_id.as_str()) {
                                record.saved_fingerprint.port_name = updated_fp.port_name.clone();
                            }
                        }
                        topology_changed = true;
                    }
                }
            }
        }

        if topology_changed {
            actions.extend(self.rebind_waiting_aliases(now_ms));
        }
        actions
    }

    fn handle_port_disconnect(&mut self, port_id: &str, now_ms: u64) -> Vec<HotplugAction> {
        let mut actions = Vec::new();
        let alias_keys: Vec<String> = self.aliases.keys().cloned().collect();
        for alias_name in alias_keys {
            let Some(record) = self.aliases.get_mut(&alias_name) else {
                continue;
            };
            if record.state.active_port_id() != Some(port_id) {
                continue;
            }
            let messages = Self::build_safety_messages(record);
            record.active_notes.clear();
            record.sustain_channels.clear();
            record.panic_count = record.panic_count.saturating_add(1);
            record.state = AliasBindingState::DisconnectedPendingRebind {
                last_port_id: port_id.to_string(),
                disconnected_at_ms: now_ms,
                panic_sent: true,
            };
            actions.push(HotplugAction::SafetyPanicEmitted {
                alias_name: alias_name.clone(),
                port_id: port_id.to_string(),
                messages,
            });
            actions.push(HotplugAction::AliasDisconnected {
                alias_name,
                port_id: port_id.to_string(),
            });
        }
        actions
    }

    fn rebind_waiting_aliases(&mut self, now_ms: u64) -> Vec<HotplugAction> {
        let mut used_ports: BTreeSet<String> = self
            .aliases
            .values()
            .filter_map(|record| record.state.active_port_id().map(ToOwned::to_owned))
            .collect();

        let alias_keys: Vec<String> = self.aliases.keys().cloned().collect();
        let mut actions = Vec::new();

        for alias_name in alias_keys {
            let Some(record) = self.aliases.get(&alias_name) else {
                continue;
            };
            let is_rebind = matches!(
                record.state,
                AliasBindingState::DisconnectedPendingRebind { .. }
            );
            let is_unbound = matches!(record.state, AliasBindingState::Unbound);
            if !is_rebind && !is_unbound {
                continue;
            }

            let saved = record.saved_fingerprint.clone();
            let allow_name_only = record.allow_name_only_fallback;

            let mut best_tier = FingerprintMatchTier::NoMatch;
            let mut best_candidates: Vec<String> = Vec::new();

            for (port_id, candidate_fp) in &self.physical_ports {
                if used_ports.contains(port_id) {
                    continue;
                }
                let tier = match_fingerprint(&saved, candidate_fp, allow_name_only);
                if !tier.is_match() {
                    continue;
                }
                match tier.priority_rank().cmp(&best_tier.priority_rank()) {
                    std::cmp::Ordering::Greater => {
                        best_tier = tier;
                        best_candidates.clear();
                        best_candidates.push(port_id.clone());
                    }
                    std::cmp::Ordering::Equal => {
                        best_candidates.push(port_id.clone());
                    }
                    std::cmp::Ordering::Less => {}
                }
            }

            if best_candidates.is_empty() {
                continue;
            }
            if best_candidates.len() > 1 {
                actions.push(HotplugAction::RebindSkippedAmbiguous {
                    alias_name,
                    candidate_ports: best_candidates,
                });
                continue;
            }

            let Some(chosen_port) = best_candidates.pop() else {
                continue;
            };
            let Some(chosen_fp) = self.physical_ports.get(&chosen_port).cloned() else {
                continue;
            };
            used_ports.insert(chosen_port.clone());

            if let Some(target_record) = self.aliases.get_mut(&alias_name) {
                target_record.saved_fingerprint = chosen_fp;
                if is_rebind {
                    target_record.rebind_count = target_record.rebind_count.saturating_add(1);
                    let count = target_record.rebind_count;
                    target_record.state = AliasBindingState::ReboundRecovered {
                        port_id: chosen_port.clone(),
                        rebound_at_ms: now_ms,
                        match_tier: best_tier,
                    };
                    actions.push(HotplugAction::AliasRebound {
                        alias_name,
                        port_id: chosen_port,
                        tier: best_tier,
                        rebind_count: count,
                    });
                } else {
                    target_record.state = AliasBindingState::Bound {
                        port_id: chosen_port.clone(),
                        bound_at_ms: now_ms,
                        match_tier: best_tier,
                    };
                    actions.push(HotplugAction::AliasBound {
                        alias_name,
                        port_id: chosen_port,
                        tier: best_tier,
                    });
                }
            }
        }

        actions
    }

    fn validate_channel(channel: u8) -> Result<(), HotplugError> {
        if channel > 15 {
            return Err(HotplugError::InvalidChannel(channel));
        }
        Ok(())
    }

    fn validate_note(note: u8) -> Result<(), HotplugError> {
        if note > 127 {
            return Err(HotplugError::InvalidNote(note));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
