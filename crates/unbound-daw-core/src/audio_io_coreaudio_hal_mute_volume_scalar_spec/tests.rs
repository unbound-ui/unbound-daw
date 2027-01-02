use super::*;

fn make_sync() -> Result<CoreAudioHalVolumeSync, HalVolumeError> {
    CoreAudioHalVolumeSync::new(SyncPolicy::default())
}

#[test]
fn register_and_sync_volume_scalar() -> Result<(), HalVolumeError> {
    let mut sync = make_sync()?;
    let dev = HalDeviceId::new(42)?;
    sync.register_device(dev, HalScope::Output, 0.5, false, 1)?;
    assert_eq!(sync.device_count(), 1);

    let report = sync.set_target_volume(dev, HalScope::Output, 0.65, 2)?;
    assert!(!report.clamped_by_slew);
    assert!(!report.blocked_by_mute);
    assert!(!report.hard_muted);
    assert!((report.effective_scalar.get() - 0.65).abs() < 1e-6);
    match report.action {
        SyncAction::WriteVolume {
            device_id,
            scope,
            scalar,
        } => {
            assert_eq!(device_id, dev);
            assert_eq!(scope, HalScope::Output);
            assert!((scalar.get() - 0.65).abs() < 1e-6);
        }
        _ => return Err(HalVolumeError::InvalidDeviceId),
    }
    Ok(())
}

#[test]
fn slew_limit_clamps_large_volume_jump() -> Result<(), HalVolumeError> {
    let mut sync = make_sync()?;
    let dev = HalDeviceId::new(7)?;
    sync.register_device(dev, HalScope::Output, 0.1, false, 1)?;

    let report = sync.set_target_volume(dev, HalScope::Output, 0.9, 2)?;
    assert!(report.clamped_by_slew);
    assert!((report.effective_scalar.get() - 0.35).abs() < 1e-6);
    Ok(())
}

#[test]
fn hard_mute_preserves_pre_mute_volume_and_blocks_target_write() -> Result<(), HalVolumeError> {
    let mut sync = make_sync()?;
    let dev = HalDeviceId::new(11)?;
    sync.register_device(dev, HalScope::Output, 0.72, false, 1)?;

    let mute_report = sync.apply_hard_mute(dev, HalScope::Output, MuteReason::UserRequest, 2)?;
    assert!(mute_report.hard_muted);
    assert_eq!(mute_report.effective_scalar.get(), 0.0);
    assert_eq!(
        mute_report.action,
        SyncAction::WriteMuteAndVolume {
            device_id: dev,
            scope: HalScope::Output,
            muted: true,
            scalar: VolumeScalar::silence(),
        }
    );

    let blocked = sync.set_target_volume(dev, HalScope::Output, 0.85, 3)?;
    assert!(blocked.blocked_by_mute);
    assert!(blocked.hard_muted);
    assert_eq!(blocked.action, SyncAction::NoOp);
    assert_eq!(blocked.effective_scalar.get(), 0.0);

    let state = sync.snapshot(dev, HalScope::Output)?;
    assert!((state.pre_mute_scalar.get() - 0.85).abs() < 1e-6);

    let unmute_report =
        sync.clear_mute_reason(dev, HalScope::Output, MuteReason::UserRequest, false, 4)?;
    assert!(!unmute_report.hard_muted);
    assert!((unmute_report.effective_scalar.get() - 0.85).abs() < 1e-6);
    Ok(())
}

#[test]
fn safety_mute_requires_explicit_clear() -> Result<(), HalVolumeError> {
    let mut sync = make_sync()?;
    let dev = HalDeviceId::new(99)?;
    sync.register_device(dev, HalScope::Output, 0.5, false, 1)?;
    sync.apply_hard_mute(dev, HalScope::Output, MuteReason::SafetyProtection, 2)?;

    let err = sync.clear_mute_reason(
        dev,
        HalScope::Output,
        MuteReason::SafetyProtection,
        false,
        3,
    );
    assert_eq!(
        err,
        Err(HalVolumeError::SafetyMuteLocked {
            device_id: 99,
            scope: HalScope::Output,
        })
    );

    let cleared =
        sync.clear_mute_reason(dev, HalScope::Output, MuteReason::SafetyProtection, true, 4)?;
    assert!(!cleared.hard_muted);
    assert!((cleared.effective_scalar.get() - 0.5).abs() < 1e-6);
    Ok(())
}

#[test]
fn hardware_volume_leak_during_mute_triggers_protection() -> Result<(), HalVolumeError> {
    let mut sync = make_sync()?;
    let dev = HalDeviceId::new(15)?;
    sync.register_device(dev, HalScope::Output, 0.6, false, 1)?;
    sync.apply_hard_mute(dev, HalScope::Output, MuteReason::SafetyProtection, 2)?;

    let leak = sync.ingest_hardware_volume(dev, HalScope::Output, 0.4, 3)?;
    assert!(leak.blocked_by_mute);
    assert!(leak.hard_muted);
    assert_eq!(
        leak.action,
        SyncAction::WriteMuteAndVolume {
            device_id: dev,
            scope: HalScope::Output,
            muted: true,
            scalar: VolumeScalar::silence(),
        }
    );

    let state = sync.snapshot(dev, HalScope::Output)?;
    assert!(state.sync_dirty);

    let reconciled = sync.reconcile(dev, HalScope::Output)?;
    assert!(reconciled.hard_muted);
    let after = sync.snapshot(dev, HalScope::Output)?;
    assert!(!after.sync_dirty);
    Ok(())
}

#[test]
fn hardware_unmute_cannot_override_software_safety_mute() -> Result<(), HalVolumeError> {
    let mut sync = make_sync()?;
    let dev = HalDeviceId::new(21)?;
    sync.register_device(dev, HalScope::Output, 0.5, false, 1)?;
    sync.apply_hard_mute(dev, HalScope::Output, MuteReason::SafetyProtection, 2)?;
    sync.ingest_hardware_mute(dev, HalScope::Output, true, 3)?;

    let attempt = sync.ingest_hardware_mute(dev, HalScope::Output, false, 4)?;
    assert!(attempt.hard_muted);
    assert!(attempt.blocked_by_mute);
    assert_eq!(
        attempt.action,
        SyncAction::WriteMute {
            device_id: dev,
            scope: HalScope::Output,
            muted: true,
        }
    );
    Ok(())
}

#[test]
fn sequence_regression_and_invalid_inputs_rejected() -> Result<(), HalVolumeError> {
    assert_eq!(HalDeviceId::new(0), Err(HalVolumeError::InvalidDeviceId));
    assert!(VolumeScalar::new(f32::NAN).is_err());
    assert!(VolumeScalar::new(1.2).is_err());
    assert!(VolumeScalar::new(-0.01).is_err());

    let mut sync = make_sync()?;
    let dev = HalDeviceId::new(3)?;
    sync.register_device(dev, HalScope::Input, 0.5, false, 10)?;
    let seq_err = sync.set_target_volume(dev, HalScope::Input, 0.4, 10);
    assert_eq!(
        seq_err,
        Err(HalVolumeError::InvalidSequence {
            current: 10,
            incoming: 10,
        })
    );

    let err_text = format!("{}", HalVolumeError::InvalidDeviceId);
    assert!(err_text.contains("核心音频设备标识"));
    Ok(())
}

#[test]
fn db_conversion_roundtrip_and_audit_bound() -> Result<(), HalVolumeError> {
    let policy = SyncPolicy {
        max_audit_events: 3,
        ..SyncPolicy::default()
    };
    let mut sync = CoreAudioHalVolumeSync::new(policy)?;
    let dev = HalDeviceId::new(5)?;
    sync.register_device(dev, HalScope::Output, 0.5, false, 1)?;
    sync.set_target_volume(dev, HalScope::Output, 0.6, 2)?;
    sync.set_target_volume(dev, HalScope::Output, 0.7, 3)?;
    sync.set_target_volume(dev, HalScope::Output, 0.8, 4)?;
    assert_eq!(sync.audit_events().len(), 3);

    let scalar = sync.db_to_scalar(-48.0)?;
    assert!((scalar.get() - 0.5).abs() < 1e-6);
    assert!((sync.scalar_to_db(scalar) - (-48.0)).abs() < 1e-4);
    assert_eq!(sync.db_to_scalar(-120.0)?, VolumeScalar::silence());
    assert_eq!(sync.db_to_scalar(6.0)?, VolumeScalar::unity());

    let removed = sync.unregister_device(dev, HalScope::Output)?;
    assert_eq!(removed.device_id, dev);
    assert_eq!(sync.device_count(), 0);
    Ok(())
}
