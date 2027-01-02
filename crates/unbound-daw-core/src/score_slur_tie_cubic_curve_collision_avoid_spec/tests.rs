use super::*;

fn make_anchor(
    system_index: u32,
    measure_index: u32,
    note_id: u64,
    x_sp: f64,
    y_sp: f64,
    stem_direction: StemDirection,
) -> CurveEndpointAnchor {
    CurveEndpointAnchor {
        system_index,
        measure_index,
        staff_index: 0,
        voice_index: 1,
        note_id,
        x_sp,
        y_sp,
        notehead_radius_x_sp: 0.59,
        notehead_radius_y_sp: 0.50,
        stem_direction,
        has_dot: false,
        dot_clearance_sp: 0.0,
        barline_x_sp: None,
        post_clef_x_sp: None,
    }
}

fn make_request(
    id: u64,
    kind: CurveKind,
    policy: PlacementPolicy,
    start: CurveEndpointAnchor,
    end: CurveEndpointAnchor,
) -> CurveRequest {
    CurveRequest {
        id,
        kind,
        placement_policy: policy,
        start,
        end,
        chord_layer: 0,
        cross_system_allowed: true,
        preferred_arch_scale: 1.0,
        custom_min_height_sp: None,
        custom_max_height_sp: None,
    }
}

#[test]
fn cubic_bezier_math_and_exports_are_consistent() {
    let p0 = PointSp::new(0.0, 0.0);
    let p1 = PointSp::new(2.0, 2.0);
    let p2 = PointSp::new(6.0, 2.0);
    let p3 = PointSp::new(8.0, 0.0);
    let curve = match CubicBezierSp::new(p0, p1, p2, p3) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "意外错误: {}", err);
            return;
        }
    };

    let mid = curve.eval(0.5);
    assert!((mid.x - 4.0).abs() < 1e-9);
    assert!((mid.y - 1.5).abs() < 1e-9);

    let (left, right) = curve.split(0.5);
    assert!((left.p3.x - mid.x).abs() < 1e-9);
    assert!((right.p0.y - mid.y).abs() < 1e-9);
    assert!(curve.approx_length(32) > 8.0);
    assert!(curve.to_svg_path_d().starts_with("M 0.000 0.000 C "));
    assert!(curve.to_pdf_cubic_commands().ends_with(" c"));
}

#[test]
fn tie_defaults_opposite_stem_and_respects_dot_clearance() {
    let config = SlurTieLayoutConfig::default();
    let mut engine = match SlurTieLayoutEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {}", err);
            return;
        }
    };

    let mut start = make_anchor(0, 1, 10, 4.0, 0.0, StemDirection::Up);
    start.has_dot = true;
    start.dot_clearance_sp = 0.25;
    let end = make_anchor(0, 1, 11, 10.0, 0.0, StemDirection::Up);

    let req = make_request(
        1,
        CurveKind::Tie,
        PlacementPolicy::AutoOppositeStem,
        start,
        end,
    );
    assert!(engine.register_curve(req).is_ok());

    let snapshot = match engine.compute_layout() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "布局计算失败: {}", err);
            return;
        }
    };

    let seg = match snapshot.segments.get(&(1, 0)) {
        Some(s) => s,
        None => {
            assert!(false, "缺少目标弧线段");
            return;
        }
    };
    assert_eq!(seg.placement, CurvePlacement::Below);
    assert!(seg.bezier.p0.y < -0.75);
    assert!(seg.bezier.p3.y < -0.55);
    assert!(seg.is_collision_free());
    assert_eq!(snapshot.audit.compliance_score_bps, 10_000);
}

#[test]
fn iterative_lift_avoids_middle_accidental_obstacle() {
    let mut config = SlurTieLayoutConfig::default();
    config.allow_auto_flip_on_collision = false;
    config.avoid_staff_lines = false;
    config.max_lift_iterations = 6;
    config.lift_step_sp = 0.35;

    let mut engine = match SlurTieLayoutEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {}", err);
            return;
        }
    };

    let start = make_anchor(0, 1, 101, 0.0, 0.0, StemDirection::Down);
    let end = make_anchor(0, 1, 102, 12.0, 0.0, StemDirection::Down);
    let req = make_request(2, CurveKind::Slur, PlacementPolicy::ForceAbove, start, end);
    assert!(engine.register_curve(req).is_ok());

    let obs = ObstacleSp {
        id: 500,
        kind: ObstacleKind::Accidental,
        bounds: match RectSp::new(5.4, 0.8, 6.6, 2.1) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "障碍物包围盒无效: {}", err);
                return;
            }
        },
        priority: 120,
        system_index: 0,
        measure_index: 1,
        staff_index: 0,
        owner_note_id: None,
    };
    assert!(engine.register_obstacle(obs).is_ok());

    let snapshot = match engine.compute_layout() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "布局计算失败: {}", err);
            return;
        }
    };
    let seg = match snapshot.segments.get(&(2, 0)) {
        Some(s) => s,
        None => {
            assert!(false, "缺少目标弧线段");
            return;
        }
    };
    assert!(seg.lift_iterations_used >= 1);
    assert!(seg.is_collision_free());
    assert!(seg.bounds.max_y > 2.1);
}

#[test]
fn auto_flip_chooses_clear_opposite_side() {
    let mut config = SlurTieLayoutConfig::default();
    config.avoid_staff_lines = false;
    config.max_lift_iterations = 2;

    let mut engine = match SlurTieLayoutEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {}", err);
            return;
        }
    };

    let start = make_anchor(0, 1, 201, 0.0, 0.0, StemDirection::Down);
    let end = make_anchor(0, 1, 202, 10.0, 0.0, StemDirection::Down);
    let req = make_request(
        3,
        CurveKind::Tie,
        PlacementPolicy::AutoOppositeStem,
        start,
        end,
    );
    assert!(engine.register_curve(req).is_ok());

    let blocking = ObstacleSp {
        id: 600,
        kind: ObstacleKind::Beam,
        bounds: match RectSp::new(2.0, 0.5, 8.0, 3.0) {
            Ok(r) => r,
            Err(err) => {
                assert!(false, "障碍物包围盒无效: {}", err);
                return;
            }
        },
        priority: 100,
        system_index: 0,
        measure_index: 1,
        staff_index: 0,
        owner_note_id: None,
    };
    assert!(engine.register_obstacle(blocking).is_ok());

    let snapshot = match engine.compute_layout() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "布局计算失败: {}", err);
            return;
        }
    };
    let seg = match snapshot.segments.get(&(3, 0)) {
        Some(s) => s,
        None => {
            assert!(false, "缺少目标弧线段");
            return;
        }
    };
    assert_eq!(seg.placement, CurvePlacement::Below);
    assert!(seg.flipped_from_initial);
    assert!(seg.is_collision_free());
    assert_eq!(snapshot.audit.flipped_segments, 1);
}

#[test]
fn cross_system_break_splits_into_open_ended_segments() {
    let config = SlurTieLayoutConfig::default();
    let mut engine = match SlurTieLayoutEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {}", err);
            return;
        }
    };

    let mut start = make_anchor(0, 4, 301, 84.0, 1.0, StemDirection::Down);
    start.barline_x_sp = Some(92.0);
    let mut end = make_anchor(2, 6, 302, 16.0, 2.0, StemDirection::Down);
    end.post_clef_x_sp = Some(10.0);

    let req = make_request(
        4,
        CurveKind::PhrasingSlur,
        PlacementPolicy::ForceAbove,
        start,
        end,
    );
    assert!(engine.register_curve(req).is_ok());

    let snapshot = match engine.compute_layout() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "布局计算失败: {}", err);
            return;
        }
    };

    assert_eq!(snapshot.audit.cross_system_split_requests, 1);
    assert_eq!(snapshot.audit.total_segments, 3);

    let seg0 = match snapshot.segments.get(&(4, 0)) {
        Some(s) => s,
        None => {
            assert!(false, "缺少首段");
            return;
        }
    };
    let seg1 = match snapshot.segments.get(&(4, 1)) {
        Some(s) => s,
        None => {
            assert!(false, "缺少中段");
            return;
        }
    };
    let seg2 = match snapshot.segments.get(&(4, 2)) {
        Some(s) => s,
        None => {
            assert!(false, "缺少尾段");
            return;
        }
    };

    assert_eq!(seg0.role, SegmentRole::FirstOpenRight);
    assert!((seg0.bezier.p3.x - 92.6).abs() < 1e-6);
    assert_eq!(seg1.role, SegmentRole::MiddleSpan);
    assert_eq!(seg2.role, SegmentRole::LastOpenLeft);
    assert!((seg2.bezier.p0.x - 9.5).abs() < 1e-6);
}

#[test]
fn nested_slur_stacks_above_inner_tie_with_gap() {
    let config = SlurTieLayoutConfig::default();
    let mut engine = match SlurTieLayoutEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {}", err);
            return;
        }
    };

    let tie = make_request(
        10,
        CurveKind::Tie,
        PlacementPolicy::ForceAbove,
        make_anchor(0, 1, 1, 2.0, 0.0, StemDirection::Down),
        make_anchor(0, 1, 2, 8.0, 0.0, StemDirection::Down),
    );
    let slur = make_request(
        11,
        CurveKind::Slur,
        PlacementPolicy::ForceAbove,
        make_anchor(0, 1, 1, 1.0, 0.0, StemDirection::Down),
        make_anchor(0, 1, 3, 12.0, 0.0, StemDirection::Down),
    );
    assert!(engine.register_curve(tie).is_ok());
    assert!(engine.register_curve(slur).is_ok());

    let snapshot = match engine.compute_layout() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "布局计算失败: {}", err);
            return;
        }
    };
    let tie_seg = match snapshot.segments.get(&(10, 0)) {
        Some(s) => s,
        None => {
            assert!(false, "缺少延音线");
            return;
        }
    };
    let slur_seg = match snapshot.segments.get(&(11, 0)) {
        Some(s) => s,
        None => {
            assert!(false, "缺少连音线");
            return;
        }
    };
    assert!(slur_seg.bounds.max_y >= tie_seg.bounds.max_y + 0.30);
    assert!(slur_seg.nested_shift_sp > 0.0 || slur_seg.bounds.max_y > tie_seg.bounds.max_y + 0.35);
}

#[test]
fn validation_errors_are_simplified_chinese_and_diff_is_deterministic() {
    let config = SlurTieLayoutConfig::default();
    let mut engine = match SlurTieLayoutEngine::new(config) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {}", err);
            return;
        }
    };

    let mut bad_end = make_anchor(0, 1, 2, 10.0, 0.0, StemDirection::Up);
    bad_end.staff_index = 1;
    let bad_req = make_request(
        99,
        CurveKind::Tie,
        PlacementPolicy::AutoOppositeStem,
        make_anchor(0, 1, 1, 2.0, 0.0, StemDirection::Up),
        bad_end,
    );
    let err = match engine.register_curve(bad_req) {
        Ok(()) => {
            assert!(false, "应当拒绝跨谱表连接");
            return;
        }
        Err(e) => e,
    };
    assert!(err.message_zh().contains("跨谱表"));

    let good_req = make_request(
        1,
        CurveKind::Tie,
        PlacementPolicy::ForceAbove,
        make_anchor(0, 1, 1, 2.0, 0.0, StemDirection::Down),
        make_anchor(0, 1, 2, 8.0, 0.0, StemDirection::Down),
    );
    assert!(engine.register_curve(good_req).is_ok());

    let snap_a = match engine.compute_layout() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "快照 A 计算失败: {}", err);
            return;
        }
    };
    let snap_b = match engine.compute_layout() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "快照 B 计算失败: {}", err);
            return;
        }
    };
    assert_eq!(snap_a.audit.checksum_fnv1a64, snap_b.audit.checksum_fnv1a64);
    let diff = diff_layout_snapshots(&snap_a, &snap_b);
    assert!(diff.added_segments.is_empty());
    assert!(diff.removed_segments.is_empty());
    assert!(diff.modified_segments.is_empty());
}
