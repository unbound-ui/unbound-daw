use super::*;

fn sample_note(id: u64, tick: u64, sys: usize, x_sp: f64, lowest_y_sp: f64) -> NoteAnchor {
    NoteAnchor {
        note_id: id,
        tick,
        duration_ticks: 480,
        system_index: sys,
        x_sp,
        head_width_sp: 1.18,
        lowest_y_sp,
        tie_to_next: false,
        slur_melisma: false,
        is_rest: false,
    }
}

#[test]
fn parse_latin_hyphens_and_melisma() {
    let cfg = LyricAlignConfig::default();
    let tokens = parse_lyric_line(1, "Hel-lo beau-ti-ful world_ _", &cfg);
    assert!(tokens.is_ok());
    let list = match tokens {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(list.len(), 6);
    assert_eq!(list[0].kind, SyllableKind::Begin);
    assert_eq!(list[0].text, "Hel");
    assert_eq!(list[1].kind, SyllableKind::End);
    assert_eq!(list[2].kind, SyllableKind::Begin);
    assert_eq!(list[3].kind, SyllableKind::Middle);
    assert_eq!(list[4].kind, SyllableKind::End);
    assert_eq!(list[5].kind, SyllableKind::Single);
    assert_eq!(list[5].melisma_count, 2);
}

#[test]
fn parse_cjk_characters_and_elision() {
    let cfg = LyricAlignConfig::default();
    let tokens = parse_lyric_line(1, "明月几时有，", &cfg);
    assert!(tokens.is_ok());
    let list = match tokens {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(list.len(), 5);
    assert_eq!(list[0].text, "明");
    assert_eq!(list[4].text, "有，");
    assert_eq!(classify_script(&list[4].text), LyricScriptKind::Cjk);

    let elided = parse_lyric_line(2, "de~a", &cfg);
    assert!(elided.is_ok());
    if let Ok(ev) = elided {
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].kind, SyllableKind::Elision);
        assert!(ev[0].has_elision);
    }
}

#[test]
fn reject_invalid_inputs_with_chinese_errors() {
    let cfg = LyricAlignConfig::default();
    let err = parse_lyric_line(0, "la", &cfg);
    assert!(matches!(
        err,
        Err(LyricAlignError::InvalidVerseIndex { verse: 0 })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("歌词行号无效"));
    }

    let empty = parse_lyric_line(1, "   ", &cfg);
    assert!(matches!(empty, Err(LyricAlignError::EmptyLyricText)));

    let bad_hyphen = parse_lyric_line(1, "a--b", &cfg);
    assert!(matches!(
        bad_hyphen,
        Err(LyricAlignError::InvalidSyllableSequence { .. })
    ));

    let lead_under = parse_lyric_line(1, "_la", &cfg);
    assert!(matches!(
        lead_under,
        Err(LyricAlignError::InvalidSyllableSequence { .. })
    ));
}

#[test]
fn collision_avoidance_pushes_overlapping_syllables() {
    let cfg = LyricAlignConfig::default();
    let notes = vec![
        sample_note(1, 0, 0, 2.0, 4.0),
        sample_note(2, 480, 0, 3.0, 4.0),
        sample_note(3, 960, 0, 4.0, 4.0),
    ];
    let tokens = match parse_lyric_line(1, "strength through rhythm", &cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let report = match align_and_layout_lyrics(&notes, &tokens, &cfg) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.total_syllables, 3);
    assert_eq!(report.unresolved_overlaps, 0);
    assert!(report.systems[0].max_shift_abs_sp > 0.0);
    assert!(verify_zero_overlap(&report.systems[0], cfg.min_syllable_gap_sp).is_ok());
}

#[test]
fn hyphen_multi_placement_and_cross_system_split() {
    let cfg = LyricAlignConfig::default();
    let notes = vec![
        sample_note(1, 0, 0, 2.0, 4.0),
        sample_note(2, 480, 1, 2.0, 4.0),
        sample_note(3, 960, 1, 18.0, 4.0),
    ];
    let tokens = match parse_lyric_line(1, "al-le-lu", &cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let report = match align_and_layout_lyrics(&notes, &tokens, &cfg) {
        Ok(r) => r,
        Err(_) => return,
    };
    assert_eq!(report.split_cross_system_connectors, 1);
    assert!(report.total_hyphens >= 3);
    let has_start = report.systems[0]
        .connectors
        .iter()
        .any(|c| c.break_role == SystemBreakRole::StartHalf);
    let has_end = report.systems[1]
        .connectors
        .iter()
        .any(|c| c.break_role == SystemBreakRole::EndHalf);
    assert!(has_start);
    assert!(has_end);
}

#[test]
fn multi_verse_stacking_and_extender_line() {
    let cfg = LyricAlignConfig::default();
    let mut n1 = sample_note(1, 0, 0, 2.0, 3.5);
    n1.tie_to_next = true;
    let n2 = sample_note(2, 480, 0, 6.0, 4.5);
    let n3 = sample_note(3, 960, 0, 10.0, 4.0);
    let notes = vec![n1, n2, n3];

    let mut tokens = match parse_lyric_line(1, "glo_ ria", &cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    let v2 = match parse_lyric_line(2, "a_ men", &cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    tokens.extend(v2);

    let report = match align_and_layout_lyrics(&notes, &tokens, &cfg) {
        Ok(r) => r,
        Err(_) => return,
    };
    let sys = &report.systems[0];
    let y1 = sys.baseline_y_by_verse.get(&1).copied().unwrap_or(0.0);
    let y2 = sys.baseline_y_by_verse.get(&2).copied().unwrap_or(0.0);
    assert!((y1 - (4.5 + cfg.min_note_clear_below_sp)).abs() < 1e-6);
    assert!((y2 - (y1 + cfg.verse_line_spacing_sp)).abs() < 1e-6);
    assert!(report.total_extenders >= 2);
}

#[test]
fn reject_duplicate_notes_and_overflow_syllables() {
    let cfg = LyricAlignConfig::default();
    let dup = vec![
        sample_note(1, 0, 0, 1.0, 4.0),
        sample_note(1, 480, 0, 4.0, 4.0),
    ];
    let tokens = match parse_lyric_line(1, "a b", &cfg) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert!(matches!(
        align_and_layout_lyrics(&dup, &tokens, &cfg),
        Err(LyricAlignError::DuplicateNoteId { note_id: 1 })
    ));

    let short_notes = vec![sample_note(1, 0, 0, 1.0, 4.0)];
    assert!(matches!(
        align_and_layout_lyrics(&short_notes, &tokens, &cfg),
        Err(LyricAlignError::InvalidSyllableSequence { verse: 1, .. })
    ));
}
