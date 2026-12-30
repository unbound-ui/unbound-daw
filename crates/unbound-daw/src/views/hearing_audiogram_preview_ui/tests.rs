use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::hearing_audiogram_preview_ui::copy::UI_COPY_CATALOG;
use crate::views::hearing_audiogram_preview_ui::render::{
    MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES, render_hearing_audiogram_preview,
};
use crate::views::hearing_audiogram_preview_ui::state::{
    AUDIOGRAM_UI_BANDS, AudiogramPreviewModeTab, HearingAudiogramPreviewState,
    HearingPreviewAction, IntelligibilityLamp, evaluate_intelligibility_lamp,
    reduce_hearing_preview_action,
};
use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

fn assert_zero_rgba(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(!matches!(fill, Draw2dColor::Rgba(_)));
                assert!(!matches!(stroke, Draw2dColor::Rgba(_)));
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Text { color, .. }
            | Draw2dCommand::Glyph { color, .. } => {
                assert!(!matches!(color, Draw2dColor::Rgba(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn test_render_within_primitive_budget_full_load() {
    let state = HearingAudiogramPreviewState::default();
    let (cmds, report) = render_hearing_audiogram_preview(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), report.primitive_count);
    assert!(report.within_budget);
    assert!(report.primitive_count <= MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES);
    assert!(report.primitive_count <= 1000);
    assert!(1150 + report.primitive_count <= 2400);
}

#[test]
fn test_render_all_four_themes_zero_rgba() {
    let state = HearingAudiogramPreviewState::default();
    let mut saw_transparent_none = false;
    for theme_id in DawThemeId::ALL {
        let (cmds, report) = render_hearing_audiogram_preview(&state, theme_id, 1280.0, 720.0);
        assert!(report.within_budget);
        assert_zero_rgba(&cmds);
        for cmd in &cmds {
            if let Draw2dCommand::RoundedRect { stroke, .. } = cmd
                && *stroke == Draw2dColor::Token(Token::NONE)
            {
                saw_transparent_none = true;
            }
        }
    }
    assert!(saw_transparent_none);
}

#[test]
fn test_evaluate_intelligibility_lamp_boundaries() {
    assert_eq!(
        evaluate_intelligibility_lamp(12.0, 12.0, 0.60, 0.60),
        IntelligibilityLamp::Pass
    );
    assert_eq!(
        evaluate_intelligibility_lamp(18.0, 12.0, 0.85, 0.60),
        IntelligibilityLamp::Pass
    );
    assert_eq!(
        evaluate_intelligibility_lamp(9.0, 12.0, 0.50, 0.60),
        IntelligibilityLamp::Warning
    );
    assert_eq!(
        evaluate_intelligibility_lamp(11.5, 12.0, 0.65, 0.60),
        IntelligibilityLamp::Warning
    );
    assert_eq!(
        evaluate_intelligibility_lamp(8.9, 12.0, 0.55, 0.60),
        IntelligibilityLamp::Fail
    );
    assert_eq!(
        evaluate_intelligibility_lamp(14.0, 12.0, 0.49, 0.60),
        IntelligibilityLamp::Fail
    );
    assert_eq!(
        evaluate_intelligibility_lamp(f32::NAN, 12.0, 0.75, 0.60),
        IntelligibilityLamp::Fail
    );
    assert_eq!(
        evaluate_intelligibility_lamp(14.0, 12.0, f32::INFINITY, 0.60),
        IntelligibilityLamp::Fail
    );
}

#[test]
fn test_reduce_select_mode_updates_tab_and_idempotent() {
    let mut state = HearingAudiogramPreviewState::default();
    reduce_hearing_preview_action(
        &mut state,
        HearingPreviewAction::SelectMode(AudiogramPreviewModeTab::Bypass),
    );
    assert_eq!(state.mode_tab, AudiogramPreviewModeTab::Bypass);
    reduce_hearing_preview_action(
        &mut state,
        HearingPreviewAction::SelectMode(AudiogramPreviewModeTab::Bypass),
    );
    assert_eq!(state.mode_tab, AudiogramPreviewModeTab::Bypass);
    reduce_hearing_preview_action(
        &mut state,
        HearingPreviewAction::SelectMode(AudiogramPreviewModeTab::SimulateLoss),
    );
    assert_eq!(state.mode_tab, AudiogramPreviewModeTab::SimulateLoss);
}

#[test]
fn test_reduce_toggle_tinnitus_notch_roundtrip() {
    let mut state = HearingAudiogramPreviewState::default();
    let initial = state.tinnitus_notch_enabled;
    reduce_hearing_preview_action(&mut state, HearingPreviewAction::ToggleTinnitusNotch);
    assert_eq!(state.tinnitus_notch_enabled, !initial);
    reduce_hearing_preview_action(&mut state, HearingPreviewAction::ToggleTinnitusNotch);
    assert_eq!(state.tinnitus_notch_enabled, initial);
}

#[test]
fn test_reduce_cycle_preset_next_wraps_around_and_updates_lamp() {
    let mut state = HearingAudiogramPreviewState::default();
    let first_name = state.active_profile_name_zh.clone();
    assert_eq!(state.intelligibility_lamp, IntelligibilityLamp::Pass);

    reduce_hearing_preview_action(&mut state, HearingPreviewAction::CyclePresetNext);
    assert_ne!(state.active_profile_name_zh, first_name);
    assert_eq!(state.intelligibility_lamp, IntelligibilityLamp::Warning);

    reduce_hearing_preview_action(&mut state, HearingPreviewAction::CyclePresetNext);
    assert_eq!(state.intelligibility_lamp, IntelligibilityLamp::Pass);

    reduce_hearing_preview_action(&mut state, HearingPreviewAction::CyclePresetNext);
    assert_eq!(state.intelligibility_lamp, IntelligibilityLamp::Fail);

    reduce_hearing_preview_action(&mut state, HearingPreviewAction::CyclePresetNext);
    assert_eq!(state.active_profile_name_zh, first_name);
    assert_eq!(state.intelligibility_lamp, IntelligibilityLamp::Pass);
}

#[test]
fn test_copy_catalog_is_100_percent_simplified_chinese() {
    let required_keys = [
        "panel_title",
        "mode_bypass",
        "mode_simulate",
        "mode_compensate",
        "ear_left",
        "ear_right",
        "section_wdrc",
        "section_intelligibility",
        "label_snr",
        "label_sti",
        "label_ducking",
        "toggle_notch",
        "badge_pass",
        "badge_warn",
        "badge_fail",
    ];
    for key in required_keys {
        assert!(UI_COPY_CATALOG.iter().any(|(k, _)| *k == key));
    }
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(
            value
                .chars()
                .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
        );
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn test_render_degenerate_viewports_and_non_finite_state() {
    let mut state = HearingAudiogramPreviewState::default();
    state.left_thresholds_db_hl[0] = f32::NAN;
    state.right_wdrc_gain_db[2] = f32::INFINITY;
    state.dialogue_snr_db = f32::NEG_INFINITY;
    state.estimated_sti = f32::NAN;
    state.applied_ducking_db = f32::NAN;

    for (w, h) in [
        (0.0, 0.0),
        (-320.0, -240.0),
        (f32::NAN, f32::INFINITY),
        (99999.0, 99999.0),
    ] {
        let (cmds, report) = render_hearing_audiogram_preview(&state, DawThemeId::Light, w, h);
        assert!(!cmds.is_empty());
        assert!(report.within_budget);
        assert_zero_rgba(&cmds);
    }
}

#[test]
fn test_render_tinnitus_notch_adds_protection_band() {
    let mut state = HearingAudiogramPreviewState::default();
    state.tinnitus_notch_enabled = false;
    let (_, report_off) = render_hearing_audiogram_preview(&state, DawThemeId::Dark, 1280.0, 720.0);

    state.tinnitus_notch_enabled = true;
    let (_, report_on) = render_hearing_audiogram_preview(&state, DawThemeId::Dark, 1280.0, 720.0);

    assert!(report_on.primitive_count > report_off.primitive_count);
    assert!(report_on.within_budget);
}

#[test]
fn test_render_mode_tabs_produce_distinct_commands() {
    let mut state = HearingAudiogramPreviewState::default();
    state.mode_tab = AudiogramPreviewModeTab::Bypass;
    let (bypass_cmds, _) =
        render_hearing_audiogram_preview(&state, DawThemeId::WarmAnalog, 1280.0, 720.0);

    state.mode_tab = AudiogramPreviewModeTab::SimulateLoss;
    let (sim_cmds, _) =
        render_hearing_audiogram_preview(&state, DawThemeId::WarmAnalog, 1280.0, 720.0);

    state.mode_tab = AudiogramPreviewModeTab::ApplyCompensation;
    let (comp_cmds, _) =
        render_hearing_audiogram_preview(&state, DawThemeId::WarmAnalog, 1280.0, 720.0);

    assert_ne!(bypass_cmds, sim_cmds);
    assert_ne!(sim_cmds, comp_cmds);
    assert_ne!(bypass_cmds, comp_cmds);
}

#[test]
fn test_high_contrast_theme_uses_stronger_borders() {
    let state = HearingAudiogramPreviewState::default();
    let (dark_cmds, _) = render_hearing_audiogram_preview(&state, DawThemeId::Dark, 1280.0, 720.0);
    let (hc_cmds, _) =
        render_hearing_audiogram_preview(&state, DawThemeId::HighContrast, 1280.0, 720.0);
    assert_ne!(dark_cmds, hc_cmds);

    let hc_root_width = match hc_cmds.first() {
        Some(Draw2dCommand::RoundedRect { stroke_width, .. }) => *stroke_width,
        _ => 0.0,
    };
    let dark_root_width = match dark_cmds.first() {
        Some(Draw2dCommand::RoundedRect { stroke_width, .. }) => *stroke_width,
        _ => 0.0,
    };
    assert!(hc_root_width > dark_root_width);
}

#[test]
fn test_public_api_constants_and_state_bands() {
    assert_eq!(MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES, 950);
    assert_eq!(AUDIOGRAM_UI_BANDS, 8);
    let state = HearingAudiogramPreviewState::default();
    assert_eq!(state.left_thresholds_db_hl.len(), AUDIOGRAM_UI_BANDS);
    assert_eq!(state.right_thresholds_db_hl.len(), AUDIOGRAM_UI_BANDS);
    assert_eq!(state.left_wdrc_gain_db.len(), AUDIOGRAM_UI_BANDS);
    assert_eq!(state.right_wdrc_gain_db.len(), AUDIOGRAM_UI_BANDS);
    for theme_id in DawThemeId::ALL {
        assert_eq!(StudioThemeTokens::for_theme(theme_id).id, theme_id);
    }
}
