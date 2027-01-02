use super::{
    MeasureBoundarySpec, MeterKind, NoteUnitSymbol, PlacementSide, Rational, ScoreEventInput,
    TupletBracketPolicy, TupletBracketVisibilityReason, TupletLabelPolicy, TupletLayoutConfig,
    TupletRatio, TupletSpanInput, TupletSpecError, build_tuplet_layout_plan, format_tuplet_label,
};

fn rat(num: u64, den: u64) -> Rational {
    match Rational::new(num, den) {
        Ok(value) => value,
        Err(_) => Rational::zero(),
    }
}

fn ratio(actual: u32, normal: u32) -> Result<TupletRatio, TupletSpecError> {
    TupletRatio::new(actual, normal)
}

fn make_event(
    event_id: u32,
    measure_index: u32,
    num: u64,
    den: u64,
    is_rest: bool,
    beam_group_id: Option<u32>,
    beam_side: Option<PlacementSide>,
    x_milli_spaces: i64,
    anchor_y_milli_spaces: i64,
) -> ScoreEventInput {
    ScoreEventInput {
        event_id,
        measure_index,
        written_duration: rat(num, den),
        is_rest,
        beam_group_id,
        beam_side,
        x_milli_spaces,
        anchor_y_milli_spaces,
    }
}

#[test]
fn rational_exact_arithmetic_and_reduction() -> Result<(), TupletSpecError> {
    let a = Rational::new(2, 6)?;
    assert_eq!(a.numerator(), 1);
    assert_eq!(a.denominator(), 3);

    let b = Rational::new(1, 6)?;
    let sum = a.checked_add(b)?;
    assert_eq!(sum, Rational::new(1, 2)?);

    let diff = sum.checked_sub(a)?;
    assert_eq!(diff, b);

    let prod = Rational::new(2, 3)?.checked_mul(Rational::new(4, 5)?)?;
    assert_eq!(prod, Rational::new(8, 15)?);

    let quot = prod.checked_div(Rational::new(2, 3)?)?;
    assert_eq!(quot, Rational::new(4, 5)?);

    assert_eq!(Rational::new(1, 0), Err(TupletSpecError::ZeroDenominator));
    assert_eq!(b.checked_sub(a), Err(TupletSpecError::NegativeSubtraction));
    assert_eq!(
        a.checked_div(Rational::zero()),
        Err(TupletSpecError::DivisionByZero)
    );
    Ok(())
}

#[test]
fn ratio_validation_and_label_formatting_policies() -> Result<(), TupletSpecError> {
    assert_eq!(
        TupletRatio::new(0, 2),
        Err(TupletSpecError::InvalidRatio {
            actual: 0,
            normal: 2
        })
    );
    assert_eq!(
        TupletRatio::new(3, 3),
        Err(TupletSpecError::InvalidRatio {
            actual: 3,
            normal: 3
        })
    );

    let r32 = ratio(3, 2)?;
    let r54 = ratio(5, 4)?;
    let r74 = ratio(7, 4)?;
    let r23 = ratio(2, 3)?;

    assert_eq!(
        format_tuplet_label(
            r32,
            NoteUnitSymbol::Eighth,
            TupletLabelPolicy::AutoStandard,
            MeterKind::Simple
        ),
        "3"
    );
    assert_eq!(
        format_tuplet_label(
            r54,
            NoteUnitSymbol::Sixteenth,
            TupletLabelPolicy::AutoStandard,
            MeterKind::Simple
        ),
        "5:4"
    );
    assert_eq!(
        format_tuplet_label(
            r74,
            NoteUnitSymbol::Sixteenth,
            TupletLabelPolicy::AutoStandard,
            MeterKind::Simple
        ),
        "7:4"
    );
    assert_eq!(
        format_tuplet_label(
            r23,
            NoteUnitSymbol::Eighth,
            TupletLabelPolicy::AutoStandard,
            MeterKind::Compound
        ),
        "2"
    );
    assert_eq!(
        format_tuplet_label(
            r54,
            NoteUnitSymbol::Sixteenth,
            TupletLabelPolicy::RatioWithUnitSymbol,
            MeterKind::Simple
        ),
        "5𝅘𝅥𝅯:4𝅘𝅥𝅯"
    );
    assert_eq!(
        format_tuplet_label(
            r32,
            NoteUnitSymbol::Quarter,
            TupletLabelPolicy::NumeralWithUnitSymbol,
            MeterKind::Simple
        ),
        "3♩"
    );
    assert_eq!(
        format_tuplet_label(
            r32,
            NoteUnitSymbol::Eighth,
            TupletLabelPolicy::Hidden,
            MeterKind::Simple
        ),
        ""
    );
    Ok(())
}

#[test]
fn simple_triplet_full_beam_hides_bracket_with_exact_duration() -> Result<(), TupletSpecError> {
    let measures = vec![MeasureBoundarySpec {
        measure_index: 1,
        capacity: rat(4, 4),
    }];
    let events = vec![
        make_event(
            1,
            1,
            1,
            8,
            false,
            Some(10),
            Some(PlacementSide::Above),
            1000,
            2000,
        ),
        make_event(
            2,
            1,
            1,
            8,
            false,
            Some(10),
            Some(PlacementSide::Above),
            2500,
            2200,
        ),
        make_event(
            3,
            1,
            1,
            8,
            false,
            Some(10),
            Some(PlacementSide::Above),
            4000,
            2100,
        ),
    ];
    let tuplets = vec![TupletSpanInput {
        tuplet_id: 1,
        parent_tuplet_id: None,
        start_event_index: 0,
        end_event_index: 2,
        ratio: ratio(3, 2)?,
        unit_symbol: NoteUnitSymbol::Eighth,
        label_policy: TupletLabelPolicy::AutoStandard,
        bracket_policy: TupletBracketPolicy::Auto,
        preferred_side: PlacementSide::Above,
    }];

    let plan =
        build_tuplet_layout_plan(&measures, &events, &tuplets, &TupletLayoutConfig::default())?;
    let t1 = match plan.tuplets.get(&1) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 1,
                parent_tuplet_id: 1,
            });
        }
    };

    assert!(!t1.show_bracket);
    assert_eq!(
        t1.bracket_reason,
        TupletBracketVisibilityReason::HiddenByMatchingFullBeam
    );
    assert_eq!(t1.label_text, "3");
    assert_eq!(t1.local_scale_factor, rat(2, 3));
    assert_eq!(t1.sounding_total_duration, rat(1, 4));
    assert_eq!(plan.events[0].measure_onset, rat(0, 1));
    assert_eq!(plan.events[1].measure_onset, rat(1, 12));
    assert_eq!(plan.events[2].measure_onset, rat(1, 6));
    assert_eq!(
        plan.measure_sounding_totals.get(&1).copied(),
        Some(rat(1, 4))
    );
    assert!(!plan.diagnostics.is_empty());
    Ok(())
}

#[test]
fn bracket_shown_when_beam_mismatch_or_outer_rest_or_opposite_side() -> Result<(), TupletSpecError>
{
    let measures = vec![MeasureBoundarySpec {
        measure_index: 1,
        capacity: rat(4, 4),
    }];
    let events = vec![
        make_event(
            1,
            1,
            1,
            8,
            false,
            Some(99),
            Some(PlacementSide::Above),
            1000,
            2000,
        ),
        make_event(
            2,
            1,
            1,
            8,
            false,
            Some(99),
            Some(PlacementSide::Above),
            2000,
            2000,
        ),
        make_event(
            3,
            1,
            1,
            8,
            false,
            Some(99),
            Some(PlacementSide::Above),
            3000,
            2000,
        ),
        make_event(
            4,
            1,
            1,
            8,
            false,
            Some(99),
            Some(PlacementSide::Above),
            4000,
            2000,
        ),
    ];
    let tuplets = vec![TupletSpanInput {
        tuplet_id: 10,
        parent_tuplet_id: None,
        start_event_index: 0,
        end_event_index: 2,
        ratio: ratio(3, 2)?,
        unit_symbol: NoteUnitSymbol::Eighth,
        label_policy: TupletLabelPolicy::AutoStandard,
        bracket_policy: TupletBracketPolicy::Auto,
        preferred_side: PlacementSide::Above,
    }];

    let plan =
        build_tuplet_layout_plan(&measures, &events, &tuplets, &TupletLayoutConfig::default())?;
    let t10 = match plan.tuplets.get(&10) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 10,
                parent_tuplet_id: 10,
            });
        }
    };
    assert!(t10.show_bracket);
    assert_eq!(
        t10.bracket_reason,
        TupletBracketVisibilityReason::ShownDueToBeamSpanMismatch
    );

    let rest_events = vec![
        make_event(
            1,
            1,
            1,
            8,
            true,
            Some(50),
            Some(PlacementSide::Above),
            1000,
            2000,
        ),
        make_event(
            2,
            1,
            1,
            8,
            false,
            Some(50),
            Some(PlacementSide::Above),
            2000,
            2000,
        ),
        make_event(
            3,
            1,
            1,
            8,
            false,
            Some(50),
            Some(PlacementSide::Above),
            3000,
            2000,
        ),
    ];
    let rest_plan = build_tuplet_layout_plan(
        &measures,
        &rest_events,
        &tuplets,
        &TupletLayoutConfig::default(),
    )?;
    let t_rest = match rest_plan.tuplets.get(&10) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 10,
                parent_tuplet_id: 10,
            });
        }
    };
    assert!(t_rest.show_bracket);
    assert_eq!(
        t_rest.bracket_reason,
        TupletBracketVisibilityReason::ShownDueToOuterRest
    );

    let opposite_side_events = vec![
        make_event(
            1,
            1,
            1,
            8,
            false,
            Some(60),
            Some(PlacementSide::Below),
            1000,
            2000,
        ),
        make_event(
            2,
            1,
            1,
            8,
            false,
            Some(60),
            Some(PlacementSide::Below),
            2000,
            2000,
        ),
        make_event(
            3,
            1,
            1,
            8,
            false,
            Some(60),
            Some(PlacementSide::Below),
            3000,
            2000,
        ),
    ];
    let opposite_plan = build_tuplet_layout_plan(
        &measures,
        &opposite_side_events,
        &tuplets,
        &TupletLayoutConfig::default(),
    )?;
    let t_opp = match opposite_plan.tuplets.get(&10) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 10,
                parent_tuplet_id: 10,
            });
        }
    };
    assert!(t_opp.show_bracket);
    assert_eq!(
        t_opp.bracket_reason,
        TupletBracketVisibilityReason::ShownDueToOppositeBeamSide
    );
    Ok(())
}

#[test]
fn nested_quintuplet_inside_triplet_exact_rational_and_outward_tiers() -> Result<(), TupletSpecError>
{
    let measures = vec![MeasureBoundarySpec {
        measure_index: 1,
        capacity: rat(4, 4),
    }];
    let events = vec![
        make_event(1, 1, 1, 4, false, None, None, 1000, 2400),
        make_event(2, 1, 1, 4, false, None, None, 3000, 2600),
        make_event(
            3,
            1,
            1,
            16,
            false,
            Some(7),
            Some(PlacementSide::Above),
            5000,
            2500,
        ),
        make_event(
            4,
            1,
            1,
            16,
            false,
            Some(7),
            Some(PlacementSide::Above),
            5800,
            2500,
        ),
        make_event(
            5,
            1,
            1,
            16,
            false,
            Some(7),
            Some(PlacementSide::Above),
            6600,
            2500,
        ),
        make_event(
            6,
            1,
            1,
            16,
            false,
            Some(7),
            Some(PlacementSide::Above),
            7400,
            2500,
        ),
        make_event(
            7,
            1,
            1,
            16,
            false,
            Some(7),
            Some(PlacementSide::Above),
            8200,
            2500,
        ),
    ];
    let tuplets = vec![
        TupletSpanInput {
            tuplet_id: 1,
            parent_tuplet_id: None,
            start_event_index: 0,
            end_event_index: 6,
            ratio: ratio(3, 2)?,
            unit_symbol: NoteUnitSymbol::Quarter,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::Auto,
            preferred_side: PlacementSide::Above,
        },
        TupletSpanInput {
            tuplet_id: 2,
            parent_tuplet_id: Some(1),
            start_event_index: 2,
            end_event_index: 6,
            ratio: ratio(5, 4)?,
            unit_symbol: NoteUnitSymbol::Sixteenth,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::Auto,
            preferred_side: PlacementSide::Above,
        },
    ];

    let config = TupletLayoutConfig::default();
    let plan = build_tuplet_layout_plan(&measures, &events, &tuplets, &config)?;

    let outer = match plan.tuplets.get(&1) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 1,
                parent_tuplet_id: 1,
            });
        }
    };
    let inner = match plan.tuplets.get(&2) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 2,
                parent_tuplet_id: 1,
            });
        }
    };

    assert_eq!(outer.nesting_depth, 0);
    assert_eq!(outer.outward_tier, 1);
    assert_eq!(inner.nesting_depth, 1);
    assert_eq!(inner.outward_tier, 0);
    assert_eq!(outer.label_text, "3");
    assert_eq!(inner.label_text, "5:4");
    assert_eq!(outer.cumulative_scale_factor, rat(2, 3));
    assert_eq!(inner.cumulative_scale_factor, rat(8, 15));
    assert_eq!(outer.sounding_total_duration, rat(1, 2));
    assert_eq!(inner.sounding_total_duration, rat(1, 6));
    assert_eq!(plan.events[2].sounding_duration, rat(1, 30));
    assert_eq!(plan.events[2].enclosing_tuplet_ids, vec![1, 2]);
    assert!(
        outer.geometry.line_y_milli_spaces - inner.geometry.line_y_milli_spaces
            >= config.tier_step_milli_spaces
    );
    assert!(outer.geometry.hook_tip_y_milli_spaces < outer.geometry.line_y_milli_spaces);
    assert!(outer.show_bracket);
    assert!(inner.show_bracket);
    Ok(())
}

#[test]
fn three_level_nested_tuplets_preserve_exact_rationals_and_tiers() -> Result<(), TupletSpecError> {
    let measures = vec![MeasureBoundarySpec {
        measure_index: 1,
        capacity: rat(4, 4),
    }];
    let mut events = vec![
        make_event(1, 1, 1, 4, false, None, None, 1000, 2000),
        make_event(2, 1, 1, 4, false, None, None, 2500, 2000),
        make_event(3, 1, 1, 8, false, None, None, 4000, 2000),
        make_event(4, 1, 1, 8, false, None, None, 4800, 2000),
    ];
    for i in 0..7u32 {
        events.push(make_event(
            5 + i,
            1,
            1,
            32,
            false,
            Some(3),
            Some(PlacementSide::Above),
            5600 + i64::from(i) * 400,
            2000,
        ));
    }
    let tuplets = vec![
        TupletSpanInput {
            tuplet_id: 1,
            parent_tuplet_id: None,
            start_event_index: 0,
            end_event_index: 10,
            ratio: ratio(3, 2)?,
            unit_symbol: NoteUnitSymbol::Quarter,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::Auto,
            preferred_side: PlacementSide::Above,
        },
        TupletSpanInput {
            tuplet_id: 2,
            parent_tuplet_id: Some(1),
            start_event_index: 2,
            end_event_index: 10,
            ratio: ratio(3, 2)?,
            unit_symbol: NoteUnitSymbol::Eighth,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::Auto,
            preferred_side: PlacementSide::Above,
        },
        TupletSpanInput {
            tuplet_id: 3,
            parent_tuplet_id: Some(2),
            start_event_index: 4,
            end_event_index: 10,
            ratio: ratio(7, 4)?,
            unit_symbol: NoteUnitSymbol::ThirtySecond,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::Auto,
            preferred_side: PlacementSide::Above,
        },
    ];

    let config = TupletLayoutConfig::default();
    let plan = build_tuplet_layout_plan(&measures, &events, &tuplets, &config)?;
    let t1 = match plan.tuplets.get(&1) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 1,
                parent_tuplet_id: 1,
            });
        }
    };
    let t2 = match plan.tuplets.get(&2) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 2,
                parent_tuplet_id: 1,
            });
        }
    };
    let t3 = match plan.tuplets.get(&3) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 3,
                parent_tuplet_id: 2,
            });
        }
    };

    assert_eq!(t1.outward_tier, 2);
    assert_eq!(t2.outward_tier, 1);
    assert_eq!(t3.outward_tier, 0);
    assert_eq!(t3.label_text, "7:4");
    assert_eq!(t3.cumulative_scale_factor, rat(16, 63));
    assert_eq!(plan.events[4].sounding_duration, rat(1, 126));
    assert_eq!(t3.sounding_total_duration, rat(1, 18));
    assert_eq!(t2.sounding_total_duration, rat(1, 6));
    assert_eq!(t1.sounding_total_duration, rat(1, 2));
    assert!(
        t1.geometry.line_y_milli_spaces - t2.geometry.line_y_milli_spaces
            >= config.tier_step_milli_spaces
    );
    assert!(
        t2.geometry.line_y_milli_spaces - t3.geometry.line_y_milli_spaces
            >= config.tier_step_milli_spaces
    );
    Ok(())
}

#[test]
fn rejects_barline_crossing_and_illegal_overlapping_nesting() -> Result<(), TupletSpecError> {
    let measures = vec![
        MeasureBoundarySpec {
            measure_index: 1,
            capacity: rat(4, 4),
        },
        MeasureBoundarySpec {
            measure_index: 2,
            capacity: rat(4, 4),
        },
    ];
    let cross_bar_events = vec![
        make_event(1, 1, 1, 8, false, None, None, 1000, 1000),
        make_event(2, 1, 1, 8, false, None, None, 2000, 1000),
        make_event(3, 2, 1, 8, false, None, None, 3000, 1000),
    ];
    let bar_tuplets = vec![TupletSpanInput {
        tuplet_id: 7,
        parent_tuplet_id: None,
        start_event_index: 0,
        end_event_index: 2,
        ratio: ratio(3, 2)?,
        unit_symbol: NoteUnitSymbol::Eighth,
        label_policy: TupletLabelPolicy::AutoStandard,
        bracket_policy: TupletBracketPolicy::Auto,
        preferred_side: PlacementSide::Above,
    }];

    let bar_err = build_tuplet_layout_plan(
        &measures,
        &cross_bar_events,
        &bar_tuplets,
        &TupletLayoutConfig::default(),
    );
    assert_eq!(
        bar_err,
        Err(TupletSpecError::TupletCrossesBarline {
            tuplet_id: 7,
            start_measure: 1,
            end_measure: 2,
        })
    );
    if let Err(err) = bar_err {
        assert!(err.to_string().contains("越界跨越小节线"));
    }

    let same_measure_events = vec![
        make_event(1, 1, 1, 8, false, None, None, 1000, 1000),
        make_event(2, 1, 1, 8, false, None, None, 2000, 1000),
        make_event(3, 1, 1, 8, false, None, None, 3000, 1000),
        make_event(4, 1, 1, 8, false, None, None, 4000, 1000),
    ];
    let crossing_tuplets = vec![
        TupletSpanInput {
            tuplet_id: 1,
            parent_tuplet_id: None,
            start_event_index: 0,
            end_event_index: 2,
            ratio: ratio(3, 2)?,
            unit_symbol: NoteUnitSymbol::Eighth,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::Auto,
            preferred_side: PlacementSide::Above,
        },
        TupletSpanInput {
            tuplet_id: 2,
            parent_tuplet_id: None,
            start_event_index: 1,
            end_event_index: 3,
            ratio: ratio(3, 2)?,
            unit_symbol: NoteUnitSymbol::Eighth,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::Auto,
            preferred_side: PlacementSide::Above,
        },
    ];

    let cross_err = build_tuplet_layout_plan(
        &measures,
        &same_measure_events,
        &crossing_tuplets,
        &TupletLayoutConfig::default(),
    );
    assert_eq!(
        cross_err,
        Err(TupletSpecError::IllegalCrossingNesting {
            first_tuplet_id: 1,
            second_tuplet_id: 2,
        })
    );
    if let Err(err) = cross_err {
        assert!(err.to_string().contains("非法交叉重叠"));
    }
    Ok(())
}

#[test]
fn rejects_measure_overflow_and_written_duration_mismatch() -> Result<(), TupletSpecError> {
    let measures = vec![MeasureBoundarySpec {
        measure_index: 1,
        capacity: rat(2, 4),
    }];
    let events = vec![
        make_event(1, 1, 1, 4, false, None, None, 1000, -2000),
        make_event(2, 1, 1, 4, false, None, None, 2000, -2000),
        make_event(3, 1, 1, 4, false, None, None, 3000, -2000),
        make_event(4, 1, 1, 4, false, None, None, 4000, -2000),
    ];
    let tuplets = vec![TupletSpanInput {
        tuplet_id: 1,
        parent_tuplet_id: None,
        start_event_index: 0,
        end_event_index: 2,
        ratio: ratio(3, 2)?,
        unit_symbol: NoteUnitSymbol::Quarter,
        label_policy: TupletLabelPolicy::AutoStandard,
        bracket_policy: TupletBracketPolicy::Auto,
        preferred_side: PlacementSide::Below,
    }];

    let overflow_err =
        build_tuplet_layout_plan(&measures, &events, &tuplets, &TupletLayoutConfig::default());
    assert_eq!(
        overflow_err,
        Err(TupletSpecError::MeasureCapacityExceeded {
            measure_index: 1,
            actual_duration: rat(3, 4),
            measure_capacity: rat(1, 2),
        })
    );

    let wide_measures = vec![MeasureBoundarySpec {
        measure_index: 1,
        capacity: rat(4, 4),
    }];
    let wrong_unit_tuplets = vec![TupletSpanInput {
        tuplet_id: 2,
        parent_tuplet_id: None,
        start_event_index: 0,
        end_event_index: 2,
        ratio: ratio(3, 2)?,
        unit_symbol: NoteUnitSymbol::Eighth,
        label_policy: TupletLabelPolicy::AutoStandard,
        bracket_policy: TupletBracketPolicy::Auto,
        preferred_side: PlacementSide::Below,
    }];
    let mismatch_err = build_tuplet_layout_plan(
        &wide_measures,
        &events,
        &wrong_unit_tuplets,
        &TupletLayoutConfig::default(),
    );
    assert_eq!(
        mismatch_err,
        Err(TupletSpecError::WrittenDurationMismatch {
            tuplet_id: 2,
            target_written: rat(3, 8),
            observed_written: rat(3, 4),
        })
    );
    Ok(())
}

#[test]
fn below_staff_nested_brackets_expand_downward_monotonically() -> Result<(), TupletSpecError> {
    let measures = vec![MeasureBoundarySpec {
        measure_index: 1,
        capacity: rat(4, 4),
    }];
    let events = vec![
        make_event(1, 1, 1, 4, false, None, None, 1000, -1800),
        make_event(2, 1, 1, 4, false, None, None, 2600, -2100),
        make_event(3, 1, 1, 8, false, None, None, 4200, -1900),
        make_event(4, 1, 1, 8, false, None, None, 5000, -1900),
        make_event(5, 1, 1, 8, false, None, None, 5800, -1900),
    ];
    let tuplets = vec![
        TupletSpanInput {
            tuplet_id: 1,
            parent_tuplet_id: None,
            start_event_index: 0,
            end_event_index: 4,
            ratio: ratio(3, 2)?,
            unit_symbol: NoteUnitSymbol::Quarter,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::AlwaysShow,
            preferred_side: PlacementSide::Below,
        },
        TupletSpanInput {
            tuplet_id: 2,
            parent_tuplet_id: None,
            start_event_index: 2,
            end_event_index: 4,
            ratio: ratio(3, 2)?,
            unit_symbol: NoteUnitSymbol::Eighth,
            label_policy: TupletLabelPolicy::AutoStandard,
            bracket_policy: TupletBracketPolicy::AlwaysShow,
            preferred_side: PlacementSide::Below,
        },
    ];

    let config = TupletLayoutConfig::default();
    let plan = build_tuplet_layout_plan(&measures, &events, &tuplets, &config)?;
    let outer = match plan.tuplets.get(&1) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 1,
                parent_tuplet_id: 1,
            });
        }
    };
    let inner = match plan.tuplets.get(&2) {
        Some(item) => item,
        None => {
            return Err(TupletSpecError::MissingParentTuplet {
                tuplet_id: 2,
                parent_tuplet_id: 1,
            });
        }
    };

    assert_eq!(inner.parent_tuplet_id, Some(1));
    assert_eq!(outer.outward_tier, 1);
    assert_eq!(inner.outward_tier, 0);
    assert!(
        inner.geometry.line_y_milli_spaces - outer.geometry.line_y_milli_spaces
            >= config.tier_step_milli_spaces
    );
    assert!(outer.geometry.hook_tip_y_milli_spaces > outer.geometry.line_y_milli_spaces);
    Ok(())
}
