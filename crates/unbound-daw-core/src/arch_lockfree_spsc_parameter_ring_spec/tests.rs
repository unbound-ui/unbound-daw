use super::{
    CacheLinePaddingSpec, CoalesceFallback, CoalesceTimestampRule, ErrorCategory, MemoryOrder,
    MemoryOrderPolicy, OverflowPolicy, ParameterChangeRequest, ParameterDescriptor, ParameterId,
    ParameterRegistry, ParameterTimestamp, PushOutcome, RealtimeParameterBridge,
    RealtimeSnapshotQueue, RingSpecError, SmoothingCurve, SnapshotQueueConfig, SnapshotSlotState,
    SpscParameterRing, SpscRingConfig, TimestampOrderPolicy, WatermarkConfig, WatermarkLevel,
};

fn build_demo_registry() -> ParameterRegistry {
    let mut registry = ParameterRegistry::new();
    let p1 = ParameterId::new(1, 0, 1);
    assert!(p1.is_ok());
    if let Ok(param_id) = p1 {
        let res = registry.register(ParameterDescriptor {
            param_id,
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.5,
            quantize_step: Some(0.05),
            allow_smoothing: true,
            is_critical: true,
        });
        assert!(res.is_ok());
    }
    let p2 = ParameterId::new(1, 0, 2);
    assert!(p2.is_ok());
    if let Ok(param_id) = p2 {
        let res = registry.register(ParameterDescriptor {
            param_id,
            min_value: -60.0,
            max_value: 12.0,
            default_value: 0.0,
            quantize_step: None,
            allow_smoothing: true,
            is_critical: false,
        });
        assert!(res.is_ok());
    }
    let p3 = ParameterId::new(2, 1, 0);
    assert!(p3.is_ok());
    if let Ok(param_id) = p3 {
        let res = registry.register(ParameterDescriptor {
            param_id,
            min_value: 0.0,
            max_value: 1.0,
            default_value: 0.0,
            quantize_step: Some(1.0),
            allow_smoothing: false,
            is_critical: false,
        });
        assert!(res.is_ok());
    }
    registry
}

#[test]
fn test_config_cache_line_padding_and_memory_ordering_validation() {
    let layout = CacheLinePaddingSpec::compute(64, 16);
    assert!(layout.is_ok());
    if let Ok(spec) = layout {
        assert!(spec.false_sharing_free());
        assert_eq!(spec.producer_head_offset, 0);
        assert_eq!(spec.consumer_tail_offset, 64);
        assert_eq!(spec.epoch_meta_offset, 128);
        assert_eq!(spec.slot_array_offset, 192);
        assert_eq!(spec.slot_stride_bytes, 64);
        assert_eq!(spec.total_footprint_bytes, 192 + 16 * 64);
    }

    let bad_line = CacheLinePaddingSpec::compute(48, 8);
    assert!(matches!(
        bad_line,
        Err(RingSpecError::InvalidCacheLineSize { bytes: 48 })
    ));
    if let Err(err) = bad_line {
        assert_eq!(err.error_code(), 2002);
        assert_eq!(err.category(), ErrorCategory::Configuration);
        assert!(!err.is_recoverable());
        assert!(err.to_string().contains("缓存行大小无效"));
    }

    let mut bad_cfg = SpscRingConfig::standard(6);
    let cap_err = bad_cfg.validate();
    assert!(matches!(
        cap_err,
        Err(RingSpecError::InvalidCapacity { capacity: 6, .. })
    ));

    bad_cfg = SpscRingConfig::standard(8);
    bad_cfg.watermark = WatermarkConfig {
        low_watermark: 6,
        high_watermark: 4,
    };
    assert!(matches!(
        bad_cfg.validate(),
        Err(RingSpecError::InvalidWatermark { .. })
    ));

    let mut weak_order = MemoryOrderPolicy::spsc_standard();
    weak_order.producer_store_write = MemoryOrder::Relaxed;
    let order_err = weak_order.validate();
    assert!(matches!(
        order_err,
        Err(RingSpecError::InvalidMemoryOrderPolicy { .. })
    ));
    if let Err(err) = order_err {
        assert_eq!(err.category(), ErrorCategory::Ordering);
        assert_eq!(err.category().label_zh(), "内存序或时序违规");
        assert!(err.to_string().contains("原子内存序策略不安全"));
    }
    assert!(MemoryOrder::SeqCst.strength_rank() > MemoryOrder::AcqRel.strength_rank());
    assert!(MemoryOrder::AcqRel.satisfies_acquire());
    assert!(MemoryOrder::AcqRel.satisfies_release());
}

#[test]
fn test_wrapping_cursor_boundary_and_empty_full_behavior() {
    let registry = build_demo_registry();
    let mut cfg = SpscRingConfig::standard(4);
    cfg.overflow_policy = OverflowPolicy::RejectNew;
    cfg.watermark = WatermarkConfig {
        low_watermark: 1,
        high_watermark: 3,
    };
    let ring_res = SpscParameterRing::with_initial_cursors(cfg, registry, u64::MAX - 1);
    assert!(ring_res.is_ok());
    let mut ring = match ring_res {
        Ok(r) => r,
        Err(_) => return,
    };

    assert!(ring.is_empty());
    assert!(!ring.is_full());
    assert_eq!(ring.available_slots(), 4);
    assert!(ring.pop_one().is_none());

    let p1 = ParameterId {
        track_id: 1,
        plugin_slot: 0,
        param_index: 1,
    };
    for idx in 0..4u64 {
        let outcome = ring.push(ParameterChangeRequest {
            param_id: p1,
            target_value: 0.1 * ((idx + 1) as f64),
            timestamp: ParameterTimestamp::new(100 + idx * 16, 0, 16, 32),
            smoothing: SmoothingCurve::Linear,
            epoch: 1,
        });
        assert!(matches!(outcome, Ok(PushOutcome::Enqueued { .. })));
    }

    assert!(ring.is_full());
    assert_eq!(ring.len(), 4);
    assert_eq!(ring.write_cursor(), 2);
    assert_eq!(ring.read_cursor(), u64::MAX - 1);
    assert_eq!(ring.watermark_level(), WatermarkLevel::Saturated);
    assert_eq!(ring.fill_ratio_bps(), 10_000);
    assert_eq!(ring.telemetry().cursor_wrap_count, 1);

    let full_err = ring.push(ParameterChangeRequest {
        param_id: p1,
        target_value: 0.9,
        timestamp: ParameterTimestamp::new(200, 0, 16, 32),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(
        full_err,
        Err(RingSpecError::RingBufferFull { capacity: 4 })
    ));
    if let Err(err) = full_err {
        assert!(err.is_recoverable());
        assert_eq!(err.error_code(), 2014);
        assert!(err.to_string().contains("无锁环形缓冲区已满"));
    }

    let first = ring.pop_one();
    assert!(first.is_some());
    if let Some(ev) = first {
        assert_eq!(ev.sequence, 1);
        assert!((ev.target_value - 0.1).abs() < 1e-9);
    }
    assert_eq!(ring.watermark_level(), WatermarkLevel::HighPressure);

    let drained = ring.drain_batch(10);
    assert!(drained.is_ok());
    if let Ok(batch) = drained {
        assert_eq!(batch.events.len(), 3);
        assert_eq!(batch.remaining_len, 0);
        assert_eq!(batch.watermark_after, WatermarkLevel::Normal);
    }
    assert!(ring.is_empty());
    assert_eq!(ring.telemetry().cursor_wrap_count, 2);
    assert_eq!(ring.telemetry().rejected_full_count, 1);
    assert_eq!(ring.telemetry().drained_total, 4);
    assert!(ring.ordering_summary().happens_before_edges >= 2);
}

#[test]
fn test_coalesce_and_drop_oldest_overflow_policies() {
    let registry = build_demo_registry();
    let mut cfg = SpscRingConfig::standard(4);
    cfg.overflow_policy = OverflowPolicy::CoalesceSameParam {
        fallback: CoalesceFallback::DropOldest,
        timestamp_rule: CoalesceTimestampRule::KeepLatest,
    };
    cfg.eager_coalesce_on_push = true;
    let mut ring = match SpscParameterRing::new(cfg, registry.clone()) {
        Ok(r) => r,
        Err(_) => return,
    };

    let p1 = ParameterId {
        track_id: 1,
        plugin_slot: 0,
        param_index: 1,
    };
    let p2 = ParameterId {
        track_id: 1,
        plugin_slot: 0,
        param_index: 2,
    };
    let p3 = ParameterId {
        track_id: 2,
        plugin_slot: 1,
        param_index: 0,
    };

    let o1 = ring.push(ParameterChangeRequest {
        param_id: p1,
        target_value: 0.23,
        timestamp: ParameterTimestamp::new(10, 2, 8, 16),
        smoothing: SmoothingCurve::Exponential,
        epoch: 1,
    });
    assert!(matches!(o1, Ok(PushOutcome::Enqueued { .. })));

    let o2 = ring.push(ParameterChangeRequest {
        param_id: p1,
        target_value: 0.77,
        timestamp: ParameterTimestamp::new(24, 0, 8, 16),
        smoothing: SmoothingCurve::SCurve,
        epoch: 1,
    });
    assert!(matches!(o2, Ok(PushOutcome::CoalescedInPlace { .. })));
    assert_eq!(ring.len(), 1);
    assert_eq!(ring.telemetry().coalesced_count, 1);

    let o3 = ring.push(ParameterChangeRequest {
        param_id: p3,
        target_value: 1.0,
        timestamp: ParameterTimestamp::new(32, 0, 8, 64),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(o3, Ok(PushOutcome::Enqueued { .. })));

    let drained = ring.drain_all();
    assert_eq!(drained.events.len(), 2);
    assert!((drained.events[0].target_value - 0.75).abs() < 1e-9);
    assert_eq!(drained.events[0].coalesced_updates, 1);
    assert_eq!(drained.events[0].timestamp.quantized_frame(), 24);
    assert_eq!(drained.events[1].smoothing, SmoothingCurve::StepImmediate);

    let mut drop_cfg = SpscRingConfig::standard(2);
    drop_cfg.overflow_policy = OverflowPolicy::DropOldest;
    let mut drop_ring = match SpscParameterRing::new(drop_cfg, registry) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert!(
        drop_ring
            .push(ParameterChangeRequest {
                param_id: p1,
                target_value: 0.2,
                timestamp: ParameterTimestamp::new(10, 0, 0, 0),
                smoothing: SmoothingCurve::Linear,
                epoch: 1,
            })
            .is_ok()
    );
    assert!(
        drop_ring
            .push(ParameterChangeRequest {
                param_id: p2,
                target_value: -12.0,
                timestamp: ParameterTimestamp::new(20, 0, 0, 0),
                smoothing: SmoothingCurve::Linear,
                epoch: 1,
            })
            .is_ok()
    );
    let evicted_res = drop_ring.push(ParameterChangeRequest {
        param_id: p3,
        target_value: 1.0,
        timestamp: ParameterTimestamp::new(30, 0, 0, 0),
        smoothing: SmoothingCurve::StepImmediate,
        epoch: 1,
    });
    assert!(matches!(
        evicted_res,
        Ok(PushOutcome::DroppedOldestAndEnqueued {
            dropped_param_id,
            dropped_sequence: 1,
            ..
        }) if dropped_param_id == p1
    ));
    assert_eq!(drop_ring.telemetry().dropped_oldest_count, 1);
    assert_eq!(drop_ring.telemetry().critical_dropped_count, 1);
}

#[test]
fn test_invalid_parameters_out_of_order_timestamps_and_epoch_mismatch() {
    let mut registry = build_demo_registry();
    assert!(!registry.is_empty());
    assert_eq!(registry.len(), 3);

    let dup_err = registry.register(ParameterDescriptor {
        param_id: ParameterId {
            track_id: 1,
            plugin_slot: 0,
            param_index: 1,
        },
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.5,
        quantize_step: None,
        allow_smoothing: true,
        is_critical: false,
    });
    assert!(matches!(
        dup_err,
        Err(RingSpecError::DuplicateParameterRegistration { .. })
    ));

    let mut cfg = SpscRingConfig::standard(8);
    cfg.timestamp_order_policy = TimestampOrderPolicy::StrictMonotonic;
    cfg.max_future_drift_frames = Some(512);
    let mut ring = match SpscParameterRing::new(cfg, registry) {
        Ok(r) => r,
        Err(_) => return,
    };

    let bad_id_err = ring.push(ParameterChangeRequest {
        param_id: ParameterId {
            track_id: 0,
            plugin_slot: 0,
            param_index: 0,
        },
        target_value: 0.5,
        timestamp: ParameterTimestamp::new(100, 0, 0, 0),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(
        bad_id_err,
        Err(RingSpecError::InvalidParameterId { .. })
    ));

    let unreg_err = ring.push(ParameterChangeRequest {
        param_id: ParameterId {
            track_id: 99,
            plugin_slot: 0,
            param_index: 0,
        },
        target_value: 0.5,
        timestamp: ParameterTimestamp::new(100, 0, 0, 0),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(
        unreg_err,
        Err(RingSpecError::UnregisteredParameter { .. })
    ));

    let p1 = ParameterId {
        track_id: 1,
        plugin_slot: 0,
        param_index: 1,
    };
    let nan_err = ring.push(ParameterChangeRequest {
        param_id: p1,
        target_value: f64::NAN,
        timestamp: ParameterTimestamp::new(100, 0, 0, 0),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(
        nan_err,
        Err(RingSpecError::NonFiniteParameterValue { .. })
    ));

    let range_err = ring.push(ParameterChangeRequest {
        param_id: p1,
        target_value: 1.5,
        timestamp: ParameterTimestamp::new(100, 0, 0, 0),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(
        range_err,
        Err(RingSpecError::ParameterValueOutOfRange { .. })
    ));

    assert!(
        ring.push(ParameterChangeRequest {
            param_id: p1,
            target_value: 0.5,
            timestamp: ParameterTimestamp::new(100, 0, 0, 16),
            smoothing: SmoothingCurve::Linear,
            epoch: 1,
        })
        .is_ok()
    );

    let ooo_err = ring.push(ParameterChangeRequest {
        param_id: p1,
        target_value: 0.6,
        timestamp: ParameterTimestamp::new(100, 0, 0, 16),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(
        ooo_err,
        Err(RingSpecError::OutOfOrderTimestamp { .. })
    ));

    let drift_err = ring.push(ParameterChangeRequest {
        param_id: p1,
        target_value: 0.6,
        timestamp: ParameterTimestamp::new(900, 0, 0, 16),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(
        drift_err,
        Err(RingSpecError::FutureTimestampDriftExceeded { .. })
    ));

    let new_epoch = ring.advance_epoch();
    assert_eq!(new_epoch, 2);
    let stale_err = ring.push(ParameterChangeRequest {
        param_id: p1,
        target_value: 0.7,
        timestamp: ParameterTimestamp::new(120, 0, 0, 16),
        smoothing: SmoothingCurve::Linear,
        epoch: 1,
    });
    assert!(matches!(
        stale_err,
        Err(RingSpecError::EpochMismatch {
            expected_epoch: 2,
            actual_epoch: 1
        })
    ));

    let purged = ring.purge_stale_epoch_events();
    assert_eq!(purged, 1);
    assert!(ring.is_empty());
    assert_eq!(ring.telemetry().stale_epoch_rejected_count, 1);
    assert_eq!(ring.telemetry().stale_epoch_skipped_on_drain, 1);
    assert_eq!(ring.telemetry().out_of_order_rejected_count, 2);
    assert_eq!(ring.telemetry().invalid_param_rejected_count, 4);
}

#[test]
fn test_realtime_snapshot_queue_and_audio_block_bridge() {
    let registry = build_demo_registry();
    let ring_cfg = SpscRingConfig::standard(8);
    let snap_cfg = SnapshotQueueConfig::standard(2);

    let bad_snap_cfg = SnapshotQueueConfig::standard(3);
    assert!(matches!(
        bad_snap_cfg.validate(),
        Err(RingSpecError::InvalidSnapshotSlotCount { slots: 3 })
    ));

    let mut bridge = match RealtimeParameterBridge::new(ring_cfg, snap_cfg, registry) {
        Ok(b) => b,
        Err(_) => return,
    };

    let p1 = ParameterId {
        track_id: 1,
        plugin_slot: 0,
        param_index: 1,
    };
    let p2 = ParameterId {
        track_id: 1,
        plugin_slot: 0,
        param_index: 2,
    };

    assert!(
        bridge
            .ring_mut()
            .push(ParameterChangeRequest {
                param_id: p1,
                target_value: 1.0,
                timestamp: ParameterTimestamp::new(100, 0, 16, 64),
                smoothing: SmoothingCurve::Linear,
                epoch: 1,
            })
            .is_ok()
    );
    assert!(
        bridge
            .ring_mut()
            .push(ParameterChangeRequest {
                param_id: p2,
                target_value: -6.0,
                timestamp: ParameterTimestamp::new(300, 0, 16, 0),
                smoothing: SmoothingCurve::StepImmediate,
                epoch: 1,
            })
            .is_ok()
    );

    let pub1 = bridge.process_audio_block(0, 128, 8);
    assert!(pub1.is_ok());
    assert_eq!(bridge.ring().len(), 1);
    assert_eq!(bridge.snapshots().pending_count(), 1);

    let pub2 = bridge.process_audio_block(128, 128, 8);
    assert!(pub2.is_ok());
    let pub3 = bridge.process_audio_block(256, 128, 8);
    assert!(pub3.is_ok());
    if let Ok(outcome) = pub3 {
        assert!(outcome.superseded_previous);
        assert_eq!(outcome.snapshot_seq, 3);
    }
    assert_eq!(bridge.ring().len(), 0);
    assert_eq!(bridge.snapshots().telemetry().superseded_count, 1);

    let latest = bridge.snapshots_mut().consume_latest_snapshot();
    assert!(latest.is_ok());
    if let Ok(Some(mut snap)) = latest {
        assert_eq!(snap.snapshot_seq, 3);
        assert_eq!(snap.audio_frame, 384);
        assert!(snap.verify_checksum().is_ok());
        if let Some(st2) = snap.parameters.get(&p2) {
            assert!((st2.current_value - (-6.0)).abs() < 1e-9);
        }
        snap.audio_frame = 999;
        assert!(matches!(
            snap.verify_checksum(),
            Err(RingSpecError::SnapshotChecksumMismatch { .. })
        ));
    }

    let report = bridge.ring().diagnostic_report();
    assert_eq!(report.active_epoch, 1);
    assert!(report.false_sharing_free);
    assert!(report.summary_zh.contains("无锁环形队列诊断"));
    assert_ne!(report.state_fingerprint, 0);

    let epoch2 = bridge.advance_epoch();
    assert_eq!(epoch2, 2);
    assert_eq!(bridge.snapshots().active_epoch(), 2);
}

#[test]
fn test_snapshot_queue_wrapping_and_drain_and_timestamp_quantization() {
    let ts = ParameterTimestamp::new(100, 5, 16, 32);
    assert_eq!(ts.quantized_frame(), 112);
    assert_eq!(ts.effective_end_frame(), 144);
    assert_eq!(SmoothingCurve::StepImmediate.code(), 0);
    assert!((SmoothingCurve::SCurve.evaluate_ratio(0.5) - 0.5).abs() < 1e-9);

    let snap_cfg = SnapshotQueueConfig::standard(4);
    let mut queue = match RealtimeSnapshotQueue::with_initial_cursors(snap_cfg, u64::MAX - 1) {
        Ok(q) => q,
        Err(_) => return,
    };
    assert!(queue.cache_layout().false_sharing_free());
    assert_eq!(queue.slot_state(0), Some(SnapshotSlotState::Empty));

    for idx in 0..3u64 {
        let res = queue.publish_snapshot(
            1,
            128 * (idx + 1),
            WatermarkLevel::Normal,
            0,
            0,
            std::collections::BTreeMap::new(),
        );
        assert!(res.is_ok());
    }
    assert_eq!(queue.telemetry().cursor_wrap_count, 1);
    assert_eq!(queue.pending_count(), 3);

    let bad_drain = queue.drain_snapshots(0);
    assert!(matches!(
        bad_drain,
        Err(RingSpecError::InvalidDrainLimit { limit: 0 })
    ));

    let drained = queue.drain_snapshots(2);
    assert!(drained.is_ok());
    if let Ok(list) = drained {
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].snapshot_seq, 1);
        assert_eq!(list[1].snapshot_seq, 2);
    }
    assert_eq!(queue.pending_count(), 1);
    assert!(queue.ordering_summary().happens_before_edges >= 1);
}
