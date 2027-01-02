use super::{
    ArticulationCombinationPolicy, ArticulationGateError, ArticulationGateProfile,
    ArticulationGateSpec, ArticulationMark, NoteArticulationInput,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_note(
    note_id: u64,
    start_tick: u64,
    nominal_duration_ticks: u64,
    base_velocity: u8,
    marks: &[ArticulationMark],
) -> NoteArticulationInput {
    let mut set = BTreeSet::new();
    for mark in marks {
        set.insert(*mark);
    }
    NoteArticulationInput {
        note_id,
        start_tick,
        nominal_duration_ticks,
        base_velocity,
        marks: set,
    }
}

#[test]
fn standard_spec_is_valid_and_has_all_core_marks() -> Result<(), ArticulationGateError> {
    let spec = ArticulationGateSpec::standard_960();
    spec.validate()?;
    assert_eq!(spec.ppq(), 960);
    assert_eq!(spec.min_velocity(), 1);
    assert_eq!(spec.max_velocity(), 127);
    assert!(spec.profile(ArticulationMark::Staccato).is_some());
    assert!(spec.profile(ArticulationMark::Tenuto).is_some());
    assert!(spec.profile(ArticulationMark::Accent).is_some());
    assert!(spec.profile(ArticulationMark::Marcato).is_some());
    Ok(())
}

#[test]
fn staccato_tenuto_accent_marcato_single_mark_gates() -> Result<(), ArticulationGateError> {
    let spec = ArticulationGateSpec::standard_960();

    let staccato = spec.resolve_note(
        &make_note(1, 0, 960, 80, &[ArticulationMark::Staccato]),
        ArticulationCombinationPolicy::PortatoBlend,
    )?;
    assert_eq!(staccato.gated_duration_ticks, 480);
    assert_eq!(staccato.shortened_ticks, 480);
    assert_eq!(staccato.resolved_velocity, 80);
    assert_eq!(staccato.velocity_delta, 0);

    let tenuto = spec.resolve_note(
        &make_note(2, 960, 960, 80, &[ArticulationMark::Tenuto]),
        ArticulationCombinationPolicy::PortatoBlend,
    )?;
    assert_eq!(tenuto.gated_duration_ticks, 941);
    assert_eq!(tenuto.shortened_ticks, 19);
    assert_eq!(tenuto.resolved_velocity, 87);
    assert_eq!(tenuto.velocity_delta, 7);

    let accent = spec.resolve_note(
        &make_note(3, 1920, 960, 80, &[ArticulationMark::Accent]),
        ArticulationCombinationPolicy::PortatoBlend,
    )?;
    assert_eq!(accent.gated_duration_ticks, 845);
    assert_eq!(accent.shortened_ticks, 115);
    assert_eq!(accent.resolved_velocity, 104);
    assert_eq!(accent.velocity_delta, 24);

    let marcato = spec.resolve_note(
        &make_note(4, 2880, 960, 80, &[ArticulationMark::Marcato]),
        ArticulationCombinationPolicy::PortatoBlend,
    )?;
    assert_eq!(marcato.gated_duration_ticks, 691);
    assert_eq!(marcato.shortened_ticks, 269);
    assert_eq!(marcato.resolved_velocity, 120);
    assert_eq!(marcato.velocity_delta, 40);

    assert!(staccato.gated_duration_ticks < marcato.gated_duration_ticks);
    assert!(marcato.gated_duration_ticks < accent.gated_duration_ticks);
    assert!(accent.gated_duration_ticks < tenuto.gated_duration_ticks);
    assert!(marcato.resolved_velocity > accent.resolved_velocity);
    assert!(accent.resolved_velocity > tenuto.resolved_velocity);
    Ok(())
}

#[test]
fn combined_staccato_tenuto_respects_policy() -> Result<(), ArticulationGateError> {
    let spec = ArticulationGateSpec::standard_960();
    let note = make_note(
        10,
        0,
        960,
        70,
        &[ArticulationMark::Staccato, ArticulationMark::Tenuto],
    );

    let portato = spec.resolve_note(&note, ArticulationCombinationPolicy::PortatoBlend)?;
    assert!((portato.applied_gate_ratio - 0.74).abs() < 1e-9);
    assert_eq!(portato.gated_duration_ticks, 710);

    let shortest = spec.resolve_note(&note, ArticulationCombinationPolicy::ShortestGateWins)?;
    assert_eq!(shortest.gated_duration_ticks, 480);

    let longest = spec.resolve_note(&note, ArticulationCombinationPolicy::LongestGateWins)?;
    assert_eq!(longest.gated_duration_ticks, 941);

    let rejected = spec.resolve_note(
        &note,
        ArticulationCombinationPolicy::RejectStaccatoTenutoConflict,
    );
    assert!(matches!(
        rejected,
        Err(ArticulationGateError::ConflictingMarks {
            note_id: 10,
            first: "断奏",
            second: "保持音"
        })
    ));
    Ok(())
}

#[test]
fn unmarked_note_stays_nominal_and_velocity_clamps() -> Result<(), ArticulationGateError> {
    let spec = ArticulationGateSpec::standard_960();
    let plain = spec.resolve_note(
        &make_note(20, 0, 480, 92, &[]),
        ArticulationCombinationPolicy::PortatoBlend,
    )?;
    assert_eq!(plain.gated_duration_ticks, 480);
    assert_eq!(plain.shortened_ticks, 0);
    assert_eq!(plain.resolved_velocity, 92);

    let loud_marcato = spec.resolve_note(
        &make_note(21, 480, 480, 120, &[ArticulationMark::Marcato]),
        ArticulationCombinationPolicy::PortatoBlend,
    )?;
    assert_eq!(loud_marcato.resolved_velocity, 127);

    let silent_accent = spec.resolve_note(
        &make_note(22, 960, 480, 0, &[ArticulationMark::Accent]),
        ArticulationCombinationPolicy::PortatoBlend,
    )?;
    assert_eq!(silent_accent.resolved_velocity, 0);
    assert_eq!(silent_accent.velocity_delta, 0);
    Ok(())
}

#[test]
fn sequence_summary_and_validation_errors_in_chinese() -> Result<(), ArticulationGateError> {
    let mut spec = ArticulationGateSpec::standard_960();
    let notes = vec![
        make_note(1, 0, 960, 80, &[ArticulationMark::Staccato]),
        make_note(
            2,
            960,
            960,
            80,
            &[ArticulationMark::Accent, ArticulationMark::Marcato],
        ),
        make_note(3, 1920, 960, 80, &[ArticulationMark::Tenuto]),
    ];
    let resolved = spec.resolve_sequence(&notes, ArticulationCombinationPolicy::PortatoBlend)?;
    let summary = ArticulationGateSpec::summarize(&resolved);
    assert_eq!(summary.note_count, 3);
    assert_eq!(summary.total_nominal_ticks, 2880);
    assert_eq!(
        summary.total_gated_ticks + summary.total_shortened_ticks,
        summary.total_nominal_ticks
    );
    assert_eq!(summary.min_resolved_velocity, 80);
    assert_eq!(summary.max_resolved_velocity, 120);
    assert_eq!(
        summary.mark_counts.get(&ArticulationMark::Marcato),
        Some(&1)
    );

    let bad_ratio = spec.set_profile(
        ArticulationMark::Staccato,
        ArticulationGateProfile {
            gate_ratio: 0.05,
            ..ArticulationGateProfile::staccato_default()
        },
    );
    assert!(bad_ratio.is_err());
    if let Err(err) = bad_ratio {
        assert!(err.to_string().contains("断奏"));
    }

    let empty_profiles = BTreeMap::new();
    let missing = ArticulationGateSpec::new(960, empty_profiles);
    assert!(matches!(
        missing,
        Err(ArticulationGateError::MissingProfile { .. })
    ));

    let bad_bounds = spec.set_velocity_bounds(100, 50);
    assert!(matches!(
        bad_bounds,
        Err(ArticulationGateError::InvalidVelocityBounds {
            min_velocity: 100,
            max_velocity: 50
        })
    ));

    let zero_dur = spec.resolve_note(
        &make_note(99, 0, 0, 64, &[ArticulationMark::Staccato]),
        ArticulationCombinationPolicy::PortatoBlend,
    );
    assert!(matches!(
        zero_dur,
        Err(ArticulationGateError::ZeroNominalDuration { note_id: 99 })
    ));
    Ok(())
}
