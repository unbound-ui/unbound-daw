use super::{
    CoreAudioOverloadTracker, CoreAudioScope, DebounceConfig, DebounceDecision, LoadShedAction,
    LoadShedLevel, OverloadNotification, OverloadRegistry, OverloadSpecError,
    compute_cycle_budget_us, compute_overrun_ratio_permille, evaluate_level_for_burst,
    is_overload_selector, recommended_buffer_frames_step,
};

fn make_notification(
    device_id: &str,
    scope: CoreAudioScope,
    timestamp_us: u64,
    callback_duration_us: u64,
    cycle_budget_us: u64,
) -> OverloadNotification {
    OverloadNotification {
        device_id: device_id.to_string(),
        selector: DebounceConfig::expected_selector(),
        scope,
        timestamp_us,
        callback_duration_us,
        cycle_budget_us,
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        active_track_count: 32,
        active_plugin_count: 16,
    }
}

#[test]
fn selector_and_cycle_budget_calculations_hold() {
    assert!(is_overload_selector(0x6F766572));
    assert!(!is_overload_selector(0x64656164));

    assert_eq!(compute_cycle_budget_us(48_000, 128), Ok(2_666));
    assert_eq!(compute_cycle_budget_us(96_000, 64), Ok(666));
    assert_eq!(
        compute_cycle_budget_us(0, 128),
        Err(OverloadSpecError::InvalidSampleRate(0))
    );
    assert_eq!(
        compute_cycle_budget_us(48_000, 8),
        Err(OverloadSpecError::InvalidBufferFrames(8))
    );

    assert_eq!(compute_overrun_ratio_permille(2_666, 2_666), Ok(1_000));
    assert_eq!(compute_overrun_ratio_permille(5_332, 2_666), Ok(2_000));
    assert_eq!(
        compute_overrun_ratio_permille(100, 0),
        Err(OverloadSpecError::InvalidCycleBudget)
    );
}

#[test]
fn debounce_suppresses_within_window_and_allows_after_window() {
    let config = DebounceConfig::default_realtime();
    let tracker_res = CoreAudioOverloadTracker::new("coreaudio-built-in", config);
    assert!(tracker_res.is_ok());
    let Ok(mut tracker) = tracker_res else {
        return;
    };

    let first = tracker.ingest(&make_notification(
        "coreaudio-built-in",
        CoreAudioScope::Output,
        10_000,
        2_800,
        2_666,
    ));
    assert!(first.is_ok());
    let Ok(first_eval) = first else {
        return;
    };
    assert_eq!(first_eval.decision, DebounceDecision::AcceptedFirst);
    assert_eq!(first_eval.current_level, LoadShedLevel::Normal);
    assert_eq!(first_eval.burst_count, 1);

    let suppressed = tracker.ingest(&make_notification(
        "coreaudio-built-in",
        CoreAudioScope::Output,
        15_000,
        2_900,
        2_666,
    ));
    assert!(suppressed.is_ok());
    let Ok(sup_eval) = suppressed else {
        return;
    };
    assert_eq!(sup_eval.decision, DebounceDecision::SuppressedWithinWindow);
    assert_eq!(sup_eval.burst_count, 1);

    let accepted = tracker.ingest(&make_notification(
        "coreaudio-built-in",
        CoreAudioScope::Output,
        30_000,
        2_900,
        2_666,
    ));
    assert!(accepted.is_ok());
    let Ok(acc_eval) = accepted else {
        return;
    };
    assert_eq!(acc_eval.decision, DebounceDecision::AcceptedAfterWindow);
    assert_eq!(acc_eval.current_level, LoadShedLevel::SoftBypass);
    assert!(acc_eval.escalated);
    assert_eq!(acc_eval.burst_count, 2);

    let summary = tracker.summary();
    assert_eq!(summary.total_raw_events, 3);
    assert_eq!(summary.total_accepted_events, 2);
    assert_eq!(summary.total_suppressed_events, 1);
    assert_eq!(summary.suppression_ratio_permille, 333);
}

#[test]
fn severe_overrun_bypasses_debounce_window_and_escalates() {
    let config = DebounceConfig::default_realtime();
    let Ok(mut tracker) = CoreAudioOverloadTracker::new("coreaudio-usb", config) else {
        return;
    };

    assert!(
        tracker
            .ingest(&make_notification(
                "coreaudio-usb",
                CoreAudioScope::Output,
                10_000,
                2_800,
                2_666,
            ))
            .is_ok()
    );

    let severe = tracker.ingest(&make_notification(
        "coreaudio-usb",
        CoreAudioScope::Output,
        12_000,
        4_500,
        2_666,
    ));
    assert!(severe.is_ok());
    let Ok(eval) = severe else {
        return;
    };
    assert_eq!(eval.decision, DebounceDecision::AcceptedSevereEscalation);
    assert_eq!(eval.current_level, LoadShedLevel::SoftBypass);
    assert!(eval.escalated);
    assert_eq!(tracker.summary().total_severe_escalations, 1);
}

#[test]
fn progressive_escalation_and_quiet_recovery_step_down() {
    let config = DebounceConfig {
        debounce_window_us: 10_000,
        burst_window_us: 500_000,
        recovery_quiet_us: 100_000,
        soft_bypass_threshold: 1,
        reduce_polyphony_threshold: 2,
        raise_buffer_hint_threshold: 3,
        emergency_mute_threshold: 4,
        max_history_len: 32,
        min_severe_overrun_ratio_permille: 1_500,
    };
    let Ok(mut tracker) = CoreAudioOverloadTracker::new("coreaudio-thunderbolt", config) else {
        return;
    };

    for idx in 0..4u64 {
        let ts = 10_000 + idx * 15_000;
        let res = tracker.ingest(&make_notification(
            "coreaudio-thunderbolt",
            CoreAudioScope::Input,
            ts,
            2_700,
            2_666,
        ));
        assert!(res.is_ok());
    }
    assert_eq!(tracker.current_level(), LoadShedLevel::EmergencyMuteTail);
    assert!(
        tracker
            .current_level()
            .recommended_actions()
            .contains(&LoadShedAction::ProtectOutputSoftMute)
    );

    let early = tracker.poll_recovery(100_000);
    assert!(early.is_ok());
    if let Ok(outcome) = early {
        assert!(!outcome.stepped_down);
        assert_eq!(outcome.current_level, LoadShedLevel::EmergencyMuteTail);
    }

    let step1 = tracker.poll_recovery(160_000);
    assert!(step1.is_ok());
    if let Ok(outcome) = step1 {
        assert!(outcome.stepped_down);
        assert_eq!(outcome.current_level, LoadShedLevel::RaiseBufferHint);
    }

    let step2 = tracker.poll_recovery(265_000);
    assert!(step2.is_ok());
    if let Ok(outcome) = step2 {
        assert!(outcome.stepped_down);
        assert_eq!(outcome.current_level, LoadShedLevel::ReducePolyphony);
    }

    assert_eq!(tracker.summary().recovery_steps, 2);
}

#[test]
fn registry_tracks_multiple_devices_and_reports_worst_level() {
    let config = DebounceConfig::default_realtime();
    let Ok(mut registry) = OverloadRegistry::new(config) else {
        return;
    };
    assert!(registry.register_device("dev-a").is_ok());
    assert!(registry.register_device("dev-b").is_ok());

    assert_eq!(registry.device_ids().len(), 2);
    assert!(
        registry
            .ingest(&make_notification(
                "dev-a",
                CoreAudioScope::Global,
                1_000,
                2_800,
                2_666,
            ))
            .is_ok()
    );
    assert!(
        registry
            .ingest(&make_notification(
                "dev-b",
                CoreAudioScope::Output,
                1_000,
                2_800,
                2_666,
            ))
            .is_ok()
    );
    assert!(
        registry
            .ingest(&make_notification(
                "dev-b",
                CoreAudioScope::Output,
                20_000,
                2_800,
                2_666,
            ))
            .is_ok()
    );

    assert_eq!(registry.worst_level(), LoadShedLevel::SoftBypass);
    let dev_b = registry.device_summary("dev-b");
    assert!(dev_b.is_some());
    if let Some(summary) = dev_b {
        assert_eq!(summary.current_level, LoadShedLevel::SoftBypass);
        assert_eq!(summary.total_accepted_events, 2);
    }
    let unknown = registry.ingest(&make_notification(
        "dev-missing",
        CoreAudioScope::Output,
        30_000,
        2_800,
        2_666,
    ));
    assert!(matches!(unknown, Err(OverloadSpecError::UnknownDevice(_))));
}

#[test]
fn validation_rejects_bad_configs_and_timestamp_regression() {
    let bad_config = DebounceConfig {
        soft_bypass_threshold: 4,
        reduce_polyphony_threshold: 4,
        ..DebounceConfig::default_realtime()
    };
    assert_eq!(
        bad_config.validate(),
        Err(OverloadSpecError::InvalidThresholdOrder)
    );

    let config = DebounceConfig::default_realtime();
    let Ok(mut tracker) = CoreAudioOverloadTracker::new("dev-1", config) else {
        return;
    };
    assert!(
        tracker
            .ingest(&make_notification(
                "dev-1",
                CoreAudioScope::Output,
                50_000,
                2_800,
                2_666,
            ))
            .is_ok()
    );
    let reg = tracker.ingest(&make_notification(
        "dev-1",
        CoreAudioScope::Output,
        40_000,
        2_800,
        2_666,
    ));
    assert!(matches!(
        reg,
        Err(OverloadSpecError::InvalidTimestampRegression { .. })
    ));

    let err_text = OverloadSpecError::InvalidDeviceId.to_string();
    assert!(err_text.contains("设备"));
}

#[test]
fn helper_mappings_and_buffer_recommendations_are_consistent() {
    let config = DebounceConfig::default_realtime();
    assert_eq!(evaluate_level_for_burst(0, &config), LoadShedLevel::Normal);
    assert_eq!(
        evaluate_level_for_burst(config.soft_bypass_threshold, &config),
        LoadShedLevel::SoftBypass
    );
    assert_eq!(
        evaluate_level_for_burst(config.reduce_polyphony_threshold, &config),
        LoadShedLevel::ReducePolyphony
    );
    assert_eq!(
        evaluate_level_for_burst(config.raise_buffer_hint_threshold, &config),
        LoadShedLevel::RaiseBufferHint
    );
    assert_eq!(
        evaluate_level_for_burst(config.emergency_mute_threshold, &config),
        LoadShedLevel::EmergencyMuteTail
    );

    assert_eq!(
        recommended_buffer_frames_step(128, LoadShedLevel::Normal),
        128
    );
    assert_eq!(
        recommended_buffer_frames_step(128, LoadShedLevel::ReducePolyphony),
        256
    );
    assert_eq!(
        recommended_buffer_frames_step(128, LoadShedLevel::RaiseBufferHint),
        512
    );
    assert_eq!(
        recommended_buffer_frames_step(4096, LoadShedLevel::EmergencyMuteTail),
        8192
    );
    assert_eq!(CoreAudioScope::Output.label_zh(), "输出");
    assert_eq!(LoadShedLevel::RaiseBufferHint.label_zh(), "建议增大缓冲");
}
