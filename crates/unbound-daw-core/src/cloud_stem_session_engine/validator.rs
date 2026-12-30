use std::collections::BTreeSet;

use crate::error::CloudStemSessionError;
use crate::types::{CloudStemSession, SessionSummary};
use crate::{
    CLOUD_STEM_SCHEMA_VERSION, MAX_CHANNEL_COUNT, MAX_COLLAB_RECIPIENTS, MAX_STEM_CHUNK_COUNT,
};

pub fn is_valid_lowercase_hex(value: &str, min_len: usize) -> bool {
    if value.len() < min_len || value.len() % 2 != 0 {
        return false;
    }
    value
        .bytes()
        .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub fn compute_session_integrity_tag_hex(session: &CloudStemSession) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    hash = fnv1a_update(hash, &session.schema_version.to_le_bytes());
    hash = fnv1a_update(hash, session.session_id.as_bytes());
    hash = fnv1a_update(hash, &[0]);
    hash = fnv1a_update(hash, session.project_id.as_bytes());
    hash = fnv1a_update(hash, &[0]);
    hash = fnv1a_update(hash, session.stem_name.as_bytes());
    hash = fnv1a_update(hash, &[0]);
    hash = fnv1a_update(hash, session.cipher_suite.as_str().as_bytes());
    hash = fnv1a_update(hash, session.state.as_str().as_bytes());
    hash = fnv1a_update(hash, &session.sample_rate_hz.to_le_bytes());
    hash = fnv1a_update(hash, &session.channel_count.to_le_bytes());
    hash = fnv1a_update(hash, &session.total_frames.to_le_bytes());
    hash = fnv1a_update(hash, &session.session_revision.to_le_bytes());
    for (map_key, env) in &session.recipients {
        hash = fnv1a_update(hash, map_key.as_bytes());
        hash = fnv1a_update(hash, env.key_id.as_bytes());
        hash = fnv1a_update(hash, env.role.as_str().as_bytes());
        hash = fnv1a_update(hash, env.wrapped_key_hex.as_bytes());
        hash = fnv1a_update(hash, &env.expires_at_unix_sec.to_le_bytes());
        hash = fnv1a_update(hash, &[u8::from(env.allow_download_raw)]);
        hash = fnv1a_update(hash, &[u8::from(env.allow_export_review_bundle)]);
    }
    for chunk in &session.chunks {
        hash = fnv1a_update(hash, &chunk.chunk_index.to_le_bytes());
        hash = fnv1a_update(hash, &chunk.byte_offset.to_le_bytes());
        hash = fnv1a_update(hash, &chunk.byte_len.to_le_bytes());
        hash = fnv1a_update(hash, &chunk.frame_start.to_le_bytes());
        hash = fnv1a_update(hash, &chunk.frame_len.to_le_bytes());
        hash = fnv1a_update(hash, &chunk.expected_crc32c.to_le_bytes());
        hash = fnv1a_update(hash, chunk.expected_digest_hex.as_bytes());
        hash = fnv1a_update(hash, chunk.nonce_hex.as_bytes());
    }
    format!("{hash:016x}")
}

pub fn validate_session(session: &CloudStemSession) -> Result<(), CloudStemSessionError> {
    if session.schema_version != CLOUD_STEM_SCHEMA_VERSION {
        return Err(CloudStemSessionError::UnsupportedSchemaVersion(
            session.schema_version,
        ));
    }
    if session.session_id.trim().is_empty() {
        return Err(CloudStemSessionError::EmptyField("session_id"));
    }
    if session.project_id.trim().is_empty() {
        return Err(CloudStemSessionError::EmptyField("project_id"));
    }
    if session.stem_name.trim().is_empty() {
        return Err(CloudStemSessionError::EmptyField("stem_name"));
    }
    if session.sample_rate_hz == 0 {
        return Err(CloudStemSessionError::InvalidSampleRate(
            session.sample_rate_hz,
        ));
    }
    if session.channel_count == 0 || session.channel_count > MAX_CHANNEL_COUNT {
        return Err(CloudStemSessionError::InvalidChannelCount(
            session.channel_count,
        ));
    }
    if session.recipients.len() > MAX_COLLAB_RECIPIENTS {
        return Err(CloudStemSessionError::TooManyRecipients {
            count: session.recipients.len(),
            max: MAX_COLLAB_RECIPIENTS,
        });
    }
    if session.chunks.len() > MAX_STEM_CHUNK_COUNT {
        return Err(CloudStemSessionError::TooManyChunks {
            count: session.chunks.len(),
            max: MAX_STEM_CHUNK_COUNT,
        });
    }

    for (map_key, env) in &session.recipients {
        if map_key.trim().is_empty() || env.recipient_id.trim().is_empty() {
            return Err(CloudStemSessionError::EmptyField("recipient_id"));
        }
        if map_key != &env.recipient_id {
            return Err(CloudStemSessionError::CodecError(format!(
                "协作者键名与字段不一致：{map_key}"
            )));
        }
        if env.key_id.trim().is_empty() {
            return Err(CloudStemSessionError::EmptyField("key_id"));
        }
        if !is_valid_lowercase_hex(&env.wrapped_key_hex, 16) {
            return Err(CloudStemSessionError::InvalidHex {
                field: "wrapped_key_hex",
                value: env.wrapped_key_hex.clone(),
            });
        }
    }

    let mut seen_indices = BTreeSet::new();
    let mut expected_byte_offset: u64 = 0;
    let mut expected_frame_start: u64 = 0;

    for chunk in &session.chunks {
        if !seen_indices.insert(chunk.chunk_index) {
            return Err(CloudStemSessionError::DuplicateChunkIndex(
                chunk.chunk_index,
            ));
        }
        if chunk.byte_len == 0 || chunk.frame_len == 0 {
            return Err(CloudStemSessionError::ZeroChunkLength(chunk.chunk_index));
        }
        if chunk.byte_offset != expected_byte_offset {
            return Err(CloudStemSessionError::NonContiguousByteRange {
                chunk_index: chunk.chunk_index,
                expected: expected_byte_offset,
                actual: chunk.byte_offset,
            });
        }
        if chunk.frame_start != expected_frame_start {
            return Err(CloudStemSessionError::NonContiguousFrameRange {
                chunk_index: chunk.chunk_index,
                expected: expected_frame_start,
                actual: chunk.frame_start,
            });
        }
        if !is_valid_lowercase_hex(&chunk.expected_digest_hex, 16) {
            return Err(CloudStemSessionError::InvalidHex {
                field: "expected_digest_hex",
                value: chunk.expected_digest_hex.clone(),
            });
        }
        if !is_valid_lowercase_hex(&chunk.nonce_hex, 16) {
            return Err(CloudStemSessionError::InvalidHex {
                field: "nonce_hex",
                value: chunk.nonce_hex.clone(),
            });
        }
        expected_byte_offset = expected_byte_offset
            .checked_add(chunk.byte_len)
            .ok_or(CloudStemSessionError::NumericOverflow("byte_offset"))?;
        expected_frame_start = expected_frame_start
            .checked_add(chunk.frame_len)
            .ok_or(CloudStemSessionError::NumericOverflow("frame_start"))?;
    }

    if !session.chunks.is_empty() && expected_frame_start != session.total_frames {
        return Err(CloudStemSessionError::TotalFramesMismatch {
            expected: session.total_frames,
            actual: expected_frame_start,
        });
    }

    Ok(())
}

pub fn summarize_session(
    session: &CloudStemSession,
) -> Result<SessionSummary, CloudStemSessionError> {
    validate_session(session)?;
    let mut total_bytes: u64 = 0;
    for chunk in &session.chunks {
        total_bytes = total_bytes
            .checked_add(chunk.byte_len)
            .ok_or(CloudStemSessionError::NumericOverflow("total_bytes"))?;
    }
    Ok(SessionSummary {
        session_id: session.session_id.clone(),
        stem_name: session.stem_name.clone(),
        state_label_zh: session.state.label_zh(),
        cipher_label_zh: session.cipher_suite.label_zh(),
        recipient_count: session.recipients.len(),
        chunk_count: session.chunks.len(),
        total_bytes,
        total_frames: session.total_frames,
        session_revision: session.session_revision,
        integrity_tag_hex: compute_session_integrity_tag_hex(session),
    })
}
