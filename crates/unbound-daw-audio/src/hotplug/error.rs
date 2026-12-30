use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum StreamFaultClass {
    TransientXrun = 1,
    DeviceDisconnected = 2,
    StreamInvalidated = 3,
    DeviceRerouted = 4,
    PermissionOrConfig = 5,
    BackendFatal = 6,
}

impl StreamFaultClass {
    pub const fn requires_recovery(self) -> bool {
        matches!(
            self,
            Self::DeviceDisconnected | Self::StreamInvalidated | Self::BackendFatal
        )
    }

    pub const fn is_transient(self) -> bool {
        matches!(self, Self::TransientXrun | Self::DeviceRerouted)
    }

    const fn from_u8(raw: u8) -> Option<Self> {
        match raw {
            1 => Some(Self::TransientXrun),
            2 => Some(Self::DeviceDisconnected),
            3 => Some(Self::StreamInvalidated),
            4 => Some(Self::DeviceRerouted),
            5 => Some(Self::PermissionOrConfig),
            6 => Some(Self::BackendFatal),
            _ => None,
        }
    }
}

#[derive(Debug, Default)]
pub struct StreamErrorSignal {
    pending_xruns: AtomicU64,
    fault_code: AtomicU8,
    fatal_disconnected: AtomicBool,
    rerouted: AtomicBool,
    callback_heartbeats: AtomicU64,
}

impl StreamErrorSignal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_callback_heartbeat(&self) {
        self.callback_heartbeats.fetch_add(1, Ordering::Release);
    }

    pub fn callback_heartbeats(&self) -> u64 {
        self.callback_heartbeats.load(Ordering::Acquire)
    }

    pub fn record_fault(&self, fault: StreamFaultClass) {
        match fault {
            StreamFaultClass::TransientXrun => {
                self.pending_xruns.fetch_add(1, Ordering::AcqRel);
            }
            StreamFaultClass::DeviceRerouted => {
                self.rerouted.store(true, Ordering::Release);
                let _ = self.fault_code.compare_exchange(
                    0,
                    fault as u8,
                    Ordering::AcqRel,
                    Ordering::Acquire,
                );
            }
            StreamFaultClass::DeviceDisconnected
            | StreamFaultClass::StreamInvalidated
            | StreamFaultClass::PermissionOrConfig
            | StreamFaultClass::BackendFatal => {
                self.fault_code.store(fault as u8, Ordering::Release);
                if fault.requires_recovery() {
                    self.fatal_disconnected.store(true, Ordering::Release);
                }
            }
        }
    }

    pub fn take_pending_xruns(&self) -> u64 {
        self.pending_xruns.swap(0, Ordering::AcqRel)
    }

    pub fn pending_xruns(&self) -> u64 {
        self.pending_xruns.load(Ordering::Acquire)
    }

    pub fn last_fault(&self) -> Option<StreamFaultClass> {
        StreamFaultClass::from_u8(self.fault_code.load(Ordering::Acquire))
    }

    pub fn take_fault(&self) -> Option<StreamFaultClass> {
        StreamFaultClass::from_u8(self.fault_code.swap(0, Ordering::AcqRel))
    }

    pub fn is_disconnected(&self) -> bool {
        self.fatal_disconnected.load(Ordering::Acquire)
    }

    pub fn take_rerouted(&self) -> bool {
        self.rerouted.swap(false, Ordering::AcqRel)
    }

    pub fn reset(&self) {
        self.pending_xruns.store(0, Ordering::Release);
        self.fault_code.store(0, Ordering::Release);
        self.fatal_disconnected.store(false, Ordering::Release);
        self.rerouted.store(false, Ordering::Release);
        self.callback_heartbeats.store(0, Ordering::Release);
    }
}
