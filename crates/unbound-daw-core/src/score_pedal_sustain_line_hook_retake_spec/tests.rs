use super::{
    ObstacleBox, PedalActionKind, PedalEvent, PedalLineStyleConfig, PedalRenderStyle,
    PedalSystemSpan, PedalType, PedalValidationError, build_pedal_line_layout, clamp_retake_width,
    compute_system_baseline_y, pedal_continuation_label_text, pedal_label_text,
    validate_pedal_events, validate_system_spans,
};

fn single_system() -> Vec<PedalSystemSpan> {
    vec![PedalSystemSpan {
        system_index: 0,
        start_tick: 0,
        end_tick: 3840,
        left_x_sp: 0.0,
        right_x_sp: 48.0,
        bottom_staff_y_sp: 4.0,
    }]
}

#[test]
fn default_config_is_valid_and_rejects_out_of_range() {
    let cfg = PedalLineStyleConfig::default();
    assert!(cfg.validate().is_ok());

    let mut bad_thickness = cfg;
    bad_thickness.line_thickness_sp = 0.01;
    assert!(matches!(
        bad_thickness.validate(),
        Err(PedalValidationError::InvalidRange {
            field: "line_thickness_sp",
            ..
        })
    ));

    let mut non_finite = cfg;
    non_finite.hook_height_sp = f64::NAN;
    assert!(matches!(
        non_finite.validate(),
        Err(PedalValidationError::NonFiniteMetric {
            field: "hook_height_sp"
        })
    ));
}

#[test]
fn label_texts_match_pedal_types() {
    assert_eq!(pedal_label_text(PedalType::Sustain), "Ped.");
    assert_eq!(pedal_label_text(PedalType::Sostenuto), "Sost.");
    assert_eq!(pedal_label_text(PedalType::UnaCorda), "una corda");
    assert_eq!(pedal_continuation_label_text(PedalType::Sustain), "(Ped.)");
    assert_eq!(
        pedal_continuation_label_text(PedalType::Sostenuto),
        "(Sost.)"
    );
    assert_eq!(
        pedal_continuation_label_text(PedalType::UnaCorda),
        "(una corda)"
    );
}

#[test]
fn validate_events_catches_sequence_errors_in_chinese() {
    assert!(matches!(
        validate_pedal_events(&[]),
        Err(PedalValidationError::EmptyEvents)
    ));

    let orphan_retake = vec![PedalEvent {
        tick: 480,
        measure_index: 0,
        x_sp: 10.0,
        action: PedalActionKind::Retake,
        pedal_level: 1.0,
    }];
    let err = validate_pedal_events(&orphan_retake).err();
    assert_eq!(
        err,
        Some(PedalValidationError::RetakeWithoutActivePedal { tick: 480 })
    );
    if let Some(e) = err {
        assert!(e.to_string().contains("换踏板尖角"));
    }

    let unclosed = vec![PedalEvent {
        tick: 0,
        measure_index: 0,
        x_sp: 4.0,
        action: PedalActionKind::Depress,
        pedal_level: 1.0,
    }];
    assert_eq!(
        validate_pedal_events(&unclosed),
        Err(PedalValidationError::UnclosedPedalLine { start_tick: 0 })
    );

    let nested = vec![
        PedalEvent {
            tick: 0,
            measure_index: 0,
            x_sp: 4.0,
            action: PedalActionKind::Depress,
            pedal_level: 1.0,
        },
        PedalEvent {
            tick: 960,
            measure_index: 0,
            x_sp: 16.0,
            action: PedalActionKind::Depress,
            pedal_level: 1.0,
        },
    ];
    assert_eq!(
        validate_pedal_events(&nested),
        Err(PedalValidationError::NestedDepressWithoutLift { tick: 960 })
    );

    let bad_level = vec![PedalEvent {
        tick: 0,
        measure_index: 0,
        x_sp: 4.0,
        action: PedalActionKind::Depress,
        pedal_level: 1.2,
    }];
    assert!(matches!(
        validate_pedal_events(&bad_level),
        Err(PedalValidationError::InvalidPedalLevel { tick: 0, .. })
    ));
}

#[test]
fn validate_system_spans_catches_invalid_and_overlapping_spans() {
    assert_eq!(
        validate_system_spans(&[]),
        Err(PedalValidationError::EmptySystemSpans)
    );
    let overlapping = vec![
        PedalSystemSpan {
            system_index: 0,
            start_tick: 0,
            end_tick: 2000,
            left_x_sp: 0.0,
            right_x_sp: 40.0,
            bottom_staff_y_sp: 4.0,
        },
        PedalSystemSpan {
            system_index: 1,
            start_tick: 1500,
            end_tick: 3840,
            left_x_sp: 0.0,
            right_x_sp: 40.0,
            bottom_staff_y_sp: 4.0,
        },
    ];
    assert_eq!(
        validate_system_spans(&overlapping),
        Err(PedalValidationError::UnorderedSystemSpan {
            prev_system_index: 0,
            next_system_index: 1
        })
    );
}

#[test]
fn line_only_depress_retake_lift_produces_sharp_notch_and_hooks() {
    let cfg = PedalLineStyleConfig::default();
    let systems = single_system();
    let events = vec![
        PedalEvent {
            tick: 0,
            measure_index: 0,
            x_sp: 4.0,
            action: PedalActionKind::Depress,
            pedal_level: 1.0,
        },
        PedalEvent {
            tick: 1920,
            measure_index: 1,
            x_sp: 22.0,
            action: PedalActionKind::Retake,
            pedal_level: 1.0,
        },
        PedalEvent {
            tick: 3840,
            measure_index: 2,
            x_sp: 44.0,
            action: PedalActionKind::Lift,
            pedal_level: 0.0,
        },
    ];

    let layout = match build_pedal_line_layout(
        PedalType::Sustain,
        PedalRenderStyle::LineOnly,
        &events,
        &systems,
        &[],
        &cfg,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(layout.retake_count, 1);
    assert_eq!(layout.system_break_count, 0);
    assert_eq!(layout.total_polyline_count, 1);

    let sys = match layout.systems.get(&0) {
        Some(v) => v,
        None => {
            assert!(false, "missing system 0");
            return;
        }
    };

    assert!(!sys.continued_from_prev);
    assert!(!sys.continued_to_next);
    assert_eq!(sys.glyphs.len(), 0);
    assert_eq!(sys.retakes.len(), 1);
    assert_eq!(sys.measures_covered.len(), 3);

    let pts = &sys.polylines[0].points;
    assert_eq!(pts.len(), 7);
    assert!(pts[0].y_sp < pts[1].y_sp);
    assert!(pts[3].y_sp < pts[2].y_sp);
    assert!(pts[3].y_sp < pts[4].y_sp);
    assert!(pts[6].y_sp < pts[5].y_sp);
}

#[test]
fn ped_line_and_star_and_ped_render_matching_glyphs() {
    let cfg = PedalLineStyleConfig::default();
    let systems = single_system();
    let events = vec![
        PedalEvent {
            tick: 0,
            measure_index: 0,
            x_sp: 3.0,
            action: PedalActionKind::Depress,
            pedal_level: 1.0,
        },
        PedalEvent {
            tick: 1920,
            measure_index: 1,
            x_sp: 20.0,
            action: PedalActionKind::Retake,
            pedal_level: 1.0,
        },
        PedalEvent {
            tick: 3840,
            measure_index: 1,
            x_sp: 40.0,
            action: PedalActionKind::Lift,
            pedal_level: 0.0,
        },
    ];

    let ped_line = match build_pedal_line_layout(
        PedalType::Sustain,
        PedalRenderStyle::PedLine,
        &events,
        &systems,
        &[],
        &cfg,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let sys_ped = &ped_line.systems[&0];
    assert_eq!(sys_ped.glyphs.len(), 1);
    assert_eq!(sys_ped.glyphs[0].text, "Ped.");
    assert_eq!(sys_ped.polylines.len(), 1);

    let star_ped = match build_pedal_line_layout(
        PedalType::Sustain,
        PedalRenderStyle::StarAndPed,
        &events,
        &systems,
        &[],
        &cfg,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let sys_star = &star_ped.systems[&0];
    assert_eq!(sys_star.glyphs.len(), 4);
    assert_eq!(sys_star.glyphs[0].text, "Ped.");
    assert_eq!(sys_star.glyphs[1].text, "*");
    assert_eq!(sys_star.glyphs[2].text, "Ped.");
    assert_eq!(sys_star.glyphs[3].text, "*");
    assert_eq!(sys_star.polylines.len(), 0);
}

#[test]
fn multi_system_pedal_line_splits_with_continuation_labels() {
    let cfg = PedalLineStyleConfig::default();
    let systems = vec![
        PedalSystemSpan {
            system_index: 0,
            start_tick: 0,
            end_tick: 1920,
            left_x_sp: 2.0,
            right_x_sp: 40.0,
            bottom_staff_y_sp: 4.0,
        },
        PedalSystemSpan {
            system_index: 1,
            start_tick: 1921,
            end_tick: 3840,
            left_x_sp: 2.0,
            right_x_sp: 40.0,
            bottom_staff_y_sp: 4.0,
        },
        PedalSystemSpan {
            system_index: 2,
            start_tick: 3841,
            end_tick: 5760,
            left_x_sp: 2.0,
            right_x_sp: 40.0,
            bottom_staff_y_sp: 4.0,
        },
    ];
    let events = vec![
        PedalEvent {
            tick: 240,
            measure_index: 0,
            x_sp: 6.0,
            action: PedalActionKind::Depress,
            pedal_level: 1.0,
        },
        PedalEvent {
            tick: 5200,
            measure_index: 5,
            x_sp: 34.0,
            action: PedalActionKind::Lift,
            pedal_level: 0.0,
        },
    ];

    let layout = match build_pedal_line_layout(
        PedalType::Sustain,
        PedalRenderStyle::PedLine,
        &events,
        &systems,
        &[],
        &cfg,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    assert_eq!(layout.systems.len(), 3);
    assert_eq!(layout.system_break_count, 2);

    assert!(!layout.systems[&0].continued_from_prev);
    assert!(layout.systems[&0].continued_to_next);
    assert_eq!(layout.systems[&0].glyphs[0].text, "Ped.");

    assert!(layout.systems[&1].continued_from_prev);
    assert!(layout.systems[&1].continued_to_next);
    assert_eq!(layout.systems[&1].glyphs[0].text, "(Ped.)");

    assert!(layout.systems[&2].continued_from_prev);
    assert!(!layout.systems[&2].continued_to_next);
    assert_eq!(layout.systems[&2].glyphs[0].text, "(Ped.)");
}

#[test]
fn obstacle_collision_pushes_baseline_down_below_low_notes_and_dynamics() {
    let cfg = PedalLineStyleConfig::default();
    let span = single_system()[0];
    let obstacles = vec![
        ObstacleBox {
            system_index: 0,
            left_sp: 8.0,
            right_sp: 14.0,
            top_sp: 3.0,
            bottom_sp: 7.5,
            label: "低音加线".to_string(),
        },
        ObstacleBox {
            system_index: 1,
            left_sp: 8.0,
            right_sp: 14.0,
            top_sp: 3.0,
            bottom_sp: 20.0,
            label: "其他谱行忽略".to_string(),
        },
    ];

    let y = compute_system_baseline_y(&span, &obstacles, &cfg, 0.0, 48.0);
    let target_min = 7.5 + cfg.collision_padding_sp + cfg.hook_height_sp;
    assert!((y - target_min).abs() < 1e-9);
}

#[test]
fn clamp_retake_width_prevents_overlap_with_neighbors() {
    let (left, right) = clamp_retake_width(1.6, 10.0, 10.3, 10.7, 0.1);
    assert!(left > 10.0);
    assert!(right < 10.7);
    assert!(left < 10.3);
    assert!(right > 10.3);
}

#[test]
fn half_pedal_shifts_line_upward_smoothly() {
    let cfg = PedalLineStyleConfig::default();
    let systems = single_system();
    let events = vec![
        PedalEvent {
            tick: 0,
            measure_index: 0,
            x_sp: 4.0,
            action: PedalActionKind::Depress,
            pedal_level: 1.0,
        },
        PedalEvent {
            tick: 960,
            measure_index: 0,
            x_sp: 18.0,
            action: PedalActionKind::HalfPedal,
            pedal_level: 0.4,
        },
        PedalEvent {
            tick: 1920,
            measure_index: 1,
            x_sp: 36.0,
            action: PedalActionKind::Lift,
            pedal_level: 0.0,
        },
    ];

    let layout = match build_pedal_line_layout(
        PedalType::Sustain,
        PedalRenderStyle::LineOnly,
        &events,
        &systems,
        &[],
        &cfg,
    ) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };

    let pts = &layout.systems[&0].polylines[0].points;
    let full_y = pts[1].y_sp;
    let half_y = pts[3].y_sp;
    assert!(half_y < full_y);
}
