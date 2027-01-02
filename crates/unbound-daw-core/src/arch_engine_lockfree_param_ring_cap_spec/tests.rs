use super::*;

fn default_window() -> SampleFrameWindow {
    SampleFrameWindow {
        block_start_frame: 48_000,
        block_frame_count: 256,
        sample_rate_hz: 48_000,
        max_late_frames: 64,
        max_lookahead_frames: 512,
        order_policy: TimestampOrderPolicy::NonDecreasing,
    }
}

fn make_event(
    sequence: u64,
    param_id: u32,
    sample_frame: u64,
    value_norm: f64,
    priority: ParamPriority,
) -> ParamEvent {
    ParamEvent {
        sequence,
        param_id,
        sample_frame,
        value_norm,
        priority,
    }
}

#[test]
fn test_capacity_power_of_two_alignment_and_padding() -> Result<(), ParamRingSpecError> {
    let cfg = RingCapacityConfig {
        requested_slots: 100,
        max_slots: 1024,
        slot_bytes: 32,
        cache_line_bytes: 64,
        align_mode: CapacityAlignMode::NextPowerOfTwo,
        indexing_scheme: IndexingScheme::OneEmptySlot,
    };
    let layout = align_capacity_power_of_two(&cfg)?;
    assert_eq!(layout.aligned_slots, 128);
    assert_eq!(layout.usable_slots, 127);
    assert_eq!(layout.index_mask, 127);
    assert_eq!(layout.ring_buffer_bytes, 4096);
    assert_eq!(layout.padded_total_bytes, 4224);
    assert_eq!(layout.waste_slots, 28);
    assert_eq!(layout.slot_index(129), 1);
    assert!(layout.utilization_ratio > 0.78 && layout.utilization_ratio < 0.79);
    Ok(())
}

#[test]
fn test_capacity_alignment_modes_and_errors() {
    let non_pow2_exact = RingCapacityConfig {
        requested_slots: 50,
        max_slots: 256,
        slot_bytes: 16,
        cache_line_bytes: 64,
        align_mode: CapacityAlignMode::ExactPowerOfTwo,
        indexing_scheme: IndexingScheme::WrappingCounter,
    };
    let err = align_capacity_power_of_two(&non_pow2_exact);
    assert!(matches!(
        err,
        Err(ParamRingSpecError::RequestedSlotsNotPowerOfTwo { requested: 50 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("2 的整数次幂"));
    }

    let clamped = RingCapacityConfig {
        requested_slots: 600,
        max_slots: 512,
        slot_bytes: 16,
        cache_line_bytes: 64,
        align_mode: CapacityAlignMode::NextPowerOfTwoClamped,
        indexing_scheme: IndexingScheme::WrappingCounter,
    };
    let layout = align_capacity_power_of_two(&clamped);
    assert!(matches!(layout, Ok(l) if l.aligned_slots == 512 && l.usable_slots == 512));

    let bad_slot = RingCapacityConfig {
        requested_slots: 16,
        max_slots: 256,
        slot_bytes: 12,
        cache_line_bytes: 64,
        align_mode: CapacityAlignMode::ExactPowerOfTwo,
        indexing_scheme: IndexingScheme::WrappingCounter,
    };
    assert!(matches!(
        align_capacity_power_of_two(&bad_slot),
        Err(ParamRingSpecError::InvalidSlotBytes { slot_bytes: 12 })
    ));
}

#[test]
fn test_watermark_ratios_and_classification() -> Result<(), ParamRingSpecError> {
    let wm = WatermarkSpec::from_ratios(16, 0.25, 0.5, 0.75)?;
    assert_eq!(wm.low_watermark_slots, 4);
    assert_eq!(wm.high_watermark_slots, 8);
    assert_eq!(wm.critical_watermark_slots, 12);
    assert_eq!(wm.classify(3, 16), WatermarkLevel::Normal);
    assert_eq!(wm.classify(4, 16), WatermarkLevel::Elevated);
    assert_eq!(wm.classify(8, 16), WatermarkLevel::High);
    assert_eq!(wm.classify(12, 16), WatermarkLevel::Critical);
    assert_eq!(wm.classify(16, 16), WatermarkLevel::Full);
    assert_eq!(WatermarkLevel::Critical.label_zh(), "临界溢流水位");

    let bad_ratio = WatermarkSpec::from_ratios(16, 0.6, 0.5, 0.8);
    assert!(matches!(
        bad_ratio,
        Err(ParamRingSpecError::InvalidWatermarkRatio { .. })
    ));
    Ok(())
}

#[test]
fn test_timestamp_window_classification_and_batch_report() -> Result<(), ParamRingSpecError> {
    let win = default_window();
    let duration_ms = win.block_duration_ms()?;
    assert!((duration_ms - 5.333_333_333).abs() < 0.001);

    let events = [
        make_event(1, 10, 47_980, 0.1, ParamPriority::Normal),
        make_event(2, 10, 48_000, 0.2, ParamPriority::High),
        make_event(3, 20, 48_128, 0.5, ParamPriority::Critical),
        make_event(4, 20, 48_300, 0.9, ParamPriority::Low),
    ];
    let report = validate_event_batch(&win, &events)?;
    assert_eq!(report.total_events, 4);
    assert_eq!(report.late_tolerated_count, 1);
    assert_eq!(report.immediate_count, 1);
    assert_eq!(report.in_block_count, 1);
    assert_eq!(report.future_queued_count, 1);
    assert_eq!(report.earliest_frame, Some(47_980));
    assert_eq!(report.latest_frame, Some(48_300));
    assert_eq!(report.min_inter_event_frames, Some(20));
    assert_eq!(report.touched_params.len(), 2);
    assert_eq!(report.per_param_counts.get(&10), Some(&2));
    assert_eq!(report.latest_frame_by_param.get(&20), Some(&48_300));
    Ok(())
}

#[test]
fn test_timestamp_and_value_validation_errors() {
    let mut win = default_window();
    win.order_policy = TimestampOrderPolicy::StrictIncreasing;

    let too_late = [make_event(1, 1, 47_900, 0.5, ParamPriority::Normal)];
    assert!(matches!(
        validate_event_batch(&win, &too_late),
        Err(ParamRingSpecError::TimestampTooLate { .. })
    ));

    let too_future = [make_event(1, 1, 49_000, 0.5, ParamPriority::Normal)];
    assert!(matches!(
        validate_event_batch(&win, &too_future),
        Err(ParamRingSpecError::TimestampTooFarFuture { .. })
    ));

    let dup_frame = [
        make_event(1, 1, 48_010, 0.2, ParamPriority::Normal),
        make_event(2, 1, 48_010, 0.4, ParamPriority::Normal),
    ];
    assert!(matches!(
        validate_event_batch(&win, &dup_frame),
        Err(ParamRingSpecError::TimestampOrderViolation { .. })
    ));

    let bad_val = [make_event(1, 1, 48_010, f64::NAN, ParamPriority::Normal)];
    assert!(matches!(
        validate_event_batch(&win, &bad_val),
        Err(ParamRingSpecError::NonFiniteParamValue { .. })
    ));

    let out_of_range = [make_event(1, 1, 48_010, 1.25, ParamPriority::Normal)];
    assert!(matches!(
        validate_event_batch(&win, &out_of_range),
        Err(ParamRingSpecError::ParamValueOutOfRange { .. })
    ));
}

#[test]
fn test_sim_coalesce_and_drop_oldest_policies() -> Result<(), ParamRingSpecError> {
    let cfg = RingCapacityConfig {
        requested_slots: 4,
        max_slots: 64,
        slot_bytes: 32,
        cache_line_bytes: 64,
        align_mode: CapacityAlignMode::ExactPowerOfTwo,
        indexing_scheme: IndexingScheme::WrappingCounter,
    };
    let wm = WatermarkSpec {
        low_watermark_slots: 1,
        high_watermark_slots: 2,
        critical_watermark_slots: 3,
    };
    let win = default_window();

    let mut coalesce_sim = SpscParamRingSpecSim::new(&cfg, wm, OverflowPolicy::CoalesceSameParam)?;
    for idx in 1..=4u64 {
        let out = coalesce_sim.push(
            &win,
            make_event(idx, idx as u32, 48_000 + idx, 0.5, ParamPriority::Normal),
        )?;
        assert!(matches!(out, PushOutcome::Enqueued { .. }));
    }
    let coal = coalesce_sim.push(&win, make_event(5, 2, 48_010, 0.9, ParamPriority::Normal))?;
    assert_eq!(
        coal,
        PushOutcome::Coalesced {
            param_id: 2,
            replaced_sequence: 2,
            watermark: WatermarkLevel::Full,
        }
    );
    let rej = coalesce_sim.push(&win, make_event(6, 99, 48_011, 0.8, ParamPriority::Normal))?;
    assert_eq!(
        rej,
        PushOutcome::RejectedNewest {
            sequence: 6,
            watermark: WatermarkLevel::Full,
        }
    );
    assert_eq!(coalesce_sim.telemetry().coalesced_count, 1);
    assert_eq!(coalesce_sim.telemetry().rejected_count, 1);

    let mut drop_sim = SpscParamRingSpecSim::new(&cfg, wm, OverflowPolicy::DropOldest)?;
    for idx in 1..=4u64 {
        let _ = drop_sim.push(
            &win,
            make_event(idx, idx as u32, 48_000 + idx, 0.3, ParamPriority::Normal),
        )?;
    }
    let dropped = drop_sim.push(&win, make_event(5, 5, 48_020, 0.7, ParamPriority::Normal))?;
    assert_eq!(
        dropped,
        PushOutcome::DroppedOldestAndEnqueued {
            dropped_sequence: 1,
            enqueued_sequence: 5,
            watermark: WatermarkLevel::Full,
        }
    );
    assert_eq!(drop_sim.pop().map(|e| e.sequence), Some(2));
    Ok(())
}

#[test]
fn test_sim_shed_non_critical_and_drain_for_block() -> Result<(), ParamRingSpecError> {
    let cfg = RingCapacityConfig {
        requested_slots: 4,
        max_slots: 64,
        slot_bytes: 32,
        cache_line_bytes: 64,
        align_mode: CapacityAlignMode::ExactPowerOfTwo,
        indexing_scheme: IndexingScheme::WrappingCounter,
    };
    let wm = WatermarkSpec {
        low_watermark_slots: 1,
        high_watermark_slots: 2,
        critical_watermark_slots: 3,
    };
    let win = default_window();

    let mut sim = SpscParamRingSpecSim::new(&cfg, wm, OverflowPolicy::ShedNonCritical)?;
    let _ = sim.push(&win, make_event(1, 1, 47_990, 0.1, ParamPriority::Low))?;
    let _ = sim.push(&win, make_event(2, 2, 48_050, 0.2, ParamPriority::Normal))?;
    let _ = sim.push(&win, make_event(3, 3, 48_300, 0.3, ParamPriority::High))?;

    let shed = sim.push(&win, make_event(4, 4, 48_310, 0.4, ParamPriority::Low))?;
    assert_eq!(
        shed,
        PushOutcome::ShedLowPriority {
            sequence: 4,
            priority: ParamPriority::Low,
            watermark: WatermarkLevel::Critical,
        }
    );

    let hi = sim.push(&win, make_event(5, 5, 48_100, 0.9, ParamPriority::Critical));
    assert!(matches!(
        hi,
        Err(ParamRingSpecError::TimestampOrderViolation { .. })
    ));

    let hi_ok = sim.push(&win, make_event(5, 5, 48_320, 0.9, ParamPriority::Critical))?;
    assert!(matches!(hi_ok, PushOutcome::Enqueued { .. }));

    let drained = sim.drain_for_block(&win)?;
    assert_eq!(drained.len(), 2);
    assert_eq!(drained[0].0, 0);
    assert_eq!(drained[1].0, 50);
    assert_eq!(sim.occupancy(), 2);
    assert_eq!(sim.telemetry().shed_count, 1);
    assert_eq!(sim.telemetry().popped_count, 2);
    Ok(())
}

#[test]
fn test_sim_block_producer_denied_and_zh_labels() -> Result<(), ParamRingSpecError> {
    let cfg = RingCapacityConfig {
        requested_slots: 4,
        max_slots: 64,
        slot_bytes: 32,
        cache_line_bytes: 64,
        align_mode: CapacityAlignMode::ExactPowerOfTwo,
        indexing_scheme: IndexingScheme::WrappingCounter,
    };
    let wm = WatermarkSpec {
        low_watermark_slots: 1,
        high_watermark_slots: 2,
        critical_watermark_slots: 3,
    };
    let win = default_window();

    let mut sim = SpscParamRingSpecSim::new(&cfg, wm, OverflowPolicy::BlockProducerDenied)?;
    assert_eq!(
        sim.overflow_policy().label_zh(),
        "实时线程禁止阻塞并拒绝写入"
    );
    assert_eq!(ParamPriority::Critical.label_zh(), "关键优先级");
    assert_eq!(sim.layout().aligned_slots, 4);

    for idx in 1..=4u64 {
        let _ = sim.push(
            &win,
            make_event(idx, idx as u32, 48_000 + idx, 0.5, ParamPriority::Normal),
        )?;
    }
    let denied = sim.push(&win, make_event(5, 5, 48_010, 0.6, ParamPriority::Critical))?;
    assert_eq!(
        denied,
        PushOutcome::BlockingDenied {
            sequence: 5,
            watermark: WatermarkLevel::Full,
        }
    );
    assert_eq!(sim.telemetry().blocking_denied_count, 1);
    assert_eq!(sim.free_slots(), 0);
    Ok(())
}
