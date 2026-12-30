use std::collections::BTreeMap;
use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;

use super::evaluator::{
    ComplianceStatus, LoudnessMeasurement, LoudnessPenaltyEvaluator, PlatformPenaltyEvaluation,
};
use super::standards::{LoudnessStandardId, LoudnessTargetProfile};
use super::{BROADCAST_LOUDNESS_SCHEMA_VERSION_V1, BroadcastLoudnessError};

const CSV_HEADER: &str = "standard,display_name,unit,target_lufs,effective_lufs,loudness_delta_lu,penalty_db,recommended_trim_db,true_peak_dbtp,max_true_peak_dbtp,true_peak_headroom_db,projected_true_peak_dbtp,lra_lu,plr_lu,dynamic_headroom_lu,status";
const CSV_CHECKSUM_PREFIX: &str = "CHECKSUM,fnv1a_64,";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MasterMetadata {
    pub project_title: String,
    pub track_title: String,
    pub artist: String,
    #[serde(default)]
    pub isrc: Option<String>,
    pub sample_rate_hz: u32,
    pub bit_depth: u16,
    pub channel_count: u16,
    pub duration_ms: u64,
    pub timestamp_utc: String,
}

impl Default for MasterMetadata {
    fn default() -> Self {
        Self {
            project_title: String::new(),
            track_title: String::new(),
            artist: String::new(),
            isrc: None,
            sample_rate_hz: 48_000,
            bit_depth: 24,
            channel_count: 2,
            duration_ms: 0,
            timestamp_utc: "1970-01-01T00:00:00Z".to_owned(),
        }
    }
}

#[derive(Serialize)]
struct CanonicalCertificatePayload<'a> {
    schema_version: u32,
    metadata: &'a MasterMetadata,
    primary_standard: LoudnessStandardId,
    primary_profile: &'a LoudnessTargetProfile,
    measurement: &'a LoudnessMeasurement,
    primary_evaluation: &'a PlatformPenaltyEvaluation,
    platform_matrix: &'a BTreeMap<LoudnessStandardId, PlatformPenaltyEvaluation>,
    overall_status: ComplianceStatus,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct QcCertificate {
    pub schema_version: u32,
    pub metadata: MasterMetadata,
    pub primary_standard: LoudnessStandardId,
    pub primary_profile: LoudnessTargetProfile,
    pub measurement: LoudnessMeasurement,
    pub primary_evaluation: PlatformPenaltyEvaluation,
    pub platform_matrix: BTreeMap<LoudnessStandardId, PlatformPenaltyEvaluation>,
    pub overall_status: ComplianceStatus,
    pub fnv1a_checksum: u64,
    pub fnv1a_checksum_hex: String,
}

impl QcCertificate {
    pub fn generate(
        metadata: MasterMetadata,
        primary_standard: LoudnessStandardId,
        measurement: LoudnessMeasurement,
    ) -> Result<Self, BroadcastLoudnessError> {
        let matrix = LoudnessPenaltyEvaluator::evaluate_all(&measurement);
        let primary_profile = primary_standard.profile();
        let primary_evaluation = matrix
            .evaluations
            .get(&primary_standard)
            .cloned()
            .unwrap_or_else(|| LoudnessPenaltyEvaluator::evaluate(primary_standard, &measurement));
        let overall_status = primary_evaluation.status;

        let mut cert = Self {
            schema_version: BROADCAST_LOUDNESS_SCHEMA_VERSION_V1,
            metadata,
            primary_standard,
            primary_profile,
            measurement: matrix.measurement,
            primary_evaluation,
            platform_matrix: matrix.evaluations,
            overall_status,
            fnv1a_checksum: 0,
            fnv1a_checksum_hex: String::new(),
        };

        let checksum = cert.compute_payload_checksum()?;
        cert.fnv1a_checksum = checksum;
        cert.fnv1a_checksum_hex = format!("{checksum:016x}");
        Ok(cert)
    }

    pub fn compute_payload_checksum(&self) -> Result<u64, BroadcastLoudnessError> {
        let payload = CanonicalCertificatePayload {
            schema_version: self.schema_version,
            metadata: &self.metadata,
            primary_standard: self.primary_standard,
            primary_profile: &self.primary_profile,
            measurement: &self.measurement,
            primary_evaluation: &self.primary_evaluation,
            platform_matrix: &self.platform_matrix,
            overall_status: self.overall_status,
        };
        let bytes = serde_json::to_vec(&payload).map_err(|err| {
            BroadcastLoudnessError::SerializationFailed {
                message: err.to_string(),
            }
        })?;
        Ok(fnv1a_64(&bytes))
    }

    pub fn verify_checksum(&self) -> Result<bool, BroadcastLoudnessError> {
        let computed = self.compute_payload_checksum()?;
        let computed_hex = format!("{computed:016x}");
        Ok(self.fnv1a_checksum == computed && self.fnv1a_checksum_hex == computed_hex)
    }

    pub fn to_deterministic_json(&self) -> Result<String, BroadcastLoudnessError> {
        serde_json::to_string_pretty(self).map_err(|err| {
            BroadcastLoudnessError::SerializationFailed {
                message: err.to_string(),
            }
        })
    }

    pub fn from_verified_json(json: &str) -> Result<Self, BroadcastLoudnessError> {
        let parsed: Self = serde_json::from_str(json).map_err(|err| {
            BroadcastLoudnessError::DeserializationFailed {
                message: err.to_string(),
            }
        })?;
        let computed = parsed.compute_payload_checksum()?;
        let computed_hex = format!("{computed:016x}");
        if parsed.fnv1a_checksum != computed || parsed.fnv1a_checksum_hex != computed_hex {
            return Err(BroadcastLoudnessError::ChecksumMismatch {
                expected: parsed.fnv1a_checksum_hex,
                actual: computed_hex,
            });
        }
        Ok(parsed)
    }

    pub fn to_deterministic_csv(&self) -> String {
        let mut body = String::new();
        let _ = writeln!(
            body,
            "META,schema_version,project_title,track_title,artist,isrc,sample_rate_hz,bit_depth,channel_count,duration_ms,timestamp_utc,primary_standard,overall_status"
        );
        let isrc_value = self.metadata.isrc.as_deref().unwrap_or("");
        let _ = writeln!(
            body,
            "META,{},{},{},{},{},{},{},{},{},{},{},{}",
            self.schema_version,
            escape_csv_field(&self.metadata.project_title),
            escape_csv_field(&self.metadata.track_title),
            escape_csv_field(&self.metadata.artist),
            escape_csv_field(isrc_value),
            self.metadata.sample_rate_hz,
            self.metadata.bit_depth,
            self.metadata.channel_count,
            self.metadata.duration_ms,
            escape_csv_field(&self.metadata.timestamp_utc),
            self.primary_standard.code(),
            self.overall_status.as_str(),
        );
        let _ = writeln!(body, "{CSV_HEADER}");
        for (standard, eval) in &self.platform_matrix {
            let profile = standard.profile();
            let _ = writeln!(
                body,
                "{},{},{},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{}",
                standard.code(),
                escape_csv_field(&profile.display_name),
                profile.unit.as_str(),
                eval.target_lufs,
                eval.effective_lufs,
                eval.loudness_delta_lu,
                eval.penalty_db,
                eval.recommended_trim_db,
                eval.true_peak_dbtp,
                eval.max_true_peak_dbtp,
                eval.true_peak_headroom_db,
                eval.projected_true_peak_dbtp,
                eval.lra_lu,
                eval.plr_lu,
                eval.dynamic_headroom_lu,
                eval.status.as_str(),
            );
        }
        let csv_checksum = fnv1a_64(body.as_bytes());
        let _ = writeln!(body, "{CSV_CHECKSUM_PREFIX}{csv_checksum:016x}");
        body
    }

    pub fn verify_csv_checksum(csv: &str) -> Result<bool, BroadcastLoudnessError> {
        let trimmed = csv.strip_suffix('\n').unwrap_or(csv);
        let Some((body_without_nl, last_line)) = trimmed.rsplit_once('\n') else {
            return Err(BroadcastLoudnessError::InvalidCsvFormat {
                message: "missing checksum trailer line".to_owned(),
            });
        };
        let Some(recorded_hex) = last_line.strip_prefix(CSV_CHECKSUM_PREFIX) else {
            return Err(BroadcastLoudnessError::InvalidCsvFormat {
                message: "invalid checksum trailer prefix".to_owned(),
            });
        };
        if recorded_hex.len() != 16 || !recorded_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(BroadcastLoudnessError::InvalidCsvFormat {
                message: "checksum hex must be 16 hex digits".to_owned(),
            });
        }
        let mut body_with_nl = String::with_capacity(body_without_nl.len() + 1);
        body_with_nl.push_str(body_without_nl);
        body_with_nl.push('\n');
        let computed = fnv1a_64(body_with_nl.as_bytes());
        let computed_hex = format!("{computed:016x}");
        Ok(recorded_hex == computed_hex)
    }
}

fn escape_csv_field(value: &str) -> String {
    if value.contains([',', '"', '\n', '\r']) {
        let escaped = value.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        value.to_owned()
    }
}
