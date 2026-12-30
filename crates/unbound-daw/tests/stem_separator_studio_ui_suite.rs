use std::collections::BTreeSet;

use unbound_daw::views::stem_separator_studio_ui::copy::{
    COPY_ACC_CANVAS, COPY_ACC_ROOT, COPY_BADGE_DISABLED, COPY_BADGE_ENABLED, COPY_BADGE_MUTED,
    COPY_BADGE_SOLO, COPY_BAND_TABLE_SECTION, COPY_EMPTY_BANDS, COPY_LANE_HARMONIC_MID,
    COPY_LANE_HARMONIC_SIDE, COPY_LANE_PERCUSSIVE_MID, COPY_LANE_PERCUSSIVE_SIDE, COPY_MASK_BINARY,
    COPY_MASK_SOFT_RATIO, COPY_MASK_WIENER, COPY_METER_SECTION, COPY_MODE_COMBINED, COPY_MODE_HPSS,
    COPY_MODE_MS, COPY_PARAM_FFT_SIZE, COPY_PARAM_HARMONIC_WINDOW, COPY_PARAM_HOP_SIZE,
    COPY_PARAM_MASK_EXPONENT, COPY_PARAM_PERCUSSIVE_WINDOW, COPY_PARAM_RESIDUAL_FLOOR,
    COPY_PARAM_SECTION, COPY_SUBTITLE, COPY_TITLE, UI_COPY_CATALOG,
};
use unbound_daw::views::stem_separator_studio_ui::render::{
    KEY_STEM_SEP_STUDIO_CANVAS, KEY_STEM_SEP_STUDIO_ROOT, build_stem_sep_console_commands,
    count_console_primitives, render_stem_sep_console,
};
use unbound_daw::views::stem_separator_studio_ui::state::{
    ConsoleBandRow, ConsoleLayout, ConsoleMaskCurve, ConsoleModeTab, MAX_CONSOLE_PRIMITIVES,
    MAX_VISIBLE_BAND_ROWS, METER_CEIL_DB, METER_FLOOR_DB, StemSepConsoleViewModel,
    clamp_unit_ratio, normalize_db_to_ratio,
};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

fn make_sample_bands(count: usize) -> Vec<ConsoleBandRow> {
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let low = 40.0 + idx as f32 * 500.0;
        let high = low + 450.0;
        rows.push(ConsoleBandRow {
            rule_id: (idx as u32) + 1,
            low_hz: low,
            high_hz: high,
            harmonic_bias: ((idx % 10) as f32) / 10.0,
            mid_side_balance: 1.0 - (((idx % 10) as f32) / 10.0),
            enabled: idx % 2 == 0,
        });
    }
    rows
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn assert_all_commands_finite(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_finite(*rect));
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_finite(*bounds));
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for pt in points {
                    assert!(pt.x.is_finite() && pt.y.is_finite());
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            }
            _ => {}
        }
    }
}

fn assert_zero_rgba_commands(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                let fill_dbg = format!("{fill:?}");
                let stroke_dbg = format!("{stroke:?}");
                assert!(!fill_dbg.starts_with(concat!("Rg", "ba")));
                assert!(!stroke_dbg.starts_with(concat!("Rg", "ba")));
            }
            Draw2dCommand::Line { color, .. } => {
                let color_dbg = format!("{color:?}");
                assert!(!color_dbg.starts_with(concat!("Rg", "ba")));
            }
            Draw2dCommand::Text { color, .. } => {
                let color_dbg = format!("{color:?}");
                assert!(!color_dbg.starts_with(concat!("Rg", "ba")));
            }
            _ => {}
        }
    }
}

fn has_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

fn leaked_dev_tokens() -> [&'static str; 16] {
    [
        concat!("TO", "DO"),
        concat!("TB", "D"),
        concat!("FIX", "ME"),
        concat!("ADR", "-"),
        concat!("PR", "#"),
        concat!("PR", " #"),
        concat!("Issue", " #"),
        concat!("stem_sep_plan_", "v1"),
        concat!("sql", "ite"),
        concat!("Draw", "2d"),
        concat!("un", "safe"),
        concat!("pan", "ic"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!(".r", "s"),
        concat!("cra", "tes/"),
    ]
}

fn assert_no_leaked_dev_copy(text: &str) {
    for token in leaked_dev_tokens() {
        assert!(!text.contains(token));
    }
}

fn collect_texts(commands: &[Draw2dCommand]) -> Vec<&str> {
    let mut texts = Vec::new();
    for cmd in commands {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.as_str());
        }
    }
    texts
}

#[test]
fn full_load_respects_primitive_budget_and_finite_geometry() {
    let vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(MAX_VISIBLE_BAND_ROWS),
        ..StemSepConsoleViewModel::default()
    };
    let predicted = count_console_primitives(&vm);
    let (cmds, stats) = build_stem_sep_console_commands(&vm, DawThemeId::Dark, 1280.0, 800.0);

    assert_eq!(predicted, cmds.len());
    assert_eq!(stats.primitive_count, cmds.len());
    assert_eq!(stats.meter_count, 4);
    assert_eq!(stats.rendered_band_rows, MAX_VISIBLE_BAND_ROWS);
    assert_eq!(stats.theme_id, DawThemeId::Dark);
    assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
    assert_all_commands_finite(&cmds);
    assert_zero_rgba_commands(&cmds);
}

#[test]
fn empty_and_overflow_band_rows_respect_caps_and_empty_copy() {
    let empty_vm = StemSepConsoleViewModel::default();
    let empty_predicted = count_console_primitives(&empty_vm);
    let (empty_cmds, empty_stats) =
        build_stem_sep_console_commands(&empty_vm, DawThemeId::Light, 960.0, 640.0);

    assert_eq!(empty_predicted, empty_cmds.len());
    assert_eq!(empty_stats.primitive_count, empty_cmds.len());
    assert_eq!(empty_stats.rendered_band_rows, 0);
    assert!(empty_stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
    assert_all_commands_finite(&empty_cmds);
    assert!(collect_texts(&empty_cmds).contains(&COPY_EMPTY_BANDS));

    let overflow_vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(MAX_VISIBLE_BAND_ROWS + 16),
        ..StemSepConsoleViewModel::default()
    };
    let overflow_predicted = count_console_primitives(&overflow_vm);
    let (overflow_cmds, overflow_stats) =
        build_stem_sep_console_commands(&overflow_vm, DawThemeId::WarmAnalog, 1280.0, 900.0);

    assert_eq!(overflow_predicted, overflow_cmds.len());
    assert_eq!(overflow_stats.rendered_band_rows, MAX_VISIBLE_BAND_ROWS);
    assert_eq!(overflow_stats.primitive_count, overflow_cmds.len());
    assert!(overflow_stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
    assert_all_commands_finite(&overflow_cmds);
    assert!(!collect_texts(&overflow_cmds).contains(&COPY_EMPTY_BANDS));
}

#[test]
fn all_four_themes_emit_distinct_palettes_and_zero_rgba_colors() {
    let vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(MAX_VISIBLE_BAND_ROWS),
        ..StemSepConsoleViewModel::default()
    };

    let mut canvas_colors = Vec::with_capacity(4);
    let mut panel_colors = Vec::with_capacity(4);
    let mut base_count = None;

    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let (cmds, stats) = build_stem_sep_console_commands(&vm, theme_id, 1280.0, 800.0);
        assert_eq!(stats.theme_id, theme_id);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
        assert_all_commands_finite(&cmds);
        assert_zero_rgba_commands(&cmds);

        match base_count {
            None => base_count = Some(stats.primitive_count),
            Some(expected) => assert_eq!(stats.primitive_count, expected),
        }

        let root_fill = match cmds.first() {
            Some(Draw2dCommand::RoundedRect { fill, .. }) => Some(*fill),
            _ => None,
        };
        assert_eq!(root_fill, Some(tokens.surface.canvas.to_draw2d()));

        canvas_colors.push(tokens.surface.canvas);
        panel_colors.push(tokens.surface.panel);
    }

    for i in 0..canvas_colors.len() {
        for j in (i + 1)..canvas_colors.len() {
            assert_ne!(canvas_colors[i], canvas_colors[j]);
            assert_ne!(panel_colors[i], panel_colors[j]);
        }
    }
}

#[test]
fn mode_tabs_and_mask_curves_switch_active_styling_deterministically() {
    let tokens = StudioThemeTokens::for_theme(DawThemeId::HighContrast);
    let active_tab_fill = tokens.accent.primary.to_draw2d();
    let active_mask_fill = tokens.accent.selection_fill.to_draw2d();
    let mut base_count = None;
    let mut seen_tab_signatures = BTreeSet::new();
    let mut seen_mask_signatures = BTreeSet::new();

    for mode in ConsoleModeTab::ALL {
        for mask in ConsoleMaskCurve::ALL {
            let vm = StemSepConsoleViewModel {
                active_mode: mode,
                active_mask: mask,
                band_rows: make_sample_bands(4),
                ..StemSepConsoleViewModel::default()
            };
            let (cmds, stats) =
                build_stem_sep_console_commands(&vm, DawThemeId::HighContrast, 1280.0, 720.0);
            assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
            assert_all_commands_finite(&cmds);

            match base_count {
                None => base_count = Some(stats.primitive_count),
                Some(expected) => assert_eq!(stats.primitive_count, expected),
            }

            let tab_positions: Vec<usize> = cmds
                .iter()
                .enumerate()
                .filter_map(|(idx, cmd)| match cmd {
                    Draw2dCommand::RoundedRect { fill, rect, .. }
                        if rect.size.x == 104.0
                            && rect.size.y == 28.0
                            && *fill == active_tab_fill =>
                    {
                        Some(idx)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(tab_positions.len(), 1);
            seen_tab_signatures.insert(tab_positions[0]);

            let mask_positions: Vec<usize> = cmds
                .iter()
                .enumerate()
                .filter_map(|(idx, cmd)| match cmd {
                    Draw2dCommand::RoundedRect { fill, rect, .. }
                        if (rect.size.y - 34.0).abs() < 0.01 && *fill == active_mask_fill =>
                    {
                        Some(idx)
                    }
                    _ => None,
                })
                .collect();
            assert_eq!(mask_positions.len(), 1);
            seen_mask_signatures.insert(mask_positions[0]);
        }
    }

    assert_eq!(seen_tab_signatures.len(), ConsoleModeTab::ALL.len());
    assert_eq!(seen_mask_signatures.len(), ConsoleMaskCurve::ALL.len());
}

#[test]
fn meter_flags_thresholds_and_non_finite_readouts_render_safely() {
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(2),
        ..StemSepConsoleViewModel::default()
    };
    vm.meters[0].rms_db = -30.0;
    vm.meters[0].peak_db = -12.0;
    vm.meters[0].muted = true;
    vm.meters[0].solo = false;

    vm.meters[1].rms_db = -12.0;
    vm.meters[1].peak_db = -3.0;
    vm.meters[1].muted = false;
    vm.meters[1].solo = true;

    vm.meters[2].rms_db = f32::NAN;
    vm.meters[2].peak_db = f32::INFINITY;
    vm.meters[2].muted = false;
    vm.meters[2].solo = false;

    vm.meters[3].rms_db = -2.0;
    vm.meters[3].peak_db = 0.0;
    vm.meters[3].muted = false;
    vm.meters[3].solo = false;

    let (cmds, stats) = build_stem_sep_console_commands(&vm, DawThemeId::Dark, 1280.0, 800.0);
    assert_eq!(stats.meter_count, 4);
    assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
    assert_all_commands_finite(&cmds);

    let texts = collect_texts(&cmds);
    assert!(texts.contains(&COPY_BADGE_MUTED));
    assert!(texts.contains(&COPY_BADGE_SOLO));
    assert!(texts.contains(&"-- dB"));
    assert!(texts.contains(&"-30.0 dB"));
    assert!(texts.contains(&"-12.0 dB"));
    assert!(texts.contains(&"-2.0 dB"));

    let mut saw_muted_fill = false;
    let mut saw_solo_fill = false;
    let mut saw_yellow_meter = false;
    let mut saw_clip_meter = false;
    let mut saw_segment_off = false;

    for cmd in &cmds {
        if let Draw2dCommand::RoundedRect { fill, .. } = cmd {
            if *fill == tokens.status.error_soft.to_draw2d() {
                saw_muted_fill = true;
            }
            if *fill == tokens.status.warning_soft.to_draw2d() {
                saw_solo_fill = true;
            }
            if *fill == tokens.acoustic_meter.yellow.to_draw2d() {
                saw_yellow_meter = true;
            }
            if *fill == tokens.acoustic_meter.clip.to_draw2d() {
                saw_clip_meter = true;
            }
            if *fill == tokens.acoustic_meter.segment_off.to_draw2d() {
                saw_segment_off = true;
            }
        }
    }

    assert!(saw_muted_fill);
    assert!(saw_solo_fill);
    assert!(saw_yellow_meter);
    assert!(saw_clip_meter);
    assert!(saw_segment_off);
}

#[test]
fn band_row_enable_toggle_and_ratio_sanitization_drive_bar_geometry() {
    let tokens = StudioThemeTokens::for_theme(DawThemeId::Light);
    let vm = StemSepConsoleViewModel {
        band_rows: vec![
            ConsoleBandRow {
                rule_id: 1,
                low_hz: 20.0,
                high_hz: 200.0,
                harmonic_bias: -0.5,
                mid_side_balance: 1.8,
                enabled: true,
            },
            ConsoleBandRow {
                rule_id: 2,
                low_hz: 200.0,
                high_hz: 2000.0,
                harmonic_bias: f32::NAN,
                mid_side_balance: f32::NEG_INFINITY,
                enabled: false,
            },
        ],
        ..StemSepConsoleViewModel::default()
    };

    let (cmds, stats) = build_stem_sep_console_commands(&vm, DawThemeId::Light, 1024.0, 720.0);
    assert_eq!(stats.rendered_band_rows, 2);
    assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
    assert_all_commands_finite(&cmds);

    let texts = collect_texts(&cmds);
    assert!(texts.contains(&"20 - 200 Hz"));
    assert!(texts.contains(&"200 - 2000 Hz"));
    assert!(texts.contains(&COPY_BADGE_ENABLED));
    assert!(texts.contains(&COPY_BADGE_DISABLED));

    let enabled_badges = cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::RoundedRect { fill, .. } => {
                *fill == tokens.status.success_soft.to_draw2d()
            }
            _ => false,
        })
        .count();
    assert_eq!(enabled_badges, 1);

    let zero_width_bars = cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::RoundedRect { rect, .. } => rect.size.y == 6.0 && rect.size.x == 0.0,
            _ => false,
        })
        .count();
    assert!(zero_width_bars >= 3);
}

#[test]
fn console_layout_sections_are_ordered_and_handle_degenerate_viewports() {
    let viewports = [
        (1280.0, 800.0),
        (960.0, 640.0),
        (320.0, 240.0),
        (100.0, 80.0),
        (3840.0, 2160.0),
        (f32::NAN, f32::INFINITY),
        (-50.0, f32::NEG_INFINITY),
    ];

    for (w, h) in viewports {
        let layout = ConsoleLayout::compute(w, h);
        for rect in [
            layout.root_rect,
            layout.header_rect,
            layout.params_rect,
            layout.mask_bar_rect,
            layout.meters_rect,
            layout.bands_rect,
        ] {
            assert!(rect_is_finite(rect));
            assert!(rect.size.x >= 80.0);
        }

        assert!(layout.header_rect.origin.y < layout.params_rect.origin.y);
        assert!(layout.params_rect.origin.y < layout.mask_bar_rect.origin.y);
        assert!(layout.mask_bar_rect.origin.y < layout.meters_rect.origin.y);
        assert!(layout.meters_rect.origin.y < layout.bands_rect.origin.y);

        let header_end = layout.header_rect.origin.y + layout.header_rect.size.y;
        let params_end = layout.params_rect.origin.y + layout.params_rect.size.y;
        let mask_end = layout.mask_bar_rect.origin.y + layout.mask_bar_rect.size.y;
        let meters_end = layout.meters_rect.origin.y + layout.meters_rect.size.y;
        assert!(header_end < layout.params_rect.origin.y);
        assert!(params_end < layout.mask_bar_rect.origin.y);
        assert!(mask_end < layout.meters_rect.origin.y);
        assert!(meters_end < layout.bands_rect.origin.y);
    }

    let vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(5),
        ..StemSepConsoleViewModel::default()
    };
    for (w, h) in viewports {
        let stats = render_stem_sep_console(&vm, DawThemeId::Dark, w, h);
        assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
        assert_eq!(stats.rendered_band_rows, 5);
    }
}

#[test]
fn db_and_unit_ratio_helpers_satisfy_boundary_and_monotonic_contracts() {
    assert_eq!(normalize_db_to_ratio(f32::NAN), 0.0);
    assert_eq!(normalize_db_to_ratio(f32::INFINITY), 0.0);
    assert_eq!(normalize_db_to_ratio(f32::NEG_INFINITY), 0.0);
    assert_eq!(normalize_db_to_ratio(METER_FLOOR_DB), 0.0);
    assert_eq!(normalize_db_to_ratio(METER_FLOOR_DB - 30.0), 0.0);
    assert_eq!(normalize_db_to_ratio(METER_CEIL_DB), 1.0);
    assert_eq!(normalize_db_to_ratio(METER_CEIL_DB + 12.0), 1.0);

    let mid_db = (METER_FLOOR_DB + METER_CEIL_DB) * 0.5;
    assert!((normalize_db_to_ratio(mid_db) - 0.5).abs() < 1e-5);
    assert!(normalize_db_to_ratio(-24.0) < normalize_db_to_ratio(-12.0));
    assert!(normalize_db_to_ratio(-12.0) < normalize_db_to_ratio(-3.0));

    assert_eq!(clamp_unit_ratio(f32::NAN), 0.0);
    assert_eq!(clamp_unit_ratio(f32::INFINITY), 0.0);
    assert_eq!(clamp_unit_ratio(f32::NEG_INFINITY), 0.0);
    assert_eq!(clamp_unit_ratio(-1.0), 0.0);
    assert_eq!(clamp_unit_ratio(0.0), 0.0);
    assert_eq!(clamp_unit_ratio(0.42), 0.42);
    assert_eq!(clamp_unit_ratio(1.0), 1.0);
    assert_eq!(clamp_unit_ratio(2.5), 1.0);
}

#[test]
fn copy_catalog_and_rendered_texts_enforce_chinese_without_dev_leaks() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut keys = BTreeSet::new();
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(keys.insert(*key));
        assert!(has_cjk(value));
        assert_no_leaked_dev_copy(value);
    }

    let all_copy = [
        COPY_TITLE,
        COPY_SUBTITLE,
        COPY_ACC_ROOT,
        COPY_ACC_CANVAS,
        COPY_MODE_HPSS,
        COPY_MODE_MS,
        COPY_MODE_COMBINED,
        COPY_MASK_WIENER,
        COPY_MASK_SOFT_RATIO,
        COPY_MASK_BINARY,
        COPY_LANE_HARMONIC_MID,
        COPY_LANE_HARMONIC_SIDE,
        COPY_LANE_PERCUSSIVE_MID,
        COPY_LANE_PERCUSSIVE_SIDE,
        COPY_PARAM_SECTION,
        COPY_PARAM_FFT_SIZE,
        COPY_PARAM_HOP_SIZE,
        COPY_PARAM_HARMONIC_WINDOW,
        COPY_PARAM_PERCUSSIVE_WINDOW,
        COPY_PARAM_MASK_EXPONENT,
        COPY_PARAM_RESIDUAL_FLOOR,
        COPY_METER_SECTION,
        COPY_BAND_TABLE_SECTION,
        COPY_EMPTY_BANDS,
        COPY_BADGE_MUTED,
        COPY_BADGE_SOLO,
        COPY_BADGE_ENABLED,
        COPY_BADGE_DISABLED,
    ];
    for entry in all_copy {
        assert!(has_cjk(entry));
        assert_no_leaked_dev_copy(entry);
    }

    let vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(MAX_VISIBLE_BAND_ROWS),
        ..StemSepConsoleViewModel::default()
    };
    for theme_id in DawThemeId::ALL {
        let (cmds, _) = build_stem_sep_console_commands(&vm, theme_id, 1280.0, 800.0);
        let texts = collect_texts(&cmds);
        assert!(texts.contains(&COPY_TITLE));
        assert!(texts.contains(&COPY_SUBTITLE));
        assert!(texts.contains(&COPY_PARAM_SECTION));
        assert!(texts.contains(&COPY_METER_SECTION));
        assert!(texts.contains(&COPY_BAND_TABLE_SECTION));
        for text in texts {
            assert!(!text.is_empty());
            assert_no_leaked_dev_copy(text);
        }
    }
}

#[test]
fn stem_separator_studio_sources_and_keys_respect_redlines() {
    assert_ne!(KEY_STEM_SEP_STUDIO_ROOT, 0);
    assert_ne!(KEY_STEM_SEP_STUDIO_CANVAS, 0);
    assert_ne!(KEY_STEM_SEP_STUDIO_ROOT, KEY_STEM_SEP_STUDIO_CANVAS);

    let files = [
        include_str!("../src/views/stem_separator_studio_ui/mod.rs"),
        include_str!("../src/views/stem_separator_studio_ui/copy.rs"),
        include_str!("../src/views/stem_separator_studio_ui/state.rs"),
        include_str!("../src/views/stem_separator_studio_ui/render.rs"),
    ];
    let forbidden = [
        concat!("Draw2dColor::", "Rgba"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "safe"),
        concat!("ext", "ern"),
        concat!("unw", "rap()"),
        concat!("exp", "ect("),
        concat!("pan", "ic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];
    for source in files {
        for pattern in forbidden {
            assert!(!source.contains(pattern));
        }
    }
}
