use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const LPBF_MELTPOOL_EXTRA_FIELD_KEY: &str = "lpbf_meltpool_acoustic_model_v1";
pub const MAX_SCAN_TRACKS_PER_LAYER: usize = 256;
pub const MIN_SUPPORTED_SAMPLE_RATE_HZ: u32 = 96_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum LpbfAlloyKind {
    Ti6Al4V,
    Inconel718,
    AlSi10Mg,
    Stainless316L,
    CobaltChrome,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum MeltPoolRegime {
    ConductionNominal,
    TransitionOptimal,
    KeyholePorosityRisk,
    LackOfFusionRisk,
    BallingInstability,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum RecoaterContactSeverity {
    Clear,
    PowderShortageDrag,
    MinorPartWarpBrush,
    SevereBladeCollision,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LpbfProcessWindow {
    pub alloy: LpbfAlloyKind,
    pub laser_power_watts: f32,
    pub scan_speed_mm_per_sec: f32,
    pub hatch_spacing_mm: f32,
    pub layer_thickness_mm: f32,
    pub nominal_ved_j_per_mm3: f32,
    pub keyhole_ved_upper_j_per_mm3: f32,
    pub lof_ved_lower_j_per_mm3: f32,
    pub oxygen_ppm_limit: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticChannelCalibration {
    pub airborne_mic_sensitivity_mv_per_pa: f32,
    pub substrate_ae_gain_db: f32,
    pub sample_rate_hz: u32,
    pub argon_flow_velocity_m_per_sec: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MeltPoolAcousticTelemetry {
    pub layer_index: u32,
    pub track_index: u16,
    pub airborne_ultrasound_db: f32,
    pub substrate_ae_rms_mv: f32,
    pub keyhole_band_ratio: f32,
    pub spatter_burst_rate_hz: f32,
    pub recoater_impact_peak_g: f32,
    pub estimated_regime: MeltPoolRegime,
    pub recoater_severity: RecoaterContactSeverity,
    pub porosity_probability: f32,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum LpbfModelError {
    #[error("激光功率、扫描速度、扫描间距与铺粉层厚必须均为正有限值")]
    InvalidProcessParameter,
    #[error("体能量密度下限必须严格小于标称值且小于匙孔上限")]
    InvalidVedBounds,
    #[error("采样率过低，无法覆盖空传超声与基板声发射频带")]
    UnsupportedSampleRate,
    #[error("单层扫描道数超过允许上限")]
    TrackCapacityExceeded,
    #[error("扩展字段序列化或反序列化失败")]
    ExtraFieldCodecFailed,
    #[error("模型摘要校验不匹配，数据可能已损坏")]
    DigestMismatch,
}

pub fn compute_volumetric_energy_density(
    laser_power_watts: f32,
    scan_speed_mm_per_sec: f32,
    hatch_spacing_mm: f32,
    layer_thickness_mm: f32,
) -> Result<f32, LpbfModelError> {
    if !is_positive_finite(laser_power_watts)
        || !is_positive_finite(scan_speed_mm_per_sec)
        || !is_positive_finite(hatch_spacing_mm)
        || !is_positive_finite(layer_thickness_mm)
    {
        return Err(LpbfModelError::InvalidProcessParameter);
    }

    let power = f64::from(laser_power_watts);
    let denominator = f64::from(scan_speed_mm_per_sec)
        * f64::from(hatch_spacing_mm)
        * f64::from(layer_thickness_mm);
    if !denominator.is_finite() || denominator <= 0.0 {
        return Err(LpbfModelError::InvalidProcessParameter);
    }

    let ved = power / denominator;
    if !ved.is_finite() || ved <= 0.0 {
        return Err(LpbfModelError::InvalidProcessParameter);
    }
    let ved_f32 = ved as f32;
    if !is_positive_finite(ved_f32) {
        return Err(LpbfModelError::InvalidProcessParameter);
    }
    Ok(ved_f32)
}

pub fn validate_process_window(window: &LpbfProcessWindow) -> Result<f32, LpbfModelError> {
    let ved = compute_volumetric_energy_density(
        window.laser_power_watts,
        window.scan_speed_mm_per_sec,
        window.hatch_spacing_mm,
        window.layer_thickness_mm,
    )?;

    if !is_positive_finite(window.lof_ved_lower_j_per_mm3)
        || !is_positive_finite(window.nominal_ved_j_per_mm3)
        || !is_positive_finite(window.keyhole_ved_upper_j_per_mm3)
        || !(window.lof_ved_lower_j_per_mm3 < window.nominal_ved_j_per_mm3
            && window.nominal_ved_j_per_mm3 < window.keyhole_ved_upper_j_per_mm3)
    {
        return Err(LpbfModelError::InvalidVedBounds);
    }

    Ok(ved)
}

pub fn validate_calibration(
    calibration: &AcousticChannelCalibration,
) -> Result<(), LpbfModelError> {
    if calibration.sample_rate_hz < MIN_SUPPORTED_SAMPLE_RATE_HZ {
        return Err(LpbfModelError::UnsupportedSampleRate);
    }
    if !is_positive_finite(calibration.airborne_mic_sensitivity_mv_per_pa)
        || !calibration.substrate_ae_gain_db.is_finite()
        || !calibration.argon_flow_velocity_m_per_sec.is_finite()
        || calibration.argon_flow_velocity_m_per_sec < 0.0
    {
        return Err(LpbfModelError::InvalidProcessParameter);
    }
    Ok(())
}

pub fn validate_telemetry(telemetry: &MeltPoolAcousticTelemetry) -> Result<(), LpbfModelError> {
    if !telemetry.airborne_ultrasound_db.is_finite()
        || !is_non_negative_finite(telemetry.substrate_ae_rms_mv)
        || !is_non_negative_finite(telemetry.keyhole_band_ratio)
        || !is_non_negative_finite(telemetry.spatter_burst_rate_hz)
        || !is_non_negative_finite(telemetry.recoater_impact_peak_g)
        || !telemetry.porosity_probability.is_finite()
        || telemetry.porosity_probability < 0.0
        || telemetry.porosity_probability > 1.0
    {
        return Err(LpbfModelError::InvalidProcessParameter);
    }
    Ok(())
}

pub fn default_process_window(alloy: LpbfAlloyKind) -> LpbfProcessWindow {
    match alloy {
        LpbfAlloyKind::Ti6Al4V => LpbfProcessWindow {
            alloy,
            laser_power_watts: 280.0,
            scan_speed_mm_per_sec: 1200.0,
            hatch_spacing_mm: 0.12,
            layer_thickness_mm: 0.03,
            nominal_ved_j_per_mm3: 64.8,
            keyhole_ved_upper_j_per_mm3: 85.0,
            lof_ved_lower_j_per_mm3: 42.0,
            oxygen_ppm_limit: 500,
        },
        LpbfAlloyKind::Inconel718 => LpbfProcessWindow {
            alloy,
            laser_power_watts: 285.0,
            scan_speed_mm_per_sec: 960.0,
            hatch_spacing_mm: 0.11,
            layer_thickness_mm: 0.04,
            nominal_ved_j_per_mm3: 67.5,
            keyhole_ved_upper_j_per_mm3: 92.0,
            lof_ved_lower_j_per_mm3: 45.0,
            oxygen_ppm_limit: 800,
        },
        LpbfAlloyKind::AlSi10Mg => LpbfProcessWindow {
            alloy,
            laser_power_watts: 370.0,
            scan_speed_mm_per_sec: 1300.0,
            hatch_spacing_mm: 0.19,
            layer_thickness_mm: 0.03,
            nominal_ved_j_per_mm3: 49.9,
            keyhole_ved_upper_j_per_mm3: 70.0,
            lof_ved_lower_j_per_mm3: 32.0,
            oxygen_ppm_limit: 1000,
        },
        LpbfAlloyKind::Stainless316L => LpbfProcessWindow {
            alloy,
            laser_power_watts: 195.0,
            scan_speed_mm_per_sec: 1080.0,
            hatch_spacing_mm: 0.09,
            layer_thickness_mm: 0.02,
            nominal_ved_j_per_mm3: 100.3,
            keyhole_ved_upper_j_per_mm3: 125.0,
            lof_ved_lower_j_per_mm3: 65.0,
            oxygen_ppm_limit: 1000,
        },
        LpbfAlloyKind::CobaltChrome => LpbfProcessWindow {
            alloy,
            laser_power_watts: 200.0,
            scan_speed_mm_per_sec: 800.0,
            hatch_spacing_mm: 0.08,
            layer_thickness_mm: 0.03,
            nominal_ved_j_per_mm3: 104.2,
            keyhole_ved_upper_j_per_mm3: 130.0,
            lof_ved_lower_j_per_mm3: 70.0,
            oxygen_ppm_limit: 900,
        },
    }
}

fn is_positive_finite(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

fn is_non_negative_finite(value: f32) -> bool {
    value.is_finite() && value >= 0.0
}
