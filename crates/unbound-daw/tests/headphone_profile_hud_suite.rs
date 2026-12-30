use std::collections::BTreeSet;

use unbound_daw::views::headphone_profile_hud_ui::copy::{
    COPY_AB_SLOT_A, COPY_AB_SLOT_B, COPY_ACTION_RESET, COPY_BANDS_SECTION, COPY_BYPASS_ACTIVE,
    COPY_BYPASS_INACTIVE, COPY_CURVE_SECTION, COPY_EMPTY_BANDS, COPY_HEADROOM_LABEL,
    COPY_PANEL_SUBTITLE, COPY_PANEL_TITLE, COPY_PREAMP_LABEL, COPY_PROFILE_LABEL,
    COPY_TARGET_LABEL, UI_COPY_CATALOG, ab_slot_label, bypass_status_label, filter_kind_label,
    format_band_count, format_freq_hz, format_gain_db, format_headroom_db, format_preamp_db,
    format_q_factor, headroom_status_label, target_curve_label,
};
use unbound_daw::views::headphone_profile_hud_ui::layout::HeadphoneHudLayout;
use unbound_daw::views::headphone_profile_hud_ui::{
    CURVE_SAMPLE_COUNT, HeadphoneFilterKind, HeadphoneHudAction, HeadphoneHudColors,
    HeadphoneProfileHudState, HeadphoneProfileHudView, HeadphoneProfileOption,
    HeadphoneTargetCurveKind, HeadroomSeverity, MAX_HEADPHONE_EQ_BANDS,
    MAX_HEADPHONE_HUD_PRIMITIVES, apply_headphone_hud_action, build_headphone_profile_hud_commands,
};
use unbound_daw::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

const FORBIDDEN_DEV_TOKENS: &[&str] = &[
    "ADR",
    "PR #",
    "Issue",
    "RFC",
    "crates/",
    ".rs",
    "TODO",
    "FIXME",
    "ACOUSTICLAB",
    "W5",
];

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn contains_text(cmds: &[Draw2dCommand], needle: &str) -> bool {
    cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(needle),
        _ => false,
    })
}

fn rect_is_valid(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x > 0.0
        && rect.size.y > 0.0
}

fn assert_all_commands_finite(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { rect, .. } | Draw2dCommand::RoundedRect { rect, .. } => {
                assert!(rect_is_valid(*rect));
            }
            Draw2dCommand::Text { bounds, .. } => {
                assert!(rect_is_valid(*bounds));
            }
            Draw2dCommand::Line { start, end, .. } => {
                assert!(start.x.is_finite() && start.y.is_finite());
                assert!(end.x.is_finite() && end.y.is_finite());
            }
            Draw2dCommand::Polyline { points, .. } => {
                for point in points {
                    assert!(point.x.is_finite() && point.y.is_finite());
                }
            }
            Draw2dCommand::Circle { center, radius, .. } => {
                assert!(center.x.is_finite() && center.y.is_finite() && radius.is_finite());
            }
            _ => {}
        }
    }
}

fn first_root_fill(cmds: &[Draw2dCommand]) -> Option<[u8; 4]> {
    cmds.iter().find_map(|cmd| match cmd {
        Draw2dCommand::RoundedRect { fill, .. } => Some([fill.r, fill.g, fill.b, fill.a]),
        _ => None,
    })
}

fn assert_no_dev_leaks(text: &str) {
    for token in FORBIDDEN_DEV_TOKENS {
        assert!(!text.contains(token));
    }
}

#[test]
fn all_four_themes_render_distinct_palettes_within_budget() {
    let state = HeadphoneProfileHudState::default_reference();
    let rect = Rect::new(0.0, 0.0, 960.0, 620.0);
    let mut root_fills = BTreeSet::new();

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = HeadphoneProfileHudView::render_with_stats(&mut cmds, rect, theme, &state);

        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= MAX_HEADPHONE_HUD_PRIMITIVES);
        assert_eq!(stats.budget_primitives, MAX_HEADPHONE_HUD_PRIMITIVES);
        assert_eq!(stats.total_primitives, cmds.len());
        assert_eq!(
            stats.total_primitives,
            1 + stats.header_primitives
                + stats.curve_primitives
                + stats.meter_primitives
                + stats.band_table_primitives
                + stats.footer_primitives
        );
        assert_all_commands_finite(&cmds);

        let fill = first_root_fill(&cmds);
        assert!(fill.is_some());
        if let Some(rgba) = fill {
            root_fills.insert(rgba);
        }
    }

    assert_eq!(root_fills.len(), DawThemeId::ALL.len());
}

#[test]
fn theme_bridge_colors_match_tokens_and_action_switches_theme() {
    let mut seen_canvas = BTreeSet::new();
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let from_id = HeadphoneHudColors::for_theme(theme_id);
        let from_tokens = HeadphoneHudColors::from_tokens(tokens);
        assert_eq!(from_id, from_tokens);
        assert_eq!(from_id.theme_id, theme_id);
        assert_eq!(from_id.canvas_bg, tokens.surface.canvas);
        assert_eq!(from_id.text_primary, tokens.text.primary);
        assert_eq!(from_id.accent_primary, tokens.accent.primary);
        seen_canvas.insert(from_id.canvas_bg.to_rgba_array());
    }
    assert_eq!(seen_canvas.len(), DawThemeId::ALL.len());

    let mut state = HeadphoneProfileHudState::default_reference();
    assert_eq!(state.theme_id, DawThemeId::Dark);
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetTheme(DawThemeId::Dark),
    ));
    for next_theme in [
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
        DawThemeId::Dark,
    ] {
        assert!(apply_headphone_hud_action(
            &mut state,
            HeadphoneHudAction::SetTheme(next_theme),
        ));
        assert_eq!(state.theme_id, next_theme);
        assert!(!apply_headphone_hud_action(
            &mut state,
            HeadphoneHudAction::SetTheme(next_theme),
        ));
    }
}

#[test]
fn full_load_twelve_bands_stay_under_budget_across_all_themes() {
    let state = HeadphoneProfileHudState::full_load_fixture();
    assert_eq!(state.bands.len(), MAX_HEADPHONE_EQ_BANDS);
    assert_eq!(state.enabled_band_count(), MAX_HEADPHONE_EQ_BANDS - 1);

    let rect = Rect::new(0.0, 0.0, 1280.0, 760.0);
    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = HeadphoneProfileHudView::render_with_stats(&mut cmds, rect, theme, &state);
        assert!(stats.total_primitives <= MAX_HEADPHONE_HUD_PRIMITIVES);
        assert!(stats.band_table_primitives >= MAX_HEADPHONE_EQ_BANDS * 5);
        assert_all_commands_finite(&cmds);
    }
}

#[test]
fn profile_switching_updates_hud_text_and_rejects_invalid_indices() {
    let mut state = HeadphoneProfileHudState::default_reference();
    let initial_name = state.active_profile_name().to_owned();
    let before =
        build_headphone_profile_hud_commands(&state, Vec2::new(960.0, 620.0), state.theme_id);
    assert!(contains_text(&before, COPY_PROFILE_LABEL));
    assert!(contains_text(&before, &initial_name));
    assert!(contains_text(&before, COPY_PANEL_TITLE));
    assert!(contains_text(&before, COPY_PANEL_SUBTITLE));

    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectProfile(0),
    ));
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectProfile(99),
    ));
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectProfile(usize::MAX),
    ));
    assert_eq!(state.active_profile_index, 0);

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectProfile(1),
    ));
    assert_eq!(state.active_profile_index, 1);
    let updated_name = state.active_profile_name().to_owned();
    assert_ne!(initial_name, updated_name);

    let after =
        build_headphone_profile_hud_commands(&state, Vec2::new(960.0, 620.0), state.theme_id);
    assert!(contains_text(&after, &updated_name));

    let empty_profiles = HeadphoneProfileHudState {
        profiles: Vec::<HeadphoneProfileOption>::new(),
        active_profile_index: 3,
        ..HeadphoneProfileHudState::default_reference()
    };
    assert!(contains_cjk(empty_profiles.active_profile_name()));
    let fallback_cmds = build_headphone_profile_hud_commands(
        &empty_profiles,
        Vec2::new(960.0, 620.0),
        DawThemeId::Light,
    );
    assert!(contains_text(
        &fallback_cmds,
        empty_profiles.active_profile_name(),
    ));
}

#[test]
fn ab_slot_bypass_and_target_curve_update_hud_and_response() {
    let mut state = HeadphoneProfileHudState::default_reference();
    let base_curve = state.sample_response_curve();
    assert_eq!(base_curve.len(), CURVE_SAMPLE_COUNT);

    let before =
        build_headphone_profile_hud_commands(&state, Vec2::new(960.0, 620.0), DawThemeId::Dark);
    assert!(contains_text(&before, COPY_AB_SLOT_A));
    assert!(contains_text(&before, COPY_BYPASS_INACTIVE));
    assert!(contains_text(&before, COPY_CURVE_SECTION));
    assert!(contains_text(&before, COPY_TARGET_LABEL));
    assert!(contains_text(&before, COPY_ACTION_RESET));
    assert!(contains_text(
        &before,
        target_curve_label(HeadphoneTargetCurveKind::HarmanOverEar),
    ));

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ToggleAbSlot,
    ));
    let slot_b_curve = state.sample_response_curve();
    let has_diff = base_curve
        .iter()
        .zip(slot_b_curve.iter())
        .any(|((_, a), (_, b))| (a - b).abs() > 1.0e-3);
    assert!(has_diff);

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ToggleBypass,
    ));
    let bypassed_curve = state.sample_response_curve();
    assert!(bypassed_curve.iter().all(|(freq, db)| {
        freq.is_finite() && db.is_finite() && db.abs() < 1.0e-5
    }));
    assert!((state.recompute_safe_preamp_db() - 0.0).abs() < 1.0e-5);

    let after =
        build_headphone_profile_hud_commands(&state, Vec2::new(960.0, 620.0), DawThemeId::Dark);
    assert!(contains_text(&after, COPY_AB_SLOT_B));
    assert!(contains_text(&after, COPY_BYPASS_ACTIVE));

    let expected_cycle = [
        HeadphoneTargetCurveKind::DiffuseField,
        HeadphoneTargetCurveKind::StudioFlat,
        HeadphoneTargetCurveKind::Custom,
        HeadphoneTargetCurveKind::HarmanOverEar,
    ];
    for expected in expected_cycle {
        assert!(apply_headphone_hud_action(
            &mut state,
            HeadphoneHudAction::CycleTargetCurve,
        ));
        assert_eq!(state.target_curve, expected);
        let target_pts = state.sample_target_curve();
        assert_eq!(target_pts.len(), CURVE_SAMPLE_COUNT);
        assert!(target_pts.iter().all(|(f, db)| f.is_finite() && db.is_finite()));
        let cmds =
            build_headphone_profile_hud_commands(&state, Vec2::new(960.0, 620.0), state.theme_id);
        assert!(contains_text(&cmds, target_curve_label(expected)));
    }
}

#[test]
fn band_selection_toggle_and_gain_clamp_recompute_preamp() {
    let mut state = HeadphoneProfileHudState::default_reference();
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectBand(0),
    ));
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectBand(2),
    ));
    assert_eq!(state.selected_band, 2);
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectBand(99),
    ));

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 0,
            gain_db: 7.5,
        },
    ));
    assert!((state.preamp_db - (-7.5)).abs() < 1.0e-3);

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 0,
            gain_db: 40.0,
        },
    ));
    assert!((state.bands[0].gain_db - 9.0).abs() < 1.0e-3);

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 1,
            gain_db: -40.0,
        },
    ));
    assert!((state.bands[1].gain_db - (-18.0)).abs() < 1.0e-3);

    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 0,
            gain_db: f32::NAN,
        },
    ));
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 0,
            gain_db: f32::INFINITY,
        },
    ));
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 99,
            gain_db: 1.0,
        },
    ));

    let before_count = state.enabled_band_count();
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ToggleBandEnabled(0),
    ));
    assert!(!state.bands[0].enabled);
    assert_eq!(state.enabled_band_count(), before_count - 1);
    let cmds =
        build_headphone_profile_hud_commands(&state, Vec2::new(960.0, 620.0), DawThemeId::Dark);
    assert!(contains_text(&cmds, COPY_PREAMP_LABEL));
    assert!(contains_text(&cmds, COPY_BANDS_SECTION));
    assert!(contains_text(
        &cmds,
        &format_band_count(state.enabled_band_count(), state.bands.len()),
    ));
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ToggleBandEnabled(99),
    ));
}

#[test]
fn headroom_severity_thresholds_render_matching_labels() {
    let cases = [
        (3.0_f32, HeadroomSeverity::Safe),
        (1.0_f32, HeadroomSeverity::Warning),
        (0.1_f32, HeadroomSeverity::Critical),
        (-1.0_f32, HeadroomSeverity::Critical),
        (f32::NAN, HeadroomSeverity::Critical),
        (f32::NEG_INFINITY, HeadroomSeverity::Critical),
    ];

    for (headroom_db, expected) in cases {
        let mut state = HeadphoneProfileHudState::default_reference();
        state.headroom_db = headroom_db;
        assert_eq!(state.headroom_severity(), expected);
        let cmds =
            build_headphone_profile_hud_commands(&state, Vec2::new(960.0, 620.0), DawThemeId::Dark);
        assert!(contains_text(&cmds, COPY_HEADROOM_LABEL));
        assert!(contains_text(&cmds, headroom_status_label(expected)));
        assert_all_commands_finite(&cmds);
    }
}

#[test]
fn reset_action_preserves_theme_and_restores_defaults() {
    let mut state = HeadphoneProfileHudState::full_load_fixture();
    state.theme_id = DawThemeId::HighContrast;
    state.bypass = true;
    state.ab_slot_b = true;
    state.active_profile_index = 2;

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ResetProfile,
    ));
    assert_eq!(state.theme_id, DawThemeId::HighContrast);
    assert!(!state.bypass);
    assert!(!state.ab_slot_b);
    assert_eq!(state.active_profile_index, 0);
    assert_eq!(state.bands.len(), 4);
}

#[test]
fn empty_bands_fixture_renders_fallback_and_valid_commands() {
    let state = HeadphoneProfileHudState::empty_bands_fixture();
    assert_eq!(state.enabled_band_count(), 0);
    assert!((state.recompute_safe_preamp_db() - 0.0).abs() < 1.0e-5);
    let cmds =
        build_headphone_profile_hud_commands(&state, Vec2::new(720.0, 520.0), DawThemeId::Light);
    assert!(contains_text(&cmds, COPY_EMPTY_BANDS));
    assert!(cmds.len() <= MAX_HEADPHONE_HUD_PRIMITIVES);
    assert_all_commands_finite(&cmds);
}

#[test]
fn layout_bounds_and_mapping_remain_valid_across_viewports() {
    for (w, h) in [
        (0.0_f32, 0.0_f32),
        (320.0, 300.0),
        (640.0, 480.0),
        (1920.0, 1080.0),
    ] {
        let layout = HeadphoneHudLayout::compute(Rect::new(0.0, 0.0, w, h));
        for rect in [
            layout.root_rect,
            layout.header_rect,
            layout.curve_rect,
            layout.plot_rect,
            layout.meter_rect,
            layout.band_table_rect,
            layout.footer_rect,
        ] {
            assert!(rect_is_valid(rect));
            assert!(rect.origin.x >= 0.0);
            assert!(rect.origin.y >= 0.0);
        }

        let x_low = layout.freq_to_x(20.0);
        let x_mid = layout.freq_to_x(1_000.0);
        let x_high = layout.freq_to_x(20_000.0);
        assert!(x_low < x_mid && x_mid < x_high);
        assert!(layout.freq_to_x(f32::NAN).is_finite());

        let y_high = layout.db_to_y(12.0);
        let y_zero = layout.db_to_y(0.0);
        let y_low = layout.db_to_y(-18.0);
        assert!(y_high < y_zero && y_zero < y_low);
        assert!(layout.db_to_y(f32::INFINITY).is_finite());
    }
}

#[test]
fn ui_copy_catalog_is_pure_simplified_chinese_without_leaks() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert_eq!(*entry, entry.trim());
        assert!(contains_cjk(entry));
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert_no_dev_leaks(entry);
    }
}

#[test]
fn formatters_and_labels_emit_valid_chinese_without_dev_leaks() {
    let target_labels = [
        target_curve_label(HeadphoneTargetCurveKind::HarmanOverEar),
        target_curve_label(HeadphoneTargetCurveKind::DiffuseField),
        target_curve_label(HeadphoneTargetCurveKind::StudioFlat),
        target_curve_label(HeadphoneTargetCurveKind::Custom),
    ];
    let filter_labels = [
        filter_kind_label(HeadphoneFilterKind::Peak),
        filter_kind_label(HeadphoneFilterKind::LowShelf),
        filter_kind_label(HeadphoneFilterKind::HighShelf),
        filter_kind_label(HeadphoneFilterKind::LowPass),
        filter_kind_label(HeadphoneFilterKind::HighPass),
    ];
    let status_labels = [
        bypass_status_label(true),
        bypass_status_label(false),
        ab_slot_label(true),
        ab_slot_label(false),
        headroom_status_label(HeadroomSeverity::Safe),
        headroom_status_label(HeadroomSeverity::Warning),
        headroom_status_label(HeadroomSeverity::Critical),
    ];

    for label in target_labels
        .into_iter()
        .chain(filter_labels)
        .chain(status_labels)
    {
        assert!(contains_cjk(label));
        assert!(!label.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert_no_dev_leaks(label);
    }

    let formatted_samples = [
        format_freq_hz(20.0),
        format_freq_hz(1_500.0),
        format_freq_hz(f32::NAN),
        format_freq_hz(f32::INFINITY),
        format_gain_db(-6.5),
        format_gain_db(4.2),
        format_gain_db(f32::NAN),
        format_preamp_db(-4.2),
        format_preamp_db(f32::NEG_INFINITY),
        format_headroom_db(2.8),
        format_headroom_db(f32::NAN),
        format_band_count(3, 12),
    ];
    for text in formatted_samples {
        assert!(contains_cjk(&text));
        assert!(!text.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert_no_dev_leaks(&text);
    }

    for q in [0.1_f32, 0.71, 2.5, f32::NAN, f32::INFINITY] {
        let q_text = format_q_factor(q);
        assert!(!q_text.is_empty());
        assert!(!q_text.chars().any(|ch| ch.is_ascii_alphabetic()));
        assert_no_dev_leaks(&q_text);
    }
}

#[test]
fn rendered_hud_text_commands_have_no_dev_leaks_across_themes() {
    let fixtures = [
        HeadphoneProfileHudState::default_reference(),
        HeadphoneProfileHudState::full_load_fixture(),
        HeadphoneProfileHudState::empty_bands_fixture(),
    ];

    for fixture in fixtures {
        for theme_id in DawThemeId::ALL {
            let cmds =
                build_headphone_profile_hud_commands(&fixture, Vec2::new(1024.0, 680.0), theme_id);
            for cmd in cmds {
                if let Draw2dCommand::Text { text, .. } = cmd {
                    assert!(!text.trim().is_empty());
                    assert_no_dev_leaks(&text);
                }
            }
        }
    }
}
