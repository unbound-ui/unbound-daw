use super::{
    AlignerConfig, AlignerError, BeatColumn, ChordQuality, ChordSymbolEvent, EngravingObstacle,
    ExtenderPolicy, FigureAlteration, FigureRow, FiguredBassEvent, ObstacleKind, RectSp,
    RowAlignmentPolicy, SlashBassStyle, VerticalAnchorMode, VerticalPlacement, align_system,
};

fn sample_columns() -> Vec<BeatColumn> {
    vec![
        BeatColumn {
            tick: 0,
            measure_index: 0,
            x_sp: 8.0,
            is_barline_after: false,
        },
        BeatColumn {
            tick: 960,
            measure_index: 0,
            x_sp: 20.0,
            is_barline_after: false,
        },
        BeatColumn {
            tick: 1920,
            measure_index: 0,
            x_sp: 34.0,
            is_barline_after: true,
        },
        BeatColumn {
            tick: 2880,
            measure_index: 1,
            x_sp: 48.0,
            is_barline_after: false,
        },
        BeatColumn {
            tick: 3840,
            measure_index: 1,
            x_sp: 62.0,
            is_barline_after: false,
        },
    ]
}

#[test]
fn basic_dual_layer_alignment_is_collision_free_and_deterministic() {
    let config = AlignerConfig::default();
    let cols = sample_columns();
    let figures = vec![
        FiguredBassEvent {
            id: "fb-1".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 0,
            rows: vec![
                FigureRow::numeric(4, FigureAlteration::None),
                FigureRow::numeric(6, FigureAlteration::Sharp),
            ],
            hold_extender_to_tick: Some(1920),
            explicit_continuation_from: None,
        },
        FiguredBassEvent {
            id: "fb-2".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 1920,
            rows: vec![FigureRow::numeric(7, FigureAlteration::Flat)],
            hold_extender_to_tick: None,
            explicit_continuation_from: None,
        },
    ];
    let chords = vec![
        ChordSymbolEvent {
            id: "ch-1".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 0,
            root: "C".to_string(),
            quality: ChordQuality::Major7,
            custom_suffix: String::new(),
            alterations: vec!["#11".to_string()],
            slash_bass: Some("E".to_string()),
        },
        ChordSymbolEvent {
            id: "ch-2".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 1920,
            root: "G".to_string(),
            quality: ChordQuality::Dominant7,
            custom_suffix: String::new(),
            alterations: vec![],
            slash_bass: None,
        },
    ];

    let r1 = align_system(&config, &cols, &[], &figures, &chords);
    let r2 = align_system(&config, &cols, &[], &figures, &chords);
    assert!(r1.is_ok());
    assert!(r2.is_ok());
    let (Ok(res1), Ok(res2)) = (r1, r2) else {
        return;
    };

    assert_eq!(res1.summary.total_figures, 2);
    assert_eq!(res1.summary.total_chords, 2);
    assert_eq!(res1.summary.total_extenders, 1);
    assert_eq!(res1.summary.same_layer_overlap_area_sp2, 0.0);
    assert_eq!(res1.summary.cross_layer_overlap_area_sp2, 0.0);
    assert_eq!(res1.summary.fingerprint_u64, res2.summary.fingerprint_u64);
    assert_eq!(res1.figures[0].rows[0].interval, Some(6));
    assert_eq!(res1.figures[0].rows[1].interval, Some(4));
    assert_eq!(res1.chords[0].formatted_text, "Cmaj7(#11)/E");
    assert!(res1.extenders[0].truncated_by_next_figure);
    assert!(res1.render_report_zh().contains("确定性指纹"));
}

#[test]
fn unified_baseline_lifts_for_lyrics_and_ledger_lines() {
    let config = AlignerConfig {
        chord_anchor_mode: VerticalAnchorMode::UnifiedSystemBaseline,
        figured_bass_anchor_mode: VerticalAnchorMode::UnifiedSystemBaseline,
        ..AlignerConfig::default()
    };
    let cols = sample_columns();
    let obstacles = vec![
        EngravingObstacle {
            id: "lyric-1".to_string(),
            staff_id: 1,
            kind: ObstacleKind::LyricLine,
            bounds: RectSp::new(16.0, 5.5, 24.0, 7.2),
        },
        EngravingObstacle {
            id: "ledger-high".to_string(),
            staff_id: 1,
            kind: ObstacleKind::LedgerLine,
            bounds: RectSp::new(18.0, -3.6, 22.0, -2.5),
        },
    ];
    let figures = vec![
        FiguredBassEvent {
            id: "fb-a".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 0,
            rows: vec![FigureRow::numeric(6, FigureAlteration::None)],
            hold_extender_to_tick: None,
            explicit_continuation_from: None,
        },
        FiguredBassEvent {
            id: "fb-b".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 960,
            rows: vec![FigureRow::numeric(5, FigureAlteration::None)],
            hold_extender_to_tick: None,
            explicit_continuation_from: None,
        },
    ];
    let chords = vec![
        ChordSymbolEvent {
            id: "ch-a".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 0,
            root: "D".to_string(),
            quality: ChordQuality::Minor7,
            custom_suffix: String::new(),
            alterations: vec![],
            slash_bass: None,
        },
        ChordSymbolEvent {
            id: "ch-b".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 960,
            root: "G".to_string(),
            quality: ChordQuality::Dominant7,
            custom_suffix: String::new(),
            alterations: vec![],
            slash_bass: None,
        },
    ];

    let Ok(res) = align_system(&config, &cols, &obstacles, &figures, &chords) else {
        return;
    };
    assert!((res.figures[0].baseline_y_sp - res.figures[1].baseline_y_sp).abs() < 1e-6);
    assert!(res.figures[0].stack_bounds.y_min >= 7.2 + config.lyric_interlock_clearance_sp - 1e-6);
    assert!((res.chords[0].baseline_y_sp - res.chords[1].baseline_y_sp).abs() < 1e-6);
    assert!(res.chords[0].bounds.y_max <= -3.6 - 0.35 + 1e-6);
}

#[test]
fn same_side_cross_layer_separation_prevents_overlap() {
    let config = AlignerConfig {
        chord_placement: VerticalPlacement::AboveStaff,
        figured_bass_placement: VerticalPlacement::AboveStaff,
        cross_layer_gap_sp: 1.0,
        ..AlignerConfig::default()
    };
    let cols = sample_columns();
    let figures = vec![FiguredBassEvent {
        id: "fb-up".to_string(),
        staff_id: 2,
        measure_index: 0,
        tick: 0,
        rows: vec![
            FigureRow::numeric(9, FigureAlteration::Flat),
            FigureRow::numeric(7, FigureAlteration::None),
        ],
        hold_extender_to_tick: None,
        explicit_continuation_from: None,
    }];
    let chords = vec![ChordSymbolEvent {
        id: "ch-up".to_string(),
        staff_id: 2,
        measure_index: 0,
        tick: 0,
        root: "Bb".to_string(),
        quality: ChordQuality::Major,
        custom_suffix: String::new(),
        alterations: vec![],
        slash_bass: None,
    }];

    let Ok(res) = align_system(&config, &cols, &[], &figures, &chords) else {
        return;
    };
    assert_eq!(res.summary.cross_layer_separations, 1);
    assert_eq!(res.summary.cross_layer_overlap_area_sp2, 0.0);
    assert!(res.chords[0].bounds.y_max <= res.figures[0].stack_bounds.y_min - 1.0 + 1e-6);
}

#[test]
fn horizontal_crowding_nudges_adjacent_chords_and_strict_mode_rejects() {
    let cols = vec![
        BeatColumn {
            tick: 0,
            measure_index: 0,
            x_sp: 10.0,
            is_barline_after: false,
        },
        BeatColumn {
            tick: 120,
            measure_index: 0,
            x_sp: 11.0,
            is_barline_after: false,
        },
    ];
    let chords = vec![
        ChordSymbolEvent {
            id: "ch-wide-1".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 0,
            root: "F#".to_string(),
            quality: ChordQuality::Minor7,
            custom_suffix: String::new(),
            alterations: vec!["b5".to_string(), "b9".to_string()],
            slash_bass: Some("C#".to_string()),
        },
        ChordSymbolEvent {
            id: "ch-wide-2".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 120,
            root: "B".to_string(),
            quality: ChordQuality::Dominant7,
            custom_suffix: String::new(),
            alterations: vec!["#9".to_string()],
            slash_bass: None,
        },
    ];

    let relaxed = AlignerConfig {
        max_horizontal_nudge_sp: 10.0,
        slash_bass_style: SlashBassStyle::StackedFraction,
        ..AlignerConfig::default()
    };
    let Ok(res) = align_system(&relaxed, &cols, &[], &[], &chords) else {
        return;
    };
    assert!(res.chords[1].horizontal_nudge_sp > 0.0);
    assert_eq!(res.summary.same_layer_overlap_area_sp2, 0.0);

    let strict = AlignerConfig {
        max_horizontal_nudge_sp: 0.2,
        strict_collision_mode: true,
        ..AlignerConfig::default()
    };
    let err = align_system(&strict, &cols, &[], &[], &chords);
    assert!(matches!(err, Err(AlignerError::UnresolvedCollision { .. })));
}

#[test]
fn extender_policy_stops_at_barline_and_skips_too_short() {
    let config = AlignerConfig {
        extender_policy: ExtenderPolicy::StopAtBarline,
        extender_min_length_sp: 2.0,
        row_alignment: RowAlignmentPolicy::BottomAligned,
        ..AlignerConfig::default()
    };
    let cols = sample_columns();
    let figures = vec![
        FiguredBassEvent {
            id: "fb-long".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 0,
            rows: vec![FigureRow::numeric(6, FigureAlteration::None)],
            hold_extender_to_tick: Some(3840),
            explicit_continuation_from: None,
        },
        FiguredBassEvent {
            id: "fb-short".to_string(),
            staff_id: 1,
            measure_index: 0,
            tick: 1920,
            rows: vec![FigureRow::accidental_only(FigureAlteration::Sharp)],
            hold_extender_to_tick: Some(2880),
            explicit_continuation_from: None,
        },
    ];
    let config_short = AlignerConfig {
        extender_policy: ExtenderPolicy::StopAtBarline,
        extender_min_length_sp: 2.0,
        ..config
    };
    let Ok(res) = align_system(&config_short, &cols, &[], &figures, &[]) else {
        return;
    };
    assert_eq!(res.extenders.len(), 1);
    assert_eq!(res.extenders[0].source_figure_id, "fb-long");
    assert!(res.extenders[0].truncated_by_barline);
}

#[test]
fn validation_errors_return_simplified_chinese_messages() {
    let config = AlignerConfig::default();
    let cols = sample_columns();

    let bad_root = vec![ChordSymbolEvent {
        id: "ch-bad".to_string(),
        staff_id: 1,
        measure_index: 0,
        tick: 0,
        root: "H#".to_string(),
        quality: ChordQuality::Major,
        custom_suffix: String::new(),
        alterations: vec![],
        slash_bass: None,
    }];
    let err = align_system(&config, &cols, &[], &[], &bad_root);
    let Some(e) = err.err() else {
        return;
    };
    assert!(e.message_zh().contains("根音名称无效"));

    let bad_stack = vec![FiguredBassEvent {
        id: "fb-empty".to_string(),
        staff_id: 1,
        measure_index: 0,
        tick: 0,
        rows: vec![],
        hold_extender_to_tick: None,
        explicit_continuation_from: None,
    }];
    let err2 = align_system(&config, &cols, &[], &bad_stack, &[]);
    let Some(e2) = err2.err() else {
        return;
    };
    assert!(e2.message_zh().contains("至少包含一行"));
}
