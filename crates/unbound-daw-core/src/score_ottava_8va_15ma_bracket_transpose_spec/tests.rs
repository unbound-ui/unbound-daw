use super::{
    BracketPlacement, LineStyle, OttavaBracketPlanner, OttavaError, OttavaKind, OttavaSpan,
    StaffClef, SystemWindow, TickSpan,
};

fn make_span(
    id: u64,
    staff_id: u32,
    voice_id: Option<u32>,
    kind: OttavaKind,
    start: u64,
    end: u64,
    show_loco: bool,
    allow_cross: bool,
) -> OttavaSpan {
    let span = match TickSpan::new(start, end) {
        Ok(v) => v,
        Err(_) => TickSpan {
            start_tick: start,
            end_tick: end,
        },
    };
    OttavaSpan {
        id,
        staff_id,
        voice_id,
        kind,
        span,
        show_loco_at_end: show_loco,
        allow_cross_system: allow_cross,
        line_style: LineStyle::Dashed,
    }
}

#[test]
fn kind_offsets_labels_and_clef_compatibility() {
    assert_eq!(OttavaKind::OctaveUp8va.semitone_offset(), 12);
    assert_eq!(OttavaKind::OctaveUp8va.diatonic_step_offset(), 7);
    assert_eq!(OttavaKind::OctaveUp8va.label(), "8va");
    assert_eq!(OttavaKind::OctaveUp8va.continuation_label(), "(8va)");
    assert_eq!(
        OttavaKind::OctaveUp8va.placement(),
        BracketPlacement::AboveStaff
    );
    assert!(OttavaKind::OctaveUp8va.is_above());
    assert!(OttavaKind::OctaveUp8va.is_recommended_for_clef(StaffClef::Treble));
    assert!(!OttavaKind::OctaveUp8va.is_recommended_for_clef(StaffClef::Bass));

    assert_eq!(OttavaKind::OctaveDown8vb.semitone_offset(), -12);
    assert_eq!(OttavaKind::OctaveDown8vb.diatonic_step_offset(), -7);
    assert_eq!(OttavaKind::OctaveDown8vb.label(), "8vb");
    assert_eq!(OttavaKind::OctaveDown8vb.continuation_label(), "(8vb)");
    assert!(!OttavaKind::OctaveDown8vb.is_above());
    assert!(OttavaKind::OctaveDown8vb.is_recommended_for_clef(StaffClef::Bass));

    assert_eq!(OttavaKind::TwoOctavesUp15ma.semitone_offset(), 24);
    assert_eq!(OttavaKind::TwoOctavesUp15ma.diatonic_step_offset(), 14);
    assert_eq!(OttavaKind::TwoOctavesUp15ma.label(), "15ma");
    assert!(OttavaKind::TwoOctavesUp15ma.is_above());

    assert_eq!(OttavaKind::TwoOctavesDown15mb.semitone_offset(), -24);
    assert_eq!(OttavaKind::TwoOctavesDown15mb.diatonic_step_offset(), -14);
    assert_eq!(OttavaKind::TwoOctavesDown15mb.label(), "15mb");
    assert!(!OttavaKind::TwoOctavesDown15mb.is_above());
}

#[test]
fn pitch_mapping_roundtrip_and_voice_override() {
    let mut planner = OttavaBracketPlanner::new();
    let staff_wide = make_span(1, 0, None, OttavaKind::OctaveUp8va, 0, 1920, true, true);
    let voice_two = make_span(
        2,
        0,
        Some(2),
        OttavaKind::TwoOctavesUp15ma,
        480,
        960,
        false,
        true,
    );
    assert!(planner.register_span(staff_wide).is_ok());
    assert!(planner.register_span(voice_two).is_ok());
    assert_eq!(planner.len(), 2);

    let m1 = planner.map_sounding_to_written(0, 1, 500, 84);
    assert!(m1.is_ok());
    if let Ok(mapped) = m1 {
        assert_eq!(mapped.written_midi, 72);
        assert_eq!(mapped.applied_ottava_id, Some(1));
        assert!(!mapped.out_of_midi_range);
    }

    let m2 = planner.map_sounding_to_written(0, 2, 500, 84);
    assert!(m2.is_ok());
    if let Ok(mapped) = m2 {
        assert_eq!(mapped.written_midi, 60);
        assert_eq!(mapped.applied_ottava_id, Some(2));
        assert_eq!(mapped.applied_kind, Some(OttavaKind::TwoOctavesUp15ma));
    }

    let back = planner.map_written_to_sounding(0, 2, 500, 60);
    assert!(back.is_ok());
    if let Ok(mapped) = back {
        assert_eq!(mapped.sounding_midi, 84);
    }

    let notes = [(0, 1, 100, 84), (0, 2, 500, 96), (0, 1, 2000, 60)];
    assert_eq!(planner.audit_transposition_consistency(&notes), Ok(3));
}

#[test]
fn out_of_range_midi_flagged_properly() {
    let mut planner = OttavaBracketPlanner::new();
    let span = make_span(
        10,
        1,
        None,
        OttavaKind::TwoOctavesUp15ma,
        0,
        480,
        false,
        true,
    );
    assert!(planner.register_span(span).is_ok());

    let mapped = planner.map_sounding_to_written(1, 0, 100, 12);
    assert!(mapped.is_ok());
    if let Ok(m) = mapped {
        assert_eq!(m.written_midi, -12);
        assert!(m.out_of_midi_range);
        assert_eq!(m.written_midi_u8(), None);
    }
}

#[test]
fn overlap_and_duplicate_validation() {
    let mut planner = OttavaBracketPlanner::new();
    let a = make_span(1, 0, None, OttavaKind::OctaveUp8va, 0, 960, true, true);
    let dup = make_span(
        1,
        0,
        None,
        OttavaKind::OctaveDown8vb,
        1000,
        1200,
        false,
        true,
    );
    let conflict = make_span(
        2,
        0,
        None,
        OttavaKind::TwoOctavesUp15ma,
        480,
        1200,
        false,
        true,
    );
    let opposite_side = make_span(
        3,
        0,
        None,
        OttavaKind::OctaveDown8vb,
        480,
        1200,
        false,
        true,
    );

    assert!(planner.register_span(a).is_ok());
    assert_eq!(
        planner.register_span(dup),
        Err(OttavaError::DuplicateSpanId { id: 1 })
    );
    assert_eq!(
        planner.register_span(conflict),
        Err(OttavaError::ConflictingOverlap {
            existing_id: 1,
            new_id: 2,
            staff_id: 0,
        })
    );
    assert!(planner.register_span(opposite_side).is_ok());
    assert_eq!(planner.remove_span(3).map(|s| s.id), Some(3));
    assert_eq!(planner.len(), 1);
}

#[test]
fn cross_system_splitting_and_loco_markers() {
    let mut planner = OttavaBracketPlanner::new();
    let span = make_span(7, 0, None, OttavaKind::OctaveUp8va, 240, 2160, true, true);
    assert!(planner.register_span(span).is_ok());

    let systems = [
        SystemWindow {
            system_index: 0,
            span: TickSpan {
                start_tick: 0,
                end_tick: 960,
            },
            staff_y_top: 100.0,
            staff_y_bottom: 140.0,
            x_start: 50.0,
            x_end: 450.0,
        },
        SystemWindow {
            system_index: 1,
            span: TickSpan {
                start_tick: 960,
                end_tick: 1920,
            },
            staff_y_top: 220.0,
            staff_y_bottom: 260.0,
            x_start: 50.0,
            x_end: 450.0,
        },
        SystemWindow {
            system_index: 2,
            span: TickSpan {
                start_tick: 1920,
                end_tick: 2880,
            },
            staff_y_top: 340.0,
            staff_y_bottom: 380.0,
            x_start: 50.0,
            x_end: 450.0,
        },
    ];

    let result = planner.split_across_systems(&systems, 0, 12.0, 10.0);
    assert!(result.is_ok());
    if let Ok((segs, locos)) = result {
        assert_eq!(segs.len(), 3);
        assert_eq!(locos.len(), 1);

        assert!(segs[0].is_first_segment);
        assert!(!segs[0].is_last_segment);
        assert!(!segs[0].use_parenthesized_label);
        assert!(!segs[0].draw_right_hook);
        assert!(!segs[0].draw_loco_marker);
        assert!((segs[0].x_start - 150.0).abs() < 1e-6);
        assert!((segs[0].x_end - 450.0).abs() < 1e-6);
        assert!((segs[0].y_anchor - 88.0).abs() < 1e-6);

        assert!(!segs[1].is_first_segment);
        assert!(!segs[1].is_last_segment);
        assert!(segs[1].use_parenthesized_label);
        assert!(!segs[1].draw_right_hook);
        assert!((segs[1].x_start - 50.0).abs() < 1e-6);
        assert!((segs[1].x_end - 450.0).abs() < 1e-6);

        assert!(!segs[2].is_first_segment);
        assert!(segs[2].is_last_segment);
        assert!(segs[2].use_parenthesized_label);
        assert!(segs[2].draw_right_hook);
        assert!(segs[2].draw_loco_marker);
        assert!((segs[2].x_start - 50.0).abs() < 1e-6);
        assert!((segs[2].x_end - 150.0).abs() < 1e-6);

        assert_eq!(locos[0].ottava_id, 7);
        assert_eq!(locos[0].tick, 2160);
        assert_eq!(locos[0].system_index, 2);
    }
}

#[test]
fn cross_system_disallowed_and_tier_stacking() {
    let mut planner = OttavaBracketPlanner::new();
    let s1 = make_span(1, 0, Some(1), OttavaKind::OctaveUp8va, 0, 480, false, true);
    let s2 = make_span(
        2,
        0,
        Some(2),
        OttavaKind::TwoOctavesUp15ma,
        120,
        600,
        false,
        true,
    );
    assert!(planner.register_span(s1).is_ok());
    assert!(planner.register_span(s2).is_ok());

    let systems = [SystemWindow {
        system_index: 0,
        span: TickSpan {
            start_tick: 0,
            end_tick: 960,
        },
        staff_y_top: 100.0,
        staff_y_bottom: 140.0,
        x_start: 0.0,
        x_end: 400.0,
    }];

    let res = planner.split_across_systems(&systems, 0, 10.0, 14.0);
    assert!(res.is_ok());
    if let Ok((segs, _)) = res {
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].stack_tier, 0);
        assert_eq!(segs[1].stack_tier, 1);
        assert!((segs[0].y_anchor - 90.0).abs() < 1e-6);
        assert!((segs[1].y_anchor - 76.0).abs() < 1e-6);
    }

    let mut strict = OttavaBracketPlanner::new();
    let no_cross = make_span(9, 0, None, OttavaKind::OctaveUp8va, 0, 1200, false, false);
    assert!(strict.register_span(no_cross).is_ok());
    let two_sys = [
        SystemWindow {
            system_index: 0,
            span: TickSpan {
                start_tick: 0,
                end_tick: 960,
            },
            staff_y_top: 100.0,
            staff_y_bottom: 140.0,
            x_start: 0.0,
            x_end: 400.0,
        },
        SystemWindow {
            system_index: 1,
            span: TickSpan {
                start_tick: 960,
                end_tick: 1920,
            },
            staff_y_top: 200.0,
            staff_y_bottom: 240.0,
            x_start: 0.0,
            x_end: 400.0,
        },
    ];
    assert_eq!(
        strict.split_across_systems(&two_sys, 0, 10.0, 12.0),
        Err(OttavaError::CrossSystemDisallowed { ottava_id: 9 })
    );

    let counts = planner.summary_by_kind(0);
    assert_eq!(counts.get(&OttavaKind::OctaveUp8va), Some(&1));
    assert_eq!(counts.get(&OttavaKind::TwoOctavesUp15ma), Some(&1));
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = OttavaError::EmptySystems;
    assert!(err.to_string().contains("谱行"));
    let err2 = OttavaError::CrossSystemDisallowed { ottava_id: 42 };
    assert!(err2.to_string().contains("跨行"));
}
