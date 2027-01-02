use super::{
    ExpansionPolicy, JumpDirectiveKind, NavigationMarkers, PlaybackJumpSpecError, PlaybackPhase,
    RawRepeatBarline, RepeatBarline, RepeatBarlineSide, ScoreJumpSpec, VoltaBracket,
    pair_repeat_barlines,
};

#[test]
fn pairs_explicit_and_implicit_repeat_barlines() {
    let implicit_marks = vec![RawRepeatBarline {
        measure: 4,
        side: RepeatBarlineSide::End { play_count: 2 },
    }];
    let paired = pair_repeat_barlines(8, &implicit_marks, true);
    assert_eq!(
        paired,
        Ok(vec![RepeatBarline {
            start_measure: 1,
            end_measure: 4,
            play_count: 2,
        }])
    );

    let strict_err = pair_repeat_barlines(8, &implicit_marks, false);
    assert_eq!(
        strict_err,
        Err(PlaybackJumpSpecError::UnmatchedRepeatEnd { measure: 4 })
    );

    let multi_marks = vec![
        RawRepeatBarline {
            measure: 2,
            side: RepeatBarlineSide::Start,
        },
        RawRepeatBarline {
            measure: 5,
            side: RepeatBarlineSide::End { play_count: 3 },
        },
        RawRepeatBarline {
            measure: 6,
            side: RepeatBarlineSide::Start,
        },
        RawRepeatBarline {
            measure: 8,
            side: RepeatBarlineSide::End { play_count: 2 },
        },
    ];
    let paired_multi = pair_repeat_barlines(8, &multi_marks, true);
    assert_eq!(
        paired_multi,
        Ok(vec![
            RepeatBarline {
                start_measure: 2,
                end_measure: 5,
                play_count: 3,
            },
            RepeatBarline {
                start_measure: 6,
                end_measure: 8,
                play_count: 2,
            },
        ])
    );
}

#[test]
fn expands_three_pass_volta_brackets_correctly() {
    let spec = ScoreJumpSpec {
        total_measures: 6,
        repeat_sections: vec![RepeatBarline {
            start_measure: 1,
            end_measure: 5,
            play_count: 3,
        }],
        volta_brackets: vec![
            VoltaBracket::from_pass_slice(3, 3, &[1, 2]),
            VoltaBracket::from_pass_slice(4, 5, &[3]),
        ],
        markers: NavigationMarkers::default(),
        policy: ExpansionPolicy::default(),
    };

    let report = match spec.expand() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let seq: Vec<usize> = report.steps.iter().map(|s| s.measure).collect();
    assert_eq!(seq, vec![1, 2, 3, 1, 2, 3, 1, 2, 4, 5, 6]);
    assert_eq!(report.repeat_jump_count, 2);
    assert_eq!(report.steps[2].volta_pass, Some(1));
    assert_eq!(report.steps[5].volta_pass, Some(2));
    assert_eq!(report.steps[8].volta_pass, Some(3));
    assert_eq!(report.steps[8].phase, PlaybackPhase::RepeatPass(3));
}

#[test]
fn dc_al_fine_ignores_internal_repeats_by_default() {
    let spec = ScoreJumpSpec {
        total_measures: 6,
        repeat_sections: vec![RepeatBarline {
            start_measure: 1,
            end_measure: 2,
            play_count: 2,
        }],
        volta_brackets: Vec::new(),
        markers: NavigationMarkers {
            segno_measure: None,
            fine_measure: Some(4),
            to_coda_measure: None,
            coda_measure: None,
            jump_measure: Some(6),
            jump_kind: Some(JumpDirectiveKind::DaCapoAlFine),
        },
        policy: ExpansionPolicy::default(),
    };

    let report = match spec.expand() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let seq: Vec<usize> = report.steps.iter().map(|s| s.measure).collect();
    assert_eq!(seq, vec![1, 2, 1, 2, 3, 4, 5, 6, 1, 2, 3, 4]);
    assert!(report.stopped_at_fine);
    assert_eq!(report.triggered_jump, Some(JumpDirectiveKind::DaCapoAlFine));
    assert_eq!(report.repeat_jump_count, 1);
    assert_eq!(report.ignored_repeat_after_jump_count, 1);
}

#[test]
fn ds_al_coda_respects_repeat_override_and_triggers_coda() {
    let mut policy = ExpansionPolicy::default();
    policy.ignore_repeats_after_jump = false;

    let spec = ScoreJumpSpec {
        total_measures: 8,
        repeat_sections: vec![RepeatBarline {
            start_measure: 2,
            end_measure: 3,
            play_count: 2,
        }],
        volta_brackets: Vec::new(),
        markers: NavigationMarkers {
            segno_measure: Some(2),
            fine_measure: None,
            to_coda_measure: Some(4),
            coda_measure: Some(7),
            jump_measure: Some(6),
            jump_kind: Some(JumpDirectiveKind::DalSegnoAlCoda),
        },
        policy,
    };

    let report = match spec.expand() {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    let seq: Vec<usize> = report.steps.iter().map(|s| s.measure).collect();
    assert_eq!(seq, vec![1, 2, 3, 2, 3, 4, 5, 6, 2, 3, 2, 3, 4, 7, 8]);
    assert!(report.triggered_to_coda);
    assert_eq!(
        report.triggered_jump,
        Some(JumpDirectiveKind::DalSegnoAlCoda)
    );
    assert_eq!(report.repeat_jump_count, 2);
    assert_eq!(report.ignored_repeat_after_jump_count, 0);
}

#[test]
fn ds_al_coda_default_ignores_repeats_and_jumps_to_coda() {
    let spec = ScoreJumpSpec {
        total_measures: 8,
        repeat_sections: vec![RepeatBarline {
            start_measure: 2,
            end_measure: 3,
            play_count: 2,
        }],
        volta_brackets: Vec::new(),
        markers: NavigationMarkers {
            segno_measure: Some(2),
            fine_measure: None,
            to_coda_measure: Some(4),
            coda_measure: Some(7),
            jump_measure: Some(6),
            jump_kind: Some(JumpDirectiveKind::DalSegnoAlCoda),
        },
        policy: ExpansionPolicy::default(),
    };

    let seq = spec.expanded_measure_sequence();
    assert_eq!(seq, Ok(vec![1, 2, 3, 2, 3, 4, 5, 6, 2, 3, 4, 7, 8]));
}

#[test]
fn rejects_overlapping_volta_passes_and_missing_targets() {
    let bad_volta = ScoreJumpSpec {
        total_measures: 6,
        repeat_sections: vec![RepeatBarline {
            start_measure: 1,
            end_measure: 5,
            play_count: 2,
        }],
        volta_brackets: vec![
            VoltaBracket::from_pass_slice(3, 4, &[1, 2]),
            VoltaBracket::from_pass_slice(5, 5, &[2]),
        ],
        markers: NavigationMarkers::default(),
        policy: ExpansionPolicy::default(),
    };
    assert_eq!(
        bad_volta.validate(),
        Err(PlaybackJumpSpecError::VoltaPassOverlap {
            pass: 2,
            first_start: 3,
            second_start: 5,
        })
    );

    let missing_coda = ScoreJumpSpec {
        total_measures: 5,
        repeat_sections: Vec::new(),
        volta_brackets: Vec::new(),
        markers: NavigationMarkers {
            segno_measure: Some(1),
            fine_measure: None,
            to_coda_measure: Some(3),
            coda_measure: None,
            jump_measure: Some(5),
            jump_kind: Some(JumpDirectiveKind::DalSegnoAlCoda),
        },
        policy: ExpansionPolicy::default(),
    };
    assert_eq!(
        missing_coda.validate(),
        Err(PlaybackJumpSpecError::ToCodaWithoutCoda { to_coda_measure: 3 })
    );
}

#[test]
fn max_expanded_measures_guardrail_prevents_runaway_expansion() {
    let spec = ScoreJumpSpec {
        total_measures: 4,
        repeat_sections: vec![RepeatBarline {
            start_measure: 1,
            end_measure: 4,
            play_count: 5,
        }],
        volta_brackets: Vec::new(),
        markers: NavigationMarkers::default(),
        policy: ExpansionPolicy {
            ignore_repeats_after_jump: true,
            max_expanded_measures: 10,
            implicit_start_at_first_measure: true,
        },
    };
    assert_eq!(
        spec.expand(),
        Err(PlaybackJumpSpecError::MaxExpandedMeasuresExceeded {
            limit: 10,
            produced: 11,
        })
    );
}
