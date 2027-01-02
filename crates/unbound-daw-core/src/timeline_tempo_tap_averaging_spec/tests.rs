use super::{
    TapRejectionReason, TapResetReason, TapTempoConfig, TapTempoError, TapTempoSession,
    bpm_to_interval_ms, compute_mad, compute_median, interval_ms_to_bpm,
};

fn assert_close(actual: f64, expected: f64, tolerance: f64) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tolerance,
        "actual={actual}, expected={expected}, diff={diff}, tolerance={tolerance}"
    );
}

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = TapTempoConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.min_bpm = 0.0;
    assert!(matches!(
        TapTempoSession::new(cfg.clone()),
        Err(TapTempoError::InvalidConfig { .. })
    ));

    cfg = TapTempoConfig::default();
    cfg.max_bpm = cfg.min_bpm;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.window_size = 1;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.min_taps_for_estimate = cfg.window_size + 2;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.timeout_ms = 0;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.outlier_ratio_low = 1.0;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.outlier_ratio_high = 0.9;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.mad_multiplier = 0.0;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.smoothing_alpha = 0.0;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.convergence_epsilon_bpm = -1.0;
    assert!(TapTempoSession::new(cfg).is_err());

    cfg = TapTempoConfig::default();
    cfg.convergence_streak_required = 0;
    assert!(TapTempoSession::new(cfg).is_err());
}

#[test]
fn error_messages_are_chinese_and_descriptive() {
    let err = TapTempoError::NonMonotonicTimestamp {
        previous_ms: 1_000,
        received_ms: 900,
    };
    let text = err.to_string();
    assert!(text.contains("打拍时间戳未递增"));
    assert!(text.contains("1000"));
    assert!(text.contains("900"));

    let interval_err = TapTempoError::InvalidInterval { interval_ms: 0 };
    assert!(interval_err.to_string().contains("打拍间隔无效"));
}

#[test]
fn helper_conversions_and_statistics_work() -> Result<(), String> {
    let bpm = interval_ms_to_bpm(500.0).ok_or_else(|| "期望得到 BPM".to_string())?;
    assert_close(bpm, 120.0, 1e-9);

    let ms = bpm_to_interval_ms(120.0).ok_or_else(|| "期望得到毫秒间隔".to_string())?;
    assert_close(ms, 500.0, 1e-9);

    assert!(interval_ms_to_bpm(0.0).is_none());
    assert!(bpm_to_interval_ms(-10.0).is_none());

    let values = [520.0, 480.0, 500.0, 510.0];
    let median = compute_median(&values).ok_or_else(|| "期望得到中位数".to_string())?;
    assert_close(median, 505.0, 1e-9);

    let mad = compute_mad(&values, median).ok_or_else(|| "期望得到中位绝对偏差".to_string())?;
    assert_close(mad, 10.0, 1e-9);

    assert!(compute_median(&[]).is_none());
    Ok(())
}

#[test]
fn steady_taps_converge_to_expected_bpm() -> Result<(), String> {
    let mut session = TapTempoSession::with_defaults().map_err(|e| e.to_string())?;
    let timestamps = [0_u64, 500, 1_000, 1_500, 2_000, 2_500];
    let outcomes = session
        .evaluate_batch(&timestamps)
        .map_err(|e| e.to_string())?;
    assert_eq!(outcomes.len(), 6);
    assert!(outcomes[0].observation.is_none());
    assert!(outcomes[0].snapshot.smoothed_bpm.is_none());

    let final_snap = session.snapshot();
    assert_eq!(final_snap.tap_count, 6);
    assert_eq!(final_snap.accepted_interval_count, 5);
    assert_eq!(final_snap.rejected_interval_count, 0);
    assert!(final_snap.converged);
    let smoothed = final_snap
        .smoothed_bpm
        .ok_or_else(|| "期望得到平滑 BPM".to_string())?;
    assert_close(smoothed, 120.0, 1e-6);
    Ok(())
}

#[test]
fn outlier_rejection_covers_range_ratio_and_mad() -> Result<(), String> {
    let mut cfg = TapTempoConfig::default();
    cfg.mad_multiplier = 1.5;
    let mut session = TapTempoSession::new(cfg).map_err(|e| e.to_string())?;

    let out_of_range = session
        .evaluate_batch(&[0_u64, 100])
        .map_err(|e| e.to_string())?;
    let obs = out_of_range[1]
        .observation
        .as_ref()
        .ok_or_else(|| "期望得到越界观测结果".to_string())?;
    assert!(!obs.accepted);
    assert_eq!(
        obs.rejection_reason,
        Some(TapRejectionReason::OutOfRangeBpm)
    );

    session.reset(TapResetReason::Manual);
    let _ = session
        .evaluate_batch(&[0_u64, 500, 1_000, 1_500])
        .map_err(|e| e.to_string())?;
    let ratio_outcome = session.record_tap(2_400).map_err(|e| e.to_string())?;
    let obs = ratio_outcome
        .observation
        .ok_or_else(|| "期望得到比例偏差观测结果".to_string())?;
    assert!(!obs.accepted);
    assert_eq!(
        obs.rejection_reason,
        Some(TapRejectionReason::RatioDeviation)
    );

    session.reset(TapResetReason::Manual);
    let _ = session
        .evaluate_batch(&[0_u64, 500, 1_005, 1_500, 2_005])
        .map_err(|e| e.to_string())?;
    let mad_outcome = session.record_tap(2_580).map_err(|e| e.to_string())?;
    let obs = mad_outcome
        .observation
        .ok_or_else(|| "期望得到偏差异常观测结果".to_string())?;
    assert!(!obs.accepted);
    assert_eq!(obs.rejection_reason, Some(TapRejectionReason::MadDeviation));

    let snap = session.snapshot();
    assert_eq!(
        snap.rejection_counts.get(&TapRejectionReason::MadDeviation),
        Some(&1)
    );
    Ok(())
}

#[test]
fn timeout_and_manual_reset_clear_state() -> Result<(), TapTempoError> {
    let mut session = TapTempoSession::with_defaults()?;
    let _ = session.evaluate_batch(&[0_u64, 500, 1_000, 1_500])?;
    assert_eq!(session.snapshot().accepted_interval_count, 3);

    let after_timeout = session.record_tap(4_500)?;
    assert_eq!(after_timeout.reset_triggered, Some(TapResetReason::Timeout));
    assert!(after_timeout.observation.is_none());
    assert_eq!(after_timeout.snapshot.tap_count, 1);
    assert_eq!(after_timeout.snapshot.window_interval_count, 0);
    assert_eq!(
        after_timeout.snapshot.last_reset_reason,
        Some(TapResetReason::Timeout)
    );

    let timed_out = session.check_timeout(7_500)?;
    assert!(timed_out);
    assert_eq!(session.snapshot().tap_count, 0);

    session.reset(TapResetReason::Manual);
    assert_eq!(
        session.snapshot().last_reset_reason,
        Some(TapResetReason::Manual)
    );
    Ok(())
}

#[test]
fn non_monotonic_timestamps_return_error() -> Result<(), TapTempoError> {
    let mut session = TapTempoSession::with_defaults()?;
    let _ = session.record_tap(1_000)?;
    let same = session.record_tap(1_000);
    assert!(matches!(
        same,
        Err(TapTempoError::NonMonotonicTimestamp {
            previous_ms: 1_000,
            received_ms: 1_000
        })
    ));
    let backwards = session.check_timeout(900);
    assert!(matches!(
        backwards,
        Err(TapTempoError::NonMonotonicTimestamp {
            previous_ms: 1_000,
            received_ms: 900
        })
    ));
    Ok(())
}

#[test]
fn sliding_window_caps_history_and_smoothly_tracks_drift() -> Result<(), String> {
    let mut cfg = TapTempoConfig::default();
    cfg.window_size = 4;
    cfg.smoothing_alpha = 0.5;
    let mut session = TapTempoSession::new(cfg).map_err(|e| e.to_string())?;

    let mut ts = 0_u64;
    let _ = session.record_tap(ts).map_err(|e| e.to_string())?;
    for _ in 0..6 {
        ts += 500;
        let _ = session.record_tap(ts).map_err(|e| e.to_string())?;
    }
    assert_eq!(session.snapshot().window_interval_count, 4);
    let before_bpm = session
        .snapshot()
        .smoothed_bpm
        .ok_or_else(|| "期望得到漂移前平滑 BPM".to_string())?;
    assert_close(before_bpm, 120.0, 1e-6);

    for _ in 0..2 {
        ts += 450;
        let _ = session.record_tap(ts).map_err(|e| e.to_string())?;
    }
    let after_snap = session.snapshot();
    assert_eq!(after_snap.window_interval_count, 4);
    let raw = after_snap
        .raw_mean_bpm
        .ok_or_else(|| "期望得到漂移后原始均值 BPM".to_string())?;
    let smoothed = after_snap
        .smoothed_bpm
        .ok_or_else(|| "期望得到漂移后平滑 BPM".to_string())?;
    assert!(smoothed > before_bpm);
    assert!(smoothed < raw);
    Ok(())
}
