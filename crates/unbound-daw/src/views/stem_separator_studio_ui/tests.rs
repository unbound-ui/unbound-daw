use crate::views::stem_separator_studio_ui::{
    ConsoleBandRow, ConsoleMaskCurve, ConsoleModeTab, MAX_CONSOLE_PRIMITIVES,
    MAX_VISIBLE_BAND_ROWS, StemSepConsoleViewModel, UI_COPY_CATALOG,
    build_stem_sep_console_commands, clamp_unit_ratio, count_console_primitives,
    normalize_db_to_ratio, render_stem_sep_console,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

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

#[test]
fn full_load_respects_primitive_budget() {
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
    assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
}

#[test]
fn empty_bands_matches_predicted_primitive_count() {
    let vm = StemSepConsoleViewModel::default();
    let predicted = count_console_primitives(&vm);
    let (cmds, stats) = build_stem_sep_console_commands(&vm, DawThemeId::Light, 960.0, 640.0);

    assert_eq!(predicted, cmds.len());
    assert_eq!(stats.primitive_count, cmds.len());
    assert_eq!(stats.rendered_band_rows, 0);
    assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
}

#[test]
fn band_rows_are_capped_at_max_visible() {
    let vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(MAX_VISIBLE_BAND_ROWS + 12),
        ..StemSepConsoleViewModel::default()
    };
    let stats = render_stem_sep_console(&vm, DawThemeId::WarmAnalog, 1280.0, 900.0);

    assert_eq!(stats.rendered_band_rows, MAX_VISIBLE_BAND_ROWS);
    assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
}

#[test]
fn all_four_themes_render_with_distinct_tokens() {
    let vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(6),
        ..StemSepConsoleViewModel::default()
    };

    let mut canvas_colors = Vec::with_capacity(4);
    for theme_id in DawThemeId::ALL {
        let stats = render_stem_sep_console(&vm, theme_id, 1024.0, 720.0);
        assert_eq!(stats.theme_id, theme_id);
        assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
        canvas_colors.push(StudioThemeTokens::for_theme(theme_id).surface.canvas);
    }

    assert_ne!(canvas_colors[0], canvas_colors[1]);
    assert_ne!(canvas_colors[0], canvas_colors[2]);
    assert_ne!(canvas_colors[0], canvas_colors[3]);
}

#[test]
fn copy_catalog_is_non_empty_chinese_without_internal_leaks() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = ["TODO", "FIXME", "stem_sep_plan_v1", "ADR-", "PR#"];

    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
        for token in forbidden {
            assert!(!value.contains(token));
        }
    }
}

#[test]
fn mode_tabs_and_mask_curves_render_without_budget_drift() {
    let mut base_count = None;
    for mode in ConsoleModeTab::ALL {
        for mask in ConsoleMaskCurve::ALL {
            let vm = StemSepConsoleViewModel {
                active_mode: mode,
                active_mask: mask,
                band_rows: make_sample_bands(4),
                ..StemSepConsoleViewModel::default()
            };
            let stats = render_stem_sep_console(&vm, DawThemeId::HighContrast, 1280.0, 720.0);
            assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
            match base_count {
                None => base_count = Some(stats.primitive_count),
                Some(expected) => assert_eq!(stats.primitive_count, expected),
            }
        }
    }
}

#[test]
fn db_and_unit_ratio_helpers_sanitize_non_finite_and_out_of_range() {
    assert_eq!(normalize_db_to_ratio(f32::NAN), 0.0);
    assert_eq!(normalize_db_to_ratio(f32::INFINITY), 0.0);
    assert_eq!(normalize_db_to_ratio(-120.0), 0.0);
    assert_eq!(normalize_db_to_ratio(18.0), 1.0);
    assert!(normalize_db_to_ratio(-27.0) > 0.4);
    assert!(normalize_db_to_ratio(-27.0) < 0.6);

    assert_eq!(clamp_unit_ratio(f32::NAN), 0.0);
    assert_eq!(clamp_unit_ratio(f32::NEG_INFINITY), 0.0);
    assert_eq!(clamp_unit_ratio(-0.5), 0.0);
    assert_eq!(clamp_unit_ratio(1.8), 1.0);
    assert_eq!(clamp_unit_ratio(0.35), 0.35);
}

#[test]
fn degenerate_viewports_and_meter_flags_render_safely() {
    let mut vm = StemSepConsoleViewModel {
        band_rows: make_sample_bands(3),
        ..StemSepConsoleViewModel::default()
    };
    vm.meters[0].muted = true;
    vm.meters[1].solo = true;
    vm.meters[2].rms_db = f32::NAN;
    vm.meters[3].peak_db = 0.0;

    for (w, h) in [(1280.0, 720.0), (100.0, 80.0), (f32::NAN, f32::INFINITY)] {
        let (cmds, stats) = build_stem_sep_console_commands(&vm, DawThemeId::Dark, w, h);
        assert_eq!(cmds.len(), stats.primitive_count);
        assert!(stats.primitive_count <= MAX_CONSOLE_PRIMITIVES);
        assert_eq!(stats.rendered_band_rows, 3);
    }
}

#[test]
fn source_files_respect_zero_rgba_and_safety_hygiene() {
    let files = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("render.rs"),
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
    ];

    for source in files {
        for pattern in forbidden {
            assert!(!source.contains(pattern));
        }
    }
}
