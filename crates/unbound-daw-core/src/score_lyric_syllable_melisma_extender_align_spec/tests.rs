use super::{
    LyricDiagnosticKind, LyricEngravingSpecConfig, LyricLayoutPlan, LyricLayoutRequest,
    LyricSpecError, LyricSyllableInput, SyllableAlignmentPolicy, SyllableKind,
    SystemGeometryBounds, estimate_syllable_width_sp, plan_vocal_lyric_layout,
    validate_lyric_layout_request,
};

fn make_system(index: u32, left: f64, right: f64, lowest_y: f64) -> SystemGeometryBounds {
    SystemGeometryBounds {
        system_index: index,
        content_left_x_sp: left,
        content_right_x_sp: right,
        lowest_staff_element_y_sp: lowest_y,
    }
}

fn make_syllable(
    id: u64,
    verse: u16,
    sys: u32,
    bar: u32,
    tick: u64,
    anchor_x: f64,
    text: &str,
    kind: SyllableKind,
) -> LyricSyllableInput {
    LyricSyllableInput {
        syllable_id: id,
        verse_index: verse,
        system_index: sys,
        bar_index: bar,
        onset_tick: tick,
        anchor_x_sp: anchor_x,
        notehead_width_sp: 1.18,
        text: String::from(text),
        kind,
        alignment: SyllableAlignmentPolicy::CenterOnNotehead,
        melisma_end_system_index: None,
        melisma_end_x_sp: None,
        elision_count: 0,
    }
}

fn run_plan_ok(request: &LyricLayoutRequest) -> LyricLayoutPlan {
    match plan_vocal_lyric_layout(request) {
        Ok(plan) => plan,
        Err(err) => {
            assert!(false, "排版规划失败：{}", err);
            loop {}
        }
    }
}

#[test]
fn test_single_verse_center_and_optical_vowel_alignment() {
    let cfg = LyricEngravingSpecConfig::default();
    let mut s1 = make_syllable(1, 1, 0, 0, 0, 10.0, "sing", SyllableKind::Single);
    s1.alignment = SyllableAlignmentPolicy::CenterOnNotehead;

    let mut s2 = make_syllable(2, 1, 0, 0, 960, 20.0, "love,", SyllableKind::Single);
    s2.alignment = SyllableAlignmentPolicy::OpticalVowelCenter;

    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![make_system(0, 4.0, 40.0, 6.0)],
        syllables: vec![s1, s2],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.placed_syllables.len(), 2);
    assert_eq!(plan.audit.overlap_violation_count, 0);

    let p1 = &plan.placed_syllables[0];
    let w1 = estimate_syllable_width_sp("sing", 0, &cfg);
    assert!((p1.box_sp.left_x_sp - (10.0 - w1 * 0.5)).abs() < 1e-6);
    assert!((p1.baseline_y_sp - 7.4).abs() < 1e-6);
    assert!(p1.box_sp.bottom_y_sp() > p1.box_sp.top_y_sp);

    let p2 = &plan.placed_syllables[1];
    let w2 = estimate_syllable_width_sp("love,", 0, &cfg);
    let pure_center_left = 20.0 - w2 * 0.5;
    assert!(p2.box_sp.left_x_sp > pure_center_left);
}

#[test]
fn test_dense_cjk_and_latin_syllables_prevent_overlap_and_request_expansion() {
    let cfg = LyricEngravingSpecConfig::default();
    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![make_system(0, 2.0, 50.0, 5.0)],
        syllables: vec![
            make_syllable(1, 1, 0, 0, 0, 6.0, "明月几时有", SyllableKind::Single),
            make_syllable(2, 1, 0, 0, 480, 7.5, "把酒问青天", SyllableKind::Single),
            make_syllable(3, 1, 0, 0, 960, 9.0, "extraordinary", SyllableKind::Single),
        ],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.overlap_violation_count, 0);
    assert!(plan.audit.total_requested_expansion_sp > 0.0);
    assert!(plan.audit.max_horizontal_shift_sp > cfg.max_anchor_shift_sp);
    assert!(!plan.column_expansion_by_syllable.is_empty());

    let g01 = plan.placed_syllables[0]
        .box_sp
        .horizontal_gap_to(plan.placed_syllables[1].box_sp);
    let g12 = plan.placed_syllables[1]
        .box_sp
        .horizontal_gap_to(plan.placed_syllables[2].box_sp);
    assert!(g01 >= cfg.min_syllable_gap_sp - 1e-6);
    assert!(g12 >= cfg.min_syllable_gap_sp - 1e-6);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == LyricDiagnosticKind::ColumnExpansionRequested)
    );
}

#[test]
fn test_multi_verse_vertical_stacking_and_baseline_isolation() {
    let cfg = LyricEngravingSpecConfig::default();
    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![make_system(0, 2.0, 40.0, 5.0)],
        syllables: vec![
            make_syllable(1, 1, 0, 0, 0, 10.0, "第一段长词组", SyllableKind::Single),
            make_syllable(2, 1, 0, 0, 480, 11.0, "紧邻", SyllableKind::Single),
            make_syllable(3, 2, 0, 0, 0, 10.0, "二", SyllableKind::Single),
            make_syllable(4, 3, 0, 0, 0, 10.0, "三", SyllableKind::Single),
        ],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.verse_count, 3);
    assert_eq!(plan.audit.overlap_violation_count, 0);

    let y1 = plan.verse_baselines_by_system.get(&(0, 1)).copied();
    let y2 = plan.verse_baselines_by_system.get(&(0, 2)).copied();
    let y3 = plan.verse_baselines_by_system.get(&(0, 3)).copied();
    assert_eq!(y1, Some(6.4));
    assert_eq!(y2, Some(6.4 + cfg.verse_row_spacing_sp));
    assert_eq!(y3, Some(6.4 + 2.0 * cfg.verse_row_spacing_sp));

    let v2 = plan.placed_syllables.iter().find(|s| s.syllable_id == 3);
    assert!(v2.is_some());
    if let Some(s) = v2 {
        assert!(s.horizontal_shift_sp.abs() < 1e-6);
    }
}

#[test]
fn test_hyphen_placement_single_and_wide_span_repeated() {
    let cfg = LyricEngravingSpecConfig::default();
    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![make_system(0, 2.0, 60.0, 5.0)],
        syllables: vec![
            make_syllable(1, 1, 0, 0, 0, 8.0, "al", SyllableKind::Begin),
            make_syllable(2, 1, 0, 0, 480, 12.0, "le", SyllableKind::Middle),
            make_syllable(3, 1, 0, 0, 960, 26.0, "lu", SyllableKind::Middle),
            make_syllable(4, 1, 0, 0, 1440, 30.0, "ia", SyllableKind::End),
        ],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.overlap_violation_count, 0);
    assert!(plan.placed_hyphens.len() >= 5);

    let wide_hyphens: Vec<_> = plan
        .placed_hyphens
        .iter()
        .filter(|h| h.from_syllable_id == 2 && h.to_syllable_id == 3)
        .collect();
    assert!(wide_hyphens.len() >= 3);
    assert_eq!(wide_hyphens[0].repeat_index, 0);
    assert_eq!(wide_hyphens[1].repeat_index, 1);
    assert!(wide_hyphens[0].center_x_sp < wide_hyphens[1].center_x_sp);
}

#[test]
fn test_hyphen_collision_pushes_next_syllable_for_hyphen_clearance() {
    let cfg = LyricEngravingSpecConfig::default();
    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![make_system(0, 2.0, 40.0, 5.0)],
        syllables: vec![
            make_syllable(1, 1, 0, 0, 0, 10.0, "wa", SyllableKind::Begin),
            make_syllable(2, 1, 0, 0, 240, 11.75, "ter", SyllableKind::End),
        ],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.overlap_violation_count, 0);
    assert_eq!(plan.placed_hyphens.len(), 1);
    let gap = plan.placed_syllables[0]
        .box_sp
        .horizontal_gap_to(plan.placed_syllables[1].box_sp);
    assert!(gap >= cfg.hyphen_glyph_width_sp + 2.0 * cfg.min_hyphen_side_gap_sp - 1e-6);
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == LyricDiagnosticKind::HyphenCollisionResolved)
    );
}

#[test]
fn test_cross_system_hyphen_split_emits_trailing_and_leading_hyphens() {
    let cfg = LyricEngravingSpecConfig::default();
    let req = LyricLayoutRequest {
        config: cfg,
        systems: vec![
            make_system(0, 4.0, 32.0, 5.0),
            make_system(1, 4.0, 32.0, 5.5),
        ],
        syllables: vec![
            make_syllable(1, 1, 0, 3, 1440, 29.0, "glo", SyllableKind::Begin),
            make_syllable(2, 1, 1, 4, 0, 9.0, "ria", SyllableKind::End),
        ],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.overlap_violation_count, 0);
    assert_eq!(plan.placed_hyphens.len(), 2);

    let trailing = plan
        .placed_hyphens
        .iter()
        .find(|h| h.is_system_break_trailing);
    let leading = plan
        .placed_hyphens
        .iter()
        .find(|h| h.is_system_break_leading);
    assert!(trailing.is_some());
    assert!(leading.is_some());
    if let Some(h) = trailing {
        assert_eq!(h.system_index, 0);
    }
    if let Some(h) = leading {
        assert_eq!(h.system_index, 1);
    }
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == LyricDiagnosticKind::HyphenSplitAcrossSystem)
    );
}

#[test]
fn test_melisma_extender_same_system_and_left_align() {
    let cfg = LyricEngravingSpecConfig::default();
    let mut s1 = make_syllable(1, 1, 0, 0, 0, 10.0, "ah", SyllableKind::Single);
    s1.alignment = SyllableAlignmentPolicy::LeftAlignOnMelisma;
    s1.melisma_end_system_index = Some(0);
    s1.melisma_end_x_sp = Some(22.0);

    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![make_system(0, 4.0, 40.0, 5.0)],
        syllables: vec![s1],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.overlap_violation_count, 0);
    assert_eq!(plan.placed_extenders.len(), 1);

    let p1 = &plan.placed_syllables[0];
    assert!((p1.box_sp.left_x_sp - (10.0 - 1.18 * 0.5)).abs() < 1e-6);

    let ext = &plan.placed_extenders[0];
    assert!(!ext.is_continuation_segment);
    assert!(!ext.is_truncated_for_collision);
    assert!((ext.start_x_sp - (p1.box_sp.right_x_sp() + cfg.extender_start_gap_sp)).abs() < 1e-6);
    assert!((ext.end_x_sp - 22.0).abs() < 1e-6);
    assert!((ext.thickness_sp - cfg.extender_thickness_sp).abs() < 1e-6);
}

#[test]
fn test_melisma_extender_truncation_and_short_suppression() {
    let cfg = LyricEngravingSpecConfig::default();

    let mut s1 = make_syllable(1, 1, 0, 0, 0, 10.0, "oh", SyllableKind::Single);
    s1.melisma_end_system_index = Some(0);
    s1.melisma_end_x_sp = Some(19.5);

    let mut s2 = make_syllable(2, 1, 0, 0, 960, 18.0, "day", SyllableKind::Single);
    s2.melisma_end_system_index = Some(0);
    s2.melisma_end_x_sp = Some(19.1);

    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![make_system(0, 4.0, 40.0, 5.0)],
        syllables: vec![s1, s2],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.overlap_violation_count, 0);
    assert_eq!(plan.placed_extenders.len(), 1);
    assert!(plan.placed_extenders[0].is_truncated_for_collision);
    assert!(
        plan.placed_extenders[0].end_x_sp
            <= plan.placed_syllables[1].box_sp.left_x_sp - cfg.extender_end_margin_sp + 1e-6
    );
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == LyricDiagnosticKind::MelismaTruncatedBeforeNextSyllable)
    );
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == LyricDiagnosticKind::MelismaSuppressedTooShort)
    );
}

#[test]
fn test_cross_system_melisma_extender_splits_across_three_systems() {
    let cfg = LyricEngravingSpecConfig::default();
    let mut s1 = make_syllable(1, 1, 0, 0, 0, 20.0, "amen", SyllableKind::Single);
    s1.melisma_end_system_index = Some(2);
    s1.melisma_end_x_sp = Some(18.0);

    let s2 = make_syllable(2, 1, 2, 8, 960, 24.0, "end", SyllableKind::Single);

    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![
            make_system(0, 4.0, 32.0, 5.0),
            make_system(1, 4.0, 32.0, 5.2),
            make_system(2, 4.0, 32.0, 5.4),
        ],
        syllables: vec![s1, s2],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.overlap_violation_count, 0);
    assert_eq!(plan.audit.total_extenders, 3);
    assert!(!plan.placed_extenders[0].is_continuation_segment);
    assert_eq!(plan.placed_extenders[0].system_index, 0);
    assert!(plan.placed_extenders[1].is_continuation_segment);
    assert_eq!(plan.placed_extenders[1].system_index, 1);
    assert!(plan.placed_extenders[2].is_continuation_segment);
    assert_eq!(plan.placed_extenders[2].system_index, 2);
    assert!(
        (plan.placed_extenders[1].start_x_sp - (4.0 + cfg.system_left_extender_inset_sp)).abs()
            < 1e-6
    );
    assert!(
        plan.diagnostics
            .iter()
            .any(|d| d.kind == LyricDiagnosticKind::MelismaSplitAcrossSystem)
    );
}

#[test]
fn test_validation_errors_are_simplified_chinese() {
    let mut bad_cfg = LyricEngravingSpecConfig::default();
    bad_cfg.min_syllable_gap_sp = -0.1;
    let err_cfg = validate_lyric_layout_request(&LyricLayoutRequest {
        config: bad_cfg,
        systems: vec![make_system(0, 4.0, 30.0, 5.0)],
        syllables: Vec::new(),
    });
    assert!(matches!(err_cfg, Err(LyricSpecError::InvalidConfig { .. })));
    if let Err(err) = err_cfg {
        assert!(err.to_string().contains("歌词排版规范配置无效"));
    }

    let err_empty_sys = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: Vec::new(),
        syllables: Vec::new(),
    });
    assert_eq!(err_empty_sys, Err(LyricSpecError::EmptySystems));

    let err_dup_sys = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![
            make_system(0, 4.0, 30.0, 5.0),
            make_system(0, 4.0, 30.0, 5.0),
        ],
        syllables: Vec::new(),
    });
    assert!(matches!(
        err_dup_sys,
        Err(LyricSpecError::DuplicateSystemIndex { system_index: 0 })
    ));

    let err_bad_sys = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![make_system(0, 30.0, 10.0, 5.0)],
        syllables: Vec::new(),
    });
    assert!(matches!(
        err_bad_sys,
        Err(LyricSpecError::InvalidSystemBounds {
            system_index: 0,
            ..
        })
    ));

    let err_dup_id = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![make_system(0, 4.0, 30.0, 5.0)],
        syllables: vec![
            make_syllable(9, 1, 0, 0, 0, 10.0, "a", SyllableKind::Single),
            make_syllable(9, 1, 0, 0, 480, 14.0, "b", SyllableKind::Single),
        ],
    });
    assert_eq!(
        err_dup_id,
        Err(LyricSpecError::DuplicateSyllableId { syllable_id: 9 })
    );

    let err_verse_zero = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![make_system(0, 4.0, 30.0, 5.0)],
        syllables: vec![make_syllable(
            1,
            0,
            0,
            0,
            0,
            10.0,
            "a",
            SyllableKind::Single,
        )],
    });
    assert_eq!(
        err_verse_zero,
        Err(LyricSpecError::InvalidVerseIndex { syllable_id: 1 })
    );

    let err_unknown_sys = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![make_system(0, 4.0, 30.0, 5.0)],
        syllables: vec![make_syllable(
            1,
            1,
            7,
            0,
            0,
            10.0,
            "a",
            SyllableKind::Single,
        )],
    });
    assert_eq!(
        err_unknown_sys,
        Err(LyricSpecError::UnknownSystemIndex {
            syllable_id: 1,
            system_index: 7,
        })
    );

    let err_empty_text = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![make_system(0, 4.0, 30.0, 5.0)],
        syllables: vec![make_syllable(
            1,
            1,
            0,
            0,
            0,
            10.0,
            "   ",
            SyllableKind::Single,
        )],
    });
    assert_eq!(
        err_empty_text,
        Err(LyricSpecError::EmptySyllableText { syllable_id: 1 })
    );

    let mut bad_num = make_syllable(1, 1, 0, 0, 0, f64::NAN, "a", SyllableKind::Single);
    let err_num = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![make_system(0, 4.0, 30.0, 5.0)],
        syllables: vec![bad_num.clone()],
    });
    assert!(matches!(
        err_num,
        Err(LyricSpecError::InvalidNumericValue { syllable_id: 1, .. })
    ));

    bad_num.anchor_x_sp = 10.0;
    bad_num.kind = SyllableKind::Begin;
    bad_num.melisma_end_system_index = Some(0);
    bad_num.melisma_end_x_sp = Some(15.0);
    let err_melisma = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![make_system(0, 4.0, 30.0, 5.0)],
        syllables: vec![
            bad_num,
            make_syllable(2, 1, 0, 0, 480, 16.0, "b", SyllableKind::End),
        ],
    });
    assert!(matches!(
        err_melisma,
        Err(LyricSpecError::InvalidMelismaRange { syllable_id: 1, .. })
    ));

    let err_seq = validate_lyric_layout_request(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![make_system(0, 4.0, 30.0, 5.0)],
        syllables: vec![make_syllable(
            1,
            1,
            0,
            0,
            0,
            10.0,
            "orphan",
            SyllableKind::End,
        )],
    });
    assert!(matches!(
        err_seq,
        Err(LyricSpecError::InvalidSyllableSequence {
            verse_index: 1,
            syllable_id: 1,
            ..
        })
    ));
}

#[test]
fn test_deterministic_output_independent_of_input_order() {
    let sys0 = make_system(0, 4.0, 36.0, 5.0);
    let sys1 = make_system(1, 4.0, 36.0, 5.5);

    let s1 = make_syllable(1, 1, 0, 0, 0, 10.0, "ha", SyllableKind::Begin);
    let s2 = make_syllable(2, 1, 0, 0, 480, 16.0, "ppy", SyllableKind::End);
    let mut s3 = make_syllable(3, 2, 0, 0, 0, 10.0, "春", SyllableKind::Single);
    s3.melisma_end_system_index = Some(1);
    s3.melisma_end_x_sp = Some(16.0);
    let s4 = make_syllable(4, 2, 1, 2, 0, 22.0, "风", SyllableKind::Single);

    let plan_a = run_plan_ok(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![sys0.clone(), sys1.clone()],
        syllables: vec![s1.clone(), s2.clone(), s3.clone(), s4.clone()],
    });

    let plan_b = run_plan_ok(&LyricLayoutRequest {
        config: LyricEngravingSpecConfig::default(),
        systems: vec![sys1, sys0],
        syllables: vec![s4, s2, s3, s1],
    });

    assert_eq!(plan_a, plan_b);
}

#[test]
fn test_elision_width_and_stress_zero_overlap_audit() {
    let cfg = LyricEngravingSpecConfig::default();
    let w_no_elision = estimate_syllable_width_sp("l'a", 0, &cfg);
    let w_with_elision = estimate_syllable_width_sp("l'a", 2, &cfg);
    assert!(w_with_elision > w_no_elision);

    let mut s1 = make_syllable(1, 1, 0, 0, 0, 6.0, "se_un", SyllableKind::Single);
    s1.elision_count = 1;
    let s2 = make_syllable(2, 1, 0, 0, 240, 8.0, "gi", SyllableKind::Begin);
    let s3 = make_syllable(3, 1, 0, 0, 480, 9.0, "or", SyllableKind::Middle);
    let mut s4 = make_syllable(4, 1, 0, 0, 720, 10.5, "no", SyllableKind::End);
    s4.melisma_end_system_index = Some(0);
    s4.melisma_end_x_sp = Some(22.0);
    let s5 = make_syllable(5, 1, 0, 1, 0, 20.0, "静夜思", SyllableKind::Single);

    let req = LyricLayoutRequest {
        config: cfg.clone(),
        systems: vec![make_system(0, 4.0, 42.0, 5.0)],
        syllables: vec![s1, s2, s3, s4, s5],
    };

    let plan = run_plan_ok(&req);
    assert_eq!(plan.audit.total_syllables, 5);
    assert_eq!(plan.audit.total_hyphens, 2);
    assert_eq!(plan.audit.total_extenders, 1);
    assert_eq!(plan.audit.system_count, 1);
    assert_eq!(plan.audit.overlap_violation_count, 0);
    assert!(
        plan.audit
            .min_observed_syllable_gap_sp
            .is_some_and(|g| g >= cfg.min_syllable_gap_sp - 1e-6)
    );
}
