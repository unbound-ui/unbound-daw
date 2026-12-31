pub const EXTRA_FIELD_KEY: &str = "ice_shelf_melt_flux_ledger_model_v1";
pub const MAX_MELT_LEDGER_ENTRIES: usize = 512;

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum CalvingAlertLevel {
    NormalObservation,
    RiftAcceleration,
    PreCalvingAdvisory,
    ImminentCalvingWarning,
}

impl CalvingAlertLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NormalObservation => "常态观测",
            Self::RiftAcceleration => "裂隙加速",
            Self::PreCalvingAdvisory => "崩解前兆注意",
            Self::ImminentCalvingWarning => "临近崩解警报",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::NormalObservation => 0,
            Self::RiftAcceleration => 1,
            Self::PreCalvingAdvisory => 2,
            Self::ImminentCalvingWarning => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum MeltFluxAuditCategory {
    BasalBubbleMeltFlux,
    RiftPropagationBurst,
    CalvingFrontDetachment,
    HydrophoneNoiseFloorDrift,
    SensorCalibrationRecord,
}

impl MeltFluxAuditCategory {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BasalBubbleMeltFlux => "基底气泡融冰通量",
            Self::RiftPropagationBurst => "裂隙扩展脉冲簇",
            Self::CalvingFrontDetachment => "冰架前缘崩解剥离",
            Self::HydrophoneNoiseFloorDrift => "水听器底噪漂移",
            Self::SensorCalibrationRecord => "传感器标定记录",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::BasalBubbleMeltFlux => 0,
            Self::RiftPropagationBurst => 1,
            Self::CalvingFrontDetachment => 2,
            Self::HydrophoneNoiseFloorDrift => 3,
            Self::SensorCalibrationRecord => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct BubbleFluxRecord {
    pub record_id: u64,
    pub timestamp_s: f64,
    pub peak_minnaert_freq_hz: f64,
    pub mean_bubble_radius_mm: f64,
    pub acoustic_power_db_re_1upa2: f64,
    pub melt_flux_kg_m2_s: f64,
    pub freshwater_runoff_m3_hr: f64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IceShelfLedgerEntry {
    pub entry_id: u64,
    pub timestamp_s: f64,
    pub category: MeltFluxAuditCategory,
    pub alert_level: CalvingAlertLevel,
    pub linked_event_id: Option<u64>,
    pub summary_zh: String,
    pub melt_flux_kg_m2_s: f64,
    pub acknowledged: bool,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IceShelfLedgerSummary {
    pub total_entries: usize,
    pub unacknowledged_warnings: usize,
    pub peak_alert_level: CalvingAlertLevel,
    pub cumulative_freshwater_m3: f64,
    pub mean_melt_flux_kg_m2_s: f64,
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct IceShelfMeltFluxLedger {
    pub schema_version: u16,
    pub shelf_name_zh: String,
    pub entries: Vec<IceShelfLedgerEntry>,
    pub bubble_records: Vec<BubbleFluxRecord>,
    pub checksum_fnv1a64: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LedgerModelError {
    CapacityExceeded,
    DuplicateEntryId,
    InvalidFluxValue,
    ChecksumMismatch,
    EntryNotFound,
}

impl LedgerModelError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::CapacityExceeded => "冰架融冰与崩解台账条数已达上限（最多 512 条）",
            Self::DuplicateEntryId => "台账条目编号重复，无法写入",
            Self::InvalidFluxValue => "融冰通量或淡水径流数值非法（必须为非负有限数）",
            Self::ChecksumMismatch => "冰架融冰台账 FNV-1a 64 位校验和不匹配",
            Self::EntryNotFound => "未找到指定的崩解预警台账条目",
        }
    }
}
