use unbound_ui::math::Rect;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::copy::{UI_COPY_CATALOG, copy_value};
use super::render::{WATERMARK_EMBED_CONSOLE_PRIMITIVE_BUDGET, WatermarkEmbedConsoleView};
use super::state::{
    MAX_GUARD_INTERVAL_MS, MAX_GUARD_LEVEL_DBFS, MAX_STRENGTH_DB, MIN_GUARD_INTERVAL_MS,
    MIN_GUARD_LEVEL_DBFS, MIN_STRENGTH_DB, WatermarkEmbedConsoleState, WatermarkThemePalette,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| {
        let code = ch as u32;
        (0x4E00..=0x9FFF).contains(&code) || (0x3400..=0x4DBF).contains(&code)
    })
}

fn is_token_color(color: &Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn assert_all_commands_use_tokens(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(is_token_color(fill));
                assert!(is_token_color(stroke));
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Glyph { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(is_token_color(color));
            }
            _ => {}
        }
    }
}

#[test]
fn renders_all_four_daw_themes_with_token_colors_only() {
    let state = WatermarkEmbedConsoleState::default();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);

    for theme_id in DawThemeId::ALL {
        let expected = StudioThemeTokens::for_theme(theme_id);
        let palette = WatermarkThemePalette::for_theme(theme_id);
        assert_eq!(palette.theme_id, theme_id);
        assert_eq!(palette.canvas_bg, expected.surface.canvas);
        assert_eq!(palette.panel_bg, expected.surface.panel);
        assert_eq!(palette.card_bg, expected.surface.card);
        assert_eq!(palette.accent_primary, expected.accent.primary);

        let mut out = Vec::new();
        let emitted = WatermarkEmbedConsoleView::render(&state, theme_id, bounds, &mut out);
        assert_eq!(emitted, out.len());
        assert!(emitted > 0);
        assert!(emitted <= WATERMARK_EMBED_CONSOLE_PRIMITIVE_BUDGET);
        assert_all_commands_use_tokens(&out);
    }
}

#[test]
fn primitive_count_stays_within_budget_under_extreme_inputs() {
    let viewports = [
        Rect::new(0.0, 0.0, 0.0, 0.0),
        Rect::new(0.0, 0.0, 320.0, 240.0),
        Rect::new(16.0, 24.0, 960.0, 540.0),
        Rect::new(0.0, 0.0, 1920.0, 1080.0),
        Rect::new(f32::NAN, f32::INFINITY, f32::NAN, f32::NEG_INFINITY),
    ];
    let states = [
        WatermarkEmbedConsoleState::default(),
        WatermarkEmbedConsoleState {
            scheme_index: 999,
            strength_db: f32::NAN,
            guard_enabled: true,
            guard_interval_ms: 0,
            guard_level_dbfs: 20.0,
            isrc_input: String::new(),
        },
        WatermarkEmbedConsoleState {
            scheme_index: 0,
            strength_db: -100.0,
            guard_enabled: false,
            guard_interval_ms: 200_000,
            guard_level_dbfs: -90.0,
            isrc_input: "INVALID".to_string(),
        },
    ];

    for state in &states {
        for bounds in viewports {
            let mut out = Vec::new();
            let count =
                WatermarkEmbedConsoleView::render(state, DawThemeId::Dark, bounds, &mut out);
            assert_eq!(count, out.len());
            assert!(count <= WATERMARK_EMBED_CONSOLE_PRIMITIVE_BUDGET);
            assert!(count > 0);
        }
    }
}

#[test]
fn ui_copy_catalog_is_100_percent_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(contains_cjk(value));
        assert_eq!(copy_value(key), *value);
    }
    assert_eq!(copy_value("__missing_key__"), "");
}

#[test]
fn state_clamping_and_isrc_validation_behave_deterministically() {
    let state = WatermarkEmbedConsoleState {
        scheme_index: 5,
        strength_db: 12.0,
        guard_enabled: true,
        guard_interval_ms: 100,
        guard_level_dbfs: -100.0,
        isrc_input: "US-RC1-76-07839".to_string(),
    };
    assert_eq!(state.normalized_scheme_index(), 2);
    assert_eq!(state.clamped_strength_db(), MAX_STRENGTH_DB);
    assert_eq!(state.clamped_guard_interval_ms(), MIN_GUARD_INTERVAL_MS);
    assert_eq!(state.clamped_guard_level_dbfs(), MIN_GUARD_LEVEL_DBFS);
    assert!(state.is_isrc_valid());

    let high = WatermarkEmbedConsoleState {
        scheme_index: 0,
        strength_db: -200.0,
        guard_enabled: false,
        guard_interval_ms: 999_999,
        guard_level_dbfs: 10.0,
        isrc_input: "12-345-67-89012".to_string(),
    };
    assert_eq!(high.clamped_strength_db(), MIN_STRENGTH_DB);
    assert_eq!(high.clamped_guard_interval_ms(), MAX_GUARD_INTERVAL_MS);
    assert_eq!(high.clamped_guard_level_dbfs(), MAX_GUARD_LEVEL_DBFS);
    assert!(!high.is_isrc_valid());
}

#[test]
fn guard_toggle_changes_rendered_commands() {
    let bounds = Rect::new(0.0, 0.0, 1024.0, 600.0);
    let enabled_state = WatermarkEmbedConsoleState {
        guard_enabled: true,
        ..WatermarkEmbedConsoleState::default()
    };
    let disabled_state = WatermarkEmbedConsoleState {
        guard_enabled: false,
        ..WatermarkEmbedConsoleState::default()
    };

    let mut out_on = Vec::new();
    let mut out_off = Vec::new();
    let count_on = WatermarkEmbedConsoleView::render(
        &enabled_state,
        DawThemeId::WarmAnalog,
        bounds,
        &mut out_on,
    );
    let count_off = WatermarkEmbedConsoleView::render(
        &disabled_state,
        DawThemeId::WarmAnalog,
        bounds,
        &mut out_off,
    );
    assert!(count_on > count_off);
    assert_ne!(out_on, out_off);
}
