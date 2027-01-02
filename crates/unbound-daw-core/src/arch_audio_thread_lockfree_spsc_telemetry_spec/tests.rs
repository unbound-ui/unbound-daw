use super::{
    AdaptiveDecimationController, AudioCallbackSample, AudioTelemetryFrame, BackpressureLevel,
    ClockAlignmentStatus, DropReason, DspPercentileWindow, FrameLossStats, LockFreeSpscRingModel,
    RingPushOutcome, SpscTelemetryConfig, TelemetryPipelineCoordinator, TelemetrySpecError,
    nearest_rank_percentile, verify_ui_clock_alignment,
};

#[test]
fn config_validation_rejects_invalid_parameters_with_chinese_messages() {
    let default_cfg = SpscTelemetryConfig::default();
    assert!(default_cfg.validate().is_ok());
    assert_eq!(default_cfg.callback_budget_us(), 2_666);

    let mut bad_cap = default_cfg;
    bad_cap.ring_capacity = 6;
    if let Err(err) = bad_cap.validate() {
        assert!(matches!(
            err,
            TelemetrySpecError::InvalidRingCapacity { capacity: 6 }
        ));
        assert!(err.to_string().contains("2 的幂次"));
    } else {
        assert!(false, "非 2 的幂次容量应当被拒绝");
    }

    let mut bad_watermarks = default_cfg;
    bad_watermarks.high_watermark_permille = 900;
    bad_watermarks.critical_watermark_permille = 800;
    if let Err(err) = bad_watermarks.validate() {
        assert!(matches!(
            err,
            TelemetrySpecError::InvalidWatermarkThreshold { .. }
        ));
        assert!(err.to_string().contains("背压水位阈值非法"));
    } else {
        assert!(false, "非法背压水位应当被拒绝");
    }

    let mut bad_sr = default_cfg;
    bad_sr.sample_rate_hz = 0;
    assert_eq!(bad_sr.callback_budget_us(), 0);
    if let Err(err) = bad_sr.validate() {
        assert!(err.to_string().contains("音频采样率"));
    } else {
        assert!(false, "0 采样率应当被拒绝");
    }

    let mut bad_buf = default_cfg;
    bad_buf.buffer_frames = 0;
    if let Err(err) = bad_buf.validate() {
        assert!(err.to_string().contains("音频回调缓冲帧数"));
    } else {
        assert!(false, "0 缓冲帧数应当被拒绝");
    }

    let mut bad_win = default_cfg;
    bad_win.percentile_window_size = 2;
    if let Err(err) = bad_win.validate() {
        assert!(err.to_string().contains("分位聚合窗口大小"));
    } else {
        assert!(false, "过小分位窗口应当被拒绝");
    }

    let mut bad_batch = default_cfg;
    bad_batch.max_ui_drain_batch = 0;
    if let Err(err) = bad_batch.validate() {
        assert!(err.to_string().contains("批量上限"));
    } else {
        assert!(false, "0 排空批量上限应当被拒绝");
    }

    let mut bad_tol = default_cfg;
    bad_tol.clock_alignment_tolerance_us = 0;
    if let Err(err) = bad_tol.validate() {
        assert!(err.to_string().contains("容忍漂移"));
    } else {
        assert!(false, "0 时钟容忍漂移应当被拒绝");
    }

    let seq_err = TelemetrySpecError::NonMonotonicSequence {
        previous: 10,
        incoming: 9,
    };
    assert!(seq_err.to_string().contains("单调递增"));

    let empty_stats = FrameLossStats::default();
    assert_eq!(empty_stats.effective_delivery_permille(), 1_000);
    assert_eq!(empty_stats.overflow_loss_permille(), 0);
}

#[test]
fn spsc_ring_model_enforces_power_of_two_and_fifo_wraparound() -> Result<(), String> {
    assert!(LockFreeSpscRingModel::new(3).is_err());

    let mut ring = LockFreeSpscRingModel::new(4).map_err(|e| e.to_string())?;
    assert_eq!(ring.capacity(), 4);
    assert_eq!(ring.index_mask(), 3);
    assert!(ring.snapshot().is_empty);

    for seq in 1..=4u64 {
        let frame = AudioTelemetryFrame {
            sequence: seq,
            audio_timestamp_us: seq * 2_500,
            dsp_duration_us: 800,
            callback_budget_us: 2_666,
            xrun_detected: false,
            peak_level_milli_db: -6_000,
            active_voices: 8,
            decimation_stride: 1,
            backpressure_level: BackpressureLevel::Normal,
        };
        assert_eq!(frame.dsp_utilization_permille(), 300);
        let pushed = ring.try_push(frame);
        assert!(pushed.is_ok());
    }

    let snap_full = ring.snapshot();
    assert!(snap_full.is_full);
    assert_eq!(snap_full.occupancy, 4);
    assert_eq!(snap_full.free_slots, 0);
    assert_eq!(snap_full.fill_permille, 1_000);
    assert_eq!(snap_full.peak_occupancy, 4);

    let overflow_frame = AudioTelemetryFrame {
        sequence: 5,
        audio_timestamp_us: 12_500,
        dsp_duration_us: 800,
        callback_budget_us: 2_666,
        xrun_detected: false,
        peak_level_milli_db: -6_000,
        active_voices: 8,
        decimation_stride: 1,
        backpressure_level: BackpressureLevel::Normal,
    };
    assert!(ring.try_push(overflow_frame).is_err());

    let popped = ring.drain_up_to(2);
    assert_eq!(popped.len(), 2);
    assert_eq!(popped[0].sequence, 1);
    assert_eq!(popped[1].sequence, 2);

    for seq in 5..=6u64 {
        let frame = AudioTelemetryFrame {
            sequence: seq,
            audio_timestamp_us: seq * 2_500,
            dsp_duration_us: 900,
            callback_budget_us: 2_666,
            xrun_detected: false,
            peak_level_milli_db: -5_000,
            active_voices: 10,
            decimation_stride: 1,
            backpressure_level: BackpressureLevel::Normal,
        };
        let slot = ring
            .try_push(frame)
            .map_err(|_| String::from("回绕入队失败"))?;
        assert!(slot < 4);
    }

    let rest = ring.drain_up_to(8);
    let seqs: Vec<u64> = rest.iter().map(|f| f.sequence).collect();
    assert_eq!(seqs, vec![3, 4, 5, 6]);
    assert!(ring.snapshot().is_empty);
    Ok(())
}

#[test]
fn adaptive_decimation_scales_under_backpressure_and_preserves_xruns() {
    let mut ctrl = AdaptiveDecimationController::new(600, 850);
    assert_eq!(ctrl.current_level(), BackpressureLevel::Normal);

    let d1 = ctrl.evaluate(1, 200, 300, false);
    assert!(d1.should_enqueue);
    assert_eq!(d1.stride, 1);
    assert_eq!(d1.level, BackpressureLevel::Normal);

    let d2 = ctrl.evaluate(2, 650, 500, false);
    assert_eq!(d2.level, BackpressureLevel::Elevated);
    assert_eq!(d2.stride, 2);
    assert!(!d2.should_enqueue);

    let d3 = ctrl.evaluate(3, 650, 800, false);
    assert_eq!(d3.stride, 4);
    assert!(!d3.should_enqueue);

    let d4 = ctrl.evaluate(4, 900, 950, false);
    assert_eq!(d4.level, BackpressureLevel::Critical);
    assert_eq!(d4.stride, 8);
    assert!(!d4.should_enqueue);

    let d5_xrun = ctrl.evaluate(5, 900, 950, true);
    assert!(d5_xrun.should_enqueue);
    assert!(d5_xrun.bypassed_for_xrun);
    assert_eq!(d5_xrun.level, BackpressureLevel::Critical);

    for seq in 6..=13u64 {
        let _ = ctrl.evaluate(seq, 100, 200, false);
    }
    assert_eq!(ctrl.current_level(), BackpressureLevel::Normal);
    assert!(ctrl.level_transitions() >= 4);
    assert!(ctrl.observed_levels().contains(&BackpressureLevel::Normal));
    assert!(
        ctrl.observed_levels()
            .contains(&BackpressureLevel::Elevated)
    );
    assert!(
        ctrl.observed_levels()
            .contains(&BackpressureLevel::Critical)
    );
    assert_eq!(BackpressureLevel::Normal.label_zh(), "正常");
    assert_eq!(BackpressureLevel::Elevated.label_zh(), "高负载降采样");
    assert_eq!(BackpressureLevel::Critical.label_zh(), "临界背压抽稀");
}

#[test]
fn dsp_percentile_window_computes_p50_p95_p99_and_evicts_oldest() -> Result<(), String> {
    assert!(DspPercentileWindow::new(3, 2_000).is_err());
    assert_eq!(nearest_rank_percentile(&[], 95), 0);
    assert_eq!(nearest_rank_percentile(&[100, 200, 300], 0), 100);

    let mut win = DspPercentileWindow::new(100, 2_000).map_err(|e| e.to_string())?;
    assert!(win.is_empty());
    assert_eq!(win.summarize().sample_count, 0);

    for i in 1..=120u64 {
        win.push(i * 25);
    }
    assert_eq!(win.len(), 100);
    let summary = win.summarize();
    assert_eq!(summary.sample_count, 100);
    assert_eq!(summary.min_us, 525);
    assert_eq!(summary.p50_us, 1_750);
    assert_eq!(summary.p95_us, 2_875);
    assert_eq!(summary.p99_us, 2_975);
    assert_eq!(summary.max_us, 3_000);
    assert_eq!(summary.over_budget_count, 40);
    assert_eq!(summary.p99_utilization_permille, 1_487);
    assert_eq!(summary.peak_utilization_permille, 1_500);
    assert!(!summary.bucket_histogram_us.is_empty());

    let bucket_total: u64 = summary.bucket_histogram_us.values().copied().sum();
    assert_eq!(bucket_total, 100);
    Ok(())
}

#[test]
fn clock_alignment_verification_distinguishes_all_states() {
    let empty = verify_ui_clock_alignment(None, 10_000, 5_000);
    assert_eq!(empty.status, ClockAlignmentStatus::NoReferenceFrame);
    assert!(empty.is_aligned);
    assert!(empty.message.contains("无音频参考帧"));

    let exact = verify_ui_clock_alignment(Some(10_000), 10_000, 5_000);
    assert_eq!(exact.status, ClockAlignmentStatus::Aligned);
    assert!(exact.is_aligned);
    assert_eq!(exact.signed_offset_us, 0);

    let ui_ahead = verify_ui_clock_alignment(Some(10_000), 12_500, 5_000);
    assert_eq!(ui_ahead.status, ClockAlignmentStatus::UiAhead);
    assert!(ui_ahead.is_aligned);
    assert_eq!(ui_ahead.signed_offset_us, 2_500);

    let audio_ahead = verify_ui_clock_alignment(Some(10_000), 8_000, 5_000);
    assert_eq!(audio_ahead.status, ClockAlignmentStatus::AudioAhead);
    assert!(audio_ahead.is_aligned);
    assert_eq!(audio_ahead.signed_offset_us, -2_000);

    let exceeded = verify_ui_clock_alignment(Some(10_000), 25_000, 5_000);
    assert_eq!(exceeded.status, ClockAlignmentStatus::DriftExceeded);
    assert!(!exceeded.is_aligned);
    assert_eq!(exceeded.abs_drift_us, 15_000);
    assert!(exceeded.message.contains("超过容忍阈值"));
    assert_eq!(
        ClockAlignmentStatus::DriftExceeded.label_zh(),
        "时钟漂移超差"
    );
}

#[test]
fn coordinator_end_to_end_pipeline_tracks_loss_decimation_and_ui_alignment() -> Result<(), String> {
    let cfg = SpscTelemetryConfig {
        ring_capacity: 4,
        sample_rate_hz: 48_000,
        buffer_frames: 128,
        high_watermark_permille: 500,
        critical_watermark_permille: 750,
        percentile_window_size: 16,
        max_ui_drain_batch: 4,
        clock_alignment_tolerance_us: 10_000,
    };
    let mut coord = TelemetryPipelineCoordinator::new(cfg).map_err(|e| e.to_string())?;
    assert_eq!(coord.config().ring_capacity, 4);

    let empty_report = coord.consume_ui_batch(5_000, None);
    assert_eq!(empty_report.drained_count, 0);
    assert_eq!(coord.loss_stats().consumer_empty_polls, 1);

    let first_outcome = coord
        .produce_audio_frame(AudioCallbackSample {
            audio_timestamp_us: 10_000,
            dsp_duration_us: 600,
            xrun_detected: false,
            peak_level_milli_db: -12_000,
            active_voices: 4,
        })
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        first_outcome,
        RingPushOutcome::Enqueued { sequence: 1, .. }
    ));

    let regress_err = coord.produce_audio_frame(AudioCallbackSample {
        audio_timestamp_us: 9_000,
        dsp_duration_us: 600,
        xrun_detected: false,
        peak_level_milli_db: -12_000,
        active_voices: 4,
    });
    assert!(matches!(
        regress_err,
        Err(TelemetrySpecError::NonMonotonicTimestamp { .. })
    ));

    let mut saw_decimated = false;
    let mut saw_overflow = false;
    for idx in 2..=14u64 {
        let outcome = coord
            .produce_audio_frame(AudioCallbackSample {
                audio_timestamp_us: idx * 10_000,
                dsp_duration_us: if idx >= 10 { 2_800 } else { 1_200 },
                xrun_detected: idx >= 11,
                peak_level_milli_db: -3_000,
                active_voices: 32,
            })
            .map_err(|e| e.to_string())?;
        match outcome {
            RingPushOutcome::DecimatedByBackpressure { .. } => saw_decimated = true,
            RingPushOutcome::DroppedOverflow { .. } => saw_overflow = true,
            RingPushOutcome::Enqueued { .. } => {}
        }
    }

    assert!(saw_decimated);
    assert!(saw_overflow);
    assert_eq!(coord.backpressure_level(), BackpressureLevel::Critical);
    assert!(coord.decimation_controller().level_transitions() >= 1);
    assert!(coord.loss_stats().effective_delivery_permille() < 1_000);
    assert!(coord.loss_stats().overflow_loss_permille() > 0);
    assert!(coord.loss_stats().underrun_xrun_count >= 4);
    assert_eq!(DropReason::RingOverflow.label_zh(), "环形队列溢出丢帧");
    assert_eq!(
        DropReason::BackpressureDecimated.label_zh(),
        "高负载背压抽稀降采样"
    );
    assert_eq!(
        DropReason::SequenceGapDetected.label_zh(),
        "消费端检测到序列号空洞"
    );

    let report = coord.consume_ui_batch(142_000, Some(4));
    assert!(report.drained_count > 0);
    assert_eq!(report.remaining_occupancy, 0);
    assert!(report.first_sequence.is_some());
    assert!(report.last_sequence.is_some());
    assert!(report.sequence_gaps_in_batch > 0);
    assert!(coord.loss_stats().detected_sequence_gaps >= report.sequence_gaps_in_batch);
    assert!(report.diagnostic_summary.contains("UI 批量排空完成"));

    let _ = coord
        .produce_audio_frame(AudioCallbackSample {
            audio_timestamp_us: 200_000,
            dsp_duration_us: 900,
            xrun_detected: true,
            peak_level_milli_db: -1_000,
            active_voices: 16,
        })
        .map_err(|e| e.to_string())?;

    let strict_err = coord.consume_ui_batch_strict(250_000, Some(4));
    if let Err(err) = strict_err {
        assert!(matches!(err, TelemetrySpecError::ClockDriftExceeded { .. }));
        assert!(err.to_string().contains("时钟对齐超差"));
    } else {
        assert!(false, "严格模式应当拒绝时钟漂移超差");
    }

    let _ = coord
        .produce_audio_frame(AudioCallbackSample {
            audio_timestamp_us: 210_000,
            dsp_duration_us: 700,
            xrun_detected: true,
            peak_level_milli_db: -2_000,
            active_voices: 12,
        })
        .map_err(|e| e.to_string())?;

    let strict_ok = coord
        .consume_ui_batch_strict(212_000, Some(4))
        .map_err(|e| e.to_string())?;
    assert_eq!(strict_ok.drained_count, 1);
    assert!(strict_ok.clock_alignment.is_aligned);

    let snap = coord.ring_snapshot();
    assert_eq!(snap.capacity, 4);
    let dsp = coord.dsp_latency_summary();
    assert!(dsp.p99_us >= dsp.p95_us);
    let diag = coord.diagnostic_report_zh();
    assert!(diag.contains("音频线程 SPSC 遥测状态"));
    assert!(diag.contains("P99="));
    Ok(())
}
