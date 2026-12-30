use serde::{Deserialize, Serialize};

use crate::bus::Transaction;
use crate::id::ProjectRevision;

use super::error::WalError;

pub const WAL_FRAME_MAGIC: [u8; 4] = *b"UWAL";
pub const WAL_FRAME_HEADER_BYTES: usize = 33;
const CRC32C_POLY_REFLECTED: u32 = 0x82F6_3B78;

const fn build_crc32c_table() -> [u32; 256] {
    let mut table = [0_u32; 256];
    let mut i = 0_usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0_u8;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32C_POLY_REFLECTED;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
}

const CRC32C_TABLE: [u32; 256] = build_crc32c_table();

pub fn crc32c_update(seed: u32, bytes: &[u8]) -> u32 {
    let mut crc = !seed;
    for &byte in bytes {
        let idx = ((crc ^ u32::from(byte)) & 0xFF) as usize;
        crc = (crc >> 8) ^ CRC32C_TABLE[idx];
    }
    !crc
}

pub fn crc32c(bytes: &[u8]) -> u32 {
    crc32c_update(0, bytes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[repr(u8)]
pub enum WalRecordKind {
    TxCommit = 1,
    CheckpointMarker = 2,
    CleanShutdownMarker = 3,
}

impl WalRecordKind {
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    pub const fn from_u8(raw: u8) -> Result<Self, WalError> {
        match raw {
            1 => Ok(Self::TxCommit),
            2 => Ok(Self::CheckpointMarker),
            3 => Ok(Self::CleanShutdownMarker),
            _ => Err(WalError::UnknownRecordKind { raw }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TxCommitPayload {
    pub revision: ProjectRevision,
    pub transaction: Transaction,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CheckpointMarkerPayload {
    pub checkpoint_seq: u64,
    pub base_revision: ProjectRevision,
    pub last_included_lsn: u64,
    pub snapshot_file: String,
    pub snapshot_crc32c: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CleanShutdownPayload {
    pub final_revision: ProjectRevision,
    pub final_lsn: u64,
    pub checkpoint_seq: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum WalRecordPayload {
    TxCommit(TxCommitPayload),
    CheckpointMarker(CheckpointMarkerPayload),
    CleanShutdownMarker(CleanShutdownPayload),
}

impl WalRecordPayload {
    pub const fn kind(&self) -> WalRecordKind {
        match self {
            Self::TxCommit(_) => WalRecordKind::TxCommit,
            Self::CheckpointMarker(_) => WalRecordKind::CheckpointMarker,
            Self::CleanShutdownMarker(_) => WalRecordKind::CleanShutdownMarker,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalRecordFrame {
    pub magic: [u8; 4],
    pub lsn: u64,
    pub base_checkpoint_seq: u64,
    pub prev_frame_crc32c: u32,
    pub record_kind: WalRecordKind,
    pub payload_len: u32,
    pub frame_crc32c: u32,
    pub payload: Vec<u8>,
}

impl WalRecordFrame {
    pub fn from_payload(
        lsn: u64,
        base_checkpoint_seq: u64,
        prev_frame_crc32c: u32,
        payload: &WalRecordPayload,
    ) -> Result<Self, WalError> {
        let mut payload_bytes = Vec::new();
        serialize_payload_into(payload, &mut payload_bytes)?;
        Self::from_raw_payload(
            lsn,
            base_checkpoint_seq,
            prev_frame_crc32c,
            payload.kind(),
            payload_bytes,
        )
    }

    pub fn from_raw_payload(
        lsn: u64,
        base_checkpoint_seq: u64,
        prev_frame_crc32c: u32,
        record_kind: WalRecordKind,
        payload: Vec<u8>,
    ) -> Result<Self, WalError> {
        let payload_len = u32::try_from(payload.len()).map_err(|_| WalError::PayloadTooLarge {
            len: payload.len(),
            max: u32::MAX,
        })?;
        let header_prefix = encode_header_prefix(
            WAL_FRAME_MAGIC,
            lsn,
            base_checkpoint_seq,
            prev_frame_crc32c,
            record_kind,
            payload_len,
        );
        let frame_crc32c = compute_frame_crc32c(&header_prefix, &payload);
        Ok(Self {
            magic: WAL_FRAME_MAGIC,
            lsn,
            base_checkpoint_seq,
            prev_frame_crc32c,
            record_kind,
            payload_len,
            frame_crc32c,
            payload,
        })
    }

    pub fn encode_into(&self, out: &mut Vec<u8>) {
        let header_prefix = encode_header_prefix(
            self.magic,
            self.lsn,
            self.base_checkpoint_seq,
            self.prev_frame_crc32c,
            self.record_kind,
            self.payload_len,
        );
        out.reserve(WAL_FRAME_HEADER_BYTES.saturating_add(self.payload.len()));
        out.extend_from_slice(&header_prefix);
        out.extend_from_slice(&self.frame_crc32c.to_le_bytes());
        out.extend_from_slice(&self.payload);
    }

    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.encoded_len());
        self.encode_into(&mut out);
        out
    }

    pub fn encoded_len(&self) -> usize {
        WAL_FRAME_HEADER_BYTES.saturating_add(self.payload.len())
    }

    pub fn verify_crc(&self) -> Result<(), WalError> {
        let header_prefix = encode_header_prefix(
            self.magic,
            self.lsn,
            self.base_checkpoint_seq,
            self.prev_frame_crc32c,
            self.record_kind,
            self.payload_len,
        );
        let actual = compute_frame_crc32c(&header_prefix, &self.payload);
        if actual != self.frame_crc32c {
            return Err(WalError::FrameChecksumMismatch {
                lsn: self.lsn,
                expected: self.frame_crc32c,
                actual,
            });
        }
        Ok(())
    }

    pub fn decode_at(bytes: &[u8], offset: usize) -> Result<(Self, usize), WalError> {
        let remaining = bytes.get(offset..).ok_or(WalError::FrameHeaderTruncated {
            available: 0,
            required: WAL_FRAME_HEADER_BYTES,
        })?;
        if remaining.len() < WAL_FRAME_HEADER_BYTES {
            return Err(WalError::FrameHeaderTruncated {
                available: remaining.len(),
                required: WAL_FRAME_HEADER_BYTES,
            });
        }

        let magic = [remaining[0], remaining[1], remaining[2], remaining[3]];
        if magic != WAL_FRAME_MAGIC {
            return Err(WalError::InvalidFrameMagic { found: magic });
        }

        let lsn = u64::from_le_bytes([
            remaining[4],
            remaining[5],
            remaining[6],
            remaining[7],
            remaining[8],
            remaining[9],
            remaining[10],
            remaining[11],
        ]);
        let base_checkpoint_seq = u64::from_le_bytes([
            remaining[12],
            remaining[13],
            remaining[14],
            remaining[15],
            remaining[16],
            remaining[17],
            remaining[18],
            remaining[19],
        ]);
        let prev_frame_crc32c =
            u32::from_le_bytes([remaining[20], remaining[21], remaining[22], remaining[23]]);
        let record_kind = WalRecordKind::from_u8(remaining[24])?;
        let payload_len =
            u32::from_le_bytes([remaining[25], remaining[26], remaining[27], remaining[28]]);
        let frame_crc32c =
            u32::from_le_bytes([remaining[29], remaining[30], remaining[31], remaining[32]]);

        let payload_len_usize =
            usize::try_from(payload_len).map_err(|_| WalError::FramePayloadTruncated {
                lsn,
                expected: usize::MAX,
                available: remaining.len().saturating_sub(WAL_FRAME_HEADER_BYTES),
            })?;
        let payload_end = WAL_FRAME_HEADER_BYTES
            .checked_add(payload_len_usize)
            .ok_or(WalError::FramePayloadTruncated {
                lsn,
                expected: payload_len_usize,
                available: remaining.len().saturating_sub(WAL_FRAME_HEADER_BYTES),
            })?;
        if remaining.len() < payload_end {
            return Err(WalError::FramePayloadTruncated {
                lsn,
                expected: payload_len_usize,
                available: remaining.len().saturating_sub(WAL_FRAME_HEADER_BYTES),
            });
        }

        let payload = remaining[WAL_FRAME_HEADER_BYTES..payload_end].to_vec();
        let frame = Self {
            magic,
            lsn,
            base_checkpoint_seq,
            prev_frame_crc32c,
            record_kind,
            payload_len,
            frame_crc32c,
            payload,
        };
        frame.verify_crc()?;
        Ok((frame, offset.saturating_add(payload_end)))
    }

    pub fn decode_payload(&self) -> Result<WalRecordPayload, WalError> {
        match self.record_kind {
            WalRecordKind::TxCommit => {
                let parsed: TxCommitPayload = serde_json::from_slice(&self.payload)?;
                Ok(WalRecordPayload::TxCommit(parsed))
            }
            WalRecordKind::CheckpointMarker => {
                let parsed: CheckpointMarkerPayload = serde_json::from_slice(&self.payload)?;
                Ok(WalRecordPayload::CheckpointMarker(parsed))
            }
            WalRecordKind::CleanShutdownMarker => {
                let parsed: CleanShutdownPayload = serde_json::from_slice(&self.payload)?;
                Ok(WalRecordPayload::CleanShutdownMarker(parsed))
            }
        }
    }
}

pub fn encode_frame_into_buffers(
    lsn: u64,
    base_checkpoint_seq: u64,
    prev_frame_crc32c: u32,
    record_kind: WalRecordKind,
    payload_buf: &[u8],
    frame_buf: &mut Vec<u8>,
) -> Result<u32, WalError> {
    let payload_len = u32::try_from(payload_buf.len()).map_err(|_| WalError::PayloadTooLarge {
        len: payload_buf.len(),
        max: u32::MAX,
    })?;
    let header_prefix = encode_header_prefix(
        WAL_FRAME_MAGIC,
        lsn,
        base_checkpoint_seq,
        prev_frame_crc32c,
        record_kind,
        payload_len,
    );
    let frame_crc32c = compute_frame_crc32c(&header_prefix, payload_buf);
    frame_buf.clear();
    frame_buf.reserve(WAL_FRAME_HEADER_BYTES.saturating_add(payload_buf.len()));
    frame_buf.extend_from_slice(&header_prefix);
    frame_buf.extend_from_slice(&frame_crc32c.to_le_bytes());
    frame_buf.extend_from_slice(payload_buf);
    Ok(frame_crc32c)
}

pub fn serialize_payload_into(
    payload: &WalRecordPayload,
    out: &mut Vec<u8>,
) -> Result<(), WalError> {
    out.clear();
    match payload {
        WalRecordPayload::TxCommit(inner) => serde_json::to_writer(out, inner)?,
        WalRecordPayload::CheckpointMarker(inner) => serde_json::to_writer(out, inner)?,
        WalRecordPayload::CleanShutdownMarker(inner) => serde_json::to_writer(out, inner)?,
    }
    Ok(())
}

pub fn peek_lsn_if_valid_magic(bytes: &[u8], offset: usize) -> Option<u64> {
    let remaining = bytes.get(offset..)?;
    if remaining.len() < 12 {
        return None;
    }
    if remaining[0..4] != WAL_FRAME_MAGIC {
        return None;
    }
    Some(u64::from_le_bytes([
        remaining[4],
        remaining[5],
        remaining[6],
        remaining[7],
        remaining[8],
        remaining[9],
        remaining[10],
        remaining[11],
    ]))
}

fn encode_header_prefix(
    magic: [u8; 4],
    lsn: u64,
    base_checkpoint_seq: u64,
    prev_frame_crc32c: u32,
    record_kind: WalRecordKind,
    payload_len: u32,
) -> [u8; 29] {
    let mut header = [0_u8; 29];
    header[0..4].copy_from_slice(&magic);
    header[4..12].copy_from_slice(&lsn.to_le_bytes());
    header[12..20].copy_from_slice(&base_checkpoint_seq.to_le_bytes());
    header[20..24].copy_from_slice(&prev_frame_crc32c.to_le_bytes());
    header[24] = record_kind.as_u8();
    header[25..29].copy_from_slice(&payload_len.to_le_bytes());
    header
}

fn compute_frame_crc32c(header_prefix: &[u8; 29], payload: &[u8]) -> u32 {
    let header_crc = crc32c_update(0, header_prefix);
    crc32c_update(header_crc, payload)
}
