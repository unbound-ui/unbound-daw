use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;

pub const MIN_GAIN_DB: f32 = -96.0;
pub const MAX_GAIN_DB: f32 = 12.0;
pub const MIN_CEILING_DBFS: f32 = -12.0;
pub const MAX_CEILING_DBFS: f32 = -0.1;
pub const DEFAULT_CEILING_DBFS: f32 = -1.0;
pub const DEFAULT_MAX_SUSTAINED_DBFS: f32 = -6.0;
pub const DEFAULT_RELEASE_MS: f32 = 80.0;
pub const MIN_PAN: f32 = -1.0;
pub const MAX_PAN: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum IemSourceKind {
    ClickTrack,
    VoiceCue,
    BackingTracks,
    LiveVocal,
    LiveDrums,
    LiveInstrument,
    AudienceAmbience,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct IemBusSend {
    pub source_id: u32,
    pub source_kind: IemSourceKind,
    pub gain_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub solo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HearingProtectionConfig {
    pub enabled: bool,
    pub ceiling_dbfs: f32,
    pub max_sustained_dbfs: f32,
    pub release_ms: f32,
}

impl Default for HearingProtectionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ceiling_dbfs: DEFAULT_CEILING_DBFS,
            max_sustained_dbfs: DEFAULT_MAX_SUSTAINED_DBFS,
            release_ms: DEFAULT_RELEASE_MS,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IemPersonalBus {
    pub bus_id: String,
    pub musician_name_zh: String,
    pub role_label_zh: String,
    pub stereo_mode: bool,
    pub master_gain_db: f32,
    pub click_to_left_split: bool,
    pub protection: HearingProtectionConfig,
    pub sends: BTreeMap<u32, IemBusSend>,
    pub duck_targets: BTreeSet<IemSourceKind>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct IemMonitorMatrix {
    pub preset_id: String,
    pub buses: BTreeMap<String, IemPersonalBus>,
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum IemMatrixError {
    #[error("耳返总线标识重复或不一致: {0}")]
    DuplicateBusId(String),
    #[error("增益分贝值超出允许范围或非有限数值")]
    InvalidGainDb,
    #[error("听力保护限幅上限超出 -12.0..=-0.1 dBFS 范围")]
    InvalidCeilingDbfs,
    #[error("声像值超出 -1.0..=1.0 范围或非有限数值")]
    InvalidPan,
    #[error("耳返总线或单总线发送数量超出上限")]
    MaxBusLimitExceeded,
}
