use std::fs;

use unbound_daw_core::autosave::{
    AutosaveError, AutosavePolicy, RecoveryAction, RecoveryOutcome, apply_recovery_action,
    detect_recovery_candidate, mark_clean_shutdown, write_autosave_slot,
};
use unbound_daw_core::id::ProjectRevision;
use unbound_daw_core::persistence::{load_file, sync_file_write_handle, write_bytes_atomic};
use unbound_daw_core::timebase::BeatUnit;

use super::{build_registry, build_two_track_project, unique_temp_dir};

#[test]
fn autosave_rotation_corrupt_slot_fallback_and_recovery_actions() {
    let registry = build_registry();
    let slot_dir = unique_temp_dir("autosave_flow");
    let policy = AutosavePolicy {
        max_slots: 3,
        ..AutosavePolicy::default()
    };

    let mut project = build_two_track_project(120_000, 4, BeatUnit::Quarter);
    let mut entries = Vec::new();
    for rev in 1_u64..=5 {
        project.revision = ProjectRevision::new(rev);
        let entry = write_autosave_slot(
            &slot_dir,
            "session-main",
            Some(&slot_dir.join("main.udaw.json")),
            &project,
            &policy,
            1_760_000_000_000 + rev * 1000,
        )
        .expect("write slot");
        entries.push(entry);
    }

    assert!(!slot_dir.join(&entries[0].relative_file_name).exists());
    assert!(!slot_dir.join(&entries[1].relative_file_name).exists());
    assert!(slot_dir.join(&entries[2].relative_file_name).exists());
    assert!(slot_dir.join(&entries[3].relative_file_name).exists());
    assert!(slot_dir.join(&entries[4].relative_file_name).exists());

    let newest_path = slot_dir.join(&entries[4].relative_file_name);
    fs::write(&newest_path, b"corrupted truncated json").expect("corrupt newest slot");

    let candidate = detect_recovery_candidate(&slot_dir, &registry)
        .expect("detect")
        .expect("candidate");
    assert_eq!(candidate.sequence, 4);
    assert_eq!(candidate.project_revision, ProjectRevision::new(4));
    assert_eq!(candidate.skipped_corrupt_slots, 1);

    let recovered =
        apply_recovery_action(&slot_dir, RecoveryAction::Recover, &registry).expect("recover");
    match recovered {
        RecoveryOutcome::Recovered { outcome, slot } => {
            assert_eq!(slot.sequence, 4);
            assert_eq!(outcome.project.revision, ProjectRevision::new(4));
        }
        other => panic!("expected Recovered, got {other:?}"),
    }

    let backed_up = apply_recovery_action(&slot_dir, RecoveryAction::KeepBackup, &registry)
        .expect("keep backup");
    match backed_up {
        RecoveryOutcome::BackedUp {
            backup_path,
            removed_slots,
        } => {
            assert_eq!(removed_slots, 3);
            assert!(backup_path.exists());
            let loaded = load_file(&backup_path, &registry).expect("load backup");
            assert_eq!(loaded.project.revision, ProjectRevision::new(4));
        }
        other => panic!("expected BackedUp, got {other:?}"),
    }
    assert!(
        detect_recovery_candidate(&slot_dir, &registry)
            .expect("detect after backup")
            .is_none()
    );

    project.revision = ProjectRevision::new(6);
    write_autosave_slot(
        &slot_dir,
        "session-main",
        None,
        &project,
        &policy,
        2_000_000,
    )
    .expect("write slot 6");
    mark_clean_shutdown(&slot_dir, ProjectRevision::new(6)).expect("clean shutdown");
    assert!(
        detect_recovery_candidate(&slot_dir, &registry)
            .expect("detect after clean shutdown")
            .is_none()
    );

    project.revision = ProjectRevision::new(7);
    write_autosave_slot(
        &slot_dir,
        "session-main",
        None,
        &project,
        &policy,
        2_001_000,
    )
    .expect("write slot 7");
    assert!(
        detect_recovery_candidate(&slot_dir, &registry)
            .expect("detect dirty rev 7")
            .is_some()
    );

    let discarded =
        apply_recovery_action(&slot_dir, RecoveryAction::Discard, &registry).expect("discard");
    assert_eq!(discarded, RecoveryOutcome::Discarded { removed_slots: 2 });
    assert!(
        detect_recovery_candidate(&slot_dir, &registry)
            .expect("detect after discard")
            .is_none()
    );
    assert!(matches!(
        apply_recovery_action(&slot_dir, RecoveryAction::Recover, &registry),
        Err(AutosaveError::NoRecoveryCandidate)
    ));

    let atomic_path = slot_dir.join("atomic_overwrite.bin");
    write_bytes_atomic(&atomic_path, b"first payload").expect("atomic write 1");
    write_bytes_atomic(&atomic_path, b"second payload").expect("atomic write 2");
    sync_file_write_handle(&atomic_path).expect("sync write handle");
    assert_eq!(fs::read(&atomic_path).expect("read"), b"second payload");

    let _ = fs::remove_dir_all(&slot_dir);
}
