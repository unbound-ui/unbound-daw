use super::{
    CodaTriggerMode, DiagnosticCode, EndBarline, JumpDirective, JumpTraceKind, MeasureSpec,
    NavigationMarker, PlaybackOrderConfig, PlaybackOrderError, RepeatAfterJumpPolicy,
    RepeatErrorSeverity, StartBarline, TimeSignature, UnclosedRepeatPolicy, VoltaBracket,
    build_playback_graph, compare_plans, expand_playback_order, pair_repeat_barlines,
    summarize_plan_chinese, validate_score_order, validate_volta_pass_coverage,
    verify_deterministic_expansion,
};

fn build_linear_measures(count: usize, ppq: u32) -> Vec<MeasureSpec> {
    let mut list = Vec::with_capacity(count);
    for i in 0..count {
        if let Ok(m) = MeasureSpec::standard(i, ppq) {
            list.push(m);
        }
    }
    list
}

#[test]
fn linear_score_expands_without_jumps() {
    let measures = build_linear_measures(4, 960);
    let config = PlaybackOrderConfig::default();
    let plan = expand_playback_order(&measures, &[], &config);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.measure_sequence(), vec![0, 1, 2, 3]);
        assert_eq!(plan.total_measures, 4);
        assert_eq!(plan.total_duration_ticks, 4 * 3840);
        assert!(plan.jump_trace.is_empty());
        assert!(plan.unvisited_measures.is_empty());
        assert_eq!(plan.locate_tick(3840).map(|m| m.measure_index), Some(1));
        assert_eq!(plan.locate_tick(999_999), None);
        let summary = summarize_plan_chinese(&plan);
        assert!(summary.contains("共展开 4 小节"));
    }
}

#[test]
fn simple_repeat_pair_expands_twice() {
    let mut measures = build_linear_measures(4, 960);
    measures[1] = measures[1]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal);
    measures[2] = measures[2]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 2 });

    let config = PlaybackOrderConfig::default();
    let plan = expand_playback_order(&measures, &[], &config);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.measure_sequence(), vec![0, 1, 2, 1, 2, 3]);
        assert_eq!(plan.total_duration_ticks, 6 * 3840);
        assert_eq!(plan.occurrences_of_measure(1).len(), 2);
        assert_eq!(plan.jump_trace.len(), 1);
        assert_eq!(plan.jump_trace[0].kind, JumpTraceKind::RepeatBack);
        assert_eq!(plan.jump_trace[0].to_measure, 1);
    }
}

#[test]
fn implicit_repeat_from_measure_zero_emits_warning_and_repeats() {
    let mut measures = build_linear_measures(3, 480);
    measures[1] = measures[1]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 2 });

    let config = PlaybackOrderConfig::default();
    let plan = expand_playback_order(&measures, &[], &config);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.measure_sequence(), vec![0, 1, 0, 1, 2]);
        assert_eq!(plan.total_duration_ticks, 5 * 1920);
        assert!(!plan.diagnostics.is_empty());
        assert_eq!(plan.diagnostics[0].severity, RepeatErrorSeverity::Warning);
        assert_eq!(plan.diagnostics[0].code, DiagnosticCode::UnmatchedRepeatEnd);
    }
}

#[test]
fn strict_unclosed_repeat_policy_returns_error() {
    let mut measures = build_linear_measures(3, 960);
    measures[1] = measures[1]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 2 });
    let mut config = PlaybackOrderConfig::default();
    config.unclosed_repeat_policy = UnclosedRepeatPolicy::Error;

    let result = pair_repeat_barlines(&measures, &config);
    assert!(matches!(
        result,
        Err(PlaybackOrderError::UnmatchedRepeatEnd { index: 1 })
    ));

    let mut unclosed_start = build_linear_measures(3, 960);
    unclosed_start[0] = unclosed_start[0]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal);
    let result_start = pair_repeat_barlines(&unclosed_start, &config);
    assert!(matches!(
        result_start,
        Err(PlaybackOrderError::UnclosedRepeatStart { index: 0 })
    ));
}

#[test]
fn volta_one_two_three_endings_expand_in_order() {
    let mut measures = build_linear_measures(5, 960);
    measures[0] = measures[0]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal);
    measures[2] = measures[2]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 3 });

    let voltas = vec![
        VoltaBracket::new("V12", 1, 1, &[1, 2]).with_group(0),
        VoltaBracket::new("V3", 2, 2, &[3])
            .with_group(0)
            .with_discontinues_after(true),
    ];

    let config = PlaybackOrderConfig::default();
    let plan = expand_playback_order(&measures, &voltas, &config);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.measure_sequence(), vec![0, 1, 0, 1, 0, 2, 3, 4]);
        assert_eq!(plan.total_measures, 8);
        assert_eq!(plan.total_duration_ticks, 8 * 3840);
    }
}

#[test]
fn volta_open_ended_matches_subsequent_passes() {
    let v = VoltaBracket::new("V2+", 2, 3, &[2]).with_open_ended(true);
    assert!(!v.matches_pass(1));
    assert!(v.matches_pass(2));
    assert!(v.matches_pass(3));
    assert!(v.matches_pass(5));
}

#[test]
fn volta_coverage_report_detects_missing_pass() {
    let mut measures = build_linear_measures(4, 960);
    measures[0] = measures[0]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal);
    measures[2] = measures[2]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 3 });

    let voltas = vec![
        VoltaBracket::new("V1", 1, 1, &[1]).with_group(0),
        VoltaBracket::new("V3", 2, 2, &[3]).with_group(0),
    ];
    let config = PlaybackOrderConfig::default();
    let graph = build_playback_graph(&measures, &voltas, &config);
    assert!(graph.is_ok());
    if let Ok(graph) = graph {
        let coverage = validate_volta_pass_coverage(&graph.repeat_spans[0]);
        assert!(!coverage.is_complete);
        assert!(coverage.missing_passes.contains(&2));
        assert!(!graph.warnings.is_empty());
    }
}

#[test]
fn ds_al_coda_ignores_internal_repeats_by_default() {
    let mut measures = build_linear_measures(6, 960);
    measures[1] = measures[1]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal)
        .with_marker(NavigationMarker::Segno);
    measures[2] = measures[2]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 2 })
        .with_marker(NavigationMarker::ToCoda);
    measures[3] = measures[3].clone().with_jump(JumpDirective::DalSegnoAlCoda);
    measures[4] = measures[4].clone().with_marker(NavigationMarker::Coda);

    let config = PlaybackOrderConfig::default();
    let plan = expand_playback_order(&measures, &[], &config);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.measure_sequence(), vec![0, 1, 2, 1, 2, 3, 1, 2, 4, 5]);
        assert_eq!(plan.total_duration_ticks, 10 * 3840);
    }
}

#[test]
fn ds_al_coda_honors_internal_repeats_when_configured() {
    let mut measures = build_linear_measures(6, 960);
    measures[1] = measures[1]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal)
        .with_marker(NavigationMarker::Segno);
    measures[2] = measures[2]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 2 })
        .with_marker(NavigationMarker::ToCoda);
    measures[3] = measures[3].clone().with_jump(JumpDirective::DalSegnoAlCoda);
    measures[4] = measures[4].clone().with_marker(NavigationMarker::Coda);

    let mut config = PlaybackOrderConfig::default();
    config.repeat_after_jump = RepeatAfterJumpPolicy::HonorRepeats;

    let plan = expand_playback_order(&measures, &[], &config);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.measure_sequence(), vec![0, 1, 2, 1, 2, 3, 1, 2, 4, 5]);
        assert_eq!(plan.total_measures, 10);
    }
}

#[test]
fn ds_al_coda_honors_repeat_when_to_coda_is_after_repeat_end() {
    let mut measures = build_linear_measures(7, 960);
    measures[1] = measures[1]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal)
        .with_marker(NavigationMarker::Segno);
    measures[2] = measures[2]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 2 });
    measures[3] = measures[3].clone().with_marker(NavigationMarker::ToCoda);
    measures[4] = measures[4].clone().with_jump(JumpDirective::DalSegnoAlCoda);
    measures[5] = measures[5].clone().with_marker(NavigationMarker::Coda);

    let default_plan = expand_playback_order(&measures, &[], &PlaybackOrderConfig::default());
    assert!(default_plan.is_ok());

    let mut honor_cfg = PlaybackOrderConfig::default();
    honor_cfg.repeat_after_jump = RepeatAfterJumpPolicy::HonorRepeats;
    let honor_plan = expand_playback_order(&measures, &[], &honor_cfg);
    assert!(honor_plan.is_ok());

    if let (Ok(d_plan), Ok(h_plan)) = (default_plan, honor_plan) {
        assert_eq!(
            d_plan.measure_sequence(),
            vec![0, 1, 2, 1, 2, 3, 4, 1, 2, 3, 5, 6]
        );
        assert_eq!(
            h_plan.measure_sequence(),
            vec![0, 1, 2, 1, 2, 3, 4, 1, 2, 1, 2, 3, 5, 6]
        );
        let diff = compare_plans(&d_plan, &h_plan);
        assert!(!diff.is_identical);
        assert_eq!(diff.first_mismatch_step, Some(7));
    }
}

#[test]
fn dc_al_fine_stops_at_fine_after_jump() {
    let mut measures = build_linear_measures(4, 960);
    measures[1] = measures[1].clone().with_marker(NavigationMarker::Fine);
    measures[3] = measures[3].clone().with_jump(JumpDirective::DaCapoAlFine);

    let config = PlaybackOrderConfig::default();
    let plan = expand_playback_order(&measures, &[], &config);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.measure_sequence(), vec![0, 1, 2, 3, 0, 1]);
        assert!(
            plan.jump_trace
                .iter()
                .any(|e| e.kind == JumpTraceKind::FineExit)
        );
    }
}

#[test]
fn coda_disabled_mode_skips_coda_jump() {
    let mut measures = build_linear_measures(5, 960);
    measures[0] = measures[0].clone().with_marker(NavigationMarker::Segno);
    measures[1] = measures[1].clone().with_marker(NavigationMarker::ToCoda);
    measures[2] = measures[2].clone().with_jump(JumpDirective::DalSegnoAlCoda);
    measures[3] = measures[3].clone().with_marker(NavigationMarker::Coda);

    let mut config = PlaybackOrderConfig::default();
    config.coda_trigger_mode = CodaTriggerMode::Disabled;
    let plan = expand_playback_order(&measures, &[], &config);
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.measure_sequence(), vec![0, 1, 2, 0, 1, 2, 3, 4]);
    }
}

#[test]
fn missing_markers_and_conflicting_jumps_return_chinese_errors() {
    let mut missing_segno = build_linear_measures(3, 960);
    missing_segno[2] = missing_segno[2].clone().with_jump(JumpDirective::DalSegno);
    let err = expand_playback_order(&missing_segno, &[], &PlaybackOrderConfig::default());
    assert!(matches!(
        err,
        Err(PlaybackOrderError::MissingTargetMarker { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("缺少目标记号"));
    }

    let mut conflict = build_linear_measures(5, 960);
    conflict[0] = conflict[0].clone().with_marker(NavigationMarker::Segno);
    conflict[1] = conflict[1].clone().with_marker(NavigationMarker::Fine);
    conflict[2] = conflict[2].clone().with_marker(NavigationMarker::ToCoda);
    conflict[3] = conflict[3].clone().with_jump(JumpDirective::DaCapoAlFine);
    conflict[4] = conflict[4]
        .clone()
        .with_marker(NavigationMarker::Coda)
        .with_jump(JumpDirective::DalSegnoAlCoda);
    let err2 = expand_playback_order(&conflict, &[], &PlaybackOrderConfig::default());
    assert!(matches!(
        err2,
        Err(PlaybackOrderError::ConflictingJumpDirective { .. })
    ));
}

#[test]
fn duplicate_markers_and_invalid_voltas_are_rejected() {
    let mut dup_segno = build_linear_measures(3, 960);
    dup_segno[0] = dup_segno[0].clone().with_marker(NavigationMarker::Segno);
    dup_segno[2] = dup_segno[2].clone().with_marker(NavigationMarker::Segno);
    let report = validate_score_order(&dup_segno, &[], &PlaybackOrderConfig::default());
    assert!(!report.is_valid);
    assert_eq!(report.error_count, 1);
    assert_eq!(report.diagnostics[0].code, DiagnosticCode::DuplicateMarker);

    let mut measures = build_linear_measures(3, 960);
    measures[0] = measures[0]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal);
    measures[2] = measures[2]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 2 });

    let empty_volta = vec![VoltaBracket::new("V0", 1, 1, &[])];
    assert!(matches!(
        expand_playback_order(&measures, &empty_volta, &PlaybackOrderConfig::default()),
        Err(PlaybackOrderError::InvalidVolta { .. })
    ));

    let zero_volta = vec![VoltaBracket::new("VZ", 1, 1, &[0])];
    assert!(matches!(
        expand_playback_order(&measures, &zero_volta, &PlaybackOrderConfig::default()),
        Err(PlaybackOrderError::InvalidVolta { .. })
    ));

    let dup_pass_volta = vec![
        VoltaBracket::new("VA", 1, 1, &[1]).with_group(0),
        VoltaBracket::new("VB", 2, 2, &[1]).with_group(0),
    ];
    assert!(matches!(
        expand_playback_order(&measures, &dup_pass_volta, &PlaybackOrderConfig::default()),
        Err(PlaybackOrderError::InvalidVolta { .. })
    ));

    let overlap_volta = vec![
        VoltaBracket::new("VA", 1, 2, &[1]).with_group(0),
        VoltaBracket::new("VB", 2, 2, &[2]).with_group(0),
    ];
    assert!(matches!(
        expand_playback_order(&measures, &overlap_volta, &PlaybackOrderConfig::default()),
        Err(PlaybackOrderError::InvalidVolta { .. })
    ));
}

#[test]
fn step_budget_and_measure_limit_protect_against_runaway_expansion() {
    let mut measures = build_linear_measures(4, 960);
    measures[0] = measures[0]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal);
    measures[3] = measures[3]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 5 });

    let mut step_cfg = PlaybackOrderConfig::default();
    step_cfg.max_transition_steps = 6;
    assert!(matches!(
        expand_playback_order(&measures, &[], &step_cfg),
        Err(PlaybackOrderError::StepBudgetExceeded { limit: 6 })
    ));

    let mut measure_cfg = PlaybackOrderConfig::default();
    measure_cfg.max_total_measures = 5;
    assert!(matches!(
        expand_playback_order(&measures, &[], &measure_cfg),
        Err(PlaybackOrderError::MeasureLimitExceeded { limit: 5 })
    ));
}

#[test]
fn tempo_map_and_time_signature_duration_calculations_are_exact() {
    let ts_3_4 = TimeSignature::new(3, 4);
    assert!(ts_3_4.is_valid());
    assert_eq!(ts_3_4.duration_ticks(0, 960), Ok(2880));

    let mut measures = build_linear_measures(2, 960);
    measures[0] = measures[0]
        .clone()
        .with_duration_ticks(3840)
        .with_tempo_bpm_milli(120_000)
        .with_label("1A");
    measures[1] = measures[1]
        .clone()
        .with_duration_ticks(3840)
        .with_tempo_bpm_milli(60_000)
        .with_label("2B");

    let plan = expand_playback_order(&measures, &[], &PlaybackOrderConfig::default());
    assert!(plan.is_ok());
    if let Ok(plan) = plan {
        assert_eq!(plan.total_duration_ticks, 7680);
        assert_eq!(plan.duration_ms_at_bpm(120_000, 960), Ok(4000));
        assert_eq!(
            plan.total_duration_ms_with_tempo_map(120_000, 960),
            Ok(6000)
        );
    }
}

#[test]
fn expansion_is_deterministic_across_runs() {
    let mut measures = build_linear_measures(5, 960);
    measures[0] = measures[0]
        .clone()
        .with_barlines(StartBarline::RepeatStart, EndBarline::Normal)
        .with_marker(NavigationMarker::Segno);
    measures[2] = measures[2]
        .clone()
        .with_barlines(StartBarline::Normal, EndBarline::RepeatEnd { times: 2 });
    measures[3] = measures[3]
        .clone()
        .with_marker(NavigationMarker::ToCoda)
        .with_jump(JumpDirective::DalSegnoAlCoda);
    measures[4] = measures[4].clone().with_marker(NavigationMarker::Coda);

    let voltas = vec![
        VoltaBracket::new("V1", 1, 1, &[1]).with_group(0),
        VoltaBracket::new("V2", 2, 2, &[2]).with_group(0),
    ];

    let det = verify_deterministic_expansion(&measures, &voltas, &PlaybackOrderConfig::default());
    assert_eq!(det, Ok(true));
}

#[test]
fn config_and_measure_validation_catch_invalid_inputs() {
    let mut bad_cfg = PlaybackOrderConfig::default();
    bad_cfg.ppq = 0;
    assert!(matches!(
        expand_playback_order(&build_linear_measures(2, 960), &[], &bad_cfg),
        Err(PlaybackOrderError::InvalidConfig { .. })
    ));

    let mut dup_idx = build_linear_measures(2, 960);
    dup_idx[1].index = 0;
    assert!(matches!(
        expand_playback_order(&dup_idx, &[], &PlaybackOrderConfig::default()),
        Err(PlaybackOrderError::DuplicateMeasureIndex { index: 0 })
    ));

    let mut zero_dur = build_linear_measures(2, 960);
    zero_dur[1].duration_ticks = 0;
    assert!(matches!(
        expand_playback_order(&zero_dur, &[], &PlaybackOrderConfig::default()),
        Err(PlaybackOrderError::ZeroMeasureDuration { index: 1 })
    ));
}
