use super::{
    GraceBorrowRatio, GraceNoteEntry, GraceNoteKind, GraceNoteStealSpecError, GracePlacement,
    GraceStealPolicy, GraceTiePolicy, PrincipalNoteSpan, TieRole, choose_appoggiatura_ratio,
    resolve_grace_steal_time, split_dotted_duration, validate_policy, verify_plan_invariants,
};

fn make_grace(
    id: u64,
    pitch_midi: u8,
    kind: GraceNoteKind,
    placement: GracePlacement,
) -> GraceNoteEntry {
    GraceNoteEntry {
        id,
        pitch_midi,
        velocity: 92,
        kind,
        placement,
        slashed: kind == GraceNoteKind::Acciaccatura,
    }
}

fn make_principal(duration_ticks: u64, dot_count: u8, tie_role: TieRole) -> PrincipalNoteSpan {
    PrincipalNoteSpan {
        note_id: 100,
        start_tick: 960,
        duration_ticks,
        dot_count,
        tie_role,
        prev_note_id: Some(99),
        prev_note_duration_ticks: 960,
        voice_index: 1,
    }
}

#[test]
fn appoggiatura_binary_steals_half_on_beat() -> Result<(), GraceNoteStealSpecError> {
    let policy = GraceStealPolicy::default();
    let principal = make_principal(960, 0, TieRole::None);
    let graces = [make_grace(
        1,
        64,
        GraceNoteKind::Appoggiatura,
        GracePlacement::OnBeat,
    )];
    let plan = resolve_grace_steal_time(&principal, &graces, &policy)?;
    assert_eq!(plan.total_stolen_ticks, 480);
    assert_eq!(plan.principal_resolved_start_tick, 1440);
    assert_eq!(plan.principal_resolved_duration_ticks, 480);
    assert_eq!(plan.grace_notes[0].start_tick, 960);
    assert_eq!(plan.grace_notes[0].duration_ticks, 480);
    assert_eq!(plan.grace_notes[0].borrowed_from_note_id, 100);
    assert!(plan.grace_by_id.contains_key(&1));
    assert!(plan.used_voice_indices.contains(&1));
    verify_plan_invariants(&plan)?;
    Ok(())
}

#[test]
fn appoggiatura_dotted_and_double_dotted_ratios() -> Result<(), GraceNoteStealSpecError> {
    let policy = GraceStealPolicy::default();
    assert_eq!(
        choose_appoggiatura_ratio(0, &policy),
        Ok(GraceBorrowRatio::binary_appoggiatura())
    );
    assert_eq!(
        choose_appoggiatura_ratio(1, &policy),
        Ok(GraceBorrowRatio::dotted_appoggiatura())
    );
    assert_eq!(
        choose_appoggiatura_ratio(2, &policy),
        Ok(GraceBorrowRatio::double_dotted_appoggiatura())
    );
    assert_eq!(
        choose_appoggiatura_ratio(4, &policy),
        Err(GraceNoteStealSpecError::UnsupportedDotCount { dot_count: 4 })
    );

    let principal = make_principal(1440, 1, TieRole::None);
    let graces = [make_grace(
        10,
        67,
        GraceNoteKind::Appoggiatura,
        GracePlacement::OnBeat,
    )];
    let plan = resolve_grace_steal_time(&principal, &graces, &policy)?;
    assert_eq!(plan.total_stolen_ticks, 960);
    assert_eq!(plan.principal_resolved_duration_ticks, 480);
    assert_eq!(plan.dotted_split_segments.len(), 2);
    assert_eq!(
        plan.dotted_split_segments[0].duration_ticks + plan.dotted_split_segments[1].duration_ticks,
        480
    );
    Ok(())
}

#[test]
fn acciaccatura_pre_beat_steals_from_previous_note() -> Result<(), GraceNoteStealSpecError> {
    let policy = GraceStealPolicy::default();
    let principal = make_principal(960, 0, TieRole::None);
    let graces = [
        make_grace(21, 60, GraceNoteKind::Acciaccatura, GracePlacement::PreBeat),
        make_grace(22, 62, GraceNoteKind::Acciaccatura, GracePlacement::PreBeat),
    ];
    let plan = resolve_grace_steal_time(&principal, &graces, &policy)?;
    assert_eq!(plan.total_stolen_ticks, 240);
    assert_eq!(plan.prev_note_original_duration_ticks, Some(960));
    assert_eq!(plan.prev_note_adjusted_duration_ticks, Some(720));
    assert_eq!(plan.principal_resolved_start_tick, 960);
    assert_eq!(plan.principal_resolved_duration_ticks, 960);
    assert_eq!(plan.grace_notes[0].start_tick, 720);
    assert_eq!(plan.grace_notes[0].duration_ticks, 120);
    assert_eq!(plan.grace_notes[1].start_tick, 840);
    assert_eq!(plan.grace_notes[1].duration_ticks, 120);
    assert_eq!(plan.grace_notes[0].borrowed_from_note_id, 99);
    Ok(())
}

#[test]
fn dotted_split_conserves_exact_ticks_across_dot_counts() -> Result<(), GraceNoteStealSpecError> {
    let s1 = split_dotted_duration(0, 720, 1)?;
    assert_eq!(s1.len(), 2);
    assert_eq!(s1[0].duration_ticks, 480);
    assert_eq!(s1[1].duration_ticks, 240);
    assert!(s1[0].is_tied_to_next);
    assert!(!s1[1].is_tied_to_next);

    let s2 = split_dotted_duration(100, 700, 2)?;
    assert_eq!(s2.len(), 3);
    assert_eq!(s2[0].duration_ticks, 400);
    assert_eq!(s2[1].duration_ticks, 200);
    assert_eq!(s2[2].duration_ticks, 100);

    let s3 = split_dotted_duration(200, 1500, 3)?;
    assert_eq!(s3.len(), 4);
    assert_eq!(
        s3.iter().fold(0u64, |acc, seg| acc + seg.duration_ticks),
        1500
    );
    Ok(())
}

#[test]
fn tie_avoidance_policies_behave_as_specified() -> Result<(), GraceNoteStealSpecError> {
    let principal = make_principal(960, 0, TieRole::Stop);
    let graces = [make_grace(
        5,
        65,
        GraceNoteKind::Appoggiatura,
        GracePlacement::OnBeat,
    )];

    let strict_policy = GraceStealPolicy {
        tie_policy: GraceTiePolicy::AvoidGraceIntoTie,
        ..GraceStealPolicy::default()
    };
    assert_eq!(
        resolve_grace_steal_time(&principal, &graces, &strict_policy),
        Err(GraceNoteStealSpecError::TieCollision {
            note_id: 100,
            tie_role: TieRole::Stop,
        })
    );

    let preserve_policy = GraceStealPolicy {
        tie_policy: GraceTiePolicy::PreservePrincipalTie,
        ..GraceStealPolicy::default()
    };
    let preserve_plan = resolve_grace_steal_time(&principal, &graces, &preserve_policy)?;
    assert_eq!(preserve_plan.tie_avoidance_records.len(), 1);
    assert!(preserve_plan.tie_avoidance_records[0].avoided_tie_overlap);
    assert_eq!(
        preserve_plan.tie_avoidance_records[0].slur_clearance_sp_hundredths,
        60
    );

    let slur_policy = GraceStealPolicy {
        tie_policy: GraceTiePolicy::SlurOverGraceGroup,
        ..GraceStealPolicy::default()
    };
    let slur_plan = resolve_grace_steal_time(&principal, &graces, &slur_policy)?;
    assert_eq!(
        slur_plan.tie_avoidance_records[0].slur_clearance_sp_hundredths,
        70
    );
    Ok(())
}

#[test]
fn validation_rejects_invalid_inputs_in_chinese() {
    let bad_ratio = GraceBorrowRatio::new(3, 3);
    assert!(bad_ratio.is_err());
    if let Err(err) = bad_ratio {
        assert!(err.to_string().contains("无效的倚音时值借用比例"));
    }

    let bad_policy = GraceStealPolicy {
        ppq: 0,
        ..GraceStealPolicy::default()
    };
    assert!(validate_policy(&bad_policy).is_err());

    let policy = GraceStealPolicy::default();
    let mut principal = make_principal(960, 0, TieRole::None);
    principal.prev_note_id = None;
    let graces = [make_grace(
        1,
        60,
        GraceNoteKind::Acciaccatura,
        GracePlacement::PreBeat,
    )];
    assert_eq!(
        resolve_grace_steal_time(&principal, &graces, &policy),
        Err(GraceNoteStealSpecError::MissingPreviousNoteForPreBeat { note_id: 100 })
    );

    let mixed = [
        make_grace(1, 60, GraceNoteKind::Acciaccatura, GracePlacement::PreBeat),
        make_grace(2, 62, GraceNoteKind::Acciaccatura, GracePlacement::OnBeat),
    ];
    let principal_with_prev = make_principal(960, 0, TieRole::None);
    assert_eq!(
        resolve_grace_steal_time(&principal_with_prev, &mixed, &policy),
        Err(GraceNoteStealSpecError::MixedGracePlacement { note_id: 100 })
    );
}

#[test]
fn insufficient_borrow_source_and_underflow_are_rejected() {
    let policy = GraceStealPolicy::default();
    let tiny = make_principal(80, 0, TieRole::None);
    let graces = [make_grace(
        1,
        64,
        GraceNoteKind::Appoggiatura,
        GracePlacement::OnBeat,
    )];
    assert!(matches!(
        resolve_grace_steal_time(&tiny, &graces, &policy),
        Err(GraceNoteStealSpecError::InsufficientBorrowSource { .. })
    ));

    let mut at_zero = make_principal(960, 0, TieRole::None);
    at_zero.start_tick = 10;
    let pre_grace = [make_grace(
        1,
        64,
        GraceNoteKind::Acciaccatura,
        GracePlacement::PreBeat,
    )];
    assert!(matches!(
        resolve_grace_steal_time(&at_zero, &pre_grace, &policy),
        Err(GraceNoteStealSpecError::PrincipalStartUnderflow { .. })
    ));
}
