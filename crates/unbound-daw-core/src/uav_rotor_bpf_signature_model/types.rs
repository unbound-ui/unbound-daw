use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const UAV_SIGNATURE_EXTRA_KEY: &str = "uav_rotor_bpf_signature_model_v1";
pub const UAV_SIGNATURE_SCHEMA_VERSION: u32 = 1;
pub const MAX_UAV_PROFILES: usize = 64;
pub const MAX_ARRAY_NODES: usize = 32;
pub const MAX_BPF_HARMONICS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RotorAirframeClass {
    MicroQuad,
    ConsumerQuad,
    HeavyHexacopter,
    OctocopterPayload,
    TiltRotorVtol,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ArrayTopologyKind {
    DualBaselinePair,
    UniformCircular4,
    UniformCircular8,
    DualTierVolumetric,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UavRotorProfile {
    pub profile_id: u16,
    pub display_name_zh: String,
    pub airframe: RotorAirframeClass,
    pub rotor_count: u8,
    pub blades_per_rotor: u8,
    pub hover_rpm_min: f64,
    pub hover_rpm_max: f64,
    pub harmonic_count: u8,
    pub source_spl_1m_db: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticSensorArrayNode {
    pub node_id: u16,
    pub site_label_zh: String,
    pub topology: ArrayTopologyKind,
    pub baseline_m: f64,
    pub sample_rate_hz: u32,
    pub ambient_temp_c: f64,
    pub noise_floor_db: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BpfHarmonicSignature {
    pub profile_id: u16,
    pub fundamental_bpf_hz: f64,
    pub harmonic_freqs_hz: Vec<f64>,
    pub speed_of_sound_m_s: f64,
    pub max_detection_range_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DoaAzimuthEstimate {
    pub azimuth_deg: f64,
    pub tdoa_s: f64,
    pub normalized_sin_theta: f64,
    pub clamped: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UavRotorBpfSignatureModel {
    pub schema_version: u32,
    pub zone_code: String,
    pub zone_name_zh: String,
    pub profiles: BTreeMap<u16, UavRotorProfile>,
    pub array_nodes: BTreeMap<u16, AcousticSensorArrayNode>,
    pub active_node_ids: BTreeSet<u16>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum UavSignatureModelError {
    #[error("低空防区编号不能为空")]
    EmptyZoneCode,
    #[error("旋翼机型特征参数非法：转速、桨叶数或声源级超出有效范围")]
    InvalidRotorProfile,
    #[error("无人机声学特征库数量超出上限（最多 64 型）")]
    ProfileCapacityExceeded,
    #[error("声学阵列节点数量超出上限（最多 32 处）")]
    ArrayNodeCapacityExceeded,
    #[error("声学阵列基线孔径、采样率或气温参数非法")]
    InvalidArrayNode,
    #[error("到达时间差或方位角解算参数非法")]
    InvalidDoaObservation,
    #[error("旋翼声学特征模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("旋翼声学特征模型编解码失败：{0}")]
    CodecFailed(String),
}
