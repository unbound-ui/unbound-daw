use super::*;

fn sample_triplet_group() -> TupletGroup {
    let ticks = distribute_tuplet_ticks(TupletRatio::triplet(), 480);
    assert!(ticks.is_ok());
    let slot_ticks = ticks.unwrap_or_default();
    let mut cursor = 0_u64;
    let mut members = Vec::new();
    for (idx, duration_ticks) in slot_ticks.into_iter().enumerate() {
        members.push(TupletMember {
            note_id: (idx as u64) + 1,
            start_tick: cursor,
            duration_ticks,
            written_duration_ticks: 480,
            beamed: true,
            staff_pos_sp: idx as f64 * 0.5,
            stem_up: true,
            has_flag_or_beam: true,
        });
        cursor += duration_ticks;
    }
    TupletGroup {
        id: 1,
        ratio: TupletRatio::triplet(),
        start_tick: 0,
        normal_unit_ticks: 480,
        members,
        nesting_depth: 0,
        bracket_visibility: TupletBracketVisibility::Auto,
        label_style: TupletLabelStyle::NumberOnly,
        placement_override: None,
    }
}

#[test]
fn ratio_validation_and_reduction() {
    assert!(matches!(
        TupletRatio::new(0, 2),
        Err(TupletSpecError::InvalidRatio {
            actual: 0,
            normal: 2
        })
    ));
    assert!(matches!(
        TupletRatio::new(3, 0),
        Err(TupletSpecError::InvalidRatio {
            actual: 3,
            normal: 0
        })
    ));
    assert!(matches!(
        TupletRatio::new(65, 4),
        Err(TupletSpecError::InvalidRatio {
            actual: 65,
            normal: 4
        })
    ));
    let sext = TupletRatio::sextuplet();
    let reduced = sext.reduced();
    assert_eq!(reduced.actual(), 3);
    assert_eq!(reduced.normal(), 2);
    assert_eq!(
        TupletRatio::duplet().format_label(TupletLabelStyle::Ratio),
        "2:3"
    );
    assert_eq!(
        TupletRatio::quadruplet().format_label(TupletLabelStyle::NumberOnly),
        "4"
    );
    assert_eq!(
        TupletRatio::quintuplet().format_label(TupletLabelStyle::Hidden),
        ""
    );
    assert_eq!(TupletRatio::septuplet().actual(), 7);
    assert!(!TupletRatio::triplet().is_identity());
    assert!(TupletRatio::new(4, 4).is_ok_and(TupletRatio::is_identity));
    assert_eq!(gcd_u16(0, 0), 1);
    assert_eq!(gcd_u16(12, 8), 4);
}

#[test]
fn duration_scaling_and_exact_distribution() {
    let ratio = TupletRatio::triplet();
    let scaled = ratio.scaled_duration_ticks(480);
    assert_eq!(scaled, Ok((320, 0)));
    assert_eq!(
        TupletRatio::triplet().scaled_duration_ticks(0),
        Err(TupletSpecError::ZeroBaseDuration)
    );
    assert_eq!(
        TupletRatio::triplet().expected_total_ticks(0),
        Err(TupletSpecError::ZeroBaseDuration)
    );
    let sept_slots = distribute_tuplet_ticks(TupletRatio::septuplet(), 480);
    assert!(sept_slots.is_ok());
    let slots = sept_slots.unwrap_or_default();
    assert_eq!(slots.len(), 7);
    let sum: u64 = slots.iter().sum();
    assert_eq!(sum, 1920);
}

#[test]
fn validate_triplet_and_error_paths() {
    let group = sample_triplet_group();
    let audit = validate_tuplet_group(&group, Some(3840), 4);
    assert!(audit.is_ok());
    let audit = match audit {
        Ok(value) => value,
        Err(err) => panic_free_unreachable(err),
    };
    assert!(audit.is_exact);
    assert_eq!(audit.expected_total_ticks, 960);
    assert_eq!(audit.actual_total_ticks, 960);
    assert_eq!(audit.residual_ticks, 0);
    assert_eq!(audit.remainder_distributed_ticks, 0);
    assert_eq!(audit.per_member_ticks, vec![320, 320, 320]);

    let mut overflow_group = group.clone();
    overflow_group.start_tick = 3200;
    assert!(matches!(
        validate_tuplet_group(&overflow_group, Some(3840), 4),
        Err(TupletSpecError::BarOverflow {
            start_tick: 3200,
            span_ticks: 960,
            bar_ticks: 3840
        })
    ));

    let mut empty_group = group.clone();
    empty_group.members.clear();
    assert_eq!(
        validate_tuplet_group(&empty_group, None, 4),
        Err(TupletSpecError::EmptyMembers)
    );

    let mut deep_group = group.clone();
    deep_group.nesting_depth = 5;
    assert!(matches!(
        validate_tuplet_group(&deep_group, None, 4),
        Err(TupletSpecError::NestingDepthExceeded {
            depth: 5,
            max_depth: 4
        })
    ));

    let mut non_mono = group.clone();
    non_mono.members[1].start_tick = 100;
    non_mono.members[0].start_tick = 200;
    assert!(matches!(
        validate_tuplet_group(&non_mono, None, 4),
        Err(TupletSpecError::NonMonotonicStart { index: 1, .. })
    ));

    let mut zero_dur = group.clone();
    zero_dur.members[2].duration_ticks = 0;
    assert!(matches!(
        validate_tuplet_group(&zero_dur, None, 4),
        Err(TupletSpecError::ZeroMemberDuration { index: 2 })
    ));

    let mut outside = group.clone();
    outside.members[2].duration_ticks = 500;
    assert!(matches!(
        validate_tuplet_group(&outside, None, 4),
        Err(TupletSpecError::MemberOutsideSpan { index: 2, .. })
    ));

    let mut mismatch = group;
    mismatch.members[0].duration_ticks = 300;
    assert!(matches!(
        validate_tuplet_group(&mismatch, None, 4),
        Err(TupletSpecError::DurationMismatch {
            expected_ticks: 960,
            actual_ticks: 940
        })
    ));
}

#[test]
fn bracket_visibility_placement_and_geometry() {
    let mut group = sample_triplet_group();
    assert!(!resolve_bracket_visibility(&group));
    assert_eq!(resolve_placement(&group), TupletPlacement::Above);

    group.members[1].beamed = false;
    assert!(resolve_bracket_visibility(&group));
    group.bracket_visibility = TupletBracketVisibility::Hide;
    assert!(!resolve_bracket_visibility(&group));
    group.bracket_visibility = TupletBracketVisibility::Show;
    assert!(resolve_bracket_visibility(&group));
    group.bracket_visibility = TupletBracketVisibility::Auto;

    group.members[0].stem_up = false;
    group.members[1].stem_up = false;
    assert_eq!(resolve_placement(&group), TupletPlacement::Below);
    group.placement_override = Some(TupletPlacement::Above);
    assert_eq!(resolve_placement(&group), TupletPlacement::Above);

    let params = TupletLayoutParams::default();
    let report = plan_tuplet_layout(&group, &[0.0, 2.5, 5.0], Some(3840), &params);
    assert!(report.is_ok());
    let report = match report {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    assert!(report.bar_aligned);
    assert_eq!(report.group_id, 1);
    assert_eq!(report.geometry.label_text, "3");
    assert!(report.geometry.slope.abs() <= params.max_slope + f64::EPSILON);
    assert!(report.geometry.label_gap_width_sp > 0.0);
    assert!(report.geometry.end_x_sp > report.geometry.start_x_sp);

    let mut nested = group.clone();
    nested.id = 2;
    nested.nesting_depth = 1;
    let outer_geo = compute_tuplet_bracket_geometry(&nested, &[0.0, 2.5, 5.0], &params);
    assert!(outer_geo.is_ok());
    let outer_geo = match outer_geo {
        Ok(value) => value,
        Err(err) => {
            assert!(err.to_string().is_empty());
            return;
        }
    };
    let cleared = check_nested_bracket_clearance(&outer_geo, &report.geometry, 1.5);
    assert_eq!(cleared, Ok(true));
    assert!(matches!(
        check_nested_bracket_clearance(&outer_geo, &report.geometry, -1.0),
        Err(TupletSpecError::InvalidGeometry { .. })
    ));
}

#[test]
fn geometry_error_and_chinese_messages() {
    let group = sample_triplet_group();
    let params = TupletLayoutParams::default();
    assert!(matches!(
        compute_tuplet_bracket_geometry(&group, &[0.0, 1.0], &params),
        Err(TupletSpecError::MemberCountMismatch {
            expected: 3,
            actual: 2
        })
    ));
    assert!(matches!(
        compute_tuplet_bracket_geometry(&group, &[0.0, f64::NAN, 2.0], &params),
        Err(TupletSpecError::InvalidCoordinate {
            field: "member_x_sp"
        })
    ));
    assert!(matches!(
        compute_tuplet_bracket_geometry(&group, &[2.0, 1.0, 3.0], &params),
        Err(TupletSpecError::InvalidGeometry { .. })
    ));

    let samples = [
        TupletSpecError::InvalidRatio {
            actual: 0,
            normal: 2,
        },
        TupletSpecError::ZeroBaseDuration,
        TupletSpecError::ZeroSpanDuration,
        TupletSpecError::EmptyMembers,
        TupletSpecError::MemberCountMismatch {
            expected: 3,
            actual: 2,
        },
        TupletSpecError::NonMonotonicStart {
            index: 1,
            previous: 200,
            current: 100,
        },
        TupletSpecError::ZeroMemberDuration { index: 0 },
        TupletSpecError::MemberOutsideSpan {
            index: 0,
            start_tick: 0,
            end_tick: 1200,
            span_end_tick: 960,
        },
        TupletSpecError::DurationMismatch {
            expected_ticks: 960,
            actual_ticks: 900,
        },
        TupletSpecError::NestingDepthExceeded {
            depth: 5,
            max_depth: 4,
        },
        TupletSpecError::InvalidCoordinate { field: "x" },
        TupletSpecError::InvalidGeometry {
            reason: "测试原因"
        },
        TupletSpecError::BarOverflow {
            start_tick: 3200,
            span_ticks: 960,
            bar_ticks: 3840,
        },
        TupletSpecError::ArithmeticOverflow {
            context: "测试溢出",
        },
    ];
    for err in samples {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(
            msg.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}

fn panic_free_unreachable(err: TupletSpecError) -> TupletDurationAudit {
    assert!(err.to_string().is_empty());
    TupletDurationAudit {
        expected_total_ticks: 0,
        actual_total_ticks: 0,
        residual_ticks: 0,
        is_exact: false,
        per_member_ticks: Vec::new(),
        remainder_distributed_ticks: 0,
    }
}
