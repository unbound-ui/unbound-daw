use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

const MAX_REQUESTED_DSP_WORKERS: usize = 64;
const MAX_SMT_THREADS_PER_CORE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreArchitectureKind {
    PerformanceCore,
    EfficiencyCore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalCpuDescriptor {
    pub logical_id: u32,
    pub physical_core_id: u32,
    pub numa_node_id: u32,
    pub l3_cache_domain_id: u32,
    pub architecture: CoreArchitectureKind,
    pub base_frequency_mhz: u32,
    pub is_smt_secondary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuTopologySnapshot {
    pub logical_cpus: Vec<LogicalCpuDescriptor>,
    pub audio_device_numa_node: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologySummary {
    pub total_logical_cpus: usize,
    pub physical_p_cores: usize,
    pub physical_e_cores: usize,
    pub numa_node_count: usize,
    pub l3_domain_count: usize,
    pub smt_enabled_physical_cores: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WorkerRole {
    RealtimeAudioMaster,
    RealtimeDspWorker,
    DiskStreamingIo,
    WaveformRendering,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThreadPriorityClass {
    RealtimeCritical,
    RealtimeElevated,
    BackgroundNormal,
    BackgroundLow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinningPolicyConfig {
    pub requested_dsp_workers: usize,
    pub requested_io_workers: usize,
    pub requested_waveform_workers: usize,
    pub avoid_smt_for_realtime: bool,
    pub prefer_audio_numa_node: bool,
    pub isolate_background_to_ecore: bool,
    pub reserve_os_housekeeping_core: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThermalPressureLevel {
    Nominal,
    Warm,
    Throttling,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuntimeLoadTelemetry {
    pub thermal_level: ThermalPressureLevel,
    pub realtime_cpu_utilization_pct: u8,
    pub xrun_count_last_window: u32,
    pub active_frequency_ratio_pct: u8,
    pub background_queue_depth: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicScalingDecision {
    pub effective_dsp_workers: usize,
    pub effective_waveform_workers: usize,
    pub realtime_priority: ThreadPriorityClass,
    pub background_priority: ThreadPriorityClass,
    pub suspend_non_essential_waveform: bool,
    pub shrink_reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerAssignment {
    pub worker_name: String,
    pub role: WorkerRole,
    pub assigned_logical_cpus: Vec<u32>,
    pub numa_node_id: u32,
    pub l3_cache_domain_id: u32,
    pub architecture: CoreArchitectureKind,
    pub priority: ThreadPriorityClass,
    pub exclusive_physical_core: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumaLocalityReport {
    pub audio_numa_node: u32,
    pub realtime_workers_on_local_numa: usize,
    pub realtime_workers_on_remote_numa: usize,
    pub realtime_l3_domains_used: usize,
    pub locality_score_pct: u8,
    pub summary_note: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinitySchedulePlan {
    pub topology_summary: TopologySummary,
    pub scaling_decision: DynamicScalingDecision,
    pub assignments: Vec<WorkerAssignment>,
    pub numa_locality: NumaLocalityReport,
    pub reserved_housekeeping_cpus: Vec<u32>,
    pub smt_conflict_count: usize,
    pub ecore_isolated_background_count: usize,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SchedulingSpecError {
    EmptyTopology,
    DuplicateLogicalCpu(u32),
    InvalidFrequency { logical_id: u32 },
    InconsistentPhysicalCore { physical_core_id: u32 },
    InvalidSmtTopology { physical_core_id: u32 },
    AudioNumaNodeNotFound(u32),
    InvalidTelemetryUtilization(u8),
    InvalidFrequencyRatio(u8),
    ExcessiveWorkerRequest { requested: usize, limit: usize },
}

impl fmt::Display for SchedulingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => write!(f, "处理器拓扑快照为空，至少需要一个逻辑核心"),
            Self::DuplicateLogicalCpu(id) => {
                write!(f, "拓扑中存在重复的逻辑处理器编号：{}", id)
            }
            Self::InvalidFrequency { logical_id } => {
                write!(f, "逻辑处理器 {} 的基准主频必须大于零", logical_id)
            }
            Self::InconsistentPhysicalCore { physical_core_id } => write!(
                f,
                "物理核心 {} 下的逻辑线程所属节点、三级缓存域或核心架构不一致",
                physical_core_id
            ),
            Self::InvalidSmtTopology { physical_core_id } => write!(
                f,
                "物理核心 {} 的超线程拓扑无效，缺少主逻辑核或线程数超过上限",
                physical_core_id
            ),
            Self::AudioNumaNodeNotFound(node) => {
                write!(f, "音频设备绑定的内存节点 {} 不存在于当前拓扑中", node)
            }
            Self::InvalidTelemetryUtilization(pct) => {
                write!(
                    f,
                    "实时音频占用率 {}% 超出有效范围，应在 0 到 100 之间",
                    pct
                )
            }
            Self::InvalidFrequencyRatio(ratio) => {
                write!(
                    f,
                    "当前主频比例 {}% 超出有效范围，应在 1 到 200 之间",
                    ratio
                )
            }
            Self::ExcessiveWorkerRequest { requested, limit } => write!(
                f,
                "请求的实时工作线程数 {} 超过单机调度上限 {}",
                requested, limit
            ),
        }
    }
}

impl Error for SchedulingSpecError {}

#[derive(Debug, Clone)]
struct PhysicalCoreGroup {
    physical_core_id: u32,
    numa_node_id: u32,
    l3_cache_domain_id: u32,
    architecture: CoreArchitectureKind,
    base_frequency_mhz: u32,
    primary_logical_id: u32,
    secondary_logical_ids: Vec<u32>,
}

impl CpuTopologySnapshot {
    pub fn validate(&self) -> Result<TopologySummary, SchedulingSpecError> {
        if self.logical_cpus.is_empty() {
            return Err(SchedulingSpecError::EmptyTopology);
        }

        let mut seen_logical = BTreeSet::new();
        let mut numa_nodes = BTreeSet::new();
        let mut l3_domains = BTreeSet::new();
        let mut physical_groups: BTreeMap<u32, Vec<&LogicalCpuDescriptor>> = BTreeMap::new();

        for cpu in &self.logical_cpus {
            if !seen_logical.insert(cpu.logical_id) {
                return Err(SchedulingSpecError::DuplicateLogicalCpu(cpu.logical_id));
            }
            if cpu.base_frequency_mhz == 0 {
                return Err(SchedulingSpecError::InvalidFrequency {
                    logical_id: cpu.logical_id,
                });
            }
            numa_nodes.insert(cpu.numa_node_id);
            l3_domains.insert(cpu.l3_cache_domain_id);
            physical_groups
                .entry(cpu.physical_core_id)
                .or_default()
                .push(cpu);
        }

        if !numa_nodes.contains(&self.audio_device_numa_node) {
            return Err(SchedulingSpecError::AudioNumaNodeNotFound(
                self.audio_device_numa_node,
            ));
        }

        let mut physical_p_cores = 0usize;
        let mut physical_e_cores = 0usize;
        let mut smt_enabled_physical_cores = 0usize;

        for (physical_core_id, members) in &physical_groups {
            if members.len() > MAX_SMT_THREADS_PER_CORE {
                return Err(SchedulingSpecError::InvalidSmtTopology {
                    physical_core_id: *physical_core_id,
                });
            }
            let first = members[0];
            let mut primary_count = 0usize;
            for member in members {
                if member.numa_node_id != first.numa_node_id
                    || member.l3_cache_domain_id != first.l3_cache_domain_id
                    || member.architecture != first.architecture
                {
                    return Err(SchedulingSpecError::InconsistentPhysicalCore {
                        physical_core_id: *physical_core_id,
                    });
                }
                if !member.is_smt_secondary {
                    primary_count += 1;
                }
            }
            if primary_count != 1 {
                return Err(SchedulingSpecError::InvalidSmtTopology {
                    physical_core_id: *physical_core_id,
                });
            }
            if members.len() > 1 {
                smt_enabled_physical_cores += 1;
            }
            match first.architecture {
                CoreArchitectureKind::PerformanceCore => physical_p_cores += 1,
                CoreArchitectureKind::EfficiencyCore => physical_e_cores += 1,
            }
        }

        Ok(TopologySummary {
            total_logical_cpus: self.logical_cpus.len(),
            physical_p_cores,
            physical_e_cores,
            numa_node_count: numa_nodes.len(),
            l3_domain_count: l3_domains.len(),
            smt_enabled_physical_cores,
        })
    }
}

impl PinningPolicyConfig {
    pub fn validate(&self) -> Result<(), SchedulingSpecError> {
        if self.requested_dsp_workers > MAX_REQUESTED_DSP_WORKERS {
            return Err(SchedulingSpecError::ExcessiveWorkerRequest {
                requested: self.requested_dsp_workers,
                limit: MAX_REQUESTED_DSP_WORKERS,
            });
        }
        Ok(())
    }
}

pub fn evaluate_dynamic_scaling(
    policy: &PinningPolicyConfig,
    telemetry: &RuntimeLoadTelemetry,
) -> Result<DynamicScalingDecision, SchedulingSpecError> {
    policy.validate()?;

    if telemetry.realtime_cpu_utilization_pct > 100 {
        return Err(SchedulingSpecError::InvalidTelemetryUtilization(
            telemetry.realtime_cpu_utilization_pct,
        ));
    }
    if telemetry.active_frequency_ratio_pct == 0 || telemetry.active_frequency_ratio_pct > 200 {
        return Err(SchedulingSpecError::InvalidFrequencyRatio(
            telemetry.active_frequency_ratio_pct,
        ));
    }

    if telemetry.thermal_level == ThermalPressureLevel::Critical
        || telemetry.realtime_cpu_utilization_pct >= 92
        || telemetry.xrun_count_last_window >= 5
    {
        let effective_dsp_workers = if policy.requested_dsp_workers == 0 {
            0
        } else {
            (policy.requested_dsp_workers / 2).max(1)
        };
        return Ok(DynamicScalingDecision {
            effective_dsp_workers,
            effective_waveform_workers: 0,
            realtime_priority: ThreadPriorityClass::RealtimeCritical,
            background_priority: ThreadPriorityClass::BackgroundLow,
            suspend_non_essential_waveform: true,
            shrink_reason: String::from(
                "检测到严重过热或高频音频欠载，已将实时处理线程收缩一半并暂停非关键波形渲染",
            ),
        });
    }

    if telemetry.thermal_level == ThermalPressureLevel::Throttling
        || telemetry.active_frequency_ratio_pct < 75
        || telemetry.realtime_cpu_utilization_pct >= 80
        || telemetry.xrun_count_last_window >= 2
    {
        let effective_dsp_workers = if policy.requested_dsp_workers == 0 {
            0
        } else {
            let reduced = (policy.requested_dsp_workers * 3) / 4;
            reduced.max(1)
        };
        let effective_waveform_workers = policy.requested_waveform_workers.min(1);
        return Ok(DynamicScalingDecision {
            effective_dsp_workers,
            effective_waveform_workers,
            realtime_priority: ThreadPriorityClass::RealtimeCritical,
            background_priority: ThreadPriorityClass::BackgroundLow,
            suspend_non_essential_waveform: false,
            shrink_reason: String::from(
                "检测到热降频或高实时负载，已按四分之一幅度收缩实时工作线程并下调后台优先级",
            ),
        });
    }

    if telemetry.thermal_level == ThermalPressureLevel::Warm
        && telemetry.background_queue_depth >= 16
    {
        let effective_waveform_workers = policy.requested_waveform_workers.min(2);
        return Ok(DynamicScalingDecision {
            effective_dsp_workers: policy.requested_dsp_workers,
            effective_waveform_workers,
            realtime_priority: ThreadPriorityClass::RealtimeElevated,
            background_priority: ThreadPriorityClass::BackgroundLow,
            suspend_non_essential_waveform: false,
            shrink_reason: String::from(
                "检测到轻度升温且后台渲染队列积压，保持实时线程规模不变并限制波形渲染并发数",
            ),
        });
    }

    Ok(DynamicScalingDecision {
        effective_dsp_workers: policy.requested_dsp_workers,
        effective_waveform_workers: policy.requested_waveform_workers,
        realtime_priority: ThreadPriorityClass::RealtimeElevated,
        background_priority: ThreadPriorityClass::BackgroundNormal,
        suspend_non_essential_waveform: false,
        shrink_reason: String::from("温控与实时负载均处于正常区间，维持全量实时与后台线程配额"),
    })
}

fn build_physical_groups(topology: &CpuTopologySnapshot) -> Vec<PhysicalCoreGroup> {
    let mut grouped: BTreeMap<u32, Vec<&LogicalCpuDescriptor>> = BTreeMap::new();
    for cpu in &topology.logical_cpus {
        grouped.entry(cpu.physical_core_id).or_default().push(cpu);
    }

    let mut groups = Vec::with_capacity(grouped.len());
    for (physical_core_id, mut members) in grouped {
        members.sort_by_key(|cpu| (cpu.is_smt_secondary, cpu.logical_id));
        let first = members[0];
        let mut secondary_logical_ids = Vec::new();
        for member in members.iter().skip(1) {
            secondary_logical_ids.push(member.logical_id);
        }
        groups.push(PhysicalCoreGroup {
            physical_core_id,
            numa_node_id: first.numa_node_id,
            l3_cache_domain_id: first.l3_cache_domain_id,
            architecture: first.architecture,
            base_frequency_mhz: first.base_frequency_mhz,
            primary_logical_id: first.logical_id,
            secondary_logical_ids,
        });
    }
    groups
}

fn select_preferred_l3_domain(
    groups: &[PhysicalCoreGroup],
    audio_numa_node: u32,
    prefer_audio_numa_node: bool,
) -> Option<u32> {
    let mut counts: BTreeMap<(bool, u32), usize> = BTreeMap::new();
    for group in groups {
        if group.architecture == CoreArchitectureKind::PerformanceCore {
            let matches_audio = !prefer_audio_numa_node || group.numa_node_id == audio_numa_node;
            *counts
                .entry((matches_audio, group.l3_cache_domain_id))
                .or_insert(0) += 1;
        }
    }
    counts
        .into_iter()
        .max_by_key(|&((matches_audio, l3_id), count)| (matches_audio, count, u32::MAX - l3_id))
        .map(|((_, l3_id), _)| l3_id)
}

fn select_housekeeping_core(
    groups: &[PhysicalCoreGroup],
    audio_numa_node: u32,
    reserve_os_housekeeping_core: bool,
) -> Option<u32> {
    if !reserve_os_housekeeping_core || groups.len() <= 1 {
        return None;
    }

    groups
        .iter()
        .max_by_key(|group| {
            let is_ecore = group.architecture == CoreArchitectureKind::EfficiencyCore;
            let is_remote_numa = group.numa_node_id != audio_numa_node;
            (is_ecore, is_remote_numa, group.physical_core_id)
        })
        .map(|group| group.physical_core_id)
}

fn build_numa_locality_report(
    audio_numa_node: u32,
    assignments: &[WorkerAssignment],
) -> NumaLocalityReport {
    let mut local_count = 0usize;
    let mut remote_count = 0usize;
    let mut l3_domains = BTreeSet::new();

    for item in assignments {
        if matches!(
            item.role,
            WorkerRole::RealtimeAudioMaster | WorkerRole::RealtimeDspWorker
        ) {
            if item.numa_node_id == audio_numa_node {
                local_count += 1;
            } else {
                remote_count += 1;
            }
            l3_domains.insert(item.l3_cache_domain_id);
        }
    }

    let total_rt = local_count + remote_count;
    let numa_score = if total_rt == 0 {
        0u32
    } else {
        ((local_count as u32) * 80) / (total_rt as u32)
    };
    let l3_count = l3_domains.len();
    let l3_penalty = if l3_count <= 1 {
        0u32
    } else {
        ((l3_count - 1) as u32 * 10).min(20)
    };
    let cache_score = 20u32.saturating_sub(l3_penalty);
    let locality_score_pct = (numa_score + cache_score).min(100) as u8;

    let summary_note = if remote_count == 0 && l3_count <= 1 {
        format!(
            "全部 {} 个实时音频线程均驻留在声卡本地内存节点 {} 且集中于单个三级缓存域，局部性达到最优",
            total_rt, audio_numa_node
        )
    } else if remote_count == 0 {
        format!(
            "全部 {} 个实时音频线程均驻留在本地内存节点 {}，但跨越了 {} 个三级缓存域",
            total_rt, audio_numa_node, l3_count
        )
    } else {
        format!(
            "共 {} 个实时音频线程中有 {} 个跨节点分配至远端内存域，建议控制并发规模以降低跨节点同步开销",
            total_rt, remote_count
        )
    };

    NumaLocalityReport {
        audio_numa_node,
        realtime_workers_on_local_numa: local_count,
        realtime_workers_on_remote_numa: remote_count,
        realtime_l3_domains_used: l3_count,
        locality_score_pct,
        summary_note,
    }
}

pub fn build_affinity_schedule_plan(
    topology: &CpuTopologySnapshot,
    policy: &PinningPolicyConfig,
    telemetry: &RuntimeLoadTelemetry,
) -> Result<AffinitySchedulePlan, SchedulingSpecError> {
    let topology_summary = topology.validate()?;
    let scaling_decision = evaluate_dynamic_scaling(policy, telemetry)?;

    let groups = build_physical_groups(topology);
    let preferred_l3 = select_preferred_l3_domain(
        &groups,
        topology.audio_device_numa_node,
        policy.prefer_audio_numa_node,
    );
    let housekeeping_physical_id = select_housekeeping_core(
        &groups,
        topology.audio_device_numa_node,
        policy.reserve_os_housekeeping_core,
    );

    let mut reserved_housekeeping_cpus = Vec::new();
    if let Some(hk_id) = housekeeping_physical_id {
        for group in &groups {
            if group.physical_core_id == hk_id {
                reserved_housekeeping_cpus.push(group.primary_logical_id);
                reserved_housekeeping_cpus.extend(group.secondary_logical_ids.iter().copied());
            }
        }
    }

    let mut ordered_primary_groups: Vec<&PhysicalCoreGroup> = groups
        .iter()
        .filter(|group| Some(group.physical_core_id) != housekeeping_physical_id)
        .collect();

    ordered_primary_groups.sort_by_key(|group| {
        let arch_rank = match group.architecture {
            CoreArchitectureKind::PerformanceCore => 0u8,
            CoreArchitectureKind::EfficiencyCore => 1u8,
        };
        let numa_rank = if !policy.prefer_audio_numa_node
            || group.numa_node_id == topology.audio_device_numa_node
        {
            0u8
        } else {
            1u8
        };
        let l3_rank = if preferred_l3 == Some(group.l3_cache_domain_id) {
            0u8
        } else {
            1u8
        };
        let freq_rank = u32::MAX - group.base_frequency_mhz;
        (
            arch_rank,
            numa_rank,
            l3_rank,
            freq_rank,
            group.primary_logical_id,
        )
    });

    let mut assignments = Vec::new();
    let mut diagnostics = Vec::new();
    let mut realtime_physical_cores = BTreeSet::new();
    let mut smt_conflict_count = 0usize;

    let total_realtime_needed = 1 + scaling_decision.effective_dsp_workers;
    let mut realtime_slots: Vec<(&PhysicalCoreGroup, u32, bool)> = Vec::new();

    for group in &ordered_primary_groups {
        if realtime_slots.len() >= total_realtime_needed {
            break;
        }
        realtime_slots.push((group, group.primary_logical_id, true));
    }

    if realtime_slots.len() < total_realtime_needed && !policy.avoid_smt_for_realtime {
        for group in &ordered_primary_groups {
            for &sibling_id in &group.secondary_logical_ids {
                if realtime_slots.len() >= total_realtime_needed {
                    break;
                }
                realtime_slots.push((group, sibling_id, false));
            }
        }
    }

    let mut shared_physical_set = BTreeSet::new();
    let mut physical_use_counts: BTreeMap<u32, usize> = BTreeMap::new();
    for (group, _, _) in &realtime_slots {
        *physical_use_counts
            .entry(group.physical_core_id)
            .or_insert(0) += 1;
    }
    for (phys_id, count) in &physical_use_counts {
        if *count > 1 {
            shared_physical_set.insert(*phys_id);
        }
    }

    for (idx, (group, logical_id, is_primary_slot)) in realtime_slots.into_iter().enumerate() {
        realtime_physical_cores.insert(group.physical_core_id);
        let exclusive = !shared_physical_set.contains(&group.physical_core_id);
        if !is_primary_slot {
            smt_conflict_count += 1;
        }
        let (worker_name, role, priority) = if idx == 0 {
            (
                String::from("实时音频主线程"),
                WorkerRole::RealtimeAudioMaster,
                ThreadPriorityClass::RealtimeCritical,
            )
        } else {
            (
                format!("实时数字信号处理工作线程-{}", idx),
                WorkerRole::RealtimeDspWorker,
                scaling_decision.realtime_priority,
            )
        };
        if group.architecture == CoreArchitectureKind::EfficiencyCore {
            diagnostics.push(format!(
                "{} 因性能核配额不足，已降级分配至能效核（逻辑核 {}）",
                worker_name, logical_id
            ));
        }
        assignments.push(WorkerAssignment {
            worker_name,
            role,
            assigned_logical_cpus: vec![logical_id],
            numa_node_id: group.numa_node_id,
            l3_cache_domain_id: group.l3_cache_domain_id,
            architecture: group.architecture,
            priority,
            exclusive_physical_core: exclusive,
        });
    }

    if smt_conflict_count > 0 {
        diagnostics.push(format!(
            "当前允许实时线程共享超线程物理核心，检测到 {} 处超线程兄弟核争抢，可能增加抖动风险",
            smt_conflict_count
        ));
    }

    let allocated_dsp = assignments
        .iter()
        .filter(|item| item.role == WorkerRole::RealtimeDspWorker)
        .count();
    if allocated_dsp < scaling_decision.effective_dsp_workers {
        diagnostics.push(format!(
            "受限于可用物理核心与超线程规避策略，实时处理线程实际分配 {} 个，低于目标 {} 个",
            allocated_dsp, scaling_decision.effective_dsp_workers
        ));
    }

    let mut available_ecore_groups: Vec<&PhysicalCoreGroup> = groups
        .iter()
        .filter(|group| {
            group.architecture == CoreArchitectureKind::EfficiencyCore
                && !realtime_physical_cores.contains(&group.physical_core_id)
        })
        .collect();
    available_ecore_groups.sort_by_key(|group| group.primary_logical_id);

    let mut fallback_bg_groups: Vec<&PhysicalCoreGroup> = groups
        .iter()
        .filter(|group| !realtime_physical_cores.contains(&group.physical_core_id))
        .collect();
    fallback_bg_groups.sort_by_key(|group| {
        let is_hk = Some(group.physical_core_id) == housekeeping_physical_id;
        (!is_hk, group.primary_logical_id)
    });

    if fallback_bg_groups.is_empty() {
        fallback_bg_groups = groups.iter().collect();
    }

    let use_ecore_pool = policy.isolate_background_to_ecore && !available_ecore_groups.is_empty();
    let background_pool: Vec<&PhysicalCoreGroup> = if use_ecore_pool {
        available_ecore_groups
    } else {
        if policy.isolate_background_to_ecore
            && (policy.requested_io_workers > 0 || scaling_decision.effective_waveform_workers > 0)
        {
            diagnostics.push(String::from(
                "当前拓扑不含可用空闲能效核，后台磁盘读写与波形渲染线程已回退至非实时共享核",
            ));
        }
        fallback_bg_groups
    };

    let mut background_logical_pool = Vec::new();
    for group in &background_pool {
        background_logical_pool.push(group.primary_logical_id);
        background_logical_pool.extend(group.secondary_logical_ids.iter().copied());
    }
    let anchor_bg_group = background_pool[0];

    let mut ecore_isolated_background_count = 0usize;

    for idx in 1..=policy.requested_io_workers {
        if use_ecore_pool {
            ecore_isolated_background_count += 1;
        }
        assignments.push(WorkerAssignment {
            worker_name: format!("后台磁盘流式读写线程-{}", idx),
            role: WorkerRole::DiskStreamingIo,
            assigned_logical_cpus: background_logical_pool.clone(),
            numa_node_id: anchor_bg_group.numa_node_id,
            l3_cache_domain_id: anchor_bg_group.l3_cache_domain_id,
            architecture: anchor_bg_group.architecture,
            priority: scaling_decision.background_priority,
            exclusive_physical_core: false,
        });
    }

    if scaling_decision.suspend_non_essential_waveform && policy.requested_waveform_workers > 0 {
        diagnostics.push(String::from(
            "受限于过热或过载降级策略，已暂停全部后台波形渲染线程以保障实时音频回调稳定",
        ));
    } else {
        for idx in 1..=scaling_decision.effective_waveform_workers {
            if use_ecore_pool {
                ecore_isolated_background_count += 1;
            }
            assignments.push(WorkerAssignment {
                worker_name: format!("后台波形渲染线程-{}", idx),
                role: WorkerRole::WaveformRendering,
                assigned_logical_cpus: background_logical_pool.clone(),
                numa_node_id: anchor_bg_group.numa_node_id,
                l3_cache_domain_id: anchor_bg_group.l3_cache_domain_id,
                architecture: anchor_bg_group.architecture,
                priority: scaling_decision.background_priority,
                exclusive_physical_core: false,
            });
        }
    }

    let numa_locality = build_numa_locality_report(topology.audio_device_numa_node, &assignments);

    Ok(AffinitySchedulePlan {
        topology_summary,
        scaling_decision,
        assignments,
        numa_locality,
        reserved_housekeeping_cpus,
        smt_conflict_count,
        ecore_isolated_background_count,
        diagnostics,
    })
}

#[cfg(test)]
mod tests;
