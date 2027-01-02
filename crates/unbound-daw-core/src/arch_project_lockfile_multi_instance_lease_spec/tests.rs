use super::*;
use std::collections::BTreeMap;

fn make_target(id: &str) -> Result<ProjectTarget, String> {
    ProjectTarget::new(id, format!("/studio/projects/{}.udaw.lock", id))
        .map_err(|e| format!("构造工程目标失败：{e}"))
}

fn make_instance(id: &str, host: &str, pid: u32) -> Result<InstanceIdentity, String> {
    InstanceIdentity::new(id, host, pid, format!("窗口-{}", id))
        .map_err(|e| format!("构造实例身份失败：{e}"))
}

#[test]
fn test_exclusive_acquire_heartbeat_renewal_and_grace_recovery() -> Result<(), String> {
    let mut coord =
        ProjectLockLeaseCoordinator::new(LeasePolicy::standard_daw()).map_err(|e| e.to_string())?;
    let target = make_target("symphony-01")?;
    let inst_a = make_instance("daw-a", "workstation-1", 4001)?;

    let outcome = coord
        .acquire(target, inst_a, AcquireIntent::ExclusiveStrict, 1_000)
        .map_err(|e| e.to_string())?;
    let AcquireOutcome::GrantedExclusive {
        record,
        preempted_previous_holder,
    } = outcome
    else {
        return Err("预期获取独占读写租约".to_string());
    };
    assert_eq!(preempted_previous_holder, None);
    assert_eq!(record.token.fencing_epoch, 1);
    assert_eq!(record.expires_at_ms, 31_000);

    let receipt = coord
        .renew_heartbeat(&record.token, 11_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(receipt.renewal_count, 1);
    assert_eq!(receipt.expires_at_ms, 41_000);
    assert_eq!(receipt.next_recommended_heartbeat_ms, 21_000);
    assert!(!receipt.recovered_from_grace_period);

    let diag_grace = coord
        .diagnose_project("symphony-01", 43_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(diag_grace.exclusive_state, LeaseHealthState::GracePeriod);
    assert_eq!(diag_grace.stale_duration_ms, 2_000);

    let grace_receipt = coord
        .renew_heartbeat(&record.token, 43_500)
        .map_err(|e| e.to_string())?;
    assert!(grace_receipt.recovered_from_grace_period);
    assert_eq!(grace_receipt.renewal_count, 2);
    assert_eq!(grace_receipt.expires_at_ms, 73_500);

    let fence_state = coord
        .verify_write_fence(&record.token, 50_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(fence_state, LeaseHealthState::Active);
    Ok(())
}

#[test]
fn test_monotonic_clock_regression_is_rejected() -> Result<(), String> {
    let mut coord =
        ProjectLockLeaseCoordinator::new(LeasePolicy::standard_daw()).map_err(|e| e.to_string())?;
    let target = make_target("clock-guard")?;
    let inst_a = make_instance("daw-a", "host-1", 101)?;

    coord
        .acquire(target, inst_a, AcquireIntent::ExclusiveStrict, 5_000)
        .map_err(|e| e.to_string())?;

    let inst_b = make_instance("daw-b", "host-1", 102)?;
    let target_b = make_target("clock-guard")?;
    match coord.acquire(target_b, inst_b, AcquireIntent::ReadOnlySnapshot, 4_999) {
        Err(LockLeaseError::ClockRegression {
            last_observed_ms: 5_000,
            provided_ms: 4_999,
        }) => Ok(()),
        other => Err(format!("预期单调时钟回退错误，实际为：{other:?}")),
    }
}

#[test]
fn test_conflict_strict_vs_read_only_fallback_and_forked_copy() -> Result<(), String> {
    let mut coord =
        ProjectLockLeaseCoordinator::new(LeasePolicy::standard_daw()).map_err(|e| e.to_string())?;
    let target = make_target("album-mix")?;
    let inst_a = make_instance("daw-a", "host-1", 2001)?;
    let inst_b = make_instance("daw-b", "host-1", 2002)?;

    coord
        .acquire(target.clone(), inst_a, AcquireIntent::ExclusiveStrict, 100)
        .map_err(|e| e.to_string())?;

    match coord.acquire(
        target.clone(),
        inst_b.clone(),
        AcquireIntent::ExclusiveStrict,
        500,
    ) {
        Err(LockLeaseError::ActiveLeaseConflict {
            holder_instance_id,
            state: LeaseHealthState::Active,
            ..
        }) => {
            assert_eq!(holder_instance_id, "daw-a");
        }
        other => return Err(format!("预期独占锁冲突，实际为：{other:?}")),
    }

    let fallback = coord
        .acquire(
            target,
            inst_b,
            AcquireIntent::ExclusiveOrReadOnlyFallback,
            600,
        )
        .map_err(|e| e.to_string())?;
    let AcquireOutcome::DegradedReadOnly {
        snapshot,
        active_holder,
    } = fallback
    else {
        return Err("预期降级为只读快照模式".to_string());
    };
    assert_eq!(active_holder.as_deref(), Some("daw-a"));
    assert_eq!(snapshot.reason, DegradationReason::ActiveWriterConflict);
    assert_eq!(snapshot.observed_fencing_epoch, 1);

    let updated = coord
        .attach_forked_copy_path("album-mix", "daw-b", "/studio/projects/album-mix-copy.udaw")
        .map_err(|e| e.to_string())?;
    assert_eq!(
        updated.forked_copy_path.as_deref(),
        Some("/studio/projects/album-mix-copy.udaw")
    );

    let diag = coord
        .diagnose_project("album-mix", 700)
        .map_err(|e| e.to_string())?;
    assert_eq!(diag.conflict_count, 2);
    assert!(diag.read_only_instances.contains("daw-b"));
    Ok(())
}

#[test]
fn test_zombie_takeover_policy_fencing_and_stale_writer_rejection() -> Result<(), String> {
    let mut coord =
        ProjectLockLeaseCoordinator::new(LeasePolicy::standard_daw()).map_err(|e| e.to_string())?;
    let target = make_target("film-score")?;
    let inst_a = make_instance("daw-a", "host-1", 3001)?;
    let inst_b = make_instance("daw-b", "host-1", 3002)?;

    let AcquireOutcome::GrantedExclusive {
        record: old_record, ..
    } = coord
        .acquire(target.clone(), inst_a, AcquireIntent::ExclusiveStrict, 0)
        .map_err(|e| e.to_string())?
    else {
        return Err("预期首次获取独占租约成功".to_string());
    };

    match coord.acquire(
        target.clone(),
        inst_b.clone(),
        AcquireIntent::PreemptZombie {
            liveness_hint: ProcessLivenessHint::Alive,
            fallback_to_read_only: false,
        },
        36_000,
    ) {
        Err(LockLeaseError::ZombieTakeoverDenied { .. }) => {}
        other => return Err(format!("预期存活进程禁止抢占，实际为：{other:?}")),
    }

    let takeover = coord
        .acquire(
            target,
            inst_b,
            AcquireIntent::PreemptZombie {
                liveness_hint: ProcessLivenessHint::NotFound,
                fallback_to_read_only: false,
            },
            36_500,
        )
        .map_err(|e| e.to_string())?;
    let AcquireOutcome::GrantedExclusive {
        record: new_record,
        preempted_previous_holder,
    } = takeover
    else {
        return Err("预期僵尸锁抢占成功".to_string());
    };
    assert_eq!(preempted_previous_holder.as_deref(), Some("daw-a"));
    assert_eq!(new_record.token.fencing_epoch, 2);

    match coord.verify_write_fence(&old_record.token, 37_000) {
        Err(LockLeaseError::StaleFencingEpoch {
            expected_epoch: 2,
            provided_epoch: 1,
            ..
        }) => {}
        other => return Err(format!("预期旧纪元写入栅栏被拦截，实际为：{other:?}")),
    }

    match coord.renew_heartbeat(&old_record.token, 37_500) {
        Err(LockLeaseError::StaleFencingEpoch {
            expected_epoch: 2,
            provided_epoch: 1,
            ..
        }) => {}
        other => return Err(format!("预期旧纪元心跳续期被拒绝，实际为：{other:?}")),
    }

    let diag = coord
        .diagnose_project("film-score", 38_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(diag.takeover_count, 1);
    assert_eq!(diag.current_fencing_epoch, 2);
    Ok(())
}

#[test]
fn test_writer_demotion_and_snapshot_promotion_roundtrip() -> Result<(), String> {
    let mut coord =
        ProjectLockLeaseCoordinator::new(LeasePolicy::standard_daw()).map_err(|e| e.to_string())?;
    let target = make_target("live-set")?;
    let inst_a = make_instance("daw-a", "host-1", 5001)?;
    let inst_b = make_instance("daw-b", "host-2", 5002)?;

    let AcquireOutcome::GrantedExclusive { record: rec_a, .. } = coord
        .acquire(target.clone(), inst_a, AcquireIntent::ExclusiveStrict, 100)
        .map_err(|e| e.to_string())?
    else {
        return Err("预期实例 A 获得独占锁".to_string());
    };

    coord
        .acquire(target, inst_b, AcquireIntent::ReadOnlySnapshot, 200)
        .map_err(|e| e.to_string())?;

    let demoted = coord
        .demote_writer_to_read_only(&rec_a.token, 300)
        .map_err(|e| e.to_string())?;
    assert_eq!(demoted.reason, DegradationReason::WriterDemoted);

    let promoted = coord
        .promote_snapshot_to_exclusive("live-set", "daw-b", None, 400)
        .map_err(|e| e.to_string())?;
    assert_eq!(promoted.holder.instance_id, "daw-b");
    assert_eq!(promoted.token.fencing_epoch, 2);

    let diag = coord
        .diagnose_project("live-set", 500)
        .map_err(|e| e.to_string())?;
    assert_eq!(diag.exclusive_holder_id.as_deref(), Some("daw-b"));
    assert!(diag.read_only_instances.contains("daw-a"));
    assert!(!diag.read_only_instances.contains("daw-b"));

    let detached = coord
        .detach_read_only_snapshot("live-set", "daw-a", 600)
        .map_err(|e| e.to_string())?;
    assert_eq!(detached.instance.instance_id, "daw-a");

    coord
        .release_exclusive(&promoted.token, 700)
        .map_err(|e| e.to_string())?;
    let after_release = coord
        .diagnose_project("live-set", 800)
        .map_err(|e| e.to_string())?;
    assert_eq!(after_release.exclusive_holder_id, None);
    assert_eq!(after_release.exclusive_state, LeaseHealthState::Released);
    Ok(())
}

#[test]
fn test_manifest_export_import_and_corruption_rejection() -> Result<(), String> {
    let mut coord_a =
        ProjectLockLeaseCoordinator::new(LeasePolicy::standard_daw()).map_err(|e| e.to_string())?;
    let target = make_target("mastering-09")?;
    let inst_a = make_instance("daw-a", "host-1", 6001)?;

    coord_a
        .acquire(target, inst_a, AcquireIntent::ExclusiveStrict, 1_000)
        .map_err(|e| e.to_string())?;
    let manifest = coord_a
        .export_active_manifest("mastering-09")
        .map_err(|e| e.to_string())?;

    let mut coord_b =
        ProjectLockLeaseCoordinator::new(LeasePolicy::standard_daw()).map_err(|e| e.to_string())?;
    let imported = coord_b
        .import_observed_manifest(&manifest, 2_000)
        .map_err(|e| e.to_string())?;
    assert_eq!(imported.holder.instance_id, "daw-a");
    assert_eq!(imported.token.fencing_epoch, 1);

    let mut bad_manifest = BTreeMap::new();
    bad_manifest.insert("schema_version".to_string(), "99".to_string());
    match ExclusiveLeaseRecord::from_manifest(&bad_manifest) {
        Err(LockLeaseError::CorruptedManifest { .. }) => Ok(()),
        other => Err(format!("预期清单损坏错误，实际为：{other:?}")),
    }
}

#[test]
fn test_force_override_audit_retention_and_chinese_error_messages() -> Result<(), String> {
    let mut policy = LeasePolicy::standard_daw();
    policy.zombie_takeover_policy = ZombieTakeoverPolicy::AllowForceOverride;
    policy.max_audit_entries = 3;

    let mut coord = ProjectLockLeaseCoordinator::new(policy).map_err(|e| e.to_string())?;
    let target = make_target("broadcast-01")?;
    let inst_a = make_instance("daw-a", "host-1", 7001)?;
    let inst_b = make_instance("daw-b", "host-2", 7002)?;

    let AcquireOutcome::GrantedExclusive { record: rec_a, .. } = coord
        .acquire(target.clone(), inst_a, AcquireIntent::ExclusiveStrict, 100)
        .map_err(|e| e.to_string())?
    else {
        return Err("预期获取初始租约成功".to_string());
    };

    coord
        .renew_heartbeat(&rec_a.token, 200)
        .map_err(|e| e.to_string())?;
    coord
        .renew_heartbeat(&rec_a.token, 300)
        .map_err(|e| e.to_string())?;

    let forced = coord
        .acquire(
            target,
            inst_b,
            AcquireIntent::ForceOverride {
                operator_reason: "主控台崩溃后由音频工程师手工接管".to_string(),
            },
            400,
        )
        .map_err(|e| e.to_string())?;
    let AcquireOutcome::GrantedExclusive {
        preempted_previous_holder,
        ..
    } = forced
    else {
        return Err("预期强制覆盖抢占成功".to_string());
    };
    assert_eq!(preempted_previous_holder.as_deref(), Some("daw-a"));

    let entries = coord.audit_entries_for_project("broadcast-01");
    assert_eq!(entries.len(), 3);
    assert_eq!(
        entries.last().map(|e| e.kind),
        Some(AuditEventKind::ForceOverrideTakeover)
    );

    let err_msg = match coord.verify_write_fence(&rec_a.token, 500) {
        Err(err) => err.to_string(),
        Ok(_) => return Err("预期旧租约栅栏校验失败".to_string()),
    };
    assert!(err_msg.contains("栅栏纪元已过期"));
    Ok(())
}
