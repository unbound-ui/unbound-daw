use super::{
    AutomationCurve, ClampMode, CurveShape, EdgeFadeSpec, EnvelopePoint, EnvelopePointId, LoopMode,
    LoopTransform, OutsideEdgeBehavior, OverlayBlendMode, PoolBinding, PoolItemId,
    PoolItemTemplate, PoolLoopStretchEngine, PoolRegistry, SpecError, TrackAutomationLane,
    TrackLaneId, ValueTransform,
};

fn approx_eq(a: f64, b: f64, eps: f64) -> bool {
    (a - b).abs() <= eps
}

fn make_ramp_curve() -> Result<AutomationCurve, SpecError> {
    let p0 = EnvelopePoint::new(EnvelopePointId(1), 0.0, 0.0, CurveShape::Linear)?;
    let p1 = EnvelopePoint::new(EnvelopePointId(2), 1.0, 1.0, CurveShape::Hold)?;
    AutomationCurve::new(vec![p0, p1])
}

fn make_triangle_curve() -> Result<AutomationCurve, SpecError> {
    let p0 = EnvelopePoint::new(EnvelopePointId(1), 0.0, 0.0, CurveShape::Linear)?;
    let p1 = EnvelopePoint::new(EnvelopePointId(2), 0.5, 1.0, CurveShape::Linear)?;
    let p2 = EnvelopePoint::new(EnvelopePointId(3), 1.0, 0.0, CurveShape::Hold)?;
    AutomationCurve::new(vec![p0, p1, p2])
}

fn make_engine_with_ramp() -> Result<(PoolLoopStretchEngine, TrackLaneId, PoolItemId), SpecError> {
    let mut engine = PoolLoopStretchEngine::new();
    let lane_id = engine.create_lane("音量包络".to_string(), 0.2, 0.0, 1.0)?;
    let curve = make_ramp_curve()?;
    let pool_id = engine.create_pool_item("线性爬升".to_string(), 1.0, curve, 0.0, 1.0)?;
    Ok((engine, lane_id, pool_id))
}

#[test]
fn curve_shapes_interpolate_accurately() -> Result<(), String> {
    let linear = CurveShape::Linear;
    let fast = CurveShape::FastStart;
    let slow = CurveShape::SlowStart;
    let scurve = CurveShape::SCurve;
    let hold = CurveShape::Hold;
    let bez_pos = CurveShape::Bezier { tension: 0.5 };
    let bez_neg = CurveShape::Bezier { tension: -0.5 };

    bez_pos.validate().map_err(|e| e.to_string())?;
    bez_neg.validate().map_err(|e| e.to_string())?;

    assert!(approx_eq(linear.interpolate(0.0, 10.0, 0.5), 5.0, 1e-6));
    assert!(fast.interpolate(0.0, 10.0, 0.5) > 5.0);
    assert!(slow.interpolate(0.0, 10.0, 0.5) < 5.0);
    assert!(approx_eq(scurve.interpolate(0.0, 10.0, 0.5), 5.0, 1e-6));
    assert!(approx_eq(hold.interpolate(2.0, 8.0, 0.99), 2.0, 1e-6));
    assert!(approx_eq(hold.interpolate(2.0, 8.0, 1.0), 8.0, 1e-6));
    assert!(bez_pos.interpolate(0.0, 1.0, 0.5) < 0.5);
    assert!(bez_neg.interpolate(0.0, 1.0, 0.5) > 0.5);
    assert_eq!(linear.code(), "linear");
    assert_eq!(fast.code(), "fast_start");
    assert_eq!(slow.code(), "slow_start");
    assert_eq!(scurve.code(), "s_curve");
    assert_eq!(hold.code(), "hold");
    assert_eq!(bez_pos.code(), "bezier");

    let invalid = CurveShape::Bezier { tension: 2.0 };
    assert!(matches!(
        invalid.validate(),
        Err(SpecError::InvalidTension { .. })
    ));
    let nan_bez = CurveShape::Bezier { tension: f64::NAN };
    assert!(matches!(
        nan_bez.validate(),
        Err(SpecError::NonFiniteNumber { .. })
    ));
    Ok(())
}

#[test]
fn curve_construction_validation_and_ops() -> Result<(), String> {
    let p_a = EnvelopePoint::new(EnvelopePointId(10), 1.0, 0.8, CurveShape::Linear)
        .map_err(|e| e.to_string())?;
    let p_b = EnvelopePoint::new(EnvelopePointId(11), 0.0, 0.2, CurveShape::Linear)
        .map_err(|e| e.to_string())?;
    assert!(matches!(
        AutomationCurve::new(vec![p_a.clone(), p_b.clone()]),
        Err(SpecError::NonMonotonicCurve { .. })
    ));

    let mut curve = AutomationCurve::from_unsorted(vec![p_a, p_b]).map_err(|e| e.to_string())?;
    assert_eq!(curve.len(), 2);
    assert!(!curve.is_empty());
    assert!(approx_eq(curve.duration_sec(), 1.0, 1e-6));
    assert_eq!(curve.first_value(), Some(0.2));
    assert_eq!(curve.last_value(), Some(0.8));
    assert!(approx_eq(curve.evaluate(0.5, 0.0), 0.5, 1e-6));
    assert!(approx_eq(curve.evaluate(-1.0, 0.0), 0.2, 1e-6));
    assert!(approx_eq(curve.evaluate(5.0, 0.0), 0.8, 1e-6));

    let slope = curve
        .evaluate_slope(0.5, 0.05, 0.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(slope, 0.6, 1e-4));

    let mid = EnvelopePoint::new(EnvelopePointId(12), 0.5, 0.5, CurveShape::Linear)
        .map_err(|e| e.to_string())?;
    curve.upsert_point(mid).map_err(|e| e.to_string())?;
    assert_eq!(curve.len(), 3);

    let simplified = curve.simplify(0.01).map_err(|e| e.to_string())?;
    assert_eq!(simplified.len(), 2);

    let removed = curve.remove_point_by_id(EnvelopePointId(12));
    assert!(removed.is_some());
    assert_eq!(curve.len(), 2);

    let rev = curve.reverse_in_span(1.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(rev.evaluate(0.0, 0.0), 0.8, 1e-6));
    assert!(approx_eq(rev.evaluate(1.0, 0.0), 0.2, 1e-6));

    let shifted = curve.shift_time(2.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(shifted.duration_sec(), 3.0, 1e-6));
    assert!(curve.shift_time(-1.0).is_err());

    let scaled = curve.scale_time(2.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(scaled.duration_sec(), 2.0, 1e-6));

    let quant = scaled.quantize_times(0.5).map_err(|e| e.to_string())?;
    assert_eq!(quant.len(), 2);

    let sliced = scaled
        .slice_span(0.5, 1.5, 0.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(sliced.duration_sec(), 1.0, 1e-6));
    assert!(approx_eq(sliced.evaluate(0.0, 0.0), 0.35, 1e-6));
    assert!(approx_eq(sliced.evaluate(1.0, 0.0), 0.65, 1e-6));

    assert_eq!(curve.value_range(), Some((0.2, 0.8)));
    curve.clamp_values(0.3, 0.7).map_err(|e| e.to_string())?;
    assert_eq!(curve.value_range(), Some((0.3, 0.7)));

    let constant = AutomationCurve::constant(0.5, 4.0).map_err(|e| e.to_string())?;
    assert!(approx_eq(constant.evaluate(2.5, 0.0), 0.5, 1e-6));
    assert!(AutomationCurve::empty().is_empty());
    Ok(())
}

#[test]
fn pool_registry_and_shared_propagation() -> Result<(), String> {
    let (mut engine, lane_id, pool_id) = make_engine_with_ramp().map_err(|e| e.to_string())?;

    let loop_tr = LoopTransform::new(1.0).map_err(|e| e.to_string())?;
    let val_tr = ValueTransform::identity(0.0, 1.0).map_err(|e| e.to_string())?;

    let inst_a = engine
        .spawn_pooled_instance(
            lane_id,
            pool_id,
            "共享A".to_string(),
            0.0,
            2.0,
            loop_tr.clone(),
            val_tr.clone(),
            EdgeFadeSpec::default(),
            OverlayBlendMode::Replace,
            1.0,
            0,
        )
        .map_err(|e| e.to_string())?;

    let inst_b = engine
        .duplicate_instance_pooled(inst_a, lane_id, 4.0)
        .map_err(|e| e.to_string())?;

    let inst_c = engine
        .duplicate_instance_unpooled(inst_a, lane_id, 8.0)
        .map_err(|e| e.to_string())?;

    assert_eq!(engine.count_pool_references(pool_id), 2);
    assert!(matches!(
        engine.delete_pool_item(pool_id),
        Err(SpecError::PoolInUse { ref_count: 2, .. })
    ));

    let s_a_before = engine
        .evaluate_lane(lane_id, 0.5)
        .map_err(|e| e.to_string())?;
    let s_c_before = engine
        .evaluate_lane(lane_id, 8.5)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(s_a_before.final_value, 0.5, 1e-6));
    assert!(approx_eq(s_c_before.final_value, 0.5, 1e-6));

    let constant = AutomationCurve::constant(0.9, 1.0).map_err(|e| e.to_string())?;
    let rev = engine
        .update_pool_curve(pool_id, constant)
        .map_err(|e| e.to_string())?;
    assert_eq!(rev, 2);

    let s_a_after = engine
        .evaluate_lane(lane_id, 0.5)
        .map_err(|e| e.to_string())?;
    let s_b_after = engine
        .evaluate_lane(lane_id, 4.5)
        .map_err(|e| e.to_string())?;
    let s_c_after = engine
        .evaluate_lane(lane_id, 8.5)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(s_a_after.final_value, 0.9, 1e-6));
    assert!(approx_eq(s_b_after.final_value, 0.9, 1e-6));
    assert!(approx_eq(s_c_after.final_value, 0.5, 1e-6));

    if let Some(inst) = engine.find_instance(inst_c) {
        assert!(matches!(
            inst.binding,
            PoolBinding::Unpooled {
                detached_from: Some(pid),
                ..
            } if pid == pool_id
        ));
    }

    engine
        .repool_instance(inst_c, pool_id)
        .map_err(|e| e.to_string())?;
    assert_eq!(engine.count_pool_references(pool_id), 3);
    let s_c_repooled = engine
        .evaluate_lane(lane_id, 8.5)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(s_c_repooled.final_value, 0.9, 1e-6));

    let mut reg = PoolRegistry::new();
    let tpl = PoolItemTemplate::new(
        PoolItemId(99),
        "备用模板".to_string(),
        1.0,
        make_triangle_curve().map_err(|e| e.to_string())?,
        0.0,
        1.0,
    )
    .map_err(|e| e.to_string())?;
    let mut tpl_tagged = tpl.clone_with_new_id(PoolItemId(100), Some("滤波扫频".to_string()));
    tpl_tagged.add_tag("filter");
    tpl_tagged.set_metadata("author", "test");
    reg.insert(tpl).map_err(|e| e.to_string())?;
    reg.insert(tpl_tagged).map_err(|e| e.to_string())?;
    assert_eq!(reg.len(), 2);
    assert_eq!(reg.find_by_tag("filter"), vec![PoolItemId(100)]);
    let _ = inst_b;
    Ok(())
}

#[test]
fn loop_modes_phase_offset_and_playrate_stretch() -> Result<(), String> {
    let mut lt = LoopTransform::new(2.0).map_err(|e| e.to_string())?;
    lt.start_offset_sec = 0.5;
    lt.playrate = 2.0;

    assert!(approx_eq(lt.effective_cycle_duration_sec(), 1.0, 1e-6));
    assert!(approx_eq(
        lt.timeline_duration_for_cycles(3)
            .map_err(|e| e.to_string())?,
        3.0,
        1e-6
    ));
    assert!(lt.timeline_duration_for_cycles(0).is_err());

    let c0 = lt
        .map_timeline_to_source(0.0, 2.0)
        .map_err(|e| e.to_string())?;
    assert!(c0.is_some());
    if let Some(coord) = c0 {
        assert!(approx_eq(coord.source_time_sec, 0.5, 1e-6));
        assert_eq!(coord.iteration_index, 0);
    }

    let c1 = lt
        .map_timeline_to_source(1.0, 2.0)
        .map_err(|e| e.to_string())?;
    if let Some(coord) = c1 {
        assert!(approx_eq(coord.source_time_sec, 0.5, 1e-6));
        assert_eq!(coord.iteration_index, 1);
    }

    lt.loop_mode = LoopMode::PingPong;
    let pp_even = lt
        .map_timeline_to_source(0.25, 2.0)
        .map_err(|e| e.to_string())?;
    let pp_odd = lt
        .map_timeline_to_source(1.0, 2.0)
        .map_err(|e| e.to_string())?;
    if let (Some(e), Some(o)) = (pp_even, pp_odd) {
        assert!(!e.is_reversed_pass);
        assert!(o.is_reversed_pass);
        assert!(approx_eq(e.source_time_sec, 1.0, 1e-6));
        assert!(approx_eq(o.source_time_sec, 1.5, 1e-6));
    }

    lt.loop_mode = LoopMode::Off;
    assert!(
        lt.map_timeline_to_source(5.0, 2.0)
            .map_err(|e| e.to_string())?
            .is_none()
    );

    lt.loop_mode = LoopMode::SilenceOutside;
    assert!(
        lt.map_timeline_to_source(5.0, 2.0)
            .map_err(|e| e.to_string())?
            .is_none()
    );

    lt.loop_mode = LoopMode::FreezeLast;
    let fl = lt
        .map_timeline_to_source(5.0, 2.0)
        .map_err(|e| e.to_string())?;
    if let Some(coord) = fl {
        assert!(approx_eq(coord.source_time_sec, 2.0, 1e-6));
    }

    let mut swung = LoopTransform::new(1.0).map_err(|e| e.to_string())?;
    swung.swing_ratio = 0.7;
    assert!(approx_eq(swung.warped_phase(0.7), 0.5, 1e-6));
    assert_eq!(swung.loop_mode.code(), "repeat");

    let boundaries = lt.loop_boundary_times_in_instance(4.0);
    assert!(!boundaries.is_empty());
    Ok(())
}

#[test]
fn value_transform_baseline_amplitude_and_clamp_modes() -> Result<(), String> {
    let mut vt = ValueTransform {
        baseline_offset: 0.1,
        amplitude_scale: 2.0,
        pivot: 0.5,
        invert: false,
        clamp_mode: ClampMode::HardClamp,
        output_min: 0.0,
        output_max: 1.0,
    };
    assert!(!vt.is_identity());
    let (v_hi, c_hi) = vt.apply(0.9).map_err(|e| e.to_string())?;
    assert!(approx_eq(v_hi, 1.0, 1e-6));
    assert!(c_hi);

    vt.invert = true;
    vt.baseline_offset = 0.0;
    vt.amplitude_scale = 1.0;
    let (v_inv, c_inv) = vt.apply(0.8).map_err(|e| e.to_string())?;
    assert!(approx_eq(v_inv, 0.2, 1e-6));
    assert!(!c_inv);

    let (soft_v, soft_c) = ClampMode::SoftClip { knee: 0.2 }.apply(1.2, 0.0, 1.0);
    assert!(soft_c);
    assert!(soft_v > 0.8 && soft_v < 1.0);

    let (fold_v, fold_c) = ClampMode::Fold.apply(1.3, 0.0, 1.0);
    assert!(fold_c);
    assert!(approx_eq(fold_v, 0.7, 1e-6));

    let (wrap_v, wrap_c) = ClampMode::Wrap.apply(1.3, 0.0, 1.0);
    assert!(wrap_c);
    assert!(approx_eq(wrap_v, 0.3, 1e-6));

    assert!(ClampMode::SoftClip { knee: -0.1 }.validate().is_err());
    Ok(())
}

#[test]
fn overlay_blend_modes_fade_and_edge_behavior() -> Result<(), String> {
    assert!(approx_eq(
        OverlayBlendMode::Replace.apply(0.2, 0.8, 1.0),
        0.8,
        1e-6
    ));
    assert!(approx_eq(
        OverlayBlendMode::Add.apply(0.2, 0.5, 1.0),
        0.7,
        1e-6
    ));
    assert!(approx_eq(
        OverlayBlendMode::Subtract.apply(0.8, 0.3, 1.0),
        0.5,
        1e-6
    ));
    assert!(approx_eq(
        OverlayBlendMode::Multiply.apply(0.5, 0.4, 1.0),
        0.2,
        1e-6
    ));
    assert!(approx_eq(
        OverlayBlendMode::Max.apply(0.3, 0.7, 1.0),
        0.7,
        1e-6
    ));
    assert!(approx_eq(
        OverlayBlendMode::Min.apply(0.3, 0.7, 1.0),
        0.3,
        1e-6
    ));
    assert!(approx_eq(
        OverlayBlendMode::WeightedBlend.apply(0.0, 1.0, 0.25),
        0.25,
        1e-6
    ));

    let (mut engine, lane_id, pool_id) = make_engine_with_ramp().map_err(|e| e.to_string())?;
    let fade = EdgeFadeSpec {
        fade_in_sec: 0.5,
        fade_out_sec: 0.5,
        fade_in_shape: CurveShape::Linear,
        fade_out_shape: CurveShape::Linear,
    };
    let inst_id = engine
        .spawn_pooled_instance(
            lane_id,
            pool_id,
            "叠加淡入淡出".to_string(),
            1.0,
            2.0,
            LoopTransform::new(1.0).map_err(|e| e.to_string())?,
            ValueTransform::identity(0.0, 1.0).map_err(|e| e.to_string())?,
            fade,
            OverlayBlendMode::Add,
            1.0,
            1,
        )
        .map_err(|e| e.to_string())?;

    let s_mid_in = engine
        .evaluate_lane(lane_id, 1.25)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(s_mid_in.final_value, 0.2 + 0.25 * 0.5, 1e-6));

    if let Some(inst) = engine.find_instance_mut(inst_id) {
        inst.edge_behavior = OutsideEdgeBehavior::HoldLast;
    }
    let s_after = engine
        .evaluate_lane(lane_id, 5.0)
        .map_err(|e| e.to_string())?;
    assert!(approx_eq(s_after.final_value, 1.0, 1e-6));
    assert!(s_after.was_clamped);
    Ok(())
}

#[test]
fn split_trim_stretch_and_lock_guards() -> Result<(), String> {
    let (mut engine, lane_id, pool_id) = make_engine_with_ramp().map_err(|e| e.to_string())?;
    let inst_id = engine
        .spawn_pooled_instance(
            lane_id,
            pool_id,
            "可拆分片段".to_string(),
            0.0,
            4.0,
            LoopTransform::new(1.0).map_err(|e| e.to_string())?,
            ValueTransform::identity(0.0, 1.0).map_err(|e| e.to_string())?,
            EdgeFadeSpec::default(),
            OverlayBlendMode::Replace,
            1.0,
            0,
        )
        .map_err(|e| e.to_string())?;

    let (left_id, right_id) = engine
        .split_instance_at(inst_id, 1.25)
        .map_err(|e| e.to_string())?;
    let s_left = engine
        .evaluate_lane(lane_id, 1.24)
        .map_err(|e| e.to_string())?;
    let s_right = engine
        .evaluate_lane(lane_id, 1.26)
        .map_err(|e| e.to_string())?;
    assert!((s_right.final_value - s_left.final_value).abs() < 0.05);

    if let Some(right) = engine.find_instance_mut(right_id) {
        right.stretch_to_length(5.5).map_err(|e| e.to_string())?;
        assert!(approx_eq(right.length_sec, 5.5, 1e-6));
        assert!(approx_eq(right.loop_transform.playrate, 0.5, 1e-6));
        right.trim_left(0.5).map_err(|e| e.to_string())?;
        right.trim_right(0.5).map_err(|e| e.to_string())?;
        right
            .set_playrate_keep_content(1.0)
            .map_err(|e| e.to_string())?;
        right.locked = true;
        assert!(matches!(
            right.trim_right(0.1),
            Err(SpecError::InstanceLocked { .. })
        ));
    }

    assert!(engine.split_instance_at(left_id, 10.0).is_err());
    Ok(())
}

#[test]
fn overlap_detection_baking_stats_snapshot_and_invariants() -> Result<(), String> {
    let (mut engine, lane_id, pool_id) = make_engine_with_ramp().map_err(|e| e.to_string())?;
    let base = make_triangle_curve().map_err(|e| e.to_string())?;
    engine
        .set_lane_base_curve(lane_id, base)
        .map_err(|e| e.to_string())?;

    let id_a = engine
        .spawn_pooled_instance(
            lane_id,
            pool_id,
            "片段甲".to_string(),
            0.0,
            2.0,
            LoopTransform::new(1.0).map_err(|e| e.to_string())?,
            ValueTransform::identity(0.0, 1.0).map_err(|e| e.to_string())?,
            EdgeFadeSpec::default(),
            OverlayBlendMode::Replace,
            1.0,
            0,
        )
        .map_err(|e| e.to_string())?;

    let id_b = engine
        .spawn_pooled_instance(
            lane_id,
            pool_id,
            "片段乙".to_string(),
            1.0,
            2.0,
            LoopTransform::new(1.0).map_err(|e| e.to_string())?,
            ValueTransform::identity(0.0, 1.0).map_err(|e| e.to_string())?,
            EdgeFadeSpec::default(),
            OverlayBlendMode::Add,
            0.5,
            1,
        )
        .map_err(|e| e.to_string())?;

    let updated = engine
        .batch_shift_baseline(&[id_a, id_b], 0.05)
        .map_err(|e| e.to_string())?;
    assert_eq!(updated, 2);

    let lane = engine
        .lanes
        .get(&lane_id)
        .ok_or_else(|| "缺少轨道".to_string())?;
    let overlaps = lane.detect_overlaps();
    assert_eq!(overlaps.len(), 1);
    assert!(approx_eq(overlaps[0].overlap_duration_sec, 1.0, 1e-6));

    let bps = lane
        .collect_breakpoints(0.0, 3.0)
        .map_err(|e| e.to_string())?;
    assert!(bps.len() >= 4);

    let samples = lane
        .sample_uniform(0.0, 3.0, 0.25, &engine.registry)
        .map_err(|e| e.to_string())?;
    let stats = TrackAutomationLane::compute_statistics(&samples).map_err(|e| e.to_string())?;
    assert_eq!(stats.sample_count, samples.len());
    assert!(stats.max_value >= stats.min_value);
    assert!(stats.rms_value >= 0.0);

    let baked = lane
        .bake_to_curve(0.0, 3.0, 0.25, 0.01, &engine.registry)
        .map_err(|e| e.to_string())?;
    assert!(!baked.is_empty());

    let orphan_id = engine
        .create_pool_item(
            "孤立模板".to_string(),
            1.0,
            make_ramp_curve().map_err(|e| e.to_string())?,
            0.0,
            1.0,
        )
        .map_err(|e| e.to_string())?;
    let summary = engine.summary();
    assert_eq!(summary.orphan_pool_count, 1);
    assert_eq!(summary.overlap_conflict_count, 1);
    let removed_orphans = engine.cleanup_orphan_pools();
    assert_eq!(removed_orphans, vec![orphan_id]);

    assert!(engine.verify_invariants().is_empty());
    let snap = engine.export_snapshot_text();
    let line_count =
        PoolLoopStretchEngine::validate_snapshot_header(&snap).map_err(|e| e.to_string())?;
    assert!(line_count >= 5);
    assert!(PoolLoopStretchEngine::validate_snapshot_header("BAD_HEADER").is_err());

    let err_msg = SpecError::PoolInUse {
        pool_id: 7,
        ref_count: 3,
    }
    .to_string();
    assert!(err_msg.contains("共享实例引用"));
    assert!(!engine.audit_log().is_empty());
    Ok(())
}
