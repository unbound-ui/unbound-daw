use super::*;

fn sample_note(
    id: u64,
    onset_tick: u64,
    beam_count: u8,
    staff_pos: i32,
    x_sp: f64,
) -> BeamableNote {
    BeamableNote {
        id,
        onset_tick,
        duration_tick: 480,
        beam_count,
        is_rest: false,
        staff_pos_half_spaces: staff_pos,
        x_sp,
        voice_index: 0,
        has_multiple_voices: false,
    }
}

#[test]
fn time_signature_beam_boundaries_cover_all_presets() {
    let ppq = default_ppq();
    let cases = [
        (BeamTimeSignature::TwoFour, vec![(0, 960), (960, 1920)]),
        (
            BeamTimeSignature::ThreeFour,
            vec![(0, 960), (960, 1920), (1920, 2880)],
        ),
        (BeamTimeSignature::FourFour, vec![(0, 1920), (1920, 3840)]),
        (BeamTimeSignature::SixEight, vec![(0, 1440), (1440, 2880)]),
        (
            BeamTimeSignature::NineEight,
            vec![(0, 1440), (1440, 2880), (2880, 4320)],
        ),
        (
            BeamTimeSignature::TwelveEight,
            vec![(0, 1440), (1440, 2880), (2880, 4320), (4320, 5760)],
        ),
        (
            BeamTimeSignature::SevenEight(SevenEightGrouping::TwoTwoThree),
            vec![(0, 960), (960, 1920), (1920, 3360)],
        ),
        (
            BeamTimeSignature::SevenEight(SevenEightGrouping::ThreeTwoTwo),
            vec![(0, 1440), (1440, 2400), (2400, 3360)],
        ),
        (
            BeamTimeSignature::SevenEight(SevenEightGrouping::TwoThreeTwo),
            vec![(0, 960), (960, 2400), (2400, 3360)],
        ),
    ];

    for (sig, expected) in cases {
        let actual = sig.beam_group_boundaries(ppq);
        assert_eq!(actual, Ok(expected));
    }

    assert_eq!(
        BeamTimeSignature::from_ratio(5, 4),
        Err(BeamTupletLayoutError::UnsupportedTimeSignature)
    );
}

#[test]
fn group_notes_respects_boundaries_rests_and_secondary_breaks() -> Result<(), BeamTupletLayoutError>
{
    let ppq = 960;
    let notes = [
        sample_note(1, 0, 2, 0, 0.0),
        sample_note(2, 240, 2, 1, 2.0),
        sample_note(3, 960, 2, 2, 4.0),
        sample_note(4, 1200, 2, 1, 6.0),
        sample_note(5, 1920, 1, 0, 8.0),
        BeamableNote {
            id: 6,
            onset_tick: 2400,
            duration_tick: 480,
            beam_count: 1,
            is_rest: true,
            staff_pos_half_spaces: 0,
            x_sp: 10.0,
            voice_index: 0,
            has_multiple_voices: false,
        },
        sample_note(7, 2880, 1, -1, 12.0),
        sample_note(8, 3360, 1, -2, 14.0),
    ];

    let groups = group_notes_into_beams(&notes, BeamTimeSignature::FourFour, ppq)?;
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].note_ids, vec![1, 2, 3, 4]);
    assert_eq!(groups[0].secondary_breaks, vec![2]);
    assert_eq!(groups[1].note_ids, vec![7, 8]);
    Ok(())
}

#[test]
fn stem_direction_handles_single_and_multi_voice_rules() {
    assert_eq!(
        determine_stem_direction(&[0], 0, false),
        Ok(StemDirection::Down)
    );
    assert_eq!(
        determine_stem_direction(&[-3, 1], 0, false),
        Ok(StemDirection::Up)
    );
    assert_eq!(
        determine_stem_direction(&[-2, 3], 0, false),
        Ok(StemDirection::Down)
    );
    assert_eq!(
        determine_stem_direction(&[4], 0, true),
        Ok(StemDirection::Up)
    );
    assert_eq!(
        determine_stem_direction(&[-4], 1, true),
        Ok(StemDirection::Down)
    );
}

#[test]
fn beam_geometry_clamps_slope_and_preserves_minimum_stem_length()
-> Result<(), BeamTupletLayoutError> {
    let config = BeamSlopeConfig::default();
    let steep_notes = [
        sample_note(1, 0, 2, -6, 0.0),
        sample_note(2, 240, 2, 0, 2.0),
        sample_note(3, 480, 2, 6, 4.0),
    ];
    let geom = compute_beam_geometry(&steep_notes, &config)?;
    assert!(geom.raw_slope > 0.25);
    assert_eq!(geom.clamped_slope, 0.25);
    assert!(!geom.is_horizontal_forced);
    assert!(geom.min_actual_stem_len_sp >= config.min_stem_length_sp + config.secondary_gap_sp);

    let flat_notes = [
        sample_note(1, 0, 1, -2, 0.0),
        sample_note(2, 480, 1, 2, 2.0),
        sample_note(3, 960, 1, -2, 4.0),
    ];
    let flat_geom = compute_beam_geometry(&flat_notes, &config)?;
    assert!(flat_geom.is_horizontal_forced);
    assert_eq!(flat_geom.clamped_slope, 0.0);
    Ok(())
}

#[test]
fn nested_tuplet_ratio_simplifies_and_conserves_duration() -> Result<(), BeamTupletLayoutError> {
    let inner = TupletNode {
        ratio: TupletRatio {
            actual_notes: 6,
            normal_notes: 4,
        },
        target_duration_ticks: 480,
        members: vec![
            TupletMember::Note {
                id: 10,
                written_duration_ticks: 240,
            },
            TupletMember::Note {
                id: 11,
                written_duration_ticks: 240,
            },
            TupletMember::Note {
                id: 12,
                written_duration_ticks: 240,
            },
        ],
    };

    let outer = TupletNode {
        ratio: TupletRatio {
            actual_notes: 3,
            normal_notes: 2,
        },
        target_duration_ticks: 960,
        members: vec![
            TupletMember::Note {
                id: 1,
                written_duration_ticks: 480,
            },
            TupletMember::Rest {
                written_duration_ticks: 480,
            },
            TupletMember::Nested(inner),
        ],
    };

    let summary = validate_tuplet_tree(&outer)?;
    assert!(summary.is_conserved);
    assert_eq!(summary.max_depth, 2);
    assert_eq!(summary.total_nodes, 2);
    assert_eq!(summary.total_leaf_events, 5);
    assert_eq!(
        summary.root_simplified_ratio,
        TupletRatio {
            actual_notes: 3,
            normal_notes: 2
        }
    );
    assert_eq!(
        summary.max_composed_ratio,
        TupletRatio {
            actual_notes: 9,
            normal_notes: 4
        }
    );
    assert_eq!(summary.effective_total.to_exact_ticks(), Ok(960));
    Ok(())
}

#[test]
fn tuplet_validation_rejects_mismatch_and_excessive_depth() {
    let mismatched = TupletNode {
        ratio: TupletRatio {
            actual_notes: 3,
            normal_notes: 2,
        },
        target_duration_ticks: 960,
        members: vec![
            TupletMember::Note {
                id: 1,
                written_duration_ticks: 480,
            },
            TupletMember::Note {
                id: 2,
                written_duration_ticks: 240,
            },
        ],
    };
    assert_eq!(
        validate_tuplet_tree(&mismatched),
        Err(BeamTupletLayoutError::TupletDurationMismatch)
    );

    let mut deep = TupletNode {
        ratio: TupletRatio {
            actual_notes: 1,
            normal_notes: 1,
        },
        target_duration_ticks: 960,
        members: vec![TupletMember::Note {
            id: 1,
            written_duration_ticks: 960,
        }],
    };
    for _ in 0..6 {
        deep = TupletNode {
            ratio: TupletRatio {
                actual_notes: 1,
                normal_notes: 1,
            },
            target_duration_ticks: 960,
            members: vec![TupletMember::Nested(deep)],
        };
    }
    assert_eq!(
        validate_tuplet_tree(&deep),
        Err(BeamTupletLayoutError::TupletNestingTooDeep)
    );
}

#[test]
fn error_messages_are_non_empty_simplified_chinese() {
    let all_errors = [
        BeamTupletLayoutError::UnsupportedTimeSignature,
        BeamTupletLayoutError::InvalidPpq,
        BeamTupletLayoutError::InvalidNoteDuration,
        BeamTupletLayoutError::InvalidBeamCount,
        BeamTupletLayoutError::EmptyBeamGroup,
        BeamTupletLayoutError::InvalidStaffPosition,
        BeamTupletLayoutError::NonFiniteCoordinate,
        BeamTupletLayoutError::NonIncreasingPositions,
        BeamTupletLayoutError::InvalidSlopeLimit,
        BeamTupletLayoutError::InvalidStemLength,
        BeamTupletLayoutError::InvalidTupletRatio,
        BeamTupletLayoutError::TupletNestingTooDeep,
        BeamTupletLayoutError::TupletDurationMismatch,
        BeamTupletLayoutError::EmptyTupletMembers,
        BeamTupletLayoutError::ArithmeticOverflow,
    ];
    for err in all_errors {
        let msg = err.to_string();
        assert!(!msg.is_empty());
        assert!(!msg.is_ascii());
    }
}
