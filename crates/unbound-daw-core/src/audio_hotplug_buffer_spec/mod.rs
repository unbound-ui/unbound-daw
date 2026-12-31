#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 768_000;
const MIN_BUFFER_FRAMES_LIMIT: u32 = 16;
const MAX_BUFFER_FRAMES_LIMIT: u32 = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceRole {
    InputOnly,
    OutputOnly,
    Duplex,
}

impl DeviceRole {
    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::InputOnly => "仅输入",
            Self::OutputOnly => "仅输出",
            Self::Duplex => "双工",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TransportKind {
    Integrated,
    Usb,
    Thunderbolt,
    Pcie,
    Bluetooth,
    Virtual,
}

impl TransportKind {
    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::Integrated => "板载",
            Self::Usb => "USB",
            Self::Thunderbolt => "雷电",
            Self::Pcie => "PCIe",
            Self::Bluetooth => "蓝牙",
            Self::Virtual => "虚拟",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClockDomain {
    Internal,
    ExternalWordClock,
    DeviceHardware,
    NetworkPtp,
}

impl ClockDomain {
    pub fn as_zh_str(self) -> &'static str {
        match self {
            Self::Internal => "内部时钟",
            Self::ExternalWordClock => "外部字时钟",
            Self::DeviceHardware => "设备硬件时钟",
            Self::NetworkPtp => "网络 PTP 时钟",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotplugState {
    Active,
    Detached,
    Reconnecting,
    FallbackActive,
    Suspended,
}

impl fmt::Display for HotplugState {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Active => "活跃",
            Self::Detached => "已断开",
            Self::Reconnecting => "重连中",
            Self::FallbackActive => "回退设备运行中",
            Self::Suspended => "已挂起",
        };
        f.write_str(label)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HotplugEventKind {
    Connected,
    Disconnected,
    DefaultChanged,
    SampleRateChanged,
    BufferSizeChanged,
    ClockDriftDetected,
    DeviceReset,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LatencyProfile {
    UltraLow,
    Recording,
    Balanced,
    Mixing,
    PowerSaving,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BufferAdjustmentAction {
    Hold,
    StepUp,
    StepDown,
    ClampToDevice,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HotplugBufferError {
    EmptyDeviceId,
    EmptyDeviceName,
    InvalidSampleRate {
        value: u32,
    },
    UnsupportedSampleRate {
        value: u32,
    },
    InvalidChannelCount {
        input: u16,
        output: u16,
    },
    InvalidBufferRange {
        min_frames: u32,
        max_frames: u32,
    },
    InvalidBufferSize {
        frames: u32,
    },
    NonPowerOfTwoBuffer {
        frames: u32,
    },
    BufferOutOfRange {
        frames: u32,
        min_frames: u32,
        max_frames: u32,
    },
    DeviceNotFound {
        device_id: String,
    },
    DuplicateDeviceId {
        device_id: String,
    },
    InvalidPolicyParameter {
        field: &'static str,
        detail: String,
    },
    InvalidTransition {
        from: HotplugState,
        to: HotplugState,
    },
    InvalidMetrics {
        field: &'static str,
        detail: String,
    },
    InvalidDuration,
}

impl fmt::Display for HotplugBufferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceId => f.write_str("设备标识不能为空"),
            Self::EmptyDeviceName => f.write_str("设备名称不能为空"),
            Self::InvalidSampleRate { value } => write!(f, "采样率无效：{value} Hz"),
            Self::UnsupportedSampleRate { value } => {
                write!(f, "当前设备不支持采样率：{value} Hz")
            }
            Self::InvalidChannelCount { input, output } => {
                write!(f, "通道配置无效：输入 {input}，输出 {output}")
            }
            Self::InvalidBufferRange {
                min_frames,
                max_frames,
            } => write!(
                f,
                "缓冲帧数范围无效：最小 {min_frames} 大于最大 {max_frames}"
            ),
            Self::InvalidBufferSize { frames } => write!(f, "缓冲帧数无效：{frames}"),
            Self::NonPowerOfTwoBuffer { frames } => {
                write!(f, "缓冲帧数必须为 2 的幂次：{frames}")
            }
            Self::BufferOutOfRange {
                frames,
                min_frames,
                max_frames,
            } => write!(
                f,
                "缓冲帧数 {frames} 超出设备支持范围 [{min_frames}, {max_frames}]"
            ),
            Self::DeviceNotFound { device_id } => write!(f, "未找到音频设备：{device_id}"),
            Self::DuplicateDeviceId { device_id } => write!(f, "音频设备标识重复：{device_id}"),
            Self::InvalidPolicyParameter { field, detail } => {
                write!(f, "策略参数 {field} 无效：{detail}")
            }
            Self::InvalidTransition { from, to } => {
                write!(f, "非法热插拔状态迁移：{from} -> {to}")
            }
            Self::InvalidMetrics { field, detail } => {
                write!(f, "运行指标 {field} 无效：{detail}")
            }
            Self::InvalidDuration => f.write_str("防抖或冷却时间必须大于零"),
        }
    }
}

impl Error for HotplugBufferError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AudioDeviceDescriptor {
    pub device_id: String,
    pub display_name: String,
    pub role: DeviceRole,
    pub transport: TransportKind,
    pub clock_domain: ClockDomain,
    pub supported_sample_rates_hz: Vec<u32>,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub preferred_buffer_frames: u32,
    pub input_channels: u16,
    pub output_channels: u16,
    pub priority: u32,
    pub is_default: bool,
    pub is_available: bool,
    pub driver_latency_frames: u32,
}

impl AudioDeviceDescriptor {
    pub fn validate(&self) -> Result<(), HotplugBufferError> {
        if self.device_id.trim().is_empty() {
            return Err(HotplugBufferError::EmptyDeviceId);
        }
        if self.display_name.trim().is_empty() {
            return Err(HotplugBufferError::EmptyDeviceName);
        }
        if self.supported_sample_rates_hz.is_empty() {
            return Err(HotplugBufferError::InvalidSampleRate { value: 0 });
        }
        for &rate in &self.supported_sample_rates_hz {
            if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&rate) {
                return Err(HotplugBufferError::InvalidSampleRate { value: rate });
            }
        }
        let channels_ok = match self.role {
            DeviceRole::InputOnly => self.input_channels > 0 && self.output_channels == 0,
            DeviceRole::OutputOnly => self.input_channels == 0 && self.output_channels > 0,
            DeviceRole::Duplex => self.input_channels > 0 && self.output_channels > 0,
        };
        if !channels_ok {
            return Err(HotplugBufferError::InvalidChannelCount {
                input: self.input_channels,
                output: self.output_channels,
            });
        }
        if self.min_buffer_frames < MIN_BUFFER_FRAMES_LIMIT
            || self.max_buffer_frames > MAX_BUFFER_FRAMES_LIMIT
        {
            return Err(HotplugBufferError::InvalidBufferSize {
                frames: if self.min_buffer_frames < MIN_BUFFER_FRAMES_LIMIT {
                    self.min_buffer_frames
                } else {
                    self.max_buffer_frames
                },
            });
        }
        if self.min_buffer_frames > self.max_buffer_frames {
            return Err(HotplugBufferError::InvalidBufferRange {
                min_frames: self.min_buffer_frames,
                max_frames: self.max_buffer_frames,
            });
        }
        if !is_valid_power_of_two_frames(self.min_buffer_frames) {
            return Err(HotplugBufferError::NonPowerOfTwoBuffer {
                frames: self.min_buffer_frames,
            });
        }
        if !is_valid_power_of_two_frames(self.max_buffer_frames) {
            return Err(HotplugBufferError::NonPowerOfTwoBuffer {
                frames: self.max_buffer_frames,
            });
        }
        if !is_valid_power_of_two_frames(self.preferred_buffer_frames) {
            return Err(HotplugBufferError::NonPowerOfTwoBuffer {
                frames: self.preferred_buffer_frames,
            });
        }
        if self.preferred_buffer_frames < self.min_buffer_frames
            || self.preferred_buffer_frames > self.max_buffer_frames
        {
            return Err(HotplugBufferError::BufferOutOfRange {
                frames: self.preferred_buffer_frames,
                min_frames: self.min_buffer_frames,
                max_frames: self.max_buffer_frames,
            });
        }
        Ok(())
    }

    pub fn supports_sample_rate(&self, rate_hz: u32) -> bool {
        self.supported_sample_rates_hz.contains(&rate_hz)
    }

    pub fn supports_buffer_frames(&self, frames: u32) -> bool {
        is_valid_power_of_two_frames(frames)
            && frames >= self.min_buffer_frames
            && frames <= self.max_buffer_frames
    }

    pub fn snap_buffer_frames(&self, desired_frames: u32) -> u32 {
        let clamped = desired_frames.clamp(self.min_buffer_frames, self.max_buffer_frames);
        if clamped.is_power_of_two() {
            return clamped;
        }
        let upper = clamped
            .checked_next_power_of_two()
            .unwrap_or(self.max_buffer_frames);
        if upper <= self.max_buffer_frames {
            upper
        } else {
            self.max_buffer_frames
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotplugEvent {
    pub sequence: u64,
    pub timestamp_ms: u64,
    pub device_id: String,
    pub kind: HotplugEventKind,
    pub new_sample_rate_hz: Option<u32>,
    pub new_buffer_frames: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotplugDebounceConfig {
    pub debounce_window_ms: u64,
    pub reconnect_grace_ms: u64,
    pub fade_out_ms: u32,
    pub fade_in_ms: u32,
}

impl Default for HotplugDebounceConfig {
    fn default() -> Self {
        Self {
            debounce_window_ms: 150,
            reconnect_grace_ms: 1_500,
            fade_out_ms: 12,
            fade_in_ms: 18,
        }
    }
}

impl HotplugDebounceConfig {
    pub fn validate(&self) -> Result<(), HotplugBufferError> {
        if self.debounce_window_ms == 0 || self.reconnect_grace_ms == 0 {
            return Err(HotplugBufferError::InvalidDuration);
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotplugTransitionPlan {
    pub next_state: HotplugState,
    pub target_device_id: Option<String>,
    pub requires_engine_reconfigure: bool,
    pub requires_fade_out_ms: u32,
    pub requires_fade_in_ms: u32,
    pub clock_domain_changed: bool,
    pub resync_delay_compensation: bool,
    pub reason: String,
}

pub fn can_transition_state(from: HotplugState, to: HotplugState) -> bool {
    if from == to {
        return true;
    }
    matches!(
        (from, to),
        (
            HotplugState::Active,
            HotplugState::Detached | HotplugState::FallbackActive | HotplugState::Suspended
        ) | (
            HotplugState::Detached,
            HotplugState::Reconnecting | HotplugState::FallbackActive | HotplugState::Suspended
        ) | (
            HotplugState::Reconnecting,
            HotplugState::Active | HotplugState::FallbackActive | HotplugState::Detached
        ) | (
            HotplugState::FallbackActive,
            HotplugState::Active | HotplugState::Reconnecting | HotplugState::Suspended
        ) | (
            HotplugState::Suspended,
            HotplugState::Active | HotplugState::FallbackActive | HotplugState::Detached
        )
    )
}

#[derive(Clone, Debug)]
pub struct HotplugCoordinator {
    devices: BTreeMap<String, AudioDeviceDescriptor>,
    active_device_id: Option<String>,
    preferred_device_id: Option<String>,
    fallback_device_id: Option<String>,
    state: HotplugState,
    config: HotplugDebounceConfig,
    last_event_ms: BTreeMap<String, u64>,
    last_sequence: u64,
    transition_count: u64,
}

impl HotplugCoordinator {
    pub fn new(config: HotplugDebounceConfig) -> Result<Self, HotplugBufferError> {
        config.validate()?;
        Ok(Self {
            devices: BTreeMap::new(),
            active_device_id: None,
            preferred_device_id: None,
            fallback_device_id: None,
            state: HotplugState::Detached,
            config,
            last_event_ms: BTreeMap::new(),
            last_sequence: 0,
            transition_count: 0,
        })
    }

    pub fn state(&self) -> HotplugState {
        self.state
    }

    pub fn active_device(&self) -> Option<&AudioDeviceDescriptor> {
        self.active_device_id
            .as_deref()
            .and_then(|id| self.devices.get(id))
    }

    pub fn device(&self, device_id: &str) -> Option<&AudioDeviceDescriptor> {
        self.devices.get(device_id)
    }

    pub fn transition_count(&self) -> u64 {
        self.transition_count
    }

    pub fn register_device(
        &mut self,
        descriptor: AudioDeviceDescriptor,
    ) -> Result<(), HotplugBufferError> {
        descriptor.validate()?;
        if self.devices.contains_key(&descriptor.device_id) {
            return Err(HotplugBufferError::DuplicateDeviceId {
                device_id: descriptor.device_id,
            });
        }
        let id = descriptor.device_id.clone();
        let make_active = descriptor.is_available && self.active_device_id.is_none();
        self.devices.insert(id.clone(), descriptor);
        if make_active {
            self.active_device_id = Some(id);
            self.state = HotplugState::Active;
        }
        Ok(())
    }

    pub fn unregister_device(
        &mut self,
        device_id: &str,
    ) -> Result<AudioDeviceDescriptor, HotplugBufferError> {
        let removed =
            self.devices
                .remove(device_id)
                .ok_or_else(|| HotplugBufferError::DeviceNotFound {
                    device_id: device_id.to_owned(),
                })?;
        self.last_event_ms.remove(device_id);
        if self.preferred_device_id.as_deref() == Some(device_id) {
            self.preferred_device_id = None;
        }
        if self.fallback_device_id.as_deref() == Some(device_id) {
            self.fallback_device_id = None;
        }
        if self.active_device_id.as_deref() == Some(device_id) {
            self.active_device_id = None;
            self.state = HotplugState::Detached;
        }
        Ok(removed)
    }

    pub fn set_preferred_device(&mut self, device_id: &str) -> Result<(), HotplugBufferError> {
        if !self.devices.contains_key(device_id) {
            return Err(HotplugBufferError::DeviceNotFound {
                device_id: device_id.to_owned(),
            });
        }
        self.preferred_device_id = Some(device_id.to_owned());
        Ok(())
    }

    pub fn set_fallback_device(&mut self, device_id: &str) -> Result<(), HotplugBufferError> {
        if !self.devices.contains_key(device_id) {
            return Err(HotplugBufferError::DeviceNotFound {
                device_id: device_id.to_owned(),
            });
        }
        self.fallback_device_id = Some(device_id.to_owned());
        Ok(())
    }

    pub fn select_best_fallback(&self, exclude_id: &str) -> Option<&AudioDeviceDescriptor> {
        if let Some(fb_id) = self.fallback_device_id.as_deref()
            && fb_id != exclude_id
            && let Some(desc) = self.devices.get(fb_id)
            && desc.is_available
        {
            return Some(desc);
        }
        self.devices
            .values()
            .filter(|d| d.is_available && d.device_id != exclude_id)
            .max_by_key(|d| (d.priority, d.is_default))
    }

    pub fn apply_state(&mut self, next: HotplugState) -> Result<(), HotplugBufferError> {
        if !can_transition_state(self.state, next) {
            return Err(HotplugBufferError::InvalidTransition {
                from: self.state,
                to: next,
            });
        }
        if self.state != next {
            self.state = next;
            self.transition_count = self.transition_count.saturating_add(1);
        }
        Ok(())
    }

    pub fn process_event(
        &mut self,
        event: &HotplugEvent,
    ) -> Result<Option<HotplugTransitionPlan>, HotplugBufferError> {
        if !self.devices.contains_key(&event.device_id) {
            return Err(HotplugBufferError::DeviceNotFound {
                device_id: event.device_id.clone(),
            });
        }
        if let Some(&prev_ms) = self.last_event_ms.get(&event.device_id)
            && event.timestamp_ms.saturating_sub(prev_ms) < self.config.debounce_window_ms
            && matches!(
                event.kind,
                HotplugEventKind::SampleRateChanged
                    | HotplugEventKind::BufferSizeChanged
                    | HotplugEventKind::DefaultChanged
            )
        {
            return Ok(None);
        }
        self.last_event_ms
            .insert(event.device_id.clone(), event.timestamp_ms);
        self.last_sequence = self.last_sequence.max(event.sequence);

        let current_clock = self.active_device().map(|d| d.clock_domain);

        match event.kind {
            HotplugEventKind::Connected => {
                if let Some(dev) = self.devices.get_mut(&event.device_id) {
                    dev.is_available = true;
                }
                let is_preferred = self.preferred_device_id.as_deref() == Some(&event.device_id);
                let should_switch = self.active_device_id.is_none()
                    || (self.state == HotplugState::FallbackActive && is_preferred)
                    || self.state == HotplugState::Detached;
                if should_switch {
                    let target_clock = self.devices.get(&event.device_id).map(|d| d.clock_domain);
                    let clock_changed = current_clock.is_some() && current_clock != target_clock;
                    self.active_device_id = Some(event.device_id.clone());
                    self.apply_state(HotplugState::Active)?;
                    Ok(Some(HotplugTransitionPlan {
                        next_state: HotplugState::Active,
                        target_device_id: Some(event.device_id.clone()),
                        requires_engine_reconfigure: true,
                        requires_fade_out_ms: self.config.fade_out_ms,
                        requires_fade_in_ms: self.config.fade_in_ms,
                        clock_domain_changed: clock_changed,
                        resync_delay_compensation: true,
                        reason: if is_preferred {
                            "首选音频设备已恢复连接，切换回主设备".to_owned()
                        } else {
                            "音频设备已连接并设为活跃设备".to_owned()
                        },
                    }))
                } else {
                    Ok(Some(HotplugTransitionPlan {
                        next_state: self.state,
                        target_device_id: self.active_device_id.clone(),
                        requires_engine_reconfigure: false,
                        requires_fade_out_ms: 0,
                        requires_fade_in_ms: 0,
                        clock_domain_changed: false,
                        resync_delay_compensation: false,
                        reason: "新设备已就绪，保持当前活跃设备不变".to_owned(),
                    }))
                }
            }
            HotplugEventKind::Disconnected => {
                if let Some(dev) = self.devices.get_mut(&event.device_id) {
                    dev.is_available = false;
                }
                if self.active_device_id.as_deref() != Some(&event.device_id) {
                    return Ok(Some(HotplugTransitionPlan {
                        next_state: self.state,
                        target_device_id: self.active_device_id.clone(),
                        requires_engine_reconfigure: false,
                        requires_fade_out_ms: 0,
                        requires_fade_in_ms: 0,
                        clock_domain_changed: false,
                        resync_delay_compensation: false,
                        reason: "非活跃设备已断开，无需切换音频引擎".to_owned(),
                    }));
                }
                if let Some(fallback) = self.select_best_fallback(&event.device_id) {
                    let fb_id = fallback.device_id.clone();
                    let clock_changed = current_clock != Some(fallback.clock_domain);
                    self.active_device_id = Some(fb_id.clone());
                    self.apply_state(HotplugState::FallbackActive)?;
                    Ok(Some(HotplugTransitionPlan {
                        next_state: HotplugState::FallbackActive,
                        target_device_id: Some(fb_id),
                        requires_engine_reconfigure: true,
                        requires_fade_out_ms: self.config.fade_out_ms,
                        requires_fade_in_ms: self.config.fade_in_ms,
                        clock_domain_changed: clock_changed,
                        resync_delay_compensation: true,
                        reason: "当前活跃设备已断开，自动切换至回退设备".to_owned(),
                    }))
                } else {
                    self.active_device_id = None;
                    self.apply_state(HotplugState::Detached)?;
                    Ok(Some(HotplugTransitionPlan {
                        next_state: HotplugState::Detached,
                        target_device_id: None,
                        requires_engine_reconfigure: true,
                        requires_fade_out_ms: self.config.fade_out_ms,
                        requires_fade_in_ms: 0,
                        clock_domain_changed: false,
                        resync_delay_compensation: false,
                        reason: "当前活跃设备已断开且无可用回退设备，进入断开状态".to_owned(),
                    }))
                }
            }
            HotplugEventKind::DefaultChanged => {
                for (id, dev) in &mut self.devices {
                    dev.is_default = id == &event.device_id;
                }
                if self.active_device_id.as_deref() == Some(&event.device_id) {
                    return Ok(None);
                }
                let target_clock = self.devices.get(&event.device_id).map(|d| d.clock_domain);
                let clock_changed = current_clock.is_some() && current_clock != target_clock;
                self.active_device_id = Some(event.device_id.clone());
                self.apply_state(HotplugState::Active)?;
                Ok(Some(HotplugTransitionPlan {
                    next_state: HotplugState::Active,
                    target_device_id: Some(event.device_id.clone()),
                    requires_engine_reconfigure: true,
                    requires_fade_out_ms: self.config.fade_out_ms,
                    requires_fade_in_ms: self.config.fade_in_ms,
                    clock_domain_changed: clock_changed,
                    resync_delay_compensation: true,
                    reason: "系统默认音频设备变更，重新配置引擎".to_owned(),
                }))
            }
            HotplugEventKind::SampleRateChanged => {
                let rate = event
                    .new_sample_rate_hz
                    .ok_or(HotplugBufferError::InvalidSampleRate { value: 0 })?;
                let dev = self.devices.get(&event.device_id).ok_or_else(|| {
                    HotplugBufferError::DeviceNotFound {
                        device_id: event.device_id.clone(),
                    }
                })?;
                if !dev.supports_sample_rate(rate) {
                    return Err(HotplugBufferError::UnsupportedSampleRate { value: rate });
                }
                Ok(Some(HotplugTransitionPlan {
                    next_state: self.state,
                    target_device_id: self.active_device_id.clone(),
                    requires_engine_reconfigure: self.active_device_id.as_deref()
                        == Some(&event.device_id),
                    requires_fade_out_ms: self.config.fade_out_ms,
                    requires_fade_in_ms: self.config.fade_in_ms,
                    clock_domain_changed: false,
                    resync_delay_compensation: true,
                    reason: format!("设备采样率变更为 {rate} Hz，需重新同步延迟补偿"),
                }))
            }
            HotplugEventKind::BufferSizeChanged => {
                let frames = event
                    .new_buffer_frames
                    .ok_or(HotplugBufferError::InvalidBufferSize { frames: 0 })?;
                let dev = self.devices.get(&event.device_id).ok_or_else(|| {
                    HotplugBufferError::DeviceNotFound {
                        device_id: event.device_id.clone(),
                    }
                })?;
                if !is_valid_power_of_two_frames(frames) {
                    return Err(HotplugBufferError::NonPowerOfTwoBuffer { frames });
                }
                if frames < dev.min_buffer_frames || frames > dev.max_buffer_frames {
                    return Err(HotplugBufferError::BufferOutOfRange {
                        frames,
                        min_frames: dev.min_buffer_frames,
                        max_frames: dev.max_buffer_frames,
                    });
                }
                Ok(Some(HotplugTransitionPlan {
                    next_state: self.state,
                    target_device_id: self.active_device_id.clone(),
                    requires_engine_reconfigure: self.active_device_id.as_deref()
                        == Some(&event.device_id),
                    requires_fade_out_ms: self.config.fade_out_ms,
                    requires_fade_in_ms: self.config.fade_in_ms,
                    clock_domain_changed: false,
                    resync_delay_compensation: false,
                    reason: format!("设备缓冲尺寸变更为 {frames} 帧"),
                }))
            }
            HotplugEventKind::ClockDriftDetected => {
                let is_active = self.active_device_id.as_deref() == Some(&event.device_id);
                if is_active {
                    self.apply_state(HotplugState::Reconnecting)?;
                }
                Ok(Some(HotplugTransitionPlan {
                    next_state: self.state,
                    target_device_id: self.active_device_id.clone(),
                    requires_engine_reconfigure: is_active,
                    requires_fade_out_ms: self.config.fade_out_ms,
                    requires_fade_in_ms: self.config.fade_in_ms,
                    clock_domain_changed: true,
                    resync_delay_compensation: true,
                    reason: "检测到时钟漂移，触发重新锁定与延迟补偿校准".to_owned(),
                }))
            }
            HotplugEventKind::DeviceReset => {
                let is_active = self.active_device_id.as_deref() == Some(&event.device_id);
                if is_active {
                    self.apply_state(HotplugState::Reconnecting)?;
                }
                Ok(Some(HotplugTransitionPlan {
                    next_state: self.state,
                    target_device_id: self.active_device_id.clone(),
                    requires_engine_reconfigure: is_active,
                    requires_fade_out_ms: self.config.fade_out_ms,
                    requires_fade_in_ms: self.config.fade_in_ms,
                    clock_domain_changed: false,
                    resync_delay_compensation: true,
                    reason: "音频设备发生复位，等待重连并重配置引擎".to_owned(),
                }))
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct AdaptiveBufferPolicy {
    pub profile: LatencyProfile,
    pub min_buffer_frames: u32,
    pub max_buffer_frames: u32,
    pub xrun_step_up_threshold: u32,
    pub load_step_up_ratio: f64,
    pub load_step_down_ratio: f64,
    pub p99_step_up_ratio: f64,
    pub cooldown_up_ms: u64,
    pub cooldown_down_ms: u64,
    pub stable_windows_for_step_down: u32,
    pub allow_step_down: bool,
    pub enforce_power_of_two: bool,
}

impl AdaptiveBufferPolicy {
    pub fn for_profile(profile: LatencyProfile) -> Self {
        match profile {
            LatencyProfile::UltraLow => Self {
                profile,
                min_buffer_frames: 32,
                max_buffer_frames: 256,
                xrun_step_up_threshold: 1,
                load_step_up_ratio: 0.78,
                load_step_down_ratio: 0.35,
                p99_step_up_ratio: 0.85,
                cooldown_up_ms: 500,
                cooldown_down_ms: 8_000,
                stable_windows_for_step_down: 6,
                allow_step_down: true,
                enforce_power_of_two: true,
            },
            LatencyProfile::Recording => Self {
                profile,
                min_buffer_frames: 64,
                max_buffer_frames: 512,
                xrun_step_up_threshold: 1,
                load_step_up_ratio: 0.75,
                load_step_down_ratio: 0.35,
                p99_step_up_ratio: 0.85,
                cooldown_up_ms: 600,
                cooldown_down_ms: 10_000,
                stable_windows_for_step_down: 8,
                allow_step_down: true,
                enforce_power_of_two: true,
            },
            LatencyProfile::Balanced => Self {
                profile,
                min_buffer_frames: 64,
                max_buffer_frames: 1_024,
                xrun_step_up_threshold: 1,
                load_step_up_ratio: 0.80,
                load_step_down_ratio: 0.40,
                p99_step_up_ratio: 0.88,
                cooldown_up_ms: 800,
                cooldown_down_ms: 6_000,
                stable_windows_for_step_down: 5,
                allow_step_down: true,
                enforce_power_of_two: true,
            },
            LatencyProfile::Mixing => Self {
                profile,
                min_buffer_frames: 256,
                max_buffer_frames: 2_048,
                xrun_step_up_threshold: 2,
                load_step_up_ratio: 0.82,
                load_step_down_ratio: 0.42,
                p99_step_up_ratio: 0.90,
                cooldown_up_ms: 1_000,
                cooldown_down_ms: 12_000,
                stable_windows_for_step_down: 6,
                allow_step_down: true,
                enforce_power_of_two: true,
            },
            LatencyProfile::PowerSaving => Self {
                profile,
                min_buffer_frames: 512,
                max_buffer_frames: 4_096,
                xrun_step_up_threshold: 1,
                load_step_up_ratio: 0.72,
                load_step_down_ratio: 0.30,
                p99_step_up_ratio: 0.80,
                cooldown_up_ms: 1_000,
                cooldown_down_ms: 15_000,
                stable_windows_for_step_down: 8,
                allow_step_down: false,
                enforce_power_of_two: true,
            },
        }
    }

    pub fn validate(&self) -> Result<(), HotplugBufferError> {
        if self.min_buffer_frames < MIN_BUFFER_FRAMES_LIMIT
            || self.max_buffer_frames > MAX_BUFFER_FRAMES_LIMIT
        {
            return Err(HotplugBufferError::InvalidBufferSize {
                frames: if self.min_buffer_frames < MIN_BUFFER_FRAMES_LIMIT {
                    self.min_buffer_frames
                } else {
                    self.max_buffer_frames
                },
            });
        }
        if self.min_buffer_frames > self.max_buffer_frames {
            return Err(HotplugBufferError::InvalidBufferRange {
                min_frames: self.min_buffer_frames,
                max_frames: self.max_buffer_frames,
            });
        }
        if self.enforce_power_of_two
            && (!is_valid_power_of_two_frames(self.min_buffer_frames)
                || !is_valid_power_of_two_frames(self.max_buffer_frames))
        {
            return Err(HotplugBufferError::NonPowerOfTwoBuffer {
                frames: if !is_valid_power_of_two_frames(self.min_buffer_frames) {
                    self.min_buffer_frames
                } else {
                    self.max_buffer_frames
                },
            });
        }
        if self.xrun_step_up_threshold == 0 {
            return Err(HotplugBufferError::InvalidPolicyParameter {
                field: "xrun_step_up_threshold",
                detail: "必须大于零".to_owned(),
            });
        }
        validate_ratio("load_step_up_ratio", self.load_step_up_ratio, true)?;
        validate_ratio("load_step_down_ratio", self.load_step_down_ratio, true)?;
        validate_ratio("p99_step_up_ratio", self.p99_step_up_ratio, true)?;
        if self.load_step_down_ratio >= self.load_step_up_ratio {
            return Err(HotplugBufferError::InvalidPolicyParameter {
                field: "load_step_down_ratio",
                detail: "降档负载阈值必须小于升档负载阈值".to_owned(),
            });
        }
        if self.cooldown_up_ms == 0 || self.cooldown_down_ms == 0 {
            return Err(HotplugBufferError::InvalidDuration);
        }
        if self.stable_windows_for_step_down == 0 {
            return Err(HotplugBufferError::InvalidPolicyParameter {
                field: "stable_windows_for_step_down",
                detail: "稳定窗口计数必须大于零".to_owned(),
            });
        }
        Ok(())
    }
}

fn validate_ratio(
    field: &'static str,
    value: f64,
    is_policy: bool,
) -> Result<(), HotplugBufferError> {
    if !value.is_finite() || value <= 0.0 || value > 1.0 {
        let detail = format!("数值 {value} 必须处于 (0.0, 1.0] 范围内");
        return if is_policy {
            Err(HotplugBufferError::InvalidPolicyParameter { field, detail })
        } else {
            Err(HotplugBufferError::InvalidMetrics { field, detail })
        };
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RuntimeAudioMetrics {
    pub timestamp_ms: u64,
    pub sample_rate_hz: u32,
    pub current_buffer_frames: u32,
    pub mean_callback_load: f64,
    pub p99_callback_load: f64,
    pub max_callback_load: f64,
    pub xrun_count_in_window: u32,
    pub clock_drift_ppm: f64,
    pub is_recording: bool,
    pub is_transport_playing: bool,
}

impl RuntimeAudioMetrics {
    pub fn validate(&self) -> Result<(), HotplugBufferError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(HotplugBufferError::InvalidSampleRate {
                value: self.sample_rate_hz,
            });
        }
        if self.current_buffer_frames < MIN_BUFFER_FRAMES_LIMIT
            || self.current_buffer_frames > MAX_BUFFER_FRAMES_LIMIT
        {
            return Err(HotplugBufferError::InvalidBufferSize {
                frames: self.current_buffer_frames,
            });
        }
        if !self.mean_callback_load.is_finite() || self.mean_callback_load < 0.0 {
            return Err(HotplugBufferError::InvalidMetrics {
                field: "mean_callback_load",
                detail: "平均回调负载必须为非负有限数".to_owned(),
            });
        }
        if !self.p99_callback_load.is_finite() || self.p99_callback_load < 0.0 {
            return Err(HotplugBufferError::InvalidMetrics {
                field: "p99_callback_load",
                detail: "P99 回调负载必须为非负有限数".to_owned(),
            });
        }
        if !self.max_callback_load.is_finite() || self.max_callback_load < 0.0 {
            return Err(HotplugBufferError::InvalidMetrics {
                field: "max_callback_load",
                detail: "峰值回调负载必须为非负有限数".to_owned(),
            });
        }
        if !self.clock_drift_ppm.is_finite() {
            return Err(HotplugBufferError::InvalidMetrics {
                field: "clock_drift_ppm",
                detail: "时钟漂移 ppm 必须为有限数".to_owned(),
            });
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BufferAdjustmentDecision {
    pub action: BufferAdjustmentAction,
    pub from_frames: u32,
    pub to_frames: u32,
    pub old_round_trip_latency_ms: f64,
    pub new_round_trip_latency_ms: f64,
    pub deadline_us: f64,
    pub reason: String,
}

#[derive(Clone, Debug)]
pub struct AdaptiveBufferController {
    policy: AdaptiveBufferPolicy,
    last_adjustment_ms: Option<u64>,
    stable_window_streak: u32,
    step_up_count: u64,
    step_down_count: u64,
    xrun_escalation_count: u64,
}

impl AdaptiveBufferController {
    pub fn new(policy: AdaptiveBufferPolicy) -> Result<Self, HotplugBufferError> {
        policy.validate()?;
        Ok(Self {
            policy,
            last_adjustment_ms: None,
            stable_window_streak: 0,
            step_up_count: 0,
            step_down_count: 0,
            xrun_escalation_count: 0,
        })
    }

    pub fn policy(&self) -> &AdaptiveBufferPolicy {
        &self.policy
    }

    pub fn stable_window_streak(&self) -> u32 {
        self.stable_window_streak
    }

    pub fn step_up_count(&self) -> u64 {
        self.step_up_count
    }

    pub fn step_down_count(&self) -> u64 {
        self.step_down_count
    }

    pub fn xrun_escalation_count(&self) -> u64 {
        self.xrun_escalation_count
    }

    pub fn evaluate(
        &mut self,
        device: &AudioDeviceDescriptor,
        metrics: &RuntimeAudioMetrics,
    ) -> Result<BufferAdjustmentDecision, HotplugBufferError> {
        device.validate()?;
        metrics.validate()?;
        if !device.supports_sample_rate(metrics.sample_rate_hz) {
            return Err(HotplugBufferError::UnsupportedSampleRate {
                value: metrics.sample_rate_hz,
            });
        }

        let eff_min = self.policy.min_buffer_frames.max(device.min_buffer_frames);
        let eff_max = self.policy.max_buffer_frames.min(device.max_buffer_frames);
        let (bound_min, bound_max) = if eff_min <= eff_max {
            (eff_min, eff_max)
        } else {
            (device.min_buffer_frames, device.max_buffer_frames)
        };

        let cur = metrics.current_buffer_frames;
        let old_rtt =
            round_trip_latency_ms(metrics.sample_rate_hz, cur, device.driver_latency_frames);
        let deadline = callback_deadline_us(metrics.sample_rate_hz, cur);

        if cur < bound_min || cur > bound_max {
            let clamped = device.snap_buffer_frames(cur.clamp(bound_min, bound_max));
            self.stable_window_streak = 0;
            self.last_adjustment_ms = Some(metrics.timestamp_ms);
            return Ok(BufferAdjustmentDecision {
                action: BufferAdjustmentAction::ClampToDevice,
                from_frames: cur,
                to_frames: clamped,
                old_round_trip_latency_ms: old_rtt,
                new_round_trip_latency_ms: round_trip_latency_ms(
                    metrics.sample_rate_hz,
                    clamped,
                    device.driver_latency_frames,
                ),
                deadline_us: callback_deadline_us(metrics.sample_rate_hz, clamped),
                reason: format!("当前缓冲 {cur} 帧超出有效范围，钳制至 {clamped} 帧"),
            });
        }

        let xrun_triggered = metrics.xrun_count_in_window >= self.policy.xrun_step_up_threshold;
        let overload_triggered = metrics.mean_callback_load >= self.policy.load_step_up_ratio
            || metrics.p99_callback_load >= self.policy.p99_step_up_ratio;

        if xrun_triggered || overload_triggered {
            self.stable_window_streak = 0;
            let cooldown_ok = self.last_adjustment_ms.is_none_or(|prev| {
                metrics.timestamp_ms.saturating_sub(prev) >= self.policy.cooldown_up_ms
            });
            let next = next_power_of_two_step(cur, bound_min, bound_max);
            if next > cur && (xrun_triggered || cooldown_ok) {
                self.last_adjustment_ms = Some(metrics.timestamp_ms);
                self.step_up_count = self.step_up_count.saturating_add(1);
                if xrun_triggered {
                    self.xrun_escalation_count = self.xrun_escalation_count.saturating_add(1);
                }
                return Ok(BufferAdjustmentDecision {
                    action: BufferAdjustmentAction::StepUp,
                    from_frames: cur,
                    to_frames: next,
                    old_round_trip_latency_ms: old_rtt,
                    new_round_trip_latency_ms: round_trip_latency_ms(
                        metrics.sample_rate_hz,
                        next,
                        device.driver_latency_frames,
                    ),
                    deadline_us: callback_deadline_us(metrics.sample_rate_hz, next),
                    reason: if xrun_triggered {
                        format!(
                            "窗口内出现 {} 次 XRun，立即升档缓冲至 {next} 帧",
                            metrics.xrun_count_in_window
                        )
                    } else {
                        format!("回调负载偏高，升档缓冲至 {next} 帧以保留安全余量")
                    },
                });
            }
            return Ok(BufferAdjustmentDecision {
                action: BufferAdjustmentAction::Hold,
                from_frames: cur,
                to_frames: cur,
                old_round_trip_latency_ms: old_rtt,
                new_round_trip_latency_ms: old_rtt,
                deadline_us: deadline,
                reason: if next == cur {
                    "已达当前策略与设备上限，维持现有缓冲帧数".to_owned()
                } else {
                    "升档冷却窗口尚未结束，暂缓调整".to_owned()
                },
            });
        }

        if metrics.mean_callback_load <= self.policy.load_step_down_ratio
            && metrics.p99_callback_load < self.policy.load_step_up_ratio
            && metrics.xrun_count_in_window == 0
        {
            self.stable_window_streak = self.stable_window_streak.saturating_add(1);
            if self.policy.allow_step_down
                && !metrics.is_recording
                && self.stable_window_streak >= self.policy.stable_windows_for_step_down
            {
                let cooldown_ok = self.last_adjustment_ms.is_none_or(|prev| {
                    metrics.timestamp_ms.saturating_sub(prev) >= self.policy.cooldown_down_ms
                });
                let prev = prev_power_of_two_step(cur, bound_min, bound_max);
                if prev < cur && cooldown_ok {
                    self.stable_window_streak = 0;
                    self.last_adjustment_ms = Some(metrics.timestamp_ms);
                    self.step_down_count = self.step_down_count.saturating_add(1);
                    return Ok(BufferAdjustmentDecision {
                        action: BufferAdjustmentAction::StepDown,
                        from_frames: cur,
                        to_frames: prev,
                        old_round_trip_latency_ms: old_rtt,
                        new_round_trip_latency_ms: round_trip_latency_ms(
                            metrics.sample_rate_hz,
                            prev,
                            device.driver_latency_frames,
                        ),
                        deadline_us: callback_deadline_us(metrics.sample_rate_hz, prev),
                        reason: format!("连续低负载稳定运行，降档缓冲至 {prev} 帧以降低延迟"),
                    });
                }
            }
            return Ok(BufferAdjustmentDecision {
                action: BufferAdjustmentAction::Hold,
                from_frames: cur,
                to_frames: cur,
                old_round_trip_latency_ms: old_rtt,
                new_round_trip_latency_ms: old_rtt,
                deadline_us: deadline,
                reason: if metrics.is_recording {
                    "当前处于录音状态，避免缩减缓冲打断采样".to_owned()
                } else {
                    "负载稳定但尚未满足降档条件，维持现有缓冲帧数".to_owned()
                },
            });
        }

        self.stable_window_streak = 0;
        Ok(BufferAdjustmentDecision {
            action: BufferAdjustmentAction::Hold,
            from_frames: cur,
            to_frames: cur,
            old_round_trip_latency_ms: old_rtt,
            new_round_trip_latency_ms: old_rtt,
            deadline_us: deadline,
            reason: "回调负载处于正常区间，维持现有缓冲帧数".to_owned(),
        })
    }
}

pub fn is_valid_power_of_two_frames(frames: u32) -> bool {
    (MIN_BUFFER_FRAMES_LIMIT..=MAX_BUFFER_FRAMES_LIMIT).contains(&frames)
        && frames.is_power_of_two()
}

pub fn next_power_of_two_step(frames: u32, min_frames: u32, max_frames: u32) -> u32 {
    if frames < min_frames {
        return min_frames;
    }
    if frames >= max_frames {
        return max_frames;
    }
    let doubled = frames.saturating_mul(2);
    if doubled > max_frames {
        max_frames
    } else {
        doubled
    }
}

pub fn prev_power_of_two_step(frames: u32, min_frames: u32, max_frames: u32) -> u32 {
    if frames > max_frames {
        return max_frames;
    }
    if frames <= min_frames {
        return min_frames;
    }
    let halved = frames / 2;
    if halved < min_frames {
        min_frames
    } else {
        halved
    }
}

pub fn callback_deadline_us(sample_rate_hz: u32, buffer_frames: u32) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    (f64::from(buffer_frames) / f64::from(sample_rate_hz)) * 1_000_000.0
}

pub fn round_trip_latency_ms(
    sample_rate_hz: u32,
    buffer_frames: u32,
    driver_latency_frames: u32,
) -> f64 {
    if sample_rate_hz == 0 {
        return 0.0;
    }
    let total_frames = f64::from(buffer_frames) * 2.0 + f64::from(driver_latency_frames);
    (total_frames / f64::from(sample_rate_hz)) * 1_000.0
}
