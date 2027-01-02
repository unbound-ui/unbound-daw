use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_PROJECT_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_PROJECT_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_DAW_BUFFER_FRAMES: u32 = 16;
const MAX_DAW_BUFFER_FRAMES: u32 = 8_192;
const MIN_MONITORING_MUTE_THRESHOLD_MS: f64 = 5.0;
const MAX_MONITORING_MUTE_THRESHOLD_MS: f64 = 150.0;
const MIN_CRITICAL_WARNING_MS: f64 = 20.0;
const MAX_CRITICAL_WARNING_MS: f64 = 500.0;
const MIN_COMPENSATED_OFFSET_MS: f64 = 10.0;
const MAX_COMPENSATED_OFFSET_MS: f64 = 1_500.0;
const MIN_RF_JITTER_FACTOR: f64 = 1.0;
const MAX_RF_JITTER_FACTOR: f64 = 3.0;
const MAX_AUDIT_LOG_ENTRIES: usize = 256;
const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BluetoothAudioProfile {
    A2dpStereoOutput,
    HfpHandsFreeCvsd,
    HfpHandsFreeMsbc,
    HfpHandsFreeLc3Swb,
    LeAudioUnicastOutput,
    LeAudioUnicastDuplex,
    LeAudioAuracastBroadcast,
}

impl BluetoothAudioProfile {
    pub fn supports_duplex_input(self) -> bool {
        matches!(
            self,
            Self::HfpHandsFreeCvsd
                | Self::HfpHandsFreeMsbc
                | Self::HfpHandsFreeLc3Swb
                | Self::LeAudioUnicastDuplex
        )
    }

    pub fn is_hfp_degraded(self) -> bool {
        matches!(
            self,
            Self::HfpHandsFreeCvsd | Self::HfpHandsFreeMsbc | Self::HfpHandsFreeLc3Swb
        )
    }

    pub fn is_le_audio(self) -> bool {
        matches!(
            self,
            Self::LeAudioUnicastOutput
                | Self::LeAudioUnicastDuplex
                | Self::LeAudioAuracastBroadcast
        )
    }

    pub fn nominal_output_sample_rate_hz(self) -> u32 {
        match self {
            Self::A2dpStereoOutput => 48_000,
            Self::HfpHandsFreeCvsd => 8_000,
            Self::HfpHandsFreeMsbc => 16_000,
            Self::HfpHandsFreeLc3Swb => 32_000,
            Self::LeAudioUnicastOutput => 48_000,
            Self::LeAudioUnicastDuplex => 48_000,
            Self::LeAudioAuracastBroadcast => 48_000,
        }
    }

    pub fn nominal_input_sample_rate_hz(self) -> Option<u32> {
        match self {
            Self::A2dpStereoOutput
            | Self::LeAudioUnicastOutput
            | Self::LeAudioAuracastBroadcast => None,
            Self::HfpHandsFreeCvsd => Some(8_000),
            Self::HfpHandsFreeMsbc => Some(16_000),
            Self::HfpHandsFreeLc3Swb => Some(32_000),
            Self::LeAudioUnicastDuplex => Some(32_000),
        }
    }

    pub fn output_channel_count(self) -> u8 {
        match self {
            Self::A2dpStereoOutput
            | Self::LeAudioUnicastOutput
            | Self::LeAudioUnicastDuplex
            | Self::LeAudioAuracastBroadcast => 2,
            Self::HfpHandsFreeCvsd | Self::HfpHandsFreeMsbc | Self::HfpHandsFreeLc3Swb => 1,
        }
    }

    pub fn input_channel_count(self) -> u8 {
        if self.supports_duplex_input() { 1 } else { 0 }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::A2dpStereoOutput => "A2DP 高音质立体声输出",
            Self::HfpHandsFreeCvsd => "HFP 8kHz 窄带免提（CVSD）",
            Self::HfpHandsFreeMsbc => "HFP 16kHz 宽带免提（mSBC）",
            Self::HfpHandsFreeLc3Swb => "HFP 32kHz 超宽带免提（LC3-SWB）",
            Self::LeAudioUnicastOutput => "LE Audio 单向高音质立体声（CIS）",
            Self::LeAudioUnicastDuplex => "LE Audio 双向低延迟语音与立体声（CIS）",
            Self::LeAudioAuracastBroadcast => "LE Audio Auracast 广播输出（BIS）",
        }
    }

    fn code_id(self) -> u8 {
        match self {
            Self::A2dpStereoOutput => 1,
            Self::HfpHandsFreeCvsd => 2,
            Self::HfpHandsFreeMsbc => 3,
            Self::HfpHandsFreeLc3Swb => 4,
            Self::LeAudioUnicastOutput => 5,
            Self::LeAudioUnicastDuplex => 6,
            Self::LeAudioAuracastBroadcast => 7,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BluetoothCodec {
    Sbc,
    Aac,
    AptxClassic,
    AptxHd,
    AptxLowLatency,
    AptxAdaptive,
    Ldac,
    Lc3,
    Msbc,
    Cvsd,
}

impl BluetoothCodec {
    pub fn default_latency_spec(self) -> CodecLatencySpec {
        match self {
            Self::Sbc => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 2.9,
                encoder_lookahead_ms: 14.0,
                air_transport_min_ms: 120.0,
                air_transport_typical_ms: 165.0,
                air_transport_max_ms: 240.0,
                decoder_buffer_ms: 22.0,
                jitter_buffer_default_ms: 28.0,
                uplink_typical_ms: 0.0,
            },
            Self::Aac => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 21.33,
                encoder_lookahead_ms: 24.0,
                air_transport_min_ms: 130.0,
                air_transport_typical_ms: 185.0,
                air_transport_max_ms: 270.0,
                decoder_buffer_ms: 26.0,
                jitter_buffer_default_ms: 30.0,
                uplink_typical_ms: 0.0,
            },
            Self::AptxClassic => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 1.89,
                encoder_lookahead_ms: 6.0,
                air_transport_min_ms: 70.0,
                air_transport_typical_ms: 105.0,
                air_transport_max_ms: 150.0,
                decoder_buffer_ms: 14.0,
                jitter_buffer_default_ms: 18.0,
                uplink_typical_ms: 0.0,
            },
            Self::AptxHd => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 1.89,
                encoder_lookahead_ms: 8.5,
                air_transport_min_ms: 95.0,
                air_transport_typical_ms: 135.0,
                air_transport_max_ms: 195.0,
                decoder_buffer_ms: 18.0,
                jitter_buffer_default_ms: 24.0,
                uplink_typical_ms: 0.0,
            },
            Self::AptxLowLatency => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 1.5,
                encoder_lookahead_ms: 3.0,
                air_transport_min_ms: 26.0,
                air_transport_typical_ms: 34.0,
                air_transport_max_ms: 44.0,
                decoder_buffer_ms: 5.5,
                jitter_buffer_default_ms: 6.0,
                uplink_typical_ms: 0.0,
            },
            Self::AptxAdaptive => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 2.0,
                encoder_lookahead_ms: 5.0,
                air_transport_min_ms: 45.0,
                air_transport_typical_ms: 68.0,
                air_transport_max_ms: 115.0,
                decoder_buffer_ms: 10.0,
                jitter_buffer_default_ms: 12.0,
                uplink_typical_ms: 0.0,
            },
            Self::Ldac => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 2.67,
                encoder_lookahead_ms: 16.0,
                air_transport_min_ms: 150.0,
                air_transport_typical_ms: 210.0,
                air_transport_max_ms: 310.0,
                decoder_buffer_ms: 28.0,
                jitter_buffer_default_ms: 36.0,
                uplink_typical_ms: 0.0,
            },
            Self::Lc3 => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 7.5,
                encoder_lookahead_ms: 2.5,
                air_transport_min_ms: 14.0,
                air_transport_typical_ms: 22.0,
                air_transport_max_ms: 38.0,
                decoder_buffer_ms: 5.0,
                jitter_buffer_default_ms: 6.0,
                uplink_typical_ms: 18.0,
            },
            Self::Msbc => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 7.5,
                encoder_lookahead_ms: 5.0,
                air_transport_min_ms: 22.0,
                air_transport_typical_ms: 34.0,
                air_transport_max_ms: 58.0,
                decoder_buffer_ms: 8.0,
                jitter_buffer_default_ms: 10.0,
                uplink_typical_ms: 28.0,
            },
            Self::Cvsd => CodecLatencySpec {
                codec: self,
                frame_duration_ms: 7.5,
                encoder_lookahead_ms: 4.0,
                air_transport_min_ms: 20.0,
                air_transport_typical_ms: 30.0,
                air_transport_max_ms: 52.0,
                decoder_buffer_ms: 7.0,
                jitter_buffer_default_ms: 10.0,
                uplink_typical_ms: 26.0,
            },
        }
    }

    pub fn is_compatible_with_profile(self, profile: BluetoothAudioProfile) -> bool {
        match profile {
            BluetoothAudioProfile::A2dpStereoOutput => matches!(
                self,
                Self::Sbc
                    | Self::Aac
                    | Self::AptxClassic
                    | Self::AptxHd
                    | Self::AptxLowLatency
                    | Self::AptxAdaptive
                    | Self::Ldac
            ),
            BluetoothAudioProfile::HfpHandsFreeCvsd => matches!(self, Self::Cvsd),
            BluetoothAudioProfile::HfpHandsFreeMsbc => matches!(self, Self::Msbc),
            BluetoothAudioProfile::HfpHandsFreeLc3Swb => matches!(self, Self::Lc3),
            BluetoothAudioProfile::LeAudioUnicastOutput
            | BluetoothAudioProfile::LeAudioUnicastDuplex
            | BluetoothAudioProfile::LeAudioAuracastBroadcast => matches!(self, Self::Lc3),
        }
    }

    pub fn max_supported_sample_rate_hz(self) -> u32 {
        match self {
            Self::Sbc => 48_000,
            Self::Aac => 48_000,
            Self::AptxClassic => 48_000,
            Self::AptxHd => 48_000,
            Self::AptxLowLatency => 48_000,
            Self::AptxAdaptive => 96_000,
            Self::Ldac => 96_000,
            Self::Lc3 => 48_000,
            Self::Msbc => 16_000,
            Self::Cvsd => 8_000,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Sbc => "SBC（基础子带编码）",
            Self::Aac => "AAC（高级音频编码）",
            Self::AptxClassic => "aptX 标准",
            Self::AptxHd => "aptX HD 高清",
            Self::AptxLowLatency => "aptX-LL 超低延迟",
            Self::AptxAdaptive => "aptX Adaptive 自适应",
            Self::Ldac => "LDAC 高码率",
            Self::Lc3 => "LC3（LE Audio 低复杂度编解码）",
            Self::Msbc => "mSBC（16kHz 免提语音编码）",
            Self::Cvsd => "CVSD（8kHz 窄带免提编码）",
        }
    }

    fn code_id(self) -> u8 {
        match self {
            Self::Sbc => 1,
            Self::Aac => 2,
            Self::AptxClassic => 3,
            Self::AptxHd => 4,
            Self::AptxLowLatency => 5,
            Self::AptxAdaptive => 6,
            Self::Ldac => 7,
            Self::Lc3 => 8,
            Self::Msbc => 9,
            Self::Cvsd => 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CodecLatencySpec {
    pub codec: BluetoothCodec,
    pub frame_duration_ms: f64,
    pub encoder_lookahead_ms: f64,
    pub air_transport_min_ms: f64,
    pub air_transport_typical_ms: f64,
    pub air_transport_max_ms: f64,
    pub decoder_buffer_ms: f64,
    pub jitter_buffer_default_ms: f64,
    pub uplink_typical_ms: f64,
}

impl CodecLatencySpec {
    pub fn validate(&self) -> Result<(), BluetoothGuardError> {
        let values = [
            self.frame_duration_ms,
            self.encoder_lookahead_ms,
            self.air_transport_min_ms,
            self.air_transport_typical_ms,
            self.air_transport_max_ms,
            self.decoder_buffer_ms,
            self.jitter_buffer_default_ms,
            self.uplink_typical_ms,
        ];
        for value in values {
            if !value.is_finite() || value < 0.0 {
                return Err(BluetoothGuardError::InvalidCodecSpec(
                    "编解码器延迟参数包含非有限或负数值".to_string(),
                ));
            }
        }
        if self.air_transport_min_ms > self.air_transport_typical_ms
            || self.air_transport_typical_ms > self.air_transport_max_ms
        {
            return Err(BluetoothGuardError::InvalidCodecSpec(
                "编解码器空口传输延迟不满足最小 <= 典型 <= 最大约束".to_string(),
            ));
        }
        Ok(())
    }

    pub fn nominal_encode_decode_ms(&self) -> f64 {
        self.frame_duration_ms + self.encoder_lookahead_ms + self.decoder_buffer_ms
    }

    pub fn nominal_downlink_ms(&self) -> f64 {
        self.nominal_encode_decode_ms()
            + self.air_transport_typical_ms
            + self.jitter_buffer_default_ms
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BluetoothTransportHostStack {
    WindowsWasapi,
    MacOsCoreAudio,
    LinuxPipeWire,
    LinuxPulseAudio,
    AndroidAaudio,
    IosAvAudioSession,
}

impl BluetoothTransportHostStack {
    pub fn os_stack_overhead_ms(self, profile: BluetoothAudioProfile) -> f64 {
        match (self, profile.is_le_audio()) {
            (Self::WindowsWasapi, false) => 18.0,
            (Self::WindowsWasapi, true) => 10.0,
            (Self::MacOsCoreAudio, false) => 12.0,
            (Self::MacOsCoreAudio, true) => 7.5,
            (Self::LinuxPipeWire, false) => 11.0,
            (Self::LinuxPipeWire, true) => 6.5,
            (Self::LinuxPulseAudio, false) => 22.0,
            (Self::LinuxPulseAudio, true) => 14.0,
            (Self::AndroidAaudio, false) => 16.0,
            (Self::AndroidAaudio, true) => 8.5,
            (Self::IosAvAudioSession, false) => 13.0,
            (Self::IosAvAudioSession, true) => 7.0,
        }
    }

    pub fn auto_hfp_switch_risk_score(self) -> u8 {
        match self {
            Self::WindowsWasapi => 95,
            Self::MacOsCoreAudio => 90,
            Self::LinuxPipeWire => 78,
            Self::LinuxPulseAudio => 88,
            Self::AndroidAaudio => 82,
            Self::IosAvAudioSession => 85,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WindowsWasapi => "Windows WASAPI 蓝牙音频栈",
            Self::MacOsCoreAudio => "macOS CoreAudio 蓝牙音频栈",
            Self::LinuxPipeWire => "Linux PipeWire 蓝牙音频栈",
            Self::LinuxPulseAudio => "Linux PulseAudio 蓝牙音频栈",
            Self::AndroidAaudio => "Android AAudio 蓝牙音频栈",
            Self::IosAvAudioSession => "iOS AVAudioSession 蓝牙音频栈",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputDeviceKind {
    WiredAudioInterface,
    UsbCondenserMic,
    LineInAnalog,
    BuiltInLaptopMic,
    VirtualLoopback,
    BluetoothHeadsetMic,
}

impl InputDeviceKind {
    pub fn is_bluetooth(self) -> bool {
        matches!(self, Self::BluetoothHeadsetMic)
    }

    pub fn fallback_priority_rank(self, prefer_wired_over_builtin: bool) -> u8 {
        match self {
            Self::WiredAudioInterface => {
                if prefer_wired_over_builtin {
                    1
                } else {
                    2
                }
            }
            Self::UsbCondenserMic => {
                if prefer_wired_over_builtin {
                    2
                } else {
                    3
                }
            }
            Self::LineInAnalog => {
                if prefer_wired_over_builtin {
                    3
                } else {
                    4
                }
            }
            Self::BuiltInLaptopMic => {
                if prefer_wired_over_builtin {
                    4
                } else {
                    1
                }
            }
            Self::VirtualLoopback => 5,
            Self::BluetoothHeadsetMic => 255,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::WiredAudioInterface => "有线专业音频接口",
            Self::UsbCondenserMic => "USB 电容麦克风",
            Self::LineInAnalog => "有线模拟线性输入",
            Self::BuiltInLaptopMic => "主机内置麦克风",
            Self::VirtualLoopback => "虚拟内录回环通道",
            Self::BluetoothHeadsetMic => "蓝牙耳机内置麦克风",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputDeviceDescriptor {
    pub device_id: String,
    pub display_name: String,
    pub kind: InputDeviceKind,
    pub bluetooth_address: Option<String>,
    pub supported_sample_rates_hz: BTreeSet<u32>,
    pub channel_count: u8,
    pub input_latency_ms: f64,
    pub is_connected: bool,
    pub is_muted_in_os: bool,
    pub user_pinned: bool,
}

impl InputDeviceDescriptor {
    pub fn validate(&self) -> Result<(), BluetoothGuardError> {
        if self.device_id.trim().is_empty() {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "输入设备标识不能为空".to_string(),
            ));
        }
        if self.display_name.trim().is_empty() {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "输入设备名称不能为空".to_string(),
            ));
        }
        if self.channel_count == 0 {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "输入设备声道数必须大于 0".to_string(),
            ));
        }
        if self.supported_sample_rates_hz.is_empty() {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "输入设备必须至少声明一个支持的采样率".to_string(),
            ));
        }
        if !self.input_latency_ms.is_finite() || self.input_latency_ms < 0.0 {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "输入设备采集延迟必须为非负有限数值".to_string(),
            ));
        }
        if self.kind.is_bluetooth() {
            let addr_empty = match &self.bluetooth_address {
                Some(addr) => addr.trim().is_empty(),
                None => true,
            };
            if addr_empty {
                return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                    "蓝牙麦克风输入设备必须提供有效的蓝牙地址".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn is_safe_fallback_candidate(&self) -> bool {
        !self.kind.is_bluetooth()
            && !matches!(self.kind, InputDeviceKind::VirtualLoopback)
            && self.is_connected
            && !self.is_muted_in_os
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BluetoothOutputDeviceDescriptor {
    pub device_id: String,
    pub display_name: String,
    pub bluetooth_address: String,
    pub active_profile: BluetoothAudioProfile,
    pub active_codec: BluetoothCodec,
    pub supported_profiles: BTreeSet<BluetoothAudioProfile>,
    pub supported_codecs: BTreeSet<BluetoothCodec>,
    pub output_sample_rate_hz: u32,
    pub os_buffer_frames: u32,
    pub host_stack: BluetoothTransportHostStack,
    pub rf_rssi_dbm: i16,
    pub packet_loss_ratio: f64,
    pub battery_percent: Option<u8>,
}

impl BluetoothOutputDeviceDescriptor {
    pub fn validate(&self) -> Result<(), BluetoothGuardError> {
        if self.device_id.trim().is_empty() {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "蓝牙输出设备标识不能为空".to_string(),
            ));
        }
        if self.display_name.trim().is_empty() {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "蓝牙输出设备名称不能为空".to_string(),
            ));
        }
        if self.bluetooth_address.trim().is_empty() {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "蓝牙输出设备必须提供蓝牙硬件地址".to_string(),
            ));
        }
        if self.output_sample_rate_hz < MIN_PROJECT_SAMPLE_RATE_HZ
            || self.output_sample_rate_hz > MAX_PROJECT_SAMPLE_RATE_HZ
        {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(format!(
                "蓝牙输出设备采样率 {} Hz 超出允许范围 {}..={} Hz",
                self.output_sample_rate_hz, MIN_PROJECT_SAMPLE_RATE_HZ, MAX_PROJECT_SAMPLE_RATE_HZ
            )));
        }
        if self.os_buffer_frames < MIN_DAW_BUFFER_FRAMES
            || self.os_buffer_frames > MAX_DAW_BUFFER_FRAMES
        {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(format!(
                "蓝牙输出系统缓冲帧数 {} 超出允许范围 {}..={}",
                self.os_buffer_frames, MIN_DAW_BUFFER_FRAMES, MAX_DAW_BUFFER_FRAMES
            )));
        }
        if !self.packet_loss_ratio.is_finite()
            || self.packet_loss_ratio < 0.0
            || self.packet_loss_ratio > 1.0
        {
            return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                "蓝牙链路丢包率必须位于 0.0 到 1.0 之间".to_string(),
            ));
        }
        if let Some(battery) = self.battery_percent {
            if battery > 100 {
                return Err(BluetoothGuardError::InvalidDeviceDescriptor(
                    "蓝牙设备电量百分比不得超过 100".to_string(),
                ));
            }
        }
        Ok(())
    }

    pub fn supports_le_audio_duplex(&self) -> bool {
        self.supported_profiles
            .contains(&BluetoothAudioProfile::LeAudioUnicastDuplex)
            && self.supported_codecs.contains(&BluetoothCodec::Lc3)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RecordingSessionState {
    Idle,
    MonitoringOnly,
    Armed,
    Recording,
    PunchInPending,
    Overdubbing,
}

impl RecordingSessionState {
    pub fn requires_capture_stream(self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub fn is_active_recording(self) -> bool {
        matches!(
            self,
            Self::Recording | Self::PunchInPending | Self::Overdubbing
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲回放",
            Self::MonitoringOnly => "仅输入监听",
            Self::Armed => "录音待命",
            Self::Recording => "正在录音",
            Self::PunchInPending => "穿插录音预备",
            Self::Overdubbing => "叠录同步",
        }
    }

    fn code_id(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::MonitoringOnly => 1,
            Self::Armed => 2,
            Self::Recording => 3,
            Self::PunchInPending => 4,
            Self::Overdubbing => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HfpDownsampleGuardPolicy {
    StrictBlockAndFallback,
    PromptConfirmBeforeFallback,
    AllowLeAudioDuplexOnly,
    AllowDegradedHfpWithWarning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum InputMonitoringMutePolicy {
    AutoMuteAboveThreshold,
    ForceMuteOnAnyBluetoothOutput,
    DirectHardwareMonitorOnly,
    AllowWithLatencyWarning,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LatencyCompensationMode {
    RecordingOffsetOnly,
    PreRollAndOffsetCompensation,
    ManualFixedOffsetMs,
    Disabled,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BluetoothGuardConfig {
    pub project_sample_rate_hz: u32,
    pub daw_buffer_frames: u32,
    pub hfp_guard_policy: HfpDownsampleGuardPolicy,
    pub monitoring_policy: InputMonitoringMutePolicy,
    pub compensation_mode: LatencyCompensationMode,
    pub monitoring_mute_threshold_ms: f64,
    pub critical_latency_warning_ms: f64,
    pub max_compensated_offset_ms: f64,
    pub manual_offset_ms: f64,
    pub prefer_wired_over_builtin_mic: bool,
    pub lock_a2dp_during_recording: bool,
    pub allow_le_audio_duplex_min_rate_hz: u32,
    pub rf_jitter_margin_factor: f64,
}

impl BluetoothGuardConfig {
    pub fn studio_overdub_strict() -> Self {
        Self {
            project_sample_rate_hz: 48_000,
            daw_buffer_frames: 256,
            hfp_guard_policy: HfpDownsampleGuardPolicy::StrictBlockAndFallback,
            monitoring_policy: InputMonitoringMutePolicy::AutoMuteAboveThreshold,
            compensation_mode: LatencyCompensationMode::PreRollAndOffsetCompensation,
            monitoring_mute_threshold_ms: 25.0,
            critical_latency_warning_ms: 80.0,
            max_compensated_offset_ms: 450.0,
            manual_offset_ms: 0.0,
            prefer_wired_over_builtin_mic: true,
            lock_a2dp_during_recording: true,
            allow_le_audio_duplex_min_rate_hz: 32_000,
            rf_jitter_margin_factor: 1.25,
        }
    }

    pub fn mobile_le_audio_balanced() -> Self {
        Self {
            project_sample_rate_hz: 48_000,
            daw_buffer_frames: 128,
            hfp_guard_policy: HfpDownsampleGuardPolicy::AllowLeAudioDuplexOnly,
            monitoring_policy: InputMonitoringMutePolicy::AutoMuteAboveThreshold,
            compensation_mode: LatencyCompensationMode::RecordingOffsetOnly,
            monitoring_mute_threshold_ms: 35.0,
            critical_latency_warning_ms: 95.0,
            max_compensated_offset_ms: 400.0,
            manual_offset_ms: 0.0,
            prefer_wired_over_builtin_mic: true,
            lock_a2dp_during_recording: true,
            allow_le_audio_duplex_min_rate_hz: 32_000,
            rf_jitter_margin_factor: 1.20,
        }
    }

    pub fn podcast_quick_capture() -> Self {
        Self {
            project_sample_rate_hz: 44_100,
            daw_buffer_frames: 256,
            hfp_guard_policy: HfpDownsampleGuardPolicy::PromptConfirmBeforeFallback,
            monitoring_policy: InputMonitoringMutePolicy::ForceMuteOnAnyBluetoothOutput,
            compensation_mode: LatencyCompensationMode::RecordingOffsetOnly,
            monitoring_mute_threshold_ms: 20.0,
            critical_latency_warning_ms: 75.0,
            max_compensated_offset_ms: 500.0,
            manual_offset_ms: 0.0,
            prefer_wired_over_builtin_mic: false,
            lock_a2dp_during_recording: true,
            allow_le_audio_duplex_min_rate_hz: 24_000,
            rf_jitter_margin_factor: 1.15,
        }
    }

    pub fn validate(&self) -> Result<(), BluetoothGuardError> {
        if self.project_sample_rate_hz < MIN_PROJECT_SAMPLE_RATE_HZ
            || self.project_sample_rate_hz > MAX_PROJECT_SAMPLE_RATE_HZ
        {
            return Err(BluetoothGuardError::InvalidConfig(format!(
                "工程采样率 {} Hz 超出允许范围 {}..={} Hz",
                self.project_sample_rate_hz, MIN_PROJECT_SAMPLE_RATE_HZ, MAX_PROJECT_SAMPLE_RATE_HZ
            )));
        }
        if self.daw_buffer_frames < MIN_DAW_BUFFER_FRAMES
            || self.daw_buffer_frames > MAX_DAW_BUFFER_FRAMES
        {
            return Err(BluetoothGuardError::InvalidConfig(format!(
                "DAW 缓冲区帧数 {} 超出允许范围 {}..={}",
                self.daw_buffer_frames, MIN_DAW_BUFFER_FRAMES, MAX_DAW_BUFFER_FRAMES
            )));
        }
        if !self.monitoring_mute_threshold_ms.is_finite()
            || self.monitoring_mute_threshold_ms < MIN_MONITORING_MUTE_THRESHOLD_MS
            || self.monitoring_mute_threshold_ms > MAX_MONITORING_MUTE_THRESHOLD_MS
        {
            return Err(BluetoothGuardError::InvalidConfig(format!(
                "监听静音阈值必须位于 {}..={} ms 之间",
                MIN_MONITORING_MUTE_THRESHOLD_MS, MAX_MONITORING_MUTE_THRESHOLD_MS
            )));
        }
        if !self.critical_latency_warning_ms.is_finite()
            || self.critical_latency_warning_ms < MIN_CRITICAL_WARNING_MS
            || self.critical_latency_warning_ms > MAX_CRITICAL_WARNING_MS
        {
            return Err(BluetoothGuardError::InvalidConfig(format!(
                "高延迟严重告警阈值必须位于 {}..={} ms 之间",
                MIN_CRITICAL_WARNING_MS, MAX_CRITICAL_WARNING_MS
            )));
        }
        if self.critical_latency_warning_ms < self.monitoring_mute_threshold_ms {
            return Err(BluetoothGuardError::InvalidConfig(
                "高延迟严重告警阈值不得低于监听静音阈值".to_string(),
            ));
        }
        if !self.max_compensated_offset_ms.is_finite()
            || self.max_compensated_offset_ms < MIN_COMPENSATED_OFFSET_MS
            || self.max_compensated_offset_ms > MAX_COMPENSATED_OFFSET_MS
        {
            return Err(BluetoothGuardError::InvalidConfig(format!(
                "最大自动补偿延迟必须位于 {}..={} ms 之间",
                MIN_COMPENSATED_OFFSET_MS, MAX_COMPENSATED_OFFSET_MS
            )));
        }
        if !self.manual_offset_ms.is_finite()
            || self.manual_offset_ms.abs() > MAX_COMPENSATED_OFFSET_MS
        {
            return Err(BluetoothGuardError::InvalidConfig(
                "手动延迟补偿值必须为有限数值且在安全范围内".to_string(),
            ));
        }
        if self.allow_le_audio_duplex_min_rate_hz < 16_000
            || self.allow_le_audio_duplex_min_rate_hz > 96_000
        {
            return Err(BluetoothGuardError::InvalidConfig(
                "LE Audio 双向最低采样率阈值必须位于 16000..=96000 Hz 之间".to_string(),
            ));
        }
        if !self.rf_jitter_margin_factor.is_finite()
            || self.rf_jitter_margin_factor < MIN_RF_JITTER_FACTOR
            || self.rf_jitter_margin_factor > MAX_RF_JITTER_FACTOR
        {
            return Err(BluetoothGuardError::InvalidConfig(format!(
                "无线抖动安全裕度系数必须位于 {}..={} 之间",
                MIN_RF_JITTER_FACTOR, MAX_RF_JITTER_FACTOR
            )));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ProfileConflictKind {
    SameDeviceA2dpToHfpDowngrade,
    SampleRateCollapseBelowProject,
    StereoOutputCollapsedToMono,
    CodecIncompatibleWithProfile,
    BluetoothDuplexUnsupportedInA2dp,
    ExcessiveRoundTripLatency,
    NoNonBluetoothFallbackMic,
    RfLinkInstabilityJitterRisk,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ConflictSeverity {
    Info,
    Warning,
    Blocking,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileConflictItem {
    pub kind: ProfileConflictKind,
    pub severity: ConflictSeverity,
    pub summary_zh: String,
    pub remediation_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuardDecisionAction {
    AllowAsConfigured,
    BlockHfpAndLockFallbackMic,
    AllowLeAudioDuplexWithCompensation,
    BlockRecordingNoSafeMic,
    RequireUserConfirmation,
}

impl GuardDecisionAction {
    fn code_id(self) -> u8 {
        match self {
            Self::AllowAsConfigured => 1,
            Self::BlockHfpAndLockFallbackMic => 2,
            Self::AllowLeAudioDuplexWithCompensation => 3,
            Self::BlockRecordingNoSafeMic => 4,
            Self::RequireUserConfirmation => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MicFallbackSelection {
    pub original_input_id: Option<String>,
    pub selected_input_id: String,
    pub selected_input_name: String,
    pub selected_input_kind: InputDeviceKind,
    pub fallback_triggered: bool,
    pub lock_a2dp_output_profile: bool,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LatencyTier {
    UltraLow,
    Acceptable,
    NoticeableEcho,
    SevereSlapback,
}

impl LatencyTier {
    pub fn from_round_trip_ms(
        round_trip_ms: f64,
        mute_threshold_ms: f64,
        critical_ms: f64,
    ) -> Self {
        if round_trip_ms <= 12.0 {
            Self::UltraLow
        } else if round_trip_ms <= mute_threshold_ms {
            Self::Acceptable
        } else if round_trip_ms < critical_ms {
            Self::NoticeableEcho
        } else {
            Self::SevereSlapback
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::UltraLow => "极低延迟（可实时返听）",
            Self::Acceptable => "可控延迟（轻度感知）",
            Self::NoticeableEcho => "明显延迟回声（建议静音软件监听）",
            Self::SevereSlapback => "严重拍击回声（必须关闭软件监听）",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoundTripLatencyEstimate {
    pub codec: BluetoothCodec,
    pub profile: BluetoothAudioProfile,
    pub daw_buffer_round_trip_ms: f64,
    pub os_stack_overhead_ms: f64,
    pub input_capture_latency_ms: f64,
    pub codec_encode_decode_ms: f64,
    pub air_transport_ms: f64,
    pub rf_jitter_penalty_ms: f64,
    pub total_output_latency_ms: f64,
    pub total_round_trip_ms: f64,
    pub total_round_trip_samples: u64,
    pub compensation_offset_ms: f64,
    pub compensation_offset_samples: i64,
    pub clamped_by_max_compensation: bool,
    pub estimated_jitter_spread_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MonitoringAdvice {
    pub should_mute_software_monitoring: bool,
    pub allow_hardware_direct_monitor: bool,
    pub enable_visual_metronome_cue: bool,
    pub latency_tier: LatencyTier,
    pub banner_title_zh: String,
    pub banner_detail_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BluetoothGuardEvaluation {
    pub session_state: RecordingSessionState,
    pub decision: GuardDecisionAction,
    pub effective_output_profile: BluetoothAudioProfile,
    pub effective_codec: BluetoothCodec,
    pub mic_selection: Option<MicFallbackSelection>,
    pub latency: RoundTripLatencyEstimate,
    pub monitoring: MonitoringAdvice,
    pub conflicts: Vec<ProfileConflictItem>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProfileSwitchDecision {
    pub allowed: bool,
    pub target_profile: BluetoothAudioProfile,
    pub target_codec: BluetoothCodec,
    pub effective_profile: BluetoothAudioProfile,
    pub effective_codec: BluetoothCodec,
    pub blocked_hfp_downgrade: bool,
    pub reason_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GuardAuditEventKind {
    Evaluated,
    HfpDowngradeBlocked,
    FallbackMicLocked,
    FallbackMicReleased,
    MonitoringAutoMuted,
    ProfileTransitionRejected,
    CalibrationApplied,
    ConfigUpdated,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuardAuditRecord {
    pub seq: u64,
    pub timestamp_ms: u64,
    pub kind: GuardAuditEventKind,
    pub device_id: String,
    pub detail_zh: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GuardTelemetryStats {
    pub evaluations_count: u64,
    pub hfp_downgrades_blocked: u64,
    pub fallback_mic_activations: u64,
    pub monitoring_auto_mutes: u64,
    pub profile_switches_rejected: u64,
    pub recording_blocks_no_mic: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BluetoothGuardError {
    InvalidConfig(String),
    InvalidCodecSpec(String),
    InvalidDeviceDescriptor(String),
    MissingOutputDevice(String),
    InputDeviceNotFound(String),
    UnsupportedCodecForProfile(String),
    InvalidCalibrationValue(String),
    InvariantViolation(String),
}

impl fmt::Display for BluetoothGuardError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "蓝牙音频护栏配置无效：{}", msg),
            Self::InvalidCodecSpec(msg) => write!(f, "蓝牙编解码器规范无效：{}", msg),
            Self::InvalidDeviceDescriptor(msg) => write!(f, "音频设备描述信息无效：{}", msg),
            Self::MissingOutputDevice(msg) => write!(f, "未配置蓝牙输出设备：{}", msg),
            Self::InputDeviceNotFound(msg) => write!(f, "未找到指定的输入设备：{}", msg),
            Self::UnsupportedCodecForProfile(msg) => write!(f, "编解码器与配置不兼容：{}", msg),
            Self::InvalidCalibrationValue(msg) => write!(f, "回环校准延迟无效：{}", msg),
            Self::InvariantViolation(msg) => write!(f, "护栏内部状态不变量校验失败：{}", msg),
        }
    }
}

impl Error for BluetoothGuardError {}

pub fn estimate_bluetooth_round_trip_latency(
    config: &BluetoothGuardConfig,
    output: &BluetoothOutputDeviceDescriptor,
    profile: BluetoothAudioProfile,
    codec: BluetoothCodec,
    input_capture_latency_ms: f64,
    measured_loopback_offset_ms: Option<f64>,
) -> Result<RoundTripLatencyEstimate, BluetoothGuardError> {
    config.validate()?;
    output.validate()?;
    if !codec.is_compatible_with_profile(profile) {
        return Err(BluetoothGuardError::UnsupportedCodecForProfile(format!(
            "编解码器 {} 无法在配置 {} 下工作",
            codec.label_zh(),
            profile.label_zh()
        )));
    }
    if !input_capture_latency_ms.is_finite() || input_capture_latency_ms < 0.0 {
        return Err(BluetoothGuardError::InvalidDeviceDescriptor(
            "输入端采集延迟必须为非负有限数值".to_string(),
        ));
    }

    let spec = codec.default_latency_spec();
    spec.validate()?;

    let daw_single_buffer_ms =
        (config.daw_buffer_frames as f64 / config.project_sample_rate_hz as f64) * 1_000.0;
    let os_output_buffer_ms =
        (output.os_buffer_frames as f64 / output.output_sample_rate_hz as f64) * 1_000.0;
    let daw_buffer_round_trip_ms = daw_single_buffer_ms * 2.0 + os_output_buffer_ms;

    let os_stack_overhead_ms = output.host_stack.os_stack_overhead_ms(profile);
    let codec_encode_decode_ms = spec.nominal_encode_decode_ms();
    let air_transport_ms = spec.air_transport_typical_ms;

    let rssi_penalty_ms = if output.rf_rssi_dbm >= -60 {
        0.0
    } else if output.rf_rssi_dbm >= -75 {
        (-60 - output.rf_rssi_dbm) as f64 * 0.6
    } else {
        9.0 + (-75 - output.rf_rssi_dbm).min(30) as f64 * 1.4
    };
    let loss_penalty_ms = output.packet_loss_ratio * 120.0;
    let rf_jitter_penalty_ms = (spec.jitter_buffer_default_ms + rssi_penalty_ms + loss_penalty_ms)
        * (config.rf_jitter_margin_factor - 1.0)
        + rssi_penalty_ms
        + loss_penalty_ms;

    let effective_input_ms = if profile.supports_duplex_input() {
        input_capture_latency_ms.max(spec.uplink_typical_ms)
    } else {
        input_capture_latency_ms
    };

    let total_output_latency_ms = daw_single_buffer_ms
        + os_output_buffer_ms
        + os_stack_overhead_ms
        + codec_encode_decode_ms
        + air_transport_ms
        + spec.jitter_buffer_default_ms
        + rf_jitter_penalty_ms;

    let total_round_trip_ms = daw_buffer_round_trip_ms
        + os_stack_overhead_ms
        + effective_input_ms
        + codec_encode_decode_ms
        + air_transport_ms
        + spec.jitter_buffer_default_ms
        + rf_jitter_penalty_ms;

    let raw_offset_ms = match config.compensation_mode {
        LatencyCompensationMode::Disabled => 0.0,
        LatencyCompensationMode::ManualFixedOffsetMs => config.manual_offset_ms,
        LatencyCompensationMode::RecordingOffsetOnly
        | LatencyCompensationMode::PreRollAndOffsetCompensation => {
            match measured_loopback_offset_ms {
                Some(measured) if measured.is_finite() && measured >= 0.0 => measured,
                _ => total_round_trip_ms,
            }
        }
    };

    let clamped_by_max_compensation = raw_offset_ms.abs() > config.max_compensated_offset_ms;
    let compensation_offset_ms = raw_offset_ms.clamp(
        -config.max_compensated_offset_ms,
        config.max_compensated_offset_ms,
    );

    let samples_per_ms = config.project_sample_rate_hz as f64 / 1_000.0;
    let total_round_trip_samples = (total_round_trip_ms * samples_per_ms).round().max(0.0) as u64;
    let compensation_offset_samples = (compensation_offset_ms * samples_per_ms).round() as i64;

    let estimated_jitter_spread_ms = ((spec.air_transport_max_ms - spec.air_transport_min_ms)
        * 0.25)
        + rssi_penalty_ms * 0.5
        + loss_penalty_ms * 0.75;

    Ok(RoundTripLatencyEstimate {
        codec,
        profile,
        daw_buffer_round_trip_ms,
        os_stack_overhead_ms,
        input_capture_latency_ms: effective_input_ms,
        codec_encode_decode_ms,
        air_transport_ms,
        rf_jitter_penalty_ms,
        total_output_latency_ms,
        total_round_trip_ms,
        total_round_trip_samples,
        compensation_offset_ms,
        compensation_offset_samples,
        clamped_by_max_compensation,
        estimated_jitter_spread_ms,
    })
}

pub fn build_monitoring_advice(
    config: &BluetoothGuardConfig,
    latency: &RoundTripLatencyEstimate,
    selected_input_kind: Option<InputDeviceKind>,
) -> MonitoringAdvice {
    let latency_tier = LatencyTier::from_round_trip_ms(
        latency.total_round_trip_ms,
        config.monitoring_mute_threshold_ms,
        config.critical_latency_warning_ms,
    );

    let allow_hardware_direct_monitor = matches!(
        selected_input_kind,
        Some(InputDeviceKind::WiredAudioInterface | InputDeviceKind::UsbCondenserMic)
    );

    let should_mute_software_monitoring = match config.monitoring_policy {
        InputMonitoringMutePolicy::AutoMuteAboveThreshold => {
            latency.total_round_trip_ms > config.monitoring_mute_threshold_ms
        }
        InputMonitoringMutePolicy::ForceMuteOnAnyBluetoothOutput => true,
        InputMonitoringMutePolicy::DirectHardwareMonitorOnly => true,
        InputMonitoringMutePolicy::AllowWithLatencyWarning => false,
    };

    let enable_visual_metronome_cue = should_mute_software_monitoring
        || latency.total_round_trip_ms >= config.critical_latency_warning_ms;

    let (banner_title_zh, banner_detail_zh) = if should_mute_software_monitoring {
        if allow_hardware_direct_monitor {
            (
                "已自动静音蓝牙软件监听，建议改用有线硬件直通返听".to_string(),
                format!(
                    "当前蓝牙 {} 估算往返延迟 {:.1} ms（超出阈值 {:.1} ms），已静音 DAW 软件输入监听以消除跟唱回声；请使用音频接口或 USB 麦克风硬件直通耳返，录音轨将自动补偿 {:.1} ms。",
                    latency.codec.label_zh(),
                    latency.total_round_trip_ms,
                    config.monitoring_mute_threshold_ms,
                    latency.compensation_offset_ms
                ),
            )
        } else {
            (
                "已自动静音软件输入监听以防蓝牙高延迟回声".to_string(),
                format!(
                    "当前蓝牙 {} 估算往返延迟 {:.1} ms（阈值 {:.1} ms），已自动静音实时人声/乐器软件监听并开启视觉节拍器提示，录音完成后自动按 {:.1} ms 对齐时间轴。",
                    latency.codec.label_zh(),
                    latency.total_round_trip_ms,
                    config.monitoring_mute_threshold_ms,
                    latency.compensation_offset_ms
                ),
            )
        }
    } else if latency.total_round_trip_ms >= config.critical_latency_warning_ms {
        (
            "蓝牙返听延迟过高，可能干扰演奏节奏".to_string(),
            format!(
                "当前策略保留软件监听，但 {} 往返延迟高达 {:.1} ms，极易产生拍击回声，强烈建议切换有线耳机或静音输入监听。",
                latency.codec.label_zh(),
                latency.total_round_trip_ms
            ),
        )
    } else {
        (
            "蓝牙延迟处于可控区间，允许常规监听".to_string(),
            format!(
                "当前 {} 往返延迟约 {:.1} ms，状态：{}，自动录音补偿 {:.1} ms。",
                latency.codec.label_zh(),
                latency.total_round_trip_ms,
                latency_tier.label_zh(),
                latency.compensation_offset_ms
            ),
        )
    };

    MonitoringAdvice {
        should_mute_software_monitoring,
        allow_hardware_direct_monitor,
        enable_visual_metronome_cue,
        latency_tier,
        banner_title_zh,
        banner_detail_zh,
    }
}

pub struct BluetoothAudioLatencyGuardEngine {
    config: BluetoothGuardConfig,
    output_device: Option<BluetoothOutputDeviceDescriptor>,
    input_devices: BTreeMap<String, InputDeviceDescriptor>,
    requested_input_id: Option<String>,
    locked_fallback_input_id: Option<String>,
    locked_output_profile: Option<BluetoothAudioProfile>,
    session_state: RecordingSessionState,
    measured_loopback_offset_ms: Option<f64>,
    audit_log: Vec<GuardAuditRecord>,
    next_seq: u64,
    stats: GuardTelemetryStats,
}

impl BluetoothAudioLatencyGuardEngine {
    pub fn new(config: BluetoothGuardConfig) -> Result<Self, BluetoothGuardError> {
        config.validate()?;
        Ok(Self {
            config,
            output_device: None,
            input_devices: BTreeMap::new(),
            requested_input_id: None,
            locked_fallback_input_id: None,
            locked_output_profile: None,
            session_state: RecordingSessionState::Idle,
            measured_loopback_offset_ms: None,
            audit_log: Vec::new(),
            next_seq: 1,
            stats: GuardTelemetryStats::default(),
        })
    }

    pub fn config(&self) -> &BluetoothGuardConfig {
        &self.config
    }

    pub fn session_state(&self) -> RecordingSessionState {
        self.session_state
    }

    pub fn output_device(&self) -> Option<&BluetoothOutputDeviceDescriptor> {
        self.output_device.as_ref()
    }

    pub fn locked_fallback_input_id(&self) -> Option<&str> {
        self.locked_fallback_input_id.as_deref()
    }

    pub fn locked_output_profile(&self) -> Option<BluetoothAudioProfile> {
        self.locked_output_profile
    }

    pub fn telemetry_snapshot(&self) -> GuardTelemetryStats {
        self.stats.clone()
    }

    pub fn audit_records(&self) -> &[GuardAuditRecord] {
        &self.audit_log
    }

    pub fn update_config(
        &mut self,
        config: BluetoothGuardConfig,
        timestamp_ms: u64,
    ) -> Result<(), BluetoothGuardError> {
        config.validate()?;
        self.config = config;
        let device_id = match &self.output_device {
            Some(dev) => dev.device_id.clone(),
            None => "未绑定蓝牙输出".to_string(),
        };
        self.push_audit(
            timestamp_ms,
            GuardAuditEventKind::ConfigUpdated,
            device_id,
            "已更新蓝牙防降采样与高延迟补偿护栏配置".to_string(),
        );
        Ok(())
    }

    pub fn set_output_device(
        &mut self,
        device: BluetoothOutputDeviceDescriptor,
        timestamp_ms: u64,
    ) -> Result<(), BluetoothGuardError> {
        device.validate()?;
        let device_id = device.device_id.clone();
        let profile_label = device.active_profile.label_zh();
        let codec_label = device.active_codec.label_zh();
        self.output_device = Some(device);
        self.locked_output_profile = None;
        self.push_audit(
            timestamp_ms,
            GuardAuditEventKind::Evaluated,
            device_id,
            format!(
                "已绑定蓝牙输出设备，当前配置：{}，编解码器：{}",
                profile_label, codec_label
            ),
        );
        Ok(())
    }

    pub fn register_input_device(
        &mut self,
        device: InputDeviceDescriptor,
    ) -> Result<(), BluetoothGuardError> {
        device.validate()?;
        self.input_devices.insert(device.device_id.clone(), device);
        Ok(())
    }

    pub fn remove_input_device(&mut self, device_id: &str) -> bool {
        let removed = self.input_devices.remove(device_id).is_some();
        if self.requested_input_id.as_deref() == Some(device_id) {
            self.requested_input_id = None;
        }
        if self.locked_fallback_input_id.as_deref() == Some(device_id) {
            self.locked_fallback_input_id = None;
        }
        removed
    }

    pub fn set_input_connected(
        &mut self,
        device_id: &str,
        connected: bool,
    ) -> Result<(), BluetoothGuardError> {
        let dev = match self.input_devices.get_mut(device_id) {
            Some(d) => d,
            None => {
                return Err(BluetoothGuardError::InputDeviceNotFound(format!(
                    "未找到输入设备 {}",
                    device_id
                )));
            }
        };
        dev.is_connected = connected;
        if !connected && self.locked_fallback_input_id.as_deref() == Some(device_id) {
            self.locked_fallback_input_id = None;
        }
        Ok(())
    }

    pub fn select_requested_input(&mut self, device_id: &str) -> Result<(), BluetoothGuardError> {
        if !self.input_devices.contains_key(device_id) {
            return Err(BluetoothGuardError::InputDeviceNotFound(format!(
                "请求的输入设备 {} 未注册",
                device_id
            )));
        }
        self.requested_input_id = Some(device_id.to_string());
        Ok(())
    }

    pub fn apply_loopback_calibration(
        &mut self,
        measured_round_trip_ms: f64,
        timestamp_ms: u64,
    ) -> Result<(), BluetoothGuardError> {
        if !measured_round_trip_ms.is_finite()
            || measured_round_trip_ms < 0.0
            || measured_round_trip_ms > MAX_COMPENSATED_OFFSET_MS
        {
            return Err(BluetoothGuardError::InvalidCalibrationValue(format!(
                "实测回环延迟必须位于 0.0..={} ms 之间",
                MAX_COMPENSATED_OFFSET_MS
            )));
        }
        self.measured_loopback_offset_ms = Some(measured_round_trip_ms);
        let device_id = match &self.output_device {
            Some(dev) => dev.device_id.clone(),
            None => "未绑定蓝牙输出".to_string(),
        };
        self.push_audit(
            timestamp_ms,
            GuardAuditEventKind::CalibrationApplied,
            device_id,
            format!(
                "已应用声学回环实测延迟校准：{:.2} ms",
                measured_round_trip_ms
            ),
        );
        Ok(())
    }

    pub fn clear_loopback_calibration(&mut self) {
        self.measured_loopback_offset_ms = None;
    }

    pub fn select_best_fallback_mic(&self) -> Option<&InputDeviceDescriptor> {
        let mut best: Option<&InputDeviceDescriptor> = None;
        for candidate in self.input_devices.values() {
            if !candidate.is_safe_fallback_candidate() {
                continue;
            }
            best = match best {
                None => Some(candidate),
                Some(current) => {
                    if self.is_better_fallback(candidate, current) {
                        Some(candidate)
                    } else {
                        Some(current)
                    }
                }
            };
        }
        best
    }

    fn is_better_fallback(
        &self,
        candidate: &InputDeviceDescriptor,
        current: &InputDeviceDescriptor,
    ) -> bool {
        if candidate.user_pinned != current.user_pinned {
            return candidate.user_pinned;
        }
        let cand_rank = candidate
            .kind
            .fallback_priority_rank(self.config.prefer_wired_over_builtin_mic);
        let curr_rank = current
            .kind
            .fallback_priority_rank(self.config.prefer_wired_over_builtin_mic);
        if cand_rank != curr_rank {
            return cand_rank < curr_rank;
        }
        let cand_matches_rate = candidate
            .supported_sample_rates_hz
            .contains(&self.config.project_sample_rate_hz);
        let curr_matches_rate = current
            .supported_sample_rates_hz
            .contains(&self.config.project_sample_rate_hz);
        if cand_matches_rate != curr_matches_rate {
            return cand_matches_rate;
        }
        if (candidate.input_latency_ms - current.input_latency_ms).abs() > 0.05 {
            return candidate.input_latency_ms < current.input_latency_ms;
        }
        candidate.device_id < current.device_id
    }

    pub fn transition_session_state(
        &mut self,
        next_state: RecordingSessionState,
        timestamp_ms: u64,
    ) -> Result<BluetoothGuardEvaluation, BluetoothGuardError> {
        let prev_state = self.session_state;
        self.session_state = next_state;
        if prev_state.requires_capture_stream() && !next_state.requires_capture_stream() {
            self.release_recording_locks(timestamp_ms);
        }
        self.evaluate_current_route(timestamp_ms)
    }

    pub fn release_recording_locks(&mut self, timestamp_ms: u64) {
        if self.locked_fallback_input_id.is_some() || self.locked_output_profile.is_some() {
            self.locked_fallback_input_id = None;
            self.locked_output_profile = None;
            let device_id = match &self.output_device {
                Some(dev) => dev.device_id.clone(),
                None => "未绑定蓝牙输出".to_string(),
            };
            self.push_audit(
                timestamp_ms,
                GuardAuditEventKind::FallbackMicReleased,
                device_id,
                "录音与监听已停止，已释放有线/内置麦克风锁定与 A2DP 配置锁".to_string(),
            );
        }
    }

    pub fn evaluate_profile_switch_request(
        &mut self,
        target_profile: BluetoothAudioProfile,
        target_codec: BluetoothCodec,
        timestamp_ms: u64,
    ) -> Result<ProfileSwitchDecision, BluetoothGuardError> {
        let output = match &self.output_device {
            Some(dev) => dev.clone(),
            None => {
                return Err(BluetoothGuardError::MissingOutputDevice(
                    "执行配置切换拦截前必须先绑定蓝牙输出设备".to_string(),
                ));
            }
        };

        if !target_codec.is_compatible_with_profile(target_profile) {
            self.stats.profile_switches_rejected += 1;
            self.push_audit(
                timestamp_ms,
                GuardAuditEventKind::ProfileTransitionRejected,
                output.device_id.clone(),
                format!(
                    "拒绝不兼容的配置切换请求：{} 不支持 {}",
                    target_profile.label_zh(),
                    target_codec.label_zh()
                ),
            );
            return Ok(ProfileSwitchDecision {
                allowed: false,
                target_profile,
                target_codec,
                effective_profile: output.active_profile,
                effective_codec: output.active_codec,
                blocked_hfp_downgrade: false,
                reason_zh: format!(
                    "编解码器 {} 与蓝牙配置 {} 不兼容，保持原配置",
                    target_codec.label_zh(),
                    target_profile.label_zh()
                ),
            });
        }

        if !output.supported_profiles.is_empty()
            && !output.supported_profiles.contains(&target_profile)
        {
            self.stats.profile_switches_rejected += 1;
            return Ok(ProfileSwitchDecision {
                allowed: false,
                target_profile,
                target_codec,
                effective_profile: output.active_profile,
                effective_codec: output.active_codec,
                blocked_hfp_downgrade: false,
                reason_zh: format!(
                    "蓝牙设备 {} 未声明支持配置 {}",
                    output.display_name,
                    target_profile.label_zh()
                ),
            });
        }

        let is_a2dp_to_hfp_drop = !output.active_profile.is_hfp_degraded()
            && target_profile.is_hfp_degraded()
            && (self.session_state.requires_capture_stream()
                || self.config.lock_a2dp_during_recording);

        if is_a2dp_to_hfp_drop {
            let should_block = match self.config.hfp_guard_policy {
                HfpDownsampleGuardPolicy::StrictBlockAndFallback
                | HfpDownsampleGuardPolicy::PromptConfirmBeforeFallback
                | HfpDownsampleGuardPolicy::AllowLeAudioDuplexOnly => true,
                HfpDownsampleGuardPolicy::AllowDegradedHfpWithWarning => false,
            };

            if should_block {
                self.stats.hfp_downgrades_blocked += 1;
                self.stats.profile_switches_rejected += 1;
                self.push_audit(
                    timestamp_ms,
                    GuardAuditEventKind::HfpDowngradeBlocked,
                    output.device_id.clone(),
                    format!(
                        "已拦截 {} 向 {} 的降采样切换，防止采样率跌落至 {} Hz 单声道",
                        output.active_profile.label_zh(),
                        target_profile.label_zh(),
                        target_profile.nominal_output_sample_rate_hz()
                    ),
                );
                return Ok(ProfileSwitchDecision {
                    allowed: false,
                    target_profile,
                    target_codec,
                    effective_profile: output.active_profile,
                    effective_codec: output.active_codec,
                    blocked_hfp_downgrade: true,
                    reason_zh: format!(
                        "防降采样护栏已拦截向 {} 的切换，维持 {} 以保护高音质立体声输出",
                        target_profile.label_zh(),
                        output.active_profile.label_zh()
                    ),
                });
            }
        }

        if let Some(dev) = self.output_device.as_mut() {
            dev.active_profile = target_profile;
            dev.active_codec = target_codec;
            dev.output_sample_rate_hz = target_profile.nominal_output_sample_rate_hz();
        }
        Ok(ProfileSwitchDecision {
            allowed: true,
            target_profile,
            target_codec,
            effective_profile: target_profile,
            effective_codec: target_codec,
            blocked_hfp_downgrade: false,
            reason_zh: format!(
                "已允许切换至 {}（{}）",
                target_profile.label_zh(),
                target_codec.label_zh()
            ),
        })
    }

    pub fn evaluate_current_route(
        &mut self,
        timestamp_ms: u64,
    ) -> Result<BluetoothGuardEvaluation, BluetoothGuardError> {
        let output = match &self.output_device {
            Some(dev) => dev.clone(),
            None => {
                return Err(BluetoothGuardError::MissingOutputDevice(
                    "请先绑定当前激活的蓝牙输出设备后再执行路由护栏评估".to_string(),
                ));
            }
        };

        self.config.validate()?;
        output.validate()?;
        self.stats.evaluations_count += 1;

        let mut conflicts = Vec::new();

        if !output
            .active_codec
            .is_compatible_with_profile(output.active_profile)
        {
            conflicts.push(ProfileConflictItem {
                kind: ProfileConflictKind::CodecIncompatibleWithProfile,
                severity: ConflictSeverity::Blocking,
                summary_zh: format!(
                    "当前编解码器 {} 与蓝牙配置 {} 不兼容",
                    output.active_codec.label_zh(),
                    output.active_profile.label_zh()
                ),
                remediation_zh:
                    "请恢复为该蓝牙配置支持的默认编解码器（如 A2DP-AAC/SBC 或 LE Audio-LC3）"
                        .to_string(),
            });
        }

        let requested_input = self
            .requested_input_id
            .as_deref()
            .and_then(|id| self.input_devices.get(id))
            .cloned();

        let requested_is_bt = match &requested_input {
            Some(dev) => dev.kind.is_bluetooth(),
            None => false,
        };
        let same_bt_hardware = match &requested_input {
            Some(dev) => match &dev.bluetooth_address {
                Some(addr) => addr.eq_ignore_ascii_case(&output.bluetooth_address),
                None => false,
            },
            None => false,
        };

        let mut effective_profile = output.active_profile;
        let mut effective_codec = output.active_codec;
        let mut decision = GuardDecisionAction::AllowAsConfigured;
        let mut mic_selection: Option<MicFallbackSelection> = None;

        if self.session_state.requires_capture_stream() {
            let needs_hfp_protection =
                requested_is_bt || same_bt_hardware || output.active_profile.is_hfp_degraded();

            if needs_hfp_protection {
                if same_bt_hardware || requested_is_bt {
                    conflicts.push(ProfileConflictItem {
                        kind: ProfileConflictKind::SameDeviceA2dpToHfpDowngrade,
                        severity: if matches!(
                            self.config.hfp_guard_policy,
                            HfpDownsampleGuardPolicy::AllowDegradedHfpWithWarning
                        ) {
                            ConflictSeverity::Warning
                        } else {
                            ConflictSeverity::Blocking
                        },
                        summary_zh: format!(
                            "蓝牙设备 {} 在录音期间若同时启用耳机麦克风，{} 将自动跌落至 HFP 16kHz/8kHz 窄带免提模式",
                            output.display_name,
                            output.host_stack.label_zh()
                        ),
                        remediation_zh: "录音期间锁定有线音频接口或主机内置麦克风作为输入源，保持蓝牙耳机仅工作于 A2DP 单向高音质输出".to_string(),
                    });
                }

                if matches!(
                    output.active_profile,
                    BluetoothAudioProfile::A2dpStereoOutput
                ) && requested_is_bt
                {
                    conflicts.push(ProfileConflictItem {
                        kind: ProfileConflictKind::BluetoothDuplexUnsupportedInA2dp,
                        severity: ConflictSeverity::Warning,
                        summary_zh:
                            "A2DP 协议仅支持单向立体声下行输出，不支持同时采集蓝牙上行麦克风"
                                .to_string(),
                        remediation_zh:
                            "切勿将蓝牙耳机麦克风设为 DAW 录音输入端，请改用非蓝牙麦克风"
                                .to_string(),
                    });
                }

                let can_use_le_audio_duplex = matches!(
                    self.config.hfp_guard_policy,
                    HfpDownsampleGuardPolicy::AllowLeAudioDuplexOnly
                ) && output.supports_le_audio_duplex()
                    && BluetoothAudioProfile::LeAudioUnicastDuplex
                        .nominal_input_sample_rate_hz()
                        .map_or(false, |rate| {
                            rate >= self.config.allow_le_audio_duplex_min_rate_hz
                        });

                if can_use_le_audio_duplex {
                    effective_profile = BluetoothAudioProfile::LeAudioUnicastDuplex;
                    effective_codec = BluetoothCodec::Lc3;
                    decision = GuardDecisionAction::AllowLeAudioDuplexWithCompensation;
                    if let Some(req) = &requested_input {
                        mic_selection = Some(MicFallbackSelection {
                            original_input_id: Some(req.device_id.clone()),
                            selected_input_id: req.device_id.clone(),
                            selected_input_name: req.display_name.clone(),
                            selected_input_kind: req.kind,
                            fallback_triggered: false,
                            lock_a2dp_output_profile: false,
                            reason_zh: "设备支持 LE Audio CIS 双向 LC3 高采样率语音通道，已放行双向录音并启用延迟补偿".to_string(),
                        });
                    }
                } else if matches!(
                    self.config.hfp_guard_policy,
                    HfpDownsampleGuardPolicy::AllowDegradedHfpWithWarning
                ) {
                    if requested_is_bt {
                        effective_profile = BluetoothAudioProfile::HfpHandsFreeMsbc;
                        effective_codec = BluetoothCodec::Msbc;
                    }
                    decision = GuardDecisionAction::AllowAsConfigured;
                    if let Some(req) = &requested_input {
                        mic_selection = Some(MicFallbackSelection {
                            original_input_id: Some(req.device_id.clone()),
                            selected_input_id: req.device_id.clone(),
                            selected_input_name: req.display_name.clone(),
                            selected_input_kind: req.kind,
                            fallback_triggered: false,
                            lock_a2dp_output_profile: false,
                            reason_zh:
                                "当前策略允许 HFP 降级模式，已保留蓝牙麦克风并附加音质劣化告警"
                                    .to_string(),
                        });
                    }
                } else {
                    self.stats.hfp_downgrades_blocked += 1;
                    if effective_profile.is_hfp_degraded() {
                        effective_profile = BluetoothAudioProfile::A2dpStereoOutput;
                        effective_codec = self.choose_best_a2dp_codec(&output);
                    }

                    match self.select_best_fallback_mic().cloned() {
                        Some(fallback) => {
                            let lock_a2dp = self.config.lock_a2dp_during_recording;
                            self.locked_fallback_input_id = Some(fallback.device_id.clone());
                            if lock_a2dp {
                                self.locked_output_profile = Some(effective_profile);
                            }
                            self.stats.fallback_mic_activations += 1;

                            decision = match self.config.hfp_guard_policy {
                                HfpDownsampleGuardPolicy::PromptConfirmBeforeFallback => {
                                    GuardDecisionAction::RequireUserConfirmation
                                }
                                _ => GuardDecisionAction::BlockHfpAndLockFallbackMic,
                            };

                            let fallback_reason = format!(
                                "已拦截蓝牙 HFP 降采样风险，自动锁定 {}（{}）作为录音输入并维持 {}",
                                fallback.display_name,
                                fallback.kind.label_zh(),
                                effective_profile.label_zh()
                            );
                            self.push_audit(
                                timestamp_ms,
                                GuardAuditEventKind::FallbackMicLocked,
                                fallback.device_id.clone(),
                                fallback_reason.clone(),
                            );
                            mic_selection = Some(MicFallbackSelection {
                                original_input_id: self.requested_input_id.clone(),
                                selected_input_id: fallback.device_id.clone(),
                                selected_input_name: fallback.display_name.clone(),
                                selected_input_kind: fallback.kind,
                                fallback_triggered: true,
                                lock_a2dp_output_profile: lock_a2dp,
                                reason_zh: fallback_reason,
                            });
                        }
                        None => {
                            self.stats.recording_blocks_no_mic += 1;
                            decision = GuardDecisionAction::BlockRecordingNoSafeMic;
                            conflicts.push(ProfileConflictItem {
                                kind: ProfileConflictKind::NoNonBluetoothFallbackMic,
                                severity: ConflictSeverity::Blocking,
                                summary_zh: "拦截蓝牙耳机麦克风后未检测到任何已连接且未静音的有线或内置麦克风".to_string(),
                                remediation_zh: "请接入有线音频接口、USB 麦克风，或在系统设置中取消内置麦克风静音后再开启录音".to_string(),
                            });
                        }
                    }
                }
            } else if let Some(req) = &requested_input {
                if self.config.lock_a2dp_during_recording {
                    self.locked_output_profile = Some(effective_profile);
                }
                mic_selection = Some(MicFallbackSelection {
                    original_input_id: Some(req.device_id.clone()),
                    selected_input_id: req.device_id.clone(),
                    selected_input_name: req.display_name.clone(),
                    selected_input_kind: req.kind,
                    fallback_triggered: false,
                    lock_a2dp_output_profile: self.config.lock_a2dp_during_recording,
                    reason_zh: format!(
                        "当前输入 {} 为非蓝牙通道，已安全锁定蓝牙端维持 {} 输出",
                        req.display_name,
                        effective_profile.label_zh()
                    ),
                });
            }
        }

        if effective_profile.is_hfp_degraded() {
            conflicts.push(ProfileConflictItem {
                kind: ProfileConflictKind::StereoOutputCollapsedToMono,
                severity: ConflictSeverity::Warning,
                summary_zh: format!(
                    "当前配置 {} 仅提供单声道下行输出，立体声声像与混音定位已塌缩",
                    effective_profile.label_zh()
                ),
                remediation_zh: "切换回 A2DP 或 LE Audio 单向立体声以恢复双声道监听".to_string(),
            });
            let eff_rate = effective_profile.nominal_output_sample_rate_hz();
            if eff_rate < self.config.project_sample_rate_hz {
                conflicts.push(ProfileConflictItem {
                    kind: ProfileConflictKind::SampleRateCollapseBelowProject,
                    severity: ConflictSeverity::Warning,
                    summary_zh: format!(
                        "蓝牙输出采样率已降至 {} Hz，远低于工程采样率 {} Hz，高频细节严重截断",
                        eff_rate, self.config.project_sample_rate_hz
                    ),
                    remediation_zh: "避免触发 HFP 免提通道，使用有线或内置麦克风录音".to_string(),
                });
            }
        }

        if output.rf_rssi_dbm < -75 || output.packet_loss_ratio >= 0.03 {
            conflicts.push(ProfileConflictItem {
                kind: ProfileConflictKind::RfLinkInstabilityJitterRisk,
                severity: ConflictSeverity::Warning,
                summary_zh: format!(
                    "蓝牙无线信号较弱（RSSI {} dBm，丢包率 {:.1}%），空口延迟抖动可能导致录音对齐漂移",
                    output.rf_rssi_dbm,
                    output.packet_loss_ratio * 100.0
                ),
                remediation_zh: "缩短耳机与主机距离、远离 2.4GHz 干扰源，或改用有线耳机进行精准叠录"
                    .to_string(),
            });
        }

        let selected_input_latency_ms = match &mic_selection {
            Some(sel) => self
                .input_devices
                .get(&sel.selected_input_id)
                .map_or(4.0, |dev| dev.input_latency_ms),
            None => requested_input
                .as_ref()
                .map_or(4.0, |dev| dev.input_latency_ms),
        };

        let selected_input_kind = mic_selection
            .as_ref()
            .map(|sel| sel.selected_input_kind)
            .or_else(|| requested_input.as_ref().map(|dev| dev.kind));

        let safe_codec = if effective_codec.is_compatible_with_profile(effective_profile) {
            effective_codec
        } else {
            self.choose_default_codec_for_profile(effective_profile, &output)
        };

        let latency = estimate_bluetooth_round_trip_latency(
            &self.config,
            &output,
            effective_profile,
            safe_codec,
            selected_input_latency_ms,
            self.measured_loopback_offset_ms,
        )?;

        if latency.total_round_trip_ms >= self.config.critical_latency_warning_ms {
            conflicts.push(ProfileConflictItem {
                kind: ProfileConflictKind::ExcessiveRoundTripLatency,
                severity: ConflictSeverity::Warning,
                summary_zh: format!(
                    "当前蓝牙 {} 估算往返延迟 {:.1} ms，超过严重告警阈值 {:.1} ms",
                    safe_codec.label_zh(),
                    latency.total_round_trip_ms,
                    self.config.critical_latency_warning_ms
                ),
                remediation_zh:
                    "请保持软件监听静音、优先使用 aptX-LL / LE Audio LC3 或切换有线监听耳机"
                        .to_string(),
            });
        }

        let monitoring = build_monitoring_advice(&self.config, &latency, selected_input_kind);
        if monitoring.should_mute_software_monitoring
            && self.session_state.requires_capture_stream()
        {
            self.stats.monitoring_auto_mutes += 1;
            self.push_audit(
                timestamp_ms,
                GuardAuditEventKind::MonitoringAutoMuted,
                output.device_id.clone(),
                format!(
                    "往返延迟 {:.1} ms 超出监听静音阈值 {:.1} ms，已触发软件监听自动静音",
                    latency.total_round_trip_ms, self.config.monitoring_mute_threshold_ms
                ),
            );
        }

        let fingerprint_fnv1a64 = compute_evaluation_fingerprint(
            self.session_state,
            decision,
            effective_profile,
            safe_codec,
            mic_selection.as_ref().map(|m| m.selected_input_id.as_str()),
            latency.total_round_trip_samples,
            latency.compensation_offset_samples,
            monitoring.should_mute_software_monitoring,
            conflicts.len(),
        );

        Ok(BluetoothGuardEvaluation {
            session_state: self.session_state,
            decision,
            effective_output_profile: effective_profile,
            effective_codec: safe_codec,
            mic_selection,
            latency,
            monitoring,
            conflicts,
            fingerprint_fnv1a64,
        })
    }

    pub fn estimate_codec_comparison_table(
        &self,
        input_capture_latency_ms: f64,
    ) -> Result<BTreeMap<BluetoothCodec, RoundTripLatencyEstimate>, BluetoothGuardError> {
        let output = match &self.output_device {
            Some(dev) => dev,
            None => {
                return Err(BluetoothGuardError::MissingOutputDevice(
                    "生成编解码器延迟对比表前必须先绑定蓝牙输出设备".to_string(),
                ));
            }
        };

        let candidates = [
            (BluetoothCodec::Sbc, BluetoothAudioProfile::A2dpStereoOutput),
            (BluetoothCodec::Aac, BluetoothAudioProfile::A2dpStereoOutput),
            (
                BluetoothCodec::AptxClassic,
                BluetoothAudioProfile::A2dpStereoOutput,
            ),
            (
                BluetoothCodec::AptxLowLatency,
                BluetoothAudioProfile::A2dpStereoOutput,
            ),
            (
                BluetoothCodec::AptxAdaptive,
                BluetoothAudioProfile::A2dpStereoOutput,
            ),
            (
                BluetoothCodec::Ldac,
                BluetoothAudioProfile::A2dpStereoOutput,
            ),
            (
                BluetoothCodec::Lc3,
                BluetoothAudioProfile::LeAudioUnicastOutput,
            ),
            (
                BluetoothCodec::Msbc,
                BluetoothAudioProfile::HfpHandsFreeMsbc,
            ),
        ];

        let mut table = BTreeMap::new();
        for (codec, profile) in candidates {
            let est = estimate_bluetooth_round_trip_latency(
                &self.config,
                output,
                profile,
                codec,
                input_capture_latency_ms,
                None,
            )?;
            table.insert(codec, est);
        }
        Ok(table)
    }

    pub fn validate_invariants(&self) -> Result<(), BluetoothGuardError> {
        self.config.validate()?;
        if let Some(output) = &self.output_device {
            output.validate()?;
        }
        for dev in self.input_devices.values() {
            dev.validate()?;
        }
        if let Some(locked_id) = &self.locked_fallback_input_id {
            match self.input_devices.get(locked_id) {
                None => {
                    return Err(BluetoothGuardError::InvariantViolation(format!(
                        "已锁定的回退麦克风 {} 不存在于设备注册表中",
                        locked_id
                    )));
                }
                Some(dev) => {
                    if dev.kind.is_bluetooth() {
                        return Err(BluetoothGuardError::InvariantViolation(
                            "回退锁定的麦克风严禁指向蓝牙耳机麦克风".to_string(),
                        ));
                    }
                }
            }
        }
        if !self.session_state.requires_capture_stream() && self.locked_fallback_input_id.is_some()
        {
            return Err(BluetoothGuardError::InvariantViolation(
                "空闲状态下不应残留录音麦克风回退锁".to_string(),
            ));
        }
        if self.audit_log.len() > MAX_AUDIT_LOG_ENTRIES {
            return Err(BluetoothGuardError::InvariantViolation(
                "审计日志条数超出容量上限".to_string(),
            ));
        }
        Ok(())
    }

    fn choose_best_a2dp_codec(&self, output: &BluetoothOutputDeviceDescriptor) -> BluetoothCodec {
        let preference = [
            BluetoothCodec::AptxLowLatency,
            BluetoothCodec::AptxAdaptive,
            BluetoothCodec::AptxClassic,
            BluetoothCodec::AptxHd,
            BluetoothCodec::Aac,
            BluetoothCodec::Sbc,
            BluetoothCodec::Ldac,
        ];
        for codec in preference {
            if output.supported_codecs.contains(&codec) {
                return codec;
            }
        }
        BluetoothCodec::Sbc
    }

    fn choose_default_codec_for_profile(
        &self,
        profile: BluetoothAudioProfile,
        output: &BluetoothOutputDeviceDescriptor,
    ) -> BluetoothCodec {
        match profile {
            BluetoothAudioProfile::A2dpStereoOutput => self.choose_best_a2dp_codec(output),
            BluetoothAudioProfile::HfpHandsFreeCvsd => BluetoothCodec::Cvsd,
            BluetoothAudioProfile::HfpHandsFreeMsbc => BluetoothCodec::Msbc,
            BluetoothAudioProfile::HfpHandsFreeLc3Swb
            | BluetoothAudioProfile::LeAudioUnicastOutput
            | BluetoothAudioProfile::LeAudioUnicastDuplex
            | BluetoothAudioProfile::LeAudioAuracastBroadcast => BluetoothCodec::Lc3,
        }
    }

    fn push_audit(
        &mut self,
        timestamp_ms: u64,
        kind: GuardAuditEventKind,
        device_id: String,
        detail_zh: String,
    ) {
        if self.audit_log.len() >= MAX_AUDIT_LOG_ENTRIES {
            self.audit_log.remove(0);
        }
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.audit_log.push(GuardAuditRecord {
            seq,
            timestamp_ms,
            kind,
            device_id,
            detail_zh,
        });
    }
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
    hash
}

fn compute_evaluation_fingerprint(
    session_state: RecordingSessionState,
    decision: GuardDecisionAction,
    effective_profile: BluetoothAudioProfile,
    effective_codec: BluetoothCodec,
    selected_input_id: Option<&str>,
    total_round_trip_samples: u64,
    compensation_offset_samples: i64,
    muted_monitoring: bool,
    conflict_count: usize,
) -> u64 {
    let mut hash = FNV1A_64_OFFSET_BASIS;
    hash = fnv1a_update(
        hash,
        &[
            session_state.code_id(),
            decision.code_id(),
            effective_profile.code_id(),
            effective_codec.code_id(),
            u8::from(muted_monitoring),
        ],
    );
    if let Some(id) = selected_input_id {
        hash = fnv1a_update(hash, id.as_bytes());
    }
    hash = fnv1a_update(hash, &total_round_trip_samples.to_le_bytes());
    hash = fnv1a_update(hash, &compensation_offset_samples.to_le_bytes());
    hash = fnv1a_update(hash, &(conflict_count as u64).to_le_bytes());
    hash
}

#[cfg(test)]
mod tests;
