use super::*;

fn sample_measures() -> Vec<MeasureSpan> {
    vec![
        MeasureSpan {
            bar_index: 0,
            system_index: 0,
            x_start_sp: 0.0,
            x_end_sp: 12.0,
            staff_top_y_sp: 0.0,
            staff_height_sp: DEFAULT_STAFF_HEIGHT_SP,
        },
        MeasureSpan {
            bar_index: 1,
            system_index: 0,
            x_start_sp: 12.0,
            x_end_sp: 24.0,
            staff_top_y_sp: 0.0,
            staff_height_sp: DEFAULT_STAFF_HEIGHT_SP,
        },
        MeasureSpan {
            bar_index: 2,
            system_index: 1,
            x_start_sp: 0.0,
            x_end_sp: 14.0,
            staff_top_y_sp: 0.0,
            staff_height_sp: DEFAULT_STAFF_HEIGHT_SP,
        },
        MeasureSpan {
            bar_index: 3,
            system_index: 1,
            x_start_sp: 14.0,
            x_end_sp: 28.0,
            staff_top_y_sp: 0.0,
            staff_height_sp: DEFAULT_STAFF_HEIGHT_SP,
        },
    ]
}

#[test]
fn clamp_slur_height_enforces_bounds() {
    let config = SlurAvoidanceConfig::default();
    let short = clamp_slur_height(0.2, 0.55, 1.80, &config);
    let mid = clamp_slur_height(6.0, 0.55, 1.80, &config);
    let long = clamp_slur_height(40.0, 0.55, 1.80, &config);
    assert!((short - 0.55).abs() < 1e-4);
    assert!(mid > 0.55 && mid < 1.80);
    assert!((long - 1.80).abs() < 1e-4);
}

#[test]
fn slur_lifts_to_avoid_stem_and_staff_line_obstacles() -> Result<(), DynamicsSlurError> {
    let config = SlurAvoidanceConfig::default();
    let measures = sample_measures();
    let mut obstacles = build_staff_line_obstacles(
        0,
        0,
        0.0,
        24.0,
        0.0,
        STAFF_SPACE_SP,
        DEFAULT_STAFF_LINE_THICKNESS_SP,
        100,
    );
    obstacles.push(ObstacleBox {
        id: 200,
        staff_index: 0,
        system_index: 0,
        kind: ObstacleKind::Stem,
        rect: RectSp::new(5.9, -0.5, 0.12, 2.0),
    });

    let req = SlurRequest {
        id: 1,
        staff_index: 0,
        kind: SlurKind::Slur,
        placement: SlurPlacement::Above,
        start_system: 0,
        end_system: 0,
        start_x_sp: 2.0,
        start_y_sp: 0.4,
        end_x_sp: 10.0,
        end_y_sp: 0.4,
        min_height_sp: DEFAULT_MIN_SLUR_HEIGHT_SP,
        max_height_sp: DEFAULT_MAX_SLUR_HEIGHT_SP,
    };

    let segments = solve_slurs(&[req], &measures, &obstacles, &config)?;
    assert_eq!(segments.len(), 1);
    let seg = segments[0];
    assert!(seg.iterations_used >= 1);
    assert!(seg.arch_height_sp > clamp_slur_height(8.0, 0.55, 1.80, &config));
    assert!(seg.arch_height_sp <= config.max_lifted_slur_height_sp);
    assert_eq!(seg.collided_obstacle_count, 0);
    Ok(())
}

#[test]
fn cross_system_slur_splits_with_open_ends() -> Result<(), DynamicsSlurError> {
    let config = SlurAvoidanceConfig::default();
    let measures = sample_measures();
    let req = SlurRequest {
        id: 7,
        staff_index: 0,
        kind: SlurKind::Tie,
        placement: SlurPlacement::Below,
        start_system: 0,
        end_system: 1,
        start_x_sp: 20.0,
        start_y_sp: 3.0,
        end_x_sp: 4.0,
        end_y_sp: 3.0,
        min_height_sp: DEFAULT_MIN_SLUR_HEIGHT_SP,
        max_height_sp: DEFAULT_MAX_SLUR_HEIGHT_SP,
    };

    let segments = solve_slurs(&[req], &measures, &[], &config)?;
    assert_eq!(segments.len(), 2);
    assert!(!segments[0].open_left);
    assert!(segments[0].open_right);
    assert!((segments[0].bezier.p3.x - (24.0 + config.system_break_outgoing_sp)).abs() < 1e-4);
    assert!(segments[1].open_left);
    assert!(!segments[1].open_right);
    assert!((segments[1].bezier.p0.x - (-config.system_break_incoming_sp)).abs() < 1e-4);
    Ok(())
}

#[test]
fn cross_bar_hairpin_aligns_baseline_and_splits_across_systems() -> Result<(), DynamicsSlurError> {
    let config = SlurAvoidanceConfig::default();
    let measures = sample_measures();
    let obstacles = vec![ObstacleBox {
        id: 50,
        staff_index: 0,
        system_index: 0,
        kind: ObstacleKind::FlagOrBeam,
        rect: RectSp::new(4.0, 5.2, 6.0, 0.8),
    }];
    let dynamics = vec![
        DynamicAnchor {
            id: 1,
            staff_index: 0,
            bar_index: 0,
            tick: 0,
            anchor_x_sp: 2.0,
            level: DynamicLevel::P,
            custom_y_offset_sp: 0.0,
        },
        DynamicAnchor {
            id: 2,
            staff_index: 0,
            bar_index: 2,
            tick: 0,
            anchor_x_sp: 12.0,
            level: DynamicLevel::F,
            custom_y_offset_sp: 0.0,
        },
    ];
    let hairpins = vec![HairpinSpan {
        id: 10,
        staff_index: 0,
        direction: HairpinDirection::Crescendo,
        start_bar: 0,
        start_tick: 0,
        start_x_sp: 2.1,
        end_bar: 2,
        end_tick: 960,
        end_x_sp: 11.9,
        start_aperture_half_sp: 0.05,
        end_aperture_half_sp: DEFAULT_HAIRPIN_APERTURE_HALF_SP,
        baseline_offset_sp: 0.0,
    }];

    let layout =
        solve_dynamics_and_slurs(&measures, &dynamics, &hairpins, &[], &obstacles, &config)?;
    assert_eq!(layout.dynamics.len(), 2);
    assert_eq!(layout.hairpins.len(), 2);

    let d0 = layout.dynamics[0];
    let h0 = layout.hairpins[0];
    let d1 = layout.dynamics[1];
    let h1 = layout.hairpins[1];

    assert!((d0.y_sp - h0.y_center_sp).abs() < 1e-4);
    assert!(d0.collision_shifted_sp > 0.0);
    assert!(h0.x_start_sp >= d0.rect.right() + config.dynamic_hairpin_gap_sp - 1e-4);
    assert!(!h0.open_left && h0.open_right);

    assert!((d1.y_sp - h1.y_center_sp).abs() < 1e-4);
    assert!(h1.x_end_sp <= d1.rect.x - config.dynamic_hairpin_gap_sp + 1e-4);
    assert!(h1.open_left && !h1.open_right);
    assert!(h0.right_half_height_sp > h0.left_half_height_sp);
    assert!(h1.right_half_height_sp > h1.left_half_height_sp);
    Ok(())
}

#[test]
fn validation_returns_chinese_error_messages() {
    let mut bad_config = SlurAvoidanceConfig::default();
    bad_config.min_slur_height_sp = -1.0;
    let err = validate_config(&bad_config);
    assert!(err.is_err());
    if let Err(msg) = err {
        let rendered = msg.to_string();
        assert!(rendered.contains("取值范围非法"));
    }

    let good_config = SlurAvoidanceConfig::default();
    let measures = sample_measures();
    let dup_dyn = vec![
        DynamicAnchor {
            id: 99,
            staff_index: 0,
            bar_index: 0,
            tick: 0,
            anchor_x_sp: 1.0,
            level: DynamicLevel::Mf,
            custom_y_offset_sp: 0.0,
        },
        DynamicAnchor {
            id: 99,
            staff_index: 0,
            bar_index: 1,
            tick: 0,
            anchor_x_sp: 13.0,
            level: DynamicLevel::Ff,
            custom_y_offset_sp: 0.0,
        },
    ];
    let dup_err = solve_dynamics_and_slurs(&measures, &dup_dyn, &[], &[], &[], &good_config);
    assert!(dup_err.is_err());
    if let Err(msg) = dup_err {
        assert!(msg.to_string().contains("重复标识"));
    }

    let unknown_bar = vec![DynamicAnchor {
        id: 1,
        staff_index: 0,
        bar_index: 999,
        tick: 0,
        anchor_x_sp: 1.0,
        level: DynamicLevel::P,
        custom_y_offset_sp: 0.0,
    }];
    let bar_err = solve_dynamics_and_slurs(&measures, &unknown_bar, &[], &[], &[], &good_config);
    assert!(bar_err.is_err());
    if let Err(msg) = bar_err {
        assert!(msg.to_string().contains("未找到小节索引"));
    }
}

#[test]
fn bezier_evaluation_and_bounds_stay_consistent() {
    let bez = build_slur_bezier(
        Point2d::new(0.0, 2.0),
        Point2d::new(10.0, 2.0),
        SlurPlacement::Above,
        1.2,
    );
    let mid = bez.evaluate(0.5);
    assert!((mid.x - 5.0).abs() < 1e-4);
    assert!(mid.y < 2.0);
    let rect = bez.bounding_rect(SLUR_SAMPLE_COUNT);
    assert!((rect.x - 0.0).abs() < 1e-4);
    assert!((rect.right() - 10.0).abs() < 1e-4);
    assert!(rect.y <= mid.y + 1e-4);
}
