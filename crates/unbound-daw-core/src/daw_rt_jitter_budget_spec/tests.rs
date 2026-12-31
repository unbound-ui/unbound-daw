use super::{
    RtCallbackSampleWindow, RtJitterBudgetError, RtJitterObservation, RtJitterProfile,
    RtJitterVerdict, RtSafetyCounters, RtTrackTier, RtViolationCode, commercial_rt_jitter_profiles,
    evaluate_commercial_matrix, evaluate_rt_jitter_budget, find_commercial_rt_profile,
};

fn build_linear_window(
    count: usize,
    base_us: f64,
    step_us: f64,
) -> Result<RtCallbackSampleWindow, RtJitterBudgetError> {
    let mut values = Vec::with_capacity(count);
    for idx in 0..count {
        values.push(base_us + (idx as f64) * step_us);
    }
    RtCallbackSampleWindow::from_durations_us(&values)
}

#[test]
fn commercial_presets_match_expected_matrix() -> Result<(), RtJitterBudgetError> {
    let profiles = commercial_rt_jitter_profiles();
    assert_eq!(profiles.len(), 6);

    let p441 = find_commercial_rt_profile(44_100, 128)?;
    assert!((p441.hardware_period_us - 2_902.0).abs() < 1e-6);
    assert!((p441.rtf_32_limit - 0.25).abs() < 1e-6);
    assert!((p441.rtf_64_limit - 0.45).abs() < 1e-6);
    assert!((p441.p99_us_limit_64 - 1_350.0).abs() < 1e-6);
    assert!((p441.max_us_limit_64 - 1_900.0).abs() < 1e-6);

    let p48_64 = find_commercial_rt_profile(48_000, 64)?;
    assert!((p48_64.hardware_period_us - 1_333.0).abs() < 1e-6);
    assert!((p48_64.rtf_64_limit - 0.55).abs() < 1e-6);
    assert!(p48_64.headroom_us_at_max() > 300.0);

    let p96_64 = find_commercial_rt_profile(96_000, 64)?;
    assert!((p96_64.hardware_period_us - 667.0).abs() < 1e-6);
    assert!((p96_64.rtf_64_limit - 0.80).abs() < 1e-6);
    assert!(p96_64.deadline_utilization_at_max() < 0.90);

    let missing = find_commercial_rt_profile(192_000, 32);
    assert!(matches!(
        missing,
        Err(RtJitterBudgetError::UnsupportedPreset {
            sample_rate_hz: 192_000,
            buffer_frames: 32
        })
    ));
    Ok(())
}

#[test]
fn track_tier_conversion_checks_bounds() -> Result<(), RtJitterBudgetError> {
    assert_eq!(RtTrackTier::from_track_count(32)?, RtTrackTier::Tracks32);
    assert_eq!(RtTrackTier::from_track_count(64)?, RtTrackTier::Tracks64);
    assert_eq!(RtTrackTier::Tracks32.track_count(), 32);
    assert_eq!(RtTrackTier::Tracks64.track_count(), 64);

    let err = RtTrackTier::from_track_count(128);
    assert!(matches!(
        err,
        Err(RtJitterBudgetError::InvalidTrackCount { track_count: 128 })
    ));
    Ok(())
}

#[test]
fn profile_validation_rejects_inconsistent_bounds() {
    let bad_order = RtJitterProfile::new(
        "非法档位".to_string(),
        48_000,
        128,
        2_667.0,
        0.30,
        0.50,
        1_900.0,
        1_800.0,
        3.0,
        3,
        0,
        0,
        5.0,
    );
    assert!(matches!(
        bad_order,
        Err(RtJitterBudgetError::InconsistentBudgetOrdering { .. })
    ));

    let bad_name = RtJitterProfile::new(
        "   ".to_string(),
        48_000,
        128,
        2_667.0,
        0.30,
        0.50,
        1_200.0,
        1_800.0,
        3.0,
        3,
        0,
        0,
        5.0,
    );
    assert!(matches!(
        bad_name,
        Err(RtJitterBudgetError::InvalidProfileName { .. })
    ));

    let bad_ratio = RtJitterProfile::new(
        "超限比例".to_string(),
        48_000,
        128,
        2_667.0,
        1.20,
        1.25,
        1_200.0,
        1_800.0,
        3.0,
        3,
        0,
        0,
        5.0,
    );
    assert!(matches!(
        bad_ratio,
        Err(RtJitterBudgetError::InvalidDeadlineRatio { .. })
    ));
}

#[test]
fn sample_window_statistics_and_errors() -> Result<(), RtJitterBudgetError> {
    let empty = RtCallbackSampleWindow::from_durations_us(&[]);
    assert!(matches!(empty, Err(RtJitterBudgetError::EmptySampleWindow)));

    let neg = RtCallbackSampleWindow::from_durations_us(&[10.0, -1.0]);
    assert!(matches!(
        neg,
        Err(RtJitterBudgetError::NegativeMetric { .. })
    ));

    let nan = RtCallbackSampleWindow::from_durations_us(&[f64::NAN]);
    assert!(matches!(
        nan,
        Err(RtJitterBudgetError::NonFiniteMetric { .. })
    ));

    let window = build_linear_window(101, 100.0, 2.0)?;
    assert_eq!(window.count(), 101);
    assert!((window.min_us() - 100.0).abs() < 1e-6);
    assert!((window.p50_us() - 200.0).abs() < 1e-6);
    assert!((window.p95_us() - 290.0).abs() < 1e-6);
    assert!((window.p99_us() - 298.0).abs() < 1e-6);
    assert!((window.max_us() - 300.0).abs() < 1e-6);
    assert!((window.worst_case_jitter_us() - 100.0).abs() < 1e-6);
    assert!(window.std_dev_us() > 0.0);
    assert_eq!(window.deadline_miss_count(295.0)?, 3);
    Ok(())
}

#[test]
fn evaluation_passes_clean_realtime_run() -> Result<(), RtJitterBudgetError> {
    let profile = find_commercial_rt_profile(48_000, 128)?;
    let window = build_linear_window(100, 420.0, 3.0)?;
    let safety = RtSafetyCounters::default();

    let report = evaluate_rt_jitter_budget(&profile, RtTrackTier::Tracks64, &window, &safety)?;
    assert_eq!(report.verdict, RtJitterVerdict::Pass);
    assert!(report.passed());
    assert!(report.violations.is_empty());
    assert!(report.margin_to_max_us > 1_000.0);
    assert!(report.summary_zh().contains("通过"));
    Ok(())
}

#[test]
fn evaluation_reports_all_violation_categories() -> Result<(), RtJitterBudgetError> {
    let profile = find_commercial_rt_profile(48_000, 64)?;
    let mut values = vec![120.0; 98];
    values.push(950.0);
    values.push(1_400.0);
    let window = RtCallbackSampleWindow::from_durations_us(&values)?;
    let safety = RtSafetyCounters {
        alloc_calls: 2,
        alloc_bytes: 512,
        dealloc_calls: 1,
        dealloc_bytes: 256,
        lock_contention_count: 3,
        xrun_count: 1,
        nan_inf_count: 4,
        clip_sample_count: 2,
        max_consecutive_swap_deferred: 5,
        rss_growth_percent: 8.5,
    };

    let report = evaluate_rt_jitter_budget(&profile, RtTrackTier::Tracks32, &window, &safety)?;
    assert_eq!(report.verdict, RtJitterVerdict::Fail);
    assert!(!report.passed());
    assert_eq!(report.deadline_miss_count, 1);
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::P99LatencyExceeded)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::WorstCaseLatencyExceeded)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::JitterRatioExceeded)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::XRunDetected)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::HeapAllocationDetected)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::LockContentionDetected)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::SwapBackpressureExceeded)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::NonFiniteAudioSampleDetected)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::ClipSampleDetected)
    );
    assert!(
        report
            .violation_counts_by_code
            .contains_key(&RtViolationCode::RssGrowthExceeded)
    );
    assert!(report.summary_zh().contains("失败"));
    Ok(())
}

#[test]
fn commercial_matrix_aggregates_pass_and_fail_counts() -> Result<(), RtJitterBudgetError> {
    let obs = vec![
        RtJitterObservation {
            sample_rate_hz: 44_100,
            buffer_frames: 128,
            track_tier: RtTrackTier::Tracks32,
            window: build_linear_window(50, 300.0, 2.0)?,
            safety: RtSafetyCounters::default(),
        },
        RtJitterObservation {
            sample_rate_hz: 96_000,
            buffer_frames: 64,
            track_tier: RtTrackTier::Tracks64,
            window: build_linear_window(50, 560.0, 2.0)?,
            safety: RtSafetyCounters::default(),
        },
    ];

    let matrix = evaluate_commercial_matrix(&obs)?;
    assert_eq!(matrix.reports.len(), 2);
    assert_eq!(matrix.pass_count, 1);
    assert_eq!(matrix.fail_count, 1);
    assert!(!matrix.all_passed());
    assert!(
        matrix
            .violation_totals
            .contains_key(&RtViolationCode::MeanRtfExceeded)
    );
    Ok(())
}
