use std::collections::BTreeSet;

use super::*;

fn passes(items: &[u8]) -> BTreeSet<u8> {
    items.iter().copied().collect()
}

fn empty_spec(measure_count: u32) -> ScoreNavigationSpec {
    ScoreNavigationSpec {
        measure_count,
        rehearsal_marks: Vec::new(),
        anchors: Vec::new(),
        repeat_barlines: Vec::new(),
        volta_brackets: Vec::new(),
        jumps: Vec::new(),
        limits: ExpansionLimits::default(),
    }
}

#[test]
fn rehearsal_mark_auto_increment_styles() {
    let letter_cfg = RehearsalMarkConfig {
        style: RehearsalMarkStyle::Letter,
        skip_letter_i: true,
        prefix: String::from("R-"),
        start_index: 8,
    };
    let letter_marks = match generate_rehearsal_marks(32, &[1, 9, 17], &letter_cfg) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "排练记号生成失败：{}", err);
            return;
        }
    };
    assert_eq!(letter_marks.len(), 3);
    assert_eq!(letter_marks[0].label, "R-H");
    assert_eq!(letter_marks[1].label, "R-J");
    assert_eq!(letter_marks[2].label, "R-K");

    let wrap_label = match format_rehearsal_label(RehearsalMarkStyle::Letter, 27, 1, false, "") {
        Ok(l) => l,
        Err(err) => {
            assert!(false, "字母进位生成失败：{}", err);
            return;
        }
    };
    assert_eq!(wrap_label, "AA");

    let num_cfg = RehearsalMarkConfig {
        style: RehearsalMarkStyle::Number,
        skip_letter_i: false,
        prefix: String::new(),
        start_index: 1,
    };
    let num_marks = match generate_rehearsal_marks(16, &[12, 4], &num_cfg) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "数字排练记号生成失败：{}", err);
            return;
        }
    };
    assert_eq!(
        num_marks[0],
        RehearsalMark {
            measure: 4,
            label: String::from("1")
        }
    );
    assert_eq!(
        num_marks[1],
        RehearsalMark {
            measure: 12,
            label: String::from("2")
        }
    );

    let measure_cfg = RehearsalMarkConfig {
        style: RehearsalMarkStyle::MeasureNumber,
        ..RehearsalMarkConfig::default()
    };
    let measure_marks = match generate_rehearsal_marks(20, &[5, 13], &measure_cfg) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "小节号排练记号生成失败：{}", err);
            return;
        }
    };
    assert_eq!(measure_marks[0].label, "5");
    assert_eq!(measure_marks[1].label, "13");
}

#[test]
fn rehearsal_mark_and_anchor_validation_errors_are_chinese() {
    assert!(matches!(
        format_rehearsal_label(RehearsalMarkStyle::Number, 0, 1, false, ""),
        Err(ScoreNavigationError::InvalidRehearsalSequence { sequence_index: 0 })
    ));

    let mut spec = empty_spec(8);
    spec.rehearsal_marks.push(RehearsalMark {
        measure: 2,
        label: String::from("A"),
    });
    spec.rehearsal_marks.push(RehearsalMark {
        measure: 4,
        label: String::from("A"),
    });
    let dup_err = validate_spec(&spec);
    assert!(matches!(
        dup_err,
        Err(ScoreNavigationError::DuplicateRehearsalLabel { .. })
    ));
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("重复"));
    }

    let mut bad_edge = empty_spec(8);
    bad_edge.anchors.push(NavigationAnchor {
        kind: AnchorKind::Segno,
        measure: 2,
        edge: AnchorEdge::EndOfMeasure,
    });
    let edge_err = validate_spec(&bad_edge);
    assert!(matches!(
        edge_err,
        Err(ScoreNavigationError::InvalidAnchorEdge {
            kind: AnchorKind::Segno,
            ..
        })
    ));

    let mut dup_anchor = empty_spec(8);
    dup_anchor.anchors.push(NavigationAnchor {
        kind: AnchorKind::Fine,
        measure: 4,
        edge: AnchorEdge::EndOfMeasure,
    });
    dup_anchor.anchors.push(NavigationAnchor {
        kind: AnchorKind::Fine,
        measure: 6,
        edge: AnchorEdge::EndOfMeasure,
    });
    assert!(matches!(
        validate_spec(&dup_anchor),
        Err(ScoreNavigationError::DuplicateAnchor {
            kind: AnchorKind::Fine,
            first_measure: 4,
            second_measure: 6
        })
    ));

    let mut bad_coda_order = empty_spec(8);
    bad_coda_order.anchors.push(NavigationAnchor {
        kind: AnchorKind::ToCoda,
        measure: 6,
        edge: AnchorEdge::EndOfMeasure,
    });
    bad_coda_order.anchors.push(NavigationAnchor {
        kind: AnchorKind::Coda,
        measure: 5,
        edge: AnchorEdge::StartOfMeasure,
    });
    assert!(matches!(
        validate_spec(&bad_coda_order),
        Err(ScoreNavigationError::InvalidAnchorOrder { .. })
    ));
}

#[test]
fn simple_and_multi_pass_repeats_expand_deterministically() {
    let mut spec = empty_spec(6);
    spec.repeat_barlines.push(RepeatBarline {
        measure: 2,
        kind: RepeatBarlineKind::StartRepeat,
    });
    spec.repeat_barlines.push(RepeatBarline {
        measure: 4,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 3 },
    });

    let result_a = match expand_score_navigation(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "多遍反复展开失败：{}", err);
            return;
        }
    };
    let result_b = match expand_score_navigation(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "二次展开失败：{}", err);
            return;
        }
    };

    assert_eq!(
        result_a.mapping.linear_to_source,
        vec![1, 2, 3, 4, 2, 3, 4, 2, 3, 4, 5, 6]
    );
    assert_eq!(result_a.mapping.source_for_linear(4), Some(2));
    assert_eq!(result_a.mapping.linear_positions_for_source(3), &[2, 5, 8]);
    assert_eq!(result_a.mapping.play_count_for_source(2), 3);
    assert_eq!(result_a.mapping.play_count_for_source(1), 1);
    assert_eq!(result_a.fingerprint_fnv1a64, result_b.fingerprint_fnv1a64);
    assert!(result_a.diagnostics.skipped_measures.is_empty());
    assert_eq!(result_a.diagnostics.repeated_measures.get(&4), Some(&3));
    assert!(result_a.diagnostics.summary_zh.contains("FNV-1a 指纹"));
}

#[test]
fn volta_three_endings_routing_and_bidirectional_mapping() {
    let mut spec = empty_spec(7);
    spec.rehearsal_marks =
        match generate_rehearsal_marks(7, &[1, 3, 6], &RehearsalMarkConfig::default()) {
            Ok(m) => m,
            Err(err) => {
                assert!(false, "生成排练记号失败：{}", err);
                return;
            }
        };
    spec.repeat_barlines.push(RepeatBarline {
        measure: 1,
        kind: RepeatBarlineKind::StartRepeat,
    });
    spec.repeat_barlines.push(RepeatBarline {
        measure: 4,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 3 },
    });
    spec.volta_brackets.push(VoltaBracket {
        id: 1,
        start_measure: 3,
        end_measure: 4,
        pass_numbers: passes(&[1, 2]),
    });
    spec.volta_brackets.push(VoltaBracket {
        id: 2,
        start_measure: 5,
        end_measure: 6,
        pass_numbers: passes(&[3]),
    });

    let result = match expand_score_navigation(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "三遍跳房子展开失败：{}", err);
            return;
        }
    };

    assert_eq!(
        result.mapping.linear_to_source,
        vec![1, 2, 3, 4, 1, 2, 3, 4, 1, 2, 5, 6, 7]
    );
    assert_eq!(result.resolved_repeats.len(), 1);
    assert_eq!(result.resolved_repeats[0].volta_bracket_ids, vec![1, 2]);
    assert_eq!(result.expanded_measures[2].volta_bracket_id, Some(1));
    assert_eq!(result.expanded_measures[10].volta_bracket_id, Some(2));
    assert_eq!(
        result.expanded_measures[0].rehearsal_label.as_deref(),
        Some("A")
    );
    assert!(
        result
            .diagnostics
            .jump_events
            .iter()
            .any(|e| e.kind == JumpTraceKind::VoltaSkip)
    );
}

#[test]
fn volta_chained_three_distinct_endings() {
    let mut spec = empty_spec(6);
    spec.repeat_barlines.push(RepeatBarline {
        measure: 1,
        kind: RepeatBarlineKind::StartRepeat,
    });
    spec.repeat_barlines.push(RepeatBarline {
        measure: 3,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 2 },
    });
    spec.repeat_barlines.push(RepeatBarline {
        measure: 4,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 3 },
    });
    spec.volta_brackets.push(VoltaBracket {
        id: 10,
        start_measure: 3,
        end_measure: 3,
        pass_numbers: passes(&[1]),
    });
    spec.volta_brackets.push(VoltaBracket {
        id: 20,
        start_measure: 4,
        end_measure: 4,
        pass_numbers: passes(&[2]),
    });
    spec.volta_brackets.push(VoltaBracket {
        id: 30,
        start_measure: 5,
        end_measure: 5,
        pass_numbers: passes(&[3]),
    });

    let result = match expand_score_navigation(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "三独立跳房子展开失败：{}", err);
            return;
        }
    };
    assert_eq!(
        result.mapping.linear_to_source,
        vec![1, 2, 3, 1, 2, 4, 1, 2, 5, 6]
    );
}

#[test]
fn volta_topology_errors_detected() {
    let mut overlap = empty_spec(8);
    overlap.repeat_barlines.push(RepeatBarline {
        measure: 4,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 2 },
    });
    overlap.volta_brackets.push(VoltaBracket {
        id: 1,
        start_measure: 3,
        end_measure: 4,
        pass_numbers: passes(&[1]),
    });
    overlap.volta_brackets.push(VoltaBracket {
        id: 2,
        start_measure: 4,
        end_measure: 5,
        pass_numbers: passes(&[2]),
    });
    assert!(matches!(
        validate_spec(&overlap),
        Err(ScoreNavigationError::OverlappingVoltaBrackets {
            first_id: 1,
            second_id: 2
        })
    ));

    let mut non_contiguous = empty_spec(8);
    non_contiguous.repeat_barlines.push(RepeatBarline {
        measure: 4,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 2 },
    });
    non_contiguous.volta_brackets.push(VoltaBracket {
        id: 1,
        start_measure: 3,
        end_measure: 4,
        pass_numbers: passes(&[1]),
    });
    non_contiguous.volta_brackets.push(VoltaBracket {
        id: 2,
        start_measure: 6,
        end_measure: 7,
        pass_numbers: passes(&[2]),
    });
    assert!(matches!(
        validate_spec(&non_contiguous),
        Err(ScoreNavigationError::NonContiguousVoltaBrackets {
            first_id: 1,
            second_id: 2,
            gap_start: 5,
            gap_end: 5
        })
    ));

    let mut incomplete = empty_spec(8);
    incomplete.repeat_barlines.push(RepeatBarline {
        measure: 4,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 3 },
    });
    incomplete.volta_brackets.push(VoltaBracket {
        id: 1,
        start_measure: 3,
        end_measure: 4,
        pass_numbers: passes(&[1]),
    });
    incomplete.volta_brackets.push(VoltaBracket {
        id: 2,
        start_measure: 5,
        end_measure: 6,
        pass_numbers: passes(&[3]),
    });
    assert!(matches!(
        validate_spec(&incomplete),
        Err(ScoreNavigationError::IncompleteVoltaPassCoverage { max_pass: 3, .. })
    ));

    let mut dup_pass = empty_spec(8);
    dup_pass.repeat_barlines.push(RepeatBarline {
        measure: 4,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 3 },
    });
    dup_pass.volta_brackets.push(VoltaBracket {
        id: 1,
        start_measure: 3,
        end_measure: 4,
        pass_numbers: passes(&[1, 2]),
    });
    dup_pass.volta_brackets.push(VoltaBracket {
        id: 2,
        start_measure: 5,
        end_measure: 6,
        pass_numbers: passes(&[2, 3]),
    });
    assert!(matches!(
        validate_spec(&dup_pass),
        Err(ScoreNavigationError::DuplicateVoltaPass {
            pass: 2,
            first_id: 1,
            second_id: 2
        })
    ));
}

#[test]
fn ds_al_coda_expansion_tracks_skipped_measures_and_phases() {
    let mut spec = empty_spec(10);
    spec.anchors.push(NavigationAnchor {
        kind: AnchorKind::Segno,
        measure: 2,
        edge: AnchorEdge::StartOfMeasure,
    });
    spec.anchors.push(NavigationAnchor {
        kind: AnchorKind::ToCoda,
        measure: 5,
        edge: AnchorEdge::EndOfMeasure,
    });
    spec.anchors.push(NavigationAnchor {
        kind: AnchorKind::Coda,
        measure: 9,
        edge: AnchorEdge::StartOfMeasure,
    });
    spec.jumps.push(JumpInstruction {
        measure: 7,
        kind: JumpKind::DalSegnoAlCoda,
        repeat_policy: RepeatPolicyAfterJump::SkipRepeats,
        allow_retrigger: false,
    });

    let result = match expand_score_navigation(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "D.S. al Coda 展开失败：{}", err);
            return;
        }
    };

    assert_eq!(
        result.mapping.linear_to_source,
        vec![1, 2, 3, 4, 5, 6, 7, 2, 3, 4, 5, 9, 10]
    );
    assert_eq!(result.diagnostics.skipped_measures, vec![8]);
    assert_eq!(result.expanded_measures[0].phase, PlaybackPhase::Initial);
    assert_eq!(result.expanded_measures[7].phase, PlaybackPhase::PostJump);
    assert_eq!(result.expanded_measures[11].phase, PlaybackPhase::InCoda);
    assert!(
        result
            .diagnostics
            .jump_events
            .iter()
            .any(|e| e.kind == JumpTraceKind::ToCodaJump)
    );
}

#[test]
fn dc_al_fine_with_senza_ripetizione_records_rejected_repeat() {
    let mut spec = empty_spec(6);
    spec.repeat_barlines.push(RepeatBarline {
        measure: 2,
        kind: RepeatBarlineKind::StartRepeat,
    });
    spec.repeat_barlines.push(RepeatBarline {
        measure: 3,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 2 },
    });
    spec.anchors.push(NavigationAnchor {
        kind: AnchorKind::Fine,
        measure: 4,
        edge: AnchorEdge::EndOfMeasure,
    });
    spec.jumps.push(JumpInstruction {
        measure: 6,
        kind: JumpKind::DaCapoAlFine,
        repeat_policy: RepeatPolicyAfterJump::SkipRepeats,
        allow_retrigger: false,
    });

    let result = match expand_score_navigation(&spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "D.C. al Fine 展开失败：{}", err);
            return;
        }
    };

    assert_eq!(
        result.mapping.linear_to_source,
        vec![1, 2, 3, 2, 3, 4, 5, 6, 1, 2, 3, 4]
    );
    assert_eq!(result.diagnostics.rejected_jumps.len(), 1);
    assert!(
        result.diagnostics.rejected_jumps[0]
            .reason_zh
            .contains("不再反复")
    );
    assert!(
        result
            .diagnostics
            .jump_events
            .iter()
            .any(|e| e.kind == JumpTraceKind::FineStop)
    );
}

#[test]
fn plain_da_capo_ignores_retrigger_and_loop_guard_protects_infinite_jump() {
    let mut safe_spec = empty_spec(6);
    safe_spec.jumps.push(JumpInstruction {
        measure: 4,
        kind: JumpKind::DaCapo,
        repeat_policy: RepeatPolicyAfterJump::HonorRepeats,
        allow_retrigger: false,
    });
    let safe_result = match expand_score_navigation(&safe_spec) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "普通 D.C. 展开失败：{}", err);
            return;
        }
    };
    assert_eq!(
        safe_result.mapping.linear_to_source,
        vec![1, 2, 3, 4, 1, 2, 3, 4, 5, 6]
    );
    assert_eq!(safe_result.diagnostics.rejected_jumps.len(), 1);
    assert!(
        safe_result.diagnostics.rejected_jumps[0]
            .reason_zh
            .contains("防止死循环")
    );

    let mut loop_steps_spec = empty_spec(4);
    loop_steps_spec.jumps.push(JumpInstruction {
        measure: 4,
        kind: JumpKind::DaCapo,
        repeat_policy: RepeatPolicyAfterJump::HonorRepeats,
        allow_retrigger: true,
    });
    loop_steps_spec.limits = ExpansionLimits {
        max_steps: 10,
        max_expanded_measures: 100,
    };
    let steps_err = expand_score_navigation(&loop_steps_spec);
    assert!(matches!(
        steps_err,
        Err(ScoreNavigationError::MaxStepsExceeded { max_steps: 10, .. })
    ));

    let mut loop_measures_spec = empty_spec(4);
    loop_measures_spec.jumps.push(JumpInstruction {
        measure: 4,
        kind: JumpKind::DaCapo,
        repeat_policy: RepeatPolicyAfterJump::HonorRepeats,
        allow_retrigger: true,
    });
    loop_measures_spec.limits = ExpansionLimits {
        max_steps: 100,
        max_expanded_measures: 7,
    };
    let measures_err = expand_score_navigation(&loop_measures_spec);
    assert!(matches!(
        measures_err,
        Err(ScoreNavigationError::MaxExpandedMeasuresExceeded {
            max_expanded_measures: 7,
            ..
        })
    ));
}

#[test]
fn fingerprint_changes_on_any_structural_modification() {
    let base = empty_spec(4);
    let mut with_repeat = empty_spec(4);
    with_repeat.repeat_barlines.push(RepeatBarline {
        measure: 2,
        kind: RepeatBarlineKind::EndRepeat { repeat_count: 2 },
    });

    let res_base = match expand_score_navigation(&base) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "基线展开失败：{}", err);
            return;
        }
    };
    let res_repeat = match expand_score_navigation(&with_repeat) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "反复展开失败：{}", err);
            return;
        }
    };
    assert_ne!(res_base.fingerprint_fnv1a64, res_repeat.fingerprint_fnv1a64);
    assert_eq!(
        res_base.fingerprint_fnv1a64,
        res_base.diagnostics.fingerprint_fnv1a64
    );
}
