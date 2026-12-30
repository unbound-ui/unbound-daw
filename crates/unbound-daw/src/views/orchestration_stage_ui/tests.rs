use unbound_ui::math::Vec2;

use crate::views::orchestration_stage_ui::copy::UI_COPY_CATALOG;
use crate::views::orchestration_stage_ui::geometry::{
    STAGE_MAX_X_METERS, STAGE_MAX_Y_METERS, STAGE_MIN_X_METERS, STAGE_MIN_Y_METERS,
    canvas_to_stage, estimate_early_reflection_ms, handle_stage_pointer_drag, hit_test_section,
    stage_distance_meters, stage_to_canvas,
};
use crate::views::orchestration_stage_ui::render::{
    build_orchestration_stage_commands, build_orchestration_stage_commands_with_stats,
};
use crate::views::orchestration_stage_ui::state::{
    MAX_ORCHESTRAL_STAGE_SECTIONS, ORCHESTRATION_STAGE_MAX_PRIMITIVES, OrchestrationStageAction,
    OrchestrationStageLayout, OrchestrationStageUiState, StageLayoutMode, apply_stage_action,
};
use crate::views::orchestration_stage_ui::theme_bridge::OrchestrationStageColors;
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn default_american_layout_stays_within_stage_bounds() {
    let state = OrchestrationStageUiState::symphonic_default(StageLayoutMode::American);
    assert_eq!(state.layout_mode, StageLayoutMode::American);
    assert!(!state.sections.is_empty());
    for section in &state.sections {
        assert!(section.stage_x_meters >= STAGE_MIN_X_METERS);
        assert!(section.stage_x_meters <= STAGE_MAX_X_METERS);
        assert!(section.stage_y_meters >= STAGE_MIN_Y_METERS);
        assert!(section.stage_y_meters <= STAGE_MAX_Y_METERS);
        assert!(section.early_reflection_ms > 0.0);
    }
}

#[test]
fn switching_american_and_german_mirrors_violin2_and_cello() {
    let mut state = OrchestrationStageUiState::symphonic_default(StageLayoutMode::American);
    let vln2_before = state
        .sections
        .iter()
        .find(|s| s.section_id == "vln2")
        .map(|s| s.stage_x_meters);
    let vc_before = state
        .sections
        .iter()
        .find(|s| s.section_id == "vc")
        .map(|s| s.stage_x_meters);
    apply_stage_action(
        &mut state,
        OrchestrationStageAction::SwitchLayout(StageLayoutMode::German),
    );
    let vln2_after = state
        .sections
        .iter()
        .find(|s| s.section_id == "vln2")
        .map(|s| s.stage_x_meters);
    let vc_after = state
        .sections
        .iter()
        .find(|s| s.section_id == "vc")
        .map(|s| s.stage_x_meters);
    assert_eq!(state.layout_mode, StageLayoutMode::German);
    if let (Some(b), Some(a)) = (vln2_before, vln2_after) {
        assert!((a + b).abs() < 1e-4);
    } else {
        assert!(false);
    }
    if let (Some(b), Some(a)) = (vc_before, vc_after) {
        assert!((a + b).abs() < 1e-4);
    } else {
        assert!(false);
    }
}

#[test]
fn stage_and_canvas_coordinate_roundtrip_is_accurate() {
    let layout = OrchestrationStageLayout::compute(Vec2::new(1024.0, 640.0));
    let samples = [(-8.5, 2.0), (0.0, 7.0), (6.2, 11.4), (-3.1, 13.8)];
    for (sx, sy) in samples {
        let pt = stage_to_canvas(layout.stage_plot_rect, sx, sy);
        let (rx, ry) = canvas_to_stage(layout.stage_plot_rect, pt.x, pt.y);
        assert!((rx - sx).abs() < 1e-3);
        assert!((ry - sy).abs() < 1e-3);
    }
}

#[test]
fn pointer_drag_moves_section_and_clamps_to_bounds() {
    let mut state = OrchestrationStageUiState::symphonic_default(StageLayoutMode::American);
    let viewport = Vec2::new(960.0, 600.0);
    let layout = OrchestrationStageLayout::compute(viewport);
    let vln1_pos = stage_to_canvas(layout.stage_plot_rect, -5.8, 2.4);
    let action = handle_stage_pointer_drag(&mut state, vln1_pos.x, vln1_pos.y, viewport);
    assert!(action.is_some());
    let clamped = handle_stage_pointer_drag(&mut state, -500.0, -500.0, viewport);
    if let Some(OrchestrationStageAction::MoveSection {
        section_id,
        stage_x_meters,
        stage_y_meters,
    }) = clamped
    {
        assert_eq!(section_id, "vln1");
        assert!((stage_x_meters - STAGE_MIN_X_METERS).abs() < 1e-4);
        assert!((stage_y_meters - STAGE_MAX_Y_METERS).abs() < 1e-4);
    } else {
        assert!(false);
    }
    apply_stage_action(&mut state, OrchestrationStageAction::EndDrag);
    assert!(state.dragging_section_id.is_none());
}

#[test]
fn hit_test_finds_section_and_misses_empty_corner() {
    let state = OrchestrationStageUiState::symphonic_default(StageLayoutMode::American);
    let layout = OrchestrationStageLayout::compute(Vec2::new(960.0, 600.0));
    let vln1_pos = stage_to_canvas(layout.stage_plot_rect, -5.8, 2.4);
    let hit = hit_test_section(&state, &layout, vln1_pos.x, vln1_pos.y);
    assert_eq!(hit, Some(0));
    let miss = hit_test_section(&state, &layout, 2.0, 2.0);
    assert!(miss.is_none());
}

#[test]
fn all_four_themes_render_with_distinct_surfaces() {
    let state = OrchestrationStageUiState::symphonic_default(StageLayoutMode::American);
    let viewport = Vec2::new(960.0, 600.0);
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut bgs = Vec::new();
    for theme in themes {
        let colors = OrchestrationStageColors::for_theme(theme);
        bgs.push(colors.canvas_bg);
        let cmds = build_orchestration_stage_commands(&state, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= ORCHESTRATION_STAGE_MAX_PRIMITIVES);
    }
    assert_ne!(bgs[0], bgs[1]);
    assert_ne!(bgs[0], bgs[2]);
    assert_ne!(bgs[0], bgs[3]);
}

#[test]
fn full_load_32_sections_respects_primitive_budget() {
    let mut state = OrchestrationStageUiState::full_load_32();
    assert_eq!(state.sections.len(), MAX_ORCHESTRAL_STAGE_SECTIONS);
    for (idx, section) in state.sections.iter_mut().enumerate() {
        section.warning_level = (idx % 3) as u8;
    }
    let (cmds, stats) = build_orchestration_stage_commands_with_stats(
        &state,
        Vec2::new(1280.0, 720.0),
        DawThemeId::Dark,
    );
    assert_eq!(cmds.len(), stats.total_primitives);
    assert!(stats.total_primitives <= ORCHESTRATION_STAGE_MAX_PRIMITIVES);
    assert!(stats.mic_primitives > 0);
    assert!(stats.reflection_primitives > 0);
}

#[test]
fn toggling_mic_array_and_reflection_rays_updates_primitive_count() {
    let mut state = OrchestrationStageUiState::symphonic_default(StageLayoutMode::American);
    let viewport = Vec2::new(960.0, 600.0);
    let (_, stats_on) =
        build_orchestration_stage_commands_with_stats(&state, viewport, DawThemeId::Dark);
    apply_stage_action(&mut state, OrchestrationStageAction::ToggleMicArray(false));
    apply_stage_action(
        &mut state,
        OrchestrationStageAction::ToggleReflectionRays(false),
    );
    let (_, stats_off) =
        build_orchestration_stage_commands_with_stats(&state, viewport, DawThemeId::Dark);
    assert_eq!(stats_off.mic_primitives, 0);
    assert_eq!(stats_off.reflection_primitives, 0);
    assert!(stats_off.total_primitives < stats_on.total_primitives);
}

#[test]
fn early_reflection_delay_and_distance_are_consistent() {
    let near = estimate_early_reflection_ms(-1.0, 2.0);
    let far = estimate_early_reflection_ms(0.0, 12.0);
    assert!(near > 0.0);
    assert!(far > 0.0);
    let dist = stage_distance_meters(0.0, 0.0, 3.0, 4.0);
    assert!((dist - 5.0).abs() < 1e-4);
}

#[test]
fn chinese_copy_catalog_is_non_empty_and_clean() {
    let forbidden = [
        "Draw2d",
        "orchestration_stage_ui",
        "StageSectionNodeVm",
        "TODO",
    ];
    assert!(UI_COPY_CATALOG.len() >= 40);
    for text in UI_COPY_CATALOG {
        assert!(!text.trim().is_empty());
        for bad in forbidden {
            assert!(!text.contains(bad));
        }
    }
}

#[test]
fn select_and_move_actions_update_state_and_empty_stage_renders() {
    let mut state = OrchestrationStageUiState::symphonic_default(StageLayoutMode::American);
    apply_stage_action(
        &mut state,
        OrchestrationStageAction::SelectSection("timp".to_owned()),
    );
    assert_eq!(state.selected_section_id.as_deref(), Some("timp"));
    apply_stage_action(
        &mut state,
        OrchestrationStageAction::MoveSection {
            section_id: "timp".to_owned(),
            stage_x_meters: 15.0,
            stage_y_meters: 20.0,
        },
    );
    if let Some(sec) = state.selected_section() {
        assert!((sec.stage_x_meters - STAGE_MAX_X_METERS).abs() < 1e-4);
        assert!((sec.stage_y_meters - STAGE_MAX_Y_METERS).abs() < 1e-4);
    } else {
        assert!(false);
    }
    state.sections.clear();
    let cmds =
        build_orchestration_stage_commands(&state, Vec2::new(800.0, 500.0), DawThemeId::WarmAnalog);
    assert!(!cmds.is_empty());
}
