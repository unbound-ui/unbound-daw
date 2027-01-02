use super::{
    BufferStarveError, CallbackObservation, ProtectionAction, RecoveryState, StarveSeverity,
    StreamEventKind, WasapiEventStarveConfig, WasapiEventStarveMonitor, WasapiShareMode,
};

fn build_default_monitor() -> WasapiEventStarveMonitor {
    let cfg = match WasapiEventStarveConfig::default_for(48_000, 2, 240, WasapiShareMode::Shared) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "构建默认配置失败: {e}");
            loop {}
        }
    };
    match WasapiEventStarveMonitor::new(cfg) {
        Ok(m) => m,
        Err(e) => {
            assert!(false, "构建监视器失败: {e}");
            loop {}
        }
    }
}

#[test]
fn config_validation_and_chinese_errors() {
    let bad_rate = WasapiEventStarveConfig::default_for(4_000, 2, 240, WasapiShareMode::Shared);
    assert!(matches!(
        bad_rate,
        Err(BufferStarveError::InvalidSampleRate(4_000))
    ));
    if let Err(err) = bad_rate {
        assert!(err.to_string().contains("采样率无效"));
    }

    let bad_ch = WasapiEventStarveConfig::default_for(48_000, 0, 240, WasapiShareMode::Exclusive);
    assert!(matches!(
        bad_ch,
        Err(BufferStarveError::InvalidChannelCount(0))
    ));

    let bad_buf = WasapiEventStarveConfig::default_for(48_000, 2, 8, WasapiShareMode::Shared);
    assert!(matches!(
        bad_buf,
        Err(BufferStarveError::InvalidBufferFrames(8))
    ));

    let mut cfg =
        match WasapiEventStarveConfig::default_for(48_000, 2, 240, WasapiShareMode::Shared) {
            Ok(c) => c,
            Err(_) => {
                assert!(false, "预期配置合法");
                return;
            }
        };
    cfg.late_warn_ratio_pct = 120;
    cfg.starve_timeout_ratio_pct = 110;
    assert_eq!(
        cfg.validate(),
        Err(BufferStarveError::InvalidThresholdOrder)
    );

    cfg.late_warn_ratio_pct = 80;
    cfg.fade_out_frames = 240 * 5;
    assert_eq!(cfg.validate(), Err(BufferStarveError::InvalidFadeFrames));

    cfg.fade_out_frames = 120;
    cfg.max_restart_attempts = 0;
    assert_eq!(
        cfg.validate(),
        Err(BufferStarveError::InvalidRestartLimit(0))
    );
}

#[test]
fn healthy_callback_stays_healthy() {
    let mut mon = build_default_monitor();
    assert_eq!(mon.config().nominal_period_us(), 5_000);
    assert_eq!(mon.config().late_warn_us(), 4_000);
    assert_eq!(mon.config().starve_timeout_us(), 5_500);

    let res = mon.observe_callback(CallbackObservation {
        timestamp_us: 5_000,
        waited_us: 2_500,
        available_frames: 240,
        requested_frames: 240,
        padding_frames: 240,
        device_buffer_frames: 960,
        wasapi_event_signaled: true,
    });
    assert!(res.is_ok());
    if let Ok(d) = res {
        assert_eq!(d.severity, StarveSeverity::None);
        assert_eq!(d.action, ProtectionAction::NormalOutput);
        assert_eq!(d.state_after, RecoveryState::Healthy);
        assert_eq!(d.delivered_frames, 240);
        assert_eq!(d.zero_padded_frames, 0);
        assert!(!d.recommended_restart);
    }
}

#[test]
fn late_warning_escalates_and_recovers() {
    let mut mon = build_default_monitor();
    let late = mon.observe_callback(CallbackObservation {
        timestamp_us: 10_000,
        waited_us: 4_500,
        available_frames: 240,
        requested_frames: 240,
        padding_frames: 240,
        device_buffer_frames: 960,
        wasapi_event_signaled: true,
    });
    assert!(late.is_ok());
    if let Ok(d) = late {
        assert_eq!(d.severity, StarveSeverity::Warning);
        assert_eq!(d.state_after, RecoveryState::DegradedMonitoring);
    }

    for i in 1..=3_u64 {
        let _ = mon.observe_callback(CallbackObservation {
            timestamp_us: 10_000 + i * 5_000,
            waited_us: 1_800,
            available_frames: 240,
            requested_frames: 240,
            padding_frames: 240,
            device_buffer_frames: 960,
            wasapi_event_signaled: true,
        });
        assert_eq!(mon.state(), RecoveryState::Stabilizing);
    }

    let _ = mon.observe_callback(CallbackObservation {
        timestamp_us: 30_000,
        waited_us: 1_800,
        available_frames: 240,
        requested_frames: 240,
        padding_frames: 240,
        device_buffer_frames: 960,
        wasapi_event_signaled: true,
    });
    assert_eq!(mon.state(), RecoveryState::Healthy);
    assert_eq!(
        mon.summary()
            .counts_by_kind
            .get(&StreamEventKind::RecoveryStabilized)
            .copied(),
        Some(1)
    );
}

#[test]
fn starve_triggers_partial_then_fade_then_restart_required() {
    let mut mon = build_default_monitor();
    let first = mon.observe_callback(CallbackObservation {
        timestamp_us: 5_000,
        waited_us: 6_000,
        available_frames: 100,
        requested_frames: 240,
        padding_frames: 900,
        device_buffer_frames: 960,
        wasapi_event_signaled: true,
    });
    assert!(first.is_ok());
    if let Ok(d) = first {
        assert_eq!(d.severity, StarveSeverity::Critical);
        assert_eq!(d.action, ProtectionAction::PartialZeroPad);
        assert_eq!(d.delivered_frames, 100);
        assert_eq!(d.zero_padded_frames, 140);
        assert_eq!(d.state_after, RecoveryState::ZeroPadProtecting);
    }

    let second = mon.observe_callback(CallbackObservation {
        timestamp_us: 12_000,
        waited_us: 6_500,
        available_frames: 0,
        requested_frames: 240,
        padding_frames: 960,
        device_buffer_frames: 960,
        wasapi_event_signaled: false,
    });
    assert!(second.is_ok());
    if let Ok(d) = second {
        assert_eq!(d.severity, StarveSeverity::Critical);
        assert_eq!(d.action, ProtectionAction::FadeOutToSilence);
        assert!(d.fade_applied);
        assert_eq!(d.zero_padded_frames, 240);
    }

    let third = mon.observe_callback(CallbackObservation {
        timestamp_us: 19_000,
        waited_us: 7_000,
        available_frames: 0,
        requested_frames: 240,
        padding_frames: 1_200,
        device_buffer_frames: 960,
        wasapi_event_signaled: false,
    });
    assert!(third.is_ok());
    if let Ok(d) = third {
        assert_eq!(d.severity, StarveSeverity::Fatal);
        assert_eq!(d.action, ProtectionAction::TriggerStreamRestart);
        assert_eq!(d.state_after, RecoveryState::RestartRequired);
        assert!(d.recommended_restart);
        assert!(d.glitch_burst);
    }
    let summary = mon.summary();
    assert_eq!(summary.total_zero_padded_frames, 620);
    assert_eq!(
        summary
            .counts_by_kind
            .get(&StreamEventKind::PaddingClamped)
            .copied(),
        Some(1)
    );
}

#[test]
fn restart_exhaustion_and_manual_reset() {
    let mut mon = build_default_monitor();
    for i in 1..=3_u64 {
        let _ = mon.observe_callback(CallbackObservation {
            timestamp_us: i * 6_000,
            waited_us: 6_000,
            available_frames: 0,
            requested_frames: 240,
            padding_frames: 960,
            device_buffer_frames: 960,
            wasapi_event_signaled: false,
        });
    }
    assert_eq!(mon.state(), RecoveryState::RestartRequired);
    assert_eq!(mon.notify_restart_failed(20_000), Ok(()));
    assert_eq!(mon.notify_restart_failed(25_000), Ok(()));
    let third = mon.notify_restart_failed(30_000);
    assert_eq!(
        third,
        Err(BufferStarveError::RestartExhausted {
            attempts: 3,
            max_attempts: 3
        })
    );
    assert_eq!(mon.state(), RecoveryState::Faulted);
    assert_eq!(
        mon.notify_restart_succeeded(35_000),
        Err(BufferStarveError::InvalidStateTransition)
    );

    assert_eq!(mon.manual_reset(40_000), Ok(()));
    assert_eq!(mon.state(), RecoveryState::Healthy);
    assert_eq!(mon.summary().restart_attempts, 0);
}

#[test]
fn zero_pad_and_fade_out_buffer_operations() {
    let mon = build_default_monitor();
    let mut buf = vec![1.0_f32; 8];
    let padded = mon.apply_zero_pad_protection(&mut buf, 2, ProtectionAction::PartialZeroPad, 1.0);
    assert_eq!(padded, Ok(2));
    assert_eq!(buf, vec![1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 0.0]);

    let mut fade_buf = vec![1.0_f32; 8];
    let fade_padded =
        mon.apply_zero_pad_protection(&mut fade_buf, 4, ProtectionAction::FadeOutToSilence, 1.0);
    assert_eq!(fade_padded, Ok(0));
    assert!((fade_buf[0] - 1.0).abs() < 1e-6);
    assert!((fade_buf[2] - 0.75).abs() < 1e-6);
    assert!((fade_buf[4] - 0.50).abs() < 1e-6);
    assert!((fade_buf[6] - 0.25).abs() < 1e-6);

    let mut full_buf = vec![0.5_f32; 6];
    let full_padded =
        mon.apply_zero_pad_protection(&mut full_buf, 3, ProtectionAction::FullZeroPad, 1.0);
    assert_eq!(full_padded, Ok(3));
    assert!(full_buf.iter().all(|s| *s == 0.0));

    let mut odd_buf = vec![0.0_f32; 3];
    assert!(matches!(
        mon.apply_zero_pad_protection(&mut odd_buf, 1, ProtectionAction::FullZeroPad, 1.0),
        Err(BufferStarveError::InvalidChannelBufferLen {
            expected_multiple: 2,
            actual: 3
        })
    ));
    assert_eq!(
        mon.apply_zero_pad_protection(&mut full_buf, 1, ProtectionAction::FullZeroPad, f32::NAN),
        Err(BufferStarveError::InvalidGainValue)
    );
}

#[test]
fn timestamp_regression_is_rejected_and_fingerprint_is_deterministic() {
    let mut a = build_default_monitor();
    let mut b = build_default_monitor();
    let obs = CallbackObservation {
        timestamp_us: 10_000,
        waited_us: 2_000,
        available_frames: 240,
        requested_frames: 240,
        padding_frames: 240,
        device_buffer_frames: 960,
        wasapi_event_signaled: true,
    };
    assert!(a.observe_callback(obs).is_ok());
    assert!(b.observe_callback(obs).is_ok());
    assert_eq!(
        a.summary().fingerprint_fnv1a64,
        b.summary().fingerprint_fnv1a64
    );

    let reg = a.observe_callback(CallbackObservation {
        timestamp_us: 9_999,
        ..obs
    });
    assert_eq!(
        reg,
        Err(BufferStarveError::TimestampRegression {
            previous_us: 10_000,
            current_us: 9_999
        })
    );
}
