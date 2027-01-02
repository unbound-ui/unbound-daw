use super::{
    AdaptiveAction, AudioBackend, BufferSwitchConfig, BufferSwitchError, BufferSwitchMonitor,
    CallbackSwitchSample, JitterSeverity, JitterThresholds, allowed_buffer_set, classify_severity,
    compute_abs_jitter_ns, compute_ratio_bps, nominal_period_ns, percentile_sorted_u64,
};

#[test]
fn test_backend_metadata_and_defaults() {
    assert_eq!(AudioBackend::Asio.label(), "ASIO");
    assert_eq!(AudioBackend::CoreAudio.label(), "CoreAudio");
    assert!(!AudioBackend::Asio.supports_hot_buffer_switch());
    assert!(AudioBackend::CoreAudio.supports_hot_buffer_switch());
    assert!(
        AudioBackend::Asio.min_recommended_buffer_frames()
            >= AudioBackend::CoreAudio.min_recommended_buffer_frames()
    );
    assert!(
        AudioBackend::Asio.max_recommended_buffer_frames()
            > AudioBackend::CoreAudio.max_recommended_buffer_frames()
    );
}

#[test]
fn test_nominal_period_calculation() {
    let period_48k_128 = nominal_period_ns(48_000, 128);
    assert_eq!(period_48k_128, Ok(2_666_666));
    let period_96k_64 = nominal_period_ns(96_000, 64);
    assert_eq!(period_96k_64, Ok(666_666));
    assert!(matches!(
        nominal_period_ns(0, 128),
        Err(BufferSwitchError::InvalidSampleRate(0))
    ));
    assert!(matches!(
        nominal_period_ns(48_000, 100),
        Err(BufferSwitchError::InvalidBufferSize(100))
    ));
}

#[test]
fn test_config_validation_chinese_errors() {
    let err_rate = BufferSwitchConfig::default_config(AudioBackend::Asio, 4_000);
    assert!(matches!(
        err_rate,
        Err(BufferSwitchError::InvalidSampleRate(4_000))
    ));
    if let Err(err) = err_rate {
        assert!(err.to_string().contains("采样率"));
    }

    let bad_ladder = BufferSwitchConfig {
        backend: AudioBackend::CoreAudio,
        sample_rate_hz: 48_000,
        buffer_ladder: vec![],
        initial_buffer_frames: 64,
        window_capacity: 16,
        thresholds: JitterThresholds::default_for_backend(AudioBackend::CoreAudio),
    };
    assert_eq!(
        bad_ladder.validate(),
        Err(BufferSwitchError::EmptyBufferLadder)
    );

    let unsupported = BufferSwitchConfig {
        backend: AudioBackend::CoreAudio,
        sample_rate_hz: 48_000,
        buffer_ladder: vec![64, 128, 256],
        initial_buffer_frames: 512,
        window_capacity: 16,
        thresholds: JitterThresholds::default_for_backend(AudioBackend::CoreAudio),
    };
    assert_eq!(
        unsupported.validate(),
        Err(BufferSwitchError::UnsupportedBufferStep(512))
    );

    let bad_thresholds = JitterThresholds::new(3_000, 2_000, 4_000, 7_000, 9_000, 400, 3, 20, 4);
    assert_eq!(
        bad_thresholds,
        Err(BufferSwitchError::InvalidThresholdOrder)
    );
}

#[test]
fn test_percentile_and_ratio_helpers() {
    let sorted = vec![10, 20, 30, 40, 50, 60, 70, 80, 90, 100];
    assert_eq!(percentile_sorted_u64(&sorted, 95, 100), 100);
    assert_eq!(percentile_sorted_u64(&sorted, 50, 100), 50);
    assert_eq!(percentile_sorted_u64(&[], 99, 100), 0);
    assert_eq!(compute_abs_jitter_ns(2_500_000, 2_666_666), 166_666);
    assert_eq!(compute_ratio_bps(250, 1_000), 2_500);
    assert_eq!(compute_ratio_bps(10, 0), u32::MAX);

    let set = allowed_buffer_set(&[128, 64, 128, 256]);
    assert_eq!(set.len(), 3);
    assert!(set.contains(&64));
    assert!(set.contains(&256));
}

#[test]
fn test_classify_severity_boundaries() {
    let thresholds = JitterThresholds::default_for_backend(AudioBackend::Asio);
    assert_eq!(
        classify_severity(500, 3_000, 50, false, &thresholds),
        JitterSeverity::Normal
    );
    assert_eq!(
        classify_severity(1_200, 3_000, 50, false, &thresholds),
        JitterSeverity::Elevated
    );
    assert_eq!(
        classify_severity(2_500, 3_000, 50, false, &thresholds),
        JitterSeverity::Warning
    );
    assert_eq!(
        classify_severity(100, 7_600, 50, false, &thresholds),
        JitterSeverity::Warning
    );
    assert_eq!(
        classify_severity(100, 3_000, 500, false, &thresholds),
        JitterSeverity::Warning
    );
    assert_eq!(
        classify_severity(4_500, 3_000, 50, false, &thresholds),
        JitterSeverity::Critical
    );
    assert_eq!(
        classify_severity(100, 3_000, 50, true, &thresholds),
        JitterSeverity::Critical
    );
}

#[test]
fn test_monitor_grow_cooldown_and_shrink() {
    let config = BufferSwitchConfig {
        backend: AudioBackend::CoreAudio,
        sample_rate_hz: 48_000,
        buffer_ladder: vec![64, 128, 256, 512],
        initial_buffer_frames: 128,
        window_capacity: 16,
        thresholds: JitterThresholds {
            elevated_ratio_bps: 1_000,
            warning_ratio_bps: 2_000,
            critical_ratio_bps: 4_000,
            max_callback_load_bps: 7_500,
            critical_load_bps: 9_000,
            max_drift_ppm_x10: 400,
            grow_consecutive_breaches: 2,
            shrink_stable_callbacks: 5,
            cooldown_callbacks: 2,
        },
    };
    let monitor_res = BufferSwitchMonitor::new(config);
    assert!(monitor_res.is_ok());
    let Ok(mut monitor) = monitor_res else {
        return;
    };

    let nominal_128 = 2_666_666;
    let first_warn = monitor.record_sample(CallbackSwitchSample {
        sequence: 1,
        interval_ns: nominal_128 + 700_000,
        callback_work_ns: 1_000_000,
        underrun: false,
        overrun: false,
        clock_drift_ppm_x10: 20,
    });
    assert!(first_warn.is_ok());
    if let Ok(decision) = first_warn {
        assert_eq!(decision.severity, JitterSeverity::Warning);
        assert_eq!(decision.action, AdaptiveAction::Hold);
        assert!(!decision.applied_switch);
    }

    let second_warn = monitor.record_sample(CallbackSwitchSample {
        sequence: 2,
        interval_ns: nominal_128 + 700_000,
        callback_work_ns: 1_000_000,
        underrun: false,
        overrun: false,
        clock_drift_ppm_x10: 20,
    });
    assert!(second_warn.is_ok());
    if let Ok(decision) = second_warn {
        assert_eq!(decision.action, AdaptiveAction::GrowOneStep);
        assert!(decision.applied_switch);
        assert_eq!(decision.previous_buffer_frames, 128);
        assert_eq!(decision.next_buffer_frames, 256);
    }

    assert_eq!(monitor.active_buffer_frames(), 256);
    let nominal_256 = 5_333_333;
    let mut saw_shrink = false;
    for seq in 3..=10 {
        let decision = monitor.record_sample(CallbackSwitchSample {
            sequence: seq,
            interval_ns: nominal_256,
            callback_work_ns: 1_000_000,
            underrun: false,
            overrun: false,
            clock_drift_ppm_x10: 10,
        });
        assert!(decision.is_ok());
        if let Ok(d) = decision
            && d.action == AdaptiveAction::ShrinkOneStep
        {
            saw_shrink = true;
            assert_eq!(d.next_buffer_frames, 128);
            break;
        }
    }
    assert!(saw_shrink);
    assert_eq!(monitor.active_buffer_frames(), 128);
}

#[test]
fn test_monitor_critical_and_safe_fallback() {
    let config_res = BufferSwitchConfig::default_config(AudioBackend::Asio, 48_000);
    assert!(config_res.is_ok());
    let Ok(config) = config_res else {
        return;
    };
    let monitor_res = BufferSwitchMonitor::new(config);
    assert!(monitor_res.is_ok());
    let Ok(mut monitor) = monitor_res else {
        return;
    };

    let d1 = monitor.record_sample(CallbackSwitchSample {
        sequence: 10,
        interval_ns: 2_666_666,
        callback_work_ns: 2_600_000,
        underrun: true,
        overrun: false,
        clock_drift_ppm_x10: 100,
    });
    assert!(d1.is_ok());
    if let Ok(d) = d1 {
        assert_eq!(d.severity, JitterSeverity::Critical);
        assert_eq!(d.action, AdaptiveAction::EmergencyGrowTwoSteps);
        assert_eq!(d.next_buffer_frames, 512);
    }

    let d2 = monitor.record_sample(CallbackSwitchSample {
        sequence: 11,
        interval_ns: 10_666_666,
        callback_work_ns: 10_000_000,
        underrun: false,
        overrun: true,
        clock_drift_ppm_x10: 150,
    });
    assert!(d2.is_ok());
    if let Ok(d) = d2 {
        assert_eq!(d.action, AdaptiveAction::EnterSafeFallback);
        assert_eq!(d.next_buffer_frames, 2_048);
    }

    assert_eq!(monitor.total_xruns(), 2);
    assert_eq!(monitor.active_buffer_frames(), 2_048);
}

#[test]
fn test_monitor_sequence_and_snapshot_and_reconfigure() {
    let config_res = BufferSwitchConfig::default_config(AudioBackend::CoreAudio, 48_000);
    assert!(config_res.is_ok());
    let Ok(config) = config_res else {
        return;
    };
    let monitor_res = BufferSwitchMonitor::new(config);
    assert!(monitor_res.is_ok());
    let Ok(mut monitor) = monitor_res else {
        return;
    };

    assert_eq!(monitor.snapshot(), Err(BufferSwitchError::WindowEmpty));

    let s1 = monitor.record_sample(CallbackSwitchSample {
        sequence: 5,
        interval_ns: 1_333_333,
        callback_work_ns: 500_000,
        underrun: false,
        overrun: false,
        clock_drift_ppm_x10: -15,
    });
    assert!(s1.is_ok());

    let dup = monitor.record_sample(CallbackSwitchSample {
        sequence: 5,
        interval_ns: 1_333_333,
        callback_work_ns: 500_000,
        underrun: false,
        overrun: false,
        clock_drift_ppm_x10: 0,
    });
    assert_eq!(
        dup,
        Err(BufferSwitchError::DuplicateOrRegressedSequence {
            previous: 5,
            incoming: 5,
        })
    );

    let snap = monitor.snapshot();
    assert!(snap.is_ok());
    if let Ok(s) = snap {
        assert_eq!(s.sample_count, 1);
        assert_eq!(s.max_abs_drift_ppm_x10, 15);
        assert_eq!(s.severity, JitterSeverity::Normal);
    }

    assert!(monitor.estimated_roundtrip_latency_us() > 0);
    assert_eq!(monitor.reconfigure_sample_rate(96_000), Ok(()));
    assert_eq!(monitor.sample_rate_hz(), 96_000);
    assert_eq!(monitor.snapshot(), Err(BufferSwitchError::WindowEmpty));
    assert_eq!(monitor.buffer_residency_counts().get(&64).copied(), Some(1));
}
