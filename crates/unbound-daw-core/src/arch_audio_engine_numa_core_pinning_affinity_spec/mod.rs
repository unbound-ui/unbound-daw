use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const THROTTLE_FLAG_THERMAL: u32 = 1 << 0;
const THROTTLE_FLAG_POWER_LIMIT: u32 = 1 << 1;
const THROTTLE_FLAG_CURRENT_LIMIT: u32 = 1 << 2;
const THROTTLE_FLAG_OS_EFFICIENCY_MODE: u32 = 1 << 3;
const DEFAULT_MIN_FREQ_RATIO_PCT: u8 = 92;
const DEFAULT_MAX_C_STATE: u8 = 1;
const DEFAULT_MIN_THERMAL_HEADROOM_C: i16 = 12;
const DEFAULT_CROSS_NUMA_DISTANCE_LIMIT: u32 = 20;
const DEFAULT_BOOST_HOLD_MS: u32 = 250;
const DEFAULT_THROTTLE_WINDOW_SAMPLES: usize = 4;
const DEFAULT_MAX_CONSECUTIVE_THROTTLE_WINDOWS: u32 = 3;
const LOCAL_NUMA_DISTANCE: u32 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreClass {
    Performance,
    Efficiency,
    LowPowerEfficiency,
}

impl CoreClass {
    pub fn rank(self) -> u8 {
        match self {
            Self::Performance => 0,
            Self::Efficiency => 1,
            Self::LowPowerEfficiency => 2,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Performance => "性能大核",
            Self::Efficiency => "能效小核",
            Self::LowPowerEfficiency => "低功耗能效核",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AudioThreadRole {
    RealtimeDriverCallback,
    RealtimeDspWorker,
    MidiAndControl,
    MeteringAndScope,
    DiskStreamingIo,
    BackgroundBounce,
}

impl AudioThreadRole {
    pub fn priority_rank(self) -> u8 {
        match self {
            Self::RealtimeDriverCallback => 0,
            Self::RealtimeDspWorker => 1,
            Self::MidiAndControl => 2,
            Self::MeteringAndScope => 3,
            Self::DiskStreamingIo => 4,
            Self::BackgroundBounce => 5,
        }
    }

    pub fn requires_exclusive_core(self) -> bool {
        matches!(self, Self::RealtimeDriverCallback | Self::RealtimeDspWorker)
    }

    pub fn requires_performance_core(self) -> bool {
        matches!(
            self,
            Self::RealtimeDriverCallback | Self::RealtimeDspWorker | Self::MidiAndControl
        )
    }

    pub fn forbids_smt_sharing(self) -> bool {
        matches!(self, Self::RealtimeDriverCallback | Self::RealtimeDspWorker)
    }

    pub fn qos_class_label(self) -> &'static str {
        match self {
            Self::RealtimeDriverCallback => "RT_CRITICAL",
            Self::RealtimeDspWorker => "RT_WORKER",
            Self::MidiAndControl => "RT_CONTROL",
            Self::MeteringAndScope | Self::DiskStreamingIo => "BALANCED_IO",
            Self::BackgroundBounce => "ECO_BACKGROUND",
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RealtimeDriverCallback => "实时驱动回调线程",
            Self::RealtimeDspWorker => "实时DSP工作线程",
            Self::MidiAndControl => "MIDI与控制线程",
            Self::MeteringAndScope => "电平表与示波线程",
            Self::DiskStreamingIo => "磁盘流式读写线程",
            Self::BackgroundBounce => "后台离线导出线程",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NumaAffinityError {
    EmptyTopology,
    DuplicateNodeId(u16),
    DuplicateCoreId(u16),
    InvalidCoreFrequency {
        core_id: u16,
        base_mhz: u32,
        max_mhz: u32,
    },
    UnknownNodeId(u16),
    UnknownCoreId(u16),
    MissingDistanceEntry {
        from_node: u16,
        to_node: u16,
    },
    InvalidDistanceValue {
        from_node: u16,
        to_node: u16,
        distance: u32,
    },
    NoEligibleCoreForRole {
        thread_id: String,
        role: AudioThreadRole,
    },
    CrossNumaMemoryForbidden {
        thread_id: String,
        compute_node: u16,
        memory_node: u16,
        distance: u32,
    },
    InvalidThreadSpec {
        thread_id: String,
        reason: String,
    },
    InvalidBufferConfig {
        sample_rate_hz: u32,
        buffer_frames: u32,
    },
    InvalidPolicyBounds {
        reason: String,
    },
    FrequencyTelemetryInvalid {
        core_id: u16,
        reason: String,
    },
}

impl fmt::Display for NumaAffinityError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyTopology => write!(f, "NUMA拓扑为空，无法执行亲和力规划"),
            Self::DuplicateNodeId(node_id) => write!(f, "检测到重复的NUMA节点编号: {node_id}"),
            Self::DuplicateCoreId(core_id) => write!(f, "检测到重复的逻辑核心编号: {core_id}"),
            Self::InvalidCoreFrequency {
                core_id,
                base_mhz,
                max_mhz,
            } => write!(
                f,
                "核心 {core_id} 频率配置非法: 基础频率 {base_mhz}MHz 高于最大频率 {max_mhz}MHz 或为零"
            ),
            Self::UnknownNodeId(node_id) => write!(f, "未知的NUMA节点编号: {node_id}"),
            Self::UnknownCoreId(core_id) => write!(f, "未知的核心编号: {core_id}"),
            Self::MissingDistanceEntry { from_node, to_node } => {
                write!(f, "缺少NUMA节点 {from_node} 到 {to_node} 的互连距离定义")
            }
            Self::InvalidDistanceValue {
                from_node,
                to_node,
                distance,
            } => write!(
                f,
                "NUMA节点 {from_node} 到 {to_node} 的距离值非法: {distance}"
            ),
            Self::NoEligibleCoreForRole { thread_id, role } => {
                write!(
                    f,
                    "线程 {thread_id}（{}）在当前拓扑下无满足约束的可用核心",
                    role.label_zh()
                )
            }
            Self::CrossNumaMemoryForbidden {
                thread_id,
                compute_node,
                memory_node,
                distance,
            } => write!(
                f,
                "严格绑核线程 {thread_id} 禁止跨NUMA访问内存: 计算节点 {compute_node}, 内存节点 {memory_node}, 距离 {distance}"
            ),
            Self::InvalidThreadSpec { thread_id, reason } => {
                write!(f, "线程规格非法（{thread_id}）: {reason}")
            }
            Self::InvalidBufferConfig {
                sample_rate_hz,
                buffer_frames,
            } => write!(
                f,
                "音频缓冲参数非法: 采样率 {sample_rate_hz}Hz, 帧大小 {buffer_frames}"
            ),
            Self::InvalidPolicyBounds { reason } => {
                write!(f, "能效降频规避策略参数越界: {reason}")
            }
            Self::FrequencyTelemetryInvalid { core_id, reason } => {
                write!(f, "核心 {core_id} 频率遥测数据非法: {reason}")
            }
        }
    }
}

impl Error for NumaAffinityError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhysicalCore {
    pub core_id: u16,
    pub numa_node_id: u16,
    pub l3_domain_id: u16,
    pub core_class: CoreClass,
    pub smt_siblings: BTreeSet<u16>,
    pub base_freq_mhz: u32,
    pub max_freq_mhz: u32,
    pub isolated_os: bool,
    pub thermal_headroom_c: i16,
    pub memory_channel_local: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NumaNode {
    pub node_id: u16,
    pub local_memory_mb: u64,
    pub audio_dma_capable: bool,
    pub cores: BTreeMap<u16, PhysicalCore>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologySnapshot {
    pub nodes: BTreeMap<u16, NumaNode>,
    pub distance_matrix: BTreeMap<(u16, u16), u32>,
}

impl TopologySnapshot {
    pub fn validate(&self) -> Result<(), NumaAffinityError> {
        if self.nodes.is_empty() {
            return Err(NumaAffinityError::EmptyTopology);
        }
        let mut seen_cores = BTreeSet::new();
        for (&key_node_id, node) in &self.nodes {
            if key_node_id != node.node_id {
                return Err(NumaAffinityError::DuplicateNodeId(node.node_id));
            }
            if node.cores.is_empty() {
                return Err(NumaAffinityError::InvalidPolicyBounds {
                    reason: format!("NUMA节点 {} 未包含任何可用核心", node.node_id),
                });
            }
            for (&key_core_id, core) in &node.cores {
                if key_core_id != core.core_id || !seen_cores.insert(core.core_id) {
                    return Err(NumaAffinityError::DuplicateCoreId(core.core_id));
                }
                if core.numa_node_id != node.node_id {
                    return Err(NumaAffinityError::UnknownNodeId(core.numa_node_id));
                }
                if core.base_freq_mhz == 0 || core.max_freq_mhz < core.base_freq_mhz {
                    return Err(NumaAffinityError::InvalidCoreFrequency {
                        core_id: core.core_id,
                        base_mhz: core.base_freq_mhz,
                        max_mhz: core.max_freq_mhz,
                    });
                }
            }
        }
        for &from_node in self.nodes.keys() {
            for &to_node in self.nodes.keys() {
                let distance = self.distance(from_node, to_node)?;
                if distance == 0 {
                    return Err(NumaAffinityError::InvalidDistanceValue {
                        from_node,
                        to_node,
                        distance,
                    });
                }
                if from_node == to_node && distance != LOCAL_NUMA_DISTANCE {
                    return Err(NumaAffinityError::InvalidDistanceValue {
                        from_node,
                        to_node,
                        distance,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn distance(&self, from_node: u16, to_node: u16) -> Result<u32, NumaAffinityError> {
        if !self.nodes.contains_key(&from_node) {
            return Err(NumaAffinityError::UnknownNodeId(from_node));
        }
        if !self.nodes.contains_key(&to_node) {
            return Err(NumaAffinityError::UnknownNodeId(to_node));
        }
        self.distance_matrix
            .get(&(from_node, to_node))
            .copied()
            .ok_or(NumaAffinityError::MissingDistanceEntry { from_node, to_node })
    }

    pub fn core(&self, core_id: u16) -> Result<&PhysicalCore, NumaAffinityError> {
        for node in self.nodes.values() {
            if let Some(core) = node.cores.get(&core_id) {
                return Ok(core);
            }
        }
        Err(NumaAffinityError::UnknownCoreId(core_id))
    }

    pub fn total_cores(&self) -> usize {
        self.nodes.values().map(|node| node.cores.len()).sum()
    }

    pub fn performance_core_count(&self) -> usize {
        self.nodes
            .values()
            .flat_map(|node| node.cores.values())
            .filter(|core| core.core_class == CoreClass::Performance)
            .count()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThreadWorkloadSpec {
    pub thread_id: String,
    pub role: AudioThreadRole,
    pub preferred_numa_node: Option<u16>,
    pub buffer_memory_node: Option<u16>,
    pub estimated_budget_pct: u8,
    pub pin_strict: bool,
}

impl ThreadWorkloadSpec {
    pub fn validate(&self, topology: &TopologySnapshot) -> Result<(), NumaAffinityError> {
        if self.thread_id.trim().is_empty() {
            return Err(NumaAffinityError::InvalidThreadSpec {
                thread_id: self.thread_id.clone(),
                reason: String::from("线程标识不能为空"),
            });
        }
        if self.estimated_budget_pct == 0 || self.estimated_budget_pct > 100 {
            return Err(NumaAffinityError::InvalidThreadSpec {
                thread_id: self.thread_id.clone(),
                reason: format!("预算占比 {}% 超出 1..=100 范围", self.estimated_budget_pct),
            });
        }
        if let Some(node_id) = self.preferred_numa_node
            && !topology.nodes.contains_key(&node_id)
        {
            return Err(NumaAffinityError::UnknownNodeId(node_id));
        }
        if let Some(node_id) = self.buffer_memory_node
            && !topology.nodes.contains_key(&node_id)
        {
            return Err(NumaAffinityError::UnknownNodeId(node_id));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnergyThrottlingPolicy {
    pub min_freq_ratio_pct: u8,
    pub max_allowed_c_state: u8,
    pub disable_park_on_rt_cores: bool,
    pub min_thermal_headroom_c: i16,
    pub cross_numa_distance_limit: u32,
    pub boost_hold_ms: u32,
    pub throttle_window_samples: usize,
    pub max_consecutive_throttle_windows: u32,
}

impl EnergyThrottlingPolicy {
    pub fn default_realtime() -> Self {
        Self {
            min_freq_ratio_pct: DEFAULT_MIN_FREQ_RATIO_PCT,
            max_allowed_c_state: DEFAULT_MAX_C_STATE,
            disable_park_on_rt_cores: true,
            min_thermal_headroom_c: DEFAULT_MIN_THERMAL_HEADROOM_C,
            cross_numa_distance_limit: DEFAULT_CROSS_NUMA_DISTANCE_LIMIT,
            boost_hold_ms: DEFAULT_BOOST_HOLD_MS,
            throttle_window_samples: DEFAULT_THROTTLE_WINDOW_SAMPLES,
            max_consecutive_throttle_windows: DEFAULT_MAX_CONSECUTIVE_THROTTLE_WINDOWS,
        }
    }

    pub fn validate(&self) -> Result<(), NumaAffinityError> {
        if self.min_freq_ratio_pct == 0 || self.min_freq_ratio_pct > 100 {
            return Err(NumaAffinityError::InvalidPolicyBounds {
                reason: format!(
                    "最小频率保持比例 {}% 必须在 1..=100 之间",
                    self.min_freq_ratio_pct
                ),
            });
        }
        if self.cross_numa_distance_limit < LOCAL_NUMA_DISTANCE {
            return Err(NumaAffinityError::InvalidPolicyBounds {
                reason: format!(
                    "跨NUMA距离上限 {} 不得低于本地距离 {LOCAL_NUMA_DISTANCE}",
                    self.cross_numa_distance_limit
                ),
            });
        }
        if self.throttle_window_samples == 0 {
            return Err(NumaAffinityError::InvalidPolicyBounds {
                reason: String::from("降频统计窗口样本数必须大于零"),
            });
        }
        if self.max_consecutive_throttle_windows == 0 {
            return Err(NumaAffinityError::InvalidPolicyBounds {
                reason: String::from("最大连续降频窗口阈值必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreAffinityDecision {
    pub thread_id: String,
    pub role: AudioThreadRole,
    pub assigned_core_id: u16,
    pub numa_node_id: u16,
    pub core_class: CoreClass,
    pub l3_domain_id: u16,
    pub exclusive: bool,
    pub smt_sibling_reserved: bool,
    pub numa_distance_to_memory: u32,
    pub qos_class_label: &'static str,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AffinityPlan {
    pub decisions: BTreeMap<String, CoreAffinityDecision>,
    pub reserved_cores: BTreeSet<u16>,
    pub blocked_smt_siblings: BTreeSet<u16>,
    pub cross_numa_warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CandidateScore {
    class_penalty: u8,
    numa_distance: u32,
    preferred_node_miss: u8,
    l3_miss: u8,
    not_dma_capable: u8,
    not_isolated: u8,
    smt_collision: u8,
    shared_load: u16,
    neg_thermal_headroom: i16,
    neg_max_freq: u32,
    core_id: u16,
}

impl CandidateScore {
    fn key(&self) -> (u8, u32, u8, u8, u8, u8, u8, u16, i16, u32, u16) {
        (
            self.class_penalty,
            self.numa_distance,
            self.preferred_node_miss,
            self.l3_miss,
            self.not_dma_capable,
            self.not_isolated,
            self.smt_collision,
            self.shared_load,
            self.neg_thermal_headroom,
            self.neg_max_freq,
            self.core_id,
        )
    }
}

pub struct NumaAffinityPlanner;

impl NumaAffinityPlanner {
    pub fn plan(
        topology: &TopologySnapshot,
        threads: &[ThreadWorkloadSpec],
        policy: &EnergyThrottlingPolicy,
    ) -> Result<AffinityPlan, NumaAffinityError> {
        topology.validate()?;
        policy.validate()?;

        let mut seen_thread_ids = BTreeSet::new();
        for spec in threads {
            spec.validate(topology)?;
            if !seen_thread_ids.insert(spec.thread_id.as_str()) {
                return Err(NumaAffinityError::InvalidThreadSpec {
                    thread_id: spec.thread_id.clone(),
                    reason: String::from("存在重复的线程标识"),
                });
            }
        }

        let mut ordered: Vec<&ThreadWorkloadSpec> = threads.iter().collect();
        ordered.sort_by(|a, b| {
            a.role
                .priority_rank()
                .cmp(&b.role.priority_rank())
                .then_with(|| a.thread_id.cmp(&b.thread_id))
        });

        let mut reserved_cores = BTreeSet::new();
        let mut blocked_smt_siblings = BTreeSet::new();
        let mut shared_loads: BTreeMap<u16, u16> = BTreeMap::new();
        let mut driver_l3_domain: Option<(u16, u16)> = None;
        let mut decisions = BTreeMap::new();
        let mut cross_numa_warnings = Vec::new();

        for spec in ordered {
            let mut best: Option<(CandidateScore, &PhysicalCore, bool)> = None;

            for node in topology.nodes.values() {
                for core in node.cores.values() {
                    if reserved_cores.contains(&core.core_id) {
                        continue;
                    }
                    if spec.role.requires_exclusive_core()
                        && match shared_loads.get(&core.core_id) {
                            Some(&load) => load > 0,
                            None => false,
                        }
                    {
                        continue;
                    }
                    if spec.role.requires_performance_core()
                        && core.core_class != CoreClass::Performance
                    {
                        continue;
                    }
                    if spec.role.forbids_smt_sharing()
                        && blocked_smt_siblings.contains(&core.core_id)
                    {
                        continue;
                    }
                    if spec.role == AudioThreadRole::RealtimeDriverCallback
                        && core.thermal_headroom_c < policy.min_thermal_headroom_c
                    {
                        continue;
                    }

                    let memory_node = match spec.buffer_memory_node.or(spec.preferred_numa_node) {
                        Some(node_id) => node_id,
                        None => core.numa_node_id,
                    };
                    let numa_distance = topology.distance(core.numa_node_id, memory_node)?;

                    if spec.pin_strict
                        && spec.role == AudioThreadRole::RealtimeDriverCallback
                        && numa_distance > policy.cross_numa_distance_limit
                    {
                        continue;
                    }

                    let class_penalty = if spec.role == AudioThreadRole::BackgroundBounce {
                        match core.core_class {
                            CoreClass::LowPowerEfficiency => 0,
                            CoreClass::Efficiency => 1,
                            CoreClass::Performance => 2,
                        }
                    } else if spec.role == AudioThreadRole::DiskStreamingIo
                        || spec.role == AudioThreadRole::MeteringAndScope
                    {
                        match core.core_class {
                            CoreClass::Efficiency => 0,
                            CoreClass::LowPowerEfficiency => 1,
                            CoreClass::Performance => 2,
                        }
                    } else {
                        core.core_class.rank()
                    };

                    let preferred_node_miss = match spec.preferred_numa_node {
                        Some(pref) if pref != core.numa_node_id => 1,
                        _ => 0,
                    };

                    let l3_miss = match (spec.role, driver_l3_domain) {
                        (AudioThreadRole::RealtimeDspWorker, Some((drv_node, drv_l3))) => {
                            if core.numa_node_id == drv_node && core.l3_domain_id == drv_l3 {
                                0
                            } else {
                                1
                            }
                        }
                        _ => 0,
                    };

                    let smt_collision = if blocked_smt_siblings.contains(&core.core_id) {
                        1
                    } else {
                        0
                    };

                    let current_load = match shared_loads.get(&core.core_id) {
                        Some(&load) => load,
                        None => 0,
                    };
                    let not_dma_capable = if spec.role == AudioThreadRole::RealtimeDriverCallback
                        && !node.audio_dma_capable
                    {
                        1
                    } else {
                        0
                    };
                    let not_isolated = if spec.role.requires_exclusive_core() && !core.isolated_os {
                        1
                    } else {
                        0
                    };

                    let score = CandidateScore {
                        class_penalty,
                        numa_distance,
                        preferred_node_miss,
                        l3_miss,
                        not_dma_capable,
                        not_isolated,
                        smt_collision,
                        shared_load: current_load,
                        neg_thermal_headroom: core.thermal_headroom_c.saturating_neg(),
                        neg_max_freq: u32::MAX.saturating_sub(core.max_freq_mhz),
                        core_id: core.core_id,
                    };

                    let should_replace = match &best {
                        None => true,
                        Some((best_score, _, _)) => score.key() < best_score.key(),
                    };
                    if should_replace {
                        best = Some((score, core, numa_distance > LOCAL_NUMA_DISTANCE));
                    }
                }
            }

            let Some((score, chosen, is_cross_numa)) = best else {
                if spec.pin_strict
                    && spec.role == AudioThreadRole::RealtimeDriverCallback
                    && let Some(memory_node) = spec.buffer_memory_node
                {
                    let mut min_distance = u32::MAX;
                    let mut closest_node = memory_node;
                    for node in topology.nodes.values() {
                        if node.cores.values().any(|c| {
                            c.core_class == CoreClass::Performance
                                && !reserved_cores.contains(&c.core_id)
                        }) {
                            let d = topology.distance(node.node_id, memory_node)?;
                            if d < min_distance {
                                min_distance = d;
                                closest_node = node.node_id;
                            }
                        }
                    }
                    if min_distance != u32::MAX && min_distance > policy.cross_numa_distance_limit {
                        return Err(NumaAffinityError::CrossNumaMemoryForbidden {
                            thread_id: spec.thread_id.clone(),
                            compute_node: closest_node,
                            memory_node,
                            distance: min_distance,
                        });
                    }
                }
                return Err(NumaAffinityError::NoEligibleCoreForRole {
                    thread_id: spec.thread_id.clone(),
                    role: spec.role,
                });
            };

            let mut smt_sibling_reserved = false;
            if spec.role.requires_exclusive_core() {
                reserved_cores.insert(chosen.core_id);
                if spec.role.forbids_smt_sharing() {
                    for &sibling_id in &chosen.smt_siblings {
                        if sibling_id != chosen.core_id {
                            blocked_smt_siblings.insert(sibling_id);
                            smt_sibling_reserved = true;
                        }
                    }
                }
            } else {
                let entry = shared_loads.entry(chosen.core_id).or_insert(0);
                *entry = entry.saturating_add(u16::from(spec.estimated_budget_pct));
            }

            if spec.role == AudioThreadRole::RealtimeDriverCallback {
                driver_l3_domain = Some((chosen.numa_node_id, chosen.l3_domain_id));
            }

            let mut reasons = Vec::new();
            reasons.push(format!("分配核心类型: {}", chosen.core_class.label_zh()));
            if is_cross_numa {
                let warning = format!(
                    "线程 {} 发生跨NUMA绑定: 计算节点 {}, 互连距离 {}",
                    spec.thread_id, chosen.numa_node_id, score.numa_distance
                );
                cross_numa_warnings.push(warning.clone());
                reasons.push(warning);
            } else {
                reasons.push(format!("命中本地NUMA节点 {}", chosen.numa_node_id));
            }
            if spec.role == AudioThreadRole::RealtimeDspWorker && score.l3_miss == 0 {
                reasons.push(format!("与驱动回调共享L3缓存域 {}", chosen.l3_domain_id));
            }
            if chosen.isolated_os && spec.role.requires_exclusive_core() {
                reasons.push(String::from("命中操作系统隔离实时核心"));
            }
            if smt_sibling_reserved {
                reasons.push(String::from("已屏蔽对应超线程兄弟核以消除执行单元争用"));
            }

            decisions.insert(
                spec.thread_id.clone(),
                CoreAffinityDecision {
                    thread_id: spec.thread_id.clone(),
                    role: spec.role,
                    assigned_core_id: chosen.core_id,
                    numa_node_id: chosen.numa_node_id,
                    core_class: chosen.core_class,
                    l3_domain_id: chosen.l3_domain_id,
                    exclusive: spec.role.requires_exclusive_core(),
                    smt_sibling_reserved,
                    numa_distance_to_memory: score.numa_distance,
                    qos_class_label: spec.role.qos_class_label(),
                    reasons,
                },
            );
        }

        Ok(AffinityPlan {
            decisions,
            reserved_cores,
            blocked_smt_siblings,
            cross_numa_warnings,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreTelemetrySample {
    pub core_id: u16,
    pub timestamp_us: u64,
    pub observed_freq_mhz: u32,
    pub nominal_base_mhz: u32,
    pub current_c_state: u8,
    pub core_parked: bool,
    pub package_temp_c: i16,
    pub throttle_flags: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ThrottleSeverity {
    Normal,
    Advisory,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MitigationAction {
    HoldCurrent,
    PinPowerPlanHighPerformance,
    DisableCoreParking,
    CapMaxCStateToC1,
    RaiseFreqFloor { target_mhz: u32 },
    MigrateToSiblingCore { from_core_id: u16, to_core_id: u16 },
    EmitThermalAlert { core_id: u16, temp_c: i16 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThrottleEvaluation {
    pub core_id: u16,
    pub freq_ratio_pct: u8,
    pub severity: ThrottleSeverity,
    pub actions: Vec<MitigationAction>,
    pub consecutive_breaches: u32,
    pub diagnostics: Vec<String>,
}

#[derive(Debug, Default)]
pub struct ThrottlingMonitor {
    consecutive_breaches: BTreeMap<u16, u32>,
    history: BTreeMap<u16, Vec<CoreTelemetrySample>>,
}

impl ThrottlingMonitor {
    pub fn new() -> Self {
        Self {
            consecutive_breaches: BTreeMap::new(),
            history: BTreeMap::new(),
        }
    }

    pub fn evaluate_sample(
        &mut self,
        topology: &TopologySnapshot,
        policy: &EnergyThrottlingPolicy,
        sample: CoreTelemetrySample,
    ) -> Result<ThrottleEvaluation, NumaAffinityError> {
        topology.validate()?;
        policy.validate()?;

        let current_core = topology.core(sample.core_id)?;
        if sample.nominal_base_mhz == 0 {
            return Err(NumaAffinityError::FrequencyTelemetryInvalid {
                core_id: sample.core_id,
                reason: String::from("标称基础频率不能为零"),
            });
        }

        let raw_ratio =
            (u64::from(sample.observed_freq_mhz) * 100) / u64::from(sample.nominal_base_mhz);
        let freq_ratio_pct = raw_ratio.min(100) as u8;

        let window = self.history.entry(sample.core_id).or_default();
        window.push(sample.clone());
        if window.len() > policy.throttle_window_samples {
            let overflow = window.len() - policy.throttle_window_samples;
            window.drain(0..overflow);
        }

        let mut actions = Vec::new();
        let mut diagnostics = Vec::new();
        let mut severity = ThrottleSeverity::Normal;

        if sample.core_parked && policy.disable_park_on_rt_cores {
            severity = ThrottleSeverity::Critical;
            actions.push(MitigationAction::DisableCoreParking);
            diagnostics.push(String::from("实时核心已被操作系统停泊，需立即解除核心停泊"));
        }

        if sample.current_c_state > policy.max_allowed_c_state {
            if severity < ThrottleSeverity::Warning {
                severity = ThrottleSeverity::Warning;
            }
            actions.push(MitigationAction::CapMaxCStateToC1);
            diagnostics.push(format!(
                "核心当前处于C{}深休眠态，超出允许上限C{}",
                sample.current_c_state, policy.max_allowed_c_state
            ));
        }

        if sample.throttle_flags & THROTTLE_FLAG_OS_EFFICIENCY_MODE != 0 {
            if severity < ThrottleSeverity::Warning {
                severity = ThrottleSeverity::Warning;
            }
            actions.push(MitigationAction::PinPowerPlanHighPerformance);
            diagnostics.push(String::from("检测到系统能效模式介入，需锁定高性能电源计划"));
        }

        let freq_breach = freq_ratio_pct < policy.min_freq_ratio_pct;
        if freq_breach {
            if severity < ThrottleSeverity::Warning {
                severity = ThrottleSeverity::Warning;
            }
            let target_mhz = current_core.base_freq_mhz;
            actions.push(MitigationAction::RaiseFreqFloor { target_mhz });
            diagnostics.push(format!(
                "核心频率占比降至 {freq_ratio_pct}%，低于下限阈值 {}%",
                policy.min_freq_ratio_pct
            ));
        }

        let thermal_flag = sample.throttle_flags & THROTTLE_FLAG_THERMAL != 0;
        let power_flag = sample.throttle_flags & THROTTLE_FLAG_POWER_LIMIT != 0;
        let current_flag = sample.throttle_flags & THROTTLE_FLAG_CURRENT_LIMIT != 0;

        if thermal_flag || current_core.thermal_headroom_c < policy.min_thermal_headroom_c {
            severity = ThrottleSeverity::Critical;
            actions.push(MitigationAction::EmitThermalAlert {
                core_id: sample.core_id,
                temp_c: sample.package_temp_c,
            });
            diagnostics.push(format!(
                "触发热限频告警，当前封装温度 {}°C",
                sample.package_temp_c
            ));
        }

        if power_flag || current_flag {
            if severity < ThrottleSeverity::Advisory {
                severity = ThrottleSeverity::Advisory;
            }
            diagnostics.push(String::from("检测到功耗或电流上限限制标志"));
        }

        let breached = freq_breach || sample.core_parked || thermal_flag;
        let count_entry = self.consecutive_breaches.entry(sample.core_id).or_insert(0);
        if breached {
            *count_entry = count_entry.saturating_add(1);
        } else {
            *count_entry = 0;
        }
        let consecutive_breaches = *count_entry;

        if consecutive_breaches >= policy.max_consecutive_throttle_windows
            && let Some(target) = Self::find_migration_target(topology, current_core)
        {
            severity = ThrottleSeverity::Critical;
            actions.push(MitigationAction::MigrateToSiblingCore {
                from_core_id: sample.core_id,
                to_core_id: target.core_id,
            });
            diagnostics.push(format!(
                "连续 {consecutive_breaches} 个窗口触发降频，建议迁移至同节点核心 {}",
                target.core_id
            ));
        }

        if actions.is_empty() {
            actions.push(MitigationAction::HoldCurrent);
        }

        Ok(ThrottleEvaluation {
            core_id: sample.core_id,
            freq_ratio_pct,
            severity,
            actions,
            consecutive_breaches,
            diagnostics,
        })
    }

    pub fn breach_count(&self, core_id: u16) -> u32 {
        match self.consecutive_breaches.get(&core_id) {
            Some(&count) => count,
            None => 0,
        }
    }

    pub fn reset_core(&mut self, core_id: u16) {
        self.consecutive_breaches.remove(&core_id);
        self.history.remove(&core_id);
    }

    fn find_migration_target<'a>(
        topology: &'a TopologySnapshot,
        current: &PhysicalCore,
    ) -> Option<&'a PhysicalCore> {
        let node = topology.nodes.get(&current.numa_node_id)?;
        node.cores
            .values()
            .filter(|candidate| {
                candidate.core_id != current.core_id
                    && candidate.core_class == CoreClass::Performance
                    && !current.smt_siblings.contains(&candidate.core_id)
            })
            .min_by_key(|candidate| {
                let l3_miss = u8::from(candidate.l3_domain_id != current.l3_domain_id);
                let not_isolated = u8::from(!candidate.isolated_os);
                (
                    l3_miss,
                    not_isolated,
                    candidate.thermal_headroom_c.saturating_neg(),
                    u32::MAX.saturating_sub(candidate.base_freq_mhz),
                    candidate.core_id,
                )
            })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioQuantumSpec {
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
}

impl AudioQuantumSpec {
    pub fn quantum_duration_us(&self) -> Result<u64, NumaAffinityError> {
        if self.sample_rate_hz == 0 || self.buffer_frames == 0 {
            return Err(NumaAffinityError::InvalidBufferConfig {
                sample_rate_hz: self.sample_rate_hz,
                buffer_frames: self.buffer_frames,
            });
        }
        Ok((u64::from(self.buffer_frames) * 1_000_000) / u64::from(self.sample_rate_hz))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditReport {
    pub total_threads: usize,
    pub pinned_rt_cores: usize,
    pub cross_numa_count: usize,
    pub smt_isolated_count: usize,
    pub estimated_worst_wakeup_penalty_us: u64,
    pub compliant: bool,
    pub findings: Vec<String>,
}

pub fn audit_plan(
    plan: &AffinityPlan,
    quantum: &AudioQuantumSpec,
    policy: &EnergyThrottlingPolicy,
) -> Result<AuditReport, NumaAffinityError> {
    policy.validate()?;
    let quantum_us = quantum.quantum_duration_us()?;
    let mut pinned_rt_cores = 0usize;
    let mut cross_numa_count = 0usize;
    let mut smt_isolated_count = 0usize;
    let mut findings = Vec::new();
    let mut worst_penalty_us = 0u64;

    for decision in plan.decisions.values() {
        if decision.exclusive {
            pinned_rt_cores += 1;
        }
        if decision.smt_sibling_reserved {
            smt_isolated_count += 1;
        }
        if decision.numa_distance_to_memory > LOCAL_NUMA_DISTANCE {
            cross_numa_count += 1;
            let penalty = u64::from(decision.numa_distance_to_memory - LOCAL_NUMA_DISTANCE) * 2;
            worst_penalty_us = worst_penalty_us.max(penalty);
            if decision.role == AudioThreadRole::RealtimeDriverCallback {
                findings.push(format!(
                    "实时驱动线程 {} 存在跨NUMA访问惩罚，估计增加 {penalty}us 尾延迟",
                    decision.thread_id
                ));
            }
        }
        if decision.role.requires_performance_core()
            && decision.core_class != CoreClass::Performance
        {
            findings.push(format!(
                "实时线程 {} 被分配到非性能大核（{}）",
                decision.thread_id,
                decision.core_class.label_zh()
            ));
        }
    }

    if worst_penalty_us * 4 >= quantum_us {
        findings.push(format!(
            "跨NUMA尾延迟惩罚 {worst_penalty_us}us 已达到音频量子周期 {quantum_us}us 的 25% 警戒线"
        ));
    }

    let compliant = findings.is_empty();
    Ok(AuditReport {
        total_threads: plan.decisions.len(),
        pinned_rt_cores,
        cross_numa_count,
        smt_isolated_count,
        estimated_worst_wakeup_penalty_us: worst_penalty_us,
        compliant,
        findings,
    })
}

pub fn flag_thermal_throttle() -> u32 {
    THROTTLE_FLAG_THERMAL
}

pub fn flag_power_limit_throttle() -> u32 {
    THROTTLE_FLAG_POWER_LIMIT
}

pub fn flag_current_limit_throttle() -> u32 {
    THROTTLE_FLAG_CURRENT_LIMIT
}

pub fn flag_os_efficiency_mode() -> u32 {
    THROTTLE_FLAG_OS_EFFICIENCY_MODE
}

#[cfg(test)]
mod tests;
