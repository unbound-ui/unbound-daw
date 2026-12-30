use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, AtomicU64, AtomicUsize, Ordering};

use super::types::{MAX_TRACK_MOD_SOURCES, MOD_TELEMETRY_SLOTS, TRACK_MACRO_SLOT_COUNT};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModTargetTelemetrySlot {
    pub target_node_idx: u8,
    pub target_param_hash: u64,
    pub base_norm: f32,
    pub modulated_norm: f32,
    pub min_swing_norm: f32,
    pub max_swing_norm: f32,
    pub active: bool,
}

impl ModTargetTelemetrySlot {
    pub const fn inactive() -> Self {
        Self {
            target_node_idx: 0,
            target_param_hash: 0,
            base_norm: 0.0,
            modulated_norm: 0.0,
            min_swing_norm: 0.0,
            max_swing_norm: 0.0,
            active: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModTelemetrySnapshot {
    pub sequence: u64,
    pub sample_frame: u64,
    pub source_count: u8,
    pub target_count: u8,
    pub source_values: [f32; MAX_TRACK_MOD_SOURCES],
    pub macro_values: [f32; TRACK_MACRO_SLOT_COUNT],
    pub targets: [ModTargetTelemetrySlot; MOD_TELEMETRY_SLOTS],
}

impl ModTelemetrySnapshot {
    pub const fn zeroed() -> Self {
        Self {
            sequence: 0,
            sample_frame: 0,
            source_count: 0,
            target_count: 0,
            source_values: [0.0; MAX_TRACK_MOD_SOURCES],
            macro_values: [0.0; TRACK_MACRO_SLOT_COUNT],
            targets: [ModTargetTelemetrySlot::inactive(); MOD_TELEMETRY_SLOTS],
        }
    }
}

struct AtomicTargetTelemetrySlot {
    target_node_idx: AtomicU8,
    target_param_hash: AtomicU64,
    base_norm_bits: AtomicU32,
    modulated_norm_bits: AtomicU32,
    min_swing_norm_bits: AtomicU32,
    max_swing_norm_bits: AtomicU32,
    active: AtomicBool,
}

impl AtomicTargetTelemetrySlot {
    fn new() -> Self {
        Self {
            target_node_idx: AtomicU8::new(0),
            target_param_hash: AtomicU64::new(0),
            base_norm_bits: AtomicU32::new(0.0_f32.to_bits()),
            modulated_norm_bits: AtomicU32::new(0.0_f32.to_bits()),
            min_swing_norm_bits: AtomicU32::new(0.0_f32.to_bits()),
            max_swing_norm_bits: AtomicU32::new(0.0_f32.to_bits()),
            active: AtomicBool::new(false),
        }
    }

    #[inline]
    fn store(&self, slot: &ModTargetTelemetrySlot) {
        self.target_node_idx
            .store(slot.target_node_idx, Ordering::Relaxed);
        self.target_param_hash
            .store(slot.target_param_hash, Ordering::Relaxed);
        self.base_norm_bits
            .store(slot.base_norm.to_bits(), Ordering::Relaxed);
        self.modulated_norm_bits
            .store(slot.modulated_norm.to_bits(), Ordering::Relaxed);
        self.min_swing_norm_bits
            .store(slot.min_swing_norm.to_bits(), Ordering::Relaxed);
        self.max_swing_norm_bits
            .store(slot.max_swing_norm.to_bits(), Ordering::Relaxed);
        self.active.store(slot.active, Ordering::Relaxed);
    }

    #[inline]
    fn load(&self) -> ModTargetTelemetrySlot {
        ModTargetTelemetrySlot {
            target_node_idx: self.target_node_idx.load(Ordering::Relaxed),
            target_param_hash: self.target_param_hash.load(Ordering::Relaxed),
            base_norm: f32::from_bits(self.base_norm_bits.load(Ordering::Relaxed)),
            modulated_norm: f32::from_bits(self.modulated_norm_bits.load(Ordering::Relaxed)),
            min_swing_norm: f32::from_bits(self.min_swing_norm_bits.load(Ordering::Relaxed)),
            max_swing_norm: f32::from_bits(self.max_swing_norm_bits.load(Ordering::Relaxed)),
            active: self.active.load(Ordering::Relaxed),
        }
    }
}

struct AtomicTelemetryBuffer {
    sequence: AtomicU64,
    sample_frame: AtomicU64,
    source_count: AtomicU8,
    target_count: AtomicU8,
    source_values_bits: [AtomicU32; MAX_TRACK_MOD_SOURCES],
    macro_values_bits: [AtomicU32; TRACK_MACRO_SLOT_COUNT],
    targets: [AtomicTargetTelemetrySlot; MOD_TELEMETRY_SLOTS],
}

impl AtomicTelemetryBuffer {
    fn new() -> Self {
        Self {
            sequence: AtomicU64::new(0),
            sample_frame: AtomicU64::new(0),
            source_count: AtomicU8::new(0),
            target_count: AtomicU8::new(0),
            source_values_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            macro_values_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            targets: std::array::from_fn(|_| AtomicTargetTelemetrySlot::new()),
        }
    }

    #[inline]
    fn store(&self, snapshot: &ModTelemetrySnapshot) {
        self.sequence.store(snapshot.sequence, Ordering::Relaxed);
        self.sample_frame
            .store(snapshot.sample_frame, Ordering::Relaxed);
        self.source_count
            .store(snapshot.source_count, Ordering::Relaxed);
        self.target_count
            .store(snapshot.target_count, Ordering::Relaxed);
        let src_count = usize::from(snapshot.source_count).min(MAX_TRACK_MOD_SOURCES);
        for idx in 0..src_count {
            self.source_values_bits[idx]
                .store(snapshot.source_values[idx].to_bits(), Ordering::Relaxed);
        }
        for slot in self.source_values_bits.iter().skip(src_count) {
            slot.store(0.0_f32.to_bits(), Ordering::Relaxed);
        }
        for idx in 0..TRACK_MACRO_SLOT_COUNT {
            self.macro_values_bits[idx]
                .store(snapshot.macro_values[idx].to_bits(), Ordering::Relaxed);
        }
        let tgt_count = usize::from(snapshot.target_count).min(MOD_TELEMETRY_SLOTS);
        for idx in 0..tgt_count {
            self.targets[idx].store(&snapshot.targets[idx]);
        }
        for slot in self.targets.iter().skip(tgt_count) {
            slot.active.store(false, Ordering::Relaxed);
        }
    }

    #[inline]
    fn load(&self) -> ModTelemetrySnapshot {
        let mut out = ModTelemetrySnapshot::zeroed();
        out.sequence = self.sequence.load(Ordering::Relaxed);
        out.sample_frame = self.sample_frame.load(Ordering::Relaxed);
        out.source_count = self.source_count.load(Ordering::Relaxed);
        out.target_count = self.target_count.load(Ordering::Relaxed);
        let src_count = usize::from(out.source_count).min(MAX_TRACK_MOD_SOURCES);
        for idx in 0..src_count {
            out.source_values[idx] =
                f32::from_bits(self.source_values_bits[idx].load(Ordering::Relaxed));
        }
        for idx in 0..TRACK_MACRO_SLOT_COUNT {
            out.macro_values[idx] =
                f32::from_bits(self.macro_values_bits[idx].load(Ordering::Relaxed));
        }
        let tgt_count = usize::from(out.target_count).min(MOD_TELEMETRY_SLOTS);
        for idx in 0..tgt_count {
            out.targets[idx] = self.targets[idx].load();
        }
        out
    }
}

const DIRTY_BIT: usize = 0b100;
const INDEX_MASK: usize = 0b011;

struct TripleBufferShared {
    buffers: [AtomicTelemetryBuffer; 3],
    middle_state: AtomicUsize,
}

impl TripleBufferShared {
    fn new() -> Self {
        Self {
            buffers: [
                AtomicTelemetryBuffer::new(),
                AtomicTelemetryBuffer::new(),
                AtomicTelemetryBuffer::new(),
            ],
            middle_state: AtomicUsize::new(1),
        }
    }
}

pub struct ModTelemetryProducer {
    shared: Arc<TripleBufferShared>,
    write_idx: usize,
}

pub struct ModTelemetryConsumer {
    shared: Arc<TripleBufferShared>,
    read_idx: usize,
}

pub struct ModTelemetryTripleBuffer;

impl ModTelemetryTripleBuffer {
    pub fn split() -> (ModTelemetryProducer, ModTelemetryConsumer) {
        let shared = Arc::new(TripleBufferShared::new());
        let producer = ModTelemetryProducer {
            shared: Arc::clone(&shared),
            write_idx: 0,
        };
        let consumer = ModTelemetryConsumer {
            shared,
            read_idx: 2,
        };
        (producer, consumer)
    }
}

impl ModTelemetryProducer {
    #[inline]
    pub fn publish(&mut self, snapshot: &ModTelemetrySnapshot) {
        self.shared.buffers[self.write_idx].store(snapshot);
        let prev = self
            .shared
            .middle_state
            .swap(self.write_idx | DIRTY_BIT, Ordering::AcqRel);
        self.write_idx = prev & INDEX_MASK;
    }
}

impl ModTelemetryConsumer {
    #[inline]
    pub fn read_latest(&mut self) -> ModTelemetrySnapshot {
        let current_middle = self.shared.middle_state.load(Ordering::Acquire);
        if (current_middle & DIRTY_BIT) != 0 {
            let prev = self
                .shared
                .middle_state
                .swap(self.read_idx, Ordering::AcqRel);
            self.read_idx = prev & INDEX_MASK;
        }
        self.shared.buffers[self.read_idx].load()
    }
}
