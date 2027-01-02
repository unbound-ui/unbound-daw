use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_POSIX_RT_PRIORITY: u8 = 99;
const MIN_POSIX_RT_PRIORITY: u8 = 1;
const MIN_NICE_LEVEL: i8 = -20;
const MAX_NICE_LEVEL: i8 = 19;
const DEFAULT_RTTIME_USEC_MAX: u64 = 200_000;
const DEFAULT_RTKIT_MAX_PRIORITY: u8 = 88;
const DEFAULT_RTKIT_MIN_NICE: i8 = -15;
const DEFAULT_FALLBACK_NICE: i8 = -10;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RealtimePlatform {
    LinuxRtKit,
    LinuxPosixFifo,
    MacOsTimeConstraint,
    WindowsMmcss,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RealtimeThreadRole {
    AudioCallback,
    DspWorker,
    MidiInput,
    DiskStreaming,
    MeteringUiBridge,
}

impl RealtimeThreadRole {
    pub fn rank(&self) -> u8 {
        match self {
            Self::AudioCallback => 5,
            Self::DspWorker => 4,
            Self::MidiInput => 3,
            Self::DiskStreaming => 2,
            Self::MeteringUiBridge => 1,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::AudioCallback => "音频回调线程",
            Self::DspWorker => "DSP 工作线程",
            Self::MidiInput => "MIDI 输入线程",
            Self::DiskStreaming => "磁盘流式读取线程",
            Self::MeteringUiBridge => "电平表与界面桥接线程",
        }
    }

    pub fn is_hard_realtime(&self) -> bool {
        matches!(
            self,
            Self::AudioCallback | Self::DspWorker | Self::MidiInput
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtPriorityPolicy {
    pub policy_id: String,
    pub platform: RealtimePlatform,
    pub role_priorities: BTreeMap<RealtimeThreadRole, u8>,
    pub rtkit_max_realtime_priority: u8,
    pub rtkit_rttime_usec_max: u64,
    pub rtkit_min_nice_level: i8,
    pub fallback_to_high_nice: bool,
    pub fallback_nice_level: i8,
    pub require_memory_lock: bool,
    pub deny_roles: BTreeSet<RealtimeThreadRole>,
}

impl RtPriorityPolicy {
    pub fn default_for_platform(platform: RealtimePlatform) -> Self {
        let mut role_priorities = BTreeMap::new();
        role_priorities.insert(RealtimeThreadRole::AudioCallback, 85);
        role_priorities.insert(RealtimeThreadRole::DspWorker, 75);
        role_priorities.insert(RealtimeThreadRole::MidiInput, 70);
        role_priorities.insert(RealtimeThreadRole::DiskStreaming, 45);
        role_priorities.insert(RealtimeThreadRole::MeteringUiBridge, 20);

        let rtkit_max_realtime_priority = match platform {
            RealtimePlatform::LinuxRtKit => DEFAULT_RTKIT_MAX_PRIORITY,
            RealtimePlatform::LinuxPosixFifo => MAX_POSIX_RT_PRIORITY,
            RealtimePlatform::MacOsTimeConstraint => 95,
            RealtimePlatform::WindowsMmcss => 90,
            RealtimePlatform::Unsupported => 0,
        };

        Self {
            policy_id: "default-daw-rt-policy".to_string(),
            platform,
            role_priorities,
            rtkit_max_realtime_priority,
            rtkit_rttime_usec_max: DEFAULT_RTTIME_USEC_MAX,
            rtkit_min_nice_level: DEFAULT_RTKIT_MIN_NICE,
            fallback_to_high_nice: true,
            fallback_nice_level: DEFAULT_FALLBACK_NICE,
            require_memory_lock: matches!(
                platform,
                RealtimePlatform::LinuxRtKit | RealtimePlatform::LinuxPosixFifo
            ),
            deny_roles: BTreeSet::new(),
        }
    }

    pub fn validate(&self) -> Result<(), RtPolicyError> {
        if self.policy_id.trim().is_empty() {
            return Err(RtPolicyError::EmptyPolicyId);
        }

        if self.platform != RealtimePlatform::Unsupported
            && (self.rtkit_max_realtime_priority < MIN_POSIX_RT_PRIORITY
                || self.rtkit_max_realtime_priority > MAX_POSIX_RT_PRIORITY)
        {
            return Err(RtPolicyError::InvalidPriorityRange {
                requested: self.rtkit_max_realtime_priority,
                max_allowed: MAX_POSIX_RT_PRIORITY,
            });
        }

        if self.rtkit_rttime_usec_max == 0 {
            return Err(RtPolicyError::InvalidRttimeLimit {
                requested_usec: 0,
                max_allowed_usec: DEFAULT_RTTIME_USEC_MAX,
            });
        }

        if !is_valid_nice_level(self.rtkit_min_nice_level) {
            return Err(RtPolicyError::InvalidNiceLevel {
                level: self.rtkit_min_nice_level,
            });
        }

        if !is_valid_nice_level(self.fallback_nice_level) {
            return Err(RtPolicyError::InvalidNiceLevel {
                level: self.fallback_nice_level,
            });
        }

        for (role, priority) in &self.role_priorities {
            if *priority < MIN_POSIX_RT_PRIORITY || *priority > MAX_POSIX_RT_PRIORITY {
                return Err(RtPolicyError::InvalidPriorityRange {
                    requested: *priority,
                    max_allowed: MAX_POSIX_RT_PRIORITY,
                });
            }
            if self.deny_roles.contains(role) && role.is_hard_realtime() {
                return Err(RtPolicyError::RoleDenied { role: *role });
            }
        }

        let ordered_roles = [
            RealtimeThreadRole::AudioCallback,
            RealtimeThreadRole::DspWorker,
            RealtimeThreadRole::MidiInput,
            RealtimeThreadRole::DiskStreaming,
            RealtimeThreadRole::MeteringUiBridge,
        ];

        let mut prev: Option<(RealtimeThreadRole, u8)> = None;
        for role in ordered_roles {
            if let Some(priority) = self.role_priorities.get(&role).copied() {
                if let Some((higher_role, higher_priority)) = prev
                    && priority > higher_priority
                {
                    return Err(RtPolicyError::PriorityOrderViolation {
                        higher_role,
                        higher_priority,
                        lower_role: role,
                        lower_priority: priority,
                    });
                }
                prev = Some((role, priority));
            }
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RtKitCapabilities {
    pub daemon_available: bool,
    pub max_realtime_priority: u8,
    pub min_nice_level: i8,
    pub rttime_usec_max: u64,
    pub can_mlock: bool,
}

impl RtKitCapabilities {
    pub fn standard_linux() -> Self {
        Self {
            daemon_available: true,
            max_realtime_priority: DEFAULT_RTKIT_MAX_PRIORITY,
            min_nice_level: DEFAULT_RTKIT_MIN_NICE,
            rttime_usec_max: DEFAULT_RTTIME_USEC_MAX,
            can_mlock: true,
        }
    }

    pub fn unavailable() -> Self {
        Self {
            daemon_available: false,
            max_realtime_priority: 0,
            min_nice_level: 0,
            rttime_usec_max: 0,
            can_mlock: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtThreadRequest {
    pub thread_name: String,
    pub role: RealtimeThreadRole,
    pub requested_priority: u8,
    pub requested_rttime_usec: u64,
    pub require_realtime: bool,
    pub period_ns: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RtGrantMode {
    RtKitRealtime,
    NativeRealtime,
    HighPriorityNice,
    StandardBestEffort,
    Rejected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtGrantDecision {
    pub thread_name: String,
    pub role: RealtimeThreadRole,
    pub mode: RtGrantMode,
    pub effective_priority: u8,
    pub effective_nice: i8,
    pub effective_rttime_usec: u64,
    pub memory_locked: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RtPolicyAuditEntry {
    pub thread_name: String,
    pub role: RealtimeThreadRole,
    pub mode: RtGrantMode,
    pub effective_priority: u8,
    pub effective_nice: i8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RtPolicyError {
    EmptyPolicyId,
    EmptyThreadName,
    InvalidPriorityRange {
        requested: u8,
        max_allowed: u8,
    },
    InvalidRttimeLimit {
        requested_usec: u64,
        max_allowed_usec: u64,
    },
    InvalidNiceLevel {
        level: i8,
    },
    InvalidPeriod {
        period_ns: u64,
    },
    RoleDenied {
        role: RealtimeThreadRole,
    },
    PriorityOrderViolation {
        higher_role: RealtimeThreadRole,
        higher_priority: u8,
        lower_role: RealtimeThreadRole,
        lower_priority: u8,
    },
    RealtimeRequiredButUnavailable {
        thread_name: String,
    },
    MemoryLockRequiredButUnavailable {
        thread_name: String,
    },
}

impl fmt::Display for RtPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyPolicyId => write!(f, "策略标识不能为空"),
            Self::EmptyThreadName => write!(f, "线程名称不能为空"),
            Self::InvalidPriorityRange {
                requested,
                max_allowed,
            } => write!(
                f,
                "实时优先级超出允许范围：请求 {}，允许上限 {}",
                requested, max_allowed
            ),
            Self::InvalidRttimeLimit {
                requested_usec,
                max_allowed_usec,
            } => write!(
                f,
                "RTKit 实时时间片限制无效：请求 {} 微秒，允许上限 {} 微秒",
                requested_usec, max_allowed_usec
            ),
            Self::InvalidNiceLevel { level } => {
                write!(f, "Nice 优先级数值无效：{}，有效范围为 -20 至 19", level)
            }
            Self::InvalidPeriod { period_ns } => {
                write!(f, "音频周期必须大于零，当前为 {} 纳秒", period_ns)
            }
            Self::RoleDenied { role } => {
                write!(f, "当前策略禁止为线程角色「{}」授权实时调度", role.label())
            }
            Self::PriorityOrderViolation {
                higher_role,
                higher_priority,
                lower_role,
                lower_priority,
            } => write!(
                f,
                "线程优先级层级倒置：「{}」（{}）不应低于「{}」（{}）",
                higher_role.label(),
                higher_priority,
                lower_role.label(),
                lower_priority
            ),
            Self::RealtimeRequiredButUnavailable { thread_name } => {
                write!(
                    f,
                    "线程「{}」强制要求实时调度，但当前环境不可用",
                    thread_name
                )
            }
            Self::MemoryLockRequiredButUnavailable { thread_name } => {
                write!(
                    f,
                    "线程「{}」强制要求内存锁定，但当前环境不支持 mlock",
                    thread_name
                )
            }
        }
    }
}

impl std::error::Error for RtPolicyError {}

#[derive(Debug, Clone)]
pub struct RtPolicyEvaluator {
    policy: RtPriorityPolicy,
    capabilities: RtKitCapabilities,
    audit_log: Vec<RtPolicyAuditEntry>,
    active_roles: BTreeSet<RealtimeThreadRole>,
}

impl RtPolicyEvaluator {
    pub fn new(
        policy: RtPriorityPolicy,
        capabilities: RtKitCapabilities,
    ) -> Result<Self, RtPolicyError> {
        policy.validate()?;
        Ok(Self {
            policy,
            capabilities,
            audit_log: Vec::new(),
            active_roles: BTreeSet::new(),
        })
    }

    pub fn policy(&self) -> &RtPriorityPolicy {
        &self.policy
    }

    pub fn capabilities(&self) -> RtKitCapabilities {
        self.capabilities
    }

    pub fn audit_log(&self) -> &[RtPolicyAuditEntry] {
        &self.audit_log
    }

    pub fn active_roles(&self) -> &BTreeSet<RealtimeThreadRole> {
        &self.active_roles
    }

    pub fn validate_all_roles(&self) -> Result<BTreeMap<RealtimeThreadRole, u8>, RtPolicyError> {
        self.policy.validate()?;
        Ok(self.policy.role_priorities.clone())
    }

    pub fn evaluate_request(
        &mut self,
        request: &RtThreadRequest,
    ) -> Result<RtGrantDecision, RtPolicyError> {
        if request.thread_name.trim().is_empty() {
            return Err(RtPolicyError::EmptyThreadName);
        }

        if request.period_ns == 0 {
            return Err(RtPolicyError::InvalidPeriod { period_ns: 0 });
        }

        if request.requested_priority < MIN_POSIX_RT_PRIORITY
            || request.requested_priority > MAX_POSIX_RT_PRIORITY
        {
            return Err(RtPolicyError::InvalidPriorityRange {
                requested: request.requested_priority,
                max_allowed: MAX_POSIX_RT_PRIORITY,
            });
        }

        if self.policy.deny_roles.contains(&request.role) {
            return Err(RtPolicyError::RoleDenied { role: request.role });
        }

        if self.policy.require_memory_lock
            && request.role.is_hard_realtime()
            && !self.capabilities.can_mlock
        {
            return Err(RtPolicyError::MemoryLockRequiredButUnavailable {
                thread_name: request.thread_name.clone(),
            });
        }

        let role_cap = self
            .policy
            .role_priorities
            .get(&request.role)
            .copied()
            .unwrap_or_else(|| default_role_priority(request.role));
        let capped_request = request.requested_priority.min(role_cap);

        let decision = match self.policy.platform {
            RealtimePlatform::LinuxRtKit => self.evaluate_linux_rtkit(request, capped_request)?,
            RealtimePlatform::LinuxPosixFifo
            | RealtimePlatform::MacOsTimeConstraint
            | RealtimePlatform::WindowsMmcss => {
                self.evaluate_native_realtime(request, capped_request)?
            }
            RealtimePlatform::Unsupported => {
                self.evaluate_fallback(request, "当前平台不支持实时调度")?
            }
        };

        self.active_roles.insert(decision.role);
        self.audit_log.push(RtPolicyAuditEntry {
            thread_name: decision.thread_name.clone(),
            role: decision.role,
            mode: decision.mode,
            effective_priority: decision.effective_priority,
            effective_nice: decision.effective_nice,
        });

        Ok(decision)
    }

    fn evaluate_linux_rtkit(
        &self,
        request: &RtThreadRequest,
        capped_request: u8,
    ) -> Result<RtGrantDecision, RtPolicyError> {
        if !self.capabilities.daemon_available {
            return self.evaluate_fallback(request, "RTKit 守护进程不可用，已执行降级策略");
        }

        let rtkit_ceiling = self
            .policy
            .rtkit_max_realtime_priority
            .min(self.capabilities.max_realtime_priority);
        if rtkit_ceiling < MIN_POSIX_RT_PRIORITY {
            return self.evaluate_fallback(request, "RTKit 实时优先级上限为 0，已执行降级策略");
        }

        let max_rttime = self
            .policy
            .rtkit_rttime_usec_max
            .min(self.capabilities.rttime_usec_max);
        if max_rttime == 0 {
            return Err(RtPolicyError::InvalidRttimeLimit {
                requested_usec: request.requested_rttime_usec,
                max_allowed_usec: self.policy.rtkit_rttime_usec_max,
            });
        }

        let effective_priority = clamp_priority_for_rtkit(capped_request, rtkit_ceiling);
        let effective_rttime_usec = if request.requested_rttime_usec == 0 {
            max_rttime
        } else {
            request.requested_rttime_usec.min(max_rttime)
        };

        Ok(RtGrantDecision {
            thread_name: request.thread_name.clone(),
            role: request.role,
            mode: RtGrantMode::RtKitRealtime,
            effective_priority,
            effective_nice: 0,
            effective_rttime_usec,
            memory_locked: self.policy.require_memory_lock && self.capabilities.can_mlock,
            reason: "已通过 RTKit 策略授权实时线程优先级".to_string(),
        })
    }

    fn evaluate_native_realtime(
        &self,
        request: &RtThreadRequest,
        capped_request: u8,
    ) -> Result<RtGrantDecision, RtPolicyError> {
        let ceiling = self.policy.rtkit_max_realtime_priority;
        if ceiling < MIN_POSIX_RT_PRIORITY {
            return self.evaluate_fallback(request, "原生实时优先级上限无效，已执行降级策略");
        }

        let effective_priority = capped_request.min(ceiling);
        let effective_rttime_usec = if request.requested_rttime_usec == 0 {
            self.policy.rtkit_rttime_usec_max
        } else {
            request
                .requested_rttime_usec
                .min(self.policy.rtkit_rttime_usec_max)
        };

        Ok(RtGrantDecision {
            thread_name: request.thread_name.clone(),
            role: request.role,
            mode: RtGrantMode::NativeRealtime,
            effective_priority,
            effective_nice: 0,
            effective_rttime_usec,
            memory_locked: self.policy.require_memory_lock && self.capabilities.can_mlock,
            reason: "已通过平台原生实时调度接口授权优先级".to_string(),
        })
    }

    fn evaluate_fallback(
        &self,
        request: &RtThreadRequest,
        reason: &str,
    ) -> Result<RtGrantDecision, RtPolicyError> {
        if request.require_realtime {
            return Err(RtPolicyError::RealtimeRequiredButUnavailable {
                thread_name: request.thread_name.clone(),
            });
        }

        if self.policy.fallback_to_high_nice {
            let effective_nice = self
                .policy
                .fallback_nice_level
                .max(self.policy.rtkit_min_nice_level)
                .clamp(MIN_NICE_LEVEL, MAX_NICE_LEVEL);
            return Ok(RtGrantDecision {
                thread_name: request.thread_name.clone(),
                role: request.role,
                mode: RtGrantMode::HighPriorityNice,
                effective_priority: 0,
                effective_nice,
                effective_rttime_usec: 0,
                memory_locked: false,
                reason: reason.to_string(),
            });
        }

        Ok(RtGrantDecision {
            thread_name: request.thread_name.clone(),
            role: request.role,
            mode: RtGrantMode::StandardBestEffort,
            effective_priority: 0,
            effective_nice: 0,
            effective_rttime_usec: 0,
            memory_locked: false,
            reason: format!("{}，已回退为标准调度", reason),
        })
    }
}

pub fn clamp_priority_for_rtkit(requested: u8, rtkit_max: u8) -> u8 {
    if rtkit_max == 0 {
        return 0;
    }
    requested.clamp(MIN_POSIX_RT_PRIORITY, rtkit_max.min(MAX_POSIX_RT_PRIORITY))
}

pub fn is_valid_nice_level(level: i8) -> bool {
    (MIN_NICE_LEVEL..=MAX_NICE_LEVEL).contains(&level)
}

pub fn default_role_priority(role: RealtimeThreadRole) -> u8 {
    match role {
        RealtimeThreadRole::AudioCallback => 85,
        RealtimeThreadRole::DspWorker => 75,
        RealtimeThreadRole::MidiInput => 70,
        RealtimeThreadRole::DiskStreaming => 45,
        RealtimeThreadRole::MeteringUiBridge => 20,
    }
}

pub fn compute_budget_rttime_usec(period_ns: u64, headroom_percent: u8) -> u64 {
    if period_ns == 0 {
        return 0;
    }
    let period_usec = period_ns / 1_000;
    let effective_pct = u64::from(headroom_percent.clamp(10, 100));
    period_usec.saturating_mul(effective_pct) / 100
}

#[cfg(test)]
mod tests;
