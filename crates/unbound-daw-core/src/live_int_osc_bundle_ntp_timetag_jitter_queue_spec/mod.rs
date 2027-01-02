use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const NTP_FRACTION_SCALE: u128 = 1u128 << 32;
const MICROS_PER_SECOND: u128 = 1_000_000;
const NANOS_PER_SECOND: u128 = 1_000_000_000;
const NTP_IMMEDIATE_RAW: u64 = 1;
const HALF_NTP_RANGE: u64 = 1u64 << 63;
const DEFAULT_MAX_AUDIT_LOG: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NtpTimetag(u64);

impl NtpTimetag {
    pub fn immediate() -> Self {
        Self(NTP_IMMEDIATE_RAW)
    }

    pub fn from_raw(raw: u64) -> Self {
        Self(raw)
    }

    pub fn to_raw(self) -> u64 {
        self.0
    }

    pub fn from_parts(seconds: u32, fraction: u32) -> Self {
        Self(((seconds as u64) << 32) | (fraction as u64))
    }

    pub fn seconds(self) -> u32 {
        (self.0 >> 32) as u32
    }

    pub fn fraction(self) -> u32 {
        self.0 as u32
    }

    pub fn from_be_bytes(bytes: [u8; 8]) -> Self {
        Self(u64::from_be_bytes(bytes))
    }

    pub fn to_be_bytes(self) -> [u8; 8] {
        self.0.to_be_bytes()
    }

    pub fn is_immediate(self) -> bool {
        self.0 == NTP_IMMEDIATE_RAW
    }

    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    pub fn from_micros(micros: u64) -> Self {
        let secs = micros / (MICROS_PER_SECOND as u64);
        let rem_us = (micros % (MICROS_PER_SECOND as u64)) as u128;
        let frac = (rem_us * NTP_FRACTION_SCALE) / MICROS_PER_SECOND;
        Self::from_parts(secs as u32, frac as u32)
    }

    pub fn from_millis(millis: u64) -> Self {
        Self::from_micros(millis.saturating_mul(1_000))
    }

    pub fn ticks_from_micros(micros: u64) -> u64 {
        let total = (micros as u128).saturating_mul(NTP_FRACTION_SCALE) / MICROS_PER_SECOND;
        if total > u64::MAX as u128 {
            u64::MAX
        } else {
            total as u64
        }
    }

    pub fn ticks_to_micros(ticks: u64) -> u64 {
        let total = (ticks as u128).saturating_mul(MICROS_PER_SECOND) / NTP_FRACTION_SCALE;
        if total > u64::MAX as u128 {
            u64::MAX
        } else {
            total as u64
        }
    }

    pub fn ticks_to_nanos_approx(ticks: u64) -> u128 {
        (ticks as u128).saturating_mul(NANOS_PER_SECOND) / NTP_FRACTION_SCALE
    }

    pub fn wrapping_add_micros(self, micros: u64) -> Self {
        Self(self.0.wrapping_add(Self::ticks_from_micros(micros)))
    }

    pub fn wrapping_sub_micros(self, micros: u64) -> Self {
        Self(self.0.wrapping_sub(Self::ticks_from_micros(micros)))
    }

    pub fn signed_tick_delta_from(self, reference: Self) -> i128 {
        let diff = self.0.wrapping_sub(reference.0);
        if diff < HALF_NTP_RANGE {
            diff as i128
        } else {
            -((reference.0.wrapping_sub(self.0)) as i128)
        }
    }

    pub fn signed_micros_from(self, reference: Self) -> i128 {
        let tick_delta = self.signed_tick_delta_from(reference);
        if tick_delta >= 0 {
            let abs_us =
                ((tick_delta as u128).saturating_mul(MICROS_PER_SECOND)) / NTP_FRACTION_SCALE;
            abs_us as i128
        } else {
            let mag = (-tick_delta) as u128;
            let abs_us = (mag.saturating_mul(MICROS_PER_SECOND)) / NTP_FRACTION_SCALE;
            -(abs_us as i128)
        }
    }
}

impl fmt::Display for NtpTimetag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.is_immediate() {
            write!(f, "立即执行(0x{:016x})", self.0)
        } else {
            write!(f, "NTP({}.{:010})", self.seconds(), self.fraction())
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BundlePriorityClass {
    CriticalControl,
    CueTrigger,
    ParameterAutomation,
    Telemetry,
}

impl BundlePriorityClass {
    pub fn rank(self) -> u8 {
        match self {
            Self::CriticalControl => 0,
            Self::CueTrigger => 1,
            Self::ParameterAutomation => 2,
            Self::Telemetry => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatePacketPolicy {
    DropImmediately,
    ExecuteIfWithinGrace,
    ClampToNow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueOverflowPolicy {
    RejectIncoming,
    DropOldestNonImmediate,
    DropFarthestFuture,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutOfOrderPolicy {
    InsertByTimetag,
    DropIfBeforeLastDispatched,
    AcceptWithinReorderWindow { window_us: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImmediatePriority {
    BeforeScheduled,
    AfterDueScheduled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropReason {
    LateBeyondGrace,
    LateImmediateDropPolicy,
    OutOfOrderBeforeDispatched,
    OutOfOrderOutsideWindow,
    FarFutureExceeded,
    DuplicateSequence,
    QueueOverflowIncoming,
    QueueEvictedOldest,
    QueueEvictedFarthest,
    PerTimetagBurstLimit,
    SourceDrainedOnFailover,
}

impl fmt::Display for DropReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LateBeyondGrace => write!(f, "迟到超出宽限窗口"),
            Self::LateImmediateDropPolicy => write!(f, "迟到且策略要求立即丢弃"),
            Self::OutOfOrderBeforeDispatched => write!(f, "乱序且早于最近已派发时间戳"),
            Self::OutOfOrderOutsideWindow => write!(f, "乱序且超出重排窗口"),
            Self::FarFutureExceeded => write!(f, "远期时间戳超出允许上限"),
            Self::DuplicateSequence => write!(f, "来源与序号重复"),
            Self::QueueOverflowIncoming => write!(f, "队列已满丢弃新到达包"),
            Self::QueueEvictedOldest => write!(f, "队列已满淘汰最早计划包"),
            Self::QueueEvictedFarthest => write!(f, "队列已满淘汰最远计划包"),
            Self::PerTimetagBurstLimit => write!(f, "同一时间戳突发包数超出上限"),
            Self::SourceDrainedOnFailover => write!(f, "主备倒换清理来源挂起包"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OscJitterError {
    ZeroQueueCapacity,
    ZeroMaxDrainPerTick,
    ZeroMaxBundlesPerTimetag,
    ZeroMaxAuditLog,
    InvalidWindowBounds {
        late_grace_us: u64,
        lookahead_window_us: u64,
        far_future_max_us: u64,
    },
    EmptySourceId,
    InvalidAddressPrefix,
    ZeroElementCount,
    ZeroByteSize,
    InvalidZeroTimetag,
    ClockRegressionDetected {
        previous: NtpTimetag,
        current: NtpTimetag,
    },
    QueueFull {
        capacity: usize,
    },
    DuplicatePacket {
        source_id: String,
        sequence_id: u64,
    },
    TimetagBurstExceeded {
        timetag: NtpTimetag,
        limit: usize,
    },
    FarFutureTimetag {
        timetag: NtpTimetag,
        ahead_us: u64,
        limit_us: u64,
    },
}

impl fmt::Display for OscJitterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroQueueCapacity => write!(f, "调度队列最大容量必须大于零"),
            Self::ZeroMaxDrainPerTick => write!(f, "每周期最大派发包数必须大于零"),
            Self::ZeroMaxBundlesPerTimetag => write!(f, "单一时间戳最大包数必须大于零"),
            Self::ZeroMaxAuditLog => write!(f, "丢包审计日志上限必须大于零"),
            Self::InvalidWindowBounds {
                late_grace_us,
                lookahead_window_us,
                far_future_max_us,
            } => write!(
                f,
                "时间窗口参数非法：宽限={}微秒，前瞻={}微秒，远期上限={}微秒",
                late_grace_us, lookahead_window_us, far_future_max_us
            ),
            Self::EmptySourceId => write!(f, "OSC 源标识不能为空"),
            Self::InvalidAddressPrefix => write!(f, "OSC 地址前缀必须以斜杠开头且不能为空"),
            Self::ZeroElementCount => write!(f, "OSC Bundle 元素数量必须大于零"),
            Self::ZeroByteSize => write!(f, "OSC Bundle 字节长度必须大于零"),
            Self::InvalidZeroTimetag => write!(f, "OSC Bundle 时间戳不能为全零保留值"),
            Self::ClockRegressionDetected { previous, current } => {
                write!(f, "检测到时钟回退：先前={}，当前={}", previous, current)
            }
            Self::QueueFull { capacity } => {
                write!(f, "OSC 调度队列已满（容量上限={}）", capacity)
            }
            Self::DuplicatePacket {
                source_id,
                sequence_id,
            } => write!(
                f,
                "检测到重复 OSC Bundle：来源={}，序号={}",
                source_id, sequence_id
            ),
            Self::TimetagBurstExceeded { timetag, limit } => {
                write!(f, "时间戳 {} 挂起包数量超过上限 {}", timetag, limit)
            }
            Self::FarFutureTimetag {
                timetag,
                ahead_us,
                limit_us,
            } => write!(
                f,
                "时间戳 {} 超出远期上限（超前={}微秒，上限={}微秒）",
                timetag, ahead_us, limit_us
            ),
        }
    }
}

impl std::error::Error for OscJitterError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscJitterPolicy {
    pub lookahead_window_us: u64,
    pub late_grace_us: u64,
    pub far_future_max_us: u64,
    pub max_queue_capacity: usize,
    pub max_bundles_per_timetag: usize,
    pub max_drain_per_tick: usize,
    pub max_audit_log_entries: usize,
    pub drop_policy: LatePacketPolicy,
    pub overflow_policy: QueueOverflowPolicy,
    pub reorder_policy: OutOfOrderPolicy,
    pub immediate_priority: ImmediatePriority,
    pub dedup_enabled: bool,
    pub reject_clock_regression: bool,
}

impl OscJitterPolicy {
    pub fn default_live_stage() -> Self {
        Self {
            lookahead_window_us: 25_000,
            late_grace_us: 5_000,
            far_future_max_us: 10_000_000,
            max_queue_capacity: 512,
            max_bundles_per_timetag: 32,
            max_drain_per_tick: 64,
            max_audit_log_entries: DEFAULT_MAX_AUDIT_LOG,
            drop_policy: LatePacketPolicy::ExecuteIfWithinGrace,
            overflow_policy: QueueOverflowPolicy::DropOldestNonImmediate,
            reorder_policy: OutOfOrderPolicy::AcceptWithinReorderWindow { window_us: 15_000 },
            immediate_priority: ImmediatePriority::BeforeScheduled,
            dedup_enabled: true,
            reject_clock_regression: true,
        }
    }

    pub fn validate(&self) -> Result<(), OscJitterError> {
        if self.max_queue_capacity == 0 {
            return Err(OscJitterError::ZeroQueueCapacity);
        }
        if self.max_drain_per_tick == 0 {
            return Err(OscJitterError::ZeroMaxDrainPerTick);
        }
        if self.max_bundles_per_timetag == 0 {
            return Err(OscJitterError::ZeroMaxBundlesPerTimetag);
        }
        if self.max_audit_log_entries == 0 {
            return Err(OscJitterError::ZeroMaxAuditLog);
        }
        if self.lookahead_window_us == 0
            || self.far_future_max_us < self.lookahead_window_us
            || self.late_grace_us > self.lookahead_window_us
        {
            return Err(OscJitterError::InvalidWindowBounds {
                late_grace_us: self.late_grace_us,
                lookahead_window_us: self.lookahead_window_us,
                far_future_max_us: self.far_future_max_us,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscBundlePacket {
    pub source_id: String,
    pub sequence_id: u64,
    pub timetag: NtpTimetag,
    pub received_at: NtpTimetag,
    pub element_count: usize,
    pub byte_size: usize,
    pub address_prefix: String,
    pub priority: BundlePriorityClass,
}

impl OscBundlePacket {
    pub fn validate(&self) -> Result<(), OscJitterError> {
        if self.source_id.trim().is_empty() {
            return Err(OscJitterError::EmptySourceId);
        }
        if self.address_prefix.is_empty() || !self.address_prefix.starts_with('/') {
            return Err(OscJitterError::InvalidAddressPrefix);
        }
        if self.element_count == 0 {
            return Err(OscJitterError::ZeroElementCount);
        }
        if self.byte_size == 0 {
            return Err(OscJitterError::ZeroByteSize);
        }
        if self.timetag.is_zero() {
            return Err(OscJitterError::InvalidZeroTimetag);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledBundleEntry {
    pub packet: OscBundlePacket,
    pub effective_timetag: NtpTimetag,
    pub clamped_to_now: bool,
    pub enqueue_order: u64,
    pub lateness_us_at_enqueue: u64,
    pub earliness_us_at_enqueue: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DroppedRecord {
    pub source_id: String,
    pub sequence_id: u64,
    pub timetag: NtpTimetag,
    pub observed_at: NtpTimetag,
    pub reason: DropReason,
    pub offset_us: i128,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnqueueOutcome {
    Scheduled {
        effective_timetag: NtpTimetag,
        enqueue_order: u64,
    },
    ScheduledImmediate {
        enqueue_order: u64,
    },
    ClampedToNow {
        effective_timetag: NtpTimetag,
        enqueue_order: u64,
    },
    Dropped {
        reason: DropReason,
    },
    EvictedAndScheduled {
        evicted_source_id: String,
        evicted_sequence_id: u64,
        evicted_reason: DropReason,
        effective_timetag: NtpTimetag,
        enqueue_order: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrainBatch {
    pub clock_now: NtpTimetag,
    pub entries: Vec<ScheduledBundleEntry>,
    pub dropped: Vec<DroppedRecord>,
    pub remaining_total: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct JitterQueueStats {
    pub enqueued_total: u64,
    pub dispatched_total: u64,
    pub dispatched_immediate_total: u64,
    pub clamped_total: u64,
    pub out_of_order_accepted_total: u64,
    pub dropped_late_total: u64,
    pub dropped_out_of_order_total: u64,
    pub dropped_far_future_total: u64,
    pub dropped_duplicate_total: u64,
    pub dropped_overflow_total: u64,
    pub dropped_burst_total: u64,
    pub dropped_failover_total: u64,
    pub evicted_total: u64,
    pub peak_queue_depth: usize,
    pub max_observed_lateness_us: u64,
    pub max_observed_earliness_us: u64,
    pub total_jitter_samples: u64,
    pub cumulative_abs_jitter_us: u128,
}

impl JitterQueueStats {
    pub fn total_dropped(&self) -> u64 {
        self.dropped_late_total
            .saturating_add(self.dropped_out_of_order_total)
            .saturating_add(self.dropped_far_future_total)
            .saturating_add(self.dropped_duplicate_total)
            .saturating_add(self.dropped_overflow_total)
            .saturating_add(self.dropped_burst_total)
            .saturating_add(self.dropped_failover_total)
    }

    pub fn mean_abs_jitter_us(&self) -> u64 {
        if self.total_jitter_samples == 0 {
            0
        } else {
            (self.cumulative_abs_jitter_us / (self.total_jitter_samples as u128)) as u64
        }
    }

    fn record_jitter_sample(&mut self, abs_delta_us: u64) {
        self.total_jitter_samples = self.total_jitter_samples.saturating_add(1);
        self.cumulative_abs_jitter_us = self
            .cumulative_abs_jitter_us
            .saturating_add(abs_delta_us as u128);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct ScheduleKey {
    relative_tick_order: u64,
    priority_rank: u8,
    enqueue_order: u64,
}

pub struct OscBundleJitterQueue {
    policy: OscJitterPolicy,
    immediate_queue: BTreeMap<u64, ScheduledBundleEntry>,
    scheduled_queue: BTreeMap<ScheduleKey, ScheduledBundleEntry>,
    per_timetag_counts: BTreeMap<u64, usize>,
    seen_packets: BTreeSet<(String, u64)>,
    next_enqueue_order: u64,
    epoch_anchor: Option<NtpTimetag>,
    last_clock_now: Option<NtpTimetag>,
    last_dispatched_timetag: Option<NtpTimetag>,
    audit_log: VecDeque<DroppedRecord>,
    stats: JitterQueueStats,
}

impl OscBundleJitterQueue {
    pub fn new(policy: OscJitterPolicy) -> Result<Self, OscJitterError> {
        policy.validate()?;
        Ok(Self {
            policy,
            immediate_queue: BTreeMap::new(),
            scheduled_queue: BTreeMap::new(),
            per_timetag_counts: BTreeMap::new(),
            seen_packets: BTreeSet::new(),
            next_enqueue_order: 1,
            epoch_anchor: None,
            last_clock_now: None,
            last_dispatched_timetag: None,
            audit_log: VecDeque::new(),
            stats: JitterQueueStats::default(),
        })
    }

    pub fn policy(&self) -> &OscJitterPolicy {
        &self.policy
    }

    pub fn stats(&self) -> &JitterQueueStats {
        &self.stats
    }

    pub fn audit_log(&self) -> Vec<DroppedRecord> {
        self.audit_log.iter().cloned().collect()
    }

    pub fn immediate_len(&self) -> usize {
        self.immediate_queue.len()
    }

    pub fn scheduled_len(&self) -> usize {
        self.scheduled_queue.len()
    }

    pub fn len(&self) -> usize {
        self.immediate_queue
            .len()
            .saturating_add(self.scheduled_queue.len())
    }

    pub fn is_empty(&self) -> bool {
        self.immediate_queue.is_empty() && self.scheduled_queue.is_empty()
    }

    pub fn peek_next_timetag(&self) -> Option<NtpTimetag> {
        if !self.immediate_queue.is_empty() {
            return Some(NtpTimetag::immediate());
        }
        self.scheduled_queue
            .values()
            .next()
            .map(|entry| entry.effective_timetag)
    }

    pub fn snapshot_pending_by_source(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        for entry in self.immediate_queue.values() {
            *counts.entry(entry.packet.source_id.clone()).or_insert(0) += 1;
        }
        for entry in self.scheduled_queue.values() {
            *counts.entry(entry.packet.source_id.clone()).or_insert(0) += 1;
        }
        counts
    }

    pub fn clear(&mut self) {
        self.immediate_queue.clear();
        self.scheduled_queue.clear();
        self.per_timetag_counts.clear();
        self.seen_packets.clear();
    }

    pub fn reset_clock(&mut self) {
        self.epoch_anchor = None;
        self.last_clock_now = None;
        self.last_dispatched_timetag = None;
    }

    pub fn drain_by_source(&mut self, source_id: &str, observed_at: NtpTimetag) -> usize {
        let mut removed = 0usize;

        let imm_keys: Vec<u64> = self
            .immediate_queue
            .iter()
            .filter(|(_, entry)| entry.packet.source_id == source_id)
            .map(|(key, _)| *key)
            .collect();
        for key in imm_keys {
            if let Some(entry) = self.immediate_queue.remove(&key) {
                self.seen_packets
                    .remove(&(entry.packet.source_id.clone(), entry.packet.sequence_id));
                self.record_drop(
                    entry.packet.source_id,
                    entry.packet.sequence_id,
                    entry.effective_timetag,
                    observed_at,
                    DropReason::SourceDrainedOnFailover,
                    0,
                );
                removed += 1;
            }
        }

        let sched_keys: Vec<ScheduleKey> = self
            .scheduled_queue
            .iter()
            .filter(|(_, entry)| entry.packet.source_id == source_id)
            .map(|(key, _)| *key)
            .collect();
        for key in sched_keys {
            if let Some(entry) = self.scheduled_queue.remove(&key) {
                self.decrement_timetag_count(entry.effective_timetag.to_raw());
                self.seen_packets
                    .remove(&(entry.packet.source_id.clone(), entry.packet.sequence_id));
                self.record_drop(
                    entry.packet.source_id,
                    entry.packet.sequence_id,
                    entry.effective_timetag,
                    observed_at,
                    DropReason::SourceDrainedOnFailover,
                    0,
                );
                removed += 1;
            }
        }

        removed
    }

    pub fn enqueue(
        &mut self,
        packet: OscBundlePacket,
        now: NtpTimetag,
    ) -> Result<EnqueueOutcome, OscJitterError> {
        packet.validate()?;
        self.check_and_update_clock(now)?;

        if self.policy.dedup_enabled {
            let dedup_key = (packet.source_id.clone(), packet.sequence_id);
            if self.seen_packets.contains(&dedup_key) {
                self.record_drop(
                    packet.source_id,
                    packet.sequence_id,
                    packet.timetag,
                    now,
                    DropReason::DuplicateSequence,
                    0,
                );
                return Ok(EnqueueOutcome::Dropped {
                    reason: DropReason::DuplicateSequence,
                });
            }
        }

        let anchor = match self.epoch_anchor {
            Some(existing) => existing,
            None => {
                self.epoch_anchor = Some(now);
                now
            }
        };

        if packet.timetag.is_immediate() {
            let evicted = match self.ensure_capacity(now) {
                Ok(ev) => ev,
                Err(reason) => {
                    self.record_drop(
                        packet.source_id,
                        packet.sequence_id,
                        packet.timetag,
                        now,
                        reason,
                        0,
                    );
                    return Ok(EnqueueOutcome::Dropped { reason });
                }
            };
            let order = self.alloc_order();
            let dedup_key = (packet.source_id.clone(), packet.sequence_id);
            let entry = ScheduledBundleEntry {
                packet,
                effective_timetag: NtpTimetag::immediate(),
                clamped_to_now: false,
                enqueue_order: order,
                lateness_us_at_enqueue: 0,
                earliness_us_at_enqueue: 0,
            };
            self.immediate_queue.insert(order, entry);
            if self.policy.dedup_enabled {
                self.seen_packets.insert(dedup_key);
            }
            self.stats.enqueued_total = self.stats.enqueued_total.saturating_add(1);
            self.update_peak_depth();
            if let Some((evicted_source_id, evicted_sequence_id, evicted_reason)) = evicted {
                return Ok(EnqueueOutcome::EvictedAndScheduled {
                    evicted_source_id,
                    evicted_sequence_id,
                    evicted_reason,
                    effective_timetag: NtpTimetag::immediate(),
                    enqueue_order: order,
                });
            }
            return Ok(EnqueueOutcome::ScheduledImmediate {
                enqueue_order: order,
            });
        }

        let offset_us = packet.timetag.signed_micros_from(now);
        let mut effective_timetag = packet.timetag;
        let mut clamped_to_now = false;
        let mut lateness_us = 0u64;
        let mut earliness_us = 0u64;

        if offset_us > 0 {
            let ahead_us = offset_us as u64;
            if ahead_us > self.policy.far_future_max_us {
                self.record_drop(
                    packet.source_id,
                    packet.sequence_id,
                    packet.timetag,
                    now,
                    DropReason::FarFutureExceeded,
                    offset_us,
                );
                return Ok(EnqueueOutcome::Dropped {
                    reason: DropReason::FarFutureExceeded,
                });
            }
            earliness_us = ahead_us;
            if ahead_us > self.stats.max_observed_earliness_us {
                self.stats.max_observed_earliness_us = ahead_us;
            }
            self.stats.record_jitter_sample(ahead_us);
        } else if offset_us < 0 {
            let late_us = (-offset_us) as u64;
            lateness_us = late_us;
            if late_us > self.stats.max_observed_lateness_us {
                self.stats.max_observed_lateness_us = late_us;
            }
            self.stats.record_jitter_sample(late_us);

            match self.policy.drop_policy {
                LatePacketPolicy::DropImmediately => {
                    self.record_drop(
                        packet.source_id,
                        packet.sequence_id,
                        packet.timetag,
                        now,
                        DropReason::LateImmediateDropPolicy,
                        offset_us,
                    );
                    return Ok(EnqueueOutcome::Dropped {
                        reason: DropReason::LateImmediateDropPolicy,
                    });
                }
                LatePacketPolicy::ExecuteIfWithinGrace => {
                    if late_us > self.policy.late_grace_us {
                        self.record_drop(
                            packet.source_id,
                            packet.sequence_id,
                            packet.timetag,
                            now,
                            DropReason::LateBeyondGrace,
                            offset_us,
                        );
                        return Ok(EnqueueOutcome::Dropped {
                            reason: DropReason::LateBeyondGrace,
                        });
                    }
                    effective_timetag = now;
                    clamped_to_now = true;
                }
                LatePacketPolicy::ClampToNow => {
                    effective_timetag = now;
                    clamped_to_now = true;
                }
            }
        }

        if let Some(last_dispatched) = self.last_dispatched_timetag {
            let reorder_offset_us = packet.timetag.signed_micros_from(last_dispatched);
            if reorder_offset_us < 0 {
                let behind_us = (-reorder_offset_us) as u64;
                match self.policy.reorder_policy {
                    OutOfOrderPolicy::InsertByTimetag => {
                        self.stats.out_of_order_accepted_total =
                            self.stats.out_of_order_accepted_total.saturating_add(1);
                    }
                    OutOfOrderPolicy::DropIfBeforeLastDispatched => {
                        self.record_drop(
                            packet.source_id,
                            packet.sequence_id,
                            packet.timetag,
                            now,
                            DropReason::OutOfOrderBeforeDispatched,
                            reorder_offset_us,
                        );
                        return Ok(EnqueueOutcome::Dropped {
                            reason: DropReason::OutOfOrderBeforeDispatched,
                        });
                    }
                    OutOfOrderPolicy::AcceptWithinReorderWindow { window_us } => {
                        if behind_us > window_us {
                            self.record_drop(
                                packet.source_id,
                                packet.sequence_id,
                                packet.timetag,
                                now,
                                DropReason::OutOfOrderOutsideWindow,
                                reorder_offset_us,
                            );
                            return Ok(EnqueueOutcome::Dropped {
                                reason: DropReason::OutOfOrderOutsideWindow,
                            });
                        }
                        self.stats.out_of_order_accepted_total =
                            self.stats.out_of_order_accepted_total.saturating_add(1);
                    }
                }
            }
        }

        let raw_tag = effective_timetag.to_raw();
        let current_tag_count = self.per_timetag_counts.get(&raw_tag).copied().unwrap_or(0);
        if current_tag_count >= self.policy.max_bundles_per_timetag {
            self.record_drop(
                packet.source_id,
                packet.sequence_id,
                packet.timetag,
                now,
                DropReason::PerTimetagBurstLimit,
                offset_us,
            );
            return Ok(EnqueueOutcome::Dropped {
                reason: DropReason::PerTimetagBurstLimit,
            });
        }

        let evicted = match self.ensure_capacity(now) {
            Ok(ev) => ev,
            Err(reason) => {
                self.record_drop(
                    packet.source_id,
                    packet.sequence_id,
                    packet.timetag,
                    now,
                    reason,
                    offset_us,
                );
                return Ok(EnqueueOutcome::Dropped { reason });
            }
        };

        let order = self.alloc_order();
        let rel_order = relative_order_key(effective_timetag, anchor);
        let key = ScheduleKey {
            relative_tick_order: rel_order,
            priority_rank: packet.priority.rank(),
            enqueue_order: order,
        };
        let dedup_key = (packet.source_id.clone(), packet.sequence_id);
        let entry = ScheduledBundleEntry {
            packet,
            effective_timetag,
            clamped_to_now,
            enqueue_order: order,
            lateness_us_at_enqueue: lateness_us,
            earliness_us_at_enqueue: earliness_us,
        };

        self.scheduled_queue.insert(key, entry);
        *self.per_timetag_counts.entry(raw_tag).or_insert(0) += 1;
        if self.policy.dedup_enabled {
            self.seen_packets.insert(dedup_key);
        }
        self.stats.enqueued_total = self.stats.enqueued_total.saturating_add(1);
        if clamped_to_now {
            self.stats.clamped_total = self.stats.clamped_total.saturating_add(1);
        }
        self.update_peak_depth();

        if let Some((evicted_source_id, evicted_sequence_id, evicted_reason)) = evicted {
            return Ok(EnqueueOutcome::EvictedAndScheduled {
                evicted_source_id,
                evicted_sequence_id,
                evicted_reason,
                effective_timetag,
                enqueue_order: order,
            });
        }

        if clamped_to_now {
            Ok(EnqueueOutcome::ClampedToNow {
                effective_timetag,
                enqueue_order: order,
            })
        } else {
            Ok(EnqueueOutcome::Scheduled {
                effective_timetag,
                enqueue_order: order,
            })
        }
    }

    pub fn drain_due(&mut self, now: NtpTimetag) -> Result<DrainBatch, OscJitterError> {
        self.check_and_update_clock(now)?;
        let mut entries = Vec::new();
        let mut dropped = Vec::new();
        let mut budget = self.policy.max_drain_per_tick;

        if self.policy.immediate_priority == ImmediatePriority::BeforeScheduled {
            self.drain_immediate_into(&mut entries, &mut budget);
        }

        while budget > 0 {
            let Some((&first_key, first_entry)) = self.scheduled_queue.first_key_value() else {
                break;
            };
            let delta_us = first_entry.effective_timetag.signed_micros_from(now);
            if delta_us > 0 {
                break;
            }
            let Some(entry) = self.scheduled_queue.remove(&first_key) else {
                break;
            };
            self.decrement_timetag_count(entry.effective_timetag.to_raw());
            self.seen_packets
                .remove(&(entry.packet.source_id.clone(), entry.packet.sequence_id));

            if delta_us < 0 {
                let late_us = (-delta_us) as u64;
                if late_us > self.stats.max_observed_lateness_us {
                    self.stats.max_observed_lateness_us = late_us;
                }
                if late_us > self.policy.late_grace_us
                    && self.policy.drop_policy != LatePacketPolicy::ClampToNow
                {
                    let reason = if self.policy.drop_policy == LatePacketPolicy::DropImmediately {
                        DropReason::LateImmediateDropPolicy
                    } else {
                        DropReason::LateBeyondGrace
                    };
                    let rec = self.record_drop(
                        entry.packet.source_id,
                        entry.packet.sequence_id,
                        entry.effective_timetag,
                        now,
                        reason,
                        delta_us,
                    );
                    dropped.push(rec);
                    continue;
                }
            }

            self.update_last_dispatched(entry.effective_timetag);
            self.stats.dispatched_total = self.stats.dispatched_total.saturating_add(1);
            entries.push(entry);
            budget -= 1;
        }

        if self.policy.immediate_priority == ImmediatePriority::AfterDueScheduled {
            self.drain_immediate_into(&mut entries, &mut budget);
        }

        Ok(DrainBatch {
            clock_now: now,
            entries,
            dropped,
            remaining_total: self.len(),
        })
    }

    pub fn verify_invariants(&self) -> Result<(), OscJitterError> {
        self.policy.validate()?;
        let tracked_total: usize = self.per_timetag_counts.values().copied().sum();
        if tracked_total != self.scheduled_queue.len() {
            return Err(OscJitterError::QueueFull {
                capacity: self.policy.max_queue_capacity,
            });
        }
        Ok(())
    }

    fn drain_immediate_into(&mut self, out: &mut Vec<ScheduledBundleEntry>, budget: &mut usize) {
        while *budget > 0 {
            let Some((&first_key, _)) = self.immediate_queue.first_key_value() else {
                break;
            };
            let Some(entry) = self.immediate_queue.remove(&first_key) else {
                break;
            };
            self.seen_packets
                .remove(&(entry.packet.source_id.clone(), entry.packet.sequence_id));
            self.stats.dispatched_total = self.stats.dispatched_total.saturating_add(1);
            self.stats.dispatched_immediate_total =
                self.stats.dispatched_immediate_total.saturating_add(1);
            out.push(entry);
            *budget -= 1;
        }
    }

    fn ensure_capacity(
        &mut self,
        observed_at: NtpTimetag,
    ) -> Result<Option<(String, u64, DropReason)>, DropReason> {
        if self.len() < self.policy.max_queue_capacity {
            return Ok(None);
        }
        match self.policy.overflow_policy {
            QueueOverflowPolicy::RejectIncoming => Err(DropReason::QueueOverflowIncoming),
            QueueOverflowPolicy::DropOldestNonImmediate => {
                let Some((&first_key, _)) = self.scheduled_queue.first_key_value() else {
                    return Err(DropReason::QueueOverflowIncoming);
                };
                let Some(evicted) = self.scheduled_queue.remove(&first_key) else {
                    return Err(DropReason::QueueOverflowIncoming);
                };
                self.decrement_timetag_count(evicted.effective_timetag.to_raw());
                self.seen_packets
                    .remove(&(evicted.packet.source_id.clone(), evicted.packet.sequence_id));
                self.stats.evicted_total = self.stats.evicted_total.saturating_add(1);
                let src = evicted.packet.source_id.clone();
                let seq = evicted.packet.sequence_id;
                self.record_drop(
                    evicted.packet.source_id,
                    evicted.packet.sequence_id,
                    evicted.effective_timetag,
                    observed_at,
                    DropReason::QueueEvictedOldest,
                    0,
                );
                Ok(Some((src, seq, DropReason::QueueEvictedOldest)))
            }
            QueueOverflowPolicy::DropFarthestFuture => {
                let Some((&last_key, _)) = self.scheduled_queue.last_key_value() else {
                    return Err(DropReason::QueueOverflowIncoming);
                };
                let Some(evicted) = self.scheduled_queue.remove(&last_key) else {
                    return Err(DropReason::QueueOverflowIncoming);
                };
                self.decrement_timetag_count(evicted.effective_timetag.to_raw());
                self.seen_packets
                    .remove(&(evicted.packet.source_id.clone(), evicted.packet.sequence_id));
                self.stats.evicted_total = self.stats.evicted_total.saturating_add(1);
                let src = evicted.packet.source_id.clone();
                let seq = evicted.packet.sequence_id;
                self.record_drop(
                    evicted.packet.source_id,
                    evicted.packet.sequence_id,
                    evicted.effective_timetag,
                    observed_at,
                    DropReason::QueueEvictedFarthest,
                    0,
                );
                Ok(Some((src, seq, DropReason::QueueEvictedFarthest)))
            }
        }
    }

    fn check_and_update_clock(&mut self, now: NtpTimetag) -> Result<(), OscJitterError> {
        if let Some(prev) = self.last_clock_now {
            if self.policy.reject_clock_regression && now.signed_tick_delta_from(prev) < 0 {
                return Err(OscJitterError::ClockRegressionDetected {
                    previous: prev,
                    current: now,
                });
            }
        }
        self.last_clock_now = Some(now);
        Ok(())
    }

    fn update_last_dispatched(&mut self, tag: NtpTimetag) {
        if tag.is_immediate() {
            return;
        }
        match self.last_dispatched_timetag {
            None => self.last_dispatched_timetag = Some(tag),
            Some(prev) => {
                if tag.signed_tick_delta_from(prev) > 0 {
                    self.last_dispatched_timetag = Some(tag);
                }
            }
        }
    }

    fn alloc_order(&mut self) -> u64 {
        let current = self.next_enqueue_order;
        self.next_enqueue_order = self.next_enqueue_order.saturating_add(1);
        current
    }

    fn update_peak_depth(&mut self) {
        let depth = self.len();
        if depth > self.stats.peak_queue_depth {
            self.stats.peak_queue_depth = depth;
        }
    }

    fn decrement_timetag_count(&mut self, raw_tag: u64) {
        if let Some(count) = self.per_timetag_counts.get_mut(&raw_tag) {
            if *count <= 1 {
                self.per_timetag_counts.remove(&raw_tag);
            } else {
                *count -= 1;
            }
        }
    }

    fn record_drop(
        &mut self,
        source_id: String,
        sequence_id: u64,
        timetag: NtpTimetag,
        observed_at: NtpTimetag,
        reason: DropReason,
        offset_us: i128,
    ) -> DroppedRecord {
        match reason {
            DropReason::LateBeyondGrace | DropReason::LateImmediateDropPolicy => {
                self.stats.dropped_late_total = self.stats.dropped_late_total.saturating_add(1);
            }
            DropReason::OutOfOrderBeforeDispatched | DropReason::OutOfOrderOutsideWindow => {
                self.stats.dropped_out_of_order_total =
                    self.stats.dropped_out_of_order_total.saturating_add(1);
            }
            DropReason::FarFutureExceeded => {
                self.stats.dropped_far_future_total =
                    self.stats.dropped_far_future_total.saturating_add(1);
            }
            DropReason::DuplicateSequence => {
                self.stats.dropped_duplicate_total =
                    self.stats.dropped_duplicate_total.saturating_add(1);
            }
            DropReason::QueueOverflowIncoming => {
                self.stats.dropped_overflow_total =
                    self.stats.dropped_overflow_total.saturating_add(1);
            }
            DropReason::QueueEvictedOldest | DropReason::QueueEvictedFarthest => {}
            DropReason::PerTimetagBurstLimit => {
                self.stats.dropped_burst_total = self.stats.dropped_burst_total.saturating_add(1);
            }
            DropReason::SourceDrainedOnFailover => {
                self.stats.dropped_failover_total =
                    self.stats.dropped_failover_total.saturating_add(1);
            }
        }

        let record = DroppedRecord {
            source_id,
            sequence_id,
            timetag,
            observed_at,
            reason,
            offset_us,
        };
        if self.audit_log.len() >= self.policy.max_audit_log_entries {
            self.audit_log.pop_front();
        }
        self.audit_log.push_back(record.clone());
        record
    }
}

fn relative_order_key(tag: NtpTimetag, anchor: NtpTimetag) -> u64 {
    tag.to_raw()
        .wrapping_sub(anchor.to_raw())
        .wrapping_add(HALF_NTP_RANGE)
}

#[cfg(test)]
mod tests;
