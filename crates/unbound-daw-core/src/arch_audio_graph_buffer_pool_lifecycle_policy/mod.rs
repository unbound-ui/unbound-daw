use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

const DEFAULT_MAX_CHANNELS: u16 = 64;
const DEFAULT_MIN_BLOCK_FRAMES: u32 = 16;
const DEFAULT_MAX_BLOCK_FRAMES: u32 = 8192;
const DEFAULT_SLOT_METADATA_BYTES: u64 = 64;
const DEFAULT_ADVISORY_WATERMARK_BPS: u16 = 6500;
const DEFAULT_WARNING_WATERMARK_BPS: u16 = 8000;
const DEFAULT_CRITICAL_WATERMARK_BPS: u16 = 9200;
const DEFAULT_HYSTERESIS_BPS: u16 = 400;
const DEFAULT_GRACE_EPOCHS: u64 = 2;
const DEFAULT_MAX_RECLAIM_SLOTS_PER_PASS: u32 = 32;
const DEFAULT_MAX_RETIRE_SLOTS_PER_PASS: u32 = 16;
const DEFAULT_MAX_RECLAIM_BYTES_PER_PASS: u64 = 16 * 1024 * 1024;
const DEFAULT_MIN_IDLE_EPOCHS_BEFORE_RETIRE: u64 = 4;
const DEFAULT_PRESERVE_HEADROOM_BPS: u16 = 2000;
const DEFAULT_MAX_LEASES_PER_NODE: u32 = 16;
const DEFAULT_MAX_BYTES_PER_NODE: u64 = 8 * 1024 * 1024;
const DEFAULT_MAX_AUDIT_EVENTS: usize = 256;
const BASIS_POINTS_DENOMINATOR: u64 = 10_000;
const MAX_GENERATION_BEFORE_SATURATION: u64 = u64::MAX - 1;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn max_supported_channels() -> u16 {
    DEFAULT_MAX_CHANNELS
}

pub fn min_supported_block_frames() -> u32 {
    DEFAULT_MIN_BLOCK_FRAMES
}

pub fn max_supported_block_frames() -> u32 {
    DEFAULT_MAX_BLOCK_FRAMES
}

pub fn slot_metadata_overhead_bytes() -> u64 {
    DEFAULT_SLOT_METADATA_BYTES
}

pub fn basis_points_scale() -> u16 {
    BASIS_POINTS_DENOMINATOR as u16
}

pub fn default_audit_event_capacity() -> usize {
    DEFAULT_MAX_AUDIT_EVENTS
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BufferAlignment {
    Align16,
    Align32,
    Align64,
    Align128,
}

impl BufferAlignment {
    pub fn bytes(self) -> u32 {
        match self {
            Self::Align16 => 16,
            Self::Align32 => 32,
            Self::Align64 => 64,
            Self::Align128 => 128,
        }
    }

    pub fn from_bytes(value: u32) -> Result<Self, BufferPoolLifecycleError> {
        match value {
            16 => Ok(Self::Align16),
            32 => Ok(Self::Align32),
            64 => Ok(Self::Align64),
            128 => Ok(Self::Align128),
            other => Err(BufferPoolLifecycleError::InvalidAlignment {
                requested_bytes: other,
            }),
        }
    }

    pub fn align_up(self, raw_bytes: u64) -> Result<u64, BufferPoolLifecycleError> {
        let align = u64::from(self.bytes());
        let mask = align - 1;
        match raw_bytes.checked_add(mask) {
            Some(sum) => Ok(sum & !mask),
            None => Err(BufferPoolLifecycleError::ArithmeticOverflow {
                operation: "缓冲区对齐字节向上取整",
            }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SamplePrecision {
    F32,
    F64,
}

impl SamplePrecision {
    pub fn sample_bytes(self) -> u32 {
        match self {
            Self::F32 => 4,
            Self::F64 => 8,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct BufferBucketKey {
    pub channel_count: u16,
    pub block_frames: u32,
    pub alignment: BufferAlignment,
    pub precision: SamplePrecision,
}

impl BufferBucketKey {
    pub fn new(
        channel_count: u16,
        block_frames: u32,
        alignment: BufferAlignment,
        precision: SamplePrecision,
    ) -> Result<Self, BufferPoolLifecycleError> {
        if channel_count == 0 || channel_count > DEFAULT_MAX_CHANNELS {
            return Err(BufferPoolLifecycleError::InvalidChannelCount {
                channel_count,
                max_channels: DEFAULT_MAX_CHANNELS,
            });
        }
        if block_frames < DEFAULT_MIN_BLOCK_FRAMES || block_frames > DEFAULT_MAX_BLOCK_FRAMES {
            return Err(BufferPoolLifecycleError::InvalidBlockFrames {
                block_frames,
                min_frames: DEFAULT_MIN_BLOCK_FRAMES,
                max_frames: DEFAULT_MAX_BLOCK_FRAMES,
            });
        }
        if !block_frames.is_power_of_two() {
            return Err(BufferPoolLifecycleError::NonPowerOfTwoBlockFrames { block_frames });
        }
        Ok(Self {
            channel_count,
            block_frames,
            alignment,
            precision,
        })
    }

    pub fn raw_channel_bytes(self) -> Result<u64, BufferPoolLifecycleError> {
        match u64::from(self.block_frames).checked_mul(u64::from(self.precision.sample_bytes())) {
            Some(bytes) => Ok(bytes),
            None => Err(BufferPoolLifecycleError::ArithmeticOverflow {
                operation: "单通道原始字节计算",
            }),
        }
    }

    pub fn aligned_channel_stride_bytes(self) -> Result<u64, BufferPoolLifecycleError> {
        let raw = self.raw_channel_bytes()?;
        self.alignment.align_up(raw)
    }

    pub fn raw_payload_bytes(self) -> Result<u64, BufferPoolLifecycleError> {
        let raw_ch = self.raw_channel_bytes()?;
        match raw_ch.checked_mul(u64::from(self.channel_count)) {
            Some(bytes) => Ok(bytes),
            None => Err(BufferPoolLifecycleError::ArithmeticOverflow {
                operation: "槽位原始载荷字节计算",
            }),
        }
    }

    pub fn aligned_payload_bytes(self) -> Result<u64, BufferPoolLifecycleError> {
        let stride = self.aligned_channel_stride_bytes()?;
        match stride.checked_mul(u64::from(self.channel_count)) {
            Some(bytes) => Ok(bytes),
            None => Err(BufferPoolLifecycleError::ArithmeticOverflow {
                operation: "槽位对齐载荷字节计算",
            }),
        }
    }

    pub fn alignment_padding_bytes(self) -> Result<u64, BufferPoolLifecycleError> {
        let aligned = self.aligned_payload_bytes()?;
        let raw = self.raw_payload_bytes()?;
        Ok(aligned.saturating_sub(raw))
    }

    pub fn slot_footprint_bytes(self) -> Result<u64, BufferPoolLifecycleError> {
        let payload = self.aligned_payload_bytes()?;
        let with_meta = match payload.checked_add(DEFAULT_SLOT_METADATA_BYTES) {
            Some(val) => val,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "槽位元数据占用字节叠加",
                });
            }
        };
        self.alignment.align_up(with_meta)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ExecutionThreadContext {
    RealtimeAudioCallback { callback_id: u32 },
    OfflineMaintenance,
    GraphControlPlane,
}

impl ExecutionThreadContext {
    pub fn is_realtime(self) -> bool {
        matches!(self, Self::RealtimeAudioCallback { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LeasePurpose {
    NodeOutput,
    ScratchMix,
    SidechainBus,
    FeedbackLine,
    TopologyBridge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlotLifecycleState {
    Free,
    Leased,
    DeferredReclaim,
    Retired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TopologyBank {
    Primary,
    Secondary,
}

impl TopologyBank {
    pub fn opposite(self) -> Self {
        match self {
            Self::Primary => Self::Secondary,
            Self::Secondary => Self::Primary,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TopologySwitchState {
    Stable,
    Staging,
    DrainingPrevious,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatermarkSeverity {
    Normal,
    Advisory,
    Warning,
    Critical,
    Exhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FragmentationHealthGrade {
    Optimal,
    Healthy,
    Fragmented,
    Degraded,
    OverBudget,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HandleAuditStatus {
    ValidActive,
    BucketMissing,
    SlotOutOfRange,
    StaleGeneration,
    NotCurrentlyLeased,
    TopologyMismatch,
    SlotRetired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtViolationKind {
    RealtimeExpandAttempt,
    RealtimeBucketRegistrationAttempt,
    RealtimeOfflineReclaimAttempt,
    RealtimeTopologyStageAttempt,
    RealtimeTopologyAbortAttempt,
    RealtimeBucketExhausted,
    RealtimeNodeQuotaExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LifecycleEventKind {
    LeaseAcquired,
    LeaseReleasedImmediate,
    LeaseDeferred,
    BatchRollbackExecuted,
    SlotReclaimedToFree,
    SlotRetired,
    SlotReactivated,
    BucketRegistered,
    BucketExpanded,
    TopologyStaged,
    TopologySwapped,
    TopologyAborted,
    TopologyDrainFinished,
    RtViolationRecorded,
    NodeLeasesPurged,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LifecycleAuditEvent {
    pub sequence: u64,
    pub epoch: u64,
    pub kind: LifecycleEventKind,
    pub bucket_key: Option<BufferBucketKey>,
    pub slot_index: Option<u32>,
    pub generation: Option<u64>,
    pub owner_node_id: Option<u64>,
    pub topology_id: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BufferPoolLifecycleError {
    InvalidChannelCount {
        channel_count: u16,
        max_channels: u16,
    },
    InvalidBlockFrames {
        block_frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    NonPowerOfTwoBlockFrames {
        block_frames: u32,
    },
    InvalidAlignment {
        requested_bytes: u32,
    },
    ArithmeticOverflow {
        operation: &'static str,
    },
    EmptyContractId,
    EmptyBucketSet,
    InvalidBucketCapacity {
        min_slots: u32,
        initial_slots: u32,
        max_slots: u32,
    },
    InvalidWatermarkThresholds {
        advisory_bps: u16,
        warning_bps: u16,
        critical_bps: u16,
        hysteresis_bps: u16,
    },
    InvalidShrinkBudget {
        reason: &'static str,
    },
    InvalidNodeQuota {
        reason: &'static str,
    },
    InvalidGraceEpochs {
        grace_epochs: u64,
    },
    ContractMemoryBudgetExceeded {
        required_bytes: u64,
        budget_bytes: u64,
    },
    ContractSlotBudgetExceeded {
        required_slots: u32,
        max_total_slots: u32,
    },
    BucketNotFound {
        key: BufferBucketKey,
    },
    BucketAlreadyExists {
        key: BufferBucketKey,
    },
    BucketExhausted {
        key: BufferBucketKey,
        active_slots: u32,
        deferred_slots: u32,
        capacity_slots: u32,
    },
    NodeLeaseQuotaExceeded {
        owner_node_id: u64,
        current_leases: u32,
        max_leases: u32,
    },
    NodeMemoryQuotaExceeded {
        owner_node_id: u64,
        requested_total_bytes: u64,
        max_bytes: u64,
    },
    SlotOutOfRange {
        slot_index: u32,
        slot_count: u32,
    },
    StaleGenerationHandle {
        slot_index: u32,
        handle_generation: u64,
        current_generation: u64,
    },
    DoubleReleaseDetected {
        slot_index: u32,
        current_state: SlotLifecycleState,
    },
    RetiredSlotAccess {
        slot_index: u32,
    },
    TopologyMismatch {
        handle_topology_id: u64,
        active_topology_id: u64,
    },
    InvalidLifecycleTransition {
        slot_index: u32,
        from: SlotLifecycleState,
        to: SlotLifecycleState,
    },
    GenerationCounterExhausted {
        slot_index: u32,
    },
    RealtimeZeroAllocationViolation {
        callback_id: u32,
        kind: RtViolationKind,
    },
    TopologySwitchInProgress {
        current_state: TopologySwitchState,
    },
    TopologyNotStaging {
        current_state: TopologySwitchState,
    },
    TopologyPlanInsufficientCapacity {
        key: BufferBucketKey,
        needed_slots: u32,
        available_slots: u32,
    },
    TopologyIdNotAdvancing {
        current_topology_id: u64,
        requested_topology_id: u64,
    },
    ObserverEpochRegression {
        observer_id: u32,
        previous_epoch: u64,
        reported_epoch: u64,
    },
    ObserverEpochAheadOfPool {
        observer_id: u32,
        reported_epoch: u64,
        pool_epoch: u64,
    },
    UnknownObserver {
        observer_id: u32,
    },
    InvalidOwnerNodeId,
    EmptyBatchRequest,
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for BufferPoolLifecycleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelCount {
                channel_count,
                max_channels,
            } => write!(
                f,
                "通道数无效：请求 {} 通道，允许范围为 1 至 {}",
                channel_count, max_channels
            ),
            Self::InvalidBlockFrames {
                block_frames,
                min_frames,
                max_frames,
            } => write!(
                f,
                "音频块帧数无效：请求 {} 帧，允许范围为 {} 至 {}",
                block_frames, min_frames, max_frames
            ),
            Self::NonPowerOfTwoBlockFrames { block_frames } => {
                write!(f, "音频块帧数必须为 2 的幂次：当前值为 {}", block_frames)
            }
            Self::InvalidAlignment { requested_bytes } => write!(
                f,
                "缓冲对齐字节无效：请求 {} 字节，仅支持 16、32、64 或 128 字节",
                requested_bytes
            ),
            Self::ArithmeticOverflow { operation } => {
                write!(f, "数值计算发生溢出：{}", operation)
            }
            Self::EmptyContractId => write!(f, "预分配契约标识不能为空"),
            Self::EmptyBucketSet => write!(f, "预分配契约必须至少声明一个缓冲桶"),
            Self::InvalidBucketCapacity {
                min_slots,
                initial_slots,
                max_slots,
            } => write!(
                f,
                "缓冲桶容量配置非法：最小保留 {}、初始预分配 {}、上限 {} 不满足递增约束",
                min_slots, initial_slots, max_slots
            ),
            Self::InvalidWatermarkThresholds {
                advisory_bps,
                warning_bps,
                critical_bps,
                hysteresis_bps,
            } => write!(
                f,
                "水位阈值配置非法：提示 {}、预警 {}、严重 {}、迟滞回差 {} 不满足单调约束",
                advisory_bps, warning_bps, critical_bps, hysteresis_bps
            ),
            Self::InvalidShrinkBudget { reason } => {
                write!(f, "离线收缩预算配置非法：{}", reason)
            }
            Self::InvalidNodeQuota { reason } => {
                write!(f, "节点租借配额配置非法：{}", reason)
            }
            Self::InvalidGraceEpochs { grace_epochs } => {
                write!(
                    f,
                    "拓扑迁移宽限纪元数非法：当前值 {} 必须大于 0",
                    grace_epochs
                )
            }
            Self::ContractMemoryBudgetExceeded {
                required_bytes,
                budget_bytes,
            } => write!(
                f,
                "预分配总内存超出契约预算：需求 {} 字节，预算上限 {} 字节",
                required_bytes, budget_bytes
            ),
            Self::ContractSlotBudgetExceeded {
                required_slots,
                max_total_slots,
            } => write!(
                f,
                "预分配总槽位数超出契约上限：需求 {} 个，上限 {} 个",
                required_slots, max_total_slots
            ),
            Self::BucketNotFound { key } => write!(
                f,
                "未找到匹配的缓冲桶：{} 通道 / {} 帧 / {} 字节对齐",
                key.channel_count,
                key.block_frames,
                key.alignment.bytes()
            ),
            Self::BucketAlreadyExists { key } => write!(
                f,
                "缓冲桶已存在，禁止重复注册：{} 通道 / {} 帧",
                key.channel_count, key.block_frames
            ),
            Self::BucketExhausted {
                key,
                active_slots,
                deferred_slots,
                capacity_slots,
            } => write!(
                f,
                "缓冲桶槽位已耗尽：{} 通道 / {} 帧，当前已租借 {}、延迟回收 {}、总容量 {}",
                key.channel_count, key.block_frames, active_slots, deferred_slots, capacity_slots
            ),
            Self::NodeLeaseQuotaExceeded {
                owner_node_id,
                current_leases,
                max_leases,
            } => write!(
                f,
                "音频节点 {} 超出单节点并发租借上限：当前 {} 个，上限 {} 个",
                owner_node_id, current_leases, max_leases
            ),
            Self::NodeMemoryQuotaExceeded {
                owner_node_id,
                requested_total_bytes,
                max_bytes,
            } => write!(
                f,
                "音频节点 {} 超出单节点内存占用上限：请求总计 {} 字节，上限 {} 字节",
                owner_node_id, requested_total_bytes, max_bytes
            ),
            Self::SlotOutOfRange {
                slot_index,
                slot_count,
            } => write!(
                f,
                "槽位索引越界：索引 {} 超出当前槽位总数 {}",
                slot_index, slot_count
            ),
            Self::StaleGenerationHandle {
                slot_index,
                handle_generation,
                current_generation,
            } => write!(
                f,
                "检测到悬垂或过期代际句柄：槽位 {} 句柄代际为 {}，当前有效代际为 {}",
                slot_index, handle_generation, current_generation
            ),
            Self::DoubleReleaseDetected {
                slot_index,
                current_state,
            } => write!(
                f,
                "检测到重复释放或非法归还：槽位 {} 当前状态为 {:?}",
                slot_index, current_state
            ),
            Self::RetiredSlotAccess { slot_index } => {
                write!(
                    f,
                    "禁止访问已退休槽位：槽位 {} 已被离线收缩回收",
                    slot_index
                )
            }
            Self::TopologyMismatch {
                handle_topology_id,
                active_topology_id,
            } => write!(
                f,
                "拓扑标识不匹配：句柄绑定拓扑 {}，当前活跃拓扑为 {}",
                handle_topology_id, active_topology_id
            ),
            Self::InvalidLifecycleTransition {
                slot_index,
                from,
                to,
            } => write!(
                f,
                "非法的槽位生命周期状态迁移：槽位 {} 无法从 {:?} 迁移至 {:?}",
                slot_index, from, to
            ),
            Self::GenerationCounterExhausted { slot_index } => {
                write!(
                    f,
                    "槽位 {} 的代际计数器达到安全上限，已阻止回绕风险",
                    slot_index
                )
            }
            Self::RealtimeZeroAllocationViolation { callback_id, kind } => write!(
                f,
                "违反实时线程零堆分配红线：回调线程 {} 触发禁止操作 {:?}",
                callback_id, kind
            ),
            Self::TopologySwitchInProgress { current_state } => write!(
                f,
                "当前已有拓扑切换处于进行中状态 {:?}，拒绝并发启动新切换",
                current_state
            ),
            Self::TopologyNotStaging { current_state } => write!(
                f,
                "拓扑尚未进入预备阶段：当前状态为 {:?}，无法提交或取消切换",
                current_state
            ),
            Self::TopologyPlanInsufficientCapacity {
                key,
                needed_slots,
                available_slots,
            } => write!(
                f,
                "新拓扑预分配容量不足：{} 通道 / {} 帧桶需求 {} 槽位，当前可用 {} 槽位",
                key.channel_count, key.block_frames, needed_slots, available_slots
            ),
            Self::TopologyIdNotAdvancing {
                current_topology_id,
                requested_topology_id,
            } => write!(
                f,
                "新拓扑标识必须严格递增：当前为 {}，请求为 {}",
                current_topology_id, requested_topology_id
            ),
            Self::ObserverEpochRegression {
                observer_id,
                previous_epoch,
                reported_epoch,
            } => write!(
                f,
                "实时观测者 {} 纪元发生倒退：上次 {}，本次 {}",
                observer_id, previous_epoch, reported_epoch
            ),
            Self::ObserverEpochAheadOfPool {
                observer_id,
                reported_epoch,
                pool_epoch,
            } => write!(
                f,
                "实时观测者 {} 上报纪元 {} 超前于缓冲池当前纪元 {}",
                observer_id, reported_epoch, pool_epoch
            ),
            Self::UnknownObserver { observer_id } => {
                write!(f, "未注册的实时观测者标识：{}", observer_id)
            }
            Self::InvalidOwnerNodeId => write!(f, "租借归属音频节点标识不能为 0"),
            Self::EmptyBatchRequest => write!(f, "批量租借或批量归还请求列表不能为空"),
            Self::InvariantViolation { detail } => {
                write!(f, "缓冲池内部不变量校验失败：{}", detail)
            }
        }
    }
}

impl std::error::Error for BufferPoolLifecycleError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkPolicy {
    pub advisory_bps: u16,
    pub warning_bps: u16,
    pub critical_bps: u16,
    pub hysteresis_bps: u16,
}

impl WatermarkPolicy {
    pub fn default_policy() -> Self {
        Self {
            advisory_bps: DEFAULT_ADVISORY_WATERMARK_BPS,
            warning_bps: DEFAULT_WARNING_WATERMARK_BPS,
            critical_bps: DEFAULT_CRITICAL_WATERMARK_BPS,
            hysteresis_bps: DEFAULT_HYSTERESIS_BPS,
        }
    }

    pub fn validate(self) -> Result<(), BufferPoolLifecycleError> {
        let scale = basis_points_scale();
        if self.advisory_bps == 0
            || self.advisory_bps >= self.warning_bps
            || self.warning_bps >= self.critical_bps
            || self.critical_bps >= scale
            || self.hysteresis_bps == 0
            || self.hysteresis_bps >= self.advisory_bps
        {
            return Err(BufferPoolLifecycleError::InvalidWatermarkThresholds {
                advisory_bps: self.advisory_bps,
                warning_bps: self.warning_bps,
                critical_bps: self.critical_bps,
                hysteresis_bps: self.hysteresis_bps,
            });
        }
        Ok(())
    }

    pub fn evaluate_with_hysteresis(
        self,
        utilization_bps: u16,
        free_slots: u32,
        previous: WatermarkSeverity,
    ) -> WatermarkSeverity {
        if free_slots == 0 {
            return WatermarkSeverity::Exhausted;
        }
        let raw = if utilization_bps >= self.critical_bps {
            WatermarkSeverity::Critical
        } else if utilization_bps >= self.warning_bps {
            WatermarkSeverity::Warning
        } else if utilization_bps >= self.advisory_bps {
            WatermarkSeverity::Advisory
        } else {
            WatermarkSeverity::Normal
        };
        if raw >= previous {
            return raw;
        }
        match previous {
            WatermarkSeverity::Exhausted | WatermarkSeverity::Critical => {
                let clear_critical = self.critical_bps.saturating_sub(self.hysteresis_bps);
                if utilization_bps >= clear_critical {
                    WatermarkSeverity::Critical
                } else {
                    raw
                }
            }
            WatermarkSeverity::Warning => {
                let clear_warning = self.warning_bps.saturating_sub(self.hysteresis_bps);
                if utilization_bps >= clear_warning {
                    WatermarkSeverity::Warning
                } else {
                    raw
                }
            }
            WatermarkSeverity::Advisory => {
                let clear_advisory = self.advisory_bps.saturating_sub(self.hysteresis_bps);
                if utilization_bps >= clear_advisory {
                    WatermarkSeverity::Advisory
                } else {
                    WatermarkSeverity::Normal
                }
            }
            WatermarkSeverity::Normal => WatermarkSeverity::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfflineShrinkBudget {
    pub max_reclaim_slots_per_pass: u32,
    pub max_retire_slots_per_pass: u32,
    pub max_reclaim_bytes_per_pass: u64,
    pub min_idle_epochs_before_retire: u64,
    pub preserve_headroom_bps: u16,
}

impl OfflineShrinkBudget {
    pub fn default_budget() -> Self {
        Self {
            max_reclaim_slots_per_pass: DEFAULT_MAX_RECLAIM_SLOTS_PER_PASS,
            max_retire_slots_per_pass: DEFAULT_MAX_RETIRE_SLOTS_PER_PASS,
            max_reclaim_bytes_per_pass: DEFAULT_MAX_RECLAIM_BYTES_PER_PASS,
            min_idle_epochs_before_retire: DEFAULT_MIN_IDLE_EPOCHS_BEFORE_RETIRE,
            preserve_headroom_bps: DEFAULT_PRESERVE_HEADROOM_BPS,
        }
    }

    pub fn validate(self) -> Result<(), BufferPoolLifecycleError> {
        if self.max_reclaim_slots_per_pass == 0 {
            return Err(BufferPoolLifecycleError::InvalidShrinkBudget {
                reason: "单轮最大延迟回收槽位数必须大于 0",
            });
        }
        if self.max_reclaim_bytes_per_pass == 0 {
            return Err(BufferPoolLifecycleError::InvalidShrinkBudget {
                reason: "单轮最大回收字节预算必须大于 0",
            });
        }
        if self.preserve_headroom_bps >= basis_points_scale() {
            return Err(BufferPoolLifecycleError::InvalidShrinkBudget {
                reason: "保留安全余量万分比必须小于 10000",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeQuotaPolicy {
    pub max_leases_per_node: u32,
    pub max_bytes_per_node: u64,
}

impl NodeQuotaPolicy {
    pub fn default_policy() -> Self {
        Self {
            max_leases_per_node: DEFAULT_MAX_LEASES_PER_NODE,
            max_bytes_per_node: DEFAULT_MAX_BYTES_PER_NODE,
        }
    }

    pub fn validate(self) -> Result<(), BufferPoolLifecycleError> {
        if self.max_leases_per_node == 0 {
            return Err(BufferPoolLifecycleError::InvalidNodeQuota {
                reason: "单节点最大并发租借槽位数必须大于 0",
            });
        }
        if self.max_bytes_per_node == 0 {
            return Err(BufferPoolLifecycleError::InvalidNodeQuota {
                reason: "单节点最大内存字节限额必须大于 0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketPreallocSpec {
    pub key: BufferBucketKey,
    pub min_reserved_slots: u32,
    pub initial_slots: u32,
    pub max_slots: u32,
    pub zero_fill_on_acquire: bool,
    pub defer_release_by_default: bool,
}

impl BucketPreallocSpec {
    pub fn validate(&self) -> Result<(), BufferPoolLifecycleError> {
        if self.max_slots == 0
            || self.initial_slots == 0
            || self.min_reserved_slots > self.initial_slots
            || self.initial_slots > self.max_slots
        {
            return Err(BufferPoolLifecycleError::InvalidBucketCapacity {
                min_slots: self.min_reserved_slots,
                initial_slots: self.initial_slots,
                max_slots: self.max_slots,
            });
        }
        let _ = self.key.slot_footprint_bytes()?;
        Ok(())
    }

    pub fn initial_memory_bytes(&self) -> Result<u64, BufferPoolLifecycleError> {
        let footprint = self.key.slot_footprint_bytes()?;
        match footprint.checked_mul(u64::from(self.initial_slots)) {
            Some(bytes) => Ok(bytes),
            None => Err(BufferPoolLifecycleError::ArithmeticOverflow {
                operation: "桶初始预分配内存字节计算",
            }),
        }
    }

    pub fn max_memory_bytes(&self) -> Result<u64, BufferPoolLifecycleError> {
        let footprint = self.key.slot_footprint_bytes()?;
        match footprint.checked_mul(u64::from(self.max_slots)) {
            Some(bytes) => Ok(bytes),
            None => Err(BufferPoolLifecycleError::ArithmeticOverflow {
                operation: "桶上限内存字节计算",
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolPreallocContract {
    pub contract_id: String,
    pub total_memory_budget_bytes: u64,
    pub max_total_slots: u32,
    pub default_grace_epochs: u64,
    pub watermark_policy: WatermarkPolicy,
    pub shrink_budget: OfflineShrinkBudget,
    pub node_quota_policy: NodeQuotaPolicy,
    pub max_audit_events: usize,
    pub buckets: BTreeMap<BufferBucketKey, BucketPreallocSpec>,
}

impl PoolPreallocContract {
    pub fn validate(&self) -> Result<(), BufferPoolLifecycleError> {
        if self.contract_id.trim().is_empty() {
            return Err(BufferPoolLifecycleError::EmptyContractId);
        }
        if self.buckets.is_empty() {
            return Err(BufferPoolLifecycleError::EmptyBucketSet);
        }
        if self.default_grace_epochs == 0 {
            return Err(BufferPoolLifecycleError::InvalidGraceEpochs {
                grace_epochs: self.default_grace_epochs,
            });
        }
        self.watermark_policy.validate()?;
        self.shrink_budget.validate()?;
        self.node_quota_policy.validate()?;

        let mut total_initial_slots: u32 = 0;
        let mut total_initial_bytes: u64 = 0;
        for (key, spec) in &self.buckets {
            if *key != spec.key {
                return Err(BufferPoolLifecycleError::BucketNotFound { key: *key });
            }
            spec.validate()?;
            total_initial_slots = match total_initial_slots.checked_add(spec.initial_slots) {
                Some(v) => v,
                None => {
                    return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                        operation: "总初始槽位累加",
                    });
                }
            };
            let bucket_bytes = spec.initial_memory_bytes()?;
            total_initial_bytes = match total_initial_bytes.checked_add(bucket_bytes) {
                Some(v) => v,
                None => {
                    return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                        operation: "总初始预分配内存累加",
                    });
                }
            };
        }
        if total_initial_slots > self.max_total_slots {
            return Err(BufferPoolLifecycleError::ContractSlotBudgetExceeded {
                required_slots: total_initial_slots,
                max_total_slots: self.max_total_slots,
            });
        }
        if total_initial_bytes > self.total_memory_budget_bytes {
            return Err(BufferPoolLifecycleError::ContractMemoryBudgetExceeded {
                required_bytes: total_initial_bytes,
                budget_bytes: self.total_memory_budget_bytes,
            });
        }
        Ok(())
    }

    pub fn recommended_default(contract_id: &str) -> Result<Self, BufferPoolLifecycleError> {
        let mono_256 =
            BufferBucketKey::new(1, 256, BufferAlignment::Align64, SamplePrecision::F32)?;
        let stereo_256 =
            BufferBucketKey::new(2, 256, BufferAlignment::Align64, SamplePrecision::F32)?;
        let stereo_512 =
            BufferBucketKey::new(2, 512, BufferAlignment::Align64, SamplePrecision::F32)?;
        let surround_512 =
            BufferBucketKey::new(8, 512, BufferAlignment::Align64, SamplePrecision::F32)?;

        let mut buckets = BTreeMap::new();
        buckets.insert(
            mono_256,
            BucketPreallocSpec {
                key: mono_256,
                min_reserved_slots: 8,
                initial_slots: 16,
                max_slots: 64,
                zero_fill_on_acquire: true,
                defer_release_by_default: false,
            },
        );
        buckets.insert(
            stereo_256,
            BucketPreallocSpec {
                key: stereo_256,
                min_reserved_slots: 16,
                initial_slots: 32,
                max_slots: 128,
                zero_fill_on_acquire: true,
                defer_release_by_default: false,
            },
        );
        buckets.insert(
            stereo_512,
            BucketPreallocSpec {
                key: stereo_512,
                min_reserved_slots: 8,
                initial_slots: 16,
                max_slots: 64,
                zero_fill_on_acquire: true,
                defer_release_by_default: true,
            },
        );
        buckets.insert(
            surround_512,
            BucketPreallocSpec {
                key: surround_512,
                min_reserved_slots: 4,
                initial_slots: 8,
                max_slots: 32,
                zero_fill_on_acquire: true,
                defer_release_by_default: true,
            },
        );

        let contract = Self {
            contract_id: contract_id.to_string(),
            total_memory_budget_bytes: 64 * 1024 * 1024,
            max_total_slots: 512,
            default_grace_epochs: DEFAULT_GRACE_EPOCHS,
            watermark_policy: WatermarkPolicy::default_policy(),
            shrink_budget: OfflineShrinkBudget::default_budget(),
            node_quota_policy: NodeQuotaPolicy::default_policy(),
            max_audit_events: DEFAULT_MAX_AUDIT_EVENTS,
            buckets,
        };
        contract.validate()?;
        Ok(contract)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct LeaseRequest {
    pub bucket_key: BufferBucketKey,
    pub owner_node_id: u64,
    pub purpose: LeasePurpose,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BufferLeaseHandle {
    pub bucket_key: BufferBucketKey,
    pub slot_index: u32,
    pub generation: u64,
    pub topology_id: u64,
    pub acquired_epoch: u64,
    pub owner_node_id: u64,
    pub purpose: LeasePurpose,
    pub zero_filled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BufferSlotRecord {
    pub slot_index: u32,
    pub generation: u64,
    pub state: SlotLifecycleState,
    pub owner_node_id: Option<u64>,
    pub topology_id: Option<u64>,
    pub purpose: Option<LeasePurpose>,
    pub acquired_epoch: Option<u64>,
    pub last_released_epoch: u64,
    pub reclaim_eligible_epoch: Option<u64>,
    pub lease_count: u64,
    pub defer_count: u64,
    pub retire_count: u64,
    pub needs_zero_fill: bool,
}

impl BufferSlotRecord {
    fn new_free(slot_index: u32, zero_fill: bool) -> Self {
        Self {
            slot_index,
            generation: 1,
            state: SlotLifecycleState::Free,
            owner_node_id: None,
            topology_id: None,
            purpose: None,
            acquired_epoch: None,
            last_released_epoch: 0,
            reclaim_eligible_epoch: None,
            lease_count: 0,
            defer_count: 0,
            retire_count: 0,
            needs_zero_fill: zero_fill,
        }
    }

    fn bump_generation(&mut self) -> Result<u64, BufferPoolLifecycleError> {
        if self.generation >= MAX_GENERATION_BEFORE_SATURATION {
            return Err(BufferPoolLifecycleError::GenerationCounterExhausted {
                slot_index: self.slot_index,
            });
        }
        self.generation += 1;
        Ok(self.generation)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct NodeLeaseUsage {
    pub active_leases: u32,
    pub active_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatermarkAlert {
    pub bucket_key: Option<BufferBucketKey>,
    pub severity: WatermarkSeverity,
    pub utilization_bps: u16,
    pub leased_slots: u32,
    pub deferred_slots: u32,
    pub free_slots: u32,
    pub committed_slots: u32,
    pub recommendation: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyMigrationPlan {
    pub target_topology_id: u64,
    pub grace_epochs: u64,
    pub required_slots_by_bucket: BTreeMap<BufferBucketKey, u32>,
    pub bridge_handles_to_preserve: BTreeSet<(BufferBucketKey, u32, u64)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologySwitchSummary {
    pub previous_topology_id: u64,
    pub active_topology_id: u64,
    pub active_bank: TopologyBank,
    pub swap_epoch: u64,
    pub reclaim_eligible_epoch: u64,
    pub deferred_slot_count: u32,
    pub preserved_bridge_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineReclaimCycleResult {
    pub executed_at_epoch: u64,
    pub safe_reclaim_epoch: u64,
    pub reclaimed_to_free_slots: u32,
    pub retired_slots: u32,
    pub released_bytes: u64,
    pub remaining_deferred_slots: u32,
    pub budget_capped: bool,
    pub topology_drain_completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketCompactionAdvice {
    pub key: BufferBucketKey,
    pub recommended_expand_slots: u32,
    pub recommended_retire_slots: u32,
    pub eligible_deferred_slots: u32,
    pub projected_memory_delta_bytes: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OfflineCompactionPlan {
    pub planned_at_epoch: u64,
    pub safe_reclaim_epoch: u64,
    pub total_expand_slots: u32,
    pub total_retire_slots: u32,
    pub total_eligible_deferred_slots: u32,
    pub projected_net_memory_delta_bytes: i64,
    pub fits_memory_budget: bool,
    pub bucket_advice: BTreeMap<BufferBucketKey, BucketCompactionAdvice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantCheckSummary {
    pub checked_buckets: u32,
    pub checked_slots: u32,
    pub active_leases_verified: u32,
    pub deferred_slots_verified: u32,
    pub retired_slots_verified: u32,
    pub tracked_nodes_verified: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BucketOccupancySnapshot {
    pub key: BufferBucketKey,
    pub slot_footprint_bytes: u64,
    pub aligned_payload_bytes: u64,
    pub alignment_padding_bytes: u64,
    pub total_slots: u32,
    pub committed_slots: u32,
    pub free_slots: u32,
    pub leased_slots: u32,
    pub deferred_slots: u32,
    pub retired_slots: u32,
    pub peak_leased_slots: u32,
    pub peak_committed_slots: u32,
    pub utilization_bps: u16,
    pub structural_fragmentation_bps: u16,
    pub reuse_ratio_bps: u16,
    pub max_generation: u64,
    pub watermark_severity: WatermarkSeverity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolAuditReport {
    pub contract_id: String,
    pub current_epoch: u64,
    pub safe_reclaim_epoch: u64,
    pub active_topology_id: u64,
    pub active_bank: TopologyBank,
    pub topology_switch_state: TopologySwitchState,
    pub total_memory_budget_bytes: u64,
    pub committed_memory_bytes: u64,
    pub active_payload_bytes: u64,
    pub deferred_backlog_bytes: u64,
    pub alignment_padding_total_bytes: u64,
    pub peak_committed_memory_bytes: u64,
    pub peak_active_payload_bytes: u64,
    pub alignment_overhead_bps: u16,
    pub pool_fragmentation_bps: u16,
    pub fragmentation_grade: FragmentationHealthGrade,
    pub pool_watermark_severity: WatermarkSeverity,
    pub rt_violation_counts: BTreeMap<RtViolationKind, u64>,
    pub total_rt_violations: u64,
    pub tracked_node_usage: BTreeMap<u64, NodeLeaseUsage>,
    pub recorded_event_count: usize,
    pub alerts: Vec<WatermarkAlert>,
    pub buckets: BTreeMap<BufferBucketKey, BucketOccupancySnapshot>,
    pub deterministic_digest: u64,
}

#[derive(Debug, Clone)]
struct BufferBucketState {
    spec: BucketPreallocSpec,
    slot_footprint_bytes: u64,
    aligned_payload_bytes: u64,
    alignment_padding_bytes: u64,
    slots: Vec<BufferSlotRecord>,
    free_indices: BTreeSet<u32>,
    leased_indices: BTreeSet<u32>,
    deferred_indices: BTreeSet<u32>,
    retired_indices: BTreeSet<u32>,
    peak_leased_slots: u32,
    peak_committed_slots: u32,
    total_leases_served: u64,
    reused_leases_served: u64,
    watermark_severity: WatermarkSeverity,
}

impl BufferBucketState {
    fn from_spec(spec: BucketPreallocSpec) -> Result<Self, BufferPoolLifecycleError> {
        spec.validate()?;
        let slot_footprint_bytes = spec.key.slot_footprint_bytes()?;
        let aligned_payload_bytes = spec.key.aligned_payload_bytes()?;
        let alignment_padding_bytes = spec.key.alignment_padding_bytes()?;

        let mut slots = Vec::with_capacity(spec.initial_slots as usize);
        let mut free_indices = BTreeSet::new();
        for index in 0..spec.initial_slots {
            slots.push(BufferSlotRecord::new_free(index, spec.zero_fill_on_acquire));
            free_indices.insert(index);
        }

        Ok(Self {
            spec: spec.clone(),
            slot_footprint_bytes,
            aligned_payload_bytes,
            alignment_padding_bytes,
            slots,
            free_indices,
            leased_indices: BTreeSet::new(),
            deferred_indices: BTreeSet::new(),
            retired_indices: BTreeSet::new(),
            peak_leased_slots: 0,
            peak_committed_slots: spec.initial_slots,
            total_leases_served: 0,
            reused_leases_served: 0,
            watermark_severity: WatermarkSeverity::Normal,
        })
    }

    fn committed_slots(&self) -> u32 {
        (self.free_indices.len() + self.leased_indices.len() + self.deferred_indices.len()) as u32
    }

    fn committed_bytes(&self) -> u64 {
        u64::from(self.committed_slots()).saturating_mul(self.slot_footprint_bytes)
    }

    fn active_payload_bytes(&self) -> u64 {
        (self.leased_indices.len() as u64).saturating_mul(self.aligned_payload_bytes)
    }

    fn deferred_backlog_bytes(&self) -> u64 {
        (self.deferred_indices.len() as u64).saturating_mul(self.slot_footprint_bytes)
    }

    fn utilization_bps(&self) -> u16 {
        let committed = self.committed_slots();
        if committed == 0 {
            return basis_points_scale();
        }
        let occupied = (self.leased_indices.len() + self.deferred_indices.len()) as u64;
        let scaled = match occupied
            .saturating_mul(BASIS_POINTS_DENOMINATOR)
            .checked_div(u64::from(committed))
        {
            Some(v) => v,
            None => BASIS_POINTS_DENOMINATOR,
        };
        scaled.min(BASIS_POINTS_DENOMINATOR) as u16
    }

    fn structural_fragmentation_bps(&self) -> u16 {
        let total = self.slots.len() as u64;
        if total == 0 {
            return 0;
        }
        let non_active_overhead = (self.deferred_indices.len() + self.retired_indices.len()) as u64;
        let scaled = match non_active_overhead
            .saturating_mul(BASIS_POINTS_DENOMINATOR)
            .checked_div(total)
        {
            Some(v) => v,
            None => 0,
        };
        scaled.min(BASIS_POINTS_DENOMINATOR) as u16
    }

    fn reuse_ratio_bps(&self) -> u16 {
        if self.total_leases_served == 0 {
            return 0;
        }
        let scaled = match self
            .reused_leases_served
            .saturating_mul(BASIS_POINTS_DENOMINATOR)
            .checked_div(self.total_leases_served)
        {
            Some(v) => v,
            None => 0,
        };
        scaled.min(BASIS_POINTS_DENOMINATOR) as u16
    }

    fn max_generation(&self) -> u64 {
        let mut highest = 0u64;
        for slot in &self.slots {
            if slot.generation > highest {
                highest = slot.generation;
            }
        }
        highest
    }

    fn refresh_watermark(&mut self, policy: WatermarkPolicy) -> WatermarkSeverity {
        let util = self.utilization_bps();
        let free = self.free_indices.len() as u32;
        let next = policy.evaluate_with_hysteresis(util, free, self.watermark_severity);
        self.watermark_severity = next;
        next
    }

    fn snapshot(&self) -> BucketOccupancySnapshot {
        BucketOccupancySnapshot {
            key: self.spec.key,
            slot_footprint_bytes: self.slot_footprint_bytes,
            aligned_payload_bytes: self.aligned_payload_bytes,
            alignment_padding_bytes: self.alignment_padding_bytes,
            total_slots: self.slots.len() as u32,
            committed_slots: self.committed_slots(),
            free_slots: self.free_indices.len() as u32,
            leased_slots: self.leased_indices.len() as u32,
            deferred_slots: self.deferred_indices.len() as u32,
            retired_slots: self.retired_indices.len() as u32,
            peak_leased_slots: self.peak_leased_slots,
            peak_committed_slots: self.peak_committed_slots,
            utilization_bps: self.utilization_bps(),
            structural_fragmentation_bps: self.structural_fragmentation_bps(),
            reuse_ratio_bps: self.reuse_ratio_bps(),
            max_generation: self.max_generation(),
            watermark_severity: self.watermark_severity,
        }
    }
}

#[derive(Debug, Clone)]
struct EpochGraceTracker {
    current_epoch: u64,
    observer_epochs: BTreeMap<u32, u64>,
}

impl EpochGraceTracker {
    fn new() -> Self {
        Self {
            current_epoch: 1,
            observer_epochs: BTreeMap::new(),
        }
    }

    fn register_observer(&mut self, observer_id: u32) {
        self.observer_epochs
            .entry(observer_id)
            .or_insert(self.current_epoch);
    }

    fn unregister_observer(&mut self, observer_id: u32) -> Result<(), BufferPoolLifecycleError> {
        if self.observer_epochs.remove(&observer_id).is_none() {
            return Err(BufferPoolLifecycleError::UnknownObserver { observer_id });
        }
        Ok(())
    }

    fn report_observer_epoch(
        &mut self,
        observer_id: u32,
        reported_epoch: u64,
    ) -> Result<u64, BufferPoolLifecycleError> {
        if reported_epoch > self.current_epoch {
            return Err(BufferPoolLifecycleError::ObserverEpochAheadOfPool {
                observer_id,
                reported_epoch,
                pool_epoch: self.current_epoch,
            });
        }
        if let Some(&previous) = self.observer_epochs.get(&observer_id) {
            if reported_epoch < previous {
                return Err(BufferPoolLifecycleError::ObserverEpochRegression {
                    observer_id,
                    previous_epoch: previous,
                    reported_epoch,
                });
            }
        }
        self.observer_epochs.insert(observer_id, reported_epoch);
        Ok(self.safe_reclaim_epoch())
    }

    fn advance_epoch(&mut self) -> Result<u64, BufferPoolLifecycleError> {
        self.current_epoch = match self.current_epoch.checked_add(1) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "全局缓冲池纪元递增",
                });
            }
        };
        Ok(self.current_epoch)
    }

    fn safe_reclaim_epoch(&self) -> u64 {
        let mut min_epoch = self.current_epoch;
        for &epoch in self.observer_epochs.values() {
            if epoch < min_epoch {
                min_epoch = epoch;
            }
        }
        min_epoch
    }
}

#[derive(Debug, Clone)]
pub struct AudioGraphBufferPool {
    contract: PoolPreallocContract,
    buckets: BTreeMap<BufferBucketKey, BufferBucketState>,
    epoch_tracker: EpochGraceTracker,
    active_topology_id: u64,
    active_bank: TopologyBank,
    topology_switch_state: TopologySwitchState,
    staged_plan: Option<TopologyMigrationPlan>,
    draining_topology_id: Option<u64>,
    peak_committed_memory_bytes: u64,
    peak_active_payload_bytes: u64,
    pool_watermark_severity: WatermarkSeverity,
    rt_violation_counts: BTreeMap<RtViolationKind, u64>,
    node_usage: BTreeMap<u64, NodeLeaseUsage>,
    audit_events: VecDeque<LifecycleAuditEvent>,
    next_event_sequence: u64,
}

impl AudioGraphBufferPool {
    pub fn from_contract(
        contract: PoolPreallocContract,
        initial_topology_id: u64,
    ) -> Result<Self, BufferPoolLifecycleError> {
        contract.validate()?;
        if initial_topology_id == 0 {
            return Err(BufferPoolLifecycleError::TopologyIdNotAdvancing {
                current_topology_id: 0,
                requested_topology_id: 0,
            });
        }
        let mut buckets = BTreeMap::new();
        let mut committed_bytes = 0u64;
        for (key, spec) in &contract.buckets {
            let state = BufferBucketState::from_spec(spec.clone())?;
            committed_bytes = match committed_bytes.checked_add(state.committed_bytes()) {
                Some(v) => v,
                None => {
                    return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                        operation: "初始缓冲池已提交内存统计",
                    });
                }
            };
            buckets.insert(*key, state);
        }

        let cap = contract.max_audit_events;
        let mut pool = Self {
            contract,
            buckets,
            epoch_tracker: EpochGraceTracker::new(),
            active_topology_id: initial_topology_id,
            active_bank: TopologyBank::Primary,
            topology_switch_state: TopologySwitchState::Stable,
            staged_plan: None,
            draining_topology_id: None,
            peak_committed_memory_bytes: committed_bytes,
            peak_active_payload_bytes: 0,
            pool_watermark_severity: WatermarkSeverity::Normal,
            rt_violation_counts: BTreeMap::new(),
            node_usage: BTreeMap::new(),
            audit_events: VecDeque::with_capacity(cap),
            next_event_sequence: 1,
        };
        pool.refresh_pool_metrics();
        Ok(pool)
    }

    pub fn contract(&self) -> &PoolPreallocContract {
        &self.contract
    }

    pub fn current_epoch(&self) -> u64 {
        self.epoch_tracker.current_epoch
    }

    pub fn safe_reclaim_epoch(&self) -> u64 {
        self.epoch_tracker.safe_reclaim_epoch()
    }

    pub fn active_topology_id(&self) -> u64 {
        self.active_topology_id
    }

    pub fn active_bank(&self) -> TopologyBank {
        self.active_bank
    }

    pub fn topology_switch_state(&self) -> TopologySwitchState {
        self.topology_switch_state
    }

    pub fn recent_audit_events(&self) -> Vec<LifecycleAuditEvent> {
        self.audit_events.iter().cloned().collect()
    }

    pub fn node_lease_usage(&self, owner_node_id: u64) -> NodeLeaseUsage {
        match self.node_usage.get(&owner_node_id) {
            Some(usage) => *usage,
            None => NodeLeaseUsage::default(),
        }
    }

    pub fn register_rt_observer(&mut self, observer_id: u32) {
        self.epoch_tracker.register_observer(observer_id);
    }

    pub fn unregister_rt_observer(
        &mut self,
        observer_id: u32,
    ) -> Result<(), BufferPoolLifecycleError> {
        self.epoch_tracker.unregister_observer(observer_id)
    }

    pub fn rt_report_observer_epoch(
        &mut self,
        observer_id: u32,
        reported_epoch: u64,
    ) -> Result<u64, BufferPoolLifecycleError> {
        self.epoch_tracker
            .report_observer_epoch(observer_id, reported_epoch)
    }

    pub fn advance_epoch(&mut self) -> Result<u64, BufferPoolLifecycleError> {
        self.epoch_tracker.advance_epoch()
    }

    fn push_event(
        &mut self,
        kind: LifecycleEventKind,
        bucket_key: Option<BufferBucketKey>,
        slot_index: Option<u32>,
        generation: Option<u64>,
        owner_node_id: Option<u64>,
    ) {
        if self.contract.max_audit_events == 0 {
            return;
        }
        if self.audit_events.len() >= self.contract.max_audit_events {
            let _ = self.audit_events.pop_front();
        }
        let seq = self.next_event_sequence;
        self.next_event_sequence = self.next_event_sequence.saturating_add(1);
        self.audit_events.push_back(LifecycleAuditEvent {
            sequence: seq,
            epoch: self.epoch_tracker.current_epoch,
            kind,
            bucket_key,
            slot_index,
            generation,
            owner_node_id,
            topology_id: self.active_topology_id,
        });
    }

    fn record_rt_violation(&mut self, kind: RtViolationKind) {
        let entry = self.rt_violation_counts.entry(kind).or_insert(0);
        *entry = entry.saturating_add(1);
        self.push_event(
            LifecycleEventKind::RtViolationRecorded,
            None,
            None,
            None,
            None,
        );
    }

    fn require_non_realtime(
        &mut self,
        ctx: ExecutionThreadContext,
        violation: RtViolationKind,
    ) -> Result<(), BufferPoolLifecycleError> {
        if let ExecutionThreadContext::RealtimeAudioCallback { callback_id } = ctx {
            self.record_rt_violation(violation);
            return Err(BufferPoolLifecycleError::RealtimeZeroAllocationViolation {
                callback_id,
                kind: violation,
            });
        }
        Ok(())
    }

    fn add_node_usage(&mut self, owner_node_id: u64, slot_bytes: u64) {
        let entry = self.node_usage.entry(owner_node_id).or_default();
        entry.active_leases = entry.active_leases.saturating_add(1);
        entry.active_bytes = entry.active_bytes.saturating_add(slot_bytes);
    }

    fn remove_node_usage(&mut self, owner_node_id: u64, slot_bytes: u64) {
        let should_remove = if let Some(entry) = self.node_usage.get_mut(&owner_node_id) {
            entry.active_leases = entry.active_leases.saturating_sub(1);
            entry.active_bytes = entry.active_bytes.saturating_sub(slot_bytes);
            entry.active_leases == 0
        } else {
            false
        };
        if should_remove {
            self.node_usage.remove(&owner_node_id);
        }
    }

    pub fn total_committed_slots(&self) -> u32 {
        let mut total = 0u32;
        for bucket in self.buckets.values() {
            total = total.saturating_add(bucket.committed_slots());
        }
        total
    }

    pub fn total_committed_memory_bytes(&self) -> u64 {
        let mut total = 0u64;
        for bucket in self.buckets.values() {
            total = total.saturating_add(bucket.committed_bytes());
        }
        total
    }

    pub fn total_active_payload_bytes(&self) -> u64 {
        let mut total = 0u64;
        for bucket in self.buckets.values() {
            total = total.saturating_add(bucket.active_payload_bytes());
        }
        total
    }

    pub fn total_deferred_slots(&self) -> u32 {
        let mut total = 0u32;
        for bucket in self.buckets.values() {
            total = total.saturating_add(bucket.deferred_indices.len() as u32);
        }
        total
    }

    fn refresh_pool_metrics(&mut self) {
        let committed_bytes = self.total_committed_memory_bytes();
        if committed_bytes > self.peak_committed_memory_bytes {
            self.peak_committed_memory_bytes = committed_bytes;
        }
        let active_payload = self.total_active_payload_bytes();
        if active_payload > self.peak_active_payload_bytes {
            self.peak_active_payload_bytes = active_payload;
        }
        let mut total_free = 0u32;
        let mut total_occupied = 0u64;
        let mut total_committed = 0u64;
        for bucket in self.buckets.values() {
            total_free = total_free.saturating_add(bucket.free_indices.len() as u32);
            total_occupied = total_occupied.saturating_add(
                (bucket.leased_indices.len() + bucket.deferred_indices.len()) as u64,
            );
            total_committed = total_committed.saturating_add(u64::from(bucket.committed_slots()));
        }
        let pool_util_bps = if total_committed == 0 {
            basis_points_scale()
        } else {
            let scaled = match total_occupied
                .saturating_mul(BASIS_POINTS_DENOMINATOR)
                .checked_div(total_committed)
            {
                Some(v) => v,
                None => BASIS_POINTS_DENOMINATOR,
            };
            scaled.min(BASIS_POINTS_DENOMINATOR) as u16
        };
        self.pool_watermark_severity = self.contract.watermark_policy.evaluate_with_hysteresis(
            pool_util_bps,
            total_free,
            self.pool_watermark_severity,
        );
    }

    pub fn acquire_lease(
        &mut self,
        ctx: ExecutionThreadContext,
        key: BufferBucketKey,
        owner_node_id: u64,
        purpose: LeasePurpose,
    ) -> Result<BufferLeaseHandle, BufferPoolLifecycleError> {
        if owner_node_id == 0 {
            return Err(BufferPoolLifecycleError::InvalidOwnerNodeId);
        }

        let slot_footprint = match self.buckets.get(&key) {
            Some(bucket) => bucket.slot_footprint_bytes,
            None => return Err(BufferPoolLifecycleError::BucketNotFound { key }),
        };

        let quota = self.contract.node_quota_policy;
        let current_usage = self.node_lease_usage(owner_node_id);
        if current_usage.active_leases >= quota.max_leases_per_node {
            if ctx.is_realtime() {
                self.record_rt_violation(RtViolationKind::RealtimeNodeQuotaExceeded);
            }
            return Err(BufferPoolLifecycleError::NodeLeaseQuotaExceeded {
                owner_node_id,
                current_leases: current_usage.active_leases,
                max_leases: quota.max_leases_per_node,
            });
        }
        let next_node_bytes = current_usage.active_bytes.saturating_add(slot_footprint);
        if next_node_bytes > quota.max_bytes_per_node {
            if ctx.is_realtime() {
                self.record_rt_violation(RtViolationKind::RealtimeNodeQuotaExceeded);
            }
            return Err(BufferPoolLifecycleError::NodeMemoryQuotaExceeded {
                owner_node_id,
                requested_total_bytes: next_node_bytes,
                max_bytes: quota.max_bytes_per_node,
            });
        }

        let current_epoch = self.epoch_tracker.current_epoch;
        let active_topology = self.active_topology_id;
        let watermark_policy = self.contract.watermark_policy;

        let Some(bucket) = self.buckets.get_mut(&key) else {
            return Err(BufferPoolLifecycleError::BucketNotFound { key });
        };

        let Some(&slot_index) = bucket.free_indices.iter().next() else {
            let active_slots = bucket.leased_indices.len() as u32;
            let deferred_slots = bucket.deferred_indices.len() as u32;
            let capacity_slots = bucket.committed_slots();
            bucket.refresh_watermark(watermark_policy);
            if ctx.is_realtime() {
                self.record_rt_violation(RtViolationKind::RealtimeBucketExhausted);
            }
            return Err(BufferPoolLifecycleError::BucketExhausted {
                key,
                active_slots,
                deferred_slots,
                capacity_slots,
            });
        };

        let idx = slot_index as usize;
        if idx >= bucket.slots.len() {
            return Err(BufferPoolLifecycleError::SlotOutOfRange {
                slot_index,
                slot_count: bucket.slots.len() as u32,
            });
        }

        if bucket.slots[idx].state != SlotLifecycleState::Free {
            return Err(BufferPoolLifecycleError::InvalidLifecycleTransition {
                slot_index,
                from: bucket.slots[idx].state,
                to: SlotLifecycleState::Leased,
            });
        }

        let new_generation = bucket.slots[idx].bump_generation()?;
        let zero_filled = bucket.spec.zero_fill_on_acquire || bucket.slots[idx].needs_zero_fill;
        let reused = bucket.slots[idx].lease_count > 0;

        bucket.free_indices.remove(&slot_index);
        bucket.leased_indices.insert(slot_index);

        let record = &mut bucket.slots[idx];
        record.state = SlotLifecycleState::Leased;
        record.owner_node_id = Some(owner_node_id);
        record.topology_id = Some(active_topology);
        record.purpose = Some(purpose);
        record.acquired_epoch = Some(current_epoch);
        record.reclaim_eligible_epoch = None;
        record.lease_count = record.lease_count.saturating_add(1);
        record.needs_zero_fill = false;

        bucket.total_leases_served = bucket.total_leases_served.saturating_add(1);
        if reused {
            bucket.reused_leases_served = bucket.reused_leases_served.saturating_add(1);
        }
        let current_leased = bucket.leased_indices.len() as u32;
        if current_leased > bucket.peak_leased_slots {
            bucket.peak_leased_slots = current_leased;
        }
        bucket.refresh_watermark(watermark_policy);

        self.add_node_usage(owner_node_id, slot_footprint);
        self.refresh_pool_metrics();
        self.push_event(
            LifecycleEventKind::LeaseAcquired,
            Some(key),
            Some(slot_index),
            Some(new_generation),
            Some(owner_node_id),
        );

        Ok(BufferLeaseHandle {
            bucket_key: key,
            slot_index,
            generation: new_generation,
            topology_id: active_topology,
            acquired_epoch: current_epoch,
            owner_node_id,
            purpose,
            zero_filled,
        })
    }

    pub fn acquire_lease_batch(
        &mut self,
        ctx: ExecutionThreadContext,
        requests: &[LeaseRequest],
    ) -> Result<Vec<BufferLeaseHandle>, BufferPoolLifecycleError> {
        if requests.is_empty() {
            return Err(BufferPoolLifecycleError::EmptyBatchRequest);
        }
        let mut acquired = Vec::with_capacity(requests.len());
        for req in requests {
            match self.acquire_lease(ctx, req.bucket_key, req.owner_node_id, req.purpose) {
                Ok(handle) => acquired.push(handle),
                Err(err) => {
                    for handle in acquired.into_iter().rev() {
                        let _ = self.release_lease_immediate_internal(handle);
                    }
                    self.push_event(
                        LifecycleEventKind::BatchRollbackExecuted,
                        Some(req.bucket_key),
                        None,
                        None,
                        Some(req.owner_node_id),
                    );
                    return Err(err);
                }
            }
        }
        Ok(acquired)
    }

    fn release_lease_immediate_internal(
        &mut self,
        handle: BufferLeaseHandle,
    ) -> Result<(), BufferPoolLifecycleError> {
        let current_epoch = self.epoch_tracker.current_epoch;
        let watermark_policy = self.contract.watermark_policy;
        let (slot_footprint, owner_to_clear) = {
            let Some(bucket) = self.buckets.get_mut(&handle.bucket_key) else {
                return Err(BufferPoolLifecycleError::BucketNotFound {
                    key: handle.bucket_key,
                });
            };
            let idx = handle.slot_index as usize;
            if idx >= bucket.slots.len() {
                return Err(BufferPoolLifecycleError::SlotOutOfRange {
                    slot_index: handle.slot_index,
                    slot_count: bucket.slots.len() as u32,
                });
            }
            let record = &mut bucket.slots[idx];
            if record.generation != handle.generation || record.state != SlotLifecycleState::Leased
            {
                return Err(BufferPoolLifecycleError::StaleGenerationHandle {
                    slot_index: handle.slot_index,
                    handle_generation: handle.generation,
                    current_generation: record.generation,
                });
            }
            let owner = record.owner_node_id;
            record.bump_generation()?;
            record.state = SlotLifecycleState::Free;
            record.owner_node_id = None;
            record.topology_id = None;
            record.purpose = None;
            record.acquired_epoch = None;
            record.last_released_epoch = current_epoch;
            record.reclaim_eligible_epoch = None;
            record.needs_zero_fill = bucket.spec.zero_fill_on_acquire;
            bucket.leased_indices.remove(&handle.slot_index);
            bucket.free_indices.insert(handle.slot_index);
            bucket.refresh_watermark(watermark_policy);
            (bucket.slot_footprint_bytes, owner)
        };
        if let Some(owner_id) = owner_to_clear {
            self.remove_node_usage(owner_id, slot_footprint);
        }
        self.refresh_pool_metrics();
        Ok(())
    }

    pub fn audit_handle(&self, handle: &BufferLeaseHandle) -> HandleAuditStatus {
        let Some(bucket) = self.buckets.get(&handle.bucket_key) else {
            return HandleAuditStatus::BucketMissing;
        };
        let idx = handle.slot_index as usize;
        let Some(record) = bucket.slots.get(idx) else {
            return HandleAuditStatus::SlotOutOfRange;
        };
        if record.state == SlotLifecycleState::Retired {
            return HandleAuditStatus::SlotRetired;
        }
        if record.generation != handle.generation {
            return HandleAuditStatus::StaleGeneration;
        }
        if record.state != SlotLifecycleState::Leased {
            return HandleAuditStatus::NotCurrentlyLeased;
        }
        if record.topology_id != Some(handle.topology_id) {
            return HandleAuditStatus::TopologyMismatch;
        }
        HandleAuditStatus::ValidActive
    }

    pub fn validate_active_handle(
        &self,
        handle: &BufferLeaseHandle,
        require_current_topology: bool,
    ) -> Result<&BufferSlotRecord, BufferPoolLifecycleError> {
        let Some(bucket) = self.buckets.get(&handle.bucket_key) else {
            return Err(BufferPoolLifecycleError::BucketNotFound {
                key: handle.bucket_key,
            });
        };
        let idx = handle.slot_index as usize;
        let Some(record) = bucket.slots.get(idx) else {
            return Err(BufferPoolLifecycleError::SlotOutOfRange {
                slot_index: handle.slot_index,
                slot_count: bucket.slots.len() as u32,
            });
        };
        if record.state == SlotLifecycleState::Retired {
            return Err(BufferPoolLifecycleError::RetiredSlotAccess {
                slot_index: handle.slot_index,
            });
        }
        if record.generation != handle.generation {
            return Err(BufferPoolLifecycleError::StaleGenerationHandle {
                slot_index: handle.slot_index,
                handle_generation: handle.generation,
                current_generation: record.generation,
            });
        }
        if record.state != SlotLifecycleState::Leased {
            return Err(BufferPoolLifecycleError::DoubleReleaseDetected {
                slot_index: handle.slot_index,
                current_state: record.state,
            });
        }
        if require_current_topology && handle.topology_id != self.active_topology_id {
            return Err(BufferPoolLifecycleError::TopologyMismatch {
                handle_topology_id: handle.topology_id,
                active_topology_id: self.active_topology_id,
            });
        }
        Ok(record)
    }

    pub fn release_lease(
        &mut self,
        handle: BufferLeaseHandle,
        force_deferred: bool,
        custom_grace_epochs: Option<u64>,
    ) -> Result<SlotLifecycleState, BufferPoolLifecycleError> {
        let current_epoch = self.epoch_tracker.current_epoch;
        let default_grace = self.contract.default_grace_epochs;
        let active_topology = self.active_topology_id;
        let watermark_policy = self.contract.watermark_policy;

        let (next_state, slot_footprint, owner_to_clear, bumped_generation) = {
            let Some(bucket) = self.buckets.get_mut(&handle.bucket_key) else {
                return Err(BufferPoolLifecycleError::BucketNotFound {
                    key: handle.bucket_key,
                });
            };
            let idx = handle.slot_index as usize;
            if idx >= bucket.slots.len() {
                return Err(BufferPoolLifecycleError::SlotOutOfRange {
                    slot_index: handle.slot_index,
                    slot_count: bucket.slots.len() as u32,
                });
            }

            let record = &mut bucket.slots[idx];
            if record.state == SlotLifecycleState::Retired {
                return Err(BufferPoolLifecycleError::RetiredSlotAccess {
                    slot_index: handle.slot_index,
                });
            }
            if record.generation != handle.generation {
                return Err(BufferPoolLifecycleError::StaleGenerationHandle {
                    slot_index: handle.slot_index,
                    handle_generation: handle.generation,
                    current_generation: record.generation,
                });
            }
            if record.state != SlotLifecycleState::Leased {
                return Err(BufferPoolLifecycleError::DoubleReleaseDetected {
                    slot_index: handle.slot_index,
                    current_state: record.state,
                });
            }

            let must_defer = force_deferred
                || bucket.spec.defer_release_by_default
                || handle.topology_id != active_topology;

            let owner = record.owner_node_id;
            let state_out = if must_defer {
                let grace = match custom_grace_epochs {
                    Some(g) => g,
                    None => default_grace,
                };
                if grace == 0 {
                    return Err(BufferPoolLifecycleError::InvalidGraceEpochs {
                        grace_epochs: grace,
                    });
                }
                let eligible_epoch = match current_epoch.checked_add(grace) {
                    Some(v) => v,
                    None => {
                        return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                            operation: "延迟回收目标纪元计算",
                        });
                    }
                };
                let next_gen = record.bump_generation()?;
                record.state = SlotLifecycleState::DeferredReclaim;
                record.owner_node_id = None;
                record.purpose = None;
                record.last_released_epoch = current_epoch;
                record.reclaim_eligible_epoch = Some(eligible_epoch);
                record.defer_count = record.defer_count.saturating_add(1);
                record.needs_zero_fill = true;
                bucket.leased_indices.remove(&handle.slot_index);
                bucket.deferred_indices.insert(handle.slot_index);
                (SlotLifecycleState::DeferredReclaim, next_gen)
            } else {
                let next_gen = record.bump_generation()?;
                record.state = SlotLifecycleState::Free;
                record.owner_node_id = None;
                record.topology_id = None;
                record.purpose = None;
                record.acquired_epoch = None;
                record.last_released_epoch = current_epoch;
                record.reclaim_eligible_epoch = None;
                record.needs_zero_fill = bucket.spec.zero_fill_on_acquire;
                bucket.leased_indices.remove(&handle.slot_index);
                bucket.free_indices.insert(handle.slot_index);
                (SlotLifecycleState::Free, next_gen)
            };

            bucket.refresh_watermark(watermark_policy);
            (state_out.0, bucket.slot_footprint_bytes, owner, state_out.1)
        };

        if let Some(owner_id) = owner_to_clear {
            self.remove_node_usage(owner_id, slot_footprint);
        }
        self.refresh_pool_metrics();
        let event_kind = if next_state == SlotLifecycleState::DeferredReclaim {
            LifecycleEventKind::LeaseDeferred
        } else {
            LifecycleEventKind::LeaseReleasedImmediate
        };
        self.push_event(
            event_kind,
            Some(handle.bucket_key),
            Some(handle.slot_index),
            Some(bumped_generation),
            owner_to_clear,
        );
        Ok(next_state)
    }

    pub fn release_lease_batch(
        &mut self,
        handles: &[BufferLeaseHandle],
        force_deferred: bool,
        custom_grace_epochs: Option<u64>,
    ) -> Result<Vec<SlotLifecycleState>, BufferPoolLifecycleError> {
        if handles.is_empty() {
            return Err(BufferPoolLifecycleError::EmptyBatchRequest);
        }
        for handle in handles {
            let _ = self.validate_active_handle(handle, false)?;
        }
        let mut results = Vec::with_capacity(handles.len());
        for &handle in handles {
            let state = self.release_lease(handle, force_deferred, custom_grace_epochs)?;
            results.push(state);
        }
        Ok(results)
    }

    pub fn purge_node_leases(
        &mut self,
        owner_node_id: u64,
        grace_epochs: Option<u64>,
    ) -> Result<u32, BufferPoolLifecycleError> {
        if owner_node_id == 0 {
            return Err(BufferPoolLifecycleError::InvalidOwnerNodeId);
        }
        let grace = match grace_epochs {
            Some(g) => g,
            None => self.contract.default_grace_epochs,
        };
        if grace == 0 {
            return Err(BufferPoolLifecycleError::InvalidGraceEpochs {
                grace_epochs: grace,
            });
        }
        let current_epoch = self.epoch_tracker.current_epoch;
        let eligible_epoch = match current_epoch.checked_add(grace) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "节点租借批量延迟回收纪元计算",
                });
            }
        };
        let watermark_policy = self.contract.watermark_policy;
        let mut purged_count = 0u32;

        for bucket in self.buckets.values_mut() {
            let leased_list: Vec<u32> = bucket.leased_indices.iter().copied().collect();
            for slot_index in leased_list {
                let idx = slot_index as usize;
                if bucket.slots[idx].owner_node_id != Some(owner_node_id) {
                    continue;
                }
                let rec = &mut bucket.slots[idx];
                rec.bump_generation()?;
                rec.state = SlotLifecycleState::DeferredReclaim;
                rec.owner_node_id = None;
                rec.purpose = None;
                rec.last_released_epoch = current_epoch;
                rec.reclaim_eligible_epoch = Some(eligible_epoch);
                rec.defer_count = rec.defer_count.saturating_add(1);
                rec.needs_zero_fill = true;
                bucket.leased_indices.remove(&slot_index);
                bucket.deferred_indices.insert(slot_index);
                purged_count = purged_count.saturating_add(1);
            }
            bucket.refresh_watermark(watermark_policy);
        }

        self.node_usage.remove(&owner_node_id);
        self.refresh_pool_metrics();
        if purged_count > 0 {
            self.push_event(
                LifecycleEventKind::NodeLeasesPurged,
                None,
                None,
                None,
                Some(owner_node_id),
            );
        }
        Ok(purged_count)
    }

    pub fn offline_register_bucket(
        &mut self,
        ctx: ExecutionThreadContext,
        spec: BucketPreallocSpec,
    ) -> Result<(), BufferPoolLifecycleError> {
        self.require_non_realtime(ctx, RtViolationKind::RealtimeBucketRegistrationAttempt)?;
        spec.validate()?;
        if self.buckets.contains_key(&spec.key) {
            return Err(BufferPoolLifecycleError::BucketAlreadyExists { key: spec.key });
        }

        let new_slots = match self.total_committed_slots().checked_add(spec.initial_slots) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "注册新桶总槽位检查",
                });
            }
        };
        if new_slots > self.contract.max_total_slots {
            return Err(BufferPoolLifecycleError::ContractSlotBudgetExceeded {
                required_slots: new_slots,
                max_total_slots: self.contract.max_total_slots,
            });
        }

        let added_bytes = spec.initial_memory_bytes()?;
        let new_bytes = match self.total_committed_memory_bytes().checked_add(added_bytes) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "注册新桶总内存检查",
                });
            }
        };
        if new_bytes > self.contract.total_memory_budget_bytes {
            return Err(BufferPoolLifecycleError::ContractMemoryBudgetExceeded {
                required_bytes: new_bytes,
                budget_bytes: self.contract.total_memory_budget_bytes,
            });
        }

        let bucket_key = spec.key;
        let state = BufferBucketState::from_spec(spec.clone())?;
        self.contract.buckets.insert(bucket_key, spec);
        self.buckets.insert(bucket_key, state);
        self.refresh_pool_metrics();
        self.push_event(
            LifecycleEventKind::BucketRegistered,
            Some(bucket_key),
            None,
            None,
            None,
        );
        Ok(())
    }

    pub fn offline_expand_bucket(
        &mut self,
        ctx: ExecutionThreadContext,
        key: BufferBucketKey,
        additional_slots: u32,
    ) -> Result<u32, BufferPoolLifecycleError> {
        self.require_non_realtime(ctx, RtViolationKind::RealtimeExpandAttempt)?;
        if additional_slots == 0 {
            let Some(bucket) = self.buckets.get(&key) else {
                return Err(BufferPoolLifecycleError::BucketNotFound { key });
            };
            return Ok(bucket.committed_slots());
        }

        let (slot_footprint, min_slots, max_slots, current_committed, retired_available) = {
            let Some(bucket) = self.buckets.get(&key) else {
                return Err(BufferPoolLifecycleError::BucketNotFound { key });
            };
            (
                bucket.slot_footprint_bytes,
                bucket.spec.min_reserved_slots,
                bucket.spec.max_slots,
                bucket.committed_slots(),
                bucket.retired_indices.len() as u32,
            )
        };

        let target_committed = match current_committed.checked_add(additional_slots) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "离线扩容槽位数计算",
                });
            }
        };
        if target_committed > max_slots {
            return Err(BufferPoolLifecycleError::InvalidBucketCapacity {
                min_slots,
                initial_slots: target_committed,
                max_slots,
            });
        }

        let pool_slots_after = match self.total_committed_slots().checked_add(additional_slots) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "离线扩容全局槽位检查",
                });
            }
        };
        if pool_slots_after > self.contract.max_total_slots {
            return Err(BufferPoolLifecycleError::ContractSlotBudgetExceeded {
                required_slots: pool_slots_after,
                max_total_slots: self.contract.max_total_slots,
            });
        }

        let added_bytes = match slot_footprint.checked_mul(u64::from(additional_slots)) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "离线扩容内存字节计算",
                });
            }
        };
        let pool_bytes_after = match self.total_committed_memory_bytes().checked_add(added_bytes) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "离线扩容全局内存检查",
                });
            }
        };
        if pool_bytes_after > self.contract.total_memory_budget_bytes {
            return Err(BufferPoolLifecycleError::ContractMemoryBudgetExceeded {
                required_bytes: pool_bytes_after,
                budget_bytes: self.contract.total_memory_budget_bytes,
            });
        }

        let current_epoch = self.epoch_tracker.current_epoch;
        let watermark_policy = self.contract.watermark_policy;
        let mut reactivated_events = Vec::new();
        let updated_committed = {
            let Some(bucket) = self.buckets.get_mut(&key) else {
                return Err(BufferPoolLifecycleError::BucketNotFound { key });
            };

            let reactivate_count = additional_slots.min(retired_available);
            let to_reactivate: Vec<u32> = bucket
                .retired_indices
                .iter()
                .take(reactivate_count as usize)
                .copied()
                .collect();
            for slot_index in to_reactivate {
                let idx = slot_index as usize;
                let bumped = bucket.slots[idx].bump_generation()?;
                bucket.slots[idx].state = SlotLifecycleState::Free;
                bucket.slots[idx].last_released_epoch = current_epoch;
                bucket.slots[idx].needs_zero_fill = true;
                bucket.retired_indices.remove(&slot_index);
                bucket.free_indices.insert(slot_index);
                reactivated_events.push((slot_index, bumped));
            }

            let fresh_count = additional_slots - reactivate_count;
            for _ in 0..fresh_count {
                let next_index = bucket.slots.len() as u32;
                let mut rec =
                    BufferSlotRecord::new_free(next_index, bucket.spec.zero_fill_on_acquire);
                rec.last_released_epoch = current_epoch;
                bucket.slots.push(rec);
                bucket.free_indices.insert(next_index);
            }

            let committed_now = bucket.committed_slots();
            if committed_now > bucket.peak_committed_slots {
                bucket.peak_committed_slots = committed_now;
            }
            bucket.refresh_watermark(watermark_policy);
            committed_now
        };

        for (slot_index, bumped) in reactivated_events {
            self.push_event(
                LifecycleEventKind::SlotReactivated,
                Some(key),
                Some(slot_index),
                Some(bumped),
                None,
            );
        }
        self.refresh_pool_metrics();
        self.push_event(
            LifecycleEventKind::BucketExpanded,
            Some(key),
            None,
            None,
            None,
        );
        Ok(updated_committed)
    }

    pub fn stage_topology_migration(
        &mut self,
        ctx: ExecutionThreadContext,
        plan: TopologyMigrationPlan,
    ) -> Result<TopologyBank, BufferPoolLifecycleError> {
        self.require_non_realtime(ctx, RtViolationKind::RealtimeTopologyStageAttempt)?;
        if self.topology_switch_state != TopologySwitchState::Stable {
            return Err(BufferPoolLifecycleError::TopologySwitchInProgress {
                current_state: self.topology_switch_state,
            });
        }
        if plan.target_topology_id <= self.active_topology_id {
            return Err(BufferPoolLifecycleError::TopologyIdNotAdvancing {
                current_topology_id: self.active_topology_id,
                requested_topology_id: plan.target_topology_id,
            });
        }
        if plan.grace_epochs == 0 {
            return Err(BufferPoolLifecycleError::InvalidGraceEpochs {
                grace_epochs: plan.grace_epochs,
            });
        }

        for (key, &needed_slots) in &plan.required_slots_by_bucket {
            let Some(bucket) = self.buckets.get(key) else {
                return Err(BufferPoolLifecycleError::BucketNotFound { key: *key });
            };
            let preserved_in_bucket = plan
                .bridge_handles_to_preserve
                .iter()
                .filter(|(bkey, _, _)| bkey == key)
                .count() as u32;
            let available = (bucket.free_indices.len() as u32).saturating_add(preserved_in_bucket);
            if available < needed_slots {
                return Err(BufferPoolLifecycleError::TopologyPlanInsufficientCapacity {
                    key: *key,
                    needed_slots,
                    available_slots: available,
                });
            }
        }

        for &(key, slot_index, generation) in &plan.bridge_handles_to_preserve {
            let Some(bucket) = self.buckets.get(&key) else {
                return Err(BufferPoolLifecycleError::BucketNotFound { key });
            };
            let idx = slot_index as usize;
            let Some(rec) = bucket.slots.get(idx) else {
                return Err(BufferPoolLifecycleError::SlotOutOfRange {
                    slot_index,
                    slot_count: bucket.slots.len() as u32,
                });
            };
            if rec.state == SlotLifecycleState::Retired {
                return Err(BufferPoolLifecycleError::RetiredSlotAccess { slot_index });
            }
            if rec.generation != generation {
                return Err(BufferPoolLifecycleError::StaleGenerationHandle {
                    slot_index,
                    handle_generation: generation,
                    current_generation: rec.generation,
                });
            }
            if rec.state != SlotLifecycleState::Leased {
                return Err(BufferPoolLifecycleError::InvalidLifecycleTransition {
                    slot_index,
                    from: rec.state,
                    to: SlotLifecycleState::Leased,
                });
            }
        }

        let staging_bank = self.active_bank.opposite();
        self.staged_plan = Some(plan);
        self.topology_switch_state = TopologySwitchState::Staging;
        self.push_event(LifecycleEventKind::TopologyStaged, None, None, None, None);
        Ok(staging_bank)
    }

    pub fn abort_staged_topology(
        &mut self,
        ctx: ExecutionThreadContext,
    ) -> Result<(), BufferPoolLifecycleError> {
        self.require_non_realtime(ctx, RtViolationKind::RealtimeTopologyAbortAttempt)?;
        if self.topology_switch_state != TopologySwitchState::Staging {
            return Err(BufferPoolLifecycleError::TopologyNotStaging {
                current_state: self.topology_switch_state,
            });
        }
        self.staged_plan = None;
        self.topology_switch_state = TopologySwitchState::Stable;
        self.push_event(LifecycleEventKind::TopologyAborted, None, None, None, None);
        Ok(())
    }

    pub fn commit_topology_swap(
        &mut self,
    ) -> Result<TopologySwitchSummary, BufferPoolLifecycleError> {
        if self.topology_switch_state != TopologySwitchState::Staging {
            return Err(BufferPoolLifecycleError::TopologyNotStaging {
                current_state: self.topology_switch_state,
            });
        }
        let Some(plan) = self.staged_plan.take() else {
            return Err(BufferPoolLifecycleError::TopologyNotStaging {
                current_state: self.topology_switch_state,
            });
        };

        let swap_epoch = self.epoch_tracker.advance_epoch()?;
        let reclaim_eligible_epoch = match swap_epoch.checked_add(plan.grace_epochs) {
            Some(v) => v,
            None => {
                return Err(BufferPoolLifecycleError::ArithmeticOverflow {
                    operation: "拓扑切换宽限纪元计算",
                });
            }
        };

        let previous_topology_id = self.active_topology_id;
        let next_topology_id = plan.target_topology_id;
        let watermark_policy = self.contract.watermark_policy;

        let mut deferred_slot_count = 0u32;
        let mut preserved_bridge_count = 0u32;
        let mut node_decrements: Vec<(u64, u64)> = Vec::new();

        for (key, bucket) in &mut self.buckets {
            let leased_snapshot: Vec<u32> = bucket.leased_indices.iter().copied().collect();
            for slot_index in leased_snapshot {
                let idx = slot_index as usize;
                let rec = &mut bucket.slots[idx];
                if rec.topology_id != Some(previous_topology_id) {
                    continue;
                }
                let bridge_tuple = (*key, slot_index, rec.generation);
                if plan.bridge_handles_to_preserve.contains(&bridge_tuple) {
                    rec.topology_id = Some(next_topology_id);
                    rec.purpose = Some(LeasePurpose::TopologyBridge);
                    preserved_bridge_count = preserved_bridge_count.saturating_add(1);
                } else {
                    if let Some(owner_id) = rec.owner_node_id {
                        node_decrements.push((owner_id, bucket.slot_footprint_bytes));
                    }
                    rec.bump_generation()?;
                    rec.state = SlotLifecycleState::DeferredReclaim;
                    rec.owner_node_id = None;
                    rec.purpose = None;
                    rec.last_released_epoch = swap_epoch;
                    rec.reclaim_eligible_epoch = Some(reclaim_eligible_epoch);
                    rec.defer_count = rec.defer_count.saturating_add(1);
                    rec.needs_zero_fill = true;
                    bucket.leased_indices.remove(&slot_index);
                    bucket.deferred_indices.insert(slot_index);
                    deferred_slot_count = deferred_slot_count.saturating_add(1);
                }
            }
            bucket.refresh_watermark(watermark_policy);
        }

        for (owner_id, bytes) in node_decrements {
            self.remove_node_usage(owner_id, bytes);
        }

        self.active_topology_id = next_topology_id;
        self.active_bank = self.active_bank.opposite();
        if deferred_slot_count > 0 {
            self.draining_topology_id = Some(previous_topology_id);
            self.topology_switch_state = TopologySwitchState::DrainingPrevious;
        } else {
            self.draining_topology_id = None;
            self.topology_switch_state = TopologySwitchState::Stable;
        }
        self.refresh_pool_metrics();
        self.push_event(LifecycleEventKind::TopologySwapped, None, None, None, None);

        Ok(TopologySwitchSummary {
            previous_topology_id,
            active_topology_id: next_topology_id,
            active_bank: self.active_bank,
            swap_epoch,
            reclaim_eligible_epoch,
            deferred_slot_count,
            preserved_bridge_count,
        })
    }

    pub fn offline_reclaim_and_shrink(
        &mut self,
        ctx: ExecutionThreadContext,
        allow_shrink_retire: bool,
    ) -> Result<OfflineReclaimCycleResult, BufferPoolLifecycleError> {
        self.require_non_realtime(ctx, RtViolationKind::RealtimeOfflineReclaimAttempt)?;

        let current_epoch = self.epoch_tracker.current_epoch;
        let safe_epoch = self.epoch_tracker.safe_reclaim_epoch();
        let budget = self.contract.shrink_budget;
        let watermark_policy = self.contract.watermark_policy;

        let mut reclaimed_to_free_slots = 0u32;
        let mut retired_slots = 0u32;
        let mut released_bytes = 0u64;
        let mut budget_capped = false;
        let mut reclaim_events: Vec<(LifecycleEventKind, BufferBucketKey, u32, u64)> = Vec::new();

        for (key, bucket) in &mut self.buckets {
            let deferred_list: Vec<u32> = bucket.deferred_indices.iter().copied().collect();
            for slot_index in deferred_list {
                let idx = slot_index as usize;
                let eligible = match bucket.slots[idx].reclaim_eligible_epoch {
                    Some(v) => v,
                    None => u64::MAX,
                };
                if safe_epoch < eligible {
                    continue;
                }
                if reclaimed_to_free_slots >= budget.max_reclaim_slots_per_pass
                    || released_bytes.saturating_add(bucket.slot_footprint_bytes)
                        > budget.max_reclaim_bytes_per_pass
                {
                    budget_capped = true;
                    break;
                }
                let bumped = bucket.slots[idx].bump_generation()?;
                bucket.slots[idx].state = SlotLifecycleState::Free;
                bucket.slots[idx].topology_id = None;
                bucket.slots[idx].acquired_epoch = None;
                bucket.slots[idx].reclaim_eligible_epoch = None;
                bucket.slots[idx].last_released_epoch = current_epoch;
                bucket.slots[idx].needs_zero_fill = bucket.spec.zero_fill_on_acquire;
                bucket.deferred_indices.remove(&slot_index);
                bucket.free_indices.insert(slot_index);
                reclaimed_to_free_slots = reclaimed_to_free_slots.saturating_add(1);
                released_bytes = released_bytes.saturating_add(bucket.slot_footprint_bytes);
                reclaim_events.push((
                    LifecycleEventKind::SlotReclaimedToFree,
                    *key,
                    slot_index,
                    bumped,
                ));
            }
            bucket.refresh_watermark(watermark_policy);
        }

        if allow_shrink_retire && budget.max_retire_slots_per_pass > 0 {
            for (key, bucket) in &mut self.buckets {
                if retired_slots >= budget.max_retire_slots_per_pass {
                    budget_capped = true;
                    break;
                }
                let committed = bucket.committed_slots();
                let occupied = (bucket.leased_indices.len() + bucket.deferred_indices.len()) as u32;
                let headroom_scaled = u64::from(occupied)
                    .saturating_mul(u64::from(budget.preserve_headroom_bps))
                    .saturating_add(BASIS_POINTS_DENOMINATOR - 1)
                    / BASIS_POINTS_DENOMINATOR;
                let target_floor = bucket
                    .spec
                    .min_reserved_slots
                    .max(occupied.saturating_add(headroom_scaled as u32));
                if committed <= target_floor {
                    continue;
                }
                let max_shrinkable = committed - target_floor;
                let mut shrunk_in_bucket = 0u32;

                let free_candidates: Vec<u32> = bucket.free_indices.iter().rev().copied().collect();
                for slot_index in free_candidates {
                    if shrunk_in_bucket >= max_shrinkable {
                        break;
                    }
                    if retired_slots >= budget.max_retire_slots_per_pass {
                        budget_capped = true;
                        break;
                    }
                    let idx = slot_index as usize;
                    let idle_epochs =
                        current_epoch.saturating_sub(bucket.slots[idx].last_released_epoch);
                    if idle_epochs < budget.min_idle_epochs_before_retire {
                        continue;
                    }
                    if released_bytes.saturating_add(bucket.slot_footprint_bytes)
                        > budget.max_reclaim_bytes_per_pass
                    {
                        budget_capped = true;
                        break;
                    }

                    let bumped = bucket.slots[idx].bump_generation()?;
                    bucket.slots[idx].state = SlotLifecycleState::Retired;
                    bucket.slots[idx].retire_count =
                        bucket.slots[idx].retire_count.saturating_add(1);
                    bucket.free_indices.remove(&slot_index);
                    bucket.retired_indices.insert(slot_index);

                    shrunk_in_bucket = shrunk_in_bucket.saturating_add(1);
                    retired_slots = retired_slots.saturating_add(1);
                    released_bytes = released_bytes.saturating_add(bucket.slot_footprint_bytes);
                    reclaim_events.push((
                        LifecycleEventKind::SlotRetired,
                        *key,
                        slot_index,
                        bumped,
                    ));
                }
                bucket.refresh_watermark(watermark_policy);
            }
        }

        for (kind, key, slot_index, bumped) in reclaim_events {
            self.push_event(kind, Some(key), Some(slot_index), Some(bumped), None);
        }

        let remaining_deferred_slots = self.total_deferred_slots();
        let mut topology_drain_completed = false;
        if self.topology_switch_state == TopologySwitchState::DrainingPrevious {
            let drain_target = self.draining_topology_id;
            let mut still_draining = false;
            for bucket in self.buckets.values() {
                for &slot_index in &bucket.deferred_indices {
                    if bucket.slots[slot_index as usize].topology_id == drain_target {
                        still_draining = true;
                        break;
                    }
                }
                if still_draining {
                    break;
                }
            }
            if !still_draining {
                self.draining_topology_id = None;
                self.topology_switch_state = TopologySwitchState::Stable;
                topology_drain_completed = true;
                self.push_event(
                    LifecycleEventKind::TopologyDrainFinished,
                    None,
                    None,
                    None,
                    None,
                );
            }
        }

        self.refresh_pool_metrics();

        Ok(OfflineReclaimCycleResult {
            executed_at_epoch: current_epoch,
            safe_reclaim_epoch: safe_epoch,
            reclaimed_to_free_slots,
            retired_slots,
            released_bytes,
            remaining_deferred_slots,
            budget_capped,
            topology_drain_completed,
        })
    }

    pub fn plan_offline_compaction(&self) -> OfflineCompactionPlan {
        let current_epoch = self.epoch_tracker.current_epoch;
        let safe_epoch = self.epoch_tracker.safe_reclaim_epoch();
        let budget = self.contract.shrink_budget;
        let mut bucket_advice = BTreeMap::new();
        let mut total_expand_slots = 0u32;
        let mut total_retire_slots = 0u32;
        let mut total_eligible_deferred_slots = 0u32;
        let mut net_delta: i64 = 0;

        for (key, bucket) in &self.buckets {
            let mut eligible_deferred = 0u32;
            for &slot_index in &bucket.deferred_indices {
                let eligible = match bucket.slots[slot_index as usize].reclaim_eligible_epoch {
                    Some(v) => v,
                    None => u64::MAX,
                };
                if safe_epoch >= eligible {
                    eligible_deferred = eligible_deferred.saturating_add(1);
                }
            }

            let committed = bucket.committed_slots();
            let occupied = (bucket.leased_indices.len() + bucket.deferred_indices.len()) as u32;
            let mut expand_slots = 0u32;
            let mut retire_slots = 0u32;

            if bucket.watermark_severity >= WatermarkSeverity::Warning
                && committed < bucket.spec.max_slots
            {
                let desired_headroom = (occupied / 2).max(2);
                let target = occupied
                    .saturating_add(desired_headroom)
                    .min(bucket.spec.max_slots);
                if target > committed {
                    expand_slots = target - committed;
                }
            } else {
                let headroom_scaled = u64::from(occupied)
                    .saturating_mul(u64::from(budget.preserve_headroom_bps))
                    .saturating_add(BASIS_POINTS_DENOMINATOR - 1)
                    / BASIS_POINTS_DENOMINATOR;
                let floor = bucket
                    .spec
                    .min_reserved_slots
                    .max(occupied.saturating_add(headroom_scaled as u32));
                if committed > floor {
                    let mut idle_eligible = 0u32;
                    for &slot_index in &bucket.free_indices {
                        let idle = current_epoch
                            .saturating_sub(bucket.slots[slot_index as usize].last_released_epoch);
                        if idle >= budget.min_idle_epochs_before_retire {
                            idle_eligible = idle_eligible.saturating_add(1);
                        }
                    }
                    retire_slots = (committed - floor)
                        .min(idle_eligible)
                        .min(budget.max_retire_slots_per_pass);
                }
            }

            let footprint_i64 = bucket.slot_footprint_bytes.min(i64::MAX as u64) as i64;
            let delta =
                (i64::from(expand_slots) - i64::from(retire_slots)).saturating_mul(footprint_i64);

            total_expand_slots = total_expand_slots.saturating_add(expand_slots);
            total_retire_slots = total_retire_slots.saturating_add(retire_slots);
            total_eligible_deferred_slots =
                total_eligible_deferred_slots.saturating_add(eligible_deferred);
            net_delta = net_delta.saturating_add(delta);

            bucket_advice.insert(
                *key,
                BucketCompactionAdvice {
                    key: *key,
                    recommended_expand_slots: expand_slots,
                    recommended_retire_slots: retire_slots,
                    eligible_deferred_slots: eligible_deferred,
                    projected_memory_delta_bytes: delta,
                },
            );
        }

        let current_bytes = self.total_committed_memory_bytes();
        let projected_bytes = if net_delta >= 0 {
            current_bytes.saturating_add(net_delta as u64)
        } else {
            current_bytes.saturating_sub(net_delta.unsigned_abs())
        };

        OfflineCompactionPlan {
            planned_at_epoch: current_epoch,
            safe_reclaim_epoch: safe_epoch,
            total_expand_slots,
            total_retire_slots,
            total_eligible_deferred_slots,
            projected_net_memory_delta_bytes: net_delta,
            fits_memory_budget: projected_bytes <= self.contract.total_memory_budget_bytes,
            bucket_advice,
        }
    }

    pub fn verify_pool_invariants(
        &self,
    ) -> Result<InvariantCheckSummary, BufferPoolLifecycleError> {
        if self.safe_reclaim_epoch() > self.current_epoch() {
            return Err(BufferPoolLifecycleError::InvariantViolation {
                detail: "安全回收纪元大于缓冲池当前纪元".to_string(),
            });
        }
        if self.total_committed_memory_bytes() > self.contract.total_memory_budget_bytes {
            return Err(BufferPoolLifecycleError::InvariantViolation {
                detail: "已提交总内存超出契约预算上限".to_string(),
            });
        }
        if self.total_committed_slots() > self.contract.max_total_slots {
            return Err(BufferPoolLifecycleError::InvariantViolation {
                detail: "已提交总槽位数超出契约上限".to_string(),
            });
        }

        let mut checked_slots = 0u32;
        let mut active_leases_verified = 0u32;
        let mut deferred_slots_verified = 0u32;
        let mut retired_slots_verified = 0u32;
        let mut recomputed_node_leases: BTreeMap<u64, NodeLeaseUsage> = BTreeMap::new();

        for bucket in self.buckets.values() {
            let total = bucket.slots.len() as u32;
            let partition_sum = bucket.free_indices.len()
                + bucket.leased_indices.len()
                + bucket.deferred_indices.len()
                + bucket.retired_indices.len();
            if partition_sum != bucket.slots.len() {
                return Err(BufferPoolLifecycleError::InvariantViolation {
                    detail: "槽位四态索引集合总数与槽位表长度不一致".to_string(),
                });
            }

            for (idx, rec) in bucket.slots.iter().enumerate() {
                let slot_idx = idx as u32;
                if rec.slot_index != slot_idx {
                    return Err(BufferPoolLifecycleError::InvariantViolation {
                        detail: "槽位记录索引与数组下标不一致".to_string(),
                    });
                }
                if rec.generation == 0 {
                    return Err(BufferPoolLifecycleError::InvariantViolation {
                        detail: "槽位代际计数器不能为 0".to_string(),
                    });
                }
                let in_free = bucket.free_indices.contains(&slot_idx);
                let in_leased = bucket.leased_indices.contains(&slot_idx);
                let in_deferred = bucket.deferred_indices.contains(&slot_idx);
                let in_retired = bucket.retired_indices.contains(&slot_idx);
                let membership_count = usize::from(in_free)
                    + usize::from(in_leased)
                    + usize::from(in_deferred)
                    + usize::from(in_retired);
                if membership_count != 1 {
                    return Err(BufferPoolLifecycleError::InvariantViolation {
                        detail: "槽位状态集合存在重叠或遗漏".to_string(),
                    });
                }
                match rec.state {
                    SlotLifecycleState::Free => {
                        if !in_free || rec.owner_node_id.is_some() {
                            return Err(BufferPoolLifecycleError::InvariantViolation {
                                detail: "空闲槽位存在残留归属或集合不匹配".to_string(),
                            });
                        }
                    }
                    SlotLifecycleState::Leased => {
                        let Some(owner_id) = rec.owner_node_id else {
                            return Err(BufferPoolLifecycleError::InvariantViolation {
                                detail: "已租借槽位缺少归属音频节点标识".to_string(),
                            });
                        };
                        if !in_leased || rec.topology_id.is_none() {
                            return Err(BufferPoolLifecycleError::InvariantViolation {
                                detail: "已租借槽位集合或拓扑标识不完整".to_string(),
                            });
                        }
                        let entry = recomputed_node_leases.entry(owner_id).or_default();
                        entry.active_leases = entry.active_leases.saturating_add(1);
                        entry.active_bytes = entry
                            .active_bytes
                            .saturating_add(bucket.slot_footprint_bytes);
                        active_leases_verified = active_leases_verified.saturating_add(1);
                    }
                    SlotLifecycleState::DeferredReclaim => {
                        if !in_deferred || rec.reclaim_eligible_epoch.is_none() {
                            return Err(BufferPoolLifecycleError::InvariantViolation {
                                detail: "延迟回收槽位缺少可回收纪元或集合不匹配".to_string(),
                            });
                        }
                        deferred_slots_verified = deferred_slots_verified.saturating_add(1);
                    }
                    SlotLifecycleState::Retired => {
                        if !in_retired || rec.owner_node_id.is_some() {
                            return Err(BufferPoolLifecycleError::InvariantViolation {
                                detail: "已退休槽位存在残留归属或集合不匹配".to_string(),
                            });
                        }
                        retired_slots_verified = retired_slots_verified.saturating_add(1);
                    }
                }
                checked_slots = checked_slots.saturating_add(1);
            }

            if bucket.committed_slots() > bucket.spec.max_slots || total == 0 {
                return Err(BufferPoolLifecycleError::InvariantViolation {
                    detail: "缓冲桶已提交槽位超出单桶上限".to_string(),
                });
            }
        }

        if recomputed_node_leases != self.node_usage {
            return Err(BufferPoolLifecycleError::InvariantViolation {
                detail: "单节点租借配额账本与实际槽位归属不一致".to_string(),
            });
        }

        Ok(InvariantCheckSummary {
            checked_buckets: self.buckets.len() as u32,
            checked_slots,
            active_leases_verified,
            deferred_slots_verified,
            retired_slots_verified,
            tracked_nodes_verified: self.node_usage.len() as u32,
        })
    }

    pub fn build_audit_report(&self) -> PoolAuditReport {
        let mut bucket_snapshots = BTreeMap::new();
        let mut alerts = Vec::new();
        let mut committed_memory_bytes = 0u64;
        let mut active_payload_bytes = 0u64;
        let mut deferred_backlog_bytes = 0u64;
        let mut alignment_padding_total_bytes = 0u64;
        let mut total_slots_all = 0u64;
        let mut fragmented_slots_all = 0u64;

        for (key, bucket) in &self.buckets {
            let snap = bucket.snapshot();
            committed_memory_bytes =
                committed_memory_bytes.saturating_add(bucket.committed_bytes());
            active_payload_bytes =
                active_payload_bytes.saturating_add(bucket.active_payload_bytes());
            deferred_backlog_bytes =
                deferred_backlog_bytes.saturating_add(bucket.deferred_backlog_bytes());
            alignment_padding_total_bytes = alignment_padding_total_bytes.saturating_add(
                u64::from(snap.committed_slots).saturating_mul(snap.alignment_padding_bytes),
            );
            total_slots_all = total_slots_all.saturating_add(u64::from(snap.total_slots));
            fragmented_slots_all = fragmented_slots_all
                .saturating_add(u64::from(snap.deferred_slots + snap.retired_slots));

            if snap.watermark_severity != WatermarkSeverity::Normal {
                alerts.push(WatermarkAlert {
                    bucket_key: Some(*key),
                    severity: snap.watermark_severity,
                    utilization_bps: snap.utilization_bps,
                    leased_slots: snap.leased_slots,
                    deferred_slots: snap.deferred_slots,
                    free_slots: snap.free_slots,
                    committed_slots: snap.committed_slots,
                    recommendation: recommendation_for_severity(snap.watermark_severity),
                });
            }
            bucket_snapshots.insert(*key, snap);
        }

        if self.pool_watermark_severity != WatermarkSeverity::Normal {
            let mut total_leased = 0u32;
            let mut total_deferred = 0u32;
            let mut total_free = 0u32;
            let mut total_committed = 0u32;
            for snap in bucket_snapshots.values() {
                total_leased = total_leased.saturating_add(snap.leased_slots);
                total_deferred = total_deferred.saturating_add(snap.deferred_slots);
                total_free = total_free.saturating_add(snap.free_slots);
                total_committed = total_committed.saturating_add(snap.committed_slots);
            }
            let pool_util_bps = if total_committed == 0 {
                basis_points_scale()
            } else {
                let scaled = match u64::from(total_leased + total_deferred)
                    .saturating_mul(BASIS_POINTS_DENOMINATOR)
                    .checked_div(u64::from(total_committed))
                {
                    Some(v) => v,
                    None => BASIS_POINTS_DENOMINATOR,
                };
                scaled.min(BASIS_POINTS_DENOMINATOR) as u16
            };
            alerts.push(WatermarkAlert {
                bucket_key: None,
                severity: self.pool_watermark_severity,
                utilization_bps: pool_util_bps,
                leased_slots: total_leased,
                deferred_slots: total_deferred,
                free_slots: total_free,
                committed_slots: total_committed,
                recommendation: recommendation_for_severity(self.pool_watermark_severity),
            });
        }

        let alignment_overhead_bps = if committed_memory_bytes == 0 {
            0
        } else {
            let scaled = match alignment_padding_total_bytes
                .saturating_mul(BASIS_POINTS_DENOMINATOR)
                .checked_div(committed_memory_bytes)
            {
                Some(v) => v,
                None => 0,
            };
            scaled.min(BASIS_POINTS_DENOMINATOR) as u16
        };

        let pool_fragmentation_bps = if total_slots_all == 0 {
            0
        } else {
            let scaled = match fragmented_slots_all
                .saturating_mul(BASIS_POINTS_DENOMINATOR)
                .checked_div(total_slots_all)
            {
                Some(v) => v,
                None => 0,
            };
            scaled.min(BASIS_POINTS_DENOMINATOR) as u16
        };

        let fragmentation_grade =
            if committed_memory_bytes > self.contract.total_memory_budget_bytes {
                FragmentationHealthGrade::OverBudget
            } else if pool_fragmentation_bps <= 500 {
                FragmentationHealthGrade::Optimal
            } else if pool_fragmentation_bps <= 1500 {
                FragmentationHealthGrade::Healthy
            } else if pool_fragmentation_bps <= 3500 {
                FragmentationHealthGrade::Fragmented
            } else {
                FragmentationHealthGrade::Degraded
            };

        let mut total_rt_violations = 0u64;
        for &count in self.rt_violation_counts.values() {
            total_rt_violations = total_rt_violations.saturating_add(count);
        }

        let digest = compute_report_digest(
            &self.contract.contract_id,
            self.epoch_tracker.current_epoch,
            self.epoch_tracker.safe_reclaim_epoch(),
            self.active_topology_id,
            committed_memory_bytes,
            active_payload_bytes,
            deferred_backlog_bytes,
            total_rt_violations,
            &bucket_snapshots,
        );

        PoolAuditReport {
            contract_id: self.contract.contract_id.clone(),
            current_epoch: self.epoch_tracker.current_epoch,
            safe_reclaim_epoch: self.epoch_tracker.safe_reclaim_epoch(),
            active_topology_id: self.active_topology_id,
            active_bank: self.active_bank,
            topology_switch_state: self.topology_switch_state,
            total_memory_budget_bytes: self.contract.total_memory_budget_bytes,
            committed_memory_bytes,
            active_payload_bytes,
            deferred_backlog_bytes,
            alignment_padding_total_bytes,
            peak_committed_memory_bytes: self.peak_committed_memory_bytes,
            peak_active_payload_bytes: self.peak_active_payload_bytes,
            alignment_overhead_bps,
            pool_fragmentation_bps,
            fragmentation_grade,
            pool_watermark_severity: self.pool_watermark_severity,
            rt_violation_counts: self.rt_violation_counts.clone(),
            total_rt_violations,
            tracked_node_usage: self.node_usage.clone(),
            recorded_event_count: self.audit_events.len(),
            alerts,
            buckets: bucket_snapshots,
            deterministic_digest: digest,
        }
    }

    pub fn slot_record(
        &self,
        key: BufferBucketKey,
        slot_index: u32,
    ) -> Result<&BufferSlotRecord, BufferPoolLifecycleError> {
        let Some(bucket) = self.buckets.get(&key) else {
            return Err(BufferPoolLifecycleError::BucketNotFound { key });
        };
        let idx = slot_index as usize;
        match bucket.slots.get(idx) {
            Some(rec) => Ok(rec),
            None => Err(BufferPoolLifecycleError::SlotOutOfRange {
                slot_index,
                slot_count: bucket.slots.len() as u32,
            }),
        }
    }
}

fn recommendation_for_severity(severity: WatermarkSeverity) -> &'static str {
    match severity {
        WatermarkSeverity::Normal => "缓冲池水位健康，保持当前预分配策略",
        WatermarkSeverity::Advisory => "水位进入提示区间，建议在离线周期提前执行延迟槽位回收",
        WatermarkSeverity::Warning => "水位进入预警区间，建议离线扩容目标桶并加快纪元推进",
        WatermarkSeverity::Critical => "水位进入严重临界区，请立即在离线线程补充槽位并检查拓扑积压",
        WatermarkSeverity::Exhausted => {
            "缓冲桶空闲槽位已耗尽，实时路径已触发保护拒绝，必须离线扩容或回收"
        }
    }
}

fn fnv1a_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv1a_mix_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[allow(clippy::too_many_arguments)]
fn compute_report_digest(
    contract_id: &str,
    current_epoch: u64,
    safe_reclaim_epoch: u64,
    active_topology_id: u64,
    committed_memory_bytes: u64,
    active_payload_bytes: u64,
    deferred_backlog_bytes: u64,
    total_rt_violations: u64,
    buckets: &BTreeMap<BufferBucketKey, BucketOccupancySnapshot>,
) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    hash = fnv1a_mix_bytes(hash, contract_id.as_bytes());
    hash = fnv1a_mix_u64(hash, current_epoch);
    hash = fnv1a_mix_u64(hash, safe_reclaim_epoch);
    hash = fnv1a_mix_u64(hash, active_topology_id);
    hash = fnv1a_mix_u64(hash, committed_memory_bytes);
    hash = fnv1a_mix_u64(hash, active_payload_bytes);
    hash = fnv1a_mix_u64(hash, deferred_backlog_bytes);
    hash = fnv1a_mix_u64(hash, total_rt_violations);
    for (key, snap) in buckets {
        hash = fnv1a_mix_u64(hash, u64::from(key.channel_count));
        hash = fnv1a_mix_u64(hash, u64::from(key.block_frames));
        hash = fnv1a_mix_u64(hash, u64::from(key.alignment.bytes()));
        hash = fnv1a_mix_u64(hash, u64::from(key.precision.sample_bytes()));
        hash = fnv1a_mix_u64(hash, u64::from(snap.committed_slots));
        hash = fnv1a_mix_u64(hash, u64::from(snap.leased_slots));
        hash = fnv1a_mix_u64(hash, u64::from(snap.deferred_slots));
        hash = fnv1a_mix_u64(hash, u64::from(snap.retired_slots));
        hash = fnv1a_mix_u64(hash, snap.max_generation);
    }
    hash
}

#[cfg(test)]
mod tests;
