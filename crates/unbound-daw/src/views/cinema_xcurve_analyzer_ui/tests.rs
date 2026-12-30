use std::fs;
use std::path::Path;

use unbound_ui::widgets::Draw2dCommand;

use crate::views::cinema_xcurve_analyzer_ui::state::{
    MAX_SCREEN_HF_COMP_DB, MIN_SCREEN_HF_COMP_DB,
};
use crate::views::cinema_xcurve_analyzer_ui::{
    CINEMA_XCURVE_UI_BAND_COUNT, CINEMA_XCURVE_UI_DRAW2D_BUDGET, CinemaXCurveAnalyzerState,
    CinemaXCurveUiAction, UI_COPY_CATALOG, build_cinema_xcurve_analyzer_commands,
    reduce_cinema_xcurve_action,
};
use crate::views::studio_theme::DawThemeId;

fn contains_cjk(text: &str) -> bool {
    text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c))
}

fn contains_standalone_gen_keyword(source: &str) -> bool {
    for token in source.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        if token == concat!("g", "en") {
            return true;
        }
    }
    false
}

#[test]
fn four_themes_render_without_error_and_stay_within_budget() {
    let state = CinemaXCurveAnalyzerState::sample_default();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];

    for theme_id in themes {
        let (cmds, stats) = build_cinema_xcurve_analyzer_commands(&state, theme_id, 1280.0, 720.0);
        assert!(!cmds.is_empty());
        assert_eq!(stats.rendered_bands, CINEMA_XCURVE_UI_BAND_COUNT);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count <= CINEMA_XCURVE_UI_DRAW2D_BUDGET);
        assert!(stats.within_budget);

        for cmd in &cmds {
            match cmd {
                Draw2dCommand::Rect { fill, stroke, .. }
                | Draw2dCommand::RoundedRect { fill, stroke, .. }
                | Draw2dCommand::Circle { fill, stroke, .. } => {
                    let _ = (fill, stroke);
                }
                Draw2dCommand::Line { color, .. } | Draw2dCommand::Text { color, .. } => {
                    let _ = color;
                }
                _ => {}
            }
        }
    }
}

#[test]
fn degenerate_viewports_return_safely() {
    let state = CinemaXCurveAnalyzerState::sample_default();
    let viewports = [
        (0.0, 0.0),
        (-100.0, 500.0),
        (800.0, -50.0),
        (f32::NAN, 720.0),
        (1280.0, f32::INFINITY),
    ];

    for (w, h) in viewports {
        let (cmds, stats) = build_cinema_xcurve_analyzer_commands(&state, DawThemeId::Dark, w, h);
        assert!(cmds.is_empty());
        assert_eq!(stats.primitive_count, 0);
        assert_eq!(stats.rendered_bands, 0);
        assert!(stats.within_budget);
    }
}

#[test]
fn copy_catalog_is_simplified_chinese_and_non_empty() {
    assert_eq!(UI_COPY_CATALOG.len(), 13);
    for &(key, text) in UI_COPY_CATALOG {
        assert!(!key.is_empty());
        assert!(!text.is_empty());
        assert!(contains_cjk(text));
    }
}

#[test]
fn reduce_action_clamps_comp_and_updates_state() {
    let mut state = CinemaXCurveAnalyzerState::sample_default();

    reduce_cinema_xcurve_action(&mut state, CinemaXCurveUiAction::AdjustScreenHfCompDb(42.0));
    assert!((state.screen_hf_comp_db - MAX_SCREEN_HF_COMP_DB).abs() < 1e-5);

    reduce_cinema_xcurve_action(
        &mut state,
        CinemaXCurveUiAction::AdjustScreenHfCompDb(-99.0),
    );
    assert!((state.screen_hf_comp_db - MIN_SCREEN_HF_COMP_DB).abs() < 1e-5);

    reduce_cinema_xcurve_action(
        &mut state,
        CinemaXCurveUiAction::AdjustScreenHfCompDb(f32::NAN),
    );
    assert!(state.screen_hf_comp_db.abs() < 1e-5);

    reduce_cinema_xcurve_action(&mut state, CinemaXCurveUiAction::SelectBand(12));
    assert_eq!(state.selected_band, Some(12));

    reduce_cinema_xcurve_action(&mut state, CinemaXCurveUiAction::SelectBand(99));
    assert_eq!(state.selected_band, Some(12));

    assert!(!state.bypass_eq);
    reduce_cinema_xcurve_action(&mut state, CinemaXCurveUiAction::ToggleBypassEq);
    assert!(state.bypass_eq);

    reduce_cinema_xcurve_action(&mut state, CinemaXCurveUiAction::RequestAutoEqSolve);
    assert!(!state.bypass_eq);
    assert!(state.overall_compliant);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("cinema_xcurve_analyzer_ui");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());

    let banned_tokens = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
        concat!("Draw2dColor::", "Rgba"),
        concat!("/", "/"),
        concat!("/", "*"),
    ];

    let mut checked = 0usize;
    if let Ok(read_dir) = entries {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("rs") {
                continue;
            }
            let content_res = fs::read_to_string(&path);
            assert!(content_res.is_ok());
            if let Ok(content) = content_res {
                for &banned in &banned_tokens {
                    assert!(
                        !content.contains(banned),
                        "disallowed token found in {:?}",
                        path
                    );
                }
                assert!(
                    !contains_standalone_gen_keyword(&content),
                    "reserved keyword found in {:?}",
                    path
                );
                checked += 1;
            }
        }
    }
    assert!(checked >= 5);
}
