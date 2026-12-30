use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::autosave_runtime::{LocalProcessProbe, SESSION_LOCK_FILE_NAME};
use crate::model::Project;
use crate::patch::{NonEmptyString, StaticNodeRegistry};
use crate::persistence::{ProjectEnvelope, encode_envelope_json};
use crate::project_doctor::{RepairOptions, register_bypass_placeholder};
use crate::recovery_orchestrator::{
    OrphanArtifactKind, OrphanSnapshotCandidate, OrphanSnapshotPolicy, RecoveryIssueCategory,
    RecoveryOrchestrator,
};
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

fn unique_temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    std::env::temp_dir().join(format!(
        "unbound_daw_recovery_orch_{tag}_{}_{nanos}",
        std::process::id()
    ))
}

#[test]
fn diagnose_and_compare_corrupt_l1_bom_and_clean_project() {
    let mut registry = StaticNodeRegistry::new();
    register_bypass_placeholder(&mut registry);

    let envelope = ProjectEnvelope::v1(Project::new(
        NonEmptyString::new("doctor_test").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    ));
    let valid_json = encode_envelope_json(&envelope).unwrap();

    let clean = RecoveryOrchestrator::diagnose_and_compare_bytes(
        valid_json.as_bytes(),
        &registry,
        &RepairOptions::default(),
    )
    .unwrap();
    assert!(!clean.was_corrupted);
    assert!(!clean.repaired);
    assert!(clean.repaired_sha256.is_some());

    let mut bom_bytes = vec![0xEF, 0xBB, 0xBF];
    bom_bytes.extend_from_slice(valid_json.as_bytes());
    let repaired = RecoveryOrchestrator::diagnose_and_compare_bytes(
        &bom_bytes,
        &registry,
        &RepairOptions::default(),
    )
    .unwrap();
    assert!(repaired.was_corrupted);
    assert!(repaired.repaired);
    assert!(repaired.finding_count >= 1);
    assert_eq!(repaired.tracks_before, repaired.tracks_after);
}

#[test]
fn orphan_cleanup_protects_active_lease_and_latest_base_frame() {
    let root = unique_temp_dir("orphan");
    fs::create_dir_all(&root).unwrap();

    let lease_path = root.join(SESSION_LOCK_FILE_NAME);
    let base_path = root.join("frame_000042.base.json");
    let stale_old = root.join("frame_000001.base.json");
    let stale_quarantine = root.join("corrupt_old.quarantine");

    fs::write(&lease_path, b"lease").unwrap();
    fs::write(&base_path, b"base-frame").unwrap();
    fs::write(&stale_old, vec![b'x'; 2048]).unwrap();
    fs::write(&stale_quarantine, vec![b'y'; 4096]).unwrap();

    let candidates = vec![
        OrphanSnapshotCandidate {
            path: lease_path.clone(),
            byte_len: 5,
            age_days: 99,
            kind: OrphanArtifactKind::SnapshotFrame,
        },
        OrphanSnapshotCandidate {
            path: base_path.clone(),
            byte_len: 10,
            age_days: 30,
            kind: OrphanArtifactKind::SnapshotFrame,
        },
        OrphanSnapshotCandidate {
            path: stale_old.clone(),
            byte_len: 2048,
            age_days: 20,
            kind: OrphanArtifactKind::SnapshotFrame,
        },
        OrphanSnapshotCandidate {
            path: stale_quarantine.clone(),
            byte_len: 4096,
            age_days: 25,
            kind: OrphanArtifactKind::QuarantineArchive,
        },
    ];

    let mut protected = BTreeSet::new();
    protected.insert(base_path.clone());

    let plan = RecoveryOrchestrator::plan_orphan_cleanup(
        &candidates,
        &protected,
        OrphanSnapshotPolicy::default(),
    );
    assert_eq!(plan.protected_items.len(), 2);
    assert_eq!(plan.reclaimable_items.len(), 2);
    assert_eq!(plan.total_reclaimable_bytes, 6144);

    let outcome = RecoveryOrchestrator::execute_orphan_cleanup(&plan).unwrap();
    assert_eq!(outcome.removed_files, 2);
    assert_eq!(outcome.reclaimed_bytes, 6144);
    assert_eq!(outcome.protected_preserved, 2);
    assert!(lease_path.exists());
    assert!(base_path.exists());
    assert!(!stale_old.exists());
    assert!(!stale_quarantine.exists());

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn inspect_clean_workspace_returns_clean_snapshot() {
    let root = unique_temp_dir("clean_ws");
    fs::create_dir_all(&root).unwrap();
    let probe = LocalProcessProbe;
    let snap = RecoveryOrchestrator::inspect_workspace(
        &root,
        None,
        30_000,
        1_760_000_000_000,
        &probe,
        OrphanSnapshotPolicy::default(),
    )
    .unwrap();
    assert_eq!(snap.category, RecoveryIssueCategory::CleanWorkspace);
    assert!(!snap.needs_recovery);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/recovery_orchestrator");
    let entries = fs::read_dir(&dir).unwrap();
    let mut checked = BTreeSet::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("")
            .to_string();
        let content = fs::read_to_string(&path).unwrap();
        assert!(!content.contains(concat!("/", "/")), "comment in {name}");
        assert!(
            !content.contains(concat!("/", "*")),
            "block comment in {name}"
        );
        if name != "tests.rs" {
            for forbidden in [
                "unsafe",
                "extern ",
                concat!("Hash", "Map"),
                concat!("Hash", "Set"),
                ".unwrap(",
                ".expect(",
                "panic!(",
                "todo!(",
                "unimplemented!(",
            ] {
                assert!(
                    !content.contains(forbidden),
                    "forbidden token {forbidden} in {name}"
                );
            }
        }
        checked.insert(name);
    }
    assert!(checked.len() >= 4);
}
