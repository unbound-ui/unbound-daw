use super::{
    AnchorSpec, ObstacleEnvelope, ObstacleKind, SlurArchParams, SlurBreakRole, SlurSide,
    StemDirection, compute_anchor_point, detect_collisions, evaluate_bezier_y,
    layout_single_system_slur, layout_slur_with_system_breaks, map_span_to_arch_height,
    select_slur_side,
};
use std::collections::BTreeMap;

fn make_anchor(
    x_sp: f64,
    y_sp: f64,
    stem_direction: StemDirection,
    stem_tip_y_sp: Option<f64>,
    system_index: usize,
) -> AnchorSpec {
    AnchorSpec {
        x_sp,
        y_sp,
        stem_direction,
        stem_tip_y_sp,
        notehead_radius_sp: 0.5,
        system_index,
    }
}

#[test]
fn select_side_follows_stem_direction() {
    let up_a = make_anchor(0.0, 0.0, StemDirection::Up, Some(3.5), 0);
    let up_b = make_anchor(4.0, 0.5, StemDirection::Up, Some(4.0), 0);
    assert_eq!(select_slur_side(&up_a, &up_b, None), SlurSide::Below);

    let dn_a = make_anchor(0.0, 1.0, StemDirection::Down, Some(-2.5), 0);
    let dn_b = make_anchor(4.0, 0.5, StemDirection::Down, Some(-3.0), 0);
    assert_eq!(select_slur_side(&dn_a, &dn_b, None), SlurSide::Above);

    assert_eq!(select_slur_side(&up_a, &dn_b, None), SlurSide::Above);
    assert_eq!(
        select_slur_side(&up_a, &up_b, Some(SlurSide::Above)),
        SlurSide::Above
    );
}

#[test]
fn anchor_point_respects_stem_tip_and_offset() {
    let params = SlurArchParams::default();
    let up = make_anchor(1.0, 0.0, StemDirection::Up, Some(3.5), 0);
    let pt_above = compute_anchor_point(&up, SlurSide::Above, &params);
    assert!((pt_above.1 - (3.5 + params.anchor_offset_sp)).abs() < 1e-9);

    let pt_below = compute_anchor_point(&up, SlurSide::Below, &params);
    assert!((pt_below.1 - (-0.5 - params.anchor_offset_sp)).abs() < 1e-9);
}

#[test]
fn arch_height_maps_nonlinearly_and_clamps() {
    let params = SlurArchParams::default();
    let h_short = map_span_to_arch_height(2.0, &params);
    let h_mid = map_span_to_arch_height(8.0, &params);
    let h_long = map_span_to_arch_height(32.0, &params);
    let (h1, h2, h3) = match (h_short, h_mid, h_long) {
        (Ok(a), Ok(b), Ok(c)) => (a, b, c),
        _ => return assert!(false),
    };
    assert!(h1 < h2);
    assert!(h2 < h3);
    assert!((h2 - h1) > (h3 - h2) * 0.25);
    assert!(h3 <= params.max_height_sp);
}

#[test]
fn collision_lifting_clears_accidental_and_articulation() {
    let params = SlurArchParams::default();
    let start = make_anchor(0.0, 0.0, StemDirection::Down, Some(-3.0), 0);
    let end = make_anchor(10.0, 0.0, StemDirection::Down, Some(-3.0), 0);
    let obstacles = vec![
        ObstacleEnvelope {
            id: String::from("acc-1"),
            kind: ObstacleKind::Accidental,
            x_min_sp: 4.2,
            x_max_sp: 5.0,
            y_min_sp: 0.0,
            y_max_sp: 2.8,
            system_index: 0,
        },
        ObstacleEnvelope {
            id: String::from("art-1"),
            kind: ObstacleKind::Articulation,
            x_min_sp: 5.2,
            x_max_sp: 6.0,
            y_min_sp: 1.5,
            y_max_sp: 3.1,
            system_index: 0,
        },
    ];
    let result = layout_single_system_slur(
        &start,
        &end,
        &obstacles,
        None,
        &params,
        SlurBreakRole::Single,
    );
    let layout = match result {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!(layout.resolved);
    assert_eq!(layout.segments.len(), 1);
    let seg = &layout.segments[0];
    assert!(seg.lift_applied_sp > 0.0);
    assert!(seg.iterations_used > 0);
    assert!(layout.collided_ids.contains("acc-1"));
    assert!(layout.collided_ids.contains("art-1"));
    assert_eq!(
        layout.kind_hit_counts.get(&ObstacleKind::Accidental),
        Some(&1)
    );
    assert_eq!(
        layout.kind_hit_counts.get(&ObstacleKind::Articulation),
        Some(&1)
    );
    let remaining = detect_collisions(seg, &obstacles, params.clearance_sp, params.sample_count);
    assert!(remaining.is_empty());
    assert!(evaluate_bezier_y(seg, 0.5) >= 3.1 + params.clearance_sp - 1e-6);
}

#[test]
fn system_break_produces_start_middle_and_end_half_arches() {
    let params = SlurArchParams::default();
    let start = make_anchor(12.0, 0.0, StemDirection::Down, Some(-3.0), 0);
    let end = make_anchor(6.0, 0.5, StemDirection::Down, Some(-2.5), 2);
    let mut right_edges = BTreeMap::new();
    right_edges.insert(0, 20.0);
    right_edges.insert(1, 20.0);
    let mut left_edges = BTreeMap::new();
    left_edges.insert(1, 2.0);
    left_edges.insert(2, 2.0);
    let obstacles = vec![ObstacleEnvelope {
        id: String::from("note-sys1"),
        kind: ObstacleKind::NoteHead,
        x_min_sp: 9.0,
        x_max_sp: 10.5,
        y_min_sp: -0.5,
        y_max_sp: 4.2,
        system_index: 1,
    }];
    let result = layout_slur_with_system_breaks(
        &start,
        &end,
        &right_edges,
        &left_edges,
        &obstacles,
        None,
        &params,
    );
    let layout = match result {
        Ok(v) => v,
        Err(_) => return assert!(false),
    };
    assert!(layout.resolved);
    assert_eq!(layout.segments.len(), 3);
    assert_eq!(layout.segments[0].break_role, SlurBreakRole::StartHalf);
    assert_eq!(layout.segments[1].break_role, SlurBreakRole::MiddleSpan);
    assert_eq!(layout.segments[2].break_role, SlurBreakRole::EndHalf);
    assert!(layout.segments[0].end_x_sp > 20.0);
    assert!(layout.segments[2].start_x_sp < 2.0);
    assert!(layout.collided_ids.contains("note-sys1"));
    assert!(layout.segments[1].lift_applied_sp > 0.0);
}

#[test]
fn invalid_inputs_return_chinese_errors() {
    let params = SlurArchParams::default();
    let start = make_anchor(5.0, 0.0, StemDirection::Up, None, 0);
    let end = make_anchor(2.0, 0.0, StemDirection::Up, None, 0);
    let err = layout_single_system_slur(&start, &end, &[], None, &params, SlurBreakRole::Single);
    match err {
        Err(e) => assert!(e.to_string().contains("终点横向坐标")),
        Ok(_) => assert!(false),
    }

    let empty_edges = BTreeMap::new();
    let end_sys1 = make_anchor(4.0, 0.0, StemDirection::Up, None, 1);
    let err2 = layout_slur_with_system_breaks(
        &start,
        &end_sys1,
        &empty_edges,
        &empty_edges,
        &[],
        None,
        &params,
    );
    match err2 {
        Err(e) => assert!(e.to_string().contains("右边界坐标")),
        Ok(_) => assert!(false),
    }
}
