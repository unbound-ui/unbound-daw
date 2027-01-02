use super::{
    JumpAnchorKind, JumpDirectiveKind, JumpRepeatPolicy, RepeatJumpSpecError,
    RepeatVoltaJumpScoreSpec, VoltaBracketSpec,
};
use std::collections::BTreeSet;

fn pass_set(values: &[u8]) -> BTreeSet<u8> {
    values.iter().copied().collect()
}

#[test]
fn simple_linear_score_expands_in_order() -> Result<(), RepeatJumpSpecError> {
    let spec = RepeatVoltaJumpScoreSpec::new(4);
    let plan = spec.expand_playback()?;
    assert_eq!(plan.measure_order(), vec![1, 2, 3, 4]);
    assert_eq!(plan.total_repeat_jumps, 0);
    assert_eq!(plan.total_volta_skips, 0);
    assert!(!plan.stopped_at_fine);
    assert!(!plan.entered_coda);
    Ok(())
}

#[test]
fn repeat_without_explicit_start_repeats_from_measure_one() -> Result<(), RepeatJumpSpecError> {
    let mut spec = RepeatVoltaJumpScoreSpec::new(4);
    spec.annotation_mut(3).end_repeat_passes = Some(2);
    let plan = spec.expand_playback()?;
    assert_eq!(plan.measure_order(), vec![1, 2, 3, 1, 2, 3, 4]);
    assert_eq!(plan.total_repeat_jumps, 1);
    Ok(())
}

#[test]
fn back_to_back_repeats_expand_correctly() -> Result<(), RepeatJumpSpecError> {
    let mut spec = RepeatVoltaJumpScoreSpec::new(4);
    spec.annotation_mut(1).starts_repeat = true;
    spec.annotation_mut(2).end_repeat_passes = Some(2);
    spec.annotation_mut(3).starts_repeat = true;
    spec.annotation_mut(4).end_repeat_passes = Some(2);
    let plan = spec.expand_playback()?;
    assert_eq!(plan.measure_order(), vec![1, 2, 1, 2, 3, 4, 3, 4]);
    assert_eq!(plan.total_repeat_jumps, 2);
    Ok(())
}

#[test]
fn shared_barline_repeat_end_and_start_supported() -> Result<(), RepeatJumpSpecError> {
    let mut spec = RepeatVoltaJumpScoreSpec::new(4);
    spec.annotation_mut(2).end_repeat_passes = Some(2);
    spec.annotation_mut(3).starts_repeat = true;
    spec.annotation_mut(4).end_repeat_passes = Some(2);
    let plan = spec.expand_playback()?;
    assert_eq!(plan.measure_order(), vec![1, 2, 1, 2, 3, 4, 3, 4]);
    Ok(())
}

#[test]
fn volta_first_and_second_endings_expand() -> Result<(), RepeatJumpSpecError> {
    let mut spec = RepeatVoltaJumpScoreSpec::new(5);
    spec.annotation_mut(2).starts_repeat = true;
    spec.annotation_mut(3).end_repeat_passes = Some(2);
    spec.voltas
        .push(VoltaBracketSpec::new(3, 3, pass_set(&[1])));
    spec.voltas
        .push(VoltaBracketSpec::new(4, 4, pass_set(&[2])));
    let plan = spec.expand_playback()?;
    assert_eq!(plan.measure_order(), vec![1, 2, 3, 2, 4, 5]);
    assert_eq!(plan.total_repeat_jumps, 1);
    assert_eq!(plan.total_volta_skips, 1);
    Ok(())
}

#[test]
fn three_pass_volta_bracket_expands() -> Result<(), RepeatJumpSpecError> {
    let mut spec = RepeatVoltaJumpScoreSpec::new(5);
    spec.annotation_mut(1).starts_repeat = true;
    spec.annotation_mut(3).end_repeat_passes = Some(3);
    spec.voltas
        .push(VoltaBracketSpec::new(3, 3, pass_set(&[1, 2])));
    spec.voltas
        .push(VoltaBracketSpec::new(4, 4, pass_set(&[3])));
    let plan = spec.expand_playback()?;
    assert_eq!(plan.measure_order(), vec![1, 2, 3, 1, 2, 3, 1, 2, 4, 5]);
    assert_eq!(plan.total_repeat_jumps, 2);
    assert_eq!(plan.total_volta_skips, 1);
    assert_eq!(spec.voltas[0].label, "1. 2.");
    Ok(())
}

#[test]
fn da_capo_al_fine_stops_at_fine_after_jump() -> Result<(), RepeatJumpSpecError> {
    let mut spec = RepeatVoltaJumpScoreSpec::new(4);
    spec.annotation_mut(2).anchors.insert(JumpAnchorKind::Fine);
    spec.annotation_mut(4).jump_directive = Some(JumpDirectiveKind::DaCapoAlFine);
    let plan = spec.expand_playback()?;
    assert_eq!(plan.measure_order(), vec![1, 2, 3, 4, 1, 2]);
    assert!(plan.stopped_at_fine);
    assert!(!plan.entered_coda);
    Ok(())
}

#[test]
fn ds_al_coda_with_repeat_and_volta_skips_repeat_on_jump() -> Result<(), RepeatJumpSpecError> {
    let mut spec = RepeatVoltaJumpScoreSpec::new(8);
    spec.annotation_mut(2).anchors.insert(JumpAnchorKind::Segno);
    spec.annotation_mut(2).starts_repeat = true;
    spec.annotation_mut(4).end_repeat_passes = Some(2);
    spec.voltas
        .push(VoltaBracketSpec::new(4, 4, pass_set(&[1])));
    spec.voltas
        .push(VoltaBracketSpec::new(5, 5, pass_set(&[2])));
    spec.annotation_mut(5).jump_directive = Some(JumpDirectiveKind::ToCoda);
    spec.annotation_mut(7).jump_directive = Some(JumpDirectiveKind::DalSegnoAlCoda);
    spec.annotation_mut(8).anchors.insert(JumpAnchorKind::Coda);
    let plan = spec.expand_playback()?;
    assert_eq!(
        plan.measure_order(),
        vec![1, 2, 3, 4, 2, 3, 5, 6, 7, 2, 3, 5, 8]
    );
    assert!(plan.entered_coda);
    assert!(!plan.stopped_at_fine);
    assert_eq!(plan.total_repeat_jumps, 1);
    assert_eq!(plan.total_volta_skips, 2);
    Ok(())
}

#[test]
fn ds_al_coda_honors_repeat_when_policy_enabled() -> Result<(), RepeatJumpSpecError> {
    let mut spec = RepeatVoltaJumpScoreSpec::new(6);
    spec.jump_policy = JumpRepeatPolicy::HonorRepeatsOnJump;
    spec.annotation_mut(2).anchors.insert(JumpAnchorKind::Segno);
    spec.annotation_mut(2).starts_repeat = true;
    spec.annotation_mut(3).end_repeat_passes = Some(2);
    spec.annotation_mut(4).jump_directive = Some(JumpDirectiveKind::ToCoda);
    spec.annotation_mut(5).jump_directive = Some(JumpDirectiveKind::DalSegnoAlCoda);
    spec.annotation_mut(6).anchors.insert(JumpAnchorKind::Coda);
    let plan = spec.expand_playback()?;
    assert_eq!(
        plan.measure_order(),
        vec![1, 2, 3, 2, 3, 4, 5, 2, 3, 2, 3, 4, 6]
    );
    assert_eq!(plan.total_repeat_jumps, 2);
    assert!(plan.entered_coda);
    Ok(())
}

#[test]
fn validation_rejects_empty_and_overlapping_and_missing_anchors() {
    let empty = RepeatVoltaJumpScoreSpec::new(0);
    assert_eq!(
        empty.validate(),
        Err(RepeatJumpSpecError::EmptyMeasureSequence)
    );

    let mut nested = RepeatVoltaJumpScoreSpec::new(4);
    nested.annotation_mut(1).starts_repeat = true;
    nested.annotation_mut(2).starts_repeat = true;
    assert_eq!(
        nested.validate(),
        Err(RepeatJumpSpecError::NestedRepeatNotAllowed { measure: 2 })
    );

    let mut unclosed = RepeatVoltaJumpScoreSpec::new(4);
    unclosed.annotation_mut(2).starts_repeat = true;
    assert_eq!(
        unclosed.validate(),
        Err(RepeatJumpSpecError::UnclosedRepeatStart { measure: 2 })
    );

    let mut overlap = RepeatVoltaJumpScoreSpec::new(4);
    overlap
        .voltas
        .push(VoltaBracketSpec::new(2, 3, pass_set(&[1])));
    overlap
        .voltas
        .push(VoltaBracketSpec::new(3, 4, pass_set(&[1, 2])));
    assert_eq!(
        overlap.validate(),
        Err(RepeatJumpSpecError::OverlappingVoltaBracket {
            measure: 3,
            pass: 1,
        })
    );

    let mut missing_segno = RepeatVoltaJumpScoreSpec::new(4);
    missing_segno.annotation_mut(4).jump_directive = Some(JumpDirectiveKind::DalSegno);
    assert_eq!(
        missing_segno.validate(),
        Err(RepeatJumpSpecError::MissingJumpAnchor {
            anchor: "Segno",
            measure: 4,
        })
    );

    let mut missing_coda = RepeatVoltaJumpScoreSpec::new(4);
    missing_coda.annotation_mut(2).jump_directive = Some(JumpDirectiveKind::ToCoda);
    missing_coda.annotation_mut(4).jump_directive = Some(JumpDirectiveKind::DaCapoAlCoda);
    assert_eq!(
        missing_coda.validate(),
        Err(RepeatJumpSpecError::MissingJumpAnchor {
            anchor: "Coda",
            measure: 4,
        })
    );

    let mut forward_segno = RepeatVoltaJumpScoreSpec::new(4);
    forward_segno
        .annotation_mut(4)
        .anchors
        .insert(JumpAnchorKind::Segno);
    forward_segno.annotation_mut(2).jump_directive = Some(JumpDirectiveKind::DalSegno);
    assert_eq!(
        forward_segno.validate(),
        Err(RepeatJumpSpecError::InvalidJumpTargetOrder {
            from_measure: 2,
            target_measure: 4,
            directive: "D.S.",
        })
    );
}

#[test]
fn step_limit_stops_excessive_expansion() {
    let mut spec = RepeatVoltaJumpScoreSpec::new(4);
    spec.max_expansion_steps = 3;
    let res = spec.expand_playback();
    assert_eq!(
        res,
        Err(RepeatJumpSpecError::ExpansionStepLimitExceeded { limit: 3 })
    );
}

#[test]
fn error_messages_are_simplified_chinese() {
    let msg = RepeatJumpSpecError::ExpansionStepLimitExceeded { limit: 16 }.to_string();
    assert!(msg.contains("演奏展开步数超过安全上限"));
    assert!(msg.contains("16"));
}
