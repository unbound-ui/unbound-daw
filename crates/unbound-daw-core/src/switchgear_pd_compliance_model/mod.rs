use std::fmt;

pub mod classifier;
pub mod compliance;
pub mod localization;
pub mod persistence;
pub mod templates;

#[cfg(test)]
mod tests;

pub use classifier::classify_prpd_features;
pub use compliance::{build_ledger_entry, evaluate_severity};
pub use localization::solve_tdoa_3d;
pub use persistence::{PdComplianceLedgerSnapshot, PersistedComplianceLedgerEnvelope};
pub use templates::built_in_compliance_templates;

pub const COMPLIANCE_SCHEMA_VERSION: u32 = 1;
pub const COMPLIANCE_EXTRA_FIELD_KEY: &str = "switchgear_pd_compliance_model_v1";
pub const COMPLIANCE_TEMPLATE_COUNT: usize = 12;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum PdSeverityLevel {
    Normal,
    Attention,
    Abnormal,
    Critical,
}

impl PdSeverityLevel {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常",
            Self::Attention => "注意",
            Self::Abnormal => "异常",
            Self::Critical => "严重",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum InspectionActionKind {
    RoutineMonitoring,
    ShortenCycleRetest,
    JointMultiMethodVerify,
    PlannedOutageMaintenance,
    EmergencyShutdown,
}

impl InspectionActionKind {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::RoutineMonitoring => "维持例行巡检监测",
            Self::ShortenCycleRetest => "缩短周期加强复测",
            Self::JointMultiMethodVerify => "开展多手段联合带电复核",
            Self::PlannedOutageMaintenance => "安排计划停电检修消缺",
            Self::EmergencyShutdown => "立即启动紧急停电处置",
        }
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum ComplianceDefectClass {
    InternalVoid,
    SurfaceCreeping,
    CoronaTip,
    FloatingPotential,
    FreeMetallicParticle,
}

impl ComplianceDefectClass {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::InternalVoid => "内部气隙放电",
            Self::SurfaceCreeping => "沿面爬电放电",
            Self::CoronaTip => "尖端电晕放电",
            Self::FloatingPotential => "悬浮电位放电",
            Self::FreeMetallicParticle => "自由金属微粒放电",
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PrpdFeatureVector {
    pub positive_peak_phase_deg: f32,
    pub negative_peak_phase_deg: f32,
    pub positive_negative_ratio: f32,
    pub phase_cluster_spread_deg: f32,
    pub charge_skewness: f32,
    pub charge_kurtosis: f32,
    pub repetition_rate_pps: f32,
    pub peak_apparent_charge_pc: f32,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PdClassificationResult {
    pub predicted_defect: ComplianceDefectClass,
    pub confidence_pct: f32,
    pub defect_scores: [f32; 5],
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TdoaAnchor {
    pub pos_m: [f32; 3],
    pub arrival_time_us: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct TdoaLocalizationResult {
    pub source_pos_m: [f32; 3],
    pub residual_rmse_m: f32,
    pub converged: bool,
    pub iterations: u16,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MaintenanceLedgerEntry {
    pub entry_id: u64,
    pub equipment_label_zh: String,
    pub bay_code_zh: String,
    pub severity: PdSeverityLevel,
    pub action: InspectionActionKind,
    pub defect_class: ComplianceDefectClass,
    pub peak_charge_pc: f32,
    pub max_delta_pc_per_day: f32,
    pub due_within_days: u16,
    pub conclusion_zh: String,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PdComplianceTemplate {
    pub template_id: u16,
    pub name_zh: String,
    pub standard_ref_zh: String,
    pub attention_pc: f32,
    pub abnormal_pc: f32,
    pub critical_pc: f32,
    pub attention_pps: f32,
    pub critical_pps: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdComplianceError {
    InsufficientAnchors(usize),
    NonFiniteFeature,
    InvalidThresholdOrder,
    DegenerateGeometry,
    UnsupportedSchemaVersion(u32),
    ChecksumMismatch { expected: u64, actual: u64 },
    InvalidJson(String),
}

impl fmt::Display for PdComplianceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InsufficientAnchors(count) => {
                write!(
                    f,
                    "三维声电定位传感器数量不足：当前仅提供{count}个，至少需要4个有效传感器"
                )
            }
            Self::NonFiniteFeature => {
                write!(f, "局部放电特征或评估参数包含非有限数值或非法负值")
            }
            Self::InvalidThresholdOrder => {
                write!(
                    f,
                    "合规评估模板阈值顺序无效，必须满足注意小于异常且异常小于严重"
                )
            }
            Self::DegenerateGeometry => {
                write!(
                    f,
                    "传感器空间阵列呈共面、共线或重合退化，无法稳定求解三维放电源位置"
                )
            }
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "不支持的局放合规台账数据版本号：{version}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "局放合规台账校验和不匹配，疑似数据被篡改（预期{expected}，实际{actual}）"
                )
            }
            Self::InvalidJson(detail) => {
                write!(f, "局放合规台账序列化数据解析失败：{detail}")
            }
        }
    }
}

impl std::error::Error for PdComplianceError {}
