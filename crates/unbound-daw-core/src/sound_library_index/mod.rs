pub mod index;
pub mod persistence;
pub mod query;
pub mod relink;
pub mod scanner;
pub mod smart_collection;
pub mod types;

#[cfg(test)]
mod tests;

pub use index::{SoundLibraryState, validate_sample_record};
pub use types::{
    ContentHash, LibraryQuery, LibraryQueryResult, MAX_PITCH_CLASS, MAX_SAMPLE_RATING,
    MAX_VALID_BPM, MIN_VALID_BPM, MissingSampleEntry, MusicalKey, MusicalMode, RelinkCandidate,
    RelinkMatchReason, RelinkReport, RelinkedItem, SOUND_LIBRARY_EXTRA_KEY,
    SOUND_LIBRARY_SCHEMA_VERSION, SampleId, SampleLoopKind, SampleRecord, SampleSortOrder,
    ScanReport, ScannedFileEntry, SmartCollection, SoundLibraryError, bpm_to_bucket,
    normalize_relative_path, normalize_tag, normalize_tag_set,
};
