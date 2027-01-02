use super::*;

fn set_of(items: &[u32]) -> BTreeSet<u32> {
    items.iter().copied().collect()
}

#[test]
fn linear_score_without_repeats_expands_sequentially() {
    let spec = ScoreRepeatLayoutSpec::new(4).ok();
    assert!(spec.is_some());
    if let Some(spec) = spec {
        let expanded = spec.expand_playback_sequence();
        assert!(expanded.is_ok());
        if let Ok(seq) = expanded {
            assert_eq!(seq.measure_order(), vec![1, 2, 3, 4]);
            assert_eq!(seq.total_playback_measures(), 4);
            assert!(!seq.jumped_to_coda);
            assert!(!seq.stopped_at_fine);
            assert_eq!(seq.jump_applied, None);
            assert!(
                seq.steps
                    .iter()
                    .all(|s| s.role == PlaybackSegmentRole::Linear)
            );
        }
    }
}

#[test]
fn simple_repeat_barlines_play_twice() {
    let mut spec = match ScoreRepeatLayoutSpec::new(6) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 2,
        kind: RepeatBarlineKind::Start,
    });
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 4,
        kind: RepeatBarlineKind::End { passes: 2 },
    });

    let seq = match spec.expand_playback_sequence() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(seq.measure_order(), vec![1, 2, 3, 4, 2, 3, 4, 5, 6]);
    assert_eq!(seq.measure_visit_counts.get(&3), Some(&2));
    assert_eq!(seq.first_step_for_measure(2), Some(1));
    assert_eq!(seq.last_step_for_measure(2), Some(4));
    assert_eq!(seq.steps_for_measure(2).len(), 2);
}

#[test]
fn implicit_repeat_start_repeats_from_measure_one() {
    let mut spec = match ScoreRepeatLayoutSpec::new(4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 2,
        kind: RepeatBarlineKind::End { passes: 2 },
    });

    let seq = match spec.expand_playback_sequence() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(seq.measure_order(), vec![1, 2, 1, 2, 3, 4]);
}

#[test]
fn volta_first_and_second_endings_expand_correctly() {
    let mut spec = match ScoreRepeatLayoutSpec::new(8) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 1,
        kind: RepeatBarlineKind::Start,
    });
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 4,
        kind: RepeatBarlineKind::End { passes: 2 },
    });
    if let Ok(v1) = VoltaBracketSpec::new(3, 4, set_of(&[1]), true) {
        spec.volta_brackets.push(v1);
    }
    if let Ok(v2) = VoltaBracketSpec::new(5, 6, set_of(&[2]), false) {
        spec.volta_brackets.push(v2);
    }

    let seq = match spec.expand_playback_sequence() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(seq.measure_order(), vec![1, 2, 3, 4, 1, 2, 5, 6, 7, 8]);
    assert_eq!(seq.steps[2].active_volta.as_deref(), Some("1."));
    assert_eq!(seq.steps[6].active_volta.as_deref(), Some("2."));
    assert_eq!(seq.measure_visit_counts.get(&3), Some(&1));
    assert_eq!(seq.measure_visit_counts.get(&5), Some(&1));

    let spans = match spec.resolve_volta_spans() {
        Ok(sp) => sp,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(spans.len(), 2);
    assert!(spans[0].hook_right);
    assert!(!spans[1].hook_right);
}

#[test]
fn three_pass_volta_with_combined_first_second_ending() {
    let mut spec = match ScoreRepeatLayoutSpec::new(6) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 1,
        kind: RepeatBarlineKind::Start,
    });
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 3,
        kind: RepeatBarlineKind::End { passes: 3 },
    });
    if let Ok(v12) = VoltaBracketSpec::new(2, 3, set_of(&[1, 2]), true) {
        assert_eq!(v12.label, "1. 2.");
        spec.volta_brackets.push(v12);
    }
    if let Ok(v3) = VoltaBracketSpec::new(4, 5, set_of(&[3]), false) {
        spec.volta_brackets.push(v3);
    }

    let seq = match spec.expand_playback_sequence() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(seq.measure_order(), vec![1, 2, 3, 1, 2, 3, 1, 4, 5, 6]);
}

#[test]
fn dc_al_fine_stops_at_fine_on_return() {
    let mut spec = match ScoreRepeatLayoutSpec::new(6) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    spec.markers.push(NavigationMarkerSpec {
        measure: 4,
        kind: NavigationMarkerKind::Fine,
    });
    spec.jump = Some(NavigationJumpSpec {
        trigger_measure: 6,
        kind: NavigationJumpKind::DcAlFine,
        honor_repeats_on_return: false,
    });

    let seq = match spec.expand_playback_sequence() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(seq.measure_order(), vec![1, 2, 3, 4, 5, 6, 1, 2, 3, 4]);
    assert!(seq.stopped_at_fine);
    assert!(!seq.jumped_to_coda);
    assert_eq!(seq.jump_applied, Some(NavigationJumpKind::DcAlFine));
    assert_eq!(seq.steps[6].role, PlaybackSegmentRole::ReturnPass);
}

#[test]
fn ds_al_coda_skips_repeats_on_return_and_jumps_to_coda() {
    let mut spec = match ScoreRepeatLayoutSpec::new(10) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 2,
        kind: RepeatBarlineKind::Start,
    });
    spec.repeat_barlines.push(RepeatBarlineSpec {
        measure: 4,
        kind: RepeatBarlineKind::End { passes: 2 },
    });
    spec.markers.push(NavigationMarkerSpec {
        measure: 2,
        kind: NavigationMarkerKind::Segno,
    });
    spec.markers.push(NavigationMarkerSpec {
        measure: 5,
        kind: NavigationMarkerKind::ToCoda,
    });
    spec.markers.push(NavigationMarkerSpec {
        measure: 9,
        kind: NavigationMarkerKind::Coda,
    });
    spec.jump = Some(NavigationJumpSpec {
        trigger_measure: 8,
        kind: NavigationJumpKind::DsAlCoda,
        honor_repeats_on_return: false,
    });

    let seq = match spec.expand_playback_sequence() {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(
        seq.measure_order(),
        vec![1, 2, 3, 4, 2, 3, 4, 5, 6, 7, 8, 2, 3, 4, 5, 9, 10]
    );
    assert!(seq.jumped_to_coda);
    assert!(!seq.stopped_at_fine);
    assert_eq!(seq.jump_applied, Some(NavigationJumpKind::DsAlCoda));
    assert_eq!(seq.steps[15].role, PlaybackSegmentRole::CodaSection);
    assert_eq!(seq.steps[16].role, PlaybackSegmentRole::CodaSection);
}

#[test]
fn validation_rejects_invalid_specs_with_chinese_messages() {
    let empty_err = ScoreRepeatLayoutSpec::new(0);
    assert_eq!(empty_err, Err(ScoreRepeatSpecError::EmptyMeasureCount));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("小节总数"));
    }

    let mut overlapping = match ScoreRepeatLayoutSpec::new(8) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    if let Ok(v1) = VoltaBracketSpec::new(2, 4, set_of(&[1]), true) {
        overlapping.volta_brackets.push(v1);
    }
    if let Ok(v2) = VoltaBracketSpec::new(4, 6, set_of(&[2]), true) {
        overlapping.volta_brackets.push(v2);
    }
    assert!(matches!(
        overlapping.validate(),
        Err(ScoreRepeatSpecError::OverlappingVoltaBracket {
            first_end: 4,
            second_start: 4
        })
    ));

    let mut missing_segno = match ScoreRepeatLayoutSpec::new(6) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    missing_segno.markers.push(NavigationMarkerSpec {
        measure: 3,
        kind: NavigationMarkerKind::ToCoda,
    });
    missing_segno.markers.push(NavigationMarkerSpec {
        measure: 6,
        kind: NavigationMarkerKind::Coda,
    });
    missing_segno.jump = Some(NavigationJumpSpec {
        trigger_measure: 5,
        kind: NavigationJumpKind::DsAlCoda,
        honor_repeats_on_return: false,
    });
    assert_eq!(
        missing_segno.validate(),
        Err(ScoreRepeatSpecError::MissingSegnoMarker)
    );

    let mut capped = match ScoreRepeatLayoutSpec::new(4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    capped.max_expanded_measures = 3;
    assert_eq!(
        capped.expand_playback_sequence(),
        Err(ScoreRepeatSpecError::ExpansionLimitExceeded { max_steps: 3 })
    );
}

#[test]
fn duplicate_marker_and_zero_repeat_count_are_rejected() {
    let mut dup = match ScoreRepeatLayoutSpec::new(6) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    dup.markers.push(NavigationMarkerSpec {
        measure: 2,
        kind: NavigationMarkerKind::Segno,
    });
    dup.markers.push(NavigationMarkerSpec {
        measure: 4,
        kind: NavigationMarkerKind::Segno,
    });
    assert!(matches!(
        dup.validate(),
        Err(ScoreRepeatSpecError::DuplicateMarker { measure: 4, .. })
    ));

    let mut zero_pass = match ScoreRepeatLayoutSpec::new(4) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    zero_pass.repeat_barlines.push(RepeatBarlineSpec {
        measure: 3,
        kind: RepeatBarlineKind::End { passes: 1 },
    });
    assert_eq!(
        zero_pass.validate(),
        Err(ScoreRepeatSpecError::ZeroRepeatPassCount { measure: 3 })
    );
}
