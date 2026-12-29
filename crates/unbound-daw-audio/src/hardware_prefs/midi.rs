use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::midi_record::MidiPortDescriptor;

use crate::hardware_prefs::config::HardwarePrefsError;
use crate::midi_ports::{
    DEFAULT_VIRTUAL_MIDI_PORT_ID, MidiBackendKind, MidiPortBackend, VirtualLoopbackMidiBackend,
    VirtualMidiInjectHandle,
};

pub const MIDI_ACTIVITY_HOLD_MS: u64 = 1_500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiPortStatusEntry {
    pub port_id: String,
    pub name: String,
    pub backend_kind: MidiBackendKind,
    pub is_virtual: bool,
    pub connected: bool,
    pub enabled: bool,
    pub active_recently: bool,
    pub last_activity_ms: Option<u64>,
    pub message_count: u64,
}

#[derive(Debug, Clone, Default)]
struct MidiPortActivity {
    last_activity_ms: Option<u64>,
    message_count: u64,
}

pub struct MidiPortRegistry {
    virtual_backend: VirtualLoopbackMidiBackend,
    hardware_ports: Vec<MidiPortDescriptor>,
    enabled_ports: BTreeSet<String>,
    activities: BTreeMap<String, MidiPortActivity>,
}

impl Default for MidiPortRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiPortRegistry {
    pub fn new() -> Self {
        let mut enabled_ports = BTreeSet::new();
        enabled_ports.insert(DEFAULT_VIRTUAL_MIDI_PORT_ID.to_owned());
        Self {
            virtual_backend: VirtualLoopbackMidiBackend::new(),
            hardware_ports: Vec::new(),
            enabled_ports,
            activities: BTreeMap::new(),
        }
    }

    pub fn register_virtual_port(
        &mut self,
        port_id: &str,
        name: &str,
    ) -> Result<VirtualMidiInjectHandle, HardwarePrefsError> {
        self.virtual_backend
            .register_port(port_id, name)
            .map_err(|err| HardwarePrefsError::InvalidConfig(err.to_string()))
    }

    pub fn remove_virtual_port(&mut self, port_id: &str) -> bool {
        self.virtual_backend.remove_port(port_id)
    }

    pub fn set_hardware_ports(&mut self, ports: Vec<MidiPortDescriptor>) {
        self.hardware_ports = ports;
    }

    #[cfg(feature = "midi-hardware")]
    pub fn refresh_system_hardware_ports(&mut self) {
        let backend = crate::midir_backend::MidirBackend::new();
        if let Ok(ports) = backend.list_input_ports() {
            self.hardware_ports = ports;
        }
    }

    #[cfg(not(feature = "midi-hardware"))]
    pub fn refresh_system_hardware_ports(&mut self) {}

    pub fn apply_enabled_port_ids(&mut self, port_ids: &[String]) {
        self.enabled_ports.clear();
        for id in port_ids {
            let trimmed = id.trim();
            if !trimmed.is_empty() {
                self.enabled_ports.insert(trimmed.to_owned());
            }
        }
    }

    pub fn enabled_port_ids(&self) -> Vec<String> {
        self.enabled_ports.iter().cloned().collect()
    }

    pub fn set_port_enabled(
        &mut self,
        port_id: &str,
        enabled: bool,
    ) -> Result<bool, HardwarePrefsError> {
        let exists = self
            .all_descriptors()
            .iter()
            .any(|desc| desc.port_id.as_str() == port_id);
        if !exists {
            return Err(HardwarePrefsError::MidiPortNotFound(port_id.to_owned()));
        }
        if enabled {
            self.enabled_ports.insert(port_id.to_owned());
        } else {
            self.enabled_ports.remove(port_id);
        }
        Ok(enabled)
    }

    pub fn is_port_enabled(&self, port_id: &str) -> bool {
        self.enabled_ports.contains(port_id)
    }

    pub fn record_activity(
        &mut self,
        port_id: &str,
        now_ms: u64,
    ) -> Result<bool, HardwarePrefsError> {
        let exists = self
            .all_descriptors()
            .iter()
            .any(|desc| desc.port_id.as_str() == port_id);
        if !exists {
            return Err(HardwarePrefsError::MidiPortNotFound(port_id.to_owned()));
        }
        if !self.enabled_ports.contains(port_id) {
            return Ok(false);
        }
        let entry = self.activities.entry(port_id.to_owned()).or_default();
        entry.last_activity_ms = Some(now_ms);
        entry.message_count = entry.message_count.saturating_add(1);
        Ok(true)
    }

    pub fn entries(&self, now_ms: u64) -> Vec<MidiPortStatusEntry> {
        let mut out = Vec::new();
        for desc in &self.hardware_ports {
            out.push(self.build_entry(desc, MidiBackendKind::NativeHardware, now_ms));
        }
        if let Ok(virtual_ports) = self.virtual_backend.list_input_ports() {
            for desc in &virtual_ports {
                out.push(self.build_entry(desc, MidiBackendKind::VirtualLoopback, now_ms));
            }
        }
        out.sort_by(|a, b| a.port_id.cmp(&b.port_id));
        out
    }

    fn all_descriptors(&self) -> Vec<MidiPortDescriptor> {
        let mut all = self.hardware_ports.clone();
        if let Ok(virtual_ports) = self.virtual_backend.list_input_ports() {
            all.extend(virtual_ports);
        }
        all
    }

    fn build_entry(
        &self,
        desc: &MidiPortDescriptor,
        backend_kind: MidiBackendKind,
        now_ms: u64,
    ) -> MidiPortStatusEntry {
        let port_id = desc.port_id.as_str().to_owned();
        let enabled = self.enabled_ports.contains(&port_id);
        let activity = self.activities.get(&port_id);
        let last_activity_ms = activity.and_then(|a| a.last_activity_ms);
        let active_recently = enabled
            && last_activity_ms
                .is_some_and(|ts| now_ms.saturating_sub(ts) <= MIDI_ACTIVITY_HOLD_MS);
        MidiPortStatusEntry {
            port_id,
            name: desc.name.as_str().to_owned(),
            backend_kind,
            is_virtual: desc.is_virtual,
            connected: desc.connected || desc.is_virtual,
            enabled,
            active_recently,
            last_activity_ms,
            message_count: activity.map_or(0, |a| a.message_count),
        }
    }
}
