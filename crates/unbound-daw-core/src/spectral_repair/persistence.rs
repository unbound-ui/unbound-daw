use serde::{Deserialize, Serialize};

use crate::autosave::fnv1a_64;
use crate::bundle::sha256_hex;
use crate::model::Project;
use crate::spectral_repair::error::SpectralRepairError;
use crate::spectral_repair::operations::validate_document;
use crate::spectral_repair::types::{
    InterpolationDirection, SPECTRAL_REPAIR_EXTENSION_KEY, SPECTRAL_REPAIR_SCHEMA_VERSION,
    SpectralRepairDocument, SpectralRepairOpKind, SpectralSelectionShape, normalize_signed_zero,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PersistedSpectralRepairEnvelope {
    schema_version: u32,
    checksum_fnv1a_64: u64,
    document: SpectralRepairDocument,
}

fn push_f64_le(buf: &mut Vec<u8>, value: f64) {
    buf.extend_from_slice(&normalize_signed_zero(value).to_le_bytes());
}

fn push_str_le(buf: &mut Vec<u8>, value: &str) {
    let bytes = value.as_bytes();
    buf.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(bytes);
}

fn encode_canonical_bytes(doc: &SpectralRepairDocument) -> Result<Vec<u8>, SpectralRepairError> {
    let mut buf = Vec::with_capacity(128 + doc.operations.len() * 64);
    buf.extend_from_slice(&doc.schema_version.to_le_bytes());
    let asset_bytes = serde_json::to_vec(&doc.asset_id)
        .map_err(|err| SpectralRepairError::Serialization(err.to_string()))?;
    buf.extend_from_slice(&(asset_bytes.len() as u64).to_le_bytes());
    buf.extend_from_slice(&asset_bytes);
    push_f64_le(&mut buf, doc.duration_ms);
    buf.extend_from_slice(&doc.sample_rate_hz.to_le_bytes());
    buf.extend_from_slice(&doc.fft_size.to_le_bytes());
    buf.extend_from_slice(&doc.hop_size.to_le_bytes());
    buf.extend_from_slice(&doc.next_op_id.to_le_bytes());
    buf.extend_from_slice(&(doc.operations.len() as u64).to_le_bytes());

    for op in &doc.operations {
        buf.extend_from_slice(&op.id.0.to_le_bytes());
        push_str_le(&mut buf, &op.label);
        buf.push(u8::from(op.enabled));

        match &op.selection {
            SpectralSelectionShape::Rectangle {
                start_ms,
                end_ms,
                low_hz,
                high_hz,
            } => {
                buf.push(1);
                push_f64_le(&mut buf, *start_ms);
                push_f64_le(&mut buf, *end_ms);
                push_f64_le(&mut buf, *low_hz);
                push_f64_le(&mut buf, *high_hz);
            }
            SpectralSelectionShape::FreeLasso { vertices } => {
                buf.push(2);
                buf.extend_from_slice(&(vertices.len() as u64).to_le_bytes());
                for vertex in vertices {
                    push_f64_le(&mut buf, vertex.time_ms);
                    push_f64_le(&mut buf, vertex.freq_hz);
                }
            }
            SpectralSelectionShape::HarmonicComb {
                start_ms,
                end_ms,
                fundamental_hz,
                partial_count,
                bandwidth_cents,
            } => {
                buf.push(3);
                push_f64_le(&mut buf, *start_ms);
                push_f64_le(&mut buf, *end_ms);
                push_f64_le(&mut buf, *fundamental_hz);
                buf.push(*partial_count);
                push_f64_le(&mut buf, *bandwidth_cents);
            }
        }

        match &op.kind {
            SpectralRepairOpKind::Attenuate {
                gain_db,
                feather_ms,
            } => {
                buf.push(10);
                push_f64_le(&mut buf, *gain_db);
                push_f64_le(&mut buf, *feather_ms);
            }
            SpectralRepairOpKind::ReplaceInterpolate {
                direction,
                feather_ms,
            } => {
                buf.push(11);
                let dir_tag = match direction {
                    InterpolationDirection::Time => 0_u8,
                    InterpolationDirection::Frequency => 1_u8,
                    InterpolationDirection::Auto => 2_u8,
                };
                buf.push(dir_tag);
                push_f64_le(&mut buf, *feather_ms);
            }
            SpectralRepairOpKind::NeighborhoodFill {
                radius_bins,
                radius_frames,
                blend,
            } => {
                buf.push(12);
                buf.extend_from_slice(&radius_bins.to_le_bytes());
                buf.extend_from_slice(&radius_frames.to_le_bytes());
                push_f64_le(&mut buf, *blend);
            }
            SpectralRepairOpKind::PatternCloneStamp {
                source_time_ms,
                source_freq_hz,
                blend,
            } => {
                buf.push(13);
                push_f64_le(&mut buf, *source_time_ms);
                push_f64_le(&mut buf, *source_freq_hz);
                push_f64_le(&mut buf, *blend);
            }
        }
    }

    Ok(buf)
}

pub fn document_fnv1a_checksum(doc: &SpectralRepairDocument) -> Result<u64, SpectralRepairError> {
    let bytes = encode_canonical_bytes(doc)?;
    Ok(fnv1a_64(&bytes))
}

pub fn content_sha256(doc: &SpectralRepairDocument) -> Result<String, SpectralRepairError> {
    let bytes = encode_canonical_bytes(doc)?;
    Ok(sha256_hex(&bytes))
}

pub fn save_spectral_repair(
    project: &mut Project,
    doc: &SpectralRepairDocument,
) -> Result<u64, SpectralRepairError> {
    validate_document(doc)?;
    let checksum = document_fnv1a_checksum(doc)?;
    let envelope = PersistedSpectralRepairEnvelope {
        schema_version: SPECTRAL_REPAIR_SCHEMA_VERSION,
        checksum_fnv1a_64: checksum,
        document: doc.clone(),
    };
    let value = serde_json::to_value(envelope)
        .map_err(|err| SpectralRepairError::Serialization(err.to_string()))?;
    project
        .extra_fields
        .insert(SPECTRAL_REPAIR_EXTENSION_KEY.to_owned(), value);
    Ok(checksum)
}

pub fn load_spectral_repair(
    project: &Project,
) -> Result<Option<SpectralRepairDocument>, SpectralRepairError> {
    let Some(raw) = project.extra_fields.get(SPECTRAL_REPAIR_EXTENSION_KEY) else {
        return Ok(None);
    };
    let envelope: PersistedSpectralRepairEnvelope =
        serde_json::from_value(raw.clone()).map_err(|err| {
            SpectralRepairError::InvalidPersistencePayload {
                reason: err.to_string(),
            }
        })?;
    if envelope.schema_version != SPECTRAL_REPAIR_SCHEMA_VERSION {
        return Err(SpectralRepairError::UnsupportedSchemaVersion {
            found: envelope.schema_version,
            expected: SPECTRAL_REPAIR_SCHEMA_VERSION,
        });
    }
    validate_document(&envelope.document)?;
    let actual_checksum = document_fnv1a_checksum(&envelope.document)?;
    if actual_checksum != envelope.checksum_fnv1a_64 {
        return Err(SpectralRepairError::ChecksumMismatch {
            expected: envelope.checksum_fnv1a_64,
            actual: actual_checksum,
        });
    }
    Ok(Some(envelope.document))
}

pub fn remove_spectral_repair(project: &mut Project) -> bool {
    project
        .extra_fields
        .remove(SPECTRAL_REPAIR_EXTENSION_KEY)
        .is_some()
}
