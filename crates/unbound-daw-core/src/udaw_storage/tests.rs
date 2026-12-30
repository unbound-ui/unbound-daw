use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use super::atomic_io::{
    StorageIoOps, UdawStoragePolicy, pre_migration_backup_path, rolling_backup_path,
    save_bytes_atomic_with_ops, save_container_atomic, save_container_atomic_with_access_mode,
    save_container_atomic_with_ops,
};
use super::container::{
    UDAW_FLAG_JSON_UTF8, UDAW_HEADER_BYTES, UDAW_MAGIC, decode_container, encode_container,
    encode_envelope_to_container, is_udaw_container,
};
use super::crc32c::{Crc32cHasher, Sha256Hasher, crc32c, sha256, sha256_hex};
use super::error::{CandidateSource, UdawStorageError};
use super::fallback::{
    StorageFormatKind, decode_bytes_with_migration, load_container_with_fallback,
    load_container_with_fallback_ops,
};
use super::migration::{
    CURRENT_SCHEMA_VERSION, DocumentAccessMode, FieldDefaultMigrationStep,
    FieldRenameMigrationStep, FnMigrationStep, ForwardVersionMode, MigrationRegistry,
};
use crate::model::Project;
use crate::patch::{NonEmptyString, StaticNodeRegistry};
use crate::persistence::{
    AtomicWriteRetryPolicy, LoadWarning, ProjectEnvelope, SCHEMA_VERSION_V1, encode_envelope_json,
};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

static TEST_DIR_COUNTER: AtomicU64 = AtomicU64::new(0);

fn sample_project(name: &str, bpm_milli: u32) -> Project {
    let project_name = NonEmptyString::new(name).unwrap_or_else(|_| unreachable_fallback_name());
    let bpm = match BpmMilli::new(bpm_milli) {
        Ok(val) => val,
        Err(err) => panic!("invalid test bpm {bpm_milli}: {err}"),
    };
    let sig = match TimeSignature::new(4, BeatUnit::Quarter) {
        Ok(val) => val,
        Err(err) => panic!("invalid test time signature: {err}"),
    };
    let timebase = Timebase::new(bpm, sig);
    Project::new(project_name, timebase)
}

fn unreachable_fallback_name() -> NonEmptyString {
    match NonEmptyString::new("fallback") {
        Ok(name) => name,
        Err(err) => panic!("static fallback name failed: {err}"),
    }
}

fn sample_envelope(name: &str, bpm_milli: u32) -> ProjectEnvelope {
    ProjectEnvelope::v1(sample_project(name, bpm_milli))
}

fn unique_temp_dir(tag: &str) -> PathBuf {
    let seq = TEST_DIR_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "unbound-daw-udaw-storage-test-{tag}-{}-{seq}",
        std::process::id()
    ));
    let _ = fs::create_dir_all(&dir);
    dir
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
enum MockFault {
    #[default]
    None,
    FailStage,
    FailFirstRename,
    FailBackupRename,
    FailSwapRename,
    FailSyncFileTransient,
    FailSyncParentDir,
}

#[derive(Debug, Default)]
struct MockStorageIoOps {
    files: BTreeMap<PathBuf, Vec<u8>>,
    fault: MockFault,
    rename_calls: usize,
    sync_file_calls: usize,
    sync_dir_calls: usize,
}

impl MockStorageIoOps {
    fn with_fault(fault: MockFault) -> Self {
        Self {
            files: BTreeMap::new(),
            fault,
            rename_calls: 0,
            sync_file_calls: 0,
            sync_dir_calls: 0,
        }
    }

    fn insert_file(&mut self, path: impl Into<PathBuf>, bytes: Vec<u8>) {
        self.files.insert(path.into(), bytes);
    }

    fn get_file(&self, path: &Path) -> Option<&[u8]> {
        self.files.get(path).map(Vec::as_slice)
    }
}

impl StorageIoOps for MockStorageIoOps {
    fn read_file(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "mock file not found"))
    }

    fn file_len(&self, path: &Path) -> io::Result<u64> {
        self.files
            .get(path)
            .map(|data| data.len() as u64)
            .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "mock file not found"))
    }

    fn exists(&self, path: &Path) -> bool {
        self.files.contains_key(path)
    }

    fn is_dir(&self, _path: &Path) -> bool {
        false
    }

    fn list_dir(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        let mut out = Vec::new();
        for path in self.files.keys() {
            if path.parent() == Some(dir) {
                out.push(path.clone());
            }
        }
        out.sort();
        Ok(out)
    }

    fn stage_temp_file(&mut self, tmp_path: &Path, bytes: &[u8]) -> io::Result<()> {
        if self.fault == MockFault::FailStage {
            return Err(io::Error::new(
                io::ErrorKind::WriteZero,
                "injected stage failure",
            ));
        }
        self.files.insert(tmp_path.to_path_buf(), bytes.to_vec());
        Ok(())
    }

    fn rename(&mut self, from: &Path, to: &Path) -> io::Result<()> {
        self.rename_calls += 1;
        match self.fault {
            MockFault::FailFirstRename if self.rename_calls == 1 => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "injected first rename failure",
                ));
            }
            MockFault::FailBackupRename if self.rename_calls == 1 => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "injected direct rename failure to enter two-phase",
                ));
            }
            MockFault::FailBackupRename if self.rename_calls >= 2 => {
                return Err(io::Error::new(
                    io::ErrorKind::PermissionDenied,
                    "injected backup rename failure",
                ));
            }
            MockFault::FailSwapRename if self.rename_calls == 1 => {
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "injected direct rename failure to enter two-phase",
                ));
            }
            MockFault::FailSwapRename if self.rename_calls == 3 => {
                return Err(io::Error::other("injected swap rename failure"));
            }
            _ => {}
        }
        let Some(data) = self.files.remove(from) else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "rename source missing",
            ));
        };
        self.files.insert(to.to_path_buf(), data);
        Ok(())
    }

    fn remove_file(&mut self, path: &Path) -> io::Result<()> {
        self.files.remove(path);
        Ok(())
    }

    fn sync_file(&mut self, _path: &Path) -> io::Result<()> {
        self.sync_file_calls += 1;
        if self.fault == MockFault::FailSyncFileTransient {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "injected transient sync lock",
            ));
        }
        Ok(())
    }

    fn sync_parent_dir(&mut self, _parent: &Path) -> io::Result<()> {
        self.sync_dir_calls += 1;
        if self.fault == MockFault::FailSyncParentDir {
            return Err(io::Error::other("injected parent dir sync failure"));
        }
        Ok(())
    }

    fn sleep(&mut self, _delay: Duration) {}
}

#[test]
fn crc32c_standard_vectors_and_streaming_equivalence() {
    assert_eq!(crc32c(b""), 0x0000_0000);
    assert_eq!(crc32c(b"123456789"), 0xE306_9283);

    let zeros = [0_u8; 32];
    assert_eq!(crc32c(&zeros), 0x8A91_36AA);

    let ones = [0xFF_u8; 32];
    assert_eq!(crc32c(&ones), 0x62A8_AB43);

    let mut asc = [0_u8; 32];
    let mut desc = [0_u8; 32];
    for idx in 0..32 {
        asc[idx] = idx as u8;
        desc[idx] = (31 - idx) as u8;
    }
    assert_eq!(crc32c(&asc), 0x46DD_794E);
    assert_eq!(crc32c(&desc), 0x113F_DB5C);

    let mut hasher = Crc32cHasher::new();
    hasher.update(&asc[..7]);
    hasher.update(&asc[7..19]);
    hasher.update(&asc[19..]);
    assert_eq!(hasher.finalize(), crc32c(&asc));
}

#[test]
fn sha256_fips_180_4_vectors_and_streaming_equivalence() {
    assert_eq!(
        sha256_hex(b""),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        sha256_hex(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    let msg = b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq";
    assert_eq!(
        sha256_hex(msg),
        "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
    );

    let mut streaming = Sha256Hasher::new();
    streaming.update(&msg[..13]);
    streaming.update(&msg[13..41]);
    streaming.update(&msg[41..]);
    assert_eq!(streaming.finalize(), sha256(msg));

    let exact_block = [0x61_u8; 64];
    let mut split = Sha256Hasher::new();
    split.update(&exact_block[..31]);
    split.update(&exact_block[31..]);
    assert_eq!(split.finalize(), sha256(&exact_block));
}

#[test]
fn single_bit_flip_anywhere_in_container_is_100_percent_detected() {
    let envelope = sample_envelope("BitRotCheck", 120_000);
    let encoded = match encode_envelope_to_container(&envelope) {
        Ok(bytes) => bytes,
        Err(err) => panic!("encode failed: {err}"),
    };
    assert!(is_udaw_container(&encoded));

    for byte_idx in 0..UDAW_HEADER_BYTES {
        for bit in 0..8 {
            let mut mutated = encoded.clone();
            mutated[byte_idx] ^= 1_u8 << bit;
            let err = decode_container(&mutated, 1024 * 1024);
            assert!(
                err.is_err(),
                "header bit flip at byte {byte_idx} bit {bit} was not detected"
            );
        }
    }

    let payload_len = encoded.len() - UDAW_HEADER_BYTES;
    for offset in 0..payload_len {
        let mut mutated = encoded.clone();
        mutated[UDAW_HEADER_BYTES + offset] ^= 0x01;
        let result = decode_container(&mutated, 1024 * 1024);
        assert!(
            matches!(result, Err(UdawStorageError::ChecksumMismatch { .. })),
            "payload bit flip at offset {offset} must return ChecksumMismatch"
        );
    }

    let payload_text = String::from_utf8_lossy(&encoded[UDAW_HEADER_BYTES..]).into_owned();
    let bpm_pos = match payload_text.find("120000") {
        Some(pos) => pos,
        None => panic!("expected bpm value 120000 in serialized json"),
    };
    let mut valid_json_tamper = encoded.clone();
    valid_json_tamper[UDAW_HEADER_BYTES + bpm_pos] = b'2';
    let parsed_still_valid_json: Result<serde_json::Value, _> =
        serde_json::from_slice(&valid_json_tamper[UDAW_HEADER_BYTES..]);
    assert!(parsed_still_valid_json.is_ok());

    let decode_res = decode_container(&valid_json_tamper, 1024 * 1024);
    assert!(matches!(
        decode_res,
        Err(UdawStorageError::ChecksumMismatch { .. })
    ));
}

#[test]
fn truncation_zero_to_99_percent_and_trailing_bytes_rejected() {
    let envelope = sample_envelope("TruncateCheck", 128_000);
    let encoded = match encode_envelope_to_container(&envelope) {
        Ok(bytes) => bytes,
        Err(err) => panic!("encode failed: {err}"),
    };

    for cut in 0..encoded.len() {
        let slice = &encoded[..cut];
        let res = decode_container(slice, 1024 * 1024);
        if cut < UDAW_HEADER_BYTES {
            assert!(matches!(res, Err(UdawStorageError::HeaderTruncated { .. })));
        } else {
            assert!(matches!(
                res,
                Err(UdawStorageError::PayloadTruncated { .. })
            ));
        }
    }

    let mut extended = encoded.clone();
    extended.push(0x00);
    assert!(matches!(
        decode_container(&extended, 1024 * 1024),
        Err(UdawStorageError::TrailingBytes { .. })
    ));

    let too_small_limit = (encoded.len() - 1) as u64;
    assert!(matches!(
        decode_container(&encoded, too_small_limit),
        Err(UdawStorageError::PayloadTooLarge { .. })
    ));
}

#[test]
fn fault_injection_500_deterministic_cases_zero_silent_corruption() {
    let node_registry = StaticNodeRegistry::new();
    let migration_registry = MigrationRegistry::default();
    let policy = UdawStoragePolicy {
        max_read_bytes: 16 * 1024 * 1024,
        require_strict_fsync: true,
        keep_rolling_backups: 3,
        allow_forward_readonly: true,
        retry_policy: AtomicWriteRetryPolicy::zero_delay(2),
    };

    let target = PathBuf::from("/virtual/session.udaw");
    let healthy_env = sample_envelope("HealthyBaseline", 110_000);
    let healthy_bytes = match encode_envelope_to_container(&healthy_env) {
        Ok(bytes) => bytes,
        Err(err) => panic!("encode failed: {err}"),
    };
    let next_env = sample_envelope("NextVersion", 132_000);

    let mut total_cases = 0_usize;

    for case_idx in 0..260_usize {
        let mut ops = MockStorageIoOps::default();
        let cut = (case_idx * 7) % healthy_bytes.len();
        ops.insert_file(&target, healthy_bytes[..cut].to_vec());
        ops.insert_file(rolling_backup_path(&target, 1), healthy_bytes.clone());

        let outcome = match load_container_with_fallback_ops(
            &target,
            policy,
            &migration_registry,
            &node_registry,
            true,
            &mut ops,
        ) {
            Ok(out) => out,
            Err(err) => panic!("truncation case {case_idx} failed to recover: {err}"),
        };
        assert!(outcome.report.used_fallback);
        assert_eq!(outcome.project.name.as_str(), "HealthyBaseline");
        assert_eq!(outcome.report.failed_candidates.len(), 1);
        total_cases += 1;
    }

    for case_idx in 0..200_usize {
        let mut ops = MockStorageIoOps::default();
        let mut corrupted = healthy_bytes.clone();
        let byte_pos = (case_idx * 13) % corrupted.len();
        corrupted[byte_pos] ^= 1_u8 << (case_idx % 8);
        ops.insert_file(&target, corrupted);
        let orphan_path = PathBuf::from("/virtual/.session.udaw.bak.9999.1");
        ops.insert_file(&orphan_path, healthy_bytes.clone());

        let outcome = match load_container_with_fallback_ops(
            &target,
            policy,
            &migration_registry,
            &node_registry,
            true,
            &mut ops,
        ) {
            Ok(out) => out,
            Err(err) => panic!("bit-flip case {case_idx} failed to recover: {err}"),
        };
        assert!(outcome.report.used_fallback);
        assert!(matches!(
            outcome.report.used_source,
            CandidateSource::OrphanBackup { .. }
        ));
        assert_eq!(outcome.project.name.as_str(), "HealthyBaseline");
        total_cases += 1;
    }

    let faults = [
        MockFault::FailStage,
        MockFault::FailBackupRename,
        MockFault::FailSwapRename,
    ];
    for case_idx in 0..60_usize {
        let fault = faults[case_idx % faults.len()];
        let mut ops = MockStorageIoOps::with_fault(fault);
        ops.insert_file(&target, healthy_bytes.clone());

        let write_policy = UdawStoragePolicy {
            keep_rolling_backups: 0,
            ..policy
        };
        let write_res = save_container_atomic_with_ops(
            &target,
            &next_env,
            DocumentAccessMode::ReadWrite,
            write_policy,
            true,
            &mut ops,
        );
        assert!(write_res.is_err());

        let recovered = match load_container_with_fallback_ops(
            &target,
            policy,
            &migration_registry,
            &node_registry,
            true,
            &mut ops,
        ) {
            Ok(out) => out,
            Err(err) => panic!("two-phase fault case {case_idx} lost healthy baseline: {err}"),
        };
        assert_eq!(recovered.project.name.as_str(), "HealthyBaseline");
        total_cases += 1;
    }

    let mut two_phase_ok_ops = MockStorageIoOps::with_fault(MockFault::FailFirstRename);
    two_phase_ok_ops.insert_file(&target, healthy_bytes.clone());
    let two_phase_policy = UdawStoragePolicy {
        keep_rolling_backups: 0,
        ..policy
    };
    let two_phase_res = save_container_atomic_with_ops(
        &target,
        &next_env,
        DocumentAccessMode::ReadWrite,
        two_phase_policy,
        true,
        &mut two_phase_ok_ops,
    );
    assert!(two_phase_res.is_ok());
    let loaded_next = match load_container_with_fallback_ops(
        &target,
        policy,
        &migration_registry,
        &node_registry,
        true,
        &mut two_phase_ok_ops,
    ) {
        Ok(out) => out,
        Err(err) => panic!("two-phase success recovery failed: {err}"),
    };
    assert_eq!(loaded_next.project.name.as_str(), "NextVersion");
    total_cases += 1;

    assert!(total_cases >= 500);
}

#[test]
fn strict_fsync_failure_is_not_silently_downgraded() {
    let target = PathBuf::from("/virtual/strict.udaw");
    let payload = encode_container(SCHEMA_VERSION_V1, UDAW_FLAG_JSON_UTF8, b"{}");
    let strict_policy = UdawStoragePolicy {
        require_strict_fsync: true,
        keep_rolling_backups: 0,
        retry_policy: AtomicWriteRetryPolicy::zero_delay(2),
        ..UdawStoragePolicy::default()
    };

    let mut ops_file = MockStorageIoOps::with_fault(MockFault::FailSyncFileTransient);
    let err_file =
        save_bytes_atomic_with_ops(&target, &payload, strict_policy, false, &mut ops_file);
    assert!(matches!(
        err_file,
        Err(UdawStorageError::StrictSyncFailed { .. })
    ));

    let mut ops_dir = MockStorageIoOps::with_fault(MockFault::FailSyncParentDir);
    let err_dir = save_bytes_atomic_with_ops(&target, &payload, strict_policy, false, &mut ops_dir);
    assert!(matches!(
        err_dir,
        Err(UdawStorageError::StrictSyncFailed { .. })
    ));

    let relaxed_policy = UdawStoragePolicy {
        require_strict_fsync: false,
        ..strict_policy
    };
    let mut ops_relaxed = MockStorageIoOps::with_fault(MockFault::FailSyncFileTransient);
    let journal = match save_bytes_atomic_with_ops(
        &target,
        &payload,
        relaxed_policy,
        false,
        &mut ops_relaxed,
    ) {
        Ok(j) => j,
        Err(err) => panic!("relaxed fsync should warn instead of fail: {err}"),
    };
    assert_eq!(journal.warnings.len(), 1);
}

#[test]
fn migration_v1_to_v2_to_v3_preserves_unknown_fields_and_writes_pre_migration_backup() {
    let node_registry = StaticNodeRegistry::new();
    let mut registry = MigrationRegistry::new(3);
    assert!(
        registry
            .register_step(Box::new(FieldRenameMigrationStep::new(
                1,
                2,
                "rename legacy_author to project_author",
                Vec::new(),
                "legacy_author",
                "project_author",
            )))
            .is_ok()
    );
    assert!(
        registry
            .register_step(Box::new(FieldDefaultMigrationStep::new(
                2,
                3,
                "insert v3 migration marker",
                vec!["project".to_owned()],
                "v3_migrated",
                serde_json::Value::Bool(true),
            )))
            .is_ok()
    );

    assert!(matches!(
        registry.register_step(Box::new(FnMigrationStep::new(
            2,
            2,
            "invalid self loop",
            |_| Ok(()),
        ))),
        Err(UdawStorageError::InvalidMigrationStep { from: 2, to: 2 })
    ));
    assert!(matches!(
        registry.register_step(Box::new(FnMigrationStep::new(
            1,
            3,
            "duplicate from v1",
            |_| Ok(()),
        ))),
        Err(UdawStorageError::DuplicateMigrationStep { from: 1 })
    ));

    let mut env_v1 = sample_envelope("MigrateProject", 124_000);
    env_v1.extra_fields.insert(
        "legacy_author".to_owned(),
        serde_json::Value::String("StudioA".to_owned()),
    );
    env_v1.extra_fields.insert(
        "custom_unknown_ext".to_owned(),
        serde_json::json!({ "keep": 42 }),
    );
    let raw_v1 = match encode_envelope_to_container(&env_v1) {
        Ok(bytes) => bytes,
        Err(err) => panic!("encode v1 failed: {err}"),
    };

    let target = PathBuf::from("/virtual/migrate.udaw");
    let mut ops = MockStorageIoOps::default();
    ops.insert_file(&target, raw_v1.clone());

    let policy = UdawStoragePolicy {
        retry_policy: AtomicWriteRetryPolicy::zero_delay(2),
        ..UdawStoragePolicy::default()
    };

    let outcome = match load_container_with_fallback_ops(
        &target,
        policy,
        &registry,
        &node_registry,
        false,
        &mut ops,
    ) {
        Ok(out) => out,
        Err(err) => panic!("v1 -> v3 migration failed: {err}"),
    };

    assert_eq!(outcome.access_mode, DocumentAccessMode::ReadWrite);
    assert_eq!(outcome.report.original_schema_version, 1);
    assert_eq!(outcome.report.final_schema_version, 3);
    assert_eq!(outcome.envelope.schema_version, 3);
    assert_eq!(outcome.report.applied_migrations.len(), 2);
    assert_eq!(
        outcome.envelope.extra_fields.get("project_author"),
        Some(&serde_json::Value::String("StudioA".to_owned()))
    );
    assert!(!outcome.envelope.extra_fields.contains_key("legacy_author"));
    assert_eq!(
        outcome.envelope.extra_fields.get("custom_unknown_ext"),
        Some(&serde_json::json!({ "keep": 42 }))
    );
    assert_eq!(
        outcome.project.extra_fields.get("v3_migrated"),
        Some(&serde_json::Value::Bool(true))
    );
    assert!(
        outcome
            .report
            .warnings
            .contains(&LoadWarning::UnknownField {
                path: "$".to_owned(),
                key: "custom_unknown_ext".to_owned(),
            })
    );

    let expected_backup = pre_migration_backup_path(&target, 1);
    assert_eq!(
        outcome.report.pre_migration_backup_path.as_ref(),
        Some(&expected_backup)
    );
    assert_eq!(ops.get_file(&expected_backup), Some(raw_v1.as_slice()));
}

#[test]
fn forward_version_v99_readonly_degraded_and_blocks_overwrite() {
    let node_registry = StaticNodeRegistry::new();
    let migration_registry = MigrationRegistry::new(CURRENT_SCHEMA_VERSION);
    let mut env_v99 = sample_envelope("FutureSession", 140_000);
    env_v99.schema_version = 99;
    env_v99.extra_fields.insert(
        "future_spatial_bus".to_owned(),
        serde_json::json!({ "channels": 12 }),
    );
    let raw_v99 = match encode_envelope_to_container(&env_v99) {
        Ok(bytes) => bytes,
        Err(err) => panic!("encode v99 failed: {err}"),
    };

    let readonly_policy = UdawStoragePolicy {
        allow_forward_readonly: true,
        retry_policy: AtomicWriteRetryPolicy::zero_delay(2),
        ..UdawStoragePolicy::default()
    };
    let decoded = match decode_bytes_with_migration(
        &raw_v99,
        readonly_policy,
        &migration_registry,
        &node_registry,
    ) {
        Ok(res) => res,
        Err(err) => panic!("forward readonly open failed: {err}"),
    };

    assert_eq!(decoded.format_kind, StorageFormatKind::UdawContainerV1);
    assert_eq!(decoded.original_schema_version, 99);
    assert_eq!(decoded.envelope.schema_version, 99);
    assert!(decoded.applied_migrations.is_empty());
    assert!(decoded.access_mode.is_read_only());
    assert_eq!(
        decoded.access_mode,
        DocumentAccessMode::ReadOnlyForwardDegraded {
            source_schema_version: 99,
            supported_schema_version: CURRENT_SCHEMA_VERSION,
        }
    );
    assert!(decoded.warnings.contains(&LoadWarning::UnknownField {
        path: "$".to_owned(),
        key: "future_spatial_bus".to_owned(),
    }));

    let mut ops = MockStorageIoOps::default();
    let target = PathBuf::from("/virtual/future.udaw");
    let save_err = save_container_atomic_with_ops(
        &target,
        &decoded.envelope,
        decoded.access_mode,
        readonly_policy,
        false,
        &mut ops,
    );
    assert!(matches!(
        save_err,
        Err(UdawStorageError::ForwardVersionWriteBlocked {
            found: 99,
            current: CURRENT_SCHEMA_VERSION,
        })
    ));

    let strict_reject_policy = UdawStoragePolicy {
        allow_forward_readonly: false,
        ..readonly_policy
    };
    let reject_err = decode_bytes_with_migration(
        &raw_v99,
        strict_reject_policy,
        &migration_registry,
        &node_registry,
    );
    assert!(matches!(
        reject_err,
        Err(UdawStorageError::UnsupportedSchemaVersion {
            found: 99,
            current: CURRENT_SCHEMA_VERSION,
        })
    ));
}

#[test]
fn legacy_raw_json_v1_seamlessly_loaded_and_upgraded_to_udaw_container() {
    let node_registry = StaticNodeRegistry::new();
    let migration_registry = MigrationRegistry::default();
    let env = sample_envelope("LegacyJsonProject", 98_000);
    let legacy_json = match encode_envelope_json(&env) {
        Ok(json) => json,
        Err(err) => panic!("legacy json encode failed: {err}"),
    };
    assert!(!is_udaw_container(legacy_json.as_bytes()));

    let target = PathBuf::from("/virtual/legacy.udaw");
    let mut ops = MockStorageIoOps::default();
    ops.insert_file(&target, legacy_json.into_bytes());

    let policy = UdawStoragePolicy {
        retry_policy: AtomicWriteRetryPolicy::zero_delay(2),
        ..UdawStoragePolicy::default()
    };

    let loaded = match load_container_with_fallback_ops(
        &target,
        policy,
        &migration_registry,
        &node_registry,
        false,
        &mut ops,
    ) {
        Ok(out) => out,
        Err(err) => panic!("legacy json load failed: {err}"),
    };
    assert_eq!(loaded.report.format_kind, StorageFormatKind::LegacyJsonV1);
    assert_eq!(loaded.project.name.as_str(), "LegacyJsonProject");

    let save_res = save_container_atomic_with_ops(
        &target,
        &loaded.envelope,
        loaded.access_mode,
        policy,
        false,
        &mut ops,
    );
    assert!(save_res.is_ok());

    let upgraded_bytes = match ops.get_file(&target) {
        Some(bytes) => bytes,
        None => panic!("upgraded file missing"),
    };
    assert!(is_udaw_container(upgraded_bytes));
    assert_eq!(&upgraded_bytes[..UDAW_MAGIC.len()], &UDAW_MAGIC);
}

#[test]
fn real_filesystem_atomic_save_rolling_backups_and_corruption_fallback() {
    let dir = unique_temp_dir("fs-fallback");
    let target = dir.join("song.udaw");
    let node_registry = StaticNodeRegistry::new();
    let migration_registry = MigrationRegistry::default();
    let policy = UdawStoragePolicy {
        keep_rolling_backups: 3,
        require_strict_fsync: true,
        ..UdawStoragePolicy::default()
    };

    for idx in 1..=4_u32 {
        let env = sample_envelope(&format!("Take_{idx}"), 110_000 + idx * 1_000);
        let res = save_container_atomic(&target, &env, policy);
        assert!(res.is_ok(), "save take {idx} failed: {res:?}");
    }

    assert!(rolling_backup_path(&target, 1).exists());
    assert!(rolling_backup_path(&target, 2).exists());
    assert!(rolling_backup_path(&target, 3).exists());

    let mut primary_bytes = match fs::read(&target) {
        Ok(bytes) => bytes,
        Err(err) => panic!("read primary failed: {err}"),
    };
    let last_idx = primary_bytes.len() - 1;
    primary_bytes[last_idx] ^= 0x80;
    assert!(fs::write(&target, &primary_bytes).is_ok());

    let bak1 = rolling_backup_path(&target, 1);
    assert!(fs::write(&bak1, &primary_bytes[..12]).is_ok());

    let recovered =
        match load_container_with_fallback(&target, policy, &migration_registry, &node_registry) {
            Ok(out) => out,
            Err(err) => panic!("real fs fallback recovery failed: {err}"),
        };
    assert!(recovered.report.used_fallback);
    assert_eq!(recovered.report.failed_candidates.len(), 2);
    assert!(matches!(
        recovered.report.used_source,
        CandidateSource::RollingBackup { slot: 2, .. }
    ));
    assert_eq!(recovered.project.name.as_str(), "Take_2");

    let readonly_mode = DocumentAccessMode::ReadOnlyForwardDegraded {
        source_schema_version: 99,
        supported_schema_version: 1,
    };
    let blocked =
        save_container_atomic_with_access_mode(&target, &recovered.envelope, readonly_mode, policy);
    assert!(matches!(
        blocked,
        Err(UdawStorageError::ForwardVersionWriteBlocked {
            found: 99,
            current: 1,
        })
    ));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn missing_migration_step_and_all_candidates_corrupted_report_explicit_errors() {
    let mut registry = MigrationRegistry::new(4);
    assert!(
        registry
            .register_step(Box::new(FnMigrationStep::new(1, 2, "v1 to v2", |_| Ok(()))))
            .is_ok()
    );
    let env_v1 = sample_envelope("BrokenChain", 120_000);
    let raw_value = match serde_json::to_value(&env_v1) {
        Ok(val) => val,
        Err(err) => panic!("serialize failed: {err}"),
    };
    let err = registry.migrate_json_value(raw_value, ForwardVersionMode::Reject);
    assert!(matches!(
        err,
        Err(UdawStorageError::MigrationStepMissing { from: 2, target: 4 })
    ));

    let target = PathBuf::from("/virtual/dead.udaw");
    let mut ops = MockStorageIoOps::default();
    ops.insert_file(&target, b"corrupted-not-json".to_vec());
    ops.insert_file(rolling_backup_path(&target, 1), b"{bad json".to_vec());

    let node_registry = StaticNodeRegistry::new();
    let default_registry = MigrationRegistry::default();
    let load_err = load_container_with_fallback_ops(
        &target,
        UdawStoragePolicy::default(),
        &default_registry,
        &node_registry,
        false,
        &mut ops,
    );
    assert!(matches!(
        load_err,
        Err(UdawStorageError::AllCandidatesCorrupted { attempts, .. }) if attempts.len() == 2
    ));
}
