use serde::{Deserialize, Serialize};

use super::crc32c::{crc32c, sha256};
use super::error::UdawStorageError;
use crate::persistence::ProjectEnvelope;

pub const UDAW_MAGIC: [u8; 8] = *b"UDAW\0\x01\0\0";
pub const UDAW_CONTAINER_VERSION_V1: u16 = 1;
pub const UDAW_HEADER_BYTES: usize = 68;
pub const UDAW_FLAG_NONE: u32 = 0;
pub const UDAW_FLAG_JSON_UTF8: u32 = 1 << 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct UdawContainerHeader {
    pub magic: [u8; 8],
    pub container_version: u16,
    pub schema_version: u32,
    pub flags: u32,
    pub payload_len: u64,
    pub payload_crc32c: u32,
    pub payload_sha256: [u8; 32],
    pub header_crc32c: u32,
}

impl UdawContainerHeader {
    pub fn build(schema_version: u32, flags: u32, payload: &[u8]) -> Self {
        let payload_len = payload.len() as u64;
        let payload_crc32c = crc32c(payload);
        let payload_sha256 = sha256(payload);
        let mut header = Self {
            magic: UDAW_MAGIC,
            container_version: UDAW_CONTAINER_VERSION_V1,
            schema_version,
            flags,
            payload_len,
            payload_crc32c,
            payload_sha256,
            header_crc32c: 0,
        };
        let prefix = header.encode_prefix_bytes();
        header.header_crc32c = crc32c(&prefix);
        header
    }

    pub fn encode_bytes(&self) -> [u8; UDAW_HEADER_BYTES] {
        let prefix = self.encode_prefix_bytes();
        let mut out = [0_u8; UDAW_HEADER_BYTES];
        out[0..64].copy_from_slice(&prefix);
        out[64..68].copy_from_slice(&self.header_crc32c.to_le_bytes());
        out
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<Self, UdawStorageError> {
        if bytes.len() < UDAW_HEADER_BYTES {
            return Err(UdawStorageError::HeaderTruncated {
                actual: bytes.len(),
                required: UDAW_HEADER_BYTES,
            });
        }

        let mut magic = [0_u8; 8];
        magic.copy_from_slice(&bytes[0..8]);
        if magic != UDAW_MAGIC {
            return Err(UdawStorageError::InvalidMagic { found: magic });
        }

        let expected_header_crc = u32::from_le_bytes([bytes[64], bytes[65], bytes[66], bytes[67]]);
        let actual_header_crc = crc32c(&bytes[0..64]);
        if actual_header_crc != expected_header_crc {
            return Err(UdawStorageError::HeaderChecksumMismatch {
                expected: expected_header_crc,
                actual: actual_header_crc,
            });
        }

        let container_version = u16::from_le_bytes([bytes[8], bytes[9]]);
        if container_version != UDAW_CONTAINER_VERSION_V1 {
            return Err(UdawStorageError::UnsupportedContainerVersion {
                found: container_version,
                supported: UDAW_CONTAINER_VERSION_V1,
            });
        }

        let reserved = u16::from_le_bytes([bytes[10], bytes[11]]);
        if reserved != 0 {
            return Err(UdawStorageError::InvalidReservedHeaderField { found: reserved });
        }

        let schema_version = u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]);
        let flags = u32::from_le_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
        let payload_len = u64::from_le_bytes([
            bytes[20], bytes[21], bytes[22], bytes[23], bytes[24], bytes[25], bytes[26], bytes[27],
        ]);
        let payload_crc32c = u32::from_le_bytes([bytes[28], bytes[29], bytes[30], bytes[31]]);
        let mut payload_sha256 = [0_u8; 32];
        payload_sha256.copy_from_slice(&bytes[32..64]);

        Ok(Self {
            magic,
            container_version,
            schema_version,
            flags,
            payload_len,
            payload_crc32c,
            payload_sha256,
            header_crc32c: expected_header_crc,
        })
    }

    fn encode_prefix_bytes(&self) -> [u8; 64] {
        let mut prefix = [0_u8; 64];
        prefix[0..8].copy_from_slice(&self.magic);
        prefix[8..10].copy_from_slice(&self.container_version.to_le_bytes());
        prefix[10..12].copy_from_slice(&0_u16.to_le_bytes());
        prefix[12..16].copy_from_slice(&self.schema_version.to_le_bytes());
        prefix[16..20].copy_from_slice(&self.flags.to_le_bytes());
        prefix[20..28].copy_from_slice(&self.payload_len.to_le_bytes());
        prefix[28..32].copy_from_slice(&self.payload_crc32c.to_le_bytes());
        prefix[32..64].copy_from_slice(&self.payload_sha256);
        prefix
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UdawContainerFrame {
    pub header: UdawContainerHeader,
    pub payload: Vec<u8>,
}

pub fn is_udaw_container(bytes: &[u8]) -> bool {
    bytes.len() >= UDAW_MAGIC.len() && bytes[..UDAW_MAGIC.len()] == UDAW_MAGIC
}

pub fn encode_container(schema_version: u32, flags: u32, payload: &[u8]) -> Vec<u8> {
    let header = UdawContainerHeader::build(schema_version, flags, payload);
    let mut out = Vec::with_capacity(UDAW_HEADER_BYTES.saturating_add(payload.len()));
    out.extend_from_slice(&header.encode_bytes());
    out.extend_from_slice(payload);
    out
}

pub fn decode_container(
    bytes: &[u8],
    max_read_bytes: u64,
) -> Result<UdawContainerFrame, UdawStorageError> {
    let total_len = bytes.len() as u64;
    if total_len > max_read_bytes {
        return Err(UdawStorageError::PayloadTooLarge {
            actual: total_len,
            limit: max_read_bytes,
        });
    }

    let header = UdawContainerHeader::decode_bytes(bytes)?;
    let payload_slice = &bytes[UDAW_HEADER_BYTES..];
    let actual_payload_len = payload_slice.len() as u64;

    if actual_payload_len < header.payload_len {
        return Err(UdawStorageError::PayloadTruncated {
            expected: header.payload_len,
            actual: actual_payload_len,
        });
    }
    if actual_payload_len > header.payload_len {
        return Err(UdawStorageError::TrailingBytes {
            expected: header.payload_len,
            actual: actual_payload_len,
        });
    }

    let actual_crc32c = crc32c(payload_slice);
    let actual_sha256 = sha256(payload_slice);
    if actual_crc32c != header.payload_crc32c || actual_sha256 != header.payload_sha256 {
        return Err(UdawStorageError::ChecksumMismatch {
            expected_crc32c: header.payload_crc32c,
            actual_crc32c,
            expected_sha256: header.payload_sha256,
            actual_sha256,
        });
    }

    Ok(UdawContainerFrame {
        header,
        payload: payload_slice.to_vec(),
    })
}

pub fn encode_envelope_to_container(
    envelope: &ProjectEnvelope,
) -> Result<Vec<u8>, UdawStorageError> {
    let mut json = serde_json::to_string_pretty(envelope)?;
    json.push('\n');
    Ok(encode_container(
        envelope.schema_version,
        UDAW_FLAG_JSON_UTF8,
        json.as_bytes(),
    ))
}
