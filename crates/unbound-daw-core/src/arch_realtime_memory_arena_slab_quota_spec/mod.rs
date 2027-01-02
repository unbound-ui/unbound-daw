use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const MIN_ALIGN: usize = 8;
const MAX_ALIGN: usize = 4096;
const PERMILLE: u64 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SlabSizeClass {
    Bytes64,
    Bytes256,
    Kib1,
    Kib4,
    Kib16,
    Kib64,
    Kib256,
}

impl SlabSizeClass {
    pub fn all() -> [Self; 7] {
        [
            Self::Bytes64,
            Self::Bytes256,
            Self::Kib1,
            Self::Kib4,
            Self::Kib16,
            Self::Kib64,
            Self::Kib256,
        ]
    }

    pub fn block_bytes(self) -> usize {
        match self {
            Self::Bytes64 => 64,
            Self::Bytes256 => 256,
            Self::Kib1 => 1024,
            Self::Kib4 => 4096,
            Self::Kib16 => 16384,
            Self::Kib64 => 65536,
            Self::Kib256 => 262144,
        }
    }

    pub fn select_for_request(req: usize, align: AlignmentSpec) -> Result<Self, ArenaError> {
        if req == 0 {
            return Err(ArenaError::ZeroSizeRequest);
        }
        let aligned = align.align_up(req)?;
        for c in Self::all() {
            if c.block_bytes() >= aligned && c.block_bytes().min(MAX_ALIGN) >= align.bytes() {
                return Ok(c);
            }
        }
        Err(ArenaError::RequestExceedsMaxSlab(
            req,
            aligned,
            Self::Kib256.block_bytes(),
        ))
    }
}

impl fmt::Display for SlabSizeClass {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Bytes64 => "64字节档",
            Self::Bytes256 => "256字节档",
            Self::Kib1 => "1KiB档",
            Self::Kib4 => "4KiB档",
            Self::Kib16 => "16KiB档",
            Self::Kib64 => "64KiB档",
            Self::Kib256 => "256KiB档",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AlignmentSpec(usize);

impl AlignmentSpec {
    pub fn new(bytes: usize) -> Result<Self, ArenaError> {
        if !(MIN_ALIGN..=MAX_ALIGN).contains(&bytes) || !bytes.is_power_of_two() {
            return Err(ArenaError::InvalidAlignment(bytes, MIN_ALIGN, MAX_ALIGN));
        }
        Ok(Self(bytes))
    }
    pub fn bytes(self) -> usize {
        self.0
    }
    pub fn simd_32() -> Self {
        Self(32)
    }
    pub fn cache_line_64() -> Self {
        Self(64)
    }
    pub fn page_4096() -> Self {
        Self(4096)
    }
    pub fn align_up(self, val: usize) -> Result<usize, ArenaError> {
        let m = self.0 - 1;
        Ok(val
            .checked_add(m)
            .ok_or(ArenaError::SizeAlignmentOverflow(val, self.0))?
            & !m)
    }
    pub fn is_aligned_offset(self, off: usize) -> bool {
        (off & (self.0 - 1)) == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioEpoch(u64);

impl AudioEpoch {
    pub fn zero() -> Self {
        Self(0)
    }
    pub fn from_raw(v: u64) -> Self {
        Self(v)
    }
    pub fn raw(self) -> u64 {
        self.0
    }
    pub fn saturating_add(self, d: u64) -> Self {
        Self(self.0.saturating_add(d))
    }
    pub fn saturating_sub(self, o: Self) -> u64 {
        self.0.saturating_sub(o.0)
    }
}

impl fmt::Display for AudioEpoch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "代际#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TenantId(u64);

impl TenantId {
    pub fn new(raw: u64) -> Result<Self, ArenaError> {
        if raw == 0 {
            return Err(ArenaError::InvalidTenantId);
        }
        Ok(Self(raw))
    }
}

impl fmt::Display for TenantId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "租户#{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TenantKind {
    AudioEngineCore,
    DspEffectPlugin,
    SynthInstrumentPlugin,
    MeteringAnalyzer,
    AutomationWorker,
}

impl TenantKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::AudioEngineCore => "音频引擎核心",
            Self::DspEffectPlugin => "DSP效果器插件",
            Self::SynthInstrumentPlugin => "合成器乐器插件",
            Self::MeteringAnalyzer => "电平与频谱分析器",
            Self::AutomationWorker => "自动化参数单元",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TenantPriority {
    EngineCritical,
    RealtimeTrack,
    AuxBus,
    BestEffort,
}

impl TenantPriority {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::EngineCritical => "引擎关键级",
            Self::RealtimeTrack => "实时音轨级",
            Self::AuxBus => "辅助总线级",
            Self::BestEffort => "尽力服务级",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenantQuotaPolicy {
    pub tenant_id: TenantId,
    pub label: String,
    pub kind: TenantKind,
    pub priority: TenantPriority,
    pub max_live_bytes: usize,
    pub max_live_handles: usize,
    pub max_deferred_bytes: usize,
    pub allow_emergency_reserve: bool,
    pub per_class_max_blocks: BTreeMap<SlabSizeClass, usize>,
}

impl TenantQuotaPolicy {
    pub fn validate(&self) -> Result<(), ArenaError> {
        if self.label.trim().is_empty() {
            return Err(ArenaError::InvalidConfig("租户名称不能为空".into()));
        }
        if self.max_live_bytes == 0 || self.max_live_handles == 0 || self.max_deferred_bytes == 0 {
            return Err(ArenaError::InvalidConfig(format!(
                "{} 配额上限须大于零",
                self.tenant_id
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatermarkPolicy {
    pub preallocated_blocks: usize,
    pub soft_watermark_permille: u16,
    pub hard_watermark_permille: u16,
    pub emergency_reserve_blocks: usize,
}

impl WatermarkPolicy {
    pub fn validate(&self, c: SlabSizeClass) -> Result<(), ArenaError> {
        if self.preallocated_blocks == 0 {
            return Err(ArenaError::InvalidConfig(format!(
                "{} 预分配块数须大于零",
                c
            )));
        }
        if self.soft_watermark_permille == 0
            || self.soft_watermark_permille > self.hard_watermark_permille
            || self.hard_watermark_permille > 1000
        {
            return Err(ArenaError::InvalidConfig(format!("{} 水位线配置无效", c)));
        }
        if self.emergency_reserve_blocks >= self.preallocated_blocks {
            return Err(ArenaError::InvalidConfig(format!("{} 紧急预留块数超界", c)));
        }
        Ok(())
    }

    pub fn soft_threshold_blocks(&self) -> usize {
        (((self.preallocated_blocks as u64) * u64::from(self.soft_watermark_permille) + PERMILLE
            - 1)
            / PERMILLE) as usize
    }

    pub fn hard_threshold_blocks(&self) -> usize {
        (((self.preallocated_blocks as u64) * u64::from(self.hard_watermark_permille)) / PERMILLE)
            as usize
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochGracePolicy {
    pub grace_epochs: u64,
    pub max_reclaim_per_tick: usize,
    pub queue_capacity: usize,
}

impl EpochGracePolicy {
    pub fn validate(&self) -> Result<(), ArenaError> {
        if self.grace_epochs == 0 || self.max_reclaim_per_tick == 0 || self.queue_capacity == 0 {
            return Err(ArenaError::InvalidConfig(
                "代际宽限与回收队列参数须大于零".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaSpecConfig {
    pub class_policies: BTreeMap<SlabSizeClass, WatermarkPolicy>,
    pub epoch_policy: EpochGracePolicy,
    pub audit_log_capacity: usize,
    pub leak_age_threshold_epochs: u64,
}

impl ArenaSpecConfig {
    pub fn default_daw_profile() -> Self {
        let presets = [
            (SlabSizeClass::Bytes64, 64, 4),
            (SlabSizeClass::Bytes256, 48, 4),
            (SlabSizeClass::Kib1, 32, 2),
            (SlabSizeClass::Kib4, 24, 2),
            (SlabSizeClass::Kib16, 16, 2),
            (SlabSizeClass::Kib64, 8, 1),
            (SlabSizeClass::Kib256, 4, 1),
        ];
        let class_policies = presets
            .into_iter()
            .map(|(c, b, r)| {
                let p = WatermarkPolicy {
                    preallocated_blocks: b,
                    soft_watermark_permille: 750,
                    hard_watermark_permille: 1000,
                    emergency_reserve_blocks: r,
                };
                (c, p)
            })
            .collect();
        Self {
            class_policies,
            epoch_policy: EpochGracePolicy {
                grace_epochs: 2,
                max_reclaim_per_tick: 64,
                queue_capacity: 256,
            },
            audit_log_capacity: 128,
            leak_age_threshold_epochs: 32,
        }
    }

    pub fn validate(&self) -> Result<(), ArenaError> {
        if self.class_policies.is_empty() {
            return Err(ArenaError::InvalidConfig(
                "至少须配置一个 Slab 尺寸分档".into(),
            ));
        }
        for (c, p) in &self.class_policies {
            p.validate(*c)?;
        }
        self.epoch_policy.validate()?;
        if self.audit_log_capacity == 0 || self.leak_age_threshold_epochs == 0 {
            return Err(ArenaError::InvalidConfig(
                "审计容量与泄露阈值须大于零".into(),
            ));
        }
        Ok(())
    }

    pub fn total_preallocated_bytes(&self) -> usize {
        self.class_policies.iter().fold(0, |a, (c, p)| {
            a.saturating_add(c.block_bytes().saturating_mul(p.preallocated_blocks))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ArenaHandle {
    pub class: SlabSizeClass,
    pub slot_index: u32,
    pub slot_generation: u64,
    pub tenant_id: TenantId,
    pub requested_bytes: usize,
    pub alignment_bytes: usize,
    pub acquired_epoch: AudioEpoch,
}

impl ArenaHandle {
    pub fn internal_waste_bytes(self) -> usize {
        self.class
            .block_bytes()
            .saturating_sub(self.requested_bytes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditCode {
    SoftWatermarkCrossed,
    EmergencyReserveUsed,
    OutOfBoundsSlot,
    OutOfBoundsSliceAccess,
    DoubleFreeDetected,
    StaleGenerationHandle,
    CrossTenantRelease,
    DeferredQueueSaturated,
    RtControlPlaneMutationBlocked,
    LeakSuspected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub sequence: u64,
    pub epoch: AudioEpoch,
    pub severity: AuditSeverity,
    pub code: AuditCode,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArenaError {
    InvalidConfig(String),
    InvalidTenantId,
    DuplicateTenant(TenantId),
    UnknownTenant(TenantId),
    ControlPlaneForbiddenInRtCallback(String),
    RtCallbackAlreadyActive,
    RtCallbackNotActive,
    ZeroSizeRequest,
    InvalidAlignment(usize, usize, usize),
    SizeAlignmentOverflow(usize, usize),
    RequestExceedsMaxSlab(usize, usize, usize),
    SlabClassNotConfigured(SlabSizeClass),
    SlabPoolExhausted(SlabSizeClass, usize, usize),
    HardWatermarkReached(SlabSizeClass, usize, usize),
    EmergencyReserveProtected(SlabSizeClass, TenantId, usize, usize),
    TenantLiveBytesQuotaExceeded(TenantId, usize, usize, usize),
    TenantLiveHandlesQuotaExceeded(TenantId, usize, usize),
    TenantClassBlockCapExceeded(TenantId, SlabSizeClass, usize, usize),
    TenantDeferredBytesQuotaExceeded(TenantId, usize, usize, usize),
    DeferredQueueFull(usize),
    OutOfBoundsHandle(SlabSizeClass, u32, usize),
    StaleHandleGeneration(SlabSizeClass, u32, u64, u64),
    DoubleFree(SlabSizeClass, u32, bool),
    TenantOwnershipMismatch(TenantId, TenantId, SlabSizeClass, u32),
    OutOfBoundsAccess(SlabSizeClass, u32, usize, usize, usize),
}

impl fmt::Display for ArenaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(d) => write!(f, "配置无效：{}", d),
            Self::InvalidTenantId => f.write_str("租户标识不能为零"),
            Self::DuplicateTenant(id) => write!(f, "{} 已注册", id),
            Self::UnknownTenant(id) => write!(f, "未知租户 {}", id),
            Self::ControlPlaneForbiddenInRtCallback(op) => {
                write!(f, "实时音频回调期间禁止控制面操作（{}）", op)
            }
            Self::RtCallbackAlreadyActive => f.write_str("实时音频回调已激活"),
            Self::RtCallbackNotActive => f.write_str("实时音频回调未激活"),
            Self::ZeroSizeRequest => f.write_str("租借大小不能为零字节"),
            Self::InvalidAlignment(a, lo, hi) => write!(f, "对齐 {} 无效（[{}..={}]）", a, lo, hi),
            Self::SizeAlignmentOverflow(r, a) => write!(f, "请求 {} 按 {} 对齐溢出", r, a),
            Self::RequestExceedsMaxSlab(r, a, m) => {
                write!(f, "请求 {}（对齐 {}）超过上限 {}", r, a, m)
            }
            Self::SlabClassNotConfigured(c) => write!(f, "分档 {} 未启用", c),
            Self::SlabPoolExhausted(c, u, t) => write!(f, "{} 池已耗尽（{}/{}）", c, u, t),
            Self::HardWatermarkReached(c, u, l) => {
                write!(f, "{} 已触及硬水位线准入上限（{}/{}）", c, u, l)
            }
            Self::EmergencyReserveProtected(c, tid, rem, res) => {
                write!(
                    f,
                    "{} 剩余 {} 块属紧急预留（{}），{} 无权动用",
                    c, rem, res, tid
                )
            }
            Self::TenantLiveBytesQuotaExceeded(tid, cur, add, lim) => {
                write!(f, "{} 活跃字节超限：{}+{} > {}", tid, cur, add, lim)
            }
            Self::TenantLiveHandlesQuotaExceeded(tid, cur, lim) => {
                write!(f, "{} 并发句柄超限：{}/{}", tid, cur, lim)
            }
            Self::TenantClassBlockCapExceeded(tid, c, cur, lim) => {
                write!(f, "{} 在 {} 块数超限：{}/{}", tid, c, cur, lim)
            }
            Self::TenantDeferredBytesQuotaExceeded(tid, cur, add, lim) => {
                write!(f, "{} 延迟回收积压超限：{}+{} > {}", tid, cur, add, lim)
            }
            Self::DeferredQueueFull(cap) => write!(f, "延迟回收队列已满（{}）", cap),
            Self::OutOfBoundsHandle(c, s, cap) => write!(f, "{} 槽位 #{} 越界（{}）", c, s, cap),
            Self::StaleHandleGeneration(c, s, e, a) => {
                write!(f, "{} 槽位 #{} 代数失效（期望 {}，传入 {}）", c, s, e, a)
            }
            Self::DoubleFree(c, s, def) => {
                let st = if *def {
                    "已在延迟队列"
                } else {
                    "已空闲"
                };
                write!(f, "重复释放：{} 槽位 #{} {}", c, s, st)
            }
            Self::TenantOwnershipMismatch(e, a, c, s) => {
                write!(f, "跨租户越权：{} #{} 归属 {}，拒绝 {}", c, s, e, a)
            }
            Self::OutOfBoundsAccess(c, s, o, l, v) => {
                write!(f, "越界访问：{} #{} [{}..+{}) 超出 {}", c, s, o, l, v)
            }
        }
    }
}

impl std::error::Error for ArenaError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SlotLifecycle {
    Free,
    Leased {
        tenant_id: TenantId,
        requested_bytes: usize,
        acquired_epoch: AudioEpoch,
    },
    DeferredReclaim,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SlotRecord {
    slot_generation: u64,
    lifecycle: SlotLifecycle,
}

#[derive(Debug, Clone)]
struct SlabClassPool {
    class: SlabSizeClass,
    policy: WatermarkPolicy,
    slots: Vec<SlotRecord>,
    free_stack: Vec<u32>,
    leased_blocks: usize,
    deferred_blocks: usize,
    live_requested_bytes: usize,
    peak_occupied_blocks: usize,
    soft_watermark_breaches: u64,
    emergency_reserve_hits: u64,
}

impl SlabClassPool {
    fn new(class: SlabSizeClass, policy: WatermarkPolicy) -> Self {
        let count = policy.preallocated_blocks;
        let slot = SlotRecord {
            slot_generation: 1,
            lifecycle: SlotLifecycle::Free,
        };
        Self {
            class,
            policy,
            slots: vec![slot; count],
            free_stack: (0..count).map(|i| (count - 1 - i) as u32).collect(),
            leased_blocks: 0,
            deferred_blocks: 0,
            live_requested_bytes: 0,
            peak_occupied_blocks: 0,
            soft_watermark_breaches: 0,
            emergency_reserve_hits: 0,
        }
    }

    fn occupied_blocks(&self) -> usize {
        self.leased_blocks + self.deferred_blocks
    }

    fn telemetry(&self) -> ClassTelemetry {
        let b = self.class.block_bytes();
        let alloc = self.leased_blocks.saturating_mul(b);
        ClassTelemetry {
            class: self.class,
            block_bytes: b,
            total_blocks: self.slots.len(),
            free_blocks: self.free_stack.len(),
            leased_blocks: self.leased_blocks,
            deferred_blocks: self.deferred_blocks,
            peak_occupied_blocks: self.peak_occupied_blocks,
            live_requested_bytes: self.live_requested_bytes,
            live_allocated_slab_bytes: alloc,
            internal_fragmentation_permille: permille_ratio(
                alloc.saturating_sub(self.live_requested_bytes),
                alloc,
            ),
            utilization_permille: permille_ratio(self.occupied_blocks(), self.slots.len()),
            soft_watermark_breaches: self.soft_watermark_breaches,
            emergency_reserve_hits: self.emergency_reserve_hits,
        }
    }
}

fn permille_ratio(num: usize, den: usize) -> u16 {
    if den == 0 {
        0
    } else {
        ((num as u64).saturating_mul(PERMILLE) / (den as u64)) as u16
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DeferredEntry {
    class: SlabSizeClass,
    slot_index: u32,
    slot_generation: u64,
    tenant_id: TenantId,
    target_reclaim_epoch: AudioEpoch,
}

#[derive(Debug, Clone)]
struct TenantRuntimeState {
    policy: TenantQuotaPolicy,
    live_bytes: usize,
    live_handles: usize,
    deferred_bytes: usize,
    class_live_blocks: BTreeMap<SlabSizeClass, usize>,
    quota_rejections: u64,
}

impl TenantRuntimeState {
    fn new(policy: TenantQuotaPolicy) -> Self {
        Self {
            policy,
            live_bytes: 0,
            live_handles: 0,
            deferred_bytes: 0,
            class_live_blocks: SlabSizeClass::all().into_iter().map(|c| (c, 0)).collect(),
            quota_rejections: 0,
        }
    }

    fn snapshot(&self) -> TenantUsageSnapshot {
        TenantUsageSnapshot {
            tenant_id: self.policy.tenant_id,
            label: self.policy.label.clone(),
            kind: self.policy.kind,
            priority: self.policy.priority,
            live_bytes: self.live_bytes,
            max_live_bytes: self.policy.max_live_bytes,
            live_handles: self.live_handles,
            max_live_handles: self.policy.max_live_handles,
            deferred_bytes: self.deferred_bytes,
            max_deferred_bytes: self.policy.max_deferred_bytes,
            quota_rejections: self.quota_rejections,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClassTelemetry {
    pub class: SlabSizeClass,
    pub block_bytes: usize,
    pub total_blocks: usize,
    pub free_blocks: usize,
    pub leased_blocks: usize,
    pub deferred_blocks: usize,
    pub peak_occupied_blocks: usize,
    pub live_requested_bytes: usize,
    pub live_allocated_slab_bytes: usize,
    pub internal_fragmentation_permille: u16,
    pub utilization_permille: u16,
    pub soft_watermark_breaches: u64,
    pub emergency_reserve_hits: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenantUsageSnapshot {
    pub tenant_id: TenantId,
    pub label: String,
    pub kind: TenantKind,
    pub priority: TenantPriority,
    pub live_bytes: usize,
    pub max_live_bytes: usize,
    pub live_handles: usize,
    pub max_live_handles: usize,
    pub deferred_bytes: usize,
    pub max_deferred_bytes: usize,
    pub quota_rejections: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArenaTelemetrySnapshot {
    pub current_epoch: AudioEpoch,
    pub total_preallocated_bytes: usize,
    pub live_requested_bytes: usize,
    pub live_allocated_slab_bytes: usize,
    pub overall_internal_fragmentation_permille: u16,
    pub overall_utilization_permille: u16,
    pub rt_heap_allocations_detected: u64,
    pub class_stats: BTreeMap<SlabSizeClass, ClassTelemetry>,
    pub tenant_stats: BTreeMap<TenantId, TenantUsageSnapshot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EpochReclaimSummary {
    pub new_epoch: AudioEpoch,
    pub reclaimed_blocks: usize,
    pub reclaimed_bytes: usize,
    pub remaining_deferred: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TenantLeakEntry {
    pub tenant_id: TenantId,
    pub label: String,
    pub leaked_handle_count: usize,
    pub leaked_slab_bytes: usize,
    pub oldest_epoch_age: u64,
    pub classes_involved: BTreeSet<SlabSizeClass>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeakAuditReport {
    pub inspected_epoch: AudioEpoch,
    pub age_threshold_epochs: u64,
    pub total_leaked_handles: usize,
    pub total_leaked_slab_bytes: usize,
    pub remaining_deferred_handles: usize,
    pub entries: Vec<TenantLeakEntry>,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct RealtimeMemoryArena {
    config: ArenaSpecConfig,
    current_epoch: AudioEpoch,
    rt_callback_active: bool,
    pools: BTreeMap<SlabSizeClass, SlabClassPool>,
    tenants: BTreeMap<TenantId, TenantRuntimeState>,
    deferred_queue: VecDeque<DeferredEntry>,
    audit_log: VecDeque<AuditFinding>,
    audit_total: u64,
    rt_heap_allocations_detected: u64,
}

impl RealtimeMemoryArena {
    pub fn new(config: ArenaSpecConfig) -> Result<Self, ArenaError> {
        config.validate()?;
        let pools = config
            .class_policies
            .iter()
            .map(|(c, p)| (*c, SlabClassPool::new(*c, *p)))
            .collect();
        let (qcap, acap) = (
            config.epoch_policy.queue_capacity,
            config.audit_log_capacity,
        );
        Ok(Self {
            config,
            current_epoch: AudioEpoch::zero(),
            rt_callback_active: false,
            pools,
            tenants: BTreeMap::new(),
            deferred_queue: VecDeque::with_capacity(qcap),
            audit_log: VecDeque::with_capacity(acap),
            audit_total: 0,
            rt_heap_allocations_detected: 0,
        })
    }

    pub fn is_rt_callback_active(&self) -> bool {
        self.rt_callback_active
    }

    fn audit(&mut self, sev: AuditSeverity, code: AuditCode, msg: String) {
        self.audit_total = self.audit_total.saturating_add(1);
        if self.audit_log.len() >= self.config.audit_log_capacity {
            let _ = self.audit_log.pop_front();
        }
        self.audit_log.push_back(AuditFinding {
            sequence: self.audit_total,
            epoch: self.current_epoch,
            severity: sev,
            code,
            message: msg,
        });
    }

    pub fn register_tenant(&mut self, policy: TenantQuotaPolicy) -> Result<(), ArenaError> {
        if self.rt_callback_active {
            let tid = policy.tenant_id;
            self.audit(
                AuditSeverity::Critical,
                AuditCode::RtControlPlaneMutationBlocked,
                format!("实时回调期间禁止注册 {}", tid),
            );
            return Err(ArenaError::ControlPlaneForbiddenInRtCallback(
                "注册新租户".into(),
            ));
        }
        policy.validate()?;
        if self.tenants.contains_key(&policy.tenant_id) {
            return Err(ArenaError::DuplicateTenant(policy.tenant_id));
        }
        self.tenants
            .insert(policy.tenant_id, TenantRuntimeState::new(policy));
        Ok(())
    }

    pub fn enter_rt_callback(&mut self) -> Result<AudioEpoch, ArenaError> {
        if self.rt_callback_active {
            return Err(ArenaError::RtCallbackAlreadyActive);
        }
        self.rt_callback_active = true;
        Ok(self.current_epoch)
    }

    pub fn exit_rt_callback_and_advance_epoch(
        &mut self,
    ) -> Result<EpochReclaimSummary, ArenaError> {
        if !self.rt_callback_active {
            return Err(ArenaError::RtCallbackNotActive);
        }
        self.rt_callback_active = false;
        Ok(self.advance_epoch_and_reclaim())
    }

    pub fn lease(
        &mut self,
        tenant_id: TenantId,
        requested_bytes: usize,
        alignment: AlignmentSpec,
    ) -> Result<ArenaHandle, ArenaError> {
        let class = SlabSizeClass::select_for_request(requested_bytes, alignment)?;
        let block_bytes = class.block_bytes();
        if !self.pools.contains_key(&class) {
            return Err(ArenaError::SlabClassNotConfigured(class));
        }
        let allow_emergency = match self.check_tenant_quota(tenant_id, class, block_bytes) {
            Ok(flag) => flag,
            Err(err) => {
                if let Some(t) = self.tenants.get_mut(&tenant_id) {
                    t.quota_rejections = t.quota_rejections.saturating_add(1);
                }
                return Err(err);
            }
        };

        let (mut soft_hit, mut emg_hit) = (false, false);
        let (slot_index, slot_generation) = {
            let pool = self
                .pools
                .get_mut(&class)
                .ok_or(ArenaError::SlabClassNotConfigured(class))?;
            let occ = pool.occupied_blocks();
            let hard = pool.policy.hard_threshold_blocks();
            if pool.free_stack.len() == 0 {
                return Err(ArenaError::SlabPoolExhausted(class, occ, pool.slots.len()));
            }
            if occ >= hard {
                return Err(ArenaError::HardWatermarkReached(class, occ, hard));
            }
            if pool.free_stack.len() <= pool.policy.emergency_reserve_blocks {
                if !allow_emergency {
                    return Err(ArenaError::EmergencyReserveProtected(
                        class,
                        tenant_id,
                        pool.free_stack.len(),
                        pool.policy.emergency_reserve_blocks,
                    ));
                }
                emg_hit = true;
                pool.emergency_reserve_hits = pool.emergency_reserve_hits.saturating_add(1);
            }
            let Some(idx) = pool.free_stack.pop() else {
                return Err(ArenaError::SlabPoolExhausted(class, occ, pool.slots.len()));
            };
            let generation = {
                let slot = &mut pool.slots[idx as usize];
                slot.lifecycle = SlotLifecycle::Leased {
                    tenant_id,
                    requested_bytes,
                    acquired_epoch: self.current_epoch,
                };
                slot.slot_generation
            };
            pool.leased_blocks += 1;
            pool.live_requested_bytes = pool.live_requested_bytes.saturating_add(requested_bytes);
            let occ_after = pool.occupied_blocks();
            pool.peak_occupied_blocks = pool.peak_occupied_blocks.max(occ_after);
            if occ_after >= pool.policy.soft_threshold_blocks() {
                pool.soft_watermark_breaches = pool.soft_watermark_breaches.saturating_add(1);
                soft_hit = true;
            }
            (idx, generation)
        };

        if let Some(t) = self.tenants.get_mut(&tenant_id) {
            t.live_bytes = t.live_bytes.saturating_add(block_bytes);
            t.live_handles += 1;
            if let Some(c) = t.class_live_blocks.get_mut(&class) {
                *c += 1;
            }
        }
        if soft_hit {
            self.audit(
                AuditSeverity::Warning,
                AuditCode::SoftWatermarkCrossed,
                format!("{} 触及软高水位，租借方 {}", class, tenant_id),
            );
        }
        if emg_hit {
            self.audit(
                AuditSeverity::Warning,
                AuditCode::EmergencyReserveUsed,
                format!(
                    "特权 {} 动用 {} 紧急预留块 #{}",
                    tenant_id, class, slot_index
                ),
            );
        }
        Ok(ArenaHandle {
            class,
            slot_index,
            slot_generation,
            tenant_id,
            requested_bytes,
            alignment_bytes: alignment.bytes(),
            acquired_epoch: self.current_epoch,
        })
    }

    fn check_tenant_quota(
        &self,
        tid: TenantId,
        c: SlabSizeClass,
        block_bytes: usize,
    ) -> Result<bool, ArenaError> {
        let t = self
            .tenants
            .get(&tid)
            .ok_or(ArenaError::UnknownTenant(tid))?;
        if t.live_handles >= t.policy.max_live_handles {
            return Err(ArenaError::TenantLiveHandlesQuotaExceeded(
                tid,
                t.live_handles,
                t.policy.max_live_handles,
            ));
        }
        if t.live_bytes.saturating_add(block_bytes) > t.policy.max_live_bytes {
            return Err(ArenaError::TenantLiveBytesQuotaExceeded(
                tid,
                t.live_bytes,
                block_bytes,
                t.policy.max_live_bytes,
            ));
        }
        if let Some(&cap) = t.policy.per_class_max_blocks.get(&c) {
            let cur = t.class_live_blocks.get(&c).copied().unwrap_or(0);
            if cur >= cap {
                return Err(ArenaError::TenantClassBlockCapExceeded(tid, c, cur, cap));
            }
        }
        Ok(t.policy.allow_emergency_reserve)
    }

    fn inspect_active_slot(&mut self, h: ArenaHandle) -> Result<(TenantId, usize), ArenaError> {
        let (cap, slot) = {
            let p = self
                .pools
                .get(&h.class)
                .ok_or(ArenaError::SlabClassNotConfigured(h.class))?;
            (p.slots.len(), p.slots.get(h.slot_index as usize).copied())
        };
        let Some(slot) = slot else {
            self.audit(
                AuditSeverity::Critical,
                AuditCode::OutOfBoundsSlot,
                format!("{} 槽位 #{} 越界", h.class, h.slot_index),
            );
            return Err(ArenaError::OutOfBoundsHandle(h.class, h.slot_index, cap));
        };
        if slot.slot_generation != h.slot_generation {
            self.audit(
                AuditSeverity::Critical,
                AuditCode::StaleGenerationHandle,
                format!("{} 槽位 #{} 代数失效", h.class, h.slot_index),
            );
            return Err(ArenaError::StaleHandleGeneration(
                h.class,
                h.slot_index,
                slot.slot_generation,
                h.slot_generation,
            ));
        }
        match slot.lifecycle {
            SlotLifecycle::Leased {
                tenant_id,
                requested_bytes,
                ..
            } => {
                if tenant_id != h.tenant_id {
                    self.audit(
                        AuditSeverity::Critical,
                        AuditCode::CrossTenantRelease,
                        format!("{} #{} 跨租户越权", h.class, h.slot_index),
                    );
                    return Err(ArenaError::TenantOwnershipMismatch(
                        tenant_id,
                        h.tenant_id,
                        h.class,
                        h.slot_index,
                    ));
                }
                Ok((tenant_id, requested_bytes))
            }
            SlotLifecycle::Free | SlotLifecycle::DeferredReclaim => {
                let def = matches!(slot.lifecycle, SlotLifecycle::DeferredReclaim);
                self.audit(
                    AuditSeverity::Critical,
                    AuditCode::DoubleFreeDetected,
                    format!("{} #{} 重复释放拦截", h.class, h.slot_index),
                );
                Err(ArenaError::DoubleFree(h.class, h.slot_index, def))
            }
        }
    }

    pub fn validate_access_range(
        &mut self,
        handle: ArenaHandle,
        offset: usize,
        length: usize,
    ) -> Result<(), ArenaError> {
        let (_, valid) = self.inspect_active_slot(handle)?;
        if !offset.checked_add(length).is_some_and(|end| end <= valid) {
            self.audit(
                AuditSeverity::Critical,
                AuditCode::OutOfBoundsSliceAccess,
                format!("{} #{} 越界访问拦截", handle.class, handle.slot_index),
            );
            return Err(ArenaError::OutOfBoundsAccess(
                handle.class,
                handle.slot_index,
                offset,
                length,
                valid,
            ));
        }
        Ok(())
    }

    pub fn retire(&mut self, handle: ArenaHandle) -> Result<AudioEpoch, ArenaError> {
        let (owner, req_bytes) = self.inspect_active_slot(handle)?;
        let block_bytes = handle.class.block_bytes();
        let def_err = {
            let t = self
                .tenants
                .get(&owner)
                .ok_or(ArenaError::UnknownTenant(owner))?;
            if t.deferred_bytes.saturating_add(block_bytes) > t.policy.max_deferred_bytes {
                Some(ArenaError::TenantDeferredBytesQuotaExceeded(
                    owner,
                    t.deferred_bytes,
                    block_bytes,
                    t.policy.max_deferred_bytes,
                ))
            } else {
                None
            }
        };
        if let Some(err) = def_err {
            if let Some(t) = self.tenants.get_mut(&owner) {
                t.quota_rejections = t.quota_rejections.saturating_add(1);
            }
            return Err(err);
        }
        let qcap = self.config.epoch_policy.queue_capacity;
        if self.deferred_queue.len() >= qcap {
            self.audit(
                AuditSeverity::Critical,
                AuditCode::DeferredQueueSaturated,
                format!(
                    "延迟回收队列饱和，拒绝退役 {} #{}",
                    handle.class, handle.slot_index
                ),
            );
            return Err(ArenaError::DeferredQueueFull(qcap));
        }
        let target_epoch = self
            .current_epoch
            .saturating_add(self.config.epoch_policy.grace_epochs);
        self.deferred_queue.push_back(DeferredEntry {
            class: handle.class,
            slot_index: handle.slot_index,
            slot_generation: handle.slot_generation,
            tenant_id: owner,
            target_reclaim_epoch: target_epoch,
        });

        if let Some(pool) = self.pools.get_mut(&handle.class) {
            pool.slots[handle.slot_index as usize].lifecycle = SlotLifecycle::DeferredReclaim;
            pool.leased_blocks = pool.leased_blocks.saturating_sub(1);
            pool.deferred_blocks += 1;
            pool.live_requested_bytes = pool.live_requested_bytes.saturating_sub(req_bytes);
        }
        if let Some(t) = self.tenants.get_mut(&owner) {
            t.live_bytes = t.live_bytes.saturating_sub(block_bytes);
            t.live_handles = t.live_handles.saturating_sub(1);
            t.deferred_bytes = t.deferred_bytes.saturating_add(block_bytes);
            if let Some(c) = t.class_live_blocks.get_mut(&handle.class) {
                *c = c.saturating_sub(1);
            }
        }
        Ok(target_epoch)
    }

    pub fn advance_epoch_and_reclaim(&mut self) -> EpochReclaimSummary {
        self.current_epoch = self.current_epoch.saturating_add(1);
        let budget = self.config.epoch_policy.max_reclaim_per_tick;
        let (mut reclaimed_blocks, mut reclaimed_bytes) = (0usize, 0usize);
        while reclaimed_blocks < budget {
            let Some(next) = self.deferred_queue.front().copied() else {
                break;
            };
            if next.target_reclaim_epoch > self.current_epoch {
                break;
            }
            let Some(entry) = self.deferred_queue.pop_front() else {
                break;
            };
            let block_bytes = entry.class.block_bytes();
            let mut freed = false;
            if let Some(pool) = self.pools.get_mut(&entry.class) {
                let idx = entry.slot_index as usize;
                if idx < pool.slots.len()
                    && pool.slots[idx].slot_generation == entry.slot_generation
                {
                    pool.slots[idx].slot_generation =
                        pool.slots[idx].slot_generation.saturating_add(1);
                    pool.slots[idx].lifecycle = SlotLifecycle::Free;
                    pool.deferred_blocks = pool.deferred_blocks.saturating_sub(1);
                    pool.free_stack.push(entry.slot_index);
                    freed = true;
                }
            }
            if freed {
                if let Some(t) = self.tenants.get_mut(&entry.tenant_id) {
                    t.deferred_bytes = t.deferred_bytes.saturating_sub(block_bytes);
                }
                reclaimed_blocks += 1;
                reclaimed_bytes = reclaimed_bytes.saturating_add(block_bytes);
            }
        }
        EpochReclaimSummary {
            new_epoch: self.current_epoch,
            reclaimed_blocks,
            reclaimed_bytes,
            remaining_deferred: self.deferred_queue.len(),
        }
    }

    pub fn audit_leaks(&mut self, custom_age_threshold: Option<u64>) -> LeakAuditReport {
        let threshold = custom_age_threshold.unwrap_or(self.config.leak_age_threshold_epochs);
        let mut grouped: BTreeMap<TenantId, (usize, usize, u64, BTreeSet<SlabSizeClass>)> =
            BTreeMap::new();
        let (mut total_handles, mut total_bytes) = (0usize, 0usize);
        for (class, pool) in &self.pools {
            let b = class.block_bytes();
            for slot in &pool.slots {
                if let SlotLifecycle::Leased {
                    tenant_id,
                    acquired_epoch,
                    ..
                } = slot.lifecycle
                {
                    let age = self.current_epoch.saturating_sub(acquired_epoch);
                    if age >= threshold {
                        total_handles += 1;
                        total_bytes = total_bytes.saturating_add(b);
                        let item = grouped
                            .entry(tenant_id)
                            .or_insert_with(|| (0, 0, 0, BTreeSet::new()));
                        item.0 += 1;
                        item.1 = item.1.saturating_add(b);
                        item.2 = item.2.max(age);
                        item.3.insert(*class);
                    }
                }
            }
        }
        let mut entries = Vec::with_capacity(grouped.len());
        for (tid, (count, bytes, oldest, classes)) in grouped {
            let label = self
                .tenants
                .get(&tid)
                .map(|t| t.policy.label.clone())
                .unwrap_or_else(|| "未知租户".into());
            self.audit(
                AuditSeverity::Warning,
                AuditCode::LeakSuspected,
                format!("{}（{}）疑似泄露 {} 句柄", tid, label, count),
            );
            entries.push(TenantLeakEntry {
                tenant_id: tid,
                label,
                leaked_handle_count: count,
                leaked_slab_bytes: bytes,
                oldest_epoch_age: oldest,
                classes_involved: classes,
            });
        }
        let rem = self.deferred_queue.len();
        let summary_zh = if total_handles == 0 && rem == 0 {
            format!(
                "{} 泄露审计通过：无滞留句柄且延迟队列已清空",
                self.current_epoch
            )
        } else {
            format!(
                "{} 泄露审计发现：{} 个租户存在 {} 个疑似泄露句柄（{} 字节），待回收 {} 个",
                self.current_epoch,
                entries.len(),
                total_handles,
                total_bytes,
                rem
            )
        };
        LeakAuditReport {
            inspected_epoch: self.current_epoch,
            age_threshold_epochs: threshold,
            total_leaked_handles: total_handles,
            total_leaked_slab_bytes: total_bytes,
            remaining_deferred_handles: rem,
            entries,
            summary_zh,
        }
    }

    pub fn audit_shutdown_cleanliness(&mut self) -> LeakAuditReport {
        self.audit_leaks(Some(0))
    }

    pub fn audit_findings(&self) -> Vec<AuditFinding> {
        self.audit_log.iter().cloned().collect()
    }

    pub fn telemetry(&self) -> ArenaTelemetrySnapshot {
        let mut class_stats = BTreeMap::new();
        let (mut live_req, mut live_slab, mut total_blk, mut occ_blk) =
            (0usize, 0usize, 0usize, 0usize);
        for (class, pool) in &self.pools {
            let st = pool.telemetry();
            live_req = live_req.saturating_add(st.live_requested_bytes);
            live_slab = live_slab.saturating_add(st.live_allocated_slab_bytes);
            total_blk = total_blk.saturating_add(st.total_blocks);
            occ_blk = occ_blk.saturating_add(st.leased_blocks + st.deferred_blocks);
            class_stats.insert(*class, st);
        }
        ArenaTelemetrySnapshot {
            current_epoch: self.current_epoch,
            total_preallocated_bytes: self.config.total_preallocated_bytes(),
            live_requested_bytes: live_req,
            live_allocated_slab_bytes: live_slab,
            overall_internal_fragmentation_permille: permille_ratio(
                live_slab.saturating_sub(live_req),
                live_slab,
            ),
            overall_utilization_permille: permille_ratio(occ_blk, total_blk),
            rt_heap_allocations_detected: self.rt_heap_allocations_detected,
            class_stats,
            tenant_stats: self
                .tenants
                .iter()
                .map(|(id, st)| (*id, st.snapshot()))
                .collect(),
        }
    }

    pub fn format_diagnostic_report_zh(&self) -> String {
        let s = self.telemetry();
        let mut lines = vec![format!(
            "【实时音频内存竞技场诊断报告】当前={}，预分配={}字节，整体内部碎片率={}‰，池利用率={}‰，实时堆分配次数={}",
            s.current_epoch,
            s.total_preallocated_bytes,
            s.overall_internal_fragmentation_permille,
            s.overall_utilization_permille,
            s.rt_heap_allocations_detected
        )];
        for (c, st) in &s.class_stats {
            lines.push(format!(
                "分档 {}：空闲={}/{}，租借={}，待回收={}，峰值={}，碎片率={}‰",
                c,
                st.free_blocks,
                st.total_blocks,
                st.leased_blocks,
                st.deferred_blocks,
                st.peak_occupied_blocks,
                st.internal_fragmentation_permille
            ));
        }
        for (tid, ts) in &s.tenant_stats {
            lines.push(format!(
                "租户 {}（{}，{}，{}）：活跃={}/{}字节，句柄={}/{}，拒单={}次",
                tid,
                ts.label,
                ts.kind.display_name_zh(),
                ts.priority.display_name_zh(),
                ts.live_bytes,
                ts.max_live_bytes,
                ts.live_handles,
                ts.max_live_handles,
                ts.quota_rejections
            ));
        }
        lines.join("\n")
    }
}

#[cfg(test)]
mod tests;
