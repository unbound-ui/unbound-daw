use unbound_daw_core::bus_matrix_routing_model::{BusKind, BusNodeId};

use crate::views::bus_matrix_routing_ui::copy::{COPY_STATUS_THEME_SWITCHED, UI_COPY_CATALOG};
use crate::views::bus_matrix_routing_ui::render::{
    build_bus_matrix_draw_commands, hit_test_bus_matrix,
};
use crate::views::bus_matrix_routing_ui::state::{
    BUS_MATRIX_MAX_PRIMITIVES, BusMatrixFilterKind, BusMatrixRoutingUiState, BusMatrixUiAction,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(contains_cjk(entry));
    }
}

#[test]
fn all_themes_render_with_zero_rgba_and_within_primitive_budget() {
    let viewports = [
        (960.0_f32, 640.0_f32),
        (1280.0_f32, 800.0_f32),
        (1920.0_f32, 1080.0_f32),
    ];
    for theme in DawThemeId::ALL {
        let mut state = BusMatrixRoutingUiState::new_demo();
        let _ = state.apply_action(BusMatrixUiAction::SelectTheme(theme));
        assert_eq!(state.status_message, COPY_STATUS_THEME_SWITCHED);
        let tokens = StudioThemeTokens::for_theme(theme);
        assert_eq!(tokens.id, theme);

        for (w, h) in viewports {
            let (commands, regions, stats) = build_bus_matrix_draw_commands(&state, w, h);
            assert!(commands.len() <= BUS_MATRIX_MAX_PRIMITIVES);
            assert_eq!(stats.primitive_count, commands.len());
            assert!(!stats.has_rgba_color);
            for cmd in &commands {
                assert!(!format!("{cmd:?}").contains("Rgba("));
            }
            assert!(!regions.cell_rects.is_empty());
            assert!(!regions.filter_pills.is_empty());
            assert!(!regions.theme_pills.is_empty());
        }
    }
}

#[test]
fn toggle_edge_cycle_tap_gain_pan_and_phase_invert_update_state() {
    let mut state = BusMatrixRoutingUiState::new_demo();
    let source = BusNodeId::new(1);
    let target = BusNodeId::new(11);

    assert!(state.find_edge(source, target).is_none());
    let created = state.apply_action(BusMatrixUiAction::ToggleEdge { source, target });
    assert!(created.is_ok());
    let edge_id = state.selected_edge_id;
    assert!(edge_id.is_some());

    if let Some(id) = edge_id {
        let gain_res = state.apply_action(BusMatrixUiAction::AdjustGainDb {
            edge_id: id,
            delta_db: -6.0,
        });
        assert!(gain_res.is_ok());
        assert_eq!(state.graph.edge(id).map(|e| e.gain_db), Some(-6.0));

        let pan_res = state.apply_action(BusMatrixUiAction::AdjustPan {
            edge_id: id,
            delta_pan: 0.5,
        });
        assert!(pan_res.is_ok());
        assert_eq!(state.graph.edge(id).map(|e| e.pan), Some(0.5));

        let phase_res = state.apply_action(BusMatrixUiAction::TogglePhaseInvert(id));
        assert!(phase_res.is_ok());
        assert_eq!(state.graph.edge(id).map(|e| e.phase_invert), Some(true));
    }

    let tap_res = state.apply_action(BusMatrixUiAction::CycleTapPoint { source, target });
    assert!(tap_res.is_ok());
    assert!(
        state
            .apply_action(BusMatrixUiAction::ToggleEdge { source, target })
            .is_ok()
    );
    assert_eq!(
        state.find_edge(source, target).map(|e| e.enabled),
        Some(false)
    );
}

#[test]
fn feedback_cycle_and_master_out_are_blocked_with_chinese_errors() {
    let mut state = BusMatrixRoutingUiState::new_demo();
    let cycle_res = state.apply_action(BusMatrixUiAction::ToggleEdge {
        source: BusNodeId::new(10),
        target: BusNodeId::new(10),
    });
    assert!(cycle_res.is_err());
    assert!(state.last_error.as_deref().is_some_and(contains_cjk));

    let master_res = state.apply_action(BusMatrixUiAction::ToggleEdge {
        source: BusNodeId::new(100),
        target: BusNodeId::new(10),
    });
    assert!(master_res.is_err());
    assert!(state.last_error.as_deref().is_some_and(contains_cjk));
}

#[test]
fn mute_solo_filter_and_hit_testing_use_rect_origin_and_size() {
    let mut state = BusMatrixRoutingUiState::new_demo();
    assert!(
        state
            .apply_action(BusMatrixUiAction::ToggleMute(BusNodeId::new(1)))
            .is_ok()
    );
    assert!(
        state
            .apply_action(BusMatrixUiAction::ToggleSolo(BusNodeId::new(2)))
            .is_ok()
    );
    assert!(
        state
            .apply_action(BusMatrixUiAction::SetFilterKind(BusMatrixFilterKind::Kind(
                BusKind::SubGroup
            )))
            .is_ok()
    );
    assert!(
        state
            .visible_source_nodes()
            .iter()
            .all(|n| n.kind == BusKind::SubGroup)
    );

    assert!(
        state
            .apply_action(BusMatrixUiAction::ResetDemoTopology)
            .is_ok()
    );
    let (_commands, regions, stats) = build_bus_matrix_draw_commands(&state, 1280.0, 760.0);
    assert!(stats.layer_count >= 2);
    assert!(stats.max_cumulative_latency_samples > 0);

    if let Some((expected_src, expected_dst, rect)) = regions.cell_rects.first().copied() {
        let hit = hit_test_bus_matrix(
            &regions,
            rect.origin.x + rect.size.x * 0.5,
            rect.origin.y + rect.size.y * 0.5,
        );
        assert_eq!(
            hit,
            Some(BusMatrixUiAction::ToggleEdge {
                source: expected_src,
                target: expected_dst,
            })
        );
    }
}
