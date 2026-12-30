#[allow(dead_code)]
#[path = "."]
mod views {
    #[path = "../src/views/studio_theme"]
    pub mod studio_theme {
        pub mod copy;
        pub mod palette;
        pub mod preset;
        pub mod ssot;

        pub use ssot::{DawThemeId, StudioThemeTokens};
    }

    #[path = "../src/views/podcast_loudness_delivery_hud_ui/mod.rs"]
    pub mod podcast_loudness_delivery_hud_ui;
}

use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use views::podcast_loudness_delivery_hud_ui::copy::{
    COPY_EMPTY_TITLE, COPY_FOOTER_TRUNCATED, COPY_PRESET_DEFAULT, COPY_THEME_DARK,
    COPY_THEME_HIGH_CONTRAST, COPY_THEME_LIGHT, COPY_THEME_WARM_ANALOG, UI_COPY_CATALOG,
    format_dbtp, format_delta_lu, format_lufs, format_peak_pair, format_preset_badge,
    format_signed_db, format_track_count_badge, lamp_label, theme_label,
};
use views::podcast_loudness_delivery_hud_ui::render::build_loudness_hud_primitives;
use views::podcast_loudness_delivery_hud_ui::state::{
    DeliveryQcLamp, LUFS_PASS_TOLERANCE_LU, LUFS_WARNING_TOLERANCE_LU,
    MAX_PRIMITIVES_LOUDNESS_HUD_UI, MAX_VISIBLE_TRACK_ROWS, PodcastLoudnessHudState,
    TRUE_PEAK_PASS_MARGIN_DB, TrackLoudnessMeterRow, count_track_lamps, evaluate_overall_lamp,
};
use views::studio_theme::{DawThemeId, StudioThemeTokens};

fn make_sample_tracks(count: usize) -> Vec<TrackLoudnessMeterRow> {
    let mut rows = Vec::with_capacity(count);
    for idx in 0..count {
        let lamp = match idx % 3 {
            0 => DeliveryQcLamp::Pass,
            1 => DeliveryQcLamp::Warning,
            _ => DeliveryQcLamp::Fail,
        };
        let gain_offset_db = if idx % 2 == 0 {
            1.2 + idx as f32 * 0.25
        } else {
            -1.4 - idx as f32 * 0.2
        };
        rows.push(TrackLoudnessMeterRow {
            track_id: format!("track_{idx}"),
            display_name: format!("播客轨道 {}", idx + 1),
            measured_lufs: -18.5 + idx as f32 * 0.35,
            gain_offset_db,
            true_peak_dbtp: -2.4 + idx as f32 * 0.08,
            lamp,
        });
    }
    rows
}

fn make_state(
    program_lufs: f32,
    target_lufs: f32,
    program_true_peak_dbtp: f32,
    max_true_peak_dbtp: f32,
    track_count: usize,
) -> PodcastLoudnessHudState {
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

fn assert_all_commands_use_tokens(cmds: &[Draw2dCommand]) {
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

fn contains_text(cmds: &[Draw2dCommand], needle: &str) -> bool {
    cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(needle),
        _ => false,
    })
}

fn has_strong_outer_border(cmds: &[Draw2dCommand]) -> bool {
    cmds.iter().any(|cmd| {
        matches!(
            cmd,
            Draw2dCommand::RoundedRect {
                stroke: Draw2dColor::Token(Token::OUTLINE_STRONG),
                stroke_width,
                ..
            } if *stroke_width >= 2.0
        )
    })
}

fn has_rounded_rect_stroke(cmds: &[Draw2dCommand], token: Token) -> bool {
    cmds.iter().any(|cmd| {
        matches!(
            cmd,
            Draw2dCommand::RoundedRect {
                stroke: Draw2dColor::Token(actual),
                ..
            } if *actual == token
        )
    })
}

fn has_transparent_token_stroke(cmds: &[Draw2dCommand]) -> bool {
    cmds.iter().any(|cmd| {
        matches!(
            cmd,
            Draw2dCommand::Rect {
                stroke: Draw2dColor::Token(Token::NONE),
                ..
            } | Draw2dCommand::Circle {
                stroke: Draw2dColor::Token(Token::NONE),
                ..
            } | Draw2dCommand::RoundedRect {
                stroke: Draw2dColor::Token(Token::NONE),
                ..
            }
        )
    })
}

#[test]
fn primitive_budget_constant_is_950() {
    assert_eq!(MAX_PRIMITIVES_LOUDNESS_HUD_UI, 950);
}

#[test]
fn primitive_budget_holds_across_empty_normal_full_and_overflow_loads() {
    let cases = [0usize, 1, 6, MAX_VISIBLE_TRACK_ROWS, 32, 64];
    for track_count in cases {
        let state = make_state(-16.1, -16.0, -1.5, -1.0, track_count);
        for theme in DawThemeId::ALL {
            let cmds = build_loudness_hud_primitives(&state, theme, 1280.0, 820.0);
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
            assert_all_commands_use_tokens(&cmds);
        }
    }
}

#[test]
fn empty_state_shows_empty_placeholder_within_budget() {
    let state = PodcastLoudnessHudState::default();
    let cmds = build_loudness_hud_primitives(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
    assert!(contains_text(&cmds, COPY_EMPTY_TITLE));
    assert_all_commands_use_tokens(&cmds);
}

#[test]
fn overflow_tracks_emit_truncation_notice() {
    let state = make_state(-16.0, -16.0, -1.5, -1.0, MAX_VISIBLE_TRACK_ROWS + 5);
    let cmds = build_loudness_hud_primitives(&state, DawThemeId::Light, 1280.0, 820.0);
    assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
    assert!(contains_text(&cmds, COPY_FOOTER_TRUNCATED));
}

#[test]
fn invalid_and_tiny_viewports_are_sanitized_within_budget() {
    let state = make_state(-16.0, -16.0, -1.5, -1.0, 8);
    let viewports = [
        (f32::NAN, 720.0),
        (1280.0, f32::INFINITY),
        (-300.0, -200.0),
        (120.0, 120.0),
    ];
    for (width, height) in viewports {
        let cmds = build_loudness_hud_primitives(&state, DawThemeId::Dark, width, height);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
        assert_all_commands_use_tokens(&cmds);
    }
}

#[test]
fn all_four_themes_have_distinct_tokens_labels_and_accent_or_border_rules() {
    let state = make_state(-16.0, -16.0, -1.5, -1.0, 6);
    assert_eq!(DawThemeId::ALL.len(), 4);

    let theme_cases = [
        (DawThemeId::Dark, COPY_THEME_DARK),
        (DawThemeId::Light, COPY_THEME_LIGHT),
        (DawThemeId::WarmAnalog, COPY_THEME_WARM_ANALOG),
        (DawThemeId::HighContrast, COPY_THEME_HIGH_CONTRAST),
    ];

    for (theme, target_label) in theme_cases {
        let tokens = StudioThemeTokens::for_theme(theme);
        assert_eq!(tokens.id, theme);
        assert_eq!(theme_label(theme), target_label);

        let cmds = build_loudness_hud_primitives(&state, theme, 1280.0, 720.0);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= MAX_PRIMITIVES_LOUDNESS_HUD_UI);
        assert_all_commands_use_tokens(&cmds);
        assert!(has_transparent_token_stroke(&cmds));
        assert!(contains_text(&cmds, target_label));

        if theme == DawThemeId::HighContrast {
            assert!(has_strong_outer_border(&cmds));
        } else {
            assert!(!has_strong_outer_border(&cmds));
        }

        if theme == DawThemeId::WarmAnalog {
            assert!(has_rounded_rect_stroke(&cmds, Token::PRIMARY));
        } else {
            assert!(has_rounded_rect_stroke(&cmds, Token::ACCENT));
        }
    }

    let dark_cmds = build_loudness_hud_primitives(&state, DawThemeId::Dark, 1280.0, 720.0);
    let light_cmds = build_loudness_hud_primitives(&state, DawThemeId::Light, 1280.0, 720.0);
    let warm_cmds = build_loudness_hud_primitives(&state, DawThemeId::WarmAnalog, 1280.0, 720.0);
    let hc_cmds = build_loudness_hud_primitives(&state, DawThemeId::HighContrast, 1280.0, 720.0);

    assert_ne!(dark_cmds, light_cmds);
    assert_ne!(dark_cmds, warm_cmds);
    assert_ne!(dark_cmds, hc_cmds);
    assert_ne!(light_cmds, warm_cmds);
    assert_ne!(light_cmds, hc_cmds);
    assert_ne!(warm_cmds, hc_cmds);
}

#[test]
fn evaluate_overall_lamp_thresholds_cover_pass_warning_and_fail() {
    assert_eq!(LUFS_PASS_TOLERANCE_LU, 1.0);
    assert_eq!(LUFS_WARNING_TOLERANCE_LU, 2.0);
    assert_eq!(TRUE_PEAK_PASS_MARGIN_DB, 0.3);

    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Pass
    );
    assert_eq!(
        evaluate_overall_lamp(-15.0, -16.0, -1.35, -1.0),
        DeliveryQcLamp::Pass
    );
    assert_eq!(
        evaluate_overall_lamp(-17.0, -16.0, -1.35, -1.0),
        DeliveryQcLamp::Pass
    );

    assert_eq!(
        evaluate_overall_lamp(-14.5, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Warning
    );
    assert_eq!(
        evaluate_overall_lamp(-18.0, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Warning
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, -1.25, -1.0),
        DeliveryQcLamp::Warning
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, -1.0, -1.0),
        DeliveryQcLamp::Warning
    );

    assert_eq!(
        evaluate_overall_lamp(-13.9, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(-18.2, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, -0.95, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(f32::NAN, -16.0, -1.5, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, f32::NEG_INFINITY, -1.5, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, f32::INFINITY, -1.0),
        DeliveryQcLamp::Fail
    );
    assert_eq!(
        evaluate_overall_lamp(-16.0, -16.0, -1.5, f32::NAN),
        DeliveryQcLamp::Fail
    );
}

#[test]
fn rendered_hud_displays_evaluated_overall_lamp_label() {
    let pass_state = make_state(-16.0, -16.0, -1.5, -1.0, 2);
    let warn_state = make_state(-14.5, -16.0, -1.5, -1.0, 2);
    let fail_state = make_state(-13.0, -16.0, -0.5, -1.0, 2);

    let pass_cmds = build_loudness_hud_primitives(&pass_state, DawThemeId::Dark, 1280.0, 720.0);
    let warn_cmds = build_loudness_hud_primitives(&warn_state, DawThemeId::Dark, 1280.0, 720.0);
    let fail_cmds = build_loudness_hud_primitives(&fail_state, DawThemeId::Dark, 1280.0, 720.0);

    assert!(contains_text(&pass_cmds, lamp_label(DeliveryQcLamp::Pass)));
    assert!(contains_text(
        &warn_cmds,
        lamp_label(DeliveryQcLamp::Warning)
    ));
    assert!(contains_text(&fail_cmds, lamp_label(DeliveryQcLamp::Fail)));
}

#[test]
fn ui_copy_catalog_keys_are_unique_and_values_are_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for (idx, (key, value)) in UI_COPY_CATALOG.iter().enumerate() {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
        for (other_key, _) in &UI_COPY_CATALOG[idx + 1..] {
            assert_ne!(key, other_key);
        }
    }
}

#[test]
fn copy_formatters_and_lamp_counters_handle_edge_cases() {
    assert_eq!(format_lufs(-16.0), "-16.0 LUFS");
    assert_eq!(format_lufs(f32::NAN), "无效");
    assert_eq!(format_dbtp(-1.2), "-1.2 dBTP");
    assert_eq!(format_dbtp(f32::INFINITY), "无效");
    assert_eq!(format_peak_pair(-1.5, -1.0), "-1.5 / -1.0 dBTP");
    assert_eq!(format_peak_pair(f32::NAN, -1.0), "无效");
    assert_eq!(format_signed_db(0.02), "0.0 dB");
    assert_eq!(format_signed_db(-2.3), "-2.3 dB");
    assert_eq!(format_delta_lu(-16.0, -16.0), "0.0 LU");
    assert_eq!(format_delta_lu(-14.5, -16.0), "+1.5 LU");
    assert_eq!(format_preset_badge("   "), format!("交付预设：{COPY_PRESET_DEFAULT}"));
    assert!(format_track_count_badge(16, 20).contains(COPY_FOOTER_TRUNCATED));
    assert_eq!(count_track_lamps(&make_sample_tracks(9)), (3, 3, 3));
}
