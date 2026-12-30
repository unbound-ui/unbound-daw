use super::rigging_solver::solve_rigging_mechanics;
use super::types::{
    LINE_ARRAY_SCHEMA_VERSION, LineArrayRiggingDocument, LineArrayRiggingError,
    PersistedRiggingEnvelope,
};

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn encode_rigging_envelope(
    doc: &LineArrayRiggingDocument,
) -> Result<PersistedRiggingEnvelope, LineArrayRiggingError> {
    let _ = solve_rigging_mechanics(doc)?;
    let payload_canonical_json = serde_json::to_string(doc)
        .map_err(|err| LineArrayRiggingError::Serialization(err.to_string()))?;
    let fnv1a_checksum = fnv1a_64(payload_canonical_json.as_bytes());
    Ok(PersistedRiggingEnvelope {
        schema_version: LINE_ARRAY_SCHEMA_VERSION,
        payload_canonical_json,
        fnv1a_checksum,
    })
}

pub fn decode_rigging_envelope(
    envelope: &PersistedRiggingEnvelope,
) -> Result<LineArrayRiggingDocument, LineArrayRiggingError> {
    if envelope.schema_version != LINE_ARRAY_SCHEMA_VERSION {
        return Err(LineArrayRiggingError::SchemaVersionMismatch {
            expected: LINE_ARRAY_SCHEMA_VERSION,
            found: envelope.schema_version,
        });
    }
    let actual_checksum = fnv1a_64(envelope.payload_canonical_json.as_bytes());
    if actual_checksum != envelope.fnv1a_checksum {
        return Err(LineArrayRiggingError::ChecksumMismatch {
            expected: envelope.fnv1a_checksum,
            found: actual_checksum,
        });
    }
    let doc: LineArrayRiggingDocument = serde_json::from_str(&envelope.payload_canonical_json)
        .map_err(|err| LineArrayRiggingError::Serialization(err.to_string()))?;
    let _ = solve_rigging_mechanics(&doc)?;
    Ok(doc)
}
