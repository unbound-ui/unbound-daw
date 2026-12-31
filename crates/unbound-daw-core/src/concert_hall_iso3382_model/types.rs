use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

pub const CONCERT_HALL_ISO3382_SCHEMA_KEY: &str = "concert_hall_iso3382_model_v1";
pub const CONCERT_HALL_ISO3382_SCHEMA_VERSION: u32 = 1;
pub const OCTAVE_BAND_COUNT: usize = 6;
pub const OCTAVE_CENTER_FREQS_HZ: [f64; OCTAVE_BAND_COUNT] =
    [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];
pub const SPEED_OF_SOUND_MPS: f64 = 343.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum HallUsageClass {
    SymphonyHall,
    OperaHouse,
    ChamberMusicHall,
    LectureAuditorium,
    MultiPurposeTheater,
    OpenPlanOffice,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum RoomModeKind {
    Axial,
    Tangential,
    Oblique,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HallGeometry {
    pub hall_name: String,
    pub usage: HallUsageClass,
    pub length_m: f64,
    pub width_m: f64,
    pub height_m: f64,
    pub volume_m3: f64,
    pub surface_area_m2: f64,
    pub seat_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OctaveBandIso3382Metrics {
    pub edt_s: [f64; OCTAVE_BAND_COUNT],
    pub t20_s: [f64; OCTAVE_BAND_COUNT],
    pub t30_s: [f64; OCTAVE_BAND_COUNT],
    pub c80_db: [f64; OCTAVE_BAND_COUNT],
    pub d50_ratio: [f64; OCTAVE_BAND_COUNT],
    pub ts_ms: [f64; OCTAVE_BAND_COUNT],
    pub strength_g_db: [f64; OCTAVE_BAND_COUNT],
    pub lateral_lf80: [f64; OCTAVE_BAND_COUNT],
    pub inr_db: [f64; OCTAVE_BAND_COUNT],
    pub regression_r2: [f64; OCTAVE_BAND_COUNT],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HallMeasurementPoint {
    pub point_id: u32,
    pub zone_label: String,
    pub source_index: u8,
    pub position_m: [f64; 3],
    pub metrics: OctaveBandIso3382Metrics,
    pub indirect_sti: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomEigenMode {
    pub nx: u8,
    pub ny: u8,
    pub nz: u8,
    pub freq_hz: f64,
    pub kind: RoomModeKind,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModalFieldSummary {
    pub schroeder_freq_hz: f64,
    pub lowest_axial_hz: f64,
    pub modes: Vec<RoomEigenMode>,
    pub degenerate_cluster_count: usize,
    pub bonello_monotonic: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HallSpatialSummary {
    pub mid_t30_s: f64,
    pub mid_edt_s: f64,
    pub mid_c80_db: f64,
    pub mid_d50_ratio: f64,
    pub bass_ratio: f64,
    pub treble_ratio: f64,
    pub mean_sti: f64,
    pub spatial_t30_std_s: f64,
    pub invalid_inr_points: BTreeSet<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConcertHallIso3382Model {
    pub schema_version: u32,
    pub geometry: HallGeometry,
    pub points: BTreeMap<u32, HallMeasurementPoint>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HallModelError {
    InvalidGeometry(String),
    DuplicatePointId(u32),
    PointNotFound(u32),
    NonFiniteMetric { point_id: u32, field_name: String },
    OutOfRangeMetric { point_id: u32, field_name: String },
    ChecksumMismatch { expected: u64, actual: u64 },
    CodecFailed(String),
}

impl std::fmt::Display for HallModelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidGeometry(msg) => write!(f, "厅堂几何尺寸参数无效：{}", msg),
            Self::DuplicatePointId(id) => write!(f, "声学测点编号 {} 重复注册", id),
            Self::PointNotFound(id) => write!(f, "未找到编号为 {} 的声学测点", id),
            Self::NonFiniteMetric {
                point_id,
                field_name,
            } => {
                write!(f, "测点 {} 的指标 {} 包含非有限数值", point_id, field_name)
            }
            Self::OutOfRangeMetric {
                point_id,
                field_name,
            } => {
                write!(
                    f,
                    "测点 {} 的指标 {} 超出物理有效范围",
                    point_id, field_name
                )
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "建筑声学测量模型校验和不一致：期望 {:#018x}，实际 {:#018x}",
                    expected, actual
                )
            }
            Self::CodecFailed(msg) => write!(f, "建筑声学测量模型编解码失败：{}", msg),
        }
    }
}

impl std::error::Error for HallModelError {}

fn validate_band_array(
    point_id: u32,
    field_name: &str,
    values: &[f64; OCTAVE_BAND_COUNT],
    min_val: f64,
    max_val: f64,
    strictly_positive_min: bool,
) -> Result<(), HallModelError> {
    for &value in values {
        if !value.is_finite() {
            return Err(HallModelError::NonFiniteMetric {
                point_id,
                field_name: field_name.to_string(),
            });
        }
        let below_min = if strictly_positive_min {
            value <= min_val
        } else {
            value < min_val
        };
        if below_min || value > max_val {
            return Err(HallModelError::OutOfRangeMetric {
                point_id,
                field_name: field_name.to_string(),
            });
        }
    }
    Ok(())
}

impl HallGeometry {
    pub fn validate(&self) -> Result<(), HallModelError> {
        if self.hall_name.trim().is_empty() {
            return Err(HallModelError::InvalidGeometry(
                "厅堂名称不能为空".to_string(),
            ));
        }
        if !self.length_m.is_finite() || self.length_m <= 0.0 {
            return Err(HallModelError::InvalidGeometry(
                "厅堂长度必须为正有限数值".to_string(),
            ));
        }
        if !self.width_m.is_finite() || self.width_m <= 0.0 {
            return Err(HallModelError::InvalidGeometry(
                "厅堂宽度必须为正有限数值".to_string(),
            ));
        }
        if !self.height_m.is_finite() || self.height_m <= 0.0 {
            return Err(HallModelError::InvalidGeometry(
                "厅堂高度必须为正有限数值".to_string(),
            ));
        }
        if !self.volume_m3.is_finite() || self.volume_m3 <= 0.0 {
            return Err(HallModelError::InvalidGeometry(
                "厅堂体积必须为正有限数值".to_string(),
            ));
        }
        if !self.surface_area_m2.is_finite() || self.surface_area_m2 <= 0.0 {
            return Err(HallModelError::InvalidGeometry(
                "厅堂总表面积必须为正有限数值".to_string(),
            ));
        }
        Ok(())
    }
}

impl OctaveBandIso3382Metrics {
    pub fn validate(&self, point_id: u32) -> Result<(), HallModelError> {
        validate_band_array(point_id, "早期衰减时间", &self.edt_s, 0.0, 30.0, true)?;
        validate_band_array(
            point_id,
            "二十二十分贝混响时间",
            &self.t20_s,
            0.0,
            30.0,
            true,
        )?;
        validate_band_array(point_id, "三十分贝混响时间", &self.t30_s, 0.0, 30.0, true)?;
        validate_band_array(point_id, "音乐清晰度", &self.c80_db, -40.0, 40.0, false)?;
        validate_band_array(point_id, "语音明晰度", &self.d50_ratio, 0.0, 1.0, false)?;
        validate_band_array(point_id, "声能中心时间", &self.ts_ms, 0.0, 5000.0, false)?;
        validate_band_array(
            point_id,
            "声强因子",
            &self.strength_g_db,
            -40.0,
            40.0,
            false,
        )?;
        validate_band_array(
            point_id,
            "早期侧向能量因子",
            &self.lateral_lf80,
            0.0,
            1.0,
            false,
        )?;
        validate_band_array(point_id, "脉冲底噪比", &self.inr_db, -20.0, 120.0, false)?;
        validate_band_array(
            point_id,
            "衰减拟合决定系数",
            &self.regression_r2,
            0.0,
            1.0,
            false,
        )?;
        Ok(())
    }
}

impl HallMeasurementPoint {
    pub fn validate(&self) -> Result<(), HallModelError> {
        if self.zone_label.trim().is_empty() {
            return Err(HallModelError::InvalidGeometry(
                "测点区域标签不能为空".to_string(),
            ));
        }
        for coord in self.position_m {
            if !coord.is_finite() {
                return Err(HallModelError::NonFiniteMetric {
                    point_id: self.point_id,
                    field_name: "三维测点坐标".to_string(),
                });
            }
            if coord < 0.0 {
                return Err(HallModelError::OutOfRangeMetric {
                    point_id: self.point_id,
                    field_name: "三维测点坐标".to_string(),
                });
            }
        }
        if !self.indirect_sti.is_finite() {
            return Err(HallModelError::NonFiniteMetric {
                point_id: self.point_id,
                field_name: "语音传输指数".to_string(),
            });
        }
        if !(0.0..=1.0).contains(&self.indirect_sti) {
            return Err(HallModelError::OutOfRangeMetric {
                point_id: self.point_id,
                field_name: "语音传输指数".to_string(),
            });
        }
        self.metrics.validate(self.point_id)
    }
}

impl ConcertHallIso3382Model {
    pub fn new(geometry: HallGeometry) -> Result<Self, HallModelError> {
        geometry.validate()?;
        let mut model = Self {
            schema_version: CONCERT_HALL_ISO3382_SCHEMA_VERSION,
            geometry,
            points: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        };
        let _ = model.recompute_checksum()?;
        Ok(model)
    }

    pub fn validate(&self) -> Result<(), HallModelError> {
        if self.schema_version != CONCERT_HALL_ISO3382_SCHEMA_VERSION {
            return Err(HallModelError::CodecFailed(format!(
                "不支持的数据结构版本：{}",
                self.schema_version
            )));
        }
        self.geometry.validate()?;
        for (&key, point) in &self.points {
            if key != point.point_id {
                return Err(HallModelError::InvalidGeometry(format!(
                    "测点索引键 {} 与测点编号 {} 不一致",
                    key, point.point_id
                )));
            }
            point.validate()?;
        }
        Ok(())
    }

    pub fn register_point(&mut self, point: HallMeasurementPoint) -> Result<(), HallModelError> {
        if self.points.contains_key(&point.point_id) {
            return Err(HallModelError::DuplicatePointId(point.point_id));
        }
        point.validate()?;
        self.points.insert(point.point_id, point);
        let _ = self.recompute_checksum()?;
        Ok(())
    }

    pub fn upsert_point(&mut self, point: HallMeasurementPoint) -> Result<(), HallModelError> {
        point.validate()?;
        self.points.insert(point.point_id, point);
        let _ = self.recompute_checksum()?;
        Ok(())
    }

    pub fn remove_point(&mut self, point_id: u32) -> Result<HallMeasurementPoint, HallModelError> {
        let removed = self
            .points
            .remove(&point_id)
            .ok_or(HallModelError::PointNotFound(point_id))?;
        let _ = self.recompute_checksum()?;
        Ok(removed)
    }

    pub fn get_point(&self, point_id: u32) -> Result<&HallMeasurementPoint, HallModelError> {
        self.points
            .get(&point_id)
            .ok_or(HallModelError::PointNotFound(point_id))
    }
}
