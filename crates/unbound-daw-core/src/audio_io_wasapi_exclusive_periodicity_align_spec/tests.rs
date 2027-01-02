use super::{
    ClockJitterGuard, ExclusiveStreamFormat, InitHresultCode, InitPhase, JitterGuardAction,
    JitterGuardConfig, PeriodicityAlignError, PeriodicityReinitConfig,
    PeriodicityReinitStateMachine, ReinitDirective, WasapiShareMode, build_audit_summary,
    compute_aligned_duration_hns, compute_dma_aligned_frames, compute_frames_from_hns,
    hresult_buffer_size_not_aligned, hresult_device_in_use, hresult_ok, is_dma_aligned,
    reftimes_per_millisec, reftimes_per_sec,
};

fn default_format_48k_stereo_32() -> ExclusiveStreamFormat {
    ExclusiveStreamFormat {
        sample_rate_hz: 48_000,
        channels: 2,
        bits_per_sample: 32,
        block_align_bytes: 8,
        dma_alignment_bytes: 128,
    }
}

fn default_jitter_config() -> JitterGuardConfig {
    JitterGuardConfig {
        max_period_jitter_hns: 2_000,
        max_drift_ppm: 500,
        max_consecutive_jitter_violations: 3,
        safety_headroom_pct: 25,
    }
}

fn default_reinit_config(allow_shared_fallback: bool) -> PeriodicityReinitConfig {
    PeriodicityReinitConfig {
        share_mode: WasapiShareMode::ExclusiveEventDriven,
        requested_buffer_hns: 100_000,
        requested_period_hns: 100_000,
        device_default_period_hns: 100_000,
        device_min_period_hns: 30_000,
        max_reinit_attempts: 2,
        allow_shared_fallback,
        jitter_guard: default_jitter_config(),
    }
}

#[test]
fn test_constants_and_hresult_mapping() {
    assert_eq!(reftimes_per_sec(), 10_000_000);
    assert_eq!(reftimes_per_millisec(), 10_000);
    assert_eq!(InitHresultCode::from_raw(hresult_ok()), InitHresultCode::Ok);
    assert_eq!(
        InitHresultCode::from_raw(hresult_buffer_size_not_aligned()),
        InitHresultCode::BufferSizeNotAligned
    );
    assert_eq!(
        InitHresultCode::from_raw(hresult_device_in_use()),
        InitHresultCode::DeviceInUse
    );
    assert_eq!(
        InitHresultCode::BufferSizeNotAligned.to_raw(),
        hresult_buffer_size_not_aligned()
    );
}

#[test]
fn test_duration_and_frames_rounding_accuracy() {
    assert_eq!(compute_aligned_duration_hns(480, 48_000), Ok(100_000));
    assert_eq!(compute_aligned_duration_hns(128, 48_000), Ok(26_667));
    assert_eq!(compute_aligned_duration_hns(256, 44_100), Ok(58_050));
    assert_eq!(compute_aligned_duration_hns(64, 96_000), Ok(6_667));
    assert_eq!(compute_frames_from_hns(100_000, 48_000), Ok(480));
    assert_eq!(compute_frames_from_hns(26_667, 48_000), Ok(128));
    assert_eq!(
        compute_aligned_duration_hns(0, 48_000),
        Err(PeriodicityAlignError::ZeroBufferFrames)
    );
}

#[test]
fn test_dma_alignment_calculation() {
    assert!(is_dma_aligned(128, 8, 128));
    assert!(!is_dma_aligned(130, 8, 128));
    assert_eq!(compute_dma_aligned_frames(128, 8, 128), Ok(128));
    assert_eq!(compute_dma_aligned_frames(130, 8, 128), Ok(144));
    assert_eq!(compute_dma_aligned_frames(100, 4, 128), Ok(128));
    assert_eq!(
        compute_dma_aligned_frames(128, 8, 127),
        Err(PeriodicityAlignError::InvalidDmaAlignment(127))
    );
}

#[test]
fn test_format_validation_errors_in_chinese() {
    let bad_sr = ExclusiveStreamFormat::new(4_000, 2, 32, 8, 128);
    assert!(bad_sr.is_err());
    if let Err(err) = bad_sr {
        assert!(err.to_string().contains("采样率"));
    }

    let bad_align = ExclusiveStreamFormat::new(48_000, 2, 32, 4, 128);
    assert!(bad_align.is_err());
    if let Err(err) = bad_align {
        assert!(err.to_string().contains("块对齐"));
    }
}

#[test]
fn test_reinit_state_machine_success_on_second_init() {
    let fmt = default_format_48k_stereo_32();
    let cfg = default_reinit_config(true);
    let mut sm = match PeriodicityReinitStateMachine::new(fmt, cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化状态机失败: {e}");
            return;
        }
    };

    let directive = sm.handle_init_result(hresult_buffer_size_not_aligned(), Some(130));
    match directive {
        Ok(ReinitDirective::ReinitializeWith(spec)) => {
            assert_eq!(spec.buffer_frames, 144);
            assert_eq!(spec.aligned_duration_hns, 30_000);
            assert_eq!(spec.aligned_period_hns, 30_000);
            assert!(spec.dma_aligned);
            assert_eq!(sm.phase(), InitPhase::AwaitingReinit);
        }
        other => assert!(false, "预期二次初始化指令，实际收到: {other:?}"),
    }

    let second = sm.handle_init_result(hresult_ok(), Some(144));
    assert_eq!(second, Ok(ReinitDirective::InitializedReady));
    assert_eq!(sm.phase(), InitPhase::Ready);
    assert_eq!(sm.attempt_count(), 2);
    assert_eq!(sm.audit_log().len(), 2);
}

#[test]
fn test_reinit_oscillation_triggers_fallback_or_error() {
    let fmt = default_format_48k_stereo_32();
    let cfg_fallback = default_reinit_config(true);
    let mut sm_fb = match PeriodicityReinitStateMachine::new(fmt, cfg_fallback) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    assert!(
        sm_fb
            .handle_init_result(hresult_buffer_size_not_aligned(), Some(160))
            .is_ok()
    );
    let res = sm_fb.handle_init_result(hresult_buffer_size_not_aligned(), Some(160));
    match res {
        Ok(ReinitDirective::FallbackToSharedMode { reason }) => {
            assert!(reason.contains("振荡"));
            assert_eq!(sm_fb.phase(), InitPhase::FallbackShared);
        }
        other => assert!(false, "预期振荡回退，实际收到: {other:?}"),
    }

    let cfg_strict = default_reinit_config(false);
    let mut sm_strict = match PeriodicityReinitStateMachine::new(fmt, cfg_strict) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    assert!(
        sm_strict
            .handle_init_result(hresult_buffer_size_not_aligned(), Some(160))
            .is_ok()
    );
    let err = sm_strict.handle_init_result(hresult_buffer_size_not_aligned(), Some(160));
    assert_eq!(err, Err(PeriodicityAlignError::BufferFrameOscillation(160)));
    assert_eq!(sm_strict.phase(), InitPhase::Failed);
}

#[test]
fn test_reinit_retry_exhausted_and_unrecoverable_error() {
    let fmt = default_format_48k_stereo_32();
    let mut cfg = default_reinit_config(false);
    cfg.max_reinit_attempts = 1;
    let mut sm = match PeriodicityReinitStateMachine::new(fmt, cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    assert!(
        sm.handle_init_result(hresult_buffer_size_not_aligned(), Some(160))
            .is_ok()
    );
    let exhausted = sm.handle_init_result(hresult_buffer_size_not_aligned(), Some(192));
    assert_eq!(
        exhausted,
        Err(PeriodicityAlignError::RetryExhausted {
            attempts: 2,
            max_attempts: 1
        })
    );

    let mut sm2 = match PeriodicityReinitStateMachine::new(fmt, default_reinit_config(true)) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };
    let fatal = sm2.handle_init_result(hresult_device_in_use(), None);
    assert_eq!(
        fatal,
        Err(PeriodicityAlignError::UnrecoverableHresult(
            hresult_device_in_use()
        ))
    );
    assert_eq!(sm2.phase(), InitPhase::Failed);
}

#[test]
fn test_timer_driven_respects_device_min_period() {
    let fmt = default_format_48k_stereo_32();
    let mut cfg = default_reinit_config(true);
    cfg.share_mode = WasapiShareMode::ExclusiveTimerDriven;
    cfg.device_min_period_hns = 50_000;
    let mut sm = match PeriodicityReinitStateMachine::new(fmt, cfg) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "初始化失败: {e}");
            return;
        }
    };

    let res = sm.handle_init_result(hresult_buffer_size_not_aligned(), Some(128));
    match res {
        Ok(ReinitDirective::ReinitializeWith(spec)) => {
            assert_eq!(spec.aligned_duration_hns, 26_667);
            assert_eq!(spec.aligned_period_hns, 50_000);
        }
        other => assert!(false, "预期定时器模式受最小周期钳制，实际: {other:?}"),
    }
}

#[test]
fn test_clock_jitter_guard_progression_and_summary() {
    let cfg = default_jitter_config();
    let mut guard = match ClockJitterGuard::new(cfg, 100_000) {
        Ok(g) => g,
        Err(e) => {
            assert!(false, "抖动保护器初始化失败: {e}");
            return;
        }
    };

    assert_eq!(
        guard.observe_callback(1_000_000),
        Ok(JitterGuardAction::Nominal)
    );
    assert_eq!(
        guard.observe_callback(1_100_000),
        Ok(JitterGuardAction::Nominal)
    );
    assert_eq!(
        guard.observe_callback(1_200_050),
        Ok(JitterGuardAction::Nominal)
    );

    let warn = guard.observe_callback(1_302_550);
    assert!(matches!(warn, Ok(JitterGuardAction::WarnJitter { .. })));

    let expand = guard.observe_callback(1_407_050);
    assert!(matches!(
        expand,
        Ok(JitterGuardAction::ExpandSafetyHeadroom { .. })
    ));

    let trigger = guard.observe_callback(1_511_050);
    assert!(matches!(
        trigger,
        Ok(JitterGuardAction::TriggerRealign {
            consecutive_violations: 3,
            ..
        })
    ));

    assert_eq!(
        guard.observe_callback(1_500_000),
        Err(PeriodicityAlignError::NonMonotonicTimestamp {
            previous_hns: 1_511_050,
            current_hns: 1_500_000
        })
    );

    let sm = match PeriodicityReinitStateMachine::new(
        default_format_48k_stereo_32(),
        default_reinit_config(true),
    ) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "状态机初始化失败: {e}");
            return;
        }
    };
    let summary = build_audit_summary(&sm, &guard);
    assert_eq!(summary.phase, InitPhase::Initial);
    assert_eq!(summary.max_observed_jitter_hns, 4_500);
    assert!(summary.event_counters.contains_key("trigger_realign"));

    guard.reset();
    assert_eq!(guard.estimated_drift_ppm(), 0);
    assert_eq!(guard.max_observed_jitter_hns(), 0);
    assert!(guard.event_counters().is_empty());
}
