use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::podcast_loudness_delivery_hud_ui::copy::{
    UI_COPY_CATALOG, format_delta_lu, format_lufs, format_peak_pair, format_signed_db,
};
use crate::views::podcast_loudness_delivery_hud_ui::render::build_loudness_hud_primitives;
use crate::views::podcast_loudness_delivery_hud_ui::state::{
    DeliveryQcLamp, MAX_PRIMITIVES_LOUDNESS_HUD_UI, MAX_VISIBLE_TRACK_ROWS,
    PodcastLoudnessHudState, TrackLoudnessMeterRow, count_track_lamps, evaluate_overall_lamp,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn make_sample_tracks(count: usize) -> Vec<TrackLoudnessMeterRow> {
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let lamp = match idx % 3 {
            0 => DeliveryQcLamp::Pass,
            1 => DeliveryQcLamp::Warning,
            _ => DeliveryQcLamp::Fail,
        };
        let gain_offset_db = if idx % 2 == 0 {
            1.5 + idx as f32 * 0.25
        } else {
            -1.2 - idx as f32 * 0.2
        };
        rows.push(TrackLoudnessMeterRow {
            track_id: format!("track_{idx}"),
            display_name: format!("说话人轨道 {}", idx + 1),
            measured_lufs: -19.0 + (idx as f32 * 0.4),
            gain_offset_db,
            true_peak_dbtp: -2.5 + (idx as f32 * 0.1),
            lamp,
        });
    }
    rows
}

fn make_sample_state(track_count: usize) -> PodcastLoudnessHudState {
    let target_lufs = -16.0;
    let max_true_peak_dbtp = -1.0;
    let program_lufs = -16.1;
    let program_true_peak_dbtp = -1.5;
    PodcastLoudnessHudState {
        preset_label: "苹果播客".to_string(),
        target_lufs,
        max_true_peak_dbtp,
        program_lufs,
        program_true_peak_dbtp,
        overall_lamp: evaluate_overall_lamp(
            program_lufs,
            target_lufs,
            program_true_peak_dbtp,
            max_true_peak_dbtp,
        ),
        tracks: make_sample_tracks(track_count),
    }
}

fn assert_token_only_color(color: &Draw2dColor) {
    assert!(matches!(color, Draw2dColor::Token(_)));
}

fn assert_command_list_uses_tokens_only(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert_token_only_color(fill);
                assert_token_only_color(stroke);
            }
            Draw2dCommand::Line { color, .. } | Draw2dCommand::Polyline { color, .. } => {
                assert_token_only_color(color);
            }
            Draw2dCommand::Text { color, .. } => {
                assert_token_only_color(color);
            }
            _ => {}
        }
    }
}

#[test]
fn full_load_sixteen_tracks_respects_primitive_budget() {
    let state = make_sample_state(MAX_VISIBLE_TRACK_ROWS);
    let cmds = build_loudness_hud_primitives(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
}

#[test]
fn overflow_tracks_are_capped_and_stay_within_budget() {
    let state = make_sample_state(32);
    let cmds = build_loudness_hud_primitives(&state, DawThemeId::Dark, 1280.0, 820.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
}

#[test]
fn all_four_themes_emit_non_empty_token_only_commands() {
    let state = make_sample_state(6);
    for theme in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme);
        assert_eq!(tokens.id, theme);
        let cmds = build_loudness_hud_primitives(&state, theme, 1280.0, 720.0);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
        assert_command_list_uses_tokens_only(&cmds);
    }
}

#[test]
fn high_contrast_theme_uses_stronger_outer_border() {
    let state = make_sample_state(4);
    let dark_cmds = build_loudness_hud_primitives(&state, DawThemeId::Dark, 1280.0, 720.0);
    let hc_cmds = build_loudness_hud_primitives(&state, DawThemeId::HighContrast, 1280.0, 720.0);
    let dark_has_strong = dark_cmds.iter().any(|cmd| {
        matches!(
            cmd,
            Draw2dCommand::RoundedRect {
                stroke: Draw2dColor::Token(Token::OUTLINE_STRONG),
                stroke_width,
                ..
            } if *stroke_width >= 2.0
        )
    });
    let hc_has_strong = hc_cmds.iter().any(|cmd| {
        matches!(
            cmd,
            Draw2dCommand::RoundedRect {
                stroke: Draw2dColor::Token(Token::OUTLINE_STRONG),
                stroke_width,
                ..
            } if *stroke_width >= 2.0
        )
    });
    assert!(!dark_has_strong);
    assert!(hc_has_strong);
}

#[test]
fn transparent_strokes_use_token_none() {
    let state = make_sample_state(3);
    let cmds = build_loudness_hud_primitives(&state, DawThemeId::Light, 1280.0, 720.0);
    let has_token_none = cmds.iter().any(|cmd| {
        matches!(
            cmd,
            Draw2dCommand::Rect {
                stroke: Draw2dColor::Token(Token::NONE),
                ..
            } | Draw2dCommand::Circle {
                stroke: Draw2dColor::Token(Token::NONE),
                ..
            }
        )
    });
    assert!(has_token_none);
}

#[test]
fn evaluate_overall_lamp_returns_pass_when_within_one_lu_and_safe_margin() {
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Pass
    );
    assert_eq!(
        evaluate_overall_lamp(-15.0, -16.0, -1.31, -1.0),
        DeliveryQcLamp::Pass
    );
}

#[test]
fn evaluate_overall_lamp_returns_warning_for_moderate_error_or_tight_margin() {
    assert_eq!(
        evaluate_overall_lamp(-14.5, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Warning
    );
    assert_eq!(
        evaluate_overall_lamp(-18.0, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Warning
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, -1.1, -1.0),
        DeliveryQcLamp::Warning
    );
}

#[test]
fn evaluate_overall_lamp_returns_fail_for_excess_lufs_or_peak_or_non_finite() {
    assert_eq!(
        evaluate_overall_lamp(-13.8, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, -0.8, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(f32::NAN, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, f32::INFINITY, -1.0),
        DeliveryQcLamp::Fail
    );
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        let has_han = value.chars().any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch));
        assert!(has_han);
        let has_ascii_word = value.chars().any(|ch| ch.is_ascii_alphabetic());
        assert!(!has_ascii_word);
    }
}

#[test]
fn empty_state_renders_cleanly_within_budget() {
    let state = PodcastLoudnessHudState::default();
    let cmds = build_loudness_hud_primitives(&state, DawThemeId::WarmAnalog, 1280.0, 720.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
    assert_command_list_uses_tokens_only(&cmds);
}

#[test]
fn invalid_viewport_dimensions_are_sanitized() {
    let state = make_sample_state(4);
    let cmds = build_loudness_hud_primitives(&state, DawThemeId::Dark, f32::NAN, -10.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
    assert_command_list_uses_tokens_only(&cmds);
}

#[test]
fn formatters_and_lamp_counters_handle_normal_and_non_finite_values() {
    assert_eq!(format_lufs(-16.0), "-16.0 LUFS");
    assert_eq!(format_signed_db(0.01), "0.0 dB");
    assert_eq!(format_signed_db(2.5), "+2.5 dB");
    assert_eq!(format_delta_lu(-15.5, -16.0), "+0.5 LU");
    assert_eq!(format_peak_pair(f32::NAN, -1.0), "无效");

    let rows = make_sample_tracks(6);
    assert_eq!(count_track_lamps(&rows), (2, 2, 2));
}
