use std::fmt;

pub const PD_PRPD_SCHEMA_VERSION: u32 = 1;
pub const PD_PRPD_EXTRA_FIELD_KEY: &str = "transformer_pd_prpd_model_v1";
pub const PRPD_PHASE_BINS: usize = 72;
pub const PRPD_CHARGE_BINS: usize = 32;
pub const MAX_PD_SENSORS: usize = 8;
pub const PRPD_HISTOGRAM_LEN: usize = PRPD_PHASE_BINS * PRPD_CHARGE_BINS;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum EquipmentCategory {
    OilImmersedTransformer,
    DryTypeTransformer,
    HighVoltageSwitchgear,
    GasInsulatedSwitchgear,
    CableTermination,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum GridNominalFreq {
    Hz50,
    Hz60,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum PdChannelKind {
    UltrasonicAcoustic,
    TransientEarthVoltage,
    UltraHighFrequency,
    HighFrequencyCurrentTransformer,
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum PdDefectKind {
    InternalVoid,
    SurfaceCreeping,
    CoronaTip,
    FloatingPotential,
    FreeMetallicParticle,
}

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct SensorPlacement {
    pub sensor_id: u16,
    pub channel_kind: PdChannelKind,
    pub pos_m: [f32; 3],
    pub propagation_speed_m_s: f32,
    pub calibration_pc_per_mv: f32,
    pub cable_delay_ns: f32,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PdMeasurementSession {
    pub schema_version: u32,
    pub substation_name_zh: String,
    pub bay_name_zh: String,
    pub equipment_category: EquipmentCategory,
    pub rated_voltage_kv: f32,
    pub nominal_freq: GridNominalFreq,
    pub ambient_temp_c: f32,
    pub humidity_pct: f32,
    pub background_noise_pc: f32,
    pub calibration_reference_pc: f32,
    pub sensors: Vec<SensorPlacement>,
    pub phase_charge_histogram: Vec<u32>,
    pub peak_apparent_charge_pc: f32,
    pub average_discharge_rate_pps: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct PersistedPdSessionEnvelope {
    pub schema_version: u32,
    pub payload_canonical_json: String,
    pub fnv1a_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PdModelError {
    UnsupportedSchemaVersion(u32),
    ChecksumMismatch { expected: u64, actual: u64 },
    InvalidJson(String),
    NonFiniteParameter,
    EmptySensors,
    TooManySensors(usize),
    InvalidHistogramLength(usize),
    InvalidCalibrationValue,
}

impl fmt::Display for PdModelError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion(version) => {
                write!(f, "不支持的局放图谱数据架构版本：{version}")
            }
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "局放会话校验和不匹配：期望 0x{expected:016x}，实际 0x{actual:016x}"
                )
            }
            Self::InvalidJson(detail) => {
                write!(f, "局放会话数据格式解析失败：{detail}")
            }
            Self::NonFiniteParameter => {
                write!(f, "局放监测参数包含非有限数值（NaN 或无穷大）")
            }
            Self::EmptySensors => {
                write!(f, "传感器布置列表不能为空，至少需要配置 1 路传感器")
            }
            Self::TooManySensors(count) => {
                write!(
                    f,
                    "传感器数量超出上限：当前 {count} 路，最多允许 {MAX_PD_SENSORS} 路"
                )
            }
            Self::InvalidHistogramLength(len) => {
                write!(
                    f,
                    "相位电荷分布矩阵长度无效：当前 {len}，应为 {PRPD_HISTOGRAM_LEN}"
                )
            }
            Self::InvalidCalibrationValue => {
                write!(f, "校准参考值、声速或传感器校准系数必须为有限正数")
            }
        }
    }
}

impl std::error::Error for PdModelError {}

impl PdMeasurementSession {
    pub fn default_transformer_session() -> Self {
        let sensors = vec![
            SensorPlacement {
                sensor_id: 1,
                channel_kind: PdChannelKind::UltrasonicAcoustic,
                pos_m: [0.0, 0.0, 1.2],
                propagation_speed_m_s: 1420.0,
                calibration_pc_per_mv: 2.5,
                cable_delay_ns: 12.0,
                enabled: true,
            },
            SensorPlacement {
                sensor_id: 2,
                channel_kind: PdChannelKind::UltrasonicAcoustic,
                pos_m: [3.2, 0.0, 1.2],
                propagation_speed_m_s: 1420.0,
                calibration_pc_per_mv: 2.5,
                cable_delay_ns: 14.5,
                enabled: true,
            },
            SensorPlacement {
                sensor_id: 3,
                channel_kind: PdChannelKind::UltraHighFrequency,
                pos_m: [3.2, 1.8, 2.4],
                propagation_speed_m_s: 299_792_458.0,
                calibration_pc_per_mv: 1.8,
                cable_delay_ns: 8.0,
                enabled: true,
            },
            SensorPlacement {
                sensor_id: 4,
                channel_kind: PdChannelKind::HighFrequencyCurrentTransformer,
                pos_m: [0.0, 1.8, 0.4],
                propagation_speed_m_s: 200_000_000.0,
                calibration_pc_per_mv: 3.0,
                cable_delay_ns: 10.0,
                enabled: true,
            },
        ];

        Self {
            schema_version: PD_PRPD_SCHEMA_VERSION,
            substation_name_zh: String::from("示例 220 kV 变电站"),
            bay_name_zh: String::from("1 号主变压器本体"),
            equipment_category: EquipmentCategory::OilImmersedTransformer,
            rated_voltage_kv: 220.0,
            nominal_freq: GridNominalFreq::Hz50,
            ambient_temp_c: 25.0,
            humidity_pct: 55.0,
            background_noise_pc: 15.0,
            calibration_reference_pc: 500.0,
            sensors,
            phase_charge_histogram: vec![0; PRPD_HISTOGRAM_LEN],
            peak_apparent_charge_pc: 0.0,
            average_discharge_rate_pps: 0.0,
        }
    }

    pub fn prpd_cell_index(phase_bin: usize, charge_bin: usize) -> Option<usize> {
        if phase_bin >= PRPD_PHASE_BINS || charge_bin >= PRPD_CHARGE_BINS {
            return None;
        }
        phase_bin
            .checked_mul(PRPD_CHARGE_BINS)
            .and_then(|offset| offset.checked_add(charge_bin))
    }
}
