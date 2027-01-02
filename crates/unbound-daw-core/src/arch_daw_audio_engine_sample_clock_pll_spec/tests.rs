use super::{
    BufferTrimAction, ClockDomainRole, ClockObservation, DriftSeverity, PllLockState,
    SampleClockPllConfig, SampleClockPllController, SampleClockPllError,
};

fn build_obs(
    device_id: &str,
    timestamp_ns: u64,
    observed_frames: u64,
    buffer_fill_frames: u32,
    dropout_detected: bool,
) -> ClockObservation {
    ClockObservation {
        device_id: device_id.to_owned(),
        timestamp_ns,
        observed_frames,
        buffer_fill_frames,
        callback_jitter_ns: 12_000,
        dropout_detected,
    }
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = SampleClockPllConfig::default_48k_256();
    cfg.nominal_sample_rate_hz = 0;
    assert!(matches!(
        SampleClockPllController::new(cfg),
        Err(SampleClockPllError::InvalidNominalSampleRate(0))
    ));

    let mut cfg = SampleClockPllConfig::default_48k_256();
    cfg.buffer_frames = 0;
    assert!(matches!(
        SampleClockPllController::new(cfg),
        Err(SampleClockPllError::InvalidBufferFrames(0))
    ));

    let mut cfg = SampleClockPllConfig::default_48k_256();
    cfg.ring_capacity_frames = 128;
    assert!(matches!(
        SampleClockPllController::new(cfg),
        Err(SampleClockPllError::InvalidRingCapacity { .. })
    ));

    let mut cfg = SampleClockPllConfig::default_48k_256();
    cfg.target_fill_frames = cfg.ring_capacity_frames;
    assert!(matches!(
        SampleClockPllController::new(cfg),
        Err(SampleClockPllError::InvalidTargetFillFrames { .. })
    ));

    let mut cfg = SampleClockPllConfig::default_48k_256();
    cfg.proportional_gain = 0.0;
    cfg.integral_gain = 0.0;
    assert!(matches!(
        SampleClockPllController::new(cfg),
        Err(SampleClockPllError::InvalidGains)
    ));

    let mut cfg = SampleClockPllConfig::default_48k_256();
    cfg.smoothing_alpha = 0.0;
    assert!(matches!(
        SampleClockPllController::new(cfg),
        Err(SampleClockPllError::InvalidSmoothingAlpha(_))
    ));

    let mut cfg = SampleClockPllConfig::default_48k_256();
    cfg.max_drift_ppm = -10.0;
    assert!(matches!(
        SampleClockPllController::new(cfg),
        Err(SampleClockPllError::InvalidMaxDriftPpm(_))
    ));

    let mut cfg = SampleClockPllConfig::default_48k_256();
    cfg.lock_consecutive_blocks = 0;
    assert!(matches!(
        SampleClockPllController::new(cfg),
        Err(SampleClockPllError::InvalidLockThreshold)
    ));
}

#[test]
fn error_messages_use_simplified_chinese() {
    let err = SampleClockPllError::UnknownDevice("usb-dac".to_owned());
    let text = err.to_string();
    assert!(text.contains("未注册"));
    assert!(text.contains("usb-dac"));

    let err = SampleClockPllError::NonMonotonicTimestamp {
        previous_ns: 200,
        current_ns: 100,
    };
    assert!(err.to_string().contains("非单调递增"));
}

#[test]
fn device_lifecycle_register_duplicate_and_unregister() {
    let cfg = SampleClockPllConfig::default_48k_256();
    let mut ctrl = match SampleClockPllController::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        ctrl.register_device("  ", ClockDomainRole::Follower)
            .is_err()
    );
    assert!(
        ctrl.register_device("dev-a", ClockDomainRole::Follower)
            .is_ok()
    );
    assert!(ctrl.has_device("dev-a"));
    assert!(matches!(
        ctrl.register_device("dev-a", ClockDomainRole::Master),
        Err(SampleClockPllError::DuplicateDevice(_))
    ));
    assert_eq!(ctrl.device_ids(), vec!["dev-a".to_owned()]);
    assert!(ctrl.unregister_device("dev-a").is_ok());
    assert!(!ctrl.has_device("dev-a"));
    assert!(matches!(
        ctrl.unregister_device("dev-a"),
        Err(SampleClockPllError::UnknownDevice(_))
    ));
}

#[test]
fn rejects_non_monotonic_timestamp_and_buffer_overrun() {
    let cfg = SampleClockPllConfig::default_48k_256();
    let cap = cfg.ring_capacity_frames;
    let target = cfg.target_fill_frames;
    let mut ctrl = match SampleClockPllController::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        ctrl.register_device("dev-1", ClockDomainRole::Follower)
            .is_ok()
    );

    let obs1 = build_obs("dev-1", 10_000_000, 480, target, false);
    assert!(ctrl.process_observation(&obs1).is_ok());

    let obs_back = build_obs("dev-1", 10_000_000, 480, target, false);
    assert!(matches!(
        ctrl.process_observation(&obs_back),
        Err(SampleClockPllError::NonMonotonicTimestamp { .. })
    ));

    let obs_overrun = build_obs("dev-1", 20_000_000, 480, cap + 1, false);
    assert!(matches!(
        ctrl.process_observation(&obs_overrun),
        Err(SampleClockPllError::BufferOverrun { .. })
    ));
}

#[test]
fn pll_converges_from_acquiring_to_locked() {
    let cfg = SampleClockPllConfig::default_48k_256();
    let target = cfg.target_fill_frames;
    let mut ctrl = match SampleClockPllController::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        ctrl.register_device("follower-1", ClockDomainRole::Follower)
            .is_ok()
    );

    let mut last_state = PllLockState::Unlocked;
    for i in 0..4u64 {
        let obs = build_obs("follower-1", 10_000_000 * (i + 1), 480, target, false);
        let report = match ctrl.process_observation(&obs) {
            Ok(r) => r,
            Err(e) => {
                assert!(e.to_string().is_empty());
                return;
            }
        };
        if i < 3 {
            assert_eq!(report.state, PllLockState::Acquiring);
        } else {
            assert_eq!(report.state, PllLockState::Locked);
        }
        assert_eq!(report.severity, DriftSeverity::Nominal);
        assert_eq!(report.trim_action, BufferTrimAction::None);
        last_state = report.state;
    }
    assert_eq!(last_state, PllLockState::Locked);
}

#[test]
fn estimates_positive_drift_ppm_and_drops_excess_frames() {
    let cfg = SampleClockPllConfig::default_48k_256();
    let target = cfg.target_fill_frames;
    let max_trim = cfg.max_trim_frames_per_block;
    let mut ctrl = match SampleClockPllController::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        ctrl.register_device("dac-fast", ClockDomainRole::Follower)
            .is_ok()
    );

    let obs1 = build_obs("dac-fast", 1_000_000_000, 48_000, target, false);
    assert!(ctrl.process_observation(&obs1).is_ok());

    let obs2 = build_obs("dac-fast", 2_000_000_000, 48_012, target + 40, false);
    let report = match ctrl.process_observation(&obs2) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!((report.estimated_drift_ppm - 250.0).abs() < 1.0);
    assert_eq!(report.trim_action, BufferTrimAction::DropFrames(max_trim));
    assert_eq!(report.estimated_fill_after_trim, target + 40 - max_trim);
    assert!(report.resample_ratio < 1.0);
}

#[test]
fn inserts_frames_on_underrun_and_adjusts_in_deadband() {
    let cfg = SampleClockPllConfig::default_48k_256();
    let target = cfg.target_fill_frames;
    let mut ctrl = match SampleClockPllController::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        ctrl.register_device("dac-slow", ClockDomainRole::Follower)
            .is_ok()
    );

    let obs1 = build_obs("dac-slow", 1_000_000_000, 48_000, target, false);
    assert!(ctrl.process_observation(&obs1).is_ok());

    let obs2 = build_obs("dac-slow", 2_000_000_000, 47_988, target - 12, false);
    let report = match ctrl.process_observation(&obs2) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(report.trim_action, BufferTrimAction::InsertFrames(8));
    assert_eq!(report.estimated_fill_after_trim, target - 4);
    assert!(report.resample_ratio > 1.0);

    let obs3 = build_obs("dac-slow", 3_000_000_000, 47_990, target, false);
    let report3 = match ctrl.process_observation(&obs3) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(matches!(
        report3.trim_action,
        BufferTrimAction::ResampleAdjust { .. }
    ));
}

#[test]
fn clamps_extreme_drift_and_triggers_emergency_reset() {
    let cfg = SampleClockPllConfig::default_48k_256();
    let target = cfg.target_fill_frames;
    let max_ppm = cfg.max_drift_ppm;
    let mut ctrl = match SampleClockPllController::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        ctrl.register_device("dac-jump", ClockDomainRole::Follower)
            .is_ok()
    );

    let obs1 = build_obs("dac-jump", 1_000_000_000, 48_000, target, false);
    assert!(ctrl.process_observation(&obs1).is_ok());

    let obs2 = build_obs("dac-jump", 2_000_000_000, 49_500, target + 700, false);
    let report = match ctrl.process_observation(&obs2) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!((report.estimated_drift_ppm - max_ppm).abs() < 1e-6);
    assert!(report.resync_triggered);
    assert_eq!(
        report.trim_action,
        BufferTrimAction::EmergencyReset {
            target_fill: target
        }
    );
    assert_eq!(report.estimated_fill_after_trim, target);
    assert_eq!(report.severity, DriftSeverity::Critical);
}

#[test]
fn holdover_transitions_to_fault_after_max_blocks() {
    let cfg = SampleClockPllConfig::default_48k_256();
    let target = cfg.target_fill_frames;
    let mut ctrl = match SampleClockPllController::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        ctrl.register_device("dac-drop", ClockDomainRole::Follower)
            .is_ok()
    );

    for i in 1..=3u64 {
        let obs = build_obs("dac-drop", 10_000_000 * i, 480, target, true);
        let report = match ctrl.process_observation(&obs) {
            Ok(r) => r,
            Err(e) => {
                assert!(e.to_string().is_empty());
                return;
            }
        };
        assert_eq!(report.state, PllLockState::Holdover);
    }

    let obs_fault = build_obs("dac-drop", 40_000_000, 480, target, true);
    let report_fault = match ctrl.process_observation(&obs_fault) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(report_fault.state, PllLockState::Fault);
    assert_eq!(report_fault.severity, DriftSeverity::Critical);

    assert!(ctrl.reset_device("dac-drop").is_ok());
    let snap = match ctrl.snapshot("dac-drop") {
        Ok(s) => s,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert_eq!(snap.state, PllLockState::Unlocked);
    assert_eq!(snap.dropout_count, 0);
}

#[test]
fn master_clock_keeps_unity_resample_ratio_and_diagnostics_aggregates() {
    let cfg = SampleClockPllConfig::default_48k_256();
    let target = cfg.target_fill_frames;
    let mut ctrl = match SampleClockPllController::new(cfg) {
        Ok(c) => c,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!(
        ctrl.register_device("master-0", ClockDomainRole::Master)
            .is_ok()
    );
    assert!(
        ctrl.register_device("sub-1", ClockDomainRole::Follower)
            .is_ok()
    );

    let obs_m = build_obs("master-0", 10_000_000, 480, target + 20, false);
    let report_m = match ctrl.process_observation(&obs_m) {
        Ok(r) => r,
        Err(e) => {
            assert!(e.to_string().is_empty());
            return;
        }
    };
    assert!((report_m.resample_ratio - 1.0).abs() < 1e-12);
    assert_eq!(report_m.trim_action, BufferTrimAction::None);

    assert!(matches!(
        ctrl.enter_holdover("sub-1"),
        Ok(PllLockState::Holdover)
    ));
    let diag = ctrl.diagnostics();
    assert_eq!(diag.total_devices, 2);
    assert_eq!(diag.holdover_devices, 1);
    assert!(diag.active_warning_devices.contains("sub-1"));
    assert_eq!(diag.devices.len(), 2);
}
