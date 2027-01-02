use super::{
    DiagnosticSeverity, HalfPedalMarkStyle, ObstacleBox, ObstacleKind, PedalControlEvent,
    PedalDiagnosticCode, PedalEventKind, PedalHookDirection, PedalLineSpec, PedalLineStroke,
    PedalNotationStyle, RetakeNotchStyle, SystemGeometry, build_events_from_cc64,
    classify_cc64_kind, depth_to_midi_cc64, export_pedal_plan_summary_zh, has_obstacle_overlap,
    layout_piano_pedal_lines, midi_cc64_to_depth, validate_pedal_events,
};

fn default_system(system_index: u32, start_tick: u64, end_tick: u64) -> SystemGeometry {
    SystemGeometry {
        system_index,
        start_tick,
        end_tick,
        content_x_start_sp: 4.0,
        content_x_end_sp: 40.0,
        staff_bottom_y_sp: 0.0,
        obstacles: Vec::new(),
    }
}

#[test]
fn default_spec_validates_and_rejects_bad_parameters() -> Result<(), String> {
    let spec = PedalLineSpec::default();
    spec.validate().map_err(|e| e.to_string())?;

    let mut bad_ppq = spec.clone();
    bad_ppq.ppq = 12;
    let err = bad_ppq
        .validate()
        .err()
        .ok_or_else(|| "应拒绝非法刻度数".to_string())?;
    assert!(err.message.contains("刻度数"));

    let mut bad_half = spec.clone();
    bad_half.half_pedal_depth_min = 0.80;
    bad_half.half_pedal_depth_max = 0.40;
    let err = bad_half
        .validate()
        .err()
        .ok_or_else(|| "应拒绝反转的半踏板深度区间".to_string())?;
    assert!(err.message.contains("半踏板深度"));

    let mut bad_nan = spec;
    bad_nan.line_thickness_sp = f64::NAN;
    assert!(bad_nan.validate().is_err());
    Ok(())
}

#[test]
fn cc64_conversion_and_classification() -> Result<(), String> {
    let spec = PedalLineSpec::default();
    assert!((midi_cc64_to_depth(0) - 0.0).abs() < 1e-6);
    assert!((midi_cc64_to_depth(127) - 1.0).abs() < 1e-6);
    assert_eq!(depth_to_midi_cc64(0.0).map_err(|e| e.to_string())?, 0);
    assert_eq!(depth_to_midi_cc64(1.0).map_err(|e| e.to_string())?, 127);
    assert!(depth_to_midi_cc64(1.2).is_err());
    assert!(depth_to_midi_cc64(f64::INFINITY).is_err());

    assert_eq!(
        classify_cc64_kind(0, &spec).map_err(|e| e.to_string())?,
        PedalEventKind::Release
    );
    assert_eq!(
        classify_cc64_kind(36, &spec).map_err(|e| e.to_string())?,
        PedalEventKind::QuarterPedal
    );
    assert_eq!(
        classify_cc64_kind(72, &spec).map_err(|e| e.to_string())?,
        PedalEventKind::HalfPedal
    );
    assert_eq!(
        classify_cc64_kind(120, &spec).map_err(|e| e.to_string())?,
        PedalEventKind::Depress
    );

    let samples = vec![
        (0, 0, 0, 6.0, 127),
        (90, 0, 0, 8.0, 127),
        (960, 0, 0, 18.0, 0),
    ];
    let events = build_events_from_cc64(&samples, &spec).map_err(|e| e.to_string())?;
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].kind, PedalEventKind::Depress);
    assert_eq!(events[1].kind, PedalEventKind::Retake);
    assert_eq!(events[2].kind, PedalEventKind::Release);
    Ok(())
}

#[test]
fn validation_catches_orphan_release_close_retakes_and_unclosed_span() -> Result<(), String> {
    let spec = PedalLineSpec::default();
    let events = vec![
        PedalControlEvent {
            id: 1,
            tick: 0,
            bar_index: 0,
            system_index: 0,
            x_sp: 5.0,
            kind: PedalEventKind::Release,
            depth: 0.0,
            midi_cc64: 0,
            label_override: None,
        },
        PedalControlEvent {
            id: 2,
            tick: 240,
            bar_index: 0,
            system_index: 0,
            x_sp: 8.0,
            kind: PedalEventKind::Depress,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 3,
            tick: 480,
            bar_index: 0,
            system_index: 0,
            x_sp: 12.0,
            kind: PedalEventKind::Retake,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 4,
            tick: 500,
            bar_index: 0,
            system_index: 0,
            x_sp: 13.0,
            kind: PedalEventKind::Retake,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
    ];

    let diagnostics = validate_pedal_events(&events, &spec).map_err(|e| e.to_string())?;
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == PedalDiagnosticCode::OrphanReleaseEvent)
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == PedalDiagnosticCode::RetakeTooClose)
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.code == PedalDiagnosticCode::UnclosedPedalSpan)
    );
    assert!(
        diagnostics
            .iter()
            .all(|d| d.severity != DiagnosticSeverity::Error)
    );
    Ok(())
}

#[test]
fn layout_single_system_half_pedal_and_retake() -> Result<(), String> {
    let mut spec = PedalLineSpec::default();
    spec.half_pedal_style = HalfPedalMarkStyle::DashedLineSegment;
    spec.retake_style = RetakeNotchStyle::InvertedV;

    let systems = vec![default_system(0, 0, 3840)];
    let events = vec![
        PedalControlEvent {
            id: 1,
            tick: 0,
            bar_index: 0,
            system_index: 0,
            x_sp: 6.0,
            kind: PedalEventKind::Depress,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 2,
            tick: 960,
            bar_index: 0,
            system_index: 0,
            x_sp: 14.0,
            kind: PedalEventKind::HalfPedal,
            depth: 0.5,
            midi_cc64: 64,
            label_override: None,
        },
        PedalControlEvent {
            id: 3,
            tick: 1920,
            bar_index: 0,
            system_index: 0,
            x_sp: 22.0,
            kind: PedalEventKind::Retake,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 4,
            tick: 2880,
            bar_index: 0,
            system_index: 0,
            x_sp: 30.0,
            kind: PedalEventKind::Release,
            depth: 0.0,
            midi_cc64: 0,
            label_override: None,
        },
    ];

    let plan = layout_piano_pedal_lines(&spec, &events, &systems).map_err(|e| e.to_string())?;
    assert_eq!(plan.spans.len(), 1);
    assert_eq!(plan.segments.len(), 3);
    assert_eq!(plan.total_half_pedals, 1);
    assert_eq!(plan.total_retakes, 1);

    assert_eq!(plan.segments[0].label_text, "Ped.");
    assert_eq!(plan.segments[0].stroke, PedalLineStroke::Solid);
    assert_eq!(plan.segments[1].stroke, PedalLineStroke::Dashed);
    assert!(plan.segments[1].is_half_pedal);
    assert!(plan.segments[1].right_retake_notch.is_some());
    assert!(plan.segments[2].left_retake_notch.is_some());
    assert_eq!(plan.segments[2].right_hook, PedalHookDirection::Up);

    let summary = export_pedal_plan_summary_zh(&plan);
    assert!(summary.contains("半踏板数：1"));
    assert!(summary.contains("换踏板数：1"));
    Ok(())
}

#[test]
fn layout_vertical_depth_bracket_lifts_half_pedal_line() -> Result<(), String> {
    let mut spec = PedalLineSpec::default();
    spec.half_pedal_style = HalfPedalMarkStyle::VerticalDepthBracket;
    spec.half_pedal_step_lift_sp = 0.50;

    let systems = vec![default_system(0, 0, 3840)];
    let events = vec![
        PedalControlEvent {
            id: 1,
            tick: 0,
            bar_index: 0,
            system_index: 0,
            x_sp: 5.0,
            kind: PedalEventKind::Depress,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 2,
            tick: 960,
            bar_index: 0,
            system_index: 0,
            x_sp: 15.0,
            kind: PedalEventKind::HalfPedal,
            depth: 0.5,
            midi_cc64: 64,
            label_override: None,
        },
        PedalControlEvent {
            id: 3,
            tick: 1920,
            bar_index: 0,
            system_index: 0,
            x_sp: 25.0,
            kind: PedalEventKind::Release,
            depth: 0.0,
            midi_cc64: 0,
            label_override: None,
        },
    ];

    let plan = layout_piano_pedal_lines(&spec, &events, &systems).map_err(|e| e.to_string())?;
    let full_y = plan.segments[0].y_start_sp;
    let half_y = plan.segments[1].y_start_sp;
    assert!(half_y < full_y);
    assert!(((full_y - half_y) - 0.50).abs() < 1e-6);
    Ok(())
}

#[test]
fn layout_splits_across_three_systems_with_parenthesized_ped() -> Result<(), String> {
    let mut spec = PedalLineSpec::default();
    spec.show_parenthesized_ped_on_break = true;
    spec.notation_style = PedalNotationStyle::LineAndBracket;

    let systems = vec![
        default_system(0, 0, 3840),
        default_system(1, 3840, 7680),
        default_system(2, 7680, 11520),
    ];
    let events = vec![
        PedalControlEvent {
            id: 1,
            tick: 960,
            bar_index: 0,
            system_index: 0,
            x_sp: 10.0,
            kind: PedalEventKind::Depress,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 2,
            tick: 9600,
            bar_index: 2,
            system_index: 2,
            x_sp: 20.0,
            kind: PedalEventKind::Release,
            depth: 0.0,
            midi_cc64: 0,
            label_override: None,
        },
    ];

    let plan = layout_piano_pedal_lines(&spec, &events, &systems).map_err(|e| e.to_string())?;
    assert_eq!(plan.segments.len(), 3);
    assert_eq!(plan.total_system_splits, 2);
    assert_eq!(plan.segments[0].system_index, 0);
    assert_eq!(plan.segments[0].right_hook, PedalHookDirection::None);
    assert_eq!(plan.segments[1].system_index, 1);
    assert!(plan.segments[1].parenthesized_ped);
    assert_eq!(plan.segments[1].label_text, "(Ped.)");
    assert_eq!(plan.segments[2].system_index, 2);
    assert!(plan.segments[2].parenthesized_ped);
    assert_eq!(plan.segments[2].right_hook, PedalHookDirection::Up);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == PedalDiagnosticCode::SystemBreakSplitApplied)
    );
    Ok(())
}

#[test]
fn obstacle_collision_avoidance_pushes_system_baseline_down() -> Result<(), String> {
    let mut spec = PedalLineSpec::default();
    spec.align_across_system = true;
    spec.clearance_from_lyric_sp = 0.80;

    let mut sys = default_system(0, 0, 3840);
    let obstacle = ObstacleBox {
        id: 42,
        system_index: 0,
        x_min_sp: 8.0,
        x_max_sp: 16.0,
        y_top_sp: 0.8,
        y_bottom_sp: 2.6,
        kind: ObstacleKind::LyricSyllable,
    };
    sys.obstacles.push(obstacle.clone());

    let events = vec![
        PedalControlEvent {
            id: 1,
            tick: 0,
            bar_index: 0,
            system_index: 0,
            x_sp: 6.0,
            kind: PedalEventKind::Depress,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 2,
            tick: 1920,
            bar_index: 0,
            system_index: 0,
            x_sp: 20.0,
            kind: PedalEventKind::Release,
            depth: 0.0,
            midi_cc64: 0,
            label_override: None,
        },
        PedalControlEvent {
            id: 3,
            tick: 2160,
            bar_index: 0,
            system_index: 0,
            x_sp: 24.0,
            kind: PedalEventKind::Depress,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 4,
            tick: 3600,
            bar_index: 0,
            system_index: 0,
            x_sp: 36.0,
            kind: PedalEventKind::Release,
            depth: 0.0,
            midi_cc64: 0,
            label_override: None,
        },
    ];

    let plan = layout_piano_pedal_lines(&spec, &events, &[sys]).map_err(|e| e.to_string())?;
    assert!(plan.max_collision_shift_sp > 0.0);
    assert!((plan.segments[0].y_start_sp - plan.segments[1].y_start_sp).abs() < 1e-6);
    assert!(!has_obstacle_overlap(&plan.segments[0], &obstacle, &spec));
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == PedalDiagnosticCode::CollisionWithLyric)
    );
    Ok(())
}

#[test]
fn ped_and_asterisk_style_emits_closing_asterisk_without_hook() -> Result<(), String> {
    let mut spec = PedalLineSpec::default();
    spec.notation_style = PedalNotationStyle::PedAndAsterisk;
    let systems = vec![default_system(0, 0, 3840)];
    let events = vec![
        PedalControlEvent {
            id: 1,
            tick: 0,
            bar_index: 0,
            system_index: 0,
            x_sp: 6.0,
            kind: PedalEventKind::Depress,
            depth: 1.0,
            midi_cc64: 127,
            label_override: None,
        },
        PedalControlEvent {
            id: 2,
            tick: 1920,
            bar_index: 0,
            system_index: 0,
            x_sp: 22.0,
            kind: PedalEventKind::Release,
            depth: 0.0,
            midi_cc64: 0,
            label_override: None,
        },
    ];

    let plan = layout_piano_pedal_lines(&spec, &events, &systems).map_err(|e| e.to_string())?;
    assert_eq!(plan.segments.len(), 1);
    assert_eq!(plan.segments[0].label_text, "Ped.");
    assert_eq!(plan.segments[0].closing_text, "*");
    assert_eq!(plan.segments[0].right_hook, PedalHookDirection::None);
    Ok(())
}
