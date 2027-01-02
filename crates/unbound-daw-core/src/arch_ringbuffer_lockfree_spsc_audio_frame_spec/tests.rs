use super::{
    AtomicSpscCursor, AudioFrameLayout, CacheLineIsolationSpec, DiagnosticAlert, MemoryOrderKind,
    MemoryOrderVerifier, OverrunPolicy, PointerTarget, RingBufferError, RingCapacitySpec,
    SpscAccessStep, SpscAudioFrameRingSpec, ThreadRole, UnderrunPolicy, WatermarkConfig,
    WatermarkZone,
};

fn build_standard_ring(
    underrun: UnderrunPolicy,
    overrun: OverrunPolicy,
) -> Result<SpscAudioFrameRingSpec, RingBufferError> {
    let layout = AudioFrameLayout::new(48_000, 2, 4)?;
    let capacity = RingCapacitySpec::from_requested_frames(6)?;
    let watermark = WatermarkConfig::new(2, 4, 5, 7, capacity.aligned_frames())?;
    SpscAudioFrameRingSpec::new(layout, capacity, watermark, underrun, overrun)
}

#[test]
fn power_of_two_capacity_alignment_and_mask_wrap_contract() {
    let spec = match RingCapacitySpec::from_requested_frames(6) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(spec.requested_frames(), 6);
    assert_eq!(spec.aligned_frames(), 8);
    assert_eq!(spec.index_mask(), 7);
    assert_eq!(spec.slot_index(0), 0);
    assert_eq!(spec.slot_index(7), 7);
    assert_eq!(spec.slot_index(8), 0);
    assert_eq!(spec.slot_index(13), 5);

    let advanced = spec.advance_seq(10, 5);
    assert_eq!(advanced, Ok(15));
    assert_eq!(spec.readable_frames(15, 10), Ok(5));
    assert_eq!(spec.writable_frames(15, 10), Ok(3));

    let plan_linear = spec.plan_contiguous_slices(2, 4);
    assert!(plan_linear.is_ok());
    if let Ok(plan) = plan_linear {
        assert!(!plan.is_wrapped());
        assert_eq!(plan.total_frames(), 4);
        assert_eq!(plan.first.start_frame, 2);
        assert_eq!(plan.first.frame_count, 4);
        assert_eq!(plan.first.end_frame(), 6);
        assert_eq!(plan.first.sample_range(2), (4, 12));
    }

    let plan_wrapped = spec.plan_contiguous_slices(6, 5);
    assert!(plan_wrapped.is_ok());
    if let Ok(plan) = plan_wrapped {
        assert!(plan.is_wrapped());
        assert_eq!(plan.total_frames(), 5);
        assert_eq!(plan.first.start_frame, 6);
        assert_eq!(plan.first.frame_count, 2);
        assert!(plan.second.is_some());
        if let Some(second) = plan.second {
            assert_eq!(second.start_frame, 0);
            assert_eq!(second.frame_count, 3);
        }
    }

    let plan_empty = spec.plan_contiguous_slices(3, 0);
    assert!(plan_empty.is_ok());
    if let Ok(plan) = plan_empty {
        assert!(!plan.is_wrapped());
        assert_eq!(plan.total_frames(), 0);
    }
}

#[test]
fn layout_and_capacity_error_diagnostics_are_chinese() {
    let bad_rate = AudioFrameLayout::new(1_000, 2, 4);
    assert!(matches!(
        bad_rate,
        Err(RingBufferError::InvalidSampleRate { .. })
    ));
    if let Err(err) = bad_rate {
        assert!(err.to_string().contains("采样率非法"));
    }

    let bad_ch = AudioFrameLayout::new(48_000, 0, 4);
    assert!(matches!(
        bad_ch,
        Err(RingBufferError::InvalidChannelCount { .. })
    ));
    if let Err(err) = bad_ch {
        assert!(err.to_string().contains("声道数非法"));
    }

    let bad_width = AudioFrameLayout::new(48_000, 2, 5);
    assert!(matches!(
        bad_width,
        Err(RingBufferError::InvalidSampleByteWidth { .. })
    ));
    if let Err(err) = bad_width {
        assert!(err.to_string().contains("采样位宽非法"));
    }

    let good_layout = AudioFrameLayout::new(48_000, 2, 4);
    assert!(good_layout.is_ok());
    if let Ok(layout) = good_layout {
        assert_eq!(layout.sample_rate_hz(), 48_000);
        assert_eq!(layout.channels(), 2);
        assert_eq!(layout.bytes_per_sample(), 4);
        assert_eq!(layout.bytes_per_frame(), 8);
        assert_eq!(layout.samples_for_frames(12), 24);
        assert_eq!(layout.duration_micros(48), 1_000);
    }

    let bad_cap = RingCapacitySpec::from_requested_frames(1);
    assert!(matches!(
        bad_cap,
        Err(RingBufferError::InvalidCapacityRequest { .. })
    ));
    if let Err(err) = bad_cap {
        assert!(err.to_string().contains("缓冲区请求容量非法"));
    }

    let overflow_err = RingBufferError::CapacityAlignmentOverflow {
        requested_frames: 999_999,
    };
    assert!(overflow_err.to_string().contains("对齐到 2 的幂次"));

    let spec = match RingCapacitySpec::from_requested_frames(8) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let non_mono = spec.readable_frames(3, 5);
    assert!(matches!(
        non_mono,
        Err(RingBufferError::NonMonotonicSequence { .. })
    ));
    if let Err(err) = non_mono {
        assert!(err.to_string().contains("单调性契约"));
    }

    let span_over = spec.readable_frames(20, 4);
    assert!(matches!(
        span_over,
        Err(RingBufferError::SequenceSpanExceedsCapacity { .. })
    ));
    if let Err(err) = span_over {
        assert!(err.to_string().contains("超出环形容量"));
    }

    let seq_over = spec.advance_seq(u64::MAX, 2);
    assert!(matches!(
        seq_over,
        Err(RingBufferError::SequenceOverflow { .. })
    ));
    if let Err(err) = seq_over {
        assert!(err.to_string().contains("逻辑帧序号递增发生溢出"));
    }

    let slice_over = spec.plan_contiguous_slices(0, 16);
    assert!(matches!(
        slice_over,
        Err(RingBufferError::SliceCountExceedsCapacity { .. })
    ));
    if let Err(err) = slice_over {
        assert!(err.to_string().contains("切片拆分请求的帧数"));
    }
}

#[test]
fn acquire_release_memory_order_model_and_cache_line_isolation() {
    let valid_steps = [
        SpscAccessStep::LoadPointer {
            role: ThreadRole::Producer,
            target: PointerTarget::WriteHead,
            order: MemoryOrderKind::Relaxed,
        },
        SpscAccessStep::LoadPointer {
            role: ThreadRole::Producer,
            target: PointerTarget::ReadHead,
            order: MemoryOrderKind::Acquire,
        },
        SpscAccessStep::WritePayload {
            role: ThreadRole::Producer,
            frame_count: 4,
        },
        SpscAccessStep::StorePointer {
            role: ThreadRole::Producer,
            target: PointerTarget::WriteHead,
            order: MemoryOrderKind::Release,
            next_seq: 4,
        },
        SpscAccessStep::LoadPointer {
            role: ThreadRole::Consumer,
            target: PointerTarget::ReadHead,
            order: MemoryOrderKind::Relaxed,
        },
        SpscAccessStep::LoadPointer {
            role: ThreadRole::Consumer,
            target: PointerTarget::WriteHead,
            order: MemoryOrderKind::AcqRel,
        },
        SpscAccessStep::ReadPayload {
            role: ThreadRole::Consumer,
            frame_count: 4,
        },
        SpscAccessStep::StorePointer {
            role: ThreadRole::Consumer,
            target: PointerTarget::ReadHead,
            order: MemoryOrderKind::SeqCst,
            next_seq: 4,
        },
    ];
    let ok_report = MemoryOrderVerifier::verify_sequence(&valid_steps);
    assert!(ok_report.is_valid);
    assert_eq!(ok_report.sync_edges_verified, 2);
    assert!(ok_report.violations.is_empty());

    let invalid_steps = [
        SpscAccessStep::LoadPointer {
            role: ThreadRole::Producer,
            target: PointerTarget::ReadHead,
            order: MemoryOrderKind::Relaxed,
        },
        SpscAccessStep::WritePayload {
            role: ThreadRole::Consumer,
            frame_count: 1,
        },
        SpscAccessStep::WritePayload {
            role: ThreadRole::Producer,
            frame_count: 2,
        },
        SpscAccessStep::StorePointer {
            role: ThreadRole::Producer,
            target: PointerTarget::WriteHead,
            order: MemoryOrderKind::Relaxed,
            next_seq: 2,
        },
        SpscAccessStep::StorePointer {
            role: ThreadRole::Producer,
            target: PointerTarget::ReadHead,
            order: MemoryOrderKind::Release,
            next_seq: 1,
        },
        SpscAccessStep::LoadPointer {
            role: ThreadRole::Consumer,
            target: PointerTarget::WriteHead,
            order: MemoryOrderKind::Relaxed,
        },
        SpscAccessStep::ReadPayload {
            role: ThreadRole::Producer,
            frame_count: 1,
        },
        SpscAccessStep::ReadPayload {
            role: ThreadRole::Consumer,
            frame_count: 2,
        },
        SpscAccessStep::StorePointer {
            role: ThreadRole::Consumer,
            target: PointerTarget::ReadHead,
            order: MemoryOrderKind::Relaxed,
            next_seq: 2,
        },
        SpscAccessStep::StorePointer {
            role: ThreadRole::Consumer,
            target: PointerTarget::WriteHead,
            order: MemoryOrderKind::Release,
            next_seq: 3,
        },
    ];
    let bad_report = MemoryOrderVerifier::verify_sequence(&invalid_steps);
    assert!(!bad_report.is_valid);
    assert_eq!(bad_report.sync_edges_verified, 0);
    assert!(bad_report.violations.len() >= 8);

    let premature_store = [
        SpscAccessStep::StorePointer {
            role: ThreadRole::Producer,
            target: PointerTarget::WriteHead,
            order: MemoryOrderKind::Release,
            next_seq: 1,
        },
        SpscAccessStep::StorePointer {
            role: ThreadRole::Consumer,
            target: PointerTarget::ReadHead,
            order: MemoryOrderKind::Release,
            next_seq: 1,
        },
    ];
    let premature_report = MemoryOrderVerifier::verify_sequence(&premature_store);
    assert!(!premature_report.is_valid);
    assert_eq!(premature_report.violations.len(), 2);

    assert_eq!(MemoryOrderKind::Relaxed.chinese_label(), "宽松序");
    assert_eq!(MemoryOrderKind::Acquire.chinese_label(), "获取序");
    assert_eq!(MemoryOrderKind::Release.chinese_label(), "释放序");
    assert_eq!(MemoryOrderKind::AcqRel.chinese_label(), "获取释放序");
    assert_eq!(MemoryOrderKind::SeqCst.chinese_label(), "顺序一致序");

    let cursor = AtomicSpscCursor::new(0);
    assert_eq!(cursor.producer_load_write(), 0);
    assert_eq!(cursor.producer_load_read(), 0);
    cursor.producer_publish_write(4);
    assert_eq!(cursor.consumer_load_write(), 4);
    assert_eq!(cursor.consumer_load_read(), 0);
    cursor.consumer_publish_read(2);
    assert_eq!(cursor.snapshot_heads(), (4, 2));

    let isolated = CacheLineIsolationSpec::new(64, 0, 64);
    assert!(isolated.is_ok());
    if let Ok(spec) = isolated {
        assert!(spec.avoids_false_sharing());
        assert_eq!(spec.cache_line_bytes(), 64);
    }

    let shared = CacheLineIsolationSpec::new(64, 8, 24);
    assert!(shared.is_ok());
    if let Ok(spec) = shared {
        assert!(!spec.avoids_false_sharing());
    }

    let bad_line = CacheLineIsolationSpec::new(48, 0, 64);
    assert!(matches!(
        bad_line,
        Err(RingBufferError::InvalidCacheLineSize { .. })
    ));
    if let Err(err) = bad_line {
        assert!(err.to_string().contains("缓存行大小非法"));
    }
}

#[test]
fn watermark_hysteresis_prevents_chattering() {
    let bad_wm = WatermarkConfig::new(5, 3, 6, 7, 8);
    assert!(matches!(
        bad_wm,
        Err(RingBufferError::InvalidWatermarkThresholds { .. })
    ));
    if let Err(err) = bad_wm {
        assert!(err.to_string().contains("水位滞回阈值配置非法"));
    }

    let wm = match WatermarkConfig::new(2, 4, 5, 7, 8) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert_eq!(wm.low_watermark_frames(), 2);
    assert_eq!(wm.low_recover_frames(), 4);
    assert_eq!(wm.high_recover_frames(), 5);
    assert_eq!(wm.high_watermark_frames(), 7);

    assert_eq!(
        wm.evaluate_transition(WatermarkZone::Nominal, 2),
        WatermarkZone::UnderrunAlert
    );
    assert_eq!(
        wm.evaluate_transition(WatermarkZone::UnderrunAlert, 3),
        WatermarkZone::UnderrunAlert
    );
    assert_eq!(
        wm.evaluate_transition(WatermarkZone::UnderrunAlert, 4),
        WatermarkZone::Nominal
    );
    assert_eq!(
        wm.evaluate_transition(WatermarkZone::UnderrunAlert, 7),
        WatermarkZone::OverrunAlert
    );
    assert_eq!(
        wm.evaluate_transition(WatermarkZone::Nominal, 6),
        WatermarkZone::Nominal
    );
    assert_eq!(
        wm.evaluate_transition(WatermarkZone::Nominal, 7),
        WatermarkZone::OverrunAlert
    );
    assert_eq!(
        wm.evaluate_transition(WatermarkZone::OverrunAlert, 6),
        WatermarkZone::OverrunAlert
    );
    assert_eq!(
        wm.evaluate_transition(WatermarkZone::OverrunAlert, 5),
        WatermarkZone::Nominal
    );
    assert_eq!(
        wm.evaluate_transition(WatermarkZone::OverrunAlert, 1),
        WatermarkZone::UnderrunAlert
    );
}

#[test]
fn batch_wrap_split_and_underrun_silence_fill_policy() {
    let mut ring =
        match build_standard_ring(UnderrunPolicy::SilenceFill, OverrunPolicy::RejectIncoming) {
            Ok(v) => v,
            Err(err) => {
                assert!(err.to_string().is_empty());
                return;
            }
        };

    assert_eq!(ring.layout().channels(), 2);
    assert_eq!(ring.capacity().aligned_frames(), 8);
    assert_eq!(ring.watermark().low_watermark_frames(), 2);
    assert!(ring.cache_isolation().avoids_false_sharing());

    let misaligned_push = ring.push_frame_block(&[0.5, 0.25, 0.1]);
    assert!(matches!(
        misaligned_push,
        Err(RingBufferError::MisalignedInterleavedBuffer { .. })
    ));
    if let Err(err) = misaligned_push {
        assert!(err.to_string().contains("交错采样切片长度未按声道对齐"));
    }

    let first_block = [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5, 5.0, 5.5, 6.0, 6.5];
    let push1 = ring.push_frame_block(&first_block);
    assert!(push1.is_ok());
    if let Ok(outcome) = push1 {
        assert_eq!(outcome.written_frames, 6);
        assert_eq!(outcome.dropped_oldest_frames, 0);
        assert!(!outcome.wrap_split);
        assert_eq!(outcome.watermark_zone, WatermarkZone::Nominal);
    }

    let mut out1 = [0.0_f32; 8];
    let pop1 = ring.pop_frame_block(&mut out1);
    assert!(pop1.is_ok());
    if let Ok(outcome) = pop1 {
        assert_eq!(outcome.read_frames, 4);
        assert_eq!(outcome.padded_frames, 0);
        assert!(!outcome.wrap_split);
        assert_eq!(outcome.watermark_zone, WatermarkZone::UnderrunAlert);
    }
    assert_eq!(out1, [1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5]);

    let wrap_block = [7.0, 7.5, 8.0, 8.5, 9.0, 9.5, 10.0, 10.5, 11.0, 11.5];
    let push2 = ring.push_frame_block(&wrap_block);
    assert!(push2.is_ok());
    if let Ok(outcome) = push2 {
        assert_eq!(outcome.written_frames, 5);
        assert!(outcome.wrap_split);
        assert_eq!(outcome.watermark_zone, WatermarkZone::OverrunAlert);
    }

    let rejected = ring.push_frame_block(&[12.0, 12.5, 13.0, 13.5]);
    assert!(matches!(
        rejected,
        Err(RingBufferError::BufferOverrunRejected { .. })
    ));
    if let Err(err) = rejected {
        assert!(err.to_string().contains("缓冲区过载拒绝写入"));
    }

    let mut out2 = [9.0_f32; 18];
    let pop2 = ring.pop_frame_block(&mut out2);
    assert!(pop2.is_ok());
    if let Ok(outcome) = pop2 {
        assert_eq!(outcome.read_frames, 7);
        assert_eq!(outcome.padded_frames, 2);
        assert!(outcome.wrap_split);
        assert_eq!(outcome.watermark_zone, WatermarkZone::UnderrunAlert);
    }
    assert_eq!(
        out2,
        [
            5.0, 5.5, 6.0, 6.5, 7.0, 7.5, 8.0, 8.5, 9.0, 9.5, 10.0, 10.5, 11.0, 11.5, 0.0, 0.0,
            0.0, 0.0,
        ]
    );

    let snap = ring.telemetry_snapshot();
    assert!(snap.is_ok());
    if let Ok(telemetry) = snap {
        assert_eq!(telemetry.capacity_frames, 8);
        assert_eq!(telemetry.occupied_frames, 0);
        assert_eq!(telemetry.free_frames, 8);
        assert_eq!(telemetry.fill_ratio_bps, 0);
        assert_eq!(telemetry.peak_occupied_frames, 7);
        assert_eq!(telemetry.min_occupied_frames, 0);
        assert_eq!(telemetry.total_written_frames, 11);
        assert_eq!(telemetry.total_read_frames, 11);
        assert_eq!(telemetry.underrun_events, 1);
        assert_eq!(telemetry.underrun_padded_frames, 2);
        assert_eq!(telemetry.overrun_events, 1);
        assert_eq!(telemetry.overrun_dropped_frames, 0);
        assert_eq!(telemetry.wrap_split_count, 2);
        assert!(
            telemetry
                .active_alerts
                .contains(&DiagnosticAlert::LowWatermarkActive)
        );
        assert!(
            telemetry
                .active_alerts
                .contains(&DiagnosticAlert::UnderrunOccurred)
        );
        assert!(
            telemetry
                .active_alerts
                .contains(&DiagnosticAlert::OverrunOccurred)
        );
        let summary = telemetry.format_chinese_summary();
        assert!(summary.contains("环形帧缓冲区遥测"));
        assert!(summary.contains("低水位欠载预警"));
    }
}

#[test]
fn overrun_drop_oldest_keep_newest_and_hold_fade_policies() {
    let mut ring = match build_standard_ring(
        UnderrunPolicy::HoldLastFrameFade,
        OverrunPolicy::DropOldestKeepNewest,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let init_block = [1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 5.0, 5.0, 6.0, 6.0];
    assert!(ring.push_frame_block(&init_block).is_ok());

    let over_block = [7.0, 7.0, 8.0, 8.0, 9.0, 9.0, 10.0, 10.0];
    let push_over = ring.push_frame_block(&over_block);
    assert!(push_over.is_ok());
    if let Ok(outcome) = push_over {
        assert_eq!(outcome.written_frames, 4);
        assert_eq!(outcome.dropped_oldest_frames, 2);
        assert_eq!(outcome.truncated_incoming_frames, 0);
        assert_eq!(outcome.watermark_zone, WatermarkZone::OverrunAlert);
    }

    let mut out = [0.0_f32; 20];
    let pop = ring.pop_frame_block(&mut out);
    assert!(pop.is_ok());
    if let Ok(outcome) = pop {
        assert_eq!(outcome.read_frames, 8);
        assert_eq!(outcome.padded_frames, 2);
    }
    assert_eq!(out[0], 3.0);
    assert_eq!(out[14], 10.0);
    assert!((out[16] - (10.0 * 2.0 / 3.0)).abs() < 1e-5);
    assert!((out[18] - (10.0 * 1.0 / 3.0)).abs() < 1e-5);

    let huge_block = [
        1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 5.0, 5.0, 6.0, 6.0, 7.0, 7.0, 8.0, 8.0, 9.0, 9.0,
        10.0, 10.0,
    ];
    let push_huge = ring.push_frame_block(&huge_block);
    assert!(push_huge.is_ok());
    if let Ok(outcome) = push_huge {
        assert_eq!(outcome.written_frames, 8);
        assert_eq!(outcome.dropped_oldest_frames, 2);
    }

    let mut out_huge = [0.0_f32; 16];
    assert!(ring.pop_frame_block(&mut out_huge).is_ok());
    assert_eq!(out_huge[0], 3.0);
    assert_eq!(out_huge[14], 10.0);
}

#[test]
fn truncate_incoming_partial_read_and_mismatched_watermark_capacity() {
    let layout = match AudioFrameLayout::new(48_000, 2, 4) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let cap8 = match RingCapacitySpec::from_requested_frames(8) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let wm16 = match WatermarkConfig::new(2, 4, 10, 12, 16) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let bad_ring = SpscAudioFrameRingSpec::new(
        layout,
        cap8,
        wm16,
        UnderrunPolicy::PartialReadOnly,
        OverrunPolicy::TruncateIncoming,
    );
    assert!(matches!(
        bad_ring,
        Err(RingBufferError::InvalidWatermarkThresholds { .. })
    ));

    let mut ring = match build_standard_ring(
        UnderrunPolicy::PartialReadOnly,
        OverrunPolicy::TruncateIncoming,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };

    let push = ring.push_frame_block(&[
        1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 5.0, 5.0, 6.0, 6.0, 7.0, 7.0, 8.0, 8.0, 9.0, 9.0,
    ]);
    assert!(push.is_ok());
    if let Ok(outcome) = push {
        assert_eq!(outcome.written_frames, 8);
        assert_eq!(outcome.truncated_incoming_frames, 1);
    }

    let mut bad_out = [0.0_f32; 3];
    assert!(matches!(
        ring.pop_frame_block(&mut bad_out),
        Err(RingBufferError::MisalignedInterleavedBuffer { .. })
    ));

    let mut out = [7.0_f32; 20];
    let pop = ring.pop_frame_block(&mut out);
    assert!(pop.is_ok());
    if let Ok(outcome) = pop {
        assert_eq!(outcome.read_frames, 8);
        assert_eq!(outcome.padded_frames, 0);
    }
    assert_eq!(out[16], 7.0);

    let wm_zero = match WatermarkConfig::new(0, 1, 5, 7, 8) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let mut clean_ring = match SpscAudioFrameRingSpec::new(
        layout,
        cap8,
        wm_zero,
        UnderrunPolicy::SilenceFill,
        OverrunPolicy::RejectIncoming,
    ) {
        Ok(v) => v,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(clean_ring.push_frame_block(&[1.0, 1.0, 2.0, 2.0]).is_ok());
    if let Ok(snap) = clean_ring.telemetry_snapshot() {
        assert!(snap.active_alerts.is_empty());
        assert!(snap.format_chinese_summary().contains("无活跃告警"));
    }
}
