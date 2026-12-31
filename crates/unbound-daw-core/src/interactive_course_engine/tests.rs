use std::collections::{BTreeMap, BTreeSet};

use super::{
    CourseDifficulty, CourseError, CoursePack, CourseProgressState, CourseSnapshot, CourseStep,
    INTERACTIVE_COURSE_EXT_KEY, StepAssertion, apply_progress, decode_course_progress,
    encode_course_progress, evaluate_assertion, evaluate_course, evaluate_step, record_hint_used,
    reset_course_progress, validate_course_pack,
};

fn build_sample_snapshot() -> CourseSnapshot {
    let mut bus_gains = BTreeMap::new();
    bus_gains.insert("master".to_string(), -600);
    bus_gains.insert("drums".to_string(), -3000);

    let mut plugins = BTreeMap::new();
    let mut vocal_set = BTreeSet::new();
    vocal_set.insert("eq_pro".to_string());
    vocal_set.insert("comp_clean".to_string());
    plugins.insert("vocal_lead".to_string(), vocal_set);

    let mut flags = BTreeSet::new();
    flags.insert("metronome_on".to_string());

    let mut params = BTreeMap::new();
    params.insert("master.limiter.ceiling".to_string(), -100);

    CourseSnapshot {
        track_count: 8,
        bpm: 120,
        sample_rate_hz: 48_000,
        bus_gains_db_milli: bus_gains,
        inserted_plugins: plugins,
        flags,
        params_milli: params,
    }
}

fn build_sample_pack() -> CoursePack {
    CoursePack {
        course_id: "mix_basics_01".to_string(),
        title: "人声混音入门课程".to_string(),
        difficulty: CourseDifficulty::Beginner,
        estimated_minutes: 15,
        linked_template_id: Some("tpl_vocal_chain".to_string()),
        pass_threshold_bps: 7_500,
        steps: vec![
            CourseStep {
                step_id: "s1".to_string(),
                title: "基础工程配置".to_string(),
                instruction: "设置音轨数与速度".to_string(),
                hint: "将工程速度设为 118 至 124 拍每分钟".to_string(),
                assertions: vec![
                    StepAssertion::TrackCountAtLeast { min_tracks: 4 },
                    StepAssertion::TempoWithin {
                        min_bpm: 118,
                        max_bpm: 124,
                    },
                    StepAssertion::SampleRateEquals {
                        expected_hz: 48_000,
                    },
                ],
                points: 40,
            },
            CourseStep {
                step_id: "s2".to_string(),
                title: "挂载效果链".to_string(),
                instruction: "在主唱轨挂载均衡器与压缩器".to_string(),
                hint: "确认插件编号为 eq_pro".to_string(),
                assertions: vec![
                    StepAssertion::PluginInserted {
                        track_id: "vocal_lead".to_string(),
                        plugin_id: "eq_pro".to_string(),
                    },
                    StepAssertion::BusGainWithinDb {
                        bus_id: "master".to_string(),
                        min_db_milli: -1_200,
                        max_db_milli: 0,
                    },
                ],
                points: 40,
            },
            CourseStep {
                step_id: "s3".to_string(),
                title: "响度限制收尾".to_string(),
                instruction: "开启节拍器并设置限制器上限".to_string(),
                hint: "将上限调至 -500 至 0 毫分贝".to_string(),
                assertions: vec![
                    StepAssertion::FlagEnabled {
                        key: "metronome_on".to_string(),
                    },
                    StepAssertion::ParameterWithin {
                        target: "master.limiter.ceiling".to_string(),
                        min_milli: -500,
                        max_milli: 0,
                    },
                ],
                points: 20,
            },
        ],
    }
}

#[test]
fn ext_key_matches_specification() {
    assert_eq!(INTERACTIVE_COURSE_EXT_KEY, "interactive_course_pack_v1");
}

#[test]
fn difficulty_labels_are_simplified_chinese() {
    assert_eq!(CourseDifficulty::Beginner.label_zh(), "入门");
    assert_eq!(CourseDifficulty::Intermediate.label_zh(), "进阶");
    assert_eq!(CourseDifficulty::Advanced.label_zh(), "高级");
}

#[test]
fn all_eight_assertions_pass_when_satisfied() {
    let snap = build_sample_snapshot();
    let cases = vec![
        StepAssertion::TrackCountAtLeast { min_tracks: 8 },
        StepAssertion::TrackCountEquals { expected: 8 },
        StepAssertion::TempoWithin {
            min_bpm: 120,
            max_bpm: 120,
        },
        StepAssertion::SampleRateEquals {
            expected_hz: 48_000,
        },
        StepAssertion::BusGainWithinDb {
            bus_id: "master".to_string(),
            min_db_milli: -600,
            max_db_milli: -600,
        },
        StepAssertion::PluginInserted {
            track_id: "vocal_lead".to_string(),
            plugin_id: "comp_clean".to_string(),
        },
        StepAssertion::FlagEnabled {
            key: "metronome_on".to_string(),
        },
        StepAssertion::ParameterWithin {
            target: "master.limiter.ceiling".to_string(),
            min_milli: -100,
            max_milli: -100,
        },
    ];
    for assertion in &cases {
        assert_eq!(evaluate_assertion(assertion, &snap), None);
    }
}

#[test]
fn all_eight_assertions_reject_mismatch_with_chinese_reason() {
    let snap = build_sample_snapshot();
    let cases = vec![
        StepAssertion::TrackCountAtLeast { min_tracks: 9 },
        StepAssertion::TrackCountEquals { expected: 7 },
        StepAssertion::TempoWithin {
            min_bpm: 121,
            max_bpm: 130,
        },
        StepAssertion::SampleRateEquals {
            expected_hz: 44_100,
        },
        StepAssertion::BusGainWithinDb {
            bus_id: "drums".to_string(),
            min_db_milli: -2_000,
            max_db_milli: 0,
        },
        StepAssertion::PluginInserted {
            track_id: "vocal_lead".to_string(),
            plugin_id: "reverb_hall".to_string(),
        },
        StepAssertion::FlagEnabled {
            key: "loop_mode".to_string(),
        },
        StepAssertion::ParameterWithin {
            target: "master.limiter.ceiling".to_string(),
            min_milli: 0,
            max_milli: 100,
        },
    ];
    for assertion in &cases {
        let reason = evaluate_assertion(assertion, &snap);
        assert!(reason.is_some());
        if let Some(text) = reason {
            assert!(!text.is_empty());
        }
    }
}

#[test]
fn missing_bus_and_parameter_report_failure_without_false_positive() {
    let snap = CourseSnapshot::default();
    let bus_err = evaluate_assertion(
        &StepAssertion::BusGainWithinDb {
            bus_id: "aux_1".to_string(),
            min_db_milli: -600,
            max_db_milli: 0,
        },
        &snap,
    );
    let param_err = evaluate_assertion(
        &StepAssertion::ParameterWithin {
            target: "synth.cutoff".to_string(),
            min_milli: 0,
            max_milli: 1_000,
        },
        &snap,
    );
    assert_eq!(bus_err.as_deref(), Some("未找到目标总线：aux_1"));
    assert_eq!(param_err.as_deref(), Some("未找到目标参数：synth.cutoff"));
}

#[test]
fn validate_course_pack_accepts_valid_pack() {
    let pack = build_sample_pack();
    assert_eq!(validate_course_pack(&pack), Ok(()));
}

#[test]
fn validate_course_pack_rejects_invalid_configs() {
    let mut empty_id = build_sample_pack();
    empty_id.course_id = "   ".to_string();
    assert_eq!(
        validate_course_pack(&empty_id),
        Err(CourseError::EmptyField {
            field: "课程编号"
        })
    );

    let mut bad_threshold = build_sample_pack();
    bad_threshold.pass_threshold_bps = 10_001;
    assert_eq!(
        validate_course_pack(&bad_threshold),
        Err(CourseError::InvalidPassThreshold {
            threshold_bps: 10_001
        })
    );

    let mut empty_steps = build_sample_pack();
    empty_steps.steps.clear();
    assert_eq!(
        validate_course_pack(&empty_steps),
        Err(CourseError::EmptySteps)
    );

    let mut dup_step = build_sample_pack();
    dup_step.steps[1].step_id = "s1".to_string();
    assert_eq!(
        validate_course_pack(&dup_step),
        Err(CourseError::DuplicateStepId {
            step_id: "s1".to_string()
        })
    );

    let mut zero_points = build_sample_pack();
    zero_points.steps[0].points = 0;
    assert_eq!(
        validate_course_pack(&zero_points),
        Err(CourseError::ZeroStepPoints {
            step_id: "s1".to_string()
        })
    );

    let mut bad_range = build_sample_pack();
    bad_range.steps[0].assertions = vec![StepAssertion::TempoWithin {
        min_bpm: 140,
        max_bpm: 120,
    }];
    assert!(matches!(
        validate_course_pack(&bad_range),
        Err(CourseError::InvalidRange { .. })
    ));
}

#[test]
fn evaluate_step_partial_failure_awards_zero_points() {
    let pack = build_sample_pack();
    let mut snap = build_sample_snapshot();
    snap.sample_rate_hz = 44_100;
    let res = evaluate_step(&pack.steps[0], &snap);
    assert_eq!(res.passed_assertions, 2);
    assert_eq!(res.total_assertions, 3);
    assert!(!res.completed);
    assert_eq!(res.earned_points, 0);
    assert_eq!(res.failure_reasons.len(), 1);
}

#[test]
fn evaluate_course_calculates_exact_bps_and_pass_flag() {
    let pack = build_sample_pack();
    let full_snap = build_sample_snapshot();
    let full_report = evaluate_course(&pack, &full_snap);
    assert_eq!(full_report.earned_points, 100);
    assert_eq!(full_report.total_points, 100);
    assert_eq!(full_report.score_bps, 10_000);
    assert!(full_report.passed);
    assert_eq!(full_report.completed_step_ids.len(), 3);

    let mut partial_snap = build_sample_snapshot();
    partial_snap.flags.clear();
    let pass_report = evaluate_course(&pack, &partial_snap);
    assert_eq!(pass_report.earned_points, 80);
    assert_eq!(pass_report.score_bps, 8_000);
    assert!(pass_report.passed);
    assert_eq!(pass_report.completed_step_ids.len(), 2);

    partial_snap.inserted_plugins.clear();
    let fail_report = evaluate_course(&pack, &partial_snap);
    assert_eq!(fail_report.earned_points, 40);
    assert_eq!(fail_report.score_bps, 4_000);
    assert!(!fail_report.passed);
    assert_eq!(fail_report.completed_step_ids.len(), 1);
}

#[test]
fn apply_progress_is_idempotent_and_reports_first_pass_only_once() {
    let pack = build_sample_pack();
    let snap = build_sample_snapshot();
    let report = evaluate_course(&pack, &snap);
    let mut state = CourseProgressState::default();

    let first_pass = apply_progress(&mut state, &pack.course_id, &report);
    assert!(first_pass);
    assert_eq!(state.best_scores_bps.get(&pack.course_id), Some(&10_000));
    assert_eq!(
        state
            .completed_steps
            .get(&pack.course_id)
            .map(BTreeSet::len),
        Some(3)
    );

    let repeat_pass = apply_progress(&mut state, &pack.course_id, &report);
    assert!(!repeat_pass);
    assert_eq!(state.best_scores_bps.get(&pack.course_id), Some(&10_000));
    assert_eq!(
        state
            .completed_steps
            .get(&pack.course_id)
            .map(BTreeSet::len),
        Some(3)
    );
}

#[test]
fn apply_progress_never_downgrades_best_score_and_preserves_completed_steps() {
    let pack = build_sample_pack();
    let full_report = evaluate_course(&pack, &build_sample_snapshot());
    let mut state = CourseProgressState::default();
    assert!(apply_progress(&mut state, &pack.course_id, &full_report));

    let empty_report = evaluate_course(&pack, &CourseSnapshot::default());
    assert!(!apply_progress(&mut state, &pack.course_id, &empty_report));
    assert_eq!(state.best_scores_bps.get(&pack.course_id), Some(&10_000));
    assert_eq!(
        state
            .completed_steps
            .get(&pack.course_id)
            .map(BTreeSet::len),
        Some(3)
    );
}

#[test]
fn hints_and_reset_update_state_cleanly() {
    let mut state = CourseProgressState::default();
    state.active_course_id = Some("c1".to_string());
    state.best_scores_bps.insert("c1".to_string(), 9_000);
    assert_eq!(record_hint_used(&mut state, "c1"), 1);
    assert_eq!(record_hint_used(&mut state, "c1"), 2);

    reset_course_progress(&mut state, "c1");
    assert_eq!(state.active_course_id, None);
    assert!(!state.best_scores_bps.contains_key("c1"));
    assert!(!state.hints_used.contains_key("c1"));
    assert!(!state.completed_steps.contains_key("c1"));
}

#[test]
fn codec_round_trip_is_byte_identical_with_special_chars() {
    let mut state = CourseProgressState::default();
    state.active_course_id = Some("课程\tA\\B\nC\rD".to_string());

    let mut steps = BTreeSet::new();
    steps.insert("step_1".to_string());
    steps.insert("步骤\t二".to_string());
    state
        .completed_steps
        .insert("课程\tA\\B\nC\rD".to_string(), steps);
    state
        .best_scores_bps
        .insert("课程\tA\\B\nC\rD".to_string(), 8_750);
    state.hints_used.insert("课程\tA\\B\nC\rD".to_string(), 3);

    let encoded = encode_course_progress(&state);
    let decoded = decode_course_progress(&encoded);
    assert_eq!(decoded, Ok(state));
    if let Ok(parsed) = decoded {
        let reencoded = encode_course_progress(&parsed);
        assert_eq!(encoded, reencoded);
    }
}

#[test]
fn codec_rejects_malformed_inputs() {
    assert!(decode_course_progress("").is_err());
    assert!(decode_course_progress("wrong_header\t1\nACTIVE_NONE\n").is_err());
    assert!(decode_course_progress("interactive_course_pack_v1\t1\n").is_err());
    assert!(
        decode_course_progress("interactive_course_pack_v1\t1\nACTIVE_NONE\nSCORE\tc1\t10001\n")
            .is_err()
    );
    assert!(
        decode_course_progress(
            "interactive_course_pack_v1\t1\nACTIVE_NONE\nSCORE\tc1\t500\nSCORE\tc1\t600\n"
        )
        .is_err()
    );
    assert!(decode_course_progress("interactive_course_pack_v1\t1\nACTIVE\tbad\\q\n").is_err());
    assert!(
        decode_course_progress("interactive_course_pack_v1\t1\nACTIVE_NONE\nUNKNOWN\tx\n").is_err()
    );
}
