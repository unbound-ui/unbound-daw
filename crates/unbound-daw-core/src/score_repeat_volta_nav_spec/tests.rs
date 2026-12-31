use super::*;

fn measures_with_ticks(count: u32, ticks: u64) -> Vec<MeasureNavSpec> {
    (1..=count)
        .map(|i| MeasureNavSpec::simple(i, ticks))
        .collect()
}

fn source_seq(map: &ExpandedPlaybackMap) -> Vec<u32> {
    map.steps.iter().map(|s| s.source_measure).collect()
}

#[test]
fn linear_expansion_without_repeats() {
    let input = NavScoreInput::new(measures_with_ticks(4, 3840));
    let map = expand_playback_map(&input);
    assert!(map.is_ok());
    let Ok(map) = map else { return };
    assert_eq!(source_seq(&map), vec![1, 2, 3, 4]);
    assert_eq!(map.total_ticks, 15360);
    assert!(!map.has_jumps());
    assert!(!map.did_stop_at_fine);
    assert!(map.validate_monotonic_ticks().is_ok());
}

#[test]
fn simple_repeat_barline_plays_twice() {
    let mut ms = measures_with_ticks(4, 1920);
    ms[0].repeat_barline = RepeatBarline::Start;
    ms[2].repeat_barline = RepeatBarline::End { times: 2 };
    let input = NavScoreInput::new(ms);
    let Ok(map) = expand_playback_map(&input) else {
        assert!(false);
        return;
    };
    assert_eq!(source_seq(&map), vec![1, 2, 3, 1, 2, 3, 4]);
    assert_eq!(map.total_ticks, 7 * 1920);
    assert_eq!(map.expanded_indices_for_source(2), &[1, 4]);
    assert_eq!(map.ticks_for_visit(2, 2), Some((4 * 1920, 1920)));
    assert_eq!(map.ticks_for_visit(2, 3), None);
    assert!(map.validate_monotonic_ticks().is_ok());
}

#[test]
fn repeat_end_without_start_jumps_to_beginning() {
    let mut ms = measures_with_ticks(3, 1000);
    ms[1].repeat_barline = RepeatBarline::End { times: 2 };
    let input = NavScoreInput::new(ms);
    let Ok(map) = expand_playback_map(&input) else {
        assert!(false);
        return;
    };
    assert_eq!(source_seq(&map), vec![1, 2, 1, 2, 3]);
    assert_eq!(map.total_ticks, 5000);
}

#[test]
fn start_and_end_barline_chains_two_sections() {
    let mut ms = measures_with_ticks(4, 1000);
    ms[0].repeat_barline = RepeatBarline::Start;
    ms[1].repeat_barline = RepeatBarline::StartAndEnd { end_times: 2 };
    ms[3].repeat_barline = RepeatBarline::End { times: 2 };
    let input = NavScoreInput::new(ms);
    let Ok(map) = expand_playback_map(&input) else {
        assert!(false);
        return;
    };
    assert_eq!(source_seq(&map), vec![1, 2, 1, 2, 3, 4, 2, 3, 4]);
    assert_eq!(map.total_ticks, 9000);
}

#[test]
fn volta_first_and_second_endings() {
    let mut ms = measures_with_ticks(4, 1000);
    ms[0].repeat_barline = RepeatBarline::Start;
    ms[1].repeat_barline = RepeatBarline::End { times: 2 };
    let mut input = NavScoreInput::new(ms);
    let mut p1 = BTreeSet::new();
    p1.insert(1);
    let mut p2 = BTreeSet::new();
    p2.insert(2);
    input.voltas.push(VoltaBracket::new(2, 2, p1));
    input.voltas.push(VoltaBracket::new(3, 3, p2));
    let Ok(map) = expand_playback_map(&input) else {
        assert!(false);
        return;
    };
    assert_eq!(source_seq(&map), vec![1, 2, 1, 3, 4]);
    assert_eq!(map.total_ticks, 5000);
    assert!(
        map.jump_events
            .iter()
            .any(|e| e.kind == JumpEventKind::VoltaSkip)
    );
}

#[test]
fn volta_multi_pass_one_two_and_three() {
    let mut ms = measures_with_ticks(4, 500);
    ms[0].repeat_barline = RepeatBarline::Start;
    ms[1].repeat_barline = RepeatBarline::End { times: 3 };
    let mut input = NavScoreInput::new(ms);
    let mut p12 = BTreeSet::new();
    p12.insert(1);
    p12.insert(2);
    let mut p3 = BTreeSet::new();
    p3.insert(3);
    input.voltas.push(VoltaBracket::new(2, 2, p12));
    input.voltas.push(VoltaBracket::new(3, 3, p3));
    let Ok(map) = expand_playback_map(&input) else {
        assert!(false);
        return;
    };
    assert_eq!(source_seq(&map), vec![1, 2, 1, 2, 1, 3, 4]);
    assert_eq!(map.total_ticks, 3500);
}

#[test]
fn da_capo_al_fine_stops_at_fine() {
    let mut ms = measures_with_ticks(4, 1000);
    ms[1].anchors.insert(AnchorKind::Fine);
    ms[3].jump = Some(JumpKind::DaCapoAlFine);
    let input = NavScoreInput::new(ms);
    let Ok(map) = expand_playback_map(&input) else {
        assert!(false);
        return;
    };
    assert_eq!(source_seq(&map), vec![1, 2, 3, 4, 1, 2]);
    assert!(map.did_stop_at_fine);
    assert_eq!(map.total_ticks, 6000);
    assert!(
        map.jump_events
            .iter()
            .any(|e| e.kind == JumpEventKind::FineStop)
    );
}

#[test]
fn dal_segno_al_coda_jumps_cleanly() {
    let mut ms = measures_with_ticks(6, 1000);
    ms[1].anchors.insert(AnchorKind::Segno);
    ms[2].jump = Some(JumpKind::ToCoda);
    ms[3].jump = Some(JumpKind::DalSegnoAlCoda);
    ms[4].anchors.insert(AnchorKind::Coda);
    let input = NavScoreInput::new(ms);
    let Ok(map) = expand_playback_map(&input) else {
        assert!(false);
        return;
    };
    assert_eq!(source_seq(&map), vec![1, 2, 3, 4, 2, 3, 5, 6]);
    assert_eq!(map.total_ticks, 8000);
    assert!(
        map.jump_events
            .iter()
            .any(|e| e.kind == JumpEventKind::DalSegno)
    );
    assert!(
        map.jump_events
            .iter()
            .any(|e| e.kind == JumpEventKind::ToCoda)
    );
}

#[test]
fn repeat_policy_skip_vs_play_on_dc() {
    let mut ms = measures_with_ticks(4, 1000);
    ms[0].repeat_barline = RepeatBarline::Start;
    ms[1].repeat_barline = RepeatBarline::End { times: 2 };
    ms[2].anchors.insert(AnchorKind::Fine);
    ms[3].jump = Some(JumpKind::DaCapoAlFine);

    let mut skip_input = NavScoreInput::new(ms.clone());
    skip_input.repeat_policy = RepeatPolicy::SkipRepeatsOnJump;
    let Ok(skip_map) = expand_playback_map(&skip_input) else {
        assert!(false);
        return;
    };
    assert_eq!(source_seq(&skip_map), vec![1, 2, 1, 2, 3, 4, 1, 2, 3]);

    let mut play_input = NavScoreInput::new(ms);
    play_input.repeat_policy = RepeatPolicy::PlayRepeatsOnJump;
    let Ok(play_map) = expand_playback_map(&play_input) else {
        assert!(false);
        return;
    };
    assert_eq!(play_map.total_measures_played, 11);
    assert_eq!(source_seq(&play_map), vec![1, 2, 1, 2, 3, 4, 1, 2, 1, 2, 3]);
}

#[test]
fn step_at_tick_lookup() {
    let input = NavScoreInput::new(measures_with_ticks(3, 1000));
    let Ok(map) = expand_playback_map(&input) else {
        assert!(false);
        return;
    };
    assert_eq!(map.step_at_tick(0).map(|s| s.source_measure), Some(1));
    assert_eq!(map.step_at_tick(999).map(|s| s.source_measure), Some(1));
    assert_eq!(map.step_at_tick(1000).map(|s| s.source_measure), Some(2));
    assert_eq!(map.step_at_tick(2500).map(|s| s.source_measure), Some(3));
    assert!(map.step_at_tick(3000).is_none());
}

#[test]
fn validation_errors_are_simplified_chinese() {
    let empty_err = validate_nav_input(&NavScoreInput::new(Vec::new()));
    assert!(matches!(empty_err, Err(NavError::EmptyMeasureList)));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("小节列表"));
    }

    let mut dup_ms = measures_with_ticks(2, 1000);
    dup_ms[1].measure_index = 1;
    let dup_err = validate_nav_input(&NavScoreInput::new(dup_ms));
    assert!(matches!(
        dup_err,
        Err(NavError::DuplicateMeasureIndex { .. })
    ));

    let mut bad_rep = measures_with_ticks(2, 1000);
    bad_rep[0].repeat_barline = RepeatBarline::End { times: 1 };
    let rep_err = validate_nav_input(&NavScoreInput::new(bad_rep));
    assert!(matches!(rep_err, Err(NavError::InvalidRepeatCount { .. })));

    let mut ds_no_segno = measures_with_ticks(2, 1000);
    ds_no_segno[1].jump = Some(JumpKind::DalSegno);
    let ds_err = validate_nav_input(&NavScoreInput::new(ds_no_segno));
    assert!(matches!(ds_err, Err(NavError::MissingAnchor { .. })));
}

#[test]
fn step_limit_guard_triggers_cleanly() {
    let mut ms = measures_with_ticks(2, 1000);
    ms[1].repeat_barline = RepeatBarline::End { times: 10 };
    let mut input = NavScoreInput::new(ms);
    input.max_expanded_steps = 5;
    let err = expand_playback_map(&input);
    assert!(matches!(
        err,
        Err(NavError::StepLimitExceeded { max_steps: 5 })
    ));
}
