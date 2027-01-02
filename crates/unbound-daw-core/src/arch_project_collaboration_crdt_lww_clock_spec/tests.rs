use super::{
    CollabError, CollabValue, ConflictResolutionKind, FieldPath, HybridLogicalClock, MergePolicy,
    PeerId, ProjectCollabDocument, TieBreakPolicy, VectorClock,
};

fn must_peer(raw: &str) -> PeerId {
    match PeerId::new(raw) {
        Ok(peer) => peer,
        Err(err) => {
            assert!(false, "创建节点失败：{}", err);
            loop {}
        }
    }
}

fn must_path(raw: &str) -> FieldPath {
    match FieldPath::new(raw) {
        Ok(path) => path,
        Err(err) => {
            assert!(false, "创建字段路径失败：{}", err);
            loop {}
        }
    }
}

fn must_doc(project: &str, peer: &str, policy: MergePolicy, now_ms: u64) -> ProjectCollabDocument {
    match ProjectCollabDocument::new(project, must_peer(peer), policy, now_ms) {
        Ok(doc) => doc,
        Err(err) => {
            assert!(false, "创建协作文档失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_hlc_monotonic_and_drift_guard() {
    let peer_a = must_peer("peer-a");
    let peer_b = must_peer("peer-b");
    let mut hlc = HybridLogicalClock::new(1_000, 0, peer_a);
    let t1 = hlc.tick_local(1_000, 5_000, true).ok();
    assert_eq!(
        t1.as_ref().map(|c| (c.physical_ms, c.logical)),
        Some((1_000, 1))
    );
    let t2 = hlc.tick_local(950, 5_000, true).ok();
    assert_eq!(
        t2.as_ref().map(|c| (c.physical_ms, c.logical)),
        Some((1_000, 2))
    );
    let remote_ok = HybridLogicalClock::new(1_200, 4, peer_b.clone());
    let t3 = hlc.receive_remote(&remote_ok, 1_000, 5_000, true).ok();
    assert_eq!(
        t3.as_ref().map(|c| (c.physical_ms, c.logical)),
        Some((1_200, 5))
    );
    let remote_drift = HybridLogicalClock::new(100_000, 0, peer_b);
    let err = hlc.receive_remote(&remote_drift, 1_000, 5_000, true);
    assert!(matches!(err, Err(CollabError::ClockDriftExceeded { .. })));
    if let Err(e) = err {
        assert!(e.message_zh().contains("逻辑时钟漂移超出上限"));
    }
}

#[test]
fn test_vector_clock_causal_relations() {
    let a = must_peer("alpha");
    let b = must_peer("beta");
    let mut v1 = VectorClock::new();
    let mut v2 = VectorClock::new();
    assert!(v1.increment(&a).is_ok());
    assert!(v2.increment(&b).is_ok());
    assert!(v1.is_concurrent_with(&v2));
    assert!(!v1.happens_before(&v2));
    v1.merge(&v2);
    assert!(v2.happens_before(&v1));
    assert!(v1.dominates(&v2));
    assert_ne!(v1.digest_fnv1a64(), v2.digest_fnv1a64());
}

#[test]
fn test_lww_merge_commutativity_associativity_idempotence() {
    let policy = MergePolicy::default();
    let mut a = must_doc("daw-proj-1", "peer-a", policy.clone(), 1_000);
    let mut b = must_doc("daw-proj-1", "peer-b", policy.clone(), 1_000);
    let mut c = must_doc("daw-proj-1", "peer-c", policy, 1_000);

    let vol = must_path("track/1/volume_db");
    let pan = must_path("track/1/pan");
    let bpm = must_path("transport/bpm");

    let m_a = a
        .set_field(vol.clone(), CollabValue::FixedMilli(-3000), 1_010)
        .ok();
    let m_b = b
        .set_field(vol.clone(), CollabValue::FixedMilli(-1500), 1_020)
        .ok();
    let _ = b.set_field(pan.clone(), CollabValue::FixedMilli(250), 1_025);
    let m_c = c
        .set_field(bpm.clone(), CollabValue::FixedMilli(128_000), 1_015)
        .ok();
    assert!(m_a.is_some() && m_b.is_some() && m_c.is_some());

    let mut left = a.clone();
    assert!(left.merge_snapshot(&b, 1_030).is_ok());
    assert!(left.merge_snapshot(&c, 1_030).is_ok());

    let mut right = c.clone();
    assert!(right.merge_snapshot(&b, 1_030).is_ok());
    assert!(right.merge_snapshot(&a, 1_030).is_ok());

    assert_eq!(left.state_digest(), right.state_digest());
    assert_eq!(
        left.get_live_value(&vol),
        Some(&CollabValue::FixedMilli(-1500))
    );
    assert_eq!(
        left.get_live_value(&pan),
        Some(&CollabValue::FixedMilli(250))
    );
    assert_eq!(
        left.get_live_value(&bpm),
        Some(&CollabValue::FixedMilli(128_000))
    );

    let replay_digest = left.state_digest();
    assert!(left.merge_snapshot(&b, 1_040).is_ok());
    assert_eq!(left.state_digest(), replay_digest);
}

#[test]
fn test_tombstone_delete_resurrect_and_gc() {
    let policy = MergePolicy {
        tombstone_retention_ms: 5_000,
        tie_break: TieBreakPolicy::TombstoneWins,
        ..MergePolicy::default()
    };
    let mut a = must_doc("daw-proj-2", "peer-a", policy.clone(), 2_000);
    let mut b = must_doc("daw-proj-2", "peer-b", policy, 2_000);
    let clip = must_path("track/2/clip/main");

    assert!(
        a.set_field(
            clip.clone(),
            CollabValue::EntityRef("asset-1".to_string()),
            2_010
        )
        .is_ok()
    );
    assert!(b.merge_snapshot(&a, 2_020).is_ok());
    assert!(b.delete_field(clip.clone(), 2_030).is_ok());
    assert!(a.merge_snapshot(&b, 2_040).is_ok());
    assert_eq!(a.get_live_value(&clip), None);
    assert!(a.tombstone_paths().contains(&clip));

    assert_eq!(a.gc_tombstones(3_000), 0);
    assert!(
        a.set_field(
            clip.clone(),
            CollabValue::EntityRef("asset-2".to_string()),
            2_500
        )
        .is_ok()
    );
    assert_eq!(
        a.get_live_value(&clip),
        Some(&CollabValue::EntityRef("asset-2".to_string()))
    );

    assert!(b.delete_field(clip.clone(), 2_600).is_ok());
    assert!(a.merge_snapshot(&b, 2_700).is_ok());
    assert_eq!(a.get_live_value(&clip), None);
    assert_eq!(a.gc_tombstones(9_000), 1);
    assert!(!a.tombstone_paths().contains(&clip));
}

#[test]
fn test_field_path_and_policy_validation() {
    assert!(FieldPath::new("").is_err());
    assert!(FieldPath::new("/leading").is_err());
    assert!(FieldPath::new("trailing/").is_err());
    let dup_sep = format!("a{0}{0}b", '/');
    assert!(FieldPath::new(&dup_sep).is_err());
    if let Err(err) = FieldPath::new(&dup_sep) {
        assert!(err.message_zh().contains("字段路径格式非法"));
    }

    assert!(PeerId::new("   ").is_err());
    assert!(ProjectCollabDocument::new("", must_peer("p1"), MergePolicy::default(), 0).is_err());

    let bad_policy = MergePolicy {
        max_operations_per_batch: 0,
        ..MergePolicy::default()
    };
    let err = ProjectCollabDocument::new("proj", must_peer("p1"), bad_policy, 0);
    assert!(matches!(err, Err(CollabError::InvalidPolicy(_))));

    let tiny_policy = MergePolicy {
        max_fields_per_project: 1,
        max_operations_per_batch: 1,
        ..MergePolicy::default()
    };
    let mut doc = must_doc("proj-tiny", "p1", tiny_policy, 100);
    assert!(
        doc.set_field(must_path("track/1/mute"), CollabValue::Bool(true), 101)
            .is_ok()
    );
    let overflow = doc.set_field(must_path("track/1/solo"), CollabValue::Bool(false), 102);
    assert!(matches!(
        overflow,
        Err(CollabError::FieldLimitExceeded { .. })
    ));
}

#[test]
fn test_project_id_mismatch_batch_and_audit() {
    let mut a = must_doc("proj-alpha", "peer-a", MergePolicy::default(), 5_000);
    let mut b = must_doc("proj-beta", "peer-b", MergePolicy::default(), 5_000);
    let p = must_path("mixer/master/gain");
    let m_beta = match b.set_field(p.clone(), CollabValue::Integer(0), 5_010) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "写入失败：{}", err);
            loop {}
        }
    };
    let mismatch = a.apply_remote_mutation(&m_beta, 5_020);
    assert!(matches!(
        mismatch,
        Err(CollabError::ProjectIdMismatch { .. })
    ));
    if let Err(err) = mismatch {
        assert!(err.message_zh().contains("工程标识不匹配"));
    }

    let mut peer2 = must_doc("proj-alpha", "peer-2", MergePolicy::default(), 5_000);
    let m1 = match peer2.set_field(p, CollabValue::FixedMilli(-600), 5_015) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "写入失败：{}", err);
            loop {}
        }
    };
    let dup = a.apply_remote_batch(&[m1.clone(), m1], 5_020);
    assert!(dup.is_ok());
    if let Ok(outcome) = dup {
        assert_eq!(outcome.applied_count, 1);
        assert_eq!(outcome.ignored_count, 1);
    }

    let report = a.audit();
    assert_eq!(report.live_fields, 1);
    assert_eq!(report.tombstone_fields, 0);
    assert!(report.summary_zh.contains("工程 proj-alpha 协作状态审计"));
    let _ = ConflictResolutionKind::DuplicateIgnored.label_zh();
}
