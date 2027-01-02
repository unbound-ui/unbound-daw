use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const SHM_MAGIC: u64 = 0x5544_4157_4950_4331;
const PROTOCOL_MAJOR: u16 = 1;
const PROTOCOL_MINOR: u16 = 0;
const CACHE_LINE_BYTES: usize = 64;
const MIN_HEADER_BYTES: usize = 128;
const MAX_HEADER_BYTES: usize = 4096;
const MIN_CHANNELS: u16 = 1;
const MAX_CHANNELS: u16 = 64;
const MIN_BLOCK_FRAMES: u32 = 16;
const MAX_BLOCK_FRAMES: u32 = 8192;
const MIN_SLOT_COUNT: u32 = 2;
const MAX_SLOT_COUNT: u32 = 64;
const MIN_EVENT_RING_BYTES: usize = 1024;
const MAX_EVENT_RING_BYTES: usize = 16 * 1024 * 1024;
const FOOTER_BYTES: usize = 128;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BridgeId(pub u64);

impl fmt::Display for BridgeId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormat {
    F32Planar,
    F64Planar,
}

impl SampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            SampleFormat::F32Planar => 4,
            SampleFormat::F64Planar => 8,
        }
    }

    pub fn code(self) -> u8 {
        match self {
            SampleFormat::F32Planar => 1,
            SampleFormat::F64Planar => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatchdogPhase {
    Initializing,
    Healthy,
    Degraded,
    Stalled,
    Bypassed,
    Quarantined,
    Recovering,
    Terminated,
}

impl fmt::Display for WatchdogPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            WatchdogPhase::Initializing => "初始化中",
            WatchdogPhase::Healthy => "健康",
            WatchdogPhase::Degraded => "降级",
            WatchdogPhase::Stalled => "停滞",
            WatchdogPhase::Bypassed => "已旁路",
            WatchdogPhase::Quarantined => "已隔离",
            WatchdogPhase::Recovering => "恢复中",
            WatchdogPhase::Terminated => "已终止",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RingAnomalyKind {
    CorruptOccupancy,
    EpochMismatch,
    BackwardCursor,
    RingUnderrun,
    RingOverrun,
    CursorFrozen,
    SequenceGap,
    InvalidChecksum,
}

impl fmt::Display for RingAnomalyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            RingAnomalyKind::CorruptOccupancy => "占用计数损坏",
            RingAnomalyKind::EpochMismatch => "共享内存纪元不匹配",
            RingAnomalyKind::BackwardCursor => "游标逆向回退",
            RingAnomalyKind::RingUnderrun => "环形缓冲欠载",
            RingAnomalyKind::RingOverrun => "环形缓冲溢出",
            RingAnomalyKind::CursorFrozen => "游标冻结",
            RingAnomalyKind::SequenceGap => "序号断层",
            RingAnomalyKind::InvalidChecksum => "头部校验和无效",
        };
        f.write_str(label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogAction {
    None,
    MarkDegraded,
    TriggerBypass,
    ScheduleRestart { backoff_ms: u64 },
    Quarantine,
    RestoreHealthy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BridgeWatchdogError {
    InvalidMagic { actual: u64 },
    UnsupportedVersion { major: u16, minor: u16 },
    InvalidHeaderSize { bytes: usize },
    InvalidChannelCount { channels: u16 },
    InvalidBlockFrames { frames: u32 },
    InvalidSlotCount { slots: u32 },
    InvalidEventRingSize { bytes: usize },
    LayoutOverflow,
    InvalidPolicy { reason: String },
    DuplicateBridge { id: BridgeId },
    BridgeNotFound { id: BridgeId },
    InvalidTransition { from: WatchdogPhase, to: WatchdogPhase, reason: String },
    ChecksumMismatch { expected: u64, actual: u64 },
    EpochMismatch { expected: u64, actual: u64 },
    TimestampRegression { previous_ms: u64, current_ms: u64 },
}

impl fmt::Display for BridgeWatchdogError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BridgeWatchdogError::InvalidMagic { actual } => {
                write!(f, "共享内存魔数无效，实际值为 0x{actual:016x}")
            }
            BridgeWatchdogError::UnsupportedVersion { major, minor } => {
                write!(f, "不支持的协议版本 {major}.{minor}")
            }
            BridgeWatchdogError::InvalidHeaderSize { bytes } => {
                write!(f, "头部字节大小无效：{bytes}，必须为 64 字节对齐且位于 128 至 4096 之间")
            }
            BridgeWatchdogError::InvalidChannelCount { channels } => {
                write!(f, "通道数无效：{channels}，允许范围为 1 至 64")
            }
            BridgeWatchdogError::InvalidBlockFrames { frames } => {
                write!(f, "音频块帧数无效：{frames}，必须为 2 的幂且位于 16 至 8192 之间")
            }
            BridgeWatchdogError::InvalidSlotCount { slots } => {
                write!(f, "环形缓冲槽位数无效：{slots}，必须为 2 的幂且位于 2 至 64 之间")
            }
            BridgeWatchdogError::InvalidEventRingSize { bytes } => {
                write!(f, "事件环字节大小无效：{bytes}，必须为 64 字节对齐且位于 1024 至 16777216 之间")
            }
            BridgeWatchdogError::LayoutOverflow => {
                f.write_str("共享内存布局偏移量计算发生整数溢出")
            }
            BridgeWatchdogError::InvalidPolicy { reason } => {
                write!(f, "看门狗策略配置无效：{reason}")
            }
            BridgeWatchdogError::DuplicateBridge { id } => {
                write!(f, "插件桥接实例已存在：{id}")
            }
            BridgeWatchdogError::BridgeNotFound { id } => {
                write!(f, "未找到插件桥接实例：{id}")
            }
            BridgeWatchdogError::InvalidTransition { from, to, reason } => {
                write!(f, "非法状态迁移（{from} -> {to}）：{reason}")
            }
            BridgeWatchdogError::ChecksumMismatch { expected, actual } => {
                write!(f, "共享内存头部校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}")
            }
            BridgeWatchdogError::EpochMismatch { expected, actual } => {
                write!(f, "共享内存纪元不匹配：期望 {expected}，实际 {actual}")
            }
            BridgeWatchdogError::TimestampRegression { previous_ms, current_ms } => {
                write!(f, "时间戳出现回退：上次 {previous_ms} 毫秒，当前 {current_ms} 毫秒")
            }
        }
    }
}

impl std::error::Error for BridgeWatchdogError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmRingLayoutSpec {
    pub magic: u64,
    pub protocol_major: u16,
    pub protocol_minor: u16,
    pub header_bytes: usize,
    pub channels: u16,
    pub block_frames: u32,
    pub slot_count: u32,
    pub sample_format: SampleFormat,
    pub event_ring_bytes: usize,
}

impl ShmRingLayoutSpec {
    pub fn standard(channels: u16, block_frames: u32, slot_count: u32) -> Self {
        Self {
            magic: SHM_MAGIC,
            protocol_major: PROTOCOL_MAJOR,
            protocol_minor: PROTOCOL_MINOR,
            header_bytes: MIN_HEADER_BYTES,
            channels,
            block_frames,
            slot_count,
            sample_format: SampleFormat::F32Planar,
            event_ring_bytes: 16 * 1024,
        }
    }

    pub fn validate(&self) -> Result<(), BridgeWatchdogError> {
        if self.magic != SHM_MAGIC {
            return Err(BridgeWatchdogError::InvalidMagic { actual: self.magic });
        }
        if self.protocol_major != PROTOCOL_MAJOR || self.protocol_minor > PROTOCOL_MINOR {
            return Err(BridgeWatchdogError::UnsupportedVersion {
                major: self.protocol_major,
                minor: self.protocol_minor,
            });
        }
        if self.header_bytes < MIN_HEADER_BYTES
            || self.header_bytes > MAX_HEADER_BYTES
            || !self.header_bytes.is_multiple_of(CACHE_LINE_BYTES)
        {
            return Err(BridgeWatchdogError::InvalidHeaderSize {
                bytes: self.header_bytes,
            });
        }
        if self.channels < MIN_CHANNELS || self.channels > MAX_CHANNELS {
            return Err(BridgeWatchdogError::InvalidChannelCount {
                channels: self.channels,
            });
        }
        if self.block_frames < MIN_BLOCK_FRAMES
            || self.block_frames > MAX_BLOCK_FRAMES
            || !self.block_frames.is_power_of_two()
        {
            return Err(BridgeWatchdogError::InvalidBlockFrames {
                frames: self.block_frames,
            });
        }
        if self.slot_count < MIN_SLOT_COUNT
            || self.slot_count > MAX_SLOT_COUNT
            || !self.slot_count.is_power_of_two()
        {
            return Err(BridgeWatchdogError::InvalidSlotCount {
                slots: self.slot_count,
            });
        }
        if self.event_ring_bytes < MIN_EVENT_RING_BYTES
            || self.event_ring_bytes > MAX_EVENT_RING_BYTES
            || !self.event_ring_bytes.is_multiple_of(CACHE_LINE_BYTES)
        {
            return Err(BridgeWatchdogError::InvalidEventRingSize {
                bytes: self.event_ring_bytes,
            });
        }
        Ok(())
    }

    pub fn compute_geometry(&self) -> Result<ShmRingGeometry, BridgeWatchdogError> {
        self.validate()?;
        let slot_payload_bytes = (self.channels as usize)
            .checked_mul(self.block_frames as usize)
            .and_then(|v| v.checked_mul(self.sample_format.bytes_per_sample()))
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;
        let slot_stride_bytes = align_up(slot_payload_bytes, CACHE_LINE_BYTES)?;
        let audio_ring_bytes = slot_stride_bytes
            .checked_mul(self.slot_count as usize)
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;

        let header_offset = 0usize;
        let host_cursor_offset = self.header_bytes;
        let plugin_cursor_offset = host_cursor_offset
            .checked_add(CACHE_LINE_BYTES)
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;
        let outbound_audio_offset = plugin_cursor_offset
            .checked_add(CACHE_LINE_BYTES)
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;
        let inbound_audio_offset = outbound_audio_offset
            .checked_add(audio_ring_bytes)
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;
        let outbound_event_offset = inbound_audio_offset
            .checked_add(audio_ring_bytes)
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;
        let inbound_event_offset = outbound_event_offset
            .checked_add(self.event_ring_bytes)
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;
        let footer_offset = inbound_event_offset
            .checked_add(self.event_ring_bytes)
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;
        let total_bytes = footer_offset
            .checked_add(FOOTER_BYTES)
            .ok_or(BridgeWatchdogError::LayoutOverflow)?;

        Ok(ShmRingGeometry {
            header_offset,
            header_bytes: self.header_bytes,
            host_cursor_offset,
            plugin_cursor_offset,
            slot_stride_bytes,
            audio_ring_bytes,
            outbound_audio_offset,
            inbound_audio_offset,
            outbound_event_offset,
            inbound_event_offset,
            event_ring_bytes: self.event_ring_bytes,
            footer_offset,
            footer_bytes: FOOTER_BYTES,
            total_bytes,
        })
    }

    pub fn checksum_for_epoch(&self, epoch: u64) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv1a_u64(h, self.magic);
        h = fnv1a_u64(h, u64::from(self.protocol_major));
        h = fnv1a_u64(h, u64::from(self.protocol_minor));
        h = fnv1a_u64(h, self.header_bytes as u64);
        h = fnv1a_u64(h, u64::from(self.channels));
        h = fnv1a_u64(h, u64::from(self.block_frames));
        h = fnv1a_u64(h, u64::from(self.slot_count));
        h = fnv1a_u64(h, u64::from(self.sample_format.code()));
        h = fnv1a_u64(h, self.event_ring_bytes as u64);
        fnv1a_u64(h, epoch)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShmRingGeometry {
    pub header_offset: usize,
    pub header_bytes: usize,
    pub host_cursor_offset: usize,
    pub plugin_cursor_offset: usize,
    pub slot_stride_bytes: usize,
    pub audio_ring_bytes: usize,
    pub outbound_audio_offset: usize,
    pub inbound_audio_offset: usize,
    pub outbound_event_offset: usize,
    pub inbound_event_offset: usize,
    pub event_ring_bytes: usize,
    pub footer_offset: usize,
    pub footer_bytes: usize,
    pub total_bytes: usize,
}

impl ShmRingGeometry {
    pub fn cursors_are_cache_line_isolated(&self) -> bool {
        let distance = self.plugin_cursor_offset.abs_diff(self.host_cursor_offset);
        distance >= CACHE_LINE_BYTES
            && self.host_cursor_offset.is_multiple_of(CACHE_LINE_BYTES)
            && self.plugin_cursor_offset.is_multiple_of(CACHE_LINE_BYTES)
    }

    pub fn regions_are_ordered_and_disjoint(&self) -> bool {
        self.header_offset.checked_add(self.header_bytes) == Some(self.host_cursor_offset)
            && self.host_cursor_offset.checked_add(CACHE_LINE_BYTES) == Some(self.plugin_cursor_offset)
            && self.plugin_cursor_offset.checked_add(CACHE_LINE_BYTES) == Some(self.outbound_audio_offset)
            && self.outbound_audio_offset.checked_add(self.audio_ring_bytes) == Some(self.inbound_audio_offset)
            && self.inbound_audio_offset.checked_add(self.audio_ring_bytes) == Some(self.outbound_event_offset)
            && self.outbound_event_offset.checked_add(self.event_ring_bytes) == Some(self.inbound_event_offset)
            && self.inbound_event_offset.checked_add(self.event_ring_bytes) == Some(self.footer_offset)
            && self.footer_offset.checked_add(self.footer_bytes) == Some(self.total_bytes)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogPolicy {
    pub handshake_timeout_ms: u64,
    pub soft_heartbeat_timeout_ms: u64,
    pub hard_heartbeat_timeout_ms: u64,
    pub max_frozen_cycles: u32,
    pub max_consecutive_xruns: u32,
    pub high_watermark_bps: u16,
    pub max_restarts_in_window: u32,
    pub crash_window_ms: u64,
    pub base_restart_backoff_ms: u64,
    pub max_restart_backoff_ms: u64,
    pub auto_bypass_on_stall: bool,
    pub healthy_recovery_heartbeats: u32,
}

impl WatchdogPolicy {
    pub fn standard() -> Self {
        Self {
            handshake_timeout_ms: 2_000,
            soft_heartbeat_timeout_ms: 150,
            hard_heartbeat_timeout_ms: 600,
            max_frozen_cycles: 4,
            max_consecutive_xruns: 6,
            high_watermark_bps: 8_500,
            max_restarts_in_window: 3,
            crash_window_ms: 60_000,
            base_restart_backoff_ms: 250,
            max_restart_backoff_ms: 8_000,
            auto_bypass_on_stall: true,
            healthy_recovery_heartbeats: 3,
        }
    }

    pub fn validate(&self) -> Result<(), BridgeWatchdogError> {
        if self.handshake_timeout_ms == 0 {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("握手超时时间必须大于 0 毫秒"),
            });
        }
        if self.soft_heartbeat_timeout_ms == 0 {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("软心跳超时时间必须大于 0 毫秒"),
            });
        }
        if self.hard_heartbeat_timeout_ms <= self.soft_heartbeat_timeout_ms {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("硬心跳超时时间必须严格大于软心跳超时时间"),
            });
        }
        if self.max_frozen_cycles == 0 {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("最大游标冻结周期数必须大于 0"),
            });
        }
        if self.max_consecutive_xruns == 0 {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("最大连续欠载或溢出次数必须大于 0"),
            });
        }
        if self.high_watermark_bps == 0 || self.high_watermark_bps > 10_000 {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("高水位阈值基点必须位于 1 至 10000 之间"),
            });
        }
        if self.max_restarts_in_window == 0 {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("窗口内最大重启次数必须大于 0"),
            });
        }
        if self.crash_window_ms == 0 {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("崩溃统计窗口必须大于 0 毫秒"),
            });
        }
        if self.base_restart_backoff_ms == 0
            || self.max_restart_backoff_ms < self.base_restart_backoff_ms
        {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("重启退避时间必须大于 0 且上限不小于基础值"),
            });
        }
        if self.healthy_recovery_heartbeats == 0 {
            return Err(BridgeWatchdogError::InvalidPolicy {
                reason: String::from("恢复健康所需连续心跳数必须大于 0"),
            });
        }
        Ok(())
    }

    pub fn compute_backoff_ms(&self, attempt_index: u32) -> u64 {
        let shift = attempt_index.min(16);
        let factor = 1u64 << shift;
        self.base_restart_backoff_ms
            .saturating_mul(factor)
            .min(self.max_restart_backoff_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingCursorSnapshot {
    pub epoch: u64,
    pub sequence_id: u64,
    pub outbound_write_index: u64,
    pub outbound_read_index: u64,
    pub inbound_write_index: u64,
    pub inbound_read_index: u64,
    pub underrun_delta: u32,
    pub overrun_delta: u32,
    pub header_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RingHealthReport {
    pub outbound_occupancy: u64,
    pub inbound_occupancy: u64,
    pub outbound_utilization_bps: u16,
    pub inbound_utilization_bps: u16,
    pub high_watermark_hit: bool,
    pub anomalies: BTreeSet<RingAnomalyKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogEvent {
    pub bridge_id: BridgeId,
    pub timestamp_ms: u64,
    pub from_phase: WatchdogPhase,
    pub to_phase: WatchdogPhase,
    pub action: WatchdogAction,
    pub anomalies: BTreeSet<RingAnomalyKind>,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogStepOutcome {
    pub bridge_id: BridgeId,
    pub phase: WatchdogPhase,
    pub action: WatchdogAction,
    pub health: RingHealthReport,
    pub event: Option<WatchdogEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BridgeWorkerSlot {
    pub id: BridgeId,
    pub plugin_label: String,
    pub layout: ShmRingLayoutSpec,
    pub geometry: ShmRingGeometry,
    pub policy: WatchdogPolicy,
    pub phase: WatchdogPhase,
    pub epoch: u64,
    pub created_at_ms: u64,
    pub last_checked_ms: u64,
    pub last_heartbeat_ms: u64,
    pub last_sequence_id: u64,
    pub last_outbound_read_index: u64,
    pub frozen_cycles: u32,
    pub consecutive_xruns: u32,
    pub consecutive_healthy_heartbeats: u32,
    pub total_underruns: u64,
    pub total_overruns: u64,
    pub total_restarts: u32,
    pub crash_timestamps_ms: Vec<u64>,
    pub restart_ready_at_ms: Option<u64>,
    pub last_anomalies: BTreeSet<RingAnomalyKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogMetricsSnapshot {
    pub total_bridges: usize,
    pub phase_counts: BTreeMap<WatchdogPhase, usize>,
    pub quarantined_ids: BTreeSet<BridgeId>,
    pub total_underruns: u64,
    pub total_overruns: u64,
    pub total_restarts: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogStepInput {
    pub bridge_id: BridgeId,
    pub now_ms: u64,
    pub heartbeat_received: bool,
    pub snapshot: RingCursorSnapshot,
}

#[derive(Debug, Default, Clone)]
pub struct PluginBridgeWatchdogRegistry {
    slots: BTreeMap<BridgeId, BridgeWorkerSlot>,
}

impl PluginBridgeWatchdogRegistry {
    pub fn new() -> Self {
        Self {
            slots: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    pub fn get(&self, id: BridgeId) -> Option<&BridgeWorkerSlot> {
        self.slots.get(&id)
    }

    pub fn register_bridge(
        &mut self,
        id: BridgeId,
        plugin_label: String,
        layout: ShmRingLayoutSpec,
        policy: WatchdogPolicy,
        now_ms: u64,
    ) -> Result<&BridgeWorkerSlot, BridgeWatchdogError> {
        if self.slots.contains_key(&id) {
            return Err(BridgeWatchdogError::DuplicateBridge { id });
        }
        let geometry = layout.compute_geometry()?;
        policy.validate()?;
        let slot = BridgeWorkerSlot {
            id,
            plugin_label,
            layout,
            geometry,
            policy,
            phase: WatchdogPhase::Initializing,
            epoch: 1,
            created_at_ms: now_ms,
            last_checked_ms: now_ms,
            last_heartbeat_ms: now_ms,
            last_sequence_id: 0,
            last_outbound_read_index: 0,
            frozen_cycles: 0,
            consecutive_xruns: 0,
            consecutive_healthy_heartbeats: 0,
            total_underruns: 0,
            total_overruns: 0,
            total_restarts: 0,
            crash_timestamps_ms: Vec::new(),
            restart_ready_at_ms: None,
            last_anomalies: BTreeSet::new(),
        };
        self.slots.insert(id, slot);
        self.slots
            .get(&id)
            .ok_or(BridgeWatchdogError::BridgeNotFound { id })
    }

    pub fn confirm_handshake(
        &mut self,
        id: BridgeId,
        epoch: u64,
        header_checksum: u64,
        now_ms: u64,
    ) -> Result<WatchdogEvent, BridgeWatchdogError> {
        let slot = self
            .slots
            .get_mut(&id)
            .ok_or(BridgeWatchdogError::BridgeNotFound { id })?;
        ensure_monotonic(slot.last_checked_ms, now_ms)?;
        match slot.phase {
            WatchdogPhase::Initializing | WatchdogPhase::Recovering => {}
            other => {
                return Err(BridgeWatchdogError::InvalidTransition {
                    from: other,
                    to: WatchdogPhase::Healthy,
                    reason: String::from("仅初始化中或恢复中的桥接实例可确认握手"),
                });
            }
        }
        if epoch != slot.epoch {
            return Err(BridgeWatchdogError::EpochMismatch {
                expected: slot.epoch,
                actual: epoch,
            });
        }
        let expected_checksum = slot.layout.checksum_for_epoch(slot.epoch);
        if header_checksum != expected_checksum {
            return Err(BridgeWatchdogError::ChecksumMismatch {
                expected: expected_checksum,
                actual: header_checksum,
            });
        }
        let from_phase = slot.phase;
        slot.phase = WatchdogPhase::Healthy;
        slot.last_checked_ms = now_ms;
        slot.last_heartbeat_ms = now_ms;
        slot.last_sequence_id = 0;
        slot.last_outbound_read_index = 0;
        slot.frozen_cycles = 0;
        slot.consecutive_xruns = 0;
        slot.consecutive_healthy_heartbeats = 1;
        slot.restart_ready_at_ms = None;
        slot.last_anomalies.clear();

        Ok(WatchdogEvent {
            bridge_id: id,
            timestamp_ms: now_ms,
            from_phase,
            to_phase: WatchdogPhase::Healthy,
            action: WatchdogAction::RestoreHealthy,
            anomalies: BTreeSet::new(),
            detail: format!("已完成纪元 {epoch} 的共享内存握手校验并进入健康状态"),
        })
    }

    pub fn step_watchdog(
        &mut self,
        input: WatchdogStepInput,
    ) -> Result<WatchdogStepOutcome, BridgeWatchdogError> {
        let slot = self
            .slots
            .get_mut(&input.bridge_id)
            .ok_or(BridgeWatchdogError::BridgeNotFound { id: input.bridge_id })?;
        ensure_monotonic(slot.last_checked_ms, input.now_ms)?;

        let capacity = u64::from(slot.layout.slot_count);
        let expected_checksum = slot.layout.checksum_for_epoch(slot.epoch);
        let mut anomalies = BTreeSet::new();

        if input.snapshot.epoch != slot.epoch {
            anomalies.insert(RingAnomalyKind::EpochMismatch);
        }
        if input.snapshot.header_checksum != expected_checksum {
            anomalies.insert(RingAnomalyKind::InvalidChecksum);
        }
        if input.snapshot.sequence_id < slot.last_sequence_id {
            anomalies.insert(RingAnomalyKind::BackwardCursor);
        } else if slot.last_sequence_id > 0 && input.snapshot.sequence_id > slot.last_sequence_id.saturating_add(1) {
            anomalies.insert(RingAnomalyKind::SequenceGap);
        }
        if input.snapshot.outbound_read_index < slot.last_outbound_read_index
            && input.snapshot.epoch == slot.epoch
        {
            anomalies.insert(RingAnomalyKind::BackwardCursor);
        }

        let outbound_occupancy = match input
            .snapshot
            .outbound_write_index
            .checked_sub(input.snapshot.outbound_read_index)
        {
            Some(diff) if diff <= capacity => diff,
            _ => {
                anomalies.insert(RingAnomalyKind::CorruptOccupancy);
                capacity
            }
        };
        let inbound_occupancy = match input
            .snapshot
            .inbound_write_index
            .checked_sub(input.snapshot.inbound_read_index)
        {
            Some(diff) if diff <= capacity => diff,
            _ => {
                anomalies.insert(RingAnomalyKind::CorruptOccupancy);
                capacity
            }
        };

        if input.snapshot.underrun_delta > 0 {
            anomalies.insert(RingAnomalyKind::RingUnderrun);
            slot.total_underruns = slot
                .total_underruns
                .saturating_add(u64::from(input.snapshot.underrun_delta));
        }
        if input.snapshot.overrun_delta > 0 {
            anomalies.insert(RingAnomalyKind::RingOverrun);
            slot.total_overruns = slot
                .total_overruns
                .saturating_add(u64::from(input.snapshot.overrun_delta));
        }

        let has_xrun = input.snapshot.underrun_delta > 0 || input.snapshot.overrun_delta > 0;
        if has_xrun {
            slot.consecutive_xruns = slot
                .consecutive_xruns
                .saturating_add(input.snapshot.underrun_delta)
                .saturating_add(input.snapshot.overrun_delta);
        } else {
            slot.consecutive_xruns = 0;
        }

        let pending_outbound = outbound_occupancy > 0;
        let read_stalled = pending_outbound
            && input.snapshot.epoch == slot.epoch
            && input.snapshot.outbound_read_index == slot.last_outbound_read_index;
        if read_stalled {
            slot.frozen_cycles = slot.frozen_cycles.saturating_add(1);
            if slot.frozen_cycles >= slot.policy.max_frozen_cycles {
                anomalies.insert(RingAnomalyKind::CursorFrozen);
            }
        } else {
            slot.frozen_cycles = 0;
        }

        if input.heartbeat_received {
            slot.last_heartbeat_ms = input.now_ms;
        }
        slot.last_checked_ms = input.now_ms;
        slot.last_sequence_id = input.snapshot.sequence_id.max(slot.last_sequence_id);
        if input.snapshot.epoch == slot.epoch {
            slot.last_outbound_read_index = input
                .snapshot
                .outbound_read_index
                .max(slot.last_outbound_read_index);
        }

        let outbound_utilization_bps = utilization_bps(outbound_occupancy, capacity);
        let inbound_utilization_bps = utilization_bps(inbound_occupancy, capacity);
        let high_watermark_hit = outbound_utilization_bps >= slot.policy.high_watermark_bps
            || inbound_utilization_bps >= slot.policy.high_watermark_bps;

        let health = RingHealthReport {
            outbound_occupancy,
            inbound_occupancy,
            outbound_utilization_bps,
            inbound_utilization_bps,
            high_watermark_hit,
            anomalies: anomalies.clone(),
        };

        let heartbeat_age_ms = input.now_ms.saturating_sub(slot.last_heartbeat_ms);
        let from_phase = slot.phase;
        let severe_integrity_fault = anomalies.contains(&RingAnomalyKind::CorruptOccupancy)
            || anomalies.contains(&RingAnomalyKind::EpochMismatch)
            || anomalies.contains(&RingAnomalyKind::InvalidChecksum)
            || anomalies.contains(&RingAnomalyKind::BackwardCursor);
        let frozen_fault = anomalies.contains(&RingAnomalyKind::CursorFrozen);

        let (to_phase, action, detail) = match from_phase {
            WatchdogPhase::Terminated | WatchdogPhase::Quarantined | WatchdogPhase::Bypassed => {
                (from_phase, WatchdogAction::None, String::new())
            }
            WatchdogPhase::Initializing | WatchdogPhase::Recovering => {
                if heartbeat_age_ms >= slot.policy.handshake_timeout_ms {
                    let next = if slot.policy.auto_bypass_on_stall {
                        WatchdogPhase::Bypassed
                    } else {
                        WatchdogPhase::Stalled
                    };
                    let act = if slot.policy.auto_bypass_on_stall {
                        WatchdogAction::TriggerBypass
                    } else {
                        WatchdogAction::MarkDegraded
                    };
                    (
                        next,
                        act,
                        format!("握手超时（已等待 {heartbeat_age_ms} 毫秒），切换至{next}"),
                    )
                } else {
                    (from_phase, WatchdogAction::None, String::new())
                }
            }
            WatchdogPhase::Healthy | WatchdogPhase::Degraded | WatchdogPhase::Stalled => {
                if severe_integrity_fault
                    || frozen_fault
                    || heartbeat_age_ms >= slot.policy.hard_heartbeat_timeout_ms
                {
                    slot.consecutive_healthy_heartbeats = 0;
                    if slot.policy.auto_bypass_on_stall {
                        (
                            WatchdogPhase::Bypassed,
                            WatchdogAction::TriggerBypass,
                            format!(
                                "检测到严重故障或硬超时（心跳间隔 {heartbeat_age_ms} 毫秒），已自动旁路"
                            ),
                        )
                    } else {
                        (
                            WatchdogPhase::Stalled,
                            WatchdogAction::MarkDegraded,
                            format!(
                                "检测到严重故障或硬超时（心跳间隔 {heartbeat_age_ms} 毫秒），标记为停滞"
                            ),
                        )
                    }
                } else if heartbeat_age_ms >= slot.policy.soft_heartbeat_timeout_ms
                    || slot.consecutive_xruns >= slot.policy.max_consecutive_xruns
                    || high_watermark_hit
                    || anomalies.contains(&RingAnomalyKind::SequenceGap)
                {
                    slot.consecutive_healthy_heartbeats = 0;
                    (
                        WatchdogPhase::Degraded,
                        WatchdogAction::MarkDegraded,
                        String::from("检测到心跳延迟、高水位或连续异常，进入降级状态"),
                    )
                } else if from_phase == WatchdogPhase::Degraded && input.heartbeat_received {
                    slot.consecutive_healthy_heartbeats =
                        slot.consecutive_healthy_heartbeats.saturating_add(1);
                    if slot.consecutive_healthy_heartbeats >= slot.policy.healthy_recovery_heartbeats {
                        (
                            WatchdogPhase::Healthy,
                            WatchdogAction::RestoreHealthy,
                            String::from("连续健康心跳达标，已从降级状态恢复健康"),
                        )
                    } else {
                        (from_phase, WatchdogAction::None, String::new())
                    }
                } else {
                    if input.heartbeat_received {
                        slot.consecutive_healthy_heartbeats =
                            slot.consecutive_healthy_heartbeats.saturating_add(1);
                    }
                    (WatchdogPhase::Healthy, WatchdogAction::None, String::new())
                }
            }
        };

        slot.last_anomalies = anomalies.clone();
        let event = if to_phase != from_phase {
            slot.phase = to_phase;
            Some(WatchdogEvent {
                bridge_id: input.bridge_id,
                timestamp_ms: input.now_ms,
                from_phase,
                to_phase,
                action,
                anomalies,
                detail,
            })
        } else {
            None
        };

        Ok(WatchdogStepOutcome {
            bridge_id: input.bridge_id,
            phase: slot.phase,
            action,
            health,
            event,
        })
    }

    pub fn record_worker_crash(
        &mut self,
        id: BridgeId,
        now_ms: u64,
        reason: &str,
    ) -> Result<WatchdogEvent, BridgeWatchdogError> {
        let slot = self
            .slots
            .get_mut(&id)
            .ok_or(BridgeWatchdogError::BridgeNotFound { id })?;
        ensure_monotonic(slot.last_checked_ms, now_ms)?;
        if slot.phase == WatchdogPhase::Terminated {
            return Err(BridgeWatchdogError::InvalidTransition {
                from: slot.phase,
                to: WatchdogPhase::Recovering,
                reason: String::from("已终止的桥接实例无法触发崩溃恢复"),
            });
        }

        let window_start = now_ms.saturating_sub(slot.policy.crash_window_ms);
        slot.crash_timestamps_ms.retain(|ts| *ts >= window_start);
        slot.crash_timestamps_ms.push(now_ms);
        slot.last_checked_ms = now_ms;
        slot.consecutive_healthy_heartbeats = 0;

        let from_phase = slot.phase;
        let crash_count = slot.crash_timestamps_ms.len() as u32;
        if crash_count >= slot.policy.max_restarts_in_window {
            slot.phase = WatchdogPhase::Quarantined;
            slot.restart_ready_at_ms = None;
            return Ok(WatchdogEvent {
                bridge_id: id,
                timestamp_ms: now_ms,
                from_phase,
                to_phase: WatchdogPhase::Quarantined,
                action: WatchdogAction::Quarantine,
                anomalies: slot.last_anomalies.clone(),
                detail: format!(
                    "窗口内崩溃次数达到上限（{crash_count} 次），触发熔断隔离：{reason}"
                ),
            });
        }

        let backoff_ms = slot.policy.compute_backoff_ms(crash_count.saturating_sub(1));
        slot.phase = WatchdogPhase::Recovering;
        slot.epoch = slot.epoch.saturating_add(1);
        slot.total_restarts = slot.total_restarts.saturating_add(1);
        slot.last_sequence_id = 0;
        slot.last_outbound_read_index = 0;
        slot.frozen_cycles = 0;
        slot.consecutive_xruns = 0;
        slot.restart_ready_at_ms = Some(now_ms.saturating_add(backoff_ms));

        Ok(WatchdogEvent {
            bridge_id: id,
            timestamp_ms: now_ms,
            from_phase,
            to_phase: WatchdogPhase::Recovering,
            action: WatchdogAction::ScheduleRestart { backoff_ms },
            anomalies: slot.last_anomalies.clone(),
            detail: format!(
                "工作进程异常退出（{reason}），已推进至纪元 {} 并计划 {backoff_ms} 毫秒后重启",
                slot.epoch
            ),
        })
    }

    pub fn request_bypass(
        &mut self,
        id: BridgeId,
        now_ms: u64,
    ) -> Result<WatchdogEvent, BridgeWatchdogError> {
        let slot = self
            .slots
            .get_mut(&id)
            .ok_or(BridgeWatchdogError::BridgeNotFound { id })?;
        ensure_monotonic(slot.last_checked_ms, now_ms)?;
        if matches!(slot.phase, WatchdogPhase::Terminated | WatchdogPhase::Quarantined) {
            return Err(BridgeWatchdogError::InvalidTransition {
                from: slot.phase,
                to: WatchdogPhase::Bypassed,
                reason: String::from("已终止或已隔离的实例不可手动旁路"),
            });
        }
        let from_phase = slot.phase;
        slot.phase = WatchdogPhase::Bypassed;
        slot.last_checked_ms = now_ms;
        Ok(WatchdogEvent {
            bridge_id: id,
            timestamp_ms: now_ms,
            from_phase,
            to_phase: WatchdogPhase::Bypassed,
            action: WatchdogAction::TriggerBypass,
            anomalies: slot.last_anomalies.clone(),
            detail: String::from("已按指令切换至安全旁路状态"),
        })
    }

    pub fn clear_bypass(
        &mut self,
        id: BridgeId,
        now_ms: u64,
    ) -> Result<WatchdogEvent, BridgeWatchdogError> {
        let slot = self
            .slots
            .get_mut(&id)
            .ok_or(BridgeWatchdogError::BridgeNotFound { id })?;
        ensure_monotonic(slot.last_checked_ms, now_ms)?;
        if slot.phase != WatchdogPhase::Bypassed {
            return Err(BridgeWatchdogError::InvalidTransition {
                from: slot.phase,
                to: WatchdogPhase::Recovering,
                reason: String::from("仅处于已旁路状态的实例可执行解除旁路"),
            });
        }
        let from_phase = slot.phase;
        slot.phase = WatchdogPhase::Recovering;
        slot.epoch = slot.epoch.saturating_add(1);
        slot.last_checked_ms = now_ms;
        slot.last_heartbeat_ms = now_ms;
        slot.last_sequence_id = 0;
        slot.last_outbound_read_index = 0;
        slot.frozen_cycles = 0;
        slot.consecutive_xruns = 0;
        slot.consecutive_healthy_heartbeats = 0;
        Ok(WatchdogEvent {
            bridge_id: id,
            timestamp_ms: now_ms,
            from_phase,
            to_phase: WatchdogPhase::Recovering,
            action: WatchdogAction::ScheduleRestart { backoff_ms: 0 },
            anomalies: BTreeSet::new(),
            detail: format!("已解除旁路并推进至纪元 {}，等待重新握手", slot.epoch),
        })
    }

    pub fn terminate_bridge(
        &mut self,
        id: BridgeId,
        now_ms: u64,
    ) -> Result<WatchdogEvent, BridgeWatchdogError> {
        let slot = self
            .slots
            .get_mut(&id)
            .ok_or(BridgeWatchdogError::BridgeNotFound { id })?;
        ensure_monotonic(slot.last_checked_ms, now_ms)?;
        let from_phase = slot.phase;
        slot.phase = WatchdogPhase::Terminated;
        slot.last_checked_ms = now_ms;
        slot.restart_ready_at_ms = None;
        Ok(WatchdogEvent {
            bridge_id: id,
            timestamp_ms: now_ms,
            from_phase,
            to_phase: WatchdogPhase::Terminated,
            action: WatchdogAction::None,
            anomalies: BTreeSet::new(),
            detail: String::from("桥接实例已安全终止"),
        })
    }

    pub fn export_snapshot(&self) -> WatchdogMetricsSnapshot {
        let mut phase_counts = BTreeMap::new();
        let mut quarantined_ids = BTreeSet::new();
        let mut total_underruns = 0u64;
        let mut total_overruns = 0u64;
        let mut total_restarts = 0u64;

        for (id, slot) in &self.slots {
            *phase_counts.entry(slot.phase).or_insert(0) += 1;
            if slot.phase == WatchdogPhase::Quarantined {
                quarantined_ids.insert(*id);
            }
            total_underruns = total_underruns.saturating_add(slot.total_underruns);
            total_overruns = total_overruns.saturating_add(slot.total_overruns);
            total_restarts = total_restarts.saturating_add(u64::from(slot.total_restarts));
        }

        WatchdogMetricsSnapshot {
            total_bridges: self.slots.len(),
            phase_counts,
            quarantined_ids,
            total_underruns,
            total_overruns,
            total_restarts,
        }
    }

    pub fn validate_all_invariants(&self) -> Result<(), BridgeWatchdogError> {
        for slot in self.slots.values() {
            slot.layout.validate()?;
            slot.policy.validate()?;
            if !slot.geometry.cursors_are_cache_line_isolated()
                || !slot.geometry.regions_are_ordered_and_disjoint()
            {
                return Err(BridgeWatchdogError::LayoutOverflow);
            }
        }
        Ok(())
    }
}

fn align_up(value: usize, align: usize) -> Result<usize, BridgeWatchdogError> {
    if align == 0 || !align.is_power_of_two() {
        return Err(BridgeWatchdogError::LayoutOverflow);
    }
    let mask = align - 1;
    value
        .checked_add(mask)
        .map(|v| v & !mask)
        .ok_or(BridgeWatchdogError::LayoutOverflow)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn ensure_monotonic(previous_ms: u64, current_ms: u64) -> Result<(), BridgeWatchdogError> {
    if current_ms < previous_ms {
        return Err(BridgeWatchdogError::TimestampRegression {
            previous_ms,
            current_ms,
        });
    }
    Ok(())
}

fn utilization_bps(occupancy: u64, capacity: u64) -> u16 {
    if capacity == 0 {
        return 10_000;
    }
    let scaled = occupancy.saturating_mul(10_000) / capacity;
    scaled.min(10_000) as u16
}

#[cfg(test)]
mod tests;
