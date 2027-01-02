use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const BPS_SCALE: u64 = 10_000;
const MICROSECONDS_PER_SECOND: u64 = 1_000_000;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkerPoolSpecError {
    EmptyTopology,
    DuplicateLogicalCore {
        logical_id: u32,
    },
    InvalidCoreFrequency {
        logical_id: u32,
        base_mhz: u32,
        max_mhz: u32,
    },
    SmtSiblingNotFound {
        logical_id: u32,
        sibling_id: u32,
    },
    SmtSiblingSelfReference {
        logical_id: u32,
    },
    SmtSiblingAsymmetric {
        logical_id: u32,
        sibling_id: u32,
    },
    SmtSiblingPhysicalCoreMismatch {
        logical_id: u32,
        sibling_id: u32,
    },
    NoPerformanceCoreAvailable,
    InsufficientRealtimeCores {
        requested: usize,
        available: usize,
    },
    InvalidTimingSpec {
        reason: String,
    },
    EmptyTaskGraph,
    DuplicateTaskId {
        task_id: u32,
    },
    UnknownTaskDependency {
        task_id: u32,
        dependency_id: u32,
    },
    SelfTaskDependency {
        task_id: u32,
    },
    TaskGraphCycleDetected {
        involved_tasks: Vec<u32>,
    },
    NoEligibleWorkerForTask {
        task_id: u32,
    },
    EmptyWorkerPool,
    InvalidAuditThreshold {
        reason: String,
    },
}

impl fmt::Display for WorkerPoolSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => write!(f, "处理器拓扑为空，至少需要定义一个逻辑核心"),
            Self::DuplicateLogicalCore { logical_id } => {
                write!(f, "处理器拓扑中存在重复的逻辑核心编号 {}", logical_id)
            }
            Self::InvalidCoreFrequency {
                logical_id,
                base_mhz,
                max_mhz,
            } => write!(
                f,
                "逻辑核心 {} 频率配置无效：基准频率 {} MHz，最高睿频 {} MHz",
                logical_id, base_mhz, max_mhz
            ),
            Self::SmtSiblingNotFound {
                logical_id,
                sibling_id,
            } => write!(
                f,
                "逻辑核心 {} 声明的超线程兄弟核心 {} 在拓扑中不存在",
                logical_id, sibling_id
            ),
            Self::SmtSiblingSelfReference { logical_id } => {
                write!(f, "逻辑核心 {} 不能将自身设为超线程兄弟核心", logical_id)
            }
            Self::SmtSiblingAsymmetric {
                logical_id,
                sibling_id,
            } => write!(
                f,
                "逻辑核心 {} 与超线程兄弟核心 {} 的对称关系不一致",
                logical_id, sibling_id
            ),
            Self::SmtSiblingPhysicalCoreMismatch {
                logical_id,
                sibling_id,
            } => write!(
                f,
                "逻辑核心 {} 与超线程兄弟核心 {} 归属不同的物理核心",
                logical_id, sibling_id
            ),
            Self::NoPerformanceCoreAvailable => {
                write!(f, "当前拓扑中没有可用于实时音频绑核的性能核心")
            }
            Self::InsufficientRealtimeCores {
                requested,
                available,
            } => write!(
                f,
                "可用实时核心不足：请求 {} 个，但满足隔离策略的核心仅 {} 个",
                requested, available
            ),
            Self::InvalidTimingSpec { reason } => {
                write!(f, "音频块时序规范参数无效：{}", reason)
            }
            Self::EmptyTaskGraph => write!(f, "音频任务依赖图为空，无法执行调度分发"),
            Self::DuplicateTaskId { task_id } => {
                write!(f, "音频任务图中存在重复的任务编号 {}", task_id)
            }
            Self::UnknownTaskDependency {
                task_id,
                dependency_id,
            } => write!(
                f,
                "音频任务 {} 依赖了不存在的前置任务 {}",
                task_id, dependency_id
            ),
            Self::SelfTaskDependency { task_id } => {
                write!(f, "音频任务 {} 不能依赖自身", task_id)
            }
            Self::TaskGraphCycleDetected { involved_tasks } => write!(
                f,
                "音频任务依赖图存在环路，涉及任务编号 {:?}",
                involved_tasks
            ),
            Self::NoEligibleWorkerForTask { task_id } => {
                write!(f, "没有满足硬件亲和约束的工作线程可执行任务 {}", task_id)
            }
            Self::EmptyWorkerPool => write!(f, "音频工作池为空，无法分配任务队列"),
            Self::InvalidAuditThreshold { reason } => {
                write!(f, "实时审计阈值参数无效：{}", reason)
            }
        }
    }
}

impl Error for WorkerPoolSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoreClass {
    Performance,
    Efficiency,
    LowPowerEfficiency,
}

impl CoreClass {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Performance => "性能核",
            Self::Efficiency => "能效核",
            Self::LowPowerEfficiency => "超低功耗能效核",
        }
    }

    pub fn is_performance(self) -> bool {
        matches!(self, Self::Performance)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalCoreDescriptor {
    pub logical_id: u32,
    pub physical_core_id: u32,
    pub numa_node: u16,
    pub cluster_id: u16,
    pub core_class: CoreClass,
    pub smt_sibling_id: Option<u32>,
    pub base_freq_mhz: u32,
    pub max_turbo_mhz: u32,
    pub l2_cache_kb: u32,
    pub supports_rt_pinning: bool,
}

impl LogicalCoreDescriptor {
    pub fn is_primary_smt_thread(&self) -> bool {
        match self.smt_sibling_id {
            Some(sibling_id) => self.logical_id < sibling_id,
            None => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologySummary {
    pub total_logical_cores: usize,
    pub total_physical_cores: usize,
    pub performance_physical_cores: usize,
    pub performance_logical_cores: usize,
    pub efficiency_logical_cores: usize,
    pub low_power_efficiency_logical_cores: usize,
    pub smt_enabled: bool,
    pub is_heterogeneous: bool,
    pub numa_nodes: BTreeSet<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuTopologyModel {
    cores: BTreeMap<u32, LogicalCoreDescriptor>,
    physical_to_logical: BTreeMap<u32, Vec<u32>>,
}

impl CpuTopologyModel {
    pub fn build(descriptors: Vec<LogicalCoreDescriptor>) -> Result<Self, WorkerPoolSpecError> {
        if descriptors.is_empty() {
            return Err(WorkerPoolSpecError::EmptyTopology);
        }

        let mut cores = BTreeMap::new();
        for desc in descriptors {
            if desc.base_freq_mhz == 0 || desc.max_turbo_mhz < desc.base_freq_mhz {
                return Err(WorkerPoolSpecError::InvalidCoreFrequency {
                    logical_id: desc.logical_id,
                    base_mhz: desc.base_freq_mhz,
                    max_mhz: desc.max_turbo_mhz,
                });
            }
            if cores.insert(desc.logical_id, desc.clone()).is_some() {
                return Err(WorkerPoolSpecError::DuplicateLogicalCore {
                    logical_id: desc.logical_id,
                });
            }
        }

        let mut physical_to_logical: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
        for desc in cores.values() {
            if let Some(sibling_id) = desc.smt_sibling_id {
                if sibling_id == desc.logical_id {
                    return Err(WorkerPoolSpecError::SmtSiblingSelfReference {
                        logical_id: desc.logical_id,
                    });
                }
                let sibling =
                    cores
                        .get(&sibling_id)
                        .ok_or(WorkerPoolSpecError::SmtSiblingNotFound {
                            logical_id: desc.logical_id,
                            sibling_id,
                        })?;
                if sibling.smt_sibling_id != Some(desc.logical_id) {
                    return Err(WorkerPoolSpecError::SmtSiblingAsymmetric {
                        logical_id: desc.logical_id,
                        sibling_id,
                    });
                }
                if sibling.physical_core_id != desc.physical_core_id {
                    return Err(WorkerPoolSpecError::SmtSiblingPhysicalCoreMismatch {
                        logical_id: desc.logical_id,
                        sibling_id,
                    });
                }
            }
            physical_to_logical
                .entry(desc.physical_core_id)
                .or_default()
                .push(desc.logical_id);
        }

        for logicals in physical_to_logical.values_mut() {
            logicals.sort_unstable();
        }

        Ok(Self {
            cores,
            physical_to_logical,
        })
    }

    pub fn cores(&self) -> &BTreeMap<u32, LogicalCoreDescriptor> {
        &self.cores
    }

    pub fn get_core(&self, logical_id: u32) -> Option<&LogicalCoreDescriptor> {
        self.cores.get(&logical_id)
    }

    pub fn physical_to_logical(&self) -> &BTreeMap<u32, Vec<u32>> {
        &self.physical_to_logical
    }

    pub fn summary(&self) -> TopologySummary {
        let mut perf_physical = BTreeSet::new();
        let mut perf_logical = 0usize;
        let mut eff_logical = 0usize;
        let mut lpe_logical = 0usize;
        let mut smt_enabled = false;
        let mut numa_nodes = BTreeSet::new();
        let mut observed_classes = BTreeSet::new();

        for desc in self.cores.values() {
            numa_nodes.insert(desc.numa_node);
            observed_classes.insert(desc.core_class);
            if desc.smt_sibling_id.is_some() {
                smt_enabled = true;
            }
            match desc.core_class {
                CoreClass::Performance => {
                    perf_logical += 1;
                    perf_physical.insert(desc.physical_core_id);
                }
                CoreClass::Efficiency => {
                    eff_logical += 1;
                }
                CoreClass::LowPowerEfficiency => {
                    lpe_logical += 1;
                }
            }
        }

        TopologySummary {
            total_logical_cores: self.cores.len(),
            total_physical_cores: self.physical_to_logical.len(),
            performance_physical_cores: perf_physical.len(),
            performance_logical_cores: perf_logical,
            efficiency_logical_cores: eff_logical,
            low_power_efficiency_logical_cores: lpe_logical,
            smt_enabled,
            is_heterogeneous: observed_classes.len() > 1,
            numa_nodes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadRole {
    AudioCallbackMaster,
    RealtimeDspWorker,
    BackgroundPreloadWorker,
    UiAndMeteringWorker,
}

impl ThreadRole {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::AudioCallbackMaster => "主音频回调线程",
            Self::RealtimeDspWorker => "实时信号处理工作线程",
            Self::BackgroundPreloadWorker => "后台预读流线程",
            Self::UiAndMeteringWorker => "界面与电平表线程",
        }
    }

    pub fn is_realtime(self) -> bool {
        matches!(self, Self::AudioCallbackMaster | Self::RealtimeDspWorker)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtPriorityClass {
    AudioCritical,
    AudioWorkerHigh,
    NormalInteractive,
    BackgroundLow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsRtPrioritySpec {
    pub priority_class: RtPriorityClass,
    pub posix_fifo_priority: u8,
    pub windows_mmcss_profile: String,
    pub macos_workgroup_tier: u8,
    pub lock_memory_pages: bool,
    pub disable_power_throttling: bool,
}

impl OsRtPrioritySpec {
    pub fn for_role(role: ThreadRole) -> Self {
        match role {
            ThreadRole::AudioCallbackMaster => Self {
                priority_class: RtPriorityClass::AudioCritical,
                posix_fifo_priority: 85,
                windows_mmcss_profile: String::from("专业音频关键回调"),
                macos_workgroup_tier: 4,
                lock_memory_pages: true,
                disable_power_throttling: true,
            },
            ThreadRole::RealtimeDspWorker => Self {
                priority_class: RtPriorityClass::AudioWorkerHigh,
                posix_fifo_priority: 80,
                windows_mmcss_profile: String::from("专业音频工作池"),
                macos_workgroup_tier: 3,
                lock_memory_pages: true,
                disable_power_throttling: true,
            },
            ThreadRole::UiAndMeteringWorker => Self {
                priority_class: RtPriorityClass::NormalInteractive,
                posix_fifo_priority: 0,
                windows_mmcss_profile: String::from("常规交互渲染"),
                macos_workgroup_tier: 1,
                lock_memory_pages: false,
                disable_power_throttling: false,
            },
            ThreadRole::BackgroundPreloadWorker => Self {
                priority_class: RtPriorityClass::BackgroundLow,
                posix_fifo_priority: 0,
                windows_mmcss_profile: String::from("后台低优磁盘流"),
                macos_workgroup_tier: 0,
                lock_memory_pages: false,
                disable_power_throttling: false,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtAvoidancePolicy {
    StrictPhysicalIsolation,
    PreferPrimaryLogicalOnly,
    OverflowToEfficiencyBeforeSmt,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityMask {
    cores: BTreeSet<u32>,
}

impl AffinityMask {
    pub fn from_cores<I: IntoIterator<Item = u32>>(iter: I) -> Self {
        Self {
            cores: iter.into_iter().collect(),
        }
    }

    pub fn single(core_id: u32) -> Self {
        let mut cores = BTreeSet::new();
        cores.insert(core_id);
        Self { cores }
    }

    pub fn cores(&self) -> &BTreeSet<u32> {
        &self.cores
    }

    pub fn contains(&self, core_id: u32) -> bool {
        self.cores.contains(&core_id)
    }

    pub fn core_count(&self) -> usize {
        self.cores.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cores.is_empty()
    }

    pub fn is_disjoint(&self, other: &Self) -> bool {
        self.cores.is_disjoint(&other.cores)
    }

    pub fn intersection(&self, other: &Self) -> Self {
        Self {
            cores: self.cores.intersection(&other.cores).copied().collect(),
        }
    }

    pub fn bit_words(&self) -> Vec<u64> {
        let Some(&max_id) = self.cores.iter().next_back() else {
            return Vec::new();
        };
        let word_count = (max_id as usize / 64) + 1;
        let mut words = vec![0u64; word_count];
        for &core_id in &self.cores {
            let word_idx = core_id as usize / 64;
            let bit_idx = core_id as usize % 64;
            words[word_idx] |= 1u64 << bit_idx;
        }
        words
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityPlanConfig {
    pub realtime_dsp_worker_count: usize,
    pub smt_policy: SmtAvoidancePolicy,
    pub forbid_realtime_on_efficiency_cores: bool,
    pub reserved_os_cores: BTreeSet<u32>,
    pub preferred_numa_node: Option<u16>,
    pub include_background_preload_binding: bool,
    pub include_ui_metering_binding: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerThreadBinding {
    pub worker_id: u32,
    pub role: ThreadRole,
    pub assigned_cores: AffinityMask,
    pub primary_core: u32,
    pub primary_core_class: CoreClass,
    pub priority_spec: OsRtPrioritySpec,
    pub excluded_smt_sibling: Option<u32>,
    pub numa_node: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityDiagnostic {
    pub severity: AuditSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityAllocationPlan {
    pub bindings: Vec<WorkerThreadBinding>,
    pub realtime_mask: AffinityMask,
    pub background_mask: AffinityMask,
    pub excluded_smt_siblings: BTreeSet<u32>,
    pub p_core_e_core_isolated: bool,
    pub smt_conflict_free: bool,
    pub diagnostics: Vec<AffinityDiagnostic>,
}

fn core_selection_rank(
    desc: &LogicalCoreDescriptor,
    preferred_numa: Option<u16>,
) -> (u8, u16, u8, u32, u32) {
    let numa_penalty = match preferred_numa {
        Some(target) if desc.numa_node == target => 0,
        Some(_) => 1,
        None => 0,
    };
    let smt_penalty = if desc.is_primary_smt_thread() { 0 } else { 1 };
    let freq_score = u32::MAX.saturating_sub(desc.max_turbo_mhz);
    (
        numa_penalty,
        desc.numa_node,
        smt_penalty,
        freq_score,
        desc.logical_id,
    )
}

pub fn plan_worker_pool_affinity(
    topology: &CpuTopologyModel,
    config: &AffinityPlanConfig,
) -> Result<AffinityAllocationPlan, WorkerPoolSpecError> {
    let mut perf_primary: Vec<&LogicalCoreDescriptor> = Vec::new();
    let mut perf_secondary: Vec<&LogicalCoreDescriptor> = Vec::new();
    let mut eff_cores: Vec<&LogicalCoreDescriptor> = Vec::new();
    let mut lpe_cores: Vec<&LogicalCoreDescriptor> = Vec::new();

    for desc in topology.cores().values() {
        if config.reserved_os_cores.contains(&desc.logical_id) {
            continue;
        }
        match desc.core_class {
            CoreClass::Performance => {
                if desc.supports_rt_pinning {
                    if desc.is_primary_smt_thread() {
                        perf_primary.push(desc);
                    } else {
                        perf_secondary.push(desc);
                    }
                }
            }
            CoreClass::Efficiency => eff_cores.push(desc),
            CoreClass::LowPowerEfficiency => lpe_cores.push(desc),
        }
    }

    perf_primary.sort_by_key(|d| core_selection_rank(d, config.preferred_numa_node));
    perf_secondary.sort_by_key(|d| core_selection_rank(d, config.preferred_numa_node));
    eff_cores.sort_by_key(|d| core_selection_rank(d, config.preferred_numa_node));
    lpe_cores.sort_by_key(|d| core_selection_rank(d, config.preferred_numa_node));

    if perf_primary.is_empty() && perf_secondary.is_empty() {
        return Err(WorkerPoolSpecError::NoPerformanceCoreAvailable);
    }

    let total_rt_needed = 1 + config.realtime_dsp_worker_count;
    let mut rt_candidates: Vec<&LogicalCoreDescriptor> = Vec::new();
    rt_candidates.extend(perf_primary.iter().copied());

    match config.smt_policy {
        SmtAvoidancePolicy::StrictPhysicalIsolation => {}
        SmtAvoidancePolicy::PreferPrimaryLogicalOnly => {
            rt_candidates.extend(perf_secondary.iter().copied());
            if !config.forbid_realtime_on_efficiency_cores {
                rt_candidates.extend(eff_cores.iter().copied().filter(|d| d.supports_rt_pinning));
            }
        }
        SmtAvoidancePolicy::OverflowToEfficiencyBeforeSmt => {
            if !config.forbid_realtime_on_efficiency_cores {
                rt_candidates.extend(eff_cores.iter().copied().filter(|d| d.supports_rt_pinning));
            }
            rt_candidates.extend(perf_secondary.iter().copied());
        }
    }

    if rt_candidates.len() < total_rt_needed {
        return Err(WorkerPoolSpecError::InsufficientRealtimeCores {
            requested: total_rt_needed,
            available: rt_candidates.len(),
        });
    }

    let mut bindings = Vec::new();
    let mut rt_core_ids = BTreeSet::new();
    let mut excluded_smt_siblings = BTreeSet::new();
    let mut used_physical_cores = BTreeSet::new();
    let mut diagnostics = Vec::new();
    let mut smt_conflict_free = true;

    for (idx, desc) in rt_candidates.into_iter().take(total_rt_needed).enumerate() {
        let role = if idx == 0 {
            ThreadRole::AudioCallbackMaster
        } else {
            ThreadRole::RealtimeDspWorker
        };

        if !used_physical_cores.insert(desc.physical_core_id) {
            smt_conflict_free = false;
            diagnostics.push(AffinityDiagnostic {
                severity: AuditSeverity::Warning,
                message: format!(
                    "{}（工作线程 {}）共享物理核心 {} 的超线程资源，高负载下可能引发执行端口竞争",
                    role.display_name(),
                    idx,
                    desc.physical_core_id
                ),
            });
        }

        let excluded_sibling = if let Some(sibling_id) = desc.smt_sibling_id {
            if !rt_core_ids.contains(&sibling_id)
                && matches!(
                    config.smt_policy,
                    SmtAvoidancePolicy::StrictPhysicalIsolation
                        | SmtAvoidancePolicy::PreferPrimaryLogicalOnly
                )
            {
                excluded_smt_siblings.insert(sibling_id);
                Some(sibling_id)
            } else {
                None
            }
        } else {
            None
        };

        if !desc.core_class.is_performance() {
            diagnostics.push(AffinityDiagnostic {
                severity: AuditSeverity::Warning,
                message: format!(
                    "{}（工作线程 {}）溢流分配至{}（逻辑核 {}），建议降低并发池规模以保持纯性能核隔离",
                    role.display_name(),
                    idx,
                    desc.core_class.display_name(),
                    desc.logical_id
                ),
            });
        }

        rt_core_ids.insert(desc.logical_id);
        bindings.push(WorkerThreadBinding {
            worker_id: idx as u32,
            role,
            assigned_cores: AffinityMask::single(desc.logical_id),
            primary_core: desc.logical_id,
            primary_core_class: desc.core_class,
            priority_spec: OsRtPrioritySpec::for_role(role),
            excluded_smt_sibling: excluded_sibling,
            numa_node: desc.numa_node,
        });
    }

    for core_id in &rt_core_ids {
        excluded_smt_siblings.remove(core_id);
    }

    let mut bg_pool: Vec<&LogicalCoreDescriptor> = Vec::new();
    for desc in eff_cores.iter().chain(lpe_cores.iter()) {
        if !rt_core_ids.contains(&desc.logical_id)
            && !excluded_smt_siblings.contains(&desc.logical_id)
        {
            bg_pool.push(*desc);
        }
    }
    if bg_pool.is_empty() {
        for desc in topology.cores().values() {
            if !rt_core_ids.contains(&desc.logical_id)
                && !excluded_smt_siblings.contains(&desc.logical_id)
            {
                bg_pool.push(desc);
            }
        }
    }

    let mut bg_core_ids = BTreeSet::new();
    let mut next_worker_id = bindings.len() as u32;

    if config.include_ui_metering_binding {
        if let Some(first_bg) = bg_pool.first() {
            let mask_ids: Vec<u32> = bg_pool.iter().map(|d| d.logical_id).collect();
            for &id in &mask_ids {
                bg_core_ids.insert(id);
            }
            bindings.push(WorkerThreadBinding {
                worker_id: next_worker_id,
                role: ThreadRole::UiAndMeteringWorker,
                assigned_cores: AffinityMask::from_cores(mask_ids),
                primary_core: first_bg.logical_id,
                primary_core_class: first_bg.core_class,
                priority_spec: OsRtPrioritySpec::for_role(ThreadRole::UiAndMeteringWorker),
                excluded_smt_sibling: None,
                numa_node: first_bg.numa_node,
            });
            next_worker_id += 1;
        } else {
            diagnostics.push(AffinityDiagnostic {
                severity: AuditSeverity::Warning,
                message: String::from(
                    "未能为界面与电平表线程分配独立后台核心，将回退至操作系统默认调度",
                ),
            });
        }
    }

    if config.include_background_preload_binding {
        if let Some(last_bg) = bg_pool.last() {
            let mask_ids: Vec<u32> = bg_pool.iter().map(|d| d.logical_id).collect();
            for &id in &mask_ids {
                bg_core_ids.insert(id);
            }
            bindings.push(WorkerThreadBinding {
                worker_id: next_worker_id,
                role: ThreadRole::BackgroundPreloadWorker,
                assigned_cores: AffinityMask::from_cores(mask_ids),
                primary_core: last_bg.logical_id,
                primary_core_class: last_bg.core_class,
                priority_spec: OsRtPrioritySpec::for_role(ThreadRole::BackgroundPreloadWorker),
                excluded_smt_sibling: None,
                numa_node: last_bg.numa_node,
            });
        } else {
            diagnostics.push(AffinityDiagnostic {
                severity: AuditSeverity::Warning,
                message: String::from(
                    "未能为后台预读流线程分配独立后台核心，将回退至操作系统默认调度",
                ),
            });
        }
    }

    let realtime_mask = AffinityMask::from_cores(rt_core_ids);
    let background_mask = AffinityMask::from_cores(bg_core_ids);

    let all_rt_on_p = bindings
        .iter()
        .filter(|b| b.role.is_realtime())
        .all(|b| b.primary_core_class.is_performance());
    let no_bg_on_rt = realtime_mask.is_disjoint(&background_mask);
    let p_core_e_core_isolated = all_rt_on_p && no_bg_on_rt;

    if diagnostics.is_empty() {
        diagnostics.push(AffinityDiagnostic {
            severity: AuditSeverity::Info,
            message: format!(
                "已完成实时音频池亲和绑核规划：{} 个实时线程独占性能核，屏蔽 {} 个超线程兄弟核",
                total_rt_needed,
                excluded_smt_siblings.len()
            ),
        });
    }

    Ok(AffinityAllocationPlan {
        bindings,
        realtime_mask,
        background_mask,
        excluded_smt_siblings,
        p_core_e_core_isolated,
        smt_conflict_free,
        diagnostics,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DispatchStrategy {
    LongestProcessingTimeFirst,
    EarliestDeadlineFirst,
    CriticalPathHybrid,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioGraphTask {
    pub task_id: u32,
    pub track_group_id: u32,
    pub estimated_us: u64,
    pub relative_deadline_us: u64,
    pub dependencies: BTreeSet<u32>,
    pub requires_p_core: bool,
    pub preferred_numa_node: Option<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerSlotProfile {
    pub worker_id: u32,
    pub core_class: CoreClass,
    pub numa_node: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerQueueState {
    pub worker_id: u32,
    pub core_class: CoreClass,
    pub numa_node: u16,
    pub queued_tasks: Vec<u32>,
    pub accumulated_load_us: u64,
    pub steal_count_in: u32,
    pub steal_count_out: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkStealingPolicy {
    pub imbalance_threshold_us: u64,
    pub min_victim_queue_len: usize,
    pub max_steals_per_block: u32,
    pub prefer_same_numa_steal: bool,
    pub forbid_stealing_p_core_task_to_e_core: bool,
}

impl Default for WorkStealingPolicy {
    fn default() -> Self {
        Self {
            imbalance_threshold_us: 150,
            min_victim_queue_len: 2,
            max_steals_per_block: 16,
            prefer_same_numa_steal: true,
            forbid_stealing_p_core_task_to_e_core: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StealTransferRecord {
    pub task_id: u32,
    pub from_worker_id: u32,
    pub to_worker_id: u32,
    pub task_cost_us: u64,
    pub same_numa: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockDispatchSchedule {
    pub strategy: DispatchStrategy,
    pub dispatch_order: Vec<u32>,
    pub critical_path_us_by_task: BTreeMap<u32, u64>,
    pub worker_queues: BTreeMap<u32, WorkerQueueState>,
    pub steal_transfers: Vec<StealTransferRecord>,
    pub makespan_us: u64,
    pub load_balance_ratio_bps: u32,
}

fn validate_and_toposort_tasks(
    tasks: &[AudioGraphTask],
) -> Result<(BTreeMap<u32, &AudioGraphTask>, Vec<u32>, BTreeMap<u32, u64>), WorkerPoolSpecError> {
    if tasks.is_empty() {
        return Err(WorkerPoolSpecError::EmptyTaskGraph);
    }

    let mut task_map: BTreeMap<u32, &AudioGraphTask> = BTreeMap::new();
    for task in tasks {
        if task_map.insert(task.task_id, task).is_some() {
            return Err(WorkerPoolSpecError::DuplicateTaskId {
                task_id: task.task_id,
            });
        }
    }

    let mut dependents: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    let mut in_degree: BTreeMap<u32, usize> = BTreeMap::new();
    for task in tasks {
        in_degree.insert(task.task_id, task.dependencies.len());
        dependents.entry(task.task_id).or_default();
        for &dep_id in &task.dependencies {
            if dep_id == task.task_id {
                return Err(WorkerPoolSpecError::SelfTaskDependency {
                    task_id: task.task_id,
                });
            }
            if !task_map.contains_key(&dep_id) {
                return Err(WorkerPoolSpecError::UnknownTaskDependency {
                    task_id: task.task_id,
                    dependency_id: dep_id,
                });
            }
            dependents.entry(dep_id).or_default().push(task.task_id);
        }
    }

    let mut ready = VecDeque::new();
    for (&task_id, &deg) in &in_degree {
        if deg == 0 {
            ready.push_back(task_id);
        }
    }

    let mut topo_order = Vec::with_capacity(tasks.len());
    while let Some(current) = ready.pop_front() {
        topo_order.push(current);
        if let Some(children) = dependents.get(&current) {
            for &child in children {
                if let Some(deg) = in_degree.get_mut(&child) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        ready.push_back(child);
                    }
                }
            }
        }
    }

    if topo_order.len() != tasks.len() {
        let involved: Vec<u32> = in_degree
            .into_iter()
            .filter_map(|(id, deg)| if deg > 0 { Some(id) } else { None })
            .collect();
        return Err(WorkerPoolSpecError::TaskGraphCycleDetected {
            involved_tasks: involved,
        });
    }

    let mut critical_path: BTreeMap<u32, u64> = BTreeMap::new();
    for &task_id in topo_order.iter().rev() {
        let task_cost = task_map.get(&task_id).map(|t| t.estimated_us).unwrap_or(0);
        let max_child_cp = dependents
            .get(&task_id)
            .map(|children| {
                children
                    .iter()
                    .filter_map(|c| critical_path.get(c).copied())
                    .max()
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        critical_path.insert(task_id, task_cost.saturating_add(max_child_cp));
    }

    Ok((task_map, topo_order, critical_path))
}

pub fn schedule_audio_block_tasks(
    workers: &[WorkerSlotProfile],
    tasks: &[AudioGraphTask],
    strategy: DispatchStrategy,
    steal_policy: &WorkStealingPolicy,
) -> Result<BlockDispatchSchedule, WorkerPoolSpecError> {
    if workers.is_empty() {
        return Err(WorkerPoolSpecError::EmptyWorkerPool);
    }

    let (task_map, topo_order, critical_path) = validate_and_toposort_tasks(tasks)?;

    let mut depth_map: BTreeMap<u32, u32> = BTreeMap::new();
    for &task_id in &topo_order {
        let depth = task_map
            .get(&task_id)
            .map(|t| {
                t.dependencies
                    .iter()
                    .filter_map(|d| depth_map.get(d).copied())
                    .max()
                    .map(|m| m + 1)
                    .unwrap_or(0)
            })
            .unwrap_or(0);
        depth_map.insert(task_id, depth);
    }

    let mut dispatch_order = topo_order;
    dispatch_order.sort_by(|a, b| {
        let da = depth_map.get(a).copied().unwrap_or(0);
        let db = depth_map.get(b).copied().unwrap_or(0);
        let ta = task_map.get(a).copied();
        let tb = task_map.get(b).copied();
        let cpa = critical_path.get(a).copied().unwrap_or(0);
        let cpb = critical_path.get(b).copied().unwrap_or(0);

        da.cmp(&db).then_with(|| match (ta, tb) {
            (Some(lhs), Some(rhs)) => match strategy {
                DispatchStrategy::LongestProcessingTimeFirst => rhs
                    .estimated_us
                    .cmp(&lhs.estimated_us)
                    .then_with(|| lhs.task_id.cmp(&rhs.task_id)),
                DispatchStrategy::EarliestDeadlineFirst => lhs
                    .relative_deadline_us
                    .cmp(&rhs.relative_deadline_us)
                    .then_with(|| rhs.estimated_us.cmp(&lhs.estimated_us))
                    .then_with(|| lhs.task_id.cmp(&rhs.task_id)),
                DispatchStrategy::CriticalPathHybrid => cpb
                    .cmp(&cpa)
                    .then_with(|| lhs.relative_deadline_us.cmp(&rhs.relative_deadline_us))
                    .then_with(|| rhs.estimated_us.cmp(&lhs.estimated_us))
                    .then_with(|| lhs.task_id.cmp(&rhs.task_id)),
            },
            _ => a.cmp(b),
        })
    });

    let mut worker_queues: BTreeMap<u32, WorkerQueueState> = BTreeMap::new();
    for w in workers {
        worker_queues.insert(
            w.worker_id,
            WorkerQueueState {
                worker_id: w.worker_id,
                core_class: w.core_class,
                numa_node: w.numa_node,
                queued_tasks: Vec::new(),
                accumulated_load_us: 0,
                steal_count_in: 0,
                steal_count_out: 0,
            },
        );
    }

    for &task_id in &dispatch_order {
        let Some(task) = task_map.get(&task_id).copied() else {
            continue;
        };

        let chosen_worker_id = worker_queues
            .values()
            .filter(|wq| !task.requires_p_core || wq.core_class.is_performance())
            .min_by_key(|wq| {
                let numa_penalty = match task.preferred_numa_node {
                    Some(pref) if wq.numa_node == pref => 0u8,
                    Some(_) => 1u8,
                    None => 0u8,
                };
                let class_penalty = if wq.core_class.is_performance() {
                    0u8
                } else {
                    1u8
                };
                (
                    numa_penalty,
                    wq.accumulated_load_us,
                    class_penalty,
                    wq.queued_tasks.len(),
                    wq.worker_id,
                )
            })
            .map(|wq| wq.worker_id)
            .ok_or(WorkerPoolSpecError::NoEligibleWorkerForTask { task_id })?;

        if let Some(wq) = worker_queues.get_mut(&chosen_worker_id) {
            wq.queued_tasks.push(task_id);
            wq.accumulated_load_us = wq.accumulated_load_us.saturating_add(task.estimated_us);
        }
    }

    let mut steal_transfers = Vec::new();
    let mut steals_performed = 0u32;

    while steals_performed < steal_policy.max_steals_per_block {
        let mut thief_candidates: Vec<(u32, u64, CoreClass, u16, usize)> = worker_queues
            .values()
            .map(|wq| {
                (
                    wq.worker_id,
                    wq.accumulated_load_us,
                    wq.core_class,
                    wq.numa_node,
                    wq.queued_tasks.len(),
                )
            })
            .collect();
        thief_candidates.sort_by_key(|(id, load, _, _, qlen)| (*load, *qlen, *id));

        let mut selected_transfer = None;
        for (thief_id, thief_load, thief_class, thief_numa, _) in thief_candidates {
            let victim_candidate = worker_queues
                .values()
                .filter(|wq| {
                    wq.worker_id != thief_id
                        && wq.queued_tasks.len() >= steal_policy.min_victim_queue_len
                        && wq.accumulated_load_us.saturating_sub(thief_load)
                            >= steal_policy.imbalance_threshold_us
                })
                .filter_map(|wq| {
                    let tail_task_id = *wq.queued_tasks.last()?;
                    let tail_task = task_map.get(&tail_task_id).copied()?;
                    if steal_policy.forbid_stealing_p_core_task_to_e_core
                        && tail_task.requires_p_core
                        && !thief_class.is_performance()
                    {
                        return None;
                    }
                    let new_victim_load = wq
                        .accumulated_load_us
                        .saturating_sub(tail_task.estimated_us);
                    let new_thief_load = thief_load.saturating_add(tail_task.estimated_us);
                    let current_gap = wq.accumulated_load_us.saturating_sub(thief_load);
                    let new_gap = new_victim_load.abs_diff(new_thief_load);
                    if new_gap >= current_gap {
                        return None;
                    }
                    let same_numa = wq.numa_node == thief_numa;
                    let numa_bonus = if steal_policy.prefer_same_numa_steal && same_numa {
                        1u8
                    } else {
                        0u8
                    };
                    Some((
                        numa_bonus,
                        current_gap.saturating_sub(new_gap),
                        wq.worker_id,
                        tail_task_id,
                        tail_task.estimated_us,
                        same_numa,
                    ))
                })
                .max_by_key(|(numa_bonus, gain, victim_id, _, _, _)| {
                    (*numa_bonus, *gain, u32::MAX.saturating_sub(*victim_id))
                });

            if let Some((_, _, victim_id, stolen_task_id, task_cost_us, same_numa)) =
                victim_candidate
            {
                selected_transfer =
                    Some((thief_id, victim_id, stolen_task_id, task_cost_us, same_numa));
                break;
            }
        }

        let Some((thief_id, victim_id, stolen_task_id, task_cost_us, same_numa)) =
            selected_transfer
        else {
            break;
        };

        if let Some(victim) = worker_queues.get_mut(&victim_id) {
            let _ = victim.queued_tasks.pop();
            victim.accumulated_load_us = victim.accumulated_load_us.saturating_sub(task_cost_us);
            victim.steal_count_out += 1;
        }
        if let Some(thief) = worker_queues.get_mut(&thief_id) {
            thief.queued_tasks.push(stolen_task_id);
            thief.accumulated_load_us = thief.accumulated_load_us.saturating_add(task_cost_us);
            thief.steal_count_in += 1;
        }

        let numa_desc = if same_numa {
            "同节点缓存局部窃取"
        } else {
            "跨节点负载均衡窃取"
        };
        steal_transfers.push(StealTransferRecord {
            task_id: stolen_task_id,
            from_worker_id: victim_id,
            to_worker_id: thief_id,
            task_cost_us,
            same_numa,
            reason: format!(
                "工作线程 {} 从高负载线程 {} 队尾窃取任务 {}（耗时 {} 微秒，{}）",
                thief_id, victim_id, stolen_task_id, task_cost_us, numa_desc
            ),
        });
        steals_performed += 1;
    }

    let makespan_us = worker_queues
        .values()
        .map(|wq| wq.accumulated_load_us)
        .max()
        .unwrap_or(0);
    let total_load_us: u64 = worker_queues
        .values()
        .map(|wq| wq.accumulated_load_us)
        .sum();
    let worker_count = worker_queues.len() as u64;
    let load_balance_ratio_bps = if makespan_us == 0 || worker_count == 0 {
        BPS_SCALE as u32
    } else {
        let ratio =
            total_load_us.saturating_mul(BPS_SCALE) / (makespan_us.saturating_mul(worker_count));
        ratio.min(BPS_SCALE) as u32
    };

    Ok(BlockDispatchSchedule {
        strategy,
        dispatch_order,
        critical_path_us_by_task: critical_path,
        worker_queues,
        steal_transfers,
        makespan_us,
        load_balance_ratio_bps,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioBlockTimingSpec {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub safety_margin_bps: u32,
}

impl AudioBlockTimingSpec {
    pub fn validate(&self) -> Result<(), WorkerPoolSpecError> {
        if self.sample_rate_hz < 8_000 || self.sample_rate_hz > 768_000 {
            return Err(WorkerPoolSpecError::InvalidTimingSpec {
                reason: format!("采样率 {} Hz 超出支持的音频范围", self.sample_rate_hz),
            });
        }
        if self.buffer_frames == 0 || self.buffer_frames > 16_384 {
            return Err(WorkerPoolSpecError::InvalidTimingSpec {
                reason: format!("缓冲区帧数 {} 超出有效范围", self.buffer_frames),
            });
        }
        if self.safety_margin_bps == 0 || self.safety_margin_bps > BPS_SCALE as u32 {
            return Err(WorkerPoolSpecError::InvalidTimingSpec {
                reason: format!(
                    "安全水位万分比 {} 必须位于 1 至 10000 之间",
                    self.safety_margin_bps
                ),
            });
        }
        Ok(())
    }

    pub fn block_budget_us(&self) -> u64 {
        (self.buffer_frames as u64).saturating_mul(MICROSECONDS_PER_SECOND)
            / (self.sample_rate_hz as u64)
    }

    pub fn warning_threshold_us(&self) -> u64 {
        self.block_budget_us()
            .saturating_mul(self.safety_margin_bps as u64)
            / BPS_SCALE
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerBlockTelemetry {
    pub block_index: u64,
    pub worker_id: u32,
    pub expected_core: u32,
    pub observed_core: u32,
    pub observed_core_class: CoreClass,
    pub expected_freq_mhz: u32,
    pub observed_freq_mhz: u32,
    pub execution_us: u64,
    pub wakeup_jitter_us: u64,
    pub queue_wait_us: u64,
    pub page_faults: u32,
    pub voluntary_ctx_switches: u32,
    pub involuntary_ctx_switches: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AuditIssueKind {
    DeadlineOverrun,
    SafetyMarginBreach,
    ThermalThrottling,
    UnexpectedCoreMigration,
    DowngradedToEfficiencyCore,
    WakeupJitterSpike,
    PageFaultInRealtime,
    PreemptionSpike,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditThresholds {
    pub thermal_drop_bps: u32,
    pub max_wakeup_jitter_us: u64,
    pub max_involuntary_ctx_switches: u32,
    pub consecutive_overrun_limit: u32,
}

impl Default for AuditThresholds {
    fn default() -> Self {
        Self {
            thermal_drop_bps: 1_500,
            max_wakeup_jitter_us: 250,
            max_involuntary_ctx_switches: 2,
            consecutive_overrun_limit: 2,
        }
    }
}

impl AuditThresholds {
    pub fn validate(&self) -> Result<(), WorkerPoolSpecError> {
        if self.thermal_drop_bps == 0 || self.thermal_drop_bps >= BPS_SCALE as u32 {
            return Err(WorkerPoolSpecError::InvalidAuditThreshold {
                reason: format!(
                    "热降频告警阈值 {} 万分比无效，必须位于 1 至 9999 之间",
                    self.thermal_drop_bps
                ),
            });
        }
        if self.consecutive_overrun_limit == 0 {
            return Err(WorkerPoolSpecError::InvalidAuditThreshold {
                reason: String::from("连续超时升级阈值必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding {
    pub block_index: u64,
    pub worker_id: u32,
    pub severity: AuditSeverity,
    pub kind: AuditIssueKind,
    pub detail: String,
    pub recommendation: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealtimeHealthGrade {
    Healthy,
    Degraded,
    CriticalXRunRisk,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimeAuditReport {
    pub block_budget_us: u64,
    pub warning_threshold_us: u64,
    pub total_samples_audited: usize,
    pub deadline_overrun_count: u32,
    pub max_consecutive_overruns: u32,
    pub thermal_throttle_events: u32,
    pub core_migration_events: u32,
    pub e_core_downgrade_events: u32,
    pub peak_execution_us: u64,
    pub peak_utilization_bps: u32,
    pub health_grade: RealtimeHealthGrade,
    pub findings: Vec<AuditFinding>,
    pub summary_zh: String,
}

pub fn audit_realtime_block_telemetry(
    timing: &AudioBlockTimingSpec,
    thresholds: &AuditThresholds,
    telemetry: &[WorkerBlockTelemetry],
) -> Result<RealtimeAuditReport, WorkerPoolSpecError> {
    timing.validate()?;
    thresholds.validate()?;

    let block_budget_us = timing.block_budget_us();
    let warning_threshold_us = timing.warning_threshold_us();

    let mut findings = Vec::new();
    let mut deadline_overrun_count = 0u32;
    let mut current_consecutive_overruns = 0u32;
    let mut max_consecutive_overruns = 0u32;
    let mut thermal_throttle_events = 0u32;
    let mut core_migration_events = 0u32;
    let mut e_core_downgrade_events = 0u32;
    let mut peak_execution_us = 0u64;

    for sample in telemetry {
        let total_block_time_us = sample
            .execution_us
            .saturating_add(sample.wakeup_jitter_us)
            .saturating_add(sample.queue_wait_us);

        if total_block_time_us > peak_execution_us {
            peak_execution_us = total_block_time_us;
        }

        if total_block_time_us > block_budget_us {
            deadline_overrun_count += 1;
            current_consecutive_overruns += 1;
            if current_consecutive_overruns > max_consecutive_overruns {
                max_consecutive_overruns = current_consecutive_overruns;
            }
            findings.push(AuditFinding {
                block_index: sample.block_index,
                worker_id: sample.worker_id,
                severity: AuditSeverity::Critical,
                kind: AuditIssueKind::DeadlineOverrun,
                detail: format!(
                    "音频块 {} 在工作线程 {} 总耗时 {} 微秒，超出硬截止期 {} 微秒（执行 {} / 抖动 {} / 排队 {}）",
                    sample.block_index,
                    sample.worker_id,
                    total_block_time_us,
                    block_budget_us,
                    sample.execution_us,
                    sample.wakeup_jitter_us,
                    sample.queue_wait_us
                ),
                recommendation: String::from(
                    "建议提高音频缓冲区帧数、冻结高耗能插件轨，或核查实时线程是否被降频或抢占",
                ),
            });
        } else {
            current_consecutive_overruns = 0;
            if total_block_time_us > warning_threshold_us {
                findings.push(AuditFinding {
                    block_index: sample.block_index,
                    worker_id: sample.worker_id,
                    severity: AuditSeverity::Warning,
                    kind: AuditIssueKind::SafetyMarginBreach,
                    detail: format!(
                        "音频块 {} 在工作线程 {} 总耗时 {} 微秒，突破安全水位警戒线 {} 微秒",
                        sample.block_index,
                        sample.worker_id,
                        total_block_time_us,
                        warning_threshold_us
                    ),
                    recommendation: String::from(
                        "实时余量偏紧，建议启用关键路径优先分发或开启工作窃取负载平衡",
                    ),
                });
            }
        }

        if sample.observed_core != sample.expected_core {
            core_migration_events += 1;
            findings.push(AuditFinding {
                block_index: sample.block_index,
                worker_id: sample.worker_id,
                severity: AuditSeverity::Warning,
                kind: AuditIssueKind::UnexpectedCoreMigration,
                detail: format!(
                    "音频块 {} 工作线程 {} 发生非预期跨核迁移：绑定核 {} -> 实际运行核 {}",
                    sample.block_index,
                    sample.worker_id,
                    sample.expected_core,
                    sample.observed_core
                ),
                recommendation: String::from(
                    "请检查操作系统亲和掩码锁定权限，避免缓存冷启动与跨核同步开销",
                ),
            });
        }

        if !sample.observed_core_class.is_performance() {
            e_core_downgrade_events += 1;
            findings.push(AuditFinding {
                block_index: sample.block_index,
                worker_id: sample.worker_id,
                severity: AuditSeverity::Critical,
                kind: AuditIssueKind::DowngradedToEfficiencyCore,
                detail: format!(
                    "音频块 {} 实时工作线程 {} 跌落至{}（逻辑核 {}），存在严重实时性退化风险",
                    sample.block_index,
                    sample.worker_id,
                    sample.observed_core_class.display_name(),
                    sample.observed_core
                ),
                recommendation: String::from(
                    "强制重新绑定性能核亲和掩码，并在系统层禁用实时线程节能降档策略",
                ),
            });
        }

        if sample.expected_freq_mhz > 0 && sample.observed_freq_mhz < sample.expected_freq_mhz {
            let drop_mhz = sample.expected_freq_mhz - sample.observed_freq_mhz;
            let drop_bps =
                (drop_mhz as u64).saturating_mul(BPS_SCALE) / (sample.expected_freq_mhz as u64);
            if drop_bps >= thresholds.thermal_drop_bps as u64 {
                thermal_throttle_events += 1;
                findings.push(AuditFinding {
                    block_index: sample.block_index,
                    worker_id: sample.worker_id,
                    severity: AuditSeverity::Warning,
                    kind: AuditIssueKind::ThermalThrottling,
                    detail: format!(
                        "音频块 {} 工作线程 {} 检测到核心热降频：预期 {} MHz -> 实测 {} MHz（降幅 {} 万分比）",
                        sample.block_index,
                        sample.worker_id,
                        sample.expected_freq_mhz,
                        sample.observed_freq_mhz,
                        drop_bps
                    ),
                    recommendation: String::from(
                        "请检查设备散热与高性能电源计划，必要时将后台任务隔离至能效核以降低核心热负荷",
                    ),
                });
            }
        }

        if sample.wakeup_jitter_us > thresholds.max_wakeup_jitter_us {
            findings.push(AuditFinding {
                block_index: sample.block_index,
                worker_id: sample.worker_id,
                severity: AuditSeverity::Warning,
                kind: AuditIssueKind::WakeupJitterSpike,
                detail: format!(
                    "音频块 {} 工作线程 {} 唤醒抖动达 {} 微秒，超过阈值 {} 微秒",
                    sample.block_index,
                    sample.worker_id,
                    sample.wakeup_jitter_us,
                    thresholds.max_wakeup_jitter_us
                ),
                recommendation: String::from(
                    "建议提升实时线程调度优先级并关闭音频回调核心的深度休眠状态",
                ),
            });
        }

        if sample.page_faults > 0 {
            findings.push(AuditFinding {
                block_index: sample.block_index,
                worker_id: sample.worker_id,
                severity: AuditSeverity::Critical,
                kind: AuditIssueKind::PageFaultInRealtime,
                detail: format!(
                    "音频块 {} 实时工作线程 {} 触发 {} 次缺页中断",
                    sample.block_index, sample.worker_id, sample.page_faults
                ),
                recommendation: String::from(
                    "实时音频路径禁止动态内存换出，请启用物理内存页锁定并预分配音频缓冲池",
                ),
            });
        }

        if sample.involuntary_ctx_switches > thresholds.max_involuntary_ctx_switches {
            findings.push(AuditFinding {
                block_index: sample.block_index,
                worker_id: sample.worker_id,
                severity: AuditSeverity::Warning,
                kind: AuditIssueKind::PreemptionSpike,
                detail: format!(
                    "音频块 {} 工作线程 {} 发生 {} 次非自愿上下文切换（超过阈值 {} 次，自愿切换 {} 次）",
                    sample.block_index,
                    sample.worker_id,
                    sample.involuntary_ctx_switches,
                    thresholds.max_involuntary_ctx_switches,
                    sample.voluntary_ctx_switches
                ),
                recommendation: String::from(
                    "请检查是否存在同核非实时进程竞争或超线程兄弟核干扰",
                ),
            });
        }
    }

    let peak_utilization_bps = if block_budget_us == 0 {
        0
    } else {
        (peak_execution_us.saturating_mul(BPS_SCALE) / block_budget_us).min(u32::MAX as u64) as u32
    };

    let has_critical = findings
        .iter()
        .any(|item| item.severity == AuditSeverity::Critical);
    let has_warning = findings
        .iter()
        .any(|item| item.severity == AuditSeverity::Warning);

    let health_grade = if deadline_overrun_count > 0
        || max_consecutive_overruns >= thresholds.consecutive_overrun_limit
        || e_core_downgrade_events > 0
        || has_critical
    {
        RealtimeHealthGrade::CriticalXRunRisk
    } else if has_warning {
        RealtimeHealthGrade::Degraded
    } else {
        RealtimeHealthGrade::Healthy
    };

    let summary_zh = match health_grade {
        RealtimeHealthGrade::Healthy => format!(
            "已完成 {} 条音频块遥测审计：实时调度健康，峰值占用 {} 万分比，无截止期超时与核心降档",
            telemetry.len(),
            peak_utilization_bps
        ),
        RealtimeHealthGrade::Degraded => format!(
            "已完成 {} 条音频块遥测审计：存在实时性能退化告警（热降频 {} 次、跨核迁移 {} 次、告警项 {} 条），建议按诊断项优化",
            telemetry.len(),
            thermal_throttle_events,
            core_migration_events,
            findings.len()
        ),
        RealtimeHealthGrade::CriticalXRunRisk => format!(
            "已完成 {} 条音频块遥测审计：检测到高危断音风险（截止期超时 {} 次、最大连续超时 {} 次、跌落能效核 {} 次），请立即干预",
            telemetry.len(),
            deadline_overrun_count,
            max_consecutive_overruns,
            e_core_downgrade_events
        ),
    };

    Ok(RealtimeAuditReport {
        block_budget_us,
        warning_threshold_us,
        total_samples_audited: telemetry.len(),
        deadline_overrun_count,
        max_consecutive_overruns,
        thermal_throttle_events,
        core_migration_events,
        e_core_downgrade_events,
        peak_execution_us,
        peak_utilization_bps,
        health_grade,
        findings,
        summary_zh,
    })
}
