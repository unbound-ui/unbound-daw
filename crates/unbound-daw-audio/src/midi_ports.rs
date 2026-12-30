use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use thiserror::Error;
use unbound_daw_core::audio_record::MidiHotplugEvent;
use unbound_daw_core::midi_record::MidiPortDescriptor;
use unbound_daw_core::patch::NonEmptyString;

use crate::midi_input::{MidiInputEvent, MidiInputProducer};

pub const DEFAULT_VIRTUAL_MIDI_PORT_ID: &str = "virtual:loopback-0";
pub const DEFAULT_VIRTUAL_MIDI_PORT_NAME: &str = "Virtual MIDI Loopback 1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MidiBackendKind {
    VirtualLoopback,
    NativeHardware,
}

#[derive(Debug, Error)]
pub enum MidiPortError {
    #[error("midi input port '{0}' not found")]
    PortNotFound(String),
    #[error("midi input port '{0}' is already open")]
    AlreadyOpen(String),
    #[error("invalid midi port id or name: {0}")]
    InvalidDescriptor(String),
    #[error("failed to initialize midi backend: {0}")]
    BackendInit(String),
    #[error("failed to open midi input port '{port_id}': {reason}")]
    OpenFailed { port_id: String, reason: String },
}

pub trait MidiInputPort: Send {
    fn descriptor(&self) -> &MidiPortDescriptor;
    fn is_connected(&self) -> bool;
    fn dropped_queue_full(&self) -> u64;
    fn close(self: Box<Self>);
}

pub trait MidiPortBackend {
    fn backend_kind(&self) -> MidiBackendKind;
    fn list_input_ports(&self) -> Result<Vec<MidiPortDescriptor>, MidiPortError>;
    fn open_input_port(
        &mut self,
        port_id: &str,
        producer: MidiInputProducer,
    ) -> Result<Box<dyn MidiInputPort>, MidiPortError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MidiPortDelta {
    pub added: Vec<MidiPortDescriptor>,
    pub removed: Vec<MidiPortDescriptor>,
    pub current: Vec<MidiPortDescriptor>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiHotplugDisposition {
    NoChange,
    ActiveDisconnectedNeedsAllNotesOff { port: MidiPortDescriptor },
    PreferredReconnected { port: MidiPortDescriptor },
    TopologyChanged,
}

#[derive(Debug, Clone, Default)]
pub struct MidiPortWatcher {
    known: BTreeMap<String, MidiPortDescriptor>,
    preferred_port_id: Option<String>,
    awaiting_reconnect: bool,
}

impl MidiPortWatcher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_preferred_port(&mut self, port_id: Option<String>) {
        self.preferred_port_id = port_id;
        self.awaiting_reconnect = false;
    }

    pub fn preferred_port_id(&self) -> Option<&str> {
        self.preferred_port_id.as_deref()
    }

    pub fn is_awaiting_reconnect(&self) -> bool {
        self.awaiting_reconnect
    }

    pub fn poll_hotplug_with_recovery(
        &mut self,
        backend: &dyn MidiPortBackend,
        active_port_id: Option<&str>,
    ) -> Result<(Vec<MidiHotplugEvent>, MidiHotplugDisposition), MidiPortError> {
        let events = self.poll_hotplug_events(backend, active_port_id)?;
        if events.is_empty() {
            return Ok((events, MidiHotplugDisposition::NoChange));
        }

        for event in &events {
            if let MidiHotplugEvent::Disconnected {
                port,
                was_active: true,
            } = event
            {
                if self.preferred_port_id.is_none() {
                    self.preferred_port_id = Some(port.port_id.as_str().to_owned());
                }
                self.awaiting_reconnect = true;
                return Ok((
                    events.clone(),
                    MidiHotplugDisposition::ActiveDisconnectedNeedsAllNotesOff {
                        port: port.clone(),
                    },
                ));
            }
        }

        if self.awaiting_reconnect
            && let Some(preferred) = self.preferred_port_id.as_deref()
        {
            for event in &events {
                if let MidiHotplugEvent::Connected { port } = event
                    && port.port_id.as_str() == preferred
                {
                    self.awaiting_reconnect = false;
                    return Ok((
                        events.clone(),
                        MidiHotplugDisposition::PreferredReconnected { port: port.clone() },
                    ));
                }
            }
        }

        Ok((events, MidiHotplugDisposition::TopologyChanged))
    }

    pub fn poll_diff(
        &mut self,
        backend: &dyn MidiPortBackend,
    ) -> Result<MidiPortDelta, MidiPortError> {
        let mut current = backend.list_input_ports()?;
        current.sort_by(|a, b| a.port_id.as_str().cmp(b.port_id.as_str()));

        let mut next_map: BTreeMap<String, MidiPortDescriptor> = BTreeMap::new();
        for desc in &current {
            next_map.insert(desc.port_id.as_str().to_owned(), desc.clone());
        }

        let mut added = Vec::new();
        for (id, desc) in &next_map {
            if !self.known.contains_key(id) {
                added.push(desc.clone());
            }
        }

        let mut removed = Vec::new();
        for (id, desc) in &self.known {
            if !next_map.contains_key(id) {
                removed.push(desc.clone());
            }
        }

        self.known = next_map;
        Ok(MidiPortDelta {
            added,
            removed,
            current,
        })
    }

    pub fn poll_hotplug_events(
        &mut self,
        backend: &dyn MidiPortBackend,
        active_port_id: Option<&str>,
    ) -> Result<Vec<MidiHotplugEvent>, MidiPortError> {
        let delta = self.poll_diff(backend)?;
        let mut events = Vec::with_capacity(delta.removed.len() + delta.added.len());
        for port in delta.removed {
            let was_active = active_port_id == Some(port.port_id.as_str());
            events.push(MidiHotplugEvent::Disconnected { port, was_active });
        }
        for port in delta.added {
            events.push(MidiHotplugEvent::Connected { port });
        }
        Ok(events)
    }

    pub fn current_ports(&self) -> Vec<MidiPortDescriptor> {
        self.known.values().cloned().collect()
    }
}

struct VirtualPortSlot {
    descriptor: MidiPortDescriptor,
    present: AtomicBool,
    connected: AtomicBool,
    dropped_queue_full: AtomicU64,
    producer: Mutex<Option<MidiInputProducer>>,
}

#[derive(Clone)]
pub struct VirtualMidiInjectHandle {
    slot: Arc<VirtualPortSlot>,
}

impl VirtualMidiInjectHandle {
    pub fn port_id(&self) -> &str {
        self.slot.descriptor.port_id.as_str()
    }

    pub fn is_connected(&self) -> bool {
        self.slot.present.load(Ordering::Acquire) && self.slot.connected.load(Ordering::Acquire)
    }

    pub fn dropped_queue_full(&self) -> u64 {
        self.slot.dropped_queue_full.load(Ordering::Acquire)
    }

    pub fn inject_event(&self, event: MidiInputEvent) -> bool {
        if !self.is_connected() {
            return false;
        }
        let Ok(mut guard) = self.slot.producer.lock() else {
            return false;
        };
        let Some(tx) = guard.as_mut() else {
            return false;
        };
        if tx.push(event).is_ok() {
            true
        } else {
            self.slot.dropped_queue_full.fetch_add(1, Ordering::AcqRel);
            false
        }
    }

    pub fn inject_short_bytes(&self, bytes: [u8; 3], sample_offset: u32) -> bool {
        let Some(event) = MidiInputEvent::from_short_bytes(bytes, sample_offset) else {
            return false;
        };
        self.inject_event(event)
    }
}

pub struct VirtualMidiInputPort {
    descriptor: MidiPortDescriptor,
    slot: Arc<VirtualPortSlot>,
}

impl MidiInputPort for VirtualMidiInputPort {
    fn descriptor(&self) -> &MidiPortDescriptor {
        &self.descriptor
    }

    fn is_connected(&self) -> bool {
        self.slot.present.load(Ordering::Acquire) && self.slot.connected.load(Ordering::Acquire)
    }

    fn dropped_queue_full(&self) -> u64 {
        self.slot.dropped_queue_full.load(Ordering::Acquire)
    }

    fn close(self: Box<Self>) {
        self.slot.connected.store(false, Ordering::Release);
        if let Ok(mut guard) = self.slot.producer.lock() {
            *guard = None;
        }
    }
}

impl Drop for VirtualMidiInputPort {
    fn drop(&mut self) {
        self.slot.connected.store(false, Ordering::Release);
        if let Ok(mut guard) = self.slot.producer.lock() {
            *guard = None;
        }
    }
}

pub struct VirtualLoopbackMidiBackend {
    ports: BTreeMap<String, Arc<VirtualPortSlot>>,
}

impl Default for VirtualLoopbackMidiBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl VirtualLoopbackMidiBackend {
    pub fn new() -> Self {
        let mut backend = Self {
            ports: BTreeMap::new(),
        };
        let _ = backend.register_port(DEFAULT_VIRTUAL_MIDI_PORT_ID, DEFAULT_VIRTUAL_MIDI_PORT_NAME);
        backend
    }

    pub fn empty() -> Self {
        Self {
            ports: BTreeMap::new(),
        }
    }

    pub fn register_port(
        &mut self,
        port_id: &str,
        name: &str,
    ) -> Result<VirtualMidiInjectHandle, MidiPortError> {
        let id = NonEmptyString::new(port_id)
            .map_err(|e| MidiPortError::InvalidDescriptor(e.to_string()))?;
        let display = NonEmptyString::new(name)
            .map_err(|e| MidiPortError::InvalidDescriptor(e.to_string()))?;
        let descriptor = MidiPortDescriptor {
            port_id: id,
            name: display,
            is_virtual: true,
            connected: false,
        };
        let slot = Arc::new(VirtualPortSlot {
            descriptor,
            present: AtomicBool::new(true),
            connected: AtomicBool::new(false),
            dropped_queue_full: AtomicU64::new(0),
            producer: Mutex::new(None),
        });
        self.ports
            .insert(port_id.trim().to_owned(), Arc::clone(&slot));
        Ok(VirtualMidiInjectHandle { slot })
    }

    pub fn remove_port(&mut self, port_id: &str) -> bool {
        let Some(slot) = self.ports.remove(port_id) else {
            return false;
        };
        slot.present.store(false, Ordering::Release);
        slot.connected.store(false, Ordering::Release);
        if let Ok(mut guard) = slot.producer.lock() {
            *guard = None;
        }
        true
    }

    pub fn inject_handle(&self, port_id: &str) -> Option<VirtualMidiInjectHandle> {
        self.ports.get(port_id).map(|slot| VirtualMidiInjectHandle {
            slot: Arc::clone(slot),
        })
    }

    pub fn default_inject_handle(&self) -> Option<VirtualMidiInjectHandle> {
        self.inject_handle(DEFAULT_VIRTUAL_MIDI_PORT_ID)
    }
}

impl MidiPortBackend for VirtualLoopbackMidiBackend {
    fn backend_kind(&self) -> MidiBackendKind {
        MidiBackendKind::VirtualLoopback
    }

    fn list_input_ports(&self) -> Result<Vec<MidiPortDescriptor>, MidiPortError> {
        let mut out = Vec::with_capacity(self.ports.len());
        for slot in self.ports.values() {
            let mut desc = slot.descriptor.clone();
            desc.connected =
                slot.present.load(Ordering::Acquire) && slot.connected.load(Ordering::Acquire);
            out.push(desc);
        }
        Ok(out)
    }

    fn open_input_port(
        &mut self,
        port_id: &str,
        producer: MidiInputProducer,
    ) -> Result<Box<dyn MidiInputPort>, MidiPortError> {
        let slot = self
            .ports
            .get(port_id)
            .ok_or_else(|| MidiPortError::PortNotFound(port_id.to_owned()))?;
        let mut guard = slot
            .producer
            .lock()
            .map_err(|_| MidiPortError::OpenFailed {
                port_id: port_id.to_owned(),
                reason: "virtual port lock poisoned".to_owned(),
            })?;
        if guard.is_some() {
            return Err(MidiPortError::AlreadyOpen(port_id.to_owned()));
        }
        *guard = Some(producer);
        slot.connected.store(true, Ordering::Release);
        let mut desc = slot.descriptor.clone();
        desc.connected = true;
        Ok(Box::new(VirtualMidiInputPort {
            descriptor: desc,
            slot: Arc::clone(slot),
        }))
    }
}
