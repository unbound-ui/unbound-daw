pub mod checksum;
pub mod codec;
pub mod ddpid_ddpms;
pub mod model;
pub mod pq_cdtext;

#[cfg(test)]
mod tests;

pub use checksum::{
    crc16_ccitt, crc32_ieee, format_checksums_manifest, md5_digest, md5_hex,
    verify_checksums_manifest,
};
pub use codec::{decode_ddp_spec_ext, encode_ddp_spec_ext};
pub use ddpid_ddpms::{
    DDPID_RECORD_BYTES, DDPMS_RECORD_BYTES, DdpIdHeader, decode_ddpid, encode_ddpid, encode_ddpms,
    verify_ddpid_ddpms,
};
pub use model::{
    CD_FRAMES_PER_SECOND, CD_SECTOR_AUDIO_BYTES, CdTextEntry, DDP_PACKAGE_MANIFEST_EXT_KEY,
    DDP_PACKAGE_SPEC_EXT_KEY, DDP_VERSION_STRING, DdpEncodedArtifacts, DdpPackageDescriptor,
    DdpSpecError, DdpTrackPqEntry, MAX_CD_TRACKS, MAX_RED_BOOK_MINUTES, MIN_CD_TRACK_FRAMES,
    MIN_CD_TRACK_SECONDS, MIN_FIRST_TRACK_PREGAP_FRAMES, RedBookTime, frames_to_red_book_time,
    red_book_time_to_frames, validate_descriptor, validate_isrc, validate_upc_ean,
};
pub use pq_cdtext::{
    CD_TEXT_PACK_BYTES, encode_cd_text, encode_ddp_artifacts, encode_ddppq, verify_cd_text_crc,
    verify_ddp_artifacts,
};
