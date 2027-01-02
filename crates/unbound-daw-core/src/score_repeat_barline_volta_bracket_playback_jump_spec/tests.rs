use super::*;

#[test]
fn linear_score_without_repeats() -> Result<(), VoltaBracketSpecError> {
    let plan = VoltaJumpPlan::new(4)?;
    let summary = plan.expand_playback_timeline()?;
    let seq: Vec<u32> = summary.steps.iter().map(|s| s.measure_number).collect();
    assert_eq!(seq, vec![1, 2, 3, 4]);
    assert_eq!(summary.original_measures, 4);
    assert_eq!(summary.expanded_measures, 4);
    assert_eq!(summary.total_jumps, 0);
    assert!(summary.unvisited_measures.is_empty());
    assert_eq!(summary.barline_styles.get(&4), Some(&BarlineStyle::Final));
    Ok(())
}

#[test]
fn simple_explicit_repeat() -> Result<(), VoltaBracketSpecError> {
    let mut plan = VoltaJumpPlan::new(4)?;
    plan.add_repeat_barline(RepeatBarline::start_only(1))?;
    plan.add_repeat_barline(RepeatBarline::end_only(4, 2))?;
    let summary = plan.expand_playback_timeline()?;
    let seq: Vec<u32> = summary.steps.iter().map(|s| s.measure_number).collect();
    assert_eq!(seq, vec![1, 2, 3, 4, 1, 2, 3, 4]);
    assert_eq!(summary.backward_jumps, 1);
    assert_eq!(summary.volta_skips, 0);
    assert_eq!(
        summary.barline_styles.get(&1),
        Some(&BarlineStyle::RepeatStart)
    );
    assert_eq!(
        summary.barline_styles.get(&4),
        Some(&BarlineStyle::RepeatEnd)
    );
    Ok(())
}

#[test]
fn implicit_start_repeat_jumps_to_bar_one() -> Result<(), VoltaBracketSpecError> {
    let mut plan = VoltaJumpPlan::new(4)?;
    plan.add_repeat_barline(RepeatBarline::end_only(3, 2))?;
    let summary = plan.expand_playback_timeline()?;
    let seq: Vec<u32> = summary.steps.iter().map(|s| s.measure_number).collect();
    assert_eq!(seq, vec![1, 2, 3, 1, 2, 3, 4]);
    assert_eq!(summary.backward_jumps, 1);
    Ok(())
}

#[test]
fn classic_volta_first_and_second_ending() -> Result<(), VoltaBracketSpecError> {
    let mut plan = VoltaJumpPlan::new(6)?;
    plan.add_repeat_barline(RepeatBarline::start_only(1))?;
    plan.add_repeat_barline(RepeatBarline::end_only(4, 2))?;
    plan.add_volta_bracket(VoltaBracket::new(1, 4, 4, &[1], false, false))?;
    plan.add_volta_bracket(VoltaBracket::new(2, 5, 5, &[2], true, true))?;

    let summary = plan.expand_playback_timeline()?;
    let seq: Vec<u32> = summary.steps.iter().map(|s| s.measure_number).collect();
    assert_eq!(seq, vec![1, 2, 3, 4, 1, 2, 3, 5, 6]);
    assert_eq!(summary.backward_jumps, 1);
    assert_eq!(summary.volta_skips, 1);
    assert_eq!(summary.total_jumps, 2);
    assert!(summary.unvisited_measures.is_empty());
    assert_eq!(map_playback_index_to_measure(&summary, 7), Some(5));
    assert_eq!(
        find_all_playback_indices_for_measure(&summary, 2),
        vec![1, 5]
    );
    assert_eq!(find_all_playback_indices_for_measure(&summary, 4), vec![3]);
    assert_eq!(find_all_playback_indices_for_measure(&summary, 5), vec![7]);
    Ok(())
}

#[test]
fn multi_pass_volta_one_two_and_three() -> Result<(), VoltaBracketSpecError> {
    let mut plan = VoltaJumpPlan::new(5)?;
    plan.add_repeat_barline(RepeatBarline::start_only(1))?;
    plan.add_repeat_barline(RepeatBarline::end_only(3, 3))?;
    plan.add_volta_bracket(VoltaBracket::new(10, 3, 3, &[1, 2], false, false))?;
    plan.add_volta_bracket(VoltaBracket::new(20, 4, 4, &[3], true, true))?;

    let summary = plan.expand_playback_timeline()?;
    let seq: Vec<u32> = summary.steps.iter().map(|s| s.measure_number).collect();
    assert_eq!(seq, vec![1, 2, 3, 1, 2, 3, 1, 2, 4, 5]);
    assert_eq!(summary.backward_jumps, 2);
    assert_eq!(summary.volta_skips, 1);

    let mut passes = BTreeSet::new();
    passes.insert(1);
    passes.insert(2);
    assert_eq!(format_volta_label(&passes), "1., 2.");
    Ok(())
}

#[test]
fn nested_repeats_reset_inner_counter() -> Result<(), VoltaBracketSpecError> {
    let mut plan = VoltaJumpPlan::new(4)?;
    plan.add_repeat_barline(RepeatBarline::start_only(1))?;
    plan.add_repeat_barline(RepeatBarline::start_only(2))?;
    plan.add_repeat_barline(RepeatBarline::end_only(3, 2))?;
    plan.add_repeat_barline(RepeatBarline::end_only(4, 2))?;

    let summary = plan.expand_playback_timeline()?;
    let seq: Vec<u32> = summary.steps.iter().map(|s| s.measure_number).collect();
    assert_eq!(seq, vec![1, 2, 3, 2, 3, 4, 1, 2, 3, 2, 3, 4]);
    assert_eq!(summary.expanded_measures, 12);
    Ok(())
}

#[test]
fn reject_empty_score_and_invalid_bounds() -> Result<(), VoltaBracketSpecError> {
    assert_eq!(
        VoltaJumpPlan::new(0),
        Err(VoltaBracketSpecError::EmptyScore)
    );
    let mut plan = VoltaJumpPlan::new(4)?;
    assert_eq!(
        plan.add_repeat_barline(RepeatBarline::end_only(5, 2)),
        Err(VoltaBracketSpecError::BarOutOfRange {
            bar: 5,
            measure_count: 4
        })
    );
    assert_eq!(
        plan.add_repeat_barline(RepeatBarline::end_only(2, 1)),
        Err(VoltaBracketSpecError::InvalidRepeatCount { bar: 2, count: 1 })
    );
    assert_eq!(
        plan.add_volta_bracket(VoltaBracket::new(1, 3, 2, &[1], false, false)),
        Err(VoltaBracketSpecError::InvalidVoltaRange {
            volta_id: 1,
            start_bar: 3,
            end_bar: 2
        })
    );
    assert_eq!(
        plan.add_volta_bracket(VoltaBracket::new(2, 2, 3, &[], false, false)),
        Err(VoltaBracketSpecError::EmptyVoltaPasses { volta_id: 2 })
    );
    Ok(())
}

#[test]
fn reject_overlapping_and_conflicting_voltas() -> Result<(), VoltaBracketSpecError> {
    let mut plan = VoltaJumpPlan::new(6)?;
    plan.add_volta_bracket(VoltaBracket::new(1, 2, 3, &[1], false, false))?;
    assert_eq!(
        plan.add_volta_bracket(VoltaBracket::new(2, 3, 4, &[2], false, false)),
        Err(VoltaBracketSpecError::OverlappingVoltaBrackets {
            first_id: 1,
            second_id: 2,
            bar: 3
        })
    );

    plan.add_volta_bracket(VoltaBracket::new(2, 4, 5, &[1], false, false))?;
    assert_eq!(
        plan.validate(),
        Err(VoltaBracketSpecError::ConflictingVoltaPass {
            first_id: 1,
            second_id: 2,
            pass: 1
        })
    );
    Ok(())
}

#[test]
fn max_expanded_bars_guard_triggers() -> Result<(), VoltaBracketSpecError> {
    let mut plan = VoltaJumpPlan::new(4)?;
    plan.set_max_expanded_bars(5)?;
    plan.add_repeat_barline(RepeatBarline::start_only(1))?;
    plan.add_repeat_barline(RepeatBarline::end_only(4, 3))?;
    assert_eq!(
        plan.expand_playback_timeline(),
        Err(VoltaBracketSpecError::MaxExpandedBarsExceeded { limit: 5 })
    );
    Ok(())
}

#[test]
fn chinese_error_messages_verified() {
    let msg = VoltaBracketSpecError::EmptyScore.to_string();
    assert!(msg.contains("乐谱小节数"));
    let msg2 = VoltaBracketSpecError::MaxExpandedBarsExceeded { limit: 100 }.to_string();
    assert!(msg2.contains("100"));
    assert!(msg2.contains("上限"));
}
