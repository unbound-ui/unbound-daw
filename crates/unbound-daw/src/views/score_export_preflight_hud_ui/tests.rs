use unbound_ui::math::{Rect, Vec2};

use crate::views::score_export_preflight_hud_ui::copy::UI_COPY_CATALOG;
use crate::views::score_export_preflight_hud_ui::state::{
    ExportVectorFormat, PageOrientation, PaperSizePreset, PreflightSeverity,
    SCORE_EXPORT_PREFLIGHT_HUD_MAX_PRIMITIVES, ScoreExportPreflightAction,
    ScoreExportPreflightHudState, ScorePreflightHudLayoutMetrics,
    apply_score_export_preflight_action,
};
use crate::views::score_export_preflight_hud_ui::{
    ScoreExportPreflightHudView, build_score_export_preflight_hud_commands,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn default_state_passes_preflight_audit() {
    let state = ScoreExportPreflightHudState::default();
    let audit = state.run_preflight_audit();
    assert_eq!(audit.overall, PreflightSeverity::Pass);
    assert_eq!(audit.blocker_count, 0);
    assert_eq!(audit.warning_count, 0);
    assert_eq!(audit.pass_count, 8);
}

#[test]
fn preflight_detects_blockers_and_warnings() {
    let mut state = ScoreExportPreflightHudState::default();
    state.margins_mm.binding_gutter_mm = -2.0;
    state.staff_space_mm = 4.5;
    state.tempo_bpm = 10;
    state.max_notehead_overlap_area = 0.42;
    state.min_lyric_gap_sp = 0.1;
    state.max_beam_slope_abs = 0.4;
    state.vector_structure_valid = false;
    if let Some(part) = state.parts.get_mut("flute") {
        part.export_filename = "../evil".to_string();
    }

    let audit = state.run_preflight_audit();
    assert_eq!(audit.overall, PreflightSeverity::Blocker);
    assert_eq!(audit.blocker_count, 5);
    assert_eq!(audit.warning_count, 3);
    assert_eq!(audit.pass_count, 0);
}

#[test]
fn filename_guard_rejects_traversal_and_reserved() {
    assert!(ScoreExportPreflightHudState::is_filename_safe("长笛一分谱"));
    assert!(!ScoreExportPreflightHudState::is_filename_safe(""));
    assert!(!ScoreExportPreflightHudState::is_filename_safe("../score"));
    assert!(!ScoreExportPreflightHudState::is_filename_safe("a/b"));
    assert!(!ScoreExportPreflightHudState::is_filename_safe("a\\b"));
    assert!(!ScoreExportPreflightHudState::is_filename_safe("NUL"));
    assert!(!ScoreExportPreflightHudState::is_filename_safe("con"));
}

#[test]
fn actions_update_state_deterministically() {
    let mut state = ScoreExportPreflightHudState::default();
    apply_score_export_preflight_action(
        &mut state,
        ScoreExportPreflightAction::SelectPaperSize(PaperSizePreset::Tabloid),
    );
    apply_score_export_preflight_action(&mut state, ScoreExportPreflightAction::ToggleOrientation);
    apply_score_export_preflight_action(
        &mut state,
        ScoreExportPreflightAction::SelectFormat(ExportVectorFormat::SvgMultiPage),
    );
    apply_score_export_preflight_action(&mut state, ScoreExportPreflightAction::TogglePartMode);
    apply_score_export_preflight_action(
        &mut state,
        ScoreExportPreflightAction::SelectPart("cello".to_string()),
    );
    apply_score_export_preflight_action(
        &mut state,
        ScoreExportPreflightAction::ToggleOddPagePreview,
    );
    apply_score_export_preflight_action(
        &mut state,
        ScoreExportPreflightAction::SetBindingGutterMm(9.5),
    );
    apply_score_export_preflight_action(
        &mut state,
        ScoreExportPreflightAction::SetStaffSpaceMm(2.1),
    );
    apply_score_export_preflight_action(
        &mut state,
        ScoreExportPreflightAction::SetTheme(DawThemeId::WarmAnalog),
    );

    assert_eq!(state.paper_size, PaperSizePreset::Tabloid);
    assert_eq!(state.orientation, PageOrientation::Landscape);
    assert_eq!(state.format, ExportVectorFormat::SvgMultiPage);
    assert!(!state.extracted_part_mode);
    assert_eq!(state.active_part_id, "cello");
    assert!(!state.preview_odd_page);
    assert_eq!(state.current_page, 2);
    assert!((state.margins_mm.binding_gutter_mm - 9.5).abs() < f32::EPSILON);
    assert!((state.staff_space_mm - 2.1).abs() < f32::EPSILON);
    assert_eq!(state.theme_id, DawThemeId::WarmAnalog);
}

#[test]
fn render_all_four_themes_within_budget() {
    let state = ScoreExportPreflightHudState::default();
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let rect = Rect::new(0.0, 0.0, 960.0, 620.0);

    for theme_id in themes {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let mut cmds = Vec::new();
        let stats = ScoreExportPreflightHudView::render_with_stats(&mut cmds, rect, theme, &state);
        assert!(stats.total_primitives > 20);
        assert!(stats.total_primitives <= SCORE_EXPORT_PREFLIGHT_HUD_MAX_PRIMITIVES);
        assert_eq!(stats.total_primitives, cmds.len());
    }

    let helper_cmds = build_score_export_preflight_hud_commands(
        &state,
        Vec2::new(960.0, 620.0),
        DawThemeId::Dark,
    );
    assert!(helper_cmds.len() <= SCORE_EXPORT_PREFLIGHT_HUD_MAX_PRIMITIVES);
}

#[test]
fn layout_metrics_are_finite_and_positive() {
    let layout = ScorePreflightHudLayoutMetrics::compute(Rect::new(0.0, 0.0, 320.0, 240.0));
    let rects = [
        layout.root_rect,
        layout.header_rect,
        layout.part_header_rect,
        layout.checks_rect,
        layout.wireframe_rect,
        layout.footer_rect,
    ];
    for r in rects {
        assert!(r.origin.x.is_finite() && r.origin.y.is_finite());
        assert!(r.size.x.is_finite() && r.size.y.is_finite());
        assert!(r.size.x > 0.0 && r.size.y > 0.0);
    }
}

#[test]
fn copy_catalog_is_non_empty_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
}
