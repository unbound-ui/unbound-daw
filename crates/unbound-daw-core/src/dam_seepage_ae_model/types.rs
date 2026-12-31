use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const DAM_SEEPAGE_AE_EXTRA_KEY: &str = "dam_seepage_ae_model_v1";
pub const DAM_SEEPAGE_AE_SCHEMA_VERSION: u32 = 1;
pub const MAX_DAM_SENSORS: usize = 64;
pub const MAX_AE_EVENTS: usize = 512;
pub const DEFAULT_CONCRETE_P_WAVE_MPS: f64 = 4000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum DamZoneKind {
    ConcreteGravityCore,
    ArchDamAbutment,
    SpillwayApron,
    FoundationCutOffWall,
    DrainageGallery,
}

impl DamZoneKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ConcreteGravityCore => "混凝土重力坝芯部",
            Self::ArchDamAbutment => "拱坝坝肩岩体",
            Self::SpillwayApron => "溢洪道消力池护坦",
            Self::FoundationCutOffWall => "坝基防渗墙",
            Self::DrainageGallery => "坝体排水廊道",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum CrackModeKind {
    TensileModeI,
    ShearModeII,
    MixedTransition,
    SeepagePipingTurbulence,
}

impl CrackModeKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::TensileModeI => "Ⅰ型拉伸开裂",
            Self::ShearModeII => "Ⅱ型剪切滑移",
            Self::MixedTransition => "拉剪复合过渡",
            Self::SeepagePipingTurbulence => "渗漏管涌湍流声发射",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DamAcousticSensor {
    pub sensor_id: u16,
    pub label_zh: String,
    pub zone: DamZoneKind,
    pub east_m: f64,
    pub north_m: f64,
    pub elevation_m: f64,
    pub sample_rate_hz: u32,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeepageAcousticReading {
    pub sensor_id: u16,
    pub seepage_band_db: f64,
    pub hydraulic_gradient: f64,
    pub estimated_flow_l_s: f64,
    pub piping_risk_index: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DamMicroseismicEvent {
    pub event_id: u64,
    pub east_m: f64,
    pub north_m: f64,
    pub elevation_m: f64,
    pub rise_time_us: f64,
    pub peak_amplitude_db: f64,
    pub average_freq_khz: f64,
    pub b_value_estimate: f64,
    pub crack_mode: CrackModeKind,
    pub rms_residual_s: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DamSeepageAeModel {
    pub schema_version: u32,
    pub dam_name_zh: String,
    pub reservoir_level_m: f64,
    pub p_wave_velocity_mps: f64,
    pub sensors: BTreeMap<u16, DamAcousticSensor>,
    pub seepage_readings: Vec<SeepageAcousticReading>,
    pub events: Vec<DamMicroseismicEvent>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum DamSeepageModelError {
    #[error("大坝名称不能为空")]
    EmptyDamName,
    #[error("监测传感器数量超出上限（最多 64 路）")]
    SensorCapacityExceeded,
    #[error("微震声发射事件数量超出上限（最多 512 条）")]
    EventCapacityExceeded,
    #[error("传感器坐标或物理参数包含非法数值")]
    InvalidPhysicalParameter,
    #[error("大坝渗漏声发射模型校验和不匹配")]
    ChecksumMismatch,
    #[error("大坝渗漏声发射模型编解码失败：{0}")]
    CodecFailed(String),
}

impl DamSeepageAeModel {
    pub fn new(
        dam_name_zh: impl Into<String>,
        reservoir_level_m: f64,
    ) -> Result<Self, DamSeepageModelError> {
        let name = dam_name_zh.into();
        if name.trim().is_empty() {
            return Err(DamSeepageModelError::EmptyDamName);
        }
        if !reservoir_level_m.is_finite() {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
        Ok(Self {
            schema_version: DAM_SEEPAGE_AE_SCHEMA_VERSION,
            dam_name_zh: name,
            reservoir_level_m,
            p_wave_velocity_mps: DEFAULT_CONCRETE_P_WAVE_MPS,
            sensors: BTreeMap::new(),
            seepage_readings: Vec::new(),
            events: Vec::new(),
            checksum_fnv1a_64: 0,
        })
    }

    pub fn add_sensor(&mut self, sensor: DamAcousticSensor) -> Result<(), DamSeepageModelError> {
        if sensor.label_zh.trim().is_empty()
            || !sensor.east_m.is_finite()
            || !sensor.north_m.is_finite()
            || !sensor.elevation_m.is_finite()
            || sensor.sample_rate_hz == 0
        {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
        if !self.sensors.contains_key(&sensor.sensor_id) && self.sensors.len() >= MAX_DAM_SENSORS {
            return Err(DamSeepageModelError::SensorCapacityExceeded);
        }
        self.sensors.insert(sensor.sensor_id, sensor);
        Ok(())
    }

    pub fn push_seepage_reading(
        &mut self,
        reading: SeepageAcousticReading,
    ) -> Result<(), DamSeepageModelError> {
        if !reading.seepage_band_db.is_finite()
            || !reading.hydraulic_gradient.is_finite()
            || reading.hydraulic_gradient < 0.0
            || !reading.estimated_flow_l_s.is_finite()
            || reading.estimated_flow_l_s < 0.0
            || !reading.piping_risk_index.is_finite()
            || !(0.0..=1.0).contains(&reading.piping_risk_index)
        {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
        self.seepage_readings.push(reading);
        Ok(())
    }

    pub fn push_event(&mut self, event: DamMicroseismicEvent) -> Result<(), DamSeepageModelError> {
        if self.events.len() >= MAX_AE_EVENTS {
            return Err(DamSeepageModelError::EventCapacityExceeded);
        }
        if !event.east_m.is_finite()
            || !event.north_m.is_finite()
            || !event.elevation_m.is_finite()
            || !event.rise_time_us.is_finite()
            || event.rise_time_us < 0.0
            || !event.peak_amplitude_db.is_finite()
            || !event.average_freq_khz.is_finite()
            || event.average_freq_khz < 0.0
            || !event.b_value_estimate.is_finite()
            || event.b_value_estimate < 0.0
            || !event.rms_residual_s.is_finite()
            || event.rms_residual_s < 0.0
        {
            return Err(DamSeepageModelError::InvalidPhysicalParameter);
        }
        self.events.push(event);
        Ok(())
    }
}
