use super::{
    JumpDirectiveKind, JumpMarkerKind, RepeatBarline, RepeatJumpError, ScoreRepeatTimelineSpec,
    compute_expanded_duration_ticks, format_volta_label,
};
use std::collections::{BTreeMap, BTreeSet};

fn measure_numbers(plan: &super::PlaybackExpansionPlan) -> Vec<u32> {
    plan.steps.iter().map(|s| s.measure_number).collect()
}

#[test]
fn simple_linear_no_repeats() -> Result<(), String> {
    let spec = ScoreRepeatTimelineSpec::new(4).map_err(|e| e.to_string())?;
    let plan = spec.expand_playback_order().map_err(|e| e.to_string())?;
    assert_eq!(measure_numbers(&plan), vec![1, 2, 3, 4]);
    assert_eq!(plan.total_expanded_measures, 4);
    assert_eq!(plan.repeat_count, 0);
    assert_eq!(plan.jump_count, 0);
    assert!(!plan.coda_entered);
    assert!(!plan.stopped_at_fine);
    Ok(())
}

#[test]
fn simple_repeat_section_two_passes() -> Result<(), String> {
    let mut spec = ScoreRepeatTimelineSpec::new(6).map_err(|e| e.to_string())?;
    spec.add_repeat_section(2, 4, 2)
        .map_err(|e| e.to_string())?;
    let plan = spec.expand_playback_order().map_err(|e| e.to_string())?;
    assert_eq!(measure_numbers(&plan), vec![1, 2, 3, 4, 2, 3, 4, 5, 6]);
    assert_eq!(plan.repeat_count, 1);
    let barlines = spec.measure_barline_map();
    assert_eq!(barlines.get(&2), Some(&RepeatBarline::Start));
    assert_eq!(
        barlines.get(&4),
        Some(&RepeatBarline::End { repeat_count: 2 })
    );
    Ok(())
}

#[test]
fn volta_first_and_second_endings() -> Result<(), String> {
    let mut spec = ScoreRepeatTimelineSpec::new(4).map_err(|e| e.to_string())?;
    spec.add_repeat_section(1, 4, 2)
        .map_err(|e| e.to_string())?;
    let mut pass_one = BTreeSet::new();
    pass_one.insert(1);
    let mut pass_two = BTreeSet::new();
    pass_two.insert(2);
    spec.add_volta_bracket(3, 3, pass_one, String::new(), false)
        .map_err(|e| e.to_string())?;
    spec.add_volta_bracket(4, 4, pass_two, String::new(), true)
        .map_err(|e| e.to_string())?;
    let plan = spec.expand_playback_order().map_err(|e| e.to_string())?;
    assert_eq!(measure_numbers(&plan), vec![1, 2, 3, 1, 2, 4]);
    assert_eq!(plan.steps[2].volta_label.as_deref(), Some("1."));
    assert_eq!(plan.steps[5].volta_label.as_deref(), Some("2."));
    assert_eq!(plan.repeat_count, 1);
    Ok(())
}

#[test]
fn volta_three_passes_grouped_first_and_second() -> Result<(), String> {
    let mut spec = ScoreRepeatTimelineSpec::new(4).map_err(|e| e.to_string())?;
    spec.add_repeat_section(1, 4, 3)
        .map_err(|e| e.to_string())?;
    let mut pass_group = BTreeSet::new();
    pass_group.insert(1);
    pass_group.insert(2);
    let mut pass_three = BTreeSet::new();
    pass_three.insert(3);
    assert_eq!(format_volta_label(&pass_group, false), "1, 2.");
    spec.add_volta_bracket(3, 3, pass_group, String::new(), false)
        .map_err(|e| e.to_string())?;
    spec.add_volta_bracket(4, 4, pass_three, String::new(), true)
        .map_err(|e| e.to_string())?;
    let plan = spec.expand_playback_order().map_err(|e| e.to_string())?;
    assert_eq!(measure_numbers(&plan), vec![1, 2, 3, 1, 2, 3, 1, 2, 4]);
    assert_eq!(plan.repeat_count, 2);
    Ok(())
}

#[test]
fn da_capo_al_coda_expansion() -> Result<(), String> {
    let mut spec = ScoreRepeatTimelineSpec::new(8).map_err(|e| e.to_string())?;
    spec.set_marker(JumpMarkerKind::ToCoda, 4)
        .map_err(|e| e.to_string())?;
    spec.set_marker(JumpMarkerKind::Coda, 7)
        .map_err(|e| e.to_string())?;
    spec.add_jump_directive(6, JumpDirectiveKind::DaCapoAlCoda, true)
        .map_err(|e| e.to_string())?;
    let plan = spec.expand_playback_order().map_err(|e| e.to_string())?;
    assert_eq!(
        measure_numbers(&plan),
        vec![1, 2, 3, 4, 5, 6, 1, 2, 3, 4, 7, 8]
    );
    assert!(plan.coda_entered);
    assert_eq!(plan.jump_count, 2);
    assert!(!plan.stopped_at_fine);
    Ok(())
}

#[test]
fn dal_segno_al_fine_expansion() -> Result<(), String> {
    let mut spec = ScoreRepeatTimelineSpec::new(6).map_err(|e| e.to_string())?;
    spec.set_marker(JumpMarkerKind::Segno, 2)
        .map_err(|e| e.to_string())?;
    spec.set_marker(JumpMarkerKind::Fine, 4)
        .map_err(|e| e.to_string())?;
    spec.add_jump_directive(6, JumpDirectiveKind::DalSegnoAlFine, true)
        .map_err(|e| e.to_string())?;
    let plan = spec.expand_playback_order().map_err(|e| e.to_string())?;
    assert_eq!(measure_numbers(&plan), vec![1, 2, 3, 4, 5, 6, 2, 3, 4]);
    assert!(plan.stopped_at_fine);
    assert!(!plan.coda_entered);
    assert_eq!(plan.jump_count, 1);
    Ok(())
}

#[test]
fn dal_segno_al_coda_skips_repeat_after_jump() -> Result<(), String> {
    let mut spec = ScoreRepeatTimelineSpec::new(8).map_err(|e| e.to_string())?;
    spec.add_repeat_section(2, 4, 2)
        .map_err(|e| e.to_string())?;
    spec.set_marker(JumpMarkerKind::Segno, 2)
        .map_err(|e| e.to_string())?;
    spec.set_marker(JumpMarkerKind::ToCoda, 4)
        .map_err(|e| e.to_string())?;
    spec.set_marker(JumpMarkerKind::Coda, 7)
        .map_err(|e| e.to_string())?;
    spec.add_jump_directive(6, JumpDirectiveKind::DalSegnoAlCoda, true)
        .map_err(|e| e.to_string())?;
    let plan = spec.expand_playback_order().map_err(|e| e.to_string())?;
    assert_eq!(
        measure_numbers(&plan),
        vec![1, 2, 3, 4, 2, 3, 4, 5, 6, 2, 3, 4, 7, 8]
    );
    assert!(plan.coda_entered);
    assert_eq!(plan.repeat_count, 1);
    Ok(())
}

#[test]
fn duration_ticks_computation() -> Result<(), String> {
    let mut spec = ScoreRepeatTimelineSpec::new(3).map_err(|e| e.to_string())?;
    spec.add_repeat_section(1, 2, 2)
        .map_err(|e| e.to_string())?;
    let plan = spec.expand_playback_order().map_err(|e| e.to_string())?;
    let mut ticks = BTreeMap::new();
    ticks.insert(1, 1920);
    ticks.insert(3, 2880);
    let total = compute_expanded_duration_ticks(&plan, &ticks, 3840);
    assert_eq!(total, 1920 + 3840 + 1920 + 3840 + 2880);
    Ok(())
}

#[test]
fn validation_rejects_missing_and_invalid_specs() {
    assert_eq!(
        ScoreRepeatTimelineSpec::new(0),
        Err(RepeatJumpError::EmptyMeasureSequence)
    );

    let mut bad_coda = match ScoreRepeatTimelineSpec::new(6) {
        Ok(s) => s,
        Err(_) => return,
    };
    let _ = bad_coda.set_marker(JumpMarkerKind::ToCoda, 5);
    let _ = bad_coda.set_marker(JumpMarkerKind::Coda, 3);
    assert_eq!(
        bad_coda.validate(),
        Err(RepeatJumpError::InvalidCodaOrder {
            to_coda_measure: 5,
            coda_measure: 3,
        })
    );

    let mut missing_segno = match ScoreRepeatTimelineSpec::new(4) {
        Ok(s) => s,
        Err(_) => return,
    };
    let _ = missing_segno.add_jump_directive(4, JumpDirectiveKind::DalSegno, true);
    assert_eq!(
        missing_segno.validate(),
        Err(RepeatJumpError::MissingMarker {
            kind: JumpMarkerKind::Segno,
        })
    );
}
