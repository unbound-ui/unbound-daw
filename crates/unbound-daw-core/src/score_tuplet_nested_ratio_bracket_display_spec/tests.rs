use super::*;

fn sample_node(
    node_id: u32,
    parent_id: Option<u32>,
    actual: u64,
    normal: u64,
    start_tick: u64,
    span_ticks: u64,
    start_x_sp: f64,
    end_x_sp: f64,
) -> TupletNodeSpec {
    TupletNodeSpec {
        node_id,
        parent_id,
        ratio: TupletRatio {
            actual_notes: actual,
            normal_notes: normal,
        },
        unit_kind: NoteUnitKind::Eighth,
        start_tick,
        span_ticks,
        start_x_sp,
        end_x_sp,
        content_min_y_sp: -1.0,
        content_max_y_sp: 5.0,
        fully_beamed: true,
        has_rests: false,
        stem_up: true,
        beam_slope: Some(0.0),
        number_style_override: None,
        bracket_mode_override: None,
        placement_override: None,
    }
}

#[test]
fn simple_triplet_auto_hides_bracket_when_fully_beamed() {
    let nodes = vec![sample_node(1, None, 3, 2, 0, 960, 0.0, 12.0)];
    let policy = TupletDisplayPolicy::standard();
    let plan = match layout_nested_tuplets(&nodes, 960, &policy) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    let item = match plan.get(1) {
        Some(v) => v,
        None => return assert!(false, "缺失节点 1"),
    };
    assert_eq!(item.nesting_depth, 0);
    assert_eq!(
        item.effective_ratio,
        TupletRatio {
            actual_notes: 3,
            normal_notes: 2
        }
    );
    assert_eq!(item.note_duration_ticks_num, 320);
    assert_eq!(item.note_duration_ticks_den, 1);
    assert_eq!(item.single_note_ticks_rounded, 320);
    assert!(!item.show_bracket);
    assert_eq!(item.label_text, "3");
    assert_eq!(plan.total_bracket_count, 0);
    assert_eq!(plan.total_label_count, 1);
    assert_eq!(plan.overlap_count(), 0);
}

#[test]
fn nested_triplet_inside_quintuplet_computes_exact_ratio_and_stacks_outward() {
    let outer = sample_node(1, None, 5, 4, 0, 960, 0.0, 20.0);
    let inner = sample_node(2, Some(1), 3, 2, 0, 384, 2.0, 10.0);
    let nodes = vec![outer, inner];
    let policy = TupletDisplayPolicy::standard();
    let plan = match layout_nested_tuplets(&nodes, 960, &policy) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };

    let outer_item = match plan.get(1) {
        Some(v) => v,
        None => return assert!(false, "缺失外层节点"),
    };
    let inner_item = match plan.get(2) {
        Some(v) => v,
        None => return assert!(false, "缺失内层节点"),
    };

    assert_eq!(outer_item.nesting_depth, 0);
    assert_eq!(outer_item.nesting_level_from_inner, 1);
    assert_eq!(inner_item.nesting_depth, 1);
    assert_eq!(inner_item.nesting_level_from_inner, 0);

    assert_eq!(
        inner_item.effective_ratio,
        TupletRatio {
            actual_notes: 15,
            normal_notes: 8,
        }
    );
    assert_eq!(inner_item.note_duration_ticks_num, 256);
    assert_eq!(inner_item.note_duration_ticks_den, 1);
    assert_eq!(inner_item.single_note_ticks_rounded, 256);
    assert!(inner_item.show_bracket);
    assert_eq!(inner_item.label_text, "3:2");
    assert!(
        outer_item.bounds.max_y <= inner_item.bounds.min_y - policy.vertical_stack_gap_sp + 1e-6
    );
    assert_eq!(plan.overlap_count(), 0);
}

#[test]
fn triple_nested_tuplets_reduce_common_factors_and_keep_zero_overlap() {
    let n1 = sample_node(1, None, 3, 2, 0, 960, 0.0, 30.0);
    let n2 = sample_node(2, Some(1), 2, 3, 0, 480, 1.0, 18.0);
    let n3 = sample_node(3, Some(2), 5, 4, 0, 240, 2.0, 12.0);
    let policy = TupletDisplayPolicy::standard();
    let plan = match layout_nested_tuplets(&[n1, n2, n3], 960, &policy) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };

    let item2 = match plan.get(2) {
        Some(v) => v,
        None => return assert!(false, "缺失节点 2"),
    };
    let item3 = match plan.get(3) {
        Some(v) => v,
        None => return assert!(false, "缺失节点 3"),
    };

    assert_eq!(plan.max_depth_found, 2);
    assert!(item2.effective_ratio.is_identity());
    assert_eq!(
        item3.effective_ratio,
        TupletRatio {
            actual_notes: 5,
            normal_notes: 4,
        }
    );
    assert_eq!(plan.overlap_count(), 0);
}

#[test]
fn bracket_shown_when_has_rests_or_not_fully_beamed() {
    let mut node_rest = sample_node(1, None, 3, 2, 0, 960, 0.0, 10.0);
    node_rest.has_rests = true;
    let mut node_unbeamed = sample_node(2, None, 5, 4, 960, 960, 15.0, 25.0);
    node_unbeamed.fully_beamed = false;
    let policy = TupletDisplayPolicy::standard();
    let plan = match layout_nested_tuplets(&[node_rest, node_unbeamed], 960, &policy) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(plan.get(1).is_some_and(|v| v.show_bracket));
    assert!(plan.get(2).is_some_and(|v| v.show_bracket));
    assert_eq!(plan.total_bracket_count, 2);
}

#[test]
fn below_placement_stacks_downward_without_overlap() {
    let mut outer = sample_node(1, None, 3, 2, 0, 960, 0.0, 24.0);
    outer.stem_up = false;
    let mut inner = sample_node(2, Some(1), 5, 4, 0, 480, 2.0, 14.0);
    inner.stem_up = false;
    let policy = TupletDisplayPolicy::standard();
    let plan = match layout_nested_tuplets(&[outer, inner], 960, &policy) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    let o = match plan.get(1) {
        Some(v) => v,
        None => return assert!(false, "缺失外层节点"),
    };
    let i = match plan.get(2) {
        Some(v) => v,
        None => return assert!(false, "缺失内层节点"),
    };
    assert_eq!(o.placement, TupletPlacement::Below);
    assert_eq!(i.placement, TupletPlacement::Below);
    assert!(o.hook_direction < 0.0);
    assert!(o.bounds.min_y >= i.bounds.max_y + policy.vertical_stack_gap_sp - 1e-6);
    assert_eq!(plan.overlap_count(), 0);
}

#[test]
fn slope_is_clamped_to_policy_limit() {
    let mut node = sample_node(1, None, 3, 2, 0, 960, 0.0, 10.0);
    node.beam_slope = Some(1.5);
    let policy = TupletDisplayPolicy::standard();
    let plan = match layout_nested_tuplets(&[node], 960, &policy) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    let item = match plan.get(1) {
        Some(v) => v,
        None => return assert!(false, "缺失节点 1"),
    };
    assert!((item.bracket_slope - policy.max_abs_slope).abs() < 1e-9);
}

#[test]
fn ratio_with_note_name_formats_expected_symbol() {
    let mut node = sample_node(1, None, 7, 4, 0, 960, 0.0, 18.0);
    node.unit_kind = NoteUnitKind::Sixteenth;
    node.number_style_override = Some(TupletNumberStyle::RatioWithNoteName);
    let policy = TupletDisplayPolicy::standard();
    let plan = match layout_nested_tuplets(&[node], 960, &policy) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    let item = match plan.get(1) {
        Some(v) => v,
        None => return assert!(false, "缺失节点 1"),
    };
    assert_eq!(item.label_text, "7:4♬");
    assert!(item.gap_end_x_sp > item.gap_start_x_sp);
}

#[test]
fn sibling_overlap_is_resolved_with_zero_final_intersections() {
    let a = sample_node(1, None, 3, 2, 0, 480, 0.0, 10.0);
    let b = sample_node(2, None, 5, 4, 240, 480, 5.0, 15.0);
    let policy = TupletDisplayPolicy::standard();
    let plan = match layout_nested_tuplets(&[a, b], 960, &policy) {
        Ok(p) => p,
        Err(e) => return assert!(false, "{e}"),
    };
    assert!(plan.collision_adjustments >= 1);
    assert_eq!(plan.overlap_count(), 0);
}

#[test]
fn rejects_cycle_depth_overflow_and_parent_boundary_violation() {
    let policy = TupletDisplayPolicy::standard();

    let cycle = vec![
        sample_node(1, Some(2), 3, 2, 0, 960, 0.0, 10.0),
        sample_node(2, Some(1), 3, 2, 0, 960, 0.0, 10.0),
    ];
    let err_cycle = layout_nested_tuplets(&cycle, 960, &policy);
    assert!(matches!(
        err_cycle,
        Err(NestedTupletError::CycleDetected { .. })
    ));

    let mut narrow_policy = TupletDisplayPolicy::standard();
    narrow_policy.max_nesting_depth = 1;
    let deep = vec![
        sample_node(1, None, 3, 2, 0, 960, 0.0, 20.0),
        sample_node(2, Some(1), 3, 2, 0, 480, 1.0, 12.0),
        sample_node(3, Some(2), 3, 2, 0, 240, 2.0, 8.0),
    ];
    let err_depth = layout_nested_tuplets(&deep, 960, &narrow_policy);
    assert!(matches!(
        err_depth,
        Err(NestedTupletError::DepthExceeded { .. })
    ));

    let out_of_span = vec![
        sample_node(1, None, 3, 2, 0, 480, 0.0, 20.0),
        sample_node(2, Some(1), 3, 2, 240, 480, 2.0, 12.0),
    ];
    let err_span = layout_nested_tuplets(&out_of_span, 960, &policy);
    assert!(matches!(
        err_span,
        Err(NestedTupletError::SpanOutOfParent { .. })
    ));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = NestedTupletError::SpanOutOfParent {
        node_id: 7,
        parent_id: 3,
    };
    let text = format!("{err}");
    assert!(text.contains("连音节点 7"));
    assert!(text.contains("父节点 3"));
}

#[test]
fn ratio_validation_and_fractional_rounding_work() {
    assert!(matches!(
        TupletRatio::new(0, 2),
        Err(NestedTupletError::ZeroActualNotes { .. })
    ));
    assert!(matches!(
        TupletRatio::new(3, 0),
        Err(NestedTupletError::ZeroNormalNotes { .. })
    ));
    let r = match TupletRatio::new(6, 4) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(
        r.reduced(),
        TupletRatio {
            actual_notes: 3,
            normal_notes: 2
        }
    );
    assert_eq!(r.duration_factor(), (2, 3));
    let rounded = match r.apply_to_ticks_rounded(480, 1) {
        Ok(v) => v,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(rounded, 320);
}
