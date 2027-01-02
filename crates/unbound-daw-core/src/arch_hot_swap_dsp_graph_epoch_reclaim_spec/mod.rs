use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::FRAC_PI_2;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

#[cfg(test)]
mod tests;

const NO_VERSION_SENTINEL: u64 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GraphVersion(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EpochId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AudioReaderId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DspNodeId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HotSwapPhase {
    Idle,
    Compiling,
    Staged,
    Crossfading,
}

impl fmt::Display for HotSwapPhase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Idle => "空闲态",
            Self::Compiling => "后台编译中",
            Self::Staged => "已暂存待发布",
            Self::Crossfading => "交叉淡变切换中",
        };
        write!(f, "{label}")
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotSwapSpecError {
    InvalidGraphTopology(String),
    CyclicGraphDetected {
        node_id: DspNodeId,
    },
    InvalidStateTransition {
        current: HotSwapPhase,
        attempted: &'static str,
    },
    VersionMismatch {
        target: GraphVersion,
        candidate: GraphVersion,
    },
    SampleRateMismatch {
        active_hz: u32,
        candidate_hz: u32,
    },
    ReaderAlreadyRegistered(AudioReaderId),
    ReaderNotRegistered(AudioReaderId),
    ReaderSlotCapacityExceeded {
        capacity: usize,
    },
    ReaderAlreadyPinned(AudioReaderId),
    ReaderNotPinned(AudioReaderId),
    CrossfadeAlignmentViolation(String),
    CrossfadeNotActive,
    CrossfadeInProgress {
        outgoing: GraphVersion,
        incoming: GraphVersion,
    },
    GraphNotFound(GraphVersion),
    RollbackUnavailable,
    InvalidConfiguration(String),
}

impl fmt::Display for HotSwapSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGraphTopology(detail) => {
                write!(f, "处理图拓扑无效：{detail}")
            }
            Self::CyclicGraphDetected { node_id } => {
                write!(f, "检测到处理图环路，冲突节点编号为 {}", node_id.0)
            }
            Self::InvalidStateTransition { current, attempted } => {
                write!(f, "非法状态迁移：当前处于{current}，无法执行{attempted}")
            }
            Self::VersionMismatch { target, candidate } => {
                write!(
                    f,
                    "处理图版本不匹配：目标版本为 {}，实际传入版本为 {}",
                    target.0, candidate.0
                )
            }
            Self::SampleRateMismatch {
                active_hz,
                candidate_hz,
            } => {
                write!(
                    f,
                    "采样率不一致：当前活动图为 {} 赫兹，候选图为 {} 赫兹",
                    active_hz, candidate_hz
                )
            }
            Self::ReaderAlreadyRegistered(reader_id) => {
                write!(f, "音频读取线程 {} 已注册，禁止重复注册", reader_id.0)
            }
            Self::ReaderNotRegistered(reader_id) => {
                write!(f, "音频读取线程 {} 尚未注册", reader_id.0)
            }
            Self::ReaderSlotCapacityExceeded { capacity } => {
                write!(f, "音频读取线程槽位已满，最大容量为 {capacity}")
            }
            Self::ReaderAlreadyPinned(reader_id) => {
                write!(f, "音频读取线程 {} 已处于世代钉住状态", reader_id.0)
            }
            Self::ReaderNotPinned(reader_id) => {
                write!(f, "音频读取线程 {} 当前未钉住任何世代", reader_id.0)
            }
            Self::CrossfadeAlignmentViolation(detail) => {
                write!(f, "交叉淡变窗口对齐校验失败：{detail}")
            }
            Self::CrossfadeNotActive => {
                write!(f, "当前没有正在进行的交叉淡变会话")
            }
            Self::CrossfadeInProgress { outgoing, incoming } => {
                write!(
                    f,
                    "交叉淡变尚未结束：旧版本 {} 正在过渡至新版本 {}",
                    outgoing.0, incoming.0
                )
            }
            Self::GraphNotFound(version) => {
                write!(f, "未找到版本号为 {} 的活动处理图", version.0)
            }
            Self::RollbackUnavailable => {
                write!(f, "缺少可回滚的上一稳定处理图版本")
            }
            Self::InvalidConfiguration(detail) => {
                write!(f, "热切换引擎配置参数无效：{detail}")
            }
        }
    }
}

impl Error for HotSwapSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DspNodeKind {
    AudioInput,
    AudioOutput,
    Gain,
    Filter,
    Delay,
    Dynamics,
    Mixer,
    BusSend,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DspNodeSpec {
    pub id: DspNodeId,
    pub kind: DspNodeKind,
    pub latency_samples: u32,
    pub memory_bytes: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DspEdgeSpec {
    pub from: DspNodeId,
    pub to: DspNodeId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DspGraphBlueprint {
    pub sample_rate_hz: u32,
    pub max_block_size: u32,
    pub nodes: Vec<DspNodeSpec>,
    pub edges: Vec<DspEdgeSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompiledDspGraph {
    pub version: GraphVersion,
    pub sample_rate_hz: u32,
    pub max_block_size: u32,
    pub execution_order: Vec<DspNodeId>,
    pub total_latency_samples: u32,
    pub memory_bytes: usize,
    pub node_count: usize,
}

pub fn compile_blueprint(
    version: GraphVersion,
    blueprint: &DspGraphBlueprint,
) -> Result<CompiledDspGraph, HotSwapSpecError> {
    if version.0 == NO_VERSION_SENTINEL {
        return Err(HotSwapSpecError::InvalidGraphTopology(
            "处理图版本号必须大于零".to_string(),
        ));
    }
    if blueprint.sample_rate_hz == 0 {
        return Err(HotSwapSpecError::InvalidGraphTopology(
            "采样率必须大于零".to_string(),
        ));
    }
    if blueprint.max_block_size == 0 {
        return Err(HotSwapSpecError::InvalidGraphTopology(
            "最大音频块长度必须大于零".to_string(),
        ));
    }
    if blueprint.nodes.is_empty() {
        return Err(HotSwapSpecError::InvalidGraphTopology(
            "处理图节点列表不能为空".to_string(),
        ));
    }

    let mut node_map: BTreeMap<DspNodeId, &DspNodeSpec> = BTreeMap::new();
    let mut total_memory_bytes: usize = 0;
    for node in &blueprint.nodes {
        if node_map.insert(node.id, node).is_some() {
            return Err(HotSwapSpecError::InvalidGraphTopology(format!(
                "存在重复节点编号 {}",
                node.id.0
            )));
        }
        total_memory_bytes = total_memory_bytes.saturating_add(node.memory_bytes);
    }

    let mut in_degree: BTreeMap<DspNodeId, usize> = BTreeMap::new();
    let mut adjacency: BTreeMap<DspNodeId, BTreeSet<DspNodeId>> = BTreeMap::new();
    for id in node_map.keys() {
        in_degree.insert(*id, 0);
        adjacency.insert(*id, BTreeSet::new());
    }

    for edge in &blueprint.edges {
        if edge.from == edge.to {
            return Err(HotSwapSpecError::CyclicGraphDetected { node_id: edge.from });
        }
        if !node_map.contains_key(&edge.from) {
            return Err(HotSwapSpecError::InvalidGraphTopology(format!(
                "连接起点节点 {} 不存在",
                edge.from.0
            )));
        }
        if !node_map.contains_key(&edge.to) {
            return Err(HotSwapSpecError::InvalidGraphTopology(format!(
                "连接终点节点 {} 不存在",
                edge.to.0
            )));
        }
        if let Some(targets) = adjacency.get_mut(&edge.from) {
            if targets.insert(edge.to) {
                if let Some(deg) = in_degree.get_mut(&edge.to) {
                    *deg = deg.saturating_add(1);
                }
            }
        }
    }

    let mut ready: BTreeSet<DspNodeId> = BTreeSet::new();
    for (id, deg) in &in_degree {
        if *deg == 0 {
            ready.insert(*id);
        }
    }

    let mut execution_order: Vec<DspNodeId> = Vec::with_capacity(node_map.len());
    let mut cumulative_latency: BTreeMap<DspNodeId, u32> = BTreeMap::new();
    for (id, spec) in &node_map {
        cumulative_latency.insert(*id, spec.latency_samples);
    }

    while let Some(current) = ready.pop_first() {
        execution_order.push(current);
        let current_latency = cumulative_latency.get(&current).map_or(0, |val| *val);
        if let Some(neighbors) = adjacency.get(&current) {
            for next in neighbors {
                let next_own = node_map.get(next).map_or(0, |spec| spec.latency_samples);
                let candidate_latency = current_latency.saturating_add(next_own);
                if let Some(existing) = cumulative_latency.get_mut(next) {
                    if candidate_latency > *existing {
                        *existing = candidate_latency;
                    }
                }
                if let Some(deg) = in_degree.get_mut(next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.insert(*next);
                    }
                }
            }
        }
    }

    if execution_order.len() != node_map.len() {
        let cycle_node = in_degree
            .iter()
            .find(|(_, deg)| **deg > 0)
            .map_or(DspNodeId(0), |(id, _)| *id);
        return Err(HotSwapSpecError::CyclicGraphDetected {
            node_id: cycle_node,
        });
    }

    let mut total_latency_samples: u32 = 0;
    for latency in cumulative_latency.values() {
        if *latency > total_latency_samples {
            total_latency_samples = *latency;
        }
    }

    Ok(CompiledDspGraph {
        version,
        sample_rate_hz: blueprint.sample_rate_hz,
        max_block_size: blueprint.max_block_size,
        execution_order,
        total_latency_samples,
        memory_bytes: total_memory_bytes,
        node_count: node_map.len(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CrossfadeCurve {
    Linear,
    EqualPowerCosine,
    Smoothstep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentPolicy {
    BlockBoundaryAligned,
    SampleExact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CrossfadeWindowSpec {
    pub window_samples: u32,
    pub sample_rate_hz: u32,
    pub block_size_samples: u32,
    pub start_sample_offset: u64,
    pub curve: CrossfadeCurve,
    pub alignment_policy: AlignmentPolicy,
    pub max_latency_delta_samples: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfadeGains {
    pub outgoing_gain: f64,
    pub incoming_gain: f64,
    pub normalized_progress: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeAlignmentReport {
    pub is_block_aligned: bool,
    pub total_blocks: u32,
    pub duration_micros: u64,
    pub latency_delta_samples: u32,
}

pub fn validate_crossfade_alignment(
    spec: &CrossfadeWindowSpec,
    outgoing: &CompiledDspGraph,
    incoming: &CompiledDspGraph,
) -> Result<CrossfadeAlignmentReport, HotSwapSpecError> {
    if spec.window_samples == 0 {
        return Err(HotSwapSpecError::CrossfadeAlignmentViolation(
            "交叉淡变窗口采样点数必须大于零".to_string(),
        ));
    }
    if spec.sample_rate_hz == 0 {
        return Err(HotSwapSpecError::CrossfadeAlignmentViolation(
            "交叉淡变采样率必须大于零".to_string(),
        ));
    }
    if spec.block_size_samples == 0 {
        return Err(HotSwapSpecError::CrossfadeAlignmentViolation(
            "音频块大小必须大于零".to_string(),
        ));
    }
    if outgoing.sample_rate_hz != spec.sample_rate_hz
        || incoming.sample_rate_hz != spec.sample_rate_hz
    {
        return Err(HotSwapSpecError::CrossfadeAlignmentViolation(format!(
            "窗口采样率 {} 与新旧处理图采样率（{} / {}）不匹配",
            spec.sample_rate_hz, outgoing.sample_rate_hz, incoming.sample_rate_hz
        )));
    }
    if spec.block_size_samples > outgoing.max_block_size
        || spec.block_size_samples > incoming.max_block_size
    {
        return Err(HotSwapSpecError::CrossfadeAlignmentViolation(format!(
            "交叉淡变块大小 {} 超出处理图最大块上限（{} / {}）",
            spec.block_size_samples, outgoing.max_block_size, incoming.max_block_size
        )));
    }

    let start_aligned = spec.start_sample_offset % u64::from(spec.block_size_samples) == 0;
    let window_aligned = spec.window_samples % spec.block_size_samples == 0;
    let is_block_aligned = start_aligned && window_aligned;

    if spec.alignment_policy == AlignmentPolicy::BlockBoundaryAligned && !is_block_aligned {
        return Err(HotSwapSpecError::CrossfadeAlignmentViolation(format!(
            "块边界对齐策略要求起始偏移 {} 与窗口长度 {} 均为块大小 {} 的整数倍",
            spec.start_sample_offset, spec.window_samples, spec.block_size_samples
        )));
    }

    let latency_delta_samples = outgoing
        .total_latency_samples
        .abs_diff(incoming.total_latency_samples);
    if latency_delta_samples > spec.max_latency_delta_samples {
        return Err(HotSwapSpecError::CrossfadeAlignmentViolation(format!(
            "新旧处理图延迟差 {} 采样点超出允许阈值 {}",
            latency_delta_samples, spec.max_latency_delta_samples
        )));
    }

    let total_blocks = spec.window_samples.div_ceil(spec.block_size_samples);
    let duration_micros =
        u64::from(spec.window_samples).saturating_mul(1_000_000) / u64::from(spec.sample_rate_hz);

    Ok(CrossfadeAlignmentReport {
        is_block_aligned,
        total_blocks,
        duration_micros,
        latency_delta_samples,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossfadeSession {
    outgoing_version: GraphVersion,
    incoming_version: GraphVersion,
    spec: CrossfadeWindowSpec,
    elapsed_samples: u32,
    completed: bool,
}

impl CrossfadeSession {
    pub fn outgoing_version(&self) -> GraphVersion {
        self.outgoing_version
    }

    pub fn incoming_version(&self) -> GraphVersion {
        self.incoming_version
    }

    pub fn elapsed_samples(&self) -> u32 {
        self.elapsed_samples
    }

    pub fn is_completed(&self) -> bool {
        self.completed
    }

    pub fn evaluate_gains(&self) -> CrossfadeGains {
        let raw_t = f64::from(self.elapsed_samples) / f64::from(self.spec.window_samples);
        let t = raw_t.clamp(0.0, 1.0);
        let (outgoing_gain, incoming_gain) = match self.spec.curve {
            CrossfadeCurve::Linear => (1.0 - t, t),
            CrossfadeCurve::EqualPowerCosine => {
                let angle = t * FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            CrossfadeCurve::Smoothstep => {
                let s = t * t * (3.0 - 2.0 * t);
                (1.0 - s, s)
            }
        };
        CrossfadeGains {
            outgoing_gain,
            incoming_gain,
            normalized_progress: t,
        }
    }

    pub fn advance_block(
        &mut self,
        block_samples: u32,
    ) -> Result<CrossfadeGains, HotSwapSpecError> {
        if self.completed {
            return Err(HotSwapSpecError::CrossfadeNotActive);
        }
        if block_samples == 0 {
            return Err(HotSwapSpecError::CrossfadeAlignmentViolation(
                "推进交叉淡变的块长度必须大于零".to_string(),
            ));
        }
        if self.spec.alignment_policy == AlignmentPolicy::BlockBoundaryAligned
            && block_samples != self.spec.block_size_samples
        {
            return Err(HotSwapSpecError::CrossfadeAlignmentViolation(format!(
                "块边界对齐模式下每步推进长度必须等于 {}，当前传入 {}",
                self.spec.block_size_samples, block_samples
            )));
        }
        self.elapsed_samples = self
            .elapsed_samples
            .saturating_add(block_samples)
            .min(self.spec.window_samples);
        if self.elapsed_samples >= self.spec.window_samples {
            self.completed = true;
        }
        Ok(self.evaluate_gains())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetireReason {
    ReplacedByPublish,
    CrossfadeCompleted,
    RolledBack,
    StagingDiscarded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReclaimDisposition {
    PendingGracePeriod,
    HeldByCrossfade,
    EligibleForReclaim,
    Reclaimed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetiredGraphRecord {
    pub version: GraphVersion,
    pub retired_at_epoch: EpochId,
    pub memory_bytes: usize,
    pub node_count: usize,
    pub reason: RetireReason,
    pub disposition: ReclaimDisposition,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReclaimAuditReport {
    pub global_epoch: EpochId,
    pub min_pinned_epoch: Option<EpochId>,
    pub active_reader_count: usize,
    pub reclaimed_versions: Vec<GraphVersion>,
    pub reclaimed_bytes: usize,
    pub pending_versions: Vec<GraphVersion>,
    pub held_by_crossfade_versions: Vec<GraphVersion>,
    pub blocking_readers: Vec<AudioReaderId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveGraphSnapshot {
    pub active_version: GraphVersion,
    pub observed_epoch: EpochId,
    pub crossfade_outgoing: Option<GraphVersion>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HotSwapConfig {
    pub grace_period_epochs: u64,
    pub max_readers: usize,
    pub retire_high_watermark_bytes: usize,
}

impl HotSwapConfig {
    pub fn validate(&self) -> Result<(), HotSwapSpecError> {
        if self.grace_period_epochs == 0 {
            return Err(HotSwapSpecError::InvalidConfiguration(
                "宽限期世代数必须大于零".to_string(),
            ));
        }
        if self.max_readers == 0 {
            return Err(HotSwapSpecError::InvalidConfiguration(
                "最大音频读取线程槽位数必须大于零".to_string(),
            ));
        }
        if self.retire_high_watermark_bytes == 0 {
            return Err(HotSwapSpecError::InvalidConfiguration(
                "延迟回收高水位字节阈值必须大于零".to_string(),
            ));
        }
        Ok(())
    }
}

struct AtomicReaderSlot {
    occupied: AtomicBool,
    reader_id: AtomicU64,
    pinned: AtomicBool,
    pinned_epoch: AtomicU64,
}

impl AtomicReaderSlot {
    fn new() -> Self {
        Self {
            occupied: AtomicBool::new(false),
            reader_id: AtomicU64::new(0),
            pinned: AtomicBool::new(false),
            pinned_epoch: AtomicU64::new(0),
        }
    }
}

pub struct LockFreePublishSlot {
    active_version: AtomicU64,
    global_epoch: AtomicU64,
    crossfade_outgoing_version: AtomicU64,
    reader_slots: Vec<AtomicReaderSlot>,
}

impl LockFreePublishSlot {
    fn new(initial_version: GraphVersion, max_readers: usize) -> Self {
        let mut reader_slots = Vec::with_capacity(max_readers);
        for _ in 0..max_readers {
            reader_slots.push(AtomicReaderSlot::new());
        }
        Self {
            active_version: AtomicU64::new(initial_version.0),
            global_epoch: AtomicU64::new(1),
            crossfade_outgoing_version: AtomicU64::new(NO_VERSION_SENTINEL),
            reader_slots,
        }
    }

    fn find_slot_index(&self, reader_id: AudioReaderId) -> Option<usize> {
        let target = u64::from(reader_id.0);
        for (idx, slot) in self.reader_slots.iter().enumerate() {
            if slot.occupied.load(Ordering::Acquire)
                && slot.reader_id.load(Ordering::Acquire) == target
            {
                return Some(idx);
            }
        }
        None
    }

    pub fn pin_and_read_active(
        &self,
        reader_id: AudioReaderId,
    ) -> Result<ActiveGraphSnapshot, HotSwapSpecError> {
        let idx = match self.find_slot_index(reader_id) {
            Some(found) => found,
            None => return Err(HotSwapSpecError::ReaderNotRegistered(reader_id)),
        };
        let slot = &self.reader_slots[idx];
        if slot.pinned.load(Ordering::Acquire) {
            return Err(HotSwapSpecError::ReaderAlreadyPinned(reader_id));
        }

        let observed_epoch = self.global_epoch.load(Ordering::Acquire);
        slot.pinned_epoch.store(observed_epoch, Ordering::Release);
        slot.pinned.store(true, Ordering::SeqCst);

        let recheck_epoch = self.global_epoch.load(Ordering::SeqCst);
        if recheck_epoch != observed_epoch {
            slot.pinned_epoch.store(recheck_epoch, Ordering::SeqCst);
        }

        let active_version = GraphVersion(self.active_version.load(Ordering::Acquire));
        let raw_outgoing = self.crossfade_outgoing_version.load(Ordering::Acquire);
        let crossfade_outgoing = if raw_outgoing == NO_VERSION_SENTINEL {
            None
        } else {
            Some(GraphVersion(raw_outgoing))
        };

        Ok(ActiveGraphSnapshot {
            active_version,
            observed_epoch: EpochId(recheck_epoch),
            crossfade_outgoing,
        })
    }

    pub fn unpin(&self, reader_id: AudioReaderId) -> Result<(), HotSwapSpecError> {
        let idx = match self.find_slot_index(reader_id) {
            Some(found) => found,
            None => return Err(HotSwapSpecError::ReaderNotRegistered(reader_id)),
        };
        let slot = &self.reader_slots[idx];
        if !slot.pinned.load(Ordering::Acquire) {
            return Err(HotSwapSpecError::ReaderNotPinned(reader_id));
        }
        slot.pinned.store(false, Ordering::Release);
        Ok(())
    }

    pub fn read_active_version_relaxed(&self) -> GraphVersion {
        GraphVersion(self.active_version.load(Ordering::Acquire))
    }

    pub fn read_global_epoch(&self) -> EpochId {
        EpochId(self.global_epoch.load(Ordering::Acquire))
    }

    fn collect_pinned_readers(&self) -> BTreeMap<AudioReaderId, EpochId> {
        let mut pinned = BTreeMap::new();
        for slot in &self.reader_slots {
            if slot.occupied.load(Ordering::Acquire) && slot.pinned.load(Ordering::SeqCst) {
                let raw_id = slot.reader_id.load(Ordering::Acquire);
                let epoch = slot.pinned_epoch.load(Ordering::Acquire);
                pinned.insert(AudioReaderId(raw_id as u32), EpochId(epoch));
            }
        }
        pinned
    }
}

#[derive(Clone)]
pub struct AudioThreadReaderHandle {
    slot: Arc<LockFreePublishSlot>,
}

impl AudioThreadReaderHandle {
    pub fn pin_and_read_active(
        &self,
        reader_id: AudioReaderId,
    ) -> Result<ActiveGraphSnapshot, HotSwapSpecError> {
        self.slot.pin_and_read_active(reader_id)
    }

    pub fn unpin(&self, reader_id: AudioReaderId) -> Result<(), HotSwapSpecError> {
        self.slot.unpin(reader_id)
    }

    pub fn active_version(&self) -> GraphVersion {
        self.slot.read_active_version_relaxed()
    }

    pub fn global_epoch(&self) -> EpochId {
        self.slot.read_global_epoch()
    }
}

pub struct DspGraphHotSwapEngine {
    config: HotSwapConfig,
    phase: HotSwapPhase,
    publish_slot: Arc<LockFreePublishSlot>,
    reader_slots_by_id: BTreeMap<AudioReaderId, usize>,
    live_graphs: BTreeMap<GraphVersion, CompiledDspGraph>,
    active_version: GraphVersion,
    previous_settled_version: Option<GraphVersion>,
    pending_compile_version: Option<GraphVersion>,
    staged_graph: Option<CompiledDspGraph>,
    next_version_seq: u64,
    active_crossfade: Option<CrossfadeSession>,
    retire_list: BTreeMap<GraphVersion, RetiredGraphRecord>,
    reclaimed_history: BTreeMap<GraphVersion, RetiredGraphRecord>,
}

impl DspGraphHotSwapEngine {
    pub fn new(
        initial_blueprint: &DspGraphBlueprint,
        config: HotSwapConfig,
    ) -> Result<Self, HotSwapSpecError> {
        config.validate()?;
        let initial_version = GraphVersion(1);
        let compiled = compile_blueprint(initial_version, initial_blueprint)?;
        let publish_slot = Arc::new(LockFreePublishSlot::new(
            initial_version,
            config.max_readers,
        ));
        let mut live_graphs = BTreeMap::new();
        live_graphs.insert(initial_version, compiled);

        Ok(Self {
            config,
            phase: HotSwapPhase::Idle,
            publish_slot,
            reader_slots_by_id: BTreeMap::new(),
            live_graphs,
            active_version: initial_version,
            previous_settled_version: None,
            pending_compile_version: None,
            staged_graph: None,
            next_version_seq: 2,
            active_crossfade: None,
            retire_list: BTreeMap::new(),
            reclaimed_history: BTreeMap::new(),
        })
    }

    pub fn reader_handle(&self) -> AudioThreadReaderHandle {
        AudioThreadReaderHandle {
            slot: Arc::clone(&self.publish_slot),
        }
    }

    pub fn phase(&self) -> HotSwapPhase {
        self.phase
    }

    pub fn active_version(&self) -> GraphVersion {
        self.active_version
    }

    pub fn global_epoch(&self) -> EpochId {
        self.publish_slot.read_global_epoch()
    }

    pub fn live_graph_count(&self) -> usize {
        self.live_graphs.len()
    }

    pub fn retired_pending_count(&self) -> usize {
        self.retire_list.len()
    }

    pub fn reclaimed_count(&self) -> usize {
        self.reclaimed_history.len()
    }

    pub fn active_crossfade(&self) -> Option<&CrossfadeSession> {
        self.active_crossfade.as_ref()
    }

    pub fn register_audio_reader(
        &mut self,
        reader_id: AudioReaderId,
    ) -> Result<(), HotSwapSpecError> {
        if self.reader_slots_by_id.contains_key(&reader_id) {
            return Err(HotSwapSpecError::ReaderAlreadyRegistered(reader_id));
        }
        let free_idx = self
            .publish_slot
            .reader_slots
            .iter()
            .position(|slot| !slot.occupied.load(Ordering::Acquire));
        let idx = match free_idx {
            Some(pos) => pos,
            None => {
                return Err(HotSwapSpecError::ReaderSlotCapacityExceeded {
                    capacity: self.config.max_readers,
                });
            }
        };
        let slot = &self.publish_slot.reader_slots[idx];
        slot.reader_id
            .store(u64::from(reader_id.0), Ordering::Release);
        slot.pinned.store(false, Ordering::Release);
        slot.pinned_epoch.store(0, Ordering::Release);
        slot.occupied.store(true, Ordering::Release);
        self.reader_slots_by_id.insert(reader_id, idx);
        Ok(())
    }

    pub fn unregister_audio_reader(
        &mut self,
        reader_id: AudioReaderId,
    ) -> Result<(), HotSwapSpecError> {
        let idx = match self.reader_slots_by_id.get(&reader_id).copied() {
            Some(pos) => pos,
            None => return Err(HotSwapSpecError::ReaderNotRegistered(reader_id)),
        };
        let slot = &self.publish_slot.reader_slots[idx];
        if slot.pinned.load(Ordering::Acquire) {
            return Err(HotSwapSpecError::ReaderAlreadyPinned(reader_id));
        }
        slot.occupied.store(false, Ordering::Release);
        slot.reader_id.store(0, Ordering::Release);
        slot.pinned_epoch.store(0, Ordering::Release);
        self.reader_slots_by_id.remove(&reader_id);
        Ok(())
    }

    pub fn pin_audio_reader(
        &self,
        reader_id: AudioReaderId,
    ) -> Result<ActiveGraphSnapshot, HotSwapSpecError> {
        self.publish_slot.pin_and_read_active(reader_id)
    }

    pub fn unpin_audio_reader(&self, reader_id: AudioReaderId) -> Result<(), HotSwapSpecError> {
        self.publish_slot.unpin(reader_id)
    }

    pub fn begin_background_compile(&mut self) -> Result<GraphVersion, HotSwapSpecError> {
        if self.phase != HotSwapPhase::Idle {
            return Err(HotSwapSpecError::InvalidStateTransition {
                current: self.phase,
                attempted: "开始后台编译新处理图",
            });
        }
        let allocated = GraphVersion(self.next_version_seq);
        self.next_version_seq = self.next_version_seq.saturating_add(1);
        self.pending_compile_version = Some(allocated);
        self.phase = HotSwapPhase::Compiling;
        Ok(allocated)
    }

    pub fn stage_compiled_blueprint(
        &mut self,
        candidate_version: GraphVersion,
        blueprint: &DspGraphBlueprint,
    ) -> Result<CompiledDspGraph, HotSwapSpecError> {
        if self.phase != HotSwapPhase::Compiling {
            return Err(HotSwapSpecError::InvalidStateTransition {
                current: self.phase,
                attempted: "暂存后台编译结果",
            });
        }
        let target_version = match self.pending_compile_version {
            Some(ver) => ver,
            None => {
                return Err(HotSwapSpecError::InvalidStateTransition {
                    current: self.phase,
                    attempted: "暂存后台编译结果",
                });
            }
        };
        if candidate_version != target_version {
            return Err(HotSwapSpecError::VersionMismatch {
                target: target_version,
                candidate: candidate_version,
            });
        }

        let active_graph = match self.live_graphs.get(&self.active_version) {
            Some(graph) => graph,
            None => return Err(HotSwapSpecError::GraphNotFound(self.active_version)),
        };
        if blueprint.sample_rate_hz != active_graph.sample_rate_hz {
            return Err(HotSwapSpecError::SampleRateMismatch {
                active_hz: active_graph.sample_rate_hz,
                candidate_hz: blueprint.sample_rate_hz,
            });
        }

        let compiled = compile_blueprint(candidate_version, blueprint)?;
        self.pending_compile_version = None;
        self.staged_graph = Some(compiled.clone());
        self.phase = HotSwapPhase::Staged;
        Ok(compiled)
    }

    pub fn abort_staging(&mut self) -> Result<Option<GraphVersion>, HotSwapSpecError> {
        match self.phase {
            HotSwapPhase::Compiling => {
                let cancelled = self.pending_compile_version.take();
                self.phase = HotSwapPhase::Idle;
                Ok(cancelled)
            }
            HotSwapPhase::Staged => {
                let discarded = self.staged_graph.take();
                self.phase = HotSwapPhase::Idle;
                if let Some(graph) = discarded {
                    let ver = graph.version;
                    let epoch = self.advance_epoch();
                    self.retire_list.insert(
                        ver,
                        RetiredGraphRecord {
                            version: ver,
                            retired_at_epoch: epoch,
                            memory_bytes: graph.memory_bytes,
                            node_count: graph.node_count,
                            reason: RetireReason::StagingDiscarded,
                            disposition: ReclaimDisposition::PendingGracePeriod,
                        },
                    );
                    Ok(Some(ver))
                } else {
                    Ok(None)
                }
            }
            _ => Err(HotSwapSpecError::InvalidStateTransition {
                current: self.phase,
                attempted: "中止编译或丢弃暂存图",
            }),
        }
    }

    pub fn publish_staged_immediate(
        &mut self,
    ) -> Result<(GraphVersion, EpochId), HotSwapSpecError> {
        if self.phase != HotSwapPhase::Staged {
            return Err(HotSwapSpecError::InvalidStateTransition {
                current: self.phase,
                attempted: "立即原子发布暂存图",
            });
        }
        let staged = match self.staged_graph.take() {
            Some(graph) => graph,
            None => {
                return Err(HotSwapSpecError::InvalidStateTransition {
                    current: self.phase,
                    attempted: "立即原子发布暂存图",
                });
            }
        };

        let old_version = self.active_version;
        let new_version = staged.version;
        self.live_graphs.insert(new_version, staged);
        self.publish_slot
            .active_version
            .store(new_version.0, Ordering::Release);
        let new_epoch = self.advance_epoch();

        self.previous_settled_version = Some(old_version);
        self.active_version = new_version;
        self.phase = HotSwapPhase::Idle;

        self.enqueue_retire_for_live_graph(old_version, new_epoch, RetireReason::ReplacedByPublish);
        Ok((new_version, new_epoch))
    }

    pub fn publish_staged_with_crossfade(
        &mut self,
        spec: CrossfadeWindowSpec,
    ) -> Result<CrossfadeAlignmentReport, HotSwapSpecError> {
        if self.phase != HotSwapPhase::Staged {
            return Err(HotSwapSpecError::InvalidStateTransition {
                current: self.phase,
                attempted: "带交叉淡变发布暂存图",
            });
        }
        let staged = match self.staged_graph.as_ref() {
            Some(graph) => graph,
            None => {
                return Err(HotSwapSpecError::InvalidStateTransition {
                    current: self.phase,
                    attempted: "带交叉淡变发布暂存图",
                });
            }
        };
        let outgoing = match self.live_graphs.get(&self.active_version) {
            Some(graph) => graph,
            None => return Err(HotSwapSpecError::GraphNotFound(self.active_version)),
        };

        let report = validate_crossfade_alignment(&spec, outgoing, staged)?;
        let taken_staged = match self.staged_graph.take() {
            Some(graph) => graph,
            None => {
                return Err(HotSwapSpecError::InvalidStateTransition {
                    current: self.phase,
                    attempted: "带交叉淡变发布暂存图",
                });
            }
        };

        let old_version = self.active_version;
        let new_version = taken_staged.version;
        self.live_graphs.insert(new_version, taken_staged);

        self.publish_slot
            .crossfade_outgoing_version
            .store(old_version.0, Ordering::Release);
        self.publish_slot
            .active_version
            .store(new_version.0, Ordering::Release);
        let _epoch = self.advance_epoch();

        self.active_version = new_version;
        self.previous_settled_version = Some(old_version);
        self.active_crossfade = Some(CrossfadeSession {
            outgoing_version: old_version,
            incoming_version: new_version,
            spec,
            elapsed_samples: 0,
            completed: false,
        });
        self.phase = HotSwapPhase::Crossfading;

        Ok(report)
    }

    pub fn advance_crossfade_block(
        &mut self,
        block_samples: u32,
    ) -> Result<(CrossfadeGains, bool), HotSwapSpecError> {
        let session = match self.active_crossfade.as_mut() {
            Some(active) => active,
            None => return Err(HotSwapSpecError::CrossfadeNotActive),
        };
        let gains = session.advance_block(block_samples)?;
        let finished = session.is_completed();
        if finished {
            let outgoing_version = session.outgoing_version();
            self.active_crossfade = None;
            self.publish_slot
                .crossfade_outgoing_version
                .store(NO_VERSION_SENTINEL, Ordering::Release);
            let retire_epoch = self.advance_epoch();
            self.phase = HotSwapPhase::Idle;
            self.enqueue_retire_for_live_graph(
                outgoing_version,
                retire_epoch,
                RetireReason::CrossfadeCompleted,
            );
        }
        Ok((gains, finished))
    }

    pub fn rollback_to_previous(&mut self) -> Result<(GraphVersion, EpochId), HotSwapSpecError> {
        if let Some(session) = &self.active_crossfade {
            return Err(HotSwapSpecError::CrossfadeInProgress {
                outgoing: session.outgoing_version(),
                incoming: session.incoming_version(),
            });
        }
        if self.phase != HotSwapPhase::Idle {
            return Err(HotSwapSpecError::InvalidStateTransition {
                current: self.phase,
                attempted: "回滚至上一稳定版本",
            });
        }
        let target_version = match self.previous_settled_version {
            Some(ver) => ver,
            None => return Err(HotSwapSpecError::RollbackUnavailable),
        };
        if !self.live_graphs.contains_key(&target_version) {
            return Err(HotSwapSpecError::RollbackUnavailable);
        }

        let outgoing_version = self.active_version;
        self.retire_list.remove(&target_version);
        self.publish_slot
            .active_version
            .store(target_version.0, Ordering::Release);
        let rollback_epoch = self.advance_epoch();

        self.active_version = target_version;
        self.previous_settled_version = None;
        self.enqueue_retire_for_live_graph(
            outgoing_version,
            rollback_epoch,
            RetireReason::RolledBack,
        );

        Ok((target_version, rollback_epoch))
    }

    pub fn advance_epoch(&self) -> EpochId {
        let prev = self
            .publish_slot
            .global_epoch
            .fetch_add(1, Ordering::AcqRel);
        EpochId(prev.saturating_add(1))
    }

    fn enqueue_retire_for_live_graph(
        &mut self,
        version: GraphVersion,
        retired_at_epoch: EpochId,
        reason: RetireReason,
    ) {
        if let Some(graph) = self.live_graphs.get(&version) {
            self.retire_list.insert(
                version,
                RetiredGraphRecord {
                    version,
                    retired_at_epoch,
                    memory_bytes: graph.memory_bytes,
                    node_count: graph.node_count,
                    reason,
                    disposition: ReclaimDisposition::PendingGracePeriod,
                },
            );
        }
    }

    pub fn evaluate_reclaim_eligibility(&mut self) -> ReclaimAuditReport {
        self.run_reclaim_pass(false)
    }

    pub fn reclaim_eligible_graphs(&mut self) -> ReclaimAuditReport {
        self.run_reclaim_pass(true)
    }

    fn run_reclaim_pass(&mut self, execute_reclaim: bool) -> ReclaimAuditReport {
        let global_epoch = self.global_epoch();
        let pinned_map = self.publish_slot.collect_pinned_readers();
        let active_reader_count = pinned_map.len();
        let min_pinned_epoch = pinned_map.values().copied().min();

        let crossfade_protected: Option<GraphVersion> = self
            .active_crossfade
            .as_ref()
            .map(CrossfadeSession::outgoing_version);

        let mut eligible_versions: Vec<GraphVersion> = Vec::new();
        let mut pending_versions: Vec<GraphVersion> = Vec::new();
        let mut held_by_crossfade_versions: Vec<GraphVersion> = Vec::new();
        let mut blocking_set: BTreeSet<AudioReaderId> = BTreeSet::new();

        for (version, record) in &mut self.retire_list {
            if crossfade_protected == Some(*version) || *version == self.active_version {
                record.disposition = ReclaimDisposition::HeldByCrossfade;
                held_by_crossfade_versions.push(*version);
                continue;
            }

            let safe_epoch_threshold = record
                .retired_at_epoch
                .0
                .saturating_add(self.config.grace_period_epochs);

            let global_ready = global_epoch.0 >= safe_epoch_threshold;
            let readers_ready = match min_pinned_epoch {
                None => true,
                Some(min_ep) => min_ep.0 >= safe_epoch_threshold,
            };

            if global_ready && readers_ready {
                record.disposition = ReclaimDisposition::EligibleForReclaim;
                eligible_versions.push(*version);
            } else {
                record.disposition = ReclaimDisposition::PendingGracePeriod;
                pending_versions.push(*version);
                for (reader_id, pinned_ep) in &pinned_map {
                    if pinned_ep.0 < safe_epoch_threshold {
                        blocking_set.insert(*reader_id);
                    }
                }
            }
        }

        let mut reclaimed_versions: Vec<GraphVersion> = Vec::new();
        let mut reclaimed_bytes: usize = 0;

        if execute_reclaim {
            for version in eligible_versions {
                if let Some(mut record) = self.retire_list.remove(&version) {
                    record.disposition = ReclaimDisposition::Reclaimed;
                    reclaimed_bytes = reclaimed_bytes.saturating_add(record.memory_bytes);
                    reclaimed_versions.push(version);
                    self.live_graphs.remove(&version);
                    if self.previous_settled_version == Some(version) {
                        self.previous_settled_version = None;
                    }
                    self.reclaimed_history.insert(version, record);
                }
            }
        } else {
            pending_versions.extend(eligible_versions);
            pending_versions.sort();
        }

        ReclaimAuditReport {
            global_epoch,
            min_pinned_epoch,
            active_reader_count,
            reclaimed_versions,
            reclaimed_bytes,
            pending_versions,
            held_by_crossfade_versions,
            blocking_readers: blocking_set.into_iter().collect(),
        }
    }

    pub fn retire_queue_pressure_exceeded(&self) -> bool {
        let pending_bytes: usize = self
            .retire_list
            .values()
            .fold(0usize, |acc, rec| acc.saturating_add(rec.memory_bytes));
        pending_bytes >= self.config.retire_high_watermark_bytes
    }

    pub fn retired_record(&self, version: GraphVersion) -> Option<&RetiredGraphRecord> {
        self.retire_list
            .get(&version)
            .or_else(|| self.reclaimed_history.get(&version))
    }
}
