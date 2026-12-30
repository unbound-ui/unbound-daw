use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vinyl_cut_qc_panel_ui::copy::{CutQcCopyKey, UI_COPY_CATALOG, copy_text};
use crate::views::vinyl_cut_qc_panel_ui::render::build_cut_qc_panel_draw_commands;
use crate::views::vinyl_cut_qc_panel_ui::state::{
    CUT_QC_PANEL_MAX_PRIMITIVES, CutQcChecklistRow, CutQcViewError, VinylCutQcPanelState,
};

#[test]
fn empty_canvas_returns_error() {
    let state = VinylCutQcPanelState::default_demo();
    assert_eq!(
        build_cut_qc_panel_draw_commands(&state, DawThemeId::Dark, 0.0, 480.0),
        Err(CutQcViewError::EmptyCanvas)
    );
    assert_eq!(
        build_cut_qc_panel_draw_commands(&state, DawThemeId::Dark, 800.0, -10.0),
        Err(CutQcViewError::EmptyCanvas)
    );
    assert_eq!(
        build_cut_qc_panel_draw_commands(&state, DawThemeId::Dark, f32::NAN, 480.0),
        Err(CutQcViewError::EmptyCanvas)
    );
    assert_eq!(
        build_cut_qc_panel_draw_commands(&state, DawThemeId::Dark, f32::INFINITY, 480.0),
        Err(CutQcViewError::EmptyCanvas)
    );
}

#[test]
fn all_themes_render_within_primitive_budget() {
    let state = VinylCutQcPanelState::default_demo();
    for theme_id in DawThemeId::ALL {
        let result = build_cut_qc_panel_draw_commands(&state, theme_id, 920.0, 640.0);
        assert!(result.is_ok());
        if let Ok(cmds) = result {
            assert!(!cmds.is_empty());
            assert!(cmds.len() <= CUT_QC_PANEL_MAX_PRIMITIVES);
        }
    }
}

#[test]
fn excessive_checklist_rows_exceed_primitive_budget() {
    let mut state = VinylCutQcPanelState::default_demo();
    state.checklist_rows = (0..220)
        .map(|i| CutQcChecklistRow {
            code: format!("QC-{i:03}"),
            label_zh: String::from("刻盘合规质检扩展项"),
            level: (i % 3) as u8,
        })
        .collect();
    let result = build_cut_qc_panel_draw_commands(&state, DawThemeId::Dark, 920.0, 1200.0);
    assert!(matches!(
        result,
        Err(CutQcViewError::PrimitiveBudgetExceeded {
            used,
            limit: CUT_QC_PANEL_MAX_PRIMITIVES,
        }) if used > CUT_QC_PANEL_MAX_PRIMITIVES
    ));
}

#[test]
fn copy_catalog_covers_all_keys_in_simplified_chinese() {
    let expected = [
        CutQcCopyKey::PanelTitle,
        CutQcCopyKey::RiaaMeterHeader,
        CutQcCopyKey::AccelWarningHeader,
        CutQcCopyKey::PhaseCorrHeader,
        CutQcCopyKey::ChecklistHeader,
        CutQcCopyKey::ReadyBadge,
        CutQcCopyKey::BlockedBadge,
    ];
    assert_eq!(UI_COPY_CATALOG.len(), expected.len());
    for key in expected {
        let text = copy_text(key);
        assert!(!text.is_empty());
        assert!(text.chars().any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)));
    }
}

#[test]
fn blocked_and_warning_states_are_detected() {
    let mut state = VinylCutQcPanelState::default_demo();
    assert!(!state.has_critical_blocker());
    assert!(!state.has_warning());

    state.peak_acceleration_norm = 0.80;
    assert!(state.has_warning());
    assert!(!state.has_critical_blocker());

    state.ready_for_lacquer_cut = false;
    assert!(state.has_critical_blocker());
}

#[test]
fn module_sources_obey_red_lines() {
    let sources = [
        include_str!("mod.rs"),
        include_str!("copy.rs"),
        include_str!("state.rs"),
        include_str!("render.rs"),
        include_str!("tests.rs"),
    ];
    let forbidden = [
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("*", "/"),
        concat!("Draw2dColor", "::", "Rgba"),
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!(".un", "wrap("),
        concat!(".ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];
    for src in sources {
        for token in forbidden {
            assert!(!src.contains(token));
        }
    }
}
