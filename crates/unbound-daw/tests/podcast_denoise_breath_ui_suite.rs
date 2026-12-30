#[path = "."]
mod views {
    #[path = "../src/views/podcast_denoise_breath_ui/mod.rs"]
    pub mod podcast_denoise_breath_ui;
    pub use unbound_daw::views::studio_theme;
}

use std::collections::BTreeSet;

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::podcast_denoise_breath_ui::copy::{
    COPY_BTN_APPLY_BATCH_TRIM, COPY_BTN_CAPTURE_NOISE, COPY_BTN_FILTER_EXEMPT_OFF,
    COPY_BTN_FILTER_EXEMPT_ON, COPY_EMPTY_MARKERS_HINT, COPY_EMPTY_MARKERS_TITLE,
    COPY_PANEL_MARKERS_TITLE, COPY_PANEL_SPECTRUM_TITLE, COPY_SPEAKER_UNSELECTED,
    COPY_SPECTRUM_EMPTY, COPY_STATUS_BATCH_TRIM_NONE, COPY_STATUS_FILTER_ALL_MARKERS,
    COPY_STATUS_FILTER_EXEMPT_ONLY, COPY_STATUS_MARKER_NOT_FOUND, COPY_STATUS_NOISE_CAPTURED,
    COPY_STATUS_NOISE_CAPTURE_NO_SPEAKER, COPY_STATUS_READY, COPY_THEME_DARK,
    COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG, COPY_VIEW_SUBTITLE,
    COPY_VIEW_TITLE, format_batch_trim_applied, format_marker_count_badge,
    format_marker_exempt_changed, format_strength_percent, format_strength_updated,
};
use crate::views::podcast_denoise_breath_ui::render::{
    MAX_PRIMITIVES_DENOISE_BREATH_UI, build_denoise_breath_view_primitives,
};
use crate::views::podcast_denoise_breath_ui::state::{
    BreathMarkerDisplay, DenoiseBandDisplay, DenoiseBreathAction, MAX_BAND_DISPLAY_COUNT,
    MAX_MARKER_DISPLAY_COUNT, MAX_NOISE_FLOOR_DB_DISPLAY, MAX_REDUCTION_DB_DISPLAY,
    MAX_STRENGTH_PERCENT, MIN_NOISE_FLOOR_DB_DISPLAY, MIN_STRENGTH_PERCENT,
    PodcastDenoiseBreathViewState, clamp_strength_percent, normalize_confidence,
    normalize_noise_floor_ratio, normalize_reduction_ratio, reduce_denoise_breath_action,
};
use crate::views::podcast_denoise_breath_ui::UI_COPY_CATALOG;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

const TRADITIONAL_ONLY_CHARS: [char; 20] = [
    '網', '塊', '異', '數', '獨', '項', '體', '點', '換', '設', '預', '對', '調', '軌', '聲', '響',
    '標', '採', '降', '濾',
];

fn make_full_load_state() -> PodcastDenoiseBreathViewState {
    let mut bands = Vec::with_capacity(MAX_BAND_DISPLAY_COUNT);
    for idx in 0..MAX_BAND_DISPLAY_COUNT {
        let freq = 60.0 * 1.18_f32.powi(idx as i32);
        bands.push(DenoiseBandDisplay {
            center_hz: freq,
            noise_floor_db: -72.0 + (idx as f32 * 0.6),
            reduction_db: 6.0 + ((idx % 6) as f32 * 3.0),
        });
    }

    let mut markers = Vec::with_capacity(MAX_MARKER_DISPLAY_COUNT);
    for idx in 0..MAX_MARKER_DISPLAY_COUNT {
        markers.push(BreathMarkerDisplay {
            marker_id: (idx + 1) as u64,
            speaker_label: format!("说话人 {}", (idx % 4) + 1),
            time_label: format!("00:{:02}.0 - 00:{:02}.4", idx * 2, idx * 2 + 1),
            kind_label: if idx % 3 == 0 {
                "气口".to_string()
            } else if idx % 3 == 1 {
                "口水音".to_string()
            } else {
                "长静音".to_string()
            },
            confidence: 0.45 + ((idx % 5) as f32 * 0.11),
            exempt: idx % 4 == 0,
        });
    }

    PodcastDenoiseBreathViewState {
        selected_speaker_id: "主持甲".to_string(),
        strength_percent: 65,
        bands,
        markers,
        show_exempt_only: false,
        status_message: COPY_STATUS_READY.to_string(),
    }
}

fn make_overflow_state() -> PodcastDenoiseBreathViewState {
    let mut state = make_full_load_state();
    for idx in MAX_BAND_DISPLAY_COUNT..(MAX_BAND_DISPLAY_COUNT * 2) {
        state.bands.push(DenoiseBandDisplay {
            center_hz: 100.0 + idx as f32 * 250.0,
            noise_floor_db: -60.0 + (idx % 12) as f32,
            reduction_db: 8.0 + (idx % 8) as f32 * 2.0,
        });
    }
    for idx in MAX_MARKER_DISPLAY_COUNT..(MAX_MARKER_DISPLAY_COUNT * 2) {
        state.markers.push(BreathMarkerDisplay {
            marker_id: (idx + 1) as u64,
            speaker_label: format!("嘉宾 {}", (idx % 3) + 1),
            time_label: format!("01:{:02}.0 - 01:{:02}.5", idx % 50, (idx % 50) + 1),
            kind_label: "气口".to_string(),
            confidence: 0.8,
            exempt: idx % 2 == 0,
        });
    }
    state
}

fn color_is_token_only(color: Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
}

fn is_token_none(color: Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(Token::NONE))
}

fn all_commands_use_token_colors(cmds: &[Draw2dCommand]) -> bool {
    cmds.iter().all(|cmd| match cmd {
        Draw2dCommand::Rect { fill, stroke, .. }
        | Draw2dCommand::RoundedRect { fill, stroke, .. }
        | Draw2dCommand::Circle { fill, stroke, .. } => {
            color_is_token_only(*fill) && color_is_token_only(*stroke)
        }
        Draw2dCommand::Line { color, .. }
        | Draw2dCommand::Polyline { color, .. }
        | Draw2dCommand::Text { color, .. } => color_is_token_only(*color),
        _ => false,
    })
}

fn count_token_none_strokes(cmds: &[Draw2dCommand]) -> usize {
    cmds.iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::Rect { stroke, .. }
            | Draw2dCommand::RoundedRect { stroke, .. }
            | Draw2dCommand::Circle { stroke, .. } => is_token_none(*stroke),
            _ => false,
        })
        .count()
}

fn any_text_uses_token_none(cmds: &[Draw2dCommand]) -> bool {
    cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { color, .. } => is_token_none(*color),
        _ => false,
    })
}

fn count_border_token(cmds: &[Draw2dCommand], token: Token) -> usize {
    cmds.iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::RoundedRect { stroke, .. } => match stroke {
                Draw2dColor::Token(t) => *t == token,
                _ => false,
            },
            _ => false,
        })
        .count()
}

fn collect_texts(cmds: &[Draw2dCommand]) -> Vec<&str> {
    let mut texts = Vec::new();
    for cmd in cmds {
        if let Draw2dCommand::Text { text, .. } = cmd {
            texts.push(text.as_str());
        }
    }
    texts
}

fn has_simplified_chinese_char(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn has_traditional_only_char(text: &str) -> bool {
    text.chars()
        .any(|ch| TRADITIONAL_ONLY_CHARS.contains(&ch))
}

fn theme_label(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => COPY_THEME_DARK,
        DawThemeId::Light => COPY_THEME_LIGHT,
        DawThemeId::WarmAnalog => COPY_THEME_WARM_ANALOG,
        DawThemeId::HighContrast => COPY_THEME_HIGH_CONTRAST,
    }
}

fn assert_all_geometry_finite(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect {
                rect,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect.origin.x.is_finite());
                assert!(rect.origin.y.is_finite());
                assert!(rect.size.x.is_finite() && rect.size.x >= 0.0);
                assert!(rect.size.y.is_finite() && rect.size.y >= 0.0);
                assert!(stroke_width.is_finite() && *stroke_width >= 0.0);
                assert!(opacity.is_finite() && (0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::RoundedRect {
                rect,
                radii,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(rect.origin.x.is_finite());
                assert!(rect.origin.y.is_finite());
                assert!(rect.size.x.is_finite() && rect.size.x >= 0.0);
                assert!(rect.size.y.is_finite() && rect.size.y >= 0.0);
                assert!(radii.iter().all(|r| r.is_finite() && *r >= 0.0));
                assert!(stroke_width.is_finite() && *stroke_width >= 0.0);
                assert!(opacity.is_finite() && (0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::Circle {
                center,
                radius,
                stroke_width,
                opacity,
                ..
            } => {
                assert!(center.x.is_finite() && center.y.is_finite());
                assert!(radius.is_finite() && *radius >= 0.0);
                assert!(stroke_width.is_finite() && *stroke_width >= 0.0);
                assert!(opacity.is_finite() && (0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::Line {
                start,
                end,
                width,
                opacity,
                ..
            } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
                assert!(width.is_finite() && *width >= 0.0);
                assert!(opacity.is_finite() && (0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::Polyline {
                points,
                width,
                opacity,
                ..
            } => {
                assert!(points.iter().all(|p| p.x.is_finite() && p.y.is_finite()));
                assert!(width.is_finite() && *width >= 0.0);
                assert!(opacity.is_finite() && (0.0..=1.0).contains(opacity));
            }
            Draw2dCommand::Text {
                bounds,
                font_size,
                opacity,
                ..
            } => {
                assert!(bounds.origin.x.is_finite());
                assert!(bounds.origin.y.is_finite());
                assert!(bounds.size.x.is_finite() && bounds.size.x >= 0.0);
                assert!(bounds.size.y.is_finite() && bounds.size.y >= 0.0);
                assert!(font_size.is_finite() && *font_size > 0.0);
                assert!(opacity.is_finite() && (0.0..=1.0).contains(opacity));
            }
            _ => {}
        }
    }
}

#[test]
fn default_state_has_valid_initial_values() {
    let state = PodcastDenoiseBreathViewState::default();
    assert!(state.selected_speaker_id.trim().is_empty());
    assert_eq!(state.strength_percent, 60);
    assert!(state.bands.is_empty());
    assert!(state.markers.is_empty());
    assert!(!state.show_exempt_only);
    assert_eq!(state.status_message, COPY_STATUS_READY);
    assert_eq!(state.visible_marker_count(), 0);
    assert_eq!(state.pending_trim_count(), 0);
    assert_eq!(state.exempt_marker_count(), 0);
}

#[test]
fn all_four_themes_render_within_primitive_budget_and_token_only() {
    assert_eq!(MAX_PRIMITIVES_DENOISE_BREATH_UI, 1150);
    let state = make_full_load_state();

    for theme in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme);
        assert_eq!(tokens.id, theme);

        let cmds = build_denoise_breath_view_primitives(&state, theme, 1280.0, 820.0);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= MAX_PRIMITIVES_DENOISE_BREATH_UI);
        assert!(all_commands_use_token_colors(&cmds));
        assert!(count_token_none_strokes(&cmds) > 0);
        assert!(!any_text_uses_token_none(&cmds));
        assert_all_geometry_finite(&cmds);

        let texts = collect_texts(&cmds);
        assert!(texts.contains(&theme_label(theme)));
        assert!(texts.contains(&COPY_VIEW_TITLE));
        assert!(texts.contains(&COPY_VIEW_SUBTITLE));
    }
}

#[test]
fn four_themes_produce_distinct_command_lists_and_border_tokens() {
    let state = make_full_load_state();
    let dark = build_denoise_breath_view_primitives(&state, DawThemeId::Dark, 1280.0, 820.0);
    let light = build_denoise_breath_view_primitives(&state, DawThemeId::Light, 1280.0, 820.0);
    let warm = build_denoise_breath_view_primitives(&state, DawThemeId::WarmAnalog, 1280.0, 820.0);
    let hc = build_denoise_breath_view_primitives(&state, DawThemeId::HighContrast, 1280.0, 820.0);

    assert_ne!(dark, light);
    assert_ne!(dark, warm);
    assert_ne!(dark, hc);
    assert_ne!(light, warm);
    assert_ne!(light, hc);
    assert_ne!(warm, hc);

    assert!(count_border_token(&dark, Token::CARD_BORDER) > 0);
    assert_eq!(count_border_token(&dark, Token::OUTLINE_STRONG), 0);
    assert!(count_border_token(&light, Token::CARD_BORDER) > 0);
    assert!(count_border_token(&warm, Token::CARD_BORDER) > 0);
    assert!(count_border_token(&hc, Token::OUTLINE_STRONG) > 0);
    assert_eq!(count_border_token(&hc, Token::CARD_BORDER), 0);
}

#[test]
fn token_none_is_preserved_for_transparent_strokes_only() {
    let state = make_full_load_state();
    let cmds = build_denoise_breath_view_primitives(&state, DawThemeId::Dark, 1280.0, 820.0);

    let none_strokes = count_token_none_strokes(&cmds);
    assert!(none_strokes >= state.bands.len() * 3 + state.markers.len() * 2 + 1);
    assert!(!any_text_uses_token_none(&cmds));

    for cmd in &cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(!is_token_none(*fill));
                let _ = stroke;
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(!is_token_none(*color));
            }
            _ => {}
        }
    }
}

#[test]
fn full_and_overflow_loads_cap_primitives_and_display_counts() {
    let full = make_full_load_state();
    let overflow = make_overflow_state();

    assert_eq!(full.bands.len(), MAX_BAND_DISPLAY_COUNT);
    assert_eq!(full.markers.len(), MAX_MARKER_DISPLAY_COUNT);
    assert!(overflow.bands.len() > MAX_BAND_DISPLAY_COUNT);
    assert!(overflow.markers.len() > MAX_MARKER_DISPLAY_COUNT);

    for theme in DawThemeId::ALL {
        let full_cmds = build_denoise_breath_view_primitives(&full, theme, 1280.0, 820.0);
        let overflow_cmds = build_denoise_breath_view_primitives(&overflow, theme, 1280.0, 820.0);
        assert!(full_cmds.len() <= MAX_PRIMITIVES_DENOISE_BREATH_UI);
        assert!(overflow_cmds.len() <= MAX_PRIMITIVES_DENOISE_BREATH_UI);
        assert_eq!(full_cmds.len(), overflow_cmds.len());
    }
}

#[test]
fn degenerate_viewports_render_safely_with_finite_geometry() {
    let empty = PodcastDenoiseBreathViewState::default();
    let full = make_full_load_state();
    let viewports = [
        (f32::NAN, f32::NAN),
        (f32::NEG_INFINITY, f32::INFINITY),
        (-100.0, -50.0),
        (0.0, 0.0),
        (120.0, 90.0),
        (3840.0, 2160.0),
    ];

    for (w, h) in viewports {
        for state in [&empty, &full] {
            let cmds = build_denoise_breath_view_primitives(state, DawThemeId::Dark, w, h);
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= MAX_PRIMITIVES_DENOISE_BREATH_UI);
            assert!(all_commands_use_token_colors(&cmds));
            assert_all_geometry_finite(&cmds);
        }
    }
}

#[test]
fn capture_noise_print_boundary_conditions() {
    let mut state = PodcastDenoiseBreathViewState::default();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::CaptureNoisePrint);
    assert!(state.bands.is_empty());
    assert_eq!(state.status_message, COPY_STATUS_NOISE_CAPTURE_NO_SPEAKER);

    state.selected_speaker_id = "   \t  ".to_string();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::CaptureNoisePrint);
    assert!(state.bands.is_empty());
    assert_eq!(state.status_message, COPY_STATUS_NOISE_CAPTURE_NO_SPEAKER);

    state.selected_speaker_id = "主播甲".to_string();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::CaptureNoisePrint);
    assert_eq!(state.bands.len(), 4);
    assert_eq!(state.status_message, COPY_STATUS_NOISE_CAPTURED);

    let custom_bands = state.bands.clone();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::CaptureNoisePrint);
    assert_eq!(state.bands, custom_bands);
    assert_eq!(state.status_message, COPY_STATUS_NOISE_CAPTURED);
}

#[test]
fn toggle_exempt_boundary_conditions() {
    let mut empty = PodcastDenoiseBreathViewState::default();
    reduce_denoise_breath_action(&mut empty, DenoiseBreathAction::ToggleExempt(1));
    assert!(empty.markers.is_empty());
    assert_eq!(empty.status_message, COPY_STATUS_MARKER_NOT_FOUND);

    let mut state = make_full_load_state();
    let initial_exempt = state.exempt_marker_count();
    let initial_pending = state.pending_trim_count();

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleExempt(2));
    assert_eq!(state.exempt_marker_count(), initial_exempt + 1);
    assert_eq!(state.pending_trim_count(), initial_pending - 1);
    assert_eq!(state.status_message, format_marker_exempt_changed(2, true));

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleExempt(2));
    assert_eq!(state.exempt_marker_count(), initial_exempt);
    assert_eq!(state.pending_trim_count(), initial_pending);
    assert_eq!(state.status_message, format_marker_exempt_changed(2, false));

    let before = state.markers.clone();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleExempt(999_999));
    assert_eq!(state.markers, before);
    assert_eq!(state.status_message, COPY_STATUS_MARKER_NOT_FOUND);
}

#[test]
fn apply_batch_trim_boundary_conditions() {
    let mut empty = PodcastDenoiseBreathViewState::default();
    reduce_denoise_breath_action(&mut empty, DenoiseBreathAction::ApplyBatchTrim);
    assert!(empty.markers.is_empty());
    assert_eq!(empty.status_message, COPY_STATUS_BATCH_TRIM_NONE);

    let mut state = make_full_load_state();
    let target_exempt = state.exempt_marker_count();
    let pending_before = state.pending_trim_count();
    assert!(pending_before > 0);

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ApplyBatchTrim);
    assert_eq!(state.markers.len(), target_exempt);
    assert_eq!(state.pending_trim_count(), 0);
    assert!(state.markers.iter().all(|marker| marker.exempt));
    assert_eq!(
        state.status_message,
        format_batch_trim_applied(pending_before)
    );

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ApplyBatchTrim);
    assert_eq!(state.markers.len(), target_exempt);
    assert_eq!(state.status_message, COPY_STATUS_BATCH_TRIM_NONE);
}

#[test]
fn toggle_filter_exempt_only_updates_visibility_and_render() {
    let mut state = make_full_load_state();
    let total = state.markers.len();
    let all_cmds = build_denoise_breath_view_primitives(&state, DawThemeId::Light, 1280.0, 820.0);
    assert!(collect_texts(&all_cmds).contains(&COPY_BTN_FILTER_EXEMPT_OFF));

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleFilterExemptOnly);
    assert!(state.show_exempt_only);
    assert_eq!(state.visible_marker_count(), state.exempt_marker_count());
    assert!(state.visible_marker_count() < total);
    assert_eq!(state.status_message, COPY_STATUS_FILTER_EXEMPT_ONLY);

    let filtered_cmds =
        build_denoise_breath_view_primitives(&state, DawThemeId::Light, 1280.0, 820.0);
    assert!(filtered_cmds.len() < all_cmds.len());
    assert!(collect_texts(&filtered_cmds).contains(&COPY_BTN_FILTER_EXEMPT_ON));

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleFilterExemptOnly);
    assert!(!state.show_exempt_only);
    assert_eq!(state.visible_marker_count(), total);
    assert_eq!(state.status_message, COPY_STATUS_FILTER_ALL_MARKERS);

    for marker in &mut state.markers {
        marker.exempt = false;
    }
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleFilterExemptOnly);
    assert_eq!(state.visible_marker_count(), 0);
    let empty_filter_cmds =
        build_denoise_breath_view_primitives(&state, DawThemeId::Dark, 1280.0, 820.0);
    let empty_texts = collect_texts(&empty_filter_cmds);
    assert!(empty_texts.contains(&COPY_EMPTY_MARKERS_TITLE));
    assert!(empty_texts.contains(&COPY_EMPTY_MARKERS_HINT));
}

#[test]
fn adjust_strength_clamping_boundaries() {
    assert_eq!(clamp_strength_percent(0, i8::MIN), MIN_STRENGTH_PERCENT);
    assert_eq!(clamp_strength_percent(100, i8::MAX), MAX_STRENGTH_PERCENT);
    assert_eq!(clamp_strength_percent(50, 0), 50);
    assert_eq!(clamp_strength_percent(99, 5), MAX_STRENGTH_PERCENT);
    assert_eq!(clamp_strength_percent(3, -10), MIN_STRENGTH_PERCENT);

    let mut state = PodcastDenoiseBreathViewState::default();
    state.strength_percent = 12;
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::AdjustStrength(i8::MIN));
    assert_eq!(state.strength_percent, MIN_STRENGTH_PERCENT);
    assert_eq!(
        state.status_message,
        format_strength_updated(MIN_STRENGTH_PERCENT)
    );

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::AdjustStrength(i8::MAX));
    assert_eq!(state.strength_percent, MAX_STRENGTH_PERCENT);
    assert_eq!(
        state.status_message,
        format_strength_updated(MAX_STRENGTH_PERCENT)
    );

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::AdjustStrength(-25));
    assert_eq!(state.strength_percent, 75);
    assert_eq!(state.status_message, format_strength_updated(75));
}

#[test]
fn normalization_helpers_bounds_and_non_finite() {
    assert_eq!(normalize_reduction_ratio(f32::NAN, 50), 0.0);
    assert_eq!(normalize_reduction_ratio(f32::INFINITY, 100), 0.0);
    assert_eq!(normalize_reduction_ratio(f32::NEG_INFINITY, 100), 0.0);
    assert_eq!(normalize_reduction_ratio(18.0, 0), 0.0);
    assert!((normalize_reduction_ratio(MAX_REDUCTION_DB_DISPLAY, 100) - 1.0).abs() < 1e-6);
    assert!((normalize_reduction_ratio(MAX_REDUCTION_DB_DISPLAY, 50) - 0.5).abs() < 1e-6);
    assert_eq!(normalize_reduction_ratio(999.0, 100), 1.0);
    assert_eq!(normalize_reduction_ratio(-12.0, 100), 0.0);

    assert_eq!(normalize_noise_floor_ratio(f32::NAN), 0.0);
    assert_eq!(normalize_noise_floor_ratio(f32::INFINITY), 0.0);
    assert_eq!(normalize_noise_floor_ratio(f32::NEG_INFINITY), 0.0);
    assert_eq!(normalize_noise_floor_ratio(MIN_NOISE_FLOOR_DB_DISPLAY), 0.0);
    assert_eq!(normalize_noise_floor_ratio(MAX_NOISE_FLOOR_DB_DISPLAY), 1.0);
    assert_eq!(normalize_noise_floor_ratio(-200.0), 0.0);
    assert_eq!(normalize_noise_floor_ratio(10.0), 1.0);

    assert_eq!(normalize_confidence(f32::NAN), 0.0);
    assert_eq!(normalize_confidence(f32::INFINITY), 0.0);
    assert_eq!(normalize_confidence(f32::NEG_INFINITY), 0.0);
    assert_eq!(normalize_confidence(-0.5), 0.0);
    assert_eq!(normalize_confidence(0.42), 0.42);
    assert_eq!(normalize_confidence(1.5), 1.0);
}

#[test]
fn ui_copy_catalog_unique_non_empty_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let mut keys = BTreeSet::new();

    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(keys.insert(*key));
        assert!(has_simplified_chinese_char(value));
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert!(!has_traditional_only_char(value));
    }

    assert_eq!(keys.len(), UI_COPY_CATALOG.len());
}

#[test]
fn copy_formatters_produce_simplified_chinese_with_values() {
    let strength = format_strength_percent(72);
    assert!(has_simplified_chinese_char(&strength));
    assert!(strength.contains("72%"));

    let batch = format_batch_trim_applied(5);
    assert!(has_simplified_chinese_char(&batch));
    assert!(batch.contains('5'));

    let exempt_on = format_marker_exempt_changed(42, true);
    let exempt_off = format_marker_exempt_changed(42, false);
    assert!(has_simplified_chinese_char(&exempt_on));
    assert!(has_simplified_chinese_char(&exempt_off));
    assert_ne!(exempt_on, exempt_off);
    assert!(exempt_on.contains("#42"));
    assert!(exempt_off.contains("#42"));

    let updated = format_strength_updated(88);
    assert!(has_simplified_chinese_char(&updated));
    assert!(updated.contains("88%"));

    let badge = format_marker_count_badge(4, 16);
    assert!(has_simplified_chinese_char(&badge));
    assert!(badge.contains('4') && badge.contains("16"));
}

#[test]
fn rendered_texts_reflect_empty_and_populated_states() {
    let empty = PodcastDenoiseBreathViewState::default();
    let empty_cmds = build_denoise_breath_view_primitives(&empty, DawThemeId::Dark, 1280.0, 820.0);
    let empty_texts = collect_texts(&empty_cmds);
    assert!(empty_texts.contains(&COPY_SPEAKER_UNSELECTED));
    assert!(empty_texts.contains(&COPY_SPECTRUM_EMPTY));
    assert!(empty_texts.contains(&COPY_EMPTY_MARKERS_TITLE));
    assert!(empty_texts.contains(&COPY_PANEL_SPECTRUM_TITLE));
    assert!(empty_texts.contains(&COPY_PANEL_MARKERS_TITLE));
    assert!(empty_texts.contains(&COPY_BTN_CAPTURE_NOISE));
    assert!(empty_texts.contains(&COPY_BTN_APPLY_BATCH_TRIM));

    let full = make_full_load_state();
    let full_cmds = build_denoise_breath_view_primitives(&full, DawThemeId::Dark, 1280.0, 820.0);
    let full_texts = collect_texts(&full_cmds);
    assert!(!full_texts.contains(&COPY_SPEAKER_UNSELECTED));
    assert!(!full_texts.contains(&COPY_SPECTRUM_EMPTY));
    assert!(!full_texts.contains(&COPY_EMPTY_MARKERS_TITLE));
    assert!(full_texts.contains(&COPY_BTN_FILTER_EXEMPT_OFF));
}
