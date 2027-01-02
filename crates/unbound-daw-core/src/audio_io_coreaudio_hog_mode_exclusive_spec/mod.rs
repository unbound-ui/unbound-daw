use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HogModeError {
    EmptyDeviceId,
    InvalidProcessId,
    DeviceNotFound(String),
    DeviceAlreadyRegistered(String),
    DeviceNotHoggedByCaller {
        device_id: String,
        owner_pid: u32,
        caller_pid: u32,
    },
    HogPreemptionDenied {
        device_id: String,
        owner_pid: u32,
        requester_pid: u32,
    },
    HogModeUnsupported(String),
    UnsupportedSampleRate {
        device_id: String,
        requested_hz: u32,
    },
    SampleRateLockedByOwner {
        device_id: String,
        owner_pid: u32,
        locked_hz: u32,
    },
    SampleRateMismatch {
        device_id: String,
        target_locked_hz: u32,
        actual_hz: u32,
    },
    InvalidRateTable(String),
    LeaseTokenExpired {
        device_id: String,
        token_seq: u64,
        current_seq: u64,
    },
    ProcessStillAlive {
        device_id: String,
        pid: u32,
    },
    AuditInvariantViolated(String),
}

impl HogModeError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyDeviceId => "音频设备标识符不能为空".to_string(),
            Self::InvalidProcessId => "进程标识符必须大于零".to_string(),
            Self::DeviceNotFound(id) => format!("未找到指定的音频设备：{id}"),
            Self::DeviceAlreadyRegistered(id) => format!("音频设备已重复注册：{id}"),
            Self::DeviceNotHoggedByCaller {
                device_id,
                owner_pid,
                caller_pid,
            } => format!(
                "设备 {device_id} 当前由进程 {owner_pid} 独占持有，调用进程 {caller_pid} 无权操作"
            ),
            Self::HogPreemptionDenied {
                device_id,
                owner_pid,
                requester_pid,
            } => format!(
                "设备 {device_id} 正被存活进程 {owner_pid} 独占，拒绝进程 {requester_pid} 抢占"
            ),
            Self::HogModeUnsupported(id) => format!("设备 {id} 不支持独占模式"),
            Self::UnsupportedSampleRate {
                device_id,
                requested_hz,
            } => format!("设备 {device_id} 不支持目标采样率 {requested_hz} Hz"),
            Self::SampleRateLockedByOwner {
                device_id,
                owner_pid,
                locked_hz,
            } => format!(
                "设备 {device_id} 采样率已被独占进程 {owner_pid} 锁定为 {locked_hz} Hz，禁止外部修改"
            ),
            Self::SampleRateMismatch {
                device_id,
                target_locked_hz,
                actual_hz,
            } => format!(
                "设备 {device_id} 采样率校验不一致：预期 {target_locked_hz} Hz，实际 {actual_hz} Hz"
            ),
            Self::InvalidRateTable(id) => format!("设备 {id} 的采样率支持列表为空或包含非法零值"),
            Self::LeaseTokenExpired {
                device_id,
                token_seq,
                current_seq,
            } => format!(
                "设备 {device_id} 的独占租约令牌已失效：令牌序号 {token_seq}，当前序号 {current_seq}"
            ),
            Self::ProcessStillAlive { device_id, pid } => {
                format!("设备 {device_id} 的持有进程 {pid} 仍在运行，不能按异常退出回收")
            }
            Self::AuditInvariantViolated(detail) => format!("独占模式状态不变量被破坏：{detail}"),
        }
    }
}

impl fmt::Display for HogModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl core::error::Error for HogModeError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HogOwnershipState {
    Shared,
    Owned { owner_pid: u32, lease_seq: u64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreemptionPolicy {
    RejectWhenOwned,
    AllowWhenOwnerExited,
    AllowForcePreempt,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SampleRateLockMode {
    Unlocked,
    SoftPreferred,
    HardLocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HogDeviceDescriptor {
    pub device_id: String,
    pub display_name: String,
    pub supports_hog_mode: bool,
    pub nominal_rate_hz: u32,
    pub supported_rates_hz: BTreeSet<u32>,
    pub allow_shared_fallback: bool,
}

impl HogDeviceDescriptor {
    pub fn validate(&self) -> Result<(), HogModeError> {
        if self.device_id.trim().is_empty() {
            return Err(HogModeError::EmptyDeviceId);
        }
        if self.supported_rates_hz.is_empty() || self.supported_rates_hz.contains(&0) {
            return Err(HogModeError::InvalidRateTable(self.device_id.clone()));
        }
        if self.nominal_rate_hz == 0 || !self.supported_rates_hz.contains(&self.nominal_rate_hz) {
            return Err(HogModeError::UnsupportedSampleRate {
                device_id: self.device_id.clone(),
                requested_hz: self.nominal_rate_hz,
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HogLeaseToken {
    pub device_id: String,
    pub owner_pid: u32,
    pub lease_seq: u64,
    pub locked_sample_rate_hz: Option<u32>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HogEventKind {
    Acquired,
    Released,
    Preempted,
    AbnormalExitRecovered,
    SampleRateLocked,
    SampleRateChanged,
    SampleRateUnlocked,
    FallbackToShared,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HogAuditEvent {
    pub seq: u64,
    pub device_id: String,
    pub actor_pid: u32,
    pub target_pid: Option<u32>,
    pub sample_rate_hz: Option<u32>,
    pub kind: HogEventKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HogDeviceSnapshot {
    pub device_id: String,
    pub display_name: String,
    pub ownership: HogOwnershipState,
    pub nominal_rate_hz: u32,
    pub locked_rate_hz: Option<u32>,
    pub lock_mode: SampleRateLockMode,
    pub supports_hog_mode: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HogAuditSummary {
    pub total_devices: usize,
    pub exclusive_devices: usize,
    pub shared_devices: usize,
    pub locked_rate_devices: usize,
    pub total_events: usize,
    pub recovered_exits: usize,
    pub preemption_count: usize,
}

#[derive(Clone, Debug)]
struct CoreAudioHogDeviceState {
    display_name: String,
    supports_hog_mode: bool,
    allow_shared_fallback: bool,
    ownership: HogOwnershipState,
    nominal_rate_hz: u32,
    supported_rates_hz: BTreeSet<u32>,
    locked_rate_hz: Option<u32>,
    lock_mode: SampleRateLockMode,
}

#[derive(Clone, Debug)]
pub struct CoreAudioHogRegistry {
    devices: BTreeMap<String, CoreAudioHogDeviceState>,
    alive_processes: BTreeSet<u32>,
    events: Vec<HogAuditEvent>,
    next_lease_seq: u64,
    next_event_seq: u64,
    max_events: usize,
    recovered_exits: usize,
    preemption_count: usize,
}

impl Default for CoreAudioHogRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CoreAudioHogRegistry {
    pub fn new() -> Self {
        Self::with_max_events(512)
    }

    pub fn with_max_events(max_events: usize) -> Self {
        Self {
            devices: BTreeMap::new(),
            alive_processes: BTreeSet::new(),
            events: Vec::new(),
            next_lease_seq: 1,
            next_event_seq: 1,
            max_events: max_events.max(16),
            recovered_exits: 0,
            preemption_count: 0,
        }
    }

    pub fn register_device(&mut self, descriptor: HogDeviceDescriptor) -> Result<(), HogModeError> {
        descriptor.validate()?;
        if self.devices.contains_key(&descriptor.device_id) {
            return Err(HogModeError::DeviceAlreadyRegistered(descriptor.device_id));
        }
        let state = CoreAudioHogDeviceState {
            display_name: descriptor.display_name,
            supports_hog_mode: descriptor.supports_hog_mode,
            allow_shared_fallback: descriptor.allow_shared_fallback,
            ownership: HogOwnershipState::Shared,
            nominal_rate_hz: descriptor.nominal_rate_hz,
            supported_rates_hz: descriptor.supported_rates_hz,
            locked_rate_hz: None,
            lock_mode: SampleRateLockMode::Unlocked,
        };
        self.devices.insert(descriptor.device_id, state);
        Ok(())
    }

    pub fn register_process(&mut self, pid: u32) -> Result<(), HogModeError> {
        if pid == 0 {
            return Err(HogModeError::InvalidProcessId);
        }
        self.alive_processes.insert(pid);
        Ok(())
    }

    pub fn is_process_alive(&self, pid: u32) -> bool {
        self.alive_processes.contains(&pid)
    }

    pub fn acquire_hog_mode(
        &mut self,
        device_id: &str,
        requester_pid: u32,
        policy: PreemptionPolicy,
        requested_rate_hz: Option<u32>,
        lock_mode: SampleRateLockMode,
    ) -> Result<HogLeaseToken, HogModeError> {
        if requester_pid == 0 {
            return Err(HogModeError::InvalidProcessId);
        }
        self.alive_processes.insert(requester_pid);

        let (supports_hog, allow_fallback, current_ownership, current_rate, supported) = {
            let dev = self
                .devices
                .get(device_id)
                .ok_or_else(|| HogModeError::DeviceNotFound(device_id.to_string()))?;
            (
                dev.supports_hog_mode,
                dev.allow_shared_fallback,
                dev.ownership,
                dev.nominal_rate_hz,
                dev.supported_rates_hz.clone(),
            )
        };

        if !supports_hog {
            if allow_fallback {
                self.record_event(
                    device_id,
                    requester_pid,
                    None,
                    requested_rate_hz.or(Some(current_rate)),
                    HogEventKind::FallbackToShared,
                );
            }
            return Err(HogModeError::HogModeUnsupported(device_id.to_string()));
        }

        let target_rate = match requested_rate_hz {
            Some(r) => r,
            None => current_rate,
        };
        if !supported.contains(&target_rate) {
            return Err(HogModeError::UnsupportedSampleRate {
                device_id: device_id.to_string(),
                requested_hz: target_rate,
            });
        }

        let mut preempted_from: Option<u32> = None;
        let mut stale_recovered = false;

        match current_ownership {
            HogOwnershipState::Shared => {}
            HogOwnershipState::Owned {
                owner_pid,
                lease_seq,
            } if owner_pid == requester_pid => {
                if let Some(dev) = self.devices.get_mut(device_id) {
                    dev.nominal_rate_hz = target_rate;
                    if lock_mode == SampleRateLockMode::Unlocked {
                        dev.locked_rate_hz = None;
                    } else {
                        dev.locked_rate_hz = Some(target_rate);
                    }
                    dev.lock_mode = lock_mode;
                }
                let locked = if lock_mode == SampleRateLockMode::Unlocked {
                    None
                } else {
                    Some(target_rate)
                };
                self.record_event(
                    device_id,
                    requester_pid,
                    None,
                    Some(target_rate),
                    HogEventKind::SampleRateChanged,
                );
                return Ok(HogLeaseToken {
                    device_id: device_id.to_string(),
                    owner_pid: requester_pid,
                    lease_seq,
                    locked_sample_rate_hz: locked,
                });
            }
            HogOwnershipState::Owned { owner_pid, .. } => {
                let owner_alive = self.alive_processes.contains(&owner_pid);
                match policy {
                    PreemptionPolicy::RejectWhenOwned => {
                        return Err(HogModeError::HogPreemptionDenied {
                            device_id: device_id.to_string(),
                            owner_pid,
                            requester_pid,
                        });
                    }
                    PreemptionPolicy::AllowWhenOwnerExited => {
                        if owner_alive {
                            return Err(HogModeError::HogPreemptionDenied {
                                device_id: device_id.to_string(),
                                owner_pid,
                                requester_pid,
                            });
                        }
                        stale_recovered = true;
                        preempted_from = Some(owner_pid);
                    }
                    PreemptionPolicy::AllowForcePreempt => {
                        if !owner_alive {
                            stale_recovered = true;
                        }
                        preempted_from = Some(owner_pid);
                    }
                }
            }
        }

        let new_seq = self.next_lease_seq;
        self.next_lease_seq = self.next_lease_seq.saturating_add(1);
        let locked = if lock_mode == SampleRateLockMode::Unlocked {
            None
        } else {
            Some(target_rate)
        };

        if let Some(dev) = self.devices.get_mut(device_id) {
            dev.ownership = HogOwnershipState::Owned {
                owner_pid: requester_pid,
                lease_seq: new_seq,
            };
            dev.nominal_rate_hz = target_rate;
            dev.locked_rate_hz = locked;
            dev.lock_mode = lock_mode;
        }

        if let Some(former_pid) = preempted_from {
            if stale_recovered {
                self.recovered_exits = self.recovered_exits.saturating_add(1);
                self.record_event(
                    device_id,
                    requester_pid,
                    Some(former_pid),
                    None,
                    HogEventKind::AbnormalExitRecovered,
                );
            } else {
                self.preemption_count = self.preemption_count.saturating_add(1);
                self.record_event(
                    device_id,
                    requester_pid,
                    Some(former_pid),
                    Some(target_rate),
                    HogEventKind::Preempted,
                );
            }
        }

        self.record_event(
            device_id,
            requester_pid,
            preempted_from,
            Some(target_rate),
            HogEventKind::Acquired,
        );

        if locked.is_some() {
            self.record_event(
                device_id,
                requester_pid,
                None,
                locked,
                HogEventKind::SampleRateLocked,
            );
        }

        Ok(HogLeaseToken {
            device_id: device_id.to_string(),
            owner_pid: requester_pid,
            lease_seq: new_seq,
            locked_sample_rate_hz: locked,
        })
    }

    pub fn release_hog_mode(&mut self, token: &HogLeaseToken) -> Result<(), HogModeError> {
        let current_ownership = {
            let dev = self
                .devices
                .get(&token.device_id)
                .ok_or_else(|| HogModeError::DeviceNotFound(token.device_id.clone()))?;
            dev.ownership
        };

        match current_ownership {
            HogOwnershipState::Shared => {
                return Err(HogModeError::LeaseTokenExpired {
                    device_id: token.device_id.clone(),
                    token_seq: token.lease_seq,
                    current_seq: 0,
                });
            }
            HogOwnershipState::Owned {
                owner_pid,
                lease_seq,
            } => {
                if owner_pid != token.owner_pid {
                    return Err(HogModeError::DeviceNotHoggedByCaller {
                        device_id: token.device_id.clone(),
                        owner_pid,
                        caller_pid: token.owner_pid,
                    });
                }
                if lease_seq != token.lease_seq {
                    return Err(HogModeError::LeaseTokenExpired {
                        device_id: token.device_id.clone(),
                        token_seq: token.lease_seq,
                        current_seq: lease_seq,
                    });
                }
            }
        }

        let had_lock = if let Some(dev) = self.devices.get_mut(&token.device_id) {
            let locked = dev.locked_rate_hz.is_some();
            dev.ownership = HogOwnershipState::Shared;
            dev.locked_rate_hz = None;
            dev.lock_mode = SampleRateLockMode::Unlocked;
            locked
        } else {
            false
        };

        if had_lock {
            self.record_event(
                &token.device_id,
                token.owner_pid,
                None,
                None,
                HogEventKind::SampleRateUnlocked,
            );
        }
        self.record_event(
            &token.device_id,
            token.owner_pid,
            None,
            None,
            HogEventKind::Released,
        );
        Ok(())
    }

    pub fn report_process_exit(&mut self, exited_pid: u32) -> Vec<String> {
        self.alive_processes.remove(&exited_pid);
        let mut recovered = Vec::new();
        for (device_id, dev) in &mut self.devices {
            if let HogOwnershipState::Owned { owner_pid, .. } = dev.ownership
                && owner_pid == exited_pid
            {
                let had_lock = dev.locked_rate_hz.is_some();
                dev.ownership = HogOwnershipState::Shared;
                dev.locked_rate_hz = None;
                dev.lock_mode = SampleRateLockMode::Unlocked;
                recovered.push((device_id.clone(), had_lock));
            }
        }

        let mut recovered_ids = Vec::with_capacity(recovered.len());
        for (device_id, had_lock) in recovered {
            self.recovered_exits = self.recovered_exits.saturating_add(1);
            if had_lock {
                self.record_event(
                    &device_id,
                    exited_pid,
                    None,
                    None,
                    HogEventKind::SampleRateUnlocked,
                );
            }
            self.record_event(
                &device_id,
                exited_pid,
                None,
                None,
                HogEventKind::AbnormalExitRecovered,
            );
            recovered_ids.push(device_id);
        }
        recovered_ids
    }

    pub fn recover_stale_device(&mut self, device_id: &str) -> Result<bool, HogModeError> {
        let owner_pid_opt = {
            let dev = self
                .devices
                .get(device_id)
                .ok_or_else(|| HogModeError::DeviceNotFound(device_id.to_string()))?;
            match dev.ownership {
                HogOwnershipState::Shared => None,
                HogOwnershipState::Owned { owner_pid, .. } => Some(owner_pid),
            }
        };

        let Some(owner_pid) = owner_pid_opt else {
            return Ok(false);
        };

        if self.alive_processes.contains(&owner_pid) {
            return Err(HogModeError::ProcessStillAlive {
                device_id: device_id.to_string(),
                pid: owner_pid,
            });
        }

        let had_lock = if let Some(dev) = self.devices.get_mut(device_id) {
            let locked = dev.locked_rate_hz.is_some();
            dev.ownership = HogOwnershipState::Shared;
            dev.locked_rate_hz = None;
            dev.lock_mode = SampleRateLockMode::Unlocked;
            locked
        } else {
            false
        };

        self.recovered_exits = self.recovered_exits.saturating_add(1);
        if had_lock {
            self.record_event(
                device_id,
                owner_pid,
                None,
                None,
                HogEventKind::SampleRateUnlocked,
            );
        }
        self.record_event(
            device_id,
            owner_pid,
            None,
            None,
            HogEventKind::AbnormalExitRecovered,
        );
        Ok(true)
    }

    pub fn set_sample_rate(
        &mut self,
        device_id: &str,
        caller_pid: u32,
        new_rate_hz: u32,
    ) -> Result<(), HogModeError> {
        if caller_pid == 0 {
            return Err(HogModeError::InvalidProcessId);
        }

        {
            let dev = self
                .devices
                .get(device_id)
                .ok_or_else(|| HogModeError::DeviceNotFound(device_id.to_string()))?;
            if !dev.supported_rates_hz.contains(&new_rate_hz) {
                return Err(HogModeError::UnsupportedSampleRate {
                    device_id: device_id.to_string(),
                    requested_hz: new_rate_hz,
                });
            }
            if let HogOwnershipState::Owned { owner_pid, .. } = dev.ownership
                && owner_pid != caller_pid
            {
                if let Some(locked_hz) = dev.locked_rate_hz
                    && dev.lock_mode == SampleRateLockMode::HardLocked
                {
                    return Err(HogModeError::SampleRateLockedByOwner {
                        device_id: device_id.to_string(),
                        owner_pid,
                        locked_hz,
                    });
                }
                return Err(HogModeError::DeviceNotHoggedByCaller {
                    device_id: device_id.to_string(),
                    owner_pid,
                    caller_pid,
                });
            }
        }

        if let Some(dev) = self.devices.get_mut(device_id) {
            dev.nominal_rate_hz = new_rate_hz;
            if dev.lock_mode != SampleRateLockMode::Unlocked {
                dev.locked_rate_hz = Some(new_rate_hz);
            }
        }
        self.record_event(
            device_id,
            caller_pid,
            None,
            Some(new_rate_hz),
            HogEventKind::SampleRateChanged,
        );
        Ok(())
    }

    pub fn lock_sample_rate(
        &mut self,
        token: &HogLeaseToken,
        rate_hz: u32,
        mode: SampleRateLockMode,
    ) -> Result<(), HogModeError> {
        {
            let dev = self
                .devices
                .get(&token.device_id)
                .ok_or_else(|| HogModeError::DeviceNotFound(token.device_id.clone()))?;
            match dev.ownership {
                HogOwnershipState::Shared => {
                    return Err(HogModeError::LeaseTokenExpired {
                        device_id: token.device_id.clone(),
                        token_seq: token.lease_seq,
                        current_seq: 0,
                    });
                }
                HogOwnershipState::Owned {
                    owner_pid,
                    lease_seq,
                } => {
                    if owner_pid != token.owner_pid {
                        return Err(HogModeError::DeviceNotHoggedByCaller {
                            device_id: token.device_id.clone(),
                            owner_pid,
                            caller_pid: token.owner_pid,
                        });
                    }
                    if lease_seq != token.lease_seq {
                        return Err(HogModeError::LeaseTokenExpired {
                            device_id: token.device_id.clone(),
                            token_seq: token.lease_seq,
                            current_seq: lease_seq,
                        });
                    }
                }
            }
            if !dev.supported_rates_hz.contains(&rate_hz) {
                return Err(HogModeError::UnsupportedSampleRate {
                    device_id: token.device_id.clone(),
                    requested_hz: rate_hz,
                });
            }
        }

        if let Some(dev) = self.devices.get_mut(&token.device_id) {
            dev.nominal_rate_hz = rate_hz;
            dev.lock_mode = mode;
            dev.locked_rate_hz = if mode == SampleRateLockMode::Unlocked {
                None
            } else {
                Some(rate_hz)
            };
        }

        let event_kind = if mode == SampleRateLockMode::Unlocked {
            HogEventKind::SampleRateUnlocked
        } else {
            HogEventKind::SampleRateLocked
        };
        self.record_event(
            &token.device_id,
            token.owner_pid,
            None,
            Some(rate_hz),
            event_kind,
        );
        Ok(())
    }

    pub fn query_hog_owner(&self, device_id: &str) -> Result<Option<u32>, HogModeError> {
        let dev = self
            .devices
            .get(device_id)
            .ok_or_else(|| HogModeError::DeviceNotFound(device_id.to_string()))?;
        Ok(match dev.ownership {
            HogOwnershipState::Shared => None,
            HogOwnershipState::Owned { owner_pid, .. } => Some(owner_pid),
        })
    }

    pub fn query_hog_owner_raw(&self, device_id: &str) -> Result<i32, HogModeError> {
        match self.query_hog_owner(device_id)? {
            None => Ok(-1),
            Some(pid) => Ok(match i32::try_from(pid) {
                Ok(v) => v,
                Err(_) => -1,
            }),
        }
    }

    pub fn verify_device_rate_lock(
        &self,
        device_id: &str,
        observed_hz: u32,
    ) -> Result<(), HogModeError> {
        let dev = self
            .devices
            .get(device_id)
            .ok_or_else(|| HogModeError::DeviceNotFound(device_id.to_string()))?;
        if let Some(target_locked_hz) = dev.locked_rate_hz
            && observed_hz != target_locked_hz
        {
            return Err(HogModeError::SampleRateMismatch {
                device_id: device_id.to_string(),
                target_locked_hz,
                actual_hz: observed_hz,
            });
        }
        Ok(())
    }

    pub fn snapshot_device(&self, device_id: &str) -> Result<HogDeviceSnapshot, HogModeError> {
        let dev = self
            .devices
            .get(device_id)
            .ok_or_else(|| HogModeError::DeviceNotFound(device_id.to_string()))?;
        Ok(HogDeviceSnapshot {
            device_id: device_id.to_string(),
            display_name: dev.display_name.clone(),
            ownership: dev.ownership,
            nominal_rate_hz: dev.nominal_rate_hz,
            locked_rate_hz: dev.locked_rate_hz,
            lock_mode: dev.lock_mode,
            supports_hog_mode: dev.supports_hog_mode,
        })
    }

    pub fn verify_invariants(&self) -> Result<(), HogModeError> {
        for (device_id, dev) in &self.devices {
            if dev.supported_rates_hz.is_empty() || dev.supported_rates_hz.contains(&0) {
                return Err(HogModeError::AuditInvariantViolated(format!(
                    "设备 {device_id} 存在非法采样率支持表"
                )));
            }
            if !dev.supported_rates_hz.contains(&dev.nominal_rate_hz) {
                return Err(HogModeError::AuditInvariantViolated(format!(
                    "设备 {device_id} 当前采样率不在支持列表内"
                )));
            }
            match dev.ownership {
                HogOwnershipState::Shared => {
                    if dev.locked_rate_hz.is_some() || dev.lock_mode != SampleRateLockMode::Unlocked
                    {
                        return Err(HogModeError::AuditInvariantViolated(format!(
                            "共享设备 {device_id} 不应保留采样率锁"
                        )));
                    }
                }
                HogOwnershipState::Owned {
                    owner_pid,
                    lease_seq,
                } => {
                    if owner_pid == 0 || lease_seq == 0 {
                        return Err(HogModeError::AuditInvariantViolated(format!(
                            "独占设备 {device_id} 的持有进程或租约序号非法"
                        )));
                    }
                    if !dev.supports_hog_mode {
                        return Err(HogModeError::AuditInvariantViolated(format!(
                            "不支持独占模式的设备 {device_id} 处于独占状态"
                        )));
                    }
                }
            }
            if let Some(locked_hz) = dev.locked_rate_hz {
                if !dev.supported_rates_hz.contains(&locked_hz) {
                    return Err(HogModeError::AuditInvariantViolated(format!(
                        "设备 {device_id} 锁定采样率不在支持列表内"
                    )));
                }
                if dev.nominal_rate_hz != locked_hz {
                    return Err(HogModeError::AuditInvariantViolated(format!(
                        "设备 {device_id} 当前采样率与锁定值不一致"
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn audit_summary(&self) -> HogAuditSummary {
        let mut exclusive_devices = 0usize;
        let mut shared_devices = 0usize;
        let mut locked_rate_devices = 0usize;

        for dev in self.devices.values() {
            match dev.ownership {
                HogOwnershipState::Shared => shared_devices += 1,
                HogOwnershipState::Owned { .. } => exclusive_devices += 1,
            }
            if dev.locked_rate_hz.is_some() {
                locked_rate_devices += 1;
            }
        }

        HogAuditSummary {
            total_devices: self.devices.len(),
            exclusive_devices,
            shared_devices,
            locked_rate_devices,
            total_events: self.events.len(),
            recovered_exits: self.recovered_exits,
            preemption_count: self.preemption_count,
        }
    }

    pub fn events(&self) -> &[HogAuditEvent] {
        &self.events
    }

    pub fn snapshot_digest(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0100_0000_01b3;
        for (device_id, dev) in &self.devices {
            for byte in device_id.bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
            let (tag, pid, seq): (u8, u32, u64) = match dev.ownership {
                HogOwnershipState::Shared => (0, 0, 0),
                HogOwnershipState::Owned {
                    owner_pid,
                    lease_seq,
                } => (1, owner_pid, lease_seq),
            };
            for byte in [tag] {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
            for byte in pid.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
            for byte in seq.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
            for byte in dev.nominal_rate_hz.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
            let locked = match dev.locked_rate_hz {
                Some(r) => r,
                None => 0,
            };
            for byte in locked.to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(prime);
            }
        }
        hash
    }

    fn record_event(
        &mut self,
        device_id: &str,
        actor_pid: u32,
        target_pid: Option<u32>,
        sample_rate_hz: Option<u32>,
        kind: HogEventKind,
    ) {
        if self.events.len() >= self.max_events {
            self.events.remove(0);
        }
        let seq = self.next_event_seq;
        self.next_event_seq = self.next_event_seq.saturating_add(1);
        self.events.push(HogAuditEvent {
            seq,
            device_id: device_id.to_string(),
            actor_pid,
            target_pid,
            sample_rate_hz,
            kind,
        });
    }
}

#[cfg(test)]
mod tests;
