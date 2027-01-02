use super::*;

fn sample_token(
    id: u64,
    verse: u32,
    system: u32,
    col: u32,
    x: f64,
    text: &str,
    width: f64,
    syllabic: SyllabicKind,
) -> LyricTokenInput {
    LyricTokenInput {
        token_id: id,
        verse_index: verse,
        system_index: system,
        column_index: col,
        note_center_x_sp: x,
        notehead_right_x_sp: x + 0.59,
        lowest_content_y_sp: 4.0,
        text: text.to_string(),
        text_width_sp: width,
        syllabic,
        alignment: LyricAlignment::NoteCenter,
        melisma_end_system: None,
        melisma_end_x_sp: None,
        system_break_left_margin_sp: 1.0,
    }
}

#[test]
fn style_presets_validate_and_convert_mm() {
    for preset in [
        LyricStylePreset::StandardScore,
        LyricStylePreset::ChoralCompact,
        LyricStylePreset::LeadSheetWide,
    ] {
        let style = LyricStyleSpec::from_preset(preset);
        assert!(style.validate().is_ok());
        let mm = style.sp_to_mm(2.0);
        assert!(mm > 2.5 && mm < 4.5);
    }

    let mut invalid = LyricStyleSpec::default();
    invalid.min_syllable_gap_sp = 0.1;
    let err = invalid.validate().err().map(|e| e.message_zh());
    assert!(err.is_some());
    assert!(err.as_deref().is_some_and(|m| m.contains("最小水平间距")));
}

#[test]
fn syllable_collision_pushes_right_and_records_adjustment() {
    let style = LyricStyleSpec::default();
    let tokens = vec![
        sample_token(1, 1, 0, 0, 2.0, "长音节词", 4.0, SyllabicKind::Single),
        sample_token(2, 1, 0, 1, 4.0, "紧邻", 2.0, SyllabicKind::Single),
    ];

    let result = layout_lyrics(&tokens, &style);
    assert!(result.is_ok());
    let layout = result.ok();
    assert!(layout.is_some());
    if let Some(layout) = layout {
        assert_eq!(layout.pushed_syllable_count, 1);
        assert_eq!(layout.column_adjustments.len(), 1);
        let gap = layout.syllables[1].left_x_sp - layout.syllables[0].right_x_sp;
        assert!((gap - style.min_syllable_gap_sp).abs() < 1e-6);
        let audit = audit_lyric_layout(&layout, &style);
        assert!(audit.is_clean);
    }
}

#[test]
fn multi_hyphen_distribution_respects_max_gap() {
    let style = LyricStyleSpec::default();
    let tokens = vec![
        sample_token(10, 1, 0, 0, 2.0, "beau", 2.0, SyllabicKind::Begin),
        sample_token(11, 1, 0, 1, 18.0, "ti", 1.2, SyllabicKind::Middle),
        sample_token(12, 1, 0, 2, 22.0, "ful", 1.6, SyllabicKind::End),
    ];

    let layout = layout_lyrics(&tokens, &style);
    assert!(layout.is_ok());
    if let Ok(layout) = layout {
        assert!(layout.hyphen_count >= 3);
        let first_span_hyphens: Vec<&HyphenSegment> = layout
            .hyphens
            .iter()
            .filter(|h| h.from_token_id == 10 && h.to_token_id == 11)
            .collect();
        assert!(first_span_hyphens.len() >= 2);
        for pair in first_span_hyphens.windows(2) {
            let spacing = pair[1].center_x_sp - pair[0].center_x_sp;
            assert!(spacing <= style.max_hyphen_gap_sp + 1e-6);
        }
        let audit = audit_lyric_layout(&layout, &style);
        assert!(audit.is_clean);
    }
}

#[test]
fn system_break_hyphen_creates_dual_open_segments() {
    let style = LyricStyleSpec::default();
    let tokens = vec![
        sample_token(20, 1, 0, 5, 16.0, "mel", 1.5, SyllabicKind::Begin),
        sample_token(21, 1, 1, 0, 4.0, "o", 1.0, SyllabicKind::Middle),
        sample_token(22, 1, 1, 1, 8.0, "dy", 1.2, SyllabicKind::End),
    ];

    let layout = layout_lyrics(&tokens, &style);
    assert!(layout.is_ok());
    if let Ok(layout) = layout {
        let break_hyphens: Vec<&HyphenSegment> = layout
            .hyphens
            .iter()
            .filter(|h| h.is_system_break)
            .collect();
        assert_eq!(break_hyphens.len(), 2);
        assert_eq!(break_hyphens[0].system_index, 0);
        assert_eq!(break_hyphens[1].system_index, 1);
    }
}

#[test]
fn melisma_same_and_cross_system_segments() {
    let style = LyricStyleSpec::default();
    let mut same_sys = sample_token(30, 1, 0, 0, 2.0, "ah", 1.2, SyllabicKind::Single);
    same_sys.melisma_end_system = Some(0);
    same_sys.melisma_end_x_sp = Some(8.0);

    let mut cross_sys = sample_token(31, 1, 0, 3, 15.0, "oh", 1.2, SyllabicKind::Single);
    cross_sys.melisma_end_system = Some(1);
    cross_sys.melisma_end_x_sp = Some(6.0);
    cross_sys.system_break_left_margin_sp = 1.5;

    let layout = layout_lyrics(&[same_sys, cross_sys], &style);
    assert!(layout.is_ok());
    if let Ok(layout) = layout {
        assert_eq!(layout.melisma_count, 3);
        let open_end = layout.melismas.iter().filter(|m| m.is_open_end).count();
        let cont = layout.melismas.iter().filter(|m| m.is_continuation).count();
        assert_eq!(open_end, 1);
        assert_eq!(cont, 1);
        let audit = audit_lyric_layout(&layout, &style);
        assert!(audit.is_clean);
    }
}

#[test]
fn multi_verse_baselines_stack_monotonically() {
    let style = LyricStyleSpec::default();
    let mut t1 = sample_token(40, 1, 0, 0, 4.0, "第1段", 2.0, SyllabicKind::Single);
    t1.lowest_content_y_sp = 5.0;
    let mut t2 = sample_token(41, 2, 0, 0, 4.0, "第2段", 2.0, SyllabicKind::Single);
    t2.lowest_content_y_sp = 4.2;
    let mut t3 = sample_token(42, 3, 0, 0, 4.0, "第3段", 2.0, SyllabicKind::Single);
    t3.lowest_content_y_sp = 4.0;

    let layout = layout_lyrics(&[t3, t1, t2], &style);
    assert!(layout.is_ok());
    if let Ok(layout) = layout {
        assert_eq!(layout.verse_baselines.len(), 3);
        let y1 = layout.verse_baselines[0].baseline_y_sp;
        let y2 = layout.verse_baselines[1].baseline_y_sp;
        let y3 = layout.verse_baselines[2].baseline_y_sp;
        assert!((y1 - (5.0 + style.min_clearance_below_staff_sp)).abs() < 1e-6);
        assert!((y2 - y1 - style.verse_line_spacing_sp).abs() < 1e-6);
        assert!((y3 - y2 - style.verse_line_spacing_sp).abs() < 1e-6);
        let audit = audit_lyric_layout(&layout, &style);
        assert!(audit.is_clean);
    }
}

#[test]
fn punctuation_excluded_alignment_shifts_center() {
    let style = LyricStyleSpec::default();
    let mut token = sample_token(50, 1, 0, 0, 10.0, "love,", 2.5, SyllabicKind::Single);
    token.alignment = LyricAlignment::PunctuationExcluded;

    let layout = layout_lyrics(&[token], &style);
    assert!(layout.is_ok());
    if let Ok(layout) = layout {
        let placed = &layout.syllables[0];
        assert!(placed.punctuation_shift_sp > 0.0);
        let core_center = placed.left_x_sp + (2.5 * punctuation_visual_ratio("love,")) * 0.5;
        assert!((core_center - 10.0).abs() < 1e-6);
    }
}

#[test]
fn duplicate_id_and_invalid_inputs_return_chinese_errors() {
    let style = LyricStyleSpec::default();
    let a = sample_token(60, 1, 0, 0, 2.0, "词一", 1.5, SyllabicKind::Single);
    let b = sample_token(60, 1, 0, 1, 5.0, "词二", 1.5, SyllabicKind::Single);
    let dup = layout_lyrics(&[a, b], &style);
    assert!(dup.is_err());
    if let Err(err) = dup {
        assert!(err.message_zh().contains("重复"));
    }

    let zero_verse = sample_token(61, 0, 0, 0, 2.0, "错段", 1.5, SyllabicKind::Single);
    let err_v = layout_lyrics(&[zero_verse], &style);
    assert!(err_v.is_err());
    if let Err(err) = err_v {
        assert!(err.message_zh().contains("段号无效"));
    }

    let empty_text = sample_token(62, 1, 0, 0, 2.0, "   ", 1.5, SyllabicKind::Single);
    let err_t = layout_lyrics(&[empty_text], &style);
    assert!(err_t.is_err());
    if let Err(err) = err_t {
        assert!(err.message_zh().contains("为空"));
    }
}

#[test]
fn deterministic_fingerprint_is_stable() {
    let style = LyricStyleSpec::default();
    let t1 = sample_token(70, 1, 0, 0, 3.0, "sing", 2.0, SyllabicKind::Single);
    let t2 = sample_token(71, 1, 0, 1, 7.0, "song", 2.0, SyllabicKind::Single);
    let run1 = layout_lyrics(&[t2.clone(), t1.clone()], &style);
    let run2 = layout_lyrics(&[t1, t2], &style);
    assert!(run1.is_ok() && run2.is_ok());
    if let (Ok(r1), Ok(r2)) = (run1, run2) {
        assert_eq!(r1.fingerprint_fnv1a, r2.fingerprint_fnv1a);
    }
}
