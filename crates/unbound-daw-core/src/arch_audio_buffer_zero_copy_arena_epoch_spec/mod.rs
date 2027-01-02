use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Epoch(u64);

impl Epoch {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }

    pub fn checked_add(self, delta: u64) -> Option<Self> {
        self.0.checked_add(delta).map(Self)
    }

    pub fn saturating_sub(self, other: Self) -> u64 {
        self.0.saturating_sub(other.0)
    }
}

impl fmt::Display for Epoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "纪元#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SlabId(u64);

impl SlabId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for SlabId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "内存块#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LeaseId(u64);

impl LeaseId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for LeaseId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "租约#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParticipantId(u64);

impl ParticipantId {
    pub fn new(value: u64) -> Self {
        Self(value)
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

impl fmt::Display for ParticipantId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "参与者#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SampleFormat {
    F32,
    F64,
    I24Packed,
    I32,
}

impl SampleFormat {
    pub fn bytes_per_sample(self) -> usize {
        match self {
            Self::F32 | Self::I32 => 4,
            Self::F64 => 8,
            Self::I24Packed => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::F32 => "32位浮点",
            Self::F64 => "64位浮点",
            Self::I24Packed => "24位紧缩整数",
            Self::I32 => "32位整数",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ParticipantRole {
    AudioRealtime,
    DspWorker,
    DiskStreamer,
    MeterReader,
    WaveformUi,
}

impl ParticipantRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioRealtime => "实时音频线程",
            Self::DspWorker => "DSP工作线程",
            Self::DiskStreamer => "磁盘流线程",
            Self::MeterReader => "电平表读取器",
            Self::WaveformUi => "波形界面读取器",
        }
    }

    pub fn is_realtime(self) -> bool {
        matches!(self, Self::AudioRealtime)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccessMode {
    ReadOnly,
    ExclusiveWrite,
}

impl AccessMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ReadOnly => "只读共享",
            Self::ExclusiveWrite => "独占写入",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlabState {
    Free,
    Active,
    Sealed,
    Retired { retire_epoch: Epoch },
    Reclaimed,
}

impl SlabState {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Free => "空闲可分配",
            Self::Active => "活跃写入或引用",
            Self::Sealed => "已封口共享",
            Self::Retired { .. } => "已退役待回收",
            Self::Reclaimed => "已回收",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BackpressureLevel {
    Normal,
    Elevated,
    Critical,
    Exhausted,
}

impl BackpressureLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Elevated => "轻微压力",
            Self::Critical => "高危背压",
            Self::Exhausted => "容量耗尽",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReclamationOutcome {
    Reclaimed,
    Recycled,
    WaitingGracePeriod,
    BlockedByActiveLease,
    BlockedByPinnedParticipant,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArenaEpochError {
    InvalidConfig {
        reason: String,
    },
    InvalidLayout {
        reason: String,
    },
    InvalidAlignment {
        alignment: usize,
    },
    SlabCapacityExceeded {
        requested: usize,
        capacity: usize,
    },
    SlabPoolExhausted {
        max_slabs: usize,
    },
    SlabNotFound {
        slab_id: SlabId,
    },
    SlabStateConflict {
        slab_id: SlabId,
        expected: &'static str,
        actual: &'static str,
    },
    GenerationMismatch {
        slab_id: SlabId,
        expected: u64,
        actual: u64,
    },
    SliceOutOfBounds {
        slab_id: SlabId,
        offset: usize,
        len: usize,
        limit: usize,
    },
    UnalignedOffset {
        offset: usize,
        alignment: usize,
    },
    ParticipantNotFound {
        participant_id: ParticipantId,
    },
    ParticipantLimitReached {
        max_participants: usize,
    },
    ParticipantAlreadyPinned {
        participant_id: ParticipantId,
    },
    ParticipantNotPinned {
        participant_id: ParticipantId,
    },
    ParticipantStillHoldsLeases {
        participant_id: ParticipantId,
        active_leases: usize,
    },
    LeaseNotFound {
        lease_id: LeaseId,
    },
    WriteLeaseConflict {
        slab_id: SlabId,
    },
    ReadLeaseBlocksWrite {
        slab_id: SlabId,
        active_readers: usize,
    },
    EpochOverflow {
        current: Epoch,
    },
    EpochRegression {
        current: Epoch,
        attempted: Epoch,
    },
    RetiredQueueFull {
        max_retired: usize,
    },
    ParticipantMismatch {
        lease_id: LeaseId,
        expected: ParticipantId,
        actual: ParticipantId,
    },
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for ArenaEpochError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { reason } => write!(f, "内存区配置无效：{}", reason),
            Self::InvalidLayout { reason } => write!(f, "音频缓冲布局无效：{}", reason),
            Self::InvalidAlignment { alignment } => {
                write!(f, "对齐字节数无效：{}（必须为非零二的幂）", alignment)
            }
            Self::SlabCapacityExceeded {
                requested,
                capacity,
            } => write!(f, "请求字节数 {} 超出内存块容量 {}", requested, capacity),
            Self::SlabPoolExhausted { max_slabs } => {
                write!(f, "内存块池已达上限 {}，无法继续分配", max_slabs)
            }
            Self::SlabNotFound { slab_id } => write!(f, "未找到目标内存块：{}", slab_id),
            Self::SlabStateConflict {
                slab_id,
                expected,
                actual,
            } => write!(
                f,
                "{} 状态冲突：期望 {}，实际为 {}",
                slab_id, expected, actual
            ),
            Self::GenerationMismatch {
                slab_id,
                expected,
                actual,
            } => write!(
                f,
                "{} 代际不匹配：期望第 {} 代，实际为第 {} 代",
                slab_id, expected, actual
            ),
            Self::SliceOutOfBounds {
                slab_id,
                offset,
                len,
                limit,
            } => write!(
                f,
                "{} 零拷贝切片越界：偏移 {} 加长度 {} 超出上限 {}",
                slab_id, offset, len, limit
            ),
            Self::UnalignedOffset { offset, alignment } => {
                write!(f, "切片偏移 {} 未按 {} 字节对齐", offset, alignment)
            }
            Self::ParticipantNotFound { participant_id } => {
                write!(f, "未找到注册参与者：{}", participant_id)
            }
            Self::ParticipantLimitReached { max_participants } => {
                write!(f, "参与者数量已达上限 {}", max_participants)
            }
            Self::ParticipantAlreadyPinned { participant_id } => {
                write!(f, "{} 已处于固定临界区", participant_id)
            }
            Self::ParticipantNotPinned { participant_id } => {
                write!(f, "{} 当前未进入固定临界区", participant_id)
            }
            Self::ParticipantStillHoldsLeases {
                participant_id,
                active_leases,
            } => write!(
                f,
                "{} 仍持有 {} 个活跃租约，禁止注销",
                participant_id, active_leases
            ),
            Self::LeaseNotFound { lease_id } => write!(f, "未找到活跃租约：{}", lease_id),
            Self::WriteLeaseConflict { slab_id } => {
                write!(f, "{} 已存在独占写入租约，禁止并发写入", slab_id)
            }
            Self::ReadLeaseBlocksWrite {
                slab_id,
                active_readers,
            } => write!(
                f,
                "{} 当前有 {} 个只读租约，禁止获取独占写入权",
                slab_id, active_readers
            ),
            Self::EpochOverflow { current } => {
                write!(f, "{} 已达计数器上限，无法继续推进", current)
            }
            Self::EpochRegression { current, attempted } => {
                write!(
                    f,
                    "检测到纪元回退：当前 {}，尝试写入 {}",
                    current, attempted
                )
            }
            Self::RetiredQueueFull { max_retired } => {
                write!(f, "待回收队列已达上限 {}，请先推进纪元并回收", max_retired)
            }
            Self::ParticipantMismatch {
                lease_id,
                expected,
                actual,
            } => write!(
                f,
                "{} 归属参与者不匹配：期望 {}，实际为 {}",
                lease_id, expected, actual
            ),
            Self::InvariantViolation { detail } => {
                write!(f, "零拷贝内存区不变量校验失败：{}", detail)
            }
        }
    }
}

impl std::error::Error for ArenaEpochError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaConfig {
    pub default_slab_bytes: usize,
    pub block_alignment: usize,
    pub max_slabs: usize,
    pub max_participants: usize,
    pub max_retired_slabs: usize,
    pub grace_epochs: u64,
    pub stale_epoch_lag_threshold: u64,
    pub min_spare_slabs: usize,
    pub auto_recycle_reclaimed: bool,
    pub max_audit_entries: usize,
}

impl ArenaConfig {
    pub fn studio_default() -> Self {
        Self {
            default_slab_bytes: 262_144,
            block_alignment: 64,
            max_slabs: 64,
            max_participants: 32,
            max_retired_slabs: 48,
            grace_epochs: 2,
            stale_epoch_lag_threshold: 8,
            min_spare_slabs: 4,
            auto_recycle_reclaimed: true,
            max_audit_entries: 512,
        }
    }

    pub fn validate(&self) -> Result<(), ArenaEpochError> {
        if self.block_alignment == 0 || !self.block_alignment.is_power_of_two() {
            return Err(ArenaEpochError::InvalidAlignment {
                alignment: self.block_alignment,
            });
        }
        if self.default_slab_bytes == 0 {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "默认内存块字节数必须大于零".to_string(),
            });
        }
        if self.default_slab_bytes % self.block_alignment != 0 {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "默认内存块字节数必须对齐字节数的整数倍".to_string(),
            });
        }
        if self.max_slabs == 0 {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "最大内存块数量必须大于零".to_string(),
            });
        }
        if self.max_participants == 0 {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "最大参与者数量必须大于零".to_string(),
            });
        }
        if self.max_retired_slabs == 0 || self.max_retired_slabs > self.max_slabs {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "待回收队列上限必须大于零且不超过最大内存块数量".to_string(),
            });
        }
        if self.grace_epochs == 0 {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "宽限纪元数必须大于零以保障无锁读取安全".to_string(),
            });
        }
        if self.stale_epoch_lag_threshold <= self.grace_epochs {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "陈旧参与者滞后阈值必须严格大于宽限纪元数".to_string(),
            });
        }
        if self.min_spare_slabs > self.max_slabs {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "最小备用内存块数量不能超过最大内存块数量".to_string(),
            });
        }
        if self.max_audit_entries == 0 {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "审计日志容量上限必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BufferLayout {
    pub frames: usize,
    pub channels: usize,
    pub sample_format: SampleFormat,
    pub alignment: usize,
}

impl BufferLayout {
    pub fn new(
        frames: usize,
        channels: usize,
        sample_format: SampleFormat,
        alignment: usize,
    ) -> Result<Self, ArenaEpochError> {
        if alignment == 0 || !alignment.is_power_of_two() {
            return Err(ArenaEpochError::InvalidAlignment { alignment });
        }
        if frames == 0 {
            return Err(ArenaEpochError::InvalidLayout {
                reason: "帧数必须大于零".to_string(),
            });
        }
        if channels == 0 || channels > 256 {
            return Err(ArenaEpochError::InvalidLayout {
                reason: format!("声道数 {} 超出有效范围 1..=256", channels),
            });
        }
        let layout = Self {
            frames,
            channels,
            sample_format,
            alignment,
        };
        let _ = layout.aligned_bytes()?;
        Ok(layout)
    }

    pub fn raw_bytes(&self) -> Result<usize, ArenaEpochError> {
        let per_frame = self
            .channels
            .checked_mul(self.sample_format.bytes_per_sample())
            .ok_or_else(|| ArenaEpochError::InvalidLayout {
                reason: "每帧字节数计算溢出".to_string(),
            })?;
        self.frames
            .checked_mul(per_frame)
            .ok_or_else(|| ArenaEpochError::InvalidLayout {
                reason: "缓冲总字节数计算溢出".to_string(),
            })
    }

    pub fn aligned_bytes(&self) -> Result<usize, ArenaEpochError> {
        let raw = self.raw_bytes()?;
        align_up(raw, self.alignment)
    }
}

pub fn align_up(value: usize, alignment: usize) -> Result<usize, ArenaEpochError> {
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(ArenaEpochError::InvalidAlignment { alignment });
    }
    let mask = alignment - 1;
    let sum = value
        .checked_add(mask)
        .ok_or_else(|| ArenaEpochError::InvalidLayout {
            reason: "对齐计算发生整数溢出".to_string(),
        })?;
    Ok(sum & !mask)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ZeroCopySliceRef {
    pub slab_id: SlabId,
    pub generation: u64,
    pub offset_bytes: usize,
    pub len_bytes: usize,
    pub frames: usize,
    pub channels: usize,
    pub sample_format: SampleFormat,
    pub alignment: usize,
    pub issued_epoch: Epoch,
}

impl ZeroCopySliceRef {
    pub fn end_bytes(&self) -> Result<usize, ArenaEpochError> {
        self.offset_bytes
            .checked_add(self.len_bytes)
            .ok_or_else(|| ArenaEpochError::InvalidLayout {
                reason: "切片结束偏移计算溢出".to_string(),
            })
    }

    pub fn subslice(
        &self,
        rel_offset_frames: usize,
        frame_count: usize,
        current_epoch: Epoch,
    ) -> Result<Self, ArenaEpochError> {
        if frame_count == 0 {
            return Err(ArenaEpochError::InvalidLayout {
                reason: "子切片帧数必须大于零".to_string(),
            });
        }
        let end_frame = rel_offset_frames.checked_add(frame_count).ok_or_else(|| {
            ArenaEpochError::InvalidLayout {
                reason: "子切片帧范围计算溢出".to_string(),
            }
        })?;
        if end_frame > self.frames {
            return Err(ArenaEpochError::SliceOutOfBounds {
                slab_id: self.slab_id,
                offset: rel_offset_frames,
                len: frame_count,
                limit: self.frames,
            });
        }
        let frame_stride = self
            .channels
            .checked_mul(self.sample_format.bytes_per_sample())
            .ok_or_else(|| ArenaEpochError::InvalidLayout {
                reason: "子切片帧步长计算溢出".to_string(),
            })?;
        let rel_bytes = rel_offset_frames.checked_mul(frame_stride).ok_or_else(|| {
            ArenaEpochError::InvalidLayout {
                reason: "子切片相对偏移计算溢出".to_string(),
            }
        })?;
        let sub_len = frame_count.checked_mul(frame_stride).ok_or_else(|| {
            ArenaEpochError::InvalidLayout {
                reason: "子切片字节长度计算溢出".to_string(),
            }
        })?;
        let new_offset = self.offset_bytes.checked_add(rel_bytes).ok_or_else(|| {
            ArenaEpochError::InvalidLayout {
                reason: "子切片绝对偏移计算溢出".to_string(),
            }
        })?;
        if new_offset % self.alignment != 0 {
            return Err(ArenaEpochError::UnalignedOffset {
                offset: new_offset,
                alignment: self.alignment,
            });
        }
        let parent_end = self.end_bytes()?;
        let sub_end =
            new_offset
                .checked_add(sub_len)
                .ok_or_else(|| ArenaEpochError::InvalidLayout {
                    reason: "子切片结束位置计算溢出".to_string(),
                })?;
        if sub_end > parent_end {
            return Err(ArenaEpochError::SliceOutOfBounds {
                slab_id: self.slab_id,
                offset: new_offset,
                len: sub_len,
                limit: parent_end,
            });
        }
        Ok(Self {
            slab_id: self.slab_id,
            generation: self.generation,
            offset_bytes: new_offset,
            len_bytes: sub_len,
            frames: frame_count,
            channels: self.channels,
            sample_format: self.sample_format,
            alignment: self.alignment,
            issued_epoch: current_epoch,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaSlab {
    pub id: SlabId,
    pub generation: u64,
    pub capacity_bytes: usize,
    pub used_bytes: usize,
    pub alignment: usize,
    pub state: SlabState,
    pub allocated_epoch: Epoch,
    pub sealed_epoch: Option<Epoch>,
    pub active_readers: usize,
    pub has_exclusive_writer: bool,
    pub tag: String,
    pub content_checksum: u64,
}

impl ArenaSlab {
    pub fn has_active_leases(&self) -> bool {
        self.active_readers > 0 || self.has_exclusive_writer
    }

    pub fn utilization_bps(&self) -> u32 {
        if self.capacity_bytes == 0 {
            return 0;
        }
        let scaled = (self.used_bytes as u128).saturating_mul(10_000);
        let ratio = scaled / (self.capacity_bytes as u128);
        ratio.min(10_000) as u32
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferLease {
    pub lease_id: LeaseId,
    pub participant_id: ParticipantId,
    pub slice: ZeroCopySliceRef,
    pub access_mode: AccessMode,
    pub acquired_epoch: Epoch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParticipantSlot {
    pub id: ParticipantId,
    pub name: String,
    pub role: ParticipantRole,
    pub pin_depth: usize,
    pub pinned_epoch: Option<Epoch>,
    pub last_seen_epoch: Epoch,
    pub active_leases: BTreeSet<LeaseId>,
    pub total_pins: u64,
    pub total_releases: u64,
}

impl ParticipantSlot {
    pub fn is_pinned(&self) -> bool {
        self.pin_depth > 0
    }

    pub fn epoch_lag(&self, global_epoch: Epoch) -> u64 {
        match self.pinned_epoch {
            Some(ep) => global_epoch.saturating_sub(ep),
            None => 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetiredSlabRecord {
    pub slab_id: SlabId,
    pub generation: u64,
    pub retire_epoch: Epoch,
    pub eligible_epoch: Epoch,
    pub size_bytes: usize,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclamationDecision {
    pub slab_id: SlabId,
    pub generation: u64,
    pub outcome: ReclamationOutcome,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclaimBatchReport {
    pub global_epoch: Epoch,
    pub min_pinned_epoch: Option<Epoch>,
    pub inspected: usize,
    pub reclaimed: usize,
    pub recycled: usize,
    pub waiting_grace: usize,
    pub blocked_by_lease: usize,
    pub blocked_by_pin: usize,
    pub freed_bytes: usize,
    pub stale_participants: Vec<ParticipantId>,
    pub decisions: Vec<ReclamationDecision>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEvent {
    pub seq: u64,
    pub epoch: Epoch,
    pub category: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaTelemetry {
    pub total_allocations: u64,
    pub total_seals: u64,
    pub total_zero_copy_shares: u64,
    pub total_retires: u64,
    pub total_reclaims: u64,
    pub total_recycles: u64,
    pub total_epoch_advances: u64,
    pub peak_active_slabs: usize,
    pub peak_retired_slabs: usize,
    pub peak_active_leases: usize,
    pub total_bytes_reclaimed: u64,
    pub stale_participant_warnings: u64,
}

impl ArenaTelemetry {
    pub fn empty() -> Self {
        Self {
            total_allocations: 0,
            total_seals: 0,
            total_zero_copy_shares: 0,
            total_retires: 0,
            total_reclaims: 0,
            total_recycles: 0,
            total_epoch_advances: 0,
            peak_active_slabs: 0,
            peak_retired_slabs: 0,
            peak_active_leases: 0,
            total_bytes_reclaimed: 0,
            stale_participant_warnings: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaAuditReport {
    pub global_epoch: Epoch,
    pub is_clean: bool,
    pub health_score_bps: u32,
    pub backpressure: BackpressureLevel,
    pub slab_count: usize,
    pub free_slab_count: usize,
    pub active_slab_count: usize,
    pub sealed_slab_count: usize,
    pub retired_slab_count: usize,
    pub reclaimed_slab_count: usize,
    pub active_lease_count: usize,
    pub pinned_participant_count: usize,
    pub stale_participants: Vec<ParticipantId>,
    pub findings: Vec<String>,
    pub fingerprint_fnv1a: u64,
}

#[derive(Debug, Clone)]
pub struct ArenaEpochCoordinator {
    config: ArenaConfig,
    global_epoch: Epoch,
    next_slab_id: u64,
    next_lease_id: u64,
    next_participant_id: u64,
    next_audit_seq: u64,
    slabs: BTreeMap<SlabId, ArenaSlab>,
    free_pool: BTreeSet<SlabId>,
    retired_queue: BTreeMap<SlabId, RetiredSlabRecord>,
    leases: BTreeMap<LeaseId, BufferLease>,
    participants: BTreeMap<ParticipantId, ParticipantSlot>,
    audit_log: Vec<AuditEvent>,
    telemetry: ArenaTelemetry,
}

impl ArenaEpochCoordinator {
    pub fn new(config: ArenaConfig) -> Result<Self, ArenaEpochError> {
        config.validate()?;
        Ok(Self {
            config,
            global_epoch: Epoch::new(1),
            next_slab_id: 1,
            next_lease_id: 1,
            next_participant_id: 1,
            next_audit_seq: 1,
            slabs: BTreeMap::new(),
            free_pool: BTreeSet::new(),
            retired_queue: BTreeMap::new(),
            leases: BTreeMap::new(),
            participants: BTreeMap::new(),
            audit_log: Vec::new(),
            telemetry: ArenaTelemetry::empty(),
        })
    }

    pub fn config(&self) -> &ArenaConfig {
        &self.config
    }

    pub fn global_epoch(&self) -> Epoch {
        self.global_epoch
    }

    pub fn telemetry(&self) -> &ArenaTelemetry {
        &self.telemetry
    }

    pub fn audit_log(&self) -> &[AuditEvent] {
        &self.audit_log
    }

    pub fn slab(&self, slab_id: SlabId) -> Option<&ArenaSlab> {
        self.slabs.get(&slab_id)
    }

    pub fn participant(&self, participant_id: ParticipantId) -> Option<&ParticipantSlot> {
        self.participants.get(&participant_id)
    }

    pub fn lease(&self, lease_id: LeaseId) -> Option<&BufferLease> {
        self.leases.get(&lease_id)
    }

    pub fn free_slab_count(&self) -> usize {
        self.free_pool.len()
    }

    pub fn retired_slab_count(&self) -> usize {
        self.retired_queue.len()
    }

    pub fn active_lease_count(&self) -> usize {
        self.leases.len()
    }

    pub fn register_participant(
        &mut self,
        name: &str,
        role: ParticipantRole,
    ) -> Result<ParticipantId, ArenaEpochError> {
        if self.participants.len() >= self.config.max_participants {
            return Err(ArenaEpochError::ParticipantLimitReached {
                max_participants: self.config.max_participants,
            });
        }
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(ArenaEpochError::InvalidConfig {
                reason: "参与者名称不能为空".to_string(),
            });
        }
        let id = ParticipantId::new(self.next_participant_id);
        self.next_participant_id = self.next_participant_id.saturating_add(1);
        let slot = ParticipantSlot {
            id,
            name: trimmed.to_string(),
            role,
            pin_depth: 0,
            pinned_epoch: None,
            last_seen_epoch: self.global_epoch,
            active_leases: BTreeSet::new(),
            total_pins: 0,
            total_releases: 0,
        };
        self.participants.insert(id, slot);
        self.record_audit(
            "参与者注册",
            format!("已注册 {}（{}，角色：{}）", id, trimmed, role.label_zh()),
        );
        Ok(id)
    }

    pub fn unregister_participant(
        &mut self,
        participant_id: ParticipantId,
    ) -> Result<(), ArenaEpochError> {
        let slot = self
            .participants
            .get(&participant_id)
            .ok_or(ArenaEpochError::ParticipantNotFound { participant_id })?;
        if slot.is_pinned() {
            return Err(ArenaEpochError::ParticipantAlreadyPinned { participant_id });
        }
        if !slot.active_leases.is_empty() {
            return Err(ArenaEpochError::ParticipantStillHoldsLeases {
                participant_id,
                active_leases: slot.active_leases.len(),
            });
        }
        self.participants.remove(&participant_id);
        self.record_audit("参与者注销", format!("已注销 {}", participant_id));
        Ok(())
    }

    pub fn pin_participant(
        &mut self,
        participant_id: ParticipantId,
    ) -> Result<Epoch, ArenaEpochError> {
        let global = self.global_epoch;
        let slot = self
            .participants
            .get_mut(&participant_id)
            .ok_or(ArenaEpochError::ParticipantNotFound { participant_id })?;
        if slot.pin_depth == 0 {
            slot.pinned_epoch = Some(global);
        }
        slot.pin_depth = slot.pin_depth.saturating_add(1);
        slot.last_seen_epoch = global;
        slot.total_pins = slot.total_pins.saturating_add(1);
        let pinned = slot.pinned_epoch.unwrap_or(global);
        Ok(pinned)
    }

    pub fn repin_participant(
        &mut self,
        participant_id: ParticipantId,
    ) -> Result<Epoch, ArenaEpochError> {
        let global = self.global_epoch;
        let slot = self
            .participants
            .get_mut(&participant_id)
            .ok_or(ArenaEpochError::ParticipantNotFound { participant_id })?;
        if slot.pin_depth == 0 {
            return Err(ArenaEpochError::ParticipantNotPinned { participant_id });
        }
        if let Some(prev) = slot.pinned_epoch
            && prev > global
        {
            return Err(ArenaEpochError::EpochRegression {
                current: prev,
                attempted: global,
            });
        }
        slot.pinned_epoch = Some(global);
        slot.last_seen_epoch = global;
        Ok(global)
    }

    pub fn unpin_participant(
        &mut self,
        participant_id: ParticipantId,
    ) -> Result<(), ArenaEpochError> {
        let global = self.global_epoch;
        let slot = self
            .participants
            .get_mut(&participant_id)
            .ok_or(ArenaEpochError::ParticipantNotFound { participant_id })?;
        if slot.pin_depth == 0 {
            return Err(ArenaEpochError::ParticipantNotPinned { participant_id });
        }
        slot.pin_depth -= 1;
        slot.last_seen_epoch = global;
        if slot.pin_depth == 0 {
            slot.pinned_epoch = None;
        }
        Ok(())
    }

    pub fn advance_epoch(&mut self) -> Result<Epoch, ArenaEpochError> {
        let next = self
            .global_epoch
            .checked_add(1)
            .ok_or(ArenaEpochError::EpochOverflow {
                current: self.global_epoch,
            })?;
        self.global_epoch = next;
        self.telemetry.total_epoch_advances = self.telemetry.total_epoch_advances.saturating_add(1);
        Ok(next)
    }

    pub fn min_pinned_epoch(&self) -> Option<Epoch> {
        self.participants
            .values()
            .filter_map(|p| if p.is_pinned() { p.pinned_epoch } else { None })
            .min()
    }

    pub fn stale_participants(&self) -> Vec<ParticipantId> {
        self.participants
            .values()
            .filter(|p| {
                p.is_pinned()
                    && p.epoch_lag(self.global_epoch) >= self.config.stale_epoch_lag_threshold
            })
            .map(|p| p.id)
            .collect()
    }

    pub fn allocate_slab_for_layout(
        &mut self,
        layout: &BufferLayout,
        tag: &str,
    ) -> Result<ZeroCopySliceRef, ArenaEpochError> {
        let required = layout.aligned_bytes()?;
        if layout.alignment > self.config.block_alignment {
            return Err(ArenaEpochError::InvalidConfig {
                reason: format!(
                    "布局对齐 {} 大于内存区默认对齐 {}",
                    layout.alignment, self.config.block_alignment
                ),
            });
        }
        let capacity = self.config.default_slab_bytes;
        if required > capacity {
            return Err(ArenaEpochError::SlabCapacityExceeded {
                requested: required,
                capacity,
            });
        }

        let slab_id = if let Some(reused_id) = self.free_pool.pop_first() {
            let slab = self
                .slabs
                .get_mut(&reused_id)
                .ok_or(ArenaEpochError::SlabNotFound { slab_id: reused_id })?;
            slab.generation = slab.generation.saturating_add(1);
            slab.used_bytes = required;
            slab.alignment = layout.alignment;
            slab.state = SlabState::Active;
            slab.allocated_epoch = self.global_epoch;
            slab.sealed_epoch = None;
            slab.active_readers = 0;
            slab.has_exclusive_writer = false;
            slab.tag = tag.trim().to_string();
            slab.content_checksum = compute_slab_checksum(
                reused_id,
                slab.generation,
                required,
                layout.frames,
                layout.channels,
            );
            reused_id
        } else {
            if self.slabs.len() >= self.config.max_slabs {
                return Err(ArenaEpochError::SlabPoolExhausted {
                    max_slabs: self.config.max_slabs,
                });
            }
            let id = SlabId::new(self.next_slab_id);
            self.next_slab_id = self.next_slab_id.saturating_add(1);
            let checksum = compute_slab_checksum(id, 1, required, layout.frames, layout.channels);
            let slab = ArenaSlab {
                id,
                generation: 1,
                capacity_bytes: capacity,
                used_bytes: required,
                alignment: layout.alignment,
                state: SlabState::Active,
                allocated_epoch: self.global_epoch,
                sealed_epoch: None,
                active_readers: 0,
                has_exclusive_writer: false,
                tag: tag.trim().to_string(),
                content_checksum: checksum,
            };
            self.slabs.insert(id, slab);
            id
        };

        self.telemetry.total_allocations = self.telemetry.total_allocations.saturating_add(1);
        let active_now = self
            .slabs
            .values()
            .filter(|s| matches!(s.state, SlabState::Active | SlabState::Sealed))
            .count();
        if active_now > self.telemetry.peak_active_slabs {
            self.telemetry.peak_active_slabs = active_now;
        }

        let (generation, tag_copy) = {
            let slab_ref = self
                .slabs
                .get(&slab_id)
                .ok_or(ArenaEpochError::SlabNotFound { slab_id })?;
            (slab_ref.generation, slab_ref.tag.clone())
        };
        self.record_audit(
            "内存块分配",
            format!(
                "已分配 {}（第 {} 代，{} 字节，标签：{}）",
                slab_id, generation, required, tag_copy
            ),
        );
        Ok(ZeroCopySliceRef {
            slab_id,
            generation,
            offset_bytes: 0,
            len_bytes: required,
            frames: layout.frames,
            channels: layout.channels,
            sample_format: layout.sample_format,
            alignment: layout.alignment,
            issued_epoch: self.global_epoch,
        })
    }

    pub fn acquire_write_lease(
        &mut self,
        participant_id: ParticipantId,
        slice: &ZeroCopySliceRef,
    ) -> Result<LeaseId, ArenaEpochError> {
        if !self.participants.contains_key(&participant_id) {
            return Err(ArenaEpochError::ParticipantNotFound { participant_id });
        }
        self.validate_slice_against_slab(slice)?;
        let slab = self
            .slabs
            .get(&slice.slab_id)
            .ok_or(ArenaEpochError::SlabNotFound {
                slab_id: slice.slab_id,
            })?;
        if !matches!(slab.state, SlabState::Active) {
            return Err(ArenaEpochError::SlabStateConflict {
                slab_id: slice.slab_id,
                expected: "活跃写入或引用",
                actual: slab.state.label_zh(),
            });
        }
        if slab.has_exclusive_writer {
            return Err(ArenaEpochError::WriteLeaseConflict {
                slab_id: slice.slab_id,
            });
        }
        if slab.active_readers > 0 {
            return Err(ArenaEpochError::ReadLeaseBlocksWrite {
                slab_id: slice.slab_id,
                active_readers: slab.active_readers,
            });
        }

        let lease_id = LeaseId::new(self.next_lease_id);
        self.next_lease_id = self.next_lease_id.saturating_add(1);
        let lease = BufferLease {
            lease_id,
            participant_id,
            slice: slice.clone(),
            access_mode: AccessMode::ExclusiveWrite,
            acquired_epoch: self.global_epoch,
        };
        if let Some(slab_mut) = self.slabs.get_mut(&slice.slab_id) {
            slab_mut.has_exclusive_writer = true;
        }
        if let Some(slot) = self.participants.get_mut(&participant_id) {
            slot.active_leases.insert(lease_id);
            slot.last_seen_epoch = self.global_epoch;
        }
        self.leases.insert(lease_id, lease);
        self.update_peak_leases();
        Ok(lease_id)
    }

    pub fn acquire_read_lease(
        &mut self,
        participant_id: ParticipantId,
        slice: &ZeroCopySliceRef,
    ) -> Result<LeaseId, ArenaEpochError> {
        if !self.participants.contains_key(&participant_id) {
            return Err(ArenaEpochError::ParticipantNotFound { participant_id });
        }
        self.validate_slice_against_slab(slice)?;
        let slab = self
            .slabs
            .get(&slice.slab_id)
            .ok_or(ArenaEpochError::SlabNotFound {
                slab_id: slice.slab_id,
            })?;
        if !matches!(slab.state, SlabState::Sealed | SlabState::Retired { .. }) {
            return Err(ArenaEpochError::SlabStateConflict {
                slab_id: slice.slab_id,
                expected: "已封口共享或已退役待回收",
                actual: slab.state.label_zh(),
            });
        }
        if slab.has_exclusive_writer {
            return Err(ArenaEpochError::WriteLeaseConflict {
                slab_id: slice.slab_id,
            });
        }

        let lease_id = LeaseId::new(self.next_lease_id);
        self.next_lease_id = self.next_lease_id.saturating_add(1);
        let lease = BufferLease {
            lease_id,
            participant_id,
            slice: slice.clone(),
            access_mode: AccessMode::ReadOnly,
            acquired_epoch: self.global_epoch,
        };
        if let Some(slab_mut) = self.slabs.get_mut(&slice.slab_id) {
            slab_mut.active_readers = slab_mut.active_readers.saturating_add(1);
        }
        if let Some(slot) = self.participants.get_mut(&participant_id) {
            slot.active_leases.insert(lease_id);
            slot.last_seen_epoch = self.global_epoch;
        }
        self.leases.insert(lease_id, lease);
        self.telemetry.total_zero_copy_shares =
            self.telemetry.total_zero_copy_shares.saturating_add(1);
        self.update_peak_leases();
        Ok(lease_id)
    }

    pub fn release_lease(
        &mut self,
        participant_id: ParticipantId,
        lease_id: LeaseId,
    ) -> Result<(), ArenaEpochError> {
        let lease = self
            .leases
            .get(&lease_id)
            .ok_or(ArenaEpochError::LeaseNotFound { lease_id })?;
        if lease.participant_id != participant_id {
            return Err(ArenaEpochError::ParticipantMismatch {
                lease_id,
                expected: lease.participant_id,
                actual: participant_id,
            });
        }
        let slab_id = lease.slice.slab_id;
        let mode = lease.access_mode;
        self.leases.remove(&lease_id);
        if let Some(slab) = self.slabs.get_mut(&slab_id) {
            match mode {
                AccessMode::ExclusiveWrite => {
                    slab.has_exclusive_writer = false;
                }
                AccessMode::ReadOnly => {
                    slab.active_readers = slab.active_readers.saturating_sub(1);
                }
            }
        }
        if let Some(slot) = self.participants.get_mut(&participant_id) {
            slot.active_leases.remove(&lease_id);
            slot.total_releases = slot.total_releases.saturating_add(1);
            slot.last_seen_epoch = self.global_epoch;
        }
        Ok(())
    }

    pub fn seal_slab(&mut self, slab_id: SlabId) -> Result<Epoch, ArenaEpochError> {
        let epoch = self.global_epoch;
        let slab = self
            .slabs
            .get_mut(&slab_id)
            .ok_or(ArenaEpochError::SlabNotFound { slab_id })?;
        if !matches!(slab.state, SlabState::Active) {
            return Err(ArenaEpochError::SlabStateConflict {
                slab_id,
                expected: "活跃写入或引用",
                actual: slab.state.label_zh(),
            });
        }
        if slab.has_exclusive_writer {
            return Err(ArenaEpochError::WriteLeaseConflict { slab_id });
        }
        slab.state = SlabState::Sealed;
        slab.sealed_epoch = Some(epoch);
        self.telemetry.total_seals = self.telemetry.total_seals.saturating_add(1);
        self.record_audit(
            "内存块封口",
            format!("{} 已在 {} 封口转为只读共享", slab_id, epoch),
        );
        Ok(epoch)
    }

    pub fn seal_and_share_zero_copy(
        &mut self,
        writer: ParticipantId,
        write_lease_id: LeaseId,
        readers: &[ParticipantId],
    ) -> Result<Vec<LeaseId>, ArenaEpochError> {
        let slice = self
            .leases
            .get(&write_lease_id)
            .ok_or(ArenaEpochError::LeaseNotFound {
                lease_id: write_lease_id,
            })?
            .slice
            .clone();
        self.release_lease(writer, write_lease_id)?;
        self.seal_slab(slice.slab_id)?;
        let mut issued = Vec::with_capacity(readers.len());
        for &reader_id in readers {
            let lease_id = self.acquire_read_lease(reader_id, &slice)?;
            issued.push(lease_id);
        }
        Ok(issued)
    }

    pub fn retire_slab(&mut self, slab_id: SlabId, reason: &str) -> Result<Epoch, ArenaEpochError> {
        if self.retired_queue.len() >= self.config.max_retired_slabs {
            return Err(ArenaEpochError::RetiredQueueFull {
                max_retired: self.config.max_retired_slabs,
            });
        }
        let retire_epoch = self.global_epoch;
        let eligible_epoch = retire_epoch.checked_add(self.config.grace_epochs).ok_or(
            ArenaEpochError::EpochOverflow {
                current: retire_epoch,
            },
        )?;
        let slab = self
            .slabs
            .get_mut(&slab_id)
            .ok_or(ArenaEpochError::SlabNotFound { slab_id })?;
        if !matches!(slab.state, SlabState::Sealed | SlabState::Active) {
            return Err(ArenaEpochError::SlabStateConflict {
                slab_id,
                expected: "已封口共享或活跃写入或引用",
                actual: slab.state.label_zh(),
            });
        }
        if slab.has_exclusive_writer {
            return Err(ArenaEpochError::WriteLeaseConflict { slab_id });
        }
        let generation = slab.generation;
        let size_bytes = slab.used_bytes;
        slab.state = SlabState::Retired { retire_epoch };
        let record = RetiredSlabRecord {
            slab_id,
            generation,
            retire_epoch,
            eligible_epoch,
            size_bytes,
            reason: reason.trim().to_string(),
        };
        self.retired_queue.insert(slab_id, record);
        self.telemetry.total_retires = self.telemetry.total_retires.saturating_add(1);
        if self.retired_queue.len() > self.telemetry.peak_retired_slabs {
            self.telemetry.peak_retired_slabs = self.retired_queue.len();
        }
        self.record_audit(
            "内存块退役",
            format!(
                "{}（第 {} 代）已在 {} 退役，最早回收纪元 {}，原因：{}",
                slab_id,
                generation,
                retire_epoch,
                eligible_epoch,
                reason.trim()
            ),
        );
        Ok(eligible_epoch)
    }

    pub fn reclaim_eligible(&mut self) -> ReclaimBatchReport {
        let global_epoch = self.global_epoch;
        let min_pinned_epoch = self.min_pinned_epoch();
        let stale_participants = self.stale_participants();
        if !stale_participants.is_empty() {
            self.telemetry.stale_participant_warnings = self
                .telemetry
                .stale_participant_warnings
                .saturating_add(stale_participants.len() as u64);
        }

        let candidates: Vec<RetiredSlabRecord> = self.retired_queue.values().cloned().collect();
        let mut decisions = Vec::with_capacity(candidates.len());
        let mut to_remove = Vec::new();
        let mut reclaimed = 0usize;
        let mut recycled = 0usize;
        let mut waiting_grace = 0usize;
        let mut blocked_by_lease = 0usize;
        let mut blocked_by_pin = 0usize;
        let mut freed_bytes = 0usize;

        for record in &candidates {
            let Some(slab) = self.slabs.get(&record.slab_id) else {
                to_remove.push(record.slab_id);
                continue;
            };
            if global_epoch < record.eligible_epoch {
                waiting_grace += 1;
                decisions.push(ReclamationDecision {
                    slab_id: record.slab_id,
                    generation: record.generation,
                    outcome: ReclamationOutcome::WaitingGracePeriod,
                    detail: format!(
                        "当前 {} 早于最早回收纪元 {}",
                        global_epoch, record.eligible_epoch
                    ),
                });
                continue;
            }
            if slab.has_active_leases() {
                blocked_by_lease += 1;
                decisions.push(ReclamationDecision {
                    slab_id: record.slab_id,
                    generation: record.generation,
                    outcome: ReclamationOutcome::BlockedByActiveLease,
                    detail: format!("仍存在 {} 个活跃只读租约", slab.active_readers),
                });
                continue;
            }
            if let Some(min_pin) = min_pinned_epoch
                && min_pin < record.eligible_epoch
            {
                blocked_by_pin += 1;
                decisions.push(ReclamationDecision {
                    slab_id: record.slab_id,
                    generation: record.generation,
                    outcome: ReclamationOutcome::BlockedByPinnedParticipant,
                    detail: format!(
                        "存在滞后固定参与者（最低固定 {} < 安全回收 {}）",
                        min_pin, record.eligible_epoch
                    ),
                });
                continue;
            }

            to_remove.push(record.slab_id);
            freed_bytes = freed_bytes.saturating_add(record.size_bytes);
            if self.config.auto_recycle_reclaimed {
                if let Some(slab_mut) = self.slabs.get_mut(&record.slab_id) {
                    slab_mut.state = SlabState::Free;
                    slab_mut.used_bytes = 0;
                    slab_mut.sealed_epoch = None;
                    slab_mut.content_checksum = 0;
                }
                self.free_pool.insert(record.slab_id);
                recycled += 1;
                self.telemetry.total_recycles = self.telemetry.total_recycles.saturating_add(1);
                decisions.push(ReclamationDecision {
                    slab_id: record.slab_id,
                    generation: record.generation,
                    outcome: ReclamationOutcome::Recycled,
                    detail: "已通过纪元安全屏障并回收到空闲池".to_string(),
                });
            } else {
                if let Some(slab_mut) = self.slabs.get_mut(&record.slab_id) {
                    slab_mut.state = SlabState::Reclaimed;
                    slab_mut.used_bytes = 0;
                    slab_mut.sealed_epoch = None;
                    slab_mut.content_checksum = 0;
                }
                reclaimed += 1;
                decisions.push(ReclamationDecision {
                    slab_id: record.slab_id,
                    generation: record.generation,
                    outcome: ReclamationOutcome::Reclaimed,
                    detail: "已通过纪元安全屏障并标记回收".to_string(),
                });
            }
            self.telemetry.total_reclaims = self.telemetry.total_reclaims.saturating_add(1);
            self.telemetry.total_bytes_reclaimed = self
                .telemetry
                .total_bytes_reclaimed
                .saturating_add(record.size_bytes as u64);
        }

        for id in to_remove {
            self.retired_queue.remove(&id);
        }

        if reclaimed > 0 || recycled > 0 {
            self.record_audit(
                "纪元回收完成",
                format!(
                    "{} 执行回收：回收 {} 块，循环入池 {} 块，释放 {} 字节",
                    global_epoch, reclaimed, recycled, freed_bytes
                ),
            );
        }

        ReclaimBatchReport {
            global_epoch,
            min_pinned_epoch,
            inspected: candidates.len(),
            reclaimed,
            recycled,
            waiting_grace,
            blocked_by_lease,
            blocked_by_pin,
            freed_bytes,
            stale_participants,
            decisions,
        }
    }

    pub fn backpressure_level(&self) -> BackpressureLevel {
        let allocated_live = self
            .slabs
            .values()
            .filter(|s| {
                matches!(
                    s.state,
                    SlabState::Active | SlabState::Sealed | SlabState::Retired { .. }
                )
            })
            .count();
        let remaining = self.config.max_slabs.saturating_sub(allocated_live);
        if remaining == 0 {
            return BackpressureLevel::Exhausted;
        }
        let retired_ratio_bps = (self.retired_queue.len() as u128).saturating_mul(10_000)
            / (self.config.max_retired_slabs as u128);
        if remaining <= self.config.min_spare_slabs || retired_ratio_bps >= 8_000 {
            return BackpressureLevel::Critical;
        }
        if retired_ratio_bps >= 5_000 {
            return BackpressureLevel::Elevated;
        }
        BackpressureLevel::Normal
    }

    pub fn audit_invariants(&self) -> ArenaAuditReport {
        let mut findings = Vec::new();
        let mut free_slab_count = 0usize;
        let mut active_slab_count = 0usize;
        let mut sealed_slab_count = 0usize;
        let mut retired_slab_count = 0usize;
        let mut reclaimed_slab_count = 0usize;

        for (slab_id, slab) in &self.slabs {
            if slab.id != *slab_id {
                findings.push(format!("内存块索引键与记录编号不一致：{}", slab_id));
            }
            if slab.used_bytes > slab.capacity_bytes {
                findings.push(format!(
                    "{} 已用字节 {} 超出容量 {}",
                    slab_id, slab.used_bytes, slab.capacity_bytes
                ));
            }
            if slab.has_exclusive_writer && slab.active_readers > 0 {
                findings.push(format!("{} 同时存在独占写入租约与只读租约", slab_id));
            }
            if slab.alignment == 0 || !slab.alignment.is_power_of_two() {
                findings.push(format!("{} 对齐值非法：{}", slab_id, slab.alignment));
            }
            match slab.state {
                SlabState::Free => {
                    free_slab_count += 1;
                    if slab.has_active_leases() {
                        findings.push(format!("空闲状态 {} 不应存在活跃租约", slab_id));
                    }
                    if !self.free_pool.contains(slab_id) {
                        findings.push(format!("空闲状态 {} 未出现在空闲池索引中", slab_id));
                    }
                }
                SlabState::Active => {
                    active_slab_count += 1;
                }
                SlabState::Sealed => {
                    sealed_slab_count += 1;
                    if slab.has_exclusive_writer {
                        findings.push(format!("已封口 {} 不应存在独占写入租约", slab_id));
                    }
                }
                SlabState::Retired { .. } => {
                    retired_slab_count += 1;
                    if !self.retired_queue.contains_key(slab_id) {
                        findings.push(format!("已退役 {} 未出现在待回收队列中", slab_id));
                    }
                }
                SlabState::Reclaimed => {
                    reclaimed_slab_count += 1;
                    if slab.has_active_leases() {
                        findings.push(format!("已回收 {} 不应存在活跃租约", slab_id));
                    }
                }
            }
        }

        for lease in self.leases.values() {
            match self.slabs.get(&lease.slice.slab_id) {
                None => findings.push(format!(
                    "悬空租约 {} 指向不存在的 {}",
                    lease.lease_id, lease.slice.slab_id
                )),
                Some(slab) => {
                    if slab.generation != lease.slice.generation {
                        findings.push(format!(
                            "租约 {} 存在代际漂移：租约第 {} 代 vs 内存块第 {} 代",
                            lease.lease_id, lease.slice.generation, slab.generation
                        ));
                    }
                    if matches!(slab.state, SlabState::Free | SlabState::Reclaimed) {
                        findings.push(format!(
                            "悬空租约 {} 指向已释放的 {}",
                            lease.lease_id, lease.slice.slab_id
                        ));
                    }
                }
            }
            if !self.participants.contains_key(&lease.participant_id) {
                findings.push(format!(
                    "租约 {} 归属参与者 {} 不存在",
                    lease.lease_id, lease.participant_id
                ));
            }
        }

        let stale_participants = self.stale_participants();
        let pinned_participant_count = self.participants.values().filter(|p| p.is_pinned()).count();
        let backpressure = self.backpressure_level();

        let penalty_findings = (findings.len() as u32).saturating_mul(2_000);
        let penalty_stale = (stale_participants.len() as u32).saturating_mul(500);
        let penalty_bp = match backpressure {
            BackpressureLevel::Normal => 0,
            BackpressureLevel::Elevated => 300,
            BackpressureLevel::Critical => 1_200,
            BackpressureLevel::Exhausted => 2_500,
        };
        let health_score_bps = 10_000u32
            .saturating_sub(penalty_findings)
            .saturating_sub(penalty_stale)
            .saturating_sub(penalty_bp);

        let fingerprint_fnv1a = self.compute_fingerprint();

        ArenaAuditReport {
            global_epoch: self.global_epoch,
            is_clean: findings.is_empty(),
            health_score_bps,
            backpressure,
            slab_count: self.slabs.len(),
            free_slab_count,
            active_slab_count,
            sealed_slab_count,
            retired_slab_count,
            reclaimed_slab_count,
            active_lease_count: self.leases.len(),
            pinned_participant_count,
            stale_participants,
            findings,
            fingerprint_fnv1a,
        }
    }

    pub fn render_summary_zh(&self) -> String {
        let audit = self.audit_invariants();
        format!(
            "音频缓冲零拷贝内存区纪元回收状态：{} | 背压：{} | 健康度：{} bps | 内存块总计：{}（空闲 {} / 活跃 {} / 封口 {} / 退役 {} / 已回收 {}） | 活跃租约：{} | 固定参与者：{} | 指纹：{:#018x}",
            audit.global_epoch,
            audit.backpressure.label_zh(),
            audit.health_score_bps,
            audit.slab_count,
            audit.free_slab_count,
            audit.active_slab_count,
            audit.sealed_slab_count,
            audit.retired_slab_count,
            audit.reclaimed_slab_count,
            audit.active_lease_count,
            audit.pinned_participant_count,
            audit.fingerprint_fnv1a
        )
    }

    fn validate_slice_against_slab(&self, slice: &ZeroCopySliceRef) -> Result<(), ArenaEpochError> {
        let slab = self
            .slabs
            .get(&slice.slab_id)
            .ok_or(ArenaEpochError::SlabNotFound {
                slab_id: slice.slab_id,
            })?;
        if slab.generation != slice.generation {
            return Err(ArenaEpochError::GenerationMismatch {
                slab_id: slice.slab_id,
                expected: slab.generation,
                actual: slice.generation,
            });
        }
        if slice.alignment == 0 || !slice.alignment.is_power_of_two() {
            return Err(ArenaEpochError::InvalidAlignment {
                alignment: slice.alignment,
            });
        }
        if slice.offset_bytes % slice.alignment != 0 {
            return Err(ArenaEpochError::UnalignedOffset {
                offset: slice.offset_bytes,
                alignment: slice.alignment,
            });
        }
        let end = slice.end_bytes()?;
        if end > slab.used_bytes {
            return Err(ArenaEpochError::SliceOutOfBounds {
                slab_id: slice.slab_id,
                offset: slice.offset_bytes,
                len: slice.len_bytes,
                limit: slab.used_bytes,
            });
        }
        Ok(())
    }

    fn update_peak_leases(&mut self) {
        if self.leases.len() > self.telemetry.peak_active_leases {
            self.telemetry.peak_active_leases = self.leases.len();
        }
    }

    fn record_audit(&mut self, category: &str, message: String) {
        if self.audit_log.len() >= self.config.max_audit_entries {
            self.audit_log.remove(0);
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.push(AuditEvent {
            seq,
            epoch: self.global_epoch,
            category: category.to_string(),
            message,
        });
    }

    fn compute_fingerprint(&self) -> u64 {
        let mut h = FNV_OFFSET_BASIS;
        h = fnv_mix_u64(h, self.global_epoch.value());
        h = fnv_mix_u64(h, self.slabs.len() as u64);
        for (id, slab) in &self.slabs {
            h = fnv_mix_u64(h, id.value());
            h = fnv_mix_u64(h, slab.generation);
            h = fnv_mix_u64(h, slab.used_bytes as u64);
            h = fnv_mix_u64(h, slab.active_readers as u64);
            h = fnv_mix_u64(h, if slab.has_exclusive_writer { 1 } else { 0 });
            h = fnv_mix_u64(h, slab.content_checksum);
            let state_code = match slab.state {
                SlabState::Free => 1,
                SlabState::Active => 2,
                SlabState::Sealed => 3,
                SlabState::Retired { .. } => 4,
                SlabState::Reclaimed => 5,
            };
            h = fnv_mix_u64(h, state_code);
        }
        h = fnv_mix_u64(h, self.leases.len() as u64);
        for (id, lease) in &self.leases {
            h = fnv_mix_u64(h, id.value());
            h = fnv_mix_u64(h, lease.participant_id.value());
            h = fnv_mix_u64(h, lease.slice.slab_id.value());
            h = fnv_mix_u64(h, lease.slice.generation);
        }
        h = fnv_mix_u64(h, self.participants.len() as u64);
        for (id, p) in &self.participants {
            h = fnv_mix_u64(h, id.value());
            h = fnv_mix_u64(h, p.pin_depth as u64);
            h = fnv_mix_u64(h, p.pinned_epoch.map(Epoch::value).unwrap_or(0));
        }
        h
    }
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_slab_checksum(
    slab_id: SlabId,
    generation: u64,
    used_bytes: usize,
    frames: usize,
    channels: usize,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_mix_u64(h, slab_id.value());
    h = fnv_mix_u64(h, generation);
    h = fnv_mix_u64(h, used_bytes as u64);
    h = fnv_mix_u64(h, frames as u64);
    h = fnv_mix_u64(h, channels as u64);
    h
}

#[cfg(test)]
mod tests;
