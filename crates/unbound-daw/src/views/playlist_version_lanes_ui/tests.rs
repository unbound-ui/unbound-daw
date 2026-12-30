use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::playlist_version_lanes_ui::copy::{UI_COPY_CATALOG, ui_copy_entries};
use crate::views::playlist_version_lanes_ui::render::{
    VersionLanesThemeColors, build_version_lanes_draw_commands, build_version_lanes_layout,
    handle_version_lanes_click,
};
use crate::views::playlist_version_lanes_ui::state::{
    MAX_VERSION_LANES_PRIMITIVES, MAX_VISIBLE_VERSION_ROWS, VersionLaneRow, VersionLanesAction,
    VersionLanesRect, VersionLanesViewState,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn make_row(
    version_id: u64,
    is_active: bool,
    is_pinned: bool,
    added_count: usize,
    removed_count: usize,
    modified_count: usize,
) -> VersionLaneRow {
    VersionLaneRow {
        version_id,
        display_name: format!("版本 {version_id}"),
        is_active,
        is_pinned,
        added_count,
        removed_count,
        modified_count,
    }
}

fn sample_state(row_count: usize) -> VersionLanesViewState {
    let mut state = VersionLanesViewState::new("主唱轨");
    for i in 0..row_count {
        let id = (i + 1) as u64;
        state
            .rows
            .push(make_row(id, i == 0, i % 3 == 0, i + 1, i % 2, (i + 2) % 4));
    }
    state.selected_version_id = state.rows.first().map(|r| r.version_id);
    state
}

fn standard_bounds() -> VersionLanesRect {
    VersionLanesRect::new(0.0, 0.0, 640.0, 680.0)
}

#[test]
fn empty_state_renders_hint_and_stays_under_budget() {
    let state = VersionLanesViewState::new("鼓组总线");
    let (rects, stats) = build_version_lanes_layout(standard_bounds(), &state);
    let (cmds, draw_stats) = build_version_lanes_draw_commands(standard_bounds(), &state);
    assert_eq!(stats.visible_row_count, 0);
    assert_eq!(stats.badge_count, 0);
    assert_eq!(stats.primitive_count, cmds.len());
    assert_eq!(draw_stats.primitive_count, cmds.len());
    assert!(stats.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);
    assert!(rects.len() >= 3);
    assert!(rects.iter().all(VersionLanesRect::is_finite_non_negative));
}

#[test]
fn scroll_window_clips_to_twelve_visible_rows() {
    let mut state = sample_state(20);
    state.scroll_offset = 3;
    let (_, stats) = build_version_lanes_layout(standard_bounds(), &state);
    assert_eq!(stats.visible_row_count, MAX_VISIBLE_VERSION_ROWS);
    assert!(stats.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);
    assert_eq!(state.visible_rows().first().map(|r| r.version_id), Some(4));
    assert_eq!(state.visible_rows().last().map(|r| r.version_id), Some(15));
}

#[test]
fn scroll_offset_past_end_clamps_safely() {
    let mut state = sample_state(16);
    state.scroll_offset = 999;
    let visible = state.visible_rows();
    assert_eq!(visible.len(), MAX_VISIBLE_VERSION_ROWS);
    assert_eq!(visible.first().map(|r| r.version_id), Some(5));
    assert_eq!(visible.last().map(|r| r.version_id), Some(16));
}

#[test]
fn active_and_pinned_badges_counted_accurately() {
    let state = sample_state(4);
    let (_, stats) = build_version_lanes_layout(standard_bounds(), &state);
    assert_eq!(stats.visible_row_count, 4);
    assert_eq!(stats.badge_count, 3);
    assert!(stats.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);
}

#[test]
fn click_clone_button_returns_clone_selected() {
    let bounds = standard_bounds();
    let state = sample_state(3);
    let (rects, _) = build_version_lanes_layout(bounds.clone(), &state);
    let Some(clone_rect) = rects.get(1) else {
        fail_with_message("缺少复制按钮矩形");
        return;
    };
    let action = handle_version_lanes_click(
        bounds,
        &state,
        clone_rect.x + clone_rect.width * 0.5,
        clone_rect.y + clone_rect.height * 0.5,
    );
    assert_eq!(action, Some(VersionLanesAction::CloneSelected));
}

#[test]
fn click_row_body_returns_select_row() {
    let bounds = standard_bounds();
    let state = sample_state(3);
    let (rects, _) = build_version_lanes_layout(bounds.clone(), &state);
    let Some(row_rect) = rects.get(6) else {
        fail_with_message("缺少第二行矩形");
        return;
    };
    let action = handle_version_lanes_click(
        bounds,
        &state,
        row_rect.x + 20.0,
        row_rect.y + row_rect.height * 0.5,
    );
    assert_eq!(action, Some(VersionLanesAction::SelectRow(2)));
}

#[test]
fn click_pin_button_returns_toggle_pin() {
    let bounds = standard_bounds();
    let state = sample_state(3);
    let (rects, _) = build_version_lanes_layout(bounds.clone(), &state);
    let Some(pin_rect) = rects.get(3) else {
        fail_with_message("缺少固定按钮矩形");
        return;
    };
    let action = handle_version_lanes_click(
        bounds,
        &state,
        pin_rect.x + pin_rect.width * 0.5,
        pin_rect.y + pin_rect.height * 0.5,
    );
    assert_eq!(action, Some(VersionLanesAction::TogglePin(1)));
}

#[test]
fn click_switch_button_returns_switch_active() {
    let bounds = standard_bounds();
    let state = sample_state(3);
    let (rects, _) = build_version_lanes_layout(bounds.clone(), &state);
    let Some(switch_rect) = rects.get(4) else {
        fail_with_message("缺少切换按钮矩形");
        return;
    };
    let action = handle_version_lanes_click(
        bounds,
        &state,
        switch_rect.x + switch_rect.width * 0.5,
        switch_rect.y + switch_rect.height * 0.5,
    );
    assert_eq!(action, Some(VersionLanesAction::SwitchActive(1)));
}

#[test]
fn click_promote_button_returns_promote_window() {
    let bounds = standard_bounds();
    let state = sample_state(3);
    let (rects, _) = build_version_lanes_layout(bounds.clone(), &state);
    let Some(promote_rect) = rects.get(5) else {
        fail_with_message("缺少提升按钮矩形");
        return;
    };
    let action = handle_version_lanes_click(
        bounds,
        &state,
        promote_rect.x + promote_rect.width * 0.5,
        promote_rect.y + promote_rect.height * 0.5,
    );
    assert_eq!(action, Some(VersionLanesAction::PromoteWindow(1)));
}

#[test]
fn click_outside_bounds_returns_none() {
    let bounds = standard_bounds();
    let state = sample_state(3);
    assert_eq!(handle_version_lanes_click(bounds.clone(), &state, -10.0, 20.0), None);
    assert_eq!(handle_version_lanes_click(bounds.clone(), &state, 700.0, 20.0), None);
    assert_eq!(handle_version_lanes_click(bounds, &state, f32::NAN, 20.0), None);
}

#[test]
fn all_four_themes_render_with_token_none_transparent() {
    let mut state = sample_state(6);
    for theme in DawThemeId::ALL {
        state.active_theme_index = theme.index();
        let colors = VersionLanesThemeColors::for_theme(theme);
        assert_eq!(colors.theme_id, theme);
        assert_eq!(colors.transparent, Draw2dColor::Token(Token::NONE));
        let (cmds, stats) = build_version_lanes_draw_commands(standard_bounds(), &state);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);
        let has_transparent = cmds.iter().any(|cmd| match cmd {
            Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                *fill == Draw2dColor::Token(Token::NONE)
                    || *stroke == Draw2dColor::Token(Token::NONE)
            }
            _ => false,
        });
        assert!(has_transparent);
    }
    let dark = VersionLanesThemeColors::for_theme(DawThemeId::Dark);
    let light = VersionLanesThemeColors::for_theme(DawThemeId::Light);
    let warm = VersionLanesThemeColors::for_theme(DawThemeId::WarmAnalog);
    let hc = VersionLanesThemeColors::for_theme(DawThemeId::HighContrast);
    assert_ne!(dark.panel_bg, light.panel_bg);
    assert_ne!(dark.panel_bg, warm.panel_bg);
    assert_ne!(dark.border_strong, hc.border_strong);
}

#[test]
fn diff_segments_handle_zero_and_nonzero_counts() {
    let mut state = VersionLanesViewState::new("合成器");
    state.rows.push(make_row(1, true, false, 0, 0, 0));
    state.rows.push(make_row(2, false, false, 3, 2, 1));
    let (cmds_mixed, stats_mixed) = build_version_lanes_draw_commands(standard_bounds(), &state);
    assert_eq!(stats_mixed.primitive_count, cmds_mixed.len());
    assert!(stats_mixed.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);

    let mut state_zero = VersionLanesViewState::new("合成器");
    state_zero.rows.push(make_row(1, true, false, 0, 0, 0));
    state_zero.rows.push(make_row(2, false, false, 0, 0, 0));
    let (_, stats_zero) = build_version_lanes_draw_commands(standard_bounds(), &state_zero);
    assert!(stats_mixed.primitive_count > stats_zero.primitive_count);
}

#[test]
fn narrow_and_tiny_bounds_produce_finite_non_negative_geometry() {
    let state = sample_state(12);
    let cases = [
        VersionLanesRect::new(0.0, 0.0, 120.0, 200.0),
        VersionLanesRect::new(0.0, 0.0, 0.0, 0.0),
        VersionLanesRect::new(f32::NAN, f32::INFINITY, -20.0, -50.0),
    ];
    for bounds in cases {
        let (rects, stats) = build_version_lanes_layout(bounds, &state);
        assert!(stats.primitive_count <= MAX_VERSION_LANES_PRIMITIVES);
        assert!(rects.iter().all(VersionLanesRect::is_finite_non_negative));
    }
}

#[test]
fn copy_catalog_is_fully_simplified_chinese_without_ascii_words() {
    assert_eq!(UI_COPY_CATALOG.panel_title, "播放列表多版本");
    for entry in ui_copy_entries() {
        assert!(!entry.trim().is_empty());
        assert!(entry.chars().all(|ch| !ch.is_ascii_alphabetic()));
    }
}

#[test]
fn state_apply_action_updates_selection_active_pin_and_clone() {
    let mut state = sample_state(2);
    assert!(state.apply_action(VersionLanesAction::SelectRow(2)));
    assert_eq!(state.selected_version_id, Some(2));
    assert!(state.apply_action(VersionLanesAction::SwitchActive(2)));
    assert_eq!(state.rows.iter().filter(|r| r.is_active).count(), 1);
    assert!(state.rows.iter().any(|r| r.version_id == 2 && r.is_active));
    assert!(state.apply_action(VersionLanesAction::TogglePin(2)));
    assert!(state.rows.iter().any(|r| r.version_id == 2 && r.is_pinned));
    assert!(state.apply_action(VersionLanesAction::CloneSelected));
    assert_eq!(state.rows.len(), 3);
    assert_eq!(state.selected_version_id, Some(3));
    assert!(!state.apply_action(VersionLanesAction::SelectRow(999)));
}

fn fail_with_message(message: &str) {
    assert!(message.is_empty(), "{message}");
}
