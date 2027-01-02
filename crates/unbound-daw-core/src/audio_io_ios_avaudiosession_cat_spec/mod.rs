use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvAudioSessionCategory {
    Playback,
    PlayAndRecord,
    Record,
    Ambient,
    SoloAmbient,
    MultiRoute,
}

impl AvAudioSessionCategory {
    pub fn supports_input(self) -> bool {
        matches!(self, Self::PlayAndRecord | Self::Record | Self::MultiRoute)
    }

    pub fn supports_output(self) -> bool {
        matches!(
            self,
            Self::Playback
                | Self::PlayAndRecord
                | Self::Ambient
                | Self::SoloAmbient
                | Self::MultiRoute
        )
    }

    pub fn ignores_silent_switch(self) -> bool {
        matches!(
            self,
            Self::Playback | Self::PlayAndRecord | Self::Record | Self::MultiRoute
        )
    }

    pub fn allows_background_audio(self) -> bool {
        matches!(
            self,
            Self::Playback | Self::PlayAndRecord | Self::Record | Self::MultiRoute
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Playback => "播放模式",
            Self::PlayAndRecord => "录音与播放模式",
            Self::Record => "纯录音模式",
            Self::Ambient => "环境混音模式",
            Self::SoloAmbient => "独占环境模式",
            Self::MultiRoute => "多路由模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvAudioSessionMode {
    Default,
    Measurement,
    VoiceChat,
    VideoRecording,
    SpokenAudio,
    GameChat,
}

impl AvAudioSessionMode {
    pub fn is_compatible_with(self, category: AvAudioSessionCategory) -> bool {
        match self {
            Self::Default => true,
            Self::Measurement => matches!(
                category,
                AvAudioSessionCategory::Playback
                    | AvAudioSessionCategory::PlayAndRecord
                    | AvAudioSessionCategory::Record
            ),
            Self::VoiceChat | Self::VideoRecording | Self::GameChat => {
                matches!(category, AvAudioSessionCategory::PlayAndRecord)
            }
            Self::SpokenAudio => matches!(
                category,
                AvAudioSessionCategory::Playback | AvAudioSessionCategory::PlayAndRecord
            ),
        }
    }

    pub fn bypasses_system_signal_processing(self) -> bool {
        matches!(self, Self::Measurement)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Default => "默认子模式",
            Self::Measurement => "低处理测量子模式",
            Self::VoiceChat => "语音通话子模式",
            Self::VideoRecording => "视频录制子模式",
            Self::SpokenAudio => "口语音频子模式",
            Self::GameChat => "游戏语音子模式",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AvAudioSessionCategoryOption {
    MixWithOthers,
    DuckOthers,
    InterruptSpokenAudioAndMixWithOthers,
    AllowBluetoothHfp,
    AllowBluetoothA2dp,
    AllowAirPlay,
    DefaultToSpeaker,
    OverrideMutedMicrophoneInterruption,
}

impl AvAudioSessionCategoryOption {
    pub fn is_allowed_for(self, category: AvAudioSessionCategory) -> bool {
        match self {
            Self::MixWithOthers => matches!(
                category,
                AvAudioSessionCategory::Playback
                    | AvAudioSessionCategory::PlayAndRecord
                    | AvAudioSessionCategory::Ambient
            ),
            Self::DuckOthers | Self::InterruptSpokenAudioAndMixWithOthers => matches!(
                category,
                AvAudioSessionCategory::Playback
                    | AvAudioSessionCategory::PlayAndRecord
                    | AvAudioSessionCategory::MultiRoute
            ),
            Self::AllowBluetoothHfp | Self::OverrideMutedMicrophoneInterruption => matches!(
                category,
                AvAudioSessionCategory::PlayAndRecord | AvAudioSessionCategory::Record
            ),
            Self::AllowBluetoothA2dp | Self::AllowAirPlay | Self::DefaultToSpeaker => {
                matches!(category, AvAudioSessionCategory::PlayAndRecord)
            }
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::MixWithOthers => "允许与其他应用混音",
            Self::DuckOthers => "闪避其他应用音量",
            Self::InterruptSpokenAudioAndMixWithOthers => "中断口语音频并混音",
            Self::AllowBluetoothHfp => "允许蓝牙免提双向通信",
            Self::AllowBluetoothA2dp => "允许蓝牙高质量立体声输出",
            Self::AllowAirPlay => "允许隔空播放输出",
            Self::DefaultToSpeaker => "默认路由至扬声器",
            Self::OverrideMutedMicrophoneInterruption => "忽略静音麦克风中断",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AvAudioSessionSpecError {
    IncompatibleModeForCategory {
        category: AvAudioSessionCategory,
        mode: AvAudioSessionMode,
    },
    UnsupportedOptionForCategory {
        category: AvAudioSessionCategory,
        option: AvAudioSessionCategoryOption,
    },
    InvalidSampleRateHz {
        sample_rate_hz: u32,
    },
    InvalidBufferDurationUs {
        duration_us: u32,
    },
    InvalidRetryBudget {
        max_retries: u8,
    },
    NoSuitableOutputRoute {
        category: AvAudioSessionCategory,
    },
    NoSuitableInputRoute {
        category: AvAudioSessionCategory,
    },
    MediaServicesResetRequired,
    RecoveryRetryExhausted {
        attempts: u8,
        max_retries: u8,
    },
}

impl fmt::Display for AvAudioSessionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::IncompatibleModeForCategory { category, mode } => write!(
                f,
                "会话类别“{}”不支持子模式“{}”",
                category.label_zh(),
                mode.label_zh()
            ),
            Self::UnsupportedOptionForCategory { category, option } => write!(
                f,
                "会话类别“{}”不支持路由或混音选项“{}”",
                category.label_zh(),
                option.label_zh()
            ),
            Self::InvalidSampleRateHz { sample_rate_hz } => write!(
                f,
                "期望采样率 {} 赫兹超出允许范围（8000 至 192000 赫兹）",
                sample_rate_hz
            ),
            Self::InvalidBufferDurationUs { duration_us } => write!(
                f,
                "期望缓冲时长 {} 微秒超出允许范围（500 至 100000 微秒）",
                duration_us
            ),
            Self::InvalidRetryBudget { max_retries } => {
                write!(f, "最大重试次数 {} 无效，必须至少为 1 次", max_retries)
            }
            Self::NoSuitableOutputRoute { category } => write!(
                f,
                "会话类别“{}”未找到可用的音频输出路由",
                category.label_zh()
            ),
            Self::NoSuitableInputRoute { category } => write!(
                f,
                "会话类别“{}”未找到可用的音频输入路由",
                category.label_zh()
            ),
            Self::MediaServicesResetRequired => {
                write!(f, "系统媒体服务已丢失，必须完成重置重建后才能重新激活会话")
            }
            Self::RecoveryRetryExhausted {
                attempts,
                max_retries,
            } => write!(
                f,
                "会话恢复重试已耗尽（已尝试 {} 次，上限 {} 次）",
                attempts, max_retries
            ),
        }
    }
}

impl Error for AvAudioSessionSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvAudioSessionConfig {
    pub category: AvAudioSessionCategory,
    pub mode: AvAudioSessionMode,
    pub options: BTreeSet<AvAudioSessionCategoryOption>,
    pub preferred_sample_rate_hz: u32,
    pub preferred_io_buffer_duration_us: u32,
    pub prefer_hfp_over_a2dp_when_both_enabled: bool,
}

impl AvAudioSessionConfig {
    pub fn playback_studio_default() -> Self {
        Self {
            category: AvAudioSessionCategory::Playback,
            mode: AvAudioSessionMode::Measurement,
            options: BTreeSet::new(),
            preferred_sample_rate_hz: 48_000,
            preferred_io_buffer_duration_us: 5_333,
            prefer_hfp_over_a2dp_when_both_enabled: false,
        }
    }

    pub fn play_and_record_daw_default() -> Self {
        let mut options = BTreeSet::new();
        options.insert(AvAudioSessionCategoryOption::AllowBluetoothA2dp);
        options.insert(AvAudioSessionCategoryOption::DefaultToSpeaker);
        Self {
            category: AvAudioSessionCategory::PlayAndRecord,
            mode: AvAudioSessionMode::Measurement,
            options,
            preferred_sample_rate_hz: 48_000,
            preferred_io_buffer_duration_us: 2_667,
            prefer_hfp_over_a2dp_when_both_enabled: false,
        }
    }

    pub fn play_and_record_bluetooth_headset() -> Self {
        let mut options = BTreeSet::new();
        options.insert(AvAudioSessionCategoryOption::AllowBluetoothHfp);
        options.insert(AvAudioSessionCategoryOption::DefaultToSpeaker);
        Self {
            category: AvAudioSessionCategory::PlayAndRecord,
            mode: AvAudioSessionMode::Default,
            options,
            preferred_sample_rate_hz: 48_000,
            preferred_io_buffer_duration_us: 5_333,
            prefer_hfp_over_a2dp_when_both_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), AvAudioSessionSpecError> {
        if !self.mode.is_compatible_with(self.category) {
            return Err(AvAudioSessionSpecError::IncompatibleModeForCategory {
                category: self.category,
                mode: self.mode,
            });
        }
        for &option in &self.options {
            if !option.is_allowed_for(self.category) {
                return Err(AvAudioSessionSpecError::UnsupportedOptionForCategory {
                    category: self.category,
                    option,
                });
            }
        }
        if !(8_000..=192_000).contains(&self.preferred_sample_rate_hz) {
            return Err(AvAudioSessionSpecError::InvalidSampleRateHz {
                sample_rate_hz: self.preferred_sample_rate_hz,
            });
        }
        if !(500..=100_000).contains(&self.preferred_io_buffer_duration_us) {
            return Err(AvAudioSessionSpecError::InvalidBufferDurationUs {
                duration_us: self.preferred_io_buffer_duration_us,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AudioPortKind {
    BuiltInMic,
    BuiltInReceiver,
    BuiltInSpeaker,
    WiredHeadsetMic,
    WiredHeadphones,
    UsbAudioInput,
    UsbAudioOutput,
    BluetoothHfpInput,
    BluetoothHfpOutput,
    BluetoothA2dpOutput,
    AirPlayOutput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BluetoothProfile {
    None,
    HfpSco,
    A2dpStereo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwarePortDescriptor {
    pub port_id: String,
    pub kind: AudioPortKind,
    pub max_channels: u8,
    pub native_sample_rate_hz: u32,
    pub latency_us: u32,
    pub connected: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RouteAvailability {
    pub ports: BTreeMap<String, HardwarePortDescriptor>,
}

impl RouteAvailability {
    pub fn with_builtin_hardware() -> Self {
        let mut availability = Self::default();
        availability.upsert_port(HardwarePortDescriptor {
            port_id: String::from("builtin-mic"),
            kind: AudioPortKind::BuiltInMic,
            max_channels: 1,
            native_sample_rate_hz: 48_000,
            latency_us: 4_000,
            connected: true,
        });
        availability.upsert_port(HardwarePortDescriptor {
            port_id: String::from("builtin-receiver"),
            kind: AudioPortKind::BuiltInReceiver,
            max_channels: 1,
            native_sample_rate_hz: 48_000,
            latency_us: 5_000,
            connected: true,
        });
        availability.upsert_port(HardwarePortDescriptor {
            port_id: String::from("builtin-speaker"),
            kind: AudioPortKind::BuiltInSpeaker,
            max_channels: 2,
            native_sample_rate_hz: 48_000,
            latency_us: 6_000,
            connected: true,
        });
        availability
    }

    pub fn upsert_port(&mut self, descriptor: HardwarePortDescriptor) {
        self.ports.insert(descriptor.port_id.clone(), descriptor);
    }

    pub fn find_connected(&self, kind: AudioPortKind) -> Option<HardwarePortDescriptor> {
        self.ports
            .values()
            .find(|port| port.connected && port.kind == kind)
            .cloned()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAudioRoute {
    pub active_input: Option<HardwarePortDescriptor>,
    pub active_output: Option<HardwarePortDescriptor>,
    pub bluetooth_profile: BluetoothProfile,
    pub effective_sample_rate_hz: u32,
    pub effective_buffer_duration_us: u32,
    pub effective_buffer_frames: u32,
    pub total_roundtrip_latency_us: u32,
    pub advisories_zh: Vec<String>,
}

pub fn negotiate_route(
    config: &AvAudioSessionConfig,
    availability: &RouteAvailability,
) -> Result<ResolvedAudioRoute, AvAudioSessionSpecError> {
    config.validate()?;

    let mut advisories_zh = Vec::new();
    let mut bluetooth_profile = BluetoothProfile::None;

    let active_output = if config.category.supports_output() {
        let output = select_output_port(config, availability, &mut bluetooth_profile);
        match output {
            Some(port) => Some(port),
            None => {
                return Err(AvAudioSessionSpecError::NoSuitableOutputRoute {
                    category: config.category,
                });
            }
        }
    } else {
        None
    };

    let active_input = if config.category.supports_input() {
        let input = select_input_port(
            config,
            availability,
            &mut bluetooth_profile,
            &mut advisories_zh,
        );
        match input {
            Some(port) => Some(port),
            None => {
                return Err(AvAudioSessionSpecError::NoSuitableInputRoute {
                    category: config.category,
                });
            }
        }
    } else {
        None
    };

    let mut effective_sample_rate_hz = config.preferred_sample_rate_hz;
    if let Some(ref out_port) = active_output {
        if out_port.native_sample_rate_hz < effective_sample_rate_hz {
            effective_sample_rate_hz = out_port.native_sample_rate_hz;
        }
    }
    if let Some(ref in_port) = active_input {
        if in_port.native_sample_rate_hz < effective_sample_rate_hz {
            effective_sample_rate_hz = in_port.native_sample_rate_hz;
        }
    }

    if bluetooth_profile == BluetoothProfile::HfpSco {
        if effective_sample_rate_hz > 16_000 {
            effective_sample_rate_hz = 16_000;
        }
        advisories_zh.push(String::from(
            "蓝牙免提通道已启用，采样率受限至最高 16000 赫兹且音质降级为通话频宽",
        ));
    } else if bluetooth_profile == BluetoothProfile::A2dpStereo {
        advisories_zh.push(String::from(
            "蓝牙立体声输出延迟较高，不建议用于实时返听监听",
        ));
    }

    let effective_buffer_duration_us = config.preferred_io_buffer_duration_us;
    let raw_frames =
        (u64::from(effective_sample_rate_hz) * u64::from(effective_buffer_duration_us)) / 1_000_000;
    let effective_buffer_frames = raw_frames.max(16) as u32;

    let input_latency = active_input.as_ref().map_or(0, |p| p.latency_us);
    let output_latency = active_output.as_ref().map_or(0, |p| p.latency_us);
    let buffer_stages = if active_input.is_some() && active_output.is_some() {
        2
    } else {
        1
    };
    let total_roundtrip_latency_us = input_latency
        .saturating_add(output_latency)
        .saturating_add(effective_buffer_duration_us.saturating_mul(buffer_stages));

    Ok(ResolvedAudioRoute {
        active_input,
        active_output,
        bluetooth_profile,
        effective_sample_rate_hz,
        effective_buffer_duration_us,
        effective_buffer_frames,
        total_roundtrip_latency_us,
        advisories_zh,
    })
}

fn select_output_port(
    config: &AvAudioSessionConfig,
    availability: &RouteAvailability,
    bluetooth_profile: &mut BluetoothProfile,
) -> Option<HardwarePortDescriptor> {
    if let Some(usb) = availability.find_connected(AudioPortKind::UsbAudioOutput) {
        return Some(usb);
    }
    if let Some(wired) = availability.find_connected(AudioPortKind::WiredHeadphones) {
        return Some(wired);
    }

    match config.category {
        AvAudioSessionCategory::PlayAndRecord => {
            let allow_hfp = config
                .options
                .contains(&AvAudioSessionCategoryOption::AllowBluetoothHfp);
            let allow_a2dp = config
                .options
                .contains(&AvAudioSessionCategoryOption::AllowBluetoothA2dp);
            let allow_airplay = config
                .options
                .contains(&AvAudioSessionCategoryOption::AllowAirPlay);

            let hfp_out = if allow_hfp {
                availability.find_connected(AudioPortKind::BluetoothHfpOutput)
            } else {
                None
            };
            let a2dp_out = if allow_a2dp {
                availability.find_connected(AudioPortKind::BluetoothA2dpOutput)
            } else {
                None
            };

            match (hfp_out, a2dp_out) {
                (Some(hfp), Some(a2dp)) => {
                    if config.prefer_hfp_over_a2dp_when_both_enabled {
                        *bluetooth_profile = BluetoothProfile::HfpSco;
                        return Some(hfp);
                    }
                    *bluetooth_profile = BluetoothProfile::A2dpStereo;
                    return Some(a2dp);
                }
                (Some(hfp), None) => {
                    *bluetooth_profile = BluetoothProfile::HfpSco;
                    return Some(hfp);
                }
                (None, Some(a2dp)) => {
                    *bluetooth_profile = BluetoothProfile::A2dpStereo;
                    return Some(a2dp);
                }
                (None, None) => {}
            }

            if allow_airplay {
                if let Some(airplay) = availability.find_connected(AudioPortKind::AirPlayOutput) {
                    return Some(airplay);
                }
            }

            if config
                .options
                .contains(&AvAudioSessionCategoryOption::DefaultToSpeaker)
            {
                availability
                    .find_connected(AudioPortKind::BuiltInSpeaker)
                    .or_else(|| availability.find_connected(AudioPortKind::BuiltInReceiver))
            } else {
                availability
                    .find_connected(AudioPortKind::BuiltInReceiver)
                    .or_else(|| availability.find_connected(AudioPortKind::BuiltInSpeaker))
            }
        }
        AvAudioSessionCategory::Playback
        | AvAudioSessionCategory::Ambient
        | AvAudioSessionCategory::SoloAmbient
        | AvAudioSessionCategory::MultiRoute => {
            if let Some(a2dp) = availability.find_connected(AudioPortKind::BluetoothA2dpOutput) {
                *bluetooth_profile = BluetoothProfile::A2dpStereo;
                return Some(a2dp);
            }
            if let Some(airplay) = availability.find_connected(AudioPortKind::AirPlayOutput) {
                return Some(airplay);
            }
            availability.find_connected(AudioPortKind::BuiltInSpeaker)
        }
        AvAudioSessionCategory::Record => None,
    }
}

fn select_input_port(
    config: &AvAudioSessionConfig,
    availability: &RouteAvailability,
    bluetooth_profile: &mut BluetoothProfile,
    advisories_zh: &mut Vec<String>,
) -> Option<HardwarePortDescriptor> {
    if let Some(usb) = availability.find_connected(AudioPortKind::UsbAudioInput) {
        return Some(usb);
    }
    if let Some(wired_mic) = availability.find_connected(AudioPortKind::WiredHeadsetMic) {
        return Some(wired_mic);
    }

    let allow_hfp = config
        .options
        .contains(&AvAudioSessionCategoryOption::AllowBluetoothHfp);
    if allow_hfp {
        if *bluetooth_profile == BluetoothProfile::A2dpStereo {
            advisories_zh.push(String::from(
                "当前输出占用蓝牙立体声通道，无法同时启用蓝牙免提麦克风，已回退至内置麦克风",
            ));
        } else if let Some(hfp_in) = availability.find_connected(AudioPortKind::BluetoothHfpInput) {
            *bluetooth_profile = BluetoothProfile::HfpSco;
            return Some(hfp_in);
        }
    } else if *bluetooth_profile == BluetoothProfile::A2dpStereo {
        advisories_zh.push(String::from(
            "蓝牙立体声通道不含输入麦克风，录音输入已回退至内置麦克风",
        ));
    }

    availability.find_connected(AudioPortKind::BuiltInMic)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InterruptionReason {
    PhoneCallOrSystem,
    AppWasSuspended,
    BuiltInMicMuted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouteChangeReason {
    NewDeviceAvailable,
    OldDeviceUnavailable,
    CategoryChange,
    Override,
    WakeFromSleep,
    NoSuitableRouteForCategory,
    RouteConfigurationChange,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    Activate,
    Deactivate {
        notify_others_on_deactivation: bool,
    },
    InterruptionBegan {
        reason: InterruptionReason,
        was_suspended: bool,
    },
    InterruptionEnded {
        should_resume: bool,
    },
    RouteChanged {
        reason: RouteChangeReason,
        new_availability: RouteAvailability,
    },
    MediaServicesWereLost,
    MediaServicesWereReset {
        new_availability: RouteAvailability,
    },
    SecondaryAudioHint {
        should_silence_secondary: bool,
    },
    RetryActivationFailed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SessionLifecycleState {
    Inactive,
    Active,
    Interrupted,
    AwaitingManualResume,
    MediaServicesResetPending,
    Faulted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TransportDirective {
    KeepRunning,
    PauseImmediately,
    ResumePlayback,
    RebuildAudioGraphAndResume,
    RebuildAudioGraphPaused,
    DuckSecondaryAudio,
    RestoreSecondaryAudio,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryPolicy {
    pub auto_resume_on_should_resume: bool,
    pub pause_on_old_device_unavailable: bool,
    pub auto_rebuild_on_media_services_reset: bool,
    pub max_reactivation_retries: u8,
    pub base_backoff_ms: u32,
}

impl RecoveryPolicy {
    pub fn daw_default() -> Self {
        Self {
            auto_resume_on_should_resume: true,
            pause_on_old_device_unavailable: true,
            auto_rebuild_on_media_services_reset: true,
            max_reactivation_retries: 3,
            base_backoff_ms: 150,
        }
    }

    pub fn validate(&self) -> Result<(), AvAudioSessionSpecError> {
        if self.max_reactivation_retries == 0 {
            return Err(AvAudioSessionSpecError::InvalidRetryBudget {
                max_retries: self.max_reactivation_retries,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionRecord {
    pub seq: u64,
    pub from_state: SessionLifecycleState,
    pub to_state: SessionLifecycleState,
    pub directive: TransportDirective,
    pub detail_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AvAudioSessionStateMachine {
    config: AvAudioSessionConfig,
    policy: RecoveryPolicy,
    state: SessionLifecycleState,
    active_route: Option<ResolvedAudioRoute>,
    retry_attempts: u8,
    secondary_audio_silenced: bool,
    next_seq: u64,
    history: BTreeMap<u64, TransitionRecord>,
}

impl AvAudioSessionStateMachine {
    pub fn new(
        config: AvAudioSessionConfig,
        policy: RecoveryPolicy,
        initial_availability: &RouteAvailability,
    ) -> Result<Self, AvAudioSessionSpecError> {
        config.validate()?;
        policy.validate()?;
        let route = negotiate_route(&config, initial_availability)?;
        Ok(Self {
            config,
            policy,
            state: SessionLifecycleState::Inactive,
            active_route: Some(route),
            retry_attempts: 0,
            secondary_audio_silenced: false,
            next_seq: 1,
            history: BTreeMap::new(),
        })
    }

    pub fn config(&self) -> &AvAudioSessionConfig {
        &self.config
    }

    pub fn state(&self) -> SessionLifecycleState {
        self.state
    }

    pub fn active_route(&self) -> Option<&ResolvedAudioRoute> {
        self.active_route.as_ref()
    }

    pub fn retry_attempts(&self) -> u8 {
        self.retry_attempts
    }

    pub fn next_backoff_ms(&self) -> u32 {
        let shift = u32::from(self.retry_attempts.min(10));
        let factor = match 1u32.checked_shl(shift) {
            Some(v) => v,
            None => u32::MAX,
        };
        self.policy.base_backoff_ms.saturating_mul(factor)
    }

    pub fn is_secondary_audio_silenced(&self) -> bool {
        self.secondary_audio_silenced
    }

    pub fn history(&self) -> &BTreeMap<u64, TransitionRecord> {
        &self.history
    }

    pub fn handle_event(
        &mut self,
        event: SessionEvent,
    ) -> Result<TransportDirective, AvAudioSessionSpecError> {
        let prev = self.state;
        match event {
            SessionEvent::Activate => {
                if self.state == SessionLifecycleState::MediaServicesResetPending {
                    return Err(AvAudioSessionSpecError::MediaServicesResetRequired);
                }
                self.state = SessionLifecycleState::Active;
                self.retry_attempts = 0;
                self.record(
                    prev,
                    self.state,
                    TransportDirective::ResumePlayback,
                    "音频会话已激活并恢复播放引擎",
                );
                Ok(TransportDirective::ResumePlayback)
            }
            SessionEvent::Deactivate {
                notify_others_on_deactivation,
            } => {
                self.state = SessionLifecycleState::Inactive;
                let detail = if notify_others_on_deactivation {
                    "音频会话已停用并通知其他应用恢复音频"
                } else {
                    "音频会话已停用"
                };
                self.record(
                    prev,
                    self.state,
                    TransportDirective::PauseImmediately,
                    detail,
                );
                Ok(TransportDirective::PauseImmediately)
            }
            SessionEvent::InterruptionBegan {
                reason,
                was_suspended,
            } => {
                if reason == InterruptionReason::BuiltInMicMuted
                    && self.config.options.contains(
                        &AvAudioSessionCategoryOption::OverrideMutedMicrophoneInterruption,
                    )
                {
                    self.record(
                        prev,
                        self.state,
                        TransportDirective::KeepRunning,
                        "已配置忽略静音麦克风中断，会话保持运行",
                    );
                    return Ok(TransportDirective::KeepRunning);
                }
                self.state = SessionLifecycleState::Interrupted;
                let detail = if was_suspended {
                    "应用挂起触发音频中断，已立即暂停传输"
                } else {
                    "系统事件触发音频中断，已立即暂停传输"
                };
                self.record(
                    prev,
                    self.state,
                    TransportDirective::PauseImmediately,
                    detail,
                );
                Ok(TransportDirective::PauseImmediately)
            }
            SessionEvent::InterruptionEnded { should_resume } => {
                if should_resume && self.policy.auto_resume_on_should_resume {
                    self.state = SessionLifecycleState::Active;
                    self.retry_attempts = 0;
                    self.record(
                        prev,
                        self.state,
                        TransportDirective::ResumePlayback,
                        "音频中断结束且系统允许自动恢复，已重新激活会话",
                    );
                    Ok(TransportDirective::ResumePlayback)
                } else {
                    self.state = SessionLifecycleState::AwaitingManualResume;
                    self.record(
                        prev,
                        self.state,
                        TransportDirective::PauseImmediately,
                        "音频中断结束，等待用户手动恢复播放",
                    );
                    Ok(TransportDirective::PauseImmediately)
                }
            }
            SessionEvent::RouteChanged {
                reason,
                new_availability,
            } => {
                if reason == RouteChangeReason::NoSuitableRouteForCategory {
                    self.state = SessionLifecycleState::Faulted;
                    self.active_route = None;
                    self.record(
                        prev,
                        self.state,
                        TransportDirective::PauseImmediately,
                        "当前类别无匹配硬件路由，会话转入故障暂停状态",
                    );
                    return Ok(TransportDirective::PauseImmediately);
                }

                let route = negotiate_route(&self.config, &new_availability)?;
                self.active_route = Some(route);

                if reason == RouteChangeReason::OldDeviceUnavailable
                    && self.policy.pause_on_old_device_unavailable
                {
                    if self.state == SessionLifecycleState::Active {
                        self.state = SessionLifecycleState::AwaitingManualResume;
                    }
                    self.record(
                        prev,
                        self.state,
                        TransportDirective::PauseImmediately,
                        "旧音频输出设备断开，按规范自动暂停传输防止外放突响",
                    );
                    return Ok(TransportDirective::PauseImmediately);
                }

                let directive = if self.state == SessionLifecycleState::Active {
                    TransportDirective::RebuildAudioGraphAndResume
                } else {
                    TransportDirective::RebuildAudioGraphPaused
                };
                self.record(
                    prev,
                    self.state,
                    directive,
                    "音频硬件路由已变更，已重新协商采样率与缓冲参数并重建音频图",
                );
                Ok(directive)
            }
            SessionEvent::MediaServicesWereLost => {
                self.state = SessionLifecycleState::MediaServicesResetPending;
                self.active_route = None;
                self.record(
                    prev,
                    self.state,
                    TransportDirective::PauseImmediately,
                    "系统媒体服务丢失，已挂起会话并等待媒体服务重置通知",
                );
                Ok(TransportDirective::PauseImmediately)
            }
            SessionEvent::MediaServicesWereReset { new_availability } => {
                let route = negotiate_route(&self.config, &new_availability)?;
                self.active_route = Some(route);
                self.retry_attempts = 0;
                if self.policy.auto_rebuild_on_media_services_reset {
                    self.state = SessionLifecycleState::Active;
                    self.record(
                        prev,
                        self.state,
                        TransportDirective::RebuildAudioGraphAndResume,
                        "系统媒体服务已重置，已完成类别重载与音频图自动重建",
                    );
                    Ok(TransportDirective::RebuildAudioGraphAndResume)
                } else {
                    self.state = SessionLifecycleState::Inactive;
                    self.record(
                        prev,
                        self.state,
                        TransportDirective::RebuildAudioGraphPaused,
                        "系统媒体服务已重置，音频图已重建并保持暂停等待激活",
                    );
                    Ok(TransportDirective::RebuildAudioGraphPaused)
                }
            }
            SessionEvent::SecondaryAudioHint {
                should_silence_secondary,
            } => {
                self.secondary_audio_silenced = should_silence_secondary;
                let (directive, detail) = if should_silence_secondary {
                    (
                        TransportDirective::DuckSecondaryAudio,
                        "检测到其他应用播放主音频，已静音次要音频轨道",
                    )
                } else {
                    (
                        TransportDirective::RestoreSecondaryAudio,
                        "其他应用音频已结束，已恢复次要音频轨道",
                    )
                };
                self.record(prev, self.state, directive, detail);
                Ok(directive)
            }
            SessionEvent::RetryActivationFailed => {
                self.retry_attempts = self.retry_attempts.saturating_add(1);
                if self.retry_attempts >= self.policy.max_reactivation_retries {
                    self.state = SessionLifecycleState::Faulted;
                    self.record(
                        prev,
                        self.state,
                        TransportDirective::PauseImmediately,
                        "会话重新激活连续失败且已达到最大重试次数，转入故障状态",
                    );
                    return Err(AvAudioSessionSpecError::RecoveryRetryExhausted {
                        attempts: self.retry_attempts,
                        max_retries: self.policy.max_reactivation_retries,
                    });
                }
                self.record(
                    prev,
                    self.state,
                    TransportDirective::PauseImmediately,
                    "会话重新激活失败，等待退避后重试",
                );
                Ok(TransportDirective::PauseImmediately)
            }
        }
    }

    fn record(
        &mut self,
        from_state: SessionLifecycleState,
        to_state: SessionLifecycleState,
        directive: TransportDirective,
        detail_zh: &str,
    ) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.history.insert(
            seq,
            TransitionRecord {
                seq,
                from_state,
                to_state,
                directive,
                detail_zh: String::from(detail_zh),
            },
        );
    }
}

#[cfg(test)]
mod tests;
