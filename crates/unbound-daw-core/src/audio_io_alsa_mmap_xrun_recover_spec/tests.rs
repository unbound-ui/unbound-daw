use super::{
    AlsaErrnoCode, AlsaMmapRingConfig, AlsaMmapRingPointers, AlsaMmapXrunError,
    AlsaMmapXrunStateMachine, AlsaPcmState, AlsaRecoveryPolicy, AlsaSampleFormat,
    AlsaStreamDirection, RecoveryAction, XrunKind, XrunTriggerSource, apply_silence_fill,
    detect_xrun, plan_prefill_silence, plan_silence_fill,
};

fn sample_playback_config() -> AlsaMmapRingConfig {
    AlsaMmapRingConfig {
        direction: AlsaStreamDirection::Playback,
        sample_format: AlsaSampleFormat::F32Le,
        sample_rate_hz: 48_000,
        channels: 2,
        period_frames: 256,
        period_count: 4,
        start_threshold_frames: 512,
        stop_threshold_frames: 1024,
        avail_min_frames: 256,
        boundary_frames: 1024 * 1024,
        silence_threshold_frames: 256,
        silence_size_frames: 512,
    }
}

fn sample_capture_config() -> AlsaMmapRingConfig {
    AlsaMmapRingConfig {
        direction: AlsaStreamDirection::Capture,
        sample_format: AlsaSampleFormat::S24ThreeLe,
        sample_rate_hz: 96_000,
        channels: 4,
        period_frames: 128,
        period_count: 4,
        start_threshold_frames: 128,
        stop_threshold_frames: 512,
        avail_min_frames: 128,
        boundary_frames: 512 * 1024,
        silence_threshold_frames: 0,
        silence_size_frames: 0,
    }
}

fn sample_policy() -> AlsaRecoveryPolicy {
    AlsaRecoveryPolicy {
        max_retries_per_incident: 3,
        max_consecutive_xruns: 4,
        base_backoff_us: 500,
        max_backoff_us: 8_000,
        prefill_silence_on_playback: true,
        auto_start_after_prefill: true,
        resume_poll_limit: 5,
    }
}

#[test]
fn config_validation_rejects_invalid_geometry_and_emits_chinese_error() {
    let mut bad = sample_playback_config();
    bad.boundary_frames = 1000;
    let err = bad.validate();
    assert!(matches!(
        err,
        Err(AlsaMmapXrunError::InvalidBoundary { .. })
    ));
    if let Err(e) = err {
        let msg = e.to_string();
        assert!(msg.contains("指针回绕边界非法"));
    }

    let mut bad_rate = sample_playback_config();
    bad_rate.sample_rate_hz = 1_000;
    assert!(matches!(
        bad_rate.validate(),
        Err(AlsaMmapXrunError::InvalidSampleRate { .. })
    ));
}

#[test]
fn playback_and_capture_pointer_wraparound_avail_and_delay() -> Result<(), AlsaMmapXrunError> {
    let pb = sample_playback_config();
    let pb_ptrs = AlsaMmapRingPointers {
        hw_ptr: 1024 * 1024 - 128,
        appl_ptr: 128,
    };
    assert_eq!(pb_ptrs.delay_frames(&pb)?, 256);
    assert_eq!(pb_ptrs.avail_frames(&pb)?, 768);

    let cap = sample_capture_config();
    let cap_ptrs = AlsaMmapRingPointers {
        hw_ptr: 64,
        appl_ptr: 512 * 1024 - 64,
    };
    assert_eq!(cap_ptrs.avail_frames(&cap)?, 128);
    assert_eq!(cap_ptrs.delay_frames(&cap)?, 128);
    Ok(())
}

#[test]
fn detects_playback_underrun_by_pointer_threshold_and_epipe() -> Result<(), AlsaMmapXrunError> {
    let cfg = sample_playback_config();
    let over_ptrs = AlsaMmapRingPointers {
        hw_ptr: 1024,
        appl_ptr: 1024,
    };
    let report = detect_xrun(&cfg, AlsaPcmState::Running, &over_ptrs, None)?;
    assert!(report.detected);
    assert_eq!(report.kind, Some(XrunKind::Underrun));
    assert_eq!(
        report.trigger,
        Some(XrunTriggerSource::PointerThresholdExceeded)
    );
    assert_eq!(report.avail_frames, 1024);
    assert_eq!(report.deficit_frames, 1);

    let epipe_report = detect_xrun(
        &cfg,
        AlsaPcmState::Running,
        &AlsaMmapRingPointers {
            hw_ptr: 100,
            appl_ptr: 400,
        },
        Some(AlsaErrnoCode::from_raw(-32)),
    )?;
    assert!(epipe_report.detected);
    assert_eq!(epipe_report.kind, Some(XrunKind::Underrun));
    assert_eq!(epipe_report.trigger, Some(XrunTriggerSource::ErrnoEpipe));
    Ok(())
}

#[test]
fn detects_capture_overrun_and_suspended_and_disconnected() -> Result<(), AlsaMmapXrunError> {
    let cap = sample_capture_config();
    let overrun = detect_xrun(
        &cap,
        AlsaPcmState::Running,
        &AlsaMmapRingPointers {
            hw_ptr: 512,
            appl_ptr: 0,
        },
        None,
    )?;
    assert!(overrun.detected);
    assert_eq!(overrun.kind, Some(XrunKind::Overrun));

    let suspended = detect_xrun(
        &cap,
        AlsaPcmState::Running,
        &AlsaMmapRingPointers::zero(),
        Some(AlsaErrnoCode::from_raw(-86)),
    )?;
    assert!(suspended.detected);
    assert_eq!(suspended.kind, Some(XrunKind::Suspended));
    assert_eq!(suspended.observed_state, AlsaPcmState::Suspended);

    let disconnected = detect_xrun(
        &cap,
        AlsaPcmState::Running,
        &AlsaMmapRingPointers::zero(),
        Some(AlsaErrnoCode::from_raw(19)),
    )?;
    assert!(disconnected.detected);
    assert_eq!(disconnected.kind, Some(XrunKind::DeviceDisconnected));
    assert_eq!(disconnected.observed_state, AlsaPcmState::Disconnected);
    Ok(())
}

#[test]
fn silence_fill_splits_wrapped_ring_and_respects_u8_bias() -> Result<(), AlsaMmapXrunError> {
    let mut cfg = sample_playback_config();
    cfg.sample_format = AlsaSampleFormat::U8;
    cfg.channels = 2;
    cfg.period_frames = 16;
    cfg.period_count = 4;
    cfg.start_threshold_frames = 32;
    cfg.stop_threshold_frames = 64;
    cfg.avail_min_frames = 16;
    cfg.boundary_frames = 64 * 16;
    cfg.silence_threshold_frames = 16;
    cfg.silence_size_frames = 32;

    let plan = plan_silence_fill(&cfg, 56, 20)?;
    assert!(plan.wraps_ring);
    assert_eq!(plan.silence_byte, 0x80);
    assert_eq!(plan.segments.len(), 2);
    assert_eq!(plan.segments[0].offset_frames, 56);
    assert_eq!(plan.segments[0].frame_count, 8);
    assert_eq!(plan.segments[1].offset_frames, 0);
    assert_eq!(plan.segments[1].frame_count, 12);

    let mut ring = vec![0x11u8; 64 * 2];
    let written = apply_silence_fill(&plan, &mut ring)?;
    assert_eq!(written, 40);
    assert!(ring[0..24].iter().all(|b| *b == 0x80));
    assert!(ring[24..112].iter().all(|b| *b == 0x11));
    assert!(ring[112..128].iter().all(|b| *b == 0x80));

    let cap_plan = plan_prefill_silence(&sample_capture_config())?;
    assert_eq!(cap_plan.total_frames, 0);
    assert!(cap_plan.segments.is_empty());
    Ok(())
}

#[test]
fn state_machine_full_underrun_recovery_and_budget_exhaustion() -> Result<(), AlsaMmapXrunError> {
    let cfg = sample_playback_config();
    let policy = sample_policy();
    let buf_bytes = match cfg.buffer_bytes() {
        Some(v) => v,
        None => return Err(AlsaMmapXrunError::BufferSizeOverflow),
    };
    let mut ring = vec![0xFFu8; buf_bytes];

    let mut sm = AlsaMmapXrunStateMachine::new(cfg, policy)?;
    assert_eq!(sm.state(), AlsaPcmState::Prepared);
    sm.start()?;
    assert_eq!(sm.state(), AlsaPcmState::Running);

    let report = sm.report_errno(AlsaErrnoCode::Epipe)?;
    assert!(report.detected);
    assert_eq!(sm.state(), AlsaPcmState::Xrun);

    let plan = sm.plan_recovery(&report)?;
    assert_eq!(plan.kind, XrunKind::Underrun);
    assert_eq!(plan.target_state, AlsaPcmState::Running);
    assert!(plan.actions.contains(&RecoveryAction::PreparePcm));
    assert!(
        plan.actions
            .contains(&RecoveryAction::PrefillSilence { frames: 512 })
    );
    assert!(plan.actions.contains(&RecoveryAction::StartPcm));

    let missing_buf = sm.complete_recovery(&plan, None);
    assert!(matches!(
        missing_buf,
        Err(AlsaMmapXrunError::MissingRingBufferForSilenceFill)
    ));

    let resumed_state = sm.complete_recovery(&plan, Some(&mut ring))?;
    assert_eq!(resumed_state, AlsaPcmState::Running);
    assert_eq!(sm.pointers().hw_ptr, 0);
    assert_eq!(sm.pointers().appl_ptr, 512);
    assert_eq!(sm.total_recoveries(), 1);
    assert_eq!(sm.total_silence_frames_written(), 512);
    assert!(ring[0..512 * 8].iter().all(|b| *b == 0x00));
    assert!(ring[512 * 8..].iter().all(|b| *b == 0xFF));

    let fp_before = sm.spec_fingerprint();
    sm.record_healthy_period()?;
    assert_eq!(sm.consecutive_xruns(), 0);
    assert_eq!(sm.spec_fingerprint(), fp_before);

    for _ in 0..4 {
        let rep = sm.report_errno(AlsaErrnoCode::Epipe)?;
        let _ = sm.plan_recovery(&rep)?;
    }
    let fifth_rep = sm.report_errno(AlsaErrnoCode::Epipe)?;
    let exhausted = sm.plan_recovery(&fifth_rep);
    assert!(matches!(
        exhausted,
        Err(AlsaMmapXrunError::RecoveryBudgetExhausted { .. })
    ));
    Ok(())
}

#[test]
fn backoff_schedule_is_exponential_and_capped() {
    let policy = sample_policy();
    assert_eq!(policy.backoff_us_for_attempt(0), 500);
    assert_eq!(policy.backoff_us_for_attempt(1), 1_000);
    assert_eq!(policy.backoff_us_for_attempt(2), 2_000);
    assert_eq!(policy.backoff_us_for_attempt(3), 4_000);
    assert_eq!(policy.backoff_us_for_attempt(4), 8_000);
    assert_eq!(policy.backoff_us_for_attempt(10), 8_000);
}
