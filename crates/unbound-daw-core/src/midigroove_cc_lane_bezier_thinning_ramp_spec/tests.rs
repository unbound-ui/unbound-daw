use super::*;

fn must_ok<T, E: fmt::Debug>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            let msg = format!("{err:?}");
            assert!(msg.is_empty(), "意外错误: {msg}");
            loop {}
        }
    }
}

fn assert_err_chinese<T: fmt::Debug>(res: Result<T, CcLaneError>, expected_fragment: &str) {
    match res {
        Ok(val) => assert!(
            false,
            "期望错误包含 {expected_fragment}，但得到 Ok({val:?})"
        ),
        Err(err) => {
            let msg = err.to_string();
            assert!(
                msg.contains(expected_fragment),
                "错误文案未包含期望片段 {expected_fragment}，实际：{msg}"
            );
        }
    }
}

#[test]
fn constants_and_metadata_helpers_match_spec() {
    assert_eq!(default_ppq(), 960);
    assert_eq!(max_value_7bit(), 127);
    assert_eq!(max_value_14bit(), 16_383);
    assert_eq!(max_nodes_per_lane(), 4_096);
    assert_eq!(compiled_lut_points(), 64);
    assert_eq!(midi_serial_bytes_per_sec(), 3_125);
    assert_eq!(CcResolution::Bit7.byte_cost(), 3);
    assert_eq!(CcResolution::Bit14.byte_cost(), 6);
    assert_eq!(CcResolution::Bit7.max_raw_value(), 127);
    assert_eq!(CcResolution::Bit14.max_raw_value(), 16_383);
}

#[test]
fn cc_classification_and_lane_key_validation() {
    assert_eq!(classify_cc_number(1), CcCategory::HighResPairMsb);
    assert_eq!(classify_cc_number(33), CcCategory::HighResPairLsb);
    assert_eq!(classify_cc_number(64), CcCategory::Switch);
    assert_eq!(classify_cc_number(74), CcCategory::Continuous);
    assert_eq!(classify_cc_number(98), CcCategory::RpnNrpn);
    assert_eq!(classify_cc_number(121), CcCategory::ChannelMode);

    let key14 = must_ok(CcLaneKey::new_14bit(0, 11));
    assert_eq!(key14.channel(), 0);
    assert_eq!(key14.cc_msb(), 11);
    assert_eq!(key14.lsb_cc(), Some(43));
    assert_eq!(key14.resolution(), CcResolution::Bit14);
    assert_eq!(key14.default_priority(), CcEventPriority::Continuous);

    let sustain = must_ok(CcLaneKey::new_7bit(2, 64));
    assert!(sustain.is_sustain_pedal());
    assert!(sustain.is_critical_control());
    assert_eq!(sustain.lsb_cc(), None);
    assert_eq!(sustain.default_priority(), CcEventPriority::Important);

    let reset = must_ok(CcLaneKey::new_7bit(0, 121));
    assert!(reset.is_critical_control());
    assert_eq!(reset.default_priority(), CcEventPriority::Critical);
    assert!(reset.default_priority().is_critical());

    assert_err_chinese(CcLaneKey::new_7bit(16, 7), "无效的 MIDI 通道编号");
    assert_err_chinese(CcLaneKey::new_7bit(0, 128), "无效的 MIDI CC 编号");
    assert_err_chinese(CcLaneKey::new_14bit(0, 32), "不支持 14 位 MSB/LSB 配对");
}

#[test]
fn cc_value_7bit_and_14bit_roundtrips_and_errors() {
    let v7 = must_ok(CcValue::from_7bit(100));
    assert_eq!(v7.as_7bit(), 100);
    assert_eq!(v7.to_msb_lsb(), (100, 0));
    assert!((v7.to_normalized() - 100.0 / 127.0).abs() < 1e-12);

    let v14 = must_ok(CcValue::from_msb_lsb(64, 37));
    assert_eq!(v14.as_7bit(), 64);
    assert_eq!(v14.as_14bit(), (64 << 7) | 37);
    assert_eq!(v14.to_msb_lsb(), (64, 37));

    let v14_direct = must_ok(CcValue::from_14bit(16_383));
    assert_eq!(v14_direct.to_msb_lsb(), (127, 127));
    assert_eq!(v14_direct.quantize_to(CcResolution::Bit7).as_7bit(), 127);

    let from_norm = must_ok(CcValue::from_normalized(0.5, CcResolution::Bit14));
    assert!((from_norm.to_normalized() - 0.5).abs() < 1e-3);
    assert!(v14.abs_diff_14bit(CcValue::zero(CcResolution::Bit14)) > 0);
    assert!(v7.abs_diff_7bit(CcValue::zero(CcResolution::Bit7)) == 100);

    assert_err_chinese(CcValue::from_7bit(128), "7 位 CC 数值越界");
    assert_err_chinese(CcValue::from_14bit(16_384), "14 位 CC 数值越界");
    assert_err_chinese(CcValue::from_msb_lsb(128, 0), "7 位 CC 数值越界");
    assert_err_chinese(CcValue::from_msb_lsb(0, 128), "7 位 CC 数值越界");
    assert_err_chinese(
        CcValue::from_normalized(1.5, CcResolution::Bit7),
        "归一化数值非法",
    );
    assert_err_chinese(
        CcValue::from_normalized(f64::NAN, CcResolution::Bit7),
        "归一化数值非法",
    );
}

#[test]
fn ppq_scaling_and_legacy_normalization() {
    assert_eq!(must_ok(normalize_tick_from_ppq(480, 480)), 960);
    assert_eq!(must_ok(normalize_tick_from_ppq(240, 480)), 480);
    assert_eq!(must_ok(scale_tick_between_ppq(960, 960, 480)), 480);
    assert_eq!(must_ok(scale_tick_between_ppq(320, 960, 960)), 320);
    assert_err_chinese(normalize_tick_from_ppq(100, 0), "不支持的历史 PPQ 基准");
    assert_err_chinese(
        scale_tick_between_ppq(100, 960, 99_999),
        "不支持的历史 PPQ 基准",
    );
}

#[test]
fn curve_shapes_monotonic_and_validated() {
    let shapes = [
        CurveShape::Step,
        CurveShape::Linear,
        CurveShape::default_s_curve(),
        CurveShape::SCurve { smoothness: 1.8 },
        CurveShape::Exponential { curvature: 3.0 },
        CurveShape::Logarithmic { curvature: 3.0 },
        CurveShape::QuadraticBezier { cx: 0.25, cy: 0.8 },
        CurveShape::ease_in_cubic(),
        CurveShape::ease_out_cubic(),
        CurveShape::ease_in_out_cubic(),
        CurveShape::HermiteTension { tension: 0.3 },
    ];

    for shape in shapes {
        must_ok(shape.validate());
        assert_eq!(shape.evaluate(0.0), 0.0);
        assert_eq!(shape.evaluate(1.0), 1.0);
        if !shape.is_step() {
            let mut prev = 0.0;
            for step in 1..=20 {
                let t = step as f64 / 20.0;
                let y = shape.evaluate(t);
                assert!(y + 1e-6 >= prev, "曲线 {shape:?} 在 t={t} 未保持单调");
                prev = y;
            }
            assert!(shape.evaluate_derivative(0.5) >= 0.0);
        } else {
            assert_eq!(shape.evaluate(0.5), 0.0);
            assert_eq!(shape.evaluate_derivative(0.5), 0.0);
        }
    }

    assert_err_chinese(
        CurveShape::SCurve { smoothness: 3.0 }.validate(),
        "smoothness",
    );
    assert_err_chinese(
        CurveShape::Exponential { curvature: 12.0 }.validate(),
        "curvature",
    );
    assert_err_chinese(
        CurveShape::QuadraticBezier { cx: -0.1, cy: 0.5 }.validate(),
        "cx",
    );
    assert_err_chinese(
        CurveShape::CubicBezier {
            x1: 1.2,
            y1: 0.0,
            x2: 0.5,
            y2: 1.0,
        }
        .validate(),
        "x1",
    );
    assert_err_chinese(
        CurveShape::HermiteTension { tension: 2.0 }.validate(),
        "tension",
    );
}

#[test]
fn lane_crud_transforms_and_compiled_lut() {
    let key = must_ok(CcLaneKey::new_14bit(1, 11));
    let mut lane = CcAutomationLane::new(key);
    assert!(lane.is_empty());

    let n1 = must_ok(lane.insert_node(
        0,
        CcValue::zero(CcResolution::Bit14),
        CurveShape::ease_in_out_cubic(),
    ));
    let n2 = must_ok(lane.insert_node(
        960,
        CcValue::max_value(CcResolution::Bit14),
        CurveShape::Linear,
    ));
    assert_eq!(lane.node_count(), 2);
    assert_eq!(lane.first_node().map(|n| n.node_id), Some(n1));
    assert_eq!(lane.last_node().map(|n| n.node_id), Some(n2));

    assert_err_chinese(
        lane.insert_node(0, CcValue::zero(CcResolution::Bit14), CurveShape::Linear),
        "已存在曲线节点",
    );
    assert_err_chinese(
        lane.insert_node(480, CcValue::zero(CcResolution::Bit7), CurveShape::Linear),
        "分辨率不匹配",
    );

    let mid = lane.evaluate_normalized(480);
    assert!((mid - 0.5).abs() < 0.05);

    must_ok(lane.move_node(n2, 1920));
    assert!(lane.node_at_tick(960).is_none());
    assert!(lane.node_at_tick(1920).is_some());

    must_ok(lane.set_node_curve(n1, CurveShape::default_s_curve()));
    must_ok(lane.set_node_value(n1, must_ok(CcValue::from_14bit(1000))));
    assert_eq!(
        lane.find_node_by_id(n1).map(|n| n.value.as_14bit()),
        Some(1000)
    );

    let touched = must_ok(lane.set_selection_in_range(0, 1920, true));
    assert_eq!(touched, 2);
    lane.clear_selection();

    let scaled_count = must_ok(lane.scale_values_in_range(0, 1920, 0.5, 0.5));
    assert_eq!(scaled_count, 2);
    let inverted_count = must_ok(lane.invert_values_in_range(0, 1920));
    assert_eq!(inverted_count, 2);
    assert_eq!(lane.shift_ticks(120), 2);
    assert!(lane.node_at_tick(120).is_some());

    let lut = must_ok(lane.compile_lut_for_range(120, 2040));
    assert!(lut.active);
    let exact = lane.evaluate_normalized(1080) as f32;
    let sampled = lut.sample_at_tick(1080);
    assert!((exact - sampled).abs() < 0.02);

    must_ok(lane.remove_node_by_id(n1));
    must_ok(lane.remove_node_at_tick(2040));
    assert!(lane.is_empty());
    assert_err_chinese(lane.remove_node_by_id(999), "未找到编号为");
    assert_err_chinese(lane.remove_node_at_tick(999), "未找到时刻");
}

#[test]
fn ramp_builder_and_step_corners_and_extrema() {
    let key = must_ok(CcLaneKey::new_7bit(0, 74));
    let spec = RampSpec {
        start_tick: 0,
        end_tick: 960,
        start_value: CcValue::zero(CcResolution::Bit7),
        end_value: CcValue::max_value(CcResolution::Bit7),
        curve: CurveShape::Linear,
        step_ticks: 24,
    };
    let ramp = must_ok(build_ramp_events(key, &spec));
    assert!(ramp.len() >= 40);
    assert_eq!(ramp[0].tick, 0);
    assert_eq!(ramp[ramp.len() - 1].tick, 960);

    let thin_cfg = ThinningConfig {
        epsilon_norm: 0.01,
        time_weight: 0.1,
        preserve_endpoints: true,
        preserve_extrema: true,
        preserve_step_corners: true,
        corner_jump_threshold_norm: 0.2,
        deduplicate_identical_values: true,
        max_gap_ticks: None,
    };
    let thinned = must_ok(thin_cc_events(&ramp, &thin_cfg));
    assert!(thinned.stats.output_count < thinned.stats.input_count / 4);
    assert!(thinned.stats.max_error_norm <= 0.02);

    assert_err_chinese(
        build_ramp_events(
            key,
            &RampSpec {
                step_ticks: 0,
                ..spec.clone()
            },
        ),
        "无效的采样步长",
    );
    assert_err_chinese(
        thin_cc_events(
            &ramp,
            &ThinningConfig {
                epsilon_norm: -0.1,
                ..ThinningConfig::default()
            },
        ),
        "抽稀容差参数非法",
    );
}

#[test]
fn thinning_preserves_extrema_step_corners_and_gap_anchors() {
    let key = must_ok(CcLaneKey::new_7bit(0, 1));
    let mut events = Vec::new();
    let pattern = [0u8, 0, 0, 0, 100, 100, 100, 20, 20, 120, 0, 0, 0, 0, 0, 0];
    for (i, &val) in pattern.iter().enumerate() {
        events.push(CcPairedEvent {
            tick: (i as u64) * 100,
            key,
            value: must_ok(CcValue::from_7bit(val)),
            priority: CcEventPriority::Continuous,
            is_endpoint: i == 0 || i + 1 == pattern.len(),
            is_corner: false,
        });
    }

    let extrema = detect_local_extrema(&events);
    assert!(!extrema.is_empty());
    let corners = detect_step_corners(&events, 0.3);
    assert!(!corners.is_empty());

    let cfg = ThinningConfig {
        epsilon_norm: 0.02,
        time_weight: 0.1,
        preserve_endpoints: true,
        preserve_extrema: true,
        preserve_step_corners: true,
        corner_jump_threshold_norm: 0.3,
        deduplicate_identical_values: true,
        max_gap_ticks: Some(250),
    };
    let result = must_ok(thin_cc_events(&events, &cfg));
    assert!(result.stats.removed_duplicates > 0);
    assert!(result.stats.preserved_corners > 0);
    assert!(result.events.len() < events.len());
    for win in result.events.windows(2) {
        assert!(win[1].tick.saturating_sub(win[0].tick) <= 300);
    }
    let (max_err, mean_err) = compute_thinning_error_metrics(&events, &result.events);
    assert!(max_err >= mean_err);
}

#[test]
fn chase_rack_handles_14bit_ordering_dedup_and_reset() {
    let mut rack = CcLaneRack::new();
    let k_expr = must_ok(CcLaneKey::new_14bit(0, 11));
    let mut l_expr = CcAutomationLane::new(k_expr);
    must_ok(l_expr.insert_node(0, CcValue::zero(CcResolution::Bit14), CurveShape::Linear));
    must_ok(l_expr.insert_node(
        960,
        CcValue::max_value(CcResolution::Bit14),
        CurveShape::Linear,
    ));
    rack.add_lane(l_expr);

    let k_sustain = must_ok(CcLaneKey::new_7bit(0, 64));
    let mut l_sustain = CcAutomationLane::new(k_sustain);
    must_ok(l_sustain.insert_node(240, must_ok(CcValue::from_7bit(127)), CurveShape::Step));
    rack.add_lane(l_sustain);

    let k_muted = must_ok(CcLaneKey::new_7bit(0, 74));
    let mut l_muted = CcAutomationLane::new(k_muted);
    must_ok(l_muted.insert_node(0, must_ok(CcValue::from_7bit(80)), CurveShape::Linear));
    l_muted.set_muted(true);
    rack.add_lane(l_muted);

    let policy = ChasePolicy {
        emit_lsb_before_msb: false,
        ..ChasePolicy::default()
    };
    let report = rack.chase_diff_and_commit(480, &policy);
    assert_eq!(report.muted_count, 1);
    assert_eq!(report.paired_events.len(), 2);
    assert_eq!(report.emitted_events.len(), 3);
    assert_eq!(report.emitted_events[0].cc, 11);
    assert_eq!(report.emitted_events[1].cc, 43);
    assert_eq!(report.emitted_events[2].cc, 64);

    let repeat = rack.chase_diff_and_commit(480, &policy);
    assert_eq!(repeat.skipped_unchanged, 2);
    assert!(repeat.emitted_events.is_empty());

    let reset_ev = must_ok(rack.apply_reset_all_controllers(0, 500));
    assert_eq!(reset_ev.len(), 1);
    assert_eq!(reset_ev[0].cc, 121);
    assert!(reset_ev[0].priority.is_critical());
    assert_err_chinese(
        rack.apply_reset_all_controllers(16, 500),
        "无效的 MIDI 通道编号",
    );

    let exported =
        must_ok(rack.export_all_raw_events(0, 960, 48, Some(&ThinningConfig::default()), false));
    assert!(!exported.is_empty());
}

#[test]
fn throttle_scheduler_coalesces_limits_and_bypasses_critical() {
    assert_err_chinese(
        CcThrottleScheduler::new(ThrottleConfig {
            window_duration_us: 0,
            ..ThrottleConfig::default()
        }),
        "时间窗口长度",
    );

    let cfg = ThrottleConfig {
        window_duration_us: 1_000,
        max_events_per_window_global: 2,
        max_events_per_window_per_channel: 2,
        max_bytes_per_sec: 100_000,
        min_spacing_ticks_same_lane: 0,
        coalesce_pending_same_lane: true,
        bypass_critical_events: true,
        drop_duplicate_emitted_values: true,
    };
    let mut sched = must_ok(CcThrottleScheduler::new(cfg));
    assert!(sched.estimate_wire_duration_us(300) > 0);
    assert!(sched.channel_utilization_ratio(50) > 0.0);

    let batch = vec![
        CcRawEvent {
            tick: 0,
            channel: 0,
            cc: 1,
            value: 10,
            source_node_id: None,
            priority: CcEventPriority::Continuous,
        },
        CcRawEvent {
            tick: 1,
            channel: 0,
            cc: 1,
            value: 20,
            source_node_id: None,
            priority: CcEventPriority::Continuous,
        },
        CcRawEvent {
            tick: 2,
            channel: 0,
            cc: 1,
            value: 30,
            source_node_id: None,
            priority: CcEventPriority::Continuous,
        },
        CcRawEvent {
            tick: 3,
            channel: 0,
            cc: 1,
            value: 40,
            source_node_id: None,
            priority: CcEventPriority::Continuous,
        },
        CcRawEvent {
            tick: 4,
            channel: 0,
            cc: 123,
            value: 0,
            source_node_id: None,
            priority: CcEventPriority::Critical,
        },
    ];

    let out = sched.process_batch(&batch);
    assert_eq!(out.emitted.len(), 3);
    assert_eq!(out.deferred.len(), 1);
    assert_eq!(out.deferred[0].value, 40);
    assert_eq!(out.stats.bypassed_critical_count, 1);
    assert_eq!(out.stats.coalesced_count, 1);
    assert_eq!(sched.pending_count(), 1);

    let flushed = sched.flush_deferred();
    assert_eq!(flushed.emitted.len(), 1);
    assert_eq!(flushed.emitted[0].value, 40);
    assert_eq!(sched.pending_count(), 0);

    sched.reset();
    assert_eq!(sched.stats().total_submitted, 0);
}

#[test]
fn end_to_end_pipeline_runs_cleanly() {
    let mut rack = CcLaneRack::new();
    let k1 = must_ok(CcLaneKey::new_14bit(0, 1));
    let mut lane1 = CcAutomationLane::new(k1);
    must_ok(lane1.insert_node(
        0,
        CcValue::zero(CcResolution::Bit14),
        CurveShape::ease_in_out_cubic(),
    ));
    must_ok(lane1.insert_node(
        1920,
        CcValue::max_value(CcResolution::Bit14),
        CurveShape::Linear,
    ));
    rack.add_lane(lane1);

    let report = must_ok(run_lane_pipeline(
        &mut rack,
        0,
        1920,
        &PipelineConfig::default(),
    ));
    assert!(report.raw_event_count > report.thinned_event_count);
    assert!(!report.chase_report.emitted_events.is_empty());
    assert!(!report.throttled_output.emitted.is_empty());
}
