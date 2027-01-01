use super::{
    ArticulationKind, ArticulationMarkInput, ArticulationSide, ArticulationStackError,
    ArticulationStackPolicy, ArticulationStackRequest, AvoidanceObstacle, HorizontalSpan,
    ObstacleKind, StemDirection, placement_rule, plan_articulation_stack, resolve_side,
};

fn mark(
    id: &str,
    kind: ArticulationKind,
    side_override: Option<ArticulationSide>,
    notehead_edge_y_sp: f64,
    stem_tip_y_sp: Option<f64>,
) -> ArticulationMarkInput {
    ArticulationMarkInput {
        id: String::from(id),
        kind,
        side_override,
        anchor_x_sp: 0.0,
        width_sp: 1.0,
        height_sp: 0.8,
        notehead_edge_y_sp,
        stem_tip_y_sp,
    }
}

fn obstacle(
    id: &str,
    kind: ObstacleKind,
    side: ArticulationSide,
    start_sp: f64,
    end_sp: f64,
    min_y_sp: f64,
    max_y_sp: f64,
) -> AvoidanceObstacle {
    AvoidanceObstacle {
        id: String::from(id),
        kind,
        side,
        span: HorizontalSpan::new(start_sp, end_sp),
        min_y_sp,
        max_y_sp,
    }
}

fn find_mark<'a>(
    plan: &'a super::ArticulationStackPlan,
    id: &str,
) -> Result<&'a super::PlacedArticulationMark, String> {
    plan.placed_marks
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| format!("未找到记号：{id}"))
}

#[test]
fn side_resolution_follows_stem_direction_and_override() {
    assert_eq!(
        resolve_side(ArticulationKind::Staccato, StemDirection::Up, None),
        ArticulationSide::Below
    );
    assert_eq!(
        resolve_side(ArticulationKind::Staccato, StemDirection::Down, None),
        ArticulationSide::Above
    );
    assert_eq!(
        resolve_side(ArticulationKind::Staccato, StemDirection::Stemless, None),
        ArticulationSide::Below
    );
    assert_eq!(
        resolve_side(ArticulationKind::Fermata, StemDirection::Down, None),
        ArticulationSide::Above
    );
    assert_eq!(
        resolve_side(
            ArticulationKind::Fermata,
            StemDirection::Up,
            Some(ArticulationSide::Below)
        ),
        ArticulationSide::Below
    );
}

#[test]
fn all_articulation_kinds_have_strictly_ascending_priority_ranks() {
    let ordered = [
        ArticulationKind::Staccato,
        ArticulationKind::Staccatissimo,
        ArticulationKind::Tenuto,
        ArticulationKind::Portato,
        ArticulationKind::Accent,
        ArticulationKind::Marcato,
        ArticulationKind::SnapPizzicato,
        ArticulationKind::Harmonic,
        ArticulationKind::Fingering,
        ArticulationKind::UpBow,
        ArticulationKind::DownBow,
        ArticulationKind::Trill,
        ArticulationKind::Mordent,
        ArticulationKind::Turn,
        ArticulationKind::Fermata,
        ArticulationKind::BreathMark,
    ];
    for pair in ordered.windows(2) {
        let r0 = placement_rule(pair[0]).priority_rank;
        let r1 = placement_rule(pair[1]).priority_rank;
        assert!(r0 < r1);
    }
}

#[test]
fn priority_order_stacks_staccato_closest_and_fermata_outermost() -> Result<(), String> {
    let policy = ArticulationStackPolicy::default();
    let request = ArticulationStackRequest {
        stem_direction: StemDirection::Down,
        staff_half_height_sp: 2.0,
        marks: vec![
            mark("ferm", ArticulationKind::Fermata, None, 1.0, None),
            mark("ten", ArticulationKind::Tenuto, None, 1.0, None),
            mark("stac", ArticulationKind::Staccato, None, 1.0, None),
            mark("acc", ArticulationKind::Accent, None, 1.0, None),
        ],
        obstacles: Vec::new(),
    };
    let plan = plan_articulation_stack(&request, &policy).map_err(|e| e.to_string())?;
    let order: Vec<&str> = plan.placed_marks.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(order, vec!["stac", "ten", "acc", "ferm"]);
    assert_eq!(plan.summary.total_marks, 4);
    assert_eq!(plan.summary.above_count, 4);
    assert_eq!(plan.summary.below_count, 0);

    let stac = find_mark(&plan, "stac")?;
    let ten = find_mark(&plan, "ten")?;
    let acc = find_mark(&plan, "acc")?;
    let ferm = find_mark(&plan, "ferm")?;
    assert!(stac.max_y_sp < ten.min_y_sp);
    assert!(ten.max_y_sp < acc.min_y_sp);
    assert!(acc.max_y_sp < ferm.min_y_sp);
    assert!(placement_rule(ArticulationKind::Accent).snaps_outside_staff);
    assert!(!acc.shifted_for_staff);
    assert!(ferm.min_y_sp > 2.45);
    Ok(())
}

#[test]
fn lone_accent_inside_staff_snaps_outside_staff() -> Result<(), String> {
    let policy = ArticulationStackPolicy::default();
    let request = ArticulationStackRequest {
        stem_direction: StemDirection::Down,
        staff_half_height_sp: 2.0,
        marks: vec![mark("acc", ArticulationKind::Accent, None, 0.0, None)],
        obstacles: Vec::new(),
    };
    let plan = plan_articulation_stack(&request, &policy).map_err(|e| e.to_string())?;
    let acc = find_mark(&plan, "acc")?;
    assert!(acc.shifted_for_staff);
    assert!(acc.min_y_sp >= 2.0 + policy.staff_outer_gap_sp - 1e-6);
    Ok(())
}

#[test]
fn avoids_stem_tip_and_all_obstacle_kinds() -> Result<(), String> {
    let policy = ArticulationStackPolicy::default();
    let request = ArticulationStackRequest {
        stem_direction: StemDirection::Up,
        staff_half_height_sp: 2.0,
        marks: vec![
            mark("stac", ArticulationKind::Staccato, None, -1.0, None),
            mark("bow", ArticulationKind::UpBow, None, 1.0, Some(3.2)),
            mark("tr", ArticulationKind::Trill, None, 1.0, None),
        ],
        obstacles: vec![
            obstacle(
                "staff-body",
                ObstacleKind::StaffBody,
                ArticulationSide::Above,
                -2.0,
                2.0,
                -2.0,
                2.0,
            ),
            obstacle(
                "stem-seg",
                ObstacleKind::Stem,
                ArticulationSide::Above,
                -0.2,
                0.2,
                1.0,
                3.0,
            ),
            obstacle(
                "slur-top",
                ObstacleKind::Slur,
                ArticulationSide::Above,
                -1.0,
                1.0,
                3.6,
                4.1,
            ),
            obstacle(
                "beam-top",
                ObstacleKind::Beam,
                ArticulationSide::Above,
                -2.0,
                2.0,
                4.5,
                5.0,
            ),
            obstacle(
                "other-mark",
                ObstacleKind::OtherMark,
                ArticulationSide::Above,
                -1.0,
                1.0,
                5.4,
                5.8,
            ),
            obstacle(
                "lyric-far",
                ObstacleKind::Lyric,
                ArticulationSide::Below,
                5.0,
                8.0,
                -4.0,
                -3.0,
            ),
        ],
    };
    let plan = plan_articulation_stack(&request, &policy).map_err(|e| e.to_string())?;
    let bow = find_mark(&plan, "bow")?;
    let tr = find_mark(&plan, "tr")?;
    let stac = find_mark(&plan, "stac")?;

    assert!(bow.shifted_for_stem);
    assert!(bow.shifted_for_obstacles.iter().any(|s| s == "slur-top"));
    assert!(bow.shifted_for_obstacles.iter().any(|s| s == "beam-top"));
    assert!(bow.shifted_for_obstacles.iter().any(|s| s == "other-mark"));
    assert!(bow.min_y_sp >= 5.8 + policy.inter_mark_gap_sp - 1e-6);
    assert!(tr.min_y_sp > bow.max_y_sp);
    assert!(stac.shifted_for_obstacles.is_empty());
    assert_eq!(plan.summary.above_count, 2);
    assert_eq!(plan.summary.below_count, 1);
    Ok(())
}

#[test]
fn staccato_below_notehead_avoids_overlapping_dynamic() -> Result<(), String> {
    let policy = ArticulationStackPolicy::default();
    let request = ArticulationStackRequest {
        stem_direction: StemDirection::Up,
        staff_half_height_sp: 2.0,
        marks: vec![mark("stac", ArticulationKind::Staccato, None, -1.5, None)],
        obstacles: vec![obstacle(
            "dyn-f",
            ObstacleKind::Dynamic,
            ArticulationSide::Below,
            -0.8,
            0.8,
            -3.0,
            -2.1,
        )],
    };
    let plan = plan_articulation_stack(&request, &policy).map_err(|e| e.to_string())?;
    let stac = find_mark(&plan, "stac")?;
    assert!(stac.shifted_for_obstacles.iter().any(|s| s == "dyn-f"));
    assert!(stac.max_y_sp <= -3.0 - policy.text_gap_sp + 1e-6);
    Ok(())
}

#[test]
fn identical_input_in_different_order_produces_same_digest() -> Result<(), String> {
    let policy = ArticulationStackPolicy::default();
    let req_a = ArticulationStackRequest {
        stem_direction: StemDirection::Down,
        staff_half_height_sp: 2.0,
        marks: vec![
            mark("m1", ArticulationKind::Staccato, None, 0.5, None),
            mark("m2", ArticulationKind::Marcato, None, 0.5, None),
            mark(
                "m3",
                ArticulationKind::Tenuto,
                Some(ArticulationSide::Below),
                -0.5,
                None,
            ),
        ],
        obstacles: vec![
            obstacle(
                "o1",
                ObstacleKind::Slur,
                ArticulationSide::Above,
                -1.0,
                1.0,
                2.2,
                2.6,
            ),
            obstacle(
                "o2",
                ObstacleKind::Beam,
                ArticulationSide::Above,
                -1.0,
                1.0,
                3.0,
                3.5,
            ),
        ],
    };
    let req_b = ArticulationStackRequest {
        stem_direction: StemDirection::Down,
        staff_half_height_sp: 2.0,
        marks: vec![
            mark("m2", ArticulationKind::Marcato, None, 0.5, None),
            mark(
                "m3",
                ArticulationKind::Tenuto,
                Some(ArticulationSide::Below),
                -0.5,
                None,
            ),
            mark("m1", ArticulationKind::Staccato, None, 0.5, None),
        ],
        obstacles: vec![
            obstacle(
                "o2",
                ObstacleKind::Beam,
                ArticulationSide::Above,
                -1.0,
                1.0,
                3.0,
                3.5,
            ),
            obstacle(
                "o1",
                ObstacleKind::Slur,
                ArticulationSide::Above,
                -1.0,
                1.0,
                2.2,
                2.6,
            ),
        ],
    };

    let plan_a = plan_articulation_stack(&req_a, &policy).map_err(|e| e.to_string())?;
    let plan_b = plan_articulation_stack(&req_b, &policy).map_err(|e| e.to_string())?;
    assert_eq!(plan_a.deterministic_digest, plan_b.deterministic_digest);
    assert_eq!(plan_a.placed_marks, plan_b.placed_marks);
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_messages() {
    let policy = ArticulationStackPolicy::default();

    let empty_req = ArticulationStackRequest {
        stem_direction: StemDirection::Up,
        staff_half_height_sp: 2.0,
        marks: Vec::new(),
        obstacles: Vec::new(),
    };
    let err = plan_articulation_stack(&empty_req, &policy);
    assert_eq!(err, Err(ArticulationStackError::EmptyMarks));
    if let Err(e) = err {
        assert!(e.to_string().contains("不能为空"));
    }

    let dup_req = ArticulationStackRequest {
        stem_direction: StemDirection::Up,
        staff_half_height_sp: 2.0,
        marks: vec![
            mark("same", ArticulationKind::Staccato, None, 0.0, None),
            mark("same", ArticulationKind::Tenuto, None, 0.0, None),
        ],
        obstacles: Vec::new(),
    };
    let err = plan_articulation_stack(&dup_req, &policy);
    assert_eq!(
        err,
        Err(ArticulationStackError::DuplicateMarkId {
            id: String::from("same")
        })
    );
    if let Err(e) = err {
        assert!(e.to_string().contains("重复"));
    }

    let mut bad_mark = mark("nan-mark", ArticulationKind::Accent, None, f64::NAN, None);
    bad_mark.width_sp = 1.0;
    let nan_req = ArticulationStackRequest {
        stem_direction: StemDirection::Up,
        staff_half_height_sp: 2.0,
        marks: vec![bad_mark],
        obstacles: Vec::new(),
    };
    if let Err(e) = plan_articulation_stack(&nan_req, &policy) {
        assert!(e.to_string().contains("有限数值"));
    } else {
        assert!(false);
    }

    let max_shift_policy = ArticulationStackPolicy {
        max_shift_sp: 1.0,
        ..ArticulationStackPolicy::default()
    };
    let shift_req = ArticulationStackRequest {
        stem_direction: StemDirection::Down,
        staff_half_height_sp: 2.0,
        marks: vec![mark("acc", ArticulationKind::Accent, None, 0.0, None)],
        obstacles: Vec::new(),
    };
    if let Err(e) = plan_articulation_stack(&shift_req, &max_shift_policy) {
        assert!(e.to_string().contains("超过上限"));
    } else {
        assert!(false);
    }
}

#[test]
fn rejects_invalid_obstacle_span_and_policy() {
    let policy = ArticulationStackPolicy::default();
    let bad_obs_req = ArticulationStackRequest {
        stem_direction: StemDirection::Up,
        staff_half_height_sp: 2.0,
        marks: vec![mark("s1", ArticulationKind::Staccato, None, 0.0, None)],
        obstacles: vec![obstacle(
            "bad-span",
            ObstacleKind::Slur,
            ArticulationSide::Below,
            2.0,
            1.0,
            -3.0,
            -2.0,
        )],
    };
    if let Err(e) = plan_articulation_stack(&bad_obs_req, &policy) {
        assert!(e.to_string().contains("横向范围非法"));
    } else {
        assert!(false);
    }

    let bad_policy = ArticulationStackPolicy {
        max_marks_per_stack: 0,
        ..ArticulationStackPolicy::default()
    };
    let ok_req = ArticulationStackRequest {
        stem_direction: StemDirection::Up,
        staff_half_height_sp: 2.0,
        marks: vec![mark("s1", ArticulationKind::Staccato, None, 0.0, None)],
        obstacles: Vec::new(),
    };
    if let Err(e) = plan_articulation_stack(&ok_req, &bad_policy) {
        assert!(e.to_string().contains("策略参数"));
    } else {
        assert!(false);
    }
}
