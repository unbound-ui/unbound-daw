use std::collections::BTreeSet;

use super::{
    CoreAudioHogRegistry, HogDeviceDescriptor, HogEventKind, HogModeError, HogOwnershipState,
    PreemptionPolicy, SampleRateLockMode,
};

fn build_rates(values: &[u32]) -> BTreeSet<u32> {
    values.iter().copied().collect()
}

fn sample_descriptor(id: &str, supports_hog: bool) -> HogDeviceDescriptor {
    HogDeviceDescriptor {
        device_id: id.to_string(),
        display_name: format!("接口设备 {id}"),
        supports_hog_mode: supports_hog,
        nominal_rate_hz: 48_000,
        supported_rates_hz: build_rates(&[44_100, 48_000, 88_200, 96_000, 192_000]),
        allow_shared_fallback: true,
    }
}

#[test]
fn acquire_and_release_exclusive_hog_mode_succeeds() -> Result<(), HogModeError> {
    let mut registry = CoreAudioHogRegistry::new();
    registry.register_device(sample_descriptor("coreaudio:apollo-x8", true))?;
    assert_eq!(registry.query_hog_owner("coreaudio:apollo-x8")?, None);
    assert_eq!(registry.query_hog_owner_raw("coreaudio:apollo-x8")?, -1);

    let token = registry.acquire_hog_mode(
        "coreaudio:apollo-x8",
        1201,
        PreemptionPolicy::RejectWhenOwned,
        Some(96_000),
        SampleRateLockMode::HardLocked,
    )?;
    assert_eq!(registry.query_hog_owner("coreaudio:apollo-x8")?, Some(1201));
    assert_eq!(registry.query_hog_owner_raw("coreaudio:apollo-x8")?, 1201);
    assert_eq!(token.locked_sample_rate_hz, Some(96_000));
    registry.verify_invariants()?;

    registry.release_hog_mode(&token)?;
    assert_eq!(registry.query_hog_owner("coreaudio:apollo-x8")?, None);
    registry.verify_invariants()?;

    let stale = registry.release_hog_mode(&token);
    assert!(matches!(stale, Err(HogModeError::LeaseTokenExpired { .. })));
    Ok(())
}

#[test]
fn preemption_policies_enforce_pid_ownership() -> Result<(), HogModeError> {
    let mut registry = CoreAudioHogRegistry::new();
    registry.register_device(sample_descriptor("coreaudio:rme-ufx", true))?;

    let token_a = registry.acquire_hog_mode(
        "coreaudio:rme-ufx",
        2001,
        PreemptionPolicy::RejectWhenOwned,
        Some(48_000),
        SampleRateLockMode::HardLocked,
    )?;

    let rejected = registry.acquire_hog_mode(
        "coreaudio:rme-ufx",
        2002,
        PreemptionPolicy::RejectWhenOwned,
        Some(48_000),
        SampleRateLockMode::HardLocked,
    );
    assert!(matches!(
        rejected,
        Err(HogModeError::HogPreemptionDenied {
            owner_pid: 2001,
            requester_pid: 2002,
            ..
        })
    ));

    let denied_alive = registry.acquire_hog_mode(
        "coreaudio:rme-ufx",
        2002,
        PreemptionPolicy::AllowWhenOwnerExited,
        Some(96_000),
        SampleRateLockMode::HardLocked,
    );
    assert!(matches!(
        denied_alive,
        Err(HogModeError::HogPreemptionDenied { .. })
    ));

    let token_b = registry.acquire_hog_mode(
        "coreaudio:rme-ufx",
        2002,
        PreemptionPolicy::AllowForcePreempt,
        Some(96_000),
        SampleRateLockMode::HardLocked,
    )?;
    assert_eq!(token_b.owner_pid, 2002);
    assert!(token_b.lease_seq > token_a.lease_seq);

    let expired_release = registry.release_hog_mode(&token_a);
    assert!(matches!(
        expired_release,
        Err(HogModeError::DeviceNotHoggedByCaller {
            owner_pid: 2002,
            caller_pid: 2001,
            ..
        })
    ));

    let summary = registry.audit_summary();
    assert_eq!(summary.preemption_count, 1);
    assert_eq!(summary.exclusive_devices, 1);
    registry.verify_invariants()?;
    Ok(())
}

#[test]
fn abnormal_process_exit_releases_all_hogged_devices_and_unlocks_rates() -> Result<(), HogModeError>
{
    let mut registry = CoreAudioHogRegistry::new();
    registry.register_device(sample_descriptor("coreaudio:dev-a", true))?;
    registry.register_device(sample_descriptor("coreaudio:dev-b", true))?;

    let _ = registry.acquire_hog_mode(
        "coreaudio:dev-a",
        3001,
        PreemptionPolicy::RejectWhenOwned,
        Some(88_200),
        SampleRateLockMode::HardLocked,
    )?;
    let _ = registry.acquire_hog_mode(
        "coreaudio:dev-b",
        3001,
        PreemptionPolicy::RejectWhenOwned,
        Some(96_000),
        SampleRateLockMode::SoftPreferred,
    )?;

    let alive_check = registry.recover_stale_device("coreaudio:dev-a");
    assert!(matches!(
        alive_check,
        Err(HogModeError::ProcessStillAlive { pid: 3001, .. })
    ));

    let recovered = registry.report_process_exit(3001);
    assert_eq!(
        recovered,
        vec!["coreaudio:dev-a".to_string(), "coreaudio:dev-b".to_string()]
    );
    assert_eq!(registry.query_hog_owner("coreaudio:dev-a")?, None);
    assert_eq!(registry.query_hog_owner("coreaudio:dev-b")?, None);

    let snap_a = registry.snapshot_device("coreaudio:dev-a")?;
    assert_eq!(snap_a.ownership, HogOwnershipState::Shared);
    assert_eq!(snap_a.locked_rate_hz, None);
    assert_eq!(snap_a.lock_mode, SampleRateLockMode::Unlocked);

    let summary = registry.audit_summary();
    assert_eq!(summary.recovered_exits, 2);
    assert_eq!(summary.shared_devices, 2);
    registry.verify_invariants()?;
    Ok(())
}

#[test]
fn sample_rate_lock_blocks_external_mutation_and_detects_mismatch() -> Result<(), HogModeError> {
    let mut registry = CoreAudioHogRegistry::new();
    registry.register_device(sample_descriptor("coreaudio:lynx-aurora", true))?;

    let token = registry.acquire_hog_mode(
        "coreaudio:lynx-aurora",
        4100,
        PreemptionPolicy::RejectWhenOwned,
        Some(96_000),
        SampleRateLockMode::HardLocked,
    )?;

    let ext_change = registry.set_sample_rate("coreaudio:lynx-aurora", 4200, 44_100);
    assert!(matches!(
        ext_change,
        Err(HogModeError::SampleRateLockedByOwner {
            owner_pid: 4100,
            locked_hz: 96_000,
            ..
        })
    ));

    let mismatch = registry.verify_device_rate_lock("coreaudio:lynx-aurora", 48_000);
    assert!(matches!(
        mismatch,
        Err(HogModeError::SampleRateMismatch {
            target_locked_hz: 96_000,
            actual_hz: 48_000,
            ..
        })
    ));

    registry.lock_sample_rate(&token, 192_000, SampleRateLockMode::HardLocked)?;
    registry.verify_device_rate_lock("coreaudio:lynx-aurora", 192_000)?;
    registry.verify_invariants()?;

    let invalid_rate = registry.set_sample_rate("coreaudio:lynx-aurora", 4100, 64_000);
    assert!(matches!(
        invalid_rate,
        Err(HogModeError::UnsupportedSampleRate {
            requested_hz: 64_000,
            ..
        })
    ));
    Ok(())
}

#[test]
fn unsupported_hog_mode_records_shared_fallback_and_zh_errors() -> Result<(), HogModeError> {
    let mut registry = CoreAudioHogRegistry::new();
    registry.register_device(sample_descriptor("coreaudio:virtual-loopback", false))?;

    let err = registry.acquire_hog_mode(
        "coreaudio:virtual-loopback",
        5001,
        PreemptionPolicy::RejectWhenOwned,
        Some(48_000),
        SampleRateLockMode::HardLocked,
    );
    match err {
        Err(e) => {
            let msg = e.to_string();
            assert!(msg.contains("不支持独占模式"));
        }
        Ok(_) => {
            return Err(HogModeError::AuditInvariantViolated(
                "预期应拒绝独占模式".to_string(),
            ));
        }
    }

    let has_fallback = registry
        .events()
        .iter()
        .any(|ev| ev.kind == HogEventKind::FallbackToShared);
    assert!(has_fallback);

    let d1 = registry.snapshot_digest();
    let d2 = registry.snapshot_digest();
    assert_eq!(d1, d2);
    registry.verify_invariants()?;
    Ok(())
}
