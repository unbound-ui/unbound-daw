use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const SELECTOR_DEVICE_IS_ALIVE: u32 = 0x6C69_766E;
const MIN_SAMPLE_RATE: u32 = 8_000;
const MAX_SAMPLE_RATE: u32 = 384_000;
const MIN_BUFFER_SIZE: u32 = 16;
const MAX_BUFFER_SIZE: u32 = 8_192;
const MAX_FADE_FRAMES: u32 = 48_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CoreAudioAliveSpecError {
    EmptyDeviceId,
    InvalidSampleRate(u32),
    InvalidBufferSize(u32),
    InvalidChannelCount(u16),
    InvalidFadeFrames(u32),
    InvalidDebounceMs(u64),
    InvalidMaxMissedCallbacks(u32),
    InvalidRecoveryTimeoutMs(u64),
    InvalidPropertySelector(u32),
    InvalidPropertyValue(u32),
    DuplicateDevice(String),
    UnknownDevice(String),
    NoHealthyFallbackDevice,
    ActiveDeviceStillAlive(String),
    InvalidStateTransition { from: String, to: String },
    InvalidTimestamp { prev_ms: u64, next_ms: u64 },
    FadeBufferLengthMismatch { expected: usize, actual: usize },
    IncompatibleFallbackConfig { device_id: String, reason: String },
    SessionNotStarted,
}

impl fmt::Display for CoreAudioAliveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyDeviceId => write!(f, "设备标识符不能为空"),
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率无效，必须在 {MIN_SAMPLE_RATE}..={MAX_SAMPLE_RATE} Hz 范围内：{rate}"
                )
            }
            Self::InvalidBufferSize(size) => {
                write!(
                    f,
                    "缓冲帧数无效，必须在 {MIN_BUFFER_SIZE}..={MAX_BUFFER_SIZE} 范围内：{size}"
                )
            }
            Self::InvalidChannelCount(ch) => write!(f, "声道数必须大于零：{ch}"),
            Self::InvalidFadeFrames(frames) => {
                write!(
                    f,
                    "静音渐变帧数无效，必须在 1..={MAX_FADE_FRAMES} 范围内：{frames}"
                )
            }
            Self::InvalidDebounceMs(ms) => write!(f, "断连防抖时长不能为零：{ms}"),
            Self::InvalidMaxMissedCallbacks(n) => {
                write!(f, "最大连续丢失回调次数必须大于零：{n}")
            }
            Self::InvalidRecoveryTimeoutMs(ms) => {
                write!(f, "备用设备接管超时时长必须大于零：{ms}")
            }
            Self::InvalidPropertySelector(sel) => {
                write!(f, "不支持的 CoreAudio 属性选择器：0x{sel:08X}")
            }
            Self::InvalidPropertyValue(val) => {
                write!(
                    f,
                    "kAudioDevicePropertyDeviceIsAlive 属性值仅允许 0 或 1，实际为 {val}"
                )
            }
            Self::DuplicateDevice(id) => write!(f, "音频设备已注册：{id}"),
            Self::UnknownDevice(id) => write!(f, "未找到指定音频设备：{id}"),
            Self::NoHealthyFallbackDevice => write!(f, "无可用的健康备用音频设备"),
            Self::ActiveDeviceStillAlive(id) => {
                write!(f, "当前活动设备仍处于存活状态，禁止接管：{id}")
            }
            Self::InvalidStateTransition { from, to } => {
                write!(f, "非法的设备会话状态转换：{from} -> {to}")
            }
            Self::InvalidTimestamp { prev_ms, next_ms } => {
                write!(f, "时间戳必须单调不减：{prev_ms} -> {next_ms}")
            }
            Self::FadeBufferLengthMismatch { expected, actual } => {
                write!(
                    f,
                    "静音渐变缓冲区长度无效：期望为 {expected} 的整数倍，实际为 {actual}"
                )
            }
            Self::IncompatibleFallbackConfig { device_id, reason } => {
                write!(f, "备用设备配置不兼容：{device_id}，原因：{reason}")
            }
            Self::SessionNotStarted => write!(f, "音频设备监控会话尚未启动"),
        }
    }
}

impl Error for CoreAudioAliveSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoreAudioPropertyScope {
    Global,
    Output,
    Input,
    PlayThrough,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreAudioPropertyAddress {
    pub selector_fourcc: u32,
    pub scope: CoreAudioPropertyScope,
    pub element: u32,
}

impl CoreAudioPropertyAddress {
    pub fn device_is_alive_global() -> Self {
        Self {
            selector_fourcc: SELECTOR_DEVICE_IS_ALIVE,
            scope: CoreAudioPropertyScope::Global,
            element: 0,
        }
    }

    pub fn device_is_alive_output() -> Self {
        Self {
            selector_fourcc: SELECTOR_DEVICE_IS_ALIVE,
            scope: CoreAudioPropertyScope::Output,
            element: 0,
        }
    }

    pub fn validate(&self) -> Result<(), CoreAudioAliveSpecError> {
        if self.selector_fourcc != SELECTOR_DEVICE_IS_ALIVE {
            return Err(CoreAudioAliveSpecError::InvalidPropertySelector(
                self.selector_fourcc,
            ));
        }
        Ok(())
    }

    pub fn is_device_alive_property(&self) -> bool {
        self.selector_fourcc == SELECTOR_DEVICE_IS_ALIVE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceAliveFlag {
    Dead,
    Alive,
}

impl DeviceAliveFlag {
    pub fn from_u32(val: u32) -> Result<Self, CoreAudioAliveSpecError> {
        match val {
            0 => Ok(Self::Dead),
            1 => Ok(Self::Alive),
            other => Err(CoreAudioAliveSpecError::InvalidPropertyValue(other)),
        }
    }

    pub fn as_u32(self) -> u32 {
        match self {
            Self::Dead => 0,
            Self::Alive => 1,
        }
    }

    pub fn is_alive(self) -> bool {
        matches!(self, Self::Alive)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceRole {
    Primary,
    Fallback,
    VirtualNull,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum DeviceTransportType {
    BuiltIn,
    Usb,
    Thunderbolt,
    Bluetooth,
    Aggregate,
    Virtual,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceStatus {
    Online,
    SuspectDisconnect,
    Disconnected,
    Recovering,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreAudioDeviceDescriptor {
    pub device_id: String,
    pub name: String,
    pub role: DeviceRole,
    pub transport: DeviceTransportType,
    pub priority: u32,
    pub supported_sample_rates: BTreeSet<u32>,
    pub supported_buffer_sizes: BTreeSet<u32>,
    pub output_channels: u16,
    pub input_channels: u16,
    pub alive: DeviceAliveFlag,
    pub status: DeviceStatus,
    pub last_callback_ms: u64,
    pub consecutive_missed_callbacks: u32,
}

impl CoreAudioDeviceDescriptor {
    pub fn validate(&self) -> Result<(), CoreAudioAliveSpecError> {
        if self.device_id.trim().is_empty() {
            return Err(CoreAudioAliveSpecError::EmptyDeviceId);
        }
        if self.output_channels == 0 {
            return Err(CoreAudioAliveSpecError::InvalidChannelCount(
                self.output_channels,
            ));
        }
        if self.supported_sample_rates.is_empty() {
            return Err(CoreAudioAliveSpecError::InvalidSampleRate(0));
        }
        for rate in &self.supported_sample_rates {
            if *rate < MIN_SAMPLE_RATE || *rate > MAX_SAMPLE_RATE {
                return Err(CoreAudioAliveSpecError::InvalidSampleRate(*rate));
            }
        }
        if self.supported_buffer_sizes.is_empty() {
            return Err(CoreAudioAliveSpecError::InvalidBufferSize(0));
        }
        for size in &self.supported_buffer_sizes {
            if *size < MIN_BUFFER_SIZE || *size > MAX_BUFFER_SIZE {
                return Err(CoreAudioAliveSpecError::InvalidBufferSize(*size));
            }
        }
        Ok(())
    }

    pub fn is_healthy_candidate(&self) -> bool {
        self.alive.is_alive() && matches!(self.status, DeviceStatus::Online)
    }

    pub fn supports_stream(
        &self,
        sample_rate: u32,
        buffer_size: u32,
        required_output_channels: u16,
        strict_sample_rate: bool,
    ) -> bool {
        if self.output_channels < required_output_channels {
            return false;
        }
        if !self.supported_buffer_sizes.contains(&buffer_size) {
            return false;
        }
        if strict_sample_rate {
            self.supported_sample_rates.contains(&sample_rate)
        } else {
            !self.supported_sample_rates.is_empty()
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeCurve {
    Linear,
    EqualPowerCosine,
    Exponential,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReconnectPolicy {
    pub disconnect_debounce_ms: u64,
    pub max_missed_callbacks: u32,
    pub fade_out_frames: u32,
    pub fade_in_frames: u32,
    pub fade_curve: FadeCurve,
    pub takeover_timeout_ms: u64,
    pub auto_restore_primary: bool,
    pub allow_virtual_null_fallback: bool,
    pub strict_sample_rate_match: bool,
}

impl ReconnectPolicy {
    pub fn default_policy() -> Self {
        Self {
            disconnect_debounce_ms: 50,
            max_missed_callbacks: 3,
            fade_out_frames: 256,
            fade_in_frames: 256,
            fade_curve: FadeCurve::EqualPowerCosine,
            takeover_timeout_ms: 2_000,
            auto_restore_primary: true,
            allow_virtual_null_fallback: true,
            strict_sample_rate_match: false,
        }
    }

    pub fn validate(&self) -> Result<(), CoreAudioAliveSpecError> {
        if self.disconnect_debounce_ms == 0 {
            return Err(CoreAudioAliveSpecError::InvalidDebounceMs(
                self.disconnect_debounce_ms,
            ));
        }
        if self.max_missed_callbacks == 0 {
            return Err(CoreAudioAliveSpecError::InvalidMaxMissedCallbacks(
                self.max_missed_callbacks,
            ));
        }
        if self.fade_out_frames == 0 || self.fade_out_frames > MAX_FADE_FRAMES {
            return Err(CoreAudioAliveSpecError::InvalidFadeFrames(
                self.fade_out_frames,
            ));
        }
        if self.fade_in_frames == 0 || self.fade_in_frames > MAX_FADE_FRAMES {
            return Err(CoreAudioAliveSpecError::InvalidFadeFrames(
                self.fade_in_frames,
            ));
        }
        if self.takeover_timeout_ms == 0 {
            return Err(CoreAudioAliveSpecError::InvalidRecoveryTimeoutMs(
                self.takeover_timeout_ms,
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FadeDirection {
    FadeOut,
    FadeIn,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FadeRampState {
    pub direction: FadeDirection,
    pub total_frames: u32,
    pub processed_frames: u32,
    pub curve: FadeCurve,
    pub active: bool,
}

impl FadeRampState {
    pub fn new_fade_out(
        total_frames: u32,
        curve: FadeCurve,
    ) -> Result<Self, CoreAudioAliveSpecError> {
        if total_frames == 0 || total_frames > MAX_FADE_FRAMES {
            return Err(CoreAudioAliveSpecError::InvalidFadeFrames(total_frames));
        }
        Ok(Self {
            direction: FadeDirection::FadeOut,
            total_frames,
            processed_frames: 0,
            curve,
            active: true,
        })
    }

    pub fn new_fade_in(
        total_frames: u32,
        curve: FadeCurve,
    ) -> Result<Self, CoreAudioAliveSpecError> {
        if total_frames == 0 || total_frames > MAX_FADE_FRAMES {
            return Err(CoreAudioAliveSpecError::InvalidFadeFrames(total_frames));
        }
        Ok(Self {
            direction: FadeDirection::FadeIn,
            total_frames,
            processed_frames: 0,
            curve,
            active: true,
        })
    }

    pub fn is_complete(&self) -> bool {
        !self.active || self.processed_frames >= self.total_frames
    }

    pub fn progress_ratio(&self) -> f32 {
        if self.total_frames == 0 {
            return 1.0;
        }
        let ratio = self.processed_frames as f32 / self.total_frames as f32;
        ratio.clamp(0.0, 1.0)
    }

    pub fn gain_at_frame(&self, frame_index: u32) -> f32 {
        if self.total_frames <= 1 {
            return match self.direction {
                FadeDirection::FadeOut => 0.0,
                FadeDirection::FadeIn => 1.0,
            };
        }
        let clamped = frame_index.min(self.total_frames);
        let t = (clamped as f32 / self.total_frames as f32).clamp(0.0, 1.0);
        let shaped = match self.curve {
            FadeCurve::Linear => t,
            FadeCurve::EqualPowerCosine => {
                let half_pi = core::f32::consts::FRAC_PI_2;
                (t * half_pi).sin().clamp(0.0, 1.0)
            }
            FadeCurve::Exponential => (t * t).clamp(0.0, 1.0),
        };
        let raw = match self.direction {
            FadeDirection::FadeOut => match self.curve {
                FadeCurve::EqualPowerCosine => {
                    let half_pi = core::f32::consts::FRAC_PI_2;
                    (t * half_pi).cos().clamp(0.0, 1.0)
                }
                _ => (1.0 - shaped).clamp(0.0, 1.0),
            },
            FadeDirection::FadeIn => shaped,
        };
        if raw.is_finite() {
            raw.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    pub fn apply_interleaved(
        &mut self,
        buffer: &mut [f32],
        channels: u16,
    ) -> Result<bool, CoreAudioAliveSpecError> {
        let ch = usize::from(channels);
        if ch == 0 {
            return Err(CoreAudioAliveSpecError::InvalidChannelCount(channels));
        }
        if !buffer.len().is_multiple_of(ch) {
            return Err(CoreAudioAliveSpecError::FadeBufferLengthMismatch {
                expected: ch,
                actual: buffer.len(),
            });
        }
        let frames = buffer.len() / ch;
        for frame in 0..frames {
            let gain = if self.processed_frames >= self.total_frames {
                match self.direction {
                    FadeDirection::FadeOut => 0.0,
                    FadeDirection::FadeIn => 1.0,
                }
            } else {
                let g = self.gain_at_frame(self.processed_frames);
                self.processed_frames = self.processed_frames.saturating_add(1);
                g
            };
            let start = frame * ch;
            for sample in &mut buffer[start..start + ch] {
                let scaled = if sample.is_finite() {
                    *sample * gain
                } else {
                    0.0
                };
                *sample = if scaled.abs() < 1.0e-15 { 0.0 } else { scaled };
            }
        }
        if self.processed_frames >= self.total_frames {
            self.active = false;
            return Ok(true);
        }
        Ok(false)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionPhase {
    Idle,
    Running,
    DebouncePending,
    FadingOut,
    SwitchingDevice,
    FadingIn,
    DegradedSilent,
    Faulted,
}

impl SessionPhase {
    pub fn label(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Running => "运行中",
            Self::DebouncePending => "断连防抖中",
            Self::FadingOut => "静音淡出中",
            Self::SwitchingDevice => "设备切换中",
            Self::FadingIn => "恢复淡入中",
            Self::DegradedSilent => "静音降级中",
            Self::Faulted => "故障",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ListenerEvent {
    PropertyChanged {
        device_id: String,
        address: CoreAudioPropertyAddress,
        value: u32,
        timestamp_ms: u64,
    },
    CallbackHeartbeat {
        device_id: String,
        timestamp_ms: u64,
    },
    CallbackMissed {
        device_id: String,
        timestamp_ms: u64,
    },
    TimerTick {
        timestamp_ms: u64,
    },
    DeviceAdded {
        descriptor: CoreAudioDeviceDescriptor,
        timestamp_ms: u64,
    },
    DeviceRemoved {
        device_id: String,
        timestamp_ms: u64,
    },
    FadeCompleted {
        timestamp_ms: u64,
    },
    TakeoverAck {
        device_id: String,
        timestamp_ms: u64,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TakeoverAction {
    NoOp,
    StartDebounce {
        device_id: String,
        deadline_ms: u64,
    },
    CancelDebounce {
        device_id: String,
    },
    BeginFadeOut {
        device_id: String,
        frames: u32,
        curve: FadeCurve,
    },
    SwitchToFallback {
        from_device_id: String,
        to_device_id: String,
        resample_required: bool,
    },
    BeginFadeIn {
        device_id: String,
        frames: u32,
        curve: FadeCurve,
    },
    EnterDegradedSilent {
        from_device_id: String,
        reason: String,
    },
    RestorePrimary {
        from_device_id: String,
        primary_device_id: String,
    },
    MarkFaulted {
        reason: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TransitionRecord {
    pub timestamp_ms: u64,
    pub from_phase: SessionPhase,
    pub to_phase: SessionPhase,
    pub active_device_id: String,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SupervisorStats {
    pub disconnect_count: u64,
    pub takeover_count: u64,
    pub degraded_count: u64,
    pub false_alarm_cancelled_count: u64,
    pub total_transitions: usize,
    pub registered_devices: usize,
}

#[derive(Clone, Debug)]
pub struct CoreAudioAliveSupervisor {
    policy: ReconnectPolicy,
    target_sample_rate: u32,
    target_buffer_size: u32,
    required_output_channels: u16,
    devices: BTreeMap<String, CoreAudioDeviceDescriptor>,
    active_device_id: Option<String>,
    primary_device_id: Option<String>,
    pending_fallback_id: Option<String>,
    phase: SessionPhase,
    debounce_started_ms: Option<u64>,
    switch_started_ms: Option<u64>,
    last_timestamp_ms: u64,
    history: Vec<TransitionRecord>,
    active_fade: Option<FadeRampState>,
    disconnect_count: u64,
    takeover_count: u64,
    degraded_count: u64,
    false_alarm_cancelled_count: u64,
}

impl CoreAudioAliveSupervisor {
    pub fn new(
        policy: ReconnectPolicy,
        target_sample_rate: u32,
        target_buffer_size: u32,
        required_output_channels: u16,
    ) -> Result<Self, CoreAudioAliveSpecError> {
        policy.validate()?;
        if !(MIN_SAMPLE_RATE..=MAX_SAMPLE_RATE).contains(&target_sample_rate) {
            return Err(CoreAudioAliveSpecError::InvalidSampleRate(
                target_sample_rate,
            ));
        }
        if !(MIN_BUFFER_SIZE..=MAX_BUFFER_SIZE).contains(&target_buffer_size) {
            return Err(CoreAudioAliveSpecError::InvalidBufferSize(
                target_buffer_size,
            ));
        }
        if required_output_channels == 0 {
            return Err(CoreAudioAliveSpecError::InvalidChannelCount(
                required_output_channels,
            ));
        }
        Ok(Self {
            policy,
            target_sample_rate,
            target_buffer_size,
            required_output_channels,
            devices: BTreeMap::new(),
            active_device_id: None,
            primary_device_id: None,
            pending_fallback_id: None,
            phase: SessionPhase::Idle,
            debounce_started_ms: None,
            switch_started_ms: None,
            last_timestamp_ms: 0,
            history: Vec::new(),
            active_fade: None,
            disconnect_count: 0,
            takeover_count: 0,
            degraded_count: 0,
            false_alarm_cancelled_count: 0,
        })
    }

    pub fn register_device(
        &mut self,
        descriptor: CoreAudioDeviceDescriptor,
    ) -> Result<(), CoreAudioAliveSpecError> {
        descriptor.validate()?;
        if self.devices.contains_key(&descriptor.device_id) {
            return Err(CoreAudioAliveSpecError::DuplicateDevice(
                descriptor.device_id,
            ));
        }
        if descriptor.role == DeviceRole::Primary && self.primary_device_id.is_none() {
            self.primary_device_id = Some(descriptor.device_id.clone());
        }
        self.devices
            .insert(descriptor.device_id.clone(), descriptor);
        Ok(())
    }

    pub fn start_session(
        &mut self,
        device_id: &str,
        timestamp_ms: u64,
    ) -> Result<(), CoreAudioAliveSpecError> {
        self.check_timestamp(timestamp_ms)?;
        let device = self
            .devices
            .get(device_id)
            .ok_or_else(|| CoreAudioAliveSpecError::UnknownDevice(device_id.to_string()))?;
        if !device.is_healthy_candidate() {
            return Err(CoreAudioAliveSpecError::IncompatibleFallbackConfig {
                device_id: device_id.to_string(),
                reason: "设备未处于存活在线状态".to_string(),
            });
        }
        if !device.supports_stream(
            self.target_sample_rate,
            self.target_buffer_size,
            self.required_output_channels,
            self.policy.strict_sample_rate_match,
        ) {
            return Err(CoreAudioAliveSpecError::IncompatibleFallbackConfig {
                device_id: device_id.to_string(),
                reason: "设备不支持目标采样率、缓冲帧数或输出声道数".to_string(),
            });
        }
        if self.phase != SessionPhase::Idle {
            return Err(CoreAudioAliveSpecError::InvalidStateTransition {
                from: self.phase.label().to_string(),
                to: SessionPhase::Running.label().to_string(),
            });
        }
        self.last_timestamp_ms = timestamp_ms;
        self.active_device_id = Some(device_id.to_string());
        if self.primary_device_id.is_none() {
            self.primary_device_id = Some(device_id.to_string());
        }
        self.record_transition(
            timestamp_ms,
            SessionPhase::Running,
            device_id,
            "启动监控会话",
        );
        Ok(())
    }

    pub fn phase(&self) -> SessionPhase {
        self.phase
    }

    pub fn active_device_id(&self) -> Option<&str> {
        self.active_device_id.as_deref()
    }

    pub fn devices(&self) -> &BTreeMap<String, CoreAudioDeviceDescriptor> {
        &self.devices
    }

    pub fn history(&self) -> &[TransitionRecord] {
        &self.history
    }

    pub fn stats(&self) -> SupervisorStats {
        SupervisorStats {
            disconnect_count: self.disconnect_count,
            takeover_count: self.takeover_count,
            degraded_count: self.degraded_count,
            false_alarm_cancelled_count: self.false_alarm_cancelled_count,
            total_transitions: self.history.len(),
            registered_devices: self.devices.len(),
        }
    }

    pub fn active_fade(&self) -> Option<&FadeRampState> {
        self.active_fade.as_ref()
    }

    pub fn select_best_fallback(&self, exclude_device_id: &str) -> Option<(String, bool)> {
        let mut best: Option<(u8, u32, &str, bool)> = None;
        for (id, dev) in &self.devices {
            if id == exclude_device_id {
                continue;
            }
            if !dev.is_healthy_candidate() {
                continue;
            }
            if dev.role == DeviceRole::VirtualNull && !self.policy.allow_virtual_null_fallback {
                continue;
            }
            if !dev.supports_stream(
                self.target_sample_rate,
                self.target_buffer_size,
                self.required_output_channels,
                self.policy.strict_sample_rate_match,
            ) {
                continue;
            }
            let role_rank = match dev.role {
                DeviceRole::Primary => 0,
                DeviceRole::Fallback => 1,
                DeviceRole::VirtualNull => 2,
            };
            let resample_required = !dev
                .supported_sample_rates
                .contains(&self.target_sample_rate);
            let candidate = (role_rank, dev.priority, id.as_str(), resample_required);
            let replace = match best {
                None => true,
                Some(current) => {
                    (candidate.0, candidate.1, candidate.2) < (current.0, current.1, current.2)
                }
            };
            if replace {
                best = Some(candidate);
            }
        }
        best.map(|(_, _, id, resample)| (id.to_string(), resample))
    }

    pub fn apply_fade_step(
        &mut self,
        buffer: &mut [f32],
        channels: u16,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        self.check_timestamp(timestamp_ms)?;
        let Some(mut fade) = self.active_fade.take() else {
            return Ok(TakeoverAction::NoOp);
        };
        let done = fade.apply_interleaved(buffer, channels)?;
        if done {
            self.process_event(ListenerEvent::FadeCompleted { timestamp_ms })
        } else {
            self.last_timestamp_ms = timestamp_ms;
            self.active_fade = Some(fade);
            Ok(TakeoverAction::NoOp)
        }
    }

    pub fn process_event(
        &mut self,
        event: ListenerEvent,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        if self.phase == SessionPhase::Idle {
            return Err(CoreAudioAliveSpecError::SessionNotStarted);
        }
        match event {
            ListenerEvent::PropertyChanged {
                device_id,
                address,
                value,
                timestamp_ms,
            } => {
                self.check_timestamp(timestamp_ms)?;
                address.validate()?;
                let flag = DeviceAliveFlag::from_u32(value)?;
                self.last_timestamp_ms = timestamp_ms;
                self.handle_alive_change(&device_id, flag, timestamp_ms)
            }
            ListenerEvent::CallbackHeartbeat {
                device_id,
                timestamp_ms,
            } => {
                self.check_timestamp(timestamp_ms)?;
                self.last_timestamp_ms = timestamp_ms;
                self.handle_heartbeat(&device_id, timestamp_ms)
            }
            ListenerEvent::CallbackMissed {
                device_id,
                timestamp_ms,
            } => {
                self.check_timestamp(timestamp_ms)?;
                self.last_timestamp_ms = timestamp_ms;
                self.handle_missed_callback(&device_id, timestamp_ms)
            }
            ListenerEvent::TimerTick { timestamp_ms } => {
                self.check_timestamp(timestamp_ms)?;
                self.last_timestamp_ms = timestamp_ms;
                self.handle_timer_tick(timestamp_ms)
            }
            ListenerEvent::DeviceAdded {
                descriptor,
                timestamp_ms,
            } => {
                self.check_timestamp(timestamp_ms)?;
                self.last_timestamp_ms = timestamp_ms;
                self.handle_device_added(descriptor, timestamp_ms)
            }
            ListenerEvent::DeviceRemoved {
                device_id,
                timestamp_ms,
            } => {
                self.check_timestamp(timestamp_ms)?;
                self.last_timestamp_ms = timestamp_ms;
                self.handle_device_removed(&device_id, timestamp_ms)
            }
            ListenerEvent::FadeCompleted { timestamp_ms } => {
                self.check_timestamp(timestamp_ms)?;
                self.last_timestamp_ms = timestamp_ms;
                self.handle_fade_completed(timestamp_ms)
            }
            ListenerEvent::TakeoverAck {
                device_id,
                timestamp_ms,
            } => {
                self.check_timestamp(timestamp_ms)?;
                self.last_timestamp_ms = timestamp_ms;
                self.handle_takeover_ack(&device_id, timestamp_ms)
            }
        }
    }

    pub fn audit_summary(&self) -> String {
        let active = self.active_device_id.as_deref().unwrap_or("无");
        format!(
            "状态={} 活动设备={} 断连={} 接管={} 降级={} 误报取消={}",
            self.phase.label(),
            active,
            self.disconnect_count,
            self.takeover_count,
            self.degraded_count,
            self.false_alarm_cancelled_count
        )
    }

    fn check_timestamp(&self, next_ms: u64) -> Result<(), CoreAudioAliveSpecError> {
        if next_ms < self.last_timestamp_ms {
            return Err(CoreAudioAliveSpecError::InvalidTimestamp {
                prev_ms: self.last_timestamp_ms,
                next_ms,
            });
        }
        Ok(())
    }

    fn record_transition(
        &mut self,
        timestamp_ms: u64,
        to_phase: SessionPhase,
        active_device_id: &str,
        reason: &str,
    ) {
        let from_phase = self.phase;
        self.phase = to_phase;
        self.history.push(TransitionRecord {
            timestamp_ms,
            from_phase,
            to_phase,
            active_device_id: active_device_id.to_string(),
            reason: reason.to_string(),
        });
    }

    fn handle_alive_change(
        &mut self,
        device_id: &str,
        flag: DeviceAliveFlag,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        let dev = self
            .devices
            .get_mut(device_id)
            .ok_or_else(|| CoreAudioAliveSpecError::UnknownDevice(device_id.to_string()))?;
        dev.alive = flag;
        let is_active = self.active_device_id.as_deref() == Some(device_id);
        match flag {
            DeviceAliveFlag::Dead => {
                dev.status = DeviceStatus::SuspectDisconnect;
                if is_active && self.phase == SessionPhase::Running {
                    let deadline = timestamp_ms.saturating_add(self.policy.disconnect_debounce_ms);
                    self.debounce_started_ms = Some(timestamp_ms);
                    self.record_transition(
                        timestamp_ms,
                        SessionPhase::DebouncePending,
                        device_id,
                        "收到 DeviceIsAlive=0，启动断连防抖",
                    );
                    return Ok(TakeoverAction::StartDebounce {
                        device_id: device_id.to_string(),
                        deadline_ms: deadline,
                    });
                }
                if !is_active {
                    dev.status = DeviceStatus::Disconnected;
                }
                Ok(TakeoverAction::NoOp)
            }
            DeviceAliveFlag::Alive => {
                dev.status = DeviceStatus::Online;
                dev.consecutive_missed_callbacks = 0;
                if is_active && self.phase == SessionPhase::DebouncePending {
                    self.debounce_started_ms = None;
                    self.false_alarm_cancelled_count =
                        self.false_alarm_cancelled_count.saturating_add(1);
                    self.record_transition(
                        timestamp_ms,
                        SessionPhase::Running,
                        device_id,
                        "防抖期内收到 DeviceIsAlive=1，取消断连判定",
                    );
                    return Ok(TakeoverAction::CancelDebounce {
                        device_id: device_id.to_string(),
                    });
                }
                if self.policy.auto_restore_primary
                    && self.primary_device_id.as_deref() == Some(device_id)
                    && self.active_device_id.as_deref() != Some(device_id)
                    && matches!(
                        self.phase,
                        SessionPhase::Running | SessionPhase::DegradedSilent
                    )
                {
                    let from_id = self.active_device_id.clone().unwrap_or_default();
                    self.pending_fallback_id = Some(device_id.to_string());
                    self.switch_started_ms = Some(timestamp_ms);
                    self.active_fade = Some(FadeRampState::new_fade_out(
                        self.policy.fade_out_frames,
                        self.policy.fade_curve,
                    )?);
                    self.record_transition(
                        timestamp_ms,
                        SessionPhase::FadingOut,
                        &from_id,
                        "主设备恢复在线，开始静音淡出以切回主设备",
                    );
                    return Ok(TakeoverAction::RestorePrimary {
                        from_device_id: from_id,
                        primary_device_id: device_id.to_string(),
                    });
                }
                Ok(TakeoverAction::NoOp)
            }
        }
    }

    fn handle_heartbeat(
        &mut self,
        device_id: &str,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        let dev = self
            .devices
            .get_mut(device_id)
            .ok_or_else(|| CoreAudioAliveSpecError::UnknownDevice(device_id.to_string()))?;
        dev.last_callback_ms = timestamp_ms;
        dev.consecutive_missed_callbacks = 0;
        if self.active_device_id.as_deref() == Some(device_id)
            && self.phase == SessionPhase::DebouncePending
            && dev.alive.is_alive()
        {
            dev.status = DeviceStatus::Online;
            self.debounce_started_ms = None;
            self.false_alarm_cancelled_count = self.false_alarm_cancelled_count.saturating_add(1);
            self.record_transition(
                timestamp_ms,
                SessionPhase::Running,
                device_id,
                "防抖期内回调恢复，取消断连判定",
            );
            return Ok(TakeoverAction::CancelDebounce {
                device_id: device_id.to_string(),
            });
        }
        Ok(TakeoverAction::NoOp)
    }

    fn handle_missed_callback(
        &mut self,
        device_id: &str,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        let dev = self
            .devices
            .get_mut(device_id)
            .ok_or_else(|| CoreAudioAliveSpecError::UnknownDevice(device_id.to_string()))?;
        dev.consecutive_missed_callbacks = dev.consecutive_missed_callbacks.saturating_add(1);
        let missed = dev.consecutive_missed_callbacks;
        let is_active = self.active_device_id.as_deref() == Some(device_id);
        if is_active
            && self.phase == SessionPhase::Running
            && missed >= self.policy.max_missed_callbacks
        {
            dev.status = DeviceStatus::SuspectDisconnect;
            self.debounce_started_ms = Some(timestamp_ms);
            let deadline = timestamp_ms.saturating_add(self.policy.disconnect_debounce_ms);
            self.record_transition(
                timestamp_ms,
                SessionPhase::DebouncePending,
                device_id,
                "连续丢失回调达到阈值，启动断连防抖",
            );
            return Ok(TakeoverAction::StartDebounce {
                device_id: device_id.to_string(),
                deadline_ms: deadline,
            });
        }
        Ok(TakeoverAction::NoOp)
    }

    fn handle_timer_tick(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        if self.phase == SessionPhase::DebouncePending {
            let started = self.debounce_started_ms.unwrap_or(timestamp_ms);
            if timestamp_ms.saturating_sub(started) >= self.policy.disconnect_debounce_ms {
                let active_id = self.active_device_id.clone().unwrap_or_default();
                if let Some(dev) = self.devices.get_mut(&active_id) {
                    dev.status = DeviceStatus::Disconnected;
                    dev.alive = DeviceAliveFlag::Dead;
                }
                self.disconnect_count = self.disconnect_count.saturating_add(1);
                self.debounce_started_ms = None;
                self.active_fade = Some(FadeRampState::new_fade_out(
                    self.policy.fade_out_frames,
                    self.policy.fade_curve,
                )?);
                self.record_transition(
                    timestamp_ms,
                    SessionPhase::FadingOut,
                    &active_id,
                    "防抖超时确认断连，执行静音淡出",
                );
                return Ok(TakeoverAction::BeginFadeOut {
                    device_id: active_id,
                    frames: self.policy.fade_out_frames,
                    curve: self.policy.fade_curve,
                });
            }
        }
        if self.phase == SessionPhase::SwitchingDevice {
            let started = self.switch_started_ms.unwrap_or(timestamp_ms);
            if timestamp_ms.saturating_sub(started) >= self.policy.takeover_timeout_ms {
                let target = self.pending_fallback_id.take().unwrap_or_default();
                if let Some(dev) = self.devices.get_mut(&target) {
                    dev.status = DeviceStatus::Failed;
                }
                self.switch_started_ms = None;
                let reason = format!("备用设备接管超时：{target}");
                self.record_transition(timestamp_ms, SessionPhase::Faulted, &target, &reason);
                return Ok(TakeoverAction::MarkFaulted { reason });
            }
        }
        Ok(TakeoverAction::NoOp)
    }

    fn handle_device_added(
        &mut self,
        descriptor: CoreAudioDeviceDescriptor,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        descriptor.validate()?;
        let new_id = descriptor.device_id.clone();
        let is_primary = self.primary_device_id.as_deref() == Some(new_id.as_str())
            || (descriptor.role == DeviceRole::Primary && self.primary_device_id.is_none());
        if is_primary {
            self.primary_device_id = Some(new_id.clone());
        }
        let is_healthy = descriptor.is_healthy_candidate();
        self.devices.insert(new_id.clone(), descriptor);
        if self.phase == SessionPhase::DegradedSilent && is_healthy {
            if let Some(dev) = self.devices.get(&new_id)
                && dev.supports_stream(
                    self.target_sample_rate,
                    self.target_buffer_size,
                    self.required_output_channels,
                    self.policy.strict_sample_rate_match,
                )
            {
                let from_id = self.active_device_id.clone().unwrap_or_default();
                let resample = !dev
                    .supported_sample_rates
                    .contains(&self.target_sample_rate);
                self.pending_fallback_id = Some(new_id.clone());
                self.switch_started_ms = Some(timestamp_ms);
                self.record_transition(
                    timestamp_ms,
                    SessionPhase::SwitchingDevice,
                    &new_id,
                    "静音降级期间检测到新设备上线，启动接管",
                );
                if is_primary {
                    return Ok(TakeoverAction::RestorePrimary {
                        from_device_id: from_id,
                        primary_device_id: new_id,
                    });
                }
                return Ok(TakeoverAction::SwitchToFallback {
                    from_device_id: from_id,
                    to_device_id: new_id,
                    resample_required: resample,
                });
            }
        }
        Ok(TakeoverAction::NoOp)
    }

    fn handle_device_removed(
        &mut self,
        device_id: &str,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        let Some(dev) = self.devices.get_mut(device_id) else {
            return Err(CoreAudioAliveSpecError::UnknownDevice(
                device_id.to_string(),
            ));
        };
        dev.alive = DeviceAliveFlag::Dead;
        dev.status = DeviceStatus::Disconnected;
        let is_active = self.active_device_id.as_deref() == Some(device_id);
        if !is_active {
            return Ok(TakeoverAction::NoOp);
        }
        if matches!(
            self.phase,
            SessionPhase::Running | SessionPhase::DebouncePending
        ) {
            self.disconnect_count = self.disconnect_count.saturating_add(1);
            self.debounce_started_ms = None;
            self.active_fade = Some(FadeRampState::new_fade_out(
                self.policy.fade_out_frames,
                self.policy.fade_curve,
            )?);
            self.record_transition(
                timestamp_ms,
                SessionPhase::FadingOut,
                device_id,
                "活动设备被热拔出，立即执行静音淡出",
            );
            return Ok(TakeoverAction::BeginFadeOut {
                device_id: device_id.to_string(),
                frames: self.policy.fade_out_frames,
                curve: self.policy.fade_curve,
            });
        }
        Ok(TakeoverAction::NoOp)
    }

    fn handle_fade_completed(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        self.active_fade = None;
        match self.phase {
            SessionPhase::FadingOut => {
                let from_id = self.active_device_id.clone().unwrap_or_default();
                let explicit_target = self.pending_fallback_id.clone();
                if let Some(target_id) = explicit_target {
                    let resample = self
                        .devices
                        .get(&target_id)
                        .map(|d| !d.supported_sample_rates.contains(&self.target_sample_rate))
                        .unwrap_or(false);
                    self.switch_started_ms = Some(timestamp_ms);
                    self.record_transition(
                        timestamp_ms,
                        SessionPhase::SwitchingDevice,
                        &target_id,
                        "静音淡出完成，切换至目标设备",
                    );
                    return Ok(TakeoverAction::SwitchToFallback {
                        from_device_id: from_id,
                        to_device_id: target_id,
                        resample_required: resample,
                    });
                }
                if let Some((fallback_id, resample)) = self.select_best_fallback(&from_id) {
                    self.pending_fallback_id = Some(fallback_id.clone());
                    self.switch_started_ms = Some(timestamp_ms);
                    self.record_transition(
                        timestamp_ms,
                        SessionPhase::SwitchingDevice,
                        &fallback_id,
                        "静音淡出完成，选择最优备用设备接管",
                    );
                    Ok(TakeoverAction::SwitchToFallback {
                        from_device_id: from_id,
                        to_device_id: fallback_id,
                        resample_required: resample,
                    })
                } else {
                    self.degraded_count = self.degraded_count.saturating_add(1);
                    let reason = "无可用健康备用设备，进入静音降级".to_string();
                    self.record_transition(
                        timestamp_ms,
                        SessionPhase::DegradedSilent,
                        &from_id,
                        &reason,
                    );
                    Ok(TakeoverAction::EnterDegradedSilent {
                        from_device_id: from_id,
                        reason,
                    })
                }
            }
            SessionPhase::FadingIn => {
                let active_id = self.active_device_id.clone().unwrap_or_default();
                self.record_transition(
                    timestamp_ms,
                    SessionPhase::Running,
                    &active_id,
                    "恢复淡入完成，会话回到运行状态",
                );
                Ok(TakeoverAction::NoOp)
            }
            other => Err(CoreAudioAliveSpecError::InvalidStateTransition {
                from: other.label().to_string(),
                to: SessionPhase::Running.label().to_string(),
            }),
        }
    }

    fn handle_takeover_ack(
        &mut self,
        device_id: &str,
        timestamp_ms: u64,
    ) -> Result<TakeoverAction, CoreAudioAliveSpecError> {
        if self.phase != SessionPhase::SwitchingDevice {
            return Err(CoreAudioAliveSpecError::InvalidStateTransition {
                from: self.phase.label().to_string(),
                to: SessionPhase::FadingIn.label().to_string(),
            });
        }
        let expected = self.pending_fallback_id.as_deref().unwrap_or("");
        if device_id != expected {
            return Err(CoreAudioAliveSpecError::IncompatibleFallbackConfig {
                device_id: device_id.to_string(),
                reason: format!("确认设备与待接管设备不一致，期望 {expected}"),
            });
        }
        if let Some(dev) = self.devices.get_mut(device_id) {
            dev.status = DeviceStatus::Online;
            dev.alive = DeviceAliveFlag::Alive;
            dev.consecutive_missed_callbacks = 0;
            dev.last_callback_ms = timestamp_ms;
        }
        self.pending_fallback_id = None;
        self.switch_started_ms = None;
        self.active_device_id = Some(device_id.to_string());
        self.takeover_count = self.takeover_count.saturating_add(1);
        self.active_fade = Some(FadeRampState::new_fade_in(
            self.policy.fade_in_frames,
            self.policy.fade_curve,
        )?);
        self.record_transition(
            timestamp_ms,
            SessionPhase::FadingIn,
            device_id,
            "备用设备接管确认，开始静音淡入",
        );
        Ok(TakeoverAction::BeginFadeIn {
            device_id: device_id.to_string(),
            frames: self.policy.fade_in_frames,
            curve: self.policy.fade_curve,
        })
    }
}

#[cfg(test)]
mod tests;
