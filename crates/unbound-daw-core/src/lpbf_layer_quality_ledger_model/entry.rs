use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const LPBF_LEDGER_EXTRA_FIELD_KEY: &str = "lpbf_layer_quality_ledger_model_v1";
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;
pub const MAX_LEDGER_LAYERS: usize = 4096;
pub const LPBF_LEDGER_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LayerDisposition {
    PassNominal,
    HoldForCtInspection,
    AutoPausedRecoaterFault,
    ScrapLayerExceeded,
}

impl LayerDisposition {
    pub fn chain_code(self) -> u8 {
        match self {
            Self::PassNominal => 1,
            Self::HoldForCtInspection => 2,
            Self::AutoPausedRecoaterFault => 3,
            Self::ScrapLayerExceeded => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum DefectEventCategory {
    KeyholePorosityCluster,
    LackOfFusionZone,
    ExcessiveSpatterPlume,
    RecoaterBladeImpact,
    ArgonShieldDrop,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerDefectIncident {
    pub incident_seq: u32,
    pub layer_index: u32,
    pub category: DefectEventCategory,
    pub severity_score_0_to_100: u8,
    pub x_mm: f32,
    pub y_mm: f32,
    pub peak_keyhole_ratio: f32,
    pub spatter_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LayerQualityRecord {
    pub layer_index: u32,
    pub layer_height_mm: f32,
    pub estimated_density_pct: f32,
    pub keyhole_porosity_count: u32,
    pub lof_event_count: u32,
    pub spatter_burst_count: u32,
    pub recoater_alert_count: u32,
    pub disposition: LayerDisposition,
    pub prev_chain_hash: u64,
    pub record_chain_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildQualitySummary {
    pub total_layers_recorded: u32,
    pub pass_layers: u32,
    pub hold_layers: u32,
    pub paused_or_scrap_layers: u32,
    pub mean_estimated_density_pct: f32,
    pub min_estimated_density_pct: f32,
    pub overall_release_approved: bool,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LpbfLedgerError {
    #[error("层号必须严格递增且不可重复写入")]
    NonMonotonicLayerIndex,
    #[error("层致密度估计值必须在零到一百之间")]
    InvalidDensityRange,
    #[error("台账层数超过允许上限")]
    LedgerCapacityExceeded,
    #[error("防篡改哈希链校验失败，检测到历史层记录被修改")]
    ChainIntegrityBroken,
    #[error("台账扩展字段编解码失败")]
    ExtraFieldCodecFailed,
}

pub fn validate_density_pct(estimated_density_pct: f32) -> Result<(), LpbfLedgerError> {
    if estimated_density_pct.is_finite() && (0.0..=100.0).contains(&estimated_density_pct) {
        Ok(())
    } else {
        Err(LpbfLedgerError::InvalidDensityRange)
    }
}

pub fn classify_layer_disposition(
    estimated_density_pct: f32,
    density_pass_threshold_pct: f32,
    keyhole_porosity_count: u32,
    lof_event_count: u32,
    spatter_burst_count: u32,
    recoater_alert_count: u32,
) -> LayerDisposition {
    if estimated_density_pct < density_pass_threshold_pct - 2.0 {
        LayerDisposition::ScrapLayerExceeded
    } else if recoater_alert_count > 0 {
        LayerDisposition::AutoPausedRecoaterFault
    } else if estimated_density_pct < density_pass_threshold_pct
        || keyhole_porosity_count > 0
        || lof_event_count > 0
        || spatter_burst_count >= 5
    {
        LayerDisposition::HoldForCtInspection
    } else {
        LayerDisposition::PassNominal
    }
}
