use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::podcast_denoise_breath_ui::copy::UI_COPY_CATALOG;
use crate::views::podcast_denoise_breath_ui::render::{
    MAX_PRIMITIVES_DENOISE_BREATH_UI, build_denoise_breath_view_primitives,
};
use crate::views::podcast_denoise_breath_ui::state::{
    BreathMarkerDisplay, DenoiseBandDisplay, DenoiseBreathAction, MAX_BAND_DISPLAY_COUNT,
    MAX_MARKER_DISPLAY_COUNT, MAX_STRENGTH_PERCENT, MIN_STRENGTH_PERCENT,
    PodcastDenoiseBreathViewState, normalize_confidence, normalize_noise_floor_ratio,
    normalize_reduction_ratio, reduce_denoise_breath_action,
};
use crate::views::studio_theme::ssot::DawThemeId;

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
        status_message: "就绪".to_string(),
    }
}

fn color_is_token_only(color: Draw2dColor) -> bool {
    matches!(color, Draw2dColor::Token(_))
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

fn has_simplified_chinese(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn full_load_respects_primitive_budget() {
    let state = make_full_load_state();
    assert_eq!(state.bands.len(), 32);
    assert_eq!(state.markers.len(), 16);

    let cmds = build_denoise_breath_view_primitives(&state, DawThemeId::Dark, 1280.0, 820.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_PRIMITIVES_DENOISE_BREATH_UI);
}

#[test]
fn all_four_themes_render_with_token_colors_only() {
    let state = make_full_load_state();
    for theme in DawThemeId::ALL {
        let cmds = build_denoise_breath_view_primitives(&state, theme, 1280.0, 820.0);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= MAX_PRIMITIVES_DENOISE_BREATH_UI);
        assert!(all_commands_use_token_colors(&cmds));
    }
}

#[test]
fn themes_produce_distinct_command_lists() {
    let state = make_full_load_state();
    let dark = build_denoise_breath_view_primitives(&state, DawThemeId::Dark, 1280.0, 820.0);
    let high_contrast =
        build_denoise_breath_view_primitives(&state, DawThemeId::HighContrast, 1280.0, 820.0);
    let warm = build_denoise_breath_view_primitives(&state, DawThemeId::WarmAnalog, 1280.0, 820.0);
    assert_ne!(dark, high_contrast);
    assert_ne!(dark, warm);
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(has_simplified_chinese(value));
        assert!(
            !value
                .chars()
                .any(|ch| ch.is_ascii_alphabetic())
        );
    }
}

#[test]
fn toggle_exempt_is_reversible_and_updates_counts() {
    let mut state = make_full_load_state();
    let initial_exempt = state.exempt_marker_count();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleExempt(2));
    assert_eq!(state.exempt_marker_count(), initial_exempt + 1);
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleExempt(2));
    assert_eq!(state.exempt_marker_count(), initial_exempt);
}

#[test]
fn toggle_exempt_missing_marker_keeps_state_unchanged() {
    let mut state = make_full_load_state();
    let before = state.markers.clone();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleExempt(9999));
    assert_eq!(state.markers, before);
}

#[test]
fn apply_batch_trim_preserves_only_exempt_markers() {
    let mut state = make_full_load_state();
    let expected_exempt = state.exempt_marker_count();
    assert!(state.pending_trim_count() > 0);
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ApplyBatchTrim);
    assert_eq!(state.markers.len(), expected_exempt);
    assert_eq!(state.pending_trim_count(), 0);
    assert!(state.markers.iter().all(|marker| marker.exempt));

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ApplyBatchTrim);
    assert_eq!(state.markers.len(), expected_exempt);
}

#[test]
fn adjust_strength_clamps_to_zero_and_hundred() {
    let mut state = PodcastDenoiseBreathViewState::default();
    state.strength_percent = 10;
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::AdjustStrength(-50));
    assert_eq!(state.strength_percent, MIN_STRENGTH_PERCENT);

    state.strength_percent = 95;
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::AdjustStrength(25));
    assert_eq!(state.strength_percent, MAX_STRENGTH_PERCENT);

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::AdjustStrength(-15));
    assert_eq!(state.strength_percent, 85);
}

#[test]
fn capture_noise_print_requires_selected_speaker() {
    let mut state = PodcastDenoiseBreathViewState::default();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::CaptureNoisePrint);
    assert!(state.bands.is_empty());

    state.selected_speaker_id = "嘉宾乙".to_string();
    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::CaptureNoisePrint);
    assert!(!state.bands.is_empty());
}

#[test]
fn toggle_filter_exempt_only_changes_visible_count_and_render() {
    let mut state = make_full_load_state();
    let all_count = state.visible_marker_count();
    let all_cmds = build_denoise_breath_view_primitives(&state, DawThemeId::Light, 1280.0, 820.0);

    reduce_denoise_breath_action(&mut state, DenoiseBreathAction::ToggleFilterExemptOnly);
    assert!(state.show_exempt_only);
    assert_eq!(state.visible_marker_count(), state.exempt_marker_count());
    assert!(state.visible_marker_count() < all_count);

    let filtered_cmds =
        build_denoise_breath_view_primitives(&state, DawThemeId::Light, 1280.0, 820.0);
    assert!(filtered_cmds.len() < all_cmds.len());
}

#[test]
fn empty_state_and_degenerate_viewport_render_safely() {
    let state = PodcastDenoiseBreathViewState::default();
    let cmds = build_denoise_breath_view_primitives(&state, DawThemeId::Dark, f32::NAN, -10.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_PRIMITIVES_DENOISE_BREATH_UI);
    assert!(all_commands_use_token_colors(&cmds));
}

#[test]
fn normalization_helpers_sanitize_non_finite_values() {
    assert_eq!(normalize_reduction_ratio(f32::NAN, 50), 0.0);
    assert_eq!(normalize_reduction_ratio(f32::INFINITY, 100), 0.0);
    assert_eq!(normalize_noise_floor_ratio(f32::NEG_INFINITY), 0.0);
    assert_eq!(normalize_confidence(f32::NAN), 0.0);
    assert_eq!(normalize_confidence(1.8), 1.0);
    assert_eq!(normalize_confidence(-0.3), 0.0);
}
