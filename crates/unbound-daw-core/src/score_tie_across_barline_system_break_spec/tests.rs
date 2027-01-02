use super::*;

fn sample_layout() -> Result<ScoreLayout, TieBreakError> {
    let systems = vec![
        SystemGeometry {
            system_id: 1,
            page_index: 0,
            bar_range: BarRange::new(1, 2)?,
            left_margin_x: 10.0,
            content_start_x: 24.0,
            right_margin_x: 200.0,
            baseline_y: 50.0,
            staff_spacing: 8.0,
        },
        SystemGeometry {
            system_id: 2,
            page_index: 0,
            bar_range: BarRange::new(3, 4)?,
            left_margin_x: 10.0,
            content_start_x: 24.0,
            right_margin_x: 200.0,
            baseline_y: 120.0,
            staff_spacing: 8.0,
        },
        SystemGeometry {
            system_id: 3,
            page_index: 1,
            bar_range: BarRange::new(5, 6)?,
            left_margin_x: 10.0,
            content_start_x: 24.0,
            right_margin_x: 200.0,
            baseline_y: 50.0,
            staff_spacing: 8.0,
        },
    ];
    let bars = vec![
        BarGeometry {
            bar_index: 1,
            system_id: 1,
            left_x: 24.0,
            right_x: 112.0,
            has_trailing_barline: true,
            barline_clearance: 0.6,
        },
        BarGeometry {
            bar_index: 2,
            system_id: 1,
            left_x: 112.0,
            right_x: 200.0,
            has_trailing_barline: true,
            barline_clearance: 0.6,
        },
        BarGeometry {
            bar_index: 3,
            system_id: 2,
            left_x: 24.0,
            right_x: 112.0,
            has_trailing_barline: true,
            barline_clearance: 0.6,
        },
        BarGeometry {
            bar_index: 4,
            system_id: 2,
            left_x: 112.0,
            right_x: 200.0,
            has_trailing_barline: true,
            barline_clearance: 0.6,
        },
        BarGeometry {
            bar_index: 5,
            system_id: 3,
            left_x: 24.0,
            right_x: 112.0,
            has_trailing_barline: true,
            barline_clearance: 0.6,
        },
        BarGeometry {
            bar_index: 6,
            system_id: 3,
            left_x: 112.0,
            right_x: 200.0,
            has_trailing_barline: true,
            barline_clearance: 0.6,
        },
    ];
    ScoreLayout::new(systems, bars)
}

fn make_note(
    note_id: u64,
    bar_index: u32,
    system_id: u32,
    start_tick: u64,
    duration_ticks: u64,
    head_x: f64,
    head_y: f64,
    stem_direction: StemDirection,
) -> TiedNoteNode {
    TiedNoteNode {
        note_id,
        staff_id: 1,
        voice_id: 1,
        pitch_midi: 60,
        bar_index,
        system_id,
        start_tick,
        duration_ticks,
        head_x,
        head_y,
        stem_direction,
        has_accidental: false,
        has_dot: false,
    }
}

#[test]
fn test_intra_bar_tie_complete_arc() -> Result<(), TieBreakError> {
    let layout = sample_layout()?;
    let config = TieArcConfig::default();
    let mut n1 = make_note(1, 1, 1, 0, 480, 40.0, 50.0, StemDirection::Up);
    n1.has_dot = true;
    let mut n2 = make_note(2, 1, 1, 480, 480, 80.0, 50.0, StemDirection::Up);
    n2.has_accidental = true;
    let chain = TieChain {
        tie_id: 10,
        staff_id: 1,
        voice_id: 1,
        pitch_midi: 60,
        preferred_direction: TieDirection::Auto,
        notes: vec![n1, n2],
    };

    let report = plan_tie_chain(&chain, &layout, &config)?;
    assert_eq!(report.resolved_direction, TieDirection::Down);
    assert_eq!(report.segments.len(), 1);
    assert_eq!(report.intra_bar_count, 1);
    assert_eq!(report.total_bars_spanned, 1);
    let seg = &report.segments[0];
    assert_eq!(seg.role, TieSegmentRole::Complete);
    assert_eq!(seg.span_kind, TieSpanKind::IntraBar);
    assert!(seg.dot_clearance_applied);
    assert!(seg.accidental_clearance_applied);
    assert!(!seg.barline_clearance_applied);
    assert!(seg.arc.peak_offset_y() > 0.0);
    assert!(seg.arc.is_finite());
    Ok(())
}

#[test]
fn test_across_barline_same_system() -> Result<(), TieBreakError> {
    let layout = sample_layout()?;
    let config = TieArcConfig::default();
    let n1 = make_note(1, 1, 1, 0, 1920, 96.0, 50.0, StemDirection::Down);
    let n2 = make_note(2, 2, 1, 1920, 960, 128.0, 50.0, StemDirection::Down);
    let chain = TieChain {
        tie_id: 20,
        staff_id: 1,
        voice_id: 1,
        pitch_midi: 60,
        preferred_direction: TieDirection::Auto,
        notes: vec![n1, n2],
    };

    let report = plan_tie_chain(&chain, &layout, &config)?;
    assert_eq!(report.resolved_direction, TieDirection::Up);
    assert_eq!(report.segments.len(), 1);
    assert_eq!(report.across_barline_count, 1);
    assert_eq!(report.total_bars_spanned, 2);
    let seg = &report.segments[0];
    assert_eq!(seg.span_kind, TieSpanKind::AcrossBarline);
    assert!(seg.barline_clearance_applied);
    assert!(seg.arc.peak_offset_y() < 0.0);
    Ok(())
}

#[test]
fn test_across_system_break_bidirectional_segments() -> Result<(), TieBreakError> {
    let layout = sample_layout()?;
    let config = TieArcConfig::default();
    let n1 = make_note(1, 2, 1, 0, 1920, 180.0, 50.0, StemDirection::Down);
    let n2 = make_note(2, 3, 2, 1920, 1920, 42.0, 120.0, StemDirection::Down);
    let chain = TieChain {
        tie_id: 30,
        staff_id: 1,
        voice_id: 1,
        pitch_midi: 60,
        preferred_direction: TieDirection::Up,
        notes: vec![n1, n2],
    };

    let report = plan_tie_chain(&chain, &layout, &config)?;
    assert_eq!(report.system_break_count, 1);
    assert_eq!(report.page_break_count, 0);
    assert_eq!(report.segments.len(), 2);

    let out_seg = &report.segments[0];
    assert_eq!(out_seg.role, TieSegmentRole::OutgoingStart);
    assert_eq!(out_seg.system_id, 1);
    assert_eq!(out_seg.start_anchor, TieEndpointAnchor::NoteheadEdge);
    assert_eq!(out_seg.end_anchor, TieEndpointAnchor::SystemRightMargin);
    assert!(out_seg.clipped_at_break);
    assert!((out_seg.end_point.x - (200.0 + config.outgoing_overhang)).abs() < 1e-9);

    let in_seg = &report.segments[1];
    assert_eq!(in_seg.role, TieSegmentRole::IncomingEnd);
    assert_eq!(in_seg.system_id, 2);
    assert_eq!(in_seg.start_anchor, TieEndpointAnchor::ClefKeyTimeGutter);
    assert_eq!(in_seg.end_anchor, TieEndpointAnchor::NoteheadEdge);
    assert!(in_seg.clipped_at_break);
    assert!((in_seg.start_point.x - (24.0 - config.incoming_overhang)).abs() < 1e-9);
    Ok(())
}

#[test]
fn test_across_page_break_with_continuation_middle() -> Result<(), TieBreakError> {
    let layout = sample_layout()?;
    let config = TieArcConfig::default();
    let n1 = make_note(1, 2, 1, 0, 3840, 170.0, 50.0, StemDirection::Up);
    let n2 = make_note(2, 5, 3, 3840, 1920, 48.0, 50.0, StemDirection::Up);
    let chain = TieChain {
        tie_id: 40,
        staff_id: 1,
        voice_id: 1,
        pitch_midi: 60,
        preferred_direction: TieDirection::Auto,
        notes: vec![n1, n2],
    };

    let report = plan_tie_chain(&chain, &layout, &config)?;
    assert_eq!(report.page_break_count, 1);
    assert_eq!(report.segments.len(), 3);
    assert_eq!(report.segments[0].role, TieSegmentRole::OutgoingStart);
    assert_eq!(report.segments[0].system_id, 1);
    assert_eq!(report.segments[1].role, TieSegmentRole::ContinuationMiddle);
    assert_eq!(report.segments[1].system_id, 2);
    assert_eq!(report.segments[2].role, TieSegmentRole::IncomingEnd);
    assert_eq!(report.segments[2].system_id, 3);
    assert_eq!(report.segments[2].page_index, 1);
    Ok(())
}

#[test]
fn test_stub_extension_near_system_margin() -> Result<(), TieBreakError> {
    let layout = sample_layout()?;
    let config = TieArcConfig::default();
    let n1 = make_note(1, 2, 1, 0, 480, 199.5, 50.0, StemDirection::Up);
    let n2 = make_note(2, 3, 2, 480, 480, 24.2, 120.0, StemDirection::Up);
    let chain = TieChain {
        tie_id: 50,
        staff_id: 1,
        voice_id: 1,
        pitch_midi: 60,
        preferred_direction: TieDirection::Down,
        notes: vec![n1, n2],
    };

    let report = plan_tie_chain(&chain, &layout, &config)?;
    assert_eq!(report.stub_extension_count, 2);
    assert!(report.segments[0].stub_extended);
    assert!(report.segments[1].stub_extended);
    assert!(report.segments[0].arc.arc_span_x() >= config.min_stub_length - 1e-9);
    assert!(report.segments[1].arc.arc_span_x() >= config.min_stub_length - 1e-9);
    Ok(())
}

#[test]
fn test_batch_summary_and_validation_errors() -> Result<(), TieBreakError> {
    let layout = sample_layout()?;
    let config = TieArcConfig::default();
    let c1 = TieChain {
        tie_id: 200,
        staff_id: 1,
        voice_id: 1,
        pitch_midi: 60,
        preferred_direction: TieDirection::Auto,
        notes: vec![
            make_note(1, 2, 1, 0, 480, 170.0, 50.0, StemDirection::Down),
            make_note(2, 3, 2, 480, 480, 40.0, 120.0, StemDirection::Down),
        ],
    };
    let mut n3 = make_note(3, 1, 1, 0, 480, 40.0, 50.0, StemDirection::Up);
    n3.staff_id = 2;
    let mut n4 = make_note(4, 1, 1, 480, 480, 80.0, 50.0, StemDirection::Up);
    n4.staff_id = 2;
    let c2 = TieChain {
        tie_id: 100,
        staff_id: 2,
        voice_id: 1,
        pitch_midi: 60,
        preferred_direction: TieDirection::Auto,
        notes: vec![n3, n4],
    };

    let (reports, summary) = plan_tie_batch(&[c1.clone(), c2], &layout, &config)?;
    assert_eq!(reports[0].tie_id, 100);
    assert_eq!(reports[1].tie_id, 200);
    assert_eq!(summary.total_ties, 2);
    assert_eq!(summary.total_segments, 3);
    assert_eq!(summary.complete_segments, 1);
    assert_eq!(summary.outgoing_segments, 1);
    assert_eq!(summary.incoming_segments, 1);
    assert_eq!(summary.by_system.get(&1), Some(&2));
    assert_eq!(summary.by_system.get(&2), Some(&1));
    assert_eq!(summary.by_staff.get(&1), Some(&2));
    assert_eq!(summary.by_staff.get(&2), Some(&1));

    let dup_err = plan_tie_batch(&[c1.clone(), c1], &layout, &config);
    assert!(dup_err.is_err());
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("重复"));
    }

    let mut bad_pitch = make_note(10, 1, 1, 480, 480, 70.0, 50.0, StemDirection::Up);
    bad_pitch.pitch_midi = 62;
    let bad_chain = TieChain {
        tie_id: 300,
        staff_id: 1,
        voice_id: 1,
        pitch_midi: 60,
        preferred_direction: TieDirection::Auto,
        notes: vec![
            make_note(9, 1, 1, 0, 480, 40.0, 50.0, StemDirection::Up),
            bad_pitch,
        ],
    };
    let pitch_err = plan_tie_chain(&bad_chain, &layout, &config);
    assert!(pitch_err.is_err());
    if let Err(err) = pitch_err {
        assert!(err.to_string().contains("音高不一致"));
    }
    Ok(())
}

#[test]
fn test_cubic_bezier_endpoints_and_bbox() -> Result<(), TieBreakError> {
    let config = TieArcConfig::default();
    let start = Point2D { x: 10.0, y: 50.0 };
    let end = Point2D { x: 90.0, y: 50.0 };
    let arc = build_cubic_tie_arc(start, end, TieDirection::Up, &config)?;
    let p_start = arc.evaluate(0.0);
    let p_end = arc.evaluate(1.0);
    assert!((p_start.x - start.x).abs() < 1e-9);
    assert!((p_start.y - start.y).abs() < 1e-9);
    assert!((p_end.x - end.x).abs() < 1e-9);
    assert!((p_end.y - end.y).abs() < 1e-9);
    let bbox = arc.bounding_box();
    assert!(bbox.min_x <= start.x && bbox.max_x >= end.x);
    assert!(bbox.min_y < start.y);
    Ok(())
}

#[test]
fn test_invalid_layout_and_config_messages_in_chinese() {
    let mut bad_cfg = TieArcConfig::default();
    bad_cfg.control_x_ratio = 0.6;
    let err = bad_cfg.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("延音线配置字段"));
    }

    let empty_layout = ScoreLayout::new(Vec::new(), Vec::new());
    assert!(empty_layout.is_err());
    if let Err(e) = empty_layout {
        assert!(e.to_string().contains("不能为空"));
    }
}
