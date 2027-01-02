use std::collections::BTreeMap;

use super::{
    Aabb, ChordTiePair, CurveKind, CurvePlacement, EndpointAnchor, ObstacleKind,
    PlacementPreference, Point2D, ScoreObstacle, SegmentRole, SlurTieLayoutConfig, SlurTieRequest,
    SlurTieSpecError, StemDirection, SystemBreakBounds, ThicknessProfile, VoiceLayer,
    layout_chord_ties, layout_slur_or_tie, resolve_curve_placement,
};

fn make_anchor(
    x: f64,
    y: f64,
    stem_direction: StemDirection,
    staff_line_offset: f64,
    pitch_step: i32,
    system_index: usize,
) -> EndpointAnchor {
    EndpointAnchor {
        position: Point2D::new(x, y),
        stem_direction,
        staff_line_offset,
        pitch_step,
        system_index,
    }
}

#[test]
fn test_normal_slur_and_tie_bezier_generation_and_contour() {
    let req = SlurTieRequest {
        kind: CurveKind::Slur,
        start: make_anchor(2.0, 1.0, StemDirection::Down, 1.0, 64, 0),
        end: make_anchor(12.0, 1.5, StemDirection::Down, 1.5, 67, 0),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::Auto,
        obstacles: Vec::new(),
        system_bounds: BTreeMap::new(),
        config: SlurTieLayoutConfig::default_for(CurveKind::Slur),
    };

    let result = match layout_slur_or_tie(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "正常连音线生成不应报错：{}", err);
            return;
        }
    };

    assert_eq!(
        result.placement,
        CurvePlacement::Above,
        "符干朝下时连音线应朝上"
    );
    assert!(!result.is_split_across_systems, "同谱表行不应触发跨行拆分");
    assert_eq!(result.segments.len(), 1, "单行连音线应仅生成一段曲线");

    let seg = &result.segments[0];
    assert_eq!(
        seg.role,
        SegmentRole::SingleSpan,
        "单行曲线角色应为完整跨度"
    );
    assert!(seg.resolved, "无障碍场景下避障状态必须为已解决");
    assert_eq!(seg.iterations_used, 0, "无障碍场景下不应消耗抬升迭代");

    let mid_center = seg.contour.centerline.evaluate(0.5);
    let mid_outer = seg.contour.outer_curve.evaluate(0.5);
    let mid_inner = seg.contour.inner_curve.evaluate(0.5);
    assert!(mid_outer.y > mid_center.y, "朝上曲线外轮廓中点应高于中心线");
    assert!(mid_inner.y < mid_center.y, "朝上曲线内轮廓中点应低于中心线");
    assert!(
        seg.bounds.max_y >= mid_outer.y - 0.05,
        "包围盒上界应覆盖外轮廓顶点"
    );
    assert!(
        result.overall_aesthetic_score >= 85.0,
        "无障碍标准弧线美学评分应达到较高水准"
    );
}

#[test]
fn test_polyphonic_voice_orientation_override() {
    let start_up = make_anchor(1.0, 0.0, StemDirection::Up, 0.0, 60, 0);
    let end_up = make_anchor(6.0, 0.0, StemDirection::Up, 0.0, 62, 0);
    let start_down = make_anchor(1.0, 0.0, StemDirection::Down, 0.0, 60, 0);
    let stemless_high = make_anchor(1.0, 1.5, StemDirection::Stemless, 1.5, 67, 0);
    let stemless_high_end = make_anchor(5.0, 1.5, StemDirection::Stemless, 1.5, 67, 0);

    assert_eq!(
        resolve_curve_placement(
            CurveKind::Slur,
            start_up,
            end_up,
            VoiceLayer::Single,
            PlacementPreference::Auto
        ),
        CurvePlacement::Below,
        "单声部双符干朝上时应采用反向朝下"
    );
    assert_eq!(
        resolve_curve_placement(
            CurveKind::Slur,
            start_up,
            end_up,
            VoiceLayer::Upper,
            PlacementPreference::Auto
        ),
        CurvePlacement::Above,
        "复调上声部应强制优先朝上"
    );
    assert_eq!(
        resolve_curve_placement(
            CurveKind::Slur,
            start_down,
            end_up,
            VoiceLayer::Lower,
            PlacementPreference::Auto
        ),
        CurvePlacement::Below,
        "复调下声部应强制优先朝下"
    );
    assert_eq!(
        resolve_curve_placement(
            CurveKind::Slur,
            start_down,
            end_up,
            VoiceLayer::Inner,
            PlacementPreference::Auto
        ),
        CurvePlacement::Above,
        "混合符干方向时默认采用上方弧线"
    );
    assert_eq!(
        resolve_curve_placement(
            CurveKind::Tie,
            stemless_high,
            stemless_high_end,
            VoiceLayer::Single,
            PlacementPreference::Auto
        ),
        CurvePlacement::Above,
        "无符干高音位延音线应默认朝上"
    );
    assert_eq!(
        resolve_curve_placement(
            CurveKind::Slur,
            start_down,
            end_up,
            VoiceLayer::Upper,
            PlacementPreference::ForceBelow
        ),
        CurvePlacement::Below,
        "显式朝向覆盖应优先于声部与符干规则"
    );
}

#[test]
fn test_obstacle_collision_detection_and_iterative_lift_avoidance() {
    let obs_notehead = ScoreObstacle {
        id: 101,
        kind: ObstacleKind::Notehead,
        bounds: match Aabb::new(5.5, 1.0, 6.8, 2.2) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "构造符头包围盒失败：{}", err);
                return;
            }
        },
        system_index: 0,
        extra_clearance_sp: 0.1,
    };
    let obs_stem = ScoreObstacle {
        id: 102,
        kind: ObstacleKind::Stem,
        bounds: match Aabb::new(6.6, 1.5, 6.8, 3.0) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "构造符干包围盒失败：{}", err);
                return;
            }
        },
        system_index: 0,
        extra_clearance_sp: 0.1,
    };
    let obs_accidental = ScoreObstacle {
        id: 103,
        kind: ObstacleKind::Accidental,
        bounds: match Aabb::new(4.8, 1.2, 5.4, 2.5) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "构造临时升降号包围盒失败：{}", err);
                return;
            }
        },
        system_index: 0,
        extra_clearance_sp: 0.12,
    };
    let obs_articulation = ScoreObstacle {
        id: 104,
        kind: ObstacleKind::Articulation,
        bounds: match Aabb::new(7.4, 1.6, 8.2, 2.6) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "构造演奏法记号包围盒失败：{}", err);
                return;
            }
        },
        system_index: 0,
        extra_clearance_sp: 0.15,
    };
    let obs_other_system = ScoreObstacle {
        id: 105,
        kind: ObstacleKind::Beam,
        bounds: match Aabb::new(5.0, 0.0, 9.0, 5.0) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "构造跨行符杠包围盒失败：{}", err);
                return;
            }
        },
        system_index: 1,
        extra_clearance_sp: 0.0,
    };

    let req = SlurTieRequest {
        kind: CurveKind::Slur,
        start: make_anchor(2.0, 1.0, StemDirection::Down, 1.0, 64, 0),
        end: make_anchor(11.0, 1.0, StemDirection::Down, 1.0, 64, 0),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::ForceAbove,
        obstacles: vec![
            obs_notehead,
            obs_stem,
            obs_accidental,
            obs_articulation,
            obs_other_system,
        ],
        system_bounds: BTreeMap::new(),
        config: SlurTieLayoutConfig::default_for(CurveKind::Slur),
    };

    let result = match layout_slur_or_tie(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "障碍物避障排版不应报错：{}", err);
            return;
        }
    };

    let seg = &result.segments[0];
    assert!(seg.iterations_used > 0, "存在中间障碍物时必须执行迭代抬升");
    assert!(seg.total_lift_sp > 0.5, "抬升量应足以跨过符干与演奏法记号");
    assert!(seg.resolved, "在允许预算内应完全消除所有碰撞");
    assert!(
        seg.residual_collisions.colliding_ids.is_empty(),
        "最终残留碰撞集合必须为空"
    );
    assert!(
        seg.contour.inner_curve.evaluate(0.5).y > 3.0,
        "避障后的内轮廓中点应高于最高障碍物顶端"
    );
}

#[test]
fn test_system_break_two_system_split_layout() {
    let mut sys_bounds = BTreeMap::new();
    sys_bounds.insert(
        0,
        SystemBreakBounds {
            system_index: 0,
            content_start_x: 1.0,
            content_end_x: 20.0,
            continuation_left_x: 2.5,
            baseline_y: 0.0,
        },
    );
    sys_bounds.insert(
        1,
        SystemBreakBounds {
            system_index: 1,
            content_start_x: 1.0,
            content_end_x: 20.0,
            continuation_left_x: 2.5,
            baseline_y: 0.0,
        },
    );

    let ledger_obs = ScoreObstacle {
        id: 201,
        kind: ObstacleKind::LedgerLine,
        bounds: match Aabb::new(17.0, 0.8, 18.5, 2.0) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "构造加线包围盒失败：{}", err);
                return;
            }
        },
        system_index: 0,
        extra_clearance_sp: 0.1,
    };

    let req = SlurTieRequest {
        kind: CurveKind::Slur,
        start: make_anchor(15.0, 1.0, StemDirection::Down, 1.0, 65, 0),
        end: make_anchor(7.0, 1.2, StemDirection::Down, 1.2, 67, 1),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::Auto,
        obstacles: vec![ledger_obs],
        system_bounds: sys_bounds,
        config: SlurTieLayoutConfig::default_for(CurveKind::Slur),
    };

    let result = match layout_slur_or_tie(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "双行跨谱表拆分不应报错：{}", err);
            return;
        }
    };

    assert!(result.is_split_across_systems, "跨谱表行标志必须为真");
    assert_eq!(result.segments.len(), 2, "跨越两行应拆分为首尾两段");
    assert_eq!(
        result.segments[0].role,
        SegmentRole::LeadingOpen,
        "首段角色应为行尾开口段"
    );
    assert_eq!(
        result.segments[1].role,
        SegmentRole::TrailingOpen,
        "末段角色应为行首承接段"
    );
    assert_eq!(
        result.segments[0].placement, result.segments[1].placement,
        "跨行拆分前后各段朝向必须保持一致"
    );
    assert!(
        result.segments[0].resolved && result.segments[1].resolved,
        "两段跨行弧线均应无碰撞"
    );
    assert!(
        result.segments[0].contour.centerline.p3.x > 20.0,
        "首段行尾终点应包含悬伸余量"
    );
    assert!(
        (result.segments[1].contour.centerline.p0.x - 2.5).abs() < 1e-6,
        "末段起点应与下行续接左边界对齐"
    );
}

#[test]
fn test_system_break_three_system_span_with_middle_segment() {
    let mut sys_bounds = BTreeMap::new();
    for idx in 0..=2 {
        sys_bounds.insert(
            idx,
            SystemBreakBounds {
                system_index: idx,
                content_start_x: 1.0,
                content_end_x: 18.0,
                continuation_left_x: 3.0,
                baseline_y: 0.5,
            },
        );
    }

    let req = SlurTieRequest {
        kind: CurveKind::Slur,
        start: make_anchor(12.0, 0.5, StemDirection::Up, -0.5, 58, 0),
        end: make_anchor(8.0, 0.5, StemDirection::Up, -0.5, 58, 2),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::Auto,
        obstacles: Vec::new(),
        system_bounds: sys_bounds,
        config: SlurTieLayoutConfig::default_for(CurveKind::Slur),
    };

    let result = match layout_slur_or_tie(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "三行长连音线拆分不应报错：{}", err);
            return;
        }
    };

    assert_eq!(
        result.placement,
        CurvePlacement::Below,
        "双符干朝上应统一朝下"
    );
    assert_eq!(result.segments.len(), 3, "跨越三行应生成三段独立弧线");
    assert_eq!(
        result.segments[0].role,
        SegmentRole::LeadingOpen,
        "第一段应为行尾开口"
    );
    assert_eq!(
        result.segments[1].role,
        SegmentRole::MiddleSpan,
        "中间行应为整行贯通段"
    );
    assert_eq!(
        result.segments[2].role,
        SegmentRole::TrailingOpen,
        "末段应为行首承接"
    );
    assert_eq!(result.segments[1].system_index, 1, "中间段谱表行索引应为 1");
}

#[test]
fn test_chord_multi_tie_layering_and_separation() {
    let pairs = vec![
        ChordTiePair {
            id: 3,
            start: make_anchor(4.0, 2.0, StemDirection::Down, 2.0, 72, 0),
            end: make_anchor(9.0, 2.0, StemDirection::Down, 2.0, 72, 0),
        },
        ChordTiePair {
            id: 1,
            start: make_anchor(4.0, 0.0, StemDirection::Down, 0.0, 60, 0),
            end: make_anchor(9.0, 0.0, StemDirection::Down, 0.0, 60, 0),
        },
        ChordTiePair {
            id: 2,
            start: make_anchor(4.0, 1.0, StemDirection::Down, 1.0, 64, 0),
            end: make_anchor(9.0, 1.0, StemDirection::Down, 1.0, 64, 0),
        },
        ChordTiePair {
            id: 4,
            start: make_anchor(4.0, 1.5, StemDirection::Down, 1.5, 67, 0),
            end: make_anchor(9.0, 1.5, StemDirection::Down, 1.5, 67, 0),
        },
    ];

    let layered = match layout_chord_ties(
        &pairs,
        &[],
        &BTreeMap::new(),
        SlurTieLayoutConfig::default_for(CurveKind::Tie),
    ) {
        Ok(items) => items,
        Err(err) => {
            assert!(false, "和弦多延音线分层不应报错：{}", err);
            return;
        }
    };

    assert_eq!(layered.len(), 4, "四音和弦应输出四条分层延音线");
    assert_eq!(layered[0].pitch_step, 60, "分层结果应按音高从低到高排序");
    assert_eq!(layered[3].pitch_step, 72, "最高音应排在最末层");
    assert_eq!(
        layered[0].placement,
        CurvePlacement::Below,
        "下两音延音线应朝下"
    );
    assert_eq!(
        layered[1].placement,
        CurvePlacement::Below,
        "次低音延音线应朝下"
    );
    assert_eq!(
        layered[2].placement,
        CurvePlacement::Above,
        "次高音延音线应朝上"
    );
    assert_eq!(
        layered[3].placement,
        CurvePlacement::Above,
        "最高音延音线应朝上"
    );

    let upper_inner_apex = layered[2].layout.segments[0]
        .contour
        .centerline
        .evaluate(0.5)
        .y;
    let upper_outer_apex = layered[3].layout.segments[0]
        .contour
        .centerline
        .evaluate(0.5)
        .y;
    assert!(
        upper_outer_apex > upper_inner_apex + 0.4,
        "外层高音延音线顶点应明显高于内层以避免粘连"
    );

    let lower_outer_apex = layered[0].layout.segments[0]
        .contour
        .centerline
        .evaluate(0.5)
        .y;
    let lower_inner_apex = layered[1].layout.segments[0]
        .contour
        .centerline
        .evaluate(0.5)
        .y;
    assert!(
        lower_outer_apex < lower_inner_apex - 0.4,
        "外层低音延音线顶点应明显低于内层以避免粘连"
    );
}

#[test]
fn test_aesthetic_scoring_penalizes_unresolved_collision_and_steep_slope() {
    let wall_obs = ScoreObstacle {
        id: 301,
        kind: ObstacleKind::Stem,
        bounds: match Aabb::new(4.5, 0.5, 6.5, 8.0) {
            Ok(b) => b,
            Err(err) => {
                assert!(false, "构造高墙障碍物失败：{}", err);
                return;
            }
        },
        system_index: 0,
        extra_clearance_sp: 0.2,
    };

    let mut tight_cfg = SlurTieLayoutConfig::default_for(CurveKind::Slur);
    tight_cfg.max_lift_sp = 0.6;
    tight_cfg.max_iterations = 2;

    let blocked_req = SlurTieRequest {
        kind: CurveKind::Slur,
        start: make_anchor(2.0, 0.0, StemDirection::Down, 0.0, 60, 0),
        end: make_anchor(7.0, 4.0, StemDirection::Down, 4.0, 76, 0),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::ForceAbove,
        obstacles: vec![wall_obs],
        system_bounds: BTreeMap::new(),
        config: tight_cfg,
    };

    let blocked = match layout_slur_or_tie(&blocked_req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "受限避障场景应返回带诊断的结果而非错误：{}", err);
            return;
        }
    };

    let seg = &blocked.segments[0];
    assert!(!seg.resolved, "超出最大抬升预算时应标记为未完全消除碰撞");
    assert!(
        seg.residual_collisions.colliding_ids.contains(&301),
        "残留碰撞集合应包含编号 301 障碍物"
    );
    assert_eq!(
        seg.residual_collisions.kind_counts.get(&ObstacleKind::Stem),
        Some(&1),
        "残留碰撞按类型统计应准确记录符干冲突次数"
    );
    assert!(
        seg.aesthetic.total_score < 65.0,
        "存在未消除碰撞与陡峭斜率时美学评分应显著下降"
    );
    assert!(
        seg.aesthetic
            .diagnostics
            .iter()
            .any(|msg| msg.contains("未消除碰撞")),
        "诊断文案必须使用简体中文明确报告未消除碰撞"
    );
    assert!(
        seg.aesthetic
            .diagnostics
            .iter()
            .any(|msg| msg.contains("斜率偏陡")),
        "诊断文案必须使用简体中文报告斜率偏陡"
    );
}

#[test]
fn test_invalid_coordinates_aabb_and_system_bounds_validation() {
    let nan_req = SlurTieRequest {
        kind: CurveKind::Slur,
        start: make_anchor(f64::NAN, 0.0, StemDirection::Up, 0.0, 60, 0),
        end: make_anchor(5.0, 0.0, StemDirection::Up, 0.0, 62, 0),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::Auto,
        obstacles: Vec::new(),
        system_bounds: BTreeMap::new(),
        config: SlurTieLayoutConfig::default_for(CurveKind::Slur),
    };
    let nan_err = layout_slur_or_tie(&nan_req);
    assert!(
        matches!(nan_err, Err(SlurTieSpecError::NonFiniteCoordinate { .. })),
        "起点含 NaN 必须返回非有限坐标错误"
    );
    if let Err(err) = nan_err {
        assert!(
            err.to_string().contains("非有限"),
            "错误提示文案必须为简体中文"
        );
    }

    let reversed_x_req = SlurTieRequest {
        kind: CurveKind::Tie,
        start: make_anchor(8.0, 0.0, StemDirection::Down, 0.0, 64, 0),
        end: make_anchor(4.0, 0.0, StemDirection::Down, 0.0, 64, 0),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::Auto,
        obstacles: Vec::new(),
        system_bounds: BTreeMap::new(),
        config: SlurTieLayoutConfig::default_for(CurveKind::Tie),
    };
    assert!(
        matches!(
            layout_slur_or_tie(&reversed_x_req),
            Err(SlurTieSpecError::InvalidHorizontalSpan { .. })
        ),
        "同行终点横坐标不大于起点时必须报错"
    );

    let reversed_sys_req = SlurTieRequest {
        kind: CurveKind::Slur,
        start: make_anchor(2.0, 0.0, StemDirection::Down, 0.0, 64, 2),
        end: make_anchor(6.0, 0.0, StemDirection::Down, 0.0, 65, 1),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::Auto,
        obstacles: Vec::new(),
        system_bounds: BTreeMap::new(),
        config: SlurTieLayoutConfig::default_for(CurveKind::Slur),
    };
    assert!(
        matches!(
            layout_slur_or_tie(&reversed_sys_req),
            Err(SlurTieSpecError::InvalidSystemOrder { .. })
        ),
        "终点谱表行小于起点谱表行时必须报错"
    );

    let missing_bounds_req = SlurTieRequest {
        kind: CurveKind::Slur,
        start: make_anchor(2.0, 0.0, StemDirection::Down, 0.0, 64, 0),
        end: make_anchor(6.0, 0.0, StemDirection::Down, 0.0, 65, 1),
        voice_layer: VoiceLayer::Single,
        placement_preference: PlacementPreference::Auto,
        obstacles: Vec::new(),
        system_bounds: BTreeMap::new(),
        config: SlurTieLayoutConfig::default_for(CurveKind::Slur),
    };
    assert!(
        matches!(
            layout_slur_or_tie(&missing_bounds_req),
            Err(SlurTieSpecError::MissingSystemBounds { system_index: 0 })
        ),
        "跨行缺少谱表边界配置时必须报错"
    );

    assert!(
        matches!(
            Aabb::new(5.0, 0.0, 2.0, 1.0),
            Err(SlurTieSpecError::InvalidAabb { .. })
        ),
        "最小横坐标大于最大横坐标的包围盒必须被拒绝"
    );

    let bad_profile = ThicknessProfile {
        tip_thickness_sp: 0.30,
        mid_thickness_sp: 0.10,
        shoulder_ratio: 0.30,
    };
    assert!(
        matches!(
            bad_profile.validate(),
            Err(SlurTieSpecError::InvalidConfig { .. })
        ),
        "中段厚度小于端点厚度时必须校验失败"
    );

    assert!(
        matches!(
            layout_chord_ties(
                &[],
                &[],
                &BTreeMap::new(),
                SlurTieLayoutConfig::default_for(CurveKind::Tie)
            ),
            Err(SlurTieSpecError::EmptyChordTieList)
        ),
        "空和弦延音线列表必须返回空列表错误"
    );

    let dup_pair = ChordTiePair {
        id: 7,
        start: make_anchor(1.0, 0.0, StemDirection::Down, 0.0, 60, 0),
        end: make_anchor(5.0, 0.0, StemDirection::Down, 0.0, 60, 0),
    };
    assert!(
        matches!(
            layout_chord_ties(
                &[dup_pair, dup_pair],
                &[],
                &BTreeMap::new(),
                SlurTieLayoutConfig::default_for(CurveKind::Tie)
            ),
            Err(SlurTieSpecError::DuplicateChordTieId { id: 7 })
        ),
        "重复和弦延音线编号必须被拒绝"
    );
}
