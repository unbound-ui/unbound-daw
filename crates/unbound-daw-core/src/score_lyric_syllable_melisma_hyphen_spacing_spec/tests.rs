use super::{
    LyricNoteAnchor, LyricScriptKind, LyricSpacingConfig, LyricSpacingEngine, LyricSpacingError,
    LyricSyllableInput, SyllableAlignment, SyllablePart,
};
use std::collections::BTreeMap;

fn make_anchor(
    event_id: u64,
    column_index: usize,
    system_index: usize,
    note_x_sp: f64,
    lowest_content_y_sp: f64,
) -> LyricNoteAnchor {
    LyricNoteAnchor {
        event_id,
        column_index,
        system_index,
        note_x_sp,
        notehead_right_sp: note_x_sp + 0.59,
        lowest_content_y_sp,
        is_tied_continuation: false,
    }
}

fn make_syllable(
    verse_index: usize,
    event_id: u64,
    text: &str,
    part: SyllablePart,
    glyph_width_sp: f64,
) -> LyricSyllableInput {
    LyricSyllableInput {
        verse_index,
        event_id,
        text: text.to_string(),
        part,
        explicit_alignment: None,
        glyph_width_sp,
        leading_punct_width_sp: 0.0,
        trailing_punct_width_sp: 0.0,
        melisma_end_event_id: None,
        has_elision: false,
        script_override: None,
    }
}

#[test]
fn config_validation_rejects_invalid_thresholds() {
    let mut cfg = LyricSpacingConfig::default();
    assert!(cfg.validate().is_ok());

    cfg.min_syllable_gap_sp = 0.1;
    let err = cfg.validate().err();
    assert!(matches!(err, Some(LyricSpacingError::InvalidConfig(_))));
    if let Some(e) = err {
        assert!(e.to_string().contains("最小音节间距"));
    }

    let mut cfg2 = LyricSpacingConfig::default();
    cfg2.punctuation_optical_shift_ratio = 1.5;
    assert!(matches!(
        cfg2.validate(),
        Err(LyricSpacingError::InvalidConfig(_))
    ));

    let mut cfg3 = LyricSpacingConfig::default();
    cfg3.mm_per_sp = 4.0;
    assert!(matches!(
        cfg3.validate(),
        Err(LyricSpacingError::InvalidConfig(_))
    ));
}

#[test]
fn script_detection_handles_latin_cjk_and_mixed() {
    assert_eq!(
        LyricSpacingEngine::detect_script("Al"),
        LyricScriptKind::Latin
    );
    assert_eq!(
        LyricSpacingEngine::detect_script("明"),
        LyricScriptKind::Cjk
    );
    assert_eq!(
        LyricSpacingEngine::detect_script("爱A"),
        LyricScriptKind::Mixed
    );
}

#[test]
fn optical_center_and_melisma_left_edge_alignment() {
    let engine = LyricSpacingEngine::with_default_config();
    let anchors = vec![
        make_anchor(1, 0, 0, 10.0, 4.0),
        make_anchor(2, 1, 0, 20.0, 4.0),
        make_anchor(3, 2, 0, 26.0, 4.0),
    ];
    let mut s1 = make_syllable(0, 1, "day,", SyllablePart::Single, 3.0);
    s1.trailing_punct_width_sp = 0.5;
    let mut s2 = make_syllable(0, 2, "glow", SyllablePart::Single, 3.2);
    s2.melisma_end_event_id = Some(3);

    let plan = match engine.plan_layout(&anchors, &[s1, s2], &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(plan.syllables.len(), 2);
    let p1 = &plan.syllables[0];
    assert_eq!(p1.alignment, SyllableAlignment::OpticalCenter);
    assert!((p1.optical_offset_sp - 0.15).abs() < 1e-6);

    let p2 = &plan.syllables[1];
    assert_eq!(p2.alignment, SyllableAlignment::LeftEdge);
    assert!((p2.left_x_sp - (20.0 - 0.59)).abs() < 1e-6);

    assert_eq!(plan.melismas.len(), 1);
    let m = &plan.melismas[0];
    assert!(!m.is_system_break_start);
    assert!(!m.is_system_break_end);
    assert!(m.end_x_sp - m.start_x_sp >= engine.config().melisma_min_length_sp);
}

#[test]
fn hyphen_spacing_pushes_colliding_syllables_and_expands_columns() {
    let engine = LyricSpacingEngine::with_default_config();
    let anchors = vec![
        make_anchor(10, 0, 0, 5.0, 4.0),
        make_anchor(11, 1, 0, 7.0, 4.0),
    ];
    let inputs = vec![
        make_syllable(0, 10, "mu", SyllablePart::Begin, 2.2),
        make_syllable(0, 11, "sic", SyllablePart::End, 2.4),
    ];

    let plan = match engine.plan_layout(&anchors, &inputs, &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(plan.collision_report.overlap_count, 0);
    let gap = plan.syllables[1].left_x_sp - plan.syllables[0].right_x_sp;
    assert!(gap + 1e-6 >= engine.config().min_hyphenated_gap_sp());
    assert!(plan.syllables[1].pushed_right_sp > 0.0);
    assert_eq!(plan.hyphens.len(), 1);
    assert!(!plan.hyphens[0].is_continuation_break);
    assert!(!plan.column_expansions.is_empty());
}

#[test]
fn long_hyphen_gap_repeats_evenly() {
    let engine = LyricSpacingEngine::with_default_config();
    let anchors = vec![
        make_anchor(1, 0, 0, 5.0, 4.0),
        make_anchor(2, 1, 0, 25.0, 4.0),
    ];
    let inputs = vec![
        make_syllable(0, 1, "hal", SyllablePart::Begin, 2.0),
        make_syllable(0, 2, "lo", SyllablePart::End, 1.6),
    ];
    let plan = match engine.plan_layout(&anchors, &inputs, &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };
    assert!(plan.hyphens.len() >= 3);
    for pair in plan.hyphens.windows(2) {
        assert!(pair[1].center_x_sp > pair[0].center_x_sp);
    }
}

#[test]
fn cross_system_melisma_and_hyphen_split_cleanly() {
    let engine = LyricSpacingEngine::with_default_config();
    let anchors = vec![
        make_anchor(1, 0, 0, 20.0, 4.0),
        make_anchor(2, 1, 1, 6.0, 5.0),
        make_anchor(3, 2, 1, 14.0, 5.0),
        make_anchor(4, 3, 2, 8.0, 4.5),
    ];
    let mut s1 = make_syllable(0, 1, "sing", SyllablePart::Begin, 2.8);
    s1.melisma_end_event_id = Some(4);
    let s2 = make_syllable(0, 2, "ing", SyllablePart::End, 2.4);

    let mut bounds = BTreeMap::new();
    bounds.insert(0, (2.0, 30.0));
    bounds.insert(1, (2.0, 30.0));
    bounds.insert(2, (2.0, 30.0));

    let plan = match engine.plan_layout(&anchors, &[s1, s2], &bounds) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    assert_eq!(plan.hyphens.len(), 1);
    assert!(plan.hyphens[0].is_continuation_break);
    assert_eq!(plan.melismas.len(), 3);
    assert!(plan.melismas[0].is_system_break_start);
    assert!(!plan.melismas[0].is_system_break_end);
    assert!(plan.melismas[1].is_system_break_start);
    assert!(plan.melismas[1].is_system_break_end);
    assert!(!plan.melismas[2].is_system_break_start);
    assert!(plan.melismas[2].is_system_break_end);
    assert!(plan.system_span_sp(0) > 0.0);
}

#[test]
fn multi_verse_baselines_follow_2_1_sp_step() {
    let engine = LyricSpacingEngine::with_default_config();
    let anchors = vec![
        make_anchor(1, 0, 0, 10.0, 5.0),
        make_anchor(2, 1, 0, 16.0, 6.2),
    ];
    let inputs = vec![
        make_syllable(0, 1, "星", SyllablePart::Single, 1.4),
        make_syllable(1, 1, "月", SyllablePart::Single, 1.4),
        make_syllable(2, 2, "光", SyllablePart::Single, 1.4),
    ];
    let plan = match engine.plan_layout(&anchors, &inputs, &BTreeMap::new()) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "意外错误: {e}");
            return;
        }
    };

    let b0 = plan.baseline_for(0, 0).unwrap_or(0.0);
    let b1 = plan.baseline_for(1, 0).unwrap_or(0.0);
    let b2 = plan.baseline_for(2, 0).unwrap_or(0.0);
    assert!((b0 - 7.6).abs() < 1e-6);
    assert!((b1 - b0 - 2.1).abs() < 1e-6);
    assert!((b2 - b1 - 2.1).abs() < 1e-6);
    assert_eq!(plan.syllables_in_verse(0).len(), 1);
    assert_eq!(plan.hyphens_in_system(0).len(), 0);
    assert_eq!(plan.melismas_in_system(0).len(), 0);
}

#[test]
fn error_paths_return_simplified_chinese_messages() {
    let engine = LyricSpacingEngine::with_default_config();
    let anchors = vec![make_anchor(1, 0, 0, 10.0, 4.0)];

    let empty = make_syllable(0, 1, "   ", SyllablePart::Single, 1.5);
    assert!(matches!(
        engine.plan_layout(&anchors, &[empty], &BTreeMap::new()),
        Err(LyricSpacingError::EmptyText { .. })
    ));

    let dup_a = make_syllable(0, 1, "a", SyllablePart::Single, 1.0);
    let dup_b = make_syllable(0, 1, "b", SyllablePart::Single, 1.0);
    assert!(matches!(
        engine.plan_layout(&anchors, &[dup_a, dup_b], &BTreeMap::new()),
        Err(LyricSpacingError::DuplicateEventInVerse { .. })
    ));

    let missing = make_syllable(0, 99, "x", SyllablePart::Single, 1.0);
    assert!(matches!(
        engine.plan_layout(&anchors, &[missing], &BTreeMap::new()),
        Err(LyricSpacingError::MissingAnchor { .. })
    ));

    let mut bad_melisma = make_syllable(0, 1, "x", SyllablePart::Single, 1.0);
    bad_melisma.melisma_end_event_id = Some(404);
    assert!(matches!(
        engine.plan_layout(&anchors, &[bad_melisma], &BTreeMap::new()),
        Err(LyricSpacingError::MelismaRangeInvalid { .. })
    ));
}
