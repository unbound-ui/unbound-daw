use super::*;

fn default_tick_config() -> ChunkIndexConfig {
    ChunkIndexConfig {
        time_unit: TimeUnit::Tick,
        chunk_span: 1920,
        default_value: 0.5,
        min_value: 0.0,
        max_value: 1.0,
        max_tension_milli: 1000,
        epsilon_value: 1e-4,
    }
}

fn default_sample_config() -> ChunkIndexConfig {
    ChunkIndexConfig {
        time_unit: TimeUnit::Sample,
        chunk_span: 48000,
        default_value: 0.0,
        min_value: -24.0,
        max_value: 12.0,
        max_tension_milli: 1000,
        epsilon_value: 1e-3,
    }
}

fn assert_close(actual: f64, target: f64, tol: f64) {
    assert!(
        (actual - target).abs() <= tol,
        "数值偏差超限：实际 {}，目标 {}，容差 {}",
        actual,
        target,
        tol
    );
}

#[test]
fn test_config_validation_and_time_range_errors() {
    let mut bad_span = default_tick_config();
    bad_span.chunk_span = 0;
    let err = AutomationLane::new(PluginParamKey::new(1, 0, 1), bad_span);
    assert!(matches!(err, Err(AutomationIndexError::InvalidConfig(_))));
    if let Err(e) = err {
        assert!(e.to_string().contains("稀疏分块时间跨度"));
    }

    let mut bad_bounds = default_tick_config();
    bad_bounds.min_value = 1.0;
    bad_bounds.max_value = 1.0;
    assert!(matches!(
        AutomationLane::new(PluginParamKey::new(1, 0, 2), bad_bounds),
        Err(AutomationIndexError::InvalidConfig(_))
    ));

    let mut bad_default = default_tick_config();
    bad_default.default_value = 1.5;
    assert!(matches!(
        AutomationLane::new(PluginParamKey::new(1, 0, 3), bad_default),
        Err(AutomationIndexError::InvalidConfig(_))
    ));

    let mut bad_tension = default_tick_config();
    bad_tension.max_tension_milli = 0;
    assert!(matches!(
        AutomationLane::new(PluginParamKey::new(1, 0, 4), bad_tension),
        Err(AutomationIndexError::InvalidConfig(_))
    ));

    let mut bad_eps = default_tick_config();
    bad_eps.epsilon_value = -0.1;
    assert!(matches!(
        AutomationLane::new(PluginParamKey::new(1, 0, 5), bad_eps),
        Err(AutomationIndexError::InvalidConfig(_))
    ));

    let range_err = TimeRange::new(500, 100);
    assert!(matches!(
        range_err,
        Err(AutomationIndexError::InvalidTimeRange {
            start: 500,
            end: 100
        })
    ));
    if let Err(e) = range_err {
        assert!(e.to_string().contains("无效时间区间"));
    }

    let valid_range = TimeRange::new(100, 500);
    assert!(valid_range.is_ok());
    if let Ok(r) = valid_range {
        assert_eq!(r.span(), 400);
    }
}

#[test]
fn test_envelope_curves_step_linear_and_exponential() {
    let step_seg = EnvelopeSegment {
        start_time: 0,
        end_time: 1000,
        start_value: 0.2,
        end_value: 0.8,
        curve: CurveKind::Step,
    };
    assert_close(step_seg.evaluate(0), 0.2, 1e-9);
    assert_close(step_seg.evaluate(999), 0.2, 1e-9);
    assert_close(step_seg.evaluate(1000), 0.8, 1e-9);

    let lin_seg = EnvelopeSegment {
        start_time: 100,
        end_time: 300,
        start_value: 0.0,
        end_value: 1.0,
        curve: CurveKind::Linear,
    };
    assert_close(lin_seg.evaluate(50), 0.0, 1e-9);
    assert_close(lin_seg.evaluate(200), 0.5, 1e-9);
    assert_close(lin_seg.evaluate(350), 1.0, 1e-9);

    let exp_pos = EnvelopeSegment {
        start_time: 0,
        end_time: 1000,
        start_value: 0.0,
        end_value: 1.0,
        curve: CurveKind::Exponential { tension_milli: 400 },
    };
    let mid_pos = exp_pos.evaluate(500);
    assert!(mid_pos > 0.0 && mid_pos < 0.5);

    let exp_neg = EnvelopeSegment {
        start_time: 0,
        end_time: 1000,
        start_value: 0.0,
        end_value: 1.0,
        curve: CurveKind::Exponential {
            tension_milli: -400,
        },
    };
    let mid_neg = exp_neg.evaluate(500);
    assert!(mid_neg > 0.5 && mid_neg < 1.0);
    assert_close(mid_pos + mid_neg, 1.0, 1e-9);

    let exp_zero = EnvelopeSegment {
        start_time: 0,
        end_time: 1000,
        start_value: 0.0,
        end_value: 1.0,
        curve: CurveKind::Exponential { tension_milli: 0 },
    };
    assert_close(exp_zero.evaluate(500), 0.5, 1e-9);
}

#[test]
fn test_sparse_chunk_binary_search_and_empty_gap_evaluation() {
    let key = PluginParamKey::new(1, 2, 7);
    let lane_res = AutomationLane::new(key, default_tick_config());
    assert!(lane_res.is_ok());
    let Ok(mut lane) = lane_res else {
        return;
    };

    assert_eq!(lane.key(), key);
    assert_eq!(lane.config().time_unit, TimeUnit::Tick);
    assert_eq!(lane.revision(), 0);
    assert_eq!(lane.index_revision(), 0);
    assert!(lane.is_synced());

    let empty_eval = lane.evaluate_at(100);
    assert!(empty_eval.is_ok());
    if let Ok(res) = empty_eval {
        assert_close(res.value, 0.5, 1e-9);
        assert_eq!(res.boundary_kind, SegmentBoundaryKind::DefaultFallback);
        assert_eq!(res.source_chunk_id, None);
    }

    let pts = vec![
        AutomationPoint::new(100, 0.1, CurveKind::Linear),
        AutomationPoint::new(1000, 0.5, CurveKind::Linear),
        AutomationPoint::new(19200, 0.9, CurveKind::Step),
        AutomationPoint::new(20000, 0.2, CurveKind::Linear),
    ];
    assert!(lane.upsert_points(&pts).is_ok());

    let stale_err = lane.evaluate_at(500);
    assert!(matches!(
        stale_err,
        Err(AutomationIndexError::IndexOutOfSync { .. })
    ));
    if let Err(e) = stale_err {
        assert!(e.to_string().contains("稀疏索引尚未同步"));
    }

    let rebuild_audit = lane.rebuild_dirty_chunks(false);
    assert_eq!(rebuild_audit.strategy, RebuildStrategy::FullRebuild);
    assert_eq!(rebuild_audit.rebuilt_chunk_count, 2);
    assert_eq!(lane.chunk_directory().len(), 2);
    assert_eq!(lane.chunk_directory()[0].chunk_id, 0);
    assert_eq!(lane.chunk_directory()[1].chunk_id, 10);
    assert_eq!(lane.chunk_directory()[1].carry_in_point_index, Some(1));

    let noop_audit = lane.rebuild_dirty_chunks(false);
    assert_eq!(noop_audit.strategy, RebuildStrategy::NoOp);

    if let Ok(before) = lane.evaluate_at(10) {
        assert_close(before.value, 0.1, 1e-9);
        assert_eq!(before.boundary_kind, SegmentBoundaryKind::BeforeFirstPoint);
    } else {
        assert!(false);
    }

    if let Ok(exact) = lane.evaluate_at(1000) {
        assert_close(exact.value, 0.5, 1e-9);
        assert_eq!(exact.boundary_kind, SegmentBoundaryKind::ExactPoint);
        assert_eq!(exact.source_chunk_id, Some(0));
    } else {
        assert!(false);
    }

    if let Ok(gap_mid) = lane.evaluate_at(10100) {
        assert_close(gap_mid.value, 0.7, 1e-9);
        assert_eq!(
            gap_mid.boundary_kind,
            SegmentBoundaryKind::InterpolatedSegment
        );
        assert_eq!(gap_mid.source_chunk_id, Some(0));
        assert!(gap_mid.binary_search_steps <= 3);
    } else {
        assert!(false);
    }

    if let Ok(in_chunk_step) = lane.evaluate_at(19600) {
        assert_close(in_chunk_step.value, 0.9, 1e-9);
        assert_eq!(
            in_chunk_step.boundary_kind,
            SegmentBoundaryKind::InterpolatedSegment
        );
    } else {
        assert!(false);
    }

    if let Ok(after) = lane.evaluate_at(50000) {
        assert_close(after.value, 0.2, 1e-9);
        assert_eq!(after.boundary_kind, SegmentBoundaryKind::AfterLastPoint);
    } else {
        assert!(false);
    }

    let batch = lane.evaluate_batch(&[10, 550, 10100, 20000, 50000]);
    assert!(batch.is_ok());
    if let Ok(vals) = batch {
        assert_eq!(vals.len(), 5);
        assert_close(vals[1].value, 0.3, 1e-9);
    }

    let health = lane.audit_health();
    assert!(health.is_healthy);
    assert!(health.is_synced);
    assert_eq!(health.active_chunk_count, 2);
    assert!(health.sparse_density_ratio < 0.25);
}

#[test]
fn test_range_query_and_logarithmic_search_bound() {
    let key = PluginParamKey::new(2, 0, 10);
    let Ok(mut lane) = AutomationLane::new(key, default_sample_config()) else {
        assert!(false);
        return;
    };

    let mut batch = Vec::new();
    for i in 0..1024u64 {
        let time = i * 48000 + 1200;
        let val = -12.0 + ((i % 24) as f64);
        batch.push(AutomationPoint::new(time, val, CurveKind::Linear));
    }
    assert!(lane.upsert_points(&batch).is_ok());
    lane.rebuild_dirty_chunks(true);
    assert_eq!(lane.chunk_directory().len(), 1024);

    let probe = lane.evaluate_at(512 * 48000 + 1200);
    assert!(probe.is_ok());
    if let Ok(res) = probe {
        assert_eq!(res.boundary_kind, SegmentBoundaryKind::ExactPoint);
        assert!(res.binary_search_steps <= 14);
    }

    let Ok(q_range) = TimeRange::new(10 * 48000, 13 * 48000) else {
        assert!(false);
        return;
    };
    let report = lane.query_range(q_range);
    assert!(report.is_ok());
    if let Ok(rep) = report {
        assert_eq!(rep.points_in_range.len(), 3);
        assert_eq!(rep.touched_chunk_ids, vec![10, 11, 12]);
        assert!(rep.active_segments.len() >= 3);
        assert!(rep.binary_search_steps <= 26);
    }
}

#[test]
fn test_record_pass_touch_latch_write_pruning_and_incremental_rebuild() {
    let key = PluginParamKey::new(3, 1, 4);
    let Ok(mut lane) = AutomationLane::new(key, default_tick_config()) else {
        assert!(false);
        return;
    };

    let mut initial = Vec::new();
    for i in 0..10u64 {
        initial.push(AutomationPoint::new(i * 1920 + 100, 0.2, CurveKind::Linear));
    }
    assert!(lane.upsert_points(&initial).is_ok());
    lane.rebuild_dirty_chunks(true);
    assert_eq!(lane.chunk_directory().len(), 10);

    let touch_req = RecordPassRequest {
        mode: RecordWriteMode::Touch,
        time_unit: TimeUnit::Tick,
        window_start: 2 * 1920,
        window_end: 3 * 1920 + 500,
        latch_end: None,
        samples: vec![
            AutomationPoint::new(2 * 1920 + 100, 0.4, CurveKind::Linear),
            AutomationPoint::new(2 * 1920 + 600, 0.5, CurveKind::Linear),
            AutomationPoint::new(2 * 1920 + 1100, 0.6, CurveKind::Linear),
            AutomationPoint::new(3 * 1920 + 400, 0.8, CurveKind::Linear),
        ],
        prune_redundant: true,
    };
    let touch_res = lane.apply_record_pass(&touch_req);
    assert!(touch_res.is_ok());
    if let Ok(audit) = touch_res {
        assert_eq!(audit.mode, RecordWriteMode::Touch);
        assert_eq!(audit.removed_point_count, 2);
        assert_eq!(audit.pruned_redundant_count, 1);
        assert!(audit.return_anchor_restored);
        assert!(!audit.marked_dirty_chunks.is_empty());
    }

    assert!(!lane.dirty_chunks().is_empty());
    assert!(!lane.dirty_ranges().is_empty());

    let inc_audit = lane.rebuild_dirty_chunks(false);
    assert_eq!(inc_audit.strategy, RebuildStrategy::IncrementalDirtyChunks);
    assert!(inc_audit.rebuilt_chunk_count >= 2);
    assert!(inc_audit.scanned_point_count < lane.points().len());
    assert!(lane.audit_health().is_healthy);

    if let Ok(anchor_eval) = lane.evaluate_at(3 * 1920 + 501) {
        assert_close(anchor_eval.value, 0.2, 1e-4);
    } else {
        assert!(false);
    }

    let latch_req = RecordPassRequest {
        mode: RecordWriteMode::Latch,
        time_unit: TimeUnit::Tick,
        window_start: 5 * 1920,
        window_end: 5 * 1920 + 500,
        latch_end: Some(6 * 1920 + 500),
        samples: vec![
            AutomationPoint::new(5 * 1920 + 100, 0.75, CurveKind::Linear),
            AutomationPoint::new(5 * 1920 + 400, 0.9, CurveKind::Linear),
        ],
        prune_redundant: false,
    };
    let latch_res = lane.apply_record_pass(&latch_req);
    assert!(latch_res.is_ok());
    if let Ok(audit) = latch_res {
        assert_eq!(audit.mode, RecordWriteMode::Latch);
        assert_eq!(audit.effective_range.end, 6 * 1920 + 500);
        assert!(audit.return_anchor_restored);
    }
    let inc2 = lane.rebuild_dirty_chunks(false);
    assert_eq!(inc2.strategy, RebuildStrategy::IncrementalDirtyChunks);
    assert!(lane.audit_health().is_healthy);
    if let Ok(latched) = lane.evaluate_at(6 * 1920 + 500) {
        assert_close(latched.value, 0.9, 1e-6);
    } else {
        assert!(false);
    }

    let write_req = RecordPassRequest {
        mode: RecordWriteMode::Write,
        time_unit: TimeUnit::Tick,
        window_start: 7 * 1920,
        window_end: 8 * 1920 + 500,
        latch_end: None,
        samples: vec![AutomationPoint::new(7 * 1920 + 200, 0.35, CurveKind::Step)],
        prune_redundant: true,
    };
    let write_res = lane.apply_record_pass(&write_req);
    assert!(write_res.is_ok());
    if let Ok(audit) = write_res {
        assert_eq!(audit.mode, RecordWriteMode::Write);
        assert!(!audit.return_anchor_restored);
        assert_eq!(audit.removed_point_count, 2);
    }
    let inc3 = lane.rebuild_dirty_chunks(false);
    assert_eq!(inc3.strategy, RebuildStrategy::IncrementalDirtyChunks);
    assert_eq!(inc3.removed_chunk_count, 1);
    assert!(lane.audit_health().is_healthy);
}

#[test]
fn test_error_paths_and_remove_range() {
    let key = PluginParamKey::new(4, 0, 1);
    let Ok(mut lane) = AutomationLane::new(key, default_tick_config()) else {
        assert!(false);
        return;
    };

    let bad_val = lane.upsert_point(AutomationPoint::new(100, 2.5, CurveKind::Linear));
    assert!(matches!(
        bad_val,
        Err(AutomationIndexError::InvalidPointValue { .. })
    ));

    let bad_curve = lane.upsert_point(AutomationPoint::new(
        100,
        0.5,
        CurveKind::Exponential {
            tension_milli: 1500,
        },
    ));
    assert!(matches!(
        bad_curve,
        Err(AutomationIndexError::InvalidCurveTension { .. })
    ));

    let bad_order = lane.upsert_points(&[
        AutomationPoint::new(500, 0.5, CurveKind::Linear),
        AutomationPoint::new(100, 0.6, CurveKind::Linear),
    ]);
    assert!(matches!(
        bad_order,
        Err(AutomationIndexError::NonMonotonicInput { .. })
    ));

    let wrong_unit = lane.apply_record_pass(&RecordPassRequest {
        mode: RecordWriteMode::Write,
        time_unit: TimeUnit::Sample,
        window_start: 0,
        window_end: 100,
        latch_end: None,
        samples: vec![AutomationPoint::new(50, 0.5, CurveKind::Linear)],
        prune_redundant: false,
    });
    assert!(matches!(
        wrong_unit,
        Err(AutomationIndexError::TimeUnitMismatch { .. })
    ));

    let empty_samples = lane.apply_record_pass(&RecordPassRequest {
        mode: RecordWriteMode::Write,
        time_unit: TimeUnit::Tick,
        window_start: 0,
        window_end: 100,
        latch_end: None,
        samples: Vec::new(),
        prune_redundant: false,
    });
    assert!(matches!(
        empty_samples,
        Err(AutomationIndexError::EmptyRecordSamples)
    ));

    let outside = lane.apply_record_pass(&RecordPassRequest {
        mode: RecordWriteMode::Write,
        time_unit: TimeUnit::Tick,
        window_start: 100,
        window_end: 200,
        latch_end: None,
        samples: vec![AutomationPoint::new(250, 0.5, CurveKind::Linear)],
        prune_redundant: false,
    });
    assert!(matches!(
        outside,
        Err(AutomationIndexError::SampleOutsideWindow { .. })
    ));

    assert!(
        lane.upsert_point(AutomationPoint::new(100, 0.3, CurveKind::Linear))
            .is_ok()
    );
    assert!(
        lane.upsert_point(AutomationPoint::new(200, 0.7, CurveKind::Linear))
            .is_ok()
    );
    if let Ok(r) = TimeRange::new(100, 150) {
        let removed = lane.remove_range(r);
        assert_eq!(removed, Ok(1));
    }
    lane.rebuild_dirty_chunks(false);
    assert!(lane.audit_health().is_healthy);
}

#[test]
fn test_multi_plugin_index_management_and_global_audit() {
    let mut index = MultiPluginAutomationIndex::new();
    let k1 = PluginParamKey::new(1, 0, 10);
    let k2 = PluginParamKey::new(1, 0, 20);
    let k3 = PluginParamKey::new(2, 1, 5);

    assert!(index.register_lane(k1, default_tick_config()).is_ok());
    assert!(index.register_lane(k2, default_tick_config()).is_ok());
    assert!(index.register_lane(k3, default_sample_config()).is_ok());
    assert!(matches!(
        index.register_lane(k1, default_tick_config()),
        Err(AutomationIndexError::LaneAlreadyExists(_))
    ));

    assert_eq!(index.lane_keys().len(), 3);
    assert_eq!(index.keys_for_plugin(1, 0), vec![k1, k2]);

    if let Ok(l1) = index.lane_mut(k1) {
        assert!(
            l1.upsert_point(AutomationPoint::new(0, 0.0, CurveKind::Linear))
                .is_ok()
        );
        assert!(
            l1.upsert_point(AutomationPoint::new(1000, 1.0, CurveKind::Linear))
                .is_ok()
        );
    } else {
        assert!(false);
    }
    if let Ok(l2) = index.lane_mut(k2) {
        assert!(
            l2.upsert_point(AutomationPoint::new(0, 0.8, CurveKind::Step))
                .is_ok()
        );
    } else {
        assert!(false);
    }

    let pre_audit = index.audit_all();
    assert_eq!(pre_audit.total_lanes, 3);
    assert_eq!(pre_audit.dirty_lanes, 2);

    let rebuilds = index.rebuild_all_dirty_lanes(false);
    assert_eq!(rebuilds.len(), 2);

    let snap = index.evaluate_plugin_snapshot(1, 0, 500);
    assert!(snap.is_ok());
    if let Ok(map) = snap {
        assert_eq!(map.len(), 2);
        if let Some(v10) = map.get(&10) {
            assert_close(v10.value, 0.5, 1e-9);
        } else {
            assert!(false);
        }
        if let Some(v20) = map.get(&20) {
            assert_close(v20.value, 0.8, 1e-9);
        } else {
            assert!(false);
        }
    }

    let post_audit = index.audit_all();
    assert_eq!(post_audit.healthy_lanes, 3);
    assert_eq!(post_audit.dirty_lanes, 0);
    assert_eq!(post_audit.total_points, 3);

    assert!(index.lane(k3).is_ok());
    assert!(index.remove_lane(k3).is_ok());
    assert!(matches!(
        index.lane(k3),
        Err(AutomationIndexError::LaneNotFound(_))
    ));
}
