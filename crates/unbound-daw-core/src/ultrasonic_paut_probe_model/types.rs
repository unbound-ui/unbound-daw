use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const ULTRASONIC_PAUT_EXTRA_KEY: &str = "ultrasonic_paut_probe_model_v1";
pub const ULTRASONIC_PAUT_SCHEMA_VERSION: u32 = 1;
pub const MAX_PAUT_ELEMENTS: usize = 64;
pub const MAX_SECTORIAL_BEAMS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WavePropagationMode {
    Longitudinal,
    ShearVertical,
    CreepingWave,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum ProbeArrayGeometry {
    LinearPhasedArray,
    DualLinearArray,
    CurvedArray,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MaterialAcousticSpec {
    pub material_id: String,
    pub material_name_zh: String,
    pub longitudinal_velocity_m_s: f64,
    pub shear_velocity_m_s: f64,
    pub attenuation_db_per_mm: f64,
    pub thickness_mm: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WedgeAcousticSpec {
    pub wedge_id: String,
    pub wedge_velocity_m_s: f64,
    pub nominal_angle_deg: f64,
    pub first_element_height_mm: f64,
    pub index_offset_mm: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PhasedArrayProbeSpec {
    pub probe_id: String,
    pub probe_name_zh: String,
    pub geometry: ProbeArrayGeometry,
    pub element_count: u16,
    pub active_aperture: u16,
    pub pitch_mm: f64,
    pub center_freq_mhz: f64,
    pub bandwidth_percent: f64,
    pub enabled_elements: BTreeSet<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SectorialScanPlan {
    pub start_angle_deg: f64,
    pub end_angle_deg: f64,
    pub angle_step_deg: f64,
    pub focus_depth_mm: f64,
    pub wave_mode: WavePropagationMode,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FocalLawBeam {
    pub beam_index: u16,
    pub refracted_angle_deg: f64,
    pub wedge_incident_angle_deg: f64,
    pub element_delays_ns: Vec<f64>,
    pub total_tof_offset_ns: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UltrasonicPautProbeModel {
    pub schema_version: u32,
    pub inspection_plan_name_zh: String,
    pub probe: PhasedArrayProbeSpec,
    pub wedge: WedgeAcousticSpec,
    pub material: MaterialAcousticSpec,
    pub scan_plan: SectorialScanPlan,
    pub calibration_notes_zh: BTreeMap<String, String>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum PautProbeModelError {
    #[error("探头晶片数量或激活孔径超出有效范围")]
    InvalidElementAperture,
    #[error("声速、厚度或晶片间距必须为正有限数值")]
    InvalidAcousticParameter,
    #[error("入射角超过临界角导致全反射无法形成折射波束")]
    CriticalAngleExceeded,
    #[error("扇形扫描角度起止范围或步进参数非法")]
    InvalidSectorialPlan,
    #[error("扇扫波束总数超过上限（最多 64 束）")]
    BeamCapacityExceeded,
    #[error("探头模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("探头模型编解码失败：{0}")]
    CodecFailed(String),
}

impl UltrasonicPautProbeModel {
    pub fn default_carbon_steel_5mhz_16e() -> Self {
        let mut enabled_elements = BTreeSet::new();
        for idx in 0..16_u16 {
            enabled_elements.insert(idx);
        }
        Self {
            schema_version: ULTRASONIC_PAUT_SCHEMA_VERSION,
            inspection_plan_name_zh: String::from("碳钢对接焊缝五兆赫十六晶片扇扫方案"),
            probe: PhasedArrayProbeSpec {
                probe_id: String::from("5L16-A10"),
                probe_name_zh: String::from("五兆赫十六阵元线性相控阵探头"),
                geometry: ProbeArrayGeometry::LinearPhasedArray,
                element_count: 16,
                active_aperture: 16,
                pitch_mm: 0.6,
                center_freq_mhz: 5.0,
                bandwidth_percent: 65.0,
                enabled_elements,
            },
            wedge: WedgeAcousticSpec {
                wedge_id: String::from("SA10-N55S"),
                wedge_velocity_m_s: 2337.0,
                nominal_angle_deg: 36.0,
                first_element_height_mm: 12.0,
                index_offset_mm: 24.5,
            },
            material: MaterialAcousticSpec {
                material_id: String::from("CARBON_STEEL_S355"),
                material_name_zh: String::from("低合金高强碳素钢"),
                longitudinal_velocity_m_s: 5920.0,
                shear_velocity_m_s: 3240.0,
                attenuation_db_per_mm: 0.04,
                thickness_mm: 25.0,
            },
            scan_plan: SectorialScanPlan {
                start_angle_deg: 40.0,
                end_angle_deg: 70.0,
                angle_step_deg: 1.0,
                focus_depth_mm: 25.0,
                wave_mode: WavePropagationMode::ShearVertical,
            },
            calibration_notes_zh: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), PautProbeModelError> {
        if self.probe.element_count == 0
            || usize::from(self.probe.element_count) > MAX_PAUT_ELEMENTS
            || self.probe.active_aperture == 0
            || self.probe.active_aperture > self.probe.element_count
        {
            return Err(PautProbeModelError::InvalidElementAperture);
        }
        if !self.probe.pitch_mm.is_finite()
            || self.probe.pitch_mm <= 0.0
            || !self.probe.center_freq_mhz.is_finite()
            || self.probe.center_freq_mhz <= 0.0
            || !self.probe.bandwidth_percent.is_finite()
            || self.probe.bandwidth_percent <= 0.0
            || !self.material.thickness_mm.is_finite()
            || self.material.thickness_mm <= 0.0
            || !self.material.longitudinal_velocity_m_s.is_finite()
            || self.material.longitudinal_velocity_m_s <= 0.0
            || !self.material.shear_velocity_m_s.is_finite()
            || self.material.shear_velocity_m_s <= 0.0
            || !self.material.attenuation_db_per_mm.is_finite()
            || self.material.attenuation_db_per_mm < 0.0
            || !self.wedge.wedge_velocity_m_s.is_finite()
            || self.wedge.wedge_velocity_m_s <= 0.0
            || !self.wedge.first_element_height_mm.is_finite()
            || self.wedge.first_element_height_mm < 0.0
            || !self.wedge.nominal_angle_deg.is_finite()
            || self.wedge.nominal_angle_deg <= -90.0
            || self.wedge.nominal_angle_deg >= 90.0
            || !self.wedge.index_offset_mm.is_finite()
        {
            return Err(PautProbeModelError::InvalidAcousticParameter);
        }
        if !self.scan_plan.start_angle_deg.is_finite()
            || !self.scan_plan.end_angle_deg.is_finite()
            || !self.scan_plan.angle_step_deg.is_finite()
            || !self.scan_plan.focus_depth_mm.is_finite()
            || self.scan_plan.angle_step_deg <= 0.0
            || self.scan_plan.focus_depth_mm <= 0.0
            || self.scan_plan.start_angle_deg >= self.scan_plan.end_angle_deg
            || self.scan_plan.start_angle_deg <= -90.0
            || self.scan_plan.end_angle_deg >= 90.0
        {
            return Err(PautProbeModelError::InvalidSectorialPlan);
        }
        let span = self.scan_plan.end_angle_deg - self.scan_plan.start_angle_deg;
        let steps_f = (span / self.scan_plan.angle_step_deg + 1.0e-9).floor();
        if !steps_f.is_finite() || steps_f < 0.0 {
            return Err(PautProbeModelError::InvalidSectorialPlan);
        }
        if steps_f + 1.0 > MAX_SECTORIAL_BEAMS as f64 {
            return Err(PautProbeModelError::BeamCapacityExceeded);
        }
        Ok(())
    }
}
