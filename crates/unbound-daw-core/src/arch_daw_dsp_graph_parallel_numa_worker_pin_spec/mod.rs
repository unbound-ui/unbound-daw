use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;
const MAX_SUPPORTED_CPUS: u32 = 128;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES: u32 = 8;
const MAX_BUFFER_FRAMES: u32 = 16_384;
const LOCAL_NUMA_DISTANCE: u32 = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DspNumaScheduleError {
    EmptyTopology,
    DuplicateNumaNode(u32),
    DuplicateLogicalCpu(u32),
    UnknownNumaNode(u32),
    InvalidNumaDistance { from: u32, to: u32, distance: u32 },
    InvalidCpuSpec { cpu_id: u32, detail: String },
    NoAvailableCpu,
    InvalidBudget { field: String, value: u64 },
    InvalidPolicy { detail: String },
    InsufficientCoresForPinning { required: u32, available: u32 },
    EmptyGraph,
    DuplicateGraphNode(u32),
    InvalidGraphNode { node_id: u32, detail: String },
    SelfLoopEdge(u32),
    UnknownGraphNode(u32),
    InvalidEdgeChannels { from: u32, to: u32 },
    GraphCycleDetected(Vec<u32>),
    NoEligibleWorkerForNode { node_id: u32, reason: String },
    HardDeadlineExceeded { makespan_us: u64, period_us: u64 },
    WorkerNotFound(u32),
    ManifestIntegrityMismatch { expected: u64, actual: u64 },
}

impl DspNumaScheduleError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyTopology => {
                String::from("硬件拓扑不能为空：必须至少包含一个 NUMA 节点与一个逻辑处理器")
            }
            Self::DuplicateNumaNode(node_id) => {
                format!("硬件拓扑中存在重复的 NUMA 节点编号：{}", node_id)
            }
            Self::DuplicateLogicalCpu(cpu_id) => {
                format!("硬件拓扑中存在重复的逻辑处理器编号：{}", cpu_id)
            }
            Self::UnknownNumaNode(node_id) => {
                format!("引用了不存在的 NUMA 节点编号：{}", node_id)
            }
            Self::InvalidNumaDistance { from, to, distance } => format!(
                "无效的 NUMA 距离矩阵项（从节点 {} 到节点 {}，距离 {}）",
                from, to, distance
            ),
            Self::InvalidCpuSpec { cpu_id, detail } => {
                format!("逻辑处理器 {} 参数无效：{}", cpu_id, detail)
            }
            Self::NoAvailableCpu => String::from("没有可用于实时音频计算的逻辑处理器"),
            Self::InvalidBudget { field, value } => {
                format!("实时音频预算参数无效（{} = {}）", field, value)
            }
            Self::InvalidPolicy { detail } => {
                format!("线程亲和性绑定策略无效：{}", detail)
            }
            Self::InsufficientCoresForPinning {
                required,
                available,
            } => format!(
                "满足亲和性约束的可用核心不足：需要 {} 个，仅找到 {} 个",
                required, available
            ),
            Self::EmptyGraph => String::from("DSP 计算图不能为空：至少需要一个处理节点"),
            Self::DuplicateGraphNode(node_id) => {
                format!("DSP 计算图中存在重复的节点编号：{}", node_id)
            }
            Self::InvalidGraphNode { node_id, detail } => {
                format!("DSP 节点 {} 配置无效：{}", node_id, detail)
            }
            Self::SelfLoopEdge(node_id) => {
                format!("DSP 计算图禁止节点自环连接：节点 {}", node_id)
            }
            Self::UnknownGraphNode(node_id) => {
                format!("DSP 路由边引用了不存在的节点编号：{}", node_id)
            }
            Self::InvalidEdgeChannels { from, to } => {
                format!("DSP 路由边（{} -> {}）声道数必须大于零", from, to)
            }
            Self::GraphCycleDetected(nodes) => {
                let mut text = String::from("检测到 DSP 计算图存在有向环路，涉及节点：");
                for (idx, id) in nodes.iter().enumerate() {
                    if idx > 0 {
                        text.push_str("、");
                    }
                    text.push_str(&id.to_string());
                }
                text
            }
            Self::NoEligibleWorkerForNode { node_id, reason } => {
                format!("DSP 节点 {} 无可用工作线程可调度：{}", node_id, reason)
            }
            Self::HardDeadlineExceeded {
                makespan_us,
                period_us,
            } => format!(
                "DSP 并行调度总耗时 {} 微秒超出音频缓冲周期硬截止时间 {} 微秒",
                makespan_us, period_us
            ),
            Self::WorkerNotFound(worker_id) => {
                format!("未找到指定的工作线程编号：{}", worker_id)
            }
            Self::ManifestIntegrityMismatch { expected, actual } => format!(
                "调度清单校验和不匹配：期望 0x{:016x}，实际 0x{:016x}",
                expected, actual
            ),
        }
    }
}

impl fmt::Display for DspNumaScheduleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for DspNumaScheduleError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreClass {
    DedicatedAudio,
    Performance,
    Efficiency,
}

impl CoreClass {
    pub fn rank_score(self) -> u32 {
        match self {
            Self::DedicatedAudio => 300,
            Self::Performance => 200,
            Self::Efficiency => 100,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::DedicatedAudio => "专用音频隔离核",
            Self::Performance => "高性能核心",
            Self::Efficiency => "能效核心",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogicalCpu {
    pub cpu_id: u32,
    pub physical_core_id: u32,
    pub numa_node_id: u32,
    pub llc_cluster_id: u32,
    pub core_class: CoreClass,
    pub smt_sibling: bool,
    pub isolated_for_audio: bool,
    pub base_clock_mhz: u32,
    pub thermal_throttled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumaNode {
    pub node_id: u32,
    pub local_memory_mib: u64,
    pub audio_dma_local: bool,
    pub distance_to: BTreeMap<u32, u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HardwareTopology {
    pub nodes: BTreeMap<u32, NumaNode>,
    pub cpus: BTreeMap<u32, LogicalCpu>,
}

impl HardwareTopology {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            cpus: BTreeMap::new(),
        }
    }

    pub fn add_numa_node(&mut self, node: NumaNode) -> Result<(), DspNumaScheduleError> {
        if self.nodes.contains_key(&node.node_id) {
            return Err(DspNumaScheduleError::DuplicateNumaNode(node.node_id));
        }
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn add_cpu(&mut self, cpu: LogicalCpu) -> Result<(), DspNumaScheduleError> {
        if self.cpus.contains_key(&cpu.cpu_id) {
            return Err(DspNumaScheduleError::DuplicateLogicalCpu(cpu.cpu_id));
        }
        self.cpus.insert(cpu.cpu_id, cpu);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), DspNumaScheduleError> {
        if self.nodes.is_empty() || self.cpus.is_empty() {
            return Err(DspNumaScheduleError::EmptyTopology);
        }
        for (node_id, node) in &self.nodes {
            if node.local_memory_mib == 0 {
                return Err(DspNumaScheduleError::InvalidCpuSpec {
                    cpu_id: 0,
                    detail: format!("NUMA 节点 {} 本地内存容量必须大于零", node_id),
                });
            }
            for (target_id, dist) in &node.distance_to {
                if !self.nodes.contains_key(target_id) {
                    return Err(DspNumaScheduleError::UnknownNumaNode(*target_id));
                }
                if target_id == node_id && *dist != LOCAL_NUMA_DISTANCE {
                    return Err(DspNumaScheduleError::InvalidNumaDistance {
                        from: *node_id,
                        to: *target_id,
                        distance: *dist,
                    });
                }
                if *dist < LOCAL_NUMA_DISTANCE {
                    return Err(DspNumaScheduleError::InvalidNumaDistance {
                        from: *node_id,
                        to: *target_id,
                        distance: *dist,
                    });
                }
            }
        }
        let mut active_cpu_count = 0u32;
        for (cpu_id, cpu) in &self.cpus {
            if *cpu_id >= MAX_SUPPORTED_CPUS {
                return Err(DspNumaScheduleError::InvalidCpuSpec {
                    cpu_id: *cpu_id,
                    detail: format!("逻辑处理器编号超过上限 {}", MAX_SUPPORTED_CPUS - 1),
                });
            }
            if !self.nodes.contains_key(&cpu.numa_node_id) {
                return Err(DspNumaScheduleError::UnknownNumaNode(cpu.numa_node_id));
            }
            if cpu.base_clock_mhz == 0 {
                return Err(DspNumaScheduleError::InvalidCpuSpec {
                    cpu_id: *cpu_id,
                    detail: String::from("基础主频必须大于零"),
                });
            }
            if !cpu.thermal_throttled {
                active_cpu_count = active_cpu_count.saturating_add(1);
            }
        }
        if active_cpu_count == 0 {
            return Err(DspNumaScheduleError::NoAvailableCpu);
        }
        Ok(())
    }

    pub fn numa_distance(&self, from_node: u32, to_node: u32) -> u32 {
        if from_node == to_node {
            return LOCAL_NUMA_DISTANCE;
        }
        if let Some(node) = self.nodes.get(&from_node) {
            if let Some(dist) = node.distance_to.get(&to_node) {
                return *dist;
            }
        }
        20
    }

    pub fn primary_audio_dma_numa(&self) -> Option<u32> {
        for (node_id, node) in &self.nodes {
            if node.audio_dma_local {
                return Some(*node_id);
            }
        }
        self.nodes.keys().next().copied()
    }

    pub fn cpus_on_numa(&self, numa_node_id: u32) -> Vec<&LogicalCpu> {
        let mut result = Vec::new();
        for cpu in self.cpus.values() {
            if cpu.numa_node_id == numa_node_id {
                result.push(cpu);
            }
        }
        result
    }
}

impl Default for HardwareTopology {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PinningMode {
    StrictExclusiveCore,
    PreferredNumaCluster,
    HybridPerformanceFirst,
    BestEffortFloating,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SmtPolicy {
    AvoidSmtSiblings,
    AllowSmtForBackground,
    AllowAllLogical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkStealingScope {
    Disabled,
    IntraLlcOnly,
    IntraNumaOnly,
    CrossNumaFallback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtPriorityClass {
    AudioCallbackPrimary,
    DspParallelWorker,
    AuxiliaryPreload,
}

impl RtPriorityClass {
    pub fn default_rt_level(self) -> u8 {
        match self {
            Self::AudioCallbackPrimary => 95,
            Self::DspParallelWorker => 90,
            Self::AuxiliaryPreload => 60,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AffinityPolicyConfig {
    pub pinning_mode: PinningMode,
    pub smt_policy: SmtPolicy,
    pub work_stealing_scope: WorkStealingScope,
    pub exclude_efficiency_cores_for_rt: bool,
    pub prefer_isolated_cores: bool,
    pub max_cross_numa_hop_distance: u32,
    pub max_workers_per_numa: u32,
    pub target_worker_count: u32,
    pub cross_numa_penalty_us: u64,
    pub llc_miss_penalty_us: u64,
    pub lock_memory_pages: bool,
    pub denormal_flush_to_zero: bool,
    pub enforce_hard_deadline: bool,
}

impl AffinityPolicyConfig {
    pub fn realtime_studio_default(target_worker_count: u32) -> Self {
        Self {
            pinning_mode: PinningMode::StrictExclusiveCore,
            smt_policy: SmtPolicy::AvoidSmtSiblings,
            work_stealing_scope: WorkStealingScope::IntraNumaOnly,
            exclude_efficiency_cores_for_rt: true,
            prefer_isolated_cores: true,
            max_cross_numa_hop_distance: 25,
            max_workers_per_numa: target_worker_count.max(1),
            target_worker_count,
            cross_numa_penalty_us: 35,
            llc_miss_penalty_us: 8,
            lock_memory_pages: true,
            denormal_flush_to_zero: true,
            enforce_hard_deadline: false,
        }
    }

    pub fn validate(&self) -> Result<(), DspNumaScheduleError> {
        if self.target_worker_count == 0 {
            return Err(DspNumaScheduleError::InvalidPolicy {
                detail: String::from("目标工作线程数量必须大于零"),
            });
        }
        if self.max_workers_per_numa == 0 {
            return Err(DspNumaScheduleError::InvalidPolicy {
                detail: String::from("单 NUMA 节点最大工作线程数必须大于零"),
            });
        }
        if self.max_cross_numa_hop_distance < LOCAL_NUMA_DISTANCE {
            return Err(DspNumaScheduleError::InvalidPolicy {
                detail: format!("最大跨 NUMA 跳距不得小于本地距离 {}", LOCAL_NUMA_DISTANCE),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerPinAssignment {
    pub worker_id: u32,
    pub role: RtPriorityClass,
    pub cpu_id: u32,
    pub physical_core_id: u32,
    pub numa_node_id: u32,
    pub llc_cluster_id: u32,
    pub core_class: CoreClass,
    pub cpu_affinity_mask_lo: u64,
    pub cpu_affinity_mask_hi: u64,
    pub numa_memory_bind_node: u32,
    pub rt_priority_level: u8,
    pub exclusive_core_locked: bool,
}

pub fn cpu_mask_for_id(cpu_id: u32) -> (u64, u64) {
    if cpu_id < 64 {
        (1u64 << cpu_id, 0u64)
    } else if cpu_id < MAX_SUPPORTED_CPUS {
        (0u64, 1u64 << (cpu_id - 64))
    } else {
        (0u64, 0u64)
    }
}

fn cpu_selection_key(
    cpu: &LogicalCpu,
    dma_numa: Option<u32>,
    policy: &AffinityPolicyConfig,
    assigned_per_numa: &BTreeMap<u32, u32>,
) -> (u32, u32, u32, u32, u32, u32, u32) {
    let throttled_penalty = if cpu.thermal_throttled { 1 } else { 0 };
    let isolated_rank = if policy.prefer_isolated_cores {
        if cpu.isolated_for_audio { 0 } else { 1 }
    } else {
        0
    };
    let dma_rank = match dma_numa {
        Some(node) if node == cpu.numa_node_id => 0,
        _ => 1,
    };
    let class_rank = match policy.pinning_mode {
        PinningMode::HybridPerformanceFirst | PinningMode::StrictExclusiveCore => {
            400u32.saturating_sub(cpu.core_class.rank_score())
        }
        PinningMode::PreferredNumaCluster | PinningMode::BestEffortFloating => {
            400u32.saturating_sub(cpu.core_class.rank_score()) / 2
        }
    };
    let numa_load = assigned_per_numa
        .get(&cpu.numa_node_id)
        .copied()
        .map_or(0, |v| v);
    let clock_rank = 10_000u32.saturating_sub(cpu.base_clock_mhz.min(10_000));
    (
        throttled_penalty,
        isolated_rank,
        dma_rank,
        class_rank,
        numa_load,
        clock_rank,
        cpu.cpu_id,
    )
}

pub fn pin_workers(
    topology: &HardwareTopology,
    policy: &AffinityPolicyConfig,
) -> Result<Vec<WorkerPinAssignment>, DspNumaScheduleError> {
    topology.validate()?;
    policy.validate()?;

    let dma_numa = topology.primary_audio_dma_numa();
    let mut candidates: Vec<&LogicalCpu> = Vec::new();
    for cpu in topology.cpus.values() {
        if policy.exclude_efficiency_cores_for_rt && cpu.core_class == CoreClass::Efficiency {
            continue;
        }
        if policy.smt_policy == SmtPolicy::AvoidSmtSiblings && cpu.smt_sibling {
            continue;
        }
        if cpu.thermal_throttled && policy.pinning_mode == PinningMode::StrictExclusiveCore {
            continue;
        }
        candidates.push(cpu);
    }

    let mut used_cpus: BTreeSet<u32> = BTreeSet::new();
    let mut used_phys_cores: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut assigned_per_numa: BTreeMap<u32, u32> = BTreeMap::new();
    let mut assignments: Vec<WorkerPinAssignment> = Vec::new();

    for worker_id in 0..policy.target_worker_count {
        let mut best_cpu: Option<&LogicalCpu> = None;
        let mut best_key: Option<(u32, u32, u32, u32, u32, u32, u32)> = None;

        for cpu in &candidates {
            if used_cpus.contains(&cpu.cpu_id) {
                continue;
            }
            let numa_used = assigned_per_numa
                .get(&cpu.numa_node_id)
                .copied()
                .map_or(0, |v| v);
            if numa_used >= policy.max_workers_per_numa {
                continue;
            }
            if policy.pinning_mode == PinningMode::StrictExclusiveCore
                && used_phys_cores.contains(&(cpu.numa_node_id, cpu.physical_core_id))
            {
                continue;
            }
            if policy.smt_policy == SmtPolicy::AllowSmtForBackground
                && worker_id == 0
                && cpu.smt_sibling
            {
                continue;
            }
            let key = cpu_selection_key(cpu, dma_numa, policy, &assigned_per_numa);
            let replace = match best_key {
                None => true,
                Some(current_best) => key < current_best,
            };
            if replace {
                best_key = Some(key);
                best_cpu = Some(*cpu);
            }
        }

        let chosen = match best_cpu {
            Some(c) => c,
            None => {
                return Err(DspNumaScheduleError::InsufficientCoresForPinning {
                    required: policy.target_worker_count,
                    available: assignments.len() as u32,
                });
            }
        };

        used_cpus.insert(chosen.cpu_id);
        used_phys_cores.insert((chosen.numa_node_id, chosen.physical_core_id));
        let next_count = assigned_per_numa
            .get(&chosen.numa_node_id)
            .copied()
            .map_or(0, |v| v)
            .saturating_add(1);
        assigned_per_numa.insert(chosen.numa_node_id, next_count);

        let role = if worker_id == 0 {
            RtPriorityClass::AudioCallbackPrimary
        } else {
            RtPriorityClass::DspParallelWorker
        };
        let (mask_lo, mask_hi) = cpu_mask_for_id(chosen.cpu_id);
        assignments.push(WorkerPinAssignment {
            worker_id,
            role,
            cpu_id: chosen.cpu_id,
            physical_core_id: chosen.physical_core_id,
            numa_node_id: chosen.numa_node_id,
            llc_cluster_id: chosen.llc_cluster_id,
            core_class: chosen.core_class,
            cpu_affinity_mask_lo: mask_lo,
            cpu_affinity_mask_hi: mask_hi,
            numa_memory_bind_node: chosen.numa_node_id,
            rt_priority_level: role.default_rt_level(),
            exclusive_core_locked: policy.pinning_mode == PinningMode::StrictExclusiveCore,
        });
    }

    Ok(assignments)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DspNodeKind {
    AudioInput,
    TrackStrip,
    InstrumentSynth,
    InsertEffect,
    SendBus,
    SidechainDetector,
    SubgroupMix,
    MasterBus,
    HardwareOutput,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DspNodeSpec {
    pub node_id: u32,
    pub name: String,
    pub kind: DspNodeKind,
    pub wcet_us: u64,
    pub avg_exec_us: u64,
    pub state_footprint_kib: u32,
    pub preferred_numa_node: Option<u32>,
    pub requires_primary_callback: bool,
    pub simd_width_bits: u16,
    pub latency_samples: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DspEdgeSpec {
    pub from_node: u32,
    pub to_node: u32,
    pub channel_count: u16,
    pub is_sidechain: bool,
    pub buffer_bytes: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DspGraph {
    pub nodes: BTreeMap<u32, DspNodeSpec>,
    pub edges: Vec<DspEdgeSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraphDagAnalysis {
    pub topological_order: Vec<u32>,
    pub wavefront_levels: BTreeMap<u32, u32>,
    pub bottom_level_us: BTreeMap<u32, u64>,
    pub critical_path_nodes: Vec<u32>,
    pub serial_wcet_us: u64,
    pub critical_path_us: u64,
    pub wavefront_count: u32,
    pub max_parallelism_milli: u64,
}

impl DspGraph {
    pub fn new() -> Self {
        Self {
            nodes: BTreeMap::new(),
            edges: Vec::new(),
        }
    }

    pub fn add_node(&mut self, node: DspNodeSpec) -> Result<(), DspNumaScheduleError> {
        if self.nodes.contains_key(&node.node_id) {
            return Err(DspNumaScheduleError::DuplicateGraphNode(node.node_id));
        }
        self.nodes.insert(node.node_id, node);
        Ok(())
    }

    pub fn add_edge(&mut self, edge: DspEdgeSpec) -> Result<(), DspNumaScheduleError> {
        if edge.from_node == edge.to_node {
            return Err(DspNumaScheduleError::SelfLoopEdge(edge.from_node));
        }
        if edge.channel_count == 0 {
            return Err(DspNumaScheduleError::InvalidEdgeChannels {
                from: edge.from_node,
                to: edge.to_node,
            });
        }
        self.edges.push(edge);
        Ok(())
    }

    pub fn validate(
        &self,
        topology: Option<&HardwareTopology>,
    ) -> Result<(), DspNumaScheduleError> {
        if self.nodes.is_empty() {
            return Err(DspNumaScheduleError::EmptyGraph);
        }
        for (node_id, node) in &self.nodes {
            if node.name.trim().is_empty() {
                return Err(DspNumaScheduleError::InvalidGraphNode {
                    node_id: *node_id,
                    detail: String::from("节点名称不能为空"),
                });
            }
            if node.wcet_us == 0 {
                return Err(DspNumaScheduleError::InvalidGraphNode {
                    node_id: *node_id,
                    detail: String::from("最坏情况执行耗时必须大于零"),
                });
            }
            if node.avg_exec_us > node.wcet_us {
                return Err(DspNumaScheduleError::InvalidGraphNode {
                    node_id: *node_id,
                    detail: String::from("平均执行耗时不得大于最坏情况执行耗时"),
                });
            }
            let valid_simd = matches!(node.simd_width_bits, 64 | 128 | 256 | 512);
            if !valid_simd {
                return Err(DspNumaScheduleError::InvalidGraphNode {
                    node_id: *node_id,
                    detail: format!("不支持的 SIMD 位宽：{}", node.simd_width_bits),
                });
            }
            if let (Some(topo), Some(pref)) = (topology, node.preferred_numa_node) {
                if !topo.nodes.contains_key(&pref) {
                    return Err(DspNumaScheduleError::UnknownNumaNode(pref));
                }
            }
        }
        for edge in &self.edges {
            if edge.from_node == edge.to_node {
                return Err(DspNumaScheduleError::SelfLoopEdge(edge.from_node));
            }
            if !self.nodes.contains_key(&edge.from_node) {
                return Err(DspNumaScheduleError::UnknownGraphNode(edge.from_node));
            }
            if !self.nodes.contains_key(&edge.to_node) {
                return Err(DspNumaScheduleError::UnknownGraphNode(edge.to_node));
            }
            if edge.channel_count == 0 {
                return Err(DspNumaScheduleError::InvalidEdgeChannels {
                    from: edge.from_node,
                    to: edge.to_node,
                });
            }
        }
        Ok(())
    }

    pub fn analyze_dag(&self) -> Result<GraphDagAnalysis, DspNumaScheduleError> {
        self.validate(None)?;
        let mut in_degree: BTreeMap<u32, u32> = BTreeMap::new();
        let mut outgoing: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        let mut incoming: BTreeMap<u32, Vec<u32>> = BTreeMap::new();

        for node_id in self.nodes.keys() {
            in_degree.insert(*node_id, 0);
            outgoing.insert(*node_id, Vec::new());
            incoming.insert(*node_id, Vec::new());
        }

        for edge in &self.edges {
            if let Some(list) = outgoing.get_mut(&edge.from_node) {
                list.push(edge.to_node);
            }
            if let Some(list) = incoming.get_mut(&edge.to_node) {
                list.push(edge.from_node);
            }
            let deg = in_degree.get(&edge.to_node).copied().map_or(0, |v| v);
            in_degree.insert(edge.to_node, deg.saturating_add(1));
        }

        let mut ready: BTreeSet<u32> = BTreeSet::new();
        for (node_id, deg) in &in_degree {
            if *deg == 0 {
                ready.insert(*node_id);
            }
        }

        let mut topo_order: Vec<u32> = Vec::with_capacity(self.nodes.len());
        let mut wavefront_levels: BTreeMap<u32, u32> = BTreeMap::new();

        while let Some(u) = ready.iter().next().copied() {
            ready.remove(&u);
            topo_order.push(u);
            let mut max_pred_level: Option<u32> = None;
            if let Some(preds) = incoming.get(&u) {
                for p in preds {
                    if let Some(pl) = wavefront_levels.get(p) {
                        max_pred_level = Some(match max_pred_level {
                            Some(cur) => cur.max(*pl),
                            None => *pl,
                        });
                    }
                }
            }
            let my_level = match max_pred_level {
                Some(pl) => pl.saturating_add(1),
                None => 0,
            };
            wavefront_levels.insert(u, my_level);

            if let Some(succs) = outgoing.get(&u) {
                for v in succs {
                    let deg = in_degree.get(v).copied().map_or(0, |x| x);
                    let next_deg = deg.saturating_sub(1);
                    in_degree.insert(*v, next_deg);
                    if next_deg == 0 {
                        ready.insert(*v);
                    }
                }
            }
        }

        if topo_order.len() != self.nodes.len() {
            let mut cyclic_nodes: Vec<u32> = Vec::new();
            for (node_id, deg) in &in_degree {
                if *deg > 0 {
                    cyclic_nodes.push(*node_id);
                }
            }
            return Err(DspNumaScheduleError::GraphCycleDetected(cyclic_nodes));
        }

        let mut bottom_level_us: BTreeMap<u32, u64> = BTreeMap::new();
        let mut critical_next: BTreeMap<u32, u32> = BTreeMap::new();
        for node_id in topo_order.iter().rev() {
            let wcet = self.nodes.get(node_id).map_or(0, |n| n.wcet_us);
            let mut best_succ_us = 0u64;
            let mut best_succ_id: Option<u32> = None;
            if let Some(succs) = outgoing.get(node_id) {
                for s in succs {
                    let s_blevel = bottom_level_us.get(s).copied().map_or(0, |v| v);
                    if s_blevel > best_succ_us
                        || (s_blevel == best_succ_us && best_succ_id.map_or(true, |cur| *s < cur))
                    {
                        best_succ_us = s_blevel;
                        best_succ_id = Some(*s);
                    }
                }
            }
            bottom_level_us.insert(*node_id, wcet.saturating_add(best_succ_us));
            if let Some(s_id) = best_succ_id {
                critical_next.insert(*node_id, s_id);
            }
        }

        let mut serial_wcet_us = 0u64;
        for node in self.nodes.values() {
            serial_wcet_us = serial_wcet_us.saturating_add(node.wcet_us);
        }

        let mut critical_path_us = 0u64;
        let mut critical_start: Option<u32> = None;
        for (node_id, b_us) in &bottom_level_us {
            if *b_us > critical_path_us {
                critical_path_us = *b_us;
                critical_start = Some(*node_id);
            }
        }

        let mut critical_path_nodes: Vec<u32> = Vec::new();
        let mut cursor = critical_start;
        while let Some(cur) = cursor {
            critical_path_nodes.push(cur);
            cursor = critical_next.get(&cur).copied();
        }

        let mut max_level = 0u32;
        for lvl in wavefront_levels.values() {
            if *lvl > max_level {
                max_level = *lvl;
            }
        }
        let wavefront_count = max_level.saturating_add(1);
        let max_parallelism_milli = if critical_path_us > 0 {
            serial_wcet_us
                .saturating_mul(1_000)
                .checked_div(critical_path_us)
                .map_or(1_000, |v| v)
        } else {
            1_000
        };

        Ok(GraphDagAnalysis {
            topological_order: topo_order,
            wavefront_levels,
            bottom_level_us,
            critical_path_nodes,
            serial_wcet_us,
            critical_path_us,
            wavefront_count,
            max_parallelism_milli,
        })
    }
}

impl Default for DspGraph {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioRealtimeBudget {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub safety_headroom_bps: u16,
    pub sync_barrier_overhead_us: u64,
}

impl AudioRealtimeBudget {
    pub fn validate(&self) -> Result<(), DspNumaScheduleError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(DspNumaScheduleError::InvalidBudget {
                field: String::from("采样率"),
                value: self.sample_rate_hz as u64,
            });
        }
        if self.buffer_frames < MIN_BUFFER_FRAMES || self.buffer_frames > MAX_BUFFER_FRAMES {
            return Err(DspNumaScheduleError::InvalidBudget {
                field: String::from("缓冲帧数"),
                value: self.buffer_frames as u64,
            });
        }
        if self.safety_headroom_bps == 0 || self.safety_headroom_bps > 10_000 {
            return Err(DspNumaScheduleError::InvalidBudget {
                field: String::from("安全水位万分比"),
                value: self.safety_headroom_bps as u64,
            });
        }
        Ok(())
    }

    pub fn period_duration_us(&self) -> u64 {
        let num = (self.buffer_frames as u128).saturating_mul(1_000_000u128);
        let den = (self.sample_rate_hz as u128).max(1);
        (num / den) as u64
    }

    pub fn safe_deadline_us(&self) -> u64 {
        let period = self.period_duration_us() as u128;
        let scaled = period.saturating_mul(self.safety_headroom_bps as u128) / 10_000u128;
        scaled as u64
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduledNodeTask {
    pub node_id: u32,
    pub wavefront_level: u32,
    pub assigned_worker_id: u32,
    pub assigned_cpu_id: u32,
    pub assigned_numa_node: u32,
    pub start_us: u64,
    pub finish_us: u64,
    pub wcet_us: u64,
    pub transfer_penalty_us: u64,
    pub cross_numa_inputs: u32,
    pub cross_llc_inputs: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WorkerTimelineSummary {
    pub worker_id: u32,
    pub cpu_id: u32,
    pub numa_node_id: u32,
    pub task_count: u32,
    pub busy_us: u64,
    pub idle_us: u64,
    pub utilization_bps: u32,
    pub cross_numa_transfers: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParallelSchedulePlan {
    pub workers: Vec<WorkerPinAssignment>,
    pub tasks: Vec<ScheduledNodeTask>,
    pub wavefront_count: u32,
    pub makespan_us: u64,
    pub serial_wcet_us: u64,
    pub critical_path_us: u64,
    pub period_duration_us: u64,
    pub safe_deadline_us: u64,
    pub speedup_milli: u64,
    pub load_imbalance_bps: u32,
    pub total_cross_numa_edges: u32,
    pub total_cross_llc_edges: u32,
    pub meets_hard_deadline: bool,
    pub meets_safe_headroom: bool,
    pub worker_summaries: BTreeMap<u32, WorkerTimelineSummary>,
    pub critical_path_nodes: Vec<u32>,
    pub plan_fingerprint: u64,
}

fn fnv_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= byte as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn compute_plan_fingerprint(
    workers: &[WorkerPinAssignment],
    tasks: &[ScheduledNodeTask],
    makespan_us: u64,
    period_duration_us: u64,
) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_mix_u64(h, workers.len() as u64);
    for w in workers {
        h = fnv_mix_u64(h, w.worker_id as u64);
        h = fnv_mix_u64(h, w.cpu_id as u64);
        h = fnv_mix_u64(h, w.numa_node_id as u64);
        h = fnv_mix_u64(h, w.cpu_affinity_mask_lo);
        h = fnv_mix_u64(h, w.cpu_affinity_mask_hi);
    }
    h = fnv_mix_u64(h, tasks.len() as u64);
    for t in tasks {
        h = fnv_mix_u64(h, t.node_id as u64);
        h = fnv_mix_u64(h, t.assigned_worker_id as u64);
        h = fnv_mix_u64(h, t.start_us);
        h = fnv_mix_u64(h, t.finish_us);
    }
    h = fnv_mix_u64(h, makespan_us);
    h = fnv_mix_u64(h, period_duration_us);
    h
}

fn edge_transfer_penalty(
    from_worker: &WorkerPinAssignment,
    to_worker: &WorkerPinAssignment,
    topology: &HardwareTopology,
    policy: &AffinityPolicyConfig,
    buffer_bytes: u32,
) -> (u64, bool, bool) {
    if from_worker.worker_id == to_worker.worker_id {
        return (0, false, false);
    }
    let size_factor = ((buffer_bytes as u64).saturating_add(4095) / 4096).max(1);
    if from_worker.numa_node_id != to_worker.numa_node_id {
        let dist = topology.numa_distance(from_worker.numa_node_id, to_worker.numa_node_id);
        let hop_scale =
            ((dist as u64).max(LOCAL_NUMA_DISTANCE as u64)) / LOCAL_NUMA_DISTANCE as u64;
        let penalty = policy
            .cross_numa_penalty_us
            .saturating_mul(hop_scale.max(1))
            .saturating_add(size_factor.saturating_sub(1));
        return (penalty, true, true);
    }
    if from_worker.llc_cluster_id != to_worker.llc_cluster_id {
        let penalty = policy
            .llc_miss_penalty_us
            .saturating_add(size_factor.saturating_sub(1) / 2);
        return (penalty, false, true);
    }
    (1, false, false)
}

pub fn schedule_dsp_graph(
    topology: &HardwareTopology,
    policy: &AffinityPolicyConfig,
    budget: &AudioRealtimeBudget,
    graph: &DspGraph,
) -> Result<ParallelSchedulePlan, DspNumaScheduleError> {
    topology.validate()?;
    policy.validate()?;
    budget.validate()?;
    graph.validate(Some(topology))?;

    let workers = pin_workers(topology, policy)?;
    let dag = graph.analyze_dag()?;

    let mut incoming_edges: BTreeMap<u32, Vec<&DspEdgeSpec>> = BTreeMap::new();
    for node_id in graph.nodes.keys() {
        incoming_edges.insert(*node_id, Vec::new());
    }
    for edge in &graph.edges {
        if let Some(list) = incoming_edges.get_mut(&edge.to_node) {
            list.push(edge);
        }
    }

    let mut ordered_nodes: Vec<u32> = dag.topological_order.clone();
    ordered_nodes.sort_by(|a, b| {
        let lvl_a = dag.wavefront_levels.get(a).copied().map_or(0, |v| v);
        let lvl_b = dag.wavefront_levels.get(b).copied().map_or(0, |v| v);
        let bl_a = dag.bottom_level_us.get(a).copied().map_or(0, |v| v);
        let bl_b = dag.bottom_level_us.get(b).copied().map_or(0, |v| v);
        lvl_a
            .cmp(&lvl_b)
            .then_with(|| bl_b.cmp(&bl_a))
            .then_with(|| a.cmp(b))
    });

    let mut worker_free_at: BTreeMap<u32, u64> = BTreeMap::new();
    let mut worker_busy_us: BTreeMap<u32, u64> = BTreeMap::new();
    let mut worker_task_count: BTreeMap<u32, u32> = BTreeMap::new();
    let mut worker_cross_numa: BTreeMap<u32, u32> = BTreeMap::new();
    for w in &workers {
        worker_free_at.insert(w.worker_id, 0);
        worker_busy_us.insert(w.worker_id, 0);
        worker_task_count.insert(w.worker_id, 0);
        worker_cross_numa.insert(w.worker_id, 0);
    }

    let mut worker_by_id: BTreeMap<u32, &WorkerPinAssignment> = BTreeMap::new();
    for w in &workers {
        worker_by_id.insert(w.worker_id, w);
    }

    let mut scheduled_by_node: BTreeMap<u32, ScheduledNodeTask> = BTreeMap::new();
    let mut tasks: Vec<ScheduledNodeTask> = Vec::with_capacity(ordered_nodes.len());
    let mut total_cross_numa_edges = 0u32;
    let mut total_cross_llc_edges = 0u32;

    for node_id in &ordered_nodes {
        let node = match graph.nodes.get(node_id) {
            Some(n) => n,
            None => return Err(DspNumaScheduleError::UnknownGraphNode(*node_id)),
        };
        let wf_level = dag.wavefront_levels.get(node_id).copied().map_or(0, |v| v);
        let preds = incoming_edges.get(node_id);

        let mut best_choice: Option<(u64, u32, u64, u32, u32, u64, u64, &WorkerPinAssignment)> =
            None;

        for cand in &workers {
            if node.requires_primary_callback && cand.role != RtPriorityClass::AudioCallbackPrimary
            {
                continue;
            }
            if let Some(pref_numa) = node.preferred_numa_node {
                let dist = topology.numa_distance(pref_numa, cand.numa_node_id);
                if dist > policy.max_cross_numa_hop_distance {
                    continue;
                }
            }

            let free_time = worker_free_at
                .get(&cand.worker_id)
                .copied()
                .map_or(0, |v| v);
            let mut ready_time = free_time;
            let mut max_edge_penalty = 0u64;
            let mut cross_numa_cnt = 0u32;
            let mut cross_llc_cnt = 0u32;
            let mut blocked_by_scope = false;

            if let Some(pred_edges) = preds {
                for edge in pred_edges {
                    if let Some(pred_task) = scheduled_by_node.get(&edge.from_node) {
                        if let Some(pred_worker) = worker_by_id.get(&pred_task.assigned_worker_id) {
                            let (pen, is_cross_numa, is_cross_llc) = edge_transfer_penalty(
                                pred_worker,
                                cand,
                                topology,
                                policy,
                                edge.buffer_bytes,
                            );
                            if is_cross_numa {
                                let dist = topology
                                    .numa_distance(pred_worker.numa_node_id, cand.numa_node_id);
                                if dist > policy.max_cross_numa_hop_distance {
                                    blocked_by_scope = true;
                                }
                                cross_numa_cnt = cross_numa_cnt.saturating_add(1);
                            }
                            if is_cross_llc {
                                cross_llc_cnt = cross_llc_cnt.saturating_add(1);
                            }
                            let arrival = pred_task.finish_us.saturating_add(pen);
                            if arrival > ready_time {
                                ready_time = arrival;
                            }
                            if pen > max_edge_penalty {
                                max_edge_penalty = pen;
                            }
                        }
                    }
                }
            }

            if blocked_by_scope {
                continue;
            }

            let numa_pref_mismatch = match node.preferred_numa_node {
                Some(pref) if pref != cand.numa_node_id => 1u32,
                _ => 0u32,
            };
            let pref_penalty = if numa_pref_mismatch > 0 {
                policy.cross_numa_penalty_us / 2
            } else {
                0
            };
            let start_us = ready_time;
            let finish_us = start_us
                .saturating_add(node.wcet_us)
                .saturating_add(pref_penalty);
            let cur_busy = worker_busy_us
                .get(&cand.worker_id)
                .copied()
                .map_or(0, |v| v);

            let better = match best_choice {
                None => true,
                Some((
                    best_finish,
                    best_numa_mismatch,
                    best_busy,
                    best_cross_numa,
                    _,
                    _,
                    _,
                    best_w,
                )) => {
                    (
                        finish_us,
                        numa_pref_mismatch,
                        cross_numa_cnt,
                        cur_busy,
                        cand.worker_id,
                    ) < (
                        best_finish,
                        best_numa_mismatch,
                        best_cross_numa,
                        best_busy,
                        best_w.worker_id,
                    )
                }
            };

            if better {
                best_choice = Some((
                    finish_us,
                    numa_pref_mismatch,
                    cur_busy,
                    cross_numa_cnt,
                    cross_llc_cnt,
                    start_us,
                    max_edge_penalty.saturating_add(pref_penalty),
                    cand,
                ));
            }
        }

        let (finish_us, _, _, cross_numa_cnt, cross_llc_cnt, start_us, transfer_pen, chosen) =
            match best_choice {
                Some(choice) => choice,
                None => {
                    return Err(DspNumaScheduleError::NoEligibleWorkerForNode {
                        node_id: *node_id,
                        reason: String::from("所有工作线程均不满足 NUMA 跳距或主回调约束"),
                    });
                }
            };

        worker_free_at.insert(chosen.worker_id, finish_us);
        let prev_busy = worker_busy_us
            .get(&chosen.worker_id)
            .copied()
            .map_or(0, |v| v);
        worker_busy_us.insert(chosen.worker_id, prev_busy.saturating_add(node.wcet_us));
        let prev_cnt = worker_task_count
            .get(&chosen.worker_id)
            .copied()
            .map_or(0, |v| v);
        worker_task_count.insert(chosen.worker_id, prev_cnt.saturating_add(1));
        let prev_cn = worker_cross_numa
            .get(&chosen.worker_id)
            .copied()
            .map_or(0, |v| v);
        worker_cross_numa.insert(chosen.worker_id, prev_cn.saturating_add(cross_numa_cnt));

        total_cross_numa_edges = total_cross_numa_edges.saturating_add(cross_numa_cnt);
        total_cross_llc_edges = total_cross_llc_edges.saturating_add(cross_llc_cnt);

        let task = ScheduledNodeTask {
            node_id: *node_id,
            wavefront_level: wf_level,
            assigned_worker_id: chosen.worker_id,
            assigned_cpu_id: chosen.cpu_id,
            assigned_numa_node: chosen.numa_node_id,
            start_us,
            finish_us,
            wcet_us: node.wcet_us,
            transfer_penalty_us: transfer_pen,
            cross_numa_inputs: cross_numa_cnt,
            cross_llc_inputs: cross_llc_cnt,
        };
        scheduled_by_node.insert(*node_id, task.clone());
        tasks.push(task);
    }

    let mut raw_makespan_us = 0u64;
    for t in &tasks {
        if t.finish_us > raw_makespan_us {
            raw_makespan_us = t.finish_us;
        }
    }
    let barrier_total_us = budget
        .sync_barrier_overhead_us
        .saturating_mul(dag.wavefront_count.saturating_sub(1) as u64);
    let makespan_us = raw_makespan_us.saturating_add(barrier_total_us);

    let period_duration_us = budget.period_duration_us();
    let safe_deadline_us = budget.safe_deadline_us();
    let meets_hard_deadline = makespan_us <= period_duration_us;
    let meets_safe_headroom = makespan_us <= safe_deadline_us;

    if policy.enforce_hard_deadline && !meets_hard_deadline {
        return Err(DspNumaScheduleError::HardDeadlineExceeded {
            makespan_us,
            period_us: period_duration_us,
        });
    }

    let mut worker_summaries: BTreeMap<u32, WorkerTimelineSummary> = BTreeMap::new();
    let mut max_busy = 0u64;
    let mut min_busy = u64::MAX;
    for w in &workers {
        let busy = worker_busy_us.get(&w.worker_id).copied().map_or(0, |v| v);
        let idle = makespan_us.saturating_sub(busy);
        let util_bps = if makespan_us > 0 {
            ((busy as u128).saturating_mul(10_000u128) / (makespan_us as u128)) as u32
        } else {
            0
        };
        if busy > max_busy {
            max_busy = busy;
        }
        if busy < min_busy {
            min_busy = busy;
        }
        worker_summaries.insert(
            w.worker_id,
            WorkerTimelineSummary {
                worker_id: w.worker_id,
                cpu_id: w.cpu_id,
                numa_node_id: w.numa_node_id,
                task_count: worker_task_count
                    .get(&w.worker_id)
                    .copied()
                    .map_or(0, |v| v),
                busy_us: busy,
                idle_us: idle,
                utilization_bps: util_bps.min(10_000),
                cross_numa_transfers: worker_cross_numa
                    .get(&w.worker_id)
                    .copied()
                    .map_or(0, |v| v),
            },
        );
    }

    let load_imbalance_bps = if max_busy > 0 && min_busy != u64::MAX {
        (((max_busy.saturating_sub(min_busy)) as u128).saturating_mul(10_000u128)
            / (max_busy as u128)) as u32
    } else {
        0
    };

    let speedup_milli = if makespan_us > 0 {
        dag.serial_wcet_us
            .saturating_mul(1_000)
            .checked_div(makespan_us)
            .map_or(1_000, |v| v)
    } else {
        1_000
    };

    let plan_fingerprint =
        compute_plan_fingerprint(&workers, &tasks, makespan_us, period_duration_us);

    Ok(ParallelSchedulePlan {
        workers,
        tasks,
        wavefront_count: dag.wavefront_count,
        makespan_us,
        serial_wcet_us: dag.serial_wcet_us,
        critical_path_us: dag.critical_path_us,
        period_duration_us,
        safe_deadline_us,
        speedup_milli,
        load_imbalance_bps,
        total_cross_numa_edges,
        total_cross_llc_edges,
        meets_hard_deadline,
        meets_safe_headroom,
        worker_summaries,
        critical_path_nodes: dag.critical_path_nodes,
        plan_fingerprint,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuntimeTelemetrySample {
    pub callback_index: u64,
    pub actual_makespan_us: u64,
    pub xrun_detected: bool,
    pub throttled_cpus: BTreeSet<u32>,
    pub hot_nodes_us: BTreeMap<u32, u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RebalanceAction {
    NoChange,
    MigrateWorkerFromThrottledCpu {
        worker_id: u32,
        old_cpu: u32,
        new_cpu: u32,
    },
    RecomputeGraphSchedule {
        reason_zh: String,
    },
    DegradeToReducedParallelism {
        target_workers: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleAuditReport {
    pub health_score_bps: u32,
    pub deadline_margin_us: i64,
    pub cross_numa_ratio_bps: u32,
    pub findings_zh: Vec<String>,
    pub recommended_actions: Vec<RebalanceAction>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleManifest {
    pub revision: u64,
    pub worker_count: u32,
    pub task_count: u32,
    pub makespan_us: u64,
    pub period_duration_us: u64,
    pub meets_hard_deadline: bool,
    pub plan_fingerprint: u64,
    pub manifest_checksum: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScheduleDiff {
    pub reassigned_nodes: BTreeMap<u32, (u32, u32)>,
    pub worker_cpu_changes: BTreeMap<u32, (u32, u32)>,
    pub makespan_delta_us: i64,
    pub cross_numa_edge_delta: i64,
}

pub fn diff_schedule_plans(
    old_plan: &ParallelSchedulePlan,
    new_plan: &ParallelSchedulePlan,
) -> ScheduleDiff {
    let mut old_node_worker: BTreeMap<u32, u32> = BTreeMap::new();
    for t in &old_plan.tasks {
        old_node_worker.insert(t.node_id, t.assigned_worker_id);
    }
    let mut reassigned_nodes: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    for t in &new_plan.tasks {
        if let Some(prev_w) = old_node_worker.get(&t.node_id) {
            if *prev_w != t.assigned_worker_id {
                reassigned_nodes.insert(t.node_id, (*prev_w, t.assigned_worker_id));
            }
        }
    }

    let mut old_worker_cpu: BTreeMap<u32, u32> = BTreeMap::new();
    for w in &old_plan.workers {
        old_worker_cpu.insert(w.worker_id, w.cpu_id);
    }
    let mut worker_cpu_changes: BTreeMap<u32, (u32, u32)> = BTreeMap::new();
    for w in &new_plan.workers {
        if let Some(prev_cpu) = old_worker_cpu.get(&w.worker_id) {
            if *prev_cpu != w.cpu_id {
                worker_cpu_changes.insert(w.worker_id, (*prev_cpu, w.cpu_id));
            }
        }
    }

    let makespan_delta_us =
        (new_plan.makespan_us as i64).saturating_sub(old_plan.makespan_us as i64);
    let cross_numa_edge_delta = (new_plan.total_cross_numa_edges as i64)
        .saturating_sub(old_plan.total_cross_numa_edges as i64);

    ScheduleDiff {
        reassigned_nodes,
        worker_cpu_changes,
        makespan_delta_us,
        cross_numa_edge_delta,
    }
}

fn compute_manifest_checksum(manifest: &ScheduleManifest) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv_mix_u64(h, manifest.revision);
    h = fnv_mix_u64(h, manifest.worker_count as u64);
    h = fnv_mix_u64(h, manifest.task_count as u64);
    h = fnv_mix_u64(h, manifest.makespan_us);
    h = fnv_mix_u64(h, manifest.period_duration_us);
    h = fnv_mix_u64(h, if manifest.meets_hard_deadline { 1 } else { 0 });
    h = fnv_mix_u64(h, manifest.plan_fingerprint);
    h
}

pub fn export_manifest(plan: &ParallelSchedulePlan, revision: u64) -> ScheduleManifest {
    let mut manifest = ScheduleManifest {
        revision,
        worker_count: plan.workers.len() as u32,
        task_count: plan.tasks.len() as u32,
        makespan_us: plan.makespan_us,
        period_duration_us: plan.period_duration_us,
        meets_hard_deadline: plan.meets_hard_deadline,
        plan_fingerprint: plan.plan_fingerprint,
        manifest_checksum: 0,
    };
    manifest.manifest_checksum = compute_manifest_checksum(&manifest);
    manifest
}

pub fn verify_manifest_integrity(manifest: &ScheduleManifest) -> Result<(), DspNumaScheduleError> {
    let actual = compute_manifest_checksum(manifest);
    if actual != manifest.manifest_checksum {
        return Err(DspNumaScheduleError::ManifestIntegrityMismatch {
            expected: manifest.manifest_checksum,
            actual,
        });
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct DspNumaScheduleEngine {
    topology: HardwareTopology,
    policy: AffinityPolicyConfig,
    budget: AudioRealtimeBudget,
    revision: u64,
    active_plan: Option<ParallelSchedulePlan>,
    xrun_streak: u32,
}

impl DspNumaScheduleEngine {
    pub fn new(
        topology: HardwareTopology,
        policy: AffinityPolicyConfig,
        budget: AudioRealtimeBudget,
    ) -> Result<Self, DspNumaScheduleError> {
        topology.validate()?;
        policy.validate()?;
        budget.validate()?;
        Ok(Self {
            topology,
            policy,
            budget,
            revision: 0,
            active_plan: None,
            xrun_streak: 0,
        })
    }

    pub fn compile_and_activate(
        &mut self,
        graph: &DspGraph,
    ) -> Result<&ParallelSchedulePlan, DspNumaScheduleError> {
        let plan = schedule_dsp_graph(&self.topology, &self.policy, &self.budget, graph)?;
        self.revision = self.revision.saturating_add(1);
        self.active_plan = Some(plan);
        self.xrun_streak = 0;
        match self.active_plan.as_ref() {
            Some(p) => Ok(p),
            None => Err(DspNumaScheduleError::EmptyGraph),
        }
    }

    pub fn active_plan(&self) -> Option<&ParallelSchedulePlan> {
        self.active_plan.as_ref()
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn export_active_manifest(&self) -> Result<ScheduleManifest, DspNumaScheduleError> {
        match &self.active_plan {
            Some(plan) => Ok(export_manifest(plan, self.revision)),
            None => Err(DspNumaScheduleError::EmptyGraph),
        }
    }

    pub fn audit_active_plan(
        &mut self,
        graph: &DspGraph,
        telemetry: Option<&RuntimeTelemetrySample>,
    ) -> Result<ScheduleAuditReport, DspNumaScheduleError> {
        let plan = match &self.active_plan {
            Some(p) => p.clone(),
            None => return Err(DspNumaScheduleError::EmptyGraph),
        };

        let mut health_score_bps = 10_000u32;
        let mut findings_zh: Vec<String> = Vec::new();
        let mut actions: Vec<RebalanceAction> = Vec::new();

        let deadline_margin_us =
            (plan.period_duration_us as i64).saturating_sub(plan.makespan_us as i64);

        if !plan.meets_hard_deadline {
            health_score_bps = health_score_bps.saturating_sub(4_500);
            findings_zh.push(format!(
                "并行调度总耗时 {} 微秒超过硬截止周期 {} 微秒，存在必然音频欠载风险",
                plan.makespan_us, plan.period_duration_us
            ));
            actions.push(RebalanceAction::RecomputeGraphSchedule {
                reason_zh: String::from("总耗时超出硬截止时间，需重算并行映射或提高缓冲帧数"),
            });
        } else if !plan.meets_safe_headroom {
            health_score_bps = health_score_bps.saturating_sub(1_500);
            findings_zh.push(format!(
                "并行调度总耗时 {} 微秒超出安全水位 {} 微秒，余量偏紧",
                plan.makespan_us, plan.safe_deadline_us
            ));
        }

        let total_edges = graph.edges.len() as u32;
        let cross_numa_ratio_bps = if total_edges > 0 {
            ((plan.total_cross_numa_edges as u128).saturating_mul(10_000u128)
                / (total_edges as u128)) as u32
        } else {
            0
        };
        if cross_numa_ratio_bps > 2_500 {
            health_score_bps = health_score_bps.saturating_sub(1_200);
            findings_zh.push(format!(
                "跨 NUMA 通信边占比过高（{:.1}%），建议收缩同子图节点至单 NUMA 域",
                (cross_numa_ratio_bps as f64) / 100.0
            ));
        }

        if plan.load_imbalance_bps > 3_500 && plan.workers.len() > 1 {
            health_score_bps = health_score_bps.saturating_sub(800);
            findings_zh.push(format!(
                "工作线程负载不均衡度为 {:.1}%，存在单核热点瓶颈",
                (plan.load_imbalance_bps as f64) / 100.0
            ));
        }

        if let Some(sample) = telemetry {
            if sample.xrun_detected {
                self.xrun_streak = self.xrun_streak.saturating_add(1);
                health_score_bps = health_score_bps.saturating_sub(2_500);
                findings_zh.push(format!(
                    "第 {} 次音频回调发生 XRun 欠载（实测耗时 {} 微秒，连续 {} 次）",
                    sample.callback_index, sample.actual_makespan_us, self.xrun_streak
                ));
                if self.xrun_streak >= 3 && plan.workers.len() > 2 {
                    actions.push(RebalanceAction::DegradeToReducedParallelism {
                        target_workers: (plan.workers.len() as u32).saturating_sub(1),
                    });
                }
            } else {
                self.xrun_streak = 0;
            }

            let mut used_cpus: BTreeSet<u32> = BTreeSet::new();
            for w in &plan.workers {
                used_cpus.insert(w.cpu_id);
            }
            for w in &plan.workers {
                if sample.throttled_cpus.contains(&w.cpu_id) {
                    health_score_bps = health_score_bps.saturating_sub(1_500);
                    findings_zh.push(format!(
                        "工作线程 {} 绑定的逻辑处理器 {} 触发热降频",
                        w.worker_id, w.cpu_id
                    ));
                    let mut replacement: Option<u32> = None;
                    for cand in self.topology.cpus.values() {
                        if cand.numa_node_id == w.numa_node_id
                            && !used_cpus.contains(&cand.cpu_id)
                            && !sample.throttled_cpus.contains(&cand.cpu_id)
                            && !cand.thermal_throttled
                            && (!self.policy.exclude_efficiency_cores_for_rt
                                || cand.core_class != CoreClass::Efficiency)
                        {
                            replacement = Some(cand.cpu_id);
                            break;
                        }
                    }
                    if let Some(new_cpu) = replacement {
                        used_cpus.insert(new_cpu);
                        actions.push(RebalanceAction::MigrateWorkerFromThrottledCpu {
                            worker_id: w.worker_id,
                            old_cpu: w.cpu_id,
                            new_cpu,
                        });
                    } else {
                        actions.push(RebalanceAction::RecomputeGraphSchedule {
                            reason_zh: format!(
                                "处理器 {} 热降频且同 NUMA 无空闲替代核，需全局重调度",
                                w.cpu_id
                            ),
                        });
                    }
                }
            }

            for (node_id, observed_us) in &sample.hot_nodes_us {
                if let Some(node) = graph.nodes.get(node_id) {
                    if *observed_us > node.wcet_us {
                        health_score_bps = health_score_bps.saturating_sub(600);
                        findings_zh.push(format!(
                            "DSP 节点 {} 实测耗时 {} 微秒超过预估最坏耗时 {} 微秒",
                            node_id, observed_us, node.wcet_us
                        ));
                    }
                }
            }
        }

        if actions.is_empty() {
            actions.push(RebalanceAction::NoChange);
        }
        if findings_zh.is_empty() {
            findings_zh.push(String::from("DSP 并行调度与 NUMA 亲和性绑定状态健康"));
        }

        Ok(ScheduleAuditReport {
            health_score_bps,
            deadline_margin_us,
            cross_numa_ratio_bps,
            findings_zh,
            recommended_actions: actions,
        })
    }

    pub fn relocate_worker_cpu(
        &mut self,
        worker_id: u32,
        new_cpu_id: u32,
    ) -> Result<WorkerPinAssignment, DspNumaScheduleError> {
        let new_cpu = match self.topology.cpus.get(&new_cpu_id) {
            Some(c) => c.clone(),
            None => {
                return Err(DspNumaScheduleError::InvalidCpuSpec {
                    cpu_id: new_cpu_id,
                    detail: String::from("目标逻辑处理器不存在"),
                });
            }
        };
        let plan = match self.active_plan.as_mut() {
            Some(p) => p,
            None => return Err(DspNumaScheduleError::EmptyGraph),
        };
        for w in &plan.workers {
            if w.worker_id != worker_id && w.cpu_id == new_cpu_id {
                return Err(DspNumaScheduleError::InvalidCpuSpec {
                    cpu_id: new_cpu_id,
                    detail: format!("目标处理器已被工作线程 {} 占用", w.worker_id),
                });
            }
        }
        let mut updated: Option<WorkerPinAssignment> = None;
        for w in &mut plan.workers {
            if w.worker_id == worker_id {
                let (mask_lo, mask_hi) = cpu_mask_for_id(new_cpu.cpu_id);
                w.cpu_id = new_cpu.cpu_id;
                w.physical_core_id = new_cpu.physical_core_id;
                w.numa_node_id = new_cpu.numa_node_id;
                w.llc_cluster_id = new_cpu.llc_cluster_id;
                w.core_class = new_cpu.core_class;
                w.cpu_affinity_mask_lo = mask_lo;
                w.cpu_affinity_mask_hi = mask_hi;
                w.numa_memory_bind_node = new_cpu.numa_node_id;
                updated = Some(w.clone());
                break;
            }
        }
        match updated {
            Some(w) => {
                plan.plan_fingerprint = compute_plan_fingerprint(
                    &plan.workers,
                    &plan.tasks,
                    plan.makespan_us,
                    plan.period_duration_us,
                );
                self.revision = self.revision.saturating_add(1);
                Ok(w)
            }
            None => Err(DspNumaScheduleError::WorkerNotFound(worker_id)),
        }
    }
}

#[cfg(test)]
mod tests;
