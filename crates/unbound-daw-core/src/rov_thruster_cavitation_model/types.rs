use serde::{Deserialize, Serialize};

pub const ROV_THRUSTER_CAVITATION_KEY: &str = "rov_thruster_cavitation_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const ISO17208_THIRD_OCTAVE_BANDS: usize = 24;
pub const MAX_THRUSTER_CHANNELS: usize = 8;
pub const STANDARD_GRAVITY_M_S2: f64 = 9.806_65;
pub const SCHEMA_VERSION_V1: u16 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CavitationStage {
    Silent,
    Incipient,
    Developed,
    SuperCavitation,
}

impl CavitationStage {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Silent => 0,
            Self::Incipient => 1,
            Self::Developed => 2,
            Self::SuperCavitation => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Silent => "无空化",
            Self::Incipient => "空化起始",
            Self::Developed => "发展空化",
            Self::SuperCavitation => "超空化告警",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ThrusterMount {
    ForeStarboard,
    ForePort,
    AftStarboard,
    AftPort,
    VerticalFore,
    VerticalAft,
    LateralBow,
    LateralStern,
}

impl ThrusterMount {
    pub fn as_code(self) -> u8 {
        match self {
            Self::ForeStarboard => 0,
            Self::ForePort => 1,
            Self::AftStarboard => 2,
            Self::AftPort => 3,
            Self::VerticalFore => 4,
            Self::VerticalAft => 5,
            Self::LateralBow => 6,
            Self::LateralStern => 7,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ForeStarboard => "前右舷",
            Self::ForePort => "前左舷",
            Self::AftStarboard => "后右舷",
            Self::AftPort => "后左舷",
            Self::VerticalFore => "垂向前",
            Self::VerticalAft => "垂向后",
            Self::LateralBow => "侧向艏",
            Self::LateralStern => "侧向艉",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RovThrusterSpec {
    pub thruster_id: u8,
    pub mount: ThrusterMount,
    pub blade_count: u8,
    pub propeller_diameter_m: f64,
    pub max_rpm: f64,
    pub inception_sigma_threshold: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Iso17208NoiseSnapshot {
    pub timestamp_ms: u64,
    pub depth_m: f64,
    pub range_m: f64,
    pub water_density_kg_m3: f64,
    pub vapor_pressure_pa: f64,
    pub third_octave_sl_db: [f64; ISO17208_THIRD_OCTAVE_BANDS],
    pub broadband_sl_db: f64,
    pub lloyd_mirror_corr_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CavitationAssessment {
    pub thruster_id: u8,
    pub rpm: f64,
    pub shaft_rate_hz: f64,
    pub bpf_hz: f64,
    pub cavitation_number: f64,
    pub envelope_modulation_index: f64,
    pub stage: CavitationStage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RovThrusterCavitationModel {
    pub schema_version: u16,
    pub vessel_tag: String,
    pub thrusters: Vec<RovThrusterSpec>,
    pub snapshots: Vec<Iso17208NoiseSnapshot>,
    pub assessments: Vec<CavitationAssessment>,
    pub checksum_fnv1a64: u64,
}
