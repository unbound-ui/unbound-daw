use super::{
    ExpansionLimits, JumpDirective, JumpDirectiveKind, RepeatJumpSpecError, RepeatSpan,
    ScoreNavigationSpec, VoltaBracket, compute_order_fingerprint, expand_playback_order,
    validate_navigation_spec, verify_expanded_order,
};
use std::collections::BTreeSet;

fn passes_from(items: &[u32]) -> BTreeSet<u32> {
    let mut set = BTreeSet::new();
    for item in items {
        set.insert(*item);
    }
    set
}

#[test]
fn simple_repeat_barline_expands_twice() {
    let spec = ScoreNavigationSpec {
        measure_count: 6,
        repeat_spans: vec![RepeatSpan {
            id: 1,
            start_measure: 2,
            end_measure: 4,
            total_passes: 2,
        }],
        ..ScoreNavigationSpec::default()
    };

    let report = match expand_playback_order(&spec, &ExpansionLimits::default()) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.expanded_measures, vec![1, 2, 3, 4, 2, 3, 4, 5, 6]);
    assert_eq!(report.total_jumps, 1);
    assert_eq!(
        report.fingerprint,
        compute_order_fingerprint(&[1, 2, 3, 4, 2, 3, 4, 5, 6])
    );
}

#[test]
fn volta_first_and_second_endings_expand_in_order() {
    let spec = ScoreNavigationSpec {
        measure_count: 6,
        repeat_spans: vec![RepeatSpan {
            id: 1,
            start_measure: 1,
            end_measure: 4,
            total_passes: 2,
        }],
        volta_brackets: vec![
            VoltaBracket {
                start_measure: 3,
                end_measure: 4,
                passes: passes_from(&[1]),
                repeat_span_id: Some(1),
            },
            VoltaBracket {
                start_measure: 5,
                end_measure: 5,
                passes: passes_from(&[2]),
                repeat_span_id: None,
            },
        ],
        ..ScoreNavigationSpec::default()
    };

    let report = match expand_playback_order(&spec, &ExpansionLimits::default()) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.expanded_measures, vec![1, 2, 3, 4, 1, 2, 5, 6]);
    assert_eq!(report.steps[2].volta_pass, Some(1));
    assert_eq!(report.steps[6].volta_pass, Some(2));
}

#[test]
fn ds_al_coda_jumps_from_segno_to_coda() {
    let spec = ScoreNavigationSpec {
        measure_count: 8,
        repeat_spans: Vec::new(),
        volta_brackets: Vec::new(),
        segno_measure: Some(2),
        fine_measure: None,
        to_coda_measure: Some(4),
        coda_measure: Some(7),
        jump_directives: vec![JumpDirective {
            measure: 6,
            kind: JumpDirectiveKind::DalSegnoAlCoda,
            respect_inner_repeats_on_return: false,
        }],
    };

    let report = match verify_expanded_order(
        &spec,
        &[1, 2, 3, 4, 5, 6, 2, 3, 4, 7, 8],
        &ExpansionLimits::default(),
    ) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.jump_events.len(), 2);
    assert_eq!(report.jump_events[0].from_measure, 6);
    assert_eq!(report.jump_events[0].to_measure, 2);
    assert_eq!(report.jump_events[1].from_measure, 4);
    assert_eq!(report.jump_events[1].to_measure, 7);
}

#[test]
fn dc_al_fine_stops_at_fine_measure() {
    let spec = ScoreNavigationSpec {
        measure_count: 6,
        repeat_spans: vec![RepeatSpan {
            id: 1,
            start_measure: 1,
            end_measure: 2,
            total_passes: 2,
        }],
        volta_brackets: Vec::new(),
        segno_measure: None,
        fine_measure: Some(3),
        to_coda_measure: None,
        coda_measure: None,
        jump_directives: vec![JumpDirective {
            measure: 6,
            kind: JumpDirectiveKind::DaCapoAlFine,
            respect_inner_repeats_on_return: false,
        }],
    };

    let report = match expand_playback_order(&spec, &ExpansionLimits::default()) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(
        report.expanded_measures,
        vec![1, 2, 1, 2, 3, 4, 5, 6, 1, 2, 3]
    );
}

#[test]
fn dc_al_fine_respecting_inner_repeats_replays_repeat_on_return() {
    let spec = ScoreNavigationSpec {
        measure_count: 5,
        repeat_spans: vec![RepeatSpan {
            id: 1,
            start_measure: 1,
            end_measure: 2,
            total_passes: 2,
        }],
        volta_brackets: Vec::new(),
        segno_measure: None,
        fine_measure: Some(3),
        to_coda_measure: None,
        coda_measure: None,
        jump_directives: vec![JumpDirective {
            measure: 5,
            kind: JumpDirectiveKind::DaCapoAlFine,
            respect_inner_repeats_on_return: true,
        }],
    };

    let report = match expand_playback_order(&spec, &ExpansionLimits::default()) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(
        report.expanded_measures,
        vec![1, 2, 1, 2, 3, 4, 5, 1, 2, 1, 2, 3]
    );
}

#[test]
fn validation_rejects_missing_and_misordered_markers() {
    let empty_spec = ScoreNavigationSpec::default();
    assert_eq!(
        validate_navigation_spec(&empty_spec),
        Err(RepeatJumpSpecError::EmptyScore)
    );

    let missing_segno = ScoreNavigationSpec {
        measure_count: 4,
        jump_directives: vec![JumpDirective {
            measure: 4,
            kind: JumpDirectiveKind::DalSegno,
            respect_inner_repeats_on_return: false,
        }],
        ..ScoreNavigationSpec::default()
    };
    let err = validate_navigation_spec(&missing_segno);
    assert!(matches!(
        err,
        Err(RepeatJumpSpecError::MissingTargetMarker { .. })
    ));

    let bad_coda = ScoreNavigationSpec {
        measure_count: 6,
        segno_measure: Some(1),
        to_coda_measure: Some(5),
        coda_measure: Some(4),
        jump_directives: vec![JumpDirective {
            measure: 6,
            kind: JumpDirectiveKind::DalSegnoAlCoda,
            respect_inner_repeats_on_return: false,
        }],
        ..ScoreNavigationSpec::default()
    };
    assert_eq!(
        validate_navigation_spec(&bad_coda),
        Err(RepeatJumpSpecError::InvalidCodaPosition {
            to_coda_measure: 5,
            coda_measure: 4,
        })
    );
}

#[test]
fn validation_rejects_overlapping_and_duplicate_voltas() {
    let overlap_spec = ScoreNavigationSpec {
        measure_count: 6,
        volta_brackets: vec![
            VoltaBracket {
                start_measure: 2,
                end_measure: 4,
                passes: passes_from(&[1]),
                repeat_span_id: None,
            },
            VoltaBracket {
                start_measure: 4,
                end_measure: 5,
                passes: passes_from(&[2]),
                repeat_span_id: None,
            },
        ],
        ..ScoreNavigationSpec::default()
    };
    assert_eq!(
        validate_navigation_spec(&overlap_spec),
        Err(RepeatJumpSpecError::OverlappingVoltaBrackets {
            first_start: 2,
            second_start: 4,
        })
    );

    let dup_pass_spec = ScoreNavigationSpec {
        measure_count: 6,
        repeat_spans: vec![RepeatSpan {
            id: 7,
            start_measure: 1,
            end_measure: 6,
            total_passes: 2,
        }],
        volta_brackets: vec![
            VoltaBracket {
                start_measure: 2,
                end_measure: 3,
                passes: passes_from(&[1]),
                repeat_span_id: Some(7),
            },
            VoltaBracket {
                start_measure: 4,
                end_measure: 5,
                passes: passes_from(&[1]),
                repeat_span_id: Some(7),
            },
        ],
        ..ScoreNavigationSpec::default()
    };
    assert_eq!(
        validate_navigation_spec(&dup_pass_spec),
        Err(RepeatJumpSpecError::DuplicateVoltaPassNumber {
            repeat_id: 7,
            pass: 1,
        })
    );
}

#[test]
fn verify_expanded_order_reports_chinese_mismatch_and_limits() {
    let spec = ScoreNavigationSpec {
        measure_count: 4,
        repeat_spans: vec![RepeatSpan {
            id: 1,
            start_measure: 1,
            end_measure: 3,
            total_passes: 2,
        }],
        ..ScoreNavigationSpec::default()
    };

    let mismatch =
        verify_expanded_order(&spec, &[1, 2, 3, 1, 2, 4, 4], &ExpansionLimits::default());
    match mismatch {
        Ok(_) => assert!(false),
        Err(err) => assert!(err.to_string().contains("第 6 步小节不一致")),
    }

    let tight_limits = ExpansionLimits {
        max_expanded_measures: 3,
        max_jump_steps: 10,
    };
    assert_eq!(
        expand_playback_order(&spec, &tight_limits),
        Err(RepeatJumpSpecError::MaxExpandedMeasuresExceeded { limit: 3 })
    );
}
