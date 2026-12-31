use super::*;

fn sample_clip(id: u64, start_tick: u64, len_tick: u64) -> SnapshotClipRecord {
    SnapshotClipRecord {
        clip_id: SnapshotClipId(id),
        take_lane_id: 1,
        source_tag: "vocal_take_a.wav".to_owned(),
        start_tick,
        len_tick,
        source_offset_frames: 0,
        gain_millidb: 0,
        muted: false,
        fade: ClipFadeSpec::default(),
    }
}

#[test]
fn snapshot_tree_fork_lineage_and_protection() -> Result<(), SnapshotDiffError> {
    let mut tree = PlaylistSnapshotTree::new(SnapshotTrackId(7), "主唱初版")?;
    let root = tree.root_version;
    let chorus = tree.fork_from_active("副歌爆发版", false)?;
    let bridge = tree.fork_version(chorus, "桥段抒情版", true)?;

    assert_eq!(tree.children_of(root), vec![chorus]);
    assert_eq!(tree.children_of(chorus), vec![bridge]);
    assert_eq!(tree.ancestors_of(bridge)?, vec![bridge, chorus, root]);
    assert_eq!(tree.lowest_common_ancestor(chorus, bridge)?, chorus);

    assert_eq!(
        tree.delete_version(root),
        Err(SnapshotDiffError::CannotDeleteActiveVersion(root))
    );
    tree.switch_active_version(bridge)?;
    assert_eq!(
        tree.delete_version(root),
        Err(SnapshotDiffError::CannotDeleteRootVersion(root))
    );
    assert_eq!(
        tree.delete_version(bridge),
        Err(SnapshotDiffError::CannotDeleteActiveVersion(bridge))
    );
    assert_eq!(
        tree.delete_version(chorus),
        Err(SnapshotDiffError::CannotDeleteVersionWithChildren(chorus))
    );

    tree.switch_active_version(root)?;
    assert_eq!(
        tree.delete_version(bridge),
        Err(SnapshotDiffError::CannotDeletePinnedVersion(bridge))
    );
    tree.set_pinned(bridge, false)?;
    tree.delete_version(bridge)?;
    tree.delete_version(chorus)?;
    assert_eq!(tree.nodes.len(), 1);
    tree.verify_all_integrity()?;
    Ok(())
}

#[test]
fn diff_detects_add_remove_modify_and_fade_parameters() -> Result<(), SnapshotDiffError> {
    let mut tree = PlaylistSnapshotTree::new(SnapshotTrackId(1), "基础版本")?;
    let base = tree.root_version;
    tree.apply_clip_upsert(base, sample_clip(1, 0, 1000))?;
    tree.apply_clip_upsert(base, sample_clip(2, 1000, 1000))?;

    let branch = tree.fork_version(base, "对比版本", false)?;
    let identical_diff = tree.diff_versions(base, branch)?;
    assert!(!identical_diff.skipped_identical);
    assert_eq!(identical_diff.changed_count, 0);

    let same_diff = tree.diff_versions(base, base)?;
    assert!(same_diff.skipped_identical);
    assert_eq!(same_diff.changed_count, 0);

    tree.apply_clip_remove(branch, SnapshotClipId(1))?;
    let mut fade_after = ClipFadeSpec::default();
    fade_after.fade_in_ticks = 120;
    fade_after.fade_out_ticks = 240;
    fade_after.in_curve = FadeCurveKind::SCurve;
    fade_after.crossfade_ms_x10 = 185;
    fade_after.zero_cross_snap = false;
    tree.apply_clip_fade_update(branch, SnapshotClipId(2), fade_after)?;
    tree.apply_clip_upsert(branch, sample_clip(3, 2000, 800))?;

    let report = tree.diff_versions(base, branch)?;
    assert_eq!(report.added_count, 1);
    assert_eq!(report.removed_count, 1);
    assert_eq!(report.modified_count, 1);
    assert_eq!(report.fade_modified_count, 1);
    assert_eq!(report.changed_count, 3);
    assert_eq!(report.entries[0].clip_id, SnapshotClipId(1));
    assert_eq!(report.entries[0].kind, ClipDiffKind::Removed);
    assert_eq!(report.entries[1].clip_id, SnapshotClipId(2));
    match &report.entries[1].kind {
        ClipDiffKind::Modified { changes } => {
            assert!(changes.is_fade_only());
            assert!(changes.is_metadata_only());
            assert!(changes.fade_in_changed);
            assert!(changes.fade_out_changed);
            assert!(changes.fade_curve_changed);
            assert!(changes.crossfade_changed);
            assert!(changes.zero_cross_changed);
            assert!(!changes.span_changed);
        }
        other => assert_eq!(*other, ClipDiffKind::Removed),
    }
    match report.entries[1].fade_diff {
        Some(diff) => assert_eq!(diff.after, fade_after),
        None => assert!(false),
    }
    assert_eq!(report.entries[2].clip_id, SnapshotClipId(3));
    assert_eq!(report.entries[2].kind, ClipDiffKind::Added);
    Ok(())
}

#[test]
fn atomic_undo_redo_and_multi_step_rollback() -> Result<(), SnapshotDiffError> {
    let mut tree = PlaylistSnapshotTree::new(SnapshotTrackId(9), "主版本")?;
    let v1 = tree.root_version;
    let initial_fp = tree.node(v1)?.fingerprint;

    let tx1 = tree.apply_clip_upsert(v1, sample_clip(10, 0, 500))?;
    let after_tx1_fp = tree.node(v1)?.fingerprint;
    let tx2 = tree.apply_clip_upsert(v1, sample_clip(11, 500, 500))?;
    let after_tx2_fp = tree.node(v1)?.fingerprint;

    let mut fade = ClipFadeSpec::default();
    fade.fade_in_ticks = 64;
    let tx3 = tree.apply_clip_fade_update(v1, SnapshotClipId(10), fade)?;
    let after_tx3_fp = tree.node(v1)?.fingerprint;
    assert_ne!(initial_fp, after_tx1_fp);
    assert_ne!(after_tx1_fp, after_tx2_fp);
    assert_ne!(after_tx2_fp, after_tx3_fp);
    assert_eq!(tree.undo_depth(), 3);
    assert_eq!(tree.redo_depth(), 0);

    let undone = tree.undo()?;
    assert_eq!(undone.tx_id, tx3.tx_id);
    assert_eq!(tree.node(v1)?.fingerprint, after_tx2_fp);
    assert_eq!(tree.redo_depth(), 1);

    let redone = tree.redo()?;
    assert_eq!(redone.tx_id, tx3.tx_id);
    assert_eq!(tree.node(v1)?.fingerprint, after_tx3_fp);

    let rolled = tree.rollback_to_tx(tx2.tx_id)?;
    assert_eq!(rolled.len(), 2);
    assert_eq!(rolled[0].tx_id, tx3.tx_id);
    assert_eq!(rolled[1].tx_id, tx2.tx_id);
    assert_eq!(tree.node(v1)?.fingerprint, after_tx1_fp);

    tree.undo()?;
    assert_eq!(tree.node(v1)?.fingerprint, initial_fp);
    assert_eq!(tree.undo(), Err(SnapshotDiffError::NothingToUndo));
    assert_eq!(tx1.fingerprint_before, initial_fp);
    Ok(())
}

#[test]
fn promote_window_is_bounded_and_undoable() -> Result<(), SnapshotDiffError> {
    let mut tree = PlaylistSnapshotTree::new(SnapshotTrackId(3), "当前主轨")?;
    let active = tree.root_version;
    tree.apply_clip_upsert(active, sample_clip(1, 0, 400))?;
    tree.apply_clip_upsert(active, sample_clip(2, 500, 400))?;
    tree.apply_clip_upsert(active, sample_clip(3, 1200, 400))?;
    let before_fp = tree.node(active)?.fingerprint;

    let alt = tree.fork_version(active, "备选副歌", false)?;
    let mut replacement = sample_clip(2, 500, 400);
    replacement.source_tag = "vocal_take_b.wav".to_owned();
    replacement.gain_millidb = 150;
    tree.apply_clip_upsert(alt, replacement.clone())?;
    tree.apply_clip_upsert(alt, sample_clip(4, 1500, 300))?;

    tree.promote_window(alt, active, 450, 500)?;
    assert_eq!(
        tree.node(active)?.clips.get(&SnapshotClipId(2)),
        Some(&replacement)
    );
    assert_eq!(
        tree.node(active)?
            .clips
            .get(&SnapshotClipId(1))
            .map(|c| c.start_tick),
        Some(0)
    );
    assert!(!tree.node(active)?.clips.contains_key(&SnapshotClipId(4)));

    tree.undo()?;
    assert_eq!(tree.node(active)?.fingerprint, before_fp);
    Ok(())
}

#[test]
fn three_way_conflicts_and_fnv1a_tamper_detection() -> Result<(), SnapshotDiffError> {
    let mut tree = PlaylistSnapshotTree::new(SnapshotTrackId(4), "共同祖先")?;
    let base = tree.root_version;
    tree.apply_clip_upsert(base, sample_clip(1, 0, 400))?;
    tree.apply_clip_upsert(base, sample_clip(2, 400, 400))?;

    let ours = tree.fork_version(base, "分支甲", false)?;
    let theirs = tree.fork_version(base, "分支乙", false)?;

    let mut our_c1 = sample_clip(1, 0, 400);
    our_c1.gain_millidb = 200;
    let mut their_c1 = sample_clip(1, 0, 400);
    their_c1.gain_millidb = -150;
    tree.apply_clip_upsert(ours, our_c1)?;
    tree.apply_clip_upsert(theirs, their_c1)?;

    let mut our_c2 = sample_clip(2, 400, 400);
    our_c2.muted = true;
    tree.apply_clip_upsert(ours, our_c2)?;
    tree.apply_clip_remove(theirs, SnapshotClipId(2))?;

    let mut our_c3 = sample_clip(3, 800, 300);
    our_c3.source_tag = "take_x.wav".to_owned();
    let mut their_c3 = sample_clip(3, 800, 300);
    their_c3.source_tag = "take_y.wav".to_owned();
    tree.apply_clip_upsert(ours, our_c3)?;
    tree.apply_clip_upsert(theirs, their_c3)?;

    let conflicts = tree.three_way_conflicts(base, ours, theirs)?;
    assert_eq!(conflicts.len(), 3);
    assert_eq!(
        conflicts[0].kind,
        ThreeWayConflictKind::BothModifiedSameClip
    );
    assert_eq!(
        conflicts[1].kind,
        ThreeWayConflictKind::ModifyDeleteConflict
    );
    assert_eq!(
        conflicts[2].kind,
        ThreeWayConflictKind::BothAddedDifferentContent
    );

    let digest = tree.branch_digest(ours)?;
    assert_eq!(digest.fingerprint_hex.len(), 16);
    assert_eq!(digest.clip_count, 3);

    if let Some(node) = tree.nodes.get_mut(&theirs) {
        node.fingerprint ^= 1;
    }
    assert!(matches!(
        tree.verify_version_integrity(theirs),
        Err(SnapshotDiffError::FingerprintMismatch { .. })
    ));
    assert!(matches!(
        tree.undo(),
        Err(SnapshotDiffError::FingerprintMismatch { .. })
    ));
    Ok(())
}

#[test]
fn validation_and_error_messages_are_chinese() -> Result<(), SnapshotDiffError> {
    let mut tree = PlaylistSnapshotTree::new(SnapshotTrackId(5), "校验测试")?;
    let v = tree.root_version;
    let empty_err = PlaylistSnapshotTree::new(SnapshotTrackId(5), "   ");
    assert_eq!(empty_err, Err(SnapshotDiffError::EmptyVersionLabel));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("不能为空"));
    }

    let mut bad_fade = sample_clip(1, 0, 100);
    bad_fade.fade.fade_in_ticks = 101;
    let err = tree.apply_clip_upsert(v, bad_fade);
    assert!(matches!(
        err,
        Err(SnapshotDiffError::InvalidFadeDuration { .. })
    ));

    let mut bad_xfade = sample_clip(2, 0, 200);
    bad_xfade.fade.crossfade_ms_x10 = 10;
    let err = tree.apply_clip_upsert(v, bad_xfade);
    assert!(matches!(
        err,
        Err(SnapshotDiffError::InvalidCrossfadeDuration { .. })
    ));
    assert_eq!(tree.node(v)?.clips.len(), 0);
    Ok(())
}
