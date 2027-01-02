use super::*;

#[test]
fn meter_from_ratio_accepts_supported_and_rejects_others() {
    assert_eq!(CompoundMeter::from_ratio(6, 8), Ok(CompoundMeter::SixEight));
    assert_eq!(
        CompoundMeter::from_ratio(9, 8),
        Ok(CompoundMeter::NineEight)
    );
    assert_eq!(
        CompoundMeter::from_ratio(12, 8),
        Ok(CompoundMeter::TwelveEight)
    );
    assert_eq!(
        CompoundMeter::from_ratio(7, 8),
        Ok(CompoundMeter::SevenEight)
    );
    assert_eq!(
        CompoundMeter::from_ratio(4, 4),
        Err(CompoundBeatGroupError::UnsupportedMeter {
            numerator: 4,
            denominator: 4,
        })
    );
    assert_eq!(
        CompoundMeter::from_ratio(5, 8),
        Err(CompoundBeatGroupError::UnsupportedMeter {
            numerator: 5,
            denominator: 8,
        })
    );
}

#[test]
fn labels_and_default_group_sizes_match_specs() {
    assert_eq!(CompoundMeter::SixEight.label(), "6/8");
    assert_eq!(CompoundMeter::SixEight.default_group_sizes(), vec![3, 3]);
    assert_eq!(CompoundMeter::NineEight.label(), "9/8");
    assert_eq!(
        CompoundMeter::NineEight.default_group_sizes(),
        vec![3, 3, 3]
    );
    assert_eq!(CompoundMeter::TwelveEight.label(), "12/8");
    assert_eq!(
        CompoundMeter::TwelveEight.default_group_sizes(),
        vec![3, 3, 3, 3]
    );
    assert_eq!(CompoundMeter::SevenEight.label(), "7/8");
    assert_eq!(
        CompoundMeter::SevenEight.default_group_sizes(),
        vec![2, 2, 3]
    );
}

#[test]
fn ppq_and_bar_duration_ticks() {
    assert_eq!(
        eighth_note_ticks(0),
        Err(CompoundBeatGroupError::InvalidPpq(0))
    );
    assert_eq!(
        eighth_note_ticks(481),
        Err(CompoundBeatGroupError::InvalidPpq(481))
    );
    assert_eq!(eighth_note_ticks(480), Ok(240));
    assert_eq!(bar_duration_ticks(CompoundMeter::SixEight, 480), Ok(1440));
    assert_eq!(bar_duration_ticks(CompoundMeter::NineEight, 480), Ok(2160));
    assert_eq!(
        bar_duration_ticks(CompoundMeter::TwelveEight, 480),
        Ok(2880)
    );
    assert_eq!(bar_duration_ticks(CompoundMeter::SevenEight, 480), Ok(1680));
}

#[test]
fn validate_group_sizes_rules() {
    assert_eq!(
        validate_group_sizes(CompoundMeter::SevenEight, &[]),
        Err(CompoundBeatGroupError::EmptyGroupSizes)
    );
    assert_eq!(
        validate_group_sizes(CompoundMeter::SevenEight, &[3, 4]),
        Err(CompoundBeatGroupError::InvalidGroupUnit { index: 1, value: 4 })
    );
    assert_eq!(
        validate_group_sizes(CompoundMeter::SixEight, &[2, 2]),
        Err(CompoundBeatGroupError::GroupSumMismatch {
            expected: 6,
            actual: 4,
        })
    );
    assert_eq!(
        validate_group_sizes(CompoundMeter::SevenEight, &[3, 2, 2]),
        Ok(())
    );
    assert_eq!(
        validate_group_sizes(CompoundMeter::SevenEight, &[2, 3, 2]),
        Ok(())
    );
}

#[test]
fn build_spec_and_expand_groups_with_custom_weights() -> Result<(), CompoundBeatGroupError> {
    let mut overrides = BTreeMap::new();
    overrides.insert(2, 850);
    let spec = build_spec(
        CompoundMeter::SevenEight,
        960,
        1000,
        Some(&[3, 2, 2]),
        Some(&overrides),
    )?;
    assert_eq!(spec.expected_barline_tick, 4360);
    let groups = expand_beat_groups(&spec)?;
    assert_eq!(groups.len(), 3);
    assert_eq!(groups[0].start_tick_offset, 0);
    assert_eq!(groups[0].length_ticks, 1440);
    assert_eq!(groups[0].accent, AccentLevel::Primary);
    assert_eq!(groups[0].weight, 1000);
    assert_eq!(groups[1].start_tick_offset, 1440);
    assert_eq!(groups[1].length_ticks, 960);
    assert_eq!(groups[2].start_tick_offset, 2400);
    assert_eq!(groups[2].length_ticks, 960);
    assert_eq!(groups[2].weight, 850);
    Ok(())
}

#[test]
fn reject_invalid_custom_weights() {
    let mut zero_weight = BTreeMap::new();
    zero_weight.insert(0, 0);
    assert_eq!(
        build_spec(CompoundMeter::SixEight, 480, 0, None, Some(&zero_weight)),
        Err(CompoundBeatGroupError::InvalidWeight {
            group_index: 0,
            weight: 0,
        })
    );
    let mut out_of_range = BTreeMap::new();
    out_of_range.insert(5, 600);
    assert_eq!(
        build_spec(CompoundMeter::SixEight, 480, 0, None, Some(&out_of_range)),
        Err(CompoundBeatGroupError::WeightGroupOutOfRange {
            group_index: 5,
            group_count: 2,
        })
    );
}

#[test]
fn barline_offset_validation_and_mismatch() -> Result<(), CompoundBeatGroupError> {
    let spec = build_spec(CompoundMeter::TwelveEight, 480, 0, None, None)?;
    let report = validate_barline_offset(&spec, 2880)?;
    assert!(report.aligned);
    assert_eq!(report.tick_offset_delta, 0);
    assert_eq!(report.expected_bar_ticks, 2880);
    assert_eq!(report.total_weight, 2750);

    assert_eq!(
        validate_barline_offset(&spec, 2870),
        Err(CompoundBeatGroupError::BarlineOffsetMismatch {
            expected_tick: 2880,
            actual_tick: 2870,
            delta: -10,
        })
    );
    let later = build_spec(CompoundMeter::SixEight, 480, 1000, None, None)?;
    assert_eq!(
        validate_barline_offset(&later, 500),
        Err(CompoundBeatGroupError::BarlineTickBeforeStart {
            bar_start_tick: 1000,
            barline_tick: 500,
        })
    );
    Ok(())
}

#[test]
fn validate_barline_sequence_checks_order_and_duplicates() -> Result<(), CompoundBeatGroupError> {
    let s1 = build_spec(CompoundMeter::SixEight, 480, 0, None, None)?;
    let s2 = build_spec(CompoundMeter::NineEight, 480, 1440, None, None)?;
    let reports = validate_barline_sequence(&[s1.clone(), s2.clone()], &[1440, 3600])?;
    assert_eq!(reports.len(), 2);

    assert_eq!(
        validate_barline_sequence(&[], &[]),
        Err(CompoundBeatGroupError::EmptyBarlineSequence)
    );
    assert_eq!(
        validate_barline_sequence(&[s1.clone()], &[1440, 3600]),
        Err(CompoundBeatGroupError::SpecCountMismatch {
            spec_count: 1,
            barline_count: 2,
        })
    );
    assert_eq!(
        validate_barline_sequence(&[s1.clone(), s2.clone()], &[1440, 1440]),
        Err(CompoundBeatGroupError::DuplicateBarlineTick(1440))
    );
    assert_eq!(
        validate_barline_sequence(&[s1, s2], &[3600, 1440]),
        Err(CompoundBeatGroupError::UnorderedBarlineTicks {
            prev_tick: 3600,
            curr_tick: 1440,
        })
    );
    Ok(())
}

#[test]
fn beat_weight_lookup_and_active_groups() -> Result<(), CompoundBeatGroupError> {
    let spec = build_spec(CompoundMeter::NineEight, 480, 100, None, None)?;
    assert_eq!(beat_weight_at_tick(&spec, 99)?, None);
    assert_eq!(
        beat_weight_at_tick(&spec, 100)?,
        Some((0, 1000, AccentLevel::Primary))
    );
    assert_eq!(
        beat_weight_at_tick(&spec, 820)?,
        Some((1, 500, AccentLevel::Tertiary))
    );
    assert_eq!(
        beat_weight_at_tick(&spec, 1540)?,
        Some((2, 750, AccentLevel::Secondary))
    );
    assert_eq!(beat_weight_at_tick(&spec, 2260)?, None);

    let active = collect_active_group_indices(&spec, &[99, 100, 1550, 2260])?;
    let mut expected = BTreeSet::new();
    expected.insert(0);
    expected.insert(2);
    assert_eq!(active, expected);
    Ok(())
}

#[test]
fn display_errors_are_simplified_chinese() {
    let msg = CompoundBeatGroupError::UnsupportedMeter {
        numerator: 5,
        denominator: 8,
    }
    .to_string();
    assert!(msg.contains("不支持的复拍子拍号"));
    assert!(
        CompoundBeatGroupError::TickOverflow
            .to_string()
            .contains("溢出")
    );
    assert!(
        CompoundBeatGroupError::EmptyBarlineSequence
            .to_string()
            .contains("不能为空")
    );
}
