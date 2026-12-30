use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum DuckingPhase {
    #[default]
    Idle,
    Attacking,
    Holding,
    Releasing,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct AutoDuckingTelemetry {
    pub speech_activity: f64,
    pub total_duck_db: f64,
    pub voice_band_duck_db: f64,
    pub phase: DuckingPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SilenceTrimCandidate {
    pub start_frame: u64,
    pub end_frame: u64,
    pub trim_start_frame: u64,
    pub trim_end_frame: u64,
    pub saved_ms: u64,
    pub mean_energy_dbfs: f64,
}
