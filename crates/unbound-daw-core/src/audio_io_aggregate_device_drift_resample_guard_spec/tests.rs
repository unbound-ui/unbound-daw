use super::*;

fn make_master(id: &str) -> DeviceSpec {
    DeviceSpec {
        device_id: id.to_string(),
        display_name: "主音频接口".to_string(),
        role: DeviceRole::Master,
        clock_source: ClockSourceKind::HardwareWordClock,
        nominal_rate_hz: 48_000,
        buffer_frames: 128,
        priority: 100,
        resampler_quality: ResampleQuality::WindowedSinc,
    }
}

fn make_follower(id: &str) -> DeviceSpec {
    DeviceSpec {
        device_id: id.to_string(),
        display_name: "从音频接口".to_string(),
        role: DeviceRole::Follower,
        clock_source: ClockSourceKind::UsbIsochronous,
        nominal_rate_hz: 48_000,
        buffer_frames: 128,
        priority: 50,
        resampler_quality: ResampleQuality::CubicHermite,
    }
}

#[test]
fn policy_default_is_valid() {
    let policy = GuardPolicy::default();
    assert!(policy.validate().is_ok());
}

#[test]
fn policy_validation_rejects_invalid_bounds() {
    let mut bad = GuardPolicy::default();
    bad.deadband_ppm = 150.0;
    bad.warning_ppm = 100.0;
    assert!(matches!(
        bad.validate(),
        Err(DriftGuardError::InvalidPolicy { .. })
    ));

    let mut bad_win = GuardPolicy::default();
    bad_win.window_capacity = 1;
    assert!(matches!(
        bad_win.validate(),
        Err(DriftGuardError::InvalidPolicy { .. })
    ));

    let mut bad_lock = GuardPolicy::default();
    bad_lock.min_samples_for_lock = bad_lock.window_capacity + 1;
    assert!(matches!(
        bad_lock.validate(),
        Err(DriftGuardError::InvalidPolicy { .. })
    ));
}

#[test]
fn device_registration_and_duplicate_master_guard() {
    let mut guard = AggregateDriftResampleGuard::new(GuardPolicy::default())
        .or_else(|_| Err(()))
        .ok();
    assert!(guard.is_some());
    if let Some(ref mut g) = guard {
        assert!(g.register_device(make_master("m1")).is_ok());
        assert!(matches!(
            g.register_device(make_master("m1")),
            Err(DriftGuardError::DuplicateDevice { .. })
        ));
        assert!(matches!(
            g.register_device(make_master("m2")),
            Err(DriftGuardError::InvalidPolicy { .. })
        ));
        assert!(g.register_device(make_follower("f1")).is_ok());
        assert_eq!(g.registered_device_ids().len(), 2);
    }
}

#[test]
fn ppm_and_ratio_helpers_roundtrip() {
    let ppm = 125.0;
    let ratio = ppm_to_resample_ratio(ppm);
    assert!((ratio - 1.000_125).abs() < 1e-12);
    let back = resample_ratio_to_ppm(ratio);
    assert!((back - ppm).abs() < 1e-6);
    assert_eq!(ppm_to_resample_ratio(f64::NAN), 1.0);
    assert_eq!(resample_ratio_to_ppm(-1.0), 0.0);
}

#[test]
fn slew_limit_bounds_step_change() {
    assert_eq!(apply_slew_limit(0.0, 200.0, 50.0), 50.0);
    assert_eq!(apply_slew_limit(0.0, -200.0, 50.0), -50.0);
    assert_eq!(apply_slew_limit(10.0, 30.0, 50.0), 30.0);
}

#[test]
fn adaptive_servo_tracks_and_compensates_drift() {
    let mut guard_res = AggregateDriftResampleGuard::new(GuardPolicy::default());
    assert!(guard_res.is_ok());
    if let Ok(ref mut g) = guard_res {
        assert!(g.register_device(make_master("m1")).is_ok());
        assert!(g.register_device(make_follower("f1")).is_ok());

        let base_ts = 1_000_000_000_u64;
        let d0 = g.ingest_observation(ClockObservation {
            device_id: "f1".to_string(),
            timestamp_ns: base_ts,
            cumulative_frames: 0,
            buffer_fill_frames: 64,
            xrun_detected: false,
        });
        assert!(d0.is_ok());

        let mut cum = 0_u64;
        let mut ts = base_ts;
        let mut last_applied = 0.0;
        for step in 1..=6 {
            ts += 1_000_000_000_u64;
            cum += 48_006;
            let res = g.ingest_observation(ClockObservation {
                device_id: "f1".to_string(),
                timestamp_ns: ts,
                cumulative_frames: cum,
                buffer_fill_frames: 64,
                xrun_detected: false,
            });
            assert!(res.is_ok(), "第 {step} 步观测失败");
            if let Ok(dec) = res {
                assert_eq!(dec.action, DriftActionKind::AdjustRatio);
                assert!(dec.applied_ppm < 0.0);
                assert!(dec.resample_ratio < 1.0);
                last_applied = dec.applied_ppm;
            }
        }
        assert!(last_applied < -20.0);
    }
}

#[test]
fn locked_within_deadband_after_min_samples() {
    let mut policy = GuardPolicy::default();
    policy.min_samples_for_lock = 3;
    let mut guard_res = AggregateDriftResampleGuard::new(policy);
    assert!(guard_res.is_ok());
    if let Ok(ref mut g) = guard_res {
        assert!(g.register_device(make_master("m1")).is_ok());
        assert!(g.register_device(make_follower("f1")).is_ok());

        for i in 0..=4_u64 {
            let res = g.ingest_observation(ClockObservation {
                device_id: "f1".to_string(),
                timestamp_ns: i * 1_000_000_000 + 1,
                cumulative_frames: i * 48_000,
                buffer_fill_frames: 64,
                xrun_detected: false,
            });
            assert!(res.is_ok());
            if i == 4 {
                if let Ok(dec) = res {
                    assert_eq!(dec.health, DriftHealthState::Locked);
                    assert_eq!(dec.action, DriftActionKind::HoldNominal);
                }
            }
        }
    }
}

#[test]
fn consecutive_slips_trigger_quarantine() {
    let mut policy = GuardPolicy::default();
    policy.consecutive_slips_to_quarantine = 2;
    let mut guard_res = AggregateDriftResampleGuard::new(policy);
    assert!(guard_res.is_ok());
    if let Ok(ref mut g) = guard_res {
        assert!(g.register_device(make_master("m1")).is_ok());
        assert!(g.register_device(make_follower("f1")).is_ok());

        assert!(
            g.ingest_observation(ClockObservation {
                device_id: "f1".to_string(),
                timestamp_ns: 1_000_000_000,
                cumulative_frames: 0,
                buffer_fill_frames: 64,
                xrun_detected: false,
            })
            .is_ok()
        );

        let slip1 = g.ingest_observation(ClockObservation {
            device_id: "f1".to_string(),
            timestamp_ns: 2_000_000_000,
            cumulative_frames: 47_800,
            buffer_fill_frames: 64,
            xrun_detected: false,
        });
        assert!(matches!(
            slip1,
            Ok(GuardDecision {
                health: DriftHealthState::SlipDetected,
                action: DriftActionKind::InsertSilenceFrames,
                ..
            })
        ));

        let slip2 = g.ingest_observation(ClockObservation {
            device_id: "f1".to_string(),
            timestamp_ns: 3_000_000_000,
            cumulative_frames: 95_600,
            buffer_fill_frames: 64,
            xrun_detected: false,
        });
        assert!(matches!(
            slip2,
            Ok(GuardDecision {
                health: DriftHealthState::Quarantined,
                action: DriftActionKind::QuarantineDevice,
                ..
            })
        ));
    }
}

#[test]
fn promote_master_and_snapshot_summary() {
    let mut guard_res = AggregateDriftResampleGuard::new(GuardPolicy::default());
    assert!(guard_res.is_ok());
    if let Ok(ref mut g) = guard_res {
        assert!(g.register_device(make_master("m1")).is_ok());
        assert!(g.register_device(make_follower("f1")).is_ok());
        assert!(g.promote_master("f1").is_ok());
        let snap = g.snapshot();
        assert!(snap.is_ok());
        if let Ok(s) = snap {
            assert_eq!(s.master_id, "f1");
            assert_eq!(s.total_devices, 2);
        }
        assert!(g.reset_device_servo("m1").is_ok());
        assert!(g.unregister_device("m1").is_ok());
        assert!(g.events().len() >= 2);
    }
}

#[test]
fn non_monotonic_timestamp_is_rejected() {
    let mut guard_res = AggregateDriftResampleGuard::new(GuardPolicy::default());
    assert!(guard_res.is_ok());
    if let Ok(ref mut g) = guard_res {
        assert!(g.register_device(make_follower("f1")).is_ok());
        assert!(
            g.ingest_observation(ClockObservation {
                device_id: "f1".to_string(),
                timestamp_ns: 5_000_000_000,
                cumulative_frames: 100,
                buffer_fill_frames: 64,
                xrun_detected: false,
            })
            .is_ok()
        );
        let err = g.ingest_observation(ClockObservation {
            device_id: "f1".to_string(),
            timestamp_ns: 4_000_000_000,
            cumulative_frames: 200,
            buffer_fill_frames: 64,
            xrun_detected: false,
        });
        assert!(matches!(
            err,
            Err(DriftGuardError::NonMonotonicTimestamp { .. })
        ));
    }
}
