use super::convected_delay::ideal_air_sound_speed_m_s;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const AERO_ARRAY_MODEL_EXTRA_KEY: &str = "aero_windtunnel_array_model_v1";
pub const AERO_ARRAY_SCHEMA_VERSION: u32 = 1;
pub const MAX_AERO_MIC_CHANNELS: usize = 64;
pub const MAX_SCAN_GRID_POINTS: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum MicArrayTopology {
    UnderbrinkLogSpiral,
    DoughertySpiral,
    ConcentricRing,
    CrossArray,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TunnelSectionKind {
    OpenJetAnechoic,
    ClosedHardWall,
    SlottedWall,
    OutdoorFlyoverPad,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AeroMicElement {
    pub channel_id: u16,
    pub pos_x_m: f64,
    pub pos_y_m: f64,
    pub pos_z_m: f64,
    pub sensitivity_mv_per_pa: f64,
    pub shading_weight: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct WindTunnelFlowCondition {
    pub section_kind: TunnelSectionKind,
    pub mach_number: f64,
    pub ambient_temp_k: f64,
    pub static_pressure_pa: f64,
    pub shear_layer_z_m: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticScanPoint {
    pub point_id: u16,
    pub target_x_m: f64,
    pub target_y_m: f64,
    pub target_z_m: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConvectedSteeringResult {
    pub point_id: u16,
    pub sound_speed_m_s: f64,
    pub beta_squared: f64,
    pub channel_delays_s: BTreeMap<u16, f64>,
    pub propagation_atten_factors: BTreeMap<u16, f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AeroWindtunnelArrayModel {
    pub schema_version: u32,
    pub campaign_name_zh: String,
    pub topology: MicArrayTopology,
    pub flow: WindTunnelFlowCondition,
    pub elements: BTreeMap<u16, AeroMicElement>,
    pub disabled_channels: BTreeSet<u16>,
    pub scan_points: Vec<AcousticScanPoint>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum AeroArrayModelError {
    #[error("试验方案名称不能为空")]
    EmptyCampaignName,
    #[error("传声器阵元数量超出上限（最多 64 通道）")]
    MicCapacityExceeded,
    #[error("有效启用传声器数量不足，至少需要 4 通道")]
    InsufficientActiveMics,
    #[error("来流马赫数必须位于 0.0 至 0.85 之间且为有限数值")]
    InvalidMachNumber,
    #[error("环境温度、气压或阵元坐标包含非法数值")]
    InvalidFlowOrGeometry,
    #[error("扫描网格点数量超出上限（最多 256 点）")]
    ScanGridCapacityExceeded,
    #[error("阵列模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("阵列模型编解码失败：{0}")]
    CodecFailed(String),
}

impl AeroWindtunnelArrayModel {
    pub fn default_underbrink_16ch() -> Self {
        let mut elements = BTreeMap::new();
        for idx in 0..16_u16 {
            let angle = f64::from(idx) * core::f64::consts::TAU / 16.0;
            let radius = 0.25 + 0.05 * f64::from(idx % 4);
            let pos_x_m = (radius * angle.cos() * 1.0e6).round() / 1.0e6 + 0.0;
            let pos_y_m = (radius * angle.sin() * 1.0e6).round() / 1.0e6 + 0.0;
            elements.insert(
                idx,
                AeroMicElement {
                    channel_id: idx,
                    pos_x_m,
                    pos_y_m,
                    pos_z_m: 0.0,
                    sensitivity_mv_per_pa: 12.5,
                    shading_weight: 1.0 / 16.0,
                    enabled: true,
                },
            );
        }
        Self {
            schema_version: AERO_ARRAY_SCHEMA_VERSION,
            campaign_name_zh: String::from("低速开口风洞十六通道对数螺旋阵试验方案"),
            topology: MicArrayTopology::UnderbrinkLogSpiral,
            flow: WindTunnelFlowCondition {
                section_kind: TunnelSectionKind::OpenJetAnechoic,
                mach_number: 0.20,
                ambient_temp_k: 293.15,
                static_pressure_pa: 101_325.0,
                shear_layer_z_m: 1.2,
            },
            elements,
            disabled_channels: BTreeSet::new(),
            scan_points: Vec::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), AeroArrayModelError> {
        if self.campaign_name_zh.trim().is_empty() {
            return Err(AeroArrayModelError::EmptyCampaignName);
        }
        if self.elements.len() > MAX_AERO_MIC_CHANNELS {
            return Err(AeroArrayModelError::MicCapacityExceeded);
        }
        if self.scan_points.len() > MAX_SCAN_GRID_POINTS {
            return Err(AeroArrayModelError::ScanGridCapacityExceeded);
        }
        if !self.flow.mach_number.is_finite() || !(0.0..0.85).contains(&self.flow.mach_number) {
            return Err(AeroArrayModelError::InvalidMachNumber);
        }
        let _ = ideal_air_sound_speed_m_s(self.flow.ambient_temp_k)?;
        if !self.flow.static_pressure_pa.is_finite()
            || self.flow.static_pressure_pa <= 0.0
            || !self.flow.shear_layer_z_m.is_finite()
        {
            return Err(AeroArrayModelError::InvalidFlowOrGeometry);
        }
        for mic in self.elements.values() {
            if !mic.pos_x_m.is_finite()
                || !mic.pos_y_m.is_finite()
                || !mic.pos_z_m.is_finite()
                || !mic.sensitivity_mv_per_pa.is_finite()
                || mic.sensitivity_mv_per_pa <= 0.0
                || !mic.shading_weight.is_finite()
                || mic.shading_weight < 0.0
            {
                return Err(AeroArrayModelError::InvalidFlowOrGeometry);
            }
        }
        for point in &self.scan_points {
            if !point.target_x_m.is_finite()
                || !point.target_y_m.is_finite()
                || !point.target_z_m.is_finite()
            {
                return Err(AeroArrayModelError::InvalidFlowOrGeometry);
            }
        }
        let active_count = self
            .elements
            .iter()
            .filter(|(id, mic)| mic.enabled && !self.disabled_channels.contains(id))
            .count();
        if active_count < 4 {
            return Err(AeroArrayModelError::InsufficientActiveMics);
        }
        Ok(())
    }
}
