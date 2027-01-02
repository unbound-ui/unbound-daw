use super::{
    TupletBeamCoverage, TupletBracketPolicy, TupletBracketStyle, TupletDisplayError, TupletElement,
    TupletElementKind, TupletEngravingConfig, TupletNumberAlignment, TupletPlacement,
    TupletRatioDisplay, TupletRestCrossingPolicy, TupletSpec, TupletUnitDuration,
    classify_beam_coverage, is_standard_tuplet_ratio, summarize_tuplet_batch,
    validate_and_layout_tuplets, validate_config,
};

fn note(start: u64, end: u64, beam: Option<u32>, bar: u32, stem_up: bool) -> TupletElement {
    TupletElement {
        start_tick: start,
        end_tick: end,
        kind: TupletElementKind::Note,
        beam_group_id: beam,
        bar_index: bar,
        stem_up,
    }
}

fn rest(start: u64, end: u64, bar: u32) -> TupletElement {
    TupletElement {
        start_tick: start,
        end_tick: end,
        kind: TupletElementKind::Rest,
        beam_group_id: None,
        bar_index: bar,
        stem_up: true,
    }
}

fn triplet_spec(id: u32, elements: Vec<TupletElement>) -> TupletSpec {
    TupletSpec {
        id,
        parent_id: None,
        actual_notes: 3,
        normal_notes: 2,
        unit_duration: TupletUnitDuration {
            numerator: 1,
            denominator: 8,
        },
        bracket_policy: TupletBracketPolicy::Auto,
        ratio_display: TupletRatioDisplay::Auto,
        placement: TupletPlacement::Auto,
        rest_crossing_policy: TupletRestCrossingPolicy::AllowWithBracket,
        allow_cross_barline: false,
        elements,
    }
}

#[test]
fn full_beam_triplet_hides_bracket_and_centers_on_beam() {
    let config = TupletEngravingConfig::default();
    let spec = triplet_spec(
        1,
        vec![
            note(0, 160, Some(10), 0, true),
            note(160, 320, Some(10), 0, true),
            note(320, 480, Some(10), 0, true),
        ],
    );

    let plans = match validate_and_layout_tuplets(&[spec], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let plan = match plans.get(&1) {
        Some(value) => value,
        None => {
            assert!(false, "缺少连音 1 的排版结果");
            return;
        }
    };

    assert_eq!(plan.beam_coverage, TupletBeamCoverage::FullBeam);
    assert!(!plan.bracket.show_bracket);
    assert_eq!(plan.bracket.style, TupletBracketStyle::None);
    assert_eq!(plan.number_alignment, TupletNumberAlignment::CenteredOnBeam);
    assert_eq!(plan.ratio_text.primary_text, "3");
    assert!(plan.is_standard_ratio);
}

#[test]
fn edge_rest_forces_bracket_and_optical_center() {
    let config = TupletEngravingConfig::default();
    let spec = triplet_spec(
        2,
        vec![
            rest(0, 160, 0),
            note(160, 320, Some(2), 0, true),
            note(320, 480, Some(2), 0, true),
        ],
    );

    let plans = match validate_and_layout_tuplets(&[spec], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let plan = match plans.get(&2) {
        Some(value) => value,
        None => {
            assert!(false, "缺少连音 2 的排版结果");
            return;
        }
    };

    assert!(plan.has_edge_rest);
    assert!(plan.bracket.show_bracket);
    assert_eq!(plan.bracket.style, TupletBracketStyle::SolidHooked);
    assert_eq!(
        plan.number_alignment,
        TupletNumberAlignment::OpticalMassCenter
    );
    assert!(plan.warning_codes.contains("EDGE_REST_BRACKET_REQUIRED"));
}

#[test]
fn rest_crossing_disallow_returns_chinese_error() {
    let config = TupletEngravingConfig::default();
    let mut spec = triplet_spec(
        3,
        vec![
            note(0, 160, None, 0, true),
            rest(160, 320, 0),
            note(320, 480, None, 0, true),
        ],
    );
    spec.rest_crossing_policy = TupletRestCrossingPolicy::Disallow;

    let err = match validate_and_layout_tuplets(&[spec], &config) {
        Ok(_) => {
            assert!(false, "应拒绝跨休止符连音");
            return;
        }
        Err(error) => error,
    };

    assert_eq!(
        err,
        TupletDisplayError::UnmatchedRestBreak {
            tuplet_id: 3,
            rest_start: 160,
            rest_end: 320,
        }
    );
    assert!(err.to_string().contains("休止符"));
}

#[test]
fn non_standard_ratio_displays_colon_notation() {
    let config = TupletEngravingConfig::default();
    let mut spec = triplet_spec(
        4,
        vec![note(0, 100, None, 0, false), note(100, 200, None, 0, false)],
    );
    spec.actual_notes = 7;
    spec.normal_notes = 5;

    assert!(!is_standard_tuplet_ratio(7, 5));
    let plans = match validate_and_layout_tuplets(&[spec], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let plan = match plans.get(&4) {
        Some(value) => value,
        None => {
            assert!(false, "缺少连音 4 的排版结果");
            return;
        }
    };

    assert!(!plan.is_standard_ratio);
    assert_eq!(plan.ratio_text.primary_text, "7:5");
    assert!(plan.ratio_text.show_colon);
    assert!(plan.bracket.show_bracket);
    assert_eq!(plan.resolved_placement, TupletPlacement::Below);
    assert!(plan.bracket.vertical_offset_tenths < 0);
}

#[test]
fn nested_tuplets_stack_tiers_and_respect_parent_span() {
    let config = TupletEngravingConfig::default();
    let outer = triplet_spec(
        10,
        vec![
            note(0, 240, Some(1), 0, true),
            note(240, 480, Some(1), 0, true),
            note(480, 720, Some(1), 0, true),
        ],
    );
    let mut inner = triplet_spec(
        11,
        vec![
            note(240, 320, Some(2), 0, true),
            note(320, 400, Some(2), 0, true),
            note(400, 480, Some(2), 0, true),
        ],
    );
    inner.parent_id = Some(10);

    let plans = match validate_and_layout_tuplets(&[outer, inner], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let outer_plan = match plans.get(&10) {
        Some(value) => value,
        None => {
            assert!(false, "缺少外层连音 10");
            return;
        }
    };
    let inner_plan = match plans.get(&11) {
        Some(value) => value,
        None => {
            assert!(false, "缺少内层连音 11");
            return;
        }
    };

    assert_eq!(outer_plan.nesting_depth, 1);
    assert_eq!(outer_plan.bracket.nesting_tier, 1);
    assert_eq!(inner_plan.nesting_depth, 2);
    assert_eq!(inner_plan.bracket.nesting_tier, 0);
    assert!(inner_plan.bracket.show_bracket);
    assert!(
        outer_plan.bracket.vertical_offset_tenths.abs()
            > inner_plan.bracket.vertical_offset_tenths.abs()
    );

    let summary = summarize_tuplet_batch(&plans);
    assert_eq!(summary.total_count, 2);
    assert_eq!(summary.nested_count, 1);
    assert_eq!(summary.max_depth, 2);
}

#[test]
fn detects_cycle_and_span_overflow_and_overlap() {
    let config = TupletEngravingConfig::default();

    let mut a = triplet_spec(20, vec![note(0, 200, None, 0, true)]);
    a.parent_id = Some(21);
    let mut b = triplet_spec(21, vec![note(0, 200, None, 0, true)]);
    b.parent_id = Some(20);
    assert_eq!(
        validate_and_layout_tuplets(&[a, b], &config),
        Err(TupletDisplayError::CyclicNesting { tuplet_id: 20 })
    );

    let parent = triplet_spec(30, vec![note(100, 300, None, 0, true)]);
    let mut child = triplet_spec(31, vec![note(50, 350, None, 0, true)]);
    child.parent_id = Some(30);
    assert_eq!(
        validate_and_layout_tuplets(&[parent, child], &config),
        Err(TupletDisplayError::ParentSpanOverflow {
            tuplet_id: 31,
            parent_id: 30,
        })
    );

    let left = triplet_spec(40, vec![note(0, 240, None, 0, true)]);
    let right = triplet_spec(41, vec![note(200, 400, None, 0, true)]);
    assert_eq!(
        validate_and_layout_tuplets(&[left, right], &config),
        Err(TupletDisplayError::OverlappingSibling {
            first_id: 40,
            second_id: 41,
        })
    );
}

#[test]
fn cross_barline_and_ratio_unit_suffix_and_config_validation() {
    let mut config = TupletEngravingConfig::default();
    let mut spec = triplet_spec(
        50,
        vec![
            note(0, 240, Some(5), 0, true),
            note(240, 480, Some(5), 1, true),
        ],
    );
    assert_eq!(
        validate_and_layout_tuplets(&[spec.clone()], &config),
        Err(TupletDisplayError::CrossBarlineDisallowed { tuplet_id: 50 })
    );

    spec.allow_cross_barline = true;
    spec.ratio_display = TupletRatioDisplay::RatioWithNormalUnit;
    let plans = match validate_and_layout_tuplets(&[spec], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let plan = match plans.get(&50) {
        Some(value) => value,
        None => {
            assert!(false, "缺少连音 50");
            return;
        }
    };
    assert!(plan.crosses_barline);
    assert_eq!(plan.bracket.style, TupletBracketStyle::DashedHooked);
    assert_eq!(plan.ratio_text.primary_text, "3:2 (1/8)");
    assert!(plan.ratio_text.show_unit_suffix);

    config.max_nesting_depth = 0;
    assert_eq!(
        validate_config(&config),
        Err(TupletDisplayError::ZeroNestingLimit)
    );
}

#[test]
fn classify_beam_coverage_handles_mixed_and_empty() {
    let empty: Vec<TupletElement> = Vec::new();
    assert_eq!(classify_beam_coverage(&empty), TupletBeamCoverage::NoBeam);

    let mixed = vec![note(0, 100, Some(1), 0, true), rest(100, 200, 0)];
    assert_eq!(
        classify_beam_coverage(&mixed),
        TupletBeamCoverage::MixedRestAndBeam
    );
}
