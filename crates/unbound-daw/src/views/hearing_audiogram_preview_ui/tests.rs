use std::fs;
use std::path::PathBuf;

use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::studio_theme::{DawThemeId, StudioThemeTokens};

use super::{
    AUDIOGRAM_UI_BANDS, AudiogramPreviewModeTab, HearingAudiogramPreviewState,
    HearingPreviewAction, IntelligibilityLamp, MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES,
    UI_COPY_CATALOG, evaluate_intelligibility_lamp, reduce_hearing_preview_action,
    render_hearing_audiogram_preview,
};

fn collect_module_rs_files() -> Result<Vec<PathBuf>, String> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/hearing_audiogram_preview_ui");
    let entries = fs::read_dir(&dir).map_err(|e| format!("read_dir failed: {e}"))?;
    let mut files = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| format!("dir entry failed: {e}"))?.path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn contains_cjk_han(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn contains_reserved_gen_ident(content: &str) -> bool {
    let target = concat!("g", "en");
    content
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|word| word == target)
}

#[test]
fn source_hygiene_guard() -> Result<(), String> {
    let files = collect_module_rs_files()?;
    assert_eq!(files.len(), 5);

    let forbidden_tokens = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "safe "),
        concat!("ex", "tern "),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
        concat!("Draw2d", "Color::", "Rgba"),
        concat!("from_", "rgba"),
        concat!("Rgba8", "::new("),
        concat!("Rgba8", "::rgb("),
    ];

    for path in files {
        let content = fs::read_to_string(&path).map_err(|e| format!("read failed: {e}"))?;
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        for token in forbidden_tokens {
            assert!(
                !content.contains(token),
                "forbidden token found in {name}: {token}"
            );
        }
        assert!(
            !contains_reserved_gen_ident(&content),
            "reserved keyword identifier found in {name}"
        );
    }
    Ok(())
}

#[test]
fn ui_copy_catalog_is_complete_and_simplified_chinese() {
    assert_eq!(UI_COPY_CATALOG.len(), 15);
    for (key, value) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!value.is_empty());
        assert!(
            contains_cjk_han(value),
            "copy entry must contain CJK: {key}"
        );
    }
}

#[test]
fn evaluate_intelligibility_lamp_distinguishes_all_three_states() {
    assert_eq!(
        evaluate_intelligibility_lamp(14.0, 12.0, 0.65, 0.60),
        IntelligibilityLamp::Pass
    );
    assert_eq!(
        evaluate_intelligibility_lamp(12.0, 12.0, 0.60, 0.60),
        IntelligibilityLamp::Pass
    );
    assert_eq!(
        evaluate_intelligibility_lamp(13.0, 12.0, 0.55, 0.60),
        IntelligibilityLamp::Warning
    );
    assert_eq!(
        evaluate_intelligibility_lamp(10.0, 12.0, 0.62, 0.60),
        IntelligibilityLamp::Warning
    );
    assert_eq!(
        evaluate_intelligibility_lamp(10.0, 12.0, 0.52, 0.60),
        IntelligibilityLamp::Warning
    );
    assert_eq!(
        evaluate_intelligibility_lamp(5.0, 12.0, 0.35, 0.60),
        IntelligibilityLamp::Fail
    );
}

#[test]
fn evaluate_intelligibility_lamp_handles_non_finite_inputs() {
    assert_eq!(
        evaluate_intelligibility_lamp(f32::NAN, 12.0, 0.70, 0.60),
        IntelligibilityLamp::Fail
    );
    assert_eq!(
        evaluate_intelligibility_lamp(15.0, 12.0, f32::INFINITY, 0.60),
        IntelligibilityLamp::Fail
    );
    assert_eq!(
        evaluate_intelligibility_lamp(15.0, f32::NEG_INFINITY, 0.70, 0.60),
        IntelligibilityLamp::Fail
    );
}

#[test]
fn reduce_select_mode_is_idempotent() {
    let mut state = HearingAudiogramPreviewState::default();
    for mode in AudiogramPreviewModeTab::ALL {
        reduce_hearing_preview_action(&mut state, HearingPreviewAction::SelectMode(mode));
        assert_eq!(state.mode_tab, mode);
        let snapshot = state.clone();
        reduce_hearing_preview_action(&mut state, HearingPreviewAction::SelectMode(mode));
        assert_eq!(state, snapshot);
    }
}

#[test]
fn reduce_toggle_tinnitus_notch_roundtrips() {
    let mut state = HearingAudiogramPreviewState::default();
    let initial = state.tinnitus_notch_enabled;
    reduce_hearing_preview_action(&mut state, HearingPreviewAction::ToggleTinnitusNotch);
    assert_eq!(state.tinnitus_notch_enabled, !initial);
    reduce_hearing_preview_action(&mut state, HearingPreviewAction::ToggleTinnitusNotch);
    assert_eq!(state.tinnitus_notch_enabled, initial);
}

#[test]
fn reduce_cycle_preset_visits_five_presets_and_wraps() {
    let mut state = HearingAudiogramPreviewState::default();
    let start_name = state.active_profile_name_zh.clone();
    let mut visited = vec![start_name.clone()];
    for _ in 0..4 {
        reduce_hearing_preview_action(&mut state, HearingPreviewAction::CyclePresetNext);
        visited.push(state.active_profile_name_zh.clone());
    }
    assert_eq!(visited.len(), 5);
    reduce_hearing_preview_action(&mut state, HearingPreviewAction::CyclePresetNext);
    assert_eq!(state.active_profile_name_zh, start_name);
}

#[test]
fn render_all_four_themes_use_tokens_only_and_are_non_empty() {
    let state = HearingAudiogramPreviewState::default();
    for theme_id in DawThemeId::ALL {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        assert_eq!(tokens.id, theme_id);
        let (cmds, report) = render_hearing_audiogram_preview(&state, theme_id, 1280.0, 720.0);
        assert!(!cmds.is_empty());
        assert_eq!(cmds.len(), report.primitive_count);
        assert!(report.within_budget);
        assert!(report.primitive_count <= MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES);
        for cmd in &cmds {
            match cmd {
                Draw2dCommand::Rect { fill, stroke, .. }
                | Draw2dCommand::RoundedRect { fill, stroke, .. }
                | Draw2dCommand::Circle { fill, stroke, .. } => {
                    assert!(matches!(fill, Draw2dColor::Token(_)));
                    assert!(matches!(stroke, Draw2dColor::Token(_)));
                }
                Draw2dCommand::Line { color, .. }
                | Draw2dCommand::Polyline { color, .. }
                | Draw2dCommand::Text { color, .. }
                | Draw2dCommand::Glyph { color, .. } => {
                    assert!(matches!(color, Draw2dColor::Token(_)));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn render_within_budget_across_viewports() {
    let state = HearingAudiogramPreviewState::default();
    let viewports = [
        (1280.0, 720.0),
        (1600.0, 900.0),
        (1920.0, 1080.0),
        (2560.0, 1440.0),
        (3840.0, 2160.0),
    ];
    for (w, h) in viewports {
        let (cmds, report) = render_hearing_audiogram_preview(&state, DawThemeId::Dark, w, h);
        assert_eq!(cmds.len(), report.primitive_count);
        assert!(report.within_budget);
        assert!(report.primitive_count <= MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES);
    }
}

#[test]
fn render_handles_extreme_and_non_finite_values() {
    let state = HearingAudiogramPreviewState {
        active_profile_name_zh: "极端测试档案".to_string(),
        mode_tab: AudiogramPreviewModeTab::SimulateLoss,
        left_thresholds_db_hl: [-50.0, f32::NAN, 0.0, 60.0, 120.0, 250.0, f32::INFINITY, 80.0],
        right_thresholds_db_hl: [f32::NEG_INFINITY; AUDIOGRAM_UI_BANDS],
        left_wdrc_gain_db: [-5.0, f32::NAN, 0.0, 15.0, 40.0, 90.0, f32::INFINITY, 10.0],
        right_wdrc_gain_db: [40.0; AUDIOGRAM_UI_BANDS],
        dialogue_snr_db: f32::NAN,
        estimated_sti: f32::INFINITY,
        applied_ducking_db: -90.0,
        tinnitus_notch_enabled: true,
        intelligibility_lamp: IntelligibilityLamp::Fail,
    };
    let (cmds, report) =
        render_hearing_audiogram_preview(&state, DawThemeId::HighContrast, 1280.0, 720.0);
    assert!(!cmds.is_empty());
    assert!(report.within_budget);
    assert!(report.primitive_count <= MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES);
}

#[test]
fn render_budget_leaves_joint_headroom_with_w4() {
    assert_eq!(MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES, 950);
    assert!(1150 + MAX_AUDIOGRAM_PREVIEW_UI_PRIMITIVES <= 2400);
    let state = HearingAudiogramPreviewState::default();
    let (_, report) =
        render_hearing_audiogram_preview(&state, DawThemeId::WarmAnalog, 1920.0, 1080.0);
    assert!(report.primitive_count <= 950);
    assert!(1150 + report.primitive_count <= 2400);
}
