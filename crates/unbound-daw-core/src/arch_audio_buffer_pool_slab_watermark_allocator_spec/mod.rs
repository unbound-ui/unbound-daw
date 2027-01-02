use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PoolError {
    InvalidBlockFrames {
        frames: usize,
    },
    InvalidChannelCount {
        channels: usize,
    },
    InvalidTierCapacity {
        initial: usize,
        low_watermark: usize,
        high_watermark: usize,
        max_slots: usize,
        replenish_batch: usize,
    },
    DuplicateTier {
        block_frames: usize,
        channels: usize,
    },
    TierNotFound {
        block_frames: usize,
        channels: usize,
    },
    PoolExhausted {
        block_frames: usize,
        channels: usize,
    },
    InvalidLease {
        lease_id: u64,
    },
    DoubleReturn {
        lease_id: u64,
        slot_index: usize,
    },
    LeaseTierMismatch {
        lease_id: u64,
        expected_block_frames: usize,
        expected_channels: usize,
        actual_block_frames: usize,
        actual_channels: usize,
    },
    SlotEpochMismatch {
        lease_id: u64,
        expected_epoch: u64,
        actual_epoch: u64,
    },
    PoolBusy,
    ReplenishExceedsCap {
        block_frames: usize,
        channels: usize,
        requested: usize,
        available_headroom: usize,
    },
    SampleSliceOverflow,
    InvalidSampleWrite {
        channel: usize,
        channels: usize,
        frame_len: usize,
        expected_frames: usize,
    },
    InvalidTicket {
        ticket_id: u64,
    },
}

impl fmt::Display for PoolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidBlockFrames { frames } => {
                write!(f, "无效的音频块帧数: {frames}")
            }
            Self::InvalidChannelCount { channels } => {
                write!(f, "无效的声道数: {channels}")
            }
            Self::InvalidTierCapacity {
                initial,
                low_watermark,
                high_watermark,
                max_slots,
                replenish_batch,
            } => {
                write!(
                    f,
                    "无效的分级缓冲池容量或水位配置: 初始={initial}, 低水位={low_watermark}, 高水位={high_watermark}, 上限={max_slots}, 补货批大小={replenish_batch}"
                )
            }
            Self::DuplicateTier {
                block_frames,
                channels,
            } => {
                write!(
                    f,
                    "重复的缓冲池分级规格: 块帧数={block_frames}, 声道数={channels}"
                )
            }
            Self::TierNotFound {
                block_frames,
                channels,
            } => {
                write!(
                    f,
                    "未找到匹配的缓冲池分级: 块帧数={block_frames}, 声道数={channels}"
                )
            }
            Self::PoolExhausted {
                block_frames,
                channels,
            } => {
                write!(
                    f,
                    "实时缓冲池已耗尽且禁止在音频线程动态分配: 块帧数={block_frames}, 声道数={channels}"
                )
            }
            Self::InvalidLease { lease_id } => {
                write!(f, "无效的缓冲租约标识: {lease_id}")
            }
            Self::DoubleReturn {
                lease_id,
                slot_index,
            } => {
                write!(
                    f,
                    "检测到重复归还同一缓冲槽位: 租约={lease_id}, 槽位={slot_index}"
                )
            }
            Self::LeaseTierMismatch {
                lease_id,
                expected_block_frames,
                expected_channels,
                actual_block_frames,
                actual_channels,
            } => {
                write!(
                    f,
                    "归还租约与目标分级规格不匹配: 租约={lease_id}, 期望={expected_block_frames}x{expected_channels}, 实际={actual_block_frames}x{actual_channels}"
                )
            }
            Self::SlotEpochMismatch {
                lease_id,
                expected_epoch,
                actual_epoch,
            } => {
                write!(
                    f,
                    "租约代数不匹配，疑似陈旧句柄: 租约={lease_id}, 期望={expected_epoch}, 实际={actual_epoch}"
                )
            }
            Self::PoolBusy => write!(f, "缓冲池状态忙，实时路径禁止阻塞等待"),
            Self::ReplenishExceedsCap {
                block_frames,
                channels,
                requested,
                available_headroom,
            } => {
                write!(
                    f,
                    "补货数量超过分级最大容量上限: 分级={block_frames}x{channels}, 请求={requested}, 剩余容量={available_headroom}"
                )
            }
            Self::SampleSliceOverflow => write!(f, "音频样本缓冲区尺寸计算溢出"),
            Self::InvalidSampleWrite {
                channel,
                channels,
                frame_len,
                expected_frames,
            } => {
                write!(
                    f,
                    "写入样本参数不匹配: 声道={channel}/{channels}, 帧长={frame_len}, 期望帧数={expected_frames}"
                )
            }
            Self::InvalidTicket { ticket_id } => {
                write!(f, "无效的后台补货票据: {ticket_id}")
            }
        }
    }
}

impl Error for PoolError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct SlabTierKey {
    pub block_frames: usize,
    pub channels: usize,
}

impl SlabTierKey {
    pub fn new(block_frames: usize, channels: usize) -> Result<Self, PoolError> {
        if block_frames == 0 || block_frames > 16384 {
            return Err(PoolError::InvalidBlockFrames {
                frames: block_frames,
            });
        }
        if channels == 0 || channels > 64 {
            return Err(PoolError::InvalidChannelCount { channels });
        }
        Ok(Self {
            block_frames,
            channels,
        })
    }

    pub fn samples_per_buffer(&self) -> Result<usize, PoolError> {
        self.block_frames
            .checked_mul(self.channels)
            .ok_or(PoolError::SampleSliceOverflow)
    }

    pub fn bytes_per_buffer(&self) -> Result<usize, PoolError> {
        let samples = self.samples_per_buffer()?;
        samples
            .checked_mul(core::mem::size_of::<f32>())
            .ok_or(PoolError::SampleSliceOverflow)
    }

    pub fn matches_request(&self, min_frames: usize, min_channels: usize) -> bool {
        self.block_frames >= min_frames && self.channels >= min_channels
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkPolicy {
    pub initial_slots: usize,
    pub low_watermark: usize,
    pub high_watermark: usize,
    pub max_slots: usize,
    pub replenish_batch: usize,
}

impl WatermarkPolicy {
    pub fn new(
        initial_slots: usize,
        low_watermark: usize,
        high_watermark: usize,
        max_slots: usize,
        replenish_batch: usize,
    ) -> Result<Self, PoolError> {
        if initial_slots == 0
            || max_slots == 0
            || initial_slots > max_slots
            || low_watermark > high_watermark
            || high_watermark > max_slots
            || replenish_batch == 0
            || replenish_batch > max_slots
        {
            return Err(PoolError::InvalidTierCapacity {
                initial: initial_slots,
                low_watermark,
                high_watermark,
                max_slots,
                replenish_batch,
            });
        }
        Ok(Self {
            initial_slots,
            low_watermark,
            high_watermark,
            max_slots,
            replenish_batch,
        })
    }

    pub fn needs_replenish(&self, free_slots: usize) -> bool {
        free_slots <= self.low_watermark
    }

    pub fn target_replenish_count(&self, free_slots: usize, total_slots: usize) -> usize {
        if total_slots >= self.max_slots {
            return 0;
        }
        let headroom = self.max_slots - total_slots;
        let deficit = self.high_watermark.saturating_sub(free_slots);
        let desired = deficit.max(self.replenish_batch);
        desired.min(headroom)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlabTierConfig {
    pub key: SlabTierKey,
    pub policy: WatermarkPolicy,
    pub tag: String,
}

impl SlabTierConfig {
    pub fn new(key: SlabTierKey, policy: WatermarkPolicy, tag: impl Into<String>) -> Self {
        Self {
            key,
            policy,
            tag: tag.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplenishReason {
    LowWatermark,
    Exhaustion,
    ManualWarmup,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplenishTicket {
    pub ticket_id: u64,
    pub tier: SlabTierKey,
    pub requested_slots: usize,
    pub free_at_trigger: usize,
    pub total_at_trigger: usize,
    pub reason: ReplenishReason,
    pub timestamp_tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AudioBufferLease {
    pub lease_id: u64,
    pub tier: SlabTierKey,
    pub slot_index: usize,
    pub slot_epoch: u64,
    pub acquired_tick: u64,
    pub owner_tag: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotState {
    Free,
    Borrowed {
        lease_id: u64,
        acquired_tick: u64,
        owner_tag: u32,
    },
}

#[derive(Debug, Clone)]
struct SlabSlot {
    index: usize,
    epoch: u64,
    state: SlotState,
    samples: Vec<f32>,
    borrow_count: u64,
    return_count: u64,
}

impl SlabSlot {
    fn new(index: usize, sample_len: usize) -> Self {
        Self {
            index,
            epoch: 1,
            state: SlotState::Free,
            samples: vec![0.0_f32; sample_len],
            borrow_count: 0,
            return_count: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TierMetrics {
    pub total_slots: usize,
    pub free_slots: usize,
    pub active_leases: usize,
    pub borrow_hits: u64,
    pub borrow_misses: u64,
    pub return_ok: u64,
    pub double_returns_blocked: u64,
    pub stale_epoch_blocked: u64,
    pub replenish_triggers: u64,
    pub replenish_slots_added: u64,
    pub rt_allocations: u64,
    pub peak_active_leases: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakEntry {
    pub lease_id: u64,
    pub tier: SlabTierKey,
    pub slot_index: usize,
    pub slot_epoch: u64,
    pub acquired_tick: u64,
    pub age_ticks: u64,
    pub owner_tag: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakAuditReport {
    pub audit_tick: u64,
    pub max_lease_age_ticks: u64,
    pub total_active_leases: usize,
    pub total_leaked_leases: usize,
    pub leaks_by_tier: BTreeMap<SlabTierKey, usize>,
    pub entries: Vec<LeakEntry>,
    pub double_returns_blocked: u64,
    pub stale_epoch_blocked: u64,
}

impl LeakAuditReport {
    pub fn has_leaks(&self) -> bool {
        self.total_leaked_leases > 0
    }
}

#[derive(Debug, Clone)]
pub struct SlabTier {
    config: SlabTierConfig,
    sample_len: usize,
    slots: Vec<SlabSlot>,
    free_stack: Vec<usize>,
    metrics: TierMetrics,
    pending_ticket_id: Option<u64>,
}

impl SlabTier {
    pub fn new(config: SlabTierConfig) -> Result<Self, PoolError> {
        let sample_len = config.key.samples_per_buffer()?;
        let initial = config.policy.initial_slots;
        let mut slots = Vec::with_capacity(initial);
        let mut free_stack = Vec::with_capacity(initial);
        for index in 0..initial {
            slots.push(SlabSlot::new(index, sample_len));
        }
        for index in (0..initial).rev() {
            free_stack.push(index);
        }
        let metrics = TierMetrics {
            total_slots: initial,
            free_slots: initial,
            ..TierMetrics::default()
        };
        Ok(Self {
            config,
            sample_len,
            slots,
            free_stack,
            metrics,
            pending_ticket_id: None,
        })
    }

    pub fn key(&self) -> SlabTierKey {
        self.config.key
    }

    pub fn policy(&self) -> WatermarkPolicy {
        self.config.policy
    }

    pub fn tag(&self) -> &str {
        &self.config.tag
    }

    pub fn metrics(&self) -> &TierMetrics {
        &self.metrics
    }

    fn borrow_zero_alloc(
        &mut self,
        lease_id: u64,
        tick: u64,
        owner_tag: u32,
    ) -> Result<AudioBufferLease, PoolError> {
        let Some(slot_index) = self.free_stack.pop() else {
            self.metrics.borrow_misses = self.metrics.borrow_misses.saturating_add(1);
            return Err(PoolError::PoolExhausted {
                block_frames: self.config.key.block_frames,
                channels: self.config.key.channels,
            });
        };
        let slot = match self.slots.get_mut(slot_index) {
            Some(s) => s,
            None => {
                self.metrics.borrow_misses = self.metrics.borrow_misses.saturating_add(1);
                return Err(PoolError::PoolExhausted {
                    block_frames: self.config.key.block_frames,
                    channels: self.config.key.channels,
                });
            }
        };
        slot.state = SlotState::Borrowed {
            lease_id,
            acquired_tick: tick,
            owner_tag,
        };
        slot.borrow_count = slot.borrow_count.saturating_add(1);
        self.metrics.free_slots = self.free_stack.len();
        self.metrics.active_leases = self.metrics.active_leases.saturating_add(1);
        self.metrics.borrow_hits = self.metrics.borrow_hits.saturating_add(1);
        if self.metrics.active_leases > self.metrics.peak_active_leases {
            self.metrics.peak_active_leases = self.metrics.active_leases;
        }
        Ok(AudioBufferLease {
            lease_id,
            tier: self.config.key,
            slot_index: slot.index,
            slot_epoch: slot.epoch,
            acquired_tick: tick,
            owner_tag,
        })
    }

    fn return_lease(&mut self, lease: AudioBufferLease) -> Result<(), PoolError> {
        if lease.tier != self.config.key {
            return Err(PoolError::LeaseTierMismatch {
                lease_id: lease.lease_id,
                expected_block_frames: self.config.key.block_frames,
                expected_channels: self.config.key.channels,
                actual_block_frames: lease.tier.block_frames,
                actual_channels: lease.tier.channels,
            });
        }
        let slot = self
            .slots
            .get_mut(lease.slot_index)
            .ok_or(PoolError::InvalidLease {
                lease_id: lease.lease_id,
            })?;
        match slot.state {
            SlotState::Free => {
                self.metrics.double_returns_blocked =
                    self.metrics.double_returns_blocked.saturating_add(1);
                return Err(PoolError::DoubleReturn {
                    lease_id: lease.lease_id,
                    slot_index: lease.slot_index,
                });
            }
            SlotState::Borrowed { lease_id, .. } => {
                if slot.epoch != lease.slot_epoch {
                    self.metrics.stale_epoch_blocked =
                        self.metrics.stale_epoch_blocked.saturating_add(1);
                    return Err(PoolError::SlotEpochMismatch {
                        lease_id: lease.lease_id,
                        expected_epoch: slot.epoch,
                        actual_epoch: lease.slot_epoch,
                    });
                }
                if lease_id != lease.lease_id {
                    self.metrics.stale_epoch_blocked =
                        self.metrics.stale_epoch_blocked.saturating_add(1);
                    return Err(PoolError::InvalidLease {
                        lease_id: lease.lease_id,
                    });
                }
            }
        }
        for sample in slot.samples.iter_mut() {
            *sample = 0.0_f32;
        }
        slot.state = SlotState::Free;
        slot.epoch = slot.epoch.saturating_add(1);
        slot.return_count = slot.return_count.saturating_add(1);
        self.free_stack.push(slot.index);
        self.metrics.free_slots = self.free_stack.len();
        self.metrics.active_leases = self.metrics.active_leases.saturating_sub(1);
        self.metrics.return_ok = self.metrics.return_ok.saturating_add(1);
        Ok(())
    }

    fn slot_samples(&self, lease: AudioBufferLease) -> Result<&[f32], PoolError> {
        let slot = self
            .slots
            .get(lease.slot_index)
            .ok_or(PoolError::InvalidLease {
                lease_id: lease.lease_id,
            })?;
        match slot.state {
            SlotState::Borrowed { lease_id, .. }
                if lease_id == lease.lease_id && slot.epoch == lease.slot_epoch =>
            {
                Ok(slot.samples.as_slice())
            }
            _ => Err(PoolError::InvalidLease {
                lease_id: lease.lease_id,
            }),
        }
    }

    fn slot_samples_mut(&mut self, lease: AudioBufferLease) -> Result<&mut [f32], PoolError> {
        let slot = self
            .slots
            .get_mut(lease.slot_index)
            .ok_or(PoolError::InvalidLease {
                lease_id: lease.lease_id,
            })?;
        match slot.state {
            SlotState::Borrowed { lease_id, .. }
                if lease_id == lease.lease_id && slot.epoch == lease.slot_epoch =>
            {
                Ok(slot.samples.as_mut_slice())
            }
            _ => Err(PoolError::InvalidLease {
                lease_id: lease.lease_id,
            }),
        }
    }

    fn maybe_build_replenish_ticket(
        &mut self,
        next_ticket_id: u64,
        tick: u64,
        reason: ReplenishReason,
    ) -> Option<ReplenishTicket> {
        if self.pending_ticket_id.is_some() {
            return None;
        }
        let free = self.free_stack.len();
        let total = self.slots.len();
        if reason == ReplenishReason::LowWatermark && !self.config.policy.needs_replenish(free) {
            return None;
        }
        let requested = self.config.policy.target_replenish_count(free, total);
        if requested == 0 {
            return None;
        }
        self.pending_ticket_id = Some(next_ticket_id);
        self.metrics.replenish_triggers = self.metrics.replenish_triggers.saturating_add(1);
        Some(ReplenishTicket {
            ticket_id: next_ticket_id,
            tier: self.config.key,
            requested_slots: requested,
            free_at_trigger: free,
            total_at_trigger: total,
            reason,
            timestamp_tick: tick,
        })
    }

    fn apply_replenish(&mut self, additional_slots: usize) -> Result<usize, PoolError> {
        let total = self.slots.len();
        let headroom = self.config.policy.max_slots.saturating_sub(total);
        if additional_slots > headroom {
            return Err(PoolError::ReplenishExceedsCap {
                block_frames: self.config.key.block_frames,
                channels: self.config.key.channels,
                requested: additional_slots,
                available_headroom: headroom,
            });
        }
        for offset in 0..additional_slots {
            let index = total + offset;
            self.slots.push(SlabSlot::new(index, self.sample_len));
            self.free_stack.push(index);
        }
        self.pending_ticket_id = None;
        self.metrics.total_slots = self.slots.len();
        self.metrics.free_slots = self.free_stack.len();
        self.metrics.replenish_slots_added = self
            .metrics
            .replenish_slots_added
            .saturating_add(additional_slots as u64);
        Ok(additional_slots)
    }

    fn audit_leaks(&self, now_tick: u64, max_age_ticks: u64) -> Vec<LeakEntry> {
        let mut entries = Vec::new();
        for slot in &self.slots {
            if let SlotState::Borrowed {
                lease_id,
                acquired_tick,
                owner_tag,
            } = slot.state
            {
                let age = now_tick.saturating_sub(acquired_tick);
                if age >= max_age_ticks {
                    entries.push(LeakEntry {
                        lease_id,
                        tier: self.config.key,
                        slot_index: slot.index,
                        slot_epoch: slot.epoch,
                        acquired_tick,
                        age_ticks: age,
                        owner_tag,
                    });
                }
            }
        }
        entries
    }
}

#[derive(Debug, Clone)]
pub struct TieredAudioBufferPool {
    tiers: BTreeMap<SlabTierKey, SlabTier>,
    active_leases: BTreeMap<u64, AudioBufferLease>,
    returned_leases: BTreeSet<u64>,
    pending_tickets: Vec<ReplenishTicket>,
    next_lease_id: u64,
    next_ticket_id: u64,
    current_tick: u64,
    locked_for_audit: bool,
}

impl Default for TieredAudioBufferPool {
    fn default() -> Self {
        Self::new()
    }
}

impl TieredAudioBufferPool {
    pub fn new() -> Self {
        Self {
            tiers: BTreeMap::new(),
            active_leases: BTreeMap::new(),
            returned_leases: BTreeSet::new(),
            pending_tickets: Vec::new(),
            next_lease_id: 1,
            next_ticket_id: 1,
            current_tick: 0,
            locked_for_audit: false,
        }
    }

    pub fn with_standard_tiers() -> Result<Self, PoolError> {
        let mut pool = Self::new();
        let presets = [
            (64, 2, 16, 4, 12, 64, 8, "超低延迟立体声"),
            (128, 2, 16, 4, 12, 64, 8, "低延迟立体声"),
            (256, 2, 16, 4, 12, 64, 8, "标准立体声"),
            (512, 2, 12, 3, 9, 48, 6, "均衡立体声"),
            (256, 8, 8, 2, 6, 32, 4, "环绕多声道"),
        ];
        for (frames, channels, initial, low, high, max_slots, batch, tag) in presets {
            let key = SlabTierKey::new(frames, channels)?;
            let policy = WatermarkPolicy::new(initial, low, high, max_slots, batch)?;
            pool.register_tier(SlabTierConfig::new(key, policy, tag))?;
        }
        Ok(pool)
    }

    pub fn register_tier(&mut self, config: SlabTierConfig) -> Result<(), PoolError> {
        if self.tiers.contains_key(&config.key) {
            return Err(PoolError::DuplicateTier {
                block_frames: config.key.block_frames,
                channels: config.key.channels,
            });
        }
        let key = config.key;
        let tier = SlabTier::new(config)?;
        self.tiers.insert(key, tier);
        Ok(())
    }

    pub fn advance_tick(&mut self, delta: u64) {
        self.current_tick = self.current_tick.saturating_add(delta);
    }

    pub fn set_tick(&mut self, tick: u64) {
        self.current_tick = tick;
    }

    pub fn current_tick(&self) -> u64 {
        self.current_tick
    }

    pub fn begin_nonblocking_guard(&mut self) {
        self.locked_for_audit = true;
    }

    pub fn end_nonblocking_guard(&mut self) {
        self.locked_for_audit = false;
    }

    pub fn select_best_tier(
        &self,
        min_frames: usize,
        min_channels: usize,
    ) -> Result<SlabTierKey, PoolError> {
        if min_frames == 0 {
            return Err(PoolError::InvalidBlockFrames { frames: min_frames });
        }
        if min_channels == 0 {
            return Err(PoolError::InvalidChannelCount {
                channels: min_channels,
            });
        }
        let mut best: Option<(usize, SlabTierKey)> = None;
        for key in self.tiers.keys() {
            if key.matches_request(min_frames, min_channels) {
                let footprint = key.samples_per_buffer().unwrap_or(usize::MAX);
                match best {
                    None => best = Some((footprint, *key)),
                    Some((best_footprint, _)) if footprint < best_footprint => {
                        best = Some((footprint, *key));
                    }
                    _ => {}
                }
            }
        }
        best.map(|(_, key)| key).ok_or(PoolError::TierNotFound {
            block_frames: min_frames,
            channels: min_channels,
        })
    }

    pub fn borrow_rt(
        &mut self,
        block_frames: usize,
        channels: usize,
        owner_tag: u32,
    ) -> Result<AudioBufferLease, PoolError> {
        if self.locked_for_audit {
            return Err(PoolError::PoolBusy);
        }
        let key = SlabTierKey::new(block_frames, channels)?;
        let lease_id = self.next_lease_id;
        let tick = self.current_tick;
        let ticket_id = self.next_ticket_id;

        let tier = self.tiers.get_mut(&key).ok_or(PoolError::TierNotFound {
            block_frames,
            channels,
        })?;
        match tier.borrow_zero_alloc(lease_id, tick, owner_tag) {
            Ok(lease) => {
                self.next_lease_id = self.next_lease_id.saturating_add(1);
                self.active_leases.insert(lease.lease_id, lease);
                if let Some(ticket) = tier.maybe_build_replenish_ticket(
                    ticket_id,
                    tick,
                    ReplenishReason::LowWatermark,
                ) {
                    self.next_ticket_id = self.next_ticket_id.saturating_add(1);
                    self.pending_tickets.push(ticket);
                }
                Ok(lease)
            }
            Err(err) => {
                if let Some(ticket) =
                    tier.maybe_build_replenish_ticket(ticket_id, tick, ReplenishReason::Exhaustion)
                {
                    self.next_ticket_id = self.next_ticket_id.saturating_add(1);
                    self.pending_tickets.push(ticket);
                }
                Err(err)
            }
        }
    }

    pub fn borrow_best_fit_rt(
        &mut self,
        min_frames: usize,
        min_channels: usize,
        owner_tag: u32,
    ) -> Result<AudioBufferLease, PoolError> {
        let key = self.select_best_tier(min_frames, min_channels)?;
        self.borrow_rt(key.block_frames, key.channels, owner_tag)
    }

    pub fn return_rt(&mut self, lease: AudioBufferLease) -> Result<(), PoolError> {
        if self.locked_for_audit {
            return Err(PoolError::PoolBusy);
        }
        if self.returned_leases.contains(&lease.lease_id) {
            if let Some(tier) = self.tiers.get_mut(&lease.tier) {
                tier.metrics.double_returns_blocked =
                    tier.metrics.double_returns_blocked.saturating_add(1);
            }
            return Err(PoolError::DoubleReturn {
                lease_id: lease.lease_id,
                slot_index: lease.slot_index,
            });
        }
        let tier = self
            .tiers
            .get_mut(&lease.tier)
            .ok_or(PoolError::TierNotFound {
                block_frames: lease.tier.block_frames,
                channels: lease.tier.channels,
            })?;
        tier.return_lease(lease)?;
        self.active_leases.remove(&lease.lease_id);
        self.returned_leases.insert(lease.lease_id);
        Ok(())
    }

    pub fn read_samples(&self, lease: AudioBufferLease) -> Result<&[f32], PoolError> {
        let tier = self.tiers.get(&lease.tier).ok_or(PoolError::TierNotFound {
            block_frames: lease.tier.block_frames,
            channels: lease.tier.channels,
        })?;
        tier.slot_samples(lease)
    }

    pub fn write_samples_mut(&mut self, lease: AudioBufferLease) -> Result<&mut [f32], PoolError> {
        let tier = self
            .tiers
            .get_mut(&lease.tier)
            .ok_or(PoolError::TierNotFound {
                block_frames: lease.tier.block_frames,
                channels: lease.tier.channels,
            })?;
        tier.slot_samples_mut(lease)
    }

    pub fn write_channel_frame(
        &mut self,
        lease: AudioBufferLease,
        channel: usize,
        data: &[f32],
    ) -> Result<(), PoolError> {
        let frames = lease.tier.block_frames;
        let channels = lease.tier.channels;
        if channel >= channels || data.len() != frames {
            return Err(PoolError::InvalidSampleWrite {
                channel,
                channels,
                frame_len: data.len(),
                expected_frames: frames,
            });
        }
        let buf = self.write_samples_mut(lease)?;
        let start = channel * frames;
        let end = start + frames;
        if let Some(target) = buf.get_mut(start..end) {
            target.copy_from_slice(data);
            Ok(())
        } else {
            Err(PoolError::SampleSliceOverflow)
        }
    }

    pub fn drain_replenish_tickets(&mut self) -> Vec<ReplenishTicket> {
        core::mem::take(&mut self.pending_tickets)
    }

    pub fn pending_replenish_count(&self) -> usize {
        self.pending_tickets.len()
    }

    pub fn fulfill_replenish_ticket(
        &mut self,
        ticket: &ReplenishTicket,
    ) -> Result<usize, PoolError> {
        let tier = self
            .tiers
            .get_mut(&ticket.tier)
            .ok_or(PoolError::TierNotFound {
                block_frames: ticket.tier.block_frames,
                channels: ticket.tier.channels,
            })?;
        if let Some(pending_id) = tier.pending_ticket_id
            && pending_id != ticket.ticket_id
        {
            return Err(PoolError::InvalidTicket {
                ticket_id: ticket.ticket_id,
            });
        }
        tier.apply_replenish(ticket.requested_slots)
    }

    pub fn run_manual_warmup(
        &mut self,
        key: SlabTierKey,
        extra_slots: usize,
    ) -> Result<ReplenishTicket, PoolError> {
        let tick = self.current_tick;
        let ticket_id = self.next_ticket_id;
        let tier = self.tiers.get_mut(&key).ok_or(PoolError::TierNotFound {
            block_frames: key.block_frames,
            channels: key.channels,
        })?;
        if extra_slots == 0 {
            return Err(PoolError::InvalidTierCapacity {
                initial: tier.policy().initial_slots,
                low_watermark: tier.policy().low_watermark,
                high_watermark: tier.policy().high_watermark,
                max_slots: tier.policy().max_slots,
                replenish_batch: extra_slots,
            });
        }
        let total = tier.slots.len();
        let headroom = tier.policy().max_slots.saturating_sub(total);
        if extra_slots > headroom {
            return Err(PoolError::ReplenishExceedsCap {
                block_frames: key.block_frames,
                channels: key.channels,
                requested: extra_slots,
                available_headroom: headroom,
            });
        }
        tier.pending_ticket_id = Some(ticket_id);
        tier.metrics.replenish_triggers = tier.metrics.replenish_triggers.saturating_add(1);
        self.next_ticket_id = self.next_ticket_id.saturating_add(1);
        Ok(ReplenishTicket {
            ticket_id,
            tier: key,
            requested_slots: extra_slots,
            free_at_trigger: tier.free_stack.len(),
            total_at_trigger: total,
            reason: ReplenishReason::ManualWarmup,
            timestamp_tick: tick,
        })
    }

    pub fn audit_leaks(&self, max_age_ticks: u64) -> LeakAuditReport {
        let mut entries = Vec::new();
        let mut leaks_by_tier = BTreeMap::new();
        let mut double_returns_blocked = 0_u64;
        let mut stale_epoch_blocked = 0_u64;
        for (key, tier) in &self.tiers {
            double_returns_blocked =
                double_returns_blocked.saturating_add(tier.metrics.double_returns_blocked);
            stale_epoch_blocked =
                stale_epoch_blocked.saturating_add(tier.metrics.stale_epoch_blocked);
            let tier_leaks = tier.audit_leaks(self.current_tick, max_age_ticks);
            if !tier_leaks.is_empty() {
                leaks_by_tier.insert(*key, tier_leaks.len());
                entries.extend(tier_leaks);
            }
        }
        LeakAuditReport {
            audit_tick: self.current_tick,
            max_lease_age_ticks: max_age_ticks,
            total_active_leases: self.active_leases.len(),
            total_leaked_leases: entries.len(),
            leaks_by_tier,
            entries,
            double_returns_blocked,
            stale_epoch_blocked,
        }
    }

    pub fn tier_metrics(&self, key: SlabTierKey) -> Option<&TierMetrics> {
        self.tiers.get(&key).map(SlabTier::metrics)
    }

    pub fn tier_keys(&self) -> Vec<SlabTierKey> {
        self.tiers.keys().copied().collect()
    }

    pub fn total_rt_allocations(&self) -> u64 {
        self.tiers.values().fold(0_u64, |acc, tier| {
            acc.saturating_add(tier.metrics.rt_allocations)
        })
    }

    pub fn total_active_leases(&self) -> usize {
        self.active_leases.len()
    }

    pub fn total_free_slots(&self) -> usize {
        self.tiers.values().fold(0_usize, |acc, tier| {
            acc.saturating_add(tier.metrics.free_slots)
        })
    }
}

#[cfg(test)]
mod tests;
