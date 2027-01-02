use super::*;

fn make_arbiter(policy: ArbitrationPolicy) -> Result<GestureEpochArbiter, GestureEpochError> {
    let mut arbiter = GestureEpochArbiter::new(policy)?;
    arbiter.register_surface(SurfaceDescriptor::new(
        1,
        "主硬件推子台",
        SurfaceKind::HardwareFader,
        SurfaceKind::HardwareFader.default_priority(),
        true,
        false,
        10_000,
        0,
    )?)?;
    arbiter.register_surface(SurfaceDescriptor::new(
        2,
        "桌面鼠标",
        SurfaceKind::MousePointer,
        SurfaceKind::MousePointer.default_priority(),
        true,
        false,
        10_000,
        0,
    )?)?;
    arbiter.register_surface(SurfaceDescriptor::new(
        3,
        "网络OSC控台",
        SurfaceKind::OscNetwork,
        SurfaceKind::OscNetwork.default_priority(),
        false,
        false,
        10_000,
        0,
    )?)?;
    arbiter.register_parameter(ParameterSpec::new(
        ParameterKey::new(100, 1),
        "主输出增益",
        NormalizedValue::new(0.5)?,
        0.001,
        false,
        AutomationMode::Touch,
    )?)?;
    arbiter.register_parameter(ParameterSpec::new(
        ParameterKey::new(100, 2),
        "滤波器截止频率",
        NormalizedValue::new(0.25)?,
        0.001,
        false,
        AutomationMode::Latch,
    )?)?;
    Ok(arbiter)
}

#[test]
fn test_validation_and_chinese_error_messages() {
    let nan_err = NormalizedValue::new(f64::NAN);
    assert!(nan_err.is_err());
    if let Err(err) = nan_err {
        assert!(err.to_string().contains("参数归一化数值非法"));
    }

    let range_err = NormalizedValue::new(1.5);
    assert!(range_err.is_err());
    if let Err(err) = range_err {
        assert!(err.to_string().contains("超出归一化范围"));
    }

    let empty_surface = SurfaceDescriptor::new(
        10,
        "   ",
        SurfaceKind::MidiController,
        500,
        false,
        false,
        1000,
        0,
    );
    assert!(empty_surface.is_err());
    if let Err(err) = empty_surface {
        assert!(err.to_string().contains("控台名称不能为空"));
    }
}

#[test]
fn test_monotonic_epoch_fencing_and_stale_rejection() -> Result<(), GestureEpochError> {
    let mut arbiter = make_arbiter(ArbitrationPolicy::balanced())?;
    let key = ParameterKey::new(100, 1);

    let d1 = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(2),
        frame: 100,
        value: NormalizedValue::new(0.6)?,
        is_touch_held: true,
    })?;
    assert_eq!(d1.outcome, ConflictOutcome::Accepted);
    assert_eq!(d1.active_epoch, GestureEpoch(1));
    let old_gid = d1.granted_gesture_id;
    assert!(old_gid.is_some());

    let d2 = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(1),
        frame: 200,
        value: NormalizedValue::new(0.75)?,
        is_touch_held: true,
    })?;
    assert_eq!(d2.outcome, ConflictOutcome::PreemptedPrevious);
    assert_eq!(d2.preempted_surface_id, Some(SurfaceId(2)));
    assert_eq!(d2.preempted_gesture_id, old_gid);
    assert_eq!(d2.active_epoch, GestureEpoch(3));

    if let Some(gid) = old_gid {
        let stale_update = arbiter.update_gesture(GestureUpdateRequest {
            key,
            surface_id: SurfaceId(2),
            gesture_id: gid,
            epoch: GestureEpoch(1),
            frame: 250,
            value: NormalizedValue::new(0.1)?,
            force_emit: true,
        })?;
        assert_eq!(stale_update.outcome, ConflictOutcome::RejectedStaleEpoch);
        assert_eq!(stale_update.active_epoch, GestureEpoch(3));

        let stale_end = arbiter.end_gesture(GestureEndRequest {
            key,
            surface_id: SurfaceId(2),
            gesture_id: gid,
            epoch: GestureEpoch(1),
            frame: 260,
            final_value: NormalizedValue::new(0.2)?,
            cancel: false,
        })?;
        assert_eq!(stale_end.outcome, ConflictOutcome::RejectedStaleEpoch);
    }

    assert_eq!(
        arbiter.current_value(key),
        Some(NormalizedValue::new(0.75)?)
    );
    assert_eq!(arbiter.metrics().total_stale_rejected, 2);
    Ok(())
}

#[test]
fn test_strict_priority_and_equal_priority_tie_break() -> Result<(), GestureEpochError> {
    let mut arbiter = make_arbiter(ArbitrationPolicy::balanced())?;
    let key = ParameterKey::new(100, 1);

    let _ = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(2),
        frame: 100,
        value: NormalizedValue::new(0.5)?,
        is_touch_held: true,
    })?;

    let lower = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(3),
        frame: 120,
        value: NormalizedValue::new(0.9)?,
        is_touch_held: false,
    })?;
    assert_eq!(lower.outcome, ConflictOutcome::RejectedLowerPriority);

    arbiter.register_surface(SurfaceDescriptor::new(
        4,
        "副鼠标",
        SurfaceKind::MousePointer,
        SurfaceKind::MousePointer.default_priority(),
        true,
        false,
        10_000,
        120,
    )?)?;
    let equal_reject = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(4),
        frame: 130,
        value: NormalizedValue::new(0.4)?,
        is_touch_held: true,
    })?;
    assert_eq!(equal_reject.outcome, ConflictOutcome::RejectedEqualPriority);

    arbiter.register_surface(SurfaceDescriptor::new(
        5,
        "可抢占同级鼠标",
        SurfaceKind::MousePointer,
        SurfaceKind::MousePointer.default_priority(),
        true,
        true,
        10_000,
        130,
    )?)?;
    let equal_takeover = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(5),
        frame: 140,
        value: NormalizedValue::new(0.4)?,
        is_touch_held: true,
    })?;
    assert_eq!(equal_takeover.outcome, ConflictOutcome::PreemptedPrevious);
    assert_eq!(equal_takeover.preempted_surface_id, Some(SurfaceId(2)));
    Ok(())
}

#[test]
fn test_first_touch_wins_and_last_touch_wins() -> Result<(), GestureEpochError> {
    let mut policy = ArbitrationPolicy::balanced();
    policy.preemption_policy = PreemptionPolicy::FirstTouchWins;
    let mut arbiter = make_arbiter(policy.clone())?;
    let key = ParameterKey::new(100, 1);

    let _ = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(3),
        frame: 10,
        value: NormalizedValue::new(0.3)?,
        is_touch_held: false,
    })?;
    let blocked = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(1),
        frame: 20,
        value: NormalizedValue::new(0.8)?,
        is_touch_held: true,
    })?;
    assert_eq!(blocked.outcome, ConflictOutcome::RejectedFirstTouchActive);

    policy.preemption_policy = PreemptionPolicy::LastTouchWins;
    arbiter.set_policy(policy)?;
    let taken = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(3),
        frame: 30,
        value: NormalizedValue::new(0.8)?,
        is_touch_held: false,
    })?;
    assert_eq!(taken.outcome, ConflictOutcome::PreemptedPrevious);

    let second = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(2),
        frame: 40,
        value: NormalizedValue::new(0.2)?,
        is_touch_held: true,
    })?;
    assert_eq!(second.outcome, ConflictOutcome::PreemptedPrevious);
    assert_eq!(second.preempted_surface_id, Some(SurfaceId(3)));
    Ok(())
}

#[test]
fn test_priority_with_idle_grace() -> Result<(), GestureEpochError> {
    let mut policy = ArbitrationPolicy::balanced();
    policy.preemption_policy = PreemptionPolicy::PriorityWithIdleGrace;
    policy.idle_grace_frames = 500;
    let mut arbiter = make_arbiter(policy)?;
    let key = ParameterKey::new(100, 1);

    let _ = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(1),
        frame: 100,
        value: NormalizedValue::new(0.5)?,
        is_touch_held: true,
    })?;

    let too_early = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(3),
        frame: 400,
        value: NormalizedValue::new(0.7)?,
        is_touch_held: false,
    })?;
    assert_eq!(too_early.outcome, ConflictOutcome::RejectedLowerPriority);

    let after_grace = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(3),
        frame: 650,
        value: NormalizedValue::new(0.7)?,
        is_touch_held: false,
    })?;
    assert_eq!(after_grace.outcome, ConflictOutcome::PreemptedPrevious);
    assert_eq!(after_grace.preempted_surface_id, Some(SurfaceId(1)));
    Ok(())
}

#[test]
fn test_read_mode_and_exclusive_lock_protection() -> Result<(), GestureEpochError> {
    let mut arbiter = make_arbiter(ArbitrationPolicy::balanced())?;
    let key = ParameterKey::new(100, 1);

    let _ = arbiter.set_parameter_mode(key, AutomationMode::Read, 10)?;
    let read_rejected = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(1),
        frame: 20,
        value: NormalizedValue::new(0.8)?,
        is_touch_held: true,
    })?;
    assert_eq!(read_rejected.outcome, ConflictOutcome::RejectedReadOnlyMode);

    let _ = arbiter.set_parameter_mode(key, AutomationMode::Write, 30)?;
    let _ = arbiter.set_parameter_lock(key, Some(SurfaceId(2)), 40)?;
    let lock_rejected = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(1),
        frame: 50,
        value: NormalizedValue::new(0.9)?,
        is_touch_held: true,
    })?;
    assert_eq!(lock_rejected.outcome, ConflictOutcome::RejectedLocked);

    let owner_ok = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(2),
        frame: 60,
        value: NormalizedValue::new(0.4)?,
        is_touch_held: true,
    })?;
    assert_eq!(owner_ok.outcome, ConflictOutcome::Accepted);
    Ok(())
}

#[test]
fn test_cooperative_release_wait_queue() -> Result<(), GestureEpochError> {
    let mut policy = ArbitrationPolicy::balanced();
    policy.preemption_policy = PreemptionPolicy::CooperativeRelease;
    let mut arbiter = make_arbiter(policy)?;
    let key = ParameterKey::new(100, 1);

    let start = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(1),
        frame: 100,
        value: NormalizedValue::new(0.5)?,
        is_touch_held: true,
    })?;
    let gid = start.granted_gesture_id;
    assert!(gid.is_some());

    let busy = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(2),
        frame: 110,
        value: NormalizedValue::new(0.7)?,
        is_touch_held: true,
    })?;
    assert_eq!(busy.outcome, ConflictOutcome::RejectedCooperativeBusy);
    assert_eq!(busy.next_waiting_surface, Some(SurfaceId(2)));
    assert_eq!(arbiter.wait_queue(key), &[SurfaceId(2)]);

    if let Some(gesture_id) = gid {
        let ended = arbiter.end_gesture(GestureEndRequest {
            key,
            surface_id: SurfaceId(1),
            gesture_id,
            epoch: start.active_epoch,
            frame: 120,
            final_value: NormalizedValue::new(0.55)?,
            cancel: false,
        })?;
        assert_eq!(ended.outcome, ConflictOutcome::Accepted);
        assert_eq!(ended.next_waiting_surface, Some(SurfaceId(2)));
    }
    assert!(arbiter.wait_queue(key).is_empty());
    Ok(())
}

#[test]
fn test_surface_offline_and_heartbeat_timeout_sweep() -> Result<(), GestureEpochError> {
    let mut arbiter = make_arbiter(ArbitrationPolicy::balanced())?;
    let k1 = ParameterKey::new(100, 1);
    let k2 = ParameterKey::new(100, 2);

    let _ = arbiter.begin_gesture(GestureBeginRequest {
        key: k1,
        surface_id: SurfaceId(1),
        frame: 100,
        value: NormalizedValue::new(0.4)?,
        is_touch_held: true,
    })?;
    let _ = arbiter.begin_gesture(GestureBeginRequest {
        key: k2,
        surface_id: SurfaceId(2),
        frame: 100,
        value: NormalizedValue::new(0.8)?,
        is_touch_held: true,
    })?;

    let offline_frames = arbiter.set_surface_online(SurfaceId(1), false, 200)?;
    assert_eq!(offline_frames.len(), 1);
    assert!(arbiter.active_lease(k1).is_none());
    assert!(arbiter.active_lease(k2).is_some());

    arbiter.record_heartbeat(SurfaceId(2), 5000)?;
    let none_expired = arbiter.sweep_expired_gestures(12_000)?;
    assert!(none_expired.is_empty());

    let expired = arbiter.sweep_expired_gestures(16_000)?;
    assert_eq!(expired.len(), 1);
    assert_eq!(expired[0].key, k2);
    assert_eq!(expired[0].phase, GesturePhase::TimedOut);
    assert_eq!(arbiter.active_lease_count(), 0);
    assert!(arbiter.run_health_audit(16_000).is_healthy);
    Ok(())
}

#[test]
fn test_coalescing_and_force_emit_end() -> Result<(), GestureEpochError> {
    let mut policy = ArbitrationPolicy::balanced();
    policy.coalesce_min_delta = 0.05;
    let mut arbiter = make_arbiter(policy)?;
    let key = ParameterKey::new(100, 1);

    let start = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(1),
        frame: 10,
        value: NormalizedValue::new(0.5)?,
        is_touch_held: true,
    })?;
    let gid = start.granted_gesture_id;
    assert!(gid.is_some());

    if let Some(gesture_id) = gid {
        let coalesced = arbiter.update_gesture(GestureUpdateRequest {
            key,
            surface_id: SurfaceId(1),
            gesture_id,
            epoch: start.active_epoch,
            frame: 20,
            value: NormalizedValue::new(0.52)?,
            force_emit: false,
        })?;
        assert_eq!(coalesced.outcome, ConflictOutcome::Coalesced);
        assert!(coalesced.emitted_frame.is_none());

        let emitted = arbiter.update_gesture(GestureUpdateRequest {
            key,
            surface_id: SurfaceId(1),
            gesture_id,
            epoch: start.active_epoch,
            frame: 30,
            value: NormalizedValue::new(0.58)?,
            force_emit: false,
        })?;
        assert_eq!(emitted.outcome, ConflictOutcome::Accepted);
        assert!(emitted.emitted_frame.is_some());

        let ended = arbiter.end_gesture(GestureEndRequest {
            key,
            surface_id: SurfaceId(1),
            gesture_id,
            epoch: start.active_epoch,
            frame: 40,
            final_value: NormalizedValue::new(0.59)?,
            cancel: false,
        })?;
        assert!(ended.emitted_frame.is_some());
    }
    assert_eq!(arbiter.metrics().total_coalesced, 1);
    assert_eq!(arbiter.write_log().len(), 3);
    Ok(())
}

#[test]
fn test_quota_and_monotonic_frame_enforcement() -> Result<(), GestureEpochError> {
    let mut policy = ArbitrationPolicy::balanced();
    policy.max_active_gestures_per_surface = 1;
    policy.max_total_active_gestures = 2;
    let mut arbiter = make_arbiter(policy)?;
    let k1 = ParameterKey::new(100, 1);
    let k2 = ParameterKey::new(100, 2);

    let _ = arbiter.begin_gesture(GestureBeginRequest {
        key: k1,
        surface_id: SurfaceId(1),
        frame: 100,
        value: NormalizedValue::new(0.5)?,
        is_touch_held: true,
    })?;
    let over_quota = arbiter.begin_gesture(GestureBeginRequest {
        key: k2,
        surface_id: SurfaceId(1),
        frame: 110,
        value: NormalizedValue::new(0.6)?,
        is_touch_held: true,
    })?;
    assert_eq!(over_quota.outcome, ConflictOutcome::RejectedQuotaExceeded);

    let backwards = arbiter.record_heartbeat(SurfaceId(1), 50);
    assert!(matches!(
        backwards,
        Err(GestureEpochError::FrameNotMonotonic {
            previous_frame: 110,
            incoming_frame: 50
        })
    ));
    Ok(())
}

#[test]
fn test_snapshot_roundtrip_and_tamper_detection() -> Result<(), GestureEpochError> {
    let mut arbiter = make_arbiter(ArbitrationPolicy::balanced())?;
    let key = ParameterKey::new(100, 1);

    let start = arbiter.begin_gesture(GestureBeginRequest {
        key,
        surface_id: SurfaceId(1),
        frame: 100,
        value: NormalizedValue::new(0.75)?,
        is_touch_held: true,
    })?;
    let _ = arbiter.set_parameter_lock(key, Some(SurfaceId(1)), 120)?;
    if let Some(gesture_id) = start.granted_gesture_id {
        let _ = arbiter.end_gesture(GestureEndRequest {
            key,
            surface_id: SurfaceId(1),
            gesture_id,
            epoch: start.active_epoch,
            frame: 150,
            final_value: NormalizedValue::new(0.8)?,
            cancel: false,
        })?;
    }

    let snap = arbiter.export_snapshot();
    assert!(GestureEpochArbiter::verify_snapshot(&snap).is_ok());

    let mut tampered = snap.clone();
    tampered.parameter_values.insert(key, 123456);
    let err = GestureEpochArbiter::verify_snapshot(&tampered);
    assert!(matches!(
        err,
        Err(GestureEpochError::SnapshotChecksumMismatch { .. })
    ));

    let mut fresh = make_arbiter(ArbitrationPolicy::balanced())?;
    fresh.restore_snapshot(&snap)?;
    assert_eq!(fresh.current_value(key), Some(NormalizedValue::new(0.8)?));
    assert_eq!(fresh.current_epoch(key), GestureEpoch(2));
    assert!(fresh.run_health_audit(150).is_healthy);
    Ok(())
}
