use super::{
    BeamLayoutConfig, BeamPositionMode, BeamSpecError, BevelSlopePolicy, CollisionKind,
    CollisionSeverity, CrossStaffBeamGroup, GrandStaffMetrics, ObstacleBox, StaffSide,
    StemDirection, SubdivisionPolicy, VoiceBeamNote, audit_cross_staff_beam_layouts,
    describe_musicxml_cross_staff_beam_tokens, layout_cross_staff_voice_beam_group,
    layout_cross_staff_voice_beam_groups,
};

fn make_note(
    note_id: u64,
    tick: u64,
    staff_side: StaffSide,
    step: i32,
    x_sp: f64,
    beam_level: u8,
) -> VoiceBeamNote {
    VoiceBeamNote {
        note_id,
        voice_id: 1,
        tick,
        duration_ticks: 120,
        staff_side,
        diatonic_step_from_middle: step,
        x_sp,
        beam_level,
        is_grace: false,
        has_dot: false,
        chord_group_id: None,
    }
}

fn sample_cross_staff_group() -> CrossStaffBeamGroup {
    CrossStaffBeamGroup {
        group_id: 101,
        voice_id: 1,
        measure_index: 4,
        notes: vec![
            make_note(1, 0, StaffSide::Lower, 2, 0.0, 2),
            make_note(2, 120, StaffSide::Upper, -2, 3.0, 2),
            make_note(3, 240, StaffSide::Lower, 1, 6.0, 1),
            make_note(4, 360, StaffSide::Upper, -1, 9.0, 2),
        ],
        override_mode: None,
        override_offset_sp: None,
        obstacles: Vec::new(),
    }
}

#[test]
fn test_grand_staff_metrics_and_labels() {
    let metrics = GrandStaffMetrics::standard_piano();
    assert!(metrics.validate().is_ok());
    assert!((metrics.upper_staff_bottom_y_sp() - 4.0).abs() < 1e-9);
    assert!((metrics.lower_staff_top_y_sp() - 10.0).abs() < 1e-9);
    assert!((metrics.center_gap_midpoint_y_sp() - 7.0).abs() < 1e-9);
    assert!((metrics.lower_staff_bottom_y_sp() - 14.0).abs() < 1e-9);
    assert!((metrics.pt_from_sp(2.0) - 14.0).abs() < 1e-9);

    assert_eq!(StaffSide::Upper.label_zh(), "上谱表");
    assert_eq!(StaffSide::Lower.label_zh(), "下谱表");
    assert_eq!(StemDirection::Up.label_zh(), "向上");
    assert_eq!(StemDirection::Down.label_zh(), "向下");
    assert_eq!(
        BeamPositionMode::CenteredBetweenStaves.label_zh(),
        "双谱表居中"
    );
    assert_eq!(BevelSlopePolicy::FlatHorizontal.label_zh(), "水平符杠");
    assert_eq!(
        SubdivisionPolicy::PrimaryCenteredSecondaryOuter.label_zh(),
        "主杠居中次杠外展"
    );
    assert_eq!(
        CollisionKind::ObstacleOverlap.label_zh(),
        "符杠与避让框重叠"
    );
    assert_eq!(CollisionSeverity::Error.label_zh(), "错误");
}

#[test]
fn test_centered_cross_staff_layout_and_determinism() {
    let metrics = GrandStaffMetrics::standard_piano();
    let cfg = BeamLayoutConfig::classical_grand_staff();
    assert!(cfg.validate().is_ok());
    assert!(BeamLayoutConfig::modern_tight_knees().validate().is_ok());
    assert!(BeamLayoutConfig::harp_wide_corridor().validate().is_ok());
    assert!(BeamLayoutConfig::organ_manual_split().validate().is_ok());

    let group = sample_cross_staff_group();
    let res_a = layout_cross_staff_voice_beam_group(&group, &metrics, &cfg);
    assert!(res_a.is_ok());
    let res_b = layout_cross_staff_voice_beam_group(&group, &metrics, &cfg);
    assert!(res_b.is_ok());

    let (Ok(a), Ok(b)) = (res_a, res_b) else {
        return;
    };
    assert!(a.is_cross_staff);
    assert_eq!(a.columns.len(), 4);
    assert_eq!(a.checksum_fnv1a64, b.checksum_fnv1a64);
    assert_eq!(a.columns[0].stem_direction, StemDirection::Up);
    assert_eq!(a.columns[1].stem_direction, StemDirection::Down);
    assert!(a.columns[0].crosses_center_gap || a.columns[1].crosses_center_gap);
    assert!(!a.segments.is_empty());
    assert!(a.slope_ratio.abs() <= cfg.max_slope_ratio + 1e-9);
}

#[test]
fn test_subdivision_policies_and_stub_beams() {
    let metrics = GrandStaffMetrics::standard_piano();
    let group = CrossStaffBeamGroup {
        group_id: 202,
        voice_id: 2,
        measure_index: 7,
        notes: vec![
            make_note(10, 0, StaffSide::Upper, -3, 0.0, 3),
            make_note(11, 120, StaffSide::Lower, 3, 4.0, 1),
            make_note(12, 240, StaffSide::Upper, -2, 8.0, 2),
        ],
        override_mode: Some(BeamPositionMode::DynamicMeanMidpoint),
        override_offset_sp: None,
        obstacles: Vec::new(),
    };

    for policy in [
        SubdivisionPolicy::PrimaryCenteredSecondaryOuter,
        SubdivisionPolicy::AllCenteredSymmetric,
        SubdivisionPolicy::StackedTowardNotehead,
    ] {
        let mut cfg = BeamLayoutConfig::classical_grand_staff();
        cfg.subdivision_policy = policy;
        let result = layout_cross_staff_voice_beam_group(&group, &metrics, &cfg);
        assert!(result.is_ok());
        if let Ok(layout) = result {
            let stub_count = layout.segments.iter().filter(|s| s.is_stub).count();
            assert!(stub_count >= 2);
        }
    }
}

#[test]
fn test_obstacle_avoidance_and_audit_report() {
    let metrics = GrandStaffMetrics::standard_piano();
    let cfg = BeamLayoutConfig::classical_grand_staff();
    let mut group = sample_cross_staff_group();
    group.obstacles.push(ObstacleBox {
        obstacle_id: "dyn-fp".to_string(),
        x_min_sp: 2.0,
        x_max_sp: 7.0,
        y_min_sp: 6.4,
        y_max_sp: 7.6,
        label: "力度记号 fp".to_string(),
    });

    let layouts = layout_cross_staff_voice_beam_groups(&[group], &metrics, &cfg);
    assert!(layouts.is_ok());
    if let Ok(list) = layouts {
        assert_eq!(list.len(), 1);
        assert!(!list[0].warnings.is_empty());
        let report = audit_cross_staff_beam_layouts(&list);
        assert_eq!(report.total_groups, 1);
        assert_eq!(report.cross_staff_groups, 1);
        assert_eq!(report.total_columns, 4);
        assert!(report.warning_count >= 1);
    }
}

#[test]
fn test_chord_column_merging_and_musicxml_tokens() {
    let metrics = GrandStaffMetrics::standard_piano();
    let cfg = BeamLayoutConfig::harp_wide_corridor();
    let mut n1 = make_note(1, 0, StaffSide::Upper, -2, 0.0, 2);
    n1.chord_group_id = Some(99);
    let mut n2 = make_note(2, 0, StaffSide::Upper, -4, 0.0, 2);
    n2.chord_group_id = Some(99);
    let n3 = make_note(3, 120, StaffSide::Lower, 2, 3.5, 2);
    let group = CrossStaffBeamGroup {
        group_id: 303,
        voice_id: 1,
        measure_index: 9,
        notes: vec![n1, n2, n3],
        override_mode: None,
        override_offset_sp: None,
        obstacles: Vec::new(),
    };

    let result = layout_cross_staff_voice_beam_group(&group, &metrics, &cfg);
    assert!(result.is_ok());
    if let Ok(layout) = result {
        assert_eq!(layout.columns.len(), 2);
        assert_eq!(layout.columns[0].note_ids.len(), 2);
        assert!((layout.slope_ratio - 0.0).abs() < 1e-9);
        let tokens = describe_musicxml_cross_staff_beam_tokens(&layout);
        assert_eq!(tokens.len(), 2);
        assert!(tokens[0].contains("<beam number=\"1\">begin</beam>"));
        assert!(tokens[1].contains("<beam number=\"2\">end</beam>"));
    }
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let metrics = GrandStaffMetrics::standard_piano();
    let cfg = BeamLayoutConfig::classical_grand_staff();

    let bad_metrics = GrandStaffMetrics {
        staff_space_pt: -1.0,
        staff_lines: 5,
        inter_staff_gap_sp: 6.0,
    };
    assert!(bad_metrics.validate().is_err());

    let bad_lines = GrandStaffMetrics {
        staff_space_pt: 7.0,
        staff_lines: 1,
        inter_staff_gap_sp: 6.0,
    };
    assert!(matches!(
        bad_lines.validate(),
        Err(BeamSpecError::InvalidStaffLines(1))
    ));

    let empty = CrossStaffBeamGroup {
        group_id: 9,
        voice_id: 1,
        measure_index: 1,
        notes: Vec::new(),
        override_mode: None,
        override_offset_sp: None,
        obstacles: Vec::new(),
    };
    let err = layout_cross_staff_voice_beam_group(&empty, &metrics, &cfg);
    assert!(matches!(err, Err(BeamSpecError::EmptyNoteGroup(9))));
    if let Err(e) = err {
        assert!(e.to_string().contains("不包含任何音符"));
    }

    let dup = CrossStaffBeamGroup {
        group_id: 10,
        voice_id: 1,
        measure_index: 1,
        notes: vec![
            make_note(7, 0, StaffSide::Upper, 0, 0.0, 1),
            make_note(7, 120, StaffSide::Lower, 0, 2.0, 1),
        ],
        override_mode: None,
        override_offset_sp: None,
        obstacles: Vec::new(),
    };
    let dup_err = layout_cross_staff_voice_beam_group(&dup, &metrics, &cfg);
    assert!(matches!(
        dup_err,
        Err(BeamSpecError::DuplicateNoteId {
            group_id: 10,
            note_id: 7
        })
    ));
}
