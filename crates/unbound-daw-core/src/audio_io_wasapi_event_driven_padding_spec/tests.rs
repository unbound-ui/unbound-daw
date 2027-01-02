use super::{
    CallbackEventKind, PaddingSnapshot, PaddingSpecError, PaddingZone, RecoveryAction,
    UnderrunRecoveryState, WasapiPaddingConfig, WasapiPaddingTracker, WasapiShareMode,
    WasapiStreamDirection,
};

fn base_config() -> WasapiPaddingConfig {
    WasapiPaddingConfig::default_low_latency(48_000, WasapiShareMode::Shared)
}

#[test]
fn default_config_is_valid_and_computes_metrics() {
    let cfg = base_config();
    assert!(cfg.validate().is_ok());
    assert_eq!(cfg.period_frames, 480);
    assert_eq!(cfg.buffer_frame_count, 1_920);
    assert_eq!(cfg.frames_to_us(480), 10_000);
    assert_eq!(cfg.fill_ratio_bps(960), 5_000);
    assert_eq!(cfg.fill_ratio_bps(3_000), 10_000);
    assert_eq!(cfg.classify_zone(0), PaddingZone::Underrun);
    assert_eq!(cfg.classify_zone(200), PaddingZone::CriticalLow);
    assert_eq!(cfg.classify_zone(960), PaddingZone::Optimal);
    assert_eq!(cfg.classify_zone(1_600), PaddingZone::High);
    assert_eq!(cfg.classify_zone(2_000), PaddingZone::Overflow);
}

#[test]
fn config_validation_rejects_invalid_bounds_in_chinese() {
    let mut cfg = base_config();
    cfg.buffer_frame_count = 0;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(PaddingSpecError::ZeroBufferFrames)));
    if let Some(e) = err {
        assert!(e.to_string().contains("缓冲区总帧数"));
    }

    let mut cfg = base_config();
    cfg.low_watermark_frames = 1_500;
    cfg.high_watermark_frames = 1_200;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(PaddingSpecError::InvalidWatermarks { .. })
    ));

    let mut cfg = base_config();
    cfg.sample_rate_hz = 1_000;
    assert!(matches!(
        cfg.validate().err(),
        Some(PaddingSpecError::InvalidSampleRate { .. })
    ));

    let mut cfg = base_config();
    cfg.channels = 0;
    assert!(matches!(
        cfg.validate().err(),
        Some(PaddingSpecError::InvalidChannels { .. })
    ));
}

#[test]
fn optimal_callback_writes_nominal_block_and_tracks_bounds() {
    let mut tracker = match WasapiPaddingTracker::new(base_config()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let decision = match tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 960,
        timestamp_us: 10_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 800,
        reported_glitches: 0,
    }) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "处理回调失败: {e}");
            return;
        }
    };
    assert_eq!(decision.zone, PaddingZone::Optimal);
    assert_eq!(decision.state_after, UnderrunRecoveryState::Healthy);
    assert_eq!(decision.available_frames, 960);
    assert_eq!(decision.recommended_frames, 480);
    assert_eq!(decision.action, RecoveryAction::WriteNominalBlock);
    assert_eq!(decision.silence_pad_frames, 0);
    assert_eq!(tracker.min_padding_seen(), 960);
    assert_eq!(tracker.max_padding_seen(), 960);
}

#[test]
fn critical_low_triggers_boost_and_debouncing() {
    let mut tracker = match WasapiPaddingTracker::new(base_config()) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let d1 = match tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 240,
        timestamp_us: 10_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 1_200,
        reported_glitches: 0,
    }) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "处理回调失败: {e}");
            return;
        }
    };
    assert_eq!(d1.zone, PaddingZone::CriticalLow);
    assert_eq!(d1.state_after, UnderrunRecoveryState::Debouncing);
    assert_eq!(d1.action, RecoveryAction::WriteBoostedBlock);
    assert_eq!(d1.recommended_frames, 960);

    let d2 = match tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 960,
        timestamp_us: 20_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 700,
        reported_glitches: 0,
    }) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "处理回调失败: {e}");
            return;
        }
    };
    assert_eq!(d2.state_after, UnderrunRecoveryState::Healthy);
}

#[test]
fn consecutive_underruns_escalate_to_reopen_and_quarantine() {
    let mut cfg = base_config();
    cfg.consecutive_underrun_threshold = 2;
    cfg.max_recovery_attempts = 2;
    let mut tracker = match WasapiPaddingTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let d1 = match tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 0,
        timestamp_us: 10_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 900,
        reported_glitches: 1,
    }) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "处理失败: {e}");
            return;
        }
    };
    assert_eq!(d1.state_after, UnderrunRecoveryState::Debouncing);
    assert_eq!(d1.action, RecoveryAction::PrebufferReset);

    let d2 = match tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 0,
        timestamp_us: 20_000,
        event_kind: CallbackEventKind::WaitTimeout,
        callback_duration_us: 0,
        reported_glitches: 1,
    }) {
        Ok(d) => d,
        Err(e) => {
            assert!(false, "处理失败: {e}");
            return;
        }
    };
    assert_eq!(d2.state_after, UnderrunRecoveryState::FallbackSilence);
    assert_eq!(d2.action, RecoveryAction::OutputSilenceAndReopen);
    assert_eq!(tracker.timeout_count(), 1);
    assert_eq!(tracker.underrun_count(), 2);

    let reopen_fail = tracker.complete_reopen(false, 25_000);
    assert_eq!(reopen_fail, Ok(UnderrunRecoveryState::Quarantined));

    let blocked = tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 960,
        timestamp_us: 30_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 500,
        reported_glitches: 0,
    });
    assert_eq!(blocked, Err(PaddingSpecError::DeviceAlreadyQuarantined));

    tracker.manual_reset();
    assert_eq!(tracker.state(), UnderrunRecoveryState::Healthy);
}

#[test]
fn successful_reopen_requires_healthy_window_to_clear_recovering() {
    let mut cfg = base_config();
    cfg.consecutive_underrun_threshold = 1;
    cfg.healthy_callbacks_to_recover = 2;
    let mut tracker = match WasapiPaddingTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let _ = tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 0,
        timestamp_us: 1_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 400,
        reported_glitches: 1,
    });
    assert_eq!(tracker.state(), UnderrunRecoveryState::FallbackSilence);
    assert_eq!(
        tracker.complete_reopen(true, 2_000),
        Ok(UnderrunRecoveryState::Recovering)
    );

    let _ = tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 960,
        timestamp_us: 12_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 400,
        reported_glitches: 0,
    });
    assert_eq!(tracker.state(), UnderrunRecoveryState::Recovering);

    let _ = tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 960,
        timestamp_us: 22_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 400,
        reported_glitches: 0,
    });
    assert_eq!(tracker.state(), UnderrunRecoveryState::Healthy);
    assert_eq!(tracker.recovery_attempts(), 0);
}

#[test]
fn capture_direction_high_zone_and_non_monotonic_timestamp() {
    let mut cfg = base_config();
    cfg.direction = WasapiStreamDirection::Capture;
    let mut tracker = match WasapiPaddingTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let d = match tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 1_600,
        timestamp_us: 50_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 300,
        reported_glitches: 0,
    }) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "处理失败: {e}");
            return;
        }
    };
    assert_eq!(d.zone, PaddingZone::High);
    assert_eq!(d.available_frames, 1_600);
    assert_eq!(d.action, RecoveryAction::WriteBoostedBlock);
    assert_eq!(d.recommended_frames, 960);

    let err = tracker.process_callback(PaddingSnapshot {
        current_padding_frames: 480,
        timestamp_us: 40_000,
        event_kind: CallbackEventKind::BufferReady,
        callback_duration_us: 300,
        reported_glitches: 0,
    });
    assert_eq!(
        err,
        Err(PaddingSpecError::NonMonotonicTimestamp {
            previous_us: 50_000,
            current_us: 40_000,
        })
    );
}

#[test]
fn summary_fingerprint_and_bounded_underrun_set() {
    let mut cfg = base_config();
    cfg.max_recorded_underruns = 2;
    cfg.consecutive_underrun_threshold = 10;
    let mut tracker = match WasapiPaddingTracker::new(cfg) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    for ts in [10_000_u64, 20_000_u64, 30_000_u64] {
        let _ = tracker.process_callback(PaddingSnapshot {
            current_padding_frames: 0,
            timestamp_us: ts,
            event_kind: CallbackEventKind::BufferReady,
            callback_duration_us: 500,
            reported_glitches: 1,
        });
    }
    assert_eq!(tracker.underrun_timestamps().len(), 2);
    assert!(tracker.underrun_timestamps().contains(&20_000));
    assert!(tracker.underrun_timestamps().contains(&30_000));
    assert!(tracker.zone_counts().contains_key(&PaddingZone::Underrun));
    let summary = tracker.summary_zh();
    assert!(summary.contains("WASAPI渲染输出"));
    assert!(summary.contains("欠载=3"));
    assert_eq!(tracker.fingerprint_hex().len(), 16);
}
