pub mod clock;
pub mod persistence;
pub mod thread_fsm;
pub mod types;
pub mod wire_codec;

pub use persistence::{
    export_session_bytes, export_session_ext_value, import_session_bytes, import_session_ext_value,
};
pub use thread_fsm::{CollabReviewSessionFsm, check_role_permission, is_valid_status_transition};
pub use types::{
    COLLAB_PROTOCOL_EXT_KEY, COLLAB_WIRE_MAGIC, COLLAB_WIRE_VERSION, CausalStamp,
    CollabEventPayload, CollabProtocolError, CollabWireEnvelope, DEFAULT_PRESENCE_TIMEOUT_MS,
    MAX_ACTIVE_PEERS, MAX_COMMENTS_PER_THREAD, MAX_REVIEW_THREADS, MAX_STRING_BYTES,
    MAX_VECTOR_CLOCK_ENTRIES, PeerPresenceState, PeerRole, ReviewAnnotationThread, ReviewComment,
    ReviewThreadStatus, VectorClock,
};
pub use wire_codec::{BinaryCollabCodec, CollabEventCodec, compute_envelope_crc32c, crc32c};

#[cfg(test)]
mod tests;
