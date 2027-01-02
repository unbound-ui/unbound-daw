use super::*;

fn make_device(id: &str) -> DeviceId {
    DeviceId(id.to_string())
}

#[test]
fn policy_validation_rejects_invalid_values() {
    let mut bad = HogModePolicy::default();
    bad.claim_timeout_ms = 0;
    assert_eq!(
        CoreAudioHogCoordinator::new(bad).err().map(|e| e.code()),
        Some("INVALID_POLICY")
    );

    let mut bad_grace = HogModePolicy::default();
    bad_grace.heartbeat_interval_ms = 800;
    bad_grace.crash_grace_ms = 400;
    assert!(
        CoreAudioHogCoordinator::new(bad_grace)
            .err()
            .is_some_and(|e| e.to_string().contains("崩溃宽限期"))
    );
}

#[test]
fn device_id_validation_rules() {
    assert_eq!(
        DeviceId::new("   ").err().map(|e| e.code()),
        Some("INVALID_DEVICE_ID")
    );
    let long = "a".repeat(129);
    assert!(
        DeviceId::new(long)
            .err()
            .is_some_and(|e| e.to_string().contains("128"))
    );
    assert_eq!(
        DeviceId::new("  BuiltInOut  ").ok(),
        Some(make_device("BuiltInOut"))
    );
}

#[test]
fn happy_path_claim_heartbeat_and_release() {
    let Ok(mut coord) = CoreAudioHogCoordinator::new(HogModePolicy::default()) else {
        assert!(false);
        return;
    };
    let dev = make_device("audio-interface-1");
    assert!(coord.register_device(dev.clone(), 100).is_ok());

    let Ok(epoch) = coord.begin_claim(HogClaimRequest {
        device_id: dev.clone(),
        owner_pid: 4242,
        now_ms: 110,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };
    assert_eq!(epoch, 1);
    assert!(matches!(
        coord.state(&dev),
        Ok(HogOwnershipState::ClaimPending {
            owner_pid: 4242,
            epoch: 1,
            attempt: 1,
            ..
        })
    ));

    assert!(coord.confirm_claim(&dev, 4242, epoch, 130).is_ok());
    assert!(
        coord
            .owned_devices_for_pid(4242)
            .contains("audio-interface-1")
    );
    assert!(coord.record_heartbeat(&dev, 4242, epoch, 600).is_ok());

    assert!(
        coord
            .begin_release(HogReleaseRequest {
                device_id: dev.clone(),
                owner_pid: 4242,
                epoch,
                now_ms: 700,
            })
            .is_ok()
    );
    assert!(coord.confirm_release(&dev, 4242, epoch, 720).is_ok());
    assert_eq!(coord.state(&dev), Ok(&HogOwnershipState::Shared));
    assert!(coord.owned_devices_for_pid(4242).is_empty());
    assert!(coord.unregister_device(&dev, 800).is_ok());
}

#[test]
fn hal_busy_retries_then_falls_back_to_shared() {
    let mut policy = HogModePolicy::default();
    policy.max_claim_retries = 2;
    let Ok(mut coord) = CoreAudioHogCoordinator::new(policy) else {
        assert!(false);
        return;
    };
    let dev = make_device("usb-dac-0");
    assert!(coord.register_device(dev.clone(), 0).is_ok());

    let Ok(epoch) = coord.begin_claim(HogClaimRequest {
        device_id: dev.clone(),
        owner_pid: 1001,
        now_ms: 10,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };

    let first = coord.handle_claim_hal_failure(&dev, 1001, epoch, -536_870_184, None, 20);
    assert!(matches!(
        first,
        Ok(HogOwnershipState::ClaimPending { attempt: 2, .. })
    ));

    let second = coord.handle_claim_hal_failure(&dev, 1001, epoch, -536_870_184, None, 30);
    assert!(matches!(
        second,
        Ok(HogOwnershipState::FallbackShared {
            reason: HogFallbackReason::MaxRetriesExceeded,
            ..
        })
    ));
}

#[test]
fn foreign_owner_conflict_and_exit_recovery() {
    let Ok(mut coord) = CoreAudioHogCoordinator::new(HogModePolicy::default()) else {
        assert!(false);
        return;
    };
    let dev = make_device("thunderbolt-card");
    assert!(coord.register_device(dev.clone(), 10).is_ok());

    let Ok(epoch) = coord.begin_claim(HogClaimRequest {
        device_id: dev.clone(),
        owner_pid: 2001,
        now_ms: 20,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };

    let detected = coord.handle_claim_hal_failure(&dev, 2001, epoch, 16, Some(9999), 25);
    assert!(matches!(
        detected,
        Ok(HogOwnershipState::HeldByForeignProcess {
            foreign_pid: 9999,
            ..
        })
    ));

    let strict_err = coord.begin_claim(HogClaimRequest {
        device_id: dev.clone(),
        owner_pid: 2001,
        now_ms: 30,
        require_exclusive: true,
    });
    assert_eq!(
        strict_err.err().map(|e| e.code()),
        Some("DEVICE_BUSY_OWNED_BY_FOREIGN")
    );

    assert_eq!(
        coord
            .notify_foreign_owner_exited(&dev, 8888, 35)
            .err()
            .map(|e| e.code()),
        Some("OWNER_MISMATCH")
    );
    assert_eq!(
        coord.notify_foreign_owner_exited(&dev, 9999, 40),
        Ok(HogOwnershipState::Shared)
    );
}

#[test]
fn foreign_owner_allows_shared_fallback_when_not_strict() {
    let Ok(mut coord) = CoreAudioHogCoordinator::new(HogModePolicy::default()) else {
        assert!(false);
        return;
    };
    let dev = make_device("shared-fallback-dev");
    assert!(coord.register_device(dev.clone(), 0).is_ok());
    let Ok(epoch) = coord.begin_claim(HogClaimRequest {
        device_id: dev.clone(),
        owner_pid: 101,
        now_ms: 10,
        require_exclusive: false,
    }) else {
        assert!(false);
        return;
    };
    assert!(
        coord
            .handle_claim_hal_failure(&dev, 101, epoch, 16, Some(777), 15)
            .is_ok()
    );
    assert!(
        coord
            .begin_claim(HogClaimRequest {
                device_id: dev.clone(),
                owner_pid: 101,
                now_ms: 20,
                require_exclusive: false,
            })
            .is_ok()
    );
    assert!(matches!(
        coord.state(&dev),
        Ok(HogOwnershipState::FallbackShared {
            reason: HogFallbackReason::ForeignOwnerAlive,
            ..
        })
    ));
}

#[test]
fn process_crash_releases_all_owned_devices_and_recovers() {
    let Ok(mut coord) = CoreAudioHogCoordinator::new(HogModePolicy::default()) else {
        assert!(false);
        return;
    };
    let d1 = make_device("dev-a");
    let d2 = make_device("dev-b");
    assert!(coord.register_device(d1.clone(), 0).is_ok());
    assert!(coord.register_device(d2.clone(), 0).is_ok());

    let Ok(e1) = coord.begin_claim(HogClaimRequest {
        device_id: d1.clone(),
        owner_pid: 5555,
        now_ms: 10,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };
    let Ok(e2) = coord.begin_claim(HogClaimRequest {
        device_id: d2.clone(),
        owner_pid: 5555,
        now_ms: 10,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };
    assert!(coord.confirm_claim(&d1, 5555, e1, 20).is_ok());
    assert!(coord.confirm_claim(&d2, 5555, e2, 20).is_ok());

    let reports = coord.report_process_crash(5555, 100);
    assert_eq!(reports.len(), 2);
    assert!(coord.owned_devices_for_pid(5555).is_empty());

    assert!(coord.complete_crash_recovery(&d1, e1, true, 120).is_ok());
    assert!(coord.complete_crash_recovery(&d2, e2, false, 120).is_ok());
    assert_eq!(coord.state(&d1), Ok(&HogOwnershipState::Shared));
    assert!(matches!(
        coord.state(&d2),
        Ok(HogOwnershipState::FallbackShared {
            reason: HogFallbackReason::OwnerProcessCrashed,
            ..
        })
    ));
}

#[test]
fn sweep_stale_leases_handles_claim_timeout_and_heartbeat_expiry() {
    let mut policy = HogModePolicy::default();
    policy.claim_timeout_ms = 500;
    policy.heartbeat_interval_ms = 200;
    policy.crash_grace_ms = 600;
    let Ok(mut coord) = CoreAudioHogCoordinator::new(policy) else {
        assert!(false);
        return;
    };

    let d_claim = make_device("pending-dev");
    let d_owned = make_device("owned-dev");
    assert!(coord.register_device(d_claim.clone(), 0).is_ok());
    assert!(coord.register_device(d_owned.clone(), 0).is_ok());

    let Ok(_) = coord.begin_claim(HogClaimRequest {
        device_id: d_claim.clone(),
        owner_pid: 3001,
        now_ms: 100,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };
    let Ok(ep_owned) = coord.begin_claim(HogClaimRequest {
        device_id: d_owned.clone(),
        owner_pid: 3002,
        now_ms: 100,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };
    assert!(coord.confirm_claim(&d_owned, 3002, ep_owned, 120).is_ok());

    let reports = coord.sweep_stale_leases(800);
    assert_eq!(reports.len(), 2);
    assert!(matches!(
        coord.state(&d_claim),
        Ok(HogOwnershipState::FallbackShared {
            reason: HogFallbackReason::ClaimTimeout,
            ..
        })
    ));
    assert!(matches!(
        coord.state(&d_owned),
        Ok(HogOwnershipState::CrashRecoveryPending {
            crashed_pid: 3002,
            ..
        })
    ));
}

#[test]
fn shutdown_release_plan_is_sorted_and_audit_is_bounded() {
    let mut policy = HogModePolicy::default();
    policy.max_audit_events = 4;
    let Ok(mut coord) = CoreAudioHogCoordinator::new(policy) else {
        assert!(false);
        return;
    };

    let d_z = make_device("z-dev");
    let d_a = make_device("a-dev");
    assert!(coord.register_device(d_z.clone(), 0).is_ok());
    assert!(coord.register_device(d_a.clone(), 0).is_ok());

    let Ok(ez) = coord.begin_claim(HogClaimRequest {
        device_id: d_z.clone(),
        owner_pid: 700,
        now_ms: 10,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };
    let Ok(ea) = coord.begin_claim(HogClaimRequest {
        device_id: d_a.clone(),
        owner_pid: 700,
        now_ms: 10,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };
    assert!(coord.confirm_claim(&d_z, 700, ez, 20).is_ok());
    assert!(coord.confirm_claim(&d_a, 700, ea, 20).is_ok());

    let plan = coord.plan_shutdown_release(700, 30);
    assert_eq!(plan.len(), 2);
    assert_eq!(plan[0].device_id.as_str(), "a-dev");
    assert_eq!(plan[1].device_id.as_str(), "z-dev");
    assert!(coord.audit_events().len() <= 4);

    let summary = coord.summary();
    assert_eq!(summary.total_devices, 2);
    assert_eq!(summary.exclusive_owned_count, 2);
    assert_eq!(summary.active_owner_pids, vec![700]);
}

#[test]
fn faulted_device_and_reset_plus_os_status_mapping() {
    let mut policy = HogModePolicy::default();
    policy.allow_fallback_to_shared = false;
    let Ok(mut coord) = CoreAudioHogCoordinator::new(policy) else {
        assert!(false);
        return;
    };
    let dev = make_device("strict-dev");
    assert!(coord.register_device(dev.clone(), 0).is_ok());
    let Ok(ep) = coord.begin_claim(HogClaimRequest {
        device_id: dev.clone(),
        owner_pid: 900,
        now_ms: 5,
        require_exclusive: true,
    }) else {
        assert!(false);
        return;
    };
    let res = coord.handle_claim_hal_failure(&dev, 900, ep, 1_852_797_029, None, 10);
    assert!(matches!(
        res,
        Ok(HogOwnershipState::Faulted {
            last_error_code: 1_852_797_029,
            ..
        })
    ));
    assert!(coord.reset_faulted_device(&dev, 20).is_ok());
    assert_eq!(coord.state(&dev), Ok(&HogOwnershipState::Shared));

    assert_eq!(classify_os_status(0), HalStatusOutcome::Success);
    assert_eq!(
        classify_os_status(560_947_818),
        HalStatusOutcome::DeviceNotFound
    );
    assert_eq!(
        classify_os_status(2_003_329_396),
        HalStatusOutcome::UnsupportedProperty
    );
    assert_eq!(classify_os_status(-536_870_184).is_retryable(), true);
}
