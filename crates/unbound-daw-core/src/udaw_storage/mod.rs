pub mod atomic_io;
pub mod container;
pub mod crc32c;
pub mod error;
pub mod fallback;
pub mod migration;

#[cfg(test)]
mod tests;

pub use atomic_io::{
    AtomicCommitJournal, AtomicCommitWarning, DEFAULT_KEEP_ROLLING_BACKUPS, DEFAULT_MAX_READ_BYTES,
    StdStorageIoOps, StorageIoOps, UdawStoragePolicy, pre_migration_backup_path,
    rolling_backup_path, save_bytes_atomic_with_ops, save_container_atomic,
    save_container_atomic_with_access_mode, save_container_atomic_with_ops,
    save_pre_migration_backup_with_ops,
};
pub use container::{
    UDAW_CONTAINER_VERSION_V1, UDAW_FLAG_JSON_UTF8, UDAW_FLAG_NONE, UDAW_HEADER_BYTES, UDAW_MAGIC,
    UdawContainerFrame, UdawContainerHeader, decode_container, encode_container,
    encode_envelope_to_container, is_udaw_container,
};
pub use crc32c::{Crc32cHasher, Sha256Hasher, crc32c, sha256, sha256_hex};
pub use error::{CandidateFailureRecord, CandidateSource, UdawStorageError};
pub use fallback::{
    DecodedProjectPayload, FallbackLoadOutcome, FallbackLoadReport, StorageFormatKind,
    decode_bytes_with_migration, discover_candidate_sources, load_container_with_fallback,
    load_container_with_fallback_ops,
};
pub use migration::{
    AppliedMigrationStep, CURRENT_SCHEMA_VERSION, DocumentAccessMode, FieldDefaultMigrationStep,
    FieldRenameMigrationStep, FnMigrationStep, ForwardVersionMode, MigrationEdge, MigrationOutcome,
    MigrationRegistry, SchemaMigrationStep, parse_schema_version,
};
