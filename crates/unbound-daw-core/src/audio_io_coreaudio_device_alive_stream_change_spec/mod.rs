use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const RAW_DEVICE_DEAD: u32 = 0;
const RAW_DEVICE_ALIVE: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AliveState {
    Dead,
    Alive,
}

impl AliveState {
    pub fn from_raw(raw: u32) -> Result<Self, CoreAudioAliveError> {
        match raw {
            RAW_DEVICE_DEAD => Ok(Self::Dead),
            RAW_DEVICE_ALIVE => Ok(Self::Alive),
            _ => Err(CoreAudioAliveError::InvalidAliveValue { raw }),
        }
    }

    pub fn as_raw(self) -> u32 {
        match self {
            Self::Dead => RAW_DEVICE_DEAD,
            Self::Alive => RAW_DEVICE_ALIVE,
        }
    }

    pub fn is_alive(self) -> bool {
        matches!(self, Self::Alive)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StreamDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FallbackPolicy {
    None,
    PreferredBackup,
    FirstAvailableHealthy,
    SystemDefault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamTopology {
    pub direction: StreamDirection,
    pub buffer_count: u32,
    pub channel_counts: Vec<u32>,
    pub sample_rate_hz: u32,
}

impl StreamTopology {
    pub fn validate(&self) -> Result<(), CoreAudioAliveError> {
        if self.sample_rate_hz == 0 {
            return Err(CoreAudioAliveError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.buffer_count == 0 {
            return Err(CoreAudioAliveError::InvalidBufferCount {
                buffer_count: self.buffer_count,
            });
        }
        if self.channel_counts.len() != self.buffer_count as usize {
            return Err(CoreAudioAliveError::BufferChannelMismatch {
                expected: self.buffer_count,
                actual: self.channel_counts.len(),
            });
        }
        let mut total: u32 = 0;
        for &count in &self.channel_counts {
            if count == 0 {
                return Err(CoreAudioAliveError::ZeroChannelBuffer);
            }
            match total.checked_add(count) {
                Some(sum) => total = sum,
                None => return Err(CoreAudioAliveError::ChannelOverflow),
            }
        }
        Ok(())
    }

    pub fn total_channels(&self) -> Result<u32, CoreAudioAliveError> {
        self.validate()?;
        let mut total: u32 = 0;
        for &count in &self.channel_counts {
            match total.checked_add(count) {
                Some(sum) => total = sum,
                None => return Err(CoreAudioAliveError::ChannelOverflow),
            }
        }
        Ok(total)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceProfile {
    pub device_id: u32,
    pub name: String,
    pub alive_state: AliveState,
    pub input: Option<StreamTopology>,
    pub output: Option<StreamTopology>,
    pub priority: u32,
}

impl DeviceProfile {
    pub fn validate(&self) -> Result<(), CoreAudioAliveError> {
        if self.name.trim().is_empty() {
            return Err(CoreAudioAliveError::EmptyDeviceName);
        }
        if let Some(ref topo) = self.input {
            topo.validate()?;
        }
        if let Some(ref topo) = self.output {
            topo.validate()?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BackoffPolicy {
    pub initial_delay_ms: u64,
    pub max_delay_ms: u64,
    pub multiplier: u32,
    pub max_attempts: u32,
}

impl BackoffPolicy {
    pub fn validate(&self) -> Result<(), CoreAudioAliveError> {
        if self.initial_delay_ms == 0
            || self.max_delay_ms < self.initial_delay_ms
            || self.multiplier == 0
            || self.max_attempts == 0
        {
            return Err(CoreAudioAliveError::InvalidBackoffConfig);
        }
        Ok(())
    }

    pub fn delay_for_attempt(&self, attempt: u32) -> Result<u64, CoreAudioAliveError> {
        self.validate()?;
        if attempt == 0 || attempt > self.max_attempts {
            return Err(CoreAudioAliveError::AttemptOutOfRange {
                attempt,
                max_attempts: self.max_attempts,
            });
        }
        let mut delay = self.initial_delay_ms;
        let factor = u64::from(self.multiplier);
        let mut step = 1u32;
        while step < attempt {
            delay = delay.saturating_mul(factor);
            if delay >= self.max_delay_ms {
                return Ok(self.max_delay_ms);
            }
            step += 1;
        }
        Ok(delay.min(self.max_delay_ms))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AliveTransition {
    pub device_id: u32,
    pub from: AliveState,
    pub to: AliveState,
    pub requires_recovery: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamChangeEvent {
    pub device_id: u32,
    pub direction: StreamDirection,
    pub old_channels: u32,
    pub new_channels: u32,
    pub topology_changed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryAction {
    NoOp,
    RebuildStream {
        device_id: u32,
        direction: StreamDirection,
        new_channels: u32,
    },
    SwitchToBackup {
        from_device_id: u32,
        to_device_id: u32,
    },
    ScheduleReconnect {
        device_id: u32,
        attempt: u32,
        delay_ms: u64,
    },
    GiveUp {
        device_id: u32,
        attempts: u32,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreAudioAliveError {
    InvalidAliveValue { raw: u32 },
    DeviceNotFound { device_id: u32 },
    DuplicateDevice { device_id: u32 },
    EmptyDeviceName,
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidBufferCount { buffer_count: u32 },
    BufferChannelMismatch { expected: u32, actual: usize },
    ZeroChannelBuffer,
    ChannelOverflow,
    InvalidBackoffConfig,
    AttemptOutOfRange { attempt: u32, max_attempts: u32 },
    NoBackupAvailable { device_id: u32 },
    BackupNotAlive { device_id: u32 },
}

impl fmt::Display for CoreAudioAliveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidAliveValue { raw } => {
                write!(f, "非法的设备存活状态原始值：{raw}，仅允许 0 或 1")
            }
            Self::DeviceNotFound { device_id } => {
                write!(f, "未找到编号为 {device_id} 的音频设备")
            }
            Self::DuplicateDevice { device_id } => {
                write!(f, "编号为 {device_id} 的音频设备已存在，禁止重复注册")
            }
            Self::EmptyDeviceName => write!(f, "音频设备名称不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "非法的采样率：{sample_rate_hz}，必须大于 0")
            }
            Self::InvalidBufferCount { buffer_count } => {
                write!(f, "非法的缓冲区数量：{buffer_count}，必须大于 0")
            }
            Self::BufferChannelMismatch { expected, actual } => {
                write!(
                    f,
                    "声道描述数量不匹配：预期 {expected} 个缓冲区，实际 {actual} 个"
                )
            }
            Self::ZeroChannelBuffer => write!(f, "单个缓冲区的声道数必须大于 0"),
            Self::ChannelOverflow => write!(f, "流拓扑声道总数发生整数溢出"),
            Self::InvalidBackoffConfig => {
                write!(f, "退避重连参数非法：初始延迟、倍率与上限均须有效")
            }
            Self::AttemptOutOfRange {
                attempt,
                max_attempts,
            } => {
                write!(
                    f,
                    "重连次数超出范围：当前第 {attempt} 次，最大允许 {max_attempts} 次"
                )
            }
            Self::NoBackupAvailable { device_id } => {
                write!(f, "设备 {device_id} 断连后未找到可用的备用音频设备")
            }
            Self::BackupNotAlive { device_id } => {
                write!(f, "指定备用设备 {device_id} 当前不处于存活状态")
            }
        }
    }
}

impl Error for CoreAudioAliveError {}

#[derive(Debug, Clone)]
pub struct CoreAudioAliveMonitor {
    devices: BTreeMap<u32, DeviceProfile>,
    reconnect_attempts: BTreeMap<u32, u32>,
    excluded_devices: BTreeSet<u32>,
    active_device_id: Option<u32>,
    fallback_policy: FallbackPolicy,
    preferred_backup_id: Option<u32>,
    backoff_policy: BackoffPolicy,
}

impl CoreAudioAliveMonitor {
    pub fn new(
        fallback_policy: FallbackPolicy,
        backoff_policy: BackoffPolicy,
    ) -> Result<Self, CoreAudioAliveError> {
        backoff_policy.validate()?;
        Ok(Self {
            devices: BTreeMap::new(),
            reconnect_attempts: BTreeMap::new(),
            excluded_devices: BTreeSet::new(),
            active_device_id: None,
            fallback_policy,
            preferred_backup_id: None,
            backoff_policy,
        })
    }

    pub fn register_device(&mut self, profile: DeviceProfile) -> Result<(), CoreAudioAliveError> {
        profile.validate()?;
        if self.devices.contains_key(&profile.device_id) {
            return Err(CoreAudioAliveError::DuplicateDevice {
                device_id: profile.device_id,
            });
        }
        let id = profile.device_id;
        self.devices.insert(id, profile);
        self.reconnect_attempts.insert(id, 0);
        Ok(())
    }

    pub fn set_active_device(&mut self, device_id: u32) -> Result<(), CoreAudioAliveError> {
        if !self.devices.contains_key(&device_id) {
            return Err(CoreAudioAliveError::DeviceNotFound { device_id });
        }
        self.active_device_id = Some(device_id);
        Ok(())
    }

    pub fn set_preferred_backup(&mut self, device_id: u32) -> Result<(), CoreAudioAliveError> {
        match self.devices.get(&device_id) {
            Some(profile) => {
                if !profile.alive_state.is_alive() {
                    return Err(CoreAudioAliveError::BackupNotAlive { device_id });
                }
                self.preferred_backup_id = Some(device_id);
                Ok(())
            }
            None => Err(CoreAudioAliveError::DeviceNotFound { device_id }),
        }
    }

    pub fn exclude_device(&mut self, device_id: u32) {
        self.excluded_devices.insert(device_id);
    }

    pub fn clear_exclusion(&mut self, device_id: u32) {
        self.excluded_devices.remove(&device_id);
    }

    pub fn active_device_id(&self) -> Option<u32> {
        self.active_device_id
    }

    pub fn device_alive_state(&self, device_id: u32) -> Result<AliveState, CoreAudioAliveError> {
        match self.devices.get(&device_id) {
            Some(profile) => Ok(profile.alive_state),
            None => Err(CoreAudioAliveError::DeviceNotFound { device_id }),
        }
    }

    pub fn active_reconnect_attempts(&self, device_id: u32) -> Result<u32, CoreAudioAliveError> {
        match self.reconnect_attempts.get(&device_id) {
            Some(&count) => Ok(count),
            None => Err(CoreAudioAliveError::DeviceNotFound { device_id }),
        }
    }

    pub fn reset_reconnect_attempts(&mut self, device_id: u32) -> Result<(), CoreAudioAliveError> {
        match self.reconnect_attempts.get_mut(&device_id) {
            Some(count) => {
                *count = 0;
                Ok(())
            }
            None => Err(CoreAudioAliveError::DeviceNotFound { device_id }),
        }
    }

    pub fn healthy_device_ids(&self) -> BTreeSet<u32> {
        let mut ids = BTreeSet::new();
        for (&id, profile) in &self.devices {
            if profile.alive_state.is_alive() && !self.excluded_devices.contains(&id) {
                ids.insert(id);
            }
        }
        ids
    }

    pub fn update_alive_raw(
        &mut self,
        device_id: u32,
        raw_value: u32,
    ) -> Result<AliveTransition, CoreAudioAliveError> {
        let next_state = AliveState::from_raw(raw_value)?;
        let prev_state = match self.devices.get_mut(&device_id) {
            Some(profile) => {
                let prev = profile.alive_state;
                profile.alive_state = next_state;
                prev
            }
            None => return Err(CoreAudioAliveError::DeviceNotFound { device_id }),
        };
        if next_state.is_alive() {
            if let Some(count) = self.reconnect_attempts.get_mut(&device_id) {
                *count = 0;
            }
        }
        let is_active = self.active_device_id == Some(device_id);
        let requires_recovery = is_active && prev_state.is_alive() && !next_state.is_alive();
        Ok(AliveTransition {
            device_id,
            from: prev_state,
            to: next_state,
            requires_recovery,
        })
    }

    pub fn apply_stream_configuration(
        &mut self,
        device_id: u32,
        topology: StreamTopology,
    ) -> Result<StreamChangeEvent, CoreAudioAliveError> {
        let new_channels = topology.total_channels()?;
        let direction = topology.direction;
        let profile = match self.devices.get_mut(&device_id) {
            Some(p) => p,
            None => return Err(CoreAudioAliveError::DeviceNotFound { device_id }),
        };
        let slot = match direction {
            StreamDirection::Input => &mut profile.input,
            StreamDirection::Output => &mut profile.output,
        };
        let old_channels = match slot {
            Some(prev) => prev.total_channels()?,
            None => 0,
        };
        let topology_changed = match slot {
            Some(prev) => *prev != topology,
            None => true,
        };
        *slot = Some(topology);
        Ok(StreamChangeEvent {
            device_id,
            direction,
            old_channels,
            new_channels,
            topology_changed,
        })
    }

    pub fn plan_recovery_after_disconnect(
        &mut self,
        device_id: u32,
        system_default_id: Option<u32>,
    ) -> Result<RecoveryAction, CoreAudioAliveError> {
        let state = self.device_alive_state(device_id)?;
        if state.is_alive() {
            return Ok(RecoveryAction::NoOp);
        }
        match self.fallback_policy {
            FallbackPolicy::None => self.record_reconnect_failure(device_id),
            FallbackPolicy::PreferredBackup => {
                let candidate = match self.preferred_backup_id {
                    Some(id) => id,
                    None => return Err(CoreAudioAliveError::NoBackupAvailable { device_id }),
                };
                if candidate == device_id || self.excluded_devices.contains(&candidate) {
                    return Err(CoreAudioAliveError::NoBackupAvailable { device_id });
                }
                match self.devices.get(&candidate) {
                    Some(profile) if profile.alive_state.is_alive() => {
                        self.active_device_id = Some(candidate);
                        Ok(RecoveryAction::SwitchToBackup {
                            from_device_id: device_id,
                            to_device_id: candidate,
                        })
                    }
                    Some(_) => Err(CoreAudioAliveError::BackupNotAlive {
                        device_id: candidate,
                    }),
                    None => Err(CoreAudioAliveError::NoBackupAvailable { device_id }),
                }
            }
            FallbackPolicy::FirstAvailableHealthy => {
                let mut best: Option<(u32, u32)> = None;
                for (&id, profile) in &self.devices {
                    if id == device_id
                        || !profile.alive_state.is_alive()
                        || self.excluded_devices.contains(&id)
                    {
                        continue;
                    }
                    match best {
                        None => best = Some((profile.priority, id)),
                        Some((best_priority, best_id)) => {
                            if (profile.priority, id) < (best_priority, best_id) {
                                best = Some((profile.priority, id));
                            }
                        }
                    }
                }
                match best {
                    Some((_, target_id)) => {
                        self.active_device_id = Some(target_id);
                        Ok(RecoveryAction::SwitchToBackup {
                            from_device_id: device_id,
                            to_device_id: target_id,
                        })
                    }
                    None => Err(CoreAudioAliveError::NoBackupAvailable { device_id }),
                }
            }
            FallbackPolicy::SystemDefault => {
                let target_id = match system_default_id {
                    Some(id) => id,
                    None => return Err(CoreAudioAliveError::NoBackupAvailable { device_id }),
                };
                if target_id == device_id || self.excluded_devices.contains(&target_id) {
                    return Err(CoreAudioAliveError::NoBackupAvailable { device_id });
                }
                match self.devices.get(&target_id) {
                    Some(profile) if profile.alive_state.is_alive() => {
                        self.active_device_id = Some(target_id);
                        Ok(RecoveryAction::SwitchToBackup {
                            from_device_id: device_id,
                            to_device_id: target_id,
                        })
                    }
                    Some(_) => Err(CoreAudioAliveError::BackupNotAlive {
                        device_id: target_id,
                    }),
                    None => Err(CoreAudioAliveError::DeviceNotFound {
                        device_id: target_id,
                    }),
                }
            }
        }
    }

    pub fn record_reconnect_failure(
        &mut self,
        device_id: u32,
    ) -> Result<RecoveryAction, CoreAudioAliveError> {
        let attempts = match self.reconnect_attempts.get_mut(&device_id) {
            Some(count) => {
                let next = count.saturating_add(1);
                *count = next;
                next
            }
            None => return Err(CoreAudioAliveError::DeviceNotFound { device_id }),
        };
        if attempts > self.backoff_policy.max_attempts {
            return Ok(RecoveryAction::GiveUp {
                device_id,
                attempts,
            });
        }
        let delay_ms = self.backoff_policy.delay_for_attempt(attempts)?;
        Ok(RecoveryAction::ScheduleReconnect {
            device_id,
            attempt: attempts,
            delay_ms,
        })
    }
}

#[cfg(test)]
mod tests;
