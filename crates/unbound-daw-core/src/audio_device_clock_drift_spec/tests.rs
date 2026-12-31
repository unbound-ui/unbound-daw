use super::{
    ClockDeviceRole, ClockDriftError, DeviceClockSnapshot, DriftAlertLevel, DriftSample,
    DriftWindowConfig, DriftWindowEstimator, DropInsertAction, DropInsertThresholds, Fnv1a64,
    PllBudgetConfig, PllStepState, SystemClockDriftSnapshot, compute_pi_pll_budget,
    drift_frames_per_second, estimate_ppm_offset, evaluate_drop_insert_safety,
    nominal_to_actual_hz, step_pi_pll,
};

fn assert_approx(actual: f64, target: f64, tol: f64) -> Result<(), String> {
    let diff = (actual - target).abs();
    if diff <= tol {
        Ok(())
    } else {
        Err(format!(
            "数值超出容差: actual={actual}, target={target}, diff={diff}, tol={tol}"
        ))
    }
}

#[test]
fn ppm_estimation_and_conversions_match_target() -> Result<(), String> {
    let ppm = estimate_ppm_offset(48_000.0, 48_002.4, 1.0).map_err(|e| e.to_string())?;
    assert_approx(ppm, 50.0, 1e-9)?;

    let actual_hz = nominal_to_actual_hz(48_000.0, 50.0).map_err(|e| e.to_string())?;
    assert_approx(actual_hz, 48_002.4, 1e-9)?;

    let drift_fps = drift_frames_per_second(48_000.0, -25.0).map_err(|e| e.to_string())?;
    assert_approx(drift_fps, -1.2, 1e-9)?;

    let err = estimate_ppm_offset(100.0, 100.0, 1.0);
    assert!(matches!(
        err,
        Err(ClockDriftError::InvalidSampleRate { .. })
    ));
    Ok(())
}

#[test]
fn sliding_window_regression_recovers_slope_with_outlier_rejection() -> Result<(), String> {
    let cfg = DriftWindowConfig::new(16, 48_000.0, 3.0, 4).map_err(|e| e.to_string())?;
    let mut estimator = DriftWindowEstimator::new(cfg);

    let true_ppm = 40.0;
    let true_slope = 48_000.0 * true_ppm / 1_000_000.0;

    for idx in 0..12 {
        let t = idx as f64 * 0.5;
        let offset = if idx == 6 {
            true_slope * t + 50.0
        } else {
            true_slope * t
        };
        let sample = DriftSample::new(t, offset).map_err(|e| e.to_string())?;
        estimator.push(sample).map_err(|e| e.to_string())?;
    }

    let reg = estimator.regress().map_err(|e| e.to_string())?;
    assert_eq!(reg.sample_count, 12);
    assert_eq!(reg.rejected_count, 1);
    assert_eq!(reg.inlier_count, 11);
    assert_approx(reg.estimated_ppm, true_ppm, 1e-3)?;
    assert_approx(reg.r_squared, 1.0, 1e-6)?;
    Ok(())
}

#[test]
fn sliding_window_rejects_non_monotonic_timestamp() -> Result<(), String> {
    let cfg = DriftWindowConfig::new(8, 48_000.0, 3.0, 4).map_err(|e| e.to_string())?;
    let mut estimator = DriftWindowEstimator::new(cfg);
    estimator
        .push(DriftSample::new(1.0, 0.0).map_err(|e| e.to_string())?)
        .map_err(|e| e.to_string())?;
    let dup = estimator.push(DriftSample::new(1.0, 0.5).map_err(|e| e.to_string())?);
    assert!(matches!(
        dup,
        Err(ClockDriftError::NonMonotonicTimestamp { .. })
    ));
    Ok(())
}

#[test]
fn pi_pll_budget_and_step_are_bounded_and_convergent() -> Result<(), String> {
    let cfg = PllBudgetConfig::new(2.0, 0.707, 0.005, 250.0).map_err(|e| e.to_string())?;
    let budget = compute_pi_pll_budget(cfg).map_err(|e| e.to_string())?;
    assert!(budget.kp > 0.0);
    assert!(budget.ki > 0.0);
    assert!(budget.phase_margin_deg > 45.0 && budget.phase_margin_deg < 90.0);

    let mut state = PllStepState::default();
    let ratio_pos = step_pi_pll(&budget, &mut state, 0.000_01).map_err(|e| e.to_string())?;
    assert!(ratio_pos > 1.0);
    assert!(state.control_ppm <= 250.0);

    let ratio_sat = step_pi_pll(&budget, &mut state, 0.05).map_err(|e| e.to_string())?;
    assert!(state.saturated);
    assert_approx(state.control_ppm, 250.0, 1e-9)?;
    assert_approx(ratio_sat, 1.00025, 1e-9)?;
    Ok(())
}

#[test]
fn pi_pll_budget_rejects_unstable_period() -> Result<(), String> {
    let cfg = PllBudgetConfig::new(20.0, 0.707, 0.05, 200.0).map_err(|e| e.to_string())?;
    let err = compute_pi_pll_budget(cfg);
    assert!(matches!(
        err,
        Err(ClockDriftError::LoopStabilityExceeded { .. })
    ));
    Ok(())
}

#[test]
fn drop_insert_thresholds_and_alert_levels() -> Result<(), String> {
    let th = DropInsertThresholds::studio_default();

    let normal = evaluate_drop_insert_safety(&th, 256, 256, 5.0, 0.0).map_err(|e| e.to_string())?;
    assert_eq!(normal.level, DriftAlertLevel::Normal);
    assert_eq!(normal.action, DropInsertAction::Hold);

    let notice =
        evaluate_drop_insert_safety(&th, 276, 256, 10.0, 0.0).map_err(|e| e.to_string())?;
    assert_eq!(notice.level, DriftAlertLevel::Notice);
    assert_eq!(notice.action, DropInsertAction::SlewAsrc);

    let insert =
        evaluate_drop_insert_safety(&th, 180, 256, 20.0, 0.0).map_err(|e| e.to_string())?;
    assert_eq!(insert.level, DriftAlertLevel::Warning);
    assert_eq!(insert.action, DropInsertAction::InsertFrames { frames: 76 });

    let drop = evaluate_drop_insert_safety(&th, 340, 256, 20.0, 0.0).map_err(|e| e.to_string())?;
    assert_eq!(drop.level, DriftAlertLevel::Warning);
    assert_eq!(drop.action, DropInsertAction::DropFrames { frames: 84 });

    let critical =
        evaluate_drop_insert_safety(&th, 600, 256, 320.0, 0.3).map_err(|e| e.to_string())?;
    assert_eq!(critical.level, DriftAlertLevel::Critical);
    assert_eq!(critical.action, DropInsertAction::ForceResync);
    Ok(())
}

#[test]
fn snapshot_checksum_is_order_independent_and_deterministic() -> Result<(), String> {
    let d1 = DeviceClockSnapshot {
        device_id: "usb-b".to_string(),
        role: ClockDeviceRole::FollowerAsrc,
        nominal_rate_hz: 48_000.0,
        estimated_ppm: 12.5,
        asrc_ratio: 1.0000125,
        fill_error_frames: 4,
        alert_level: DriftAlertLevel::Notice,
        dropped_frames_total: 0,
        inserted_frames_total: 0,
    };
    let d2 = DeviceClockSnapshot {
        device_id: "pcie-a".to_string(),
        role: ClockDeviceRole::Master,
        nominal_rate_hz: 48_000.0,
        estimated_ppm: 0.0,
        asrc_ratio: 1.0,
        fill_error_frames: 0,
        alert_level: DriftAlertLevel::Normal,
        dropped_frames_total: 0,
        inserted_frames_total: 0,
    };

    let s1 = SystemClockDriftSnapshot::build(7, 12.25, vec![d1.clone(), d2.clone()])
        .map_err(|e| e.to_string())?;
    let s2 = SystemClockDriftSnapshot::build(7, 12.25, vec![d2, d1]).map_err(|e| e.to_string())?;

    assert_eq!(s1.checksum_fnv1a64, s2.checksum_fnv1a64);
    assert_eq!(s1.checksum_hex().len(), 16);
    assert!(s1.verify_checksum());
    assert_eq!(s1.highest_alert_level(), DriftAlertLevel::Notice);

    let mut tampered = s1.clone();
    tampered.devices[0].fill_error_frames = 99;
    assert!(!tampered.verify_checksum());

    let mut hasher = Fnv1a64::new();
    hasher.update_bytes(b"");
    assert_eq!(hasher.finish(), 0xcbf29ce484222325);
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = ClockDriftError::EmptyDeviceId;
    let text = err.to_string();
    assert!(text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    assert_eq!(text, "音频接口标识不能为空");
}
