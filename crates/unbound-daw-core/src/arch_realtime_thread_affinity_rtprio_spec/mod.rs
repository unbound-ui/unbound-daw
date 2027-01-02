use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[cfg(test)]
mod tests;

type SpecResult<T> = Result<T, RealtimeAffinityError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RealtimeAffinityError {
    EmptyTopology,
    EmptyWorkerRequests,
    InvalidInput(u32, &'static str),
    InvalidPolicyConfig(&'static str, &'static str),
    InsufficientDedicatedCores {
        required: usize,
        available: usize,
    },
    InvalidAudioWorkgroupPeriod {
        period_us: u32,
        computation_us: u32,
        constraint_us: u32,
    },
}

impl fmt::Display for RealtimeAffinityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => write!(f, "处理器拓扑快照不能为空"),
            Self::EmptyWorkerRequests => write!(f, "工作线程申请列表不能为空"),
            Self::InvalidInput(id, msg) => write!(f, "线程 {} 参数非法：{}", id, msg),
            Self::InvalidPolicyConfig(k, d) => write!(f, "配置 {} 非法：{}", k, d),
            Self::InsufficientDedicatedCores {
                required: r,
                available: a,
            } => {
                write!(f, "实时独占核心不足：需 {} 个，仅剩 {} 个", r, a)
            }
            Self::InvalidAudioWorkgroupPeriod {
                period_us: p,
                computation_us: c,
                constraint_us: k,
            } => {
                write!(f, "工作组周期非法（{}/{}/{} us）", p, c, k)
            }
        }
    }
}

impl std::error::Error for RealtimeAffinityError {}

pub fn spec_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CpuArchitectureKind {
    X86Hybrid,
    X86Homogeneous,
    ArmBigLittle,
    AppleSilicon,
}

impl CpuArchitectureKind {
    pub fn is_heterogeneous(self) -> bool {
        !matches!(self, Self::X86Homogeneous)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreClass {
    Performance,
    Efficiency,
    LowPowerEfficiency,
    Homogeneous,
}

impl CoreClass {
    pub fn is_performance_tier(self) -> bool {
        matches!(self, Self::Performance | Self::Homogeneous)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalCpuDescriptor {
    pub logical_cpu_id: u16,
    pub physical_core_id: u16,
    pub cache_domain_id: u16,
    pub numa_node_id: u16,
    pub core_class: CoreClass,
    pub smt_sibling_index: u8,
    pub base_freq_mhz: u32,
    pub current_freq_mhz: u32,
    pub is_online: bool,
    pub is_parked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuTopologySnapshot {
    pub architecture: CpuArchitectureKind,
    pub logical_cpus: Vec<LogicalCpuDescriptor>,
}

impl CpuTopologySnapshot {
    pub fn validate(&self) -> SpecResult<()> {
        if self.logical_cpus.is_empty() {
            return Err(RealtimeAffinityError::EmptyTopology);
        }
        let mut seen = BTreeSet::new();
        for c in &self.logical_cpus {
            if c.base_freq_mhz == 0 || c.current_freq_mhz > c.base_freq_mhz.saturating_mul(3) {
                return Err(RealtimeAffinityError::InvalidInput(0, "核心频率非法"));
            }
            if !seen.insert(c.logical_cpu_id) {
                return Err(RealtimeAffinityError::InvalidInput(
                    u32::from(c.logical_cpu_id),
                    "重复逻辑核心",
                ));
            }
        }
        Ok(())
    }

    pub fn has_heterogeneous_cores(&self) -> bool {
        self.logical_cpus
            .iter()
            .any(|c| c.core_class.is_performance_tier())
            && self
                .logical_cpus
                .iter()
                .any(|c| !c.core_class.is_performance_tier())
    }

    pub fn schedulable_performance_physical_cores(&self) -> BTreeSet<u16> {
        self.logical_cpus
            .iter()
            .filter(|c| c.is_online && !c.is_parked && c.core_class.is_performance_tier())
            .map(|c| c.physical_core_id)
            .collect()
    }

    pub fn find_cpu(&self, id: u16) -> Option<&LogicalCpuDescriptor> {
        self.logical_cpus.iter().find(|c| c.logical_cpu_id == id)
    }

    pub fn average_performance_freq_ratio_permille(&self) -> u32 {
        let (sum, cnt) = self
            .logical_cpus
            .iter()
            .filter(|c| c.is_online && !c.is_parked && c.core_class.is_performance_tier())
            .fold((0u64, 0u64), |(s, n), c| {
                (
                    s + u64::from(
                        (u64::from(c.current_freq_mhz) * 1000 / u64::from(c.base_freq_mhz.max(1)))
                            as u32,
                    ),
                    n + 1,
                )
            });
        if cnt == 0 { 0 } else { (sum / cnt) as u32 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RealtimeThreadRole {
    AudioDeviceCallback,
    DspGraphWorker,
    MidiTimingClock,
    DiskStreamingIo,
    ControlPlaneBackground,
}

impl RealtimeThreadRole {
    pub fn is_strict_realtime(self) -> bool {
        matches!(
            self,
            Self::AudioDeviceCallback | Self::DspGraphWorker | Self::MidiTimingClock
        )
    }

    pub fn priority_rank(self) -> u8 {
        match self {
            Self::AudioDeviceCallback => 100,
            Self::MidiTimingClock => 90,
            Self::DspGraphWorker => 80,
            Self::DiskStreamingIo => 40,
            Self::ControlPlaneBackground => 20,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreIsolationPolicy {
    pub reserve_os_ui_cores: usize,
    pub forbid_smt_sibling_sharing_for_rt: bool,
    pub require_p_core_for_strict_rt: bool,
    pub allow_e_core_overflow_for_dsp: bool,
    pub prefer_same_cache_domain_for_dsp_pool: bool,
    pub min_p_core_freq_ratio_permille: u32,
}

impl Default for CoreIsolationPolicy {
    fn default() -> Self {
        Self {
            reserve_os_ui_cores: 1,
            forbid_smt_sibling_sharing_for_rt: true,
            require_p_core_for_strict_rt: true,
            allow_e_core_overflow_for_dsp: false,
            prefer_same_cache_domain_for_dsp_pool: true,
            min_p_core_freq_ratio_permille: 700,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerThreadRequest {
    pub thread_id: u32,
    pub thread_name: String,
    pub role: RealtimeThreadRole,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadAffinityBinding {
    pub thread_id: u32,
    pub thread_name: String,
    pub role: RealtimeThreadRole,
    pub pinned_logical_cpus: BTreeSet<u16>,
    pub physical_core_id: Option<u16>,
    pub assigned_core_class: CoreClass,
    pub exclusive_physical_core: bool,
    pub overflowed_to_efficiency: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityAllocationPlan {
    pub architecture: CpuArchitectureKind,
    pub reserved_os_logical_cpus: BTreeSet<u16>,
    pub exclusive_rt_physical_cores: BTreeSet<u16>,
    pub bindings: BTreeMap<u32, ThreadAffinityBinding>,
    pub advisories_zh: Vec<String>,
}

pub struct AffinityTopologyPlanner;

impl AffinityTopologyPlanner {
    pub fn build_plan(
        topo: &CpuTopologySnapshot,
        reqs: &[WorkerThreadRequest],
        pol: &CoreIsolationPolicy,
    ) -> SpecResult<AffinityAllocationPlan> {
        use RealtimeAffinityError as ErrKind;
        topo.validate()?;
        if !(1..=1500).contains(&pol.min_p_core_freq_ratio_permille) {
            return Err(ErrKind::InvalidPolicyConfig(
                "min_p_core_freq_ratio_permille",
                "需在 1..=1500‰",
            ));
        }
        if reqs.is_empty() {
            return Err(ErrKind::EmptyWorkerRequests);
        }
        let mut seen = BTreeSet::new();
        for r in reqs {
            if !seen.insert(r.thread_id) || r.thread_name.trim().is_empty() {
                return Err(ErrKind::InvalidInput(r.thread_id, "线程编号重复或名称为空"));
            }
        }

        let mut by_phys: BTreeMap<u16, Vec<&LogicalCpuDescriptor>> = BTreeMap::new();
        for c in topo
            .logical_cpus
            .iter()
            .filter(|c| c.is_online && !c.is_parked)
        {
            by_phys.entry(c.physical_core_id).or_default().push(c);
        }
        for g in by_phys.values_mut() {
            g.sort_by_key(|c| (c.smt_sibling_index, c.logical_cpu_id));
        }

        let mut res_list: Vec<(u8, u16)> = by_phys
            .iter()
            .filter_map(|(&pid, cs)| {
                Some((u8::from(cs.first()?.core_class.is_performance_tier()), pid))
            })
            .collect();
        res_list.sort();

        let (mut res_phys, mut reserved_os_logical_cpus) = (BTreeSet::new(), BTreeSet::new());
        for (_, pid) in res_list.into_iter().take(pol.reserve_os_ui_cores) {
            res_phys.insert(pid);
            if let Some(cs) = by_phys.get(&pid) {
                reserved_os_logical_cpus.extend(cs.iter().map(|c| c.logical_cpu_id));
            }
        }

        let (mut p_cands, mut e_cands, mut advisories_zh) = (Vec::new(), Vec::new(), Vec::new());
        for (&pid, cs) in &by_phys {
            if res_phys.contains(&pid) {
                continue;
            }
            let Some(p) = cs.first() else { continue };
            if p.core_class.is_performance_tier() {
                let fp = u8::from(
                    ((u64::from(p.current_freq_mhz) * 1000 / u64::from(p.base_freq_mhz.max(1)))
                        as u32)
                        < pol.min_p_core_freq_ratio_permille,
                );
                if fp == 1 {
                    advisories_zh.push(format!(
                        "大核 {} 频率 {}‰ 偏低",
                        pid,
                        ((u64::from(p.current_freq_mhz) * 1000 / u64::from(p.base_freq_mhz.max(1)))
                            as u32)
                    ));
                }
                let dom_key =
                    u16::from(pol.prefer_same_cache_domain_for_dsp_pool) * p.cache_domain_id;
                p_cands.push((
                    fp,
                    dom_key,
                    p.numa_node_id,
                    pid,
                    p.logical_cpu_id,
                    p.core_class,
                ));
            } else {
                e_cands.push((
                    u8::from(p.core_class != CoreClass::Efficiency),
                    p.numa_node_id,
                    pid,
                    p.logical_cpu_id,
                    p.core_class,
                ));
            }
        }
        p_cands.sort();
        e_cands.sort();

        let mut ordered: Vec<&WorkerThreadRequest> = reqs.iter().collect();
        ordered.sort_by_key(|r| (std::cmp::Reverse(r.role.priority_rank()), r.thread_id));
        let (mut used, mut rt_phys, mut bindings) =
            (BTreeSet::new(), BTreeSet::new(), BTreeMap::new());

        for req in ordered {
            if req.role.is_strict_realtime() {
                let ovf_ok = !pol.require_p_core_for_strict_rt
                    || (pol.allow_e_core_overflow_for_dsp
                        && req.role == RealtimeThreadRole::DspGraphWorker);
                let picked = p_cands
                    .iter()
                    .find(|c| !used.contains(&c.3))
                    .map(|c| (c.3, c.4, c.5, false))
                    .or_else(|| {
                        ovf_ok
                            .then(|| {
                                e_cands
                                    .iter()
                                    .find(|c| !used.contains(&c.2))
                                    .map(|c| (c.2, c.3, c.4, true))
                            })
                            .flatten()
                    });
                let Some((pid, lid, cls, ovf)) = picked else {
                    let required = reqs.iter().filter(|r| r.role.is_strict_realtime()).count();
                    return Err(ErrKind::InsufficientDedicatedCores {
                        required,
                        available: rt_phys.len(),
                    });
                };
                used.insert(pid);
                rt_phys.insert(pid);
                if ovf {
                    advisories_zh.push(format!("线程 {} 溢出至核 {}", req.thread_name, pid));
                }
                bindings.insert(
                    req.thread_id,
                    ThreadAffinityBinding {
                        thread_id: req.thread_id,
                        thread_name: req.thread_name.clone(),
                        role: req.role,
                        pinned_logical_cpus: BTreeSet::from([lid]),
                        physical_core_id: Some(pid),
                        assigned_core_class: cls,
                        exclusive_physical_core: pol.forbid_smt_sibling_sharing_for_rt,
                        overflowed_to_efficiency: ovf,
                    },
                );
            } else {
                let mut pool: BTreeSet<u16> = e_cands
                    .iter()
                    .filter(|c| !rt_phys.contains(&c.2))
                    .flat_map(|c| {
                        by_phys
                            .get(&c.2)
                            .into_iter()
                            .flatten()
                            .map(|x| x.logical_cpu_id)
                    })
                    .collect();
                if pool.is_empty() {
                    pool.extend(&reserved_os_logical_cpus);
                }
                if pool.is_empty() {
                    for c in &topo.logical_cpus {
                        if c.is_online && !c.is_parked && !rt_phys.contains(&c.physical_core_id) {
                            pool.insert(c.logical_cpu_id);
                        }
                    }
                }
                let Some(first_id) = pool.iter().next().copied() else {
                    return Err(ErrKind::InsufficientDedicatedCores {
                        required: 1,
                        available: 0,
                    });
                };
                let cls = topo
                    .find_cpu(first_id)
                    .map(|c| c.core_class)
                    .unwrap_or(CoreClass::Efficiency);
                bindings.insert(
                    req.thread_id,
                    ThreadAffinityBinding {
                        thread_id: req.thread_id,
                        thread_name: req.thread_name.clone(),
                        role: req.role,
                        pinned_logical_cpus: pool,
                        physical_core_id: None,
                        assigned_core_class: cls,
                        exclusive_physical_core: false,
                        overflowed_to_efficiency: false,
                    },
                );
            }
        }
        Ok(AffinityAllocationPlan {
            architecture: topo.architecture,
            reserved_os_logical_cpus,
            exclusive_rt_physical_cores: rt_phys,
            bindings,
            advisories_zh,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetOsPlatform {
    Windows,
    MacOs,
    Linux,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RealtimePriorityTier {
    CriticalAudioCallback,
    HighAudioWorker,
    MediumMidiClock,
    BackgroundIo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsMmcssProfile {
    ProAudio,
    Audio,
    Playback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsAvrtPriority {
    Critical,
    High,
    Normal,
    Low,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformRtSchedulePolicy {
    WindowsMmcss {
        profile: WindowsMmcssProfile,
        avrt_priority: WindowsAvrtPriority,
        enable_power_throttling_bypass: bool,
        disable_dynamic_priority_boost: bool,
    },
    MacOsAudioWorkgroup {
        period_us: u32,
        computation_us: u32,
        constraint_us: u32,
        preemptible: bool,
        join_os_audio_workgroup: bool,
    },
    LinuxSchedFifo {
        sched_policy_name: String,
        rt_priority: u8,
        reset_on_fork: bool,
        use_rtkit_fallback: bool,
        memlock_required: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformPrivilegeCapabilities {
    pub windows_mmcss_available: bool,
    pub macos_audio_workgroup_available: bool,
    pub linux_cap_sys_nice: bool,
    pub linux_rlimit_rtprio_max: u8,
    pub linux_rtkit_dbus_available: bool,
    pub linux_memlock_sufficient: bool,
}

impl Default for PlatformPrivilegeCapabilities {
    fn default() -> Self {
        Self {
            windows_mmcss_available: true,
            macos_audio_workgroup_available: true,
            linux_cap_sys_nice: true,
            linux_rlimit_rtprio_max: 95,
            linux_rtkit_dbus_available: true,
            linux_memlock_sufficient: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtScheduleMappingResult {
    pub platform: TargetOsPlatform,
    pub role: RealtimeThreadRole,
    pub tier: RealtimePriorityTier,
    pub policy: PlatformRtSchedulePolicy,
    pub privilege_satisfied: bool,
    pub fallback_active: bool,
    pub warnings_zh: Vec<String>,
}

pub struct RtSchedulePolicyMapper;

impl RtSchedulePolicyMapper {
    pub fn map_role_policy(
        platform: TargetOsPlatform,
        role: RealtimeThreadRole,
        period_us: u32,
        caps: &PlatformPrivilegeCapabilities,
    ) -> SpecResult<RtScheduleMappingResult> {
        use PlatformRtSchedulePolicy as Pol;
        use RealtimePriorityTier as Tier;
        use WindowsAvrtPriority as Avrt;
        use WindowsMmcssProfile as Prof;
        if !(100..=100_000).contains(&period_us) {
            return Err(RealtimeAffinityError::InvalidAudioWorkgroupPeriod {
                period_us,
                computation_us: 0,
                constraint_us: 0,
            });
        }
        let tier = match role {
            RealtimeThreadRole::AudioDeviceCallback => Tier::CriticalAudioCallback,
            RealtimeThreadRole::DspGraphWorker => Tier::HighAudioWorker,
            RealtimeThreadRole::MidiTimingClock => Tier::MediumMidiClock,
            _ => Tier::BackgroundIo,
        };
        let mut warnings_zh = Vec::new();
        let (policy, privilege_satisfied, fallback_active) = match platform {
            TargetOsPlatform::Windows => {
                let (profile, avrt_priority, bypass) = match tier {
                    Tier::CriticalAudioCallback => (Prof::ProAudio, Avrt::Critical, true),
                    Tier::HighAudioWorker => (Prof::ProAudio, Avrt::High, true),
                    Tier::MediumMidiClock => (Prof::Audio, Avrt::High, true),
                    Tier::BackgroundIo => (Prof::Playback, Avrt::Normal, false),
                };
                let ok = caps.windows_mmcss_available || tier == Tier::BackgroundIo;
                if !ok {
                    warnings_zh.push(String::from("Windows MMCSS 不可用，已降级"));
                }
                let p = Pol::WindowsMmcss {
                    profile,
                    avrt_priority,
                    enable_power_throttling_bypass: bypass,
                    disable_dynamic_priority_boost: role.is_strict_realtime(),
                };
                (p, ok, !ok)
            }
            TargetOsPlatform::MacOs => {
                let ratio = match tier {
                    Tier::CriticalAudioCallback => 65,
                    Tier::HighAudioWorker => 55,
                    Tier::MediumMidiClock => 25,
                    Tier::BackgroundIo => 20,
                };
                let (comp, cons) = (period_us * ratio / 100, period_us * 85 / 100);
                if comp == 0 || comp > cons {
                    return Err(RealtimeAffinityError::InvalidAudioWorkgroupPeriod {
                        period_us,
                        computation_us: comp,
                        constraint_us: cons,
                    });
                }
                let fb = role.is_strict_realtime() && !caps.macos_audio_workgroup_available;
                if fb {
                    warnings_zh.push(String::from("缺少 Audio Workgroup，回退 Mach 策略"));
                }
                let p = Pol::MacOsAudioWorkgroup {
                    period_us,
                    computation_us: comp,
                    constraint_us: cons,
                    preemptible: tier != Tier::CriticalAudioCallback,
                    join_os_audio_workgroup: role.is_strict_realtime()
                        && caps.macos_audio_workgroup_available,
                };
                (p, !fb, fb)
            }
            TargetOsPlatform::Linux => {
                let tgt = match tier {
                    Tier::CriticalAudioCallback => 85,
                    Tier::HighAudioWorker => 75,
                    Tier::MediumMidiClock => 70,
                    Tier::BackgroundIo => 0,
                };
                let (name, prio, rtkit, ok, fb, mlock) = if tgt == 0 {
                    ("SCHED_OTHER", 0, false, true, false, false)
                } else if caps.linux_cap_sys_nice || caps.linux_rlimit_rtprio_max >= tgt {
                    ("SCHED_FIFO", tgt, false, true, false, true)
                } else if caps.linux_rtkit_dbus_available {
                    let c = tgt.min(20);
                    warnings_zh.push(format!("通过 RTKit 申请降级优先级 {}", c));
                    ("SCHED_FIFO", c, true, true, true, true)
                } else {
                    warnings_zh.push(String::from("缺少实时权限，回退 SCHED_OTHER"));
                    ("SCHED_OTHER", 0, false, false, true, true)
                };
                if mlock && !caps.linux_memlock_sufficient {
                    warnings_zh.push(String::from("RLIMIT_MEMLOCK 不足，可能缺页"));
                }
                let p = Pol::LinuxSchedFifo {
                    sched_policy_name: String::from(name),
                    rt_priority: prio,
                    reset_on_fork: true,
                    use_rtkit_fallback: rtkit,
                    memlock_required: mlock,
                };
                (p, ok, fb)
            }
        };
        Ok(RtScheduleMappingResult {
            platform,
            role,
            tier,
            policy,
            privilege_satisfied,
            fallback_active,
            warnings_zh,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeupSample {
    pub thread_id: u32,
    pub scheduled_wakeup_ns: u64,
    pub actual_wakeup_ns: u64,
    pub callback_duration_ns: u64,
    pub callback_budget_ns: u64,
    pub observed_cpu_id: u16,
    pub expected_cpu_id: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JitterTelemetryThresholds {
    pub warn_p99_jitter_ns: u64,
    pub critical_p99_jitter_ns: u64,
    pub max_budget_utilization_permille: u32,
    pub consecutive_xrun_circuit_breaker: u32,
    pub max_cpu_migrations_before_alert: u32,
}

impl Default for JitterTelemetryThresholds {
    fn default() -> Self {
        Self {
            warn_p99_jitter_ns: 150_000,
            critical_p99_jitter_ns: 500_000,
            max_budget_utilization_permille: 800,
            consecutive_xrun_circuit_breaker: 3,
            max_cpu_migrations_before_alert: 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TelemetryHealthGrade {
    Healthy,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadJitterSummary {
    pub thread_id: u32,
    pub sample_count: usize,
    pub min_jitter_ns: u64,
    pub avg_jitter_ns: u64,
    pub p50_jitter_ns: u64,
    pub p95_jitter_ns: u64,
    pub p99_jitter_ns: u64,
    pub max_jitter_ns: u64,
    pub peak_budget_utilization_permille: u32,
    pub total_xruns: u32,
    pub max_consecutive_xruns: u32,
    pub cpu_migration_count: u32,
    pub health_grade: TelemetryHealthGrade,
    pub alerts_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolJitterAuditReport {
    pub overall_grade: TelemetryHealthGrade,
    pub total_samples: usize,
    pub total_xruns: u32,
    pub total_cpu_migrations: u32,
    pub thread_summaries: BTreeMap<u32, ThreadJitterSummary>,
}

#[derive(Debug, Clone, Default)]
pub struct WakeupJitterTelemetryCollector {
    samples_by_thread: BTreeMap<u32, Vec<WakeupSample>>,
}

impl WakeupJitterTelemetryCollector {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record_sample(&mut self, sample: WakeupSample) -> SpecResult<()> {
        if sample.callback_budget_ns == 0 {
            return Err(RealtimeAffinityError::InvalidInput(
                sample.thread_id,
                "预算必须大于 0",
            ));
        }
        self.samples_by_thread
            .entry(sample.thread_id)
            .or_default()
            .push(sample);
        Ok(())
    }

    pub fn audit(&self, th: &JitterTelemetryThresholds) -> SpecResult<PoolJitterAuditReport> {
        use TelemetryHealthGrade as Grade;
        if th.warn_p99_jitter_ns == 0
            || th.warn_p99_jitter_ns >= th.critical_p99_jitter_ns
            || th.consecutive_xrun_circuit_breaker == 0
        {
            return Err(RealtimeAffinityError::InvalidPolicyConfig(
                "jitter_thresholds",
                "遥测阈值非法",
            ));
        }
        let mut thread_summaries = BTreeMap::new();
        let (mut overall_grade, mut total_samples, mut total_xruns, mut total_cpu_migrations) =
            (Grade::Healthy, 0usize, 0u32, 0u32);

        for (&tid, samples) in &self.samples_by_thread {
            if samples.is_empty() {
                continue;
            }
            let mut jitters = Vec::with_capacity(samples.len());
            let (mut sum, mut peak, mut xruns, mut cur_x, mut max_x, mut migs) =
                (0u128, 0u32, 0u32, 0u32, 0u32, 0u32);
            for s in samples {
                let j = s.actual_wakeup_ns.saturating_sub(s.scheduled_wakeup_ns);
                jitters.push(j);
                sum += u128::from(j);
                peak = peak.max(
                    (u128::from(s.callback_duration_ns) * 1000 / u128::from(s.callback_budget_ns))
                        as u32,
                );
                if j.saturating_add(s.callback_duration_ns) > s.callback_budget_ns {
                    xruns += 1;
                    cur_x += 1;
                    max_x = max_x.max(cur_x);
                } else {
                    cur_x = 0;
                }
                migs += u32::from(s.observed_cpu_id != s.expected_cpu_id);
            }
            jitters.sort_unstable();
            let n = jitters.len();
            let p99 = jitters[(n - 1) * 99 / 100];
            let (mut alerts_zh, mut grade) = (Vec::new(), Grade::Healthy);
            if p99 >= th.critical_p99_jitter_ns {
                grade = Grade::Critical;
                alerts_zh.push(format!("P99 抖动 {}ns 严重超标", p99));
            } else if p99 >= th.warn_p99_jitter_ns {
                grade = grade.max(Grade::Warning);
                alerts_zh.push(format!("P99 抖动 {}ns 告警", p99));
            }
            if max_x >= th.consecutive_xrun_circuit_breaker {
                grade = Grade::Critical;
                alerts_zh.push(format!("连续 {} 次 XRun 熔断", max_x));
            }
            if peak > th.max_budget_utilization_permille {
                grade = grade.max(Grade::Warning);
                alerts_zh.push(format!("预算占用 {}‰ 超标", peak));
            }
            if migs >= th.max_cpu_migrations_before_alert {
                grade = grade.max(Grade::Warning);
                alerts_zh.push(format!("跨核迁移 {} 次", migs));
            }
            overall_grade = overall_grade.max(grade);
            total_samples += n;
            total_xruns += xruns;
            total_cpu_migrations += migs;
            thread_summaries.insert(
                tid,
                ThreadJitterSummary {
                    thread_id: tid,
                    sample_count: n,
                    min_jitter_ns: jitters[0],
                    avg_jitter_ns: (sum / (n as u128)) as u64,
                    p50_jitter_ns: jitters[(n - 1) * 50 / 100],
                    p95_jitter_ns: jitters[(n - 1) * 95 / 100],
                    p99_jitter_ns: p99,
                    max_jitter_ns: jitters[n - 1],
                    peak_budget_utilization_permille: peak,
                    total_xruns: xruns,
                    max_consecutive_xruns: max_x,
                    cpu_migration_count: migs,
                    health_grade: grade,
                    alerts_zh,
                },
            );
        }
        Ok(PoolJitterAuditReport {
            overall_grade,
            total_samples,
            total_xruns,
            total_cpu_migrations,
            thread_summaries,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerThermalState {
    AcHighPerformance,
    BatteryBalanced,
    BatterySaver,
    ThermalThrottling { package_temp_celsius_tenths: i32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DegradationLevel {
    Nominal,
    ThrottleAwareRebalance,
    BufferExpansionSafeMode,
    EmergencySingleCoreFallback,
}

impl DegradationLevel {
    pub fn recommended_buffer_multiplier(self) -> u32 {
        match self {
            Self::Nominal | Self::ThrottleAwareRebalance => 1,
            Self::BufferExpansionSafeMode => 2,
            Self::EmergencySingleCoreFallback => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopologyEventKind {
    CpuOffline {
        logical_cpu_id: u16,
    },
    CpuOnline {
        logical_cpu_id: u16,
    },
    CoreParked {
        logical_cpu_id: u16,
    },
    CoreUnparked {
        logical_cpu_id: u16,
    },
    FrequencyScaled {
        logical_cpu_id: u16,
        new_freq_mhz: u32,
    },
    PowerThermalChanged {
        new_state: PowerThermalState,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyChangeEvent {
    pub timestamp_ms: u64,
    pub kind: TopologyEventKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DegradationPolicyConfig {
    pub min_p_core_freq_ratio_permille: u32,
    pub thermal_critical_celsius_tenths: i32,
    pub recovery_hysteresis_ms: u64,
    pub min_online_p_cores_for_nominal: usize,
}

impl Default for DegradationPolicyConfig {
    fn default() -> Self {
        Self {
            min_p_core_freq_ratio_permille: 700,
            thermal_critical_celsius_tenths: 920,
            recovery_hysteresis_ms: 5_000,
            min_online_p_cores_for_nominal: 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DegradationTransitionDecision {
    pub previous_level: DegradationLevel,
    pub current_level: DegradationLevel,
    pub requires_rebind: bool,
    pub recommended_buffer_multiplier: u32,
    pub recovery_held_by_hysteresis: bool,
}

#[derive(Debug, Clone)]
pub struct ThermalHotplugDegradationController {
    config: DegradationPolicyConfig,
    current_level: DegradationLevel,
    power_state: PowerThermalState,
    last_degrade_timestamp_ms: Option<u64>,
}

fn cpu_mut(t: &mut CpuTopologySnapshot, id: u16) -> SpecResult<&mut LogicalCpuDescriptor> {
    t.logical_cpus
        .iter_mut()
        .find(|c| c.logical_cpu_id == id)
        .ok_or(RealtimeAffinityError::InvalidInput(
            u32::from(id),
            "未知逻辑核心",
        ))
}

impl ThermalHotplugDegradationController {
    pub fn new(config: DegradationPolicyConfig) -> SpecResult<Self> {
        if !(1..=1500).contains(&config.min_p_core_freq_ratio_permille) {
            return Err(RealtimeAffinityError::InvalidPolicyConfig(
                "min_p_core_freq_ratio_permille",
                "需在 1..=1500‰",
            ));
        }
        if !(500..=1250).contains(&config.thermal_critical_celsius_tenths) {
            return Err(RealtimeAffinityError::InvalidPolicyConfig(
                "thermal_critical_celsius_tenths",
                "温度阈值非法",
            ));
        }
        Ok(Self {
            config,
            current_level: DegradationLevel::Nominal,
            power_state: PowerThermalState::AcHighPerformance,
            last_degrade_timestamp_ms: None,
        })
    }

    pub fn current_level(&self) -> DegradationLevel {
        self.current_level
    }

    pub fn apply_event(
        &mut self,
        topo: &mut CpuTopologySnapshot,
        ev: &TopologyChangeEvent,
    ) -> SpecResult<DegradationTransitionDecision> {
        use DegradationLevel as Lvl;
        use PowerThermalState as Pwr;
        use TopologyEventKind as Ev;
        topo.validate()?;
        let mut rebind = false;
        match ev.kind {
            Ev::CpuOffline { logical_cpu_id: id } | Ev::CpuOnline { logical_cpu_id: id } => {
                cpu_mut(topo, id)?.is_online = matches!(ev.kind, Ev::CpuOnline { .. });
                rebind = true;
            }
            Ev::CoreParked { logical_cpu_id: id } | Ev::CoreUnparked { logical_cpu_id: id } => {
                let parked = matches!(ev.kind, Ev::CoreParked { .. });
                cpu_mut(topo, id)?.is_parked = parked;
                rebind |= parked;
            }
            Ev::FrequencyScaled {
                logical_cpu_id: id,
                new_freq_mhz: f,
            } => {
                let cpu = topo
                    .logical_cpus
                    .iter_mut()
                    .find(|c| c.logical_cpu_id == id)
                    .ok_or(RealtimeAffinityError::InvalidInput(
                        u32::from(id),
                        "未知逻辑核心",
                    ))?;
                if f > cpu.base_freq_mhz.saturating_mul(3) {
                    return Err(RealtimeAffinityError::InvalidInput(0, "核心频率非法"));
                }
                cpu.current_freq_mhz = f;
            }
            Ev::PowerThermalChanged { new_state } => {
                if let Pwr::ThermalThrottling {
                    package_temp_celsius_tenths: t,
                } = new_state
                {
                    if !(0..=1500).contains(&t) {
                        return Err(RealtimeAffinityError::InvalidPolicyConfig(
                            "package_temp",
                            "温度读数非法",
                        ));
                    }
                }
                self.power_state = new_state;
            }
        }

        let (online_p, avg_freq) = (
            topo.schedulable_performance_physical_cores().len(),
            topo.average_performance_freq_ratio_permille(),
        );
        let mut target = Lvl::Nominal;
        if online_p == 0 {
            target = Lvl::EmergencySingleCoreFallback;
            rebind = true;
        } else if online_p < self.config.min_online_p_cores_for_nominal {
            target = target.max(Lvl::BufferExpansionSafeMode);
            rebind = true;
        }
        if avg_freq > 0 && avg_freq < self.config.min_p_core_freq_ratio_permille {
            target = target.max(Lvl::ThrottleAwareRebalance);
            rebind = true;
        }
        match self.power_state {
            Pwr::BatteryBalanced if avg_freq < 800 => {
                target = target.max(Lvl::ThrottleAwareRebalance)
            }
            Pwr::BatterySaver => target = target.max(Lvl::BufferExpansionSafeMode),
            Pwr::ThermalThrottling {
                package_temp_celsius_tenths: t,
            } if t >= self.config.thermal_critical_celsius_tenths => {
                target = target.max(Lvl::BufferExpansionSafeMode);
            }
            Pwr::ThermalThrottling { .. } => target = target.max(Lvl::ThrottleAwareRebalance),
            _ => {}
        }

        let (prev, mut held) = (self.current_level, false);
        if target > prev {
            self.current_level = target;
            self.last_degrade_timestamp_ms = Some(ev.timestamp_ms);
        } else if target < prev {
            let dt = self
                .last_degrade_timestamp_ms
                .map(|ts| ev.timestamp_ms.saturating_sub(ts))
                .unwrap_or(self.config.recovery_hysteresis_ms);
            if dt >= self.config.recovery_hysteresis_ms {
                self.current_level = target;
            } else {
                held = true;
            }
        }
        Ok(DegradationTransitionDecision {
            previous_level: prev,
            current_level: self.current_level,
            requires_rebind: rebind,
            recommended_buffer_multiplier: self.current_level.recommended_buffer_multiplier(),
            recovery_held_by_hysteresis: held,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SynchronizationPrimitiveKind {
    LockFreeSpscRingBuffer,
    AtomicWaitFreeLoadStore,
    TryLockNonBlocking,
    AdaptiveSpinLock,
    BlockingMutex,
    BlockingRwLock,
    HeapAllocation,
    BlockingSystemIo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PriorityInversionRiskKind {
    BlockingPrimitiveInStrictRt,
    CrossPriorityContention,
    WcetBudgetExceeded,
    PriorityCeilingViolation,
    LockOrderCycleDetected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriticalSectionOperation {
    pub thread_id: u32,
    pub role: RealtimeThreadRole,
    pub resource_id: String,
    pub primitive: SynchronizationPrimitiveKind,
    pub held_resources_before: Vec<String>,
    pub estimated_wcet_ns: u64,
    pub allows_priority_inheritance: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorityCeilingEntry {
    pub resource_id: String,
    pub ceiling_priority_rank: u8,
    pub allow_spin_fallback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorityInversionViolation {
    pub risk_kind: PriorityInversionRiskKind,
    pub thread_id: u32,
    pub resource_id: String,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriticalSectionAuditReport {
    pub compliant: bool,
    pub checked_operations: usize,
    pub lock_free_ratio_permille: u32,
    pub violations: Vec<PriorityInversionViolation>,
}

#[derive(Debug, Clone)]
pub struct PriorityInversionGuard {
    max_wcet_ns: u64,
    ceiling_table: BTreeMap<String, PriorityCeilingEntry>,
}

impl PriorityInversionGuard {
    pub fn new(max_wcet_ns: u64, ceilings: Vec<PriorityCeilingEntry>) -> SpecResult<Self> {
        if max_wcet_ns == 0 {
            return Err(RealtimeAffinityError::InvalidPolicyConfig(
                "max_wcet_ns",
                "必须大于 0",
            ));
        }
        let mut ceiling_table = BTreeMap::new();
        for e in ceilings {
            if e.resource_id.trim().is_empty() || ceiling_table.contains_key(&e.resource_id) {
                return Err(RealtimeAffinityError::InvalidPolicyConfig(
                    "resource_id",
                    "天花板资源为空或重复",
                ));
            }
            ceiling_table.insert(e.resource_id.clone(), e);
        }
        Ok(Self {
            max_wcet_ns,
            ceiling_table,
        })
    }

    pub fn audit_operations(
        &self,
        ops: &[CriticalSectionOperation],
    ) -> SpecResult<CriticalSectionAuditReport> {
        use PriorityInversionRiskKind as Risk;
        use SynchronizationPrimitiveKind as Prim;
        let (mut violations, mut lf_cnt) = (Vec::new(), 0usize);
        let mut holders: BTreeMap<String, BTreeSet<(u8, u32, Prim)>> = BTreeMap::new();
        let mut graph: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        let mut add = |risk_kind, thread_id, res: &str, detail_zh| {
            violations.push(PriorityInversionViolation {
                risk_kind,
                thread_id,
                resource_id: res.to_string(),
                detail_zh,
            });
        };

        for op in ops {
            if op.resource_id.trim().is_empty() {
                return Err(RealtimeAffinityError::InvalidInput(
                    op.thread_id,
                    "资源标识为空",
                ));
            }
            if matches!(
                op.primitive,
                Prim::LockFreeSpscRingBuffer | Prim::AtomicWaitFreeLoadStore
            ) {
                lf_cnt += 1;
            }
            if op.role.is_strict_realtime()
                && matches!(
                    op.primitive,
                    Prim::BlockingMutex
                        | Prim::BlockingRwLock
                        | Prim::HeapAllocation
                        | Prim::BlockingSystemIo
                )
            {
                add(
                    Risk::BlockingPrimitiveInStrictRt,
                    op.thread_id,
                    &op.resource_id,
                    String::from("实时线程禁止阻塞原语"),
                );
            }
            if op.role.is_strict_realtime() && op.estimated_wcet_ns > self.max_wcet_ns {
                add(
                    Risk::WcetBudgetExceeded,
                    op.thread_id,
                    &op.resource_id,
                    format!("WCET {}ns 超上限", op.estimated_wcet_ns),
                );
            }
            if let Some(c) = self.ceiling_table.get(&op.resource_id) {
                let r = op.role.priority_rank();
                if r > c.ceiling_priority_rank
                    && !matches!(
                        op.primitive,
                        Prim::LockFreeSpscRingBuffer | Prim::AtomicWaitFreeLoadStore
                    )
                {
                    add(
                        Risk::PriorityCeilingViolation,
                        op.thread_id,
                        &op.resource_id,
                        format!("级别 {} 超天花板 {}", r, c.ceiling_priority_rank),
                    );
                }
                if op.primitive == Prim::AdaptiveSpinLock && !c.allow_spin_fallback {
                    add(
                        Risk::PriorityCeilingViolation,
                        op.thread_id,
                        &op.resource_id,
                        String::from("禁止自旋回退"),
                    );
                }
            }
            if !matches!(
                op.primitive,
                Prim::LockFreeSpscRingBuffer | Prim::AtomicWaitFreeLoadStore
            ) {
                holders.entry(op.resource_id.clone()).or_default().insert((
                    op.role.priority_rank(),
                    op.thread_id,
                    op.primitive,
                ));
                for h in op
                    .held_resources_before
                    .iter()
                    .filter(|h| *h != &op.resource_id)
                {
                    graph
                        .entry(h.clone())
                        .or_default()
                        .insert(op.resource_id.clone());
                }
            }
        }

        for (res, set) in &holders {
            let (max_r, min_r) = (
                set.iter().map(|x| x.0).max().unwrap_or(0),
                set.iter().map(|x| x.0).min().unwrap_or(0),
            );
            let blk = set.iter().any(|x| {
                matches!(
                    x.2,
                    Prim::AdaptiveSpinLock | Prim::BlockingMutex | Prim::BlockingRwLock
                )
            });
            let has_pi = ops.iter().any(|o| {
                &o.resource_id == res
                    && o.role.priority_rank() == min_r
                    && o.allows_priority_inheritance
            });
            if max_r >= 80 && min_r <= 40 && blk && !has_pi {
                let tid = set.iter().find(|x| x.0 == max_r).map(|x| x.1).unwrap_or(0);
                add(
                    Risk::CrossPriorityContention,
                    tid,
                    res,
                    format!("高低优争用 {} 无优先级继承", res),
                );
            }
        }
        if let Some(cyc) = detect_lock_cycle(&graph) {
            add(
                Risk::LockOrderCycleDetected,
                0,
                &cyc,
                format!("锁顺序环路：{}", cyc),
            );
        }

        let n = ops.len();
        let ratio = if n == 0 {
            1000
        } else {
            (lf_cnt * 1000 / n) as u32
        };
        Ok(CriticalSectionAuditReport {
            compliant: violations.is_empty(),
            checked_operations: n,
            lock_free_ratio_permille: ratio,
            violations,
        })
    }
}

fn detect_lock_cycle(g: &BTreeMap<String, BTreeSet<String>>) -> Option<String> {
    let (mut vis, mut stk) = (BTreeSet::new(), BTreeSet::new());
    g.keys().find_map(|n| {
        (!vis.contains(n))
            .then(|| dfs_cycle(n, g, &mut vis, &mut stk))
            .flatten()
    })
}

fn dfs_cycle(
    n: &str,
    g: &BTreeMap<String, BTreeSet<String>>,
    vis: &mut BTreeSet<String>,
    stk: &mut BTreeSet<String>,
) -> Option<String> {
    vis.insert(n.to_string());
    stk.insert(n.to_string());
    if let Some(ns) = g.get(n) {
        for next in ns {
            if stk.contains(next) {
                return Some(next.clone());
            }
            if !vis.contains(next)
                && let Some(hit) = dfs_cycle(next, g, vis, stk)
            {
                return Some(hit);
            }
        }
    }
    stk.remove(n);
    None
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimeAffinityComplianceReport {
    pub schema_version: u32,
    pub platform: TargetOsPlatform,
    pub affinity_plan: AffinityAllocationPlan,
    pub schedule_mappings: BTreeMap<u32, RtScheduleMappingResult>,
    pub jitter_report: PoolJitterAuditReport,
    pub degradation_level: DegradationLevel,
    pub critical_section_report: CriticalSectionAuditReport,
    pub overall_compliant: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone)]
pub struct RealtimeThreadAffinitySpecEngine {
    platform: TargetOsPlatform,
    audio_period_us: u32,
    capabilities: PlatformPrivilegeCapabilities,
    isolation_policy: CoreIsolationPolicy,
    jitter_thresholds: JitterTelemetryThresholds,
    degradation_controller: ThermalHotplugDegradationController,
    priority_guard: PriorityInversionGuard,
    telemetry: WakeupJitterTelemetryCollector,
}

impl RealtimeThreadAffinitySpecEngine {
    pub fn new(
        platform: TargetOsPlatform,
        audio_period_us: u32,
        capabilities: PlatformPrivilegeCapabilities,
        isolation_policy: CoreIsolationPolicy,
        jitter_thresholds: JitterTelemetryThresholds,
        degradation_config: DegradationPolicyConfig,
        max_rt_wcet_ns: u64,
        ceilings: Vec<PriorityCeilingEntry>,
    ) -> SpecResult<Self> {
        Ok(Self {
            platform,
            audio_period_us,
            capabilities,
            isolation_policy,
            jitter_thresholds,
            degradation_controller: ThermalHotplugDegradationController::new(degradation_config)?,
            priority_guard: PriorityInversionGuard::new(max_rt_wcet_ns, ceilings)?,
            telemetry: WakeupJitterTelemetryCollector::new(),
        })
    }

    pub fn record_wakeup_sample(&mut self, sample: WakeupSample) -> SpecResult<()> {
        self.telemetry.record_sample(sample)
    }

    pub fn handle_topology_event(
        &mut self,
        topo: &mut CpuTopologySnapshot,
        ev: &TopologyChangeEvent,
    ) -> SpecResult<DegradationTransitionDecision> {
        self.degradation_controller.apply_event(topo, ev)
    }

    pub fn evaluate_compliance(
        &self,
        topo: &CpuTopologySnapshot,
        reqs: &[WorkerThreadRequest],
        ops: &[CriticalSectionOperation],
    ) -> SpecResult<RealtimeAffinityComplianceReport> {
        let affinity_plan =
            AffinityTopologyPlanner::build_plan(topo, reqs, &self.isolation_policy)?;
        let (mut schedule_mappings, mut priv_fail) = (BTreeMap::new(), false);
        for r in reqs {
            let m = RtSchedulePolicyMapper::map_role_policy(
                self.platform,
                r.role,
                self.audio_period_us,
                &self.capabilities,
            )?;
            priv_fail |= !m.privilege_satisfied;
            schedule_mappings.insert(r.thread_id, m);
        }
        let jitter_report = self.telemetry.audit(&self.jitter_thresholds)?;
        let critical_section_report = self.priority_guard.audit_operations(ops)?;
        let degradation_level = self.degradation_controller.current_level();
        let overall_compliant = !priv_fail
            && jitter_report.overall_grade != TelemetryHealthGrade::Critical
            && degradation_level < DegradationLevel::EmergencySingleCoreFallback
            && critical_section_report.compliant;
        let summary_zh = if overall_compliant {
            format!("规范审计通过：{} 线程", affinity_plan.bindings.len())
        } else {
            format!(
                "规范审计未通过：违规 {} 项",
                critical_section_report.violations.len()
            )
        };
        Ok(RealtimeAffinityComplianceReport {
            schema_version: spec_schema_version(),
            platform: self.platform,
            affinity_plan,
            schedule_mappings,
            jitter_report,
            degradation_level,
            critical_section_report,
            overall_compliant,
            summary_zh,
        })
    }
}
