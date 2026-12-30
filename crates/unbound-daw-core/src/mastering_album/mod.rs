pub mod cd_text;
pub mod commands;
pub mod ddp_manifest;
pub mod metadata_codes;
pub mod pq_table;
pub mod qc_report;
pub mod timeline;
pub mod types;

#[cfg(test)]
mod tests;

pub use cd_text::{
    CD_TEXT_MAX_PACKS, CD_TEXT_PACK_SIZE, CD_TEXT_PAYLOAD_SIZE, PACK_TYPE_ARRANGER,
    PACK_TYPE_COMPOSER, PACK_TYPE_MESSAGE, PACK_TYPE_PERFORMER, PACK_TYPE_SIZE_INFO,
    PACK_TYPE_SONGWRITER, PACK_TYPE_TITLE, PACK_TYPE_UPC_ISRC, build_cd_text_packs, crc16_ccitt,
    verify_cd_text_packs,
};
pub use commands::{
    MasteringAlbumCommand, MasteringAlbumEnvelopeV1, MasteringAlbumUndoRecord,
    apply_mastering_album_command, load_project_mastering_album, redo_mastering_album_record,
    store_project_mastering_album, undo_mastering_album_record,
};
pub use ddp_manifest::{
    DDP_FILE_CDTEXT, DDP_FILE_ID, DDP_FILE_IMAGE, DDP_FILE_MS, DDP_FILE_PQ, DDP_ID_SIZE,
    DDP_MS_RECORD_SIZE, DDP_PQ_RECORD_SIZE, DdpImageManifest, build_ddp_manifest, crc32_ieee,
    format_checksum_sha256_file, verify_ddp_manifest,
};
pub use metadata_codes::{
    compute_ean13_check_digit, format_isrc_hyphenated, validate_album_isrc_uniqueness,
    validate_isrc, validate_upc_ean,
};
pub use pq_table::{build_and_validate_pq_table, validate_pq_marker_monotonicity};
pub use qc_report::{
    AlbumComplianceReport, CompliancePlatformKind, ComplianceVerdict, DcOffsetReport,
    PhaseInversionRecord, PlatformPassSummary, TrackComplianceAudit, TrackPlatformAudit,
    TruePeakViolationRecord, ViolationChannel, build_album_compliance_report,
    export_compliance_report_json, verify_compliance_report_fingerprint,
};
pub use timeline::{AlbumTimelineLayout, AlbumTrackLayout, compute_album_layout};
pub use types::{
    AlbumMetadata, AlbumTrackEntry, CrossfadeCurveKind, DEFAULT_ALBUM_SAMPLE_RATE_HZ,
    DEFAULT_PRE_GAP_MS, DeliveryMedium, MASTERING_ALBUM_EXTENSION_KEY,
    MASTERING_ALBUM_SCHEMA_VERSION, MAX_ALBUM_SAMPLE_RATE_HZ, MAX_ALBUM_TRACKS, MAX_PRE_GAP_MS,
    MAX_TRACK_TRIM_GAIN_DB, MIN_ALBUM_SAMPLE_RATE_HZ, MIN_TRACK_TRIM_GAIN_DB, MasteringAlbumError,
    MasteringAlbumProjectState, MsfTimecode, PqMarker, PqMarkerKind,
    RED_BOOK_FIRST_TRACK_MIN_PRE_GAP_CD_FRAMES, RED_BOOK_FPS,
    RED_BOOK_MAX_ALBUM_DURATION_CD_FRAMES, RED_BOOK_MIN_TRACK_DURATION_CD_FRAMES,
    cd_frames_to_sample_frames, ms_to_sample_frames, sample_frames_to_cd_frames,
    validate_sample_rate,
};
