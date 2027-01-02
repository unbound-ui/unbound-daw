use super::{
    AggregateDriftController, AggregateDriftError, AggregateSubDevice, ClockDomain,
    DriftCompAlgorithm, DriftCompConfig, DriftQualityTier, MasterSwitchReason, SubDeviceRole,
    compute_drift_ppm, compute_resample_ratio, estimate_compensation_latency_frames,
    is_supported_sample_rate,
};

fn make_device(
    id: &str,
    domain: ClockDomain,
    priority: u8,
    rate_hz: u32,
    hardware_locked: bool,
    jitter_ppm: f64,
) -> AggregateSubDevice {
    AggregateSubDevice {
        device_id: id.to_string(),
        display_name: format!("设备 {id}"),
        clock_domain: domain,
        role: SubDeviceRole::FollowerDriftComp,
        nominal_sample_rate_hz: rate_hz,
        measured_sample_rate_hz: f64::from(rate_hz),
        input_channels: 2,
        output_channels: 2,
        safety_offset_frames: 32,
        buffer_size_frames: 128,
        online: true,
        hardware_locked,
        clock_priority: priority,
        jitter_ppm,
    }
}

#[test]
fn test_supported_rates_and_drift_math() -> Result<(), AggregateDriftError> {
    assert!(is_supported_sample_rate(48_000));
    assert!(is_supported_sample_rate(96_000));
    assert!(!is_supported_sample_rate(12_345));

    let ppm = compute_drift_ppm(48_000, 48_004.8)?;
    assert!((ppm - 100.0).abs() < 0.01);

    let ratio = compute_resample_ratio(ppm);
    assert!((ratio - 1.0001).abs() < 1e-7);

    assert_eq!(
        estimate_compensation_latency_frames(DriftCompAlgorithm::None, DriftQualityTier::Mastering),
        0
    );
    assert!(
        estimate_compensation_latency_frames(
            DriftCompAlgorithm::WindowedSinc,
            DriftQualityTier::Mastering
        ) > estimate_compensation_latency_frames(
            DriftCompAlgorithm::PolyphaseCubic,
            DriftQualityTier::LowLatency
        )
    );
    Ok(())
}

#[test]
fn test_master_selection_prefers_priority_and_domain() -> Result<(), AggregateDriftError> {
    let devices = vec![
        make_device(
            "usb_mic",
            ClockDomain::InternalCrystal,
            1,
            48_000,
            false,
            8.0,
        ),
        make_device(
            "interface_a",
            ClockDomain::WordClockBnc,
            5,
            48_000,
            false,
            2.0,
        ),
        make_device("adat_box", ClockDomain::AdatOptical, 5, 48_000, true, 3.0),
    ];
    let config = DriftCompConfig::default_balanced();
    let ctrl = AggregateDriftController::new("agg-main", 48_000, config, devices)?;

    assert_eq!(ctrl.active_master_id(), "interface_a");
    assert_eq!(ctrl.total_compensated_devices(), 1);

    let snap = ctrl.snapshot();
    assert_eq!(snap.locked_device_ids.len(), 3);
    assert_eq!(
        snap.active_sub_devices.get("adat_box").map(|d| d.role),
        Some(SubDeviceRole::FollowerHardwareLocked)
    );
    Ok(())
}

#[test]
fn test_master_switch_hysteresis_and_history() -> Result<(), AggregateDriftError> {
    let devices = vec![
        make_device("dev_a", ClockDomain::WordClockBnc, 5, 48_000, false, 1.0),
        make_device("dev_b", ClockDomain::PtpNetwork, 4, 48_000, false, 1.5),
    ];
    let mut config = DriftCompConfig::default_balanced();
    config.switch_hysteresis_ms = 500;
    let mut ctrl = AggregateDriftController::new("agg-switch", 48_000, config, devices)?;

    let ev = ctrl.switch_master_clock("dev_b", MasterSwitchReason::UserRequested, 1_000_000_000)?;
    assert_eq!(ev.sequence, 1);
    assert_eq!(ev.previous_master_id.as_deref(), Some("dev_a"));
    assert_eq!(ev.new_master_id, "dev_b");
    assert_eq!(ctrl.active_master_id(), "dev_b");

    let err = ctrl.switch_master_clock("dev_a", MasterSwitchReason::UserRequested, 1_200_000_000);
    assert!(matches!(
        err,
        Err(AggregateDriftError::SwitchHysteresisActive { .. })
    ));

    let ev2 =
        ctrl.switch_master_clock("dev_a", MasterSwitchReason::UserRequested, 1_600_000_000)?;
    assert_eq!(ev2.sequence, 2);
    assert_eq!(ctrl.switch_history().len(), 2);
    Ok(())
}

#[test]
fn test_auto_failover_on_disconnect_and_jitter() -> Result<(), AggregateDriftError> {
    let devices = vec![
        make_device("m1", ClockDomain::WordClockBnc, 10, 48_000, false, 1.0),
        make_device("m2", ClockDomain::PtpNetwork, 8, 48_000, false, 2.0),
        make_device("m3", ClockDomain::InternalCrystal, 2, 48_000, false, 5.0),
    ];
    let config = DriftCompConfig::default_balanced();
    let mut ctrl = AggregateDriftController::new("agg-failover", 48_000, config, devices)?;

    let failover = ctrl.set_device_online("m1", false, 500_000_000)?;
    assert!(failover.is_some());
    assert_eq!(ctrl.active_master_id(), "m2");

    ctrl.update_device_jitter("m2", 80.0)?;
    let audit = ctrl.audit();
    assert!(audit.requires_master_failover);
    assert!(!audit.warnings.is_empty());

    let failover2 = ctrl.evaluate_auto_failover(900_000_000)?;
    assert_eq!(
        failover2.as_ref().map(|e| e.reason),
        Some(MasterSwitchReason::ExcessiveJitter)
    );
    assert_eq!(ctrl.active_master_id(), "m3");
    Ok(())
}

#[test]
fn test_drift_update_and_out_of_range_stall() -> Result<(), AggregateDriftError> {
    let devices = vec![
        make_device("master", ClockDomain::WordClockBnc, 9, 48_000, false, 1.0),
        make_device("slave", ClockDomain::InternalCrystal, 1, 48_000, false, 3.0),
    ];
    let config = DriftCompConfig::default_balanced();
    let mut ctrl = AggregateDriftController::new("agg-drift", 48_000, config, devices)?;

    let state = ctrl.update_measured_sample_rate("slave", 48_002.4, 4096)?;
    assert!(state.enabled);
    assert!((state.measured_drift_ppm - 50.0).abs() < 0.05);
    assert!(state.smoothed_ratio > 1.0);
    assert!(state.accumulated_drift_frames > 0.0);

    let err = ctrl.update_measured_sample_rate("slave", 48_050.0, 4096);
    assert!(matches!(
        err,
        Err(AggregateDriftError::DriftOutOfRange { .. })
    ));

    let after = ctrl.drift_state("slave");
    assert_eq!(after.map(|s| s.stall_events), Some(1));
    assert_eq!(after.map(|s| s.locked), Some(false));

    let master_err = ctrl.update_measured_sample_rate("master", 48_001.0, 4096);
    assert!(matches!(
        master_err,
        Err(AggregateDriftError::MasterCannotEnableDriftComp { .. })
    ));
    Ok(())
}

#[test]
fn test_validation_and_chinese_error_messages() {
    let bad_rate = AggregateDriftController::new(
        "agg-bad",
        44_000,
        DriftCompConfig::default_balanced(),
        vec![make_device(
            "a",
            ClockDomain::InternalCrystal,
            1,
            44_000,
            false,
            1.0,
        )],
    );
    let err = match bad_rate {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(err.contains("不支持的标称采样率"));

    let mut bad_cfg = DriftCompConfig::default_balanced();
    bad_cfg.smoothing_alpha = 2.0;
    let cfg_err = match bad_cfg.validate() {
        Ok(()) => String::new(),
        Err(e) => e.to_string(),
    };
    assert!(cfg_err.contains("漂移平滑系数"));
}
