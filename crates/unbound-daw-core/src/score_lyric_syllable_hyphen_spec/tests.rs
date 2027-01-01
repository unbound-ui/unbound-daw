use super::{
    BarlineBoundary, LyricLayoutError, LyricSpecConfig, NoteAnchor, SyllableInput,
    SyllablePosition, VerticalObstacle, align_syllable_to_notehead, interpolate_hyphens,
    plan_lyric_layout, resolve_verse_vertical_bands, split_extender_across_barlines,
};

fn make_anchor(id: u64, center_x: f64, measure_index: u32, system_index: u32) -> NoteAnchor {
    NoteAnchor {
        id,
        center_x,
        notehead_width: 10.0,
        measure_index,
        system_index,
    }
}

fn make_syllable(
    verse_index: usize,
    position: SyllablePosition,
    text: &str,
    width: f64,
    anchor: NoteAnchor,
) -> SyllableInput {
    SyllableInput {
        verse_index,
        position,
        text: text.to_string(),
        width,
        has_melisma: false,
        leading_punct_width: 0.0,
        trailing_punct_width: 0.0,
        anchor,
        melisma_end_x: None,
        melisma_end_system: None,
    }
}

#[test]
fn align_centers_semantic_text_ignoring_punctuation() {
    let config = LyricSpecConfig::default();
    let mut input = make_syllable(
        0,
        SyllablePosition::Single,
        "“爱”",
        26.0,
        make_anchor(1, 100.0, 0, 0),
    );
    input.leading_punct_width = 4.0;
    input.trailing_punct_width = 6.0;

    let placed = align_syllable_to_notehead(&input, 26.0, &config).ok();
    assert!(placed.is_some());
    if let Some(p) = placed {
        assert!((p.semantic_center_x - 100.0).abs() < 1e-6);
        assert!((p.left_x - 88.0).abs() < 1e-6);
        assert!((p.right_x - 114.0).abs() < 1e-6);
    }
}

#[test]
fn align_melisma_shifts_toward_notehead_left() {
    let config = LyricSpecConfig::default();
    let mut input = make_syllable(
        0,
        SyllablePosition::Single,
        "长音",
        30.0,
        make_anchor(2, 100.0, 0, 0),
    );
    input.has_melisma = true;

    let placed = align_syllable_to_notehead(&input, 26.0, &config).ok();
    assert!(placed.is_some());
    if let Some(p) = placed {
        assert!(p.left_x > 85.0);
        assert!(p.left_x < 100.0);
    }
}

#[test]
fn empty_text_returns_chinese_error() {
    let config = LyricSpecConfig::default();
    let input = make_syllable(
        0,
        SyllablePosition::Single,
        "   ",
        10.0,
        make_anchor(9, 50.0, 0, 0),
    );
    let err = align_syllable_to_notehead(&input, 26.0, &config).err();
    assert_eq!(err, Some(LyricLayoutError::EmptyText { anchor_id: 9 }));
    if let Some(e) = err {
        assert!(e.to_string().contains("不能为空"));
    }
}

#[test]
fn interpolate_hyphens_equidistant_for_wide_gap() {
    let config = LyricSpecConfig::default();
    let left_in = make_syllable(
        0,
        SyllablePosition::Begin,
        "la",
        12.0,
        make_anchor(1, 50.0, 0, 0),
    );
    let right_in = make_syllable(
        0,
        SyllablePosition::End,
        "la",
        12.0,
        make_anchor(2, 162.0, 0, 0),
    );
    let left = align_syllable_to_notehead(&left_in, 26.0, &config).ok();
    let right = align_syllable_to_notehead(&right_in, 26.0, &config).ok();
    assert!(left.is_some() && right.is_some());
    if let (Some(l), Some(r)) = (left, right) {
        let hyphens = interpolate_hyphens(&l, &r, &config)
            .ok()
            .unwrap_or_default();
        assert_eq!(hyphens.len(), 3);
        let first_step = hyphens[0].center_x - l.right_x;
        let second_step = hyphens[1].center_x - hyphens[0].center_x;
        let third_step = hyphens[2].center_x - hyphens[1].center_x;
        let last_step = r.left_x - hyphens[2].center_x;
        assert!((first_step - second_step).abs() < 1e-6);
        assert!((second_step - third_step).abs() < 1e-6);
        assert!((third_step - last_step).abs() < 1e-6);
    }
}

#[test]
fn interpolate_hyphens_omits_when_gap_too_narrow() {
    let config = LyricSpecConfig::default();
    let left_in = make_syllable(
        0,
        SyllablePosition::Begin,
        "a",
        12.0,
        make_anchor(1, 50.0, 0, 0),
    );
    let right_in = make_syllable(
        0,
        SyllablePosition::End,
        "b",
        12.0,
        make_anchor(2, 66.0, 0, 0),
    );
    let left = align_syllable_to_notehead(&left_in, 26.0, &config).ok();
    let right = align_syllable_to_notehead(&right_in, 26.0, &config).ok();
    assert!(left.is_some() && right.is_some());
    if let (Some(l), Some(r)) = (left, right) {
        let hyphens = interpolate_hyphens(&l, &r, &config)
            .ok()
            .unwrap_or_default();
        assert!(hyphens.is_empty());
    }
}

#[test]
fn split_extender_truncates_and_continues_across_barline() {
    let config = LyricSpecConfig::default();
    let mut input = make_syllable(
        0,
        SyllablePosition::Single,
        "啊",
        14.0,
        make_anchor(1, 50.0, 0, 0),
    );
    input.has_melisma = true;
    let placed = align_syllable_to_notehead(&input, 26.0, &config).ok();
    assert!(placed.is_some());

    let barlines = [BarlineBoundary {
        x: 110.0,
        measure_after: 1,
        system_index: 0,
        is_system_break: false,
    }];

    if let Some(p) = placed {
        let segs = split_extender_across_barlines(&p, 160.0, 0, &barlines, &config)
            .ok()
            .unwrap_or_default();
        assert_eq!(segs.len(), 2);
        assert!(segs[0].truncated_at_barline);
        assert!(!segs[0].continued_from_barline);
        assert!((segs[0].end_x - 106.0).abs() < 1e-6);
        assert!(!segs[1].truncated_at_barline);
        assert!(segs[1].continued_from_barline);
        assert!((segs[1].start_x - 114.0).abs() < 1e-6);
        assert_eq!(segs[1].measure_index, 1);
    }
}

#[test]
fn split_extender_handles_system_break_continuation() {
    let config = LyricSpecConfig::default();
    let input = make_syllable(
        0,
        SyllablePosition::Single,
        "喔",
        12.0,
        make_anchor(1, 40.0, 0, 0),
    );
    let placed = align_syllable_to_notehead(&input, 26.0, &config).ok();
    assert!(placed.is_some());

    let barlines = [BarlineBoundary {
        x: 100.0,
        measure_after: 1,
        system_index: 0,
        is_system_break: true,
    }];

    if let Some(p) = placed {
        let segs = split_extender_across_barlines(&p, 80.0, 1, &barlines, &config)
            .ok()
            .unwrap_or_default();
        assert_eq!(segs.len(), 2);
        assert_eq!(segs[0].system_index, 0);
        assert!(segs[0].truncated_at_barline);
        assert_eq!(segs[1].system_index, 1);
        assert!(segs[1].continued_across_system);
        assert!((segs[1].start_x - 4.0).abs() < 1e-6);
    }
}

#[test]
fn vertical_avoidance_pushes_verse_below_obstacle_and_next_verse() {
    let config = LyricSpecConfig::default();
    let s1_in = make_syllable(
        0,
        SyllablePosition::Single,
        "一",
        16.0,
        make_anchor(1, 60.0, 0, 0),
    );
    let s2_in = make_syllable(
        1,
        SyllablePosition::Single,
        "二",
        16.0,
        make_anchor(2, 60.0, 0, 0),
    );
    let s1 = align_syllable_to_notehead(&s1_in, 26.0, &config).ok();
    let s2 = align_syllable_to_notehead(&s2_in, 26.0, &config).ok();
    assert!(s1.is_some() && s2.is_some());

    let obstacles = [VerticalObstacle {
        left_x: 40.0,
        right_x: 80.0,
        top_y: 10.0,
        bottom_y: 30.0,
        system_index: 0,
    }];

    if let (Some(a), Some(b)) = (s1, s2) {
        let bands = resolve_verse_vertical_bands(&[a, b], &obstacles, &config)
            .ok()
            .unwrap_or_default();
        assert_eq!(bands.len(), 2);
        assert!(bands[0].top_y >= 33.0 - 1e-6);
        assert!(bands[0].shifted_amount > 0.0);
        assert!(bands[1].top_y >= bands[0].bottom_y + config.verse_gap - 1e-6);
    }
}

#[test]
fn plan_lyric_layout_is_deterministic_and_reports_counts() {
    let config = LyricSpecConfig::default();
    let mut m1 = make_syllable(
        0,
        SyllablePosition::Begin,
        "歌",
        12.0,
        make_anchor(1, 40.0, 0, 0),
    );
    m1.has_melisma = false;
    let m2 = make_syllable(
        0,
        SyllablePosition::Middle,
        "声",
        12.0,
        make_anchor(2, 110.0, 0, 0),
    );
    let mut m3 = make_syllable(
        0,
        SyllablePosition::End,
        "长",
        12.0,
        make_anchor(3, 126.0, 0, 0),
    );
    m3.has_melisma = true;
    m3.melisma_end_x = Some(210.0);
    m3.melisma_end_system = Some(0);

    let barlines = [BarlineBoundary {
        x: 165.0,
        measure_after: 1,
        system_index: 0,
        is_system_break: false,
    }];
    let obstacles = [VerticalObstacle {
        left_x: 30.0,
        right_x: 50.0,
        top_y: 14.0,
        bottom_y: 22.0,
        system_index: 0,
    }];

    let first = plan_lyric_layout(
        &[m1.clone(), m2.clone(), m3.clone()],
        &barlines,
        &obstacles,
        &config,
    )
    .ok();
    let second = plan_lyric_layout(&[m1, m2, m3], &barlines, &obstacles, &config).ok();
    assert!(first.is_some() && second.is_some());
    if let (Some(a), Some(b)) = (first, second) {
        assert_eq!(a.layout_digest, b.layout_digest);
        assert_eq!(a.omitted_hyphen_gaps, 1);
        assert_eq!(a.truncated_extender_count, 1);
        assert_eq!(a.extenders.len(), 2);
        assert!(!a.hyphens.is_empty());
    }
}

#[test]
fn unsorted_barlines_and_syllables_fail_in_chinese() {
    let config = LyricSpecConfig::default();
    let barlines = [
        BarlineBoundary {
            x: 120.0,
            measure_after: 1,
            system_index: 0,
            is_system_break: false,
        },
        BarlineBoundary {
            x: 90.0,
            measure_after: 2,
            system_index: 0,
            is_system_break: false,
        },
    ];
    let err = plan_lyric_layout(&[], &barlines, &[], &config).err();
    assert_eq!(err, Some(LyricLayoutError::UnsortedBarlines));
    if let Some(e) = err {
        assert!(e.to_string().contains("小节线"));
    }

    let s1 = make_syllable(
        0,
        SyllablePosition::Single,
        "甲",
        10.0,
        make_anchor(1, 100.0, 0, 0),
    );
    let s2 = make_syllable(
        0,
        SyllablePosition::Single,
        "乙",
        10.0,
        make_anchor(2, 50.0, 0, 0),
    );
    let err2 = plan_lyric_layout(&[s1, s2], &[], &[], &config).err();
    assert_eq!(
        err2,
        Some(LyricLayoutError::UnsortedSyllables { verse_index: 0 })
    );
    if let Some(e) = err2 {
        assert!(e.to_string().contains("递增排序"));
    }
}

#[test]
fn invalid_config_rejected() {
    let mut config = LyricSpecConfig::default();
    config.preferred_hyphen_spacing = 60.0;
    let err = config.validate().err();
    assert!(matches!(err, Some(LyricLayoutError::InvalidConfig { .. })));
    if let Some(e) = err {
        assert!(e.to_string().contains("配置无效"));
    }
}
