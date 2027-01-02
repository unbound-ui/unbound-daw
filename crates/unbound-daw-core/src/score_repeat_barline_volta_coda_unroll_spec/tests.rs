use std::collections::BTreeSet;

use super::{
    DiagnosticSeverity, JumpDirective, JumpRepeatPolicy, LeftBarline, MeasureSpec,
    NavigationMarker, RightBarline, ScoreRepeatSpec, TransitionReason, UnrollConfig, UnrollError,
    VoltaBracket, default_max_jump_transitions, default_max_unrolled_measures, parse_repeat_spans,
    unroll_score_repeats,
};

fn make_plain_measures(count: usize, duration_ticks: u64) -> Vec<MeasureSpec> {
    (0..count)
        .map(|i| MeasureSpec::plain(i, duration_ticks))
        .collect()
}

fn pass_set(values: &[u32]) -> BTreeSet<u32> {
    values.iter().copied().collect()
}

#[test]
fn simple_repeat_barline_unrolls_twice() {
    let mut measures = make_plain_measures(4, 1920);
    measures[1].left_barline = LeftBarline::RepeatStart;
    measures[2].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(timeline.source_sequence(), vec![0, 1, 2, 1, 2, 3]);
        assert_eq!(timeline.total_measures, 6);
        assert_eq!(timeline.total_ticks, 6 * 1920);
        assert_eq!(timeline.playback_occurrences(1), &[1, 3]);
        assert_eq!(timeline.playback_occurrences(2), &[2, 4]);
    }
}

#[test]
fn nested_repeat_barlines_reset_inner_passes_on_outer_repeat() {
    let mut measures = make_plain_measures(6, 960);
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[1].left_barline = LeftBarline::RepeatStart;
    measures[2].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };
    measures[4].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(
            timeline.source_sequence(),
            vec![0, 1, 2, 1, 2, 3, 4, 0, 1, 2, 1, 2, 3, 4, 5]
        );
        assert_eq!(timeline.repeat_spans.len(), 2);
        assert_eq!(timeline.repeat_spans[0].depth, 0);
        assert_eq!(timeline.repeat_spans[1].depth, 1);
        assert_eq!(timeline.repeat_spans[1].parent_span_id, Some(0));
    }
}

#[test]
fn volta_one_and_two_routes_correctly() {
    let mut measures = make_plain_measures(5, 1000);
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[2].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };

    let voltas = vec![
        VoltaBracket::new(1, 2, 2, pass_set(&[1]), false),
        VoltaBracket::new(2, 3, 3, pass_set(&[2]), true),
    ];

    let spec = ScoreRepeatSpec::new(measures, voltas);
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(timeline.source_sequence(), vec![0, 1, 2, 0, 1, 3, 4]);
        assert_eq!(timeline.events[2].active_volta_id, Some(1));
        assert_eq!(timeline.events[5].active_volta_id, Some(2));
        assert_eq!(
            timeline.events[5].transition_reason,
            TransitionReason::VoltaSkip {
                from_measure: 2,
                skipped_volta_id: 1,
                target_volta_id: Some(2),
            }
        );
    }
}

#[test]
fn volta_multi_pass_one_two_and_three_routes_correctly() {
    let mut measures = make_plain_measures(6, 1000);
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[2].right_barline = RightBarline::RepeatEnd { repeat_count: 3 };

    let voltas = vec![
        VoltaBracket::new(10, 2, 2, pass_set(&[1, 2]), false),
        VoltaBracket::new(20, 3, 4, pass_set(&[3]), true),
    ];

    let spec = ScoreRepeatSpec::new(measures, voltas);
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(
            timeline.source_sequence(),
            vec![0, 1, 2, 0, 1, 2, 0, 1, 3, 4, 5]
        );
        assert_eq!(timeline.events[2].pass_number, 1);
        assert_eq!(timeline.events[5].pass_number, 2);
        assert_eq!(timeline.events[8].pass_number, 3);
        assert_eq!(timeline.events[8].active_volta_id, Some(20));
    }
}

#[test]
fn dc_al_fine_stops_at_fine_and_skips_inner_repeats_by_default() {
    let mut measures = make_plain_measures(5, 1000);
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[1].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };
    measures[2].markers.push(NavigationMarker::Fine);
    measures[4].jump_directive = Some(JumpDirective::DaCapoAlFine);

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(
            timeline.source_sequence(),
            vec![0, 1, 0, 1, 2, 3, 4, 0, 1, 2]
        );
        assert!(timeline.events[7].in_dc_ds_tail);
        assert_eq!(
            timeline.events[7].transition_reason,
            TransitionReason::DaCapoJump { from_measure: 4 }
        );
        assert!(
            timeline
                .diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Info && d.message.contains("Fine"))
        );
    }
}

#[test]
fn ds_al_coda_jumps_to_segno_and_then_to_coda() {
    let mut measures = make_plain_measures(7, 500);
    measures[1].markers.push(NavigationMarker::Segno {
        label: String::from("S1"),
    });
    measures[2].markers.push(NavigationMarker::ToCoda {
        target_coda_label: String::from("C1"),
        trigger_after_jump_only: true,
    });
    measures[4].jump_directive = Some(JumpDirective::DalSegnoAlCoda {
        target_segno_label: String::from("S1"),
        target_coda_label: String::from("C1"),
    });
    measures[5].markers.push(NavigationMarker::Coda {
        label: String::from("C1"),
    });

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(timeline.source_sequence(), vec![0, 1, 2, 3, 4, 1, 2, 5, 6]);
        assert_eq!(
            timeline.events[5].transition_reason,
            TransitionReason::DalSegnoJump {
                from_measure: 4,
                segno_label: String::from("S1"),
            }
        );
        assert_eq!(
            timeline.events[7].transition_reason,
            TransitionReason::ToCodaJump {
                from_measure: 2,
                coda_label: String::from("C1"),
            }
        );
        assert!(timeline.events[7].in_coda);
        assert!(timeline.events[8].in_coda);
    }
}

#[test]
fn dc_with_play_inner_repeats_policy_replays_inner_repeat() {
    let mut measures = make_plain_measures(4, 1000);
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[1].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };
    measures[2].markers.push(NavigationMarker::Fine);
    measures[3].jump_directive = Some(JumpDirective::DaCapoAlFine);

    let cfg = UnrollConfig {
        dc_ds_repeat_policy: JumpRepeatPolicy::PlayInnerRepeats,
        ..UnrollConfig::default()
    };

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &cfg);
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(
            timeline.source_sequence(),
            vec![0, 1, 0, 1, 2, 3, 0, 1, 0, 1, 2]
        );
    }
}

#[test]
fn infinite_loop_via_unconditional_to_coda_backward_jump_is_detected() {
    let mut measures = make_plain_measures(4, 1000);
    measures[0].markers.push(NavigationMarker::Coda {
        label: String::from("LOOP"),
    });
    measures[2].markers.push(NavigationMarker::ToCoda {
        target_coda_label: String::from("LOOP"),
        trigger_after_jump_only: false,
    });

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(matches!(
        result,
        Err(UnrollError::InfiniteLoopDetected { .. })
    ));
    if let Err(err) = result {
        let msg = err.to_string();
        assert!(msg.contains("无限循环死锁"));
    }
}

#[test]
fn max_unrolled_measures_guard_triggers_clean_error() {
    let mut measures = make_plain_measures(4, 1000);
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[3].right_barline = RightBarline::RepeatEnd { repeat_count: 10 };

    let cfg = UnrollConfig {
        max_unrolled_measures: 12,
        ..UnrollConfig::default()
    };
    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &cfg);
    assert_eq!(
        result,
        Err(UnrollError::MaxUnrolledMeasuresExceeded { limit: 12 })
    );
}

#[test]
fn implicit_start_repeat_anchors_and_emits_warning() {
    let mut measures = make_plain_measures(3, 1000);
    measures[1].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(timeline.source_sequence(), vec![0, 1, 0, 1, 2]);
        assert!(
            timeline
                .diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Warning && d.message.contains("回锚"))
        );
    }

    let strict_cfg = UnrollConfig {
        allow_implicit_start_repeat: false,
        ..UnrollConfig::default()
    };
    let strict_res = parse_repeat_spans(&spec, &strict_cfg);
    assert_eq!(
        strict_res,
        Err(UnrollError::UnmatchedRepeatEnd { measure_index: 1 })
    );
}

#[test]
fn timeline_bidirectional_tick_mapping_is_accurate() {
    let mut measures = make_plain_measures(3, 1000);
    measures[1].duration_ticks = 1500;
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[1].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(timeline.total_ticks, 6000);
        let pos = timeline.locate_by_tick(3750);
        assert!(pos.is_some());
        if let Some(p) = pos {
            assert_eq!(p.playback_index, 3);
            assert_eq!(p.source_measure, 1);
            assert_eq!(p.offset_in_measure_ticks, 250);
            assert_eq!(p.pass_number, 2);
        }
        assert!(timeline.locate_by_tick(6000).is_none());

        let mapped = timeline.source_tick_to_playback_ticks(1, 250);
        assert_eq!(mapped, vec![1250, 3750]);
    }
}

#[test]
fn validation_catches_bad_inputs_with_chinese_messages() {
    let empty = ScoreRepeatSpec::new(Vec::new(), Vec::new());
    let empty_err = unroll_score_repeats(&empty, &UnrollConfig::default());
    assert_eq!(empty_err, Err(UnrollError::EmptyScore));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("乐谱小节列表为空"));
    }

    let mut unclosed = make_plain_measures(3, 1000);
    unclosed[1].left_barline = LeftBarline::RepeatStart;
    let unclosed_res = unroll_score_repeats(
        &ScoreRepeatSpec::new(unclosed, Vec::new()),
        &UnrollConfig::default(),
    );
    assert_eq!(
        unclosed_res,
        Err(UnrollError::UnclosedRepeatStart { measure_index: 1 })
    );

    let measures = make_plain_measures(4, 1000);
    let overlapping_voltas = vec![
        VoltaBracket::new(1, 1, 2, pass_set(&[1]), false),
        VoltaBracket::new(2, 2, 3, pass_set(&[1]), true),
    ];
    let overlap_res = unroll_score_repeats(
        &ScoreRepeatSpec::new(measures, overlapping_voltas),
        &UnrollConfig::default(),
    );
    assert_eq!(
        overlap_res,
        Err(UnrollError::OverlappingVoltaPass {
            volta_id_a: 1,
            volta_id_b: 2,
            pass_number: 1,
            measure_index: 2,
        })
    );

    let mut bad_ds = make_plain_measures(3, 1000);
    bad_ds[2].jump_directive = Some(JumpDirective::DalSegno {
        target_segno_label: String::from("MISSING"),
    });
    let bad_ds_res = unroll_score_repeats(
        &ScoreRepeatSpec::new(bad_ds, Vec::new()),
        &UnrollConfig::default(),
    );
    assert_eq!(
        bad_ds_res,
        Err(UnrollError::MissingSegnoTarget {
            from_measure: 2,
            label: String::from("MISSING"),
        })
    );

    assert_eq!(default_max_unrolled_measures(), 2048);
    assert_eq!(default_max_jump_transitions(), 64);
}

#[test]
fn dc_al_coda_skips_volta_one_on_tail_and_enters_coda() {
    let mut measures = make_plain_measures(7, 1000);
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[1].right_barline = RightBarline::RepeatEnd { repeat_count: 2 };
    measures[2].markers.push(NavigationMarker::ToCoda {
        target_coda_label: String::from("END"),
        trigger_after_jump_only: true,
    });
    measures[4].jump_directive = Some(JumpDirective::DaCapoAlCoda {
        target_coda_label: String::from("END"),
    });
    measures[5].markers.push(NavigationMarker::Coda {
        label: String::from("END"),
    });

    let voltas = vec![
        VoltaBracket::new(1, 1, 1, pass_set(&[1]), false),
        VoltaBracket::new(2, 2, 2, pass_set(&[2]), true),
    ];

    let spec = ScoreRepeatSpec::new(measures, voltas);
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(
            timeline.source_sequence(),
            vec![0, 1, 0, 2, 3, 4, 0, 2, 5, 6]
        );
        assert!(timeline.events[8].in_coda);
        assert!(timeline.events[9].in_coda);
    }
}

#[test]
fn max_jump_transitions_guard_triggers_clean_error() {
    let mut measures = make_plain_measures(3, 1000);
    measures[0].left_barline = LeftBarline::RepeatStart;
    measures[2].right_barline = RightBarline::RepeatEnd { repeat_count: 5 };

    let cfg = UnrollConfig {
        max_jump_transitions: 2,
        ..UnrollConfig::default()
    };
    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &cfg);
    assert_eq!(
        result,
        Err(UnrollError::MaxJumpTransitionsExceeded { limit: 2 })
    );
}

#[test]
fn tick_overflow_and_invalid_limits_return_chinese_errors() {
    let bad_cfg = UnrollConfig {
        max_unrolled_measures: 0,
        ..UnrollConfig::default()
    };
    let spec_ok = ScoreRepeatSpec::new(make_plain_measures(1, 100), Vec::new());
    let cfg_err = unroll_score_repeats(&spec_ok, &bad_cfg);
    assert!(matches!(cfg_err, Err(UnrollError::InvalidMaxLimits { .. })));
    if let Err(err) = cfg_err {
        assert!(err.to_string().contains("展开安全上限配置无效"));
    }

    let mut huge = make_plain_measures(2, u64::MAX - 10);
    huge[1].duration_ticks = 100;
    let overflow_res = unroll_score_repeats(
        &ScoreRepeatSpec::new(huge, Vec::new()),
        &UnrollConfig::default(),
    );
    assert_eq!(
        overflow_res,
        Err(UnrollError::TickOverflow { measure_index: 1 })
    );
    if let Err(err) = overflow_res {
        assert!(err.to_string().contains("整数溢出"));
    }
}

#[test]
fn repeated_dc_directive_without_fine_warns_and_terminates() {
    let mut measures = make_plain_measures(3, 1000);
    measures[2].jump_directive = Some(JumpDirective::DaCapo);

    let spec = ScoreRepeatSpec::new(measures, Vec::new());
    let result = unroll_score_repeats(&spec, &UnrollConfig::default());
    assert!(result.is_ok());
    if let Ok(timeline) = result {
        assert_eq!(timeline.source_sequence(), vec![0, 1, 2, 0, 1, 2]);
        assert!(
            timeline
                .diagnostics
                .iter()
                .any(|d| d.severity == DiagnosticSeverity::Warning && d.message.contains("死循环"))
        );
    }
}
