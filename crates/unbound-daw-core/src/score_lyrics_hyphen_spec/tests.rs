use super::*;

fn sample_systems() -> Vec<SystemBounds> {
    vec![
        SystemBounds {
            system_index: 0,
            left_x_sp: 0.0,
            right_x_sp: 40.0,
            staff_bottom_y_sp: 10.0,
        },
        SystemBounds {
            system_index: 1,
            left_x_sp: 0.0,
            right_x_sp: 40.0,
            staff_bottom_y_sp: 26.0,
        },
    ]
}

fn make_anchor(
    note_id: u64,
    bar_index: u32,
    system_index: u32,
    x_sp: f64,
    text: &str,
    position: SyllablePosition,
) -> LyricAnchor {
    LyricAnchor {
        note_id,
        bar_index,
        system_index,
        x_sp,
        notehead_width_sp: 1.18,
        text: text.to_string(),
        position,
        style: LyricStyle::Normal,
        extender_end_x_sp: None,
        extender_end_system_index: None,
        has_elision: false,
    }
}

#[test]
fn utf8_syllable_splitting_latin_and_cjk() {
    let latin = split_utf8_lyrics("Hal-le-lu-jah glo-ry_");
    assert_eq!(latin.len(), 6);
    assert_eq!(latin[0].text, "Hal");
    assert_eq!(latin[0].position, SyllablePosition::Begin);
    assert_eq!(latin[1].text, "le");
    assert_eq!(latin[1].position, SyllablePosition::Middle);
    assert_eq!(latin[2].text, "lu");
    assert_eq!(latin[2].position, SyllablePosition::Middle);
    assert_eq!(latin[3].text, "jah");
    assert_eq!(latin[3].position, SyllablePosition::End);
    assert_eq!(latin[4].text, "glo");
    assert_eq!(latin[4].position, SyllablePosition::Begin);
    assert_eq!(latin[5].text, "ry");
    assert_eq!(latin[5].position, SyllablePosition::End);
    assert!(latin[5].trailing_extender);

    let cjk = split_utf8_lyrics("月光，洒满_");
    assert_eq!(cjk.len(), 4);
    assert_eq!(cjk[0].text, "月");
    assert!(cjk[0].is_cjk);
    assert_eq!(cjk[1].text, "光，");
    assert_eq!(cjk[2].text, "洒");
    assert_eq!(cjk[3].text, "满");
    assert!(cjk[3].trailing_extender);

    let elided = split_utf8_lyrics("a‿la");
    assert_eq!(elided.len(), 1);
    assert!(elided[0].has_elision);
}

#[test]
fn width_estimation_handles_cjk_latin_and_combining() {
    let cjk_w = estimate_text_width_sp("歌", 1.15);
    let latin_i = estimate_text_width_sp("i", 1.15);
    let latin_m = estimate_text_width_sp("m", 1.15);
    let base_e = estimate_text_width_sp("e", 1.15);
    let combined_e = estimate_text_width_sp("e\u{0301}", 1.15);

    assert!(cjk_w > latin_m);
    assert!(latin_m > latin_i);
    assert!((base_e - combined_e).abs() < 1e-9);
    assert_eq!(estimate_text_width_sp("", 1.15), 0.0);
    assert_eq!(estimate_text_width_sp("abc", f64::NAN), 0.0);
}

#[test]
fn multi_voice_multi_verse_and_collision_push() -> Result<(), String> {
    let req = LyricsLayoutRequest {
        schema_version: SCHEMA_VERSION,
        config: LyricsLayoutConfig::default(),
        systems: sample_systems(),
        verses: vec![
            LyricsVerseInput {
                voice_id: 1,
                verse_index: 1,
                style: LyricStyle::Normal,
                anchors: vec![
                    make_anchor(1, 0, 0, 5.0, "wonderful", SyllablePosition::Single),
                    make_anchor(2, 0, 0, 6.2, "melody", SyllablePosition::Single),
                ],
            },
            LyricsVerseInput {
                voice_id: 2,
                verse_index: 1,
                style: LyricStyle::Translation,
                anchors: vec![make_anchor(
                    10,
                    0,
                    0,
                    5.0,
                    "美妙的旋律",
                    SyllablePosition::Single,
                )],
            },
        ],
    };

    let plan = layout_lyrics(&req).map_err(|e| e.to_string())?;
    assert_eq!(plan.syllables.len(), 3);
    assert_eq!(plan.audit.collision_push_count, 1);
    assert!(plan.audit.max_push_delta_sp > 0.0);
    assert_eq!(plan.column_expansions.len(), 1);
    assert_eq!(plan.column_expansions[0].note_id, 2);

    let s0 = &plan.syllables[0];
    let s1 = &plan.syllables[1];
    assert!(s1.left_x_sp - s0.right_x_sp >= req.config.min_syllable_gap_sp - 1e-6);

    let v2 = &plan.syllables[2];
    assert!(v2.baseline_y_sp > s0.baseline_y_sp);
    Ok(())
}

#[test]
fn cross_bar_and_system_break_hyphens_and_extenders() -> Result<(), String> {
    let mut a2 = make_anchor(2, 1, 0, 36.0, "le", SyllablePosition::Middle);
    a2.style = LyricStyle::Normal;
    let mut a4 = make_anchor(4, 2, 1, 14.0, "jah", SyllablePosition::End);
    a4.extender_end_x_sp = Some(30.0);
    a4.extender_end_system_index = Some(1);

    let mut a5 = make_anchor(5, 0, 0, 28.0, "ah", SyllablePosition::Single);
    a5.extender_end_x_sp = Some(20.0);
    a5.extender_end_system_index = Some(1);

    let req = LyricsLayoutRequest {
        schema_version: SCHEMA_VERSION,
        config: LyricsLayoutConfig::default(),
        systems: sample_systems(),
        verses: vec![
            LyricsVerseInput {
                voice_id: 1,
                verse_index: 1,
                style: LyricStyle::Normal,
                anchors: vec![
                    make_anchor(1, 0, 0, 10.0, "Hal", SyllablePosition::Begin),
                    a2,
                    make_anchor(3, 2, 1, 8.0, "lu", SyllablePosition::Middle),
                    a4,
                ],
            },
            LyricsVerseInput {
                voice_id: 1,
                verse_index: 2,
                style: LyricStyle::Chorus,
                anchors: vec![a5],
            },
        ],
    };

    let plan = layout_lyrics(&req).map_err(|e| e.to_string())?;
    assert!(plan.audit.cross_bar_hyphens >= 1);
    assert!(plan.audit.system_break_hyphens >= 2);
    assert!(
        plan.hyphens
            .iter()
            .any(|h| h.is_system_break && !h.is_leading_courtesy)
    );
    assert!(
        plan.hyphens
            .iter()
            .any(|h| h.is_system_break && h.is_leading_courtesy)
    );
    assert!(plan.audit.system_break_extenders >= 2);
    assert!(
        plan.extenders
            .iter()
            .any(|e| !e.is_continuation && e.is_system_break)
    );
    assert!(
        plan.extenders
            .iter()
            .any(|e| e.is_continuation && e.is_system_break)
    );
    Ok(())
}

#[test]
fn wide_hyphen_gap_inserts_multiple_hyphens_and_dangling_warns() -> Result<(), String> {
    let req = LyricsLayoutRequest {
        schema_version: SCHEMA_VERSION,
        config: LyricsLayoutConfig::default(),
        systems: sample_systems(),
        verses: vec![LyricsVerseInput {
            voice_id: 1,
            verse_index: 1,
            style: LyricStyle::Normal,
            anchors: vec![
                make_anchor(1, 0, 0, 4.0, "a", SyllablePosition::Begin),
                make_anchor(2, 0, 0, 22.0, "b", SyllablePosition::Middle),
            ],
        }],
    };

    let plan = layout_lyrics(&req).map_err(|e| e.to_string())?;
    assert!(plan.audit.over_max_gap_count >= 1);
    assert!(plan.hyphens.len() >= 2);
    assert_eq!(plan.audit.dangling_hyphen_count, 1);
    assert!(
        plan.audit
            .issues
            .iter()
            .any(|i| i.code == "DANGLING_HYPHEN")
    );
    Ok(())
}

#[test]
fn deterministic_json_round_trip() -> Result<(), String> {
    let mut a1 = make_anchor(1, 0, 0, 6.0, "春\"风\n拂面", SyllablePosition::Single);
    a1.extender_end_x_sp = Some(16.0);
    a1.extender_end_system_index = Some(0);

    let req = LyricsLayoutRequest {
        schema_version: SCHEMA_VERSION,
        config: LyricsLayoutConfig::default(),
        systems: sample_systems(),
        verses: vec![LyricsVerseInput {
            voice_id: 1,
            verse_index: 1,
            style: LyricStyle::Normal,
            anchors: vec![a1],
        }],
    };

    let plan = layout_lyrics(&req).map_err(|e| e.to_string())?;
    let json_a = plan.to_json().map_err(|e| e.to_string())?;
    let decoded = LyricsLayoutPlan::from_json(&json_a).map_err(|e| e.to_string())?;
    let json_b = decoded.to_json().map_err(|e| e.to_string())?;

    assert_eq!(json_a, json_b);
    assert_eq!(decoded.syllables[0].text, "春\"风\n拂面");
    assert_eq!(decoded.extenders.len(), 1);
    Ok(())
}

#[test]
fn chinese_error_messages_on_invalid_inputs() {
    let mut bad_cfg = LyricsLayoutConfig::default();
    bad_cfg.font_size_sp = -1.0;
    let err = bad_cfg.validate();
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("排版配置无效"));
    }

    let empty_sys = LyricsLayoutRequest {
        schema_version: SCHEMA_VERSION,
        config: LyricsLayoutConfig::default(),
        systems: Vec::new(),
        verses: Vec::new(),
    };
    let err2 = layout_lyrics(&empty_sys);
    assert!(err2.is_err());
    if let Err(e) = err2 {
        assert!(e.to_string().contains("输入数据为空"));
    }

    let bad_json = LyricsLayoutPlan::from_json("{invalid");
    assert!(bad_json.is_err());
    if let Err(e) = bad_json {
        assert!(e.to_string().contains("JSON 格式错误"));
    }

    let dup_note = LyricsLayoutRequest {
        schema_version: SCHEMA_VERSION,
        config: LyricsLayoutConfig::default(),
        systems: sample_systems(),
        verses: vec![LyricsVerseInput {
            voice_id: 1,
            verse_index: 1,
            style: LyricStyle::Normal,
            anchors: vec![
                make_anchor(42, 0, 0, 5.0, "a", SyllablePosition::Single),
                make_anchor(42, 0, 0, 9.0, "b", SyllablePosition::Single),
            ],
        }],
    };
    let err3 = layout_lyrics(&dup_note);
    assert!(err3.is_err());
    if let Err(e) = err3 {
        assert!(e.to_string().contains("音符锚点重复"));
    }
}
