use super::*;

fn make_standard_caps() -> HwCapabilities {
    let mut rates = BTreeSet::new();
    rates.insert(44_100);
    rates.insert(48_000);
    rates.insert(96_000);

    let mut modes = BTreeSet::new();
    modes.insert(MmapAccessMode::MmapInterleaved);
    modes.insert(MmapAccessMode::MmapNonInterleaved);

    let mut formats = BTreeSet::new();
    formats.insert(AlsaSampleFormat::S16Le);
    formats.insert(AlsaSampleFormat::S32Le);
    formats.insert(AlsaSampleFormat::Float32Le);

    HwCapabilities {
        supported_rates_hz: rates,
        min_channels: 1,
        max_channels: 16,
        supported_access_modes: modes,
        supported_formats: formats,
        min_period_frames: 32,
        max_period_frames: 2048,
        min_periods: 2,
        max_periods: 8,
        min_buffer_frames: 64,
        max_buffer_frames: 8192,
        period_size_step_frames: 32,
        require_power_of_two_period: true,
        require_integer_periods: true,
        dma_alignment_bytes: 64,
        mmap_page_size_bytes: 4096,
    }
}

fn make_playback_hw() -> SolvedHwParams {
    let caps = make_standard_caps();
    let req = HwParamsRequest {
        direction: PcmDirection::Playback,
        sample_rate_hz: 48_000,
        channels: 2,
        access_mode: MmapAccessMode::MmapInterleaved,
        sample_format: AlsaSampleFormat::S32Le,
        desired_period_frames: 128,
        desired_periods: 3,
        allow_nearest_snap: false,
    };
    match solve_hw_params(&caps, &req) {
        Ok(solved) => solved,
        Err(err) => {
            assert!(false, "{}", err);
            loop {}
        }
    }
}

fn make_capture_hw() -> SolvedHwParams {
    let caps = make_standard_caps();
    let req = HwParamsRequest {
        direction: PcmDirection::Capture,
        sample_rate_hz: 48_000,
        channels: 2,
        access_mode: MmapAccessMode::MmapNonInterleaved,
        sample_format: AlsaSampleFormat::S32Le,
        desired_period_frames: 128,
        desired_periods: 3,
        allow_nearest_snap: false,
    };
    match solve_hw_params(&caps, &req) {
        Ok(solved) => solved,
        Err(err) => {
            assert!(false, "{}", err);
            loop {}
        }
    }
}

#[test]
fn test_hw_params_interleaved_and_non_interleaved_layout() {
    let caps = make_standard_caps();
    let interleaved = make_playback_hw();
    assert_eq!(interleaved.buffer_frames, 384);
    assert_eq!(interleaved.layout.frame_bytes, 8);
    assert_eq!(interleaved.layout.period_bytes, 1024);
    assert_eq!(interleaved.layout.buffer_bytes, 3072);
    assert_eq!(interleaved.layout.mapped_bytes_page_aligned, 4096);
    assert_eq!(interleaved.layout.page_count, 1);
    assert_eq!(interleaved.layout.channel_areas.len(), 2);
    assert_eq!(interleaved.layout.channel_areas[0].byte_offset, 0);
    assert_eq!(interleaved.layout.channel_areas[1].byte_offset, 4);
    assert_eq!(interleaved.layout.channel_areas[1].stride_bytes, 8);
    assert_eq!(
        resolve_sample_byte_offset(&interleaved.layout, 1, 10),
        Ok(84)
    );
    assert!(resolve_sample_byte_offset(&interleaved.layout, 2, 0).is_err());

    let non_interleaved = make_capture_hw();
    assert_eq!(non_interleaved.layout.channel_areas[0].byte_offset, 0);
    assert_eq!(non_interleaved.layout.channel_areas[0].stride_bytes, 4);
    assert_eq!(non_interleaved.layout.channel_areas[0].plane_bytes, 1536);
    assert_eq!(non_interleaved.layout.channel_areas[1].byte_offset, 1536);
    assert_eq!(
        resolve_sample_byte_offset(&non_interleaved.layout, 1, 10),
        Ok(1576)
    );

    let snap_req = HwParamsRequest {
        direction: PcmDirection::Playback,
        sample_rate_hz: 47_000,
        channels: 2,
        access_mode: MmapAccessMode::MmapInterleaved,
        sample_format: AlsaSampleFormat::Float32Le,
        desired_period_frames: 200,
        desired_periods: 1,
        allow_nearest_snap: true,
    };
    let snapped = match solve_hw_params(&caps, &snap_req) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(snapped.sample_rate_hz, 48_000);
    assert_eq!(snapped.period_frames, 256);
    assert_eq!(snapped.periods, 2);
    assert!(snapped.snapped_fields.contains("sample_rate_hz"));
    assert!(snapped.snapped_fields.contains("period_frames"));
    assert!(snapped.snapped_fields.contains("periods"));
}

#[test]
fn test_hw_params_rejection_uses_zh_errors() {
    let caps = make_standard_caps();
    let bad_rate = HwParamsRequest {
        direction: PcmDirection::Playback,
        sample_rate_hz: 192_000,
        channels: 2,
        access_mode: MmapAccessMode::MmapInterleaved,
        sample_format: AlsaSampleFormat::S32Le,
        desired_period_frames: 128,
        desired_periods: 2,
        allow_nearest_snap: false,
    };
    let err = match solve_hw_params(&caps, &bad_rate) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("采样率"));

    let bad_mode = HwParamsRequest {
        direction: PcmDirection::Playback,
        sample_rate_hz: 48_000,
        channels: 2,
        access_mode: MmapAccessMode::MmapComplex,
        sample_format: AlsaSampleFormat::S32Le,
        desired_period_frames: 128,
        desired_periods: 2,
        allow_nearest_snap: false,
    };
    let err_mode = match solve_hw_params(&caps, &bad_mode) {
        Ok(_) => {
            assert!(false);
            return;
        }
        Err(e) => e,
    };
    assert!(err_mode.to_string().contains("内存映射访问模式"));
}

#[test]
fn test_sw_params_and_avail_min_wakeup_evaluation() {
    let hw = make_playback_hw();
    let sw_req = SwParamsRequest {
        avail_min_frames: 100,
        start_threshold_frames: 128,
        stop_policy: StopThresholdPolicy::AtBufferSize,
        silence_threshold_frames: 0,
        silence_size_frames: 0,
        period_event: true,
        tstamp_mode: TstampMode::Enable,
        tstamp_type: TstampType::MonotonicRaw,
        align_avail_min_to_period: true,
    };
    let sw = match solve_sw_params(&hw, &sw_req) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(sw.avail_min_frames, 128);
    assert_eq!(sw.stop_threshold_frames, 384);
    assert!(sw.xrun_detection_enabled);
    assert!(!sw.free_wheel_mode);
    assert_eq!(sw.warnings.len(), 1);

    let ptrs_sleep = MmapRingPointers {
        appl_ptr: 300,
        hw_ptr: 0,
        boundary: sw.boundary_frames,
    };
    let eval_sleep = match evaluate_mmap_wakeup(&hw, &sw, &ptrs_sleep) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(eval_sleep.avail_frames, 84);
    assert_eq!(eval_sleep.delay_frames, 300);
    assert!(!eval_sleep.should_wake_poll);
    assert!(!eval_sleep.xrun_detected);

    let ptrs_wake = MmapRingPointers {
        appl_ptr: 100,
        hw_ptr: sw.boundary_frames - 100,
        boundary: sw.boundary_frames,
    };
    let eval_wake = match evaluate_mmap_wakeup(&hw, &sw, &ptrs_wake) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(eval_wake.delay_frames, 200);
    assert_eq!(eval_wake.avail_frames, 184);
    assert!(eval_wake.should_wake_poll);
    assert_eq!(eval_wake.ready_periods, 1);

    let ptrs_xrun = MmapRingPointers {
        appl_ptr: 50,
        hw_ptr: 90,
        boundary: sw.boundary_frames,
    };
    let eval_xrun = match evaluate_mmap_wakeup(&hw, &sw, &ptrs_xrun) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(eval_xrun.xrun_detected);
    assert!(eval_xrun.should_wake_poll);
}

#[test]
fn test_sw_params_free_wheel_and_capture_wakeup() {
    let cap_hw = make_capture_hw();
    let sw_req = SwParamsRequest {
        avail_min_frames: 128,
        start_threshold_frames: 1,
        stop_policy: StopThresholdPolicy::AtBoundaryFreeWheel,
        silence_threshold_frames: 0,
        silence_size_frames: 0,
        period_event: false,
        tstamp_mode: TstampMode::Enable,
        tstamp_type: TstampType::Monotonic,
        align_avail_min_to_period: true,
    };
    let sw = match solve_sw_params(&cap_hw, &sw_req) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(sw.free_wheel_mode);
    assert!(!sw.xrun_detection_enabled);

    let ptrs = MmapRingPointers {
        appl_ptr: sw.boundary_frames - 64,
        hw_ptr: 192,
        boundary: sw.boundary_frames,
    };
    let eval = match evaluate_mmap_wakeup(&cap_hw, &sw, &ptrs) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(eval.avail_frames, 256);
    assert_eq!(eval.ready_periods, 2);
    assert!(eval.should_wake_poll);
    assert!(!eval.xrun_detected);
}

#[test]
fn test_xrun_epipe_recovery_and_escalation() {
    let hw = make_playback_hw();
    let sw = match solve_sw_params(
        &hw,
        &SwParamsRequest {
            avail_min_frames: 128,
            start_threshold_frames: 128,
            stop_policy: StopThresholdPolicy::AtBufferSize,
            silence_threshold_frames: 0,
            silence_size_frames: 0,
            period_event: true,
            tstamp_mode: TstampMode::Enable,
            tstamp_type: TstampType::MonotonicRaw,
            align_avail_min_to_period: true,
        },
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let policy = XrunRecoveryPolicy {
        max_consecutive_xruns: 5,
        max_estrpipe_resume_retries: 2,
        silence_prefill_periods: 2,
        escalate_to_device_reopen_after_xruns: 3,
        sliding_window_ms: 5_000,
        auto_start_after_prefill: true,
    };
    let mut sm = match XrunRecoveryStateMachine::new(hw, sw, policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(sm.prepare().is_ok());
    assert!(sm.start().is_ok());

    let p1 = match sm.handle_error(AlsaErrorCode::Epipe, 1000, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(p1.to_state, PcmState::Running);
    assert_eq!(p1.silence_prefill_frames, 256);
    assert_eq!(p1.silence_prefill_bytes, 2048);
    assert!(!p1.requires_reopen);
    assert_eq!(sm.consecutive_xruns, 1);

    assert!(sm.notify_clean_period(1200).is_ok());
    assert_eq!(sm.consecutive_xruns, 0);

    assert!(sm.handle_error(AlsaErrorCode::Epipe, 2000, true).is_ok());
    assert!(sm.handle_error(AlsaErrorCode::Epipe, 2100, true).is_ok());
    let p3 = match sm.handle_error(AlsaErrorCode::Epipe, 2200, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(p3.requires_reopen);
    assert_eq!(p3.to_state, PcmState::Disconnected);
    assert_eq!(sm.xruns_in_window(2200), 4);
    assert!(sm.state_fingerprint().starts_with("alsa-mmap-v1:"));
}

#[test]
fn test_estrpipe_suspend_resume_and_fallback() {
    let hw = make_playback_hw();
    let sw = match solve_sw_params(
        &hw,
        &SwParamsRequest {
            avail_min_frames: 128,
            start_threshold_frames: 256,
            stop_policy: StopThresholdPolicy::AtBufferSize,
            silence_threshold_frames: 0,
            silence_size_frames: 0,
            period_event: false,
            tstamp_mode: TstampMode::Enable,
            tstamp_type: TstampType::Monotonic,
            align_avail_min_to_period: true,
        },
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let policy = XrunRecoveryPolicy {
        max_consecutive_xruns: 4,
        max_estrpipe_resume_retries: 1,
        silence_prefill_periods: 1,
        escalate_to_device_reopen_after_xruns: 4,
        sliding_window_ms: 10_000,
        auto_start_after_prefill: true,
    };
    let mut sm = match XrunRecoveryStateMachine::new(hw, sw, policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert!(sm.prepare().is_ok());
    assert!(sm.start().is_ok());

    let r1 = match sm.handle_error(AlsaErrorCode::Estrpipe, 500, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(r1.to_state, PcmState::Suspended);
    assert_eq!(
        r1.steps,
        vec![
            RecoveryStep::AwaitResumeSignal,
            RecoveryStep::CallSndPcmResume,
        ]
    );
    assert!(sm.complete_resume_success().is_ok());
    assert_eq!(sm.state, PcmState::Running);

    assert!(sm.handle_error(AlsaErrorCode::Estrpipe, 600, true).is_ok());
    let r_fallback = match sm.handle_error(AlsaErrorCode::Estrpipe, 700, true) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(r_fallback.to_state, PcmState::Running);
    assert_eq!(r_fallback.silence_prefill_frames, 128);
    assert!(r_fallback.steps.contains(&RecoveryStep::CallSndPcmPrepare));
    assert!(r_fallback.steps.contains(&RecoveryStep::CallSndPcmStart));
}

#[test]
fn test_duplex_pcm_link_validation_and_drift() {
    let pb_hw = make_playback_hw();
    let cap_hw = make_capture_hw();
    let sw_req = SwParamsRequest {
        avail_min_frames: 128,
        start_threshold_frames: 128,
        stop_policy: StopThresholdPolicy::AtBufferSize,
        silence_threshold_frames: 0,
        silence_size_frames: 0,
        period_event: true,
        tstamp_mode: TstampMode::Enable,
        tstamp_type: TstampType::MonotonicRaw,
        align_avail_min_to_period: true,
    };
    let pb_sw = match solve_sw_params(&pb_hw, &sw_req) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    let cap_sw = match solve_sw_params(&cap_hw, &sw_req) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };

    let playback = DuplexStreamEndpoint {
        stream_id: "hw:0,0:playback".to_string(),
        card_index: 0,
        device_index: 0,
        subdevice_index: 0,
        clock_domain_id: "card0-wordclock".to_string(),
        hw: pb_hw,
        sw: pb_sw.clone(),
        state: PcmState::Prepared,
        supports_hw_sync_start: true,
    };
    let mut capture = DuplexStreamEndpoint {
        stream_id: "hw:0,0:capture".to_string(),
        card_index: 0,
        device_index: 0,
        subdevice_index: 0,
        clock_domain_id: "card0-wordclock".to_string(),
        hw: cap_hw,
        sw: cap_sw.clone(),
        state: PcmState::Prepared,
        supports_hw_sync_start: true,
    };

    let strict_policy = DuplexLinkPolicy {
        require_same_card: true,
        require_same_clock_domain: true,
        require_matching_period_frames: true,
        require_matching_buffer_frames: true,
        require_matching_sample_rate: true,
        max_phase_drift_frames: 4,
        allow_software_fallback_sync: false,
    };
    let report = match validate_duplex_pcm_link(&playback, &capture, &strict_policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(report.link_mode, DuplexLinkMode::HardwarePcmLink);
    assert_eq!(report.round_trip_latency_frames, 512);
    assert!(report.checks_passed.contains("hardware_pcm_link"));
    assert!(report.fingerprint.starts_with("alsa-link-v1:"));

    capture.card_index = 1;
    let strict_err = validate_duplex_pcm_link(&playback, &capture, &strict_policy);
    assert!(strict_err.is_err());

    let fallback_policy = DuplexLinkPolicy {
        allow_software_fallback_sync: true,
        ..strict_policy.clone()
    };
    let fallback_report = match validate_duplex_pcm_link(&playback, &capture, &fallback_policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(
        fallback_report.link_mode,
        DuplexLinkMode::SoftwareCoordinatedStart
    );
    assert!(!fallback_report.warnings.is_empty());

    let pb_ptr = MmapRingPointers {
        appl_ptr: 256,
        hw_ptr: 2,
        boundary: pb_sw.boundary_frames,
    };
    let cap_ptr = MmapRingPointers {
        appl_ptr: 0,
        hw_ptr: pb_sw.boundary_frames - 1,
        boundary: cap_sw.boundary_frames,
    };
    let drift_ok = match check_duplex_phase_drift(&pb_ptr, &cap_ptr, &strict_policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(drift_ok.signed_drift_frames, 3);
    assert!(drift_ok.within_tolerance);
    assert!(!drift_ok.resync_required);

    let pb_ptr_bad = MmapRingPointers {
        appl_ptr: 256,
        hw_ptr: 10,
        boundary: pb_sw.boundary_frames,
    };
    let drift_bad = match check_duplex_phase_drift(&pb_ptr_bad, &cap_ptr, &strict_policy) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "{}", err);
            return;
        }
    };
    assert_eq!(drift_bad.abs_drift_frames, 11);
    assert!(!drift_bad.within_tolerance);
    assert!(drift_bad.resync_required);
}
