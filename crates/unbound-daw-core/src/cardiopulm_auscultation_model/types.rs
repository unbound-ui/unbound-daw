use super::cycle_solver::compute_cardiac_cycle_summary;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const CARDIOPULM_MODEL_EXTRA_KEY: &str = "cardiopulm_auscultation_model_v1";
pub const CARDIOPULM_SCHEMA_VERSION: u32 = 1;
pub const MAX_AUSCULTATION_SITES: usize = 24;
pub const MAX_CARDIAC_CYCLES: usize = 256;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StethoscopeFilterMode {
    BellCardiacLow,
    DiaphragmPulmonaryMid,
    ExtendedWideband,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AuscultationAnatomicalSite {
    AorticValveArea,
    PulmonicValveArea,
    TricuspidValveArea,
    MitralApexArea,
    LeftUpperLungLobe,
    RightUpperLungLobe,
    LeftLowerLungLobe,
    RightLowerLungLobe,
    PosteriorInterscapularLeft,
    PosteriorInterscapularRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum AuscultationCaptureMode {
    HeartSoundOnly,
    LungSoundOnly,
    SimultaneousCardiopulm,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuscultationSiteSpec {
    pub site_id: u16,
    pub anatomical_site: AuscultationAnatomicalSite,
    pub label_zh: String,
    pub filter_mode: StethoscopeFilterMode,
    pub sample_rate_hz: u32,
    pub gain_calibration_db: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CardiacCycleMarker {
    pub cycle_index: u32,
    pub s1_onset_ms: f64,
    pub s2_onset_ms: f64,
    pub next_s1_onset_ms: f64,
    pub s1_peak_amplitude: f64,
    pub s2_peak_amplitude: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CardiacCycleTimingSummary {
    pub cycle_count: usize,
    pub mean_heart_rate_bpm: f64,
    pub mean_systole_ms: f64,
    pub mean_diastole_ms: f64,
    pub systole_to_diastole_ratio: f64,
    pub s1_to_s2_amplitude_ratio: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CardiopulmAuscultationModel {
    pub schema_version: u32,
    pub session_code: String,
    pub capture_mode: AuscultationCaptureMode,
    pub sites: BTreeMap<u16, AuscultationSiteSpec>,
    pub active_site_ids: BTreeSet<u16>,
    pub cardiac_cycles: Vec<CardiacCycleMarker>,
    pub calibration_notes_zh: BTreeMap<String, String>,
    pub checksum_fnv1a_64: u64,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum CardiopulmModelError {
    #[error("听诊采集会话编号不能为空")]
    EmptySessionCode,
    #[error("听诊点位采样率必须位于 2000 至 48000 赫兹之间")]
    InvalidSampleRate,
    #[error("听诊增益校准值必须为有限数值且位于负三十至正三十绝对分贝之间")]
    InvalidGainCalibration,
    #[error("听诊点位数量超出上限（最多 24 个点位）")]
    SiteCapacityExceeded,
    #[error("心动周期标定记录数量超出上限（最多 256 个周期）")]
    CycleCapacityExceeded,
    #[error("心动周期起止时刻非法：必须满足第一心音早于第二心音且早于下一周期")]
    InvalidCardiacCycleTiming,
    #[error("心肺听诊模型校验和不匹配：期望 {expected:#018x}，实际 {actual:#018x}")]
    ChecksumMismatch { expected: u64, actual: u64 },
    #[error("心肺听诊模型编解码失败：{0}")]
    CodecFailed(String),
}

impl CardiopulmAuscultationModel {
    pub fn default_standard_chest_exam() -> Self {
        let mut sites = BTreeMap::new();
        let mut active_site_ids = BTreeSet::new();
        sites.insert(
            1,
            AuscultationSiteSpec {
                site_id: 1,
                anatomical_site: AuscultationAnatomicalSite::MitralApexArea,
                label_zh: String::from("二尖瓣心尖听诊区"),
                filter_mode: StethoscopeFilterMode::BellCardiacLow,
                sample_rate_hz: 4_000,
                gain_calibration_db: 0.0,
            },
        );
        sites.insert(
            2,
            AuscultationSiteSpec {
                site_id: 2,
                anatomical_site: AuscultationAnatomicalSite::RightLowerLungLobe,
                label_zh: String::from("右下肺叶背侧听诊区"),
                filter_mode: StethoscopeFilterMode::DiaphragmPulmonaryMid,
                sample_rate_hz: 4_000,
                gain_calibration_db: 0.0,
            },
        );
        active_site_ids.insert(1);
        active_site_ids.insert(2);
        Self {
            schema_version: CARDIOPULM_SCHEMA_VERSION,
            session_code: String::from("临床心肺听诊标准采集会话"),
            capture_mode: AuscultationCaptureMode::SimultaneousCardiopulm,
            sites,
            active_site_ids,
            cardiac_cycles: Vec::new(),
            calibration_notes_zh: BTreeMap::new(),
            checksum_fnv1a_64: 0,
        }
    }

    pub fn validate(&self) -> Result<(), CardiopulmModelError> {
        if self.session_code.trim().is_empty() {
            return Err(CardiopulmModelError::EmptySessionCode);
        }
        if self.sites.len() > MAX_AUSCULTATION_SITES {
            return Err(CardiopulmModelError::SiteCapacityExceeded);
        }
        if self.cardiac_cycles.len() > MAX_CARDIAC_CYCLES {
            return Err(CardiopulmModelError::CycleCapacityExceeded);
        }
        for site in self.sites.values() {
            if !(2_000..=48_000).contains(&site.sample_rate_hz) {
                return Err(CardiopulmModelError::InvalidSampleRate);
            }
            if !site.gain_calibration_db.is_finite()
                || !(-30.0..=30.0).contains(&site.gain_calibration_db)
            {
                return Err(CardiopulmModelError::InvalidGainCalibration);
            }
        }
        if !self.cardiac_cycles.is_empty() {
            let _ = compute_cardiac_cycle_summary(&self.cardiac_cycles)?;
        }
        Ok(())
    }
}
