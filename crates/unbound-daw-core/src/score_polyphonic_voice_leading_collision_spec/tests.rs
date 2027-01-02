use super::*;

fn make_note(
    note_id: u64,
    voice: VoiceSlot,
    staff_step: i16,
    duration: NoteDurationKind,
    dots: u8,
    accidental: Option<AccidentalKind>,
) -> VoiceNoteInput {
    VoiceNoteInput {
        note_id,
        voice,
        staff_step,
        duration,
        dots,
        accidental,
        stem_preference: StemDecisionMode::Auto,
    }
}

#[test]
fn test_two_voice_stem_direction_auto_decision() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 0,
        notes: vec![
            make_note(1, VoiceSlot::Voice1, 2, NoteDurationKind::Quarter, 0, None),
            make_note(2, VoiceSlot::Voice2, -2, NoteDurationKind::Quarter, 0, None),
        ],
    };

    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    assert_eq!(
        layout.voice_stems.get(&VoiceSlot::Voice1),
        Some(&StemDirection::Up)
    );
    assert_eq!(
        layout.voice_stems.get(&VoiceSlot::Voice2),
        Some(&StemDirection::Down)
    );
    assert!(layout.crossings.is_empty());
    assert_eq!(layout.stems.len(), 2);
    Ok(())
}

#[test]
fn test_compatible_unison_shares_notehead() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 480,
        notes: vec![
            make_note(10, VoiceSlot::Voice1, 0, NoteDurationKind::Quarter, 0, None),
            make_note(11, VoiceSlot::Voice2, 0, NoteDurationKind::Eighth, 0, None),
        ],
    };

    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    let n1 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 10)
        .ok_or_else(|| "缺少音符 10".to_string())?;
    let n2 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 11)
        .ok_or_else(|| "缺少音符 11".to_string())?;

    assert!((n1.x_offset - n2.x_offset).abs() < 1e-4);
    assert_eq!(n2.shared_with_note_id, Some(10));
    assert_eq!(
        n2.offset_reason,
        NoteheadOffsetReason::CrossVoiceUnisonShared
    );
    assert_eq!(layout.crossings.len(), 1);
    assert_eq!(
        layout.crossings[0].kind,
        VoiceCrossingKind::VerticalUnisonOverlap
    );
    Ok(())
}

#[test]
fn test_incompatible_unison_splits_horizontally() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 960,
        notes: vec![
            make_note(20, VoiceSlot::Voice1, 1, NoteDurationKind::Half, 0, None),
            make_note(21, VoiceSlot::Voice2, 1, NoteDurationKind::Quarter, 0, None),
        ],
    };

    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    let n1 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 20)
        .ok_or_else(|| "缺少音符 20".to_string())?;
    let n2 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 21)
        .ok_or_else(|| "缺少音符 21".to_string())?;

    assert_eq!(n2.shared_with_note_id, None);
    assert_eq!(
        n2.offset_reason,
        NoteheadOffsetReason::CrossVoiceUnisonSplit
    );
    assert!(n2.bbox.min_x >= n1.bbox.max_x + config.unison_split_gap - 1e-4);
    assert!(
        !n1.bbox
            .intersects_with_padding(n2.bbox, config.collision_padding)
    );
    Ok(())
}

#[test]
fn test_cross_voice_second_interval_displaces_without_overlap() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 1440,
        notes: vec![
            make_note(30, VoiceSlot::Voice1, 1, NoteDurationKind::Quarter, 0, None),
            make_note(31, VoiceSlot::Voice2, 0, NoteDurationKind::Quarter, 0, None),
        ],
    };

    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    let n1 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 30)
        .ok_or_else(|| "缺少音符 30".to_string())?;
    let n2 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 31)
        .ok_or_else(|| "缺少音符 31".to_string())?;

    assert_eq!(
        n2.offset_reason,
        NoteheadOffsetReason::CrossVoiceSecondOffset
    );
    assert!(n2.x_offset > n1.x_offset);
    assert!(
        !n1.bbox
            .intersects_with_padding(n2.bbox, config.collision_padding)
    );
    Ok(())
}

#[test]
fn test_same_voice_second_cluster_alternates() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 1920,
        notes: vec![
            make_note(40, VoiceSlot::Voice1, 0, NoteDurationKind::Quarter, 0, None),
            make_note(41, VoiceSlot::Voice1, 1, NoteDurationKind::Quarter, 0, None),
            make_note(42, VoiceSlot::Voice1, 2, NoteDurationKind::Quarter, 0, None),
        ],
    };

    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    let n0 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 40)
        .ok_or_else(|| "缺少音符 40".to_string())?;
    let n1 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 41)
        .ok_or_else(|| "缺少音符 41".to_string())?;
    let n2 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 42)
        .ok_or_else(|| "缺少音符 42".to_string())?;

    assert_eq!(n1.offset_reason, NoteheadOffsetReason::SameVoiceSecond);
    assert!(n1.x_offset.abs() > 0.5);
    assert!(n0.x_offset.abs() < 1e-4 || n2.x_offset.abs() < 1e-4);
    verify_layout_collision_free(&layout, &config).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_four_voice_dense_cluster_and_crossing_detection() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 2400,
        notes: vec![
            make_note(
                50,
                VoiceSlot::Voice1,
                0,
                NoteDurationKind::Quarter,
                1,
                Some(AccidentalKind::Sharp),
            ),
            make_note(
                51,
                VoiceSlot::Voice2,
                2,
                NoteDurationKind::Quarter,
                1,
                Some(AccidentalKind::Flat),
            ),
            make_note(
                52,
                VoiceSlot::Voice3,
                1,
                NoteDurationKind::Half,
                1,
                Some(AccidentalKind::Natural),
            ),
            make_note(
                53,
                VoiceSlot::Voice4,
                -1,
                NoteDurationKind::Whole,
                1,
                Some(AccidentalKind::DoubleFlat),
            ),
        ],
    };

    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    assert_eq!(layout.noteheads.len(), 4);
    assert_eq!(layout.dots.len(), 4);
    assert_eq!(layout.accidentals.len(), 4);
    assert_eq!(
        layout.voice_stems.get(&VoiceSlot::Voice4),
        Some(&StemDirection::None)
    );
    assert!(layout.crossings.iter().any(|c| {
        c.kind == VoiceCrossingKind::VerticalCrossing
            && c.upper_voice == VoiceSlot::Voice1
            && c.lower_voice == VoiceSlot::Voice2
            && c.crossing_steps == 2
    }));
    verify_layout_collision_free(&layout, &config).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_augmentation_dots_avoid_collision_on_adjacent_steps() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 2880,
        notes: vec![
            make_note(60, VoiceSlot::Voice1, 1, NoteDurationKind::Quarter, 2, None),
            make_note(61, VoiceSlot::Voice2, 0, NoteDurationKind::Quarter, 2, None),
        ],
    };

    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    assert_eq!(layout.dots.len(), 4);

    let max_nh_right = layout
        .noteheads
        .iter()
        .map(|n| n.bbox.max_x)
        .fold(0.0_f32, f32::max);
    for dot in &layout.dots {
        assert!(dot.bbox.min_x >= max_nh_right + config.dot_gap - 1e-4);
    }

    let d1 = layout
        .dots
        .iter()
        .find(|d| d.note_id == 60 && d.dot_index == 0)
        .ok_or_else(|| "缺少音符 60 附点".to_string())?;
    let d2 = layout
        .dots
        .iter()
        .find(|d| d.note_id == 61 && d.dot_index == 0)
        .ok_or_else(|| "缺少音符 61 附点".to_string())?;
    assert!((d1.y_center - d2.y_center).abs() >= 0.5);
    verify_layout_collision_free(&layout, &config).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_accidental_column_packing_packs_multiple_columns() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 3360,
        notes: vec![
            make_note(
                70,
                VoiceSlot::Voice1,
                3,
                NoteDurationKind::Quarter,
                0,
                Some(AccidentalKind::Sharp),
            ),
            make_note(
                71,
                VoiceSlot::Voice2,
                2,
                NoteDurationKind::Quarter,
                0,
                Some(AccidentalKind::Flat),
            ),
            make_note(
                72,
                VoiceSlot::Voice3,
                1,
                NoteDurationKind::Quarter,
                0,
                Some(AccidentalKind::Natural),
            ),
            make_note(
                73,
                VoiceSlot::Voice4,
                0,
                NoteDurationKind::Quarter,
                0,
                Some(AccidentalKind::DoubleSharp),
            ),
        ],
    };

    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    assert_eq!(layout.accidentals.len(), 4);

    let max_col = layout
        .accidentals
        .iter()
        .map(|a| a.column_index)
        .max()
        .map_or(0, |v| v);
    assert!(max_col >= 1);

    let min_nh_left = layout
        .noteheads
        .iter()
        .map(|n| n.bbox.min_x)
        .fold(f32::INFINITY, f32::min);
    for acc in &layout.accidentals {
        assert!(acc.bbox.max_x <= min_nh_left - config.accidental_notehead_gap + 1e-4);
    }

    verify_layout_collision_free(&layout, &config).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_horizontal_voice_leading_overlap_sequence() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let frames = vec![
        VoiceColumnInput {
            tick: 0,
            notes: vec![
                make_note(80, VoiceSlot::Voice1, 4, NoteDurationKind::Quarter, 0, None),
                make_note(81, VoiceSlot::Voice2, 0, NoteDurationKind::Quarter, 0, None),
            ],
        },
        VoiceColumnInput {
            tick: 480,
            notes: vec![
                make_note(
                    82,
                    VoiceSlot::Voice1,
                    -1,
                    NoteDurationKind::Quarter,
                    0,
                    None,
                ),
                make_note(
                    83,
                    VoiceSlot::Voice2,
                    -4,
                    NoteDurationKind::Quarter,
                    0,
                    None,
                ),
            ],
        },
    ];

    let report = analyze_voice_leading_sequence(&frames, &config).map_err(|e| e.to_string())?;
    assert_eq!(report.column_layouts.len(), 2);
    assert_eq!(report.horizontal_overlaps.len(), 1);
    assert_eq!(
        report.horizontal_overlaps[0].kind,
        VoiceCrossingKind::HorizontalVoiceOverlap
    );
    assert_eq!(report.horizontal_overlaps[0].crossing_steps, 1);
    assert!(
        report.horizontal_overlaps[0]
            .description
            .contains("声部超越")
    );
    Ok(())
}

#[test]
fn test_error_messages_are_chinese_and_accurate() -> Result<(), String> {
    let mut bad_cfg = VoiceCollisionConfig::default();
    bad_cfg.notehead_width = 0.0;
    let err_cfg = bad_cfg
        .validate()
        .err()
        .ok_or_else(|| "应返回配置错误".to_string())?;
    assert!(err_cfg.to_string().contains("排版配置参数"));

    let config = VoiceCollisionConfig::default();
    let empty_col = VoiceColumnInput {
        tick: 120,
        notes: Vec::new(),
    };
    let err_empty = resolve_voice_column(&empty_col, &config)
        .err()
        .ok_or_else(|| "应返回空列错误".to_string())?;
    assert!(err_empty.to_string().contains("音符列为空"));

    let dup_id_col = VoiceColumnInput {
        tick: 240,
        notes: vec![
            make_note(99, VoiceSlot::Voice1, 1, NoteDurationKind::Quarter, 0, None),
            make_note(
                99,
                VoiceSlot::Voice2,
                -1,
                NoteDurationKind::Quarter,
                0,
                None,
            ),
        ],
    };
    let err_dup = resolve_voice_column(&dup_id_col, &config)
        .err()
        .ok_or_else(|| "应返回重复标识错误".to_string())?;
    assert!(err_dup.to_string().contains("重复的音符标识"));

    let bad_dots_col = VoiceColumnInput {
        tick: 360,
        notes: vec![make_note(
            100,
            VoiceSlot::Voice1,
            0,
            NoteDurationKind::Quarter,
            4,
            None,
        )],
    };
    let err_dots = resolve_voice_column(&bad_dots_col, &config)
        .err()
        .ok_or_else(|| "应返回附点超限错误".to_string())?;
    assert!(err_dots.to_string().contains("附点数"));

    let non_mono = vec![
        VoiceColumnInput {
            tick: 480,
            notes: vec![make_note(
                101,
                VoiceSlot::Voice1,
                0,
                NoteDurationKind::Quarter,
                0,
                None,
            )],
        },
        VoiceColumnInput {
            tick: 480,
            notes: vec![make_note(
                102,
                VoiceSlot::Voice1,
                1,
                NoteDurationKind::Quarter,
                0,
                None,
            )],
        },
    ];
    let err_mono = analyze_voice_leading_sequence(&non_mono, &config)
        .err()
        .ok_or_else(|| "应返回非严格递增错误".to_string())?;
    assert!(err_mono.to_string().contains("非严格递增"));

    Ok(())
}

#[test]
fn test_forced_stem_direction_and_unison_with_dots_mismatch() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let mut n1 = make_note(
        110,
        VoiceSlot::Voice1,
        0,
        NoteDurationKind::Quarter,
        1,
        None,
    );
    n1.stem_preference = StemDecisionMode::ForceUp;
    let mut n2 = make_note(
        111,
        VoiceSlot::Voice2,
        0,
        NoteDurationKind::Quarter,
        0,
        None,
    );
    n2.stem_preference = StemDecisionMode::ForceDown;

    let input = VoiceColumnInput {
        tick: 500,
        notes: vec![n1, n2],
    };
    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    let p2 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 111)
        .ok_or_else(|| "缺少音符 111".to_string())?;
    assert_eq!(p2.shared_with_note_id, None);
    assert_eq!(
        p2.offset_reason,
        NoteheadOffsetReason::CrossVoiceUnisonSplit
    );
    verify_layout_collision_free(&layout, &config).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_three_voice_stem_directions_and_whole_note_unison_split() -> Result<(), String> {
    let config = VoiceCollisionConfig::default();
    let input = VoiceColumnInput {
        tick: 720,
        notes: vec![
            make_note(
                120,
                VoiceSlot::Voice1,
                4,
                NoteDurationKind::Quarter,
                0,
                None,
            ),
            make_note(121, VoiceSlot::Voice2, 1, NoteDurationKind::Eighth, 0, None),
            make_note(
                122,
                VoiceSlot::Voice3,
                -3,
                NoteDurationKind::Sixteenth,
                0,
                None,
            ),
            make_note(123, VoiceSlot::Voice4, 4, NoteDurationKind::Whole, 0, None),
        ],
    };
    let layout = resolve_voice_column(&input, &config).map_err(|e| e.to_string())?;
    assert_eq!(
        layout.voice_stems.get(&VoiceSlot::Voice1),
        Some(&StemDirection::Up)
    );
    assert_eq!(
        layout.voice_stems.get(&VoiceSlot::Voice3),
        Some(&StemDirection::Down)
    );
    assert_eq!(
        layout.voice_stems.get(&VoiceSlot::Voice4),
        Some(&StemDirection::None)
    );
    let n4 = layout
        .noteheads
        .iter()
        .find(|n| n.note_id == 123)
        .ok_or_else(|| "缺少音符 123".to_string())?;
    assert_eq!(n4.shared_with_note_id, None);
    assert_eq!(
        n4.offset_reason,
        NoteheadOffsetReason::CrossVoiceUnisonSplit
    );
    verify_layout_collision_free(&layout, &config).map_err(|e| e.to_string())?;
    Ok(())
}

#[test]
fn test_duplicate_pitch_in_voice_and_too_many_voices_errors() -> Result<(), String> {
    let mut cfg_two = VoiceCollisionConfig::default();
    cfg_two.max_voices = 2;
    let three_voices = VoiceColumnInput {
        tick: 800,
        notes: vec![
            make_note(
                130,
                VoiceSlot::Voice1,
                3,
                NoteDurationKind::Quarter,
                0,
                None,
            ),
            make_note(
                131,
                VoiceSlot::Voice2,
                0,
                NoteDurationKind::Quarter,
                0,
                None,
            ),
            make_note(
                132,
                VoiceSlot::Voice3,
                -3,
                NoteDurationKind::Quarter,
                0,
                None,
            ),
        ],
    };
    let err_voices = resolve_voice_column(&three_voices, &cfg_two)
        .err()
        .ok_or_else(|| "应返回声部数超限错误".to_string())?;
    assert!(err_voices.to_string().contains("最大声部数"));

    let config = VoiceCollisionConfig::default();
    let dup_pitch = VoiceColumnInput {
        tick: 840,
        notes: vec![
            make_note(
                133,
                VoiceSlot::Voice1,
                2,
                NoteDurationKind::Quarter,
                0,
                None,
            ),
            make_note(134, VoiceSlot::Voice1, 2, NoteDurationKind::Half, 0, None),
        ],
    };
    let err_pitch = resolve_voice_column(&dup_pitch, &config)
        .err()
        .ok_or_else(|| "应返回同声部重复音位错误".to_string())?;
    assert!(err_pitch.to_string().contains("存在重复音位"));
    Ok(())
}

#[test]
fn test_bounding_box_and_voice_slot_helpers() -> Result<(), String> {
    let a = StaffBoundingBox::new(0.0, 1.0, -0.5, 0.5);
    let b = a.translated(2.0, 1.0);
    assert!((a.width() - 1.0).abs() < 1e-4);
    assert!((a.height() - 1.0).abs() < 1e-4);
    assert!((a.center_x() - 0.5).abs() < 1e-4);
    assert!(a.center_y().abs() < 1e-4);
    assert!(!a.intersects_with_padding(b, 0.05));
    let u = a.union(b);
    assert!((u.width() - 3.0).abs() < 1e-4);
    assert_eq!(VoiceSlot::from_index(0), Some(VoiceSlot::Voice1));
    assert_eq!(VoiceSlot::from_index(3), Some(VoiceSlot::Voice4));
    assert_eq!(VoiceSlot::from_index(4), None);
    assert_eq!(VoiceSlot::Voice2.index(), 1);
    Ok(())
}
