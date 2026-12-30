use std::fs;
use std::path::PathBuf;

use unbound_ui::math::Rect;

use crate::views::line_array_coverage_ui::{
    LINE_ARRAY_COVERAGE_MAX_PRIMITIVES, LineArrayCoverageAction, LineArrayCoverageView,
    LineArrayCoverageViewState, MAX_COVERAGE_CABINETS, MAX_COVERAGE_PROBES, POLAR_BIN_COUNT,
    UI_COPY_CATALOG,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn module_source_files() -> Vec<PathBuf> {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("line_array_coverage_ui");
    let mut files = Vec::new();
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                files.push(path);
            }
        }
    }
    files.sort();
    files
}

#[test]
fn coverage_ui_primitive_budget_and_four_themes() {
    let state = LineArrayCoverageViewState::sample_full_load();
    assert_eq!(state.cabinets.len(), MAX_COVERAGE_CABINETS);
    assert_eq!(state.probes.len(), MAX_COVERAGE_PROBES);
    assert_eq!(state.polar_bins.len(), POLAR_BIN_COUNT);

    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];

    for theme_id in themes {
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let min_ratio = if matches!(theme_id, DawThemeId::HighContrast) {
            7.0
        } else {
            4.5
        };
        let ratio = contrast_ratio(tokens.text.primary, tokens.surface.card);
        assert!(ratio >= min_ratio);

        let mut cmds = Vec::new();
        let report = LineArrayCoverageView::render_into(
            &mut cmds,
            Rect::new(0.0, 0.0, 1280.0, 720.0),
            tokens,
            &state,
        );
        assert!(report.within_budget);
        assert!(report.primitive_count > 0);
        assert!(report.primitive_count <= LINE_ARRAY_COVERAGE_MAX_PRIMITIVES);
    }
}

#[test]
fn coverage_ui_actions_update_state() {
    let mut state = LineArrayCoverageViewState::sample_full_load();
    let initial_std = state.uniformity_std_dev_db;

    state.apply_action(LineArrayCoverageAction::SelectCabinet { index: 5 });
    assert_eq!(state.selected_cabinet, Some(5));

    let before_splay = state.cabinets[5].splay_deg;
    state.apply_action(LineArrayCoverageAction::AdjustCabinetSplay {
        index: 5,
        delta_deg: 2.0,
    });
    assert!(state.cabinets[5].splay_deg > before_splay);

    state.apply_action(LineArrayCoverageAction::TriggerAutoOptimizeSplay);
    assert!(state.uniformity_std_dev_db < initial_std);

    let before_fbr = state.front_to_back_ratio_db;
    state.apply_action(LineArrayCoverageAction::CycleSubTopology);
    assert_ne!(state.front_to_back_ratio_db, before_fbr);
}

#[test]
fn ui_copy_catalog_is_simplified_chinese_without_jargon() {
    let forbidden = [
        "LINEARRAY",
        "RFC",
        "M16",
        "LR4",
        "CSA",
        "FBR",
        "DSP",
        "Draw2d",
        "Rgba",
        "NaN",
    ];
    assert_eq!(UI_COPY_CATALOG.len(), 20);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
        for bad in forbidden {
            assert!(!entry.contains(bad));
        }
    }
}

#[test]
fn source_hygiene_guard() {
    let files = module_source_files();
    assert!(!files.is_empty());
    let tok_c1 = ["/", "/"].concat();
    let tok_c2 = ["/", "*"].concat();
    let tok_c3 = ["*", "/"].concat();
    let tok_r = ["Draw2dColor", "::", "Rgba"].concat();
    let tok_m = ["Hash", "Map"].concat();
    let tok_s = ["Hash", "Set"].concat();
    let tok_u = ["un", "safe"].concat();
    let tok_x = ["ex", "tern"].concat();
    let tok_w = ["un", "wrap("].concat();
    let tok_p = ["ex", "pect("].concat();
    let tok_n = ["pa", "nic!("].concat();
    let tok_t = ["to", "do!("].concat();
    let tok_i = ["unimple", "mented!("].concat();

    for path in files {
        let is_test_file = path.file_name().and_then(|s| s.to_str()) == Some("tests.rs");
        let content = fs::read_to_string(&path).unwrap_or_default();
        assert!(!content.is_empty());
        assert!(!content.contains(&tok_c1));
        assert!(!content.contains(&tok_c2));
        assert!(!content.contains(&tok_c3));
        assert!(!content.contains(&tok_r));
        assert!(!content.contains(&tok_m));
        assert!(!content.contains(&tok_s));
        assert!(!content.contains(&tok_u));
        assert!(!content.contains(&tok_x));
        if !is_test_file {
            assert!(!content.contains(&tok_w));
            assert!(!content.contains(&tok_p));
            assert!(!content.contains(&tok_n));
            assert!(!content.contains(&tok_t));
            assert!(!content.contains(&tok_i));
        }
    }
}
