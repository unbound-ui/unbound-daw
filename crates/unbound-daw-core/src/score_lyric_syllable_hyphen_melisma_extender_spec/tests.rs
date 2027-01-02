use super::{
    HyphenBreakPolicy, LyricLayoutPolicy, LyricSpecError, LyricSyllableInput, MelismaEndKind,
    SyllableAlignment, SyllablePosition, SystemSpan, estimate_syllable_width_sp,
    format_report_summary_zh, is_cjk_char, is_leading_punctuation, is_trailing_punctuation,
    layout_lyrics,
};

fn single_system() -> Vec<SystemSpan> {
    vec![SystemSpan {
        system_index: 0,
        left_x_sp: 0.0,
        right_x_sp: 60.0,
        lowest_element_y_sp: 8.0,
        first_note_x_sp: 4.0,
        last_note_right_x_sp: 56.0,
    }]
}

fn two_systems() -> Vec<SystemSpan> {
    vec![
        SystemSpan {
            system_index: 0,
            left_x_sp: 0.0,
            right_x_sp: 40.0,
            lowest_element_y_sp: 8.0,
            first_note_x_sp: 4.0,
            last_note_right_x_sp: 36.0,
        },
        SystemSpan {
            system_index: 1,
            left_x_sp: 0.0,
            right_x_sp: 40.0,
            lowest_element_y_sp: 22.0,
            first_note_x_sp: 4.0,
            last_note_right_x_sp: 36.0,
        },
    ]
}

fn make_syl(
    id: u64,
    verse: u32,
    system: u32,
    onset: u64,
    x: f64,
    text: &str,
    position: SyllablePosition,
) -> LyricSyllableInput {
    LyricSyllableInput {
        syllable_id: id,
        verse_index: verse,
        system_index: system,
        bar_index: (onset / 3840) as u32,
        onset_tick: onset,
        note_anchor_x_sp: x,
        notehead_width_sp: 1.18,
        text: text.to_string(),
        position,
        melisma_end_x_sp: None,
        melisma_continues_next_system: false,
        force_left_align: false,
    }
}

#[test]
fn char_classification_and_width_estimate() {
    let policy = LyricLayoutPolicy::default();
    assert!(is_cjk_char('歌'));
    assert!(!is_cjk_char('A'));
    assert!(is_leading_punctuation('“'));
    assert!(is_trailing_punctuation('，'));
    let (w, lead, trail) = estimate_syllable_width_sp("“光，”", &policy);
    assert!(w > policy.cjk_char_width_sp);
    assert!(lead > 0.0);
    assert!(trail > 0.0);
}

#[test]
fn optical_center_aligns_punctuated_syllable() {
    let policy = LyricLayoutPolicy::default();
    let systems = single_system();
    let syllables = vec![make_syl(
        1,
        0,
        0,
        0,
        20.0,
        "love,",
        SyllablePosition::Single,
    )];
    let report = match layout_lyrics(&systems, &syllables, &policy) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.syllables.len(), 1);
    assert_eq!(
        report.syllables[0].alignment,
        SyllableAlignment::PunctuationOffsetCenter
    );
    assert!((report.syllables[0].optical_center_x_sp - 20.0).abs() < 1e-6);
}

#[test]
fn enforces_min_gap_and_widening_request() {
    let policy = LyricLayoutPolicy::default();
    let systems = single_system();
    let syllables = vec![
        make_syl(1, 0, 0, 0, 10.0, "光芒万丈", SyllablePosition::Single),
        make_syl(2, 0, 0, 480, 11.0, "星辰大海", SyllablePosition::Single),
    ];
    let report = match layout_lyrics(&systems, &syllables, &policy) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let gap = report.syllables[1].left_x_sp - report.syllables[0].right_x_sp;
    assert!(gap + 1e-6 >= policy.min_gap_sp);
    assert!(!report.widening_requests.is_empty());
    assert!(report.max_horizontal_shift_sp > 0.0);
}

#[test]
fn places_multiple_hyphens_across_wide_gap() {
    let policy = LyricLayoutPolicy::default();
    let systems = single_system();
    let syllables = vec![
        make_syl(1, 0, 0, 0, 6.0, "hal", SyllablePosition::Begin),
        make_syl(2, 0, 0, 960, 22.0, "le", SyllablePosition::Middle),
        make_syl(3, 0, 0, 1920, 28.0, "lu", SyllablePosition::End),
    ];
    let report = match layout_lyrics(&systems, &syllables, &policy) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let first_pair: Vec<_> = report
        .hyphens
        .iter()
        .filter(|h| h.from_syllable_id == 1 && h.to_syllable_id == 2)
        .collect();
    assert!(first_pair.len() >= 2);
    assert_eq!(report.total_cross_system_hyphens, 0);
}

#[test]
fn cross_system_hyphen_repeat_policy() {
    let policy = LyricLayoutPolicy::default();
    let systems = two_systems();
    let syllables = vec![
        make_syl(1, 0, 0, 0, 32.0, "for", SyllablePosition::Begin),
        make_syl(2, 0, 1, 960, 6.0, "ev", SyllablePosition::Middle),
        make_syl(3, 0, 1, 1920, 14.0, "er", SyllablePosition::End),
    ];
    let report = match layout_lyrics(&systems, &syllables, &policy) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.total_cross_system_hyphens, 1);
    assert!(report.hyphens.iter().any(|h| h.is_cross_system_trailing));
    assert!(report.hyphens.iter().any(|h| h.is_cross_system_leading));
}

#[test]
fn cross_system_hyphen_trailing_only_policy() {
    let mut policy = LyricLayoutPolicy::default();
    policy.system_break_policy = HyphenBreakPolicy::TrailingOnly;
    let systems = two_systems();
    let syllables = vec![
        make_syl(1, 0, 0, 0, 32.0, "a", SyllablePosition::Begin),
        make_syl(2, 0, 1, 960, 6.0, "men", SyllablePosition::End),
    ];
    let report = match layout_lyrics(&systems, &syllables, &policy) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert!(report.hyphens.iter().any(|h| h.is_cross_system_trailing));
    assert!(!report.hyphens.iter().any(|h| h.is_cross_system_leading));
}

#[test]
fn melisma_extender_standard_clamped_and_cross_system() {
    let policy = LyricLayoutPolicy::default();
    let systems = two_systems();
    let mut s1 = make_syl(1, 0, 0, 0, 6.0, "sing", SyllablePosition::Single);
    s1.melisma_end_x_sp = Some(18.0);
    let mut s2 = make_syl(2, 0, 0, 960, 26.0, "fly", SyllablePosition::Single);
    s2.melisma_continues_next_system = true;
    let mut s3 = make_syl(3, 0, 1, 1920, 8.0, "sky", SyllablePosition::Single);
    s3.melisma_end_x_sp = Some(48.0);

    let report = match layout_lyrics(&systems, &[s1, s2, s3], &policy) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    assert_eq!(report.extenders.len(), 3);
    assert_eq!(report.extenders[0].end_kind, MelismaEndKind::Standard);
    assert_eq!(
        report.extenders[1].end_kind,
        MelismaEndKind::SystemBreakOpen
    );
    assert_eq!(report.extenders[2].end_kind, MelismaEndKind::BarlineClamped);
    assert_eq!(report.total_cross_system_extenders, 1);
    assert_eq!(
        report.syllables[0].alignment,
        SyllableAlignment::LeftAligned
    );
}

#[test]
fn multi_verse_baseline_stacking_and_summary() {
    let policy = LyricLayoutPolicy::default();
    let systems = single_system();
    let syllables = vec![
        make_syl(1, 0, 0, 0, 12.0, "春", SyllablePosition::Single),
        make_syl(2, 1, 0, 0, 12.0, "夏", SyllablePosition::Single),
        make_syl(3, 2, 0, 0, 12.0, "秋", SyllablePosition::Single),
    ];
    let report = match layout_lyrics(&systems, &syllables, &policy) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "{e}");
            return;
        }
    };
    let y0 = match report.system_verse_baselines.get(&(0, 0)) {
        Some(v) => *v,
        None => {
            assert!(false, "缺少第 0 段基线");
            return;
        }
    };
    let y1 = match report.system_verse_baselines.get(&(0, 1)) {
        Some(v) => *v,
        None => {
            assert!(false, "缺少第 1 段基线");
            return;
        }
    };
    assert!(((y1 - y0) - policy.verse_baseline_spacing_sp).abs() < 1e-6);
    let summary = format_report_summary_zh(&report);
    assert!(summary.contains("歌词排版完成"));
}

#[test]
fn rejects_broken_hyphen_chain_and_invalid_policy() {
    let mut bad_policy = LyricLayoutPolicy::default();
    bad_policy.min_gap_sp = 0.01;
    assert!(matches!(
        bad_policy.validate(),
        Err(LyricSpecError::InvalidParameter(_))
    ));

    let policy = LyricLayoutPolicy::default();
    let systems = single_system();
    let dangling = vec![make_syl(1, 0, 0, 0, 10.0, "un", SyllablePosition::Begin)];
    assert!(matches!(
        layout_lyrics(&systems, &dangling, &policy),
        Err(LyricSpecError::InvalidLinkChain(_))
    ));

    let dup = vec![
        make_syl(7, 0, 0, 0, 10.0, "a", SyllablePosition::Single),
        make_syl(7, 0, 0, 480, 14.0, "b", SyllablePosition::Single),
    ];
    assert!(matches!(
        layout_lyrics(&systems, &dup, &policy),
        Err(LyricSpecError::DuplicateSyllableId(7))
    ));
}
