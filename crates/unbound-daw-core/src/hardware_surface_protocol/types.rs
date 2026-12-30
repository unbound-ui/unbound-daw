use std::collections::BTreeMap;
use std::fmt;

pub const HARDWARE_SURFACE_PROTOCOL_EXTRA_KEY: &str = "hardware_surface_protocol_v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceProtocolKind {
    MackieControlUniversal,
    ProToolsHui,
    OpenSoundControl11,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SurfaceControlTarget {
    TrackFader { strip_index: u8 },
    TrackPanEncoder { strip_index: u8 },
    TrackMuteLed { strip_index: u8 },
    TrackSoloLed { strip_index: u8 },
    TrackRecArmLed { strip_index: u8 },
    TrackSelectLed { strip_index: u8 },
    MasterFader,
    TransportPlay,
    TransportStop,
    TransportRecord,
    TransportCycle,
    BankShiftLeft,
    BankShiftRight,
    JogWheelDelta,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SurfaceInboundEvent {
    FaderMoved {
        strip_index: u8,
        raw_14bit: u16,
        normalized: f32,
    },
    FaderTouched {
        strip_index: u8,
        touched: bool,
    },
    EncoderTurned {
        strip_index: u8,
        delta_ticks: i16,
    },
    ButtonPressed {
        target: SurfaceControlTarget,
        pressed: bool,
    },
    HuiPingAck {
        timestamp_ms: u64,
    },
    OscParameterWrite {
        address: String,
        normalized: f32,
        bundle_timetag_ntp: Option<u64>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurfaceOutboundFrame {
    MidiShort([u8; 3]),
    MidiSysEx(Vec<u8>),
    OscDatagram(Vec<u8>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FaderCalibrationCurve {
    pub raw_min: u16,
    pub raw_unity_0db: u16,
    pub raw_max: u16,
    pub deadband_raw: u16,
    pub taper_exponent: f32,
}

impl Default for FaderCalibrationCurve {
    fn default() -> Self {
        Self {
            raw_min: 0,
            raw_unity_0db: 12288,
            raw_max: 16383,
            deadband_raw: 0,
            taper_exponent: 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurfaceProtocolConfig {
    pub protocol: SurfaceProtocolKind,
    pub bank_size: u8,
    pub bank_offset: u16,
    pub echo_suppression_ms: u64,
    pub hui_ping_interval_ms: u64,
    pub osc_address_prefix: String,
    pub calibrations: BTreeMap<u8, FaderCalibrationCurve>,
}

impl Default for SurfaceProtocolConfig {
    fn default() -> Self {
        Self {
            protocol: SurfaceProtocolKind::MackieControlUniversal,
            bank_size: 8,
            bank_offset: 0,
            echo_suppression_ms: 120,
            hui_ping_interval_ms: 1000,
            osc_address_prefix: String::from("/unbound"),
            calibrations: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SurfaceProtocolError {
    MalformedMidiFrame,
    TruncatedSysEx,
    UnsupportedHuiZone { zone: u8, port: u8 },
    InvalidOscAlignment { byte_len: usize },
    InvalidOscTypeTag(String),
    CalibrationOutOfRange,
    SerializationFailed(String),
}

impl fmt::Display for SurfaceProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MalformedMidiFrame => write!(f, "malformed MIDI frame"),
            Self::TruncatedSysEx => write!(f, "truncated MIDI SysEx frame"),
            Self::UnsupportedHuiZone { zone, port } => {
                write!(f, "unsupported HUI zone {zone} port {port}")
            }
            Self::InvalidOscAlignment { byte_len } => {
                write!(f, "invalid OSC 4-byte alignment: {byte_len}")
            }
            Self::InvalidOscTypeTag(tag) => write!(f, "invalid OSC type tag: {tag}"),
            Self::CalibrationOutOfRange => write!(f, "fader calibration curve out of range"),
            Self::SerializationFailed(detail) => {
                write!(f, "surface protocol serialization failed: {detail}")
            }
        }
    }
}

impl std::error::Error for SurfaceProtocolError {}
