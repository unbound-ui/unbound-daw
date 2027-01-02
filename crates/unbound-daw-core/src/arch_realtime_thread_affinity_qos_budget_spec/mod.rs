use core::fmt;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

const PERMILLE: u32 = 1000;
const NS_PER_SEC: u128 = 1_000_000_000;
const SMT_PENALTY: u32 = 180;
const ECORE_PENALTY: u32 = 240;
const NUMA_PENALTY: u32 = 90;

const L0: SheddingLevel = SheddingLevel::Level0Nominal;
const L1: SheddingLevel = SheddingLevel::Level1OversamplingStepDown;
const L2: SheddingLevel = SheddingLevel::Level2NonEssentialPluginBypass;
const L3: SheddingLevel = SheddingLevel::Level3AggressiveOversamplingAndAuxBypass;
const L4: SheddingLevel = SheddingLevel::Level4EmergencySafeMode;

type ErrKind = RealtimeAffinityQosError;
type Res<T> = Result<T, ErrKind>;
type Act = SheddingAction;
type Cpu = LogicalCpuDescriptor;
type Topo = CpuTopologySnapshot;
type Budget = CallbackDeadlineBudget;
type Sample = CallbackSampleRecord;
type Stats = DeadlineViolationStats;
type Out = CycleEvaluationOutcome;

fn bad_order(m: &str) -> ErrKind {
    ErrKind::InvalidThresholdOrder(String::from(m))
}

fn scale_pm(v: u64, pm: u32) -> u64 {
    let n = (u128::from(v) * u128::from(pm)) / u128::from(PERMILLE);
    u64::try_from(n).map_or(u64::MAX, |x| x)
}

fn ratio_pm(num: u64, den: u64) -> u32 {
    if den == 0 {
        return 0;
    }
    let n = (u128::from(num) * u128::from(PERMILLE)) / u128::from(den);
    u32::try_from(n).map_or(u32::MAX, |x| x)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RealtimeAffinityQosError {
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    EmptyCpuTopology,
    DuplicateLogicalCpu(u16),
    InvalidCoreTopology(String),
    InsufficientPerformanceCores(usize, usize),
    InvalidWorkerRoleCount(ThreadRole, usize),
    InvalidBudgetRatio(u32),
    InvalidThresholdOrder(String),
    InvalidWindowSize(usize),
    InvalidOversamplingFactor(u8),
    DuplicatePluginNode(String),
    InvalidQosPriorityRange(TargetOsPlatform, u16),
    TelemetryTimestampRegression(u64, u64),
    ZeroDeadlineBudget,
}

impl fmt::Display for RealtimeAffinityQosError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(v) => write!(f, "采样率无效：{} Hz", v),
            Self::InvalidBufferFrames(v) => write!(f, "音频缓冲帧数无效：{}", v),
            Self::EmptyCpuTopology => f.write_str("处理器拓扑快照为空"),
            Self::DuplicateLogicalCpu(v) => write!(f, "存在重复逻辑核心编号：{}", v),
            Self::InvalidCoreTopology(d) => write!(f, "处理器拓扑无效：{}", d),
            Self::InsufficientPerformanceCores(r, a) => {
                write!(f, "性能核心不足：需 {} 仅 {}", r, a)
            }
            Self::InvalidWorkerRoleCount(r, n) => {
                write!(f, "角色 {} 线程数无效：{}", r.label_zh(), n)
            }
            Self::InvalidBudgetRatio(t) => write!(f, "预算千分比总和无效：{}‰", t),
            Self::InvalidThresholdOrder(d) => write!(f, "过载降级阈值顺序无效：{}", d),
            Self::InvalidWindowSize(s) => write!(f, "滑动窗口大小无效：{}", s),
            Self::InvalidOversamplingFactor(k) => write!(f, "过采样倍率无效：{}x", k),
            Self::DuplicatePluginNode(id) => write!(f, "插件降载档案重复：{}", id),
            Self::InvalidQosPriorityRange(p, v) => {
                write!(f, "平台 {} 优先级 {} 越界", p.label_zh(), v)
            }
            Self::TelemetryTimestampRegression(a, b) => write!(f, "采样序号倒退：{} -> {}", a, b),
            Self::ZeroDeadlineBudget => f.write_str("音频回调截止时间预算为零纳秒"),
        }
    }
}

impl std::error::Error for RealtimeAffinityQosError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoreArchitectureClass {
    PerformanceCore,
    EfficiencyCore,
    LowPowerEfficiencyCore,
    HomogeneousCore,
}

impl CoreArchitectureClass {
    pub fn is_audio_preferred(self) -> bool {
        matches!(self, Self::PerformanceCore | Self::HomogeneousCore)
    }

    pub fn is_efficiency_tier(self) -> bool {
        matches!(self, Self::EfficiencyCore | Self::LowPowerEfficiencyCore)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LogicalCpuId(pub u16);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PhysicalCoreId(pub u16);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CacheDomainId(pub u16);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NumaNodeId(pub u16);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalCpuDescriptor {
    pub logical_id: LogicalCpuId,
    pub physical_core_id: PhysicalCoreId,
    pub core_class: CoreArchitectureClass,
    pub smt_sibling_index: u8,
    pub l3_cache_domain: CacheDomainId,
    pub numa_node: NumaNodeId,
    pub max_clock_mhz: u32,
    pub isolated_by_os: bool,
    pub irq_noise_score: u16,
}

impl LogicalCpuDescriptor {
    fn rank(
        &self,
        numa: Option<NumaNodeId>,
        l3: Option<CacheDomainId>,
    ) -> (u8, u8, u8, u8, u16, u32, u16) {
        (
            u8::from(numa.is_some_and(|t| t != self.numa_node)),
            u8::from(l3.is_some_and(|t| t != self.l3_cache_domain)),
            u8::from(!self.isolated_by_os),
            u8::from(self.smt_sibling_index != 0),
            self.irq_noise_score,
            u32::MAX - self.max_clock_mhz,
            self.logical_id.0,
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuTopologySnapshot {
    cpus: BTreeMap<LogicalCpuId, LogicalCpuDescriptor>,
    phys_map: BTreeMap<PhysicalCoreId, Vec<LogicalCpuId>>,
}

impl CpuTopologySnapshot {
    pub fn from_descriptors(descriptors: Vec<LogicalCpuDescriptor>) -> Res<Self> {
        if descriptors.is_empty() {
            return Err(ErrKind::EmptyCpuTopology);
        }
        let mut cpus = BTreeMap::new();
        let mut phys_map: BTreeMap<PhysicalCoreId, Vec<LogicalCpuId>> = BTreeMap::new();
        let mut cls: BTreeMap<PhysicalCoreId, CoreArchitectureClass> = BTreeMap::new();
        for d in descriptors {
            if d.max_clock_mhz == 0 {
                let m = format!("核心 {} 主频为零", d.logical_id.0);
                return Err(ErrKind::InvalidCoreTopology(m));
            }
            if cpus.contains_key(&d.logical_id) {
                return Err(ErrKind::DuplicateLogicalCpu(d.logical_id.0));
            }
            let prev = cls.insert(d.physical_core_id, d.core_class);
            if prev.is_some_and(|p| p != d.core_class) {
                let m = format!("物理核 {} 类别冲突", d.physical_core_id.0);
                return Err(ErrKind::InvalidCoreTopology(m));
            }
            phys_map
                .entry(d.physical_core_id)
                .or_default()
                .push(d.logical_id);
            cpus.insert(d.logical_id, d);
        }
        phys_map.values_mut().for_each(|g| g.sort());
        Ok(Self { cpus, phys_map })
    }

    pub fn logical_cpu_count(&self) -> usize {
        self.cpus.len()
    }

    pub fn physical_core_count(&self) -> usize {
        self.phys_map.len()
    }

    pub fn is_hybrid_architecture(&self) -> bool {
        let p = self
            .cpus
            .values()
            .any(|d| d.core_class == CoreArchitectureClass::PerformanceCore);
        p && self
            .cpus
            .values()
            .any(|d| d.core_class.is_efficiency_tier())
    }

    pub fn smt_siblings(&self, id: LogicalCpuId) -> Vec<LogicalCpuId> {
        let g = self
            .cpus
            .get(&id)
            .and_then(|d| self.phys_map.get(&d.physical_core_id));
        g.map_or_else(Vec::new, |v| {
            v.iter().copied().filter(|x| *x != id).collect()
        })
    }

    fn count_phys(&self, pred: impl Fn(&Cpu) -> bool) -> usize {
        self.cpus
            .values()
            .filter(|d| pred(d))
            .map(|d| d.physical_core_id)
            .collect::<BTreeSet<_>>()
            .len()
    }

    pub fn physical_core_count_by_class(&self, class: CoreArchitectureClass) -> usize {
        self.count_phys(|d| d.core_class == class)
    }

    pub fn audio_preferred_physical_core_count(&self) -> usize {
        self.count_phys(|d| d.core_class.is_audio_preferred())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThreadRole {
    AudioCallbackMaster,
    DspGraphWorker,
    MidiClockScheduler,
    DiskStreamingIo,
    UiMeteringBridge,
    PluginGuiOffload,
}

impl ThreadRole {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::AudioCallbackMaster => "实时音频主回调线程",
            Self::DspGraphWorker => "音频处理图工作线程",
            Self::MidiClockScheduler => "精确时钟与事件调度线程",
            Self::DiskStreamingIo => "磁盘流式读写线程",
            Self::UiMeteringBridge => "界面电平桥接线程",
            Self::PluginGuiOffload => "插件界面卸载线程",
        }
    }

    pub fn is_hard_realtime(self) -> bool {
        matches!(
            self,
            Self::AudioCallbackMaster | Self::DspGraphWorker | Self::MidiClockScheduler
        )
    }

    pub fn default_qos_class(self) -> QosClass {
        match self {
            Self::AudioCallbackMaster => QosClass::AudioRealtimeCritical,
            Self::DspGraphWorker => QosClass::AudioDspWorkerRt,
            Self::MidiClockScheduler => QosClass::MidiTimingHigh,
            Self::DiskStreamingIo => QosClass::StreamingIoElevated,
            Self::UiMeteringBridge | Self::PluginGuiOffload => QosClass::BackgroundControlNormal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SmtAvoidancePolicy {
    StrictSingleThreadPerPhysicalCore,
    PrimaryAudioExclusiveWorkersShared,
    AllowSiblingOverflowWithPenalty,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HybridCoreIsolationPolicy {
    StrictPCoreOnlyForAudio,
    PCoreCallbackMixedWorkers,
    HomogeneousFallback,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetOsPlatform {
    WindowsMmcss,
    MacOsAudioWorkgroup,
    LinuxRtFifo,
    LinuxSchedDeadline,
}

impl TargetOsPlatform {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WindowsMmcss => "Windows 多媒体类调度服务",
            Self::MacOsAudioWorkgroup => "macOS 实时音频工作组",
            Self::LinuxRtFifo => "Linux 实时先进先出调度",
            Self::LinuxSchedDeadline => "Linux 实时截止时间调度",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum QosClass {
    AudioRealtimeCritical,
    AudioDspWorkerRt,
    MidiTimingHigh,
    StreamingIoElevated,
    BackgroundControlNormal,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformQosProfile {
    pub platform: TargetOsPlatform,
    pub role: ThreadRole,
    pub qos_class: QosClass,
    pub priority_level: u16,
    pub scheduler_policy_name: String,
    pub deadline_runtime_ns: Option<u64>,
    pub deadline_period_ns: Option<u64>,
    pub priority_inheritance_guard: bool,
    pub power_throttling_disabled: bool,
}

impl PlatformQosProfile {
    pub fn validate(&self) -> Res<()> {
        let range = match self.platform {
            TargetOsPlatform::WindowsMmcss => 1..=31,
            TargetOsPlatform::MacOsAudioWorkgroup => 10..=63,
            TargetOsPlatform::LinuxRtFifo => 1..=99,
            TargetOsPlatform::LinuxSchedDeadline => 1..=100,
        };
        if !range.contains(&self.priority_level) {
            return Err(ErrKind::InvalidQosPriorityRange(
                self.platform,
                self.priority_level,
            ));
        }
        Ok(())
    }
}

const ALL_ROLES: [ThreadRole; 6] = [
    ThreadRole::AudioCallbackMaster,
    ThreadRole::DspGraphWorker,
    ThreadRole::MidiClockScheduler,
    ThreadRole::DiskStreamingIo,
    ThreadRole::UiMeteringBridge,
    ThreadRole::PluginGuiOffload,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QosPolicyCatalog {
    pub platform: TargetOsPlatform,
    profiles: BTreeMap<ThreadRole, PlatformQosProfile>,
}

impl QosPolicyCatalog {
    pub fn build_for_platform(
        platform: TargetOsPlatform,
        period_ns: u64,
        dsp_ns: u64,
    ) -> Res<Self> {
        use TargetOsPlatform::*;
        if period_ns == 0 {
            return Err(ErrKind::ZeroDeadlineBudget);
        }
        let (prios, rt_pol, bg_pol) = match platform {
            WindowsMmcss => ([26u16, 24, 22, 14, 8, 6], "MMCSS:ProAudio", "Win32:Normal"),
            MacOsAudioWorkgroup => ([60, 56, 50, 37, 25, 17], "AudioWorkgroup", "QOS:Utility"),
            LinuxRtFifo => ([88, 82, 76, 45, 15, 10], "SCHED_FIFO", "SCHED_OTHER"),
            LinuxSchedDeadline => ([95, 88, 80, 48, 16, 12], "SCHED_DEADLINE", "SCHED_OTHER"),
        };
        let dl = matches!(platform, LinuxSchedDeadline | MacOsAudioWorkgroup);
        let mut profiles = BTreeMap::new();
        for (i, role) in ALL_ROLES.into_iter().enumerate() {
            let rt = role.is_hard_realtime();
            let rt_ns = [dsp_ns, dsp_ns * 9 / 10, dsp_ns / 4][i.min(2)].max(1);
            let prof = PlatformQosProfile {
                platform,
                role,
                qos_class: role.default_qos_class(),
                priority_level: prios[i],
                scheduler_policy_name: String::from(if rt { rt_pol } else { bg_pol }),
                deadline_runtime_ns: (rt && dl).then_some(rt_ns.min(period_ns)),
                deadline_period_ns: (rt && dl).then_some(period_ns),
                priority_inheritance_guard: rt,
                power_throttling_disabled: rt,
            };
            prof.validate()?;
            profiles.insert(role, prof);
        }
        Ok(Self { platform, profiles })
    }

    pub fn profile(&self, role: ThreadRole) -> Option<&PlatformQosProfile> {
        self.profiles.get(&role)
    }

    pub fn verify_monotonic_hierarchy(&self) -> bool {
        let p: Vec<u16> = ALL_ROLES
            .iter()
            .filter_map(|r| self.profiles.get(r).map(|x| x.priority_level))
            .collect();
        p.len() == 6 && p[0] > p[1] && p[1] >= p[2] && p[2] > p[3] && p[3] > p[4] && p[4] >= p[5]
    }

    pub fn all_profiles(&self) -> Vec<&PlatformQosProfile> {
        self.profiles.values().collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityPlanRequest {
    pub dsp_worker_count: usize,
    pub include_midi_thread: bool,
    pub disk_io_threads: usize,
    pub ui_bridge_threads: usize,
    pub plugin_gui_threads: usize,
    pub smt_policy: SmtAvoidancePolicy,
    pub hybrid_policy: HybridCoreIsolationPolicy,
    pub allow_same_l3_packing: bool,
}

impl AffinityPlanRequest {
    pub fn validate(&self) -> Res<()> {
        use ThreadRole::*;
        for (r, n, lo, hi) in [
            (DspGraphWorker, self.dsp_worker_count, 1, 128),
            (DiskStreamingIo, self.disk_io_threads, 0, 32),
            (UiMeteringBridge, self.ui_bridge_threads, 0, 16),
            (PluginGuiOffload, self.plugin_gui_threads, 0, 16),
        ] {
            if !(lo..=hi).contains(&n) {
                return Err(ErrKind::InvalidWorkerRoleCount(r, n));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerThreadBinding {
    pub thread_name: String,
    pub role: ThreadRole,
    pub assigned_logical_cpus: BTreeSet<LogicalCpuId>,
    pub primary_physical_core: PhysicalCoreId,
    pub primary_core_class: CoreArchitectureClass,
    pub shares_smt_with_audio: bool,
    pub qos_profile: PlatformQosProfile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityAllocationPlan {
    pub bindings: Vec<WorkerThreadBinding>,
    pub reserved_smt_siblings: BTreeSet<LogicalCpuId>,
    pub audio_physical_cores: BTreeSet<PhysicalCoreId>,
    pub background_logical_cpus: BTreeSet<LogicalCpuId>,
    pub p_core_isolation_verified: bool,
    pub smt_contention_count: usize,
    pub e_core_spill_count: usize,
    pub cross_numa_audio_hops: usize,
    pub effective_headroom_derating_permille: u32,
}

struct PlanState<'a> {
    topo: &'a CpuTopologySnapshot,
    qos: &'a QosPolicyCatalog,
    numa: Option<NumaNodeId>,
    l3: Option<CacheDomainId>,
    lc: BTreeSet<LogicalCpuId>,
    pc: BTreeSet<PhysicalCoreId>,
    smt: BTreeSet<LogicalCpuId>,
    out: Vec<WorkerThreadBinding>,
}

impl<'a> PlanState<'a> {
    fn pick(&self, ap: bool, smt: bool) -> Option<&'a Cpu> {
        self.topo
            .cpus
            .values()
            .filter(|d| {
                !self.lc.contains(&d.logical_id)
                    && (!ap || d.core_class.is_audio_preferred())
                    && (smt || !self.pc.contains(&d.physical_core_id))
            })
            .min_by_key(|d| d.rank(self.numa, self.l3))
    }

    fn claim(&mut self, c: &Cpu, name: String, role: ThreadRole) -> Res<(bool, bool)> {
        let qp = self
            .qos
            .profile(role)
            .cloned()
            .ok_or(ErrKind::ZeroDeadlineBudget)?;
        let shared = self.pc.contains(&c.physical_core_id);
        if shared {
            self.smt.remove(&c.logical_id);
        } else {
            self.smt.extend(
                self.topo
                    .smt_siblings(c.logical_id)
                    .into_iter()
                    .filter(|x| !self.lc.contains(x)),
            );
        }
        self.lc.insert(c.logical_id);
        self.pc.insert(c.physical_core_id);
        self.out.push(WorkerThreadBinding {
            thread_name: name,
            role,
            assigned_logical_cpus: BTreeSet::from([c.logical_id]),
            primary_physical_core: c.physical_core_id,
            primary_core_class: c.core_class,
            shares_smt_with_audio: shared,
            qos_profile: qp,
        });
        Ok((shared, c.core_class.is_efficiency_tier()))
    }
}

impl AffinityAllocationPlan {
    pub fn build(topo: &Topo, req: &AffinityPlanRequest, qos: &QosPolicyCatalog) -> Res<Self> {
        use ThreadRole::*;
        req.validate()?;
        let mut st = PlanState {
            topo,
            qos,
            numa: None,
            l3: None,
            lc: BTreeSet::new(),
            pc: BTreeSet::new(),
            smt: BTreeSet::new(),
            out: Vec::new(),
        };
        let have = topo.audio_preferred_physical_core_count();
        let Some(m) = st.pick(true, false) else {
            return Err(ErrKind::InsufficientPerformanceCores(1, have));
        };
        st.numa = Some(m.numa_node);
        st.l3 = req.allow_same_l3_packing.then_some(m.l3_cache_domain);
        st.claim(m, String::from("audio-rt-master-0"), AudioCallbackMaster)?;
        let (mut sc, mut ec, mut hops) = (0usize, 0usize, 0usize);
        let ok_smt = req.smt_policy != SmtAvoidancePolicy::StrictSingleThreadPerPhysicalCore;
        let ok_e = req.hybrid_policy != HybridCoreIsolationPolicy::StrictPCoreOnlyForAudio;
        for i in 0..req.dsp_worker_count {
            let mut c = st.pick(true, false);
            if c.is_none() && ok_smt {
                c = st.pick(true, true);
            }
            if c.is_none() && ok_e {
                c = st.pick(false, ok_smt);
            }
            let need = 1 + req.dsp_worker_count;
            let Some(c) = c else {
                return Err(ErrKind::InsufficientPerformanceCores(need, st.pc.len()));
            };
            let (s, e) = st.claim(c, format!("audio-dsp-worker-{}", i), DspGraphWorker)?;
            sc += usize::from(s);
            ec += usize::from(e);
            hops += usize::from(c.numa_node != m.numa_node);
        }
        if req.include_midi_thread {
            let c = st
                .pick(true, false)
                .or_else(|| st.pick(false, false))
                .or_else(|| st.pick(false, true));
            if let Some(c) = c {
                let (s, e) = st.claim(c, String::from("audio-midi-clock-0"), MidiClockScheduler)?;
                sc += usize::from(s);
                ec += usize::from(e);
            }
        }
        let (mut ep, mut op) = (BTreeSet::new(), BTreeSet::new());
        for d in topo.cpus.values() {
            if !st.pc.contains(&d.physical_core_id) && !st.lc.contains(&d.logical_id) {
                let dst = if d.core_class.is_efficiency_tier() {
                    &mut ep
                } else {
                    &mut op
                };
                dst.insert(d.logical_id);
            }
        }
        let bg = if ep.is_empty() { op } else { ep };
        let cpus = if bg.is_empty() {
            BTreeSet::from([m.logical_id])
        } else {
            bg.clone()
        };
        let f = cpus
            .iter()
            .next()
            .and_then(|id| topo.cpus.get(id))
            .map_or(m, |d| d);
        for (role, pfx, n) in [
            (DiskStreamingIo, "audio-disk-io", req.disk_io_threads),
            (UiMeteringBridge, "audio-ui-meter", req.ui_bridge_threads),
            (PluginGuiOffload, "audio-plugin-gui", req.plugin_gui_threads),
        ] {
            if n == 0 {
                continue;
            }
            let rq = qos
                .profile(role)
                .cloned()
                .ok_or(ErrKind::ZeroDeadlineBudget)?;
            for i in 0..n {
                st.out.push(WorkerThreadBinding {
                    thread_name: format!("{}-{}", pfx, i),
                    role,
                    assigned_logical_cpus: cpus.clone(),
                    primary_physical_core: f.physical_core_id,
                    primary_core_class: f.core_class,
                    shares_smt_with_audio: st.pc.contains(&f.physical_core_id),
                    qos_profile: rq.clone(),
                });
            }
        }
        let derate = (u32::from(sc > 0) * SMT_PENALTY
            + u32::from(ec > 0) * ECORE_PENALTY
            + u32::from(hops > 0) * NUMA_PENALTY)
            .min(500);
        let bg_clean = bg.iter().all(|id| {
            topo.cpus
                .get(id)
                .is_some_and(|d| !st.pc.contains(&d.physical_core_id))
        });
        Ok(Self {
            bindings: st.out,
            reserved_smt_siblings: st.smt,
            audio_physical_cores: st.pc,
            background_logical_cpus: bg,
            p_core_isolation_verified: ec == 0 && bg_clean,
            smt_contention_count: sc,
            e_core_spill_count: ec,
            cross_numa_audio_hops: hops,
            effective_headroom_derating_permille: derate,
        })
    }

    pub fn bindings_by_role(&self, role: ThreadRole) -> Vec<&WorkerThreadBinding> {
        self.bindings.iter().filter(|b| b.role == role).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackBudgetConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub driver_io_guard_permille: u32,
    pub dsp_graph_budget_permille: u32,
    pub worker_sync_barrier_permille: u32,
    pub safety_headroom_permille: u32,
    pub soft_warning_permille: u32,
    pub overload_trigger_permille: u32,
}

impl CallbackBudgetConfig {
    pub fn balanced_pro_audio(sample_rate_hz: u32, buffer_frames: u32) -> Self {
        Self {
            sample_rate_hz,
            buffer_frames,
            driver_io_guard_permille: 100,
            dsp_graph_budget_permille: 680,
            worker_sync_barrier_permille: 70,
            safety_headroom_permille: 150,
            soft_warning_permille: 750,
            overload_trigger_permille: 880,
        }
    }

    pub fn validate(&self) -> Res<()> {
        if !(8_000..=768_000).contains(&self.sample_rate_hz) {
            return Err(ErrKind::InvalidSampleRate(self.sample_rate_hz));
        }
        if !(16..=8192).contains(&self.buffer_frames) {
            return Err(ErrKind::InvalidBufferFrames(self.buffer_frames));
        }
        let sum = self.driver_io_guard_permille
            + self.dsp_graph_budget_permille
            + self.worker_sync_barrier_permille
            + self.safety_headroom_permille;
        if sum != PERMILLE {
            return Err(ErrKind::InvalidBudgetRatio(sum));
        }
        if self.soft_warning_permille == 0
            || self.soft_warning_permille >= self.overload_trigger_permille
            || self.overload_trigger_permille >= PERMILLE
        {
            return Err(bad_order("软告警与过载阈值无效"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DeadlineBreachSeverity {
    Nominal,
    Elevated,
    SoftBreach,
    HardXRun,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeadlineUtilizationReport {
    pub observed_ns: u64,
    pub period_ns: u64,
    pub utilization_permille: u32,
    pub headroom_remaining_ns: i64,
    pub severity: DeadlineBreachSeverity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackDeadlineBudget {
    pub period_ns: u64,
    pub driver_io_ns: u64,
    pub dsp_graph_ns: u64,
    pub effective_dsp_graph_ns: u64,
    pub worker_sync_ns: u64,
    pub safety_headroom_ns: u64,
    pub soft_warning_ns: u64,
    pub overload_trigger_ns: u64,
    pub hard_deadline_ns: u64,
    pub derating_permille: u32,
}

impl CallbackDeadlineBudget {
    pub fn compute(cfg: &CallbackBudgetConfig, derating: u32) -> Res<Self> {
        cfg.validate()?;
        let num = u128::from(cfg.buffer_frames) * NS_PER_SEC;
        let period_ns = u64::try_from(num / u128::from(cfg.sample_rate_hz)).map_or(u64::MAX, |v| v);
        if period_ns == 0 {
            return Err(ErrKind::ZeroDeadlineBudget);
        }
        let io = scale_pm(period_ns, cfg.driver_io_guard_permille);
        let dsp = scale_pm(period_ns, cfg.dsp_graph_budget_permille);
        let sync = scale_pm(period_ns, cfg.worker_sync_barrier_permille);
        let cap = derating.min(500);
        Ok(Self {
            period_ns,
            driver_io_ns: io,
            dsp_graph_ns: dsp,
            effective_dsp_graph_ns: scale_pm(dsp, PERMILLE - cap),
            worker_sync_ns: sync,
            safety_headroom_ns: period_ns.saturating_sub(io + dsp + sync),
            soft_warning_ns: scale_pm(period_ns, cfg.soft_warning_permille),
            overload_trigger_ns: scale_pm(period_ns, cfg.overload_trigger_permille),
            hard_deadline_ns: period_ns,
            derating_permille: cap,
        })
    }

    pub fn evaluate_callback(&self, observed_ns: u64) -> DeadlineUtilizationReport {
        use DeadlineBreachSeverity::*;
        let mag =
            i64::try_from(observed_ns.abs_diff(self.hard_deadline_ns)).map_or(i64::MAX, |v| v);
        let headroom = if observed_ns <= self.hard_deadline_ns {
            mag
        } else {
            mag.saturating_neg()
        };
        let severity = if observed_ns > self.hard_deadline_ns {
            HardXRun
        } else if observed_ns >= self.overload_trigger_ns {
            SoftBreach
        } else if observed_ns >= self.soft_warning_ns {
            Elevated
        } else {
            Nominal
        };
        DeadlineUtilizationReport {
            observed_ns,
            period_ns: self.period_ns,
            utilization_permille: ratio_pm(observed_ns, self.period_ns.max(1)),
            headroom_remaining_ns: headroom,
            severity,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CallbackSampleRecord {
    pub cycle_seq: u64,
    pub observed_ns: u64,
    pub utilization_permille: u32,
    pub severity: DeadlineBreachSeverity,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XRunTelemetryConfig {
    pub window_capacity: usize,
    pub burst_window_cycles: usize,
    pub burst_xrun_threshold: usize,
    pub ewma_alpha_permille: u32,
}

impl XRunTelemetryConfig {
    pub fn validate(&self) -> Res<()> {
        if self.window_capacity < 4 {
            return Err(ErrKind::InvalidWindowSize(self.window_capacity));
        }
        let ok = self.burst_window_cycles > 0
            && self.burst_window_cycles <= self.window_capacity
            && self.burst_xrun_threshold > 0
            && self.burst_xrun_threshold <= self.burst_window_cycles
            && self.ewma_alpha_permille > 0
            && self.ewma_alpha_permille <= PERMILLE;
        if !ok {
            return Err(bad_order("遥测窗口或平滑系数配置越界"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeadlineViolationStats {
    pub total_cycles_observed: u64,
    pub window_sample_count: usize,
    pub hard_xrun_count: usize,
    pub consecutive_xruns: u32,
    pub consecutive_soft_breaches: u32,
    pub consecutive_nominal_cycles: u32,
    pub recent_burst_xrun_count: usize,
    pub burst_overload_active: bool,
    pub ewma_utilization_permille: u32,
    pub p50_observed_ns: u64,
    pub p95_observed_ns: u64,
    pub p99_observed_ns: u64,
    pub jitter_ratio_permille: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct XRunTelemetryWindow {
    config: XRunTelemetryConfig,
    samples: VecDeque<CallbackSampleRecord>,
    last_seq: Option<u64>,
    total_cycles: u64,
    c_xrun: u32,
    c_soft: u32,
    c_nom: u32,
    ewma: u32,
}

impl XRunTelemetryWindow {
    pub fn new(config: XRunTelemetryConfig) -> Res<Self> {
        config.validate()?;
        Ok(Self {
            config,
            ..Self::default()
        })
    }

    pub fn record_sample(&mut self, seq: u64, obs_ns: u64, budget: &Budget) -> Res<Sample> {
        use DeadlineBreachSeverity::*;
        if let Some(prev) = self.last_seq
            && seq <= prev
        {
            return Err(ErrKind::TelemetryTimestampRegression(prev, seq));
        }
        self.last_seq = Some(seq);
        let rep = budget.evaluate_callback(obs_ns);
        let rec = CallbackSampleRecord {
            cycle_seq: seq,
            observed_ns: obs_ns,
            utilization_permille: rep.utilization_permille,
            severity: rep.severity,
        };
        if self.samples.len() >= self.config.window_capacity {
            self.samples.pop_front();
        }
        self.samples.push_back(rec.clone());
        self.total_cycles = self.total_cycles.saturating_add(1);
        (self.c_xrun, self.c_soft, self.c_nom) = match rep.severity {
            HardXRun => (self.c_xrun + 1, self.c_soft + 1, 0),
            SoftBreach => (0, self.c_soft + 1, 0),
            Elevated => (0, 0, 0),
            Nominal => (0, 0, self.c_nom + 1),
        };
        self.ewma = if self.total_cycles == 1 {
            rep.utilization_permille
        } else {
            let a = u64::from(self.config.ewma_alpha_permille);
            let b = u64::from(PERMILLE - self.config.ewma_alpha_permille);
            let num = u64::from(rep.utilization_permille) * a + u64::from(self.ewma) * b;
            u32::try_from(num / u64::from(PERMILLE)).map_or(u32::MAX, |v| v)
        };
        Ok(rec)
    }

    pub fn snapshot_stats(&self) -> DeadlineViolationStats {
        let n = self.samples.len();
        if n == 0 {
            return DeadlineViolationStats {
                jitter_ratio_permille: PERMILLE,
                ..DeadlineViolationStats::default()
            };
        }
        let mut durs: Vec<u64> = self.samples.iter().map(|r| r.observed_ns).collect();
        durs.sort_unstable();
        let pct = |p: usize| durs.get(((n - 1) * p) / 100).copied().map_or(0, |v| v);
        let (p50, p95, p99) = (pct(50), pct(95), pct(99));
        let xrun = |r: &&CallbackSampleRecord| r.severity == DeadlineBreachSeverity::HardXRun;
        let hard = self.samples.iter().filter(xrun).count();
        let skip = n.saturating_sub(self.config.burst_window_cycles);
        let burst = self.samples.iter().skip(skip).filter(xrun).count();
        DeadlineViolationStats {
            total_cycles_observed: self.total_cycles,
            window_sample_count: n,
            hard_xrun_count: hard,
            consecutive_xruns: self.c_xrun,
            consecutive_soft_breaches: self.c_soft,
            consecutive_nominal_cycles: self.c_nom,
            recent_burst_xrun_count: burst,
            burst_overload_active: burst >= self.config.burst_xrun_threshold,
            ewma_utilization_permille: self.ewma,
            p50_observed_ns: p50,
            p95_observed_ns: p95,
            p99_observed_ns: p99,
            jitter_ratio_permille: if p50 > 0 {
                ratio_pm(p99, p50)
            } else {
                PERMILLE
            },
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SheddingLevel {
    #[default]
    Level0Nominal,
    Level1OversamplingStepDown,
    Level2NonEssentialPluginBypass,
    Level3AggressiveOversamplingAndAuxBypass,
    Level4EmergencySafeMode,
}

impl SheddingLevel {
    pub fn label_zh(self) -> &'static str {
        [
            "零级正常全功能运行",
            "一级非关键插件过采样降档",
            "二级非核心插件旁通降载",
            "三级全局一倍过采样与辅助总线旁通",
            "四级紧急保底安全模式",
        ][self as usize]
    }

    pub fn step_up(self) -> Self {
        [L1, L2, L3, L4, L4][self as usize]
    }

    pub fn step_down(self) -> Self {
        [L0, L0, L1, L2, L3][self as usize]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PluginCriticality {
    CosmeticOrMetering,
    AuxAmbience,
    MusicalCore,
    MasterBusEssential,
    LiveMonitoringCritical,
}

impl PluginCriticality {
    pub fn shed_priority_order(self) -> u8 {
        self as u8
    }

    pub fn protected_in_emergency(self) -> bool {
        matches!(
            self,
            Self::MasterBusEssential | Self::LiveMonitoringCritical
        )
    }
}

fn allows_bypass(lvl: SheddingLevel, crit: PluginCriticality) -> bool {
    use PluginCriticality::*;
    match lvl {
        L2 => crit == CosmeticOrMetering,
        L3 => matches!(crit, CosmeticOrMetering | AuxAmbience),
        L4 => !crit.protected_in_emergency(),
        _ => false,
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginShedProfile {
    pub plugin_id: String,
    pub track_name: String,
    pub criticality: PluginCriticality,
    pub base_cost_ns: u64,
    pub configured_oversampling: u8,
    pub active_oversampling: u8,
    pub min_oversampling: u8,
    pub bypassable: bool,
    pub currently_bypassed: bool,
}

impl PluginShedProfile {
    pub fn validate(&self) -> Res<()> {
        for f in [
            self.configured_oversampling,
            self.active_oversampling,
            self.min_oversampling,
        ] {
            if !matches!(f, 1 | 2 | 4 | 8) {
                return Err(ErrKind::InvalidOversamplingFactor(f));
            }
        }
        if self.min_oversampling > self.configured_oversampling
            || self.active_oversampling > self.configured_oversampling
        {
            return Err(ErrKind::InvalidThresholdOrder(format!(
                "插件 {} 过采样越界",
                self.plugin_id
            )));
        }
        Ok(())
    }

    pub fn current_effective_cost_ns(&self) -> u64 {
        if self.currently_bypassed {
            0
        } else {
            self.base_cost_ns
                .saturating_mul(u64::from(self.active_oversampling))
        }
    }

    pub fn next_lower_oversampling(&self) -> Option<u8> {
        if self.currently_bypassed || self.active_oversampling <= self.min_oversampling {
            return None;
        }
        let next = self.active_oversampling / 2;
        (next >= self.min_oversampling && matches!(next, 1 | 2 | 4 | 8)).then_some(next)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SheddingPolicyConfig {
    pub level1_ewma_permille: u32,
    pub level2_ewma_permille: u32,
    pub level3_ewma_permille: u32,
    pub level4_emergency_single_cycle_permille: u32,
    pub consecutive_soft_breach_escalate: u32,
    pub consecutive_xrun_escalate: u32,
    pub recovery_ceiling_permille: u32,
    pub min_nominal_cycles_for_recovery: u32,
    pub min_cooldown_cycles_between_changes: u64,
}

impl SheddingPolicyConfig {
    pub fn default_pro_audio() -> Self {
        Self {
            level1_ewma_permille: 760,
            level2_ewma_permille: 840,
            level3_ewma_permille: 910,
            level4_emergency_single_cycle_permille: 1350,
            consecutive_soft_breach_escalate: 4,
            consecutive_xrun_escalate: 2,
            recovery_ceiling_permille: 620,
            min_nominal_cycles_for_recovery: 24,
            min_cooldown_cycles_between_changes: 4,
        }
    }

    pub fn validate(&self) -> Res<()> {
        let ok = self.recovery_ceiling_permille < self.level1_ewma_permille
            && self.level1_ewma_permille < self.level2_ewma_permille
            && self.level2_ewma_permille < self.level3_ewma_permille
            && self.level3_ewma_permille < self.level4_emergency_single_cycle_permille
            && self.consecutive_soft_breach_escalate > 0
            && self.consecutive_xrun_escalate > 0
            && self.min_nominal_cycles_for_recovery > 0;
        if !ok {
            return Err(bad_order("多级降载策略阈值配置无效"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheddingAction {
    ReduceOversampling {
        plugin_id: String,
        from_factor: u8,
        to_factor: u8,
        estimated_savings_ns: u64,
    },
    BypassPlugin {
        plugin_id: String,
        criticality: PluginCriticality,
        estimated_savings_ns: u64,
    },
    RestoreOversampling {
        plugin_id: String,
        from_factor: u8,
        to_factor: u8,
    },
    RestorePlugin {
        plugin_id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheddingDecision {
    pub cycle_seq: u64,
    pub previous_level: SheddingLevel,
    pub next_level: SheddingLevel,
    pub transition_reason: String,
    pub actions: Vec<SheddingAction>,
    pub total_estimated_savings_ns: u64,
    pub protected_plugins_preserved: usize,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OverloadSheddingEngine {
    policy: SheddingPolicyConfig,
    level: SheddingLevel,
    last_change: Option<u64>,
    plugins: BTreeMap<String, PluginShedProfile>,
}

impl OverloadSheddingEngine {
    pub fn new(policy: SheddingPolicyConfig) -> Res<Self> {
        policy.validate()?;
        Ok(Self {
            policy,
            ..Self::default()
        })
    }

    pub fn register_plugin(&mut self, p: PluginShedProfile) -> Res<()> {
        p.validate()?;
        if self.plugins.contains_key(&p.plugin_id) {
            return Err(ErrKind::DuplicatePluginNode(p.plugin_id));
        }
        self.plugins.insert(p.plugin_id.clone(), p);
        Ok(())
    }

    pub fn plugin(&self, id: &str) -> Option<&PluginShedProfile> {
        self.plugins.get(id)
    }

    pub fn evaluate_and_apply(
        &mut self,
        sample: &Sample,
        stats: &Stats,
        budget: &Budget,
    ) -> SheddingDecision {
        let (prev, seq) = (self.level, sample.cycle_seq);
        let cd = self.policy.min_cooldown_cycles_between_changes;
        let ready = self.last_change.is_none_or(|t| seq.saturating_sub(t) >= cd);
        let (desired, reason) = self.decide_level(sample, stats, budget, ready);
        let (mut actions, mut saved) = (Vec::new(), 0u64);
        if desired != prev {
            if desired > prev {
                let def = sample
                    .observed_ns
                    .saturating_sub(budget.effective_dsp_graph_ns);
                (actions, saved) = self.apply_shedding(desired, def.max(budget.period_ns / 8));
            } else {
                actions = self.apply_recovery(desired);
            }
            self.level = desired;
            self.last_change = Some(seq);
        }
        let protected = self
            .plugins
            .values()
            .filter(|p| p.criticality.protected_in_emergency() && !p.currently_bypassed)
            .count();
        SheddingDecision {
            cycle_seq: seq,
            previous_level: prev,
            next_level: self.level,
            transition_reason: reason,
            actions,
            total_estimated_savings_ns: saved,
            protected_plugins_preserved: protected,
        }
    }

    fn decide_level(
        &self,
        s: &Sample,
        st: &Stats,
        b: &Budget,
        ready: bool,
    ) -> (SheddingLevel, String) {
        let pol = &self.policy;
        if s.utilization_permille >= pol.level4_emergency_single_cycle_permille {
            return (
                L4,
                format!("单周期负载 {}‰ 触发紧急降载", s.utilization_permille),
            );
        }
        if st.burst_overload_active || st.consecutive_xruns >= pol.consecutive_xrun_escalate {
            let up = self.level.step_up();
            return (up, format!("连续或突发欠载，升级至 {}", up.label_zh()));
        }
        let (shift, ewma) = (b.derating_permille / 4, st.ewma_utilization_permille);
        if ready {
            for (thr, lvl, tag) in [
                (pol.level3_ewma_permille, L3, "三级"),
                (pol.level2_ewma_permille, L2, "二级"),
            ] {
                if ewma >= thr.saturating_sub(shift) && self.level < lvl {
                    return (lvl, format!("平滑负载 {}‰ 升级至{}", ewma, tag));
                }
            }
            let l1 = ewma >= pol.level1_ewma_permille.saturating_sub(shift)
                || st.consecutive_soft_breaches >= pol.consecutive_soft_breach_escalate;
            if l1 && self.level < L1 {
                return (L1, format!("平滑负载 {}‰ 触发一级过采样降档", ewma));
            }
        }
        let p95 = ratio_pm(st.p95_observed_ns, b.period_ns);
        let rec = self.level > L0
            && ready
            && st.consecutive_nominal_cycles >= pol.min_nominal_cycles_for_recovery
            && p95 <= pol.recovery_ceiling_permille
            && ewma <= pol.recovery_ceiling_permille;
        if rec {
            let down = self.level.step_down();
            return (down, format!("负载持续回落，恢复至 {}", down.label_zh()));
        }
        (
            self.level,
            format!("维持当前等级：{}", self.level.label_zh()),
        )
    }

    fn apply_shedding(&mut self, target: SheddingLevel, deficit: u64) -> (Vec<Act>, u64) {
        let mut actions = Vec::new();
        let mut saved = 0u64;
        let mut ids: Vec<String> = self.plugins.keys().cloned().collect();
        ids.sort_by_key(|k| {
            let p = &self.plugins[k];
            (
                p.criticality.shed_priority_order(),
                u64::MAX - p.current_effective_cost_ns(),
            )
        });
        for id in ids {
            let Some(p) = self.plugins.get_mut(&id).filter(|p| !p.currently_bypassed) else {
                continue;
            };
            if p.bypassable && allows_bypass(target, p.criticality) {
                let s = p.current_effective_cost_ns();
                p.currently_bypassed = true;
                saved = saved.saturating_add(s);
                actions.push(Act::BypassPlugin {
                    plugin_id: id,
                    criticality: p.criticality,
                    estimated_savings_ns: s,
                });
            } else if let Some(to) = match target {
                L1 | L2 if !p.criticality.protected_in_emergency() => p.next_lower_oversampling(),
                L3 | L4 if p.active_oversampling > p.min_oversampling => Some(p.min_oversampling),
                _ => None,
            } {
                let from = p.active_oversampling;
                let s = p.base_cost_ns.saturating_mul(u64::from(from - to));
                p.active_oversampling = to;
                saved = saved.saturating_add(s);
                actions.push(Act::ReduceOversampling {
                    plugin_id: id,
                    from_factor: from,
                    to_factor: to,
                    estimated_savings_ns: s,
                });
            }
            if target < L4 && saved >= deficit {
                break;
            }
        }
        (actions, saved)
    }

    fn apply_recovery(&mut self, target: SheddingLevel) -> Vec<SheddingAction> {
        let mut actions = Vec::new();
        let mut ids: Vec<String> = self.plugins.keys().cloned().collect();
        ids.sort_by_key(|k| u8::MAX - self.plugins[k].criticality.shed_priority_order());
        for id in ids {
            let Some(p) = self.plugins.get_mut(&id) else {
                continue;
            };
            if p.currently_bypassed && !allows_bypass(target, p.criticality) {
                p.currently_bypassed = false;
                actions.push(Act::RestorePlugin {
                    plugin_id: id.clone(),
                });
            }
            if !p.currently_bypassed
                && target == L0
                && p.active_oversampling < p.configured_oversampling
            {
                let (from, to) = (p.active_oversampling, p.configured_oversampling);
                p.active_oversampling = to;
                actions.push(Act::RestoreOversampling {
                    plugin_id: id,
                    from_factor: from,
                    to_factor: to,
                });
            }
        }
        actions
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleEvaluationOutcome {
    pub sample: CallbackSampleRecord,
    pub stats: DeadlineViolationStats,
    pub shedding_decision: SheddingDecision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpecComplianceAudit {
    pub p_core_isolation_passed: bool,
    pub smt_avoidance_clean: bool,
    pub qos_hierarchy_monotonic: bool,
    pub deadline_budget_valid: bool,
    pub emergency_protection_intact: bool,
    pub overall_compliant: bool,
    pub findings_zh: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RealtimeAffinityQosSpecEngine {
    qos_catalog: QosPolicyCatalog,
    affinity_plan: AffinityAllocationPlan,
    budget: CallbackDeadlineBudget,
    telemetry: XRunTelemetryWindow,
    shedding_engine: OverloadSheddingEngine,
}

impl RealtimeAffinityQosSpecEngine {
    pub fn initialize(
        topo: CpuTopologySnapshot,
        platform: TargetOsPlatform,
        req: AffinityPlanRequest,
        budget_cfg: CallbackBudgetConfig,
        tel_cfg: XRunTelemetryConfig,
        shed_pol: SheddingPolicyConfig,
    ) -> Res<Self> {
        let base = CallbackDeadlineBudget::compute(&budget_cfg, 0)?;
        let qos_catalog =
            QosPolicyCatalog::build_for_platform(platform, base.period_ns, base.dsp_graph_ns)?;
        let affinity_plan = AffinityAllocationPlan::build(&topo, &req, &qos_catalog)?;
        let budget = CallbackDeadlineBudget::compute(
            &budget_cfg,
            affinity_plan.effective_headroom_derating_permille,
        )?;
        Ok(Self {
            qos_catalog,
            affinity_plan,
            budget,
            telemetry: XRunTelemetryWindow::new(tel_cfg)?,
            shedding_engine: OverloadSheddingEngine::new(shed_pol)?,
        })
    }

    pub fn shedding_level(&self) -> SheddingLevel {
        self.shedding_engine.level
    }

    pub fn register_plugin(&mut self, profile: PluginShedProfile) -> Res<()> {
        self.shedding_engine.register_plugin(profile)
    }

    pub fn plugin(&self, id: &str) -> Option<&PluginShedProfile> {
        self.shedding_engine.plugin(id)
    }

    pub fn ingest_callback_telemetry(&mut self, seq: u64, obs_ns: u64) -> Res<Out> {
        let sample = self.telemetry.record_sample(seq, obs_ns, &self.budget)?;
        let stats = self.telemetry.snapshot_stats();
        let shedding_decision =
            self.shedding_engine
                .evaluate_and_apply(&sample, &stats, &self.budget);
        Ok(CycleEvaluationOutcome {
            sample,
            stats,
            shedding_decision,
        })
    }

    pub fn audit_spec_compliance(&self) -> SpecComplianceAudit {
        let p_ok = self.affinity_plan.p_core_isolation_verified;
        let smt_ok = self.affinity_plan.smt_contention_count == 0;
        let qos_ok = self.qos_catalog.verify_monotonic_hierarchy();
        let b = &self.budget;
        let dl_ok = b.period_ns > 0
            && b.effective_dsp_graph_ns <= b.period_ns
            && b.soft_warning_ns < b.overload_trigger_ns
            && b.overload_trigger_ns < b.hard_deadline_ns;
        let emg_ok = self
            .shedding_engine
            .plugins
            .values()
            .all(|p| !p.criticality.protected_in_emergency() || !p.currently_bypassed);
        let mut findings_zh = Vec::new();
        for (ok, msg) in [
            (p_ok, "存在实时音频线程与非性能核心或后台线程共享物理核"),
            (smt_ok, "存在实时线程超线程物理核争用"),
            (qos_ok, "实时服务质量优先级层级未单调递减"),
            (dl_ok, "音频回调截止时间预算分层校验未通过"),
            (emg_ok, "实时监听或母线保护关键插件被错误旁通"),
        ] {
            if !ok {
                findings_zh.push(String::from(msg));
            }
        }
        let overall = findings_zh.is_empty();
        if overall {
            findings_zh.push(String::from(
                "实时音频线程亲和性、大小核隔离、优先级与过载降级规范全部合规",
            ));
        }
        SpecComplianceAudit {
            p_core_isolation_passed: p_ok,
            smt_avoidance_clean: smt_ok,
            qos_hierarchy_monotonic: qos_ok,
            deadline_budget_valid: dl_ok,
            emergency_protection_intact: emg_ok,
            overall_compliant: overall,
            findings_zh,
        }
    }
}

#[cfg(test)]
mod tests;
