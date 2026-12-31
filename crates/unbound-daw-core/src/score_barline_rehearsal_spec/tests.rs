use super::{
    BarlineRehearsalError, BarlineSpec, BarlineStyle, NavigationMarker, NavigationMarkerKind,
    RehearsalMark, RehearsalMarkStyle, SCORE_BARLINE_REHEARSAL_SPEC_KEY,
    SCORE_BARLINE_REHEARSAL_SPEC_VERSION, ScoreNavigationPlan, VoltaEnding,
};

fn make_plan(total: u32) -> Result<ScoreNavigationPlan, BarlineRehearsalError> {
    ScoreNavigationPlan::new(total)
}

#[test]
fn spec_constants_and_styles_match_musicxml_names() {
    assert_eq!(
        SCORE_BARLINE_REHEARSAL_SPEC_KEY,
        "score_barline_rehearsal_spec_v1"
    );
    assert_eq!(SCORE_BARLINE_REHEARSAL_SPEC_VERSION, 1);
    assert_eq!(BarlineStyle::Regular.as_musicxml_style(), "regular");
    assert_eq!(BarlineStyle::Double.as_musicxml_style(), "light-light");
    assert_eq!(BarlineStyle::Final.as_musicxml_style(), "light-heavy");
    assert_eq!(BarlineStyle::RepeatStart.as_musicxml_style(), "heavy-light");
    assert_eq!(BarlineStyle::RepeatBoth.as_musicxml_style(), "heavy-heavy");
    assert!(BarlineStyle::RepeatStart.is_repeat_start());
    assert!(BarlineStyle::RepeatEnd.is_repeat_end());
    assert!(BarlineStyle::RepeatBoth.is_repeat_start());
    assert!(BarlineStyle::RepeatBoth.is_repeat_end());
}

#[test]
fn simple_repeat_expands_twice() -> Result<(), BarlineRehearsalError> {
    let mut plan = make_plan(4)?;
    plan.set_barline(BarlineSpec::repeat_start(2))?;
    plan.set_barline(BarlineSpec::repeat_end(3, 2))?;
    plan.set_barline(BarlineSpec::final_bar(4))?;

    let seq = plan.expand_playback_sequence()?;
    let measures: Vec<u32> = seq.steps.iter().map(|step| step.measure).collect();
    assert_eq!(measures, vec![1, 2, 3, 2, 3, 4]);
    assert!(!seq.terminated_by_fine);
    assert_eq!(seq.total_played_measures(), 6);
    Ok(())
}

#[test]
fn repeat_three_times_and_volta_endings() -> Result<(), BarlineRehearsalError> {
    let mut plan = make_plan(5)?;
    plan.set_barline(BarlineSpec::repeat_start(1))?;
    plan.set_barline(BarlineSpec::repeat_end(3, 3))?;
    plan.add_ending(VoltaEnding::new(1, 3, 3, &[1, 2], "1., 2.", false))?;
    plan.add_ending(VoltaEnding::new(2, 4, 4, &[3], "3.", true))?;
    plan.set_barline(BarlineSpec::final_bar(5))?;

    let seq = plan.expand_playback_sequence()?;
    let measures: Vec<u32> = seq.steps.iter().map(|step| step.measure).collect();
    assert_eq!(measures, vec![1, 2, 3, 1, 2, 3, 1, 2, 4, 5]);
    Ok(())
}

#[test]
fn da_capo_al_fine_stops_at_fine_on_return() -> Result<(), BarlineRehearsalError> {
    let mut plan = make_plan(4)?;
    plan.add_marker(NavigationMarker {
        measure: 2,
        kind: NavigationMarkerKind::Fine,
        symbol_id: 0,
        only_on_repeat: false,
    })?;
    plan.add_marker(NavigationMarker {
        measure: 4,
        kind: NavigationMarkerKind::DaCapoAlFine,
        symbol_id: 0,
        only_on_repeat: false,
    })?;

    let seq = plan.expand_playback_sequence()?;
    let measures: Vec<u32> = seq.steps.iter().map(|step| step.measure).collect();
    assert_eq!(measures, vec![1, 2, 3, 4, 1, 2]);
    assert!(seq.terminated_by_fine);
    Ok(())
}

#[test]
fn dal_segno_al_coda_jumps_through_segno_to_coda() -> Result<(), BarlineRehearsalError> {
    let mut plan = make_plan(6)?;
    plan.add_marker(NavigationMarker {
        measure: 2,
        kind: NavigationMarkerKind::Segno,
        symbol_id: 1,
        only_on_repeat: false,
    })?;
    plan.add_marker(NavigationMarker {
        measure: 3,
        kind: NavigationMarkerKind::ToCoda,
        symbol_id: 1,
        only_on_repeat: false,
    })?;
    plan.add_marker(NavigationMarker {
        measure: 4,
        kind: NavigationMarkerKind::DalSegnoAlCoda,
        symbol_id: 1,
        only_on_repeat: false,
    })?;
    plan.add_marker(NavigationMarker {
        measure: 5,
        kind: NavigationMarkerKind::Coda,
        symbol_id: 1,
        only_on_repeat: false,
    })?;

    let seq = plan.expand_playback_sequence()?;
    let measures: Vec<u32> = seq.steps.iter().map(|step| step.measure).collect();
    assert_eq!(measures, vec![1, 2, 3, 4, 2, 3, 5, 6]);
    assert!(!seq.terminated_by_fine);
    assert_eq!(seq.first_step_for_measure(5), Some(6));
    Ok(())
}

#[test]
fn rehearsal_mark_navigation_and_label_formatting() -> Result<(), BarlineRehearsalError> {
    assert_eq!(
        ScoreNavigationPlan::format_rehearsal_label(0, RehearsalMarkStyle::Letter, 1),
        "A"
    );
    assert_eq!(
        ScoreNavigationPlan::format_rehearsal_label(25, RehearsalMarkStyle::Letter, 1),
        "Z"
    );
    assert_eq!(
        ScoreNavigationPlan::format_rehearsal_label(26, RehearsalMarkStyle::Letter, 1),
        "AA"
    );
    assert_eq!(
        ScoreNavigationPlan::format_rehearsal_label(2, RehearsalMarkStyle::Number, 12),
        "3"
    );
    assert_eq!(
        ScoreNavigationPlan::format_rehearsal_label(0, RehearsalMarkStyle::MeasureNumber, 17),
        "17"
    );

    let mut plan = make_plan(24)?;
    plan.add_rehearsal_mark(RehearsalMark {
        measure: 1,
        label: String::from("A"),
        style: RehearsalMarkStyle::Letter,
        enclosure_box: true,
        description: String::from("引子"),
    })?;
    plan.add_rehearsal_mark(RehearsalMark {
        measure: 9,
        label: String::from("B"),
        style: RehearsalMarkStyle::Letter,
        enclosure_box: true,
        description: String::from("主歌"),
    })?;
    plan.add_rehearsal_mark(RehearsalMark {
        measure: 17,
        label: String::from("C"),
        style: RehearsalMarkStyle::Letter,
        enclosure_box: true,
        description: String::from("副歌"),
    })?;

    assert_eq!(plan.jump_to_rehearsal_label("B"), Some(9));
    assert_eq!(plan.jump_to_rehearsal_label("Z"), None);
    assert_eq!(plan.prev_rehearsal_mark(12).map(|m| m.measure), Some(9));
    assert_eq!(plan.next_rehearsal_mark(9).map(|m| m.measure), Some(17));
    assert!(plan.prev_rehearsal_mark(1).is_none());
    assert!(plan.next_rehearsal_mark(17).is_none());

    let seq = plan.expand_playback_sequence()?;
    assert_eq!(seq.first_step_for_rehearsal("C"), Some(16));
    Ok(())
}

#[test]
fn validation_errors_return_simplified_chinese_messages() -> Result<(), BarlineRehearsalError> {
    let invalid_count = ScoreNavigationPlan::new(0);
    assert!(
        invalid_count
            .as_ref()
            .err()
            .is_some_and(|err| err.to_string().contains("小节总数无效"))
    );

    let mut plan = make_plan(8)?;
    let bad_repeat = plan.set_barline(BarlineSpec::repeat_end(4, 1));
    assert!(
        bad_repeat
            .err()
            .is_some_and(|err| err.to_string().contains("反复次数无效"))
    );

    plan.add_ending(VoltaEnding::new(1, 2, 4, &[1], "1.", false))?;
    let overlap = plan.add_ending(VoltaEnding::new(2, 4, 6, &[2], "2.", true));
    assert!(
        overlap
            .err()
            .is_some_and(|err| err.to_string().contains("反复房子区间存在重叠"))
    );

    plan.add_marker(NavigationMarker {
        measure: 8,
        kind: NavigationMarkerKind::DalSegnoAlFine,
        symbol_id: 9,
        only_on_repeat: false,
    })?;
    let missing_target = plan.validate();
    assert!(
        missing_target
            .err()
            .is_some_and(|err| err.to_string().contains("缺少对应目标记号"))
    );
    Ok(())
}

#[test]
fn musicxml_barline_summary_reports_repeat_ending_and_rehearsal()
-> Result<(), BarlineRehearsalError> {
    let mut plan = make_plan(8)?;
    plan.set_barline(BarlineSpec::repeat_both(4, 3))?;
    plan.add_ending(VoltaEnding::new(1, 4, 4, &[1], "1.", true))?;
    plan.add_rehearsal_mark(RehearsalMark {
        measure: 4,
        label: String::from("B"),
        style: RehearsalMarkStyle::Letter,
        enclosure_box: true,
        description: String::from("过渡段"),
    })?;

    let summary = plan.musicxml_barline_summary(4);
    assert_eq!(summary.measure, 4);
    assert!(summary.left_repeat_forward);
    assert!(summary.right_repeat_backward);
    assert_eq!(summary.repeat_times, Some(3));
    assert_eq!(summary.ending_start.as_deref(), Some("1."));
    assert_eq!(summary.ending_stop.as_deref(), Some("1."));
    assert!(summary.ending_discontinue);
    assert_eq!(summary.rehearsal_label.as_deref(), Some("B"));
    Ok(())
}
