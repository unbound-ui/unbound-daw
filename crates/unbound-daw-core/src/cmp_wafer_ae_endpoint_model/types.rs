use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const EXTRA_FIELDS_KEY: &str = "cmp_wafer_ae_endpoint_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325_u64;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3_u64;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CmpLayerKind {
    CopperBulk,
    BarrierTaN,
    ShallowTrenchOxide,
    InterLayerDielectric,
    TungstenPlug,
}

impl CmpLayerKind {
    pub const fn as_code(self) -> u8 {
        match self {
            Self::CopperBulk => 1,
            Self::BarrierTaN => 2,
            Self::ShallowTrenchOxide => 3,
            Self::InterLayerDielectric => 4,
            Self::TungstenPlug => 5,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::CopperBulk => "铜体层",
            Self::BarrierTaN => "氮化钽阻挡层",
            Self::ShallowTrenchOxide => "浅沟槽隔离氧化层",
            Self::InterLayerDielectric => "层间介质层",
            Self::TungstenPlug => "钨塞层",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum EndpointState {
    RampUp,
    SteadyPolish,
    TransitionApproaching,
    EndpointReached,
    OverpolishWindow,
    Aborted,
}

impl EndpointState {
    pub const fn as_code(self) -> u8 {
        match self {
            Self::RampUp => 1,
            Self::SteadyPolish => 2,
            Self::TransitionApproaching => 3,
            Self::EndpointReached => 4,
            Self::OverpolishWindow => 5,
            Self::Aborted => 6,
        }
    }

    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::RampUp => "升速预热",
            Self::SteadyPolish => "稳态抛光",
            Self::TransitionApproaching => "临近端点",
            Self::EndpointReached => "已达端点",
            Self::OverpolishWindow => "过抛窗口",
            Self::Aborted => "异常中止",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct CmpAeFeatureFrame {
    pub timestamp_ms: u64,
    pub platen_rpm: f32,
    pub downforce_psi: f32,
    pub ae_rms_norm: f32,
    pub hf_lf_band_ratio: f32,
    pub spectral_centroid_khz: f32,
    pub kurtosis: f32,
    pub scratch_burst_count: u16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CmpEndpointAssessment {
    pub layer: CmpLayerKind,
    pub state: EndpointState,
    pub endpoint_confidence_pct: f32,
    pub overpolish_elapsed_ms: u64,
    pub scratch_risk_score: f32,
    pub pad_wear_index: f32,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Clone, Debug, Error, PartialEq, Eq)]
pub enum CmpModelError {
    #[error("声发射特征帧序列不能为空")]
    EmptyFrames,
    #[error("过抛时间上限必须大于零")]
    InvalidOverpolishLimit,
    #[error("帧序号 {index} 的抛光盘转速无效")]
    InvalidPlatenRpm { index: usize },
    #[error("帧序号 {index} 的下压力必须为正有限数值")]
    InvalidDownforce { index: usize },
    #[error("帧序号 {index} 的声发射均方根归一化值无效")]
    InvalidAeRms { index: usize },
    #[error("帧序号 {index} 的高频低频能量比无效")]
    InvalidBandRatio { index: usize },
    #[error("帧序号 {index} 的频谱质心频率无效")]
    InvalidSpectralCentroid { index: usize },
    #[error("帧序号 {index} 的峭度数值无效")]
    InvalidKurtosis { index: usize },
    #[error("帧序号 {index} 的时间戳未单调递增")]
    NonMonotonicTimestamp { index: usize },
    #[error("评估结果中存在非有限浮点字段")]
    NonFiniteAssessmentField,
    #[error("评估结果摘要校验失败，预期 {expected:#018x}，实际 {actual:#018x}")]
    FingerprintMismatch { expected: u64, actual: u64 },
    #[error("扩展字段编码失败：{detail}")]
    EncodeFailed { detail: String },
    #[error("扩展字段解码失败：{detail}")]
    DecodeFailed { detail: String },
}
