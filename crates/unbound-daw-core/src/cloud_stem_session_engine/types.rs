use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemCipherSuite {
    ChaCha20Poly1305EnvelopeV1,
    Aes256GcmEnvelopeV1,
}

impl StemCipherSuite {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ChaCha20Poly1305EnvelopeV1 => "chacha20_poly1305_envelope_v1",
            Self::Aes256GcmEnvelopeV1 => "aes_256_gcm_envelope_v1",
        }
    }

    pub fn from_str_id(value: &str) -> Option<Self> {
        match value {
            "chacha20_poly1305_envelope_v1" => Some(Self::ChaCha20Poly1305EnvelopeV1),
            "aes_256_gcm_envelope_v1" => Some(Self::Aes256GcmEnvelopeV1),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ChaCha20Poly1305EnvelopeV1 => "ChaCha20-Poly1305 信封加密 v1",
            Self::Aes256GcmEnvelopeV1 => "AES-256-GCM 信封加密 v1",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollabRole {
    Owner,
    Mixer,
    MasteringEngineer,
    ProducerReviewer,
    ReadOnlyGuest,
}

impl CollabRole {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Owner => "owner",
            Self::Mixer => "mixer",
            Self::MasteringEngineer => "mastering_engineer",
            Self::ProducerReviewer => "producer_reviewer",
            Self::ReadOnlyGuest => "read_only_guest",
        }
    }

    pub fn from_str_id(value: &str) -> Option<Self> {
        match value {
            "owner" => Some(Self::Owner),
            "mixer" => Some(Self::Mixer),
            "mastering_engineer" => Some(Self::MasteringEngineer),
            "producer_reviewer" => Some(Self::ProducerReviewer),
            "read_only_guest" => Some(Self::ReadOnlyGuest),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Owner => "所有者",
            Self::Mixer => "混音师",
            Self::MasteringEngineer => "母带工程师",
            Self::ProducerReviewer => "制作人审听",
            Self::ReadOnlyGuest => "只读访客",
        }
    }

    pub fn can_manage_keys(self) -> bool {
        matches!(self, Self::Owner)
    }

    pub fn can_transition_state(self) -> bool {
        matches!(self, Self::Owner | Self::Mixer | Self::MasteringEngineer)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemRenderState {
    Draft,
    Queued,
    Rendering,
    Sealed,
    Revoked,
}

impl StemRenderState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Queued => "queued",
            Self::Rendering => "rendering",
            Self::Sealed => "sealed",
            Self::Revoked => "revoked",
        }
    }

    pub fn from_str_id(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "queued" => Some(Self::Queued),
            "rendering" => Some(Self::Rendering),
            "sealed" => Some(Self::Sealed),
            "revoked" => Some(Self::Revoked),
            _ => None,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Draft => "草稿",
            Self::Queued => "排队中",
            Self::Rendering => "渲染中",
            Self::Sealed => "已封存",
            Self::Revoked => "已吊销",
        }
    }

    pub fn can_transition_to(self, next: Self) -> bool {
        match (self, next) {
            (Self::Draft, Self::Queued | Self::Revoked) => true,
            (Self::Queued, Self::Rendering | Self::Draft | Self::Revoked) => true,
            (Self::Rendering, Self::Sealed | Self::Revoked) => true,
            (Self::Sealed, Self::Revoked) => true,
            _ => false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StemAccessAction {
    ViewMetadata,
    DownloadRawStem,
    ExportReviewBundle,
    RotateKeys,
    TransitionState,
}

impl StemAccessAction {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ViewMetadata => "查看会话元数据",
            Self::DownloadRawStem => "下载原始干声",
            Self::ExportReviewBundle => "导出离线审听包",
            Self::RotateKeys => "轮换密钥信封",
            Self::TransitionState => "切换渲染状态",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemKeyEnvelope {
    pub recipient_id: String,
    pub key_id: String,
    pub role: CollabRole,
    pub wrapped_key_hex: String,
    pub expires_at_unix_sec: u64,
    pub allow_download_raw: bool,
    pub allow_export_review_bundle: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StemChunkDescriptor {
    pub chunk_index: u32,
    pub byte_offset: u64,
    pub byte_len: u64,
    pub frame_start: u64,
    pub frame_len: u64,
    pub expected_crc32c: u32,
    pub expected_digest_hex: String,
    pub nonce_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAuditEvent {
    pub sequence: u64,
    pub timestamp_unix_sec: u64,
    pub actor_id: String,
    pub summary_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudStemSession {
    pub schema_version: u32,
    pub session_id: String,
    pub project_id: String,
    pub stem_name: String,
    pub cipher_suite: StemCipherSuite,
    pub state: StemRenderState,
    pub sample_rate_hz: u32,
    pub channel_count: u16,
    pub total_frames: u64,
    pub session_revision: u64,
    pub created_at_unix_sec: u64,
    pub updated_at_unix_sec: u64,
    pub recipients: BTreeMap<String, StemKeyEnvelope>,
    pub chunks: Vec<StemChunkDescriptor>,
    pub audit_log: Vec<SessionAuditEvent>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    pub session_id: String,
    pub stem_name: String,
    pub state_label_zh: &'static str,
    pub cipher_label_zh: &'static str,
    pub recipient_count: usize,
    pub chunk_count: usize,
    pub total_bytes: u64,
    pub total_frames: u64,
    pub session_revision: u64,
    pub integrity_tag_hex: String,
}
