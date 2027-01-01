use super::{
    AnchorDomain, AutomationAnchor, AutomationPointId, CrossBoundaryPolicy, EditGroupId, LockMode,
    MarkerAnchor, MarkerId, RippleCouplingPolicy, RippleDirection, RippleEditCommand,
    RippleLockError, RippleLockLedger, RippleLockSnapshot, RippleScope, SignatureAnchor,
    SignaturePointId, TempoAnchor, TempoPointId, TimeSignatureValue, TrackId, apply_ripple_plan,
    compute_ripple_plan, domain_label_zh, lock_mode_label_zh, redo_ripple_entry, scope_label_zh,
    snapshot_digest_fnv1a64, undo_ripple_entry, validate_snapshot,
};

fn base_snapshot() -> RippleLockSnapshot {
    let mut snap = RippleLockSnapshot::default();
    snap.markers.insert(
        MarkerId(1),
        MarkerAnchor {
            id: MarkerId(1),
            tick: 0,
            name_zh: "前奏".to_string(),
            lock_mode: LockMode::FollowRipple,
            is_region_end: false,
        },
    );
    snap.markers.insert(
        MarkerId(2),
        MarkerAnchor {
            id: MarkerId(2),
            tick: 3_840,
            name_zh: "主歌".to_string(),
            lock_mode: LockMode::FollowRipple,
            is_region_end: false,
        },
    );
    snap.tempos.insert(
        TempoPointId(1),
        TempoAnchor {
            id: TempoPointId(1),
            tick: 0,
            bpm_milli: 120_000,
            lock_mode: LockMode::FollowRipple,
        },
    );
    snap.tempos.insert(
        TempoPointId(2),
        TempoAnchor {
            id: TempoPointId(2),
            tick: 3_840,
            bpm_milli: 128_000,
            lock_mode: LockMode::FollowRipple,
        },
    );
    snap.signatures.insert(
        SignaturePointId(1),
        SignatureAnchor {
            id: SignaturePointId(1),
            tick: 0,
            signature: TimeSignatureValue {
                numerator: 4,
                denominator: 4,
            },
            lock_mode: LockMode::FollowRipple,
            bar_aligned: true,
        },
    );
    snap.signatures.insert(
        SignaturePointId(2),
        SignatureAnchor {
            id: SignaturePointId(2),
            tick: 3_840,
            signature: TimeSignatureValue {
                numerator: 4,
                denominator: 4,
            },
            lock_mode: LockMode::FollowRipple,
            bar_aligned: true,
        },
    );
    snap.automations.insert(
        AutomationPointId(1),
        AutomationAnchor {
            id: AutomationPointId(1),
            track_id: TrackId(1),
            lane_id: 0,
            tick: 1_920,
            value_bp: 0,
            lock_mode: LockMode::FollowRipple,
        },
    );
    snap.automations.insert(
        AutomationPointId(2),
        AutomationAnchor {
            id: AutomationPointId(2),
            track_id: TrackId(1),
            lane_id: 0,
            tick: 3_840,
            value_bp: 2_500,
            lock_mode: LockMode::FollowRipple,
        },
    );
    snap.automations.insert(
        AutomationPointId(3),
        AutomationAnchor {
            id: AutomationPointId(3),
            track_id: TrackId(2),
            lane_id: 0,
            tick: 3_840,
            value_bp: -1_200,
            lock_mode: LockMode::FollowRipple,
        },
    );
    snap
}

#[test]
fn ripple_insert_shifts_all_coupled_domains() {
    let mut snap = base_snapshot();
    let policy = RippleCouplingPolicy::default_all_coupled(960);
    let cmd = RippleEditCommand {
        anchor_tick: 3_840,
        delta_ticks: 3_840,
        direction: RippleDirection::Insert,
        delete_window_end: None,
    };

    let plan = match compute_ripple_plan(&snap, &policy, &cmd) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(plan.moved_count(), 5);
    assert_eq!(plan.skipped_count(), 0);
    assert!(!plan.has_collision);

    let applied = apply_ripple_plan(&mut snap, &plan, 1, "插入一整小节".to_string());
    assert!(applied.is_ok());
    assert_eq!(snap.markers.get(&MarkerId(1)).map(|m| m.tick), Some(0));
    assert_eq!(snap.markers.get(&MarkerId(2)).map(|m| m.tick), Some(7_680));
    assert_eq!(
        snap.tempos.get(&TempoPointId(2)).map(|t| t.tick),
        Some(7_680)
    );
    assert_eq!(
        snap.signatures.get(&SignaturePointId(2)).map(|s| s.tick),
        Some(7_680)
    );
    assert_eq!(
        snap.automations.get(&AutomationPointId(2)).map(|a| a.tick),
        Some(7_680)
    );
    assert_eq!(
        snap.automations.get(&AutomationPointId(3)).map(|a| a.tick),
        Some(7_680)
    );
}

#[test]
fn ripple_respects_single_track_and_locked_tracks() {
    let snap = base_snapshot();
    let mut policy = RippleCouplingPolicy::default_all_coupled(960);
    policy.scope = RippleScope::SingleTrack(TrackId(1));
    policy.couple_markers = false;
    policy.couple_tempo = false;
    policy.couple_signatures = false;

    let cmd = RippleEditCommand {
        anchor_tick: 3_840,
        delta_ticks: 960,
        direction: RippleDirection::Insert,
        delete_window_end: None,
    };

    let plan = match compute_ripple_plan(&snap, &policy, &cmd) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(plan.moved_count(), 1);
    assert_eq!(plan.skipped_count(), 1);
    assert_eq!(plan.displacements[0].entity_id, 2);

    let mut locked_policy = RippleCouplingPolicy::default_all_coupled(960);
    locked_policy.locked_tracks.insert(TrackId(2));
    locked_policy.couple_markers = false;
    locked_policy.couple_tempo = false;
    locked_policy.couple_signatures = false;
    let locked_plan = match compute_ripple_plan(&snap, &locked_policy, &cmd) {
        Ok(plan) => plan,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };
    assert_eq!(locked_plan.moved_count(), 1);
    assert_eq!(locked_plan.skipped_count(), 1);
}

#[test]
fn pinned_and_block_lock_modes_behave_deterministically() {
    let mut snap = base_snapshot();
    if let Some(marker) = snap.markers.get_mut(&MarkerId(2)) {
        marker.lock_mode = LockMode::PinnedAbsolute;
    }
    if let Some(tempo) = snap.tempos.get_mut(&TempoPointId(2)) {
        tempo.lock_mode = LockMode::PinnedBarBeat;
    }
    if let Some(sig) = snap.signatures.get_mut(&SignaturePointId(2)) {
        sig.lock_mode = LockMode::BlockRipple;
    }

    let mut policy = RippleCouplingPolicy::default_all_coupled(960);
    policy.boundary_policy = CrossBoundaryPolicy::Reject;
    let cmd = RippleEditCommand {
        anchor_tick: 3_840,
        delta_ticks: 3_840,
        direction: RippleDirection::Insert,
        delete_window_end: None,
    };

    let err = compute_ripple_plan(&snap, &policy, &cmd);
    assert_eq!(
        err,
        Err(RippleLockError::BlockedByLockedAnchor {
            domain: AnchorDomain::TimeSignature,
            entity_id: 2,
            tick: 3_840,
        })
    );

    policy.boundary_policy = CrossBoundaryPolicy::SkipLocked;
    let plan = match compute_ripple_plan(&snap, &policy, &cmd) {
        Ok(plan) => plan,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(plan.moved_count(), 2);
    assert_eq!(plan.skipped_count(), 3);
}

#[test]
fn bar_alignment_enforcement_and_warning_modes() {
    let snap = base_snapshot();
    let mut policy = RippleCouplingPolicy::default_all_coupled(960);
    policy.enforce_bar_aligned_signature = true;
    let cmd = RippleEditCommand {
        anchor_tick: 3_840,
        delta_ticks: 960,
        direction: RippleDirection::Insert,
        delete_window_end: None,
    };

    let err = compute_ripple_plan(&snap, &policy, &cmd);
    assert_eq!(
        err,
        Err(RippleLockError::SignatureBarAlignmentBroken {
            signature_id: SignaturePointId(2),
            tick: 4_800,
        })
    );

    policy.enforce_bar_aligned_signature = false;
    let plan = match compute_ripple_plan(&snap, &policy, &cmd) {
        Ok(plan) => plan,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert_eq!(plan.bar_alignment_warnings.len(), 1);
}

#[test]
fn delete_window_rejects_locked_anchor_collision() {
    let mut snap = base_snapshot();
    if let Some(marker) = snap.markers.get_mut(&MarkerId(2)) {
        marker.lock_mode = LockMode::PinnedAbsolute;
    }
    let policy = RippleCouplingPolicy::default_all_coupled(960);
    let cmd = RippleEditCommand {
        anchor_tick: 1_920,
        delta_ticks: -1_920,
        direction: RippleDirection::Delete,
        delete_window_end: Some(4_800),
    };
    let err = compute_ripple_plan(&snap, &policy, &cmd);
    assert_eq!(
        err,
        Err(RippleLockError::DeleteWindowHitsLockedAnchor {
            domain: AnchorDomain::Marker,
            entity_id: 2,
            tick: 3_840,
        })
    );
}

#[test]
fn undo_redo_roundtrip_restores_exact_digest() {
    let initial = base_snapshot();
    let initial_digest = snapshot_digest_fnv1a64(&initial);
    let mut ledger = RippleLockLedger::new(initial, 16);
    let mut policy = RippleCouplingPolicy::default_all_coupled(960);
    policy.track_groups.insert(TrackId(1), EditGroupId(7));
    policy.track_groups.insert(TrackId(2), EditGroupId(7));
    policy.scope = RippleScope::LockedGroup(EditGroupId(7));

    for _ in 0..5 {
        let res = ledger.apply_edit(
            &policy,
            &RippleEditCommand {
                anchor_tick: 3_840,
                delta_ticks: 3_840,
                direction: RippleDirection::Insert,
                delete_window_end: None,
            },
            "波纹延展一小节".to_string(),
        );
        assert!(res.is_ok());
    }
    let peak_digest = snapshot_digest_fnv1a64(ledger.snapshot());
    assert_ne!(peak_digest, initial_digest);
    assert_eq!(ledger.undo_depth(), 5);

    for _ in 0..5 {
        assert!(ledger.undo().is_ok());
    }
    assert_eq!(snapshot_digest_fnv1a64(ledger.snapshot()), initial_digest);
    assert_eq!(ledger.undo(), Err(RippleLockError::NothingToUndo));
    assert_eq!(ledger.redo_depth(), 5);

    for _ in 0..5 {
        assert!(ledger.redo().is_ok());
    }
    assert_eq!(snapshot_digest_fnv1a64(ledger.snapshot()), peak_digest);
    assert_eq!(ledger.redo(), Err(RippleLockError::NothingToRedo));
}

#[test]
fn validation_and_revision_conflict_guards() {
    let mut snap = base_snapshot();
    let policy = RippleCouplingPolicy::default_all_coupled(960);
    assert!(validate_snapshot(&snap, &policy).is_ok());

    let bad_cmd = RippleEditCommand {
        anchor_tick: 0,
        delta_ticks: 0,
        direction: RippleDirection::Move,
        delete_window_end: None,
    };
    assert_eq!(
        compute_ripple_plan(&snap, &policy, &bad_cmd),
        Err(RippleLockError::ZeroDeltaNotAllowed)
    );

    let mismatch_cmd = RippleEditCommand {
        anchor_tick: 0,
        delta_ticks: -960,
        direction: RippleDirection::Insert,
        delete_window_end: None,
    };
    assert_eq!(
        compute_ripple_plan(&snap, &policy, &mismatch_cmd),
        Err(RippleLockError::DirectionDeltaMismatch)
    );

    let valid_cmd = RippleEditCommand {
        anchor_tick: 3_840,
        delta_ticks: 3_840,
        direction: RippleDirection::Insert,
        delete_window_end: None,
    };
    let plan = match compute_ripple_plan(&snap, &policy, &valid_cmd) {
        Ok(p) => p,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    snap.revision = 9;
    assert_eq!(
        apply_ripple_plan(&mut snap, &plan, 1, "冲突测试".to_string()),
        Err(RippleLockError::RevisionConflict {
            expected: 0,
            actual: 9,
        })
    );

    snap.revision = 0;
    let entry = match apply_ripple_plan(&mut snap, &plan, 1, "正常提交".to_string()) {
        Ok(e) => e,
        Err(e) => {
            assert_eq!(e.to_string(), "");
            return;
        }
    };
    assert!(undo_ripple_entry(&mut snap, &entry).is_ok());
    assert!(redo_ripple_entry(&mut snap, &entry).is_ok());
}

#[test]
fn zh_labels_and_error_display_are_non_empty() {
    assert_eq!(domain_label_zh(AnchorDomain::Marker), "标记锚点");
    assert_eq!(domain_label_zh(AnchorDomain::TempoPoint), "速度锚点");
    assert_eq!(domain_label_zh(AnchorDomain::TimeSignature), "拍号锚点");
    assert_eq!(domain_label_zh(AnchorDomain::AutomationPoint), "自动化锚点");
    assert_eq!(lock_mode_label_zh(LockMode::FollowRipple), "跟随波纹");
    assert_eq!(lock_mode_label_zh(LockMode::PinnedAbsolute), "绝对时间锁定");
    assert_eq!(lock_mode_label_zh(LockMode::PinnedBarBeat), "小节拍位锁定");
    assert_eq!(lock_mode_label_zh(LockMode::BlockRipple), "阻断波纹");
    assert_eq!(
        scope_label_zh(RippleScope::SingleTrack(TrackId(1))),
        "单轨波纹"
    );
    assert_eq!(
        scope_label_zh(RippleScope::LockedGroup(EditGroupId(1))),
        "锁定编辑组波纹"
    );
    assert_eq!(
        scope_label_zh(RippleScope::AllUnlockedTracks),
        "全部未锁定轨道波纹"
    );

    let err = RippleLockError::InvalidTimeSignature {
        numerator: 5,
        denominator: 3,
    };
    assert!(err.to_string().contains("无效的拍号"));
}
