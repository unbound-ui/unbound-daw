use super::{
    CollaborationLeaseCoordinator, FencingToken, IsolationReason, LeaseError, LeasePhase,
    LeasePolicy, LeaseScope,
};

fn build_coordinator() -> CollaborationLeaseCoordinator {
    let policy = LeasePolicy {
        min_ttl_ms: 1_000,
        default_ttl_ms: 10_000,
        max_ttl_ms: 30_000,
        grace_period_ms: 2_000,
        max_clock_skew_ms: 300,
        max_holder_id_len: 64,
        max_isolation_events: 16,
    };
    match CollaborationLeaseCoordinator::new(policy) {
        Ok(coordinator) => coordinator,
        Err(error) => {
            assert!(error.to_string().is_empty());
            loop {}
        }
    }
}

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let bad_min = LeasePolicy {
        min_ttl_ms: 0,
        ..LeasePolicy::default()
    };
    assert!(matches!(
        CollaborationLeaseCoordinator::new(bad_min),
        Err(LeaseError::InvalidPolicy { .. })
    ));

    let bad_max = LeasePolicy {
        min_ttl_ms: 5_000,
        max_ttl_ms: 4_000,
        ..LeasePolicy::default()
    };
    assert!(matches!(
        CollaborationLeaseCoordinator::new(bad_max),
        Err(LeaseError::InvalidPolicy { .. })
    ));

    let bad_default = LeasePolicy {
        min_ttl_ms: 2_000,
        default_ttl_ms: 1_000,
        max_ttl_ms: 8_000,
        ..LeasePolicy::default()
    };
    assert!(matches!(
        CollaborationLeaseCoordinator::new(bad_default),
        Err(LeaseError::InvalidPolicy { .. })
    ));
}

#[test]
fn fencing_token_increases_monotonically_across_scopes_and_releases() {
    let mut coord = build_coordinator();
    let track_one = coord.acquire_lease(LeaseScope::Track(1), "alice", 100, None);
    let track_one = match track_one {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };
    let track_two = coord.acquire_lease(LeaseScope::Track(2), "bob", 150, None);
    let track_two = match track_two {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };
    assert_eq!(track_one.token.value(), 1);
    assert_eq!(track_two.token.value(), 2);
    assert!(track_two.token.is_newer_than(track_one.token));

    assert!(
        coord
            .release_lease(LeaseScope::Track(1), "alice", track_one.token, 200)
            .is_ok()
    );
    assert!(coord.is_token_isolated(track_one.token));

    let reacquired = coord.acquire_lease(LeaseScope::Track(1), "carol", 250, None);
    let reacquired = match reacquired {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };
    assert_eq!(reacquired.token.value(), 3);
    assert!(reacquired.token.is_newer_than(track_two.token));
}

#[test]
fn project_and_track_exclusive_conflict_matrix() {
    let mut coord = build_coordinator();
    let track_lease = coord.acquire_lease(LeaseScope::Track(7), "alice", 1_000, None);
    assert!(track_lease.is_ok());

    let project_conflict = coord.acquire_lease(LeaseScope::Project, "bob", 1_100, None);
    assert!(matches!(
        project_conflict,
        Err(LeaseError::ScopeConflict {
            requested: LeaseScope::Project,
            existing: LeaseScope::Track(7),
            phase: LeasePhase::Active,
            ..
        })
    ));

    let other_track = coord.acquire_lease(LeaseScope::Track(8), "bob", 1_200, None);
    assert!(other_track.is_ok());

    let same_track = coord.acquire_lease(LeaseScope::Track(7), "carol", 1_300, None);
    assert!(matches!(same_track, Err(LeaseError::ScopeConflict { .. })));

    let duplicate_same_holder = coord.acquire_lease(LeaseScope::Track(7), "alice", 1_400, None);
    assert!(matches!(
        duplicate_same_holder,
        Err(LeaseError::DuplicateLease { .. })
    ));

    assert!(
        coord
            .release_lease(LeaseScope::Track(7), "alice", FencingToken(1), 1_500)
            .is_ok()
    );
    assert!(
        coord
            .release_lease(LeaseScope::Track(8), "bob", FencingToken(2), 1_600)
            .is_ok()
    );

    let project_lease = coord.acquire_lease(LeaseScope::Project, "dave", 1_700, None);
    assert!(project_lease.is_ok());
    let blocked_track = coord.acquire_lease(LeaseScope::Track(1), "erin", 1_800, None);
    assert!(matches!(
        blocked_track,
        Err(LeaseError::ScopeConflict {
            requested: LeaseScope::Track(1),
            existing: LeaseScope::Project,
            ..
        })
    ));
}

#[test]
fn heartbeat_renewal_extends_ttl_and_tracks_renew_count() {
    let mut coord = build_coordinator();
    let lease = match coord.acquire_lease(LeaseScope::Track(3), "alice", 1_000, Some(5_000)) {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };
    assert_eq!(lease.expires_at_ms, 6_000);
    assert_eq!(lease.quarantine_until_ms, 8_000);

    let receipt = match coord.renew_lease(
        LeaseScope::Track(3),
        "alice",
        lease.token,
        5_500,
        Some(8_000),
    ) {
        Ok(value) => value,
        Err(_) => return assert!(false),
    };
    assert_eq!(receipt.expires_at_ms, 13_500);
    assert_eq!(receipt.quarantine_until_ms, 15_500);
    assert_eq!(receipt.renew_count, 1);

    let permit = coord.validate_write(LeaseScope::Track(3), "alice", lease.token, 13_000);
    assert!(permit.is_ok());

    let bad_ttl = coord.renew_lease(
        LeaseScope::Track(3),
        "alice",
        lease.token,
        13_100,
        Some(500),
    );
    assert!(matches!(bad_ttl, Err(LeaseError::InvalidTtl { .. })));
}

#[test]
fn quarantine_window_blocks_takeover_and_writes_before_expiry() {
    let mut coord = build_coordinator();
    let lease = match coord.acquire_lease(LeaseScope::Project, "alice", 1_000, Some(4_000)) {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };

    let early_takeover = coord.takeover_lease(LeaseScope::Project, "bob", 4_999, None);
    assert!(matches!(
        early_takeover,
        Err(LeaseError::TakeoverNotEligible {
            phase: LeasePhase::Active,
            ..
        })
    ));

    let quarantined_write = coord.validate_write(LeaseScope::Project, "alice", lease.token, 5_500);
    assert!(matches!(
        quarantined_write,
        Err(LeaseError::LeaseInQuarantine { .. })
    ));

    let quarantined_heartbeat =
        coord.renew_lease(LeaseScope::Project, "alice", lease.token, 5_600, None);
    assert!(matches!(
        quarantined_heartbeat,
        Err(LeaseError::LeaseInQuarantine { .. })
    ));

    let blocked_takeover = coord.takeover_lease(LeaseScope::Project, "bob", 6_500, None);
    assert!(matches!(
        blocked_takeover,
        Err(LeaseError::TakeoverNotEligible {
            phase: LeasePhase::Quarantined,
            ..
        })
    ));
}

#[test]
fn expired_takeover_isolates_old_writer_and_rejects_stale_writes() {
    let mut coord = build_coordinator();
    let old_lease = match coord.acquire_lease(LeaseScope::Track(9), "alice", 1_000, Some(4_000)) {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };

    let takeover = match coord.takeover_lease(LeaseScope::Track(9), "bob", 7_000, Some(5_000)) {
        Ok(value) => value,
        Err(_) => return assert!(false),
    };
    assert_eq!(takeover.previous_holder_id, "alice");
    assert_eq!(takeover.previous_token, old_lease.token);
    assert!(takeover.new_lease.token.is_newer_than(old_lease.token));
    assert!(coord.is_token_isolated(old_lease.token));

    let stale_write = coord.validate_write(LeaseScope::Track(9), "alice", old_lease.token, 7_100);
    assert!(matches!(
        stale_write,
        Err(LeaseError::WriterIsolated { .. })
    ));

    let stale_heartbeat =
        coord.renew_lease(LeaseScope::Track(9), "alice", old_lease.token, 7_200, None);
    assert!(matches!(
        stale_heartbeat,
        Err(LeaseError::WriterIsolated { .. })
    ));

    let valid_write =
        coord.validate_write(LeaseScope::Track(9), "bob", takeover.new_lease.token, 7_300);
    assert!(valid_write.is_ok());

    let snapshot = coord.audit_snapshot(7_300);
    assert_eq!(snapshot.active_count, 1);
    assert_eq!(snapshot.isolated_token_count, 1);
    assert_eq!(snapshot.rejected_write_count, 1);
    assert!(
        coord
            .isolation_events()
            .iter()
            .any(|event| event.reason == IsolationReason::ExpiredTakeover)
    );
    assert!(
        coord
            .isolation_events()
            .iter()
            .any(|event| event.reason == IsolationReason::StaleWriteRejected)
    );
}

#[test]
fn clock_regression_and_holder_validation_are_enforced() {
    let mut coord = build_coordinator();
    assert!(matches!(
        coord.acquire_lease(LeaseScope::Track(1), "   ", 1_000, None),
        Err(LeaseError::InvalidHolderId { .. })
    ));

    let lease = match coord.acquire_lease(LeaseScope::Track(1), "alice", 10_000, None) {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };

    assert!(matches!(
        coord.validate_write(LeaseScope::Track(1), "alice", lease.token, 9_800),
        Ok(_)
    ));
    assert!(matches!(
        coord.validate_write(LeaseScope::Track(1), "alice", lease.token, 9_500),
        Err(LeaseError::ClockRegression { .. })
    ));
    assert!(matches!(
        coord.validate_write(LeaseScope::Track(1), "mallory", lease.token, 10_100),
        Err(LeaseError::HolderMismatch { .. })
    ));
}

#[test]
fn manual_quarantine_and_reap_expired_update_audit_state() {
    let mut coord = build_coordinator();
    let lease_a = match coord.acquire_lease(LeaseScope::Track(10), "alice", 1_000, Some(3_000)) {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };
    let _lease_b = match coord.acquire_lease(LeaseScope::Track(11), "bob", 1_000, Some(2_000)) {
        Ok(record) => record,
        Err(_) => return assert!(false),
    };

    let quarantined = match coord.quarantine_holder("alice", 2_000, "网络分区心跳抖动") {
        Ok(list) => list,
        Err(_) => return assert!(false),
    };
    assert_eq!(quarantined.len(), 1);
    assert!(coord.is_token_isolated(lease_a.token));
    assert!(matches!(
        coord.validate_write(LeaseScope::Track(10), "alice", lease_a.token, 2_100),
        Err(LeaseError::WriterIsolated { .. })
    ));

    let reaped = match coord.reap_expired(10_000) {
        Ok(list) => list,
        Err(_) => return assert!(false),
    };
    assert_eq!(reaped.len(), 2);
    assert!(coord.active_leases().is_empty());
    assert_eq!(
        coord.scope_floor_token(LeaseScope::Track(10)),
        Some(lease_a.token)
    );
}

#[test]
fn error_messages_contain_chinese_diagnostics() {
    let error = LeaseError::StaleFencingToken {
        scope: LeaseScope::Track(42),
        caller_id: String::from("writer-a"),
        provided: FencingToken(2),
        required: FencingToken(5),
    };
    let text = error.to_string();
    assert!(text.contains("拒绝陈旧写者"));
    assert!(text.contains("轨道级租约(42)"));
    assert!(text.contains("2"));
    assert!(text.contains("5"));
}
