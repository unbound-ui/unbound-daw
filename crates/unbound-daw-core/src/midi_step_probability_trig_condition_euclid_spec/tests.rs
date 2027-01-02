use std::collections::BTreeSet;

use super::{
    EuclidConfig, FillBranchMode, PatternTrigSpec, PreLinkMode, StepEvalContext, StepTrigError,
    StepTriggerSpec, TrigCondition, TrigSkipReason, compute_euclid_hits,
    deterministic_roll_percent, evaluate_condition, ratio_matches,
};

fn base_ctx(cycle_index: u32, fill_active: bool, prev_triggered: bool) -> StepEvalContext {
    StepEvalContext {
        bar_index: cycle_index,
        cycle_index,
        step_index: 0,
        lane_id: 1,
        fill_active,
        prev_triggered,
        seed: 42,
    }
}

#[test]
fn ratio_trigger_matches_elektron_cycles() {
    assert_eq!(ratio_matches(1, 2, 1), Ok(true));
    assert_eq!(ratio_matches(1, 2, 2), Ok(false));
    assert_eq!(ratio_matches(1, 2, 3), Ok(true));
    assert_eq!(ratio_matches(2, 4, 1), Ok(false));
    assert_eq!(ratio_matches(2, 4, 2), Ok(true));
    assert_eq!(ratio_matches(2, 4, 6), Ok(true));
    assert_eq!(ratio_matches(4, 4, 4), Ok(true));
    assert_eq!(ratio_matches(4, 4, 5), Ok(false));
    assert_eq!(ratio_matches(1, 2, 0), Ok(false));
}

#[test]
fn ratio_validation_rejects_invalid_values() {
    assert!(matches!(
        ratio_matches(0, 4, 1),
        Err(StepTrigError::InvalidRatio {
            numerator: 0,
            denominator: 4
        })
    ));
    assert!(matches!(
        ratio_matches(5, 4, 1),
        Err(StepTrigError::InvalidRatio {
            numerator: 5,
            denominator: 4
        })
    ));
    assert!(matches!(
        ratio_matches(1, 65, 1),
        Err(StepTrigError::InvalidRatio {
            numerator: 1,
            denominator: 65
        })
    ));
}

#[test]
fn first_and_not_first_conditions() {
    let first_on_1 = evaluate_condition(&TrigCondition::First, &base_ctx(1, false, false));
    assert_eq!(first_on_1.as_ref().map(|o| o.triggered), Ok(true));

    let first_on_2 = evaluate_condition(&TrigCondition::First, &base_ctx(2, false, false));
    assert_eq!(first_on_2.as_ref().map(|o| o.triggered), Ok(false));
    assert_eq!(
        first_on_2.ok().and_then(|o| o.skip_reason),
        Some(TrigSkipReason::NotFirstCycle)
    );

    let not_first_on_1 = evaluate_condition(&TrigCondition::NotFirst, &base_ctx(1, false, false));
    assert_eq!(not_first_on_1.as_ref().map(|o| o.triggered), Ok(false));
    assert_eq!(
        not_first_on_1.ok().and_then(|o| o.skip_reason),
        Some(TrigSkipReason::FirstCycleExcluded)
    );

    let not_first_on_3 = evaluate_condition(&TrigCondition::NotFirst, &base_ctx(3, false, false));
    assert_eq!(not_first_on_3.as_ref().map(|o| o.triggered), Ok(true));
}

#[test]
fn fill_and_not_fill_conditions() {
    let fill_inactive = evaluate_condition(&TrigCondition::Fill, &base_ctx(1, false, false));
    assert_eq!(fill_inactive.as_ref().map(|o| o.triggered), Ok(false));
    assert_eq!(
        fill_inactive.ok().and_then(|o| o.skip_reason),
        Some(TrigSkipReason::FillRequired)
    );

    let fill_active = evaluate_condition(&TrigCondition::Fill, &base_ctx(1, true, false));
    assert_eq!(fill_active.as_ref().map(|o| o.triggered), Ok(true));

    let not_fill_active = evaluate_condition(&TrigCondition::NotFill, &base_ctx(1, true, false));
    assert_eq!(not_fill_active.as_ref().map(|o| o.triggered), Ok(false));
    assert_eq!(
        not_fill_active.ok().and_then(|o| o.skip_reason),
        Some(TrigSkipReason::FillExcluded)
    );

    let not_fill_inactive = evaluate_condition(&TrigCondition::NotFill, &base_ctx(1, false, false));
    assert_eq!(not_fill_inactive.as_ref().map(|o| o.triggered), Ok(true));
}

#[test]
fn pre_and_not_pre_conditions() {
    let pre_false = evaluate_condition(&TrigCondition::Pre, &base_ctx(1, false, false));
    assert_eq!(pre_false.as_ref().map(|o| o.triggered), Ok(false));
    assert_eq!(
        pre_false.ok().and_then(|o| o.skip_reason),
        Some(TrigSkipReason::PreNotTriggered)
    );

    let pre_true = evaluate_condition(&TrigCondition::Pre, &base_ctx(1, false, true));
    assert_eq!(pre_true.as_ref().map(|o| o.triggered), Ok(true));

    let not_pre_true = evaluate_condition(&TrigCondition::NotPre, &base_ctx(1, false, true));
    assert_eq!(not_pre_true.as_ref().map(|o| o.triggered), Ok(false));
    assert_eq!(
        not_pre_true.ok().and_then(|o| o.skip_reason),
        Some(TrigSkipReason::PreAlreadyTriggered)
    );

    let not_pre_false = evaluate_condition(&TrigCondition::NotPre, &base_ctx(1, false, false));
    assert_eq!(not_pre_false.as_ref().map(|o| o.triggered), Ok(true));
}

#[test]
fn probability_is_deterministic_and_bounded() {
    let roll_a = deterministic_roll_percent(2027, 3, 7, 1);
    let roll_b = deterministic_roll_percent(2027, 3, 7, 1);
    let roll_c = deterministic_roll_percent(2028, 3, 7, 1);
    assert_eq!(roll_a, roll_b);
    assert!(roll_a < 100);
    assert!(roll_c < 100);

    let zero_out = evaluate_condition(
        &TrigCondition::Probability { percent: 0 },
        &base_ctx(1, false, false),
    );
    assert_eq!(zero_out.as_ref().map(|o| o.triggered), Ok(false));

    let full_out = evaluate_condition(
        &TrigCondition::Probability { percent: 100 },
        &base_ctx(1, false, false),
    );
    assert_eq!(full_out.as_ref().map(|o| o.triggered), Ok(true));

    let invalid_out = evaluate_condition(
        &TrigCondition::Probability { percent: 101 },
        &base_ctx(1, false, false),
    );
    assert!(matches!(
        invalid_out,
        Err(StepTrigError::InvalidProbability { percent: 101 })
    ));
}

#[test]
fn euclid_hits_and_rotation_work() {
    let tresillo = compute_euclid_hits(8, 3, 0);
    assert_eq!(
        tresillo,
        Ok(vec![true, false, false, true, false, false, true, false])
    );

    let rotated = compute_euclid_hits(8, 3, 1);
    assert_eq!(
        rotated,
        Ok(vec![false, true, false, false, true, false, false, true])
    );

    let cfg = EuclidConfig::new(8, 3, 0);
    assert!(cfg.is_ok());
    if let Ok(c) = cfg {
        assert_eq!(c.density_bps(), Ok(3750));
        assert_eq!(c.active_step_indices(), Ok(BTreeSet::from([0, 3, 6])));
    }

    assert!(matches!(
        EuclidConfig::new(0, 0, 0),
        Err(StepTrigError::InvalidEuclidParams {
            steps: 0,
            pulses: 0
        })
    ));
    assert!(matches!(
        EuclidConfig::new(4, 5, 0),
        Err(StepTrigError::InvalidEuclidParams {
            steps: 4,
            pulses: 5
        })
    ));
}

#[test]
fn composite_conditions_all_and_any() {
    let all_cond = TrigCondition::All(vec![
        TrigCondition::Ratio {
            numerator: 2,
            denominator: 2,
        },
        TrigCondition::Fill,
    ]);
    assert_eq!(
        evaluate_condition(&all_cond, &base_ctx(2, true, false)).map(|o| o.triggered),
        Ok(true)
    );
    assert_eq!(
        evaluate_condition(&all_cond, &base_ctx(2, false, false)).map(|o| o.triggered),
        Ok(false)
    );

    let any_cond = TrigCondition::Any(vec![TrigCondition::First, TrigCondition::Fill]);
    assert_eq!(
        evaluate_condition(&any_cond, &base_ctx(1, false, false)).map(|o| o.triggered),
        Ok(true)
    );
    assert_eq!(
        evaluate_condition(&any_cond, &base_ctx(2, true, false)).map(|o| o.triggered),
        Ok(true)
    );
    assert_eq!(
        evaluate_condition(&any_cond, &base_ctx(2, false, false)).map(|o| o.triggered),
        Ok(false)
    );

    assert!(matches!(
        TrigCondition::All(vec![]).validate(),
        Err(StepTrigError::InvalidCompositeCondition)
    ));
}

#[test]
fn expand_bars_tracks_ratio_fill_pre_and_euclid_stats() {
    let mut pattern = PatternTrigSpec::new("鼓组四小节循环", 8, 8, 777);
    pattern.pre_link_mode = PreLinkMode::ResetEachCycle;
    pattern.fill_branch = FillBranchMode::EveryNthBar {
        interval: 4,
        offset: 3,
    };
    pattern.euclid = EuclidConfig::new(8, 3, 0).ok();

    let mut step0 = StepTriggerSpec::new(0, 1, 36, 110, TrigCondition::Always);
    step0.euclid_gated = true;
    assert_eq!(pattern.add_step(step0), Ok(()));

    let step1 = StepTriggerSpec::new(1, 1, 38, 100, TrigCondition::Pre);
    assert_eq!(pattern.add_step(step1), Ok(()));

    let mut step2 = StepTriggerSpec::new(2, 1, 42, 80, TrigCondition::Fill);
    step2.fill_velocity_override = Some(124);
    step2.fill_note_override = Some(46);
    assert_eq!(pattern.add_step(step2), Ok(()));

    let step3 = StepTriggerSpec::new(
        3,
        1,
        36,
        95,
        TrigCondition::NotRatio {
            numerator: 1,
            denominator: 2,
        },
    );
    assert_eq!(pattern.add_step(step3), Ok(()));

    let mut step4 = StepTriggerSpec::new(4, 1, 40, 90, TrigCondition::Always);
    step4.euclid_gated = true;
    assert_eq!(pattern.add_step(step4), Ok(()));

    let report_res = pattern.expand_bars(4);
    assert!(report_res.is_ok());
    let Ok(report) = report_res else {
        return;
    };

    assert_eq!(report.bars_expanded, 4);
    assert_eq!(report.total_cycles, 4);
    assert_eq!(report.fill_bars, BTreeSet::from([4]));
    assert_eq!(report.active_euclid_steps, BTreeSet::from([0, 3, 6]));
    assert_eq!(report.total_evaluated, 20);
    assert_eq!(report.total_triggered, 11);
    assert_eq!(report.overall_trigger_rate_bps, 5500);

    let bar4_fill_events: Vec<_> = report
        .events_for_bar(4)
        .into_iter()
        .filter(|e| e.step_index == 2 && e.triggered)
        .collect();
    assert_eq!(bar4_fill_events.len(), 1);
    assert_eq!(bar4_fill_events[0].note, 46);
    assert_eq!(bar4_fill_events[0].velocity, 124);

    let lane = report.per_lane_stats.get(&1);
    assert!(lane.is_some());
    if let Some(stats) = lane {
        assert_eq!(stats.evaluated_count, 20);
        assert_eq!(stats.triggered_count, 11);
        assert_eq!(stats.euclid_muted_count, 4);
        assert_eq!(stats.ratio_skipped_count, 2);
        assert_eq!(stats.fill_triggered_count, 4);
        assert_eq!(stats.per_step_triggers.get(&0), Some(&4));
        assert_eq!(stats.per_step_triggers.get(&1), Some(&4));
        assert_eq!(stats.per_step_triggers.get(&2), Some(&1));
        assert_eq!(stats.per_step_triggers.get(&3), Some(&2));
        assert_eq!(stats.per_step_triggers.get(&4), None);
    }

    let second = pattern.expand_bars(4);
    assert_eq!(second, Ok(report));
}

#[test]
fn carry_across_cycles_pre_link_works() {
    let mut pattern = PatternTrigSpec::new("跨循环联动", 4, 4, 1);
    pattern.pre_link_mode = PreLinkMode::CarryAcrossCycles;

    assert_eq!(
        pattern.add_step(StepTriggerSpec::new(0, 2, 60, 100, TrigCondition::Pre)),
        Ok(())
    );
    assert_eq!(
        pattern.add_step(StepTriggerSpec::new(3, 2, 62, 100, TrigCondition::Always)),
        Ok(())
    );

    let report_res = pattern.expand_bars(2);
    assert!(report_res.is_ok());
    let Ok(report) = report_res else {
        return;
    };

    let bar1_step0 = report
        .events
        .iter()
        .find(|e| e.bar_index == 1 && e.step_index == 0);
    let bar2_step0 = report
        .events
        .iter()
        .find(|e| e.bar_index == 2 && e.step_index == 0);
    assert_eq!(bar1_step0.map(|e| e.triggered), Some(false));
    assert_eq!(bar2_step0.map(|e| e.triggered), Some(true));
}

#[test]
fn error_messages_are_chinese_and_validation_catches_bad_inputs() {
    let mut pattern = PatternTrigSpec::new("", 4, 4, 1);
    assert!(matches!(
        pattern.validate(),
        Err(StepTrigError::EmptyPatternId)
    ));
    pattern.pattern_id = "测试".to_string();
    assert!(matches!(
        pattern.validate(),
        Err(StepTrigError::EmptyPattern)
    ));

    let err_msg = StepTrigError::InvalidRatio {
        numerator: 3,
        denominator: 2,
    }
    .to_string();
    assert!(err_msg.contains("分频循环比"));

    let empty_fill = FillBranchMode::BarSet(BTreeSet::new()).validate();
    assert_eq!(empty_fill, Err(StepTrigError::EmptyFillBars));

    let bad_step = StepTriggerSpec::new(9, 1, 60, 100, TrigCondition::Always);
    assert!(matches!(
        pattern.add_step(bad_step),
        Err(StepTrigError::StepIndexOutOfBounds {
            step_index: 9,
            total_steps: 4
        })
    ));
}
