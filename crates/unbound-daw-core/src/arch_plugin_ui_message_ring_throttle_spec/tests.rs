use super::*;

fn assert_ok<T, E: core::fmt::Display>(result: Result<T, E>) -> T {
    match result {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外失败: {err}");
            loop {}
        }
    }
}

fn make_param_msg(
    seq: u64,
    ts: u64,
    dir: ChannelDirection,
    plugin: u64,
    param: u32,
    val: f64,
) -> RingMessage {
    assert_ok(RingMessage::new(
        SequenceNumber(seq),
        TimestampMicros(ts),
        dir,
        MessagePayload::ParameterValueUpdate {
            plugin_id: PluginInstanceId(plugin),
            param_id: ParamId(param),
            normalized_value: val,
            gesture_active: true,
        },
    ))
}

fn make_meter_msg(
    seq: u64,
    ts: u64,
    plugin: u64,
    ch: u16,
    peak_db: f64,
    rms_db: f64,
    gr_db: f64,
    clipped: bool,
) -> RingMessage {
    assert_ok(RingMessage::new(
        SequenceNumber(seq),
        TimestampMicros(ts),
        ChannelDirection::RtToUi,
        MessagePayload::MeterFrame {
            plugin_id: PluginInstanceId(plugin),
            channel: ChannelIndex(ch),
            peak_db,
            rms_db,
            gain_reduction_db: gr_db,
            clipped,
        },
    ))
}

fn make_spectrum_msg(seq: u64, ts: u64, plugin: u64, slot: u16, peak_db: f64) -> RingMessage {
    assert_ok(RingMessage::new(
        SequenceNumber(seq),
        TimestampMicros(ts),
        ChannelDirection::RtToUi,
        MessagePayload::SpectrumBandSlice {
            plugin_id: PluginInstanceId(plugin),
            stream_slot: slot,
            band_count: 64,
            peak_bin_db: peak_db,
            centroid_hz: 1_200.0,
            energy_sum_db: peak_db + 3.0,
        },
    ))
}

#[test]
fn spsc_config_validates_power_of_two_cache_line_and_watermarks() {
    assert!(matches!(
        SpscRingConfig::recommended_rt_to_ui(100),
        Err(MessageRingThrottleError::CapacityNotPowerOfTwo(100))
    ));
    assert!(matches!(
        SpscRingConfig::recommended_rt_to_ui(8),
        Err(MessageRingThrottleError::CapacityOutOfRange { capacity: 8, .. })
    ));

    let mut bad_cache = assert_ok(SpscRingConfig::recommended_rt_to_ui(64));
    bad_cache.cache_line_bytes = 32;
    assert!(matches!(
        bad_cache.validate(),
        Err(MessageRingThrottleError::InvalidCacheLineBytes(32))
    ));

    let mut bad_wm = assert_ok(SpscRingConfig::recommended_ui_to_rt(64));
    bad_wm.high_watermark_pct = 92;
    bad_wm.critical_watermark_pct = 90;
    assert!(matches!(
        bad_wm.validate(),
        Err(MessageRingThrottleError::InvalidWatermarkThreshold {
            high_pct: 92,
            critical_pct: 90
        })
    ));

    let valid = assert_ok(SpscRingConfig::recommended_rt_to_ui(256));
    assert_eq!(valid.index_mask(), 255);
}

#[test]
fn bidirectional_contract_rejects_swapped_directions_and_heap_alloc() {
    let mut contract = assert_ok(BidirectionalChannelContract::standard_studio());
    contract.forbid_rt_heap_alloc = false;
    assert!(matches!(
        contract.validate(),
        Err(MessageRingThrottleError::ContractViolation(_))
    ));

    let mut swapped = assert_ok(BidirectionalChannelContract::standard_studio());
    swapped.rt_to_ui.direction = ChannelDirection::UiToRt;
    assert!(matches!(
        swapped.validate(),
        Err(MessageRingThrottleError::ContractViolation(_))
    ));
}

#[test]
fn spsc_ring_coalesces_same_param_latest_value_in_place() {
    let cfg = assert_ok(SpscRingConfig::recommended_ui_to_rt(32));
    let mut ring = assert_ok(SpscRingBuffer::new(cfg));

    let out1 = assert_ok(ring.try_push(make_param_msg(
        1,
        1_000,
        ChannelDirection::UiToRt,
        10,
        42,
        0.25,
    )));
    assert!(matches!(out1, PushOutcome::Enqueued { occupancy: 1, .. }));

    let out2 = assert_ok(ring.try_push(make_param_msg(
        2,
        2_000,
        ChannelDirection::UiToRt,
        10,
        42,
        0.78,
    )));
    assert_eq!(
        out2,
        PushOutcome::CoalescedInPlace {
            merged_count: 2,
            occupancy: 1
        }
    );

    let drained = assert_ok(ring.drain_batch(8));
    assert_eq!(drained.len(), 1);
    assert_eq!(drained[0].merge_count, 2);
    assert!(matches!(
        drained[0].payload,
        MessagePayload::ParameterValueUpdate { normalized_value, .. }
            if (normalized_value - 0.78).abs() < 1e-6
    ));
}

#[test]
fn spsc_ring_coalesces_meter_frames_preserving_peak_envelope_and_clip() {
    let cfg = assert_ok(SpscRingConfig::recommended_rt_to_ui(32));
    let mut ring = assert_ok(SpscRingBuffer::new(cfg));

    let _ = assert_ok(ring.try_push(make_meter_msg(1, 5_000, 7, 0, -3.0, -14.0, -2.0, false)));
    let _ = assert_ok(ring.try_push(make_meter_msg(2, 6_000, 7, 0, 0.5, -11.0, -6.5, true)));
    let out3 = assert_ok(ring.try_push(make_meter_msg(3, 7_000, 7, 0, -12.0, -18.0, -1.0, false)));
    assert_eq!(
        out3,
        PushOutcome::CoalescedInPlace {
            merged_count: 3,
            occupancy: 1
        }
    );

    let drained = assert_ok(ring.drain_batch(4));
    assert_eq!(drained.len(), 1);
    assert_eq!(
        drained[0].payload,
        MessagePayload::MeterFrame {
            plugin_id: PluginInstanceId(7),
            channel: ChannelIndex(0),
            peak_db: 0.5,
            rms_db: -11.0,
            gain_reduction_db: -6.5,
            clipped: true,
        }
    );
}

#[test]
fn backpressure_evicts_spectrum_first_and_preserves_critical_control() {
    let mut cfg = assert_ok(SpscRingConfig::recommended_rt_to_ui(16));
    cfg.coalesce_policy = CoalescePolicy::Disabled;
    let mut ring = assert_ok(SpscRingBuffer::new(cfg));

    for i in 0..8u16 {
        let _ = assert_ok(ring.try_push(make_spectrum_msg(
            u64::from(i) + 1,
            u64::from(i) * 1_000,
            99,
            i,
            -18.0,
        )));
    }
    for i in 0..8u16 {
        let _ = assert_ok(ring.try_push(make_meter_msg(
            u64::from(i) + 9,
            (u64::from(i) + 8) * 1_000,
            99,
            i,
            -6.0,
            -16.0,
            0.0,
            false,
        )));
    }
    assert_eq!(ring.pressure_level(), RingPressureLevel::Saturated);

    let critical = assert_ok(RingMessage::new(
        SequenceNumber(100),
        TimestampMicros(50_000),
        ChannelDirection::RtToUi,
        MessagePayload::PresetSyncMarker {
            plugin_id: PluginInstanceId(99),
            revision: 5,
        },
    ));
    let outcome = assert_ok(ring.try_push(critical));
    assert_eq!(
        outcome,
        PushOutcome::EvictedTelemetryAndEnqueued {
            evicted_priority: MessagePriority::HighFreqSpectrum,
            evicted_seq: SequenceNumber(1),
            occupancy: 16
        }
    );
    assert_eq!(ring.counters.critical_enqueued, 1);
    assert_eq!(ring.counters.critical_dropped, 0);
    assert_eq!(ring.counters.total_evicted_telemetry, 1);
    assert_eq!(
        ring.priority_histogram()
            .get(&MessagePriority::CriticalControl),
        Some(&1)
    );
}

#[test]
fn incoming_low_priority_telemetry_is_dropped_when_ring_full_of_critical() {
    let mut cfg = assert_ok(SpscRingConfig::recommended_rt_to_ui(16));
    cfg.coalesce_policy = CoalescePolicy::Disabled;
    let mut ring = assert_ok(SpscRingBuffer::new(cfg));

    for i in 0..16u64 {
        let ctrl = assert_ok(RingMessage::new(
            SequenceNumber(i + 1),
            TimestampMicros(i * 1_000),
            ChannelDirection::RtToUi,
            MessagePayload::PresetSyncMarker {
                plugin_id: PluginInstanceId(5),
                revision: i + 1,
            },
        ));
        let _ = assert_ok(ring.try_push(ctrl));
    }

    let out = assert_ok(ring.try_push(make_spectrum_msg(17, 20_000, 5, 0, -20.0)));
    assert_eq!(
        out,
        PushOutcome::DroppedIncomingTelemetry {
            priority: MessagePriority::HighFreqSpectrum,
            occupancy: 16
        }
    );
    assert_eq!(ring.counters.total_dropped_incoming_telemetry, 1);
    assert_eq!(ring.counters.critical_dropped, 0);
}

#[test]
fn refresh_throttler_enforces_30_60_120_hz_and_adaptive_downshift_recovery() {
    assert_eq!(UiRefreshRateHz::Hz30.frame_period_us(), 33_333);
    assert_eq!(UiRefreshRateHz::Hz60.frame_period_us(), 16_667);
    assert_eq!(UiRefreshRateHz::Hz120.frame_period_us(), 8_333);

    let cfg = assert_ok(ThrottleConfig::new(UiRefreshRateHz::Hz120, 500, true, 2));
    let mut throttler = assert_ok(UiRefreshThrottler::new(cfg));

    let first = assert_ok(throttler.evaluate_tick(TimestampMicros(0), RingPressureLevel::Normal));
    assert!(matches!(
        first,
        ThrottleDecision::EmitFrame {
            frame_index: 1,
            effective_rate: UiRefreshRateHz::Hz120,
            downshifted: false,
            ..
        }
    ));

    let skipped =
        assert_ok(throttler.evaluate_tick(TimestampMicros(4_000), RingPressureLevel::Normal));
    assert!(matches!(
        skipped,
        ThrottleDecision::SkipUntil {
            effective_rate: UiRefreshRateHz::Hz120,
            ..
        }
    ));

    let downshift =
        assert_ok(throttler.evaluate_tick(TimestampMicros(20_000), RingPressureLevel::Critical));
    assert!(matches!(
        downshift,
        ThrottleDecision::EmitFrame {
            effective_rate: UiRefreshRateHz::Hz60,
            downshifted: true,
            ..
        }
    ));
    assert_eq!(throttler.downshift_events, 1);

    let _ = assert_ok(throttler.evaluate_tick(TimestampMicros(40_000), RingPressureLevel::Normal));
    assert_eq!(throttler.effective_rate, UiRefreshRateHz::Hz60);

    let _ = assert_ok(throttler.evaluate_tick(TimestampMicros(60_000), RingPressureLevel::Normal));
    assert_eq!(throttler.effective_rate, UiRefreshRateHz::Hz120);
    assert_eq!(throttler.recovery_events, 1);
}

#[test]
fn meter_ballistics_peak_hold_release_decay_and_clip_latch() {
    let cfg = BallisticsConfig::preset(BallisticsMode::DigitalPeakFast);
    let mut engine = assert_ok(MeterBallisticsEngine::new(cfg));
    let ch = ChannelIndex(0);

    let s1 = assert_ok(engine.update_channel(ch, 0.2, -10.0, TimestampMicros(0)));
    assert!(s1.clip_latched);
    assert_eq!(s1.clip_count, 1);
    assert!((s1.held_peak_db - 0.2).abs() < 1e-6);

    let s2 = assert_ok(engine.update_channel(ch, -48.0, -48.0, TimestampMicros(500_000)));
    assert!((s2.held_peak_db - 0.2).abs() < 1e-6);
    assert!(s2.display_peak_db < s1.display_peak_db);
    assert!(s2.clip_latched);

    let s3 = assert_ok(engine.update_channel(ch, -48.0, -48.0, TimestampMicros(2_200_000)));
    assert!(s3.held_peak_db < 0.2 && s3.held_peak_db > -48.0);
    assert!(s3.clip_latched);

    let s4 = assert_ok(engine.update_channel(ch, -48.0, -48.0, TimestampMicros(4_000_000)));
    assert!(!s4.clip_latched);

    engine.reset_peak_holds();
    let snap = engine.snapshot();
    if let Some(state) = snap.get(&ch) {
        assert!((state.held_peak_db - state.display_peak_db).abs() < 1e-6);
    } else {
        assert!(false, "通道状态不应缺失");
    }
}

#[test]
fn coalesce_staging_table_respects_budget_and_flushes_by_priority() {
    let mut table = assert_ok(CoalesceStagingTable::new(
        2,
        CoalescePolicy::PeakEnvelopeMerge,
    ));

    assert!(!assert_ok(
        table.ingest(make_spectrum_msg(1, 100, 3, 0, -24.0))
    ));
    assert!(!assert_ok(
        table.ingest(make_meter_msg(2, 200, 3, 0, -6.0, -14.0, -1.5, false))
    ));
    assert!(!assert_ok(table.ingest(make_param_msg(
        3,
        300,
        ChannelDirection::RtToUi,
        3,
        1,
        0.6
    ))));
    assert_eq!(table.len(), 2);
    assert_eq!(table.total_evicted_on_budget, 1);

    let flushed = table.flush_ordered();
    assert_eq!(flushed.len(), 2);
    assert_eq!(flushed[0].priority, MessagePriority::StateMirror);
    assert_eq!(flushed[1].priority, MessagePriority::VisualMeter);
}

#[test]
fn coordinator_end_to_end_bidirectional_flow_and_contract_audit() {
    let contract = assert_ok(BidirectionalChannelContract::standard_studio());
    let throttle = assert_ok(ThrottleConfig::new(UiRefreshRateHz::Hz60, 500, true, 3));
    let ballistics = BallisticsConfig::preset(BallisticsMode::PpmEbuType1);
    let mut coord = assert_ok(PluginUiBridgeCoordinator::new(
        contract, throttle, ballistics,
    ));
    let plugin = PluginInstanceId(42);
    let param = ParamId(7);

    let _ = assert_ok(coord.ui_send(
        MessagePayload::ParameterGestureBegin {
            plugin_id: plugin,
            param_id: param,
        },
        TimestampMicros(1_000),
    ));
    let _ = assert_ok(coord.ui_send(
        MessagePayload::ParameterValueUpdate {
            plugin_id: plugin,
            param_id: param,
            normalized_value: 0.3,
            gesture_active: true,
        },
        TimestampMicros(2_000),
    ));
    let _ = assert_ok(coord.ui_send(
        MessagePayload::ParameterValueUpdate {
            plugin_id: plugin,
            param_id: param,
            normalized_value: 0.85,
            gesture_active: true,
        },
        TimestampMicros(3_000),
    ));
    let _ = assert_ok(coord.ui_send(
        MessagePayload::ParameterGestureEnd {
            plugin_id: plugin,
            param_id: param,
        },
        TimestampMicros(4_000),
    ));
    let _ = assert_ok(coord.ui_send(
        MessagePayload::BypassStateChange {
            plugin_id: plugin,
            bypassed: true,
        },
        TimestampMicros(5_000),
    ));

    let rt_cmds = assert_ok(coord.rt_drain_ui_commands(16));
    assert_eq!(rt_cmds.len(), 4);
    assert!(
        matches!(rt_cmds[1].payload, MessagePayload::ParameterValueUpdate { normalized_value, .. } if (normalized_value - 0.85).abs() < 1e-6)
    );

    let _ = assert_ok(coord.rt_publish(
        MessagePayload::MeterFrame {
            plugin_id: plugin,
            channel: ChannelIndex(0),
            peak_db: -1.5,
            rms_db: -12.0,
            gain_reduction_db: -3.0,
            clipped: false,
        },
        TimestampMicros(10_000),
    ));
    let _ = assert_ok(coord.rt_publish(
        MessagePayload::SpectrumBandSlice {
            plugin_id: plugin,
            stream_slot: 0,
            band_count: 256,
            peak_bin_db: -9.0,
            centroid_hz: 1_500.0,
            energy_sum_db: -6.0,
        },
        TimestampMicros(11_000),
    ));
    let _ = assert_ok(coord.rt_publish(
        MessagePayload::ParameterValueUpdate {
            plugin_id: plugin,
            param_id: param,
            normalized_value: 0.85,
            gesture_active: false,
        },
        TimestampMicros(12_000),
    ));
    let _ = assert_ok(coord.rt_publish(
        MessagePayload::PresetSyncMarker {
            plugin_id: plugin,
            revision: 2,
        },
        TimestampMicros(13_000),
    ));

    let frame1 = assert_ok(coord.ui_poll_frame(TimestampMicros(20_000), 64));
    let snap = match frame1 {
        Some(s) => s,
        None => {
            assert!(false, "首帧应立即产出视觉快照");
            return;
        }
    };
    assert_eq!(snap.frame_index, 1);
    assert_eq!(snap.effective_rate, UiRefreshRateHz::Hz60);
    assert_eq!(snap.drained_rt_messages, 4);
    assert_eq!(snap.control_events.len(), 1);
    assert!(snap.meters.contains_key(&ChannelIndex(0)));
    assert_eq!(snap.latest_params.get(&(plugin, param)), Some(&0.85));

    assert!(assert_ok(coord.ui_poll_frame(TimestampMicros(25_000), 64)).is_none());
    assert!(coord.audit_contract_invariants().all_passed);
    let diag = coord.diagnostic_snapshot();
    assert_eq!(diag.effective_refresh_hz, 60);
    assert!(diag.active_plugin_ids.contains(&plugin));
    assert!(!diag.health_summary_zh.is_empty());
}

#[test]
fn error_messages_are_simplified_chinese_and_reject_invalid_inputs() {
    let err_norm = RingMessage::new(
        SequenceNumber(1),
        TimestampMicros(0),
        ChannelDirection::UiToRt,
        MessagePayload::ParameterValueUpdate {
            plugin_id: PluginInstanceId(1),
            param_id: ParamId(1),
            normalized_value: 1.5,
            gesture_active: false,
        },
    );
    match err_norm {
        Err(err) => assert!(err.to_string().contains("归一化参数值")),
        Ok(_) => assert!(false, "超范围归一化参数应被拒绝"),
    }

    let cfg = assert_ok(SpscRingConfig::recommended_rt_to_ui(32));
    let mut ring = assert_ok(SpscRingBuffer::new(cfg));
    let wrong_msg = assert_ok(RingMessage::new(
        SequenceNumber(1),
        TimestampMicros(100),
        ChannelDirection::UiToRt,
        MessagePayload::BypassStateChange {
            plugin_id: PluginInstanceId(1),
            bypassed: false,
        },
    ));
    match ring.try_push(wrong_msg) {
        Err(err) => assert!(err.to_string().contains("消息方向不匹配")),
        Ok(_) => assert!(false, "方向不匹配消息应被拒绝"),
    }
}
