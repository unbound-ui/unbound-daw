use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::hearing_audiogram_preview_ui::copy::{UI_COPY_CATALOG, copy_value};
use crate::views::hearing_audiogram_preview_ui::render::{
    MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES, render_hearing_audiogram_preview,
};
use crate::views::hearing_audiogram_preview_ui::state::{
    AUDIOGRAM_UI_BANDS, AudiogramPreviewModeTab, HearingAudiogramPreviewState,
    HearingPreviewAction, IntelligibilityLamp, evaluate_intelligibility_lamp,
    reduce_hearing_preview_action,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn color_is_non_token(color: &Draw2dColor) -> bool {
    !matches!(color, Draw2dColor::Token(_))
}

fn command_uses_non_token(cmd: &Draw2dCommand) -> bool {
    match cmd {
        Draw2dCommand::Rect { fill, stroke, .. }
        | Draw2dCommand::RoundedRect { fill, stroke, .. }
        | Draw2dCommand::Circle { fill, stroke, .. } => {
            color_is_non_token(fill) || color_is_non_token(stroke)
        }
        Draw2dCommand::Line { color, .. } => color_is_non_token(color),
        Draw2dCommand::Text { color, .. } => color_is_non_token(color),
        _ => false,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
}

#[test]
fn primitive_budget_constant_matches_contract() {
    assert_eq!(MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES, 950);
    assert_eq!(AUDIOGRAM_UI_BANDS, 8);
}

#[test]
fn full_render_stays_within_primitive_budget() {
    let state = HearingAudiogramPreviewState::default();
    let (cmds, report) = render_hearing_audiogram_preview(&state, DawThemeId::Dark, 1280.0, 720.0);
    assert!(!cmds.is_empty());
    assert_eq!(cmds.len(), report.primitive_count);
    assert!(report.within_budget);
    assert!(report.primitive_count <= MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES);
    assert!(report.primitive_count + 1150 <= 2400);
}

#[test]
fn all_four_themes_emit_only_token_colors() {
    let state = HearingAudiogramPreviewState::default();
    let themes = DawThemeId::ALL;
    assert_eq!(themes.len(), 4);
    for theme in themes {
        let (cmds, report) = render_hearing_audiogram_preview(&state, theme, 960.0, 540.0);
        assert!(report.within_budget);
        assert!(!cmds.is_empty());
        for cmd in &cmds {
            assert!(!command_uses_non_token(cmd));
        }
    }
}

#[test]
fn copy_catalog_has_fifteen_chinese_entries() {
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for &(key, val) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!val.is_empty());
        assert!(contains_cjk(val));
        assert!(!val.contains("TODO"));
        assert!(!val.contains("FIXME"));
        assert!(!val.contains("AUDIODESC"));
    }
    assert_eq!(copy_value("panel_title"), "助听听力图补偿与清晰度监听");
    assert_eq!(copy_value("missing_key"), "");
}

#[test]
fn evaluate_intelligibility_lamp_pass_branch() {
    assert_eq!(
        evaluate_intelligibility_lamp(12.0, 12.0, 0.60, 0.60),
        IntelligibilityLamp::Pass
    );
    assert_eq!(
        evaluate_intelligibility_lamp(18.0, 12.0, 0.85, 0.60),
        IntelligibilityLamp::Pass
    );
}

#[test]
fn evaluate_intelligibility_lamp_warning_branch() {
    assert_eq!(
        evaluate_intelligibility_lamp(10.0, 12.0, 0.55, 0.60),
        IntelligibilityLamp::Warning
    );
    assert_eq!(
        evaluate_intelligibility_lamp(9.0, 12.0, 0.50, 0.60),
        IntelligibilityLamp::Warning
    );
}

#[test]
fn evaluate_intelligibility_lamp_fail_branch_and_non_finite() {
    assert_eq!(
        evaluate_intelligibility_lamp(6.0, 12.0, 0.55, 0.60),
        IntelligibilityLamp::Fail
    );
    assert_eq!(
        evaluate_intelligibility_lamp(15.0, 12.0, 0.45, 0.60),
        IntelligibilityLamp::Fail
    );
    assert_eq!(
        evaluate_intelligibility_lamp(f32::NAN, 12.0, 0.70, 0.60),
        IntelligibilityLamp::Fail
    );
    assert_eq!(
        evaluate_intelligibility_lamp(15.0, 12.0, f32::INFINITY, 0.60),
        IntelligibilityLamp::Fail
    );
}

#[test]
fn reduce_select_mode_is_idempotent() {
    let mut state = HearingAudiogramPreviewState::default();
    reduce_hearing_preview_action(
        &mut state,
        HearingPreviewAction::SelectMode(AudiogramPreviewModeTab::SimulateLoss),
    );
    assert_eq!(state.mode_tab, AudiogramPreviewModeTab::SimulateLoss);
    reduce_hearing_preview_action(
        &mut state,
        HearingPreviewAction::SelectMode(AudiogramPreviewModeTab::SimulateLoss),
    );
    assert_eq!(state.mode_tab, AudiogramPreviewModeTab::SimulateLoss);
    reduce_hearing_preview_action(
        &mut state,
        HearingPreviewAction::SelectMode(AudiogramPreviewModeTab::Bypass),
    );
    assert_eq!(state.mode_tab, AudiogramPreviewModeTab::Bypass);
}

#[test]
fn reduce_toggle_tinnitus_notch_flips_state() {
    let mut state = HearingAudiogramPreviewState::default();
    let initial = state.tinnitus_notch_enabled;
    reduce_hearing_preview_action(&mut state, HearingPreviewAction::ToggleTinnitusNotch);
    assert_eq!(state.tinnitus_notch_enabled, !initial);
    reduce_hearing_preview_action(&mut state, HearingPreviewAction::ToggleTinnitusNotch);
    assert_eq!(state.tinnitus_notch_enabled, initial);
}

#[test]
fn reduce_cycle_preset_wraps_through_all_presets() {
    let mut state = HearingAudiogramPreviewState::default();
    let first = state.active_profile_name_zh.clone();
    let mut seen_distinct = 0usize;
    let mut step = 0usize;
    while step < 5 {
        let prev = state.active_profile_name_zh.clone();
        reduce_hearing_preview_action(&mut state, HearingPreviewAction::CyclePresetNext);
        if state.active_profile_name_zh != prev {
            seen_distinct += 1;
        }
        step += 1;
    }
    assert_eq!(seen_distinct, 5);
    assert_eq!(state.active_profile_name_zh, first);
}

#[test]
fn render_handles_non_finite_viewport_and_extreme_values() {
    let mut state = HearingAudiogramPreviewState::default();
    state.left_thresholds_db_hl = [f32::NAN; AUDIOGRAM_UI_BANDS];
    state.right_thresholds_db_hl = [150.0; AUDIOGRAM_UI_BANDS];
    state.left_wdrc_gain_db = [f32::INFINITY; AUDIOGRAM_UI_BANDS];
    state.right_wdrc_gain_db = [-30.0; AUDIOGRAM_UI_BANDS];
    state.dialogue_snr_db = f32::NAN;
    state.estimated_sti = f32::NEG_INFINITY;
    state.applied_ducking_db = f32::NAN;
    let (cmds, report) =
        render_hearing_audiogram_preview(&state, DawThemeId::HighContrast, f32::NAN, -100.0);
    assert!(!cmds.is_empty());
    assert!(report.within_budget);
}

#[test]
fn render_supports_all_lamp_variants_and_notch_states() {
    let mut state = HearingAudiogramPreviewState::default();
    for lamp in [
        IntelligibilityLamp::Pass,
        IntelligibilityLamp::Warning,
        IntelligibilityLamp::Fail,
    ] {
        state.intelligibility_lamp = lamp;
        state.tinnitus_notch_enabled = !state.tinnitus_notch_enabled;
        let (cmds, report) =
            render_hearing_audiogram_preview(&state, DawThemeId::WarmAnalog, 900.0, 520.0);
        assert!(report.within_budget);
        assert!(!cmds.is_empty());
    }
}
