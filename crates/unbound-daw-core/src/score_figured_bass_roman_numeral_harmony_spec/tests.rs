use super::*;

fn sample_anchor(id: u64, measure: u32, tick: u64, x_sp: f64, lowest_y_sp: f64) -> BassNoteAnchor {
    BassNoteAnchor {
        anchor_id: id,
        measure_number: measure,
        tick,
        notehead_center_x_sp: x_sp,
        stem_axis_x_sp: x_sp + 0.52,
        notehead_width_sp: 1.18,
        lowest_staff_or_note_y_sp: lowest_y_sp,
        lyric_bottom_y_sp: None,
    }
}

fn ev_fb(event_id: u64, anchor_id: u64, fb: FiguredBassSpec) -> HarmonyEvent {
    HarmonyEvent {
        event_id,
        anchor_id,
        figured_bass: Some(fb),
        roman_numeral: None,
    }
}

fn ev_rn(event_id: u64, anchor_id: u64, rn: RomanNumeralSpec) -> HarmonyEvent {
    HarmonyEvent {
        event_id,
        anchor_id,
        figured_bass: None,
        roman_numeral: Some(rn),
    }
}

fn sys_input(
    id: &str,
    anchors: Vec<BassNoteAnchor>,
    events: Vec<HarmonyEvent>,
) -> HarmonySystemInput {
    HarmonySystemInput {
        system_id: String::from(id),
        anchors,
        events,
        system_right_margin_x_sp: 60.0,
    }
}

#[test]
fn test_figured_bass_standard_inversion_stacks_and_order() -> Result<(), String> {
    let engine = HarmonyEngravingEngine::with_default_config();
    let input = sys_input(
        "SYS-FB-01",
        vec![
            sample_anchor(1, 1, 0, 10.0, 4.0),
            sample_anchor(2, 1, 480, 18.0, 4.0),
            sample_anchor(3, 1, 960, 26.0, 4.0),
            sample_anchor(4, 1, 1440, 34.0, 4.0),
        ],
        vec![
            ev_fb(
                101,
                1,
                FiguredBassSpec::from_shorthand(FiguredBassShorthand::SecondInversionTriad64),
            ),
            ev_fb(
                102,
                2,
                FiguredBassSpec::from_shorthand(FiguredBassShorthand::FirstInversionSeventh65),
            ),
            ev_fb(
                103,
                3,
                FiguredBassSpec::from_shorthand(FiguredBassShorthand::SecondInversionSeventh43),
            ),
            ev_fb(
                104,
                4,
                FiguredBassSpec::from_shorthand(FiguredBassShorthand::ThirdInversionSeventh42),
            ),
        ],
    );
    let res = engine.layout(&input).map_err(|e| e.to_string())?;
    assert!(res.audit.is_collision_free());
    let fb_items = res.items_in_row(HarmonyRowKind::FiguredBass);
    assert_eq!(fb_items.len(), 4);
    for (idx, shorthand, digits) in [
        (0, FiguredBassShorthand::SecondInversionTriad64, [6u8, 4u8]),
        (1, FiguredBassShorthand::FirstInversionSeventh65, [6u8, 5u8]),
        (
            2,
            FiguredBassShorthand::SecondInversionSeventh43,
            [4u8, 3u8],
        ),
        (3, FiguredBassShorthand::ThirdInversionSeventh42, [4u8, 2u8]),
    ] {
        let item = fb_items[idx];
        assert_eq!(item.detected_shorthand, Some(shorthand));
        assert_eq!(item.figure_glyphs.len(), 2);
        assert_eq!(item.figure_glyphs[0].interval, Some(digits[0]));
        assert_eq!(item.figure_glyphs[1].interval, Some(digits[1]));
        assert!(item.figure_glyphs[0].bounds_sp.bottom_sp() < item.figure_glyphs[1].bounds_sp.y_sp);
    }
    Ok(())
}

#[test]
fn test_figured_bass_auto_reorder_and_strict_unsorted_rejection() -> Result<(), String> {
    let unsorted = FiguredBassSpec {
        items: vec![FiguredBassRowItem::figure(4), FiguredBassRowItem::figure(6)],
        extender_end_tick: None,
        tasto_solo: false,
    };
    let input = sys_input(
        "SYS-FB-ORDER",
        vec![sample_anchor(1, 1, 0, 12.0, 4.0)],
        vec![ev_fb(201, 1, unsorted)],
    );
    let res = HarmonyEngravingEngine::with_default_config()
        .layout(&input)
        .map_err(|e| e.to_string())?;
    let Some(item) = res.find_item(201, HarmonyRowKind::FiguredBass) else {
        return Err(String::from("未找到数字低音项"));
    };
    assert_eq!(item.figure_glyphs[0].interval, Some(6));
    assert_eq!(item.figure_glyphs[1].interval, Some(4));
    assert!(res.diagnostics.iter().any(|d| d.code == "W77_FB_REORDERED"));

    let mut strict_cfg = HarmonyLayoutConfig::default();
    strict_cfg.figure_stack_order = FigureStackOrder::StrictDescending;
    let strict_engine = HarmonyEngravingEngine::new(strict_cfg).map_err(|e| e.to_string())?;
    let Err(err) = strict_engine.layout(&input) else {
        return Err(String::from("严格降序模式下应当拒绝无序输入"));
    };
    assert_eq!(err, HarmonySpecError::UnsortedFigureStack(201, 4, 6));
    assert!(err.to_string().contains("严格降序"));
    Ok(())
}

#[test]
fn test_accidentals_slash_augmentation_and_conflict_rejection() -> Result<(), String> {
    let engine = HarmonyEngravingEngine::with_default_config();
    let input = sys_input(
        "SYS-ACC-SLASH",
        vec![
            sample_anchor(1, 1, 0, 10.0, 4.0),
            sample_anchor(2, 1, 480, 20.0, 4.0),
            sample_anchor(3, 1, 960, 30.0, 4.0),
        ],
        vec![
            ev_fb(
                301,
                1,
                FiguredBassSpec {
                    items: vec![
                        FiguredBassRowItem::figure(6).with_slash(SlashStyle::SlashThrough),
                        FiguredBassRowItem::standalone_accidental(AccidentalSign::Sharp),
                    ],
                    extender_end_tick: Some(480),
                    tasto_solo: false,
                },
            ),
            ev_fb(
                302,
                2,
                FiguredBassSpec {
                    items: vec![
                        FiguredBassRowItem::figure(7)
                            .with_accidental(AccidentalSign::Flat, AccidentalPlacement::Leading),
                        FiguredBassRowItem::figure(5).with_slash(SlashStyle::PlusTrailing),
                    ],
                    extender_end_tick: None,
                    tasto_solo: false,
                },
            ),
            ev_fb(
                303,
                3,
                FiguredBassSpec {
                    items: vec![
                        FiguredBassRowItem::figure(4)
                            .with_resolution(3)
                            .with_parentheses(ParenthesisStyle::Round),
                    ],
                    extender_end_tick: None,
                    tasto_solo: false,
                },
            ),
        ],
    );
    let res = engine.layout(&input).map_err(|e| e.to_string())?;
    assert!(res.audit.is_collision_free());

    let Some(it1) = res.find_item(301, HarmonyRowKind::FiguredBass) else {
        return Err(String::from("缺少事件 301"));
    };
    assert_eq!(it1.figure_glyphs[0].formatted_text, "6/");
    assert!(it1.figure_glyphs[0].slash_segment_sp.is_some());
    assert_eq!(it1.figure_glyphs[1].formatted_text, "#");
    assert!(it1.figure_glyphs[1].accidental_bounds_sp.is_some());
    assert!(it1.extender_line.is_some());

    let Some(it2) = res.find_item(302, HarmonyRowKind::FiguredBass) else {
        return Err(String::from("缺少事件 302"));
    };
    assert_eq!(it2.figure_glyphs[0].formatted_text, "b7");
    assert_eq!(it2.figure_glyphs[1].formatted_text, "5+");

    let Some(it3) = res.find_item(303, HarmonyRowKind::FiguredBass) else {
        return Err(String::from("缺少事件 303"));
    };
    assert_eq!(it3.figure_glyphs[0].formatted_text, "(4-3)");

    let conflict_input = sys_input(
        "SYS-CONFLICT",
        vec![sample_anchor(1, 1, 0, 10.0, 4.0)],
        vec![ev_fb(
            399,
            1,
            FiguredBassSpec {
                items: vec![
                    FiguredBassRowItem::figure(6)
                        .with_accidental(AccidentalSign::Sharp, AccidentalPlacement::Leading)
                        .with_slash(SlashStyle::SlashThrough),
                ],
                extender_end_tick: None,
                tasto_solo: false,
            },
        )],
    );
    let Err(err) = engine.layout(&conflict_input) else {
        return Err(String::from("应当拒绝同时包含变音符和斜杠的冲突项"));
    };
    assert_eq!(
        err,
        HarmonySpecError::ConflictingAccidentalAndSlash(399, Some(6))
    );
    Ok(())
}

#[test]
fn test_applied_secondary_dominants_stacked_and_inline_alignment() -> Result<(), String> {
    let input = sys_input(
        "SYS-APPLIED",
        vec![
            sample_anchor(1, 1, 0, 12.0, 4.0),
            sample_anchor(2, 1, 480, 24.0, 4.0),
        ],
        vec![
            ev_rn(
                401,
                1,
                RomanNumeralSpec::new(
                    RomanDegree::V,
                    ChordQuality::Dominant,
                    InversionFigure::SeventhFirst65,
                )
                .with_applied_target(AppliedTargetSpec::simple(
                    RomanDegree::V,
                    ChordQuality::Major,
                )),
            ),
            ev_rn(
                402,
                2,
                RomanNumeralSpec::new(
                    RomanDegree::VII,
                    ChordQuality::Diminished,
                    InversionFigure::SeventhRoot7,
                )
                .with_applied_target(AppliedTargetSpec::simple(
                    RomanDegree::II,
                    ChordQuality::Minor,
                )),
            ),
        ],
    );
    let stacked_res = HarmonyEngravingEngine::with_default_config()
        .layout(&input)
        .map_err(|e| e.to_string())?;
    assert!(stacked_res.audit.is_collision_free());

    let Some(st1) = stacked_res.find_item(401, HarmonyRowKind::PrimaryRoman) else {
        return Err(String::from("缺少堆叠事件 401"));
    };
    let Some(parts1) = &st1.roman_parts else {
        return Err(String::from("缺少罗马数字部件"));
    };
    assert_eq!(parts1.formatted_inline, "V6/5/V");
    let Some(bar1) = parts1.fraction_bar_sp else {
        return Err(String::from("堆叠模式必须包含分数线"));
    };
    let Some(denom1) = parts1.denominator_bounds_sp else {
        return Err(String::from("堆叠模式必须包含分母边界"));
    };
    assert!(parts1.numerator_core_bounds_sp.bottom_sp() < bar1.y1_sp);
    assert!(bar1.y1_sp < denom1.y_sp);
    assert!((st1.optical_center_x_sp - 12.0).abs() < 1.0e-5);

    let Some(st2) = stacked_res.find_item(402, HarmonyRowKind::PrimaryRoman) else {
        return Err(String::from("缺少堆叠事件 402"));
    };
    let Some(parts2) = &st2.roman_parts else {
        return Err(String::from("缺少事件 402 罗马数字部件"));
    };
    assert_eq!(parts2.formatted_inline, "vii°7/ii");

    let mut inline_cfg = HarmonyLayoutConfig::default();
    inline_cfg.applied_layout_mode = AppliedChordLayoutMode::InlineSlash;
    let inline_res = HarmonyEngravingEngine::new(inline_cfg)
        .map_err(|e| e.to_string())?
        .layout(&input)
        .map_err(|e| e.to_string())?;
    let Some(in1) = inline_res.find_item(401, HarmonyRowKind::PrimaryRoman) else {
        return Err(String::from("缺少行内事件 401"));
    };
    assert!(matches!(&in1.roman_parts, Some(p) if p.fraction_bar_sp.is_none()));
    assert!(in1.bounds_sp.height_sp < st1.bounds_sp.height_sp);
    Ok(())
}

#[test]
fn test_optical_roman_core_alignment_vs_notehead_center_and_stem_axis() -> Result<(), String> {
    let input = sys_input(
        "SYS-ALIGN",
        vec![sample_anchor(1, 1, 0, 20.0, 4.0)],
        vec![ev_rn(
            501,
            1,
            RomanNumeralSpec::new(
                RomanDegree::I,
                ChordQuality::Major,
                InversionFigure::TriadFirst6,
            )
            .with_key_label(KeyContextLabel::new("C", KeyMode::Major)),
        )],
    );
    let opt_res = HarmonyEngravingEngine::with_default_config()
        .layout(&input)
        .map_err(|e| e.to_string())?;
    let Some(opt_it) = opt_res.find_item(501, HarmonyRowKind::PrimaryRoman) else {
        return Err(String::from("缺少视觉中心对齐项"));
    };
    let Some(opt_parts) = &opt_it.roman_parts else {
        return Err(String::from("缺少罗马数字部件"));
    };
    assert!((opt_parts.numerator_core_bounds_sp.center_x_sp() - 20.0).abs() < 1.0e-5);

    let mut stem_cfg = HarmonyLayoutConfig::default();
    stem_cfg.bass_alignment = BassAnchorAlignment::StemAxis;
    let stem_res = HarmonyEngravingEngine::new(stem_cfg)
        .map_err(|e| e.to_string())?
        .layout(&input)
        .map_err(|e| e.to_string())?;
    let Some(stem_it) = stem_res.find_item(501, HarmonyRowKind::PrimaryRoman) else {
        return Err(String::from("缺少符干轴对齐项"));
    };
    assert!((stem_it.bounds_sp.center_x_sp() - 20.52).abs() < 1.0e-5);
    Ok(())
}

#[test]
fn test_multi_row_pivot_modulation_nct_and_lyric_clearance() -> Result<(), String> {
    let mut anchor = sample_anchor(1, 2, 0, 16.0, 4.0);
    anchor.lyric_bottom_y_sp = Some(6.8);
    let pivot_rn =
        RomanNumeralSpec::new(RomanDegree::IV, ChordQuality::Major, InversionFigure::None)
            .with_key_label(KeyContextLabel::new("C", KeyMode::Major))
            .with_pivot_secondary(
                RomanNumeralSpec::new(RomanDegree::I, ChordQuality::Major, InversionFigure::None)
                    .with_key_label(KeyContextLabel::new("F", KeyMode::Major)),
            )
            .with_non_chord_tone(
                NonChordToneAnnotation::new(NonChordToneKind::Suspension)
                    .with_interval_label("4-3"),
            )
            .with_cadence(CadenceKind::PerfectAuthentic);

    let input = sys_input(
        "SYS-MULTI-ROW",
        vec![anchor],
        vec![HarmonyEvent {
            event_id: 601,
            anchor_id: 1,
            figured_bass: Some(FiguredBassSpec::from_shorthand(
                FiguredBassShorthand::Suspension43,
            )),
            roman_numeral: Some(pivot_rn),
        }],
    );
    let engine = HarmonyEngravingEngine::with_default_config();
    let res = engine.layout(&input).map_err(|e| e.to_string())?;
    assert!(res.audit.is_collision_free());
    assert_eq!(res.row_baselines.len(), 4);
    assert!(res.row_baselines[0].top_y_sp >= 6.8 + engine.config().lyric_clearance_sp - 1.0e-5);
    for pair in res.row_baselines.windows(2) {
        assert!(
            pair[1].top_y_sp >= pair[0].bottom_y_sp + engine.config().inter_row_gap_sp - 1.0e-5
        );
    }
    let Some(nct_item) = res.find_item(601, HarmonyRowKind::NonChordToneAndCadence) else {
        return Err(String::from("缺少和弦外音与终止式行项"));
    };
    assert_eq!(nct_item.nct_labels, vec![String::from("(SUS 4-3)")]);
    assert_eq!(nct_item.cadence_label, Some(String::from("PAC")));
    Ok(())
}

#[test]
fn test_horizontal_collision_avoidance_and_column_expansion_hint() -> Result<(), String> {
    let input = sys_input(
        "SYS-CROWD",
        vec![
            sample_anchor(1, 1, 0, 10.0, 4.0),
            sample_anchor(2, 1, 240, 11.2, 4.0),
        ],
        vec![
            ev_rn(
                701,
                1,
                RomanNumeralSpec::new(
                    RomanDegree::VII,
                    ChordQuality::HalfDiminished,
                    InversionFigure::SeventhFirst65,
                )
                .with_key_label(KeyContextLabel::new("Bb", KeyMode::Major)),
            ),
            ev_rn(
                702,
                2,
                RomanNumeralSpec::new(
                    RomanDegree::V,
                    ChordQuality::Dominant,
                    InversionFigure::SeventhSecond43,
                )
                .with_applied_target(AppliedTargetSpec::simple(
                    RomanDegree::VI,
                    ChordQuality::Minor,
                )),
            ),
        ],
    );
    let engine = HarmonyEngravingEngine::with_default_config();
    let res = engine.layout(&input).map_err(|e| e.to_string())?;
    assert!(res.audit.is_collision_free());
    assert!(matches!(
        res.audit.min_observed_horizontal_gap_sp,
        Some(g) if g >= engine.config().min_horizontal_gap_sp - 1.0e-5
    ));
    assert!(!res.column_expansion_hints.is_empty());
    assert!(
        res.diagnostics
            .iter()
            .any(|d| d.code == "W77_COLUMN_CROWDING")
    );
    Ok(())
}

#[test]
fn test_validation_errors_in_simplified_chinese_and_applied_depth() -> Result<(), String> {
    let engine = HarmonyEngravingEngine::with_default_config();
    let deep_target = AppliedTargetSpec::simple(RomanDegree::V, ChordQuality::Major)
        .with_secondary_target(
            AppliedTargetSpec::simple(RomanDegree::V, ChordQuality::Major).with_secondary_target(
                AppliedTargetSpec::simple(RomanDegree::II, ChordQuality::Minor),
            ),
        );
    let deep_input = sys_input(
        "SYS-DEEP",
        vec![sample_anchor(1, 1, 0, 10.0, 4.0)],
        vec![ev_rn(
            801,
            1,
            RomanNumeralSpec::new(
                RomanDegree::V,
                ChordQuality::Dominant,
                InversionFigure::None,
            )
            .with_applied_target(deep_target),
        )],
    );
    let Err(err) = engine.layout(&deep_input) else {
        return Err(String::from("应当拒绝超过深度的三级离调"));
    };
    assert_eq!(err, HarmonySpecError::AppliedDepthExceeded(801, 3, 2));
    assert!(err.to_string().contains("离调副属嵌套层级"));

    let bad_ext = sys_input(
        "SYS-EXT",
        vec![sample_anchor(1, 1, 480, 10.0, 4.0)],
        vec![ev_fb(
            802,
            1,
            FiguredBassSpec::from_shorthand(FiguredBassShorthand::FirstInversionTriad6)
                .with_extender_end_tick(480),
        )],
    );
    let Err(err2) = engine.layout(&bad_ext) else {
        return Err(String::from("应当拒绝终点拍不晚于起点拍的延续线"));
    };
    assert!(err2.to_string().contains("持续延续线"));
    Ok(())
}

#[test]
fn test_deterministic_snapshot_and_fingerprint_stability() -> Result<(), String> {
    let engine = HarmonyEngravingEngine::with_default_config();
    let input = sys_input(
        "SYS-SNAP-01",
        vec![
            sample_anchor(1, 1, 0, 10.0, 4.0),
            sample_anchor(2, 1, 480, 22.0, 4.0),
        ],
        vec![
            HarmonyEvent {
                event_id: 901,
                anchor_id: 1,
                figured_bass: Some(FiguredBassSpec::from_shorthand(
                    FiguredBassShorthand::SecondInversionTriad64,
                )),
                roman_numeral: Some(
                    RomanNumeralSpec::new(
                        RomanDegree::I,
                        ChordQuality::Major,
                        InversionFigure::TriadSecond64,
                    )
                    .with_parentheses(ParenthesisStyle::Square),
                ),
            },
            HarmonyEvent {
                event_id: 902,
                anchor_id: 2,
                figured_bass: Some(FiguredBassSpec::from_shorthand(
                    FiguredBassShorthand::RootSeventh7,
                )),
                roman_numeral: Some(
                    RomanNumeralSpec::new(
                        RomanDegree::V,
                        ChordQuality::Dominant,
                        InversionFigure::SeventhRoot7,
                    )
                    .with_cadence(CadenceKind::Half),
                ),
            },
        ],
    );
    let mut rev_input = input.clone();
    rev_input.events.reverse();
    let r1 = engine.layout(&input).map_err(|e| e.to_string())?;
    let r2 = engine.layout(&rev_input).map_err(|e| e.to_string())?;
    assert_eq!(r1.layout_fingerprint, r2.layout_fingerprint);
    assert_eq!(
        r1.render_deterministic_snapshot(),
        r2.render_deterministic_snapshot()
    );
    assert!(
        r1.render_deterministic_snapshot()
            .contains("SYSTEM=SYS-SNAP-01")
    );
    assert!(r1.render_deterministic_snapshot().contains("CLEAN=true"));
    Ok(())
}
