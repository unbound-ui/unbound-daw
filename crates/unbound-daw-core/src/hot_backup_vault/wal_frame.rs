use serde::{Deserialize, Serialize};

use crate::hot_backup_vault::HOT_BACKUP_SCHEMA_V1;
use crate::hot_backup_vault::crc32c::{crc32c_update, fnv1a_64};
use crate::hot_backup_vault::error::HotBackupError;

pub const WAL_FRAME_MAGIC: [u8; 4] = *b"UWAL";
pub const WAL_FRAME_HEADER_BYTES: usize = 32;
pub const WAL_FRAME_FOOTER_BYTES: usize = 4;
pub const WAL_FRAME_OVERHEAD_BYTES: usize = WAL_FRAME_HEADER_BYTES + WAL_FRAME_FOOTER_BYTES;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalDeltaFrame {
    pub magic: [u8; 4],
    pub schema_version: u32,
    pub lsn: u64,
    pub prev_crc32c: u32,
    pub payload: Vec<u8>,
    pub payload_fnv64: u64,
    pub frame_crc32c: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WalStreamScanResult {
    pub valid_frames: Vec<WalDeltaFrame>,
    pub discarded_tail_bytes: u64,
    pub tail_truncated: bool,
}

impl WalDeltaFrame {
    pub fn new(lsn: u64, prev_crc32c: u32, payload: Vec<u8>) -> Result<Self, HotBackupError> {
        if payload.is_empty() {
            return Err(HotBackupError::EmptyPayload);
        }
        if payload.len() > u32::MAX as usize {
            return Err(HotBackupError::PayloadExceedsBudget {
                required_bytes: payload.len() as u64,
                max_total_bytes: u64::from(u32::MAX),
            });
        }
        let payload_fnv64 = fnv1a_64(&payload);
        let mut frame = Self {
            magic: WAL_FRAME_MAGIC,
            schema_version: HOT_BACKUP_SCHEMA_V1,
            lsn,
            prev_crc32c,
            payload,
            payload_fnv64,
            frame_crc32c: 0,
        };
        frame.frame_crc32c = frame.compute_frame_crc32c();
        Ok(frame)
    }

    pub fn encoded_len(&self) -> usize {
        WAL_FRAME_OVERHEAD_BYTES.saturating_add(self.payload.len())
    }

    pub fn compute_frame_crc32c(&self) -> u32 {
        let mut header = [0_u8; WAL_FRAME_HEADER_BYTES];
        header[0..4].copy_from_slice(&self.magic);
        header[4..8].copy_from_slice(&self.schema_version.to_le_bytes());
        header[8..16].copy_from_slice(&self.lsn.to_le_bytes());
        header[16..20].copy_from_slice(&self.prev_crc32c.to_le_bytes());
        let payload_len = u32::try_from(self.payload.len()).unwrap_or(u32::MAX);
        header[20..24].copy_from_slice(&payload_len.to_le_bytes());
        header[24..32].copy_from_slice(&self.payload_fnv64.to_le_bytes());
        let crc = crc32c_update(0, &header);
        crc32c_update(crc, &self.payload)
    }

    pub fn verify(
        &self,
        expected_prev_crc32c: u32,
        frame_index: usize,
    ) -> Result<(), HotBackupError> {
        if self.magic != WAL_FRAME_MAGIC {
            return Err(HotBackupError::InvalidMagic {
                expected: WAL_FRAME_MAGIC,
                actual: self.magic,
            });
        }
        if self.schema_version != HOT_BACKUP_SCHEMA_V1 {
            return Err(HotBackupError::UnsupportedSchemaVersion(
                self.schema_version,
            ));
        }
        if self.payload.is_empty() {
            return Err(HotBackupError::EmptyPayload);
        }
        if self.prev_crc32c != expected_prev_crc32c {
            return Err(HotBackupError::WalChainBroken {
                frame_index,
                expected_prev_crc32c,
                actual_prev_crc32c: self.prev_crc32c,
            });
        }
        let actual_fnv64 = fnv1a_64(&self.payload);
        if actual_fnv64 != self.payload_fnv64 {
            return Err(HotBackupError::Fnv64Mismatch {
                expected_fnv64: self.payload_fnv64,
                actual_fnv64,
            });
        }
        let actual_crc32c = self.compute_frame_crc32c();
        if actual_crc32c != self.frame_crc32c {
            return Err(HotBackupError::ChecksumMismatch {
                expected_crc32c: self.frame_crc32c,
                actual_crc32c,
            });
        }
        Ok(())
    }

    pub fn encode_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.encoded_len());
        out.extend_from_slice(&self.magic);
        out.extend_from_slice(&self.schema_version.to_le_bytes());
        out.extend_from_slice(&self.lsn.to_le_bytes());
        out.extend_from_slice(&self.prev_crc32c.to_le_bytes());
        let payload_len = u32::try_from(self.payload.len()).unwrap_or(u32::MAX);
        out.extend_from_slice(&payload_len.to_le_bytes());
        out.extend_from_slice(&self.payload_fnv64.to_le_bytes());
        out.extend_from_slice(&self.payload);
        out.extend_from_slice(&self.frame_crc32c.to_le_bytes());
        out
    }

    pub fn decode_bytes(bytes: &[u8]) -> Result<(Self, usize), HotBackupError> {
        if bytes.len() < WAL_FRAME_OVERHEAD_BYTES {
            return Err(HotBackupError::FrameTruncated {
                expected_bytes: WAL_FRAME_OVERHEAD_BYTES,
                actual_bytes: bytes.len(),
            });
        }
        let mut magic = [0_u8; 4];
        magic.copy_from_slice(&bytes[0..4]);
        if magic != WAL_FRAME_MAGIC {
            return Err(HotBackupError::InvalidMagic {
                expected: WAL_FRAME_MAGIC,
                actual: magic,
            });
        }
        let schema_version = read_u32_le(bytes, 4)?;
        if schema_version != HOT_BACKUP_SCHEMA_V1 {
            return Err(HotBackupError::UnsupportedSchemaVersion(schema_version));
        }
        let lsn = read_u64_le(bytes, 8)?;
        let prev_crc32c = read_u32_le(bytes, 16)?;
        let payload_len = read_u32_le(bytes, 20)? as usize;
        let payload_fnv64 = read_u64_le(bytes, 24)?;
        let total_len = WAL_FRAME_HEADER_BYTES
            .checked_add(payload_len)
            .and_then(|v| v.checked_add(WAL_FRAME_FOOTER_BYTES))
            .ok_or(HotBackupError::FrameTruncated {
                expected_bytes: usize::MAX,
                actual_bytes: bytes.len(),
            })?;
        if bytes.len() < total_len {
            return Err(HotBackupError::FrameTruncated {
                expected_bytes: total_len,
                actual_bytes: bytes.len(),
            });
        }
        let payload_end = WAL_FRAME_HEADER_BYTES + payload_len;
        let payload = bytes[WAL_FRAME_HEADER_BYTES..payload_end].to_vec();
        let frame_crc32c = read_u32_le(bytes, payload_end)?;
        let frame = Self {
            magic,
            schema_version,
            lsn,
            prev_crc32c,
            payload,
            payload_fnv64,
            frame_crc32c,
        };
        Ok((frame, total_len))
    }
}

pub fn decode_wal_stream_with_tail_recovery(
    stream: &[u8],
    initial_prev_crc32c: u32,
    min_exclusive_lsn: u64,
) -> WalStreamScanResult {
    let mut offset = 0_usize;
    let mut expected_prev_crc32c = initial_prev_crc32c;
    let mut last_lsn = min_exclusive_lsn;
    let mut valid_frames = Vec::new();
    let mut tail_truncated = false;
    let mut discarded_tail_bytes = 0_u64;

    while offset < stream.len() {
        let remaining = &stream[offset..];
        let frame_index = valid_frames.len();
        match WalDeltaFrame::decode_bytes(remaining) {
            Ok((frame, consumed)) => {
                if frame.lsn <= last_lsn {
                    tail_truncated = true;
                    discarded_tail_bytes = remaining.len() as u64;
                    break;
                }
                if frame.verify(expected_prev_crc32c, frame_index).is_err() {
                    tail_truncated = true;
                    discarded_tail_bytes = remaining.len() as u64;
                    break;
                }
                expected_prev_crc32c = frame.frame_crc32c;
                last_lsn = frame.lsn;
                valid_frames.push(frame);
                offset += consumed;
            }
            Err(_) => {
                tail_truncated = true;
                discarded_tail_bytes = remaining.len() as u64;
                break;
            }
        }
    }

    WalStreamScanResult {
        valid_frames,
        discarded_tail_bytes,
        tail_truncated,
    }
}

pub fn validate_wal_frames_prefix(
    frames: &[WalDeltaFrame],
    initial_prev_crc32c: u32,
) -> (usize, u64) {
    let mut expected_prev_crc32c = initial_prev_crc32c;
    let mut last_lsn: Option<u64> = None;
    let mut valid_count = 0_usize;
    let mut discarded_bytes = 0_u64;

    for (idx, frame) in frames.iter().enumerate() {
        let monotonic_ok = match last_lsn {
            Some(prev) => frame.lsn > prev,
            None => true,
        };
        if monotonic_ok && frame.verify(expected_prev_crc32c, idx).is_ok() {
            expected_prev_crc32c = frame.frame_crc32c;
            last_lsn = Some(frame.lsn);
            valid_count += 1;
        } else {
            for tail_frame in &frames[idx..] {
                discarded_bytes = discarded_bytes.saturating_add(tail_frame.encoded_len() as u64);
            }
            break;
        }
    }

    (valid_count, discarded_bytes)
}

fn read_u32_le(bytes: &[u8], offset: usize) -> Result<u32, HotBackupError> {
    let end = offset
        .checked_add(4)
        .ok_or(HotBackupError::FrameTruncated {
            expected_bytes: usize::MAX,
            actual_bytes: bytes.len(),
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(HotBackupError::FrameTruncated {
            expected_bytes: end,
            actual_bytes: bytes.len(),
        })?;
    let mut buf = [0_u8; 4];
    buf.copy_from_slice(slice);
    Ok(u32::from_le_bytes(buf))
}

fn read_u64_le(bytes: &[u8], offset: usize) -> Result<u64, HotBackupError> {
    let end = offset
        .checked_add(8)
        .ok_or(HotBackupError::FrameTruncated {
            expected_bytes: usize::MAX,
            actual_bytes: bytes.len(),
        })?;
    let slice = bytes
        .get(offset..end)
        .ok_or(HotBackupError::FrameTruncated {
            expected_bytes: end,
            actual_bytes: bytes.len(),
        })?;
    let mut buf = [0_u8; 8];
    buf.copy_from_slice(slice);
    Ok(u64::from_le_bytes(buf))
}
