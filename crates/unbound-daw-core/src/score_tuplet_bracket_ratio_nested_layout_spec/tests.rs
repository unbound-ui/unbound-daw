use super::*;

fn make_event(
    event_id: u64,
    x_center_sp: f64,
    head_y_sp: f64,
    stem_tip_y_sp: f64,
    stem_direction: StemDirection,
    duration_kind: NoteDurationKind,
    beam_group_id: Option<u64>,
) -> TupletNoteAnchor {
    TupletNoteAnchor {
        event_id,
        x_center_sp,
        head_y_sp,
        stem_tip_y_sp,
        stem_direction,
        duration_kind,
        dots: 0,
        is_rest: false,
        beam_group_id,
        is_flagged: false,
        flag_clearance_sp: 0.0,
    }
}

fn make_beamed_triplet_eighth(group_id: u64, start_event_id: u64, start_x: f64) -> TupletGroup {
    TupletGroup {
        group_id,
        ratio: TupletRatio::triplet(),
        normal_unit: NoteDurationKind::Eighth,
        children: vec![
            TupletChild::Event(make_event(
                start_event_id,
                start_x,
                0.0,
                3.5,
                StemDirection::Up,
                NoteDurationKind::Eighth,
                Some(10),
            )),
            TupletChild::Event(make_event(
                start_event_id + 1,
                start_x + 2.5,
                0.25,
                3.75,
                StemDirection::Up,
                NoteDurationKind::Eighth,
                Some(10),
            )),
            TupletChild::Event(make_event(
                start_event_id + 2,
                start_x + 5.0,
                0.5,
                4.0,
                StemDirection::Up,
                NoteDurationKind::Eighth,
                Some(10),
            )),
        ],
        style_override: None,
        bracket_mode_override: None,
        bracket_side_override: None,
        explicit_beam_slope: None,
    }
}

fn assert_ok<T, E: fmt::Display>(res: Result<T, E>) -> T {
    match res {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期成功但返回错误: {}", err);
            loop {}
        }
    }
}

fn assert_err<T, E>(res: Result<T, E>) -> E {
    match res {
        Ok(_) => {
            assert!(false, "预期返回错误但执行成功");
            loop {}
        }
        Err(err) => err,
    }
}

#[test]
fn rational_arithmetic_and_reduction() {
    assert_eq!(gcd_u128(12, 8), 4);
    assert_eq!(assert_ok(lcm_u128(6, 4)), 12);

    let a = assert_ok(Rational::new(2, 4));
    assert_eq!(a.as_reduced_pair(), (1, 2));
    assert_eq!(format!("{}", a), "1/2");

    let b = assert_ok(Rational::new(2, 3));
    let prod = assert_ok(a.checked_mul(b));
    assert_eq!(prod.as_reduced_pair(), (1, 3));

    let sum = assert_ok(a.checked_add(b));
    assert_eq!(sum.as_reduced_pair(), (7, 6));

    let diff = assert_ok(sum.checked_sub(a));
    assert_eq!(diff, b);

    let quot = assert_ok(b.checked_div(a));
    assert_eq!(quot.as_reduced_pair(), (4, 3));

    let err = assert_err(Rational::new(1, 0));
    assert!(matches!(err, TupletSpecError::DivisionByZero { .. }));
    assert!(format!("{}", err).contains("除零"));
}

#[test]
fn tuplet_ratios_and_labels() {
    let t = TupletRatio::triplet();
    let q = TupletRatio::quintuplet();
    let s = TupletRatio::septuplet();
    let sex = TupletRatio::sextuplet();

    assert_eq!(assert_ok(t.time_scale_factor()).as_reduced_pair(), (2, 3));
    assert_eq!(assert_ok(q.time_scale_factor()).as_reduced_pair(), (4, 5));
    assert_eq!(assert_ok(s.time_scale_factor()).as_reduced_pair(), (4, 7));
    assert!(sex.is_reducible());
    assert_eq!(assert_ok(sex.reduced()), TupletRatio::triplet());

    assert_eq!(
        t.display_label(TupletNumberStyle::NumberOnly, NoteDurationKind::Eighth),
        "3"
    );
    assert_eq!(
        q.display_label(TupletNumberStyle::RatioColon, NoteDurationKind::Sixteenth),
        "5:4"
    );
    assert_eq!(
        s.display_label(
            TupletNumberStyle::RatioWithNoteValue,
            NoteDurationKind::Sixteenth
        ),
        "716:416"
    );
    assert_eq!(
        t.display_label(TupletNumberStyle::Hidden, NoteDurationKind::Eighth),
        ""
    );

    let zero_err = assert_err(TupletRatio::new(0, 2));
    assert!(matches!(
        zero_err,
        TupletSpecError::ZeroRatioComponent { .. }
    ));
    let big_err = assert_err(TupletRatio::new(65, 4));
    assert!(matches!(
        big_err,
        TupletSpecError::RatioComponentTooLarge { .. }
    ));
}

#[test]
fn nested_tuplet_exact_rational_multiplication() {
    let inner_quintuplet = TupletGroup {
        group_id: 2,
        ratio: TupletRatio::quintuplet(),
        normal_unit: NoteDurationKind::Sixteenth,
        children: (0..5)
            .map(|idx| {
                TupletChild::Event(make_event(
                    20 + idx,
                    2.5 + (idx as f64) * 0.8,
                    0.5,
                    3.8,
                    StemDirection::Up,
                    NoteDurationKind::Sixteenth,
                    Some(200),
                ))
            })
            .collect(),
        style_override: Some(TupletNumberStyle::RatioColon),
        bracket_mode_override: None,
        bracket_side_override: None,
        explicit_beam_slope: None,
    };

    let outer_triplet = TupletGroup {
        group_id: 1,
        ratio: TupletRatio::triplet(),
        normal_unit: NoteDurationKind::Quarter,
        children: vec![
            TupletChild::Event(make_event(
                10,
                0.0,
                0.0,
                3.5,
                StemDirection::Up,
                NoteDurationKind::Quarter,
                None,
            )),
            TupletChild::Nested(inner_quintuplet),
            TupletChild::Event(make_event(
                11,
                8.0,
                0.0,
                3.5,
                StemDirection::Up,
                NoteDurationKind::Quarter,
                None,
            )),
        ],
        style_override: None,
        bracket_mode_override: None,
        bracket_side_override: None,
        explicit_beam_slope: None,
    };

    let limits = TupletValidationLimits::default();
    let config = TupletLayoutConfig::default();
    let plan = assert_ok(plan_tuplet_layout(&outer_triplet, &limits, &config));

    assert_eq!(plan.max_depth_seen, 1);
    assert_eq!(plan.total_events, 7);
    assert_eq!(plan.total_effective_duration.as_reduced_pair(), (1, 2));

    let inner_decision = plan.decisions.get(&2);
    assert!(inner_decision.is_some());
    if let Some(d) = inner_decision {
        assert!(d.visible);
        assert_eq!(d.reason, BracketDecisionReason::ShownNestedLayer);
        assert_eq!(d.label_text, "5:4");
    }

    let outer_bracket = plan.brackets.get(&1);
    let inner_bracket = plan.brackets.get(&2);
    assert!(outer_bracket.is_some());
    assert!(inner_bracket.is_some());
    if let (Some(outer_g), Some(inner_g)) = (outer_bracket, inner_bracket) {
        assert!(
            !outer_g
                .combined_bounds
                .overlaps(inner_g.combined_bounds, DEFAULT_EPSILON)
        );
    }
}

#[test]
fn bracket_auto_omission_on_full_beam() {
    let triplet = make_beamed_triplet_eighth(100, 1000, 1.0);
    let plan = assert_ok(plan_tuplet_layout(
        &triplet,
        &TupletValidationLimits::default(),
        &TupletLayoutConfig::default(),
    ));

    let decision = plan.decisions.get(&100);
    assert!(decision.is_some());
    if let Some(d) = decision {
        assert!(!d.visible);
        assert_eq!(d.reason, BracketDecisionReason::OmittedFullBeamCoverage);
        assert_eq!(d.beam_coverage, BeamCoverage::FullBeam);
    }
    assert!(plan.brackets.is_empty());
}

#[test]
fn bracket_shown_when_contains_rest_or_unbeamed() {
    let mut rest_triplet = make_beamed_triplet_eighth(101, 1100, 0.0);
    if let TupletChild::Event(ev) = &mut rest_triplet.children[1] {
        ev.is_rest = true;
        ev.beam_group_id = None;
    }

    let plan_rest = assert_ok(plan_tuplet_layout(
        &rest_triplet,
        &TupletValidationLimits::default(),
        &TupletLayoutConfig::default(),
    ));
    if let Some(d) = plan_rest.decisions.get(&101) {
        assert!(d.visible);
        assert_eq!(d.reason, BracketDecisionReason::ShownContainsRest);
    }

    let unbeamed_quarter = TupletGroup {
        group_id: 102,
        ratio: TupletRatio::triplet(),
        normal_unit: NoteDurationKind::Quarter,
        children: (0..3)
            .map(|i| {
                TupletChild::Event(make_event(
                    1200 + i,
                    (i as f64) * 3.0,
                    0.0,
                    3.5,
                    StemDirection::Up,
                    NoteDurationKind::Quarter,
                    None,
                ))
            })
            .collect(),
        style_override: None,
        bracket_mode_override: None,
        bracket_side_override: None,
        explicit_beam_slope: None,
    };
    let plan_quarter = assert_ok(plan_tuplet_layout(
        &unbeamed_quarter,
        &TupletValidationLimits::default(),
        &TupletLayoutConfig::default(),
    ));
    if let Some(d) = plan_quarter.decisions.get(&102) {
        assert!(d.visible);
        assert_eq!(d.reason, BracketDecisionReason::ShownUnbeamedOrLongNote);
    }
}

#[test]
fn broken_bracket_center_gap_and_slope_clamp() {
    let mut triplet = make_beamed_triplet_eighth(200, 2000, 0.0);
    triplet.bracket_mode_override = Some(TupletBracketVisibilityMode::AlwaysShow);
    triplet.explicit_beam_slope = Some(0.75);

    let config = TupletLayoutConfig::default();
    let plan = assert_ok(plan_tuplet_layout(
        &triplet,
        &TupletValidationLimits::default(),
        &config,
    ));

    let geom = plan.brackets.get(&200);
    assert!(geom.is_some());
    if let Some(g) = geom {
        assert!(g.slope_clamped);
        assert!(g.followed_beam_slope);
        assert!((g.slope - config.max_beam_slope).abs() < DEFAULT_EPSILON);
        assert!(g.numeral_rect.is_some());
        assert!(g.left_segment.is_some());
        assert!(g.right_segment.is_some());
        if let (Some(left), Some(right), Some(nr)) =
            (g.left_segment, g.right_segment, g.numeral_rect)
        {
            assert!(left.end.x < nr.min_x);
            assert!(right.start.x > nr.max_x);
        }
    }
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.code == "TUPLET_SLOPE_CLAMPED")
    );
}

#[test]
fn flag_avoidance_and_measure_conservation() {
    let mut flagged = make_beamed_triplet_eighth(300, 3000, 0.0);
    flagged.bracket_mode_override = Some(TupletBracketVisibilityMode::AlwaysShow);
    if let TupletChild::Event(ev) = &mut flagged.children[0] {
        ev.is_flagged = true;
        ev.flag_clearance_sp = 0.7;
        ev.beam_group_id = None;
    }

    let plain = {
        let mut p = make_beamed_triplet_eighth(301, 3100, 0.0);
        p.bracket_mode_override = Some(TupletBracketVisibilityMode::AlwaysShow);
        p
    };

    let config = TupletLayoutConfig::default();
    let limits = TupletValidationLimits::default();
    let plan_flagged = assert_ok(plan_tuplet_layout(&flagged, &limits, &config));
    let plan_plain = assert_ok(plan_tuplet_layout(&plain, &limits, &config));

    if let (Some(gf), Some(gp)) = (
        plan_flagged.brackets.get(&300),
        plan_plain.brackets.get(&301),
    ) {
        assert!(gf.flag_avoidance_shift_sp > 0.0);
        assert!(gf.start_y_sp > gp.start_y_sp);
    }

    let t1 = make_beamed_triplet_eighth(400, 4000, 0.0);
    let t2 = make_beamed_triplet_eighth(401, 4100, 10.0);
    let extra = assert_ok(Rational::new(1, 2));
    let expected = Rational::one();
    let report = assert_ok(verify_measure_tuplet_conservation(
        &[t1, t2],
        extra,
        expected,
        &limits,
    ));
    assert!(report.is_exact_match);
    assert_eq!(report.group_count, 2);
    assert_eq!(report.total_effective_duration, Rational::one());
}

#[test]
fn depth_limit_duplicates_and_chinese_errors() {
    let leaf = make_beamed_triplet_eighth(10, 100, 0.0);
    let parent = TupletGroup {
        group_id: 9,
        ratio: TupletRatio::triplet(),
        normal_unit: NoteDurationKind::Quarter,
        children: vec![
            TupletChild::Nested(leaf),
            TupletChild::Event(make_event(
                200,
                8.0,
                0.0,
                3.5,
                StemDirection::Up,
                NoteDurationKind::Quarter,
                None,
            )),
            TupletChild::Event(make_event(
                201,
                11.0,
                0.0,
                3.5,
                StemDirection::Up,
                NoteDurationKind::Quarter,
                None,
            )),
        ],
        style_override: None,
        bracket_mode_override: None,
        bracket_side_override: None,
        explicit_beam_slope: None,
    };

    let strict_limits = TupletValidationLimits {
        max_nesting_depth: 0,
        ..TupletValidationLimits::default()
    };
    let err_depth = assert_err(validate_tuplet_tree(&parent, &strict_limits));
    assert!(matches!(
        err_depth,
        TupletSpecError::NestingDepthExceeded { .. }
    ));
    assert!(format!("{}", err_depth).contains("嵌套深度"));

    let mut dup_group = make_beamed_triplet_eighth(50, 500, 0.0);
    if let TupletChild::Event(ev) = &mut dup_group.children[1] {
        ev.event_id = 500;
    }
    let err_dup = assert_err(validate_tuplet_tree(
        &dup_group,
        &TupletValidationLimits::default(),
    ));
    assert!(matches!(err_dup, TupletSpecError::DuplicateEventId { .. }));
    assert!(format!("{}", err_dup).contains("重复"));

    let mut bad_cfg = TupletLayoutConfig::default();
    bad_cfg.bracket_thickness_sp = -1.0;
    let err_cfg = assert_err(bad_cfg.validate());
    assert!(matches!(
        err_cfg,
        TupletSpecError::InvalidGeometryValue { .. }
    ));
    assert!(format!("{}", err_cfg).contains("非法"));
}

#[test]
fn deterministic_fingerprint_repeatability() {
    let mut t1 = make_beamed_triplet_eighth(900, 9000, 0.0);
    t1.bracket_mode_override = Some(TupletBracketVisibilityMode::AlwaysShow);
    let t2 = t1.clone();
    let limits = TupletValidationLimits::default();
    let config = TupletLayoutConfig::default();
    let p1 = assert_ok(plan_tuplet_layout(&t1, &limits, &config));
    let p2 = assert_ok(plan_tuplet_layout(&t2, &limits, &config));
    assert_eq!(p1.fingerprint_fnv1a64, p2.fingerprint_fnv1a64);
    assert_ne!(p1.fingerprint_fnv1a64, 0);
}
