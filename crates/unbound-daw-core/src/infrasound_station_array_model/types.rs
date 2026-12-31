use std::collections::{BTreeMap, BTreeSet};

pub const INFRASOUND_ARRAY_SCHEMA_VERSION: u32 = 1;
pub const INFRASOUND_ARRAY_EXTRA_FIELD_KEY: &str = "infrasound.station_array.v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SensorKind {
    Microbarometer,
    GeophoneVertical,
    GeophoneTriaxial,
    BroadbandSeismometer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElementHealthStatus {
    Online,
    DegradedWindNoise,
    CalibrationExpired,
    Offline,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArrayElementSpec {
    pub element_id: String,
    pub sensor_kind: SensorKind,
    pub east_offset_m: f64,
    pub north_offset_m: f64,
    pub elevation_offset_m: f64,
    pub sensitivity_counts_per_unit: f64,
    pub low_cutoff_hz: f32,
    pub high_cutoff_hz: f32,
    pub health: ElementHealthStatus,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StationArrayProfile {
    pub station_id: String,
    pub station_name_zh: String,
    pub latitude_deg: f64,
    pub longitude_deg: f64,
    pub elevation_m: f32,
    pub sample_rate_hz: f32,
    pub wind_filter_ports: u16,
    pub elements: BTreeMap<String, ArrayElementSpec>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StationArrayError {
    pub code: &'static str,
    pub message_zh: String,
}

impl StationArrayError {
    pub(crate) fn new(code: &'static str, message_zh: impl Into<String>) -> Self {
        Self {
            code,
            message_zh: message_zh.into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct InfrasoundArrayRegistry {
    pub schema_version: u32,
    pub stations: BTreeMap<String, StationArrayProfile>,
    pub checksum_fnv1a64: u64,
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
