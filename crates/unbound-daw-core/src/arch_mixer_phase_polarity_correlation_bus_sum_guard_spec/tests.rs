use super::{
    BusPhaseControl, CancellationAlertKind, CancellationSeverity, ChannelPolarity, GuardThresholds,
    MixerBusSumGuard, PolarityGuardError, StereoSwapMode,
};

fn build_sine(frames: usize, freq_ratio: f64, phase_offset: f64) -> Vec<f64> {
    let two_pi = core::f64::consts::TAU;
    (0..frames)
        .map(|i| (two_pi * freq_ratio * i as f64 + phase_offset).sin())
        .collect()
}

#[test]
fn polarity_and_swap_frame_routing_works() {
    let mut ctrl = match BusPhaseControl::new("master") {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(ctrl.apply_frame(0.5, -0.25), (0.5, -0.25));

    ctrl.left_polarity = ChannelPolarity::Inverted;
    assert_eq!(ctrl.apply_frame(0.5, -0.25), (-0.5, -0.25));

    ctrl.swap_mode = StereoSwapMode::Swapped;
    assert_eq!(ctrl.apply_frame(0.5, -0.25), (0.25, 0.5));

    ctrl.left_polarity = ChannelPolarity::Normal;
    ctrl.right_polarity = ChannelPolarity::Normal;
    ctrl.swap_mode = StereoSwapMode::MonoLeftOnly;
    assert_eq!(ctrl.apply_frame(0.4, -0.8), (0.4, 0.4));

    ctrl.swap_mode = StereoSwapMode::MonoRightOnly;
    assert_eq!(ctrl.apply_frame(0.4, -0.8), (-0.8, -0.8));

    ctrl.swap_mode = StereoSwapMode::Normal;
    ctrl.mono_sum_monitor = true;
    let (ml, mr) = ctrl.apply_frame(0.6, -0.2);
    assert!((ml - 0.2).abs() < 1e-12);
    assert!((mr - 0.2).abs() < 1e-12);
}

#[test]
fn threshold_validation_rejects_invalid_configs() {
    let mut bad = GuardThresholds::default();
    bad.correlation_warning = -0.9;
    assert!(matches!(
        MixerBusSumGuard::new(bad),
        Err(PolarityGuardError::InvalidThreshold(_))
    ));

    let mut bad_drop = GuardThresholds::default();
    bad_drop.sum_drop_warning_db = 1.0;
    assert!(matches!(
        MixerBusSumGuard::new(bad_drop),
        Err(PolarityGuardError::InvalidThreshold(_))
    ));

    let mut bad_floor = GuardThresholds::default();
    bad_floor.min_rms_floor = 0.0;
    assert!(matches!(
        MixerBusSumGuard::new(bad_floor),
        Err(PolarityGuardError::InvalidThreshold(_))
    ));
}

#[test]
fn in_phase_stereo_is_safe_with_zero_loss() {
    let mut guard = MixerBusSumGuard::with_defaults();
    let ctrl = match BusPhaseControl::new("bus-a") {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!(guard.register_bus(ctrl).is_ok());

    let sig = build_sine(256, 0.05, 0.0);
    let report = match guard.process_and_evaluate("bus-a", &sig, &sig) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!((report.correlation - 1.0).abs() < 1e-9);
    assert!(report.sum_loss_db.abs() < 1e-6);
    assert_eq!(report.severity, CancellationSeverity::Safe);
    assert!(report.alerts.is_empty());
    assert!(guard.active_alert_buses().is_empty());
}

#[test]
fn inverted_right_triggers_critical_cancellation_and_suggests_fix() {
    let mut guard = MixerBusSumGuard::with_defaults();
    let ctrl = match BusPhaseControl::new("bus-drum") {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!(guard.register_bus(ctrl).is_ok());

    let left = build_sine(256, 0.04, 0.0);
    let right: Vec<f64> = left.iter().map(|v| -v).collect();

    let report = match guard.process_and_evaluate("bus-drum", &left, &right) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!((report.correlation + 1.0).abs() < 1e-9);
    assert!(report.sum_loss_db <= -100.0);
    assert_eq!(report.severity, CancellationSeverity::Critical);
    assert!(
        report
            .alerts
            .iter()
            .any(|a| a.kind == CancellationAlertKind::PhaseCancellationComplete)
    );
    assert!(
        report
            .alerts
            .iter()
            .any(|a| a.kind == CancellationAlertKind::MonoSumEnergyLoss)
    );
    assert!(guard.critical_buses().contains("bus-drum"));

    let suggestion = match guard.suggest_polarity_fix("bus-drum", &left, &right) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert_eq!(suggestion.0, ChannelPolarity::Normal);
    assert_eq!(suggestion.1, ChannelPolarity::Inverted);
    assert!((suggestion.2 - 1.0).abs() < 1e-9);

    assert!(
        guard
            .set_polarity("bus-drum", suggestion.0, suggestion.1)
            .is_ok()
    );
    let fixed = match guard.process_and_evaluate("bus-drum", &left, &right) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!((fixed.correlation - 1.0).abs() < 1e-9);
    assert!(fixed.sum_loss_db.abs() < 1e-6);
    assert!(fixed.asymmetric_polarity);
}

#[test]
fn swap_with_asymmetric_polarity_and_acknowledge_lifecycle() {
    let mut guard = MixerBusSumGuard::with_defaults();
    let ctrl = match BusPhaseControl::new("bus-gtr") {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!(guard.register_bus(ctrl).is_ok());
    assert!(
        guard
            .set_swap_mode("bus-gtr", StereoSwapMode::Swapped)
            .is_ok()
    );
    assert!(matches!(
        guard.toggle_right_polarity("bus-gtr"),
        Ok(ChannelPolarity::Inverted)
    ));

    let sig = build_sine(128, 0.06, 0.2);
    let report = match guard.process_and_evaluate("bus-gtr", &sig, &sig) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!(report.swap_active);
    assert!(report.asymmetric_polarity);
    assert!(
        report
            .alerts
            .iter()
            .any(|a| a.kind == CancellationAlertKind::SwapWithAsymmetricPolarity)
    );
    assert!(guard.active_alert_buses().contains("bus-gtr"));

    assert!(guard.acknowledge_bus_alert("bus-gtr").is_ok());
    assert!(guard.active_alert_buses().is_empty());

    let summary = guard.summary_report();
    assert_eq!(summary.total_buses, 1);
    assert_eq!(summary.critical_count, 1);
    assert_eq!(summary.acknowledged_count, 1);

    assert!(guard.clear_bus_acknowledgement("bus-gtr").is_ok());
    assert!(guard.active_alert_buses().contains("bus-gtr"));
}

#[test]
fn silence_and_buffer_validation_errors_are_chinese() {
    let mut guard = MixerBusSumGuard::with_defaults();
    let ctrl = match BusPhaseControl::new("bus-vox") {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!(guard.register_bus(ctrl).is_ok());

    let zeros = vec![0.0; 64];
    let silent = match guard.process_and_evaluate("bus-vox", &zeros, &zeros) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!(silent.is_silent);
    assert_eq!(silent.severity, CancellationSeverity::Safe);

    let err_len = guard.process_and_evaluate("bus-vox", &[0.1, 0.2], &[0.1]);
    assert!(matches!(
        err_len,
        Err(PolarityGuardError::SampleLengthMismatch { left: 2, right: 1 })
    ));

    let err_empty = guard.process_and_evaluate("bus-vox", &[], &[]);
    assert!(matches!(
        err_empty,
        Err(PolarityGuardError::InvalidFrameCount)
    ));

    let err_nan = guard.process_and_evaluate("bus-vox", &[f64::NAN], &[0.0]);
    assert!(matches!(
        err_nan,
        Err(PolarityGuardError::InvalidSampleValue)
    ));
    if let Err(e) = err_nan {
        assert!(e.to_string().contains("非有限"));
    }

    let dup = match BusPhaseControl::new("bus-vox") {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误：{}", err);
            return;
        }
    };
    assert!(matches!(
        guard.register_bus(dup),
        Err(PolarityGuardError::DuplicateBusId(_))
    ));
    assert!(matches!(
        BusPhaseControl::new("   "),
        Err(PolarityGuardError::EmptyBusId)
    ));
}
