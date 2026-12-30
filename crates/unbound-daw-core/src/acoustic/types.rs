use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::acoustic::calibration::{GateTier, finding_tier};

pub const SILENCE_DBFS: f64 = -144.0;
pub const DEFAULT_MIN_RMS_DBFS: f64 = -60.0;
pub const DEFAULT_MAX_DC_OFFSET: f64 = 0.02;

pub const CLEAN_MIX_MAX_TRUE_PEAK_DBTP: f64 = -1.0;
pub const CLEAN_MIX_MIN_LUFS: f64 = -24.0;
pub const CLEAN_MIX_MAX_LUFS: f64 = -6.0;

pub const SATURATED_MAX_TRUE_PEAK_DBTP: f64 = -0.1;
pub const SATURATED_MAX_CLIP_RATIO: f64 = 0.005;
pub const SATURATED_MIN_LUFS: f64 = -24.0;
pub const SATURATED_MAX_LUFS: f64 = -3.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BandEnergies {
    pub low_dbfs: f64,
    pub mid_dbfs: f64,
    pub high_dbfs: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpectralBandProfile {
    pub sub_bass_dbfs: f64,
    pub bass_dbfs: f64,
    pub low_mid_dbfs: f64,
    pub high_mid_dbfs: f64,
    pub presence_dbfs: f64,
    pub brilliance_dbfs: f64,
}

impl SpectralBandProfile {
    pub const fn silence() -> Self {
        Self {
            sub_bass_dbfs: SILENCE_DBFS,
            bass_dbfs: SILENCE_DBFS,
            low_mid_dbfs: SILENCE_DBFS,
            high_mid_dbfs: SILENCE_DBFS,
            presence_dbfs: SILENCE_DBFS,
            brilliance_dbfs: SILENCE_DBFS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeProfile {
    pub attack_time_ms: f64,
    pub decay_time_ms: f64,
    pub crest_factor_db: f64,
    pub envelope_rms_curve: [f64; 16],
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PitchEstimate {
    pub fundamental_hz: Option<f64>,
    pub confidence: f64,
    pub voiced_ratio: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ExtendedAcousticFeatures {
    pub spectral_centroid_hz: f64,
    pub spectral_rolloff_85_hz: f64,
    pub spectral_rolloff_95_hz: f64,
    pub spectral_flatness: f64,
    pub envelope_profile: EnvelopeProfile,
    pub pitch_estimate: PitchEstimate,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AcousticReport {
    pub frame_count: usize,
    pub peak_abs: f64,
    pub peak_dbfs: f64,
    pub rms_abs: f64,
    pub rms_dbfs: f64,
    pub dc_offset_l: f64,
    pub dc_offset_r: f64,
    pub clip_sample_count: u64,
    pub nan_inf_count: u64,
    pub band_energies: BandEnergies,
    pub approx_lufs: f64,
    pub max_step_delta: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DetailedAcousticReport {
    pub core: AcousticReport,
    pub sample_rate_hz: u32,
    pub integrated_lufs: f64,
    pub lufs_gated: bool,
    pub true_peak_abs: f64,
    pub true_peak_dbtp: f64,
    pub clip_ratio: f64,
    pub spectral_bands: SpectralBandProfile,
    #[serde(default)]
    pub acoustic_features: Option<ExtendedAcousticFeatures>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AcousticGateProfile {
    #[default]
    CleanMix,
    StreamingMaster,
    ClubEdmMaster,
    LofiSaturated,
    AmbientCinematic,
    SoloStemPercussion,
    SaturatedSoundDesign,
    Custom,
}

impl AcousticGateProfile {
    pub const ALL_CALIBRATED: [Self; 7] = [
        Self::CleanMix,
        Self::StreamingMaster,
        Self::ClubEdmMaster,
        Self::LofiSaturated,
        Self::AmbientCinematic,
        Self::SoloStemPercussion,
        Self::Custom,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BandAssertion {
    #[serde(default)]
    pub min_dbfs: Option<f64>,
    #[serde(default)]
    pub max_dbfs: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BandAssertions {
    #[serde(default)]
    pub low: Option<BandAssertion>,
    #[serde(default)]
    pub mid: Option<BandAssertion>,
    #[serde(default)]
    pub high: Option<BandAssertion>,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AcousticPolicyError {
    #[error("invalid acoustic gate policy field '{field}': {message}")]
    InvalidField {
        field: &'static str,
        message: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateVerdictStatus {
    Pass,
    Warning,
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateFindingSeverity {
    Warning,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateFinding {
    pub code: String,
    pub severity: GateFindingSeverity,
    pub metric: String,
    pub actual: f64,
    pub limit: f64,
    pub message: String,
}

impl GateFinding {
    pub fn tier(&self) -> GateTier {
        finding_tier(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AcousticGateVerdict {
    pub status: GateVerdictStatus,
    pub profile: AcousticGateProfile,
    pub findings: Vec<GateFinding>,
}

impl AcousticGateVerdict {
    pub const fn passed(&self) -> bool {
        !matches!(self.status, GateVerdictStatus::Fail)
    }

    pub fn has_tier0_safety_failure(&self) -> bool {
        self.findings.iter().any(|finding| {
            finding.severity == GateFindingSeverity::Fail
                && finding.tier() == GateTier::Tier0PhysicalSafety
        })
    }

    pub fn has_warnings(&self) -> bool {
        self.findings
            .iter()
            .any(|finding| finding.severity == GateFindingSeverity::Warning)
    }
}
