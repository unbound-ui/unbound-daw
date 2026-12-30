pub mod crc32c;
pub mod error;
pub mod persistence;
pub mod recovery;
pub mod ring_vault;
pub mod wal_frame;

#[cfg(test)]
mod tests;

pub const HOT_BACKUP_VAULT_EXT_KEY: &str = "hot_backup_vault_v1";
pub const HOT_BACKUP_SCHEMA_V1: u32 = 1;
pub const DEFAULT_RING_SLOT_COUNT: usize = 16;

pub use crc32c::{crc32c, crc32c_update, fnv1a_64, fnv1a_64_update};
pub use error::HotBackupError;
pub use persistence::{
    decode_vault_json, encode_vault_json, load_hot_backup_vault, remove_hot_backup_vault,
    save_hot_backup_vault,
};
pub use recovery::{CrashRecoveryPlan, RestoredPayloadBundle};
pub use ring_vault::{
    BackupSlotIntegrity, HotBackupSlotMeta, HotBackupSlotRecord, HotBackupVaultEngine,
    SLOT_RECORD_FIXED_OVERHEAD_BYTES, SLOT_RECORD_MAGIC,
};
pub use wal_frame::{
    WAL_FRAME_FOOTER_BYTES, WAL_FRAME_HEADER_BYTES, WAL_FRAME_MAGIC, WAL_FRAME_OVERHEAD_BYTES,
    WalDeltaFrame, WalStreamScanResult, decode_wal_stream_with_tail_recovery,
    validate_wal_frames_prefix,
};
