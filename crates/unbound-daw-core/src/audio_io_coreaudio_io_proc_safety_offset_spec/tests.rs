use super::*;

fn sample_snapshot(sample_rate_hz: f64, buffer_frame_size: u32) -> HardwareLatencySnapshot {
    match HardwareLatencySnapshot::new(sample_rate_hz, buffer_frame_size) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    }
}

fn assert_ok<T>(res: Result<T, SafetyOffsetError>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "{err}");
            loop {}
        }
    }
}

#[test]
fn property_selector_validation() {
    let q_saft = assert_ok(validate_property_selector(
        0x7361_6674,
        IoDirection::Output,
        0,
    ));
    assert_eq!(q_saft.kind, CoreAudioPropertyKind::SafetyOffset);

    let q_ltnc = assert_ok(validate_property_selector(
        0x6C74_6E63,
        IoDirection::Input,
        0,
    ));
    assert_eq!(q_ltnc.kind, CoreAudioPropertyKind::DeviceLatency);

    let q_sltc = assert_ok(validate_property_selector(
        0x736C_7463,
        IoDirection::Output,
        1,
    ));
    assert_eq!(q_sltc.kind, CoreAudioPropertyKind::StreamLatency);

    let q_fsiz = assert_ok(validate_property_selector(
        0x6673_697A,
        IoDirection::Input,
        0,
    ));
    assert_eq!(q_fsiz.kind, CoreAudioPropertyKind::BufferFrameSize);

    let err = validate_property_selector(0xDEAD_BEEF, IoDirection::Input, 0);
    assert!(matches!(
        err,
        Err(SafetyOffsetError::InvalidPropertySelector {
            selector: 0xDEAD_BEEF
        })
    ));
}

#[test]
fn effective_safety_offset_margin_and_floor() {
    let floor_val = assert_ok(compute_effective_safety_offset(
        4,
        64,
        15,
        IoDirection::Output,
    ));
    assert_eq!(floor_val, 16);

    let padded = assert_ok(compute_effective_safety_offset(
        100,
        128,
        15,
        IoDirection::Input,
    ));
    assert_eq!(padded, 115);

    let ceil_rounded = assert_ok(compute_effective_safety_offset(
        101,
        128,
        15,
        IoDirection::Output,
    ));
    assert_eq!(ceil_rounded, 117);

    assert!(matches!(
        compute_effective_safety_offset(100, 0, 15, IoDirection::Input),
        Err(SafetyOffsetError::ZeroBufferFrameSize)
    ));
    assert!(matches!(
        compute_effective_safety_offset(100, 128, 250, IoDirection::Input),
        Err(SafetyOffsetError::InvalidSafetyMarginPercent { .. })
    ));
}

#[test]
fn round_trip_latency_aggregation_with_multi_streams() {
    let mut snapshot = sample_snapshot(48_000.0, 128);
    assert_ok(snapshot.set_device_latency(IoDirection::Input, 32));
    assert_ok(snapshot.set_device_latency(IoDirection::Output, 40));
    assert_ok(snapshot.set_safety_offset(IoDirection::Input, 64));
    assert_ok(snapshot.set_safety_offset(IoDirection::Output, 80));
    assert_ok(snapshot.set_safety_margin_percent(20));

    assert_ok(snapshot.register_stream(StreamLatencyRecord {
        stream_id: 1,
        direction: IoDirection::Input,
        channel_count: 2,
        stream_latency_frames: 12,
        stream_sample_rate_hz: 48_000.0,
    }));
    assert_ok(snapshot.register_stream(StreamLatencyRecord {
        stream_id: 2,
        direction: IoDirection::Input,
        channel_count: 8,
        stream_latency_frames: 24,
        stream_sample_rate_hz: 48_000.0,
    }));
    assert_ok(snapshot.register_stream(StreamLatencyRecord {
        stream_id: 10,
        direction: IoDirection::Output,
        channel_count: 2,
        stream_latency_frames: 18,
        stream_sample_rate_hz: 48_000.0,
    }));

    let report = assert_ok(snapshot.compute_round_trip());
    assert_eq!(report.input.min_stream_latency_frames, 12);
    assert_eq!(report.input.max_stream_latency_frames, 24);
    assert_eq!(report.input.effective_safety_offset_frames, 77);
    assert_eq!(report.input.total_frames, 32 + 24 + 77 + 128);

    assert_eq!(report.output.effective_safety_offset_frames, 96);
    assert_eq!(report.output.total_frames, 40 + 18 + 96 + 128);

    assert_eq!(report.software_buffer_contribution_frames, 256);
    assert_eq!(report.hardware_fixed_latency_frames, 32 + 24 + 40 + 18);
    assert_eq!(report.safety_overhead_frames, 77 + 96);
    assert_eq!(report.round_trip_frames, 261 + 282);
    assert_eq!(
        report.recommended_pdc_delay_frames,
        report.round_trip_frames
    );
    assert!((report.round_trip_ms - (543.0 * 1_000.0 / 48_000.0)).abs() < 1e-6);
}

#[test]
fn stream_rate_scaling_and_duplicate_rejection() {
    let mut snapshot = sample_snapshot(96_000.0, 128);
    assert_ok(snapshot.register_stream(StreamLatencyRecord {
        stream_id: 5,
        direction: IoDirection::Input,
        channel_count: 2,
        stream_latency_frames: 10,
        stream_sample_rate_hz: 48_000.0,
    }));
    let dup = snapshot.register_stream(StreamLatencyRecord {
        stream_id: 5,
        direction: IoDirection::Input,
        channel_count: 2,
        stream_latency_frames: 12,
        stream_sample_rate_hz: 48_000.0,
    });
    assert!(matches!(
        dup,
        Err(SafetyOffsetError::DuplicateStreamId {
            stream_id: 5,
            direction: IoDirection::Input
        })
    ));

    let summary = assert_ok(snapshot.summarize_direction(IoDirection::Input));
    assert_eq!(summary.max_stream_latency_frames, 20);
    assert!(matches!(
        snapshot.summarize_direction(IoDirection::Output),
        Err(SafetyOffsetError::MissingStreamForDirection {
            direction: IoDirection::Output
        })
    ));
}

#[test]
fn io_proc_window_evaluation_and_ordering() {
    let windows = [
        IoProcCallbackWindow {
            sample_time_frames: 100,
            host_duration_frames: 40,
            callback_frames: 128,
        },
        IoProcCallbackWindow {
            sample_time_frames: 228,
            host_duration_frames: 80,
            callback_frames: 128,
        },
    ];
    let eval = assert_ok(evaluate_io_proc_safety(
        &windows,
        64,
        128,
        25,
        IoDirection::Output,
    ));
    assert_eq!(eval.required_safety_frames, 100);
    assert!(eval.is_underrun_risk);
    assert_eq!(eval.headroom_frames, -36);
    assert_eq!(eval.suggested_safety_offset_frames, 100);

    let bad_order = [
        IoProcCallbackWindow {
            sample_time_frames: 200,
            host_duration_frames: 20,
            callback_frames: 64,
        },
        IoProcCallbackWindow {
            sample_time_frames: 200,
            host_duration_frames: 25,
            callback_frames: 64,
        },
    ];
    assert!(matches!(
        evaluate_io_proc_safety(&bad_order, 64, 64, 15, IoDirection::Input),
        Err(SafetyOffsetError::TimestampOutOfOrder { .. })
    ));
}

#[test]
fn drift_adjustment_and_compensation_ledger() {
    let drift = assert_ok(compute_drift_adjusted_round_trip(500, 48_000.0, 100.0, 2.0));
    assert!((drift.drift_frames_per_second - 4.8).abs() < 1e-6);
    assert_eq!(drift.delta_frames, 10);
    assert_eq!(drift.adjusted_round_trip_frames, 510);

    let mut snapshot = sample_snapshot(48_000.0, 64);
    assert_ok(snapshot.register_stream(StreamLatencyRecord {
        stream_id: 1,
        direction: IoDirection::Input,
        channel_count: 2,
        stream_latency_frames: 8,
        stream_sample_rate_hz: 48_000.0,
    }));
    assert_ok(snapshot.register_stream(StreamLatencyRecord {
        stream_id: 2,
        direction: IoDirection::Output,
        channel_count: 2,
        stream_latency_frames: 16,
        stream_sample_rate_hz: 48_000.0,
    }));
    let report = assert_ok(snapshot.compute_round_trip());
    let rec_offset = assert_ok(compute_recording_compensation_offset(&report, 32));
    assert_eq!(rec_offset, report.round_trip_frames + 32);

    let mut ledger = CompensationLedger::from_report(&report);
    assert_eq!(
        assert_ok(ledger.total_applied_frames()),
        report.round_trip_frames
    );
    let delta = assert_ok(ledger.realign_stream(1, 120, 500));
    assert_eq!(delta, 120 - report.input.total_frames as i64);
    ledger.mark_underrun_stream(2);
    assert_eq!(ledger.flagged_stream_count(), 1);
    assert!(ledger.clear_underrun_stream(2));
    assert_eq!(ledger.flagged_stream_count(), 0);
}

#[test]
fn time_conversion_and_chinese_errors() {
    let frames = assert_ok(ms_to_frames_ceil(2.5, 48_000.0));
    assert_eq!(frames, 120);
    let ms = assert_ok(frames_to_ms(120, 48_000.0));
    assert!((ms - 2.5).abs() < 1e-9);

    let err_msg = SafetyOffsetError::ZeroBufferFrameSize.to_string();
    assert!(err_msg.contains("缓冲帧大小"));
    let err_msg2 = SafetyOffsetError::InvalidSampleRate {
        sample_rate_hz: -1.0,
    }
    .to_string();
    assert!(err_msg2.contains("采样率无效"));
}
