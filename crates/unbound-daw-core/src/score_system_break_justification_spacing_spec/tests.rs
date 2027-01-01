use super::{
    CollisionRodBreakdown, DurationFraction, GourlaySpacingCurve, LastLineAlignmentMode,
    LastLineDecision, LayoutDiagnosticCode, MeasureBreakDirective, MeasureLayoutInput,
    ScoreSpacingError, SpacingColumnInput, SpacingCurveKind, SpringRodElement, SystemBreakConfig,
    compose_spring_chain, solve_score_layout, solve_spring_rod_force,
};

fn basic_rod(notehead: f64) -> CollisionRodBreakdown {
    CollisionRodBreakdown {
        notehead_width_sp: notehead,
        accidental_prefix_sp: 0.0,
        augmentation_dot_sp: 0.0,
        lyric_syllable_sp: 0.0,
        barline_clearance_sp: 0.0,
        courtesy_clef_key_prefix_sp: 0.0,
        extra_collision_margin_sp: 0.2,
    }
}

fn make_quarter_measure(
    measure_number: u32,
    beats: usize,
    directive: MeasureBreakDirective,
) -> MeasureLayoutInput {
    let mut columns = Vec::with_capacity(beats);
    for idx in 0..beats {
        columns.push(SpacingColumnInput {
            column_id: measure_number * 100 + idx as u32,
            duration: Some(DurationFraction {
                numerator: 1,
                denominator: 4,
            }),
            rod: CollisionRodBreakdown {
                notehead_width_sp: 1.2,
                accidental_prefix_sp: if idx == 0 { 0.8 } else { 0.0 },
                augmentation_dot_sp: 0.0,
                lyric_syllable_sp: 0.0,
                barline_clearance_sp: if idx + 1 == beats { 0.9 } else { 0.0 },
                courtesy_clef_key_prefix_sp: 0.0,
                extra_collision_margin_sp: 0.25,
            },
            stretch_stiffness: 1.0,
            compress_stiffness: 1.5,
            max_width_sp: None,
        });
    }
    MeasureLayoutInput {
        measure_number,
        columns,
        break_directive: directive,
        system_start_preamble_sp: 4.0,
        courtesy_end_width_sp: 1.0,
    }
}

#[test]
fn gourlay_and_rader_curves_are_monotonic_and_bounded() -> Result<(), ScoreSpacingError> {
    let gourlay = GourlaySpacingCurve::default_engraving();
    let sixteenth = DurationFraction::new(1, 16)?;
    let eighth = DurationFraction::new(1, 8)?;
    let quarter = DurationFraction::new(1, 4)?;
    let half = DurationFraction::new(1, 2)?;
    let whole = DurationFraction::new(1, 1)?;

    assert!((quarter.as_quarter_beats() - 1.0).abs() < 1e-9);
    let w16 = gourlay.ideal_width_for_duration(sixteenth)?;
    let w8 = gourlay.ideal_width_for_duration(eighth)?;
    let w4 = gourlay.ideal_width_for_duration(quarter)?;
    let w2 = gourlay.ideal_width_for_duration(half)?;
    let w1 = gourlay.ideal_width_for_duration(whole)?;

    assert!(w16 >= gourlay.min_width_sp);
    assert!(w16 < w8 && w8 < w4 && w4 < w2 && w2 < w1);
    assert!(w1 <= gourlay.max_width_sp);
    assert!((w4 - gourlay.reference_width_sp).abs() < 1e-9);
    assert!((gourlay.ideal_width_for_grace()? - gourlay.grace_note_width_sp).abs() < 1e-9);

    let mut rader = gourlay;
    rader.kind = SpacingCurveKind::RaderPowerLog;
    let rw8 = rader.ideal_width_for_duration(eighth)?;
    let rw4 = rader.ideal_width_for_duration(quarter)?;
    let rw2 = rader.ideal_width_for_duration(half)?;
    assert!(rw8 < rw4 && rw4 < rw2);
    Ok(())
}

#[test]
fn collision_rod_includes_accidentals_dots_lyrics_and_courtesy_prefixes()
-> Result<(), ScoreSpacingError> {
    let rod_with_lyric = CollisionRodBreakdown {
        notehead_width_sp: 1.2,
        accidental_prefix_sp: 0.9,
        augmentation_dot_sp: 0.5,
        lyric_syllable_sp: 4.2,
        barline_clearance_sp: 0.8,
        courtesy_clef_key_prefix_sp: 2.0,
        extra_collision_margin_sp: 0.3,
    };
    let total = rod_with_lyric.total_rod_width_sp()?;
    assert!((total - (4.2 + 0.8 + 2.0 + 0.3)).abs() < 1e-9);

    let rod_glyph_dominant = CollisionRodBreakdown {
        lyric_syllable_sp: 1.0,
        ..rod_with_lyric
    };
    let total_glyph = rod_glyph_dominant.total_rod_width_sp()?;
    assert!((total_glyph - (2.6 + 0.8 + 2.0 + 0.3)).abs() < 1e-9);
    Ok(())
}

#[test]
fn spring_chain_composition_and_rod_clamped_equilibrium() -> Result<(), ScoreSpacingError> {
    let curve = GourlaySpacingCurve::default_engraving();
    let e1 = SpringRodElement::from_input(
        &SpacingColumnInput {
            column_id: 1,
            duration: Some(DurationFraction::new(1, 4)?),
            rod: basic_rod(2.0),
            stretch_stiffness: 2.0,
            compress_stiffness: 4.0,
            max_width_sp: Some(6.0),
        },
        &curve,
    )?;
    let e2 = SpringRodElement::from_input(
        &SpacingColumnInput {
            column_id: 2,
            duration: None,
            rod: basic_rod(1.0),
            stretch_stiffness: 1.0,
            compress_stiffness: 2.0,
            max_width_sp: Some(5.0),
        },
        &curve,
    )?;

    let chain = compose_spring_chain(&[e1.clone(), e2.clone()])?;
    assert!((chain.composite_stretch_stiffness - (2.0 / 3.0)).abs() < 1e-9);
    assert!((chain.composite_compress_stiffness - (4.0 / 3.0)).abs() < 1e-9);
    assert_eq!(chain.max_width_sp, Some(11.0));

    let (stretch_force, stretched, overfull_s) =
        solve_spring_rod_force(&[e1.clone(), e2.clone()], 7.5);
    assert!(!overfull_s);
    assert!(stretch_force > 0.0);
    assert!((stretched.iter().sum::<f64>() - 7.5).abs() < 1e-5);
    assert!(stretched[1] - e2.ideal_width_sp > stretched[0] - e1.ideal_width_sp);

    let (compress_force, compressed, overfull_c) =
        solve_spring_rod_force(&[e1.clone(), e2.clone()], 3.6);
    assert!(!overfull_c);
    assert!(compress_force < 0.0);
    assert!((compressed.iter().sum::<f64>() - 3.6).abs() < 1e-5);
    assert!(compressed[0] >= e1.rod_min_width_sp - 1e-9);
    assert!(compressed[1] >= e2.rod_min_width_sp - 1e-9);

    let (_, clamped_overfull, is_overfull) = solve_spring_rod_force(&[e1, e2], 2.0);
    assert!(is_overfull);
    assert!((clamped_overfull.iter().sum::<f64>() - chain.rod_min_width_sp).abs() < 1e-9);
    Ok(())
}

#[test]
fn knuth_plass_dp_balances_systems_and_justifies_interior_lines() -> Result<(), ScoreSpacingError> {
    let curve = GourlaySpacingCurve::default_engraving();
    let config = SystemBreakConfig {
        page_content_width_sp: 62.0,
        first_system_indent_sp: 8.0,
        subsequent_system_indent_sp: 2.0,
        ..SystemBreakConfig::default_engraving()
    };

    let measures: Vec<MeasureLayoutInput> = (1..=12)
        .map(|m| make_quarter_measure(m, 4, MeasureBreakDirective::Normal))
        .collect();

    let solution = solve_score_layout(&measures, &curve, &config)?;
    assert!(solution.systems.len() >= 3);
    assert_eq!(solution.summary.total_measures, 12);
    assert_eq!(solution.summary.overfull_system_count, 0);
    assert!(solution.summary.total_demerits.is_finite());

    for (idx, sys) in solution.systems.iter().enumerate() {
        let is_last = idx + 1 == solution.systems.len();
        if !is_last {
            assert!(sys.is_justified);
            assert!((sys.resolved_music_width_sp - sys.available_music_width_sp).abs() < 1e-4);
            assert!(sys.last_line_decision.is_none());
        } else {
            assert!(sys.last_line_decision.is_some());
        }
        assert!(sys.composite_stretch_stiffness > 0.0);
        assert!(sys.composite_compress_stiffness > 0.0);
        let mut cursor = sys.indent_sp + sys.preamble_width_sp;
        for m in &sys.measures {
            assert!((m.x_start_sp - cursor).abs() < 1e-6);
            let mut col_cursor = m.x_start_sp;
            for col in &m.columns {
                assert!((col.x_start_sp - col_cursor).abs() < 1e-6);
                assert!(col.width_sp >= col.rod_min_width_sp - 1e-6);
                assert!((col.applied_delta_sp - (col.width_sp - col.ideal_width_sp)).abs() < 1e-9);
                col_cursor += col.width_sp;
            }
            assert!((col_cursor - (m.x_start_sp + m.width_sp)).abs() < 1e-6);
            cursor += m.width_sp;
        }
    }
    Ok(())
}

#[test]
fn force_break_forbid_break_and_locked_measures_work() -> Result<(), ScoreSpacingError> {
    let curve = GourlaySpacingCurve::default_engraving();
    let config = SystemBreakConfig {
        page_content_width_sp: 70.0,
        first_system_indent_sp: 6.0,
        subsequent_system_indent_sp: 2.0,
        ..SystemBreakConfig::default_engraving()
    };

    let mut measures: Vec<MeasureLayoutInput> = (1..=6)
        .map(|m| make_quarter_measure(m, 4, MeasureBreakDirective::Normal))
        .collect();
    measures[1].break_directive = MeasureBreakDirective::ForceBreakAfter;
    measures[3].break_directive = MeasureBreakDirective::ForbidBreakAfter;

    let sol = solve_score_layout(&measures, &curve, &config)?;
    assert_eq!(sol.systems[0].measures.len(), 2);
    assert_eq!(sol.systems[0].measures[1].measure_number, 2);
    for sys in &sol.systems {
        if let Some(last) = sys.measures.last() {
            if last.measure_number != 6 {
                assert_ne!(last.measure_number, 4);
            }
        }
    }

    let locked_config = SystemBreakConfig {
        locked_measures_per_system: Some(3),
        ..config
    };
    let plain_measures: Vec<MeasureLayoutInput> = (1..=7)
        .map(|m| make_quarter_measure(m, 4, MeasureBreakDirective::Normal))
        .collect();
    let locked_sol = solve_score_layout(&plain_measures, &curve, &locked_config)?;
    assert_eq!(locked_sol.systems.len(), 3);
    assert_eq!(locked_sol.systems[0].measures.len(), 3);
    assert_eq!(locked_sol.systems[1].measures.len(), 3);
    assert_eq!(locked_sol.systems[2].measures.len(), 1);
    Ok(())
}

#[test]
fn last_line_adaptive_ragged_and_justify_modes() -> Result<(), ScoreSpacingError> {
    let curve = GourlaySpacingCurve::default_engraving();
    let base_config = SystemBreakConfig {
        page_content_width_sp: 72.0,
        first_system_indent_sp: 4.0,
        subsequent_system_indent_sp: 2.0,
        locked_measures_per_system: Some(4),
        ragged_last_line_threshold: 0.45,
        last_line_justify_threshold: 0.72,
        last_line_mode: LastLineAlignmentMode::AutoAdaptive,
        ..SystemBreakConfig::default_engraving()
    };

    let short_tail: Vec<MeasureLayoutInput> = (1..=5)
        .map(|m| make_quarter_measure(m, 4, MeasureBreakDirective::Normal))
        .collect();
    let short_sol = solve_score_layout(&short_tail, &curve, &base_config)?;
    let last_short = &short_sol.systems[1];
    assert_eq!(
        last_short.last_line_decision,
        Some(LastLineDecision::TooShortWarning)
    );
    assert!(!last_short.is_justified);
    assert!(short_sol.summary.has_short_last_system);
    assert!(
        short_sol
            .summary
            .counts_by_code
            .contains_key(&LayoutDiagnosticCode::ShortLastSystem)
    );
    assert!(short_sol.summary.affected_systems.contains(&1));

    let force_justify_cfg = SystemBreakConfig {
        last_line_mode: LastLineAlignmentMode::ForceJustify,
        ..base_config.clone()
    };
    let forced_sol = solve_score_layout(&short_tail, &curve, &force_justify_cfg)?;
    assert_eq!(
        forced_sol.systems[1].last_line_decision,
        Some(LastLineDecision::JustifiedFull)
    );
    assert!(forced_sol.systems[1].is_justified);
    assert!(
        (forced_sol.systems[1].resolved_music_width_sp
            - forced_sol.systems[1].available_music_width_sp)
            .abs()
            < 1e-4
    );

    let ragged_cfg = SystemBreakConfig {
        last_line_mode: LastLineAlignmentMode::LeftAlignedRagged,
        ..base_config
    };
    let mid_tail: Vec<MeasureLayoutInput> = (1..=7)
        .map(|m| make_quarter_measure(m, 4, MeasureBreakDirective::Normal))
        .collect();
    let ragged_sol = solve_score_layout(&mid_tail, &curve, &ragged_cfg)?;
    assert_eq!(
        ragged_sol.systems[1].last_line_decision,
        Some(LastLineDecision::NaturalLeftAligned)
    );
    assert!(!ragged_sol.systems[1].is_justified);
    Ok(())
}

#[test]
fn vertical_page_pagination_and_force_page_break() -> Result<(), ScoreSpacingError> {
    let curve = GourlaySpacingCurve::default_engraving();
    let config = SystemBreakConfig {
        page_content_width_sp: 52.0,
        first_system_indent_sp: 4.0,
        subsequent_system_indent_sp: 2.0,
        locked_measures_per_system: Some(2),
        page_vertical_capacity_sp: 76.0,
        first_page_header_height_sp: 20.0,
        system_height_sp: 22.0,
        system_vertical_gap_sp: 8.0,
        ..SystemBreakConfig::default_engraving()
    };

    let mut measures: Vec<MeasureLayoutInput> = (1..=10)
        .map(|m| make_quarter_measure(m, 4, MeasureBreakDirective::Normal))
        .collect();
    measures[1].break_directive = MeasureBreakDirective::ForcePageBreakAfter;

    let sol = solve_score_layout(&measures, &curve, &config)?;
    assert_eq!(sol.systems.len(), 5);
    assert!(sol.pages.len() >= 3);
    assert_eq!(sol.pages[0].system_indices, vec![0]);
    assert_eq!(sol.systems[0].page_index, 0);
    assert_eq!(sol.systems[1].page_index, 1);
    assert!((sol.systems[0].y_top_sp - 20.0).abs() < 1e-9);
    assert!((sol.systems[1].y_top_sp - 0.0).abs() < 1e-9);
    for page in &sol.pages {
        assert!(page.used_height_sp <= page.available_height_sp + 1e-9);
        assert!(
            (page.remaining_height_sp - (page.available_height_sp - page.used_height_sp)).abs()
                < 1e-9
        );
        assert!(page.vertical_fill_ratio > 0.0 && page.vertical_fill_ratio <= 1.0 + 1e-9);
    }
    Ok(())
}

#[test]
fn diagnostics_detect_overfull_and_stress_conditions() -> Result<(), ScoreSpacingError> {
    let curve = GourlaySpacingCurve::default_engraving();
    let tight_config = SystemBreakConfig {
        page_content_width_sp: 20.0,
        first_system_indent_sp: 2.0,
        subsequent_system_indent_sp: 2.0,
        locked_measures_per_system: Some(2),
        page_vertical_capacity_sp: 120.0,
        first_page_header_height_sp: 10.0,
        system_height_sp: 20.0,
        system_vertical_gap_sp: 6.0,
        ..SystemBreakConfig::default_engraving()
    };
    let measures: Vec<MeasureLayoutInput> = (1..=2)
        .map(|m| make_quarter_measure(m, 5, MeasureBreakDirective::Normal))
        .collect();
    let sol = solve_score_layout(&measures, &curve, &tight_config)?;
    assert_eq!(sol.summary.overfull_system_count, 1);
    assert!(sol.systems[0].is_overfull);
    assert!(
        sol.summary
            .counts_by_code
            .contains_key(&LayoutDiagnosticCode::OverfullSystem)
    );
    assert!(!sol.summary.diagnostics.is_empty());
    assert!(sol.summary.mean_fill_ratio > 0.0);
    assert!(sol.summary.max_compression_force >= 0.0);
    assert!(sol.summary.max_stretch_force >= 0.0);
    for diag in &sol.summary.diagnostics {
        assert!(!diag.message.is_empty());
        assert!(diag.severity_value.is_finite());
    }
    Ok(())
}

#[test]
fn validation_errors_are_in_simplified_chinese() {
    let err_dur = DurationFraction::new(0, 4);
    assert!(matches!(
        err_dur,
        Err(ScoreSpacingError::InvalidDuration { .. })
    ));
    if let Err(err) = err_dur {
        assert!(err.to_string().contains("音符时值分数无效"));
    }

    let curve = GourlaySpacingCurve::default_engraving();
    let config = SystemBreakConfig::default_engraving();

    let empty_res = solve_score_layout(&[], &curve, &config);
    assert!(matches!(
        empty_res,
        Err(ScoreSpacingError::EmptyScoreMeasures)
    ));
    if let Err(err) = empty_res {
        assert!(err.to_string().contains("总谱小节序列不能为空"));
    }

    let dup = vec![
        make_quarter_measure(1, 2, MeasureBreakDirective::Normal),
        make_quarter_measure(1, 2, MeasureBreakDirective::Normal),
    ];
    let dup_res = solve_score_layout(&dup, &curve, &config);
    assert!(matches!(
        dup_res,
        Err(ScoreSpacingError::DuplicateMeasureNumber { measure_number: 1 })
    ));

    let conflict_measures = vec![
        make_quarter_measure(1, 2, MeasureBreakDirective::ForceBreakAfter),
        make_quarter_measure(2, 2, MeasureBreakDirective::Normal),
        make_quarter_measure(3, 2, MeasureBreakDirective::Normal),
    ];
    let locked_cfg = SystemBreakConfig {
        locked_measures_per_system: Some(2),
        ..config.clone()
    };
    let conflict_res = solve_score_layout(&conflict_measures, &curve, &locked_cfg);
    assert!(matches!(
        conflict_res,
        Err(ScoreSpacingError::LockedMeasureBreakConflict {
            measure_number: 1,
            locked_count: 2
        })
    ));
    if let Err(err) = conflict_res {
        assert!(err.to_string().contains("冲突"));
    }

    let bad_page = SystemBreakConfig {
        page_vertical_capacity_sp: 20.0,
        first_page_header_height_sp: 10.0,
        system_height_sp: 15.0,
        ..config
    };
    let page_res = bad_page.validate();
    assert!(matches!(
        page_res,
        Err(ScoreSpacingError::InfeasiblePageCapacity { .. })
    ));
    if let Err(err) = page_res {
        assert!(err.to_string().contains("页面垂直容量不足"));
    }
}

#[test]
fn extra_error_variants_and_inconsistency_penalties_are_validated() {
    let mut bad_curve = GourlaySpacingCurve::default_engraving();
    bad_curve.min_width_sp = 10.0;
    bad_curve.max_width_sp = 5.0;
    assert!(matches!(
        bad_curve.validate(),
        Err(ScoreSpacingError::InvalidWidthBounds { .. })
    ));

    let mut nan_curve = GourlaySpacingCurve::default_engraving();
    nan_curve.log_slope = f64::NAN;
    assert!(matches!(
        nan_curve.validate(),
        Err(ScoreSpacingError::InvalidCurveParameter { .. })
    ));

    let bad_rod = CollisionRodBreakdown {
        notehead_width_sp: -0.5,
        ..basic_rod(1.0)
    };
    assert!(matches!(
        bad_rod.total_rod_width_sp(),
        Err(ScoreSpacingError::InvalidRodDimension { .. })
    ));

    let curve = GourlaySpacingCurve::default_engraving();
    let bad_stiff = SpacingColumnInput {
        column_id: 99,
        duration: Some(DurationFraction {
            numerator: 1,
            denominator: 4,
        }),
        rod: basic_rod(1.0),
        stretch_stiffness: 0.0,
        compress_stiffness: 1.0,
        max_width_sp: None,
    };
    assert!(matches!(
        SpringRodElement::from_input(&bad_stiff, &curve),
        Err(ScoreSpacingError::InvalidStiffness { .. })
    ));

    let empty_col_measure = MeasureLayoutInput {
        measure_number: 7,
        columns: Vec::new(),
        break_directive: MeasureBreakDirective::Normal,
        system_start_preamble_sp: 2.0,
        courtesy_end_width_sp: 0.0,
    };
    let cfg = SystemBreakConfig::default_engraving();
    assert!(matches!(
        solve_score_layout(&[empty_col_measure], &curve, &cfg),
        Err(ScoreSpacingError::EmptyMeasureColumns { measure_number: 7 })
    ));

    let bad_count_cfg = SystemBreakConfig {
        min_measures_per_system: 4,
        max_measures_per_system: 2,
        ..cfg
    };
    assert!(matches!(
        bad_count_cfg.validate(),
        Err(ScoreSpacingError::InvalidMeasureCountConstraint { .. })
    ));
}
