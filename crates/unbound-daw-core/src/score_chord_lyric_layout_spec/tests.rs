use super::{
    ChordCollisionPolicy, ChordLyricLayoutConfig, ChordSymbolInput, LyricHorizontalAlign,
    LyricLineKey, LyricSyllabic, LyricSyllableInput, NoteheadColumnInput, ScoreChordLyricError,
    ScoreChordLyricInput, compute_plan_fingerprint_fnv1a64, estimate_text_width_sp,
    ledger_line_avoidance_lift_sp, solve_score_chord_lyric_layout, verify_layout_invariants,
};

fn base_columns() -> Vec<NoteheadColumnInput> {
    vec![
        NoteheadColumnInput {
            column_index: 0,
            bar_index: 0,
            onset_ticks: 0,
            notehead_center_x_sp: 5.0,
            current_column_width_sp: 2.2,
            highest_note_y_sp: 0.5,
            highest_stem_or_slur_y_sp: -0.5,
            lowest_obstacle_y_sp: 4.5,
            upper_ledger_lines: 0,
        },
        NoteheadColumnInput {
            column_index: 1,
            bar_index: 0,
            onset_ticks: 480,
            notehead_center_x_sp: 7.2,
            current_column_width_sp: 2.2,
            highest_note_y_sp: -2.0,
            highest_stem_or_slur_y_sp: -2.5,
            lowest_obstacle_y_sp: 4.2,
            upper_ledger_lines: 2,
        },
        NoteheadColumnInput {
            column_index: 2,
            bar_index: 1,
            onset_ticks: 0,
            notehead_center_x_sp: 12.0,
            current_column_width_sp: 2.4,
            highest_note_y_sp: 1.0,
            highest_stem_or_slur_y_sp: 0.0,
            lowest_obstacle_y_sp: 5.0,
            upper_ledger_lines: 0,
        },
    ]
}

#[test]
fn solves_lyrics_with_hyphens_and_extender_without_collision() -> Result<(), ScoreChordLyricError> {
    let line = LyricLineKey::new(1, 0, 1);
    let input = ScoreChordLyricInput {
        system_index: 0,
        system_highest_y_sp: 0.0,
        system_lowest_y_sp: 4.0,
        columns: base_columns(),
        lyrics: vec![
            LyricSyllableInput {
                syllable_id: 1,
                line,
                bar_index: 0,
                onset_ticks: 0,
                column_index: 0,
                anchor_x_sp: 5.0,
                melisma_end_x_sp: None,
                text: String::from("wonder"),
                syllabic: LyricSyllabic::Begin,
                has_extender: false,
            },
            LyricSyllableInput {
                syllable_id: 2,
                line,
                bar_index: 0,
                onset_ticks: 480,
                column_index: 1,
                anchor_x_sp: 7.2,
                melisma_end_x_sp: None,
                text: String::from("ful"),
                syllabic: LyricSyllabic::Middle,
                has_extender: false,
            },
            LyricSyllableInput {
                syllable_id: 3,
                line,
                bar_index: 1,
                onset_ticks: 0,
                column_index: 2,
                anchor_x_sp: 12.0,
                melisma_end_x_sp: Some(18.0),
                text: String::from("星辰"),
                syllabic: LyricSyllabic::End,
                has_extender: true,
            },
        ],
        chords: vec![],
    };

    let config = ChordLyricLayoutConfig::default();
    let plan = solve_score_chord_lyric_layout(&input, &config)?;
    verify_layout_invariants(&plan, &config)?;

    let placed =
        plan.lyrics_by_line
            .get(&line)
            .ok_or(ScoreChordLyricError::InvariantViolation {
                reason: "未找到测试歌词行",
            })?;
    assert_eq!(placed.len(), 3);
    assert!(placed[1].bounds.x >= placed[0].bounds.right() + config.hyphen_min_width_sp);
    assert!(placed[2].bounds.x >= placed[1].bounds.right() + config.hyphen_min_width_sp);
    assert_eq!(plan.hyphens.len(), 2);
    assert_eq!(plan.extenders.len(), 1);
    assert!(plan.extenders[0].end_x_sp > plan.extenders[0].start_x_sp);
    assert!(plan.column_expansions_sp.contains_key(&0));
    Ok(())
}

#[test]
fn chords_avoid_high_ledger_lines_and_lift_tiers() -> Result<(), ScoreChordLyricError> {
    let input = ScoreChordLyricInput {
        system_index: 1,
        system_highest_y_sp: 0.0,
        system_lowest_y_sp: 4.0,
        columns: base_columns(),
        lyrics: vec![],
        chords: vec![
            ChordSymbolInput {
                chord_id: 10,
                bar_index: 0,
                onset_ticks: 0,
                column_index: 0,
                anchor_x_sp: 5.0,
                label: String::from("Cmaj9(#11)"),
                upper_ledger_lines: 0,
            },
            ChordSymbolInput {
                chord_id: 11,
                bar_index: 0,
                onset_ticks: 480,
                column_index: 1,
                anchor_x_sp: 7.2,
                label: String::from("G13(b9,#11)"),
                upper_ledger_lines: 3,
            },
            ChordSymbolInput {
                chord_id: 12,
                bar_index: 1,
                onset_ticks: 0,
                column_index: 2,
                anchor_x_sp: 12.0,
                label: String::from("Am7"),
                upper_ledger_lines: 1,
            },
        ],
    };

    let config = ChordLyricLayoutConfig::default();
    let plan = solve_score_chord_lyric_layout(&input, &config)?;
    let expected_lift = ledger_line_avoidance_lift_sp(3, config.ledger_line_clearance_sp);
    assert!((plan.chord_max_ledger_lift_sp - expected_lift).abs() < 1e-9);
    assert!(
        plan.chord_base_baseline_y_sp <= -expected_lift - config.chord_preferred_vertical_gap_sp
    );

    let bar0 = plan
        .chords_by_bar
        .get(&0)
        .ok_or(ScoreChordLyricError::InvariantViolation {
            reason: "未找到第 0 小节和弦",
        })?;
    assert_eq!(bar0.len(), 2);
    assert!(bar0[1].tier_index >= 1);
    assert!(bar0[1].baseline_y_sp < bar0[0].baseline_y_sp);
    assert!((bar0[1].ledger_avoidance_lift_sp - expected_lift).abs() < 1e-9);

    let mut shift_cfg = config.clone();
    shift_cfg.chord_collision_policy = ChordCollisionPolicy::ShiftHorizontalOnly;
    let shift_plan = solve_score_chord_lyric_layout(&input, &shift_cfg)?;
    let shift_bar0 =
        shift_plan
            .chords_by_bar
            .get(&0)
            .ok_or(ScoreChordLyricError::InvariantViolation {
                reason: "未找到平移策略和弦",
            })?;
    assert_eq!(shift_bar0[0].tier_index, 0);
    assert_eq!(shift_bar0[1].tier_index, 0);
    assert!(
        shift_bar0[1].bounds.x
            >= shift_bar0[0].bounds.right() + shift_cfg.chord_horizontal_gap_sp - 1e-6
    );
    Ok(())
}

#[test]
fn multi_voice_and_multi_verse_baselines_are_monotonic() -> Result<(), ScoreChordLyricError> {
    let v0_s1 = LyricLineKey::new(0, 0, 1);
    let v0_s2 = LyricLineKey::new(0, 0, 2);
    let v1_s1 = LyricLineKey::new(0, 1, 1);

    let input = ScoreChordLyricInput {
        system_index: 2,
        system_highest_y_sp: 0.0,
        system_lowest_y_sp: 4.5,
        columns: base_columns(),
        lyrics: vec![
            LyricSyllableInput {
                syllable_id: 21,
                line: v1_s1,
                bar_index: 0,
                onset_ticks: 0,
                column_index: 0,
                anchor_x_sp: 5.0,
                melisma_end_x_sp: None,
                text: String::from("低"),
                syllabic: LyricSyllabic::Single,
                has_extender: false,
            },
            LyricSyllableInput {
                syllable_id: 22,
                line: v0_s2,
                bar_index: 0,
                onset_ticks: 0,
                column_index: 0,
                anchor_x_sp: 5.0,
                melisma_end_x_sp: None,
                text: String::from("二"),
                syllabic: LyricSyllabic::Single,
                has_extender: false,
            },
            LyricSyllableInput {
                syllable_id: 23,
                line: v0_s1,
                bar_index: 0,
                onset_ticks: 0,
                column_index: 0,
                anchor_x_sp: 5.0,
                melisma_end_x_sp: None,
                text: String::from("一"),
                syllabic: LyricSyllabic::Single,
                has_extender: false,
            },
        ],
        chords: vec![],
    };

    let mut config = ChordLyricLayoutConfig::default();
    config.lyric_align = LyricHorizontalAlign::LeftAlignToNotehead;
    let plan = solve_score_chord_lyric_layout(&input, &config)?;

    let y_v0_s1 = plan.lyric_baselines_sp.get(&v0_s1).copied().ok_or(
        ScoreChordLyricError::InvariantViolation {
            reason: "缺少声部 0 第一段基线",
        },
    )?;
    let y_v0_s2 = plan.lyric_baselines_sp.get(&v0_s2).copied().ok_or(
        ScoreChordLyricError::InvariantViolation {
            reason: "缺少声部 0 第二段基线",
        },
    )?;
    let y_v1_s1 = plan.lyric_baselines_sp.get(&v1_s1).copied().ok_or(
        ScoreChordLyricError::InvariantViolation {
            reason: "缺少声部 1 第一段基线",
        },
    )?;

    assert!((y_v0_s2 - y_v0_s1 - config.verse_baseline_step_sp).abs() < 1e-9);
    assert!(
        (y_v1_s1 - y_v0_s2 - (config.verse_baseline_step_sp + config.voice_block_gap_sp)).abs()
            < 1e-9
    );
    Ok(())
}

#[test]
fn fingerprint_is_deterministic_across_input_order() -> Result<(), ScoreChordLyricError> {
    let line = LyricLineKey::new(0, 0, 1);
    let cols = base_columns();
    let syl_a = LyricSyllableInput {
        syllable_id: 1,
        line,
        bar_index: 0,
        onset_ticks: 0,
        column_index: 0,
        anchor_x_sp: 5.0,
        melisma_end_x_sp: None,
        text: String::from("晴"),
        syllabic: LyricSyllabic::Begin,
        has_extender: false,
    };
    let syl_b = LyricSyllableInput {
        syllable_id: 2,
        line,
        bar_index: 0,
        onset_ticks: 480,
        column_index: 1,
        anchor_x_sp: 7.2,
        melisma_end_x_sp: None,
        text: String::from("天"),
        syllabic: LyricSyllabic::End,
        has_extender: false,
    };
    let chord_a = ChordSymbolInput {
        chord_id: 1,
        bar_index: 0,
        onset_ticks: 0,
        column_index: 0,
        anchor_x_sp: 5.0,
        label: String::from("C"),
        upper_ledger_lines: 0,
    };
    let chord_b = ChordSymbolInput {
        chord_id: 2,
        bar_index: 1,
        onset_ticks: 0,
        column_index: 2,
        anchor_x_sp: 12.0,
        label: String::from("F"),
        upper_ledger_lines: 0,
    };

    let input_one = ScoreChordLyricInput {
        system_index: 0,
        system_highest_y_sp: 0.0,
        system_lowest_y_sp: 4.0,
        columns: cols.clone(),
        lyrics: vec![syl_a.clone(), syl_b.clone()],
        chords: vec![chord_a.clone(), chord_b.clone()],
    };
    let input_two = ScoreChordLyricInput {
        system_index: 0,
        system_highest_y_sp: 0.0,
        system_lowest_y_sp: 4.0,
        columns: cols.into_iter().rev().collect(),
        lyrics: vec![syl_b, syl_a],
        chords: vec![chord_b, chord_a],
    };

    let config = ChordLyricLayoutConfig::default();
    let plan_one = solve_score_chord_lyric_layout(&input_one, &config)?;
    let plan_two = solve_score_chord_lyric_layout(&input_two, &config)?;

    assert_eq!(plan_one.fingerprint_fnv1a64, plan_two.fingerprint_fnv1a64);
    assert_eq!(
        plan_one.fingerprint_fnv1a64,
        compute_plan_fingerprint_fnv1a64(&plan_one)
    );
    assert!(estimate_text_width_sp("歌", 0.62, 1.15) > estimate_text_width_sp("a", 0.62, 1.15));
    Ok(())
}

#[test]
fn rejects_invalid_inputs_with_chinese_errors() {
    let mut bad_cfg = ChordLyricLayoutConfig::default();
    bad_cfg.verse_baseline_step_sp = 0.5;
    let cfg_input = ScoreChordLyricInput {
        system_index: 0,
        system_highest_y_sp: 0.0,
        system_lowest_y_sp: 4.0,
        columns: base_columns(),
        lyrics: vec![],
        chords: vec![],
    };
    let cfg_err = solve_score_chord_lyric_layout(&cfg_input, &bad_cfg);
    assert!(matches!(
        cfg_err,
        Err(ScoreChordLyricError::InvalidConfig { .. })
    ));
    if let Err(err) = cfg_err {
        assert!(err.to_string().contains("歌词段间距"));
    }

    let dup_input = ScoreChordLyricInput {
        system_index: 0,
        system_highest_y_sp: 0.0,
        system_lowest_y_sp: 4.0,
        columns: base_columns(),
        lyrics: vec![
            LyricSyllableInput {
                syllable_id: 9,
                line: LyricLineKey::new(0, 0, 1),
                bar_index: 0,
                onset_ticks: 0,
                column_index: 0,
                anchor_x_sp: 5.0,
                melisma_end_x_sp: None,
                text: String::from("a"),
                syllabic: LyricSyllabic::Single,
                has_extender: false,
            },
            LyricSyllableInput {
                syllable_id: 9,
                line: LyricLineKey::new(0, 0, 1),
                bar_index: 0,
                onset_ticks: 480,
                column_index: 1,
                anchor_x_sp: 7.2,
                melisma_end_x_sp: None,
                text: String::from("b"),
                syllabic: LyricSyllabic::Single,
                has_extender: false,
            },
        ],
        chords: vec![],
    };
    let dup_err = solve_score_chord_lyric_layout(&dup_input, &ChordLyricLayoutConfig::default());
    assert!(matches!(
        dup_err,
        Err(ScoreChordLyricError::DuplicateSyllableId { syllable_id: 9 })
    ));
    if let Err(err) = dup_err {
        assert!(err.to_string().contains("重复"));
    }
}
