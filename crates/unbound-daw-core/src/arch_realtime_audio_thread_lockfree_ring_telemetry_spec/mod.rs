use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MIN_RING_CAPACITY: usize = 16;
const MAX_RING_CAPACITY: usize = 1_048_576;
const MAX_SLOT_BYTES: usize = 65_536;
const MAX_CHANNELS_PER_HUB: usize = 256;
const MAX_BASIS_POINTS: u16 = 10_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_FRAMES_PER_BUFFER: u32 = 16;
const MAX_FRAMES_PER_BUFFER: u32 = 16_384;
const NANOS_PER_SECOND: u64 = 1_000_000_000;
const FNV_OFFSET_BASIS: u64 = 14_695_981_039_346_656_037;
const FNV_PRIME: u64 = 1_099_511_628_211;
const HISTOGRAM_BUCKET_COUNT: usize = 12;
const HISTOGRAM_BOUNDS_NS: [u64; HISTOGRAM_BUCKET_COUNT - 1] = [
    10_000, 25_000, 50_000, 100_000, 250_000, 500_000, 1_000_000, 2_000_000, 5_000_000, 10_000_000,
    20_000_000,
];
const MAX_RETAINED_XRUNS: usize = 4_096;
const MAX_RETAINED_DECISIONS: usize = 2_048;

pub type TelemetryResult<T> = Result<T, TelemetrySpecError>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TelemetrySpecError {
    InvalidChannelId(u64),
    EmptyChannelName,
    ChannelNameTooLong(usize, usize),
    ChannelAlreadyExists(u64),
    ChannelNotFound(u64),
    ChannelLimitReached(usize),
    ChannelIsolated(u64),
    InvalidCapacityNotPowerOfTwo(usize),
    CapacityOutOfRange(usize, usize, usize),
    InvalidSlotBytes(usize),
    InvalidCacheLineBytes(usize),
    InvalidWatermarks(u16, u16, u16, u16),
    InvalidSampleRate(u32),
    InvalidFramesPerBuffer(u32),
    InvalidBudgetRatio(u16, u16),
    InvalidJitterLimit(u64, u64),
    InvalidPolicyWindow(&'static str, u32),
    InvalidHysteresis(u16, u16),
    SequenceRegression(u64, u64, u64),
    EpochRegression(u64, u64, u64),
    ChecksumMismatch(u64, u64, u64),
    PayloadRejectedByPolicy(u64, String),
    InvalidPayloadValue(String),
    AttributionWindowInvalid(u64),
    BusSpecInvalid(String),
    DrainLimitInvalid(usize),
}

impl fmt::Display for TelemetrySpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannelId(id) => write!(f, "非法通道标识：{id}，必须大于 0"),
            Self::EmptyChannelName => write!(f, "通道名称不能为空"),
            Self::ChannelNameTooLong(len, max) => write!(f, "通道名称长度 {len} 超出上限 {max}"),
            Self::ChannelAlreadyExists(id) => write!(f, "通道 {id} 已存在，禁止重复注册"),
            Self::ChannelNotFound(id) => write!(f, "未找到指定通道：{id}"),
            Self::ChannelLimitReached(max) => write!(f, "遥测通道数量已达上限：{max}"),
            Self::ChannelIsolated(id) => write!(f, "通道 {id} 处于隔离状态，拒绝写入"),
            Self::InvalidCapacityNotPowerOfTwo(cap) => {
                write!(f, "环形缓冲容量 {cap} 必须为 2 的幂")
            }
            Self::CapacityOutOfRange(cap, min, max) => {
                write!(f, "环形缓冲容量 {cap} 超出范围 [{min}, {max}]")
            }
            Self::InvalidSlotBytes(sz) => {
                write!(
                    f,
                    "槽位字节大小 {sz} 无效，须 8 字节对齐且不超过 {MAX_SLOT_BYTES}"
                )
            }
            Self::InvalidCacheLineBytes(sz) => write!(f, "缓存行大小 {sz} 无效，仅支持 64 或 128"),
            Self::InvalidWatermarks(l, e, h, c) => {
                write!(f, "水位线必须严格递增且不超过 10000：{l}/{e}/{h}/{c}")
            }
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "采样率 {sr} Hz 超出范围 [{MIN_SAMPLE_RATE_HZ}, {MAX_SAMPLE_RATE_HZ}]"
                )
            }
            Self::InvalidFramesPerBuffer(fr) => {
                write!(
                    f,
                    "每缓冲帧数 {fr} 超出范围 [{MIN_FRAMES_PER_BUFFER}, {MAX_FRAMES_PER_BUFFER}]"
                )
            }
            Self::InvalidBudgetRatio(s, h) => write!(f, "回调预算比例无效：软={s} 硬={h}"),
            Self::InvalidJitterLimit(j, p) => {
                write!(f, "抖动上限 {j} ns 须大于 0 且小于周期 {p} ns")
            }
            Self::InvalidPolicyWindow(field, val) => {
                write!(f, "背压策略字段 {field} 值 {val} 无效")
            }
            Self::InvalidHysteresis(en, ex) => write!(f, "背压迟滞参数无效：进入={en} 退出={ex}"),
            Self::SequenceRegression(id, prev, inc) => {
                write!(f, "通道 {id} 序列号回退：{prev} -> {inc}")
            }
            Self::EpochRegression(id, cur, inc) => {
                write!(f, "通道 {id} 世代号回退：{cur} -> {inc}")
            }
            Self::ChecksumMismatch(id, exp, act) => {
                write!(
                    f,
                    "通道 {id} 校验和不匹配：期望={exp:#018x} 实际={act:#018x}"
                )
            }
            Self::PayloadRejectedByPolicy(id, reason) => {
                write!(f, "通道 {id} 事件被策略拒绝：{reason}")
            }
            Self::InvalidPayloadValue(detail) => write!(f, "遥测载荷非法：{detail}"),
            Self::AttributionWindowInvalid(w) => write!(f, "归因窗口 {w} ns 无效，必须大于 0"),
            Self::BusSpecInvalid(detail) => write!(f, "遥测总线规范无效：{detail}"),
            Self::DrainLimitInvalid(max) => write!(f, "单次拉取上限 {max} 无效，必须大于 0"),
        }
    }
}

impl core::error::Error for TelemetrySpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RingChannelId(u64);

impl RingChannelId {
    pub fn new(raw: u64) -> TelemetryResult<Self> {
        if raw == 0 {
            return Err(TelemetrySpecError::InvalidChannelId(raw));
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u64 {
        self.0
    }
}

impl fmt::Display for RingChannelId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "通道#{}", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProducerDomain {
    AudioCallback,
    MidiInput,
    AutomationLane,
    DiskStreamReader,
    PluginWorker,
    ControlPlane,
}

impl ProducerDomain {
    pub fn label(self) -> &'static str {
        match self {
            Self::AudioCallback => "音频实时回调",
            Self::MidiInput => "MIDI 输入线程",
            Self::AutomationLane => "自动化曲线线程",
            Self::DiskStreamReader => "磁盘流读取线程",
            Self::PluginWorker => "插件工作线程",
            Self::ControlPlane => "控制面线程",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConsumerDomain {
    TelemetryAggregator,
    MeterUiBridge,
    XRunDiagnostics,
    DiskStreamWriter,
    SessionRecorder,
    CrashDumpSink,
}

impl ConsumerDomain {
    pub fn label(self) -> &'static str {
        match self {
            Self::TelemetryAggregator => "遥测聚合器",
            Self::MeterUiBridge => "电平表 UI 桥接",
            Self::XRunDiagnostics => "XRun 诊断引擎",
            Self::DiskStreamWriter => "磁盘流写入器",
            Self::SessionRecorder => "会话录制器",
            Self::CrashDumpSink => "崩溃转储接收端",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChannelDirection {
    SpscAudioToUi,
    SpscUiToAudio,
    SpscAudioToDisk,
    SpscDiskToAudio,
    SpscWorkerToAudio,
    SpscAudioToDiag,
}

impl ChannelDirection {
    pub fn is_audio_producer(self) -> bool {
        matches!(
            self,
            Self::SpscAudioToUi | Self::SpscAudioToDisk | Self::SpscAudioToDiag
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::SpscAudioToUi => "音频到界面",
            Self::SpscUiToAudio => "界面到音频",
            Self::SpscAudioToDisk => "音频到磁盘",
            Self::SpscDiskToAudio => "磁盘到音频",
            Self::SpscWorkerToAudio => "工作线程到音频",
            Self::SpscAudioToDiag => "音频到诊断",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DropReason {
    RingFullOverwriteOldest,
    RingFullDropNewest,
    RingEmptyUnderrun,
    SequenceGapDetected,
    BudgetExceededSkip,
    EpochResetDiscard,
    PolicyLowPriorityDrop,
    PolicyCoalesced,
    ChannelIsolatedDiscard,
    ChecksumInvalidDiscard,
}

impl DropReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::RingFullOverwriteOldest => "缓冲已满覆盖最旧帧",
            Self::RingFullDropNewest => "缓冲已满丢弃最新帧",
            Self::RingEmptyUnderrun => "缓冲为空发生欠载",
            Self::SequenceGapDetected => "检测到序列号断层",
            Self::BudgetExceededSkip => "超出实时预算主动跳过",
            Self::EpochResetDiscard => "世代切换丢弃旧帧",
            Self::PolicyLowPriorityDrop => "背压策略丢弃低优先级帧",
            Self::PolicyCoalesced => "背压策略合并同类更新",
            Self::ChannelIsolatedDiscard => "通道已隔离丢弃",
            Self::ChecksumInvalidDiscard => "校验和非法丢弃",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XRunKind {
    BufferUnderrun,
    BufferOverrun,
    DeadlineMiss,
    DriverCallbackLate,
    LockContentionDetected,
    PageFaultSuspected,
    IrqJitterSpike,
    DenormalSlowdown,
    PluginProcessingSpike,
    DiskIoStarvation,
    SampleRateDrift,
    ThermalThrottleSuspected,
}

impl XRunKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::BufferUnderrun => "缓冲区欠载",
            Self::BufferOverrun => "缓冲区过载",
            Self::DeadlineMiss => "回调超时未达截止时间",
            Self::DriverCallbackLate => "驱动回调到达过晚",
            Self::LockContentionDetected => "检测到锁竞争",
            Self::PageFaultSuspected => "疑似缺页中断",
            Self::IrqJitterSpike => "中断抖动尖峰",
            Self::DenormalSlowdown => "非规格化浮点降速",
            Self::PluginProcessingSpike => "插件处理耗时尖峰",
            Self::DiskIoStarvation => "磁盘读写饥饿",
            Self::SampleRateDrift => "采样率漂移",
            Self::ThermalThrottleSuspected => "疑似温度降频",
        }
    }

    pub fn base_severity(self) -> XRunSeverity {
        match self {
            Self::LockContentionDetected | Self::BufferOverrun | Self::BufferUnderrun => {
                XRunSeverity::Critical
            }
            Self::DeadlineMiss
            | Self::DriverCallbackLate
            | Self::PluginProcessingSpike
            | Self::PageFaultSuspected
            | Self::DiskIoStarvation
            | Self::ThermalThrottleSuspected => XRunSeverity::Degraded,
            Self::IrqJitterSpike | Self::DenormalSlowdown => XRunSeverity::Warning,
            Self::SampleRateDrift => XRunSeverity::Info,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum XRunSeverity {
    Info,
    Warning,
    Degraded,
    Critical,
    Fatal,
}

impl XRunSeverity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "告警",
            Self::Degraded => "降级",
            Self::Critical => "严重",
            Self::Fatal => "致命",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BackpressureMode {
    Normal,
    SoftThrottle,
    CoalesceUpdates,
    DropLowPriority,
    PreserveCriticalOnly,
    EmergencyFreeze,
}

impl BackpressureMode {
    pub fn rank(self) -> u8 {
        match self {
            Self::Normal => 0,
            Self::SoftThrottle => 1,
            Self::CoalesceUpdates => 2,
            Self::DropLowPriority => 3,
            Self::PreserveCriticalOnly => 4,
            Self::EmergencyFreeze => 5,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "正常通行",
            Self::SoftThrottle => "轻度节流",
            Self::CoalesceUpdates => "合并更新",
            Self::DropLowPriority => "丢弃低优先级",
            Self::PreserveCriticalOnly => "仅保留关键路径",
            Self::EmergencyFreeze => "紧急冻结非关键遥测",
        }
    }

    pub fn minimum_priority(self) -> TelemetryPriority {
        match self {
            Self::Normal => TelemetryPriority::DiagnosticVerbose,
            Self::SoftThrottle => TelemetryPriority::WaveformSlice,
            Self::CoalesceUpdates => TelemetryPriority::MeteringPeak,
            Self::DropLowPriority => TelemetryPriority::StateTransition,
            Self::PreserveCriticalOnly => TelemetryPriority::XRunEvent,
            Self::EmergencyFreeze => TelemetryPriority::CriticalAudioPath,
        }
    }

    pub fn ui_decimation_factor(self) -> u32 {
        match self {
            Self::Normal => 1,
            Self::SoftThrottle => 2,
            Self::CoalesceUpdates => 4,
            Self::DropLowPriority => 8,
            Self::PreserveCriticalOnly => 16,
            Self::EmergencyFreeze => 64,
        }
    }

    pub fn should_coalesce_metering(self) -> bool {
        self.rank() >= Self::CoalesceUpdates.rank()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OverflowPolicy {
    DropNewest,
    OverwriteOldest,
    RejectWithCode,
    CoalesceLatest,
    EscalateEmergency,
}

impl OverflowPolicy {
    pub fn label(self) -> &'static str {
        match self {
            Self::DropNewest => "丢弃最新帧",
            Self::OverwriteOldest => "覆盖最旧帧",
            Self::RejectWithCode => "拒绝并返回错误码",
            Self::CoalesceLatest => "合并保留最新值",
            Self::EscalateEmergency => "升级至紧急冻结",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AttributionConfidence {
    Low,
    Medium,
    High,
    Verified,
}

impl AttributionConfidence {
    pub fn from_score(score: u32) -> Self {
        if score >= 180 {
            Self::Verified
        } else if score >= 120 {
            Self::High
        } else if score >= 70 {
            Self::Medium
        } else {
            Self::Low
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "低置信度",
            Self::Medium => "中等置信度",
            Self::High => "高置信度",
            Self::Verified => "已验证",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MemoryOrderingContract {
    AcquireReleaseSpsc,
    SeqCstFenceGuard,
    RelaxedTelemetryOnly,
    AcqRelSlotCommit,
}

impl MemoryOrderingContract {
    pub fn is_valid_for_audio_path(self) -> bool {
        !matches!(self, Self::RelaxedTelemetryOnly)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::AcquireReleaseSpsc => "Acquire-Release 单生产单消费契约",
            Self::SeqCstFenceGuard => "SeqCst 栅栏保护契约",
            Self::RelaxedTelemetryOnly => "仅松散遥测计数契约",
            Self::AcqRelSlotCommit => "AcqRel 槽位提交契约",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RealtimeSafetyClass {
    HardWaitFree,
    LockFreeBounded,
    NonBlockingBestEffort,
    BackgroundOnly,
}

impl RealtimeSafetyClass {
    pub fn allowed_in_audio_callback(self) -> bool {
        matches!(self, Self::HardWaitFree | Self::LockFreeBounded)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::HardWaitFree => "硬实时无等待",
            Self::LockFreeBounded => "有界无锁",
            Self::NonBlockingBestEffort => "非阻塞尽力而为",
            Self::BackgroundOnly => "仅后台线程",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TelemetryPriority {
    DiagnosticVerbose,
    WaveformSlice,
    MeteringPeak,
    StateTransition,
    XRunEvent,
    CriticalAudioPath,
}

impl TelemetryPriority {
    pub fn rank(self) -> u8 {
        match self {
            Self::DiagnosticVerbose => 0,
            Self::WaveformSlice => 1,
            Self::MeteringPeak => 2,
            Self::StateTransition => 3,
            Self::XRunEvent => 4,
            Self::CriticalAudioPath => 5,
        }
    }

    pub fn is_coalesceable(self) -> bool {
        matches!(self, Self::MeteringPeak | Self::WaveformSlice)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::DiagnosticVerbose => "详细诊断",
            Self::WaveformSlice => "波形切片",
            Self::MeteringPeak => "峰值电平",
            Self::StateTransition => "状态转换",
            Self::XRunEvent => "XRun 丢帧事件",
            Self::CriticalAudioPath => "关键音频路径",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WatermarkLevel {
    Low,
    Nominal,
    Elevated,
    High,
    Critical,
}

impl WatermarkLevel {
    pub fn label(self) -> &'static str {
        match self {
            Self::Low => "低水位",
            Self::Nominal => "正常水位",
            Self::Elevated => "升高水位",
            Self::High => "高水位",
            Self::Critical => "危急水位",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HealthState {
    Healthy,
    Guarded,
    Stressed,
    Recovering,
    Faulted,
}

impl HealthState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Healthy => "健康",
            Self::Guarded => "警戒",
            Self::Stressed => "承压",
            Self::Recovering => "恢复中",
            Self::Faulted => "故障",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecoveryAction {
    None,
    ClearCoalesced,
    FlushNonCritical,
    RaiseBufferHint,
    ResetEpoch,
    ThrottleUiMeters,
    BypassNonEssentialMetering,
    IsolateChannel,
    RebuildRingSpec,
    AuditPluginLatency,
    PrefaultAudioBuffers,
}

impl RecoveryAction {
    pub fn label(self) -> &'static str {
        match self {
            Self::None => "无需动作",
            Self::ClearCoalesced => "清理已合并的旧计量",
            Self::FlushNonCritical => "排空非关键事件",
            Self::RaiseBufferHint => "建议增大音频缓冲区",
            Self::ResetEpoch => "重置通道世代号",
            Self::ThrottleUiMeters => "降低界面电平表刷新率",
            Self::BypassNonEssentialMetering => "旁路非必要计量统计",
            Self::IsolateChannel => "隔离异常通道",
            Self::RebuildRingSpec => "重建环形缓冲规格",
            Self::AuditPluginLatency => "审查高耗时插件",
            Self::PrefaultAudioBuffers => "预热并锁定音频缓冲页",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferGeometry {
    pub capacity_slots: usize,
    pub slot_bytes: usize,
    pub cache_line_bytes: usize,
    pub pad_head_tail: bool,
}

impl BufferGeometry {
    pub fn new(
        capacity_slots: usize,
        slot_bytes: usize,
        cache_line_bytes: usize,
        pad_head_tail: bool,
    ) -> TelemetryResult<Self> {
        let spec = Self {
            capacity_slots,
            slot_bytes,
            cache_line_bytes,
            pad_head_tail,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn validate(&self) -> TelemetryResult<()> {
        if self.capacity_slots < MIN_RING_CAPACITY || self.capacity_slots > MAX_RING_CAPACITY {
            return Err(TelemetrySpecError::CapacityOutOfRange(
                self.capacity_slots,
                MIN_RING_CAPACITY,
                MAX_RING_CAPACITY,
            ));
        }
        if !self.capacity_slots.is_power_of_two() {
            return Err(TelemetrySpecError::InvalidCapacityNotPowerOfTwo(
                self.capacity_slots,
            ));
        }
        if self.slot_bytes == 0
            || !self.slot_bytes.is_multiple_of(8)
            || self.slot_bytes > MAX_SLOT_BYTES
        {
            return Err(TelemetrySpecError::InvalidSlotBytes(self.slot_bytes));
        }
        if self.cache_line_bytes != 64 && self.cache_line_bytes != 128 {
            return Err(TelemetrySpecError::InvalidCacheLineBytes(
                self.cache_line_bytes,
            ));
        }
        Ok(())
    }

    pub fn index_mask(&self) -> usize {
        self.capacity_slots.saturating_sub(1)
    }

    pub fn data_bytes(&self) -> usize {
        self.capacity_slots.saturating_mul(self.slot_bytes)
    }

    pub fn control_header_bytes(&self) -> usize {
        self.cache_line_bytes
            .saturating_mul(if self.pad_head_tail { 3 } else { 1 })
    }

    pub fn total_footprint_bytes(&self) -> usize {
        self.data_bytes()
            .saturating_add(self.control_header_bytes())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WatermarkThresholds {
    pub low_bps: u16,
    pub elevated_bps: u16,
    pub high_bps: u16,
    pub critical_bps: u16,
}

impl WatermarkThresholds {
    pub fn default_balanced() -> Self {
        Self {
            low_bps: 1_500,
            elevated_bps: 5_000,
            high_bps: 7_500,
            critical_bps: 9_000,
        }
    }

    pub fn new(low: u16, elevated: u16, high: u16, critical: u16) -> TelemetryResult<Self> {
        let thresholds = Self {
            low_bps: low,
            elevated_bps: elevated,
            high_bps: high,
            critical_bps: critical,
        };
        thresholds.validate()?;
        Ok(thresholds)
    }

    pub fn validate(&self) -> TelemetryResult<()> {
        if self.low_bps >= self.elevated_bps
            || self.elevated_bps >= self.high_bps
            || self.high_bps >= self.critical_bps
            || self.critical_bps > MAX_BASIS_POINTS
        {
            return Err(TelemetrySpecError::InvalidWatermarks(
                self.low_bps,
                self.elevated_bps,
                self.high_bps,
                self.critical_bps,
            ));
        }
        Ok(())
    }

    pub fn classify(&self, fill_bps: u16) -> WatermarkLevel {
        if fill_bps >= self.critical_bps {
            WatermarkLevel::Critical
        } else if fill_bps >= self.high_bps {
            WatermarkLevel::High
        } else if fill_bps >= self.elevated_bps {
            WatermarkLevel::Elevated
        } else if fill_bps <= self.low_bps {
            WatermarkLevel::Low
        } else {
            WatermarkLevel::Nominal
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TimingBudgetSpec {
    pub sample_rate_hz: u32,
    pub frames_per_buffer: u32,
    pub soft_budget_bps: u16,
    pub hard_budget_bps: u16,
    pub max_jitter_ns: u64,
}

impl TimingBudgetSpec {
    pub fn new(
        sample_rate_hz: u32,
        frames_per_buffer: u32,
        soft_budget_bps: u16,
        hard_budget_bps: u16,
        max_jitter_ns: u64,
    ) -> TelemetryResult<Self> {
        let spec = Self {
            sample_rate_hz,
            frames_per_buffer,
            soft_budget_bps,
            hard_budget_bps,
            max_jitter_ns,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn default_studio_48k_256() -> Self {
        Self {
            sample_rate_hz: 48_000,
            frames_per_buffer: 256,
            soft_budget_bps: 6_500,
            hard_budget_bps: 8_500,
            max_jitter_ns: 400_000,
        }
    }

    pub fn callback_period_ns(&self) -> u64 {
        if self.sample_rate_hz == 0 {
            return 0;
        }
        (u64::from(self.frames_per_buffer).saturating_mul(NANOS_PER_SECOND))
            / u64::from(self.sample_rate_hz)
    }

    pub fn soft_budget_ns(&self) -> u64 {
        self.callback_period_ns()
            .saturating_mul(u64::from(self.soft_budget_bps))
            / u64::from(MAX_BASIS_POINTS)
    }

    pub fn hard_budget_ns(&self) -> u64 {
        self.callback_period_ns()
            .saturating_mul(u64::from(self.hard_budget_bps))
            / u64::from(MAX_BASIS_POINTS)
    }

    pub fn validate(&self) -> TelemetryResult<()> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(TelemetrySpecError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.frames_per_buffer < MIN_FRAMES_PER_BUFFER
            || self.frames_per_buffer > MAX_FRAMES_PER_BUFFER
        {
            return Err(TelemetrySpecError::InvalidFramesPerBuffer(
                self.frames_per_buffer,
            ));
        }
        if self.soft_budget_bps == 0
            || self.soft_budget_bps >= self.hard_budget_bps
            || self.hard_budget_bps > MAX_BASIS_POINTS
        {
            return Err(TelemetrySpecError::InvalidBudgetRatio(
                self.soft_budget_bps,
                self.hard_budget_bps,
            ));
        }
        let period_ns = self.callback_period_ns();
        if self.max_jitter_ns == 0 || self.max_jitter_ns >= period_ns {
            return Err(TelemetrySpecError::InvalidJitterLimit(
                self.max_jitter_ns,
                period_ns,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackpressurePolicy {
    pub soft_enter_bps: u16,
    pub soft_exit_bps: u16,
    pub coalesce_enter_bps: u16,
    pub coalesce_exit_bps: u16,
    pub drop_enter_bps: u16,
    pub drop_exit_bps: u16,
    pub critical_enter_bps: u16,
    pub critical_exit_bps: u16,
    pub emergency_consecutive_overruns: u32,
    pub min_hold_cycles: u32,
    pub recovery_cooldown_cycles: u32,
}

impl BackpressurePolicy {
    pub fn default_safe() -> Self {
        Self {
            soft_enter_bps: 4_500,
            soft_exit_bps: 3_000,
            coalesce_enter_bps: 6_000,
            coalesce_exit_bps: 4_200,
            drop_enter_bps: 7_500,
            drop_exit_bps: 5_500,
            critical_enter_bps: 9_000,
            critical_exit_bps: 7_000,
            emergency_consecutive_overruns: 4,
            min_hold_cycles: 3,
            recovery_cooldown_cycles: 2,
        }
    }

    pub fn validate(&self) -> TelemetryResult<()> {
        for (enter_bps, exit_bps) in [
            (self.soft_enter_bps, self.soft_exit_bps),
            (self.coalesce_enter_bps, self.coalesce_exit_bps),
            (self.drop_enter_bps, self.drop_exit_bps),
            (self.critical_enter_bps, self.critical_exit_bps),
        ] {
            if enter_bps <= exit_bps || enter_bps > MAX_BASIS_POINTS {
                return Err(TelemetrySpecError::InvalidHysteresis(enter_bps, exit_bps));
            }
        }
        if self.soft_enter_bps >= self.coalesce_enter_bps
            || self.coalesce_enter_bps >= self.drop_enter_bps
            || self.drop_enter_bps >= self.critical_enter_bps
        {
            return Err(TelemetrySpecError::InvalidHysteresis(
                self.soft_enter_bps,
                self.critical_enter_bps,
            ));
        }
        if self.emergency_consecutive_overruns == 0 {
            return Err(TelemetrySpecError::InvalidPolicyWindow(
                "emergency_consecutive_overruns",
                0,
            ));
        }
        if self.min_hold_cycles == 0 {
            return Err(TelemetrySpecError::InvalidPolicyWindow(
                "min_hold_cycles",
                0,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingChannelSpec {
    pub id: RingChannelId,
    pub name: String,
    pub producer: ProducerDomain,
    pub consumer: ConsumerDomain,
    pub direction: ChannelDirection,
    pub geometry: BufferGeometry,
    pub watermarks: WatermarkThresholds,
    pub ordering: MemoryOrderingContract,
    pub safety_class: RealtimeSafetyClass,
    pub overflow_policy: OverflowPolicy,
    pub base_priority: TelemetryPriority,
    pub enforce_checksum: bool,
    pub require_monotonic_seq: bool,
}

impl RingChannelSpec {
    pub fn validate(&self) -> TelemetryResult<()> {
        if self.name.trim().is_empty() {
            return Err(TelemetrySpecError::EmptyChannelName);
        }
        if self.name.len() > 96 {
            return Err(TelemetrySpecError::ChannelNameTooLong(self.name.len(), 96));
        }
        self.geometry.validate()?;
        self.watermarks.validate()?;
        if self.direction.is_audio_producer() && !self.safety_class.allowed_in_audio_callback() {
            return Err(TelemetrySpecError::BusSpecInvalid(format!(
                "通道 {} 音频实时路径必须使用硬实时无等待或有界无锁安全等级",
                self.id
            )));
        }
        if self.direction.is_audio_producer() && !self.ordering.is_valid_for_audio_path() {
            return Err(TelemetrySpecError::BusSpecInvalid(format!(
                "通道 {} 音频实时路径禁止使用仅松散遥测内存序",
                self.id
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetryBusSpec {
    pub max_channels: usize,
    pub attribution_window_ns: u64,
    pub max_events_per_cycle: usize,
    pub timing_budget: TimingBudgetSpec,
    pub backpressure_policy: BackpressurePolicy,
}

impl TelemetryBusSpec {
    pub fn default_studio() -> Self {
        Self {
            max_channels: 64,
            attribution_window_ns: 250_000_000,
            max_events_per_cycle: 128,
            timing_budget: TimingBudgetSpec::default_studio_48k_256(),
            backpressure_policy: BackpressurePolicy::default_safe(),
        }
    }

    pub fn validate(&self) -> TelemetryResult<()> {
        if self.max_channels == 0 || self.max_channels > MAX_CHANNELS_PER_HUB {
            return Err(TelemetrySpecError::BusSpecInvalid(format!(
                "最大通道数 {} 须在 [1, {MAX_CHANNELS_PER_HUB}] 内",
                self.max_channels
            )));
        }
        if self.attribution_window_ns == 0 {
            return Err(TelemetrySpecError::AttributionWindowInvalid(0));
        }
        if self.max_events_per_cycle == 0 {
            return Err(TelemetrySpecError::BusSpecInvalid(String::from(
                "单周期最大诊断事件数必须大于 0",
            )));
        }
        self.timing_budget.validate()?;
        self.backpressure_policy.validate()?;
        Ok(())
    }
}

fn fnv_update_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn fill_ratio_bps(used: usize, capacity: usize) -> u16 {
    if capacity == 0 {
        return 0;
    }
    ((used.saturating_mul(usize::from(MAX_BASIS_POINTS))) / capacity)
        .min(usize::from(MAX_BASIS_POINTS)) as u16
}

fn push_evidence(
    list: &mut Vec<XRunEvidence>,
    kind: XRunKind,
    score: u32,
    observed: u64,
    threshold: u64,
    summary: String,
) {
    list.push(XRunEvidence {
        kind,
        score,
        observed,
        threshold,
        summary,
    });
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TelemetryPayload {
    PeakMeter {
        channel_index: u16,
        peak_millidb: i32,
        clipped: bool,
    },
    RmsMeter {
        channel_index: u16,
        rms_millidb: i32,
        window_frames: u32,
    },
    XRunMarker {
        kind: XRunKind,
        dropped_frames: u32,
        overrun_ns: u64,
    },
    CallbackTiming {
        duration_ns: u64,
        budget_ns: u64,
        jitter_ns: u64,
    },
    DropSummary {
        reason: DropReason,
        count: u64,
    },
    WatermarkAlert {
        level: WatermarkLevel,
        fill_bps: u16,
    },
    Heartbeat {
        alive_cycles: u64,
    },
    EpochBarrier {
        new_epoch: u64,
    },
}

impl TelemetryPayload {
    pub fn kind_code(&self) -> u64 {
        match self {
            Self::PeakMeter { .. } => 1,
            Self::RmsMeter { .. } => 2,
            Self::XRunMarker { .. } => 3,
            Self::CallbackTiming { .. } => 4,
            Self::DropSummary { .. } => 5,
            Self::WatermarkAlert { .. } => 6,
            Self::Heartbeat { .. } => 7,
            Self::EpochBarrier { .. } => 8,
        }
    }

    pub fn validate(&self) -> TelemetryResult<()> {
        match self {
            Self::PeakMeter { peak_millidb, .. } if !(-144_000..=36_000).contains(peak_millidb) => {
                Err(TelemetrySpecError::InvalidPayloadValue(format!(
                    "峰值电平 {peak_millidb} millidb 越界"
                )))
            }
            Self::RmsMeter {
                rms_millidb,
                window_frames,
                ..
            } if !(-144_000..=36_000).contains(rms_millidb) || *window_frames == 0 => {
                Err(TelemetrySpecError::InvalidPayloadValue(format!(
                    "均方根电平 {rms_millidb} 或窗口帧数 {window_frames} 非法"
                )))
            }
            Self::CallbackTiming { budget_ns: 0, .. } => Err(
                TelemetrySpecError::InvalidPayloadValue(String::from("回调预算纳秒数必须大于 0")),
            ),
            Self::DropSummary { count: 0, .. } => Err(TelemetrySpecError::InvalidPayloadValue(
                String::from("丢帧汇总计数必须大于 0"),
            )),
            Self::WatermarkAlert { fill_bps, .. } if *fill_bps > MAX_BASIS_POINTS => {
                Err(TelemetrySpecError::InvalidPayloadValue(format!(
                    "水位基点 {fill_bps} 超出上限 {MAX_BASIS_POINTS}"
                )))
            }
            _ => Ok(()),
        }
    }

    fn hash_into(&self, mut hash: u64) -> u64 {
        hash = fnv_update_u64(hash, self.kind_code());
        match self {
            Self::PeakMeter {
                channel_index,
                peak_millidb,
                clipped,
            } => {
                hash = fnv_update_u64(hash, u64::from(*channel_index));
                hash = fnv_update_u64(hash, (*peak_millidb as i64) as u64);
                fnv_update_u64(hash, u64::from(*clipped))
            }
            Self::RmsMeter {
                channel_index,
                rms_millidb,
                window_frames,
            } => {
                hash = fnv_update_u64(hash, u64::from(*channel_index));
                hash = fnv_update_u64(hash, (*rms_millidb as i64) as u64);
                fnv_update_u64(hash, u64::from(*window_frames))
            }
            Self::XRunMarker {
                kind,
                dropped_frames,
                overrun_ns,
            } => {
                hash = fnv_update_bytes(hash, kind.label().as_bytes());
                hash = fnv_update_u64(hash, u64::from(*dropped_frames));
                fnv_update_u64(hash, *overrun_ns)
            }
            Self::CallbackTiming {
                duration_ns,
                budget_ns,
                jitter_ns,
            } => {
                hash = fnv_update_u64(hash, *duration_ns);
                hash = fnv_update_u64(hash, *budget_ns);
                fnv_update_u64(hash, *jitter_ns)
            }
            Self::DropSummary { reason, count } => {
                hash = fnv_update_bytes(hash, reason.label().as_bytes());
                fnv_update_u64(hash, *count)
            }
            Self::WatermarkAlert { level, fill_bps } => {
                hash = fnv_update_bytes(hash, level.label().as_bytes());
                fnv_update_u64(hash, u64::from(*fill_bps))
            }
            Self::Heartbeat { alive_cycles } => fnv_update_u64(hash, *alive_cycles),
            Self::EpochBarrier { new_epoch } => fnv_update_u64(hash, *new_epoch),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetryEvent {
    pub event_id: u64,
    pub sequence: u64,
    pub channel_id: RingChannelId,
    pub epoch: u64,
    pub frame_pos: u64,
    pub timestamp_ns: u64,
    pub callback_duration_ns: u64,
    pub priority: TelemetryPriority,
    pub payload: TelemetryPayload,
    pub checksum: u64,
}

impl TelemetryEvent {
    pub fn compute_checksum(&self) -> u64 {
        let mut hash = FNV_OFFSET_BASIS;
        hash = fnv_update_u64(hash, self.event_id);
        hash = fnv_update_u64(hash, self.sequence);
        hash = fnv_update_u64(hash, self.channel_id.get());
        hash = fnv_update_u64(hash, self.epoch);
        hash = fnv_update_u64(hash, self.frame_pos);
        hash = fnv_update_u64(hash, self.timestamp_ns);
        hash = fnv_update_u64(hash, self.callback_duration_ns);
        hash = fnv_update_u64(hash, u64::from(self.priority.rank()));
        self.payload.hash_into(hash)
    }

    pub fn seal(mut self) -> Self {
        self.checksum = self.compute_checksum();
        self
    }

    pub fn verify_checksum(&self) -> bool {
        self.checksum == self.compute_checksum()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingTelemetrySnapshot {
    pub channel_id: RingChannelId,
    pub epoch: u64,
    pub capacity_slots: usize,
    pub used_slots: usize,
    pub fill_bps: u16,
    pub watermark_level: WatermarkLevel,
    pub total_pushed: u64,
    pub total_popped: u64,
    pub total_dropped: u64,
    pub total_overwritten: u64,
    pub total_underruns: u64,
    pub sequence_gaps: u64,
    pub peak_occupancy: usize,
    pub max_callback_ns: u64,
    pub last_sequence: Option<u64>,
    pub drops_by_reason: BTreeMap<DropReason, u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LatencyHistogram {
    buckets: [u64; HISTOGRAM_BUCKET_COUNT],
    sample_count: u64,
    total_ns: u128,
    min_ns: u64,
    max_ns: u64,
}

impl Default for LatencyHistogram {
    fn default() -> Self {
        Self::new()
    }
}

impl LatencyHistogram {
    pub fn new() -> Self {
        Self {
            buckets: [0; HISTOGRAM_BUCKET_COUNT],
            sample_count: 0,
            total_ns: 0,
            min_ns: u64::MAX,
            max_ns: 0,
        }
    }

    pub fn record(&mut self, duration_ns: u64) {
        let mut idx = HISTOGRAM_BUCKET_COUNT - 1;
        for (i, bound) in HISTOGRAM_BOUNDS_NS.iter().enumerate() {
            if duration_ns <= *bound {
                idx = i;
                break;
            }
        }
        self.buckets[idx] = self.buckets[idx].saturating_add(1);
        self.sample_count = self.sample_count.saturating_add(1);
        self.total_ns = self.total_ns.saturating_add(u128::from(duration_ns));
        self.min_ns = self.min_ns.min(duration_ns);
        self.max_ns = self.max_ns.max(duration_ns);
    }

    pub fn sample_count(&self) -> u64 {
        self.sample_count
    }

    pub fn min_ns(&self) -> u64 {
        if self.sample_count == 0 {
            0
        } else {
            self.min_ns
        }
    }

    pub fn max_ns(&self) -> u64 {
        self.max_ns
    }

    pub fn mean_ns(&self) -> u64 {
        if self.sample_count == 0 {
            0
        } else {
            (self.total_ns / u128::from(self.sample_count)) as u64
        }
    }

    pub fn percentile_ns(&self, percentile_bps: u16) -> u64 {
        if self.sample_count == 0 {
            return 0;
        }
        let target = ((u128::from(self.sample_count)
            .saturating_mul(u128::from(percentile_bps.min(MAX_BASIS_POINTS))))
        .div_ceil(u128::from(MAX_BASIS_POINTS)))
        .max(1) as u64;
        let mut cumulative: u64 = 0;
        for (i, count) in self.buckets.iter().enumerate() {
            cumulative = cumulative.saturating_add(*count);
            if cumulative >= target {
                return if i < HISTOGRAM_BOUNDS_NS.len() {
                    HISTOGRAM_BOUNDS_NS[i]
                } else {
                    self.max_ns
                        .max(HISTOGRAM_BOUNDS_NS[HISTOGRAM_BOUNDS_NS.len() - 1])
                };
            }
        }
        self.max_ns
    }

    pub fn reset(&mut self) {
        self.buckets = [0; HISTOGRAM_BUCKET_COUNT];
        self.sample_count = 0;
        self.total_ns = 0;
        self.min_ns = u64::MAX;
        self.max_ns = 0;
    }

    pub fn buckets(&self) -> &[u64; HISTOGRAM_BUCKET_COUNT] {
        &self.buckets
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PushOutcome {
    Accepted { used_slots: usize, fill_bps: u16 },
    OverwroteOldest { dropped_event_id: u64 },
    DroppedNewest { reason: DropReason },
    CoalescedLatest,
}

#[derive(Clone, Debug)]
pub struct LockFreeRingModel {
    spec: RingChannelSpec,
    queue: VecDeque<TelemetryEvent>,
    epoch: u64,
    total_pushed: u64,
    total_popped: u64,
    total_dropped: u64,
    total_overwritten: u64,
    total_underruns: u64,
    sequence_gaps: u64,
    peak_occupancy: usize,
    max_callback_ns: u64,
    last_sequence: Option<u64>,
    drops_by_reason: BTreeMap<DropReason, u64>,
}

impl LockFreeRingModel {
    pub fn new(spec: RingChannelSpec) -> TelemetryResult<Self> {
        spec.validate()?;
        let cap = spec.geometry.capacity_slots;
        Ok(Self {
            spec,
            queue: VecDeque::with_capacity(cap.min(1_024)),
            epoch: 1,
            total_pushed: 0,
            total_popped: 0,
            total_dropped: 0,
            total_overwritten: 0,
            total_underruns: 0,
            sequence_gaps: 0,
            peak_occupancy: 0,
            max_callback_ns: 0,
            last_sequence: None,
            drops_by_reason: BTreeMap::new(),
        })
    }

    pub fn spec(&self) -> &RingChannelSpec {
        &self.spec
    }

    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    fn record_drop(&mut self, reason: DropReason) {
        self.total_dropped = self.total_dropped.saturating_add(1);
        let entry = self.drops_by_reason.entry(reason).or_insert(0);
        *entry = entry.saturating_add(1);
    }

    pub fn advance_epoch(&mut self, new_epoch: u64) -> TelemetryResult<usize> {
        if new_epoch < self.epoch {
            return Err(TelemetrySpecError::EpochRegression(
                self.spec.id.get(),
                self.epoch,
                new_epoch,
            ));
        }
        if new_epoch == self.epoch {
            return Ok(0);
        }
        let discarded = self.queue.len();
        self.queue.clear();
        for _ in 0..discarded {
            self.record_drop(DropReason::EpochResetDiscard);
        }
        self.epoch = new_epoch;
        self.last_sequence = None;
        Ok(discarded)
    }

    pub fn push(
        &mut self,
        event: TelemetryEvent,
        min_allowed_priority: TelemetryPriority,
        coalesce_metering: bool,
    ) -> TelemetryResult<PushOutcome> {
        event.payload.validate()?;
        if event.channel_id != self.spec.id {
            return Err(TelemetrySpecError::PayloadRejectedByPolicy(
                self.spec.id.get(),
                format!("事件目标通道 {} 与当前通道不匹配", event.channel_id),
            ));
        }
        if event.epoch < self.epoch {
            self.record_drop(DropReason::EpochResetDiscard);
            return Err(TelemetrySpecError::EpochRegression(
                self.spec.id.get(),
                self.epoch,
                event.epoch,
            ));
        }
        if self.spec.enforce_checksum && !event.verify_checksum() {
            self.record_drop(DropReason::ChecksumInvalidDiscard);
            return Err(TelemetrySpecError::ChecksumMismatch(
                self.spec.id.get(),
                event.compute_checksum(),
                event.checksum,
            ));
        }
        if self.spec.require_monotonic_seq {
            if let Some(prev) = self.last_sequence {
                if event.sequence <= prev {
                    return Err(TelemetrySpecError::SequenceRegression(
                        self.spec.id.get(),
                        prev,
                        event.sequence,
                    ));
                }
                if event.sequence > prev.saturating_add(1) {
                    self.sequence_gaps = self
                        .sequence_gaps
                        .saturating_add(event.sequence.saturating_sub(prev.saturating_add(1)));
                    self.record_drop(DropReason::SequenceGapDetected);
                }
            }
        }
        if event.priority.rank() < min_allowed_priority.rank() {
            self.record_drop(DropReason::PolicyLowPriorityDrop);
            return Ok(PushOutcome::DroppedNewest {
                reason: DropReason::PolicyLowPriorityDrop,
            });
        }
        if coalesce_metering && event.priority.is_coalesceable() {
            let can_coalesce = self
                .queue
                .back()
                .map(|last| {
                    last.payload.kind_code() == event.payload.kind_code()
                        && last.priority == event.priority
                })
                .unwrap_or(false);
            if can_coalesce {
                let seq = event.sequence;
                if let Some(last) = self.queue.back_mut() {
                    *last = event;
                }
                self.record_drop(DropReason::PolicyCoalesced);
                self.last_sequence = Some(seq);
                return Ok(PushOutcome::CoalescedLatest);
            }
        }
        self.max_callback_ns = self.max_callback_ns.max(event.callback_duration_ns);
        let capacity = self.spec.geometry.capacity_slots;
        if self.queue.len() >= capacity {
            match self.spec.overflow_policy {
                OverflowPolicy::OverwriteOldest => {
                    let dropped_id = self
                        .queue
                        .pop_front()
                        .map(|item| item.event_id)
                        .unwrap_or(0);
                    self.total_overwritten = self.total_overwritten.saturating_add(1);
                    self.record_drop(DropReason::RingFullOverwriteOldest);
                    self.last_sequence = Some(event.sequence);
                    self.queue.push_back(event);
                    self.total_pushed = self.total_pushed.saturating_add(1);
                    self.peak_occupancy = self.peak_occupancy.max(self.queue.len());
                    return Ok(PushOutcome::OverwroteOldest {
                        dropped_event_id: dropped_id,
                    });
                }
                OverflowPolicy::DropNewest => {
                    self.record_drop(DropReason::RingFullDropNewest);
                    return Ok(PushOutcome::DroppedNewest {
                        reason: DropReason::RingFullDropNewest,
                    });
                }
                OverflowPolicy::CoalesceLatest => {
                    let seq = event.sequence;
                    if let Some(back) = self.queue.back_mut() {
                        *back = event;
                        self.record_drop(DropReason::PolicyCoalesced);
                        self.last_sequence = Some(seq);
                        return Ok(PushOutcome::CoalescedLatest);
                    }
                }
                OverflowPolicy::RejectWithCode => {
                    self.record_drop(DropReason::RingFullDropNewest);
                    return Err(TelemetrySpecError::PayloadRejectedByPolicy(
                        self.spec.id.get(),
                        String::from("环形缓冲已满，按策略返回错误"),
                    ));
                }
                OverflowPolicy::EscalateEmergency => {
                    self.record_drop(DropReason::RingFullDropNewest);
                    return Err(TelemetrySpecError::PayloadRejectedByPolicy(
                        self.spec.id.get(),
                        String::from("环形缓冲已满，需立即升级至紧急冻结"),
                    ));
                }
            }
        }
        self.last_sequence = Some(event.sequence);
        self.queue.push_back(event);
        self.total_pushed = self.total_pushed.saturating_add(1);
        let used_slots = self.queue.len();
        self.peak_occupancy = self.peak_occupancy.max(used_slots);
        Ok(PushOutcome::Accepted {
            used_slots,
            fill_bps: fill_ratio_bps(used_slots, capacity),
        })
    }

    pub fn pop(&mut self) -> Option<TelemetryEvent> {
        match self.queue.pop_front() {
            Some(event) => {
                self.total_popped = self.total_popped.saturating_add(1);
                Some(event)
            }
            None => {
                self.total_underruns = self.total_underruns.saturating_add(1);
                self.record_drop(DropReason::RingEmptyUnderrun);
                None
            }
        }
    }

    pub fn drain_up_to(&mut self, max_items: usize) -> TelemetryResult<Vec<TelemetryEvent>> {
        if max_items == 0 {
            return Err(TelemetrySpecError::DrainLimitInvalid(max_items));
        }
        let take_count = max_items.min(self.queue.len());
        let mut out = Vec::with_capacity(take_count);
        for _ in 0..take_count {
            if let Some(event) = self.queue.pop_front() {
                self.total_popped = self.total_popped.saturating_add(1);
                out.push(event);
            }
        }
        Ok(out)
    }

    pub fn snapshot(&self) -> RingTelemetrySnapshot {
        let capacity = self.spec.geometry.capacity_slots;
        let used_slots = self.queue.len();
        let fill_bps = fill_ratio_bps(used_slots, capacity);
        RingTelemetrySnapshot {
            channel_id: self.spec.id,
            epoch: self.epoch,
            capacity_slots: capacity,
            used_slots,
            fill_bps,
            watermark_level: self.spec.watermarks.classify(fill_bps),
            total_pushed: self.total_pushed,
            total_popped: self.total_popped,
            total_dropped: self.total_dropped,
            total_overwritten: self.total_overwritten,
            total_underruns: self.total_underruns,
            sequence_gaps: self.sequence_gaps,
            peak_occupancy: self.peak_occupancy,
            max_callback_ns: self.max_callback_ns,
            last_sequence: self.last_sequence,
            drops_by_reason: self.drops_by_reason.clone(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XRunSample {
    pub channel_id: RingChannelId,
    pub epoch: u64,
    pub frame_pos: u64,
    pub timestamp_ns: u64,
    pub callback_duration_ns: u64,
    pub arrival_jitter_ns: u64,
    pub underrun_frames: u32,
    pub overrun_frames: u32,
    pub lock_contention: bool,
    pub page_fault_suspected: bool,
    pub irq_spike_ns: u64,
    pub plugin_peak_ns: u64,
    pub disk_wait_ns: u64,
    pub denormal_detected: bool,
    pub thermal_throttle_suspected: bool,
    pub sample_rate_drift_ppm: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XRunEvidence {
    pub kind: XRunKind,
    pub score: u32,
    pub observed: u64,
    pub threshold: u64,
    pub summary: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct XRunRecord {
    pub record_id: u64,
    pub channel_id: RingChannelId,
    pub epoch: u64,
    pub frame_pos: u64,
    pub timestamp_ns: u64,
    pub primary_kind: XRunKind,
    pub secondary_kinds: BTreeSet<XRunKind>,
    pub severity: XRunSeverity,
    pub confidence: AttributionConfidence,
    pub dropped_frames: u32,
    pub evidence: Vec<XRunEvidence>,
    pub recommended_actions: BTreeSet<RecoveryAction>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttributionSummary {
    pub window_start_ns: u64,
    pub window_end_ns: u64,
    pub total_xruns: usize,
    pub total_dropped_frames: u64,
    pub dominant_kind: Option<XRunKind>,
    pub counts_by_kind: BTreeMap<XRunKind, usize>,
    pub highest_severity: Option<XRunSeverity>,
}

#[derive(Clone, Debug)]
pub struct XRunAttributor {
    budget: TimingBudgetSpec,
    window_ns: u64,
    next_record_id: u64,
    records: VecDeque<XRunRecord>,
}

impl XRunAttributor {
    pub fn new(budget: TimingBudgetSpec, window_ns: u64) -> TelemetryResult<Self> {
        budget.validate()?;
        if window_ns == 0 {
            return Err(TelemetrySpecError::AttributionWindowInvalid(window_ns));
        }
        Ok(Self {
            budget,
            window_ns,
            next_record_id: 1,
            records: VecDeque::new(),
        })
    }

    pub fn analyze_sample(&mut self, sample: &XRunSample) -> Option<XRunRecord> {
        let period_ns = self.budget.callback_period_ns();
        let soft_ns = self.budget.soft_budget_ns();
        let hard_ns = self.budget.hard_budget_ns();
        let mut ev = Vec::new();
        if sample.lock_contention {
            push_evidence(
                &mut ev,
                XRunKind::LockContentionDetected,
                190,
                1,
                0,
                String::from("实时回调检测到互斥锁竞争"),
            );
        }
        if sample.overrun_frames > 0 {
            push_evidence(
                &mut ev,
                XRunKind::BufferOverrun,
                165,
                u64::from(sample.overrun_frames),
                0,
                format!("缓冲区过载丢失 {} 帧", sample.overrun_frames),
            );
        }
        if sample.underrun_frames > 0 {
            push_evidence(
                &mut ev,
                XRunKind::BufferUnderrun,
                160,
                u64::from(sample.underrun_frames),
                0,
                format!("缓冲区欠载缺失 {} 帧", sample.underrun_frames),
            );
        }
        if sample.callback_duration_ns > period_ns {
            push_evidence(
                &mut ev,
                XRunKind::DeadlineMiss,
                155,
                sample.callback_duration_ns,
                period_ns,
                format!(
                    "回调耗时 {} ns 超过周期 {period_ns} ns",
                    sample.callback_duration_ns
                ),
            );
        }
        if sample.arrival_jitter_ns > self.budget.max_jitter_ns {
            push_evidence(
                &mut ev,
                XRunKind::DriverCallbackLate,
                120,
                sample.arrival_jitter_ns,
                self.budget.max_jitter_ns,
                format!("驱动到达抖动 {} ns 超阈值", sample.arrival_jitter_ns),
            );
        }
        if sample.plugin_peak_ns > hard_ns {
            push_evidence(
                &mut ev,
                XRunKind::PluginProcessingSpike,
                135,
                sample.plugin_peak_ns,
                hard_ns,
                format!(
                    "插件峰值 {} ns 超硬预算 {hard_ns} ns",
                    sample.plugin_peak_ns
                ),
            );
        }
        if sample.disk_wait_ns > soft_ns {
            push_evidence(
                &mut ev,
                XRunKind::DiskIoStarvation,
                110,
                sample.disk_wait_ns,
                soft_ns,
                format!("磁盘等待 {} ns 超软预算 {soft_ns} ns", sample.disk_wait_ns),
            );
        }
        if sample.page_fault_suspected {
            push_evidence(
                &mut ev,
                XRunKind::PageFaultSuspected,
                105,
                1,
                0,
                String::from("疑似缺页中断导致停顿"),
            );
        }
        if sample.irq_spike_ns > self.budget.max_jitter_ns {
            push_evidence(
                &mut ev,
                XRunKind::IrqJitterSpike,
                90,
                sample.irq_spike_ns,
                self.budget.max_jitter_ns,
                format!("中断尖峰 {} ns 超抖动阈值", sample.irq_spike_ns),
            );
        }
        if sample.denormal_detected {
            push_evidence(
                &mut ev,
                XRunKind::DenormalSlowdown,
                85,
                1,
                0,
                String::from("检测到非规格化浮点降速"),
            );
        }
        if sample.thermal_throttle_suspected {
            push_evidence(
                &mut ev,
                XRunKind::ThermalThrottleSuspected,
                95,
                1,
                0,
                String::from("疑似温度降频影响吞吐"),
            );
        }
        if sample.sample_rate_drift_ppm.abs() > 150 {
            push_evidence(
                &mut ev,
                XRunKind::SampleRateDrift,
                65,
                sample.sample_rate_drift_ppm.unsigned_abs() as u64,
                150,
                format!("采样率漂移 {} ppm", sample.sample_rate_drift_ppm),
            );
        }
        if ev.is_empty() {
            return None;
        }
        ev.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.kind.cmp(&b.kind)));
        let primary_kind = ev[0].kind;
        let top_score = ev[0].score;
        let secondary_kinds: BTreeSet<XRunKind> = ev.iter().skip(1).map(|item| item.kind).collect();
        let dropped_frames = sample.underrun_frames.saturating_add(sample.overrun_frames);
        let mut severity = primary_kind.base_severity();
        if dropped_frames >= self.budget.frames_per_buffer.saturating_mul(2) {
            severity = XRunSeverity::Fatal;
        } else if ev.len() >= 3 && severity < XRunSeverity::Critical {
            severity = XRunSeverity::Critical;
        }
        let mut recommended_actions = BTreeSet::new();
        match primary_kind {
            XRunKind::LockContentionDetected => {
                recommended_actions.insert(RecoveryAction::IsolateChannel);
                recommended_actions.insert(RecoveryAction::RebuildRingSpec);
            }
            XRunKind::BufferUnderrun | XRunKind::BufferOverrun | XRunKind::DeadlineMiss => {
                recommended_actions.insert(RecoveryAction::RaiseBufferHint);
                recommended_actions.insert(RecoveryAction::ThrottleUiMeters);
            }
            XRunKind::PluginProcessingSpike => {
                recommended_actions.insert(RecoveryAction::AuditPluginLatency);
                recommended_actions.insert(RecoveryAction::BypassNonEssentialMetering);
            }
            XRunKind::PageFaultSuspected | XRunKind::DiskIoStarvation => {
                recommended_actions.insert(RecoveryAction::PrefaultAudioBuffers);
            }
            _ => {
                recommended_actions.insert(RecoveryAction::FlushNonCritical);
            }
        }
        let record_id = self.next_record_id;
        self.next_record_id = self.next_record_id.saturating_add(1);
        let record = XRunRecord {
            record_id,
            channel_id: sample.channel_id,
            epoch: sample.epoch,
            frame_pos: sample.frame_pos,
            timestamp_ns: sample.timestamp_ns,
            primary_kind,
            secondary_kinds,
            severity,
            confidence: AttributionConfidence::from_score(top_score),
            dropped_frames,
            evidence: ev,
            recommended_actions,
        };
        if self.records.len() >= MAX_RETAINED_XRUNS {
            self.records.pop_front();
        }
        self.records.push_back(record.clone());
        Some(record)
    }

    pub fn summarize_window(&self, now_ns: u64) -> AttributionSummary {
        let start_ns = now_ns.saturating_sub(self.window_ns);
        let mut total_xruns = 0;
        let mut total_dropped_frames = 0_u64;
        let mut counts_by_kind: BTreeMap<XRunKind, usize> = BTreeMap::new();
        let mut highest_severity: Option<XRunSeverity> = None;
        for rec in &self.records {
            if rec.timestamp_ns >= start_ns && rec.timestamp_ns <= now_ns {
                total_xruns += 1;
                total_dropped_frames =
                    total_dropped_frames.saturating_add(u64::from(rec.dropped_frames));
                *counts_by_kind.entry(rec.primary_kind).or_insert(0) += 1;
                highest_severity =
                    Some(highest_severity.map_or(rec.severity, |c| c.max(rec.severity)));
            }
        }
        let dominant_kind = counts_by_kind
            .iter()
            .max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0)))
            .map(|(k, _)| *k);
        AttributionSummary {
            window_start_ns: start_ns,
            window_end_ns: now_ns,
            total_xruns,
            total_dropped_frames,
            dominant_kind,
            counts_by_kind,
            highest_severity,
        }
    }

    pub fn record_count(&self) -> usize {
        self.records.len()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackpressureInput {
    pub max_fill_bps: u16,
    pub critical_channels: usize,
    pub recent_drop_rate_bps: u16,
    pub consecutive_overruns: u32,
    pub has_critical_xrun: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BackpressureDecision {
    pub mode: BackpressureMode,
    pub transitioned: bool,
    pub previous_mode: BackpressureMode,
    pub min_allowed_priority: TelemetryPriority,
    pub coalesce_metering: bool,
    pub ui_decimation_factor: u32,
    pub actions: BTreeSet<RecoveryAction>,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct BackpressureController {
    policy: BackpressurePolicy,
    mode: BackpressureMode,
    cycles_in_mode: u32,
    cooldown_remaining: u32,
    history: VecDeque<BackpressureDecision>,
}

impl BackpressureController {
    pub fn new(policy: BackpressurePolicy) -> TelemetryResult<Self> {
        policy.validate()?;
        Ok(Self {
            policy,
            mode: BackpressureMode::Normal,
            cycles_in_mode: 0,
            cooldown_remaining: 0,
            history: VecDeque::new(),
        })
    }

    pub fn current_mode(&self) -> BackpressureMode {
        self.mode
    }

    pub fn evaluate(&mut self, input: &BackpressureInput) -> BackpressureDecision {
        self.cycles_in_mode = self.cycles_in_mode.saturating_add(1);
        self.cooldown_remaining = self.cooldown_remaining.saturating_sub(1);
        let prev = self.mode;
        let emergency = input.consecutive_overruns >= self.policy.emergency_consecutive_overruns
            || (input.has_critical_xrun && input.critical_channels > 0);
        let target = if emergency {
            BackpressureMode::EmergencyFreeze
        } else if input.max_fill_bps >= self.policy.critical_enter_bps
            || input.critical_channels > 0
            || input.recent_drop_rate_bps >= 2_500
        {
            BackpressureMode::PreserveCriticalOnly
        } else if input.max_fill_bps >= self.policy.drop_enter_bps
            || input.recent_drop_rate_bps >= 1_000
        {
            BackpressureMode::DropLowPriority
        } else if input.max_fill_bps >= self.policy.coalesce_enter_bps
            || input.recent_drop_rate_bps >= 300
        {
            BackpressureMode::CoalesceUpdates
        } else if input.max_fill_bps >= self.policy.soft_enter_bps {
            BackpressureMode::SoftThrottle
        } else {
            BackpressureMode::Normal
        };
        let mut next = prev;
        let mut reason = String::from("维持当前背压模式");
        if target.rank() > prev.rank() {
            next = target;
            reason = format!(
                "负载升高升级至 {}：填充={} bps",
                next.label(),
                input.max_fill_bps
            );
        } else if target.rank() < prev.rank()
            && self.cycles_in_mode >= self.policy.min_hold_cycles
            && self.cooldown_remaining == 0
        {
            let can_exit = match prev {
                BackpressureMode::EmergencyFreeze => {
                    input.consecutive_overruns == 0
                        && !input.has_critical_xrun
                        && input.max_fill_bps <= self.policy.critical_exit_bps
                }
                BackpressureMode::PreserveCriticalOnly => {
                    input.critical_channels == 0
                        && input.max_fill_bps <= self.policy.critical_exit_bps
                }
                BackpressureMode::DropLowPriority => {
                    input.max_fill_bps <= self.policy.drop_exit_bps
                        && input.recent_drop_rate_bps < 500
                }
                BackpressureMode::CoalesceUpdates => {
                    input.max_fill_bps <= self.policy.coalesce_exit_bps
                }
                BackpressureMode::SoftThrottle => input.max_fill_bps <= self.policy.soft_exit_bps,
                BackpressureMode::Normal => false,
            };
            if can_exit {
                next = match prev {
                    BackpressureMode::EmergencyFreeze => BackpressureMode::PreserveCriticalOnly,
                    BackpressureMode::PreserveCriticalOnly => BackpressureMode::DropLowPriority,
                    BackpressureMode::DropLowPriority => BackpressureMode::CoalesceUpdates,
                    BackpressureMode::CoalesceUpdates => BackpressureMode::SoftThrottle,
                    _ => BackpressureMode::Normal,
                };
                reason = format!("满足迟滞退出条件，回落至 {}", next.label());
            }
        }
        let transitioned = next != prev;
        if transitioned {
            self.mode = next;
            self.cycles_in_mode = 0;
            self.cooldown_remaining = if next.rank() < prev.rank() {
                self.policy.recovery_cooldown_cycles
            } else {
                0
            };
        }
        let mut actions = BTreeSet::new();
        match self.mode {
            BackpressureMode::Normal => {
                actions.insert(RecoveryAction::None);
            }
            BackpressureMode::SoftThrottle => {
                actions.insert(RecoveryAction::ThrottleUiMeters);
            }
            BackpressureMode::CoalesceUpdates => {
                actions.insert(RecoveryAction::ThrottleUiMeters);
                actions.insert(RecoveryAction::ClearCoalesced);
            }
            BackpressureMode::DropLowPriority => {
                actions.insert(RecoveryAction::FlushNonCritical);
                actions.insert(RecoveryAction::ThrottleUiMeters);
            }
            BackpressureMode::PreserveCriticalOnly => {
                actions.insert(RecoveryAction::BypassNonEssentialMetering);
                actions.insert(RecoveryAction::FlushNonCritical);
                actions.insert(RecoveryAction::RaiseBufferHint);
            }
            BackpressureMode::EmergencyFreeze => {
                actions.insert(RecoveryAction::BypassNonEssentialMetering);
                actions.insert(RecoveryAction::FlushNonCritical);
                actions.insert(RecoveryAction::IsolateChannel);
                actions.insert(RecoveryAction::RaiseBufferHint);
            }
        }
        let decision = BackpressureDecision {
            mode: self.mode,
            transitioned,
            previous_mode: prev,
            min_allowed_priority: self.mode.minimum_priority(),
            coalesce_metering: self.mode.should_coalesce_metering(),
            ui_decimation_factor: self.mode.ui_decimation_factor(),
            actions,
            reason,
        };
        if self.history.len() >= MAX_RETAINED_DECISIONS {
            self.history.pop_front();
        }
        self.history.push_back(decision.clone());
        decision
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChannelHealthSummary {
    pub channel_id: RingChannelId,
    pub name: String,
    pub isolated: bool,
    pub fill_bps: u16,
    pub watermark_level: WatermarkLevel,
    pub total_pushed: u64,
    pub total_dropped: u64,
    pub sequence_gaps: u64,
    pub state: HealthState,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemHealthReport {
    pub overall_state: HealthState,
    pub backpressure_mode: BackpressureMode,
    pub total_channels: usize,
    pub isolated_channels: usize,
    pub max_fill_bps: u16,
    pub latency_p50_ns: u64,
    pub latency_p95_ns: u64,
    pub latency_p99_ns: u64,
    pub latency_max_ns: u64,
    pub xrun_summary: AttributionSummary,
    pub channels: Vec<ChannelHealthSummary>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditDigest {
    pub fingerprint: u64,
    pub channel_count: usize,
    pub total_pushed: u64,
    pub total_dropped: u64,
    pub total_xruns: usize,
    pub backpressure_mode: BackpressureMode,
}

#[derive(Clone, Debug)]
pub struct RealtimeTelemetryHub {
    bus_spec: TelemetryBusSpec,
    channels: BTreeMap<RingChannelId, LockFreeRingModel>,
    isolated_channels: BTreeSet<RingChannelId>,
    latency_histogram: LatencyHistogram,
    attributor: XRunAttributor,
    backpressure: BackpressureController,
    consecutive_overruns: u32,
}

impl RealtimeTelemetryHub {
    pub fn new(bus_spec: TelemetryBusSpec) -> TelemetryResult<Self> {
        bus_spec.validate()?;
        let attributor =
            XRunAttributor::new(bus_spec.timing_budget, bus_spec.attribution_window_ns)?;
        let backpressure = BackpressureController::new(bus_spec.backpressure_policy.clone())?;
        Ok(Self {
            bus_spec,
            channels: BTreeMap::new(),
            isolated_channels: BTreeSet::new(),
            latency_histogram: LatencyHistogram::new(),
            attributor,
            backpressure,
            consecutive_overruns: 0,
        })
    }

    pub fn register_channel(&mut self, spec: RingChannelSpec) -> TelemetryResult<()> {
        spec.validate()?;
        if self.channels.contains_key(&spec.id) {
            return Err(TelemetrySpecError::ChannelAlreadyExists(spec.id.get()));
        }
        if self.channels.len() >= self.bus_spec.max_channels {
            return Err(TelemetrySpecError::ChannelLimitReached(
                self.bus_spec.max_channels,
            ));
        }
        let id = spec.id;
        self.channels.insert(id, LockFreeRingModel::new(spec)?);
        Ok(())
    }

    pub fn unregister_channel(
        &mut self,
        id: RingChannelId,
    ) -> TelemetryResult<RingTelemetrySnapshot> {
        let model = self
            .channels
            .remove(&id)
            .ok_or(TelemetrySpecError::ChannelNotFound(id.get()))?;
        self.isolated_channels.remove(&id);
        Ok(model.snapshot())
    }

    pub fn isolate_channel(&mut self, id: RingChannelId) -> TelemetryResult<()> {
        if !self.channels.contains_key(&id) {
            return Err(TelemetrySpecError::ChannelNotFound(id.get()));
        }
        self.isolated_channels.insert(id);
        Ok(())
    }

    pub fn restore_channel(&mut self, id: RingChannelId) -> TelemetryResult<()> {
        if !self.channels.contains_key(&id) {
            return Err(TelemetrySpecError::ChannelNotFound(id.get()));
        }
        self.isolated_channels.remove(&id);
        Ok(())
    }

    pub fn publish_event(&mut self, event: TelemetryEvent) -> TelemetryResult<PushOutcome> {
        let id = event.channel_id;
        if !self.channels.contains_key(&id) {
            return Err(TelemetrySpecError::ChannelNotFound(id.get()));
        }
        if self.isolated_channels.contains(&id) {
            return Err(TelemetrySpecError::ChannelIsolated(id.get()));
        }
        let min_prio = self.backpressure.current_mode().minimum_priority();
        let coalesce = self.backpressure.current_mode().should_coalesce_metering();
        let duration_ns = event.callback_duration_ns;
        let channel = self
            .channels
            .get_mut(&id)
            .ok_or(TelemetrySpecError::ChannelNotFound(id.get()))?;
        let outcome = channel.push(event, min_prio, coalesce)?;
        if duration_ns > 0 {
            self.latency_histogram.record(duration_ns);
        }
        Ok(outcome)
    }

    pub fn drain_channel(
        &mut self,
        id: RingChannelId,
        max_items: usize,
    ) -> TelemetryResult<Vec<TelemetryEvent>> {
        let channel = self
            .channels
            .get_mut(&id)
            .ok_or(TelemetrySpecError::ChannelNotFound(id.get()))?;
        channel.drain_up_to(max_items)
    }

    pub fn record_callback_sample(&mut self, sample: &XRunSample) -> Option<XRunRecord> {
        self.latency_histogram.record(sample.callback_duration_ns);
        let period_ns = self.bus_spec.timing_budget.callback_period_ns();
        if sample.callback_duration_ns > period_ns
            || sample.overrun_frames > 0
            || sample.underrun_frames > 0
        {
            self.consecutive_overruns = self.consecutive_overruns.saturating_add(1);
        } else {
            self.consecutive_overruns = 0;
        }
        self.attributor.analyze_sample(sample)
    }

    pub fn evaluate_backpressure(&mut self, now_ns: u64) -> BackpressureDecision {
        let mut max_fill_bps = 0_u16;
        let mut critical_channels = 0_usize;
        let mut total_pushed = 0_u64;
        let mut total_dropped = 0_u64;
        for channel in self.channels.values() {
            let snap = channel.snapshot();
            max_fill_bps = max_fill_bps.max(snap.fill_bps);
            if snap.watermark_level == WatermarkLevel::Critical {
                critical_channels += 1;
            }
            total_pushed = total_pushed.saturating_add(snap.total_pushed);
            total_dropped = total_dropped.saturating_add(snap.total_dropped);
        }
        let denom = total_pushed.saturating_add(total_dropped).max(1);
        let recent_drop_rate_bps = ((total_dropped.saturating_mul(u64::from(MAX_BASIS_POINTS)))
            / denom)
            .min(u64::from(MAX_BASIS_POINTS)) as u16;
        let summary = self.attributor.summarize_window(now_ns);
        let has_critical_xrun = matches!(
            summary.highest_severity,
            Some(XRunSeverity::Critical | XRunSeverity::Fatal)
        );
        self.backpressure.evaluate(&BackpressureInput {
            max_fill_bps,
            critical_channels,
            recent_drop_rate_bps,
            consecutive_overruns: self.consecutive_overruns,
            has_critical_xrun,
        })
    }

    pub fn advance_all_epochs(
        &mut self,
        new_epoch: u64,
    ) -> TelemetryResult<BTreeMap<RingChannelId, usize>> {
        let mut discarded = BTreeMap::new();
        for (id, channel) in &mut self.channels {
            discarded.insert(*id, channel.advance_epoch(new_epoch)?);
        }
        Ok(discarded)
    }

    pub fn build_health_report(&self, now_ns: u64) -> SystemHealthReport {
        let mut max_fill_bps = 0_u16;
        let mut channels = Vec::with_capacity(self.channels.len());
        let mut any_faulted = false;
        let mut any_stressed = false;
        let mut any_guarded = false;
        for (id, model) in &self.channels {
            let snap = model.snapshot();
            let isolated = self.isolated_channels.contains(id);
            max_fill_bps = max_fill_bps.max(snap.fill_bps);
            let state = if isolated {
                any_faulted = true;
                HealthState::Faulted
            } else if snap.watermark_level == WatermarkLevel::Critical {
                any_stressed = true;
                HealthState::Stressed
            } else if snap.watermark_level == WatermarkLevel::High || snap.sequence_gaps > 0 {
                any_guarded = true;
                HealthState::Guarded
            } else {
                HealthState::Healthy
            };
            channels.push(ChannelHealthSummary {
                channel_id: *id,
                name: model.spec().name.clone(),
                isolated,
                fill_bps: snap.fill_bps,
                watermark_level: snap.watermark_level,
                total_pushed: snap.total_pushed,
                total_dropped: snap.total_dropped,
                sequence_gaps: snap.sequence_gaps,
                state,
            });
        }
        let mode = self.backpressure.current_mode();
        let overall_state = if any_faulted || mode == BackpressureMode::EmergencyFreeze {
            HealthState::Faulted
        } else if any_stressed || mode.rank() >= BackpressureMode::DropLowPriority.rank() {
            HealthState::Stressed
        } else if any_guarded || mode != BackpressureMode::Normal {
            HealthState::Guarded
        } else {
            HealthState::Healthy
        };
        SystemHealthReport {
            overall_state,
            backpressure_mode: mode,
            total_channels: self.channels.len(),
            isolated_channels: self.isolated_channels.len(),
            max_fill_bps,
            latency_p50_ns: self.latency_histogram.percentile_ns(5_000),
            latency_p95_ns: self.latency_histogram.percentile_ns(9_500),
            latency_p99_ns: self.latency_histogram.percentile_ns(9_900),
            latency_max_ns: self.latency_histogram.max_ns(),
            xrun_summary: self.attributor.summarize_window(now_ns),
            channels,
        }
    }

    pub fn export_audit_digest(&self) -> AuditDigest {
        let mut total_pushed = 0_u64;
        let mut total_dropped = 0_u64;
        let mut fingerprint = FNV_OFFSET_BASIS;
        fingerprint = fnv_update_u64(fingerprint, self.channels.len() as u64);
        fingerprint = fnv_update_u64(
            fingerprint,
            u64::from(self.backpressure.current_mode().rank()),
        );
        for (id, channel) in &self.channels {
            let snap = channel.snapshot();
            total_pushed = total_pushed.saturating_add(snap.total_pushed);
            total_dropped = total_dropped.saturating_add(snap.total_dropped);
            fingerprint = fnv_update_u64(fingerprint, id.get());
            fingerprint = fnv_update_u64(fingerprint, snap.epoch);
            fingerprint = fnv_update_u64(fingerprint, snap.total_pushed);
            fingerprint = fnv_update_u64(fingerprint, snap.total_dropped);
            fingerprint = fnv_update_u64(fingerprint, snap.sequence_gaps);
        }
        AuditDigest {
            fingerprint,
            channel_count: self.channels.len(),
            total_pushed,
            total_dropped,
            total_xruns: self.attributor.record_count(),
            backpressure_mode: self.backpressure.current_mode(),
        }
    }
}

#[cfg(test)]
mod tests;
