use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_SYSTEM_RT_PRIORITY: u8 = 95;
const MIN_SYSTEM_NICE: i8 = -15;
const MAX_SYSTEM_RTTIME_US: u64 = 200_000;
const MIN_QUANTUM_FRAMES: u32 = 16;
const MAX_QUANTUM_FRAMES: u32 = 8_192;
const DEFAULT_DELAY_SUSPEND_MS: u32 = 5_000;
const DEFAULT_PREWARM_LEAD_US: u32 = 1_500;
const DEFAULT_KEEPALIVE_TICK_US: u32 = 250_000;
const DEFAULT_MAX_PRO_AUDIO_STREAMS: usize = 32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MediaRole {
    Production,
    Communication,
    Game,
    Music,
    Movie,
    Accessibility,
    Notification,
    Test,
}

impl MediaRole {
    pub fn as_pipewire_name(self) -> &'static str {
        match self {
            Self::Production => "Production",
            Self::Communication => "Communication",
            Self::Game => "Game",
            Self::Music => "Music",
            Self::Movie => "Movie",
            Self::Accessibility => "Accessibility",
            Self::Notification => "Notification",
            Self::Test => "Test",
        }
    }

    pub fn base_driver_priority(self) -> u16 {
        match self {
            Self::Production => 2_000,
            Self::Communication => 1_600,
            Self::Game => 1_300,
            Self::Accessibility => 1_200,
            Self::Movie => 900,
            Self::Music => 850,
            Self::Test => 700,
            Self::Notification => 400,
        }
    }

    pub fn base_session_priority(self) -> u16 {
        match self {
            Self::Production => 2_500,
            Self::Communication => 2_000,
            Self::Accessibility => 1_800,
            Self::Game => 1_500,
            Self::Movie => 1_000,
            Self::Music => 950,
            Self::Test => 800,
            Self::Notification => 500,
        }
    }

    pub fn default_rt_tier(self) -> RtPriorityTier {
        match self {
            Self::Production => RtPriorityTier::ProAudioRt,
            Self::Communication => RtPriorityTier::SoftRt,
            Self::Game => RtPriorityTier::SoftRt,
            Self::Accessibility => RtPriorityTier::Interactive,
            Self::Movie => RtPriorityTier::Interactive,
            Self::Music => RtPriorityTier::Normal,
            Self::Test => RtPriorityTier::Normal,
            Self::Notification => RtPriorityTier::Idle,
        }
    }

    pub fn default_suspend_mode(self) -> SuspendGuardMode {
        match self {
            Self::Production => SuspendGuardMode::KeepAliveNoSuspend,
            Self::Communication => SuspendGuardMode::PrewarmWakeup {
                lead_us: DEFAULT_PREWARM_LEAD_US,
            },
            Self::Game => SuspendGuardMode::PrewarmWakeup {
                lead_us: DEFAULT_PREWARM_LEAD_US,
            },
            Self::Accessibility => SuspendGuardMode::DelayIdleSuspend {
                hold_ms: DEFAULT_DELAY_SUSPEND_MS,
            },
            Self::Movie => SuspendGuardMode::DelayIdleSuspend {
                hold_ms: DEFAULT_DELAY_SUSPEND_MS,
            },
            Self::Music => SuspendGuardMode::DelayIdleSuspend {
                hold_ms: DEFAULT_DELAY_SUSPEND_MS,
            },
            Self::Test => SuspendGuardMode::AllowIdleSuspend,
            Self::Notification => SuspendGuardMode::AllowIdleSuspend,
        }
    }

    pub fn forbids_idle_suspend_by_default(self) -> bool {
        matches!(self, Self::Production)
    }

    pub fn can_preempt_clock_driver(self) -> bool {
        matches!(self, Self::Production | Self::Communication)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RtPriorityTier {
    Idle,
    Normal,
    Interactive,
    SoftRt,
    ProAudioRt,
}

impl RtPriorityTier {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Normal => "normal",
            Self::Interactive => "interactive",
            Self::SoftRt => "soft-rt",
            Self::ProAudioRt => "pro-audio-rt",
        }
    }

    pub fn default_rt_priority(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Normal => 20,
            Self::Interactive => 45,
            Self::SoftRt => 70,
            Self::ProAudioRt => 88,
        }
    }

    pub fn default_nice(self) -> i8 {
        match self {
            Self::Idle => 5,
            Self::Normal => 0,
            Self::Interactive => -5,
            Self::SoftRt => -11,
            Self::ProAudioRt => -15,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SuspendGuardMode {
    AllowIdleSuspend,
    DelayIdleSuspend { hold_ms: u32 },
    KeepAliveNoSuspend,
    PrewarmWakeup { lead_us: u32 },
}

impl SuspendGuardMode {
    pub fn suspend_on_idle(self) -> bool {
        !matches!(self, Self::KeepAliveNoSuspend)
    }

    pub fn timeout_seconds(self) -> u32 {
        match self {
            Self::AllowIdleSuspend => 1,
            Self::DelayIdleSuspend { hold_ms } => hold_ms.div_ceil(1_000).max(1),
            Self::KeepAliveNoSuspend => 0,
            Self::PrewarmWakeup { .. } => 3,
        }
    }

    pub fn wakeup_margin_us(self) -> u32 {
        match self {
            Self::AllowIdleSuspend => 8_000,
            Self::DelayIdleSuspend { .. } => 4_000,
            Self::KeepAliveNoSuspend => 250,
            Self::PrewarmWakeup { lead_us } => lead_us,
        }
    }

    pub fn mode_code(self) -> &'static str {
        match self {
            Self::AllowIdleSuspend => "allow-idle-suspend",
            Self::DelayIdleSuspend { .. } => "delay-idle-suspend",
            Self::KeepAliveNoSuspend => "keep-alive-no-suspend",
            Self::PrewarmWakeup { .. } => "prewarm-wakeup",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantumRange {
    pub min_quantum: u32,
    pub preferred_quantum: u32,
    pub max_quantum: u32,
    pub sample_rate_hz: u32,
}

impl QuantumRange {
    pub fn new(
        min_quantum: u32,
        preferred_quantum: u32,
        max_quantum: u32,
        sample_rate_hz: u32,
    ) -> Result<Self, PipeWireRoleError> {
        let range = Self {
            min_quantum,
            preferred_quantum,
            max_quantum,
            sample_rate_hz,
        };
        range.validate()?;
        Ok(range)
    }

    pub fn validate(&self) -> Result<(), PipeWireRoleError> {
        if self.sample_rate_hz == 0 || self.sample_rate_hz > 384_000 {
            return Err(PipeWireRoleError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.min_quantum < MIN_QUANTUM_FRAMES || self.max_quantum > MAX_QUANTUM_FRAMES {
            return Err(PipeWireRoleError::QuantumOutOfBounds(
                if self.min_quantum < MIN_QUANTUM_FRAMES {
                    self.min_quantum
                } else {
                    self.max_quantum
                },
            ));
        }
        if self.min_quantum == 0
            || self.preferred_quantum < self.min_quantum
            || self.preferred_quantum > self.max_quantum
        {
            return Err(PipeWireRoleError::InvalidQuantumRange {
                min: self.min_quantum,
                preferred: self.preferred_quantum,
                max: self.max_quantum,
            });
        }
        Ok(())
    }

    pub fn latency_us(&self, quantum: u32) -> u64 {
        let numerator = u64::from(quantum).saturating_mul(1_000_000);
        numerator / u64::from(self.sample_rate_hz)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtPolicyLimits {
    pub max_rt_priority: u8,
    pub min_nice: i8,
    pub max_rttime_us: u64,
    pub max_pro_audio_streams: usize,
    pub allow_non_production_preempt: bool,
}

impl Default for RtPolicyLimits {
    fn default() -> Self {
        Self {
            max_rt_priority: MAX_SYSTEM_RT_PRIORITY,
            min_nice: MIN_SYSTEM_NICE,
            max_rttime_us: MAX_SYSTEM_RTTIME_US,
            max_pro_audio_streams: DEFAULT_MAX_PRO_AUDIO_STREAMS,
            allow_non_production_preempt: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtPriorityRequest {
    pub requested_priority: u8,
    pub requested_nice: i8,
    pub rttime_us_limit: u64,
    pub requested_tier: RtPriorityTier,
    pub request_clock_driver: bool,
}

impl RtPriorityRequest {
    pub fn for_role(role: MediaRole) -> Self {
        let tier = role.default_rt_tier();
        Self {
            requested_priority: tier.default_rt_priority(),
            requested_nice: tier.default_nice(),
            rttime_us_limit: MAX_SYSTEM_RTTIME_US,
            requested_tier: tier,
            request_clock_driver: role.can_preempt_clock_driver(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNodeSpec {
    pub node_id: String,
    pub display_name: String,
    pub role: MediaRole,
    pub is_capture: bool,
    pub is_active: bool,
    pub is_locked_quantum: bool,
    pub quantum_range: QuantumRange,
    pub rt_request: RtPriorityRequest,
    pub suspend_mode: SuspendGuardMode,
    pub session_epoch: u64,
    pub upstream_dependencies: BTreeSet<String>,
}

impl GraphNodeSpec {
    pub fn validate(&self, limits: &RtPolicyLimits) -> Result<(), PipeWireRoleError> {
        if self.node_id.trim().is_empty() {
            return Err(PipeWireRoleError::EmptyNodeId);
        }
        if self.display_name.trim().is_empty() {
            return Err(PipeWireRoleError::EmptyDisplayName);
        }
        self.quantum_range.validate()?;
        if self.rt_request.requested_priority > limits.max_rt_priority {
            return Err(PipeWireRoleError::InvalidRtPriority {
                requested: self.rt_request.requested_priority,
                max_allowed: limits.max_rt_priority,
            });
        }
        if self.rt_request.requested_nice < limits.min_nice || self.rt_request.requested_nice > 19 {
            return Err(PipeWireRoleError::InvalidNiceValue {
                requested: self.rt_request.requested_nice,
                min_allowed: limits.min_nice,
            });
        }
        if self.rt_request.rttime_us_limit == 0
            || self.rt_request.rttime_us_limit > limits.max_rttime_us
        {
            return Err(PipeWireRoleError::InvalidRtTimeLimit {
                requested_us: self.rt_request.rttime_us_limit,
                max_allowed_us: limits.max_rttime_us,
            });
        }
        if self.rt_request.request_clock_driver
            && !self.role.can_preempt_clock_driver()
            && !limits.allow_non_production_preempt
        {
            return Err(PipeWireRoleError::DriverPreemptionDenied(
                self.node_id.clone(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NodeNegotiationOutcome {
    pub node_id: String,
    pub role: MediaRole,
    pub effective_tier: RtPriorityTier,
    pub effective_rt_priority: u8,
    pub effective_nice: i8,
    pub effective_rttime_us: u64,
    pub effective_driver_priority: u16,
    pub effective_session_priority: u16,
    pub effective_quantum: u32,
    pub suspend_guard: SuspendGuardMode,
    pub suspend_timeout_secs: u32,
    pub wakeup_margin_us: u32,
    pub keepalive_tick_us: u32,
    pub clock_resync_required: bool,
    pub fallback_triggered: bool,
    pub can_drive_clock: bool,
    pub notices: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WakeupScheduleEntry {
    pub rank: usize,
    pub node_id: String,
    pub role: MediaRole,
    pub driver_priority: u16,
    pub rt_priority: u8,
    pub wakeup_margin_us: u32,
    pub suspend_guard: SuspendGuardMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PriorityInversionNotice {
    pub high_node_id: String,
    pub high_role: MediaRole,
    pub low_dependency_id: String,
    pub low_role: MediaRole,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphNegotiationSummary {
    pub node_count: usize,
    pub active_node_count: usize,
    pub pro_audio_count: usize,
    pub power_save_mode: bool,
    pub selected_clock_driver: Option<String>,
    pub graph_quantum: Option<u32>,
    pub outcomes: BTreeMap<String, NodeNegotiationOutcome>,
    pub wakeup_schedule: Vec<WakeupScheduleEntry>,
    pub inversions: Vec<PriorityInversionNotice>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PipeWireRoleError {
    EmptyNodeId,
    EmptyDisplayName,
    InvalidSampleRate(u32),
    InvalidQuantumRange {
        min: u32,
        preferred: u32,
        max: u32,
    },
    QuantumOutOfBounds(u32),
    InvalidRtPriority {
        requested: u8,
        max_allowed: u8,
    },
    InvalidNiceValue {
        requested: i8,
        min_allowed: i8,
    },
    InvalidRtTimeLimit {
        requested_us: u64,
        max_allowed_us: u64,
    },
    NodeAlreadyExists(String),
    NodeNotFound(String),
    ProAudioQuotaExceeded {
        current: usize,
        limit: usize,
    },
    EmptyGraph,
    DriverPreemptionDenied(String),
    SuspendConflict {
        node_id: String,
        dependency_id: String,
    },
}

impl fmt::Display for PipeWireRoleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyNodeId => write!(f, "节点标识不能为空"),
            Self::EmptyDisplayName => write!(f, "节点显示名称不能为空"),
            Self::InvalidSampleRate(sr) => {
                write!(f, "采样率超出合法范围（1..=384000 Hz）：{sr}")
            }
            Self::InvalidQuantumRange {
                min,
                preferred,
                max,
            } => write!(
                f,
                "量子缓冲区间非法：最小 {min}，偏好 {preferred}，最大 {max}"
            ),
            Self::QuantumOutOfBounds(q) => {
                write!(
                    f,
                    "量子缓冲帧数超出系统界限（{MIN_QUANTUM_FRAMES}..={MAX_QUANTUM_FRAMES}）：{q}"
                )
            }
            Self::InvalidRtPriority {
                requested,
                max_allowed,
            } => write!(
                f,
                "实时优先级请求超出策略上限：请求 {requested}，上限 {max_allowed}"
            ),
            Self::InvalidNiceValue {
                requested,
                min_allowed,
            } => write!(f, "Nice 值超出允许范围（{min_allowed}..=19）：{requested}"),
            Self::InvalidRtTimeLimit {
                requested_us,
                max_allowed_us,
            } => write!(
                f,
                "RTTime 限制非法：请求 {requested_us} 微秒，上限 {max_allowed_us} 微秒"
            ),
            Self::NodeAlreadyExists(id) => write!(f, "节点已存在于拓扑中：{id}"),
            Self::NodeNotFound(id) => write!(f, "未在拓扑中找到指定节点：{id}"),
            Self::ProAudioQuotaExceeded { current, limit } => {
                write!(f, "专业音频实时流数量超限：当前 {current}，配额 {limit}")
            }
            Self::EmptyGraph => write!(f, "PipeWire 协商图为空，无法执行调度协商"),
            Self::DriverPreemptionDenied(id) => {
                write!(f, "非实时核心角色禁止抢占时钟驱动：{id}")
            }
            Self::SuspendConflict {
                node_id,
                dependency_id,
            } => write!(
                f,
                "节点 {node_id} 禁止休眠，但上游依赖节点 {dependency_id} 允许空闲挂起"
            ),
        }
    }
}

impl std::error::Error for PipeWireRoleError {}

#[derive(Debug, Clone)]
pub struct GraphCoordinator {
    limits: RtPolicyLimits,
    power_save_mode: bool,
    nodes: BTreeMap<String, GraphNodeSpec>,
}

impl GraphCoordinator {
    pub fn new(limits: RtPolicyLimits) -> Self {
        Self {
            limits,
            power_save_mode: false,
            nodes: BTreeMap::new(),
        }
    }

    pub fn with_default_limits() -> Self {
        Self::new(RtPolicyLimits::default())
    }

    pub fn limits(&self) -> &RtPolicyLimits {
        &self.limits
    }

    pub fn power_save_mode(&self) -> bool {
        self.power_save_mode
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn get_node(&self, node_id: &str) -> Option<&GraphNodeSpec> {
        self.nodes.get(node_id)
    }

    pub fn register_node(
        &mut self,
        spec: GraphNodeSpec,
    ) -> Result<NodeNegotiationOutcome, PipeWireRoleError> {
        spec.validate(&self.limits)?;
        if self.nodes.contains_key(&spec.node_id) {
            return Err(PipeWireRoleError::NodeAlreadyExists(spec.node_id));
        }
        if spec.role == MediaRole::Production {
            let current = self.count_pro_audio_streams();
            if current >= self.limits.max_pro_audio_streams {
                return Err(PipeWireRoleError::ProAudioQuotaExceeded {
                    current,
                    limit: self.limits.max_pro_audio_streams,
                });
            }
        }
        let outcome = self.negotiate_single_node(&spec);
        self.nodes.insert(spec.node_id.clone(), spec);
        Ok(outcome)
    }

    pub fn remove_node(&mut self, node_id: &str) -> Result<GraphNodeSpec, PipeWireRoleError> {
        self.nodes
            .remove(node_id)
            .ok_or_else(|| PipeWireRoleError::NodeNotFound(node_id.to_string()))
    }

    pub fn update_power_save_mode(
        &mut self,
        enabled: bool,
    ) -> Result<GraphNegotiationSummary, PipeWireRoleError> {
        self.power_save_mode = enabled;
        self.negotiate_graph()
    }

    pub fn resolve_clock_driver(&self) -> Option<String> {
        let mut best: Option<(u16, u8, &str)> = None;
        for spec in self.nodes.values() {
            if !spec.is_active {
                continue;
            }
            let outcome = self.negotiate_single_node(spec);
            if !outcome.can_drive_clock {
                continue;
            }
            let key = (
                outcome.effective_driver_priority,
                outcome.effective_rt_priority,
            );
            match best {
                None => best = Some((key.0, key.1, spec.node_id.as_str())),
                Some((best_drv, best_rt, best_id)) => {
                    if key.0 > best_drv
                        || (key.0 == best_drv && key.1 > best_rt)
                        || (key.0 == best_drv
                            && key.1 == best_rt
                            && spec.node_id.as_str() < best_id)
                    {
                        best = Some((key.0, key.1, spec.node_id.as_str()));
                    }
                }
            }
        }
        best.map(|(_, _, id)| id.to_string())
    }

    pub fn negotiate_graph(&self) -> Result<GraphNegotiationSummary, PipeWireRoleError> {
        if self.nodes.is_empty() {
            return Err(PipeWireRoleError::EmptyGraph);
        }
        let mut outcomes = BTreeMap::new();
        let mut active_node_count = 0usize;
        let mut pro_audio_count = 0usize;
        let mut graph_quantum: Option<u32> = None;

        for (node_id, spec) in &self.nodes {
            if spec.is_active {
                active_node_count += 1;
            }
            if spec.role == MediaRole::Production {
                pro_audio_count += 1;
            }
            let outcome = self.negotiate_single_node(spec);
            if spec.is_active {
                graph_quantum = match graph_quantum {
                    None => Some(outcome.effective_quantum),
                    Some(cur) => Some(cur.min(outcome.effective_quantum)),
                };
            }
            outcomes.insert(node_id.clone(), outcome);
        }

        let selected_clock_driver = self.resolve_clock_driver();
        let wakeup_schedule = self.build_wakeup_schedule_from_outcomes(&outcomes);
        let inversions = self.detect_priority_inversions();

        Ok(GraphNegotiationSummary {
            node_count: self.nodes.len(),
            active_node_count,
            pro_audio_count,
            power_save_mode: self.power_save_mode,
            selected_clock_driver,
            graph_quantum,
            outcomes,
            wakeup_schedule,
            inversions,
        })
    }

    pub fn detect_priority_inversions(&self) -> Vec<PriorityInversionNotice> {
        let mut notices = Vec::new();
        for spec in self.nodes.values() {
            if !spec.is_active {
                continue;
            }
            let high_outcome = self.negotiate_single_node(spec);
            if high_outcome.suspend_guard.suspend_on_idle() {
                continue;
            }
            for dep_id in &spec.upstream_dependencies {
                if let Some(dep_spec) = self.nodes.get(dep_id) {
                    let dep_outcome = self.negotiate_single_node(dep_spec);
                    if dep_outcome.suspend_guard.suspend_on_idle() {
                        notices.push(PriorityInversionNotice {
                            high_node_id: spec.node_id.clone(),
                            high_role: spec.role,
                            low_dependency_id: dep_spec.node_id.clone(),
                            low_role: dep_spec.role,
                            reason: format!(
                                "节点 {}（{}）禁止休眠，但上游依赖 {}（{}）允许空闲挂起",
                                spec.node_id,
                                spec.role.as_pipewire_name(),
                                dep_spec.node_id,
                                dep_spec.role.as_pipewire_name()
                            ),
                        });
                    }
                }
            }
        }
        notices
    }

    pub fn verify_no_suspend_conflict(&self) -> Result<(), PipeWireRoleError> {
        if let Some(first) = self.detect_priority_inversions().into_iter().next() {
            return Err(PipeWireRoleError::SuspendConflict {
                node_id: first.high_node_id,
                dependency_id: first.low_dependency_id,
            });
        }
        Ok(())
    }

    pub fn export_pipewire_properties(
        &self,
        node_id: &str,
    ) -> Result<BTreeMap<String, String>, PipeWireRoleError> {
        let spec = self
            .nodes
            .get(node_id)
            .ok_or_else(|| PipeWireRoleError::NodeNotFound(node_id.to_string()))?;
        let outcome = self.negotiate_single_node(spec);

        let mut props = BTreeMap::new();
        props.insert("node.name".to_string(), spec.node_id.clone());
        props.insert("node.description".to_string(), spec.display_name.clone());
        props.insert(
            "media.role".to_string(),
            spec.role.as_pipewire_name().to_string(),
        );
        props.insert(
            "node.suspend-on-idle".to_string(),
            if outcome.suspend_guard.suspend_on_idle() {
                "true".to_string()
            } else {
                "false".to_string()
            },
        );
        props.insert(
            "session.suspend-timeout-seconds".to_string(),
            outcome.suspend_timeout_secs.to_string(),
        );
        props.insert(
            "node.latency".to_string(),
            format!(
                "{}/{}",
                outcome.effective_quantum, spec.quantum_range.sample_rate_hz
            ),
        );
        props.insert(
            "node.force-quantum".to_string(),
            if spec.is_locked_quantum {
                outcome.effective_quantum.to_string()
            } else {
                "0".to_string()
            },
        );
        props.insert(
            "priority.driver".to_string(),
            outcome.effective_driver_priority.to_string(),
        );
        props.insert(
            "priority.session".to_string(),
            outcome.effective_session_priority.to_string(),
        );
        props.insert(
            "rt.prio".to_string(),
            outcome.effective_rt_priority.to_string(),
        );
        props.insert(
            "rt.time.hard".to_string(),
            outcome.effective_rttime_us.to_string(),
        );
        props.insert(
            "unbound.suspend.mode".to_string(),
            outcome.suspend_guard.mode_code().to_string(),
        );
        props.insert(
            "unbound.rt.tier".to_string(),
            outcome.effective_tier.label().to_string(),
        );
        Ok(props)
    }

    fn count_pro_audio_streams(&self) -> usize {
        self.nodes
            .values()
            .filter(|n| n.role == MediaRole::Production)
            .count()
    }

    fn negotiate_single_node(&self, spec: &GraphNodeSpec) -> NodeNegotiationOutcome {
        let mut notices = Vec::new();
        let mut fallback_triggered = false;

        let effective_tier = spec.rt_request.requested_tier;
        let effective_rt_priority = spec
            .rt_request
            .requested_priority
            .min(self.limits.max_rt_priority);
        let effective_nice = spec.rt_request.requested_nice.max(self.limits.min_nice);
        let effective_rttime_us = spec
            .rt_request
            .rttime_us_limit
            .min(self.limits.max_rttime_us);

        let mut suspend_guard = spec.suspend_mode;
        if spec.role.forbids_idle_suspend_by_default() && suspend_guard.suspend_on_idle() {
            suspend_guard = SuspendGuardMode::KeepAliveNoSuspend;
            fallback_triggered = true;
            notices.push("专业制作角色默认禁止空闲休眠，已自动提升为保活模式".to_string());
        } else if self.power_save_mode && spec.role != MediaRole::Production {
            match suspend_guard {
                SuspendGuardMode::KeepAliveNoSuspend => {
                    suspend_guard = SuspendGuardMode::PrewarmWakeup {
                        lead_us: DEFAULT_PREWARM_LEAD_US,
                    };
                    fallback_triggered = true;
                    notices.push("省电模式下非专业制作节点已降级为预热唤醒策略".to_string());
                }
                SuspendGuardMode::PrewarmWakeup { .. } => {
                    suspend_guard = SuspendGuardMode::DelayIdleSuspend {
                        hold_ms: DEFAULT_DELAY_SUSPEND_MS,
                    };
                    fallback_triggered = true;
                    notices.push("省电模式下预热唤醒节点已放宽为延迟挂起".to_string());
                }
                SuspendGuardMode::DelayIdleSuspend { .. } | SuspendGuardMode::AllowIdleSuspend => {}
            }
        }

        let effective_quantum = if self.power_save_mode && !spec.is_locked_quantum {
            let raised = spec
                .quantum_range
                .preferred_quantum
                .saturating_mul(2)
                .min(spec.quantum_range.max_quantum);
            if raised != spec.quantum_range.preferred_quantum {
                fallback_triggered = true;
                notices.push("省电模式下未锁定节点已自动放大缓冲帧数以降低唤醒频率".to_string());
            }
            raised
        } else {
            spec.quantum_range.preferred_quantum
        };

        let capture_bonus = if spec.is_capture { 100 } else { 0 };
        let effective_driver_priority = spec
            .role
            .base_driver_priority()
            .saturating_add(capture_bonus);
        let effective_session_priority = spec
            .role
            .base_session_priority()
            .saturating_add(capture_bonus);

        let clock_resync_required = spec.is_active && spec.is_locked_quantum;
        let can_drive_clock = spec.rt_request.request_clock_driver
            && (spec.role.can_preempt_clock_driver() || self.limits.allow_non_production_preempt);

        let keepalive_tick_us = match suspend_guard {
            SuspendGuardMode::KeepAliveNoSuspend => DEFAULT_KEEPALIVE_TICK_US,
            SuspendGuardMode::PrewarmWakeup { lead_us } => lead_us.saturating_mul(4),
            SuspendGuardMode::DelayIdleSuspend { hold_ms } => hold_ms.saturating_mul(1_000),
            SuspendGuardMode::AllowIdleSuspend => 0,
        };

        NodeNegotiationOutcome {
            node_id: spec.node_id.clone(),
            role: spec.role,
            effective_tier,
            effective_rt_priority,
            effective_nice,
            effective_rttime_us,
            effective_driver_priority,
            effective_session_priority,
            effective_quantum,
            suspend_guard,
            suspend_timeout_secs: suspend_guard.timeout_seconds(),
            wakeup_margin_us: suspend_guard.wakeup_margin_us(),
            keepalive_tick_us,
            clock_resync_required,
            fallback_triggered,
            can_drive_clock,
            notices,
        }
    }

    fn build_wakeup_schedule_from_outcomes(
        &self,
        outcomes: &BTreeMap<String, NodeNegotiationOutcome>,
    ) -> Vec<WakeupScheduleEntry> {
        let mut entries: Vec<WakeupScheduleEntry> = outcomes
            .values()
            .map(|o| WakeupScheduleEntry {
                rank: 0,
                node_id: o.node_id.clone(),
                role: o.role,
                driver_priority: o.effective_driver_priority,
                rt_priority: o.effective_rt_priority,
                wakeup_margin_us: o.wakeup_margin_us,
                suspend_guard: o.suspend_guard,
            })
            .collect();

        entries.sort_by(|a, b| {
            b.driver_priority
                .cmp(&a.driver_priority)
                .then_with(|| b.rt_priority.cmp(&a.rt_priority))
                .then_with(|| a.node_id.cmp(&b.node_id))
        });

        for (idx, item) in entries.iter_mut().enumerate() {
            item.rank = idx + 1;
        }
        entries
    }
}

#[cfg(test)]
mod tests;
