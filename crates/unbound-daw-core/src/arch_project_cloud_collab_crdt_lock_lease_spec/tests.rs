use super::*;

fn sample_op(
    peer: u64,
    seq: u64,
    wall: u64,
    role: CollaboratorRole,
    tok: Option<u64>,
    kind: CrdtOpKind,
) -> CrdtOpEnvelope {
    CrdtOpEnvelope {
        op_id: OpId(PeerId(peer), seq),
        hlc: HybridClock::new(wall, 0, PeerId(peer)),
        author_role: role,
        fencing_token: tok.map(FencingToken),
        dependencies: VersionVector::new(),
        kind,
    }
}

fn clip_op(p: u64, s: u64, w: u64, t: u64, c: u64, st: u64, d: u64, h: u64) -> CrdtOpEnvelope {
    let k = CrdtOpKind::UpsertClip {
        track_id: TrackId(t),
        clip_id: ClipId(c),
        start_tick: st,
        duration_ticks: d,
        gain_millidb: 0,
        asset_hash: h,
    };
    sample_op(p, s, w, CollaboratorRole::Editor, None, k)
}

fn mixer_op(
    p: u64,
    s: u64,
    w: u64,
    r: CollaboratorRole,
    tk: Option<u64>,
    t: u64,
    pm: MixerParam,
) -> CrdtOpEnvelope {
    sample_op(
        p,
        s,
        w,
        r,
        tk,
        CrdtOpKind::SetTrackMixer {
            track_id: TrackId(t),
            param: pm,
        },
    )
}

#[test]
fn hybrid_clock_monotonic_and_drift_guard() -> Result<(), CollabSpecError> {
    let base = HybridClock::new(10_000, 0, PeerId(1));
    let t1 = base.tick_local(10_000)?;
    let t2 = t1.tick_local(10_500)?;
    assert_eq!((t1.logical, t2.wall_ms, t2.logical), (1, 10_500, 0));
    assert!(t2 > t1);

    let m = t2.merge_remote(HybridClock::new(12_000, 3, PeerId(2)), 10_600, 5_000)?;
    assert_eq!((m.wall_ms, m.logical, m.peer_id), (12_000, 4, PeerId(1)));

    let err = t2.merge_remote(HybridClock::new(20_000, 0, PeerId(3)), 10_600, 5_000);
    assert!(matches!(err, Err(CollabSpecError::ClockError(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("漂移超限"));
    }
    Ok(())
}

#[test]
fn version_vector_causal_relations_and_missing_ranges() {
    let (mut a, mut b) = (VersionVector::new(), VersionVector::new());
    assert_eq!(a.causal_relation(&b), CausalOrder::Equal);
    a.observe(PeerId(1), 3);
    a.observe(PeerId(2), 1);
    b.observe(PeerId(1), 3);
    b.observe(PeerId(2), 4);
    assert_eq!(a.causal_relation(&b), CausalOrder::Before);
    assert_eq!(b.causal_relation(&a), CausalOrder::After);

    a.observe(PeerId(3), 2);
    assert_eq!(a.causal_relation(&b), CausalOrder::Concurrent);
    assert_eq!(a.missing_for_target(&b).get(&PeerId(3)), Some(&(1, 2)));
    a.merge(&b);
    assert_eq!((a.seq_for(PeerId(2)), a.seq_for(PeerId(3))), (4, 2));
}

#[test]
fn lock_scope_hierarchy_conflict_matrix() {
    let (t1, t2, c1) = (TrackId(1), TrackId(2), ClipId(10));
    let clip = LockScope::ClipRegion {
        track_id: t1,
        clip_id: c1,
    };
    assert!(LockScope::TrackWhole(t1).conflicts_with(LockScope::TrackClips(t1)));
    assert!(LockScope::TrackWhole(t1).conflicts_with(LockScope::TrackMixerChain(t1)));
    assert!(LockScope::TrackWhole(t1).conflicts_with(LockScope::TrackAutomation(t1, 100)));
    assert!(LockScope::TrackClips(t1).conflicts_with(clip));
    assert!(!LockScope::TrackClips(t1).conflicts_with(LockScope::TrackMixerChain(t1)));
    assert!(!LockScope::TrackWhole(t1).conflicts_with(LockScope::TrackWhole(t2)));
    assert_eq!(LockScope::ProjectTransport.parent_track(), None);
    assert_eq!(LockScope::TrackMixerChain(t1).parent_track(), Some(t1));
}

#[test]
fn lease_acquire_renew_release_and_shared_intent() -> Result<(), CollabSpecError> {
    let mut mgr = LeaseManager::new(LeasePolicy::default())?;
    let (clips, mixer) = (
        LockScope::TrackClips(TrackId(1)),
        LockScope::TrackMixerChain(TrackId(1)),
    );
    let (sh, ex) = (LockMode::SharedIntent, LockMode::Exclusive);
    mgr.acquire_lease(
        PeerId(1),
        CollaboratorRole::Observer,
        SessionId(10),
        clips,
        sh,
        Some(10_000),
        1_000,
    )?;
    mgr.acquire_lease(
        PeerId(2),
        CollaboratorRole::Reviewer,
        SessionId(20),
        clips,
        sh,
        Some(10_000),
        1_000,
    )?;
    assert!(matches!(
        mgr.acquire_lease(
            PeerId(1),
            CollaboratorRole::Observer,
            SessionId(10),
            mixer,
            ex,
            None,
            1_500
        ),
        Err(CollabSpecError::PermissionDenied { .. })
    ));

    let l = mgr.acquire_lease(
        PeerId(3),
        CollaboratorRole::Editor,
        SessionId(30),
        mixer,
        ex,
        Some(15_000),
        2_000,
    )?;
    let r = mgr.renew_lease(l.lease_id, PeerId(3), SessionId(30), 10_000, Some(20_000))?;
    assert_eq!((r.renew_count, r.expires_at_ms), (1, 30_000));
    assert!(matches!(
        mgr.release_lease(l.lease_id, PeerId(3), SessionId(99), 12_000),
        Err(CollabSpecError::LeaseRejected(..))
    ));
    mgr.release_lease(l.lease_id, PeerId(3), SessionId(30), 12_000)?;
    assert_eq!(
        mgr.lease_by_id(l.lease_id).map(|x| x.state),
        Some(LeaseState::Released)
    );
    assert!(!mgr.audit_log().is_empty());
    Ok(())
}

#[test]
fn lease_preemption_and_fencing_token_protection() -> Result<(), CollabSpecError> {
    let pol = LeasePolicy {
        default_ttl_ms: 10_000,
        grace_window_ms: 4_000,
        max_renewals: 5,
        max_leases_per_peer: 4,
        ..LeasePolicy::default()
    };
    let mut mgr = LeaseManager::new(pol)?;
    let (ed_r, ow_r) = (CollaboratorRole::Editor, CollaboratorRole::Owner);
    let sc = LockScope::TrackWhole(TrackId(7));
    let ed = mgr.acquire_lease(
        PeerId(10),
        ed_r,
        SessionId(1),
        sc,
        LockMode::Exclusive,
        Some(10_000),
        1_000,
    )?;

    assert!(matches!(
        mgr.preempt_lease(ed.lease_id, PeerId(20), ow_r, SessionId(2), 2_500),
        Err(CollabSpecError::LeaseRejected(..))
    ));
    assert!(matches!(
        mgr.preempt_lease(ed.lease_id, PeerId(21), ed_r, SessionId(3), 5_000),
        Err(CollabSpecError::LeaseRejected(..))
    ));
    let ow = mgr.preempt_lease(ed.lease_id, PeerId(20), ow_r, SessionId(2), 5_000)?;
    assert!(ow.fencing_token > ed.fencing_token);
    assert_eq!(
        mgr.lease_by_id(ed.lease_id).map(|x| x.state),
        Some(LeaseState::Preempted)
    );

    let mut doc = CrdtDocumentState::new(1, MergePolicy::LwwHybridClock);
    let stale = mixer_op(
        10,
        1,
        5_500,
        ed_r,
        Some(ed.fencing_token.0),
        7,
        MixerParam::VolumeMillidb(-6_000),
    );
    assert!(matches!(
        doc.apply_operation(&stale, Some(&mgr)),
        Err(CollabSpecError::StaleFencingToken { .. })
    ));
    let fresh = mixer_op(
        20,
        1,
        5_600,
        ow_r,
        Some(ow.fencing_token.0),
        7,
        MixerParam::VolumeMillidb(-3_000),
    );
    assert_eq!(
        doc.apply_operation(&fresh, Some(&mgr))?,
        ApplyOutcome::Applied
    );
    assert!(mgr.sweep_expired(20_000).contains(&ow.lease_id));
    Ok(())
}

#[test]
fn crdt_strong_eventual_consistency_across_permutations() -> Result<(), CollabSpecError> {
    let (ed, pr) = (CollaboratorRole::Editor, CollaboratorRole::Producer);
    let tempo = |p, s, ms, r, bpm| {
        let k = CrdtOpKind::SetProjectTempo {
            bpm_millis: bpm,
            time_sig_num: 4,
            time_sig_den: 4,
        };
        sample_op(p, s, ms, r, None, k)
    };
    let plug = |p, s, ms, pid, rk| {
        let k = CrdtOpKind::ReorderPluginSlot {
            track_id: TrackId(1),
            plugin_id: pid,
            order_rank: rk,
        };
        sample_op(p, s, ms, ed, None, k)
    };
    let auto = CrdtOpKind::SetAutomationPoint {
        track_id: TrackId(1),
        lane_id: 1,
        tick: 960,
        value_ppm: Some(750_000),
    };
    let ops = vec![
        tempo(1, 1, 1_000, ed, 120_000),
        tempo(2, 1, 1_050, pr, 128_000),
        mixer_op(1, 2, 1_100, ed, None, 1, MixerParam::VolumeMillidb(-4_500)),
        mixer_op(3, 1, 1_100, ed, None, 1, MixerParam::PanPermyriad(3_500)),
        sample_op(2, 2, 1_200, pr, None, auto),
        plug(3, 2, 1_250, 42, 10),
        plug(1, 3, 1_260, 99, 10),
    ];

    let mut r1 = CrdtDocumentState::new(99, MergePolicy::LwwHybridClock);
    let mut r2 = CrdtDocumentState::new(99, MergePolicy::LwwHybridClock);
    let mut r3 = CrdtDocumentState::new(99, MergePolicy::LwwHybridClock);
    for op in &ops {
        r1.apply_operation(op, None)?;
    }
    for op in ops.iter().rev() {
        r2.apply_operation(op, None)?;
    }
    for idx in [3usize, 0, 6, 1, 5, 2, 4, 0, 3] {
        r3.apply_operation(&ops[idx], None)?;
    }

    let mut map = BTreeMap::new();
    map.insert(PeerId(1), &r1);
    map.insert(PeerId(2), &r2);
    map.insert(PeerId(3), &r3);
    assert!(verify_replica_convergence(&map));
    assert_eq!((r1.applied_op_count(), r3.applied_op_count()), (7, 7));
    assert_eq!(r1.tempo().map(|t| t.bpm_millis), Some(128_000));
    assert_eq!(r1.ordered_plugin_chain(TrackId(1)), vec![42, 99]);
    assert_eq!(r1.automation_point(TrackId(1), 1, 960), Some(750_000));
    let m = r1.track_mixer(TrackId(1));
    assert_eq!(
        m.and_then(|x| x.volume_millidb.as_ref().map(|v| v.value)),
        Some(-4_500)
    );
    assert_eq!(
        m.and_then(|x| x.pan_permyriad.as_ref().map(|v| v.value)),
        Some(3_500)
    );
    Ok(())
}

#[test]
fn clip_overlap_alternate_take_and_tombstone_protection() -> Result<(), CollabSpecError> {
    let mut doc = CrdtDocumentState::new(7, MergePolicy::PreserveBothAsAlternateTake);
    assert_eq!(
        doc.apply_operation(&clip_op(1, 1, 2_000, 5, 101, 0, 1_920, 0xAA01), None)?,
        ApplyOutcome::Applied
    );
    assert_eq!(
        doc.apply_operation(&clip_op(2, 1, 2_100, 5, 102, 960, 1_920, 0xBB02), None)?,
        ApplyOutcome::AppliedWithConflict
    );
    assert!(doc.active_clip(TrackId(5), ClipId(102)).is_some());
    assert!(
        doc.alternate_takes()
            .contains_key(&(TrackId(5), ClipId(101)))
    );

    let del_k = CrdtOpKind::DeleteClip {
        track_id: TrackId(5),
        clip_id: ClipId(102),
    };
    let del = sample_op(2, 2, 2_500, CollaboratorRole::Editor, None, del_k);
    assert_eq!(doc.apply_operation(&del, None)?, ApplyOutcome::Applied);
    assert_eq!(
        doc.apply_operation(&clip_op(1, 2, 2_400, 5, 102, 960, 1_920, 0xBB03), None)?,
        ApplyOutcome::SupersededByNewerState
    );
    assert!(doc.active_clip(TrackId(5), ClipId(102)).is_none());
    Ok(())
}

#[test]
fn offline_outbox_compaction_and_reconnect_convergence() -> Result<(), CollabSpecError> {
    let mut mgr = LeaseManager::new(LeasePolicy::default())?;
    let mut doc_a = CrdtDocumentState::new(42, MergePolicy::LwwHybridClock);
    let mut doc_b = CrdtDocumentState::new(42, MergePolicy::LwwHybridClock);
    let cfg = OfflineSyncConfig::default();
    let mut ca = SyncSessionCoordinator::new(PeerId(1), CollaboratorRole::Editor, 10_000, cfg)?;
    let mut cb = SyncSessionCoordinator::new(PeerId(2), CollaboratorRole::Producer, 10_000, cfg)?;

    let sc = LockScope::TrackMixerChain(TrackId(3));
    let la = mgr.acquire_lease(
        PeerId(1),
        CollaboratorRole::Editor,
        SessionId(1),
        sc,
        LockMode::Exclusive,
        None,
        10_000,
    )?;
    assert_eq!(ca.enter_offline(11_000, &mut mgr)?, vec![la.lease_id]);
    for (idx, vol) in [-12_000, -9_000, -6_000, -3_000].iter().enumerate() {
        let k = CrdtOpKind::SetTrackMixer {
            track_id: TrackId(3),
            param: MixerParam::VolumeMillidb(*vol),
        };
        ca.produce_local_op(&mut doc_a, k, None, 12_000 + (idx as u64) * 100, None)?;
    }
    assert_eq!(ca.outbox().len(), 4);

    let pan = CrdtOpKind::SetTrackMixer {
        track_id: TrackId(3),
        param: MixerParam::PanPermyriad(-2_500),
    };
    let (rop, _) = cb.produce_local_op(&mut doc_b, pan, None, 12_500, None)?;
    let delta = cb.build_delta_for(doc_a.version_vector(), doc_b.version_vector());
    assert_eq!((delta.len(), delta[0].op_id), (1, rop.op_id));

    let rep = ca.reconcile_reconnect(&mut doc_a, &mut doc_b, &delta, &mut mgr, 15_000)?;
    assert_eq!(
        (
            rep.final_phase,
            rep.remote_ops_applied,
            rep.local_ops_replayed
        ),
        (ConnectionPhase::OnlineSynced, 1, 1)
    );
    assert_eq!(ca.outbox().compacted_count(), 3);
    assert_eq!(doc_a.state_digest(), doc_b.state_digest());
    Ok(())
}

#[test]
fn offline_duration_overflow_degrades_and_recovers() -> Result<(), CollabSpecError> {
    let cfg = OfflineSyncConfig {
        max_pending_ops: 4,
        max_offline_duration_ms: 5_000,
        sync_batch_size: 2,
        max_clock_drift_ms: 5_000,
        base_retry_backoff_ms: 250,
        max_retry_backoff_ms: 2_000,
    };
    assert_eq!(
        (
            cfg.retry_backoff_ms(0),
            cfg.retry_backoff_ms(1),
            cfg.retry_backoff_ms(4)
        ),
        (250, 500, 2_000)
    );

    let mut mgr = LeaseManager::new(LeasePolicy::default())?;
    let mut da = CrdtDocumentState::new(8, MergePolicy::PriorityRoleThenClock);
    let mut db = CrdtDocumentState::new(8, MergePolicy::PriorityRoleThenClock);
    let mut c = SyncSessionCoordinator::new(PeerId(1), CollaboratorRole::Editor, 1_000, cfg)?;
    c.enter_offline(1_000, &mut mgr)?;

    assert!(matches!(
        c.reconcile_reconnect(&mut da, &mut db, &[], &mut mgr, 10_000),
        Err(CollabSpecError::OfflineLimitReached(_))
    ));
    assert_eq!(c.phase(), ConnectionPhase::DegradedReadOnly);
    let rk = CrdtOpKind::SetTrackMixer {
        track_id: TrackId(1),
        param: MixerParam::RoutingFlags {
            mute: true,
            solo: false,
        },
    };
    assert!(matches!(
        c.produce_local_op(&mut da, rk, None, 10_100, None),
        Err(CollabSpecError::SnapshotRequired(..))
    ));
    c.recover_from_snapshot(10_200)?;
    assert_eq!(c.phase(), ConnectionPhase::OnlineSynced);
    Ok(())
}

#[test]
fn validation_and_chinese_error_messages_are_strict() -> Result<(), CollabSpecError> {
    let e1 = LeaseManager::new(LeasePolicy {
        min_ttl_ms: 0,
        ..LeasePolicy::default()
    });
    assert!(matches!(e1, Err(CollabSpecError::InvalidConfig(..))));
    if let Err(err) = e1 {
        assert!(err.to_string().contains("租约时长"));
    }
    let bad_cfg = OfflineSyncConfig {
        sync_batch_size: 0,
        ..OfflineSyncConfig::default()
    };
    assert!(matches!(
        bad_cfg.validate(),
        Err(CollabSpecError::InvalidConfig(..))
    ));

    let mut doc = CrdtDocumentState::new(3, MergePolicy::LwwHybridClock);
    let bad_bpm = CrdtOpKind::SetProjectTempo {
        bpm_millis: 5_000,
        time_sig_num: 4,
        time_sig_den: 4,
    };
    let err = doc.apply_operation(
        &sample_op(1, 1, 1_000, CollaboratorRole::Owner, None, bad_bpm),
        None,
    );
    assert!(matches!(err, Err(CollabSpecError::InvalidPayload(..))));
    if let Err(e) = err {
        assert!(e.to_string().contains("工程速度"));
    }

    let mut outbox = OfflineOutbox::new(1)?;
    let ok = mixer_op(
        1,
        2,
        1_000,
        CollaboratorRole::Owner,
        None,
        1,
        MixerParam::PanPermyriad(0),
    );
    outbox.enqueue(ok.clone())?;
    assert!(matches!(
        outbox.enqueue(ok),
        Err(CollabSpecError::OfflineLimitReached(_))
    ));
    Ok(())
}
