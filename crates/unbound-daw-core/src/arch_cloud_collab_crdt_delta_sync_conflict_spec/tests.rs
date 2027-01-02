use std::collections::BTreeSet;

use super::{
    ConflictStrategy, CrdtOperation, CrdtReplicaState, CrdtSyncError, DawDomain, DeltaPacket,
    DeltaSyncSpecConfig, EntityId, FieldKey, FieldValue, LogicalTimestamp, OpId, ReplicaId,
    SeqRange, VersionVector, compute_packet_checksum, verify_convergence,
};

fn sample_key(entity: u64, domain: DawDomain, field_id: u32) -> FieldKey {
    FieldKey {
        entity: EntityId(entity),
        domain,
        field_id,
    }
}

#[test]
fn version_vector_dominates_merge_and_diff() -> Result<(), CrdtSyncError> {
    let mut a = VersionVector::new();
    let mut b = VersionVector::new();
    a.observe(ReplicaId(1), 4)?;
    a.observe(ReplicaId(2), 1)?;
    b.observe(ReplicaId(1), 2)?;
    b.observe(ReplicaId(2), 5)?;

    assert!(!a.dominates(&b));
    assert!(!b.dominates(&a));

    let missing_for_a = a.diff_missing_ranges(&b);
    assert_eq!(
        missing_for_a,
        vec![SeqRange {
            replica: ReplicaId(2),
            start_inclusive: 2,
            end_inclusive: 5,
        }]
    );

    a.merge_from(&b);
    assert!(a.dominates(&b));
    assert_eq!(a.get(ReplicaId(1)), 4);
    assert_eq!(a.get(ReplicaId(2)), 5);
    assert_eq!(a.get(ReplicaId(9)), 0);
    Ok(())
}

#[test]
fn lww_tie_breaker_and_convergence_across_orderings() -> Result<(), CrdtSyncError> {
    let cfg = DeltaSyncSpecConfig::default_daw_spec();
    let mut r1 = CrdtReplicaState::new(ReplicaId(1), cfg.clone())?;
    let mut r2 = CrdtReplicaState::new(ReplicaId(2), cfg.clone())?;
    let key = sample_key(10, DawDomain::ClipTimeline, 1);

    let op1 = r1.local_write(key, FieldValue::Int(100), BTreeSet::new())?;
    let op2 = r2.local_write(key, FieldValue::Int(200), BTreeSet::new())?;
    assert_eq!(op1.ts.lamport, 1);
    assert_eq!(op2.ts.lamport, 1);

    let p1 = r1.build_delta_packet(&VersionVector::new(), &[op1.clone()])?;
    let p2 = r2.build_delta_packet(&VersionVector::new(), &[op2.clone()])?;

    let rep2 = r2.ingest_delta(&p1)?;
    let rep1 = r1.ingest_delta(&p2)?;

    assert_eq!(rep1.applied, 1);
    assert_eq!(rep1.resolved_conflicts, 1);
    assert_eq!(rep2.applied, 1);
    assert_eq!(rep2.resolved_conflicts, 1);
    assert_eq!(r1.read_value(&key), Some(&FieldValue::Int(200)));
    assert_eq!(r2.read_value(&key), Some(&FieldValue::Int(200)));

    let c1 = &r1.conflict_log()[0];
    assert_eq!(c1.strategy, ConflictStrategy::LastWriterWins);
    assert!(c1.tie_broken_by_replica);
    assert_eq!(c1.winner, op2.id);
    assert_eq!(c1.loser, op1.id);

    let conv = verify_convergence(&[&r1, &r2]);
    assert!(conv.converged);
    assert_eq!(conv.digest_set.len(), 1);
    assert!(conv.divergent_keys.is_empty());
    Ok(())
}

#[test]
fn causal_dependency_buffering_and_flush() -> Result<(), CrdtSyncError> {
    let cfg = DeltaSyncSpecConfig::default_daw_spec();
    let mut origin = CrdtReplicaState::new(ReplicaId(1), cfg.clone())?;
    let mut follower = CrdtReplicaState::new(ReplicaId(2), cfg)?;
    let track_key = sample_key(7, DawDomain::TrackGraph, 3);

    let op1 = origin.local_write(
        track_key,
        FieldValue::Text(String::from("主唱轨")),
        BTreeSet::new(),
    )?;
    let mut deps = BTreeSet::new();
    deps.insert(op1.id);
    let op2 = origin.local_write(
        track_key,
        FieldValue::Text(String::from("主唱轨-精修")),
        deps,
    )?;

    let packet_second_first = origin.build_delta_packet(&VersionVector::new(), &[op2])?;
    let first_ingest = follower.ingest_delta(&packet_second_first)?;
    assert_eq!(first_ingest.applied, 0);
    assert_eq!(first_ingest.buffered, 1);
    assert_eq!(follower.pending_count(), 1);
    assert_eq!(follower.read_value(&track_key), None);

    let packet_first = origin.build_delta_packet(&VersionVector::new(), &[op1])?;
    let second_ingest = follower.ingest_delta(&packet_first)?;
    assert_eq!(second_ingest.applied, 2);
    assert_eq!(follower.pending_count(), 0);
    assert_eq!(
        follower.read_value(&track_key),
        Some(&FieldValue::Text(String::from("主唱轨-精修")))
    );
    Ok(())
}

#[test]
fn additive_bias_merges_automation_micro_units() -> Result<(), CrdtSyncError> {
    let cfg = DeltaSyncSpecConfig::default_daw_spec();
    let mut r1 = CrdtReplicaState::new(ReplicaId(1), cfg.clone())?;
    let mut r2 = CrdtReplicaState::new(ReplicaId(2), cfg)?;
    let auto_key = sample_key(42, DawDomain::AutomationCurve, 9);

    let op1 = r1.local_write(auto_key, FieldValue::MicroUnits(1500), BTreeSet::new())?;
    let op2 = r2.local_write(auto_key, FieldValue::MicroUnits(-300), BTreeSet::new())?;

    let p1 = r1.build_delta_packet(&VersionVector::new(), &[op1])?;
    let p2 = r2.build_delta_packet(&VersionVector::new(), &[op2])?;
    r2.ingest_delta(&p1)?;
    r1.ingest_delta(&p2)?;

    assert_eq!(
        r1.read_value(&auto_key),
        Some(&FieldValue::MicroUnits(1200))
    );
    assert_eq!(
        r2.read_value(&auto_key),
        Some(&FieldValue::MicroUnits(1200))
    );
    assert!(verify_convergence(&[&r1, &r2]).converged);
    Ok(())
}

#[test]
fn duplicates_and_checksum_validation() -> Result<(), CrdtSyncError> {
    let cfg = DeltaSyncSpecConfig::default_daw_spec();
    let mut r1 = CrdtReplicaState::new(ReplicaId(1), cfg.clone())?;
    let mut r2 = CrdtReplicaState::new(ReplicaId(2), cfg)?;
    let meta_key = sample_key(1, DawDomain::ProjectMeta, 0);

    let op = r1.local_write(meta_key, FieldValue::Bool(true), BTreeSet::new())?;
    let packet = r1.build_delta_packet(&VersionVector::new(), &[op])?;

    let first = r2.ingest_delta(&packet)?;
    let dup = r2.ingest_delta(&packet)?;
    assert_eq!(first.applied, 1);
    assert_eq!(dup.applied, 0);
    assert_eq!(dup.duplicates, 1);

    let mut tampered = packet.clone();
    tampered.checksum = tampered.checksum.wrapping_add(1);
    let err = r2.ingest_delta(&tampered);
    assert!(matches!(err, Err(CrdtSyncError::ChecksumMismatch { .. })));
    Ok(())
}

#[test]
fn clock_skew_text_limit_and_chinese_errors() -> Result<(), CrdtSyncError> {
    let mut cfg = DeltaSyncSpecConfig::default_daw_spec();
    cfg.max_clock_skew_ahead = 5;
    cfg.max_text_bytes = 8;
    cfg.max_deps_per_op = 1;
    cfg.max_pending_buffer = 1;
    let mut r = CrdtReplicaState::new(ReplicaId(1), cfg)?;
    let key = sample_key(5, DawDomain::PluginState, 2);

    let too_long = r.local_write(
        key,
        FieldValue::Text(String::from("超过八个字节")),
        BTreeSet::new(),
    );
    assert!(matches!(too_long, Err(CrdtSyncError::TextTooLong { .. })));

    let skew_op = CrdtOperation {
        id: OpId {
            replica: ReplicaId(3),
            seq: 1,
        },
        ts: LogicalTimestamp {
            lamport: 99,
            replica: ReplicaId(3),
        },
        key,
        value: FieldValue::Removed,
        deps: BTreeSet::new(),
    };
    let base = VersionVector::new();
    let ops = vec![skew_op];
    let checksum = compute_packet_checksum(ReplicaId(3), &base, &ops);
    let pkt = DeltaPacket {
        origin: ReplicaId(3),
        base_vector: base,
        ops,
        checksum,
    };
    let err = r.ingest_delta(&pkt);
    match err {
        Err(e) => {
            assert!(matches!(e, CrdtSyncError::ClockSkewExceeded { .. }));
            assert!(e.to_string().contains("逻辑时钟超前过多"));
        }
        Ok(_) => return Err(CrdtSyncError::InvalidSequence),
    }

    let mut bad_cfg = DeltaSyncSpecConfig::default_daw_spec();
    bad_cfg.max_ops_per_packet = 0;
    match CrdtReplicaState::new(ReplicaId(1), bad_cfg) {
        Err(e) => assert!(e.to_string().contains("必须大于零")),
        Ok(_) => return Err(CrdtSyncError::InvalidSequence),
    }

    assert_eq!(r.replica_id(), ReplicaId(1));
    assert_eq!(r.clock(), 0);
    assert_eq!(r.version_vector().get(ReplicaId(1)), 0);
    Ok(())
}

#[test]
fn convergence_report_detects_divergence() -> Result<(), CrdtSyncError> {
    let cfg = DeltaSyncSpecConfig::default_daw_spec();
    let mut r1 = CrdtReplicaState::new(ReplicaId(1), cfg.clone())?;
    let mut r2 = CrdtReplicaState::new(ReplicaId(2), cfg)?;
    let key = sample_key(99, DawDomain::MixerRouting, 4);

    r1.local_write(key, FieldValue::Int(1), BTreeSet::new())?;
    r2.local_write(key, FieldValue::Int(2), BTreeSet::new())?;
    let report = verify_convergence(&[&r1, &r2]);
    assert!(!report.converged);
    assert!(report.divergent_keys.contains(&key));
    Ok(())
}
