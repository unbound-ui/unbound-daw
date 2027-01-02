use std::collections::BTreeMap;

use super::{
    HookDirection, OttavaDashPattern, OttavaError, OttavaKind, OttavaLayoutConfig, OttavaPlacement,
    OttavaSpan, OttavaStyle, SystemSpanBounds, check_segment_collision, compute_dash_segments,
    compute_y_position_sp, effective_transposition_at_tick, plan_has_zero_same_system_collisions,
    plan_ottava_engraving, resolve_loco_termination, transpose_sounding_to_written,
    transpose_written_to_sounding, validate_ottava_spans,
};

fn sample_system_bounds(
    system_index: u32,
    first_x: f64,
    last_x: f64,
    right_edge: f64,
) -> SystemSpanBounds {
    SystemSpanBounds {
        system_index,
        first_note_x_sp: first_x,
        last_note_x_sp: last_x,
        system_right_edge_sp: right_edge,
        staff_top_pos_sp: 2.0,
        staff_bottom_pos_sp: -2.0,
    }
}

fn sample_span(
    id: u64,
    staff_index: u32,
    kind: OttavaKind,
    start_tick: u64,
    end_tick: u64,
    start_system: u32,
    end_system: u32,
    start_x_sp: f64,
    end_x_sp: f64,
) -> OttavaSpan {
    OttavaSpan {
        id,
        staff_index,
        voice_mask: 0b0001,
        kind,
        style: OttavaStyle::BracketDashed,
        start_tick,
        end_tick,
        start_system,
        end_system,
        start_x_sp,
        end_x_sp,
        note_count: 6,
        explicit_loco_at_end: false,
        max_extreme_staff_pos_sp: if kind.is_above_staff() { 3.5 } else { -3.5 },
    }
}

#[test]
fn test_ottava_kind_metadata_and_labels() {
    assert_eq!(OttavaKind::OttavaAlta.label(), "8va");
    assert_eq!(OttavaKind::OttavaBassa.label(), "8vb");
    assert_eq!(OttavaKind::QuindicesimaAlta.label(), "15ma");
    assert_eq!(OttavaKind::QuindicesimaBassa.label(), "15mb");
    assert_eq!(OttavaKind::VentiduesimaAlta.label(), "22ma");
    assert_eq!(OttavaKind::VentiduesimaBassa.label(), "22mb");

    assert_eq!(OttavaKind::OttavaAlta.continuation_label(true), "(8va)");
    assert_eq!(
        OttavaKind::QuindicesimaAlta.continuation_label(false),
        "15ma"
    );
    assert_eq!(OttavaKind::OttavaAlta.semitone_offset(), 12);
    assert_eq!(OttavaKind::OttavaBassa.semitone_offset(), -12);
    assert_eq!(OttavaKind::QuindicesimaAlta.semitone_offset(), 24);
    assert_eq!(OttavaKind::QuindicesimaBassa.semitone_offset(), -24);
    assert_eq!(OttavaKind::VentiduesimaAlta.octave_offset(), 3);
    assert_eq!(OttavaKind::VentiduesimaBassa.diatonic_offset(), -21);
    assert_eq!(
        OttavaKind::OttavaAlta.placement(),
        OttavaPlacement::AboveStaff
    );
    assert_eq!(
        OttavaKind::OttavaBassa.placement(),
        OttavaPlacement::BelowStaff
    );
    assert_eq!(OttavaKind::OttavaAlta.hook_direction(), HookDirection::Down);
    assert_eq!(OttavaKind::OttavaBassa.hook_direction(), HookDirection::Up);
}

#[test]
fn test_transposition_roundtrip_and_bounds() {
    let written = 72;
    let res = transpose_written_to_sounding(written, OttavaKind::OttavaAlta);
    assert!(res.is_ok());
    if let Ok(r) = res {
        assert_eq!(r.sounding_midi, 84);
        assert_eq!(r.semitone_shift, 12);
        assert_eq!(r.diatonic_shift, 7);
        assert_eq!(r.applied_kind, Some(OttavaKind::OttavaAlta));
        let back = transpose_sounding_to_written(r.sounding_midi, OttavaKind::OttavaAlta);
        assert!(back.is_ok());
        if let Ok(b) = back {
            assert_eq!(b.written_midi, written);
        }
    }

    let low = transpose_written_to_sounding(36, OttavaKind::QuindicesimaBassa);
    assert!(low.is_ok());
    if let Ok(r) = low {
        assert_eq!(r.sounding_midi, 12);
    }

    let out_high = transpose_written_to_sounding(120, OttavaKind::OttavaAlta);
    assert!(matches!(
        out_high,
        Err(OttavaError::PitchOutOfRange { pitch: 132 })
    ));

    let out_low = transpose_sounding_to_written(5, OttavaKind::OttavaAlta);
    assert!(matches!(
        out_low,
        Err(OttavaError::PitchOutOfRange { pitch: -7 })
    ));

    let bad_input = transpose_written_to_sounding(-1, OttavaKind::OttavaAlta);
    assert!(matches!(
        bad_input,
        Err(OttavaError::PitchOutOfRange { pitch: -1 })
    ));
    let bad_sounding = transpose_sounding_to_written(130, OttavaKind::OttavaBassa);
    assert!(matches!(
        bad_sounding,
        Err(OttavaError::PitchOutOfRange { pitch: 130 })
    ));
}

#[test]
fn test_config_and_dash_pattern_validation() {
    let cfg = OttavaLayoutConfig::default();
    assert!(cfg.validate().is_ok());
    let compact = OttavaDashPattern::compact();
    assert!(compact.validate().is_ok());
    assert!((compact.period_sp() - 0.9).abs() < 1e-9);

    let mut bad_space = cfg.clone();
    bad_space.staff_space_pt = 0.0;
    assert!(matches!(
        bad_space.validate(),
        Err(OttavaError::InvalidStaffSpace { .. })
    ));

    let mut bad_clearance = cfg.clone();
    bad_clearance.min_clearance_below_sp = -0.1;
    assert!(matches!(
        bad_clearance.validate(),
        Err(OttavaError::InvalidClearance { .. })
    ));

    let mut bad_hook = cfg.clone();
    bad_hook.hook_length_sp = -1.0;
    assert!(matches!(
        bad_hook.validate(),
        Err(OttavaError::InvalidHookLength { .. })
    ));

    let mut bad_font = cfg.clone();
    bad_font.label_font_size_sp = f64::NAN;
    assert!(matches!(
        bad_font.validate(),
        Err(OttavaError::InvalidFontSize { .. })
    ));

    let mut bad_dash = cfg;
    bad_dash.dash_pattern.gap_len_sp = 0.0;
    assert!(matches!(
        bad_dash.validate(),
        Err(OttavaError::InvalidDashPattern { .. })
    ));
}

#[test]
fn test_compute_dash_segments_exact_and_clipped() {
    let pattern = OttavaDashPattern {
        dash_len_sp: 1.0,
        gap_len_sp: 0.5,
        stroke_width_sp: 0.12,
    };
    let exact = compute_dash_segments(0.0, 4.0, &pattern);
    assert!(exact.is_ok());
    if let Ok(segs) = exact {
        assert_eq!(segs.len(), 3);
        assert!(!segs[0].is_clipped);
        assert!(!segs[1].is_clipped);
        assert!(!segs[2].is_clipped);
        assert!((segs[2].end_x_sp - 4.0).abs() < 1e-9);
    }

    let clipped = compute_dash_segments(0.0, 3.6, &pattern);
    assert!(clipped.is_ok());
    if let Ok(segs) = clipped {
        assert_eq!(segs.len(), 3);
        assert!(segs[2].is_clipped);
        assert!((segs[2].end_x_sp - 3.6).abs() < 1e-9);
    }

    let empty = compute_dash_segments(5.0, 5.0, &pattern);
    assert!(matches!(empty, Ok(v) if v.is_empty()));
}

#[test]
fn test_effective_transposition_and_loco_resolution() {
    let mut s1 = sample_span(1, 0, OttavaKind::OttavaAlta, 0, 1920, 0, 0, 2.0, 12.0);
    s1.explicit_loco_at_end = true;
    let s2 = sample_span(2, 0, OttavaKind::OttavaBassa, 1920, 3840, 0, 0, 13.0, 24.0);
    let spans = [s1, s2];

    assert_eq!(
        effective_transposition_at_tick(&spans, 0, 480),
        Some(OttavaKind::OttavaAlta)
    );
    assert_eq!(
        effective_transposition_at_tick(&spans, 0, 1920),
        Some(OttavaKind::OttavaBassa)
    );
    assert_eq!(effective_transposition_at_tick(&spans, 0, 3840), None);
    assert_eq!(effective_transposition_at_tick(&spans, 1, 480), None);

    let loco_ok = resolve_loco_termination(&spans, 0, 1920);
    assert!(matches!(loco_ok, Ok(v) if v == vec![1]));

    let loco_err = resolve_loco_termination(&spans, 0, 0);
    assert!(matches!(
        loco_err,
        Err(OttavaError::LocoWithoutActiveOttava {
            staff_index: 0,
            tick: 0
        })
    ));
}

#[test]
fn test_single_system_engraving_and_single_note_text_only() {
    let cfg = OttavaLayoutConfig::default();
    let mut systems = BTreeMap::new();
    systems.insert(0, sample_system_bounds(0, 2.0, 28.0, 30.0));

    let s1 = sample_span(10, 0, OttavaKind::OttavaAlta, 0, 960, 0, 0, 2.0, 14.0);
    let mut single_note = sample_span(
        11,
        0,
        OttavaKind::QuindicesimaAlta,
        960,
        1200,
        0,
        0,
        15.0,
        16.5,
    );
    single_note.note_count = 1;
    let mut loco_span = sample_span(12, 1, OttavaKind::OttavaBassa, 0, 960, 0, 0, 2.0, 12.0);
    loco_span.explicit_loco_at_end = true;
    loco_span.style = OttavaStyle::BracketSolid;

    let plan_res = plan_ottava_engraving(&[s1, single_note, loco_span], &systems, &cfg);
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert_eq!(plan.segments.len(), 3);
        assert_eq!(plan.total_cross_line_breaks, 0);
        assert_eq!(plan.active_staff_indices.len(), 2);
        assert!(plan.total_dash_count >= 2);
        let seg10 = &plan.segments[plan.by_span[&10][0]];
        assert_eq!(seg10.label_text, "8va");
        assert!(!seg10.is_continuation);
        assert!(!seg10.continues_to_next_system);
        assert!(seg10.has_end_hook);
        assert_eq!(seg10.hook_direction, HookDirection::Down);

        let seg11 = &plan.segments[plan.by_span[&11][0]];
        assert_eq!(seg11.style, OttavaStyle::TextOnly);
        assert!(!seg11.has_end_hook);
        assert!(seg11.dashes.is_empty());

        let seg12 = &plan.segments[plan.by_span[&12][0]];
        assert!(seg12.has_loco_marker);
        assert_eq!(seg12.dashes.len(), 1);
        assert_eq!(seg12.hook_direction, HookDirection::Up);
        assert!(plan_has_zero_same_system_collisions(
            &plan,
            cfg.stacking_gap_sp
        ));
    }
}

#[test]
fn test_cross_line_three_system_continuation() {
    let cfg = OttavaLayoutConfig::default();
    let mut systems = BTreeMap::new();
    systems.insert(0, sample_system_bounds(0, 2.0, 28.0, 30.0));
    systems.insert(1, sample_system_bounds(1, 2.0, 28.0, 30.0));
    systems.insert(2, sample_system_bounds(2, 2.0, 28.0, 30.0));

    let span = sample_span(
        99,
        0,
        OttavaKind::QuindicesimaAlta,
        0,
        5760,
        0,
        2,
        6.0,
        18.0,
    );
    let plan_res = plan_ottava_engraving(&[span], &systems, &cfg);
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert_eq!(plan.segments.len(), 3);
        assert_eq!(plan.total_cross_line_breaks, 2);

        let seg0 = &plan.segments[0];
        assert_eq!(seg0.system_index, 0);
        assert_eq!(seg0.label_text, "15ma");
        assert!(!seg0.is_continuation);
        assert!(seg0.continues_to_next_system);
        assert!(!seg0.has_end_hook);
        assert!((seg0.end_x_sp - 29.5).abs() < 1e-9);

        let seg1 = &plan.segments[1];
        assert_eq!(seg1.system_index, 1);
        assert_eq!(seg1.label_text, "(15ma)");
        assert!(seg1.is_continuation);
        assert!(seg1.continues_to_next_system);
        assert!(!seg1.has_end_hook);
        assert!((seg1.start_x_sp - (2.0 + cfg.continuation_indent_sp)).abs() < 1e-9);

        let seg2 = &plan.segments[2];
        assert_eq!(seg2.system_index, 2);
        assert_eq!(seg2.label_text, "(15ma)");
        assert!(seg2.is_continuation);
        assert!(!seg2.continues_to_next_system);
        assert!(seg2.has_end_hook);
        assert!((seg2.end_x_sp - 18.0).abs() < 1e-9);
    }
}

#[test]
fn test_overlap_validation_and_multi_voice_stacking() {
    let cfg = OttavaLayoutConfig::default();
    let mut systems = BTreeMap::new();
    systems.insert(0, sample_system_bounds(0, 2.0, 28.0, 30.0));

    let s1 = sample_span(1, 0, OttavaKind::OttavaAlta, 0, 1920, 0, 0, 2.0, 20.0);
    let mut s2_conflict = sample_span(
        2,
        0,
        OttavaKind::QuindicesimaAlta,
        960,
        2400,
        0,
        0,
        10.0,
        24.0,
    );
    s2_conflict.voice_mask = 0b0001;
    let err = validate_ottava_spans(&[s1.clone(), s2_conflict.clone()], &cfg);
    assert!(matches!(
        err,
        Err(OttavaError::OverlappingSameDirection {
            first_id: 1,
            second_id: 2,
            staff_index: 0
        })
    ));

    s2_conflict.voice_mask = 0b0010;
    let s3_below = sample_span(3, 0, OttavaKind::OttavaBassa, 0, 1920, 0, 0, 2.0, 20.0);
    let report = validate_ottava_spans(&[s1.clone(), s2_conflict.clone(), s3_below.clone()], &cfg);
    assert!(report.is_ok());
    if let Ok(r) = report {
        assert_eq!(r.span_count, 3);
        assert_eq!(r.overlapping_pairs.len(), 3);
    }

    let plan_res = plan_ottava_engraving(&[s1, s2_conflict, s3_below], &systems, &cfg);
    assert!(plan_res.is_ok());
    if let Ok(plan) = plan_res {
        assert_eq!(plan.max_stack_depth_above, 2);
        assert_eq!(plan.max_stack_depth_below, 1);
        assert!(plan_has_zero_same_system_collisions(
            &plan,
            cfg.stacking_gap_sp
        ));
    }

    let y0 = compute_y_position_sp(OttavaKind::OttavaAlta, 3.0, 0, &cfg);
    let y1 = compute_y_position_sp(OttavaKind::OttavaAlta, 3.0, 1, &cfg);
    assert!((y1 - y0 - cfg.stacking_gap_sp).abs() < 1e-9);
}

#[test]
fn test_error_messages_are_chinese_and_missing_bounds() {
    let cfg = OttavaLayoutConfig::default();
    let empty_err = validate_ottava_spans(&[], &cfg);
    assert!(matches!(empty_err, Err(OttavaError::EmptySpanSet)));
    if let Err(e) = empty_err {
        assert!(e.to_string().contains("八度记号"));
    }

    let bad_tick = sample_span(5, 0, OttavaKind::OttavaAlta, 500, 500, 0, 0, 2.0, 10.0);
    let tick_err = validate_ottava_spans(&[bad_tick], &cfg);
    assert!(matches!(
        tick_err,
        Err(OttavaError::InvalidTickRange { span_id: 5, .. })
    ));

    let bad_sys = sample_span(6, 0, OttavaKind::OttavaAlta, 0, 500, 2, 1, 2.0, 10.0);
    let sys_err = validate_ottava_spans(&[bad_sys], &cfg);
    assert!(matches!(
        sys_err,
        Err(OttavaError::InvalidSystemRange { span_id: 6, .. })
    ));

    let missing_span = sample_span(7, 0, OttavaKind::OttavaAlta, 0, 500, 0, 0, 2.0, 10.0);
    let missing_err = plan_ottava_engraving(&[missing_span], &BTreeMap::new(), &cfg);
    assert!(matches!(
        missing_err,
        Err(OttavaError::MissingSystemBounds {
            span_id: 7,
            system_index: 0
        })
    ));
    if let Err(e) = missing_err {
        assert!(e.to_string().contains("缺少谱表行"));
    }

    let mut systems = BTreeMap::new();
    systems.insert(0, sample_system_bounds(0, 2.0, 28.0, 30.0));
    let mut opp_cfg = cfg.clone();
    opp_cfg.allow_opposite_direction_overlap = false;
    let a = sample_span(8, 0, OttavaKind::OttavaAlta, 0, 1000, 0, 0, 2.0, 12.0);
    let b = sample_span(9, 0, OttavaKind::OttavaBassa, 500, 1500, 0, 0, 6.0, 16.0);
    assert!(matches!(
        validate_ottava_spans(&[a.clone(), b.clone()], &opp_cfg),
        Err(OttavaError::OverlappingSameDirection { .. })
    ));

    let seg_a = plan_ottava_engraving(&[a], &systems, &cfg);
    let seg_b = plan_ottava_engraving(&[b], &systems, &cfg);
    if let (Ok(pa), Ok(pb)) = (seg_a, seg_b) {
        assert!(!check_segment_collision(
            &pa.segments[0],
            &pb.segments[0],
            1.5
        ));
        let mut overlapping = pb.segments[0].clone();
        overlapping.y_offset_sp = pa.segments[0].y_offset_sp;
        assert!(check_segment_collision(&pa.segments[0], &overlapping, 1.5));
    }

    let mut bad_coord = sample_span(13, 0, OttavaKind::OttavaAlta, 0, 500, 0, 0, 15.0, 10.0);
    bad_coord.end_x_sp = 10.0;
    assert!(matches!(
        validate_ottava_spans(&[bad_coord], &cfg),
        Err(OttavaError::InvalidSystemCoordinate { .. })
    ));
}
