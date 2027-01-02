use super::{
    BatchOperation, CollapseState, EffectiveAudibility, FolderBatchScope, FolderCollapseMuteLedger,
    FolderCollapseSpecError, FolderId, FolderMuteSummary, FolderSoloSummary, TrackId,
    TrackMuteState, TrackSoloState, badge_label_zh, mute_summary_label_zh, operation_label_zh,
    solo_summary_label_zh,
};

fn build_sample_ledger() -> FolderCollapseMuteLedger {
    let mut ledger = FolderCollapseMuteLedger::new();
    let _ = ledger.register_folder(FolderId(1), "鼓组总线", None);
    let _ = ledger.register_folder(FolderId(2), "军鼓子组", Some(FolderId(1)));
    let _ = ledger.register_track(TrackId(10), "底鼓", Some(FolderId(1)));
    let _ = ledger.register_track(TrackId(11), "军鼓顶麦", Some(FolderId(2)));
    let _ = ledger.register_track(TrackId(12), "军鼓底麦", Some(FolderId(2)));
    let _ = ledger.register_track(TrackId(20), "主唱", None);
    ledger
}

#[test]
fn folder_register_validation_and_depth_limit() {
    let mut ledger = FolderCollapseMuteLedger::with_limits(2, 16);
    assert_eq!(
        ledger.register_folder(FolderId(1), "   ", None),
        Err(FolderCollapseSpecError::EmptyName)
    );
    assert!(ledger.register_folder(FolderId(1), "总组", None).is_ok());
    assert_eq!(
        ledger.register_folder(FolderId(1), "重复总组", None),
        Err(FolderCollapseSpecError::DuplicateFolder(FolderId(1)))
    );
    assert_eq!(
        ledger.register_folder(FolderId(2), "循环", Some(FolderId(2))),
        Err(FolderCollapseSpecError::SelfParentFolder(FolderId(2)))
    );
    assert_eq!(
        ledger.register_folder(FolderId(2), "缺失父级", Some(FolderId(99))),
        Err(FolderCollapseSpecError::FolderNotFound(FolderId(99)))
    );
    assert!(
        ledger
            .register_folder(FolderId(2), "二层", Some(FolderId(1)))
            .is_ok()
    );
    let err = ledger.register_folder(FolderId(3), "三层", Some(FolderId(2)));
    assert_eq!(
        err,
        Err(FolderCollapseSpecError::NestingDepthExceeded {
            max_depth: 2,
            actual_depth: 3,
        })
    );
}

#[test]
fn collapse_summary_and_visibility_filtering() {
    let mut ledger = build_sample_ledger();
    assert_eq!(ledger.visible_tracks().len(), 4);
    assert_eq!(ledger.visible_folders().len(), 2);

    let _ = ledger.set_track_mute(TrackId(11), TrackMuteState::Muted);
    let badge = match ledger.set_folder_collapse(FolderId(2), CollapseState::Collapsed) {
        Ok(b) => b,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误：{}", err);
            return;
        }
    };
    assert!(badge.is_collapsed);
    assert_eq!(badge.child_track_count, 2);
    assert_eq!(badge.muted_child_count, 1);
    assert_eq!(badge.mute_summary, FolderMuteSummary::PartiallyMuted);
    assert_eq!(badge.effective_audible_count, 1);
    assert_eq!(ledger.visible_tracks(), vec![TrackId(10), TrackId(20)]);

    let _ = ledger.set_folder_collapse(FolderId(1), CollapseState::Collapsed);
    assert_eq!(ledger.visible_tracks(), vec![TrackId(20)]);
    assert_eq!(ledger.visible_folders(), vec![FolderId(1)]);

    let label = badge_label_zh(&badge);
    assert!(label.contains("已折叠"));
    assert!(label.contains("部分静音"));
}

#[test]
fn batch_mute_toggle_and_scope_isolation() {
    let mut ledger = build_sample_ledger();
    let rec = ledger.apply_batch(
        FolderId(1),
        FolderBatchScope::DirectChildren,
        BatchOperation::MuteAll,
        0,
    );
    assert!(rec.is_ok());
    assert_eq!(
        ledger.track(TrackId(10)).map(|t| t.mute),
        Some(TrackMuteState::Muted)
    );
    assert_eq!(
        ledger.track(TrackId(11)).map(|t| t.mute),
        Some(TrackMuteState::Unmuted)
    );

    let rec2 = ledger.apply_batch(
        FolderId(1),
        FolderBatchScope::RecursiveDescendants,
        BatchOperation::ToggleMute,
        1,
    );
    assert!(rec2.is_ok());
    assert_eq!(
        ledger.track(TrackId(11)).map(|t| t.mute),
        Some(TrackMuteState::Muted)
    );
    assert_eq!(
        ledger.track(TrackId(12)).map(|t| t.mute),
        Some(TrackMuteState::Muted)
    );

    let rec3 = ledger.apply_batch(
        FolderId(1),
        FolderBatchScope::RecursiveDescendants,
        BatchOperation::ToggleMute,
        2,
    );
    assert!(rec3.is_ok());
    assert_eq!(
        ledger.track(TrackId(10)).map(|t| t.mute),
        Some(TrackMuteState::Unmuted)
    );
    assert_eq!(
        ledger.track(TrackId(11)).map(|t| t.mute),
        Some(TrackMuteState::Unmuted)
    );
}

#[test]
fn solo_safe_and_locked_or_frozen_protection() {
    let mut ledger = build_sample_ledger();
    let _ = ledger.set_track_solo(TrackId(12), TrackSoloState::SoloSafe);
    let _ = ledger.set_track_locked(TrackId(11), true);
    let _ = ledger.set_track_frozen(TrackId(10), true);

    let preview = match ledger.preview_batch(
        FolderId(1),
        FolderBatchScope::RecursiveDescendants,
        BatchOperation::SoloAll,
    ) {
        Ok(p) => p,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误：{}", err);
            return;
        }
    };
    assert!(preview.skipped_locked_tracks.contains(&TrackId(10)));
    assert!(preview.skipped_locked_tracks.contains(&TrackId(11)));
    assert!(preview.preserved_solo_safe_tracks.contains(&TrackId(12)));
    assert!(preview.affected_tracks.is_empty());

    let _ = ledger.set_track_frozen(TrackId(10), false);
    let _ = ledger.apply_batch(
        FolderId(1),
        FolderBatchScope::RecursiveDescendants,
        BatchOperation::SoloAll,
        0,
    );
    assert_eq!(
        ledger.track(TrackId(10)).map(|t| t.solo),
        Some(TrackSoloState::Soloed)
    );
    assert_eq!(
        ledger.track(TrackId(12)).map(|t| t.solo),
        Some(TrackSoloState::SoloSafe)
    );
    assert_eq!(
        ledger.effective_track_audibility(TrackId(12)),
        Ok(EffectiveAudibility::SoloSafeAudible)
    );
    assert_eq!(
        ledger.effective_track_audibility(TrackId(20)),
        Ok(EffectiveAudibility::MutedBySolo)
    );

    let badge = match ledger.summarize_folder(FolderId(1), FolderBatchScope::RecursiveDescendants) {
        Ok(b) => b,
        Err(err) => {
            assert!(err.to_string().is_empty(), "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(badge.solo_summary, FolderSoloSummary::PartiallySoloed);
    assert!(badge.has_protected_child);
}

#[test]
fn locked_folder_and_revision_conflict_rejected() {
    let mut ledger = build_sample_ledger();
    let _ = ledger.set_folder_locked(FolderId(1), true);
    assert_eq!(
        ledger.apply_batch(
            FolderId(1),
            FolderBatchScope::RecursiveDescendants,
            BatchOperation::MuteAll,
            0,
        ),
        Err(FolderCollapseSpecError::FolderProtected(FolderId(1)))
    );
    let _ = ledger.set_folder_locked(FolderId(1), false);
    assert_eq!(
        ledger.apply_batch(
            FolderId(1),
            FolderBatchScope::RecursiveDescendants,
            BatchOperation::MuteAll,
            5,
        ),
        Err(FolderCollapseSpecError::RevisionConflict {
            expected: 5,
            actual: 0,
        })
    );
}

#[test]
fn undo_redo_roundtrip_and_parent_mute_propagation() {
    let mut ledger = build_sample_ledger();
    assert_eq!(
        ledger.undo_last(),
        Err(FolderCollapseSpecError::NothingToUndo)
    );
    assert_eq!(
        ledger.redo_last(),
        Err(FolderCollapseSpecError::NothingToRedo)
    );

    let before_map = ledger.effective_audibility_map();
    let _ = ledger.apply_batch(
        FolderId(1),
        FolderBatchScope::RecursiveDescendants,
        BatchOperation::MuteAll,
        0,
    );
    assert_eq!(ledger.revision(), 1);
    assert_eq!(ledger.undo_len(), 1);
    assert_eq!(
        ledger.effective_track_audibility(TrackId(11)),
        Ok(EffectiveAudibility::MutedExplicit)
    );

    assert!(ledger.undo_last().is_ok());
    assert_eq!(ledger.revision(), 0);
    assert_eq!(ledger.redo_len(), 1);
    assert_eq!(ledger.effective_audibility_map(), before_map);

    assert!(ledger.redo_last().is_ok());
    assert_eq!(ledger.revision(), 1);
    assert_eq!(
        ledger.effective_track_audibility(TrackId(10)),
        Ok(EffectiveAudibility::MutedExplicit)
    );

    let _ = ledger.undo_last();
    let _ = ledger.set_folder_own_mute(FolderId(1), TrackMuteState::Muted);
    assert_eq!(
        ledger.effective_track_audibility(TrackId(12)),
        Ok(EffectiveAudibility::MutedByParent)
    );
}

#[test]
fn chinese_labels_and_error_display_coverage() {
    assert_eq!(operation_label_zh(BatchOperation::MuteAll), "批量静音子轨");
    assert_eq!(mute_summary_label_zh(FolderMuteSummary::Empty), "空文件夹");
    assert_eq!(
        solo_summary_label_zh(FolderSoloSummary::AllSoloed),
        "全部独奏"
    );

    let msg = FolderCollapseSpecError::RevisionConflict {
        expected: 2,
        actual: 4,
    }
    .to_string();
    assert!(msg.contains("修订号冲突"));
    assert!(msg.contains('2'));
    assert!(msg.contains('4'));
}
