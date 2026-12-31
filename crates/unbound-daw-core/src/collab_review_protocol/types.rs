use std::collections::BTreeMap;
use std::fmt;

pub const COLLAB_PROTOCOL_EXT_KEY: &str = "collab_review_protocol_v1";
pub const COLLAB_WIRE_MAGIC: [u8; 4] = *b"UCR1";
pub const COLLAB_WIRE_VERSION: u16 = 1;
pub const MAX_REVIEW_THREADS: usize = 512;
pub const MAX_ACTIVE_PEERS: usize = 32;
pub const MAX_COMMENTS_PER_THREAD: usize = 2048;
pub const MAX_STRING_BYTES: usize = 16384;
pub const MAX_VECTOR_CLOCK_ENTRIES: usize = 128;
pub const DEFAULT_PRESENCE_TIMEOUT_MS: u64 = 30_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PeerRole {
    Owner,
    MixEngineer,
    MasteringEngineer,
    Reviewer,
    Observer,
}

impl PeerRole {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Owner => 0,
            Self::MixEngineer => 1,
            Self::MasteringEngineer => 2,
            Self::Reviewer => 3,
            Self::Observer => 4,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, CollabProtocolError> {
        match code {
            0 => Ok(Self::Owner),
            1 => Ok(Self::MixEngineer),
            2 => Ok(Self::MasteringEngineer),
            3 => Ok(Self::Reviewer),
            4 => Ok(Self::Observer),
            _ => Err(CollabProtocolError::SerializationFailed(format!(
                "unknown peer role code: {code}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReviewThreadStatus {
    Open,
    ChangesRequested,
    Approved,
    Resolved,
    Archived,
}

impl ReviewThreadStatus {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Open => 0,
            Self::ChangesRequested => 1,
            Self::Approved => 2,
            Self::Resolved => 3,
            Self::Archived => 4,
        }
    }

    pub fn from_code(code: u8) -> Result<Self, CollabProtocolError> {
        match code {
            0 => Ok(Self::Open),
            1 => Ok(Self::ChangesRequested),
            2 => Ok(Self::Approved),
            3 => Ok(Self::Resolved),
            4 => Ok(Self::Archived),
            _ => Err(CollabProtocolError::SerializationFailed(format!(
                "unknown review thread status code: {code}"
            ))),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CausalStamp {
    pub lamport: u64,
    pub peer_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VectorClock {
    pub entries: BTreeMap<String, u64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewComment {
    pub comment_id: String,
    pub author_id: String,
    pub body_text: String,
    pub created_unix_ms: u64,
    pub causal: CausalStamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewAnnotationThread {
    pub thread_id: String,
    pub timecode_sample: u64,
    pub track_id: Option<String>,
    pub title: String,
    pub status: ReviewThreadStatus,
    pub comments: Vec<ReviewComment>,
    pub last_causal: CausalStamp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PeerPresenceState {
    pub peer_id: String,
    pub display_name: String,
    pub role: PeerRole,
    pub playhead_sample: u64,
    pub is_playing: bool,
    pub follow_target_peer_id: Option<String>,
    pub last_heartbeat_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabEventPayload {
    OpenThread {
        thread_id: String,
        timecode_sample: u64,
        track_id: Option<String>,
        title: String,
        initial_body: String,
    },
    AppendReply {
        thread_id: String,
        comment_id: String,
        body_text: String,
    },
    SetThreadStatus {
        thread_id: String,
        status: ReviewThreadStatus,
    },
    UpdatePresence {
        playhead_sample: u64,
        is_playing: bool,
        follow_target_peer_id: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollabWireEnvelope {
    pub protocol_version: u16,
    pub sender_id: String,
    pub causal: CausalStamp,
    pub vector_clock: VectorClock,
    pub timestamp_unix_ms: u64,
    pub payload: CollabEventPayload,
    pub crc32c: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CollabProtocolError {
    InvalidMagic,
    UnsupportedVersion(u16),
    TruncatedFrame,
    ChecksumMismatch,
    PermissionDenied {
        role: PeerRole,
        action: &'static str,
    },
    ThreadNotFound(String),
    DuplicateEventIgnored,
    CapacityExceeded {
        kind: &'static str,
        max: usize,
    },
    InvalidTransition {
        from: ReviewThreadStatus,
        to: ReviewThreadStatus,
    },
    SerializationFailed(String),
}

impl fmt::Display for CollabProtocolError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMagic => write!(f, "invalid collaboration wire magic"),
            Self::UnsupportedVersion(v) => write!(f, "unsupported protocol version: {v}"),
            Self::TruncatedFrame => write!(f, "truncated collaboration wire frame"),
            Self::ChecksumMismatch => write!(f, "wire frame crc32c checksum mismatch"),
            Self::PermissionDenied { role, action } => {
                write!(f, "permission denied for role {role:?} on action {action}")
            }
            Self::ThreadNotFound(id) => write!(f, "review thread not found: {id}"),
            Self::DuplicateEventIgnored => write!(f, "duplicate causal event ignored"),
            Self::CapacityExceeded { kind, max } => {
                write!(f, "capacity exceeded for {kind} (max {max})")
            }
            Self::InvalidTransition { from, to } => {
                write!(
                    f,
                    "invalid review thread transition from {from:?} to {to:?}"
                )
            }
            Self::SerializationFailed(msg) => write!(f, "serialization failed: {msg}"),
        }
    }
}

impl std::error::Error for CollabProtocolError {}
