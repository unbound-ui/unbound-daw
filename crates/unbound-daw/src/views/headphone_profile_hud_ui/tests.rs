use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

use crate::views::headphone_profile_hud_ui::copy::{
    COPY_AB_SLOT_A, COPY_AB_SLOT_B, COPY_BYPASS_ACTIVE, COPY_BYPASS_INACTIVE, COPY_EMPTY_BANDS,
    UI_COPY_CATALOG,
};
use crate::views::headphone_profile_hud_ui::layout::HeadphoneHudLayout;
use crate::views::headphone_profile_hud_ui::state::{
    CURVE_SAMPLE_COUNT, HeadphoneHudAction, HeadphoneProfileHudState, HeadphoneTargetCurveKind,
    HeadroomSeverity, MAX_HEADPHONE_EQ_BANDS, MAX_HEADPHONE_HUD_PRIMITIVES,
    apply_headphone_hud_action,
};
use crate::views::headphone_profile_hud_ui::theme_bridge::HeadphoneHudColors;
use crate::views::headphone_profile_hud_ui::{
    HeadphoneProfileHudView, build_headphone_profile_hud_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn contains_text(cmds: &[Draw2dCommand], needle: &str) -> bool {
    cmds.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text.contains(needle),
        _ => false,
    })
}

#[test]
fn all_four_themes_render_within_budget() {
    let state = HeadphoneProfileHudState::default_reference();
    let rect = Rect::new(0.0, 0.0, 960.0, 620.0);

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = HeadphoneProfileHudView::render_with_stats(&mut cmds, rect, theme, &state);
        assert!(stats.total_primitives > 0);
        assert!(stats.total_primitives <= MAX_HEADPHONE_HUD_PRIMITIVES);
        assert_eq!(stats.total_primitives, cmds.len());
    }
}

#[test]
fn full_load_twelve_bands_under_primitive_budget() {
    let state = HeadphoneProfileHudState::full_load_fixture();
    assert_eq!(state.bands.len(), MAX_HEADPHONE_EQ_BANDS);

    let rect = Rect::new(0.0, 0.0, 1280.0, 760.0);
    let theme = StudioThemeTokens::for_theme(DawThemeId::Dark);
    let mut cmds = Vec::new();
    let stats = HeadphoneProfileHudView::render_with_stats(&mut cmds, rect, theme, &state);

    assert!(stats.total_primitives <= MAX_HEADPHONE_HUD_PRIMITIVES);
    assert!(stats.band_table_primitives >= MAX_HEADPHONE_EQ_BANDS * 5);
}

#[test]
fn empty_bands_renders_fallback_text() {
    let state = HeadphoneProfileHudState::empty_bands_fixture();
    let cmds =
        build_headphone_profile_hud_commands(&state, Vec2::new(720.0, 520.0), DawThemeId::Light);
    assert!(contains_text(&cmds, COPY_EMPTY_BANDS));
    assert!(cmds.len() <= MAX_HEADPHONE_HUD_PRIMITIVES);
}

#[test]
fn layout_bounds_stay_non_negative_across_viewports() {
    for (w, h) in [(320.0_f32, 300.0_f32), (640.0, 480.0), (1920.0, 1080.0)] {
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
            assert!(rect.origin.x >= 0.0);
            assert!(rect.origin.y >= 0.0);
            assert!(rect.size.x > 0.0);
            assert!(rect.size.y > 0.0);
        }
    }
}

#[test]
fn ab_slot_and_bypass_actions_toggle_rendered_text() {
    let mut state = HeadphoneProfileHudState::default_reference();
    let before =
        build_headphone_profile_hud_commands(&state, Vec2::new(900.0, 600.0), DawThemeId::Dark);
    assert!(contains_text(&before, COPY_AB_SLOT_A));
    assert!(contains_text(&before, COPY_BYPASS_INACTIVE));

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ToggleAbSlot
    ));
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ToggleBypass
    ));

    let after =
        build_headphone_profile_hud_commands(&state, Vec2::new(900.0, 600.0), DawThemeId::Dark);
    assert!(contains_text(&after, COPY_AB_SLOT_B));
    assert!(contains_text(&after, COPY_BYPASS_ACTIVE));
}

#[test]
fn headroom_severity_thresholds_and_theme_colors() {
    let mut state = HeadphoneProfileHudState::default_reference();
    state.headroom_db = 3.0;
    assert_eq!(state.headroom_severity(), HeadroomSeverity::Safe);

    state.headroom_db = 1.0;
    assert_eq!(state.headroom_severity(), HeadroomSeverity::Warning);

    state.headroom_db = 0.1;
    assert_eq!(state.headroom_severity(), HeadroomSeverity::Critical);

    state.headroom_db = f32::NAN;
    assert_eq!(state.headroom_severity(), HeadroomSeverity::Critical);
}

#[test]
fn band_gain_and_toggle_recompute_safe_preamp() {
    let mut state = HeadphoneProfileHudState::default_reference();
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 0,
            gain_db: 7.5,
        }
    ));
    assert!((state.preamp_db - (-7.5)).abs() < 1.0e-3);

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 0,
            gain_db: 40.0,
        }
    ));
    assert!((state.bands[0].gain_db - 9.0).abs() < 1.0e-3);

    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SetBandGainDb {
            index: 0,
            gain_db: f32::INFINITY,
        }
    ));

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ToggleBandEnabled(0)
    ));
    assert!(!state.bands[0].enabled);
}

#[test]
fn profile_selection_and_target_curve_cycle() {
    let mut state = HeadphoneProfileHudState::default_reference();
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectProfile(1)
    ));
    assert_eq!(state.active_profile_index, 1);
    assert!(!apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::SelectProfile(99)
    ));

    assert_eq!(state.target_curve, HeadphoneTargetCurveKind::HarmanOverEar);
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::CycleTargetCurve
    ));
    assert_eq!(state.target_curve, HeadphoneTargetCurveKind::DiffuseField);
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::CycleTargetCurve
    ));
    assert_eq!(state.target_curve, HeadphoneTargetCurveKind::StudioFlat);
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::CycleTargetCurve
    ));
    assert_eq!(state.target_curve, HeadphoneTargetCurveKind::Custom);
    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::CycleTargetCurve
    ));
    assert_eq!(state.target_curve, HeadphoneTargetCurveKind::HarmanOverEar);
}

#[test]
fn response_curve_is_finite_and_flat_when_bypassed() {
    let mut state = HeadphoneProfileHudState::full_load_fixture();
    let active_curve = state.sample_response_curve();
    assert_eq!(active_curve.len(), CURVE_SAMPLE_COUNT);
    assert!(
        active_curve
            .iter()
            .all(|(f, db)| f.is_finite() && db.is_finite())
    );

    state.bypass = true;
    let bypassed_curve = state.sample_response_curve();
    assert!(bypassed_curve.iter().all(|(_, db)| db.abs() < 1.0e-5));
}

#[test]
fn copy_catalog_is_pure_simplified_chinese_without_dev_leaks() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden = ["ADR", "PR", "Issue", "RFC", "crates/", ".rs", "TODO"];
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|c| !c.is_ascii()));
        assert!(!entry.chars().any(|c| c.is_ascii_alphabetic()));
        for token in forbidden {
            assert!(!entry.contains(token));
        }
    }
}

#[test]
fn theme_bridge_produces_distinct_palettes() {
    let dark = HeadphoneHudColors::for_theme(DawThemeId::Dark);
    let light = HeadphoneHudColors::for_theme(DawThemeId::Light);
    let warm = HeadphoneHudColors::for_theme(DawThemeId::WarmAnalog);
    let hc = HeadphoneHudColors::for_theme(DawThemeId::HighContrast);

    assert_ne!(dark.canvas_bg, light.canvas_bg);
    assert_ne!(dark.canvas_bg, warm.canvas_bg);
    assert_ne!(dark.canvas_bg, hc.canvas_bg);
    assert_ne!(light.canvas_bg, hc.canvas_bg);
}

#[test]
fn reset_action_preserves_theme_and_restores_defaults() {
    let mut state = HeadphoneProfileHudState::full_load_fixture();
    state.theme_id = DawThemeId::WarmAnalog;
    state.bypass = true;

    assert!(apply_headphone_hud_action(
        &mut state,
        HeadphoneHudAction::ResetProfile
    ));
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
    assert!(!state.bypass);
    assert_eq!(state.bands.len(), 4);
}
