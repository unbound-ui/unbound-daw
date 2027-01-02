use super::*;

fn make_orchestra_staves() -> (Vec<StaffDescriptor>, Vec<StaffGroupRule>) {
    let mut flute = StaffDescriptor::standard(1, StaffFamilyKind::Woodwind, "长笛");
    flute.group_id = Some(10);
    flute.turnability = TurnabilityProfile::SoloUnshared;

    let mut oboe = StaffDescriptor::standard(2, StaffFamilyKind::Woodwind, "双簧管");
    oboe.group_id = Some(10);
    oboe.turnability = TurnabilityProfile::SharedStand;

    let mut horn = StaffDescriptor::standard(3, StaffFamilyKind::Brass, "圆号");
    horn.group_id = Some(20);
    horn.turnability = TurnabilityProfile::DifficultTurn;

    let mut piano_rh = StaffDescriptor::standard(4, StaffFamilyKind::Keyboard, "钢琴右手");
    piano_rh.group_id = Some(30);
    piano_rh.visibility_mode = StaffVisibilityMode::AlwaysShow;

    let mut piano_lh = StaffDescriptor::standard(5, StaffFamilyKind::Keyboard, "钢琴左手");
    piano_lh.group_id = Some(30);
    piano_lh.visibility_mode = StaffVisibilityMode::AlwaysShow;

    let mut violin = StaffDescriptor::standard(6, StaffFamilyKind::Strings, "小提琴");
    violin.group_id = Some(40);
    violin.turnability = TurnabilityProfile::SharedStand;

    let staves = vec![flute, oboe, horn, piano_rh, piano_lh, violin];
    let groups = vec![
        StaffGroupRule {
            group_id: 10,
            family: StaffFamilyKind::Woodwind,
            staff_ids: vec![1, 2],
            keep_together_mode: BracketKeepTogetherMode::AllowPartialHide,
            use_brace: false,
        },
        StaffGroupRule {
            group_id: 20,
            family: StaffFamilyKind::Brass,
            staff_ids: vec![3],
            keep_together_mode: BracketKeepTogetherMode::AllowPartialHide,
            use_brace: false,
        },
        StaffGroupRule {
            group_id: 30,
            family: StaffFamilyKind::Keyboard,
            staff_ids: vec![4, 5],
            keep_together_mode: BracketKeepTogetherMode::KeepAllIfAnyActive,
            use_brace: true,
        },
        StaffGroupRule {
            group_id: 40,
            family: StaffFamilyKind::Strings,
            staff_ids: vec![6],
            keep_together_mode: BracketKeepTogetherMode::AllowPartialHide,
            use_brace: false,
        },
    ];
    (staves, groups)
}

fn make_sample_measures(count: usize, width_sp: f64) -> Vec<MeasureCastoffMetric> {
    let mut measures = Vec::with_capacity(count);
    for i in 0..count {
        let mut m = MeasureCastoffMetric::simple(i, width_sp);
        let flute_active = i < 4 || (16..20).contains(&i);
        let oboe_active = i < 4;
        let horn_active = (8..12).contains(&i);
        m.staff_contents = vec![
            if flute_active {
                StaffMeasureContent::active(1, 0.8)
            } else {
                StaffMeasureContent::full_rest(1, 4.0)
            },
            if oboe_active {
                StaffMeasureContent::active(2, 0.6)
            } else {
                StaffMeasureContent::full_rest(2, 4.0)
            },
            if horn_active {
                StaffMeasureContent::active(3, 0.5)
            } else {
                StaffMeasureContent::full_rest(3, 4.0)
            },
            StaffMeasureContent::active(4, 1.0),
            StaffMeasureContent::active(5, 0.7),
            StaffMeasureContent::active(6, 0.9),
        ];
        if i == 15 {
            m.barline_after = BarlineKind::Double;
            m.is_section_end = true;
            m.has_rehearsal_mark_next = true;
        }
        if i + 1 == count {
            m.barline_after = BarlineKind::Final;
        }
        measures.push(m);
    }
    measures
}

fn assert_approx(actual: f64, expected: f64, tol: f64) {
    assert!(
        (actual - expected).abs() <= tol,
        "actual={actual:.6}, expected={expected:.6}, tol={tol:.6}"
    );
}

#[test]
fn paper_presets_orientation_and_binding_gutter_symmetry() {
    let presets = [
        ScorePaperPreset::A4,
        ScorePaperPreset::A3,
        ScorePaperPreset::UsLetter,
        ScorePaperPreset::Tabloid,
        ScorePaperPreset::B4,
    ];
    for preset in presets {
        let port = ScorePageGeometry::from_preset(preset, PageOrientation::Portrait);
        let land = ScorePageGeometry::from_preset(preset, PageOrientation::Landscape);
        assert!(port.validate().is_ok());
        assert!(land.validate().is_ok());
        assert_approx(port.paper_width_mm, land.paper_height_mm, 1e-6);
        assert_approx(port.paper_height_mm, land.paper_width_mm, 1e-6);
        assert!(!preset.display_name_zh().is_empty());
        assert_approx(
            port.left_margin_mm_for_page(0),
            port.right_margin_mm_for_page(1),
            1e-6,
        );
        assert_approx(
            port.right_margin_mm_for_page(0),
            port.left_margin_mm_for_page(1),
            1e-6,
        );
    }
    assert_eq!(PageSide::from_page_index(0), PageSide::RightOdd);
    assert_eq!(PageSide::from_page_index(1), PageSide::LeftEven);
    assert!(PageSide::RightOdd.requires_physical_page_turn());
    assert!(!PageSide::LeftEven.requires_physical_page_turn());
    assert!(PageSide::LeftEven.display_name_zh().contains("偶页"));
    assert!(PageSide::RightOdd.display_name_zh().contains("奇页"));
}

#[test]
fn geometry_validation_rejects_invalid_inputs_in_chinese() {
    let mut g = ScorePageGeometry::from_preset(ScorePaperPreset::A4, PageOrientation::Portrait);
    g.staff_space_mm = 0.2;
    let err = g.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("五线谱线距无效"));
    }

    let mut g2 = ScorePageGeometry::from_preset(ScorePaperPreset::A4, PageOrientation::Portrait);
    g2.paper_width_mm = 10.0;
    if let Some(e) = g2.validate().err() {
        assert!(e.to_string().contains("纸张宽度"));
    } else {
        assert!(false);
    }

    let mut g3 = ScorePageGeometry::from_preset(ScorePaperPreset::A4, PageOrientation::Portrait);
    g3.margins_mm.inner = -1.0;
    if let Some(e) = g3.validate().err() {
        assert!(e.to_string().contains("页边距"));
    } else {
        assert!(false);
    }

    let mut g4 = ScorePageGeometry::from_preset(ScorePaperPreset::A4, PageOrientation::Portrait);
    g4.margins_mm.top = 140.0;
    g4.margins_mm.bottom = 140.0;
    if let Some(e) = g4.validate().err() {
        assert!(e.to_string().contains("可用版心高度不足"));
    } else {
        assert!(false);
    }
}

#[test]
fn castoff_dp_basic_balanced_and_last_system_no_overstretch() {
    let geom = ScorePageGeometry::from_preset(ScorePaperPreset::A4, PageOrientation::Portrait);
    let weights = CastoffPenaltyWeights::default();
    let measures = make_sample_measures(17, 21.0);
    let sol = solve_system_castoff_dp(&measures, &geom, &weights);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert!(solution.systems.len() >= 3);
        let covered: usize = solution.systems.iter().map(|s| s.bar_count).sum();
        assert_eq!(covered, 17);
        assert!(solution.systems[0].is_first_system);
        if let Some(last) = solution.systems.last() {
            assert!(last.is_last_system);
            if last.horizontal_fit.fill_ratio < weights.last_system_justify_min_fill {
                assert!(!last.horizontal_fit.justified);
                assert_approx(last.horizontal_fit.stretch_ratio, 1.0, 1e-6);
            }
        }
        assert!(solution.max_stretch_ratio >= solution.min_stretch_ratio);
    }
}

#[test]
fn castoff_dp_honors_forced_and_forbidden_breaks() {
    let geom = ScorePageGeometry::from_preset(ScorePaperPreset::A4, PageOrientation::Portrait);
    let weights = CastoffPenaltyWeights::default();
    let mut measures = make_sample_measures(12, 18.0);
    measures[2].break_policy_after = ManualBreakPolicy::ForceSystemBreakAfter;
    measures[5].break_policy_after = ManualBreakPolicy::ForbidSystemBreakAfter;

    let sol = solve_system_castoff_dp(&measures, &geom, &weights);
    assert!(sol.is_ok());
    if let Ok(solution) = sol {
        assert_eq!(solution.forced_break_count, 1);
        let ends: BTreeSet<usize> = solution
            .systems
            .iter()
            .map(|s| s.end_measure_exclusive)
            .collect();
        assert!(ends.contains(&3));
        assert!(!ends.contains(&6));
    }
}

#[test]
fn castoff_penalties_favor_structural_boundaries_over_ties() {
    let weights = CastoffPenaltyWeights::default();
    let mut m_tie = make_sample_measures(6, 20.0);
    m_tie[2].staff_contents[0].crosses_barline_tie_out = true;
    m_tie[2].staff_contents[1].crosses_barline_slur_out = true;
    m_tie[2].has_key_change_next = true;
    m_tie[2].has_time_change_next = true;
    m_tie[2].has_clef_change_next = true;

    let mut m_struct = make_sample_measures(6, 20.0);
    m_struct[2].barline_after = BarlineKind::Double;
    m_struct[2].has_rehearsal_mark_next = true;
    m_struct[2].has_tempo_change_next = true;
    m_struct[2].is_section_end = true;

    let fit_tie = evaluate_system_horizontal_fit(&m_tie, 0, 3, 72.0, false, &weights);
    let fit_struct = evaluate_system_horizontal_fit(&m_struct, 0, 3, 72.0, false, &weights);
    assert!(fit_tie.is_ok() && fit_struct.is_ok());
    if let (Ok(ft), Ok(fs)) = (fit_tie, fit_struct) {
        assert!(ft.breakdown.tie_slur_penalty > 0.0);
        assert!(ft.breakdown.break_boundary_penalty > 0.0);
        assert!(fs.breakdown.structural_bonus > 0.0);
        assert!(fs.breakdown.total_cost < ft.breakdown.total_cost);
    }
}

#[test]
fn castoff_dp_rejects_empty_and_discontiguous_measures() {
    let geom = ScorePageGeometry::from_preset(ScorePaperPreset::A4, PageOrientation::Portrait);
    let weights = CastoffPenaltyWeights::default();
    let empty: Vec<MeasureCastoffMetric> = Vec::new();
    let err1 = solve_system_castoff_dp(&empty, &geom, &weights).err();
    assert_eq!(err1, Some(CastoffSpecError::EmptyMeasureSequence));

    let mut bad = make_sample_measures(4, 18.0);
    bad[2].measure_index = 99;
    let err2 = solve_system_castoff_dp(&bad, &geom, &weights).err();
    assert!(matches!(
        err2,
        Some(CastoffSpecError::InvalidMeasureIndex {
            expected: 2,
            actual: 99
        })
    ));

    let mut bad_w = CastoffPenaltyWeights::default();
    bad_w.stretch_weight = -1.0;
    let err3 = bad_w.validate().err();
    assert!(matches!(
        err3,
        Some(CastoffSpecError::InvalidPenaltyWeight { .. })
    ));
}

#[test]
fn empty_staff_hiding_protects_first_system_and_hides_later_rests() {
    let (staves, groups) = make_orchestra_staves();
    let measures = make_sample_measures(12, 20.0);
    let rules = EmptyStaffHideRules::default();
    let jcfg = VerticalJustifyConfig::default();

    let first_sys = SystemBreakSegment {
        system_index: 0,
        start_measure: 0,
        end_measure_exclusive: 4,
        bar_count: 4,
        is_first_system: true,
        is_last_system: false,
        horizontal_fit: evaluate_system_horizontal_fit(
            &measures,
            0,
            4,
            90.0,
            false,
            &CastoffPenaltyWeights::default(),
        )
        .unwrap_or_else(|_| SystemHorizontalFit {
            start_measure: 0,
            end_measure_exclusive: 4,
            target_width_sp: 90.0,
            preamble_width_sp: 6.5,
            natural_measures_width_sp: 80.0,
            min_measures_width_sp: 52.0,
            max_measures_width_sp: 152.0,
            fill_ratio: 0.9,
            stretch_ratio: 1.0,
            justified: true,
            is_overfull: false,
            breakdown: CastoffPenaltyBreakdown::zero(),
        }),
    };
    let opt0 =
        optimize_system_staff_visibility(&first_sys, &measures, &staves, &groups, &rules, &jcfg);
    assert!(opt0.is_ok());
    if let Ok(o0) = opt0 {
        assert_eq!(o0.visible_staves.len(), 6);
        assert!(o0.hidden_staff_ids.is_empty());
        assert_eq!(o0.visible_groups.len(), 4);
    }

    let mid_sys = SystemBreakSegment {
        system_index: 1,
        start_measure: 4,
        end_measure_exclusive: 8,
        bar_count: 4,
        is_first_system: false,
        is_last_system: false,
        horizontal_fit: first_sys.horizontal_fit.clone(),
    };
    let opt1 =
        optimize_system_staff_visibility(&mid_sys, &measures, &staves, &groups, &rules, &jcfg);
    assert!(opt1.is_ok());
    if let Ok(o1) = opt1 {
        assert_eq!(o1.hidden_staff_ids, vec![1, 2, 3]);
        assert_eq!(o1.visible_staves.len(), 3);
        assert!(o1.empty_hide_savings_sp > 0.0);
        assert_eq!(o1.visible_groups.len(), 2);
        assert_eq!(o1.visible_groups[0].group_id, 30);
        assert!(o1.visible_groups[0].use_brace);
    }
}

#[test]
fn empty_staff_hiding_respects_lyrics_ossia_and_group_keep_together() {
    let mut s1 = StaffDescriptor::standard(1, StaffFamilyKind::Vocal, "人声");
    s1.visibility_mode = StaffVisibilityMode::HideWhenEmpty;
    let mut s2 = StaffDescriptor::standard(2, StaffFamilyKind::Keyboard, "伴奏上");
    s2.group_id = Some(100);
    let mut s3 = StaffDescriptor::standard(3, StaffFamilyKind::Keyboard, "伴奏下");
    s3.group_id = Some(100);
    let mut s4 = StaffDescriptor::standard(4, StaffFamilyKind::Other, "小谱");
    s4.is_ossia = true;
    let mut s5 = StaffDescriptor::standard(5, StaffFamilyKind::Other, "隐藏轨");
    s5.visibility_mode = StaffVisibilityMode::NeverShow;

    let staves = vec![s1, s2, s3, s4, s5];
    let groups = vec![StaffGroupRule {
        group_id: 100,
        family: StaffFamilyKind::Keyboard,
        staff_ids: vec![2, 3],
        keep_together_mode: BracketKeepTogetherMode::KeepAllIfAnyActive,
        use_brace: true,
    }];

    let mut m = MeasureCastoffMetric::simple(0, 20.0);
    let mut vocal_rest = StaffMeasureContent::full_rest(1, 4.0);
    vocal_rest.has_lyrics = true;
    m.staff_contents = vec![
        vocal_rest,
        StaffMeasureContent::active(2, 0.5),
        StaffMeasureContent::full_rest(3, 4.0),
        StaffMeasureContent::full_rest(4, 4.0),
        StaffMeasureContent::active(5, 1.0),
    ];
    let measures = vec![m];
    let sys = SystemBreakSegment {
        system_index: 0,
        start_measure: 0,
        end_measure_exclusive: 1,
        bar_count: 1,
        is_first_system: false,
        is_last_system: true,
        horizontal_fit: SystemHorizontalFit {
            start_measure: 0,
            end_measure_exclusive: 1,
            target_width_sp: 80.0,
            preamble_width_sp: 6.5,
            natural_measures_width_sp: 20.0,
            min_measures_width_sp: 13.0,
            max_measures_width_sp: 38.0,
            fill_ratio: 0.27,
            stretch_ratio: 1.0,
            justified: false,
            is_overfull: false,
            breakdown: CastoffPenaltyBreakdown::zero(),
        },
    };
    let opt = optimize_system_staff_visibility(
        &sys,
        &measures,
        &staves,
        &groups,
        &EmptyStaffHideRules::default(),
        &VerticalJustifyConfig::default(),
    );
    assert!(opt.is_ok());
    if let Ok(o) = opt {
        let vis: BTreeSet<u32> = o.visible_staves.iter().map(|v| v.staff_id).collect();
        assert!(vis.contains(&1));
        assert!(vis.contains(&2));
        assert!(vis.contains(&3));
        assert!(!vis.contains(&4));
        assert!(!vis.contains(&5));
        assert!(
            o.visible_staves
                .iter()
                .any(|v| v.staff_id == 3 && v.kept_by_group_rule)
        );
    }
}

#[test]
fn page_turn_rest_preference_favors_rests_and_odd_pages() {
    let staves = vec![StaffDescriptor::standard(
        1,
        StaffFamilyKind::Strings,
        "小提琴",
    )];
    let prefs = PageTurnRestPreferences::default();

    let mut m_rest = MeasureCastoffMetric::simple(0, 20.0);
    let mut rest_c = StaffMeasureContent::full_rest(1, 4.0);
    rest_c.multi_bar_rest_span = 3;
    m_rest.staff_contents = vec![rest_c];
    m_rest.barline_after = BarlineKind::Double;

    let mut m_busy = MeasureCastoffMetric::simple(0, 20.0);
    let mut busy_c = StaffMeasureContent::active(1, 2.0);
    busy_c.crosses_barline_tie_out = true;
    busy_c.crosses_barline_slur_out = true;
    m_busy.staff_contents = vec![busy_c];

    let dummy_sys = SystemBreakSegment {
        system_index: 0,
        start_measure: 0,
        end_measure_exclusive: 1,
        bar_count: 1,
        is_first_system: true,
        is_last_system: false,
        horizontal_fit: SystemHorizontalFit {
            start_measure: 0,
            end_measure_exclusive: 1,
            target_width_sp: 80.0,
            preamble_width_sp: 6.5,
            natural_measures_width_sp: 20.0,
            min_measures_width_sp: 13.0,
            max_measures_width_sp: 38.0,
            fill_ratio: 0.27,
            stretch_ratio: 1.0,
            justified: false,
            is_overfull: false,
            breakdown: CastoffPenaltyBreakdown::zero(),
        },
    };

    let c_rest_odd = evaluate_page_turn_rest_candidate(
        &dummy_sys,
        None,
        &[m_rest.clone()],
        &staves,
        &[1],
        PageSide::RightOdd,
        &prefs,
    );
    let c_rest_even = evaluate_page_turn_rest_candidate(
        &dummy_sys,
        None,
        &[m_rest],
        &staves,
        &[1],
        PageSide::LeftEven,
        &prefs,
    );
    let c_busy_odd = evaluate_page_turn_rest_candidate(
        &dummy_sys,
        None,
        &[m_busy],
        &staves,
        &[1],
        PageSide::RightOdd,
        &prefs,
    );

    assert!(c_rest_odd.is_physical_turn);
    assert!(!c_rest_even.is_physical_turn);
    assert!(c_rest_odd.turn_quality_score > c_rest_even.turn_quality_score);
    assert!(c_rest_odd.turn_quality_score > c_busy_odd.turn_quality_score);
    assert!(c_busy_odd.has_cross_turn_tie);
    assert!(c_busy_odd.has_cross_turn_slur);
    assert!(c_busy_odd.turn_penalty > 0.0);
}

#[test]
fn vertical_justify_handles_full_last_page_anti_overstretch_and_compression() {
    let geom = ScorePageGeometry::from_preset(ScorePaperPreset::A4, PageOrientation::Portrait);
    let cfg = VerticalJustifyConfig::default();

    let mk_opt = |idx: usize, h: f64| SystemStaffOptimization {
        system_index: idx,
        visible_staves: vec![
            VisibleStaffSlot {
                slot_index: 0,
                staff_id: 1,
                family: StaffFamilyKind::Keyboard,
                group_id: Some(1),
                effective_height_sp: h * 0.4,
                max_extra_above_sp: 0.0,
                max_extra_below_sp: 0.0,
                kept_by_group_rule: false,
                kept_by_first_system_rule: false,
            },
            VisibleStaffSlot {
                slot_index: 1,
                staff_id: 2,
                family: StaffFamilyKind::Keyboard,
                group_id: Some(1),
                effective_height_sp: h * 0.4,
                max_extra_above_sp: 0.0,
                max_extra_below_sp: 0.0,
                kept_by_group_rule: false,
                kept_by_first_system_rule: false,
            },
        ],
        hidden_staff_ids: Vec::new(),
        visible_groups: vec![VisibleGroupSpan {
            group_id: 1,
            start_slot_index: 0,
            end_slot_index_inclusive: 1,
            use_brace: true,
        }],
        staff_body_height_sp: h * 0.8,
        total_intra_gap_natural_sp: 6.0,
        total_inter_gap_natural_sp: 0.0,
        natural_system_height_sp: h * 0.8 + 6.0,
        empty_hide_savings_sp: 0.0,
    };

    let opts = vec![mk_opt(0, 30.0), mk_opt(1, 30.0), mk_opt(2, 30.0)];

    let sparse_last = PageBreakAssignment {
        page_index: 1,
        page_side: PageSide::LeftEven,
        is_first_page: false,
        is_last_page: true,
        start_system_index: 0,
        end_system_index_exclusive: 1,
        system_count: 1,
        usable_height_sp: 120.0,
        natural_height_sp: 34.0,
        natural_fill_ratio: 34.0 / 120.0,
        turn_candidate_after: None,
    };
    let j_sparse = justify_page_vertical(&sparse_last, &opts, &geom, &cfg);
    assert!(j_sparse.is_ok());
    if let Ok(jp) = j_sparse {
        assert_eq!(jp.mode, JustificationMode::NaturalTopAligned);
        assert!(jp.anti_overstretch_triggered);
        assert_approx(jp.effective_stretch_ratio, 1.0, 1e-6);
    }

    let capped_last = PageBreakAssignment {
        page_index: 1,
        page_side: PageSide::LeftEven,
        is_first_page: false,
        is_last_page: true,
        start_system_index: 0,
        end_system_index_exclusive: 2,
        system_count: 2,
        usable_height_sp: 110.0,
        natural_height_sp: 76.0,
        natural_fill_ratio: 76.0 / 110.0,
        turn_candidate_after: None,
    };
    let j_capped = justify_page_vertical(&capped_last, &opts, &geom, &cfg);
    assert!(j_capped.is_ok());
    if let Ok(jp) = j_capped {
        assert!(jp.anti_overstretch_triggered);
        assert!(jp.effective_stretch_ratio <= cfg.last_page_max_stretch_factor + 0.01);
        assert!(jp.final_height_sp <= jp.usable_height_sp + 0.01);
    }

    let normal_fit = PageBreakAssignment {
        page_index: 0,
        page_side: PageSide::RightOdd,
        is_first_page: true,
        is_last_page: false,
        start_system_index: 0,
        end_system_index_exclusive: 3,
        system_count: 3,
        usable_height_sp: 132.0,
        natural_height_sp: 124.0,
        natural_fill_ratio: 124.0 / 132.0,
        turn_candidate_after: None,
    };
    let j_norm = justify_page_vertical(&normal_fit, &opts, &geom, &cfg);
    assert!(j_norm.is_ok());
    if let Ok(jp) = j_norm {
        assert_eq!(jp.mode, JustificationMode::FullJustified);
        assert!(!jp.anti_overstretch_triggered);
        assert!(jp.final_height_sp >= jp.natural_height_sp);
    }

    let tight_page = PageBreakAssignment {
        page_index: 1,
        page_side: PageSide::LeftEven,
        is_first_page: false,
        is_last_page: false,
        start_system_index: 0,
        end_system_index_exclusive: 3,
        system_count: 3,
        usable_height_sp: 108.0,
        natural_height_sp: 118.0,
        natural_fill_ratio: 118.0 / 108.0,
        turn_candidate_after: None,
    };
    let j_comp = justify_page_vertical(&tight_page, &opts, &geom, &cfg);
    assert!(j_comp.is_ok());
    if let Ok(jp) = j_comp {
        assert!(matches!(
            jp.mode,
            JustificationMode::CompressedToFit | JustificationMode::OverflowClamped
        ));
        assert!(jp.final_height_sp < jp.natural_height_sp);
    }
}

#[test]
fn end_to_end_pipeline_is_deterministic_and_passes_audit() {
    let (staves, groups) = make_orchestra_staves();
    let measures = make_sample_measures(32, 19.0);
    let config = ScoreCastoffPipelineConfig::default();

    let run1 = run_castoff_and_justify_pipeline(&measures, &staves, &groups, &config);
    let run2 = run_castoff_and_justify_pipeline(&measures, &staves, &groups, &config);
    assert!(run1.is_ok() && run2.is_ok());
    if let (Ok(p1), Ok(p2)) = (run1, run2) {
        assert_eq!(p1.fingerprint_fnv1a64, p2.fingerprint_fnv1a64);
        assert_eq!(p1.pages.len(), p2.pages.len());
        assert!(p1.total_hidden_staff_slots > 0);
        assert!(p1.total_height_saved_sp > 0.0);
        let summary = format_plan_summary_zh(&p1);
        assert!(summary.contains("乐谱分页分行结果"));
        assert!(summary.contains("隐藏空谱表槽位"));
        assert!(summary.contains("指纹"));
        assert!(audit_castoff_plan(&p1, measures.len(), &config.justify_config).is_ok());

        let mut broken = p1;
        broken.castoff.systems.clear();
        let audit_err = audit_castoff_plan(&broken, measures.len(), &config.justify_config).err();
        assert!(matches!(
            audit_err,
            Some(CastoffSpecError::PlanAuditFailed { .. })
        ));
    }
}

#[test]
fn fixed_page_count_and_invalid_catalog_validation() {
    let (staves, groups) = make_orchestra_staves();
    let measures = make_sample_measures(16, 18.0);
    let mut cfg = ScoreCastoffPipelineConfig::default();
    cfg.geometry = ScorePageGeometry::from_preset(ScorePaperPreset::A3, PageOrientation::Portrait);
    cfg.page_target_mode = PageTargetMode::FixedPageCount(2);
    let res = run_castoff_and_justify_pipeline(&measures, &staves, &groups, &cfg);
    assert!(res.is_ok());
    if let Ok(plan) = res {
        assert_eq!(plan.pages.len(), 2);
        assert_eq!(plan.page_breaks.physical_turn_count, 1);
    }

    cfg.page_target_mode = PageTargetMode::FixedPageCount(99);
    let err = run_castoff_and_justify_pipeline(&measures, &staves, &groups, &cfg).err();
    assert!(matches!(
        err,
        Some(CastoffSpecError::TargetPageCountUnfeasible { .. })
    ));

    let dup_staves = vec![
        StaffDescriptor::standard(7, StaffFamilyKind::Strings, "A"),
        StaffDescriptor::standard(7, StaffFamilyKind::Strings, "B"),
    ];
    let dup_err = validate_staff_catalog_and_groups(&dup_staves, &[]).err();
    assert_eq!(
        dup_err,
        Some(CastoffSpecError::DuplicateStaffId { staff_id: 7 })
    );
}
