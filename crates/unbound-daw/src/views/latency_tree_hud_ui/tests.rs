use crate::views::latency_tree_hud_ui::{
    LatencyDisplayUnit, LatencySeverity, LatencyTreeHudAction, LatencyTreeHudState,
    MAX_LATENCY_TREE_HUD_COMMANDS, UI_COPY_CATALOG, compute_latency_tree_hud_layout,
    hit_test_latency_tree_hud, render_latency_tree_hud_commands, render_latency_tree_hud_for_theme,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

#[test]
fn copy_catalog_is_non_empty_and_simplified_chinese_only() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.chars().any(|ch| ch.is_ascii_alphabetic()));
    }
}

#[test]
fn default_state_summary_detects_over_threshold_nodes() {
    let state = LatencyTreeHudState::default();
    let summary = state.summary();
    assert_eq!(summary.total_nodes, 8);
    assert_eq!(summary.max_path_samples, 1344);
    assert!(summary.max_path_ms > 27.0);
    assert!(summary.total_compensation_samples > 0);
    assert!(summary.critical_count >= 1);
    assert!(summary.warning_count >= 1);
    assert_eq!(
        summary.over_threshold_count,
        summary.warning_count + summary.critical_count
    );
}

#[test]
fn recompute_compensation_aligns_active_paths_and_zeros_bypassed() {
    let mut state = LatencyTreeHudState::default();
    state.recompute_compensation();
    let summary = state.summary();
    for node in &state.nodes {
        if node.bypassed {
            assert_eq!(node.compensation_delay_samples, 0);
        } else {
            assert_eq!(node.total_aligned_samples(), summary.max_path_samples);
        }
    }
}

#[test]
fn apply_action_handles_filter_unit_expand_select_and_theme_cycle() {
    let mut state = LatencyTreeHudState::default();
    let initial_visible = state.visible_nodes().len();
    assert_eq!(initial_visible, 8);

    state.apply_action(LatencyTreeHudAction::ToggleExpand(2));
    assert!(state.visible_nodes().len() < initial_visible);
    state.apply_action(LatencyTreeHudAction::ToggleExpand(2));
    assert_eq!(state.visible_nodes().len(), initial_visible);

    state.apply_action(LatencyTreeHudAction::ToggleWarningOnly);
    assert!(state.warning_only);
    for node in state.visible_nodes() {
        assert_ne!(state.classify_node(node), LatencySeverity::Normal);
    }

    state.apply_action(LatencyTreeHudAction::ToggleUnit);
    assert_eq!(state.unit, LatencyDisplayUnit::Samples);
    state.apply_action(LatencyTreeHudAction::ToggleUnit);
    assert_eq!(state.unit, LatencyDisplayUnit::Milliseconds);

    state.apply_action(LatencyTreeHudAction::SelectNode(5));
    assert_eq!(state.selected_node_id, Some(5));

    let start_theme = state.theme_id;
    state.apply_action(LatencyTreeHudAction::CycleTheme);
    assert_ne!(state.theme_id, start_theme);
}

#[test]
fn layout_and_hit_test_cover_toolbar_and_rows() {
    let state = LatencyTreeHudState::default();
    let layout = compute_latency_tree_hud_layout(&state, 960.0, 620.0);
    assert!(!layout.rows.is_empty());

    let warn_hit = hit_test_latency_tree_hud(
        &state,
        960.0,
        620.0,
        layout.warning_only_button_rect.origin.x + 8.0,
        layout.warning_only_button_rect.origin.y + 8.0,
    );
    assert_eq!(warn_hit, Some(LatencyTreeHudAction::ToggleWarningOnly));

    let unit_hit = hit_test_latency_tree_hud(
        &state,
        960.0,
        620.0,
        layout.unit_button_rect.origin.x + 8.0,
        layout.unit_button_rect.origin.y + 8.0,
    );
    assert_eq!(unit_hit, Some(LatencyTreeHudAction::ToggleUnit));

    let theme_hit = hit_test_latency_tree_hud(
        &state,
        960.0,
        620.0,
        layout.theme_button_rect.origin.x + 8.0,
        layout.theme_button_rect.origin.y + 8.0,
    );
    assert_eq!(theme_hit, Some(LatencyTreeHudAction::CycleTheme));

    if let Some(first_row) = layout.rows.first() {
        if let Some(expand_rect) = first_row.expand_button_rect {
            let hit = hit_test_latency_tree_hud(
                &state,
                960.0,
                620.0,
                expand_rect.origin.x + 4.0,
                expand_rect.origin.y + 4.0,
            );
            assert_eq!(hit, Some(LatencyTreeHudAction::ToggleExpand(first_row.node_id)));
        }
        let row_hit = hit_test_latency_hud_safe(
            &state,
            960.0,
            620.0,
            first_row.readout_rect.origin.x + 4.0,
            first_row.readout_rect.origin.y + 4.0,
        );
        assert_eq!(row_hit, Some(LatencyTreeHudAction::SelectNode(first_row.node_id)));
    }
}

fn hit_test_latency_hud_safe(
    state: &LatencyTreeHudState,
    width: f32,
    height: f32,
    x: f32,
    y: f32,
) -> Option<LatencyTreeHudAction> {
    hit_test_latency_tree_hud(state, width, height, x, y)
}

#[test]
fn render_all_four_themes_via_studio_theme_tokens() {
    let mut state = LatencyTreeHudState::default();
    for theme_id in DawThemeId::ALL {
        state.theme_id = theme_id;
        let tokens = StudioThemeTokens::for_theme(theme_id);
        let direct = render_latency_tree_hud_commands(&state, tokens, 960.0, 620.0);
        let wrapped = render_latency_tree_hud_for_theme(&state, 960.0, 620.0);
        assert!(!direct.is_empty());
        assert_eq!(direct.len(), wrapped.len());
        assert!(direct.len() <= MAX_LATENCY_TREE_HUD_COMMANDS);
    }
}

#[test]
fn render_handles_empty_nodes_and_non_finite_dimensions() {
    let mut state = LatencyTreeHudState::default();
    state.nodes.clear();
    state.sample_rate_hz = 0;
    state.warning_threshold_ms = f32::NAN;
    state.critical_threshold_ms = f32::INFINITY;
    let cmds = render_latency_tree_hud_for_theme(&state, f32::NAN, -100.0);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_LATENCY_TREE_HUD_COMMANDS);
    assert_eq!(
        hit_test_latency_tree_hud(&state, 800.0, 600.0, f32::NAN, 10.0),
        None
    );
}
