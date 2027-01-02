use super::*;

fn sample_spec(
    id: u64,
    parent_id: Option<u64>,
    actual_notes: u64,
    normal_notes: u64,
    start_tick: u64,
    end_tick: u64,
    start_x_sp: f64,
    end_x_sp: f64,
) -> TupletNodeSpec {
    TupletNodeSpec {
        id,
        parent_id,
        actual_notes,
        normal_notes,
        start_tick,
        end_tick,
        start_x_sp,
        end_x_sp,
        anchor_y_sp: 2.0,
        end_anchor_y_sp: 2.0,
        has_matching_beam: false,
        placement: BracketPlacement::AboveStaff,
        visibility: BracketVisibility::Always,
        ratio_format: RatioDisplayFormat::ActualColonNormal,
        style: BracketStyle::SquareHook,
    }
}

#[test]
fn rational_reduction_and_checked_mul() {
    let r = Rational::new(6, 4).ok();
    assert_eq!(r, Some(Rational { num: 3, den: 2 }));

    let scale = match r {
        Some(val) => val.reciprocal(),
        None => Rational::one(),
    };
    let nested = scale.mul_checked(scale).ok();
    assert_eq!(nested, Some(Rational { num: 4, den: 9 }));

    assert!(Rational::new(0, 2).is_err());
    assert!(Rational::new(3, 0).is_err());
}

#[test]
fn single_tuplet_layout_and_label_gap() {
    let spec = sample_spec(1, None, 3, 2, 0, 480, 0.0, 6.0);
    let config = TupletLayoutConfig::default();
    let plan = match compute_nested_tuplet_layout(&[spec], &config) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误：{}", e);
            return;
        }
    };
    assert_eq!(plan.roots, vec![1]);
    assert_eq!(plan.max_depth, 0);
    assert!(plan.sibling_conflicts.is_empty());
    let n = match plan.node(1) {
        Some(node) => node,
        None => {
            assert!(false, "缺少节点 1");
            return;
        }
    };
    assert_eq!(n.effective_ratio_label, "3:2");
    assert_eq!(n.effective_time_scale, Rational { num: 2, den: 3 });
    assert_eq!(n.left_segment, Some((0.0, 2.4)));
    assert_eq!(n.right_segment, Some((3.6, 6.0)));
    assert!((n.hook_length_sp + config.hook_length_sp).abs() < 1e-9);
    assert_eq!(plan.effective_duration_ticks(1, 480).ok(), Some(320));
}

#[test]
fn nested_three_level_tuplets_stack_without_collision() {
    let specs = vec![
        sample_spec(1, None, 3, 2, 0, 960, 0.0, 12.0),
        sample_spec(2, Some(1), 5, 4, 0, 480, 0.5, 6.0),
        sample_spec(3, Some(2), 3, 2, 120, 360, 1.0, 4.5),
    ];
    let config = TupletLayoutConfig::default();
    let plan = match compute_nested_tuplet_layout(&specs, &config) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "嵌套布局失败：{}", e);
            return;
        }
    };
    assert_eq!(plan.max_depth, 2);
    let (Some(n1), Some(n2), Some(n3)) = (plan.node(1), plan.node(2), plan.node(3)) else {
        assert!(false, "缺少预期嵌套节点");
        return;
    };
    assert_eq!(n1.stack_tier, 2);
    assert_eq!(n2.stack_tier, 1);
    assert_eq!(n3.stack_tier, 0);
    assert_eq!(n3.effective_time_scale, Rational { num: 16, den: 45 });
    assert!(!plan.has_vertical_overlap(1, 2, config.level_step_sp));
    assert!(!plan.has_vertical_overlap(2, 3, config.level_step_sp));
    assert!(!plan.has_vertical_overlap(1, 3, config.level_step_sp));
}

#[test]
fn cycle_and_depth_limit_are_rejected_in_chinese() {
    let mut a = sample_spec(1, Some(2), 3, 2, 0, 480, 0.0, 4.0);
    let b = sample_spec(2, Some(1), 3, 2, 0, 480, 0.0, 4.0);
    a.parent_id = Some(2);
    let config = TupletLayoutConfig::default();
    let err = match compute_nested_tuplet_layout(&[a, b], &config) {
        Ok(_) => {
            assert!(false, "循环引用应被拒绝");
            return;
        }
        Err(e) => e,
    };
    assert!(matches!(err, TupletError::CycleDetected { .. }));
    assert!(err.to_string().contains("循环引用"));

    let mut deep_cfg = TupletLayoutConfig::default();
    deep_cfg.max_nesting_depth = 1;
    let specs = vec![
        sample_spec(1, None, 3, 2, 0, 960, 0.0, 10.0),
        sample_spec(2, Some(1), 3, 2, 0, 480, 0.5, 5.0),
        sample_spec(3, Some(2), 3, 2, 0, 240, 1.0, 3.0),
    ];
    let depth_err = match compute_nested_tuplet_layout(&specs, &deep_cfg) {
        Ok(_) => {
            assert!(false, "超限嵌套深度应被拒绝");
            return;
        }
        Err(e) => e,
    };
    assert!(matches!(
        depth_err,
        TupletError::MaxNestingDepthExceeded { .. }
    ));
    assert!(depth_err.to_string().contains("超过上限"));
}

#[test]
fn slope_clamp_and_visibility_modes() {
    let mut sloped = sample_spec(1, None, 3, 2, 0, 480, 0.0, 4.0);
    sloped.anchor_y_sp = 0.0;
    sloped.end_anchor_y_sp = 8.0;
    sloped.placement = BracketPlacement::BelowStaff;
    sloped.style = BracketStyle::FlatLine;
    sloped.ratio_format = RatioDisplayFormat::ActualOnly;

    let mut beamed = sample_spec(2, None, 5, 4, 480, 960, 5.0, 9.0);
    beamed.has_matching_beam = true;
    beamed.visibility = BracketVisibility::OmitWhenBeamed;
    beamed.ratio_format = RatioDisplayFormat::ActualOverNormal;

    let config = TupletLayoutConfig::default();
    let plan = match compute_nested_tuplet_layout(&[sloped, beamed], &config) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "布局失败：{}", e);
            return;
        }
    };
    let Some(n1) = plan.node(1) else {
        assert!(false, "缺少节点 1");
        return;
    };
    assert!((n1.slope - config.max_abs_slope).abs() < 1e-9);
    assert_eq!(n1.hook_length_sp, 0.0);
    assert_eq!(n1.effective_ratio_label, "3");

    let Some(n2) = plan.node(2) else {
        assert!(false, "缺少节点 2");
        return;
    };
    assert!(!n2.show_bracket);
    assert_eq!(n2.left_segment, None);
    assert_eq!(n2.effective_ratio_label, "5/4");
}

#[test]
fn sibling_conflict_and_child_span_validation() {
    let s1 = sample_spec(1, None, 3, 2, 0, 480, 0.0, 5.0);
    let s2 = sample_spec(2, None, 3, 2, 480, 960, 5.1, 10.0);
    let config = TupletLayoutConfig::default();
    let plan = match compute_nested_tuplet_layout(&[s1, s2], &config) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "兄弟布局失败：{}", e);
            return;
        }
    };
    assert_eq!(plan.sibling_conflicts, vec![(1, 2)]);

    let parent = sample_spec(10, None, 3, 2, 100, 500, 0.0, 5.0);
    let bad_child = sample_spec(11, Some(10), 3, 2, 50, 300, 0.5, 3.0);
    let err = match compute_nested_tuplet_layout(&[parent, bad_child], &config) {
        Ok(_) => {
            assert!(false, "越界子连音应被拒绝");
            return;
        }
        Err(e) => e,
    };
    assert!(matches!(err, TupletError::ChildOutsideParentSpan { .. }));
    assert!(err.to_string().contains("超出父连音节点"));
}

#[test]
fn collision_adjustment_shifts_outer_bracket_above_inner() {
    let mut outer = sample_spec(1, None, 3, 2, 0, 960, 0.0, 10.0);
    outer.anchor_y_sp = 0.0;
    outer.end_anchor_y_sp = 0.0;

    let mut inner = sample_spec(2, Some(1), 5, 4, 0, 480, 1.0, 5.0);
    inner.anchor_y_sp = 5.0;
    inner.end_anchor_y_sp = 5.0;

    let config = TupletLayoutConfig::default();
    let plan = match compute_nested_tuplet_layout(&[outer, inner], &config) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "碰撞避让布局失败：{}", e);
            return;
        }
    };
    assert!(plan.collision_adjustments >= 1);
    assert!(!plan.has_vertical_overlap(1, 2, config.level_step_sp));
}
