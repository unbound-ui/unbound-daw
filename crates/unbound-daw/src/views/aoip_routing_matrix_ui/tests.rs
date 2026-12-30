use unbound_ui::math::Vec2;
use unbound_ui::theme::Token;

use crate::views::aoip_routing_matrix_ui::copy::{
    UI_COPY_CATALOG, format_cell_status_zh, format_gain_centidb_zh,
};
use crate::views::aoip_routing_matrix_ui::render::{
    TRANSPARENT_BORDER_TOKEN, build_aoip_routing_matrix_commands,
};
use crate::views::aoip_routing_matrix_ui::state::{
    AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET, AoipRoutingMatrixViewState, MAX_VISIBLE_COLS,
    MAX_VISIBLE_ROWS, MatrixCellStatus, RoutingMatrixAxisItem, estimate_routing_matrix_primitives,
    hit_test_routing_cell, layout_routing_matrix_hit_rects,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn make_oversized_state(rows: usize, cols: usize) -> AoipRoutingMatrixViewState {
    let mut state = AoipRoutingMatrixViewState::new("压测快照");
    for i in 0..rows {
        state.rows_tx.push(RoutingMatrixAxisItem {
            index: match u16::try_from(i) { Ok(v) => v, Err(_) => u16::MAX },
            room_label_zh: "发送室".to_string(),
            channel_label_zh: format!("通道{}", i + 1),
            primary_up: i % 3 != 0,
            secondary_up: true,
        });
    }
    for j in 0..cols {
        state.cols_rx.push(RoutingMatrixAxisItem {
            index: match u16::try_from(j) { Ok(v) => v, Err(_) => u16::MAX },
            room_label_zh: "接收室".to_string(),
            channel_label_zh: format!("输入{}", j + 1),
            primary_up: true,
            secondary_up: j % 4 != 0,
        });
    }
    state
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn all_matrix_cell_statuses_have_chinese_labels() {
    for status in MatrixCellStatus::ALL {
        let label = format_cell_status_zh(status);
        assert!(!label.is_empty());
        assert!(label.chars().any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c)));
    }
}

#[test]
fn transparent_border_uses_token_none() {
    assert_eq!(TRANSPARENT_BORDER_TOKEN, Token::NONE);
}

#[test]
fn primitive_budget_respected_for_demo_and_oversized_matrices() {
    let demo = AoipRoutingMatrixViewState::sample_demo();
    let demo_budget = estimate_routing_matrix_primitives(&demo);
    assert_eq!(demo_budget.max_primitives, AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET);
    assert!(demo_budget.estimated_primitives <= AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET);

    let oversized = make_oversized_state(64, 64);
    let oversized_budget = estimate_routing_matrix_primitives(&oversized);
    assert_eq!(
        oversized_budget.max_primitives,
        AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET
    );
    assert!(oversized_budget.estimated_primitives <= AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET);
}

#[test]
fn layout_hit_rects_are_within_bounds_and_hit_test_matches() {
    let state = AoipRoutingMatrixViewState::sample_demo();
    let bounds = (0.0_f32, 0.0_f32, 960.0_f32, 540.0_f32);
    let rects = layout_routing_matrix_hit_rects(&state, bounds);
    assert_eq!(rects.len(), state.rows_tx.len() * state.cols_rx.len());

    for rect in &rects {
        assert!(rect.w > 0.0 && rect.h > 0.0);
        assert!(rect.x >= bounds.0 && rect.x + rect.w <= bounds.0 + bounds.2 + 0.5);
        assert!(rect.y >= bounds.1 && rect.y + rect.h <= bounds.1 + bounds.3 + 0.5);
        let hit = hit_test_routing_cell(&rects, rect.x + rect.w * 0.5, rect.y + rect.h * 0.5);
        assert_eq!(hit, Some((rect.row, rect.col)));
    }
}

#[test]
fn draw2d_commands_respect_budget_across_all_four_themes() {
    let oversized = make_oversized_state(32, 32);
    let viewport = Vec2::new(1280.0, 720.0);
    for theme in DawThemeId::ALL {
        let cmds = build_aoip_routing_matrix_commands(&oversized, viewport, theme);
        assert!(!cmds.is_empty());
        assert!(cmds.len() <= AOIP_ROUTING_MATRIX_PRIMITIVE_BUDGET);
    }
}

#[test]
fn locked_crosspoint_refuses_toggle_and_unlocked_toggles() {
    let mut state = AoipRoutingMatrixViewState::sample_demo();
    assert_eq!(state.status_at(0, 3), MatrixCellStatus::Locked);
    assert!(!state.toggle_cell_patch(0, 3));
    assert_eq!(state.status_at(0, 3), MatrixCellStatus::Locked);

    assert_eq!(state.status_at(0, 0), MatrixCellStatus::Unpatched);
    assert!(state.toggle_cell_patch(0, 0));
    assert_eq!(state.status_at(0, 0), MatrixCellStatus::PatchedHitlessBoth);
}

#[test]
fn viewport_scrolling_and_clamping_are_deterministic() {
    let mut state = make_oversized_state(20, 18);
    state.scroll_viewport(100, 100);
    assert_eq!(usize::from(state.viewport_row_offset), 20 - MAX_VISIBLE_ROWS);
    assert_eq!(usize::from(state.viewport_col_offset), 18 - MAX_VISIBLE_COLS);

    state.scroll_viewport(-100, -100);
    assert_eq!(state.viewport_row_offset, 0);
    assert_eq!(state.viewport_col_offset, 0);
}

#[test]
fn gain_formatting_uses_simplified_chinese_unit() {
    assert_eq!(format_gain_centidb_zh(0), "0.0分贝");
    assert_eq!(format_gain_centidb_zh(150), "+1.5分贝");
    assert_eq!(format_gain_centidb_zh(-320), "-3.2分贝");
}
