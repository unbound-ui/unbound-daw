use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const HOG_PROPERTY_FREE_VALUE: i32 = -1;
const DEFAULT_HEARTBEAT_TIMEOUT_NS: u64 = 5_000_000_000;
const DEFAULT_NEGOTIATION_TIMEOUT_NS: u64 = 2_000_000_000;
const DEFAULT_MAX_AUDIT_ENTRIES: usize = 128;
const DEFAULT_MAX_DEVICES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CoreAudioDeviceId(u32);

impl CoreAudioDeviceId {
    pub fn new(raw: u32) -> Result<Self, HogModeError> {
        if raw == 0 {
            return Err(HogModeError::InvalidDeviceId { raw });
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ProcessId(i32);

impl ProcessId {
    pub fn new(raw: i32) -> Result<Self, HogModeError> {
        if raw <= 0 {
            return Err(HogModeError::InvalidProcessId { raw });
        }
        Ok(Self(raw))
    }

    pub fn raw(self) -> i32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HogPropertyValue {
    Free,
    Owned(ProcessId),
    Invalid(i32),
}

impl HogPropertyValue {
    pub fn from_raw(raw: i32) -> Self {
        if raw == HOG_PROPERTY_FREE_VALUE {
            Self::Free
        } else if raw > 0 {
            Self::Owned(ProcessId(raw))
        } else {
            Self::Invalid(raw)
        }
    }

    pub fn to_raw(self) -> i32 {
        match self {
            Self::Free => HOG_PROPERTY_FREE_VALUE,
            Self::Owned(pid) => pid.raw(),
            Self::Invalid(raw) => raw,
        }
    }

    pub fn owner_pid(self) -> Option<ProcessId> {
        match self {
            Self::Owned(pid) => Some(pid),
            Self::Free | Self::Invalid(_) => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessSnapshot {
    pub pid: ProcessId,
    pub alive: bool,
    pub start_timestamp_ns: u64,
    pub executable_name: String,
    pub is_daw_host: bool,
    pub is_trusted_helper: bool,
}

impl ProcessSnapshot {
    pub fn new(
        pid: ProcessId,
        alive: bool,
        start_timestamp_ns: u64,
        executable_name: String,
        is_daw_host: bool,
        is_trusted_helper: bool,
    ) -> Self {
        Self {
            pid,
            alive,
            start_timestamp_ns,
            executable_name,
            is_daw_host,
            is_trusted_helper,
        }
    }

    pub fn matches_identity(&self, pid: ProcessId, start_timestamp_ns: u64) -> bool {
        self.pid == pid && self.start_timestamp_ns == start_timestamp_ns
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessRegistry {
    entries: BTreeMap<ProcessId, ProcessSnapshot>,
}

impl Default for ProcessRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessRegistry {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn upsert(&mut self, snapshot: ProcessSnapshot) {
        self.entries.insert(snapshot.pid, snapshot);
    }

    pub fn get(&self, pid: ProcessId) -> Option<&ProcessSnapshot> {
        self.entries.get(&pid)
    }

    pub fn remove(&mut self, pid: ProcessId) -> Option<ProcessSnapshot> {
        self.entries.remove(&pid)
    }

    pub fn live_pids(&self) -> BTreeSet<ProcessId> {
        self.entries
            .values()
            .filter(|snap| snap.alive)
            .map(|snap| snap.pid)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HogLockState {
    Free,
    Negotiating,
    Active,
    StaleOwner,
    Releasing,
    Preempted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NegotiationPolicy {
    StrictExclusive,
    RecoverStaleOwner,
    AllowTimeoutPreemption,
    AllowTrustedHostEmergency,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HogModeConfig {
    pub heartbeat_timeout_ns: u64,
    pub negotiation_timeout_ns: u64,
    pub max_audit_entries: usize,
    pub max_devices: usize,
    pub policy: NegotiationPolicy,
    pub require_hal_sync_check: bool,
}

impl Default for HogModeConfig {
    fn default() -> Self {
        Self {
            heartbeat_timeout_ns: DEFAULT_HEARTBEAT_TIMEOUT_NS,
            negotiation_timeout_ns: DEFAULT_NEGOTIATION_TIMEOUT_NS,
            max_audit_entries: DEFAULT_MAX_AUDIT_ENTRIES,
            max_devices: DEFAULT_MAX_DEVICES,
            policy: NegotiationPolicy::RecoverStaleOwner,
            require_hal_sync_check: true,
        }
    }
}

impl HogModeConfig {
    pub fn validate(&self) -> Result<(), HogModeError> {
        if self.heartbeat_timeout_ns == 0 {
            return Err(HogModeError::InvalidConfig {
                field: "heartbeat_timeout_ns",
                reason: "心跳超时阈值必须大于零".to_string(),
            });
        }
        if self.negotiation_timeout_ns == 0 {
            return Err(HogModeError::InvalidConfig {
                field: "negotiation_timeout_ns",
                reason: "协商超时阈值必须大于零".to_string(),
            });
        }
        if self.max_audit_entries == 0 {
            return Err(HogModeError::InvalidConfig {
                field: "max_audit_entries",
                reason: "审计日志容量必须大于零".to_string(),
            });
        }
        if self.max_devices == 0 {
            return Err(HogModeError::InvalidConfig {
                field: "max_devices",
                reason: "设备上限必须大于零".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogLockRecord {
    pub device_id: CoreAudioDeviceId,
    pub state: HogLockState,
    pub owner_pid: Option<ProcessId>,
    pub owner_start_ns: Option<u64>,
    pub acquired_at_ns: u64,
    pub last_heartbeat_ns: u64,
    pub negotiation_started_ns: Option<u64>,
    pub pending_requester_pid: Option<ProcessId>,
    pub generation: u64,
    pub observed_hal_value: HogPropertyValue,
}

impl HogLockRecord {
    pub fn new_free(device_id: CoreAudioDeviceId) -> Self {
        Self {
            device_id,
            state: HogLockState::Free,
            owner_pid: None,
            owner_start_ns: None,
            acquired_at_ns: 0,
            last_heartbeat_ns: 0,
            negotiation_started_ns: None,
            pending_requester_pid: None,
            generation: 0,
            observed_hal_value: HogPropertyValue::Free,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreemptionCause {
    UnexpectedExternalOwner {
        expected_pid: ProcessId,
        observed_pid: ProcessId,
    },
    HalResetToFree {
        expected_pid: ProcessId,
    },
    OwnerProcessExited {
        owner_pid: ProcessId,
    },
    OwnerPidReused {
        owner_pid: ProcessId,
        recorded_start_ns: u64,
        current_start_ns: u64,
    },
    HeartbeatExpired {
        owner_pid: ProcessId,
        elapsed_ns: u64,
        timeout_ns: u64,
    },
    InvalidHalProperty {
        raw_value: i32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreemptionAssessment {
    pub device_id: CoreAudioDeviceId,
    pub cause: PreemptionCause,
    pub preemption_allowed: bool,
    pub requires_hal_reset: bool,
    pub summary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcquireOutcome {
    Granted,
    Renewed,
    RecoveredStale,
    PreemptedAndGranted,
    WaitingForRelease,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReleaseOutcome {
    Released,
    AlreadyFree,
    ForceReleasedStale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuditAction {
    AcquireGranted,
    AcquireRenewed,
    AcquireWaiting,
    AcquireRecoveredStale,
    AcquirePreempted,
    ReleaseCompleted,
    ReleaseAlreadyFree,
    ReleaseForcedStale,
    HeartbeatRefreshed,
    PreemptionDetected,
    NegotiationCancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    pub sequence: u64,
    pub timestamp_ns: u64,
    pub device_id: CoreAudioDeviceId,
    pub actor_pid: Option<ProcessId>,
    pub action: AuditAction,
    pub generation: u64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcquireRequest {
    pub device_id: CoreAudioDeviceId,
    pub requester_pid: ProcessId,
    pub observed_hal_value: HogPropertyValue,
    pub now_ns: u64,
    pub allow_wait_queue: bool,
    pub emergency_preempt: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseRequest {
    pub device_id: CoreAudioDeviceId,
    pub caller_pid: ProcessId,
    pub caller_start_ns: u64,
    pub observed_hal_value: HogPropertyValue,
    pub now_ns: u64,
    pub force_if_stale: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeartbeatRequest {
    pub device_id: CoreAudioDeviceId,
    pub owner_pid: ProcessId,
    pub owner_start_ns: u64,
    pub now_ns: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HogModeError {
    InvalidDeviceId {
        raw: u32,
    },
    InvalidProcessId {
        raw: i32,
    },
    InvalidConfig {
        field: &'static str,
        reason: String,
    },
    DeviceLimitReached {
        max_devices: usize,
    },
    DeviceNotTracked {
        device_id: CoreAudioDeviceId,
    },
    UnknownProcess {
        pid: ProcessId,
    },
    DeadRequester {
        pid: ProcessId,
    },
    InvalidHalProperty {
        device_id: CoreAudioDeviceId,
        raw: i32,
    },
    PropertyDesync {
        device_id: CoreAudioDeviceId,
        ledger_raw: i32,
        hal_raw: i32,
    },
    AlreadyOwned {
        device_id: CoreAudioDeviceId,
        owner_pid: ProcessId,
        requester_pid: ProcessId,
    },
    UnauthorizedRelease {
        device_id: CoreAudioDeviceId,
        owner_pid: ProcessId,
        caller_pid: ProcessId,
    },
    OwnerIdentityMismatch {
        device_id: CoreAudioDeviceId,
        pid: ProcessId,
        expected_start_ns: u64,
        provided_start_ns: u64,
    },
    NotActiveOwner {
        device_id: CoreAudioDeviceId,
        caller_pid: ProcessId,
    },
    MonotonicClockRegression {
        device_id: CoreAudioDeviceId,
        last_ns: u64,
        provided_ns: u64,
    },
    PreemptionDenied {
        device_id: CoreAudioDeviceId,
        owner_pid: ProcessId,
        requester_pid: ProcessId,
        reason: String,
    },
    InvariantViolation {
        device_id: CoreAudioDeviceId,
        detail: String,
    },
}

impl fmt::Display for HogModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDeviceId { raw } => {
                write!(f, "无效的 CoreAudio 设备编号：{raw}（必须大于 0）")
            }
            Self::InvalidProcessId { raw } => {
                write!(f, "无效的进程 PID：{raw}（独占锁持有者 PID 必须大于 0）")
            }
            Self::InvalidConfig { field, reason } => {
                write!(f, "配置项 {field} 无效：{reason}")
            }
            Self::DeviceLimitReached { max_devices } => {
                write!(f, "受控设备数量已达上限（最大 {max_devices}）")
            }
            Self::DeviceNotTracked { device_id } => {
                write!(f, "设备 {} 尚未建立独占锁台账记录", device_id.raw())
            }
            Self::UnknownProcess { pid } => {
                write!(f, "进程登记表中不存在 PID {}", pid.raw())
            }
            Self::DeadRequester { pid } => {
                write!(f, "请求进程 PID {} 已退出，无法申请独占锁", pid.raw())
            }
            Self::InvalidHalProperty { device_id, raw } => {
                write!(
                    f,
                    "设备 {} 返回非法的 Hog Mode 属性值：{raw}",
                    device_id.raw()
                )
            }
            Self::PropertyDesync {
                device_id,
                ledger_raw,
                hal_raw,
            } => {
                write!(
                    f,
                    "设备 {} 的台账值（{ledger_raw}）与 HAL 属性值（{hal_raw}）不一致",
                    device_id.raw()
                )
            }
            Self::AlreadyOwned {
                device_id,
                owner_pid,
                requester_pid,
            } => {
                write!(
                    f,
                    "设备 {} 已被活跃进程 PID {} 独占，拒绝 PID {} 的请求",
                    device_id.raw(),
                    owner_pid.raw(),
                    requester_pid.raw()
                )
            }
            Self::UnauthorizedRelease {
                device_id,
                owner_pid,
                caller_pid,
            } => {
                write!(
                    f,
                    "拒绝非持有进程 PID {} 释放设备 {}（当前持有者 PID {}）",
                    caller_pid.raw(),
                    device_id.raw(),
                    owner_pid.raw()
                )
            }
            Self::OwnerIdentityMismatch {
                device_id,
                pid,
                expected_start_ns,
                provided_start_ns,
            } => {
                write!(
                    f,
                    "设备 {} 持有进程 PID {} 启动时间戳不匹配（期望 {expected_start_ns}，实际 {provided_start_ns}），疑似 PID 复用",
                    device_id.raw(),
                    pid.raw()
                )
            }
            Self::NotActiveOwner {
                device_id,
                caller_pid,
            } => {
                write!(
                    f,
                    "进程 PID {} 不是设备 {} 的活跃独占锁持有者",
                    caller_pid.raw(),
                    device_id.raw()
                )
            }
            Self::MonotonicClockRegression {
                device_id,
                last_ns,
                provided_ns,
            } => {
                write!(
                    f,
                    "设备 {} 单调时间戳回退（上次 {last_ns}，本次 {provided_ns}）",
                    device_id.raw()
                )
            }
            Self::PreemptionDenied {
                device_id,
                owner_pid,
                requester_pid,
                reason,
            } => {
                write!(
                    f,
                    "拒绝进程 PID {} 抢占设备 {}（当前持有者 PID {}）：{reason}",
                    requester_pid.raw(),
                    device_id.raw(),
                    owner_pid.raw()
                )
            }
            Self::InvariantViolation { device_id, detail } => {
                write!(
                    f,
                    "设备 {} 独占锁台账不变量校验失败：{detail}",
                    device_id.raw()
                )
            }
        }
    }
}

impl std::error::Error for HogModeError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogModeLedger {
    config: HogModeConfig,
    records: BTreeMap<CoreAudioDeviceId, HogLockRecord>,
    audit_log: BTreeMap<u64, AuditEntry>,
    next_audit_seq: u64,
}

impl HogModeLedger {
    pub fn new(config: HogModeConfig) -> Result<Self, HogModeError> {
        config.validate()?;
        Ok(Self {
            config,
            records: BTreeMap::new(),
            audit_log: BTreeMap::new(),
            next_audit_seq: 1,
        })
    }

    pub fn config(&self) -> HogModeConfig {
        self.config
    }

    pub fn record(&self, device_id: CoreAudioDeviceId) -> Option<&HogLockRecord> {
        self.records.get(&device_id)
    }

    pub fn records(&self) -> &BTreeMap<CoreAudioDeviceId, HogLockRecord> {
        &self.records
    }

    pub fn audit_entries(&self) -> Vec<&AuditEntry> {
        self.audit_log.values().collect()
    }

    pub fn active_device_ids(&self) -> BTreeSet<CoreAudioDeviceId> {
        self.records
            .values()
            .filter(|rec| rec.state == HogLockState::Active)
            .map(|rec| rec.device_id)
            .collect()
    }

    pub fn request_acquire(
        &mut self,
        request: &AcquireRequest,
        registry: &ProcessRegistry,
    ) -> Result<AcquireOutcome, HogModeError> {
        if let HogPropertyValue::Invalid(raw) = request.observed_hal_value {
            return Err(HogModeError::InvalidHalProperty {
                device_id: request.device_id,
                raw,
            });
        }

        let requester =
            registry
                .get(request.requester_pid)
                .ok_or(HogModeError::UnknownProcess {
                    pid: request.requester_pid,
                })?;
        if !requester.alive {
            return Err(HogModeError::DeadRequester {
                pid: request.requester_pid,
            });
        }
        let requester_start_ns = requester.start_timestamp_ns;
        let requester_is_daw_host = requester.is_daw_host;

        self.ensure_device_slot(request.device_id)?;
        let current = self
            .records
            .get(&request.device_id)
            .cloned()
            .unwrap_or_else(|| HogLockRecord::new_free(request.device_id));

        if self.config.require_hal_sync_check {
            self.check_hal_sync(&current, request.observed_hal_value)?;
        }

        if current.state == HogLockState::Active
            && current.owner_pid == Some(request.requester_pid)
            && current.owner_start_ns == Some(requester_start_ns)
        {
            if request.now_ns < current.last_heartbeat_ns {
                return Err(HogModeError::MonotonicClockRegression {
                    device_id: request.device_id,
                    last_ns: current.last_heartbeat_ns,
                    provided_ns: request.now_ns,
                });
            }
            let next_gen = current.generation.saturating_add(1);
            let mut updated = current;
            updated.last_heartbeat_ns = request.now_ns;
            updated.generation = next_gen;
            updated.observed_hal_value = HogPropertyValue::Owned(request.requester_pid);
            updated.negotiation_started_ns = None;
            updated.pending_requester_pid = None;
            self.records.insert(request.device_id, updated);
            self.push_audit(
                request.now_ns,
                request.device_id,
                Some(request.requester_pid),
                AuditAction::AcquireRenewed,
                next_gen,
                "同进程重入续租独占锁".to_string(),
            );
            return Ok(AcquireOutcome::Renewed);
        }

        match current.state {
            HogLockState::Free | HogLockState::Preempted => {
                if let HogPropertyValue::Owned(hal_pid) = request.observed_hal_value
                    && hal_pid != request.requester_pid
                {
                    return Err(HogModeError::AlreadyOwned {
                        device_id: request.device_id,
                        owner_pid: hal_pid,
                        requester_pid: request.requester_pid,
                    });
                }
                let next_gen = current.generation.saturating_add(1);
                let granted = HogLockRecord {
                    device_id: request.device_id,
                    state: HogLockState::Active,
                    owner_pid: Some(request.requester_pid),
                    owner_start_ns: Some(requester_start_ns),
                    acquired_at_ns: request.now_ns,
                    last_heartbeat_ns: request.now_ns,
                    negotiation_started_ns: None,
                    pending_requester_pid: None,
                    generation: next_gen,
                    observed_hal_value: HogPropertyValue::Owned(request.requester_pid),
                };
                self.records.insert(request.device_id, granted);
                self.push_audit(
                    request.now_ns,
                    request.device_id,
                    Some(request.requester_pid),
                    AuditAction::AcquireGranted,
                    next_gen,
                    "授予空闲设备独占锁".to_string(),
                );
                Ok(AcquireOutcome::Granted)
            }
            HogLockState::StaleOwner => {
                if self.config.policy == NegotiationPolicy::StrictExclusive {
                    let owner_pid = current.owner_pid.unwrap_or(request.requester_pid);
                    return Err(HogModeError::PreemptionDenied {
                        device_id: request.device_id,
                        owner_pid,
                        requester_pid: request.requester_pid,
                        reason: "严格独占策略禁止自动回收陈旧锁".to_string(),
                    });
                }
                let next_gen = current.generation.saturating_add(1);
                let recovered = HogLockRecord {
                    device_id: request.device_id,
                    state: HogLockState::Active,
                    owner_pid: Some(request.requester_pid),
                    owner_start_ns: Some(requester_start_ns),
                    acquired_at_ns: request.now_ns,
                    last_heartbeat_ns: request.now_ns,
                    negotiation_started_ns: None,
                    pending_requester_pid: None,
                    generation: next_gen,
                    observed_hal_value: HogPropertyValue::Owned(request.requester_pid),
                };
                self.records.insert(request.device_id, recovered);
                self.push_audit(
                    request.now_ns,
                    request.device_id,
                    Some(request.requester_pid),
                    AuditAction::AcquireRecoveredStale,
                    next_gen,
                    "回收陈旧独占锁并重新授予".to_string(),
                );
                Ok(AcquireOutcome::RecoveredStale)
            }
            HogLockState::Active | HogLockState::Negotiating | HogLockState::Releasing => {
                let owner_pid = match current.owner_pid {
                    Some(pid) => pid,
                    None => {
                        let next_gen = current.generation.saturating_add(1);
                        let granted = HogLockRecord {
                            device_id: request.device_id,
                            state: HogLockState::Active,
                            owner_pid: Some(request.requester_pid),
                            owner_start_ns: Some(requester_start_ns),
                            acquired_at_ns: request.now_ns,
                            last_heartbeat_ns: request.now_ns,
                            negotiation_started_ns: None,
                            pending_requester_pid: None,
                            generation: next_gen,
                            observed_hal_value: HogPropertyValue::Owned(request.requester_pid),
                        };
                        self.records.insert(request.device_id, granted);
                        self.push_audit(
                            request.now_ns,
                            request.device_id,
                            Some(request.requester_pid),
                            AuditAction::AcquireGranted,
                            next_gen,
                            "无持有者残留状态已收敛并授予独占锁".to_string(),
                        );
                        return Ok(AcquireOutcome::Granted);
                    }
                };

                if let Some(assessment) = self.assess_owner_health(
                    &current,
                    owner_pid,
                    request.observed_hal_value,
                    registry,
                    request.now_ns,
                ) {
                    if assessment.preemption_allowed {
                        let next_gen = current.generation.saturating_add(1);
                        let updated = HogLockRecord {
                            device_id: request.device_id,
                            state: HogLockState::Active,
                            owner_pid: Some(request.requester_pid),
                            owner_start_ns: Some(requester_start_ns),
                            acquired_at_ns: request.now_ns,
                            last_heartbeat_ns: request.now_ns,
                            negotiation_started_ns: None,
                            pending_requester_pid: None,
                            generation: next_gen,
                            observed_hal_value: HogPropertyValue::Owned(request.requester_pid),
                        };
                        self.records.insert(request.device_id, updated);
                        self.push_audit(
                            request.now_ns,
                            request.device_id,
                            Some(request.requester_pid),
                            AuditAction::AcquirePreempted,
                            next_gen,
                            assessment.summary,
                        );
                        return Ok(AcquireOutcome::PreemptedAndGranted);
                    }
                    return Err(HogModeError::PreemptionDenied {
                        device_id: request.device_id,
                        owner_pid,
                        requester_pid: request.requester_pid,
                        reason: assessment.summary,
                    });
                }

                if request.emergency_preempt {
                    if self.config.policy == NegotiationPolicy::AllowTrustedHostEmergency
                        && requester_is_daw_host
                    {
                        let next_gen = current.generation.saturating_add(1);
                        let updated = HogLockRecord {
                            device_id: request.device_id,
                            state: HogLockState::Active,
                            owner_pid: Some(request.requester_pid),
                            owner_start_ns: Some(requester_start_ns),
                            acquired_at_ns: request.now_ns,
                            last_heartbeat_ns: request.now_ns,
                            negotiation_started_ns: None,
                            pending_requester_pid: None,
                            generation: next_gen,
                            observed_hal_value: HogPropertyValue::Owned(request.requester_pid),
                        };
                        self.records.insert(request.device_id, updated);
                        self.push_audit(
                            request.now_ns,
                            request.device_id,
                            Some(request.requester_pid),
                            AuditAction::AcquirePreempted,
                            next_gen,
                            "可信 DAW 主机执行紧急抢占接管".to_string(),
                        );
                        return Ok(AcquireOutcome::PreemptedAndGranted);
                    }
                    return Err(HogModeError::PreemptionDenied {
                        device_id: request.device_id,
                        owner_pid,
                        requester_pid: request.requester_pid,
                        reason: "当前策略不允许非授权紧急抢占活跃持有者".to_string(),
                    });
                }

                if request.allow_wait_queue {
                    let next_gen = current.generation.saturating_add(1);
                    let mut waiting = current;
                    waiting.state = HogLockState::Negotiating;
                    waiting.negotiation_started_ns = Some(request.now_ns);
                    waiting.pending_requester_pid = Some(request.requester_pid);
                    waiting.generation = next_gen;
                    self.records.insert(request.device_id, waiting);
                    self.push_audit(
                        request.now_ns,
                        request.device_id,
                        Some(request.requester_pid),
                        AuditAction::AcquireWaiting,
                        next_gen,
                        "进入协作协商等待队列".to_string(),
                    );
                    return Ok(AcquireOutcome::WaitingForRelease);
                }

                Err(HogModeError::AlreadyOwned {
                    device_id: request.device_id,
                    owner_pid,
                    requester_pid: request.requester_pid,
                })
            }
        }
    }

    pub fn request_release(
        &mut self,
        request: &ReleaseRequest,
        registry: &ProcessRegistry,
    ) -> Result<ReleaseOutcome, HogModeError> {
        if let HogPropertyValue::Invalid(raw) = request.observed_hal_value {
            return Err(HogModeError::InvalidHalProperty {
                device_id: request.device_id,
                raw,
            });
        }

        let current = self.records.get(&request.device_id).cloned().ok_or(
            HogModeError::DeviceNotTracked {
                device_id: request.device_id,
            },
        )?;

        if current.state == HogLockState::Free {
            self.push_audit(
                request.now_ns,
                request.device_id,
                Some(request.caller_pid),
                AuditAction::ReleaseAlreadyFree,
                current.generation,
                "设备已处于空闲状态，幂等释放".to_string(),
            );
            return Ok(ReleaseOutcome::AlreadyFree);
        }

        let owner_pid = match current.owner_pid {
            Some(pid) => pid,
            None => {
                let next_gen = current.generation.saturating_add(1);
                let mut freed = HogLockRecord::new_free(request.device_id);
                freed.generation = next_gen;
                self.records.insert(request.device_id, freed);
                return Ok(ReleaseOutcome::Released);
            }
        };

        if request.caller_pid != owner_pid {
            if request.force_if_stale
                && let Some(assessment) = self.assess_owner_health(
                    &current,
                    owner_pid,
                    request.observed_hal_value,
                    registry,
                    request.now_ns,
                )
                && assessment.preemption_allowed
            {
                let next_gen = current.generation.saturating_add(1);
                let mut freed = HogLockRecord::new_free(request.device_id);
                freed.generation = next_gen;
                self.records.insert(request.device_id, freed);
                self.push_audit(
                    request.now_ns,
                    request.device_id,
                    Some(request.caller_pid),
                    AuditAction::ReleaseForcedStale,
                    next_gen,
                    format!("强制释放陈旧独占锁：{}", assessment.summary),
                );
                return Ok(ReleaseOutcome::ForceReleasedStale);
            }
            return Err(HogModeError::UnauthorizedRelease {
                device_id: request.device_id,
                owner_pid,
                caller_pid: request.caller_pid,
            });
        }

        if let Some(expected_start_ns) = current.owner_start_ns
            && request.caller_start_ns != expected_start_ns
        {
            return Err(HogModeError::OwnerIdentityMismatch {
                device_id: request.device_id,
                pid: request.caller_pid,
                expected_start_ns,
                provided_start_ns: request.caller_start_ns,
            });
        }

        if request.now_ns < current.last_heartbeat_ns {
            return Err(HogModeError::MonotonicClockRegression {
                device_id: request.device_id,
                last_ns: current.last_heartbeat_ns,
                provided_ns: request.now_ns,
            });
        }

        let next_gen = current.generation.saturating_add(1);
        let mut freed = HogLockRecord::new_free(request.device_id);
        freed.generation = next_gen;
        self.records.insert(request.device_id, freed);
        self.push_audit(
            request.now_ns,
            request.device_id,
            Some(request.caller_pid),
            AuditAction::ReleaseCompleted,
            next_gen,
            "持有者正常协作释放独占锁".to_string(),
        );
        Ok(ReleaseOutcome::Released)
    }

    pub fn refresh_heartbeat(&mut self, request: &HeartbeatRequest) -> Result<u64, HogModeError> {
        let current =
            self.records
                .get_mut(&request.device_id)
                .ok_or(HogModeError::DeviceNotTracked {
                    device_id: request.device_id,
                })?;

        if current.state != HogLockState::Active && current.state != HogLockState::Negotiating {
            return Err(HogModeError::NotActiveOwner {
                device_id: request.device_id,
                caller_pid: request.owner_pid,
            });
        }

        if current.owner_pid != Some(request.owner_pid) {
            return Err(HogModeError::NotActiveOwner {
                device_id: request.device_id,
                caller_pid: request.owner_pid,
            });
        }

        if let Some(expected_start_ns) = current.owner_start_ns
            && request.owner_start_ns != expected_start_ns
        {
            return Err(HogModeError::OwnerIdentityMismatch {
                device_id: request.device_id,
                pid: request.owner_pid,
                expected_start_ns,
                provided_start_ns: request.owner_start_ns,
            });
        }

        if request.now_ns < current.last_heartbeat_ns {
            return Err(HogModeError::MonotonicClockRegression {
                device_id: request.device_id,
                last_ns: current.last_heartbeat_ns,
                provided_ns: request.now_ns,
            });
        }

        current.last_heartbeat_ns = request.now_ns;
        current.generation = current.generation.saturating_add(1);
        let generation = current.generation;
        self.push_audit(
            request.now_ns,
            request.device_id,
            Some(request.owner_pid),
            AuditAction::HeartbeatRefreshed,
            generation,
            "独占锁心跳续期成功".to_string(),
        );
        Ok(generation)
    }

    pub fn cancel_negotiation(
        &mut self,
        device_id: CoreAudioDeviceId,
        requester_pid: ProcessId,
        now_ns: u64,
    ) -> Result<bool, HogModeError> {
        let current = self
            .records
            .get_mut(&device_id)
            .ok_or(HogModeError::DeviceNotTracked { device_id })?;

        if current.state == HogLockState::Negotiating
            && current.pending_requester_pid == Some(requester_pid)
        {
            current.state = HogLockState::Active;
            current.pending_requester_pid = None;
            current.negotiation_started_ns = None;
            current.generation = current.generation.saturating_add(1);
            let generation = current.generation;
            self.push_audit(
                now_ns,
                device_id,
                Some(requester_pid),
                AuditAction::NegotiationCancelled,
                generation,
                "等待进程已取消协商请求".to_string(),
            );
            return Ok(true);
        }
        Ok(false)
    }

    pub fn validate_preemption(
        &mut self,
        device_id: CoreAudioDeviceId,
        observed_hal_value: HogPropertyValue,
        registry: &ProcessRegistry,
        now_ns: u64,
    ) -> Result<Option<PreemptionAssessment>, HogModeError> {
        let current = self
            .records
            .get(&device_id)
            .cloned()
            .ok_or(HogModeError::DeviceNotTracked { device_id })?;

        if let HogPropertyValue::Invalid(raw_value) = observed_hal_value {
            let assessment = PreemptionAssessment {
                device_id,
                cause: PreemptionCause::InvalidHalProperty { raw_value },
                preemption_allowed: false,
                requires_hal_reset: true,
                summary: format!("检测到非法 HAL 属性值 {raw_value}，需执行设备属性重置"),
            };
            self.push_audit(
                now_ns,
                device_id,
                current.owner_pid,
                AuditAction::PreemptionDetected,
                current.generation,
                assessment.summary.clone(),
            );
            return Ok(Some(assessment));
        }

        let owner_pid = match current.owner_pid {
            Some(pid) => pid,
            None => return Ok(None),
        };

        let assessment =
            self.assess_owner_health(&current, owner_pid, observed_hal_value, registry, now_ns);
        if let Some(ref found) = assessment {
            let mut updated = current;
            match found.cause {
                PreemptionCause::UnexpectedExternalOwner { .. }
                | PreemptionCause::HalResetToFree { .. } => {
                    updated.state = HogLockState::Preempted;
                    updated.observed_hal_value = observed_hal_value;
                }
                PreemptionCause::OwnerProcessExited { .. }
                | PreemptionCause::OwnerPidReused { .. }
                | PreemptionCause::HeartbeatExpired { .. } => {
                    updated.state = HogLockState::StaleOwner;
                }
                PreemptionCause::InvalidHalProperty { .. } => {}
            }
            updated.generation = updated.generation.saturating_add(1);
            let generation = updated.generation;
            self.records.insert(device_id, updated);
            self.push_audit(
                now_ns,
                device_id,
                Some(owner_pid),
                AuditAction::PreemptionDetected,
                generation,
                found.summary.clone(),
            );
        }
        Ok(assessment)
    }

    pub fn validate_ledger_consistency(&self) -> Result<(), HogModeError> {
        for (device_id, rec) in &self.records {
            if rec.device_id != *device_id {
                return Err(HogModeError::InvariantViolation {
                    device_id: *device_id,
                    detail: "台账键值与记录内部设备编号不一致".to_string(),
                });
            }
            match rec.state {
                HogLockState::Free => {
                    if rec.owner_pid.is_some() || rec.owner_start_ns.is_some() {
                        return Err(HogModeError::InvariantViolation {
                            device_id: *device_id,
                            detail: "空闲态设备不得保留持有者 PID 或启动时间戳".to_string(),
                        });
                    }
                    if rec.observed_hal_value != HogPropertyValue::Free {
                        return Err(HogModeError::InvariantViolation {
                            device_id: *device_id,
                            detail: "空闲态设备观测到的 HAL 属性值必须为 Free（-1）".to_string(),
                        });
                    }
                }
                HogLockState::Active | HogLockState::Negotiating | HogLockState::Releasing => {
                    if rec.owner_pid.is_none() || rec.owner_start_ns.is_none() {
                        return Err(HogModeError::InvariantViolation {
                            device_id: *device_id,
                            detail: "活跃态或协商态设备必须记录持有者 PID 与启动时间戳".to_string(),
                        });
                    }
                    if rec.last_heartbeat_ns < rec.acquired_at_ns {
                        return Err(HogModeError::InvariantViolation {
                            device_id: *device_id,
                            detail: "最近心跳时间戳不得早于获取锁时间戳".to_string(),
                        });
                    }
                }
                HogLockState::StaleOwner | HogLockState::Preempted => {
                    if rec.owner_pid.is_none() {
                        return Err(HogModeError::InvariantViolation {
                            device_id: *device_id,
                            detail: "陈旧或被抢占状态必须保留原持有者 PID 以备审计".to_string(),
                        });
                    }
                }
            }
            if let HogPropertyValue::Invalid(raw) = rec.observed_hal_value {
                return Err(HogModeError::InvariantViolation {
                    device_id: *device_id,
                    detail: format!("台账中残留非法 HAL 属性值：{raw}"),
                });
            }
        }
        Ok(())
    }

    fn ensure_device_slot(&self, device_id: CoreAudioDeviceId) -> Result<(), HogModeError> {
        if !self.records.contains_key(&device_id) && self.records.len() >= self.config.max_devices {
            return Err(HogModeError::DeviceLimitReached {
                max_devices: self.config.max_devices,
            });
        }
        Ok(())
    }

    fn check_hal_sync(
        &self,
        current: &HogLockRecord,
        observed_hal_value: HogPropertyValue,
    ) -> Result<(), HogModeError> {
        let ledger_val = match current.state {
            HogLockState::Free => HogPropertyValue::Free,
            HogLockState::Active
            | HogLockState::Negotiating
            | HogLockState::Releasing
            | HogLockState::StaleOwner => match current.owner_pid {
                Some(pid) => HogPropertyValue::Owned(pid),
                None => HogPropertyValue::Free,
            },
            HogLockState::Preempted => current.observed_hal_value,
        };
        if ledger_val != observed_hal_value {
            return Err(HogModeError::PropertyDesync {
                device_id: current.device_id,
                ledger_raw: ledger_val.to_raw(),
                hal_raw: observed_hal_value.to_raw(),
            });
        }
        Ok(())
    }

    fn assess_owner_health(
        &self,
        current: &HogLockRecord,
        owner_pid: ProcessId,
        observed_hal_value: HogPropertyValue,
        registry: &ProcessRegistry,
        now_ns: u64,
    ) -> Option<PreemptionAssessment> {
        match observed_hal_value {
            HogPropertyValue::Free => {
                return Some(PreemptionAssessment {
                    device_id: current.device_id,
                    cause: PreemptionCause::HalResetToFree {
                        expected_pid: owner_pid,
                    },
                    preemption_allowed: self.config.policy != NegotiationPolicy::StrictExclusive,
                    requires_hal_reset: false,
                    summary: format!(
                        "HAL 属性被外部重置为空闲（-1），原持有者 PID {}",
                        owner_pid.raw()
                    ),
                });
            }
            HogPropertyValue::Owned(observed_pid) if observed_pid != owner_pid => {
                return Some(PreemptionAssessment {
                    device_id: current.device_id,
                    cause: PreemptionCause::UnexpectedExternalOwner {
                        expected_pid: owner_pid,
                        observed_pid,
                    },
                    preemption_allowed: false,
                    requires_hal_reset: true,
                    summary: format!(
                        "检测到异常外部抢占：期望持有者 PID {}，HAL 实际为 PID {}",
                        owner_pid.raw(),
                        observed_pid.raw()
                    ),
                });
            }
            HogPropertyValue::Invalid(raw_value) => {
                return Some(PreemptionAssessment {
                    device_id: current.device_id,
                    cause: PreemptionCause::InvalidHalProperty { raw_value },
                    preemption_allowed: false,
                    requires_hal_reset: true,
                    summary: format!("HAL 属性值异常：{raw_value}"),
                });
            }
            HogPropertyValue::Owned(_) => {}
        }

        match registry.get(owner_pid) {
            None => {
                let allowed = self.config.policy != NegotiationPolicy::StrictExclusive;
                return Some(PreemptionAssessment {
                    device_id: current.device_id,
                    cause: PreemptionCause::OwnerProcessExited { owner_pid },
                    preemption_allowed: allowed,
                    requires_hal_reset: true,
                    summary: format!("原持有进程 PID {} 已从系统登记表消失", owner_pid.raw()),
                });
            }
            Some(snapshot) if !snapshot.alive => {
                let allowed = self.config.policy != NegotiationPolicy::StrictExclusive;
                return Some(PreemptionAssessment {
                    device_id: current.device_id,
                    cause: PreemptionCause::OwnerProcessExited { owner_pid },
                    preemption_allowed: allowed,
                    requires_hal_reset: true,
                    summary: format!("原持有进程 PID {} 已退出", owner_pid.raw()),
                });
            }
            Some(snapshot) => {
                if let Some(recorded_start_ns) = current.owner_start_ns
                    && snapshot.start_timestamp_ns != recorded_start_ns
                {
                    let allowed = self.config.policy != NegotiationPolicy::StrictExclusive;
                    return Some(PreemptionAssessment {
                        device_id: current.device_id,
                        cause: PreemptionCause::OwnerPidReused {
                            owner_pid,
                            recorded_start_ns,
                            current_start_ns: snapshot.start_timestamp_ns,
                        },
                        preemption_allowed: allowed,
                        requires_hal_reset: true,
                        summary: format!(
                            "检测到 PID {} 复用（记录启动时间 {recorded_start_ns}，当前 {}）",
                            owner_pid.raw(),
                            snapshot.start_timestamp_ns
                        ),
                    });
                }
            }
        }

        let elapsed_ns = now_ns.saturating_sub(current.last_heartbeat_ns);
        if elapsed_ns > self.config.heartbeat_timeout_ns {
            let allowed = matches!(
                self.config.policy,
                NegotiationPolicy::AllowTimeoutPreemption
                    | NegotiationPolicy::AllowTrustedHostEmergency
            );
            return Some(PreemptionAssessment {
                device_id: current.device_id,
                cause: PreemptionCause::HeartbeatExpired {
                    owner_pid,
                    elapsed_ns,
                    timeout_ns: self.config.heartbeat_timeout_ns,
                },
                preemption_allowed: allowed,
                requires_hal_reset: true,
                summary: format!(
                    "原持有进程 PID {} 心跳超时（已过 {elapsed_ns} ns，阈值 {} ns）",
                    owner_pid.raw(),
                    self.config.heartbeat_timeout_ns
                ),
            });
        }

        None
    }

    fn push_audit(
        &mut self,
        timestamp_ns: u64,
        device_id: CoreAudioDeviceId,
        actor_pid: Option<ProcessId>,
        action: AuditAction,
        generation: u64,
        detail: String,
    ) {
        let sequence = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        self.audit_log.insert(
            sequence,
            AuditEntry {
                sequence,
                timestamp_ns,
                device_id,
                actor_pid,
                action,
                generation,
                detail,
            },
        );
        while self.audit_log.len() > self.config.max_audit_entries {
            let Some(oldest_key) = self.audit_log.keys().next().copied() else {
                break;
            };
            self.audit_log.remove(&oldest_key);
        }
    }
}

#[cfg(test)]
mod tests;
