pub mod acl;
pub mod codec;
pub mod error;
pub mod types;
pub mod validator;

#[cfg(test)]
mod tests;

pub const CLOUD_STEM_SESSION_EXT_KEY: &str = "cloud_stem_session_engine_v1";
pub const CLOUD_STEM_SCHEMA_VERSION: u32 = 1;
pub const MAX_STEM_CHUNK_COUNT: usize = 4096;
pub const MAX_COLLAB_RECIPIENTS: usize = 64;
pub const MAX_CHANNEL_COUNT: u16 = 64;

pub use acl::{
    authorize_recipient, grant_recipient_envelope, revoke_recipient_envelope,
    rotate_recipient_envelope, transition_render_state,
};
pub use codec::{decode_session_json, encode_session_json};
pub use error::CloudStemSessionError;
pub use types::{
    CloudStemSession, CollabRole, SessionAuditEvent, SessionSummary, StemAccessAction,
    StemChunkDescriptor, StemCipherSuite, StemKeyEnvelope, StemRenderState,
};
pub use validator::{
    compute_session_integrity_tag_hex, is_valid_lowercase_hex, summarize_session, validate_session,
};
