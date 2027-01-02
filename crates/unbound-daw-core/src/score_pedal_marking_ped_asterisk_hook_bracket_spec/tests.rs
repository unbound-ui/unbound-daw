use super::{
    BracketSegmentKind, LowNoteObstacle, PedalEvent, PedalGlyphKind, PedalLayoutConfig,
    PedalMarkRole, PedalNotationMode, PedalSpan, PedalSpecError, SystemSpanBounds,
    build_score_pedal_layout, default_pedal_layout_config, validate_pedal_config,
};

fn base_systems() -> Vec<SystemSpanBounds> {
    vec![
        SystemSpanBounds {
            system_index: 0,
            content_start_x_sp: 4.0,
            content_end_x_sp: 60.0,
            base_staff_bottom_y_sp: 10.0,
        },
        SystemSpanBounds {
            system_index: 1,
            content_start_x_sp: 4.0,
            content_end_x_sp: 60.0,
            base_staff_bottom_y_sp: 10.0,
        },
        SystemSpanBounds {
            system_index: 2,
            content_start_x_sp: 4.0,
            content_end_x_sp: 60.0,
            base_staff_bottom_y_sp: 10.0,
        },
    ]
}

fn ev(
    event_id: u64,
    system_index: usize,
    bar_index: usize,
    x_sp: f64,
    role: PedalMarkRole,
) -> PedalEvent {
    let depth_ratio = match role {
        PedalMarkRole::Release => 0.0,
        PedalMarkRole::HalfPedalStart | PedalMarkRole::HalfPedalEnd => 0.5,
        PedalMarkRole::Press | PedalMarkRole::Retake => 1.0,
    };
    PedalEvent {
        event_id,
        system_index,
        bar_index,
        x_sp,
        role,
        depth_ratio,
    }
}

#[test]
fn traditional_ped_asterisk_mode_emits_text_glyphs() {
    let systems = base_systems();
    let config = default_pedal_layout_config();
    let spans = vec![PedalSpan {
        span_id: 1,
        mode: PedalNotationMode::TraditionalPedAsterisk,
        events: vec![
            ev(10, 0, 1, 8.0, PedalMarkRole::Press),
            ev(11, 0, 2, 24.0, PedalMarkRole::Retake),
            ev(12, 0, 3, 40.0, PedalMarkRole::Release),
        ],
    }];

    let layout = match build_score_pedal_layout(&systems, &spans, &[], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    assert_eq!(layout.fragments.len(), 1);
    let frag = &layout.fragments[0];
    assert_eq!(frag.retake_count, 1);
    assert!(frag.primitives.is_empty());
    assert_eq!(frag.glyphs.len(), 4);
    assert_eq!(frag.glyphs[0].kind, PedalGlyphKind::PedText);
    assert_eq!(frag.glyphs[1].kind, PedalGlyphKind::AsteriskText);
    assert_eq!(frag.glyphs[2].kind, PedalGlyphKind::PedText);
    assert_eq!(frag.glyphs[3].kind, PedalGlyphKind::AsteriskText);
    assert!(!frag.open_left);
    assert!(!frag.open_right);
}

#[test]
fn hybrid_mode_combines_ped_text_and_hook_bracket() {
    let systems = base_systems();
    let config = default_pedal_layout_config();
    let spans = vec![PedalSpan {
        span_id: 2,
        mode: PedalNotationMode::HybridPedWithHook,
        events: vec![
            ev(20, 0, 1, 6.0, PedalMarkRole::Press),
            ev(21, 0, 2, 20.0, PedalMarkRole::Retake),
            ev(22, 0, 3, 36.0, PedalMarkRole::Release),
        ],
    }];

    let layout = match build_score_pedal_layout(&systems, &spans, &[], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    let frag = &layout.fragments[0];
    assert_eq!(frag.glyphs.len(), 1);
    assert_eq!(frag.glyphs[0].text, "Ped.");
    assert_eq!(frag.retake_count, 1);
    assert!(
        frag.primitives
            .iter()
            .any(|p| p.kind == BracketSegmentKind::RetakeNotch)
    );
    assert!(
        frag.primitives
            .iter()
            .any(|p| p.kind == BracketSegmentKind::ClosingHook)
    );
    assert!(
        !frag
            .primitives
            .iter()
            .any(|p| p.kind == BracketSegmentKind::OpeningHook)
    );
}

#[test]
fn pure_geometric_bracket_supports_retake_notch_and_half_pedal_wave() {
    let systems = base_systems();
    let config = default_pedal_layout_config();
    let spans = vec![PedalSpan {
        span_id: 3,
        mode: PedalNotationMode::PureGeometricBracket,
        events: vec![
            ev(30, 0, 1, 6.0, PedalMarkRole::Press),
            ev(31, 0, 1, 14.0, PedalMarkRole::HalfPedalStart),
            ev(32, 0, 2, 22.0, PedalMarkRole::HalfPedalEnd),
            ev(33, 0, 2, 30.0, PedalMarkRole::Retake),
            ev(34, 0, 3, 44.0, PedalMarkRole::Release),
        ],
    }];

    let layout = match build_score_pedal_layout(&systems, &spans, &[], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    let frag = &layout.fragments[0];
    assert!(frag.glyphs.is_empty());
    assert_eq!(frag.retake_count, 1);
    assert_eq!(frag.half_pedal_segment_count, 1);
    assert!(
        frag.primitives
            .iter()
            .any(|p| p.kind == BracketSegmentKind::OpeningHook)
    );
    let notch = match frag
        .primitives
        .iter()
        .find(|p| p.kind == BracketSegmentKind::RetakeNotch)
    {
        Some(p) => p,
        None => {
            assert!(false, "缺少倒 V 形换踏板切口");
            return;
        }
    };
    assert_eq!(notch.points.len(), 3);
    assert!(notch.points[1].y_sp < frag.baseline_y_sp);

    let wave = match frag
        .primitives
        .iter()
        .find(|p| p.kind == BracketSegmentKind::HalfPedalWave)
    {
        Some(p) => p,
        None => {
            assert!(false, "缺少半踏波浪段");
            return;
        }
    };
    assert!(wave.points.len() >= 5);
}

#[test]
fn cross_system_break_creates_open_edges_and_reprints_cautionary_ped() {
    let systems = base_systems();
    let config = default_pedal_layout_config();
    let spans = vec![PedalSpan {
        span_id: 4,
        mode: PedalNotationMode::HybridPedWithHook,
        events: vec![
            ev(40, 0, 1, 12.0, PedalMarkRole::Press),
            ev(41, 2, 10, 28.0, PedalMarkRole::Release),
        ],
    }];

    let layout = match build_score_pedal_layout(&systems, &spans, &[], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    assert_eq!(layout.fragments.len(), 3);

    let first = &layout.fragments[0];
    assert_eq!(first.system_index, 0);
    assert!(!first.open_left);
    assert!(first.open_right);
    assert!(!first.reprinted_cautionary_ped);
    assert!(first.end_x_sp > 60.0);
    assert!(
        first
            .primitives
            .iter()
            .any(|p| p.kind == BracketSegmentKind::ContinuationTrailOut)
    );

    let middle = &layout.fragments[1];
    assert_eq!(middle.system_index, 1);
    assert!(middle.open_left);
    assert!(middle.open_right);
    assert!(middle.reprinted_cautionary_ped);
    assert!(
        middle
            .glyphs
            .iter()
            .any(|g| g.kind == PedalGlyphKind::CautionaryPedText && g.text == "(Ped.)")
    );

    let last = &layout.fragments[2];
    assert_eq!(last.system_index, 2);
    assert!(last.open_left);
    assert!(!last.open_right);
    assert!(last.reprinted_cautionary_ped);
    assert!(
        last.primitives
            .iter()
            .any(|p| p.kind == BracketSegmentKind::ClosingHook)
    );
}

#[test]
fn cross_system_without_reprint_omits_cautionary_ped() {
    let systems = base_systems();
    let mut config = default_pedal_layout_config();
    config.reprint_cautionary_ped_on_break = false;
    let spans = vec![PedalSpan {
        span_id: 5,
        mode: PedalNotationMode::HybridPedWithHook,
        events: vec![
            ev(50, 0, 1, 10.0, PedalMarkRole::Press),
            ev(51, 1, 5, 25.0, PedalMarkRole::Release),
        ],
    }];

    let layout = match build_score_pedal_layout(&systems, &spans, &[], &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    assert_eq!(layout.fragments.len(), 2);
    assert!(!layout.fragments[1].reprinted_cautionary_ped);
    assert!(layout.fragments[1].glyphs.is_empty());
}

#[test]
fn same_system_spans_share_unified_baseline_and_avoid_low_notes() {
    let systems = base_systems();
    let config = default_pedal_layout_config();
    let spans = vec![
        PedalSpan {
            span_id: 6,
            mode: PedalNotationMode::HybridPedWithHook,
            events: vec![
                ev(60, 0, 1, 6.0, PedalMarkRole::Press),
                ev(61, 0, 2, 20.0, PedalMarkRole::Release),
            ],
        },
        PedalSpan {
            span_id: 7,
            mode: PedalNotationMode::PureGeometricBracket,
            events: vec![
                ev(70, 0, 3, 24.0, PedalMarkRole::Press),
                ev(71, 0, 4, 48.0, PedalMarkRole::Release),
            ],
        },
    ];
    let obstacles = vec![LowNoteObstacle {
        obstacle_id: 1,
        system_index: 0,
        start_x_sp: 28.0,
        end_x_sp: 34.0,
        lowest_y_sp: 14.5,
    }];

    let layout = match build_score_pedal_layout(&systems, &spans, &obstacles, &config) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "意外失败：{}", err);
            return;
        }
    };

    let sys0 = match layout.system_baselines.get(&0) {
        Some(entry) => entry,
        None => {
            assert!(false, "缺少第 0 行基线结果");
            return;
        }
    };

    let expected_y = 14.5 + config.min_clearance_below_obstacle_sp + config.bracket_height_sp;
    assert!((sys0.baseline_y_sp - expected_y).abs() < 1e-6);
    assert!(sys0.shifted_by_obstacle_sp > 0.0);
    assert_eq!(layout.fragments.len(), 2);
    assert!((layout.fragments[0].baseline_y_sp - expected_y).abs() < 1e-6);
    assert!((layout.fragments[1].baseline_y_sp - expected_y).abs() < 1e-6);
}

#[test]
fn overlapping_spans_on_same_system_return_chinese_error() {
    let systems = base_systems();
    let config = default_pedal_layout_config();
    let spans = vec![
        PedalSpan {
            span_id: 10,
            mode: PedalNotationMode::PureGeometricBracket,
            events: vec![
                ev(100, 0, 1, 6.0, PedalMarkRole::Press),
                ev(101, 0, 2, 24.0, PedalMarkRole::Release),
            ],
        },
        PedalSpan {
            span_id: 11,
            mode: PedalNotationMode::PureGeometricBracket,
            events: vec![
                ev(110, 0, 2, 20.0, PedalMarkRole::Press),
                ev(111, 0, 3, 36.0, PedalMarkRole::Release),
            ],
        },
    ];

    let err = match build_score_pedal_layout(&systems, &spans, &[], &config) {
        Ok(_) => {
            assert!(false, "应当拒绝重叠踏板跨度");
            return;
        }
        Err(e) => e,
    };

    assert!(matches!(err, PedalSpecError::OverlappingPedalSpans { .. }));
    assert!(err.to_string().contains("水平重叠"));
}

#[test]
fn invalid_config_and_unpaired_half_pedal_are_rejected() {
    let mut bad_cfg: PedalLayoutConfig = default_pedal_layout_config();
    bad_cfg.bracket_height_sp = 0.0;
    let cfg_err = match validate_pedal_config(&bad_cfg) {
        Ok(_) => {
            assert!(false, "应当拒绝无效高度配置");
            return;
        }
        Err(e) => e,
    };
    assert!(cfg_err.to_string().contains("必须为正数"));

    let systems = base_systems();
    let config = default_pedal_layout_config();
    let spans = vec![PedalSpan {
        span_id: 20,
        mode: PedalNotationMode::PureGeometricBracket,
        events: vec![
            ev(200, 0, 1, 6.0, PedalMarkRole::Press),
            ev(201, 0, 1, 12.0, PedalMarkRole::HalfPedalStart),
            ev(202, 0, 2, 24.0, PedalMarkRole::Release),
        ],
    }];

    let err = match build_score_pedal_layout(&systems, &spans, &[], &config) {
        Ok(_) => {
            assert!(false, "应当拒绝未闭合半踏波浪段");
            return;
        }
        Err(e) => e,
    };
    assert!(matches!(err, PedalSpecError::UnpairedHalfPedal(20)));
    assert!(err.to_string().contains("未成对闭合"));
}

#[test]
fn fingerprint_is_deterministic_across_input_order() {
    let systems_a = base_systems();
    let systems_b: Vec<SystemSpanBounds> = base_systems().into_iter().rev().collect();
    let config = default_pedal_layout_config();

    let span_a = PedalSpan {
        span_id: 31,
        mode: PedalNotationMode::HybridPedWithHook,
        events: vec![
            ev(310, 0, 1, 6.0, PedalMarkRole::Press),
            ev(311, 0, 2, 18.0, PedalMarkRole::Release),
        ],
    };
    let span_b = PedalSpan {
        span_id: 32,
        mode: PedalNotationMode::PureGeometricBracket,
        events: vec![
            ev(320, 0, 3, 24.0, PedalMarkRole::Press),
            ev(321, 1, 6, 36.0, PedalMarkRole::Release),
        ],
    };

    let layout_a =
        match build_score_pedal_layout(&systems_a, &[span_a.clone(), span_b.clone()], &[], &config)
        {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "意外失败：{}", e);
                return;
            }
        };
    let layout_b = match build_score_pedal_layout(&systems_b, &[span_b, span_a], &[], &config) {
        Ok(v) => v,
        Err(e) => {
            assert!(false, "意外失败：{}", e);
            return;
        }
    };

    assert!(layout_a.fingerprint.starts_with("score-pedal-v1:"));
    assert_eq!(layout_a.fingerprint, layout_b.fingerprint);
}
