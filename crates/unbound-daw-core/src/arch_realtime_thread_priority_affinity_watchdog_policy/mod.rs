use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PolicyError {
    EmptyTopology,
    DuplicateLogicalProcessor(u16),
    InvalidCoreFrequency {
        id: u16,
        base_mhz: u32,
        turbo_mhz: u32,
    },
    LogicalProcessorOutOfRange {
        id: u16,
        max: u16,
    },
    NoAvailableCores(ThreadRole),
    InvalidSampleRate(u32),
    InvalidBufferFrames(u32),
    InvalidWorkerCount(usize),
    InvalidRatioBps {
        field: &'static str,
        value: u32,
    },
    InvalidTimeConstraint {
        period: u64,
        comp: u64,
        limit: u64,
    },
    InvalidLinuxPriority {
        priority: i32,
        class: LinuxScheduleClass,
    },
    InvalidRtKitTimeout(u64),
    InvalidThreshold(&'static str),
    ThreadAlreadyRegistered(u64),
    ThreadNotRegistered(u64),
    NonMonotonicTimestamp {
        tid: u64,
        prev: u64,
        now: u64,
    },
    InvalidRolePriorityOrder {
        higher: ThreadRole,
        lower: ThreadRole,
    },
    EmptyRoleSet,
    InvalidStackSize(usize),
}

impl fmt::Display for PolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => f.write_str("处理器拓扑不能为空"),
            Self::DuplicateLogicalProcessor(id) => write!(f, "逻辑处理器重复：{id}"),
            Self::InvalidCoreFrequency {
                id,
                base_mhz,
                turbo_mhz,
            } => write!(f, "核心 {id} 频率非法：{base_mhz}/{turbo_mhz}"),
            Self::LogicalProcessorOutOfRange { id, max } => write!(f, "处理器 {id} 越界上限 {max}"),
            Self::NoAvailableCores(role) => write!(f, "角色 {} 无可用核心", role.name()),
            Self::InvalidSampleRate(sr) => write!(f, "采样率 {sr} 非法"),
            Self::InvalidBufferFrames(n) => write!(f, "缓冲帧数 {n} 非法"),
            Self::InvalidWorkerCount(n) => write!(f, "工作线程数 {n} 非法"),
            Self::InvalidRatioBps { field, value } => write!(f, "比例 {field}={value} 越界"),
            Self::InvalidTimeConstraint {
                period,
                comp,
                limit,
            } => write!(f, "时间约束非法：{period}/{comp}/{limit}"),
            Self::InvalidLinuxPriority { priority, class } => {
                write!(f, "{} 优先级 {priority} 非法", class.name())
            }
            Self::InvalidRtKitTimeout(us) => write!(f, "RTKit 超时 {us} us 非法"),
            Self::InvalidThreshold(msg) => write!(f, "阈值非法：{msg}"),
            Self::ThreadAlreadyRegistered(tid) => write!(f, "线程 {tid} 已注册"),
            Self::ThreadNotRegistered(tid) => write!(f, "未找到线程 {tid}"),
            Self::NonMonotonicTimestamp { tid, prev, now } => {
                write!(f, "线程 {tid} 时间戳倒退：{prev}->{now}")
            }
            Self::InvalidRolePriorityOrder { higher, lower } => {
                write!(f, "{} 低于 {}", higher.name(), lower.name())
            }
            Self::EmptyRoleSet => f.write_str("启用角色集合为空"),
            Self::InvalidStackSize(kb) => write!(f, "栈大小 {kb} KB 非法"),
        }
    }
}

impl std::error::Error for PolicyError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlatformKind {
    Windows,
    MacOs,
    Linux,
}

impl PlatformKind {
    pub fn name(self) -> &'static str {
        match self {
            Self::Windows => "Windows",
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
        }
    }

    pub fn supports_hard_affinity(self) -> bool {
        matches!(self, Self::Windows | Self::Linux)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ThreadRole {
    AudioCallback,
    GraphScheduler,
    DspWorker,
    MidiRouter,
    DiskStreaming,
    MeteringBridge,
    WatchdogMonitor,
}

impl ThreadRole {
    pub fn name(self) -> &'static str {
        match self {
            Self::AudioCallback => "音频回调主线程",
            Self::GraphScheduler => "信号图调度线程",
            Self::DspWorker => "DSP 并行工作线程",
            Self::MidiRouter => "MIDI 路由线程",
            Self::DiskStreaming => "磁盘流式预读线程",
            Self::MeteringBridge => "电平表桥接线程",
            Self::WatchdogMonitor => "优先级看门狗线程",
        }
    }

    pub fn is_rt_critical(self) -> bool {
        matches!(
            self,
            Self::AudioCallback | Self::GraphScheduler | Self::DspWorker | Self::MidiRouter
        )
    }

    fn spec(self) -> (u8, usize, u32, u8) {
        match self {
            Self::AudioCallback => (96, 2048, 1800, 0),
            Self::GraphScheduler => (88, 1024, 900, 1),
            Self::DspWorker => (82, 1024, 1100, 2),
            Self::MidiRouter => (76, 512, 400, 3),
            Self::WatchdogMonitor => (92, 512, 150, 4),
            Self::DiskStreaming => (48, 512, 300, 5),
            Self::MeteringBridge => (36, 256, 200, 6),
        }
    }
    pub fn default_rank(self) -> u8 {
        self.spec().0
    }
    pub fn default_stack_kb(self) -> usize {
        self.spec().1
    }
    pub fn default_cpu_budget_bps(self) -> u32 {
        self.spec().2
    }
    pub fn alloc_order(self) -> u8 {
        self.spec().3
    }
    pub fn default_affinity_pref(self) -> AffinityPreference {
        match self {
            Self::AudioCallback | Self::GraphScheduler | Self::DspWorker => {
                AffinityPreference::StrictPerformance
            }
            Self::MidiRouter => AffinityPreference::PreferPerformanceAllowEfficiency,
            _ => AffinityPreference::StrictEfficiency,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsMmcssTask {
    ProAudio,
    Audio,
    Playback,
    Distribution,
}

impl WindowsMmcssTask {
    pub fn task_name(self) -> &'static str {
        match self {
            Self::ProAudio => "Pro Audio",
            Self::Audio => "Audio",
            Self::Playback => "Playback",
            Self::Distribution => "Distribution",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowsMmcssPriority {
    Low,
    Normal,
    High,
    Critical,
}

impl WindowsMmcssPriority {
    pub fn numeric(self) -> i32 {
        match self {
            Self::Low => -1,
            Self::Normal => 0,
            Self::High => 1,
            Self::Critical => 2,
        }
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Low => 45,
            Self::Normal => 65,
            Self::High => 85,
            Self::Critical => 96,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsSchedulePolicy {
    pub task: WindowsMmcssTask,
    pub priority: WindowsMmcssPriority,
    pub boost_enabled: bool,
    pub throttle_exempt: bool,
    pub timer_resolution_us: u32,
}

impl WindowsSchedulePolicy {
    pub fn for_role(role: ThreadRole) -> Self {
        use WindowsMmcssPriority as P;
        use WindowsMmcssTask as T;
        let (task, priority, boost_enabled, throttle_exempt, timer_resolution_us) = match role {
            ThreadRole::AudioCallback => (T::ProAudio, P::Critical, true, true, 500),
            ThreadRole::GraphScheduler => (T::ProAudio, P::High, true, true, 500),
            ThreadRole::DspWorker => (T::ProAudio, P::High, true, true, 1000),
            ThreadRole::MidiRouter => (T::Audio, P::Normal, true, true, 1000),
            ThreadRole::WatchdogMonitor => (T::Audio, P::Critical, false, true, 1000),
            ThreadRole::DiskStreaming => (T::Playback, P::Low, false, false, 2000),
            ThreadRole::MeteringBridge => (T::Distribution, P::Low, false, false, 4000),
        };
        Self {
            task,
            priority,
            boost_enabled,
            throttle_exempt,
            timer_resolution_us,
        }
    }

    pub fn validate(&self) -> Result<(), PolicyError> {
        if self.timer_resolution_us == 0 || self.timer_resolution_us > 15_625 {
            return Err(PolicyError::InvalidThreshold(
                "Windows 定时器精度需在 1..=15625 us",
            ));
        }
        Ok(())
    }

    pub fn rank(&self) -> u8 {
        let base = self.priority.rank();
        match self.task {
            WindowsMmcssTask::ProAudio => base,
            WindowsMmcssTask::Audio => base.saturating_sub(4),
            WindowsMmcssTask::Playback => base.saturating_sub(10),
            WindowsMmcssTask::Distribution => base.saturating_sub(14),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MacOsWorkgroupKind {
    RealTimeAudio,
    ParallelDsp,
    CustomInterval,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MacOsTimeConstraintPolicy {
    pub workgroup: MacOsWorkgroupKind,
    pub period_ns: u64,
    pub computation_ns: u64,
    pub constraint_ns: u64,
    pub preemptible: bool,
    pub join_audio_workgroup: bool,
    pub qos_user_interactive: bool,
}

impl MacOsTimeConstraintPolicy {
    pub fn for_role(role: ThreadRole, period_ns: u64) -> Self {
        use MacOsWorkgroupKind as W;
        let p = period_ns.max(100_000);
        let (workgroup, mult, comp, limit, preemptible, join, qos) = match role {
            ThreadRole::AudioCallback => (W::RealTimeAudio, 1, 60, 85, false, true, true),
            ThreadRole::GraphScheduler => (W::ParallelDsp, 1, 45, 75, true, true, true),
            ThreadRole::DspWorker => (W::ParallelDsp, 1, 55, 80, true, true, true),
            ThreadRole::MidiRouter => (W::CustomInterval, 1, 20, 50, true, false, true),
            ThreadRole::WatchdogMonitor => (W::CustomInterval, 2, 10, 40, true, false, true),
            ThreadRole::DiskStreaming => (W::CustomInterval, 8, 10, 50, true, false, false),
            ThreadRole::MeteringBridge => (W::CustomInterval, 16, 8, 50, true, false, false),
        };
        let period = p.saturating_mul(mult);
        Self {
            workgroup,
            period_ns: period,
            computation_ns: period.saturating_mul(comp) / 100,
            constraint_ns: period.saturating_mul(limit) / 100,
            preemptible,
            join_audio_workgroup: join,
            qos_user_interactive: qos,
        }
    }

    pub fn validate(&self) -> Result<(), PolicyError> {
        let valid = self.period_ns > 0
            && self.computation_ns > 0
            && self.computation_ns <= self.constraint_ns
            && self.constraint_ns <= self.period_ns;
        if !valid {
            return Err(PolicyError::InvalidTimeConstraint {
                period: self.period_ns,
                comp: self.computation_ns,
                limit: self.constraint_ns,
            });
        }
        Ok(())
    }

    pub fn rank(&self) -> u8 {
        if self.join_audio_workgroup && !self.preemptible {
            96
        } else if self.join_audio_workgroup {
            86
        } else if self.qos_user_interactive {
            72
        } else {
            42
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinuxScheduleClass {
    SchedFifo,
    SchedRr,
    SchedDeadline,
    SchedOther,
    RtKitFifo,
}

impl LinuxScheduleClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::SchedFifo => "SCHED_FIFO",
            Self::SchedRr => "SCHED_RR",
            Self::SchedDeadline => "SCHED_DEADLINE",
            Self::SchedOther => "SCHED_OTHER",
            Self::RtKitFifo => "RTKit-FIFO",
        }
    }

    pub fn is_realtime(self) -> bool {
        !matches!(self, Self::SchedOther)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinuxSchedulePolicy {
    pub class: LinuxScheduleClass,
    pub priority: i32,
    pub rtkit_max_rttime_us: u64,
    pub mlockall_future: bool,
    pub nice_on_demotion: i8,
}

impl LinuxSchedulePolicy {
    pub fn for_role(role: ThreadRole) -> Self {
        use LinuxScheduleClass as C;
        let (class, priority, rtkit_max_rttime_us, mlockall_future, nice_on_demotion) = match role {
            ThreadRole::AudioCallback => (C::SchedFifo, 85, 200_000, true, 0),
            ThreadRole::WatchdogMonitor => (C::SchedFifo, 90, 100_000, true, -5),
            ThreadRole::GraphScheduler => (C::SchedFifo, 78, 200_000, true, 0),
            ThreadRole::DspWorker => (C::RtKitFifo, 72, 200_000, true, 5),
            ThreadRole::MidiRouter => (C::SchedRr, 65, 150_000, true, 5),
            ThreadRole::DiskStreaming => (C::SchedOther, 0, 0, false, 10),
            ThreadRole::MeteringBridge => (C::SchedOther, 0, 0, false, 15),
        };
        Self {
            class,
            priority,
            rtkit_max_rttime_us,
            mlockall_future,
            nice_on_demotion,
        }
    }

    pub fn validate(&self) -> Result<(), PolicyError> {
        match self.class {
            LinuxScheduleClass::SchedFifo | LinuxScheduleClass::SchedRr
                if !(1..=99).contains(&self.priority) =>
            {
                Err(PolicyError::InvalidLinuxPriority {
                    priority: self.priority,
                    class: self.class,
                })
            }
            LinuxScheduleClass::RtKitFifo if !(1..=88).contains(&self.priority) => {
                Err(PolicyError::InvalidLinuxPriority {
                    priority: self.priority,
                    class: self.class,
                })
            }
            LinuxScheduleClass::RtKitFifo
                if self.rtkit_max_rttime_us == 0 || self.rtkit_max_rttime_us > 2_000_000 =>
            {
                Err(PolicyError::InvalidRtKitTimeout(self.rtkit_max_rttime_us))
            }
            LinuxScheduleClass::SchedDeadline if self.rtkit_max_rttime_us == 0 => {
                Err(PolicyError::InvalidRtKitTimeout(0))
            }
            LinuxScheduleClass::SchedOther if self.priority != 0 => {
                Err(PolicyError::InvalidLinuxPriority {
                    priority: self.priority,
                    class: self.class,
                })
            }
            _ => Ok(()),
        }
    }

    pub fn rank(&self) -> u8 {
        match self.class {
            LinuxScheduleClass::SchedDeadline => 94,
            LinuxScheduleClass::SchedOther => 40,
            _ => self.priority.clamp(1, 99) as u8,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformScheduleProfile {
    Windows(WindowsSchedulePolicy),
    MacOs(MacOsTimeConstraintPolicy),
    Linux(LinuxSchedulePolicy),
}

impl PlatformScheduleProfile {
    pub fn for_role(platform: PlatformKind, role: ThreadRole, period_ns: u64) -> Self {
        match platform {
            PlatformKind::Windows => Self::Windows(WindowsSchedulePolicy::for_role(role)),
            PlatformKind::MacOs => {
                Self::MacOs(MacOsTimeConstraintPolicy::for_role(role, period_ns))
            }
            PlatformKind::Linux => Self::Linux(LinuxSchedulePolicy::for_role(role)),
        }
    }

    pub fn platform(&self) -> PlatformKind {
        match self {
            Self::Windows(_) => PlatformKind::Windows,
            Self::MacOs(_) => PlatformKind::MacOs,
            Self::Linux(_) => PlatformKind::Linux,
        }
    }

    pub fn validate(&self) -> Result<(), PolicyError> {
        match self {
            Self::Windows(p) => p.validate(),
            Self::MacOs(p) => p.validate(),
            Self::Linux(p) => p.validate(),
        }
    }

    pub fn rank(&self) -> u8 {
        match self {
            Self::Windows(p) => p.rank(),
            Self::MacOs(p) => p.rank(),
            Self::Linux(p) => p.rank(),
        }
    }

    pub fn is_rt_eligible(&self) -> bool {
        match self {
            Self::Windows(p) => {
                matches!(p.task, WindowsMmcssTask::ProAudio | WindowsMmcssTask::Audio)
            }
            Self::MacOs(p) => p.join_audio_workgroup || p.qos_user_interactive,
            Self::Linux(p) => p.class.is_realtime(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CoreClass {
    Performance,
    Efficiency,
    LowPowerEfficiency,
    Unknown,
}

impl CoreClass {
    pub fn is_performance(self) -> bool {
        matches!(self, Self::Performance)
    }

    pub fn is_efficiency(self) -> bool {
        matches!(self, Self::Efficiency | Self::LowPowerEfficiency)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoreId(pub u16);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LogicalProcessorId(pub u16);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogicalProcessorSpec {
    pub logical_id: LogicalProcessorId,
    pub physical_core_id: CoreId,
    pub cluster_id: u16,
    pub numa_node: u16,
    pub core_class: CoreClass,
    pub base_mhz: u32,
    pub turbo_mhz: u32,
    pub smt_index: u8,
}

impl LogicalProcessorSpec {
    pub fn new(
        logical_id: u16,
        physical_core_id: u16,
        cluster_id: u16,
        numa_node: u16,
        core_class: CoreClass,
        base_mhz: u32,
        turbo_mhz: u32,
        smt_index: u8,
    ) -> Self {
        Self {
            logical_id: LogicalProcessorId(logical_id),
            physical_core_id: CoreId(physical_core_id),
            cluster_id,
            numa_node,
            core_class,
            base_mhz,
            turbo_mhz,
            smt_index,
        }
    }

    pub fn is_primary_smt(&self) -> bool {
        self.smt_index == 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AffinityMask {
    words: [u64; 4],
}

impl AffinityMask {
    pub fn empty() -> Self {
        Self { words: [0; 4] }
    }

    pub fn max_cpus() -> u16 {
        256
    }

    pub fn from_single(id: u16) -> Result<Self, PolicyError> {
        let mut m = Self::empty();
        m.set(id)?;
        Ok(m)
    }

    pub fn from_ids(ids: &[u16]) -> Result<Self, PolicyError> {
        let mut m = Self::empty();
        for &id in ids {
            m.set(id)?;
        }
        Ok(m)
    }

    fn update_bit(&mut self, id: u16, set_bit: bool) -> Result<(), PolicyError> {
        if id >= Self::max_cpus() {
            return Err(PolicyError::LogicalProcessorOutOfRange {
                id,
                max: Self::max_cpus(),
            });
        }
        if let Some(w) = self.words.get_mut((id / 64) as usize) {
            let bit = 1_u64 << ((id % 64) as u32);
            *w = if set_bit { *w | bit } else { *w & !bit };
        }
        Ok(())
    }

    pub fn set(&mut self, id: u16) -> Result<(), PolicyError> {
        self.update_bit(id, true)
    }
    pub fn clear(&mut self, id: u16) -> Result<(), PolicyError> {
        self.update_bit(id, false)
    }

    pub fn contains(&self, id: u16) -> bool {
        id < Self::max_cpus()
            && self
                .words
                .get((id / 64) as usize)
                .is_some_and(|&w| (w & (1_u64 << ((id % 64) as u32))) != 0)
    }

    fn zip_with(&self, other: &Self, f: fn(u64, u64) -> u64) -> Self {
        Self {
            words: core::array::from_fn(|i| f(self.words[i], other.words[i])),
        }
    }

    pub fn union(&self, other: &Self) -> Self {
        self.zip_with(other, |a, b| a | b)
    }
    pub fn intersect(&self, other: &Self) -> Self {
        self.zip_with(other, |a, b| a & b)
    }
    pub fn subtract(&self, other: &Self) -> Self {
        self.zip_with(other, |a, b| a & !b)
    }

    pub fn count_ones(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|&w| w == 0)
    }

    pub fn is_subset_of(&self, other: &Self) -> bool {
        self.intersect(other) == *self
    }

    pub fn to_ids(&self) -> Vec<u16> {
        (0..Self::max_cpus())
            .filter(|&id| self.contains(id))
            .collect()
    }

    pub fn format_hex(&self) -> String {
        let mut out = String::from("0x");
        for &w in self.words.iter().rev() {
            if w != 0 || out.len() > 2 {
                out.push_str(&if out.len() > 2 {
                    format!("{w:016x}")
                } else {
                    format!("{w:x}")
                });
            }
        }
        if out.len() == 2 {
            out.push('0');
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CpuTopology {
    processors: BTreeMap<LogicalProcessorId, LogicalProcessorSpec>,
}

impl CpuTopology {
    pub fn from_specs(specs: Vec<LogicalProcessorSpec>) -> Result<Self, PolicyError> {
        if specs.is_empty() {
            return Err(PolicyError::EmptyTopology);
        }
        let mut processors = BTreeMap::new();
        for spec in specs {
            let id = spec.logical_id.0;
            if id >= AffinityMask::max_cpus() {
                return Err(PolicyError::LogicalProcessorOutOfRange {
                    id,
                    max: AffinityMask::max_cpus(),
                });
            }
            if spec.base_mhz == 0 || spec.turbo_mhz < spec.base_mhz {
                return Err(PolicyError::InvalidCoreFrequency {
                    id,
                    base_mhz: spec.base_mhz,
                    turbo_mhz: spec.turbo_mhz,
                });
            }
            if processors.contains_key(&spec.logical_id) {
                return Err(PolicyError::DuplicateLogicalProcessor(id));
            }
            processors.insert(spec.logical_id, spec);
        }
        Ok(Self { processors })
    }

    pub fn hybrid_desktop(p_cores: u16, e_cores: u16, smt_on_p: bool) -> Result<Self, PolicyError> {
        let (mut specs, mut lid, mut pid) = (Vec::new(), 0_u16, 0_u16);
        for _ in 0..p_cores {
            for smt in 0..=u8::from(smt_on_p) {
                specs.push(LogicalProcessorSpec::new(
                    lid,
                    pid,
                    0,
                    0,
                    CoreClass::Performance,
                    3200,
                    5400,
                    smt,
                ));
                lid += 1;
            }
            pid += 1;
        }
        for i in 0..e_cores {
            specs.push(LogicalProcessorSpec::new(
                lid,
                pid,
                1 + i / 4,
                0,
                CoreClass::Efficiency,
                2400,
                4000,
                0,
            ));
            lid += 1;
            pid += 1;
        }
        Self::from_specs(specs)
    }

    pub fn len(&self) -> usize {
        self.processors.len()
    }

    pub fn is_empty(&self) -> bool {
        self.processors.is_empty()
    }

    pub fn get(&self, id: LogicalProcessorId) -> Option<&LogicalProcessorSpec> {
        self.processors.get(&id)
    }

    pub fn iter(&self) -> impl Iterator<Item = &LogicalProcessorSpec> {
        self.processors.values()
    }

    fn core_count(&self, perf: bool) -> usize {
        let f = if perf {
            CoreClass::is_performance
        } else {
            CoreClass::is_efficiency
        };
        self.processors
            .values()
            .filter(|s| f(s.core_class))
            .map(|s| s.physical_core_id)
            .collect::<BTreeSet<_>>()
            .len()
    }
    pub fn p_core_count(&self) -> usize {
        self.core_count(true)
    }
    pub fn e_core_count(&self) -> usize {
        self.core_count(false)
    }

    pub fn smt_siblings(&self, core_id: CoreId) -> Vec<LogicalProcessorId> {
        self.processors
            .values()
            .filter(|s| s.physical_core_id == core_id)
            .map(|s| s.logical_id)
            .collect()
    }

    pub fn smt_collisions(&self, mask: &AffinityMask) -> usize {
        let mut seen: BTreeMap<CoreId, usize> = BTreeMap::new();
        for id in mask.to_ids() {
            if let Some(spec) = self.processors.get(&LogicalProcessorId(id)) {
                *seen.entry(spec.physical_core_id).or_insert(0) += 1;
            }
        }
        seen.values().filter(|&&c| c > 1).map(|&c| c - 1).sum()
    }

    pub fn performance_mask(&self, primary_only: bool) -> AffinityMask {
        let mut mask = AffinityMask::empty();
        for s in self.processors.values() {
            if s.core_class.is_performance() && (!primary_only || s.is_primary_smt()) {
                let _ = mask.set(s.logical_id.0);
            }
        }
        mask
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtAvoidanceMode {
    StrictPrimaryOnly,
    PreferPrimaryAllowFallback,
    Disabled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AffinityPreference {
    StrictPerformance,
    PreferPerformanceAllowEfficiency,
    StrictEfficiency,
    SharedAllCores,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllocationRationale {
    IdealPerformancePrimary,
    PerformanceWithSmtFallback,
    EfficiencyFallback,
    EfficiencyDedicated,
    SharedFallback,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityRequest {
    pub role: ThreadRole,
    pub preference: AffinityPreference,
    pub smt_mode: SmtAvoidanceMode,
    pub numa_hint: Option<u16>,
    pub reserved_mask: AffinityMask,
    pub exclusive_cores: bool,
    pub max_threads: usize,
}

impl AffinityRequest {
    pub fn for_role(role: ThreadRole, smt_mode: SmtAvoidanceMode, max_threads: usize) -> Self {
        Self {
            role,
            preference: role.default_affinity_pref(),
            smt_mode,
            numa_hint: None,
            reserved_mask: AffinityMask::empty(),
            exclusive_cores: role.is_rt_critical(),
            max_threads,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityAssignmentPlan {
    pub role: ThreadRole,
    pub mask: AffinityMask,
    pub logical_ids: Vec<LogicalProcessorId>,
    pub physical_cores: Vec<CoreId>,
    pub used_fallback_efficiency: bool,
    pub used_fallback_smt: bool,
    pub rationale: AllocationRationale,
}

#[derive(Debug, Clone)]
pub struct AffinityAllocator {
    topology: CpuTopology,
    reserved_os_mask: AffinityMask,
    claimed_cores: BTreeSet<CoreId>,
    assignments: BTreeMap<ThreadRole, AffinityMask>,
}

impl AffinityAllocator {
    pub fn new(topology: CpuTopology, reserve_core_zero: bool) -> Self {
        let mut reserved_os_mask = AffinityMask::empty();
        if reserve_core_zero {
            if let Some(first) = topology.iter().next() {
                for sib in topology.smt_siblings(first.physical_core_id) {
                    let _ = reserved_os_mask.set(sib.0);
                }
            }
        }
        Self {
            topology,
            reserved_os_mask,
            claimed_cores: BTreeSet::new(),
            assignments: BTreeMap::new(),
        }
    }

    pub fn reserved_os_mask(&self) -> AffinityMask {
        self.reserved_os_mask
    }

    pub fn assignments(&self) -> &BTreeMap<ThreadRole, AffinityMask> {
        &self.assignments
    }

    fn take_from(
        dst: &mut Vec<LogicalProcessorSpec>,
        src: &[LogicalProcessorSpec],
        limit: usize,
    ) -> bool {
        if dst.len() >= limit {
            return false;
        }
        let n = dst.len();
        dst.extend(src.iter().take(limit - n).cloned());
        dst.len() > n
    }

    pub fn allocate(
        &mut self,
        req: &AffinityRequest,
    ) -> Result<AffinityAssignmentPlan, PolicyError> {
        if req.max_threads == 0 {
            return Err(PolicyError::InvalidWorkerCount(0));
        }
        let blocked = self.reserved_os_mask.union(&req.reserved_mask);
        let (mut pri_p, mut sec_p, mut e_cores, mut other) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for spec in self.topology.iter() {
            if blocked.contains(spec.logical_id.0)
                || req.numa_hint.is_some_and(|n| spec.numa_node != n)
                || (req.exclusive_cores && self.claimed_cores.contains(&spec.physical_core_id))
            {
                continue;
            }
            if spec.core_class.is_performance() {
                if spec.is_primary_smt() {
                    pri_p.push(spec.clone());
                } else {
                    sec_p.push(spec.clone());
                }
            } else if spec.core_class.is_efficiency() {
                e_cores.push(spec.clone());
            } else {
                other.push(spec.clone());
            }
        }
        for v in [&mut pri_p, &mut sec_p, &mut e_cores] {
            v.sort_by(|a, b| {
                b.turbo_mhz
                    .cmp(&a.turbo_mhz)
                    .then_with(|| a.logical_id.cmp(&b.logical_id))
            });
        }
        let (mut chosen, mut fb_smt, mut fb_eff) = (Vec::new(), false, false);
        let mut rationale = AllocationRationale::IdealPerformancePrimary;
        match req.preference {
            AffinityPreference::StrictPerformance => {
                Self::take_from(&mut chosen, &pri_p, req.max_threads);
                if req.smt_mode != SmtAvoidanceMode::StrictPrimaryOnly
                    && Self::take_from(&mut chosen, &sec_p, req.max_threads)
                    && req.smt_mode == SmtAvoidanceMode::PreferPrimaryAllowFallback
                {
                    fb_smt = true;
                    rationale = AllocationRationale::PerformanceWithSmtFallback;
                }
            }
            AffinityPreference::PreferPerformanceAllowEfficiency => {
                Self::take_from(&mut chosen, &pri_p, req.max_threads);
                if req.smt_mode == SmtAvoidanceMode::PreferPrimaryAllowFallback
                    && Self::take_from(&mut chosen, &sec_p, req.max_threads)
                {
                    fb_smt = true;
                    rationale = AllocationRationale::PerformanceWithSmtFallback;
                }
                if Self::take_from(&mut chosen, &e_cores, req.max_threads) {
                    fb_eff = true;
                    rationale = AllocationRationale::EfficiencyFallback;
                }
            }
            AffinityPreference::StrictEfficiency => {
                rationale = AllocationRationale::EfficiencyDedicated;
                if !Self::take_from(&mut chosen, &e_cores, req.max_threads) {
                    let rev_p: Vec<_> = pri_p.into_iter().rev().collect();
                    if Self::take_from(&mut chosen, &rev_p, req.max_threads) {
                        rationale = AllocationRationale::SharedFallback;
                    }
                }
            }
            AffinityPreference::SharedAllCores => {
                rationale = AllocationRationale::SharedFallback;
                for pool in [&pri_p, &e_cores, &other] {
                    Self::take_from(&mut chosen, pool, req.max_threads);
                }
            }
        }
        if chosen.is_empty() {
            return Err(PolicyError::NoAvailableCores(req.role));
        }
        let (mut mask, mut logical_ids, mut physical_cores, mut seen) = (
            AffinityMask::empty(),
            Vec::new(),
            Vec::new(),
            BTreeSet::new(),
        );
        for spec in chosen {
            mask.set(spec.logical_id.0)?;
            logical_ids.push(spec.logical_id);
            if seen.insert(spec.physical_core_id) {
                physical_cores.push(spec.physical_core_id);
            }
            if req.exclusive_cores {
                self.claimed_cores.insert(spec.physical_core_id);
            }
        }
        self.assignments.insert(req.role, mask);
        Ok(AffinityAssignmentPlan {
            role: req.role,
            mask,
            logical_ids,
            physical_cores,
            used_fallback_efficiency: fb_eff,
            used_fallback_smt: fb_smt,
            rationale,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioBufferConfig {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub safety_margin_bps: u32,
    pub worker_count: usize,
}

impl AudioBufferConfig {
    pub fn new(
        sample_rate_hz: u32,
        buffer_frames: u32,
        safety_margin_bps: u32,
        worker_count: usize,
    ) -> Result<Self, PolicyError> {
        if !(8_000..=768_000).contains(&sample_rate_hz) {
            return Err(PolicyError::InvalidSampleRate(sample_rate_hz));
        }
        if !(16..=8192).contains(&buffer_frames) || !buffer_frames.is_power_of_two() {
            return Err(PolicyError::InvalidBufferFrames(buffer_frames));
        }
        if safety_margin_bps > 5000 {
            return Err(PolicyError::InvalidRatioBps {
                field: "safety_margin_bps",
                value: safety_margin_bps,
            });
        }
        if worker_count == 0 || worker_count > 64 {
            return Err(PolicyError::InvalidWorkerCount(worker_count));
        }
        Ok(Self {
            sample_rate_hz,
            buffer_frames,
            safety_margin_bps,
            worker_count,
        })
    }

    pub fn period_ns(&self) -> u64 {
        (self.buffer_frames as u64).saturating_mul(1_000_000_000) / (self.sample_rate_hz as u64)
    }

    pub fn safe_deadline_ns(&self) -> u64 {
        self.period_ns()
            .saturating_mul(10_000_u64.saturating_sub(self.safety_margin_bps as u64))
            / 10_000
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoolSlotSpec {
    pub slot_index: usize,
    pub role: ThreadRole,
    pub logical_id: LogicalProcessorId,
    pub physical_core_id: CoreId,
    pub core_class: CoreClass,
    pub profile: PlatformScheduleProfile,
    pub cpu_budget_bps: u32,
    pub stack_kb: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPoolPolicy {
    pub platform: PlatformKind,
    pub buffer: AudioBufferConfig,
    pub smt_mode: SmtAvoidanceMode,
    pub reserve_core_zero: bool,
    pub max_rt_share_bps: u32,
    pub roles: BTreeSet<ThreadRole>,
}

impl ThreadPoolPolicy {
    pub fn default_daw(platform: PlatformKind, buffer: AudioBufferConfig) -> Self {
        let roles = BTreeSet::from([
            ThreadRole::AudioCallback,
            ThreadRole::GraphScheduler,
            ThreadRole::DspWorker,
            ThreadRole::MidiRouter,
            ThreadRole::DiskStreaming,
            ThreadRole::MeteringBridge,
            ThreadRole::WatchdogMonitor,
        ]);
        Self {
            platform,
            buffer,
            smt_mode: SmtAvoidanceMode::StrictPrimaryOnly,
            reserve_core_zero: true,
            max_rt_share_bps: 8500,
            roles,
        }
    }

    pub fn validate(&self) -> Result<(), PolicyError> {
        if self.roles.is_empty() {
            return Err(PolicyError::EmptyRoleSet);
        }
        if self.max_rt_share_bps == 0 || self.max_rt_share_bps > 10_000 {
            return Err(PolicyError::InvalidRatioBps {
                field: "max_rt_share_bps",
                value: self.max_rt_share_bps,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadPoolPlan {
    pub platform: PlatformKind,
    pub period_ns: u64,
    pub safe_deadline_ns: u64,
    pub reserved_os_mask: AffinityMask,
    pub slots: Vec<PoolSlotSpec>,
    pub assignments: BTreeMap<ThreadRole, AffinityAssignmentPlan>,
    pub total_rt_budget_bps: u32,
}

impl ThreadPoolPlan {
    pub fn combined_rt_mask(&self) -> AffinityMask {
        let mut mask = AffinityMask::empty();
        for s in &self.slots {
            if s.role.is_rt_critical() {
                let _ = mask.set(s.logical_id.0);
            }
        }
        mask
    }

    pub fn verify_hierarchy(&self) -> Result<(), PolicyError> {
        let ranks: BTreeMap<_, _> = self
            .slots
            .iter()
            .map(|s| (s.role, s.profile.rank()))
            .collect();
        let pairs = [
            (ThreadRole::AudioCallback, ThreadRole::GraphScheduler),
            (ThreadRole::GraphScheduler, ThreadRole::DspWorker),
            (ThreadRole::DspWorker, ThreadRole::MidiRouter),
            (ThreadRole::MidiRouter, ThreadRole::DiskStreaming),
            (ThreadRole::DiskStreaming, ThreadRole::MeteringBridge),
        ];
        for (higher, lower) in pairs {
            if let (Some(&hr), Some(&lr)) = (ranks.get(&higher), ranks.get(&lower)) {
                if hr < lr {
                    return Err(PolicyError::InvalidRolePriorityOrder { higher, lower });
                }
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThreadHealthState {
    Healthy,
    Warning,
    SuspectInversion,
    Demoted,
    Quarantined,
    Recovering,
}

impl ThreadHealthState {
    pub fn is_degraded(self) -> bool {
        matches!(self, Self::Demoted | Self::Quarantined)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockingCause {
    None,
    MutexContention,
    AllocationSpike,
    SyscallStall,
    PageFault,
    GpuSyncWait,
    UnknownPreemption,
}

impl BlockingCause {
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "无阻塞",
            Self::MutexContention => "互斥锁争用",
            Self::AllocationSpike => "堆分配抖动",
            Self::SyscallStall => "系统调用停滞",
            Self::PageFault => "缺页异常",
            Self::GpuSyncWait => "GPU 同步等待",
            Self::UnknownPreemption => "未知抢占",
        }
    }

    pub fn is_inversion_risk(self) -> bool {
        matches!(
            self,
            Self::MutexContention
                | Self::SyscallStall
                | Self::GpuSyncWait
                | Self::UnknownPreemption
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatSample {
    pub thread_id: u64,
    pub role: ThreadRole,
    pub sequence: u64,
    pub timestamp_ns: u64,
    pub elapsed_ns: u64,
    pub deadline_ns: u64,
    pub target_priority_rank: u8,
    pub observed_priority_rank: u8,
    pub blocking_cause: BlockingCause,
    pub involuntary_switches: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogThresholds {
    pub warn_ratio_bps: u32,
    pub trip_ratio_bps: u32,
    pub consecutive_warn_limit: u32,
    pub consecutive_miss_limit: u32,
    pub inversion_rank_gap: u8,
    pub demotion_cooldown_ns: u64,
    pub recovery_clean_beats: u32,
    pub max_demotions_before_quarantine: u32,
    pub stale_timeout_ns: u64,
}

impl Default for WatchdogThresholds {
    fn default() -> Self {
        Self {
            warn_ratio_bps: 8000,
            trip_ratio_bps: 10_000,
            consecutive_warn_limit: 3,
            consecutive_miss_limit: 2,
            inversion_rank_gap: 10,
            demotion_cooldown_ns: 2_000_000_000,
            recovery_clean_beats: 5,
            max_demotions_before_quarantine: 3,
            stale_timeout_ns: 50_000_000,
        }
    }
}

impl WatchdogThresholds {
    pub fn validate(&self) -> Result<(), PolicyError> {
        if self.warn_ratio_bps == 0 || self.warn_ratio_bps > 10_000 {
            return Err(PolicyError::InvalidRatioBps {
                field: "warn_ratio_bps",
                value: self.warn_ratio_bps,
            });
        }
        if self.trip_ratio_bps < self.warn_ratio_bps || self.trip_ratio_bps > 20_000 {
            return Err(PolicyError::InvalidThreshold(
                "触发比例需在预警比例..=20000 之间",
            ));
        }
        if [
            self.consecutive_warn_limit,
            self.consecutive_miss_limit,
            self.recovery_clean_beats,
            self.max_demotions_before_quarantine,
        ]
        .contains(&0)
        {
            return Err(PolicyError::InvalidThreshold("计数阈值必须大于 0"));
        }
        if self.stale_timeout_ns == 0 || self.demotion_cooldown_ns == 0 {
            return Err(PolicyError::InvalidThreshold("超时与冷却窗口必须大于 0"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WatchdogActionKind {
    NoAction,
    EmitWarning,
    BoostPriorityHint,
    DemoteToNormal,
    RebindAffinity,
    QuarantineThread,
    BeginRecovery,
    RestoreRealtime,
    TriggerSafeBypass,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogAction {
    pub thread_id: u64,
    pub role: ThreadRole,
    pub action: WatchdogActionKind,
    pub prev_state: ThreadHealthState,
    pub next_state: ThreadHealthState,
    pub timestamp_ns: u64,
    pub reason: String,
    pub suggested_rank: u8,
    pub cooldown_until_ns: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackedThreadStatus {
    pub thread_id: u64,
    pub role: ThreadRole,
    pub target_priority_rank: u8,
    pub current_priority_rank: u8,
    pub state: ThreadHealthState,
    pub last_heartbeat_ns: Option<u64>,
    pub consecutive_warns: u32,
    pub consecutive_misses: u32,
    pub clean_recovery_beats: u32,
    pub total_demotions: u32,
    pub total_inversions: u32,
    pub cooldown_until_ns: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogEvent {
    pub event_id: u64,
    pub thread_id: u64,
    pub role: ThreadRole,
    pub timestamp_ns: u64,
    pub action: WatchdogActionKind,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchdogSnapshot {
    pub total_tracked: usize,
    pub quarantined: usize,
    pub total_events: usize,
    pub global_starvation: bool,
}

#[derive(Debug, Clone)]
pub struct PriorityInversionWatchdog {
    thresholds: WatchdogThresholds,
    threads: BTreeMap<u64, TrackedThreadStatus>,
    events: Vec<WatchdogEvent>,
    next_event_id: u64,
    max_events: usize,
}

impl PriorityInversionWatchdog {
    pub fn new(thresholds: WatchdogThresholds, max_events: usize) -> Result<Self, PolicyError> {
        thresholds.validate()?;
        Ok(Self {
            thresholds,
            threads: BTreeMap::new(),
            events: Vec::new(),
            next_event_id: 1,
            max_events: max_events.max(16),
        })
    }

    pub fn register_thread(
        &mut self,
        tid: u64,
        role: ThreadRole,
        target_priority_rank: u8,
    ) -> Result<(), PolicyError> {
        if self.threads.contains_key(&tid) {
            return Err(PolicyError::ThreadAlreadyRegistered(tid));
        }
        self.threads.insert(
            tid,
            TrackedThreadStatus {
                thread_id: tid,
                role,
                target_priority_rank,
                current_priority_rank: target_priority_rank,
                state: ThreadHealthState::Healthy,
                last_heartbeat_ns: None,
                consecutive_warns: 0,
                consecutive_misses: 0,
                clean_recovery_beats: 0,
                total_demotions: 0,
                total_inversions: 0,
                cooldown_until_ns: None,
            },
        );
        Ok(())
    }

    pub fn unregister_thread(&mut self, tid: u64) -> Result<TrackedThreadStatus, PolicyError> {
        self.threads
            .remove(&tid)
            .ok_or(PolicyError::ThreadNotRegistered(tid))
    }
    pub fn status(&self, tid: u64) -> Option<&TrackedThreadStatus> {
        self.threads.get(&tid)
    }
    pub fn events(&self) -> &[WatchdogEvent] {
        &self.events
    }

    fn log(
        &mut self,
        tid: u64,
        role: ThreadRole,
        ts: u64,
        action: WatchdogActionKind,
        msg: String,
    ) {
        if self.events.len() >= self.max_events {
            self.events.remove(0);
        }
        self.events.push(WatchdogEvent {
            event_id: self.next_event_id,
            thread_id: tid,
            role,
            timestamp_ns: ts,
            action,
            message: msg,
        });
        self.next_event_id += 1;
    }

    fn demote(
        st: &mut TrackedThreadStatus,
        ts: u64,
        cd: u64,
        max_d: u32,
        d_msg: String,
        q_msg: String,
    ) -> (
        ThreadHealthState,
        WatchdogActionKind,
        String,
        u8,
        Option<u64>,
    ) {
        st.total_demotions += 1;
        st.clean_recovery_beats = 0;
        if st.total_demotions >= max_d {
            st.cooldown_until_ns = None;
            (
                ThreadHealthState::Quarantined,
                WatchdogActionKind::QuarantineThread,
                q_msg,
                25,
                None,
            )
        } else {
            let u = ts.saturating_add(cd);
            st.cooldown_until_ns = Some(u);
            (
                ThreadHealthState::Demoted,
                WatchdogActionKind::DemoteToNormal,
                d_msg,
                35,
                Some(u),
            )
        }
    }

    pub fn ingest_heartbeat(&mut self, s: &HeartbeatSample) -> Result<WatchdogAction, PolicyError> {
        let Some(st) = self.threads.get_mut(&s.thread_id) else {
            return Err(PolicyError::ThreadNotRegistered(s.thread_id));
        };
        if let Some(prev) = st.last_heartbeat_ns.filter(|&p| s.timestamp_ns < p) {
            return Err(PolicyError::NonMonotonicTimestamp {
                tid: s.thread_id,
                prev,
                now: s.timestamp_ns,
            });
        }
        let prev_state = st.state;
        st.last_heartbeat_ns = Some(s.timestamp_ns);
        st.current_priority_rank = s.observed_priority_rank;
        let dl = s.deadline_ns.max(1);
        let is_trip =
            s.elapsed_ns >= dl.saturating_mul(self.thresholds.trip_ratio_bps as u64) / 10_000;
        let is_warn = !is_trip
            && s.elapsed_ns >= dl.saturating_mul(self.thresholds.warn_ratio_bps as u64) / 10_000;
        let inv = s
            .observed_priority_rank
            .saturating_add(self.thresholds.inversion_rank_gap)
            <= s.target_priority_rank
            || (s.blocking_cause.is_inversion_risk() && s.involuntary_switches >= 4);
        let (cd, max_d) = (
            self.thresholds.demotion_cooldown_ns,
            self.thresholds.max_demotions_before_quarantine,
        );
        let (next_state, action, reason, suggested_rank, cooldown_until_ns) = match st.state {
            ThreadHealthState::Quarantined => (
                ThreadHealthState::Quarantined,
                WatchdogActionKind::QuarantineThread,
                String::from("已隔离"),
                25,
                None,
            ),
            ThreadHealthState::Demoted
                if st.cooldown_until_ns.is_none_or(|u| s.timestamp_ns >= u) && !is_trip && !inv =>
            {
                st.clean_recovery_beats = 1;
                (
                    ThreadHealthState::Recovering,
                    WatchdogActionKind::BeginRecovery,
                    String::from("进入恢复观察"),
                    60,
                    None,
                )
            }
            ThreadHealthState::Demoted => (
                ThreadHealthState::Demoted,
                WatchdogActionKind::NoAction,
                String::from("冷却中"),
                35,
                st.cooldown_until_ns,
            ),
            ThreadHealthState::Recovering if is_trip || inv => Self::demote(
                st,
                s.timestamp_ns,
                cd,
                max_d,
                String::from("恢复期异常降级"),
                String::from("恢复期反复异常隔离"),
            ),
            ThreadHealthState::Recovering => {
                st.clean_recovery_beats += 1;
                if st.clean_recovery_beats >= self.thresholds.recovery_clean_beats {
                    st.consecutive_warns = 0;
                    st.consecutive_misses = 0;
                    st.cooldown_until_ns = None;
                    (
                        ThreadHealthState::Healthy,
                        WatchdogActionKind::RestoreRealtime,
                        String::from("恢复实时优先级"),
                        st.target_priority_rank,
                        None,
                    )
                } else {
                    (
                        ThreadHealthState::Recovering,
                        WatchdogActionKind::NoAction,
                        String::from("恢复观察中"),
                        60,
                        None,
                    )
                }
            }
            _ if inv => {
                st.total_inversions += 1;
                st.consecutive_misses += 1;
                if st.consecutive_misses >= self.thresholds.consecutive_miss_limit {
                    Self::demote(
                        st,
                        s.timestamp_ns,
                        cd,
                        max_d,
                        format!("优先级反转（{}）降级", s.blocking_cause.name()),
                        format!("持续反转（{}）隔离", s.blocking_cause.name()),
                    )
                } else {
                    (
                        ThreadHealthState::SuspectInversion,
                        WatchdogActionKind::BoostPriorityHint,
                        format!("疑似反转：{}", s.blocking_cause.name()),
                        st.target_priority_rank,
                        None,
                    )
                }
            }
            _ if is_trip => {
                st.consecutive_misses += 1;
                st.consecutive_warns += 1;
                if st.consecutive_misses >= self.thresholds.consecutive_miss_limit {
                    Self::demote(
                        st,
                        s.timestamp_ns,
                        cd,
                        max_d,
                        String::from("连续超时降级"),
                        String::from("反复超时隔离"),
                    )
                } else {
                    (
                        ThreadHealthState::Warning,
                        WatchdogActionKind::EmitWarning,
                        String::from("单次超时预警"),
                        st.target_priority_rank,
                        None,
                    )
                }
            }
            _ if is_warn => {
                st.consecutive_warns += 1;
                st.consecutive_misses = 0;
                (
                    ThreadHealthState::Warning,
                    if st.consecutive_warns >= self.thresholds.consecutive_warn_limit {
                        WatchdogActionKind::RebindAffinity
                    } else {
                        WatchdogActionKind::EmitWarning
                    },
                    String::from("负载逼近截止"),
                    st.target_priority_rank,
                    None,
                )
            }
            _ => {
                st.consecutive_warns = 0;
                st.consecutive_misses = 0;
                (
                    ThreadHealthState::Healthy,
                    WatchdogActionKind::NoAction,
                    String::from("心跳正常"),
                    st.target_priority_rank,
                    None,
                )
            }
        };
        st.state = next_state;
        let role = st.role;
        if action != WatchdogActionKind::NoAction || next_state != prev_state {
            self.log(s.thread_id, role, s.timestamp_ns, action, reason.clone());
        }
        Ok(WatchdogAction {
            thread_id: s.thread_id,
            role,
            action,
            prev_state,
            next_state,
            timestamp_ns: s.timestamp_ns,
            reason,
            suggested_rank,
            cooldown_until_ns,
        })
    }

    pub fn scan_stale(&mut self, now_ns: u64) -> Vec<WatchdogAction> {
        let (mut actions, mut logs) = (Vec::new(), Vec::new());
        let (timeout, cd, max_d) = (
            self.thresholds.stale_timeout_ns,
            self.thresholds.demotion_cooldown_ns,
            self.thresholds.max_demotions_before_quarantine,
        );
        for st in self.threads.values_mut() {
            if st.state.is_degraded() {
                continue;
            }
            let Some(last) = st.last_heartbeat_ns else {
                continue;
            };
            let elapsed = now_ns.saturating_sub(last);
            if elapsed < timeout {
                continue;
            }
            let prev_state = st.state;
            let (next_state, action, reason, suggested_rank, cooldown_until_ns) = Self::demote(
                st,
                now_ns,
                cd,
                max_d,
                format!("心跳失联 {elapsed} ns 降级"),
                format!("心跳失联 {elapsed} ns 隔离"),
            );
            st.state = next_state;
            logs.push((st.thread_id, st.role, action, reason.clone()));
            actions.push(WatchdogAction {
                thread_id: st.thread_id,
                role: st.role,
                action,
                prev_state,
                next_state,
                timestamp_ns: now_ns,
                reason,
                suggested_rank,
                cooldown_until_ns,
            });
        }
        for (tid, role, act, msg) in logs {
            self.log(tid, role, now_ns, act, msg);
        }
        actions
    }

    pub fn evaluate_global_starvation(&self) -> Option<WatchdogActionKind> {
        let total = self
            .threads
            .values()
            .filter(|s| s.role.is_rt_critical())
            .count();
        let degraded = self
            .threads
            .values()
            .filter(|s| s.role.is_rt_critical() && s.state.is_degraded())
            .count();
        (total > 0 && degraded.saturating_mul(2) >= total)
            .then_some(WatchdogActionKind::TriggerSafeBypass)
    }

    pub fn snapshot(&self) -> WatchdogSnapshot {
        WatchdogSnapshot {
            total_tracked: self.threads.len(),
            quarantined: self
                .threads
                .values()
                .filter(|s| s.state == ThreadHealthState::Quarantined)
                .count(),
            total_events: self.events.len(),
            global_starvation: self.evaluate_global_starvation().is_some(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditSeverity {
    Info,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyAuditFinding {
    pub code: &'static str,
    pub severity: AuditSeverity,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyAuditReport {
    pub passed: bool,
    pub findings: Vec<PolicyAuditFinding>,
    pub total_rt_threads: usize,
    pub p_core_utilization_bps: u32,
    pub smt_collision_count: usize,
    pub inversion_risk_score: u8,
}

pub fn compile_and_audit_pool_plan(
    topology: &CpuTopology,
    policy: &ThreadPoolPolicy,
) -> Result<(ThreadPoolPlan, PolicyAuditReport), PolicyError> {
    policy.validate()?;
    let (period_ns, safe_deadline_ns) =
        (policy.buffer.period_ns(), policy.buffer.safe_deadline_ns());
    let mut allocator = AffinityAllocator::new(topology.clone(), policy.reserve_core_zero);
    let mut ordered: Vec<_> = policy.roles.iter().copied().collect();
    ordered.sort_by_key(|r| r.alloc_order());
    let (mut assignments, mut slots, mut findings, mut total_rt_budget_bps, mut slot_index) =
        (BTreeMap::new(), Vec::new(), Vec::new(), 0_u32, 0_usize);
    for role in ordered {
        let profile = PlatformScheduleProfile::for_role(policy.platform, role, period_ns);
        profile.validate()?;
        let max_t = if role == ThreadRole::DspWorker {
            policy.buffer.worker_count
        } else {
            1
        };
        let smt = if role.is_rt_critical() {
            policy.smt_mode
        } else {
            SmtAvoidanceMode::PreferPrimaryAllowFallback
        };
        let mut req = AffinityRequest::for_role(role, smt, max_t);
        if role == ThreadRole::DspWorker {
            req.preference = AffinityPreference::PreferPerformanceAllowEfficiency;
        }
        let plan_a = allocator.allocate(&req)?;
        if plan_a.used_fallback_efficiency {
            findings.push(PolicyAuditFinding {
                code: "ARCH_W116_E_CORE_FALLBACK",
                severity: AuditSeverity::Warning,
                message: format!("{} 回退至能效小核", role.name()),
            });
        }
        if plan_a.used_fallback_smt {
            findings.push(PolicyAuditFinding {
                code: "ARCH_W116_SMT_FALLBACK",
                severity: AuditSeverity::Warning,
                message: format!("{} 回退至同核超线程", role.name()),
            });
        }
        let (stack_kb, cpu_budget_bps) = (role.default_stack_kb(), role.default_cpu_budget_bps());
        if stack_kb < 128 {
            return Err(PolicyError::InvalidStackSize(stack_kb));
        }
        for lid in &plan_a.logical_ids {
            if let Some(s) = topology.get(*lid) {
                if role.is_rt_critical() {
                    total_rt_budget_bps = total_rt_budget_bps.saturating_add(cpu_budget_bps);
                }
                slots.push(PoolSlotSpec {
                    slot_index,
                    role,
                    logical_id: s.logical_id,
                    physical_core_id: s.physical_core_id,
                    core_class: s.core_class,
                    profile: profile.clone(),
                    cpu_budget_bps,
                    stack_kb,
                });
                slot_index += 1;
            }
        }
        assignments.insert(role, plan_a);
    }
    if total_rt_budget_bps > policy.max_rt_share_bps {
        findings.push(PolicyAuditFinding {
            code: "ARCH_W116_RT_BUDGET_HIGH",
            severity: AuditSeverity::Warning,
            message: format!(
                "实时预算 {total_rt_budget_bps} bps 超出 {}",
                policy.max_rt_share_bps
            ),
        });
    }
    let plan = ThreadPoolPlan {
        platform: policy.platform,
        period_ns,
        safe_deadline_ns,
        reserved_os_mask: allocator.reserved_os_mask(),
        slots,
        assignments,
        total_rt_budget_bps,
    };
    plan.verify_hierarchy()?;
    let smt_collision_count = topology.smt_collisions(&plan.combined_rt_mask());
    if smt_collision_count > 0 {
        findings.push(PolicyAuditFinding {
            code: "ARCH_W116_SMT_COLLISION",
            severity: AuditSeverity::Error,
            message: format!("存在 {smt_collision_count} 处超线程冲突"),
        });
    }
    if !policy.platform.supports_hard_affinity() {
        findings.push(PolicyAuditFinding {
            code: "ARCH_W116_SOFT_AFFINITY_PLATFORM",
            severity: AuditSeverity::Info,
            message: format!("{} 掩码仅作拓扑建议", policy.platform.name()),
        });
    }
    let total_rt_threads = plan
        .slots
        .iter()
        .filter(|s| s.role.is_rt_critical())
        .count();
    let used_p: BTreeSet<_> = plan
        .slots
        .iter()
        .filter(|s| s.role.is_rt_critical() && s.core_class.is_performance())
        .map(|s| s.physical_core_id)
        .collect();
    let p_core_utilization_bps = ((used_p.len() as u64).saturating_mul(10_000)
        / (topology.p_core_count().max(1) as u64)) as u32;
    let risk = u8::from(smt_collision_count > 0) * 45
        + u8::from(total_rt_budget_bps > policy.max_rt_share_bps) * 25
        + u8::from(
            findings
                .iter()
                .any(|f| f.code == "ARCH_W116_E_CORE_FALLBACK"),
        ) * 20
        + u8::from(findings.iter().any(|f| f.code == "ARCH_W116_SMT_FALLBACK")) * 15;
    let passed = !findings.iter().any(|f| f.severity == AuditSeverity::Error);
    Ok((
        plan,
        PolicyAuditReport {
            passed,
            findings,
            total_rt_threads,
            p_core_utilization_bps,
            smt_collision_count,
            inversion_risk_score: risk.min(100),
        },
    ))
}

#[cfg(test)]
mod tests;
