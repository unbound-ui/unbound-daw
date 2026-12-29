pub mod archive;
pub mod error;
pub mod metadata;
pub mod relocator;

pub use archive::{
    ARCHIVE_CONTENT_DIR, ARCHIVE_FORMAT_VERSION_V2, ARCHIVE_MANIFEST_FILE, ArchiveAssetRecord,
    ArchiveLoadResult, ArchiveManifestV2, ArchiveOptions, ArchiveSourceFormat, ArchiveSummary,
    ContentBlockEntry, MissingAssetDescriptor, MissingAssetReason, collect_all_and_save_archive,
    compute_duration_ms, load_archive_or_legacy,
};
pub use error::ProjectArchiveError;
pub use metadata::{
    MAX_CUSTOM_TAG_LEN, MAX_CUSTOM_TAGS, MAX_METADATA_TEXT_LEN, MAX_PRODUCTION_NOTES_LEN,
    PROJECT_ARCHIVE_METADATA_KEY, ProjectArchiveMetadata, load_project_archive_metadata,
    store_project_archive_metadata,
};
pub use relocator::{
    CONFLICT_SCORE_MARGIN, EXACT_SHA256_SCORE, MAX_SCAN_DEPTH, MAX_SCANNED_FILES,
    MAX_SILENT_PLACEHOLDER_FRAMES, MIN_HEURISTIC_CANDIDATE_SCORE, MissingAssetScanEntry,
    RelocationApplyReport, RelocationAssetOutcome, RelocationCandidate, RelocationMatchKind,
    RelocationOutcomeKind, RelocationResolution, RelocationScanReport, WavHeaderInfo,
    apply_relocations, generate_silent_pcm16_wav_bytes, parse_wav_header,
    scan_relocation_candidates,
};
