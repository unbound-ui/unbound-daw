use thiserror::Error;
use unbound_daw_core::timebase::SampleRate;

pub const HARDWARE_PREFS_SCHEMA_VERSION: u32 = 1;
pub const DEFAULT_VIRTUAL_OUTPUT_DEVICE_ID: &str = "virtual:output-loopback-0";
pub const DEFAULT_VIRTUAL_OUTPUT_DEVICE_NAME: &str = "虚拟环回音频输出";
pub const DEFAULT_VIRTUAL_INPUT_DEVICE_ID: &str = "virtual:input-loopback-0";
pub const DEFAULT_VIRTUAL_INPUT_DEVICE_NAME: &str = "虚拟环回音频输入";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HardwareSampleRate {
    Hz44100,
    #[default]
    Hz48000,
    Hz96000,
}

impl HardwareSampleRate {
    pub const ALL: [Self; 3] = [Self::Hz44100, Self::Hz48000, Self::Hz96000];

    pub const fn as_hz(self) -> u32 {
        match self {
            Self::Hz44100 => 44_100,
            Self::Hz48000 => 48_000,
            Self::Hz96000 => 96_000,
        }
    }

    pub const fn from_hz(hz: u32) -> Result<Self, HardwarePrefsError> {
        match hz {
            44_100 => Ok(Self::Hz44100),
            48_000 => Ok(Self::Hz48000),
            96_000 => Ok(Self::Hz96000),
            other => Err(HardwarePrefsError::UnsupportedSampleRate(other)),
        }
    }

    pub fn to_sample_rate(self) -> SampleRate {
        SampleRate::new(self.as_hz()).expect("supported hardware sample rate is valid")
    }

    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Hz44100 => "44.1 kHz",
            Self::Hz48000 => "48 kHz",
            Self::Hz96000 => "96 kHz",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum HardwareBufferFrames {
    Frames64,
    Frames128,
    #[default]
    Frames256,
    Frames512,
    Frames1024,
    Frames2048,
}

impl HardwareBufferFrames {
    pub const ALL: [Self; 6] = [
        Self::Frames64,
        Self::Frames128,
        Self::Frames256,
        Self::Frames512,
        Self::Frames1024,
        Self::Frames2048,
    ];

    pub const fn as_frames(self) -> u32 {
        match self {
            Self::Frames64 => 64,
            Self::Frames128 => 128,
            Self::Frames256 => 256,
            Self::Frames512 => 512,
            Self::Frames1024 => 1024,
            Self::Frames2048 => 2048,
        }
    }

    pub const fn from_frames(frames: u32) -> Result<Self, HardwarePrefsError> {
        match frames {
            64 => Ok(Self::Frames64),
            128 => Ok(Self::Frames128),
            256 => Ok(Self::Frames256),
            512 => Ok(Self::Frames512),
            1024 => Ok(Self::Frames1024),
            2048 => Ok(Self::Frames2048),
            other => Err(HardwarePrefsError::UnsupportedBufferFrames(other)),
        }
    }

    pub const fn display_label(self) -> &'static str {
        match self {
            Self::Frames64 => "64 帧",
            Self::Frames128 => "128 帧",
            Self::Frames256 => "256 帧",
            Self::Frames512 => "512 帧",
            Self::Frames1024 => "1024 帧",
            Self::Frames2048 => "2048 帧",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AudioBackendDriverKind {
    CpalHardware,
    #[default]
    VirtualLoopback,
}

impl AudioBackendDriverKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::CpalHardware => "cpal",
            Self::VirtualLoopback => "virtual_loopback",
        }
    }

    pub fn parse_str(raw: &str) -> Result<Self, HardwarePrefsError> {
        match raw.trim() {
            "cpal" => Ok(Self::CpalHardware),
            "virtual_loopback" => Ok(Self::VirtualLoopback),
            other => Err(HardwarePrefsError::InvalidConfig(format!(
                "unsupported backend driver kind: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TransportStateSnapshot {
    pub playing: bool,
    pub loop_enabled: bool,
    pub playhead_frame: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwareAudioPrefs {
    pub backend_kind: AudioBackendDriverKind,
    pub output_device_id: String,
    pub input_device_id: Option<String>,
    pub sample_rate: HardwareSampleRate,
    pub buffer_frames: HardwareBufferFrames,
}

impl Default for HardwareAudioPrefs {
    fn default() -> Self {
        Self {
            backend_kind: AudioBackendDriverKind::VirtualLoopback,
            output_device_id: DEFAULT_VIRTUAL_OUTPUT_DEVICE_ID.to_owned(),
            input_device_id: Some(DEFAULT_VIRTUAL_INPUT_DEVICE_ID.to_owned()),
            sample_rate: HardwareSampleRate::Hz48000,
            buffer_frames: HardwareBufferFrames::Frames256,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HardwareMidiPrefs {
    pub enabled_port_ids: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HardwarePrefsConfig {
    pub schema_version: u32,
    pub audio: HardwareAudioPrefs,
    pub midi: HardwareMidiPrefs,
}

impl Default for HardwarePrefsConfig {
    fn default() -> Self {
        Self {
            schema_version: HARDWARE_PREFS_SCHEMA_VERSION,
            audio: HardwareAudioPrefs::default(),
            midi: HardwareMidiPrefs {
                enabled_port_ids: vec![crate::midi_ports::DEFAULT_VIRTUAL_MIDI_PORT_ID.to_owned()],
            },
        }
    }
}

impl HardwarePrefsConfig {
    pub fn validate(&self) -> Result<(), HardwarePrefsError> {
        if self.schema_version != HARDWARE_PREFS_SCHEMA_VERSION {
            return Err(HardwarePrefsError::InvalidConfig(format!(
                "unsupported schema_version {}",
                self.schema_version
            )));
        }
        if self.audio.output_device_id.trim().is_empty() {
            return Err(HardwarePrefsError::InvalidConfig(
                "output_device_id must not be empty".to_owned(),
            ));
        }
        if let Some(ref input_id) = self.audio.input_device_id
            && input_id.trim().is_empty()
        {
            return Err(HardwarePrefsError::InvalidConfig(
                "input_device_id must not be blank".to_owned(),
            ));
        }
        for port_id in &self.midi.enabled_port_ids {
            if port_id.trim().is_empty() {
                return Err(HardwarePrefsError::InvalidConfig(
                    "enabled_port_ids must not contain blank entries".to_owned(),
                ));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum HardwarePrefsError {
    #[error("unsupported sample rate: {0} Hz")]
    UnsupportedSampleRate(u32),
    #[error("unsupported buffer size: {0} frames")]
    UnsupportedBufferFrames(u32),
    #[error("audio device not found: {0}")]
    DeviceNotFound(String),
    #[error(
        "failed to switch audio device to '{attempted_device_id}' ({reason}); rolled back to '{restored_device_id}'"
    )]
    DeviceSwitchRolledBack {
        attempted_device_id: String,
        restored_device_id: String,
        reason: String,
    },
    #[error("midi port not found: {0}")]
    MidiPortNotFound(String),
    #[error("invalid hardware preferences configuration: {0}")]
    InvalidConfig(String),
    #[error("persistence error: {0}")]
    PersistenceFailed(String),
}
