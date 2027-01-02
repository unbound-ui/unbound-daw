use super::{
    TremoloEventInput, TremoloGlyphKind, TremoloKind, TremoloMeteringMode, TremoloSlashCount,
    TremoloSpecError, TremoloSpecRegistry, UnmeasuredTremoloMarker, effective_additional_slashes,
    expand_tremolo_event,
};

#[test]
fn slash_count_metadata_and_subdivision_ticks() -> Result<(), TremoloSpecError> {
    let ppq = 960;
    let cases = [
        (1u8, 8u16, 2u32, 480u64, "一斜杠八分震音"),
        (2u8, 16u16, 4u32, 240u64, "二斜杠十六分震音"),
        (3u8, 32u16, 8u32, 120u64, "三斜杠三十二分震音"),
        (4u8, 64u16, 16u32, 60u64, "四斜杠六十四分震音"),
    ];
    for (raw, denom, divisor, ticks, label) in cases {
        let slash = TremoloSlashCount::from_count(raw)?;
        assert_eq!(slash.as_u8(), raw);
        assert_eq!(slash.note_denominator(), denom);
        assert_eq!(slash.divisor_per_quarter(), divisor);
        assert_eq!(slash.subdivision_ticks(ppq)?, ticks);
        assert_eq!(slash.display_label(), label);
    }
    assert_eq!(
        TremoloSlashCount::from_count(0),
        Err(TremoloSpecError::InvalidSlashCount(0))
    );
    assert_eq!(
        TremoloSlashCount::from_count(5),
        Err(TremoloSpecError::InvalidSlashCount(5))
    );
    assert_eq!(
        TremoloSlashCount::One.subdivision_ticks(0),
        Err(TremoloSpecError::InvalidPpq(0))
    );
    assert_eq!(TremoloSlashCount::Four.subdivision_ticks(480), Ok(30));
    assert_eq!(
        TremoloSlashCount::Four.subdivision_ticks(100),
        Err(TremoloSpecError::PpqNotDivisible {
            ppq: 100,
            slash_count: 4,
            divisor: 16,
        })
    );
    Ok(())
}

#[test]
fn effective_beam_slash_deduction() -> Result<(), TremoloSpecError> {
    assert_eq!(
        effective_additional_slashes(0, TremoloSlashCount::Three)?,
        3
    );
    assert_eq!(
        effective_additional_slashes(1, TremoloSlashCount::Three)?,
        2
    );
    assert_eq!(effective_additional_slashes(2, TremoloSlashCount::Four)?, 2);
    assert_eq!(
        effective_additional_slashes(2, TremoloSlashCount::Two),
        Err(TremoloSpecError::ExcessExistingBeams {
            existing_beams: 2,
            target_slashes: 2,
        })
    );
    assert_eq!(
        effective_additional_slashes(3, TremoloSlashCount::One),
        Err(TremoloSpecError::ExcessExistingBeams {
            existing_beams: 3,
            target_slashes: 1,
        })
    );
    Ok(())
}

#[test]
fn expand_measured_single_note_all_slashes() -> Result<(), TremoloSpecError> {
    let ppq = 960;
    let expected = [
        (TremoloSlashCount::One, 2u32, 480u64),
        (TremoloSlashCount::Two, 4u32, 240u64),
        (TremoloSlashCount::Three, 8u32, 120u64),
        (TremoloSlashCount::Four, 16u32, 60u64),
    ];
    for (slash, stroke_count, unit_ticks) in expected {
        let input = TremoloEventInput {
            event_id: format!("single-{}", slash.as_u8()),
            start_tick: 1920,
            duration_ticks: 960,
            kind: TremoloKind::SingleNote,
            slash_count: slash,
            metering: TremoloMeteringMode::Measured,
            primary_pitches: vec![60],
            secondary_pitches: vec![],
            unmeasured_marker: None,
        };
        let res = expand_tremolo_event(&input, ppq)?;
        assert_eq!(res.stroke_count, stroke_count);
        assert_eq!(res.unit_ticks, unit_ticks);
        assert_eq!(res.total_duration_ticks, 960);
        assert_eq!(res.strokes.len(), stroke_count as usize);
        assert!(res.marker.is_none());
        assert!(res.unmeasured_tag_text.is_none());
        for (i, stroke) in res.strokes.iter().enumerate() {
            assert_eq!(stroke.index, i as u32);
            assert_eq!(stroke.start_tick, 1920 + (i as u64) * unit_ticks);
            assert_eq!(stroke.duration_ticks, unit_ticks);
            assert_eq!(stroke.pitches, vec![60]);
            assert!(!stroke.is_secondary);
            assert!(!stroke.is_unmeasured);
        }
    }
    Ok(())
}

#[test]
fn expand_measured_two_note_alternation() -> Result<(), TremoloSpecError> {
    let input = TremoloEventInput {
        event_id: String::from("alt-16th"),
        start_tick: 0,
        duration_ticks: 960,
        kind: TremoloKind::TwoNoteAlternate,
        slash_count: TremoloSlashCount::Two,
        metering: TremoloMeteringMode::Measured,
        primary_pitches: vec![60, 64],
        secondary_pitches: vec![67, 72],
        unmeasured_marker: None,
    };
    let res = expand_tremolo_event(&input, 960)?;
    assert_eq!(res.stroke_count, 4);
    assert_eq!(res.strokes[0].pitches, vec![60, 64]);
    assert!(!res.strokes[0].is_secondary);
    assert_eq!(res.strokes[1].pitches, vec![67, 72]);
    assert!(res.strokes[1].is_secondary);
    assert_eq!(res.strokes[2].pitches, vec![60, 64]);
    assert!(!res.strokes[2].is_secondary);
    assert_eq!(res.strokes[3].pitches, vec![67, 72]);
    assert!(res.strokes[3].is_secondary);
    Ok(())
}

#[test]
fn expand_unmeasured_with_remainder_and_marker() -> Result<(), TremoloSpecError> {
    let input = TremoloEventInput {
        event_id: String::from("unmeas-roll"),
        start_tick: 480,
        duration_ticks: 300,
        kind: TremoloKind::SingleNote,
        slash_count: TremoloSlashCount::Three,
        metering: TremoloMeteringMode::Unmeasured,
        primary_pitches: vec![62],
        secondary_pitches: vec![],
        unmeasured_marker: Some(UnmeasuredTremoloMarker {
            glyph: TremoloGlyphKind::ThreeSlashFree,
            playback_rate_hz: Some(18),
            show_unmeasured_tag: true,
        }),
    };
    let res = expand_tremolo_event(&input, 960)?;
    assert_eq!(res.unit_ticks, 120);
    assert_eq!(res.stroke_count, 3);
    assert_eq!(res.strokes[0].duration_ticks, 120);
    assert_eq!(res.strokes[1].duration_ticks, 120);
    assert_eq!(res.strokes[2].duration_ticks, 60);
    assert!(res.strokes.iter().all(|s| s.is_unmeasured));
    assert_eq!(
        res.unmeasured_tag_text.as_deref(),
        Some("未计量震音（18 Hz）")
    );
    assert_eq!(
        TremoloGlyphKind::ThreeSlashFree.symbol_name(),
        "tremolo_3_unmeasured"
    );
    assert_eq!(
        TremoloGlyphKind::FourSlashFree.symbol_name(),
        "tremolo_4_unmeasured"
    );
    assert_eq!(
        TremoloGlyphKind::ZStemBuzzRoll.symbol_name(),
        "tremolo_z_buzz_roll"
    );
    Ok(())
}

#[test]
fn validation_errors_are_chinese_and_exact() {
    let empty_id = TremoloEventInput {
        event_id: String::from("   "),
        start_tick: 0,
        duration_ticks: 480,
        kind: TremoloKind::SingleNote,
        slash_count: TremoloSlashCount::One,
        metering: TremoloMeteringMode::Measured,
        primary_pitches: vec![60],
        secondary_pitches: vec![],
        unmeasured_marker: None,
    };
    let err = expand_tremolo_event(&empty_id, 960);
    assert_eq!(err, Err(TremoloSpecError::EmptyEventId));
    if let Err(e) = err {
        assert!(e.to_string().contains("不能为空"));
    }

    let bad_unmeasured_slash = TremoloEventInput {
        event_id: String::from("bad-slash"),
        start_tick: 0,
        duration_ticks: 480,
        kind: TremoloKind::SingleNote,
        slash_count: TremoloSlashCount::Two,
        metering: TremoloMeteringMode::Unmeasured,
        primary_pitches: vec![60],
        secondary_pitches: vec![],
        unmeasured_marker: Some(UnmeasuredTremoloMarker {
            glyph: TremoloGlyphKind::ZStemBuzzRoll,
            playback_rate_hz: None,
            show_unmeasured_tag: false,
        }),
    };
    assert_eq!(
        expand_tremolo_event(&bad_unmeasured_slash, 960),
        Err(TremoloSpecError::UnmeasuredSlashTooLow {
            event_id: String::from("bad-slash"),
            slash_count: 2,
        })
    );

    let unaligned = TremoloEventInput {
        event_id: String::from("unaligned"),
        start_tick: 0,
        duration_ticks: 500,
        kind: TremoloKind::SingleNote,
        slash_count: TremoloSlashCount::One,
        metering: TremoloMeteringMode::Measured,
        primary_pitches: vec![60],
        secondary_pitches: vec![],
        unmeasured_marker: None,
    };
    assert_eq!(
        expand_tremolo_event(&unaligned, 960),
        Err(TremoloSpecError::DurationNotAligned {
            event_id: String::from("unaligned"),
            duration_ticks: 500,
            unit_ticks: 480,
        })
    );

    let pitch_oob = TremoloEventInput {
        event_id: String::from("oob"),
        start_tick: 0,
        duration_ticks: 480,
        kind: TremoloKind::SingleNote,
        slash_count: TremoloSlashCount::One,
        metering: TremoloMeteringMode::Measured,
        primary_pitches: vec![128],
        secondary_pitches: vec![],
        unmeasured_marker: None,
    };
    assert_eq!(
        expand_tremolo_event(&pitch_oob, 960),
        Err(TremoloSpecError::PitchOutOfRange {
            event_id: String::from("oob"),
            pitch: 128,
        })
    );

    let bad_hz = TremoloEventInput {
        event_id: String::from("hz"),
        start_tick: 0,
        duration_ticks: 480,
        kind: TremoloKind::SingleNote,
        slash_count: TremoloSlashCount::Four,
        metering: TremoloMeteringMode::Unmeasured,
        primary_pitches: vec![60],
        secondary_pitches: vec![],
        unmeasured_marker: Some(UnmeasuredTremoloMarker {
            glyph: TremoloGlyphKind::FourSlashFree,
            playback_rate_hz: Some(80),
            show_unmeasured_tag: true,
        }),
    };
    assert_eq!(
        expand_tremolo_event(&bad_hz, 960),
        Err(TremoloSpecError::InvalidPlaybackRateHz(80))
    );
}

#[test]
fn registry_tracks_entries_duplicates_and_counts() -> Result<(), TremoloSpecError> {
    let mut reg = TremoloSpecRegistry::new();
    assert!(reg.is_empty());

    let ev1 = TremoloEventInput {
        event_id: String::from("e1"),
        start_tick: 0,
        duration_ticks: 960,
        kind: TremoloKind::SingleNote,
        slash_count: TremoloSlashCount::Two,
        metering: TremoloMeteringMode::Measured,
        primary_pitches: vec![60],
        secondary_pitches: vec![],
        unmeasured_marker: None,
    };
    let ev2 = TremoloEventInput {
        event_id: String::from("e2"),
        start_tick: 960,
        duration_ticks: 960,
        kind: TremoloKind::TwoNoteAlternate,
        slash_count: TremoloSlashCount::Three,
        metering: TremoloMeteringMode::Unmeasured,
        primary_pitches: vec![64],
        secondary_pitches: vec![67],
        unmeasured_marker: Some(UnmeasuredTremoloMarker {
            glyph: TremoloGlyphKind::ThreeSlashFree,
            playback_rate_hz: None,
            show_unmeasured_tag: true,
        }),
    };

    reg.expand_and_register(&ev1, 960)?;
    reg.expand_and_register(&ev2, 960)?;
    assert_eq!(reg.len(), 2);
    assert!(!reg.is_empty());
    assert_eq!(reg.total_stroke_count(), 12);
    assert!(reg.unmeasured_event_ids().contains("e2"));
    assert!(!reg.unmeasured_event_ids().contains("e1"));
    assert_eq!(reg.counts_by_slash().get(&2), Some(&1));
    assert_eq!(reg.counts_by_slash().get(&3), Some(&1));
    assert_eq!(
        reg.get("e2").and_then(|r| r.unmeasured_tag_text.as_deref()),
        Some("未计量震音")
    );
    assert_eq!(
        reg.expand_and_register(&ev1, 960),
        Err(TremoloSpecError::DuplicateEventId(String::from("e1")))
    );
    Ok(())
}
