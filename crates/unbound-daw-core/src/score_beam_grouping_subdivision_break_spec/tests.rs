use super::*;

fn note(id: u64, start_tick: u32, duration_ticks: u32, beam_level: u8, pos: i16) -> BeamEvent {
    BeamEvent {
        id,
        start_tick,
        duration_ticks,
        beam_level,
        kind: EventKind::Note {
            staff_position: pos,
        },
        is_tuplet: false,
        force_break_before: false,
        force_break_level: None,
    }
}

fn rest(id: u64, start_tick: u32, duration_ticks: u32, beam_level: u8) -> BeamEvent {
    BeamEvent {
        id,
        start_tick,
        duration_ticks,
        beam_level,
        kind: EventKind::Rest,
        is_tuplet: false,
        force_break_before: false,
        force_break_level: None,
    }
}

#[test]
fn time_signature_validation_and_compound_groups() {
    assert!(TimeSignature::new(0, 4, 960).is_err());
    assert!(TimeSignature::new(4, 3, 960).is_err());
    assert!(TimeSignature::new(4, 4, 0).is_err());

    let ts_4_4 = TimeSignature::new(4, 4, 960).ok().unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
        ppq: 960,
    });
    assert_eq!(ts_4_4.measure_ticks(), 3840);
    assert!(!ts_4_4.is_compound());
    assert_eq!(ts_4_4.default_beat_group_ticks(), vec![960, 960, 960, 960]);

    let ts_6_8 = TimeSignature::new(6, 8, 960).ok().unwrap_or(TimeSignature {
        numerator: 6,
        denominator: 8,
        ppq: 960,
    });
    assert!(ts_6_8.is_compound());
    assert_eq!(ts_6_8.default_beat_group_ticks(), vec![1440, 1440]);

    let ts_7_8 = TimeSignature::new(7, 8, 960).ok().unwrap_or(TimeSignature {
        numerator: 7,
        denominator: 8,
        ppq: 960,
    });
    assert!(ts_7_8.is_irregular());
    assert_eq!(ts_7_8.default_beat_group_ticks(), vec![960, 960, 1440]);
}

#[test]
fn standard_4_4_half_measure_eighths_grouping() {
    let ts = TimeSignature::new(4, 4, 960).ok().unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
        ppq: 960,
    });
    let mut cfg = BeamRuleConfig::standard_default();
    cfg.grouping_mode = BeamGroupingMode::HalfMeasureEighths;

    let events: Vec<BeamEvent> = (0..8)
        .map(|i| note(i + 1, (i as u32) * 480, 480, 1, (i as i16) - 3))
        .collect();
    let report = match build_beam_plan(&events, &ts, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(report.is_valid());
    assert_eq!(report.groups.len(), 2);
    assert_eq!(report.groups[0].event_ids, vec![1, 2, 3, 4]);
    assert_eq!(report.groups[1].event_ids, vec![5, 6, 7, 8]);
    assert_eq!(report.by_level_counts.get(&1), Some(&2));
}

#[test]
fn subdivision_breaks_sixteenths_on_beat_boundary() {
    let ts = TimeSignature::new(4, 4, 960).ok().unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
        ppq: 960,
    });
    let mut cfg = BeamRuleConfig::standard_default();
    cfg.grouping_mode = BeamGroupingMode::HalfMeasureEighths;
    cfg.subdivision_policy = SubdivisionBreakPolicy::PerBeatUnit;

    let events: Vec<BeamEvent> = (0..8)
        .map(|i| note(i + 1, (i as u32) * 240, 240, 2, 0))
        .collect();
    let report = match build_beam_plan(&events, &ts, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(report.is_valid());
    assert_eq!(report.groups.len(), 1);
    let g = &report.groups[0];
    assert_eq!(g.subdivision_breaks.len(), 1);
    assert_eq!(g.subdivision_breaks[0].kept_levels, 1);
    assert_eq!(
        g.subdivision_breaks[0].reason,
        BeamBreakReason::SubdivisionBoundary
    );
    let level1_count = g.segments.iter().filter(|s| s.level == 1).count();
    let level2_count = g.segments.iter().filter(|s| s.level == 2).count();
    assert_eq!(level1_count, 1);
    assert_eq!(level2_count, 2);
}

#[test]
fn rest_spanning_policies_behave_distinctly() {
    let ts = TimeSignature::new(4, 4, 960).ok().unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
        ppq: 960,
    });
    let events = vec![
        note(1, 0, 240, 2, -1),
        rest(2, 240, 240, 2),
        note(3, 480, 240, 2, 1),
        note(4, 720, 240, 2, 0),
    ];

    let strict_cfg = BeamRuleConfig::standard_default();
    let strict_report = match build_beam_plan(&events, &ts, &strict_cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(strict_report.is_valid());
    assert_eq!(strict_report.groups.len(), 1);
    assert_eq!(strict_report.groups[0].event_ids, vec![3, 4]);
    assert!(strict_report.rest_spanning_groups.is_empty());

    let mut primary_only = BeamRuleConfig::standard_default();
    primary_only.rest_policy = RestSpanningPolicy::AllowPrimaryOnlyOverRest;
    let primary_report = match build_beam_plan(&events, &ts, &primary_only) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(primary_report.is_valid());
    assert_eq!(primary_report.groups.len(), 1);
    assert!(primary_report.groups[0].spans_rest);
    assert_eq!(primary_report.rest_spanning_groups.len(), 1);
    assert_eq!(primary_report.groups[0].event_ids, vec![1, 2, 3, 4]);
}

#[test]
fn validate_rest_spanning_rejects_outer_rests_and_strict_inner_rest() {
    let n1 = note(1, 0, 240, 1, 0);
    let r1 = rest(2, 240, 240, 1);
    let n2 = note(3, 480, 240, 1, 0);

    assert!(
        validate_rest_spanning_rule(&[&r1, &n1], RestSpanningPolicy::AllowInnerRestWithinBeat)
            .is_err()
    );
    assert!(
        validate_rest_spanning_rule(&[&n1, &r1], RestSpanningPolicy::AllowInnerRestWithinBeat)
            .is_err()
    );
    assert!(
        validate_rest_spanning_rule(&[&n1, &r1, &n2], RestSpanningPolicy::AlwaysBreakAtRest)
            .is_err()
    );
    assert_eq!(
        validate_rest_spanning_rule(
            &[&n1, &r1, &n2],
            RestSpanningPolicy::AllowInnerRestWithinBeat
        ),
        Ok(true)
    );
}

#[test]
fn slope_clamping_and_stem_direction_rules() {
    assert_eq!(
        compute_clamped_slope_permille(&[(0, 0), (480, 0), (960, 0)], -250, 250),
        0
    );
    assert_eq!(
        compute_clamped_slope_permille(&[(0, 0), (480, 4), (960, 0)], -250, 250),
        0
    );
    let steep = compute_clamped_slope_permille(&[(0, -8), (240, 8)], -250, 250);
    assert_eq!(steep, 250);
    let steep_neg = compute_clamped_slope_permille(&[(0, 8), (240, -8)], -250, 250);
    assert_eq!(steep_neg, -250);

    assert_eq!(determine_stem_direction(&[-4, -2, 0]), StemDirection::Up);
    assert_eq!(determine_stem_direction(&[0, 2, 5]), StemDirection::Down);
    assert_eq!(determine_stem_direction(&[0, 0]), StemDirection::Up);
}

#[test]
fn tuplet_boundary_and_hook_directions() {
    let ts = TimeSignature::new(4, 4, 960).ok().unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
        ppq: 960,
    });
    let cfg = BeamRuleConfig::standard_default();
    let mut t1 = note(1, 0, 160, 1, 0);
    t1.is_tuplet = true;
    let mut t2 = note(2, 160, 160, 1, 1);
    t2.is_tuplet = true;
    let n3 = note(3, 320, 320, 1, 0);
    let n4 = note(4, 640, 320, 1, 2);

    let report = match build_beam_plan(&[t1, t2, n3, n4], &ts, &cfg) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(report.is_valid());
    assert_eq!(report.groups.len(), 2);
    assert!(
        report
            .breaks
            .iter()
            .any(|b| b.reason == BeamBreakReason::TupletBoundary)
    );

    assert_eq!(
        hook_direction_for_isolated_level(0, 3, 0, 0, 960),
        BeamHookDirection::Right
    );
    assert_eq!(
        hook_direction_for_isolated_level(2, 3, 720, 0, 960),
        BeamHookDirection::Left
    );
    assert_eq!(
        hook_direction_for_isolated_level(1, 3, 240, 0, 960),
        BeamHookDirection::Right
    );
}

#[test]
fn audit_detects_slope_cross_beat_and_hierarchy_violations() {
    let ts = TimeSignature::new(4, 4, 960).ok().unwrap_or(TimeSignature {
        numerator: 4,
        denominator: 4,
        ppq: 960,
    });
    let cfg = BeamRuleConfig::standard_default();
    let events = vec![note(1, 480, 480, 2, 0), note(2, 960, 480, 2, 1)];
    let bad_group = BeamGroup {
        group_id: 0,
        beat_group_index: 0,
        event_ids: vec![1, 2],
        start_tick: 480,
        end_tick: 1440,
        max_beam_level: 2,
        stem_direction: StemDirection::Up,
        slope_permille: 400,
        spans_rest: false,
        segments: vec![BeamSegment {
            level: 2,
            start_event_id: 1,
            end_event_id: 2,
            start_tick: 480,
            end_tick: 1440,
            segment_type: BeamSegmentType::Continuous,
        }],
        subdivision_breaks: Vec::new(),
    };

    let issues = match audit_beam_groups(&[bad_group], &events, &ts, &cfg) {
        Ok(list) => list,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert!(
        issues
            .iter()
            .any(|i| i.kind == BeamAuditIssueKind::SlopeOutOfRange)
    );
    assert!(
        issues
            .iter()
            .any(|i| i.kind == BeamAuditIssueKind::GroupCrossesBeatBoundary)
    );
    assert!(
        issues
            .iter()
            .any(|i| i.kind == BeamAuditIssueKind::InvalidSubdivisionHierarchy)
    );
}
