use std::collections::{BTreeMap, BTreeSet};

use super::thread_fsm::CollabReviewSessionFsm;
use super::types::{
    CausalStamp, CollabProtocolError, MAX_ACTIVE_PEERS, MAX_COMMENTS_PER_THREAD,
    MAX_REVIEW_THREADS, PeerPresenceState, PeerRole, ReviewAnnotationThread, ReviewComment,
    ReviewThreadStatus,
};
use super::wire_codec::{
    SliceReader, crc32c, write_bool, write_opt_string, write_string, write_u8, write_u32,
    write_u64, write_vector_clock,
};

const SNAPSHOT_MAGIC: [u8; 4] = *b"UCS1";
const SNAPSHOT_VERSION: u16 = 1;
const SNAPSHOT_HEADER_LEN: usize = 4 + 2 + 4;
const SNAPSHOT_CHECKSUM_LEN: usize = 4;
const HEX_PREFIX: &str = "ucr1s:";
const HEX_CHARS: &[u8; 16] = b"0123456789abcdef";

pub fn export_session_bytes(fsm: &CollabReviewSessionFsm) -> Result<Vec<u8>, CollabProtocolError> {
    let mut body = Vec::new();
    write_string(&mut body, fsm.local_peer_id())?;
    write_u64(&mut body, fsm.lamport());
    write_vector_clock(&mut body, fsm.vector_clock())?;

    let seen_count = u32::try_from(fsm.seen_stamps().len()).map_err(|_| {
        CollabProtocolError::SerializationFailed("seen stamp count exceeds u32 max".to_owned())
    })?;
    write_u32(&mut body, seen_count);
    for stamp in fsm.seen_stamps() {
        write_u64(&mut body, stamp.lamport);
        write_string(&mut body, &stamp.peer_id)?;
    }

    let peer_count = u32::try_from(fsm.peers().len()).map_err(|_| {
        CollabProtocolError::SerializationFailed("peer count exceeds u32 max".to_owned())
    })?;
    write_u32(&mut body, peer_count);
    for peer in fsm.peers().values() {
        write_string(&mut body, &peer.peer_id)?;
        write_string(&mut body, &peer.display_name)?;
        write_u8(&mut body, peer.role.as_code());
        write_u64(&mut body, peer.playhead_sample);
        write_bool(&mut body, peer.is_playing);
        write_opt_string(&mut body, &peer.follow_target_peer_id)?;
        write_u64(&mut body, peer.last_heartbeat_ms);
    }

    let thread_count = u32::try_from(fsm.threads().len()).map_err(|_| {
        CollabProtocolError::SerializationFailed("thread count exceeds u32 max".to_owned())
    })?;
    write_u32(&mut body, thread_count);
    for thread in fsm.threads().values() {
        write_string(&mut body, &thread.thread_id)?;
        write_u64(&mut body, thread.timecode_sample);
        write_opt_string(&mut body, &thread.track_id)?;
        write_string(&mut body, &thread.title)?;
        write_u8(&mut body, thread.status.as_code());
        write_u64(&mut body, thread.last_causal.lamport);
        write_string(&mut body, &thread.last_causal.peer_id)?;

        let comment_count = u32::try_from(thread.comments.len()).map_err(|_| {
            CollabProtocolError::SerializationFailed("comment count exceeds u32 max".to_owned())
        })?;
        write_u32(&mut body, comment_count);
        for comment in &thread.comments {
            write_string(&mut body, &comment.comment_id)?;
            write_string(&mut body, &comment.author_id)?;
            write_string(&mut body, &comment.body_text)?;
            write_u64(&mut body, comment.created_unix_ms);
            write_u64(&mut body, comment.causal.lamport);
            write_string(&mut body, &comment.causal.peer_id)?;
        }
    }

    let status_stamp_count = u32::try_from(fsm.status_stamps().len()).map_err(|_| {
        CollabProtocolError::SerializationFailed("status stamp count exceeds u32 max".to_owned())
    })?;
    write_u32(&mut body, status_stamp_count);
    for (thread_id, stamp) in fsm.status_stamps() {
        write_string(&mut body, thread_id)?;
        write_u64(&mut body, stamp.lamport);
        write_string(&mut body, &stamp.peer_id)?;
    }

    let body_len = u32::try_from(body.len()).map_err(|_| {
        CollabProtocolError::SerializationFailed("snapshot exceeds u32 max".to_owned())
    })?;
    let mut out = Vec::with_capacity(SNAPSHOT_HEADER_LEN + body.len() + SNAPSHOT_CHECKSUM_LEN);
    out.extend_from_slice(&SNAPSHOT_MAGIC);
    out.extend_from_slice(&SNAPSHOT_VERSION.to_le_bytes());
    out.extend_from_slice(&body_len.to_le_bytes());
    out.extend_from_slice(&body);
    let checksum = crc32c(&out);
    out.extend_from_slice(&checksum.to_le_bytes());
    Ok(out)
}

pub fn import_session_bytes(bytes: &[u8]) -> Result<CollabReviewSessionFsm, CollabProtocolError> {
    if bytes.len() < SNAPSHOT_HEADER_LEN + SNAPSHOT_CHECKSUM_LEN {
        return Err(CollabProtocolError::TruncatedFrame);
    }
    if bytes[..4] != SNAPSHOT_MAGIC {
        return Err(CollabProtocolError::InvalidMagic);
    }
    let version = u16::from_le_bytes([bytes[4], bytes[5]]);
    if version != SNAPSHOT_VERSION {
        return Err(CollabProtocolError::UnsupportedVersion(version));
    }
    let body_len = u32::from_le_bytes([bytes[6], bytes[7], bytes[8], bytes[9]]) as usize;
    let total = SNAPSHOT_HEADER_LEN
        .checked_add(body_len)
        .and_then(|v| v.checked_add(SNAPSHOT_CHECKSUM_LEN))
        .ok_or(CollabProtocolError::TruncatedFrame)?;
    if bytes.len() != total {
        return Err(CollabProtocolError::TruncatedFrame);
    }
    let checksum_offset = SNAPSHOT_HEADER_LEN + body_len;
    let stored = u32::from_le_bytes([
        bytes[checksum_offset],
        bytes[checksum_offset + 1],
        bytes[checksum_offset + 2],
        bytes[checksum_offset + 3],
    ]);
    if stored != crc32c(&bytes[..checksum_offset]) {
        return Err(CollabProtocolError::ChecksumMismatch);
    }

    let mut reader = SliceReader::new(&bytes[SNAPSHOT_HEADER_LEN..checksum_offset]);
    let local_peer_id = reader.read_string()?;
    let lamport = reader.read_u64()?;
    let vector_clock = reader.read_vector_clock()?;

    let seen_count = reader.read_u32()? as usize;
    let mut seen_stamps = BTreeSet::new();
    for _ in 0..seen_count {
        let stamp_lamport = reader.read_u64()?;
        let peer_id = reader.read_string()?;
        seen_stamps.insert(CausalStamp {
            lamport: stamp_lamport,
            peer_id,
        });
    }

    let peer_count = reader.read_u32()? as usize;
    if peer_count > MAX_ACTIVE_PEERS {
        return Err(CollabProtocolError::CapacityExceeded {
            kind: "active_peers",
            max: MAX_ACTIVE_PEERS,
        });
    }
    let mut peers = BTreeMap::new();
    for _ in 0..peer_count {
        let peer_id = reader.read_string()?;
        let display_name = reader.read_string()?;
        let role = PeerRole::from_code(reader.read_u8()?)?;
        let playhead_sample = reader.read_u64()?;
        let is_playing = reader.read_bool()?;
        let follow_target_peer_id = reader.read_opt_string()?;
        let last_heartbeat_ms = reader.read_u64()?;
        peers.insert(
            peer_id.clone(),
            PeerPresenceState {
                peer_id,
                display_name,
                role,
                playhead_sample,
                is_playing,
                follow_target_peer_id,
                last_heartbeat_ms,
            },
        );
    }

    let thread_count = reader.read_u32()? as usize;
    if thread_count > MAX_REVIEW_THREADS {
        return Err(CollabProtocolError::CapacityExceeded {
            kind: "review_threads",
            max: MAX_REVIEW_THREADS,
        });
    }
    let mut threads = BTreeMap::new();
    for _ in 0..thread_count {
        let thread_id = reader.read_string()?;
        let timecode_sample = reader.read_u64()?;
        let track_id = reader.read_opt_string()?;
        let title = reader.read_string()?;
        let status = ReviewThreadStatus::from_code(reader.read_u8()?)?;
        let last_lamport = reader.read_u64()?;
        let last_peer_id = reader.read_string()?;
        let comment_count = reader.read_u32()? as usize;
        if comment_count > MAX_COMMENTS_PER_THREAD {
            return Err(CollabProtocolError::CapacityExceeded {
                kind: "comments_per_thread",
                max: MAX_COMMENTS_PER_THREAD,
            });
        }
        let mut comments = Vec::with_capacity(comment_count);
        for _ in 0..comment_count {
            let comment_id = reader.read_string()?;
            let author_id = reader.read_string()?;
            let body_text = reader.read_string()?;
            let created_unix_ms = reader.read_u64()?;
            let c_lamport = reader.read_u64()?;
            let c_peer_id = reader.read_string()?;
            comments.push(ReviewComment {
                comment_id,
                author_id,
                body_text,
                created_unix_ms,
                causal: CausalStamp {
                    lamport: c_lamport,
                    peer_id: c_peer_id,
                },
            });
        }
        threads.insert(
            thread_id.clone(),
            ReviewAnnotationThread {
                thread_id,
                timecode_sample,
                track_id,
                title,
                status,
                comments,
                last_causal: CausalStamp {
                    lamport: last_lamport,
                    peer_id: last_peer_id,
                },
            },
        );
    }

    let status_stamp_count = reader.read_u32()? as usize;
    let mut status_stamps = BTreeMap::new();
    for _ in 0..status_stamp_count {
        let thread_id = reader.read_string()?;
        let s_lamport = reader.read_u64()?;
        let s_peer_id = reader.read_string()?;
        status_stamps.insert(
            thread_id,
            CausalStamp {
                lamport: s_lamport,
                peer_id: s_peer_id,
            },
        );
    }

    if !reader.is_empty() {
        return Err(CollabProtocolError::SerializationFailed(
            "unexpected trailing bytes in snapshot".to_owned(),
        ));
    }

    Ok(CollabReviewSessionFsm::from_parts(
        local_peer_id,
        lamport,
        vector_clock,
        seen_stamps,
        peers,
        threads,
        status_stamps,
    ))
}

pub fn export_session_ext_value(
    fsm: &CollabReviewSessionFsm,
) -> Result<String, CollabProtocolError> {
    let bytes = export_session_bytes(fsm)?;
    let mut out = String::with_capacity(HEX_PREFIX.len() + bytes.len() * 2);
    out.push_str(HEX_PREFIX);
    for b in bytes {
        out.push(char::from(HEX_CHARS[usize::from(b >> 4)]));
        out.push(char::from(HEX_CHARS[usize::from(b & 0x0F)]));
    }
    Ok(out)
}

pub fn import_session_ext_value(
    encoded: &str,
) -> Result<CollabReviewSessionFsm, CollabProtocolError> {
    let hex = encoded.strip_prefix(HEX_PREFIX).ok_or_else(|| {
        CollabProtocolError::SerializationFailed("missing collab snapshot prefix".to_owned())
    })?;
    if !hex.len().is_multiple_of(2) {
        return Err(CollabProtocolError::SerializationFailed(
            "odd hex payload length".to_owned(),
        ));
    }
    let raw = hex.as_bytes();
    let mut bytes = Vec::with_capacity(raw.len() / 2);
    let mut idx = 0usize;
    while idx < raw.len() {
        let hi = decode_nibble(raw[idx])?;
        let lo = decode_nibble(raw[idx + 1])?;
        bytes.push((hi << 4) | lo);
        idx += 2;
    }
    import_session_bytes(&bytes)
}

fn decode_nibble(byte: u8) -> Result<u8, CollabProtocolError> {
    match byte {
        b'0'..=b'9' => Ok(byte - b'0'),
        b'a'..=b'f' => Ok(byte - b'a' + 10),
        b'A'..=b'F' => Ok(byte - b'A' + 10),
        _ => Err(CollabProtocolError::SerializationFailed(
            "invalid hex character in snapshot".to_owned(),
        )),
    }
}
