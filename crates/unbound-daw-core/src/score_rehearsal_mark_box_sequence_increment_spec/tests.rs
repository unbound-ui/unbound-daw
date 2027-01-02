use super::{
    CrossSystemAlignmentMode, LayoutObstacle, ObstacleKind, RectSp, RehearsalBoxShape,
    RehearsalBoxStyle, RehearsalHorizontalAlignment, RehearsalMarkAnchor,
    RehearsalMarkLayoutConfig, RehearsalMarkSpecError, RehearsalSequenceScheme, SystemMetrics,
    build_rehearsal_mark_layout, format_sequence_label, insert_anchor_and_renumber,
    measure_box_dimensions, remove_anchor_and_renumber, verify_layout_invariants,
};

fn sample_systems() -> Vec<SystemMetrics> {
    vec![
        SystemMetrics {
            system_index: 0,
            staff_top_y_sp: 20.0,
            left_margin_x_sp: 0.0,
            right_margin_x_sp: 100.0,
            min_clearance_above_staff_sp: 2.0,
        },
        SystemMetrics {
            system_index: 1,
            staff_top_y_sp: 20.0,
            left_margin_x_sp: 0.0,
            right_margin_x_sp: 100.0,
            min_clearance_above_staff_sp: 2.0,
        },
    ]
}

fn make_anchor(id: &str, bar: u32, sys: u32, x: f64) -> RehearsalMarkAnchor {
    RehearsalMarkAnchor {
        mark_id: id.to_string(),
        measure_number: bar,
        system_index: sys,
        barline_x_sp: x,
        custom_label: None,
        manual_offset_y_sp: 0.0,
        preferred_alignment: RehearsalHorizontalAlignment::BarlineCentered,
        locked_label: false,
    }
}

#[test]
fn alphabetic_sequence_skips_i_and_o_and_rolls_to_double_letters()
-> Result<(), RehearsalMarkSpecError> {
    let scheme = RehearsalSequenceScheme::Alphabetic {
        start_index: 0,
        step: 1,
        skip_i_and_o: true,
        uppercase: true,
    };
    assert_eq!(format_sequence_label(&scheme, 0, 1)?, "A");
    assert_eq!(format_sequence_label(&scheme, 7, 1)?, "H");
    assert_eq!(format_sequence_label(&scheme, 8, 1)?, "J");
    assert_eq!(format_sequence_label(&scheme, 13, 1)?, "P");
    assert_eq!(format_sequence_label(&scheme, 23, 1)?, "Z");
    assert_eq!(format_sequence_label(&scheme, 24, 1)?, "AA");
    assert_eq!(format_sequence_label(&scheme, 25, 1)?, "AB");

    let lower = RehearsalSequenceScheme::Alphabetic {
        start_index: 0,
        step: 1,
        skip_i_and_o: false,
        uppercase: false,
    };
    assert_eq!(format_sequence_label(&lower, 8, 1)?, "i");
    assert_eq!(format_sequence_label(&lower, 14, 1)?, "o");
    Ok(())
}

#[test]
fn numeric_and_measure_number_sequences_increment_cleanly() -> Result<(), RehearsalMarkSpecError> {
    let numeric = RehearsalSequenceScheme::Numeric {
        start_number: 10,
        step: 5,
    };
    assert_eq!(format_sequence_label(&numeric, 0, 1)?, "10");
    assert_eq!(format_sequence_label(&numeric, 2, 1)?, "20");

    let measure_scheme = RehearsalSequenceScheme::MeasureNumber {
        prefix: "m.".to_string(),
        suffix: "".to_string(),
    };
    assert_eq!(format_sequence_label(&measure_scheme, 0, 17)?, "m.17");
    assert_eq!(format_sequence_label(&measure_scheme, 4, 33)?, "m.33");
    Ok(())
}

#[test]
fn box_dimensions_respect_shape_variants() -> Result<(), RehearsalMarkSpecError> {
    let rect_style = RehearsalBoxStyle {
        shape: RehearsalBoxShape::Rectangle,
        ..RehearsalBoxStyle::default()
    };
    let (rw, rh, tw, th) = measure_box_dimensions("A", &rect_style)?;
    assert!(rw >= rect_style.min_width_sp);
    assert!(rh >= rect_style.min_height_sp);
    assert!(tw > 0.0 && th > 0.0);

    let circle_style = RehearsalBoxStyle {
        shape: RehearsalBoxShape::Circle,
        ..RehearsalBoxStyle::default()
    };
    let (cw, ch, _, _) = measure_box_dimensions("AA", &circle_style)?;
    assert!((cw - ch).abs() < 1e-6);

    let oval_style = RehearsalBoxStyle {
        shape: RehearsalBoxShape::Oval,
        ..RehearsalBoxStyle::default()
    };
    let (ow, oh, _, _) = measure_box_dimensions("B", &oval_style)?;
    assert!(ow > rw);
    assert!(oh >= oval_style.min_height_sp);

    let none_style = RehearsalBoxStyle {
        shape: RehearsalBoxShape::None,
        ..RehearsalBoxStyle::default()
    };
    let (nw, _, _, _) = measure_box_dimensions("ABCD", &none_style)?;
    let (rounded_w, _, _, _) = measure_box_dimensions(
        "ABCD",
        &RehearsalBoxStyle {
            shape: RehearsalBoxShape::RoundedRectangle,
            ..RehearsalBoxStyle::default()
        },
    )?;
    assert!(nw < rounded_w);

    let (uw, uh, _, _) = measure_box_dimensions(
        "C",
        &RehearsalBoxStyle {
            shape: RehearsalBoxShape::Underline,
            ..RehearsalBoxStyle::default()
        },
    )?;
    assert!(uw >= 2.8 && uh >= 2.8);
    Ok(())
}

#[test]
fn rect_sp_geometry_helpers_are_consistent() {
    let r = RectSp {
        left: 2.0,
        bottom: 4.0,
        right: 8.0,
        top: 10.0,
    };
    assert!(r.is_valid());
    assert!((r.width() - 6.0).abs() < 1e-6);
    assert!((r.height() - 6.0).abs() < 1e-6);
    assert!((r.center_x() - 5.0).abs() < 1e-6);
    assert!((r.center_y() - 7.0).abs() < 1e-6);
    let expanded = r.expanded(1.0, 2.0);
    assert!((expanded.width() - 8.0).abs() < 1e-6);
    assert!((expanded.height() - 10.0).abs() < 1e-6);
    let shifted = r.translate(3.0, -1.0);
    assert!((shifted.center_x() - 8.0).abs() < 1e-6);
    assert!(r.intersects(&shifted));
    assert!(r.overlap_area(&shifted) > 0.0);
}

#[test]
fn insert_and_remove_anchors_renumber_automatically() -> Result<(), RehearsalMarkSpecError> {
    let systems = sample_systems();
    let config = RehearsalMarkLayoutConfig::default();
    let initial = vec![
        make_anchor("m_17", 17, 0, 40.0),
        make_anchor("m_33", 33, 1, 20.0),
    ];

    let after_insert = insert_anchor_and_renumber(
        &initial,
        make_anchor("m_9", 9, 0, 15.0),
        &[],
        &systems,
        &config,
    )?;
    assert_eq!(after_insert.marks.len(), 3);
    assert_eq!(after_insert.marks[0].label, "A");
    assert_eq!(after_insert.marks[1].label, "B");
    assert_eq!(after_insert.marks[2].label, "C");
    assert_eq!(
        after_insert.by_measure.get(&17).map(String::as_str),
        Some("m_17")
    );

    let mut with_m9 = initial;
    with_m9.push(make_anchor("m_9", 9, 0, 15.0));
    let after_remove = remove_anchor_and_renumber(&with_m9, "m_17", &[], &systems, &config)?;
    assert_eq!(after_remove.marks.len(), 2);
    assert_eq!(after_remove.marks[0].label, "A");
    assert_eq!(after_remove.marks[1].label, "B");
    verify_layout_invariants(&after_remove, &systems, &config)?;
    Ok(())
}

#[test]
fn locked_custom_label_is_preserved_without_consuming_sequence()
-> Result<(), RehearsalMarkSpecError> {
    let systems = sample_systems();
    let config = RehearsalMarkLayoutConfig::default();
    let anchors = vec![
        make_anchor("first", 5, 0, 15.0),
        RehearsalMarkAnchor {
            mark_id: "coda_mark".to_string(),
            measure_number: 12,
            system_index: 0,
            barline_x_sp: 45.0,
            custom_label: Some("CODA".to_string()),
            manual_offset_y_sp: 0.0,
            preferred_alignment: RehearsalHorizontalAlignment::LeftAlignedToBarline,
            locked_label: true,
        },
        RehearsalMarkAnchor {
            mark_id: "third".to_string(),
            measure_number: 20,
            system_index: 1,
            barline_x_sp: 20.0,
            custom_label: Some("OLD".to_string()),
            manual_offset_y_sp: 0.0,
            preferred_alignment: RehearsalHorizontalAlignment::RightAlignedToBarline,
            locked_label: false,
        },
    ];

    let report = build_rehearsal_mark_layout(&anchors, &[], &systems, &config)?;
    assert_eq!(report.marks[0].label, "A");
    assert_eq!(report.marks[1].label, "CODA");
    assert_eq!(report.marks[2].label, "B");
    verify_layout_invariants(&report, &systems, &config)?;
    Ok(())
}

#[test]
fn obstacle_collision_lifts_mark_and_aligns_system_baseline() -> Result<(), RehearsalMarkSpecError>
{
    let systems = sample_systems();
    let config = RehearsalMarkLayoutConfig {
        system_alignment: CrossSystemAlignmentMode::PerSystemUniformBaseline,
        ..RehearsalMarkLayoutConfig::default()
    };
    let anchors = vec![
        make_anchor("a", 1, 0, 15.0),
        make_anchor("b", 5, 0, 60.0),
        make_anchor("c", 9, 1, 20.0),
    ];
    let obstacles = vec![
        LayoutObstacle {
            obstacle_id: "chord_1".to_string(),
            system_index: 0,
            kind: ObstacleKind::ChordSymbol,
            bounds: RectSp {
                left: 12.0,
                bottom: 21.0,
                right: 20.0,
                top: 25.5,
            },
            priority: 10,
        },
        LayoutObstacle {
            obstacle_id: "tempo_1".to_string(),
            system_index: 0,
            kind: ObstacleKind::TempoText,
            bounds: RectSp {
                left: 55.0,
                bottom: 20.5,
                right: 68.0,
                top: 23.0,
            },
            priority: 8,
        },
    ];

    let report = build_rehearsal_mark_layout(&anchors, &obstacles, &systems, &config)?;
    assert!(report.total_collisions_detected >= 1);
    assert_eq!(
        report.total_collisions_detected,
        report.total_collisions_resolved
    );
    assert!(report.total_residual_overlap_sp2 < 1e-6);

    let mark_a = &report.marks[0];
    let mark_b = &report.marks[1];
    let mark_c = &report.marks[2];
    assert!(mark_a.colliding_obstacle_ids.contains("chord_1"));
    assert!((mark_a.box_bounds.bottom - mark_b.box_bounds.bottom).abs() < 1e-6);
    assert!(mark_a.system_baseline_aligned);
    assert!(mark_b.system_baseline_aligned);
    assert!(mark_c.box_bounds.bottom < mark_a.box_bounds.bottom);
    verify_layout_invariants(&report, &systems, &config)?;
    Ok(())
}

#[test]
fn global_baseline_mode_aligns_across_all_systems() -> Result<(), RehearsalMarkSpecError> {
    let systems = sample_systems();
    let config = RehearsalMarkLayoutConfig {
        system_alignment: CrossSystemAlignmentMode::GlobalUniformBaseline,
        ..RehearsalMarkLayoutConfig::default()
    };
    let anchors = vec![make_anchor("s0", 1, 0, 15.0), make_anchor("s1", 9, 1, 20.0)];
    let obstacles = vec![LayoutObstacle {
        obstacle_id: "volta_1".to_string(),
        system_index: 1,
        kind: ObstacleKind::VoltaBracket,
        bounds: RectSp {
            left: 15.0,
            bottom: 21.5,
            right: 28.0,
            top: 27.0,
        },
        priority: 12,
    }];

    let report = build_rehearsal_mark_layout(&anchors, &obstacles, &systems, &config)?;
    let global_b = report.global_baseline_bottom_y_sp;
    assert!(global_b.is_some());
    assert!((report.marks[0].box_bounds.bottom - report.marks[1].box_bounds.bottom).abs() < 1e-6);
    verify_layout_invariants(&report, &systems, &config)?;
    Ok(())
}

#[test]
fn crowded_marks_push_apart_horizontally_without_overlap() -> Result<(), RehearsalMarkSpecError> {
    let systems = sample_systems();
    let config = RehearsalMarkLayoutConfig {
        system_alignment: CrossSystemAlignmentMode::LocalTightFit,
        min_horizontal_gap_sp: 1.0,
        ..RehearsalMarkLayoutConfig::default()
    };
    let anchors = vec![
        make_anchor("m1", 1, 0, 20.0),
        make_anchor("m2", 2, 0, 21.0),
        make_anchor("m3", 3, 0, 22.0),
    ];
    let report = build_rehearsal_mark_layout(&anchors, &[], &systems, &config)?;
    assert_eq!(report.total_mark_overlaps, 0);
    assert!(report.marks[1].horizontal_shift_sp > 0.0);
    assert!(report.marks[2].horizontal_shift_sp > 0.0);
    assert!(report.marks[1].box_bounds.left >= report.marks[0].box_bounds.right + 1.0 - 1e-6);
    verify_layout_invariants(&report, &systems, &config)?;
    Ok(())
}

#[test]
fn error_paths_return_simplified_chinese_messages() {
    let systems = sample_systems();
    let config = RehearsalMarkLayoutConfig::default();

    let empty_id_err =
        build_rehearsal_mark_layout(&[make_anchor(" ", 1, 0, 10.0)], &[], &systems, &config);
    assert!(matches!(
        empty_id_err,
        Err(RehearsalMarkSpecError::EmptyMarkId)
    ));

    let dup_bar_err = build_rehearsal_mark_layout(
        &[make_anchor("a", 4, 0, 10.0), make_anchor("b", 4, 0, 20.0)],
        &[],
        &systems,
        &config,
    );
    assert!(matches!(
        dup_bar_err,
        Err(RehearsalMarkSpecError::DuplicateMeasureAnchor(4))
    ));

    let dup_id_err = build_rehearsal_mark_layout(
        &[
            make_anchor("same", 1, 0, 10.0),
            make_anchor("same", 2, 0, 20.0),
        ],
        &[],
        &systems,
        &config,
    );
    assert!(matches!(
        dup_id_err,
        Err(RehearsalMarkSpecError::DuplicateMarkId(_))
    ));

    let bad_sys_err =
        build_rehearsal_mark_layout(&[make_anchor("a", 1, 9, 10.0)], &[], &systems, &config);
    assert!(matches!(
        bad_sys_err,
        Err(RehearsalMarkSpecError::InvalidSystemIndex {
            system_index: 9,
            system_count: 2
        })
    ));

    let bad_step_cfg = RehearsalMarkLayoutConfig {
        sequence: RehearsalSequenceScheme::Numeric {
            start_number: 1,
            step: 0,
        },
        ..RehearsalMarkLayoutConfig::default()
    };
    let bad_step_err = build_rehearsal_mark_layout(&[], &[], &systems, &bad_step_cfg);
    assert!(matches!(
        bad_step_err,
        Err(RehearsalMarkSpecError::InvalidStep(0))
    ));

    let missing_rm_err = remove_anchor_and_renumber(
        &[make_anchor("a", 1, 0, 10.0)],
        "missing",
        &[],
        &systems,
        &config,
    );
    assert!(matches!(
        missing_rm_err,
        Err(RehearsalMarkSpecError::MarkNotFound(_))
    ));

    let bad_obs = LayoutObstacle {
        obstacle_id: "bad".to_string(),
        system_index: 0,
        kind: ObstacleKind::DynamicMark,
        bounds: RectSp {
            left: 5.0,
            right: 2.0,
            bottom: 0.0,
            top: 4.0,
        },
        priority: 1,
    };
    let bad_obs_err = build_rehearsal_mark_layout(&[], &[bad_obs], &systems, &config);
    assert!(matches!(
        bad_obs_err,
        Err(RehearsalMarkSpecError::InvalidObstacleBounds(_))
    ));

    let mut non_zh_count = 0usize;
    let samples = vec![
        RehearsalMarkSpecError::EmptyMarkId,
        RehearsalMarkSpecError::DuplicateMarkId("x".to_string()),
        RehearsalMarkSpecError::DuplicateMeasureAnchor(1),
        RehearsalMarkSpecError::InvalidMeasureNumber(0),
        RehearsalMarkSpecError::InvalidSystemIndex {
            system_index: 3,
            system_count: 1,
        },
        RehearsalMarkSpecError::InvalidPadding("p".to_string()),
        RehearsalMarkSpecError::InvalidBorderWidth("b".to_string()),
        RehearsalMarkSpecError::InvalidMinGap("g".to_string()),
        RehearsalMarkSpecError::InvalidFontScale("f".to_string()),
        RehearsalMarkSpecError::SequenceOverflow,
        RehearsalMarkSpecError::InvalidStep(0),
        RehearsalMarkSpecError::InvalidCollisionBudget(0),
        RehearsalMarkSpecError::NonFiniteMetric("m"),
        RehearsalMarkSpecError::EmptyDocument,
        RehearsalMarkSpecError::InvalidObstacleBounds("o".to_string()),
        RehearsalMarkSpecError::InvalidSystemBounds("s".to_string()),
        RehearsalMarkSpecError::MarkNotFound("n".to_string()),
        RehearsalMarkSpecError::InvalidBoxDimension("d".to_string()),
        RehearsalMarkSpecError::InvariantViolation("v".to_string()),
    ];
    for err in samples {
        let msg = err.to_string();
        if !msg.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)) {
            non_zh_count += 1;
        }
    }
    assert_eq!(non_zh_count, 0);
}

#[test]
fn validation_covers_remaining_obstacle_and_config_variants() {
    let systems = sample_systems();
    let cfg = RehearsalMarkLayoutConfig::default();
    let obstacles = vec![
        LayoutObstacle {
            obstacle_id: "slur".to_string(),
            system_index: 0,
            kind: ObstacleKind::SlurApex,
            bounds: RectSp {
                left: 0.0,
                bottom: 0.0,
                right: 1.0,
                top: 1.0,
            },
            priority: 1,
        },
        LayoutObstacle {
            obstacle_id: "stem".to_string(),
            system_index: 0,
            kind: ObstacleKind::NoteheadStem,
            bounds: RectSp {
                left: 2.0,
                bottom: 0.0,
                right: 3.0,
                top: 1.0,
            },
            priority: 1,
        },
        LayoutObstacle {
            obstacle_id: "lyric".to_string(),
            system_index: 0,
            kind: ObstacleKind::LyricLine,
            bounds: RectSp {
                left: 4.0,
                bottom: 0.0,
                right: 5.0,
                top: 1.0,
            },
            priority: 1,
        },
    ];
    assert!(build_rehearsal_mark_layout(&[], &obstacles, &systems, &cfg).is_ok());

    let non_renumber_cfg = RehearsalMarkLayoutConfig {
        renumber_on_insert: false,
        ..RehearsalMarkLayoutConfig::default()
    };
    let anchor_with_custom = RehearsalMarkAnchor {
        mark_id: "keep".to_string(),
        measure_number: 3,
        system_index: 0,
        barline_x_sp: 12.0,
        custom_label: Some("X1".to_string()),
        manual_offset_y_sp: 1.5,
        preferred_alignment: RehearsalHorizontalAlignment::BarlineCentered,
        locked_label: false,
    };
    let res = build_rehearsal_mark_layout(&[anchor_with_custom], &[], &systems, &non_renumber_cfg);
    assert!(matches!(res, Ok(report) if report.marks[0].label == "X1"));
}
