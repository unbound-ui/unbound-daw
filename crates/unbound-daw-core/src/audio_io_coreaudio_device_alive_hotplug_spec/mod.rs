use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const K_AUDIO_DEVICE_PROPERTY_DEVICE_IS_ALIVE: u32 = 0x6C69_766E;
const K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL: u32 = 0x676C_6F62;
const K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN: u32 = 0;

const DEFAULT_DEBOUNCE_WINDOW_US: u64 = 15_000;
const DEFAULT_MUTE_RAMP_DOWN_FRAMES: u32 = 128;
const DEFAULT_RECONNECT_BACKOFF_MIN_MS: u64 = 100;
const DEFAULT_RECONNECT_BACKOFF_MAX_MS: u64 = 2_000;
const DEFAULT_MAX_RECONNECT_ATTEMPTS: u32 = 8;
const DEFAULT_STALE_POLL_TIMEOUT_US: u64 = 500_000;

const OS_STATUS_NO_ERROR: i32 = 0;
const OS_STATUS_HARDWARE_BAD_DEVICE: i32 = 0x2164_6576;
const OS_STATUS_NOT_RUNNING: i32 = 0x7374_6F70;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreAudioPropertyScope {
    Global,
    Input,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoreAudioPropertyAddress {
    pub selector: u32,
    pub scope: u32,
    pub element: u32,
}

impl CoreAudioPropertyAddress {
    pub fn device_is_alive() -> Self {
        Self {
            selector: K_AUDIO_DEVICE_PROPERTY_DEVICE_IS_ALIVE,
            scope: K_AUDIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            element: K_AUDIO_OBJECT_PROPERTY_ELEMENT_MAIN,
        }
    }

    pub fn is_device_alive_selector(&self) -> bool {
        self.selector == K_AUDIO_DEVICE_PROPERTY_DEVICE_IS_ALIVE
    }

    pub fn validate(&self) -> Result<(), HotplugError> {
        if !self.is_device_alive_selector() {
            return Err(HotplugError::InvalidPropertySelector {
                selector: self.selector,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceRole {
    Output,
    Input,
    Duplex,
}

impl DeviceRole {
    pub fn can_cover(&self, target: DeviceRole) -> bool {
        match (*self, target) {
            (DeviceRole::Duplex, _) => true,
            (DeviceRole::Output, DeviceRole::Output) => true,
            (DeviceRole::Input, DeviceRole::Input) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceAliveFlag {
    Alive,
    NotAlive,
}

impl DeviceAliveFlag {
    pub fn from_raw_u32(value: u32) -> Result<Self, HotplugError> {
        match value {
            1 => Ok(Self::Alive),
            0 => Ok(Self::NotAlive),
            other => Err(HotplugError::InvalidAliveFlagValue { raw: other }),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceConnectionState {
    Active,
    SuspectDisconnecting,
    DisconnectedMuted,
    Reconnecting,
    Rebound,
    Quarantined,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FallbackMutePolicy {
    HardZero,
    LinearRampDown,
    HoldLastThenZero,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugError {
    InvalidPropertySelector {
        selector: u32,
    },
    InvalidAliveFlagValue {
        raw: u32,
    },
    InvalidDeviceId,
    InvalidConfig {
        reason: String,
    },
    DeviceNotRegistered {
        device_id: u32,
    },
    DeviceAlreadyRegistered {
        device_id: u32,
    },
    BufferLengthMismatch {
        expected: usize,
        actual: usize,
    },
    NonFiniteSample {
        channel: usize,
        frame: usize,
    },
    InvalidTransition {
        from: DeviceConnectionState,
        to: DeviceConnectionState,
    },
    ReconnectBudgetExhausted {
        device_id: u32,
        attempts: u32,
    },
    NoFallbackDeviceAvailable,
    TimestampRegression {
        previous_us: u64,
        current_us: u64,
    },
}

impl fmt::Display for HotplugError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPropertySelector { selector } => {
                write!(f, "无效的 CoreAudio 属性选择器: 0x{selector:08X}")
            }
            Self::InvalidAliveFlagValue { raw } => {
                write!(f, "无效的设备存活标志值: {raw}，仅允许 0 或 1")
            }
            Self::InvalidDeviceId => write!(f, "设备标识不能为 0"),
            Self::InvalidConfig { reason } => write!(f, "热插拔检测配置无效: {reason}"),
            Self::DeviceNotRegistered { device_id } => {
                write!(f, "设备 {device_id} 尚未注册")
            }
            Self::DeviceAlreadyRegistered { device_id } => {
                write!(f, "设备 {device_id} 已存在，无法重复注册")
            }
            Self::BufferLengthMismatch { expected, actual } => {
                write!(f, "音频缓冲长度不一致，期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteSample { channel, frame } => {
                write!(f, "检测到非有限采样值，声道 {channel}，帧 {frame}")
            }
            Self::InvalidTransition { from, to } => {
                write!(f, "非法的设备状态迁移: {from:?} -> {to:?}")
            }
            Self::ReconnectBudgetExhausted {
                device_id,
                attempts,
            } => {
                write!(f, "设备 {device_id} 重连次数已耗尽，累计尝试 {attempts} 次")
            }
            Self::NoFallbackDeviceAvailable => write!(f, "没有可用的降级替代音频设备"),
            Self::TimestampRegression {
                previous_us,
                current_us,
            } => {
                write!(
                    f,
                    "事件时间戳发生回退，上次 {previous_us} 微秒，当前 {current_us} 微秒"
                )
            }
        }
    }
}

impl std::error::Error for HotplugError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HotplugDetectionConfig {
    pub debounce_window_us: u64,
    pub mute_ramp_down_frames: u32,
    pub reconnect_backoff_min_ms: u64,
    pub reconnect_backoff_max_ms: u64,
    pub max_reconnect_attempts: u32,
    pub stale_poll_timeout_us: u64,
    pub fallback_policy: FallbackMutePolicy,
    pub auto_failover_to_default: bool,
}

impl Default for HotplugDetectionConfig {
    fn default() -> Self {
        Self {
            debounce_window_us: DEFAULT_DEBOUNCE_WINDOW_US,
            mute_ramp_down_frames: DEFAULT_MUTE_RAMP_DOWN_FRAMES,
            reconnect_backoff_min_ms: DEFAULT_RECONNECT_BACKOFF_MIN_MS,
            reconnect_backoff_max_ms: DEFAULT_RECONNECT_BACKOFF_MAX_MS,
            max_reconnect_attempts: DEFAULT_MAX_RECONNECT_ATTEMPTS,
            stale_poll_timeout_us: DEFAULT_STALE_POLL_TIMEOUT_US,
            fallback_policy: FallbackMutePolicy::LinearRampDown,
            auto_failover_to_default: true,
        }
    }
}

impl HotplugDetectionConfig {
    pub fn validate(&self) -> Result<(), HotplugError> {
        if self.reconnect_backoff_min_ms == 0 {
            return Err(HotplugError::InvalidConfig {
                reason: String::from("最小重连退避时间必须大于 0 毫秒"),
            });
        }
        if self.reconnect_backoff_max_ms < self.reconnect_backoff_min_ms {
            return Err(HotplugError::InvalidConfig {
                reason: String::from("最大重连退避时间不能小于最小重连退避时间"),
            });
        }
        if self.max_reconnect_attempts == 0 {
            return Err(HotplugError::InvalidConfig {
                reason: String::from("最大重连尝试次数必须大于 0"),
            });
        }
        if self.stale_poll_timeout_us == 0 {
            return Err(HotplugError::InvalidConfig {
                reason: String::from("轮询超时阈值必须大于 0 微秒"),
            });
        }
        if self.fallback_policy == FallbackMutePolicy::LinearRampDown
            && self.mute_ramp_down_frames == 0
        {
            return Err(HotplugError::InvalidConfig {
                reason: String::from("线性淡出静音模式下淡出帧数必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceDescriptor {
    pub device_id: u32,
    pub uid: String,
    pub role: DeviceRole,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub is_default_candidate: bool,
    pub priority_rank: u16,
}

impl DeviceDescriptor {
    pub fn validate(&self) -> Result<(), HotplugError> {
        if self.device_id == 0 {
            return Err(HotplugError::InvalidDeviceId);
        }
        if self.uid.trim().is_empty() {
            return Err(HotplugError::InvalidConfig {
                reason: String::from("设备唯一标识不能为空"),
            });
        }
        if self.sample_rate_hz == 0 {
            return Err(HotplugError::InvalidConfig {
                reason: String::from("设备采样率必须大于 0"),
            });
        }
        if self.channel_count == 0 {
            return Err(HotplugError::InvalidConfig {
                reason: String::from("设备声道数必须大于 0"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyAliveEvent {
    pub device_id: u32,
    pub address: CoreAudioPropertyAddress,
    pub alive: DeviceAliveFlag,
    pub os_status: i32,
    pub timestamp_us: u64,
    pub is_listener_callback: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceRuntimeEntry {
    pub descriptor: DeviceDescriptor,
    pub state: DeviceConnectionState,
    pub last_alive_flag: DeviceAliveFlag,
    pub last_event_us: u64,
    pub suspect_since_us: Option<u64>,
    pub disconnected_since_us: Option<u64>,
    pub reconnect_attempts: u32,
    pub consecutive_alive_probes: u32,
    pub mute_engaged: bool,
    pub mute_ramp_remaining_frames: u32,
    pub mute_ramp_total_frames: u32,
    pub last_os_status: i32,
    pub active_fallback_device_id: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HotplugAction {
    NoOp,
    EnterSuspect {
        device_id: u32,
    },
    EngageFallbackMute {
        device_id: u32,
        policy: FallbackMutePolicy,
        ramp_frames: u32,
    },
    RouteToFallbackDevice {
        from_device_id: u32,
        to_device_id: u32,
    },
    ScheduleReconnect {
        device_id: u32,
        attempt: u32,
        delay_ms: u64,
    },
    RestoreActive {
        device_id: u32,
    },
    QuarantineDevice {
        device_id: u32,
        attempts: u32,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HotplugMetrics {
    pub total_events: u64,
    pub listener_disconnects: u64,
    pub os_status_disconnects: u64,
    pub debounced_recoveries: u64,
    pub mute_engagements: u64,
    pub failover_switches: u64,
    pub successful_rebinds: u64,
    pub quarantined_count: u64,
}

#[derive(Debug, Clone)]
pub struct CoreAudioHotplugSpecEngine {
    config: HotplugDetectionConfig,
    devices: BTreeMap<u32, DeviceRuntimeEntry>,
    quarantined_ids: BTreeSet<u32>,
    metrics: HotplugMetrics,
}

impl CoreAudioHotplugSpecEngine {
    pub fn new(config: HotplugDetectionConfig) -> Result<Self, HotplugError> {
        config.validate()?;
        Ok(Self {
            config,
            devices: BTreeMap::new(),
            quarantined_ids: BTreeSet::new(),
            metrics: HotplugMetrics::default(),
        })
    }

    pub fn config(&self) -> &HotplugDetectionConfig {
        &self.config
    }

    pub fn metrics(&self) -> &HotplugMetrics {
        &self.metrics
    }

    pub fn quarantined_devices(&self) -> &BTreeSet<u32> {
        &self.quarantined_ids
    }

    pub fn device_entry(&self, device_id: u32) -> Option<&DeviceRuntimeEntry> {
        self.devices.get(&device_id)
    }

    pub fn register_device(&mut self, descriptor: DeviceDescriptor) -> Result<(), HotplugError> {
        descriptor.validate()?;
        if self.devices.contains_key(&descriptor.device_id) {
            return Err(HotplugError::DeviceAlreadyRegistered {
                device_id: descriptor.device_id,
            });
        }
        let device_id = descriptor.device_id;
        let entry = DeviceRuntimeEntry {
            descriptor,
            state: DeviceConnectionState::Active,
            last_alive_flag: DeviceAliveFlag::Alive,
            last_event_us: 0,
            suspect_since_us: None,
            disconnected_since_us: None,
            reconnect_attempts: 0,
            consecutive_alive_probes: 1,
            mute_engaged: false,
            mute_ramp_remaining_frames: 0,
            mute_ramp_total_frames: 0,
            last_os_status: OS_STATUS_NO_ERROR,
            active_fallback_device_id: None,
        };
        self.devices.insert(device_id, entry);
        Ok(())
    }

    pub fn unregister_device(
        &mut self,
        device_id: u32,
    ) -> Result<DeviceRuntimeEntry, HotplugError> {
        self.quarantined_ids.remove(&device_id);
        self.devices
            .remove(&device_id)
            .ok_or(HotplugError::DeviceNotRegistered { device_id })
    }

    pub fn compute_backoff_delay_ms(&self, attempt: u32) -> u64 {
        let shift = attempt.saturating_sub(1).min(16);
        let factor = 1u64 << shift;
        let raw = self.config.reconnect_backoff_min_ms.saturating_mul(factor);
        raw.min(self.config.reconnect_backoff_max_ms)
    }

    pub fn select_fallback_device(&self, disconnected_id: u32) -> Option<u32> {
        let target_role = self.devices.get(&disconnected_id)?.descriptor.role;
        self.devices
            .values()
            .filter(|entry| {
                entry.descriptor.device_id != disconnected_id
                    && entry.state == DeviceConnectionState::Active
                    && entry.last_alive_flag == DeviceAliveFlag::Alive
                    && !entry.mute_engaged
                    && entry.descriptor.can_cover_role(target_role)
            })
            .min_by_key(|entry| {
                (
                    !entry.descriptor.is_default_candidate,
                    entry.descriptor.priority_rank,
                    entry.descriptor.device_id,
                )
            })
            .map(|entry| entry.descriptor.device_id)
    }

    pub fn process_alive_event(
        &mut self,
        event: PropertyAliveEvent,
    ) -> Result<HotplugAction, HotplugError> {
        event.address.validate()?;
        let fallback_candidate = if self.config.auto_failover_to_default {
            self.select_fallback_device(event.device_id)
        } else {
            None
        };

        let entry =
            self.devices
                .get_mut(&event.device_id)
                .ok_or(HotplugError::DeviceNotRegistered {
                    device_id: event.device_id,
                })?;

        if event.timestamp_us < entry.last_event_us {
            return Err(HotplugError::TimestampRegression {
                previous_us: entry.last_event_us,
                current_us: event.timestamp_us,
            });
        }

        self.metrics.total_events = self.metrics.total_events.saturating_add(1);
        entry.last_event_us = event.timestamp_us;
        entry.last_os_status = event.os_status;

        let is_disconnect_status = matches!(
            event.os_status,
            OS_STATUS_HARDWARE_BAD_DEVICE | OS_STATUS_NOT_RUNNING
        );
        let signaled_dead = event.alive == DeviceAliveFlag::NotAlive || is_disconnect_status;

        if signaled_dead {
            entry.last_alive_flag = DeviceAliveFlag::NotAlive;
            entry.consecutive_alive_probes = 0;

            if event.is_listener_callback {
                self.metrics.listener_disconnects =
                    self.metrics.listener_disconnects.saturating_add(1);
            }
            if is_disconnect_status {
                self.metrics.os_status_disconnects =
                    self.metrics.os_status_disconnects.saturating_add(1);
            }

            match entry.state {
                DeviceConnectionState::Active | DeviceConnectionState::Rebound => {
                    if self.config.debounce_window_us == 0 || is_disconnect_status {
                        return Ok(Self::engage_disconnect_state(
                            entry,
                            &self.config,
                            &mut self.metrics,
                            event.timestamp_us,
                            fallback_candidate,
                        ));
                    }
                    entry.state = DeviceConnectionState::SuspectDisconnecting;
                    entry.suspect_since_us = Some(event.timestamp_us);
                    Ok(HotplugAction::EnterSuspect {
                        device_id: event.device_id,
                    })
                }
                DeviceConnectionState::SuspectDisconnecting => {
                    let suspect_since = entry.suspect_since_us.unwrap_or(event.timestamp_us);
                    let elapsed = event.timestamp_us.saturating_sub(suspect_since);
                    if elapsed >= self.config.debounce_window_us {
                        Ok(Self::engage_disconnect_state(
                            entry,
                            &self.config,
                            &mut self.metrics,
                            event.timestamp_us,
                            fallback_candidate,
                        ))
                    } else {
                        Ok(HotplugAction::NoOp)
                    }
                }
                DeviceConnectionState::DisconnectedMuted
                | DeviceConnectionState::Reconnecting
                | DeviceConnectionState::Quarantined => Ok(HotplugAction::NoOp),
            }
        } else {
            entry.last_alive_flag = DeviceAliveFlag::Alive;
            entry.consecutive_alive_probes = entry.consecutive_alive_probes.saturating_add(1);

            match entry.state {
                DeviceConnectionState::SuspectDisconnecting => {
                    entry.state = DeviceConnectionState::Active;
                    entry.suspect_since_us = None;
                    self.metrics.debounced_recoveries =
                        self.metrics.debounced_recoveries.saturating_add(1);
                    Ok(HotplugAction::RestoreActive {
                        device_id: event.device_id,
                    })
                }
                DeviceConnectionState::DisconnectedMuted | DeviceConnectionState::Reconnecting => {
                    entry.state = DeviceConnectionState::Rebound;
                    entry.suspect_since_us = None;
                    entry.disconnected_since_us = None;
                    entry.mute_engaged = false;
                    entry.mute_ramp_remaining_frames = 0;
                    entry.mute_ramp_total_frames = 0;
                    entry.active_fallback_device_id = None;
                    entry.reconnect_attempts = 0;
                    self.metrics.successful_rebinds =
                        self.metrics.successful_rebinds.saturating_add(1);
                    Ok(HotplugAction::RestoreActive {
                        device_id: event.device_id,
                    })
                }
                DeviceConnectionState::Rebound => {
                    entry.state = DeviceConnectionState::Active;
                    Ok(HotplugAction::NoOp)
                }
                DeviceConnectionState::Active | DeviceConnectionState::Quarantined => {
                    Ok(HotplugAction::NoOp)
                }
            }
        }
    }

    pub fn poll_timeout_check(
        &mut self,
        device_id: u32,
        now_us: u64,
    ) -> Result<HotplugAction, HotplugError> {
        let fallback_candidate = if self.config.auto_failover_to_default {
            self.select_fallback_device(device_id)
        } else {
            None
        };
        let entry = self
            .devices
            .get_mut(&device_id)
            .ok_or(HotplugError::DeviceNotRegistered { device_id })?;

        if now_us < entry.last_event_us {
            return Err(HotplugError::TimestampRegression {
                previous_us: entry.last_event_us,
                current_us: now_us,
            });
        }

        let elapsed_since_event = now_us.saturating_sub(entry.last_event_us);
        match entry.state {
            DeviceConnectionState::SuspectDisconnecting => {
                let suspect_since = entry.suspect_since_us.unwrap_or(now_us);
                if now_us.saturating_sub(suspect_since) >= self.config.debounce_window_us {
                    Ok(Self::engage_disconnect_state(
                        entry,
                        &self.config,
                        &mut self.metrics,
                        now_us,
                        fallback_candidate,
                    ))
                } else {
                    Ok(HotplugAction::NoOp)
                }
            }
            DeviceConnectionState::Active | DeviceConnectionState::Rebound
                if elapsed_since_event >= self.config.stale_poll_timeout_us =>
            {
                entry.last_alive_flag = DeviceAliveFlag::NotAlive;
                entry.consecutive_alive_probes = 0;
                Ok(Self::engage_disconnect_state(
                    entry,
                    &self.config,
                    &mut self.metrics,
                    now_us,
                    fallback_candidate,
                ))
            }
            _ => Ok(HotplugAction::NoOp),
        }
    }

    pub fn begin_reconnect_attempt(
        &mut self,
        device_id: u32,
        now_us: u64,
    ) -> Result<HotplugAction, HotplugError> {
        let max_attempts = self.config.max_reconnect_attempts;
        let next_attempt = {
            let entry = self
                .devices
                .get(&device_id)
                .ok_or(HotplugError::DeviceNotRegistered { device_id })?;

            if !matches!(
                entry.state,
                DeviceConnectionState::DisconnectedMuted | DeviceConnectionState::Reconnecting
            ) {
                return Err(HotplugError::InvalidTransition {
                    from: entry.state,
                    to: DeviceConnectionState::Reconnecting,
                });
            }
            if now_us < entry.last_event_us {
                return Err(HotplugError::TimestampRegression {
                    previous_us: entry.last_event_us,
                    current_us: now_us,
                });
            }
            entry.reconnect_attempts.saturating_add(1)
        };

        let delay_ms = self.compute_backoff_delay_ms(next_attempt);
        let entry = self
            .devices
            .get_mut(&device_id)
            .ok_or(HotplugError::DeviceNotRegistered { device_id })?;
        entry.last_event_us = now_us;

        if next_attempt > max_attempts {
            entry.state = DeviceConnectionState::Quarantined;
            self.quarantined_ids.insert(device_id);
            self.metrics.quarantined_count = self.metrics.quarantined_count.saturating_add(1);
            return Ok(HotplugAction::QuarantineDevice {
                device_id,
                attempts: entry.reconnect_attempts,
            });
        }

        entry.reconnect_attempts = next_attempt;
        entry.state = DeviceConnectionState::Reconnecting;
        Ok(HotplugAction::ScheduleReconnect {
            device_id,
            attempt: next_attempt,
            delay_ms,
        })
    }

    pub fn apply_safe_fallback_mute_f32(
        &mut self,
        device_id: u32,
        channels: &mut [&mut [f32]],
    ) -> Result<bool, HotplugError> {
        let entry = self
            .devices
            .get_mut(&device_id)
            .ok_or(HotplugError::DeviceNotRegistered { device_id })?;

        let frame_count = match channels.first() {
            Some(first) => first.len(),
            None => return Ok(entry.mute_engaged),
        };

        for (ch_idx, ch) in channels.iter().enumerate() {
            if ch.len() != frame_count {
                return Err(HotplugError::BufferLengthMismatch {
                    expected: frame_count,
                    actual: ch.len(),
                });
            }
            for (frame_idx, sample) in ch.iter().enumerate() {
                if !sample.is_finite() {
                    return Err(HotplugError::NonFiniteSample {
                        channel: ch_idx,
                        frame: frame_idx,
                    });
                }
            }
        }

        if !entry.mute_engaged {
            return Ok(false);
        }

        match self.config.fallback_policy {
            FallbackMutePolicy::HardZero => {
                for ch in channels.iter_mut() {
                    ch.fill(0.0);
                }
                entry.mute_ramp_remaining_frames = 0;
            }
            FallbackMutePolicy::LinearRampDown => {
                let total = entry.mute_ramp_total_frames.max(1);
                let mut remaining = entry.mute_ramp_remaining_frames;
                for frame_idx in 0..frame_count {
                    let gain = if remaining == 0 {
                        0.0_f32
                    } else {
                        let ratio = remaining as f32 / total as f32;
                        remaining = remaining.saturating_sub(1);
                        ratio
                    };
                    for ch in channels.iter_mut() {
                        ch[frame_idx] *= gain;
                    }
                }
                entry.mute_ramp_remaining_frames = remaining;
            }
            FallbackMutePolicy::HoldLastThenZero => {
                if entry.mute_ramp_remaining_frames == 0 {
                    for ch in channels.iter_mut() {
                        ch.fill(0.0);
                    }
                } else {
                    for frame_idx in 0..frame_count {
                        if entry.mute_ramp_remaining_frames == 0 {
                            for ch in channels.iter_mut() {
                                ch[frame_idx] = 0.0;
                            }
                        } else {
                            entry.mute_ramp_remaining_frames =
                                entry.mute_ramp_remaining_frames.saturating_sub(1);
                        }
                    }
                }
            }
        }

        Ok(true)
    }

    pub fn reset_device_after_user_replug(
        &mut self,
        device_id: u32,
        now_us: u64,
    ) -> Result<(), HotplugError> {
        let entry = self
            .devices
            .get_mut(&device_id)
            .ok_or(HotplugError::DeviceNotRegistered { device_id })?;
        if now_us < entry.last_event_us {
            return Err(HotplugError::TimestampRegression {
                previous_us: entry.last_event_us,
                current_us: now_us,
            });
        }
        self.quarantined_ids.remove(&device_id);
        entry.state = DeviceConnectionState::Active;
        entry.last_alive_flag = DeviceAliveFlag::Alive;
        entry.last_event_us = now_us;
        entry.suspect_since_us = None;
        entry.disconnected_since_us = None;
        entry.reconnect_attempts = 0;
        entry.consecutive_alive_probes = 1;
        entry.mute_engaged = false;
        entry.mute_ramp_remaining_frames = 0;
        entry.mute_ramp_total_frames = 0;
        entry.last_os_status = OS_STATUS_NO_ERROR;
        entry.active_fallback_device_id = None;
        Ok(())
    }

    fn engage_disconnect_state(
        entry: &mut DeviceRuntimeEntry,
        config: &HotplugDetectionConfig,
        metrics: &mut HotplugMetrics,
        timestamp_us: u64,
        fallback_candidate: Option<u32>,
    ) -> HotplugAction {
        entry.state = DeviceConnectionState::DisconnectedMuted;
        entry.suspect_since_us = None;
        entry.disconnected_since_us = Some(timestamp_us);
        entry.mute_engaged = true;
        let ramp_frames = match config.fallback_policy {
            FallbackMutePolicy::HardZero => 0,
            FallbackMutePolicy::LinearRampDown | FallbackMutePolicy::HoldLastThenZero => {
                config.mute_ramp_down_frames
            }
        };
        entry.mute_ramp_total_frames = ramp_frames;
        entry.mute_ramp_remaining_frames = ramp_frames;
        metrics.mute_engagements = metrics.mute_engagements.saturating_add(1);

        if let Some(target_id) = fallback_candidate {
            entry.active_fallback_device_id = Some(target_id);
            metrics.failover_switches = metrics.failover_switches.saturating_add(1);
            return HotplugAction::RouteToFallbackDevice {
                from_device_id: entry.descriptor.device_id,
                to_device_id: target_id,
            };
        }

        HotplugAction::EngageFallbackMute {
            device_id: entry.descriptor.device_id,
            policy: config.fallback_policy,
            ramp_frames,
        }
    }
}

impl DeviceDescriptor {
    fn can_cover_role(&self, target: DeviceRole) -> bool {
        self.role.can_cover(target)
    }
}

pub fn is_coreaudio_disconnect_os_status(os_status: i32) -> bool {
    matches!(
        os_status,
        OS_STATUS_HARDWARE_BAD_DEVICE | OS_STATUS_NOT_RUNNING
    )
}

#[cfg(test)]
mod tests;
