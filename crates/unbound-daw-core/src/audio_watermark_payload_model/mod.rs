mod codec;
mod types;

#[cfg(test)]
mod tests;

pub use codec::{
    compute_frame_crc32, decode_identity_frames, deserialize_manifest_json, encode_identity_frames,
    serialize_manifest_json, validate_identity, verify_manifest_integrity,
};
pub use types::{
    DEFAULT_ISRC_LEN, MANIFEST_VERSION, MAX_PAYLOAD_BYTES, WatermarkAuditManifest,
    WatermarkIdentity, WatermarkPayloadError, WatermarkPayloadFrame, WatermarkScheme,
};
