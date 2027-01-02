use super::{
    EndHookDirection, GrandStaffOttavaTable, NestingPolicy, OttavaKind, OttavaPlacement,
    OttavaSpan, OttavaSpecError, PianoStaffPart, SystemTickBounds, VoiceTarget,
    build_span_segments, sounding_to_written_midi, written_to_sounding_midi,
};

fn sample_systems() -> Vec<SystemTickBounds> {
    vec![
        SystemTickBounds {
            system_index: 0,
            start_tick: 0,
            end_tick: 3840,
        },
        SystemTickBounds {
            system_index: 1,
            start_tick: 3840,
            end_tick: 7680,
        },
        SystemTickBounds {
            system_index: 2,
            start_tick: 7680,
            end_tick: 11520,
        },
    ]
}

#[test]
fn kind_metadata_and_hook_directions() {
    assert_eq!(OttavaKind::OttavaAlta8va.semitone_shift(), 12);
    assert_eq!(OttavaKind::OttavaAlta8va.octave_shift(), 1);
    assert_eq!(OttavaKind::OttavaAlta8va.display_text(), "8va");
    assert_eq!(OttavaKind::OttavaAlta8va.cautionary_text(), "(8va)");
    assert_eq!(
        OttavaKind::OttavaAlta8va.placement(),
        OttavaPlacement::AboveStaff
    );
    assert_eq!(
        OttavaKind::OttavaAlta8va.end_hook_direction(),
        EndHookDirection::Downward
    );
    assert!(OttavaKind::OttavaAlta8va.requires_dashed_line());

    assert_eq!(OttavaKind::OttavaBassa8vb.semitone_shift(), -12);
    assert_eq!(
        OttavaKind::OttavaBassa8vb.placement(),
        OttavaPlacement::BelowStaff
    );
    assert_eq!(
        OttavaKind::OttavaBassa8vb.end_hook_direction(),
        EndHookDirection::Upward
    );
    assert!(OttavaKind::OttavaBassa8vb.requires_dashed_line());

    assert_eq!(OttavaKind::QuindicesimaAlta15ma.semitone_shift(), 24);
    assert_eq!(OttavaKind::QuindicesimaAlta15ma.cautionary_text(), "(15ma)");
    assert_eq!(
        OttavaKind::QuindicesimaAlta15ma.end_hook_direction(),
        EndHookDirection::Downward
    );

    assert_eq!(OttavaKind::QuindicesimaBassa15mb.semitone_shift(), -24);
    assert_eq!(
        OttavaKind::QuindicesimaBassa15mb.cautionary_text(),
        "(15mb)"
    );
    assert_eq!(
        OttavaKind::QuindicesimaBassa15mb.end_hook_direction(),
        EndHookDirection::Upward
    );

    assert_eq!(OttavaKind::Loco.semitone_shift(), 0);
    assert_eq!(OttavaKind::Loco.placement(), OttavaPlacement::Neutral);
    assert_eq!(
        OttavaKind::Loco.end_hook_direction(),
        EndHookDirection::None
    );
    assert!(!OttavaKind::Loco.requires_dashed_line());
}

#[test]
fn bidirectional_midi_conversion_and_bounds() -> Result<(), OttavaSpecError> {
    assert_eq!(written_to_sounding_midi(60, OttavaKind::OttavaAlta8va)?, 72);
    assert_eq!(sounding_to_written_midi(72, OttavaKind::OttavaAlta8va)?, 60);

    assert_eq!(
        written_to_sounding_midi(48, OttavaKind::OttavaBassa8vb)?,
        36
    );
    assert_eq!(
        sounding_to_written_midi(36, OttavaKind::OttavaBassa8vb)?,
        48
    );

    assert_eq!(
        written_to_sounding_midi(60, OttavaKind::QuindicesimaAlta15ma)?,
        84
    );
    assert_eq!(
        sounding_to_written_midi(84, OttavaKind::QuindicesimaAlta15ma)?,
        60
    );

    assert_eq!(
        written_to_sounding_midi(48, OttavaKind::QuindicesimaBassa15mb)?,
        24
    );
    assert_eq!(
        sounding_to_written_midi(24, OttavaKind::QuindicesimaBassa15mb)?,
        48
    );

    assert_eq!(written_to_sounding_midi(60, OttavaKind::Loco)?, 60);
    assert_eq!(sounding_to_written_midi(60, OttavaKind::Loco)?, 60);

    assert!(matches!(
        written_to_sounding_midi(120, OttavaKind::OttavaAlta8va),
        Err(OttavaSpecError::TransposedPitchOutOfRange { .. })
    ));
    assert!(matches!(
        written_to_sounding_midi(10, OttavaKind::OttavaBassa8vb),
        Err(OttavaSpecError::TransposedPitchOutOfRange { .. })
    ));
    assert!(matches!(
        sounding_to_written_midi(12, OttavaKind::QuindicesimaAlta15ma),
        Err(OttavaSpecError::TransposedPitchOutOfRange { .. })
    ));
    assert!(matches!(
        written_to_sounding_midi(128, OttavaKind::Loco),
        Err(OttavaSpecError::WrittenPitchOutOfMidiRange(128))
    ));
    assert!(matches!(
        sounding_to_written_midi(128, OttavaKind::Loco),
        Err(OttavaSpecError::SoundingPitchOutOfMidiRange(128))
    ));
    Ok(())
}

#[test]
fn multi_system_segments_emit_cautionary_labels_and_final_hook() -> Result<(), OttavaSpecError> {
    let systems = sample_systems();
    let span = OttavaSpan {
        id: 10,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::OttavaAlta8va,
        start_tick: 1920,
        end_tick: 9600,
    };

    let segments = build_span_segments(&span, &systems)?;
    assert_eq!(segments.len(), 3);

    assert_eq!(segments[0].system_index, 0);
    assert_eq!(segments[0].label, "8va");
    assert!(!segments[0].is_cautionary);
    assert!(segments[0].has_dashed_line);
    assert_eq!(segments[0].end_hook, EndHookDirection::None);

    assert_eq!(segments[1].system_index, 1);
    assert_eq!(segments[1].label, "(8va)");
    assert!(segments[1].is_cautionary);
    assert!(segments[1].has_dashed_line);
    assert_eq!(segments[1].end_hook, EndHookDirection::None);

    assert_eq!(segments[2].system_index, 2);
    assert_eq!(segments[2].label, "(8va)");
    assert!(segments[2].is_cautionary);
    assert!(segments[2].has_dashed_line);
    assert_eq!(segments[2].end_hook, EndHookDirection::Downward);

    let loco_span = OttavaSpan {
        id: 11,
        staff_part: PianoStaffPart::BassLeftHand,
        voice_target: VoiceTarget::AllVoices,
        kind: OttavaKind::Loco,
        start_tick: 0,
        end_tick: 1920,
    };
    let loco_segments = build_span_segments(&loco_span, &systems)?;
    assert_eq!(loco_segments.len(), 1);
    assert_eq!(loco_segments[0].label, "loco");
    assert!(!loco_segments[0].has_dashed_line);
    assert_eq!(loco_segments[0].end_hook, EndHookDirection::None);
    Ok(())
}

#[test]
fn overlap_and_nesting_policies_are_enforced() -> Result<(), OttavaSpecError> {
    let mut strict = GrandStaffOttavaTable::new(NestingPolicy::ForbidAllOverlap);
    strict.insert(OttavaSpan {
        id: 1,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::OttavaAlta8va,
        start_tick: 0,
        end_tick: 3840,
    })?;

    let err_crossing = strict.insert(OttavaSpan {
        id: 2,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::QuindicesimaAlta15ma,
        start_tick: 1920,
        end_tick: 5760,
    });
    assert!(matches!(
        err_crossing,
        Err(OttavaSpecError::CrossingOverlap {
            first_id: 1,
            second_id: 2,
            ..
        })
    ));

    let err_identical = strict.insert(OttavaSpan {
        id: 3,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::QuindicesimaAlta15ma,
        start_tick: 0,
        end_tick: 3840,
    });
    assert!(matches!(
        err_identical,
        Err(OttavaSpecError::IdenticalRangeOverlap { .. })
    ));

    let err_nested = strict.insert(OttavaSpan {
        id: 4,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::Loco,
        start_tick: 960,
        end_tick: 1920,
    });
    assert!(matches!(
        err_nested,
        Err(OttavaSpecError::DisallowedNesting { .. })
    ));

    let mut loco_table = GrandStaffOttavaTable::new(NestingPolicy::AllowLocoCancellation);
    loco_table.insert(OttavaSpan {
        id: 10,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::OttavaAlta8va,
        start_tick: 0,
        end_tick: 3840,
    })?;
    loco_table.insert(OttavaSpan {
        id: 11,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::Loco,
        start_tick: 960,
        end_tick: 1920,
    })?;
    let err_non_loco_nested = loco_table.insert(OttavaSpan {
        id: 12,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::QuindicesimaAlta15ma,
        start_tick: 2000,
        end_tick: 3000,
    });
    assert!(matches!(
        err_non_loco_nested,
        Err(OttavaSpecError::DisallowedNesting { .. })
    ));

    let summary = loco_table.validate_all()?;
    assert_eq!(summary.nested_pairs, vec![(10, 11)]);
    assert_eq!(summary.loco_cancellations, vec![(10, 11)]);
    assert_eq!(
        loco_table.written_to_sounding_at(PianoStaffPart::TrebleRightHand, 1, 500, 60)?,
        72
    );
    assert_eq!(
        loco_table.written_to_sounding_at(PianoStaffPart::TrebleRightHand, 1, 1200, 60)?,
        60
    );
    assert_eq!(
        loco_table.written_to_sounding_at(PianoStaffPart::TrebleRightHand, 1, 2500, 60)?,
        72
    );
    Ok(())
}

#[test]
fn piano_grand_staff_voices_remain_independent() -> Result<(), OttavaSpecError> {
    let mut table = GrandStaffOttavaTable::new(NestingPolicy::AllowNestedWithInnermostWins);
    table.insert(OttavaSpan {
        id: 100,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::AllVoices,
        kind: OttavaKind::OttavaAlta8va,
        start_tick: 0,
        end_tick: 3840,
    })?;
    table.insert(OttavaSpan {
        id: 101,
        staff_part: PianoStaffPart::TrebleRightHand,
        voice_target: VoiceTarget::Specific(2),
        kind: OttavaKind::Loco,
        start_tick: 960,
        end_tick: 2880,
    })?;
    table.insert(OttavaSpan {
        id: 200,
        staff_part: PianoStaffPart::BassLeftHand,
        voice_target: VoiceTarget::Specific(1),
        kind: OttavaKind::OttavaBassa8vb,
        start_tick: 0,
        end_tick: 3840,
    })?;

    assert_eq!(
        table.written_to_sounding_at(PianoStaffPart::TrebleRightHand, 1, 1200, 60)?,
        72
    );
    assert_eq!(
        table.written_to_sounding_at(PianoStaffPart::TrebleRightHand, 2, 1200, 60)?,
        60
    );
    assert_eq!(
        table.written_to_sounding_at(PianoStaffPart::BassLeftHand, 1, 1200, 48)?,
        36
    );
    assert_eq!(
        table.written_to_sounding_at(PianoStaffPart::BassLeftHand, 2, 1200, 48)?,
        48
    );

    assert_eq!(
        table.sounding_to_written_at(PianoStaffPart::BassLeftHand, 1, 1200, 36)?,
        48
    );

    let rh_v2 = table.resolve_scope_at(PianoStaffPart::TrebleRightHand, 2, 1200)?;
    assert_eq!(rh_v2.active_span_id, Some(101));
    assert_eq!(rh_v2.overridden_span_ids, vec![100]);

    let summary = table.validate_all()?;
    assert_eq!(summary.total_spans, 3);
    assert_eq!(
        summary
            .per_staff_counts
            .get(&PianoStaffPart::TrebleRightHand),
        Some(&2)
    );
    assert_eq!(
        summary.per_staff_counts.get(&PianoStaffPart::BassLeftHand),
        Some(&1)
    );
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = OttavaSpecError::CrossingOverlap {
        first_id: 1,
        second_id: 2,
        staff_part: PianoStaffPart::BassLeftHand,
    };
    let text = err.to_string();
    assert!(text.contains("左手低音谱表"));
    assert!(text.contains("交叉重叠"));
}
