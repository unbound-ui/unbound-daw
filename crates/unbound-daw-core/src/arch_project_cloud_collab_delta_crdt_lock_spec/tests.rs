use super::{
    CausalityOrder, CollabProjectReplica, CollabSpecError, ConflictKind, ConflictResolution,
    DeltaBatch, DeltaOpKind, EntityKey, FieldValue, LockAcquireRequest, LockFencingToken,
    LockManager, LockMode, LockPolicy, LockWaitGraph, MergePolicy, PeerId, SessionId, VectorClock,
};

fn unlocked_policy() -> LockPolicy {
    LockPolicy {
        require_fencing_token: false,
        ..LockPolicy::default()
    }
}

#[test]
fn vector_clock_causality_and_merge_semantics() -> Result<(), CollabSpecError> {
    let p1 = PeerId::new(1)?;
    let p2 = PeerId::new(2)?;
    let mut c1 = VectorClock::new();
    let mut c2 = VectorClock::new();

    assert_eq!(c1.compare_causality(&c2), CausalityOrder::Equal);
    assert_eq!(c1.increment(p1)?, 1);
    assert_eq!(c1.compare_causality(&c2), CausalityOrder::HappensAfter);
    assert_eq!(c2.compare_causality(&c1), CausalityOrder::HappensBefore);

    assert_eq!(c2.increment(p2)?, 1);
    assert!(c1.is_concurrent_with(&c2));
    assert_eq!(c1.compare_causality(&c2), CausalityOrder::Concurrent);

    c1.merge(&c2);
    assert!(c1.dominates(&c2));
    assert_eq!(c1.get(p1), 1);
    assert_eq!(c1.get(p2), 1);
    Ok(())
}

#[test]
fn hierarchical_lock_conflict_and_recording_preemption() -> Result<(), CollabSpecError> {
    let mut mgr = LockManager::new(LockPolicy::default())?;
    let p1 = PeerId::new(10)?;
    let p2 = PeerId::new(20)?;
    let track = EntityKey::Track(1);
    let clip = EntityKey::Clip {
        track_id: 1,
        clip_id: 101,
    };

    let clip_lease = mgr.acquire(
        LockAcquireRequest {
            target: clip,
            holder: p1,
            mode: LockMode::ExclusiveWrite,
            ttl_ms: Some(10_000),
            reason: String::from("裁剪主唱片段"),
        },
        1_000,
    )?;

    let err_res = mgr.acquire(
        LockAcquireRequest {
            target: track,
            holder: p2,
            mode: LockMode::ExclusiveWrite,
            ttl_ms: Some(10_000),
            reason: String::from("调整轨道路由"),
        },
        1_500,
    );
    assert!(matches!(err_res, Err(CollabSpecError::LockConflict { .. })));

    let rec_lease = mgr.acquire(
        LockAcquireRequest {
            target: track,
            holder: p2,
            mode: LockMode::RecordingExclusive,
            ttl_ms: Some(10_000),
            reason: String::from("开启实况录音"),
        },
        2_000,
    )?;
    assert!(rec_lease.fencing_token.raw() > clip_lease.fencing_token.raw());
    assert!(mgr.lease(clip_lease.lease_id).is_none());

    let stale_check =
        mgr.verify_write_authorization(p1, clip, Some(clip_lease.fencing_token), 2_500);
    assert!(matches!(
        stale_check,
        Err(CollabSpecError::StaleFencingToken { .. })
    ));
    mgr.verify_index_invariants()?;
    Ok(())
}

#[test]
fn lock_renewal_expiry_and_stale_steal_grace() -> Result<(), CollabSpecError> {
    let policy = LockPolicy {
        min_ttl_ms: 1_000,
        default_ttl_ms: 5_000,
        max_ttl_ms: 20_000,
        max_leases_per_peer: 4,
        max_renewals: 1,
        steal_grace_ms: 2_000,
        allow_recording_preempt: false,
        require_fencing_token: true,
    };
    let mut mgr = LockManager::new(policy)?;
    let p1 = PeerId::new(1)?;
    let p2 = PeerId::new(2)?;
    let bus = EntityKey::RoutingBus(3);

    let l1 = mgr.acquire(
        LockAcquireRequest {
            target: bus,
            holder: p1,
            mode: LockMode::ExclusiveWrite,
            ttl_ms: Some(5_000),
            reason: String::from("编辑母线压缩器"),
        },
        10_000,
    )?;
    let renewed = mgr.renew(l1.lease_id, p1, Some(5_000), 12_000)?;
    assert_eq!(renewed.renew_count, 1);
    assert_eq!(renewed.expires_ms, 17_000);

    let over_renew = mgr.renew(l1.lease_id, p1, Some(5_000), 13_000);
    assert!(matches!(
        over_renew,
        Err(CollabSpecError::RenewLimitExceeded { .. })
    ));

    let early_steal = mgr.force_steal_stale(
        bus,
        p2,
        LockMode::ExclusiveWrite,
        18_000,
        String::from("提前接管"),
    );
    assert!(matches!(
        early_steal,
        Err(CollabSpecError::StealGraceNotElapsed { .. })
    ));

    let stolen = mgr.force_steal_stale(
        bus,
        p2,
        LockMode::ExclusiveWrite,
        19_000,
        String::from("超时接管母线"),
    )?;
    assert_eq!(stolen.holder, p2);
    assert!(stolen.fencing_token.raw() > l1.fencing_token.raw());
    Ok(())
}

#[test]
fn deadlock_wait_graph_detects_cycles() -> Result<(), CollabSpecError> {
    let mut wg = LockWaitGraph::new();
    let p1 = PeerId::new(1)?;
    let p2 = PeerId::new(2)?;
    let p3 = PeerId::new(3)?;

    wg.add_wait(p1, p2)?;
    wg.add_wait(p2, p3)?;
    let cycle = wg.add_wait(p3, p1);
    assert!(matches!(
        cycle,
        Err(CollabSpecError::DeadlockDetected { .. })
    ));

    wg.clear_holder(p3);
    wg.add_wait(p3, p1)?;
    assert_eq!(wg.waiting_count(), 2);
    Ok(())
}

#[test]
fn strong_eventual_convergence_across_orderings() -> Result<(), CollabSpecError> {
    let sid = SessionId::new(77)?;
    let p1 = PeerId::new(1)?;
    let p2 = PeerId::new(2)?;

    let mut r1 =
        CollabProjectReplica::new(sid, p1, unlocked_policy(), MergePolicy::LwwDeterministic)?;
    let mut r2 =
        CollabProjectReplica::new(sid, p2, unlocked_policy(), MergePolicy::LwwDeterministic)?;

    let track = EntityKey::Track(5);
    let _ = r1.submit_local_op(
        DeltaOpKind::SetField {
            entity: track,
            field: String::from("name"),
            value: FieldValue::Text(String::from("主唱轨")),
        },
        None,
        1_000,
    )?;
    let _ = r1.submit_local_op(
        DeltaOpKind::AdjustNumericDelta {
            entity: track,
            field: String::from("gain_db"),
            delta_micros: -1_500_000,
        },
        None,
        1_100,
    )?;
    let _ = r1.submit_local_op(
        DeltaOpKind::AddTag {
            entity: track,
            tag: String::from("精选"),
        },
        None,
        1_200,
    )?;

    let _ = r2.submit_local_op(
        DeltaOpKind::SetField {
            entity: track,
            field: String::from("name"),
            value: FieldValue::Text(String::from("领唱主轨")),
        },
        None,
        1_050,
    )?;
    let _ = r2.submit_local_op(
        DeltaOpKind::AdjustNumericDelta {
            entity: track,
            field: String::from("gain_db"),
            delta_micros: 500_000,
        },
        None,
        1_150,
    )?;

    let b1_to_2 = r1.export_delta_since(r2.clock(), 1)?;
    let b2_to_1 = r2.export_delta_since(r1.clock(), 2)?;

    let out_2 = r2.apply_remote_batch(&b1_to_2, 2_000)?;
    let out_1 = r1.apply_remote_batch(&b2_to_1, 2_000)?;

    assert_eq!(out_1.state_digest_fnv64, out_2.state_digest_fnv64);
    assert_eq!(r1.state_digest_fnv64(), r2.state_digest_fnv64());
    assert_eq!(r1.numeric_delta_total(track, "gain_db"), -1_000_000);
    assert_eq!(r2.numeric_delta_total(track, "gain_db"), -1_000_000);
    assert!(r2.has_tag(track, "精选"));
    assert_eq!(
        r1.get_field(track, "name"),
        Some(&FieldValue::Text(String::from("领唱主轨")))
    );
    assert_eq!(r1.get_field(track, "name"), r2.get_field(track, "name"));

    let dup_out = r2.apply_remote_batch(&b1_to_2, 2_100)?;
    assert_eq!(dup_out.applied_ops, 0);
    assert_eq!(dup_out.deduplicated_ops, b1_to_2.ops.len());
    Ok(())
}

#[test]
fn causal_buffering_and_out_of_order_drain() -> Result<(), CollabSpecError> {
    let sid = SessionId::new(88)?;
    let p1 = PeerId::new(1)?;
    let p2 = PeerId::new(2)?;

    let mut producer =
        CollabProjectReplica::new(sid, p1, unlocked_policy(), MergePolicy::LwwDeterministic)?;
    let mut consumer =
        CollabProjectReplica::new(sid, p2, unlocked_policy(), MergePolicy::LwwDeterministic)?;

    let marker = EntityKey::Marker(9);
    let op1 = producer.submit_local_op(
        DeltaOpKind::SetField {
            entity: marker,
            field: String::from("label"),
            value: FieldValue::Text(String::from("前奏")),
        },
        None,
        1_000,
    )?;
    let op2 = producer.submit_local_op(
        DeltaOpKind::SetField {
            entity: marker,
            field: String::from("label"),
            value: FieldValue::Text(String::from("副歌")),
        },
        None,
        1_200,
    )?;

    let batch_second = DeltaBatch::build(10, p1, VectorClock::new(), vec![op2])?;
    let out_buffered = consumer.apply_remote_batch(&batch_second, 2_000)?;
    assert_eq!(out_buffered.applied_ops, 0);
    assert_eq!(out_buffered.buffered_causal_ops, 1);
    assert_eq!(consumer.buffered_op_count(), 1);
    assert_eq!(consumer.get_field(marker, "label"), None);

    let batch_first = DeltaBatch::build(11, p1, VectorClock::new(), vec![op1])?;
    let out_drained = consumer.apply_remote_batch(&batch_first, 2_100)?;
    assert_eq!(out_drained.applied_ops, 2);
    assert_eq!(consumer.buffered_op_count(), 0);
    assert_eq!(
        consumer.get_field(marker, "label"),
        Some(&FieldValue::Text(String::from("副歌")))
    );
    Ok(())
}

#[test]
fn clip_overlap_fork_policy_and_or_set_tag_removal() -> Result<(), CollabSpecError> {
    let sid = SessionId::new(99)?;
    let p1 = PeerId::new(1)?;
    let p2 = PeerId::new(2)?;

    let mut r1 =
        CollabProjectReplica::new(sid, p1, unlocked_policy(), MergePolicy::KeepBothAsTakeFork)?;
    let mut r2 =
        CollabProjectReplica::new(sid, p2, unlocked_policy(), MergePolicy::KeepBothAsTakeFork)?;

    let _ = r1.submit_local_op(
        DeltaOpKind::MoveClipRange {
            track_id: 2,
            clip_id: 10,
            start_tick: 960,
            duration_ticks: 1920,
        },
        None,
        1_000,
    )?;
    let _ = r2.submit_local_op(
        DeltaOpKind::MoveClipRange {
            track_id: 2,
            clip_id: 11,
            start_tick: 1920,
            duration_ticks: 1920,
        },
        None,
        1_050,
    )?;

    let b2 = r2.export_delta_since(r1.clock(), 30)?;
    let outcome = r1.apply_remote_batch(&b2, 1_500)?;
    assert_eq!(outcome.conflicts.len(), 1);
    assert_eq!(outcome.conflicts[0].kind, ConflictKind::ClipTimeOverlap);
    assert_eq!(
        outcome.conflicts[0].resolution,
        ConflictResolution::ForkedTakeCopy
    );
    assert_eq!(r1.take_forks_for(2, 11).len(), 1);

    let track = EntityKey::Track(2);
    let _ = r1.submit_local_op(
        DeltaOpKind::AddTag {
            entity: track,
            tag: String::from("待混音"),
        },
        None,
        2_000,
    )?;
    assert!(r1.has_tag(track, "待混音"));
    let observed = r1.observed_tag_ops(track, "待混音");
    let _ = r1.submit_local_op(
        DeltaOpKind::RemoveTag {
            entity: track,
            tag: String::from("待混音"),
            observed_ops: observed,
        },
        None,
        2_100,
    )?;
    assert!(!r1.has_tag(track, "待混音"));
    Ok(())
}

#[test]
fn fencing_token_enforcement_batch_tamper_and_manifest_integrity() -> Result<(), CollabSpecError> {
    let sid = SessionId::new(108)?;
    let p1 = PeerId::new(1)?;
    let p2 = PeerId::new(2)?;
    let track = EntityKey::Track(7);

    let mut r1 = CollabProjectReplica::new(
        sid,
        p1,
        LockPolicy::default(),
        MergePolicy::PreferHigherPriorityPeer,
    )?;
    r1.set_peer_priority(p1, 100)?;
    r1.set_peer_priority(p2, 50)?;

    let missing_tok = r1.submit_local_op(
        DeltaOpKind::SetField {
            entity: track,
            field: String::from("color"),
            value: FieldValue::Int(3),
        },
        None,
        1_000,
    );
    assert!(matches!(
        missing_tok,
        Err(CollabSpecError::MissingFencingToken { .. })
    ));

    let lease = r1.lock_manager_mut().acquire(
        LockAcquireRequest {
            target: track,
            holder: p1,
            mode: LockMode::ExclusiveWrite,
            ttl_ms: Some(15_000),
            reason: String::from("锁定轨道颜色配置"),
        },
        1_000,
    )?;
    let op = r1.submit_local_op(
        DeltaOpKind::SetField {
            entity: track,
            field: String::from("color"),
            value: FieldValue::Int(3),
        },
        Some(lease.fencing_token),
        1_100,
    )?;
    assert_eq!(op.fencing_token, Some(LockFencingToken(1)));

    let mut batch = r1.export_delta_since(&VectorClock::new(), 55)?;
    batch.checksum_fnv64 ^= 0x1;
    let tamper_err = r1.apply_remote_batch(&batch, 1_200);
    assert!(matches!(
        tamper_err,
        Err(CollabSpecError::BatchChecksumMismatch { .. })
    ));

    let report = r1.verify_invariants()?;
    assert_eq!(report.active_leases, 1);
    assert_eq!(report.applied_op_count, 1);

    let mut manifest = r1.export_manifest(1_300);
    manifest.verify_integrity()?;
    manifest.applied_op_count += 1;
    assert!(matches!(
        manifest.verify_integrity(),
        Err(CollabSpecError::ManifestIntegrityMismatch { .. })
    ));

    let msg = format!("{}", CollabSpecError::InvalidPeerId);
    assert!(msg.contains("协作者节点标识无效"));
    Ok(())
}
