use super::*;

fn base_step(step_index: usize) -> ProbabilityStep {
    ProbabilityStep {
        step_index,
        enabled: true,
        pitch: 36,
        velocity: 100,
        probability_permille: 1_000,
        condition: TrigCondition::Always,
        ratchet_count: 1,
        ratchet_curve: RatchetCurve::Flat,
        gate_permille: 800,
        micro_offset_ticks: 0,
    }
}

fn base_pattern(steps: Vec<ProbabilityStep>) -> PatternProbSpec {
    PatternProbSpec {
        lane_id: 7,
        step_count: 16,
        step_duration_ticks: 240,
        swing_permille: 500,
        humanize_timing_ticks: 0,
        humanize_velocity_amount: 0,
        seed: 2026_1231,
        steps,
    }
}

#[test]
fn validate_pattern_rejects_invalid_inputs_in_chinese() {
    let mut bad_count = base_pattern(vec![]);
    bad_count.step_count = 0;
    let err = validate_pattern(&bad_count).err();
    assert!(matches!(
        err,
        Some(StepSeqProbError::InvalidPatternStepCount { step_count: 0 })
    ));
    assert!(err.is_some_and(|e| e.to_string().contains("步进总数无效")));

    let mut bad_step = base_step(0);
    bad_step.probability_permille = 1_001;
    let err = validate_pattern(&base_pattern(vec![bad_step])).err();
    assert!(matches!(
        err,
        Some(StepSeqProbError::InvalidProbabilityPermille { value: 1_001 })
    ));
    assert!(err.is_some_and(|e| e.to_string().contains("触发概率千分比无效")));

    let mut bad_ratchet = base_step(0);
    bad_ratchet.ratchet_count = 17;
    let err = validate_pattern(&base_pattern(vec![bad_ratchet])).err();
    assert!(matches!(
        err,
        Some(StepSeqProbError::InvalidRatchetCount { count: 17 })
    ));
    assert!(err.is_some_and(|e| e.to_string().contains("连击次数无效")));

    let mut bad_offset = base_step(0);
    bad_offset.micro_offset_ticks = 481;
    let err = validate_pattern(&base_pattern(vec![bad_offset])).err();
    assert!(matches!(
        err,
        Some(StepSeqProbError::InvalidMicroOffsetTicks {
            offset: 481,
            max_abs: 480
        })
    ));
    assert!(err.is_some_and(|e| e.to_string().contains("微偏移无效")));

    let dup = base_pattern(vec![base_step(2), base_step(2)]);
    let err = validate_pattern(&dup).err();
    assert!(matches!(
        err,
        Some(StepSeqProbError::DuplicateStepIndex { step_index: 2 })
    ));
    assert!(err.is_some_and(|e| e.to_string().contains("步进索引重复")));
}

#[test]
fn trig_conditions_match_fill_first_and_ratio() {
    assert_eq!(TrigCondition::Always.matches(0, false), Ok(true));
    assert_eq!(TrigCondition::Fill.matches(0, false), Ok(false));
    assert_eq!(TrigCondition::Fill.matches(0, true), Ok(true));
    assert_eq!(TrigCondition::NotFill.matches(0, true), Ok(false));
    assert_eq!(TrigCondition::First.matches(0, false), Ok(true));
    assert_eq!(TrigCondition::First.matches(1, false), Ok(false));
    assert_eq!(TrigCondition::NotFirst.matches(0, false), Ok(false));
    assert_eq!(TrigCondition::NotFirst.matches(1, false), Ok(true));

    let ratio = TrigCondition::Ratio { hit: 2, period: 4 };
    assert_eq!(ratio.matches(0, false), Ok(false));
    assert_eq!(ratio.matches(1, false), Ok(true));
    assert_eq!(ratio.matches(2, false), Ok(false));
    assert_eq!(ratio.matches(5, false), Ok(true));

    let bad = TrigCondition::Ratio { hit: 5, period: 4 };
    assert!(bad.matches(0, false).is_err());
}

#[test]
fn probability_hits_are_deterministic_and_respect_bounds() {
    assert_eq!(probability_hits(1, 2, 3, 4, 0), Ok(false));
    assert_eq!(probability_hits(1, 2, 3, 4, 1_000), Ok(true));
    assert!(probability_hits(1, 2, 3, 4, 1_001).is_err());

    let mut hits_a = 0usize;
    let mut hits_b = 0usize;
    for loop_index in 0..200 {
        let a = probability_hits(42, 9, 5, loop_index, 500);
        let b = probability_hits(42, 9, 5, loop_index, 500);
        assert_eq!(a, b);
        if a == Ok(true) {
            hits_a += 1;
        }
        if b == Ok(true) {
            hits_b += 1;
        }
    }
    assert_eq!(hits_a, hits_b);
    assert!(hits_a > 60 && hits_a < 140);
}

#[test]
fn ratchet_subdivides_step_duration_and_applies_velocity_curves() {
    let mut step = base_step(4);
    step.ratchet_count = 3;
    step.ratchet_curve = RatchetCurve::Decay;
    step.gate_permille = 500;
    step.velocity = 120;

    let mut spec = base_pattern(vec![step]);
    spec.step_duration_ticks = 242;

    let report = match evaluate_pattern(&spec, 1, false) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(report.summary.emitted_events, 3);
    assert_eq!(report.events[0].start_tick, 968);
    assert_eq!(report.events[1].start_tick, 1_049);
    assert_eq!(report.events[2].start_tick, 1_130);
    assert_eq!(report.events[0].duration_ticks, 40);
    assert_eq!(report.events[2].duration_ticks, 40);
    assert!(report.events[0].velocity > report.events[1].velocity);
    assert!(report.events[1].velocity > report.events[2].velocity);

    assert!(
        RatchetCurve::Crescendo.velocity_for(120, 0, 4)
            < RatchetCurve::Crescendo.velocity_for(120, 3, 4)
    );
    assert!(
        RatchetCurve::AccentFirst.velocity_for(100, 0, 4)
            > RatchetCurve::AccentFirst.velocity_for(100, 1, 4)
    );
    assert!(
        RatchetCurve::AccentLast.velocity_for(100, 3, 4)
            > RatchetCurve::AccentLast.velocity_for(100, 0, 4)
    );
}

#[test]
fn micro_offset_and_swing_shift_start_tick_with_zero_floor() {
    let mut step0 = base_step(0);
    step0.micro_offset_ticks = -120;
    let step1 = base_step(1);

    let mut spec = base_pattern(vec![step0, step1]);
    spec.swing_permille = 600;

    let report = match evaluate_pattern(&spec, 1, false) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(report.summary.clamped_start_count, 1);
    assert_eq!(report.events[0].step_index, 0);
    assert_eq!(report.events[0].start_tick, 0);
    assert_eq!(report.events[0].applied_swing_ticks, 0);

    assert_eq!(report.events[1].step_index, 1);
    assert_eq!(report.events[1].applied_swing_ticks, 48);
    assert_eq!(report.events[1].start_tick, 288);
}

#[test]
fn humanize_and_summary_counts_are_reproducible() {
    let mut s0 = base_step(0);
    s0.condition = TrigCondition::Ratio { hit: 1, period: 2 };
    let mut s4 = base_step(4);
    s4.ratchet_count = 2;
    let mut s8 = base_step(8);
    s8.enabled = false;

    let mut spec = base_pattern(vec![s4, s0, s8]);
    spec.humanize_timing_ticks = 20;
    spec.humanize_velocity_amount = 10;

    let r1 = match evaluate_pattern(&spec, 4, false) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    let r2 = match evaluate_pattern(&spec, 4, false) {
        Ok(r) => r,
        Err(e) => return assert!(false, "{e}"),
    };
    assert_eq!(r1, r2);
    assert_eq!(r1.summary.candidate_steps, 8);
    assert_eq!(r1.summary.condition_skipped, 2);
    assert_eq!(r1.summary.triggered_steps, 6);
    assert_eq!(r1.summary.emitted_events, 10);

    let counts = summarize_step_trigger_counts(&r1);
    assert_eq!(counts.get(&0).copied(), Some(2));
    assert_eq!(counts.get(&4).copied(), Some(4));
    assert_eq!(counts.get(&8).copied(), None);

    let zero_loops = evaluate_pattern(&spec, 0, false).err();
    assert!(matches!(
        zero_loops,
        Some(StepSeqProbError::InvalidLoopCount { loop_count: 0 })
    ));
}
