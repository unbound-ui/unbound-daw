use std::collections::BTreeMap;

use super::types::{
    COLLAB_WIRE_MAGIC, COLLAB_WIRE_VERSION, CausalStamp, CollabEventPayload, CollabProtocolError,
    CollabWireEnvelope, MAX_STRING_BYTES, MAX_VECTOR_CLOCK_ENTRIES, ReviewThreadStatus,
    VectorClock,
};

const CRC32C_POLY_REVERSED: u32 = 0x82F6_3B78;
const FRAME_HEADER_LEN: usize = 4 + 2 + 4;
const FRAME_CHECKSUM_LEN: usize = 4;

const TAG_OPEN_THREAD: u8 = 1;
const TAG_APPEND_REPLY: u8 = 2;
const TAG_SET_THREAD_STATUS: u8 = 3;
const TAG_UPDATE_PRESENCE: u8 = 4;

pub trait CollabEventCodec {
    fn encode_envelope(env: &CollabWireEnvelope) -> Result<Vec<u8>, CollabProtocolError>;
    fn decode_envelope(bytes: &[u8]) -> Result<CollabWireEnvelope, CollabProtocolError>;
}

pub struct BinaryCollabCodec;

impl CollabEventCodec for BinaryCollabCodec {
    fn encode_envelope(env: &CollabWireEnvelope) -> Result<Vec<u8>, CollabProtocolError> {
        if env.protocol_version != COLLAB_WIRE_VERSION {
            return Err(CollabProtocolError::UnsupportedVersion(
                env.protocol_version,
            ));
        }

        let mut body = Vec::new();
        write_string(&mut body, &env.sender_id)?;
        write_u64(&mut body, env.causal.lamport);
        write_string(&mut body, &env.causal.peer_id)?;
        write_vector_clock(&mut body, &env.vector_clock)?;
        write_u64(&mut body, env.timestamp_unix_ms);
        write_payload(&mut body, &env.payload)?;

        let body_len = u32::try_from(body.len()).map_err(|_| {
            CollabProtocolError::SerializationFailed("wire payload exceeds u32 max".to_owned())
        })?;

        let mut frame = Vec::with_capacity(FRAME_HEADER_LEN + body.len() + FRAME_CHECKSUM_LEN);
        frame.extend_from_slice(&COLLAB_WIRE_MAGIC);
        frame.extend_from_slice(&env.protocol_version.to_le_bytes());
        frame.extend_from_slice(&body_len.to_le_bytes());
        frame.extend_from_slice(&body);

        let checksum = crc32c(&frame);
        frame.extend_from_slice(&checksum.to_le_bytes());
        Ok(frame)
    }

    fn decode_envelope(bytes: &[u8]) -> Result<CollabWireEnvelope, CollabProtocolError> {
        if bytes.len() < FRAME_HEADER_LEN + FRAME_CHECKSUM_LEN {
            return Err(CollabProtocolError::TruncatedFrame);
        }

        let magic = &bytes[..4];
        if magic != COLLAB_WIRE_MAGIC {
            return Err(CollabProtocolError::InvalidMagic);
        }

        let protocol_version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if protocol_version != COLLAB_WIRE_VERSION {
            return Err(CollabProtocolError::UnsupportedVersion(protocol_version));
        }

        let body_len = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]) as usize;
        let expected_total = FRAME_HEADER_LEN
            .checked_add(body_len)
            .and_then(|v| v.checked_add(FRAME_CHECKSUM_LEN))
            .ok_or(CollabProtocolError::TruncatedFrame)?;

        if bytes.len() != expected_total {
            return Err(CollabProtocolError::TruncatedFrame);
        }

        let checksum_offset = FRAME_HEADER_LEN + body_len;
        let stored_crc = u32::from_le_bytes([
            bytes[checksum_offset],
            bytes[checksum_offset + 1],
            bytes[checksum_offset + 2],
            bytes[checksum_offset + 3],
        ]);
        let computed_crc = crc32c(&bytes[..checksum_offset]);
        if stored_crc != computed_crc {
            return Err(CollabProtocolError::ChecksumMismatch);
        }

        let mut reader = SliceReader::new(&bytes[FRAME_HEADER_LEN..checksum_offset]);
        let sender_id = reader.read_string()?;
        let lamport = reader.read_u64()?;
        let peer_id = reader.read_string()?;
        let vector_clock = reader.read_vector_clock()?;
        let timestamp_unix_ms = reader.read_u64()?;
        let payload = read_payload(&mut reader)?;

        if !reader.is_empty() {
            return Err(CollabProtocolError::SerializationFailed(
                "unexpected trailing bytes in wire frame".to_owned(),
            ));
        }

        Ok(CollabWireEnvelope {
            protocol_version,
            sender_id,
            causal: CausalStamp { lamport, peer_id },
            vector_clock,
            timestamp_unix_ms,
            payload,
            crc32c: stored_crc,
        })
    }
}

pub fn compute_envelope_crc32c(env: &CollabWireEnvelope) -> Result<u32, CollabProtocolError> {
    let encoded = BinaryCollabCodec::encode_envelope(env)?;
    if encoded.len() < FRAME_CHECKSUM_LEN {
        return Err(CollabProtocolError::TruncatedFrame);
    }
    let idx = encoded.len() - FRAME_CHECKSUM_LEN;
    Ok(u32::from_le_bytes([
        encoded[idx],
        encoded[idx + 1],
        encoded[idx + 2],
        encoded[idx + 3],
    ]))
}

pub fn crc32c(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (CRC32C_POLY_REVERSED & mask);
        }
    }
    !crc
}

pub(crate) fn write_u8(out: &mut Vec<u8>, value: u8) {
    out.push(value);
}

pub(crate) fn write_bool(out: &mut Vec<u8>, value: bool) {
    out.push(u8::from(value));
}

pub(crate) fn write_u32(out: &mut Vec<u8>, value: u32) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn write_u64(out: &mut Vec<u8>, value: u64) {
    out.extend_from_slice(&value.to_le_bytes());
}

pub(crate) fn write_string(out: &mut Vec<u8>, value: &str) -> Result<(), CollabProtocolError> {
    if value.len() > MAX_STRING_BYTES {
        return Err(CollabProtocolError::CapacityExceeded {
            kind: "string_bytes",
            max: MAX_STRING_BYTES,
        });
    }
    let len = u32::try_from(value.len()).map_err(|_| {
        CollabProtocolError::SerializationFailed("string length exceeds u32 max".to_owned())
    })?;
    write_u32(out, len);
    out.extend_from_slice(value.as_bytes());
    Ok(())
}

pub(crate) fn write_opt_string(
    out: &mut Vec<u8>,
    value: &Option<String>,
) -> Result<(), CollabProtocolError> {
    match value {
        Some(text) => {
            write_bool(out, true);
            write_string(out, text)?;
        }
        None => {
            write_bool(out, false);
        }
    }
    Ok(())
}

pub(crate) fn write_vector_clock(
    out: &mut Vec<u8>,
    clock: &VectorClock,
) -> Result<(), CollabProtocolError> {
    if clock.entries.len() > MAX_VECTOR_CLOCK_ENTRIES {
        return Err(CollabProtocolError::CapacityExceeded {
            kind: "vector_clock_entries",
            max: MAX_VECTOR_CLOCK_ENTRIES,
        });
    }
    let count = u32::try_from(clock.entries.len()).map_err(|_| {
        CollabProtocolError::SerializationFailed("vector clock count exceeds u32 max".to_owned())
    })?;
    write_u32(out, count);
    for (peer_id, seq) in &clock.entries {
        write_string(out, peer_id)?;
        write_u64(out, *seq);
    }
    Ok(())
}

fn write_payload(
    out: &mut Vec<u8>,
    payload: &CollabEventPayload,
) -> Result<(), CollabProtocolError> {
    match payload {
        CollabEventPayload::OpenThread {
            thread_id,
            timecode_sample,
            track_id,
            title,
            initial_body,
        } => {
            write_u8(out, TAG_OPEN_THREAD);
            write_string(out, thread_id)?;
            write_u64(out, *timecode_sample);
            write_opt_string(out, track_id)?;
            write_string(out, title)?;
            write_string(out, initial_body)?;
        }
        CollabEventPayload::AppendReply {
            thread_id,
            comment_id,
            body_text,
        } => {
            write_u8(out, TAG_APPEND_REPLY);
            write_string(out, thread_id)?;
            write_string(out, comment_id)?;
            write_string(out, body_text)?;
        }
        CollabEventPayload::SetThreadStatus { thread_id, status } => {
            write_u8(out, TAG_SET_THREAD_STATUS);
            write_string(out, thread_id)?;
            write_u8(out, status.as_code());
        }
        CollabEventPayload::UpdatePresence {
            playhead_sample,
            is_playing,
            follow_target_peer_id,
        } => {
            write_u8(out, TAG_UPDATE_PRESENCE);
            write_u64(out, *playhead_sample);
            write_bool(out, *is_playing);
            write_opt_string(out, follow_target_peer_id)?;
        }
    }
    Ok(())
}

fn read_payload(reader: &mut SliceReader<'_>) -> Result<CollabEventPayload, CollabProtocolError> {
    let tag = reader.read_u8()?;
    match tag {
        TAG_OPEN_THREAD => Ok(CollabEventPayload::OpenThread {
            thread_id: reader.read_string()?,
            timecode_sample: reader.read_u64()?,
            track_id: reader.read_opt_string()?,
            title: reader.read_string()?,
            initial_body: reader.read_string()?,
        }),
        TAG_APPEND_REPLY => Ok(CollabEventPayload::AppendReply {
            thread_id: reader.read_string()?,
            comment_id: reader.read_string()?,
            body_text: reader.read_string()?,
        }),
        TAG_SET_THREAD_STATUS => {
            let thread_id = reader.read_string()?;
            let status_code = reader.read_u8()?;
            let status = ReviewThreadStatus::from_code(status_code)?;
            Ok(CollabEventPayload::SetThreadStatus { thread_id, status })
        }
        TAG_UPDATE_PRESENCE => Ok(CollabEventPayload::UpdatePresence {
            playhead_sample: reader.read_u64()?,
            is_playing: reader.read_bool()?,
            follow_target_peer_id: reader.read_opt_string()?,
        }),
        _ => Err(CollabProtocolError::SerializationFailed(format!(
            "unknown event payload tag: {tag}"
        ))),
    }
}

pub(crate) struct SliceReader<'a> {
    buf: &'a [u8],
    pos: usize,
}

impl<'a> SliceReader<'a> {
    pub(crate) fn new(buf: &'a [u8]) -> Self {
        Self { buf, pos: 0 }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.pos >= self.buf.len()
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], CollabProtocolError> {
        let end = self
            .pos
            .checked_add(len)
            .ok_or(CollabProtocolError::TruncatedFrame)?;
        if end > self.buf.len() {
            return Err(CollabProtocolError::TruncatedFrame);
        }
        let slice = &self.buf[self.pos..end];
        self.pos = end;
        Ok(slice)
    }

    pub(crate) fn read_u8(&mut self) -> Result<u8, CollabProtocolError> {
        Ok(self.take(1)?[0])
    }

    pub(crate) fn read_bool(&mut self) -> Result<bool, CollabProtocolError> {
        match self.read_u8()? {
            0 => Ok(false),
            1 => Ok(true),
            v => Err(CollabProtocolError::SerializationFailed(format!(
                "invalid boolean byte: {v}"
            ))),
        }
    }

    pub(crate) fn read_u32(&mut self) -> Result<u32, CollabProtocolError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    pub(crate) fn read_u64(&mut self) -> Result<u64, CollabProtocolError> {
        let b = self.take(8)?;
        Ok(u64::from_le_bytes([
            b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        ]))
    }

    pub(crate) fn read_string(&mut self) -> Result<String, CollabProtocolError> {
        let len = self.read_u32()? as usize;
        if len > MAX_STRING_BYTES {
            return Err(CollabProtocolError::CapacityExceeded {
                kind: "string_bytes",
                max: MAX_STRING_BYTES,
            });
        }
        let raw = self.take(len)?;
        std::str::from_utf8(raw).map(str::to_owned).map_err(|_| {
            CollabProtocolError::SerializationFailed("invalid utf-8 string".to_owned())
        })
    }

    pub(crate) fn read_opt_string(&mut self) -> Result<Option<String>, CollabProtocolError> {
        if self.read_bool()? {
            Ok(Some(self.read_string()?))
        } else {
            Ok(None)
        }
    }

    pub(crate) fn read_vector_clock(&mut self) -> Result<VectorClock, CollabProtocolError> {
        let count = self.read_u32()? as usize;
        if count > MAX_VECTOR_CLOCK_ENTRIES {
            return Err(CollabProtocolError::CapacityExceeded {
                kind: "vector_clock_entries",
                max: MAX_VECTOR_CLOCK_ENTRIES,
            });
        }
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let key = self.read_string()?;
            let value = self.read_u64()?;
            entries.insert(key, value);
        }
        Ok(VectorClock { entries })
    }
}
