use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DeviceId(pub String);

impl DeviceId {
    pub fn new(raw: impl Into<String>) -> Result<Self, HogModeError> {
        let trimmed = raw.into().trim().to_string();
        if trimmed.is_empty() {
            return Err(HogModeError::InvalidDeviceId {
                reason: "设备标识不能为空",
            });
        }
        if trimmed.len() > 128 {
            return Err(HogModeError::InvalidDeviceId {
                reason: "设备标识长度超过 128 字节上限",
            });
        }
        Ok(Self(trimmed))
    }

    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogModePolicy {
    pub claim_timeout_ms: u64,
    pub heartbeat_interval_ms: u64,
    pub crash_grace_ms: u64,
    pub max_claim_retries: u32,
    pub allow_fallback_to_shared: bool,
    pub auto_reclaim_after_peer_exit: bool,
    pub release_on_drop: bool,
    pub max_devices: usize,
    pub max_audit_events: usize,
}

impl Default for HogModePolicy {
    fn default() -> Self {
        Self {
            claim_timeout_ms: 1500,
            heartbeat_interval_ms: 500,
            crash_grace_ms: 2000,
            max_claim_retries: 3,
            allow_fallback_to_shared: true,
            auto_reclaim_after_peer_exit: true,
            release_on_drop: true,
            max_devices: 64,
            max_audit_events: 512,
        }
    }
}

impl HogModePolicy {
    pub fn validate(&self) -> Result<(), HogModeError> {
        if self.claim_timeout_ms == 0 {
            return Err(HogModeError::InvalidPolicy {
                reason: "独占抢占超时必须大于 0 毫秒",
            });
        }
        if self.heartbeat_interval_ms == 0 {
            return Err(HogModeError::InvalidPolicy {
                reason: "心跳间隔必须大于 0 毫秒",
            });
        }
        if self.crash_grace_ms < self.heartbeat_interval_ms {
            return Err(HogModeError::InvalidPolicy {
                reason: "崩溃宽限期不得小于心跳间隔",
            });
        }
        if self.max_devices == 0 {
            return Err(HogModeError::InvalidPolicy {
                reason: "最大受管设备数必须大于 0",
            });
        }
        if self.max_audit_events == 0 {
            return Err(HogModeError::InvalidPolicy {
                reason: "最大审计事件数必须大于 0",
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HogFallbackReason {
    ForeignOwnerAlive,
    ClaimTimeout,
    HalPropertyRejected,
    OwnerProcessCrashed,
    HeartbeatExpired,
    MaxRetriesExceeded,
}

impl fmt::Display for HogFallbackReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::ForeignOwnerAlive => "设备正由其他存活进程独占",
            Self::ClaimTimeout => "独占抢占确认超时",
            Self::HalPropertyRejected => "CoreAudio 硬件抽象层拒绝独占属性",
            Self::OwnerProcessCrashed => "持有独占权的进程已崩溃",
            Self::HeartbeatExpired => "独占租约心跳已过期",
            Self::MaxRetriesExceeded => "独占抢占重试次数已达上限",
        };
        f.write_str(text)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HogOwnershipState {
    Shared,
    ClaimPending {
        owner_pid: u32,
        epoch: u64,
        requested_at_ms: u64,
        attempt: u32,
    },
    ExclusiveOwned {
        owner_pid: u32,
        epoch: u64,
        claimed_at_ms: u64,
        last_heartbeat_ms: u64,
    },
    ReleasePending {
        owner_pid: u32,
        epoch: u64,
        requested_at_ms: u64,
    },
    HeldByForeignProcess {
        foreign_pid: u32,
        detected_at_ms: u64,
    },
    CrashRecoveryPending {
        crashed_pid: u32,
        epoch: u64,
        detected_at_ms: u64,
    },
    FallbackShared {
        reason: HogFallbackReason,
        entered_at_ms: u64,
        epoch: u64,
    },
    Faulted {
        last_error_code: i32,
        occurred_at_ms: u64,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogClaimRequest {
    pub device_id: DeviceId,
    pub owner_pid: u32,
    pub now_ms: u64,
    pub require_exclusive: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogReleaseRequest {
    pub device_id: DeviceId,
    pub owner_pid: u32,
    pub epoch: u64,
    pub now_ms: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HalStatusOutcome {
    Success,
    DeviceNotFound,
    DeviceInvalid,
    UnsupportedProperty,
    PermissionDenied,
    DeviceStopped,
    DeviceBusy,
    UnknownError,
}

impl HalStatusOutcome {
    pub fn description_zh(self) -> &'static str {
        match self {
            Self::Success => "操作成功",
            Self::DeviceNotFound => "未找到目标 CoreAudio 设备对象",
            Self::DeviceInvalid => "CoreAudio 设备句柄无效",
            Self::UnsupportedProperty => "设备不支持独占模式属性",
            Self::PermissionDenied => "无权修改设备独占模式属性",
            Self::DeviceStopped => "设备处于停止状态",
            Self::DeviceBusy => "设备正忙或被其他进程占用",
            Self::UnknownError => "未知 CoreAudio HAL 错误",
        }
    }

    pub fn is_retryable(self) -> bool {
        matches!(self, Self::DeviceBusy)
    }
}

pub fn classify_os_status(status: i32) -> HalStatusOutcome {
    match status {
        0 => HalStatusOutcome::Success,
        560_947_818 => HalStatusOutcome::DeviceNotFound,
        561_145_187 => HalStatusOutcome::DeviceInvalid,
        2_003_329_396 => HalStatusOutcome::UnsupportedProperty,
        1_852_797_029 => HalStatusOutcome::PermissionDenied,
        560_226_676 => HalStatusOutcome::DeviceStopped,
        -536_870_184 | 16 => HalStatusOutcome::DeviceBusy,
        _ => HalStatusOutcome::UnknownError,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HogAuditKind {
    DeviceRegistered,
    DeviceUnregistered,
    ClaimRequested,
    ClaimGranted,
    ClaimRetried,
    ClaimRejected,
    ReleaseRequested,
    ReleaseConfirmed,
    HeartbeatUpdated,
    ForeignOwnerDetected,
    ForeignOwnerExited,
    CrashDetected,
    RecoveryStarted,
    RecoveryCompleted,
    FallbackEntered,
    ResetToShared,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogAuditEvent {
    pub device_id: String,
    pub epoch: u64,
    pub pid: Option<u32>,
    pub timestamp_ms: u64,
    pub kind: HogAuditKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrashFallbackReport {
    pub device_id: DeviceId,
    pub crashed_pid: u32,
    pub epoch: u64,
    pub reason: HogFallbackReason,
    pub detected_at_ms: u64,
    pub next_state: HogOwnershipState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HogCoordinatorSummary {
    pub total_devices: usize,
    pub shared_count: usize,
    pub claim_pending_count: usize,
    pub exclusive_owned_count: usize,
    pub release_pending_count: usize,
    pub foreign_held_count: usize,
    pub crash_recovery_count: usize,
    pub fallback_shared_count: usize,
    pub faulted_count: usize,
    pub active_owner_pids: Vec<u32>,
    pub audit_event_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HogModeError {
    InvalidDeviceId {
        reason: &'static str,
    },
    InvalidPolicy {
        reason: &'static str,
    },
    InvalidPid {
        pid: u32,
    },
    DeviceAlreadyRegistered {
        device_id: String,
    },
    DeviceNotFound {
        device_id: String,
    },
    DeviceCapacityExceeded {
        max_devices: usize,
    },
    DeviceNotInSharedState {
        device_id: String,
    },
    InvalidStateTransition {
        device_id: String,
        action: &'static str,
    },
    OwnerMismatch {
        device_id: String,
        expected_pid: u32,
        actual_pid: u32,
    },
    EpochMismatch {
        device_id: String,
        expected_epoch: u64,
        actual_epoch: u64,
    },
    TimestampRegression {
        device_id: String,
        last_ms: u64,
        provided_ms: u64,
    },
    DeviceBusyOwnedByForeign {
        device_id: String,
        foreign_pid: u32,
    },
}

impl HogModeError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::InvalidDeviceId { .. } => "INVALID_DEVICE_ID",
            Self::InvalidPolicy { .. } => "INVALID_POLICY",
            Self::InvalidPid { .. } => "INVALID_PID",
            Self::DeviceAlreadyRegistered { .. } => "DEVICE_ALREADY_REGISTERED",
            Self::DeviceNotFound { .. } => "DEVICE_NOT_FOUND",
            Self::DeviceCapacityExceeded { .. } => "DEVICE_CAPACITY_EXCEEDED",
            Self::DeviceNotInSharedState { .. } => "DEVICE_NOT_IN_SHARED_STATE",
            Self::InvalidStateTransition { .. } => "INVALID_STATE_TRANSITION",
            Self::OwnerMismatch { .. } => "OWNER_MISMATCH",
            Self::EpochMismatch { .. } => "EPOCH_MISMATCH",
            Self::TimestampRegression { .. } => "TIMESTAMP_REGRESSION",
            Self::DeviceBusyOwnedByForeign { .. } => "DEVICE_BUSY_OWNED_BY_FOREIGN",
        }
    }
}

impl fmt::Display for HogModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidDeviceId { reason } => write!(f, "无效设备标识：{reason}"),
            Self::InvalidPolicy { reason } => write!(f, "无效独占模式策略：{reason}"),
            Self::InvalidPid { pid } => write!(f, "无效进程号：{pid}，进程号必须大于 0"),
            Self::DeviceAlreadyRegistered { device_id } => {
                write!(f, "设备已注册：{device_id}")
            }
            Self::DeviceNotFound { device_id } => {
                write!(f, "未找到已注册设备：{device_id}")
            }
            Self::DeviceCapacityExceeded { max_devices } => {
                write!(f, "受管设备数量已达上限：{max_devices}")
            }
            Self::DeviceNotInSharedState { device_id } => {
                write!(f, "设备未处于共享状态，无法注销：{device_id}")
            }
            Self::InvalidStateTransition { device_id, action } => {
                write!(f, "设备 {device_id} 当前状态不允许执行操作：{action}")
            }
            Self::OwnerMismatch {
                device_id,
                expected_pid,
                actual_pid,
            } => write!(
                f,
                "设备 {device_id} 独占进程不匹配：期望 {expected_pid}，实际 {actual_pid}"
            ),
            Self::EpochMismatch {
                device_id,
                expected_epoch,
                actual_epoch,
            } => write!(
                f,
                "设备 {device_id} 租约代次不匹配：期望 {expected_epoch}，实际 {actual_epoch}"
            ),
            Self::TimestampRegression {
                device_id,
                last_ms,
                provided_ms,
            } => write!(
                f,
                "设备 {device_id} 时间戳回退：上次 {last_ms} 毫秒，本次 {provided_ms} 毫秒"
            ),
            Self::DeviceBusyOwnedByForeign {
                device_id,
                foreign_pid,
            } => write!(f, "设备 {device_id} 正被外部进程 {foreign_pid} 独占"),
        }
    }
}

impl Error for HogModeError {}

#[derive(Debug, Clone)]
struct DeviceHogRecord {
    device_id: DeviceId,
    state: HogOwnershipState,
    last_epoch: u64,
    last_updated_ms: u64,
}

#[derive(Debug, Clone)]
pub struct CoreAudioHogCoordinator {
    policy: HogModePolicy,
    devices: BTreeMap<String, DeviceHogRecord>,
    pid_index: BTreeMap<u32, BTreeSet<String>>,
    audit_log: Vec<HogAuditEvent>,
}

impl CoreAudioHogCoordinator {
    pub fn new(policy: HogModePolicy) -> Result<Self, HogModeError> {
        policy.validate()?;
        Ok(Self {
            policy,
            devices: BTreeMap::new(),
            pid_index: BTreeMap::new(),
            audit_log: Vec::new(),
        })
    }

    pub fn policy(&self) -> &HogModePolicy {
        &self.policy
    }

    pub fn register_device(
        &mut self,
        device_id: DeviceId,
        now_ms: u64,
    ) -> Result<(), HogModeError> {
        if self.devices.contains_key(device_id.as_str()) {
            return Err(HogModeError::DeviceAlreadyRegistered {
                device_id: device_id.0,
            });
        }
        if self.devices.len() >= self.policy.max_devices {
            return Err(HogModeError::DeviceCapacityExceeded {
                max_devices: self.policy.max_devices,
            });
        }
        let key = device_id.0.clone();
        self.devices.insert(
            key.clone(),
            DeviceHogRecord {
                device_id,
                state: HogOwnershipState::Shared,
                last_epoch: 0,
                last_updated_ms: now_ms,
            },
        );
        self.push_audit(
            key,
            0,
            None,
            now_ms,
            HogAuditKind::DeviceRegistered,
            "已注册受管 CoreAudio 设备",
        );
        Ok(())
    }

    pub fn unregister_device(
        &mut self,
        device_id: &DeviceId,
        now_ms: u64,
    ) -> Result<(), HogModeError> {
        let key = device_id.as_str();
        let record = self
            .devices
            .get(key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: device_id.0.clone(),
            })?;
        check_timestamp(key, record.last_updated_ms, now_ms)?;
        match record.state {
            HogOwnershipState::Shared | HogOwnershipState::FallbackShared { .. } => {}
            _ => {
                return Err(HogModeError::DeviceNotInSharedState {
                    device_id: device_id.0.clone(),
                });
            }
        }
        let epoch = record.last_epoch;
        self.devices.remove(key);
        self.push_audit(
            device_id.0.clone(),
            epoch,
            None,
            now_ms,
            HogAuditKind::DeviceUnregistered,
            "已注销受管 CoreAudio 设备",
        );
        Ok(())
    }

    pub fn state(&self, device_id: &DeviceId) -> Result<&HogOwnershipState, HogModeError> {
        let record =
            self.devices
                .get(device_id.as_str())
                .ok_or_else(|| HogModeError::DeviceNotFound {
                    device_id: device_id.0.clone(),
                })?;
        Ok(&record.state)
    }

    pub fn owned_devices_for_pid(&self, pid: u32) -> BTreeSet<String> {
        match self.pid_index.get(&pid) {
            Some(set) => set.clone(),
            None => BTreeSet::new(),
        }
    }

    pub fn begin_claim(&mut self, req: HogClaimRequest) -> Result<u64, HogModeError> {
        if req.owner_pid == 0 {
            return Err(HogModeError::InvalidPid { pid: req.owner_pid });
        }
        let key = req.device_id.0.clone();
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, req.now_ms)?;

        match &record.state {
            HogOwnershipState::Shared | HogOwnershipState::FallbackShared { .. } => {
                let next_epoch = record.last_epoch.saturating_add(1);
                record.last_epoch = next_epoch;
                record.last_updated_ms = req.now_ms;
                record.state = HogOwnershipState::ClaimPending {
                    owner_pid: req.owner_pid,
                    epoch: next_epoch,
                    requested_at_ms: req.now_ms,
                    attempt: 1,
                };
                self.push_audit(
                    key,
                    next_epoch,
                    Some(req.owner_pid),
                    req.now_ms,
                    HogAuditKind::ClaimRequested,
                    "发起 CoreAudio 独占模式抢占请求",
                );
                Ok(next_epoch)
            }
            HogOwnershipState::HeldByForeignProcess { foreign_pid, .. } => {
                let foreign = *foreign_pid;
                if req.require_exclusive || !self.policy.allow_fallback_to_shared {
                    return Err(HogModeError::DeviceBusyOwnedByForeign {
                        device_id: key,
                        foreign_pid: foreign,
                    });
                }
                let next_epoch = record.last_epoch.saturating_add(1);
                record.last_epoch = next_epoch;
                record.last_updated_ms = req.now_ms;
                record.state = HogOwnershipState::FallbackShared {
                    reason: HogFallbackReason::ForeignOwnerAlive,
                    entered_at_ms: req.now_ms,
                    epoch: next_epoch,
                };
                self.push_audit(
                    key,
                    next_epoch,
                    Some(foreign),
                    req.now_ms,
                    HogAuditKind::FallbackEntered,
                    "外部进程独占设备，已回退到共享模式",
                );
                Ok(next_epoch)
            }
            _ => Err(HogModeError::InvalidStateTransition {
                device_id: key,
                action: "发起独占抢占",
            }),
        }
    }

    pub fn confirm_claim(
        &mut self,
        device_id: &DeviceId,
        owner_pid: u32,
        epoch: u64,
        now_ms: u64,
    ) -> Result<(), HogModeError> {
        let key = device_id.0.clone();
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, now_ms)?;

        match &record.state {
            HogOwnershipState::ClaimPending {
                owner_pid: expected_pid,
                epoch: expected_epoch,
                ..
            } => {
                if *expected_pid != owner_pid {
                    return Err(HogModeError::OwnerMismatch {
                        device_id: key,
                        expected_pid: *expected_pid,
                        actual_pid: owner_pid,
                    });
                }
                if *expected_epoch != epoch {
                    return Err(HogModeError::EpochMismatch {
                        device_id: key,
                        expected_epoch: *expected_epoch,
                        actual_epoch: epoch,
                    });
                }
                record.last_updated_ms = now_ms;
                record.state = HogOwnershipState::ExclusiveOwned {
                    owner_pid,
                    epoch,
                    claimed_at_ms: now_ms,
                    last_heartbeat_ms: now_ms,
                };
            }
            _ => {
                return Err(HogModeError::InvalidStateTransition {
                    device_id: key,
                    action: "确认独占抢占",
                });
            }
        }
        self.add_pid_index(owner_pid, &key);
        self.push_audit(
            key,
            epoch,
            Some(owner_pid),
            now_ms,
            HogAuditKind::ClaimGranted,
            "CoreAudio 独占模式抢占已确认",
        );
        Ok(())
    }

    pub fn handle_claim_hal_failure(
        &mut self,
        device_id: &DeviceId,
        owner_pid: u32,
        epoch: u64,
        os_status: i32,
        foreign_pid: Option<u32>,
        now_ms: u64,
    ) -> Result<HogOwnershipState, HogModeError> {
        let key = device_id.0.clone();
        let max_retries = self.policy.max_claim_retries;
        let allow_fallback = self.policy.allow_fallback_to_shared;
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, now_ms)?;

        let (expected_pid, expected_epoch, requested_at_ms, attempt) = match &record.state {
            HogOwnershipState::ClaimPending {
                owner_pid,
                epoch,
                requested_at_ms,
                attempt,
            } => (*owner_pid, *epoch, *requested_at_ms, *attempt),
            _ => {
                return Err(HogModeError::InvalidStateTransition {
                    device_id: key,
                    action: "处理独占抢占失败",
                });
            }
        };

        if expected_pid != owner_pid {
            return Err(HogModeError::OwnerMismatch {
                device_id: key,
                expected_pid,
                actual_pid: owner_pid,
            });
        }
        if expected_epoch != epoch {
            return Err(HogModeError::EpochMismatch {
                device_id: key,
                expected_epoch,
                actual_epoch: epoch,
            });
        }

        let outcome = classify_os_status(os_status);
        record.last_updated_ms = now_ms;

        if let Some(peer_pid) = foreign_pid.filter(|pid| *pid > 0 && *pid != owner_pid) {
            let next_state = HogOwnershipState::HeldByForeignProcess {
                foreign_pid: peer_pid,
                detected_at_ms: now_ms,
            };
            record.state = next_state.clone();
            self.push_audit(
                key,
                epoch,
                Some(peer_pid),
                now_ms,
                HogAuditKind::ForeignOwnerDetected,
                "检测到设备正被外部进程独占",
            );
            return Ok(next_state);
        }

        if outcome.is_retryable() && attempt < max_retries {
            let next_state = HogOwnershipState::ClaimPending {
                owner_pid,
                epoch,
                requested_at_ms,
                attempt: attempt.saturating_add(1),
            };
            record.state = next_state.clone();
            self.push_audit(
                key,
                epoch,
                Some(owner_pid),
                now_ms,
                HogAuditKind::ClaimRetried,
                "设备忙，已安排重试独占抢占",
            );
            return Ok(next_state);
        }

        if allow_fallback {
            let reason = if outcome.is_retryable() {
                HogFallbackReason::MaxRetriesExceeded
            } else {
                HogFallbackReason::HalPropertyRejected
            };
            let next_state = HogOwnershipState::FallbackShared {
                reason,
                entered_at_ms: now_ms,
                epoch,
            };
            record.state = next_state.clone();
            self.push_audit(
                key,
                epoch,
                Some(owner_pid),
                now_ms,
                HogAuditKind::FallbackEntered,
                outcome.description_zh(),
            );
            Ok(next_state)
        } else {
            let next_state = HogOwnershipState::Faulted {
                last_error_code: os_status,
                occurred_at_ms: now_ms,
            };
            record.state = next_state.clone();
            self.push_audit(
                key,
                epoch,
                Some(owner_pid),
                now_ms,
                HogAuditKind::ClaimRejected,
                outcome.description_zh(),
            );
            Ok(next_state)
        }
    }

    pub fn record_heartbeat(
        &mut self,
        device_id: &DeviceId,
        owner_pid: u32,
        epoch: u64,
        now_ms: u64,
    ) -> Result<(), HogModeError> {
        let key = device_id.0.clone();
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, now_ms)?;

        match &mut record.state {
            HogOwnershipState::ExclusiveOwned {
                owner_pid: expected_pid,
                epoch: expected_epoch,
                last_heartbeat_ms,
                ..
            } => {
                if *expected_pid != owner_pid {
                    return Err(HogModeError::OwnerMismatch {
                        device_id: key,
                        expected_pid: *expected_pid,
                        actual_pid: owner_pid,
                    });
                }
                if *expected_epoch != epoch {
                    return Err(HogModeError::EpochMismatch {
                        device_id: key,
                        expected_epoch: *expected_epoch,
                        actual_epoch: epoch,
                    });
                }
                *last_heartbeat_ms = now_ms;
                record.last_updated_ms = now_ms;
            }
            _ => {
                return Err(HogModeError::InvalidStateTransition {
                    device_id: key,
                    action: "续期独占租约心跳",
                });
            }
        }
        self.push_audit(
            key,
            epoch,
            Some(owner_pid),
            now_ms,
            HogAuditKind::HeartbeatUpdated,
            "独占租约心跳已更新",
        );
        Ok(())
    }

    pub fn begin_release(&mut self, req: HogReleaseRequest) -> Result<(), HogModeError> {
        let key = req.device_id.0.clone();
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, req.now_ms)?;

        match &record.state {
            HogOwnershipState::ExclusiveOwned {
                owner_pid: expected_pid,
                epoch: expected_epoch,
                ..
            } => {
                if *expected_pid != req.owner_pid {
                    return Err(HogModeError::OwnerMismatch {
                        device_id: key,
                        expected_pid: *expected_pid,
                        actual_pid: req.owner_pid,
                    });
                }
                if *expected_epoch != req.epoch {
                    return Err(HogModeError::EpochMismatch {
                        device_id: key,
                        expected_epoch: *expected_epoch,
                        actual_epoch: req.epoch,
                    });
                }
                record.last_updated_ms = req.now_ms;
                record.state = HogOwnershipState::ReleasePending {
                    owner_pid: req.owner_pid,
                    epoch: req.epoch,
                    requested_at_ms: req.now_ms,
                };
            }
            _ => {
                return Err(HogModeError::InvalidStateTransition {
                    device_id: key,
                    action: "发起独占释放",
                });
            }
        }
        self.push_audit(
            key,
            req.epoch,
            Some(req.owner_pid),
            req.now_ms,
            HogAuditKind::ReleaseRequested,
            "发起 CoreAudio 独占模式释放请求",
        );
        Ok(())
    }

    pub fn confirm_release(
        &mut self,
        device_id: &DeviceId,
        owner_pid: u32,
        epoch: u64,
        now_ms: u64,
    ) -> Result<(), HogModeError> {
        let key = device_id.0.clone();
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, now_ms)?;

        match &record.state {
            HogOwnershipState::ReleasePending {
                owner_pid: expected_pid,
                epoch: expected_epoch,
                ..
            } => {
                if *expected_pid != owner_pid {
                    return Err(HogModeError::OwnerMismatch {
                        device_id: key,
                        expected_pid: *expected_pid,
                        actual_pid: owner_pid,
                    });
                }
                if *expected_epoch != epoch {
                    return Err(HogModeError::EpochMismatch {
                        device_id: key,
                        expected_epoch: *expected_epoch,
                        actual_epoch: epoch,
                    });
                }
                record.last_updated_ms = now_ms;
                record.state = HogOwnershipState::Shared;
            }
            _ => {
                return Err(HogModeError::InvalidStateTransition {
                    device_id: key,
                    action: "确认独占释放",
                });
            }
        }
        self.remove_pid_index(owner_pid, &key);
        self.push_audit(
            key,
            epoch,
            Some(owner_pid),
            now_ms,
            HogAuditKind::ReleaseConfirmed,
            "CoreAudio 独占模式已释放并恢复共享",
        );
        Ok(())
    }

    pub fn report_process_crash(
        &mut self,
        crashed_pid: u32,
        now_ms: u64,
    ) -> Vec<CrashFallbackReport> {
        let mut reports = Vec::new();
        let mut affected_keys = Vec::new();

        for (key, record) in &mut self.devices {
            let epoch_opt = match &record.state {
                HogOwnershipState::ClaimPending {
                    owner_pid, epoch, ..
                }
                | HogOwnershipState::ExclusiveOwned {
                    owner_pid, epoch, ..
                }
                | HogOwnershipState::ReleasePending {
                    owner_pid, epoch, ..
                } if *owner_pid == crashed_pid => Some(*epoch),
                _ => None,
            };
            if let Some(epoch) = epoch_opt {
                if now_ms >= record.last_updated_ms {
                    record.last_updated_ms = now_ms;
                }
                let next_state = HogOwnershipState::CrashRecoveryPending {
                    crashed_pid,
                    epoch,
                    detected_at_ms: now_ms,
                };
                record.state = next_state.clone();
                affected_keys.push((key.clone(), epoch));
                reports.push(CrashFallbackReport {
                    device_id: record.device_id.clone(),
                    crashed_pid,
                    epoch,
                    reason: HogFallbackReason::OwnerProcessCrashed,
                    detected_at_ms: now_ms,
                    next_state,
                });
            }
        }

        for (key, epoch) in affected_keys {
            self.remove_pid_index(crashed_pid, &key);
            self.push_audit(
                key,
                epoch,
                Some(crashed_pid),
                now_ms,
                HogAuditKind::CrashDetected,
                "检测到独占进程崩溃，已进入恢复待办状态",
            );
        }

        reports
    }

    pub fn sweep_stale_leases(&mut self, now_ms: u64) -> Vec<CrashFallbackReport> {
        let claim_timeout = self.policy.claim_timeout_ms;
        let crash_grace = self.policy.crash_grace_ms;
        let mut reports = Vec::new();
        let mut pending_audits = Vec::new();

        for (key, record) in &mut self.devices {
            match &record.state {
                HogOwnershipState::ClaimPending {
                    owner_pid,
                    epoch,
                    requested_at_ms,
                    ..
                } if now_ms.saturating_sub(*requested_at_ms) >= claim_timeout => {
                    let pid = *owner_pid;
                    let ep = *epoch;
                    let next_state = HogOwnershipState::FallbackShared {
                        reason: HogFallbackReason::ClaimTimeout,
                        entered_at_ms: now_ms,
                        epoch: ep,
                    };
                    record.state = next_state.clone();
                    record.last_updated_ms = now_ms;
                    pending_audits.push((
                        key.clone(),
                        ep,
                        pid,
                        HogAuditKind::FallbackEntered,
                        "独占抢占超时，已自动回退共享模式",
                        false,
                    ));
                    reports.push(CrashFallbackReport {
                        device_id: record.device_id.clone(),
                        crashed_pid: pid,
                        epoch: ep,
                        reason: HogFallbackReason::ClaimTimeout,
                        detected_at_ms: now_ms,
                        next_state,
                    });
                }
                HogOwnershipState::ExclusiveOwned {
                    owner_pid,
                    epoch,
                    last_heartbeat_ms,
                    ..
                } if now_ms.saturating_sub(*last_heartbeat_ms) >= crash_grace => {
                    let pid = *owner_pid;
                    let ep = *epoch;
                    let next_state = HogOwnershipState::CrashRecoveryPending {
                        crashed_pid: pid,
                        epoch: ep,
                        detected_at_ms: now_ms,
                    };
                    record.state = next_state.clone();
                    record.last_updated_ms = now_ms;
                    pending_audits.push((
                        key.clone(),
                        ep,
                        pid,
                        HogAuditKind::RecoveryStarted,
                        "独占租约心跳超时，已启动崩溃回退流程",
                        true,
                    ));
                    reports.push(CrashFallbackReport {
                        device_id: record.device_id.clone(),
                        crashed_pid: pid,
                        epoch: ep,
                        reason: HogFallbackReason::HeartbeatExpired,
                        detected_at_ms: now_ms,
                        next_state,
                    });
                }
                _ => {}
            }
        }

        for (key, epoch, pid, kind, detail, remove_idx) in pending_audits {
            if remove_idx {
                self.remove_pid_index(pid, &key);
            }
            self.push_audit(key, epoch, Some(pid), now_ms, kind, detail);
        }

        reports
    }

    pub fn complete_crash_recovery(
        &mut self,
        device_id: &DeviceId,
        epoch: u64,
        recover_to_shared: bool,
        now_ms: u64,
    ) -> Result<(), HogModeError> {
        let key = device_id.0.clone();
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, now_ms)?;

        let (crashed_pid, expected_epoch) = match &record.state {
            HogOwnershipState::CrashRecoveryPending {
                crashed_pid, epoch, ..
            } => (*crashed_pid, *epoch),
            _ => {
                return Err(HogModeError::InvalidStateTransition {
                    device_id: key,
                    action: "完成崩溃恢复",
                });
            }
        };
        if expected_epoch != epoch {
            return Err(HogModeError::EpochMismatch {
                device_id: key,
                expected_epoch,
                actual_epoch: epoch,
            });
        }
        record.last_updated_ms = now_ms;
        if recover_to_shared {
            record.state = HogOwnershipState::Shared;
            self.push_audit(
                key,
                epoch,
                Some(crashed_pid),
                now_ms,
                HogAuditKind::RecoveryCompleted,
                "崩溃恢复完成，设备已回到共享模式",
            );
        } else {
            record.state = HogOwnershipState::FallbackShared {
                reason: HogFallbackReason::OwnerProcessCrashed,
                entered_at_ms: now_ms,
                epoch,
            };
            self.push_audit(
                key,
                epoch,
                Some(crashed_pid),
                now_ms,
                HogAuditKind::FallbackEntered,
                "崩溃恢复降级完成，保持共享回退模式",
            );
        }
        Ok(())
    }

    pub fn notify_foreign_owner_exited(
        &mut self,
        device_id: &DeviceId,
        foreign_pid: u32,
        now_ms: u64,
    ) -> Result<HogOwnershipState, HogModeError> {
        let key = device_id.0.clone();
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, now_ms)?;

        match &record.state {
            HogOwnershipState::HeldByForeignProcess {
                foreign_pid: expected_pid,
                ..
            } => {
                if *expected_pid != foreign_pid {
                    return Err(HogModeError::OwnerMismatch {
                        device_id: key,
                        expected_pid: *expected_pid,
                        actual_pid: foreign_pid,
                    });
                }
                let epoch = record.last_epoch;
                record.last_updated_ms = now_ms;
                let next_state = HogOwnershipState::Shared;
                record.state = next_state.clone();
                self.push_audit(
                    key,
                    epoch,
                    Some(foreign_pid),
                    now_ms,
                    HogAuditKind::ForeignOwnerExited,
                    "外部独占进程已退出，设备已恢复可抢占共享状态",
                );
                Ok(next_state)
            }
            _ => Err(HogModeError::InvalidStateTransition {
                device_id: key,
                action: "处理外部独占进程退出",
            }),
        }
    }

    pub fn reset_faulted_device(
        &mut self,
        device_id: &DeviceId,
        now_ms: u64,
    ) -> Result<(), HogModeError> {
        let key = device_id.0.clone();
        let record = self
            .devices
            .get_mut(&key)
            .ok_or_else(|| HogModeError::DeviceNotFound {
                device_id: key.clone(),
            })?;
        check_timestamp(&key, record.last_updated_ms, now_ms)?;

        match &record.state {
            HogOwnershipState::Faulted { .. } => {
                let epoch = record.last_epoch;
                record.last_updated_ms = now_ms;
                record.state = HogOwnershipState::Shared;
                self.push_audit(
                    key,
                    epoch,
                    None,
                    now_ms,
                    HogAuditKind::ResetToShared,
                    "故障设备已人工复位到共享状态",
                );
                Ok(())
            }
            _ => Err(HogModeError::InvalidStateTransition {
                device_id: key,
                action: "复位故障设备",
            }),
        }
    }

    pub fn plan_shutdown_release(&self, owner_pid: u32, now_ms: u64) -> Vec<HogReleaseRequest> {
        let mut plan = Vec::new();
        for record in self.devices.values() {
            if let HogOwnershipState::ExclusiveOwned {
                owner_pid: holder,
                epoch,
                ..
            } = &record.state
                && *holder == owner_pid
            {
                plan.push(HogReleaseRequest {
                    device_id: record.device_id.clone(),
                    owner_pid,
                    epoch: *epoch,
                    now_ms,
                });
            }
        }
        plan
    }

    pub fn summary(&self) -> HogCoordinatorSummary {
        let mut summary = HogCoordinatorSummary {
            total_devices: self.devices.len(),
            shared_count: 0,
            claim_pending_count: 0,
            exclusive_owned_count: 0,
            release_pending_count: 0,
            foreign_held_count: 0,
            crash_recovery_count: 0,
            fallback_shared_count: 0,
            faulted_count: 0,
            active_owner_pids: self.pid_index.keys().copied().collect(),
            audit_event_count: self.audit_log.len(),
        };
        for record in self.devices.values() {
            match record.state {
                HogOwnershipState::Shared => summary.shared_count += 1,
                HogOwnershipState::ClaimPending { .. } => summary.claim_pending_count += 1,
                HogOwnershipState::ExclusiveOwned { .. } => summary.exclusive_owned_count += 1,
                HogOwnershipState::ReleasePending { .. } => summary.release_pending_count += 1,
                HogOwnershipState::HeldByForeignProcess { .. } => summary.foreign_held_count += 1,
                HogOwnershipState::CrashRecoveryPending { .. } => summary.crash_recovery_count += 1,
                HogOwnershipState::FallbackShared { .. } => summary.fallback_shared_count += 1,
                HogOwnershipState::Faulted { .. } => summary.faulted_count += 1,
            }
        }
        summary
    }

    pub fn audit_events(&self) -> &[HogAuditEvent] {
        self.audit_log.as_slice()
    }

    fn add_pid_index(&mut self, pid: u32, device_key: &str) {
        self.pid_index
            .entry(pid)
            .or_default()
            .insert(device_key.to_string());
    }

    fn remove_pid_index(&mut self, pid: u32, device_key: &str) {
        let remove_entry = if let Some(set) = self.pid_index.get_mut(&pid) {
            set.remove(device_key);
            set.is_empty()
        } else {
            false
        };
        if remove_entry {
            self.pid_index.remove(&pid);
        }
    }

    fn push_audit(
        &mut self,
        device_id: String,
        epoch: u64,
        pid: Option<u32>,
        timestamp_ms: u64,
        kind: HogAuditKind,
        detail: impl Into<String>,
    ) {
        if self.audit_log.len() >= self.policy.max_audit_events {
            let overflow = self
                .audit_log
                .len()
                .saturating_sub(self.policy.max_audit_events)
                .saturating_add(1);
            self.audit_log.drain(0..overflow);
        }
        self.audit_log.push(HogAuditEvent {
            device_id,
            epoch,
            pid,
            timestamp_ms,
            kind,
            detail: detail.into(),
        });
    }
}

fn check_timestamp(device_id: &str, last_ms: u64, provided_ms: u64) -> Result<(), HogModeError> {
    if provided_ms < last_ms {
        return Err(HogModeError::TimestampRegression {
            device_id: device_id.to_string(),
            last_ms,
            provided_ms,
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
