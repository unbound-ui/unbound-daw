use super::{
    AcquireOutcome, AcquireRequest, AuditAction, CoreAudioDeviceId, HeartbeatRequest, HogLockState,
    HogModeConfig, HogModeError, HogModeLedger, HogPropertyValue, NegotiationPolicy,
    PreemptionCause, ProcessId, ProcessRegistry, ProcessSnapshot, ReleaseOutcome, ReleaseRequest,
};

fn dev(raw: u32) -> CoreAudioDeviceId {
    CoreAudioDeviceId::new(raw)
        .ok()
        .unwrap_or_else(|| unreachable_helper())
}

fn pid(raw: i32) -> ProcessId {
    ProcessId::new(raw)
        .ok()
        .unwrap_or_else(|| ProcessId::new(1).ok().unwrap_or_else(invalid_pid_fallback))
}

fn unreachable_helper() -> CoreAudioDeviceId {
    loop {}
}

fn invalid_pid_fallback() -> ProcessId {
    loop {}
}

fn make_registry() -> ProcessRegistry {
    let mut reg = ProcessRegistry::new();
    reg.upsert(ProcessSnapshot::new(
        pid(101),
        true,
        1_000,
        "unbound-daw".to_string(),
        true,
        false,
    ));
    reg.upsert(ProcessSnapshot::new(
        pid(202),
        true,
        2_000,
        "other-audio-app".to_string(),
        false,
        false,
    ));
    reg.upsert(ProcessSnapshot::new(
        pid(303),
        false,
        3_000,
        "crashed-daw".to_string(),
        true,
        false,
    ));
    reg
}

fn make_ledger(policy: NegotiationPolicy) -> HogModeLedger {
    let config = HogModeConfig {
        heartbeat_timeout_ns: 500,
        negotiation_timeout_ns: 200,
        max_audit_entries: 4,
        max_devices: 2,
        policy,
        require_hal_sync_check: true,
    };
    HogModeLedger::new(config).ok().unwrap_or_else(|| loop {})
}

#[test]
fn validates_device_id_and_process_id_and_hal_property() {
    assert!(matches!(
        CoreAudioDeviceId::new(0),
        Err(HogModeError::InvalidDeviceId { raw: 0 })
    ));
    assert!(matches!(
        ProcessId::new(0),
        Err(HogModeError::InvalidProcessId { raw: 0 })
    ));
    assert!(matches!(
        ProcessId::new(-1),
        Err(HogModeError::InvalidProcessId { raw: -1 })
    ));
    assert_eq!(HogPropertyValue::from_raw(-1), HogPropertyValue::Free);
    assert_eq!(
        HogPropertyValue::from_raw(42),
        HogPropertyValue::Owned(pid(42))
    );
    assert_eq!(
        HogPropertyValue::from_raw(-9),
        HogPropertyValue::Invalid(-9)
    );
    assert_eq!(HogPropertyValue::Free.to_raw(), -1);
    assert_eq!(HogPropertyValue::Owned(pid(42)).owner_pid(), Some(pid(42)));
    assert_eq!(HogPropertyValue::Free.owner_pid(), None);
}

#[test]
fn config_validation_rejects_zero_thresholds() {
    let mut cfg = HogModeConfig::default();
    cfg.heartbeat_timeout_ns = 0;
    let err = HogModeLedger::new(cfg).err();
    assert!(matches!(
        err,
        Some(HogModeError::InvalidConfig {
            field: "heartbeat_timeout_ns",
            ..
        })
    ));
    assert!(err.is_some_and(|e| e.to_string().contains("心跳超时阈值")));
}

#[test]
fn acquire_renew_and_release_happy_path() {
    let reg = make_registry();
    let mut ledger = make_ledger(NegotiationPolicy::RecoverStaleOwner);
    let device = dev(10);

    let outcome = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(101),
            observed_hal_value: HogPropertyValue::Free,
            now_ns: 100,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );
    assert_eq!(outcome, Ok(AcquireOutcome::Granted));
    assert!(ledger.active_device_ids().contains(&device));
    assert_eq!(ledger.validate_ledger_consistency(), Ok(()));

    let renew = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(101),
            observed_hal_value: HogPropertyValue::Owned(pid(101)),
            now_ns: 200,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );
    assert_eq!(renew, Ok(AcquireOutcome::Renewed));

    let hb = ledger.refresh_heartbeat(&HeartbeatRequest {
        device_id: device,
        owner_pid: pid(101),
        owner_start_ns: 1_000,
        now_ns: 300,
    });
    assert_eq!(hb, Ok(3));

    let release = ledger.request_release(
        &ReleaseRequest {
            device_id: device,
            caller_pid: pid(101),
            caller_start_ns: 1_000,
            observed_hal_value: HogPropertyValue::Owned(pid(101)),
            now_ns: 350,
            force_if_stale: false,
        },
        &reg,
    );
    assert_eq!(release, Ok(ReleaseOutcome::Released));
    assert!(ledger.active_device_ids().is_empty());
    assert_eq!(ledger.validate_ledger_consistency(), Ok(()));

    let idempotent = ledger.request_release(
        &ReleaseRequest {
            device_id: device,
            caller_pid: pid(101),
            caller_start_ns: 1_000,
            observed_hal_value: HogPropertyValue::Free,
            now_ns: 400,
            force_if_stale: false,
        },
        &reg,
    );
    assert_eq!(idempotent, Ok(ReleaseOutcome::AlreadyFree));
}

#[test]
fn rejects_conflict_wait_queue_and_cancel_negotiation() {
    let reg = make_registry();
    let mut ledger = make_ledger(NegotiationPolicy::RecoverStaleOwner);
    let device = dev(11);

    let _ = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(101),
            observed_hal_value: HogPropertyValue::Free,
            now_ns: 100,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );

    let denied = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(202),
            observed_hal_value: HogPropertyValue::Owned(pid(101)),
            now_ns: 150,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );
    assert!(matches!(
        denied,
        Err(HogModeError::AlreadyOwned {
            device_id,
            owner_pid,
            requester_pid,
        }) if device_id == device && owner_pid == pid(101) && requester_pid == pid(202)
    ));

    let waiting = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(202),
            observed_hal_value: HogPropertyValue::Owned(pid(101)),
            now_ns: 160,
            allow_wait_queue: true,
            emergency_preempt: false,
        },
        &reg,
    );
    assert_eq!(waiting, Ok(AcquireOutcome::WaitingForRelease));
    assert_eq!(
        ledger.record(device).map(|r| r.state),
        Some(HogLockState::Negotiating)
    );

    let cancelled = ledger.cancel_negotiation(device, pid(202), 180);
    assert_eq!(cancelled, Ok(true));
    assert_eq!(
        ledger.record(device).map(|r| r.state),
        Some(HogLockState::Active)
    );
}

#[test]
fn rejects_unauthorized_release_and_pid_reuse_identity_mismatch() {
    let reg = make_registry();
    let mut ledger = make_ledger(NegotiationPolicy::RecoverStaleOwner);
    let device = dev(12);

    let _ = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(101),
            observed_hal_value: HogPropertyValue::Free,
            now_ns: 100,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );

    let unauthorized = ledger.request_release(
        &ReleaseRequest {
            device_id: device,
            caller_pid: pid(202),
            caller_start_ns: 2_000,
            observed_hal_value: HogPropertyValue::Owned(pid(101)),
            now_ns: 150,
            force_if_stale: false,
        },
        &reg,
    );
    assert!(matches!(
        unauthorized,
        Err(HogModeError::UnauthorizedRelease { .. })
    ));

    let mismatch = ledger.request_release(
        &ReleaseRequest {
            device_id: device,
            caller_pid: pid(101),
            caller_start_ns: 9_999,
            observed_hal_value: HogPropertyValue::Owned(pid(101)),
            now_ns: 160,
            force_if_stale: false,
        },
        &reg,
    );
    assert!(matches!(
        mismatch,
        Err(HogModeError::OwnerIdentityMismatch { .. })
    ));
}

#[test]
fn detects_dead_owner_pid_reuse_and_allows_stale_recovery() {
    let mut reg = make_registry();
    let mut ledger = make_ledger(NegotiationPolicy::RecoverStaleOwner);
    let device = dev(13);

    let _ = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(101),
            observed_hal_value: HogPropertyValue::Free,
            now_ns: 100,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );

    reg.upsert(ProcessSnapshot::new(
        pid(101),
        true,
        9_999,
        "reused-process".to_string(),
        false,
        false,
    ));

    let assessment =
        ledger.validate_preemption(device, HogPropertyValue::Owned(pid(101)), &reg, 200);
    assert!(matches!(
        assessment,
        Ok(Some(ref a))
            if matches!(a.cause, PreemptionCause::OwnerPidReused { .. }) && a.preemption_allowed
    ));
    assert_eq!(
        ledger.record(device).map(|r| r.state),
        Some(HogLockState::StaleOwner)
    );

    let recovered = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(202),
            observed_hal_value: HogPropertyValue::Owned(pid(101)),
            now_ns: 250,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );
    assert_eq!(recovered, Ok(AcquireOutcome::RecoveredStale));
    assert_eq!(
        ledger.record(device).and_then(|r| r.owner_pid),
        Some(pid(202))
    );
}

#[test]
fn detects_unexpected_external_preemption_and_hal_reset() {
    let reg = make_registry();
    let mut ledger = make_ledger(NegotiationPolicy::RecoverStaleOwner);
    let device = dev(14);

    let _ = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(101),
            observed_hal_value: HogPropertyValue::Free,
            now_ns: 100,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );

    let external = ledger.validate_preemption(device, HogPropertyValue::Owned(pid(202)), &reg, 150);
    assert!(matches!(
        external,
        Ok(Some(ref a))
            if matches!(a.cause, PreemptionCause::UnexpectedExternalOwner { .. })
                && !a.preemption_allowed
                && a.requires_hal_reset
    ));
    assert_eq!(
        ledger.record(device).map(|r| r.state),
        Some(HogLockState::Preempted)
    );
}

#[test]
fn enforces_heartbeat_timeout_and_emergency_policy() {
    let reg = make_registry();
    let mut ledger = make_ledger(NegotiationPolicy::AllowTrustedHostEmergency);
    let device = dev(15);

    let _ = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(202),
            observed_hal_value: HogPropertyValue::Free,
            now_ns: 100,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );

    let emergency = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(101),
            observed_hal_value: HogPropertyValue::Owned(pid(202)),
            now_ns: 200,
            allow_wait_queue: false,
            emergency_preempt: true,
        },
        &reg,
    );
    assert_eq!(emergency, Ok(AcquireOutcome::PreemptedAndGranted));

    let timeout_takeover = ledger.request_acquire(
        &AcquireRequest {
            device_id: device,
            requester_pid: pid(202),
            observed_hal_value: HogPropertyValue::Owned(pid(101)),
            now_ns: 900,
            allow_wait_queue: false,
            emergency_preempt: false,
        },
        &reg,
    );
    assert_eq!(timeout_takeover, Ok(AcquireOutcome::PreemptedAndGranted));
    assert!(
        ledger
            .audit_entries()
            .iter()
            .any(|e| e.action == AuditAction::AcquirePreempted)
    );
}

#[test]
fn detects_desync_clock_regression_device_limit_and_audit_bound() {
    let reg = make_registry();
    let mut ledger = make_ledger(NegotiationPolicy::StrictExclusive);
    let d1 = dev(1);
    let d2 = dev(2);
    let d3 = dev(3);

    assert_eq!(
        ledger.request_acquire(
            &AcquireRequest {
                device_id: d1,
                requester_pid: pid(101),
                observed_hal_value: HogPropertyValue::Free,
                now_ns: 100,
                allow_wait_queue: false,
                emergency_preempt: false,
            },
            &reg,
        ),
        Ok(AcquireOutcome::Granted)
    );
    assert!(matches!(
        ledger.request_acquire(
            &AcquireRequest {
                device_id: d1,
                requester_pid: pid(101),
                observed_hal_value: HogPropertyValue::Free,
                now_ns: 110,
                allow_wait_queue: false,
                emergency_preempt: false,
            },
            &reg,
        ),
        Err(HogModeError::PropertyDesync { .. })
    ));
    assert!(matches!(
        ledger.refresh_heartbeat(&HeartbeatRequest {
            device_id: d1,
            owner_pid: pid(101),
            owner_start_ns: 1_000,
            now_ns: 50,
        }),
        Err(HogModeError::MonotonicClockRegression { .. })
    ));
    assert_eq!(
        ledger.request_acquire(
            &AcquireRequest {
                device_id: d2,
                requester_pid: pid(202),
                observed_hal_value: HogPropertyValue::Free,
                now_ns: 120,
                allow_wait_queue: false,
                emergency_preempt: false,
            },
            &reg,
        ),
        Ok(AcquireOutcome::Granted)
    );
    assert!(matches!(
        ledger.request_acquire(
            &AcquireRequest {
                device_id: d3,
                requester_pid: pid(101),
                observed_hal_value: HogPropertyValue::Free,
                now_ns: 130,
                allow_wait_queue: false,
                emergency_preempt: false,
            },
            &reg,
        ),
        Err(HogModeError::DeviceLimitReached { max_devices: 2 })
    ));
    assert!(matches!(
        ledger.request_acquire(
            &AcquireRequest {
                device_id: d1,
                requester_pid: pid(303),
                observed_hal_value: HogPropertyValue::Owned(pid(101)),
                now_ns: 140,
                allow_wait_queue: false,
                emergency_preempt: false,
            },
            &reg,
        ),
        Err(HogModeError::DeadRequester { .. })
    ));
    assert!(ledger.audit_entries().len() <= 4);
}
