use std::collections::BTreeMap;

pub const WINDBLADE_IEC61400_EXTRA_FIELD_KEY: &str = "windblade_iec61400_acoustic_model_v1";
pub const IEC61400_BAND_COUNT: usize = 27;
pub const IEC61400_WIND_BIN_MIN_MS: u8 = 3;
pub const IEC61400_WIND_BIN_MAX_MS: u8 = 12;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Iec61400Error {
    InvalidSampleRateHz(u32),
    InvalidWindSpeedBin(u8),
    InvalidSlantDistanceMeters,
    InvalidGroundPlateCorrection,
    BackgroundDeltaInsufficient,
    BandCountMismatch { expected: usize, actual: usize },
    ChecksumMismatch { expected: u64, actual: u64 },
}

impl Iec61400Error {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::InvalidSampleRateHz(_) => "采样率超出气动声学测量允许范围",
            Self::InvalidWindSpeedBin(_) => "标准参考风速分箱必须位于 3 m/s 至 12 m/s",
            Self::InvalidSlantDistanceMeters => "传声器板至轮毂斜距必须为有限正值",
            Self::InvalidGroundPlateCorrection => "地面反射板修正量超出标准允许区间",
            Self::BackgroundDeltaInsufficient => "总噪声与背景噪声差值不足 3 dB，测量结果无效",
            Self::BandCountMismatch { .. } => "三分之一倍频程频带数量与标准要求不一致",
            Self::ChecksumMismatch { .. } => "声学测量档案 FNV-1a 校验和校验失败",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum TonalityVerdict {
    BelowAudibility,
    Marginal,
    AudiblePenaltyRequired,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Iec61400MeasurementSite {
    pub turbine_id: String,
    pub hub_height_m: f64,
    pub rotor_diameter_m: f64,
    pub slant_distance_m: f64,
    pub ground_plate_correction_db: f64,
    pub air_density_kg_m3: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindBinAcousticRecord {
    pub wind_speed_bin_ms: u8,
    pub sample_count: u32,
    pub total_spl_dba: f64,
    pub background_spl_dba: f64,
    pub corrected_spl_dba: f64,
    pub apparent_sound_power_lwa_db: f64,
    pub third_octave_lwa_db: [f64; IEC61400_BAND_COUNT],
    pub tonal_audibility_db: f64,
    pub tonality_verdict: TonalityVerdict,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindbladeIec61400Profile {
    pub schema_version: u32,
    pub site: Iec61400MeasurementSite,
    pub bins: BTreeMap<u8, WindBinAcousticRecord>,
    pub checksum_fnv1a64: u64,
}
