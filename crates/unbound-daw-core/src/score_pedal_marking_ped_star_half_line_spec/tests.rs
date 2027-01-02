use super::{
    AvoidanceObstacle, ObstacleCategory, PedalAction, PedalBoundaryMode, PedalKind,
    PedalLayoutConfig, PedalNotationStyle, PedalPoint, PedalSegmentPrimitive, PedalSpan,
    PedalSpecError, SystemSpanMetrics, resolve_pedal_layout,
};

fn sample_systems() -> Vec<SystemSpanMetrics> {
    vec![
        SystemSpanMetrics {
            system_index: 0,
            start_tick: 0,
            end_tick: 3840,
            content_left_x_sp: 4.0,
            content_right_x_sp: 60.0,
            bass_staff_bottom_y_sp: 12.0,
            min_clear_bottom_y_sp: 12.0,
        },
        SystemSpanMetrics {
            system_index: 1,
            start_tick: 3840,
            end_tick: 7680,
            content_left_x_sp: 4.0,
            content_right_x_sp: 60.0,
            bass_staff_bottom_y_sp: 12.0,
            min_clear_bottom_y_sp: 12.5,
        },
    ]
}

#[test]
fn single_system_mixed_ped_line_with_retake_notch() {
    let systems = sample_systems();
    let spans = vec![PedalSpan {
        id: 1,
        kind: PedalKind::Sustain,
        style: PedalNotationStyle::MixedPedLine,
        start_tick: 0,
        end_tick: 1920,
        events: vec![
            PedalPoint {
                tick: 0,
                system_index: 0,
                measure_index: 0,
                x_sp: 8.0,
                action: PedalAction::Press,
            },
            PedalPoint {
                tick: 960,
                system_index: 0,
                measure_index: 0,
                x_sp: 20.0,
                action: PedalAction::RetakeNotch,
            },
            PedalPoint {
                tick: 1920,
                system_index: 0,
                measure_index: 0,
                x_sp: 34.0,
                action: PedalAction::Release,
            },
        ],
        label: String::new(),
    }];

    let res = resolve_pedal_layout(&spans, &systems, &[], &PedalLayoutConfig::default())
        .map_err(|e| e.to_string());
    assert!(res.is_ok());
    let Ok(layout) = res else {
        return;
    };
    assert_eq!(layout.fragments.len(), 1);
    assert_eq!(layout.report.system_break_splits, 0);
    assert_eq!(layout.report.remaining_overlaps, 0);
    let frag = &layout.fragments[0];
    assert_eq!(frag.start_mode, PedalBoundaryMode::ClosedStart);
    assert_eq!(frag.end_mode, PedalBoundaryMode::ClosedEnd);
    let has_notch = frag
        .primitives
        .iter()
        .any(|p| matches!(p, PedalSegmentPrimitive::RetakeNotch { .. }));
    let has_text = frag
        .primitives
        .iter()
        .any(|p| matches!(p, PedalSegmentPrimitive::TextSymbol { text, .. } if text == "Ped."));
    assert!(has_notch);
    assert!(has_text);
}

#[test]
fn cross_system_split_sets_continuation_boundaries() {
    let systems = sample_systems();
    let spans = vec![PedalSpan {
        id: 2,
        kind: PedalKind::Sustain,
        style: PedalNotationStyle::MixedPedLine,
        start_tick: 1920,
        end_tick: 5760,
        events: vec![
            PedalPoint {
                tick: 1920,
                system_index: 0,
                measure_index: 0,
                x_sp: 30.0,
                action: PedalAction::Press,
            },
            PedalPoint {
                tick: 3840,
                system_index: 1,
                measure_index: 1,
                x_sp: 10.0,
                action: PedalAction::HalfPedal { depth_ratio: 0.5 },
            },
            PedalPoint {
                tick: 5760,
                system_index: 1,
                measure_index: 1,
                x_sp: 40.0,
                action: PedalAction::Release,
            },
        ],
        label: String::new(),
    }];

    let res = resolve_pedal_layout(&spans, &systems, &[], &PedalLayoutConfig::default())
        .map_err(|e| e.to_string());
    assert!(res.is_ok());
    let Ok(layout) = res else {
        return;
    };
    assert_eq!(layout.fragments.len(), 2);
    assert_eq!(layout.report.system_break_splits, 1);
    assert_eq!(
        layout.fragments[0].end_mode,
        PedalBoundaryMode::OpenEndContinuation
    );
    assert_eq!(
        layout.fragments[1].start_mode,
        PedalBoundaryMode::OpenStartContinuation
    );
    let cont_has_paren = layout.fragments[1]
        .primitives
        .iter()
        .any(|p| matches!(p, PedalSegmentPrimitive::TextSymbol { text, .. } if text == "(Ped.)"));
    let cont_has_half = layout.fragments[1]
        .primitives
        .iter()
        .any(|p| matches!(p, PedalSegmentPrimitive::HalfPedalSymbol { .. }));
    assert!(cont_has_paren);
    assert!(cont_has_half);
}

#[test]
fn obstacle_collision_pushes_baseline_down_and_aligns_system() {
    let systems = sample_systems();
    let spans = vec![
        PedalSpan {
            id: 10,
            kind: PedalKind::Sustain,
            style: PedalNotationStyle::TextPedStar,
            start_tick: 0,
            end_tick: 960,
            events: vec![
                PedalPoint {
                    tick: 0,
                    system_index: 0,
                    measure_index: 0,
                    x_sp: 8.0,
                    action: PedalAction::Press,
                },
                PedalPoint {
                    tick: 960,
                    system_index: 0,
                    measure_index: 0,
                    x_sp: 18.0,
                    action: PedalAction::Release,
                },
            ],
            label: String::new(),
        },
        PedalSpan {
            id: 11,
            kind: PedalKind::Sustain,
            style: PedalNotationStyle::TextPedStar,
            start_tick: 1920,
            end_tick: 2880,
            events: vec![
                PedalPoint {
                    tick: 1920,
                    system_index: 0,
                    measure_index: 0,
                    x_sp: 32.0,
                    action: PedalAction::Press,
                },
                PedalPoint {
                    tick: 2880,
                    system_index: 0,
                    measure_index: 0,
                    x_sp: 44.0,
                    action: PedalAction::Release,
                },
            ],
            label: String::new(),
        },
    ];
    let obstacles = vec![AvoidanceObstacle {
        id: 100,
        system_index: 0,
        left_x_sp: 7.0,
        right_x_sp: 19.0,
        top_y_sp: 13.0,
        bottom_y_sp: 17.5,
        category: ObstacleCategory::DynamicMark,
    }];

    let cfg = PedalLayoutConfig::default();
    let res = resolve_pedal_layout(&spans, &systems, &obstacles, &cfg).map_err(|e| e.to_string());
    assert!(res.is_ok());
    let Ok(layout) = res else {
        return;
    };
    assert!(layout.report.avoided_obstacles >= 1);
    assert_eq!(layout.report.remaining_overlaps, 0);
    assert!((layout.fragments[0].baseline_y_sp - layout.fragments[1].baseline_y_sp).abs() < 1e-6);
    assert!(layout.fragments[0].bounds.top_y_sp >= 17.5 + cfg.obstacle_clearance_sp - 1e-6);
}

#[test]
fn overlapping_simultaneous_pedals_assign_distinct_lanes() {
    let systems = sample_systems();
    let spans = vec![
        PedalSpan {
            id: 20,
            kind: PedalKind::Sustain,
            style: PedalNotationStyle::LineWithHooks,
            start_tick: 0,
            end_tick: 1920,
            events: vec![
                PedalPoint {
                    tick: 0,
                    system_index: 0,
                    measure_index: 0,
                    x_sp: 8.0,
                    action: PedalAction::Press,
                },
                PedalPoint {
                    tick: 1920,
                    system_index: 0,
                    measure_index: 0,
                    x_sp: 30.0,
                    action: PedalAction::Release,
                },
            ],
            label: String::new(),
        },
        PedalSpan {
            id: 21,
            kind: PedalKind::UnaCorda,
            style: PedalNotationStyle::TextPedStar,
            start_tick: 480,
            end_tick: 1440,
            events: vec![
                PedalPoint {
                    tick: 480,
                    system_index: 0,
                    measure_index: 0,
                    x_sp: 12.0,
                    action: PedalAction::Press,
                },
                PedalPoint {
                    tick: 1440,
                    system_index: 0,
                    measure_index: 0,
                    x_sp: 26.0,
                    action: PedalAction::Release,
                },
            ],
            label: String::new(),
        },
    ];

    let res = resolve_pedal_layout(&spans, &systems, &[], &PedalLayoutConfig::default())
        .map_err(|e| e.to_string());
    assert!(res.is_ok());
    let Ok(layout) = res else {
        return;
    };
    assert_eq!(layout.report.max_lane_used, 1);
    assert_eq!(layout.report.remaining_overlaps, 0);
    assert_ne!(
        layout.fragments[0].lane_index,
        layout.fragments[1].lane_index
    );
}

#[test]
fn invalid_half_pedal_depth_returns_chinese_error() {
    let systems = sample_systems();
    let spans = vec![PedalSpan {
        id: 99,
        kind: PedalKind::Sustain,
        style: PedalNotationStyle::HalfPedalLine,
        start_tick: 0,
        end_tick: 960,
        events: vec![
            PedalPoint {
                tick: 0,
                system_index: 0,
                measure_index: 0,
                x_sp: 8.0,
                action: PedalAction::HalfPedal { depth_ratio: 1.5 },
            },
            PedalPoint {
                tick: 960,
                system_index: 0,
                measure_index: 0,
                x_sp: 20.0,
                action: PedalAction::Release,
            },
        ],
        label: String::new(),
    }];

    let err = resolve_pedal_layout(&spans, &systems, &[], &PedalLayoutConfig::default());
    assert!(matches!(
        err,
        Err(PedalSpecError::InvalidHalfPedalDepth { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("半踏深度比例无效"));
    }
}

#[test]
fn deterministic_fingerprint_matches_across_runs() {
    let systems = sample_systems();
    let spans = vec![PedalSpan {
        id: 7,
        kind: PedalKind::Sostenuto,
        style: PedalNotationStyle::HalfPedalLine,
        start_tick: 0,
        end_tick: 2400,
        events: vec![
            PedalPoint {
                tick: 0,
                system_index: 0,
                measure_index: 0,
                x_sp: 6.0,
                action: PedalAction::Press,
            },
            PedalPoint {
                tick: 1200,
                system_index: 0,
                measure_index: 0,
                x_sp: 18.0,
                action: PedalAction::QuarterPedal { depth_ratio: 0.25 },
            },
            PedalPoint {
                tick: 2400,
                system_index: 0,
                measure_index: 0,
                x_sp: 32.0,
                action: PedalAction::Release,
            },
        ],
        label: String::new(),
    }];

    let cfg = PedalLayoutConfig::default();
    let first = resolve_pedal_layout(&spans, &systems, &[], &cfg);
    let second = resolve_pedal_layout(&spans, &systems, &[], &cfg);
    assert!(first.is_ok() && second.is_ok());
    if let (Ok(a), Ok(b)) = (first, second) {
        assert_eq!(a.report.fingerprint, b.report.fingerprint);
        assert_ne!(a.report.fingerprint, 0);
    }
}
