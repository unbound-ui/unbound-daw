use super::*;

#[test]
fn config_validation_rejects_invalid_parameters() {
    let mut cfg = TapTempoConfig::default_spec();
    assert!(cfg.validate().is_ok());

    cfg.window_capacity = 1;
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::InvalidWindowCapacity { capacity: 1 })
    ));

    cfg = TapTempoConfig::default_spec();
    cfg.window_capacity = 129;
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::InvalidWindowCapacity { capacity: 129 })
    ));

    cfg = TapTempoConfig::default_spec();
    cfg.timeout_ms = 0;
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::InvalidTimeoutMs { timeout_ms: 0 })
    ));

    cfg = TapTempoConfig::default_spec();
    cfg.min_bpm = 180.0;
    cfg.max_bpm = 120.0;
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::InvalidBpmBounds { .. })
    ));

    cfg = TapTempoConfig::default_spec();
    cfg.min_valid_intervals = 0;
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::InvalidMinValidIntervals { .. })
    ));

    cfg = TapTempoConfig::default_spec();
    cfg.weight_profile = WeightProfile::ExponentialRecency { decay_permille: 0 };
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::InvalidWeightProfile { .. })
    ));

    cfg = TapTempoConfig::default_spec();
    cfg.outlier_policy = OutlierPolicy::MedianDeviationRatio {
        max_deviation_ratio: -0.1,
    };
    assert!(matches!(
        cfg.validate(),
        Err(TapTempoError::InvalidOutlierThreshold { .. })
    ));
}

#[test]
fn error_display_messages_are_chinese() {
    let err = TapTempoError::InsufficientSamples {
        required: 3,
        actual: 1,
    };
    let text = err.to_string();
    assert!(text.contains("有效打拍间隔数量不足"));
    assert!(text.contains('3'));
    assert!(text.contains('1'));

    let dup = TapTempoError::DuplicateChannel {
        channel: String::from("主轨"),
    };
    assert!(dup.to_string().contains("已存在"));
}

#[test]
fn steady_tapping_converges_to_120_bpm() {
    let cfg = TapTempoConfig::default_spec();
    let mut win = match TapTempoWindow::new(cfg) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert_eq!(win.register_tap(1000), Ok(TapIngestOutcome::FirstTap));
    assert_eq!(win.current_bpm(), None);

    for step in 1..=5_u64 {
        let out = win.register_tap(1000 + step * 500);
        assert!(matches!(
            out,
            Ok(TapIngestOutcome::IntervalRecorded {
                interval_ms: 500,
                is_outlier: false,
                bpm_estimate: Some(_),
            })
        ));
    }

    let bpm = win.current_bpm().unwrap_or(0.0);
    assert!((bpm - 120.0).abs() < 1e-6);

    let snap = win.snapshot();
    assert_eq!(snap.stats.accepted_count, 5);
    assert_eq!(snap.stats.rejected_outlier_count, 0);
    assert!((snap.stats.stability_score - 1.0).abs() < 1e-6);
}

#[test]
fn sliding_window_evicts_oldest_samples() {
    let mut cfg = TapTempoConfig::default_spec();
    cfg.window_capacity = 4;
    cfg.weight_profile = WeightProfile::Uniform;
    cfg.outlier_policy = OutlierPolicy::Disabled;

    let mut win = match TapTempoWindow::new(cfg) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let timestamps = [0_u64, 1000, 2000, 2500, 3000, 3500, 4000];
    for ts in timestamps {
        assert!(win.register_tap(ts).is_ok());
    }

    let snap = win.snapshot();
    assert_eq!(snap.samples.len(), 4);
    assert!(snap.samples.iter().all(|s| s.interval_ms == 500));
    let bpm = snap.stats.estimated_bpm.unwrap_or(0.0);
    assert!((bpm - 120.0).abs() < 1e-6);
}

#[test]
fn recency_weights_bias_toward_newer_intervals() {
    let mut cfg = TapTempoConfig::default_spec();
    cfg.weight_profile = WeightProfile::LinearRecency;
    cfg.outlier_policy = OutlierPolicy::Disabled;
    cfg.window_capacity = 4;

    let mut linear = match TapTempoWindow::new(cfg.clone()) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    cfg.weight_profile = WeightProfile::Uniform;
    let mut uniform = match TapTempoWindow::new(cfg) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let timestamps = [0_u64, 600, 1200, 1700, 2100];
    for ts in timestamps {
        assert!(linear.register_tap(ts).is_ok());
        assert!(uniform.register_tap(ts).is_ok());
    }

    let linear_bpm = linear.current_bpm().unwrap_or(0.0);
    let uniform_bpm = uniform.current_bpm().unwrap_or(0.0);
    assert!(linear_bpm > uniform_bpm);
}

#[test]
fn exponential_recency_weight_applies_decay() {
    let mut cfg = TapTempoConfig::default_spec();
    cfg.weight_profile = WeightProfile::ExponentialRecency {
        decay_permille: 500,
    };
    cfg.outlier_policy = OutlierPolicy::Disabled;

    let mut win = match TapTempoWindow::new(cfg) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    for ts in [0_u64, 600, 1200, 1700] {
        assert!(win.register_tap(ts).is_ok());
    }

    let snap = win.snapshot();
    assert_eq!(snap.samples.len(), 3);
    assert!((snap.samples[2].weight - 1.0).abs() < 1e-6);
    assert!((snap.samples[1].weight - 0.5).abs() < 1e-6);
    assert!((snap.samples[0].weight - 0.25).abs() < 1e-6);
}

#[test]
fn median_deviation_rejects_outlier_interval() {
    let mut cfg = TapTempoConfig::default_spec();
    cfg.outlier_policy = OutlierPolicy::MedianDeviationRatio {
        max_deviation_ratio: 0.20,
    };
    cfg.weight_profile = WeightProfile::Uniform;

    let mut win = match TapTempoWindow::new(cfg) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let timestamps = [0_u64, 500, 1000, 1500, 2400, 2900];
    for ts in timestamps {
        assert!(win.register_tap(ts).is_ok());
    }

    let snap = win.snapshot();
    assert_eq!(snap.stats.total_samples_in_window, 5);
    assert_eq!(snap.stats.rejected_outlier_count, 1);
    assert_eq!(snap.stats.accepted_count, 4);
    assert_eq!(win.outlier_sample_ids().len(), 1);
    assert_eq!(win.accepted_sample_ids().len(), 4);

    let bpm = snap.stats.estimated_bpm.unwrap_or(0.0);
    assert!((bpm - 120.0).abs() < 1e-6);
}

#[test]
fn interquartile_fence_and_mad_policies_filter_spikes() {
    let mut cfg_iqr = TapTempoConfig::default_spec();
    cfg_iqr.outlier_policy = OutlierPolicy::InterquartileFence {
        fence_multiplier: 1.5,
    };
    let mut win_iqr = match TapTempoWindow::new(cfg_iqr) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let mut cfg_mad = TapTempoConfig::default_spec();
    cfg_mad.outlier_policy = OutlierPolicy::MedianAbsoluteDeviation { max_sigma: 3.0 };
    let mut win_mad = match TapTempoWindow::new(cfg_mad) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    let intervals = [500_u64, 505, 495, 510, 490, 950];
    let mut ts = 1000_u64;
    assert!(win_iqr.register_tap(ts).is_ok());
    assert!(win_mad.register_tap(ts).is_ok());
    for interval in intervals {
        ts += interval;
        assert!(win_iqr.register_tap(ts).is_ok());
        assert!(win_mad.register_tap(ts).is_ok());
    }

    assert_eq!(win_iqr.snapshot().stats.rejected_outlier_count, 1);
    assert_eq!(win_mad.snapshot().stats.rejected_outlier_count, 1);
}

#[test]
fn timeout_resets_automatically_on_late_tap_and_poll() {
    let mut cfg = TapTempoConfig::default_spec();
    cfg.timeout_ms = 1200;
    let mut win = match TapTempoWindow::new(cfg) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert!(win.register_tap(1000).is_ok());
    assert!(win.register_tap(1500).is_ok());

    let out = win.register_tap(4000);
    assert!(matches!(
        out,
        Ok(TapIngestOutcome::ResetAndRestarted {
            reason: TapResetReason::TimeoutExpired {
                elapsed_ms: 2500,
                timeout_ms: 1200,
            }
        })
    ));
    assert_eq!(win.snapshot().total_reset_count, 1);
    assert_eq!(win.snapshot().samples.len(), 0);
    assert_eq!(win.snapshot().last_tap_ms, Some(4000));

    assert_eq!(win.check_timeout(5000), None);
    let polled = win.check_timeout(6000);
    assert!(matches!(
        polled,
        Some(TapResetReason::TimeoutExpired {
            elapsed_ms: 2000,
            timeout_ms: 1200,
        })
    ));
    assert_eq!(win.snapshot().total_reset_count, 2);
    assert_eq!(win.snapshot().last_tap_ms, None);
}

#[test]
fn non_monotonic_timestamp_and_out_of_bounds_interval_are_handled() {
    let mut cfg = TapTempoConfig::default_spec();
    cfg.min_bpm = 60.0;
    cfg.max_bpm = 180.0;
    cfg.timeout_ms = 3000;

    let mut win = match TapTempoWindow::new(cfg) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    assert!(win.register_tap(2000).is_ok());
    let back = win.register_tap(1900);
    assert!(matches!(
        back,
        Err(TapTempoError::InvalidTapTimestamp {
            timestamp_ms: 1900,
            previous_ms: 2000,
        })
    ));

    let too_fast = win.register_tap(2100);
    assert!(matches!(
        too_fast,
        Ok(TapIngestOutcome::RejectedOutOfBoundsInterval {
            interval_ms: 100,
            ..
        })
    ));
    assert_eq!(win.snapshot().samples.len(), 0);
}

#[test]
fn update_config_resizes_or_resets_window() {
    let mut win = match TapTempoWindow::new(TapTempoConfig::default_spec()) {
        Ok(w) => w,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };

    for ts in [0_u64, 500, 1000, 1500, 2000] {
        assert!(win.register_tap(ts).is_ok());
    }
    assert_eq!(win.snapshot().samples.len(), 4);

    let mut smaller = win.config().clone();
    smaller.window_capacity = 2;
    assert!(win.update_config(smaller, 2100, false).is_ok());
    assert_eq!(win.snapshot().samples.len(), 2);

    let fresh = TapTempoConfig::default_spec();
    assert!(win.update_config(fresh, 2200, true).is_ok());
    assert_eq!(win.snapshot().samples.len(), 0);
    assert_eq!(win.snapshot().total_reset_count, 1);
}

#[test]
fn registry_manages_multiple_channels_with_timeout_polling() {
    let mut registry = TapTempoRegistry::new();
    assert!(
        registry
            .register_channel("   ", TapTempoConfig::default_spec())
            .is_err()
    );

    let mut fast_cfg = TapTempoConfig::default_spec();
    fast_cfg.timeout_ms = 1000;
    assert!(registry.register_channel("主轨", fast_cfg).is_ok());
    assert!(matches!(
        registry.register_channel("主轨", TapTempoConfig::default_spec()),
        Err(TapTempoError::DuplicateChannel { .. })
    ));

    let mut slow_cfg = TapTempoConfig::default_spec();
    slow_cfg.timeout_ms = 5000;
    assert!(registry.register_channel("副轨", slow_cfg).is_ok());
    assert_eq!(registry.channel_count(), 2);

    assert!(registry.register_tap("主轨", 1000).is_ok());
    assert!(registry.register_tap("主轨", 1500).is_ok());
    assert!(registry.register_tap("副轨", 1000).is_ok());
    assert!(registry.register_tap("副轨", 1600).is_ok());

    let table = registry.channel_bpm_table();
    assert_eq!(table.len(), 2);
    assert!(table.get("主轨").and_then(|v| *v).is_some());
    assert!(table.get("副轨").and_then(|v| *v).is_some());

    let timed_out = registry.poll_timeouts(3000);
    assert!(timed_out.contains_key("主轨"));
    assert!(!timed_out.contains_key("副轨"));

    assert!(registry.remove_channel("主轨").is_ok());
    assert_eq!(registry.channel_count(), 1);
    assert!(matches!(
        registry.channel_snapshot("主轨"),
        Err(TapTempoError::ChannelNotFound { .. })
    ));
}
